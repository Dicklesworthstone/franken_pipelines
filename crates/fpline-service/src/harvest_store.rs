//! Durable governed acquisition using the authority owner's existing stores.
//!
//! This adapter does not open a second ledger writer or perform HTTP. A transport
//! receives a request only after its spent reservation is durable. Recovered
//! pending requests are never redispatched or refunded. Raw bytes are acquisition
//! evidence, not a FilingAct, a publisher timestamp or publication permission.

#[path = "harvest_codec.rs"]
mod codec;
#[path = "harvest_feed.rs"]
mod feed;
#[cfg(feature = "m1")]
#[path = "harvest_ioc.rs"]
mod ioc;
pub use feed::{CaptureCut, CapturedFilingDocument, CapturedSourceEvidence, DocumentWork, DocumentWorkState};
pub(crate) use feed::{material_binding_bytes, material_binding_reference, verify_capture_evidence, verify_material_binding};
#[path = "harvest_input.rs"]
mod input;
pub(crate) use input::{RetainedSourceInput, VerifiedSourceInput, retain_source_input,
    guard_source_inputs, project_source_inputs, encode_source_input, decode_source_input, source_input_checked_at,
    reference_at_cut, source_at_cut};

use std::{collections::{BTreeMap, BTreeSet}, fmt, io::Read};
use fpline_claim::{
    ClaimError, DisclosureForm, Existence, GuardedOutput, Label, Projected, Recipient,
    RightsManifest, ScopeId, SourceRights, SourceSha256, ViewContext, guard,
};
use fpline_core::{Digest, WorldId, hash::{hash, sha256_bytes}};
use fpline_envelope::JsonValue;
use fpline_harvest::{
    archive::{DuePage, ExpiredPage, Selection, scan_due},
    AcquisitionAction, AdmissionView, HarvestError, HarvestPlan, SourceCatalog,
    SourceOperation, SourcePolicy, SourceRequest,
    governor::{BudgetRequest, Governor, GovernorConfig, GovernorError, PipelineDay, TransportOutcome},
    response::{CompletedResponse, PreparedRequest, RawMetadata, ReceivedResponse, ResponseDisposition,
        storage::RepresentationSnapshot},
};
use fpline_ledger::{ContextId, ContextRef, DeltaRecord, HeadWitness, LedgerError, LedgerStore};
use fpline_object::{CasError, CasStore};
use fpline_runtime::storage::DurabilityClass;
use fpline_time::{Instant, TimeEvidence};

const EVENT_KIND: &str = "harvest.store.event";
const BEFORE_KIND: &str = "harvest.store.governor.before";
const AFTER_KIND: &str = "harvest.store.governor.after";
const RAW_KIND: &str = "harvest.store.raw";
const TERMINATION_KIND: &str = "harvest.store.termination";
const LANE: &str = "harvest";

/// One persisted budget owner. A different principal, world or producer cannot
/// reopen these records as a fresh governor. Code revisions may advance.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CaptureScope {
    pub world: WorldId,
    pub principal: ScopeId,
    pub producer: String,
    pub code_revision: String,
    pub stack_lock_digest: Digest,
}

#[derive(Debug)]
pub enum CaptureError {
    Claim(ClaimError), Harvest(HarvestError), Governor(GovernorError),
    Ledger(LedgerError), Cas(CasError),
    Feed(fpline_harvest::ecollection::FeedError),
    AvailabilityLookahead,
    Invalid(&'static str), Integrity(&'static str), Conflict(&'static str),
    ScopeMismatch, Stopped,
    /// Source state committed, but its owner could not reconcile the supervisor
    /// or publish a served anchor. Reconcile before exposing a new cut.
    Publication(String),
}
impl fmt::Display for CaptureError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Claim(e) => e.fmt(f), Self::Harvest(e) => e.fmt(f),
            Self::Governor(e) => e.fmt(f), Self::Ledger(e) => e.fmt(f), Self::Cas(e) => e.fmt(f),
            Self::Feed(e) => e.fmt(f),
            Self::AvailabilityLookahead => f.write_str("208 AvailabilityLookahead"),
            Self::Invalid(s) | Self::Integrity(s) | Self::Conflict(s) => f.write_str(s),
            Self::ScopeMismatch => f.write_str("capture store ownership or governor configuration differs"),
            Self::Stopped => f.write_str("capture publication stopped; reopen the authority stores to reconcile"),
            Self::Publication(detail) => write!(f, "capture committed but owner reconciliation failed: {detail}"),
        }
    }
}
impl std::error::Error for CaptureError {}
macro_rules! from_error {
    ($source:ty, $variant:ident) => {
        impl From<$source> for CaptureError { fn from(e: $source) -> Self { Self::$variant(e) } }
    };
}
from_error!(ClaimError, Claim);
from_error!(HarvestError, Harvest);
from_error!(GovernorError, Governor);
from_error!(LedgerError, Ledger);
from_error!(CasError, Cas);
from_error!(fpline_harvest::ecollection::FeedError, Feed);

/// Selects one committed source capture, even when its bytes are shared in CAS.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RawHandle {
    pub request_id: Digest,
    pub source_sha256: SourceSha256,
    pub cas_root: Digest,
    pub content_digest: Digest,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CaptureDisposition {
    Response(ResponseDisposition),
    /// An observed response could not safely complete this reservation. It
    /// remains spent and pending; this is never a fabricated transport failure.
    Uncertain,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CaptureReceipt {
    pub request_id: Digest,
    pub plan: Digest,
    pub committed: ContextRef,
    pub disposition: CaptureDisposition,
    pub status: Option<u16>,
    pub received_bytes: u64,
    pub retrieved_at: Instant,
    pub admission: Digest,
    pub observation: Option<Digest>,
    pub raw: Option<RawHandle>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PendingCapture {
    pub request_id: Digest,
    pub plan: Digest,
    pub reserved: ContextRef,
    pub dispatched_at: Instant,
}

pub const MAX_TERMINATION_EVIDENCE_BYTES: usize = 65_536;
pub const MAX_INVOCATION_SECONDS: i64 = 3_600;

/// An actual terminal observation from the transport owner. A timer firing, a
/// missing response or a harvester restart is deliberately not a terminal kind.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum InvocationEnd {
    /// The send/read operation returned and its connection has been closed.
    TransportReturned,
    /// The finite client process exited and its owner observed that exit.
    ProcessExited { code: u8 },
    /// The owner observed/reaped the client after termination by this signal.
    ProcessReaped { signal: u8 },
}

/// Source-owner handoff for one finite invocation that has actually ended.
/// `evidence` is the owner's retained execution/termination receipt, never a
/// timeout estimate. The owner must bind the invocation to this exact durable
/// reservation and stop/reap it before constructing this report. This API does
/// not inspect another process or authenticate an external transport receipt.
pub struct TerminatedInvocation {
    pub request_id: Digest,
    pub reserved: ContextRef,
    pub invocation: Digest,
    pub started_at: Instant,
    pub deadline: Instant,
    pub ended_at: Instant,
    pub end: InvocationEnd,
    pub evidence: Vec<u8>,
}
impl fmt::Debug for TerminatedInvocation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TerminatedInvocation").field("request_id", &self.request_id)
            .field("invocation", &self.invocation).field("end", &self.end).finish_non_exhaustive()
    }
}

/// An uncertain acquisition remains uncertain after reconciliation. This
/// receipt only proves the recorded budget transition and retained owner
/// termination evidence; it admits no raw bytes and advances no coverage.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReconciledCapture {
    pub request_id: Digest,
    pub plan: Digest,
    pub reserved: ContextRef,
    pub prior_observation: Option<ContextRef>,
    pub committed: ContextRef,
    pub invocation: Digest,
    pub evidence_digest: Digest,
    pub ended_at: Instant,
    pub retry_not_before: Instant,
}

/// A non-cloneable transport handoff. Only a newly committed reservation can
/// construct this value; replay returns a receipt or a pending disposition.
pub struct DurableRequest {
    prepared: PreparedRequest,
    request: SourceRequest,
    reserved: ContextRef,
}
impl DurableRequest {
    pub fn prepared(&self) -> &PreparedRequest { &self.prepared }
    pub fn request_id(&self) -> Digest { self.prepared.dispatch().governed().reservation().request_id() }
    pub fn reserved(&self) -> ContextRef { self.reserved }
}
impl fmt::Debug for DurableRequest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DurableRequest").field("request_id", &self.request_id()).finish_non_exhaustive()
    }
}
#[derive(Debug)]
pub enum PrepareOutcome {
    Dispatch(DurableRequest), Recorded(CaptureReceipt), Pending(PendingCapture),
    Reconciled(ReconciledCapture),
}

/// Expiry evidence and deferrals survive even when no new dispatch is due.
#[derive(Debug)]
pub struct ArchiveTurn {
    pub expired: Vec<ExpiredPage>,
    pub reserved: Vec<Digest>,
    pub outcome: Option<PrepareOutcome>,
}

