//! Source-owner handoffs from the capture log to the RSS parser and work queue.
//! No caller-supplied timestamp, admission ordinal or receipt becomes evidence.
use super::*;
use fpline_claim::{FilingAdmission, FilingDecisionScope, SourceRestrictions};
use fpline_harvest::{CatalogPin, SourcePolicyPin, ecollection::{DocumentPlan, FeedCapture, FeedScope, FeedSnapshot}};
use fpline_time::AvailabilityTime;

/// A verified CELL-SRC prefix and its decision time. The owner may derive this
/// from an authenticated anchor; the capture store additionally checks the
/// exact prefix digest against its retained authority history.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CaptureCut {
    pub source: ContextRef,
    pub at: Instant,
}

/// Authenticated by the storage owner when it opens the exact retained bytes.
/// The source-policy versions describe acquisition. Current ReplayOpen rights
/// are checked separately for every read and cannot be inherited from them.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CapturedSourceEvidence {
    scope: FilingDecisionScope,
    admission: FilingAdmission,
    record_time: TimeEvidence,
    source_key: String,
    endpoint: String,
    sources: Vec<SourceBinding>,
    producer: String,
    catalog: CatalogPin,
    source_policy: SourcePolicyPin,
    disclosure_epoch: u64,
    disclosure_policy: Digest,
    material_binding: Option<AdmissionView>,
    material_policy_cut: Option<ContextRef>,
}
impl CapturedSourceEvidence {
    pub fn scope(&self) -> &FilingDecisionScope { &self.scope }
    pub fn admission(&self) -> &FilingAdmission { &self.admission }
    pub const fn record_time(&self) -> TimeEvidence { self.record_time }
    pub fn source_key(&self) -> &str { &self.source_key }
    pub const fn catalog(&self) -> CatalogPin { self.catalog }
    pub const fn source_policy(&self) -> SourcePolicyPin { self.source_policy }
    pub const fn disclosure_epoch(&self) -> u64 { self.disclosure_epoch }
    pub const fn disclosure_policy(&self) -> Digest { self.disclosure_policy }
    /// Fresh explicit byte-specific permission, when the acquisition used a
    /// prospective artifact identity. Its full original rights remain joined.
    pub fn material_binding(&self) -> Option<&AdmissionView> { self.material_binding.as_ref() }
    pub const fn material_policy_cut(&self) -> Option<ContextRef> { self.material_policy_cut }
}
impl CapturedBytes {
    pub fn evidence(&self) -> &CapturedSourceEvidence { &self.evidence }
    pub fn admission(&self) -> &FilingAdmission { self.evidence.admission() }
    pub fn scope(&self) -> &FilingDecisionScope { self.evidence.scope() }
    pub fn source_key(&self) -> &str { self.evidence.source_key() }
}

/// Source-linked raw document. The RSS publication field is a publisher
/// assertion; it does not establish independent public-availability proof.
#[derive(Debug)]
pub struct CapturedFilingDocument {
    filing_id: String,
    cid: String,
    form: fpline_harvest::ecollection::FeedForm,
    year: i32,
    period: fpline_harvest::ecollection::FeedPeriod,
    publication: fpline_harvest::ecollection::FeedTimestamp,
    status: String,
    source_class: fpline_harvest::ecollection::FeedSourceClass,
    descriptor: fpline_harvest::ecollection::FeedFile,
    feed: RawHandle,
    observation: CaptureReceipt,
    document: CapturedBytes,
}
impl CapturedFilingDocument {
    pub fn filing_id(&self) -> &str { &self.filing_id }
    pub fn cid(&self) -> &str { &self.cid }
    pub const fn form(&self) -> fpline_harvest::ecollection::FeedForm { self.form }
    pub const fn year(&self) -> i32 { self.year }
    pub const fn period(&self) -> fpline_harvest::ecollection::FeedPeriod { self.period }
    pub fn publication(&self) -> &fpline_harvest::ecollection::FeedTimestamp { &self.publication }
    pub fn status(&self) -> &str { &self.status }
    pub const fn source_class(&self) -> fpline_harvest::ecollection::FeedSourceClass { self.source_class }
    pub fn descriptor(&self) -> &fpline_harvest::ecollection::FeedFile { &self.descriptor }
    pub fn feed(&self) -> &RawHandle { &self.feed }
    pub fn observation(&self) -> &CaptureReceipt { &self.observation }
    pub fn document(&self) -> &CapturedBytes { &self.document }
}


