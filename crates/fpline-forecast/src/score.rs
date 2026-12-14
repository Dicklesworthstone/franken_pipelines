use crate::{
    Bernoulli, EventSpace, PositiveWeight, Probability, QuantitySpace, ScoreError, TargetValue,
    numeric::{MAX_POINTS, canonical, finite, nonnegative},
    values::label,
};
use fpline_core::{CanonicalF64, pairwise_sum};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ScoreRule { Crps, Winkler, FiniteQuantile, Brier, Log }

impl ScoreRule {
    /// Stable spelling used in canonical schedules and wire replies.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Crps => "crps",
            Self::Winkler => "winkler",
            Self::FiniteQuantile => "finite_quantile",
            Self::Brier => "brier",
            Self::Log => "log",
        }
    }
}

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
/// real arithmetic or a certified numerical quadrature (except `CertifiedCdfGridCrps`,
/// which carries a [`QuadratureCertificate`] with an explicit error bound).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Evaluation {
    AnalyticGaussianCrps,
    AnalyticMixtureCrps,
    FiniteCdfIntegral,
    CertifiedCdfGridCrps,
    CertifiedCubicCdfQuadrature,
    WinklerFormula,
    WeightedPinball,
    BrierFormula,
    AnalyticLogDensity,
    EvaluatedLogDensity,
}

/// Registered numerical integration certificate required by R5 AM-43 (`BD-039` AC2)
/// for any `cdf_grid` CRPS computation.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct QuadratureCertificate {
    rule_id: String,
    tail_treatment: String,
    tolerance_id: String,
    node_count: usize,
    error_bound: CanonicalF64,
}

impl QuadratureCertificate {
    /// Construct a validated numerical quadrature certificate.
    pub fn new(
        rule_id: &str,
        tail_treatment: &str,
        tolerance_id: &str,
        node_count: usize,
        error_bound: CanonicalF64,
    ) -> Result<Self, ScoreError> {
        label(rule_id)?;
        label(tail_treatment)?;
        label(tolerance_id)?;
        if !(2..=MAX_POINTS).contains(&node_count) {
            return Err(ScoreError::Invalid("quadrature certificate node_count out of bounds"));
        }
        if error_bound.get() < 0.0 {
            return Err(ScoreError::Invalid("quadrature certificate error_bound must be non-negative"));
        }
        Ok(Self {
            rule_id: rule_id.to_owned(),
            tail_treatment: tail_treatment.to_owned(),
            tolerance_id: tolerance_id.to_owned(),
            node_count,
            error_bound,
        })
    }
    pub fn rule_id(&self) -> &str { &self.rule_id }
    pub fn tail_treatment(&self) -> &str { &self.tail_treatment }
    pub fn tolerance_id(&self) -> &str { &self.tolerance_id }
    pub const fn node_count(&self) -> usize { self.node_count }
    pub const fn error_bound(&self) -> CanonicalF64 { self.error_bound }
}

/// Monotone CDF evaluated on strictly increasing grid nodes in one declared coordinate,
/// optionally paired with a registered [`QuadratureCertificate`] (`cdf_grid`, `BD-039` AC2).
///
/// Uncertified grids (`certificate: None`) refuse CRPS scoring with `FPLINE-REF-617`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CdfGrid {
    space: QuantitySpace,
    nodes: Vec<TargetValue>,
    cdf: Vec<Probability>,
    certificate: Option<QuadratureCertificate>,
}

