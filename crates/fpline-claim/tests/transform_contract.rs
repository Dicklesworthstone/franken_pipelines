mod common;
use common::*;
use fpline_claim::*;
use fpline_units::{BasisId, HvBasis, KindId, WaterBasis};

const RES: TemporalResolution = TemporalResolution::DailyOrCoarser;

fn gas() -> BasisId { BasisId::parse("BASE-TEST-GAS").unwrap() }
fn energy_basis() -> BasisId { BasisId::parse("BTU-IT").unwrap() }
fn claim(subject: &str, start: i64, end: i64, role: InputRole, dimension: Dimension) -> ClaimInput {
    input(reported(), Coverage::complete(domain(subject, start, end)).unwrap(), role, dimension, RES)
}

#[test]
fn dimension_introspection_preserves_kind_and_explicit_physical_bases() {
    let volume = Dimension::gas_volume(gas(), WaterBasis::Dry);
    assert_eq!(volume.quantity_kind_and_basis(), Some((KindId::GasVolume, &gas())));
    assert_eq!(volume.rate_kind_and_basis(), None);
    assert_eq!(volume.heating_bases(), None);
    assert_eq!(volume.gas_water_basis(), Some(WaterBasis::Dry));
    assert_eq!(volume.heating_value_basis(), None);
    let rate = Dimension::gas_volume_rate(gas(), WaterBasis::Saturated);
    assert_eq!(rate.rate_kind_and_basis(), Some((KindId::GasVolume, &gas())));
    assert_eq!(rate.quantity_kind_and_basis(), None);
    assert_eq!(rate.gas_water_basis(), Some(WaterBasis::Saturated));
    let heat = Dimension::heating_value_with_basis(
        gas(), energy_basis(), WaterBasis::AsDelivered, HvBasis::NetReal,
    );
    assert_eq!(heat.heating_bases(), Some((&gas(), &energy_basis())));
    assert_eq!(heat.gas_water_basis(), Some(WaterBasis::AsDelivered));
    assert_eq!(heat.heating_value_basis(), Some(HvBasis::NetReal));
    assert_eq!(heat.quantity_kind_and_basis(), None);
    assert_eq!(heat.rate_kind_and_basis(), None);
    // Compatibility constructors do not silently choose a physical basis.
    let legacy = Dimension::heating_value(gas(), energy_basis());
    assert_eq!(legacy.gas_water_basis(), None);
    assert_eq!(legacy.heating_value_basis(), None);
}

#[test]
fn pointwise_roles_cannot_be_satisfied_by_swapping_operand_dimensions() {
    let flow = claim("meter", 0, 20, InputRole::Flow,
        Dimension::heating_value(gas(), energy_basis()));
    let heat = claim("meter", 0, 20, InputRole::HeatingValue,
        Dimension::quantity(KindId::GasVolume, gas()));
    let transform = qualified("transform.pointwise");
    for inputs in [[&flow, &heat], [&heat, &flow]] {
        assert_eq!(refusal(compose(&inputs, &transform, MappingRequest::Natural, RES).unwrap_err()).code,
            RefusalCode::BasisMismatch);
    }
}

#[test]
fn pointwise_requires_matching_explicit_water_bases() {
    let flow = claim("meter", 0, 20, InputRole::Flow,
        Dimension::gas_volume(gas(), WaterBasis::Dry));
    let transform = qualified("transform.pointwise");
    for dimension in [
        Dimension::heating_value_with_basis(gas(), energy_basis(), WaterBasis::Saturated, HvBasis::GrossReal),
        Dimension::heating_value(gas(), energy_basis()),
    ] {
        let heat = claim("meter", 0, 20, InputRole::HeatingValue, dimension);
        assert_eq!(refusal(compose(&[&flow, &heat], &transform, MappingRequest::Natural, RES).unwrap_err()).code,
            RefusalCode::HeatingValueOrEosMismatch);
    }
}

#[test]
fn pointwise_retains_output_energy_kind_for_totals_and_rates() {
    let heat = claim("meter", 5, 20, InputRole::HeatingValue,
        Dimension::heating_value_with_basis(gas(), energy_basis(), WaterBasis::Dry, HvBasis::GrossReal));
    let transform = qualified("transform.pointwise");
    for is_rate in [false, true] {
        let dimension = if is_rate { Dimension::gas_volume_rate(gas(), WaterBasis::Dry) }
            else { Dimension::gas_volume(gas(), WaterBasis::Dry) };
        let flow = claim("meter", 0, 15, InputRole::Flow, dimension);
        // The 5..15 intersection is a slice of the daily flow, so the output is intraday (BD-032).
        let output = compose(&[&flow, &heat], &transform, MappingRequest::Natural, TemporalResolution::Intraday).unwrap();
        let output_basis = energy_basis();
        let expected = Some((KindId::Energy, &output_basis));
        if is_rate {
            assert_eq!(output.dimension().rate_kind_and_basis(), expected);
            assert_eq!(output.dimension().quantity_kind_and_basis(), None);
        } else {
            assert_eq!(output.dimension().quantity_kind_and_basis(), expected);
            assert_eq!(output.dimension().rate_kind_and_basis(), None);
        }
        assert_eq!(output.dimension().gas_water_basis(), None);
        assert_eq!(output.coverage().domain(), &domain("meter", 5, 15));
    }
}

