mod common;
use common::*;
use fpline_claim::*;
use fpline_units::{BasisId, ClaimId, HvBasis, KindId, Rational, WaterBasis, WorldId};
use std::collections::BTreeSet;

const DAILY: TemporalResolution = TemporalResolution::DailyOrCoarser;
fn cell(subject: &str, a: i64, b: i64) -> SupportCell {
    SupportCell::new(scope(subject), interval(a, b))
}
fn heat_dimension(water: WaterBasis, basis: HvBasis) -> Dimension {
    Dimension::heating_value_with_basis(BasisId::parse("BASE-GAS").unwrap(),
        BasisId::parse("BTU-IT").unwrap(), water, basis)
}
fn heat_basis() -> Dimension { heat_dimension(WaterBasis::Dry, HvBasis::GrossReal) }
fn energy_rate() -> Dimension {
    Dimension::rate(KindId::Energy, BasisId::parse("BTU-IT").unwrap())
}
fn rule() -> MixRule {
    MixRule { id: scope("mix.energy_weighted_heat"), witness: digest("admitted energy mix fixture"),
        weight_basis: WeightBasis::Energy }
}
fn admit(id: &str, input: ClaimInput, semantics: ScalarSemantics,
    values: Vec<(SupportCell, Rational)>, proposition: NumericProposition) -> NumericClaim {
    NumericClaim::from_admitted_proposition(input, semantics, values,
        ClaimId::parse(&format!("clm_{id}")).unwrap(),
        RenderMetadata::new(format!("source vintage {id}"), "source uncertainty retained").unwrap(), proposition).unwrap()
}
fn numeric(id: &str, subject: &str, dimension: Dimension, semantics: ScalarSemantics,
    bounds: (i64, i64), values: &[(i64, i64, i128)]) -> NumericClaim {
    let values: Vec<_> = values.iter().map(|(a, b, value)|
        (cell(subject, *a, *b), Rational::from_integer(*value))).collect();
    let known = Support::new(values.iter().map(|(cell, _)| cell.clone()).collect()).unwrap();
    admit(id, input(reported(), Coverage::measured(domain(subject, bounds.0, bounds.1), known).unwrap(),
        InputRole::Series, dimension, DAILY), semantics, values,
        NumericProposition::new(Meaning::Other, PropositionBasis::NotApplicable))
}
fn heat(id: &str, subject: &str, bounds: (i64, i64), values: &[(i64, i64, i128)]) -> NumericClaim {
    numeric(id, subject, heat_basis(), ScalarSemantics::ConstantIntensive, bounds, values)
}
fn weight(id: &str, subject: &str, bounds: (i64, i64), values: &[(i64, i64, i128)]) -> NumericClaim {
    numeric(id, subject, energy_dimension(), ScalarSemantics::IntervalTotal, bounds, values)
}
fn rate(id: &str, subject: &str, bounds: (i64, i64), values: &[(i64, i64, i128)]) -> NumericClaim {
    numeric(id, subject, energy_rate(), ScalarSemantics::ConstantRatePerSecond, bounds, values)
}
fn mix(pairs: &[(&NumericClaim, &NumericClaim)]) -> Result<NumericMix, ClaimError> {
    NumericClaim::weighted_heat_mix(pairs, &qualified("transform.spatial_aggregate"), &rule(), DAILY)
}
fn view(mix: &NumericMix) -> NumericMixView {
    match render_numeric_mix(Some(mix), &request(Meaning::Other, Meaning::Other)).unwrap() {
        Rendered::Value { value, .. } => value,
        other => panic!("expected a visible weighted result: {other:?}"),
    }
}
fn single_weight(id: &str, evidence: Evidence, coverage: Coverage, value: i128) -> NumericClaim {
    let cells = coverage.known_support().unwrap().cells().iter().cloned()
        .map(|cell| (cell, Rational::from_integer(value))).collect();
    admit(id, input(evidence, coverage, InputRole::Input, energy_dimension(), DAILY),
        ScalarSemantics::IntervalTotal, cells,
        NumericProposition::new(Meaning::Other, PropositionBasis::NotApplicable))
}
fn restricted_weight(id: &str, value: i128, source_facts: StateFacts,
    query: QueryCut, view: ViewDecision) -> NumericClaim {
    let mut parts = input(reported(), Coverage::complete(domain("a", 0, 20)).unwrap(),
        InputRole::Input, energy_dimension(), DAILY).parts().clone();
    parts.state = ClaimState::evaluate(&parts.evidence, &source_facts, &query, view);
    parts.validity = source_facts.validity;
    admit(id, ClaimInput::new(parts).unwrap(), ScalarSemantics::IntervalTotal,
        vec![(cell("a", 0, 20), Rational::from_integer(value))],
        NumericProposition::new(Meaning::Other, PropositionBasis::NotApplicable))
}

