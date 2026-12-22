//! Admitted, finite acquisition plans over the shared source and host guards.
//!
//! Preparing a plan performs no request. Dispatch spends the existing governor's
//! budget only after a fresh check of the exact admitted request. The service
//! still owns the epoch lock, persistence and actual HTTPS transport.

use crate::{
    AcquisitionAction, AdmissionView, CatalogPin, EndpointTarget, HarvestError, SourceAdmission,
    SourceCatalog, SourceOperation, SourcePolicy, SourcePolicyPin, SourceRefusal, SourceRequest,
    governor::{GovernedDispatch, Governor, PipelineDay},
    identity::Encoder,
};
use fpline_claim::{ClaimError, Label, Projected, ScopeId, ViewContext};
use fpline_core::{Digest, WorldId, hash::hash};
use fpline_time::{Instant, TimeInterval};
use std::collections::BTreeMap;
use std::fmt;

pub const MAX_PLAN_REQUESTS: usize = 256;
pub const MAX_PLAN_SLOTS: u64 = 65_536;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HarvestCadence {
    Once,
    EverySeconds(u64),
}

/// Validator state is supplied by the response owner. This policy alone cannot
/// invent a validator or authorize reusing one for another source or endpoint.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ConditionalGet {
    Disabled,
    IfAvailable,
}

/// Caller-authored intent, not an admission. Every concrete URL must already
/// have an exact SourceRequest and satisfy its source's ordinary permissions.
#[derive(Clone)]
pub struct HarvestPlanSpec {
    pub dataset: ScopeId,
    pub action: AcquisitionAction,
    pub window: TimeInterval,
    pub cadence: HarvestCadence,
    pub coordinate: String,
    pub generation: u64,
    pub client: String,
    pub governor_config: Digest,
    pub conditional_get: ConditionalGet,
    pub requests: Vec<SourceRequest>,
}
impl fmt::Debug for HarvestPlanSpec {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HarvestPlanSpec").finish_non_exhaustive()
    }
}

#[derive(Clone)]
struct PlannedRequest {
    request: SourceRequest,
    admission: SourceAdmission,
    endpoint: String,
}

/// Immutable plan with real source admissions. Its identity excludes the
/// preparation clock, so preparing the same intent again cannot reset attempts.
#[derive(Clone)]
pub struct HarvestPlan {
    spec: HarvestPlanSpec,
    index: Option<crate::ebb_ioc::Posting>,
    requests: BTreeMap<Digest, PlannedRequest>,
    initial: Digest,
    fingerprint: Digest,
    idempotency_key: String,
    catalog: CatalogPin,
    source_policy: SourcePolicyPin,
    disclosure_epoch: u64,
    disclosure_policy: Digest,
    disclosure_use: Digest,
    label: Label,
    source_format: String,
    slots: u64,
}
impl fmt::Debug for HarvestPlan {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HarvestPlan").finish_non_exhaustive()
    }
}

impl HarvestPlan {
    pub fn prepare(
        spec: HarvestPlanSpec,
        catalog: &SourceCatalog,
        policy: &SourcePolicy,
        context: &ViewContext<'_>,
    ) -> Result<Projected<Result<Self, HarvestError>>, ClaimError> {
        Self::prepare_scoped(spec, catalog, policy, context, None)
    }

