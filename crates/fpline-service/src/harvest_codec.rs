//! Bounded canonical capture records. The retained admission is audit evidence;
//! decoding it cannot construct a SourcePolicy, SourceRequest or permission.

use super::*;
use fpline_claim::Restriction;
use fpline_envelope::json;
use fpline_harvest::response::ContentRejection;
use fpline_time::TimeInterval;

const SCHEMA: &str = "fpline.harvest-store/1";
const MAX_ROWS: usize = 4096;
fn bad() -> CaptureError { CaptureError::Integrity("invalid or noncanonical harvest storage record") }
fn object<const N: usize>(fields: [(&str, JsonValue); N]) -> JsonValue {
    JsonValue::Object(fields.into_iter().map(|(key, value)| (key.into(), value)).collect())
}
fn string(value: impl ToString) -> JsonValue { JsonValue::string(value.to_string()) }
fn number(value: impl ToString) -> JsonValue { JsonValue::Number(value.to_string()) }
fn optional<'a, T>(value: Option<&'a T>, encode: impl FnOnce(&'a T) -> JsonValue) -> JsonValue { value.map_or(JsonValue::Null, encode) }
fn optional_text(value: Option<&str>) -> JsonValue { value.map_or(JsonValue::Null, string) }
fn get<'a>(value: &'a JsonValue, key: &str) -> Result<&'a JsonValue, CaptureError> { value.get(key).ok_or_else(bad) }
fn text(value: &JsonValue) -> Result<&str, CaptureError> {
    value.as_str().filter(|v| v.len() <= 8192).ok_or_else(bad)
}
fn field<'a>(value: &'a JsonValue, key: &str) -> Result<&'a str, CaptureError> { text(get(value, key)?) }
fn unsigned(value: &JsonValue) -> Result<u64, CaptureError> {
    match value { JsonValue::Number(s) => { let n: u64 = s.parse().map_err(|_| bad())?; if n.to_string() != *s { return Err(bad()); } Ok(n) }, _ => Err(bad()) }
}
fn uint(value: &JsonValue, key: &str) -> Result<u64, CaptureError> { unsigned(get(value, key)?) }
fn timestamp(value: &JsonValue) -> Result<Instant, CaptureError> {
    match value { JsonValue::Number(s) => { let n: i64 = s.parse().map_err(|_| bad())?; if n.to_string() != *s { return Err(bad()); } Ok(Instant::from_unix_seconds(n)) }, _ => Err(bad()) }
}
fn at(value: Instant) -> JsonValue { number(value.unix_seconds()) }
fn digest(value: &JsonValue) -> Result<Digest, CaptureError> { Digest::parse_hex(text(value)?).map_err(|_| bad()) }
fn dig(value: &JsonValue, key: &str) -> Result<Digest, CaptureError> { digest(get(value, key)?) }
fn id(value: &JsonValue) -> Result<ScopeId, CaptureError> { ScopeId::parse(text(value)?).map_err(|_| bad()) }
fn world(value: &JsonValue) -> Result<WorldId, CaptureError> { WorldId::parse(text(value)?).map_err(|_| bad()) }
fn array(value: &JsonValue) -> Result<&[JsonValue], CaptureError> {
    match value { JsonValue::Array(values) if values.len() <= MAX_ROWS => Ok(values), _ => Err(bad()) }
}
fn maybe<T>(value: &JsonValue, decode: impl FnOnce(&JsonValue) -> Result<T, CaptureError>) -> Result<Option<T>, CaptureError> {
    if value == &JsonValue::Null { Ok(None) } else { decode(value).map(Some) }
}
fn boolean(value: &JsonValue) -> Result<bool, CaptureError> { match value { JsonValue::Bool(v) => Ok(*v), _ => Err(bad()) } }
fn strings(values: impl IntoIterator<Item = String>) -> JsonValue { JsonValue::Array(values.into_iter().map(string).collect()) }
fn source(value: SourceRights) -> JsonValue { object([("source", string(value.source)), ("terms", string(value.terms))]) }
fn read_source(value: &JsonValue) -> Result<SourceRights, CaptureError> {
    let result = SourceRights { source: dig(value, "source")?, terms: dig(value, "terms")? };
    if source(result) != *value { return Err(bad()); } Ok(result)
}
fn rights(value: &RightsManifest) -> JsonValue { JsonValue::Array(value.sources().iter().copied().map(source).collect()) }
fn read_rights(value: &JsonValue) -> Result<RightsManifest, CaptureError> {
    let result = RightsManifest::new(array(value)?.iter().map(read_source).collect::<Result<Vec<_>, _>>()?)?;
    if rights(&result) != *value { return Err(bad()); } Ok(result)
}
fn label(value: &Label) -> JsonValue {
    JsonValue::Array(value.restrictions().iter().map(|r| {
        let (kind, scope) = match r {
            Restriction::Internal => ("internal", None), Restriction::ShipperConfidential(id) => ("shipper", Some(id)),
            Restriction::NonPublicTf => ("non_public_tf", None), Restriction::OperatorConfidential(id) => ("operator", Some(id)),
            Restriction::Ceii(id) => ("ceii", Some(id)), Restriction::Ssi => ("ssi", None), Restriction::Restricted(id) => ("restricted", Some(id)),
        };
        object([("kind", string(kind)), ("scope", optional(scope, |id| string(id.as_str())))])
    }).collect())
}
fn read_label(value: &JsonValue) -> Result<Label, CaptureError> {
    let result = Label::new(array(value)?.iter().map(|v| {
        let scope = maybe(get(v, "scope")?, id)?;
        Ok(match (field(v, "kind")?, scope) {
            ("internal", None) => Restriction::Internal, ("non_public_tf", None) => Restriction::NonPublicTf,
            ("ssi", None) => Restriction::Ssi, ("shipper", Some(id)) => Restriction::ShipperConfidential(id),
            ("operator", Some(id)) => Restriction::OperatorConfidential(id), ("ceii", Some(id)) => Restriction::Ceii(id),
            ("restricted", Some(id)) => Restriction::Restricted(id), _ => return Err(bad()),
        })
    }).collect::<Result<Vec<_>, CaptureError>>()?)?;
    if label(&result) != *value { return Err(bad()); } Ok(result)
}
fn binding(value: &SourceBinding) -> JsonValue {
    object([("key", string(&value.key)), ("artifact", string(&value.artifact)), ("rights", source(value.rights))])
}
fn read_binding(value: &JsonValue) -> Result<SourceBinding, CaptureError> {
    let result = SourceBinding { key: field(value, "key")?.into(), artifact: field(value, "artifact")?.into(), rights: read_source(get(value, "rights")?)? };
    if binding(&result) != *value { return Err(bad()); } Ok(result)
}

