use crate::{
    DominatingMeasure, Evaluation, LawSupport, LossValue, Representation, Score, ScoreError,
    TargetScale, TargetValue,
    numeric::{canonical, finite, nonnegative},
    score::{ContractKind, Observation},
};
use fpline_core::det;
use std::f64::consts::{FRAC_1_SQRT_2, PI, TAU};

/// A normalized Gaussian law in one explicitly declared target coordinate.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Gaussian { mean: TargetValue, standard_deviation: TargetScale }

impl Gaussian {
    pub fn new(mean: TargetValue, standard_deviation: TargetScale) -> Result<Self, ScoreError> {
        mean.same_space(standard_deviation.target())?;
        Ok(Self { mean, standard_deviation })
    }
    pub fn mean(&self) -> &TargetValue { &self.mean }
    pub fn standard_deviation(&self) -> &TargetScale { &self.standard_deviation }

    /// Analytic Gaussian CRPS. The absolute-deviation form avoids cancellation
    /// between a nearly-one CDF and its complement in the tails.
    pub fn crps(&self, outcome: &TargetValue) -> Result<Score, ScoreError> {
        self.mean.same_space(outcome)?;
        let deviation = finite(outcome.raw() - self.mean.raw())?.abs();
        let sigma = self.standard_deviation.raw();
        let z = deviation / sigma;
        let (erf, twice_pdf) = if z.is_infinite() {
            // A finite positive quotient overflow is beyond the representable
            // Gaussian tail: erf rounds to one and exp(-z²/2) rounds to zero.
            (1.0, 0.0)
        } else {
            let half_square = (z * 0.5) * z;
            let density = if half_square.is_infinite() { 0.0 }
                else { det::exp(-half_square)? / TAU.sqrt() };
            (det::erf(z * FRAC_1_SQRT_2)?, 2.0 * density)
        };
        let loss = nonnegative(
            finite(deviation * erf)? + finite(sigma * (twice_pdf - 1.0 / PI.sqrt()))?
        )?;
        if loss.get() == 0.0 {
            // A positive Gaussian scale always has positive CRPS. Preserve that
            // fact by refusing an unrepresentable tiny result, not flooring it.
            return Err(ScoreError::Invalid("positive Gaussian loss is below the representable range"));
        }
        Ok(Score::new(
            ContractKind::Crps(self.mean.space().clone()), Representation::Gaussian,
            Evaluation::AnalyticGaussianCrps, LawSupport::NormalizedLaw,
            Observation::Real(outcome.clone()), LossValue::Finite(loss),
        ))
    }

    /// Evaluate -ln f(y) directly. Computing f(y) first would underflow to zero
    /// for ordinary tail observations and manufacture a false infinite loss.
    pub fn log_score(&self, outcome: &TargetValue) -> Result<Score, ScoreError> {
        self.mean.same_space(outcome)?;
        let z = finite(
            finite(outcome.raw() - self.mean.raw())? / self.standard_deviation.raw()
        )?;
        let half_square = finite((z * 0.5) * z)?;
        let loss = canonical(
            finite(half_square + det::ln(self.standard_deviation.raw())?)?
                + 0.5 * det::ln(TAU)?
        )?;
        Ok(Score::new(
            ContractKind::Log(DominatingMeasure::lebesgue(self.mean.space().clone())),
            Representation::Gaussian, Evaluation::AnalyticLogDensity, LawSupport::NormalizedLaw,
            Observation::Real(outcome.clone()), LossValue::Finite(loss),
        ))
    }
}
