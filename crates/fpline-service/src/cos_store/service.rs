//! Authenticated owner path from captured mapping and retained filing authority
//! to an exact, recoverable internal calculation. No numeric input is accepted.
use super::*;
use fpline_claim::{Recipient, ViewerContext};
use crate::{CallerSurface, ProcessRole, ServiceNode, ServiceRoleCap, SessionCredential};

struct StoredMapping {
    event: MappingEvent,
    committed: ContextRef,
    record_time: TimeEvidence,
    root: Digest,
}
impl StoredMapping {
    fn receipt(&self) -> Result<Page700MappingReceipt, CosStoreError> {
        Ok(Page700MappingReceipt { committed: self.committed, record_time: self.record_time,
            input_digest: self.event.digest()?, mapping_digest: self.event.source.raw.content_digest })
    }
}
struct StoredCos {
    event: CosEvent,
    committed: ContextRef,
    record_time: TimeEvidence,
    root: Digest,
}
impl StoredCos {
    fn receipt(&self) -> Result<Page700CosReceipt, CosStoreError> {
        Ok(Page700CosReceipt { id: self.event.id(), committed: self.committed,
            record_time: self.record_time, input_digest: self.event.input_digest()?,
            archive_digest: self.event.archive_digest })
    }
}

fn verify_bytes(cas: &CasStore, root: Digest, expected: &[u8]) -> Result<(), CosStoreError> {
    // Check the manifest before allocating: a small authority event cannot be
    // replaced by an unbounded object bearing an unrelated manifest root.
    if cas.verify_object(root)?.total_bytes != expected.len() as u64
        || cas.get_verified(root)?.1 != expected {
        return Err(CosStoreError::Integrity("Page 700 canonical CAS bytes differ from their authority"));
    }
    Ok(())
}

