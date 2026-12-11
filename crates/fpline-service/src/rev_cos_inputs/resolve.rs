//! Recover the exact filing totals, revenue determinants and legal clauses.
use super::*;
use std::collections::BTreeSet;
use fpline_claim::{
    Existence, FilingLocator, FilingQuery, FilingReadMode, FilingSelection,
    GuardedOutput, LegalStatus, Restriction, RightsManifest, guard, project_filing_calculation,
};
use fpline_core::{hash::hash, ids::ReceiptId, rate_basis::{
    RateBasisAuthority, RateBasisAuthorityStatus, RateBasisEvidence, RateBasisHandoff,
    RateBasisKnowledgeCut, RateBasisSourceDigest,
}};
use fpline_ledger::{Anchor, LedgerStore};
use fpline_object::CasStore;
use fpline_regscreen::rev_cos::{
    RevenueBasisBinding, RevenueBasisSelection, RevenueClauseBinding, RevenueCosInputs,
    RevenueCosMapping, RevenueCosMappingSpec, RevenueFilingBinding, screen,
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

fn join(left: &SourceRestrictions, right: &SourceRestrictions) -> Result<SourceRestrictions, RevCosInputError> {
    Ok(SourceRestrictions { label: left.label.join(&right.label)?, rights: left.rights.join(&right.rights)? })
}

fn permitted(scope: &FilingDecisionScope, restrictions: &SourceRestrictions, context: &ViewContext<'_>) -> bool {
    matches!(project_filing_calculation(&scope.world, &[], &[restrictions], &Label::public(), context,
        || Ok::<(), RecordError>(())), Ok(Projected::Visible(Ok(()))))
}

fn withheld<T, E>(value: &Result<Projected<T>, E>) -> bool {
    matches!(value, Ok(Projected::NotFound | Projected::Redacted { .. }))
}

/// Authorize every family from retained metadata before opening any archive or
/// source CAS. Legal excerpts and the captured interpretation require both
/// typed and free-text permission for their explicitly selected field; filing
/// values retain their own typed use and never acquire a new text permission.
fn preflight(
    ledger: &LedgerStore, input: &RevCosInput, scope: &FilingDecisionScope,
    legal_scope: &FilingDecisionScope, anchor: &Anchor, context: &ViewContext<'_>,
) -> Result<Projected<SourceRestrictions>, RevCosInputError> {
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
        || [&input.spec.revenue, &input.spec.filed_cos].into_iter()
            .chain(input.spec.basis.iter().filter_map(|row| row.revenue.as_ref()))
            .any(|source| !source.source_pins_are_valid() || !source.binding.source_sha256s.iter().all(covered))
        || input.spec.basis.iter().flat_map(|row| row.instruments.values())
            .flat_map(BTreeMap::values).any(|selector| !covered(&selector.source))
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
        .is_none_or(|used| !used.fields.iter().any(|field| field.as_str() == REV_COS_CLAUSE_FIELD)))
    { return Ok(Projected::NotFound); }
    for form in [DisclosureForm::TypedValue, DisclosureForm::FreeText] {
        usage.form = form;
        let source_context = ViewContext { usage: &usage, ..*context };
        if !matches!(guard(Some(GuardedOutput { world: &scope.world, label: &declared.label,
            rights: &source_rights, existence: &Existence::ContentOnly,
            digest: hash(b"fpline.rev-cos-source-preflight/1"),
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
) -> Result<bool, RevCosInputError> {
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

fn movement_interval(row: &RevCosBasisSpec) -> Result<TimeInterval, RevCosInputError> {
    TimeInterval::new(Instant::from_unix_seconds(row.movement.effective.start_unix_seconds()),
        Instant::from_unix_seconds(row.movement.effective.end_unix_seconds()))
        .map_err(|_| RevenueCosError::Invalid("revenue/COS legal movement interval").into())
}

fn filing_binding(source: &FilingQuarterSource) -> RevenueFilingBinding {
    RevenueFilingBinding { cell: source.binding.cell.clone(), extraction: source.binding.extraction.clone(),
        source_sha256s: source.binding.source_sha256s.clone() }
}

#[allow(clippy::too_many_arguments)]
fn select_filing(
    state: &FilingConsumerState, source: &FilingQuarterSource, total_line: Option<&str>,
    cut: &QueryCut, policy: &FilingVintagePolicy, context: &ViewContext<'_>,
    output: &mut BTreeMap<FilingFactId, RevCosFilingSource>,
) -> Result<Projected<Option<FilingSelection>>, RevCosInputError> {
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
    if !source.matches_selection(&selected) { return Err(RevenueCosError::SourceOutsideMapping.into()); }
    let record = state.facts.get(selected.fact().id())
        .ok_or(RevCosInputError::Invalid("selected revenue/COS filing has no retained authority record"))?;
    if !filing_coordinate(&record.fact, &record.provenance, total_line) {
        return Err(RevenueCosError::SchemaDrift.into());
    }
    output.insert(record.fact.id().clone(), RevCosFilingSource {
        fact: record.fact.clone(), provenance: record.provenance.clone(), committed: record.committed,
    });
    Ok(Projected::Visible(Some(selected)))
}

/// Declaration labels cannot relabel an extracted schedule. Carrier totals
/// require Page 700 line 10/9 in the retained extraction; movement determinants
/// retain their separate Form 6 cell and are checked for scope by the engine.
fn filing_coordinate(fact: &FilingFactView, provenance: &JsonValue, total_line: Option<&str>) -> bool {
    let Some(address) = provenance.get("address") else { return false; };
    let Some(coordinate) = provenance.get("coordinate") else { return false; };
    if address.get("form").and_then(JsonValue::as_str) != Some("6")
        || total_line.is_some_and(|line|
            address.get("page").and_then(JsonValue::as_str) != Some("700")
                || address.get("line").and_then(JsonValue::as_str) != Some(line))
    { return false; }
    match &fact.key().cell.locator {
        FilingLocator::PageLine { .. } => coordinate.get("kind").and_then(JsonValue::as_str) == Some("dbf"),
        FilingLocator::Xbrl { .. } => coordinate.get("kind").and_then(JsonValue::as_str) == Some("xbrl"),
        FilingLocator::XbrlText { .. } => false,
    }
}

/// Different mapping addresses cannot turn one physical source value into
/// separate revenue. In particular, separate pinned DBF maps can assign one
/// field to different logical PageLine cells. Distinct dimensional XBRL facts
/// remain valid even when they share a printed schedule address.
fn require_distinct_source_cells(filings: &BTreeMap<FilingFactId, RevCosFilingSource>)
    -> Result<(), RevCosInputError>
{
    let mut coordinates = BTreeSet::new();
    for source in filings.values() {
        let Some(JsonValue::Array(range)) = source.provenance.get("coordinate")
            .and_then(|coordinate| coordinate.get("byte_range"))
            else { return Err(RevenueCosError::SchemaDrift.into()); };
        let [JsonValue::Number(start), JsonValue::Number(end)] = range.as_slice()
            else { return Err(RevenueCosError::SchemaDrift.into()); };
        let (Ok(start), Ok(end)) = (start.parse::<usize>(), end.parse::<usize>())
            else { return Err(RevenueCosError::SchemaDrift.into()); };
        if start >= end { return Err(RevenueCosError::SchemaDrift.into()); }
        if !coordinates.insert((source.fact.source_sha256(), start, end)) {
            return Err(RevenueCosError::SupportMismatch("revenue/COS operands reuse a physical source cell").into());
        }
    }
    Ok(())
}

fn basis_binding(
    input: &RevCosInput, row: &RevCosBasisSpec, legal: &BTreeMap<ScopeId, StoredLegalSelection>,
    clauses: &[RevCosClause], legal_cut: &QueryCut,
) -> Result<RevenueBasisBinding, RevCosInputError> {
    let mut evidence = Vec::new();
    let mut bindings = Vec::new();
    for clause in clauses.iter().filter(|clause| clause.row == row.id) {
        let selected = legal.get(&clause.instrument).ok_or(RevenueCosError::RateBasisJoinMissing)?;
        let fact = selected.selection.segments().iter().map(|segment| segment.view())
            .find(|fact| fact.id() == clause.fact).ok_or(RevenueCosError::RateBasisJoinMissing)?;
        let selector = row.instruments.get(&clause.instrument).and_then(|sources| sources.get(&clause.fact))
            .ok_or(RevenueCosError::SourceOutsideMapping)?;
        let material = selected.material.get(&clause.fact).ok_or(RevenueCosError::RateBasisJoinMissing)?;
        let status = if fact.status().operative() { RateBasisAuthorityStatus::Operative }
            else if fact.status() == LegalStatus::Filed { RateBasisAuthorityStatus::Filed }
            else { return Err(RecordError::LegalStatusInsufficient.into()); };
        let witness = fact.status_witness()?;
        if witness.cut != *legal_cut || witness.receipt != material.committed.digest
            || material.committed.context != ContextId::CellReg
            || material.committed.seq > legal_cut.sequence()
        { return Err(RevenueCosError::SupportMismatch("revenue/COS selected native legal witness").into()); }
        // This identifier refers to the verified native CELL-REG admission. It
        // does not invent a separate issuer act, external receipt or authority.
        let receipt = ReceiptId::parse(&format!("rcpt_{}", witness.receipt.to_hex()))
            .map_err(|_| RevCosInputError::Invalid("revenue/COS native legal receipt identity"))?;
        let fact_reference = RuntimeId::parse(&fact.id().to_string())
            .map_err(|_| RevCosInputError::Invalid("revenue/COS immutable legal fact identity"))?;
        evidence.push(RateBasisEvidence {
            original_tag: selector.original_tag.clone(), source_vintage: fact.instrument().version.to_string(),
            receipt, receipt_digest: witness.receipt,
            source_digest: RateBasisSourceDigest::Sha256(*clause.source_sha256.as_bytes()),
            locator: Some(fact.instrument().locator.clone()),
            authority: Some(RateBasisAuthority { fact: fact_reference, clause: clause.clause.clone(), status }),
        });
        bindings.push(RevenueClauseBinding { clause: clause.clause.clone(), fact: clause.fact,
            locator: clause.locator.clone(), text_sha256: clause.text_sha256 });
    }
    let handoff = RateBasisHandoff::new(input.spec.scope.world.clone(), row.movement.clone(),
        RateBasisKnowledgeCut { anchor: legal_cut.anchor().clone(), sequence: legal_cut.sequence(),
            at_unix_seconds: legal_cut.at().unix_seconds() }, row.disposition.clone(), evidence)?;
    Ok(RevenueBasisBinding { id: row.id.clone(), handoff, clauses: bindings,
        revenue: row.revenue.as_ref().map(filing_binding) })
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn resolve_rev_cos(
    ledger: &LedgerStore, cas: &CasStore, input: &RevCosInput,
    scope: &FilingDecisionScope, anchor: &Anchor, registry: &Registry, context: &ViewContext<'_>,
) -> Result<Projected<ResolvedRevCos>, RevCosInputError> {
    let legal_scope = FilingDecisionScope { context: ScopeId::parse(ContextId::CellReg.as_str())?, ..scope.clone() };
    let Projected::Visible(mut restrictions) = preflight(ledger, input, scope, &legal_scope, anchor, context)?
        else { return Ok(Projected::NotFound); };
    input.validate()?;
    if &input.spec.scope != scope {
        return Err(RevenueCosError::SupportMismatch("revenue/COS original decision scope").into());
    }
    let at = anchor.record_time.observed_at();
    let sequence = anchor.contexts.get(&ContextId::CellFil).map_or(0, |head| head.seq);
    if input.spec.admission.available_to_decider == AvailabilityTime::Unknown {
        return Err(FilingQueryError::VintageUnspecified.into());
    }
    if at > context.viewer.at() || input.spec.cut.at() > at || input.spec.cut.sequence() > sequence
        || input.spec.admission.sequence > sequence || !input.spec.admission.available_to_decider.available_by(at)
    { return Err(RevenueCosError::AvailabilityLookahead.into()); }
    let anchor_id = RuntimeId::parse(&anchor.anchor_id)
        .map_err(|_| RevCosInputError::Invalid("revenue/COS retained anchor identity is invalid"))?;
    let cut = QueryCut::new(anchor_id.clone(), sequence, at)?;
    let legal_cut = QueryCut::new(anchor_id,
        anchor.contexts.get(&ContextId::CellReg).map_or(0, |head| head.seq), at)?;
    let policy = FilingVintagePolicy::LatestAsKnownAt(at);
    if input.spec.basis.is_empty() || legal_cut.sequence() == 0 {
        return Err(RevenueCosError::RateBasisJoinMissing.into());
    }
    let mut ready = BTreeMap::new();
    if !source_at_cut(ledger, &input.mapping, anchor, at, &mut ready)? {
        return Err(RevenueCosError::AvailabilityLookahead.into());
    }
    let Projected::Visible(mut verified) = project_source_inputs(ledger, cas, &[&input.mapping], context)?
        else { return Ok(Projected::NotFound); };
    let mapping = verified.pop().ok_or(RevCosInputError::Invalid("revenue/COS mapping capture is unavailable"))?;
    if mapping.metadata.retrieved_at > at { return Err(RevenueCosError::AvailabilityLookahead.into()); }
    restrictions = join(&restrictions, &mapping.restrictions)?;
    let mut refs: BTreeSet<_> = mapping.refs.into_iter().collect();
    let Projected::Visible(state) = filing_consumer_state(ledger, cas, scope, registry, context, anchor, at)?
        else { return Ok(Projected::NotFound); };
    restrictions = join(&restrictions, &state.restrictions)?;
    refs.extend(state.refs.iter().copied());
    let mut filings = BTreeMap::new();
    let Projected::Visible(revenue) = select_filing(&state, &input.spec.revenue, Some("10"),
        &cut, &policy, context, &mut filings)? else { return Ok(Projected::NotFound); };
    let Projected::Visible(filed_cos) = select_filing(&state, &input.spec.filed_cos, Some("9"),
        &cut, &policy, context, &mut filings)? else { return Ok(Projected::NotFound); };
    let mut legal = BTreeMap::new();
    let mut basis_inputs = Vec::with_capacity(input.spec.basis.len());
    for row in &input.spec.basis {
        let determinant = if let Some(source) = &row.revenue {
            let Projected::Visible(selected) = select_filing(&state, source, None,
                &cut, &policy, context, &mut filings)? else { return Ok(Projected::NotFound); };
            selected
        } else { None };
        let mut row_legal = BTreeMap::new();
        for instrument in row.instruments.keys() {
            match read_legal_selection(ledger, cas, &legal_scope, instrument,
                movement_interval(row)?, registry, context, anchor, at)? {
                Projected::Visible(Ok(stored)) => {
                    if stored.selection.cut() != &legal_cut {
                        return Err(RevenueCosError::SupportMismatch("revenue/COS legal authority cut").into());
                    }
                    restrictions = join(&restrictions, &stored.restrictions)?;
                    refs.extend(stored.evidence_refs.iter().copied());
                    row_legal.insert(instrument.clone(), stored);
                },
                Projected::Visible(Err(error)) => return Err(error.into()),
                // Complete legal-scope metadata was authorized above. A
                // declared but absent instrument cannot silently disappear
                // from a multi-clause basis interpretation.
                Projected::NotFound => return Err(RevenueCosError::RateBasisJoinMissing.into()),
                _ => return Ok(Projected::NotFound),
            }
        }
        basis_inputs.push(RevenueBasisSelection { id: row.id.clone(),
            legal_sources: row_legal.values().map(|stored| stored.selection.clone()).collect(),
            revenue: determinant });
        legal.insert(row.id.clone(), row_legal);
    }
    require_distinct_source_cells(&filings)?;
    if refs.len() > MAX_REFS { return Err(RevCosInputError::Invalid("revenue/COS evidence exceeds its reference bound")); }
    if refs.iter().any(|reference| !reference_at_cut(ledger, *reference, anchor, at, &mut ready)) {
        return Err(RevenueCosError::AvailabilityLookahead.into());
    }
    if !permitted(scope, &restrictions, context) { return Ok(Projected::NotFound); }
    let clauses = super::clauses::verify_clauses(cas, input, &legal)?;
    let basis = input.spec.basis.iter().map(|row| {
        let selected = legal.get(&row.id).ok_or(RevenueCosError::RateBasisJoinMissing)?;
        basis_binding(input, row, selected, &clauses, &legal_cut)
    }).collect::<Result<Vec<_>, RevCosInputError>>()?;
    let mapping = RevenueCosMapping::from_admitted(RevenueCosMappingSpec {
        id: input.spec.id.clone(), mapping_digest: input.fingerprint()?, scope: scope.clone(),
        cut: cut.clone(), legal_cut: legal_cut.clone(), vintage_policy: policy,
        respondent: input.spec.respondent.clone(), calendar_year: input.spec.calendar_year,
        reporting_utc_offset_seconds: input.spec.reporting_utc_offset_seconds,
        revenue: filing_binding(&input.spec.revenue), filed_cos: filing_binding(&input.spec.filed_cos), basis,
        admission: FilingAdmission { restrictions: restrictions.clone(), ..input.spec.admission.clone() },
    })?;
    let inputs = RevenueCosInputs { revenue, filed_cos, basis: basis_inputs };
    let calculation = match screen(&mapping, &inputs, &input.sender_taint, context)? {
        Projected::Visible(Ok(value)) => value,
        Projected::Visible(Err(error)) => return Err(error.into()),
        _ => return Ok(Projected::NotFound),
    };
    let view = match calculation.project(context)? {
        Projected::Visible(Ok(value)) => value,
        Projected::Visible(Err(error)) => return Err(error.into()),
        _ => return Ok(Projected::NotFound),
    };
    Ok(Projected::Visible(ResolvedRevCos { cut, legal_cut, view, legal, filings, clauses,
        mapping_capture: input.mapping_capture(), restrictions,
        evidence_refs: refs.into_iter().collect(), input_anchor_digest: anchor.digest() }))
}
