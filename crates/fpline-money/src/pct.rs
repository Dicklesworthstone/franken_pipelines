//! Exact signed preliminary percentage-change test arithmetic (BD-079).
//!
//! This module consumes already selected numeric operands. It does not establish
//! that a price is filed or proposed, that a Money value is Page 700 line 9, or
//! that the operands share a carrier, period, movement, basis evidence or vintage.
//! Those bindings, source authentication and disclosure checks belong to the
//! calling adapter. A report is a calculation, not a Claim, LegalFact, docket
//! outcome, gate receipt or authorization to change a rate.
//!
//! The gap is signed: `100 * (proposed / prior - later_cos / earlier_cos)`.
//! No revenue/COS precondition or absolute value participates. Classification is
//! exact and precedes optional six-place display. An exact ten-percentage-point
//! tie remains undecidable; this module supplies no legal tie-breaking rule.

use crate::{Ccy, Money, Price};
use fpline_units::{Rational, RoundedInteger, RoundingMode, RoundingRule, UnitError};
use std::{cmp::Ordering, fmt};

/// Display precision only. Decisions never use a displayed or rounded value.
pub const DISPLAY_SCALE: u8 = 6;
pub const THRESHOLD_PERCENTAGE_POINTS: i128 = 10;

/// Source identity of the shared exact numeric implementation. This does not
/// attest an executable, authenticate source admissions or qualify an oracle.
pub fn function_digest() -> fpline_units::Digest {
    fpline_units::hash(include_bytes!("pct.rs"))
}

/// The four distinct operand roles, in deterministic diagnostic order.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum PctRole {
    PriorFiledRate,
    ProposedRate,
    EarlierFiledCos,
    LaterFiledCos,
}

/// Numeric inputs retain original Price scale and Money encoding precision.
///
/// `None` means no usable selected input: missing, unknown or unmatched. A source
/// adapter must not turn such an observation into zero. Known zero numerators
/// remain valid; only the prior rate and earlier COS are denominators.
///
/// Signed source amounts are retained. Admitting their domain meaning is the
/// source adapter's responsibility; the arithmetic requires nonzero denominators,
/// not positive COS or revenue above COS.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PctInputs {
    pub prior_filed_rate: Option<Price>,
    pub proposed_rate: Option<Price>,
    pub earlier_filed_cos: Option<Money>,
    pub later_filed_cos: Option<Money>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PctDisposition {
    BelowThreshold,
    AboveThreshold,
    Undecidable,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PctUndecidableReason {
    MissingInput(PctRole),
    ZeroDenominator(PctRole),
    ExactThresholdTie,
}

/// Exact arithmetic and the complete original operands.
///
/// Partial reports preserve any independently calculable percentage change. An
/// absent gap is never interpreted as zero. This raw numeric value has no source
/// confidentiality policy; a service must guard its inputs and later disclosure.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PctReport {
    inputs: PctInputs,
    rate_change_percent: Option<Rational>,
    cos_change_percent: Option<Rational>,
    gap_percentage_points: Option<Rational>,
    disposition: PctDisposition,
    reasons: Vec<PctUndecidableReason>,
}

impl PctReport {
    pub fn inputs(&self) -> &PctInputs {
        &self.inputs
    }

    pub const fn rate_change_percent(&self) -> Option<Rational> {
        self.rate_change_percent
    }

    pub const fn cos_change_percent(&self) -> Option<Rational> {
        self.cos_change_percent
    }

    pub const fn gap_percentage_points(&self) -> Option<Rational> {
        self.gap_percentage_points
    }

    pub const fn disposition(&self) -> PctDisposition {
        self.disposition
    }

    pub fn reasons(&self) -> &[PctUndecidableReason] {
        &self.reasons
    }