pub(super) fn admission_evidence(view: &AdmissionView) -> JsonValue {
    let data = &view.data;
    object([
        ("fingerprint", string(view.fingerprint)), ("catalog_epoch", number(data.catalog.epoch)), ("catalog", string(data.catalog.digest)),
        ("source_epoch", number(data.source_policy.epoch)), ("source_policy", string(data.source_policy.digest)),
        ("disclosure_epoch", number(data.disclosure_epoch)), ("disclosure_policy", string(data.disclosure_policy)),
        ("disclosure_use", string(data.disclosure_use)), ("request", string(data.request)), ("checked_at", at(data.checked_at)),
        ("world", string(&data.world)), ("source", string(&data.source_key)), ("endpoint", string(&data.endpoint)),
        ("operation", number(data.operation as u8)), ("rights", rights(&data.rights)), ("label", label(&data.label)),
        ("sources", JsonValue::Array(data.sources.iter().map(|s| object([
            ("catalog_epoch", number(s.catalog().epoch)), ("catalog", string(s.catalog().digest)),
            ("binding", binding(&SourceBinding { key: s.source_key().into(), artifact: s.artifact_scope().into(), rights: s.rights() })),
        ])).collect())),
        ("owner_decisions", strings(data.owner_decisions.iter().map(|id| id.as_str().to_owned()))),
        ("attributions", strings(data.attributions.clone())),
        ("permissions", JsonValue::Array(data.permissions.iter().map(|p| object([
            ("source", source(p.source)), ("permission", string(p.permission.as_str())), ("evidence", string(p.permission_evidence)),
            ("reference", string(&p.permission_ref)), ("registry_grant", number(p.registry_grant)),
            ("registry_conditions", JsonValue::Object(p.registry_conditions.iter().map(|(k, v)| (k.as_str().into(), string(v))).collect())),
            ("satisfied_conditions", JsonValue::Object(p.satisfied_conditions.iter().map(|(k, v)| (k.as_str().into(), string(v))).collect())),
            ("output_licence", optional(p.output_licence.as_ref(), |id| string(id.as_str()))),
        ])).collect())),
    ])
}
fn admission(value: &AdmissionRecord) -> JsonValue {
    object([("fingerprint", string(value.fingerprint)), ("request", string(value.request)), ("world", string(&value.world)),
        ("source", string(&value.source)), ("endpoint", string(&value.endpoint)), ("rights", rights(&value.rights)),
        ("label", label(&value.label)), ("sources", JsonValue::Array(value.sources.iter().map(binding).collect())),
        ("evidence", value.evidence.clone())])
}
fn read_admission(value: &JsonValue) -> Result<AdmissionRecord, CaptureError> {
    let result = AdmissionRecord { fingerprint: dig(value, "fingerprint")?, request: dig(value, "request")?,
        world: world(get(value, "world")?)?, source: field(value, "source")?.into(), endpoint: field(value, "endpoint")?.into(),
        rights: read_rights(get(value, "rights")?)?, label: read_label(get(value, "label")?)?,
        sources: array(get(value, "sources")?)?.iter().map(read_binding).collect::<Result<_, _>>()?, evidence: get(value, "evidence")?.clone() };
    let evidence = &result.evidence;
    if dig(evidence, "fingerprint")? != result.fingerprint || dig(evidence, "request")? != result.request
        || world(get(evidence, "world")?)? != result.world || field(evidence, "source")? != result.source
        || field(evidence, "endpoint")? != result.endpoint || read_rights(get(evidence, "rights")?)? != result.rights
        || !result.label.contains_all(&read_label(get(evidence, "label")?)?)
        || array(get(evidence, "sources")?)?.iter().map(|source| read_binding(get(source, "binding")?)).collect::<Result<Vec<_>, CaptureError>>()? != result.sources
        || RightsManifest::new(result.sources.iter().map(|s| s.rights))? != result.rights
        || admission(&result) != *value
    { return Err(bad()); }
    validate_evidence(evidence)?;
    Ok(result)
}
fn validate_evidence(value: &JsonValue) -> Result<(), CaptureError> {
    // Preserve the complete actual permission references and conditions, while
    // refusing unbounded/malformed audit records. They are never read as grants.
    for key in ["catalog_epoch", "source_epoch", "disclosure_epoch", "operation"] { uint(value, key)?; }
    for key in ["catalog", "source_policy", "disclosure_policy", "disclosure_use"] { dig(value, key)?; }
    timestamp(get(value, "checked_at")?)?;
    for key in ["owner_decisions", "attributions"] { for item in array(get(value, key)?)? { text(item)?; } }
    for item in array(get(value, "sources")?)? { uint(item, "catalog_epoch")?; dig(item, "catalog")?; }
    for item in array(get(value, "permissions")?)? {
        read_source(get(item, "source")?)?; id(get(item, "permission")?)?; dig(item, "evidence")?;
        field(item, "reference")?; uint(item, "registry_grant")?;
        maybe(get(item, "output_licence")?, id)?;
        for key in ["registry_conditions", "satisfied_conditions"] {
            let JsonValue::Object(conditions) = get(item, key)? else { return Err(bad()); };
            if conditions.len() > MAX_ROWS { return Err(bad()); }
            for (name, value) in conditions { ScopeId::parse(name).map_err(|_| bad())?;
                if key == "satisfied_conditions" { digest(value)?; } else { text(value)?; }
            }
        }
    }
    Ok(())
}