/// The original committed request remains the owner of a document task even
/// when a later RSS poll exposes the same URL under a different snapshot pin.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DocumentWorkState {
    Ready,
    Recorded(CaptureReceipt),
    Pending(PendingCapture),
    /// The prior invocation ended under retained owner evidence. Its request
    /// stays spent; a new retry ordinal must honor the recorded backoff.
    Reconciled(ReconciledCapture),
    /// Reload the exact previously committed plan instead of silently replacing
    /// its descriptor provenance with a later poll of the same document URL.
    RetainedPlanRequired { plan: Digest, request: Digest, reserved: ContextRef },
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DocumentWork {
    /// Index in the caller's candidate list. Selection is stable under input
    /// reordering: earliest observed capture, then exact source locator.
    pub candidate: usize,
    /// Latest committed attempt, or zero for a new task. A retry follows this
    /// attempt; a pending reservation is never silently redispatched.
    pub attempt: u32,
    pub state: DocumentWorkState,
}

struct MaterialRead<'a> {
    retained: &'a RawRecord,
    view: AdmissionView,
    pins: PolicyPins,
    policy_cut: ContextRef,
}

impl GovernedCaptureStore<'_> {
    pub(super) fn capture_evidence(&self, raw: &RawRecord, done: &Recorded<CompletionRecord>)
        -> Result<CapturedSourceEvidence, CaptureError>
    {
        let evidence = verify_capture_evidence(self.ledger, self.cas, &raw.handle)?;
        if evidence.admission.sequence != done.committed.seq || evidence.admission.witness != done.committed.digest
            || evidence.scope.world != self.scope.world || evidence.scope.principal != self.scope.principal
        { return Err(CaptureError::Integrity("capture evidence differs from its recovered owner")); }
        Ok(evidence)
    }

    /// A selected raw object must both belong to the exact source prefix and
    /// have become available by its decision time. A later 304 does not move
    /// either coordinate. Current authorization runs before cut diagnostics.
    pub fn read_raw_at(&self, handle: &RawHandle, request: &SourceRequest, cut: CaptureCut,
        catalog: &SourceCatalog, policy: &SourcePolicy, context: &ViewContext<'_>,
    ) -> Result<Projected<CapturedBytes>, CaptureError> {
        let Projected::Visible(raw) = self.read_raw(handle, request, catalog, policy, context)?
            else { return Ok(Projected::NotFound); };
        self.check_capture_cut(&raw, cut, context)?;
        Ok(Projected::Visible(raw))
    }

    fn check_capture_cut(&self, raw: &CapturedBytes, cut: CaptureCut, context: &ViewContext<'_>) -> Result<(), CaptureError> {
        if cut.source.context != ContextId::CellSrc || !self.ledger.batches_for(ContextId::CellSrc).iter()
            .any(|batch| batch.seq == cut.source.seq && batch.digest() == cut.source.digest)
        { return Err(CaptureError::Invalid("raw read requires a retained CELL-SRC prefix")); }
        if cut.at > context.viewer.at() || raw.admission().sequence > cut.source.seq
            || !raw.admission().available_to_decider.available_by(cut.at)
        { return Err(CaptureError::AvailabilityLookahead); }
        Ok(())
    }

    /// Bind previously unknown response bytes only under an explicit current
    /// ReplayOpen permission for their actual SHA256. The owner records policy
    /// updates with record_policy_fence before this read. Acquisition permission
    /// is never rewritten or used as a grant for another source identity.
    pub fn read_material(&self, handle: &RawHandle, acquisition: &SourceRequest, material: &SourceRequest,
        catalog: &SourceCatalog, policy: &SourcePolicy, context: &ViewContext<'_>,
    ) -> Result<Projected<CapturedBytes>, CaptureError> {
        let Projected::Visible(authorized) = self.authorize_material(handle, acquisition, material,
            catalog, policy, context)? else { return Ok(Projected::NotFound); };
        self.open_authorized_material(authorized).map(Projected::Visible)
    }

    fn authorize_material(&self, handle: &RawHandle, acquisition: &SourceRequest, material: &SourceRequest,
        catalog: &SourceCatalog, policy: &SourcePolicy, context: &ViewContext<'_>,
    ) -> Result<Projected<MaterialRead<'_>>, CaptureError> {
        let mut original_usage = context.usage.clone();
        original_usage.sources.retain(|source, _| acquisition.manifest().sources().contains(source));
        let original_context = ViewContext { usage: &original_usage, ..*context };
        let Projected::Visible(retained) = self.authorized_raw(handle, acquisition, catalog, policy, &original_context)?
            else { return Ok(Projected::NotFound); };
        let mut usage = context.usage.clone();
        usage.sources.retain(|source, _| material.manifest().sources().contains(source));
        for source in material.manifest().sources() {
            usage.sources.entry(*source).or_default().byte_objects.insert(handle.content_digest);
        }
        let current = ViewContext { usage: &usage, ..*context };
        let Some(admission) = visible(catalog.admit(material, policy, &current)?)?
            else { return Ok(Projected::NotFound); };
        let Some(view) = visible(admission.project(catalog, policy, &current)?)?
            else { return Ok(Projected::NotFound); };
        if material.operation() != SourceOperation::ReplayOpen
            || material.primary().rights().source.as_bytes() != retained.metadata.source_sha256.as_bytes()
            || material.primary().source_key() != acquisition.primary().source_key()
            || material.primary().artifact_scope() != acquisition.primary().artifact_scope()
            || !retained.admission.rights.sources().is_subset(material.manifest().sources())
        { return Err(CaptureError::Invalid("material replay must bind the actual raw SHA256 and every acquisition input")); }
        if view.data.endpoint != retained.metadata.endpoint || view.data.world != retained.admission.world {
            return Err(CaptureError::Invalid("material replay differs from its captured endpoint or world"));
        }
        if !retained.admission.sources.iter().all(|original| view.data.sources.iter().any(|source|
            source.source_key() == original.key && source.artifact_scope() == original.artifact && source.rights() == original.rights))
        { return Err(CaptureError::Invalid("material replay substituted an acquisition source binding")); }
        let pins = PolicyPins::current(catalog, policy, context);
        if self.state.policy.as_ref() != Some(&pins) {
            return Err(CaptureError::Invalid("material permission policy must be durably fenced before use"));
        }
        let batch = self.ledger.batches_for(ContextId::CellSrc).iter().rev()
            .find(|batch| batch.deltas.iter().any(|delta| delta.kind == EVENT_KIND))
            .ok_or(CaptureError::Integrity("material permission has no retained source policy cut"))?;
        let policy_cut = ContextRef { context: ContextId::CellSrc, seq: batch.seq, digest: batch.digest() };
        Ok(Projected::Visible(MaterialRead { retained, view, pins, policy_cut }))
    }

    fn open_authorized_material(&self, authorized: MaterialRead<'_>) -> Result<CapturedBytes, CaptureError> {
        let MaterialRead { retained, view, pins, policy_cut } = authorized;
        let mut raw = self.open_authorized_raw(retained)?;
        verify_policy_cut(self.ledger, self.cas, &raw.evidence, policy_cut, &pins, view.data.checked_at)?;
        raw.evidence.admission.restrictions.label = raw.admission().restrictions.label.join(&view.data.label)?;
        raw.evidence.admission.restrictions.rights = raw.admission().restrictions.rights.join(&view.data.rights)?;
        raw.evidence.material_binding = Some(view);
        raw.evidence.material_policy_cut = Some(policy_cut);
        Ok(raw)
    }

    pub fn read_material_at(&self, handle: &RawHandle, acquisition: &SourceRequest, material: &SourceRequest,
        cut: CaptureCut, catalog: &SourceCatalog, policy: &SourcePolicy, context: &ViewContext<'_>,
    ) -> Result<Projected<CapturedBytes>, CaptureError> {
        let Projected::Visible(raw) = self.read_material(handle, acquisition, material, catalog, policy, context)?
            else { return Ok(Projected::NotFound); };
        self.check_capture_cut(&raw, cut, context)?;
        Ok(Projected::Visible(raw))
    }

    /// Parse a retained RSS capture with its source-owner admission. Source
    /// publication, local retrieval and commit time remain distinct. The
    /// manifest must already name the actual raw SHA256.
    pub fn read_ecollection_at(&self, handle: &RawHandle, request: &SourceRequest, cut: CaptureCut,
        catalog: &SourceCatalog, policy: &SourcePolicy, context: &ViewContext<'_>,
    ) -> Result<Projected<FeedSnapshot>, CaptureError> {
        let Projected::Visible(raw) = self.read_raw_at(handle, request, cut, catalog, policy, context)?
            else { return Ok(Projected::NotFound); };
        parse_ecollection(&raw).map(Projected::Visible)
    }

    /// The live-capture handoff when the fetch declared an artifact before its
    /// bytes were known. The source owner explicitly installs byte-specific
    /// permissions; this method neither supplies nor broadens those grants.
    pub fn read_ecollection_material_at(&self, handle: &RawHandle, acquisition: &SourceRequest,
        material: &SourceRequest, cut: CaptureCut, catalog: &SourceCatalog,
        policy: &SourcePolicy, context: &ViewContext<'_>,
    ) -> Result<Projected<FeedSnapshot>, CaptureError> {
        let Projected::Visible(raw) = self.read_material_at(handle, acquisition, material, cut, catalog, policy, context)?
            else { return Ok(Projected::NotFound); };
        parse_ecollection(&raw).map(Projected::Visible)
    }

    /// Reopen an XBRL instance or HTML rendering from its exact retained RSS
    /// descriptor and a committed document attempt. A 304 proves an observation
    /// at its own cut and keeps the original 200 as the source of the bytes.
    #[allow(clippy::too_many_arguments)]
    pub fn read_ecollection_document_at(&self, feed: &CapturedBytes, candidate: &DocumentPlan, attempt: u32,
        material: Option<fpline_harvest::BoundSource>, cut: CaptureCut, catalog: &SourceCatalog,
        policy: &SourcePolicy, context: &ViewContext<'_>,
    ) -> Result<Projected<CapturedFilingDocument>, CaptureError> {
        if context.usage.form != DisclosureForm::Artifact {
            return Err(CaptureError::Invalid("document retrieval requires Artifact use"));
        }
        self.check_policy(&PolicyPins::current(catalog, policy, context))?;
        let feed_input = retain_source_input(feed)?;
        let mut feed_usage = context.usage.clone();
        feed_usage.sources.retain(|right, _| feed_input.restrictions.rights.sources().contains(right));
        for right in feed_input.restrictions.rights.sources() {
            feed_usage.sources.entry(*right).or_default().byte_objects.insert(feed_input.raw.content_digest);
        }
        let feed_view = ViewContext { usage: &feed_usage, ..*context };
        if !matches!(guard_source_inputs(self.ledger, &[&feed_input], &feed_view)?, Projected::Visible(())) {
            return Ok(Projected::NotFound);
        }
        let request = if attempt == 0 { &candidate.fetch } else { &candidate.retry };
        let replay = request.replay_open()?;
        let mut usage = context.usage.clone();
        usage.sources.retain(|right, _| replay.manifest().sources().contains(right));
        let current = ViewContext { usage: &usage, ..*context };
        let id = candidate.plan.request_id(0, attempt)?;
        let Some(dispatch) = self.state.dispatches.get(&id) else { return Ok(Projected::NotFound); };
        // A renewed policy can produce a different scheduling-plan fingerprint
        // for the same immutable source request. The retained observation owns
        // its original plan. Reopen only its exact task, attempt and RSS-bound
        // acquisition request, with current ReplayOpen rights checked below.
        if !matches!(guard_record(&dispatch.value.admission, &current, || ())?, Projected::Visible(()))
            || dispatch.value.key != candidate.plan.idempotency_key()
            || dispatch.value.slot != 0 || dispatch.value.attempt != attempt
            || dispatch.value.admission.request != request.fingerprint() {
            return Ok(Projected::NotFound);
        }
        let Some(done) = self.state.completions.get(&id) else { return Ok(Projected::NotFound); };
        let observation = self.state.receipt(done)?;
        let Some(handle) = &observation.raw else { return Ok(Projected::NotFound); };
        // Both permissions, including the exact material grant when requested,
        // must pass before a hidden observer can learn even the cut outcome.
        let (retained, material) = match material {
            Some(source) => {
                let authorized = self.authorize_material(handle, &replay, &request.replay_material(source)?,
                    catalog, policy, context);
                let read = match authorized {
                    Ok(Projected::Visible(read)) => read,
                    Ok(_) | Err(CaptureError::Claim(_) | CaptureError::Harvest(_)) => return Ok(Projected::NotFound),
                    Err(error) => return Err(error),
                };
                (read.retained, Some(read))
            }
            None => match self.authorized_raw(handle, &replay, catalog, policy, &current) {
                Ok(Projected::Visible(retained)) => (retained, None),
                Ok(_) | Err(CaptureError::Claim(_) | CaptureError::Harvest(_)) => return Ok(Projected::NotFound),
                Err(error) => return Err(error),
            }
        };
        let batch = self.ledger.batches_for(ContextId::CellSrc).iter().find(|batch| batch.seq == done.committed.seq)
            .ok_or(CaptureError::Integrity("document observation has no source batch"))?;
        self.check_capture_cut(feed, cut, context)?;
        if done.committed.seq > cut.source.seq || !batch.record_time.supported().available_by(cut.at) {
            return Err(CaptureError::AvailabilityLookahead);
        }
        let document = match material {
            Some(read) => self.open_authorized_material(read)?,
            None => self.open_authorized_raw(retained)?,
        };
        self.check_capture_cut(&document, cut, context)?;
        let Projected::Visible(_) = project_source_inputs(self.ledger, self.cas, &[&feed_input], &feed_view)?
            else { return Ok(Projected::NotFound); };
        if !matches!(retained_event(self.ledger, self.cas, dispatch.committed)?.kind,
            EventKind::Dispatch(record) if record == dispatch.value)
            || !matches!(retained_event(self.ledger, self.cas, done.committed)?.kind,
                EventKind::Complete(record) if record == done.value) {
            return Err(CaptureError::Integrity("document attempt differs from its retained source events"));
        }
        let snapshot = parse_ecollection(feed)?;
        let Some((item, descriptor)) = candidate.descriptor_in(&snapshot, attempt) else {
            return Err(CaptureError::Conflict("document request differs from the retained RSS descriptor"));
        };
        Ok(Projected::Visible(CapturedFilingDocument {
            filing_id: item.filing_id.clone(), cid: item.cid.clone(), form: item.form,
            year: item.year, period: item.period, publication: item.publication.clone(),
            status: item.status.clone(), source_class: item.source_class, descriptor: descriptor.clone(),
            feed: feed_input.raw, observation, document,
        }))
    }

    /// Select one safe unit of work per document key without spending budget.
    /// Pass retained descriptor plans alongside the current poll. Each result
    /// checks current acquisition admission and guards earlier retained work.
    /// Actual dispatch still uses prepare and its exact plan-policy checks.
    pub fn select_document_work(&self, candidates: &[DocumentPlan], catalog: &SourceCatalog,
        policy: &SourcePolicy, context: &ViewContext<'_>,
    ) -> Result<Projected<Vec<DocumentWork>>, CaptureError> {
        if self.stopped { return Err(CaptureError::Stopped); }
        if candidates.len() > fpline_harvest::ecollection::MAX_FEED_ITEMS
            .saturating_mul(fpline_harvest::ecollection::MAX_FEED_FILES)
        { return Err(CaptureError::Invalid("document work exceeds the feed bounds")); }
        self.check_policy(&PolicyPins::current(catalog, policy, context))?;
        let mut groups: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
        for (index, candidate) in candidates.iter().enumerate() {
            groups.entry(candidate.plan.idempotency_key()).or_default().push(index);
        }
        let mut result = Vec::with_capacity(groups.len());
        for indices in groups.values_mut() {
            indices.sort_by_key(|index| {
                let candidate = &candidates[*index];
                (candidate.observed_at(), candidate.snapshot, candidate.descriptor.record,
                    candidate.descriptor.path.clone(), candidate.plan.fingerprint())
            });
            let first = &candidates[indices[0]];
            let committed_plan = self.state.plans.get(first.plan.idempotency_key());
            let selected = committed_plan.and_then(|pin| indices.iter().copied()
                .find(|index| candidates[*index].plan.fingerprint() == *pin)).unwrap_or(indices[0]);
            let candidate = &candidates[selected];
            let mut usage = context.usage.clone();
            usage.sources.retain(|source, _| candidate.fetch.manifest().sources().contains(source));
            let current = ViewContext { usage: &usage, ..*context };
            let Some(admission) = visible(catalog.admit(&candidate.fetch, policy, &current)?)?
                else { return Ok(Projected::NotFound); };
            let Some(view) = visible(admission.project(catalog, policy, &current)?)?
                else { return Ok(Projected::NotFound); };
            let existing = self.state.dispatches.values()
                .filter(|record| record.value.key == candidate.plan.idempotency_key() && record.value.slot == 0)
                .max_by_key(|record| record.value.attempt);
            let (attempt, state) = match existing {
                None => (0, DocumentWorkState::Ready),
                Some(original) => {
                    let request_id = original.value.request_id;
                    if !matches!(guard_record(&original.value.admission, context, || ())?, Projected::Visible(())) {
                        return Ok(Projected::NotFound);
                    }
                    let reconciliation = self.state.reconciliations.get(&request_id);
                    if let Some(record) = reconciliation
                        && !matches!(guard_record(&record.value.admission, context, || ())?, Projected::Visible(()))
                    {
                        return Ok(Projected::NotFound);
                    }
                    let state = if original.value.plan != candidate.plan.fingerprint() {
                        DocumentWorkState::RetainedPlanRequired { plan: original.value.plan,
                            request: request_id, reserved: original.committed }
                    } else {
                        let expected_request = if original.value.attempt == 0 { &candidate.fetch } else { &candidate.retry };
                        if original.value.admission.request != expected_request.fingerprint()
                            || !original.value.admission.same_material(&view)
                        { return Err(CaptureError::Conflict("document work substituted its committed request")); }
                        if let Some(record) = reconciliation {
                            DocumentWorkState::Reconciled(self.state.reconciled_receipt(record)?)
                        } else {
                            match self.state.completions.get(&request_id) {
                                Some(done) => {
                                    let receipt = self.state.receipt(done)?;
                                    if let Some(handle) = &receipt.raw {
                                        let retained = self.state.captures.get(&handle.request_id)
                                            .ok_or(CaptureError::Integrity("document receipt lost its raw admission"))?;
                                        if !matches!(guard_record(&retained.admission, context, || ())?, Projected::Visible(())) {
                                            return Ok(Projected::NotFound);
                                        }
                                    }
                                    DocumentWorkState::Recorded(receipt)
                                },
                                None => DocumentWorkState::Pending(PendingCapture { request_id,
                                    plan: original.value.plan, reserved: original.committed, dispatched_at: original.at }),
                            }
                        }
                    };
                    (original.value.attempt, state)
                }
            };
            result.push(DocumentWork { candidate: selected, attempt, state });
        }
        Ok(Projected::Visible(result))
    }
}

