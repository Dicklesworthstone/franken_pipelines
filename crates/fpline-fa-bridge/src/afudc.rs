//! Exact AFUDC calculation and `PostEntry` builder (`KA-FA-01`, pack part 2, `§25.4.2`).
//!
//! Implements 18 CFR Part 201, Gas Plant Instruction 3(17) and the short-term-debt-first
//! allocation order of Dominion Energy Transmission, Inc., 173 FERC para 61,248 (2020), para 77.

use crate::error::BridgeError;
use crate::outbox::{PostEntry, PostingLine, Side};
use fpline_money::{Ccy, Money};
use fpline_units::{Rational, RoundingMode};
use std::collections::BTreeMap;

/// Lifecycle status of the underlying capital project's expansion option (`§27.5`).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ExpansionState {
    Active,
    Cancelled,
}

/// Exact inputs for one monthly AFUDC calculation (balances in USD cents, rates annual exact rationals).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AfudcInput {
    /// Average CWIP less asset retirement costs (`W`, USD cents).
    pub average_cwip_cents: i128,
    /// Portion of CWIP placed ready for service in this month (accrual stops on this amount, USD cents).
    pub ready_for_service_cents: i128,
    /// Average short-term debt (`S`, USD cents).
    pub short_term_debt_cents: i128,
    /// Annual short-term debt rate (`s`).
    pub short_term_rate: Rational,
    /// Average long-term debt (`D`, USD cents).
    pub long_term_debt_cents: i128,
    /// Annual long-term debt rate (`d`).
    pub long_term_rate: Rational,
    /// Average preferred stock (`P`, USD cents).
    pub preferred_stock_cents: i128,
    /// Annual preferred stock rate (`p`).
    pub preferred_rate: Rational,
    /// Average common equity (`C`, USD cents).
    pub common_equity_cents: i128,
    /// Annual common equity rate (`c`).
    pub common_equity_rate: Rational,
    /// Expansion option status; `Cancelled` refuses with `FPLINE-REF-517`.
    pub expansion_state: ExpansionState,
    /// Elapsed months since last construction milestone.
    pub months_since_milestone: u32,
    /// Maximum permitted elapsed months without a milestone before refusing `FPLINE-REF-517`.
    pub cessation_window_months: u32,
}

/// Annual AFUDC component rates when eligible CWIP `W > 0`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AfudcRates {
    /// Short-term debt weight `sigma = min(S / W, 1)`.
    pub sigma: Rational,
    /// Borrowed-funds annual rate `A_i`.
    pub borrowed_rate: Rational,
    /// Other-funds (equity) annual rate `A_e`.
    pub equity_rate: Rational,
}

/// Exact monthly AFUDC result rounded `HalfEven` to USD cents.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AfudcResult {
    /// Eligible CWIP base (`average_cwip_cents - ready_for_service_cents`).
    pub eligible_cwip_cents: i128,
    /// `None` when `eligible_cwip_cents == 0` (no rate is computed).
    pub rates: Option<AfudcRates>,
    /// Monthly borrowed-funds accrual credited to FERC account `432` (USD cents).
    pub borrowed_accrual: Money,
    /// Monthly other-funds accrual credited to FERC account `419.1` (USD cents).
    pub equity_accrual: Money,
    /// Total monthly accrual debited to FERC account `107` CWIP (USD cents).
    pub total_accrual: Money,
}

fn ensure_nonneg_money(name: &str, v: i128) -> Result<u128, BridgeError> {
    u128::try_from(v).map_err(|_| BridgeError::InvalidInput(format!("{name} must be non-negative")))
}

fn ensure_nonneg_rate(name: &str, r: Rational) -> Result<(), BridgeError> {
    if r.numerator() < 0 {
        return Err(BridgeError::InvalidInput(format!(
            "{name} must be non-negative"
        )));
    }
    Ok(())
}

