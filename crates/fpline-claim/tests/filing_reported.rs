//! Synthetic admitted filing -> pinned selection -> executable Reported Claim.
//! These fixtures exercise the library boundary, not a real extractor or gate.
mod common;
mod records_common;
mod filing_common;

use common::{digest, energy, interval, request, scope, time};
use filing_common as fc;
use records_common::{Disclosure, disclosure, known, legal_spec};
use fpline_claim::*;
use fpline_money::{Ccy, Money, MoneyPrecision};
use fpline_time::{AvailabilityTime, SupportedTime, TimeEvidence, TimeSource};
use fpline_units::{
    BasisDefinition, BasisId, BasisRow, BtuDef, EnergyKind, ExactQty, KindId,
    PressureKind, Rational, Registry, Source, Unit,
};
use std::collections::{BTreeMap, BTreeSet};

fn decision_scope() -> FilingDecisionScope {
    FilingDecisionScope {
        world: fc::world(), context: scope("filing-context"),
        principal: scope("original-decider"),
        observation_policy: digest("synthetic frozen reporting policy"),
    }
}
fn admission(sequence: u64, at: i64) -> FilingAdmission {
    FilingAdmission {
        sequence, ordinal: 0, available_to_decider: AvailabilityTime::at(time(at)),
        witness: digest(&format!("synthetic filing receipt {sequence}")),
        restrictions: fc::restrictions(),
    }
}
fn admitted(fact: FilingFact, sequence: u64, at: i64) -> AdmittedFilingFact {
    AdmittedFilingFact { fact, admission: admission(sequence, at), public_proof: None }
}
fn history(versions: Vec<AdmittedFilingFact>, revisions: Vec<FilingRevision>) -> FilingHistory {
    FilingHistory::from_admitted(decision_scope(), versions, revisions, vec![]).unwrap()
}
fn query(fact: &FilingFact, sequence: u64, at: i64) -> FilingQuery {
    let reader = disclosure(fact.world(), true);
    let fact_view = records_common::visible(fact.project(&reader.context()).unwrap()).unwrap();
    FilingQuery {
        cell: fact_view.key().cell.clone(),
        policy: Some(FilingVintagePolicy::LatestAsKnownAt(time(at))),
        cut: known(sequence, at), parser: fc::parser("v1"),
        mode: FilingReadMode::Operational, require_fact: None,
    }
}
fn select(history: &FilingHistory, query: &FilingQuery, reader: &Disclosure) -> FilingSelection {
    visible(history.project(query, &reader.context()).unwrap()).unwrap()
}
fn visible<T: std::fmt::Debug>(result: Projected<Result<T, FilingQueryError>>) -> Result<T, FilingQueryError> {
    match result { Projected::Visible(result) => result, other => panic!("expected visible result: {other:?}") }
}
fn timing() -> FilingClaimTiming {
    FilingClaimTiming {
        collection_time: SupportedTime::new(time(12), time(13)).unwrap(),
        record_time: TimeEvidence::new(TimeSource::Filing, time(14), Some(1)).unwrap(),
        validity: interval(0, 2000), review_by: None,
    }
}
fn total(selection: &FilingSelection) -> FilingIntervalTotalAdmission {
    FilingIntervalTotalAdmission {
        fact: selection.fact().id().clone(),
        admission: FilingAdmission {
            sequence: selection.cut().sequence(), ordinal: 99,
            available_to_decider: AvailabilityTime::at(selection.cut().at()),
            witness: digest(&format!("synthetic period-total interpretation {}", selection.fact().id().as_str())),
            restrictions: fc::restrictions(),
        },
    }
}
fn units() -> Registry { Registry::new(vec![energy(0).basis_row().clone()], vec![]).unwrap() }
fn numeric(selection: &FilingSelection, reader: &Disclosure, registry: &Registry) -> NumericClaim {
    visible(selection.project_reported_numeric(&timing(), &total(&selection), registry, &reader.context()).unwrap()).unwrap()
}
fn reported_claim(selection: &FilingSelection, reader: &Disclosure, registry: &Registry) -> Claim {
    visible(selection.project_reported_claim(&timing(), &total(&selection), registry, &reader.context()).unwrap()).unwrap()
}
fn shown<T: std::fmt::Debug>(rendered: Rendered<T>) -> T {
    match rendered { Rendered::Value { value, .. } => value, other => panic!("expected numeric value: {other:?}") }
}
fn series(claim: &Claim, reader: &Disclosure, meaning: Meaning) -> Rendered<NumericSeriesView> {
    let rendered = records_common::visible(claim.project(&reader.context(), &request(meaning, meaning)).unwrap()).unwrap();
    rendered
}
fn qualified(selection: &FilingSelection) -> QualifiedTransform {
    let registry = common::registry();
    let id = TransformId::parse("transform.additive_union").unwrap();
    registry.qualify(&id, &TransformWitness {
        registry_digest: registry.digest(), contract_digest: registry.contract(&id).unwrap().digest(),
        receipt: digest("synthetic admitted transform witness, not gate evidence"),
        status: QualificationStatus::Passed, validity: timing().validity,
        scope: selection.fact().reporting_scope().clone(), purpose: Purpose::AsFiled,
        admitted_sequence: 1, availability: AvailabilityTime::at(time(0)),
    }, selection.cut()).unwrap()
}
fn empty_registry() -> Registry { Registry::new(vec![], vec![]).unwrap() }
fn money_fact(amount: Money) -> FilingFact {
    let (mut spec, act) = fc::fixture(0, FilingVintage::OriginallyFiled, 11);
    spec.value = FilingValue::money(amount);
    spec.raw_token = format!("{} minor {}", amount.ccy(), amount.minor());
    fc::build(spec, &act)
}
fn source_restrictions(source: SourceRights) -> SourceRestrictions {
    SourceRestrictions { label: Label::public(), rights: RightsManifest::new([source]).unwrap() }
}
fn grant(reader: &mut Disclosure, sources: &[SourceRights], internal: bool) {
    grant_forms(reader, sources, internal, BTreeSet::from([DisclosureForm::TypedValue]));
}
fn grant_forms(reader: &mut Disclosure, sources: &[SourceRights], internal: bool, forms: BTreeSet<DisclosureForm>) {
    let grants = if internal { vec![EntitlementGrant {
        id: scope("internal-reporting"), principal: scope("reviewer"), world: fc::world(),
        compartments: Label::new([Restriction::Internal]).unwrap(),
        purposes: BTreeSet::from([scope("fixture")]), access: EntitlementAccess::Content,
        validity: interval(0, 2000),
    }] } else { vec![] };
    let rights = sources.iter().enumerate().map(|(index, source)| {
        reader.usage.sources.insert(*source, SourceUse::default());
        RightsGrant {
            id: scope(&format!("filing-rights-{index}")), source: *source, world: fc::world(),
            recipients: BTreeSet::from([reader.viewer.recipient().clone()]),
            purposes: BTreeSet::from([reader.viewer.purpose().clone()]),
            venues: BTreeSet::from([reader.usage.venue.clone()]),
            forms: forms.clone(), fields: BTreeSet::new(),
            byte_objects: BTreeSet::new(), reconstruction_inputs: BTreeSet::new(),
            required_conditions: BTreeSet::new(), validity: interval(0, 2000),
        }
    }).collect();
    reader.policy = DisclosurePolicy::new(2, vec![(fc::world(), Label::public())], grants, rights).unwrap();
}

