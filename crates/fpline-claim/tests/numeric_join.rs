mod common;
use common::*;
use fpline_claim::*;
use fpline_units::{BasisId, ClaimId, KindId, Rational, WorldId};
use std::collections::BTreeMap;

const RES: TemporalResolution = TemporalResolution::DailyOrCoarser;
fn cell(subject: &str, a: i64, b: i64) -> SupportCell {
    SupportCell::new(scope(subject), interval(a, b))
}
fn metadata() -> RenderMetadata {
    RenderMetadata::new("original admitted vintage", "source uncertainty retained").unwrap()
}
fn cells(subject: &str, values: &[(i64, i64, i128)]) -> Vec<(SupportCell, Rational)> {
    values.iter().map(|(a, b, value)|
        (cell(subject, *a, *b), Rational::from_integer(*value))).collect()
}
fn numeric(
    id: &str, declared: Support, dimension: Dimension, semantics: ScalarSemantics,
    values: Vec<(SupportCell, Rational)>,
) -> NumericClaim {
    let observed = Support::new(values.iter().map(|(cell, _)| cell.clone()).collect()).unwrap();
    admit(id, reported(), Coverage::measured(declared, observed).unwrap(), dimension, semantics, values)
}
fn admit(
    id: &str, evidence: Evidence, coverage: Coverage, dimension: Dimension,
    semantics: ScalarSemantics, values: Vec<(SupportCell, Rational)>,
) -> NumericClaim {
    NumericClaim::from_admitted(
        input(evidence, coverage, InputRole::Series, dimension, RES),
        semantics, values, ClaimId::parse(&format!("clm_{id}")).unwrap(), metadata(),
    ).unwrap()
}
fn total(id: &str, subject: &str, bounds: (i64, i64), values: &[(i64, i64, i128)]) -> NumericClaim {
    numeric(id, domain(subject, bounds.0, bounds.1), energy_dimension(),
        ScalarSemantics::IntervalTotal, cells(subject, values))
}
fn rate_dimension() -> Dimension {
    Dimension::rate(KindId::Energy, BasisId::parse("BTU-IT").unwrap())
}
fn show(join: &NumericJoin) -> NumericJoinView {
    match render_numeric_join(Some(join), &request(Meaning::Other, Meaning::Other)).unwrap() {
        Rendered::Value { value, .. } => value,
        other => panic!("expected paired values: {other:?}"),
    }
}

#[test]
fn matching_identities_retain_both_values_and_every_unmatched_member() {
    let a = domain("a", 0, 10);
    let b = domain("b", 0, 10);
    let c = domain("c", 0, 10);
    let d = domain("requested-but-unobserved", 0, 10);
    let left = numeric("left_members", a.union(&b).unwrap(), energy_dimension(),
        ScalarSemantics::IntervalTotal, vec![
            (cell("a", 0, 10), Rational::from_integer(3)),
            (cell("b", 0, 10), Rational::from_integer(11)),
        ]);
    let right = numeric("right_members", b.union(&c).unwrap(), energy_dimension(),
        ScalarSemantics::IntervalTotal, vec![
            (cell("b", 0, 10), Rational::from_integer(13)),
            (cell("c", 0, 10), Rational::from_integer(17)),
        ]);
    let declared = a.union(&b).unwrap().union(&c).unwrap().union(&d).unwrap();
    let transform = qualified("transform.identity_join");
    let joined = left.identity_join(&right, declared.clone(), &transform, RES).unwrap();
    let view = show(&joined);
    assert_eq!(view.values(), &BTreeMap::from([
        (cell("b", 0, 10), (Rational::from_integer(11), Rational::from_integer(13))),
    ]));
    assert_eq!(view.semantics(), ScalarSemantics::IntervalTotal);
    assert_eq!(view.metadata().coverage().domain(), &declared);
    assert_eq!(view.metadata().coverage().measured_fraction().unwrap(), rat(1, 4));
    assert_eq!(view.metadata().coverage().missing(), &a.union(&c).unwrap().union(&d).unwrap());
    assert_eq!(view.metadata().sources().len(), 2);
    let reference = view.metadata().transforms().iter().next().unwrap();
    assert_eq!(reference.id(), transform.contract().id());
    assert_eq!(reference.registry(), transform.registry_digest());
    assert_eq!(reference.qualification(), transform.witness());
    let reverse = show(&right.identity_join(&left, declared, &transform, RES).unwrap());
    assert_eq!(reverse.values(), &BTreeMap::from([
        (cell("b", 0, 10), (Rational::from_integer(13), Rational::from_integer(11))),
    ]));
    assert_eq!(reverse.metadata(), view.metadata());
}

