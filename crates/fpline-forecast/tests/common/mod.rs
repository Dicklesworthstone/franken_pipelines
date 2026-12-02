#![allow(dead_code)]

use fpline_core::CanonicalF64;
use fpline_forecast::*;
use fpline_registry::{Registry, ToleranceKind};

pub fn number(value: f64) -> CanonicalF64 { CanonicalF64::new(value).unwrap() }
pub fn probability(value: f64) -> Probability { Probability::new(number(value)).unwrap() }
pub fn weight(value: f64) -> PositiveWeight { PositiveWeight::new(number(value)).unwrap() }
pub fn space() -> QuantitySpace { QuantitySpace::new("gas-day-flow", "Bcf/d").unwrap() }
pub fn target(value: f64) -> TargetValue { TargetValue::new(space(), number(value)) }
pub fn gaussian(mean: f64, sigma: f64) -> Gaussian {
    Gaussian::new(target(mean), TargetScale::new(target(sigma)).unwrap()).unwrap()
}
pub fn interval(lower: f64, upper: f64, alpha: f64) -> CentralInterval {
    CentralInterval::new(target(lower), target(upper), probability(alpha)).unwrap()
}
pub fn bernoulli(value: f64) -> Bernoulli {
    Bernoulli::new(EventSpace::new("OFO-issued").unwrap(), probability(value))
}
pub fn discrete(values: &[f64], weights: &[f64]) -> DiscreteDistribution {
    DiscreteDistribution::new(
        values.iter().copied().map(target).collect(),
        weights.iter().copied().map(weight).collect(),
    ).unwrap()
}
pub fn quantiles(levels: &[f64], weights: &[f64], values: &[f64]) -> QuantileForecast {
    let rule = QuantileRule::new(
        space(), levels.iter().copied().map(probability).collect(),
        weights.iter().copied().map(weight).collect(),
    ).unwrap();
    QuantileForecast::new(rule, values.iter().copied().map(target).collect()).unwrap()
}
pub fn finite(score: &Score) -> f64 { score.loss().finite().expect("expected finite loss").get() }
pub fn oracle(case: &str) -> f64 {
    include_str!("../../fixtures/oracles.tsv").lines()
        .filter_map(|line| line.split_once('\t'))
        .find(|(name, _)| *name == case).unwrap().1.parse().unwrap()
}
pub fn tolerances() -> Registry {
    Registry::load("tolerances", include_str!("../../fixtures/tolerances.toml")).unwrap()
}
pub fn tolerance(id: &str, kind: ToleranceKind) -> f64 {
    let registry = tolerances();
    let row = registry.tolerance(id).unwrap();
    assert_eq!(row.kind, kind);
    // Test-only conversion of the actual typed exact registry ratio.
    row.value.numerator().to_string().parse::<f64>().unwrap()
        / row.value.denominator().to_string().parse::<f64>().unwrap()
}
pub fn close(actual: f64, expected: f64) {
    let bound = tolerance("TOL-SCORE-CLOSED-FORM", ToleranceKind::Absolute);
    assert!(actual.is_finite() && expected.is_finite());
    assert!((actual - expected).abs() <= bound, "actual {actual:?}, expected {expected:?}, bound {bound:?}");
}
pub fn refusal<T: std::fmt::Debug>(result: Result<T, ScoreError>) {
    let error = result.unwrap_err();
    assert_eq!(error.refusal_code(), 617);
    assert_eq!(error.exit_code(), 7);
}