#[test]
fn energy_weighted_heat_has_independent_answer_and_role_specific_lineage() {
    let a = heat("heat_a", "a", (0, 20), &[(0, 20, 1000)]);
    let b = heat("heat_b", "b", (0, 20), &[(0, 20, 1200)]);
    let wa = weight("energy_a", "a", (0, 20), &[(0, 20, 100)]);
    let wb = weight("energy_b", "b", (0, 20), &[(0, 20, 300)]);
    let result = mix(&[(&a, &wa), (&b, &wb)]).unwrap();
    let shown = view(&result);
    // 100 units at 1000 and 300 units at 1200 give 1150, not the plain mean 1100.
    let expected = Rational::from_integer(1150);
    assert_eq!(shown.values()[&interval(0, 20)].value(), expected);
    assert_eq!(shown.values().len(), 1);
    assert_eq!(shown.values()[&interval(0, 20)].support(),
        &domain("a", 0, 20).union(&domain("b", 0, 20)).unwrap());
    assert_eq!(shown.metadata().coverage().measured_fraction().unwrap(), Rational::ONE);
    assert_eq!(shown.metadata().sources().len(), 4);
    assert_eq!(shown.weight_semantics(), ScalarSemantics::IntervalTotal);
    assert_eq!(shown.rule(), &rule());
    assert_eq!(shown.inputs().len(), 2);
    assert_eq!(shown.inputs()[0].support(), &domain("a", 0, 20));
    assert_eq!(shown.inputs()[0].heating_sources(),
        &BTreeSet::from([NumericSourceId::Claim(ClaimId::parse("clm_heat_a").unwrap())]));
    assert_eq!(shown.inputs()[0].energy_sources(),
        &BTreeSet::from([NumericSourceId::Claim(ClaimId::parse("clm_energy_a").unwrap())]));
    let step = shown.metadata().transforms().iter().next().unwrap();
    let declared = rule();
    assert_eq!(step.mix_rule(), Some((&declared.id, declared.witness)));
    assert_eq!(step.qualification(), qualified("transform.spatial_aggregate").witness());
    assert_eq!(view(&mix(&[(&b, &wb), (&a, &wa)]).unwrap()), shown);
    assert!(!format!("{result:?}").contains("1150"));
    assert!(matches!(render_numeric_mix(None, &request(Meaning::Other, Meaning::Other)).unwrap(),
        Rendered::NotFound));
}

#[test]
fn constant_energy_rates_refine_exactly_and_changing_cohorts_are_explicit() {
    let a = heat("rate_heat_a", "a", (0, 20), &[(0, 20, 1000)]);
    let b = heat("rate_heat_b", "b", (0, 20), &[(0, 10, 1200), (10, 20, 1400)]);
    let c = heat("rate_heat_c", "c", (10, 30), &[(10, 30, 800)]);
    let wa = rate("rate_energy_a", "a", (0, 20), &[(0, 20, 2)]);
    let wb = rate("rate_energy_b", "b", (0, 20), &[(0, 10, 6), (10, 20, 2)]);
    let wc = rate("rate_energy_c", "c", (10, 30), &[(10, 30, 2)]);
    let shown = view(&mix(&[(&a, &wa), (&b, &wb), (&c, &wc)]).unwrap());
    assert_eq!(shown.values()[&interval(0, 10)].value(), Rational::from_integer(1150));
    assert_eq!(shown.values()[&interval(10, 20)].value(), rat(3200, 3));
    assert_eq!(shown.values()[&interval(20, 30)].value(), Rational::from_integer(800));
    assert_eq!(shown.values()[&interval(0, 10)].support().cells().len(), 2);
    assert_eq!(shown.values()[&interval(10, 20)].support().cells().len(), 3);
    assert_eq!(shown.values()[&interval(20, 30)].support(), &domain("c", 20, 30));
    assert_eq!(shown.weight_semantics(), ScalarSemantics::ConstantRatePerSecond);
    assert_eq!(shown.metadata().coverage().domain().seconds().unwrap(), 60);
}

