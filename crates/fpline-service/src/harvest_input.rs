//! Reusable exact-byte handoff from governed captures to durable consumers.
//! Retained acquisition and material-permission evidence never replaces the
//! current recipient's disclosure grant or qualifies a publication witness.
use super::*;
use fpline_claim::{Restriction, SourceRestrictions};
use fpline_ledger::Anchor;

const MAX_MATERIAL_AUDIT_BYTES: usize = 1024 * 1024;
const MAX_INPUT_RIGHTS: usize = 4096;

/// Encoded by the consuming authority as part of its own immutable admission.
/// Construct fresh inputs only through retain_source_input; decoding restores
/// audit data, which project_source_inputs must verify before use.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct RetainedSourceInput {
    pub raw: RawHandle,
    pub committed: ContextRef,
    pub world: WorldId,
    pub restrictions: SourceRestrictions,
    pub material: Option<Vec<u8>>,
}

pub(crate) struct VerifiedSourceInput {
    pub source_key: String,
    pub metadata: RawMetadata,
    pub restrictions: SourceRestrictions,
    /// Includes the original dispatch, successful completion, and any exact
    /// material-permission policy cut. Keep all of them in the consumer's refs.
    pub refs: Vec<ContextRef>,
}

pub(crate) fn retain_source_input(capture: &CapturedBytes) -> Result<RetainedSourceInput, CaptureError> {
    let receipt = capture.receipt();
    let raw = receipt.raw.clone().ok_or(CaptureError::Integrity("captured input has no raw identity"))?;
    if receipt.disposition != CaptureDisposition::Response(ResponseDisposition::Candidate)
        || receipt.committed.context != ContextId::CellSrc
        || capture.admission().sequence != receipt.committed.seq
        || capture.admission().witness != receipt.committed.digest
        || raw.source_sha256 != capture.metadata().source_sha256
        || raw.request_id != capture.metadata().request_id
    { return Err(CaptureError::Integrity("captured input does not name its original accepted response")); }
    let material = material_binding_bytes(capture)?;
    if material.as_ref().is_some_and(|bytes| bytes.len() > MAX_MATERIAL_AUDIT_BYTES) {
        return Err(CaptureError::Invalid("material permission audit exceeds its bound"));
    }
    Ok(RetainedSourceInput { raw, committed: receipt.committed, world: capture.scope().world.clone(),
        restrictions: capture.admission().restrictions.clone(), material })
}

/// An audit coordinate only. Call after current guards and verify the complete
/// input normally; this timestamp alone is neither permission nor publication.
/// Durable consumers must not record their admission before this check occurred.
pub(crate) fn source_input_checked_at(input: &RetainedSourceInput) -> Result<Option<Instant>, CaptureError> {
    input.material.as_ref().map(|bytes| codec::decode_material(bytes)
        .map(|(_, _, checked_at, _)| checked_at)).transpose()
}

/// A reference must be both in the selected prefix and operationally available.
/// The caller owns a fresh availability cache for this ledger and time.
pub(crate) fn reference_at_cut(
    ledger: &LedgerStore, reference: ContextRef, anchor: &Anchor, at: Instant,
    ready: &mut BTreeMap<ContextRef, bool>,
) -> bool {
    reference.seq <= anchor.contexts.get(&reference.context).map_or(0, |head| head.seq)
        && crate::filing_store::operationally_available(ledger, reference, at, ready)
}

/// Caller has completed current guards. Neither late commitment nor late
/// material approval may leak into a historical calculation.
pub(crate) fn source_at_cut(
    ledger: &LedgerStore, source: &RetainedSourceInput, anchor: &Anchor, at: Instant,
    ready: &mut BTreeMap<ContextRef, bool>,
) -> Result<bool, CaptureError> {
    if !reference_at_cut(ledger, source.committed, anchor, at, ready) { return Ok(false); }
    if let Some(audit) = &source.material {
        let reference = material_binding_reference(audit)?;
        if !reference_at_cut(ledger, reference, anchor, at, ready)
            || source_input_checked_at(source)?.is_some_and(|checked_at| checked_at > at)
        { return Ok(false); }
    }
    Ok(true)
}