impl ServiceNode {
    /// Freeze seven roles against the actual extractor provenance and a captured
    /// ConceptMap. The service supplies admission sequence and record evidence.
    #[allow(clippy::too_many_arguments)]
    pub fn admit_page700_mapping(
        &mut self, credential: &SessionCredential, peer_uid: u32,
        scope: &FilingDecisionScope, write: &Page700MappingWrite<'_>,
        registry: &Registry, context: &ViewContext<'_>,
    ) -> Result<Projected<Page700MappingCommit>, CosStoreError> {
        let session = self.sessions.authenticate(credential, peer_uid, "fplined")?.clone();
        self.sessions.require_role(&session, ServiceRoleCap::FilingWrite)?;
        self.sessions.require_role(&session, ServiceRoleCap::Harvester)?;
        self.cos_context(&session, scope, context)?;
        if self.role != ProcessRole::Harvester || session.surface != CallerSurface::Service
            || scope.principal.as_str() != session.principal_id {
            return Err(CosStoreError::Invalid("Page 700 mapping requires its authenticated harvester/decider owner"));
        }
        if self.ledger.is_degraded(ContextId::CellFil).is_some()
            || self.ledger.is_degraded(ContextId::CellSrc).is_some() {
            return Err(CosStoreError::Integrity("Page 700 mapping or source authority is degraded"));
        }
        check_key(write.key)?;
        if write.seeds.len() != Page700Line::ALL.len() {
            return Err(CosStoreError::Invalid("exactly seven Page 700 seed bindings required"));
        }
        let source = retain_source_input(write.source)?;
        let initial = internal(&source.restrictions, &Label::public())?;
        if !permitted(&scope.world, &initial, source.raw.content_digest, context) {
            return Ok(Projected::NotFound);
        }
        if write.decided_at > context.viewer.at() { return Err(CosError::AvailabilityLookahead.into()); }
        let anchor = self.anchor_at(write.anchor)
            .ok_or(CosStoreError::Invalid("Page 700 seed anchor is unavailable or retired"))?;
        if !matches!(guard_filing_consumer_scope(&self.ledger, scope, context, anchor, write.decided_at)?, Projected::Visible(())) {
            return Ok(Projected::NotFound);
        }
        let Projected::Visible(verified) = project_source_inputs(&self.ledger, &self.cas, &[&source], context)?
            else { return Ok(Projected::NotFound); };
        if source.world != scope.world { return Err(CosStoreError::Invalid("Page 700 mapping source world mismatch")); }
        eligible_refs(&self.ledger, &verified[0].refs, anchor, write.decided_at)?;
        let Projected::Visible(state) = filing_consumer_state(&self.ledger, &self.cas, scope,
            registry, context, anchor, write.decided_at)? else { return Ok(Projected::NotFound); };
        let restrictions = internal(&join(&source.restrictions, &state.restrictions)?, &Label::public())?;
        if !permitted(&scope.world, &restrictions, source.raw.content_digest, context) {
            return Ok(Projected::NotFound);
        }
        let mut seeds = write.seeds.clone(); seeds.sort_by_key(|seed| seed.line);
        let event = MappingEvent { scope: scope.clone(), key: write.key.into(), source,
            anchor: write.anchor.into(), decided_at: write.decided_at,
            available_to_decider: write.available_to_decider, construction: write.construction.clone(),
            calendar_year: write.calendar_year, reporting_utc_offset_seconds: write.reporting_utc_offset_seconds,
            seeds, restrictions, refs: bounded_refs(verified[0].refs.iter().chain(&state.refs).copied())? };
        let map = read_mapping_bytes(&self.cas, &event.source)?;
        let bound = bindings(&event, &map, &state)?;
        let head = self.ledger.head(ContextId::CellFil);
        let next = head.seq.checked_add(1).ok_or(CosStoreError::Invalid("Page 700 mapping sequence exhausted"))?;
        // Validate all semantic bindings before the first durable write. The
        // actual append, never this prospective value, supplies the receipt.
        rules(&event, bound, ContextRef { context: ContextId::CellFil, seq: next, digest: head.digest },
            query_cut(anchor, write.decided_at)?, FilingVintagePolicy::LatestAsKnownAt(write.decided_at))?;
        let bytes = codec::encode_mapping(&event)?;
        codec::decode_mapping(&bytes)?;
        let digest = event.digest()?;
        let Projected::Visible((existing, count)) = self.mapping_by_key(scope, write.key, context)?
            else { return Ok(Projected::NotFound); };
        if let Some(stored) = existing {
            if stored.event.digest()? != digest {
                return Err(CosStoreError::Conflict("Page 700 mapping key is already bound to different admitted inputs"));
            }
            let Projected::Visible(_) = self.verify_mapping(&stored, registry, context)?
                else { return Ok(Projected::NotFound); };
            let receipt = stored.receipt()?;
            let anchor = self.reconcile_cell_fil_commit(receipt.committed, receipt.record_time)
                .map_err(CosStoreError::Publication)?;
            return Ok(Projected::Visible(Page700MappingCommit { receipt, already_prepared: true, anchor }));
        }
        if count >= MAX_RECORDS { return Err(CosStoreError::Invalid("Page 700 mapping admission bound reached")); }
        let time = self.cos_record_time(context, write.decided_at)?;
        let viewer = ViewerContext::from_resolved(session.world.clone(), context.viewer.recipient().clone(),
            context.viewer.purpose().clone(), time.observed_at());
        let current = ViewContext { viewer: &viewer, ..*context };
        if !permitted(&scope.world, &event.restrictions, digest, &current) {
            return Ok(Projected::NotFound);
        }
        let root = self.cas.put_bytes(&bytes)?.0.root;
        let producer = self.ledger.writer_owner(ContextId::CellFil).unwrap_or("fplined-CELL-FIL").to_owned();
        let appended = self.ledger.append_batch(ContextId::CellFil, format!("page700-mapping-{digest}"), producer,
            "m0-dev", self.stack_lock_digest, DurabilityClass::Durable, mapping_delta(&event, root, bytes)?,
            vec![HeadWitness { context: ContextId::CellFil, subject: "*".into(), expected_seq: head.seq,
                expected_digest: head.digest }], Some(time))?;
        let receipt = Page700MappingReceipt { committed: ContextRef { context: ContextId::CellFil,
            seq: appended.seq, digest: appended.digest }, record_time: time, input_digest: digest,
            mapping_digest: event.source.raw.content_digest };
        let anchor = self.reconcile_cell_fil_commit(receipt.committed, receipt.record_time)
            .map_err(CosStoreError::Publication)?;
        Ok(Projected::Visible(Page700MappingCommit { receipt, already_prepared: false, anchor }))
    }

