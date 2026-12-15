//! Derive BD-065 monthly index inputs from a pinned BLS public API response.
//! Receipts, rights and release times come from the capture owner. The parser
//! never infers a release date or finality from the reference month.

use fpline_formats::json::{self, Value};
use fpline_time::Month;
use fpline_units::Rational;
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
    IncompleteYear,
    InvalidIndex,
    MeanOverflow,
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
            Self::IncompleteYear => f.write_str("twelve distinct ordinary months are required"),
            Self::InvalidIndex => f.write_str("BLS monthly index must be a positive exact decimal"),
            Self::MeanOverflow => f.write_str("BLS monthly mean exceeds the exact arithmetic range"),
        }
    }
}
impl std::error::Error for BlsError {}
/// Captured BLS row and versioned coordinate inside the exact source bytes.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BlsObservation {
    pub period: Month,
    pub raw_token: String,
    pub preliminary: bool,
    pub locator: String,
}

/// One complete calendar year. The mean is a diagnostic, independent of any
/// annual figure published by a notice. No rounding is applied here.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct BlsYear {
    pub observations: Vec<BlsObservation>,
    pub raw_monthly_mean: Rational,
}

// Match the notice reader's coefficient and scale bounds before storing a
// filing. A quoted publisher sentinel such as "N/A" is not an observation.
fn index_value(raw: &str) -> Result<Rational, BlsError> {
    if raw.len() > 80 { return Err(BlsError::InvalidIndex); }
    let unsigned = raw.strip_prefix('+').unwrap_or(raw);
    let (whole, fraction) = match unsigned.split_once('.') {
        Some((_, "")) => return Err(BlsError::InvalidIndex),
        Some(parts) => parts,
        None => (unsigned, ""),
    };
    if whole.is_empty() || fraction.len() > 38
        || !whole.bytes().chain(fraction.bytes()).all(|b| b.is_ascii_digit())
    {
        return Err(BlsError::InvalidIndex);
    }
    let coefficient = [whole, fraction].concat().parse::<i128>().map_err(|_| BlsError::InvalidIndex)?;
    if coefficient == 0 { return Err(BlsError::InvalidIndex); }
    let scale = u8::try_from(fraction.len()).map_err(|_| BlsError::InvalidIndex)?;
    Rational::from_decimal(coefficient, scale).map_err(|_| BlsError::InvalidIndex)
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

fn preliminary(row: &Value) -> Result<bool, BlsError> {
    let mut preliminary = false;
    for note in array(row.get("footnotes"))? {
        let Value::Object(fields) = note else { return Err(BlsError::InvalidResponse) };
        if fields.is_empty() { continue; }
        // Both "Preliminary." and the longer PPI release qualification occur.
        // The machine-readable BLS P code supplies the classification.
        match field(note, "code")? {
            "P" if !field(note, "text")?.is_empty() => preliminary = true,
            _ => return Err(BlsError::UnknownFootnote),
        }
    }
    Ok(preliminary)
}

/// Decode one exact annual input in the requested series. Multiple years and
/// series may share the same immutable response. Source locators identify JSON
/// pointers into those bytes, including their actual row order. BLS period M13
/// is an annual statistic and never supplies a missing ordinary month.
#[doc = "fpline-fuzz-entry: bls_ppi_fg"]
pub fn decode_bls_months(
    bytes: &[u8], sha256: [u8; 32], series_id: &str, year: i32,
) -> Result<Vec<BlsObservation>, BlsError> {
    Ok(decode_bls_year(bytes, sha256, series_id, year)?.observations)
}

/// Validate every selected token before returning either the rows or their
/// mean. Out-of-period observations and M13 never enter the calculation.
pub fn decode_bls_year(
    bytes: &[u8], sha256: [u8; 32], series_id: &str, year: i32,
) -> Result<BlsYear, BlsError> {
    if bytes.len() > json::MAX_BYTES { return Err(BlsError::Limit); }
    if sha256_bytes(bytes) != sha256 { return Err(BlsError::DigestMismatch); }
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
        observations.push(BlsObservation {
            period, raw_token: field(row, "value")?.into(), preliminary: preliminary(row)?,
            locator: format!("{PARSER_ID}:{result_path}/series/{i}/data/{j}/value"),
        });
    }
    observations.sort_by_key(|row| row.period);
    if observations.len() != 12 || observations.iter().enumerate()
        .any(|(i, row)| usize::from(row.period.month()) != i + 1) {
        return Err(BlsError::IncompleteYear);
    }
    let mut sum = Rational::ZERO;
    for row in &observations {
        sum = sum.checked_add(index_value(&row.raw_token)?).map_err(|_| BlsError::MeanOverflow)?;
    }
    let raw_monthly_mean = sum.checked_div(Rational::from_integer(12)).map_err(|_| BlsError::MeanOverflow)?;
    Ok(BlsYear { observations, raw_monthly_mean })
}