#[test]
fn constant_rates_pair_exact_intersections_without_arithmetic_or_zero_fill() {
    let left = numeric("left_rates", domain("meter", 0, 20), rate_dimension(),
        ScalarSemantics::ConstantRatePerSecond, cells("meter", &[(0, 10, 2), (10, 20, i128::MAX)]));
    let right = numeric("right_rates", domain("meter", 5, 25), rate_dimension(),
        ScalarSemantics::ConstantRatePerSecond, cells("meter", &[(5, 15, 7), (15, 25, 11)]));
    let joined = left.identity_join(&right, domain("meter", 0, 25),
        &qualified("transform.identity_join"), RES).unwrap();
    let view = show(&joined);
    assert_eq!(view.values(), &BTreeMap::from([
        (cell("meter", 5, 10), (Rational::from_integer(2), Rational::from_integer(7))),
        (cell("meter", 10, 15), (Rational::from_integer(i128::MAX), Rational::from_integer(7))),
        (cell("meter", 15, 20), (Rational::from_integer(i128::MAX), Rational::from_integer(11))),
    ]));
    assert_eq!(view.semantics(), ScalarSemantics::ConstantRatePerSecond);
    assert_eq!(view.metadata().coverage().measured_fraction().unwrap(), rat(3, 5));
    assert_eq!(view.metadata().coverage().missing(),
        &domain("meter", 0, 5).union(&domain("meter", 20, 25)).unwrap());
    let diagnostic = format!("{joined:?}");
    assert!(!diagnostic.contains(&i128::MAX.to_string()));
    assert!(!diagnostic.contains("clm_left_rates"));
}

#[test]
fn identity_join_never_splits_either_interval_total() {
    let whole = total("whole", "meter", (0, 20), &[(0, 20, 100)]);
    let pieces = total("pieces", "meter", (0, 20), &[(0, 10, 40), (10, 20, 60)]);
    let shifted = total("shifted", "meter", (10, 30), &[(10, 30, 100)]);
    let transform = qualified("transform.identity_join");
    for (left, right, declared) in [
        (&whole, &pieces, domain("meter", 0, 20)),
        (&pieces, &whole, domain("meter", 0, 20)),
        (&whole, &shifted, domain("meter", 0, 30)),
        (&shifted, &whole, domain("meter", 0, 30)),
    ] {
        assert_eq!(refusal(left.identity_join(right, declared, &transform, RES).unwrap_err()).code,
            RefusalCode::SupportMismatch);
    }
}

#[test]
fn join_domain_cannot_discard_unmatched_source_members() {
    let left = total("domain_left", "left", (0, 10), &[(0, 10, 2)]);
    let right = total("domain_right", "right", (0, 10), &[(0, 10, 3)]);
    assert_eq!(refusal(left.identity_join(&right, domain("left", 0, 10),
        &qualified("transform.identity_join"), RES).unwrap_err()).code, RefusalCode::SupportMismatch);
}

#[test]
fn empty_matching_support_is_an_empty_pair_view_with_missing_coverage() {
    let left = total("empty_left", "left", (0, 10), &[(0, 10, 0)]);
    let right = total("empty_right", "right", (0, 10), &[(0, 10, 0)]);
    let declared = domain("left", 0, 10).union(&domain("right", 0, 10)).unwrap();
    let joined = left.identity_join(&right, declared.clone(), &qualified("transform.identity_join"), RES).unwrap();
    let view = show(&joined);
    assert!(view.values().is_empty());
    assert_eq!(view.metadata().coverage().missing(), &declared);
    assert_eq!(view.metadata().coverage().measured_fraction().unwrap(), Rational::ZERO);
}

#[test]
fn join_requires_its_qualified_operator_and_compatible_semantics() {
    let totals = total("totals", "meter", (0, 10), &[(0, 10, 2)]);
    let rates = numeric("rates", domain("meter", 0, 10), rate_dimension(),
        ScalarSemantics::ConstantRatePerSecond, cells("meter", &[(0, 10, 2)]));
    assert!(totals.identity_join(&rates, domain("meter", 0, 10),
        &qualified("transform.identity_join"), RES).is_err());
    assert_eq!(refusal(totals.identity_join(&totals, domain("meter", 0, 10),
        &qualified("transform.additive_union"), RES).unwrap_err()).code, RefusalCode::Laundering);
}