/// Compute exact monthly AFUDC accruals under Gas Plant Instruction 3(17).
pub fn compute_afudc(input: &AfudcInput) -> Result<AfudcResult, BridgeError> {
    if input.expansion_state == ExpansionState::Cancelled {
        return Err(BridgeError::AfudcOnCancelledCwip(
            "CWIP expansion option is Cancelled".into(),
        ));
    }
    if input.months_since_milestone > input.cessation_window_months {
        return Err(BridgeError::AfudcOnCancelledCwip(format!(
            "no construction milestone for {} months (cessation window {})",
            input.months_since_milestone, input.cessation_window_months
        )));
    }
    let _ = ensure_nonneg_money("average_cwip_cents", input.average_cwip_cents)?;
    let _ = ensure_nonneg_money("ready_for_service_cents", input.ready_for_service_cents)?;
    if input.ready_for_service_cents > input.average_cwip_cents {
        return Err(BridgeError::InvalidInput(
            "ready_for_service_cents cannot exceed average_cwip_cents".into(),
        ));
    }
    let _ = ensure_nonneg_money("short_term_debt_cents", input.short_term_debt_cents)?;
    let _ = ensure_nonneg_money("long_term_debt_cents", input.long_term_debt_cents)?;
    let _ = ensure_nonneg_money("preferred_stock_cents", input.preferred_stock_cents)?;
    let _ = ensure_nonneg_money("common_equity_cents", input.common_equity_cents)?;
    ensure_nonneg_rate("short_term_rate", input.short_term_rate)?;
    ensure_nonneg_rate("long_term_rate", input.long_term_rate)?;
    ensure_nonneg_rate("preferred_rate", input.preferred_rate)?;
    ensure_nonneg_rate("common_equity_rate", input.common_equity_rate)?;

    let w_cents = input.average_cwip_cents - input.ready_for_service_cents;
    if w_cents == 0 {
        return Ok(AfudcResult {
            eligible_cwip_cents: 0,
            rates: None,
            borrowed_accrual: Money::new(Ccy::Usd, 0),
            equity_accrual: Money::new(Ccy::Usd, 0),
            total_accrual: Money::new(Ccy::Usd, 0),
        });
    }

    let s_cents = input.short_term_debt_cents;
    let rates = if s_cents >= w_cents {
        // S >= W > 0: remaining-capital fractions (D + P + C) are intentionally NEVER evaluated.
        AfudcRates {
            sigma: Rational::ONE,
            borrowed_rate: input.short_term_rate,
            equity_rate: Rational::ZERO,
        }
    } else {
        let w_u = u128::try_from(w_cents)
            .map_err(|_| BridgeError::Arithmetic("CWIP conversion overflow".into()))?;
        let sigma = Rational::new(s_cents, w_u)
            .map_err(|e| BridgeError::Arithmetic(format!("sigma: {e}")))?;
        let one_minus_sigma = Rational::ONE
            .checked_sub(sigma)
            .map_err(|e| BridgeError::Arithmetic(format!("1 - sigma: {e}")))?;
        let cap_total = input
            .long_term_debt_cents
            .checked_add(input.preferred_stock_cents)
            .and_then(|v| v.checked_add(input.common_equity_cents))
            .ok_or_else(|| BridgeError::Arithmetic("D + P + C overflow".into()))?;
        if cap_total <= 0 {
            return Err(BridgeError::InvalidInput(
                "D + P + C must be positive when S < W".into(),
            ));
        }
        let cap_u = u128::try_from(cap_total)
            .map_err(|_| BridgeError::Arithmetic("capital base conversion overflow".into()))?;
        let w_d = Rational::new(input.long_term_debt_cents, cap_u)
            .map_err(|e| BridgeError::Arithmetic(format!("D weight: {e}")))?;
        let w_p = Rational::new(input.preferred_stock_cents, cap_u)
            .map_err(|e| BridgeError::Arithmetic(format!("P weight: {e}")))?;
        let w_c = Rational::new(input.common_equity_cents, cap_u)
            .map_err(|e| BridgeError::Arithmetic(format!("C weight: {e}")))?;
        let st_term = input
            .short_term_rate
            .checked_mul(sigma)
            .map_err(|e| BridgeError::Arithmetic(format!("s * sigma: {e}")))?;
        let lt_term = one_minus_sigma
            .checked_mul(input.long_term_rate)
            .and_then(|v| v.checked_mul(w_d))
            .map_err(|e| BridgeError::Arithmetic(format!("borrowed LT term: {e}")))?;
        let borrowed_rate = st_term
            .checked_add(lt_term)
            .map_err(|e| BridgeError::Arithmetic(format!("A_i sum: {e}")))?;
        let pref_term = input
            .preferred_rate
            .checked_mul(w_p)
            .map_err(|e| BridgeError::Arithmetic(format!("p * w_p: {e}")))?;
        let eq_term = input
            .common_equity_rate
            .checked_mul(w_c)
            .map_err(|e| BridgeError::Arithmetic(format!("c * w_c: {e}")))?;
        let equity_rate = pref_term
            .checked_add(eq_term)
            .and_then(|v| one_minus_sigma.checked_mul(v))
            .map_err(|e| BridgeError::Arithmetic(format!("A_e product: {e}")))?;
        AfudcRates {
            sigma,
            borrowed_rate,
            equity_rate,
        }
    };

    let twelve = Rational::from_integer(12);
    let w_rat = Rational::from_integer(w_cents);
    let borrowed_cents = w_rat
        .checked_mul(rates.borrowed_rate)
        .and_then(|v| v.checked_div(twelve))
        .and_then(|v| v.round(RoundingMode::HalfEven))
        .map_err(|e| BridgeError::Arithmetic(format!("borrowed monthly accrual: {e}")))?
        .value;
    let equity_cents = w_rat
        .checked_mul(rates.equity_rate)
        .and_then(|v| v.checked_div(twelve))
        .and_then(|v| v.round(RoundingMode::HalfEven))
        .map_err(|e| BridgeError::Arithmetic(format!("equity monthly accrual: {e}")))?
        .value;
    let total_cents = borrowed_cents
        .checked_add(equity_cents)
        .ok_or_else(|| BridgeError::Arithmetic("total AFUDC accrual overflow".into()))?;

    Ok(AfudcResult {
        eligible_cwip_cents: w_cents,
        rates: Some(rates),
        borrowed_accrual: Money::new(Ccy::Usd, borrowed_cents),
        equity_accrual: Money::new(Ccy::Usd, equity_cents),
        total_accrual: Money::new(Ccy::Usd, total_cents),
    })
}

