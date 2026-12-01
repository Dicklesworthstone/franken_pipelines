use crate::{Ceiling, ClaimError, Evidence, QualificationRestriction, RefusalCode, ScopeId};
use fpline_units::{ClaimId, Digest, RuntimeId};
use fpline_time::{AvailabilityTime, Instant, TimeInterval};
use fpline_units::Rational;
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum NotObservableReason {
    Withheld, NotCollected, NotReported, NotYetAvailable, SubDaily, Offline, BelowDetection,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Observability {
    Observable,
    NotObservable { reasons: BTreeSet<NotObservableReason> },
    NotApplicable,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum Knowledge { Known, Estimated, Unknown, Indeterminate }

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum StaleReason { Expired, Superseded { by: ClaimId } }
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Freshness { Current, Stale { reasons: BTreeSet<StaleReason> } }
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Conflict { None, Conflicted { sources: BTreeSet<ClaimId> } }

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct CorrectionWindow {
    pub correction_deadline: Instant,
    pub governing_rule: ScopeId,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Finality {
    Provisional { windows: BTreeSet<CorrectionWindow> },
    Final { events: BTreeSet<Digest> },
    NotApplicable,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Visibility { Visible, Redacted { lanes: BTreeSet<ScopeId> } }

/// An external visibility decision from BD-037. This crate does not decide
/// permissions. HideExistence deliberately renders exactly like an absent id.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ViewDecision { Visible, Redacted { lane: ScopeId }, HideExistence }
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Observation { Observed, NotObservable(NotObservableReason), NotApplicable }
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EvidenceAssessment { Admitted, NoAdmissibleEvidence, UnboundedFlipMargin }
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SettlementEvidence {
    Correctable(CorrectionWindow),
    Closed { event: Digest },
    NotApplicable,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct QueryCut {
    anchor: RuntimeId,
    sequence: u64,
    at: Instant,
}
impl QueryCut {
    pub fn new(anchor: RuntimeId, sequence: u64, at: Instant) -> Result<Self, ClaimError> {
        if !anchor.as_str().starts_with("anc_") {
            return Err(ClaimError::invalid("anchor", "expected anc_ identity"));
        }
        Ok(Self { anchor, sequence, at })
    }
    pub fn anchor(&self) -> &RuntimeId { &self.anchor }
    pub const fn sequence(&self) -> u64 { self.sequence }
    pub const fn at(&self) -> Instant { self.at }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SupersessionEvidence {
    pub by: ClaimId,
    pub admitted_sequence: u64,
}

/// Exact absolute tolerance handed off by its registry owner. The identity and
/// registry digest bind the cited source; construction is not registry admission.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AbsoluteTolerance {
    id: ScopeId,
    value: Rational,
    registry: Digest,
}
impl AbsoluteTolerance {
    pub fn from_registry(id: ScopeId, value: Rational, registry: Digest) -> Result<Self, ClaimError> {
        if !id.as_str().starts_with("TOL-") || value.numerator() < 0 {
            return Err(ClaimError::invalid("tolerance", "expected registered TOL- identity and nonnegative absolute threshold"));
        }
        Ok(Self { id, value, registry })
    }
    pub fn id(&self) -> &ScopeId { &self.id }
    pub const fn value(&self) -> Rational { self.value }
    pub const fn registry_digest(&self) -> Digest { self.registry }
}

/// A comparison result, computed against a loaded absolute tolerance row.
/// No caller-set conflicted boolean crosses this boundary.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Disagreement {
    sources: BTreeSet<ClaimId>,
    tolerance_id: String,
    disagrees: bool,
}
impl Disagreement {
    pub fn compare(
        left: ClaimId, left_value: Rational, right: ClaimId, right_value: Rational,
        tolerance: &AbsoluteTolerance,
    ) -> Result<Self, ClaimError> {
        if left == right {
            return Err(ClaimError::invalid("conflict.sources", "a comparison needs distinct source identities"));
        }
        let limit = tolerance.value;
        if limit.numerator() < 0 {
            return Err(ClaimError::invalid("tolerance.value", "negative tolerance"));
        }
        let difference = left_value.checked_sub(right_value)?;
        let difference = if difference.numerator() < 0 { difference.checked_neg()? } else { difference };
        Ok(Self {
            sources: BTreeSet::from([left, right]), tolerance_id: tolerance.id.as_str().to_owned(),
            disagrees: crate::calibration::compare(difference, limit).is_gt(),
        })
    }
    pub const fn disagrees(&self) -> bool { self.disagrees }
    pub fn tolerance_id(&self) -> &str { &self.tolerance_id }
}

/// Evidence facts evaluated at a query cut. Future ingests, supersession and
/// uncertain source availability remain separate coordinates.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StateFacts {
    pub observation: Observation,
    pub assessment: EvidenceAssessment,
    pub validity: TimeInterval,
    pub review_by: Option<Instant>,
    pub admitted_sequence: u64,
    pub availability: AvailabilityTime,
    pub supersession: Option<SupersessionEvidence>,
    pub comparisons: Vec<Disagreement>,
    pub settlement: SettlementEvidence,
}

/// All axes are computed from evidence facts and the query/viewer cut.
///
/// ```compile_fail
/// use fpline_claim::{ClaimState, Knowledge};
/// fn upgrade(state: &mut ClaimState) { state.knowledge = Knowledge::Known; }
/// ```
#[derive(Clone, Eq, PartialEq)]
pub struct ClaimState {
    observability: Observability,
    knowledge: Knowledge,
    ceiling: Ceiling,
    freshness: Freshness,
    conflict: Conflict,
    finality: Finality,
    visibility: Visibility,
    hidden_existence: bool,
    restrictions: BTreeSet<QualificationRestriction>,
    binding: Option<Evidence>,
    bound_validity: Option<TimeInterval>,
    cut: QueryCut,
}
impl std::fmt::Debug for ClaimState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Internal evidence bindings can name restricted source records. Keep
        // routine diagnostics subject to the same visibility-first boundary.
        match self.blocking_axis() {
            Some(BlockingAxis::HiddenExistence) => f.write_str("ClaimState(NotFound)"),
            Some(BlockingAxis::Visibility(_)) => f.write_str("ClaimState(Redacted)"),
            Some(blocking) => f.debug_tuple("ClaimState").field(&blocking).finish(),
            None => f.debug_struct("ClaimState")
                .field("knowledge", &self.knowledge)
                .field("ceiling", &self.ceiling)
                .field("finality", &self.finality)
                .field("cut", &self.cut)
                .finish(),
        }
    }
}
impl ClaimState {
    pub fn evaluate(evidence: &Evidence, facts: &StateFacts, cut: &QueryCut, viewer: ViewDecision) -> Self {
        let eligible = facts.admitted_sequence <= cut.sequence && facts.availability.available_by(cut.at);
        let observability = if !eligible {
            Observability::NotObservable { reasons: BTreeSet::from([NotObservableReason::NotYetAvailable]) }
        } else { match &facts.observation {
            Observation::Observed => Observability::Observable,
            Observation::NotObservable(reason) => Observability::NotObservable { reasons: BTreeSet::from([*reason]) },
            Observation::NotApplicable => Observability::NotApplicable,
        }};
        let knowledge = match facts.assessment {
            EvidenceAssessment::UnboundedFlipMargin => Knowledge::Indeterminate,
            EvidenceAssessment::NoAdmissibleEvidence => Knowledge::Unknown,
            EvidenceAssessment::Admitted if !eligible || evidence.ceiling() == Ceiling::Assertion => Knowledge::Unknown,
            EvidenceAssessment::Admitted if evidence.ceiling() >= Ceiling::Reported && matches!(evidence.color(), crate::Color::Validated { .. }) => Knowledge::Known,
            EvidenceAssessment::Admitted => Knowledge::Estimated,
        };
        let mut stale = BTreeSet::new();
        if !facts.validity.contains(cut.at) || facts.review_by.is_some_and(|deadline| cut.at >= deadline) {
            stale.insert(StaleReason::Expired);
        }
        if let Some(supersession) = &facts.supersession
            && supersession.admitted_sequence <= cut.sequence {
            stale.insert(StaleReason::Superseded { by: supersession.by.clone() });
        }
        let sources: BTreeSet<_> = facts.comparisons.iter().filter(|c| c.disagrees)
            .flat_map(|c| c.sources.iter().cloned()).collect();
        let finality = match &facts.settlement {
            SettlementEvidence::Correctable(window) => Finality::Provisional { windows: BTreeSet::from([window.clone()]) },
            SettlementEvidence::Closed { event } => Finality::Final { events: BTreeSet::from([*event]) },
            SettlementEvidence::NotApplicable => Finality::NotApplicable,
        };
        let hidden_existence = viewer == ViewDecision::HideExistence;
        let visibility = match viewer {
            ViewDecision::Redacted { lane } => Visibility::Redacted { lanes: BTreeSet::from([lane]) },
            _ => Visibility::Visible,
        };
        Self {
            observability, knowledge, ceiling: evidence.ceiling(),
            freshness: if stale.is_empty() { Freshness::Current } else { Freshness::Stale { reasons: stale } },
            conflict: if sources.is_empty() { Conflict::None } else { Conflict::Conflicted { sources } },
            finality, visibility, hidden_existence,
            restrictions: evidence.restrictions().iter().filter(|r| r.purpose == evidence.purpose()).cloned().collect(),
            binding: Some(evidence.clone()),
            bound_validity: Some(facts.validity),
            cut: cut.clone(),
        }
    }
    pub fn observability(&self) -> &Observability { &self.observability }
    pub const fn knowledge(&self) -> Knowledge { self.knowledge }
    pub const fn ceiling(&self) -> Ceiling { self.ceiling }
    pub fn freshness(&self) -> &Freshness { &self.freshness }
    pub fn conflict(&self) -> &Conflict { &self.conflict }
    pub fn finality(&self) -> &Finality { &self.finality }
    pub fn visibility(&self) -> &Visibility { &self.visibility }
    pub fn cut(&self) -> &QueryCut { &self.cut }
    pub fn restrictions(&self) -> &BTreeSet<QualificationRestriction> { &self.restrictions }
    pub fn screen_only(&self) -> bool { !self.restrictions.is_empty() }

    pub fn compose(inputs: &[&Self]) -> Result<Self, ClaimError> {
        let first = inputs.first().ok_or_else(|| ClaimError::invalid("inputs", "empty state conjunction"))?;
        if inputs.iter().any(|s| s.cut != first.cut) {
            return Err(crate::error::refuse(RefusalCode::AvailabilityLookahead, "NL-5", "states evaluated at different anchors cannot be conjoined"));
        }
        let mut reasons = BTreeSet::new();
        let mut not_applicable = false;
        let mut stale = BTreeSet::new();
        let mut sources = BTreeSet::new();
        let mut windows = BTreeSet::new();
        let mut events = BTreeSet::new();
        let mut lanes = BTreeSet::new();
        for input in inputs {
            match &input.observability {
                Observability::NotObservable { reasons: r } => reasons.extend(r.iter().copied()),
                Observability::NotApplicable => not_applicable = true,
                Observability::Observable => {},
            }
            if let Freshness::Stale { reasons } = &input.freshness { stale.extend(reasons.iter().cloned()); }
            if let Conflict::Conflicted { sources: s } = &input.conflict { sources.extend(s.iter().cloned()); }
            match &input.finality {
                Finality::Provisional { windows: w } => windows.extend(w.iter().cloned()),
                Finality::Final { events: e } => events.extend(e.iter().copied()),
                Finality::NotApplicable => {},
            }
            if let Visibility::Redacted { lanes: l } = &input.visibility { lanes.extend(l.iter().cloned()); }
        }
        Ok(Self {
            observability: if !reasons.is_empty() { Observability::NotObservable { reasons } }
                else if not_applicable { Observability::NotApplicable } else { Observability::Observable },
            knowledge: inputs.iter().fold(Knowledge::Known, |k, s| k.max(s.knowledge)),
            ceiling: inputs.iter().fold(Ceiling::Measured, |ceiling, s| ceiling.min(s.ceiling)),
            freshness: if stale.is_empty() { Freshness::Current } else { Freshness::Stale { reasons: stale } },
            conflict: if sources.is_empty() { Conflict::None } else { Conflict::Conflicted { sources } },
            finality: if !windows.is_empty() { Finality::Provisional { windows } }
                else if !events.is_empty() { Finality::Final { events } } else { Finality::NotApplicable },
            visibility: if lanes.is_empty() { Visibility::Visible } else { Visibility::Redacted { lanes } },
            hidden_existence: inputs.iter().any(|s| s.hidden_existence),
            restrictions: inputs.iter().flat_map(|s| s.restrictions.iter().cloned()).collect(),
            binding: None,
            bound_validity: None,
            cut: first.cut.clone(),
        })
    }

    pub(crate) fn matches_evidence(&self, evidence: &Evidence) -> bool { self.binding.as_ref() == Some(evidence) }
    pub(crate) fn matches_validity(&self, validity: TimeInterval) -> bool { self.bound_validity == Some(validity) }
    pub(crate) fn bind_derived(&mut self, evidence: Evidence, validity: TimeInterval) {
        if evidence.ceiling() == Ceiling::Assertion { self.knowledge = self.knowledge.max(Knowledge::Unknown); }
        else if evidence.ceiling() < Ceiling::Reported { self.knowledge = self.knowledge.max(Knowledge::Estimated); }
        if !validity.contains(self.cut.at) {
            let mut reasons = match &self.freshness { Freshness::Stale { reasons } => reasons.clone(), _ => BTreeSet::new() };
            reasons.insert(StaleReason::Expired);
            self.freshness = Freshness::Stale { reasons };
        }
        self.ceiling = self.ceiling.min(evidence.ceiling());
        self.binding = Some(evidence);
        self.bound_validity = Some(validity);
    }

    pub fn blocking_axis(&self) -> Option<BlockingAxis> {
        if self.hidden_existence { return Some(BlockingAxis::HiddenExistence); }
        if let Visibility::Redacted { lanes } = &self.visibility { return Some(BlockingAxis::Visibility(lanes.clone())); }
        match &self.observability {
            Observability::NotObservable { reasons } => return Some(BlockingAxis::Observability(reasons.clone())),
            Observability::NotApplicable => return Some(BlockingAxis::NotApplicable),
            _ => {},
        }
        if let Conflict::Conflicted { sources } = &self.conflict { return Some(BlockingAxis::Conflict(sources.clone())); }
        if let Freshness::Stale { reasons } = &self.freshness { return Some(BlockingAxis::Freshness(reasons.clone())); }
        match self.knowledge {
            Knowledge::Unknown | Knowledge::Indeterminate => Some(BlockingAxis::Knowledge(self.knowledge)),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum BlockingAxis {
    HiddenExistence,
    Visibility(BTreeSet<ScopeId>),
    Observability(BTreeSet<NotObservableReason>),
    NotApplicable,
    Conflict(BTreeSet<ClaimId>),
    Freshness(BTreeSet<StaleReason>),
    Knowledge(Knowledge),
}
impl BlockingAxis {
    pub const fn refusal_code(&self) -> Option<RefusalCode> {
        match self {
            Self::Observability(_) => Some(RefusalCode::NotObservable),
            Self::Conflict(_) => Some(RefusalCode::Conflicted),
            Self::Freshness(_) => Some(RefusalCode::Stale),
            Self::Knowledge(Knowledge::Unknown) => Some(RefusalCode::NoClaimInDomain),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RenderMetadata {
    vintage: String,
    uncertainty: String,
}
impl RenderMetadata {
    pub fn vintage(&self) -> &str { &self.vintage }
    pub fn uncertainty(&self) -> &str { &self.uncertainty }
    pub fn new(vintage: impl Into<String>, uncertainty: impl Into<String>) -> Result<Self, ClaimError> {
        let value = Self { vintage: vintage.into(), uncertainty: uncertainty.into() };
        if value.vintage.is_empty() || value.uncertainty.is_empty() || value.vintage.len() > 4096 || value.uncertainty.len() > 4096 {
            return Err(ClaimError::invalid("render", "vintage and uncertainty must be explicit bounded text"));
        }
        Ok(value)
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Rendered<T> {
    Value { value: T, anchor: RuntimeId, metadata: RenderMetadata, finality: Finality, qualification_restrictions: BTreeSet<QualificationRestriction>, knowledge: Knowledge, ceiling: Ceiling },
    State { blocking: BlockingAxis },
    NotFound,
}
/// The single G-EXEC gate. Suppressed variants contain no numeric payload.
/// A missing payload does not prove that a known record is absent: its blocking
/// state still renders, or it remains unknown if no value was materialized.
pub fn render<T>(value: Option<T>, state: Option<&ClaimState>, metadata: RenderMetadata) -> Rendered<T> {
    let Some(state) = state else { return Rendered::NotFound; };
    match state.blocking_axis() {
        Some(BlockingAxis::HiddenExistence) => Rendered::NotFound,
        Some(blocking) => Rendered::State { blocking },
        None => match value {
            Some(value) => Rendered::Value { value, anchor: state.cut.anchor.clone(), metadata, finality: state.finality.clone(), qualification_restrictions: state.restrictions.clone(), knowledge: state.knowledge, ceiling: state.ceiling },
            None => Rendered::State { blocking: BlockingAxis::Knowledge(Knowledge::Unknown) },
        },
    }
}