/// Internal authority verification for the filing store. This checks immutable
/// provenance only and grants no right to disclose a source or its bytes.
pub(crate) fn verify_capture_evidence(ledger: &LedgerStore, cas: &CasStore, handle: &RawHandle)
    -> Result<CapturedSourceEvidence, CaptureError>
{
    if ledger.is_degraded(ContextId::CellSrc).is_some() { return Err(CaptureError::Stopped); }
    let subject = handle.request_id.to_hex();
    let mut matches = ledger.batches_for(ContextId::CellSrc).iter().flat_map(|batch| {
        let subject = &subject;
        batch.deltas.iter().enumerate().filter_map(move |(ordinal, delta)| {
            (delta.kind == RAW_KIND && delta.subject == *subject).then_some((batch, ordinal, delta))
        })
    });
    let Some((batch, ordinal, delta)) = matches.next() else {
        return Err(CaptureError::Integrity("capture has no retained raw admission"));
    };
    if matches.next().is_some() || delta.cas_root != Some(handle.cas_root)
        || delta.payload != handle.content_digest.as_bytes()
    { return Err(CaptureError::Integrity("capture raw admission is ambiguous or substituted")); }
    let reference = ContextRef { context: ContextId::CellSrc, seq: batch.seq, digest: batch.digest() };
    let event = retained_event(ledger, cas, reference)?;
    let EventKind::Complete(completion) = &event.kind else {
        return Err(CaptureError::Integrity("raw admission does not belong to a completion"));
    };
    let raw = completion.raw.as_ref().ok_or(CaptureError::Integrity("completion has no raw admission"))?;
    if raw.handle != *handle || raw.metadata.request_id != handle.request_id
        || completion.request_id != handle.request_id || completion.status != Some(200)
        || completion.disposition != CaptureDisposition::Response(ResponseDisposition::Candidate)
        || !completion.transfer_complete || raw.metadata.label != raw.admission.label
        || raw.admission.world != event.world || raw.metadata.endpoint != raw.admission.endpoint
        || raw.metadata.retrieved_at != completion.retrieved_at || raw.metadata.retrieved_at > event.at
        || raw.metadata.size != completion.received_bytes || !codec::admission_matches_event(&raw.admission, &event)
    { return Err(CaptureError::Integrity("raw evidence differs from its accepted source event")); }
    verify_raw_identity(cas, raw)?;
    Ok(CapturedSourceEvidence {
        scope: FilingDecisionScope {
            world: event.world.clone(),
            context: ScopeId::parse(ContextId::CellSrc.as_str())?,
            principal: event.principal.clone(),
            observation_policy: hash(b"fpline.capture-observation/1\0CELL-SRC-raw-delta;available-at-supported-commit;current-ReplayOpen;retained-source-restrictions"),
        },
        admission: FilingAdmission {
            sequence: batch.seq,
            ordinal: u32::try_from(ordinal).map_err(|_| CaptureError::Integrity("raw delta ordinal overflow"))?,
            available_to_decider: AvailabilityTime::Supported(batch.record_time.supported()),
            witness: batch.digest(),
            restrictions: SourceRestrictions { label: raw.admission.label.clone(), rights: raw.admission.rights.clone() },
        },
        record_time: batch.record_time,
        source_key: raw.admission.source.clone(),
        endpoint: raw.admission.endpoint.clone(),
        sources: raw.admission.sources.clone(),
        producer: event.producer.clone(),
        catalog: CatalogPin { epoch: event.policy.catalog_epoch, digest: event.policy.catalog },
        source_policy: SourcePolicyPin { epoch: event.policy.source_epoch, digest: event.policy.source },
        disclosure_epoch: event.policy.disclosure_epoch,
        disclosure_policy: event.policy.disclosure,
        material_binding: None,
        material_policy_cut: None,
    })
}

