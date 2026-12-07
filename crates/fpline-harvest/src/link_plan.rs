use crate::{
    AcquisitionAction, AdmissionView, CatalogPin, EndpointTarget, HarvestError, SourceCatalog, SourceOperation,
    SourcePolicy, SourcePolicyPin, SourceRefusal, SourceRequest, identity::Encoder,
};
use fpline_claim::{ClaimError, Label, Projected, ViewContext};
use fpline_core::{Digest, WorldId, hash::sha256_bytes};
use fpline_time::Instant;

#[derive(Clone, Debug, Eq, PartialEq)]
#[allow(clippy::large_enum_variant, reason = "Preserve the public Attempt variant's by-value AdmissionView")]
pub enum LinkDisposition {
    Attempt { admission: AdmissionView },
    Unattempted { refusal: SourceRefusal },
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LinkCheckEntry {
    pub target: EndpointTarget,
    pub endpoint: String,
    pub disposition: LinkDisposition,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LinkCheckPlanView {
    pub catalog: CatalogPin,
    pub source_policy: SourcePolicyPin,
    pub disclosure_epoch: u64,
    pub disclosure_policy: Digest,
    pub disclosure_use: Digest,
    pub request: Digest,
    pub world: WorldId,
    pub source_key: String,
    pub checked_at: Instant,
    pub entries: Vec<LinkCheckEntry>,
    pub fingerprint: Digest,
}

/// Offline classification only. The actual requester revalidates before every
/// request, including policy endpoints, redirects, retries and registration.
#[derive(Clone)]
pub struct LinkCheckPlan {
    request: SourceRequest,
    view: LinkCheckPlanView,
    label: Label,
    terms_sha256: Option<[u8; 32]>,
    robots_sha256: Option<[u8; 32]>,
}
impl std::fmt::Debug for LinkCheckPlan {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_struct("LinkCheckPlan").finish_non_exhaustive()
    }
}
impl SourceCatalog {
    pub fn link_check_plan(
        &self, request: &SourceRequest, policy: &SourcePolicy, context: &ViewContext<'_>,
    ) -> Result<Projected<Result<LinkCheckPlan, HarvestError>>, ClaimError> {
        self.guard_request(request, policy, context, None, |label| self.plan_links(request, policy, context, label))
    }

