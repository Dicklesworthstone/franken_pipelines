mod common;
use common::*;
use fpline_claim::*;
use fpline_units::{BasisId, ClaimId, HvBasis, KindId, Rational, WaterBasis};
use std::collections::BTreeMap;

const DAY: i64 = 86_400;
const DAILY: TemporalResolution = TemporalResolution::DailyOrCoarser;
fn cell(subject: &str, a: i64, b: i64) -> SupportCell {
    SupportCell::new(scope(subject), interval(a, b))
}
fn metadata() -> RenderMetadata { RenderMetadata::new("original filing", "source uncertainty retained").unwrap() }
fn numeric(id: &str, subject: &str, dimension: Dimension, semantics: ScalarSemantics,
    bounds: (i64, i64), values: &[(i64, i64, i128)]) -> NumericClaim {
    numeric_at(id, subject, dimension, semantics, bounds, values, DAILY)
}
fn numeric_at(id: &str, subject: &str, dimension: Dimension, semantics: ScalarSemantics,
    bounds: (i64, i64), values: &[(i64, i64, i128)], resolution: TemporalResolution) -> NumericClaim {
    let cells: Vec<_> = values.iter().map(|(a, b, value)| (cell(subject, *a, *b), Rational::from_integer(*value))).collect();
    let observed = Support::new(cells.iter().map(|(cell, _)| cell.clone()).collect()).unwrap();
    let coverage = Coverage::measured(domain(subject, bounds.0, bounds.1), observed).unwrap();
    NumericClaim::from_admitted(
        input(reported(), coverage, InputRole::Series, dimension, resolution),
        semantics, cells, ClaimId::parse(&format!("clm_{id}")).unwrap(), metadata(),
    ).unwrap()
}
fn total_claim(id: &str, subject: &str, bounds: (i64, i64), values: &[(i64, i64, i128)]) -> NumericClaim {
    numeric(id, subject, energy_dimension(), ScalarSemantics::IntervalTotal, bounds, values)
}
fn display_request() -> UseRequest { request(Meaning::Other, Meaning::Other) }
fn value<T: std::fmt::Debug>(rendered: Rendered<T>) -> T {
    match rendered { Rendered::Value { value, .. } => value, other => panic!("expected value: {other:?}") }
}
fn total(claim: &NumericClaim, scope: TotalScope) -> Result<NumericTotal, ClaimError> {
    render_numeric_total(Some(claim), &display_request(), scope).map(value)
}
fn gas_rate(water: WaterBasis) -> Dimension {
    Dimension::gas_volume_rate(BasisId::parse("BASE-GAS").unwrap(), water)
}
fn heat_dimension(water: WaterBasis) -> Dimension {
    Dimension::heating_value_with_basis(BasisId::parse("BASE-GAS").unwrap(),
        BasisId::parse("BTU-IT").unwrap(), water, HvBasis::GrossReal)
}

#[test]
fn numeric_union_matches_independent_disjoint_and_overlap_answers() {
    let a = total_claim("monday", "system", (0, DAY), &[(0, DAY, 410_000)]);
    let b = total_claim("tuesday", "system", (DAY, 2*DAY), &[(DAY, 2*DAY, 395_000)]);
    let transform = qualified("transform.additive_union");
    let sum = NumericClaim::additive_union(&[&a, &b], &transform, DAILY).unwrap();
    let shown = total(&sum, TotalScope::Complete).unwrap();
    assert_eq!(shown.value(), Rational::from_integer(805_000));
    assert_eq!(shown.metadata().sources().len(), 2);
    assert_eq!(shown.metadata().coverage().measured_fraction().unwrap(), Rational::ONE);
    let reference = shown.metadata().transforms().iter().next().unwrap();
    assert_eq!(reference.id(), transform.contract().id());
    assert_eq!(reference.registry(), transform.registry_digest());
    assert_eq!(reference.qualification(), transform.witness());
    let reversed = NumericClaim::additive_union(&[&b, &a], &transform, DAILY).unwrap();
    assert_eq!(total(&reversed, TotalScope::Complete).unwrap(), shown);
    let early = total_claim("early", "system", (0, 4*DAY), &[
        (0, DAY, 410_000), (DAY, 2*DAY, 395_000), (2*DAY, 3*DAY, 402_000), (3*DAY, 4*DAY, 399_000)]);
    let later = total_claim("later", "system", (2*DAY, 6*DAY), &[
        (2*DAY, 3*DAY, 402_000), (3*DAY, 4*DAY, 399_000), (4*DAY, 5*DAY, 405_000), (5*DAY, 6*DAY, 401_000)]);
    let overlap = NumericClaim::additive_union(&[&early, &later], &transform, DAILY).unwrap();
    assert_eq!(total(&overlap, TotalScope::Complete).unwrap().value(), Rational::from_integer(2_412_000));
    let wrong = total_claim("wrong", "system", (2*DAY, 3*DAY), &[(2*DAY, 3*DAY, 402_001)]);
    assert_eq!(refusal(NumericClaim::additive_union(&[&early, &wrong], &transform, DAILY).unwrap_err()).code, RefusalCode::Conflicted);
}

