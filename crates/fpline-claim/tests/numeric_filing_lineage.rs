//! Synthetic filing selections carried through real qualified numeric paths.
//! These are source-owner handoff fixtures, not extractor/authentication gates.
mod common;
mod records_common;
mod filing_common;

use common::{digest, energy, interval, request, scope, time};
use filing_common as fc;
use records_common::{Disclosure, disclosure, known};
use fpline_claim::*;
use fpline_time::{AvailabilityTime, QuadTemporalStamp, SupportedTime, TimeEvidence, TimeSource};
use fpline_units::{BasisId, ClaimId, HvBasis, Rational, Registry, WaterBasis};
use std::collections::{BTreeMap, BTreeSet};

const DAILY: TemporalResolution = TemporalResolution::DailyOrCoarser;

fn timing() -> FilingClaimTiming {
    FilingClaimTiming {
        collection_time: SupportedTime::at(time(13)),
        record_time: TimeEvidence::new(TimeSource::Filing, time(14), Some(0)).unwrap(),
        validity: interval(0, 2000), review_by: None,
    }
}
fn visible<T: std::fmt::Debug>(value: Projected<Result<T, FilingQueryError>>) -> T {
    match value { Projected::Visible(Ok(value)) => value, other => panic!("expected selected value: {other:?}") }
}
fn shown<T: std::fmt::Debug>(value: Rendered<T>) -> T {
    match value { Rendered::Value { value, .. } => value, other => panic!("expected rendered value: {other:?}") }
}
fn select(fact: &FilingFact, principal: &str, reader: &Disclosure) -> FilingSelection {
    let history = FilingHistory::from_admitted(FilingDecisionScope {
        world: fc::world(), context: scope("filing-context"), principal: scope(principal),
        observation_policy: digest("synthetic pinned observation policy"),
    }, vec![AdmittedFilingFact {
        fact: fact.clone(), admission: FilingAdmission {
            sequence: 1, ordinal: 0, available_to_decider: AvailabilityTime::at(time(11)),
            witness: digest("synthetic original source admission"), restrictions: fc::restrictions(),
        }, public_proof: None,
    }], vec![], vec![]).unwrap();
    visible(history.project(&FilingQuery {
        cell: fc::cell("520", "synthetic-receipts"), policy: Some(FilingVintagePolicy::LatestAsKnownAt(time(150))),
        cut: known(20, 150), parser: fc::parser("v1"), mode: FilingReadMode::Operational, require_fact: None,
    }, &reader.context()).unwrap())
}
fn total(selection: &FilingSelection, witness: &str) -> FilingIntervalTotalAdmission {
    FilingIntervalTotalAdmission {
        fact: selection.fact().id().clone(),
        admission: FilingAdmission {
            sequence: 2, ordinal: 0, available_to_decider: AvailabilityTime::at(time(12)),
            witness: digest(witness), restrictions: fc::restrictions(),
        },
    }
}
fn numeric(selection: &FilingSelection, total: &FilingIntervalTotalAdmission, reader: &Disclosure) -> NumericClaim {
    let registry = Registry::new(vec![energy(0).basis_row().clone()], vec![]).unwrap();
    visible(selection.project_reported_numeric(&timing(), total, &registry, &reader.context()).unwrap())
}
fn qualified(name: &str, selection: &FilingSelection) -> QualifiedTransform {
    let registry = common::registry();
    let id = TransformId::parse(name).unwrap();
    registry.qualify(&id, &TransformWitness {
        registry_digest: registry.digest(), contract_digest: registry.contract(&id).unwrap().digest(),
        receipt: digest("synthetic admitted transform; not a gate qualification"),
        status: QualificationStatus::Passed, validity: timing().validity,
        scope: selection.fact().reporting_scope().clone(), purpose: Purpose::AsFiled,
        admitted_sequence: 1, availability: AvailabilityTime::at(time(0)),
    }, selection.cut()).unwrap()
}
fn series(numeric: &NumericClaim) -> NumericSeriesView {
    shown(render_numeric_series(Some(numeric), &request(Meaning::Energy, Meaning::Energy)).unwrap())
}
fn descriptor(bounds: (i64, i64), availability: AvailabilityTime) -> ClaimDescriptor {
    ClaimDescriptor {
        subject: RecordSubject { kind: RecordSubjectKind::Cid, identity: scope("C000001") },
        time: QuadTemporalStamp::new(interval(bounds.0, bounds.1), timing().collection_time,
            availability, TimeEvidence::new(TimeSource::Filing, time(200), Some(0)).unwrap()),
        provenance: RecordProvenance::default(), authority: ClaimAuthority::Computed, forecast: None,
        additional_label: Label::public(), rights: RightsManifest::new([]).unwrap(),
        existence: Existence::Under(Label::public()),
    }
}
fn wrap(numeric: NumericClaim, bounds: (i64, i64)) -> Claim {
    Claim::from_numeric(numeric, descriptor(bounds, AvailabilityTime::at(time(20))),
        BTreeMap::new(), &Label::public()).unwrap()
}
fn heat(selection: &FilingSelection) -> NumericClaim {
    let reporting = selection.fact().reporting_scope().clone();
    let evidence = Evidence::source(SourceEvidence::Measured {
        verification: digest("synthetic heating measurement"), domain: reporting.clone(),
    }, Purpose::AsFiled, reporting);
    let state = ClaimState::evaluate(&evidence, &StateFacts {
        observation: Observation::Observed, assessment: EvidenceAssessment::Admitted,
        validity: timing().validity, review_by: None, admitted_sequence: 1,
        availability: AvailabilityTime::at(time(11)), supersession: None,
        comparisons: vec![], settlement: SettlementEvidence::NotApplicable,
    }, selection.cut(), ViewDecision::Visible);
    let cell = SupportCell::new(scope("C000001"), interval(0, 100));
    let input = ClaimInput::new(ClaimInputParts {
        evidence, state, coverage: Coverage::complete(Support::new(vec![cell.clone()]).unwrap()).unwrap(),
        validity: timing().validity,
        dimension: Dimension::heating_value_with_basis(BasisId::parse("BASE-GAS").unwrap(),
            BasisId::parse("BTU-IT").unwrap(), WaterBasis::Dry, HvBasis::GrossReal),
        role: InputRole::HeatingValue, world: fc::world(), calibration: Calibration::Uncalibrated,
        origin: DataOrigin::Public, resolution: DAILY,
    }).unwrap();
    NumericClaim::from_admitted(input, ScalarSemantics::ConstantIntensive,
        vec![(cell, Rational::from_integer(1000))], ClaimId::parse("clm_synthetic_heat").unwrap(),
        RenderMetadata::new("synthetic heat observation", "synthetic instrument uncertainty").unwrap()).unwrap()
}