    /// Resolve seven real FilingSelections at the retained input cut, returning
    /// exact signed cents and the full archive digest for a storage grant.
    #[allow(clippy::too_many_arguments)]
    pub fn compute_page700_cos(
        &self, credential: &SessionCredential, peer_uid: u32, scope: &FilingDecisionScope,
        request: &Page700CosRequest, registry: &Registry, context: &ViewContext<'_>,
    ) -> Result<Projected<Page700CosComputed>, CosStoreError> {
        let session = self.sessions.authenticate(credential, peer_uid, "fplined")?;
        self.compute_page700_cos_for_session(session, scope, request, registry, context, None)
    }

    /// Shared verified-session boundary for the owner API and tariff.cos. The
    /// transport resolves its current context and retained cut independently.
    /// Its optional routing coordinates only narrow the admitted mapping.
    pub(crate) fn compute_page700_cos_for_session(
        &self, session: &crate::VerifiedSession, scope: &FilingDecisionScope,
        request: &Page700CosRequest, registry: &Registry, context: &ViewContext<'_>,
        expected: Option<(&ScopeId, i32)>,
    ) -> Result<Projected<Page700CosComputed>, CosStoreError> {
        self.sessions.require_role(session, ServiceRoleCap::OperatorRead)?;
        self.cos_context(session, scope, context)?;
        Ok(match self.prepare_cos(scope, request, registry, context, expected)? {
            Projected::Visible(prepared) => Projected::Visible(prepared.projected()),
            _ => Projected::NotFound,
        })
    }

    /// Persist a source-reproducible, screen-only internal result. Its complete
    /// archive requires an exact Artifact grant for every material source.
    #[allow(clippy::too_many_arguments)]
    pub fn record_page700_cos(
        &mut self, credential: &SessionCredential, peer_uid: u32, scope: &FilingDecisionScope,
        key: &str, request: &Page700CosRequest, registry: &Registry, context: &ViewContext<'_>,
    ) -> Result<Projected<Page700CosCommit>, CosStoreError> {
        let session = self.sessions.authenticate(credential, peer_uid, "fplined")?.clone();
        self.sessions.require_role(&session, ServiceRoleCap::FilingWrite)?;
        self.sessions.require_role(&session, ServiceRoleCap::OperatorRead)?;
        self.cos_context(&session, scope, context)?;
        if scope.principal.as_str() != session.principal_id || session.surface != CallerSurface::Service {
            return Err(CosStoreError::Invalid("Page 700 recording requires its authenticated decider service owner"));
        }
        if self.ledger.is_degraded(ContextId::CellScr).is_some() {
            return Err(CosStoreError::Integrity("Page 700 result authority is degraded"));
        }
        check_key(key)?;
        // Old headers are guarded before inspecting even the proposed inputs.
        let Projected::Visible((existing, count)) = self.cos_by_key(scope, key, context)?
            else { return Ok(Projected::NotFound); };
        let Projected::Visible(prepared) = self.prepare_cos(scope, request, registry, context, None)?
            else { return Ok(Projected::NotFound); };
        let mut event = CosEvent { scope: scope.clone(), key: key.into(), request: request.clone(),
            archive_digest: prepared.digest(), archive_root: Digest::from_bytes([0; 32]),
            restrictions: prepared.restrictions.clone(), refs: prepared.refs.clone() };
        let digest = event.input_digest()?;
        codec::decode_cos(&codec::encode_cos(&event)?)?;
        if let Some(stored) = existing {
            if stored.event.input_digest()? != digest {
                return Err(CosStoreError::Conflict("Page 700 calculation key is already bound to different admitted inputs"));
            }
            self.verify_cos_bundle(&stored, &prepared)?;
            let receipt = stored.receipt()?;
            let anchor = self.reconcile_cos_commit(receipt.committed, receipt.record_time)?;
            return Ok(Projected::Visible(Page700CosCommit { receipt, already_prepared: true, anchor }));
        }
        if count >= MAX_RECORDS { return Err(CosStoreError::Invalid("Page 700 calculation admission bound reached")); }
        if !archive_permitted(scope, &prepared, context) { return Ok(Projected::NotFound); }
        let time = self.cos_record_time(context, request.decided_at)?;
        let viewer = ViewerContext::from_resolved(session.world.clone(), context.viewer.recipient().clone(),
            context.viewer.purpose().clone(), time.observed_at());
        let current = ViewContext { viewer: &viewer, ..*context };
        if !archive_permitted(scope, &prepared, &current) { return Ok(Projected::NotFound); }
        let head = self.ledger.head(ContextId::CellScr);
        event.archive_root = self.cas.put_bytes(&prepared.archive)?.0.root;
        let bytes = codec::encode_cos(&event)?;
        let root = self.cas.put_bytes(&bytes)?.0.root;
        let producer = self.ledger.writer_owner(ContextId::CellScr).unwrap_or("fplined-CELL-SCR").to_owned();
        let appended = self.ledger.append_batch(ContextId::CellScr, format!("page700-cos-{digest}"), producer,
            "m0-dev", self.stack_lock_digest, DurabilityClass::Durable, cos_deltas(&event, root, bytes),
            vec![HeadWitness { context: ContextId::CellScr, subject: "*".into(), expected_seq: head.seq,
                expected_digest: head.digest }], Some(time))?;
        let receipt = Page700CosReceipt { id: event.id(), committed: ContextRef { context: ContextId::CellScr,
            seq: appended.seq, digest: appended.digest }, record_time: time, input_digest: digest,
            archive_digest: event.archive_digest };
        let anchor = self.reconcile_cos_commit(receipt.committed, receipt.record_time)?;
        Ok(Projected::Visible(Page700CosCommit { receipt, already_prepared: false, anchor }))
    }