impl CdfGrid {
    pub fn new(
        space: QuantitySpace,
        nodes: Vec<TargetValue>,
        cdf: Vec<Probability>,
        certificate: Option<QuadratureCertificate>,
    ) -> Result<Self, ScoreError> {
        if nodes.len() < 2 || nodes.len() > MAX_POINTS || nodes.len() != cdf.len() {
            return Err(ScoreError::Invalid("cdf_grid requires 2..=MAX_POINTS equal-length nodes and cdf"));
        }
        if nodes.iter().any(|n| n.space() != &space) {
            return Err(ScoreError::Incompatible("cdf_grid nodes use different target coordinates"));
        }
        if nodes.windows(2).any(|p| p[0].raw() >= p[1].raw()) {
            return Err(ScoreError::Invalid("cdf_grid nodes must be strictly increasing"));
        }
        if cdf.windows(2).any(|p| p[0].raw() > p[1].raw()) {
            return Err(ScoreError::Invalid("cdf_grid cdf values must be non-decreasing"));
        }
        if let Some(ref cert) = certificate
            && cert.node_count() != nodes.len()
        {
            return Err(ScoreError::Invalid("quadrature certificate node_count does not match grid length"));
        }
        Ok(Self { space, nodes, cdf, certificate })
    }

    pub fn space(&self) -> &QuantitySpace { &self.space }
    pub fn nodes(&self) -> &[TargetValue] { &self.nodes }
    pub fn cdf(&self) -> &[Probability] { &self.cdf }
    pub fn certificate(&self) -> Option<&QuadratureCertificate> { self.certificate.as_ref() }

    /// Compute certified trapezoid numerical CRPS on `[x_0, x_{K-1}]` with exact splitting at `y`.
    ///
    /// Out-of-bracket outcomes are accepted only when the corresponding endpoint has zero residual
    /// tail mass (`cdf[0] == 0.0` for `y < x_0`, `cdf[K-1] == 1.0` for `y > x_{K-1}`); nonzero
    /// unmodeled tail mass refuses `FPLINE-REF-617` (`ImproperScoringRule`).
    /// Refuses `FPLINE-REF-617` if no [`QuadratureCertificate`] is attached.
    pub fn crps(&self, outcome: &TargetValue) -> Result<Score, ScoreError> {
        if outcome.space() != &self.space {
            return Err(ScoreError::Incompatible("cdf_grid outcome uses a different target coordinate"));
        }
        let Some(cert) = self.certificate.clone() else {
            return Err(ScoreError::Invalid("uncertified numerical CRPS requires a registered QuadratureCertificate"));
        };
        let y = outcome.raw();
        let mut areas = Vec::with_capacity(self.nodes.len() + 2);
        let first_x = self.nodes[0].raw();
        let last_x = self.nodes[self.nodes.len() - 1].raw();
        if y < first_x {
            if self.cdf[0].raw() > 0.0 {
                return Err(ScoreError::Invalid("cdf_grid outcome lies below bracket with nonzero left tail mass"));
            }
            areas.push(finite(first_x - y)?);
        }
        for i in 0..self.nodes.len() - 1 {
            let x0 = self.nodes[i].raw();
            let x1 = self.nodes[i + 1].raw();
            let f0 = self.cdf[i].raw();
            let f1 = self.cdf[i + 1].raw();
            if y > x0 && y < x1 {
                let t = finite((y - x0) / finite(x1 - x0)?)?;
                let fy = finite(f0 + t * finite(f1 - f0)?)?.clamp(f0, f1);
                let left_dx = finite(y - x0)?;
                let right_dx = finite(x1 - y)?;
                areas.push(finite(0.5 * left_dx * finite(f0 * f0 + fy * fy)?)?);
                let g_y = finite(fy - 1.0)?;
                let g_1 = finite(f1 - 1.0)?;
                areas.push(finite(0.5 * right_dx * finite(g_y * g_y + g_1 * g_1)?)?);
            } else {
                let dx = finite(x1 - x0)?;
                let shift = if x0 >= y { 1.0 } else { 0.0 };
                let e0 = finite(f0 - shift)?;
                let e1 = finite(f1 - shift)?;
                areas.push(finite(0.5 * dx * finite(e0 * e0 + e1 * e1)?)?);
            }
        }
        if y > last_x {
            if self.cdf[self.cdf.len() - 1].raw() < 1.0 {
                return Err(ScoreError::Invalid("cdf_grid outcome lies above bracket with nonzero right tail mass"));
            }
            areas.push(finite(y - last_x)?);
        }
        let loss = nonnegative(pairwise_sum(&areas)?)?;
        Ok(Score::with_certificate(
            ContractKind::Crps(self.space.clone()),
            Representation::CdfGrid,
            Evaluation::CertifiedCdfGridCrps,
            LawSupport::NormalizedLaw,
            Observation::Real(outcome.clone()),
            LossValue::Finite(loss),
            cert,
        ))
    }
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
    certificate: Option<QuadratureCertificate>,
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
        Self {
            contract: ScoreContract(contract),
            representation,
            evaluation,
            law_support,
            observation,
            loss,
            certificate: None,
        }
    }
    pub(crate) fn with_certificate(
        contract: ContractKind,
        representation: Representation,
        evaluation: Evaluation,
        law_support: LawSupport,
        observation: Observation,
        loss: LossValue,
        certificate: QuadratureCertificate,
    ) -> Self {
        Self {
            contract: ScoreContract(contract),
            representation,
            evaluation,
            law_support,
            observation,
            loss,
            certificate: Some(certificate),
        }
    }
    /// Construct a certified numerical CRPS [`Score`] from an audited loss and registered certificate.
    pub fn certified_numerical_crps(
        observation: TargetValue,
        loss: CanonicalF64,
        certificate: QuadratureCertificate,
    ) -> Result<Self, ScoreError> {
        let nonneg = nonnegative(loss.get())?;
        Ok(Self::with_certificate(
            ContractKind::Crps(observation.space().clone()),
            Representation::CdfGrid,
            Evaluation::CertifiedCdfGridCrps,
            LawSupport::NormalizedLaw,
            Observation::Real(observation),
            LossValue::Finite(nonneg),
            certificate,
        ))
    }
    pub fn contract(&self) -> &ScoreContract { &self.contract }
    pub const fn representation(&self) -> Representation { self.representation }
    pub const fn evaluation(&self) -> Evaluation { self.evaluation }
    pub const fn law_support(&self) -> LawSupport { self.law_support }
    pub const fn loss(&self) -> LossValue { self.loss }
    pub fn certificate(&self) -> Option<&QuadratureCertificate> { self.certificate.as_ref() }
    pub fn error_bound(&self) -> Option<CanonicalF64> {
        self.certificate.as_ref().map(QuadratureCertificate::error_bound)
    }

    /// Structural pairing only. No numerical threshold comparison or tolerance
    /// decision is performed; use [`contrast_scores`] to propagate certified error bounds.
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