    /// Render six decimal places under an explicitly supplied nearest-half rule.
    ///
    /// The rule and its source are retained, but this function does not admit or
    /// authenticate the registry row. The caller must pin it independently before
    /// inspecting a result. Display overflow is an error of this materialization;
    /// the original exact report and its disposition remain available.
    pub fn display(&self, rule: &RoundingRule) -> Result<PctDisplay, PctError> {
        if !matches!(
            rule.mode(),
            RoundingMode::HalfUp
                | RoundingMode::HalfDown
                | RoundingMode::HalfEven
                | RoundingMode::HalfAwayFromZero
                | RoundingMode::HalfTowardZero
        ) {
            return Err(PctError::DisplayRuleNotNearest);
        }
        let render = |value: Option<Rational>| -> Result<Option<PctDisplayValue>, PctError> {
            value
                .map(|value| {
                    Ok(PctDisplayValue {
                        rounding: value.round_scaled(DISPLAY_SCALE, rule.mode())?,
                    })
                })
                .transpose()
        };
        Ok(PctDisplay {
            rule: rule.clone(),
            rate_change_percent: render(self.rate_change_percent)?,
            cos_change_percent: render(self.cos_change_percent)?,
            gap_percentage_points: render(self.gap_percentage_points)?,
        })
    }
}

/// A six-place decimal with its exact discarded remainder and original sign.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PctDisplayValue {
    rounding: RoundedInteger,
}

impl PctDisplayValue {
    pub const fn mantissa(self) -> i128 {
        self.rounding.value
    }

    pub const fn scale(self) -> u8 {
        DISPLAY_SCALE
    }

    pub const fn rounding(self) -> RoundedInteger {
        self.rounding
    }
}

impl fmt::Display for PctDisplayValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let magnitude = self.rounding.value.unsigned_abs();
        write!(
            f,
            "{}{}.{:06}",
            if self.rounding.value < 0 { "-" } else { "" },
            magnitude / 1_000_000,
            magnitude % 1_000_000,
        )
    }
}

/// Display is separate from decision state, so rounded equality cannot change
/// a below/above disposition or resolve an exact threshold tie.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PctDisplay {
    rule: RoundingRule,
    rate_change_percent: Option<PctDisplayValue>,
    cos_change_percent: Option<PctDisplayValue>,
    gap_percentage_points: Option<PctDisplayValue>,
}

impl PctDisplay {
    pub fn rule(&self) -> &RoundingRule {
        &self.rule
    }

    pub const fn rate_change_percent(&self) -> Option<PctDisplayValue> {
        self.rate_change_percent
    }

    pub const fn cos_change_percent(&self) -> Option<PctDisplayValue> {
        self.cos_change_percent
    }

    pub const fn gap_percentage_points(&self) -> Option<PctDisplayValue> {
        self.gap_percentage_points
    }
}

/// Numeric compatibility failures are distinct from a missing-input or tie
/// disposition. No error grants a legal or action-authorizing result.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PctError {
    CurrencyMismatch(PctRole),
    PriceDenominatorMismatch,
    DisplayRuleNotNearest,
    Arithmetic(UnitError),
}

impl fmt::Display for PctError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::CurrencyMismatch(_) => f.write_str("PCT requires USD for every supplied operand"),
            Self::PriceDenominatorMismatch => {
                f.write_str("PCT price denominators must have the same exact kind and basis")
            }
            Self::DisplayRuleNotNearest => f.write_str(
                "PCT display requires an explicitly supplied nearest-half rounding rule",
            ),
            Self::Arithmetic(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for PctError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Arithmetic(error) => Some(error),
            _ => None,
        }
    }
}

impl From<UnitError> for PctError {
    fn from(value: UnitError) -> Self {
        Self::Arithmetic(value)
    }
}