/// Metadata-only current guard for all effective handoffs and their original
/// capture admissions. This opens no CAS object and grants no identity assurance.
/// Batch owners must finish this pass for every group before verifying any input.
pub(crate) fn guard_source_inputs(
    ledger: &LedgerStore, inputs: &[&RetainedSourceInput], context: &ViewContext<'_>,
) -> Result<Projected<()>, CaptureError> {
    if inputs.is_empty() || inputs.len() > 16 { return Ok(Projected::NotFound); }
    for input in inputs {
        if input.material.as_ref().is_some_and(|bytes| bytes.len() > MAX_MATERIAL_AUDIT_BYTES)
            || !matches!(guard(Some(GuardedOutput {
                world: &input.world, label: &input.restrictions.label, rights: &input.restrictions.rights,
                existence: &Existence::ContentOnly, digest: input.raw.content_digest,
            }), context, || ()), Ok(Projected::Visible(()))) {
            return Ok(Projected::NotFound);
        }
    }
    let originals: Vec<_> = inputs.iter().map(|input| (&input.raw, input.committed)).collect();
    guard_captured_sources(ledger, &originals, context)
}

/// Guard ALL retained inputs and their actual original admissions before any
/// raw, material-policy, or auxiliary CAS verification. Hidden, unknown, and
/// rights-denied inputs have the same outward result. An authorized prospective
/// capture without permission bound to its actual SHA must first use read_material.
pub(crate) fn project_source_inputs(
    ledger: &LedgerStore, cas: &CasStore, inputs: &[&RetainedSourceInput], context: &ViewContext<'_>,
) -> Result<Projected<Vec<VerifiedSourceInput>>, CaptureError> {
    if !matches!(guard_source_inputs(ledger, inputs, context)?, Projected::Visible(())) {
        return Ok(Projected::NotFound);
    }
    let verified = inputs.iter().map(|input|
        verify_captured_source(ledger, cas, &input.raw, input.committed))
        .collect::<Result<Vec<_>, _>>()?;
    let mut result = Vec::with_capacity(inputs.len());
    for (input, original) in inputs.iter().zip(verified) {
        if input.world != original.world {
            return Err(CaptureError::Integrity("retained source world differs from its governed capture"));
        }
        let mut restrictions = SourceRestrictions { label: original.label, rights: original.rights };
        let mut refs = original.refs;
        if let Some(audit) = &input.material {
            let evidence = verify_capture_evidence(ledger, cas, &input.raw)?;
            if evidence.scope().world != input.world || evidence.admission().sequence != input.committed.seq
                || evidence.admission().witness != input.committed.digest {
                return Err(CaptureError::Integrity("material audit names a different original source admission"));
            }
            let material = verify_material_binding(ledger, cas, &evidence, audit, &input.raw, context.viewer.at())?;
            restrictions.label = restrictions.label.join(&material.label)?;
            restrictions.rights = restrictions.rights.join(&material.rights)?;
            refs.push(material_binding_reference(audit)?);
        }
        if restrictions != input.restrictions {
            return Err(CaptureError::Integrity("retained material restrictions differ from their exact source evidence"));
        }
        if !restrictions.rights.sources().iter().any(|right|
            right.source.as_bytes() == input.raw.source_sha256.as_bytes()) {
            return Err(CaptureError::Invalid("actual captured SHA requires an exact material permission handoff"));
        }
        refs.sort(); refs.dedup();
        result.push(VerifiedSourceInput { source_key: original.source_key, metadata: original.metadata,
            restrictions, refs });
    }
    Ok(Projected::Visible(result))
}

fn invalid() -> CaptureError { CaptureError::Integrity("invalid canonical retained source input") }
fn object<const N: usize>(fields: [(&str, JsonValue); N]) -> JsonValue {
    JsonValue::Object(fields.into_iter().map(|(key, value)| (key.into(), value)).collect())
}
fn text(value: impl ToString) -> JsonValue { JsonValue::string(value.to_string()) }
fn field<'a>(value: &'a JsonValue, key: &str) -> Result<&'a JsonValue, CaptureError> {
    value.get(key).ok_or_else(invalid)
}
fn string(value: &JsonValue) -> Result<&str, CaptureError> {
    value.as_str().filter(|text| text.len() <= 8192).ok_or_else(invalid)
}
fn digest(value: &JsonValue) -> Result<Digest, CaptureError> {
    Digest::parse_hex(string(value)?).map_err(|_| invalid())
}
fn array(value: &JsonValue) -> Result<&[JsonValue], CaptureError> {
    match value { JsonValue::Array(items) if items.len() <= MAX_INPUT_RIGHTS => Ok(items), _ => Err(invalid()) }
}
fn label_json(label: &Label) -> JsonValue {
    JsonValue::Array(label.restrictions().iter().map(|restriction| {
        let (kind, scope) = match restriction {
            Restriction::Internal => ("internal", None), Restriction::NonPublicTf => ("non_public_tf", None),
            Restriction::Ssi => ("ssi", None), Restriction::ShipperConfidential(scope) => ("shipper", Some(scope)),
            Restriction::OperatorConfidential(scope) => ("operator", Some(scope)), Restriction::Ceii(scope) => ("ceii", Some(scope)),
            Restriction::Restricted(scope) => ("restricted", Some(scope)),
        };
        object([("kind", text(kind)), ("scope", scope.map_or(JsonValue::Null, |scope| text(scope.as_str())))])
    }).collect())
}
fn read_label(value: &JsonValue) -> Result<Label, CaptureError> {
    Label::new(array(value)?.iter().map(|row| {
        let scope = match field(row, "scope")? {
            JsonValue::Null => None,
            value => Some(ScopeId::parse(string(value)?).map_err(|_| invalid())?),
        };
        Ok(match (string(field(row, "kind")?)?, scope) {
            ("internal", None) => Restriction::Internal, ("non_public_tf", None) => Restriction::NonPublicTf,
            ("ssi", None) => Restriction::Ssi, ("shipper", Some(scope)) => Restriction::ShipperConfidential(scope),
            ("operator", Some(scope)) => Restriction::OperatorConfidential(scope),
            ("ceii", Some(scope)) => Restriction::Ceii(scope), ("restricted", Some(scope)) => Restriction::Restricted(scope),
            _ => return Err(invalid()),
        })
    }).collect::<Result<Vec<_>, CaptureError>>()?).map_err(Into::into)
}