    /// Recompute and verify the original immutable input cut under current
    /// rights. Newer filings cannot silently change a retained calculation.
    #[allow(clippy::too_many_arguments)]
    pub fn read_page700_cos(
        &self, credential: &SessionCredential, peer_uid: u32, scope: &FilingDecisionScope,
        committed: ContextRef, registry: &Registry, context: &ViewContext<'_>,
    ) -> Result<Projected<Page700CosRecord>, CosStoreError> {
        let session = self.sessions.authenticate(credential, peer_uid, "fplined")?;
        self.sessions.require_role(session, ServiceRoleCap::OperatorRead)?;
        self.cos_context(session, scope, context)?;
        let Projected::Visible(stored) = self.cos_at(scope, committed, context)?
            else { return Ok(Projected::NotFound); };
        let Projected::Visible(prepared) = self.prepare_cos(scope, &stored.event.request, registry, context, None)?
            else { return Ok(Projected::NotFound); };
        self.verify_cos_bundle(&stored, &prepared)?;
        Ok(Projected::Visible(Page700CosRecord { receipt: stored.receipt()?, view: prepared.view }))
    }

    fn cos_context(&self, session: &crate::VerifiedSession, scope: &FilingDecisionScope,
        context: &ViewContext<'_>,
    ) -> Result<(), CosStoreError> {
        if scope.world != session.world || context.viewer.world() != &session.world
            || context.viewer.recipient() != &Recipient::Principal(ScopeId::parse(&session.principal_id)?)
            || scope.context.as_str() != ContextId::CellFil.as_str()
            || scope.observation_policy == Digest::from_bytes([0; 32])
            || context.usage.form != DisclosureForm::TypedValue {
            return Err(CosStoreError::Invalid("Page 700 scope/viewer does not match its authenticated world and typed form"));
        }
        if !matches!(context.usage.venue, DisclosureVenue::Internal(_)) {
            return Err(CosError::InternalOnly.into());
        }
        Ok(())
    }

    fn cos_record_time(&self, context: &ViewContext<'_>, decided_at: Instant) -> Result<TimeEvidence, CosStoreError> {
        let time = self.observe_record_time().map_err(CosStoreError::Clock)?;
        if time.observed_at() < context.viewer.at() || time.observed_at() < decided_at {
            return Err(CosStoreError::Clock("record precedes the current permission check or calculation decision".into()));
        }
        Ok(time)
    }

