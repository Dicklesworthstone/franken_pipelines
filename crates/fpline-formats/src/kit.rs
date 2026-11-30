//! Binary codec kit (`FPLN` magic, little-endian layout, CRC32C, canonical ordering,
//! bounded decoding, and N / N-1 version dispatch; §39.12, §39.13, BD-013).
//!
//! Every binary record in the `FPLN` family begins with a fixed 16-byte little-endian header:
//! - bytes `0..4`: magic `b"FPLN"` (`0x46 0x50 0x4C 0x4E`)
//! - bytes `4..6`: `format_kind: u16` (LE)
//! - bytes `6..8`: `version: u16` (LE, `>= 1`)
//! - bytes `8..12`: `body_len: u32` (LE, verified `<= max_body_len` BEFORE allocation)
//! - bytes `12..16`: `body_crc32c: u32` (LE, Castagnoli CRC32C over the `body_len` body bytes)
//! - bytes `16..(16 + body_len)`: canonical little-endian body

use std::collections::{BTreeMap, BTreeSet};

use fpline_core::canon::CanonicalF64;
use fpline_core::class::{ClassifiedOutput, FieldClass, OutputClass, OutputSchema};
use fpline_core::hash::Digest32;
use fpline_core::ids::BasisId;

use crate::crc32c::crc32c;
use crate::error::FormatError;

/// Canonical 4-byte wire magic (`FPLN`, D-32 / §39.12).
pub const FPLN_MAGIC: [u8; 4] = *b"FPLN";

/// Fixed wire header size in bytes (`magic[4] + kind[2] + version[2] + body_len[4] + crc32c[4]`).
pub const HEADER_LEN: usize = 16;

/// Default maximum body length enforced prior to any allocation (16 MiB).
pub const DEFAULT_MAX_BODY_BYTES: usize = 16 * 1024 * 1024;

/// Maximum length-prefixed string/blob field bound inside canonical payloads (1 MiB).
pub const MAX_FIELD_BYTES: usize = 1024 * 1024;

/// Maximum element count for a canonical set or map in a single binary record.
pub const MAX_COLLECTION_ITEMS: usize = 65_536;

/// Test-only format kind tag used to verify N / N-1 / N-2 version dispatch
/// without inventing a fictitious predecessor for v1 durable formats.
/// Explicitly excluded from [`DURABLE_FORMATS`].
pub const TEST_DISPATCH_KIND_TAG: u16 = 0xFF01;

/// Registered durable format identifiers from §39.12.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u16)]
pub enum DurableFormat {
    /// `FMT-QTY-1`: neutral quantity / money wire codec (§38.2).
    FmtQty = 0x0001,
    /// `FMT-LEDGER-1`: authority batches (§39.3).
    FmtLedger = 0x0002,
    /// `FMT-SEG-1`: ledger segment files (§39.3).
    FmtSeg = 0x0003,
    /// `FMT-CAS-1`: 4 MiB chunked CAS objects (§39.4).
    FmtCas = 0x0004,
    /// `FMT-ANCHOR-1`: lane-scoped anchor records (§39.8).
    FmtAnchor = 0x0005,
    /// `FMT-OUTBOX-1`: FA posting intents (§44.4).
    FmtOutbox = 0x0006,
    /// `FMT-EPISODE-1`: Hydrotest episode bundle (Part IV).
    FmtEpisode = 0x0007,
    /// `FMT-CERT-1`: solve and replay certificates (§43.5).
    FmtCert = 0x0008,
    /// `FMT-ENV-1`: robot envelope (§44.2).
    FmtEnv = 0x0009,
    /// `FMT-LOCK-1`: stack lock (§40.2).
    FmtLock = 0x000A,
    /// `FMT-SIMJOB-1`: simworker job protocol (§41.8).
    FmtSimjob = 0x000B,
    /// `FMT-ERB-1`: evidence recovery bundle (§39.13).
    FmtErb = 0x000C,
    /// `FMT-CURTAIL-1`: curtailment event (§17.2–§17.3.2).
    FmtCurtail = 0x000D,
    /// `FMT-TESTLOG-1`: canonical NDJSON test evidence protocol `fpline.testlog/1` (§57.2).
    FmtTestlog = 0x000E,
}

