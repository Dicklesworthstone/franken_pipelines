use crate::{
    Evaluation, LawSupport, LossValue, PositiveWeight, Probability, QuantitySpace, Representation,
    Score, ScoreError, TargetValue,
    numeric::{MAX_POINTS, finite, nonnegative, normalized_weights, positive_product},
    score::{ContractKind, Observation},
};
use fpline_core::pairwise_sum;

/// Finite elicited quantiles, with the same immutable levels and raw weights
/// required across compared reports. A quadrature grid is not a CRPS certificate.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct QuantileRule {
    space: QuantitySpace,
    levels: Vec<Probability>,
    weights: Vec<PositiveWeight>,
}

impl QuantileRule {
    pub fn new(
        space: QuantitySpace, levels: Vec<Probability>, weights: Vec<PositiveWeight>,
    ) -> Result<Self, ScoreError> {
        if levels.is_empty() || levels.len() > MAX_POINTS || levels.len() != weights.len() {
            return Err(ScoreError::Invalid("quantile levels and weights must have equal nonzero lengths"));
        }
        for level in &levels { level.interior()?; }
        if levels.windows(2).any(|pair| pair[0].raw() >= pair[1].raw()) {
            return Err(ScoreError::Invalid("quantile levels must be strictly increasing"));
        }
        let normalized = normalized_weights(&weights)?;
        for (weight, level) in normalized.iter().zip(&levels) {
            // Validate both tails before seeing the report/outcome. A vanished
            // effective coefficient must not make a particular miss free.
            positive_product(*weight, level.raw())?;
            positive_product(*weight, 1.0 - level.raw())?;
        }
        Ok(Self { space, levels, weights })
    }
    pub fn space(&self) -> &QuantitySpace { &self.space }
    pub fn levels(&self) -> &[Probability] { &self.levels }
    pub fn weights(&self) -> &[PositiveWeight] { &self.weights }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct QuantileForecast { rule: QuantileRule, values: Vec<TargetValue> }

impl QuantileForecast {
    pub fn new(rule: QuantileRule, values: Vec<TargetValue>) -> Result<Self, ScoreError> {
        if values.len() != rule.levels.len() {
            return Err(ScoreError::Invalid("quantile values and levels have different lengths"));
        }
        if values.iter().any(|value| value.space() != &rule.space) {
            return Err(ScoreError::Incompatible("quantiles use a different target coordinate"));
        }
        if values.windows(2).any(|pair| pair[0].raw() > pair[1].raw()) {
            return Err(ScoreError::Invalid("quantile values are crossed"));
        }
        Ok(Self { rule, values })
    }
    pub fn rule(&self) -> &QuantileRule { &self.rule }
    pub fn values(&self) -> &[TargetValue] { &self.values }

    pub fn score(&self, outcome: &TargetValue) -> Result<Score, ScoreError> {
        if outcome.space() != &self.rule.space {
            return Err(ScoreError::Incompatible("observation uses a different target coordinate"));
        }
        let weights = normalized_weights(&self.rule.weights)?;
        let mut terms = Vec::with_capacity(self.values.len());
        for ((value, level), weight) in self.values.iter().zip(&self.rule.levels).zip(weights) {
            let residual = finite(outcome.raw() - value.raw())?;
            let coefficient = positive_product(
                weight, if residual < 0.0 { 1.0 - level.raw() } else { level.raw() },
            )?;
            terms.push(positive_product(coefficient, residual.abs())?);
        }
        let loss = nonnegative(pairwise_sum(&terms)?)?;
        Ok(Score::new(
            ContractKind::Quantiles {
                space: self.rule.space.clone(), levels: self.rule.levels.clone(),
                weights: self.rule.weights.clone(),
            },
            Representation::Quantiles, Evaluation::WeightedPinball, LawSupport::PartialSummary,
            Observation::Real(outcome.clone()), LossValue::Finite(loss),
        ))
    }
}