#[test]
fn integration_preserves_declared_gas_water_basis_and_coverage() {
    let target = domain("meter", 0, 30);
    let coverage = Coverage::measured(target.clone(),
        domain("meter", 0, 10).union(&domain("meter", 20, 30)).unwrap()).unwrap();
    let rate = input(reported(), coverage, InputRole::Rate,
        Dimension::gas_volume_rate(gas(), WaterBasis::Saturated), RES);
    let output = compose(&[&rate], &qualified("transform.integrate"),
        MappingRequest::Integrate { domain: target }, RES).unwrap();
    assert_eq!(output.dimension().quantity_kind_and_basis(), Some((KindId::GasVolume, &gas())));
    assert_eq!(output.dimension().gas_water_basis(), Some(WaterBasis::Saturated));
    assert_eq!(output.coverage().measured_fraction().unwrap(), rat(2, 3));
    assert_eq!(output.coverage().missing(), &domain("meter", 10, 20));
}

#[test]
fn integration_refuses_rates_of_nonadditive_absolute_or_fractional_values() {
    for kind in [KindId::Pressure, KindId::TempAbs, KindId::Fraction] {
        let rate = claim("meter", 0, 20, InputRole::Rate,
            Dimension::rate(kind, BasisId::parse("SI").unwrap()));
        assert_eq!(refusal(compose(&[&rate], &qualified("transform.integrate"),
            MappingRequest::Integrate { domain: domain("meter", 0, 20) }, RES).unwrap_err()).code,
            RefusalCode::NonAdditiveAggregate);
    }
}

#[test]
fn spatial_aggregation_refuses_one_subject_even_on_disjoint_dates() {
    let a = claim("same-meter", 0, 10, InputRole::Population, energy_dimension());
    let b = claim("same-meter", 10, 20, InputRole::Population, energy_dimension());
    let transform = qualified("transform.spatial_aggregate");
    for inputs in [[&a, &b], [&b, &a]] {
        assert_eq!(refusal(compose(&inputs, &transform, MappingRequest::Natural, RES).unwrap_err()).code,
            RefusalCode::SupportMismatch);
    }
    // The same evidence is valid under its temporal union contract.
    let a = claim("same-meter", 0, 10, InputRole::Series, energy_dimension());
    let b = claim("same-meter", 10, 20, InputRole::Series, energy_dimension());
    let output = compose(&[&a, &b], &qualified("transform.additive_union"),
        MappingRequest::Natural, RES).unwrap();
    assert_eq!(output.coverage().domain(), &domain("same-meter", 0, 20));
}

#[test]
fn spatial_aggregation_accepts_disjoint_subjects_with_multiple_intervals() {
    let support = domain("first", 0, 10).union(&domain("first", 20, 30)).unwrap();
    let a = input(reported(), Coverage::complete(support.clone()).unwrap(),
        InputRole::Population, energy_dimension(), RES);
    let b = claim("second", 0, 30, InputRole::Population, energy_dimension());
    let output = compose(&[&a, &b], &qualified("transform.spatial_aggregate"),
        MappingRequest::Natural, RES).unwrap();
    assert_eq!(output.coverage().domain(), &support.union(&domain("second", 0, 30)).unwrap());
    assert!(output.coverage().missing().is_empty());
}

#[test]
fn common_dimensions_cannot_erase_water_or_heating_value_basis_mismatches() {
    let dry = claim("meter", 0, 10, InputRole::Series,
        Dimension::gas_volume(gas(), WaterBasis::Dry));
    let wet = claim("meter", 10, 20, InputRole::Series,
        Dimension::gas_volume(gas(), WaterBasis::Saturated));
    assert_eq!(refusal(compose(&[&dry, &wet], &qualified("transform.additive_union"),
        MappingRequest::Natural, RES).unwrap_err()).code, RefusalCode::HeatingValueOrEosMismatch);
    let gross = claim("first", 0, 10, InputRole::Population,
        Dimension::heating_value_with_basis(gas(), energy_basis(), WaterBasis::Dry, HvBasis::GrossReal));
    let net = claim("second", 0, 10, InputRole::Population,
        Dimension::heating_value_with_basis(gas(), energy_basis(), WaterBasis::Dry, HvBasis::NetReal));
    let rule = MixRule { id: scope("mix.energy_weighted_heat"), witness: digest("mix qualification"), weight_basis: WeightBasis::Energy };
    assert_eq!(refusal(compose(&[&gross, &net], &qualified("transform.spatial_aggregate"),
        MappingRequest::WeightedMix { rule }, RES).unwrap_err()).code, RefusalCode::HeatingValueOrEosMismatch);
}

#[test]
fn imputed_input_admission_requires_its_own_conservative_evidence_ceiling() {
    let coverage = Coverage::new(
        domain("meter", 0, 20), domain("meter", 0, 10),
        vec![ImputedSupport {
            transform: TransformId::parse("transform.pushforward").unwrap(),
            witness: digest("admitted imputation witness"),
            support: domain("meter", 10, 20),
        }],
    ).unwrap();
    for evidence in [reported(), measured()] {
        let baseline = claim("meter", 0, 20, InputRole::Series, energy_dimension());
        let mut parts = baseline.parts().clone();
        parts.state = state(&evidence);
        parts.evidence = evidence;
        parts.coverage = coverage.clone();
        assert_eq!(refusal(ClaimInput::new(parts).unwrap_err()).code, RefusalCode::Laundering);
    }
    let admitted = Evidence::source(
        SourceEvidence::ModelledUncalibrated, Purpose::AsFiled, scope("fixture"),
    );
    let accepted = input(admitted, coverage, InputRole::Series, energy_dimension(), RES);
    assert_eq!(accepted.parts().evidence.ceiling(), Ceiling::Uncalibrated);
    assert_eq!(accepted.parts().coverage.imputed().len(), 1);
    assert_eq!(accepted.parts().coverage.measured_fraction().unwrap(), rat(1, 2));
}

