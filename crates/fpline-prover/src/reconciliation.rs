//! Source-bound E0 parity and E1 independent-error reconciliation (BD-162).
//!
//! This M1 kernel accepts synthetic period totals already admitted by their
//! owner. A period total is indivisible; it is never relabelled as a daily ms_.
//! Admission, G-EXEC, custody and durable CELL-MEAS materialization remain with
//! the caller. Estimates are immutable, screen-only and never allocations.
//! Physical balance contains no tariff retention or tracker recovery term.

use fpline_claim::{QueryCut, ScopeId};
use fpline_core::{ClaimId, ClassifiedOutput, Digest, OutputClass, WorldId, hash::hash};
use fpline_registry::{DeterminismClass, Registry, ToleranceKind, ToleranceRow};
use fpline_time::{AvailabilityTime, TimeInterval};
use fpline_units::{BasisDefinition, BtuDef, EnergyKind, ExactQty, Rational, Unit, UnitError};
use std::{collections::BTreeSet, fmt};

pub const IDENTITY_TOLERANCE: &str = "TOL-PROVER-BALANCE-EXACT";
pub const ADJUSTMENT_TOLERANCE: &str = "TOL-MEAS-01-ADJUSTMENT-DTH";
pub const CHI_SQUARED_TOLERANCE: &str = "TOL-MEAS-01-CHI-SQUARED";

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReconciliationError {
    code: u16,
    detail: &'static str,
}
impl ReconciliationError {
    pub const fn code(&self) -> u16 { self.code }
    pub const fn detail(&self) -> &'static str { self.detail }
}
impl fmt::Display for ReconciliationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.detail)
    }
}
impl std::error::Error for ReconciliationError {}
impl From<UnitError> for ReconciliationError {
    fn from(_: UnitError) -> Self { refusal(101, "exact arithmetic overflow or invalid quantity") }
}
fn refusal(code: u16, detail: &'static str) -> ReconciliationError {
    ReconciliationError { code, detail }
}
type Result<T> = std::result::Result<T, ReconciliationError>;

/// All seven terms are explicit, including measured/declared zero terms. A
/// missing flare, shrink, storage or linepack total is not assumed to be zero.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
#[repr(u8)]
pub enum FlowRole {
    Receipts = 0,
    Deliveries = 1,
    Fuel = 2,
    FlareVent = 3,
    Shrink = 4,
    LinepackChange = 5,
    StorageChange = 6,
}
impl FlowRole {
    pub const ALL: [Self; 7] = [Self::Receipts, Self::Deliveries, Self::Fuel,
        Self::FlareVent, Self::Shrink, Self::LinepackChange, Self::StorageChange];
    pub const fn coefficient(self) -> i128 {
        if matches!(self, Self::Receipts) { 1 } else { -1 }
    }
    fn signed(self) -> bool { matches!(self, Self::LinepackChange | Self::StorageChange) }
}

/// The full physical support and immutable knowledge cut, shared by every term.
/// `vintage` is this period snapshot's revision, not an invented gas-day vintage.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReconciliationSupport {
    pub world: WorldId,
    pub system: ScopeId,
    pub period: TimeInterval,
    pub vintage: u32,
    pub cut: QueryCut,
    pub anchor_digest: Digest,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MeasurementOrigin {
    SyntheticScenario,
    OperatorMeasurement,
    /// Simulator truth cannot supply either an observation or its error model.
    SealedTruth,
}

/// Explicit error-model provenance; sigma has the same energy unit and basis
/// as the measurement, and means one standard deviation, not a confidence band.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StandardUncertainty {
    pub sigma: ExactQty<EnergyKind>,
    pub source: Digest,
    pub origin: MeasurementOrigin,
    pub available: AvailabilityTime,
    pub admitted_sequence: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ObservationSpec {
    pub role: FlowRole,
    pub claim: ClaimId,
    pub source: Digest,
    pub support: ReconciliationSupport,
    pub quantity: ExactQty<EnergyKind>,
    pub origin: MeasurementOrigin,
    pub available: AvailabilityTime,
    pub admitted_sequence: u64,
    pub uncertainty: Option<StandardUncertainty>,
}