/// Build the balanced FERC Part 201 `PostEntry` (`Dr 107` by `project`, `Cr 432`, `Cr 419.1`).
/// Returns `Ok(None)` when the total monthly accrual is zero (no zero-dollar journal posted).
pub fn build_afudc_post_entry(
    entity: &str,
    project: &str,
    description: &str,
    result: &AfudcResult,
) -> Result<Option<PostEntry>, BridgeError> {
    if entity.trim().is_empty() || project.trim().is_empty() || description.trim().is_empty() {
        return Err(BridgeError::InvalidInput(
            "AFUDC entity, project dimension, and description are required".into(),
        ));
    }
    if result.borrowed_accrual.ccy() != Ccy::Usd
        || result.equity_accrual.ccy() != Ccy::Usd
        || result.total_accrual.ccy() != Ccy::Usd
    {
        return Err(BridgeError::CurrencyMismatch(
            "AFUDC accrual PostEntry requires USD accruals".into(),
        ));
    }
    if result.borrowed_accrual.minor() < 0
        || result.equity_accrual.minor() < 0
        || result
            .borrowed_accrual
            .minor()
            .checked_add(result.equity_accrual.minor())
            != Some(result.total_accrual.minor())
    {
        return Err(BridgeError::InvalidInput(
            "AFUDC accruals must be non-negative and satisfy borrowed + equity == total".into(),
        ));
    }
    if result.total_accrual.minor() == 0 {
        return Ok(None);
    }
    let dims = BTreeMap::from([("project".into(), project.to_owned())]);
    let mut lines = vec![PostingLine {
        entity: entity.to_owned(),
        account: "107".into(),
        side: Side::Debit,
        amount: result.total_accrual,
        dimensions: dims.clone(),
        ecfr_citation: Some("18 CFR Part 201 Account 107 / GPI 3(17)".into()),
        memo: Some("AFUDC capitalized to CWIP".into()),
    }];
    if result.borrowed_accrual.minor() > 0 {
        lines.push(PostingLine {
            entity: entity.to_owned(),
            account: "432".into(),
            side: Side::Credit,
            amount: result.borrowed_accrual,
            dimensions: dims.clone(),
            ecfr_citation: Some("18 CFR Part 201 Account 432".into()),
            memo: Some("AFUDC borrowed funds credit".into()),
        });
    }
    if result.equity_accrual.minor() > 0 {
        lines.push(PostingLine {
            entity: entity.to_owned(),
            account: "419.1".into(),
            side: Side::Credit,
            amount: result.equity_accrual,
            dimensions: dims,
            ecfr_citation: Some("18 CFR Part 201 Account 419.1".into()),
            memo: Some("AFUDC other funds credit".into()),
        });
    }
    Ok(Some(PostEntry {
        description: description.to_owned(),
        source_workflow: Some("Accrue".into()),
        lines,
    }))
}
