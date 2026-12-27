//! Dated compressor economics (BD-1018). Compare two applications of one
//! reviewed clause. Gas inventory, obligations and cash use different units.
//! A reset ends the right to repeat a saving. It never revises an issued bill.
use super::{
    Benefit, CaptureAttribution, Error, Objective, Q, Rule, Split, TrackerCash, TrackerPeriod, Unit,
};
use fpline_claim::SourceSha256;
use fpline_core::{Digest, WorldId, hash::sha256_bytes};
use fpline_time::{Instant, TimeInterval};
use fpline_units::rational::{cmp_rational, format_rational};

/// Fuel purchase and contract inputs, all in Dth. The station reader checks
/// delivery, quality, inventory and service equality before the tariff step.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Flow {
    pub receipts: Q,
    pub fuel: Q,
    pub signed_lauf: Q,
}

/// A negative recovery is an adjustment on the bill. Paid credits are
/// separate positive amounts and cannot also be returned at final settlement.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Bill {
    pub recovery: Q,
    pub paid_credit: Q,
}

/// Signed incremental owner flows in cents, under the frozen clause. These
/// must exclude the principal. The three settlement factors follow D-24.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Financing {
    pub timing_now: Q,
    pub interest_at_settlement: Q,
    pub provisional_factor: Q,
    pub settlement_factors: [Q; 3],
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[allow(clippy::large_enum_variant)]
pub enum Mechanism {
    ContractFixed,
    FixedRetention {
        fraction: Q,
    },
    Tracker {
        opening_credit: Q,
        baseline: Bill,
        action: Bill,
        financing: Option<Financing>,
    },
    CosEmbedded,
    PassThrough,
}

impl Mechanism {
    pub fn rule(self) -> Rule {
        match self {
            Self::ContractFixed => Rule::ContractFixed,
            Self::FixedRetention { .. } => Rule::FixedRetention,
            Self::Tracker { .. } => Rule::Tracker,
            Self::CosEmbedded => Rule::CosEmbedded,
            Self::PassThrough => Rule::PassThrough,
        }
    }
}

/// A reset with a cited cost-based successor gives the next saving to the
/// shipper. Without that authority the next saving has no admitted recipient.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Reset {
    RepriceToCost,
    Unspecified,
}

/// The interpretation binds the exact replacement quote (including an
/// explicit valuation of in-kind Dth), settlement authority and expiry.
/// The caller must obtain the mapping from the legal selection independently.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Terms {
    pub mechanism: Mechanism,
    pub quote: Digest,
    pub cents_per_dth: Q,
    pub until: Instant,
    pub reset: Reset,
}

impl Terms {
    /// Versioned, unambiguous encoding. Every field is a fixed spelling, a
    /// hexadecimal digest, a signed integer or a canonical reduced fraction.
    pub fn interpretation(self) -> Result<SourceSha256, Error> {
        if self.quote.as_bytes() == &[0; 32] || !self.cents_per_dth.is_positive() {
            return Err(Error::UnauthorizedFormula);
        }
        let mut fields = vec![
            "fpline.compressor-recovery/1".into(),
            self.mechanism.rule().class().into(),
            "approved_same_quality_purchase_offset_usd_cents_per_dth".into(),
            self.quote.to_hex(),
            format_rational(self.cents_per_dth),
            self.until.unix_seconds().to_string(),
            match self.reset {
                Reset::RepriceToCost => "reprice_to_cost",
                Reset::Unspecified => "unspecified",
            }
            .into(),
        ];
        match self.mechanism {
            Mechanism::FixedRetention { fraction } => fields.push(format_rational(fraction)),
            Mechanism::Tracker {
                opening_credit,
                baseline,
                action,
                financing,
            } => {
                fields.extend(
                    [
                        opening_credit,
                        baseline.recovery,
                        baseline.paid_credit,
                        action.recovery,
                        action.paid_credit,
                    ]
                    .map(format_rational),
                );
                if let Some(f) = financing {
                    fields.extend(
                        [f.timing_now, f.interest_at_settlement, f.provisional_factor]
                            .into_iter()
                            .chain(f.settlement_factors)
                            .map(format_rational),
                    );
                }
            }
            _ => {}
        }
        let digest = Digest::from_bytes(sha256_bytes(fields.join("\0").as_bytes()));
        SourceSha256::parse_hex(&digest.to_hex()).map_err(|_| Error::Incompatible)
    }
}