#[test]
fn hidden_join_inputs_fail_before_support_or_value_diagnostics() {
    let evidence = reported();
    let source_facts = facts();
    let hidden_input = ClaimInput::new(ClaimInputParts {
        state: ClaimState::evaluate(&evidence, &source_facts, &cut(10), ViewDecision::HideExistence),
        evidence, coverage: Coverage::complete(domain("meter", 0, 20)).unwrap(),
        validity: source_facts.validity, dimension: energy_dimension(), role: InputRole::Series,
        world: WorldId::parse("shp.fixture").unwrap(), calibration: Calibration::Uncalibrated,
        origin: DataOrigin::Public, resolution: RES,
    }).unwrap();
    let hidden = NumericClaim::from_admitted(hidden_input, ScalarSemantics::IntervalTotal,
        cells("meter", &[(0, 20, i128::MAX)]), ClaimId::parse("clm_hidden_join").unwrap(), metadata()).unwrap();
    let pieces = total("visible_pieces", "meter", (0, 20), &[(0, 10, 1), (10, 20, 2)]);
    let transform = qualified("transform.identity_join");
    let forward = hidden.identity_join(&pieces, domain("meter", 0, 20), &transform, RES).unwrap_err();
    let reverse = pieces.identity_join(&hidden, domain("meter", 0, 20), &transform, RES).unwrap_err();
    assert_eq!(forward, reverse);
    assert_eq!(refusal(forward).reason, "a material input is unavailable for numerical composition");
    let impossible_use = request(Meaning::Prediction, Meaning::InterventionOutcome);
    assert_eq!(render_numeric_join(None, &impossible_use).unwrap(), Rendered::NotFound);
}

#[test]
fn join_keeps_failed_gate_labels_and_refuses_a_qualified_conclusion() {
    let evidence = reported().restricted(QualificationRestriction {
        gate: "GATE-JOIN-FIXTURE".into(), disposition: GateDisposition::Failed, purpose: Purpose::AsFiled,
    }).unwrap();
    let left = admit("restricted", evidence, Coverage::complete(domain("meter", 0, 10)).unwrap(),
        energy_dimension(), ScalarSemantics::IntervalTotal, cells("meter", &[(0, 10, 2)]));
    let right = total("unrestricted", "meter", (0, 10), &[(0, 10, 3)]);
    let joined = left.identity_join(&right, domain("meter", 0, 10), &qualified("transform.identity_join"), RES).unwrap();
    let Rendered::Value { value, qualification_restrictions, .. } =
        render_numeric_join(Some(&joined), &request(Meaning::Other, Meaning::Other)).unwrap()
        else { panic!("screening result should retain its qualification label") };
    assert_eq!(qualification_restrictions.len(), 1);
    assert!(matches!(value.metadata().color(), Color::Estimated { .. }));
    let mut qualified_use = request(Meaning::Other, Meaning::Other);
    qualified_use.requirement = UseRequirement::QualifiedConclusion;
    assert_eq!(refusal(render_numeric_join(Some(&joined), &qualified_use).unwrap_err()).code,
        RefusalCode::Laundering);
}

#[test]
fn join_keeps_modelled_imputation_distinct_from_measured_support() {
    let declared = domain("meter", 0, 20);
    let imputed = Coverage::new(declared.clone(), domain("meter", 0, 10), vec![ImputedSupport {
        transform: TransformId::parse("transform.pushforward").unwrap(),
        witness: digest("qualified source imputation"), support: domain("meter", 10, 20),
    }]).unwrap();
    let evidence = Evidence::source(SourceEvidence::ModelledUncalibrated, Purpose::AsFiled, scope("fixture"));
    let left = admit("modelled_left", evidence, imputed, energy_dimension(),
        ScalarSemantics::IntervalTotal, cells("meter", &[(0, 10, 2), (10, 20, 4)]));
    let right = total("measured_right", "meter", (0, 20), &[(0, 10, 3), (10, 20, 5)]);
    let transform = qualified("transform.identity_join");
    let joined = left.identity_join(&right, declared, &transform, RES).unwrap();
    let view = show(&joined);
    assert_eq!(view.values().len(), 2);
    assert_eq!(view.metadata().coverage().measured_fraction().unwrap(), rat(1, 2));
    assert!(view.metadata().coverage().missing().is_empty());
    assert_eq!(view.metadata().coverage().imputed().len(), 1);
    assert_eq!(&view.metadata().coverage().imputed()[0].transform, transform.contract().id());
    assert_eq!(view.metadata().coverage().imputed()[0].witness, transform.witness());
    assert_eq!(view.metadata().admission().ceiling(), Ceiling::Uncalibrated);
}

