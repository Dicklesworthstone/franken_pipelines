//! Source-preserving monthly liquid throughput and capacity. Schema evidence is
//! supplied by the caller; no synthetic header is called a published profile.
use super::{
    monthly::{MonthlyKind, MonthlySchema, parse_rows, quantity},
    *,
};
use fpline_time::Month;

mod history;
pub use history::{CerOilDecision, CerOilHistory, CerOilPanelRequest, CerOilSeriesSnapshot, MAX_CER_OIL_SERIES_KEYS};

pub const CER_OIL_PARSER_ID: &str = "cer.oil-csv@1";
/// Exact disclosure field for monthly source rows and their original CSV text.
pub const CER_OIL_SERIES_FIELD: &str = "cer.oil.series";

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CerOilSchema(MonthlySchema);
impl CerOilSchema {
    /// Pin the complete exact header and monthly date convention. Supported
    /// numeric columns use the literal `1000 m3/d` unit in their column names.
    /// Additional columns are retained as original fields, never inferred.
    pub fn new(
        id: ScopeId,
        source: SourceSha256,
        headers: Vec<String>,
        date_convention: CerMonthlyDateConvention,
    ) -> Result<Self, CerError> {
        MonthlySchema::new(id, source, headers, date_convention, MonthlyKind::Oil).map(Self)
    }
    pub fn id(&self) -> &ScopeId {
        &self.0.id
    }
    pub const fn source(&self) -> SourceSha256 {
        self.0.source
    }
    pub fn headers(&self) -> &[String] {
        &self.0.headers
    }
    pub const fn date_convention(&self) -> CerMonthlyDateConvention {
        self.0.date_convention
    }
    pub const fn fingerprint(&self) -> Digest {
        self.0.digest
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CerOilRow {
    pub date: CivilDate,
    pub month: Month,
    pub key: CerMonthlySeriesKey,
    /// Reported daily-rate statistic for this month, not a monthly total.
    pub throughput: Option<CerDecimal>,
    pub available_capacity: Option<CerDecimal>,
    pub nameplate_capacity: Option<CerDecimal>,
    pub committed_capacity: Option<CerDecimal>,
    pub uncommitted_capacity: Option<CerDecimal>,
    pub record: u64,
    pub locator: String,
    pub fields: BTreeMap<String, CerField>,
}

/// Immutable parse of caller-owned bytes. This does not establish source
/// authority, current disclosure permission or eligibility for a decision cut.
#[derive(Clone, Eq, PartialEq)]
pub struct CerOilSnapshot {
    schema: CerOilSchema,
    capture: CerCapture,
    rows: Vec<CerOilRow>,
    digest: Digest,
}
impl fmt::Debug for CerOilSnapshot {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CerOilSnapshot").finish_non_exhaustive()
    }
}
impl CerOilSnapshot {
    pub fn parse(
        bytes: &[u8],
        schema: CerOilSchema,
        capture: CerCapture,
    ) -> Result<Self, CerError> {
        let (parsed, digest) = parse_rows(bytes, &schema.0, &capture)?;
        let mut rows = Vec::with_capacity(parsed.len());
        for row in parsed {
            let volume = |name| {
                quantity(
                    &row.fields,
                    name,
                    CerQuantityUnit::ThousandCubicMetresPerDay,
                )
            };
            rows.push(CerOilRow {
                throughput: volume("Throughput (1000 m3/d)")?,
                available_capacity: volume("Available Capacity (1000 m3/d)")?,
                nameplate_capacity: volume("Nameplate Capacity (1000 m3/d)")?,
                committed_capacity: volume("Committed Capacity (1000 m3/d)")?,
                uncommitted_capacity: volume("Uncommitted Capacity (1000 m3/d)")?,
                date: row.date,
                month: row.month,
                key: row.key,
                record: row.record,
                locator: row.locator,
                fields: row.fields,
            });
        }
        Ok(Self {
            schema,
            capture,
            rows,
            digest,
        })
    }
    pub fn schema(&self) -> &CerOilSchema {
        &self.schema
    }
    pub fn capture(&self) -> &CerCapture {
        &self.capture
    }
    pub fn rows(&self) -> &[CerOilRow] {
        &self.rows
    }
    pub const fn fingerprint(&self) -> Digest {
        self.digest
    }
    pub fn material_sources(&self) -> BTreeSet<SourceSha256> {
        BTreeSet::from([
            self.capture.source_sha256,
            self.schema.source(),
            self.capture.revision_source,
            self.capture.publication_source,
        ])
    }
}