#[test]
fn union_spatial_shift_and_join_keep_the_complete_filing_source() {
    let fact = fc::make_fact(7, FilingVintage::OriginallyFiled, 11);
    let reader = disclosure(&fc::world(), false);
    let selection = select(&fact, "original-decider", &reader);
    let admitted = total(&selection, "synthetic period-total admission");
    let leaf = numeric(&selection, &admitted, &reader);
    let original = series(&leaf).metadata().sources().clone();
    assert_eq!(original.keys().cloned().collect::<BTreeSet<_>>(),
        BTreeSet::from([NumericSourceId::Filing(fact.id().clone())]));

    let union = NumericClaim::additive_union(&[&leaf, &leaf],
        &qualified("transform.additive_union", &selection), DAILY).unwrap();
    let population = NumericClaim::spatial_aggregate(&[&union],
        &qualified("transform.spatial_aggregate", &selection), DAILY).unwrap();
    let shifted = population.pushforward(50, digest("synthetic time map"),
        &qualified("transform.pushforward", &selection), DAILY).unwrap();
    for value in [&union, &population, &shifted] {
        assert_eq!(series(value).metadata().sources(), &original);
    }
    assert_eq!(series(&shifted).values(), &BTreeMap::from([(
        SupportCell::new(scope("C000001"), interval(50, 150)), Rational::from_integer(7),
    )]));
    assert_eq!(series(&shifted).metadata().transforms().len(), 3);
    let joined = leaf.identity_join(&leaf, common::domain("C000001", 0, 100),
        &qualified("transform.identity_join", &selection), DAILY).unwrap();
    let paired = shown(render_numeric_join(Some(&joined), &request(Meaning::Energy, Meaning::Energy)).unwrap());
    assert_eq!(paired.metadata().sources(), &original);
    assert_eq!(paired.values().values().next(), Some(&(Rational::from_integer(7), Rational::from_integer(7))));

    let record = wrap(shifted, (50, 150));
    let projected = records_common::visible(record.project(&reader.context(),
        &request(Meaning::Energy, Meaning::Energy)).unwrap()).unwrap();
    assert_eq!(shown(projected).metadata().sources(), &original);
}

