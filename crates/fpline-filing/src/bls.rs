//! Derive BD-065 monthly index inputs from a pinned BLS public API response.
//! Receipts, rights and release times come from the capture owner. The parser
//! never infers a release date or finality from the reference month.

use fpline_envelope::json::{self, Value};
use fpline_regscreen::multiplier::{
    MonthlyObservation, MonthlySet, MonthlySetSpec, MultiplierError, ObservationStatus, SourcePin,
};
use fpline_time::Month;
use fpline_xbrl::sha256::sha256_bytes;
use std::fmt;

pub const PARSER_ID: &str = "bls.ppi.api-json@1";

#[derive(Debug, Clone, Eq, PartialEq)]
pub enum BlsError {
    Limit,
    DigestMismatch,
    InvalidResponse,
    PublisherDiagnostic,
    MissingSeries,
    DuplicateSeries,
    UnknownFootnote,
    Monthly(MultiplierError),
}

impl fmt::Display for BlsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Limit => f.write_str("BLS response exceeds decoder limits"),
            Self::DigestMismatch => f.write_str("BLS response differs from its pinned bytes"),
            Self::InvalidResponse => f.write_str("malformed BLS time-series response"),
            Self::PublisherDiagnostic => f.write_str("BLS reported a failed or incomplete request"),
            Self::MissingSeries => f.write_str("requested BLS series is absent"),
            Self::DuplicateSeries => f.write_str("requested BLS series occurs more than once"),
            Self::UnknownFootnote => f.write_str("BLS observation has an unsupported footnote"),
            Self::Monthly(error) => fmt::Display::fmt(error, f),
        }
    }
}
impl std::error::Error for BlsError {}
impl From<MultiplierError> for BlsError {
    fn from(error: MultiplierError) -> Self { Self::Monthly(error) }
}

fn array(v: Option<&Value>) -> Result<&[Value], BlsError> {
    match v {
        Some(Value::Array(values)) => Ok(values),
        _ => Err(BlsError::InvalidResponse),
    }
}
fn field<'a>(v: &'a Value, key: &str) -> Result<&'a str, BlsError> {
    v.get(key).and_then(Value::as_str).ok_or(BlsError::InvalidResponse)
}

fn status(row: &Value) -> Result<ObservationStatus, BlsError> {
    let mut status = ObservationStatus::Unmarked;
    for note in array(row.get("footnotes"))? {
        let Value::Object(fields) = note else { return Err(BlsError::InvalidResponse) };
        if fields.is_empty() { continue; }
        // Both "Preliminary." and the longer PPI release qualification occur.
        // The machine-readable BLS P code supplies the classification.
        match field(note, "code")? {
            "P" if !field(note, "text")?.is_empty() => status = ObservationStatus::Preliminary,
            _ => return Err(BlsError::UnknownFootnote),
        }
    }
    Ok(status)
}

/// Decode one exact annual input in the requested series. Multiple years and
/// series may share the same immutable response. Source locators identify JSON
/// pointers into those bytes, including their actual row order. BLS period M13
/// is an annual statistic and never supplies a missing ordinary month.
pub fn decode_bls_months(
    bytes: &[u8], source: &SourcePin, series_id: &str, year: i32,
) -> Result<MonthlySet, BlsError> {
    if bytes.len() > json::MAX_BYTES { return Err(BlsError::Limit); }
    if sha256_bytes(bytes) != source.spec().source_sha256 { return Err(BlsError::DigestMismatch); }
    let root = json::parse(bytes).map_err(|_| BlsError::InvalidResponse)?;
    if field(&root, "status")? != "REQUEST_SUCCEEDED" || !array(root.get("message"))?.is_empty() {
        return Err(BlsError::PublisherDiagnostic);
    }
    // Version 1's documented array wrapper and the current object wrapper.
    let (result, result_path) = match root.get("Results") {
        Some(Value::Array(v)) if v.len() == 1 => (&v[0], "/Results/0"),
        Some(v @ Value::Object(_)) => (v, "/Results"),
        _ => return Err(BlsError::InvalidResponse),
    };
    let mut selected = None;
    for (i, series) in array(result.get("series"))?.iter().enumerate() {
        if field(series, "seriesID")? == series_id {
            if selected.is_some() { return Err(BlsError::DuplicateSeries); }
            selected = Some((i, series));
        }
    }
    let (i, series) = selected.ok_or(BlsError::MissingSeries)?;
    let mut observations = Vec::with_capacity(12);
    let target_year = year.to_string();
    for (j, row) in array(series.get("data"))?.iter().enumerate() {
        let reported_year = field(row, "year")?;
        if reported_year.len() != 4 || !reported_year.bytes().all(|b| b.is_ascii_digit()) {
            return Err(BlsError::InvalidResponse);
        }
        if reported_year != target_year { continue; }
        let period = field(row, "period")?;
        if period == "M13" { continue; }
        let &[b'M', tens @ b'0'..=b'1', ones @ b'0'..=b'9'] = period.as_bytes() else {
            return Err(BlsError::InvalidResponse);
        };
        let period = Month::new(year, (tens - b'0') * 10 + (ones - b'0'))
            .map_err(|_| BlsError::InvalidResponse)?;
        if observations.len() == 12 { return Err(BlsError::InvalidResponse); }
        let mut row_source = source.spec().clone();
        row_source.locator = format!("{PARSER_ID}:{result_path}/series/{i}/data/{j}/value");
        observations.push(MonthlyObservation {
            series_id: series_id.into(), period,
            release_vintage: source.spec().vintage.clone(),
            raw_token: field(row, "value")?.into(), status: status(row)?,
            source: SourcePin::from_supplied(row_source)?,
        });
    }
    Ok(MonthlySet::from_supplied(MonthlySetSpec {
        series_id: series_id.into(), calendar_year: year,
        release_vintage: source.spec().vintage.clone(), source: source.clone(), observations,
    })?)
}
