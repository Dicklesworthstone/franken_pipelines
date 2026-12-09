use crate::{
    EventSpace, PositiveWeight, Probability, QuantitySpace, ScoreError, TargetValue,
    numeric::MAX_POINTS, values::label,
};
use fpline_core::CanonicalF64;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ScoreRule { Crps, Winkler, FiniteQuantile, Brier, Log }

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ElicitedObject {
    FullDistribution,
    CentralInterval,
    FiniteQuantiles,
    BinaryProbability,
    DensityOnDeclaredMeasure,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Representation {
    Gaussian, GaussianMixture, FiniteDiscrete, CdfGrid, Interval, Quantiles, Probability, Density,
}

impl Representation {
    pub const fn schema_name(self) -> &'static str {
        match self {
            Self::Gaussian | Self::GaussianMixture | Self::FiniteDiscrete => "cdf_closed_form",
            Self::CdfGrid => "cdf_grid",
            Self::Interval => "interval",
            Self::Quantiles => "quantiles",
            Self::Probability => "probability",
            Self::Density => "density",
        }
    }
}

/// Identifies the calculation, not a claim that floating-point results are exact
/// real arithmetic or a certified numerical quadrature.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Evaluation {
    AnalyticGaussianCrps,
    AnalyticMixtureCrps,
    FiniteCdfIntegral,
    CertifiedCubicCdfQuadrature,
    WinklerFormula,
    WeightedPinball,
    BrierFormula,
    AnalyticLogDensity,
    EvaluatedLogDensity,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LawSupport {
    /// The input type defines a normalized Gaussian, mixture, finite or Bernoulli law.
    NormalizedLaw,
    /// Interval endpoints or a finite quantile set do not specify the full law.
    PartialSummary,
    /// A caller supplied f(y); normalization and evaluation have not been proved.
    EvaluatedDensityOnly,
}

/// No NaN sentinel and no untyped infinity escapes through the score boundary.
/// Log losses can be negative for densities above one on the declared measure.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LossValue { Finite(CanonicalF64), PositiveInfinity }

