//! Exact charge calculations and synthetic refund exposure (BD-033, §8).
//!
//! Inputs are immutable handoffs from the owners of source admission, legal
//! status, acts and authority cuts. This module neither runs a status automaton
//! nor mints a LegalFact. A calculated charge remains a Claim calculation. The
//! synthetic actual/365 refund convention cannot issue a payment instruction.
use crate::{PropositionBasis, QueryCut, ScopeId};
use fpline_money::{Ccy, Money, MoneyError, Price};
use fpline_time::{AccountingPeriod, AvailabilityTime, CivilDate, Instant, LegalTime, TimeError, TimeInterval};
use fpline_units::{
    ClaimId, ClassifiedOutput, Digest, EnergyKind, ExactQty, KindAndBasis, OutputClass,
    Rational, RoundedInteger, RoundingRule, RuntimeId, Source, UnitError, WorldId,
};
use std::{collections::{BTreeMap, BTreeSet}, fmt, sync::Arc};

mod usage_schedule;
pub use usage_schedule::*;

/// Bounds work and receipts before walking a user-supplied refund timeline.
pub const MAX_REFUND_DAYS: usize = 36_600;

/// Bounds the admitted legal partition before sorting or materializing a receipt.
pub const MAX_RESERVATION_SEGMENTS: usize = 4_096;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ChargeError {
    Invalid(&'static str),
    InputMismatch(&'static str),
    LegalStatusInsufficient(&'static str),
    InvalidatedWitness,
    CurrencyOrBasisMismatch,
    Arithmetic(UnitError),
    Money(MoneyError),
    Time(TimeError),
}
impl ChargeError {
    pub const fn code(&self) -> Option<&'static str> {
        match self {
            Self::LegalStatusInsufficient(_) => Some("FPLINE-REF-222"),
            Self::InvalidatedWitness => Some("FPLINE-REF-561"),
            Self::CurrencyOrBasisMismatch => Some("FPLINE-REF-182"),
            Self::Money(error) => error.code(),
            _ => None,
        }
    }
    pub const fn exit_code(&self) -> u8 {
        if matches!(self, Self::InvalidatedWitness) { 6 } else { 3 }
    }
}
impl fmt::Display for ChargeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(reason) => write!(f, "invalid charge input: {reason}"),
            Self::InputMismatch(reason) => write!(f, "charge input mismatch: {reason}"),
            Self::LegalStatusInsufficient(reason) => write!(f, "FPLINE-REF-222: {reason}"),
            Self::InvalidatedWitness => f.write_str("FPLINE-REF-561: legal-status witness invalidated"),
            Self::CurrencyOrBasisMismatch => f.write_str("FPLINE-REF-182: currencies or quantity bases differ"),
            Self::Arithmetic(error) => fmt::Display::fmt(error, f),
            Self::Money(error) => fmt::Display::fmt(error, f),
            Self::Time(error) => fmt::Display::fmt(error, f),
        }
    }
}
impl std::error::Error for ChargeError {}
impl From<UnitError> for ChargeError { fn from(e: UnitError) -> Self { Self::Arithmetic(e) } }
impl From<MoneyError> for ChargeError { fn from(e: MoneyError) -> Self { Self::Money(e) } }
impl From<TimeError> for ChargeError { fn from(e: TimeError) -> Self { Self::Time(e) } }

/// Reference to an existing record; syntax checking does not admit its body.
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct LegalFactRef(RuntimeId);
impl LegalFactRef {
    pub fn new(id: RuntimeId) -> Result<Self, ChargeError> {
        if !id.as_str().starts_with("lf_") { return Err(ChargeError::Invalid("expected lf_ reference")); }
        Ok(Self(id))
    }
    pub fn id(&self) -> &RuntimeId { &self.0 }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ChargeContext {
    world: WorldId,
    effective: TimeInterval,
    known: QueryCut,
    basis: PropositionBasis,
}
impl ChargeContext {
    pub fn new(world: WorldId, effective: TimeInterval, known: QueryCut, basis: PropositionBasis) -> Result<Self, ChargeError> {
        if !matches!(&basis, PropositionBasis::Regulatory { .. }) {
            return Err(ChargeError::Invalid("charge requires its governing rule and edition"));
        }
        Ok(Self { world, effective, known, basis })
    }
    pub fn world(&self) -> &WorldId { &self.world }
    pub const fn effective(&self) -> TimeInterval { self.effective }
    pub fn known(&self) -> &QueryCut { &self.known }
    pub fn basis(&self) -> &PropositionBasis { &self.basis }
}

/// Status facets supplied by the registered automaton owner, never advanced here.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ChargeLegalStatus {
    Filed,
    Suspended,
    EffectiveSubjectToRefund,
    Final { judicial_review_pending: bool },
    VacatedOrRemanded { vacatur: bool },
    Rejected,
    Withdrawn,
    Superseded,
    Expired,
}
impl ChargeLegalStatus {
    pub const fn operative(self) -> bool {
        matches!(self, Self::EffectiveSubjectToRefund | Self::Final { .. } | Self::VacatedOrRemanded { vacatur: false })
    }
    pub const fn finally_earned(self) -> bool { matches!(self, Self::Final { judicial_review_pending: false }) }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum IssuerActOrigin { Ingested, Simulated }

/// Source-owner admitted act, not a request for this library to perform an act.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct IssuerAct {
    pub actor: ScopeId,
    pub role: ScopeId,
    pub world: WorldId,
    pub at: Instant,
    pub receipt: Digest,
    pub origin: IssuerActOrigin,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LegalWitnessState { Admitted, Invalidated, Conflicted }

/// Binding from an already performed automaton/status lookup at one exact cut.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LegalStatusWitness {
    pub fact: LegalFactRef,
    pub source: Digest,
    pub status: ChargeLegalStatus,
    pub cut: QueryCut,
    pub receipt: Digest,
    pub state: LegalWitnessState,
}

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct RefundCondition {
    pub condition: ScopeId,
    pub exposure: ClaimId,
}

