//! Bounded, versioned durable codecs (BD-013).
//!
//! This crate defines wire representations. Domain registration, units, currency
//! semantics, evidence admission and authority belong to the consuming crates.
#![forbid(unsafe_code)]

pub mod allocation;
/// FMT-CAS-1 manifests and OB-SEAL journal records.
pub mod cas;
pub mod decision_header;
pub mod erb;
pub mod frame;
pub mod hex;
pub mod http_endpoint;
/// FMT-CAS-1 chunking and its fanout-16 tree.
pub mod merkle;
pub mod outbox;
pub mod qty;
pub mod testlog;
pub mod trench_m1;
/// Bounded source-document XML with namespaces and exact byte locations.
pub mod xml;
/// Bounded source-document JSON with exact number spellings.
pub mod json {
    pub use crate::testlog::{
        MAX_RECORD_BYTES as MAX_BYTES, Value, encode_sorted_json as encode_sorted,
        parse_source_json as parse,
    };
}
/// UTF-8 NFC normalization predicate (`BD-013`).
pub mod unicode;

pub use qty::QtyParts;

use std::fmt;

/// A malformed record is always an error; it is never interpreted as empty data.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CodecError {
    BadMagic,
    WrongKind { expected: u16, observed: u16 },
    UnsupportedVersion { observed: u16, current: u16 },
    ArchivedDecoderRequired { observed: u16, oldest_live: u16 },
    InvalidVersionPolicy,
    Truncated { needed: usize, available: usize },
    LengthLimit { declared: usize, maximum: usize },
    TrailingBytes,
    Checksum { expected: u32, observed: u32 },
    InvalidField(&'static str),
    NonCanonical(&'static str),
    DuplicateKey,
    InvalidUtf8,
    InvalidJson { offset: usize },
    DepthLimit,
    MissingField(&'static str),
}

impl fmt::Display for CodecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BadMagic => f.write_str("bad FPLN magic"),
            Self::WrongKind { expected, observed } => write!(
                f,
                "wrong format kind: expected {expected}, observed {observed}"
            ),
            Self::UnsupportedVersion { observed, current } => write!(
                f,
                "unsupported version {observed}; current version is {current}"
            ),
            Self::ArchivedDecoderRequired {
                observed,
                oldest_live,
            } => write!(
                f,
                "version {observed} requires an archived decoder (oldest live {oldest_live})"
            ),
            Self::InvalidVersionPolicy => f.write_str("invalid version policy"),
            Self::Truncated { needed, available } => {
                write!(f, "truncated record: need {needed} bytes, have {available}")
            }
            Self::LengthLimit { declared, maximum } => {
                write!(f, "declared length {declared} exceeds limit {maximum}")
            }
            Self::TrailingBytes => f.write_str("trailing bytes after a complete record"),
            Self::Checksum { expected, observed } => write!(
                f,
                "CRC32C mismatch: expected {expected:08x}, observed {observed:08x}"
            ),
            Self::InvalidField(field) => write!(f, "invalid field: {field}"),
            Self::NonCanonical(field) => write!(f, "noncanonical encoding: {field}"),
            Self::DuplicateKey => f.write_str("duplicate canonical key"),
            Self::InvalidUtf8 => f.write_str("invalid UTF-8"),
            Self::InvalidJson { offset } => write!(f, "invalid JSON at byte {offset}"),
            Self::DepthLimit => f.write_str("maximum JSON depth exceeded"),
            Self::MissingField(field) => write!(f, "missing required field: {field}"),
        }
    }
}

impl std::error::Error for CodecError {}

/// Sort a set by its canonical byte key, refusing duplicate identities.
///
/// This helper makes arrival order irrelevant without silently dropping records.
pub fn canonical_set<T, F>(items: Vec<T>, key: F) -> Result<Vec<T>, CodecError>
where
    F: Fn(&T) -> Vec<u8>,
{
    let mut keyed: Vec<_> = items.into_iter().map(|item| (key(&item), item)).collect();
    keyed.sort_by(|left, right| left.0.cmp(&right.0));
    if keyed.windows(2).any(|pair| pair[0].0 == pair[1].0) {
        return Err(CodecError::DuplicateKey);
    }
    Ok(keyed.into_iter().map(|(_, item)| item).collect())
}

/// Canonical floating fields use the single rule owned by `fpline-core`.
pub fn encode_f64(value: f64) -> Result<[u8; 8], CodecError> {
    fpline_core::numeric::CanonicalF64::new(value)
        .map(|value| value.to_le_bytes())
        .map_err(|_| CodecError::NonCanonical("float"))
}

pub fn decode_f64(bytes: [u8; 8]) -> Result<f64, CodecError> {
    fpline_core::numeric::CanonicalF64::from_le_bytes(bytes)
        .map(|value| value.get())
        .map_err(|_| CodecError::NonCanonical("float"))
}