/// Decision invariant across the joint certified numerical error box (`BD-039` AC2).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ContrastDecision {
    CandidateBetter,
    ReferenceBetter,
    Withheld { reason: &'static str },
}

/// Result of propagating certified numerical error bounds into a `reference - candidate` contrast.
/// Positive `nominal_lead` means `candidate` has strictly lower (better) loss than `reference`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ScoreContrast {
    pub nominal_lead: Option<CanonicalF64>,
    pub combined_error: CanonicalF64,
    pub lower_gap: Option<CanonicalF64>,
    pub upper_gap: Option<CanonicalF64>,
    pub threshold: CanonicalF64,
    pub decision: ContrastDecision,
}

/// Sound outward-rounded binary64 interval arithmetic helpers (`W16-FC-3`).
/// Every finite IEEE-754 RN result lies strictly within 1 ULP of the exact real result,
/// so `next_down()` / `next_up()` on non-exact operands guarantees `[lo, hi]` encloses
/// the exact real contrast interval.
fn add_down(a: f64, b: f64) -> Result<f64, ScoreError> {
    if a == 0.0 {
        finite(b)
    } else if b == 0.0 {
        finite(a)
    } else if a == -b {
        Ok(0.0)
    } else {
        finite(finite(a + b)?.next_down())
    }
}

fn add_up(a: f64, b: f64) -> Result<f64, ScoreError> {
    if a == 0.0 {
        finite(b)
    } else if b == 0.0 {
        finite(a)
    } else if a == -b {
        Ok(0.0)
    } else {
        finite(finite(a + b)?.next_up())
    }
}

fn sub_down(a: f64, b: f64) -> Result<f64, ScoreError> {
    add_down(a, -b)
}