/// Canonical audit from the opaque permission-checked handoff. Filing ingestion
/// persists it at its new CELL-FIL cut, separately from the original raw cut.
pub(crate) fn material_binding_bytes(capture: &CapturedBytes) -> Result<Option<Vec<u8>>, CaptureError> {
    match (&capture.evidence.material_binding, capture.evidence.material_policy_cut) {
        (Some(view), Some(cut)) => codec::encode_material(view, cut).map(Some),
        (None, None) => Ok(None),
        _ => Err(CaptureError::Integrity("material permission lost its policy cut")),
    }
}
pub(crate) fn material_binding_reference(bytes: &[u8]) -> Result<ContextRef, CaptureError> {
    codec::decode_material(bytes).map(|(_, _, _, reference)| reference)
}

/// Structural provenance validation for the durable filing owner. The audit
/// can never replace current source or disclosure permission.
pub(crate) fn verify_material_binding(ledger: &LedgerStore, cas: &CasStore,
    original: &CapturedSourceEvidence, bytes: &[u8], handle: &RawHandle, current_at: Instant,
) -> Result<SourceRestrictions, CaptureError> {
    let (record, policy, checked_at, policy_cut) = codec::decode_material(bytes)?;
    let old = PolicyPins { catalog_epoch: original.catalog.epoch, catalog: original.catalog.digest,
        source_epoch: original.source_policy.epoch, source: original.source_policy.digest,
        disclosure_epoch: original.disclosure_epoch, disclosure: original.disclosure_policy };
    if checked_at < original.record_time.observed_at() || checked_at > current_at || !policy.follows(&old)
        || record.world != original.scope.world || record.source != original.source_key || record.endpoint != original.endpoint
        || !original.admission.restrictions.rights.sources().is_subset(record.rights.sources())
        || !original.sources.iter().all(|source| record.sources.contains(source))
        || !record.sources.iter().any(|material| material.key == original.source_key
            && material.rights.source.as_bytes() == handle.source_sha256.as_bytes()
            && original.sources.iter().any(|source| source.key == material.key && source.artifact == material.artifact
                && source.rights.terms == material.rights.terms))
    { return Err(CaptureError::Integrity("material binding differs from the captured source or its ingestion cut")); }
    verify_policy_cut(ledger, cas, original, policy_cut, &policy, checked_at)?;
    Ok(SourceRestrictions {
        label: original.admission.restrictions.label.join(&record.label)?,
        rights: original.admission.restrictions.rights.join(&record.rights)?,
    })
}

