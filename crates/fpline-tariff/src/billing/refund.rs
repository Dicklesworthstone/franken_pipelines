//! Illustrative §8.4 convention. Calendar-quarter annual rates, fixed
//! /365 and both endpoints included. Retain the unpaid partial quarter.
use super::{CivilDate, Money, Q, Refusal, Result, cents, nonnegative};
use std::collections::BTreeMap;

#[derive(Clone, Debug)]
pub struct Order {
    pub final_order: CivilDate,
    pub due: Option<CivilDate>,
    pub report_due: Option<CivilDate>,
    pub payment: CivilDate,
    /// The rates are decimal fractions, keyed by (year, 1-based quarter).
    pub prime: BTreeMap<(i32, u8), Q>,
    /// Original excess collections in exact cents. Days without collections
    /// still accrue interest on the outstanding balance.
    pub collections: BTreeMap<CivilDate, Q>,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Refund {
    pub principal: Money,
    pub interest: Money,
    pub total: Money,
    pub due: CivilDate,
    pub report_due: CivilDate,
    pub payment: CivilDate,
    pub accrued_at_quarter_end: BTreeMap<CivilDate, Q>,
}

/// Synthetic unpaid exposure through the named day, inclusive. The amount
/// does not authorize payment or imply that settlement has occurred.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Accrual {
    pub through: CivilDate,
    pub principal: Money,
    pub interest: Money,
    pub total: Money,
    pub accrued_at_quarter_end: BTreeMap<CivilDate, Q>,
}

impl Order {
    fn deadlines(&self) -> Result<(CivilDate, CivilDate)> {
        if self.collections.is_empty() {
            return Err(Refusal(201));
        }
        let due = match self.due {
            Some(d) => d,
            None => self
                .final_order
                .checked_add_days(60)
                .map_err(|_| Refusal(103))?,
        };
        let report_due = match self.report_due {
            Some(d) => d,
            None => self
                .payment
                .checked_add_days(30)
                .map_err(|_| Refusal(103))?,
        };
        if due < self.final_order
            || self.payment < self.final_order
            || self.payment > due
            || report_due < self.payment
            || self.collections.keys().any(|d| *d > self.payment)
        {
            return Err(Refusal(708));
        }
        Ok((due, report_due))
    }

    /// Use the same daily calculation as the payment illustration, without
    /// pulling later collections or later quarters' rates into this cut.
    pub fn accrue_through(&self, through: CivilDate) -> Result<Accrual> {
        self.deadlines()?;
        self.accrual(through)
    }

    fn accrual(&self, through: CivilDate) -> Result<Accrual> {
        let mut day = *self.collections.keys().next().ok_or(Refusal(201))?;
        if through < day || through > self.payment {
            return Err(Refusal(708));
        }
        let (mut principal, mut balance, mut accrued) = (Q::ZERO, Q::ZERO, Q::ZERO);
        let mut accrued_at_quarter_end = BTreeMap::new();
        loop {
            let key = (day.year(), (day.month() - 1) / 3 + 1);
            let rate = nonnegative(*self.prime.get(&key).ok_or(Refusal(201))?)?;
            if let Some(&amount) = self.collections.get(&day) {
                principal = principal.checked_add(nonnegative(amount)?)?;
                balance = balance.checked_add(amount)?;
            }
            let daily = rate.checked_div(Q::from_integer(365))?;
            accrued = accrued.checked_add(balance.checked_mul(daily)?)?;
            if day.month() % 3 == 0
                && day.day()
                    == fpline_time::Month::new(day.year(), day.month())
                        .map_err(|_| Refusal(103))?
                        .end_inclusive()
                        .day()
            {
                accrued_at_quarter_end.insert(day, accrued);
                balance = balance.checked_add(accrued)?;
                accrued = Q::ZERO;
            }
            if day == through {
                break;
            }
            day = day.checked_add_days(1).map_err(|_| Refusal(103))?;
        }
        let total = cents(balance.checked_add(accrued)?)?;
        let principal = cents(principal)?;
        let interest = total.checked_sub(principal).map_err(|_| Refusal(103))?;
        Ok(Accrual {
            through,
            principal,
            interest,
            total,
            accrued_at_quarter_end,
        })
    }

    pub fn calculate(&self) -> Result<Refund> {
        let (due, report_due) = self.deadlines()?;
        let accrued = self.accrual(self.payment)?;
        Ok(Refund {
            principal: accrued.principal,
            interest: accrued.interest,
            total: accrued.total,
            due,
            report_due,
            payment: self.payment,
            accrued_at_quarter_end: accrued.accrued_at_quarter_end,
        })
    }
}
impl Refund {
    pub fn verify_payment(
        &self,
        paid: Option<Money>,
        date: CivilDate,
        reported: CivilDate,
    ) -> Result<()> {
        if paid != Some(self.total)
            || date != self.payment
            || date > self.due
            || reported < date
            || reported > self.report_due
        {
            return Err(Refusal(708));
        }
        Ok(())
    }
}
