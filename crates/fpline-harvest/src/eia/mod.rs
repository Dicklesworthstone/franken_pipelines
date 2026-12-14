//! BD-058: bounded readers for already acquired EIA source documents.
//!
//! A parsed report describes the supplied bytes. It does not authenticate a
//! publisher, grant access, establish first public availability, or admit an
//! observation to a decision cut. In particular, the WNGSR display uses a civil
//! `eastern time` label, while manifest clocks carry explicit numeric offsets.
//! Neither is a substitute for the acquisition owner's publication evidence.
mod csv;
mod history;
mod manifest;
mod wngsr;

pub use history::{
    MAX_WNGSR_CAPTURES, MAX_WNGSR_HISTORY_BYTES, WNGSR_SERIES_FIELD,
    WngsrCapture, WngsrChangeSeriesView, WngsrHistory, WngsrHistoryError, WngsrPublication,
    WngsrSelectedChange, WngsrSelectedObservation, WngsrSeriesView, WngsrSnapshot, WngsrVintagePolicy,
    history_fingerprint,
};
pub use manifest::{
    BulkDataset, BulkManifest, EiaTimestamp, M0_BULK_DATASETS,
};
pub use wngsr::{
    ReportNumber, UnavailableNumber, WngsrMeasure, WngsrObservation, WngsrRegion,
    WngsrRelease, WngsrReport, WngsrRole, WngsrRow, WngsrUnit,
};

use fpline_claim::SourceSha256;
use fpline_core::{Digest, hash::{hash, sha256_bytes}};
use std::{fmt, ops::Range};

pub const WNGSR_PARSER_ID: &str = "eia.wngsr-report-csv@1";
pub const BULK_MANIFEST_PARSER_ID: &str = "eia.bulk-manifest-json@1";
pub const MAX_EIA_BYTES: usize = 1024 * 1024;
pub const MAX_EIA_FIELD_BYTES: usize = 16 * 1024;
pub const MAX_EIA_CSV_COLUMNS: usize = 32;
pub const MAX_EIA_CSV_RECORDS: usize = 64;
pub const MAX_EIA_DATASETS: usize = 512;

/// A source token and its exact byte interval in the original UTF-8 CSV.
/// Decoding a quoted field never changes the preserved `raw_token` or span.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EiaField {
    pub value: String,
    pub raw_token: String,
    pub bytes: Range<usize>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EiaCsvRecord {
    /// One-based physical CSV record, including metadata and header records.
    pub record: u32,
    pub fields: Vec<EiaField>,
    pub bytes: Range<usize>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum EiaError {
    Limit,
    DigestMismatch,
    InvalidCsv,
    InvalidJson,
    SchemaDrift,
    InvalidDate,
    InvalidTimestamp,
    InvalidNumber,
    DuplicateRegion,
    IncompleteRegions,
    DuplicateDataset,
    MissingDataset,
    UnsafeArchiveUrl,
    AnnotatedValue,
}
impl EiaError {
    pub const fn refusal_code(&self) -> u16 {
        match self {
            Self::DigestMismatch => 247,
            _ => 242,
        }
    }
}
impl fmt::Display for EiaError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Limit => "EIA source exceeds reader resource limits",
            Self::DigestMismatch => "EIA source bytes differ from their SHA-256 pin",
            Self::InvalidCsv => "malformed EIA CSV source",
            Self::InvalidJson => "malformed EIA JSON source",
            Self::SchemaDrift => "EIA source does not match the supported report schema",
            Self::InvalidDate => "invalid or inconsistent EIA reporting date",
            Self::InvalidTimestamp => "invalid or ambiguous EIA source timestamp",
            Self::InvalidNumber => "unrepresentable or malformed EIA reported number",
            Self::DuplicateRegion => "EIA WNGSR region occurs more than once",
            Self::IncompleteRegions => "EIA WNGSR regional roster is incomplete",
            Self::DuplicateDataset => "EIA manifest contains a duplicate object key",
            Self::MissingDataset => "EIA manifest omits a requested bulk dataset",
            Self::UnsafeArchiveUrl => "EIA bulk descriptor is outside the supported archive endpoint profile",
            Self::AnnotatedValue => "EIA numeric use requires interpretation of the retained source annotation",
        })
    }
}
impl std::error::Error for EiaError {}

fn check_bytes(bytes: &[u8], expected: SourceSha256) -> Result<(), EiaError> {
    if bytes.is_empty() || bytes.len() > MAX_EIA_BYTES {
        return Err(EiaError::Limit);
    }
    if sha256_bytes(bytes) != *expected.as_bytes() {
        return Err(EiaError::DigestMismatch);
    }
    Ok(())
}

/// Implementation identity for reproducible source parsing. This is not a
/// qualification receipt or proof of an independent oracle.
pub fn parser_fingerprint() -> Digest {
    let mut bytes = b"fpline.eia-readers/1\0".to_vec();
    for source in [include_str!("mod.rs"), include_str!("csv.rs"),
        include_str!("wngsr.rs"), include_str!("manifest.rs")] {
        bytes.extend_from_slice(hash(source.as_bytes()).as_bytes());
    }
    hash(&bytes)
}

fn source_fingerprint(parser: &str, source: SourceSha256) -> Digest {
    let mut bytes = b"fpline.eia-source/1\0".to_vec();
    bytes.extend_from_slice(parser.as_bytes());
    bytes.push(0);
    bytes.extend_from_slice(source.as_bytes());
    bytes.extend_from_slice(parser_fingerprint().as_bytes());
    hash(&bytes)
}