#[test]
fn integration_computes_observed_duration_and_requires_explicit_partial_total() {
    let rate = numeric("rate", "system", Dimension::rate(KindId::Energy, BasisId::parse("BTU-IT").unwrap()),
        ScalarSemantics::ConstantRatePerSecond, (0, 3*DAY), &[(0, DAY, 2), (2*DAY, 3*DAY, 3)]);
    let integrated = rate.integrate(domain("system", 0, 3*DAY), &qualified("transform.integrate"), DAILY).unwrap();
    assert_eq!(refusal(total(&integrated, TotalScope::Complete).unwrap_err()).code, RefusalCode::SupportMismatch);
    let partial = total(&integrated, TotalScope::Covered).unwrap();
    assert_eq!(partial.value(), Rational::from_integer(5 * i128::from(DAY)));
    assert_eq!(partial.scope(), TotalScope::Covered);
    assert_eq!(partial.metadata().coverage().measured_fraction().unwrap(), rat(2, 3));
    assert_eq!(partial.metadata().coverage().missing().seconds().unwrap(), DAY as u128);
    assert_eq!(refusal(total(&rate, TotalScope::Complete).unwrap_err()).code, RefusalCode::NonAdditiveAggregate);
}

#[test]
fn gas_heat_and_integration_retain_eighteen_hours_and_intraday_ceiling() {
    let gas = numeric("gas", "meter", gas_rate(WaterBasis::Dry),
        ScalarSemantics::ConstantRatePerSecond, (0, 24*3600), &[(0, 24*3600, 2)]);
    let heat = numeric("heat", "meter", heat_dimension(WaterBasis::Dry),
        ScalarSemantics::ConstantIntensive, (6*3600, 30*3600), &[(6*3600, 30*3600, 3)]);
    let product = gas.pointwise_heat(&heat, &qualified("transform.pointwise"), TemporalResolution::Intraday).unwrap();
    let shown = value(render_numeric_series(Some(&product), &display_request()).unwrap());
    assert_eq!(shown.values(), &BTreeMap::from([(cell("meter", 6*3600, 24*3600), Rational::from_integer(6))]));
    assert_eq!(shown.metadata().coverage().domain().seconds().unwrap(), 18*3600);
    assert_eq!(shown.metadata().admission().ceiling(), Ceiling::Uncalibrated);
    // The hourly product integrates to hourly totals, so it stays Intraday; only the
    // rendered total sums them.
    let integrate = |resolution| product.integrate(domain("meter", 6*3600, 24*3600), &qualified("transform.integrate"), resolution);
    assert_eq!(refusal(integrate(DAILY).unwrap_err()).code, RefusalCode::IntradayCap);
    let integrated = integrate(TemporalResolution::Intraday).unwrap();
    let output = total(&integrated, TotalScope::Complete).unwrap();
    assert_eq!(output.value(), Rational::from_integer(388_800));
    assert_eq!(output.metadata().sources().len(), 2);
    assert_eq!(output.metadata().transforms().len(), 2);
    assert_eq!(output.metadata().admission().ceiling(), Ceiling::Uncalibrated);
}

#[test]
fn integrating_hourly_rates_keeps_one_total_per_hour_so_it_cannot_be_labelled_daily() {
    // 24 distinct hourly gas rates over one day, honestly declared Intraday.
    let hours: Vec<_> = (0..24).map(|h| (h*3600, (h+1)*3600, (h+1) as i128)).collect();
    let gas = numeric_at("hourlygas", "meter", gas_rate(WaterBasis::Dry),
        ScalarSemantics::ConstantRatePerSecond, (0, 24*3600), &hours, TemporalResolution::Intraday);
    let integrate = |resolution| gas.integrate(domain("meter", 0, 24*3600), &qualified("transform.integrate"), resolution);
    assert_eq!(refusal(integrate(DAILY).unwrap_err()).code, RefusalCode::IntradayCap);
    let integrated = integrate(TemporalResolution::Intraday).unwrap();
    // The integral is a series of 24 hourly totals, not one daily cell.
    let shown = value(render_numeric_series(Some(&integrated), &display_request()).unwrap());
    let expected: BTreeMap<_, _> = (0..24i64)
        .map(|h| (cell("meter", h*3600, (h+1)*3600), Rational::from_integer(i128::from(h+1) * 3600)))
        .collect();
    assert_eq!(shown.values(), &expected);
    // Only the rendered total sums across hours: 3600 * (1 + ... + 24).
    assert_eq!(total(&integrated, TotalScope::Complete).unwrap().value(), Rational::from_integer(1_080_000));
    // Integrating each hour separately and unioning the touching totals back into a
    // whole day cannot reach a daily label either.
    let first_hour = gas.integrate(domain("meter", 0, 3600), &qualified("transform.integrate"), DAILY);
    assert_eq!(refusal(first_hour.unwrap_err()).code, RefusalCode::IntradayCap);
}

