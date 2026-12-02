mod common;

use common::*;
use fpline_core::{det, pairwise_sum};
use fpline_registry::ToleranceKind;

/// Test-only quadrature of the production per-observation scores. This is not a
/// public CRPS implementation, a certified integration or an admitted score.
fn integrate(f: impl Fn(f64) -> f64, lower: f64, upper: f64, count: u32) -> f64 {
    assert_eq!(count % 2, 0);
    let width = (upper - lower) / f64::from(count);
    let mut terms = vec![f(lower), f(upper)];
    for index in 1..count {
        let factor = if index % 2 == 0 { 2.0 } else { 4.0 };
        terms.push(factor * f(lower + f64::from(index) * width));
    }
    pairwise_sum(&terms).unwrap() * width / 3.0
}

fn standard_density(y: f64) -> f64 {
    det::exp(-0.5 * y * y).unwrap() / std::f64::consts::TAU.sqrt()
}

#[test]
fn calibrated_gaussian_beats_the_width_inflation_control_in_expected_crps() {
    for (sigma, case) in [(1.0, "expected_crps_honest"), (1.25, "expected_crps_inflated")] {
        let law = gaussian(0.0, sigma);
        let expected = integrate(
            |y| finite(&law.crps(&target(y)).unwrap()) * standard_density(y), -12.0, 12.0, 8192,
        );
        close(expected, oracle(case));
    }
    assert!(oracle("expected_crps_honest") < oracle("expected_crps_inflated"));
}

#[test]
fn width_inflation_fails_registered_sharpness_and_worsens_expected_winkler() {
    let c = 1.6449;
    let allowed = tolerance("TOL-SCORE-SHARPNESS", ToleranceKind::Relative);
    let honest_width = 2.0 * c;
    let inflated_width = 1.25 * honest_width;
    assert!(
        (inflated_width - honest_width) / honest_width > allowed,
        "planted widening must fail the registered sharpness allowance",
    );
    for (half_width, case) in [(c, "expected_winkler_honest"), (1.25 * c, "expected_winkler_inflated")] {
        let report = interval(-half_width, half_width, 0.1);
        let integrand = |y| finite(&report.winkler(&target(y)).unwrap()) * standard_density(y);
        // Split at both kinks so the independent Simpson oracle exercises the
        // production interval score without an unregistered endpoint error.
        let expected = integrate(integrand, -12.0, -half_width, 8192)
            + integrate(integrand, -half_width, half_width, 8192)
            + integrate(integrand, half_width, 12.0, 8192);
        close(expected, oracle(case));
    }
    assert!(oracle("expected_winkler_honest") < oracle("expected_winkler_inflated"));
}

#[test]
fn constant_climatology_never_beats_itself_and_honest_binary_probability_minimizes_expectation() {
    let baseline = bernoulli(0.2);
    let same_constant = bernoulli(0.2);
    for observed in [false, true] {
        let reference = baseline.brier(observed).unwrap();
        let candidate = same_constant.brier(observed).unwrap();
        reference.ensure_compatible_with(&candidate).unwrap();
        assert_eq!(candidate.loss(), reference.loss());
    }
    let expected = |p| {
        let report = bernoulli(p);
        0.2 * finite(&report.brier(true).unwrap()) + 0.8 * finite(&report.brier(false).unwrap())
    };
    close(expected(0.2), 0.16);
    close(expected(0.5), 0.25);
    assert!(expected(0.2) < expected(0.5));
}
