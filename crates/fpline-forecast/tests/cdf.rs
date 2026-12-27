mod common;

use common::{number, probability, refusal, space, target, tolerance, tolerances};
use fpline_core::Digest;
use fpline_forecast::{
    ElicitedObject, Evaluation, QuantitySpace, Representation, ScoreRule, ScoreUnits, TargetValue,
};
use fpline_forecast::cdf::*;
use fpline_registry::ToleranceKind;

fn segment(right: f64, controls: [f64; 3]) -> CubicCdfSegment {
    CubicCdfSegment::new(target(right), controls.map(probability))
}

fn power_law(start: f64, end: f64) -> PiecewiseCubicCdf {
    PiecewiseCubicCdf::new(target(start), vec![segment(end, [0.0, 0.0, 1.0])]).unwrap()
}

fn budget() -> CrpsTolerance {
    let id = "TOL-SCORE-CUBIC-CRPS";
    let registry = tolerances();
    let row = registry.tolerance(id).unwrap();
    assert_eq!(row.qoi, "score.cubic_cdf.crps");
    CrpsTolerance::from_admitted_row(
        id, row.content_digest(), target(tolerance(id, ToleranceKind::Absolute)),
    ).unwrap()
}

fn contains(score: &CertifiedCrps, expected: f64) {
    assert!(score.lower().get() <= expected && expected <= score.upper().get(),
        "oracle {expected:?} outside [{:?}, {:?}]", score.lower(), score.upper());
    assert!(score.lower() <= score.estimate() && score.estimate() <= score.upper());
    assert!(score.absolute_error().get() <= score.tolerance().absolute().value().get());
}

#[test]
fn cubic_interior_boundary_and_tail_losses_enclose_independent_rational_integrals() {
    let cubic = power_law(0.0, 1.0);
    let tol = budget();
    let fixture = include_str!("../fixtures/cubic_crps.tsv");
    for case in fixture.lines().filter(|l| !l.starts_with('#') && !l.is_empty()) {
        let triple: Vec<f64> = case.split('\t').map(|v| v.parse::<f64>().unwrap()).collect();
        let [y, numerator, denominator] = triple[..] else { panic!("expected a rational oracle") };
        let observation = target(y);
        let score = cubic.crps(&observation, &tol).unwrap();
        contains(&score, numerator / denominator);
        assert_eq!(score.representation(), Representation::CdfGrid);
        assert_eq!(score.representation().schema_name(), "cdf_grid");
        assert_eq!(score.evaluation(), Evaluation::CertifiedCubicCdfQuadrature);
        assert_eq!(score.rule(), ScoreRule::Crps);
        assert_eq!(score.units(), ScoreUnits::Target(space()));
        assert_eq!(score.elicited_object(), ElicitedObject::FullDistribution);
        assert_eq!(score.law(), &cubic);
        assert_eq!(score.observation(), &observation);
        assert_eq!(score.tolerance(), &tol);
        assert_eq!(score.method(), CUBIC_CRPS_METHOD);
        assert_eq!(score, cubic.crps(&observation, &tol).unwrap());
    }
}

#[test]
fn subdivision_and_affine_coordinates_preserve_the_law_and_enclosed_integral() {
    let tol = budget();
    let whole = power_law(0.0, 1.0);
    // Subdivision of t^3 at t = 1/2 expressed exactly in the Bernstein basis.
    let refined = PiecewiseCubicCdf::new(target(0.0), vec![
        segment(0.5, [0.0, 0.0, 0.125]),
        segment(1.0, [0.25, 0.5, 1.0]),
    ]).unwrap();
    let shifted = power_law(16.0, 20.0);
    for y in [0.0_f64, 0.25, 0.5, 1.0] {
        let exact = 9.0 / 14.0 - y + y * y * y * y / 2.0;
        contains(&whole.crps(&target(y), &tol).unwrap(), exact);
        contains(&refined.crps(&target(y), &tol).unwrap(), exact);
        contains(&shifted.crps(&target(16.0 + 4.0 * y), &tol).unwrap(), 4.0 * exact);
    }
}

#[test]
fn interior_flat_cdf_cells_contribute_to_crps() {
    let law = PiecewiseCubicCdf::new(target(0.0), vec![
        segment(1.0, [0.0, 0.0, 0.5]),
        segment(3.0, [0.5, 0.5, 0.5]),
        segment(4.0, [0.5, 0.5, 1.0]),
    ]).unwrap();
    // 1/28 from the first cubic, 1/2 from the plateau and 9/56 from the last cubic.
    contains(&law.crps(&target(2.0), &budget()).unwrap(), 39.0 / 56.0);
}