fn div_down(a: f64, denom: f64) -> Result<f64, ScoreError> {
    if a == 0.0 || denom == 1.0 {
        finite(a)
    } else {
        finite(finite(a / denom)?.next_down())
    }
}

fn div_up(a: f64, denom: f64) -> Result<f64, ScoreError> {
    if a == 0.0 || denom == 1.0 {
        finite(a)
    } else {
        finite(finite(a / denom)?.next_up())
    }
}

fn decide_from_interval(
    nominal_lead: f64,
    lead_lo: f64,
    lead_hi: f64,
    combined_err_hi: f64,
    threshold: CanonicalF64,
) -> Result<ScoreContrast, ScoreError> {
    let thresh = threshold.get();
    if thresh < 0.0 {
        return Err(ScoreError::Invalid("contrast threshold must be non-negative"));
    }
    let err = finite(combined_err_hi)?;
    if err < 0.0 {
        return Err(ScoreError::Invalid("combined numerical error must be non-negative"));
    }
    let nom = canonical(nominal_lead)?;
    let lo = canonical(sub_down(lead_lo, err)?)?;
    let hi = canonical(add_up(lead_hi, err)?)?;
    let decision = if lo.get() > thresh {
        ContrastDecision::CandidateBetter
    } else if hi.get() < -thresh {
        ContrastDecision::ReferenceBetter
    } else {
        ContrastDecision::Withheld {
            reason: "joint_error_box_spans_threshold",
        }
    };
    Ok(ScoreContrast {
        nominal_lead: Some(nom),
        combined_error: canonical(err)?,
        lower_gap: Some(lo),
        upper_gap: Some(hi),
        threshold,
        decision,
    })
}

/// Compare two compatible scores (`reference - candidate`) against non-negative `threshold`,
/// propagating both certified numerical error bounds across the outward-rounded joint box
/// (`BD-039` AC2).
///
/// If `[lead_lo - (err_cand + err_ref)_hi, lead_hi + (err_cand + err_ref)_hi]` does not
/// lie strictly beyond `±threshold`, the decision is [`ContrastDecision::Withheld`].
pub fn contrast_scores(
    candidate: &Score,
    reference: &Score,
    threshold: CanonicalF64,
) -> Result<ScoreContrast, ScoreError> {
    candidate.ensure_compatible_with(reference)?;
    if threshold.get() < 0.0 {
        return Err(ScoreError::Invalid("contrast threshold must be non-negative"));
    }
    let c_err = candidate.error_bound().map_or(0.0, CanonicalF64::get);
    let r_err = reference.error_bound().map_or(0.0, CanonicalF64::get);
    let combined_hi = add_up(c_err, r_err)?;
    match (candidate.loss(), reference.loss()) {
        (LossValue::Finite(cl), LossValue::Finite(rl)) => {
            let nom = finite(rl.get() - cl.get())?;
            let lead_lo = sub_down(rl.get(), cl.get())?;
            let lead_hi = add_up(rl.get(), -cl.get())?;
            decide_from_interval(nom, lead_lo, lead_hi, combined_hi, threshold)
        }
        (LossValue::Finite(_), LossValue::PositiveInfinity) => Ok(ScoreContrast {
            nominal_lead: None,
            combined_error: canonical(combined_hi)?,
            lower_gap: None,
            upper_gap: None,
            threshold,
            decision: ContrastDecision::CandidateBetter,
        }),
        (LossValue::PositiveInfinity, LossValue::Finite(_)) => Ok(ScoreContrast {
            nominal_lead: None,
            combined_error: canonical(combined_hi)?,
            lower_gap: None,
            upper_gap: None,
            threshold,
            decision: ContrastDecision::ReferenceBetter,
        }),
        (LossValue::PositiveInfinity, LossValue::PositiveInfinity) => Ok(ScoreContrast {
            nominal_lead: None,
            combined_error: canonical(combined_hi)?,
            lower_gap: None,
            upper_gap: None,
            threshold,
            decision: ContrastDecision::Withheld {
                reason: "both_losses_infinite",
            },
        }),
    }
}