pub(crate) fn encode_source_input(input: &RetainedSourceInput) -> Result<JsonValue, CaptureError> {
    if input.restrictions.rights.sources().len() > MAX_INPUT_RIGHTS { return Err(invalid()); }
    let material = match &input.material {
        None => JsonValue::Null,
        Some(bytes) if bytes.len() <= MAX_MATERIAL_AUDIT_BYTES =>
            text(std::str::from_utf8(bytes).map_err(|_| invalid())?),
        Some(_) => return Err(invalid()),
    };
    let rights = JsonValue::Array(input.restrictions.rights.sources().iter()
        .map(|right| object([("source", text(right.source)), ("terms", text(right.terms))])).collect());
    Ok(object([
        ("world", text(&input.world)), ("request", text(input.raw.request_id)),
        ("sha256", text(input.raw.source_sha256.to_hex())), ("root", text(input.raw.cas_root)),
        ("content", text(input.raw.content_digest)),
        ("committed", object([("context", text(input.committed.context.as_str())),
            ("seq", JsonValue::Number(input.committed.seq.to_string())), ("digest", text(input.committed.digest))])),
        ("restrictions", object([("label", label_json(&input.restrictions.label)), ("rights", rights)])),
        ("material", material),
    ]))
}

pub(crate) fn decode_source_input(value: &JsonValue) -> Result<RetainedSourceInput, CaptureError> {
    let reference = field(value, "committed")?;
    let context = ContextId::parse(string(field(reference, "context")?)?).ok_or_else(invalid)?;
    let seq = match field(reference, "seq")? {
        JsonValue::Number(number) => {
            let seq: u64 = number.parse().map_err(|_| invalid())?;
            if seq == 0 || seq.to_string() != *number { return Err(invalid()); } seq
        }
        _ => return Err(invalid()),
    };
    if context != ContextId::CellSrc { return Err(invalid()); }
    let restrictions = field(value, "restrictions")?;
    let rights = array(field(restrictions, "rights")?)?.iter().map(|row|
        Ok(SourceRights { source: digest(field(row, "source")?)?, terms: digest(field(row, "terms")?)? }))
        .collect::<Result<Vec<_>, CaptureError>>()?;
    // The constructor sorts/deduplicates. Exact round-trip below refuses an
    // alternate spelling, reordered labels/rights, duplicate rows or extra keys.
    let material = match field(value, "material")? {
        JsonValue::Null => None,
        JsonValue::String(text) if text.len() <= MAX_MATERIAL_AUDIT_BYTES => Some(text.as_bytes().to_vec()),
        _ => return Err(invalid()),
    };
    let input = RetainedSourceInput {
        raw: RawHandle { request_id: digest(field(value, "request")?)?,
            source_sha256: SourceSha256::parse_hex(string(field(value, "sha256")?)?).map_err(|_| invalid())?,
            cas_root: digest(field(value, "root")?)?, content_digest: digest(field(value, "content")?)? },
        committed: ContextRef { context, seq, digest: digest(field(reference, "digest")?)? },
        world: WorldId::parse(string(field(value, "world")?)?).map_err(|_| invalid())?,
        restrictions: SourceRestrictions { label: read_label(field(restrictions, "label")?)?,
            rights: RightsManifest::new(rights)? },
        material,
    };
    if encode_source_input(&input)? != *value { return Err(invalid()); }
    Ok(input)
}