#[test]
fn energy_totals_cannot_be_apportioned_at_heat_or_population_boundaries() {
    let a = heat("total_heat_a", "a", (0, 20), &[(0, 20, 1000)]);
    let b = heat("total_heat_b", "b", (0, 10), &[(0, 10, 1200)]);
    let wa = weight("total_energy_a", "a", (0, 20), &[(0, 20, 20)]);
    let wb = weight("total_energy_b", "b", (0, 10), &[(0, 10, 30)]);
    assert_eq!(refusal(mix(&[(&a, &wa), (&b, &wb)]).unwrap_err()).code, RefusalCode::SupportMismatch);
    let changing = heat("changing_heat", "a", (0, 20), &[(0, 10, 1000), (10, 20, 1200)]);
    assert_eq!(refusal(mix(&[(&changing, &wa)]).unwrap_err()).code, RefusalCode::SupportMismatch);
    let aligned = weight("aligned_energy", "a", (0, 20), &[(0, 10, 5), (10, 20, 15)]);
    let shown = view(&mix(&[(&changing, &aligned)]).unwrap());
    assert_eq!(shown.values()[&interval(0, 10)].value(), Rational::from_integer(1000));
    assert_eq!(shown.values()[&interval(10, 20)].value(), Rational::from_integer(1200));
}

#[test]
fn partial_or_misaligned_weights_never_create_a_complete_population_mean() {
    let h = heat("complete_heat", "a", (0, 20), &[(0, 20, 1000)]);
    let w = weight("complete_weight", "a", (0, 20), &[(0, 20, 1)]);
    let missing_heat = heat("missing_heat", "a", (0, 20), &[(0, 10, 1000)]);
    let missing_weight = weight("missing_weight", "a", (0, 20), &[(0, 10, 1)]);
    let short_weight = weight("short_weight", "a", (0, 10), &[(0, 10, 1)]);
    let wrong_subject = weight("wrong_subject", "b", (0, 20), &[(0, 20, 1)]);
    for (heat, weight) in [(&missing_heat, &w), (&h, &missing_weight), (&h, &short_weight), (&h, &wrong_subject)] {
        assert_eq!(refusal(mix(&[(heat, weight)]).unwrap_err()).code, RefusalCode::SupportMismatch);
    }
    // Disjoint dates for one subject do not create two disjoint populations.
    let later_heat = heat("later_heat", "a", (20, 40), &[(20, 40, 1200)]);
    let later_weight = weight("later_weight", "a", (20, 40), &[(20, 40, 1)]);
    assert_eq!(refusal(mix(&[(&h, &w), (&later_heat, &later_weight)]).unwrap_err()).code,
        RefusalCode::SupportMismatch);
}