/// Complete §39.12 registry of durable formats.
/// Notice [`TEST_DISPATCH_KIND_TAG`] (`0xFF01`) is never present here.
pub const DURABLE_FORMATS: &[DurableFormat] = &[
    DurableFormat::FmtQty,
    DurableFormat::FmtLedger,
    DurableFormat::FmtSeg,
    DurableFormat::FmtCas,
    DurableFormat::FmtAnchor,
    DurableFormat::FmtOutbox,
    DurableFormat::FmtEpisode,
    DurableFormat::FmtCert,
    DurableFormat::FmtEnv,
    DurableFormat::FmtLock,
    DurableFormat::FmtSimjob,
    DurableFormat::FmtErb,
    DurableFormat::FmtCurtail,
    DurableFormat::FmtTestlog,
];

impl DurableFormat {
    /// Wire `u16` tag.
    #[must_use]
    pub const fn tag(self) -> u16 {
        self as u16
    }

    /// Canonical plan format code (`FMT-*-1`).
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::FmtQty => "FMT-QTY-1",
            Self::FmtLedger => "FMT-LEDGER-1",
            Self::FmtSeg => "FMT-SEG-1",
            Self::FmtCas => "FMT-CAS-1",
            Self::FmtAnchor => "FMT-ANCHOR-1",
            Self::FmtOutbox => "FMT-OUTBOX-1",
            Self::FmtEpisode => "FMT-EPISODE-1",
            Self::FmtCert => "FMT-CERT-1",
            Self::FmtEnv => "FMT-ENV-1",
            Self::FmtLock => "FMT-LOCK-1",
            Self::FmtSimjob => "FMT-SIMJOB-1",
            Self::FmtErb => "FMT-ERB-1",
            Self::FmtCurtail => "FMT-CURTAIL-1",
            Self::FmtTestlog => "FMT-TESTLOG-1",
        }
    }

    /// Resolves a wire `u16` tag into a registered durable format.
    #[must_use]
    pub const fn from_tag(tag: u16) -> Option<Self> {
        match tag {
            0x0001 => Some(Self::FmtQty),
            0x0002 => Some(Self::FmtLedger),
            0x0003 => Some(Self::FmtSeg),
            0x0004 => Some(Self::FmtCas),
            0x0005 => Some(Self::FmtAnchor),
            0x0006 => Some(Self::FmtOutbox),
            0x0007 => Some(Self::FmtEpisode),
            0x0008 => Some(Self::FmtCert),
            0x0009 => Some(Self::FmtEnv),
            0x000A => Some(Self::FmtLock),
            0x000B => Some(Self::FmtSimjob),
            0x000C => Some(Self::FmtErb),
            0x000D => Some(Self::FmtCurtail),
            0x000E => Some(Self::FmtTestlog),
            _ => None,
        }
    }
}

/// Decoded 16-byte `FPLN` wire header (`Exact`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameHeader {
    pub format_kind: u16,
    pub version: u16,
    pub body_len: u32,
    pub body_crc32c: u32,
}

impl ClassifiedOutput for FrameHeader {
    fn output_schema() -> OutputSchema {
        OutputSchema {
            type_name: "fpline_formats::kit::FrameHeader",
            authoritative: true,
            fields: vec![
                FieldClass::classified("format_kind", OutputClass::Exact),
                FieldClass::classified("version", OutputClass::Exact),
                FieldClass::classified("body_len", OutputClass::Exact),
                FieldClass::classified("body_crc32c", OutputClass::Exact),
            ],
        }
    }
}

/// Borrowed view of a CRC-verified `FPLN` frame (`BitwisePortable`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameRef<'a> {
    pub header: FrameHeader,
    pub body: &'a [u8],
}