#[test]
fn exact_filing_value_becomes_a_reported_claim_with_real_source_and_original_cut() {
    let registry = units();
    let (mut spec, act) = fc::fixture(0, FilingVintage::OriginallyFiled, 11);
    let amount = ExactQty::<EnergyKind>::new(6978, 1, 1, 3,
        BasisId::parse("BTU-IT").unwrap(), &registry).unwrap();
    spec.value = FilingValue::quantity(&amount).unwrap();
    spec.raw_token = "697.8".into();
    let fact = fc::build(spec, &act);
    let reader = disclosure(&fc::world(), false);
    let history = history(vec![admitted(fact.clone(), 1, 11)], vec![]);
    // The physical filing period ended at 100; it remains knowable at 150.
    let selection = select(&history, &query(&fact, 1, 150), &reader);
    let claim = reported_claim(&selection, &reader, &registry);
    assert!(claim.verify_identity());
    assert_eq!(claim.world(), &fc::world());
    assert_eq!(claim.id(), reported_claim(&selection, &reader, &registry).id());
    let rendered = series(&claim, &reader, Meaning::Energy);
    assert!(matches!(&rendered, Rendered::Value {
        knowledge: Knowledge::Known, ceiling: Ceiling::Reported,
        finality: Finality::NotApplicable, anchor, ..
    } if anchor == selection.cut().anchor()));
    let view = shown(rendered);
    assert_eq!(view.values(), &BTreeMap::from([(
        SupportCell::new(scope("C000001"), interval(0, 100)), Rational::new(3489, 5).unwrap(),
    )]));
    assert_eq!(view.metadata().dimension().quantity_kind_and_basis(),
        Some((KindId::Energy, amount.basis())));
    assert_eq!(view.metadata().validity(), timing().validity);
    assert!(matches!(view.metadata().color(), Color::Validated { regime, .. }
        if regime == selection.fact().reporting_scope()));
    let (source_id, source_metadata) = view.metadata().sources().iter().next().unwrap();
    assert_eq!(source_id.as_filing(), Some(fact.id()));
    assert!(source_id.as_claim().is_none());
    let source = source_metadata.filing().unwrap();
    assert_eq!(source.id(), fact.id());
    assert_eq!(source.digest(), fact.digest());
    assert_eq!(source.selection_digest(), selection.selection_digest());
    assert_eq!(source.cut(), selection.cut());
    assert_eq!(source.scope().principal, scope("original-decider"));
    assert_eq!(source.admission().available_to_decider, AvailabilityTime::at(time(11)));
    assert_eq!(source.total_admission(), &total(&selection));
    assert_eq!(source.material_availability(), AvailabilityTime::at(time(150)));
    assert_eq!(source.material_sequence(), selection.cut().sequence());
    assert_eq!(source.material_filing_ids(), &BTreeSet::from([fact.id().clone()]));
    assert!(source.material_legal_ids().contains(&act.id()));
    assert!(source.material_source_hashes().contains(&fc::source()));
    assert!(source_metadata.uncertainty().contains("no measurement validation"));
    assert_eq!(selection.fact().raw_token(), "697.8");
}

#[test]
fn money_uses_exact_major_units_and_keeps_currency_and_source_precision() {
    let reader = disclosure(&fc::world(), false);
    for currency in [Ccy::Usd, Ccy::Cad] {
        for minor in [i128::MIN, -1, 0, 150, i128::MAX] {
            let amount = Money::new(currency, minor);
            let fact = money_fact(amount);
            let history = history(vec![admitted(fact.clone(), 1, 11)], vec![]);
            let selection = select(&history, &query(&fact, 1, 150), &reader);
            let numeric = numeric(&selection, &reader, &empty_registry());
            let total = shown(render_numeric_total(Some(&numeric), &request(Meaning::Other, Meaning::Other),
                TotalScope::Complete).unwrap());
            assert_eq!(total.value(), Rational::new(minor, 100).unwrap());
            assert_eq!(total.exact_money().unwrap(), amount);
            assert_eq!(total.metadata().dimension().money_currency(), Some(currency));
            assert!(total.metadata().dimension().quantity_kind_and_basis().is_none());
            assert!(reported_claim(&selection, &reader, &empty_registry()).verify_identity());
        }
    }
    let precise = Money::with_precision(Ccy::Usd, 150,
        MoneyPrecision { scale: 3, source_scale: 3, reporting_scale: 2 }).unwrap();
    let fact = money_fact(precise);
    let selection = select(&history(vec![admitted(fact.clone(), 1, 11)], vec![]),
        &query(&fact, 1, 150), &reader);
    let total = shown(render_numeric_total(Some(&numeric(&selection, &reader, &empty_registry())),
        &request(Meaning::Other, Meaning::Other), TotalScope::Complete).unwrap());
    assert_eq!(total.value(), Rational::new(3, 2).unwrap());
    assert_eq!(selection.fact().value(), &FilingValueView::Money(precise));
    let FilingValueView::Money(projected) = selection.fact().value() else { panic!("expected filed money") };
    assert_eq!(projected.to_parts(), precise.to_parts());
    assert_eq!(projected.precision(), precise.precision());
}

