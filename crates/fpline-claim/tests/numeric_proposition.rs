mod common;
use common::*;
use fpline_claim::*;
use fpline_units::{BasisId, ClaimId, HvBasis, Rational, WaterBasis};

const DAILY: TemporalResolution = TemporalResolution::DailyOrCoarser;

fn metadata() -> RenderMetadata {
    RenderMetadata::new("admitted source vintage", "source uncertainty retained").unwrap()
}
fn source_total(id: &str, bounds: (i64, i64), proposition: NumericProposition) -> NumericClaim {
    NumericClaim::from_admitted_proposition(
        member(reported(), Coverage::complete(domain("meter", bounds.0, bounds.1)).unwrap()),
        ScalarSemantics::IntervalTotal,
        vec![(SupportCell::new(scope("meter"), interval(bounds.0, bounds.1)), Rational::ONE)],
        ClaimId::parse(&format!("clm_{id}")).unwrap(), metadata(), proposition,
    ).unwrap()
}
fn total_value(claim: &NumericClaim, target: Meaning) -> NumericTotal {
    match render_numeric_total(Some(claim), &request(Meaning::Other, target), TotalScope::Complete).unwrap() {
        Rendered::Value { value, .. } => value,
        other => panic!("expected visible total: {other:?}"),
    }
}
fn regulatory(edition: &str) -> PropositionBasis {
    PropositionBasis::Regulatory { rule: scope("rule.fixture"), edition: scope(edition) }
}

#[test]
fn a_display_request_cannot_replace_the_admitted_source_meaning() {
    let scheduled = source_total("scheduled", (0, 1),
        NumericProposition::new(Meaning::Scheduled, PropositionBasis::NotApplicable));
    let forged = request(Meaning::Measured, Meaning::Measured);
    let error = refusal(render_numeric_total(Some(&scheduled), &forged, TotalScope::Complete).unwrap_err());
    assert_eq!(error.code, RefusalCode::Laundering);
    assert_eq!(error.rule, "NL-9");
    assert_eq!(total_value(&scheduled, Meaning::Scheduled).metadata().proposition().meaning(), Meaning::Scheduled);

    let posted = source_total("posted", (0, 1),
        NumericProposition::new(Meaning::PostedAvailableCapacity, PropositionBasis::NotApplicable));
    assert_eq!(refusal(render_numeric_total(Some(&posted),
        &request(Meaning::PhysicalCapacity, Meaning::PhysicalCapacity), TotalScope::Complete).unwrap_err()).code,
        RefusalCode::Laundering);

    let unknown = NumericClaim::from_admitted(
        member(reported(), Coverage::complete(domain("meter", 0, 1)).unwrap()),
        ScalarSemantics::IntervalTotal,
        vec![(SupportCell::new(scope("meter"), interval(0, 1)), Rational::ONE)],
        ClaimId::parse("clm_untyped").unwrap(), metadata(),
    ).unwrap();
    assert_eq!(total_value(&unknown, Meaning::Other).metadata().proposition().meaning(), Meaning::Other);
    assert_eq!(refusal(render_numeric_total(Some(&unknown), &forged, TotalScope::Complete).unwrap_err()).code,
        RefusalCode::Laundering);
}

#[test]
fn a_display_request_cannot_forge_the_regulatory_rule_or_edition() {
    let estimate = source_total("estimate", (0, 1),
        NumericProposition::new(Meaning::Other, PropositionBasis::BestEstimate));
    let required = regulatory("edition.2027");
    let mut forged = request(Meaning::Other, Meaning::Other);
    forged.supplied_basis = required.clone();
    forged.required_basis = required.clone();
    assert_eq!(refusal(render_numeric_total(Some(&estimate), &forged, TotalScope::Complete).unwrap_err()).code,
        RefusalCode::BasisSubstitution);

    let wrong_edition = source_total("old_edition", (0, 1),
        NumericProposition::new(Meaning::Other, regulatory("edition.2026")));
    assert_eq!(refusal(render_numeric_total(Some(&wrong_edition), &forged, TotalScope::Complete).unwrap_err()).code,
        RefusalCode::BasisSubstitution);

    let matching = source_total("matching", (0, 1), NumericProposition::new(Meaning::Other, required.clone()));
    // The bound source wins even when the caller supplies an inaccurate label.
    forged.supplied_basis = PropositionBasis::BestEstimate;
    let Rendered::Value { value, .. } = render_numeric_total(Some(&matching), &forged, TotalScope::Complete).unwrap()
        else { panic!("matching admitted regulatory proposition was suppressed") };
    assert_eq!(value.metadata().proposition().basis(), &required);
}

