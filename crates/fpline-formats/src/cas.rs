//! FMT-CAS-1 root manifests and OB-SEAL journal records (BD-024).
//!
//! The object store publishes these records and ledger recovery reads them back,
//! so the wire format sits below both. Nothing here opens a file.
use crate::CodecError;
use crate::frame::{self, VersionPolicy};
use crate::merkle::{
    CHUNK_SIZE, ChunkRef, bytes_to_hex, chunk_content_digest, compute_root_from_chunks,
};
use fpline_core::determinism::{ClassifiedOutput, OutputClass};
use fpline_core::hash::{self, Digest};
use std::fmt;

/// FPLN frame kind for FMT-CAS-1 root manifests.
pub const FMT_CAS_ROOT_KIND: u16 = 0xCA51;
/// FPLN frame kind for OB-SEAL journal records.
pub const FMT_CAS_JOURNAL_KIND: u16 = 0xCA52;
/// Maximum root manifest body size (16 MiB).
pub const MAX_MANIFEST_BYTES: usize = 16 * 1024 * 1024;
/// Format version policy (N = 1).
pub const CAS_VERSION_POLICY: VersionPolicy = VersionPolicy::initial();

/// A record that does not decode, or bytes that are not what a manifest names.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CasFormatError {
    Codec(CodecError),
    MerkleRootMismatch {
        expected: Digest,
        observed: Digest,
    },
    ChunkDigestMismatch {
        expected: Digest,
        observed: Digest,
    },
    RawSha256Mismatch {
        expected_hex: String,
        observed_hex: String,
    },
}

impl fmt::Display for CasFormatError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Codec(e) => write!(f, "CAS codec error: {e}"),
            Self::MerkleRootMismatch { expected, observed } => {
                write!(
                    f,
                    "CAS Merkle root mismatch: expected {expected}, observed {observed}"
                )
            }
            Self::ChunkDigestMismatch { expected, observed } => {
                write!(
                    f,
                    "CAS chunk digest mismatch: expected {expected}, observed {observed}"
                )
            }
            Self::RawSha256Mismatch {
                expected_hex,
                observed_hex,
            } => write!(
                f,
                "RawObject SHA-256 mismatch: expected {expected_hex}, observed {observed_hex}"
            ),
        }
    }
}

impl std::error::Error for CasFormatError {}

impl From<CodecError> for CasFormatError {
    fn from(value: CodecError) -> Self {
        Self::Codec(value)
    }
}

type Result<T> = std::result::Result<T, CasFormatError>;

impl ChunkRef {
    /// Check one chunk's bytes against the length and digest its manifest names.
    pub fn check(&self, bytes: &[u8]) -> Result<()> {
        if u32::try_from(bytes.len()) != Ok(self.byte_len) {
            return Err(CodecError::InvalidField("chunk.byte_len").into());
        }
        let observed = chunk_content_digest(bytes);
        if observed != self.digest {
            return Err(CasFormatError::ChunkDigestMismatch {
                expected: self.digest,
                observed,
            });
        }
        Ok(())
    }
}

/// Provenance attached to a `RawObject` (§47.6).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RawProvenance {
    pub source_key: String,
    pub parser_id: String,
    pub parser_version: String,
    pub locator: String,
    pub retrieved_at_utc: String,
}

impl ClassifiedOutput for RawProvenance {
    const OUTPUT_CLASS: OutputClass = OutputClass::Exact;
}

/// Published FMT-CAS-1 root manifest linking a Merkle root to its ordered chunk list
/// and optional `RawObject` SHA-256 + provenance.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CasManifest {
    pub root: Digest,
    pub total_bytes: u64,
    pub levels: u8,
    pub raw_sha256: [u8; 32],
    pub chunks: Vec<ChunkRef>,
    pub provenance: Option<RawProvenance>,
}

impl CasManifest {
    pub fn raw_sha256_hex(&self) -> String {
        bytes_to_hex(&self.raw_sha256)
    }