#[test]
fn weighted_mix_names_the_actual_filing_energy_source_separately_from_heat() {
    let fact = fc::make_fact(70, FilingVintage::OriginallyFiled, 11);
    let reader = disclosure(&fc::world(), false);
    let selection = select(&fact, "original-decider", &reader);
    let admitted = total(&selection, "synthetic period-total admission");
    let energy = numeric(&selection, &admitted, &reader);
    let heat = heat(&selection);
    let mixed = NumericClaim::weighted_heat_mix(&[(&heat, &energy)],
        &qualified("transform.spatial_aggregate", &selection), &MixRule {
            id: scope("mix.energy_weighted_heat"), witness: digest("synthetic energy-weight rule"),
            weight_basis: WeightBasis::Energy,
        }, DAILY).unwrap();
    let view = shown(render_numeric_mix(Some(&mixed), &request(Meaning::Other, Meaning::Other)).unwrap());
    assert_eq!(view.values()[&interval(0, 100)].value(), Rational::from_integer(1000));
    assert_eq!(view.inputs()[0].energy_sources(),
        &BTreeSet::from([NumericSourceId::Filing(fact.id().clone())]));
    assert_eq!(view.inputs()[0].heating_sources(),
        &BTreeSet::from([NumericSourceId::Claim(ClaimId::parse("clm_synthetic_heat").unwrap())]));
    let source = view.metadata().sources()[&NumericSourceId::Filing(fact.id().clone())].filing().unwrap();
    assert_eq!(source.total_admission(), &admitted);
    assert_eq!(source.selection_digest(), selection.selection_digest());
    assert_eq!(source.cut(), selection.cut());
    assert_eq!(source.material_availability(), AvailabilityTime::at(time(12)));
    assert_eq!(source.material_sequence(), 2);
    assert!(source.material_witnesses().contains(&admitted.admission.witness));
}

#[test]
fn one_filing_identity_cannot_silently_merge_different_selected_or_concept_evidence() {
    let fact = fc::make_fact(7, FilingVintage::OriginallyFiled, 11);
    let reader = disclosure(&fc::world(), false);
    let first = select(&fact, "original-decider", &reader);
    let other_decider = select(&fact, "different-original-decider", &reader);
    let baseline = numeric(&first, &total(&first, "concept-one"), &reader);
    for alternate in [
        numeric(&first, &total(&first, "concept-two"), &reader),
        numeric(&other_decider, &total(&other_decider, "concept-one"), &reader),
    ] {
        let error = NumericClaim::additive_union(&[&baseline, &alternate],
            &qualified("transform.additive_union", &first), DAILY).unwrap_err();
        assert_eq!(common::refusal(error).code, RefusalCode::Conflicted);
    }
}