#[test]
fn xbrl_accuracy_keeps_the_exact_filed_quantity_and_source_declaration_in_numeric_claims() {
    let registry = units();
    let reader = disclosure(&fc::world(), false);
    for accuracy in [
        FilingAccuracy::from_xbrl(Some("-3"), None).unwrap(),
        FilingAccuracy::from_xbrl(None, Some(" +0002 ")).unwrap(),
        FilingAccuracy::from_xbrl(Some("INF"), None).unwrap(),
        FilingAccuracy::from_xbrl(None, Some("INF")).unwrap(),
    ] {
        let amount = ExactQty::<EnergyKind>::new(-1234567, 4, 4, 4,
            BasisId::parse("BTU-IT").unwrap(), &registry).unwrap();
        let (mut spec, act) = fc::fixture(0, FilingVintage::OriginallyFiled, 11);
        spec.value = FilingValue::quantity(&amount).unwrap()
            .with_xbrl_accuracy(accuracy.clone()).unwrap();
        spec.raw_token = "-00123.4567".into();
        let fact = fc::build(spec, &act);
        let selection = select(&history(vec![admitted(fact.clone(), 1, 11)], vec![]),
            &query(&fact, 1, 150), &reader);
        assert_eq!(selection.fact().raw_token(), "-00123.4567");
        assert_eq!(selection.fact().value().xbrl_accuracy(), Some(&accuracy));
        let claim = reported_claim(&selection, &reader, &registry);
        let rendered = series(&claim, &reader, Meaning::Energy);
        assert!(matches!(&rendered, Rendered::Value { ceiling: Ceiling::Reported, .. }));
        let view = shown(rendered);
        assert_eq!(view.values().values().next(),
            Some(&Rational::new(-1234567, 10000).unwrap()));
        let metadata = view.metadata().sources().values().next().unwrap();
        assert_eq!(metadata.filing().unwrap().id(), fact.id());
        assert!(metadata.uncertainty().contains(&format!("source XBRL {}={}",
            accuracy.attribute(), accuracy.raw())));
        assert!(metadata.uncertainty().contains("no measurement validation"));
        let numeric = numeric(&selection, &reader, &registry);
        let total = shown(render_numeric_total(Some(&numeric), &request(Meaning::Energy, Meaning::Energy),
            TotalScope::Complete).unwrap());
        assert_eq!(total.value(), Rational::new(-1234567, 10000).unwrap());
    }
}

#[test]
fn xbrl_monetary_accuracy_never_rescales_cents_or_rounds_the_source_amount() {
    let reader = disclosure(&fc::world(), false);
    for currency in [Ccy::Usd, Ccy::Cad] {
        for accuracy in [
            FilingAccuracy::from_xbrl(Some("-3"), None).unwrap(),
            FilingAccuracy::from_xbrl(None, Some(" +0005 ")).unwrap(),
            FilingAccuracy::from_xbrl(Some("INF"), None).unwrap(),
        ] {
            let amount = Money::with_precision(currency, -12345,
                MoneyPrecision { scale: 4, source_scale: 4, reporting_scale: 4 }).unwrap();
            let (mut spec, act) = fc::fixture(0, FilingVintage::OriginallyFiled, 11);
            spec.value = FilingValue::money(amount).with_xbrl_accuracy(accuracy.clone()).unwrap();
            spec.raw_token = "-00123.4500".into();
            let fact = fc::build(spec, &act);
            let selection = select(&history(vec![admitted(fact.clone(), 1, 11)], vec![]),
                &query(&fact, 1, 150), &reader);
            let numeric = numeric(&selection, &reader, &empty_registry());
            let total = shown(render_numeric_total(Some(&numeric), &request(Meaning::Other, Meaning::Other),
                TotalScope::Complete).unwrap());
            assert_eq!(total.value(), Rational::new(-12345, 100).unwrap());
            assert_eq!(total.exact_money().unwrap().minor(), -12345);
            assert_eq!(total.exact_money().unwrap().ccy(), currency);
            assert_eq!(total.metadata().dimension().money_currency(), Some(currency));
            let metadata = total.metadata().sources().values().next().unwrap();
            assert_eq!(metadata.filing().unwrap().id(), fact.id());
            assert!(metadata.uncertainty().contains(&format!("source XBRL {}={}",
                accuracy.attribute(), accuracy.raw())));
            assert_eq!(selection.fact().raw_token(), "-00123.4500");
            assert_eq!(selection.fact().value().xbrl_accuracy(), Some(&accuracy));
            if accuracy.declaration() == FilingAccuracyDeclaration::Precision(5) {
                assert_eq!(selection.fact().value().xbrl_decimal_places().unwrap(),
                    Some(FilingDecimalPlaces::Finite(2)));
            }
            assert!(reported_claim(&selection, &reader, &empty_registry()).verify_identity());
        }
    }
}

#[test]
fn xbrl_precision_zero_retains_inspectable_source_but_refuses_numeric_projection() {
    let reader = disclosure(&fc::world(), false);
    for raw_precision in ["0", " -0000 "] {
        let accuracy = FilingAccuracy::from_xbrl(None, Some(raw_precision)).unwrap();
        for (value, raw, registry) in [
            (FilingValue::quantity(&energy(0)).unwrap(), "0", units()),
            (FilingValue::quantity(&energy(7)).unwrap(), "7", units()),
            (FilingValue::money(Money::new(Ccy::Usd, 0)), "0.00", empty_registry()),
            (FilingValue::money(Money::new(Ccy::Cad, -12345)), "-123.45", empty_registry()),
        ] {
            let (mut spec, act) = fc::fixture(0, FilingVintage::OriginallyFiled, 11);
            spec.value = value.with_xbrl_accuracy(accuracy.clone()).unwrap();
            spec.raw_token = raw.into();
            let fact = fc::build(spec, &act);
            let selection = select(&history(vec![admitted(fact.clone(), 1, 11)], vec![]),
                &query(&fact, 1, 150), &reader);
            assert_eq!(selection.fact().raw_token(), raw);
            assert_eq!(selection.fact().value().xbrl_accuracy(), Some(&accuracy));
            assert_eq!(selection.fact().value().xbrl_decimal_places().unwrap(),
                Some(FilingDecimalPlaces::Unknown));
            for result in [
                visible(selection.project_reported_numeric(&timing(), &total(&selection),
                    &registry, &reader.context()).unwrap()).map(|_| ()),
                visible(selection.project_reported_claim(&timing(), &total(&selection),
                    &registry, &reader.context()).unwrap()).map(|_| ()),
            ] {
                assert_eq!(result.unwrap_err().refusal_code(), Some(202));
            }
        }
    }
}