/// A point-in-time position. Sweeping a deficit increases recovery and
/// sweeping an excess increases credits, never both. All quantities are Dth.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Position {
    pub incurred: TrackerPeriod,
    pub credit_before_sweep: Q,
    pub additional_recovery: Q,
    pub returned_credit: Q,
    pub closing_credit: Q,
}

impl Position {
    fn evaluate(
        opening_credit: Q,
        bill: Bill,
        eligible_cost: Q,
        settle: bool,
    ) -> Result<Self, Error> {
        let incurred = TrackerPeriod {
            opening_credit,
            recovery: bill.recovery,
            eligible_cost,
            separately_settled: bill.paid_credit,
        };
        let due = incurred.closing_credit()?;
        // A payment cannot turn a credit into a fresh debit.
        if eligible_cost.numerator() < 0 || (bill.paid_credit.is_positive() && due.numerator() < 0)
        {
            return Err(Error::Incompatible);
        }
        let returned_credit = if settle && due.is_positive() {
            due
        } else {
            Q::ZERO
        };
        let additional_recovery = if settle && due.numerator() < 0 {
            due.checked_neg()?
        } else {
            Q::ZERO
        };
        let closed = TrackerPeriod {
            recovery: bill.recovery.checked_add(additional_recovery)?,
            separately_settled: bill.paid_credit.checked_add(returned_credit)?,
            ..incurred
        };
        let closing_credit = closed.closing_credit()?;
        if settle && closing_credit != Q::ZERO {
            return Err(Error::Incompatible);
        }
        Ok(Self {
            incurred,
            credit_before_sweep: due,
            additional_recovery,
            returned_credit,
            closing_credit,
        })
    }