    fn mapping_at(&self, scope: &FilingDecisionScope, committed: ContextRef,
        context: &ViewContext<'_>,
    ) -> Result<Projected<StoredMapping>, CosStoreError> {
        if committed.context != ContextId::CellFil { return Ok(Projected::NotFound); }
        let batches = self.ledger.batches_for(ContextId::CellFil);
        let Ok(index) = batches.binary_search_by_key(&committed.seq, |batch| batch.seq)
            else { return Ok(Projected::NotFound); };
        let batch = &batches[index];
        if batch.digest() != committed.digest { return Ok(Projected::NotFound); }
        let rows = batch.deltas.iter().filter(|delta| delta.kind == MAPPING_KIND).collect::<Vec<_>>();
        if rows.len() != 1 { return Ok(Projected::NotFound); }
        let Ok(event) = codec::decode_mapping(&rows[0].payload) else { return Ok(Projected::NotFound); };
        if &event.scope != scope || !permitted(&scope.world, &event.restrictions, hash(&rows[0].payload), context) {
            return Ok(Projected::NotFound);
        }
        let root = rows[0].cas_root.ok_or(CosStoreError::Integrity("Page 700 mapping event has no CAS root"))?;
        Ok(Projected::Visible(StoredMapping { event, committed, record_time: batch.record_time, root }))
    }