/// Live-reader N and N-1 version dispatch policy (§39.12–§39.13).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VersionPolicy {
    pub format_name: &'static str,
    /// Current shipped format version `N` (`>= 1`).
    pub current: u16,
    /// Earliest ever-shipped version (`>= 1`, `<= current`).
    pub min_shipped: u16,
}

/// Result of checking a record's version against [`VersionPolicy`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DispatchVersion {
    /// Matches live current version `N`.
    Current(u16),
    /// Matches live predecessor version `N - 1` (only when `N >= 2` and `N - 1 >= min_shipped`).
    Previous(u16),
}

impl VersionPolicy {
    /// Live predecessor version `N - 1`, or `None` when the format is at its first shipped version.
    #[must_use]
    pub const fn previous(self) -> Option<u16> {
        if self.current >= 2 && (self.current - 1) >= self.min_shipped {
            Some(self.current - 1)
        } else {
            None
        }
    }

    /// Evaluates `version` under the §39.12 N / N-1 rule:
    /// - `0` or `> N` -> [`FormatError::UnsupportedVersion`]
    /// - `== N` -> `Ok(DispatchVersion::Current(N))`
    /// - `== N - 1` (when shipped) -> `Ok(DispatchVersion::Previous(N - 1))`
    /// - `< N - 1` (when `>= min_shipped`) -> [`FormatError::ArchivedDecoderRequired`]
    pub fn dispatch(self, version: u16) -> Result<DispatchVersion, FormatError> {
        let prev = self.previous();
        if version == 0 || version > self.current {
            return Err(FormatError::UnsupportedVersion {
                format: self.format_name,
                version,
                supported_current: self.current,
                supported_prev: prev,
            });
        }
        if version == self.current {
            return Ok(DispatchVersion::Current(version));
        }
        if let Some(p) = prev {
            if version == p {
                return Ok(DispatchVersion::Previous(version));
            }
            if version >= self.min_shipped {
                return Err(FormatError::ArchivedDecoderRequired {
                    format: self.format_name,
                    version,
                    live_min_version: p,
                });
            }
        }
        Err(FormatError::UnsupportedVersion {
            format: self.format_name,
            version,
            supported_current: self.current,
            supported_prev: prev,
        })
    }
}

/// Encodes `body` inside a canonical 16-byte `FPLN` header with Castagnoli CRC32C.
pub fn encode_frame(
    format_kind: u16,
    version: u16,
    body: &[u8],
    max_body_len: usize,
) -> Result<Vec<u8>, FormatError> {
    if version == 0 {
        return Err(FormatError::UnsupportedVersion {
            format: "FPLN",
            version: 0,
            supported_current: 1,
            supported_prev: None,
        });
    }
    if body.len() > max_body_len {
        return Err(FormatError::LengthExceedsBound {
            declared: body.len() as u64,
            max: max_body_len,
        });
    }
    let body_len_u32 = u32::try_from(body.len()).map_err(|_| FormatError::LengthExceedsBound {
        declared: body.len() as u64,
        max: max_body_len,
    })?;
    let checksum = crc32c(body);

    let mut out = Vec::with_capacity(HEADER_LEN + body.len());
    out.extend_from_slice(&FPLN_MAGIC);
    out.extend_from_slice(&format_kind.to_le_bytes());
    out.extend_from_slice(&version.to_le_bytes());
    out.extend_from_slice(&body_len_u32.to_le_bytes());
    out.extend_from_slice(&checksum.to_le_bytes());
    out.extend_from_slice(body);
    Ok(out)
}

