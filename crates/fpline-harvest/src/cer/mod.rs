//! Exact, bounded parsing of CER gas and monthly oil/apportionment CSV captures,
//! with immutable as-of selection for gas and monthly oil history.
//!
//! Inputs are already acquired bytes and source-owner admissions. These pure
//! constructors do not fetch, authenticate publication, grant rights, or admit
//! an operational boundary. GJ/d stays the reported daily energy statistic;
//! no elapsed-second multiplier, float conversion or point-name alias is used.
mod apportionment;
mod csv;
mod history;
mod monthly;
mod oil;
mod parse;

pub use apportionment::{
    CER_APPORTIONMENT_PARSER_ID, CerApportionmentRow, CerApportionmentSchema,
    CerApportionmentSnapshot,
};
pub use monthly::{CerMonthlyDateConvention, CerMonthlySeriesKey};
pub use oil::{
    CER_OIL_PARSER_ID, CER_OIL_SERIES_FIELD, CerOilDecision, CerOilHistory, CerOilPanelRequest, CerOilRow, CerOilSchema,
    CerOilSeriesSnapshot, CerOilSnapshot, MAX_CER_OIL_SERIES_KEYS,
};

use fpline_claim::{
    ClaimError, FilingAdmission, FilingDecisionScope, RecordError, ScopeId, SourceSha256,
};
use fpline_core::{Digest, hash::hash};
use fpline_time::{AvailabilityTime, CivilDate, Instant};
use fpline_units::Rational;
pub use history::{
    CerCoverageDayState, CerCoverageGap, CerCoverageQuantity, CerCoverageRead, CerCoverageRequest,
    CerCoverageView, CerCoverageWitness, CerDayCoverage, CerSliceDay, CerSliceRead, CerSliceUse,
    CerValidatedSlice, CerGasHistory, CerLastAvailable,
    CerPublication, CerSeriesSnapshot, CerVintageChange, CerVintageDayDiff, CerVintageDayState,
    CerVintageDiffRequest, CerVintageDiffView, CerVintageEndpoint, CerVintageObservation,
    MAX_CER_COVERAGE_DAYS, MAX_CER_VINTAGE_DIFF_DAYS,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt,
    ops::Range,
};

pub const CER_GAS_PARSER_ID: &str = "cer.gas-csv@1";
/// Exact disclosure field for a series with original CSV text and provenance.
pub const CER_GAS_SERIES_FIELD: &str = "cer.gas.series";
pub const MAX_CER_BYTES: usize = 64 * 1024 * 1024;
pub const MAX_CER_ROWS: usize = 500_000;
pub const MAX_CER_COLUMNS: usize = 128;
pub const MAX_CER_FIELD_BYTES: usize = 16 * 1024;
pub const MAX_CER_VINTAGES: usize = 4096;
pub const MAX_CER_HISTORY_ROWS: usize = 1_000_000;

const REQUIRED: &[&str] = &[
    "Date",
    "Company",
    "Pipeline",
    "Key Point",
    "Direction Of Flow",
    "Trade Type",
    "Throughput (1000 m3/d)",
    "Throughput (GJ/d)",
];