#[test]
fn joint_certificates_withhold_near_a_threshold_and_decide_separated_gaps() {
    let tol = budget();
    let observation = target(0.0);
    let candidate = power_law(0.0, 1.0).crps(&observation, &tol).unwrap();
    let reference = power_law(0.0, 2.0).crps(&observation, &tol).unwrap();
    let near = candidate.improvement_over(&reference, &target(9.0 / 14.0)).unwrap();
    assert_eq!(near.decision(), ContrastDecision::Withheld);
    assert!(near.lower().get() <= reference.lower().get() - candidate.upper().get());
    assert!(near.upper().get() >= reference.upper().get() - candidate.lower().get());
    assert_eq!(candidate.improvement_over(&reference, &target(0.5)).unwrap().decision(),
        ContrastDecision::Above);
    assert_eq!(candidate.improvement_over(&reference, &target(0.75)).unwrap().decision(),
        ContrastDecision::Below);

    let different_outcome = power_law(0.0, 2.0).crps(&target(0.5), &tol).unwrap();
    refusal(candidate.improvement_over(&different_outcome, &target(0.0)));
    let foreign = TargetValue::new(QuantitySpace::new("other", "other").unwrap(), number(0.0));
    refusal(candidate.improvement_over(&reference, &foreign));
}

#[test]
fn declines_invalid_laws_wrong_units_and_uncertifiable_ranges() {
    let tol = budget();
    refusal(PiecewiseCubicCdf::new(target(0.0), Vec::new()));
    refusal(PiecewiseCubicCdf::new(target(1.0), vec![segment(1.0, [0.0, 0.0, 1.0])]));
    refusal(PiecewiseCubicCdf::new(target(0.0), vec![segment(1.0, [0.6, 0.1, 1.0])]));
    refusal(PiecewiseCubicCdf::new(target(0.0), vec![segment(1.0, [0.1, 0.5, 0.9])]));
    refusal(PiecewiseCubicCdf::new(target(0.0), vec![
        segment(1.0, [0.0, 0.25, 0.5]), segment(2.0, [0.25, 0.75, 1.0]),
    ]));
    let foreign = TargetValue::new(QuantitySpace::new("gas-day-flow", "m3/d").unwrap(), number(1.0));
    refusal(PiecewiseCubicCdf::new(target(0.0), vec![
        CubicCdfSegment::new(foreign.clone(), [0.0, 0.0, 1.0].map(probability)),
    ]));
    let law = power_law(0.0, 1.0);
    refusal(law.crps(&foreign, &tol));
    let foreign_budget = CrpsTolerance::from_admitted_row(tol.id(), tol.row_digest(), foreign).unwrap();
    refusal(law.crps(&target(0.0), &foreign_budget));
    // The width and/or weighted loss cannot be enclosed within a finite representable range.
    refusal(power_law(-f64::MAX, f64::MAX).crps(&target(0.0), &tol));
    // Valid law but grossly exceeds the admitted absolute roundoff budget.
    refusal(power_law(0.0, 1.0e100).crps(&target(0.0), &tol));
    refusal(CrpsTolerance::from_admitted_row(tol.id(), Digest::from_bytes([0; 32]), target(1.0)));
    refusal(CrpsTolerance::from_admitted_row(tol.id(), tol.row_digest(), target(0.0)));
}

#[test]
fn subnormal_support_and_tiny_positive_mass_have_conservative_bounds() {
    let least = f64::from_bits(1);
    let tiny = power_law(0.0, least);
    let score = tiny.crps(&target(0.0), &budget()).unwrap();
    // The exact 9/14 * least lies strictly between 0 and least. A collapsed
    // zero-width binary64 interval cannot possibly certify this calculation.
    assert_eq!(score.lower().get(), 0.0);
    assert!(score.upper().get() >= least);
    let almost_one = 1.0_f64.next_down();
    let law = PiecewiseCubicCdf::new(target(0.0), vec![
        segment(1.0, [0.0, least, almost_one]),
        segment(2.0, [almost_one, almost_one, 1.0]),
    ]).unwrap();
    let tail = law.crps(&target(1.5), &budget()).unwrap();
    assert!(tail.lower().get() > 0.0);
    assert!(tail.upper() >= tail.lower());
}