#[test]
fn complete_pinned_basis_row_must_match_even_when_kind_and_name_match() {
    let fact = fc::make_fact(7, FilingVintage::OriginallyFiled, 11);
    let reader = disclosure(&fc::world(), false);
    let selection = select(&history(vec![admitted(fact.clone(), 1, 11)], vec![]),
        &query(&fact, 1, 150), &reader);
    for changed_unit in [false, true] {
        let original = energy(0).basis_row().clone();
        let row = BasisRow::new(original.id().clone(),
            if changed_unit { Unit::Mmbtu } else { Unit::Dth },
            BasisDefinition::Energy { btu: BtuDef::It,
                joules_per_btu: fpline_units::constants::btu_it_joules() },
            if changed_unit { original.source().clone() }
            else { Source::new("a different source under the same basis ID", digest("other source")).unwrap() },
        ).unwrap();
        let bad = Registry::new(vec![row], vec![]).unwrap();
        let error = visible(selection.project_reported_claim(&timing(), &total(&selection), &bad, &reader.context()).unwrap()).unwrap_err();
        assert_eq!(error.refusal_code(), Some(180));
    }
    assert_eq!(visible(selection.project_reported_numeric(&timing(), &total(&selection), &empty_registry(), &reader.context()).unwrap())
        .unwrap_err().refusal_code(), Some(180));
}

#[test]
fn nil_withdrawal_instant_and_intensive_values_never_invent_a_total() {
    let reader = disclosure(&fc::world(), false);
    let pressure_row = BasisRow::new(BasisId::parse("BASE-PRESSURE").unwrap(), Unit::Pascal,
        BasisDefinition::AbsolutePressure, Source::new("synthetic absolute pressure", digest("pressure basis")).unwrap()).unwrap();
    let pressure_registry = Registry::new(vec![pressure_row], vec![]).unwrap();
    let pressure = ExactQty::<PressureKind>::new(101325, 0, 0, 0,
        BasisId::parse("BASE-PRESSURE").unwrap(), &pressure_registry).unwrap();
    for (value, period, expected, registry) in [
        (FilingValue::nil(scope("not-reported")), FilingPeriod::Duration(interval(0,100)), 202, units()),
        (FilingValue::text("123").unwrap(), FilingPeriod::Duration(interval(0,100)), 105, units()),
        (FilingValue::withdrawn(scope("issuer-withdrawal")), FilingPeriod::Duration(interval(0,100)), 201, units()),
        (FilingValue::quantity(&energy(1)).unwrap(), FilingPeriod::Instant(time(100)), 103, units()),
        (FilingValue::quantity(&pressure).unwrap(), FilingPeriod::Duration(interval(0,100)), 105, pressure_registry),
    ] {
        let (mut spec, act) = fc::fixture(0, FilingVintage::OriginallyFiled, 11);
        spec.value = value; spec.key.cell.period = period;
        let fact = fc::build(spec, &act);
        let selection = select(&history(vec![admitted(fact.clone(), 1, 11)], vec![]),
            &query(&fact, 1, 150), &reader);
        assert_eq!(visible(selection.project_reported_claim(&timing(), &total(&selection), &registry, &reader.context()).unwrap())
            .unwrap_err().refusal_code(), Some(expected));
    }
    let zero = fc::make_fact(0, FilingVintage::OriginallyFiled, 11);
    let selected = select(&history(vec![admitted(zero.clone(), 1, 11)], vec![]),
        &query(&zero, 1, 150), &reader);
    assert_eq!(shown(series(&reported_claim(&selected, &reader, &units()), &reader, Meaning::Energy))
        .values().values().next().copied(), Some(Rational::ZERO));
}

#[test]
fn a_historical_reconstruction_cannot_gain_operational_admission_from_new_clocks() {
    let fact = fc::make_fact(7, FilingVintage::OriginallyFiled, 11);
    let mut row = admitted(fact.clone(), 1, 90);
    row.public_proof = Some(FilingPublicationProof {
        public_at: SupportedTime::at(time(11)), source_sha256: fc::source(),
        witness: digest("synthetic independently admitted publication proof"), restrictions: fc::restrictions(),
    });
    let history = history(vec![row], vec![]);
    let reader = disclosure(&fc::world(), false);
    let mut request = query(&fact, 1, 40); request.mode = FilingReadMode::HistoricalPublic;
    let selected = select(&history, &request, &reader);
    assert!(selected.is_hindcast());
    assert_eq!(visible(selected.project_reported_claim(&timing(), &total(&selected), &units(), &reader.context()).unwrap())
        .unwrap_err().refusal_code(), Some(208));
    assert_eq!(visible(selected.project_reported_numeric(&timing(), &total(&selected), &units(), &reader.context()).unwrap())
        .unwrap_err().refusal_code(), Some(208));
}

#[test]
fn knowledge_validity_and_review_deadline_do_not_rewrite_the_physical_period_or_cut() {
    let fact = fc::make_fact(7, FilingVintage::OriginallyFiled, 11);
    let reader = disclosure(&fc::world(), false);
    let selection = select(&history(vec![admitted(fact.clone(), 1, 11)], vec![]),
        &query(&fact, 1, 150), &reader);
    let mut expired = timing(); expired.validity = interval(0, 150);
    let claim = visible(selection.project_reported_claim(&expired, &total(&selection), &units(), &reader.context()).unwrap()).unwrap();
    assert!(matches!(series(&claim, &reader, Meaning::Energy),
        Rendered::State { blocking: BlockingAxis::Freshness(_) }));
    let mut review_due = timing(); review_due.review_by = Some(time(150));
    let claim = visible(selection.project_reported_claim(&review_due, &total(&selection), &units(), &reader.context()).unwrap()).unwrap();
    assert!(matches!(series(&claim, &reader, Meaning::Energy),
        Rendered::State { blocking: BlockingAxis::Freshness(_) }));
    let first = visible(selection.project_reported_claim(&timing(), &total(&selection), &units(), &reader.context()).unwrap()).unwrap();
    let mut different_clock = timing();
    different_clock.record_time = TimeEvidence::new(TimeSource::Filing, time(160), Some(0)).unwrap();
    let replay = visible(selection.project_reported_claim(&different_clock, &total(&selection), &units(), &reader.context()).unwrap()).unwrap();
    assert_ne!(first.id(), replay.id());
    let value = shown(series(&replay, &reader, Meaning::Energy));
    assert_eq!(value.values().keys().next().unwrap().interval(), interval(0, 100));
    assert_eq!(value.metadata().sources().values().next().unwrap().filing().unwrap().cut(), selection.cut());
}