pub(super) fn encode_material(view: &AdmissionView, policy_cut: ContextRef) -> Result<Vec<u8>, CaptureError> {
    let record = AdmissionRecord::new(view, view.data.label.clone());
    material_bytes(&record, policy_cut)
}
fn material_bytes(record: &AdmissionRecord, policy_cut: ContextRef) -> Result<Vec<u8>, CaptureError> {
    json::encode(&object([
        ("schema", string("fpline.harvest.material-binding/1")),
        ("policy_cut", object([("context", string(policy_cut.context.as_str())),
            ("seq", number(policy_cut.seq)), ("digest", string(policy_cut.digest))])),
        ("record", admission(record)),
    ])).map_err(|_| bad())
}
pub(super) fn decode_material(bytes: &[u8]) -> Result<(AdmissionRecord, PolicyPins, Instant, ContextRef), CaptureError> {
    let value = json::parse(bytes).map_err(|_| bad())?;
    if field(&value, "schema")? != "fpline.harvest.material-binding/1" { return Err(bad()); }
    let cut = get(&value, "policy_cut")?;
    if field(cut, "context")? != ContextId::CellSrc.as_str() { return Err(bad()); }
    let policy_cut = ContextRef { context: ContextId::CellSrc, seq: uint(cut, "seq")?, digest: dig(cut, "digest")? };
    let record = read_admission(get(&value, "record")?)?;
    let evidence = &record.evidence;
    if uint(evidence, "operation")? != SourceOperation::ReplayOpen as u64 { return Err(bad()); }
    let policy = PolicyPins { catalog_epoch: uint(evidence, "catalog_epoch")?, catalog: dig(evidence, "catalog")?,
        source_epoch: uint(evidence, "source_epoch")?, source: dig(evidence, "source_policy")?,
        disclosure_epoch: uint(evidence, "disclosure_epoch")?, disclosure: dig(evidence, "disclosure_policy")? };
    let checked_at = timestamp(get(evidence, "checked_at")?)?;
    for source in array(get(evidence, "sources")?)? {
        if uint(source, "catalog_epoch")? != policy.catalog_epoch || dig(source, "catalog")? != policy.catalog {
            return Err(bad());
        }
    }
    let mut permissions = std::collections::BTreeSet::new();
    for permission in array(get(evidence, "permissions")?)? {
        if !permissions.insert(read_source(get(permission, "source")?)?) { return Err(bad()); }
        let JsonValue::Object(required) = get(permission, "registry_conditions")? else { return Err(bad()); };
        let JsonValue::Object(satisfied) = get(permission, "satisfied_conditions")? else { return Err(bad()); };
        if !required.keys().all(|key| satisfied.contains_key(key)) { return Err(bad()); }
    }
    if permissions != *record.rights.sources() || material_bytes(&record, policy_cut)? != bytes { return Err(bad()); }
    Ok((record, policy, checked_at, policy_cut))
}
pub(super) fn admission_matches_event(admission: &AdmissionRecord, event: &Event) -> bool {
    let value = &admission.evidence;
    uint(value, "catalog_epoch").ok() == Some(event.policy.catalog_epoch)
        && dig(value, "catalog").ok() == Some(event.policy.catalog)
        && uint(value, "source_epoch").ok() == Some(event.policy.source_epoch)
        && dig(value, "source_policy").ok() == Some(event.policy.source)
        && uint(value, "disclosure_epoch").ok() == Some(event.policy.disclosure_epoch)
        && dig(value, "disclosure_policy").ok() == Some(event.policy.disclosure)
        && get(value, "checked_at").and_then(timestamp).ok() == Some(event.at)
        && uint(value, "operation").ok() == Some(SourceOperation::Acquire as u64)
}
fn checkpoint(value: &Checkpoint) -> JsonValue { object([("root", string(value.root)), ("digest", string(value.digest))]) }
fn read_checkpoint(value: &JsonValue) -> Result<Checkpoint, CaptureError> { Ok(Checkpoint { root: dig(value, "root")?, digest: dig(value, "digest")? }) }
fn pins(value: &PolicyPins) -> JsonValue {
    object([("catalog_epoch", number(value.catalog_epoch)), ("catalog", string(value.catalog)), ("source_epoch", number(value.source_epoch)),
        ("source", string(value.source)), ("disclosure_epoch", number(value.disclosure_epoch)), ("disclosure", string(value.disclosure))])
}
fn read_pins(value: &JsonValue) -> Result<PolicyPins, CaptureError> {
    Ok(PolicyPins { catalog_epoch: uint(value, "catalog_epoch")?, catalog: dig(value, "catalog")?, source_epoch: uint(value, "source_epoch")?,
        source: dig(value, "source")?, disclosure_epoch: uint(value, "disclosure_epoch")?, disclosure: dig(value, "disclosure")? })
}
fn day(value: &PipelineDay) -> JsonValue {
    object([("pipeline", string(&value.pipeline)), ("calendar", string(value.calendar)), ("start", at(value.interval.start())), ("end", at(value.interval.end()))])
}
fn read_day(value: &JsonValue) -> Result<PipelineDay, CaptureError> {
    Ok(PipelineDay { pipeline: field(value, "pipeline")?.into(), calendar: dig(value, "calendar")?,
        interval: TimeInterval::new(timestamp(get(value, "start")?)?, timestamp(get(value, "end")?)?).map_err(|_| bad())? })
}
fn action(value: AcquisitionAction) -> &'static str { match value {
    AcquisitionAction::Fetch => "fetch", AcquisitionAction::Retry => "retry", AcquisitionAction::Redirect => "redirect",
    AcquisitionAction::Probe => "probe", AcquisitionAction::Bootstrap => "bootstrap", AcquisitionAction::LinkCheck => "link_check",
    AcquisitionAction::ManualRegister => "manual_register",
} }
fn read_action(value: &JsonValue) -> Result<AcquisitionAction, CaptureError> { Ok(match text(value)? {
    "fetch" => AcquisitionAction::Fetch, "retry" => AcquisitionAction::Retry, "redirect" => AcquisitionAction::Redirect,
    "probe" => AcquisitionAction::Probe, "bootstrap" => AcquisitionAction::Bootstrap, "link_check" => AcquisitionAction::LinkCheck,
    "manual_register" => AcquisitionAction::ManualRegister, _ => return Err(bad()),
}) }
fn dispatch(value: &DispatchRecord) -> JsonValue {
    object([("request_id", string(value.request_id)), ("plan", string(value.plan)), ("key", string(&value.key)), ("slot", number(value.slot)),
        ("attempt", number(value.attempt)), ("scheduled_at", at(value.scheduled_at)), ("action", string(action(value.action))),
        ("pipeline_day", optional(value.pipeline_day.as_ref(), day)), ("validator_scope", string(value.validator_scope)),
        ("predecessor", optional(value.predecessor.as_ref(), string)), ("admission", admission(&value.admission))])
}
fn read_dispatch(value: &JsonValue) -> Result<DispatchRecord, CaptureError> {
    Ok(DispatchRecord { request_id: dig(value, "request_id")?, plan: dig(value, "plan")?, key: field(value, "key")?.into(),
        slot: uint(value, "slot")?, attempt: u32::try_from(uint(value, "attempt")?).map_err(|_| bad())?,
        scheduled_at: timestamp(get(value, "scheduled_at")?)?, action: read_action(get(value, "action")?)?,
        pipeline_day: maybe(get(value, "pipeline_day")?, read_day)?, validator_scope: dig(value, "validator_scope")?,
        predecessor: maybe(get(value, "predecessor")?, digest)?, admission: read_admission(get(value, "admission")?)? })
}
fn metadata(value: &RawMetadata) -> JsonValue {
    object([("source_sha256", string(value.source_sha256.to_hex())), ("method", string(&value.request_method)),
        ("body_sha256", string(value.request_body_sha256.to_hex())), ("size", number(value.size)), ("media_type", string(&value.media_type)),
        ("endpoint", string(&value.endpoint)), ("status", number(value.status)), ("etag", optional_text(value.etag.as_deref())),
        ("last_modified", optional_text(value.last_modified.as_deref())), ("retrieved_at", at(value.retrieved_at)),
        ("request_id", string(value.request_id)), ("plan", string(value.plan)), ("label", label(&value.label))])
}
fn read_metadata(value: &JsonValue) -> Result<RawMetadata, CaptureError> {
    Ok(RawMetadata { source_sha256: SourceSha256::parse_hex(field(value, "source_sha256")?).map_err(|_| bad())?,
        request_method: field(value, "method")?.into(), request_body_sha256: SourceSha256::parse_hex(field(value, "body_sha256")?).map_err(|_| bad())?,
        size: uint(value, "size")?, media_type: field(value, "media_type")?.into(), endpoint: field(value, "endpoint")?.into(),
        status: u16::try_from(uint(value, "status")?).map_err(|_| bad())?, etag: maybe(get(value, "etag")?, |v| text(v).map(str::to_owned))?,
        last_modified: maybe(get(value, "last_modified")?, |v| text(v).map(str::to_owned))?, retrieved_at: timestamp(get(value, "retrieved_at")?)?,
        request_id: dig(value, "request_id")?, plan: dig(value, "plan")?, label: read_label(get(value, "label")?)? })
}
fn raw(value: &RawRecord) -> JsonValue {
    object([("request_id", string(value.handle.request_id)), ("source_sha256", string(value.handle.source_sha256.to_hex())),
        ("cas_root", string(value.handle.cas_root)), ("content_digest", string(value.handle.content_digest)),
        ("metadata", metadata(&value.metadata)), ("admission", admission(&value.admission))])
}
fn read_raw(value: &JsonValue) -> Result<RawRecord, CaptureError> {
    Ok(RawRecord { handle: RawHandle { request_id: dig(value, "request_id")?,
        source_sha256: SourceSha256::parse_hex(field(value, "source_sha256")?).map_err(|_| bad())?,
        cas_root: dig(value, "cas_root")?, content_digest: dig(value, "content_digest")? },
        metadata: read_metadata(get(value, "metadata")?)?, admission: read_admission(get(value, "admission")?)? })
}
fn representation(value: &RepresentationSnapshot) -> JsonValue {
    object([("binding", string(value.binding)), ("raw", metadata(&value.raw)), ("label", label(&value.label)),
        ("etag", optional_text(value.etag.as_deref())), ("last_modified", optional_text(value.last_modified.as_deref())), ("observed_at", at(value.observed_at))])
}
fn read_representation(value: &JsonValue) -> Result<RepresentationSnapshot, CaptureError> {
    Ok(RepresentationSnapshot { binding: dig(value, "binding")?, raw: read_metadata(get(value, "raw")?)?, label: read_label(get(value, "label")?)?,
        etag: maybe(get(value, "etag")?, |v| text(v).map(str::to_owned))?, last_modified: maybe(get(value, "last_modified")?, |v| text(v).map(str::to_owned))?,
        observed_at: timestamp(get(value, "observed_at")?)? })
}
fn rejection(value: ContentRejection) -> &'static str { match value {
    ContentRejection::IncompleteTransfer => "incomplete_transfer", ContentRejection::EmptyBody => "empty_body",
    ContentRejection::LengthMismatch => "length_mismatch", ContentRejection::TooLarge => "too_large", ContentRejection::InvalidHeaders => "invalid_headers",
    ContentRejection::MediaTypeMismatch => "media_type_mismatch", ContentRejection::UnsupportedFormat => "unsupported_format",
    ContentRejection::ContentEncoding => "content_encoding", ContentRejection::PartialContent => "partial_content",
    ContentRejection::UnexpectedStatus => "unexpected_status", ContentRejection::EndpointMismatch => "endpoint_mismatch",
    ContentRejection::UnexpectedNotModified => "unexpected_not_modified", ContentRejection::InvalidRedirect => "invalid_redirect",
} }
fn read_rejection(value: &JsonValue) -> Result<ContentRejection, CaptureError> { Ok(match text(value)? {
    "incomplete_transfer" => ContentRejection::IncompleteTransfer, "empty_body" => ContentRejection::EmptyBody,
    "length_mismatch" => ContentRejection::LengthMismatch, "too_large" => ContentRejection::TooLarge, "invalid_headers" => ContentRejection::InvalidHeaders,
    "media_type_mismatch" => ContentRejection::MediaTypeMismatch, "unsupported_format" => ContentRejection::UnsupportedFormat,
    "content_encoding" => ContentRejection::ContentEncoding, "partial_content" => ContentRejection::PartialContent,
    "unexpected_status" => ContentRejection::UnexpectedStatus, "endpoint_mismatch" => ContentRejection::EndpointMismatch,
    "unexpected_not_modified" => ContentRejection::UnexpectedNotModified, "invalid_redirect" => ContentRejection::InvalidRedirect, _ => return Err(bad()),
}) }
fn disposition(value: &CaptureDisposition) -> JsonValue {
    let (kind, detail) = match value {
        CaptureDisposition::Uncertain => ("uncertain", JsonValue::Null),
        CaptureDisposition::Response(ResponseDisposition::Candidate) => ("candidate", JsonValue::Null),
        CaptureDisposition::Response(ResponseDisposition::Unchanged) => ("unchanged", JsonValue::Null),
        CaptureDisposition::Response(ResponseDisposition::NotModified) => ("not_modified", JsonValue::Null),
        CaptureDisposition::Response(ResponseDisposition::Redirect { location }) => ("redirect", string(location)),
        CaptureDisposition::Response(ResponseDisposition::Rejected(reason)) => ("rejected", string(rejection(*reason))),
        CaptureDisposition::Response(ResponseDisposition::AdmissionRefused { code }) => ("admission_refused", optional(code.as_ref(), number)),
        CaptureDisposition::Response(ResponseDisposition::Withheld) => ("withheld", JsonValue::Null),
    };
    object([("kind", string(kind)), ("detail", detail)])
}
fn read_disposition(value: &JsonValue) -> Result<CaptureDisposition, CaptureError> {
    let detail = get(value, "detail")?;
    let result = match field(value, "kind")? {
        "uncertain" => CaptureDisposition::Uncertain,
        "candidate" => CaptureDisposition::Response(ResponseDisposition::Candidate),
        "unchanged" => CaptureDisposition::Response(ResponseDisposition::Unchanged),
        "not_modified" => CaptureDisposition::Response(ResponseDisposition::NotModified),
        "redirect" => CaptureDisposition::Response(ResponseDisposition::Redirect { location: text(detail)?.into() }),
        "rejected" => CaptureDisposition::Response(ResponseDisposition::Rejected(read_rejection(detail)?)),
        "admission_refused" => CaptureDisposition::Response(ResponseDisposition::AdmissionRefused { code: maybe(detail, |v| u16::try_from(unsigned(v)?).map_err(|_| bad()))? }),
        "withheld" => CaptureDisposition::Response(ResponseDisposition::Withheld), _ => return Err(bad()),
    };
    if disposition(&result) != *value { return Err(bad()); } Ok(result)
}
fn completion(value: &CompletionRecord) -> JsonValue {
    object([("request_id", string(value.request_id)), ("input", string(value.input)), ("disposition", disposition(&value.disposition)),
        ("status", optional(value.status.as_ref(), number)), ("received_bytes", number(value.received_bytes)), ("retrieved_at", at(value.retrieved_at)),
        ("transfer_complete", JsonValue::Bool(value.transfer_complete)), ("retry_after", optional_text(value.retry_after.as_deref())),
        ("observation", optional(value.observation.as_ref(), string)), ("raw", optional(value.raw.as_ref(), raw)),
        ("representation", optional(value.representation.as_ref(), representation))])
}
fn read_completion(value: &JsonValue) -> Result<CompletionRecord, CaptureError> {
    Ok(CompletionRecord { request_id: dig(value, "request_id")?, input: dig(value, "input")?, disposition: read_disposition(get(value, "disposition")?)?,
        status: maybe(get(value, "status")?, |v| u16::try_from(unsigned(v)?).map_err(|_| bad()))?, received_bytes: uint(value, "received_bytes")?,
        retrieved_at: timestamp(get(value, "retrieved_at")?)?, transfer_complete: boolean(get(value, "transfer_complete")?)?,
        retry_after: maybe(get(value, "retry_after")?, |v| text(v).map(str::to_owned))?, observation: maybe(get(value, "observation")?, digest)?,
        raw: maybe(get(value, "raw")?, read_raw)?, representation: maybe(get(value, "representation")?, read_representation)? })
}
fn reference(value: &ContextRef) -> JsonValue {
    object([("context", string(value.context.as_str())), ("seq", number(value.seq)), ("digest", string(value.digest))])
}
fn read_reference(value: &JsonValue) -> Result<ContextRef, CaptureError> {
    Ok(ContextRef { context: ContextId::parse(field(value, "context")?).ok_or_else(bad)?,
        seq: uint(value, "seq")?, digest: dig(value, "digest")? })
}
fn invocation_end(value: InvocationEnd) -> JsonValue {
    let (kind, detail) = match value {
        InvocationEnd::TransportReturned => ("transport_returned", JsonValue::Null),
        InvocationEnd::ProcessExited { code } => ("process_exited", number(code)),
        InvocationEnd::ProcessReaped { signal } => ("process_reaped", number(signal)),
    };
    object([("kind", string(kind)), ("detail", detail)])
}
fn read_invocation_end(value: &JsonValue) -> Result<InvocationEnd, CaptureError> {
    let detail = get(value, "detail")?;
    let result = match field(value, "kind")? {
        "transport_returned" if detail == &JsonValue::Null => InvocationEnd::TransportReturned,
        "process_exited" => InvocationEnd::ProcessExited { code: u8::try_from(unsigned(detail)?).map_err(|_| bad())? },
        "process_reaped" => InvocationEnd::ProcessReaped { signal: u8::try_from(unsigned(detail)?).map_err(|_| bad())? },
        _ => return Err(bad()),
    };
    if invocation_end(result) != *value { return Err(bad()); } Ok(result)
}
fn termination(value: &TerminationRecord) -> JsonValue {
    object([("request_id", string(value.request_id)), ("reserved", reference(&value.reserved)),
        ("invocation", string(value.invocation)), ("started_at", at(value.started_at)),
        ("deadline", at(value.deadline)), ("ended_at", at(value.ended_at)), ("end", invocation_end(value.end)),
        ("evidence", checkpoint(&value.evidence))])
}
fn read_termination(value: &JsonValue) -> Result<TerminationRecord, CaptureError> {
    Ok(TerminationRecord { request_id: dig(value, "request_id")?, reserved: read_reference(get(value, "reserved")?)?,
        invocation: dig(value, "invocation")?, started_at: timestamp(get(value, "started_at")?)?,
        deadline: timestamp(get(value, "deadline")?)?, ended_at: timestamp(get(value, "ended_at")?)?,
        end: read_invocation_end(get(value, "end")?)?, evidence: read_checkpoint(get(value, "evidence")?)? })
}
fn reconciliation(value: &ReconciliationRecord) -> JsonValue {
    object([("input", string(value.input)), ("termination", termination(&value.termination)),
        ("prior_observation", optional(value.prior_observation.as_ref(), reference)),
        ("admission", admission(&value.admission)), ("retry_not_before", at(value.retry_not_before))])
}
fn read_reconciliation(value: &JsonValue) -> Result<ReconciliationRecord, CaptureError> {
    Ok(ReconciliationRecord { input: dig(value, "input")?, termination: read_termination(get(value, "termination")?)?,
        prior_observation: maybe(get(value, "prior_observation")?, read_reference)?,
        admission: read_admission(get(value, "admission")?)?, retry_not_before: timestamp(get(value, "retry_not_before")?)? })
}
fn event(value: &Event) -> JsonValue {
    let (kind, record) = match &value.kind { EventKind::Dispatch(d) => ("dispatch", dispatch(d)),
        EventKind::Complete(c) => ("complete", completion(c)), EventKind::Reconcile(r) => ("reconcile", reconciliation(r)),
        EventKind::Fence => ("fence", JsonValue::Null) };
    object([("schema", string(SCHEMA)), ("world", string(&value.world)), ("principal", string(value.principal.as_str())),
        ("producer", string(&value.producer)), ("config", string(value.config)), ("genesis", at(value.genesis)), ("at", at(value.at)),
        ("policy", pins(&value.policy)), ("before", checkpoint(&value.before)), ("after", checkpoint(&value.after)),
        ("kind", string(kind)), ("record", record)])
}
pub(super) fn encode(value: &Event) -> Result<Vec<u8>, CaptureError> {
    json::encode(&event(value)).map_err(|_| CaptureError::Invalid("capture metadata exceeds its bounded canonical schema"))
}
/// Policy metadata from a committed authority delta. A consumer of the
/// SourceCard pin does not need the carrier's request, response or CAS objects.
pub(super) fn catalog_metadata(bytes: &[u8], expected_world: &WorldId, producer: &str, observed: Instant)
    -> Option<fpline_harvest::CatalogPin>
{
    let value = json::parse(bytes).ok()?;
    if field(&value, "schema").ok()? != SCHEMA
        || &world(get(&value, "world").ok()?).ok()? != expected_world
        || field(&value, "producer").ok()? != producer
        || timestamp(get(&value, "at").ok()?).ok()? != observed {
        return None;
    }
    let policy = get(&value, "policy").ok()?;
    Some(fpline_harvest::CatalogPin {
        epoch: uint(policy, "catalog_epoch").ok()?, digest: dig(policy, "catalog").ok()?,
    })
}

pub(super) fn decode(bytes: &[u8]) -> Result<Event, CaptureError> {
    let value = json::parse(bytes).map_err(|_| bad())?;
    if field(&value, "schema")? != SCHEMA { return Err(bad()); }
    let record = get(&value, "record")?;
    let kind = match field(&value, "kind")? { "dispatch" => EventKind::Dispatch(read_dispatch(record)?),
        "complete" => EventKind::Complete(read_completion(record)?), "fence" if record == &JsonValue::Null => EventKind::Fence,
        "reconcile" => EventKind::Reconcile(read_reconciliation(record)?),
        _ => return Err(bad()) };
    let result = Event { world: world(get(&value, "world")?)?, principal: id(get(&value, "principal")?)?, producer: field(&value, "producer")?.into(),
        config: dig(&value, "config")?, genesis: timestamp(get(&value, "genesis")?)?, at: timestamp(get(&value, "at")?)?,
        policy: read_pins(get(&value, "policy")?)?, before: read_checkpoint(get(&value, "before")?)?, after: read_checkpoint(get(&value, "after")?)?, kind };
    if encode(&result)? != bytes { return Err(bad()); }
    Ok(result)
}