/// A pinned source-schema handoff. An unknown header never silently becomes a
/// familiar profile; custom profiles must pin their complete exact header list.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CerGasSchema {
    id: ScopeId,
    source: SourceSha256,
    headers: Vec<String>,
    digest: Digest,
}
impl CerGasSchema {
    pub fn new(id: ScopeId, source: SourceSha256, headers: Vec<String>) -> Result<Self, CerError> {
        if headers.is_empty() || headers.len() > MAX_CER_COLUMNS {
            return Err(CerError::Limit);
        }
        let mut unique = BTreeSet::new();
        for header in &headers {
            if header.is_empty()
                || header.len() > 256
                || header.chars().any(char::is_control)
                || !unique.insert(header.as_str())
            {
                return Err(CerError::SchemaDrift);
            }
        }
        if REQUIRED.iter().any(|name| !unique.contains(name)) {
            return Err(CerError::SchemaDrift);
        }
        let mut bytes = b"fpline.cer-gas-schema/1\0".to_vec();
        put_text(&mut bytes, id.as_str());
        bytes.extend_from_slice(source.as_bytes());
        bytes.extend_from_slice(&(headers.len() as u64).to_le_bytes());
        for header in &headers {
            put_text(&mut bytes, header);
        }
        Ok(Self {
            id,
            source,
            headers,
            digest: hash(&bytes),
        })
    }
    /// Actual fourteen-column CER gas profile used by Mainline, Foothills and
    /// Alliance. The schema evidence source is supplied by its admitting owner.
    pub fn published_gas_v1(source: SourceSha256) -> Result<Self, CerError> {
        Self::new(
            ScopeId::parse("cer.gas.headers.v1")?,
            source,
            [
                "Date",
                "Day",
                "Month",
                "Year",
                "Company",
                "Pipeline",
                "Key Point",
                "Latitude",
                "Longitude",
                "Direction Of Flow",
                "Trade Type",
                "Capacity (1000 m3/d)",
                "Throughput (1000 m3/d)",
                "Throughput (GJ/d)",
            ]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        )
    }
    pub fn id(&self) -> &ScopeId {
        &self.id
    }
    pub const fn source(&self) -> SourceSha256 {
        self.source
    }
    pub fn headers(&self) -> &[String] {
        &self.headers
    }
    pub const fn fingerprint(&self) -> Digest {
        self.digest
    }
}

/// The source owner authenticates these inputs. `revision` is the admitted
/// issuer order backed by `revision_source`, never a sort of retrieval times.
/// Publication uncertainty is independent of both retrieval and admission.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CerCapture {
    pub source_key: String,
    pub source_sha256: SourceSha256,
    pub revision: u64,
    pub revision_source: SourceSha256,
    pub publication: AvailabilityTime,
    pub publication_source: SourceSha256,
    pub retrieved_at: Instant,
    pub scope: FilingDecisionScope,
    pub admission: FilingAdmission,
}

