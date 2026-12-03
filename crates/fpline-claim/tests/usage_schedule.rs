//! BD-033 synthetic usage schedules over actual immutable legal histories.
//! These are source-owner handoffs and arithmetic regressions, not tariff or
//! measurement qualification, an issued invoice, or a production gate result.
mod common;
mod records_common;

use common::{digest, energy, interval, scope, time};
use records_common::{Disclosure, disclosure, known, legal_spec, rights, version};
use fpline_claim::*;
use fpline_money::{Ccy, Price};
use fpline_time::{AvailabilityTime, LegalTime, TimeInterval};
use fpline_units::{BasisRow, ClaimId, Digest, EnergyKind, ExactQty, Rational,
    Registry, RoundingMode, RoundingRule, RuleId, Source, WorldId};
use std::collections::{BTreeMap, BTreeSet};

fn world() -> WorldId { WorldId::parse("sim.w7kq2ma.3e81c0d9").unwrap() }
fn span() -> TimeInterval { interval(0, 30) }
fn final_status() -> LegalStatus { LegalStatus::Final { judicial_review_pending: false } }
fn basis() -> PropositionBasis {
    PropositionBasis::Regulatory { rule: scope("RULE-USAGE"), edition: scope("edition-2026") }
}
fn floor() -> SourceRestrictions { SourceRestrictions { label: Label::public(), rights: rights() } }
fn rate_spec(from: i64, to: i64, amount: i128, scale: u8, status: LegalStatus) -> LegalFactSpec {
    let mut spec = legal_spec(&world(), -1000, status);
    spec.instrument.identity = scope("usage-rate");
    spec.instrument.version = scope(&format!("rate-{from}-{to}"));
    spec.time = LegalTime::new(spec.time.act_time(), interval(from, to),
        spec.time.publication_time(), spec.time.record_time());
    spec.payload = LegalPayload::rate(scope("firm-service"), scope("usage"),
        Price::new(Ccy::Usd, amount, scale, energy(1).kind_and_basis()).unwrap(), None, None).unwrap();
    spec.conditions = BTreeSet::from([scope(&format!("condition-{from}"))]);
    if status != LegalStatus::EffectiveSubjectToRefund { spec.refund_conditions.clear(); }
    spec
}
fn select(history: &LegalHistory, span: TimeInterval, reader: &Disclosure) -> LegalIntervalSelection {
    match history.project_interval(&world(), span, &known(50, 1000), &reader.context()).unwrap() {
        Projected::Visible(Ok(selection)) => selection,
        other => panic!("expected legal interval: {other:?}"),
    }
}
fn timeline(specs: Vec<LegalFactSpec>, span: TimeInterval, reader: &Disclosure) -> LegalIntervalSelection {
    let versions = specs.into_iter().enumerate().map(|(i, spec)| version(
        LegalFact::from_admitted_act(spec, &Label::public()).unwrap(), 3 + i as u64, -900 + i as i64,
    )).collect();
    select(&LegalHistory::from_admitted(versions).unwrap(), span, reader)
}
fn rates(reader: &Disclosure) -> LegalIntervalSelection {
    timeline(vec![rate_spec(0, 10, 1, 2, final_status()),
        rate_spec(10, 30, 2, 2, final_status())], span(), reader)
}
fn interpretations(selection: &LegalIntervalSelection) -> BTreeMap<LegalFactId, LegalChargeInterpretation> {
    selection.segments().iter().map(|segment| {
        let view = segment.view();
        (view.id(), LegalChargeInterpretation {
            fact: view.id(), instrument: view.instrument().identity.clone(),
            instrument_version: view.instrument().version.clone(), role: LegalChargeRole::UsageRate,
            basis: basis(), world: world(), cut: selection.cut().clone(), support: segment.interval(),
            source: digest("usage role map"), witness: digest("usage role admission"),
            admitted_sequence: 7, available_to_decider: AvailabilityTime::at(time(-800)), restrictions: floor(),
        })
    }).collect()
}
fn measured(id: &str, from: i64, to: i64, amount: i128) -> LegalChargeReceipt {
    LegalChargeReceipt {
        receipt: AdmittedReceipt::from_admitted(ClaimId::parse(id).unwrap(),
            digest("one source document with separate admitted measurements"), world(), known(50, 1000),
            interval(from, to), energy(amount)).unwrap(),
        admitted_sequence: 9, available_to_decider: AvailabilityTime::at(time(100)), restrictions: floor(),
    }
}
fn receipts() -> Vec<LegalChargeReceipt> {
    vec![measured("clm_first", 0, 5, 100), measured("clm_second", 5, 10, 200),
        measured("clm_third", 10, 20, 300), measured("clm_fourth", 20, 30, 400)]
}
fn exposure(segment: &LegalIntervalSegment, support: TimeInterval) -> LegalChargeExposure {
    let view = segment.view();
    LegalChargeExposure {
        exposure: AdmittedLegalExposure::from_admitted(AdmittedExposureRef {
            claim: ClaimId::parse(&format!("clm_exposure_{}", view.id().digest())).unwrap(),
            source: digest("refund exposure source"), world: world(), cut: known(50, 1000), support,
            available: AvailabilityTime::at(time(-600)), admitted_sequence: 10,
        }, BTreeSet::from([view.id()]), view.refund_conditions().clone()).unwrap(),
        restrictions: floor(),
    }
}
fn visible<T: std::fmt::Debug>(result: Projected<Result<T, LegalChargeError>>) -> Result<T, LegalChargeError> {
    match result { Projected::Visible(result) => result, other => panic!("expected visible: {other:?}") }
}
fn view(calculation: &LegalChargeCalculation, reader: &Disclosure) -> LegalChargeCalculationView {
    visible(calculation.project(&reader.context()).unwrap()).unwrap()
}
fn minor(charge: &ComputedCharge) -> i128 {
    match charge.amount() { ChargeAmount::Money(amount) => amount.minor(), _ => panic!("expected money") }
}

