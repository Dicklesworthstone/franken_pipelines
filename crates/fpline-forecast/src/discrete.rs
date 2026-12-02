use crate::{
    DominatingMeasure, Evaluation, LawSupport, LossValue, PositiveWeight, Representation,
    Score, ScoreError, TargetValue,
    numeric::{MAX_POINTS, MassTree, canonical, finite, nonnegative, normalized_weights, positive_product},
    score::{ContractKind, Observation},
};
use fpline_core::{det, pairwise_sum};

/// A fully specified finite law, including point masses and tied population
/// quantiles. Supports are strictly increasing; positive weights are normalized
/// without silently dropping an atom. All atoms share one quantity and unit.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DiscreteDistribution { support: Vec<TargetValue>, weights: Vec<PositiveWeight> }

impl DiscreteDistribution {
    pub fn new(support: Vec<TargetValue>, weights: Vec<PositiveWeight>) -> Result<Self, ScoreError> {
        if support.is_empty() || support.len() > MAX_POINTS || support.len() != weights.len() {
            return Err(ScoreError::Invalid("finite support and weights need equal nonzero lengths"));
        }
        if support.iter().any(|value| value.space() != support[0].space()) {
            return Err(ScoreError::Incompatible("finite support uses different target coordinates"));
        }
        if support.windows(2).any(|pair| pair[0].raw() >= pair[1].raw()) {
            return Err(ScoreError::Invalid("finite support must be strictly increasing"));
        }
        normalized_weights(&weights)?;
        Ok(Self { support, weights })
    }
    pub fn support(&self) -> &[TargetValue] { &self.support }
    pub fn weights(&self) -> &[PositiveWeight] { &self.weights }

    /// Integrate the finite CDF exactly by segments, evaluated in binary64.
    /// Separate prefix/suffix masses avoid 1-CDF cancellation in a small tail.
    /// Nonnegative terms avoid subtracting two large absolute-moment sums.
    pub fn crps(&self, outcome: &TargetValue) -> Result<Score, ScoreError> {
        self.support[0].same_space(outcome)?;
        let masses = normalized_weights(&self.weights)?;
        let mass_tree = MassTree::new(&masses)?;
        let y = outcome.raw();
        let first = self.support[0].raw();
        let last = self.support[self.support.len() - 1].raw();
        let mut terms = Vec::with_capacity(self.support.len() * 2);
        if y < first { terms.push(finite(first - y)?); }
        if y > last { terms.push(finite(y - last)?); }
        for (index, pair) in self.support.windows(2).enumerate() {
            let left = pair[0].raw();
            let right = pair[1].raw();
            // Both ranges use the same balanced tree over canonical support
            // order. Querying each tail costs O(log n), with no 1-CDF subtraction.
            let below = mass_tree.prefix(index + 1)?;
            let above = mass_tree.suffix(index + 1)?;
            if y > left {
                let width = finite(y.min(right) - left)?;
                terms.push(positive_product(width, positive_product(below, below)?)?);
            }
            if y < right {
                let width = finite(right - y.max(left))?;
                terms.push(positive_product(width, positive_product(above, above)?)?);
            }
        }
        let loss = nonnegative(pairwise_sum(&terms)?)?;
        Ok(Score::new(
            ContractKind::Crps(self.support[0].space().clone()), Representation::FiniteDiscrete,
            Evaluation::FiniteCdfIntegral, LawSupport::NormalizedLaw,
            Observation::Real(outcome.clone()), LossValue::Finite(loss),
        ))
    }

    /// The counting measure is declared over the whole target sample space, not
    /// over just this report's atoms. An absent atom therefore has zero mass.
    pub fn log_score(&self, outcome: &TargetValue) -> Result<Score, ScoreError> {
        self.support[0].same_space(outcome)?;
        let masses = normalized_weights(&self.weights)?;
        let position = self.support.iter().position(|value| value.value() == outcome.value());
        let loss = if let Some(index) = position {
            let log_mass = if masses[index] > 0.5 {
                let other: Vec<_> = masses.iter().enumerate()
                    .filter_map(|(i, mass)| if i != index { Some(*mass) } else { None }).collect();
                -det::ln_1p(-pairwise_sum(&other)?)?
            } else { -det::ln(masses[index])? };
            LossValue::Finite(canonical(log_mass)?)
        } else { LossValue::PositiveInfinity };
        Ok(Score::new(
            ContractKind::Log(DominatingMeasure::quantity_counting(self.support[0].space().clone())),
            Representation::FiniteDiscrete, Evaluation::AnalyticLogDensity, LawSupport::NormalizedLaw,
            Observation::Real(outcome.clone()), loss,
        ))
    }
}
