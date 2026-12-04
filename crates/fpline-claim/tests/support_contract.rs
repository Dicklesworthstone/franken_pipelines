mod common;
use common::*;
use fpline_claim::*;
use fpline_units::{BasisId, EnergyKind, KindId, Rational};

const DAY: i64 = 86_400;
const RES: TemporalResolution = TemporalResolution::DailyOrCoarser;

#[test]
fn six_operator_registry_matches_independently_pinned_s0_manifest() {
    let registry = registry();
    assert_eq!(registry.contracts().len(), 6);
    assert_eq!(registry.canonical_toml(), TRANSFORMS);
    // Pinned by the separately landed S0 transform-registry implementation.
    assert_eq!(registry.digest().to_hex(), "cf1a340c94927143b3239a738b0b56a841830627b706943d26cab8eaed0d4528");
    assert_eq!(TransformRegistry::load(registry.canonical_toml()).unwrap(), registry);
    let mut sections = TRANSFORMS.split("[[transforms]]");
    let header = sections.next().unwrap();
    let mut rows: Vec<_> = sections.collect();
    rows.reverse();
    let shuffled = format!("{header}[[transforms]]{}", rows.join("[[transforms]]"));
    assert_eq!(TransformRegistry::load(&shuffled).unwrap(), registry);
    for row in 0..6 {
        for field in ["support_mapping", "required_input_roles", "coverage_rule", "validity_rule", "dimensional_contract", "uncertainty_dependence"] {
            let mut at = 0;
            let mut found = false;
            let mut invalid = String::new();
            for line in TRANSFORMS.lines() {
                if line == "[[transforms]]" { at += 1; }
                if at == row+1 && line.starts_with(&format!("{field} = ")) { found = true; continue; }
                invalid.push_str(line); invalid.push('\n');
            }
            assert!(found);
            let ClaimError::Registry { field: failed, .. } = TransformRegistry::load(&invalid).unwrap_err() else { panic!("expected contextual registry error") };
            assert_eq!(failed, field);
        }
    }
    for bad in [
        TRANSFORMS.replacen("spec_ref = \"spec:BD-032\"", "spec_ref = \"spec:BD-032\"\nqualified = true", 1),
        TRANSFORMS.replace("[\"series\"]", "[\"series\", \"series\"]"),
        TRANSFORMS.replace("transform.pointwise", "transform.unknown"),
        TRANSFORMS.replace("overlap_once", "shared_support"),
    ] { assert!(TransformRegistry::load(&bad).is_err()); }
}

#[test]
fn unregistered_unqualified_or_future_transforms_refuse() {
    let registry = registry();
    let id = TransformId::parse("transform.additive_union").unwrap();
    let mut proof = witness(&registry, &id);
    proof.status = QualificationStatus::Pending;
    assert_eq!(refusal(registry.qualify(&id,&proof,&cut(10)).unwrap_err()).code, RefusalCode::Laundering);
    proof = witness(&registry,&id);
    proof.admitted_sequence = 11;
    assert_eq!(refusal(registry.qualify(&id,&proof,&cut(10)).unwrap_err()).code, RefusalCode::AvailabilityLookahead);
    proof = witness(&registry,&id);
    proof.registry_digest = digest("another epoch");
    assert_eq!(refusal(registry.qualify(&id,&proof,&cut(10)).unwrap_err()).code, RefusalCode::Laundering);
    assert_eq!(refusal(registry.contract(&TransformId::parse("transform.invented").unwrap()).unwrap_err()).code, RefusalCode::Laundering);
}

fn series(days: &[(i64,i128)]) -> ExactSeries<EnergyKind> {
    ExactSeries::new(days.iter().map(|(day,value)| (SupportCell::new(scope("meter"),interval(day*DAY,(day+1)*DAY)),energy(*value))).collect()).unwrap()
}

