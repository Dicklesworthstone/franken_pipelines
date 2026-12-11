//! Bounded canonical admission metadata. Parser outputs are rederived from
//! the exact retained report and compared with their stored snapshot identity.
use super::*;
use fpline_claim::ScopeId;
use fpline_core::WorldId;
use fpline_envelope::{JsonValue, json};

const SCHEMA: &str = "fpline.admitted-wngsr/1";
const MAX_EVENT_BYTES: usize = json::MAX_BYTES;
fn bad() -> WngsrStoreError { WngsrStoreError::Integrity("invalid canonical WNGSR admission") }
fn object<const N: usize>(fields: [(&str, JsonValue); N]) -> JsonValue {
    JsonValue::Object(fields.into_iter().map(|(key, value)| (key.into(), value)).collect())
}
fn text(value: impl ToString) -> JsonValue { JsonValue::string(value.to_string()) }
fn number(value: impl ToString) -> JsonValue { JsonValue::Number(value.to_string()) }
fn get<'a>(value: &'a JsonValue, key: &str) -> Result<&'a JsonValue, WngsrStoreError> { value.get(key).ok_or_else(bad) }
fn string(value: &JsonValue) -> Result<&str, WngsrStoreError> { value.as_str().filter(|s| s.len() <= 8192).ok_or_else(bad) }
fn integer(value: &JsonValue) -> Result<i64, WngsrStoreError> {
    match value { JsonValue::Number(s) => { let n: i64 = s.parse().map_err(|_| bad())?;
        if n.to_string() != *s { return Err(bad()); } Ok(n) }, _ => Err(bad()) }
}
fn unsigned(value: &JsonValue) -> Result<u64, WngsrStoreError> {
    match value { JsonValue::Number(s) => { let n: u64 = s.parse().map_err(|_| bad())?;
        if n.to_string() != *s { return Err(bad()); } Ok(n) }, _ => Err(bad()) }
}
fn digest(value: &JsonValue) -> Result<Digest, WngsrStoreError> { Digest::parse_hex(string(value)?).map_err(|_| bad()) }
fn array(value: &JsonValue) -> Result<&[JsonValue], WngsrStoreError> {
    match value { JsonValue::Array(items) if items.len() <= 64 => Ok(items), _ => Err(bad()) }
}
fn availability(value: AvailabilityTime) -> JsonValue {
    match value {
        AvailabilityTime::Unknown => JsonValue::Null,
        AvailabilityTime::Supported(time) => JsonValue::Array(vec![
            number(time.earliest().unix_seconds()), number(time.latest().unix_seconds())]),
    }
}
fn read_availability(value: &JsonValue) -> Result<AvailabilityTime, WngsrStoreError> {
    if value == &JsonValue::Null { return Ok(AvailabilityTime::Unknown); }
    let row = array(value)?; if row.len() != 2 { return Err(bad()); }
    SupportedTime::new(Instant::from_unix_seconds(integer(&row[0])?),
        Instant::from_unix_seconds(integer(&row[1])?))
        .map(AvailabilityTime::Supported).map_err(|_| bad())
}
fn reference(value: &ContextRef) -> JsonValue {
    object([("context", text(value.context.as_str())), ("seq", number(value.seq)), ("digest", text(value.digest))])
}
fn read_reference(value: &JsonValue) -> Result<ContextRef, WngsrStoreError> {
    let context = ContextId::parse(string(get(value, "context")?)?).ok_or_else(bad)?;
    let seq = unsigned(get(value, "seq")?)?;
    if context != ContextId::CellSrc || seq == 0 { return Err(bad()); }
    Ok(ContextRef { context, seq, digest: digest(get(value, "digest")?)? })
}
fn value(event: &Event, with_snapshot: bool) -> Result<JsonValue, WngsrStoreError> {
    let mut value = object([
        ("schema", text(SCHEMA)), ("key", text(&event.key)),
        ("scope", object([("world", text(&event.scope.world)), ("context", text(event.scope.context.as_str())),
            ("principal", text(event.scope.principal.as_str())), ("policy", text(event.scope.observation_policy))])),
        ("inputs", JsonValue::Array(event.inputs.iter().map(encode_source_input)
            .collect::<Result<Vec<_>, _>>()?)),
        ("publication", availability(event.publication)), ("revision", number(event.revision)),
        ("available_to_decider", availability(event.available_to_decider)),
        ("retrieved_at", number(event.retrieved_at.unix_seconds())), ("source_bytes", number(event.source_bytes)),
        ("parser", text(event.parser)), ("refs", JsonValue::Array(event.refs.iter().map(reference).collect())),
    ]);
    if with_snapshot {
        let JsonValue::Object(fields) = &mut value else { return Err(bad()); };
        fields.insert("snapshot".into(), text(event.snapshot));
    }
    Ok(value)
}
pub(super) fn intent(event: &Event) -> Result<Vec<u8>, WngsrStoreError> {
    let bytes = json::encode(&value(event, false)?).map_err(|_| bad())?;
    if bytes.len() > MAX_EVENT_BYTES { return Err(bad()); } Ok(bytes)
}
pub(super) fn encode(event: &Event) -> Result<Vec<u8>, WngsrStoreError> {
    let bytes = json::encode(&value(event, true)?).map_err(|_| bad())?;
    if bytes.len() > MAX_EVENT_BYTES { return Err(bad()); } Ok(bytes)
}
pub(super) fn decode(bytes: &[u8]) -> Result<Event, WngsrStoreError> {
    if bytes.is_empty() || bytes.len() > MAX_EVENT_BYTES { return Err(bad()); }
    let value = json::parse(bytes).map_err(|_| bad())?;
    if string(get(&value, "schema")?)? != SCHEMA { return Err(bad()); }
    let scope = get(&value, "scope")?;
    let inputs: [RetainedSourceInput; 4] = array(get(&value, "inputs")?)?.iter()
        .map(decode_source_input).collect::<Result<Vec<_>, _>>()?.try_into().map_err(|_| bad())?;
    let event = Event {
        scope: FilingDecisionScope {
            world: WorldId::parse(string(get(scope, "world")?)?).map_err(|_| bad())?,
            context: ScopeId::parse(string(get(scope, "context")?)?)?,
            principal: ScopeId::parse(string(get(scope, "principal")?)?)?,
            observation_policy: digest(get(scope, "policy")?)?,
        },
        key: string(get(&value, "key")?)?.into(), inputs,
        publication: read_availability(get(&value, "publication")?)?,
        revision: unsigned(get(&value, "revision")?)?,
        available_to_decider: read_availability(get(&value, "available_to_decider")?)?,
        retrieved_at: Instant::from_unix_seconds(integer(get(&value, "retrieved_at")?)?),
        source_bytes: unsigned(get(&value, "source_bytes")?)?,
        parser: digest(get(&value, "parser")?)?, snapshot: digest(get(&value, "snapshot")?)?,
        refs: array(get(&value, "refs")?)?.iter().map(read_reference).collect::<Result<_, _>>()?,
    };
    if event.key.is_empty() || event.key.len() > 1024 || event.revision == 0
        || event.scope.context.as_str() != ContextId::CellFil.as_str()
        || event.scope.observation_policy == Digest::from_bytes([0; 32])
        || !(1..=MAX_EIA_BYTES as u64).contains(&event.source_bytes)
        || event.refs.is_empty() || event.refs.windows(2).any(|pair| pair[0] >= pair[1])
        || encode(&event)? != bytes {
        return Err(bad());
    }
    Ok(event)
}