    pub fn encode_body(&self) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(self.root.as_bytes());
        out.extend_from_slice(&self.total_bytes.to_le_bytes());
        out.push(self.levels);
        out.extend_from_slice(&self.raw_sha256);
        out.extend_from_slice(&(self.chunks.len() as u32).to_le_bytes());
        for c in &self.chunks {
            out.extend_from_slice(&c.index.to_le_bytes());
            out.extend_from_slice(&c.byte_len.to_le_bytes());
            out.extend_from_slice(c.digest.as_bytes());
        }
        match &self.provenance {
            None => out.push(0),
            Some(p) => {
                out.push(1);
                write_str(&mut out, &p.source_key);
                write_str(&mut out, &p.parser_id);
                write_str(&mut out, &p.parser_version);
                write_str(&mut out, &p.locator);
                write_str(&mut out, &p.retrieved_at_utc);
            }
        }
        out
    }

    pub fn encode_frame(&self) -> Result<Vec<u8>> {
        Ok(frame::encode(
            FMT_CAS_ROOT_KIND,
            CAS_VERSION_POLICY.current(),
            &self.encode_body(),
            MAX_MANIFEST_BYTES,
        )?)
    }

    pub fn decode_frame(bytes: &[u8]) -> Result<Self> {
        let f = frame::decode(
            bytes,
            FMT_CAS_ROOT_KIND,
            CAS_VERSION_POLICY,
            MAX_MANIFEST_BYTES,
        )?;
        Self::decode_body(f.body)
    }

    pub fn decode_body(body: &[u8]) -> Result<Self> {
        let mut cursor = 0usize;
        let root = Digest::from_bytes(read_array::<32>(body, &mut cursor)?);
        let total_bytes = u64::from_le_bytes(read_array::<8>(body, &mut cursor)?);
        let levels = read_u8(body, &mut cursor)?;
        let raw_sha256 = read_array::<32>(body, &mut cursor)?;
        let count = u32::from_le_bytes(read_array::<4>(body, &mut cursor)?) as usize;
        if count == 0 {
            return Err(CodecError::InvalidField("chunks").into());
        }
        fits(body, cursor, count.saturating_mul(40))?;
        let mut chunks = Vec::with_capacity(count);
        for expected_idx in 0..count {
            let index = u32::from_le_bytes(read_array::<4>(body, &mut cursor)?);
            if index as usize != expected_idx {
                return Err(CodecError::NonCanonical("chunk index").into());
            }
            let byte_len = u32::from_le_bytes(read_array::<4>(body, &mut cursor)?);
            if byte_len as usize > CHUNK_SIZE {
                return Err(CodecError::InvalidField("chunk.byte_len").into());
            }
            let digest = Digest::from_bytes(read_array::<32>(body, &mut cursor)?);
            chunks.push(ChunkRef {
                index,
                digest,
                byte_len,
            });
        }
        let provenance = match read_u8(body, &mut cursor)? {
            0 => None,
            1 => Some(RawProvenance {
                source_key: read_str(body, &mut cursor)?,
                parser_id: read_str(body, &mut cursor)?,
                parser_version: read_str(body, &mut cursor)?,
                locator: read_str(body, &mut cursor)?,
                retrieved_at_utc: read_str(body, &mut cursor)?,
            }),
            _ => return Err(CodecError::InvalidField("provenance flag").into()),
        };
        if cursor != body.len() {
            return Err(CodecError::TrailingBytes.into());
        }

        // Verify Merkle root matches chunk list.
        let (computed_root, computed_levels) = compute_root_from_chunks(&chunks);
        if computed_root != root || computed_levels != levels {
            return Err(CasFormatError::MerkleRootMismatch {
                expected: root,
                observed: computed_root,
            });
        }
        let sum_len: u64 = chunks.iter().map(|c| u64::from(c.byte_len)).sum();
        if sum_len != total_bytes {
            return Err(CodecError::InvalidField("total_bytes").into());
        }

        Ok(Self {
            root,
            total_bytes,
            levels,
            raw_sha256,
            chunks,
            provenance,
        })
    }

    /// Check every chunk `read` returns, in order, then the total length and the
    /// raw SHA-256. `visit` sees a chunk only after that chunk has passed.
    pub fn check_payload<E: From<CasFormatError>>(
        &self,
        mut read: impl FnMut(&ChunkRef) -> std::result::Result<Vec<u8>, E>,
        mut visit: impl FnMut(&[u8]) -> std::result::Result<(), E>,
    ) -> std::result::Result<(), E> {
        let length = || CasFormatError::Codec(CodecError::InvalidField("total_bytes"));
        let mut source_hash = hash::Sha256Hasher::new();
        let mut total_bytes = 0_u64;
        for chunk in &self.chunks {
            let bytes = read(chunk)?;
            chunk.check(&bytes)?;
            total_bytes = total_bytes
                .checked_add(u64::from(chunk.byte_len))
                .ok_or_else(length)?;
            source_hash.update(&bytes).map_err(|_| length())?;
            visit(&bytes)?;
        }
        if total_bytes != self.total_bytes {
            return Err(length().into());
        }
        let observed = source_hash.finalize();
        if observed != self.raw_sha256 {
            return Err(CasFormatError::RawSha256Mismatch {
                expected_hex: self.raw_sha256_hex(),
                observed_hex: bytes_to_hex(&observed),
            }
            .into());
        }
        Ok(())
    }
}