pub(crate) fn count_to_f64(n: usize) -> Result<f64, ScoreError> {
    let raw = u64::try_from(n).map_err(|_| ScoreError::Invalid("count exceeds u64 range"))?;
    if raw > (1u64 << 53) {
        return Err(ScoreError::Invalid("count exceeds exact IEEE-754 integer precision"));
    }
    let hi = u32::try_from(raw >> 32).map_err(|_| ScoreError::Invalid("count overflow"))?;
    let lo = u32::try_from(raw & u64::from(u32::MAX)).map_err(|_| ScoreError::Invalid("count overflow"))?;
    finite(f64::from(hi) * 4_294_967_296.0 + f64::from(lo))
}

/// Compare mean paired losses over a common non-empty schedule with outward-rounded mean error bounds.
pub fn contrast_mean_losses(
    candidate: &[Score],
    reference: &[Score],
    threshold: CanonicalF64,
) -> Result<ScoreContrast, ScoreError> {
    if candidate.is_empty() || candidate.len() != reference.len() {
        return Err(ScoreError::Invalid("paired contrast requires non-empty equal-length slices"));
    }
    let n = count_to_f64(candidate.len())?;
    let first_contract = candidate[0].contract();
    let mut diffs = Vec::with_capacity(candidate.len());
    let mut sum_lo = 0.0;
    let mut sum_hi = 0.0;
    let mut err_sum_hi = 0.0;
    for (c, r) in candidate.iter().zip(reference.iter()) {
        c.contract().ensure_same_rule(first_contract)?;
        c.ensure_compatible_with(r)?;
        let (LossValue::Finite(cl), LossValue::Finite(rl)) = (c.loss(), r.loss()) else {
            return Err(ScoreError::Invalid("mean paired contrast requires finite per-observation losses"));
        };
        diffs.push(finite(rl.get() - cl.get())?);
        sum_lo = add_down(sum_lo, sub_down(rl.get(), cl.get())?)?;
        sum_hi = add_up(sum_hi, add_up(rl.get(), -cl.get())?)?;
        let ce = c.error_bound().map_or(0.0, CanonicalF64::get);
        let re = r.error_bound().map_or(0.0, CanonicalF64::get);
        err_sum_hi = add_up(err_sum_hi, add_up(ce, re)?)?;
    }
    let mean_lead = finite(pairwise_sum(&diffs)? / n)?;
    let lead_lo = div_down(sum_lo, n)?;
    let lead_hi = div_up(sum_hi, n)?;
    let mean_err_hi = div_up(err_sum_hi, n)?;
    decide_from_interval(mean_lead, lead_lo, lead_hi, mean_err_hi, threshold)
}

/// Skill summary `SS = 1 - S_bar_cand / S_bar_ref` over a frozen common eligible schedule.
/// When `S_bar_ref <= 0` (e.g. zero baseline loss or negative continuous log loss), raw mean
/// losses are returned and `skill` is `None` (`BD-039`).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SkillSummary {
    pub count: usize,
    pub candidate_mean_loss: CanonicalF64,
    pub reference_mean_loss: CanonicalF64,
    pub skill: Option<CanonicalF64>,
}

/// Compute proper skill score against a paired reference (e.g. `N-CLIM` or `N-PERSIST`).
pub fn skill_score(candidate: &[Score], reference: &[Score]) -> Result<SkillSummary, ScoreError> {
    if candidate.is_empty() || candidate.len() != reference.len() {
        return Err(ScoreError::Invalid("skill requires non-empty equal-length paired slices"));
    }
    let n = count_to_f64(candidate.len())?;
    let first_contract = candidate[0].contract();
    let mut c_vals = Vec::with_capacity(candidate.len());
    let mut r_vals = Vec::with_capacity(reference.len());
    for (c, r) in candidate.iter().zip(reference.iter()) {
        c.contract().ensure_same_rule(first_contract)?;
        c.ensure_compatible_with(r)?;
        let (LossValue::Finite(cl), LossValue::Finite(rl)) = (c.loss(), r.loss()) else {
            return Err(ScoreError::Invalid("skill summary requires finite losses"));
        };
        c_vals.push(cl.get());
        r_vals.push(rl.get());
    }
    let c_mean = canonical(finite(pairwise_sum(&c_vals)? / n)?)?;
    let r_mean = canonical(finite(pairwise_sum(&r_vals)? / n)?)?;
    let skill = if r_mean.get() <= 0.0 {
        None
    } else {
        Some(canonical(finite(1.0 - finite(c_mean.get() / r_mean.get())?)?)?)
    };
    Ok(SkillSummary {
        count: candidate.len(),
        candidate_mean_loss: c_mean,
        reference_mean_loss: r_mean,
        skill,
    })
}

