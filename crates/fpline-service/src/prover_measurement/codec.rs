//! Canonical immutable admission metadata; source quantities remain in the
//! original capture and are rederived on every authorized retained-cut read.
use super::*;
use fpline_core::WorldId;
use fpline_envelope::{JsonValue, json};

fn invalid() -> ProverMeasurementError { ProverMeasurementError::Integrity("invalid canonical period admission") }
fn object<const N: usize>(fields: [(&str, JsonValue); N]) -> JsonValue {
    JsonValue::Object(fields.into_iter().map(|(key, value)| (key.into(), value)).collect())
}
fn text(value: impl ToString) -> JsonValue { JsonValue::string(value.to_string()) }
fn number(value: impl ToString) -> JsonValue { JsonValue::Number(value.to_string()) }
fn field<'a>(value: &'a JsonValue, key: &str) -> Result<&'a JsonValue, ProverMeasurementError> {
    value.get(key).ok_or_else(invalid)
}
fn string(value: &JsonValue) -> Result<&str, ProverMeasurementError> {
    value.as_str().filter(|value| value.len() <= 1024).ok_or_else(invalid)
}
fn unsigned(value: &JsonValue) -> Result<u64, ProverMeasurementError> {
    let JsonValue::Number(raw) = value else { return Err(invalid()); };
    let n: u64 = raw.parse().map_err(|_| invalid())?;
    if n.to_string() != *raw { return Err(invalid()); } Ok(n)
}
fn digest(value: &JsonValue) -> Result<Digest, ProverMeasurementError> {
    Digest::parse_hex(string(value)?).map_err(|_| invalid())
}
fn reference(value: &ContextRef) -> JsonValue {
    object([("context", text(value.context.as_str())), ("sequence", number(value.seq)), ("digest", text(value.digest))])
}
fn read_reference(value: &JsonValue) -> Result<ContextRef, ProverMeasurementError> {
    let context = ContextId::parse(string(field(value, "context")?)?).ok_or_else(invalid)?;
    let seq = unsigned(field(value, "sequence")?)?;
    if !matches!(context, ContextId::CellSrc | ContextId::CellMeas) || seq == 0 { return Err(invalid()); }
    Ok(ContextRef { context, seq, digest: digest(field(value, "digest")?)? })
}
pub(super) fn encode(event: &Event) -> Result<Vec<u8>, ProverMeasurementError> {
    let value = object([
        ("schema", text("fpline.prover.measurement-admission/1")), ("key", text(&event.key)),
        ("scope", object([("world", text(&event.scope.world)), ("context", text(event.scope.context.as_str())),
            ("principal", text(event.scope.principal.as_str())), ("policy", text(event.scope.observation_policy))])),
        ("source", source::encode(&event.source)?), ("system", text(event.system.as_str())),
        ("period", text(&event.period)), ("vintage", number(event.vintage)),
        ("predecessor_sha256", event.predecessor.map_or(JsonValue::Null, |sha| text(sha.to_hex()))),
        ("available", match event.declared_available {
            AvailabilityTime::Unknown => JsonValue::Null,
            AvailabilityTime::Supported(time) => JsonValue::Array(vec![
                number(time.earliest().unix_seconds()), number(time.latest().unix_seconds())]),
        }),
        ("parser", text(event.parser)), ("refs", JsonValue::Array(event.refs.iter().map(reference).collect())),
    ]);
    let bytes = json::encode(&value).map_err(|_| invalid())?;
    if bytes.len() > json::MAX_BYTES { return Err(invalid()); } Ok(bytes)
}
pub(super) fn decode(bytes: &[u8]) -> Result<Event, ProverMeasurementError> {
    if bytes.is_empty() || bytes.len() > json::MAX_BYTES { return Err(invalid()); }
    let value = json::parse(bytes).map_err(|_| invalid())?;
    if string(field(&value, "schema")?)? != "fpline.prover.measurement-admission/1" { return Err(invalid()); }
    let scope = field(&value, "scope")?;
    let JsonValue::Array(refs) = field(&value, "refs")? else { return Err(invalid()); };
    if refs.is_empty() || refs.len() > 64 { return Err(invalid()); }
    let event = Event {
        scope: FilingDecisionScope { world: WorldId::parse(string(field(scope, "world")?)?).map_err(|_| invalid())?,
            context: ScopeId::parse(string(field(scope, "context")?)?)?,
            principal: ScopeId::parse(string(field(scope, "principal")?)?)?,
            observation_policy: digest(field(scope, "policy")?)? },
        key: string(field(&value, "key")?)?.to_owned(), source: source::decode(field(&value, "source")?)?,
        system: ScopeId::parse(string(field(&value, "system")?)?)?, period: string(field(&value, "period")?)?.into(),
        vintage: u32::try_from(unsigned(field(&value, "vintage")?)?).map_err(|_| invalid())?,
        predecessor: match field(&value, "predecessor_sha256")? {
            JsonValue::Null => None,
            value => Some(SourceSha256::parse_hex(string(value)?).map_err(|_| invalid())?),
        },
        declared_available: document::availability(field(&value, "available")?)?,
        parser: digest(field(&value, "parser")?)?,
        refs: refs.iter().map(read_reference).collect::<Result<_, _>>()?,
    };
    if !matches!(&event.scope.world, WorldId::Sim { .. })
        || event.scope.context.as_str() != ContextId::CellMeas.as_str()
        || event.scope.observation_policy == Digest::from_bytes([0; 32])
        || event.source.scope != event.scope || event.key.is_empty()
        || event.vintage == 0 || event.vintage as usize > MAX_PERIOD_REVISIONS
        || (event.vintage == 1) != event.predecessor.is_none()
        || event.refs.windows(2).any(|pair| pair[0] >= pair[1])
        || document::period_interval(&event.period).is_err() || encode(&event)? != bytes {
        return Err(invalid());
    }
    Ok(event)
}
