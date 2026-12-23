//! Shared bounded monthly CSV mechanics. The admitted schema declares the date
//! convention; a daily row is never silently grouped into a calendar month.
use super::{csv::Reader, *};
use fpline_core::hash::sha256_bytes;
use fpline_time::Month;

/// Source-owner declaration for the date representing each monthly observation.
/// This is schema evidence, not an inferred publication or availability date.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CerMonthlyDateConvention {
    MonthStart,
    MonthEnd,
}

/// Exact source dimensions. An absent optional column differs from a declared
/// column with a blank token. Text is never trimmed, aliased or case-folded.
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct CerMonthlySeriesKey {
    pub company: String,
    pub pipeline: String,
    pub point: String,
    pub direction: Option<String>,
    pub trade_type: Option<String>,
    pub commodity: Option<String>,
    pub product: Option<String>,
    pub service: Option<String>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum MonthlyKind {
    Oil,
    Apportionment,
}
impl MonthlyKind {
    fn schema_domain(self) -> &'static [u8] {
        match self {
            Self::Oil => b"fpline.cer-oil-schema/1\0",
            Self::Apportionment => b"fpline.cer-apportionment-schema/1\0",
        }
    }
    fn snapshot_domain(self) -> &'static [u8] {
        match self {
            Self::Oil => b"fpline.cer-oil-snapshot/1\0",
            Self::Apportionment => b"fpline.cer-apportionment-snapshot/1\0",
        }
    }
    fn required(self) -> &'static [&'static str] {
        match self {
            Self::Oil => &[
                "Date",
                "Company",
                "Pipeline",
                "Key Point",
                "Direction Of Flow",
                "Trade Type",
                "Product",
                "Throughput (1000 m3/d)",
            ],
            Self::Apportionment => &[
                "Date",
                "Company",
                "Pipeline",
                "Key Point",
                "Original Nominations (1000 m3/d)",
                "Accepted Nominations (1000 m3/d)",
                "Apportionment Percentage",
            ],
        }
    }
    fn source_matches(self, key: &str) -> bool {
        match self {
            Self::Oil => key
                .strip_prefix("cer.throughput.")
                .is_some_and(|s| !s.is_empty()),
            Self::Apportionment => {
                key == "cer.apportionment"
                    || key
                        .strip_prefix("cer.apportionment.")
                        .is_some_and(|s| !s.is_empty())
            }
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct MonthlySchema {
    pub id: ScopeId,
    pub source: SourceSha256,
    pub headers: Vec<String>,
    pub date_convention: CerMonthlyDateConvention,
    pub digest: Digest,
    kind: MonthlyKind,
}
impl MonthlySchema {
    pub fn new(
        id: ScopeId,
        source: SourceSha256,
        headers: Vec<String>,
        date_convention: CerMonthlyDateConvention,
        kind: MonthlyKind,
    ) -> Result<Self, CerError> {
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
        if kind.required().iter().any(|name| !unique.contains(name)) {
            return Err(CerError::SchemaDrift);
        }
        let mut canonical = kind.schema_domain().to_vec();
        put_text(&mut canonical, id.as_str());
        canonical.extend_from_slice(source.as_bytes());
        canonical.push(match date_convention {
            CerMonthlyDateConvention::MonthStart => 0,
            CerMonthlyDateConvention::MonthEnd => 1,
        });
        canonical.extend_from_slice(&(headers.len() as u64).to_le_bytes());
        for header in &headers {
            put_text(&mut canonical, header);
        }
        Ok(Self {
            id,
            source,
            headers,
            date_convention,
            digest: hash(&canonical),
            kind,
        })
    }
}

pub(super) struct MonthlyRow {
    pub date: CivilDate,
    pub month: Month,
    pub key: CerMonthlySeriesKey,
    pub record: u64,
    pub locator: String,
    pub fields: BTreeMap<String, CerField>,
}

/// Parse the complete payload before returning any rows. Both exact and
/// conflicting duplicates of the full series/month key refuse with 207.
pub(super) fn parse_rows(
    bytes: &[u8],
    schema: &MonthlySchema,
    capture: &CerCapture,
) -> Result<(Vec<MonthlyRow>, Digest), CerError> {
    if bytes.len() > MAX_CER_BYTES {
        return Err(CerError::Limit);
    }
    if sha256_bytes(bytes) != *capture.source_sha256.as_bytes() {
        return Err(CerError::DigestMismatch);
    }
    let admission = capture.admission.fingerprint()?;
    if capture.revision == 0
        || !schema.kind.source_matches(&capture.source_key)
        || capture.source_key.len() > 128
        || capture.source_key.split('.').any(str::is_empty)
        || !capture
            .source_key
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
        || capture
            .scope
            .observation_policy
            .as_bytes()
            .iter()
            .all(|byte| *byte == 0)
    {
        return Err(CerError::InvalidCapture);
    }
    let mut reader = Reader::new(bytes)?;
    let header = reader.next()?.ok_or(CerError::SchemaDrift)?;
    if header
        .fields
        .iter()
        .map(|field| &field.value)
        .ne(schema.headers.iter())
    {
        return Err(CerError::SchemaDrift);
    }
    let mut rows = Vec::new();
    let mut seen = BTreeSet::new();
    while let Some(record) = reader.next()? {
        if rows.len() >= MAX_CER_ROWS {
            return Err(CerError::Limit);
        }
        if record.fields.len() != schema.headers.len() {
            return Err(CerError::SchemaDrift);
        }
        let fields: BTreeMap<_, _> = schema.headers.iter().cloned().zip(record.fields).collect();
        let date =
            crate::catalog::date(&fields["Date"].value).map_err(|_| CerError::InvalidDate)?;
        let month = Month::new(date.year(), date.month()).map_err(|_| CerError::InvalidDate)?;
        let expected = match schema.date_convention {
            CerMonthlyDateConvention::MonthStart => month.start(),
            CerMonthlyDateConvention::MonthEnd => month.end_inclusive(),
        };
        if date != expected {
            return Err(CerError::InvalidDate);
        }
        for (name, value) in [
            ("Day", i32::from(date.day())),
            ("Month", i32::from(date.month())),
            ("Year", date.year()),
        ] {
            if let Some(field) = fields.get(name)
                && field
                    .value
                    .parse::<i32>()
                    .map_err(|_| CerError::InvalidDate)?
                    != value
            {
                return Err(CerError::InvalidDate);
            }
        }
        let required = |name: &str| -> Result<String, CerError> {
            let value = &fields[name].value;
            if value.trim().is_empty() {
                return Err(CerError::SchemaDrift);
            }
            Ok(value.clone())
        };
        // Product separates the oil series and must be present. Direction Of Flow and Trade Type
        // keep their exact token, blank included: the published Keystone file carries a monthly
        // `total` row (contract volumes and available capacity, no throughput) with both blank
        // beside the directional `domestic heavy` and `domestic light` rows. A blank token stays
        // `Some("")` in the key, so it never merges with or stands in for a directional series.
        if schema.kind == MonthlyKind::Oil {
            required("Product")?;
        }
        let optional = |name: &str| fields.get(name).map(|field| field.value.clone());
        let key = CerMonthlySeriesKey {
            company: required("Company")?,
            pipeline: required("Pipeline")?,
            point: required("Key Point")?,
            direction: optional("Direction Of Flow"),
            trade_type: optional("Trade Type"),
            commodity: optional("Commodity"),
            product: optional("Product"),
            service: optional("Service"),
        };
        if !seen.insert((month, key.clone())) {
            return Err(CerError::Conflicted);
        }
        let number = rows.len() as u64 + 1;
        rows.push(MonthlyRow {
            date,
            month,
            key,
            record: number,
            locator: format!(
                "csv@1:record={number};bytes={}..{}",
                record.span.start, record.span.end
            ),
            fields,
        });
    }
    if rows.is_empty() {
        return Err(CerError::NoObservation);
    }
    let mut canonical = schema.kind.snapshot_domain().to_vec();
    canonical.extend_from_slice(schema.digest.as_bytes());
    for source in [
        capture.source_sha256,
        capture.revision_source,
        capture.publication_source,
    ] {
        canonical.extend_from_slice(source.as_bytes());
    }
    canonical.extend_from_slice(&capture.revision.to_le_bytes());
    canonical.extend_from_slice(admission.as_bytes());
    canonical.extend_from_slice(&capture.scope.world.to_canonical_bytes());
    put_text(&mut canonical, capture.scope.context.as_str());
    put_text(&mut canonical, capture.scope.principal.as_str());
    canonical.extend_from_slice(capture.scope.observation_policy.as_bytes());
    put_text(&mut canonical, &capture.source_key);
    canonical.extend_from_slice(&capture.retrieved_at.unix_seconds().to_le_bytes());
    put_availability(&mut canonical, capture.publication);
    Ok((rows, hash(&canonical)))
}

/// Preserve missing, zero and signed source observations independently. No
/// domain plausibility rule, percent clipping or implied quantity is applied.
pub(super) fn quantity(
    fields: &BTreeMap<String, CerField>,
    name: &str,
    unit: CerQuantityUnit,
) -> Result<Option<CerDecimal>, CerError> {
    let Some(field) = fields.get(name) else {
        return Ok(None);
    };
    let Some(value) = super::parse::decimal(&field.value)? else {
        return Ok(None);
    };
    Ok(Some(CerDecimal {
        value,
        raw_token: field.raw_token.clone(),
        source_text: field.value.clone(),
        unit,
    }))
}