struct Rules {
    registry: Registry,
    rounding: RuleId,
    sources: BTreeMap<Digest, SourceRestrictions>,
}
impl Rules {
    fn new() -> Self {
        let rounding = RuleId::parse("ROUND-USAGE").unwrap();
        let source = Source::new("synthetic invoice rounding", digest("invoice rounding source")).unwrap();
        let row = energy(1).basis_row().clone();
        Self {
            registry: Registry::new([row.clone()], [RoundingRule::new(
                rounding.clone(), RoundingMode::HalfEven, source.clone()).unwrap()]).unwrap(),
            rounding, sources: BTreeMap::from([(row.source().digest(), floor()), (source.digest(), floor())]),
        }
    }
    fn execute(&self, selection: &LegalIntervalSelection,
        interpretations: &BTreeMap<LegalFactId, LegalChargeInterpretation>, receipts: &[LegalChargeReceipt],
        exposures: &BTreeMap<LegalFactId, LegalChargeExposure>, reader: &Disclosure,
    ) -> Result<Projected<Result<LegalChargeCalculation, LegalChargeError>>, ClaimError> {
        selection.project_usage_schedule(&UsageScheduleRequest {
            rate_interpretations: interpretations, receipts, exposures,
            rules: &LegalChargeRules { registry: &self.registry, rounding: &self.rounding,
                source_restrictions: &self.sources },
        }, &reader.context())
    }
}

#[test]
fn complete_measured_intervals_use_actual_rates_and_retain_each_vintage_and_admission() {
    let reader = disclosure(&world(), false);
    let rate = rates(&reader);
    let ri = interpretations(&rate);
    let measured = receipts();
    let calculation = visible(Rules::new().execute(&rate, &ri, &measured, &BTreeMap::new(), &reader)
        .unwrap()).unwrap();
    assert_eq!(format!("{calculation:?}"), "LegalChargeCalculation { .. }");
    let result = view(&calculation, &reader);
    // 100 * .01 + 200 * .01 + 300 * .02 + 400 * .02 = 17 dollars.
    assert_eq!(result.charge().exact(), Rational::from_integer(17));
    assert_eq!(minor(result.charge()), 1700);
    assert_eq!(result.charge().kind(), ComputedChargeKind::Usage);
    assert!(result.charge().measurement().is_none());
    assert!(result.receipt().is_none());
    assert_eq!(result.usage_receipts(), measured.as_slice());
    let segments = result.charge().usage_segments();
    assert_eq!(segments.len(), 4);
    for (index, segment) in segments.iter().enumerate() {
        assert_eq!(segment.receipt(), &measured[index].receipt);
        assert_eq!(segment.interval(), measured[index].receipt.support());
        assert_eq!(segment.rate().spec().fact,
            rate.segments()[usize::from(index >= 2)].view().id().as_charge_reference().unwrap());
        assert_eq!(result.usage_receipts()[index].admitted_sequence, 9);
        assert_eq!(result.usage_receipts()[index].available_to_decider, AvailabilityTime::at(time(100)));
    }
    assert_eq!(result.charge().restrictions(), &BTreeSet::from([scope("condition-0"), scope("condition-10")]));
    assert_eq!(result.selections()[0].sources()[0].admitted_sequence(), 3);
    assert_eq!(result.selections()[0].sources()[1].admitted_sequence(), 4);
    assert_eq!(result.charge().check_earned_revenue(), Ok(()));
}

