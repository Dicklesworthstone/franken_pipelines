//! BD-058: bounded, versioned readers for already acquired EIA documents.
//!
//! Parsing describes exact supplied bytes. It does not authenticate a publisher,
//! grant access, prove first public availability, or admit a decision observation.
//! The civil Eastern clock in a WNGSR report remains source-declared evidence.
//!
//! The two parser implementations below are compiled, byte-for-byte source
//! archives from real repository revisions. Their original four-file hash
//! construction remains intact. Public exports and history selection live in
//! this facade so extending an API cannot silently orphan durable parser pins.
mod history;
mod versioned;
// Archived source includes public exports and readers unused by one replay
// route. Keep it unedited: even adding lint attributes would change its pin.
#[allow(dead_code, unused_imports)]
mod parser_v1;
#[allow(dead_code, unused_imports)]
mod parser_v2;

pub use history::{
    MAX_WNGSR_CAPTURES, MAX_WNGSR_HISTORY_BYTES, WNGSR_SERIES_FIELD,
    WngsrCapture, WngsrChangeSeriesView, WngsrHistory, WngsrHistoryError, WngsrPublication,
    WngsrSelectedChange, WngsrSelectedObservation, WngsrSeriesView, WngsrSnapshot, WngsrVintagePolicy,
    history_fingerprint,
};
pub use parser_v2::{
    BULK_MANIFEST_PARSER_ID, BulkDataset, BulkManifest, EiaCsvRecord, EiaError, EiaField,
    EiaTimestamp, M0_BULK_DATASETS, MAX_EIA_BYTES, MAX_EIA_CSV_COLUMNS, MAX_EIA_CSV_RECORDS,
    MAX_EIA_DATASETS, MAX_EIA_FIELD_BYTES, ReportNumber, UnavailableNumber, WNGSR_PARSER_ID,
    WngsrMeasure, WngsrObservation, WngsrRegion, WngsrRelease, WngsrRole, WngsrRow, WngsrUnit,
};
pub use versioned::{EiaParserVersion, WngsrReport};

/// Identity of the compiled default parser, not a qualification receipt.
/// A parser change requires a new preserved implementation and version;
/// changing history or these exports does not mutate an existing parser pin.
pub fn parser_fingerprint() -> fpline_core::Digest {
    EiaParserVersion::CURRENT.fingerprint()
}
