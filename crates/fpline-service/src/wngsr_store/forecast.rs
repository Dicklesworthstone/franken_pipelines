//! Crate-private source access for a native forecast read. The service resolves
//! authentication and current disclosure use before calling this helper. Its
//! output is never an RPC response or a cached permission to reveal raw bytes.

use super::*;
use fpline_claim::QueryCut;
use fpline_harvest::eia::WngsrSelectedChange;
use fpline_time::CivilDate;
use fpline_units::RuntimeId;

pub(crate) struct ForecastChange {
    pub selected: WngsrSelectedChange,
    pub parser: Digest,
    pub bytes: Vec<u8>,
    pub publication_witness: Vec<u8>,
}

pub(crate) fn forecast_change_at(
    ledger: &LedgerStore, cas: &CasStore, scope: &FilingDecisionScope, context: &ViewContext<'_>,
    anchor: &Anchor, decided_at: Instant, region: WngsrRegion, week: CivilDate,
) -> Result<Projected<Option<ForecastChange>>, WngsrStoreError> {
    if decided_at > context.viewer.at() || &scope.world != context.viewer.world()
        || context.usage.form != DisclosureForm::TypedValue {
        return Err(WngsrHistoryError::AvailabilityLookahead.into());
    }
    let cap = anchor.contexts.get(&ContextId::CellFil).map_or(0, |head| head.seq);
    let Projected::Visible(state) = recover(ledger, cas, scope, context, cap, Some(anchor), Some(decided_at))?
        else { return Ok(Projected::NotFound); };
    if state.snapshots.is_empty() { return Ok(Projected::Visible(None)); }
    let parsers: BTreeMap<_, _> = state.snapshots.iter().map(|snapshot|
        (snapshot.fingerprint(), snapshot.report().parser_version().fingerprint())).collect();
    let history = WngsrHistory::new(state.snapshots)?;
    let cut = QueryCut::new(RuntimeId::parse(&anchor.anchor_id)
        .map_err(|_| WngsrStoreError::Invalid("invalid retained WNGSR anchor identity"))?, cap, decided_at)?;
    let Projected::Visible(view) = history.project_region_changes(region, WngsrVintagePolicy::FirstRetained,
        &cut, &Label::public(), context)? else { return Ok(Projected::NotFound); };
    let view = view?;
    let Some(selected) = view.observation(week).cloned() else { return Ok(Projected::Visible(None)); };
    let inputs = state.inputs.get(&selected.snapshot_fingerprint())
        .ok_or(WngsrStoreError::Integrity("selected WNGSR report lost its retained source inputs"))?;
    let parser = *parsers.get(&selected.snapshot_fingerprint())
        .ok_or(WngsrStoreError::Integrity("selected WNGSR report lost its retained parser pin"))?;
    if inputs[0].raw.source_sha256 != selected.capture().source_sha256
        || inputs[1].raw.source_sha256 != selected.capture().publication_source {
        return Err(WngsrStoreError::Integrity("selected WNGSR report differs from its publication handoff"));
    }
    // recover and project_region_changes verified all source/material-policy
    // restrictions and causal references at this cut before either open.
    let root = inputs[1].raw.cas_root;
    let size = cas.verify_object(root)?.total_bytes;
    if size == 0 || size > crate::forecast_wngsr::MAX_PUBLICATION_WITNESS_BYTES as u64 {
        return Ok(Projected::Visible(None));
    }
    let (_, publication_witness) = cas.get_verified(root)?;
    Ok(Projected::Visible(Some(ForecastChange {
        selected, parser, bytes: source_bytes(cas, &inputs[0])?, publication_witness,
    })))
}
