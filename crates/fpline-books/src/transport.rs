//! Reconcile priced transport charges and value measured monthly fuel credits.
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