#[test]
fn two_half_cent_receipts_round_once_at_the_invoice_line() {
    let reader = disclosure(&world(), false);
    let rate = timeline(vec![rate_spec(0, 2, 5, 3, final_status())], interval(0, 2), &reader);
    let measured = vec![measured("clm_half_a", 0, 1, 1), measured("clm_half_b", 1, 2, 1)];
    let rules = Rules::new();
    let result = view(&visible(rules.execute(&rate, &interpretations(&rate), &measured,
        &BTreeMap::new(), &reader).unwrap()).unwrap(), &reader);
    assert_eq!(result.charge().exact(), Rational::new(1, 100).unwrap());
    assert_eq!(minor(result.charge()), 1);
    let separately: i128 = result.charge().usage_segments().iter().map(|segment| {
        let local = ChargeContext::new(world(), segment.interval(), known(50, 1000), basis()).unwrap();
        minor(&usage_charge(&local, segment.rate(), segment.receipt(),
            rules.registry.rounding(&rules.rounding).unwrap()).unwrap())
    }).sum();
    assert_eq!(separately, 0);
}

#[test]
fn receipt_order_is_irrelevant_and_every_material_receipt_field_changes_identity() {
    let reader = disclosure(&world(), false);
    let rate = rates(&reader);
    let ri = interpretations(&rate);
    let rules = Rules::new();
    let measured = receipts();
    let calculate = |rows: &[LegalChargeReceipt]| view(&visible(rules.execute(&rate, &ri, rows,
        &BTreeMap::new(), &reader).unwrap()).unwrap(), &reader);
    let baseline = calculate(&measured);
    let reversed: Vec<_> = measured.iter().rev().cloned().collect();
    assert_eq!(baseline, calculate(&reversed));
    for changed in 0..4 {
        let mut rows = measured.clone();
        match changed {
            0 => rows[2].admitted_sequence += 1,
            1 => rows[2].available_to_decider = AvailabilityTime::at(time(101)),
            2 => rows[2].receipt = AdmittedReceipt::from_admitted(ClaimId::parse("clm_new_vintage").unwrap(),
                rows[2].receipt.source(), world(), known(50, 1000), interval(10, 20), energy(300)).unwrap(),
            _ => rows[2].receipt = AdmittedReceipt::from_admitted(rows[2].receipt.claim().clone(),
                digest("new measurement source"), world(), known(50, 1000), interval(10, 20), energy(300)).unwrap(),
        }
        let altered = calculate(&rows);
        assert_eq!(minor(altered.charge()), minor(baseline.charge()));
        assert_ne!(altered.fingerprint(), baseline.fingerprint());
    }
}

#[test]
fn incomplete_overlapping_duplicate_outside_and_boundary_straddling_totals_refuse() {
    let reader = disclosure(&world(), false);
    let rate = rates(&reader);
    let ri = interpretations(&rate);
    let rules = Rules::new();
    let baseline = receipts();
    let mut cases = vec![vec![], baseline[..3].to_vec(), vec![baseline[0].clone(), baseline[2].clone(), baseline[3].clone()]];
    let mut duplicate = baseline.clone(); duplicate.push(baseline[1].clone()); cases.push(duplicate);
    let mut overlap = baseline.clone(); overlap[0] = measured("clm_overlap", 0, 6, 100); cases.push(overlap);
    let mut outside = baseline.clone(); outside[3] = measured("clm_outside", 20, 31, 400); cases.push(outside);
    cases.push(vec![measured("clm_straddles", 0, 15, 600), measured("clm_rest", 15, 30, 400)]);
    for rows in cases {
        assert!(visible(rules.execute(&rate, &ri, &rows, &BTreeMap::new(), &reader).unwrap()).is_err());
    }
    // A matching numeric rate does not erase a legal boundary or its conditions.
    let same_price = timeline(vec![rate_spec(0, 10, 1, 2, final_status()),
        rate_spec(10, 30, 1, 2, final_status())], span(), &reader);
    assert_eq!(visible(rules.execute(&same_price, &interpretations(&same_price),
        &[measured("clm_whole", 0, 30, 1000)], &BTreeMap::new(), &reader).unwrap())
        .unwrap_err().refusal_code(), Some(222));
}

