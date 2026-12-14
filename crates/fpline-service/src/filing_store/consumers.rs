//! Guarded, bounded authority reconstruction for typed filing consumers.
//!
//! A consumer gets the actual selected records and extractor provenance, never
//! the legacy operator projection or a caller's copied amount. All retained
//! scope headers are guarded before any source or archive CAS is inspected.
use super::*;
use fpline_claim::FilingFactView;

const MAX_CONSUMER_EVENTS: usize = 4096;
const MAX_CONSUMER_REFS: usize = 32_768;

pub(crate) struct ConsumerFiling {
    pub fact: FilingFactView,
    pub provenance: JsonValue,
    /// Governed original handle checked by recover, available to bounded source readers.
    pub source: RetainedFilingSource,
    pub committed: ContextRef,
}

pub(crate) struct FilingConsumerState {
    pub history: FilingHistory,
    pub facts: BTreeMap<FilingFactId, ConsumerFiling>,
    /// Conservative complete scope restrictions, including intrinsic FilingAct
    /// and FilingFact labels. Persist them before any later diagnostics.
    pub restrictions: SourceRestrictions,
    pub refs: Vec<ContextRef>,
}

struct Metadata {
    events: Vec<(Event, ContextRef)>,
    restrictions: SourceRestrictions,
    refs: Vec<ContextRef>,
}

fn metadata(ledger: &LedgerStore, scope: &FilingDecisionScope,
    context: &ViewContext<'_>, anchor: &Anchor, operational_at: Option<Instant>,
) -> Result<Projected<Metadata>, FilingStoreError> {
    let cap = anchor.contexts.get(&ContextId::CellFil).map_or(0, |head| head.seq);
    let mut events = Vec::new();
    let mut ready = BTreeMap::new();
    let mut label = fpline_claim::Label::public();
    let mut rights = fpline_claim::RightsManifest::new([])?;
    let mut refs = BTreeSet::new();
    for batch in ledger.batches_for(ContextId::CellFil).iter().take_while(|batch| batch.seq <= cap) {
        let committed = ContextRef { context: ContextId::CellFil, seq: batch.seq, digest: batch.digest() };
        if operational_at.is_some_and(|at| !operationally_available(ledger, committed, at, &mut ready)) { continue; }
        // Atomic extraction batches contain several independently guarded
        // events. Each immutable fact shares the actual batch reference; its
        // distinct admission ordinal is recovered by the filing authority.
        for row in batch.deltas.iter().filter(|delta| delta.kind == EVENT_KIND) {
            let Ok(event) = codec::decode(&row.payload) else { return Ok(Projected::NotFound); };
            if &event.scope != scope { continue; }
            if events.len() == MAX_CONSUMER_EVENTS || !permitted(&event, context)? {
                return Ok(Projected::NotFound);
            }
            let actual_sources = crate::harvest_store::guard_captured_sources(ledger,
                &[(&event.source.raw, event.source.committed),
                  (&event.evidence.witness.raw, event.evidence.witness.committed)], context)?;
            if !matches!(actual_sources, Projected::Visible(())) { return Ok(Projected::NotFound); }
            if let Some(inputs) = &event.material
                && !matches!(crate::harvest_store::guard_source_inputs(ledger, &[&inputs[0], &inputs[1]], context)?, Projected::Visible(())) {
                return Ok(Projected::NotFound);
            }
            for (input_label, input_rights) in [(&event.restrictions.label, &event.restrictions.rights),
                (&event.fact_disclosure.label, &event.fact_disclosure.rights),
                (&event.act_disclosure.label, &event.act_disclosure.rights)] {
                let (Ok(joined_label), Ok(joined_rights)) = (label.join(input_label), rights.join(input_rights))
                    else { return Ok(Projected::NotFound); };
                label = joined_label; rights = joined_rights;
            }
            refs.insert(committed);
            refs.extend(event.refs.iter().copied());
            if refs.len() > MAX_CONSUMER_REFS { return Ok(Projected::NotFound); }
            events.push((event, committed));
        }
    }
    if !matches!(guard(Some(GuardedOutput { world: &scope.world, label: &label, rights: &rights,
        existence: &Existence::ContentOnly, digest: hash(&rights.canonical_bytes()) }), context, || ()),
        Ok(Projected::Visible(()))) { return Ok(Projected::NotFound); }
    Ok(Projected::Visible(Metadata { events, restrictions: SourceRestrictions { label, rights },
        refs: refs.into_iter().collect() }))
}