#[test]
fn aggregation_requires_the_same_admitted_meaning_and_proposition_basis() {
    let transform = qualified("transform.additive_union");
    let scheduled = source_total("scheduled_a", (0, 1),
        NumericProposition::new(Meaning::Scheduled, PropositionBasis::BestEstimate));
    let confirmed = source_total("confirmed_b", (1, 2),
        NumericProposition::new(Meaning::Confirmed, PropositionBasis::BestEstimate));
    for inputs in [[&scheduled, &confirmed], [&confirmed, &scheduled]] {
        assert_eq!(refusal(NumericClaim::additive_union(&inputs, &transform, DAILY).unwrap_err()).code,
            RefusalCode::Laundering);
    }
    let different_basis = source_total("different_basis", (1, 2),
        NumericProposition::new(Meaning::Scheduled, regulatory("edition.2027")));
    assert_eq!(refusal(NumericClaim::additive_union(&[&scheduled, &different_basis], &transform, DAILY).unwrap_err()).code,
        RefusalCode::BasisSubstitution);

    let same = source_total("scheduled_b", (1, 2),
        NumericProposition::new(Meaning::Scheduled, PropositionBasis::BestEstimate));
    let sum = NumericClaim::additive_union(&[&scheduled, &same], &transform, DAILY).unwrap();
    let shown = total_value(&sum, Meaning::Scheduled);
    assert_eq!(shown.value(), Rational::from_integer(2));
    assert_eq!(shown.metadata().proposition(),
        &NumericProposition::new(Meaning::Scheduled, PropositionBasis::BestEstimate));
}

fn gas_rate(meaning: Meaning) -> NumericClaim {
    NumericClaim::from_admitted_proposition(
        input(reported(), Coverage::complete(domain("meter", 0, 24)).unwrap(), InputRole::Flow,
            Dimension::gas_volume_rate(BasisId::parse("BASE-GAS").unwrap(), WaterBasis::Dry), DAILY),
        ScalarSemantics::ConstantRatePerSecond,
        vec![(SupportCell::new(scope("meter"), interval(0, 24)), Rational::from_integer(2))],
        ClaimId::parse("clm_gas_rate").unwrap(), metadata(),
        NumericProposition::new(meaning, PropositionBasis::NotApplicable),
    ).unwrap()
}
fn heating_value(proposition: NumericProposition) -> NumericClaim {
    NumericClaim::from_admitted_proposition(
        input(reported(), Coverage::complete(domain("meter", 0, 24)).unwrap(), InputRole::HeatingValue,
            Dimension::heating_value_with_basis(BasisId::parse("BASE-GAS").unwrap(),
                BasisId::parse("BTU-IT").unwrap(), WaterBasis::Dry, HvBasis::GrossReal), DAILY),
        ScalarSemantics::ConstantIntensive,
        vec![(SupportCell::new(scope("meter"), interval(0, 24)), Rational::from_integer(3))],
        ClaimId::parse("clm_heating_value").unwrap(), metadata(), proposition,
    ).unwrap()
}

