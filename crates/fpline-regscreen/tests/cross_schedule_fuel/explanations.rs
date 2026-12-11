//! Synthetic documentary interpretations; no official-source or KA evidence.
use super::*;
use common::{digest, interval, time};
use fpline_time::AvailabilityTime;
use std::collections::BTreeSet;

fn reader(free_text: bool, exact_field: bool) -> records_common::Disclosure {
    let mut reader = qc::reader();
    if exact_field { reader.usage.sources.get_mut(&qc::rights()).unwrap().fields.insert(scope(FUEL_EXPLANATION_FIELD)); }
    let forms = if free_text { BTreeSet::from([DisclosureForm::TypedValue, DisclosureForm::FreeText]) }
        else { BTreeSet::from([DisclosureForm::TypedValue]) };
    reader.policy = DisclosurePolicy::new(2, vec![(fc::world(), Label::public())], vec![EntitlementGrant {
        id: scope("documentary-internal"), principal: scope("reviewer"), world: fc::world(),
        compartments: Label::new([Restriction::Internal]).unwrap(), purposes: [scope("fixture")].into(),
        access: EntitlementAccess::Content, validity: interval(-100_000, 40_000_000),
    }], vec![RightsGrant { id: scope("documentary-source"), source: qc::rights(), world: fc::world(),
        recipients: [reader.viewer.recipient().clone()].into(), purposes: [scope("fixture")].into(),
        venues: [reader.usage.venue.clone()].into(), forms, fields: [scope(FUEL_EXPLANATION_FIELD)].into(),
        byte_objects: BTreeSet::new(), reconstruction_inputs: BTreeSet::new(), required_conditions: BTreeSet::new(),
        validity: interval(-100_000, 40_000_000),
    }]).unwrap();
    reader
}
fn comparison_key(input: &CrossScheduleSnapshot, comparison: FuelComparison) -> FuelComparisonKey {
    FuelComparisonKey { case: input.cases[0].key.clone(), comparison }
}
fn evidence(input: &CrossScheduleSnapshot, key: &FuelComparisonKey, cause: FuelExplanationCause) -> FuelExplanation {
    FuelExplanation { cause, comparison_fingerprint: run(input).unwrap().comparison_fingerprint(key).unwrap(),
        source: fc::source(), locator: "synthetic issuer footnote, Page 520 note 7".into(), admission: qc::admission() }
}
fn project(input: &CrossScheduleSnapshot, key: FuelComparisonKey, explanation: FuelExplanation) -> Result<CrossScheduleView, CrossScheduleError> {
    let reader = reader(true, true);
    match input.project_with_explanations(&BTreeMap::new(), &BTreeMap::from([(key, explanation)]),
        &Label::public(), &reader.context()).unwrap() {
        Projected::Visible(result) => result, other => panic!("expected authorized documentary comparison: {other:?}"),
    }
}

#[test]
fn all_allowed_documentary_causes_preserve_exact_station_and_quarter_arithmetic() {
    for cause in [FuelExplanationCause::MidYearSystemChange, FuelExplanationCause::FootnotedReclassification,
        FuelExplanationCause::DocumentedLineConvention] {
        let input = stations(&[100, 200, 400], 600);
        let key = comparison_key(&input, FuelComparison::StationFuel);
        let explanation = evidence(&input, &key, cause);
        let mut expected = a(&input).unwrap();
        assert_eq!(expected.raw_delta, Some(qc::rat(100)));
        expected.class = FuelScreenClass::ExplainedDocumentary(cause);
        let view = project(&input, key.clone(), explanation.clone()).unwrap();
        assert_eq!(view.cases[&key.case].station_fuel.as_ref().unwrap().as_ref().unwrap(), &expected);
        assert_eq!(view.comparison_fingerprint(&key).unwrap(), explanation.comparison_fingerprint);

        let input = quarters(500, [100, 100, 100, 100]);
        let key = comparison_key(&input, FuelComparison::AnnualQuarters(scope("fuel")));
        let explanation = evidence(&input, &key, cause);
        let mut expected = b(&input).unwrap();
        assert_eq!(expected.delta, Some(qc::rat(100)));
        expected.class = FuelScreenClass::ExplainedDocumentary(cause);
        let view = project(&input, key.clone(), explanation).unwrap();
        assert_eq!(view.cases[&key.case].annual_quarters[&scope("fuel")].as_ref().unwrap(), &expected);
    }
}

#[test]
fn equal_residual_on_different_operands_or_an_actual_revised_filing_does_not_reuse_the_pin() {
    let input = stations(&[100, 200, 400], 600);
    let key = comparison_key(&input, FuelComparison::StationFuel);
    let explanation = evidence(&input, &key, FuelExplanationCause::FootnotedReclassification);
    let different = stations(&[110, 190, 400], 600);
    assert_eq!(a(&different).unwrap().raw_delta, a(&input).unwrap().raw_delta);
    assert_eq!(project(&different, key.clone(), explanation.clone()), Err(CrossScheduleError::SourceMismatch));

    let mut revised = input.clone();
    revised.cases[0].vintage = FilingVintage::Amended(1);
    let stations = revised.cases[0].station_fuel.as_mut().unwrap();
    let replace = |source: &mut FilingQuarterSource, value| {
        *source = qc::selected(source.binding.cell.clone(), FilingValue::quantity(&energy(value)).unwrap(),
            FilingVintage::Amended(1), FilingReadMode::Operational);
    };
    replace(&mut stations.page520_fuel, 600);
    for (row, amount) in stations.stations.iter_mut().zip([100, 200, 400]) { replace(&mut row.source, amount); }
    assert_eq!(a(&revised).unwrap().raw_delta, Some(qc::rat(100)));
    assert_ne!(run(&revised).unwrap().comparison_fingerprint(&key).unwrap(), explanation.comparison_fingerprint);
    assert_eq!(project(&revised, key, explanation), Err(CrossScheduleError::SourceMismatch));
}

