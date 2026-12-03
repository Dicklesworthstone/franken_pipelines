//! Synthetic exact execution from real immutable LegalFacts and their complete
//! histories. These fixtures do not qualify a real tariff or a billing act.
mod common;
mod records_common;

use common::{digest, energy, interval, scope, time};
use records_common::{Disclosure, disclosure, known, legal_spec, rights, version};
use fpline_claim::*;
use fpline_money::{Ccy, Price};
use fpline_time::{AccountingPeriod, AvailabilityTime, CivilDate, SupportedTime, TimeInterval};
use fpline_units::{BasisRow, ClaimId, Digest, Rational, Registry, RoundingMode, RoundingRule, RuleId, Source, WorldId};
use std::collections::{BTreeMap, BTreeSet};

fn world() -> WorldId { WorldId::parse("sim.w7kq2ma.3e81c0d9").unwrap() }
fn span() -> TimeInterval { interval(0, 31 * 86_400) }
fn basis() -> PropositionBasis {
    PropositionBasis::Regulatory { rule: scope("RULE-BRIDGE"), edition: scope("edition-2026") }
}
fn floor() -> SourceRestrictions { SourceRestrictions { label: Label::public(), rights: rights() } }
fn internal() -> SourceRestrictions {
    SourceRestrictions { label: Label::new([Restriction::Internal]).unwrap(), rights: rights() }
}
fn final_status() -> LegalStatus { LegalStatus::Final { judicial_review_pending: false } }
fn price(n: i128, scale: u8) -> Price {
    Price::new(Ccy::Usd, n, scale, energy(1).kind_and_basis()).unwrap()
}
fn rate_spec(status: LegalStatus, n: i128, scale: u8) -> LegalFactSpec {
    let mut spec = legal_spec(&world(), -1000, status);
    spec.instrument.identity = scope("usage-or-reservation-rate");
    spec.time = fpline_time::LegalTime::new(spec.time.act_time(), span(),
        spec.time.publication_time(), spec.time.record_time());
    spec.payload = LegalPayload::rate(scope("schedule-ft"), scope("component-a"), price(n, scale), None, None).unwrap();
    if status != LegalStatus::EffectiveSubjectToRefund { spec.refund_conditions.clear(); }
    spec
}
fn rate(status: LegalStatus, n: i128, scale: u8) -> LegalFact {
    LegalFact::from_admitted_act(rate_spec(status, n, scale), &Label::public()).unwrap()
}
fn mdq(amount: i128, label: Label) -> LegalFact {
    let mut spec = legal_spec(&world(), -1000, final_status());
    spec.instrument.identity = scope("contract-mdq");
    spec.payload = LegalPayload::quantity(&energy(amount)).unwrap();
    spec.time = fpline_time::LegalTime::new(spec.time.act_time(), span(),
        spec.time.publication_time(), spec.time.record_time());
    spec.refund_conditions.clear(); spec.confidentiality = label;
    LegalFact::from_admitted_act(spec, &Label::public()).unwrap()
}
fn select(fact: LegalFact, sequence: u64, reader: &Disclosure) -> LegalIntervalSelection {
    let history = LegalHistory::from_admitted(vec![version(fact, sequence, -900)]).unwrap();
    match history.project_interval(&world(), span(), &known(50, 1000), &reader.context()).unwrap() {
        Projected::Visible(Ok(selection)) => selection,
        other => panic!("expected selected legal interval: {other:?}"),
    }
}
fn interpretation(selection: &LegalIntervalSelection, role: LegalChargeRole) -> LegalChargeInterpretation {
    let view = selection.segments()[0].view();
    LegalChargeInterpretation {
        fact: view.id(), instrument: view.instrument().identity.clone(),
        instrument_version: view.instrument().version.clone(), role, basis: basis(),
        world: world(), cut: selection.cut().clone(), support: selection.interval(),
        source: digest("source-owner role mapping"), witness: digest("admitted role mapping"),
        admitted_sequence: 7, available_to_decider: AvailabilityTime::at(time(-800)), restrictions: floor(),
    }
}
fn receipt(amount: i128) -> LegalChargeReceipt {
    LegalChargeReceipt {
        receipt: AdmittedReceipt::from_admitted(ClaimId::parse("clm_meter_v1").unwrap(),
            digest("meter source"), world(), known(50,1000), span(), energy(amount)).unwrap(),
        admitted_sequence: 9, available_to_decider: AvailabilityTime::at(time(-700)), restrictions: floor(),
    }
}
fn exposure(selection: &LegalIntervalSelection, support: TimeInterval) -> LegalChargeExposure {
    let view = selection.segments()[0].view();
    LegalChargeExposure {
        exposure: AdmittedLegalExposure::from_admitted(AdmittedExposureRef {
            claim: ClaimId::parse("clm_refund_exposure").unwrap(), source: digest("exposure source"),
            world: world(), cut: selection.cut().clone(), support,
            available: AvailabilityTime::at(time(-600)), admitted_sequence: 10,
        }, BTreeSet::from([view.id()]), view.refund_conditions().clone()).unwrap(),
        restrictions: floor(),
    }
}
fn visible<T: std::fmt::Debug>(result: Projected<Result<T, LegalChargeError>>) -> Result<T, LegalChargeError> {
    match result { Projected::Visible(result) => result, other => panic!("expected visible result: {other:?}") }
}
fn show(calculation: &LegalChargeCalculation, reader: &Disclosure) -> LegalChargeCalculationView {
    visible(calculation.project(&reader.context()).unwrap()).unwrap()
}
fn minor(view: &LegalChargeCalculationView) -> i128 {
    match view.charge().amount() { ChargeAmount::Money(money) => money.minor(), _ => panic!("expected money") }
}