#[test]
fn heat_conversion_preserves_scheduled_status_through_integration_and_mapping() {
    let gas = gas_rate(Meaning::Scheduled);
    let heat = heating_value(NumericProposition::new(Meaning::Other, PropositionBasis::NotApplicable));
    let converted = gas.pointwise_heat(&heat, &qualified("transform.pointwise"), DAILY).unwrap();
    let Rendered::Value { value, .. } = render_numeric_series(Some(&converted),
        &request(Meaning::Measured, Meaning::Scheduled)).unwrap()
        else { panic!("scheduled energy was suppressed") };
    assert_eq!(value.metadata().proposition().meaning(), Meaning::Scheduled);
    assert_eq!(value.values().values().copied().collect::<Vec<_>>(), vec![Rational::from_integer(6)]);
    assert_eq!(refusal(render_numeric_series(Some(&converted), &request(Meaning::Measured, Meaning::Measured)).unwrap_err()).rule,
        "NL-9");

    let integrated = converted.integrate(domain("meter", 0, 24), &qualified("transform.integrate"), DAILY).unwrap();
    let shifted = integrated.pushforward(100, digest("admitted temporal map"), &qualified("transform.pushforward"), DAILY).unwrap();
    let shown = total_value(&shifted, Meaning::Scheduled);
    assert_eq!(shown.value(), Rational::from_integer(144));
    assert_eq!(shown.metadata().proposition().meaning(), Meaning::Scheduled);

    let gas = gas_rate(Meaning::GasVolume);
    let mut uncomputed_conversion = request(Meaning::GasVolume, Meaning::Energy);
    uncomputed_conversion.heating_value = Some(HeatingValueEvidence {
        claim: ClaimId::parse("clm_heating_value").unwrap(),
        volume_basis: BasisId::parse("BASE-GAS").unwrap(),
        heating_volume_basis: BasisId::parse("BASE-GAS").unwrap(),
    });
    // A reference alone does not multiply the stored gas value by that heat.
    assert_eq!(refusal(render_numeric_series(Some(&gas), &uncomputed_conversion).unwrap_err()).code,
        RefusalCode::Laundering);
    let gas_total = gas.integrate(domain("meter", 0, 24), &qualified("transform.integrate"), DAILY).unwrap();
    assert_eq!(refusal(render_numeric_total(Some(&gas_total), &uncomputed_conversion, TotalScope::Complete).unwrap_err()).code,
        RefusalCode::Laundering);

    let converted = gas.pointwise_heat(&heat, &qualified("transform.pointwise"), DAILY).unwrap();
    let Rendered::Value { value, .. } = render_numeric_series(Some(&converted),
        &request(Meaning::GasVolume, Meaning::Energy)).unwrap()
        else { panic!("converted energy was suppressed") };
    assert_eq!(value.metadata().proposition().meaning(), Meaning::Energy);

    let incompatible = heating_value(NumericProposition::new(Meaning::Other, regulatory("edition.2027")));
    assert_eq!(refusal(gas.pointwise_heat(&incompatible, &qualified("transform.pointwise"), DAILY).unwrap_err()).code,
        RefusalCode::BasisSubstitution);
}

#[test]
fn bound_propositions_still_require_the_existing_stage_and_proxy_guards() {
    let nominated = source_total("nominated", (0, 1),
        NumericProposition::new(Meaning::Nominated, PropositionBasis::NotApplicable));
    let mut use_request = request(Meaning::Scheduled, Meaning::Scheduled);
    assert_eq!(refusal(render_numeric_total(Some(&nominated), &use_request, TotalScope::Complete).unwrap_err()).rule,
        "NL-10");
    use_request.act = Some(ActTransition {
        from: Meaning::Nominated, to: Meaning::Scheduled, receipt: digest("admitted scheduling act"),
    });
    assert!(matches!(render_numeric_total(Some(&nominated), &use_request, TotalScope::Complete).unwrap(), Rendered::Value { .. }));

    let scheduled = source_total("proxy", (0, 1),
        NumericProposition::new(Meaning::Scheduled, PropositionBasis::NotApplicable));
    let shown = total_value(&scheduled, Meaning::FlowEstimate);
    assert_eq!(shown.metadata().admission().ceiling(), Ceiling::Uncalibrated);
    assert_eq!(shown.metadata().admission().proxy(), Some(&Proxy { of: Meaning::Measured, by: Meaning::Scheduled }));
    assert_eq!(shown.metadata().proposition().meaning(), Meaning::Scheduled);
}

#[test]
fn admitted_volume_and_energy_meanings_must_match_the_numeric_dimension() {
    for (dimension, meaning) in [
        (energy_dimension(), Meaning::GasVolume),
        (Dimension::gas_volume(BasisId::parse("BASE-GAS").unwrap(), WaterBasis::Dry), Meaning::Energy),
    ] {
        let source = input(reported(), Coverage::complete(domain("meter", 0, 1)).unwrap(),
            InputRole::Series, dimension, DAILY);
        let invalid = NumericClaim::from_admitted_proposition(source, ScalarSemantics::IntervalTotal,
            vec![(SupportCell::new(scope("meter"), interval(0, 1)), Rational::ONE)],
            ClaimId::parse("clm_wrong_dimension").unwrap(), metadata(),
            NumericProposition::new(meaning, PropositionBasis::NotApplicable));
        assert_eq!(refusal(invalid.unwrap_err()).code, RefusalCode::BasisMismatch);
    }
}
