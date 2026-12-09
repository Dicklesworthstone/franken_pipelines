//! Separate Percentage Comparison Test (PCT) screen inputs (`§28.4`, `INV-RB-02`).
//!
//! Kept strictly separate from the `18 CFR §343.2(c)(1)` ceiling comparison.
//! Vocabulary is strictly screen-only; an exact 10 percentage-point tie or missing/non-positive
//! prior line 9 produces [`PctOutcome::Undecidable`].

use fpline_money::Money;
use fpline_units::Rational;

/// Screen-only outcome of the 10 percentage-point Percentage Comparison Test (`§28.4`).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PctOutcome {
    /// `(proposed_increase_pp - cos_change_pp) > 10 pp` strictly.
    ExceedsTenPpScreen,
    /// `(proposed_increase_pp - cos_change_pp) < 10 pp` strictly.
    WithinTenPpScreen,
    /// Exact `10.0 pp` tie or missing/non-positive prior-year line 9 input.
    Undecidable,
}

impl PctOutcome {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ExceedsTenPpScreen => "exceeds_10pp_screen",
            Self::WithinTenPpScreen => "within_10pp_screen",
            Self::Undecidable => "undecidable",
        }
    }
}

/// Inputs for the separate Page 700 PCT comparison.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PctInput {
    /// Proposed index rate increase expressed as an exact percentage-point `Rational` (e.g. `12` = 12 pp).
    pub proposed_increase_pp: Rational,
    /// Filed line 9 Total Cost of Service for `year - 2`.
    pub prior_year_minus_2_cos: Option<Money>,
    /// Filed line 9 Total Cost of Service for `year - 1`.
    pub prior_year_minus_1_cos: Option<Money>,
}

/// Separate `18 CFR §343.2(c)(1)` ceiling comparison record (never merged into PCT outcome!).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CeilingComparison {
    pub proposed_rate_minor: Money,
    pub ceiling_rate_minor: Money,
    pub within_ceiling: bool,
}

/// Evaluated PCT screen section printed apart from `CeilingComparison` on a `Draft`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PctScreen {
    pub proposed_increase_pp: Rational,
    pub cos_change_pp: Option<Rational>,
    pub spread_over_cos_pp: Option<Rational>,
    pub threshold_pp: Rational,
    pub outcome: PctOutcome,
}

/// Evaluate exact PCT spread `(proposed_increase_pp - 100 * (cos_{t-1} - cos_{t-2}) / cos_{t-2})`
/// against the exact 10 pp screen threshold (`INV-RB-02`). An exact tie yields `Undecidable`.
#[must_use]
pub fn evaluate_pct_screen(input: PctInput) -> PctScreen {
    let threshold = Rational::from_integer(10);
    let (Some(c_prev), Some(c_curr)) = (input.prior_year_minus_2_cos, input.prior_year_minus_1_cos) else {
        return PctScreen {
            proposed_increase_pp: input.proposed_increase_pp,
            cos_change_pp: None,
            spread_over_cos_pp: None,
            threshold_pp: threshold,
            outcome: PctOutcome::Undecidable,
        };
    };
    if c_prev.ccy() != c_curr.ccy() || c_prev.minor() <= 0 {
        return PctScreen {
            proposed_increase_pp: input.proposed_increase_pp,
            cos_change_pp: None,
            spread_over_cos_pp: None,
            threshold_pp: threshold,
            outcome: PctOutcome::Undecidable,
        };
    }
    let Some(delta) = c_curr.minor().checked_sub(c_prev.minor()) else {
        return PctScreen {
            proposed_increase_pp: input.proposed_increase_pp,
            cos_change_pp: None,
            spread_over_cos_pp: None,
            threshold_pp: threshold,
            outcome: PctOutcome::Undecidable,
        };
    };
    let Ok(denom) = u128::try_from(c_prev.minor()) else {
        return PctScreen {
            proposed_increase_pp: input.proposed_increase_pp,
            cos_change_pp: None,
            spread_over_cos_pp: None,
            threshold_pp: threshold,
            outcome: PctOutcome::Undecidable,
        };
    };
    let Some(ratio) = Rational::new(delta, denom)
        .ok()
        .and_then(|r| r.checked_mul(Rational::from_integer(100)).ok())
    else {
        return PctScreen {
            proposed_increase_pp: input.proposed_increase_pp,
            cos_change_pp: None,
            spread_over_cos_pp: None,
            threshold_pp: threshold,
            outcome: PctOutcome::Undecidable,
        };
    };
    let Ok(spread) = input.proposed_increase_pp.checked_sub(ratio) else {
        return PctScreen {
            proposed_increase_pp: input.proposed_increase_pp,
            cos_change_pp: Some(ratio),
            spread_over_cos_pp: None,
            threshold_pp: threshold,
            outcome: PctOutcome::Undecidable,
        };
    };
    let outcome = match spread.checked_sub(threshold) {
        Ok(margin) if margin.numerator() > 0 => PctOutcome::ExceedsTenPpScreen,
        Ok(margin) if margin.numerator() < 0 => PctOutcome::WithinTenPpScreen,
        Ok(_) | Err(_) => PctOutcome::Undecidable,
    };
    PctScreen {
        proposed_increase_pp: input.proposed_increase_pp,
        cos_change_pp: Some(ratio),
        spread_over_cos_pp: Some(spread),
        threshold_pp: threshold,
        outcome,
    }
}