#[test]
fn disjoint_days_and_overlapping_source_cells_match_e02_totals() {
    let monday=series(&[(0,410_000)]);
    let tuesday=series(&[(1,395_000)]);
    assert_eq!(additive_union(&[&monday,&tuesday]).unwrap().total().unwrap().mantissa(),805_000);
    let a=series(&[(0,410_000),(1,395_000),(2,402_000),(3,399_000)]);
    let b=series(&[(2,402_000),(3,399_000),(4,405_000),(5,401_000)]);
    let sum=additive_union(&[&a,&b]).unwrap();
    assert_eq!(sum.values().len(),6);
    assert_eq!(sum.total().unwrap().mantissa(),2_412_000);
    assert_eq!(additive_union(&[&b,&a]).unwrap(),sum);
    let conflict=series(&[(2,402_001)]);
    assert_eq!(refusal(additive_union(&[&a,&conflict]).unwrap_err()).code,RefusalCode::Conflicted);
    let partial=ExactSeries::new(vec![(SupportCell::new(scope("meter"),interval(DAY/2,DAY+DAY/2)),energy(410_000))]).unwrap();
    assert_eq!(refusal(additive_union(&[&monday,&partial]).unwrap_err()).code,RefusalCode::SupportMismatch);
}

#[test]
fn missing_day_and_missing_february_remain_missing() {
    let annual=domain("meter",0,365*DAY);
    let observed=Support::new((0..365).filter(|d| !(31..59).contains(d))
        .map(|day|SupportCell::new(scope("meter"),interval(day*DAY,(day+1)*DAY))).collect()).unwrap();
    let coverage=Coverage::measured(annual,observed).unwrap();
    assert_eq!(coverage.measured_fraction().unwrap(),rat(337,365));
    assert_eq!(coverage.missing().seconds().unwrap(),28*DAY as u128);
    let domain3=domain("meter",0,3*DAY);
    let measured=domain("meter",0,DAY).union(&domain("meter",2*DAY,3*DAY)).unwrap();
    let rate=input(reported(),Coverage::measured(domain3.clone(),measured).unwrap(),InputRole::Rate,
        Dimension::rate(KindId::Energy,BasisId::parse("BTU-IT").unwrap()),RES);
    let derived=compose(&[&rate],&qualified("transform.integrate"),MappingRequest::Integrate{domain:domain3},RES).unwrap();
    assert_eq!(derived.coverage().measured_fraction().unwrap(),rat(2,3));
    assert_eq!(derived.coverage().missing().seconds().unwrap(),DAY as u128);
    assert!(Coverage::measured(domain("meter",0,DAY),domain("meter",0,2*DAY)).is_err());
}