struct Rules {
    registry: Registry,
    rounding: RuleId,
    period: AccountingPeriod,
    reservation_sources: BTreeMap<Digest, SourceRestrictions>,
    usage_sources: BTreeMap<Digest, SourceRestrictions>,
}
impl Rules {
    fn new() -> Self {
        let rounding = RuleId::parse("ROUND-BRIDGE").unwrap();
        let row = energy(1).basis_row().clone();
        let round_source = Source::new("synthetic charge rounding law", digest("rounding law")).unwrap();
        let registry = Registry::new(vec![row.clone()], vec![RoundingRule::new(
            rounding.clone(), RoundingMode::HalfEven, round_source.clone()).unwrap()]).unwrap();
        let period = AccountingPeriod::new(CivilDate::new(1970,1,1).unwrap(),
            CivilDate::new(1970,2,1).unwrap(), RuleId::parse("RULE-BRIDGE").unwrap(), digest("civil accounting calendar")).unwrap();
        let usage_sources = BTreeMap::from([(row.source().digest(), floor()), (round_source.digest(), floor())]);
        let mut reservation_sources = usage_sources.clone(); reservation_sources.insert(period.source_digest(), floor());
        Self { registry, rounding, period, reservation_sources, usage_sources }
    }
    fn reservation(&self, rate: &LegalIntervalSelection, rate_interpretation: &LegalChargeInterpretation,
        mdq: &LegalIntervalSelection, mdq_interpretation: &LegalChargeInterpretation,
        exposures: &BTreeMap<LegalFactId,LegalChargeExposure>, reader: &Disclosure)
        -> Result<Projected<Result<LegalChargeCalculation,LegalChargeError>>,ClaimError> {
        let rules = LegalChargeRules { registry: &self.registry, rounding: &self.rounding,
            source_restrictions: &self.reservation_sources };
        rate.project_reservation_charge(&ReservationChargeRequest {
            rate_interpretation, mdq, mdq_interpretation, exposures, period: &self.period, rules: &rules,
        }, &reader.context())
    }
    fn usage(&self, rate: &LegalIntervalSelection, rate_interpretation: &LegalChargeInterpretation,
        receipt: &LegalChargeReceipt, exposures: &BTreeMap<LegalFactId,LegalChargeExposure>, reader: &Disclosure)
        -> Result<Projected<Result<LegalChargeCalculation,LegalChargeError>>,ClaimError> {
        let rules = LegalChargeRules { registry: &self.registry, rounding: &self.rounding,
            source_restrictions: &self.usage_sources };
        rate.project_usage_charge(&UsageChargeRequest {
            rate_interpretation, receipt, exposures, rules: &rules,
        }, &reader.context())
    }
    fn schedule(&self, rate: &LegalIntervalSelection,
        rate_interpretations: &BTreeMap<LegalFactId,LegalChargeInterpretation>,
        mdq: &LegalIntervalSelection, mdq_interpretations: &BTreeMap<LegalFactId,LegalChargeInterpretation>,
        exposures: &BTreeMap<LegalFactId,LegalChargeExposure>, reader: &Disclosure)
        -> Result<Projected<Result<LegalChargeCalculation,LegalChargeError>>,ClaimError> {
        let rules = LegalChargeRules { registry: &self.registry, rounding: &self.rounding,
            source_restrictions: &self.reservation_sources };
        rate.project_reservation_schedule(&ReservationScheduleRequest {
            rate_interpretations,mdq,mdq_interpretations,exposures,period:&self.period,rules:&rules,
        },&reader.context())
    }
}

#[test]
fn reservation_uses_actual_selected_records_and_original_admission_clocks() {
    let reader = disclosure(&world(), false);
    let rate = select(rate(final_status(),40,2),3,&reader);
    let mdq = select(mdq(500_000,Label::public()),4,&reader);
    let ri = interpretation(&rate,LegalChargeRole::ReservationRatePerCivilDay);
    let mi = interpretation(&mdq,LegalChargeRole::MdqPerCivilDay);
    let rules = Rules::new();
    let result = visible(rules.reservation(&rate,&ri,&mdq,&mi,&BTreeMap::new(),&reader).unwrap()).unwrap();
    assert_eq!(format!("{result:?}"), "LegalChargeCalculation { .. }");
    let view = show(&result,&reader);
    assert_eq!(minor(&view),620_000_000);
    assert_eq!(view.charge().exact(),Rational::from_integer(6_200_000));
    assert_eq!(view.charge().inputs()[0].spec().source,rate.segments()[0].view().id().digest());
    assert_eq!(view.charge().inputs()[0].spec().admitted_sequence,3);
    assert_eq!(view.charge().inputs()[1].spec().admitted_sequence,4);
    assert_eq!(view.selections()[0].sources()[0].available_to_decider(),AvailabilityTime::at(time(-900)));
    assert_eq!(view.interpretations()[0].admitted_sequence,7);
    assert_eq!(view.charge().restrictions(),&BTreeSet::from([scope("ordinary-condition")]));
    assert!(view.charge().measurement().is_none());
    assert_eq!(view.charge().check_earned_revenue(),Ok(()));
}

#[test]
fn identifier_and_log_grants_cannot_execute_or_read_cached_typed_charges() {
    let licensed = SourceRights { source: digest("charge-form-source"), terms: digest("charge-form-terms") };
    let reader_for = |form| {
        let mut reader = disclosure(&world(), false);
        let grant = RightsGrant {
            id: scope("charge-form-grant"), source: licensed, world: world(),
            recipients: BTreeSet::from([reader.viewer.recipient().clone()]),
            purposes: BTreeSet::from([reader.viewer.purpose().clone()]),
            venues: BTreeSet::from([reader.usage.venue.clone()]),
            forms: BTreeSet::from([form]), fields: BTreeSet::new(),
            byte_objects: BTreeSet::new(), reconstruction_inputs: BTreeSet::new(),
            required_conditions: BTreeSet::new(), validity: interval(0, 2000),
        };
        reader.policy = DisclosurePolicy::new(2, vec![(world(), Label::public())], vec![], vec![grant]).unwrap();
        reader.usage.form = form;
        reader.usage.sources.insert(licensed, SourceUse::default());
        reader
    };
    let typed = reader_for(DisclosureForm::TypedValue);
    let mut spec = rate_spec(final_status(), 40, 2);
    spec.rights = RightsManifest::new([licensed]).unwrap();
    let rate = select(LegalFact::from_admitted_act(spec, &Label::public()).unwrap(), 3, &typed);
    let mdq = select(mdq(500_000, Label::public()), 4, &typed);
    let ri = interpretation(&rate, LegalChargeRole::ReservationRatePerCivilDay);
    let mi = interpretation(&mdq, LegalChargeRole::MdqPerCivilDay);
    let ui = interpretation(&rate, LegalChargeRole::UsageRate);
    let receipt = receipt(14_880_000);
    let rules = Rules::new();
    let exposures = BTreeMap::new();
    let rate_map = BTreeMap::from([(ri.fact, ri.clone())]);
    let mdq_map = BTreeMap::from([(mi.fact, mi.clone())]);
    let cached = visible(rules.reservation(&rate, &ri, &mdq, &mi, &exposures, &typed).unwrap()).unwrap();
    assert_eq!(minor(&show(&cached, &typed)), 620_000_000);

    for form in [DisclosureForm::Identifier, DisclosureForm::Log] {
        let reader = reader_for(form);
        // Each owning path returns 344 before domain execution even though the
        // supplied grant authorizes the caller's narrower declared form.
        for result in [
            rules.reservation(&rate, &ri, &mdq, &mi, &exposures, &reader),
            rules.usage(&rate, &ui, &receipt, &exposures, &reader),
            rules.schedule(&rate, &rate_map, &mdq, &mdq_map, &exposures, &reader),
        ] {
            assert_eq!(visible(result.unwrap()).unwrap_err().refusal_code(), Some(344));
        }
        assert_eq!(visible(cached.project(&reader.context()).unwrap()).unwrap_err().refusal_code(), Some(344));
        let mut invalid = ri.clone();
        invalid.witness = Digest::parse_hex(&"0".repeat(64)).unwrap();
        assert_eq!(visible(rules.reservation(&rate, &invalid, &mdq, &mi, &exposures, &reader)
            .unwrap()).unwrap_err().refusal_code(), Some(344));
    }
}