/// Calculate signed rate/COS changes and compare their exact difference to 10 pp.
///
/// Known currency or price-denominator mismatches refuse even in a partial input
/// set. A missing operand or zero denominator yields a report with explicit
/// reasons and any independently available change. There is no implicit unit
/// conversion, rounding, absolute value, revenue threshold or fitted operand.
pub fn evaluate(inputs: PctInputs) -> Result<PctReport, PctError> {
    for (role, currency) in [
        (
            PctRole::PriorFiledRate,
            inputs.prior_filed_rate.as_ref().map(Price::ccy),
        ),
        (
            PctRole::ProposedRate,
            inputs.proposed_rate.as_ref().map(Price::ccy),
        ),
        (
            PctRole::EarlierFiledCos,
            inputs.earlier_filed_cos.map(Money::ccy),
        ),
        (
            PctRole::LaterFiledCos,
            inputs.later_filed_cos.map(Money::ccy),
        ),
    ] {
        if currency.is_some_and(|currency| currency != Ccy::Usd) {
            return Err(PctError::CurrencyMismatch(role));
        }
    }
    if let (Some(prior), Some(proposed)) = (&inputs.prior_filed_rate, &inputs.proposed_rate)
        && prior.per() != proposed.per()
    {
        return Err(PctError::PriceDenominatorMismatch);
    }

    let mut reasons = Vec::new();
    for (role, value, denominator) in [
        (
            PctRole::PriorFiledRate,
            inputs.prior_filed_rate.as_ref().map(Price::mantissa),
            true,
        ),
        (
            PctRole::ProposedRate,
            inputs.proposed_rate.as_ref().map(Price::mantissa),
            false,
        ),
        (
            PctRole::EarlierFiledCos,
            inputs.earlier_filed_cos.map(Money::minor),
            true,
        ),
        (
            PctRole::LaterFiledCos,
            inputs.later_filed_cos.map(Money::minor),
            false,
        ),
    ] {
        match value {
            None => reasons.push(PctUndecidableReason::MissingInput(role)),
            Some(0) if denominator => reasons.push(PctUndecidableReason::ZeroDenominator(role)),
            Some(_) => (),
        }
    }

    let rate_ratio = match (&inputs.prior_filed_rate, &inputs.proposed_rate) {
        (Some(prior), Some(proposed)) if prior.mantissa() != 0 => Some(
            Rational::from_decimal(proposed.mantissa(), proposed.scale())?
                .checked_div(Rational::from_decimal(prior.mantissa(), prior.scale())?)?,
        ),
        _ => None,
    };
    let cos_ratio = match (inputs.earlier_filed_cos, inputs.later_filed_cos) {
        (Some(earlier), Some(later)) if earlier.minor() != 0 => Some(
            Rational::from_integer(later.minor())
                .checked_div(Rational::from_integer(earlier.minor()))?,
        ),
        _ => None,
    };
    let percent = |ratio: Rational| -> Result<Rational, UnitError> {
        ratio
            .checked_sub(Rational::ONE)?
            .checked_mul(Rational::from_integer(100))
    };
    let rate_change_percent = rate_ratio.map(percent).transpose()?;
    let cos_change_percent = cos_ratio.map(percent).transpose()?;
    let gap_percentage_points = match (rate_ratio, cos_ratio) {
        (Some(rate), Some(cos)) => Some(
            rate.checked_sub(cos)?
                .checked_mul(Rational::from_integer(100))?,
        ),
        _ => None,
    };
    let disposition = match gap_percentage_points {
        None => PctDisposition::Undecidable,
        Some(gap) => match compare_threshold(gap) {
            Ordering::Less => PctDisposition::BelowThreshold,
            Ordering::Greater => PctDisposition::AboveThreshold,
            Ordering::Equal => {
                reasons.push(PctUndecidableReason::ExactThresholdTie);
                PctDisposition::Undecidable
            }
        },
    };
    Ok(PctReport {
        inputs,
        rate_change_percent,
        cos_change_percent,
        gap_percentage_points,
        disposition,
        reasons,
    })
}

fn compare_threshold(gap: Rational) -> Ordering {
    if gap.numerator() < 0 {
        return Ordering::Less;
    }
    // Do not subtract the threshold or multiply the denominator: either can
    // overflow even when the exact gap and its comparison are representable.
    let magnitude = gap.numerator().unsigned_abs();
    let whole = magnitude / gap.denominator();
    match whole.cmp(&(THRESHOLD_PERCENTAGE_POINTS as u128)) {
        Ordering::Equal if !magnitude.is_multiple_of(gap.denominator()) => Ordering::Greater,
        ordering => ordering,
    }
}