#[test]
fn missing_heat_is_a_gap_and_total_cells_cannot_be_silently_apportioned() {
    let gas = numeric("gasgap", "meter", gas_rate(WaterBasis::Dry),
        ScalarSemantics::ConstantRatePerSecond, (0, 10), &[(0, 10, 2)]);
    let heat = numeric("heatgap", "meter", heat_dimension(WaterBasis::Dry),
        ScalarSemantics::ConstantIntensive, (0, 10), &[(4, 10, 3)]);
    let product = gas.pointwise_heat(&heat, &qualified("transform.pointwise"), DAILY).unwrap();
    let integrated = product.integrate(domain("meter", 0, 10), &qualified("transform.integrate"), DAILY).unwrap();
    let output = total(&integrated, TotalScope::Covered).unwrap();
    assert_eq!(output.value(), Rational::from_integer(36));
    assert_eq!(output.metadata().coverage().measured_fraction().unwrap(), rat(3, 5));
    assert_eq!(output.metadata().coverage().missing(), &domain("meter", 0, 4));
    let gas_total = numeric("gastotal", "meter", Dimension::gas_volume(BasisId::parse("BASE-GAS").unwrap(), WaterBasis::Dry),
        ScalarSemantics::IntervalTotal, (0, 10), &[(0, 10, 20)]);
    assert_eq!(refusal(gas_total.pointwise_heat(&heat, &qualified("transform.pointwise"), DAILY).unwrap_err()).code, RefusalCode::SupportMismatch);
}

#[test]
fn numeric_heat_requires_explicit_matching_conventions_and_positive_values() {
    let gas = numeric("gasdry", "meter", gas_rate(WaterBasis::Dry),
        ScalarSemantics::ConstantRatePerSecond, (0, 24), &[(0, 24, 2)]);
    let saturated = numeric("heatsaturated", "meter", heat_dimension(WaterBasis::Saturated),
        ScalarSemantics::ConstantIntensive, (0, 24), &[(0, 24, 3)]);
    assert_eq!(refusal(gas.pointwise_heat(&saturated, &qualified("transform.pointwise"), DAILY).unwrap_err()).code, RefusalCode::HeatingValueOrEosMismatch);
    let unspecified_gas = numeric("gasunspecified", "meter", Dimension::rate(KindId::GasVolume, BasisId::parse("BASE-GAS").unwrap()),
        ScalarSemantics::ConstantRatePerSecond, (0, 24), &[(0, 24, 2)]);
    let unspecified_heat = numeric("heatunspecified", "meter",
        Dimension::heating_value(BasisId::parse("BASE-GAS").unwrap(), BasisId::parse("BTU-IT").unwrap()),
        ScalarSemantics::ConstantIntensive, (0, 24), &[(0, 24, 3)]);
    assert_eq!(refusal(unspecified_gas.pointwise_heat(&unspecified_heat, &qualified("transform.pointwise"), DAILY).unwrap_err()).code, RefusalCode::HeatingValueOrEosMismatch);
    for amount in [Rational::ZERO, Rational::from_integer(-1)] {
        let source = input(reported(), Coverage::complete(domain("meter", 0, 24)).unwrap(),
            InputRole::HeatingValue, heat_dimension(WaterBasis::Dry), DAILY);
        assert_eq!(refusal(NumericClaim::from_admitted(source, ScalarSemantics::ConstantIntensive,
            vec![(cell("meter", 0, 24), amount)], ClaimId::parse("clm_bad_heat").unwrap(), metadata()).unwrap_err()).code, RefusalCode::HeatingValueOrEosMismatch);
    }
}

