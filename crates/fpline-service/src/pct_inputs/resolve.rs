//! Recover source-bound PCT operands under one whole retained anchor.
use super::*;
use std::collections::BTreeSet;
use fpline_claim::{
    Existence, FilingLocator, FilingQuery, FilingReadMode, FilingSelection,
    GuardedOutput, Restriction, RightsManifest, guard, project_filing_calculation,
};
use fpline_core::hash::hash;
use fpline_cos::{Page700Binding, Page700Line};
use fpline_ledger::{Anchor, LedgerStore};
use fpline_object::CasStore;
use fpline_regscreen::pct_source::{
    PctFiledTotalBinding, PctRateBinding, PctSourceInputs, PctSourceMapping,
    PctSourceMappingSpec, assess_pct,
};
use fpline_time::{AvailabilityTime, Instant, TimeInterval};
use fpline_units::RuntimeId;
use crate::filing_store::{
    FilingConsumerState, filing_consumer_state, guard_filing_consumer_scope, operationally_available,
};
use crate::harvest_store::{
    guard_source_inputs, material_binding_reference, project_source_inputs, source_input_checked_at,
};
use crate::legal_store::{
    guard_legal_consumer_scope, legal_consumer_restrictions, read_legal_selection,
};

const MAX_REFS: usize = 32_768;

fn join(left: &SourceRestrictions, right: &SourceRestrictions) -> Result<SourceRestrictions, PctInputError> {
    Ok(SourceRestrictions { label: left.label.join(&right.label)?, rights: left.rights.join(&right.rights)? })
}

fn permitted(scope: &FilingDecisionScope, restrictions: &SourceRestrictions, context: &ViewContext<'_>) -> bool {
    matches!(project_filing_calculation(&scope.world, &[], &[restrictions], &Label::public(), context,
        || Ok::<(), RecordError>(())), Ok(Projected::Visible(Ok(()))))
}

fn withheld<T, E>(value: &Result<Projected<T>, E>) -> bool {
    matches!(value, Ok(Projected::NotFound | Projected::Redacted { .. }))
}

/// Complete the metadata-only pass for every source family before opening any
/// archive or raw object. Rate-token disclosure has an explicit field and both
/// typed and free-text forms; unrelated filing sources keep their own use.
pub(crate) fn preflight(
    ledger: &LedgerStore, input: &PctInput, scope: &FilingDecisionScope,
    legal_scope: &FilingDecisionScope, anchor: &Anchor, context: &ViewContext<'_>,
) -> Result<Projected<SourceRestrictions>, PctInputError> {
    if input.mapping.world != scope.world || context.usage.form != DisclosureForm::TypedValue
        || !matches!(context.usage.venue, DisclosureVenue::Internal(_))
        || matches!(context.viewer.recipient(), Recipient::Public)
    { return Ok(Projected::NotFound); }
    let Ok(label) = input.sender_taint.join(&Label::new([Restriction::Internal])?) else {
        return Ok(Projected::NotFound);
    };
    let initial = SourceRestrictions { label, rights: RightsManifest::new([])? };
    let Ok(declared) = join(&initial, &input.spec.admission.restrictions)
        .and_then(|value| join(&value, &input.mapping.restrictions))
        else { return Ok(Projected::NotFound); };
    let covered = |source: &SourceSha256| declared.rights.sources().iter()
        .any(|right| right.source.as_bytes() == source.as_bytes());
    if !permitted(scope, &declared, context)
        || [&input.spec.earlier_total, &input.spec.later_total].iter().any(|source|
            !source.source_pins_are_valid() || !source.binding.source_sha256s.iter().all(covered))
        || [&input.spec.prior_rate, &input.spec.proposed_rate].into_iter().flatten()
            .any(|rate| rate.sources.values().any(|source| !covered(&source.source)))
    { return Ok(Projected::NotFound); }
    let at = anchor.record_time.observed_at();
    let filing = guard_filing_consumer_scope(ledger, scope, context, anchor, at);
    let legal = legal_consumer_restrictions(ledger, legal_scope, context, anchor, at);
    if withheld(&filing) || withheld(&legal) { return Ok(Projected::NotFound); }
    filing?;
    let Projected::Visible(legal) = legal? else { return Ok(Projected::NotFound); };
    let Ok(declared) = join(&declared, &legal) else { return Ok(Projected::NotFound); };
    let Ok(source_rights) = input.mapping.restrictions.rights.join(&legal.rights)
        else { return Ok(Projected::NotFound); };
    let mut usage = context.usage.clone();
    usage.sources.retain(|source, _| source_rights.sources().contains(source));
    if source_rights.sources().iter().any(|source| usage.sources.get(source)
        .is_none_or(|used| !used.fields.iter().any(|field| field.as_str() == PCT_RATE_FIELD)))
    { return Ok(Projected::NotFound); }
    for form in [DisclosureForm::TypedValue, DisclosureForm::FreeText] {
        usage.form = form;
        let source_context = ViewContext { usage: &usage, ..*context };
        if !matches!(guard(Some(GuardedOutput { world: &scope.world, label: &declared.label,
            rights: &source_rights, existence: &Existence::ContentOnly,
            digest: hash(b"fpline.pct-source-preflight/1"),
        }), &source_context, || ()), Ok(Projected::Visible(()))) {
            return Ok(Projected::NotFound);
        }
        let mapping = guard_source_inputs(ledger, &[&input.mapping], &source_context);
        let legal = guard_legal_consumer_scope(ledger, legal_scope, &source_context, anchor, at);
        if withheld(&mapping) || withheld(&legal) { return Ok(Projected::NotFound); }
        mapping?;
        legal?;
    }
    Ok(Projected::Visible(declared))
}

