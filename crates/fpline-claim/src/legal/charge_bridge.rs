//! Guarded charge execution from actual interval-selected LegalFacts.
//!
//! The source owner supplies a role interpretation, not a replacement number.
//! Complete legal selection, interpretation, receipt, exposure and calculation
//! source restrictions remain material when a cached calculation is projected.
//! This boundary neither authenticates those admissions nor creates a Claim,
//! billing act, allocation, authority release or payment instruction.
use super::*;
use crate::{
    AdmittedLegalChargeInput, AdmittedReceipt, ChargeContext, ChargeError,
    ChargeRateKind, ComputedCharge, ComputedChargeKind, LegalChargeInputSpec,
    LegalChargeOperand, LegalStatusWitness, LegalWitnessState, PropositionBasis,
    RefundCondition, reservation_charge, usage_charge,
};
use fpline_time::{AccountingPeriod, TimeInterval};
use fpline_units::{EnergyKind, Registry, RoundingMode, RuleId, UnitError};

/// A source-owner interpretation of the exact named fact. An energy quantity
/// does not become contractual MDQ merely because its unit is energy; a printed
/// price does not identify its reservation or usage role by itself.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LegalChargeRole { ReservationRatePerCivilDay, UsageRate, MdqPerCivilDay }

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LegalChargeInterpretation {
    pub fact: LegalFactId,
    pub instrument: ScopeId,
    pub instrument_version: ScopeId,
    pub role: LegalChargeRole,
    pub basis: PropositionBasis,
    pub world: WorldId,
    pub cut: QueryCut,
    pub support: TimeInterval,
    pub source: Digest,
    pub witness: Digest,
    pub admitted_sequence: u64,
    pub available_to_decider: AvailabilityTime,
    pub restrictions: SourceRestrictions,
}

/// The exposure owner resolves the actual Claim and the facts/conditions it
/// covers. A bare Claim identity cannot discharge a retained refund condition.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LegalChargeExposure {
    pub exposure: AdmittedLegalExposure,
    pub restrictions: SourceRestrictions,
}

/// Existing measurement-owner handoff plus its original admission clocks and
/// complete source restrictions. The measurement owner must have performed
/// G-EXEC, validity, evidence and source admission before constructing the
/// receipt. This bridge does not promote a copied quantity to measurement.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LegalChargeReceipt {
    pub receipt: AdmittedReceipt,
    pub admitted_sequence: u64,
    pub available_to_decider: AvailabilityTime,
    pub restrictions: SourceRestrictions,
}

/// Pinned unit/rounding registry and the source owner's complete restriction
/// handoff for each consumed basis, rounding law and accounting-calendar source.
/// The map must name exactly those source digests, including public sources;
/// omitted entries never silently mean public. The rounding row is resolved by
/// identity here, rather than accepted as an arbitrary caller-supplied law.
pub struct LegalChargeRules<'a> {
    pub registry: &'a Registry,
    pub rounding: &'a RuleId,
    pub source_restrictions: &'a BTreeMap<Digest, SourceRestrictions>,
}

pub struct ReservationChargeRequest<'a> {
    pub rate_interpretation: &'a LegalChargeInterpretation,
    pub mdq: &'a LegalIntervalSelection,
    pub mdq_interpretation: &'a LegalChargeInterpretation,
    pub exposures: &'a BTreeMap<LegalFactId, LegalChargeExposure>,
    pub period: &'a AccountingPeriod,
    pub rules: &'a LegalChargeRules<'a>,
}

pub struct UsageChargeRequest<'a> {
    pub rate_interpretation: &'a LegalChargeInterpretation,
    pub receipt: &'a LegalChargeReceipt,
    pub exposures: &'a BTreeMap<LegalFactId, LegalChargeExposure>,
    pub rules: &'a LegalChargeRules<'a>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum LegalChargeError { Record(RecordError), Charge(ChargeError) }
