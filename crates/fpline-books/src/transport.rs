//! Reconcile final, already priced transport charges to explicit collections.
//! Neither a price calculator nor a source of account balances.
use super::{Error, Result, ScopeId, UsdMoney};
use std::collections::{BTreeMap, BTreeSet};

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