fn source_at_cut(
    ledger: &LedgerStore, source: &RetainedSourceInput, anchor: &Anchor, at: Instant,
    ready: &mut BTreeMap<ContextRef, bool>,
) -> Result<bool, PctInputError> {
    if !reference_at_cut(ledger, source.committed, anchor, at, ready) { return Ok(false); }
    if let Some(audit) = &source.material {
        let reference = material_binding_reference(audit)?;
        if !reference_at_cut(ledger, reference, anchor, at, ready)
            || source_input_checked_at(source)?.is_some_and(|checked_at| checked_at > at)
        { return Ok(false); }
    }
    Ok(true)
}

fn reference_at_cut(
    ledger: &LedgerStore, reference: ContextRef, anchor: &Anchor, at: Instant,
    ready: &mut BTreeMap<ContextRef, bool>,
) -> bool {
    reference.seq <= anchor.contexts.get(&reference.context).map_or(0, |head| head.seq)
        && operationally_available(ledger, reference, at, ready)
}

fn rate_interval(rate: &PctRateSpec) -> Result<TimeInterval, PctInputError> {
    TimeInterval::new(Instant::from_unix_seconds(rate.movement.effective.start_unix_seconds()),
        Instant::from_unix_seconds(rate.movement.effective.end_unix_seconds()))
        .map_err(|_| PctSourceError::Invalid("legal rate movement interval").into())
}

fn total_binding(source: &FilingQuarterSource) -> PctFiledTotalBinding {
    PctFiledTotalBinding { binding: Page700Binding { line: Page700Line::FiledTotal,
        cell: source.binding.cell.clone(), extraction: source.binding.extraction.clone() },
        source_sha256s: source.binding.source_sha256s.clone() }
}

fn rate_binding(rate: &PctRateSpec, stored: &StoredLegalSelection) -> PctRateBinding {
    PctRateBinding { movement: rate.movement.clone(),
        selection_fingerprint: stored.selection.fingerprint(), schedule: rate.schedule.clone(),
        component: rate.component.clone(), denominator: rate.denominator.clone() }
}

fn select_total(
    state: &FilingConsumerState, source: &FilingQuarterSource, role: PctRole,
    cut: &QueryCut, policy: &FilingVintagePolicy, context: &ViewContext<'_>,
    output: &mut BTreeMap<FilingFactId, PctFilingSource>,
) -> Result<Projected<Option<FilingSelection>>, PctInputError> {
    let query = FilingQuery { cell: source.binding.cell.clone(), parser: source.binding.extraction.clone(),
        policy: Some(policy.clone()), cut: cut.clone(), mode: FilingReadMode::Operational, require_fact: None };
    let selected = match state.history.project(&query, context)? {
        Projected::Visible(Ok(selected)) => selected,
        Projected::Visible(Err(FilingQueryError::NoFactInDomain)) => return Ok(Projected::Visible(None)),
        Projected::NotFound if !state.facts.values().any(|record| record.fact.key().cell == source.binding.cell) =>
            return Ok(Projected::Visible(None)),
        Projected::Visible(Err(error)) => return Err(error.into()),
        _ => return Ok(Projected::NotFound),
    };
    if !source.matches_selection(&selected) { return Err(PctSourceError::SourceOutsideMapping(role).into()); }
    let record = state.facts.get(selected.fact().id())
        .ok_or(PctInputError::Invalid("selected PCT filing has no retained authority record"))?;
    if !line9_coordinate(&record.fact, &record.provenance) { return Err(PctSourceError::SchemaDrift.into()); }
    output.insert(record.fact.id().clone(), PctFilingSource {
        fact: record.fact.clone(), provenance: record.provenance.clone(), committed: record.committed,
    });
    Ok(Projected::Visible(Some(selected)))
}

