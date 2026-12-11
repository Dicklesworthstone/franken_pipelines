//! Authenticated, guarded admission and reconstruction of captured declarations.
use super::*;
use fpline_claim::{Recipient, ViewerContext};
use crate::{CallerSurface, ProcessRole, ServiceNode, ServiceRoleCap, SessionCredential};

struct StoredPopulation {
    event: PopulationEvent,
    committed: ContextRef,
    record_time: TimeEvidence,
    root: Digest,
}
impl StoredPopulation {
    fn receipt(&self) -> Result<ReturnPopulationReceipt, RorStoreError> {
        Ok(ReturnPopulationReceipt { committed: self.committed, record_time: self.record_time,
            input_digest: self.event.digest()?, population_digest: self.event.population_digest })
    }
}

fn read_archive(cas: &CasStore, source: &RetainedSourceInput) -> Result<ReturnPopulationInput, RorStoreError> {
    if cas.verify_object(source.raw.cas_root)?.total_bytes > codec::MAX_POPULATION_BYTES as u64 {
        return Err(RorStoreError::Invalid("captured return population exceeds its bound"));
    }
    let bytes = cas.get_verified(source.raw.cas_root)?.1;
    if hash(&bytes) != source.raw.content_digest {
        return Err(RorStoreError::Integrity("captured return population content identity differs"));
    }
    codec::decode_population(&bytes)
}
fn retain_evidence(write: &ReturnPopulationWrite<'_>, source: &RetainedSourceInput)
    -> Result<Vec<RetainedSourceInput>, RorStoreError> {
    if write.evidence.len() >= MAX_CAPTURE_INPUTS {
        return Err(RorStoreError::Invalid("return population capture bound"));
    }
    let mut evidence = write.evidence.iter().map(|capture| retain_source_input(capture))
        .collect::<Result<Vec<_>,_>>()?;
    evidence.sort_by_key(|capture| (capture.raw.source_sha256, capture.committed));
    evidence.dedup();
    if evidence.iter().any(|capture| capture.committed == source.committed)
        || evidence.windows(2).any(|pair| (pair[0].raw.source_sha256, pair[0].committed)
            == (pair[1].raw.source_sha256, pair[1].committed)) {
        return Err(RorStoreError::Invalid("duplicate return population source admission"));
    }
    Ok(evidence)
}
fn validate_declaration(input: &ReturnPopulationInput, scope: &FilingDecisionScope,
    seed_anchor: &Anchor, decided_at: Instant,
) -> Result<(), RorStoreError> {
    let spec = input.mapping.spec();
    if &spec.scope != scope || query_cut(seed_anchor, spec.cut.at())? != spec.cut
        || spec.cut.at() != seed_anchor.record_time.observed_at()
        || spec.admission.sequence > spec.cut.sequence()
        || spec.cards.iter().any(|card| card.admission.sequence > spec.cut.sequence())
        || spec.vintage_policy != FilingVintagePolicy::LatestAsKnownAt(spec.cut.at()) {
        return Err(RorStoreError::Invalid("return declaration must retain its actual scope, seed cut and operational vintage"));
    }
    if spec.cut.at() > decided_at { return Err(ReturnError::AvailabilityLookahead.into()); }
    Ok(())
}

impl ServiceNode {
    /// Retain the captured source contract with its actual proof closure.
    /// Replay reauthorizes current rights before conflict or archive inspection.
    #[allow(clippy::too_many_arguments)]
    pub fn admit_return_population(
        &mut self, credential: &SessionCredential, peer_uid: u32,
        scope: &FilingDecisionScope, write: &ReturnPopulationWrite<'_>,
        registry: &Registry, context: &ViewContext<'_>,
    ) -> Result<Projected<ReturnPopulationCommit>, RorStoreError> {
        let session = self.sessions.authenticate(credential, peer_uid, "fplined")?.clone();
        self.sessions.require_role(&session, ServiceRoleCap::FilingWrite)?;
        self.sessions.require_role(&session, ServiceRoleCap::Harvester)?;
        self.return_population_context(&session, scope, context)?;
        if self.role != ProcessRole::Harvester || session.surface != CallerSurface::Service
            || scope.principal.as_str() != session.principal_id {
            return Err(RorStoreError::Invalid("return population admission requires its authenticated harvester/decider owner"));
        }
        if self.ledger.is_degraded(ContextId::CellFil).is_some()
            || self.ledger.is_degraded(ContextId::CellSrc).is_some() {
            return Err(RorStoreError::Integrity("return population or source authority is degraded"));
        }
        check_key(write.key)?;
        let source = retain_source_input(write.source)?;
        let evidence = retain_evidence(write, &source)?;
        let inputs: Vec<_> = std::iter::once(&source).chain(&evidence).collect();
        if !matches!(guard_inputs(&self.ledger, &inputs, context)?, Projected::Visible(())) {
            return Ok(Projected::NotFound);
        }
        // CapturedBytes is an already guarded immutable in-memory handoff. Read
        // its declaration now so every declared restriction is checked before
        // opening any retained source or filing CAS during verification.
        let input = codec::decode_population(write.source.bytes())?;
        let initial = combined_restrictions(&input, &inputs)?;
        if !permitted(&scope.world, &initial, source.raw.content_digest, context) {
            return Ok(Projected::NotFound);
        }
        if write.decided_at > context.viewer.at() { return Err(ReturnError::AvailabilityLookahead.into()); }
        let seed_anchor = self.anchor_at(input.mapping.spec().cut.anchor().as_str())
            .ok_or(RorStoreError::Invalid("return declaration seed anchor is unavailable or retired"))?;
        validate_declaration(&input, scope, seed_anchor, write.decided_at)?;
        if !matches!(guard_filing_consumer_scope(&self.ledger, scope, context, seed_anchor,
            input.mapping.spec().cut.at())?, Projected::Visible(())) { return Ok(Projected::NotFound); }
        let anchor = self.anchor_at(write.anchor)
            .ok_or(RorStoreError::Invalid("return population capture anchor is unavailable or retired"))?;
        if inputs.iter().any(|capture| capture.world != scope.world) {
            return Err(RorStoreError::Invalid("return population capture world mismatch"));
        }
        verify_pins(&input, &inputs)?;
        // The stored request's restrictions, source headers and complete seed
        // scope are also guarded before any prospective replay opens CAS.
        let Projected::Visible((existing, count)) = self.return_population_by_key(scope, write.key, context)?
            else { return Ok(Projected::NotFound); };
        let Projected::Visible(source_refs) = project_inputs(&self.ledger, &self.cas, &inputs, context)?
            else { return Ok(Projected::NotFound); };
        eligible_refs(&self.ledger, &source_refs, anchor, write.decided_at)?;
        let captured = read_archive(&self.cas, &source)?;
        if codec::encode_population(&captured)? != codec::encode_population(&input)? {
            return Err(RorStoreError::Integrity("return declaration handoff differs from its captured archive"));
        }
        let Projected::Visible(state) = filing_consumer_state(&self.ledger, &self.cas, scope, registry,
            context, seed_anchor, input.mapping.spec().cut.at())? else { return Ok(Projected::NotFound); };
        if !matches!(verify_seed_bindings(&input, &state, context)?, Projected::Visible(())) {
            return Ok(Projected::NotFound);
        }
        let restrictions = join(&initial, &state.restrictions)?;
        if !permitted(&scope.world, &restrictions, source.raw.content_digest, context) {
            return Ok(Projected::NotFound);
        }
        let refs = bounded_refs(source_refs.into_iter().chain(state.refs))?;
        eligible_refs(&self.ledger, &refs, anchor, write.decided_at)?;
        let event = PopulationEvent { scope: scope.clone(), key: write.key.into(), source, evidence,
            anchor: write.anchor.into(), decided_at: write.decided_at,
            available_to_decider: write.available_to_decider,
            declaration_cut: input.mapping.spec().cut.clone(), population_digest: input.mapping.fingerprint(),
            restrictions, refs };
        let bytes = event::encode(&event)?;
        event::decode(&bytes)?;
        let digest = event.digest()?;
        if let Some(stored) = existing {
            if stored.event.digest()? != digest {
                return Err(RorStoreError::Conflict("return population key is bound to different admitted inputs or an explicit cut"));
            }
            let Projected::Visible(_) = self.verify_return_population(&stored, registry, context)?
                else { return Ok(Projected::NotFound); };
            let receipt = stored.receipt()?;
            let anchor = self.reconcile_cell_fil_commit(receipt.committed, receipt.record_time)
                .map_err(RorStoreError::Publication)?;
            return Ok(Projected::Visible(ReturnPopulationCommit { receipt, already_prepared: true, anchor }));
        }
        if count >= MAX_RECORDS { return Err(RorStoreError::Invalid("return population admission bound reached")); }
        let head = self.ledger.head(ContextId::CellFil);
        let expected = anchor.contexts.get(&ContextId::CellFil).copied().unwrap_or(fpline_ledger::ContextHead::GENESIS);
        if head != expected {
            return Err(LedgerError::StaleWitness { context: ContextId::CellFil, subject: "*".into(),
                expected_seq: expected.seq, observed_seq: head.seq }.into());
        }
        let time = self.observe_record_time().map_err(RorStoreError::Clock)?;
        if time.observed_at() < context.viewer.at() || time.observed_at() < event.decided_at
            || event.inputs().iter().any(|source|
                source_input_checked_at(source).map_or(true, |at| at.is_some_and(|at| at > time.observed_at()))) {
            return Err(RorStoreError::Clock("admission precedes a decision, current permission check or material handoff".into()));
        }
        let viewer = ViewerContext::from_resolved(session.world.clone(), context.viewer.recipient().clone(),
            context.viewer.purpose().clone(), time.observed_at());
        let current = ViewContext { viewer: &viewer, ..*context };
        if !permitted(&scope.world, &event.restrictions, digest, &current)
            || !matches!(guard_inputs(&self.ledger, &event.inputs(), &current)?, Projected::Visible(())) {
            return Ok(Projected::NotFound);
        }
        let root = self.cas.put_bytes(&bytes)?.0.root;
        let producer = self.ledger.writer_owner(ContextId::CellFil).unwrap_or("fplined-CELL-FIL").to_owned();
        let appended = self.ledger.append_batch(ContextId::CellFil, format!("return-population-{digest}"), producer,
            "m0-dev", self.stack_lock_digest, DurabilityClass::Durable, deltas(&event, root, bytes)?,
            vec![HeadWitness { context: ContextId::CellFil, subject: "*".into(), expected_seq: head.seq,
                expected_digest: head.digest }], Some(time))?;
        let receipt = ReturnPopulationReceipt { committed: ContextRef { context: ContextId::CellFil,
            seq: appended.seq, digest: appended.digest }, record_time: time, input_digest: digest,
            population_digest: event.population_digest };
        let anchor = self.reconcile_cell_fil_commit(receipt.committed, receipt.record_time)
            .map_err(RorStoreError::Publication)?;
        Ok(Projected::Visible(ReturnPopulationCommit { receipt, already_prepared: false, anchor }))
    }

    /// Restore a declaration under current rights and bind it to a retained
    /// operational read. No result or domain state is written by this method.
    #[allow(clippy::too_many_arguments)]
    pub fn load_return_population(
        &self, credential: &SessionCredential, peer_uid: u32, scope: &FilingDecisionScope,
        request: &ReturnPopulationRequest, registry: &Registry, context: &ViewContext<'_>,
    ) -> Result<Projected<ReturnPopulationLoaded>, RorStoreError> {
        let session = self.sessions.authenticate(credential, peer_uid, "fplined")?;
        self.load_return_population_for_session(session, scope, request, registry, context)
    }

    pub(crate) fn load_return_population_for_session(
        &self, session: &crate::VerifiedSession, scope: &FilingDecisionScope,
        request: &ReturnPopulationRequest, registry: &Registry, context: &ViewContext<'_>,
    ) -> Result<Projected<ReturnPopulationLoaded>, RorStoreError> {
        self.sessions.require_role(session, ServiceRoleCap::OperatorRead)?;
        self.return_population_context(session, scope, context)?;
        let Projected::Visible(stored) = self.return_population_at(scope, request.mapping, context)?
            else { return Ok(Projected::NotFound); };
        if request.decided_at > context.viewer.at() { return Err(ReturnError::AvailabilityLookahead.into()); }
        let anchor = self.anchor_at(&request.anchor)
            .ok_or(RorStoreError::Invalid("return population read anchor is unavailable or retired"))?;
        if request.decided_at != anchor.record_time.observed_at() {
            return Err(RorStoreError::Invalid("return population read time must match its retained anchor"));
        }
        if !matches!(guard_filing_consumer_scope(&self.ledger, scope, context, anchor, request.decided_at)?, Projected::Visible(())) {
            return Ok(Projected::NotFound);
        }
        let evidence_refs = bounded_refs(stored.event.refs.iter().copied().chain([stored.committed]))?;
        eligible_refs(&self.ledger, &evidence_refs, anchor, request.decided_at)?;
        let Projected::Visible(original) = self.verify_return_population(&stored, registry, context)?
            else { return Ok(Projected::NotFound); };
        let declaration_card_digests = original.mapping.spec().cards.iter()
            .map(|card| Ok((card.construction, card.fingerprint()?)))
            .collect::<Result<BTreeMap<_,_>, RorStoreError>>()?;
        let mut spec = original.mapping.spec().clone();
        spec.cut = query_cut(anchor, request.decided_at)?;
        spec.vintage_policy = FilingVintagePolicy::LatestAsKnownAt(request.decided_at);
        spec.admission = bind_admission(&spec.admission, &stored.event, stored.committed, stored.record_time)?;
        for card in &mut spec.cards {
            card.admission = bind_admission(&card.admission, &stored.event, stored.committed, stored.record_time)?;
        }
        // Unknown or late owner availability is not replaced by an earlier
        // known service timestamp. It remains ineligible for this read.
        if !spec.admission.available_to_decider.available_by(request.decided_at)
            || spec.cards.iter().any(|card| !card.admission.available_to_decider.available_by(request.decided_at)) {
            return Err(ReturnError::AvailabilityLookahead.into());
        }
        let input = ReturnPopulationInput { mapping: ReturnPopulationMapping::from_admitted(spec)?,
            sender_taint: original.sender_taint };
        Ok(Projected::Visible(ReturnPopulationLoaded { input, receipt: stored.receipt()?,
            archive_digest: stored.event.source.raw.content_digest, restrictions: stored.event.restrictions.clone(),
            evidence_refs, declaration_cut: stored.event.declaration_cut.clone(), declaration_card_digests }))
    }

    fn return_population_context(&self, session: &crate::VerifiedSession, scope: &FilingDecisionScope,
        context: &ViewContext<'_>,
    ) -> Result<(), RorStoreError> {
        if scope.world != session.world || context.viewer.world() != &session.world
            || context.viewer.recipient() != &Recipient::Principal(ScopeId::parse(&session.principal_id)?)
            || scope.context.as_str() != ContextId::CellFil.as_str()
            || scope.observation_policy == Digest::from_bytes([0; 32])
            || context.usage.form != DisclosureForm::TypedValue {
            return Err(RorStoreError::Invalid("return population scope/viewer must match its authenticated world and typed form"));
        }
        if !matches!(context.usage.venue, DisclosureVenue::Internal(_)) { return Err(ReturnError::InternalOnly.into()); }
        Ok(())
    }

    fn guard_return_population(&self, event: &PopulationEvent, context: &ViewContext<'_>)
        -> Result<Projected<()>, RorStoreError> {
        if !permitted(&event.scope.world, &event.restrictions, event.digest()?, context)
            || !matches!(guard_inputs(&self.ledger, &event.inputs(), context)?, Projected::Visible(())) {
            return Ok(Projected::NotFound);
        }
        let seed = self.anchor_at(event.declaration_cut.anchor().as_str())
            .ok_or(RorStoreError::Integrity("retained return declaration seed cut is unavailable or retired"))?;
        if query_cut(seed, event.declaration_cut.at())? != event.declaration_cut {
            return Err(RorStoreError::Integrity("retained return declaration seed sequence differs"));
        }
        Ok(match guard_filing_consumer_scope(&self.ledger, &event.scope, context, seed, event.declaration_cut.at())? {
            Projected::Visible(()) => Projected::Visible(()), _ => Projected::NotFound,
        })
    }

    fn return_population_at(&self, scope: &FilingDecisionScope, committed: ContextRef, context: &ViewContext<'_>)
        -> Result<Projected<StoredPopulation>, RorStoreError> {
        if committed.context != ContextId::CellFil { return Ok(Projected::NotFound); }
        let batches = self.ledger.batches_for(ContextId::CellFil);
        let Ok(index) = batches.binary_search_by_key(&committed.seq, |batch| batch.seq)
            else { return Ok(Projected::NotFound); };
        let batch = &batches[index];
        if batch.digest() != committed.digest { return Ok(Projected::NotFound); }
        let rows: Vec<_> = batch.deltas.iter().filter(|row| row.kind == POPULATION_KIND).collect();
        if rows.len() != 1 { return Ok(Projected::NotFound); }
        let Ok(event) = event::decode(&rows[0].payload) else { return Ok(Projected::NotFound); };
        if &event.scope != scope || !matches!(self.guard_return_population(&event, context)?, Projected::Visible(())) {
            return Ok(Projected::NotFound);
        }
        let root = rows[0].cas_root.ok_or(RorStoreError::Integrity("return population admission has no CAS root"))?;
        Ok(Projected::Visible(StoredPopulation { event, committed, record_time: batch.record_time, root }))
    }

    fn return_population_by_key(&self, scope: &FilingDecisionScope, key: &str, context: &ViewContext<'_>)
        -> Result<Projected<(Option<StoredPopulation>, usize)>, RorStoreError> {
        let mut found = None; let mut count = 0;
        for batch in self.ledger.batches_for(ContextId::CellFil) {
            for row in batch.deltas.iter().filter(|row| row.kind == POPULATION_KIND) {
                count += 1;
                if count > MAX_RECORDS { return Ok(Projected::NotFound); }
                let Ok(event) = event::decode(&row.payload) else { return Ok(Projected::NotFound); };
                if &event.scope != scope || event.key != key { continue; }
                let committed = ContextRef { context: ContextId::CellFil, seq: batch.seq, digest: batch.digest() };
                let Projected::Visible(stored) = self.return_population_at(scope, committed, context)?
                    else { return Ok(Projected::NotFound); };
                if found.replace(stored).is_some() {
                    return Err(RorStoreError::Integrity("duplicate return population idempotency key"));
                }
            }
        }
        Ok(Projected::Visible((found, count)))
    }

    fn verify_return_population(&self, stored: &StoredPopulation, registry: &Registry, context: &ViewContext<'_>)
        -> Result<Projected<ReturnPopulationInput>, RorStoreError> {
        let event = &stored.event;
        if !matches!(self.guard_return_population(event, context)?, Projected::Visible(())) {
            return Ok(Projected::NotFound);
        }
        let anchor = self.anchor_at(&event.anchor)
            .ok_or(RorStoreError::Integrity("retained return population capture cut is unavailable or retired"))?;
        let seed = self.anchor_at(event.declaration_cut.anchor().as_str())
            .ok_or(RorStoreError::Integrity("retained return population seed cut is unavailable or retired"))?;
        let inputs = event.inputs();
        if event.decided_at > stored.record_time.observed_at()
            || event.decided_at > context.viewer.at() || event.declaration_cut.at() > event.decided_at {
            return Err(ReturnError::AvailabilityLookahead.into());
        }
        for input in &inputs {
            if input.world != event.scope.world
                || source_input_checked_at(input)?.is_some_and(|at| at > stored.record_time.observed_at()) {
                return Err(RorStoreError::Integrity("return population capture world or material-check time differs"));
            }
        }
        let Projected::Visible(source_refs) = project_inputs(&self.ledger, &self.cas, &inputs, context)?
            else { return Ok(Projected::NotFound); };
        eligible_refs(&self.ledger, &source_refs, anchor, event.decided_at)?;
        let input = read_archive(&self.cas, &event.source)?;
        validate_declaration(&input, &event.scope, seed, event.decided_at)?;
        if input.mapping.fingerprint() != event.population_digest || input.mapping.spec().cut != event.declaration_cut {
            return Err(RorStoreError::Integrity("return population declaration identity differs from authority metadata"));
        }
        verify_pins(&input, &inputs)?;
        let Projected::Visible(state) = filing_consumer_state(&self.ledger, &self.cas, &event.scope,
            registry, context, seed, event.declaration_cut.at())? else { return Ok(Projected::NotFound); };
        if !matches!(verify_seed_bindings(&input, &state, context)?, Projected::Visible(())) {
            return Ok(Projected::NotFound);
        }
        let restrictions = join(&combined_restrictions(&input, &inputs)?, &state.restrictions)?;
        let refs = bounded_refs(source_refs.into_iter().chain(state.refs))?;
        if restrictions != event.restrictions || refs != event.refs {
            return Err(RorStoreError::Integrity("return population restrictions or causal dependencies differ from retained evidence"));
        }
        eligible_refs(&self.ledger, &refs, anchor, event.decided_at)?;
        let bytes = event::encode(event)?;
        if self.cas.verify_object(stored.root)?.total_bytes != bytes.len() as u64
            || self.cas.get_verified(stored.root)?.1 != bytes {
            return Err(RorStoreError::Integrity("return population admission CAS differs from authority metadata"));
        }
        let batches = self.ledger.batches_for(ContextId::CellFil);
        let index = batches.binary_search_by_key(&stored.committed.seq, |batch| batch.seq)
            .map_err(|_| RorStoreError::Integrity("return population admission disappeared"))?;
        if batches[index].deltas != deltas(event, stored.root, bytes)? {
            return Err(RorStoreError::Integrity("return population committed bundle differs from retained authority"));
        }
        Ok(Projected::Visible(input))
    }
}
