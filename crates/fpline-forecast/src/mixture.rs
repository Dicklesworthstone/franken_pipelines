use crate::{
    DominatingMeasure, Evaluation, Gaussian, LawSupport, LossValue, PositiveWeight, QuantitySpace,
    Representation, Score, ScoreError, TargetValue,
    numeric::{canonical, nonnegative, normalized_weights},
    score::{ContractKind, Observation},
};
use fpline_core::pairwise_sum;

mod math;

/// One normalized component of a real-valued mixture. A zero-variance component
/// is an explicit atom; it is never passed through a Gaussian density formula.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum MixtureComponent { Gaussian(Gaussian), Atom(TargetValue) }

impl MixtureComponent {
    pub fn quantity_space(&self) -> &QuantitySpace {
        match self {
            Self::Gaussian(law) => law.mean().space(),
            Self::Atom(value) => value.space(),
        }
    }
}

/// A normalized finite mixture of Gaussian laws and point masses in one declared
/// coordinate. Components may repeat: repeated atoms add to the same mass.
///
/// The original order and positive weights are retained. Replaying that order
/// uses deterministic balanced reductions. Construction proves a mathematical
/// normalized law, not forecast registration, timing or source admission.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GaussianMixture {
    components: Vec<MixtureComponent>,
    weights: Vec<PositiveWeight>,
}

impl GaussianMixture {
    /// Bounds the quadratic analytic CRPS calculation, independently of the
    /// larger support bound on the shared mixed dominating measure.
    pub const MAX_COMPONENTS: usize = 128;

    pub fn new(
        components: Vec<MixtureComponent>, weights: Vec<PositiveWeight>,
    ) -> Result<Self, ScoreError> {
        if components.is_empty() || components.len() > Self::MAX_COMPONENTS
            || components.len() != weights.len()
        {
            return Err(ScoreError::Invalid("mixture components and weights need equal bounded nonzero lengths"));
        }
        let space = components[0].quantity_space();
        if components.iter().any(|component| component.quantity_space() != space) {
            return Err(ScoreError::Incompatible("mixture components use different target coordinates"));
        }
        normalized_weights(&weights)?;
        Ok(Self { components, weights })
    }

    pub fn components(&self) -> &[MixtureComponent] { &self.components }
    pub fn weights(&self) -> &[PositiveWeight] { &self.weights }
    pub fn quantity_space(&self) -> &QuantitySpace { self.components[0].quantity_space() }

    /// Analytic CRPS from Gaussian absolute moments, with atoms as zero-scale
    /// components. A nonnegative component-pair decomposition preserves rare
    /// component losses that subtraction of the two whole moments would erase.
    ///
    /// This is binary64 evaluation of a formula, not certified CDF quadrature.
    /// Unrepresentable positive terms or unresolved cancellation refuse.
    pub fn crps(&self, outcome: &TargetValue) -> Result<Score, ScoreError> {
        self.check_outcome(outcome)?;
        let masses = normalized_weights(&self.weights)?;
        let count = self.components.len();
        let mut terms = Vec::with_capacity(count * (count + 1) / 2);
        for (index, component) in self.components.iter().enumerate() {
            terms.push(math::weighted_kernel(
                math::diagonal(component, outcome)?, masses[index], masses[index], false,
            )?);
            for other in index + 1..count {
                terms.push(math::weighted_kernel(
                    math::cross(component, &self.components[other], outcome)?,
                    masses[index], masses[other], true,
                )?);
            }
        }
        let loss = nonnegative(pairwise_sum(&terms)?)?;
        Ok(Score::new(
            ContractKind::Crps(self.quantity_space().clone()), Representation::GaussianMixture,
            Evaluation::AnalyticMixtureCrps, LawSupport::NormalizedLaw,
            Observation::Real(outcome.clone()), LossValue::Finite(loss),
        ))
    }

    /// Proper log loss on an explicitly shared Lebesgue-plus-atoms measure.
    ///
    /// Every atom of this law must be in the declared measure, including atoms
    /// away from this observation. Extra declared atoms are allowed: at one of
    /// them a report with no mass has infinite loss even if a Gaussian density
    /// is positive there. Away from every declared atom, only Gaussian densities
    /// contribute. No density is substituted for a probability mass.
    pub fn log_score(
        &self, outcome: &TargetValue, measure: &DominatingMeasure,
    ) -> Result<Score, ScoreError> {
        self.check_outcome(outcome)?;
        let support = self.measure_support(measure)?;
        let masses = normalized_weights(&self.weights)?;
        let loss = if contains(support, outcome) {
            let mut at = Vec::new();
            let mut away = Vec::new();
            for (component, mass) in self.components.iter().zip(&masses) {
                if matches!(component, MixtureComponent::Atom(atom) if atom == outcome) {
                    at.push(*mass);
                } else {
                    away.push(*mass);
                }
            }
            if at.is_empty() { LossValue::PositiveInfinity }
            else {
                LossValue::Finite(canonical(-math::log_mass(
                    pairwise_sum(&at)?, pairwise_sum(&away)?,
                )?)?)
            }
        } else {
            let mut logs = Vec::new();
            for (index, component) in self.components.iter().enumerate() {
                if let MixtureComponent::Gaussian(law) = component {
                    let others: Vec<_> = masses.iter().enumerate()
                        .filter_map(|(other, mass)| (other != index).then_some(*mass)).collect();
                    let mass_log = math::log_mass(masses[index], pairwise_sum(&others)?)?;
                    let density_score = law.log_score(outcome)?;
                    let LossValue::Finite(density_loss) = density_score.loss() else {
                        return Err(ScoreError::Invalid("a Gaussian density must have a finite log evaluation"));
                    };
                    logs.push(crate::numeric::finite(mass_log - density_loss.get())?);
                }
            }
            if logs.is_empty() { LossValue::PositiveInfinity }
            else { LossValue::Finite(canonical(-math::log_sum(&logs)?)?) }
        };
        Ok(Score::new(
            ContractKind::Log(measure.clone()), Representation::GaussianMixture,
            Evaluation::AnalyticLogDensity, LawSupport::NormalizedLaw,
            Observation::Real(outcome.clone()), loss,
        ))
    }

    /// Validate the complete measure independently of the realized coordinate.
    pub(crate) fn measure_support<'a>(
        &self, measure: &'a DominatingMeasure,
    ) -> Result<&'a [TargetValue], ScoreError> {
        let support = measure.continuous_atom_support(self.quantity_space())?;
        for component in &self.components {
            if let MixtureComponent::Atom(atom) = component && !contains(support, atom) {
                return Err(ScoreError::Incompatible("the declared measure omits a positive mixture atom"));
            }
        }
        Ok(support)
    }

    fn check_outcome(&self, outcome: &TargetValue) -> Result<(), ScoreError> {
        if self.quantity_space() == outcome.space() { Ok(()) }
        else { Err(ScoreError::Incompatible("mixture outcome uses a different target coordinate")) }
    }
}

fn contains(support: &[TargetValue], value: &TargetValue) -> bool {
    support.binary_search_by(|atom| atom.raw().total_cmp(&value.raw())).is_ok()
}