/// Parses and CRC32C-verifies an `FPLN` frame from `bytes` without allocating.
///
/// Order of checks ensures:
/// 1. Bad magic is caught immediately whenever at least 4 bytes exist (`FPLM` -> `BadMagic`).
/// 2. Header truncation (`< 16` bytes) returns `Truncated`.
/// 3. Declared `body_len > max_body_len` is refused BEFORE any body slice/allocation.
/// 4. Truncated body or trailing garbage is refused before CRC check.
/// 5. Castagnoli CRC32C mismatch returns `CrcMismatch`.
pub fn decode_frame(bytes: &[u8], max_body_len: usize) -> Result<FrameRef<'_>, FormatError> {
    if bytes.len() >= 4 {
        let got: [u8; 4] = [bytes[0], bytes[1], bytes[2], bytes[3]];
        if got != FPLN_MAGIC {
            return Err(FormatError::BadMagic { got });
        }
    }
    if bytes.len() < HEADER_LEN {
        return Err(FormatError::Truncated {
            expected: HEADER_LEN,
            actual: bytes.len(),
        });
    }

    let format_kind = u16::from_le_bytes([bytes[4], bytes[5]]);
    let version = u16::from_le_bytes([bytes[6], bytes[7]]);
    let body_len = u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]);
    let body_crc32c = u32::from_le_bytes([bytes[12], bytes[13], bytes[14], bytes[15]]);

    let body_len_usize = body_len as usize;
    if body_len_usize > max_body_len {
        return Err(FormatError::LengthExceedsBound {
            declared: u64::from(body_len),
            max: max_body_len,
        });
    }

    let expected_total = HEADER_LEN.checked_add(body_len_usize).ok_or(
        FormatError::LengthExceedsBound {
            declared: u64::from(body_len),
            max: max_body_len,
        },
    )?;
    if bytes.len() < expected_total {
        return Err(FormatError::Truncated {
            expected: expected_total,
            actual: bytes.len(),
        });
    }
    if bytes.len() > expected_total {
        return Err(FormatError::TrailingBytes {
            expected: expected_total,
            actual: bytes.len(),
        });
    }

    let body = &bytes[HEADER_LEN..expected_total];
    let computed_crc = crc32c(body);
    if computed_crc != body_crc32c {
        return Err(FormatError::CrcMismatch {
            expected: body_crc32c,
            actual: computed_crc,
        });
    }

    Ok(FrameRef {
        header: FrameHeader {
            format_kind,
            version,
            body_len,
            body_crc32c,
        },
        body,
    })
}

/// Decodes a frame and checks that its `format_kind` matches `expected_kind`.
pub fn decode_frame_for_kind(
    bytes: &[u8],
    expected_kind: u16,
    max_body_len: usize,
) -> Result<FrameRef<'_>, FormatError> {
    let frame = decode_frame(bytes, max_body_len)?;
    if frame.header.format_kind != expected_kind {
        return Err(FormatError::FormatKindMismatch {
            expected: expected_kind,
            actual: frame.header.format_kind,
        });
    }
    Ok(frame)
}

// ============================================================================
// Canonical Little-Endian Writer & Bounded Reader
// ============================================================================

/// Deterministic little-endian canonical byte writer.
#[derive(Debug, Default, Clone)]
pub struct CanonWriter {
    buf: Vec<u8>,
}

impl CanonWriter {
    /// Creates an empty canonical writer.
    #[must_use]
    pub fn new() -> Self {
        Self { buf: Vec::new() }
    }

    /// Creates a writer with preallocated capacity.
    #[must_use]
    pub fn with_capacity(cap: usize) -> Self {
        Self {
            buf: Vec::with_capacity(cap),
        }
    }

    /// Returns the accumulated bytes.
    #[must_use]
    pub fn into_bytes(self) -> Vec<u8> {
        self.buf
    }

    /// Borrows the accumulated bytes.
    #[must_use]
    pub fn as_bytes(&self) -> &[u8] {
        &self.buf
    }

    pub fn write_u8(&mut self, v: u8) {
        self.buf.push(v);
    }

    pub fn write_u16(&mut self, v: u16) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    pub fn write_u32(&mut self, v: u32) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    pub fn write_u64(&mut self, v: u64) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    pub fn write_i64(&mut self, v: i64) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    pub fn write_i128(&mut self, v: i128) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    pub fn write_raw(&mut self, bytes: &[u8]) {
        self.buf.extend_from_slice(bytes);
    }

