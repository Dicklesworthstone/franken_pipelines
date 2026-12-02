mod common;

use common::*;
use fpline_forecast::*;

#[test]
fn median_only_is_scale_blind_and_never_mislabeled_crps() {
    let median = quantiles(&[0.5], &[1.0], &[0.0]).score(&target(0.0)).unwrap();
    assert_eq!(finite(&median), 0.0);
    assert_eq!(median.contract().rule(), ScoreRule::FiniteQuantile);
    assert_eq!(median.contract().elicited_object(), ElicitedObject::FiniteQuantiles);
    refusal(median.require_full_law());
    close(finite(&gaussian(0.0, 1.0).crps(&target(0.0)).unwrap()), oracle("gaussian_standard_zero"));
    close(
        finite(&gaussian(0.0, 100.0).crps(&target(0.0)).unwrap()),
        100.0 * oracle("gaussian_standard_zero"),
    );
}

#[test]
fn nonuniform_weights_affect_only_the_declared_finite_quantile_object() {
    let one = quantiles(&[0.25, 0.5, 0.75], &[1.0, 1.0, 1.0], &[-1.0, 0.0, 1.0])
        .score(&target(0.0)).unwrap();
    let other = quantiles(&[0.25, 0.5, 0.75], &[1.0, 2.0, 1.0], &[-1.0, 0.0, 1.0])
        .score(&target(0.0)).unwrap();
    close(finite(&one), 1.0 / 6.0);
    close(finite(&other), 1.0 / 8.0);
    refusal(one.ensure_compatible_with(&other));
    assert_eq!(one.representation(), Representation::Quantiles);
    assert_eq!(one.contract().quantile_levels().unwrap().len(), 3);
    assert_eq!(other.contract().quantile_weights().unwrap()[1], weight(2.0));
    refusal(one.require_full_law());
    refusal(other.require_full_law());
}

#[test]
fn same_levels_and_raw_weights_are_required_even_when_two_losses_happen_to_tie() {
    let first = quantiles(&[0.25, 0.75], &[1.0, 1.0], &[0.0, 0.0])
        .score(&target(0.0)).unwrap();
    for other in [
        quantiles(&[0.2, 0.8], &[1.0, 1.0], &[0.0, 0.0]),
        quantiles(&[0.25, 0.75], &[2.0, 2.0], &[0.0, 0.0]),
    ] {
        let other = other.score(&target(0.0)).unwrap();
        assert_eq!(first.loss(), other.loss());
        refusal(first.ensure_compatible_with(&other));
    }
    let same_rule = quantiles(&[0.25, 0.75], &[1.0, 1.0], &[-2.0, 2.0])
        .score(&target(0.0)).unwrap();
    first.ensure_compatible_with(&same_rule).unwrap();
}

#[test]
fn quantile_shapes_endpoints_and_order_are_validated() {
    refusal(QuantileRule::new(space(), vec![], vec![]));
    refusal(QuantileRule::new(space(), vec![probability(0.5)], vec![]));
    for levels in [
        vec![probability(0.0)],
        vec![probability(1.0)],
        vec![probability(0.5), probability(0.5)],
        vec![probability(0.8), probability(0.2)],
    ] {
        let weights = vec![weight(1.0); levels.len()];
        refusal(QuantileRule::new(space(), levels, weights));
    }
    let rule = QuantileRule::new(
        space(), vec![probability(0.2), probability(0.8)], vec![weight(1.0), weight(1.0)],
    ).unwrap();
    refusal(QuantileForecast::new(rule.clone(), vec![target(1.0)]));
    refusal(QuantileForecast::new(rule.clone(), vec![target(2.0), target(1.0)]));
    QuantileForecast::new(rule, vec![target(1.0), target(1.0)]).unwrap();
}

#[test]
fn zero_weight_tail_exploit_is_unrepresentable_and_underflowing_effective_weights_refuse() {
    refusal(PositiveWeight::new(number(0.0)));
    let tiny = f64::from_bits(1);
    refusal(QuantileRule::new(
        space(), vec![probability(0.2), probability(0.8)],
        vec![weight(tiny), weight(f64::MAX)],
    ));
    // Normalization itself survives, but the registered lower-tail coefficient
    // becomes zero. This is refused before the outcome is observed.
    refusal(QuantileRule::new(
        space(), vec![probability(tiny), probability(0.5)],
        vec![weight(1.0), weight(2.0)],
    ));
    let huge = quantiles(&[0.1, 0.5, 0.9], &[1.0, 1.0, 1.0], &[-1.0e12, 0.0, 1.0e12]);
    let honest = quantiles(&[0.1, 0.5, 0.9], &[1.0, 1.0, 1.0], &[-1.0, 0.0, 1.0]);
    assert!(
        finite(&huge.score(&target(0.0)).unwrap()) > finite(&honest.score(&target(0.0)).unwrap())
    );
}

#[test]
fn finite_weights_are_scaled_before_their_denominator_can_overflow() {
    let report = quantiles(&[0.25, 0.75], &[f64::MAX, f64::MAX], &[-1.0, 1.0]);
    close(finite(&report.score(&target(0.0)).unwrap()), 0.25);
    close(
        finite(&discrete(&[-1.0, 1.0], &[f64::MAX, f64::MAX]).crps(&target(0.0)).unwrap()), 0.5,
    );
}