impl LegalChargeError {
    pub fn refusal_code(&self) -> Option<u16> {
        match self {
            Self::Record(error) => error.refusal_code(),
            Self::Charge(error) => error.code()?.strip_prefix("FPLINE-REF-")?.parse().ok(),
        }
    }
    pub const fn exit_code(&self) -> u8 {
        match self { Self::Record(error) => error.exit_code(), Self::Charge(error) => error.exit_code() }
    }
}
impl fmt::Display for LegalChargeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self { Self::Record(error) => error.fmt(f), Self::Charge(error) => error.fmt(f) }
    }
}
impl std::error::Error for LegalChargeError {}
impl From<RecordError> for LegalChargeError {
    fn from(error: RecordError) -> Self { Self::Record(error) }
}
impl From<ChargeError> for LegalChargeError {
    fn from(error: ChargeError) -> Self { Self::Charge(error) }
}
impl From<UnitError> for LegalChargeError {
    fn from(error: UnitError) -> Self { Self::Charge(ChargeError::Arithmetic(error)) }
}

/// Opaque execution result. Value-bearing Debug, equality and unguarded payload
/// getters are deliberately absent. A cached result does not cache a grant.
#[derive(Clone)]
pub struct LegalChargeCalculation {
    view: LegalChargeCalculationView,
    restrictions: SourceRestrictions,
}
impl fmt::Debug for LegalChargeCalculation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LegalChargeCalculation").finish_non_exhaustive()
    }
}

/// Currently disclosed calculation and the original admitted inputs that made
/// it executable. Selection sources retain their real sequence/availability;
/// none are manufactured from the query cut. This view is a calculation receipt,
/// not an immutable Claim record or evidence that the amount has been issued.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LegalChargeCalculationView {
    charge: ComputedCharge,
    selections: Vec<LegalIntervalSelection>,
    interpretations: Vec<LegalChargeInterpretation>,
    exposures: BTreeMap<LegalFactId, LegalChargeExposure>,
    receipt: Option<LegalChargeReceipt>,
    calculation_sources: BTreeMap<Digest, SourceRestrictions>,
    fingerprint: Digest,
}
impl LegalChargeCalculationView {
    pub fn charge(&self) -> &ComputedCharge { &self.charge }
    pub fn selections(&self) -> &[LegalIntervalSelection] { &self.selections }
    pub fn interpretations(&self) -> &[LegalChargeInterpretation] { &self.interpretations }
    pub fn exposures(&self) -> &BTreeMap<LegalFactId, LegalChargeExposure> { &self.exposures }
    pub fn receipt(&self) -> Option<&LegalChargeReceipt> { self.receipt.as_ref() }
    pub fn calculation_sources(&self) -> &BTreeMap<Digest, SourceRestrictions> { &self.calculation_sources }
    pub const fn fingerprint(&self) -> Digest { self.fingerprint }
}
impl LegalChargeCalculation {
    pub fn project(
        &self, context: &ViewContext<'_>,
    ) -> Result<Projected<Result<LegalChargeCalculationView, LegalChargeError>>, ClaimError> {
        guard(Some(GuardedOutput {
            world: self.view.charge.context().world(), label: &self.restrictions.label,
            existence: &Existence::ContentOnly, digest: self.view.fingerprint,
            rights: &self.restrictions.rights,
        }), context, || {
            guard_named_record(context)?;
            Ok(self.view.clone())
        })
    }
}

impl LegalIntervalSelection {
    /// Price one complete reservation span from the stored rate and MDQ. Both
    /// selections must cover exactly that span with one unchanged selected fact.
    /// A point selection is not accepted, and a changing tariff is not extended
    /// from the first day. The accounting period supplies sourced civil days.
    pub fn project_reservation_charge(
        &self, request: &ReservationChargeRequest<'_>, context: &ViewContext<'_>,
    ) -> Result<Projected<Result<LegalChargeCalculation, LegalChargeError>>, ClaimError> {
        ChargePlan {
            selections: vec![self, request.mdq],
            interpretations: vec![request.rate_interpretation, request.mdq_interpretation],
            roles: vec![LegalChargeRole::ReservationRatePerCivilDay, LegalChargeRole::MdqPerCivilDay],
            exposures: request.exposures, receipt: None, period: Some(request.period), rules: request.rules,
        }.project(context)
    }