/// An exposure reference retains the admission that makes it usable at this
/// world, support and knowledge cut; a bare ClaimId cannot discharge NL-18.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AdmittedExposureRef {
    pub claim: ClaimId,
    pub source: Digest,
    pub world: WorldId,
    pub cut: QueryCut,
    pub support: TimeInterval,
    pub available: AvailabilityTime,
    pub admitted_sequence: u64,
}
impl AdmittedExposureRef {
    fn covers(&self, context: &ChargeContext) -> bool {
        !zero(self.source) && &self.world == context.world() && &self.cut == context.known()
            && self.support.contains_interval(context.effective())
            && self.available.available_by(context.known().at())
            && self.admitted_sequence <= context.known().sequence()
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ChargeRateKind { ReservationPerCivilDay, Usage }

/// Roles are part of the payload; a usage rate cannot stand in for MDQ or fuel.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum LegalChargeOperand {
    Rate { kind: ChargeRateKind, price: Price },
    Mdq { quantity_per_civil_day: ExactQty<EnergyKind> },
    Fuel { fraction: Rational, per: KindAndBasis },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LegalChargeInputSpec {
    pub fact: LegalFactRef,
    pub source: Digest,
    pub instrument: ScopeId,
    pub act: IssuerAct,
    pub time: LegalTime,
    pub admitted_sequence: u64,
    pub basis: PropositionBasis,
    pub witness: LegalStatusWitness,
    pub restrictions: BTreeSet<ScopeId>,
    pub refund_conditions: BTreeSet<RefundCondition>,
    /// Covers unresolved review/remand risk even if there is no refund condition.
    pub review_exposure: Option<ClaimId>,
    pub exposure_witnesses: BTreeMap<ClaimId, AdmittedExposureRef>,
    pub operand: LegalChargeOperand,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AdmittedLegalChargeInput {
    spec: LegalChargeInputSpec,
    // A bridge-derived status is qualified only on the actual selected support,
    // which can be narrower than the immutable source's effective interval.
    // None preserves the explicit legacy source-owner admission boundary.
    selected_support: Option<Arc<[TimeInterval]>>,
}
impl AdmittedLegalChargeInput {
    /// Validates handoff consistency; source, act and witness qualification stay
    /// with their owners. Private storage prevents later payload/status edits.
    pub fn from_admitted(spec: LegalChargeInputSpec) -> Result<Self, ChargeError> {
        if spec.fact != spec.witness.fact || spec.source != spec.witness.source {
            return Err(ChargeError::InputMismatch("status witness names different source bytes"));
        }
        if [spec.source, spec.act.receipt, spec.witness.receipt].iter().any(|d| zero(*d)) {
            return Err(ChargeError::Invalid("missing source, act or status receipt"));
        }
        if spec.act.at < spec.time.act_time().earliest() || spec.act.at > spec.time.act_time().latest() {
            return Err(ChargeError::InputMismatch("act time disagrees with LegalTime"));
        }
        if matches!(&spec.act.world, WorldId::Sim { .. }) != (spec.act.origin == IssuerActOrigin::Simulated) {
            return Err(ChargeError::InputMismatch("simulated act and world disagree"));
        }
        if spec.exposure_witnesses.iter().any(|(id, witness)| id != &witness.claim) {
            return Err(ChargeError::InputMismatch("exposure witness names another Claim"));
        }
        match &spec.operand {
            LegalChargeOperand::Rate { price, .. } if price.mantissa() < 0 => return Err(ChargeError::Invalid("negative filed rate")),
            LegalChargeOperand::Mdq { quantity_per_civil_day } if quantity_per_civil_day.mantissa() < 0 => return Err(ChargeError::Invalid("negative MDQ")),
            LegalChargeOperand::Fuel { fraction, per }
                if fraction.numerator() < 0
                    || fraction.numerator().unsigned_abs() > fraction.denominator()
                    || per.kind != "energy" =>
            {
                return Err(ChargeError::Invalid("fuel requires energy basis and fraction in [0,1]"));
            }
            _ => {}
        }
        Ok(Self { spec, selected_support: None })
    }
    pub fn spec(&self) -> &LegalChargeInputSpec { &self.spec }
    /// Actual selection-qualified support when this input came from a legal
    /// history bridge. The original source's LegalTime is retained in `spec()`.
    pub fn selected_support(&self) -> Option<&[TimeInterval]> { self.selected_support.as_deref() }

    pub(crate) fn bind_selected_support(mut self, mut spans: Vec<TimeInterval>) -> Result<Self, ChargeError> {
        if spans.is_empty() || spans.len() > MAX_RESERVATION_SEGMENTS {
            return Err(ChargeError::Invalid("selected legal support count"));
        }
        spans.sort_by_key(|span| (span.start(), span.end()));
        let mut normalized: Vec<TimeInterval> = Vec::with_capacity(spans.len());
        for span in spans {
            if !self.spec.time.effective().contains_interval(span)
                || self.selected_support.as_ref().is_some_and(|existing|
                    !existing.iter().any(|qualified| qualified.contains_interval(span))) {
                return Err(ChargeError::LegalStatusInsufficient("selected legal support exceeds its admitted source"));
            }
            if let Some(previous) = normalized.last_mut()
                && span.start() <= previous.end() {
                *previous = TimeInterval::new(previous.start(), previous.end().max(span.end()))?;
            } else {
                normalized.push(span);
            }
        }
        self.selected_support = Some(normalized.into());
        Ok(self)
    }

    pub(crate) fn check(&self, context: &ChargeContext) -> Result<(), ChargeError> {
        let s = &self.spec;
        if s.witness.state == LegalWitnessState::Invalidated { return Err(ChargeError::InvalidatedWitness); }
        if &s.act.world != context.world() || &s.basis != context.basis() {
            return Err(ChargeError::InputMismatch("world or governing rule/edition differs"));
        }
        if &s.witness.cut != context.known() {
            return Err(ChargeError::LegalStatusInsufficient("status lookup is bound to a different knowledge cut"));
        }
        if self.selected_support.as_ref().is_some_and(|spans|
            !spans.iter().any(|span| span.contains_interval(context.effective()))) {
            return Err(ChargeError::LegalStatusInsufficient("charge exceeds its selected legal support"));
        }
        if s.witness.state == LegalWitnessState::Conflicted || !s.witness.status.operative() {
            return Err(ChargeError::LegalStatusInsufficient("operative basis is absent, vacated or conflicted"));
        }
        let known = context.known();
        if s.admitted_sequence > known.sequence()
            || !s.time.publication_time().available_by(known.at())
            || !s.time.act_time().available_by(known.at())
            || !s.time.record_time().supported().available_by(known.at())
            || !s.time.effective().contains_interval(context.effective()) {
            return Err(ChargeError::LegalStatusInsufficient("source is unavailable at the cut or does not cover the effective interval"));
        }
        if s.witness.status == ChargeLegalStatus::EffectiveSubjectToRefund && s.refund_conditions.is_empty() {
            return Err(ChargeError::LegalStatusInsufficient("subject-to-refund rate has no condition and exposure Claim"));
        }
        if s.witness.status == (ChargeLegalStatus::VacatedOrRemanded { vacatur: false })
            && s.review_exposure.is_none() && s.refund_conditions.is_empty() {
            return Err(ChargeError::LegalStatusInsufficient("operative remand requires retained exposure"));
        }
        for exposure in s.refund_conditions.iter().map(|c| &c.exposure).chain(s.review_exposure.iter()) {
            if !s.exposure_witnesses.get(exposure).is_some_and(|w| w.covers(context)) {
                return Err(ChargeError::LegalStatusInsufficient("exposure Claim is not admitted for this world, support and cut"));
            }
        }
        Ok(())
    }
}

/// Measurement/vintage admission, distinct from a binding allocation or MDQ.
/// Receipt values have already passed the measurement owner's evidence checks.
/// The caller must also perform G-EXEC, source visibility, validity and state
/// admission before this handoff. This type is not a guarded NumericClaim and
/// its construction cannot authorize a disclosure or downstream action.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AdmittedReceipt {
    claim: ClaimId,
    source: Digest,
    world: WorldId,
    cut: QueryCut,
    support: TimeInterval,
    quantity: ExactQty<EnergyKind>,
}
impl AdmittedReceipt {
    pub fn from_admitted(claim: ClaimId, source: Digest, world: WorldId, cut: QueryCut,
        support: TimeInterval, quantity: ExactQty<EnergyKind>) -> Result<Self, ChargeError> {
        if zero(source) || quantity.mantissa() < 0 { return Err(ChargeError::Invalid("measurement receipt source or quantity")); }
        Ok(Self { claim, source, world, cut, support, quantity })
    }
    pub fn claim(&self) -> &ClaimId { &self.claim }
    pub const fn source(&self) -> Digest { self.source }
    pub fn world(&self) -> &WorldId { &self.world }
    pub fn cut(&self) -> &QueryCut { &self.cut }
    pub const fn support(&self) -> TimeInterval { self.support }
    pub fn quantity(&self) -> &ExactQty<EnergyKind> { &self.quantity }
    fn check(&self, context: &ChargeContext) -> Result<(), ChargeError> {
        if &self.world != context.world() || &self.cut != context.known() || self.support != context.effective() {
            return Err(ChargeError::InputMismatch("measurement world, cut or exact total support differs"));
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ComputedChargeKind { Reservation, Usage, FuelInKind }

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ChargeAmount {
    Money(Money),
    Energy { mantissa: i128, scale: u8, per: KindAndBasis },
}

/// An exact reservation determinant on one half-open civil interval. Construction
/// retains the admitted inputs; execution checks complete coverage, legal use and
/// the original knowledge cut before any arithmetic. This is not source admission.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReservationChargeSegment {
    interval: TimeInterval,
    rate: AdmittedLegalChargeInput,
    mdq: AdmittedLegalChargeInput,
}
impl ReservationChargeSegment {
    pub fn from_admitted(interval: TimeInterval, rate: AdmittedLegalChargeInput,
        mdq: AdmittedLegalChargeInput) -> Self {
        Self { interval, rate, mdq }
    }
    pub const fn interval(&self) -> TimeInterval { self.interval }
    pub fn rate(&self) -> &AdmittedLegalChargeInput { &self.rate }
    pub fn mdq(&self) -> &AdmittedLegalChargeInput { &self.mdq }
}

/// Operands, restrictions, status facets and rounding travel with the result.
/// There is no issuer act or conversion into a LegalFact on this type.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ComputedCharge {
    kind: ComputedChargeKind,
    context: ChargeContext,
    exact: Rational,
    amount: ChargeAmount,
    rounding: RoundingRule,
    rounding_witness: RoundedInteger,
    inputs: Vec<AdmittedLegalChargeInput>,
    measurement: Option<AdmittedReceipt>,
    accounting_period: Option<AccountingPeriod>,
    reservation_segments: Vec<ReservationChargeSegment>,
    usage_segments: Vec<UsageChargeSegment>,
    conditions: BTreeSet<RefundCondition>,
    restrictions: BTreeSet<ScopeId>,
    exposures: BTreeSet<ClaimId>,
}
impl ComputedCharge {
    pub const fn kind(&self) -> ComputedChargeKind { self.kind }
    pub fn context(&self) -> &ChargeContext { &self.context }
    pub const fn exact(&self) -> Rational { self.exact }
    pub fn amount(&self) -> &ChargeAmount { &self.amount }
    pub fn rounding(&self) -> &RoundingRule { &self.rounding }
    pub const fn rounding_witness(&self) -> RoundedInteger { self.rounding_witness }
    pub fn inputs(&self) -> &[AdmittedLegalChargeInput] { &self.inputs }
    pub fn measurement(&self) -> Option<&AdmittedReceipt> { self.measurement.as_ref() }
    pub fn accounting_period(&self) -> Option<&AccountingPeriod> { self.accounting_period.as_ref() }
    /// The chronological operands of a partitioned reservation calculation.
    /// Single-span `reservation_charge` retains its operands in `inputs()`.
    pub fn reservation_segments(&self) -> &[ReservationChargeSegment] { &self.reservation_segments }
    /// Whole measurement receipts paired with their actual selected usage rates,
    /// in chronological order. A scheduled charge has no single `measurement()`;
    /// every measurement vintage and interval remains attached here.
    pub fn usage_segments(&self) -> &[UsageChargeSegment] { &self.usage_segments }
    pub fn refund_conditions(&self) -> &BTreeSet<RefundCondition> { &self.conditions }
    pub fn restrictions(&self) -> &BTreeSet<ScopeId> { &self.restrictions }
    pub fn exposures(&self) -> &BTreeSet<ClaimId> { &self.exposures }

    /// Necessary legal-status condition, not a ledger posting or billing act.
    pub fn check_earned_revenue(&self) -> Result<(), ChargeError> {
        if self.inputs.iter().any(|input| !input.spec.witness.status.finally_earned()
            && input.spec.review_exposure.is_none() && input.spec.refund_conditions.is_empty()) {
            return Err(ChargeError::LegalStatusInsufficient("earned revenue needs final status or its attached exposure Claim"));
        }
        Ok(())
    }
}

enum ChargeUnit {
    Money(Ccy),
    Energy { per: KindAndBasis, scale: u8 },
}

enum ChargeEvidence<'a> {
    Measured(&'a AdmittedReceipt),
    Period(&'a AccountingPeriod),
    UsageSchedule,
}

fn finish_charge(kind: ComputedChargeKind, context: &ChargeContext, exact: Rational,
    unit: ChargeUnit, rule: &RoundingRule, inputs: Vec<AdmittedLegalChargeInput>,
    evidence: ChargeEvidence<'_>) -> Result<ComputedCharge, ChargeError> {
    let scale = match &unit {
        ChargeUnit::Money(ccy) => ccy.minor_scale(),
        ChargeUnit::Energy { scale, .. } => *scale,
    };
    let rounding_witness = exact.round_scaled(scale, rule.mode())?;
    let amount = match unit {
        ChargeUnit::Money(ccy) => ChargeAmount::Money(Money::new(ccy, rounding_witness.value)),
        ChargeUnit::Energy { per, scale } => ChargeAmount::Energy { mantissa: rounding_witness.value, scale, per },
    };
    let (measurement, accounting_period) = match evidence {
        ChargeEvidence::Measured(receipt) => (Some(receipt.clone()), None),
        ChargeEvidence::Period(period) => (None, Some(period.clone())),
        ChargeEvidence::UsageSchedule => (None, None),
    };
    let conditions: BTreeSet<_> = inputs.iter().flat_map(|i| i.spec.refund_conditions.iter().cloned()).collect();
    let restrictions = inputs.iter().flat_map(|i| i.spec.restrictions.iter().cloned()).collect();
    let exposures = conditions.iter().map(|c| c.exposure.clone())
        .chain(inputs.iter().filter_map(|i| i.spec.review_exposure.clone())).collect();
    Ok(ComputedCharge { kind, context: context.clone(), exact, amount, rounding: rule.clone(), rounding_witness,
        inputs, measurement, accounting_period, reservation_segments: Vec::new(), usage_segments: Vec::new(),
        conditions, restrictions, exposures })
}

fn price(input: &AdmittedLegalChargeInput, kind: ChargeRateKind) -> Result<&Price, ChargeError> {
    match &input.spec.operand {
        LegalChargeOperand::Rate { kind: actual, price } if *actual == kind => Ok(price),
        _ => Err(ChargeError::InputMismatch("wrong legal operand role for this charge")),
    }
}
fn exact_product(price: &Price, quantity: &ExactQty<EnergyKind>) -> Result<Rational, ChargeError> {
    if price.per() != &quantity.kind_and_basis() { return Err(ChargeError::CurrencyOrBasisMismatch); }
    Ok(Rational::from_decimal(price.mantissa(), price.scale())?.checked_mul(quantity.as_rational()?)?)
}
fn preflight(inputs: &[&AdmittedLegalChargeInput], context: &ChargeContext) -> Result<(), ChargeError> {
    // Witness invalidation has a stable exit-6 result regardless of operand order.
    if inputs.iter().any(|i| i.spec.witness.state == LegalWitnessState::Invalidated) {
        return Err(ChargeError::InvalidatedWitness);
    }
    let mut identities = BTreeMap::new();
    for input in inputs {
        input.check(context)?;
        if let Some(previous) = identities.insert(&input.spec.fact, &input.spec)
            && previous != &input.spec {
            return Err(ChargeError::LegalStatusInsufficient("one LegalFact identity carries conflicting source bodies"));
        }
    }
    Ok(())
}

/// Reservation uses contractual MDQ and an explicit, source-bearing accounting
/// period under the governing rule. This slice supports UTC civil boundaries;
/// it never converts a gas-day duration into a number of billing days. Receipt
/// revisions never enter this function and cannot change its determinants.
pub fn reservation_charge(context: &ChargeContext, rate: &AdmittedLegalChargeInput,
    mdq: &AdmittedLegalChargeInput, period: &AccountingPeriod, rule: &RoundingRule) -> Result<ComputedCharge, ChargeError> {
    preflight(&[rate, mdq], context)?;
    let price = price(rate, ChargeRateKind::ReservationPerCivilDay)?;
    let quantity = match &mdq.spec.operand {
        LegalChargeOperand::Mdq { quantity_per_civil_day } => quantity_per_civil_day,
        _ => return Err(ChargeError::InputMismatch("reservation requires contractual MDQ")),
    };
    let days = reservation_days(context, period)?;
    let exact = exact_product(price, quantity)?.checked_mul(Rational::from_integer(i128::from(days)))?;
    finish_charge(ComputedChargeKind::Reservation, context, exact, ChargeUnit::Money(price.ccy()), rule,
        vec![rate.clone(), mdq.clone()], ChargeEvidence::Period(period))
}

/// Price a complete reservation period whose rate or contractual MDQ changes at
/// UTC civil boundaries. Each segment consumes its own admitted legal inputs;
/// no point witness, gas-day duration or measured receipt supplies billing days.
/// Exact segment products are summed before the one final monetary rounding.
///
/// Arrival order is immaterial. Missing, overlapping, duplicate or outside spans
/// refuse the whole result. A single LegalFact identity cannot carry different
/// admitted bodies across the schedule. All source conditions and exposures, and
/// the chronological interval-to-operand bindings, remain in the result.
pub fn reservation_charge_schedule(context: &ChargeContext, segments: &[ReservationChargeSegment],
    period: &AccountingPeriod, rule: &RoundingRule) -> Result<ComputedCharge, ChargeError> {
    if segments.is_empty() || segments.len() > MAX_RESERVATION_SEGMENTS {
        return Err(ChargeError::Invalid("reservation segment count"));
    }
    if segments.iter().any(|segment| [&segment.rate, &segment.mdq].iter()
        .any(|input| input.spec.witness.state == LegalWitnessState::Invalidated)) {
        return Err(ChargeError::InvalidatedWitness);
    }
    reservation_days(context, period)?;
    let mut ordered: Vec<_> = segments.iter().collect();
    ordered.sort_by_key(|segment| (segment.interval.start(), segment.interval.end()));
    let mut cursor = context.effective().start();
    let mut identities = BTreeMap::new();
    let mut currency = None;
    let mut denominator = None;
    let mut quantity_basis = None;
    // Validate the complete partition and every admitted operand first. A later
    // legal gap or conflict is never hidden by an earlier arithmetic overflow.
    for segment in &ordered {
        if segment.interval.start() != cursor
            || segment.interval.end() > context.effective().end() {
            return Err(ChargeError::LegalStatusInsufficient("reservation schedule has a gap, overlap or outside span"));
        }
        for boundary in [segment.interval.start(), segment.interval.end()] {
            if boundary.unix_seconds().rem_euclid(86_400) != 0 {
                return Err(ChargeError::InputMismatch("reservation changes require UTC civil boundaries"));
            }
        }
        let local = ChargeContext::new(context.world().clone(), segment.interval,
            context.known().clone(), context.basis().clone())?;
        preflight(&[&segment.rate, &segment.mdq], &local)?;
        for input in [&segment.rate, &segment.mdq] {
            if let Some(previous) = identities.insert(&input.spec.fact, &input.spec)
                && previous != &input.spec {
                return Err(ChargeError::LegalStatusInsufficient("one LegalFact identity carries conflicting source bodies"));
            }
        }
        let rate = price(&segment.rate, ChargeRateKind::ReservationPerCivilDay)?;
        let quantity = match &segment.mdq.spec.operand {
            LegalChargeOperand::Mdq { quantity_per_civil_day } => quantity_per_civil_day,
            _ => return Err(ChargeError::InputMismatch("reservation requires contractual MDQ")),
        };
        if rate.per() != &quantity.kind_and_basis()
            || currency.is_some_and(|ccy| ccy != rate.ccy())
            || denominator.as_ref().is_some_and(|per| per != rate.per())
            || quantity_basis.as_ref().is_some_and(|row| row != quantity.basis_row()) {
            return Err(ChargeError::CurrencyOrBasisMismatch);
        }
        currency = Some(rate.ccy());
        denominator = Some(rate.per().clone());
        quantity_basis = Some(quantity.basis_row().clone());
        cursor = segment.interval.end();
    }
    if cursor != context.effective().end() {
        return Err(ChargeError::LegalStatusInsufficient("reservation schedule does not cover the full period"));
    }
    let mut exact = Rational::ZERO;
    let mut inputs = Vec::with_capacity(ordered.len() * 2);
    for segment in &ordered {
        let rate = price(&segment.rate, ChargeRateKind::ReservationPerCivilDay)?;
        let quantity = match &segment.mdq.spec.operand {
            LegalChargeOperand::Mdq { quantity_per_civil_day } => quantity_per_civil_day,
            _ => return Err(ChargeError::InputMismatch("reservation requires contractual MDQ")),
        };
        // The accounting period already bounds the civil dates to 0001..9999;
        // using whole UTC days here does not reinterpret a local gas day.
        let days = segment.interval.end().unix_seconds().div_euclid(86_400)
            - segment.interval.start().unix_seconds().div_euclid(86_400);
        exact = exact.checked_add(exact_product(rate, quantity)?
            .checked_mul(Rational::from_integer(i128::from(days)))?)?;
        inputs.extend([segment.rate.clone(), segment.mdq.clone()]);
    }
    let currency = currency.ok_or(ChargeError::Invalid("missing charge unit"))?;
    let mut result = finish_charge(ComputedChargeKind::Reservation, context, exact,
        ChargeUnit::Money(currency), rule, inputs, ChargeEvidence::Period(period))?;
    result.reservation_segments = ordered.into_iter().cloned().collect();
    Ok(result)
}

pub fn usage_charge(context: &ChargeContext, rate: &AdmittedLegalChargeInput,
    receipts: &AdmittedReceipt, rule: &RoundingRule) -> Result<ComputedCharge, ChargeError> {
    preflight(&[rate], context)?;
    receipts.check(context)?;
    let price = price(rate, ChargeRateKind::Usage)?;
    finish_charge(ComputedChargeKind::Usage, context, exact_product(price, &receipts.quantity)?,
        ChargeUnit::Money(price.ccy()), rule, vec![rate.clone()], ChargeEvidence::Measured(receipts))
}

pub fn fuel_charge(context: &ChargeContext, fuel: &AdmittedLegalChargeInput,
    receipts: &AdmittedReceipt, posting_scale: u8, rule: &RoundingRule) -> Result<ComputedCharge, ChargeError> {
    preflight(&[fuel], context)?;
    receipts.check(context)?;
    let (fraction, per) = match &fuel.spec.operand {
        LegalChargeOperand::Fuel { fraction, per } => (*fraction, per),
        _ => return Err(ChargeError::InputMismatch("fuel requires a retention fraction")),
    };
    if per != &receipts.quantity.kind_and_basis() { return Err(ChargeError::CurrencyOrBasisMismatch); }
    finish_charge(ComputedChargeKind::FuelInKind, context, receipts.quantity.as_rational()?.checked_mul(fraction)?,
        ChargeUnit::Energy { per: per.clone(), scale: posting_scale }, rule, vec![fuel.clone()],
        ChargeEvidence::Measured(receipts))
}

fn reservation_days(context: &ChargeContext, period: &AccountingPeriod) -> Result<i64, ChargeError> {
    if zero(period.source_digest()) || !matches!(context.basis(),
        PropositionBasis::Regulatory { rule, .. } if rule.as_str() == period.rule().as_str()) {
        return Err(ChargeError::InputMismatch("accounting period lacks its governing rule/source binding"));
    }
    if context.effective().start() != Instant::from_utc(period.from(), 0, 0, 0)?
        || context.effective().end() != Instant::from_utc(period.to_exclusive(), 0, 0, 0)? {
        return Err(ChargeError::InputMismatch("accounting dates must match the declared UTC civil effective interval"));
    }
    Ok(period.civil_days())
}
fn zero(digest: Digest) -> bool { digest.as_bytes().iter().all(|b| *b == 0) }

/// Exact inputs for an exposure scenario, never a declaration that the proposed
/// final rate has legal effect. Source Claim and vintage remain bound to values.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RefundCollection {
    day: CivilDate,
    receipts: AdmittedReceipt,
    collected: Price,
    final_rate: Price,
    basis: RefundRateBasis,
    excess: Rational,
}
impl RefundCollection {
    pub fn new(day: CivilDate, receipts: AdmittedReceipt, collected: Price, final_rate: Price,
        basis: RefundRateBasis) -> Result<Self, ChargeError> {
        if collected.ccy() != final_rate.ccy() || collected.per() != final_rate.per() {
            return Err(ChargeError::CurrencyOrBasisMismatch);
        }
        if collected.mantissa() < 0 || final_rate.mantissa() < 0 {
            return Err(ChargeError::Invalid("negative refund scenario rate"));
        }
        let from = Instant::from_utc(day, 0, 0, 0)?;
        let to = Instant::from_utc(day.checked_add_days(1)?, 0, 0, 0)?;
        if receipts.support != TimeInterval::new(from, to)? {
            return Err(ChargeError::InputMismatch("daily excess determinant must cover exactly its civil day"));
        }
        if zero(basis.collected_source) || zero(basis.scenario_source)
            || basis.world != receipts.world || basis.cut != receipts.cut {
            return Err(ChargeError::InputMismatch("refund rate provenance differs from determinant world/cut"));
        }
        let excess = exact_product(&collected, &receipts.quantity)?.checked_sub(exact_product(&final_rate, &receipts.quantity)?)?;
        Ok(Self { day, receipts, collected, final_rate, basis, excess })
    }
    pub const fn day(&self) -> CivilDate { self.day }
    pub const fn exact_excess(&self) -> Rational { self.excess }
    pub fn receipts(&self) -> &AdmittedReceipt { &self.receipts }
    pub fn collected_rate(&self) -> &Price { &self.collected }
    pub fn scenario_final_rate(&self) -> &Price { &self.final_rate }
    pub fn rate_basis(&self) -> &RefundRateBasis { &self.basis }
}

/// The collected instrument and the Claim supplying a possible final rate are
/// different propositions. Construction does not make the latter a LegalFact.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RefundRateBasis {
    pub collected_fact: LegalFactRef,
    pub collected_source: Digest,
    pub scenario_claim: ClaimId,
    pub scenario_source: Digest,
    pub world: WorldId,
    pub cut: QueryCut,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct QuarterRate {
    year: i32,
    quarter: u8,
    annual_rate: Rational,
    source: Source,
    available: AvailabilityTime,
    admitted_sequence: u64,
}
impl QuarterRate {
    pub fn from_admitted(year: i32, quarter: u8, annual_rate: Rational, source: Source,
        available: AvailabilityTime, admitted_sequence: u64) -> Result<Self, ChargeError> {
        if !(1..=4).contains(&quarter) || annual_rate.numerator() < 0 || zero(source.digest()) {
            return Err(ChargeError::Invalid("quarterly prime rate"));
        }
        CivilDate::new(year, (quarter - 1) * 3 + 1, 1)?;
        Ok(Self { year, quarter, annual_rate, source, available, admitted_sequence })
    }
    pub const fn year(&self) -> i32 { self.year }
    pub const fn quarter(&self) -> u8 { self.quarter }
    pub const fn annual_rate(&self) -> Rational { self.annual_rate }
    pub fn source(&self) -> &Source { &self.source }
}

/// Synthetic §8.4 convention. The inclusive end is a scenario date, never a
/// computed statutory deadline. Missing daily flows are explicitly zero only
/// outside the declared collection interval; inside it every day is required.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SyntheticRefundRequest {
    pub world: WorldId,
    pub cut: QueryCut,
    pub collection_start: CivilDate,
    pub collection_end_inclusive: CivilDate,
    pub scenario_payment_day: CivilDate,
    pub collections: Vec<RefundCollection>,
    pub quarterly_rates: Vec<QuarterRate>,
    pub rounding: RoundingRule,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RefundQuarterClose {
    pub day: CivilDate,
    pub opening_principal_and_compounded_interest: Rational,
    pub accrued_interest: Rational,
    pub closing_balance: Rational,
}

/// Immutable arithmetic receipt. It retains all operands and the single final
/// rounding operation; no daily or quarter-end cent rounding is performed.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SyntheticRefundExposure {
    request: SyntheticRefundRequest,
    principal: Rational,
    compounded_balance: Rational,
    uncapitalized_interest: Rational,
    exact_refund: Rational,
    rounded_refund: Money,
    rounding_witness: RoundedInteger,
    quarter_closes: Vec<RefundQuarterClose>,
}
impl SyntheticRefundExposure {
    pub fn request(&self) -> &SyntheticRefundRequest { &self.request }
    pub const fn principal(&self) -> Rational { self.principal }
    pub const fn compounded_balance(&self) -> Rational { self.compounded_balance }
    pub const fn uncapitalized_interest(&self) -> Rational { self.uncapitalized_interest }
    pub const fn exact_refund(&self) -> Rational { self.exact_refund }
    pub fn exact_interest(&self) -> Result<Rational, ChargeError> { Ok(self.exact_refund.checked_sub(self.principal)?) }
    pub const fn rounded_refund(&self) -> Money { self.rounded_refund }
    pub const fn rounding_witness(&self) -> RoundedInteger { self.rounding_witness }
    pub fn quarter_closes(&self) -> &[RefundQuarterClose] { &self.quarter_closes }
    /// Recompute and compare the bound request, rather than trusting a supplied
    /// total or a proof boolean. The receipt is not a payment authorization.
    pub fn verify(&self, request: &SyntheticRefundRequest) -> Result<(), ChargeError> {
        let expected = synthetic_refund(request)?;
        if self != &expected || self.rounded_refund.to_parts() != expected.rounded_refund.to_parts() {
            return Err(ChargeError::InputMismatch("refund receipt or its source request differs"));
        }
        Ok(())
    }
}

pub fn synthetic_refund(request: &SyntheticRefundRequest) -> Result<SyntheticRefundExposure, ChargeError> {
    let start = request.collection_start;
    let collection_end = request.collection_end_inclusive;
    let payment = request.scenario_payment_day;
    if start > collection_end || collection_end > payment { return Err(ChargeError::Invalid("refund date order")); }
    let days = payment.unix_days() - start.unix_days() + 1;
    if days > MAX_REFUND_DAYS as i64 || request.collections.len() > MAX_REFUND_DAYS || request.quarterly_rates.len() > MAX_REFUND_DAYS {
        return Err(ChargeError::Invalid("refund timeline exceeds bounded exact execution"));
    }
    let mut collections = BTreeMap::new();
    let mut receipt_claims = BTreeSet::new();
    let mut currency = None;
    let mut basis = None;
    for flow in &request.collections {
        // One admitted receipt Claim supports exactly one civil day; reusing it
        // across two days would count the same measurement twice.
        if !receipt_claims.insert(flow.receipts.claim()) {
            return Err(ChargeError::InputMismatch("one receipt Claim cannot supply two daily refund determinants"));
        }
        if flow.day < start || flow.day > collection_end || flow.receipts.world != request.world || flow.receipts.cut != request.cut {
            return Err(ChargeError::InputMismatch("refund collection day, world or knowledge cut differs"));
        }
        if currency.is_some_and(|ccy| ccy != flow.collected.ccy())
            || basis.as_ref().is_some_and(|per| per != flow.collected.per()) {
            return Err(ChargeError::CurrencyOrBasisMismatch);
        }
        currency = Some(flow.collected.ccy());
        basis = Some(flow.collected.per().clone());
        if collections.insert(flow.day, flow).is_some() { return Err(ChargeError::Invalid("duplicate daily refund determinant")); }
    }
    let expected = collection_end.unix_days() - start.unix_days() + 1;
    if collections.len() as i64 != expected { return Err(ChargeError::Invalid("missing daily refund determinant")); }
    let currency = currency.ok_or(ChargeError::Invalid("no refund collection"))?;
    let mut rates = BTreeMap::new();
    for rate in &request.quarterly_rates {
        if !rate.available.available_by(request.cut.at()) || rate.admitted_sequence > request.cut.sequence() {
            return Err(ChargeError::InputMismatch("quarterly prime rate unavailable at knowledge cut"));
        }
        if rates.insert((rate.year, rate.quarter), rate).is_some() { return Err(ChargeError::Invalid("duplicate quarterly rate")); }
    }
    let mut principal = Rational::ZERO;
    let mut balance = Rational::ZERO;
    let mut interest = Rational::ZERO;
    let mut quarter_closes = Vec::new();
    for offset in 0..days {
        let day = start.checked_add_days(offset)?;
        if let Some(flow) = collections.get(&day) {
            principal = principal.checked_add(flow.excess)?;
            balance = balance.checked_add(flow.excess)?;
        }
        let key = (day.year(), (day.month() - 1) / 3 + 1);
        let rate = rates.get(&key).ok_or(ChargeError::Invalid("missing calendar-quarter rate"))?;
        let daily = rate.annual_rate.checked_div(Rational::from_integer(365))?;
        interest = interest.checked_add(balance.checked_mul(daily)?)?;
        let quarter_end = matches!((day.month(), day.day()), (3, 31) | (6, 30) | (9, 30) | (12, 31));
        if quarter_end {
            let closing = balance.checked_add(interest)?;
            quarter_closes.push(RefundQuarterClose { day,
                opening_principal_and_compounded_interest: balance, accrued_interest: interest, closing_balance: closing });
            balance = closing;
            interest = Rational::ZERO;
        }
    }
    let exact_refund = balance.checked_add(interest)?;
    let rounding_witness = exact_refund.round_scaled(currency.minor_scale(), request.rounding.mode())?;
    // Normalize input ordering in the receipt; evaluation and identity do not
    // depend on iteration order supplied by the caller.
    let mut bound = request.clone();
    bound.collections.sort_by_key(|flow| flow.day);
    bound.quarterly_rates.sort_by_key(|rate| (rate.year, rate.quarter));
    Ok(SyntheticRefundExposure { request: bound, principal, compounded_balance: balance,
        uncapitalized_interest: interest, exact_refund, rounded_refund: Money::new(currency, rounding_witness.value),
        rounding_witness, quarter_closes })
}

/// Independently admitted evidence supplied to the future production convention
/// owner. Every item binds the same order, convention, calendar, domain and cut.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RefundQualificationEvidence {
    pub source: Source,
    pub role: RefundQualificationRole,
    pub reviewed_by: ScopeId,
    pub qualification_receipt: Digest,
    pub world: WorldId,
    pub order: LegalFactRef,
    pub convention: ScopeId,
    pub calendar: ScopeId,
    pub domain: TimeInterval,
    pub cut: QueryCut,
    pub available: AvailabilityTime,
    pub admitted_sequence: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RefundQualificationRole { GoverningOrder, Calendar, IndependentOracle }

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RefundProductionPrerequisites {
    pub order: LegalFactRef,
    pub convention: ScopeId,
    pub calendar: ScopeId,
    pub dated_governing_order: Option<RefundQualificationEvidence>,
    pub qualified_calendar: Option<RefundQualificationEvidence>,
    pub independent_oracle: Option<RefundQualificationEvidence>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum RefundUnresolved {
    DatedGoverningOrder,
    QualifiedCalendar,
    IndependentOracle,
    /// This implementation computes the synthetic illustration, even when the
    /// caller separately has evidence for a production convention.
    SyntheticConvention,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RefundExposureAssessment {
    exposure: SyntheticRefundExposure,
    prerequisites: RefundProductionPrerequisites,
    unresolved: BTreeSet<RefundUnresolved>,
}
impl RefundExposureAssessment {
    pub fn exposure(&self) -> &SyntheticRefundExposure { &self.exposure }
    pub fn prerequisites(&self) -> &RefundProductionPrerequisites { &self.prerequisites }
    pub fn unresolved(&self) -> &BTreeSet<RefundUnresolved> { &self.unresolved }
}

impl RefundProductionPrerequisites {
    /// Check the order, calendar and independent case against an explicit
    /// exposure interval. Books can retain an unresolved filing even when
    /// there are no daily operands for a synthetic refund calculation.
    /// An empty set is not an authorization to calculate or issue a payment.
    pub fn missing_evidence(&self, world: &WorldId, domain: TimeInterval, cut: &QueryCut)
        -> BTreeSet<RefundUnresolved> {
        let mut unresolved = BTreeSet::new();
        for (reason, role, evidence) in [
            (RefundUnresolved::DatedGoverningOrder, RefundQualificationRole::GoverningOrder, self.dated_governing_order.as_ref()),
            (RefundUnresolved::QualifiedCalendar, RefundQualificationRole::Calendar, self.qualified_calendar.as_ref()),
            (RefundUnresolved::IndependentOracle, RefundQualificationRole::IndependentOracle, self.independent_oracle.as_ref()),
        ] {
            let valid = evidence.is_some_and(|e| !zero(e.source.digest()) && !zero(e.qualification_receipt)
                && e.role == role && e.world == *world
                && e.order == self.order && e.convention == self.convention && e.calendar == self.calendar
                && e.domain.contains_interval(domain) && e.cut == *cut
                && e.available.available_by(cut.at())
                && e.admitted_sequence != 0 && e.admitted_sequence <= cut.sequence());
            if !valid { unresolved.insert(reason); }
        }
        if let Some(oracle) = &self.independent_oracle
            && [self.dated_governing_order.as_ref(), self.qualified_calendar.as_ref()]
                .into_iter().flatten().any(|e| e.source.digest() == oracle.source.digest()
                    || e.qualification_receipt == oracle.qualification_receipt || e.reviewed_by == oracle.reviewed_by) {
            unresolved.insert(RefundUnresolved::IndependentOracle);
        }
        unresolved
    }
}

/// Reports unresolved prerequisites without turning synthetic arithmetic into
/// an operative amount/date. Later evidence cannot change an earlier-cut answer.
pub fn assess_refund_exposure(exposure: SyntheticRefundExposure, prerequisites: RefundProductionPrerequisites)
    -> Result<RefundExposureAssessment, ChargeError> {
    let request = exposure.request();
    let domain = TimeInterval::new(Instant::from_utc(request.collection_start, 0, 0, 0)?,
        Instant::from_utc(request.scenario_payment_day.checked_add_days(1)?, 0, 0, 0)?)?;
    let mut unresolved = prerequisites.missing_evidence(&request.world, domain, &request.cut);
    unresolved.insert(RefundUnresolved::SyntheticConvention);
    Ok(RefundExposureAssessment { exposure, prerequisites, unresolved })
}

macro_rules! exact_outputs {
    ($($ty:ty),+ $(,)?) => { $(impl ClassifiedOutput for $ty { const OUTPUT_CLASS: OutputClass = OutputClass::Exact; })+ };
}
exact_outputs!(ComputedCharge, SyntheticRefundExposure, RefundExposureAssessment);

#[cfg(test)]
mod tests {
    use super::*;
    use fpline_money::MoneyPrecision;
    use fpline_units::{
        BasisDefinition, BasisId, BasisRow, BtuDef, Registry, RoundingMode, RuleId, Unit, constants,
    };

    #[test]
    fn refund_verification_refuses_equal_amount_with_different_wire_scale() {
        let day = CivilDate::new(2028, 2, 29).unwrap();
        let start = Instant::from_utc(day, 0, 0, 0).unwrap();
        let end = Instant::from_utc(day.checked_add_days(1).unwrap(), 0, 0, 0).unwrap();
        let world = WorldId::parse("shp.refundfixture").unwrap();
        let cut = QueryCut::new(RuntimeId::parse("anc_refund_fixture").unwrap(), 1, end).unwrap();
        let digest = Digest::from_bytes([1; 32]);
        let source = Source::new("fixture:refund-wire-scale", digest).unwrap();
        let basis_id = BasisId::parse("BTU-IT").unwrap();
        let basis = BasisRow::new(
            basis_id.clone(),
            Unit::Dth,
            BasisDefinition::Energy {
                btu: BtuDef::It,
                joules_per_btu: constants::btu_it_joules(),
            },
            source.clone(),
        )
        .unwrap();
        let registry = Registry::new([basis], []).unwrap();
        let quantity = ExactQty::<EnergyKind>::new(1, 0, 0, 0, basis_id, &registry).unwrap();
        let per = quantity.kind_and_basis();
        let measured = AdmittedReceipt::from_admitted(
            ClaimId::parse("clm_refund_measurement").unwrap(),
            digest,
            world.clone(),
            cut.clone(),
            TimeInterval::new(start, end).unwrap(),
            quantity,
        )
        .unwrap();
        let collection = RefundCollection::new(
            day,
            measured,
            Price::new(Ccy::Usd, 200, 2, per.clone()).unwrap(),
            Price::new(Ccy::Usd, 100, 2, per).unwrap(),
            RefundRateBasis {
                collected_fact: LegalFactRef::new(RuntimeId::parse("lf_collected").unwrap())
                    .unwrap(),
                collected_source: digest,
                scenario_claim: ClaimId::parse("clm_refund_scenario").unwrap(),
                scenario_source: digest,
                world: world.clone(),
                cut: cut.clone(),
            },
        )
        .unwrap();
        let request = SyntheticRefundRequest {
            world,
            cut,
            collection_start: day,
            collection_end_inclusive: day,
            scenario_payment_day: day,
            collections: vec![collection],
            quarterly_rates: vec![
                QuarterRate::from_admitted(
                    2028,
                    1,
                    Rational::ZERO,
                    source.clone(),
                    AvailabilityTime::at(start),
                    1,
                )
                .unwrap(),
            ],
            rounding: RoundingRule::new(
                RuleId::parse("ROUND-REFUND-FIXTURE").unwrap(),
                RoundingMode::HalfEven,
                source,
            )
            .unwrap(),
        };

        let receipt = synthetic_refund(&request).unwrap();
        receipt.verify(&request).unwrap();
        assert_eq!(receipt.rounded_refund(), Money::new(Ccy::Usd, 100));

        let mut changed = receipt.clone();
        changed.rounded_refund = Money::with_precision(
            Ccy::Usd,
            100,
            MoneyPrecision {
                scale: 3,
                ..MoneyPrecision::MINOR
            },
        )
        .unwrap();
        assert_eq!(changed, receipt);
        assert_ne!(
            changed.rounded_refund().to_parts(),
            receipt.rounded_refund().to_parts()
        );
        assert_eq!(
            changed.verify(&request),
            Err(ChargeError::InputMismatch(
                "refund receipt or its source request differs"
            )),
        );
    }
}
