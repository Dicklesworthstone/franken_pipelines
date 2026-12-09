//! Authenticated source-owner admission and whole-anchor publication.
use super::*;
use fpline_claim::{DisclosureForm, Recipient, ViewerContext};
use crate::{ProcessRole, ServiceNode, ServiceRoleCap, SessionCredential};

impl ServiceNode {
    /// Retain an independently constituted legal act and its actual governed
    /// source/status captures in CELL-REG. This does not qualify the issuer's
    /// legal interpretation or promote eTariff display state into authority.
    #[allow(clippy::too_many_arguments)]
    pub fn admit_legal_fact(
        &mut self, credential: &SessionCredential, peer_uid: u32,
        scope: &FilingDecisionScope, write: &LegalWrite<'_>,
        registry: &Registry, context: &ViewContext<'_>,
    ) -> Result<Projected<LegalCommit>, LegalStoreError> {
        let session = self.sessions.authenticate(credential, peer_uid, "fplined")?.clone();
        self.sessions.require_role(&session, ServiceRoleCap::FilingWrite)?;
        self.sessions.require_role(&session, ServiceRoleCap::Harvester)?;
        self.legal_owner_context(&session, scope, context)?;
        if self.role != ProcessRole::Harvester {
            return Err(LegalStoreError::Invalid("legal admission requires its authenticated harvester owner"));
        }
        if self.ledger.is_degraded(ContextId::CellReg).is_some() {
            return Err(LegalStoreError::Integrity("legal authority writer is degraded"));
        }
        let Projected::Visible(prepared) = prepare(&self.ledger, &self.cas, scope, write, registry, context)?
            else { return Ok(Projected::NotFound); };
        let (receipt, already_prepared) = match prepared {
            Prepared::Replay(receipt) => (receipt, true),
            Prepared::Fresh { event, archive, expected_head } => {
                // Exact replay requires no new clock or durable mutation. A
                // fresh admission observes one actual record clock only after
                // all current guards, source verification and canonical checks.
                let time = self.observe_record_time().map_err(LegalStoreError::Clock)?;
                if time.observed_at() < context.viewer.at() {
                    return Err(LegalStoreError::Invalid("legal record clock precedes its current permission check"));
                }
                let viewer = ViewerContext::from_resolved(session.world,
                    context.viewer.recipient().clone(), context.viewer.purpose().clone(), time.observed_at());
                let current = ViewContext { viewer: &viewer, ..*context };
                if !permitted(&event, &current) || !permitted_archive(&event, &current)
                    || !matches!(guard_inputs(&self.ledger, &event.inputs(), &current)?, Projected::Visible(())) {
                    return Ok(Projected::NotFound);
                }
                if !matches!(read::guard_write_scope(&self.ledger, scope, &current)?, Projected::Visible(())) {
                    return Ok(Projected::NotFound);
                }
                let producer = self.ledger.writer_owner(ContextId::CellReg)
                    .unwrap_or("fplined-CELL-REG").to_owned();
                (commit(&mut self.ledger, &mut self.cas, event, archive, expected_head,
                    producer, self.stack_lock_digest, time)?, false)
            }
        };
        let anchor = self.reconcile_admitted_legal(&receipt)?;
        Ok(Projected::Visible(LegalCommit { receipt, already_prepared, anchor }))
    }

    /// Select a complete effective interval using the actual native CELL-REG
    /// sequence in a retained anchor. Current permissions remain independent
    /// from the original decider's historical availability and causal clocks.
    #[allow(clippy::too_many_arguments)]
    pub fn read_admitted_legal(
        &self, credential: &SessionCredential, peer_uid: u32,
        scope: &FilingDecisionScope, request: &LegalRead,
        registry: &Registry, context: &ViewContext<'_>,
    ) -> Result<Projected<Result<StoredLegalSelection, RecordError>>, LegalStoreError> {
        let session = self.sessions.authenticate(credential, peer_uid, "fplined")?;
        self.sessions.require_role(session, ServiceRoleCap::OperatorRead)?;
        self.legal_owner_context(session, scope, context)?;
        let anchor = self.anchor_at(&request.anchor)
            .ok_or(LegalStoreError::Invalid("legal anchor is unavailable or retired"))?;
        read_legal_selection(&self.ledger, &self.cas, scope, &request.instrument,
            request.effective, registry, context, anchor, request.decided_at)
    }

