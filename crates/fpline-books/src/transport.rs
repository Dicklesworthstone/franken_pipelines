//! Reconcile transport collections, refund provisions and measured fuel credits.
use super::{Error, Result, ScopeId, UsdMoney};
use fpline_money::{Rational, RoundingMode};
use std::collections::{BTreeMap, BTreeSet};

/// A positive true-up is gas owed back to shippers. Price each distinct
/// tracker once, preserving the direction even when several share a book.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FuelDeferral {
    Under(UsdMoney),
    Over(UsdMoney),
    Zero,
}

impl FuelDeferral {
    /// Part 201 debit, credit and gross USD amount for one priced boundary.
    /// A zero valuation still has a quantity witness but no journal legs.
    pub fn posting(self) -> Option<(&'static str, &'static str, UsdMoney)> {
        match self {
            Self::Under(n) => Some(("182.3", "854", n)),
            Self::Over(n) => Some(("854", "254", n)),
            Self::Zero => None,
        }
    }
}

pub fn value_fuel(closing_dth: Rational, cents_per_dth: Rational) -> Result<FuelDeferral> {
    if !cents_per_dth.is_positive() {
        return Err(Error::Invalid("nonpositive fuel index"));
    }
    let cents = closing_dth
        .checked_mul(cents_per_dth)
        .and_then(|v| v.round(RoundingMode::HalfEven))
        .map_err(|_| Error::Arithmetic)?
        .value;
    Ok(match cents {
        0 => FuelDeferral::Zero,
        1.. => FuelDeferral::Over(UsdMoney::new(cents)),
        n => FuelDeferral::Under(UsdMoney::new(n.checked_neg().ok_or(Error::Arithmetic)?)),
    })
}

#[derive(Clone, Debug)]
pub struct Charge {
    pub agreement: ScopeId,
    pub firm: UsdMoney,
    pub usage: UsdMoney,
    pub revenue: UsdMoney,
}

#[derive(Clone, Debug)]
pub struct Collection {
    pub agreement: ScopeId,
    pub receipt: ScopeId,
    pub amount: UsdMoney,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Revenue {
    pub firm: UsdMoney,
    pub usage: UsdMoney,
}

/// A retained bill's unpaid exposure at month end. Billing owns the interest
/// convention and rounding. Books can only reconcile the already priced cents.
#[derive(Clone, Debug)]
pub struct RefundExposure {
    pub agreement: ScopeId,
    pub shipper: ScopeId,
    pub principal: UsdMoney,
    pub interest: UsdMoney,
    pub total: UsdMoney,
}

#[derive(Debug, PartialEq, Eq)]
pub struct RefundProvision {
    pub by_shipper: BTreeMap<ScopeId, UsdMoney>,
    pub total: UsdMoney,
}

/// The caller binds the full exposed subset to original bill roots and
/// verifies full collection before posting. Never pool the principal limits.
pub fn reconcile_refunds(
    charges: &[Charge],
    exposures: &[RefundExposure],
) -> Result<RefundProvision> {
    let mut limits = BTreeMap::new();
    for c in charges {
        if limits.insert(&c.agreement, c.revenue.minor()).is_some() {
            return Err(Error::Invalid("duplicate refund basis"));
        }
    }
    let mut by_shipper = BTreeMap::new();
    let mut total = 0_i128;
    for e in exposures {
        let limit = limits
            .remove(&e.agreement)
            .ok_or(Error::Invalid("unknown or repeated refund agreement"))?;
        let principal = e.principal.minor();
        let interest = e.interest.minor();
        if principal <= 0
            || principal > limit
            || interest < 0
            || principal.checked_add(interest).ok_or(Error::Arithmetic)? != e.total.minor()
        {
            return Err(Error::Invalid("invalid refund provision"));
        }
        total = total
            .checked_add(e.total.minor())
            .ok_or(Error::Arithmetic)?;
        let balance = by_shipper
            .entry(e.shipper.clone())
            .or_insert(UsdMoney::new(0));
        *balance = UsdMoney::new(
            balance
                .minor()
                .checked_add(e.total.minor())
                .ok_or(Error::Arithmetic)?,
        );
    }
    if by_shipper.is_empty() {
        return Err(Error::Invalid("missing refund exposure"));
    }
    // One debit and one credit group per party in the monthly summary.
    if by_shipper.len() > 16 {
        return Err(Error::EntryBudgetExceeded);
    }
    Ok(RefundProvision {
        by_shipper,
        total: UsdMoney::new(total),
    })
}

/// This cash workpaper admits full settlement only. Check by agreement before
/// aggregation so one shipper's overpayment cannot clear another's shortfall.
pub fn reconcile(charges: &[Charge], collections: &[Collection]) -> Result<Revenue> {
    let add = |a: i128, b: i128| a.checked_add(b).ok_or(Error::Arithmetic);
    let mut due = BTreeMap::new();
    let mut firm = 0;
    let mut usage = 0;
    for charge in charges {
        let (f, u) = (charge.firm.minor(), charge.usage.minor());
        let total = add(f, u)?;
        if f < 0
            || u < 0
            || total <= 0
            || total != charge.revenue.minor()
            || due.insert(&charge.agreement, total).is_some()
        {
            return Err(Error::Invalid("unclassified or duplicate transport charge"));
        }
        firm = add(firm, f)?;
        usage = add(usage, u)?;
    }
    if add(firm, usage)? == 0 {
        return Err(Error::Invalid("empty transport period"));
    }
    let mut seen = BTreeSet::new();
    for collection in collections {
        let amount = collection.amount.minor();
        let outstanding = due
            .get_mut(&collection.agreement)
            .ok_or(Error::Invalid("unknown agreement"))?;
        if amount <= 0 || amount > *outstanding || !seen.insert(&collection.receipt) {
            return Err(Error::Invalid("invalid or repeated collection"));
        }
        *outstanding -= amount;
    }
    if due.values().any(|v| *v != 0) {
        return Err(Error::Invalid("unsettled transport charge"));
    }
    Ok(Revenue {
        firm: UsdMoney::new(firm),
        usage: UsdMoney::new(usage),
    })
}