#[test]
fn one_receipt_claim_cannot_be_counted_again_under_a_different_interval() {
    let reader = disclosure(&world(), false);
    let rate = rates(&reader);
    let mut measured = receipts();
    measured[1].receipt = AdmittedReceipt::from_admitted(measured[0].receipt.claim().clone(),
        measured[0].receipt.source(), world(), known(50, 1000), interval(5, 10), energy(200)).unwrap();
    let result = visible(Rules::new().execute(&rate, &interpretations(&rate), &measured,
        &BTreeMap::new(), &reader).unwrap()).unwrap_err();
    assert!(matches!(result, LegalChargeError::Charge(ChargeError::InputMismatch(_))));
}

#[test]
fn receipt_world_cut_and_original_availability_cannot_be_replaced_by_the_query_cut() {
    let reader = disclosure(&world(), false);
    let rate = rates(&reader);
    let ri = interpretations(&rate);
    let rules = Rules::new();
    for changed in 0..4 {
        let mut rows = receipts();
        match changed {
            0 => rows[2].admitted_sequence = 51,
            1 => rows[2].available_to_decider = AvailabilityTime::at(time(1001)),
            2 => rows[2].admitted_sequence = 0,
            _ => rows[2].receipt = AdmittedReceipt::from_admitted(rows[2].receipt.claim().clone(),
                rows[2].receipt.source(), world(), known(49, 1000), interval(10, 20), energy(300)).unwrap(),
        }
        assert_eq!(visible(rules.execute(&rate, &ri, &rows, &BTreeMap::new(), &reader).unwrap())
            .unwrap_err().refusal_code(), Some(222));
    }
    let mut foreign = receipts();
    foreign[2].receipt = AdmittedReceipt::from_admitted(foreign[2].receipt.claim().clone(),
        foreign[2].receipt.source(), WorldId::parse("shp.other").unwrap(), known(50, 1000),
        interval(10, 20), energy(300)).unwrap();
    assert!(matches!(rules.execute(&rate, &BTreeMap::new(), &foreign, &BTreeMap::new(), &reader)
        .unwrap(), Projected::NotFound));
}

#[test]
fn rate_role_admissions_and_complete_source_pins_remain_required() {
    let reader = disclosure(&world(), false);
    let rate = rates(&reader);
    let ri = interpretations(&rate);
    for changed in 0..4 {
        let mut bad = ri.clone();
        let admission = bad.values_mut().next().unwrap();
        match changed {
            0 => admission.role = LegalChargeRole::ReservationRatePerCivilDay,
            1 => admission.admitted_sequence = 51,
            2 => admission.available_to_decider = AvailabilityTime::at(time(1001)),
            _ => admission.support = interval(0, 1),
        }
        assert_eq!(visible(Rules::new().execute(&rate, &bad, &receipts(), &BTreeMap::new(), &reader)
            .unwrap()).unwrap_err().refusal_code(), Some(222));
    }
    let mut missing = ri.clone(); missing.pop_first();
    assert_eq!(visible(Rules::new().execute(&rate, &missing, &receipts(), &BTreeMap::new(), &reader)
        .unwrap()).unwrap_err().refusal_code(), Some(222));
    for incomplete in [true, false] {
        let mut rules = Rules::new();
        if incomplete { rules.sources.pop_first(); }
        else { rules.sources.insert(digest("unused source"), floor()); }
        assert!(visible(rules.execute(&rate, &ri, &receipts(), &BTreeMap::new(), &reader).unwrap()).is_err());
    }
}

