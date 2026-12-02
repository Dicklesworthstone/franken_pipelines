mod common;

use common::*;
use fpline_core::{CanonicalF64, NumericError};
use fpline_forecast::*;

#[test]
fn gaussian_crps_matches_independent_analytic_references() {
    for (mean, sigma, y, case) in [
        (0.0, 1.0, 0.0, "gaussian_standard_zero"),
        (0.0, 1.0, 0.7, "gaussian_standard_07"),
        (2.25, 0.12, 2.45, "gaussian_worked_012"),
        (2.25, 2.0, 2.45, "gaussian_worked_2"),
        (2.25, 0.02, 2.45, "gaussian_worked_002"),
    ] {
        close(finite(&gaussian(mean, sigma).crps(&target(y)).unwrap()), oracle(case));
    }
}

#[test]
fn scores_carry_their_object_units_and_calculation_without_claiming_qualification() {
    let score = gaussian(0.0, 1.0).crps(&target(0.7)).unwrap();
    assert_eq!(score.contract().rule(), ScoreRule::Crps);
    assert_eq!(score.contract().elicited_object(), ElicitedObject::FullDistribution);
    assert_eq!(score.contract().units(), ScoreUnits::Target(space()));
    assert_eq!(score.evaluation(), Evaluation::AnalyticGaussianCrps);
    assert_eq!(score.representation().schema_name(), "cdf_closed_form");
    assert_eq!(score.law_support(), LawSupport::NormalizedLaw);
    score.require_full_law().unwrap();
}

#[test]
fn gaussian_density_is_scored_directly_before_it_can_underflow() {
    let score = gaussian(0.0, 1.0).log_score(&target(40.0)).unwrap();
    close(finite(&score), oracle("gaussian_log_tail_40"));
    score.require_full_law().unwrap();
    assert_eq!(score.contract().units(), ScoreUnits::Nats(DominatingMeasure::lebesgue(space())));
    assert_eq!(
        gaussian(0.0, 1.0).log_score(&target(-40.0)).unwrap().loss(),
        score.loss(),
    );
}

#[test]
fn gaussian_tail_crps_remains_finite_after_standardized_deviation_overflows() {
    let report = gaussian(0.0, f64::MIN_POSITIVE);
    let score = report.crps(&target(100.0)).unwrap();
    assert_eq!(finite(&score), 100.0);
    refusal(report.log_score(&target(f64::MAX)));
}

#[test]
fn zero_or_negative_scale_and_wrong_coordinate_refuse() {
    refusal(TargetScale::new(target(0.0)));
    refusal(TargetScale::new(target(-1.0)));
    let other = TargetValue::new(QuantitySpace::new("gas-day-flow", "MMcf/d").unwrap(), number(1.0));
    refusal(Gaussian::new(target(0.0), TargetScale::new(other.clone()).unwrap()));
    refusal(gaussian(0.0, 1.0).crps(&other));
}

#[test]
fn public_number_boundary_rejects_nonfinite_and_noncanonical_values() {
    assert_eq!(CanonicalF64::new(f64::NAN), Err(NumericError::NaN));
    assert_eq!(CanonicalF64::new(f64::INFINITY), Err(NumericError::NonFinite));
    assert_eq!(CanonicalF64::new(-0.0), Err(NumericError::NegativeZero));
    refusal(Probability::new(number(-0.1)));
    refusal(Probability::new(number(1.1)));
    refusal(PositiveWeight::new(number(0.0)));
    refusal(PositiveWeight::new(number(-1.0)));
}

#[test]
fn winkler_penalizes_width_even_when_coverage_rewards_the_wide_report() {
    let y = target(2.45);
    let honest = interval(2.10, 2.40, 0.2);
    let wide = interval(0.0, 10.0, 0.2);
    close(finite(&honest.winkler(&y).unwrap()), oracle("winkler_worked"));
    close(finite(&wide.winkler(&y).unwrap()), oracle("winkler_wide"));
    assert!(!honest.coverage(&y).unwrap().covered());
    assert!(wide.coverage(&y).unwrap().covered());
    assert_eq!(wide.coverage(&y).unwrap().alpha(), probability(0.2));
    assert_eq!(wide.winkler(&y).unwrap().contract().elicited_object(), ElicitedObject::CentralInterval);
    refusal(wide.winkler(&y).unwrap().require_full_law());
}