/// Immutable handoff from source admission. Construction checks the handoff's
/// consistency; it is not a substitute for authentication or source admission.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MeasurementObservation { spec: ObservationSpec }
impl MeasurementObservation {
    pub fn from_admitted(spec: ObservationSpec) -> Result<Self> {
        check_origin(spec.origin)?;
        if !matches!(&spec.support.world, WorldId::Sim { .. }) {
            return Err(refusal(350, "M1 reconciliation requires a synthetic Sim world"));
        }
        if spec.support.vintage == 0 || zero(spec.source) || zero(spec.support.anchor_digest) {
            return Err(refusal(301, "measurement needs a positive vintage and source/anchor receipts"));
        }
        if spec.admitted_sequence == 0 || !spec.available.available_by(spec.support.cut.at())
            || spec.admitted_sequence > spec.support.cut.sequence() {
            return Err(refusal(561, "measurement is unavailable at the selected knowledge cut"));
        }
        check_energy(&spec.quantity)?;
        if !spec.role.signed() && spec.quantity.mantissa() < 0 {
            return Err(refusal(101, "only linepack and storage changes are signed physical terms"));
        }
        if let Some(uncertainty) = &spec.uncertainty {
            check_origin(uncertainty.origin)?;
            if uncertainty.sigma.mantissa() < 0 || zero(uncertainty.source) {
                return Err(refusal(101, "standard uncertainty needs a nonnegative sigma and a source"));
            }
            if uncertainty.sigma.basis_row() != spec.quantity.basis_row() {
                return Err(refusal(102, "measurement and standard uncertainty have different energy bases"));
            }
            if uncertainty.admitted_sequence == 0 || !uncertainty.available.available_by(spec.support.cut.at())
                || uncertainty.admitted_sequence > spec.support.cut.sequence() {
                return Err(refusal(561, "uncertainty was not known at the selected cut"));
            }
        }
        Ok(Self { spec })
    }
    pub fn spec(&self) -> &ObservationSpec { &self.spec }
}

