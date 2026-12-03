use crate::{
    DominatingMeasure, Evaluation, EventSpace, LawSupport, LossValue, Probability, Representation,
    Score, ScoreError, TargetValue,
    numeric::{canonical, finite, nonnegative, positive_product},
    score::{ContractKind, Observation},
    values::label,
};
use fpline_core::{CanonicalF64, det};

/// Equal-tailed central-interval report at coverage 1-alpha. Tied endpoints are
/// admissible; strict elicitation requires unique population quantiles.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CentralInterval { lower: TargetValue, upper: TargetValue, alpha: Probability }

/// A separate diagnostic type with no conversion to a proper Score.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CoverageDiagnostic { covered: bool, alpha: Probability }

impl CoverageDiagnostic {
    pub const fn covered(self) -> bool { self.covered }
    pub const fn alpha(self) -> Probability { self.alpha }
}

impl CentralInterval {
    pub fn new(lower: TargetValue, upper: TargetValue, alpha: Probability) -> Result<Self, ScoreError> {
        lower.same_space(&upper)?;
        alpha.interior()?;
        if lower.raw() > upper.raw() {
            return Err(ScoreError::Invalid("interval endpoints are crossed"));
        }
        finite(upper.raw() - lower.raw())?;
        Ok(Self { lower, upper, alpha })
    }
    pub fn lower(&self) -> &TargetValue { &self.lower }
    pub fn upper(&self) -> &TargetValue { &self.upper }
    pub const fn alpha(&self) -> Probability { self.alpha }

    pub fn winkler(&self, outcome: &TargetValue) -> Result<Score, ScoreError> {
        self.lower.same_space(outcome)?;
        let width = finite(self.upper.raw() - self.lower.raw())?;
        let miss = if outcome.raw() < self.lower.raw() {
            finite(self.lower.raw() - outcome.raw())?
        } else if outcome.raw() > self.upper.raw() {
            finite(outcome.raw() - self.upper.raw())?
        } else { 0.0 };
        // Dividing the miss first avoids overflowing 2/alpha when the actual
        // miss penalty is representable (or zero for an in-interval outcome).
        let penalty = finite(finite(miss / self.alpha.raw())? * 2.0)?;
        let loss = nonnegative(finite(width + penalty)?)?;
        Ok(Score::new(
            ContractKind::Winkler { space: self.lower.space().clone(), alpha: self.alpha },
            Representation::Interval, Evaluation::WinklerFormula, LawSupport::PartialSummary,
            Observation::Real(outcome.clone()), LossValue::Finite(loss),
        ))
    }

    pub fn coverage(&self, outcome: &TargetValue) -> Result<CoverageDiagnostic, ScoreError> {
        self.lower.same_space(outcome)?;
        Ok(CoverageDiagnostic {
            covered: self.lower.raw() <= outcome.raw() && outcome.raw() <= self.upper.raw(),
            alpha: self.alpha,
        })
    }
}

/// Normalized binary law. The event identity distinguishes p(event) from the
/// probability of another event, even when their numeric values happen to match.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Bernoulli { event: EventSpace, probability: Probability }

impl Bernoulli {
    pub fn new(event: EventSpace, probability: Probability) -> Self { Self { event, probability } }
    pub fn event(&self) -> &EventSpace { &self.event }
    pub const fn probability(&self) -> Probability { self.probability }

    pub fn brier(&self, occurred: bool) -> Result<Score, ScoreError> {
        let error = (self.probability.raw() - if occurred { 1.0 } else { 0.0 }).abs();
        let loss = nonnegative(positive_product(error, error)?)?;
        Ok(Score::new(
            ContractKind::Brier(self.event.clone()), Representation::Probability,
            Evaluation::BrierFormula, LawSupport::NormalizedLaw, Observation::Binary(occurred),
            LossValue::Finite(loss),
        ))
    }

    pub fn log_score(&self, occurred: bool) -> Result<Score, ScoreError> {
        let p = self.probability.raw();
        let loss = if (occurred && p == 0.0) || (!occurred && p == 1.0) {
            LossValue::PositiveInfinity
        } else {
            // log1p preserves a small positive loss when 1-p rounds to 1.
            LossValue::Finite(canonical(if occurred { -det::ln(p)? } else { -det::ln_1p(-p)? })?)
        };
        Ok(Score::new(
            ContractKind::Log(DominatingMeasure::binary_counting(self.event.clone())),
            Representation::Probability, Evaluation::AnalyticLogDensity, LawSupport::NormalizedLaw,
            Observation::Binary(occurred), loss,
        ))
    }
}

/// An already evaluated density/mass f(y) supplied by a caller. Unlike Gaussian,
/// DiscreteDistribution and Bernoulli, this type cannot establish a normalized
/// law or that evaluation was correct. The sample space, measure and observation
/// identity are retained, and require_full_law always refuses.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EvaluatedDensity {
    value: CanonicalF64,
    measure: DominatingMeasure,
    observation_id: String,
}

impl EvaluatedDensity {
    pub fn new(
        value: CanonicalF64, measure: DominatingMeasure, observation_id: &str,
    ) -> Result<Self, ScoreError> {
        if value.get() < 0.0 { return Err(ScoreError::Invalid("density must be nonnegative")); }
        if measure.is_counting() && value.get() > 1.0 {
            return Err(ScoreError::Invalid("mass on a counting measure cannot exceed one"));
        }
        label(observation_id)?;
        Ok(Self { value, measure, observation_id: observation_id.into() })
    }
    pub const fn value(&self) -> CanonicalF64 { self.value }
    pub fn measure(&self) -> &DominatingMeasure { &self.measure }
    pub fn observation_id(&self) -> &str { &self.observation_id }

    pub fn log_score(&self) -> Result<Score, ScoreError> {
        let loss = if self.value.get() == 0.0 { LossValue::PositiveInfinity }
            else { LossValue::Finite(canonical(-det::ln(self.value.get())?)?) };
        Ok(Score::new(
            ContractKind::Log(self.measure.clone()), Representation::Density,
            Evaluation::EvaluatedLogDensity, LawSupport::EvaluatedDensityOnly,
            Observation::Named(self.observation_id.clone()), loss,
        ))
    }
}
