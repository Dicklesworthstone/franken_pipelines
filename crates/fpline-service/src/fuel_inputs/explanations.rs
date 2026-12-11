//! Complete documentary-source preflight before any filing or evidence CAS read.
use super::*;
use fpline_claim::{Existence, GuardedOutput, guard};
use fpline_regscreen::cross_schedule_fuel::FUEL_EXPLANATION_FIELD;

pub(super) fn guard_explanations(
    ledger: &LedgerStore, input: &CrossScheduleInput, context: &ViewContext<'_>,
) -> Result<Projected<()>, FuelInputError> {
    if input.explanations.is_empty() { return Ok(Projected::Visible(())); }
    if input.explanations.len() > MAX_FUEL_EXPLANATIONS { return Ok(Projected::NotFound); }
    let mut restrictions = SourceRestrictions {
        label: input.sender_taint.join(&Label::new([Restriction::Internal])?)?,
        rights: fpline_claim::RightsManifest::new([])?,
    };
    let cited: BTreeSet<_> = input.explanations.values().map(|explanation| explanation.source).collect();
    let retained: Vec<_> = input.evidence.iter().filter(|source| cited.contains(&source.raw.source_sha256)).collect();
    if cited.iter().any(|source| !retained.iter().any(|input| &input.raw.source_sha256 == source)) {
        return Ok(Projected::NotFound);
    }
    for explanation in input.explanations.values() {
        if !explanation.source_payload_is_authorized(&input.snapshot.decision, &input.sender_taint, context) {
            return Ok(Projected::NotFound);
        }
        restrictions = join(&restrictions, &explanation.admission.restrictions)?;
    }
    for source in &retained { restrictions = join(&restrictions, &source.restrictions)?; }
    let mut usage = context.usage.clone();
    usage.sources.retain(|source, _| restrictions.rights.sources().contains(source));
    if restrictions.rights.sources().iter().any(|source| usage.sources.get(source)
        .is_none_or(|used| !used.fields.iter().any(|field| field.as_str() == FUEL_EXPLANATION_FIELD)))
    { return Ok(Projected::NotFound); }
    for form in [DisclosureForm::TypedValue, DisclosureForm::FreeText] {
        usage.form = form;
        let context = ViewContext { usage: &usage, ..*context };
        if !matches!(guard(Some(GuardedOutput {
            world: &input.snapshot.decision.world, label: &restrictions.label, rights: &restrictions.rights,
            existence: &Existence::ContentOnly,
            digest: fpline_core::hash::hash(b"fpline.fuel-documentary-source-preflight/1"),
        }), &context, || ()), Ok(Projected::Visible(())))
            || !matches!(guard_source_inputs(ledger, &retained, &context)?, Projected::Visible(()))
        { return Ok(Projected::NotFound); }
    }
    Ok(Projected::Visible(()))
}
