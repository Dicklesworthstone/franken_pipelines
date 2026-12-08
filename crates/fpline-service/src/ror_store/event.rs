//! Canonical source-proof metadata retained with the atomic authority write.
use super::*;
use fpline_claim::SourceRights;

const MAX_EVENT_BYTES: usize = 1024 * 1024;
fn bad() -> RorStoreError { RorStoreError::Integrity("invalid canonical return population authority record") }
fn object<const N: usize>(fields: [(&str, JsonValue); N]) -> JsonValue {
    JsonValue::Object(fields.into_iter().map(|(key,value)| (key.into(),value)).collect())
}
fn text(value: impl ToString) -> JsonValue { JsonValue::string(value.to_string()) }
fn number(value: impl ToString) -> JsonValue { JsonValue::Number(value.to_string()) }
fn get<'a>(value: &'a JsonValue, key: &str) -> Result<&'a JsonValue, RorStoreError> { value.get(key).ok_or_else(bad) }
fn string(value: &JsonValue) -> Result<&str, RorStoreError> { value.as_str().filter(|value| value.len() <= 8192).ok_or_else(bad) }
fn field<'a>(value: &'a JsonValue, key: &str) -> Result<&'a str, RorStoreError> { string(get(value,key)?) }
fn array(value: &JsonValue) -> Result<&[JsonValue], RorStoreError> {
    match value { JsonValue::Array(values) if values.len() <= MAX_REFS => Ok(values), _ => Err(bad()) }
}
fn integer(value: &JsonValue) -> Result<i64, RorStoreError> {
    match value { JsonValue::Number(value) => {
        let number: i64 = value.parse().map_err(|_| bad())?;
        if number.to_string() != *value { return Err(bad()); } Ok(number)
    }, _ => Err(bad()) }
}
fn unsigned(value: &JsonValue) -> Result<u64, RorStoreError> {
    match value { JsonValue::Number(value) => {
        let number: u64 = value.parse().map_err(|_| bad())?;
        if number.to_string() != *value { return Err(bad()); } Ok(number)
    }, _ => Err(bad()) }
}
fn digest(value: &JsonValue) -> Result<Digest, RorStoreError> { Digest::parse_hex(string(value)?).map_err(|_| bad()) }
fn id(value: &JsonValue) -> Result<ScopeId, RorStoreError> { ScopeId::parse(string(value)?).map_err(Into::into) }
fn encode_json(value: &JsonValue) -> Result<Vec<u8>, RorStoreError> {
    let bytes = json::encode(value).map_err(|_| bad())?;
    if bytes.len() > MAX_EVENT_BYTES { return Err(RorStoreError::Invalid("return population authority record exceeds its bound")); }
    Ok(bytes)
}
fn parse(bytes: &[u8]) -> Result<JsonValue, RorStoreError> {
    if bytes.len() > MAX_EVENT_BYTES { return Err(bad()); }
    json::parse(bytes).map_err(|_| bad())
}
fn scope(value: &FilingDecisionScope) -> JsonValue {
    object([("world",text(&value.world)), ("context",text(value.context.as_str())),
        ("principal",text(value.principal.as_str())), ("observation_policy",text(value.observation_policy))])
}
fn read_scope(value: &JsonValue) -> Result<FilingDecisionScope, RorStoreError> {
    Ok(FilingDecisionScope { world: WorldId::parse(field(value,"world")?).map_err(|_| bad())?,
        context:id(get(value,"context")?)?, principal:id(get(value,"principal")?)?,
        observation_policy:digest(get(value,"observation_policy")?)? })
}
fn reference(value: ContextRef) -> JsonValue {
    object([("context",text(value.context.as_str())), ("seq",number(value.seq)), ("digest",text(value.digest))])
}
fn read_reference(value: &JsonValue) -> Result<ContextRef, RorStoreError> {
    Ok(ContextRef { context:ContextId::parse(field(value,"context")?).ok_or_else(bad)?,
        seq:unsigned(get(value,"seq")?)?, digest:digest(get(value,"digest")?)? })
}
fn references(value: &[ContextRef]) -> JsonValue { JsonValue::Array(value.iter().map(|reference_| reference(*reference_)).collect()) }
fn read_references(value: &JsonValue) -> Result<Vec<ContextRef>, RorStoreError> {
    let refs = array(value)?.iter().map(read_reference).collect::<Result<Vec<_>,_>>()?;
    if refs.iter().any(|reference| reference.seq == 0) || bounded_refs(refs.iter().copied())? != refs { return Err(bad()); }
    Ok(refs)
}
fn label(value: &Label) -> JsonValue {
    JsonValue::Array(value.restrictions().iter().map(|restriction| {
        let (kind,scope) = match restriction {
            Restriction::Internal => ("internal",None), Restriction::NonPublicTf => ("non_public_tf",None),
            Restriction::Ssi => ("ssi",None), Restriction::ShipperConfidential(scope) => ("shipper",Some(scope)),
            Restriction::OperatorConfidential(scope) => ("operator",Some(scope)), Restriction::Ceii(scope) => ("ceii",Some(scope)),
            Restriction::Restricted(scope) => ("restricted",Some(scope)),
        };
        object([("kind",text(kind)), ("scope",scope.map_or(JsonValue::Null, |scope| text(scope.as_str())))])
    }).collect())
}
fn read_label(value: &JsonValue) -> Result<Label, RorStoreError> {
    Ok(Label::new(array(value)?.iter().map(|value| {
        let scope = match get(value,"scope")? { JsonValue::Null => None, value => Some(id(value)?) };
        Ok(match (field(value,"kind")?,scope) {
            ("internal",None) => Restriction::Internal, ("non_public_tf",None) => Restriction::NonPublicTf,
            ("ssi",None) => Restriction::Ssi, ("shipper",Some(scope)) => Restriction::ShipperConfidential(scope),
            ("operator",Some(scope)) => Restriction::OperatorConfidential(scope), ("ceii",Some(scope)) => Restriction::Ceii(scope),
            ("restricted",Some(scope)) => Restriction::Restricted(scope), _ => return Err(bad()),
        })
    }).collect::<Result<Vec<_>,RorStoreError>>()?)?)
}
fn restrictions(value: &SourceRestrictions) -> JsonValue {
    object([("label",label(&value.label)), ("rights",JsonValue::Array(value.rights.sources().iter()
        .map(|right| object([("source",text(right.source)), ("terms",text(right.terms))])).collect()))])
}
fn read_restrictions(value: &JsonValue) -> Result<SourceRestrictions, RorStoreError> {
    Ok(SourceRestrictions { label:read_label(get(value,"label")?)?,
        rights:RightsManifest::new(array(get(value,"rights")?)?.iter().map(|row|
            Ok(SourceRights { source:digest(get(row,"source")?)?, terms:digest(get(row,"terms")?)? }))
            .collect::<Result<Vec<_>,RorStoreError>>()?)? })
}
fn availability(value: AvailabilityTime) -> JsonValue {
    match value { AvailabilityTime::Unknown => JsonValue::Null,
        AvailabilityTime::Supported(value) => JsonValue::Array(vec![number(value.earliest().unix_seconds()),number(value.latest().unix_seconds())]) }
}
fn read_availability(value: &JsonValue) -> Result<AvailabilityTime, RorStoreError> {
    if value == &JsonValue::Null { return Ok(AvailabilityTime::Unknown); }
    let values = array(value)?; if values.len() != 2 { return Err(bad()); }
    Ok(AvailabilityTime::Supported(fpline_time::SupportedTime::new(
        Instant::from_unix_seconds(integer(&values[0])?), Instant::from_unix_seconds(integer(&values[1])?))
        .map_err(|_| bad())?))
}

