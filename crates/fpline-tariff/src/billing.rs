//! BD-126. Exact synthetic agreement economics. Calculations cannot confer
//! issuance authority. A charge uses the operative selector for every service
//! day. Money lines round at the invoice, never at a day or partition.
use crate::{
    ChargeabilityChronology, ChargeabilityQuery, SelectionOutcome, capture::TrackerPeriod,
    select_chargeability,
};
use fpline_claim::LegalStatus;
use fpline_core::Digest;
use fpline_formats::allocation::{
    Allocation, AllocationParty, AllocationState, CurtailmentCitation, CurtailmentEvent,
    ServiceCreditCitation, decode_scheduled_quantity,
};
use fpline_money::{Ccy, Money, Rational as Q, RoundingMode, UnitError};
use fpline_time::{CivilDate, Month};
use std::collections::{BTreeMap, BTreeSet};

pub mod refund;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Refusal(pub u16);
pub type Result<T> = std::result::Result<T, Refusal>;
impl From<UnitError> for Refusal {
    fn from(_: UnitError) -> Self {
        Self(Refusal::ARITHMETIC)
    }
}
impl Refusal {
    const ARITHMETIC: u16 = 103;
}
fn nonnegative(q: Q) -> Result<Q> {
    if q.numerator() < 0 {
        Err(Refusal(103))
    } else {
        Ok(q)
    }
}
fn fraction(q: Q) -> Result<Q> {
    if q.checked_sub(Q::ONE)?.is_positive() {
        return Err(Refusal(709));
    }
    nonnegative(q)
}
fn cents(q: Q) -> Result<Money> {
    Ok(Money::new(Ccy::Usd, q.round(RoundingMode::HalfEven)?.value))
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Reservation {
    /// Cents per Dth of MDQ per active service day.
    Daily(Q),
    /// Cents per Dth of MDQ per month, prorated by active calendar days.
    Monthly(Q),
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Fuel {
    InKind(Q),
    CashCentsPerDth(Q),
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BillingScope {
    pub system: String,
    pub shipper: String,
    pub agreement: String,
    pub point: String,
    pub month: Month,
}
#[derive(Clone, Debug)]
pub struct Terms {
    pub scope: BillingScope,
    pub first: CivilDate,
    pub last: CivilDate,
    pub mdq: Q,
    pub reservation: Reservation,
    pub fuel: Fuel,
    pub lauf: Q,
    pub surcharge_cents_per_dth: Q,
    pub overrun_cents_per_dth: Q,
    pub release_credit: Money,
    pub service_credit: Money,
}
#[derive(Clone, Debug)]
pub struct Determinant {
    pub scope: BillingScope,
    pub vintage: Option<u32>,
    pub readings: Vec<(CivilDate, Q)>,
    pub overrun_dth: Q,
    pub evidence: Digest,
}

/// Quantities are title Dth. All monetary components retain the USD unit.
/// Credits carry their accounting sign so the total is the sum of all lines.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Lines {
    pub reservation: Money,
    pub usage: Money,
    pub overrun: Money,
    pub surcharge: Money,
    pub fuel_cash: Money,
    pub release: Money,
    pub service: Money,
    pub measured: Q,
    pub fuel_dth: i128,
    pub lauf_dth: i128,
}
impl Lines {
    pub fn revenue(self) -> Result<Money> {
        [
            self.reservation,
            self.usage,
            self.overrun,
            self.surcharge,
            self.fuel_cash,
            self.release,
            self.service,
        ]
        .into_iter()
        .try_fold(Money::new(Ccy::Usd, 0), |a, v| {
            a.checked_add(v).map_err(|_| Refusal(103))
        })
    }
    /// Subtract rounded cumulative amounts. Rounding individual corrections
    /// would let the number of corrections change the final bill.
    pub fn difference(self, old: Self) -> Result<Self> {
        let sub = |a: Money, b: Money| a.checked_sub(b).map_err(|_| Refusal(103));
        Ok(Self {
            reservation: sub(self.reservation, old.reservation)?,
            usage: sub(self.usage, old.usage)?,
            overrun: sub(self.overrun, old.overrun)?,
            surcharge: sub(self.surcharge, old.surcharge)?,
            fuel_cash: sub(self.fuel_cash, old.fuel_cash)?,
            release: sub(self.release, old.release)?,
            service: sub(self.service, old.service)?,
            measured: self.measured.checked_sub(old.measured)?,
            fuel_dth: self
                .fuel_dth
                .checked_sub(old.fuel_dth)
                .ok_or(Refusal(103))?,
            lauf_dth: self
                .lauf_dth
                .checked_sub(old.lauf_dth)
                .ok_or(Refusal(103))?,
        })
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Bill {
    pub scope: BillingScope,
    pub vintage: u32,
    pub determinant: Digest,
    pub lines: Lines,
    pub rates: BTreeMap<CivilDate, Digest>,
    pub refund_exposures: BTreeSet<String>,
}

pub fn compile(
    terms: &Terms,
    requested: &BillingScope,
    input: Option<&Determinant>,
    chronology: &ChargeabilityChronology,
    anchor: &str,
    seq: u64,
) -> Result<Bill> {
    let scope = &terms.scope;
    if requested != scope {
        return Err(Refusal(103));
    }
    let input = input.ok_or(Refusal(201))?;
    if &input.scope != scope
        || terms.first > terms.last
        || terms.first < scope.month.start()
        || terms.last > scope.month.end_inclusive()
        || input.evidence.as_bytes() == &[0; 32]
        || !scope.agreement.starts_with("sa_")
        || scope.agreement.len() <= 3
    {
        return Err(Refusal(103));
    }
    let vintage = input.vintage.ok_or(Refusal(221))?;
    let mut days = BTreeMap::new();
    for &(day, value) in &input.readings {
        if day < terms.first || day > terms.last {
            return Err(Refusal(103));
        }
        let amount = days.entry(day).or_insert(Q::ZERO);
        *amount = amount.checked_add(nonnegative(value)?)?;
    }
    let count = terms.last.unix_days() - terms.first.unix_days() + 1;
    if days.len() as i64 != count {
        return Err(Refusal(201));
    }
    let mut rates = BTreeMap::new();
    let mut refund_exposures = BTreeSet::new();
    let mut measured = Q::ZERO;
    let mut usage = Q::ZERO;
    for (day, dth) in days {
        let selection = select_chargeability(
            chronology,
            &ChargeabilityQuery {
                system_id: scope.system.clone(),
                agreement_id: scope.agreement.clone(),
                charge_code: "USAGE".into(),
                service_day: day,
                as_known_at_anchor: anchor.into(),
                anchor_seq: seq,
                required_vintage: None,
                billing_mode: true,
            },
        )
        .map_err(|e| Refusal(e.refusal_code().unwrap_or(222)))?;
        let SelectionOutcome::Operative(rate) = &selection.outcome else {
            return Err(Refusal(222));
        };
        if rate.rate_unit != "Dth" || rate.currency != "USD" {
            return Err(Refusal(103));
        }
        if rate.refund_scope.has_nl18_exposure() {
            refund_exposures.insert(rate.filing_ref.clone());
        } else if matches!(
            rate.status,
            LegalStatus::EffectiveSubjectToRefund
                | LegalStatus::VacatedOrRemanded { vacatur: false }
        ) {
            return Err(Refusal(222));
        }
        rates.insert(day, selection.canonical_digest().map_err(|_| Refusal(222))?);
        measured = measured.checked_add(dth)?;
        let usd = nonnegative(Q::from_decimal(rate.rate_minor_units, rate.rate_scale)?)?;
        usage = usage.checked_add(dth.checked_mul(usd)?)?;
    }
    let active = Q::from_integer(count.into());
    let res = match terms.reservation {
        Reservation::Daily(r) => nonnegative(r)?.checked_mul(active)?,
        Reservation::Monthly(r) => nonnegative(r)?
            .checked_mul(active)?
            .checked_div(Q::from_integer(scope.month.end_inclusive().day().into()))?,
    };
    let (fuel, cash) = match terms.fuel {
        Fuel::InKind(f) => (fraction(f)?, Q::ZERO),
        Fuel::CashCentsPerDth(r) => (Q::ZERO, nonnegative(r)?),
    };
    fraction(fuel.checked_add(fraction(terms.lauf)?)?)?;
    let title = |f| -> Result<i128> {
        Ok(measured
            .checked_mul(f)?
            .round(RoundingMode::HalfEven)?
            .value)
    };
    let credit = |m: Money| {
        if m.ccy() != Ccy::Usd || m.minor() < 0 {
            return Err(Refusal(103));
        }
        m.checked_neg().map_err(|_| Refusal(103))
    };
    let lines = Lines {
        measured,
        usage: cents(usage.checked_mul(Q::from_integer(100))?)?,
        reservation: cents(res.checked_mul(nonnegative(terms.mdq)?)?)?,
        overrun: cents(
            nonnegative(input.overrun_dth)?
                .checked_mul(nonnegative(terms.overrun_cents_per_dth)?)?,
        )?,
        surcharge: cents(measured.checked_mul(nonnegative(terms.surcharge_cents_per_dth)?)?)?,
        fuel_cash: cents(measured.checked_mul(cash)?)?,
        fuel_dth: title(fuel)?,
        lauf_dth: title(terms.lauf)?,
        release: credit(terms.release_credit)?,
        service: credit(terms.service_credit)?,
    };
    lines.revenue()?;
    Ok(Bill {
        scope: scope.clone(),
        vintage,
        determinant: input.evidence,
        lines,
        rates,
        refund_exposures,
    })
}

#[derive(Clone, Copy, Debug)]
pub struct Tracker {
    pub opening: Q,
    pub forecast_cost: Q,
    pub forecast_basis: Q,
    pub actual_cost: Q,
    pub actual_basis: Q,
    pub separately_settled: Q,
    pub floor: Q,
    pub cap: Q,
    pub filed: Q,
    pub period: Month,
    pub due: CivilDate,
    pub evaluated: CivilDate,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TrueUp {
    pub uncapped: Q,
    pub fraction: Q,
    pub recovery: Q,
    pub balance: Q,
}
impl Tracker {
    pub fn reconcile(self) -> Result<TrueUp> {
        if self.evaluated > self.due
            || self.due < self.period.end_inclusive()
            || self.evaluated < self.period.end_inclusive()
        {
            return Err(Refusal(710));
        }
        if !self.forecast_basis.is_positive()
            || fraction(self.floor)?
                .checked_sub(fraction(self.cap)?)?
                .is_positive()
        {
            return Err(Refusal(709));
        }
        let uncapped = nonnegative(self.forecast_cost)?
            .checked_sub(self.opening)?
            .checked_div(self.forecast_basis)?;
        let fraction = if self.floor.checked_sub(uncapped)?.is_positive() {
            self.floor
        } else if uncapped.checked_sub(self.cap)?.is_positive() {
            self.cap
        } else {
            uncapped
        };
        if self.filed != fraction {
            return Err(Refusal(709));
        }
        let recovery = fraction.checked_mul(nonnegative(self.actual_basis)?)?;
        let balance = TrackerPeriod {
            opening_credit: self.opening,
            recovery,
            eligible_cost: nonnegative(self.actual_cost)?,
            separately_settled: self.separately_settled,
        }
        .closing_credit()
        .map_err(|_| Refusal(103))?;
        Ok(TrueUp {
            uncapped,
            fraction,
            recovery,
            balance,
        })
    }
}

/// A single outage can be cited by several schedules. Issue the credit once
/// per affected right, from its named quantity, never once per schedule.
pub fn outage_credit(
    event: &CurtailmentEvent,
    schedules: &[&[u8]],
    contract: &str,
    scope: &BillingScope,
    custody: &BTreeSet<String>,
    rate_cents: Q,
) -> Result<(Money, CurtailmentCitation)> {
    let citation = verified_outage(event, schedules, contract, scope, custody)?;
    let amount = event.credit_inputs.get(contract).ok_or(Refusal(201))?;
    let mut total = Q::ZERO;
    for id in &event.affected_rights {
        let q = event.credit_inputs.get(id.as_str()).ok_or(Refusal(201))?;
        total = total.checked_add(credit_dth(event, q)?)?;
    }
    if total.checked_sub(daily_limit(event)?)?.is_positive() {
        return Err(Refusal(103));
    }
    Ok((
        cents(credit_dth(event, amount)?.checked_mul(nonnegative(rate_cents)?)?)?,
        citation,
    ))
}

fn verified_outage(
    event: &CurtailmentEvent,
    schedules: &[&[u8]],
    contract: &str,
    scope: &BillingScope,
    custody: &BTreeSet<String>,
) -> Result<CurtailmentCitation> {
    if !custody.contains(&event.source_access_scope) {
        return Err(Refusal(380));
    }
    let citation = event.citation().map_err(|_| Refusal(103))?;
    if schedules.is_empty()
        || event.system_id != scope.system
        || !event.affected_scope.contains(&scope.point)
        || !event
            .affected_rights
            .iter()
            .any(|id| id.as_str() == contract)
        || i32::from(event.gas_day.year) != scope.month.year()
        || event.gas_day.month != scope.month.month()
    {
        return Err(Refusal(103));
    }
    for raw in schedules {
        let s = decode_scheduled_quantity(raw)
            .map_err(|_| Refusal(103))?
            .record;
        if !custody.contains(&s.receipt_scope) {
            return Err(Refusal(380));
        }
        if s.posted_receipt.is_none()
            || s.qty.basis != event.shortfall.basis
            || s.qty.kind != "Dth_per_d"
            || s.qty.currency.is_some()
            || s.point.as_str() != scope.point
            || s.gas_day != event.gas_day
            || s.cycle != event.cycle
            || s.curtailment_ref.as_ref() != Some(&citation)
        {
            return Err(Refusal(103));
        }
    }
    Ok(citation)
}

fn credit_dth(event: &CurtailmentEvent, q: &fpline_formats::QtyParts) -> Result<Q> {
    if q.kind != "Dth" || q.currency.is_some() || q.basis != event.shortfall.basis {
        return Err(Refusal(103));
    }
    nonnegative(Q::from_decimal(q.mantissa, q.scale)?)
}

fn daily_limit(event: &CurtailmentEvent) -> Result<Q> {
    // One event is scoped to one gas day. A daily shortfall is an upper
    // bound on the Dth eligible in that day, even across multiple schedules.
    let q = &event.shortfall;
    if q.kind != "Dth_per_d" || q.currency.is_some() {
        return Err(Refusal(103));
    }
    nonnegative(Q::from_decimal(q.mantissa, q.scale)?)
}

/// BD-816 carries a shared firm shortfall. The binding allocation and
/// credit identify the right's portion of that pool. A plan must also
/// reconcile the sum across all participating agreements.
pub struct Outage<'a> {
    pub event: &'a CurtailmentEvent,
    pub schedules: &'a [&'a [u8]],
    pub allocation: &'a Allocation,
    pub credit: &'a ServiceCreditCitation,
}
#[derive(Debug, Eq, PartialEq)]
pub struct ServiceCredit {
    pub amount: Money,
    pub dth: Q,
    pub pool: Q,
}
impl Outage<'_> {
    pub fn for_agreement(
        &self,
        scope: &BillingScope,
        contract: &str,
        custody: &BTreeSet<String>,
        rate_cents: Q,
    ) -> Result<ServiceCredit> {
        let citation = verified_outage(self.event, self.schedules, contract, scope, custody)?;
        let a = self.allocation;
        let c = self.credit;
        a.validate().map_err(|_| Refusal(103))?;
        c.validate().map_err(|_| Refusal(103))?;
        if a.curtailment_ref.as_ref() != Some(&citation)
            || c.curtailment_ref != citation
            || a.gas_day != self.event.gas_day
            || c.gas_day != a.gas_day
            || a.point.as_str() != scope.point
            || a.id != c.allocation_id
            || a.state != AllocationState::Binding
            || a.supersedes.is_some()
            || c.contract_id.as_str() != contract
            || !matches!(&a.party, AllocationParty::ShipperContract { shipper_id, contract_id }
                if shipper_id == &scope.shipper && contract_id == &c.contract_id)
        {
            return Err(Refusal(103));
        }
        credit_dth(self.event, &a.qty)?;
        let dth = credit_dth(self.event, &c.credited_qty)?;
        let pool = credit_dth(
            self.event,
            self.event
                .credit_inputs
                .get("firm_reservation_shortfall")
                .ok_or(Refusal(201))?,
        )?;
        if dth.checked_sub(pool)?.is_positive()
            || pool.checked_sub(daily_limit(self.event)?)?.is_positive()
        {
            return Err(Refusal(103));
        }
        Ok(ServiceCredit {
            amount: cents(dth.checked_mul(nonnegative(rate_cents)?)?)?,
            dth,
            pool,
        })
    }
}