    /// Only the D-11 adapter binds a posting. Its layout, operator,
    /// quarter and endpoint set are committed by the plan coordinate.
    pub(crate) fn prepare_scoped(
        spec: HarvestPlanSpec,
        catalog: &SourceCatalog,
        policy: &SourcePolicy,
        context: &ViewContext<'_>,
        index: Option<crate::ebb_ioc::Posting>,
    ) -> Result<Projected<Result<Self, HarvestError>>, ClaimError> {
        let Some(first) = spec.requests.first() else {
            return Ok(Projected::Visible(Err(invalid(
                "a plan needs a concrete initial request",
            ))));
        };
        if spec.requests.len() > MAX_PLAN_REQUESTS {
            return Ok(Projected::Visible(Err(invalid(
                "request allowlist exceeds its bound",
            ))));
        }
        // These compare only caller-supplied structure, before inspecting any
        // current source state. A single world/material/sender scope permits
        // one complete guard for every later plan diagnostic.
        if spec
            .requests
            .iter()
            .any(|request| !same_scope(first, request))
        {
            return Ok(Projected::Visible(Err(invalid(
                "all requests must retain one source, world, sender, credential and material scope",
            ))));
        }
        let (slots, initial, source_format) =
            match catalog.guard_request(first, policy, context, None, |_| {
                if (first.primary().source_key() == crate::ebb_ioc::SOURCE) != index.is_some() {
                    return Err(SourceRefusal::TermsUnresolved.into());
                }
                validate_spec(&spec, catalog, policy)
            })? {
                Projected::NotFound | Projected::Redacted { .. } => return Ok(Projected::NotFound),
                Projected::Visible(Err(error)) => return Ok(Projected::Visible(Err(error))),
                Projected::Visible(Ok(value)) => value,
            };

        let mut requests = BTreeMap::new();
        let mut original = None;
        for request in &spec.requests {
            let admission = match catalog.admit(request, policy, context)? {
                Projected::NotFound | Projected::Redacted { .. } => return Ok(Projected::NotFound),
                Projected::Visible(Err(error)) => return Ok(Projected::Visible(Err(error))),
                Projected::Visible(Ok(value)) => value,
            };
            let view = match admission.project(catalog, policy, context)? {
                Projected::NotFound | Projected::Redacted { .. } => return Ok(Projected::NotFound),
                Projected::Visible(Err(error)) => return Ok(Projected::Visible(Err(error))),
                Projected::Visible(Ok(value)) => value,
            };
            if request.fingerprint() == initial {
                original = Some(view.clone());
            }
            requests.insert(
                request.fingerprint(),
                PlannedRequest {
                    request: request.clone(),
                    admission,
                    endpoint: view.data.endpoint,
                },
            );
        }
        let original = original.expect("validated initial request has an admission");
        let idempotency_key = format!(
            "fpline1:{}:harvest:{}:{}:{}:g{}",
            original.data.world,
            original.data.source_key,
            spec.dataset.as_str(),
            spec.coordinate,
            spec.generation,
        );
        let fingerprint = match plan_identity(
            &spec,
            &requests,
            &original,
            &source_format,
            &idempotency_key,
        ) {
            Ok(value) => value,
            Err(error) => return Ok(Projected::Visible(Err(error))),
        };
        Ok(Projected::Visible(Ok(Self {
            spec,
            index,
            requests,
            initial,
            fingerprint,
            idempotency_key,
            catalog: original.data.catalog,
            source_policy: original.data.source_policy,
            disclosure_epoch: original.data.disclosure_epoch,
            disclosure_policy: original.data.disclosure_policy,
            disclosure_use: original.data.disclosure_use,
            label: original.data.label,
            source_format,
            slots,
        })))
    }

    pub fn index(&self) -> Option<&crate::ebb_ioc::Posting> {
        self.index.as_ref()
    }

    pub fn fingerprint(&self) -> Digest {
        self.fingerprint
    }
    /// The exact admitted client identity, available before a budget is spent.
    pub fn client(&self) -> &str {
        &self.spec.client
    }
    pub fn idempotency_key(&self) -> &str {
        &self.idempotency_key
    }
    pub fn slot_count(&self) -> u64 {
        self.slots
    }

    /// The window is half-open. Slots are fixed relative to its start, never
    /// relative to the latest worker or re-preparation time.
    pub fn scheduled_at(&self, slot: u64) -> Result<Instant, HarvestError> {
        if slot >= self.slots {
            return Err(invalid("slot is outside the finite plan"));
        }
        let offset = match self.spec.cadence {
            HarvestCadence::Once => 0,
            HarvestCadence::EverySeconds(seconds) => slot
                .checked_mul(seconds)
                .ok_or_else(|| invalid("schedule offset overflow"))?,
        };
        let offset = i64::try_from(offset).map_err(|_| invalid("schedule offset overflow"))?;
        self.spec
            .window
            .start()
            .checked_add_seconds(offset)
            .map_err(|_| invalid("schedule instant overflow"))
    }

    /// One declared intent/slot/ordinal has one identity even when a plan is
    /// re-prepared with changed policy or conditional settings. A changed plan
    /// cannot spend the same ordinal again; new work needs a new generation.
    pub fn request_id(&self, slot: u64, attempt: u32) -> Result<Digest, HarvestError> {
        self.scheduled_at(slot)?;
        if u64::from(attempt) >= crate::governor::MAX_ATTEMPTS as u64 {
            return Err(invalid("attempt ordinal exceeds its bound"));
        }
        let mut out = Encoder::new(b"fpline.harvest.planned-attempt/1")?;
        out.text(&self.idempotency_key)?;
        out.number(slot)?;
        out.number(u64::from(attempt))?;
        Ok(out.finish())
    }