#[test]
fn unrepresentable_positive_quantile_loss_or_difference_refuses_instead_of_becoming_zero_or_nan() {
    refusal(quantiles(&[0.5], &[1.0], &[0.0]).score(&target(f64::from_bits(1))));
    refusal(quantiles(&[0.5], &[1.0], &[-f64::MAX]).score(&target(f64::MAX)));
}

#[test]
fn quantile_coordinates_cannot_be_substituted_by_equal_numbers_in_another_unit() {
    let other = TargetValue::new(QuantitySpace::new("gas-day-flow", "MMcf/d").unwrap(), number(0.0));
    let rule = QuantileRule::new(space(), vec![probability(0.5)], vec![weight(1.0)]).unwrap();
    refusal(QuantileForecast::new(rule.clone(), vec![other.clone()]));
    refusal(QuantileForecast::new(rule, vec![target(0.0)]).unwrap().score(&other));
}

#[test]
fn exact_finite_law_integrals_cover_points_interiors_and_both_tails() {
    let report = discrete(&[-1.0, 1.0], &[1.0, 1.0]);
    for (y, expected) in [(-3.0, 2.5), (-1.0, 0.5), (0.0, 0.5), (1.0, 0.5), (3.0, 2.5)] {
        let score = report.crps(&target(y)).unwrap();
        close(finite(&score), expected);
        assert_eq!(score.evaluation(), Evaluation::FiniteCdfIntegral);
        score.require_full_law().unwrap();
    }
    let point = discrete(&[2.0], &[7.0]);
    assert_eq!(finite(&point.crps(&target(2.0)).unwrap()), 0.0);
    assert_eq!(finite(&point.crps(&target(-3.0)).unwrap()), 5.0);
    assert_eq!(finite(&point.log_score(&target(2.0)).unwrap()), 0.0);
    assert_eq!(point.log_score(&target(3.0)).unwrap().loss(), LossValue::PositiveInfinity);
}

#[test]
fn finite_atomic_mixture_has_positive_crps_where_its_median_score_is_zero() {
    let law = discrete(&[-2.0, 0.0, 2.0], &[0.05, 0.90, 0.05]);
    close(finite(&law.crps(&target(0.0)).unwrap()), 0.01);
    assert_eq!(
        finite(&quantiles(&[0.5], &[1.0], &[0.0]).score(&target(0.0)).unwrap()), 0.0,
    );
    close(finite(&law.crps(&target(-2.0)).unwrap()), 1.81);
    let score = law.crps(&target(0.0)).unwrap();
    gaussian(0.0, 1.0).crps(&target(0.0)).unwrap().ensure_compatible_with(&score).unwrap();
    // A full finite CDF is supplied; it is not inferred from the median.
    score.require_full_law().unwrap();
}

#[test]
fn a_small_positive_atom_is_not_lost_by_subtracting_cdf_from_one() {
    let law = discrete(&[0.0, 1.0], &[1.0, 1.0e-20]);
    assert!(finite(&law.crps(&target(0.0)).unwrap()) > 0.0);
    assert!(finite(&law.log_score(&target(0.0)).unwrap()) > 0.0);
    assert!(finite(&law.log_score(&target(1.0)).unwrap()) > 40.0);
    refusal(DiscreteDistribution::new(
        vec![target(0.0), target(1.0)], vec![weight(f64::MAX), weight(f64::from_bits(1))],
    ));
}

#[test]
fn finite_law_validation_rejects_ambiguous_support_or_wrong_coordinate() {
    refusal(DiscreteDistribution::new(vec![], vec![]));
    refusal(DiscreteDistribution::new(vec![target(0.0)], vec![]));
    refusal(DiscreteDistribution::new(vec![target(0.0), target(0.0)], vec![weight(1.0); 2]));
    refusal(DiscreteDistribution::new(vec![target(1.0), target(0.0)], vec![weight(1.0); 2]));
    let other = TargetValue::new(QuantitySpace::new("other-quantity", "Bcf/d").unwrap(), number(1.0));
    refusal(DiscreteDistribution::new(vec![target(0.0), other.clone()], vec![weight(1.0); 2]));
    refusal(discrete(&[0.0], &[1.0]).crps(&other));
}

#[test]
fn finite_law_crps_and_log_are_proper_on_a_known_discrete_truth() {
    let honest = discrete(&[0.0, 1.0], &[1.0, 3.0]);
    let wrong = discrete(&[0.0, 1.0], &[1.0, 1.0]);
    let expected_crps = |report: &DiscreteDistribution| {
        0.25 * finite(&report.crps(&target(0.0)).unwrap())
            + 0.75 * finite(&report.crps(&target(1.0)).unwrap())
    };
    close(expected_crps(&honest), 0.1875);
    close(expected_crps(&wrong), 0.25);
    let expected_log = |report: &DiscreteDistribution| {
        0.25 * finite(&report.log_score(&target(0.0)).unwrap())
            + 0.75 * finite(&report.log_score(&target(1.0)).unwrap())
    };
    assert!(expected_log(&honest) < expected_log(&wrong));
}
