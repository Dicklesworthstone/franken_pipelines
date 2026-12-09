//! Exact composite group depreciation and retirement builders (`KA-FA-02`, pack part 1, `§25.4.1`).

use crate::error::BridgeError;
use crate::outbox::{PostEntry, PostingLine, Side};
use fpline_money::{Ccy, Money};
use fpline_units::{Rational, RoundingMode};
use std::collections::{BTreeMap, BTreeSet};

/// Prospective composite annual depreciation rate effective from `(effective_year, effective_month)`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ProspectiveRate {
    pub effective_year: u16,
    pub effective_month: u8,
    pub annual_rate: Rational,
}

/// Activity during a single accounting month for one composite plant account (USD cents).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GroupMonthActivity {
    pub year: u16,
    pub month: u8,
    pub additions_cents: i128,
    pub retirements_cents: i128,
    pub removal_cost_cents: i128,
    pub salvage_cents: i128,
}

/// Output row for one month in `run_group_schedule`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GroupMonthResult {
    pub year: u16,
    pub month: u8,
    pub applied_annual_rate: Rational,
    pub opening_plant_cents: i128,
    pub closing_plant_cents: i128,
    pub depreciation: Money,
    pub opening_reserve_108_cents: i128,
    pub closing_reserve_108_cents: i128,
}

fn validate_rates(rates: &[ProspectiveRate]) -> Result<(), BridgeError> {
    let mut seen = BTreeSet::new();
    for r in rates {
        if !(1..=9999).contains(&r.effective_year)
            || !(1..=12).contains(&r.effective_month)
            || r.annual_rate.numerator() < 0
        {
            return Err(BridgeError::InvalidInput(
                "prospective rate must have year 1..=9999, month 1..=12, and non-negative annual_rate".into(),
            ));
        }
        let eff = (r.effective_year, r.effective_month);
        if !seen.insert(eff) {
            return Err(BridgeError::InvalidInput(format!(
                "duplicate prospective rate for {:04}-{:02}",
                eff.0, eff.1
            )));
        }
    }
    Ok(())
}

/// Resolve the active prospective annual rate for `(year, month)` without restating prior months.
pub fn resolve_prospective_rate(
    rates: &[ProspectiveRate],
    year: u16,
    month: u8,
) -> Result<Rational, BridgeError> {
    if !(1..=9999).contains(&year) || !(1..=12).contains(&month) {
        return Err(BridgeError::InvalidInput(format!(
            "invalid year/month {year:04}-{month:02}"
        )));
    }
    validate_rates(rates)?;
    let mut best: Option<((u16, u8), Rational)> = None;
    for r in rates {
        let eff = (r.effective_year, r.effective_month);
        if eff <= (year, month) && best.is_none_or(|(prev, _)| eff > prev) {
            best = Some((eff, r.annual_rate));
        }
    }
    best.map(|(_, rate)| rate).ok_or_else(|| {
        BridgeError::InvalidInput(format!(
            "no effective depreciation rate on or before {year:04}-{month:02}"
        ))
    })
}

/// Compute `Dep(a, m) = rho(a, v(m)) / 12 * 0.5 * (B_start + B_end)`, rounded `HalfEven` to USD cents.
pub fn compute_monthly_depreciation(
    opening_plant_cents: i128,
    closing_plant_cents: i128,
    annual_rate: Rational,
) -> Result<Money, BridgeError> {
    if opening_plant_cents < 0 || closing_plant_cents < 0 {
        return Err(BridgeError::InvalidInput(
            "plant balances must be non-negative".into(),
        ));
    }
    if annual_rate.numerator() < 0 {
        return Err(BridgeError::InvalidInput(
            "annual depreciation rate must be non-negative".into(),
        ));
    }
    let sum_bal = opening_plant_cents
        .checked_add(closing_plant_cents)
        .ok_or_else(|| BridgeError::Arithmetic("opening + closing plant overflow".into()))?;
    let avg_bal = Rational::new(sum_bal, 2)
        .map_err(|e| BridgeError::Arithmetic(format!("average balance: {e}")))?;
    let cents = avg_bal
        .checked_mul(annual_rate)
        .and_then(|v| v.checked_div(Rational::from_integer(12)))
        .and_then(|v| v.round(RoundingMode::HalfEven))
        .map_err(|e| BridgeError::Arithmetic(format!("monthly depreciation: {e}")))?
        .value;
    Ok(Money::new(Ccy::Usd, cents))
}

