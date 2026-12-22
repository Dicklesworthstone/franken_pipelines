//! Native CELL-REG cuts and guarded durable history reconstruction.
use super::*;
use fpline_claim::QueryCut;
use fpline_units::RuntimeId;
use crate::filing_store::operationally_available;

struct Metadata {
    events: Vec<(Event, ContextRef, TimeEvidence)>,
}

/// Metadata eligibility precedes CAS. Unused future/unknown-availability
/// records cannot poison an older cut with an unreadable body. Necessary
/// ancestors remain canonical reconstruction inputs, without inventing their
/// independent availability or allowing them to supply legal status.
fn metadata(
    ledger: &LedgerStore, scope: &FilingDecisionScope, context: &ViewContext<'_>,
    cap: u64, anchor: Option<&Anchor>, at: Option<Instant>,
) -> Result<Projected<Metadata>, LegalStoreError> {
    let mut candidates = Vec::new();
    let mut ready = BTreeMap::new();
    let mut prefix = 0_u64;
    for batch in ledger.batches_for(ContextId::CellReg).iter().take_while(|batch| batch.seq <= cap) {
        if prefix.checked_add(1) != Some(batch.seq) {
            return Err(LegalStoreError::Integrity("noncontiguous legal authority prefix"));
        }
        prefix = batch.seq;
        let committed = ContextRef { context: ContextId::CellReg, seq: batch.seq, digest: batch.digest() };
        if at.is_some_and(|at| !operationally_available(ledger, committed, at, &mut ready)) { continue; }
        for delta in batch.deltas.iter().filter(|delta| delta.kind == EVENT_KIND) {
            let Ok(event) = codec::decode(&delta.payload) else { return Ok(Projected::NotFound); };
            if &event.scope != scope { continue; }
            if candidates.len() == MAX_EVENTS { return Ok(Projected::NotFound); }
            candidates.push((event, committed, batch.record_time));
        }
    }
    if prefix != cap { return Err(LegalStoreError::Integrity("legal authority cut is not retained")); }
    let by_id: BTreeMap<_, _> = candidates.iter().enumerate().map(|(index, (event, _, _))| (event.fact, index)).collect();
    if by_id.len() != candidates.len() { return Ok(Projected::NotFound); }
    let mut wanted = BTreeSet::new();
    for (index, (event, _, _)) in candidates.iter().enumerate() {
        if at.is_none_or(|at| event.available_to_decider.available_by(at) && event.act_time.available_by(at)) {
            wanted.insert(index);
        }
    }
    let mut pending: Vec<_> = wanted.iter().copied().collect();
    while let Some(index) = pending.pop() {
        if let Some(previous) = candidates[index].0.previous {
            let Some(parent) = by_id.get(&previous).copied() else { return Ok(Projected::NotFound); };
            if parent >= index { return Ok(Projected::NotFound); }
            if wanted.insert(parent) { pending.push(parent); }
        }
    }
    let mut events = Vec::new();
    let mut refs = BTreeSet::new();
    for (index, (event, committed, record_time)) in candidates.into_iter().enumerate() {
        if !wanted.contains(&index) { continue; }
        // Complete every current header/source guard before the caller opens
        // any archive, raw capture, or material-permission evidence in CAS.
        if !permitted(&event, context)
            || !matches!(guard_inputs(ledger, &event.inputs(), context)?, Projected::Visible(())) {
            return Ok(Projected::NotFound);
        }
        if let Some(anchor) = anchor {
            if record_time.observed_at() > anchor.record_time.observed_at()
                || event.refs.iter().any(|reference|
                    anchor.contexts.get(&reference.context).map_or(0, |head| head.seq) < reference.seq) {
                return Err(LegalStoreError::Integrity("legal input is outside its retained whole anchor"));
            }
        }
        refs.extend(event.refs.iter().copied());
        refs.insert(committed);
        if refs.len() > MAX_REFS { return Ok(Projected::NotFound); }
        events.push((event, committed, record_time));
    }
    Ok(Projected::Visible(Metadata { events }))
}

