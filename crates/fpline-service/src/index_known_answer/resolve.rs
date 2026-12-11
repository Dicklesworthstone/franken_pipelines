//! Resolve the entire declared annual cohort before releasing any comparison.
use std::collections::BTreeMap;

use fpline_claim::{DisclosureForm, DisclosureVenue, FilingDecisionScope, Label,
    Projected, RecordError, Restriction, ScopeId, SourceRestrictions, ViewContext,
    project_filing_calculation};
use fpline_envelope::json;
use fpline_ledger::{Anchor, ContextId, ContextRef};
use fpline_time::Instant;
use fpline_units::Registry;

use crate::ServiceNode;
use crate::ceiling_inputs::{CeilingInput, CeilingSeedSpec, guard_ceiling_input, resolve_ceiling};
use crate::filing_store::operationally_available;
use crate::harvest_store::{VerifiedSourceInput, guard_source_inputs, material_binding_reference,
    project_source_inputs, source_input_checked_at, verify_capture_evidence};
use crate::index_capture::IndexKnownAnswer;
use crate::pct_inputs::{PctInput, guard_pct_input, resolve_pct};

use super::{Comparison, oracle::{MAX_BYTES, MAX_ROWS, Oracle}, wire};

fn join(left: &SourceRestrictions, right: &SourceRestrictions) -> Option<SourceRestrictions> {
    Some(SourceRestrictions { label: left.label.join(&right.label).ok()?,
        rights: left.rights.join(&right.rights).ok()? })
}

fn available(node: &ServiceNode, reference: ContextRef, anchor: &Anchor, at: Instant,
    ready: &mut BTreeMap<ContextRef, bool>) -> bool {
    reference.seq <= anchor.contexts.get(&reference.context).map_or(0, |head| head.seq)
        && operationally_available(&node.ledger, reference, at, ready)
}

fn oracle(node: &ServiceNode, input: &IndexKnownAnswer, anchor: &Anchor,
    context: &ViewContext<'_>) -> Option<(Oracle, VerifiedSourceInput)> {
    let source = &input.oracle;
    let at = anchor.record_time.observed_at();
    let mut ready = BTreeMap::new();
    if at > context.viewer.at() || !available(node, source.committed, anchor, at, &mut ready)
        || source_input_checked_at(source).ok()?.is_some_and(|checked| checked > at) { return None; }
    if let Some(audit) = &source.material
        && !available(node, material_binding_reference(audit).ok()?, anchor, at, &mut ready) { return None; }
    let Projected::Visible(mut verified) = project_source_inputs(
        &node.ledger, &node.cas, &[source], context).ok()? else { return None; };
    let verified = verified.pop()?;
    if verified.metadata.size > MAX_BYTES || verified.metadata.retrieved_at > at
        || verified.refs.iter().any(|reference| !available(node, *reference, anchor, at, &mut ready)) { return None; }
    let evidence = verify_capture_evidence(&node.ledger, &node.cas, &source.raw).ok()?;
    if evidence.scope().world != input.scope.world || evidence.admission().sequence != source.committed.seq
        || evidence.admission().witness != source.committed.digest
        || !evidence.admission().available_to_decider.available_by(at) { return None; }
    let (_, bytes) = node.cas.get_verified(source.raw.cas_root).ok()?;
    let value = json::parse(&bytes).ok()?;
    let oracle = Oracle::parse(&value)?;
    if oracle.index_year != input.index_year { return None; }
    Some((oracle, verified))
}

/// Exact roster equality is checked before any constituent arithmetic. A caller
/// cannot exclude an installed movement by naming a smaller comparison file.
fn matches_roster(oracle: &Oracle, ceilings: &[&CeilingInput], pcts: &[&PctInput]) -> Option<()> {
    if oracle.ceilings.len() != ceilings.len() || oracle.pcts.len() != pcts.len() { return None; }
    let mut ceiling_ids = std::collections::BTreeSet::new();
    for input in ceilings {
        if !ceiling_ids.insert(&input.spec.id) || !matches!(&input.spec.seed, CeilingSeedSpec::Indexed { .. })
            || oracle.ceilings.get(&input.spec.id)?.declaration_fingerprint != input.fingerprint().ok()? { return None; }
    }
    let mut pct_ids = std::collections::BTreeSet::new();
    for input in pcts {
        if !pct_ids.insert(&input.spec.id)
            || oracle.pcts.get(&input.spec.id)?.declaration_fingerprint != input.fingerprint().ok()? { return None; }
    }
    Some(())
}