/// A declaration cannot relabel a different extracted schedule as line 9.
fn line9_coordinate(fact: &FilingFactView, provenance: &JsonValue) -> bool {
    let Some(address) = provenance.get("address") else { return false; };
    let Some(coordinate) = provenance.get("coordinate") else { return false; };
    if address.get("form").and_then(JsonValue::as_str) != Some("6")
        || address.get("page").and_then(JsonValue::as_str) != Some("700")
        || address.get("line").and_then(JsonValue::as_str) != Some("9")
    { return false; }
    match &fact.key().cell.locator {
        FilingLocator::PageLine { .. } => coordinate.get("kind").and_then(JsonValue::as_str) == Some("dbf"),
        FilingLocator::Xbrl { .. } => coordinate.get("kind").and_then(JsonValue::as_str) == Some("xbrl"),
        FilingLocator::XbrlText { .. } => false,
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn resolve_pct(
    ledger: &LedgerStore, cas: &CasStore, input: &PctInput,
    scope: &FilingDecisionScope, anchor: &Anchor, registry: &Registry, context: &ViewContext<'_>,
) -> Result<Projected<ResolvedPct>, PctInputError> {
    let legal_scope = FilingDecisionScope { context: ScopeId::parse(ContextId::CellReg.as_str())?, ..scope.clone() };
    let Projected::Visible(mut restrictions) = preflight(ledger, input, scope, &legal_scope, anchor, context)?
        else { return Ok(Projected::NotFound); };
    input.validate()?;
    if &input.spec.scope != scope { return Err(PctSourceError::SupportMismatch("PCT original decision scope").into()); }
    let at = anchor.record_time.observed_at();
    let sequence = anchor.contexts.get(&ContextId::CellFil).map_or(0, |head| head.seq);
    if input.spec.admission.available_to_decider == AvailabilityTime::Unknown {
        return Err(FilingQueryError::VintageUnspecified.into());
    }
    if at > context.viewer.at() || input.spec.cut.at() > at || input.spec.cut.sequence() > sequence
        || input.spec.admission.sequence > sequence || !input.spec.admission.available_to_decider.available_by(at)
    { return Err(PctSourceError::AvailabilityLookahead.into()); }
    let anchor_id = RuntimeId::parse(&anchor.anchor_id)
        .map_err(|_| PctInputError::Invalid("PCT retained anchor identity is invalid"))?;
    let cut = QueryCut::new(anchor_id.clone(), sequence, at)?;
    let legal_cut = QueryCut::new(anchor_id,
        anchor.contexts.get(&ContextId::CellReg).map_or(0, |head| head.seq), at)?;
    let policy = FilingVintagePolicy::LatestAsKnownAt(at);
    let mut ready = BTreeMap::new();
    if !source_at_cut(ledger, &input.mapping, anchor, at, &mut ready)? {
        return Err(PctSourceError::AvailabilityLookahead.into());
    }
    let Projected::Visible(mut verified) = project_source_inputs(ledger, cas, &[&input.mapping], context)?
        else { return Ok(Projected::NotFound); };
    let mapping = verified.pop().ok_or(PctInputError::Invalid("PCT mapping capture is unavailable"))?;
    if mapping.metadata.retrieved_at > at { return Err(PctSourceError::AvailabilityLookahead.into()); }
    restrictions = join(&restrictions, &mapping.restrictions)?;
    let mut refs: BTreeSet<_> = mapping.refs.into_iter().collect();

    let Projected::Visible(state) = filing_consumer_state(ledger, cas, scope, registry, context, anchor, at)?
        else { return Ok(Projected::NotFound); };
    restrictions = join(&restrictions, &state.restrictions)?;
    refs.extend(state.refs.iter().copied());
    let mut filings = BTreeMap::new();
    let Projected::Visible(earlier) = select_total(&state, &input.spec.earlier_total,
        PctRole::EarlierFiledCos, &cut, &policy, context, &mut filings)?
        else { return Ok(Projected::NotFound); };
    let Projected::Visible(later) = select_total(&state, &input.spec.later_total,
        PctRole::LaterFiledCos, &cut, &policy, context, &mut filings)?
        else { return Ok(Projected::NotFound); };

    let mut legal = BTreeMap::new();
    for (role, declaration) in [(PctRole::PriorFiledRate, &input.spec.prior_rate),
        (PctRole::ProposedRate, &input.spec.proposed_rate)]
    {
        let Some(declaration) = declaration else { continue; };
        match read_legal_selection(ledger, cas, &legal_scope, &declaration.instrument,
            rate_interval(declaration)?, registry, context, anchor, at)? {
            Projected::Visible(Ok(stored)) => {
                if stored.selection.cut() != &legal_cut {
                    return Err(PctSourceError::SupportMismatch("PCT legal authority cut").into());
                }
                restrictions = join(&restrictions, &stored.restrictions)?;
                refs.extend(stored.evidence_refs.iter().copied());
                legal.insert(role, stored);
            },
            Projected::Visible(Err(error)) => return Err(error.into()),
            // Full legal-scope metadata was authorized above. An absent
            // eligible instrument supplies no rate, never an inferred zero.
            Projected::NotFound => {},
            _ => return Ok(Projected::NotFound),
        }
    }
    if refs.len() > MAX_REFS { return Err(PctInputError::Invalid("PCT evidence exceeds its reference bound")); }
    if refs.iter().any(|reference| !reference_at_cut(ledger, *reference, anchor, at, &mut ready)) {
        return Err(PctSourceError::AvailabilityLookahead.into());
    }
    if !permitted(scope, &restrictions, context) { return Ok(Projected::NotFound); }
    let mut rates = Vec::new();
    let mut bytes_read = 0;
    for (role, declaration) in [(PctRole::PriorFiledRate, &input.spec.prior_rate),
        (PctRole::ProposedRate, &input.spec.proposed_rate)]
    {
        if let (Some(declaration), Some(stored)) = (declaration, legal.get(&role)) {
            rates.extend(super::rates::verify_rate_tokens(cas, declaration, stored, role, registry, &mut bytes_read)?);
        }
    }
    let binding = |role, declaration: &Option<PctRateSpec>| declaration.as_ref()
        .zip(legal.get(&role)).map(|(declaration, stored)| rate_binding(declaration, stored));
    let mapping = PctSourceMapping::from_admitted(PctSourceMappingSpec {
        id: input.spec.id.clone(), mapping_digest: input.fingerprint()?, scope: scope.clone(),
        cut: cut.clone(), legal_cut: legal_cut.clone(), vintage_policy: policy,
        index_year: input.spec.index_year, reporting_utc_offset_seconds: input.spec.reporting_utc_offset_seconds,
        movement: input.spec.movement.clone(),
        prior_rate: binding(PctRole::PriorFiledRate, &input.spec.prior_rate),
        proposed_rate: binding(PctRole::ProposedRate, &input.spec.proposed_rate),
        earlier_total: total_binding(&input.spec.earlier_total), later_total: total_binding(&input.spec.later_total),
        admission: FilingAdmission { restrictions: restrictions.clone(), ..input.spec.admission.clone() },
    })?;
    let inputs = PctSourceInputs {
        prior_filed_rate: legal.get(&PctRole::PriorFiledRate).map(|stored| stored.selection.clone()),
        proposed_rate: legal.get(&PctRole::ProposedRate).map(|stored| stored.selection.clone()),
        earlier_filed_cos: earlier, later_filed_cos: later,
    };
    let calculation = match assess_pct(&mapping, &inputs, &input.sender_taint, context)? {
        Projected::Visible(Ok(value)) => value,
        Projected::Visible(Err(error)) => return Err(error.into()),
        _ => return Ok(Projected::NotFound),
    };
    let view = match calculation.project(context)? {
        Projected::Visible(Ok(value)) => value,
        Projected::Visible(Err(error)) => return Err(error.into()),
        _ => return Ok(Projected::NotFound),
    };
    Ok(Projected::Visible(ResolvedPct { cut, legal_cut, view, legal, filings, rates,
        mapping_capture: input.mapping_capture(), restrictions,
        evidence_refs: refs.into_iter().collect(), input_anchor_digest: anchor.digest() }))
}