#[test]
fn nonadditive_heat_requires_energy_weights_and_explicit_compatible_physical_bases() {
    let h = heat("physical_heat", "a", (0, 20), &[(0, 20, 1000)]);
    let w = weight("physical_weight", "a", (0, 20), &[(0, 20, 1)]);
    let transform = qualified("transform.spatial_aggregate");
    assert_eq!(refusal(NumericClaim::spatial_aggregate(&[&h], &transform, DAILY).unwrap_err()).code,
        RefusalCode::NonAdditiveAggregate);
    let mut wrong_rule = rule();
    wrong_rule.weight_basis = WeightBasis::Volume;
    assert_eq!(refusal(NumericClaim::weighted_heat_mix(&[(&h, &w)], &transform, &wrong_rule, DAILY)
        .unwrap_err()).code, RefusalCode::NonAdditiveAggregate);
    for dimension in [
        Dimension::quantity(KindId::Energy, BasisId::parse("BTU-TH").unwrap()),
        Dimension::gas_volume(BasisId::parse("BASE-GAS").unwrap(), WaterBasis::Dry),
    ] {
        let wrong = numeric("bad_energy_basis", "a", dimension, ScalarSemantics::IntervalTotal,
            (0, 20), &[(0, 20, 1)]);
        assert_eq!(refusal(mix(&[(&h, &wrong)]).unwrap_err()).code, RefusalCode::BasisMismatch);
    }
    let bw = weight("physical_weight_b", "b", (0, 20), &[(0, 20, 1)]);
    for dimension in [
        heat_dimension(WaterBasis::Saturated, HvBasis::GrossReal),
        heat_dimension(WaterBasis::Dry, HvBasis::NetReal),
    ] {
        let wrong = numeric("bad_heat_basis", "b", dimension, ScalarSemantics::ConstantIntensive,
            (0, 20), &[(0, 20, 1200)]);
        assert_eq!(refusal(mix(&[(&h, &w), (&wrong, &bw)]).unwrap_err()).code,
            RefusalCode::HeatingValueOrEosMismatch);
    }
    let unspecified = numeric("unspecified_heat", "a",
        Dimension::heating_value(BasisId::parse("BASE-GAS").unwrap(), BasisId::parse("BTU-IT").unwrap()),
        ScalarSemantics::ConstantIntensive, (0, 20), &[(0, 20, 1000)]);
    assert_eq!(refusal(mix(&[(&unspecified, &w)]).unwrap_err()).code,
        RefusalCode::HeatingValueOrEosMismatch);
    let b = heat("mixed_semantics_heat", "b", (0, 20), &[(0, 20, 1200)]);
    let wr = rate("mixed_semantics_weight", "b", (0, 20), &[(0, 20, 1)]);
    assert!(matches!(mix(&[(&h, &w), (&b, &wr)]), Err(ClaimError::Invalid { .. })));
}

#[test]
fn zero_weights_retain_lineage_and_evidence_while_negative_or_zero_total_refuse() {
    let a = heat("zero_heat_a", "a", (0, 20), &[(0, 20, 1000)]);
    let b = heat("zero_heat_b", "b", (0, 20), &[(0, 20, 1200)]);
    let wa = single_weight("zero_assumed_weight", source(SourceEvidence::Assumed),
        Coverage::complete(domain("a", 0, 20)).unwrap(), 0);
    let wb = weight("positive_weight", "b", (0, 20), &[(0, 20, 1)]);
    let shown = view(&mix(&[(&a, &wa), (&b, &wb)]).unwrap());
    assert_eq!(shown.values()[&interval(0, 20)].value(), Rational::from_integer(1200));
    assert_eq!(shown.values()[&interval(0, 20)].support().cells().len(), 2);
    assert_eq!(shown.metadata().sources().len(), 4);
    assert_eq!(shown.metadata().admission().ceiling(), Ceiling::Assumed);
    assert_eq!(shown.metadata().color(), &Color::Estimated { unbounded: true });
    assert!(shown.inputs()[0].energy_sources().contains(&NumericSourceId::Claim(ClaimId::parse("clm_zero_assumed_weight").unwrap())));
    assert!(matches!(mix(&[(&a, &wa)]), Err(ClaimError::Invalid { .. })));
    let negative = weight("negative_weight", "a", (0, 20), &[(0, 20, -1)]);
    assert!(matches!(mix(&[(&a, &negative), (&b, &wb)]), Err(ClaimError::Invalid { .. })));
}