#[test]
fn usage_retains_refund_exposure_and_actual_receipt_vintage() {
    let reader = disclosure(&world(),false);
    let rate = select(rate(LegalStatus::EffectiveSubjectToRefund,100,4),3,&reader);
    let ri = interpretation(&rate,LegalChargeRole::UsageRate);
    let exposures = BTreeMap::from([(ri.fact,exposure(&rate,span()))]);
    let rules = Rules::new();
    let v1 = receipt(14_880_000);
    let mut v2 = receipt(14_828_102);
    v2.receipt = AdmittedReceipt::from_admitted(ClaimId::parse("clm_meter_v2").unwrap(),
        digest("corrected meter source"),world(),known(50,1000),span(),energy(14_828_102)).unwrap();
    let a = show(&visible(rules.usage(&rate,&ri,&v1,&exposures,&reader).unwrap()).unwrap(),&reader);
    let b = show(&visible(rules.usage(&rate,&ri,&v2,&exposures,&reader).unwrap()).unwrap(),&reader);
    assert_eq!(minor(&a),14_880_000); assert_eq!(minor(&b),14_828_102);
    assert_eq!(b.charge().measurement().unwrap().claim(),v2.receipt.claim());
    assert_eq!(b.receipt().unwrap().admitted_sequence,9);
    assert_eq!(b.charge().refund_conditions(),&BTreeSet::from([RefundCondition {
        condition: scope("refund-condition"), exposure: ClaimId::parse("clm_refund_exposure").unwrap(),
    }]));
    assert_eq!(b.charge().check_earned_revenue(),Ok(()));
    assert_ne!(a.fingerprint(),b.fingerprint());
}

#[test]
fn an_exposure_covering_only_the_first_instant_cannot_price_the_period() {
    let reader = disclosure(&world(),false);
    let rate = select(rate(LegalStatus::EffectiveSubjectToRefund,1,2),3,&reader);
    let ri = interpretation(&rate,LegalChargeRole::UsageRate);
    let rules = Rules::new();
    for support in [interval(0,1),interval(0,span().end().unix_seconds()-1)] {
        let exposures = BTreeMap::from([(ri.fact,exposure(&rate,support))]);
        let error = visible(rules.usage(&rate,&ri,&receipt(100),&exposures,&reader).unwrap()).unwrap_err();
        assert_eq!(error.refusal_code(),Some(222));
    }
    assert_eq!(visible(rules.usage(&rate,&ri,&receipt(100),&BTreeMap::new(),&reader).unwrap())
        .unwrap_err().refusal_code(),Some(222));
}

#[test]
fn actual_rate_role_fact_instrument_and_mapping_eligibility_are_bound() {
    let reader = disclosure(&world(),false);
    let rate = select(rate(final_status(),1,2),3,&reader);
    let good = interpretation(&rate,LegalChargeRole::UsageRate);
    let rules = Rules::new();
    let other = select(mdq(1,Label::public()),4,&reader).segments()[0].view().id();
    let mut cases = Vec::new();
    let mut bad = good.clone(); bad.role = LegalChargeRole::ReservationRatePerCivilDay; cases.push(bad);
    let mut bad = good.clone(); bad.fact = other; cases.push(bad);
    let mut bad = good.clone(); bad.instrument_version = scope("another-version"); cases.push(bad);
    let mut bad = good.clone(); bad.cut = known(49,1000); cases.push(bad);
    let mut bad = good.clone(); bad.admitted_sequence = 51; cases.push(bad);
    let mut bad = good.clone(); bad.support = interval(0,1); cases.push(bad);
    let mut bad = good.clone(); bad.available_to_decider = AvailabilityTime::Unknown; cases.push(bad);
    let mut bad = good.clone(); bad.available_to_decider = AvailabilityTime::Supported(
        SupportedTime::new(time(999),time(1001)).unwrap()); cases.push(bad);
    for bad in cases {
        assert_eq!(visible(rules.usage(&rate,&bad,&receipt(100),&BTreeMap::new(),&reader).unwrap())
            .unwrap_err().refusal_code(),Some(222));
    }
    let mut zero = good; zero.witness = Digest::from_bytes([0;32]);
    assert!(visible(rules.usage(&rate,&zero,&receipt(100),&BTreeMap::new(),&reader).unwrap()).is_err());
}

#[test]
fn receipt_admission_and_total_support_cannot_be_relabelled() {
    let reader = disclosure(&world(),false);
    let rate = select(rate(final_status(),1,2),3,&reader);
    let ri = interpretation(&rate,LegalChargeRole::UsageRate);
    let rules = Rules::new();
    for (sequence,available) in [(51,AvailabilityTime::at(time(-700))),
        (9,AvailabilityTime::Unknown),(9,AvailabilityTime::at(time(1001)))] {
        let mut bad = receipt(100); bad.admitted_sequence = sequence; bad.available_to_decider = available;
        assert_eq!(visible(rules.usage(&rate,&ri,&bad,&BTreeMap::new(),&reader).unwrap())
            .unwrap_err().refusal_code(),Some(222));
    }
    for (cut,support) in [(known(49,1000),span()),(known(50,1000),interval(0,1))] {
        let mut bad = receipt(100);
        bad.receipt = AdmittedReceipt::from_admitted(ClaimId::parse("clm_receipt").unwrap(),
            digest("receipt"),world(),cut,support,energy(100)).unwrap();
        assert!(visible(rules.usage(&rate,&ri,&bad,&BTreeMap::new(),&reader).unwrap()).is_err());
    }
}

#[test]
fn a_changing_rate_is_not_extended_from_its_first_segment() {
    let reader = disclosure(&world(),false);
    let mut next = rate_spec(final_status(),2,2);
    next.instrument.version = scope("changed-rate");
    next.time = fpline_time::LegalTime::new(next.time.act_time(),interval(10*86_400,span().end().unix_seconds()),
        next.time.publication_time(),next.time.record_time());
    // A separate root with a non-overlapping effective span is a legitimate
    // complete history without inventing a status-automaton self-transition.
    let mut first_spec = rate_spec(final_status(),1,2);
    first_spec.time = fpline_time::LegalTime::new(first_spec.time.act_time(),interval(0,10*86_400),
        first_spec.time.publication_time(),first_spec.time.record_time());
    let a = LegalFact::from_admitted_act(first_spec,&Label::public()).unwrap();
    let b = LegalFact::from_admitted_act(next,&Label::public()).unwrap();
    let history = LegalHistory::from_admitted(vec![version(a,3,-900),version(b,4,-900)]).unwrap();
    let selected = match history.project_interval(&world(),span(),&known(50,1000),&reader.context()).unwrap() {
        Projected::Visible(Ok(selection)) => selection, other => panic!("expected timeline: {other:?}"),
    };
    assert_eq!(selected.segments().len(),2);
    let ri = interpretation(&selected,LegalChargeRole::UsageRate);
    assert_eq!(visible(Rules::new().usage(&selected,&ri,&receipt(100),&BTreeMap::new(),&reader).unwrap())
        .unwrap_err().refusal_code(),Some(222));
}

