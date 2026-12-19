//! Single gas-day, synthetic comparisons (BD-1008). Dth principal is settled
//! once. Monetary equivalents do not represent another transfer or a journal.
//! Callers supply matched service, terms and an approved replacement price.
//! This calculation cannot admit a legal fact or establish physical feasibility.
use super::{Benefit, Error, Q, Rule, TrackerPeriod, Unit, fraction_of_one};
use fpline_money::RoundingMode;
use fpline_time::CivilDate;
use fpline_units::rational::cmp_rational;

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
    /// The approved replacement price used in both principals' valuations.
    pub approved_cents_per_dth: Q,
    /// Incremental expense including any unposted invoice remainder.
    pub owner_cost_cents: Q,
    /// Change in the bill before the separate credit, positive to operator.
    pub recovery_delta_dth: Q,
    pub tracker_due_dth: Q,
    pub credit_dth: Q,
    pub owner_dth: Q,
    pub shipper_dth: Q,
    /// Value of the owner's share less the action cost, before rounding.
    pub exact_owner_net_cents: Q,
    /// Value of the shipper's share at the same replacement price.
    pub exact_shipper_value_cents: Q,
    /// Owner net rounded once to whole cents, ties to even.
    pub owner_net_cents: i128,
    /// Shipper value rounded independently to whole cents, ties to even.
    pub shipper_value_cents: i128,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OwnerPreference {
    Baseline,
    Tie,
    Intervention,
}

/// Values for which the owner's exact net is zero. This sensitivity
/// calculation grants no authority to change a price or contract.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BreakEven {
    /// The single value that gives a tie. With extra fuel use and no cost,
    /// zero is a tie and increasing the value favors the baseline.
    At(Q),
    /// Every admissible value gives a tie.
    EveryValue,
    /// No admissible value gives a tie.
    Unreachable,
}

// Solve exposure * value = cost for a nonnegative value and action cost.
// A zero exposure (e.g. a full true-up) never warrants division.
fn break_even(exposure: Q, cost: Q) -> Result<BreakEven, Error> {
    if exposure == Q::ZERO && cost == Q::ZERO {
        Ok(BreakEven::EveryValue)
    } else if cost == Q::ZERO {
        Ok(BreakEven::At(Q::ZERO))
    } else if !exposure.is_positive() {
        Ok(BreakEven::Unreachable)
    } else {
        Ok(BreakEven::At(cost.checked_div(exposure)?))
    }
}

impl Effects {
    /// Replacement price in cents per Dth at the actual clause's allocation.
    /// Only the owner's gas can pay for the intervention.
    pub fn break_even_price(&self) -> Result<BreakEven, Error> {
        break_even(self.owner_dth, self.owner_cost_cents)
    }

    /// Counterfactual fixed-contract share in [0, 1] at the approved price.
    /// Uses the physical saving before the actual clause distributes it.
    pub fn break_even_fixed_share(&self) -> Result<BreakEven, Error> {
        let (cost, saved, price) = (
            self.owner_cost_cents,
            self.saved_dth,
            self.approved_cents_per_dth,
        );
        if price == Q::ZERO {
            return break_even(Q::ZERO, cost);
        }
        if !saved.is_positive() || cost == Q::ZERO {
            return break_even(saved, cost);
        }
        // Each principal's value can fit even when the combined value
        // overflows. In that case compare per Dth or in units of gas.
        let (required, available) = if let Ok(gross) = saved.checked_mul(price) {
            (cost, gross)
        } else if let Ok(per_dth) = cost.checked_div(saved) {
            (per_dth, price)
        } else {
            (cost.checked_div(price)?, saved)
        };
        // An unaffordable ratio can itself be too large to represent.
        if cmp_rational(available, required).is_lt() {
            return Ok(BreakEven::Unreachable);
        }
        break_even(available, required)
    }