#[test]
fn reported_evidence_cannot_be_relabelled_measured_or_promoted_to_intraday_public_data() {
    let fact = fc::make_fact(7, FilingVintage::OriginallyFiled, 11);
    let reader = disclosure(&fc::world(), false);
    let selection = select(&history(vec![admitted(fact.clone(), 1, 11)], vec![]),
        &query(&fact, 1, 150), &reader);
    let claim = reported_claim(&selection, &reader, &units());
    let mut measured = request(Meaning::Energy, Meaning::Energy);
    measured.minimum_ceiling = Ceiling::Measured;
    assert_eq!(records_common::visible(claim.project(&reader.context(), &measured).unwrap())
        .unwrap_err().refusal_code(), Some(223));
    let relabel = request(Meaning::Energy, Meaning::Measured);
    assert_eq!(records_common::visible(claim.project(&reader.context(), &relabel).unwrap())
        .unwrap_err().refusal_code(), Some(223));
    let mut intraday = request(Meaning::Energy, Meaning::Energy);
    intraday.target_resolution = TemporalResolution::Intraday;
    intraday.minimum_ceiling = Ceiling::Reported;
    // The caller's nonpublic assertion cannot override source origin.
    intraday.public_data = false;
    assert_eq!(records_common::visible(claim.project(&reader.context(), &intraday).unwrap())
        .unwrap_err().refusal_code(), Some(209));
}

#[test]
fn every_influential_selection_source_stays_private_after_the_selection_is_cached() {
    let (mut before_spec, before_act) = fc::fixture(7, FilingVintage::OriginallyFiled, 11);
    before_spec.confidentiality = Label::new([Restriction::Internal]).unwrap();
    let before = fc::build(before_spec, &before_act);
    let after = fc::make_fact(8, FilingVintage::Resubmitted(1), 21);
    let edge = FilingRevision {
        predecessor: before.id().clone(), successor: after.id().clone(),
        source_sha256: fc::source(), admission: admission(3, 21), public_proof: None,
    };
    let history = history(vec![admitted(before.clone(), 1, 11), admitted(after.clone(), 2, 21)], vec![edge]);
    let authorized = disclosure(&fc::world(), true);
    let outsider = disclosure(&fc::world(), false);
    let selection = select(&history, &query(&after, 3, 150), &authorized);
    assert_eq!(selection.fact().id(), after.id());
    // The selected value itself is public; the decision also consumed a
    // restricted predecessor and cannot discard its restrictions.
    assert!(matches!(after.project(&outsider.context()).unwrap(), Projected::Visible(Ok(_))));
    assert!(matches!(selection.project_reported_claim(&timing(), &total(&selection), &units(), &outsider.context()).unwrap(), Projected::NotFound));
    let built = reported_claim(&selection, &authorized, &units());
    assert!(matches!(built.project(&outsider.context(), &request(Meaning::Energy, Meaning::Energy)).unwrap(), Projected::NotFound));
    let raw = numeric(&selection, &authorized, &units());
    let mut descriptor = records_common::descriptor();
    descriptor.subject = RecordSubject { kind: RecordSubjectKind::Cid, identity: scope("C000001") };
    descriptor.time = fpline_time::QuadTemporalStamp::new(interval(0,100),
        timing().collection_time, total(&selection).admission.available_to_decider, timing().record_time);
    let attempted_downgrade = Claim::from_numeric(raw, descriptor, BTreeMap::from([(
        RecordInputId::Filing(after.id().clone()), fc::restrictions(),
    )]), &Label::public()).unwrap();
    assert!(matches!(attempted_downgrade.project(&outsider.context(), &request(Meaning::Energy, Meaning::Energy)).unwrap(), Projected::NotFound));
    let shown = shown(series(&built, &authorized, Meaning::Energy));
    let proof = shown.metadata().sources().values().next().unwrap().filing().unwrap();
    assert_eq!(proof.material_filing_ids(), &BTreeSet::from([before.id().clone(), after.id().clone()]));
    assert_eq!(proof.material_witnesses(), &BTreeSet::from([
        admission(1, 11).witness, admission(2, 21).witness, admission(3, 21).witness,
        total(&selection).admission.witness,
    ]));
}

#[test]
fn admission_and_revision_rights_are_rechecked_before_conversion_and_later_projection() {
    let before = fc::make_fact(7, FilingVintage::OriginallyFiled, 11);
    let after = fc::make_fact(8, FilingVintage::Resubmitted(1), 21);
    let receipt_rights = SourceRights { source: digest("receipt bytes"), terms: digest("receipt terms") };
    let revision_rights = SourceRights { source: digest("revision bytes"), terms: digest("revision terms") };
    let mut first = admitted(before.clone(), 1, 11);
    first.admission.restrictions = source_restrictions(receipt_rights);
    let mut edge_admission = admission(3, 21);
    edge_admission.restrictions = source_restrictions(revision_rights);
    let edge = FilingRevision {
        predecessor: before.id().clone(), successor: after.id().clone(), source_sha256: fc::source(),
        admission: edge_admission, public_proof: None,
    };
    let history = history(vec![first, admitted(after.clone(), 2, 21)], vec![edge]);
    let mut reader = disclosure(&fc::world(), false);
    grant(&mut reader, &[receipt_rights, revision_rights], false);
    let selection = select(&history, &query(&after, 3, 150), &reader);
    let built = reported_claim(&selection, &reader, &units());
    grant(&mut reader, &[receipt_rights], false);
    for refused in [
        selection.project_reported_claim(&timing(), &total(&selection), &units(), &reader.context()).map(|_| ()),
        built.project(&reader.context(), &request(Meaning::Energy, Meaning::Energy)).map(|_| ()),
    ] {
        assert!(matches!(refused, Err(ClaimError::Refused(Refusal { code: RefusalCode::GrantConditionsExceeded, .. }))));
    }
}