    /// Price an already admitted receipt total at the exact stored usage rate.
    /// The receipt must cover the whole selected span. No temporal distribution
    /// is invented to split an interval total across a legal change.
    pub fn project_usage_charge(
        &self, request: &UsageChargeRequest<'_>, context: &ViewContext<'_>,
    ) -> Result<Projected<Result<LegalChargeCalculation, LegalChargeError>>, ClaimError> {
        ChargePlan {
            selections: vec![self], interpretations: vec![request.rate_interpretation],
            roles: vec![LegalChargeRole::UsageRate], exposures: request.exposures,
            receipt: Some(request.receipt), period: None, rules: request.rules,
        }.project(context)
    }
}

struct ChargePlan<'a> {
    selections: Vec<&'a LegalIntervalSelection>,
    interpretations: Vec<&'a LegalChargeInterpretation>,
    roles: Vec<LegalChargeRole>,
    exposures: &'a BTreeMap<LegalFactId, LegalChargeExposure>,
    receipt: Option<&'a LegalChargeReceipt>,
    period: Option<&'a AccountingPeriod>,
    rules: &'a LegalChargeRules<'a>,
}
impl ChargePlan<'_> {
    fn project(
        &self, context: &ViewContext<'_>,
    ) -> Result<Projected<Result<LegalChargeCalculation, LegalChargeError>>, ClaimError> {
        let primary = self.selections[0];
        // A foreign selection cannot be interrogated under the primary world's
        // policy, even to disclose only a shape/basis diagnostic.
        if self.selections.iter().any(|s| s.world() != primary.world())
            || self.receipt.is_some_and(|r| r.receipt.world() != primary.world())
            || self.exposures.len() > MAX_LEGAL_VERSIONS
            || self.rules.source_restrictions.len() > crate::record::MAX_RECORD_ITEMS {
            return Ok(Projected::NotFound);
        }
        let floors = self.selections.iter().map(|s| &s.restrictions)
            .chain(self.interpretations.iter().map(|i| &i.restrictions))
            .chain(self.exposures.values().map(|e| &e.restrictions))
            .chain(self.receipt.iter().map(|r| &r.restrictions))
            .chain(self.rules.source_restrictions.values());
        let mut label = Label::public();
        let mut rights = RightsManifest::new([])?;
        for floor in floors {
            let (Ok(next_label), Ok(next_rights)) = (label.join(&floor.label), rights.join(&floor.rights))
                else { return Ok(Projected::NotFound); };
            label = next_label; rights = next_rights;
        }
        guard(Some(GuardedOutput {
            world: primary.world(), label: &label, existence: &Existence::ContentOnly,
            digest: primary.fingerprint(), rights: &rights,
        }), context, || {
            guard_named_record(context)?;
            let mut view = self.execute()?;
            view.fingerprint = fingerprint(&view)?;
            Ok(LegalChargeCalculation { view, restrictions: SourceRestrictions {
                label: label.clone(), rights: rights.clone(),
            } })
        })
    }

    fn execute(&self) -> Result<LegalChargeCalculationView, LegalChargeError> {
        let primary = self.selections[0];
        let mut expected_sources = BTreeSet::new();
        let rounding = self.rules.registry.rounding(self.rules.rounding)?;
        nonzero(rounding.source().digest())?;
        expected_sources.insert(rounding.source().digest());
        let mut selected = Vec::with_capacity(self.selections.len());
        for ((selection, interpretation), role) in self.selections.iter()
            .zip(&self.interpretations).zip(&self.roles) {
            if selection.cut() != primary.cut() || selection.interval() != primary.interval()
                || selection.segments().len() != 1 {
                return Err(RecordError::LegalStatusInsufficient.into());
            }
            // These are the original admissions of every influential record,
            // including eligible ancestors. Publication alone never supplies
            // original-decider availability.
            if selection.sources().iter().any(|source|
                source.admitted_sequence() > primary.cut().sequence()
                    || !source.available_to_decider().available_by(primary.cut().at())) {
                return Err(RecordError::LegalStatusInsufficient.into());
            }
            let segment = &selection.segments()[0];
            let view = segment.view();
            if segment.interval() != primary.interval()
                || !view.time().effective().contains_interval(primary.interval())
                || !view.status().operative() || view.jurisdiction() == &Jurisdiction::Undetermined {
                return Err(RecordError::LegalStatusInsufficient.into());
            }
            interpretation.check(view, selection, *role)?;
            if interpretation.basis != self.interpretations[0].basis {
                return Err(ChargeError::InputMismatch("legal operands use different governing rule editions").into());
            }
            let operand = operand(view, *role, self.rules.registry, &mut expected_sources)?;
            selected.push((selection, view, operand));
        }
        let facts: BTreeSet<_> = selected.iter().map(|(_, view, _)| view.id()).collect();
        if self.exposures.keys().any(|fact| !facts.contains(fact)) {
            return Err(RecordError::LegalStatusInsufficient.into());
        }
        let mut exposures_by_claim = BTreeMap::new();
        for binding in self.exposures.values() {
            if let Some(previous) = exposures_by_claim.insert(&binding.exposure.reference.claim, &binding.exposure)
                && previous != &binding.exposure {
                return Err(RecordError::LegalStatusInsufficient.into());
            }
        }
        let charge_context = ChargeContext::new(primary.world().clone(), primary.interval(),
            primary.cut().clone(), self.interpretations[0].basis.clone())?;
        let inputs: Vec<_> = selected.into_iter().map(|(selection, view, operand)|
            admitted_input(selection, view, operand, &charge_context, self.exposures.get(&view.id())))
            .collect::<Result<_, _>>()?;
        let charge = if let Some(period) = self.period {
            nonzero(period.source_digest())?;
            expected_sources.insert(period.source_digest());
            self.check_sources(&expected_sources)?;
            reservation_charge(&charge_context, &inputs[0], &inputs[1], period, rounding)?
        } else {
            let receipt = self.receipt.ok_or(RecordError::Invalid("missing usage receipt"))?;
            if receipt.admitted_sequence > primary.cut().sequence()
                || !receipt.available_to_decider.available_by(primary.cut().at()) {
                return Err(RecordError::LegalStatusInsufficient.into());
            }
            let quantity = receipt.receipt.quantity();
            let registered = self.rules.registry.basis::<EnergyKind>(quantity.basis())?;
            if registered != quantity.basis_row() {
                return Err(ChargeError::CurrencyOrBasisMismatch.into());
            }
            nonzero(registered.source().digest())?;
            expected_sources.insert(registered.source().digest());
            self.check_sources(&expected_sources)?;
            usage_charge(&charge_context, &inputs[0], &receipt.receipt, rounding)?
        };
        Ok(LegalChargeCalculationView {
            charge, selections: self.selections.iter().map(|s| (*s).clone()).collect(),
            interpretations: self.interpretations.iter().map(|i| (*i).clone()).collect(),
            exposures: self.exposures.clone(), receipt: self.receipt.cloned(),
            calculation_sources: self.rules.source_restrictions.clone(),
            fingerprint: primary.fingerprint(),
        })
    }

    fn check_sources(&self, expected: &BTreeSet<Digest>) -> Result<(), LegalChargeError> {
        if self.rules.source_restrictions.keys().copied().collect::<BTreeSet<_>>() != *expected {
            return Err(RecordError::Invalid("calculation sources need their exact complete restriction handoff").into());
        }
        Ok(())
    }
}