/// Run a multi-month composite group depreciation & account-108 reserve roll-forward.
///
/// Retirements reduce both gross plant and reserve `108` at original cost (no gain or loss).
/// Removal cost debits `108` (reduces credit reserve); salvage credits `108` (increases credit reserve).
pub fn run_group_schedule(
    initial_plant_cents: i128,
    initial_reserve_108_cents: i128,
    rates: &[ProspectiveRate],
    months: &[GroupMonthActivity],
) -> Result<Vec<GroupMonthResult>, BridgeError> {
    if initial_plant_cents < 0 {
        return Err(BridgeError::InvalidInput(
            "initial_plant_cents must be non-negative".into(),
        ));
    }
    validate_rates(rates)?;
    let mut plant = initial_plant_cents;
    let mut reserve = initial_reserve_108_cents;
    let mut out = Vec::with_capacity(months.len());
    let mut prev_ym: Option<(u16, u8)> = None;
    for m in months {
        if !(1..=9999).contains(&m.year) || !(1..=12).contains(&m.month) {
            return Err(BridgeError::InvalidInput(format!(
                "invalid year/month {:04}-{:02}",
                m.year, m.month
            )));
        }
        if let Some(p) = prev_ym {
            let expected = if p.1 == 12 {
                let ny = p
                    .0
                    .checked_add(1)
                    .filter(|&y| y <= 9999)
                    .ok_or_else(|| BridgeError::Arithmetic("schedule year overflow".into()))?;
                (ny, 1)
            } else {
                (p.0, p.1 + 1)
            };
            if (m.year, m.month) != expected {
                return Err(BridgeError::InvalidInput(format!(
                    "schedule months must be contiguous: expected {:04}-{:02}, got {:04}-{:02}",
                    expected.0, expected.1, m.year, m.month
                )));
            }
        }
        prev_ym = Some((m.year, m.month));
        if m.additions_cents < 0
            || m.retirements_cents < 0
            || m.removal_cost_cents < 0
            || m.salvage_cents < 0
        {
            return Err(BridgeError::InvalidInput(
                "monthly activity magnitudes must be non-negative".into(),
            ));
        }
        let closing_plant = plant
            .checked_add(m.additions_cents)
            .and_then(|v| v.checked_sub(m.retirements_cents))
            .ok_or_else(|| BridgeError::Arithmetic("closing plant balance overflow".into()))?;
        if closing_plant < 0 {
            return Err(BridgeError::InvalidInput(
                "retirements exceed available gross plant balance".into(),
            ));
        }
        let rate = resolve_prospective_rate(rates, m.year, m.month)?;
        let dep = compute_monthly_depreciation(plant, closing_plant, rate)?;
        let closing_reserve = reserve
            .checked_add(dep.minor())
            .and_then(|v| v.checked_sub(m.retirements_cents))
            .and_then(|v| v.checked_sub(m.removal_cost_cents))
            .and_then(|v| v.checked_add(m.salvage_cents))
            .ok_or_else(|| BridgeError::Arithmetic("reserve 108 roll-forward overflow".into()))?;
        out.push(GroupMonthResult {
            year: m.year,
            month: m.month,
            applied_annual_rate: rate,
            opening_plant_cents: plant,
            closing_plant_cents: closing_plant,
            depreciation: dep,
            opening_reserve_108_cents: reserve,
            closing_reserve_108_cents: closing_reserve,
        });
        plant = closing_plant;
        reserve = closing_reserve;
    }
    Ok(out)
}

fn two_line_entry(
    entity: &str,
    debit_account: &str,
    credit_account: &str,
    amount_cents: i128,
    description: &str,
    workflow: &str,
) -> Result<PostEntry, BridgeError> {
    if entity.trim().is_empty()
        || debit_account.trim().is_empty()
        || credit_account.trim().is_empty()
        || description.trim().is_empty()
        || amount_cents <= 0
    {
        return Err(BridgeError::InvalidInput(
            "entity, accounts, and description must be non-empty and amount_cents must be positive".into(),
        ));
    }
    let amount = Money::new(Ccy::Usd, amount_cents);
    Ok(PostEntry {
        description: description.to_owned(),
        source_workflow: Some(workflow.to_owned()),
        lines: vec![
            PostingLine {
                entity: entity.to_owned(),
                account: debit_account.to_owned(),
                side: Side::Debit,
                amount,
                dimensions: BTreeMap::new(),
                ecfr_citation: None,
                memo: None,
            },
            PostingLine {
                entity: entity.to_owned(),
                account: credit_account.to_owned(),
                side: Side::Credit,
                amount,
                dimensions: BTreeMap::new(),
                ecfr_citation: None,
                memo: None,
            },
        ],
    })
}

/// Build depreciation accrual `Dr <expense_account> (e.g. 403) / Cr 108`.
pub fn build_depreciation_entry(
    entity: &str,
    expense_account: &str,
    depreciation_cents: i128,
    description: &str,
) -> Result<PostEntry, BridgeError> {
    two_line_entry(
        entity,
        expense_account,
        "108",
        depreciation_cents,
        description,
        "Accrue",
    )
}

/// Build composite-group retirement at original cost with zero gain/loss: `Dr 108 / Cr <plant_account>`.
pub fn build_retirement_entry(
    entity: &str,
    plant_account: &str,
    original_cost_cents: i128,
    description: &str,
) -> Result<PostEntry, BridgeError> {
    two_line_entry(
        entity,
        "108",
        plant_account,
        original_cost_cents,
        description,
        "Reclass",
    )
}

/// Build cost-of-removal entry flowing through accumulated depreciation: `Dr 108 / Cr <cash_account>`.
pub fn build_removal_cost_entry(
    entity: &str,
    cash_account: &str,
    removal_cost_cents: i128,
    description: &str,
) -> Result<PostEntry, BridgeError> {
    two_line_entry(
        entity,
        "108",
        cash_account,
        removal_cost_cents,
        description,
        "RecordBill",
    )
}

/// Build gross salvage entry flowing through accumulated depreciation: `Dr <cash_account> / Cr 108`.
pub fn build_salvage_entry(
    entity: &str,
    cash_account: &str,
    salvage_cents: i128,
    description: &str,
) -> Result<PostEntry, BridgeError> {
    two_line_entry(
        entity,
        cash_account,
        "108",
        salvage_cents,
        description,
        "RecordInvoice",
    )
}