#[test]
fn order_inputs_and_their_restrictions_survive_as_used_by_conversion() {
    let fact = fc::make_fact(7, FilingVintage::OriginallyFiled, 11);
    let mut order_spec = legal_spec(&fc::world(), 20, LegalStatus::Final { judicial_review_pending: false });
    order_spec.kind = LegalKind::Order;
    order_spec.confidentiality = Label::new([Restriction::Internal]).unwrap();
    let order = LegalFact::from_admitted_act(order_spec, &Label::public()).unwrap();
    let order_id = order.id();
    let order_receipt = admission(2, 21);
    let history = FilingHistory::from_admitted(decision_scope(), vec![admitted(fact.clone(), 1, 11)],
        vec![], vec![FilingOrderInputs {
            order, inputs: BTreeSet::from([fact.id().clone()]),
            admission: order_receipt.clone(), public_proof: None,
        }]).unwrap();
    let mut query = query(&fact, 2, 150);
    query.policy = Some(FilingVintagePolicy::AsUsedBy(order_id));
    let authorized = disclosure(&fc::world(), true);
    let selection = select(&history, &query, &authorized);
    let built = reported_claim(&selection, &authorized, &units());
    let view = shown(series(&built, &authorized, Meaning::Energy));
    let source = view.metadata().sources().values().next().unwrap().filing().unwrap();
    assert_eq!(source.policy(), &FilingVintagePolicy::AsUsedBy(order_id));
    assert!(source.material_legal_ids().contains(&order_id));
    assert!(source.material_witnesses().contains(&order_receipt.witness));
    let outsider = disclosure(&fc::world(), false);
    assert!(matches!(selection.project_reported_numeric(&timing(), &total(&selection), &units(), &outsider.context()).unwrap(), Projected::NotFound));
    assert!(matches!(built.project(&outsider.context(), &request(Meaning::Energy, Meaning::Energy)).unwrap(), Projected::NotFound));
}

#[test]
fn hidden_data_and_public_naming_guard_precede_conversion_diagnostics() {
    let (mut spec, act) = fc::fixture(0, FilingVintage::OriginallyFiled, 11);
    spec.value = FilingValue::nil(scope("not-reported"));
    spec.confidentiality = Label::new([Restriction::Internal]).unwrap();
    let fact = fc::build(spec, &act);
    let authorized = disclosure(&fc::world(), true);
    let selection = select(&history(vec![admitted(fact.clone(), 1, 11)], vec![]),
        &query(&fact, 1, 150), &authorized);
    let outsider = disclosure(&fc::world(), false);
    assert!(matches!(selection.project_reported_claim(&timing(), &total(&selection), &empty_registry(), &outsider.context()).unwrap(), Projected::NotFound));
    assert_eq!(visible(selection.project_reported_claim(&timing(), &total(&selection), &units(), &authorized.context()).unwrap())
        .unwrap_err().refusal_code(), Some(202));
    let mut public = authorized;
    public.usage.venue = DisclosureVenue::Public(scope("public-report"));
    assert!(matches!(selection.project_reported_claim(&timing(), &total(&selection),
        &units(), &public.context()).unwrap(), Projected::NotFound));
    let (mut public_spec, public_act) = fc::fixture(0, FilingVintage::OriginallyFiled, 11);
    public_spec.value = FilingValue::nil(scope("public-nil"));
    let public_fact = fc::build(public_spec, &public_act);
    let internal_reader = disclosure(&fc::world(), false);
    let public_selection = select(&history(vec![admitted(public_fact.clone(), 1, 11)], vec![]),
        &query(&public_fact, 1, 150), &internal_reader);
    assert_eq!(visible(public_selection.project_reported_claim(&timing(), &total(&public_selection),
        &units(), &public.context()).unwrap()).unwrap_err().refusal_code(), Some(346));
}

#[test]
fn cross_cell_aggregation_does_not_invent_a_shared_reporting_scope() {
    let a = fc::make_fact(7, FilingVintage::OriginallyFiled, 11);
    let (mut spec, act) = fc::fixture(7, FilingVintage::OriginallyFiled, 11);
    spec.key.cell.locator = FilingLocator::PageLine {
        page: "520".into(), line: "different-reported-quantity".into(), column: None,
    };
    let b = fc::build(spec, &act);
    let history = history(vec![admitted(a.clone(), 1, 11), admitted(b.clone(), 2, 11)], vec![]);
    let reader = disclosure(&fc::world(), false);
    let left = select(&history, &query(&a, 2, 150), &reader);
    let right = select(&history, &query(&b, 2, 150), &reader);
    assert_ne!(left.fact().reporting_scope(), right.fact().reporting_scope());
    let left_numeric = numeric(&left, &reader, &units());
    let right_numeric = numeric(&right, &reader, &units());
    let refused = NumericClaim::additive_union(&[&left_numeric, &right_numeric],
        &qualified(&left), TemporalResolution::DailyOrCoarser).unwrap_err();
    assert!(matches!(refused, ClaimError::Refused(Refusal { code: RefusalCode::Laundering, .. })));
}

#[test]
fn old_anchored_claim_identity_and_value_survive_later_issuer_and_parser_versions() {
    let (spec, act) = fc::fixture(7, FilingVintage::OriginallyFiled, 11);
    let original = fc::build(spec.clone(), &act);
    let initial = history(vec![admitted(original.clone(), 1, 11)], vec![]);
    let reader = disclosure(&fc::world(), false);
    let old_query = query(&original, 1, 150);
    let old_selection = select(&initial, &old_query, &reader);
    let old_claim = reported_claim(&old_selection, &reader, &units());
    let mut corrected_spec = spec;
    corrected_spec.extraction = fc::parser("v2");
    corrected_spec.value = FilingValue::quantity(&energy(8)).unwrap();
    let reextracted = FilingFact::reextract(&original, corrected_spec, &act,
        &fc::restrictions(), &Label::public()).unwrap();
    let amended = fc::make_fact(9, FilingVintage::Amended(1), 21);
    let edge = FilingRevision {
        predecessor: original.id().clone(), successor: amended.id().clone(),
        source_sha256: fc::source(), admission: admission(4, 21), public_proof: None,
    };
    let later = initial.append_admitted(vec![admitted(reextracted.clone(), 2, 20),
        admitted(amended, 3, 21)], vec![edge], vec![]).unwrap();
    let replay = reported_claim(&select(&later, &old_query, &reader), &reader, &units());
    assert_eq!(replay.id(), old_claim.id());
    assert_eq!(series(&replay, &reader, Meaning::Energy), series(&old_claim, &reader, Meaning::Energy));
    let mut corrected_query = query(&original, 2, 150);
    corrected_query.policy = Some(FilingVintagePolicy::AsOriginallyFiled);
    corrected_query.parser = fc::parser("v2");
    let corrected_selection = select(&later, &corrected_query, &reader);
    assert_eq!(corrected_selection.fact().id(), reextracted.id());
    assert_eq!(corrected_selection.fact().key().vintage, FilingVintage::OriginallyFiled);
    assert_eq!(corrected_selection.fact().raw_token(), "7");
    let corrected = reported_claim(&corrected_selection, &reader, &units());
    assert_ne!(corrected.id(), old_claim.id());
    assert_eq!(shown(series(&corrected, &reader, Meaning::Energy)).values().values().next(),
        Some(&Rational::from_integer(8)));
}


