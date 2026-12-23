//! Monthly reported nominations and apportionment. A missing accepted quantity
//! is never reconstructed from original nominations or a published percentage.
use super::{
    monthly::{MonthlyKind, MonthlySchema, parse_rows, quantity},
    *,
};
use fpline_time::Month;

pub const CER_APPORTIONMENT_PARSER_ID: &str = "cer.apportionment-csv@1";

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CerApportionmentSchema(MonthlySchema);
impl CerApportionmentSchema {
    /// Pin a complete exact source-owner header and monthly date convention.
    /// This constructor supplies no official-source or historical qualification.
    pub fn new(
        id: ScopeId,
        source: SourceSha256,
        headers: Vec<String>,
        date_convention: CerMonthlyDateConvention,
    ) -> Result<Self, CerError> {
        MonthlySchema::new(
            id,
            source,
            headers,
            date_convention,
            MonthlyKind::Apportionment,
        )
        .map(Self)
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
pub struct CerApportionmentRow {
    pub date: CivilDate,
    pub month: Month,
    pub key: CerMonthlySeriesKey,
    pub original_nominations: Option<CerDecimal>,
    pub accepted_nominations: Option<CerDecimal>,
    pub available_capacity: Option<CerDecimal>,
    /// The published `Apportionment Percentage` column, which CER reports as a unit
    /// fraction: `0.085` is 8.5%. Kept exactly as reported, in `CerQuantityUnit::Fraction`.
    pub apportionment_fraction: Option<CerDecimal>,
    pub record: u64,
    pub locator: String,
    pub fields: BTreeMap<String, CerField>,
}

/// Immutable source parse. It makes no claim about a filed allocation rule or
/// shipper-level entitlement and establishes no permission to disclose bytes.
#[derive(Clone, Eq, PartialEq)]
pub struct CerApportionmentSnapshot {
    schema: CerApportionmentSchema,
    capture: CerCapture,
    rows: Vec<CerApportionmentRow>,
    digest: Digest,
}
impl fmt::Debug for CerApportionmentSnapshot {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CerApportionmentSnapshot")
            .finish_non_exhaustive()
    }
}
impl CerApportionmentSnapshot {
    pub fn parse(
        bytes: &[u8],
        schema: CerApportionmentSchema,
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
            rows.push(CerApportionmentRow {
                original_nominations: volume("Original Nominations (1000 m3/d)")?,
                accepted_nominations: volume("Accepted Nominations (1000 m3/d)")?,
                available_capacity: volume("Available Capacity (1000 m3/d)")?,
                apportionment_fraction: quantity(
                    &row.fields,
                    "Apportionment Percentage",
                    CerQuantityUnit::Fraction,
                )?,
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
    pub fn schema(&self) -> &CerApportionmentSchema {
        &self.schema
    }
    pub fn capture(&self) -> &CerCapture {
        &self.capture
    }
    pub fn rows(&self) -> &[CerApportionmentRow] {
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