/// E1's independence assumption is an explicit, sourced model input. It is not
/// inferred from missing covariance information and is never a gate PASS.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct IndependentErrorModel {
    pub source: Digest,
    pub origin: MeasurementOrigin,
    pub support: ReconciliationSupport,
    pub available: AvailabilityTime,
    pub admitted_sequence: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReconciliationInput {
    pub support: ReconciliationSupport,
    pub observations: Vec<MeasurementObservation>,
    pub independent_errors: Option<IndependentErrorModel>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EvidenceLevel { E0, E1, E2, E3 }
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReconciliationPurpose { BalanceEstimate, AttributeCause, FixLauf }

/// The residual's sign is retained. Even a significant negative residual is an
/// unexplained imbalance, never evidence that a pipeline physically made gas.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ResidualAssessment {
    ExactParity,
    UncertaintyUnavailable,
    MeasurementDominated,
    UnexplainedPositive,
    NegativeMeasurementDominated,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ParityResidual {
    residual: Rational,
    variance: Option<Rational>,
    assessment: ResidualAssessment,
}
impl ParityResidual {
    pub const fn residual_dth(&self) -> Rational { self.residual }
    pub const fn variance_dth_squared(&self) -> Option<Rational> { self.variance }
    pub const fn assessment(&self) -> ResidualAssessment { self.assessment }
    /// G-PROV-1: negative balance is a measurement/basis investigation, not
    /// negative physical loss. The pure kernel cannot open an operator case.
    pub fn measurement_reconciliation_required(&self) -> bool { self.residual.numerator() < 0 }
    /// Presentation-only square root; it is excluded from exact authority bytes.
    pub fn standard_uncertainty_dth(&self) -> Option<PresentedSigma> {
        self.variance.map(|value| PresentedSigma {
            value: ((value.numerator() as f64) / (value.denominator() as f64)).sqrt(),
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PresentedSigma { value: f64 }
impl PresentedSigma { pub const fn value(self) -> f64 { self.value } }
impl ClassifiedOutput for PresentedSigma {
    const OUTPUT_CLASS: OutputClass = OutputClass::DeterministicPerIsa;
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FlowEstimate {
    role: FlowRole,
    observed: Rational,
    adjustment: Rational,
    estimate: Rational,
}
impl FlowEstimate {
    pub const fn role(&self) -> FlowRole { self.role }
    pub const fn observed_dth(&self) -> Rational { self.observed }
    pub const fn adjustment_dth(&self) -> Rational { self.adjustment }
    pub const fn estimate_dth(&self) -> Rational { self.estimate }
    pub const fn binding(&self) -> bool { false }
    pub fn require_binding(&self) -> Result<()> {
        Err(refusal(144, "a reconciled flow estimate cannot become a contractual allocation"))
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct E1Posterior {
    flows: Vec<FlowEstimate>,
    covariance: Vec<Vec<Rational>>,
    chi_squared: Rational,
}
impl E1Posterior {
    pub fn flows(&self) -> &[FlowEstimate] { &self.flows }
    /// Rows and columns follow FlowRole::ALL. Units are Dth squared.
    pub fn covariance_dth_squared(&self) -> &[Vec<Rational>] { &self.covariance }
    pub const fn chi_squared(&self) -> Rational { self.chi_squared }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Reconciliation {
    input: ReconciliationInput,
    level: EvidenceLevel,
    parity: ParityResidual,
    posterior: Option<E1Posterior>,
    tolerance: ToleranceRow,
    tolerance_registry: Digest,
}
impl Reconciliation {
    pub fn input(&self) -> &ReconciliationInput { &self.input }
    pub const fn level(&self) -> EvidenceLevel { self.level }
    pub fn parity(&self) -> &ParityResidual { &self.parity }
    pub fn posterior(&self) -> Option<&E1Posterior> { self.posterior.as_ref() }
    pub const fn screen_only(&self) -> bool { true }
    pub fn cause_attribution(&self) -> Result<()> {
        Err(refusal(104, "E0/E1 cannot distinguish physical loss, receipt bias and delivery bias"))
    }
    pub const fn unsupported_directions(&self) -> [&'static str; 3] {
        ["physical_loss", "receipt_meter_bias", "delivery_meter_bias"]
    }
    pub fn canonical_digest(&self) -> Digest { hash(&self.canonical_bytes()) }
    pub fn canonical_bytes(&self) -> Vec<u8> { wire::encode(self) }
    pub fn tolerance(&self) -> &ToleranceRow { &self.tolerance }
    pub const fn tolerance_registry_digest(&self) -> Digest { self.tolerance_registry }
}
// Exact rational operations and covariance are authority data. Only sqrt's
// separately typed presentation is DeterministicPerIsa.
impl ClassifiedOutput for Reconciliation {
    const OUTPUT_CLASS: OutputClass = OutputClass::Exact;
}

/// E0 always keeps signed parity. E1 projects the full observed vector onto
/// A*x=0 with a sourced diagonal covariance. This neither fixes LAUF nor names
/// a cause. Unavailable uncertainty is not imputed as zero variance.
pub fn reconcile(input: &ReconciliationInput, level: EvidenceLevel,
    purpose: ReconciliationPurpose, registry: &Registry) -> Result<Reconciliation> {
    match purpose {
        ReconciliationPurpose::AttributeCause => return Err(refusal(104, "E0/E1 have no cause-identifying evidence")),
        ReconciliationPurpose::FixLauf => return Err(refusal(146, "LAUF is a residual and cannot be fixed by request")),
        ReconciliationPurpose::BalanceEstimate => {}
    }
    if matches!(level, EvidenceLevel::E2 | EvidenceLevel::E3) {
        return Err(refusal(104, "correlated/bias/physics evidence levels require later qualification"));
    }
    let tolerance = exact_tolerance(registry)?.clone();
    let mut input = input.clone();
    input.observations.sort_by_key(|observation| observation.spec.role);
    validate_input(&input)?;
    let values: Vec<_> = input.observations.iter().map(|o| o.spec.quantity.as_rational())
        .collect::<std::result::Result<_, _>>()?;
    let signed: Vec<_> = values.iter().zip(FlowRole::ALL).map(|(value, role)|
        value.checked_mul(Rational::from_integer(role.coefficient())))
        .collect::<std::result::Result<_, _>>()?;
    let residual = pairwise_sum(&signed)?;
    let variances = input.observations.iter().map(|observation| observation.spec.uncertainty
        .as_ref().map(|u| u.sigma.as_rational().and_then(|sigma| sigma.checked_mul(sigma))))
        .collect::<Option<std::result::Result<Vec<_>, _>>>()
        .transpose()?;
    // Diagonal propagation is valid only with an explicit independence model.
    let variance = if input.independent_errors.is_some() {
        variances.as_ref().map(|v| pairwise_sum(v)).transpose()?
    } else { None };
    let assessment = assess(residual, variance)?;
    let posterior = if level == EvidenceLevel::E1 {
        let variance = variance.filter(|v| v.is_positive())
            .ok_or_else(|| refusal(103, "E1 requires all sigmas, an independence model and positive residual variance"))?;
        let variances = variances.as_ref().ok_or_else(|| refusal(103, "E1 uncertainty coverage is incomplete"))?;
        let mut flows = Vec::with_capacity(FlowRole::ALL.len());
        for ((role, observed), component_variance) in FlowRole::ALL.into_iter().zip(&values).zip(variances) {
            let adjustment = component_variance.checked_div(variance)?.checked_mul(residual)?
                .checked_mul(Rational::from_integer(-role.coefficient()))?;
            flows.push(FlowEstimate { role, observed: *observed, adjustment,
                estimate: observed.checked_add(adjustment)? });
        }
        let mut covariance = vec![vec![Rational::ZERO; variances.len()]; variances.len()];
        for i in 0..variances.len() {
            for j in 0..variances.len() {
                let projection = variances[i].checked_div(variance)?.checked_mul(variances[j])?
                    .checked_mul(Rational::from_integer(FlowRole::ALL[i].coefficient() * FlowRole::ALL[j].coefficient()))?;
                covariance[i][j] = (if i == j { variances[i] } else { Rational::ZERO }).checked_sub(projection)?;
            }
        }
        let balanced = flows.iter().map(|flow| flow.estimate.checked_mul(Rational::from_integer(flow.role.coefficient())))
            .collect::<std::result::Result<Vec<_>, _>>()?;
        if pairwise_sum(&balanced)? != Rational::ZERO {
            return Err(refusal(101, "E1 projection failed exact physical parity"));
        }
        Some(E1Posterior { flows, covariance, chi_squared: residual.checked_div(variance)?.checked_mul(residual)? })
    } else { None };
    Ok(Reconciliation { input, level, parity: ParityResidual { residual, variance, assessment },
        posterior, tolerance, tolerance_registry: registry.digest() })
}

/// Append-only recomputation. The caller supplies its retained predecessor
/// digest; a revised snapshot cannot mutate that predecessor or change support.
pub fn reconcile_revision(previous: &Reconciliation, expected_predecessor: Digest,
    next: &ReconciliationInput, registry: &Registry) -> Result<ReconciliationRevision> {
    if previous.canonical_digest() != expected_predecessor {
        return Err(refusal(561, "stale reconciliation predecessor"));
    }
    let old = &previous.input.support;
    let new = &next.support;
    if old.world != new.world || old.system != new.system || old.period != new.period {
        return Err(refusal(103, "revision changes the physical support"));
    }
    if old.vintage.checked_add(1) != Some(new.vintage) {
        return Err(refusal(141, "a revision must append exactly the next vintage"));
    }
    if old.cut.at() > new.cut.at() || old.cut.sequence() > new.cut.sequence() {
        return Err(refusal(561, "a revision cannot precede its retained knowledge cut"));
    }
    if old.cut.anchor() == new.cut.anchor()
        && (old.anchor_digest != new.anchor_digest || old.cut.sequence() != new.cut.sequence()) {
        return Err(refusal(561, "one retained anchor cannot name two different heads"));
    }
    let result = reconcile(next, previous.level, ReconciliationPurpose::BalanceEstimate, registry)?;
    let old_observations = &previous.input.observations;
    if old_observations.iter().zip(&result.input.observations).any(|(a, b)|
        a.spec.quantity.basis_row() != b.spec.quantity.basis_row())
        || result.input.observations.iter().any(|next| old_observations.iter().any(|old|
            old.spec.claim == next.spec.claim && !same_measurement(&old.spec, &next.spec))) {
        return Err(refusal(141, "a revised input needs an immutable new Claim vintage on the same basis"));
    }
    let residual_delta = result.parity.residual.checked_sub(previous.parity.residual)?;
    Ok(ReconciliationRevision { predecessor: expected_predecessor, result, residual_delta })
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReconciliationRevision {
    predecessor: Digest,
    result: Reconciliation,
    residual_delta: Rational,
}
impl ReconciliationRevision {
    pub const fn predecessor(&self) -> Digest { self.predecessor }
    pub fn result(&self) -> &Reconciliation { &self.result }
    pub const fn residual_delta_dth(&self) -> Rational { self.residual_delta }
}

fn validate_input(input: &ReconciliationInput) -> Result<()> {
    if input.observations.len() != FlowRole::ALL.len() {
        return Err(refusal(103, "every physical role needs an explicit period total, including zero terms"));
    }
    let basis = input.observations[0].spec.quantity.basis_row();
    let mut claims = BTreeSet::new();
    for (observation, role) in input.observations.iter().zip(FlowRole::ALL) {
        let spec = &observation.spec;
        if spec.role != role || !claims.insert(spec.claim.clone()) {
            return Err(refusal(103, "duplicate physical role or measurement Claim"));
        }
        if spec.support != input.support {
            return Err(refusal(103, "measurement world/system/period/vintage/anchor differs from the requested support"));
        }
        if spec.quantity.basis_row() != basis {
            return Err(refusal(102, "all physical terms must share the exact registered energy basis"));
        }
    }
    if let Some(model) = &input.independent_errors {
        check_origin(model.origin)?;
        if zero(model.source) || model.support != input.support {
            return Err(refusal(103, "independence assumption needs a source on the same support"));
        }
        if model.admitted_sequence == 0 || !model.available.available_by(input.support.cut.at())
            || model.admitted_sequence > input.support.cut.sequence() {
            return Err(refusal(561, "independence assumption is unavailable at the selected knowledge cut"));
        }
    }
    Ok(())
}
fn check_origin(origin: MeasurementOrigin) -> Result<()> {
    match origin {
        MeasurementOrigin::SyntheticScenario => Ok(()),
        MeasurementOrigin::SealedTruth => Err(refusal(650, "sealed simulator truth cannot enter the observed reconciliation plane")),
        MeasurementOrigin::OperatorMeasurement => Err(refusal(350, "operator measurement admission awaits its qualified lane")),
    }
}
fn check_energy(quantity: &ExactQty<EnergyKind>) -> Result<()> {
    if quantity.unit() != Unit::Dth || zero(quantity.basis_row().source().digest()) {
        return Err(refusal(102, "reconciliation requires a sourced Dth energy basis; convert explicitly before admission"));
    }
    Ok(())
}
fn exact_tolerance(registry: &Registry) -> Result<&ToleranceRow> {
    let row = registry.tolerance(IDENTITY_TOLERANCE)
        .map_err(|_| refusal(187, "registered physical parity tolerance is unavailable"))?;
    if row.kind != ToleranceKind::Absolute || row.class != DeterminismClass::Exact || row.value.numerator() != 0 {
        return Err(refusal(187, "physical parity requires a registered exact zero absolute tolerance"));
    }
    Ok(row)
}
fn assess(residual: Rational, variance: Option<Rational>) -> Result<ResidualAssessment> {
    if residual == Rational::ZERO { return Ok(ResidualAssessment::ExactParity); }
    let Some(variance) = variance else { return Ok(ResidualAssessment::UncertaintyUnavailable); };
    if residual.checked_mul(residual)?.checked_sub(variance)?.numerator() <= 0 {
        Ok(ResidualAssessment::MeasurementDominated)
    } else if residual.numerator() < 0 {
        Ok(ResidualAssessment::NegativeMeasurementDominated)
    } else {
        Ok(ResidualAssessment::UnexplainedPositive)
    }
}
fn pairwise_sum(values: &[Rational]) -> Result<Rational> {
    match values.len() {
        0 => Ok(Rational::ZERO),
        1 => Ok(values[0]),
        n => Ok(pairwise_sum(&values[..n / 2])?.checked_add(pairwise_sum(&values[n / 2..])?)?),
    }
}
fn zero(digest: Digest) -> bool { digest.as_bytes().iter().all(|byte| *byte == 0) }

fn same_measurement(a: &ObservationSpec, b: &ObservationSpec) -> bool {
    a.role == b.role && a.source == b.source && a.quantity == b.quantity
        && a.origin == b.origin && a.available == b.available
        && a.admitted_sequence == b.admitted_sequence && a.uncertainty == b.uncertainty
}

#[path = "reconciliation_wire.rs"]
mod wire;