    fn plan_links(
        &self, request: &SourceRequest, policy: &SourcePolicy, context: &ViewContext<'_>, label: &Label,
    ) -> Result<LinkCheckPlan, HarvestError> {
        if request.document.is_some() {
            return Err(HarvestError::invalid("link_plan", "catalogue link checks require a catalogue request"));
        }
        if request.operation() != SourceOperation::Acquire {
            return Err(HarvestError::invalid("link_plan", "link checking is an acquisition operation"));
        }
        if policy.catalog != self.pin { return Err(SourceRefusal::TermsUnresolved.into()); }
        let mut entries = Vec::new();
        for target in [EndpointTarget::Data, EndpointTarget::Terms, EndpointTarget::Robots] {
            let mut spec = request.spec.clone();
            spec.action = Some(AcquisitionAction::LinkCheck);
            spec.target = target;
            let candidate = SourceRequest::new(spec)?;
            let endpoint = self.endpoint(candidate.primary(), target, &candidate.spec.parameters)?.text;
            let disposition = match self.evaluate(&candidate, policy, context, label) {
                Ok(admission) => LinkDisposition::Attempt { admission },
                Err(HarvestError::Refused(refusal)) => LinkDisposition::Unattempted { refusal },
                Err(other) => return Err(other),
            };
            entries.push(LinkCheckEntry { target, endpoint, disposition });
        }
        let source_key = request.primary().source_key().to_owned();
        let current = policy.states.get(&source_key).and_then(|state| state.current.as_ref());
        let terms_sha256 = current.map(|documents| documents.terms_sha256);
        let robots_sha256 = current.map(|documents| documents.robots_sha256);
        let disclosure_use = crate::identity::context(context)?;
        let fingerprint = plan_identity(self.pin, policy.pin, context, request, &entries, terms_sha256, robots_sha256)?;
        let view = LinkCheckPlanView {
            catalog: self.pin, source_policy: policy.pin, disclosure_epoch: context.policy.epoch(),
            disclosure_policy: context.policy.digest(), disclosure_use, request: request.digest,
            world: request.spec.world.clone(), source_key, checked_at: context.viewer.at(), entries, fingerprint,
        };
        Ok(LinkCheckPlan { request: request.clone(), view, label: label.clone(), terms_sha256, robots_sha256 })
    }
}
impl LinkCheckPlan {
    /// Revalidate every originally permitted endpoint, then return the immutable
    /// original plan identity used by result attachment. A new plan/attempt set
    /// is prepared with `SourceCatalog::link_check_plan`.
    pub fn project(
        &self, catalog: &SourceCatalog, current: &SourcePolicy, context: &ViewContext<'_>,
    ) -> Result<Projected<Result<LinkCheckPlanView, HarvestError>>, ClaimError> {
        catalog.guard_request(&self.request, current, context, Some(&self.label), |label| {
            if catalog.pin != self.view.catalog || current.pin != self.view.source_policy
                || context.policy.epoch() != self.view.disclosure_epoch
                || context.policy.digest() != self.view.disclosure_policy
                || crate::identity::context(context)? != self.view.disclosure_use
            { return Err(SourceRefusal::TermsUnresolved.into()); }
            let rechecked = catalog.plan_links(&self.request, current, context, label)?;
            for (original, fresh) in self.view.entries.iter().zip(&rechecked.view.entries) {
                if matches!(original.disposition, LinkDisposition::Attempt { .. })
                    && let LinkDisposition::Unattempted { refusal } = &fresh.disposition
                {
                    return Err((*refusal).into());
                }
            }
            Ok(self.view.clone())
        })
    }