#[test]
fn winkler_accepts_ties_and_checks_alpha_and_crossed_endpoints() {
    assert_eq!(finite(&interval(1.0, 1.0, 0.1).winkler(&target(1.0)).unwrap()), 0.0);
    refusal(CentralInterval::new(target(2.0), target(1.0), probability(0.1)));
    refusal(CentralInterval::new(target(0.0), target(1.0), probability(0.0)));
    refusal(CentralInterval::new(target(0.0), target(1.0), probability(1.0)));
    // 2/alpha would overflow, but the actual covered-interval score is one.
    assert_eq!(
        finite(&interval(0.0, 1.0, f64::from_bits(1)).winkler(&target(0.5)).unwrap()), 1.0,
    );
}

#[test]
fn flat_cdf_intervals_have_equal_expected_winkler_loss() {
    // The exact finite-law expectation under P(-2,0,2)=(.05,.90,.05).
    // All three intervals are population optima; uniqueness is not claimed.
    for (lower, upper) in [(-2.0, 0.0), (-1.0, 1.0), (0.0, 2.0)] {
        let forecast = interval(lower, upper, 0.1);
        let expected = 0.05 * finite(&forecast.winkler(&target(-2.0)).unwrap())
            + 0.90 * finite(&forecast.winkler(&target(0.0)).unwrap())
            + 0.05 * finite(&forecast.winkler(&target(2.0)).unwrap());
        close(expected, 4.0);
    }
}

#[test]
fn brier_and_log_worked_event_scores_match_independent_answers() {
    for (p, brier, log) in [(0.15, "brier_015", "log_015"), (0.05, "brier_005", "log_005")] {
        let report = bernoulli(p);
        close(finite(&report.brier(true).unwrap()), oracle(brier));
        close(finite(&report.log_score(true).unwrap()), oracle(log));
        assert_eq!(report.brier(true).unwrap().contract().units(), ScoreUnits::Dimensionless);
        assert_eq!(
            report.brier(true).unwrap().contract().elicited_object(), ElicitedObject::BinaryProbability,
        );
    }
}

#[test]
fn impossible_events_have_typed_infinite_log_loss_without_a_floor() {
    assert_eq!(bernoulli(0.0).log_score(true).unwrap().loss(), LossValue::PositiveInfinity);
    assert_eq!(bernoulli(1.0).log_score(false).unwrap().loss(), LossValue::PositiveInfinity);
    assert_eq!(finite(&bernoulli(0.0).log_score(false).unwrap()), 0.0);
    assert_eq!(finite(&bernoulli(1.0).log_score(true).unwrap()), 0.0);
    assert_eq!(finite(&bernoulli(0.0).brier(true).unwrap()), 1.0);
}

#[test]
fn rare_event_log_complements_do_not_round_away_positive_loss() {
    let tiny = f64::from_bits(1);
    let score = bernoulli(tiny).log_score(false).unwrap();
    assert_eq!(score.loss().finite().unwrap().to_bits(), tiny.to_bits());
    refusal(bernoulli(tiny).brier(false)); // its squared loss is unrepresentable
}

#[test]
fn evaluated_density_is_explicitly_weaker_than_a_normalized_law() {
    let measure = DominatingMeasure::named("mixed-outcome", "leb-plus-declared-atoms-v1").unwrap();
    let score = EvaluatedDensity::new(number(0.15), measure.clone(), "observation-1").unwrap()
        .log_score().unwrap();
    close(finite(&score), oracle("log_015"));
    assert_eq!(score.law_support(), LawSupport::EvaluatedDensityOnly);
    refusal(score.require_full_law());
    assert_eq!(
        EvaluatedDensity::new(number(0.0), measure.clone(), "observation-1").unwrap()
            .log_score().unwrap().loss(),
        LossValue::PositiveInfinity,
    );
    assert!(finite(
        &EvaluatedDensity::new(number(2.0), measure.clone(), "observation-1").unwrap()
            .log_score().unwrap()
    ) < 0.0, "a density can exceed one; negative log loss is valid");
    refusal(EvaluatedDensity::new(number(-1.0), measure, "observation-1"));
}