fn cut(value: &QueryCut) -> JsonValue {
    object([("anchor",text(value.anchor().as_str())), ("sequence",number(value.sequence())),
        ("at",number(value.at().unix_seconds()))])
}
fn read_cut(value: &JsonValue) -> Result<QueryCut, RorStoreError> {
    Ok(QueryCut::new(RuntimeId::parse(field(value,"anchor")?).map_err(|_| bad())?,
        unsigned(get(value,"sequence")?)?, Instant::from_unix_seconds(integer(get(value,"at")?)?))?)
}
pub(super) fn encode(value: &PopulationEvent) -> Result<Vec<u8>, RorStoreError> {
    encode_json(&object([
        ("schema",text("fpline.ror-population-admission/1")), ("scope",scope(&value.scope)),
        ("key",text(&value.key)), ("source",encode_source_input(&value.source)?),
        ("evidence",JsonValue::Array(value.evidence.iter().map(encode_source_input)
            .collect::<Result<Vec<_>,_>>()?)),
        ("anchor",text(&value.anchor)), ("decided_at",number(value.decided_at.unix_seconds())),
        ("available",availability(value.available_to_decider)),
        ("declaration_cut",cut(&value.declaration_cut)), ("population_digest",text(value.population_digest)),
        ("restrictions",restrictions(&value.restrictions)), ("refs",references(&value.refs)),
    ]))
}
pub(super) fn decode(bytes: &[u8]) -> Result<PopulationEvent, RorStoreError> {
    let value = parse(bytes)?;
    if field(&value,"schema")? != "fpline.ror-population-admission/1" { return Err(bad()); }
    let evidence = array(get(&value,"evidence")?)?.iter().map(decode_source_input)
        .collect::<Result<Vec<_>,_>>()?;
    if evidence.len() >= MAX_CAPTURE_INPUTS { return Err(bad()); }
    let event = PopulationEvent { scope: read_scope(get(&value,"scope")?)?, key:field(&value,"key")?.into(),
        source:decode_source_input(get(&value,"source")?)?, evidence,
        anchor:field(&value,"anchor")?.into(),
        decided_at:Instant::from_unix_seconds(integer(get(&value,"decided_at")?)?),
        available_to_decider:read_availability(get(&value,"available")?)?,
        declaration_cut:read_cut(get(&value,"declaration_cut")?)?,
        population_digest:digest(get(&value,"population_digest")?)?,
        restrictions:read_restrictions(get(&value,"restrictions")?)?, refs:read_references(get(&value,"refs")?)? };
    check_key(&event.key)?;
    if event.evidence.windows(2).any(|pair|
        (pair[0].raw.source_sha256, pair[0].committed) >= (pair[1].raw.source_sha256, pair[1].committed))
        || event.evidence.iter().any(|capture| capture.committed == event.source.committed)
        || encode(&event)? != bytes { return Err(bad()); }
    Ok(event)
}