    /// Classify an independently recorded result and compute the 24-hour alert
    /// deadline. This emits no obligation, performs no request and proves no
    /// coverage. Policy changes must not suppress detection of a prior attempt's
    /// changed terms; disclosure still rechecks current rights and retained taint.
    pub fn alert_for(
        &self, result: &LinkCheckResult, catalog: &SourceCatalog, current: &SourcePolicy, context: &ViewContext<'_>,
    ) -> Result<Projected<Result<Option<LinkAlert>, HarvestError>>, ClaimError> {
        catalog.guard_request(&self.request, current, context, Some(&self.label), |_| {
            if result.observation.plan != self.view.fingerprint
                || result.observation.recorded_at < self.view.checked_at
                || result.observation.recorded_at > context.viewer.at()
            { return Err(HarvestError::invalid("link_result", "result names a different plan or impossible recorded time")); }
            let row = self.view.entries.iter().find(|entry| entry.target == result.observation.target
                && entry.endpoint == result.observation.endpoint)
                .ok_or_else(|| HarvestError::invalid("link_result", "endpoint is absent from the original plan"))?;
            if !matches!(row.disposition, LinkDisposition::Attempt { .. }) {
                return Err(HarvestError::invalid("link_result", "an unattempted endpoint cannot acquire a result"));
            }
            let reason = match &result.outcome {
                LinkCheckOutcome::TransportFailure => Some(LinkAlertReason::TransportFailure),
                LinkCheckOutcome::Response { status, sha256 } => {
                    if !(200..300).contains(status) { Some(LinkAlertReason::HttpStatus(*status)) }
                    else {
                        match result.observation.target {
                            EndpointTarget::Terms if self.terms_sha256 != Some(*sha256) => Some(LinkAlertReason::TermsChanged),
                            EndpointTarget::Robots if self.robots_sha256 != Some(*sha256) => Some(LinkAlertReason::RobotsChanged),
                            _ => None,
                        }
                    }
                }
            };
            reason.map(|reason| {
                let due_by = result.observation.recorded_at.checked_add_seconds(86_400)
                    .map_err(|_| HarvestError::invalid("alert", "alert deadline overflow"))?;
                Ok(LinkAlert { plan: self.view.fingerprint, source_key: self.view.source_key.clone(),
                    target: result.observation.target, endpoint: result.observation.endpoint.clone(),
                    receipt: result.observation.receipt, recorded_at: result.observation.recorded_at, due_by, reason })
            }).transpose()
        })
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LinkCheckObservation {
    pub plan: Digest,
    pub target: EndpointTarget,
    pub endpoint: String,
    pub recorded_at: Instant,
    pub receipt: Digest,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum LinkCheckOutcome {
    TransportFailure,
    Response { status: u16, sha256: [u8; 32] },
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LinkCheckResult { observation: LinkCheckObservation, outcome: LinkCheckOutcome }
impl LinkCheckResult {
    pub fn from_received_response(
        observation: LinkCheckObservation, status: u16, bytes: &[u8],
    ) -> Result<Self, HarvestError> {
        validate_observation(&observation)?;
        if !(100..=599).contains(&status) || bytes.len() > crate::MAX_POLICY_BYTES {
            return Err(HarvestError::invalid("link_result", "invalid status or oversized received body"));
        }
        Ok(Self { observation, outcome: LinkCheckOutcome::Response { status, sha256: sha256_bytes(bytes) } })
    }
    pub fn transport_failure(observation: LinkCheckObservation) -> Result<Self, HarvestError> {
        validate_observation(&observation)?;
        Ok(Self { observation, outcome: LinkCheckOutcome::TransportFailure })
    }
    pub fn observation(&self) -> &LinkCheckObservation { &self.observation }
    pub fn outcome(&self) -> &LinkCheckOutcome { &self.outcome }
}
fn validate_observation(observation: &LinkCheckObservation) -> Result<(), HarvestError> {
    if !crate::nonzero(observation.receipt) || !crate::nonzero(observation.plan)
        || crate::url::Url::parse(&observation.endpoint)?.text != observation.endpoint
    { return Err(HarvestError::invalid("link_result", "exact endpoint, plan and capture receipt are required")); }
    Ok(())
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum LinkAlertReason { TransportFailure, HttpStatus(u16), TermsChanged, RobotsChanged }
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LinkAlert {
    pub plan: Digest,
    pub source_key: String,
    pub target: EndpointTarget,
    pub endpoint: String,
    pub receipt: Digest,
    pub recorded_at: Instant,
    pub due_by: Instant,
    pub reason: LinkAlertReason,
}

fn plan_identity(
    catalog: CatalogPin, policy: SourcePolicyPin, context: &ViewContext<'_>, request: &SourceRequest,
    entries: &[LinkCheckEntry], terms_sha256: Option<[u8; 32]>, robots_sha256: Option<[u8; 32]>,
) -> Result<Digest, HarvestError> {
    let mut out = Encoder::new(b"fpline.source-link-plan/1")?;
    out.pin(catalog)?; out.number(policy.epoch)?; out.digest(policy.digest)?;
    out.number(context.policy.epoch())?; out.digest(context.policy.digest())?;
    out.digest(crate::identity::context(context)?)?; out.digest(request.digest)?;
    out.at(context.viewer.at())?;
    for hash in [terms_sha256, robots_sha256] {
        match hash { Some(hash) => { out.tag(1)?; out.bytes(&hash)?; }, None => out.tag(0)? }
    }
    out.count(entries.len())?;
    for entry in entries {
        out.tag(entry.target as u8)?; out.text(&entry.endpoint)?;
        match &entry.disposition {
            LinkDisposition::Attempt { admission } => { out.tag(1)?; out.digest(admission.fingerprint)?; }
            LinkDisposition::Unattempted { refusal } => { out.tag(0)?; out.number(u64::from(refusal.number()))?; }
        }
    }
    Ok(out.finish())
}