impl ClassifiedOutput for CasManifest {
    const OUTPUT_CLASS: OutputClass = OutputClass::BitwisePortable;
}

/// OB-SEAL obligation lifecycle state (§39.4, §39.7).
/// Conservation invariant: `reserved == committed + aborted + live`.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum ObSealStatus {
    Live,
    Committed,
    Aborted,
}

impl ObSealStatus {
    pub const fn as_u8(self) -> u8 {
        match self {
            Self::Live => 1,
            Self::Committed => 2,
            Self::Aborted => 3,
        }
    }

    pub const fn from_u8(v: u8) -> Option<Self> {
        match v {
            1 => Some(Self::Live),
            2 => Some(Self::Committed),
            3 => Some(Self::Aborted),
            _ => None,
        }
    }
}

impl ClassifiedOutput for ObSealStatus {
    const OUTPUT_CLASS: OutputClass = OutputClass::Exact;
}

/// Journal entry for one `OB-SEAL` staged set.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ObSealRecord {
    pub obligation_id: String,
    pub root: Digest,
    pub chunks: Vec<Digest>,
    pub status: ObSealStatus,
}

impl ObSealRecord {
    pub fn encode_frame(&self) -> Result<Vec<u8>> {
        let mut body = Vec::new();
        write_str(&mut body, &self.obligation_id);
        body.extend_from_slice(self.root.as_bytes());
        body.push(self.status.as_u8());
        body.extend_from_slice(&(self.chunks.len() as u32).to_le_bytes());
        for c in &self.chunks {
            body.extend_from_slice(c.as_bytes());
        }
        Ok(frame::encode(
            FMT_CAS_JOURNAL_KIND,
            CAS_VERSION_POLICY.current(),
            &body,
            MAX_MANIFEST_BYTES,
        )?)
    }

    pub fn decode_frame(bytes: &[u8]) -> Result<Self> {
        let f = frame::decode(
            bytes,
            FMT_CAS_JOURNAL_KIND,
            CAS_VERSION_POLICY,
            MAX_MANIFEST_BYTES,
        )?;
        let mut cursor = 0usize;
        let obligation_id = read_str(f.body, &mut cursor)?;
        let root = Digest::from_bytes(read_array::<32>(f.body, &mut cursor)?);
        let status = ObSealStatus::from_u8(read_u8(f.body, &mut cursor)?)
            .ok_or(CodecError::InvalidField("ob_seal_status"))?;
        let count = u32::from_le_bytes(read_array::<4>(f.body, &mut cursor)?) as usize;
        fits(f.body, cursor, count.saturating_mul(32))?;
        let mut chunks = Vec::with_capacity(count);
        for _ in 0..count {
            chunks.push(Digest::from_bytes(read_array::<32>(f.body, &mut cursor)?));
        }
        if cursor != f.body.len() {
            return Err(CodecError::TrailingBytes.into());
        }
        Ok(Self {
            obligation_id,
            root,
            chunks,
            status,
        })
    }
}

impl ClassifiedOutput for ObSealRecord {
    const OUTPUT_CLASS: OutputClass = OutputClass::BitwisePortable;
}

/// Refuse a declared count before allocating for it.
fn fits(body: &[u8], cursor: usize, needed: usize) -> std::result::Result<(), CodecError> {
    if needed > body.len().saturating_sub(cursor) {
        return Err(CodecError::Truncated {
            needed: cursor.saturating_add(needed),
            available: body.len(),
        });
    }
    Ok(())
}

fn read_u8(buf: &[u8], cursor: &mut usize) -> std::result::Result<u8, CodecError> {
    Ok(read_array::<1>(buf, cursor)?[0])
}

fn read_array<const N: usize>(
    buf: &[u8],
    cursor: &mut usize,
) -> std::result::Result<[u8; N], CodecError> {
    let end = cursor.saturating_add(N);
    if end > buf.len() {
        return Err(CodecError::Truncated {
            needed: end,
            available: buf.len(),
        });
    }
    let mut out = [0u8; N];
    out.copy_from_slice(&buf[*cursor..end]);
    *cursor = end;
    Ok(out)
}

fn write_str(out: &mut Vec<u8>, s: &str) {
    out.extend_from_slice(&(s.len() as u32).to_le_bytes());
    out.extend_from_slice(s.as_bytes());
}

fn read_str(buf: &[u8], cursor: &mut usize) -> std::result::Result<String, CodecError> {
    let len = u32::from_le_bytes(read_array::<4>(buf, cursor)?) as usize;
    fits(buf, *cursor, len)?;
    let end = *cursor + len;
    let s = std::str::from_utf8(&buf[*cursor..end])
        .map_err(|_| CodecError::InvalidUtf8)?
        .to_owned();
    *cursor = end;
    Ok(s)
}
