//! Discover operationally selected facts from the real retained authority.
//!
//! Complete-scope authorization is intentional: discarding a hidden vintage
//! before selecting could resurrect an obsolete visible value. All current
//! source headers are guarded before any archive, filter, count or selection.
use super::*;
use fpline_claim::{FilingFactView, FilingQuery, QueryCut};
use fpline_filing::admission::ExtractionProvenance;
use fpline_units::RuntimeId;

pub(crate) struct FilingDiscovery {
    pub at: Instant,
    pub parser: FilingExtraction,
    pub policy: FilingVintagePolicy,
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn query_facts(
    ledger: &LedgerStore, cas: &CasStore, scope: &FilingDecisionScope,
    registry: &Registry, context: &ViewContext<'_>, anchor: &Anchor,
    query: &FilingDiscovery,
    matches: impl Fn(&FilingFactView, &ExtractionProvenance) -> Result<bool, &'static str>,
) -> Result<Projected<Vec<StoredFilingView>>, FilingStoreError> {
    let Projected::Visible(state) = filing_consumer_state(
        ledger, cas, scope, registry, context, anchor, query.at,
    )? else { return Ok(Projected::NotFound); };
    let cap = anchor.contexts.get(&ContextId::CellFil).map_or(0, |head| head.seq);
    let cut = QueryCut::new(RuntimeId::parse(&anchor.anchor_id)
        .map_err(|_| FilingStoreError::Invalid("invalid retained filing query anchor"))?, cap, query.at)?;
    let mut cells = BTreeSet::new();
    let mut provenance = BTreeMap::new();
    for (id, record) in &state.facts {
        let decoded = read::provenance::decode(&record.provenance)?;
        // Defer unsupported calendar diagnostics until the actual selected
        // record is known. An unavailable or superseded payload cannot refuse
        // an otherwise valid query merely through its former representation.
        if matches(&record.fact, &decoded) != Ok(false) { cells.insert(record.fact.key().cell.clone()); }
        provenance.insert(id.clone(), decoded);
    }
    let mut selected = BTreeMap::new();
    for cell in cells {
        let selection = match state.history.project(&FilingQuery {
            cell, parser: query.parser.clone(), cut: cut.clone(),
            mode: FilingReadMode::Operational, policy: Some(query.policy.clone()), require_fact: None,
        }, context)? {
            Projected::Visible(Ok(selection)) => selection,
            Projected::Visible(Err(FilingQueryError::NoFactInDomain)) | Projected::NotFound => continue,
            Projected::Visible(Err(error)) => return Err(error.into()),
            Projected::Redacted { .. } => return Ok(Projected::NotFound),
        };
        selection.require_operational()?;
        let record = state.facts.get(selection.fact().id())
            .ok_or(FilingStoreError::Integrity("selected filing is absent from recovered authority"))?;
        let provenance = provenance.get(selection.fact().id())
            .ok_or(FilingStoreError::Integrity("selected filing has no retained provenance"))?;
        // A mapping/schedule selector never chooses an earlier issuer version
        // merely because the selected newer version does not match the filter.
        if !matches(selection.fact(), provenance).map_err(FilingStoreError::Invalid)? { continue; }
        let batches = ledger.batches_for(ContextId::CellFil);
        let batch = batches.binary_search_by_key(&record.committed.seq, |batch| batch.seq)
            .ok().map(|index| &batches[index])
            .ok_or(FilingStoreError::Integrity("selected filing batch is unavailable"))?;
        if batch.digest() != record.committed.digest || selection.fact() != &record.fact {
            return Err(FilingStoreError::Integrity("selected filing differs from recovered authority"));
        }
        let delta = batch.deltas.iter().find(|delta|
            delta.kind == EVENT_KIND && delta.subject == selection.fact().id().as_str())
            .ok_or(FilingStoreError::Integrity("selected filing admission is unavailable"))?;
        let event = codec::decode(&delta.payload)?;
        if &event.scope != scope || &event.fact != selection.fact().id() {
            return Err(FilingStoreError::Integrity("selected filing admission scope differs"));
        }
        let view = read::stored_view(&event, batch, delta, record.fact.clone(), record.committed, Some(selection))?;
        selected.insert(view.fact.id().clone(), view);
    }
    Ok(Projected::Visible(selected.into_values().collect()))
}