/// Preflight all material legal inputs before a multi-authority consumer opens
/// any of its inputs. This reads only retained ledger metadata, never CAS.
pub(crate) fn guard_legal_consumer_scope(
    ledger: &LedgerStore, scope: &FilingDecisionScope, context: &ViewContext<'_>,
    anchor: &Anchor, at: Instant,
) -> Result<Projected<()>, LegalStoreError> {
    let cap = anchor.contexts.get(&ContextId::CellReg).map_or(0, |head| head.seq);
    Ok(match metadata(ledger, scope, context, cap, Some(anchor), Some(at))? {
        Projected::Visible(_) => Projected::Visible(()), _ => Projected::NotFound,
    })
}

/// Current scope restrictions without opening a record or source object. A
/// consumer can narrow its source-specific usage before requesting a different
/// delivery form, without imposing legal text rights on unrelated filings.
pub(crate) fn legal_consumer_restrictions(
    ledger: &LedgerStore, scope: &FilingDecisionScope, context: &ViewContext<'_>,
    anchor: &Anchor, at: Instant,
) -> Result<Projected<SourceRestrictions>, LegalStoreError> {
    let cap = anchor.contexts.get(&ContextId::CellReg).map_or(0, |head| head.seq);
    let Projected::Visible(metadata) = metadata(ledger, scope, context, cap, Some(anchor), Some(at))?
        else { return Ok(Projected::NotFound); };
    let mut restrictions = SourceRestrictions { label: Label::public(), rights: RightsManifest::new([])? };
    for (event, _, _) in metadata.events {
        restrictions.label = restrictions.label.join(&event.disclosure.label)?;
        restrictions.rights = restrictions.rights.join(&event.disclosure.rights)?;
        for input in event.inputs() {
            restrictions.label = restrictions.label.join(&input.restrictions.label)?;
            restrictions.rights = restrictions.rights.join(&input.restrictions.rights)?;
        }
    }
    Ok(Projected::Visible(restrictions))
}

pub(super) fn recover(
    ledger: &LedgerStore, cas: &CasStore, scope: &FilingDecisionScope,
    registry: &Registry, context: &ViewContext<'_>, cap: u64,
    anchor: Option<&Anchor>, at: Option<Instant>,
) -> Result<Projected<State>, LegalStoreError> {
    let Projected::Visible(metadata) = metadata(ledger, scope, context, cap, anchor, at)?
        else { return Ok(Projected::NotFound); };
    restore(ledger, cas, scope, registry, context, metadata)
}

pub(super) fn guard_write_scope(
    ledger: &LedgerStore, scope: &FilingDecisionScope, context: &ViewContext<'_>,
) -> Result<Projected<()>, LegalStoreError> {
    Ok(match metadata(ledger, scope, context, ledger.head(ContextId::CellReg).seq, None, None)? {
        Projected::Visible(_) => Projected::Visible(()), _ => Projected::NotFound,
    })
}

