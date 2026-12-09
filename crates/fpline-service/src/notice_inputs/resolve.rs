//! Guarded recovery of an actual notice selection and exact reconstruction inputs.
use super::*;
use std::io::Read;
use fpline_claim::{Existence, GuardedOutput, Issuer, Jurisdiction, LegalKind,
    LegalPayloadView, Restriction, RightsManifest, guard, project_filing_calculation};
use fpline_core::hash::hash;
use fpline_ledger::{Anchor, LedgerStore};
use fpline_object::CasStore;
use fpline_regscreen::{multiplier::{SourcePin, SourcePinSpec}, notice_source::{
    NoticeExtractionBinding, NoticeSourceAdmission, NoticeSourceSpec, assess_notice_at,
}};
use fpline_time::{Instant, SupportedTime};
use fpline_units::RuntimeId;
use crate::filing_store::operationally_available;
use crate::harvest_store::{
    VerifiedSourceInput, guard_source_inputs, material_binding_reference,
    project_source_inputs, source_input_checked_at,
};
use crate::legal_store::{guard_legal_consumer_scope, legal_consumer_restrictions, read_legal_selection};

const MAX_REFS: usize = 32_768;
const MAX_SOURCE_BYTES: usize = 64 * 1024 * 1024;
const MAX_SINGLE_SOURCE_BYTES: usize = 16 * 1024 * 1024;