#[test]
fn period_total_interpretation_requires_this_exact_filing_and_eligible_evidence() {
    let fact = fc::make_fact(7, FilingVintage::OriginallyFiled, 11);
    let other = fc::make_fact(8, FilingVintage::OriginallyFiled, 11);
    let reader = disclosure(&fc::world(), false);
    let catalog = history(vec![admitted(fact.clone(), 1, 11)], vec![]);
    let selection = select(&catalog, &query(&fact, 1, 150), &reader);
    let valid = total(&selection);
    let mut wrong = valid.clone(); wrong.fact = other.id().clone();
    let mut zero_sequence = valid.clone(); zero_sequence.admission.sequence = 0;
    let mut zero_witness = valid.clone();
    zero_witness.admission.witness = fpline_units::Digest::from_bytes([0; 32]);
    for invalid in [wrong, zero_sequence, zero_witness] {
        assert!(matches!(visible(selection.project_reported_claim(&timing(), &invalid,
            &units(), &reader.context()).unwrap()).unwrap_err(),
            FilingQueryError::Record(RecordError::Invalid(_))));
    }
    let mut late_sequence = valid.clone(); late_sequence.admission.sequence = 2;
    let mut late_time = valid.clone();
    late_time.admission.available_to_decider = AvailabilityTime::at(time(151));
    let mut straddle = valid.clone();
    straddle.admission.available_to_decider =
        AvailabilityTime::Supported(SupportedTime::new(time(149), time(151)).unwrap());
    let mut unknown = valid.clone(); unknown.admission.available_to_decider = AvailabilityTime::Unknown;
    for ineligible in [late_sequence, late_time, straddle, unknown] {
        assert_eq!(visible(selection.project_reported_numeric(&timing(), &ineligible,
            &units(), &reader.context()).unwrap()).unwrap_err().refusal_code(), Some(208));
    }
    let mut old_policy = query(&fact, 1, 150);
    old_policy.policy = Some(FilingVintagePolicy::LatestAsKnownAt(time(100)));
    let old_selection = select(&catalog, &old_policy, &reader);
    let mut later_interpretation = total(&old_selection);
    later_interpretation.admission.available_to_decider = AvailabilityTime::at(time(125));
    assert_eq!(visible(old_selection.project_reported_claim(&timing(), &later_interpretation,
        &units(), &reader.context()).unwrap()).unwrap_err().refusal_code(), Some(208));
    later_interpretation.admission.available_to_decider = AvailabilityTime::at(time(90));
    assert!(visible(old_selection.project_reported_claim(&timing(), &later_interpretation,
        &units(), &reader.context()).unwrap()).is_ok());
}

#[test]
fn interpretation_restrictions_precede_invalid_proof_diagnostics_and_remain_immutable() {
    let fact = fc::make_fact(7, FilingVintage::OriginallyFiled, 11);
    let other = fc::make_fact(8, FilingVintage::OriginallyFiled, 11);
    let outsider = disclosure(&fc::world(), false);
    let selection = select(&history(vec![admitted(fact.clone(), 1, 11)], vec![]),
        &query(&fact, 1, 150), &outsider);
    let mut proof = total(&selection);
    proof.admission.restrictions.label = Label::new([Restriction::Internal]).unwrap();
    proof.fact = other.id().clone();
    assert!(matches!(selection.project_reported_claim(&timing(), &proof,
        &empty_registry(), &outsider.context()).unwrap(), Projected::NotFound));
    let authorized = disclosure(&fc::world(), true);
    assert!(matches!(visible(selection.project_reported_claim(&timing(), &proof,
        &units(), &authorized.context()).unwrap()).unwrap_err(),
        FilingQueryError::Record(RecordError::Invalid(_))));
    proof.fact = fact.id().clone();
    let built = visible(selection.project_reported_claim(&timing(), &proof,
        &units(), &authorized.context()).unwrap()).unwrap();
    assert!(matches!(built.project(&outsider.context(), &request(Meaning::Energy, Meaning::Energy)).unwrap(),
        Projected::NotFound));
    let view = shown(series(&built, &authorized, Meaning::Energy));
    assert_eq!(view.metadata().sources().values().next().unwrap().filing().unwrap().total_admission(), &proof);

    let licensed = SourceRights { source: digest("concept map source"), terms: digest("concept map terms") };
    let mut licensed_proof = total(&selection);
    licensed_proof.admission.restrictions = source_restrictions(licensed);
    let mut licensed_reader = disclosure(&fc::world(), false);
    grant(&mut licensed_reader, &[licensed], false);
    let licensed_claim = visible(selection.project_reported_claim(&timing(), &licensed_proof,
        &units(), &licensed_reader.context()).unwrap()).unwrap();
    grant(&mut licensed_reader, &[], false);
    assert!(matches!(selection.project_reported_claim(&timing(), &licensed_proof,
        &units(), &licensed_reader.context()), Err(ClaimError::Refused(Refusal {
            code: RefusalCode::GrantConditionsExceeded, ..
        }))));
    assert!(matches!(licensed_claim.project(&licensed_reader.context(), &request(Meaning::Energy, Meaning::Energy)),
        Err(ClaimError::Refused(Refusal { code: RefusalCode::GrantConditionsExceeded, .. }))));
}