/// Construct the empirical binary climatology baseline `N-CLIM` from a non-empty historical series.
pub fn empirical_climatology(event: EventSpace, history: &[bool]) -> Result<Bernoulli, ScoreError> {
    if history.is_empty() {
        return Err(ScoreError::Invalid("N-CLIM climatology requires non-empty history"));
    }
    let positives = count_to_f64(history.iter().filter(|&&o| o).count())?;
    let total = count_to_f64(history.len())?;
    let rate = canonical(finite(positives / total)?)?;
    Ok(Bernoulli::new(event, Probability::new(rate)?))
}

/// Scorer-gate refusal summary catching `E-REFUSE` (always-refuse) arms (`BD-039` AC3).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RefusalGateReport {
    pub eligible: usize,
    pub scored: usize,
    pub refused: usize,
    pub refusal_share: CanonicalF64,
    pub passed: bool,
}

/// Evaluate refusal-rate discipline on a common eligible schedule (`E-REFUSE` control).
/// Fails (`passed == false`) when `scored == 0` or `refused / eligible > max_refusal_share`.
pub fn evaluate_arm_refusals(
    scored: usize,
    refused: usize,
    max_refusal_share: Probability,
) -> Result<RefusalGateReport, ScoreError> {
    let eligible = scored
        .checked_add(refused)
        .ok_or(ScoreError::Invalid("eligible count overflow"))?;
    if eligible == 0 {
        return Err(ScoreError::Invalid("refusal evaluation requires >= 1 eligible target"));
    }
    let share = canonical(finite(count_to_f64(refused)? / count_to_f64(eligible)?)?)?;
    let passed = scored > 0 && share.get() <= max_refusal_share.raw();
    Ok(RefusalGateReport {
        eligible,
        scored,
        refused,
        refusal_share: share,
        passed,
    })
}

/// `§35.5` deterministic synthetic leak probe: flags a binary arm fed leaked ground truth
/// (`candidate_mean_loss == 0` with `n >= min_cases` over non-constant outcomes).
pub fn is_clairvoyant_leak_flagged(
    outcomes: &[bool],
    candidate_brier: &[Score],
    min_cases: usize,
) -> Result<bool, ScoreError> {
    if outcomes.is_empty() || outcomes.len() != candidate_brier.len() {
        return Err(ScoreError::Invalid("leak check requires non-empty equal-length outcomes and scores"));
    }
    let first_contract = candidate_brier[0].contract();
    let mut losses = Vec::with_capacity(candidate_brier.len());
    let mut all_finite = true;
    for (o, s) in outcomes.iter().zip(candidate_brier.iter()) {
        if s.contract().rule() != ScoreRule::Brier {
            return Err(ScoreError::Incompatible("binary leak probe requires Brier scores"));
        }
        s.contract().ensure_same_rule(first_contract)?;
        if s.observation != Observation::Binary(*o) {
            return Err(ScoreError::Incompatible("leak probe outcome disagrees with score observation"));
        }
        match s.loss() {
            LossValue::Finite(v) => losses.push(v.get()),
            LossValue::PositiveInfinity => all_finite = false,
        }
    }
    let has_true = outcomes.iter().any(|&o| o);
    let has_false = outcomes.iter().any(|&o| !o);
    if !all_finite || !has_true || !has_false || outcomes.len() < min_cases {
        return Ok(false);
    }
    Ok(pairwise_sum(&losses)? == 0.0)
}