#[test]
fn pointwise_checks_shared_support_bases_and_declared_dst_day_grain() {
    let gas=BasisId::parse("BASE-TEST-GAS").unwrap();
    let energy=BasisId::parse("BTU-IT").unwrap();
    // A 23-hour DST gas day is still DailyOrCoarser, never an hourly source.
    let flow=input(reported(),Coverage::complete(domain("meter",0,23*3600)).unwrap(),InputRole::Flow,
        Dimension::rate(KindId::GasVolume,gas.clone()),RES);
    let heat=input(reported(),Coverage::complete(domain("meter",6*3600,30*3600)).unwrap(),InputRole::HeatingValue,
        Dimension::heating_value(gas.clone(),energy.clone()),TemporalResolution::Intraday);
    let result=compose(&[&flow,&heat],&qualified("transform.pointwise"),MappingRequest::Natural,TemporalResolution::Intraday).unwrap();
    assert_eq!(result.coverage().domain().seconds().unwrap(),17*3600);
    assert_eq!(result.evidence().ceiling(),Ceiling::Uncalibrated);
    // BD-032 P1: the 17-hour slice of a daily flow cannot be relabelled daily to escape the cap.
    let relabelled=compose(&[&flow,&heat],&qualified("transform.pointwise"),MappingRequest::Natural,RES).unwrap_err();
    assert_eq!(refusal(relabelled).code,RefusalCode::IntradayCap);
    // A daily heating value whose support covers the whole 23-hour DST gas day
    // (its own run is the same 23 hours) keeps the daily grain and the reported ceiling.
    let whole_day_heat=input(reported(),Coverage::complete(domain("meter",0,23*3600)).unwrap(),InputRole::HeatingValue,
        Dimension::heating_value(gas.clone(),energy.clone()),RES);
    // Declared hourly heating values over the same day are intraday, even though
    // their support merges to one day: the finest declared input grain bounds the output.
    let hourly_heat=input(reported(),Coverage::complete(domain("meter",0,23*3600)).unwrap(),InputRole::HeatingValue,
        Dimension::heating_value(gas.clone(),energy.clone()),TemporalResolution::Intraday);
    assert_eq!(refusal(compose(&[&flow,&hourly_heat],&qualified("transform.pointwise"),MappingRequest::Natural,RES).unwrap_err()).code,
        RefusalCode::IntradayCap);
    let daily=compose(&[&flow,&whole_day_heat],&qualified("transform.pointwise"),MappingRequest::Natural,RES).unwrap();
    assert_eq!(daily.coverage().domain().seconds().unwrap(),23*3600);
    assert_eq!(daily.evidence().ceiling(),reported().ceiling());
    assert!(daily.evidence().ceiling()>Ceiling::Uncalibrated);
    // Integrating part of that daily output is again an intraday slice.
    let part=input(reported(),daily.coverage().clone(),InputRole::Rate,Dimension::rate(KindId::Energy,energy.clone()),RES);
    assert_eq!(refusal(compose(&[&part],&qualified("transform.integrate"),MappingRequest::Integrate{domain:domain("meter",0,12*3600)},RES).unwrap_err()).code,RefusalCode::IntradayCap);
    assert!(compose(&[&part],&qualified("transform.integrate"),MappingRequest::Integrate{domain:domain("meter",0,12*3600)},TemporalResolution::Intraday).is_ok());
    let wrong=input(reported(),Coverage::complete(domain("meter",6*3600,30*3600)).unwrap(),InputRole::HeatingValue,
        Dimension::heating_value(BasisId::parse("BASE-OTHER").unwrap(),energy),TemporalResolution::Intraday);
    assert_eq!(refusal(compose(&[&flow,&wrong],&qualified("transform.pointwise"),MappingRequest::Natural,TemporalResolution::Intraday).unwrap_err()).code,RefusalCode::BasisMismatch);
    let absent=input(reported(),Coverage::complete(domain("other",0,DAY)).unwrap(),InputRole::HeatingValue,
        Dimension::heating_value(gas,BasisId::parse("BTU-IT").unwrap()),RES);
    assert_eq!(refusal(compose(&[&flow,&absent],&qualified("transform.pointwise"),MappingRequest::Natural,RES).unwrap_err()).code,RefusalCode::SupportMismatch);
}