impl LegalChargeInterpretation {
    fn check(&self, view: &LegalView, selection: &LegalIntervalSelection, role: LegalChargeRole)
        -> Result<(), LegalChargeError> {
        nonzero(self.source)?; nonzero(self.witness)?;
        if self.fact != view.id() || self.instrument != view.instrument().identity
            || self.instrument_version != view.instrument().version || self.role != role
            || self.world != *selection.world() || self.cut != *selection.cut()
            || !self.support.contains_interval(selection.interval())
            || self.admitted_sequence > selection.cut().sequence()
            || !self.available_to_decider.available_by(selection.cut().at())
            || !matches!(self.basis, PropositionBasis::Regulatory { .. }) {
            return Err(RecordError::LegalStatusInsufficient.into());
        }
        Ok(())
    }
}

fn operand(view: &LegalView, role: LegalChargeRole, registry: &Registry, sources: &mut BTreeSet<Digest>)
    -> Result<LegalChargeOperand, LegalChargeError> {
    match (role, view.payload()) {
        (LegalChargeRole::ReservationRatePerCivilDay | LegalChargeRole::UsageRate,
            LegalPayloadView::Rate { value, .. }) => {
            if value.per().kind != "energy" { return Err(ChargeError::CurrencyOrBasisMismatch.into()); }
            let row = registry.basis::<EnergyKind>(&value.per().basis)?;
            nonzero(row.source().digest())?; sources.insert(row.source().digest());
            Ok(LegalChargeOperand::Rate {
                kind: if role == LegalChargeRole::ReservationRatePerCivilDay {
                    ChargeRateKind::ReservationPerCivilDay
                } else { ChargeRateKind::Usage }, price: value.clone(),
            })
        }
        (LegalChargeRole::MdqPerCivilDay, LegalPayloadView::Quantity { quantity, basis, .. }) => {
            let exact = ExactQty::<EnergyKind>::from_parts(quantity.clone(), registry)?;
            if exact.basis_row() != basis { return Err(ChargeError::CurrencyOrBasisMismatch.into()); }
            nonzero(basis.source().digest())?; sources.insert(basis.source().digest());
            Ok(LegalChargeOperand::Mdq { quantity_per_civil_day: exact })
        }
        _ => Err(RecordError::LegalStatusInsufficient.into()),
    }
}