#[test]
fn mixed_currency_and_substituted_physical_basis_rows_refuse() {
    let reader = disclosure(&world(), false);
    let mut second = rate_spec(10, 30, 2, 2, final_status());
    second.payload = LegalPayload::rate(scope("firm-service"), scope("usage"),
        Price::new(Ccy::Cad, 2, 2, energy(1).kind_and_basis()).unwrap(), None, None).unwrap();
    let mixed = timeline(vec![rate_spec(0, 10, 1, 2, final_status()), second], span(), &reader);
    assert_eq!(visible(Rules::new().execute(&mixed, &interpretations(&mixed), &receipts(),
        &BTreeMap::new(), &reader).unwrap()).unwrap_err().refusal_code(), Some(182));

    let rate = rates(&reader);
    let base = energy(1).basis_row().clone();
    let altered = BasisRow::new(base.id().clone(), base.unit(), base.definition().clone(),
        Source::new("changed basis citation", digest("unadmitted basis replacement")).unwrap()).unwrap();
    let replacement = Registry::new([altered], []).unwrap();
    let quantity = ExactQty::<EnergyKind>::new(300, 0, 0, 0, base.id().clone(), &replacement).unwrap();
    let mut measured = receipts();
    measured[2].receipt = AdmittedReceipt::from_admitted(measured[2].receipt.claim().clone(),
        measured[2].receipt.source(), world(), known(50, 1000), interval(10, 20), quantity).unwrap();
    assert_eq!(visible(Rules::new().execute(&rate, &interpretations(&rate), &measured,
        &BTreeMap::new(), &reader).unwrap()).unwrap_err().refusal_code(), Some(182));
}

#[test]
fn segment_scoped_refund_and_remand_conditions_follow_the_actual_receipt_rates() {
    let reader = disclosure(&world(), false);
    let rates = timeline(vec![rate_spec(0, 10, 1, 2, LegalStatus::EffectiveSubjectToRefund),
        rate_spec(10, 30, 2, 2, LegalStatus::VacatedOrRemanded { vacatur: false })], span(), &reader);
    let ri = interpretations(&rates);
    let exposures: BTreeMap<_, _> = rates.segments().iter()
        .map(|segment| (segment.view().id(), exposure(segment, segment.interval()))).collect();
    let rules = Rules::new();
    let result = view(&visible(rules.execute(&rates, &ri, &receipts(), &exposures, &reader)
        .unwrap()).unwrap(), &reader);
    assert_eq!(minor(result.charge()), 1700);
    assert_eq!(result.charge().refund_conditions().len(), 1);
    assert_eq!(result.charge().exposures().len(), 2);
    assert_eq!(result.charge().check_earned_revenue(), Ok(()));
    assert_eq!(result.charge().usage_segments()[0].rate().spec().witness.status, LegalStatus::EffectiveSubjectToRefund);
    assert_eq!(result.charge().usage_segments()[2].rate().spec().witness.status,
        LegalStatus::VacatedOrRemanded { vacatur: false });
    for id in exposures.keys() {
        let mut missing = exposures.clone(); missing.remove(id);
        assert_eq!(visible(rules.execute(&rates, &ri, &receipts(), &missing, &reader).unwrap())
            .unwrap_err().refusal_code(), Some(222));
    }
    let first = &rates.segments()[0];
    let mut short = exposures.clone(); short.insert(first.view().id(), exposure(first, interval(0, 5)));
    assert_eq!(visible(rules.execute(&rates, &ri, &receipts(), &short, &reader).unwrap())
        .unwrap_err().refusal_code(), Some(222));
}

fn licensed(name: &str) -> SourceRights {
    SourceRights { source: digest(name), terms: digest(&format!("{name} terms")) }
}
fn with_right(source: SourceRights) -> SourceRestrictions {
    SourceRestrictions { label: Label::public(), rights: RightsManifest::new([source]).unwrap() }
}
fn grant(reader: &mut Disclosure, sources: &[SourceRights], form: DisclosureForm) {
    reader.usage.form = form;
    for source in sources { reader.usage.sources.insert(*source, SourceUse::default()); }
    let grants = sources.iter().enumerate().map(|(i, source)| RightsGrant {
        id: scope(&format!("usage-grant-{i}")), source: *source, world: world(),
        recipients: BTreeSet::from([reader.viewer.recipient().clone()]),
        purposes: BTreeSet::from([reader.viewer.purpose().clone()]),
        venues: BTreeSet::from([reader.usage.venue.clone()]), forms: BTreeSet::from([form]),
        fields: BTreeSet::new(), byte_objects: BTreeSet::new(), reconstruction_inputs: BTreeSet::new(),
        required_conditions: BTreeSet::new(), validity: interval(0, 2000),
    }).collect();
    reader.policy = DisclosurePolicy::new(2, vec![(world(), Label::public())], vec![], grants).unwrap();
}

