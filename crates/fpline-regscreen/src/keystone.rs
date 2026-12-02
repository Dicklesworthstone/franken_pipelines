//! BD-080: exact CER Haskett export volumes for the Keystone cross-filing check.
//!
//! Inputs are source-owner extractions. Retain source spelling and row coordinates.
//! The numerical comparison concerns two issuer reports at their published grain.
use crate::multiplier::{source_rational, MultiplierError, SourcePin};
use fpline_time::Month;
use fpline_units::{constants::barrel_cubic_metres, Digest, Rational, UnitError};
use std::collections::{BTreeMap, BTreeSet};

mod filing;
pub use filing::*;

pub const HASKETT: &str = "International boundary at or near Haskett, Manitoba";

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum Product { Heavy, Light }

/// The source owner's interpretation of the published flow direction.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BorderDirection { IntoUnitedStates, IntoCanada }

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FlowUnit { ThousandCubicMetresPerDay, CubicMetresPerDay }

/// One owner-decoded product-month. The source fingerprint includes the exact
/// CSV digest and vintage. The record number is the one-based data-row ordinal.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CerFlow {
    pub source: Digest,
    pub record: u64,
    pub period: Month,
    pub product: Product,
    pub company: String,
    pub point: String,
    pub trade_type: String,
    pub direction: BorderDirection,
    pub unit: FlowUnit,
    pub daily_token: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct IntegratedFlow {
    pub source: CerFlow,
    pub calendar_days: u8,
    pub cubic_metres: Rational,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum KeystoneError {
    Invalid(&'static str),
    Incomplete,
    Duplicate,
    SourceMismatch,
    Lookahead,
    VintageUnspecified,
    InternalOnly,
    Arithmetic(UnitError),
    Decimal(MultiplierError),
    Filing(fpline_claim::FilingQueryError),
    Record(fpline_claim::RecordError),
}
impl From<UnitError> for KeystoneError {
    fn from(e: UnitError) -> Self { Self::Arithmetic(e) }
}
impl From<MultiplierError> for KeystoneError {
    fn from(e: MultiplierError) -> Self { Self::Decimal(e) }
}
impl From<fpline_claim::FilingQueryError> for KeystoneError {
    fn from(e: fpline_claim::FilingQueryError) -> Self { Self::Filing(e) }
}
impl From<fpline_claim::RecordError> for KeystoneError {
    fn from(e: fpline_claim::RecordError) -> Self { Self::Record(e) }
}
impl KeystoneError {
    pub fn refusal_code(&self) -> Option<u16> {
        match self {
            Self::Incomplete => Some(270), Self::Duplicate => Some(207),
            Self::SourceMismatch => Some(247), Self::VintageUnspecified => Some(221),
            Self::Lookahead => Some(208), Self::InternalOnly => Some(380),
            Self::Filing(e) => e.refusal_code(), Self::Record(e) => e.refusal_code(),
            Self::Decimal(e) => e.refusal_code(), _ => None,
        }
    }
}
impl std::fmt::Display for KeystoneError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Keystone reconciliation: {self:?}")
    }
}
impl std::error::Error for KeystoneError {}

/// Ordered material inputs and exact results. The numeric entry point is for
/// callers already holding all operands. Named records use the guarded adapter.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct VolumeComparison {
    pub year: i32,
    pub snapshot: SourcePin,
    pub rows: Vec<IntegratedFlow>,
    pub cubic_metres: Rational,
    pub cubic_metres_per_barrel: Rational,
    pub cer_barrels: Rational,
    pub filed_barrels: Rational,
    pub signed_relative_residual: Rational,
    pub within_one_percent: bool,
}

impl VolumeComparison {
    /// Reduced absolute relative error as a numerator and positive denominator.
    pub fn absolute_relative_residual(&self) -> (u128, u128) {
        let residual = self.signed_relative_residual;
        (residual.numerator().unsigned_abs(), residual.denominator())
    }
}

pub fn compare_volumes(year: i32, published_company: &str, snapshot: &SourcePin,
    rows: &[CerFlow], filed_barrels: Rational) -> Result<VolumeComparison, KeystoneError> {
    if !(2020..=2025).contains(&year) || published_company.is_empty()
        || published_company.len() > 4096 || !filed_barrels.is_positive() {
        return Err(KeystoneError::Invalid("comparison year, company or filed barrels"));
    }
    if rows.len() != 24 { return Err(KeystoneError::Incomplete); }
    let mut ordered = BTreeMap::new();
    let mut records = BTreeSet::new();
    for row in rows {
        if row.source != snapshot.fingerprint() || row.record == 0 || row.company != published_company
            || row.point != HASKETT || row.trade_type != "Export" || row.direction != BorderDirection::IntoUnitedStates
            || row.period.year() != year {
            return Err(KeystoneError::SourceMismatch);
        }
        if !records.insert(row.record) || ordered.insert((row.period, row.product), row).is_some() {
            return Err(KeystoneError::Duplicate);
        }
    }
    // Month admits only 1..=12 and Product has exactly two variants. With
    // 24 distinct keys in the requested year, the panel is complete.
    let mut integrated = Vec::with_capacity(24);
    let mut cubic_metres = Rational::ZERO;
    for row in ordered.into_values() {
        let daily = source_rational(&row.daily_token)?;
        if daily.numerator() < 0 { return Err(KeystoneError::Invalid("negative export rate")); }
        let calendar_days = row.period.end_inclusive().day();
        let scale = match row.unit { FlowUnit::ThousandCubicMetresPerDay => 1000, FlowUnit::CubicMetresPerDay => 1 };
        let volume = daily.checked_mul(Rational::from_integer(i128::from(calendar_days) * scale))?;
        cubic_metres = cubic_metres.checked_add(volume)?;
        integrated.push(IntegratedFlow { source: row.clone(), calendar_days, cubic_metres: volume });
    }
    let cubic_metres_per_barrel = barrel_cubic_metres();
    let cer_barrels = cubic_metres.checked_div(cubic_metres_per_barrel)?;
    let residual = cer_barrels.checked_sub(filed_barrels)?.checked_div(filed_barrels)?;
    // Inclusive |r| <= 1/100 without multiplying two potentially full-width integers.
    let within_one_percent = residual.numerator().unsigned_abs() <= residual.denominator() / 100;
    Ok(VolumeComparison { year, snapshot: snapshot.clone(), rows: integrated, cubic_metres,
        cubic_metres_per_barrel, cer_barrels, filed_barrels, signed_relative_residual: residual,
        within_one_percent })
}