impl LossValue {
    pub const fn finite(self) -> Option<CanonicalF64> {
        match self { Self::Finite(value) => Some(value), Self::PositiveInfinity => None }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
enum MeasureKind {
    Lebesgue(QuantitySpace),
    LebesgueWithAtoms { space: QuantitySpace, atoms: Vec<TargetValue> },
    QuantityCounting(QuantitySpace),
    BinaryCounting(EventSpace),
    Named { sample_space: String, measure: String },
}

/// The sample space and dominating measure are part of the scoring contract.
/// A named measure is a caller declaration, not an admission or normalization proof.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DominatingMeasure(MeasureKind);

impl DominatingMeasure {
    pub fn lebesgue(space: QuantitySpace) -> Self { Self(MeasureKind::Lebesgue(space)) }
    /// Lebesgue measure plus one unit Dirac measure at each declared coordinate.
    ///
    /// Declare the same union of possible atoms for every report in a comparison.
    /// At an atom the density is its probability mass, never a sum of mass and
    /// continuous density. Empty support is exactly the Lebesgue measure.
    pub fn lebesgue_with_atoms(
        space: QuantitySpace, atoms: Vec<TargetValue>,
    ) -> Result<Self, ScoreError> {
        if atoms.len() > MAX_POINTS {
            return Err(ScoreError::Invalid("mixed measure has too many atoms"));
        }
        if atoms.iter().any(|atom| atom.space() != &space) {
            return Err(ScoreError::Incompatible("mixed measure atoms use different coordinates"));
        }
        if atoms.windows(2).any(|pair| pair[0].raw() >= pair[1].raw()) {
            return Err(ScoreError::Invalid("mixed measure atoms must be strictly increasing"));
        }
        if atoms.is_empty() { Ok(Self::lebesgue(space)) }
        else { Ok(Self(MeasureKind::LebesgueWithAtoms { space, atoms })) }
    }
    pub fn quantity_counting(space: QuantitySpace) -> Self {
        Self(MeasureKind::QuantityCounting(space))
    }
    pub fn binary_counting(event: EventSpace) -> Self { Self(MeasureKind::BinaryCounting(event)) }
    pub fn named(sample_space: &str, measure: &str) -> Result<Self, ScoreError> {
        label(sample_space)?;
        label(measure)?;
        Ok(Self(MeasureKind::Named {
            sample_space: sample_space.into(), measure: measure.into(),
        }))
    }
    pub fn sample_space(&self) -> &str {
        match &self.0 {
            MeasureKind::Lebesgue(space) | MeasureKind::QuantityCounting(space)
                | MeasureKind::LebesgueWithAtoms { space, .. } => space.quantity(),
            MeasureKind::BinaryCounting(event) => event.id(),
            MeasureKind::Named { sample_space, .. } => sample_space,
        }
    }
    pub fn measure_name(&self) -> &str {
        match &self.0 {
            MeasureKind::Lebesgue(_) => "lebesgue",
            MeasureKind::LebesgueWithAtoms { .. } => "lebesgue-plus-unit-atoms",
            MeasureKind::QuantityCounting(_) | MeasureKind::BinaryCounting(_) => "counting",
            MeasureKind::Named { measure, .. } => measure,
        }
    }
    pub(crate) fn is_counting(&self) -> bool {
        matches!(&self.0, MeasureKind::QuantityCounting(_) | MeasureKind::BinaryCounting(_))
    }
    pub fn quantity_space(&self) -> Option<&QuantitySpace> {
        match &self.0 {
            MeasureKind::Lebesgue(space) | MeasureKind::QuantityCounting(space)
                | MeasureKind::LebesgueWithAtoms { space, .. } => Some(space),
            _ => None,
        }
    }
    /// Exact atom coordinates are part of equality, not just the display name.
    pub fn atom_support(&self) -> Option<&[TargetValue]> {
        match &self.0 {
            MeasureKind::LebesgueWithAtoms { atoms, .. } => Some(atoms),
            _ => None,
        }
    }
    pub(crate) fn continuous_atom_support(
        &self, expected: &QuantitySpace,
    ) -> Result<&[TargetValue], ScoreError> {
        match &self.0 {
            MeasureKind::Lebesgue(space) if space == expected => Ok(&[]),
            MeasureKind::LebesgueWithAtoms { space, atoms } if space == expected => Ok(atoms),
            _ => Err(ScoreError::Incompatible("mixture log scoring needs its declared continuous coordinate and atoms")),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ScoreUnits { Target(QuantitySpace), Dimensionless, Nats(DominatingMeasure) }

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum ContractKind {
    Crps(QuantitySpace),
    Winkler { space: QuantitySpace, alpha: Probability },
    Quantiles { space: QuantitySpace, levels: Vec<Probability>, weights: Vec<PositiveWeight> },
    Brier(EventSpace),
    Log(DominatingMeasure),
}

/// Immutable comparison metadata derived from the validated report type. There
/// is no public constructor that can relabel a quantile loss as CRPS.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ScoreContract(pub(crate) ContractKind);

impl ScoreContract {
    pub fn rule(&self) -> ScoreRule {
        match &self.0 {
            ContractKind::Crps(_) => ScoreRule::Crps,
            ContractKind::Winkler { .. } => ScoreRule::Winkler,
            ContractKind::Quantiles { .. } => ScoreRule::FiniteQuantile,
            ContractKind::Brier(_) => ScoreRule::Brier,
            ContractKind::Log(_) => ScoreRule::Log,
        }
    }
    pub fn elicited_object(&self) -> ElicitedObject {
        match &self.0 {
            ContractKind::Crps(_) => ElicitedObject::FullDistribution,
            ContractKind::Winkler { .. } => ElicitedObject::CentralInterval,
            ContractKind::Quantiles { .. } => ElicitedObject::FiniteQuantiles,
            ContractKind::Brier(_) => ElicitedObject::BinaryProbability,
            ContractKind::Log(_) => ElicitedObject::DensityOnDeclaredMeasure,
        }
    }
    pub fn units(&self) -> ScoreUnits {
        match &self.0 {
            ContractKind::Crps(space) | ContractKind::Winkler { space, .. }
                | ContractKind::Quantiles { space, .. } => ScoreUnits::Target(space.clone()),
            ContractKind::Brier(_) => ScoreUnits::Dimensionless,
            ContractKind::Log(measure) => ScoreUnits::Nats(measure.clone()),
        }
    }
    pub fn quantile_levels(&self) -> Option<&[Probability]> {
        match &self.0 { ContractKind::Quantiles { levels, .. } => Some(levels), _ => None }
    }
    pub fn quantile_weights(&self) -> Option<&[PositiveWeight]> {
        match &self.0 { ContractKind::Quantiles { weights, .. } => Some(weights), _ => None }
    }
    pub fn interval_alpha(&self) -> Option<Probability> {
        match &self.0 { ContractKind::Winkler { alpha, .. } => Some(*alpha), _ => None }
    }
    pub fn ensure_same_rule(&self, other: &Self) -> Result<(), ScoreError> {
        if self == other { Ok(()) }
        else { Err(ScoreError::Incompatible("scoring rules, coordinates, levels, weights or measures differ")) }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Observation { Real(TargetValue), Binary(bool), Named(String) }

/// An unqualified calculation result. Lower losses are better under the same
/// proper rule. This value supplies no ledger eligibility, statistical ranking,
/// tolerance decision, author authorization or prospective-skill evidence.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Score {
    contract: ScoreContract,
    representation: Representation,
    evaluation: Evaluation,
    law_support: LawSupport,
    observation: Observation,
    loss: LossValue,
}

impl Score {
    pub(crate) fn new(
        contract: ContractKind,
        representation: Representation,
        evaluation: Evaluation,
        law_support: LawSupport,
        observation: Observation,
        loss: LossValue,
    ) -> Self {
        Self { contract: ScoreContract(contract), representation, evaluation, law_support, observation, loss }
    }
    pub fn contract(&self) -> &ScoreContract { &self.contract }
    pub const fn representation(&self) -> Representation { self.representation }
    pub const fn evaluation(&self) -> Evaluation { self.evaluation }
    pub const fn law_support(&self) -> LawSupport { self.law_support }
    pub const fn loss(&self) -> LossValue { self.loss }

    /// Structural pairing only. No numerical threshold comparison or tolerance
    /// decision is performed; the eventual ledger must authenticate the question.
    pub fn ensure_compatible_with(&self, other: &Self) -> Result<(), ScoreError> {
        self.contract.ensure_same_rule(&other.contract)?;
        if self.observation == other.observation { Ok(()) }
        else { Err(ScoreError::Incompatible("scores concern different observations")) }
    }

    /// Guard the representation prerequisite for a full-law score. This does not
    /// establish source, timing, calibration or registration eligibility.
    pub fn require_full_law(&self) -> Result<(), ScoreError> {
        if self.law_support == LawSupport::NormalizedLaw
            && matches!(self.contract.rule(), ScoreRule::Crps | ScoreRule::Log)
        {
            Ok(())
        } else { Err(ScoreError::FullLawUnsupported) }
    }
}