#[test]
fn hidden_and_stale_weight_claims_block_before_weight_arithmetic() {
    let h = heat("hidden_weight_heat", "a", (0, 20), &[(0, 20, 1000)]);
    for decision in [ViewDecision::HideExistence, ViewDecision::Redacted { lane: scope("protected") }] {
        let hidden = restricted_weight("hidden_zero_weight", 0, facts(), cut(10), decision);
        assert_eq!(refusal(mix(&[(&h, &hidden)]).unwrap_err()).code, RefusalCode::Laundering);
    }
    let mut expired = facts();
    expired.review_by = Some(time(5));
    let stale = restricted_weight("stale_zero_weight", 0, expired, cut(10), ViewDecision::Visible);
    assert_eq!(refusal(mix(&[(&h, &stale)]).unwrap_err()).code, RefusalCode::Stale);
}

#[test]
fn failed_weight_qualification_survives_mixing_and_blocks_qualified_use() {
    let h = heat("gate_heat", "a", (0, 20), &[(0, 20, 1000)]);
    let restriction = QualificationRestriction { gate: "GATE-WEIGHT".into(),
        disposition: GateDisposition::Failed, purpose: Purpose::AsFiled };
    let w = single_weight("gate_weight", reported().restricted(restriction.clone()).unwrap(),
        Coverage::complete(domain("a", 0, 20)).unwrap(), 1);
    let mixed = mix(&[(&h, &w)]).unwrap();
    let Rendered::Value { value, qualification_restrictions, .. } =
        render_numeric_mix(Some(&mixed), &request(Meaning::Other, Meaning::Other)).unwrap()
        else { panic!("screen-only mix should be visible") };
    assert!(qualification_restrictions.contains(&restriction));
    assert!(matches!(value.metadata().color(), Color::Estimated { .. }));
    let mut use_request = request(Meaning::Other, Meaning::Other);
    use_request.requirement = UseRequirement::QualifiedConclusion;
    assert_eq!(refusal(render_numeric_mix(Some(&mixed), &use_request).unwrap_err()).code,
        RefusalCode::Laundering);
}

#[test]
fn imputed_energy_weight_is_not_promoted_to_measured_heating_coverage() {
    let a = heat("imputed_heat_a", "a", (0, 20), &[(0, 20, 1000)]);
    let b = heat("imputed_heat_b", "b", (0, 20), &[(0, 20, 1200)]);
    let energy_coverage = Coverage::new(domain("a", 0, 20), domain("a", 0, 10),
        vec![ImputedSupport { transform: TransformId::parse("transform.energy_imputation").unwrap(),
            witness: digest("admitted energy imputation"), support: domain("a", 10, 20) }]).unwrap();
    let wa = single_weight("imputed_energy", source(SourceEvidence::ModelledUncalibrated), energy_coverage, 1);
    let wb = weight("measured_energy", "b", (0, 20), &[(0, 20, 3)]);
    let shown = view(&mix(&[(&a, &wa), (&b, &wb)]).unwrap());
    assert_eq!(shown.values()[&interval(0, 20)].value(), Rational::from_integer(1150));
    assert_eq!(shown.metadata().coverage().measured_fraction().unwrap(), rat(3, 4));
    assert!(shown.metadata().coverage().missing().is_empty());
    assert_eq!(shown.metadata().coverage().imputed().len(), 1);
    assert_eq!(shown.metadata().coverage().imputed()[0].support, domain("a", 10, 20));
    assert_eq!(shown.metadata().admission().ceiling(), Ceiling::Uncalibrated);
}