fn retained_event(ledger: &LedgerStore, cas: &CasStore, reference: ContextRef) -> Result<Event, CaptureError> {
    if ledger.is_degraded(ContextId::CellSrc).is_some() { return Err(CaptureError::Stopped); }
    if reference.context != ContextId::CellSrc { return Err(CaptureError::Integrity("policy reference is outside CELL-SRC")); }
    let batch = ledger.batches_for(ContextId::CellSrc).iter().find(|batch| batch.seq == reference.seq && batch.digest() == reference.digest)
        .ok_or(CaptureError::Integrity("source policy reference is not retained"))?;
    let mut events = batch.deltas.iter().filter(|delta| delta.kind == EVENT_KIND);
    let delta = events.next().ok_or(CaptureError::Integrity("source cut has no admission event"))?;
    if events.next().is_some() { return Err(CaptureError::Integrity("source cut has duplicate admission events")); }
    let root = delta.cas_root.ok_or(CaptureError::Integrity("source event has no CAS root"))?;
    let (_, bytes) = cas.get_verified(root)?;
    if bytes != delta.payload { return Err(CaptureError::Integrity("source event differs from CAS")); }
    let event = codec::decode(&bytes)?;
    if batch.producer != event.producer || batch.record_time.observed_at() != event.at
        || delta.subject != event.subject() || batch.deltas != event_deltas(&event, root, bytes)
    { return Err(CaptureError::Integrity("source event does not bind its complete batch")); }
    Ok(event)
}
fn verify_policy_cut(ledger: &LedgerStore, cas: &CasStore, original: &CapturedSourceEvidence,
    reference: ContextRef, policy: &PolicyPins, checked_at: Instant,
) -> Result<(), CaptureError> {
    let event = retained_event(ledger, cas, reference)?;
    let batch = ledger.batches_for(ContextId::CellSrc).iter().find(|batch| batch.seq == reference.seq)
        .ok_or(CaptureError::Integrity("source policy cut is absent"))?;
    if event.policy != *policy || event.world != original.scope.world || event.principal != original.scope.principal
        || event.producer != original.producer || reference.seq < original.admission.sequence
    { return Err(CaptureError::Integrity("material permission is outside its retained policy cut")); }
    if !batch.record_time.supported().available_by(checked_at) { return Err(CaptureError::AvailabilityLookahead); }
    Ok(())
}
fn parse_ecollection(raw: &CapturedBytes) -> Result<FeedSnapshot, CaptureError> {
    if raw.source_key() != "ferc.ecollection" {
        return Err(CaptureError::Invalid("RSS handoff requires the eCollection source"));
    }
    let feed_scope = feed_scope(&raw.metadata.endpoint)?;
    Ok(FeedSnapshot::parse(raw.bytes(), FeedCapture {
        source_sha256: raw.metadata.source_sha256,
        retrieved_at: raw.metadata.retrieved_at,
        feed_scope,
        decision: raw.scope().clone(),
        admission: raw.admission().clone(),
    })?)
}
fn feed_scope(endpoint: &str) -> Result<FeedScope, CaptureError> {
    let invalid = || CaptureError::Invalid("capture URL is not a supported eCollection RSS scope");
    let Some(query) = endpoint.strip_prefix("https://ecollection.ferc.gov/api/rssfeed") else { return Err(invalid()); };
    if query.is_empty() { return Ok(FeedScope::Current); }
    let query = query.strip_prefix('?').ok_or_else(invalid)?;
    let mut parameters = BTreeMap::new();
    for parameter in query.split('&') {
        let (key, value) = parameter.split_once('=').ok_or_else(invalid)?;
        if value.is_empty() || !value.bytes().all(|byte| byte.is_ascii_digit())
            || parameters.insert(key, value).is_some()
        { return Err(invalid()); }
    }
    if parameters.len() != 2 { return Err(invalid()); }
    let year: i32 = parameters.get("year").ok_or_else(invalid)?.parse().map_err(|_| invalid())?;
    let month: u8 = parameters.get("month").ok_or_else(invalid)?.parse().map_err(|_| invalid())?;
    if !(1900..=9999).contains(&year) || !(1..=12).contains(&month) { return Err(invalid()); }
    Ok(FeedScope::Month { year, month })
}
