//! Exact record reads and operational selections over the canonical authority.
use super::*;
use fpline_claim::{FilingFactView, FilingQuery, FilingSelection, QueryCut};
use fpline_filing::admission::ExtractionProvenance;
use fpline_units::RuntimeId;

#[path = "read_provenance.rs"]
pub(super) mod provenance;

/// Complete material only after current target and source disclosure succeeds.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StoredFilingView {
    pub fact: FilingFactView,
    pub provenance: ExtractionProvenance,
    pub committed: ContextRef,
    pub fact_cas_root: Digest,
    pub raw_cas_root: Digest,
    pub capture: ContextRef,
    pub admission_cas_root: Digest,
    pub act_cas_root: Digest,
    pub witness_cas_root: Digest,
    /// Present only when the requested decision cut passed actual operational
    /// history selection. An exact archived record is not itself a selection.
    pub selection: Option<FilingSelection>,
    pub decision_sources: Vec<Digest>,
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn read_fact(
    ledger: &LedgerStore, cas: &CasStore, scope: &FilingDecisionScope,
    id: &FilingFactId, anchor: &Anchor, vintage: Option<u64>, decided_at: Option<Instant>,
    registry: &Registry, context: &ViewContext<'_>,
) -> Result<Projected<StoredFilingView>, FilingStoreError> {
    if context.viewer.world() != &scope.world {
        return Err(FilingStoreError::Invalid("filing reader and decision scope belong to different worlds"));
    }
    let cap = anchor.contexts.get(&ContextId::CellFil).map_or(0, |head| head.seq);
    let mut target = None;
    let mut duplicate = false;
    let mut scope_sources = BTreeSet::new();
    for batch in ledger.batches_for(ContextId::CellFil).iter().take_while(|batch| batch.seq <= cap) {
        for delta in batch.deltas.iter().filter(|delta| delta.kind == EVENT_KIND) {
            let Ok(event) = codec::decode(&delta.payload) else {
                if delta.subject == id.as_str() && vintage.is_none_or(|seq| seq == batch.seq) {
                    return Ok(Projected::NotFound);
                }
                continue;
            };
            if &event.scope != scope { continue; }
            scope_sources.extend(event.fact_disclosure.rights.sources().iter().copied());
            scope_sources.extend(event.act_disclosure.rights.sources().iter().copied());
            scope_sources.extend(event.restrictions.rights.sources().iter().copied());
            if delta.subject == id.as_str() && vintage.is_none_or(|seq| seq == batch.seq) {
                if target.is_some() { duplicate = true; } else { target = Some((batch, delta, event)); }
            }
        }
    }
    let Some((batch, delta, event)) = target else { return Ok(Projected::NotFound); };
    let header = &event.fact_disclosure;
    if header.world != scope.world || &event.fact != id
        || id.as_str() != format!("ff_{}", header.digest)
    { return Ok(Projected::NotFound); }
    let mut fact_sources = header.rights.sources().clone();
    fact_sources.extend(event.act_disclosure.rights.sources().iter().copied());
    fact_sources.extend(event.restrictions.rights.sources().iter().copied());
    let mut fact_usage = context.usage.clone();
    fact_usage.sources.retain(|right, _| fact_sources.contains(right));
    let fact_context = ViewContext { usage: &fact_usage, ..*context };
    let mut scope_usage = context.usage.clone();
    scope_usage.sources.retain(|right, _| scope_sources.contains(right));
    let scope_context = ViewContext { usage: &scope_usage, ..*context };
    // Decide the target's existence first. No revoked-source diagnostic or CAS
    // corruption may reveal a record whose authenticated header hides it.
    let result = guard(Some(GuardedOutput { world: &header.world, label: &header.label,
        rights: &header.rights, existence: &header.existence, digest: header.digest }), &fact_context,
        || -> Result<Projected<StoredFilingView>, FilingStoreError> {
        let act = &event.act_disclosure;
        for output in [
            GuardedOutput { world: &act.world, label: &act.label, rights: &act.rights,
                existence: &act.existence, digest: act.digest },
            GuardedOutput { world: &event.scope.world, label: &event.restrictions.label,
                rights: &event.restrictions.rights, existence: &Existence::ContentOnly,
                digest: header.digest },
        ] {
            match guard(Some(output), &fact_context, || ())? {
                Projected::Visible(()) => {},
                Projected::NotFound => return Ok(Projected::NotFound),
                Projected::Redacted { digest, lane } => return Ok(Projected::Redacted { digest, lane }),
            }
        }
        if duplicate { return Err(FilingStoreError::Integrity("multiple admissions of an immutable filing identity in this scope")); }
        let Projected::Visible(state) = recover(ledger, cas, scope, registry, &scope_context, cap, Some(anchor), decided_at)?
            else { return Ok(Projected::NotFound); };
        let Some((fact, committed)) = state.facts.get(id) else { return Ok(Projected::NotFound); };
        if committed.seq != batch.seq || committed.digest != batch.digest() {
            return Err(FilingStoreError::Integrity("filing lookup disagrees with recovered authority"));
        }
        let view = match fact.project(&fact_context)? {
            Projected::Visible(view) => view?,
            Projected::NotFound => return Ok(Projected::NotFound),
            Projected::Redacted { digest, lane } => return Ok(Projected::Redacted { digest, lane }),
        };
        let mut selection = None;
        let view = if let Some(at) = decided_at {
            let cut = QueryCut::new(RuntimeId::parse(&anchor.anchor_id)
                .map_err(|_| FilingStoreError::Invalid("invalid retained filing anchor identity"))?, cap, at)?;
            let query = FilingQuery { cell: view.key().cell.clone(),
                parser: view.extraction().clone(), cut, mode: FilingReadMode::Operational,
                policy: Some(FilingVintagePolicy::LatestAsKnownAt(at)), require_fact: Some(id.clone()) };
            match state.history.project(&query, &scope_context)? {
                Projected::Visible(Ok(selected)) => {
                    selected.require_operational()?;
                    let view = selected.fact().clone();
                    selection = Some(selected);
                    view
                },
                Projected::Visible(Err(FilingQueryError::NoFactInDomain)) | Projected::NotFound => return Ok(Projected::NotFound),
                Projected::Visible(Err(error)) => return Err(error.into()),
                Projected::Redacted { digest, lane } => return Ok(Projected::Redacted { digest, lane }),
            }
        } else { view };
        Ok(Projected::Visible(stored_view(&event, batch, delta, view, *committed, selection)?))
    })?;
    match result {
        Projected::Visible(result) => result,
        Projected::NotFound => Ok(Projected::NotFound),
        Projected::Redacted { digest, lane } => Ok(Projected::Redacted { digest, lane }),
    }
}