    /// Writes a canonical float via `fpline-core::CanonicalF64` (refuses `NaN` and `-0.0`).
    pub fn write_canonical_f64(&mut self, value: f64) -> Result<(), FormatError> {
        let cf = CanonicalF64::new(value).map_err(|_| FormatError::InvalidFloat {
            detail: "NaN and -0.0 are forbidden in canonical float encoding (§43.4)",
        })?;
        self.buf.extend_from_slice(&cf.to_le_bytes());
        Ok(())
    }

    /// Writes a 32-byte `fpline-core::Digest32`.
    pub fn write_digest32(&mut self, digest: &Digest32) {
        self.buf.extend_from_slice(digest.as_bytes());
    }

    /// Writes a length-prefixed (`u16` LE) `fpline-core::BasisId`.
    pub fn write_basis_id(&mut self, basis: &BasisId) -> Result<(), FormatError> {
        let bytes = basis.as_str().as_bytes();
        let len = u16::try_from(bytes.len()).map_err(|_| FormatError::LengthExceedsBound {
            declared: bytes.len() as u64,
            max: u16::MAX as usize,
        })?;
        self.write_u16(len);
        self.buf.extend_from_slice(bytes);
        Ok(())
    }

    /// Writes a `u32` LE length-prefixed byte slice.
    pub fn write_bytes(&mut self, bytes: &[u8]) -> Result<(), FormatError> {
        if bytes.len() > MAX_FIELD_BYTES {
            return Err(FormatError::LengthExceedsBound {
                declared: bytes.len() as u64,
                max: MAX_FIELD_BYTES,
            });
        }
        self.write_u32(bytes.len() as u32);
        self.buf.extend_from_slice(bytes);
        Ok(())
    }

    /// Writes a `u32` LE length-prefixed UTF-8 string.
    pub fn write_str(&mut self, s: &str) -> Result<(), FormatError> {
        self.write_bytes(s.as_bytes())
    }

    /// Writes a set of strings in canonical ascending UTF-8 byte order (deduplicated via `BTreeSet`).
    pub fn write_canonical_set<'a, I>(&mut self, items: I) -> Result<(), FormatError>
    where
        I: IntoIterator<Item = &'a str>,
    {
        let sorted: BTreeSet<&'a str> = items.into_iter().collect();
        if sorted.len() > MAX_COLLECTION_ITEMS {
            return Err(FormatError::LengthExceedsBound {
                declared: sorted.len() as u64,
                max: MAX_COLLECTION_ITEMS,
            });
        }
        self.write_u32(sorted.len() as u32);
        for item in sorted {
            self.write_str(item)?;
        }
        Ok(())
    }

    /// Writes a key-value map in strict canonical ascending key byte order.
    /// Rejects duplicate keys if an unordered slice contains colliding keys.
    pub fn write_canonical_map<'a, I>(&mut self, entries: I) -> Result<(), FormatError>
    where
        I: IntoIterator<Item = (&'a str, &'a [u8])>,
    {
        let mut map: BTreeMap<&'a str, &'a [u8]> = BTreeMap::new();
        for (k, v) in entries {
            if map.insert(k, v).is_some() {
                return Err(FormatError::DuplicateKey {
                    context: "canonical_map",
                });
            }
        }
        if map.len() > MAX_COLLECTION_ITEMS {
            return Err(FormatError::LengthExceedsBound {
                declared: map.len() as u64,
                max: MAX_COLLECTION_ITEMS,
            });
        }
        self.write_u32(map.len() as u32);
        for (k, v) in map {
            self.write_str(k)?;
            self.write_bytes(v)?;
        }
        Ok(())
    }
}

/// Bounded little-endian canonical byte reader.
#[derive(Debug, Clone)]
pub struct CanonReader<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl<'a> CanonReader<'a> {
    /// Creates a reader positioned at byte 0 of `buf`.
    #[must_use]
    pub const fn new(buf: &'a [u8]) -> Self {
        Self { buf, pos: 0 }
    }

