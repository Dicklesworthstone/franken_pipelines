//! Current-permission replay of owner-admitted workpaper sources at their fixed
//! original CELL-SRC cut. Hidden, corrupt and unavailable inputs stay identical.
mod ppi;

use std::collections::BTreeMap;

use fpline_claim::{DisclosureForm, DisclosureVenue, FilingAdmission, Label, Projected, Restriction, ViewContext};
use fpline_envelope::JsonValue;
use fpline_ledger::{Anchor, ContextId, ContextRef};
use fpline_ratebase::oracle::{KahnOracle, compare_workpaper};
use fpline_time::Instant;

use crate::ServiceNode;
use crate::harvest_store::{guard_source_inputs, material_binding_reference, reference_at_cut,
    project_source_inputs, source_input_checked_at, verify_capture_evidence};
use crate::workpaper_capture::WorkpaperKnownAnswer;

const MAX_WORKBOOK_BYTES: u64 = 16 * 1024 * 1024;

pub(crate) struct WorkpaperResolved {
    pub(crate) conforms: bool,
    pub(crate) data: BTreeMap<String, JsonValue>,
}

fn available(node: &ServiceNode, reference: ContextRef, original: &Anchor, requested: &Anchor,
    at: Instant, ready: &mut BTreeMap<ContextRef, bool>) -> bool {
    reference.seq <= original.contexts.get(&reference.context).map_or(0, |head| head.seq)
        && reference_at_cut(&node.ledger, reference, requested, at, ready)
}

/// No diagnostic is returned until all five original/material grants have
/// passed both forms. The same checks run after restart and for old read cuts.
pub(crate) fn resolve(node: &ServiceNode, input: &WorkpaperKnownAnswer, anchor: &Anchor,
    context: &ViewContext<'_>) -> Option<(WorkpaperResolved, Option<JsonValue>)> {
    if &input.scope.world != context.viewer.world() || context.usage.form != DisclosureForm::TypedValue
        || !matches!(context.usage.venue, DisclosureVenue::Internal(_)) { return None; }
    let sources: Vec<_> = input.sources.iter().collect();
    let mut usage = context.usage.clone();
    usage.sources.retain(|right, _| sources.iter().any(|source| source.restrictions.rights.sources().contains(right)));
    for form in [DisclosureForm::TypedValue, DisclosureForm::FreeText] {
        usage.form = form;
        let source_context = ViewContext { usage: &usage, ..*context };
        if !matches!(guard_source_inputs(&node.ledger, &sources, &source_context), Ok(Projected::Visible(()))) {
            return None;
        }
    }
    // Only now inspect retained source-dependent cut/admission coordinates.
    // The original identity must never silently bind to the request's anchor.
    let original = node.anchor_at(input.cut.anchor().as_str())?;
    let at = input.cut.at();
    let requested_at = anchor.record_time.supported().earliest();
    if at > original.record_time.supported().earliest() || at > requested_at
        || requested_at > context.viewer.at()
        || input.cut.sequence() != original.contexts.get(&ContextId::CellSrc)?.seq
        || original.contexts.iter().any(|(id, head)| head.seq > anchor.contexts.get(id).map_or(0, |head| head.seq)) {
        return None;
    }
    let mut ready = BTreeMap::new();
    for source in &sources {
        if !available(node, source.committed, original, anchor, at, &mut ready)
            || source_input_checked_at(source).ok()?.is_some_and(|checked| checked > at) { return None; }
        if let Some(audit) = &source.material
            && !available(node, material_binding_reference(audit).ok()?, original, anchor, at, &mut ready) { return None; }
    }
    let source_context = ViewContext { usage: &usage, ..*context };
    let Projected::Visible(verified) = project_source_inputs(&node.ledger, &node.cas, &sources, &source_context).ok()?
        else { return None; };
    if verified.len() != 5 { return None; }
    let mut payloads = Vec::with_capacity(5);
    let mut admissions = Vec::with_capacity(5);
    for (index, (actual, source)) in verified.iter().zip(&sources).enumerate() {
        let limit = if index == 0 { MAX_WORKBOOK_BYTES } else { fpline_envelope::json::MAX_BYTES as u64 };
        if actual.metadata.retrieved_at > at || actual.metadata.size > limit
            || actual.refs.iter().any(|reference| !available(node, *reference, original, anchor, at, &mut ready)) { return None; }
        let evidence = verify_capture_evidence(&node.ledger, &node.cas, &source.raw).ok()?;
        let mut admission = evidence.admission().clone();
        if evidence.scope().world != input.scope.world || admission.sequence != source.committed.seq
            || admission.witness != source.committed.digest
            || !admission.available_to_decider.available_by(at) { return None; }
        admission.restrictions = actual.restrictions.clone();
        admissions.push(admission);
        let (_, bytes) = node.cas.get_verified(source.raw.cas_root).ok()?;
        payloads.push(bytes);
    }
    let admissions: [FilingAdmission; 5] = admissions.try_into().ok()?;
    let [workbook, mapping, report, tolerance, oracle] = payloads.as_slice() else { return None; };
    let (workpaper, expected) = crate::workpaper_inputs::assemble(&input.scope, input.review, &input.cut,
        &input.sources, [workbook, mapping, report, tolerance, oracle], &admissions, Some(input.workpaper_pin))?;
    let oracle = KahnOracle::from_pinned(expected, input.oracle_pin).ok()?;
    let sender = Label::new([Restriction::Internal]).ok()?;
    // Numeric and mismatch diagnostics require the aggregate TypedValue guard,
    // including the actual original workbook, map, report, oracle and tolerance.
    // Preserve the exact selected source use through both projections. Other
    // owner-installed panels may have independently expired or revoked grants;
    // they are neither operands nor disclosure uses of this comparison.
    usage.form = DisclosureForm::TypedValue;
    let calculation_context = ViewContext { usage: &usage, ..*context };
    let Projected::Visible(Ok(calculated)) = compare_workpaper(&workpaper, &oracle, &sender, &calculation_context).ok()?
        else { return None; };
    let Projected::Visible(Ok(view)) = calculated.project(&calculation_context).ok()? else { return None; };
    let answer = crate::workpaper_wire::encode(input, &view, &verified)?;
    let comparison = ppi::compare(node, input, original, context, &view.workpaper().spec().ppi);
    Some((answer, comparison))
}