    fn mapping_by_key(&self, scope: &FilingDecisionScope, key: &str, context: &ViewContext<'_>)
        -> Result<Projected<(Option<StoredMapping>, usize)>, CosStoreError> {
        let mut found = None; let mut count = 0;
        for batch in self.ledger.batches_for(ContextId::CellFil) {
            for row in batch.deltas.iter().filter(|delta| delta.kind == MAPPING_KIND) {
                count += 1; if count > MAX_RECORDS { return Ok(Projected::NotFound); }
                let Ok(event) = codec::decode_mapping(&row.payload) else { return Ok(Projected::NotFound); };
                if event.scope != *scope || event.key != key { continue; }
                let committed = ContextRef { context: ContextId::CellFil, seq: batch.seq, digest: batch.digest() };
                let Projected::Visible(stored) = self.mapping_at(scope, committed, context)?
                    else { return Ok(Projected::NotFound); };
                if found.replace(stored).is_some() { return Err(CosStoreError::Integrity("duplicate Page 700 mapping idempotency key")); }
            }
        }
        Ok(Projected::Visible((found, count)))
    }

    fn verify_mapping(&self, stored: &StoredMapping, registry: &Registry, context: &ViewContext<'_>)
        -> Result<Projected<(ConceptMap, Vec<Page700Binding>)>, CosStoreError> {
        let event = &stored.event;
        let anchor = self.anchor_at(&event.anchor)
            .ok_or(CosStoreError::Integrity("retained Page 700 seed cut is unavailable or retired"))?;
        if !matches!(guard_filing_consumer_scope(&self.ledger, &event.scope, context, anchor, event.decided_at)?, Projected::Visible(())) {
            return Ok(Projected::NotFound);
        }
        let Projected::Visible(inputs) = project_source_inputs(&self.ledger, &self.cas, &[&event.source], context)?
            else { return Ok(Projected::NotFound); };
        if event.source.world != event.scope.world || event.decided_at > stored.record_time.observed_at()
            || source_input_checked_at(&event.source)?.is_some_and(|at| at > stored.record_time.observed_at()) {
            return Err(CosStoreError::Integrity("Page 700 mapping scope or record-time binding differs"));
        }
        eligible_refs(&self.ledger, &inputs[0].refs, anchor, event.decided_at)?;
        let Projected::Visible(state) = filing_consumer_state(&self.ledger, &self.cas, &event.scope,
            registry, context, anchor, event.decided_at)? else { return Ok(Projected::NotFound); };
        let expected = internal(&join(&event.source.restrictions, &state.restrictions)?, &Label::public())?;
        let refs = bounded_refs(inputs[0].refs.iter().chain(&state.refs).copied())?;
        if event.restrictions != expected || event.refs != refs {
            return Err(CosStoreError::Integrity("Page 700 mapping source restrictions or causal dependencies differ"));
        }
        let bytes = codec::encode_mapping(event)?;
        verify_bytes(&self.cas, stored.root, &bytes)?;
        let batches = self.ledger.batches_for(ContextId::CellFil);
        let index = batches.binary_search_by_key(&stored.committed.seq, |batch| batch.seq)
            .map_err(|_| CosStoreError::Integrity("Page 700 mapping authority disappeared"))?;
        if batches[index].deltas != mapping_delta(event, stored.root, bytes)? {
            return Err(CosStoreError::Integrity("Page 700 mapping committed bundle differs"));
        }
        let map = read_mapping_bytes(&self.cas, &event.source)?;
        let bound = bindings(event, &map, &state)?;
        Ok(Projected::Visible((map, bound)))
    }

    fn prepare_cos(&self, scope: &FilingDecisionScope, request: &Page700CosRequest,
        registry: &Registry, context: &ViewContext<'_>, expected: Option<(&ScopeId, i32)>,
    ) -> Result<Projected<PreparedCos>, CosStoreError> {
        let Projected::Visible(mapping) = self.mapping_at(scope, request.mapping, context)?
            else { return Ok(Projected::NotFound); };
        let initial = internal(&mapping.event.restrictions, &request.sender)?;
        if !permitted(&scope.world, &initial, mapping.event.digest()?, context) { return Ok(Projected::NotFound); }
        let policy = request.vintage_policy.clone().ok_or(FilingQueryError::VintageUnspecified)?;
        if request.decided_at > context.viewer.at() { return Err(CosError::AvailabilityLookahead.into()); }
        let operational_at = match &policy {
            FilingVintagePolicy::LatestAsKnownAt(at) if *at > request.decided_at => return Err(CosError::AvailabilityLookahead.into()),
            FilingVintagePolicy::LatestAsKnownAt(at) => *at,
            _ => request.decided_at,
        };
        let anchor = self.anchor_at(&request.anchor)
            .ok_or(CosStoreError::Invalid("Page 700 calculation anchor is unavailable or retired"))?;
        if !matches!(guard_filing_consumer_scope(&self.ledger, scope, context, anchor, operational_at)?, Projected::Visible(())) {
            return Ok(Projected::NotFound);
        }
        let Projected::Visible((map, bound)) = self.verify_mapping(&mapping, registry, context)?
            else { return Ok(Projected::NotFound); };
        // The transport's owner-installed routing key cannot relabel another
        // company's calculation or disclose its missing-component diagnostic.
        if expected.is_some_and(|(cid, year)| mapping.event.calendar_year != year
            || bound.iter().any(|binding| binding.cell.respondent != fpline_claim::FilingRespondent::Cid(cid.clone())))
        {
            return Ok(Projected::NotFound);
        }
        let mut mapping_refs = mapping.event.refs.clone(); mapping_refs.push(mapping.committed);
        eligible_refs(&self.ledger, &mapping_refs, anchor, operational_at)?;
        let Projected::Visible(state) = filing_consumer_state(&self.ledger, &self.cas, scope,
            registry, context, anchor, operational_at)? else { return Ok(Projected::NotFound); };
        let restrictions = internal(&join(&mapping.event.restrictions, &state.restrictions)?, &request.sender)?;
        if !permitted(&scope.world, &restrictions, mapping.event.digest()?, context) { return Ok(Projected::NotFound); }
        let cut = query_cut(anchor, request.decided_at)?;
        let rules = rules(&mapping.event, bound.clone(), mapping.committed, cut.clone(), policy.clone())?;
        let mut selections = Vec::<FilingSelection>::new();
        for bound in &bound {
            let selected = state.history.project(&FilingQuery { cell: bound.cell.clone(), parser: bound.extraction.clone(),
                policy: Some(policy.clone()), cut: cut.clone(), mode: FilingReadMode::Operational, require_fact: None }, context)?;
            let Projected::Visible(selected) = selected else { return Ok(Projected::NotFound); };
            let selected = match selected {
                Ok(selected) => selected,
                Err(FilingQueryError::NoFactInDomain) => continue,
                Err(error) => return Err(error.into()),
            };
            let record = state.facts.get(selected.fact().id())
                .ok_or(CosStoreError::Integrity("selected Page 700 fact has no retained extraction provenance"))?;
            if binding(&mapping.event, &map, bound.line, record)? != *bound {
                return Err(CosError::SchemaDrift.into());
            }
            selections.push(selected);
        }
        let Projected::Visible(calculated) = fpline_cos::cos(&rules, &selections, &request.sender, context)?
            else { return Ok(Projected::NotFound); };
        let Projected::Visible(view) = calculated?.project(context)? else { return Ok(Projected::NotFound); };
        let view = view?;
        let archive = codec::archive(scope, &mapping.event, request, &view)?;
        Ok(Projected::Visible(PreparedCos { view, archive, restrictions,
            refs: bounded_refs(mapping_refs.into_iter().chain(state.refs))? }))
    }

    fn cos_at(&self, scope: &FilingDecisionScope, committed: ContextRef, context: &ViewContext<'_>)
        -> Result<Projected<StoredCos>, CosStoreError> {
        if committed.context != ContextId::CellScr { return Ok(Projected::NotFound); }
        let batches = self.ledger.batches_for(ContextId::CellScr);
        let Ok(index) = batches.binary_search_by_key(&committed.seq, |batch| batch.seq) else { return Ok(Projected::NotFound); };
        let batch = &batches[index];
        if batch.digest() != committed.digest { return Ok(Projected::NotFound); }
        let rows = batch.deltas.iter().filter(|delta| delta.kind == RESULT_KIND).collect::<Vec<_>>();
        if rows.len() != 1 { return Ok(Projected::NotFound); }
        let Ok(event) = codec::decode_cos(&rows[0].payload) else { return Ok(Projected::NotFound); };
        if event.scope != *scope || !permitted(&scope.world, &event.restrictions, event.archive_digest, context) {
            return Ok(Projected::NotFound);
        }
        let root = rows[0].cas_root.ok_or(CosStoreError::Integrity("Page 700 calculation event has no CAS root"))?;
        Ok(Projected::Visible(StoredCos { event, committed, record_time: batch.record_time, root }))
    }

    fn cos_by_key(&self, scope: &FilingDecisionScope, key: &str, context: &ViewContext<'_>)
        -> Result<Projected<(Option<StoredCos>, usize)>, CosStoreError> {
        let mut found = None; let mut count = 0;
        for batch in self.ledger.batches_for(ContextId::CellScr) {
            for row in batch.deltas.iter().filter(|delta| delta.kind == RESULT_KIND) {
                count += 1; if count > MAX_RECORDS { return Ok(Projected::NotFound); }
                let Ok(event) = codec::decode_cos(&row.payload) else { return Ok(Projected::NotFound); };
                if event.scope != *scope || event.key != key { continue; }
                let reference = ContextRef { context: ContextId::CellScr, seq: batch.seq, digest: batch.digest() };
                let Projected::Visible(stored) = self.cos_at(scope, reference, context)? else { return Ok(Projected::NotFound); };
                if found.replace(stored).is_some() { return Err(CosStoreError::Integrity("duplicate Page 700 calculation idempotency key")); }
            }
        }
        Ok(Projected::Visible((found, count)))
    }

    fn verify_cos_bundle(&self, stored: &StoredCos, prepared: &PreparedCos) -> Result<(), CosStoreError> {
        let event = &stored.event;
        if prepared.digest() != event.archive_digest || prepared.restrictions != event.restrictions
            || prepared.refs != event.refs || event.request.decided_at > stored.record_time.observed_at() {
            return Err(CosStoreError::Integrity("retained Page 700 calculation differs from its actual inputs"));
        }
        let bytes = codec::encode_cos(event)?;
        verify_bytes(&self.cas, stored.root, &bytes)?;
        verify_bytes(&self.cas, event.archive_root, &prepared.archive)?;
        let batches = self.ledger.batches_for(ContextId::CellScr);
        let index = batches.binary_search_by_key(&stored.committed.seq, |batch| batch.seq)
            .map_err(|_| CosStoreError::Integrity("Page 700 result authority disappeared"))?;
        if batches[index].deltas != cos_deltas(event, stored.root, bytes) {
            return Err(CosStoreError::Integrity("Page 700 result committed bundle differs"));
        }
        Ok(())
    }

    fn reconcile_cos_commit(&mut self, committed: ContextRef, record_time: TimeEvidence) -> Result<String, CosStoreError> {
        retained_reference(&self.ledger, committed)?;
        let head = self.ledger.head(ContextId::CellScr);
        self.supervisor.record_verified_commit(ContextId::CellScr.as_str(), head.seq)
            .map_err(|error| CosStoreError::Publication(error.to_string()))?;
        if let Some(anchor) = self.latest_anchor_id.as_deref().and_then(|id| self.anchor_at(id))
            && anchor.contexts.get(&ContextId::CellScr).is_some_and(|actual| *actual == head) {
            return Ok(anchor.anchor_id.clone());
        }
        let time = self.ledger.all_heads().keys().filter_map(|context|
            self.ledger.batches_for(*context).last().map(|batch| batch.record_time))
            .max_by_key(|time| time.observed_at()).unwrap_or(record_time);
        self.publish_current_anchor_with_evidence(time).map_err(CosStoreError::Publication)
    }
}