#[test]
fn spatial_and_shift_execute_values_and_retain_map_parameters() {
    let a = total_claim("a", "a", (0, 1), &[(0, 1, 10)]);
    let b = total_claim("b", "b", (0, 1), &[(0, 1, 20)]);
    let population = NumericClaim::spatial_aggregate(&[&a, &b], &qualified("transform.spatial_aggregate"), DAILY).unwrap();
    let map = digest("explicit temporal map");
    let shifted = population.pushforward(100, map, &qualified("transform.pushforward"), DAILY).unwrap();
    let shown = total(&shifted, TotalScope::Complete).unwrap();
    assert_eq!(shown.value(), Rational::from_integer(30));
    assert_eq!(shown.metadata().coverage().domain(), &domain("a", 100, 101).union(&domain("b", 100, 101)).unwrap());
    assert!(shown.metadata().transforms().iter().any(|t| t.shift() == Some((100, map))));
    assert_eq!(shown.metadata().transforms().len(), 2);
    assert_eq!(shown.metadata().sources().len(), 2);
}

fn restricted_numeric(view: ViewDecision, evidence: Evidence, source_facts: StateFacts) -> NumericClaim {
    let computed = ClaimState::evaluate(&evidence, &source_facts, &cut(10), view);
    let source = ClaimInput::new(ClaimInputParts {
        evidence, state: computed, coverage: Coverage::complete(domain("private", 0, 2)).unwrap(),
        validity: source_facts.validity, dimension: energy_dimension(), role: InputRole::Series,
        world: fpline_units::WorldId::parse("shp.fixture").unwrap(), calibration: Calibration::Uncalibrated,
        origin: DataOrigin::Public, resolution: DAILY,
    }).unwrap();
    NumericClaim::from_admitted(source, ScalarSemantics::IntervalTotal,
        vec![(cell("private", 0, 1), Rational::from_integer(i128::MAX)), (cell("private", 1, 2), Rational::ONE)],
        ClaimId::parse("clm_private").unwrap(), metadata()).unwrap()
}

#[test]
fn state_precedes_semantic_errors_overflow_and_numeric_composition() {
    let hidden = restricted_numeric(ViewDecision::HideExistence, source(SourceEvidence::Assertion), facts());
    assert_eq!(render_numeric_total(Some(&hidden), &display_request(), TotalScope::Complete).unwrap(),
        render_numeric_total(None, &display_request(), TotalScope::Complete).unwrap());
    assert!(!format!("{hidden:?}").contains(&i128::MAX.to_string()));
    let redacted = restricted_numeric(ViewDecision::Redacted { lane: scope("private") }, reported(), facts());
    assert!(matches!(render_numeric_total(Some(&redacted), &display_request(), TotalScope::Complete).unwrap(),
        Rendered::State { blocking: BlockingAxis::Visibility(_) }));
    let mut stale_facts = facts();
    stale_facts.validity = interval(-100, 0);
    let stale = restricted_numeric(ViewDecision::Visible, reported(), stale_facts);
    assert!(matches!(render_numeric_total(Some(&stale), &display_request(), TotalScope::Complete).unwrap(),
        Rendered::State { blocking: BlockingAxis::Freshness(_) }));
    let other = total_claim("other", "private", (0, 1), &[(0, 1, -1)]);
    let forward = NumericClaim::additive_union(&[&hidden, &other], &qualified("transform.additive_union"), DAILY).unwrap_err();
    let reverse = NumericClaim::additive_union(&[&other, &hidden], &qualified("transform.additive_union"), DAILY).unwrap_err();
    assert_eq!(forward, reverse);
    assert_eq!(refusal(forward).reason, "a material input is unavailable for numerical composition");
    let visible = restricted_numeric(ViewDecision::Visible, reported(), facts());
    assert_eq!(total(&visible, TotalScope::Complete).unwrap_err(), ClaimError::Arithmetic);
}

