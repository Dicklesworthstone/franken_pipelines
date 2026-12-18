//! Single gas-day, synthetic comparisons (BD-1008). Dth principal is settled
//! once. Monetary equivalents do not represent another transfer or a journal.
//! Callers supply matched service, terms and an approved replacement price.
//! This calculation cannot admit a legal fact or establish physical feasibility.
use super::{Benefit, Error, Q, Rule, TrackerPeriod, Unit, fraction_of_one};
use fpline_money::RoundingMode;
use fpline_time::CivilDate;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GasDay<'a> {
    pub day: CivilDate,
    pub service: &'a str,
    pub quality: &'a str,
    pub receipts: Q,
    pub delivered: Q,
    pub fuel: Q,
    pub other_loss: Q,
    pub opening: Q,
    pub closing: Q,
}

impl GasDay<'_> {
    pub fn residual(self) -> Result<Q, Error> {
        if self.service.is_empty()
            || self.quality.is_empty()
            || [
                self.receipts,
                self.delivered,
                self.fuel,
                self.other_loss,
                self.opening,
                self.closing,
            ]
            .iter()
            .any(|q| q.numerator() < 0)
        {
            return Err(Error::Incompatible);
        }
        Ok(self
            .receipts
            .checked_sub(self.delivered)?
            .checked_sub(self.fuel)?
            .checked_sub(self.other_loss)?
            .checked_sub(self.closing.checked_sub(self.opening)?)?)
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Clause {
    /// Fixed delivered bill. A sharing rider can credit part of the saving.
    Fixed { owner_share: Q },
    /// Common recovery in both arms, with an even opening and baseline.
    Tracker { provisional: Q },
    /// In-kind bill varies with receipts, even at a constant fraction.
    Retention { fraction: Q },
}

#[derive(Clone, Copy, Debug)]
pub struct Terms {
    pub effective: CivilDate,
    pub end_exclusive: CivilDate,
    pub clause: Option<Clause>,
    pub approved_cents_per_dth: Option<Q>,
    pub owner_cost_cents: Q,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Effects {
    pub saved_dth: Q,
    /// Change in the bill before the separate credit, positive to operator.
    pub recovery_delta_dth: Q,
    pub tracker_due_dth: Q,
    pub credit_dth: Q,
    pub owner_dth: Q,
    pub shipper_dth: Q,
    pub owner_net_cents: i128,
    pub shipper_value_cents: i128,
}

/// Intervention less baseline. Negative savings stay signed. A tracker debit
/// is settled as additional recovery and a credit as a separate return.
pub fn compare(base: GasDay<'_>, action: GasDay<'_>, terms: Terms) -> Result<Effects, Error> {
    if base.day != action.day
        || base.day < terms.effective
        || base.day >= terms.end_exclusive
        || base.service != action.service
        || base.quality != action.quality
        || base.delivered != action.delivered
        || base.other_loss != action.other_loss
        || base.opening != action.opening
        || base.closing != action.closing
        || base.residual()? != Q::ZERO
        || action.residual()? != Q::ZERO
        || terms.owner_cost_cents.numerator() < 0
    {
        return Err(Error::Incompatible);
    }
    let saved = base.fuel.checked_sub(action.fuel)?;
    let gas = |amount| Benefit {
        unit: Unit::Dth,
        amount,
    };
    let (owner, recovery, due, credit) = match terms.clause.ok_or(Error::MissingCapture)? {
        Clause::Fixed { owner_share } => {
            if !fraction_of_one(owner_share) {
                return Err(Error::Incompatible);
            }
            let kept = Rule::ContractFixed
                .split(gas(saved.checked_mul(owner_share)?))?
                .owner;
            (kept, Q::ZERO, Q::ZERO, saved.checked_sub(kept)?)
        }
        Clause::Tracker { provisional } => {
            let period = TrackerPeriod {
                opening_credit: Q::ZERO,
                recovery: provisional,
                eligible_cost: action.fuel,
                separately_settled: Q::ZERO,
            };
            if (TrackerPeriod {
                eligible_cost: base.fuel,
                ..period
            })
            .closing_credit()?
                != Q::ZERO
            {
                return Err(Error::Incompatible);
            }
            let due = period.closing_credit()?;
            let split = Rule::Tracker.split(gas(due))?;
            let (recovery, credit) = if split.holder.numerator() < 0 {
                (split.holder.checked_neg()?, Q::ZERO)
            } else {
                (Q::ZERO, split.holder)
            };
            let settled = TrackerPeriod {
                recovery: provisional.checked_add(recovery)?,
                separately_settled: credit,
                ..period
            };
            if settled.closing_credit()? != Q::ZERO {
                return Err(Error::Incompatible);
            }
            (split.owner, recovery, due, credit)
        }
        Clause::Retention { fraction } => {
            let surplus =
                |d: GasDay<'_>| Benefit::fixed_fuel(fraction, d.receipts, d.fuel, d.other_loss);
            let change = surplus(action)?.amount.checked_sub(surplus(base)?.amount)?;
            let recovery = action
                .receipts
                .checked_sub(base.receipts)?
                .checked_mul(fraction)?;
            (
                Rule::FixedRetention.split(gas(change))?.owner,
                recovery,
                Q::ZERO,
                Q::ZERO,
            )
        }
    };
    let shipper = credit.checked_sub(recovery)?;
    if owner.checked_add(shipper)? != saved {
        return Err(Error::Incompatible);
    }
    let price = terms
        .approved_cents_per_dth
        .filter(|p| p.numerator() >= 0)
        .ok_or(Error::UnauthorizedFormula)?;
    let cents = |q: Q| q.round(RoundingMode::HalfEven).map(|r| r.value);
    Ok(Effects {
        saved_dth: saved,
        recovery_delta_dth: recovery,
        tracker_due_dth: due,
        credit_dth: credit,
        owner_dth: owner,
        shipper_dth: shipper,
        owner_net_cents: cents(
            owner
                .checked_mul(price)?
                .checked_sub(terms.owner_cost_cents)?,
        )?,
        shipper_value_cents: cents(shipper.checked_mul(price)?)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn q(n: i128) -> Q {
        Q::from_integer(n)
    }

    fn arm(fuel: i128) -> GasDay<'static> {
        GasDay {
            day: CivilDate::new(2026, 2, 1).unwrap(),
            service: "firm",
            quality: "dry",
            receipts: q(1000 + fuel),
            delivered: q(1000),
            fuel: q(fuel),
            other_loss: q(0),
            opening: q(50),
            closing: q(50),
        }
    }

    fn terms(clause: Clause) -> Terms {
        Terms {
            effective: arm(100).day,
            end_exclusive: arm(100).day.checked_add_days(1).unwrap(),
            clause: Some(clause),
            approved_cents_per_dth: Some(q(400)),
            owner_cost_cents: q(1500),
        }
    }

    #[test]
    fn both_signs_conserve_principal_and_true_up_exactly_once() {
        for fuel in 0..=200 {
            let saved = 100 - fuel;
            let t = terms(Clause::Tracker {
                provisional: q(100),
            });
            let out = compare(arm(100), arm(fuel), t).unwrap();
            assert_eq!(out.tracker_due_dth, q(saved));
            assert_eq!(out.credit_dth, q(saved.max(0)));
            assert_eq!(out.recovery_delta_dth, q((-saved).max(0)));
            assert_eq!(
                (out.owner_net_cents, out.shipper_value_cents),
                (-1500, 400 * saved)
            );
            for numerator in 0..=8 {
                let t = terms(Clause::Fixed {
                    owner_share: Q::new(numerator, 8).unwrap(),
                });
                let out = compare(arm(100), arm(fuel), t).unwrap();
                assert_eq!(out.owner_dth, Q::new(saved * numerator, 8).unwrap());
                assert_eq!(out.shipper_dth, Q::new(saved * (8 - numerator), 8).unwrap());
                assert_eq!(out.owner_net_cents, 50 * saved * numerator - 1500);
            }
        }
    }

    #[test]
    fn round_signed_net_once_and_vary_retention_with_receipts() {
        let t = terms(Clause::Retention {
            fraction: Q::new(1, 11).unwrap(),
        });
        let out = compare(arm(100), arm(90), t).unwrap();
        assert_eq!(out.owner_dth, Q::new(100, 11).unwrap());
        assert_eq!(out.shipper_dth, Q::new(10, 11).unwrap());
        assert_eq!((out.owner_net_cents, out.shipper_value_cents), (2136, 364));
        for (fuel, expected) in [(99, 0), (97, 2), (101, 0), (103, -2)] {
            let mut t = terms(Clause::Fixed {
                owner_share: Q::ONE,
            });
            t.approved_cents_per_dth = Some(Q::new(1, 2).unwrap());
            t.owner_cost_cents = Q::ZERO;
            assert_eq!(
                compare(arm(100), arm(fuel), t).unwrap().owner_net_cents,
                expected
            );
        }
    }

    #[test]
    fn balanced_but_unmatched_service_or_inventory_is_inadmissible() {
        let t = terms(Clause::Tracker {
            provisional: q(100),
        });
        for bad in [
            GasDay {
                quality: "wet",
                ..arm(90)
            },
            GasDay {
                service: "interruptible",
                ..arm(90)
            },
            GasDay {
                receipts: q(1091),
                delivered: q(1001),
                ..arm(90)
            },
            GasDay {
                receipts: q(1080),
                closing: q(40),
                ..arm(90)
            },
            GasDay {
                receipts: q(1089),
                other_loss: q(-1),
                ..arm(90)
            },
            GasDay {
                day: t.end_exclusive,
                ..arm(90)
            },
        ] {
            assert_eq!(compare(arm(100), bad, t), Err(Error::Incompatible));
        }
        assert_eq!(
            compare(
                arm(100),
                arm(90),
                terms(Clause::Tracker { provisional: q(99) })
            ),
            Err(Error::Incompatible)
        );
        assert_eq!(
            compare(
                arm(100),
                arm(90),
                terms(Clause::Fixed { owner_share: q(2) })
            ),
            Err(Error::Incompatible)
        );
        assert_eq!(
            compare(
                arm(100),
                arm(90),
                Terms {
                    effective: t.end_exclusive,
                    ..t
                }
            ),
            Err(Error::Incompatible)
        );
    }
}