fn admitted_input(selection: &LegalIntervalSelection, view: &LegalView, operand: LegalChargeOperand,
    context: &ChargeContext, exposure: Option<&LegalChargeExposure>)
    -> Result<AdmittedLegalChargeInput, LegalChargeError> {
    let source = selection.sources().iter().find(|source| source.fact() == view.id())
        .ok_or(RecordError::LegalStatusInsufficient)?;
    if exposure.is_none() && (!view.refund_conditions().is_empty()
        || view.status() == (LegalStatus::VacatedOrRemanded { vacatur: false })) {
        return Err(RecordError::LegalStatusInsufficient.into());
    }
    let mut refund_conditions = BTreeSet::new();
    let mut exposure_witnesses = BTreeMap::new();
    let mut review_exposure = None;
    if let Some(binding) = exposure {
        let reference = binding.exposure.reference();
        if !binding.exposure.facts.contains(&view.id())
            || !binding.exposure.conditions.is_superset(view.refund_conditions())
            || reference.world != *context.world() || reference.cut != *context.known()
            || !reference.support.contains_interval(context.effective())
            || reference.admitted_sequence > context.known().sequence()
            || !reference.available.available_by(context.known().at()) {
            return Err(RecordError::LegalStatusInsufficient.into());
        }
        nonzero(reference.source)?;
        for condition in view.refund_conditions() {
            refund_conditions.insert(RefundCondition { condition: condition.clone(), exposure: reference.claim.clone() });
        }
        review_exposure = Some(reference.claim.clone());
        exposure_witnesses.insert(reference.claim.clone(), reference.clone());
    }
    let fact = view.id().as_charge_reference()?;
    // This witness is justified by the complete one-segment interval selection,
    // not by widening LegalView::status_witness's point-only contract.
    let witness = LegalStatusWitness {
        fact: fact.clone(), source: view.id().digest(), status: view.status(),
        cut: selection.cut().clone(), receipt: source.status_witness(), state: LegalWitnessState::Admitted,
    };
    Ok(AdmittedLegalChargeInput::from_admitted(LegalChargeInputSpec {
        fact, source: view.id().digest(), instrument: view.instrument().identity.clone(),
        act: view.act().admitted().clone(), time: view.time(),
        admitted_sequence: source.admitted_sequence(), basis: context.basis().clone(), witness,
        restrictions: view.conditions().clone(), refund_conditions, review_exposure,
        exposure_witnesses, operand,
    })?)
}