    fn net_receipts(self) -> Result<Q, Error> {
        Ok(self
            .incurred
            .recovery
            .checked_add(self.additional_recovery)?
            .checked_sub(self.incurred.separately_settled)?
            .checked_sub(self.returned_credit)?)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TrueUp {
    pub baseline: Position,
    pub action: Position,
    /// Difference in net Dth received by the operator to date.
    pub billed_delta: Q,
    /// Positive amounts remain due to the shipper.
    pub outstanding_delta: Q,
}

fn true_up(opening: Q, bills: [Bill; 2], fuel: [Q; 2], settle: bool) -> Result<TrueUp, Error> {
    let baseline = Position::evaluate(opening, bills[0], fuel[0], settle)?;
    let action = Position::evaluate(opening, bills[1], fuel[1], settle)?;
    let billed_delta = action
        .net_receipts()?
        .checked_sub(baseline.net_receipts()?)?;
    let outstanding_delta = action.closing_credit.checked_sub(baseline.closing_credit)?;
    if outstanding_delta.checked_sub(billed_delta)? != fuel[0].checked_sub(fuel[1])? {
        return Err(Error::Incompatible);
    }
    Ok(TrueUp {
        baseline,
        action,
        billed_delta,
        outstanding_delta,
    })
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Carry {
    pub cash_cents: Q,
    pub value_cents: Q,
    pub sensitivity_cents: [Q; 3],
}

impl Carry {
    pub const ZERO: Self = Self {
        cash_cents: Q::ZERO,
        value_cents: Q::ZERO,
        sensitivity_cents: [Q::ZERO; 3],
    };
    fn evaluate(
        terms: Financing,
        authority: &CaptureAttribution,
        outstanding: Q,
        settled: bool,
    ) -> Result<Self, Error> {
        let projection = TrackerCash {
            timing_now: terms.timing_now,
            interest_at_settlement: terms.interest_at_settlement,
            deferred_credit: outstanding,
            provisional_factor: terms.provisional_factor,
            settlement_factors: terms.settlement_factors,
        }
        .provisional(authority)?;
        if settled {
            let realized = terms.timing_now.checked_add(terms.interest_at_settlement)?;
            Ok(Self {
                cash_cents: realized,
                value_cents: realized,
                sensitivity_cents: [realized; 3],
            })
        } else {
            Ok(Self {
                cash_cents: terms.timing_now,
                value_cents: projection.provisional_owner,
                sensitivity_cents: projection.owner_effects,
            })
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Preference {
    Baseline,
    Intervention,
    Unresolved,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Choice {
    pub low_cents: Q,
    pub high_cents: Q,
    pub preference: Preference,
}

fn choice(net: Q, carry: Carry, uncertainty: Q) -> Result<Choice, Error> {
    if uncertainty.numerator() < 0 {
        return Err(Error::Incompatible);
    }
    let middle = net.checked_add(carry.value_cents)?;
    let (mut low, mut high) = (middle, middle);
    for financing in carry.sensitivity_cents {
        let value = net.checked_add(financing)?;
        if cmp_rational(value, low).is_lt() {
            low = value;
        }
        if cmp_rational(value, high).is_gt() {
            high = value;
        }
    }
    let low_cents = low.checked_sub(uncertainty)?;
    let high_cents = high.checked_add(uncertainty)?;
    let preference = if low_cents.is_positive() {
        Preference::Intervention
    } else if high_cents.numerator() < 0 {
        Preference::Baseline
    } else {
        Preference::Unresolved
    };
    Ok(Choice {
        low_cents,
        high_cents,
        preference,
    })
}

/// The historical split uses the admitted unit. The monetary columns value
/// it exactly once. Outstanding principal is a liability, never an earning.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Outcome {
    pub saved_dth: Q,
    pub principal: Split,
    pub owner_principal_cents: Q,
    pub shipper_cents: Q,
    pub cost_cents: Q,
    pub owner_cash_cents: Q,
    pub outstanding_cents: Q,
    pub carry: Carry,
    pub owner_net_cents: Q,
    pub decision: Choice,
    pub tracker: Option<TrueUp>,
    /// Whether the original clause still governs at the requested instant.
    pub active: bool,
    /// No owner holding right for a tracker or pass-through.
    pub owner_holds: bool,
    /// Valuation of one further occurrence. A lapsed agreement cannot grant
    /// new earnings. The original service-period outcome above stays intact.
    pub continuation_cents: Split,
    pub repeat: Choice,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Change {
    pub baseline: Flow,
    pub action: Flow,
    pub cost_cents: Q,
    /// Symmetric bound on the net change, independent of D-24 scenarios.
    pub uncertainty_cents: Q,
}

impl Change {
    fn saved(self) -> Result<Q, Error> {
        for flow in [self.baseline, self.action] {
            if flow.receipts.numerator() < 0 || flow.fuel.numerator() < 0 {
                return Err(Error::Incompatible);
            }
        }
        let saved = self.baseline.fuel.checked_sub(self.action.fuel)?;
        if self.baseline.signed_lauf != self.action.signed_lauf
            || self.baseline.receipts.checked_sub(self.action.receipts)? != saved
        {
            return Err(Error::Incompatible);
        }
        Ok(saved)
    }

    fn benefit(self, mechanism: Mechanism, saved: Q, gross: Q) -> Result<(Benefit, Q), Error> {
        let money = Benefit {
            unit: Unit::UsdMinor,
            amount: gross,
        };
        let gas = |amount| Benefit {
            unit: Unit::Dth,
            amount,
        };
        Ok(match mechanism {
            Mechanism::FixedRetention { fraction } => {
                let surplus =
                    |f: Flow| Benefit::fixed_fuel(fraction, f.receipts, f.fuel, f.signed_lauf);
                let change = surplus(self.action)?
                    .amount
                    .checked_sub(surplus(self.baseline)?.amount)?;
                let bill_saving = self
                    .baseline
                    .receipts
                    .checked_sub(self.action.receipts)?
                    .checked_mul(fraction)?;
                (gas(change), bill_saving)
            }
            Mechanism::Tracker { .. } => (gas(saved), Q::ZERO),
            Mechanism::ContractFixed | Mechanism::CosEmbedded | Mechanism::PassThrough => {
                (money, Q::ZERO)
            }
        })
    }

    /// Issue time belongs to the service close. The observation instant here
    /// selects the contractual settlement state for that completed period.
    pub fn price(
        self,
        world: &WorldId,
        period: TimeInterval,
        authority: &CaptureAttribution,
        terms: Terms,
        at: Instant,
    ) -> Result<Outcome, Error> {
        let rule = terms.mechanism.rule();
        if !matches!(world, WorldId::Sim { .. })
            || authority.term().as_str() != "fuel"
            || authority.single_cut_for(world, period).is_none()
            || authority.interval().end() != terms.until
            || at < period.end()
        {
            return Err(Error::MissingCapture);
        }
        if rule != authority.rule() || terms.interpretation()? != authority.interpretation() {
            return Err(Error::UnauthorizedFormula);
        }
        let active = at < terms.until;
        let owner_holds = active && rule.owner_keeps_principal();
        let saved_dth = self.saved()?;
        let price = terms.cents_per_dth;
        let gross = saved_dth.checked_mul(price)?;
        let (benefit, bill_saving) = self.benefit(terms.mechanism, saved_dth, gross)?;
        let mut principal = Objective::default().record(
            authority.term().clone(),
            benefit,
            Some(authority),
            false,
        )?;
        // With receipt-based retention, falling receipts reduce the bill too.
        // Only the residual surplus is subject to the owner's retention share.
        principal.holder = principal.holder.checked_add(bill_saving)?;
        let cents = |q: Q| match principal.unit {
            Unit::Dth => Ok(q.checked_mul(price)?),
            Unit::UsdMinor => Ok(q),
            Unit::CadMinor => Err(Error::Incompatible),
        };
        let owner_principal_cents = cents(principal.owner)?;
        let shipper_cents = cents(principal.holder)?;
        if owner_principal_cents.checked_add(shipper_cents)? != gross || principal.system != Q::ZERO
        {
            return Err(Error::Incompatible);
        }
        let mut tracker = None;
        let mut outstanding_cents = Q::ZERO;
        let mut carry = Carry::ZERO;
        let mut realized = owner_principal_cents;
        if let Mechanism::Tracker {
            opening_credit,
            baseline,
            action,
            financing,
        } = terms.mechanism
        {
            let ledger = true_up(
                opening_credit,
                [baseline, action],
                [self.baseline.fuel, self.action.fuel],
                !active,
            )?;
            outstanding_cents = ledger.outstanding_delta.checked_mul(price)?;
            realized = saved_dth
                .checked_add(ledger.billed_delta)?
                .checked_mul(price)?;
            if let Some(finance) = financing {
                carry = Carry::evaluate(finance, authority, outstanding_cents, !active)?;
            }
            tracker = Some(ledger);
        }
        let owner_cash_cents = realized
            .checked_sub(self.cost_cents)?
            .checked_add(carry.cash_cents)?;
        let net = owner_principal_cents.checked_sub(self.cost_cents)?;
        if owner_cash_cents
            .checked_sub(carry.cash_cents)?
            .checked_sub(outstanding_cents)?
            != net
        {
            return Err(Error::Incompatible);
        }
        let decision = choice(net, carry, self.uncertainty_cents)?;
        let owner_net_cents = net.checked_add(carry.value_cents)?;
        let continuation_cents = if active {
            Split {
                unit: Unit::UsdMinor,
                owner: owner_principal_cents,
                holder: shipper_cents,
                system: Q::ZERO,
            }
        } else {
            let next = Benefit {
                unit: Unit::UsdMinor,
                amount: gross,
            };
            match terms.reset {
                Reset::RepriceToCost => Rule::PassThrough.split(next)?,
                Reset::Unspecified => next.unattributed(),
            }
        };
        let repeat = if active {
            decision
        } else {
            let mut next = choice(
                continuation_cents.owner.checked_sub(self.cost_cents)?,
                Carry::ZERO,
                self.uncertainty_cents,
            )?;
            if terms.reset == Reset::Unspecified {
                // Display both ends of the unresolved principal range. A
                // missing successor does not establish a zero owner share.
                let all = choice(
                    gross.checked_sub(self.cost_cents)?,
                    Carry::ZERO,
                    self.uncertainty_cents,
                )?;
                if cmp_rational(all.low_cents, next.low_cents).is_lt() {
                    next.low_cents = all.low_cents;
                }
                if cmp_rational(all.high_cents, next.high_cents).is_gt() {
                    next.high_cents = all.high_cents;
                }
                next.preference = Preference::Unresolved;
            }
            next
        };
        Ok(Outcome {
            saved_dth,
            principal,
            owner_principal_cents,
            shipper_cents,
            cost_cents: self.cost_cents,
            owner_cash_cents,
            outstanding_cents,
            carry,
            owner_net_cents,
            decision,
            tracker,
            active,
            owner_holds,
            continuation_cents,
            repeat,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn q(n: i128) -> Q {
        Q::from_integer(n)
    }
    fn bill(recovered: i128, paid: i128) -> Bill {
        Bill {
            recovery: q(recovered),
            paid_credit: q(paid),
        }
    }

    #[test]
    fn opening_credit_and_partial_payment_cannot_be_settled_twice() {
        let bills = [bill(90, 0), bill(90, 4)];
        let before = true_up(q(10), bills, [q(100), q(90)], false).unwrap();
        assert_eq!(before.baseline.closing_credit, Q::ZERO);
        assert_eq!(before.action.closing_credit, q(6));
        assert_eq!(before.billed_delta, q(-4));
        let after = true_up(q(10), bills, [q(100), q(90)], true).unwrap();
        assert_eq!(after.action.returned_credit, q(6));
        assert_eq!(after.billed_delta, q(-10));
        assert_eq!(after.outstanding_delta, Q::ZERO);
        for invalid in [bill(90, 11), bill(90, -1)] {
            assert_eq!(
                Position::evaluate(q(10), invalid, q(90), true),
                Err(Error::Incompatible)
            );
        }
    }

    #[test]
    fn signed_recovery_conserves_principal_before_and_after_settlement() {
        // Recovery can change sign even for an unchanged physical saving.
        for opening in [-3, 0, 10] {
            for recovery in [-100, 0, 90, 100, 113] {
                for fuel in 80..=120 {
                    let bills = [bill(recovery, 0), bill(2 * recovery - 100, 0)];
                    for settle in [false, true] {
                        let result = true_up(q(opening), bills, [q(100), q(fuel)], settle).unwrap();
                        let due = opening + 2 * recovery - 100 - fuel;
                        assert_eq!(result.action.credit_before_sweep, q(due));
                        assert_eq!(
                            result.action.closing_credit,
                            q(if settle { 0 } else { due })
                        );
                        assert_eq!(
                            result
                                .outstanding_delta
                                .checked_sub(result.billed_delta)
                                .unwrap(),
                            q(100 - fuel)
                        );
                        if settle {
                            assert_eq!(result.action.returned_credit, q(due.max(0)));
                            assert_eq!(result.action.additional_recovery, q((-due).max(0)));
                            assert_eq!(result.billed_delta, q(fuel - 100));
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn surplus_uses_receipts_and_signed_lauf_in_kind() {
        let mechanism = Mechanism::FixedRetention {
            fraction: Q::new(1, 11).unwrap(),
        };
        for loss in [-7, 0, 9] {
            let flow = |fuel| Flow {
                receipts: q(1000 + fuel + loss),
                fuel: q(fuel),
                signed_lauf: q(loss),
            };
            let change = Change {
                baseline: flow(100),
                action: flow(90),
                cost_cents: q(1500),
                uncertainty_cents: Q::ZERO,
            };
            let (surplus, lower_bill) = change
                .benefit(mechanism, change.saved().unwrap(), q(4000))
                .unwrap();
            assert_eq!(surplus.unit, Unit::Dth);
            assert_eq!(surplus.amount, Q::new(100, 11).unwrap());
            assert_eq!(lower_bill, Q::new(10, 11).unwrap());
            assert_eq!(Rule::CosEmbedded.split(surplus), Err(Error::Incompatible));
            assert_eq!(
                Rule::FixedRetention.split(Benefit {
                    unit: Unit::UsdMinor,
                    amount: q(4000)
                }),
                Err(Error::Incompatible)
            );
        }
    }

    #[test]
    fn financing_and_uncertainty_must_exclude_break_even() {
        let carry = Carry {
            cash_cents: q(2),
            value_cents: q(3),
            sensitivity_cents: [q(4), q(3), q(2)],
        };
        assert_eq!(
            choice(q(-3), carry, Q::ZERO).unwrap().preference,
            Preference::Unresolved
        );
        assert_eq!(
            choice(q(-1), carry, Q::ONE).unwrap().preference,
            Preference::Unresolved
        );
        assert_eq!(
            choice(q(1), carry, Q::ONE).unwrap().preference,
            Preference::Intervention
        );
        assert_eq!(
            choice(q(-6), carry, Q::ONE).unwrap().preference,
            Preference::Baseline
        );
        assert_eq!(choice(Q::ZERO, carry, q(-1)), Err(Error::Incompatible));
        assert_eq!(choice(q(i128::MAX), carry, Q::ONE), Err(Error::Arithmetic));
    }
}