    /// Call under the service's source-epoch/state-store lock. A successful
    /// return is a spent, pending reservation; it is not a network receipt.
    #[allow(clippy::too_many_arguments)]
    pub fn dispatch(
        &self,
        request: &SourceRequest,
        slot: u64,
        attempt: u32,
        pipeline_day: Option<PipelineDay>,
        governor: &mut Governor,
        catalog: &SourceCatalog,
        policy: &SourcePolicy,
        context: &ViewContext<'_>,
    ) -> Result<Projected<Result<PlannedDispatch, HarvestError>>, ClaimError> {
        self.dispatch_scoped(request, slot, attempt, pipeline_day, governor, catalog, policy, context, None)
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn dispatch_scoped(
        &self,
        request: &SourceRequest,
        slot: u64,
        attempt: u32,
        pipeline_day: Option<PipelineDay>,
        governor: &mut Governor,
        catalog: &SourceCatalog,
        policy: &SourcePolicy,
        context: &ViewContext<'_>,
        queued: Option<&crate::archive::Selection<'_>>,
    ) -> Result<Projected<Result<PlannedDispatch, HarvestError>>, ClaimError> {
        let anchor = &self.requests[&self.initial];
        let selected = match catalog.guard_request(
            &anchor.request,
            policy,
            context,
            Some(&self.label),
            |_| {
                if self.catalog != catalog.pin()
                    || self.source_policy != policy.pin()
                    || self.disclosure_epoch != context.policy.epoch()
                    || self.disclosure_policy != context.policy.digest()
                    || self.disclosure_use != crate::identity::context(context)?
                {
                    return Err(SourceRefusal::TermsUnresolved.into());
                }
                if governor.config().fingerprint() != self.spec.governor_config {
                    return Err(invalid(
                        "governor configuration differs from the admitted plan",
                    ));
                }
                let selected = self
                    .requests
                    .get(&request.fingerprint())
                    .ok_or_else(|| invalid("request is absent from the exact plan allowlist"))?;
                if let Some(posting) = &self.index {
                    if pipeline_day.as_ref().map(|d| d.pipeline.as_str()) != Some(posting.operator().as_str()) {
                        return Err(SourceRefusal::GrantConditionsExceeded.into());
                    }
                    posting.check(request, &crate::ebb_ioc::Access { catalog, policy, context })
                        .map_err(crate::ebb_ioc::Error::acquisition)?;
                }
                let action = selected
                    .request
                    .spec
                    .action
                    .expect("validated acquisition action");
                if (attempt == 0 && request.fingerprint() != self.initial)
                    || (attempt > 0
                        && !matches!(
                            action,
                            AcquisitionAction::Retry | AcquisitionAction::Redirect
                        ))
                {
                    return Err(invalid(
                        "attempt ordinal does not match the admitted action",
                    ));
                }
                let scheduled_at = self.scheduled_at(slot)?;
                if !self.spec.window.contains(context.viewer.at())
                    || context.viewer.at() < scheduled_at
                {
                    return Err(invalid("dispatch is outside its due slot or plan window"));
                }
                let request_id = self.request_id(slot, attempt)?;
                if attempt > 0 && !governor.completed(self.request_id(slot, attempt - 1)?) {
                    return Err(invalid("the preceding attempt has no recorded completion"));
                }
                Ok((selected, scheduled_at, request_id, action))
            },
        )? {
            Projected::NotFound | Projected::Redacted { .. } => return Ok(Projected::NotFound),
            Projected::Visible(Err(error)) => return Ok(Projected::Visible(Err(error))),
            Projected::Visible(Ok(value)) => value,
        };
        let (selected, scheduled_at, request_id, action) = selected;
        match selected.admission.project(catalog, policy, context)? {
            Projected::NotFound | Projected::Redacted { .. } => return Ok(Projected::NotFound),
            Projected::Visible(Err(error)) => return Ok(Projected::Visible(Err(error))),
            Projected::Visible(Ok(_)) => {}
        }
        let governed = match governor.dispatch_scoped(
            catalog,
            policy,
            &selected.request,
            request_id,
            pipeline_day,
            context,
            queued,
        )? {
            Projected::NotFound | Projected::Redacted { .. } => return Ok(Projected::NotFound),
            Projected::Visible(Err(error)) => return Ok(Projected::Visible(Err(error))),
            Projected::Visible(Ok(value)) => value,
        };
        Ok(Projected::Visible(Ok(PlannedDispatch {
            governed,
            index: self.index.clone(),
            request: selected.request.clone(),
            retained_label: self.label.clone(),
            plan_fingerprint: self.fingerprint,
            idempotency_key: self.idempotency_key.clone(),
            world: selected.request.spec.world.clone(),
            source_key: selected.request.primary().source_key().to_owned(),
            dataset: self.spec.dataset.clone(),
            client: self.spec.client.clone(),
            source_format: self.source_format.clone(),
            conditional_get: self.spec.conditional_get,
            endpoint: selected.endpoint.clone(),
            request_fingerprint: selected.request.fingerprint(),
            slot,
            attempt,
            scheduled_at,
            action,
        })))
    }
}

/// Immutable metadata for one real governor reservation. Raw response bytes,
/// validators and any eventual durable-object witness have separate owners.
#[derive(Clone)]
pub struct PlannedDispatch {
    governed: GovernedDispatch,
    pub(crate) index: Option<crate::ebb_ioc::Posting>,
    request: SourceRequest,
    retained_label: Label,
    plan_fingerprint: Digest,
    idempotency_key: String,
    world: WorldId,
    source_key: String,
    dataset: ScopeId,
    client: String,
    source_format: String,
    conditional_get: ConditionalGet,
    endpoint: String,
    request_fingerprint: Digest,
    slot: u64,
    attempt: u32,
    scheduled_at: Instant,
    action: AcquisitionAction,
}
impl fmt::Debug for PlannedDispatch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PlannedDispatch").finish_non_exhaustive()
    }
}
impl PlannedDispatch {
    pub(crate) fn source_request(&self) -> &SourceRequest {
        &self.request
    }
    pub(crate) fn retained_label(&self) -> &Label {
        &self.retained_label
    }
    pub(crate) fn retain_label(&mut self, label: &Label) -> Result<(), ClaimError> {
        self.retained_label = self.retained_label.join(label)?;
        Ok(())
    }
    pub fn governed(&self) -> &GovernedDispatch {
        &self.governed
    }
    pub fn plan_fingerprint(&self) -> Digest {
        self.plan_fingerprint
    }
    pub fn idempotency_key(&self) -> &str {
        &self.idempotency_key
    }
    pub fn world(&self) -> &WorldId {
        &self.world
    }
    pub fn source_key(&self) -> &str {
        &self.source_key
    }
    pub fn dataset(&self) -> &ScopeId {
        &self.dataset
    }
    pub fn client(&self) -> &str {
        &self.client
    }
    pub fn source_format(&self) -> &str {
        &self.source_format
    }
    pub fn conditional_get(&self) -> ConditionalGet {
        self.conditional_get
    }
    pub fn endpoint(&self) -> &str {
        &self.endpoint
    }
    pub fn request_fingerprint(&self) -> Digest {
        self.request_fingerprint
    }
    pub fn slot(&self) -> u64 {
        self.slot
    }
    pub fn attempt(&self) -> u32 {
        self.attempt
    }
    pub fn scheduled_at(&self) -> Instant {
        self.scheduled_at
    }
    pub fn dispatched_at(&self) -> Instant {
        self.governed.reservation().started_at()
    }
    pub fn action(&self) -> AcquisitionAction {
        self.action
    }
    pub fn revalidate(
        &self,
        catalog: &SourceCatalog,
        policy: &SourcePolicy,
        context: &ViewContext<'_>,
    ) -> Result<Projected<Result<AdmissionView, HarvestError>>, ClaimError> {
        match catalog.guard_request(
            &self.request,
            policy,
            context,
            Some(&self.retained_label),
            |_| Ok(()),
        )? {
            Projected::NotFound | Projected::Redacted { .. } => Ok(Projected::NotFound),
            Projected::Visible(Err(error)) => Ok(Projected::Visible(Err(error))),
            Projected::Visible(Ok(())) => self.governed.revalidate(catalog, policy, context),
        }
    }
}