#[test]
fn full_basis_rows_are_checked_instead_of_matching_only_the_basis_name() {
    let reader = disclosure(&world(),false);
    let rate = select(rate(final_status(),40,2),3,&reader);
    let mdq = select(mdq(500_000,Label::public()),4,&reader);
    let ri = interpretation(&rate,LegalChargeRole::ReservationRatePerCivilDay);
    let mi = interpretation(&mdq,LegalChargeRole::MdqPerCivilDay);
    let mut rules = Rules::new();
    let original = energy(1).basis_row().clone();
    let changed = BasisRow::new(original.id().clone(),original.unit(),original.definition().clone(),
        Source::new("different basis source",digest("different basis source")).unwrap()).unwrap();
    rules.registry = Registry::new(vec![changed],vec![rules.registry.rounding(&rules.rounding).unwrap().clone()]).unwrap();
    assert_eq!(visible(rules.reservation(&rate,&ri,&mdq,&mi,&BTreeMap::new(),&reader).unwrap())
        .unwrap_err().refusal_code(),Some(182));
    let usage = interpretation(&rate,LegalChargeRole::UsageRate);
    assert_eq!(visible(rules.usage(&rate,&usage,&receipt(100),&BTreeMap::new(),&reader).unwrap())
        .unwrap_err().refusal_code(),Some(182));
}

#[test]
fn exact_daily_charge_is_rounded_only_after_all_civil_days() {
    let reader = disclosure(&world(),false);
    let rate = select(rate(final_status(),5,3),3,&reader);
    let mdq = select(mdq(1,Label::public()),4,&reader);
    let ri = interpretation(&rate,LegalChargeRole::ReservationRatePerCivilDay);
    let mi = interpretation(&mdq,LegalChargeRole::MdqPerCivilDay);
    let result = visible(Rules::new().reservation(&rate,&ri,&mdq,&mi,&BTreeMap::new(),&reader).unwrap()).unwrap();
    let view = show(&result,&reader);
    assert_eq!(view.charge().exact(),Rational::new(31,200).unwrap());
    assert_eq!(minor(&view),16);
}

fn grant(reader: &mut Disclosure, sources: &[SourceRights]) {
    for source in sources { reader.usage.sources.insert(*source,SourceUse::default()); }
    reader.policy = DisclosurePolicy::new(2,vec![(world(),Label::public())],vec![],sources.iter().enumerate().map(|(i,source)| RightsGrant {
        id: scope(&format!("charge-source-grant-{i}")), source: *source, world: world(),
        recipients: BTreeSet::from([reader.viewer.recipient().clone()]),
        purposes: BTreeSet::from([reader.viewer.purpose().clone()]), venues: BTreeSet::from([reader.usage.venue.clone()]),
        forms: BTreeSet::from([DisclosureForm::TypedValue]), fields:BTreeSet::new(),byte_objects:BTreeSet::new(),
        reconstruction_inputs:BTreeSet::new(),required_conditions:BTreeSet::new(),validity:interval(0,2000),
    }).collect()).unwrap();
}
fn licensed(text: &str) -> SourceRights {
    SourceRights { source:digest(text),terms:digest(&format!("{text} terms")) }
}
fn with_right(source: SourceRights) -> SourceRestrictions {
    SourceRestrictions { label:Label::public(),rights:RightsManifest::new([source]).unwrap() }
}

#[test]
fn cached_selection_rechecks_rights_before_diagnosing_an_invalid_role() {
    let source = licensed("legal rate source");
    let mut spec = rate_spec(final_status(),1,2); spec.rights = RightsManifest::new([source]).unwrap();
    let mut reader = disclosure(&world(),false); grant(&mut reader,&[source]);
    let rate = select(LegalFact::from_admitted_act(spec,&Label::public()).unwrap(),3,&reader);
    let mut wrong = interpretation(&rate,LegalChargeRole::UsageRate); wrong.role = LegalChargeRole::MdqPerCivilDay;
    let revoked = disclosure(&world(),false);
    assert!(matches!(Rules::new().usage(&rate,&wrong,&receipt(100),&BTreeMap::new(),&revoked),
        Err(ClaimError::Refused(Refusal { code: RefusalCode::GrantConditionsExceeded, .. }))));
}

#[test]
fn a_cached_calculation_retains_each_material_restriction_floor() {
    let mut reader = disclosure(&world(),false);
    let rate = select(rate(LegalStatus::EffectiveSubjectToRefund,1,2),3,&reader);
    let sources = [licensed("role map"),licensed("measurement"),licensed("exposure"),licensed("rounding provenance")];
    let mut ri = interpretation(&rate,LegalChargeRole::UsageRate); ri.restrictions = with_right(sources[0]);
    let mut measured = receipt(100); measured.restrictions = with_right(sources[1]);
    let mut exp = exposure(&rate,span()); exp.restrictions = with_right(sources[2]);
    let exposures = BTreeMap::from([(ri.fact,exp)]);
    let mut rules = Rules::new();
    rules.usage_sources.insert(digest("rounding law"),with_right(sources[3]));
    grant(&mut reader,&sources);
    let calculation = visible(rules.usage(&rate,&ri,&measured,&exposures,&reader).unwrap()).unwrap();
    assert_eq!(minor(&show(&calculation,&reader)),100);
    for missing in 0..sources.len() {
        let mut reduced = disclosure(&world(),false);
        let remaining: Vec<_> = sources.iter().enumerate().filter(|(i,_)| *i != missing).map(|(_,s)| *s).collect();
        grant(&mut reduced,&remaining);
        assert!(matches!(calculation.project(&reduced.context()),
            Err(ClaimError::Refused(Refusal { code:RefusalCode::GrantConditionsExceeded,.. }))));
    }
}

#[test]
fn hidden_mdq_and_exposure_suppress_value_and_semantic_diagnostics() {
    let authorized = disclosure(&world(),true);
    let outsider = disclosure(&world(),false);
    let rate = select(rate(final_status(),40,2),3,&authorized);
    let mdq = select(mdq(500_000,internal().label),4,&authorized);
    let ri = interpretation(&rate,LegalChargeRole::ReservationRatePerCivilDay);
    let mut mi = interpretation(&mdq,LegalChargeRole::MdqPerCivilDay); mi.role = LegalChargeRole::UsageRate;
    assert!(matches!(Rules::new().reservation(&rate,&ri,&mdq,&mi,&BTreeMap::new(),&outsider).unwrap(),Projected::NotFound));
    let usage = interpretation(&rate,LegalChargeRole::UsageRate);
    let mut exp = exposure(&rate,interval(0,1)); exp.restrictions = internal();
    let exposures = BTreeMap::from([(usage.fact,exp)]);
    assert!(matches!(Rules::new().usage(&rate,&usage,&receipt(100),&exposures,&outsider).unwrap(),Projected::NotFound));
    assert_eq!(visible(Rules::new().usage(&rate,&usage,&receipt(100),&exposures,&authorized).unwrap())
        .unwrap_err().refusal_code(),Some(222));
}

#[test]
fn consumed_calculation_sources_are_explicit_and_rounding_must_be_registered_and_sourced() {
    let reader = disclosure(&world(),false);
    let rate = select(rate(final_status(),1,2),3,&reader);
    let ri = interpretation(&rate,LegalChargeRole::UsageRate);
    let mut rules = Rules::new(); rules.usage_sources.clear();
    assert!(visible(rules.usage(&rate,&ri,&receipt(100),&BTreeMap::new(),&reader).unwrap()).is_err());
    let mut rules = Rules::new(); rules.usage_sources.insert(digest("unused source"),floor());
    assert!(visible(rules.usage(&rate,&ri,&receipt(100),&BTreeMap::new(),&reader).unwrap()).is_err());
    let mut rules = Rules::new(); rules.rounding = RuleId::parse("ROUND-UNREGISTERED").unwrap();
    assert!(visible(rules.usage(&rate,&ri,&receipt(100),&BTreeMap::new(),&reader).unwrap()).is_err());
    let mut rules = Rules::new();
    rules.registry = Registry::new(vec![energy(1).basis_row().clone()],vec![RoundingRule::new(
        rules.rounding.clone(),RoundingMode::HalfEven,Source::new("unsourced law",Digest::from_bytes([0;32])).unwrap()).unwrap()]).unwrap();
    assert!(visible(rules.usage(&rate,&ri,&receipt(100),&BTreeMap::new(),&reader).unwrap()).is_err());
}