    /// Compare the two arms economically. Even half a cent of gain or loss
    /// rounds to zero, but only an exact zero is break-even.
    pub fn owner_preference(&self) -> OwnerPreference {
        match self.exact_owner_net_cents.numerator().cmp(&0) {
            std::cmp::Ordering::Less => OwnerPreference::Baseline,
            std::cmp::Ordering::Equal => OwnerPreference::Tie,
            std::cmp::Ordering::Greater => OwnerPreference::Intervention,
        }
    }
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
    let exact_owner_net_cents = owner
        .checked_mul(price)?
        .checked_sub(terms.owner_cost_cents)?;
    let exact_shipper_value_cents = shipper.checked_mul(price)?;
    let cents = |q: Q| q.round(RoundingMode::HalfEven).map(|r| r.value);
    Ok(Effects {
        saved_dth: saved,
        approved_cents_per_dth: price,
        owner_cost_cents: terms.owner_cost_cents,
        recovery_delta_dth: recovery,
        tracker_due_dth: due,
        credit_dth: credit,
        owner_dth: owner,
        shipper_dth: shipper,
        exact_owner_net_cents,
        exact_shipper_value_cents,
        owner_net_cents: cents(exact_owner_net_cents)?,
        shipper_value_cents: cents(exact_shipper_value_cents)?,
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
    fn break_even_price_uses_only_the_owners_gas() {
        let share = Q::new(3, 8).unwrap();
        for (clause, price) in [
            (
                Clause::Fixed {
                    owner_share: Q::ONE,
                },
                BreakEven::At(q(150)),
            ),
            (Clause::Fixed { owner_share: share }, BreakEven::At(q(400))),
            (
                Clause::Fixed {
                    owner_share: Q::ZERO,
                },
                BreakEven::Unreachable,
            ),
            (
                Clause::Tracker {
                    provisional: q(100),
                },
                BreakEven::Unreachable,
            ),
            (
                Clause::Retention {
                    fraction: Q::new(1, 11).unwrap(),
                },
                BreakEven::At(q(165)),
            ),
        ] {
            let t = terms(clause);
            let out = compare(arm(100), arm(90), t).unwrap();
            assert_eq!(out.approved_cents_per_dth, q(400));
            assert_eq!(out.owner_cost_cents, q(1500));
            assert_eq!(out.break_even_price(), Ok(price));
            assert_eq!(out.break_even_fixed_share(), Ok(BreakEven::At(share)));
            if let BreakEven::At(p) = price {
                let at = Terms {
                    approved_cents_per_dth: Some(p),
                    ..t
                };
                assert_eq!(
                    compare(arm(100), arm(90), at).unwrap().owner_preference(),
                    OwnerPreference::Tie
                );
            }
        }
    }

    #[test]
    fn fractional_cost_thresholds_reprice_to_exact_ties() {
        let t = Terms {
            owner_cost_cents: Q::new(1501, 2).unwrap(),
            ..terms(Clause::Fixed {
                owner_share: Q::new(2, 3).unwrap(),
            })
        };
        for saved in 1..=100 {
            let apply = |terms| compare(arm(100), arm(100 - saved), terms).unwrap();
            let out = apply(t);
            let BreakEven::At(price) = out.break_even_price().unwrap() else {
                panic!("each positive saving admits a price");
            };
            for (tick, preference) in [
                (-1, OwnerPreference::Baseline),
                (0, OwnerPreference::Tie),
                (1, OwnerPreference::Intervention),
            ] {
                let p = price.checked_add(Q::new(tick, 1000).unwrap()).unwrap();
                let repriced = apply(Terms {
                    approved_cents_per_dth: Some(p),
                    ..t
                });
                assert_eq!(repriced.owner_preference(), preference);
                assert_eq!(repriced.owner_net_cents, 0);
            }
            if saved == 1 {
                assert_eq!(out.break_even_fixed_share(), Ok(BreakEven::Unreachable));
            } else {
                let BreakEven::At(owner_share) = out.break_even_fixed_share().unwrap() else {
                    panic!("at least 800 cents of gas covers 750.5 cents");
                };
                let split = apply(Terms {
                    clause: Some(Clause::Fixed { owner_share }),
                    ..t
                });
                assert_eq!(split.owner_preference(), OwnerPreference::Tie);
            }
        }
    }

    #[test]
    fn break_even_distinguishes_zero_from_all_and_unreachable() {
        use BreakEven::{At, EveryValue, Unreachable};
        for (fuel, cost, price, expected_price, expected_share) in [
            (90, 1500, 150, At(q(150)), At(Q::ONE)),
            (90, 1500, 149, At(q(150)), Unreachable),
            (90, 1500, 0, At(q(150)), Unreachable),
            (90, 0, 0, At(Q::ZERO), EveryValue),
            (100, 0, 400, EveryValue, EveryValue),
            (100, 1, 400, Unreachable, Unreachable),
            (110, 0, 400, At(Q::ZERO), At(Q::ZERO)),
            (110, 1, 400, Unreachable, Unreachable),
        ] {
            let t = Terms {
                approved_cents_per_dth: Some(q(price)),
                owner_cost_cents: q(cost),
                ..terms(Clause::Fixed {
                    owner_share: Q::ONE,
                })
            };
            let out = compare(arm(100), arm(fuel), t).unwrap();
            assert_eq!(out.break_even_price(), Ok(expected_price));
            assert_eq!(out.break_even_fixed_share(), Ok(expected_share));
        }
    }

    #[test]
    fn overflow_in_a_price_sensitivity_does_not_invalidate_the_comparison() {
        let tiny = Q::new(1, i128::MAX as u128).unwrap();
        let t = Terms {
            approved_cents_per_dth: Some(Q::ZERO),
            owner_cost_cents: q(2),
            ..terms(Clause::Fixed { owner_share: tiny })
        };
        let out = compare(arm(100), arm(99), t).unwrap();
        assert_eq!(out.break_even_price(), Err(Error::Arithmetic));
        assert_eq!(out.owner_preference(), OwnerPreference::Baseline);
        let t = Terms {
            approved_cents_per_dth: Some(tiny),
            clause: Some(Clause::Fixed {
                owner_share: Q::ZERO,
            }),
            ..t
        };
        let out = compare(arm(100), arm(99), t).unwrap();
        assert_eq!(out.break_even_fixed_share(), Ok(BreakEven::Unreachable));
    }

    #[test]
    fn fixed_share_can_fit_even_when_the_combined_gas_value_overflows() {
        let t = Terms {
            approved_cents_per_dth: Some(q(i128::MAX)),
            owner_cost_cents: q(2),
            ..terms(Clause::Fixed {
                owner_share: Q::new(1, 2).unwrap(),
            })
        };
        let out = compare(arm(100), arm(98), t).unwrap();
        assert_eq!(out.exact_shipper_value_cents, q(i128::MAX));
        assert_eq!(out.exact_owner_net_cents, q(i128::MAX - 2));
        assert_eq!(
            out.break_even_fixed_share(),
            Ok(BreakEven::At(Q::new(1, i128::MAX as u128).unwrap()))
        );

        // At 1.5 Dth saved, both the gross value and the numerator of
        // cost per Dth overflow. Exactly one Dth covers the cost.
        let price = q(i128::MAX - 5);
        let share = Q::new(2, 3).unwrap();
        let t = Terms {
            approved_cents_per_dth: Some(price),
            owner_cost_cents: price,
            ..terms(Clause::Fixed { owner_share: share })
        };
        let action = GasDay {
            fuel: Q::new(197, 2).unwrap(),
            receipts: Q::new(2197, 2).unwrap(),
            ..arm(98)
        };
        let out = compare(arm(100), action, t).unwrap();
        assert_eq!(out.owner_preference(), OwnerPreference::Tie);
        assert_eq!(out.break_even_fixed_share(), Ok(BreakEven::At(share)));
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
            assert_eq!(out.exact_owner_net_cents, q(-1500));
            assert_eq!(out.exact_shipper_value_cents, q(400 * saved));
            assert_eq!(out.owner_preference(), OwnerPreference::Baseline);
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
                assert_eq!(
                    out.exact_owner_net_cents
                        .checked_add(out.exact_shipper_value_cents)
                        .unwrap(),
                    q(400 * saved - 1500)
                );
            }
        }
    }