    /// Returns the number of unread bytes remaining.
    #[must_use]
    pub const fn remaining(&self) -> usize {
        self.buf.len().saturating_sub(self.pos)
    }

    /// Asserts that all bytes in the buffer have been consumed.
    pub fn finish(self) -> Result<(), FormatError> {
        if self.pos != self.buf.len() {
            return Err(FormatError::TrailingBytes {
                expected: self.pos,
                actual: self.buf.len(),
            });
        }
        Ok(())
    }

    fn take(&mut self, n: usize) -> Result<&'a [u8], FormatError> {
        let end = self.pos.checked_add(n).ok_or(FormatError::LengthExceedsBound {
            declared: n as u64,
            max: self.buf.len(),
        })?;
        if end > self.buf.len() {
            return Err(FormatError::Truncated {
                expected: end,
                actual: self.buf.len(),
            });
        }
        let slice = &self.buf[self.pos..end];
        self.pos = end;
        Ok(slice)
    }

    pub fn read_u8(&mut self) -> Result<u8, FormatError> {
        Ok(self.take(1)?[0])
    }

    pub fn read_u16(&mut self) -> Result<u16, FormatError> {
        let b = self.take(2)?;
        Ok(u16::from_le_bytes([b[0], b[1]]))
    }

    pub fn read_u32(&mut self) -> Result<u32, FormatError> {
        let b = self.take(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    pub fn read_u64(&mut self) -> Result<u64, FormatError> {
        let b = self.take(8)?;
        Ok(u64::from_le_bytes([
            b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
        ]))
    }

    pub fn read_i64(&mut self) -> Result<i64, FormatError> {
        let b = self.take(8)?;
        Ok(i64::from_le_bytes([
            b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
        ]))
    }

    pub fn read_i128(&mut self) -> Result<i128, FormatError> {
        let b = self.take(16)?;
        let mut arr = [0u8; 16];
        arr.copy_from_slice(b);
        Ok(i128::from_le_bytes(arr))
    }

    pub fn read_fixed<const N: usize>(&mut self) -> Result<[u8; N], FormatError> {
        let b = self.take(N)?;
        let mut arr = [0u8; N];
        arr.copy_from_slice(b);
        Ok(arr)
    }

    /// Reads an IEEE-754 LE `f64` through `fpline-core::CanonicalF64`, rejecting `NaN` and `-0.0`.
    pub fn read_canonical_f64(&mut self) -> Result<CanonicalF64, FormatError> {
        let raw = self.read_fixed::<8>()?;
        CanonicalF64::from_le_bytes(raw).map_err(|_| FormatError::InvalidFloat {
            detail: "NaN and -0.0 are forbidden in canonical float encoding (§43.4)",
        })
    }

    /// Reads a 32-byte `fpline-core::Digest32`.
    pub fn read_digest32(&mut self) -> Result<Digest32, FormatError> {
        Ok(Digest32::from_bytes(self.read_fixed::<32>()?))
    }

    /// Reads a `u16` LE length-prefixed `fpline-core::BasisId`.
    pub fn read_basis_id(&mut self, max_len: usize) -> Result<BasisId, FormatError> {
        let len = self.read_u16()? as usize;
        if len > max_len {
            return Err(FormatError::LengthExceedsBound {
                declared: len as u64,
                max: max_len,
            });
        }
        let raw = self.take(len)?;
        let s = std::str::from_utf8(raw).map_err(|_| FormatError::InvalidUtf8 {
            field: "basis_id",
        })?;
        BasisId::new(s).map_err(|e| FormatError::InvalidBasis {
            detail: e.to_string(),
        })
    }

    /// Reads a `u32` LE length-prefixed byte slice, checking `max_len` BEFORE slicing/allocating.
    pub fn read_bytes(&mut self, max_len: usize) -> Result<&'a [u8], FormatError> {
        let len_u32 = self.read_u32()?;
        let len = len_u32 as usize;
        if len > max_len {
            return Err(FormatError::LengthExceedsBound {
                declared: u64::from(len_u32),
                max: max_len,
            });
        }
        self.take(len)
    }

    /// Reads a `u32` LE length-prefixed UTF-8 string, checking `max_len` BEFORE slicing/allocating.
    pub fn read_str(&mut self, field: &'static str, max_len: usize) -> Result<&'a str, FormatError> {
        let raw = self.read_bytes(max_len)?;
        std::str::from_utf8(raw).map_err(|_| FormatError::InvalidUtf8 { field })
    }

    /// Decodes a canonical sorted set of strings, strictly rejecting out-of-order
    /// or duplicate elements and checking bounds BEFORE allocation.
    pub fn read_canonical_set(&mut self, max_items: usize) -> Result<BTreeSet<String>, FormatError> {
        let count_u32 = self.read_u32()?;
        let count = count_u32 as usize;
        if count > max_items {
            return Err(FormatError::LengthExceedsBound {
                declared: u64::from(count_u32),
                max: max_items,
            });
        }
        // Minimum 4 bytes per element (u32 length prefix); refuse bogus counts before looping/allocating.
        let min_bytes = count.saturating_mul(4);
        if min_bytes > self.remaining() {
            return Err(FormatError::Truncated {
                expected: self.pos.saturating_add(min_bytes),
                actual: self.buf.len(),
            });
        }
        let mut out = BTreeSet::new();
        let mut prev: Option<&'a str> = None;
        for _ in 0..count {
            let item = self.read_str("canonical_set.item", MAX_FIELD_BYTES)?;
            if let Some(p) = prev {
                match p.as_bytes().cmp(item.as_bytes()) {
                    std::cmp::Ordering::Less => {}
                    std::cmp::Ordering::Equal => {
                        return Err(FormatError::DuplicateKey {
                            context: "canonical_set",
                        });
                    }
                    std::cmp::Ordering::Greater => {
                        return Err(FormatError::NonCanonicalOrder {
                            context: "canonical_set",
                        });
                    }
                }
            }
            prev = Some(item);
            out.insert(item.to_owned());
        }
        Ok(out)
    }

    /// Decodes a canonical sorted map of `(String, Vec<u8>)`, strictly rejecting
    /// out-of-order or duplicate keys and checking bounds BEFORE allocation.
    pub fn read_canonical_map(
        &mut self,
        max_items: usize,
    ) -> Result<BTreeMap<String, Vec<u8>>, FormatError> {
        let count_u32 = self.read_u32()?;
        let count = count_u32 as usize;
        if count > max_items {
            return Err(FormatError::LengthExceedsBound {
                declared: u64::from(count_u32),
                max: max_items,
            });
        }
        // Minimum 8 bytes per entry (key len u32 + val len u32).
        let min_bytes = count.saturating_mul(8);
        if min_bytes > self.remaining() {
            return Err(FormatError::Truncated {
                expected: self.pos.saturating_add(min_bytes),
                actual: self.buf.len(),
            });
        }
        let mut out = BTreeMap::new();
        let mut prev: Option<&'a str> = None;
        for _ in 0..count {
            let key = self.read_str("canonical_map.key", MAX_FIELD_BYTES)?;
            if let Some(p) = prev {
                match p.as_bytes().cmp(key.as_bytes()) {
                    std::cmp::Ordering::Less => {}
                    std::cmp::Ordering::Equal => {
                        return Err(FormatError::DuplicateKey {
                            context: "canonical_map",
                        });
                    }
                    std::cmp::Ordering::Greater => {
                        return Err(FormatError::NonCanonicalOrder {
                            context: "canonical_map",
                        });
                    }
                }
            }
            let val = self.read_bytes(MAX_FIELD_BYTES)?;
            prev = Some(key);
            out.insert(key.to_owned(), val.to_vec());
        }
        Ok(out)
    }
}