#[test]
fn review_and_remand_stay_distinct_from_earned_revenue_and_vacatur() {
    let reader = disclosure(&world(),false);
    let reviewed = select(rate(LegalStatus::Final { judicial_review_pending:true },1,2),3,&reader);
    let ri = interpretation(&reviewed,LegalChargeRole::UsageRate);
    let rules = Rules::new();
    let calculated = visible(rules.usage(&reviewed,&ri,&receipt(100),&BTreeMap::new(),&reader).unwrap()).unwrap();
    assert_eq!(show(&calculated,&reader).charge().check_earned_revenue().unwrap_err().code(),Some("FPLINE-REF-222"));
    for status in [LegalStatus::VacatedOrRemanded { vacatur:false },LegalStatus::VacatedOrRemanded { vacatur:true }] {
        let selection = select(rate(status,1,2),3,&reader);
        let interpretation = interpretation(&selection,LegalChargeRole::UsageRate);
        assert_eq!(visible(rules.usage(&selection,&interpretation,&receipt(100),&BTreeMap::new(),&reader).unwrap())
            .unwrap_err().refusal_code(),Some(222));
        let exposures = BTreeMap::from([(interpretation.fact,exposure(&selection,span()))]);
        let result = visible(rules.usage(&selection,&interpretation,&receipt(100),&exposures,&reader).unwrap());
        if status.operative() { assert!(result.is_ok()); }
        else { assert_eq!(result.unwrap_err().refusal_code(),Some(222)); }
    }
}

#[test]
fn output_projection_keeps_public_naming_closed() {
    let reader = disclosure(&world(),false);
    let rate = select(rate(final_status(),1,2),3,&reader);
    let ri = interpretation(&rate,LegalChargeRole::UsageRate);
    let calculation = visible(Rules::new().usage(&rate,&ri,&receipt(100),&BTreeMap::new(),&reader).unwrap()).unwrap();
    let mut public = disclosure(&world(),false);
    public.usage.venue = DisclosureVenue::Public(scope("publication"));
    assert_eq!(visible(calculation.project(&public.context()).unwrap()).unwrap_err().refusal_code(),Some(346));
    assert_eq!(visible(Rules::new().usage(&rate,&ri,&receipt(100),&BTreeMap::new(),&public).unwrap())
        .unwrap_err().refusal_code(),Some(346));
}

#[test]
fn fingerprint_binds_interpretation_and_receipt_identity_even_when_amount_is_equal() {
    let reader = disclosure(&world(),false);
    let rate = select(rate(final_status(),1,2),3,&reader);
    let ri = interpretation(&rate,LegalChargeRole::UsageRate);
    let rules = Rules::new();
    let calculate = |interpretation: &LegalChargeInterpretation, receipt: &LegalChargeReceipt| {
        show(&visible(rules.usage(&rate,interpretation,receipt,&BTreeMap::new(),&reader).unwrap()).unwrap(),&reader)
    };
    let baseline = calculate(&ri,&receipt(100));
    assert_eq!(baseline.fingerprint(),calculate(&ri,&receipt(100)).fingerprint());
    let mut changed_interpretation = ri.clone(); changed_interpretation.witness = digest("another admitted mapping");
    assert_ne!(baseline.fingerprint(),calculate(&changed_interpretation,&receipt(100)).fingerprint());
    let mut changed_receipt = receipt(100);
    changed_receipt.receipt = AdmittedReceipt::from_admitted(ClaimId::parse("clm_distinct_receipt").unwrap(),
        changed_receipt.receipt.source(),world(),known(50,1000),span(),energy(100)).unwrap();
    let changed = calculate(&ri,&changed_receipt);
    assert_eq!(minor(&baseline),minor(&changed)); assert_ne!(baseline.fingerprint(),changed.fingerprint());
}

#[test]
fn consumed_ancestor_admissions_survive_and_later_invalidation_cannot_reprice_an_old_cut() {
    let reader = disclosure(&world(),false);
    let original = rate(final_status(),1,2);
    let mut corrected = rate_spec(final_status(),2,2);
    corrected.instrument.version = scope("correction-v2");
    corrected.act = RecordedIssuerAct::from_admitted(IssuerAct {
        actor:scope("synthetic-regulator"),role:scope("tariff-officer"),world:world(),at:time(-500),
        receipt:digest("correction act"),origin:IssuerActOrigin::Simulated,
    },SupportedTime::at(time(-500))).unwrap();
    corrected.time = fpline_time::LegalTime::new(corrected.act.time(),span(),AvailabilityTime::at(time(-499)),
        fpline_time::TimeEvidence::new(fpline_time::TimeSource::Filing,time(-499),Some(0)).unwrap());
    let latest = LegalFact::supersede(&original,corrected,LegalChange::Correction,BTreeSet::new(),&Label::public()).unwrap();
    let mut predecessor = version(original.clone(),3,-900);
    predecessor.witness.invalidated_at_sequence = Some(51);
    let history = LegalHistory::from_admitted(vec![predecessor,version(latest.clone(),4,-400)]).unwrap();
    let selection = match history.project_interval(&world(),span(),&known(50,1000),&reader.context()).unwrap() {
        Projected::Visible(Ok(selection)) => selection, other => panic!("expected old cut: {other:?}"),
    };
    assert_eq!(selection.sources().iter().map(|s| (s.fact(),s.admitted_sequence(),s.available_to_decider()))
        .collect::<Vec<_>>(),vec![(original.id(),3,AvailabilityTime::at(time(-900))),
            (latest.id(),4,AvailabilityTime::at(time(-400)))]);
    let interpretation = interpretation(&selection,LegalChargeRole::UsageRate);
    let calculation = visible(Rules::new().usage(&selection,&interpretation,&receipt(100),&BTreeMap::new(),&reader).unwrap()).unwrap();
    assert_eq!(minor(&show(&calculation,&reader)),200);
    match history.project_interval(&world(),span(),&known(51,1000),&reader.context()).unwrap() {
        Projected::Visible(Err(error)) => { assert_eq!(error.refusal_code(),Some(561)); assert_eq!(error.exit_code(),6); }
        other => panic!("invalidated consumed ancestor should refuse: {other:?}"),
    }
    assert_eq!(show(&calculation,&reader).charge().context().known(),&known(50,1000));
}