#[test]
fn all_legal_measurement_interpretation_exposure_and_calculation_rights_survive_cache_reads() {
    let sources = [licensed("second-rate"), licensed("second-measurement"), licensed("role-interpretation"),
        licensed("refund-exposure"), licensed("rounding-source")];
    let mut reader = disclosure(&world(), false); grant(&mut reader, &sources, DisclosureForm::TypedValue);
    let mut second = rate_spec(10, 30, 2, 2, LegalStatus::EffectiveSubjectToRefund);
    second.rights = RightsManifest::new([sources[0]]).unwrap();
    let rates = timeline(vec![rate_spec(0, 10, 1, 2, final_status()), second], span(), &reader);
    let mut ri = interpretations(&rates);
    ri.values_mut().next().unwrap().restrictions = with_right(sources[2]);
    let mut measured = receipts(); measured[2].restrictions = with_right(sources[1]);
    let segment = &rates.segments()[1];
    let mut exp = exposure(segment, segment.interval()); exp.restrictions = with_right(sources[3]);
    let exposures = BTreeMap::from([(segment.view().id(), exp)]);
    let mut rules = Rules::new(); rules.sources.insert(digest("invoice rounding source"), with_right(sources[4]));
    let calculation = visible(rules.execute(&rates, &ri, &measured, &exposures, &reader).unwrap()).unwrap();
    assert_eq!(minor(view(&calculation, &reader).charge()), 1700);
    for missing in 0..sources.len() {
        let remaining: Vec<_> = sources.iter().enumerate().filter(|(i, _)| *i != missing).map(|(_, s)| *s).collect();
        let mut revoked = disclosure(&world(), false); grant(&mut revoked, &remaining, DisclosureForm::TypedValue);
        assert!(matches!(calculation.project(&revoked.context()),
            Err(ClaimError::Refused(Refusal { code: RefusalCode::GrantConditionsExceeded, .. }))));
        let mut invalid = ri.clone(); invalid.values_mut().next().unwrap().role = LegalChargeRole::MdqPerCivilDay;
        assert!(matches!(rules.execute(&rates, &invalid, &measured, &exposures, &revoked),
            Err(ClaimError::Refused(Refusal { code: RefusalCode::GrantConditionsExceeded, .. }))));
    }
    for form in [DisclosureForm::Identifier, DisclosureForm::Log] {
        let mut wrong_form = disclosure(&world(), false); grant(&mut wrong_form, &sources, form);
        assert_eq!(visible(calculation.project(&wrong_form.context()).unwrap()).unwrap_err().refusal_code(), Some(344));
        assert_eq!(visible(rules.execute(&rates, &ri, &measured, &exposures, &wrong_form).unwrap())
            .unwrap_err().refusal_code(), Some(344));
    }
}

#[test]
fn hidden_receipt_withholds_the_whole_schedule_before_shape_errors_and_public_naming_stays_closed() {
    let reader = disclosure(&world(), false);
    let rate = rates(&reader);
    let ri = interpretations(&rate);
    let rules = Rules::new();
    let mut hidden = receipts();
    hidden[2].restrictions.label = Label::new([Restriction::Internal]).unwrap();
    hidden[2].admitted_sequence = 51;
    assert!(matches!(rules.execute(&rate, &ri, &hidden, &BTreeMap::new(), &reader).unwrap(), Projected::NotFound));
    let internal = disclosure(&world(), true);
    assert_eq!(visible(rules.execute(&rate, &ri, &hidden, &BTreeMap::new(), &internal).unwrap())
        .unwrap_err().refusal_code(), Some(222));
    let calculation = visible(rules.execute(&rate, &ri, &receipts(), &BTreeMap::new(), &reader).unwrap()).unwrap();
    let mut public = disclosure(&world(), false); public.usage.venue = DisclosureVenue::Public(scope("publication"));
    assert_eq!(visible(calculation.project(&public.context()).unwrap()).unwrap_err().refusal_code(), Some(346));
}