fn invalid(reason: &'static str) -> HarvestError {
    HarvestError::invalid("harvest_plan", reason)
}

fn same_scope(a: &SourceRequest, b: &SourceRequest) -> bool {
    a.spec.world == b.spec.world
        && a.spec.primary == b.spec.primary
        && a.document == b.document
        && a.sources == b.sources
        && a.manifest == b.manifest
        && a.spec.sender == b.spec.sender
        && a.spec.credential == b.spec.credential
        && a.spec.output_licence == b.spec.output_licence
}

fn key_component(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 256
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
}

fn validate_spec(
    spec: &HarvestPlanSpec,
    catalog: &SourceCatalog,
    policy: &SourcePolicy,
) -> Result<(u64, Digest, String), HarvestError> {
    if !matches!(
        spec.action,
        AcquisitionAction::Fetch | AcquisitionAction::Probe | AcquisitionAction::LinkCheck
    ) {
        return Err(invalid(
            "initial network action must be fetch, probe or link check",
        ));
    }
    if !key_component(spec.dataset.as_str())
        || !key_component(&spec.coordinate)
        || !crate::nonzero(spec.governor_config)
    {
        return Err(invalid(
            "bounded unambiguous dataset/coordinate and governor pin are required",
        ));
    }
    crate::bounded(&spec.client, "harvest_client")?;
    let first = &spec.requests[0];
    if !key_component(first.primary().source_key()) {
        return Err(invalid(
            "source key is not an unambiguous idempotency component",
        ));
    }
    let state = policy
        .states
        .get(first.primary().source_key())
        .ok_or(SourceRefusal::TermsUnresolved)?;
    // The queued dataset becomes part of the dispatch and idempotency key.
    // A route decision for OAC must never authorize a differently named plan.
    if let crate::SourceRoute::EbbArchive { dataset, .. }
        | crate::SourceRoute::CustomerIndex { dataset, .. } = &state.route
        && dataset != &spec.dataset
    {
        return Err(SourceRefusal::TermsUnresolved.into());
    }
    let current = state.current.as_ref().ok_or(SourceRefusal::TermsUnresolved)?;
    if spec.client != current.capture().client {
        return Err(invalid(
            "client must match the current fixed policy-capture client",
        ));
    }
    let slots = match spec.cadence {
        HarvestCadence::Once => 1,
        HarvestCadence::EverySeconds(seconds) => {
            if seconds == 0 || seconds > i64::MAX as u64 {
                return Err(invalid(
                    "cadence must be a positive representable number of seconds",
                ));
            }
            1 + (spec.window.seconds() as u64 - 1) / seconds
        }
    };
    if slots > MAX_PLAN_SLOTS {
        return Err(invalid("finite schedule exceeds its slot bound"));
    }
    let mut initial = None;
    let mut seen = std::collections::BTreeSet::new();
    for request in &spec.requests {
        if request.operation() != SourceOperation::Acquire
            || request.spec.target != EndpointTarget::Data
        {
            return Err(invalid(
                "every planned network request must acquire a Data endpoint",
            ));
        }
        match request.spec.action {
            Some(action) if action == spec.action => {
                if initial.replace(request.fingerprint()).is_some() {
                    return Err(invalid("a plan has exactly one initial request"));
                }
            }
            Some(AcquisitionAction::Retry | AcquisitionAction::Redirect) => {}
            _ => return Err(invalid("allowlist contains a different acquisition action")),
        }
        if !seen.insert(request.fingerprint()) {
            return Err(invalid("duplicate request in allowlist"));
        }
        let endpoint = request.endpoint(catalog)?;
        if !endpoint.text.starts_with("https://") {
            return Err(invalid("planned transport requires canonical HTTPS"));
        }
    }
    let initial = initial.ok_or_else(|| invalid("initial request is absent"))?;
    let format = match &first.document {
        Some(document) => document.format().to_owned(),
        None => catalog.bound_entry(first.primary())?.card.format.clone(),
    };
    Ok((slots, initial, format))
}