#[test]
fn daily_label_needs_whole_daily_runs_and_no_intraday_input() {
    let gas=BasisId::parse("BASE-TEST-GAS").unwrap();
    let energy=BasisId::parse("BTU-IT").unwrap();
    // Dropping a whole subject keeps daily grain: a two-day daily flow at two meters
    // joined with a daily heating value over the same two days at one meter.
    let flow=input(reported(),Coverage::complete(domain("meter",0,2*DAY).union(&domain("other",0,2*DAY)).unwrap()).unwrap(),
        InputRole::Flow,Dimension::rate(KindId::GasVolume,gas.clone()),RES);
    let heat=input(reported(),Coverage::complete(domain("meter",0,2*DAY)).unwrap(),InputRole::HeatingValue,
        Dimension::heating_value(gas.clone(),energy.clone()),RES);
    let daily=compose(&[&flow,&heat],&qualified("transform.pointwise"),MappingRequest::Natural,RES).unwrap();
    assert_eq!(daily.coverage().domain(),&domain("meter",0,2*DAY));
    assert_eq!(daily.evidence().ceiling(),reported().ceiling());
    // Without a calendar a cut inside a contiguous daily run cannot be proven to
    // fall on a day boundary, so even an apparently aligned second-day join is
    // refused as daily; it stays available as intraday output under the cap.
    let second_day=input(reported(),Coverage::complete(domain("meter",DAY,2*DAY)).unwrap(),InputRole::HeatingValue,
        Dimension::heating_value(gas.clone(),energy.clone()),RES);
    assert_eq!(refusal(compose(&[&flow,&second_day],&qualified("transform.pointwise"),MappingRequest::Natural,RES).unwrap_err()).code,
        RefusalCode::IntradayCap);
    let capped=compose(&[&flow,&second_day],&qualified("transform.pointwise"),MappingRequest::Natural,TemporalResolution::Intraday).unwrap();
    assert_eq!(capped.evidence().ceiling(),Ceiling::Uncalibrated);
    // A full 24-hour heating-value day offset six hours into the flow run keeps a
    // whole 24 hours, so only the cut check can refuse it.
    let offset=input(reported(),Coverage::complete(domain("meter",6*3600,30*3600)).unwrap(),InputRole::HeatingValue,
        Dimension::heating_value(gas.clone(),energy.clone()),RES);
    assert_eq!(refusal(compose(&[&flow,&offset],&qualified("transform.pointwise"),MappingRequest::Natural,RES).unwrap_err()).code,
        RefusalCode::IntradayCap);
    let capped=compose(&[&flow,&offset],&qualified("transform.pointwise"),MappingRequest::Natural,TemporalResolution::Intraday).unwrap();
    assert_eq!(capped.coverage().domain().seconds().unwrap(),24*3600);
    assert_eq!(capped.evidence().ceiling(),Ceiling::Uncalibrated);
    // Dropping a whole separate run keeps daily grain: integrate the second of two
    // disjoint daily runs exactly.
    let runs=input(reported(),Coverage::complete(domain("meter",0,DAY).union(&domain("meter",2*DAY,3*DAY)).unwrap()).unwrap(),
        InputRole::Rate,Dimension::rate(KindId::Energy,energy.clone()),RES);
    let one_run=compose(&[&runs],&qualified("transform.integrate"),MappingRequest::Integrate{domain:domain("meter",2*DAY,3*DAY)},RES).unwrap();
    assert_eq!(one_run.coverage().domain(),&domain("meter",2*DAY,3*DAY));
    assert_eq!(one_run.evidence().ceiling(),reported().ceiling());
    // A 25-hour fall-back day followed by a 24-hour day: 23 hours from the start is
    // two hours short of the true boundary, and any cut inside the run is refused.
    let fall_back=input(reported(),Coverage::complete(domain("meter",0,49*3600)).unwrap(),InputRole::Rate,
        Dimension::rate(KindId::Energy,energy.clone()),RES);
    assert_eq!(refusal(compose(&[&fall_back],&qualified("transform.integrate"),MappingRequest::Integrate{domain:domain("meter",0,23*3600)},RES).unwrap_err()).code,
        RefusalCode::IntradayCap);
    assert_eq!(compose(&[&fall_back],&qualified("transform.integrate"),MappingRequest::Integrate{domain:domain("meter",0,23*3600)},
        TemporalResolution::Intraday).unwrap().evidence().ceiling(),Ceiling::Uncalibrated);
    // A one-hour piece on the run boundary, and a one-hour window wholly outside the
    // declared domain, are sub-daily: refused as daily, admitted only under the cap.
    let rate=input(reported(),Coverage::complete(domain("meter",0,DAY)).unwrap(),InputRole::Rate,
        Dimension::rate(KindId::Energy,energy.clone()),RES);
    for window in [domain("meter",0,3600),domain("meter",DAY,DAY+3600)] {
        assert_eq!(refusal(compose(&[&rate],&qualified("transform.integrate"),MappingRequest::Integrate{domain:window.clone()},RES).unwrap_err()).code,
            RefusalCode::IntradayCap);
        let capped=compose(&[&rate],&qualified("transform.integrate"),MappingRequest::Integrate{domain:window},TemporalResolution::Intraday).unwrap();
        assert_eq!(capped.evidence().ceiling(),Ceiling::Uncalibrated);
    }
    // No composed operator coarsens time. Hourly heating values shifted by a declared
    // map stay hourly, so a pushforward cannot relabel them daily (they could then
    // join a daily flow as a matching "daily" run and render hourly cells).
    let hourly_heat=input(reported(),Coverage::complete(domain("meter",0,DAY)).unwrap(),InputRole::Input,
        Dimension::heating_value(gas,energy.clone()),TemporalResolution::Intraday);
    let shift=|resolution| compose(&[&hourly_heat],&qualified("transform.pushforward"),
        MappingRequest::ShiftSeconds{seconds:3600,map_receipt:digest("hourly heat map")},resolution);
    assert_eq!(refusal(shift(RES).unwrap_err()).code,RefusalCode::IntradayCap);
    assert_eq!(shift(TemporalResolution::Intraday).unwrap().coverage().domain(),&domain("meter",3600,DAY+3600));
    // Integration keeps one total per input cell, so hourly rates integrated over a
    // whole day are still hourly totals: refused as daily. As Intraday output with no
    // daily input involved, nothing triggers the public cap.
    let hourly_rate=input(reported(),Coverage::complete(domain("meter",0,DAY)).unwrap(),InputRole::Rate,
        Dimension::rate(KindId::Energy,energy),TemporalResolution::Intraday);
    let integrate=|resolution| compose(&[&hourly_rate],&qualified("transform.integrate"),
        MappingRequest::Integrate{domain:domain("meter",0,DAY)},resolution);
    assert_eq!(refusal(integrate(RES).unwrap_err()).code,RefusalCode::IntradayCap);
    assert_eq!(integrate(TemporalResolution::Intraday).unwrap().evidence().ceiling(),reported().ceiling());
}