#[test]
fn superseded_influential_sources_remain_bound_and_an_old_rate_cannot_cross_its_selected_span() {
    let source = licensed("superseded-original");
    let mut reader = disclosure(&world(), false); grant(&mut reader, &[source], DisclosureForm::TypedValue);
    let mut original_spec = rate_spec(0, 30, 1, 2, LegalStatus::EffectiveSubjectToRefund);
    original_spec.rights = RightsManifest::new([source]).unwrap();
    let original = LegalFact::from_admitted_act(original_spec, &Label::public()).unwrap();
    let mut next = rate_spec(10, 30, 2, 2, final_status());
    next.refund_conditions = BTreeSet::from([scope("refund-condition")]);
    let later = legal_spec(&world(), -800, final_status());
    next.act = later.act;
    next.time = LegalTime::new(next.act.time(), interval(10, 30),
        AvailabilityTime::at(time(-799)), later.time.record_time());
    let successor = LegalFact::supersede(&original, next, LegalChange::StatusTransition,
        BTreeSet::new(), &Label::public()).unwrap();
    let history = LegalHistory::from_admitted(vec![version(original.clone(), 3, -900),
        version(successor, 4, -700)]).unwrap();
    let selected = select(&history, span(), &reader);
    let exposures: BTreeMap<_, _> = selected.segments().iter()
        .map(|segment| (segment.view().id(), exposure(segment, segment.interval()))).collect();
    let rules = Rules::new();
    let calculation = visible(rules.execute(&selected, &interpretations(&selected), &receipts(),
        &exposures, &reader).unwrap()).unwrap();
    let result = view(&calculation, &reader);
    assert_eq!(result.selections()[0].sources().len(), 2);
    assert_eq!(result.selections()[0].sources()[0].fact(), original.id());
    let original_rate = result.charge().usage_segments()[0].rate();
    assert_eq!(original_rate.spec().time.effective(), span());
    assert_eq!(original_rate.selected_support(), Some(&[interval(0, 10)][..]));
    let widened = UsageChargeSegment::from_admitted(original_rate.clone(),
        measured("clm_widened", 0, 30, 1000).receipt);
    assert_eq!(usage_charge_schedule(result.charge().context(), &[widened],
        rules.registry.rounding(&rules.rounding).unwrap()).unwrap_err().code(), Some("FPLINE-REF-222"));
    let revoked = disclosure(&world(), false);
    assert!(matches!(calculation.project(&revoked.context()),
        Err(ClaimError::Refused(Refusal { code: RefusalCode::GrantConditionsExceeded, .. }))));
}

#[test]
fn kernel_checks_every_status_before_arithmetic_and_refuses_conflicting_legal_identities() {
    let reader = disclosure(&world(), false);
    let rate = rates(&reader);
    let rules = Rules::new();
    let result = view(&visible(rules.execute(&rate, &interpretations(&rate), &receipts(),
        &BTreeMap::new(), &reader).unwrap()).unwrap(), &reader);
    let baseline = result.charge().usage_segments();
    for status in [LegalStatus::Filed, LegalStatus::Suspended,
        LegalStatus::VacatedOrRemanded { vacatur: true }, LegalStatus::Expired] {
        let mut segments = baseline.to_vec();
        let mut spec = segments[3].rate().spec().clone(); spec.witness.status = status;
        segments[3] = UsageChargeSegment::from_admitted(
            AdmittedLegalChargeInput::from_admitted(spec).unwrap(), segments[3].receipt().clone());
        assert_eq!(usage_charge_schedule(result.charge().context(), &segments,
            rules.registry.rounding(&rules.rounding).unwrap()).unwrap_err().code(), Some("FPLINE-REF-222"));
    }
    let mut segments = baseline.to_vec();
    let mut different = segments[1].rate().spec().clone();
    different.operand = LegalChargeOperand::Rate { kind: ChargeRateKind::Usage,
        price: Price::new(Ccy::Usd, 3, 2, energy(1).kind_and_basis()).unwrap() };
    segments[1] = UsageChargeSegment::from_admitted(AdmittedLegalChargeInput::from_admitted(different).unwrap(),
        segments[1].receipt().clone());
    assert_eq!(usage_charge_schedule(result.charge().context(), &segments,
        rules.registry.rounding(&rules.rounding).unwrap()).unwrap_err().code(), Some("FPLINE-REF-222"));
    let mut invalidated = segments[3].rate().spec().clone(); invalidated.witness.state = LegalWitnessState::Invalidated;
    segments[3] = UsageChargeSegment::from_admitted(AdmittedLegalChargeInput::from_admitted(invalidated).unwrap(),
        segments[3].receipt().clone());
    assert_eq!(usage_charge_schedule(result.charge().context(), &segments,
        rules.registry.rounding(&rules.rounding).unwrap()).unwrap_err().code(), Some("FPLINE-REF-561"));
}