fn plan_identity(
    spec: &HarvestPlanSpec,
    requests: &BTreeMap<Digest, PlannedRequest>,
    original: &AdmissionView,
    source_format: &str,
    idempotency_key: &str,
) -> Result<Digest, HarvestError> {
    let mut out = Encoder::new(b"fpline.harvest.plan/1")?;
    out.digest(hash(include_bytes!("plan.rs")))?;
    out.text(idempotency_key)?;
    out.id(&spec.dataset)?;
    out.tag(spec.action as u8)?;
    out.interval(spec.window)?;
    match spec.cadence {
        HarvestCadence::Once => out.tag(0)?,
        HarvestCadence::EverySeconds(seconds) => {
            out.tag(1)?;
            out.number(seconds)?;
        }
    }
    out.text(&spec.coordinate)?;
    out.number(spec.generation)?;
    out.text(&spec.client)?;
    out.text(source_format)?;
    out.digest(spec.governor_config)?;
    out.tag(match spec.conditional_get {
        ConditionalGet::Disabled => 0,
        ConditionalGet::IfAvailable => 1,
    })?;
    out.pin(original.data.catalog)?;
    out.number(original.data.source_policy.epoch)?;
    out.digest(original.data.source_policy.digest)?;
    out.number(original.data.disclosure_epoch)?;
    out.digest(original.data.disclosure_policy)?;
    out.digest(original.data.disclosure_use)?;
    out.count(requests.len())?;
    for (fingerprint, request) in requests {
        out.digest(*fingerprint)?;
        out.text(&request.endpoint)?;
    }
    Ok(out.finish())
}