#[test]
fn join_retains_unmatched_members_and_pushforward_maps_coverage() {
    let a=domain("a",0,DAY); let b=domain("b",0,DAY); let c=domain("c",0,DAY);
    let left=input(reported(),Coverage::complete(a.union(&b).unwrap()).unwrap(),InputRole::Left,energy_dimension(),RES);
    let right=input(reported(),Coverage::complete(b.union(&c).unwrap()).unwrap(),InputRole::Right,energy_dimension(),RES);
    let joined=compose(&[&left,&right],&qualified("transform.identity_join"),MappingRequest::IdentityJoin{domain:a.union(&b).unwrap().union(&c).unwrap()},RES).unwrap();
    assert_eq!(joined.coverage().measured_fraction().unwrap(),rat(1,3));
    let source=input(reported(),Coverage::complete(domain("meter",0,DAY)).unwrap(),InputRole::Input,energy_dimension(),RES);
    let shifted=compose(&[&source],&qualified("transform.pushforward"),MappingRequest::ShiftSeconds{seconds:3600,map_receipt:digest("map fixture")},RES).unwrap();
    assert_eq!(shifted.coverage().domain(),&domain("meter",3600,DAY+3600));
    assert_eq!(shifted.coverage().measured_fraction().unwrap(),Rational::ONE);
}

#[test]
fn nonadditive_heat_uses_declared_energy_weights() {
    let hv=Dimension::heating_value(BasisId::parse("BASE-TEST-GAS").unwrap(),BasisId::parse("BTU-IT").unwrap());
    let a=input(reported(),Coverage::complete(domain("a",0,DAY)).unwrap(),InputRole::Population,hv.clone(),RES);
    let b=input(reported(),Coverage::complete(domain("b",0,DAY)).unwrap(),InputRole::Population,hv,RES);
    assert_eq!(refusal(compose(&[&a,&b],&qualified("transform.spatial_aggregate"),MappingRequest::Natural,RES).unwrap_err()).code,RefusalCode::NonAdditiveAggregate);
    let rule=MixRule{id:scope("mix.energy_weighted_heat"),witness:digest("mix fixture"),weight_basis:WeightBasis::Energy};
    let mixed=compose(&[&a,&b],&qualified("transform.spatial_aggregate"),MappingRequest::WeightedMix{rule:rule.clone()},RES).unwrap();
    assert_eq!(mixed.coverage().measured_fraction().unwrap(),Rational::ONE);
    assert_eq!(weighted_mix(&[(rat(1,1),rat(1,1)),(rat(3,1),rat(3,1))],&rule).unwrap(),rat(5,2));
}

#[test]
fn fractions_are_not_additive_even_when_underlying_quantity_trait_is() {
    use fpline_units::{BasisDefinition, BasisRow, ExactQty, FractionKind, Registry, Source, Unit};
    let id = BasisId::parse("SI").unwrap();
    let row = BasisRow::new(id.clone(), Unit::Fraction, BasisDefinition::Dimensionless,
        Source::new("synthetic fraction basis", digest("fraction fixture")).unwrap()).unwrap();
    let registry = Registry::new(vec![row], vec![]).unwrap();
    let value = ExactQty::<FractionKind>::new(5, 1, 0, 0, id, &registry).unwrap();
    let series = ExactSeries::new(vec![(SupportCell::new(scope("a"), interval(0, DAY)), value)]).unwrap();
    assert_eq!(refusal(series.total().unwrap_err()).code, RefusalCode::NonAdditiveAggregate);
    assert_eq!(refusal(additive_union(&[&series]).unwrap_err()).code, RefusalCode::NonAdditiveAggregate);
    assert!(!Dimension::quantity(KindId::Fraction, BasisId::parse("SI").unwrap()).additive());
}