/// Render a record already recovered through the current scope/source guards.
/// This helper opens no CAS; exact reads and discovery share its byte lineage.
pub(super) fn stored_view(
    event: &Event, batch: &LedgerBatch, delta: &DeltaRecord, view: FilingFactView,
    committed: ContextRef, selection: Option<FilingSelection>,
) -> Result<StoredFilingView, FilingStoreError> {
    let provenance = provenance::decode(&event.provenance)?;
    if provenance.source_sha256 != view.source_sha256() || &provenance.parser != view.extraction() {
        return Err(FilingStoreError::Integrity("filing wire provenance differs from its canonical record"));
    }
    let admission_root = delta.cas_root.ok_or(FilingStoreError::Integrity("filing admission has no CAS root"))?;
    let mut sources = BTreeSet::from([admission_root, event.fact_root, event.act_root,
        event.source.raw.cas_root, event.evidence.witness.raw.cas_root]);
    // Atomic extraction coverage and its complete observation membership
    // remain part of any derived forecast's frozen source evidence.
    for manifest in batch.deltas.iter().filter(|delta| delta.kind == "filing.admitted.batch") {
        sources.insert(manifest.cas_root.ok_or(FilingStoreError::Integrity("filing batch manifest has no CAS root"))?);
    }
    if let Some(selected) = &selection {
        sources.insert(selected.selection_digest());
        sources.insert(selected.admission_witness());
        sources.extend(selected.revision_witnesses().iter().copied());
        sources.extend(selected.material_source_sha256s().iter().map(|sha| Digest::from_bytes(*sha.as_bytes())));
        if selected.is_hindcast() { sources.extend(selected.material_witnesses().iter().copied()); }
    }
    Ok(StoredFilingView { fact: view, provenance, committed,
        fact_cas_root: event.fact_root, raw_cas_root: event.source.raw.cas_root,
        capture: event.source.committed, admission_cas_root: admission_root,
        act_cas_root: event.act_root, witness_cas_root: event.evidence.witness.raw.cas_root,
        selection, decision_sources: sources.into_iter().collect() })
}