#[test]
fn comparison_contract_checks_units_measures_event_identity_and_observation() {
    let original = gaussian(0.0, 1.0).crps(&target(0.0)).unwrap();
    let alternative = gaussian(1.0, 2.0).crps(&target(0.0)).unwrap();
    original.ensure_compatible_with(&alternative).unwrap();
    refusal(original.ensure_compatible_with(&gaussian(0.0, 1.0).crps(&target(1.0)).unwrap()));
    refusal(bernoulli(0.2).brier(true).unwrap().ensure_compatible_with(
        &Bernoulli::new(EventSpace::new("OFO-cancelled").unwrap(), probability(0.2))
            .brier(true).unwrap(),
    ));
    let count = discrete(&[0.0], &[1.0]).log_score(&target(0.0)).unwrap();
    let density = gaussian(0.0, 1.0).log_score(&target(0.0)).unwrap();
    refusal(count.ensure_compatible_with(&density));
    let one = EvaluatedDensity::new(
        number(0.5), DominatingMeasure::named("space", "measure-a").unwrap(), "obs",
    ).unwrap().log_score().unwrap();
    let other = EvaluatedDensity::new(
        number(0.5), DominatingMeasure::named("space", "measure-b").unwrap(), "obs",
    ).unwrap().log_score().unwrap();
    refusal(one.ensure_compatible_with(&other));
}

#[test]
fn gaussian_winkler_quantile_and_discrete_scores_obey_coordinate_metamorphisms() {
    let transform = |value: f64| 4.0 * value + 8.0;
    let y = 0.7;
    let gaussian_original = gaussian(0.2, 0.8).crps(&target(y)).unwrap();
    let gaussian_transformed = gaussian(transform(0.2), 4.0 * 0.8).crps(&target(transform(y))).unwrap();
    close(finite(&gaussian_transformed), 4.0 * finite(&gaussian_original));
    close(
        finite(&gaussian(8.2, 0.8).crps(&target(8.7)).unwrap()), finite(&gaussian_original),
    );
    let original = interval(-1.0, 1.0, 0.2).winkler(&target(y)).unwrap();
    let transformed = interval(transform(-1.0), transform(1.0), 0.2)
        .winkler(&target(transform(y))).unwrap();
    close(finite(&transformed), 4.0 * finite(&original));
    let original = quantiles(&[0.2, 0.5, 0.8], &[1.0, 3.0, 1.0], &[-1.0, 0.0, 1.0])
        .score(&target(y)).unwrap();
    let transformed = quantiles(&[0.2, 0.5, 0.8], &[1.0, 3.0, 1.0], &[4.0, 8.0, 12.0])
        .score(&target(transform(y))).unwrap();
    close(finite(&transformed), 4.0 * finite(&original));
    let original = discrete(&[-1.0, 0.0, 1.0], &[1.0, 3.0, 1.0]).crps(&target(y)).unwrap();
    let transformed = discrete(&[4.0, 8.0, 12.0], &[1.0, 3.0, 1.0])
        .crps(&target(transform(y))).unwrap();
    close(finite(&transformed), 4.0 * finite(&original));
}

#[test]
fn deterministic_replay_preserves_all_typed_score_bits() {
    let report = gaussian(2.25, 0.12);
    let first = report.crps(&target(2.45)).unwrap();
    for _ in 0..100 { assert_eq!(report.crps(&target(2.45)).unwrap(), first); }
}

#[test]
fn missing_registered_tolerance_refuses_187() {
    let error = tolerances().tolerance("TOL-NOT-REGISTERED").unwrap_err();
    assert_eq!(error.refusal_code(), 187);
}

#[test]
fn evaluated_counting_mass_cannot_exceed_one_even_without_a_normalization_proof() {
    for measure in [
        DominatingMeasure::quantity_counting(space()),
        DominatingMeasure::binary_counting(EventSpace::new("OFO-issued").unwrap()),
    ] {
        refusal(EvaluatedDensity::new(number(1.5), measure.clone(), "obs"));
        let at_one = EvaluatedDensity::new(number(1.0), measure, "obs").unwrap();
        assert_eq!(finite(&at_one.log_score().unwrap()), 0.0);
    }
    let density = EvaluatedDensity::new(
        number(1.5), DominatingMeasure::lebesgue(space()), "obs",
    ).unwrap();
    assert!(finite(&density.log_score().unwrap()) < 0.0);
}