#[test]
fn missing_subtotal_and_derived_quarter_dispositions_cannot_be_explained_away() {
    let input = stations(&[100, 200, 400], 600);
    let key = comparison_key(&input, FuelComparison::StationFuel);
    let explanation = evidence(&input, &key, FuelExplanationCause::MidYearSystemChange);
    let mut missing = input.clone();
    missing.cases[0].station_fuel.as_mut().unwrap().stations[0].source.selected = None;
    let result = project(&missing, key.clone(), explanation.clone()).unwrap();
    assert_eq!(result.cases[&key.case].station_fuel.as_ref().unwrap().as_ref().unwrap().class, FuelScreenClass::MissingInputs);
    let consistent = stations(&[100, 200, 400], 700);
    let result = project(&consistent, key.clone(), explanation.clone()).unwrap();
    assert_eq!(result.cases[&key.case].station_fuel.as_ref().unwrap().as_ref().unwrap().class, FuelScreenClass::Consistent);
    let ambiguous = stations(&[100, 200, 300, 600], 600);
    let result = project(&ambiguous, key.clone(), explanation).unwrap();
    assert_eq!(result.cases[&key.case].station_fuel.as_ref().unwrap().as_ref().unwrap().class,
        FuelScreenClass::Unsupported(FuelUnsupported::AmbiguousSubtotal));

    let mut input = quarters(500, [100, 100, 100, 100]);
    let key = comparison_key(&input, FuelComparison::AnnualQuarters(scope("fuel")));
    let explanation = evidence(&input, &key, FuelExplanationCause::DocumentedLineConvention);
    let line = &mut input.cases[0].annual_quarters[0];
    line.quarters[3].inputs = FilingQuarterInputs::AnnualMinusYtd { annual: line.annual.clone(), through_q3: qc::ytd(3, 300) };
    let result = project(&input, key.clone(), explanation).unwrap();
    assert_eq!(result.cases[&key.case].annual_quarters[&scope("fuel")].as_ref().unwrap().class,
        FuelScreenClass::Unsupported(FuelUnsupported::ConstructionIdentity));
}

#[test]
fn future_admission_and_wrong_comparison_target_refuse_after_complete_disclosure() {
    let input = stations(&[100, 200, 400], 600);
    let key = comparison_key(&input, FuelComparison::StationFuel);
    let explanation = evidence(&input, &key, FuelExplanationCause::MidYearSystemChange);
    let mut future = explanation.clone();
    future.admission.available_to_decider = AvailabilityTime::at(time(input.cut.at().unix_seconds() + 1));
    assert_eq!(project(&input, key.clone(), future), Err(CrossScheduleError::AvailabilityLookahead));
    let mut other = key; other.comparison = FuelComparison::AnnualQuarters(scope("fuel"));
    assert_eq!(project(&input, other, explanation), Err(CrossScheduleError::SourceMismatch));
}

#[test]
fn both_free_text_and_the_exact_explanation_field_are_required_before_diagnostics() {
    let mut input = stations(&[100, 200, 400], 600);
    let key = comparison_key(&input, FuelComparison::StationFuel);
    let mut explanation = evidence(&input, &key, FuelExplanationCause::MidYearSystemChange);
    explanation.comparison_fingerprint = digest("malformed documentary pin");
    input.cases[0].annual_filing_id = scope("incorrect-hidden-filing");
    let explanations = BTreeMap::from([(key, explanation)]);
    for reader in [reader(false, true), reader(true, false)] {
        assert!(matches!(input.project_with_explanations(&BTreeMap::new(), &explanations,
            &Label::public(), &reader.context()).unwrap(), Projected::NotFound));
    }
}

#[test]
fn documentary_pins_are_permutation_invariant_and_do_not_admit_physical_attribution() {
    let mut input = stations(&[100, 200, 400], 600);
    let key = comparison_key(&input, FuelComparison::StationFuel);
    let explanation = evidence(&input, &key, FuelExplanationCause::MidYearSystemChange);
    input.cases[0].station_fuel.as_mut().unwrap().stations.reverse();
    assert_eq!(run(&input).unwrap().comparison_fingerprint(&key).unwrap(), explanation.comparison_fingerprint);
    let reader = reader(true, true);
    let map = BTreeMap::from([(key, explanation)]);
    let Projected::Visible(Err(error)) = input.project_for_with_explanations(CrossSchedulePurpose::MeterBias,
        &BTreeMap::new(), &map, &Label::public(), &reader.context()).unwrap() else { panic!("typed refusal"); };
    assert_eq!(error.refusal_code(), Some(104));

    // Quarter comparability maps are separately admitted inputs at the pure
    // engine boundary and must be part of the documentary operand commitment.
    let input = quarters(500, [100, 100, 100, 100]);
    let key = comparison_key(&input, FuelComparison::AnnualQuarters(scope("fuel")));
    let mut view = run(&input).unwrap();
    let original = view.comparison_fingerprint(&key).unwrap();
    view.snapshot.cases[0].annual_quarters[0].quarters[0].contract.mapping_source =
        SourceSha256::parse_hex(&digest("another quarter comparability map").to_hex()).unwrap();
    assert_ne!(view.comparison_fingerprint(&key).unwrap(), original);
}
