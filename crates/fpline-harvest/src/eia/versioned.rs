//! Explicit compiled-version dispatch. A fingerprint identifies actual retained
//! parsing code, never a promise that whatever code is current is compatible.
use super::{
    parser_v1, parser_v2, EiaCsvRecord, EiaError, EiaField, ReportNumber, UnavailableNumber,
    WngsrMeasure, WngsrObservation, WngsrRegion, WngsrRelease, WngsrRole, WngsrRow, WngsrUnit,
};
use fpline_claim::SourceSha256;
use fpline_core::Digest;
use fpline_time::CivilDate;
use std::fmt;

/// Preserved implementation revisions of the EIA reader profile. Both accept
/// the same wire schema; the historical public-export change nevertheless
/// changed the implementation pin already recorded in durable admissions.
///
/// `mod.rs`, `csv.rs`, `wngsr.rs` and `manifest.rs` in each directory are exact
/// Git blobs from `source_commit()`. Each archived parser computes its original
/// fingerprint and source digest itself. The history export shim is not parsing
/// code and was never included in the original four-file parser identity.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EiaParserVersion { V1, V2 }
impl EiaParserVersion {
    pub const CURRENT: Self = Self::V2;
    pub const SUPPORTED: [Self; 2] = [Self::V1, Self::V2];

    pub const fn source_commit(self) -> &'static str {
        match self {
            Self::V1 => "f6cc8b3fcf3e848f99a0e61a039b11edafde87ab",
            Self::V2 => "c8578180c3bb8213dcb085fbad30dc43530da109",
        }
    }
    pub fn fingerprint(self) -> Digest {
        match self {
            Self::V1 => parser_v1::parser_fingerprint(),
            Self::V2 => parser_v2::parser_fingerprint(),
        }
    }
    /// Only implementations compiled into this binary can be selected. No
    /// caller-supplied hash aliases current code or bypasses a reparse check.
    pub fn from_fingerprint(fingerprint: Digest) -> Option<Self> {
        Self::SUPPORTED.into_iter().find(|version| version.fingerprint() == fingerprint)
    }
}

/// The full result of one actual versioned parse. Normalization only translates
/// equivalent Rust types from the preserved modules; no token, byte span,
/// annotation, source digest or parser-computed fingerprint is recomputed.
#[derive(Clone, Eq, PartialEq)]
pub struct WngsrReport {
    parser: EiaParserVersion,
    source: SourceSha256,
    raw: Vec<u8>,
    release: WngsrRelease,
    next_release: CivilDate,
    current_week: CivilDate,
    previous_week: CivilDate,
    year_ago: CivilDate,
    five_year_range: (i32, i32),
    rows: Vec<WngsrRow>,
    records: Vec<EiaCsvRecord>,
    digest: Digest,
}
impl fmt::Debug for WngsrReport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WngsrReport").finish_non_exhaustive()
    }
}
impl WngsrReport {
    pub fn parse(bytes: &[u8], expected_sha256: SourceSha256) -> Result<Self, EiaError> {
        Self::parse_with_parser(bytes, expected_sha256, EiaParserVersion::CURRENT)
    }

    /// Re-run an explicitly retained parser over the exact SHA-256-pinned
    /// bytes. Selecting an old implementation never authenticates old source
    /// availability or manufactures an earlier admission coordinate.
    pub fn parse_with_parser(
        bytes: &[u8], expected_sha256: SourceSha256, parser: EiaParserVersion,
    ) -> Result<Self, EiaError> {
        match parser {
            EiaParserVersion::V1 => {
                let report = parser_v1::WngsrReport::parse(bytes, expected_sha256).map_err(legacy_error)?;
                Ok(Self { parser, source: report.source_sha256(), raw: report.source_bytes().to_vec(),
                    release: WngsrRelease { reported_at: report.release().reported_at,
                        timezone_label: report.release().timezone_label.clone(),
                        source_field: legacy_field(&report.release().source_field) },
                    next_release: report.next_release(), current_week: report.current_week(),
                    previous_week: report.previous_week(), year_ago: report.year_ago_date(),
                    five_year_range: report.five_year_range(), rows: report.rows().iter().map(legacy_row).collect(),
                    records: report.source_records().iter().map(legacy_record).collect(), digest: report.fingerprint() })
            }
            EiaParserVersion::V2 => {
                let report = parser_v2::WngsrReport::parse(bytes, expected_sha256)?;
                Ok(Self { parser, source: report.source_sha256(), raw: report.source_bytes().to_vec(),
                    release: report.release().clone(), next_release: report.next_release(),
                    current_week: report.current_week(), previous_week: report.previous_week(),
                    year_ago: report.year_ago_date(), five_year_range: report.five_year_range(),
                    rows: report.rows().to_vec(), records: report.source_records().to_vec(), digest: report.fingerprint() })
            }
        }
    }
    pub const fn parser_version(&self) -> EiaParserVersion { self.parser }
    pub const fn source_sha256(&self) -> SourceSha256 { self.source }
    pub const fn fingerprint(&self) -> Digest { self.digest }
    pub fn source_bytes(&self) -> &[u8] { &self.raw }
    pub fn release(&self) -> &WngsrRelease { &self.release }
    pub const fn next_release(&self) -> CivilDate { self.next_release }
    pub const fn current_week(&self) -> CivilDate { self.current_week }
    pub const fn previous_week(&self) -> CivilDate { self.previous_week }
    pub const fn year_ago_date(&self) -> CivilDate { self.year_ago }
    pub const fn five_year_range(&self) -> (i32, i32) { self.five_year_range }
    pub fn rows(&self) -> &[WngsrRow] { &self.rows }
    pub fn row(&self, region: WngsrRegion) -> Option<&WngsrRow> {
        self.rows.iter().find(|row| row.region == region)
    }
    pub fn source_records(&self) -> &[EiaCsvRecord] { &self.records }
    pub fn stock_observations(&self) -> impl Iterator<Item = WngsrObservation<'_>> {
        self.rows.iter().flat_map(move |row| [
            WngsrObservation { region: row.region, week_ending: self.current_week,
                role: WngsrRole::CurrentWeek, working_gas: &row.current_stock, source_sha256: self.source },
            WngsrObservation { region: row.region, week_ending: self.previous_week,
                role: WngsrRole::PreviousWeek, working_gas: &row.previous_stock, source_sha256: self.source },
        ])
    }
}

