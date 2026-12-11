//! Current-policy replay of every exact historical version at its frozen cut.
use std::collections::BTreeMap;

use fpline_claim::{DisclosureForm, DisclosureVenue, Label, Projected, RecordError,
    Restriction, SourceRestrictions, ViewContext, project_filing_calculation};
use fpline_envelope::json;
use fpline_ledger::{Anchor, ContextRef};
use fpline_time::Instant;
use fpline_units::Registry;

use crate::ServiceNode;
use crate::filing_store::operationally_available;
use crate::harvest_store::{VerifiedSourceInput, guard_source_inputs, material_binding_reference,
    project_source_inputs, source_input_checked_at, verify_capture_evidence};
use crate::notice_history_capture::NoticeHistoryKnownAnswer;
use crate::notice_inputs::{NoticeInput, guard_notice_input};

use super::{Comparison, manifest::{MAX_BYTES, Manifest}, wire};

fn join(left: &SourceRestrictions, right: &SourceRestrictions) -> Option<SourceRestrictions> {
    Some(SourceRestrictions { label: left.label.join(&right.label).ok()?,
        rights: left.rights.join(&right.rights).ok()? })
}

fn available(node: &ServiceNode, reference: ContextRef, anchor: &Anchor, at: Instant,
    ready: &mut BTreeMap<ContextRef, bool>) -> bool {
    reference.seq <= anchor.contexts.get(&reference.context).map_or(0, |head| head.seq)
        && operationally_available(&node.ledger, reference, at, ready)
}

fn manifest(node: &ServiceNode, input: &NoticeHistoryKnownAnswer, anchor: &Anchor,
    context: &ViewContext<'_>) -> Option<(Manifest, VerifiedSourceInput)> {
    let source = &input.manifest;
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
    Some((Manifest::parse(&json::parse(&bytes).ok()?)?, verified))
}

/// The roster is first read under its own current grants. Its exact selections
/// are then all preflighted before any notice or monthly operand is opened.
/// No partial cohort, count, failed identity or numeric value escapes when any
/// required member is hidden, absent, substituted or outside its captured cut.
pub(super) fn resolve(node: &ServiceNode, input: &NoticeHistoryKnownAnswer,
    installed: &[NoticeInput], anchor: &Anchor, registry: &Registry, context: &ViewContext<'_>)
    -> Option<Comparison> {
    if &input.scope.world != context.viewer.world() || input.manifest.world != input.scope.world
        || context.usage.form != DisclosureForm::TypedValue
        || !matches!(context.usage.venue, DisclosureVenue::Internal(_)) { return None; }
    let mut manifest_usage = context.usage.clone();
    manifest_usage.sources.retain(|source, _| input.manifest.restrictions.rights.sources().contains(source));
    for form in [DisclosureForm::TypedValue, DisclosureForm::FreeText] {
        manifest_usage.form = form;
        let manifest_context = ViewContext { usage: &manifest_usage, ..*context };
        if !matches!(guard_source_inputs(&node.ledger, &[&input.manifest], &manifest_context),
            Ok(Projected::Visible(()))) { return None; }
    }
    manifest_usage.form = DisclosureForm::TypedValue;
    let manifest_context = ViewContext { usage: &manifest_usage, ..*context };
    let (manifest, verified) = manifest(node, input, anchor, &manifest_context)?;
    let sender = Label::new([Restriction::Internal]).ok()?;
    let mut restrictions = verified.restrictions.clone();
    restrictions.label = restrictions.label.join(&sender).ok()?;
    let mut selected = Vec::with_capacity(manifest.cases.len());
    for case in &manifest.cases {
        let mut candidates = installed.iter().filter(|declaration|
            declaration.spec.scope == input.scope && declaration.spec.index_year == case.year
                && declaration.spec.id == case.declaration_id);
        let declaration = candidates.next()?;
        if candidates.next().is_some() || declaration.fingerprint().ok()? != case.declaration_fingerprint { return None; }
        let replay = node.anchor_at(&case.anchor)?;
        if replay.digest() != case.anchor_digest
            || replay.record_time.observed_at() > anchor.record_time.observed_at()
            || replay.contexts.iter().any(|(id, head)| head.seq > anchor.contexts.get(id).map_or(0, |head| head.seq)) { return None; }
        let Projected::Visible(guarded) = guard_notice_input(&node.ledger, declaration,
            &input.scope, replay, context).ok()? else { return None; };
        // A comparison file cannot also be an operand, interpretation map or
        // legal-authority source. Capture custody alone is not independence.
        if guarded.rights.sources().iter().any(|right|
            right.source.as_bytes() == input.manifest.raw.source_sha256.as_bytes()) { return None; }
        restrictions = join(&restrictions, &guarded)?;
        selected.push((case, declaration, replay));
    }
    let mut usage = context.usage.clone();
    usage.sources.retain(|source, _| restrictions.rights.sources().contains(source));
    let aggregate = ViewContext { usage: &usage, ..*context };
    if !matches!(project_filing_calculation(&input.scope.world, &[], &[&restrictions], &sender, &aggregate,
        || Ok::<(), RecordError>(())), Ok(Projected::Visible(Ok(())))) { return None; }
    let mut cases = Vec::with_capacity(selected.len());
    for (case, declaration, replay) in selected {
        // Reuse all existing precision, series, availability and signed-offset
        // controls; the independent roster never supplies arithmetic inputs.
        let result = crate::notice_known_answer::resolve(node, &[declaration], &input.scope,
            replay, registry, &aggregate, Some(case.year))?;
        cases.push((case, result));
    }
    match project_filing_calculation(&input.scope.world, &[], &[&restrictions], &sender, &aggregate,
        || Ok::<_, RecordError>(wire::encode(input, &verified, anchor, &aggregate, &cases))).ok()? {
        Projected::Visible(Ok(value)) => value, _ => None,
    }
}