#[test]
fn complete_selection_and_interpretation_clocks_bound_every_later_claim() {
    let before = fc::make_fact(7, FilingVintage::OriginallyFiled, 11);
    let after = fc::make_fact(8, FilingVintage::Resubmitted(1), 21);
    let mut edge_admission = admission(3, 130);
    edge_admission.available_to_decider =
        AvailabilityTime::Supported(SupportedTime::new(time(120), time(130)).unwrap());
    let edge = FilingRevision {
        predecessor: before.id().clone(), successor: after.id().clone(),
        source_sha256: fc::source(), admission: edge_admission, public_proof: None,
    };
    let catalog = history(vec![admitted(before, 1, 11), admitted(after.clone(), 2, 21)], vec![edge]);
    let reader = disclosure(&fc::world(), false);
    let selection = select(&catalog, &query(&after, 3, 150), &reader);
    let mut proof = total(&selection);
    proof.admission.available_to_decider =
        AvailabilityTime::Supported(SupportedTime::new(time(125), time(140)).unwrap());
    let raw = visible(selection.project_reported_numeric(&timing(), &proof,
        &units(), &reader.context()).unwrap()).unwrap();
    let total = shown(render_numeric_total(Some(&raw), &request(Meaning::Energy, Meaning::Energy),
        TotalScope::Complete).unwrap());
    let reference = total.metadata().sources().values().next().unwrap().filing().unwrap();
    assert_eq!(reference.admission().available_to_decider, AvailabilityTime::at(time(21)));
    assert_eq!(reference.material_availability(),
        AvailabilityTime::Supported(SupportedTime::new(time(125), time(140)).unwrap()));
    assert_eq!(reference.material_sequence(), 3);
    let mut descriptor = records_common::descriptor();
    descriptor.subject = RecordSubject { kind: RecordSubjectKind::Cid, identity: scope("C000001") };
    for early in [
        AvailabilityTime::at(time(130)),
        AvailabilityTime::Supported(SupportedTime::new(time(100), time(150)).unwrap()),
    ] {
        descriptor.time = fpline_time::QuadTemporalStamp::new(interval(0, 100),
            timing().collection_time, early, timing().record_time);
        assert_eq!(Claim::from_numeric(raw.clone(), descriptor.clone(), BTreeMap::new(), &Label::public())
            .unwrap_err().refusal_code(), Some(208));
    }
    descriptor.time = fpline_time::QuadTemporalStamp::new(interval(0, 100),
        timing().collection_time, reference.material_availability(), timing().record_time);
    assert!(Claim::from_numeric(raw, descriptor, BTreeMap::new(), &Label::public()).is_ok());
    let built = visible(selection.project_reported_claim(&timing(), &proof,
        &units(), &reader.context()).unwrap()).unwrap();
    assert!(matches!(series(&built, &reader, Meaning::Energy), Rendered::Value { .. }));
}

#[test]
fn text_source_rights_follow_raw_reads_history_and_retained_calculations() {
    let source = SourceRights { source: digest("licensed text"), terms: digest("text terms") };
    let (mut spec, act) = fc::fixture(0, FilingVintage::OriginallyFiled, 11);
    spec.value = FilingValue::text("station caption").unwrap();
    spec.raw_token = "station caption".into();
    let cell = spec.key.cell.clone();
    spec.rights = RightsManifest::new([source]).unwrap();
    let fact = fc::build(spec.clone(), &act);
    spec.extraction = fc::parser("v2");
    spec.value = FilingValue::quantity(&energy(4)).unwrap();
    let corrected = FilingFact::reextract(&fact, spec, &act, &fc::restrictions(), &Label::public()).unwrap();
    let h = history(vec![admitted(fact.clone(), 1, 11)], vec![]);
    let q = FilingQuery { cell, policy: Some(FilingVintagePolicy::AsOriginallyFiled),
        cut: known(1, 150), parser: fc::parser("v1"), mode: FilingReadMode::Operational, require_fact: None };
    let mut reader = disclosure(&fc::world(), false);
    grant_forms(&mut reader, &[source], false,
        BTreeSet::from([DisclosureForm::TypedValue, DisclosureForm::FreeText]));
    let selected = select(&h, &q, &reader);
    assert!(matches!(selected.fact().value(), FilingValueView::Text(t) if t == "station caption"));
    assert!(matches!(fact.project(&reader.context()).unwrap(), Projected::Visible(Ok(_))));
    grant(&mut reader, &[source], false);
    assert_eq!(records_common::visible(fact.project(&reader.context()).unwrap()).unwrap_err().refusal_code(), Some(344));
    assert_eq!(visible(h.project(&q, &reader.context()).unwrap()).unwrap_err().refusal_code(), Some(344));
    assert_eq!(records_common::visible(corrected.project(&reader.context()).unwrap()).unwrap_err().refusal_code(), Some(344));
    let called = std::cell::Cell::new(false);
    let projection = project_filing_calculation(&fc::world(), &[&selected], &[], &Label::public(),
        &reader.context(), || { called.set(true); Ok::<_, RecordError>(()) }).unwrap();
    assert_eq!(records_common::visible(projection).unwrap_err().refusal_code(), Some(344));
    assert!(!called.get());
}

#[test]
fn a_numeric_issuer_amendment_and_its_cached_read_have_the_same_payload_permissions() {
    let source = SourceRights { source: digest("licensed original"), terms: digest("original terms") };
    let (mut spec, act) = fc::fixture(7, FilingVintage::OriginallyFiled, 11);
    spec.value = FilingValue::text("station caption").unwrap();
    spec.raw_token = "station caption".into();
    spec.rights = RightsManifest::new([source]).unwrap();
    let before = fc::build(spec, &act);
    let after = fc::make_fact(8, FilingVintage::Resubmitted(1), 21);
    let edge = FilingRevision { predecessor: before.id().clone(), successor: after.id().clone(),
        source_sha256: fc::source(), admission: admission(3, 21), public_proof: None };
    let h = history(vec![admitted(before, 1, 11), admitted(after.clone(), 2, 21)], vec![edge]);
    let mut reader = disclosure(&fc::world(), false);
    grant(&mut reader, &[source], false);
    let selection = select(&h, &query(&after, 3, 150), &reader);
    assert_eq!(selection.fact().id(), after.id());
    let projected = project_filing_calculation(&fc::world(), &[&selection], &[], &Label::public(),
        &reader.context(), || Ok::<_, RecordError>(selection.fact().raw_token().to_owned())).unwrap();
    assert_eq!(records_common::visible(projected).unwrap(), selection.fact().raw_token());
}