fn restore(
    ledger: &LedgerStore, cas: &CasStore, scope: &FilingDecisionScope,
    registry: &Registry, context: &ViewContext<'_>, metadata: Metadata,
) -> Result<Projected<State>, LegalStoreError> {
    let mut state = State { facts: BTreeMap::new(), receipts: BTreeMap::new() };
    for (event, committed, record_time) in metadata.events {
        if event.disclosure.world != scope.world || event.disclosure.digest != event.fact.digest()
            || event.refs.iter().any(|reference| reference.context == ContextId::CellReg && reference.seq >= committed.seq) {
            return Err(LegalStoreError::Integrity("legal authority metadata has inconsistent identity or lineage"));
        }
        let batches = ledger.batches_for(ContextId::CellReg);
        let batch = &batches[batches.binary_search_by_key(&committed.seq, |batch| batch.seq)
            .map_err(|_| LegalStoreError::Integrity("legal batch disappeared during recovery"))?];
        let rows: Vec<_> = batch.deltas.iter().filter(|delta| delta.kind == EVENT_KIND).collect();
        if rows.len() != 1 { return Err(LegalStoreError::Integrity("legal batch must retain one complete authority admission")); }
        let row = rows[0];
        let root = row.cas_root.ok_or(LegalStoreError::Integrity("legal admission has no canonical CAS root"))?;
        if batch.deltas != event_deltas(&event, root, codec::encode(&event)?) {
            return Err(LegalStoreError::Integrity("legal authority bundle differs from its canonical admission"));
        }
        for reference in &event.refs { verify_reference(ledger, *reference)?; }
        if required_refs(&event, &state)? != event.refs {
            return Err(LegalStoreError::Integrity("legal causal lineage differs from its retained predecessor"));
        }
        validate_time(ledger, &event, record_time)?;
        if cas.verify_object(root)?.total_bytes > fpline_envelope::json::MAX_BYTES as u64
            || cas.get_verified(root)?.1 != row.payload {
            return Err(LegalStoreError::Integrity("legal admission CAS differs from its retained metadata"));
        }
        let Projected::Visible(verified) = verify_inputs(ledger, cas, &event.inputs(), context)?
            else { return Ok(Projected::NotFound); };
        let sources = source_evidence(&event, verified)?;
        if cas.verify_object(event.fact_root)?.total_bytes > MAX_ARCHIVE_BYTES {
            return Err(LegalStoreError::Integrity("legal archive exceeds its canonical byte bound"));
        }
        let bytes = cas.get_verified(event.fact_root)?.1;
        let previous = event.previous.map(|id| state.facts.get(&id).map(|value| &value.fact)
            .ok_or(LegalStoreError::Integrity("legal archive predecessor is absent"))).transpose()?;
        let fact = LegalFact::restore(event.fact, &scope.world, &bytes, registry, previous)?;
        fact.verify_storage_disclosure(&event.disclosure)?;
        if fact.supersedes() != event.previous { return Err(LegalStoreError::Integrity("legal archive predecessor differs from its authority metadata")); }
        let Some(view) = shown(fact.project(context)?)? else { return Ok(Projected::NotFound); };
        validate_bindings(&event, &view)?;
        let receipt = LegalAdmissionReceipt { fact: event.fact, committed, record_time, input_digest: event.input_digest()? };
        if state.receipts.insert(event.key.clone(), receipt).is_some()
            || state.facts.insert(event.fact, RetainedFact { fact, event, committed, sources }).is_some() {
            return Err(LegalStoreError::Integrity("reused immutable legal identity or idempotency key"));
        }
    }
    histories(&state)?;
    Ok(Projected::Visible(state))
}

/// Recover actual captured legal material at a native CELL-REG cut. Callers
/// combining this with other authorities must preflight every scope first.
#[allow(clippy::too_many_arguments)]
pub(crate) fn read_legal_selection(
    ledger: &LedgerStore, cas: &CasStore, scope: &FilingDecisionScope,
    instrument: &ScopeId, effective: TimeInterval, registry: &Registry,
    context: &ViewContext<'_>, anchor: &Anchor, at: Instant,
) -> Result<Projected<Result<StoredLegalSelection, RecordError>>, LegalStoreError> {
    let Projected::Visible(reader) = LegalReader::open(ledger, cas, scope, registry, context, anchor, at)?
        else { return Ok(Projected::NotFound); };
    reader.select(instrument, effective)
}

/// Resolve the requested rate only after guarding every material source.
/// Ancestors retained solely to authenticate a successor are not independent
/// evidence of an available rate at this cut.
pub(crate) fn read_rate_history(
    ledger: &LedgerStore, cas: &CasStore, scope: &FilingDecisionScope, id: LegalFactId,
    registry: &Registry, context: &ViewContext<'_>, anchor: &Anchor,
) -> Result<Projected<Result<StoredLegalSelection, RecordError>>, LegalStoreError> {
    let at = anchor.record_time.supported().earliest();
    if at > context.viewer.at() { return Ok(Projected::NotFound); }
    let Projected::Visible(reader) = LegalReader::open(ledger, cas, scope, registry, context, anchor, at)?
        else { return Ok(Projected::NotFound); };
    let Some(rate) = reader.state.facts.get(&id) else { return Ok(Projected::NotFound); };
    if !rate.event.available_to_decider.available_by(at) || !rate.event.act_time.available_by(at) {
        return Ok(Projected::NotFound);
    }
    let Some(view) = shown(rate.fact.project(context)?)? else { return Ok(Projected::NotFound); };
    if !matches!(view.payload(), fpline_claim::LegalPayloadView::Rate { .. })
        || !view.time().publication_time().available_by(at) {
        return Ok(Projected::NotFound);
    }
    let result = reader.select(&view.instrument().identity, view.time().effective())?;
    if let Projected::Visible(Ok(stored)) = &result
        && !stored.selection.segments().iter().any(|segment|
            segment.view().id() == id || segment.view().history().contains(&id)) {
        return Ok(Projected::NotFound);
    }
    Ok(result)
}