fn in_span(mut spec: LegalFactSpec, span: TimeInterval) -> LegalFactSpec {
    spec.time = fpline_time::LegalTime::new(spec.time.act_time(),span,
        spec.time.publication_time(),spec.time.record_time());
    spec
}
fn rate_part(from: i64, to: i64, amount: i128, scale: u8, status: LegalStatus) -> LegalFactSpec {
    in_span(rate_spec(status,amount,scale),interval(from,to))
}
fn mdq_part(from: i64, to: i64, amount: i128) -> LegalFactSpec {
    let mut spec = legal_spec(&world(),-1000,final_status());
    spec.instrument.identity = scope("contract-mdq");
    spec.payload = LegalPayload::quantity(&energy(amount)).unwrap();
    spec.refund_conditions.clear();
    in_span(spec,interval(from,to))
}
fn timeline(specs: Vec<LegalFactSpec>, requested: TimeInterval, cut: QueryCut, reader: &Disclosure) -> LegalIntervalSelection {
    let versions = specs.into_iter().enumerate().map(|(i,spec)| {
        let fact = LegalFact::from_admitted_act(spec,&Label::public()).unwrap();
        version(fact,3+i as u64,-900+i as i64)
    }).collect();
    let history = LegalHistory::from_admitted(versions).unwrap();
    match history.project_interval(&world(),requested,&cut,&reader.context()).unwrap() {
        Projected::Visible(Ok(selection)) => selection, other => panic!("expected timeline: {other:?}"),
    }
}
fn interpretations(selection: &LegalIntervalSelection, role: LegalChargeRole) -> BTreeMap<LegalFactId,LegalChargeInterpretation> {
    selection.segments().iter().map(|segment| {
        let view = segment.view();
        let mut admission = interpretation(selection,role);
        admission.fact = view.id(); admission.instrument = view.instrument().identity.clone();
        admission.instrument_version = view.instrument().version.clone(); admission.support = segment.interval();
        (view.id(),admission)
    }).collect()
}

#[test]
fn schedule_merges_independently_changing_rates_and_contractual_mdq() {
    let reader = disclosure(&world(),false);
    let day = 86_400;
    let rate = timeline(vec![rate_part(0,10*day,40,2,final_status()),rate_part(10*day,31*day,50,2,final_status())],
        span(),known(50,1000),&reader);
    let mdq = timeline(vec![mdq_part(0,20*day,500_000),mdq_part(20*day,31*day,600_000)],
        span(),known(50,1000),&reader);
    let ri = interpretations(&rate,LegalChargeRole::ReservationRatePerCivilDay);
    let mi = interpretations(&mdq,LegalChargeRole::MdqPerCivilDay);
    let calculation = visible(Rules::new().schedule(&rate,&ri,&mdq,&mi,&BTreeMap::new(),&reader).unwrap()).unwrap();
    let view = show(&calculation,&reader);
    assert_eq!(minor(&view),780_000_000);
    assert_eq!(view.charge().exact(),Rational::from_integer(7_800_000));
    let segments = view.charge().reservation_segments();
    assert_eq!(segments.iter().map(|segment| segment.interval()).collect::<Vec<_>>(),
        vec![interval(0,10*day),interval(10*day,20*day),interval(20*day,31*day)]);
    assert_eq!(segments[0].mdq().spec(),segments[1].mdq().spec());
    assert_eq!(segments[1].rate().spec(),segments[2].rate().spec());
    assert_eq!(segments[1].rate().spec().time.effective(),interval(10*day,31*day));
    assert_eq!(segments[1].rate().spec().admitted_sequence,4);
    assert_eq!(view.selections()[1].sources()[0].available_to_decider(),AvailabilityTime::at(time(-900)));
    assert_eq!(view.interpretations().len(),4);
    assert!(view.charge().measurement().is_none());
}

#[test]
fn schedule_rounds_the_entire_exact_total_instead_of_each_legal_segment() {
    let reader = disclosure(&world(),false);
    let day = 86_400;
    let rate = timeline(vec![rate_part(0,day,5,3,final_status()),rate_part(day,31*day,5,3,final_status())],
        span(),known(50,1000),&reader);
    let mdq = select(mdq(1,Label::public()),4,&reader);
    let ri = interpretations(&rate,LegalChargeRole::ReservationRatePerCivilDay);
    let mi = interpretations(&mdq,LegalChargeRole::MdqPerCivilDay);
    let view = show(&visible(Rules::new().schedule(&rate,&ri,&mdq,&mi,&BTreeMap::new(),&reader).unwrap()).unwrap(),&reader);
    assert_eq!(view.charge().exact(),Rational::new(31,200).unwrap());
    assert_eq!(minor(&view),16);
    // Rounding each legal segment would yield 0 + 15 cents instead.
    assert_ne!(minor(&view),15);
}

#[test]
fn schedule_requires_the_exact_per_fact_interpretation_maps() {
    let reader = disclosure(&world(),false);
    let rate = timeline(vec![rate_part(0,86_400,40,2,final_status()),rate_part(86_400,31*86_400,50,2,final_status())],
        span(),known(50,1000),&reader);
    let mdq = select(mdq(500_000,Label::public()),4,&reader);
    let good = interpretations(&rate,LegalChargeRole::ReservationRatePerCivilDay);
    let mi = interpretations(&mdq,LegalChargeRole::MdqPerCivilDay);
    let rules = Rules::new();
    let mut missing = good.clone(); missing.pop_first();
    for bad in [BTreeMap::new(),missing] {
        assert_eq!(visible(rules.schedule(&rate,&bad,&mdq,&mi,&BTreeMap::new(),&reader).unwrap())
            .unwrap_err().refusal_code(),Some(222));
    }
    let mut substituted = good.clone();
    substituted.values_mut().next().unwrap().fact = mdq.segments()[0].view().id();
    assert_eq!(visible(rules.schedule(&rate,&substituted,&mdq,&mi,&BTreeMap::new(),&reader).unwrap())
        .unwrap_err().refusal_code(),Some(222));
    let mut extra = good.clone();
    let mut hidden = good.values().next().unwrap().clone(); hidden.restrictions = internal();
    extra.insert(mdq.segments()[0].view().id(),hidden);
    assert!(matches!(rules.schedule(&rate,&extra,&mdq,&mi,&BTreeMap::new(),&reader).unwrap(),Projected::NotFound));
    let authorized = disclosure(&world(),true);
    assert_eq!(visible(rules.schedule(&rate,&extra,&mdq,&mi,&BTreeMap::new(),&authorized).unwrap())
        .unwrap_err().refusal_code(),Some(222));
}

#[test]
fn schedule_checks_original_selected_support_before_intersecting_other_determinants() {
    let reader = disclosure(&world(),false);
    let rate = select(rate(LegalStatus::EffectiveSubjectToRefund,40,2),3,&reader);
    let mdq = timeline(vec![mdq_part(0,10*86_400,500_000),mdq_part(10*86_400,31*86_400,600_000)],
        span(),known(50,1000),&reader);
    let ri = interpretations(&rate,LegalChargeRole::ReservationRatePerCivilDay);
    let mi = interpretations(&mdq,LegalChargeRole::MdqPerCivilDay);
    let fact = rate.segments()[0].view().id();
    let short = BTreeMap::from([(fact,exposure(&rate,interval(0,10*86_400)))]);
    let full = BTreeMap::from([(fact,exposure(&rate,span()))]);
    let rules = Rules::new();
    assert_eq!(visible(rules.schedule(&rate,&ri,&mdq,&mi,&short,&reader).unwrap())
        .unwrap_err().refusal_code(),Some(222));
    let mut short_interpretation = ri.clone();
    short_interpretation.values_mut().next().unwrap().support = interval(0,10*86_400);
    assert_eq!(visible(rules.schedule(&rate,&short_interpretation,&mdq,&mi,&full,&reader).unwrap())
        .unwrap_err().refusal_code(),Some(222));
    let view = show(&visible(rules.schedule(&rate,&ri,&mdq,&mi,&full,&reader).unwrap()).unwrap(),&reader);
    assert_eq!(view.charge().reservation_segments()[0].rate().spec(),view.charge().reservation_segments()[1].rate().spec());
    assert_eq!(view.charge().refund_conditions().len(),1);
}