#[test]
fn pushforward_qualifies_mapped_validity_and_retains_source_staleness() {
    let evidence = reported();
    let mut source_facts = facts();
    source_facts.validity = interval(-200, -100);
    let input = ClaimInput::new(ClaimInputParts {
        evidence: evidence.clone(),
        state: ClaimState::evaluate(&evidence, &source_facts, &cut(10), ViewDecision::Visible),
        coverage: Coverage::complete(domain("meter", -200, -100)).unwrap(),
        validity: source_facts.validity, dimension: energy_dimension(), role: InputRole::Input,
        world: fpline_units::WorldId::parse("shp.fixture").unwrap(), calibration: Calibration::Uncalibrated,
        origin: DataOrigin::Public, resolution: RES,
    }).unwrap();
    let registry = registry();
    let id = TransformId::parse("transform.pushforward").unwrap();
    let mut qualification = witness(&registry, &id);
    qualification.validity = interval(0, 1000);
    let transform = registry.qualify(&id, &qualification, &cut(10)).unwrap();
    let output = compose(&[&input], &transform,
        MappingRequest::ShiftSeconds { seconds: 200, map_receipt: digest("declared temporal map") }, RES).unwrap();
    assert_eq!(output.validity(), interval(0, 100));
    assert_eq!(output.coverage().domain(), &domain("meter", 0, 100));
    assert!(matches!(output.state().freshness(), Freshness::Stale { .. }));
}

#[test]
fn pointwise_stipulated_twenty_four_hour_flow_has_eighteen_shared_hours() {
    let gas = BasisId::parse("BASE-TEST-GAS").unwrap();
    let flow = input(reported(), Coverage::complete(domain("meter", 0, 24 * 3600)).unwrap(), InputRole::Flow,
        Dimension::rate(KindId::GasVolume, gas.clone()), RES);
    let heat = input(reported(), Coverage::complete(domain("meter", 6 * 3600, 30 * 3600)).unwrap(), InputRole::HeatingValue,
        Dimension::heating_value(gas, BasisId::parse("BTU-IT").unwrap()), RES);
    // Eighteen shared hours of a daily flow are an intraday slice (BD-032): a daily label is refused.
    assert_eq!(refusal(compose(&[&flow, &heat], &qualified("transform.pointwise"), MappingRequest::Natural, RES).unwrap_err()).code,
        RefusalCode::IntradayCap);
    let output = compose(&[&flow, &heat], &qualified("transform.pointwise"), MappingRequest::Natural, TemporalResolution::Intraday).unwrap();
    assert_eq!(output.coverage().domain(), &domain("meter", 6 * 3600, 24 * 3600));
    assert_eq!(output.coverage().domain().seconds().unwrap(), 18 * 3600);
    assert_eq!(output.evidence().ceiling(), Ceiling::Uncalibrated);
}


#[test]
fn empty_imputation_rows_do_not_demote_measured_coverage_and_material_rows_need_witnesses() {
    let whole = domain("meter", 0, DAY);
    let empty = ImputedSupport {
        transform: TransformId::parse("transform.pointwise").unwrap(),
        witness: fpline_units::Digest::from_bytes([0; 32]), support: Support::empty(),
    };
    let measured = Coverage::new(whole.clone(), whole.clone(), vec![empty]).unwrap();
    assert!(measured.imputed().is_empty());
    assert_eq!(measured.measured_fraction().unwrap(), Rational::ONE);
    let material = ImputedSupport {
        transform: TransformId::parse("transform.pointwise").unwrap(),
        witness: fpline_units::Digest::from_bytes([0; 32]), support: whole.clone(),
    };
    assert_eq!(refusal(Coverage::new(whole, Support::empty(), vec![material]).unwrap_err()).code, RefusalCode::Laundering);
}

#[test]
fn exact_union_bounds_total_fan_in_before_cloning_cells() {
    let one = series(&[(0, 1)]);
    let inputs = vec![&one; MAX_SUPPORT_CELLS + 1];
    assert!(matches!(additive_union(&inputs), Err(ClaimError::Invalid { .. })));
}