fn put_restrictions(out: &mut Canonical, restrictions: &SourceRestrictions) {
    out.blob(&restrictions.label.canonical_bytes()); out.blob(&restrictions.rights.canonical_bytes());
}
fn put_cut(out: &mut Canonical, cut: &QueryCut) {
    out.text(cut.anchor().as_str()); out.u64(cut.sequence()); out.i64(cut.at().unix_seconds());
}
fn fingerprint(view: &LegalChargeCalculationView) -> Result<Digest, RecordError> {
    let mut out = Canonical::new(b"fpline.legal-charge-calculation/1\0");
    out.tag(match view.charge.kind() {
        ComputedChargeKind::Reservation => 0, ComputedChargeKind::Usage => 1, ComputedChargeKind::FuelInKind => 2,
    });
    out.rational(view.charge.exact());
    out.count(view.selections.len());
    for selection in &view.selections { out.digest(selection.fingerprint()); }
    out.count(view.interpretations.len());
    for interpretation in &view.interpretations {
        out.digest(interpretation.fact.digest()); out.text(interpretation.instrument.as_str());
        out.text(interpretation.instrument_version.as_str());
        out.tag(match interpretation.role {
            LegalChargeRole::ReservationRatePerCivilDay => 0, LegalChargeRole::UsageRate => 1,
            LegalChargeRole::MdqPerCivilDay => 2,
        });
        let PropositionBasis::Regulatory { rule, edition } = &interpretation.basis
            else { return Err(RecordError::Invalid("charge interpretation basis")); };
        out.text(rule.as_str()); out.text(edition.as_str()); out.text(&interpretation.world.to_string());
        put_cut(&mut out, &interpretation.cut); put_interval(&mut out, interpretation.support);
        out.digest(interpretation.source); out.digest(interpretation.witness);
        out.u64(interpretation.admitted_sequence); put_availability(&mut out, interpretation.available_to_decider);
        put_restrictions(&mut out, &interpretation.restrictions);
    }
    out.count(view.exposures.len());
    for (fact, binding) in &view.exposures {
        out.digest(fact.digest());
        let reference = binding.exposure.reference();
        out.text(reference.claim.as_str()); out.digest(reference.source); out.text(&reference.world.to_string());
        put_cut(&mut out, &reference.cut); put_interval(&mut out, reference.support);
        put_availability(&mut out, reference.available); out.u64(reference.admitted_sequence);
        out.count(binding.exposure.facts.len());
        for fact in &binding.exposure.facts { out.digest(fact.digest()); }
        out.count(binding.exposure.conditions.len());
        for condition in &binding.exposure.conditions { out.text(condition.as_str()); }
        put_restrictions(&mut out, &binding.restrictions);
    }
    out.boolean(view.receipt.is_some());
    if let Some(receipt) = &view.receipt {
        out.text(receipt.receipt.claim().as_str()); out.digest(receipt.receipt.source());
        out.text(&receipt.receipt.world().to_string()); put_cut(&mut out, receipt.receipt.cut());
        put_interval(&mut out, receipt.receipt.support());
        out.blob(&receipt.receipt.quantity().encode().map_err(|_| RecordError::Invalid("receipt quantity encoding"))?);
        put_basis_row(&mut out, receipt.receipt.quantity().basis_row());
        out.u64(receipt.admitted_sequence); put_availability(&mut out, receipt.available_to_decider);
        put_restrictions(&mut out, &receipt.restrictions);
    }
    let rounding = view.charge.rounding();
    out.text(rounding.id().as_str()); out.text(rounding.source().reference()); out.digest(rounding.source().digest());
    out.tag(match rounding.mode() {
        RoundingMode::Exact => 0, RoundingMode::TowardZero => 1, RoundingMode::AwayFromZero => 2,
        RoundingMode::Floor => 3, RoundingMode::Ceiling => 4, RoundingMode::HalfUp => 5,
        RoundingMode::HalfDown => 6, RoundingMode::HalfEven => 7,
        RoundingMode::HalfAwayFromZero => 8, RoundingMode::HalfTowardZero => 9,
    });
    out.boolean(view.charge.accounting_period().is_some());
    if let Some(period) = view.charge.accounting_period() {
        out.i64(period.from().unix_days()); out.i64(period.to_exclusive().unix_days());
        out.text(period.rule().as_str()); out.digest(period.source_digest());
    }
    out.count(view.calculation_sources.len());
    for (source, restrictions) in &view.calculation_sources {
        out.digest(*source); put_restrictions(&mut out, restrictions);
    }
    Ok(hash(&out.finish()?))
}