#[test]
fn schedule_accepts_segment_scoped_exposure_and_retains_it_for_the_total() {
    let reader = disclosure(&world(),false);
    let day = 86_400;
    let rate = timeline(vec![rate_part(0,10*day,40,2,LegalStatus::EffectiveSubjectToRefund),
        rate_part(10*day,31*day,50,2,final_status())],span(),known(50,1000),&reader);
    let mdq = select(mdq(500_000,Label::public()),4,&reader);
    let ri = interpretations(&rate,LegalChargeRole::ReservationRatePerCivilDay);
    let mi = interpretations(&mdq,LegalChargeRole::MdqPerCivilDay);
    let exposures = BTreeMap::from([(rate.segments()[0].view().id(),exposure(&rate,interval(0,10*day)))]);
    let view = show(&visible(Rules::new().schedule(&rate,&ri,&mdq,&mi,&exposures,&reader).unwrap()).unwrap(),&reader);
    assert_eq!(minor(&view),725_000_000);
    assert_eq!(view.charge().refund_conditions().len(),1);
    assert_eq!(view.charge().check_earned_revenue(),Ok(()));
    assert_eq!(view.charge().reservation_segments()[0].rate().spec().witness.status,LegalStatus::EffectiveSubjectToRefund);
    assert_eq!(view.charge().reservation_segments()[1].rate().spec().witness.status,final_status());
}

#[test]
fn schedule_cannot_mix_original_cuts_effective_periods_or_intraday_rate_changes() {
    let reader = disclosure(&world(),false);
    let rate = select(rate(final_status(),40,2),3,&reader);
    let ri = interpretations(&rate,LegalChargeRole::ReservationRatePerCivilDay);
    let rules = Rules::new();
    for (period,cut) in [(span(),known(49,1000)),(interval(0,30*86_400),known(50,1000))] {
        let mdq = timeline(vec![mdq_part(0,31*86_400,500_000)],period,cut,&reader);
        let mi = interpretations(&mdq,LegalChargeRole::MdqPerCivilDay);
        assert_eq!(visible(rules.schedule(&rate,&ri,&mdq,&mi,&BTreeMap::new(),&reader).unwrap())
            .unwrap_err().refusal_code(),Some(222));
    }
    let at = 10*86_400+3600;
    let rate = timeline(vec![rate_part(0,at,40,2,final_status()),rate_part(at,31*86_400,50,2,final_status())],
        span(),known(50,1000),&reader);
    let mdq = select(mdq(500_000,Label::public()),4,&reader);
    let ri = interpretations(&rate,LegalChargeRole::ReservationRatePerCivilDay);
    let mi = interpretations(&mdq,LegalChargeRole::MdqPerCivilDay);
    let error = visible(rules.schedule(&rate,&ri,&mdq,&mi,&BTreeMap::new(),&reader).unwrap()).unwrap_err();
    assert!(matches!(error,LegalChargeError::Charge(ChargeError::InputMismatch(_))));
}

#[test]
fn schedule_preserves_noninitial_source_rights_through_cached_projection() {
    let source = licensed("second-period rate source");
    let mut reader = disclosure(&world(),false); grant(&mut reader,&[source]);
    let first = rate_part(0,10*86_400,40,2,final_status());
    let mut second = rate_part(10*86_400,31*86_400,50,2,final_status());
    second.rights = RightsManifest::new([source]).unwrap();
    let rate = timeline(vec![first,second],span(),known(50,1000),&reader);
    let mdq = select(mdq(500_000,Label::public()),4,&reader);
    let ri = interpretations(&rate,LegalChargeRole::ReservationRatePerCivilDay);
    let mi = interpretations(&mdq,LegalChargeRole::MdqPerCivilDay);
    let rules = Rules::new();
    let calculation = visible(rules.schedule(&rate,&ri,&mdq,&mi,&BTreeMap::new(),&reader).unwrap()).unwrap();
    assert_eq!(minor(&show(&calculation,&reader)),725_000_000);
    let revoked = disclosure(&world(),false);
    assert!(matches!(calculation.project(&revoked.context()),
        Err(ClaimError::Refused(Refusal { code:RefusalCode::GrantConditionsExceeded,.. }))));
    assert!(matches!(rules.schedule(&rate,&BTreeMap::new(),&mdq,&mi,&BTreeMap::new(),&revoked),
        Err(ClaimError::Refused(Refusal { code:RefusalCode::GrantConditionsExceeded,.. }))));
}

#[test]
fn schedule_fingerprint_binds_partitions_even_when_total_is_equal_and_map_insertion_order_is_irrelevant() {
    let reader = disclosure(&world(),false);
    let mdq = select(mdq(500_000,Label::public()),4,&reader);
    let mi = interpretations(&mdq,LegalChargeRole::MdqPerCivilDay);
    let rules = Rules::new();
    let mut results = Vec::new();
    for boundary in [10*86_400,20*86_400] {
        let rate = timeline(vec![rate_part(0,boundary,40,2,final_status()),
            rate_part(boundary,31*86_400,40,2,final_status())],span(),known(50,1000),&reader);
        let ri = interpretations(&rate,LegalChargeRole::ReservationRatePerCivilDay);
        let reversed: BTreeMap<_,_> = ri.iter().rev().map(|(key,value)| (*key,value.clone())).collect();
        let view = show(&visible(rules.schedule(&rate,&ri,&mdq,&mi,&BTreeMap::new(),&reader).unwrap()).unwrap(),&reader);
        let again = show(&visible(rules.schedule(&rate,&reversed,&mdq,&mi,&BTreeMap::new(),&reader).unwrap()).unwrap(),&reader);
        assert_eq!(view.fingerprint(),again.fingerprint());
        results.push(view);
    }
    assert_eq!(minor(&results[0]),620_000_000); assert_eq!(minor(&results[0]),minor(&results[1]));
    assert_ne!(results[0].fingerprint(),results[1].fingerprint());
}

fn charge_context(interval: TimeInterval) -> ChargeContext {
    ChargeContext::new(world(),interval,known(50,1000),basis()).unwrap()
}
fn accounting_period(interval: TimeInterval, rules: &Rules) -> AccountingPeriod {
    AccountingPeriod::new(interval.start().to_utc().unwrap().date(),interval.end().to_utc().unwrap().date(),
        rules.period.rule().clone(),rules.period.source_digest()).unwrap()
}
fn charged_minor(charge: &ComputedCharge) -> i128 {
    match charge.amount() { ChargeAmount::Money(money) => money.minor(), _ => panic!("expected money") }
}