#[test]
fn weight_validity_finality_world_and_query_cut_remain_material() {
    let h = heat("validity_heat", "a", (0, 20), &[(0, 20, 1000)]);
    let window = CorrectionWindow { correction_deadline: time(30), governing_rule: scope("rule.energy_correction") };
    let mut source_facts = facts();
    source_facts.validity = interval(0, 15);
    source_facts.settlement = SettlementEvidence::Correctable(window.clone());
    let w = restricted_weight("provisional_energy", 1, source_facts, cut(10), ViewDecision::Visible);
    let mixed = mix(&[(&h, &w)]).unwrap();
    let Rendered::Value { value, finality: Finality::Provisional { windows }, .. } =
        render_numeric_mix(Some(&mixed), &request(Meaning::Other, Meaning::Other)).unwrap()
        else { panic!("the correction window must remain provisional") };
    assert_eq!(value.metadata().validity(), interval(0, 15));
    assert!(windows.contains(&window));
    let other_cut = restricted_weight("other_cut_energy", 1, facts(), cut(9), ViewDecision::Visible);
    assert_eq!(refusal(mix(&[(&h, &other_cut)]).unwrap_err()).code, RefusalCode::Laundering);
    let mut parts = input(reported(), Coverage::complete(domain("a", 0, 20)).unwrap(),
        InputRole::Input, energy_dimension(), DAILY).parts().clone();
    parts.world = WorldId::parse("shp.another").unwrap();
    let other_world = admit("other_world_energy", ClaimInput::new(parts).unwrap(), ScalarSemantics::IntervalTotal,
        vec![(cell("a", 0, 20), Rational::ONE)],
        NumericProposition::new(Meaning::Other, PropositionBasis::NotApplicable));
    assert_eq!(refusal(mix(&[(&h, &other_world)]).unwrap_err()).code, RefusalCode::WorldMismatch);
}

#[test]
fn weight_propositions_cannot_launder_a_heat_mean_or_substitute_its_basis() {
    let h = heat("meaning_heat", "a", (0, 20), &[(0, 20, 1000)]);
    for (proposition, code) in [
        (NumericProposition::new(Meaning::Scheduled, PropositionBasis::NotApplicable), RefusalCode::Laundering),
        (NumericProposition::new(Meaning::Energy, PropositionBasis::BestEstimate), RefusalCode::BasisSubstitution),
    ] {
        let w = admit("incompatible_energy_proposition",
            input(reported(), Coverage::complete(domain("a", 0, 20)).unwrap(),
                InputRole::Input, energy_dimension(), DAILY),
            ScalarSemantics::IntervalTotal, vec![(cell("a", 0, 20), Rational::ONE)], proposition);
        assert_eq!(refusal(mix(&[(&h, &w)]).unwrap_err()).code, code);
    }
    let energy = admit("typed_energy_weight",
        input(reported(), Coverage::complete(domain("a", 0, 20)).unwrap(),
            InputRole::Input, energy_dimension(), DAILY),
        ScalarSemantics::IntervalTotal, vec![(cell("a", 0, 20), Rational::ONE)],
        NumericProposition::new(Meaning::Energy, PropositionBasis::NotApplicable));
    let mixed = mix(&[(&h, &energy)]).unwrap();
    assert_eq!(view(&mixed).metadata().proposition().meaning(), Meaning::Other);
    assert_eq!(refusal(render_numeric_mix(Some(&mixed), &request(Meaning::Measured, Meaning::Measured))
        .unwrap_err()).code, RefusalCode::Laundering);
}

#[test]
fn intraday_mix_of_daily_public_weights_preserves_the_temporal_evidence_cap() {
    let h = heat("intraday_heat", "a", (0, 20), &[(0, 20, 1000)]);
    let w = weight("daily_energy", "a", (0, 20), &[(0, 20, 1)]);
    let mixed = NumericClaim::weighted_heat_mix(&[(&h, &w)],
        &qualified("transform.spatial_aggregate"), &rule(), TemporalResolution::Intraday).unwrap();
    assert_eq!(view(&mixed).metadata().admission().ceiling(), Ceiling::Uncalibrated);
}

#[test]
fn staggered_population_expansion_is_bounded_by_material_subject_fragments() {
    // 896 source cells would expand to 1 + ... + 448 = 100576 output
    // subject fragments. Counting only 448 time means would miss this limit.
    let mut inputs = Vec::new();
    for index in 0..448_i64 {
        let subject = format!("population.{index}");
        inputs.push((
            heat(&format!("expanded_heat_{index}"), &subject, (index, 449), &[(index, 449, 1000)]),
            rate(&format!("expanded_weight_{index}"), &subject, (index, 449), &[(index, 449, 1)]),
        ));
    }
    let pairs: Vec<_> = inputs.iter().map(|(heat, weight)| (heat, weight)).collect();
    assert!(matches!(mix(&pairs), Err(ClaimError::Invalid { .. })));
}