    #[test]
    fn only_exact_break_even_is_a_tie() {
        // At 3/8 capture the owner keeps 15/4 Dth. Sweep both sides
        // of 400 cents/Dth in increments worth 1/80 cent to the owner.
        for tick in -40..=40 {
            let mut t = terms(Clause::Fixed {
                owner_share: Q::new(3, 8).unwrap(),
            });
            t.approved_cents_per_dth = Some(Q::new(120_000 + tick, 300).unwrap());
            let out = compare(arm(100), arm(90), t).unwrap();
            assert_eq!(out.owner_net_cents, 0);
            assert_eq!(out.exact_owner_net_cents, Q::new(tick, 80).unwrap());
            assert_eq!(
                out.exact_shipper_value_cents,
                Q::new(120_000 + tick, 48).unwrap()
            );
            let expected = match tick {
                ..0 => OwnerPreference::Baseline,
                0 => OwnerPreference::Tie,
                _ => OwnerPreference::Intervention,
            };
            assert_eq!(out.owner_preference(), expected);
        }
    }

    #[test]
    fn fractional_cost_counts_even_with_zero_savings() {
        let mut t = terms(Clause::Tracker {
            provisional: q(100),
        });
        t.owner_cost_cents = Q::new(1, 4).unwrap();
        let out = compare(arm(100), arm(100), t).unwrap();
        assert_eq!(out.owner_net_cents, 0);
        assert_eq!(out.exact_owner_net_cents, Q::new(-1, 4).unwrap());
        assert_eq!(out.owner_preference(), OwnerPreference::Baseline);
        t.owner_cost_cents = Q::ZERO;
        let free = compare(arm(100), arm(90), t).unwrap();
        assert_eq!(free.exact_shipper_value_cents, q(4000));
        assert_eq!(free.owner_preference(), OwnerPreference::Tie);
        assert_eq!(free.break_even_price(), Ok(BreakEven::EveryValue));
        assert_eq!(free.break_even_fixed_share(), Ok(BreakEven::At(Q::ZERO)));
    }

    #[test]
    fn round_signed_net_once_and_vary_retention_with_receipts() {
        let t = terms(Clause::Retention {
            fraction: Q::new(1, 11).unwrap(),
        });
        let out = compare(arm(100), arm(90), t).unwrap();
        assert_eq!(out.owner_dth, Q::new(100, 11).unwrap());
        assert_eq!(out.shipper_dth, Q::new(10, 11).unwrap());
        assert_eq!(out.exact_owner_net_cents, Q::new(23_500, 11).unwrap());
        assert_eq!(out.exact_shipper_value_cents, Q::new(4000, 11).unwrap());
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