/// Preflight a complete filing scope before another material input is opened.
/// This performs no CAS read and exposes neither records nor diagnostics.
pub(crate) fn guard_filing_consumer_scope(ledger: &LedgerStore, scope: &FilingDecisionScope,
    context: &ViewContext<'_>, anchor: &Anchor, at: Instant,
) -> Result<Projected<()>, FilingStoreError> {
    Ok(match metadata(ledger, scope, context, anchor, Some(at))? {
        Projected::Visible(_) => Projected::Visible(()), _ => Projected::NotFound,
    })
}

/// Return complete filing-scope restrictions after the current metadata guards.
/// A downstream material read can narrow its source set without adding grants.
pub(crate) fn filing_consumer_restrictions(ledger: &LedgerStore, scope: &FilingDecisionScope,
    context: &ViewContext<'_>, anchor: &Anchor, at: Instant,
) -> Result<Projected<SourceRestrictions>, FilingStoreError> {
    Ok(match metadata(ledger, scope, context, anchor, Some(at))? {
        Projected::Visible(metadata) => Projected::Visible(metadata.restrictions),
        _ => Projected::NotFound,
    })
}

pub(crate) fn filing_consumer_state(
    ledger: &LedgerStore, cas: &CasStore, scope: &FilingDecisionScope,
    registry: &Registry, context: &ViewContext<'_>, anchor: &Anchor, at: Instant,
) -> Result<Projected<FilingConsumerState>, FilingStoreError> {
    filing_state_for_query(ledger, cas, scope, registry, context, anchor, Some(at))
}

/// A public-as-of reconstruction may inspect captures through its retained
/// evidence anchor. The history then selects only independently witnessed
/// publications by the requested time. Decision consumers always pass Some(at).
pub(super) fn filing_state_for_query(
    ledger: &LedgerStore, cas: &CasStore, scope: &FilingDecisionScope,
    registry: &Registry, context: &ViewContext<'_>, anchor: &Anchor, operational_at: Option<Instant>,
) -> Result<Projected<FilingConsumerState>, FilingStoreError> {
    let Projected::Visible(metadata) = metadata(ledger, scope, context, anchor, operational_at)?
        else { return Ok(Projected::NotFound); };
    let cap = anchor.contexts.get(&ContextId::CellFil).map_or(0, |head| head.seq);
    // No CAS was opened until the entire candidate scope passed its current
    // disclosure guard. Recovery then verifies each canonical authority bundle.
    let Projected::Visible(state) = recover(ledger, cas, scope, registry, context,
        cap, Some(anchor), operational_at)? else { return Ok(Projected::NotFound); };
    let mut facts = BTreeMap::new();
    for (event, committed) in metadata.events {
        let (fact, actual) = state.facts.get(&event.fact)
            .ok_or(FilingStoreError::Integrity("guarded filing disappeared during consumer recovery"))?;
        if *actual != committed { return Err(FilingStoreError::Integrity("filing consumer reference differs from its authority")); }
        let Some(fact) = shown(fact.project(context)?)? else { return Ok(Projected::NotFound); };
        facts.insert(event.fact, ConsumerFiling { fact, provenance: event.provenance, source: event.source, committed });
    }
    Ok(Projected::Visible(FilingConsumerState { history: state.history, facts,
        restrictions: metadata.restrictions, refs: metadata.refs }))
}