pub struct CapturedBytes {
    bytes: Vec<u8>, metadata: RawMetadata, receipt: CaptureReceipt,
    evidence: CapturedSourceEvidence,
}
impl CapturedBytes {
    pub fn bytes(&self) -> &[u8] { &self.bytes }
    pub fn metadata(&self) -> &RawMetadata { &self.metadata }
    pub fn receipt(&self) -> &CaptureReceipt { &self.receipt }
}
impl fmt::Debug for CapturedBytes {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { f.debug_struct("CapturedBytes").finish_non_exhaustive() }
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct PolicyPins { catalog_epoch: u64, catalog: Digest, source_epoch: u64, source: Digest, disclosure_epoch: u64, disclosure: Digest }
impl PolicyPins {
    fn current(catalog: &SourceCatalog, policy: &SourcePolicy, context: &ViewContext<'_>) -> Self {
        Self { catalog_epoch: catalog.pin().epoch, catalog: catalog.pin().digest,
            source_epoch: policy.pin().epoch, source: policy.pin().digest,
            disclosure_epoch: context.policy.epoch(), disclosure: context.policy.digest() }
    }
    fn follows(&self, old: &Self) -> bool {
        [(self.catalog_epoch, self.catalog, old.catalog_epoch, old.catalog),
         (self.source_epoch, self.source, old.source_epoch, old.source),
         (self.disclosure_epoch, self.disclosure, old.disclosure_epoch, old.disclosure)]
            .iter().all(|(epoch, digest, old_epoch, old_digest)| epoch > old_epoch || (epoch == old_epoch && digest == old_digest))
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct SourceBinding { key: String, artifact: String, rights: SourceRights }
#[derive(Clone, Debug, Eq, PartialEq)]
struct AdmissionRecord {
    fingerprint: Digest, request: Digest, world: WorldId, source: String, endpoint: String,
    rights: RightsManifest, label: Label, sources: Vec<SourceBinding>, evidence: JsonValue,
}
impl AdmissionRecord {
    fn new(view: &AdmissionView, label: Label) -> Self {
        Self { fingerprint: view.fingerprint, request: view.data.request, world: view.data.world.clone(),
            source: view.data.source_key.clone(), endpoint: view.data.endpoint.clone(),
            rights: view.data.rights.clone(), label,
            sources: view.data.sources.iter().map(|s| SourceBinding { key: s.source_key().into(), artifact: s.artifact_scope().into(), rights: s.rights() }).collect(),
            evidence: codec::admission_evidence(view) }
    }
    fn same_material(&self, view: &AdmissionView) -> bool {
        self.world == view.data.world && self.source == view.data.source_key && self.endpoint == view.data.endpoint
            && self.rights == view.data.rights
            && self.sources == view.data.sources.iter().map(|s| SourceBinding { key: s.source_key().into(), artifact: s.artifact_scope().into(), rights: s.rights() }).collect::<Vec<_>>()
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
struct Checkpoint { root: Digest, digest: Digest }
#[derive(Clone, Debug, Eq, PartialEq)]
struct DispatchRecord {
    request_id: Digest, plan: Digest, key: String, slot: u64, attempt: u32,
    scheduled_at: Instant, action: AcquisitionAction, pipeline_day: Option<PipelineDay>,
    validator_scope: Digest, predecessor: Option<Digest>, admission: AdmissionRecord,
}
#[derive(Clone, Debug, Eq, PartialEq)]
struct RawRecord { handle: RawHandle, metadata: RawMetadata, admission: AdmissionRecord }
#[derive(Clone, Debug, Eq, PartialEq)]
struct CompletionRecord {
    request_id: Digest, input: Digest, disposition: CaptureDisposition,
    status: Option<u16>, received_bytes: u64, retrieved_at: Instant, transfer_complete: bool,
    retry_after: Option<String>, observation: Option<Digest>, raw: Option<RawRecord>,
    representation: Option<RepresentationSnapshot>,
}
#[derive(Clone, Debug, Eq, PartialEq)]
struct TerminationRecord {
    request_id: Digest, reserved: ContextRef, invocation: Digest,
    started_at: Instant, deadline: Instant, ended_at: Instant, end: InvocationEnd,
    evidence: Checkpoint,
}
#[derive(Clone, Debug, Eq, PartialEq)]
struct ReconciliationRecord {
    input: Digest, termination: TerminationRecord, prior_observation: Option<ContextRef>,
    admission: AdmissionRecord, retry_not_before: Instant,
}
#[derive(Clone, Debug, Eq, PartialEq)]
enum EventKind { Dispatch(DispatchRecord), Complete(CompletionRecord), Reconcile(ReconciliationRecord), Fence }
#[derive(Clone, Debug, Eq, PartialEq)]
struct Event {
    world: WorldId, principal: ScopeId, producer: String, config: Digest,
    genesis: Instant, at: Instant, policy: PolicyPins, before: Checkpoint, after: Checkpoint, kind: EventKind,
}
impl Event {
    fn subject(&self) -> String {
        match &self.kind { EventKind::Dispatch(d) => d.request_id.to_hex(), EventKind::Complete(c) => c.request_id.to_hex(),
            EventKind::Reconcile(r) => r.termination.request_id.to_hex(), EventKind::Fence => "policy".into() }
    }
    fn raw(&self) -> Option<&RawRecord> { match &self.kind { EventKind::Complete(c) => c.raw.as_ref(), _ => None } }
}
#[derive(Clone)]
struct Recorded<T> { value: T, at: Instant, committed: ContextRef }
#[derive(Clone)]
struct CaptureState {
    governor: Governor, genesis: Instant, at: Instant, policy: Option<PolicyPins>,
    dispatches: BTreeMap<Digest, Recorded<DispatchRecord>>,
    completions: BTreeMap<Digest, Recorded<CompletionRecord>>,
    reconciliations: BTreeMap<Digest, Recorded<ReconciliationRecord>>,
    captures: BTreeMap<Digest, RawRecord>, representations: BTreeMap<Digest, RepresentationSnapshot>,
    plans: BTreeMap<String, Digest>,
}

/// A single budget owner borrowing the same stores used by its service. The
/// borrow prevents simultaneous independent daemon/harvester writer ownership.
pub struct GovernedCaptureStore<'a> {
    ledger: &'a mut LedgerStore, cas: &'a mut CasStore, scope: CaptureScope,
    state: CaptureState, stopped: bool,
}

impl<'a> GovernedCaptureStore<'a> {
    /// Internal transport preflight only; disclosure and same-key semantics
    /// remain in `prepare`. Existing reservations never launch another client.
    pub(crate) fn has_reserved_request(&self, request_id: Digest) -> bool {
        self.state.dispatches.contains_key(&request_id)
    }

    /// Scan every harvest record in CELL-SRC. Scope changes refuse; they cannot
    /// reset spent host tokens or abandon another owner's pending requests.
    pub fn recover(
        ledger: &'a mut LedgerStore, cas: &'a mut CasStore, scope: CaptureScope,
        config: GovernorConfig, initial_at: Instant,
    ) -> Result<Self, CaptureError> {
        if scope.producer.is_empty() || scope.producer.len() > 1024 || scope.code_revision.is_empty() {
            return Err(CaptureError::Invalid("capture owner and code revision are required"));
        }
        if ledger.is_degraded(ContextId::CellSrc).is_some() { return Err(CaptureError::Stopped); }
        if ledger.writer_owner(ContextId::CellSrc).is_some_and(|owner| owner != scope.producer) { return Err(CaptureError::ScopeMismatch); }
        let mut state = CaptureState::empty(config.clone(), initial_at);
        let mut found = false;
        for batch in ledger.batches_for(ContextId::CellSrc) {
            let events = batch.deltas.iter().filter(|d| d.kind == EVENT_KIND).collect::<Vec<_>>();
            if events.is_empty() {
                if batch.deltas.iter().any(|d| d.kind.starts_with("harvest.store.")) { return Err(CaptureError::Integrity("orphan harvest auxiliary record")); }
                continue;
            }
            if events.len() != 1 { return Err(CaptureError::Integrity("one capture transition must occupy one batch")); }
            let delta = events[0];
            let root = delta.cas_root.ok_or(CaptureError::Integrity("capture record has no CAS root"))?;
            let (_, bytes) = cas.get_verified(root)?;
            if bytes != delta.payload { return Err(CaptureError::Integrity("capture record differs from committed CAS bytes")); }
            let event = codec::decode(&bytes)?;
            if event.world != scope.world || event.principal != scope.principal || event.producer != scope.producer
                || event.config != config.fingerprint() { return Err(CaptureError::ScopeMismatch); }
            if batch.producer != event.producer || batch.record_time.observed_at() != event.at
                || delta.subject != event.subject() || batch.deltas != event_deltas(&event, root, bytes)
            { return Err(CaptureError::Integrity("capture batch does not bind its complete transition")); }
            if !found { state = CaptureState::empty(config.clone(), event.genesis); found = true; }
            state.apply(&event, ContextRef { context: ContextId::CellSrc, seq: batch.seq, digest: batch.digest() }, cas)?;
        }
        Ok(Self { ledger, cas, scope, state, stopped: false })
    }

    /// Persist a newer actual policy snapshot even when a request under it is
    /// denied. The owner calls this under the same admission/state lock as its
    /// policy update. Older epochs can never reopen the captured history.
    pub fn record_policy_fence(&mut self, catalog: &SourceCatalog, policy: &SourcePolicy,
        context: &ViewContext<'_>, time: TimeEvidence) -> Result<(), CaptureError> {
        self.check_mutation(context, time)?;
        let pins = PolicyPins::current(catalog, policy, context);
        self.check_policy(&pins)?;
        if self.state.policy.as_ref() == Some(&pins) { return Ok(()); }
        self.persist(EventKind::Fence, self.state.governor.clone(), pins, time)?;
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn prepare(&mut self, plan: &HarvestPlan, request: &SourceRequest, slot: u64, attempt: u32,
        pipeline_day: Option<PipelineDay>, catalog: &SourceCatalog, policy: &SourcePolicy,
        context: &ViewContext<'_>, time: TimeEvidence) -> Result<Projected<PrepareOutcome>, CaptureError> {
        self.prepare_scoped(plan, request, slot, attempt, pipeline_day, catalog, policy, context, time, None)
    }

    /// BD-068. Under the same policy lock as prepare, select from the owner's
    /// admitted archive schedule against the recovered, persisted governor.
    /// No transport or durable reservation exists for skipped pages.
    pub fn prepare_archive(&mut self, pages: &[DuePage<'_>], catalog: &SourceCatalog,
        policy: &SourcePolicy, context: &ViewContext<'_>, time: TimeEvidence)
        -> Result<Projected<ArchiveTurn>, CaptureError> {
        self.check_mutation(context, time)?;
        self.check_policy(&PolicyPins::current(catalog, policy, context))?;
        if !matches!(guard_capture_history(self.ledger, &self.scope.world, &self.scope.principal, context)?,
            Projected::Visible(())) { return Ok(Projected::NotFound); }
        let scan = scan_due(pages, &self.state.governor, time.observed_at())?;
        let outcome = if let Some(selection) = scan.next {
            let page = selection.page();
            match self.prepare_scoped(page.plan, page.request, page.slot, page.attempt, Some(page.day.clone()),
                catalog, policy, context, time, Some(selection))? {
                Projected::Visible(outcome) => Some(outcome),
                _ => return Ok(Projected::NotFound),
            }
        } else { None };
        Ok(Projected::Visible(ArchiveTurn { expired: scan.expired, reserved: scan.reserved, outcome }))
    }

    #[allow(clippy::too_many_arguments)]
    fn prepare_scoped(&mut self, plan: &HarvestPlan, request: &SourceRequest, slot: u64, attempt: u32,
        pipeline_day: Option<PipelineDay>, catalog: &SourceCatalog, policy: &SourcePolicy,
        context: &ViewContext<'_>, time: TimeEvidence, queued: Option<Selection<'_>>)
        -> Result<Projected<PrepareOutcome>, CaptureError> {
        self.check_mutation(context, time)?;
        let pins = PolicyPins::current(catalog, policy, context);
        self.check_policy(&pins)?;
        let Some(view) = visible(catalog.admit(request, policy, context)?)? else { return Ok(Projected::NotFound); };
        let Some(view) = visible(view.project(catalog, policy, context)?)? else { return Ok(Projected::NotFound); };
        let id = plan.request_id(slot, attempt)?;
        if let Some(old) = self.state.dispatches.get(&id) {
            let old = old.clone();
            if let Some(record) = self.state.reconciliations.get(&id)
                && !matches!(guard_record(&record.value.admission, context, || ())?, Projected::Visible(())) {
                return Ok(Projected::NotFound);
            }
            return flatten(guard_record(&old.value.admission, context, || {
                if old.value.plan != plan.fingerprint() || old.value.key != plan.idempotency_key()
                    || old.value.admission.request != request.fingerprint() || old.value.pipeline_day != pipeline_day
                    || !old.value.admission.same_material(&view)
                { return Err(CaptureError::Conflict("request identity was already committed with different inputs")); }
                if let Some(record) = self.state.reconciliations.get(&id) {
                    return self.state.reconciled_receipt(record).map(PrepareOutcome::Reconciled);
                }
                Ok(match self.state.completions.get(&id) {
                    Some(done) => PrepareOutcome::Recorded(self.state.receipt(done)?),
                    None => PrepareOutcome::Pending(PendingCapture { request_id: id, plan: old.value.plan, reserved: old.committed, dispatched_at: old.at }),
                })
            })?);
        }
        if self.state.plans.get(plan.idempotency_key()).is_some_and(|old| *old != plan.fingerprint()) {
            return Err(CaptureError::Conflict("a committed plan generation cannot change its content"));
        }
        let mut next = self.state.governor.clone();
        let selected = match queued {
            Some(selection) => selection.dispatch(&mut next, catalog, policy, context)?,
            None => plan.dispatch(request, slot, attempt, pipeline_day.clone(), &mut next, catalog, policy, context)?,
        };
        let Some(dispatch) = visible(selected)? else { return Ok(Projected::NotFound); };
        let predecessor = if attempt == 0 { None } else { Some(plan.request_id(slot, attempt - 1)?) };
        let retained = self.state.predecessor_label(predecessor, plan.fingerprint(), plan.idempotency_key(), slot, dispatch.action(), dispatch.endpoint())?;
        let validator_scope = PreparedRequest::storage_scope(&dispatch, context)?;
        let previous = self.state.representations.get(&validator_scope).cloned();
        if let Some(snapshot) = &previous {
            // A later conditional observation may carry stronger restrictions
            // than its original raw bytes. Guard that retained state before
            // diagnosing its backing CAS object or source identity.
            if !matches!(guard(Some(GuardedOutput { world: &self.scope.world, label: &snapshot.label,
                existence: &Existence::ContentOnly, digest: snapshot.binding, rights: request.manifest() }), context, || ())?, Projected::Visible(()))
            { return Ok(Projected::NotFound); }
            let capture = self.state.capture_for_snapshot(snapshot)?;
            let mut usage = context.usage.clone();
            for source in request.manifest().sources() { usage.sources.entry(*source).or_default().byte_objects.insert(capture.handle.content_digest); }
            let replay_context = ViewContext { viewer: context.viewer, policy: context.policy, usage: &usage };
            let Some(replay) = visible(PreparedRequest::project_replay_for_storage(request, catalog, policy, &replay_context)?)?
                else { return Ok(Projected::NotFound); };
            if !capture.admission.same_material(&view) || !capture.admission.same_material(&replay) { return Err(CaptureError::Integrity("validator source binding differs")); }
            let allowed = guard_record(&capture.admission, &replay_context, || self.verify_raw(capture))?;
            if visible(allowed)?.is_none() { return Ok(Projected::NotFound); }
        }
        let Some(prepared) = visible(PreparedRequest::from_committed_storage(dispatch, &retained, previous.as_ref(), catalog, policy, context)?)?
            else { return Ok(Projected::NotFound); };
        let Some((admission, label)) = visible(prepared.project_admission_for_storage(catalog, policy, context)?)?
            else { return Ok(Projected::NotFound); };
        let d = prepared.dispatch();
        let record = DispatchRecord { request_id: id, plan: plan.fingerprint(), key: plan.idempotency_key().into(), slot, attempt,
            scheduled_at: d.scheduled_at(), action: d.action(), pipeline_day, validator_scope, predecessor,
            admission: AdmissionRecord::new(&admission, label) };
        let reserved = self.persist(EventKind::Dispatch(record), next, pins, time)?;
        Ok(Projected::Visible(PrepareOutcome::Dispatch(DurableRequest { prepared, request: request.clone(), reserved })))
    }

    #[allow(clippy::too_many_arguments)]
    pub fn finish_response(&mut self, request: &DurableRequest, response: ReceivedResponse<'_>,
        catalog: &SourceCatalog, policy: &SourcePolicy, context: &ViewContext<'_>, time: TimeEvidence,
    ) -> Result<Projected<CaptureReceipt>, CaptureError> {
        self.check_mutation(context, time)?;
        self.check_request(request)?;
        if self.state.reconciliations.contains_key(&request.request_id()) {
            return Err(CaptureError::Conflict("a reconciled invocation cannot accept later transport evidence"));
        }
        let pins = PolicyPins::current(catalog, policy, context);
        self.check_policy(&pins)?;
        let input = response_input(&response)?;
        if let Some(done) = self.state.completions.get(&request.request_id()) {
            return self.existing_completion(done, input, &request.request, catalog, policy, context);
        }
        let dispatched_at = request.prepared.dispatch().dispatched_at();
        if response.retrieved_at < dispatched_at || response.retrieved_at > context.viewer.at() {
            return Err(CaptureError::Invalid("response observation is outside the reserved time interval"));
        }
        let mut next = self.state.governor.clone();
        let status = Some(response.status);
        let received_bytes = response.body.len() as u64;
        let retrieved_at = response.retrieved_at;
        let transfer_complete = response.transfer_complete;
        // A foreign endpoint must not apply its status/Retry-After to this host.
        let complete = if response.endpoint != request.prepared.dispatch().endpoint() { None }
            else { request.prepared.finish_response(&mut next, response, catalog, policy, context).ok() };
        let record = match complete {
            Some(complete) => self.completed_record(request, complete, input, transfer_complete, catalog, policy, context)?,
            None => CompletionRecord { request_id: request.request_id(), input, disposition: CaptureDisposition::Uncertain,
                status, received_bytes, retrieved_at, transfer_complete, retry_after: None, observation: None, raw: None, representation: None },
        };
        self.persist(EventKind::Complete(record), next, pins, time)?;
        let done = self.state.completions.get(&request.request_id()).ok_or(CaptureError::Integrity("committed completion missing"))?;
        // Account a real observation even when rights were revoked in flight;
        // disclosure of the resulting receipt is independently guarded now.
        self.project_receipt(done, &request.request, catalog, policy, context)
    }

    pub fn finish_failure(&mut self, request: &DurableRequest, failed_at: Instant,
        catalog: &SourceCatalog, policy: &SourcePolicy, context: &ViewContext<'_>, time: TimeEvidence,
    ) -> Result<Projected<CaptureReceipt>, CaptureError> {
        self.check_mutation(context, time)?;
        self.check_request(request)?;
        if self.state.reconciliations.contains_key(&request.request_id()) {
            return Err(CaptureError::Conflict("a reconciled invocation cannot accept later transport evidence"));
        }
        let pins = PolicyPins::current(catalog, policy, context); self.check_policy(&pins)?;
        let mut bytes = b"fpline.harvest.failure-input/1\0".to_vec(); bytes.extend_from_slice(&failed_at.unix_seconds().to_le_bytes());
        let input = hash(&bytes);
        if let Some(done) = self.state.completions.get(&request.request_id()) {
            return self.existing_completion(done, input, &request.request, catalog, policy, context);
        }
        let mut next = self.state.governor.clone();
        let complete = request.prepared.finish_failure(&mut next, failed_at, context)?;
        let record = self.completed_record(request, complete, input, false, catalog, policy, context)?;
        self.persist(EventKind::Complete(record), next, pins, time)?;
        let done = self.state.completions.get(&request.request_id()).ok_or(CaptureError::Integrity("committed failure missing"))?;
        self.project_receipt(done, &request.request, catalog, policy, context)
    }

    /// Reconcile a recovered pending request or a retained uncertain response
    /// only after its source owner supplies actual finite-invocation termination
    /// evidence. Merely reaching `deadline` does not call this method and cannot
    /// release a reservation. The old request is never dispatched again, its
    /// spent token is not refunded, and a retry is a new admitted ordinal after
    /// the governor's deterministic failure backoff.
    #[allow(clippy::too_many_arguments)]
    pub fn reconcile_terminated(
        &mut self, request: &SourceRequest, termination: &TerminatedInvocation,
        catalog: &SourceCatalog, policy: &SourcePolicy, context: &ViewContext<'_>, time: TimeEvidence,
    ) -> Result<Projected<ReconciledCapture>, CaptureError> {
        // Resolve current source and disclosure permission before looking up
        // another request or exposing any termination/state diagnostics.
        let Some(admission) = visible(catalog.admit(request, policy, context)?)? else { return Ok(Projected::NotFound); };
        let Some(view) = visible(admission.project(catalog, policy, context)?)? else { return Ok(Projected::NotFound); };
        let Some(dispatch) = self.state.dispatches.get(&termination.request_id).cloned() else { return Ok(Projected::NotFound); };
        if !matches!(guard_record(&dispatch.value.admission, context, || ())?, Projected::Visible(())) {
            return Ok(Projected::NotFound);
        }
        if context.viewer.world() != &self.scope.world || context.viewer.recipient() != &Recipient::Principal(self.scope.principal.clone()) {
            return Err(CaptureError::ScopeMismatch);
        }
        if self.stopped || self.ledger.is_degraded(ContextId::CellSrc).is_some() { return Err(CaptureError::Stopped); }
        let pins = PolicyPins::current(catalog, policy, context);
        self.check_policy(&pins)?;
        if dispatch.committed != termination.reserved || dispatch.value.admission.request != request.fingerprint()
            || !dispatch.value.admission.same_material(&view) {
            return Err(CaptureError::Conflict("termination does not belong to this admitted reservation"));
        }
        if termination.evidence.is_empty() || termination.evidence.len() > MAX_TERMINATION_EVIDENCE_BYTES {
            return Err(CaptureError::Invalid("termination requires 1..65536 bytes of retained owner evidence"));
        }
        let mut ended = TerminationRecord {
            request_id: termination.request_id, reserved: termination.reserved, invocation: termination.invocation,
            started_at: termination.started_at, deadline: termination.deadline, ended_at: termination.ended_at,
            end: termination.end, evidence: Checkpoint { root: Digest::from_bytes([0; 32]), digest: hash(&termination.evidence) },
        };
        validate_termination(&ended, dispatch.at, context.viewer.at())?;
        let input = termination_input(&ended);
        if let Some(old) = self.state.reconciliations.get(&termination.request_id) {
            return flatten(guard_record(&old.value.admission, context, || {
                if old.value.input != input { return Err(CaptureError::Conflict("a different termination is already committed for this request")); }
                self.state.reconciled_receipt(old)
            })?);
        }
        if let Some(old) = self.state.reconciliations.values().find(|old| old.value.termination.invocation == ended.invocation) {
            if !matches!(guard_record(&old.value.admission, context, || ()), Ok(Projected::Visible(()))) {
                return Ok(Projected::NotFound);
            }
            return Err(CaptureError::Conflict("a terminated invocation cannot reconcile a second request"));
        }
        self.check_mutation(context, time)?;
        let prior_observation = match self.state.completions.get(&termination.request_id) {
            Some(old) if old.value.disposition == CaptureDisposition::Uncertain => {
                if old.value.retrieved_at > termination.ended_at {
                    return Err(CaptureError::Invalid("transport termination precedes its retained response observation"));
                }
                Some(old.committed)
            }
            Some(_) => return Err(CaptureError::Conflict("an already completed acquisition cannot be reconciled again")),
            None => None,
        };
        let mut next = self.state.governor.clone();
        let reservation = next.pending(termination.request_id).cloned()
            .ok_or(CaptureError::Integrity("unreconciled invocation has no spent reservation"))?;
        let completed = next.complete(&reservation, TransportOutcome::Failure, None, time.observed_at())?;
        let retry_not_before = completed.cooldown_until.into_iter().chain(completed.paused_until)
            .fold(time.observed_at(), Instant::max);
        let label = dispatch.value.admission.label.join(&view.data.label)?;
        // Only now, after all authorization and semantic checks, retain bytes.
        ended.evidence = self.put(&termination.evidence)?;
        let record = ReconciliationRecord { input, termination: ended, prior_observation,
            admission: AdmissionRecord::new(&view, label), retry_not_before };
        self.persist(EventKind::Reconcile(record), next, pins, time)?;
        let recorded = self.state.reconciliations.get(&termination.request_id)
            .ok_or(CaptureError::Integrity("committed termination reconciliation missing"))?;
        Ok(Projected::Visible(self.state.reconciled_receipt(recorded)?))
    }

    /// Open one selected committed capture under a fresh ReplayOpen admission.
    /// Full artifact rights include the actual raw content digest for every
    /// transitive source. Original acquisition grants are audit evidence only.
    pub fn read_raw(&self, handle: &RawHandle, request: &SourceRequest,
        catalog: &SourceCatalog, policy: &SourcePolicy, context: &ViewContext<'_>,
    ) -> Result<Projected<CapturedBytes>, CaptureError> {
        let Projected::Visible(capture) = self.authorized_raw(handle, request, catalog, policy, context)?
            else { return Ok(Projected::NotFound); };
        self.open_authorized_raw(capture).map(Projected::Visible)
    }

    /// Metadata-only preflight shared by raw reads and compound material reads.
    /// It must finish for every required grant before any captured body is opened.
    fn authorized_raw(&self, handle: &RawHandle, request: &SourceRequest,
        catalog: &SourceCatalog, policy: &SourcePolicy, context: &ViewContext<'_>,
    ) -> Result<Projected<&RawRecord>, CaptureError> {
        if self.stopped { return Err(CaptureError::Stopped); }
        if request.operation() != SourceOperation::ReplayOpen || context.usage.form != DisclosureForm::Artifact {
            return Err(CaptureError::Invalid("raw reads require ReplayOpen and Artifact use"));
        }
        self.check_policy(&PolicyPins::current(catalog, policy, context))?;
        let mut usage = context.usage.clone();
        for source in request.manifest().sources() { usage.sources.entry(*source).or_default().byte_objects.insert(handle.content_digest); }
        let current = ViewContext { viewer: context.viewer, policy: context.policy, usage: &usage };
        let Some(admission) = visible(catalog.admit(request, policy, &current)?)? else { return Ok(Projected::NotFound); };
        let Some(view) = visible(admission.project(catalog, policy, &current)?)? else { return Ok(Projected::NotFound); };
        let Some(capture) = self.state.captures.get(&handle.request_id) else { return Ok(Projected::NotFound); };
        let empty_rights = RightsManifest::new([])?;
        if !matches!(
            guard(
                Some(GuardedOutput {
                    world: &capture.admission.world,
                    label: &capture.admission.label,
                    existence: &Existence::ContentOnly,
                    digest: capture.admission.fingerprint,
                    rights: &empty_rights,
                }),
                &current,
                || (),
            )?,
            Projected::Visible(())
        ) {
            return Ok(Projected::NotFound);
        }
        if &capture.handle != handle || !capture.admission.same_material(&view) {
            return Ok(Projected::NotFound);
        }
        if !matches!(guard_record(&capture.admission, &current, || ())?, Projected::Visible(())) {
            return Ok(Projected::NotFound);
        }
        Ok(Projected::Visible(capture))
    }

    fn open_authorized_raw(&self, capture: &RawRecord) -> Result<CapturedBytes, CaptureError> {
        let done = self.state.completions.get(&capture.handle.request_id)
            .ok_or(CaptureError::Integrity("raw capture has no completion"))?;
        Ok(CapturedBytes { bytes: self.verify_raw(capture)?, metadata: capture.metadata.clone(),
            receipt: self.state.receipt(done)?, evidence: self.capture_evidence(capture, done)? })
    }

    fn check_mutation(&self, context: &ViewContext<'_>, time: TimeEvidence) -> Result<(), CaptureError> {
        if self.stopped || self.ledger.is_degraded(ContextId::CellSrc).is_some() { return Err(CaptureError::Stopped); }
        if context.viewer.world() != &self.scope.world || context.viewer.recipient() != &Recipient::Principal(self.scope.principal.clone()) {
            return Err(CaptureError::ScopeMismatch);
        }
        if time.observed_at() != context.viewer.at() || time.observed_at() < self.state.at {
            return Err(CaptureError::Invalid("capture time must match its viewer and follow the durable history"));
        }
        // The source transition will be published in a multi-context anchor.
        // Refuse an older record time before writing any CAS object or batch,
        // rather than discovering the contradiction during anchor publication.
        for context in self.ledger.all_heads().keys() {
            if self.ledger.batches_for(*context).last().is_some_and(|batch|
                batch.record_time.observed_at() > time.observed_at()) {
                return Err(CaptureError::Invalid("capture record time precedes a retained authority head"));
            }
        }
        Ok(())
    }
    fn check_policy(&self, pins: &PolicyPins) -> Result<(), CaptureError> {
        if self.state.policy.as_ref().is_some_and(|old| !pins.follows(old)) { return Err(CaptureError::Conflict("capture policy epoch rollback or same-epoch replacement")); }
        Ok(())
    }
    fn check_request(&self, request: &DurableRequest) -> Result<(), CaptureError> {
        let old = self.state.dispatches.get(&request.request_id()).ok_or(CaptureError::Conflict("request has no committed reservation in this store"))?;
        if old.committed != request.reserved || old.value.plan != request.prepared.dispatch().plan_fingerprint()
            || old.value.admission.request != request.request.fingerprint()
        { return Err(CaptureError::Conflict("request differs from its committed reservation")); }
        Ok(())
    }
    fn verify_raw(&self, raw: &RawRecord) -> Result<Vec<u8>, CaptureError> { verify_raw(self.cas, raw) }

    fn completed_record(&mut self, request: &DurableRequest, complete: CompletedResponse<'_>, input: Digest,
        transfer_complete: bool, catalog: &SourceCatalog, policy: &SourcePolicy, context: &ViewContext<'_>,
    ) -> Result<CompletionRecord, CaptureError> {
        let observation = complete.observation();
        let mut raw = None;
        if let Some(candidate) = complete.candidate() {
            let Some(view) = visible(candidate.project(catalog, policy, context)?)? else { return Err(CaptureError::Integrity("accepted candidate lost its admission")); };
            let Some((admission, label)) = visible(request.prepared.project_admission_for_storage(catalog, policy, context)?)?
                else { return Err(CaptureError::Integrity("accepted candidate lost its retained label")); };
            let root = if admission.data.source_key == fpline_harvest::ebb_ioc::SOURCE {
                let provenance = fpline_object::RawProvenance {
                    source_key: admission.data.source_key.clone(),
                    parser_id: fpline_harvest::ebb_ioc::PARSER.into(),
                    parser_version: fpline_harvest::ebb_ioc::VERSION.into(),
                    locator: view.metadata().endpoint.clone(),
                    retrieved_at_utc: format!("unix:{}", view.metadata().retrieved_at.unix_seconds()),
                };
                let placed = self.cas.put_raw_object(view.bytes(), provenance).map_err(|err| {
                    self.stopped = true;
                    CaptureError::Cas(err)
                })?;
                if placed.raw_sha256 != *view.metadata().source_sha256.as_bytes()
                    || placed.total_bytes != view.metadata().size {
                    self.stopped = true;
                    return Err(CaptureError::Integrity("customer-index CAS identity mismatch"));
                }
                Checkpoint { root: placed.root, digest: hash(view.bytes()) }
            } else {
                self.put(view.bytes())?
            };
            raw = Some(RawRecord { handle: RawHandle { request_id: request.request_id(), source_sha256: view.metadata().source_sha256,
                cas_root: root.root, content_digest: root.digest }, metadata: view.metadata().clone(), admission: AdmissionRecord::new(&admission, label) });
        }
        let representation = match complete.representation() {
            Some(value) => visible(value.project_storage(catalog, policy, context)?)?, None => None,
        };
        Ok(CompletionRecord { request_id: request.request_id(), input, disposition: CaptureDisposition::Response(complete.disposition().clone()),
            status: observation.status(), received_bytes: observation.received_bytes(), retrieved_at: observation.retrieved_at(),
            transfer_complete, retry_after: complete.retry_after_for_storage().map(str::to_owned), observation: Some(observation.fingerprint()), raw, representation })
    }
    fn existing_completion(&self, done: &Recorded<CompletionRecord>, input: Digest, request: &SourceRequest,
        catalog: &SourceCatalog, policy: &SourcePolicy, context: &ViewContext<'_>,
    ) -> Result<Projected<CaptureReceipt>, CaptureError> {
        let projected = self.project_receipt(done, request, catalog, policy, context)?;
        match projected { Projected::Visible(receipt) if done.value.input == input => Ok(Projected::Visible(receipt)),
            Projected::Visible(_) => Err(CaptureError::Conflict("a different observation is already committed for this request")), _ => Ok(Projected::NotFound) }
    }
    fn project_receipt(&self, done: &Recorded<CompletionRecord>, request: &SourceRequest,
        catalog: &SourceCatalog, policy: &SourcePolicy, context: &ViewContext<'_>,
    ) -> Result<Projected<CaptureReceipt>, CaptureError> {
        let Some(admission) = visible(catalog.admit(request, policy, context)?)? else { return Ok(Projected::NotFound); };
        let Some(_) = visible(admission.project(catalog, policy, context)?)? else { return Ok(Projected::NotFound); };
        let dispatch = self.state.dispatches.get(&done.value.request_id).ok_or(CaptureError::Integrity("completion has no reservation"))?;
        flatten(guard_record(&dispatch.value.admission, context, || self.state.receipt(done))?)
    }
    fn put(&mut self, bytes: &[u8]) -> Result<Checkpoint, CaptureError> {
        match self.cas.put_bytes(bytes) {
            Ok((manifest, _)) => Ok(Checkpoint { root: manifest.root, digest: hash(bytes) }),
            Err(error) => { self.stopped = true; Err(error.into()) }
        }
    }
    fn persist(&mut self, kind: EventKind, next: Governor, policy: PolicyPins, time: TimeEvidence) -> Result<ContextRef, CaptureError> {
        let before_bytes = self.state.governor.checkpoint()?;
        let after_bytes = next.checkpoint()?;
        let before = self.put(&before_bytes)?;
        let after = self.put(&after_bytes)?;
        let event = Event { world: self.scope.world.clone(), principal: self.scope.principal.clone(), producer: self.scope.producer.clone(),
            config: self.state.governor.config().fingerprint(), genesis: self.state.genesis, at: time.observed_at(), policy, before, after, kind };
        let bytes = codec::encode(&event)?;
        let object = self.put(&bytes)?;
        let head = self.ledger.head(ContextId::CellSrc);
        let placeholder = ContextRef { context: ContextId::CellSrc, seq: head.seq.checked_add(1).ok_or(CaptureError::Integrity("capture sequence overflow"))?, digest: Digest::from_bytes([0; 32]) };
        let mut candidate = self.state.clone();
        candidate.apply(&event, placeholder, self.cas)?;
        let committed = match self.ledger.append_batch(ContextId::CellSrc, format!("harvest-{}", object.digest.to_hex()),
            self.scope.producer.clone(), self.scope.code_revision.clone(), self.scope.stack_lock_digest,
            DurabilityClass::Durable, event_deltas(&event, object.root, bytes),
            vec![HeadWitness { context: ContextId::CellSrc, subject: "*".into(), expected_seq: head.seq, expected_digest: head.digest }], Some(time)) {
            Ok(receipt) => ContextRef { context: receipt.context, seq: receipt.seq, digest: receipt.digest },
            Err(error) => { self.stopped = true; return Err(error.into()); }
        };
        candidate.annotate(&event.kind, committed);
        self.state = candidate;
        Ok(committed)
    }
}

fn visible<T, E: Into<CaptureError>>(value: Projected<Result<T, E>>) -> Result<Option<T>, CaptureError> {
    match value { Projected::Visible(value) => value.map(Some).map_err(Into::into), _ => Ok(None) }
}
fn flatten<T>(value: Projected<Result<T, CaptureError>>) -> Result<Projected<T>, CaptureError> {
    match value { Projected::Visible(value) => value.map(Projected::Visible), _ => Ok(Projected::NotFound) }
}
fn guard_record<T>(admission: &AdmissionRecord, context: &ViewContext<'_>, calculate: impl FnOnce() -> T) -> Result<Projected<T>, ClaimError> {
    guard(Some(GuardedOutput { world: &admission.world, label: &admission.label, existence: &Existence::ContentOnly,
        digest: admission.fingerprint, rights: &admission.rights }), context, calculate)
}

/// Current metadata-only preflight for an owner whose recovery must inspect
/// the complete capture history. One bounded event is decoded at a time; no
/// source, governor, event or execution CAS object is opened here. A hidden
/// historical input conservatively hides the whole owner's recovery outcome.
/// This grants no integrity assurance: ordinary recovery must still follow.
pub(crate) fn guard_capture_history(
    ledger: &LedgerStore, world: &WorldId, principal: &ScopeId, context: &ViewContext<'_>,
) -> Result<Projected<()>, CaptureError> {
    let empty_rights = RightsManifest::new([])?;
    let mut dispatches = std::collections::BTreeSet::new();
    for batch in ledger.batches_for(ContextId::CellSrc) {
        let mut rows = batch.deltas.iter().filter(|delta| delta.kind == EVENT_KIND);
        let Some(delta) = rows.next() else {
            if batch.deltas.iter().any(|delta| delta.kind.starts_with("harvest.store.")) {
                return Ok(Projected::NotFound);
            }
            continue;
        };
        if rows.next().is_some() { return Ok(Projected::NotFound); }
        let Ok(event) = codec::decode(&delta.payload) else { return Ok(Projected::NotFound); };
        if &event.world != world || &event.principal != principal { return Ok(Projected::NotFound); }
        // A completion with no raw body carries no admission of its own. It
        // still needs a previously guarded dispatch before recovery may report
        // anything about that request. Use the governor's existing attempt cap.
        match &event.kind {
            EventKind::Dispatch(record) => {
                if dispatches.len() >= fpline_harvest::governor::MAX_ATTEMPTS
                    || !dispatches.insert(record.request_id) {
                    return Ok(Projected::NotFound);
                }
            }
            EventKind::Complete(record) if !dispatches.contains(&record.request_id) => {
                return Ok(Projected::NotFound);
            }
            EventKind::Reconcile(record) if !dispatches.contains(&record.termination.request_id) => {
                return Ok(Projected::NotFound);
            }
            _ => {},
        }
        let admission = match &event.kind {
            EventKind::Dispatch(record) => Some(&record.admission),
            EventKind::Complete(_) => None,
            EventKind::Reconcile(record) => Some(&record.admission),
            EventKind::Fence => None,
        };
        if admission.is_some_and(|admission|
            !matches!(guard_record(admission, context, || ()), Ok(Projected::Visible(())))) {
            return Ok(Projected::NotFound);
        }
        if let EventKind::Complete(record) = &event.kind {
            if let Some(raw) = &record.raw {
                // Owner recovery opens the complete retained body. Metadata
                // permission alone cannot substitute for its exact byte grant.
                let mut usage = context.usage.clone();
                usage.form = DisclosureForm::Artifact;
                for source in raw.admission.rights.sources() {
                    usage.sources.entry(*source).or_default().byte_objects.insert(raw.handle.content_digest);
                }
                let raw_context = ViewContext { viewer: context.viewer, policy: context.policy, usage: &usage };
                if !matches!(guard_record(&raw.admission, &raw_context, || ()), Ok(Projected::Visible(()))) {
                    return Ok(Projected::NotFound);
                }
            }
            // A conditional response can retain a stronger representation
            // label without creating another raw capture. Earlier raw and
            // dispatch admissions in this same scan guard its source rights.
            for label in record.representation.iter().flat_map(|snapshot|
                [&snapshot.label, &snapshot.raw.label])
                .chain(record.raw.iter().map(|raw| &raw.metadata.label)) {
                if !matches!(guard(Some(GuardedOutput { world: &event.world, label,
                    rights: &empty_rights, existence: &Existence::ContentOnly,
                    digest: record.input }), context, || ()), Ok(Projected::Visible(()))) {
                    return Ok(Projected::NotFound);
                }
            }
        }
    }
    Ok(Projected::Visible(()))
}

fn event_deltas(event: &Event, root: Digest, payload: Vec<u8>) -> Vec<DeltaRecord> {
    let subject = event.subject();
    let delta = |kind: &str, root: Digest, payload: Vec<u8>| DeltaRecord { subject: subject.clone(), kind: kind.into(), lane: LANE.into(), cas_root: Some(root), refs: Vec::new(), payload };
    let mut deltas = vec![delta(EVENT_KIND, root, payload), delta(BEFORE_KIND, event.before.root, event.before.digest.as_bytes().to_vec()),
        delta(AFTER_KIND, event.after.root, event.after.digest.as_bytes().to_vec())];
    if let Some(raw) = event.raw() { deltas.push(delta(RAW_KIND, raw.handle.cas_root, raw.handle.content_digest.as_bytes().to_vec())); }
    if let EventKind::Reconcile(record) = &event.kind {
        deltas.push(delta(TERMINATION_KIND, record.termination.evidence.root, record.termination.evidence.digest.as_bytes().to_vec()));
    }
    // LedgerBatch canonicalizes delta ordering before commit.
    deltas.sort(); deltas
}
fn response_input(response: &ReceivedResponse<'_>) -> Result<Digest, CaptureError> {
    if response.headers.len() > 128 || response.endpoint.len() > 8192 { return Err(CaptureError::Invalid("response identity exceeds its bound")); }
    let mut bytes = b"fpline.harvest.response-input/1\0".to_vec();
    let mut text = |value: &str| -> Result<(), CaptureError> {
        if value.len() > 8192 { return Err(CaptureError::Invalid("response header exceeds its identity bound")); }
        bytes.extend_from_slice(&(value.len() as u64).to_le_bytes()); bytes.extend_from_slice(value.as_bytes()); Ok(())
    };
    text(response.endpoint)?;
    for (name, value) in response.headers { text(name)?; text(value)?; }
    bytes.extend_from_slice(&(response.headers.len() as u64).to_le_bytes());
    bytes.extend_from_slice(&response.status.to_le_bytes()); bytes.extend_from_slice(&(response.body.len() as u64).to_le_bytes());
    bytes.extend_from_slice(hash(response.body).as_bytes()); bytes.push(u8::from(response.transfer_complete));
    bytes.extend_from_slice(&response.retrieved_at.unix_seconds().to_le_bytes()); Ok(hash(&bytes))
}
fn validate_termination(ended: &TerminationRecord, dispatched_at: Instant, observed_at: Instant) -> Result<(), CaptureError> {
    let duration = ended.deadline.unix_seconds().checked_sub(ended.started_at.unix_seconds());
    if ended.reserved.context != ContextId::CellSrc || ended.reserved.seq == 0
        || ended.invocation == Digest::from_bytes([0; 32]) || ended.started_at < dispatched_at
        || duration.is_none_or(|seconds| !(1..=MAX_INVOCATION_SECONDS).contains(&seconds))
        || ended.ended_at < ended.started_at || ended.ended_at > observed_at
        || matches!(ended.end, InvocationEnd::ProcessReaped { signal: 0 })
    { return Err(CaptureError::Invalid("termination must bind an ended finite invocation of its exact reservation")); }
    Ok(())
}
fn termination_input(ended: &TerminationRecord) -> Digest {
    let mut bytes = b"fpline.harvest.terminated-invocation/1\0".to_vec();
    bytes.extend_from_slice(ended.request_id.as_bytes());
    bytes.extend_from_slice(ended.reserved.context.as_str().as_bytes());
    bytes.extend_from_slice(&ended.reserved.seq.to_le_bytes());
    bytes.extend_from_slice(ended.reserved.digest.as_bytes());
    bytes.extend_from_slice(ended.invocation.as_bytes());
    for at in [ended.started_at, ended.deadline, ended.ended_at] {
        bytes.extend_from_slice(&at.unix_seconds().to_le_bytes());
    }
    match ended.end {
        InvocationEnd::TransportReturned => bytes.extend_from_slice(&[0, 0]),
        InvocationEnd::ProcessExited { code } => bytes.extend_from_slice(&[1, code]),
        InvocationEnd::ProcessReaped { signal } => bytes.extend_from_slice(&[2, signal]),
    }
    bytes.extend_from_slice(ended.evidence.digest.as_bytes());
    hash(&bytes)
}
fn verify_termination_evidence(cas: &CasStore, evidence: &Checkpoint) -> Result<(), CaptureError> {
    let mut reader = cas.open_verified(evidence.root)?;
    if !(1..=MAX_TERMINATION_EVIDENCE_BYTES as u64).contains(&reader.manifest().total_bytes) {
        return Err(CaptureError::Integrity("retained termination evidence exceeds its bound"));
    }
    let mut bytes = Vec::with_capacity(reader.manifest().total_bytes as usize);
    reader.read_to_end(&mut bytes).map_err(|_| CaptureError::Integrity("retained termination evidence cannot be read"))?;
    if hash(&bytes) != evidence.digest { return Err(CaptureError::Integrity("retained termination evidence identity differs")); }
    Ok(())
}
fn verify_raw(cas: &CasStore, raw: &RawRecord) -> Result<Vec<u8>, CaptureError> {
    let (_, bytes) = cas.get_verified(raw.handle.cas_root)?;
    if bytes.len() as u64 != raw.metadata.size || hash(&bytes) != raw.handle.content_digest
        || sha256_bytes(&bytes) != *raw.handle.source_sha256.as_bytes()
        || raw.metadata.source_sha256 != raw.handle.source_sha256 || raw.metadata.request_id != raw.handle.request_id
    { return Err(CaptureError::Integrity("committed raw bytes do not reproduce their source identity")); }
    Ok(bytes)
}

/// Verify structural raw identity without allocating a complete response body.
/// Payload-owning read_raw keeps its existing API; durable consumers only need
/// exact metadata and digest validation here.
fn verify_raw_identity(cas: &CasStore, raw: &RawRecord) -> Result<(), CaptureError> {
    let mut reader = cas.open_verified(raw.handle.cas_root)?;
    if reader.manifest().total_bytes != raw.metadata.size
        || reader.manifest().raw_sha256 != *raw.handle.source_sha256.as_bytes()
        || raw.metadata.source_sha256 != raw.handle.source_sha256
        || raw.metadata.request_id != raw.handle.request_id {
        return Err(CaptureError::Integrity("committed raw metadata differs from its verified CAS identity"));
    }
    let mut digest = fpline_core::hash::Hasher::new();
    let mut buffer = [0_u8; 32 * 1024];
    loop {
        let count = reader.read(&mut buffer)
            .map_err(|_| CaptureError::Integrity("committed raw bytes cannot be read"))?;
        if count == 0 { break; }
        digest.update(&buffer[..count]);
    }
    if digest.finalize() != raw.handle.content_digest {
        return Err(CaptureError::Integrity("committed raw bytes differ from their complete content digest"));
    }
    Ok(())
}

/// Structural evidence for another authority owner. This is deliberately
/// crate-private: the caller must join these retained restrictions into its
/// records and apply current disclosure policy before revealing diagnostics or
/// bytes. It establishes neither a new acquisition grant nor publication time.
pub(crate) struct VerifiedCapturedSource {
    pub world: WorldId,
    pub source_key: String,
    pub metadata: RawMetadata,
    pub label: Label,
    pub rights: RightsManifest,
    /// Exact retained authority dependencies, including the original dispatch.
    /// Consumers must carry these into their causal and record-time checks.
    pub refs: Vec<ContextRef>,
}

/// Guard every actual retained source before verifying any of their raw or
/// auxiliary CAS objects. The authority payload is used only to locate retained
/// restrictions; it never bypasses the subsequent exact structural verification.
/// Unknown or undecodable records remain undisclosed. Typed consumers keep the
/// verified bytes internal; exporting raw bytes still uses `read_raw` and its
/// separate current ReplayOpen/Artifact admission.
pub(crate) fn project_captured_sources(
    ledger: &LedgerStore, cas: &CasStore, inputs: &[(&RawHandle, ContextRef)], context: &ViewContext<'_>,
) -> Result<Projected<Vec<VerifiedCapturedSource>>, CaptureError> {
    if !matches!(guard_captured_sources(ledger, inputs, context)?, Projected::Visible(())) {
        return Ok(Projected::NotFound);
    }
    inputs.iter().map(|(handle, reference)| verify_captured_source(ledger, cas, handle, *reference))
        .collect::<Result<Vec<_>, _>>().map(Projected::Visible)
}

/// Metadata-only current disclosure preflight for a bounded group. Consumers
/// with several groups must guard all of them before verifying any CAS object.
/// This supplies no source identity or integrity assurance by itself: follow it
/// with the ordinary verified projection before using a retained input.
pub(crate) fn guard_captured_sources(
    ledger: &LedgerStore, inputs: &[(&RawHandle, ContextRef)], context: &ViewContext<'_>,
) -> Result<Projected<()>, CaptureError> {
    if inputs.is_empty() || inputs.len() > 16 { return Ok(Projected::NotFound); }
    let mut admissions = Vec::new();
    for (handle, reference) in inputs {
        if reference.context != ContextId::CellSrc { return Ok(Projected::NotFound); }
        let subject = handle.request_id.to_hex();
        let Some(selected) = ledger.batches_for(ContextId::CellSrc).iter().find(|batch| batch.seq == reference.seq)
            else { return Ok(Projected::NotFound); };
        if !selected.deltas.iter().any(|delta| delta.kind == EVENT_KIND && delta.subject == subject) {
            return Ok(Projected::NotFound);
        }
        let mut count = 0;
        for batch in ledger.batches_for(ContextId::CellSrc).iter().take_while(|batch| batch.seq <= reference.seq) {
            for delta in batch.deltas.iter().filter(|delta| delta.kind == EVENT_KIND && delta.subject == subject) {
                count += 1;
                if count > 4 { return Ok(Projected::NotFound); }
                let Ok(event) = codec::decode(&delta.payload) else { return Ok(Projected::NotFound); };
                match event.kind {
                    EventKind::Dispatch(record) => admissions.push(record.admission),
                    EventKind::Complete(record) => if let Some(raw) = record.raw { admissions.push(raw.admission); },
                    EventKind::Reconcile(record) => admissions.push(record.admission),
                    EventKind::Fence => return Ok(Projected::NotFound),
                }
            }
        }
        if count == 0 { return Ok(Projected::NotFound); }
    }
    if admissions.is_empty() { return Ok(Projected::NotFound); }
    for admission in &admissions {
        if !matches!(guard_record(admission, context, || ()), Ok(Projected::Visible(()))) {
            return Ok(Projected::NotFound);
        }
    }
    Ok(Projected::Visible(()))
}

/// Internal membership only. Never disclose bytes, locators or admission
/// metadata. Only governed completions count, not manual raw.register rows
/// or objects that merely exist in CAS.
pub(crate) fn gate_input_digests(
    ledger: &LedgerStore, cas: &CasStore, world: &WorldId, anchor: &fpline_ledger::Anchor,
    wanted: &BTreeSet<Digest>,
) -> BTreeSet<Digest> {
    let mut admitted = BTreeSet::new();
    let Some(head) = anchor.contexts.get(&ContextId::CellSrc) else { return admitted };
    if wanted.is_empty() || head.seq == 0 || ledger.is_degraded(ContextId::CellSrc).is_some() {
        return admitted;
    }
    let batches = ledger.batches_for(ContextId::CellSrc);
    let Ok(last) = batches.binary_search_by_key(&head.seq, |b| b.seq) else { return admitted };
    let Some(prefix) = batches.get(..=last) else { return admitted };
    if !prefix.last().is_some_and(|batch| batch.digest() == head.digest) { return admitted; }
    let mut ready = BTreeMap::new();
    for batch in prefix {
        if admitted.len() == wanted.len() { break; }
        let Some(delta) = batch.deltas.iter().find(|d| d.kind == RAW_KIND) else { continue };
        let Ok(bytes) = <[u8; 32]>::try_from(delta.payload.as_slice()) else { continue };
        let digest = Digest::from_bytes(bytes);
        if !wanted.contains(&digest) || admitted.contains(&digest) { continue; }
        let reference = ContextRef { context: ContextId::CellSrc, seq: batch.seq, digest: batch.digest() };
        let Ok(event) = retained_capture_event(ledger, cas, reference) else { continue };
        if event.world != *world { continue; }
        let Some(raw) = event.raw() else { continue };
        let handle = raw.handle.clone();
        if handle.content_digest != digest || Some(handle.cas_root) != delta.cas_root { continue; }
        let Ok(verified) = verify_source_event(ledger, cas, &handle, reference, event) else { continue };
        if verified.refs.iter().all(|r| r.seq <= head.seq && crate::filing_store::operationally_available(
            ledger, *r, anchor.record_time.observed_at(), &mut ready,
        )) {
            admitted.insert(digest);
        }
    }
    admitted
}

pub(crate) fn verify_captured_source(
    ledger: &LedgerStore, cas: &CasStore, handle: &RawHandle, committed: ContextRef,
) -> Result<VerifiedCapturedSource, CaptureError> {
    let event = retained_capture_event(ledger, cas, committed)?;
    verify_source_event(ledger, cas, handle, committed, event)
}

fn verify_source_event(
    ledger: &LedgerStore, cas: &CasStore, handle: &RawHandle, committed: ContextRef, event: Event,
) -> Result<VerifiedCapturedSource, CaptureError> {
    let EventKind::Complete(complete) = &event.kind else {
        return Err(CaptureError::Integrity("source reference is not an original capture completion"));
    };
    let raw = complete.raw.as_ref().ok_or(CaptureError::Integrity("source completion has no original raw capture"))?;
    let representation = complete.representation.as_ref().ok_or(CaptureError::Integrity("source completion has no accepted representation"))?;
    if &raw.handle != handle || complete.request_id != handle.request_id
        || complete.disposition != CaptureDisposition::Response(ResponseDisposition::Candidate)
        || complete.status != Some(200) || !complete.transfer_complete || complete.received_bytes == 0
        || complete.observation.is_none() || complete.retrieved_at != raw.metadata.retrieved_at
        || complete.received_bytes != raw.metadata.size || raw.metadata.status != 200
        || raw.metadata.request_method != "GET" || raw.metadata.request_body_sha256.as_bytes() != &sha256_bytes(b"")
        || raw.admission.world != event.world || raw.metadata.label != raw.admission.label
        || !codec::admission_matches_event(&raw.admission, &event)
        || representation.raw != raw.metadata || representation.observed_at != complete.retrieved_at
        || !representation.label.contains_all(&raw.admission.label)
    { return Err(CaptureError::Integrity("source capture does not bind its original admitted bytes")); }

    let mut dispatch = None;
    let subject = handle.request_id.to_hex();
    for batch in ledger.batches_for(ContextId::CellSrc).iter().take_while(|batch| batch.seq < committed.seq) {
        if batch.deltas.iter().any(|delta| delta.kind == EVENT_KIND && delta.subject == subject) {
            let reference = ContextRef {
                context: ContextId::CellSrc, seq: batch.seq, digest: batch.digest(),
            };
            let earlier = retained_capture_event(ledger, cas, reference)?;
            match &earlier.kind {
                EventKind::Dispatch(record) => {
                    if dispatch.is_some() || record.request_id != planned_request_id(&record.key, record.slot, record.attempt)
                        || record.scheduled_at > earlier.at || record.admission.world != earlier.world
                        || !codec::admission_matches_event(&record.admission, &earlier)
                    { return Err(CaptureError::Integrity("source capture has an invalid or duplicate reservation")); }
                    dispatch = Some((record.clone(), earlier.world, earlier.principal, earlier.producer, earlier.config, earlier.at, reference));
                }
                EventKind::Complete(_) | EventKind::Reconcile(_) => {
                    return Err(CaptureError::Integrity("source capture follows a terminal or uncertain observation of the same request"));
                }
                EventKind::Fence => {},
            }
        }
    }
    let (dispatch, world, principal, producer, config, dispatched_at, dispatched) =
        dispatch.ok_or(CaptureError::Integrity("source capture has no retained reservation"))?;
    if world != event.world || principal != event.principal || producer != event.producer || config != event.config
        || dispatched_at > complete.retrieved_at || complete.retrieved_at > event.at
        || dispatch.request_id != handle.request_id || dispatch.plan != raw.metadata.plan
        || dispatch.admission.request != raw.admission.request || dispatch.admission.world != raw.admission.world
        || dispatch.admission.source != raw.admission.source || dispatch.admission.endpoint != raw.admission.endpoint
        || dispatch.admission.sources != raw.admission.sources || dispatch.admission.rights != raw.admission.rights
        || dispatch.admission.endpoint != raw.metadata.endpoint || representation.binding != dispatch.validator_scope
        || !raw.admission.label.contains_all(&dispatch.admission.label)
    { return Err(CaptureError::Integrity("source capture differs from its committed reservation")); }
    verify_raw_identity(cas, raw)?;
    let mut refs = vec![dispatched, committed];
    refs.sort();
    refs.dedup();
    Ok(VerifiedCapturedSource { world: event.world, source_key: raw.admission.source.clone(),
        metadata: raw.metadata.clone(), label: raw.admission.label.clone(), rights: raw.admission.rights.clone(), refs })
}

/// Project the SourceCard registry from committed policy metadata. Every
/// capture transition includes the active pin. The identity and private CAS of
/// the event carrying that policy are outside this projection.
pub(crate) fn decision_catalog_pin(
    ledger: &LedgerStore, world: &WorldId, head: &fpline_ledger::ContextHead, at: Instant,
) -> Result<Option<fpline_harvest::CatalogPin>, CaptureError> {
    let context = ContextId::CellSrc;
    let batches = ledger.batches_for(context);
    if head.seq == 0 { return Ok(None); }
    let end = batches.binary_search_by_key(&head.seq, |batch| batch.seq)
        .map_err(|_| CaptureError::Integrity("source catalog head is outside retained history"))?;
    if batches[end].digest() != head.digest {
        return Err(CaptureError::Integrity("source catalog head digest differs from retained history"));
    }
    let mut ready = BTreeMap::new();
    let mut uncertain = None;
    for batch in batches[..=end].iter().rev() {
        if batch.record_time.supported().earliest() > at { continue; }
        let mut events = batch.deltas.iter().filter(|delta| delta.kind == EVENT_KIND);
        let Some(delta) = events.next() else { continue; };
        if events.next().is_some() || delta.lane != LANE { return Ok(None); }
        let Some(pin) = codec::catalog_metadata(
            &delta.payload, world, &batch.producer, batch.record_time.observed_at(),
        ) else { return Ok(None); };
        if uncertain.is_some_and(|possible| possible != pin) {
            return Err(CaptureError::AvailabilityLookahead);
        }
        let reference = ContextRef { context, seq: batch.seq, digest: batch.digest() };
        if crate::filing_store::operationally_available(ledger, reference, at, &mut ready) {
            return Ok(Some(pin));
        }
        // A straddling observation is immaterial when its possible registry
        // is identical to the last definitely knowable one.
        uncertain = Some(pin);
    }
    if uncertain.is_some() { return Err(CaptureError::AvailabilityLookahead); }
    Ok(None)
}

fn retained_capture_event(ledger: &LedgerStore, cas: &CasStore, reference: ContextRef) -> Result<Event, CaptureError> {
    if reference.context != ContextId::CellSrc { return Err(CaptureError::Integrity("source reference has the wrong authority context")); }
    let batches = ledger.batches_for(ContextId::CellSrc);
    let batch = batches.binary_search_by_key(&reference.seq, |batch| batch.seq).ok()
        .and_then(|i| batches.get(i))
        .ok_or(CaptureError::Integrity("source reference is outside retained authority history"))?;
    if batch.digest() != reference.digest { return Err(CaptureError::Integrity("source reference differs from its retained batch")); }
    let mut events = batch.deltas.iter().filter(|delta| delta.kind == EVENT_KIND);
    let delta = events.next().ok_or(CaptureError::Integrity("source batch has no capture event"))?;
    if events.next().is_some() { return Err(CaptureError::Integrity("source batch has multiple capture events")); }
    let root = delta.cas_root.ok_or(CaptureError::Integrity("source event has no CAS root"))?;
    let (_, bytes) = cas.get_verified(root)?;
    if bytes != delta.payload { return Err(CaptureError::Integrity("source event differs from its committed CAS bytes")); }
    let event = codec::decode(&bytes)?;
    if batch.producer != event.producer || batch.record_time.observed_at() != event.at
        || delta.subject != event.subject() || batch.deltas != event_deltas(&event, root, bytes)
    { return Err(CaptureError::Integrity("source batch does not bind its complete capture transition")); }
    Ok(event)
}

impl CaptureState {
    fn empty(config: GovernorConfig, at: Instant) -> Self {
        Self { governor: Governor::new(config, at), genesis: at, at, policy: None,
            dispatches: BTreeMap::new(), completions: BTreeMap::new(), reconciliations: BTreeMap::new(), captures: BTreeMap::new(),
            representations: BTreeMap::new(), plans: BTreeMap::new() }
    }
    fn reconciled_receipt(&self, recorded: &Recorded<ReconciliationRecord>) -> Result<ReconciledCapture, CaptureError> {
        let record = &recorded.value;
        let ended = &record.termination;
        let dispatch = self.dispatches.get(&ended.request_id).ok_or(CaptureError::Integrity("reconciliation has no dispatch"))?;
        Ok(ReconciledCapture { request_id: ended.request_id, plan: dispatch.value.plan,
            reserved: ended.reserved, prior_observation: record.prior_observation, committed: recorded.committed,
            invocation: ended.invocation, evidence_digest: ended.evidence.digest, ended_at: ended.ended_at,
            retry_not_before: record.retry_not_before })
    }
    fn receipt(&self, done: &Recorded<CompletionRecord>) -> Result<CaptureReceipt, CaptureError> {
        let dispatch = self.dispatches.get(&done.value.request_id).ok_or(CaptureError::Integrity("completion has no dispatch"))?;
        let raw = match &done.value.representation {
            Some(snapshot) => Some(self.capture_for_snapshot(snapshot)?.handle.clone()), None => None,
        };
        Ok(CaptureReceipt { request_id: done.value.request_id, plan: dispatch.value.plan, committed: done.committed,
            disposition: done.value.disposition.clone(), status: done.value.status, received_bytes: done.value.received_bytes,
            retrieved_at: done.value.retrieved_at, admission: dispatch.value.admission.fingerprint,
            observation: done.value.observation, raw })
    }
    fn capture_for_snapshot(&self, snapshot: &RepresentationSnapshot) -> Result<&RawRecord, CaptureError> {
        let raw = self.captures.get(&snapshot.raw.request_id).ok_or(CaptureError::Integrity("validator has no committed capture"))?;
        let dispatch = self.dispatches.get(&snapshot.raw.request_id).ok_or(CaptureError::Integrity("validator has no original source request"))?;
        if raw.metadata != snapshot.raw || raw.metadata.plan != dispatch.value.plan
            || raw.metadata.endpoint != raw.admission.endpoint || raw.admission.request != dispatch.value.admission.request
            || snapshot.binding != dispatch.value.validator_scope || !snapshot.label.contains_all(&raw.admission.label)
            || !snapshot.label.contains_all(&raw.metadata.label) || snapshot.observed_at < raw.metadata.retrieved_at
        { return Err(CaptureError::Integrity("validator differs from the exact committed capture provenance")); }
        Ok(raw)
    }
    fn predecessor_label(&self, predecessor: Option<Digest>, plan: Digest, key: &str, slot: u64,
        action: AcquisitionAction, endpoint: &str) -> Result<Label, CaptureError> {
        let Some(id) = predecessor else {
            if matches!(action, AcquisitionAction::Retry | AcquisitionAction::Redirect) { return Err(CaptureError::Invalid("retry/redirect requires a durable predecessor")); }
            return Ok(Label::public());
        };
        let old = self.dispatches.get(&id).ok_or(CaptureError::Conflict("retry predecessor was not committed by this store"))?;
        if old.value.plan != plan || old.value.key != key || old.value.slot != slot {
            return Err(CaptureError::Conflict("retry predecessor belongs to another plan slot"));
        }
        if let Some(reconciled) = self.reconciliations.get(&id) {
            if action != AcquisitionAction::Retry || old.value.admission.endpoint != endpoint {
                return Err(CaptureError::Conflict("reconciled uncertainty permits only a fresh admitted retry at its original endpoint"));
            }
            return Ok(reconciled.value.admission.label.clone());
        }
        let done = self.completions.get(&id).ok_or(CaptureError::Conflict("pending predecessor cannot be retried"))?;
        match (&done.value.disposition, action) {
            (CaptureDisposition::Response(ResponseDisposition::Redirect { location }), AcquisitionAction::Redirect) if location == endpoint => {},
            (CaptureDisposition::Response(ResponseDisposition::Rejected(_)), AcquisitionAction::Retry)
                if old.value.admission.endpoint == endpoint => {},
            _ => return Err(CaptureError::Conflict("next attempt does not follow its actual committed response")),
        }
        Ok(old.value.admission.label.clone())
    }
    /// Replay the real governor transition and verify every referenced object
    /// before installing any recovered or newly committed state.
    fn apply(&mut self, event: &Event, committed: ContextRef, cas: &CasStore) -> Result<(), CaptureError> {
        if event.genesis != self.genesis || event.at < self.at || event.config != self.governor.config().fingerprint()
            || self.policy.as_ref().is_some_and(|old| !event.policy.follows(old))
        { return Err(CaptureError::Integrity("capture checkpoint scope, clock or policy history is inconsistent")); }
        let before = checkpoint_bytes(cas, &event.before)?;
        let after = checkpoint_bytes(cas, &event.after)?;
        if self.governor.checkpoint()? != before { return Err(CaptureError::Integrity("capture governor history is not contiguous")); }
        // Restore is independently strict about checkpoint configuration,
        // capacity bounds, host budgets and canonical representation.
        Governor::restore(self.governor.config().clone(), &before)?;
        Governor::restore(self.governor.config().clone(), &after)?;
        let mut next = self.governor.clone();
        match &event.kind {
            EventKind::Fence => {},
            EventKind::Dispatch(d) => {
                if self.dispatches.contains_key(&d.request_id)
                    || self.plans.get(&d.key).is_some_and(|plan| *plan != d.plan)
                    || d.request_id != planned_request_id(&d.key, d.slot, d.attempt)
                    || d.admission.world != event.world || d.scheduled_at > event.at
                    || (d.attempt == 0) != d.predecessor.is_none()
                    || (d.attempt > 0 && d.predecessor != Some(planned_request_id(&d.key, d.slot, d.attempt - 1)))
                    || !codec::admission_matches_event(&d.admission, event)
                { return Err(CaptureError::Integrity("invalid or duplicate committed dispatch identity")); }
                let inherited = self.predecessor_label(d.predecessor, d.plan, &d.key, d.slot, d.action, &d.admission.endpoint)?;
                if !d.admission.label.contains_all(&inherited) { return Err(CaptureError::Integrity("retry dropped a retained restriction")); }
                next.reserve(BudgetRequest { request_id: d.request_id, binding: d.admission.fingerprint,
                    endpoint: d.admission.endpoint.clone(), feed: d.admission.source.clone(), pipeline_day: d.pipeline_day.clone() }, event.at)?;
            }
            EventKind::Complete(c) => {
                let dispatch = self.dispatches.get(&c.request_id).ok_or(CaptureError::Integrity("completion precedes its dispatch"))?;
                if self.completions.contains_key(&c.request_id) || self.reconciliations.contains_key(&c.request_id)
                    || c.retrieved_at < dispatch.at || c.retrieved_at > event.at {
                    return Err(CaptureError::Integrity("duplicate or impossible capture observation"));
                }
                let reservation = next.pending(c.request_id).cloned().ok_or(CaptureError::Integrity("completion has no pending budget reservation"))?;
                match &c.disposition {
                    CaptureDisposition::Uncertain => {
                        if c.raw.is_some() || c.representation.is_some() || c.observation.is_some() || c.retry_after.is_some() {
                            return Err(CaptureError::Integrity("uncertain observation cannot claim accepted evidence or completion"));
                        }
                    }
                    CaptureDisposition::Response(disposition) => {
                        if c.observation.is_none() || c.status.is_some_and(|status| !(200..=599).contains(&status))
                            || (c.status.is_none() && (c.transfer_complete || c.received_bytes != 0 || c.retry_after.is_some()))
                        { return Err(CaptureError::Integrity("terminal observation has invalid transport evidence")); }
                        let outcome = match (c.status, c.transfer_complete) { (Some(status), true) => TransportOutcome::Http(status), _ => TransportOutcome::Failure };
                        next.complete(&reservation, outcome, c.retry_after.as_deref(), event.at)?;
                        match disposition {
                            ResponseDisposition::Candidate => {
                                let raw = c.raw.as_ref().ok_or(CaptureError::Integrity("accepted response has no retained raw object"))?;
                                let snapshot = c.representation.as_ref().ok_or(CaptureError::Integrity("accepted response has no retained representation"))?;
                                if c.status != Some(200) || !c.transfer_complete || c.received_bytes == 0
                                    || raw.handle.request_id != c.request_id || raw.metadata.request_id != c.request_id
                                    || raw.metadata.plan != dispatch.value.plan || raw.metadata.endpoint != dispatch.value.admission.endpoint
                                    || raw.metadata.retrieved_at != c.retrieved_at || raw.metadata.size != c.received_bytes
                                    || raw.metadata.status != 200 || raw.metadata.request_method != "GET"
                                    || raw.metadata.request_body_sha256.as_bytes() != &sha256_bytes(b"")
                                    || raw.admission.request != dispatch.value.admission.request || raw.admission.world != event.world
                                    || raw.admission.sources != dispatch.value.admission.sources || raw.admission.rights != dispatch.value.admission.rights
                                    || raw.admission.source != dispatch.value.admission.source || raw.admission.endpoint != dispatch.value.admission.endpoint
                                    || !raw.admission.label.contains_all(&dispatch.value.admission.label)
                                    || raw.metadata.label != raw.admission.label
                                    || !codec::admission_matches_event(&raw.admission, event)
                                    || snapshot.raw != raw.metadata || snapshot.binding != dispatch.value.validator_scope
                                    || !snapshot.label.contains_all(&raw.admission.label) || snapshot.observed_at != c.retrieved_at
                                    || self.captures.contains_key(&raw.handle.request_id)
                                { return Err(CaptureError::Integrity("accepted raw identity/admission does not match its exact request")); }
                                verify_raw(cas, raw)?;
                            }
                            ResponseDisposition::Unchanged | ResponseDisposition::NotModified => {
                                if c.raw.is_some() || !c.transfer_complete
                                    || (matches!(disposition, ResponseDisposition::NotModified) && c.status != Some(304))
                                    || (matches!(disposition, ResponseDisposition::Unchanged) && c.status != Some(200))
                                { return Err(CaptureError::Integrity("conditional response cannot invent a new raw capture")); }
                                let snapshot = c.representation.as_ref().ok_or(CaptureError::Integrity("conditional response has no retained representation"))?;
                                let raw = self.capture_for_snapshot(snapshot)?;
                                if snapshot.binding != dispatch.value.validator_scope || snapshot.observed_at != c.retrieved_at
                                    || raw.admission.sources != dispatch.value.admission.sources || raw.admission.rights != dispatch.value.admission.rights
                                    || raw.admission.world != dispatch.value.admission.world || raw.admission.source != dispatch.value.admission.source
                                    || raw.admission.endpoint != dispatch.value.admission.endpoint || !snapshot.label.contains_all(&dispatch.value.admission.label)
                                { return Err(CaptureError::Integrity("conditional response refers to a different retained source")); }
                                verify_raw(cas, raw)?;
                            }
                            _ => if c.raw.is_some() || c.representation.is_some() {
                                return Err(CaptureError::Integrity("refused response cannot retain admitted raw evidence"));
                            },
                        }
                    }
                }
            }
            EventKind::Reconcile(record) => {
                let ended = &record.termination;
                let dispatch = self.dispatches.get(&ended.request_id)
                    .ok_or(CaptureError::Integrity("termination reconciliation precedes its reservation"))?;
                if self.reconciliations.contains_key(&ended.request_id) || ended.reserved != dispatch.committed
                    || self.reconciliations.values().any(|old| old.value.termination.invocation == ended.invocation)
                    || record.input != termination_input(ended)
                    || record.admission.request != dispatch.value.admission.request
                    || record.admission.world != dispatch.value.admission.world
                    || record.admission.source != dispatch.value.admission.source
                    || record.admission.endpoint != dispatch.value.admission.endpoint
                    || record.admission.sources != dispatch.value.admission.sources
                    || record.admission.rights != dispatch.value.admission.rights
                    || !record.admission.label.contains_all(&dispatch.value.admission.label)
                    || !codec::admission_matches_event(&record.admission, event)
                { return Err(CaptureError::Integrity("termination reconciliation differs from its exact admitted reservation")); }
                validate_termination(ended, dispatch.at, event.at)?;
                match self.completions.get(&ended.request_id) {
                    Some(prior) if prior.value.disposition == CaptureDisposition::Uncertain
                        && record.prior_observation == Some(prior.committed)
                        && prior.value.retrieved_at <= ended.ended_at => {},
                    None if record.prior_observation.is_none() => {},
                    _ => return Err(CaptureError::Integrity("reconciliation must retain its original uncertain observation")),
                }
                verify_termination_evidence(cas, &ended.evidence)?;
                let reservation = next.pending(ended.request_id).cloned()
                    .ok_or(CaptureError::Integrity("termination reconciliation has no pending spent reservation"))?;
                let complete = next.complete(&reservation, TransportOutcome::Failure, None, event.at)?;
                let retry_not_before = complete.cooldown_until.into_iter().chain(complete.paused_until)
                    .fold(event.at, Instant::max);
                if record.retry_not_before != retry_not_before {
                    return Err(CaptureError::Integrity("reconciliation does not preserve deterministic failure backoff"));
                }
            }
        }
        if next.checkpoint()? != after { return Err(CaptureError::Integrity("recorded governor checkpoint does not reproduce its actual transition")); }
        match &event.kind {
            EventKind::Dispatch(d) => {
                self.plans.insert(d.key.clone(), d.plan);
                self.dispatches.insert(d.request_id, Recorded { value: d.clone(), at: event.at, committed });
            }
            EventKind::Complete(c) => {
                if let Some(raw) = &c.raw { self.captures.insert(raw.handle.request_id, raw.clone()); }
                if let Some(snapshot) = &c.representation { self.representations.insert(snapshot.binding, snapshot.clone()); }
                self.completions.insert(c.request_id, Recorded { value: c.clone(), at: event.at, committed });
            }
            EventKind::Reconcile(r) => {
                self.reconciliations.insert(r.termination.request_id, Recorded { value: r.clone(), at: event.at, committed });
            }
            EventKind::Fence => {},
        }
        self.governor = next; self.at = event.at; self.policy = Some(event.policy.clone());
        Ok(())
    }
    fn annotate(&mut self, kind: &EventKind, committed: ContextRef) {
        match kind {
            EventKind::Dispatch(d) => if let Some(record) = self.dispatches.get_mut(&d.request_id) { record.committed = committed; },
            EventKind::Complete(c) => if let Some(record) = self.completions.get_mut(&c.request_id) { record.committed = committed; },
            EventKind::Reconcile(r) => if let Some(record) = self.reconciliations.get_mut(&r.termination.request_id) { record.committed = committed; },
            EventKind::Fence => {},
        }
    }
}
fn checkpoint_bytes(cas: &CasStore, checkpoint: &Checkpoint) -> Result<Vec<u8>, CaptureError> {
    let (_, bytes) = cas.get_verified(checkpoint.root)?;
    if hash(&bytes) != checkpoint.digest { return Err(CaptureError::Integrity("governor checkpoint CAS identity differs")); }
    Ok(bytes)
}
fn planned_request_id(key: &str, slot: u64, attempt: u32) -> Digest {
    let mut bytes = Vec::new();
    for value in [b"fpline.harvest.planned-attempt/1".as_slice(), key.as_bytes(), &slot.to_le_bytes(), &u64::from(attempt).to_le_bytes()] {
        bytes.extend_from_slice(&(value.len() as u64).to_le_bytes()); bytes.extend_from_slice(value);
    }
    hash(&bytes)
}