fn join(left: &SourceRestrictions, right: &SourceRestrictions) -> Result<SourceRestrictions, NoticeInputError> {
    Ok(SourceRestrictions { label: left.label.join(&right.label)?, rights: left.rights.join(&right.rights)? })
}
fn permitted(scope: &FilingDecisionScope, restrictions: &SourceRestrictions, context: &ViewContext<'_>) -> bool {
    matches!(project_filing_calculation(&scope.world, &[], &[restrictions], &Label::public(), context,
        || Ok::<(), RecordError>(())), Ok(Projected::Visible(Ok(()))))
}
fn withheld<T, E>(value: &Result<Projected<T>, E>) -> bool {
    matches!(value, Ok(Projected::NotFound | Projected::Redacted { .. }))
}
fn guard_inputs(ledger: &LedgerStore, inputs: &[&RetainedSourceInput], context: &ViewContext<'_>)
    -> Result<Projected<()>, NoticeInputError>
{
    // An error in one group never outranks a later group's current denial.
    let mut error = None;
    for group in inputs.chunks(16) {
        match guard_source_inputs(ledger, group, context) {
            Ok(Projected::Visible(())) => {},
            Ok(_) => return Ok(Projected::NotFound),
            Err(value) => { if error.is_none() { error = Some(value); } },
        }
    }
    if let Some(error) = error { return Err(error.into()); }
    Ok(Projected::Visible(()))
}

/// Metadata-only full declaration guard. BLS observations require typed rights;
/// exact notice/authority text additionally requires the dedicated field and
/// FreeText rights. This never opens raw, fact, or permission-policy CAS.
pub(crate) fn guard_notice_input(
    ledger: &LedgerStore, input: &NoticeInput, scope: &FilingDecisionScope,
    anchor: &Anchor, context: &ViewContext<'_>,
) -> Result<Projected<SourceRestrictions>, NoticeInputError> {
    if input.mapping.world != scope.world || context.usage.form != DisclosureForm::TypedValue
        || !matches!(context.usage.venue, DisclosureVenue::Internal(_))
        || matches!(context.viewer.recipient(), Recipient::Public)
        || input.sources.len() > MAX_NOTICE_CAPTURES || input.spec.versions.len() > MAX_NOTICE_VERSIONS
    { return Ok(Projected::NotFound); }
    let Ok(label) = input.sender_taint.join(&Label::new([Restriction::Internal])?) else { return Ok(Projected::NotFound); };
    let mut declared = SourceRestrictions { label, rights: RightsManifest::new([])? };
    for right in std::iter::once(&input.spec.admission.restrictions)
        .chain(std::iter::once(&input.mapping.restrictions)).chain(input.sources.values().map(|source| &source.input.restrictions))
    {
        let Ok(next) = join(&declared, right) else { return Ok(Projected::NotFound); }; declared = next;
    }
    if !permitted(scope, &declared, context) { return Ok(Projected::NotFound); }
    let legal_scope = FilingDecisionScope { context: ScopeId::parse(ContextId::CellReg.as_str())?, ..scope.clone() };
    let at = anchor.record_time.observed_at();
    let inputs: Vec<_> = std::iter::once(&input.mapping).chain(input.sources.values().map(|source| &source.input)).collect();
    let sources = guard_inputs(ledger, &inputs, context);
    let legal = legal_consumer_restrictions(ledger, &legal_scope, context, anchor, at);
    if withheld(&sources) || withheld(&legal) { return Ok(Projected::NotFound); }
    sources?;
    let Projected::Visible(legal) = legal? else { return Ok(Projected::NotFound); };
    let Ok(next) = join(&declared, &legal) else { return Ok(Projected::NotFound); }; declared = next;
    if !permitted(scope, &declared, context) { return Ok(Projected::NotFound); }
    let text_sources = input.text_sources();
    let text_inputs: Vec<_> = std::iter::once(&input.mapping)
        .chain(input.sources.iter().filter(|(sha, _)| text_sources.contains(*sha)).map(|(_, source)| &source.input)).collect();
    let mut text_rights = legal.rights.clone();
    for source in &text_inputs {
        let Ok(next) = text_rights.join(&source.restrictions.rights) else { return Ok(Projected::NotFound); };
        text_rights = next;
    }
    let mut usage = context.usage.clone();
    usage.sources.retain(|source, _| text_rights.sources().contains(source));
    if text_rights.sources().iter().any(|source| usage.sources.get(source)
        .is_none_or(|used| !used.fields.iter().any(|field| field.as_str() == NOTICE_TEXT_FIELD)))
    { return Ok(Projected::NotFound); }
    for form in [DisclosureForm::TypedValue, DisclosureForm::FreeText] {
        usage.form = form;
        let source_context = ViewContext { usage: &usage, ..*context };
        if !matches!(guard(Some(GuardedOutput { world: &scope.world, label: &declared.label,
            rights: &text_rights, existence: &Existence::ContentOnly,
            digest: hash(b"fpline.notice-source-preflight/1"),
        }), &source_context, || ()), Ok(Projected::Visible(()))) { return Ok(Projected::NotFound); }
        let sources = guard_inputs(ledger, &text_inputs, &source_context);
        let legal = guard_legal_consumer_scope(ledger, &legal_scope, &source_context, anchor, at);
        if withheld(&sources) || withheld(&legal) { return Ok(Projected::NotFound); }
        sources?; legal?;
    }
    Ok(Projected::Visible(declared))
}

fn lookahead() -> NoticeInputError { MultiplierError::AvailabilityLookahead.into() }
fn invalid() -> NoticeInputError { NoticeInputError::Invalid("notice declaration differs from actual retained source or selected authority") }
fn supported(time: AvailabilityTime, at: Instant) -> Result<SupportedTime, NoticeInputError> {
    match time {
        AvailabilityTime::Unknown => Err(MultiplierError::VintageUnspecified.into()),
        AvailabilityTime::Supported(time) if time.available_by(at) => Ok(time),
        _ => Err(lookahead()),
    }
}
fn reference_at_cut(ledger: &LedgerStore, reference: ContextRef, anchor: &Anchor, at: Instant,
    ready: &mut BTreeMap<ContextRef, bool>) -> bool
{
    reference.seq <= anchor.contexts.get(&reference.context).map_or(0, |head| head.seq)
        && operationally_available(ledger, reference, at, ready)
}
fn source_at_cut(ledger: &LedgerStore, source: &RetainedSourceInput, anchor: &Anchor, at: Instant,
    ready: &mut BTreeMap<ContextRef, bool>) -> Result<bool, NoticeInputError>
{
    if !reference_at_cut(ledger, source.committed, anchor, at, ready) { return Ok(false); }
    if let Some(audit) = &source.material {
        if !reference_at_cut(ledger, material_binding_reference(audit)?, anchor, at, ready)
            || source_input_checked_at(source)?.is_some_and(|checked| checked > at)
        { return Ok(false); }
    }
    Ok(true)
}

/// Preserve all transitive causal references, including original dispatch,
/// completion and material policy checks. Time support never comes from a
/// nominal observed timestamp alone.
fn causal_time(
    ledger: &LedgerStore, source: &RetainedSourceInput, verified: &VerifiedSourceInput,
    anchor: &Anchor, at: Instant, ready: &mut BTreeMap<ContextRef, bool>, all: &mut BTreeSet<ContextRef>,
) -> Result<Instant, NoticeInputError> {
    let mut latest = verified.metadata.retrieved_at;
    if let Some(checked) = source_input_checked_at(source)? { latest = latest.max(checked); }
    let mut pending = verified.refs.clone();
    let mut seen = BTreeSet::new();
    while let Some(reference) = pending.pop() {
        if !seen.insert(reference) { continue; }
        if !reference_at_cut(ledger, reference, anchor, at, ready) { return Err(lookahead()); }
        all.insert(reference);
        if all.len() > MAX_REFS { return Err(NoticeInputError::Invalid("notice evidence reference bound")); }
        let batches = ledger.batches_for(reference.context);
        let batch = batches.binary_search_by_key(&reference.seq, |batch| batch.seq).ok()
            .map(|index| &batches[index]).ok_or_else(invalid)?;
        latest = latest.max(batch.record_time.supported().latest());
        pending.extend(batch.deltas.iter().flat_map(|delta| delta.refs.iter().copied()));
    }
    if latest > at { return Err(lookahead()); }
    Ok(latest)
}
fn availability(declared: SupportedTime, causal: Instant) -> Result<AvailabilityTime, NoticeInputError> {
    Ok(AvailabilityTime::Supported(SupportedTime::new(
        declared.earliest().max(causal), declared.latest().max(causal)).map_err(|_| invalid())?))
}
fn pin(input: &RetainedSourceInput, vintage: &str, publication_time: SupportedTime,
    available_to_decider: AvailabilityTime, locator: String) -> Result<SourcePin, NoticeInputError>
{
    Ok(SourcePin::from_supplied(SourcePinSpec {
        world: input.world.clone(), receipt: RuntimeId::parse(&format!("rcpt_{}", input.committed.digest)).map_err(|_| invalid())?,
        receipt_digest: input.committed.digest, source_sha256: *input.raw.source_sha256.as_bytes(),
        locator, vintage: vintage.into(), publication_time, available_to_decider, sequence: input.committed.seq,
    })?)
}
fn raw(cas: &CasStore, input: &RetainedSourceInput, total: &mut usize) -> Result<Vec<u8>, NoticeInputError> {
    let mut reader = cas.open_verified(input.raw.cas_root).map_err(CaptureError::from)?;
    let size = usize::try_from(reader.manifest().total_bytes).ok().filter(|size| *size <= MAX_SINGLE_SOURCE_BYTES)
        .ok_or(NoticeInputError::Invalid("notice source exceeds its byte bound"))?;
    *total = total.checked_add(size).filter(|size| *size <= MAX_SOURCE_BYTES)
        .ok_or(NoticeInputError::Invalid("notice inputs exceed their aggregate byte bound"))?;
    if reader.manifest().raw_sha256 != *input.raw.source_sha256.as_bytes() { return Err(invalid()); }
    let mut bytes = Vec::with_capacity(size);
    reader.read_to_end(&mut bytes).map_err(|_| CaptureError::Integrity("cannot read retained notice source"))?;
    if hash(&bytes) != input.raw.content_digest { return Err(invalid()); }
    Ok(bytes)
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn resolve_notice_from_stores(
    ledger: &LedgerStore, cas: &CasStore, input: &NoticeInput, scope: &FilingDecisionScope,
    anchor: &Anchor, registry: &Registry, context: &ViewContext<'_>,
) -> Result<Projected<ResolvedNotice>, NoticeInputError> {
    let Projected::Visible(mut restrictions) = guard_notice_input(ledger, input, scope, anchor, context)?
        else { return Ok(Projected::NotFound); };
    input.validate()?;
    if &input.spec.scope != scope { return Err(invalid()); }
    let at = anchor.record_time.observed_at();
    let fil_sequence = anchor.contexts.get(&ContextId::CellFil).map_or(0, |head| head.seq);
    let admission_time = supported(input.spec.admission.available_to_decider, at)?;
    if at > context.viewer.at() || input.spec.cut.at() > at || input.spec.cut.sequence() > fil_sequence
        || input.spec.admission.sequence > input.spec.cut.sequence()
        || !admission_time.available_by(input.spec.cut.at())
    { return Err(lookahead()); }
    let anchor_id = RuntimeId::parse(&anchor.anchor_id).map_err(|_| invalid())?;
    let cut = QueryCut::new(anchor_id.clone(), fil_sequence, at)?;
    let legal_cut = QueryCut::new(anchor_id.clone(), anchor.contexts.get(&ContextId::CellReg).map_or(0, |head| head.seq), at)?;
    let source_cut = QueryCut::new(anchor_id, anchor.contexts.get(&ContextId::CellSrc).map_or(0, |head| head.seq), at)?;
    let legal_scope = FilingDecisionScope { context: ScopeId::parse(ContextId::CellReg.as_str())?, ..scope.clone() };
    let mut ready = BTreeMap::new();
    if !source_at_cut(ledger, &input.mapping, anchor, input.spec.cut.at(), &mut ready)? { return Err(lookahead()); }
    // A decision-time memo must not be reused for a later source cut.
    ready.clear();
    let Projected::Visible(legal) = read_legal_selection(ledger, cas, &legal_scope,
        &input.spec.instrument, input.spec.effective, registry, context, anchor, at)?
        else { return Ok(Projected::NotFound); };
    let legal = legal?;
    if legal.selection.cut() != &legal_cut { return Err(invalid()); }
    let first = legal.selection.segments().first().ok_or(RecordError::LegalStatusInsufficient)?.view();
    if first.kind() != LegalKind::Notice || first.issuer() != &Issuer::Ferc
        || first.jurisdiction() != &Jurisdiction::Ica || !first.status().operative()
        || legal.selection.segments().iter().any(|segment| segment.view().id() != first.id())
    { return Err(RecordError::LegalStatusInsufficient.into()); }
    let selected_fact = first.id();
    let witness = first.status_witness()?;
    let material = legal.material.get(&selected_fact).ok_or_else(invalid)?;
    if material.committed.context != ContextId::CellReg || material.committed.digest != witness.receipt
        || witness.cut != legal_cut || material.committed.seq > legal_cut.sequence()
    { return Err(invalid()); }
    let version = input.spec.versions.get(&selected_fact).ok_or_else(invalid)?;
    let LegalPayloadView::Clause { text_sha256, .. } = first.payload() else { return Err(invalid()); };
    let text_sha256 = *text_sha256;
    let selected_sources: BTreeSet<_> = version.spans().into_iter().map(|span| span.source)
        .chain([version.prior_monthly, version.recent_monthly]).collect();
    let notice_capture = input.sources.get(&version.notice_source).ok_or_else(invalid)?;
    supported(first.time().publication_time(), at)?;
    supported(notice_capture.spec.publication, at)?;
    if notice_capture.spec.vintage != first.instrument().version.as_str()
        || notice_capture.spec.publication != first.time().publication_time()
    { return Err(invalid()); }
    for span in version.spans() {
        let capture = input.sources.get(&span.source).ok_or_else(invalid)?;
        if !first.provenance().sources.contains(&span.source)
            || !material.sources.iter().any(|source| source == &capture.input)
        { return Err(invalid()); }
    }
    for source in &selected_sources {
        let capture = input.sources.get(source).ok_or_else(invalid)?;
        supported(capture.spec.publication, at)?;
        supported(capture.spec.available_to_decider, at)?;
        if !source_at_cut(ledger, &capture.input, anchor, at, &mut ready)? { return Err(lookahead()); }
    }
    let inputs: Vec<_> = std::iter::once(&input.mapping)
        .chain(selected_sources.iter().map(|source| &input.sources[source].input)).collect();
    let mut verified = Vec::with_capacity(inputs.len());
    for group in inputs.chunks(16) {
        let Projected::Visible(part) = project_source_inputs(ledger, cas, group, context)?
            else { return Ok(Projected::NotFound); };
        verified.extend(part);
    }
    if verified.len() != inputs.len() { return Err(invalid()); }
    restrictions = join(&restrictions, &legal.restrictions)?;
    let mut refs: BTreeSet<_> = legal.evidence_refs.iter().copied().collect();
    let mut verified = verified.into_iter();
    let mapping = verified.next().ok_or_else(invalid)?;
    restrictions = join(&restrictions, &mapping.restrictions)?;
    let mapping_causal = causal_time(ledger, &input.mapping, &mapping, anchor, at, &mut ready, &mut refs)?;
    if mapping_causal > input.spec.cut.at() { return Err(lookahead()); }
    // This source is the owner's interpretation decision, not a publisher
    // notice. The time is the original explicit decision boundary, never capture retrieval.
    let mapping_pin = pin(&input.mapping, input.spec.id.as_str(), SupportedTime::at(input.spec.cut.at()),
        availability(admission_time, mapping_causal)?, format!("notice.owner-interpretation@1:{}", input.spec.id.as_str()))?;
    let mut pins = BTreeMap::new();
    let mut bytes = BTreeMap::new();
    let mut sources = Vec::new();
    let mut total_bytes = 0;
    for (source, verified) in selected_sources.iter().zip(verified) {
        let capture = &input.sources[source];
        restrictions = join(&restrictions, &verified.restrictions)?;
        let causal = causal_time(ledger, &capture.input, &verified, anchor, at, &mut ready, &mut refs)?;
        let available = availability(supported(capture.spec.available_to_decider, at)?, causal)?;
        pins.insert(*source, pin(&capture.input, &capture.spec.vintage, supported(capture.spec.publication, at)?,
            available, format!("captured-source:{}", source.to_hex()))?);
        bytes.insert(*source, raw(cas, &capture.input, &mut total_bytes)?);
        sources.push(NoticeSourceEvidence { spec: capture.spec.clone(),
            capture: RetainedFilingSource { raw: capture.input.raw.clone(), committed: capture.input.committed },
            endpoint: verified.metadata.endpoint, source_key: verified.source_key, evidence_refs: verified.refs });
    }
    if refs.len() > MAX_REFS { return Err(NoticeInputError::Invalid("notice evidence reference bound")); }
    for reference in &refs {
        if !reference_at_cut(ledger, *reference, anchor, at, &mut ready) { return Err(lookahead()); }
    }
    if !permitted(scope, &restrictions, context) { return Ok(Projected::NotFound); }
    let (reconstruction, terms) = super::terms::build(input, version, first, &legal_cut, &source_cut,
        mapping_pin, &pins, &bytes)?;
    let mut admission = input.spec.admission.clone(); admission.restrictions = restrictions.clone();
    let mut bindings = BTreeMap::new();
    for pin in reconstruction.material_sources() {
        let retained = if pin.spec().source_sha256 == *input.mapping.raw.source_sha256.as_bytes()
            && pin.spec().receipt_digest == input.mapping.committed.digest
        {
            &input.mapping
        } else {
            &input.sources.get(&SourceSha256::parse_hex(&Digest::from_bytes(pin.spec().source_sha256).to_hex())?)
                .ok_or_else(invalid)?.input
        };
        bindings.insert(pin.fingerprint(), NoticeSourceAdmission { source_fingerprint: pin.fingerprint(),
            admission: FilingAdmission { sequence: retained.committed.seq, ordinal: 0,
                available_to_decider: pin.spec().available_to_decider, witness: retained.committed.digest,
                restrictions: retained.restrictions.clone() } });
    }
    let source_spec = NoticeSourceSpec { reconstruction: reconstruction.clone(), selection: legal.selection.clone(),
        extraction: NoticeExtractionBinding { reconstruction_fingerprint: reconstruction.fingerprint(),
            selection_fingerprint: legal.selection.fingerprint(), expected_status_witness: witness.receipt,
            published_text_sha256: text_sha256, admission: admission.clone() },
        sources: bindings.into_values().collect(), sender: input.sender_taint.clone() };
    let assessed = match assess_notice_at(&source_spec, &cut, context)? {
        Projected::Visible(value) => value?, _ => return Ok(Projected::NotFound),
    };
    let view = match assessed.project(context)? {
        Projected::Visible(value) => value?, _ => return Ok(Projected::NotFound),
    };
    Ok(Projected::Visible(ResolvedNotice { cut, legal_cut, source_cut, selection: legal.selection.clone(),
        view, reconstruction, admission, legal, mapping_capture: input.mapping_capture(), sources, terms,
        restrictions, evidence_refs: refs.into_iter().collect(), input_anchor_digest: anchor.digest() }))
}