    fn legal_owner_context(
        &self, session: &crate::VerifiedSession, scope: &FilingDecisionScope,
        context: &ViewContext<'_>,
    ) -> Result<(), LegalStoreError> {
        if scope.world != session.world || context.viewer.world() != &session.world
            || scope.principal.as_str() != session.principal_id
            || context.viewer.recipient() != &Recipient::Principal(ScopeId::parse(&session.principal_id)?)
            || scope.context.as_str() != ContextId::CellReg.as_str()
            || scope.observation_policy == Digest::from_bytes([0; 32])
            || context.usage.form != DisclosureForm::TypedValue {
            return Err(LegalStoreError::Invalid("legal scope/viewer differs from its authenticated owner, world or read form"));
        }
        Ok(())
    }

    fn reconcile_admitted_legal(&mut self, receipt: &LegalAdmissionReceipt) -> Result<String, LegalStoreError> {
        verify_reference(&self.ledger, receipt.committed)?;
        if receipt.committed.context != ContextId::CellReg {
            return Err(LegalStoreError::Integrity("legal reconciliation requires a CELL-REG commit"));
        }
        let head = self.ledger.head(ContextId::CellReg);
        self.supervisor.record_verified_commit(ContextId::CellReg.as_str(), head.seq)
            .map_err(|error| LegalStoreError::Publication(error.to_string()))?;
        if let Some(anchor) = self.latest_anchor_id.as_deref().and_then(|id| self.anchor_at(id))
            && anchor.contexts.get(&ContextId::CellReg).is_some_and(|actual| *actual == head) {
            return Ok(anchor.anchor_id.clone());
        }
        let time = self.ledger.all_heads().keys().filter_map(|context|
            self.ledger.batches_for(*context).last().map(|batch| batch.record_time))
            .max_by_key(|time| time.observed_at()).unwrap_or(receipt.record_time);
        self.publish_current_anchor_with_evidence(time).map_err(LegalStoreError::Publication)
    }
}