fn legacy_field(field: &parser_v1::EiaField) -> EiaField {
    EiaField { value: field.value.clone(), raw_token: field.raw_token.clone(), bytes: field.bytes.clone() }
}
fn legacy_record(record: &parser_v1::EiaCsvRecord) -> EiaCsvRecord {
    EiaCsvRecord { record: record.record, fields: record.fields.iter().map(legacy_field).collect(),
        bytes: record.bytes.clone() }
}
fn legacy_measure(measure: &parser_v1::WngsrMeasure) -> WngsrMeasure {
    let number = match measure.number {
        parser_v1::ReportNumber::Exact { value, decimal_places } => ReportNumber::Exact { value, decimal_places },
        parser_v1::ReportNumber::Unavailable(value) => ReportNumber::Unavailable(match value {
            parser_v1::UnavailableNumber::Blank => UnavailableNumber::Blank,
            parser_v1::UnavailableNumber::NotAvailable => UnavailableNumber::NotAvailable,
            parser_v1::UnavailableNumber::Dash => UnavailableNumber::Dash,
        }),
    };
    WngsrMeasure { number, unit: match measure.unit {
        parser_v1::WngsrUnit::BillionCubicFeet => WngsrUnit::BillionCubicFeet,
        parser_v1::WngsrUnit::Percent => WngsrUnit::Percent,
    }, field: legacy_field(&measure.field), annotations: measure.annotations.each_ref().map(legacy_field),
        locator: measure.locator.clone() }
}
fn legacy_row(row: &parser_v1::WngsrRow) -> WngsrRow {
    let region = match row.region {
        parser_v1::WngsrRegion::East => WngsrRegion::East,
        parser_v1::WngsrRegion::Midwest => WngsrRegion::Midwest,
        parser_v1::WngsrRegion::Mountain => WngsrRegion::Mountain,
        parser_v1::WngsrRegion::Pacific => WngsrRegion::Pacific,
        parser_v1::WngsrRegion::SouthCentral => WngsrRegion::SouthCentral,
        parser_v1::WngsrRegion::SouthCentralSalt => WngsrRegion::SouthCentralSalt,
        parser_v1::WngsrRegion::SouthCentralNonsalt => WngsrRegion::SouthCentralNonsalt,
        parser_v1::WngsrRegion::Lower48 => WngsrRegion::Lower48,
    };
    WngsrRow { region, current_stock: legacy_measure(&row.current_stock),
        previous_stock: legacy_measure(&row.previous_stock), net_change: legacy_measure(&row.net_change),
        implied_flow: legacy_measure(&row.implied_flow), year_ago_stock: legacy_measure(&row.year_ago_stock),
        year_ago_percent_change: legacy_measure(&row.year_ago_percent_change),
        five_year_average_stock: legacy_measure(&row.five_year_average_stock),
        five_year_percent_change: legacy_measure(&row.five_year_percent_change),
        source_record: legacy_record(&row.source_record) }
}
fn legacy_error(error: parser_v1::EiaError) -> EiaError {
    match error {
        parser_v1::EiaError::Limit => EiaError::Limit,
        parser_v1::EiaError::DigestMismatch => EiaError::DigestMismatch,
        parser_v1::EiaError::InvalidCsv => EiaError::InvalidCsv,
        parser_v1::EiaError::InvalidJson => EiaError::InvalidJson,
        parser_v1::EiaError::SchemaDrift => EiaError::SchemaDrift,
        parser_v1::EiaError::InvalidDate => EiaError::InvalidDate,
        parser_v1::EiaError::InvalidTimestamp => EiaError::InvalidTimestamp,
        parser_v1::EiaError::InvalidNumber => EiaError::InvalidNumber,
        parser_v1::EiaError::DuplicateRegion => EiaError::DuplicateRegion,
        parser_v1::EiaError::IncompleteRegions => EiaError::IncompleteRegions,
        parser_v1::EiaError::DuplicateDataset => EiaError::DuplicateDataset,
        parser_v1::EiaError::MissingDataset => EiaError::MissingDataset,
        parser_v1::EiaError::UnsafeArchiveUrl => EiaError::UnsafeArchiveUrl,
        parser_v1::EiaError::AnnotatedValue => EiaError::AnnotatedValue,
    }
}