#[test]
fn failed_qualification_and_admitted_source_grain_cannot_be_overridden_at_display() {
    let evidence = reported().restricted(QualificationRestriction {
        gate: "GATE-CORE-01".into(), disposition: GateDisposition::Failed, purpose: Purpose::AsFiled,
    }).unwrap();
    let screen = NumericClaim::from_admitted(member(evidence, Coverage::complete(domain("meter", 0, 1)).unwrap()),
        ScalarSemantics::IntervalTotal, vec![(cell("meter", 0, 1), Rational::ONE)],
        ClaimId::parse("clm_screen").unwrap(), metadata()).unwrap();
    let mut request = display_request();
    request.requirement = UseRequirement::QualifiedConclusion;
    assert_eq!(refusal(render_numeric_total(Some(&screen), &request, TotalScope::Complete).unwrap_err()).code, RefusalCode::Laundering);
    assert!(matches!(total(&screen, TotalScope::Complete).unwrap().metadata().color(), Color::Estimated { .. }));
    let daily = total_claim("daily", "meter", (0, DAY), &[(0, DAY, 7)]);
    let mut forged = display_request();
    forged.source_resolution = TemporalResolution::Intraday;
    forged.public_data = false;
    forged.target_resolution = TemporalResolution::Intraday;
    forged.minimum_ceiling = Ceiling::Reported;
    assert_eq!(refusal(render_numeric_total(Some(&daily), &forged, TotalScope::Complete).unwrap_err()).code, RefusalCode::IntradayCap);
    forged.minimum_ceiling = Ceiling::Assumed;
    assert!(matches!(render_numeric_total(Some(&daily), &forged, TotalScope::Complete).unwrap(),
        Rendered::Value { ceiling: Ceiling::Uncalibrated, knowledge: Knowledge::Estimated, .. }));
}

#[test]
fn missing_values_and_empty_coverage_are_distinct_from_a_measured_zero() {
    let source = member(reported(), Coverage::complete(domain("meter", 0, 2)).unwrap());
    assert_eq!(refusal(NumericClaim::from_admitted(source, ScalarSemantics::IntervalTotal,
        vec![(cell("meter", 0, 1), Rational::ONE)], ClaimId::parse("clm_missing").unwrap(), metadata()).unwrap_err()).code, RefusalCode::SupportMismatch);
    let empty = total_claim("empty", "meter", (0, 2), &[]);
    assert_eq!(refusal(total(&empty, TotalScope::Covered).unwrap_err()).code, RefusalCode::NotObservable);
    let zero = total_claim("zero", "meter", (0, 2), &[(0, 2, 0)]);
    assert_eq!(total(&zero, TotalScope::Complete).unwrap().value(), Rational::ZERO);
}

#[test]
fn conflicting_source_metadata_and_excessive_fan_in_are_rejected() {
    let first = total_claim("same", "meter", (0, 1), &[(0, 1, 1)]);
    let second = NumericClaim::from_admitted(member(reported(), Coverage::complete(domain("meter", 1, 2)).unwrap()),
        ScalarSemantics::IntervalTotal, vec![(cell("meter", 1, 2), Rational::ONE)],
        ClaimId::parse("clm_same").unwrap(), RenderMetadata::new("changed vintage", "unknown").unwrap()).unwrap();
    assert_eq!(refusal(NumericClaim::additive_union(&[&first, &second], &qualified("transform.additive_union"), DAILY).unwrap_err()).code, RefusalCode::Conflicted);
    assert!(matches!(NumericClaim::additive_union(&vec![&first; MAX_SUPPORT_CELLS + 1], &qualified("transform.additive_union"), DAILY),
        Err(ClaimError::Invalid { .. })));
}

#[test]
fn registered_calibrated_leaf_keeps_validated_color_and_estimated_knowledge() {
    let id = CalibrationId::parse("calib_prediction").unwrap();
    let record_hash = digest("scored predictive record");
    let support = domain("meter", 0, 1);
    let record = CalibrationRecord::new(id.clone(), record_hash, scope("fixture"),
        support.clone(), 100, rat(4, 5), Rational::ZERO).unwrap();
    let evidence = Evidence::source(SourceEvidence::ModelledCalibrated {
        calibration: id, record: record_hash, domain: scope("fixture"),
    }, Purpose::Prediction, scope("fixture"));
    let admitted = ClaimInput::new(ClaimInputParts {
        state: state(&evidence), evidence, coverage: Coverage::complete(support).unwrap(),
        validity: facts().validity, dimension: energy_dimension(), role: InputRole::Series,
        world: fpline_units::WorldId::parse("shp.fixture").unwrap(),
        calibration: Calibration::Registered(record), origin: DataOrigin::NonPublic, resolution: DAILY,
    }).unwrap();
    let forecast = NumericClaim::from_admitted(admitted, ScalarSemantics::IntervalTotal,
        vec![(cell("meter", 0, 1), Rational::ONE)], ClaimId::parse("clm_forecast").unwrap(), metadata()).unwrap();
    let output = render_numeric_total(Some(&forecast), &display_request(), TotalScope::Complete).unwrap();
    let Rendered::Value { value, ceiling, knowledge, .. } = output else { panic!("calibrated prediction suppressed") };
    assert_eq!(ceiling, Ceiling::ModelledCalibrated);
    assert_eq!(knowledge, Knowledge::Estimated);
    assert!(matches!(value.metadata().color(), Color::Validated { datasets, .. } if datasets.contains(&record_hash)));
}