#[test]
fn emitted_single_span_operands_keep_their_query_support_when_reused() {
    let reader = disclosure(&world(),false);
    let narrow = interval(0,10*86_400);
    let rate = timeline(vec![rate_spec(final_status(),40,2)],narrow,known(50,1000),&reader);
    let mdq = timeline(vec![mdq_part(0,31*86_400,500_000)],narrow,known(50,1000),&reader);
    let ri = interpretation(&rate,LegalChargeRole::ReservationRatePerCivilDay);
    let mi = interpretation(&mdq,LegalChargeRole::MdqPerCivilDay);
    let mut rules = Rules::new(); rules.period = accounting_period(narrow,&rules);
    let view = show(&visible(rules.reservation(&rate,&ri,&mdq,&mi,&BTreeMap::new(),&reader).unwrap()).unwrap(),&reader);
    let rate_input = &view.charge().inputs()[0];
    let mdq_input = &view.charge().inputs()[1];
    assert_eq!(rate_input.spec().time.effective(),span());
    assert_eq!(rate_input.selected_support(),Some(&[narrow][..]));
    let rounding = rules.registry.rounding(&rules.rounding).unwrap();
    let valid = reservation_charge(&charge_context(narrow),rate_input,mdq_input,&rules.period,rounding).unwrap();
    assert_eq!(charged_minor(&valid),200_000_000);
    let whole_period = accounting_period(span(),&rules);
    assert_eq!(reservation_charge(&charge_context(span()),rate_input,mdq_input,&whole_period,rounding)
        .unwrap_err().code(),Some("FPLINE-REF-222"));
    let widened = ReservationChargeSegment::from_admitted(span(),rate_input.clone(),mdq_input.clone());
    assert_eq!(reservation_charge_schedule(&charge_context(span()),&[widened],&whole_period,rounding)
        .unwrap_err().code(),Some("FPLINE-REF-222"));

    let usage = interpretation(&rate,LegalChargeRole::UsageRate);
    let mut measured = receipt(100);
    measured.receipt = AdmittedReceipt::from_admitted(ClaimId::parse("clm_ten_day_receipt").unwrap(),
        digest("ten day receipt"),world(),known(50,1000),narrow,energy(100)).unwrap();
    let usage_view = show(&visible(rules.usage(&rate,&usage,&measured,&BTreeMap::new(),&reader).unwrap()).unwrap(),&reader);
    let usage_input = &usage_view.charge().inputs()[0];
    assert_eq!(charged_minor(&usage_charge(&charge_context(narrow),usage_input,&measured.receipt,rounding).unwrap()),4_000);
    assert_eq!(usage_charge(&charge_context(span()),usage_input,&receipt(100).receipt,rounding)
        .unwrap_err().code(),Some("FPLINE-REF-222"));
}

#[test]
fn true_supersession_prevents_wider_reuse_even_with_a_whole_period_refund_exposure() {
    let reader = disclosure(&world(),false);
    for successor_end in [31,20] {
        let original = rate(LegalStatus::EffectiveSubjectToRefund,40,2);
        let mut next = rate_part(10*86_400,successor_end*86_400,50,2,final_status());
        next.instrument.version = scope("final-rate-v2");
        // Keep the condition; this fixture does not invent a resolving order.
        next.refund_conditions = BTreeSet::from([scope("refund-condition")]);
        next.act = RecordedIssuerAct::from_admitted(IssuerAct {
            actor:scope("synthetic-regulator"),role:scope("tariff-officer"),world:world(),at:time(-500),
            receipt:digest("temporary final rate act"),origin:IssuerActOrigin::Simulated,
        },SupportedTime::at(time(-500))).unwrap();
        next.time = fpline_time::LegalTime::new(next.act.time(),next.time.effective(),AvailabilityTime::at(time(-499)),
            fpline_time::TimeEvidence::new(fpline_time::TimeSource::Filing,time(-499),Some(0)).unwrap());
        let successor = LegalFact::supersede(&original,next,LegalChange::StatusTransition,
            BTreeSet::new(),&Label::public()).unwrap();
        let history = LegalHistory::from_admitted(vec![version(original.clone(),3,-900),version(successor.clone(),4,-400)]).unwrap();
        let selected = match history.project_interval(&world(),span(),&known(50,1000),&reader.context()).unwrap() {
            Projected::Visible(Ok(selection)) => selection, other => panic!("expected supersession timeline: {other:?}"),
        };
        let mdq = select(mdq(500_000,Label::public()),4,&reader);
        let mut ri = interpretations(&selected,LegalChargeRole::ReservationRatePerCivilDay);
        // The same admitted interpretation covers both old-rate spans in the
        // bounded-transition case. Legal applicability still retains the gap.
        ri.get_mut(&original.id()).unwrap().support = span();
        let mi = interpretations(&mdq,LegalChargeRole::MdqPerCivilDay);
        let broad = LegalChargeExposure {
            exposure: AdmittedLegalExposure::from_admitted(AdmittedExposureRef {
                claim:ClaimId::parse("clm_full_period_refund").unwrap(),source:digest("full period refund scenario"),
                world:world(),cut:known(50,1000),support:span(),
                available:AvailabilityTime::at(time(-300)),admitted_sequence:10,
            },BTreeSet::from([original.id(),successor.id()]),BTreeSet::from([scope("refund-condition")])).unwrap(),
            restrictions:floor(),
        };
        let exposures = BTreeMap::from([(original.id(),broad.clone()),(successor.id(),broad)]);
        let rules = Rules::new();
        let view = show(&visible(rules.schedule(&selected,&ri,&mdq,&mi,&exposures,&reader).unwrap()).unwrap(),&reader);
        assert_eq!(minor(&view),if successor_end == 31 {725_000_000} else {670_000_000});
        let old_rate = view.charge().reservation_segments()[0].rate();
        let old_mdq = view.charge().reservation_segments()[0].mdq();
        let mut expected = vec![interval(0,10*86_400)];
        if successor_end == 20 { expected.push(interval(20*86_400,31*86_400)); }
        assert_eq!(old_rate.spec().time.effective(),span());
        assert_eq!(old_rate.selected_support(),Some(expected.as_slice()));
        assert_eq!(old_rate.spec().exposure_witnesses.values().next().unwrap().support,span());
        let rounding = rules.registry.rounding(&rules.rounding).unwrap();
        assert_eq!(reservation_charge(&charge_context(span()),old_rate,old_mdq,&rules.period,rounding)
            .unwrap_err().code(),Some("FPLINE-REF-222"));
        for allowed in expected {
            let period = accounting_period(allowed,&rules);
            let reused = reservation_charge(&charge_context(allowed),old_rate,old_mdq,&period,rounding).unwrap();
            assert_eq!(charged_minor(&reused),20_000_000*i128::from(period.civil_days()));
        }
        if successor_end == 20 {
            assert_eq!(old_rate,view.charge().reservation_segments()[2].rate());
            let masked = interval(10*86_400,20*86_400);
            assert_eq!(reservation_charge(&charge_context(masked),old_rate,old_mdq,&accounting_period(masked,&rules),rounding)
                .unwrap_err().code(),Some("FPLINE-REF-222"));
        }
    }
}
