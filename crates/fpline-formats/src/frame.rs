//! FPLN framing shared by binary durable formats.
//!
//! Wire: magic `[u8;4]`, kind `u16`, version `u16`, body length `u32`,
//! body bytes, body CRC32C `u32`. Every integer is little-endian. The
//! checksum detects accidental body corruption; it is not authentication.
//! A caller must also bind kind/version/record bytes in its content digest.

use crate::CodecError;
use fpline_core::determinism::{ClassifiedOutput, OutputClass};

pub const MAGIC: [u8; 4] = *b"FPLN";
pub const HEADER_LEN: usize = 12;
pub const CHECKSUM_LEN: usize = 4;

/// Registered shipped versions. Version zero is never a predecessor of v1.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct VersionPolicy {
    first: u16,
    current: u16,
}

impl VersionPolicy {
    pub const fn new(first: u16, current: u16) -> Result<Self, CodecError> {
        if first == 0 || current < first {
            Err(CodecError::InvalidVersionPolicy)
        } else {
            Ok(Self { first, current })
        }
    }

    pub const fn initial() -> Self {
        Self {
            first: 1,
            current: 1,
        }
    }

    pub const fn current(self) -> u16 {
        self.current
    }

    pub const fn oldest_live(self) -> u16 {
        if self.current > self.first {
            self.current - 1
        } else {
            self.first
        }
    }

    pub fn check(self, observed: u16) -> Result<(), CodecError> {
        if observed < self.first || observed > self.current {
            return Err(CodecError::UnsupportedVersion {
                observed,
                current: self.current,
            });
        }
        if observed < self.oldest_live() {
            return Err(CodecError::ArchivedDecoderRequired {
                observed,
                oldest_live: self.oldest_live(),
            });
        }
        Ok(())
    }
}

impl ClassifiedOutput for VersionPolicy {
    const OUTPUT_CLASS: OutputClass = OutputClass::Exact;
}

/// Borrowed body; the decoder never allocates from an untrusted length.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Frame<'a> {
    pub kind: u16,
    pub version: u16,
    pub body: &'a [u8],
}

impl ClassifiedOutput for Frame<'_> {
    const OUTPUT_CLASS: OutputClass = OutputClass::BitwisePortable;
}

/// Castagnoli CRC32C, reflected polynomial, init/final XOR `0xffffffff`.
pub fn crc32c(bytes: &[u8]) -> u32 {
    let mut crc = u32::MAX;
    for &byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            let mask = 0_u32.wrapping_sub(crc & 1);
            crc = (crc >> 1) ^ (0x82f6_3b78 & mask);
        }
    }
    !crc
}

pub fn encode(
    kind: u16,
    version: u16,
    body: &[u8],
    max_body: usize,
) -> Result<Vec<u8>, CodecError> {
    if kind == 0 {
        return Err(CodecError::InvalidField("format kind"));
    }
    if version == 0 {
        return Err(CodecError::UnsupportedVersion {
            observed: 0,
            current: 1,
        });
    }
    let maximum = max_body.min(u32::MAX as usize);
    if body.len() > maximum {
        return Err(CodecError::LengthLimit {
            declared: body.len(),
            maximum,
        });
    }
    let total = HEADER_LEN
        .checked_add(body.len())
        .and_then(|n| n.checked_add(CHECKSUM_LEN))
        .ok_or(CodecError::LengthLimit {
            declared: body.len(),
            maximum,
        })?;
    let mut out = Vec::with_capacity(total);
    out.extend_from_slice(&MAGIC);
    out.extend_from_slice(&kind.to_le_bytes());
    out.extend_from_slice(&version.to_le_bytes());
    out.extend_from_slice(&(body.len() as u32).to_le_bytes());
    out.extend_from_slice(body);
    out.extend_from_slice(&crc32c(body).to_le_bytes());
    Ok(out)
}

/// Decode exactly one frame. Concatenated records require explicit framing by
/// their owner; trailing bytes are never silently ignored.
#[doc = "fpline-fuzz-entry: fpln_codec"]
pub fn decode(
    bytes: &[u8],
    expected_kind: u16,
    policy: VersionPolicy,
    max_body: usize,
) -> Result<Frame<'_>, CodecError> {
    if bytes.len() < HEADER_LEN {
        return Err(CodecError::Truncated {
            needed: HEADER_LEN,
            available: bytes.len(),
        });
    }
    if bytes[..4] != MAGIC {
        return Err(CodecError::BadMagic);
    }
    let kind = u16::from_le_bytes([bytes[4], bytes[5]]);
    if kind != expected_kind || kind == 0 {
        return Err(CodecError::WrongKind {
            expected: expected_kind,
            observed: kind,
        });
    }
    let version = u16::from_le_bytes([bytes[6], bytes[7]]);
    policy.check(version)?;
    let len = u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]) as usize;
    if len > max_body {
        return Err(CodecError::LengthLimit {
            declared: len,
            maximum: max_body,
        });
    }
    let total = HEADER_LEN
        .checked_add(len)
        .and_then(|n| n.checked_add(CHECKSUM_LEN))
        .ok_or(CodecError::LengthLimit {
            declared: len,
            maximum: max_body,
        })?;
    if bytes.len() < total {
        return Err(CodecError::Truncated {
            needed: total,
            available: bytes.len(),
        });
    }
    if bytes.len() > total {
        return Err(CodecError::TrailingBytes);
    }
    let body = &bytes[HEADER_LEN..HEADER_LEN + len];
    let checksum_bytes = &bytes[HEADER_LEN + len..];
    let expected = u32::from_le_bytes([
        checksum_bytes[0],
        checksum_bytes[1],
        checksum_bytes[2],
        checksum_bytes[3],
    ]);
    let observed = crc32c(body);
    if observed != expected {
        return Err(CodecError::Checksum { expected, observed });
    }
    Ok(Frame {
        kind,
        version,
        body,
    })
}