/// One authorized reconstruction for a single request. The view, cut and
/// histories stay together so another reader or anchor cannot reuse them.
pub(crate) struct LegalReader<'a> {
    state: State,
    histories: BTreeMap<ScopeId, LegalHistory>,
    world: fpline_core::WorldId,
    cut: QueryCut,
    context: &'a ViewContext<'a>,
}

impl<'a> LegalReader<'a> {
    pub(crate) fn open(
        ledger: &LedgerStore,
        cas: &CasStore,
        scope: &FilingDecisionScope,
        registry: &Registry,
        context: &'a ViewContext<'a>,
        anchor: &Anchor,
        at: Instant,
    ) -> Result<Projected<Self>, LegalStoreError> {
        if at > context.viewer.at() {
            return Err(LegalStoreError::Invalid(
                "legal decision time follows its current permission check",
            ));
        }
        let cap = anchor
            .contexts
            .get(&ContextId::CellReg)
            .map_or(0, |head| head.seq);
        let Projected::Visible(state) = recover(
            ledger,
            cas,
            scope,
            registry,
            context,
            cap,
            Some(anchor),
            Some(at),
        )?
        else {
            return Ok(Projected::NotFound);
        };
        let histories = histories(&state)?;
        let cut = QueryCut::new(
            RuntimeId::parse(&anchor.anchor_id)
                .map_err(|_| LegalStoreError::Integrity("legal anchor identity is invalid"))?,
            cap,
            at,
        )?;
        Ok(Projected::Visible(Self {
            state,
            histories,
            world: scope.world.clone(),
            cut,
            context,
        }))
    }

    pub(super) fn state(&self) -> &State {
        &self.state
    }

    pub(super) fn history(&self, instrument: &ScopeId) -> Option<&LegalHistory> {
        self.histories.get(instrument)
    }

    pub(super) const fn cut(&self) -> &QueryCut {
        &self.cut
    }

    pub(crate) fn select(
        &self,
        instrument: &ScopeId,
        effective: TimeInterval,
    ) -> Result<Projected<Result<StoredLegalSelection, RecordError>>, LegalStoreError> {
        let Some(history) = self.histories.get(instrument) else {
            return Ok(Projected::NotFound);
        };
        let selection =
            match history.project_interval(&self.world, effective, &self.cut, self.context)? {
                Projected::Visible(Ok(selection)) => selection,
                Projected::Visible(Err(error)) => return Ok(Projected::Visible(Err(error))),
                _ => return Ok(Projected::NotFound),
            };
        let mut refs = BTreeSet::new();
        let mut sources = Vec::new();
        let mut material = BTreeMap::new();
        let mut restrictions = SourceRestrictions {
            label: Label::public(),
            rights: RightsManifest::new([])?,
        };
        for selected in selection.sources() {
            let retained =
                self.state
                    .facts
                    .get(&selected.fact())
                    .ok_or(LegalStoreError::Integrity(
                        "selected legal record is not retained",
                    ))?;
            if selected.admitted_sequence() != retained.committed.seq
                || selected.ordinal() != 0
                || selected.status_witness() != retained.committed.digest
            {
                return Err(LegalStoreError::Integrity(
                    "selected legal status witness differs from CELL-REG",
                ));
            }
            refs.insert(retained.committed);
            refs.extend(retained.event.refs.iter().copied());
            restrictions.label = restrictions.label.join(&retained.event.disclosure.label)?;
            restrictions.rights = restrictions
                .rights
                .join(&retained.event.disclosure.rights)?;
            sources.extend(retained.sources.iter().cloned());
            material.insert(
                selected.fact(),
                LegalSelectionMaterial {
                    sources: retained.event.sources.clone(),
                    evidence: retained.event.evidence.clone(),
                    committed: retained.committed,
                },
            );
        }
        Ok(Projected::Visible(Ok(StoredLegalSelection {
            selection,
            evidence_refs: refs.into_iter().collect(),
            sources,
            restrictions,
            material,
        })))
    }
}