/// Full exact source identity. Case, whitespace, quoted CRLF, trade direction
/// and optional commodity/product columns are preserved, never normalized.
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct CerSeriesKey {
    pub company: String,
    pub pipeline: String,
    pub point: String,
    pub direction: String,
    pub trade_type: String,
    pub commodity: Option<String>,
    pub product: Option<String>,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CerQuantityUnit {
    ThousandCubicMetresPerDay,
    GigajoulesPerDay,
    /// A unit fraction exactly as published: `0.19` is nineteen percent. CER's
    /// `apportionment.csv` reports apportionment this way under the header
    /// `Apportionment Percentage` (1,196 values in 0.0..=0.99 on 2026-12-23), so the
    /// value is never read as percentage points.
    Fraction,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CerField {
    pub value: String,
    pub raw_token: String,
    pub span: Range<usize>,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CerDecimal {
    value: Rational,
    raw_token: String,
    source_text: String,
    unit: CerQuantityUnit,
}
impl CerDecimal {
    pub const fn value(&self) -> Rational {
        self.value
    }
    pub fn raw_token(&self) -> &str {
        &self.raw_token
    }
    pub fn source_text(&self) -> &str {
        &self.source_text
    }
    pub const fn unit(&self) -> CerQuantityUnit {
        self.unit
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CerGasRow {
    pub date: CivilDate,
    pub key: CerSeriesKey,
    pub volume: Option<CerDecimal>,
    pub energy: Option<CerDecimal>,
    pub capacity_volume: Option<CerDecimal>,
    pub capacity_energy: Option<CerDecimal>,
    /// One-based data record number, not the physical line number.
    pub record: u64,
    pub locator: String,
    pub fields: BTreeMap<String, CerField>,
}

/// A parse of caller-owned bytes. All fields are immutable; disclosure from a
/// history uses the current guard. Debug deliberately withholds source content.
#[derive(Clone, Eq, PartialEq)]
pub struct CerGasSnapshot {
    schema: CerGasSchema,
    capture: CerCapture,
    rows: Vec<CerGasRow>,
    digest: Digest,
}
impl fmt::Debug for CerGasSnapshot {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CerGasSnapshot").finish_non_exhaustive()
    }
}
impl CerGasSnapshot {
    pub fn schema(&self) -> &CerGasSchema {
        &self.schema
    }
    pub fn capture(&self) -> &CerCapture {
        &self.capture
    }
    pub fn rows(&self) -> &[CerGasRow] {
        &self.rows
    }
    pub const fn fingerprint(&self) -> Digest {
        self.digest
    }
    pub fn material_sources(&self) -> BTreeSet<SourceSha256> {
        BTreeSet::from([
            self.capture.source_sha256,
            self.schema.source,
            self.capture.revision_source,
            self.capture.publication_source,
        ])
    }
}

/// A convention is an explicit, source-backed mapping; point names alone do
/// not establish fixed or daily heat basis. Reported energy is never replaced.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CerHeatBasis {
    Fixed {
        gj_per_thousand_m3: Rational,
        source: SourceSha256,
    },
    Daily {
        source: SourceSha256,
    },
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CerHeatException {
    pub source_sha256: SourceSha256,
    pub key: CerSeriesKey,
    pub date: CivilDate,
    pub record: u64,
    pub evidence: SourceSha256,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CerHeatDisposition {
    FixedComparison {
        expected_gj: Rational,
        reported_gj: Rational,
        signed_delta_gj: Rational,
        within_point_zero_one: bool,
    },
    ListedException {
        evidence: SourceSha256,
    },
    Daily {
        implied_gj_per_thousand_m3: Option<Rational>,
    },
    MissingObservation,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CerHeatCheck {
    pub source_sha256: SourceSha256,
    pub key: CerSeriesKey,
    pub basis: CerHeatBasis,
    pub rows: Vec<(u64, CivilDate, CerHeatDisposition)>,
}

/// Bounded diagnostics carry no downloaded source text.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CerError {
    Limit,
    InvalidCsv,
    SchemaDrift,
    InvalidDate,
    InvalidNumber,
    DigestMismatch,
    InvalidCapture,
    SourceMismatch,
    Conflicted,
    AvailabilityLookahead,
    NoObservation,
    NoSourceCard,
    StaleSource,
    InvalidHeatBasis,
    Arithmetic,
    GrantConditionsExceeded,
    Record(RecordError),
}
impl CerError {
    pub const fn refusal_code(&self) -> Option<u16> {
        match self {
            Self::SchemaDrift => Some(242),
            Self::DigestMismatch | Self::SourceMismatch => Some(247),
            Self::Conflicted => Some(207),
            Self::AvailabilityLookahead => Some(208),
            Self::NoObservation => Some(201),
            Self::NoSourceCard => Some(240),
            Self::StaleSource => Some(241),
            Self::GrantConditionsExceeded => Some(344),
            Self::Record(error) => error.refusal_code(),
            _ => None,
        }
    }
}
impl From<RecordError> for CerError {
    fn from(value: RecordError) -> Self {
        Self::Record(value)
    }
}
impl From<ClaimError> for CerError {
    fn from(value: ClaimError) -> Self {
        Self::Record(value.into())
    }
}
impl From<fpline_units::UnitError> for CerError {
    fn from(_: fpline_units::UnitError) -> Self {
        Self::Arithmetic
    }
}
impl fmt::Display for CerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "CER gas: {self:?}")
    }
}
impl std::error::Error for CerError {}

fn put_text(out: &mut Vec<u8>, value: &str) {
    out.extend_from_slice(&(value.len() as u64).to_le_bytes());
    out.extend_from_slice(value.as_bytes());
}
fn put_availability(out: &mut Vec<u8>, value: AvailabilityTime) {
    match value {
        AvailabilityTime::Unknown => out.push(0),
        AvailabilityTime::Supported(time) => {
            out.push(1);
            out.extend_from_slice(&time.earliest().unix_seconds().to_le_bytes());
            out.extend_from_slice(&time.latest().unix_seconds().to_le_bytes());
        }
    }
}