/// Every preflight runs before oracle or operand CAS opens. Failures collapse to
/// the same unavailable response, so an earlier corrupt member never outranks a
/// later hidden member. Numeric mismatches are returned only for a fully visible
/// and source-resolved cohort under its joined disclosure restrictions.
#[allow(clippy::too_many_arguments)]
pub(super) fn resolve(node: &ServiceNode, input: &IndexKnownAnswer,
    ceilings: &[&CeilingInput], pcts: &[&PctInput], anchor: &Anchor,
    registry: &Registry, context: &ViewContext<'_>) -> Option<Comparison> {
    if &input.scope.world != context.viewer.world() || input.oracle.world != input.scope.world
        || context.usage.form != DisclosureForm::TypedValue
        || !matches!(context.usage.venue, DisclosureVenue::Internal(_))
        || ceilings.len() > MAX_ROWS || pcts.len() > MAX_ROWS { return None; }
    let legal_scope = FilingDecisionScope {
        context: ScopeId::parse(ContextId::CellReg.as_str()).ok()?, ..input.scope.clone()
    };
    let sender = Label::new([Restriction::Internal]).ok()?;
    let mut declared = input.oracle.restrictions.clone();
    declared.label = declared.label.join(&sender).ok()?;
    let mut visible = true;
    let mut oracle_usage = context.usage.clone();
    oracle_usage.sources.retain(|source, _| input.oracle.restrictions.rights.sources().contains(source));
    for form in [DisclosureForm::TypedValue, DisclosureForm::FreeText] {
        oracle_usage.form = form;
        let oracle_context = ViewContext { usage: &oracle_usage, ..*context };
        visible &= matches!(guard_source_inputs(&node.ledger, &[&input.oracle], &oracle_context),
            Ok(Projected::Visible(())));
    }
    let mut absorb = |result: Option<SourceRestrictions>| {
        let Some(restrictions) = result else { visible = false; return; };
        // The comparison capture must not double as a calculation operand,
        // owner mapping, legal source, or notice/BLS evidence.
        if restrictions.rights.sources().iter().any(|right|
            right.source.as_bytes() == input.oracle.raw.source_sha256.as_bytes()) { visible = false; }
        match join(&declared, &restrictions) {
            Some(joined) => declared = joined, None => visible = false,
        }
    };
    for declaration in ceilings {
        let guarded = guard_ceiling_input(&node.ledger, declaration, &input.scope,
            &legal_scope, anchor, context);
        absorb(match guarded { Ok(Projected::Visible(value)) => Some(value), _ => None });
    }
    for declaration in pcts {
        let guarded = guard_pct_input(&node.ledger, declaration, &input.scope,
            &legal_scope, anchor, context);
        absorb(match guarded { Ok(Projected::Visible(value)) => Some(value), _ => None });
    }
    if !visible { return None; }
    let mut usage = context.usage.clone();
    usage.sources.retain(|source, _| declared.rights.sources().contains(source));
    let aggregate = ViewContext { usage: &usage, ..*context };
    if !matches!(project_filing_calculation(&input.scope.world, &[], &[&declared], &sender, &aggregate,
        || Ok::<(), RecordError>(())), Ok(Projected::Visible(Ok(())))) { return None; }

    let (oracle, verified) = oracle(node, input, anchor, &aggregate)?;
    matches_roster(&oracle, ceilings, pcts)?;
    let mut resolved_ceilings = Vec::with_capacity(ceilings.len());
    let mut resolved_pcts = Vec::with_capacity(pcts.len());
    let mut restrictions = verified.restrictions.clone();
    for declaration in ceilings {
        let Projected::Visible(resolved) = resolve_ceiling(&node.ledger, &node.cas, declaration,
            &input.scope, anchor, registry, context).ok()? else { return None; };
        restrictions = join(&restrictions, &resolved.restrictions)?;
        resolved_ceilings.push((*declaration, resolved));
    }
    for declaration in pcts {
        let Projected::Visible(resolved) = resolve_pct(&node.ledger, &node.cas, declaration,
            &input.scope, anchor, registry, context).ok()? else { return None; };
        restrictions = join(&restrictions, &resolved.restrictions)?;
        resolved_pcts.push((*declaration, resolved));
    }
    usage.sources.retain(|source, _| restrictions.rights.sources().contains(source));
    let aggregate = ViewContext { usage: &usage, ..*context };
    match project_filing_calculation(&input.scope.world, &[], &[&restrictions], &sender, &aggregate,
        || Ok::<_, RecordError>(wire::encode(input, &oracle, &verified, anchor,
            &resolved_ceilings, &resolved_pcts, &aggregate))).ok()? {
        Projected::Visible(Ok(value)) => value, _ => None,
    }
}
