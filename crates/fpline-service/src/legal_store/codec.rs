//! Bounded canonical authority metadata. Restoring it grants no source rights.
use super::*;
use fpline_claim::{Restriction, SourceRights};
use fpline_core::WorldId;
use fpline_envelope::json;
use crate::harvest_store::{decode_source_input, encode_source_input};

const SCHEMA: &str = "fpline.admitted-legal/1";
fn bad() -> LegalStoreError { LegalStoreError::Integrity("invalid canonical legal admission") }
fn object<const N: usize>(fields: [(&str, JsonValue); N]) -> JsonValue {
    JsonValue::Object(fields.into_iter().map(|(key, value)| (key.into(), value)).collect())
}
fn text(value: impl ToString) -> JsonValue { JsonValue::string(value.to_string()) }
fn number(value: impl ToString) -> JsonValue { JsonValue::Number(value.to_string()) }
fn get<'a>(value: &'a JsonValue, key: &str) -> Result<&'a JsonValue, LegalStoreError> {
    value.get(key).ok_or_else(bad)
}
fn string(value: &JsonValue) -> Result<&str, LegalStoreError> {
    value.as_str().filter(|value| value.len() <= 8192).ok_or_else(bad)
}
fn field<'a>(value: &'a JsonValue, key: &str) -> Result<&'a str, LegalStoreError> { string(get(value, key)?) }
fn array(value: &JsonValue) -> Result<&[JsonValue], LegalStoreError> {
    match value { JsonValue::Array(values) if values.len() <= MAX_REFS => Ok(values), _ => Err(bad()) }
}
fn integer(value: &JsonValue) -> Result<i64, LegalStoreError> {
    match value {
        JsonValue::Number(value) => {
            let parsed: i64 = value.parse().map_err(|_| bad())?;
            if parsed.to_string() != *value { return Err(bad()); }
            Ok(parsed)
        }
        _ => Err(bad()),
    }
}
fn unsigned(value: &JsonValue) -> Result<u64, LegalStoreError> {
    match value {
        JsonValue::Number(value) => {
            let parsed: u64 = value.parse().map_err(|_| bad())?;
            if parsed.to_string() != *value { return Err(bad()); }
            Ok(parsed)
        }
        _ => Err(bad()),
    }
}
fn digest(value: &JsonValue) -> Result<Digest, LegalStoreError> {
    Digest::parse_hex(string(value)?).map_err(|_| bad())
}
fn dig(value: &JsonValue, key: &str) -> Result<Digest, LegalStoreError> { digest(get(value, key)?) }
fn optional<T>(value: &JsonValue, decode: impl FnOnce(&JsonValue) -> Result<T, LegalStoreError>) -> Result<Option<T>, LegalStoreError> {
    if value == &JsonValue::Null { Ok(None) } else { decode(value).map(Some) }
}
fn id(value: &JsonValue) -> Result<ScopeId, LegalStoreError> { ScopeId::parse(string(value)?).map_err(Into::into) }
fn supported(value: SupportedTime) -> JsonValue {
    JsonValue::Array(vec![number(value.earliest().unix_seconds()), number(value.latest().unix_seconds())])
}
fn read_supported(value: &JsonValue) -> Result<SupportedTime, LegalStoreError> {
    let row = array(value)?;
    if row.len() != 2 { return Err(bad()); }
    SupportedTime::new(Instant::from_unix_seconds(integer(&row[0])?),
        Instant::from_unix_seconds(integer(&row[1])?)).map_err(|_| bad())
}
fn availability(value: AvailabilityTime) -> JsonValue {
    match value { AvailabilityTime::Unknown => JsonValue::Null, AvailabilityTime::Supported(time) => supported(time) }
}
fn read_availability(value: &JsonValue) -> Result<AvailabilityTime, LegalStoreError> {
    Ok(optional(value, read_supported)?.map_or(AvailabilityTime::Unknown, AvailabilityTime::Supported))
}
fn scope(value: &FilingDecisionScope) -> JsonValue {
    object([("world", text(&value.world)), ("context", text(value.context.as_str())),
        ("principal", text(value.principal.as_str())), ("observation_policy", text(value.observation_policy))])
}
fn read_scope(value: &JsonValue) -> Result<FilingDecisionScope, LegalStoreError> {
    Ok(FilingDecisionScope { world: WorldId::parse(field(value, "world")?).map_err(|_| bad())?,
        context: id(get(value, "context")?)?, principal: id(get(value, "principal")?)?,
        observation_policy: dig(value, "observation_policy")? })
}
fn reference(value: &ContextRef) -> JsonValue {
    object([("context", text(value.context.as_str())), ("seq", number(value.seq)), ("digest", text(value.digest))])
}
fn read_reference(value: &JsonValue) -> Result<ContextRef, LegalStoreError> {
    let context = ContextId::parse(field(value, "context")?).ok_or_else(bad)?;
    let seq = unsigned(get(value, "seq")?)?;
    if seq == 0 { return Err(bad()); }
    Ok(ContextRef { context, seq, digest: dig(value, "digest")? })
}
fn restrictions(value: &SourceRestrictions) -> JsonValue {
    let label = JsonValue::Array(value.label.restrictions().iter().map(|restriction| {
        let (kind, scope) = match restriction {
            Restriction::Internal => ("internal", None), Restriction::NonPublicTf => ("non_public_tf", None),
            Restriction::Ssi => ("ssi", None), Restriction::ShipperConfidential(scope) => ("shipper", Some(scope)),
            Restriction::OperatorConfidential(scope) => ("operator", Some(scope)),
            Restriction::Ceii(scope) => ("ceii", Some(scope)), Restriction::Restricted(scope) => ("restricted", Some(scope)),
        };
        object([("kind", text(kind)), ("scope", scope.map_or(JsonValue::Null, |scope| text(scope.as_str())))])
    }).collect());
    let rights = JsonValue::Array(value.rights.sources().iter().map(|right|
        object([("source", text(right.source)), ("terms", text(right.terms))])).collect());
    object([("label", label), ("rights", rights)])
}
fn read_restrictions(value: &JsonValue) -> Result<SourceRestrictions, LegalStoreError> {
    let label = Label::new(array(get(value, "label")?)?.iter().map(|row| {
        let scope = optional(get(row, "scope")?, id)?;
        Ok(match (field(row, "kind")?, scope) {
            ("internal", None) => Restriction::Internal, ("non_public_tf", None) => Restriction::NonPublicTf,
            ("ssi", None) => Restriction::Ssi, ("shipper", Some(scope)) => Restriction::ShipperConfidential(scope),
            ("operator", Some(scope)) => Restriction::OperatorConfidential(scope),
            ("ceii", Some(scope)) => Restriction::Ceii(scope), ("restricted", Some(scope)) => Restriction::Restricted(scope),
            _ => return Err(bad()),
        })
    }).collect::<Result<Vec<_>, LegalStoreError>>()?)?;
    let rights = RightsManifest::new(array(get(value, "rights")?)?.iter().map(|row|
        Ok(SourceRights { source: dig(row, "source")?, terms: dig(row, "terms")? }))
        .collect::<Result<Vec<_>, LegalStoreError>>()?)?;
    Ok(SourceRestrictions { label, rights })
}
fn disclosure(value: &RecordDisclosure) -> JsonValue {
    let existence = match &value.existence {
        Existence::ContentOnly => JsonValue::Null,
        Existence::Under(label) => restrictions(&SourceRestrictions {
            label: label.clone(), rights: RightsManifest::new([]).expect("empty rights") }),
    };
    object([("world", text(&value.world)), ("digest", text(value.digest)), ("existence", existence),
        ("restrictions", restrictions(&SourceRestrictions { label: value.label.clone(), rights: value.rights.clone() }))])
}
fn read_disclosure(value: &JsonValue) -> Result<RecordDisclosure, LegalStoreError> {
    let retained = read_restrictions(get(value, "restrictions")?)?;
    let existence = match optional(get(value, "existence")?, read_restrictions)? {
        None => Existence::ContentOnly,
        Some(visible) if visible.rights.sources().is_empty() => Existence::Under(visible.label),
        _ => return Err(bad()),
    };
    Ok(RecordDisclosure { world: WorldId::parse(field(value, "world")?).map_err(|_| bad())?,
        digest: dig(value, "digest")?, label: retained.label, rights: retained.rights, existence })
}
fn event(value: &Event, root: bool) -> Result<JsonValue, LegalStoreError> {
    let mut result = object([
        ("schema", text(SCHEMA)), ("scope", scope(&value.scope)), ("key", text(&value.key)),
        ("fact", text(value.fact)), ("disclosure", disclosure(&value.disclosure)),
        ("instrument", text(value.instrument.as_str())),
        ("previous", value.previous.map_or(JsonValue::Null, text)),
        ("act_time", supported(value.act_time)), ("publication_time", availability(value.publication_time)),
        ("available_to_decider", availability(value.available_to_decider)),
        ("sources", JsonValue::Array(value.sources.iter().map(encode_source_input).collect::<Result<Vec<_>, _>>()?)),
        ("evidence", encode_source_input(&value.evidence)?),
        ("source_refs", JsonValue::Array(value.source_refs.iter().map(reference).collect())),
        ("refs", JsonValue::Array(value.refs.iter().map(reference).collect())),
    ]);
    if root && let JsonValue::Object(fields) = &mut result {
        fields.insert("fact_root".into(), text(value.fact_root));
    }
    Ok(result)
}
pub(super) fn intent(value: &Event) -> Result<Vec<u8>, LegalStoreError> {
    json::encode(&event(value, false)?).map_err(|_| bad())
}
pub(super) fn encode(value: &Event) -> Result<Vec<u8>, LegalStoreError> {
    json::encode(&event(value, true)?).map_err(|_| bad())
}
pub(super) fn decode(bytes: &[u8]) -> Result<Event, LegalStoreError> {
    let value = json::parse(bytes).map_err(|_| bad())?;
    if field(&value, "schema")? != SCHEMA { return Err(bad()); }
    let fact_id = |value: &JsonValue| -> Result<LegalFactId, LegalStoreError> {
        LegalFactId::parse(string(value)?).map_err(Into::into)
    };
    let result = Event {
        scope: read_scope(get(&value, "scope")?)?, key: field(&value, "key")?.into(),
        fact: fact_id(get(&value, "fact")?)?, fact_root: dig(&value, "fact_root")?,
        disclosure: read_disclosure(get(&value, "disclosure")?)?, instrument: id(get(&value, "instrument")?)?,
        previous: optional(get(&value, "previous")?, fact_id)?,
        act_time: read_supported(get(&value, "act_time")?)?,
        publication_time: read_availability(get(&value, "publication_time")?)?,
        available_to_decider: read_availability(get(&value, "available_to_decider")?)?,
        sources: array(get(&value, "sources")?)?.iter().map(decode_source_input).collect::<Result<Vec<_>, _>>()?,
        evidence: decode_source_input(get(&value, "evidence")?)?,
        source_refs: array(get(&value, "source_refs")?)?.iter().map(read_reference).collect::<Result<Vec<_>, _>>()?,
        refs: array(get(&value, "refs")?)?.iter().map(read_reference).collect::<Result<Vec<_>, _>>()?,
    };
    if result.key.is_empty() || result.key.len() > 1024
        || result.scope.context.as_str() != ContextId::CellReg.as_str()
        || result.scope.observation_policy == Digest::from_bytes([0; 32])
        || result.sources.is_empty() || result.sources.len() > MAX_SOURCE_INPUTS
        || result.sources.windows(2).any(|pair| pair[0].raw.source_sha256 >= pair[1].raw.source_sha256)
        || result.sources.iter().any(|source| source.raw.source_sha256 == result.evidence.raw.source_sha256)
        || result.source_refs.is_empty()
        || result.source_refs.windows(2).any(|pair| pair[0] >= pair[1])
        || result.refs.windows(2).any(|pair| pair[0] >= pair[1])
        || encode(&result)? != bytes { return Err(bad()); }
    Ok(result)
}