fn prepare(
    ledger: &LedgerStore, cas: &CasStore, scope: &FilingDecisionScope,
    write: &LegalWrite<'_>, registry: &Registry, context: &ViewContext<'_>,
) -> Result<Projected<Prepared>, LegalStoreError> {
    if write.key.is_empty() || write.key.len() > 1024
        || write.sources.is_empty() || write.sources.len() > MAX_SOURCE_INPUTS {
        return Err(LegalStoreError::Invalid("legal admission requires a bounded key and one to 256 sources"));
    }
    if write.sources.iter().copied().chain(std::iter::once(write.evidence)).any(|capture|
        capture.scope().world != scope.world || capture.scope().principal != scope.principal) {
        return Err(LegalStoreError::Invalid("legal source handoff belongs to another owner or world"));
    }
    let mut sources = write.sources.iter().map(|capture| retain_source_input(capture))
        .collect::<Result<Vec<_>, _>>()?;
    sources.sort_by_key(|source| source.raw.source_sha256);
    let evidence = retain_source_input(write.evidence)?;
    if sources.windows(2).any(|pair| pair[0].raw.source_sha256 == pair[1].raw.source_sha256)
        || sources.iter().any(|source| source.raw.source_sha256 == evidence.raw.source_sha256) {
        return Err(LegalStoreError::Invalid("legal source captures must be unique and separate from owner evidence"));
    }
    let inputs: Vec<_> = sources.iter().chain(std::iter::once(&evidence)).collect();
    if !matches!(guard_inputs(ledger, &inputs, context)?, Projected::Visible(())) {
        return Ok(Projected::NotFound);
    }
    let projected = match write.fact.project(context) {
        Ok(projected) => projected,
        Err(ClaimError::Refused(_)) => return Ok(Projected::NotFound),
        Err(error) => return Err(error.into()),
    };
    let Some(view) = shown(projected)? else { return Ok(Projected::NotFound); };
    let projected = match write.fact.project_archive(context) {
        Ok(projected) => projected,
        Err(ClaimError::Refused(_)) => return Ok(Projected::NotFound),
        Err(error) => return Err(error.into()),
    };
    let Some(archive) = shown(projected)? else { return Ok(Projected::NotFound); };
    let mut event = Event {
        scope: scope.clone(), key: write.key.into(), fact: write.fact.id(),
        fact_root: Digest::from_bytes([0; 32]), disclosure: archive.disclosure_for_storage().clone(),
        instrument: view.instrument().identity.clone(), previous: write.fact.supersedes(),
        act_time: view.act().time(), publication_time: view.time().publication_time(),
        available_to_decider: write.available_to_decider, sources, evidence,
        source_refs: Vec::new(), refs: Vec::new(),
    };
    if !permitted(&event, context) || !permitted_archive(&event, context)
        || !matches!(read::guard_write_scope(ledger, scope, context)?, Projected::Visible(())) {
        return Ok(Projected::NotFound);
    }
    validate_bindings(&event, &view)?;
    let Projected::Visible(verified) = verify_inputs(ledger, cas, &event.inputs(), context)?
        else { return Ok(Projected::NotFound); };
    event.source_refs = verified.iter().flat_map(|source| source.refs.iter().copied())
        .collect::<BTreeSet<_>>().into_iter().collect();
    let verified_sources = source_evidence(&event, verified)?;
    let head = ledger.head(ContextId::CellReg);
    let Projected::Visible(mut state) = read::recover(ledger, cas, scope, registry, context, head.seq, None, None)?
        else { return Ok(Projected::NotFound); };
    event.refs = required_refs(&event, &state)?;
    let input_digest = event.input_digest()?;
    if let Some(receipt) = state.receipts.get(write.key) {
        if receipt.input_digest != input_digest {
            return Err(LegalStoreError::Conflict("legal idempotency key names a different admitted input"));
        }
        return Ok(Projected::Visible(Prepared::Replay(receipt.clone())));
    }
    if state.facts.contains_key(&event.fact) {
        return Err(LegalStoreError::Conflict("immutable legal record is already admitted under another key"));
    }
    if state.facts.len() >= MAX_EVENTS {
        return Err(LegalStoreError::Invalid("legal authority history exceeds its bounded scope"));
    }
    let previous = event.previous.and_then(|id| state.facts.get(&id).map(|value| &value.fact));
    let fact = LegalFact::restore(event.fact, &scope.world, archive.body(), registry, previous)?;
    fact.verify_storage_disclosure(&event.disclosure)?;
    let seq = head.seq.checked_add(1).ok_or(LegalStoreError::Invalid("legal authority sequence exhausted"))?;
    let preview = ContextRef { context: ContextId::CellReg, seq, digest: input_digest };
    state.facts.insert(event.fact, RetainedFact { fact, event: event.clone(), committed: preview, sources: verified_sources });
    histories(&state)?;
    // The placeholder root has the same encoded width as the eventual CAS
    // root, so every bounded decoder check happens before the first CAS write.
    codec::decode(&codec::encode(&event)?)?;
    Ok(Projected::Visible(Prepared::Fresh { event, archive,
        expected_head: ContextRef { context: ContextId::CellReg, seq: head.seq, digest: head.digest } }))
}

#[allow(clippy::too_many_arguments)]
fn commit(
    ledger: &mut LedgerStore, cas: &mut CasStore, mut event: Event,
    archive: RecordArchive, expected_head: ContextRef, producer: String,
    stack_lock: Digest, time: TimeEvidence,
) -> Result<LegalAdmissionReceipt, LegalStoreError> {
    validate_time(ledger, &event, time)?;
    event.fact_root = cas.put_bytes(archive.body())?.0.root;
    let bytes = codec::encode(&event)?;
    let root = cas.put_bytes(&bytes)?.0.root;
    let input_digest = event.input_digest()?;
    let appended = ledger.append_batch(ContextId::CellReg, format!("legal-admitted-{input_digest}"),
        producer, "m0-dev", stack_lock, DurabilityClass::Durable, event_deltas(&event, root, bytes),
        vec![HeadWitness { context: ContextId::CellReg, subject: "*".into(),
            expected_seq: expected_head.seq, expected_digest: expected_head.digest }], Some(time))?;
    Ok(LegalAdmissionReceipt { fact: event.fact, committed: ContextRef {
        context: ContextId::CellReg, seq: appended.seq, digest: appended.digest }, record_time: time, input_digest })
}
