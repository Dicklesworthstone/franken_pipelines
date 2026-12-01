use crate::{Ceiling, ClaimError, Evidence, Purpose, Refusal, RefusalCode, ScopeId, error::refuse};
use fpline_units::{BasisId, ClaimId, Digest};

/// Distinct propositions, not coercible aliases of the same number.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Meaning {
    Nominated, Scheduled, Confirmed, Allocated, Measured, FlowPosterior, FlowEstimate,
    TariffMaop, CertificateMaop, DesignMaop, MaopOfRecord,
    PostedAvailableCapacity, PhysicalCapacity,
    CertificatedHorsepower, AvailableHorsepower, DesignDayCapacity, CurrentDeliverability,
    ReportedLauf, PhysicalLoss, RecourseRate, RealizedRate,
    CollectedSubjectToRefund, EarnedRevenue,
    GasVolume, Energy, Prediction, InterventionOutcome, PolicyValue, IndividualCounterfactual,
    Other,
}
fn quantity_stage(meaning: Meaning) -> bool {
    matches!(meaning, Meaning::Nominated | Meaning::Scheduled | Meaning::Confirmed | Meaning::Allocated | Meaning::Measured)
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PropositionBasis {
    BestEstimate,
    Regulatory { rule: ScopeId, edition: ScopeId },
    NotApplicable,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TemporalResolution { Intraday, DailyOrCoarser }
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum UseRequirement { DisplayOrCompute, MeasurementBalance, QualifiedConclusion }

/// References to an already admitted act; this guard never mints an act.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ActTransition {
    pub from: Meaning,
    pub to: Meaning,
    pub receipt: Digest,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HeatingValueEvidence {
    pub claim: ClaimId,
    pub volume_basis: BasisId,
    pub heating_volume_basis: BasisId,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct UseRequest {
    pub from: Meaning,
    pub to: Meaning,
    pub requirement: UseRequirement,
    pub minimum_ceiling: Ceiling,
    pub source_resolution: TemporalResolution,
    pub target_resolution: TemporalResolution,
    pub public_data: bool,
    pub supplied_basis: PropositionBasis,
    pub required_basis: PropositionBasis,
    pub act: Option<ActTransition>,
    pub heating_value: Option<HeatingValueEvidence>,
    pub refund_exposure: Option<ClaimId>,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct UseAdmission {
    ceiling: Ceiling,
    proxy: Option<Proxy>,
    refund_exposure: Option<ClaimId>,
}
impl UseAdmission {
    pub const fn ceiling(&self) -> Ceiling { self.ceiling }
    pub fn proxy(&self) -> Option<&Proxy> { self.proxy.as_ref() }
    pub fn refund_exposure(&self) -> Option<&ClaimId> { self.refund_exposure.as_ref() }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Proxy { pub of: Meaning, pub by: Meaning }

/// Necessary semantic conditions for using a value. Success is not a source
/// admission, authority act, or a replacement for unit/domain validation.
pub fn guard_use(evidence: &Evidence, request: &UseRequest) -> Result<UseAdmission, ClaimError> {
    if evidence.ceiling() == Ceiling::Assertion {
        return Err(refuse(RefusalCode::Laundering, "NL-1", "an unreviewed assertion has no admitted colour leaf or numeric use"));
    }
    let mut ceiling = evidence.ceiling();
    let mut proxy = None;
    let mut refund_exposure = None;
    let pair = (request.from, request.to);
    if matches!(pair, (Meaning::Scheduled | Meaning::Confirmed | Meaning::FlowEstimate | Meaning::FlowPosterior, Meaning::Measured))
        || (request.requirement == UseRequirement::MeasurementBalance && (request.from != Meaning::Measured || evidence.ceiling() < Ceiling::Measured)) {
        return Err(refuse(RefusalCode::Laundering, "NL-9", "scheduled, confirmed, allocated and posterior quantities are not measurement evidence"));
    }
    if matches!(pair, (Meaning::Scheduled | Meaning::Confirmed, Meaning::FlowEstimate)) {
        ceiling = ceiling.min(Ceiling::Uncalibrated);
        proxy = Some(Proxy { of: Meaning::Measured, by: request.from });
    }
    if quantity_stage(request.from) && quantity_stage(request.to) && request.from != request.to {
        let matches_act = request.act.as_ref().is_some_and(|act|
            act.from == request.from && act.to == request.to && act.receipt.as_bytes().iter().any(|b| *b != 0));
        if !matches_act {
            return Err(refuse(RefusalCode::Laundering, "NL-10", "a quantity-stage transition requires its named admitted act"));
        }
    }
    if pair == (Meaning::FlowPosterior, Meaning::Allocated) {
        return Err(refuse(RefusalCode::Laundering, "NL-11", "a flow posterior never overwrites a binding allocation"));
    }
    if matches!(request.from, Meaning::TariffMaop | Meaning::CertificateMaop | Meaning::DesignMaop)
        && request.to == Meaning::MaopOfRecord {
        return Err(refuse(RefusalCode::Laundering, "NL-12", "a stated limit is not verified MAOP-of-record support"));
    }
    if pair == (Meaning::PostedAvailableCapacity, Meaning::PhysicalCapacity) {
        return Err(refuse(RefusalCode::Laundering, "NL-13", "posted scheduling capacity is not hydraulic capacity"));
    }
    if matches!(pair, (Meaning::CertificatedHorsepower, Meaning::AvailableHorsepower) | (Meaning::DesignDayCapacity, Meaning::CurrentDeliverability)) {
        return Err(refuse(RefusalCode::Laundering, "NL-14", "design or certificated capability is not current physical availability"));
    }
    if pair == (Meaning::ReportedLauf, Meaning::PhysicalLoss) {
        return Err(refuse(RefusalCode::Laundering, "NL-15", "a reported filing residual is not a measurement of physical losses"));
    }
    if pair == (Meaning::RecourseRate, Meaning::RealizedRate) {
        return Err(refuse(RefusalCode::Laundering, "NL-17", "recourse and realised rates require different evidence"));
    }
    if pair == (Meaning::CollectedSubjectToRefund, Meaning::EarnedRevenue) {
        let exposure = request.refund_exposure.as_ref().ok_or_else(||
            refuse(RefusalCode::Laundering, "NL-18", "collected revenue retains its refund exposure until the governing fact is final"))?;
        refund_exposure = Some(exposure.clone());
    }
    if matches!(pair, (Meaning::GasVolume, Meaning::Energy) | (Meaning::Energy, Meaning::GasVolume)) {
        let heating = request.heating_value.as_ref().ok_or_else(||
            refuse(RefusalCode::HeatingValueOrEosMismatch, "NL-19", "energy/volume conversion requires a heating-value Claim"))?;
        if heating.volume_basis != heating.heating_volume_basis {
            return Err(refuse(RefusalCode::BasisMismatch, "NL-19", "heating-value and gas-volume bases differ"));
        }
    }
    let intraday_cap = request.public_data && request.source_resolution == TemporalResolution::DailyOrCoarser
        && request.target_resolution == TemporalResolution::Intraday;
    if intraday_cap { ceiling = ceiling.min(Ceiling::Uncalibrated); }
    if matches!(request.required_basis, PropositionBasis::Regulatory { .. }) && request.required_basis != request.supplied_basis {
        return Err(refuse(RefusalCode::BasisSubstitution, "NL-21", "the required regulatory rule and edition cannot be supplied by a BestEstimate or another basis"));
    }
    if matches!(request.requirement, UseRequirement::MeasurementBalance | UseRequirement::QualifiedConclusion) && evidence.screen_only() {
        return Err(refuse(RefusalCode::Laundering, "NL-22", "a pending or failed qualification remains screen-only in every descendant"));
    }
    let intervention = matches!(request.to, Meaning::InterventionOutcome | Meaning::PolicyValue | Meaning::IndividualCounterfactual);
    if intervention && (request.from == Meaning::Prediction || evidence.purpose() == Purpose::Prediction || evidence.has_predictive_lineage()) {
        return Err(refuse(RefusalCode::Laundering, "NL-23", "prediction calibration is not intervention qualification"));
    }
    if ceiling < request.minimum_ceiling {
        return Err(refuse(if intraday_cap { RefusalCode::IntradayCap } else { RefusalCode::Laundering },
            if intraday_cap { "NL-20" } else { "NL-1" },
            "the requested evidence ceiling is unsupported"));
    }
    Ok(UseAdmission { ceiling, proxy, refund_exposure })
}

/// NL-6: no silent substitution for a refused dependency.
pub fn require_inputs<T>(inputs: Vec<Result<T, Refusal>>) -> Result<Vec<T>, Refusal> {
    let mut values = Vec::with_capacity(inputs.len());
    let mut failures = Vec::new();
    for input in inputs {
        match input { Ok(value) => values.push(value), Err(refusal) => failures.push(refusal) }
    }
    failures.sort_by(|a, b| (a.code, a.rule, &a.reason).cmp(&(b.code, b.rule, &b.reason)));
    match failures.into_iter().next() { Some(refusal) => Err(refusal), None => Ok(values) }
}