#[test]
fn transformed_filing_rewrapping_cannot_weaken_labels_or_expose_existence() {
    let (mut spec, act) = fc::fixture(7, FilingVintage::OriginallyFiled, 11);
    spec.confidentiality = Label::new([Restriction::Internal]).unwrap();
    let fact = fc::build(spec, &act);
    let authorized = disclosure(&fc::world(), true);
    let outsider = disclosure(&fc::world(), false);
    let selection = select(&fact, "original-decider", &authorized);
    let leaf = numeric(&selection, &total(&selection, "private period-total admission"), &authorized);
    let shifted = leaf.pushforward(50, digest("synthetic private time map"),
        &qualified("transform.pushforward", &selection), DAILY).unwrap();
    // Public caller rows and Under(public) cannot erase the carried source floor.
    let record = Claim::from_numeric(shifted, descriptor((50, 150), AvailabilityTime::at(time(20))),
        BTreeMap::from([(RecordInputId::Filing(fact.id().clone()), fc::restrictions())]),
        &Label::public()).unwrap();
    assert!(matches!(record.project(&outsider.context(), &request(Meaning::Energy, Meaning::Energy)).unwrap(),
        Projected::NotFound));
    assert!(matches!(record.project(&authorized.context(), &request(Meaning::Energy, Meaning::Energy)).unwrap(),
        Projected::Visible(Ok(Rendered::Value { .. }))));
}

#[test]
fn immutable_claim_identity_binds_selection_and_mapping_even_when_value_is_unchanged() {
    let fact = fc::make_fact(7, FilingVintage::OriginallyFiled, 11);
    let reader = disclosure(&fc::world(), false);
    let first = select(&fact, "original-decider", &reader);
    let alternate = select(&fact, "different-original-decider", &reader);
    let make = |selected: &FilingSelection, proof: &str| wrap(numeric(selected,
        &total(selected, proof), &reader), (0, 100));
    let a = make(&first, "concept-one");
    let a_again = make(&first, "concept-one");
    let changed_map = make(&first, "concept-two");
    let changed_scope = make(&alternate, "concept-one");
    assert_eq!(a.id(), a_again.id());
    assert_ne!(a.id(), changed_map.id());
    assert_ne!(a.id(), changed_scope.id());
    assert!(a.verify_identity() && changed_map.verify_identity() && changed_scope.verify_identity());
}

#[test]
fn wrapper_clocks_cannot_backdate_source_evidence_or_invent_unrelated_filing_inputs() {
    let fact = fc::make_fact(7, FilingVintage::OriginallyFiled, 11);
    let reader = disclosure(&fc::world(), false);
    let selection = select(&fact, "original-decider", &reader);
    let mut admitted = total(&selection, "uncertain concept admission");
    admitted.admission.available_to_decider =
        AvailabilityTime::Supported(SupportedTime::new(time(12), time(15)).unwrap());
    let leaf = numeric(&selection, &admitted, &reader);
    for claimed in [
        AvailabilityTime::at(time(11)),
        AvailabilityTime::Supported(SupportedTime::new(time(11), time(16)).unwrap()),
        AvailabilityTime::Supported(SupportedTime::new(time(13), time(14)).unwrap()),
    ] {
        let error = Claim::from_numeric(leaf.clone(), descriptor((0, 100), claimed),
            BTreeMap::new(), &Label::public()).unwrap_err();
        assert_eq!(error.refusal_code(), Some(208));
    }
    for claimed in [AvailabilityTime::Unknown, AvailabilityTime::at(time(20))] {
        assert!(Claim::from_numeric(leaf.clone(), descriptor((0, 100), claimed),
            BTreeMap::new(), &Label::public()).unwrap().verify_identity());
    }
    let extra = BTreeMap::from([(RecordInputId::Filing(FilingFactId::parse("ff_unrelated").unwrap()),
        fc::restrictions())]);
    assert!(matches!(Claim::from_numeric(leaf, descriptor((0, 100), AvailabilityTime::at(time(20))),
        extra, &Label::public()), Err(RecordError::Invalid(_))));
}
