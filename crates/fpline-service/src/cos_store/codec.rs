//! Canonical authority metadata and source-bound calculation archives.
use super::*;
use fpline_claim::{LegalFactId, SourceRights};

const MAX_EVENT_BYTES: usize = 1024 * 1024;
fn bad() -> CosStoreError { CosStoreError::Integrity("invalid canonical Page 700 authority record") }
fn object<const N: usize>(fields: [(&str, JsonValue); N]) -> JsonValue {
    JsonValue::Object(fields.into_iter().map(|(key,value)| (key.into(),value)).collect())
}
fn text(value: impl ToString) -> JsonValue { JsonValue::string(value.to_string()) }
fn number(value: impl ToString) -> JsonValue { JsonValue::Number(value.to_string()) }
fn get<'a>(value: &'a JsonValue, key: &str) -> Result<&'a JsonValue, CosStoreError> { value.get(key).ok_or_else(bad) }
fn string(value: &JsonValue) -> Result<&str, CosStoreError> { value.as_str().filter(|value| value.len() <= 8192).ok_or_else(bad) }
fn field<'a>(value: &'a JsonValue, key: &str) -> Result<&'a str, CosStoreError> { string(get(value,key)?) }
fn array(value: &JsonValue) -> Result<&[JsonValue], CosStoreError> {
    match value { JsonValue::Array(values) if values.len() <= MAX_REFS => Ok(values), _ => Err(bad()) }
}
fn integer(value: &JsonValue) -> Result<i64, CosStoreError> {
    match value { JsonValue::Number(value) => {
        let number: i64 = value.parse().map_err(|_| bad())?;
        if number.to_string() != *value { return Err(bad()); } Ok(number)
    }, _ => Err(bad()) }
}
fn unsigned(value: &JsonValue) -> Result<u64, CosStoreError> {
    match value { JsonValue::Number(value) => {
        let number: u64 = value.parse().map_err(|_| bad())?;
        if number.to_string() != *value { return Err(bad()); } Ok(number)
    }, _ => Err(bad()) }
}
fn digest(value: &JsonValue) -> Result<Digest, CosStoreError> { Digest::parse_hex(string(value)?).map_err(|_| bad()) }
fn id(value: &JsonValue) -> Result<ScopeId, CosStoreError> { ScopeId::parse(string(value)?).map_err(Into::into) }
fn encode(value: &JsonValue) -> Result<Vec<u8>, CosStoreError> {
    let bytes = json::encode(value).map_err(|_| bad())?;
    if bytes.len() > MAX_EVENT_BYTES { return Err(CosStoreError::Invalid("Page 700 authority record exceeds its bound")); }
    Ok(bytes)
}
fn parse(bytes: &[u8]) -> Result<JsonValue, CosStoreError> {
    if bytes.len() > MAX_EVENT_BYTES { return Err(bad()); }
    json::parse(bytes).map_err(|_| bad())
}
fn scope(value: &FilingDecisionScope) -> JsonValue {
    object([("world",text(&value.world)), ("context",text(value.context.as_str())),
        ("principal",text(value.principal.as_str())), ("observation_policy",text(value.observation_policy))])
}
fn read_scope(value: &JsonValue) -> Result<FilingDecisionScope, CosStoreError> {
    Ok(FilingDecisionScope { world: WorldId::parse(field(value,"world")?).map_err(|_| bad())?,
        context:id(get(value,"context")?)?, principal:id(get(value,"principal")?)?,
        observation_policy:digest(get(value,"observation_policy")?)? })
}
fn reference(value: ContextRef) -> JsonValue {
    object([("context",text(value.context.as_str())), ("seq",number(value.seq)), ("digest",text(value.digest))])
}
fn read_reference(value: &JsonValue) -> Result<ContextRef, CosStoreError> {
    Ok(ContextRef { context:ContextId::parse(field(value,"context")?).ok_or_else(bad)?,
        seq:unsigned(get(value,"seq")?)?, digest:digest(get(value,"digest")?)? })
}
fn references(value: &[ContextRef]) -> JsonValue { JsonValue::Array(value.iter().map(|reference_| reference(*reference_)).collect()) }
fn read_references(value: &JsonValue) -> Result<Vec<ContextRef>, CosStoreError> {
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
fn read_label(value: &JsonValue) -> Result<Label, CosStoreError> {
    Ok(Label::new(array(value)?.iter().map(|value| {
        let scope = match get(value,"scope")? { JsonValue::Null => None, value => Some(id(value)?) };
        Ok(match (field(value,"kind")?,scope) {
            ("internal",None) => Restriction::Internal, ("non_public_tf",None) => Restriction::NonPublicTf,
            ("ssi",None) => Restriction::Ssi, ("shipper",Some(scope)) => Restriction::ShipperConfidential(scope),
            ("operator",Some(scope)) => Restriction::OperatorConfidential(scope), ("ceii",Some(scope)) => Restriction::Ceii(scope),
            ("restricted",Some(scope)) => Restriction::Restricted(scope), _ => return Err(bad()),
        })
    }).collect::<Result<Vec<_>,CosStoreError>>()?)?)
}
fn restrictions(value: &SourceRestrictions) -> JsonValue {
    object([("label",label(&value.label)), ("rights",JsonValue::Array(value.rights.sources().iter()
        .map(|right| object([("source",text(right.source)), ("terms",text(right.terms))])).collect()))])
}
fn read_restrictions(value: &JsonValue) -> Result<SourceRestrictions, CosStoreError> {
    Ok(SourceRestrictions { label:read_label(get(value,"label")?)?,
        rights:RightsManifest::new(array(get(value,"rights")?)?.iter().map(|row|
            Ok(SourceRights { source:digest(get(row,"source")?)?, terms:digest(get(row,"terms")?)? }))
            .collect::<Result<Vec<_>,CosStoreError>>()?)? })
}
fn availability(value: AvailabilityTime) -> JsonValue {
    match value { AvailabilityTime::Unknown => JsonValue::Null,
        AvailabilityTime::Supported(value) => JsonValue::Array(vec![number(value.earliest().unix_seconds()),number(value.latest().unix_seconds())]) }
}
fn read_availability(value: &JsonValue) -> Result<AvailabilityTime, CosStoreError> {
    if value == &JsonValue::Null { return Ok(AvailabilityTime::Unknown); }
    let values = array(value)?; if values.len() != 2 { return Err(bad()); }
    Ok(AvailabilityTime::Supported(fpline_time::SupportedTime::new(
        Instant::from_unix_seconds(integer(&values[0])?), Instant::from_unix_seconds(integer(&values[1])?))
        .map_err(|_| bad())?))
}
fn policy(value: &Option<FilingVintagePolicy>) -> JsonValue {
    match value { None => JsonValue::Null, Some(FilingVintagePolicy::AsOriginallyFiled) => text("original"),
        Some(FilingVintagePolicy::LatestAsKnownAt(at)) => object([("latest_at",number(at.unix_seconds()))]),
        Some(FilingVintagePolicy::AsUsedBy(order)) => object([("order",text(order))]),
    }
}
fn read_policy(value: &JsonValue) -> Result<Option<FilingVintagePolicy>, CosStoreError> {
    if value == &JsonValue::Null { return Ok(None); }
    if value.as_str() == Some("original") { return Ok(Some(FilingVintagePolicy::AsOriginallyFiled)); }
    if let Some(at) = value.get("latest_at") { return Ok(Some(FilingVintagePolicy::LatestAsKnownAt(Instant::from_unix_seconds(integer(at)?)))); }
    Ok(Some(FilingVintagePolicy::AsUsedBy(LegalFactId::parse(field(value,"order")?)?)))
}
fn request(value: &Page700CosRequest) -> JsonValue {
    object([("mapping",reference(value.mapping)), ("anchor",text(&value.anchor)),
        ("decided_at",number(value.decided_at.unix_seconds())), ("vintage_policy",policy(&value.vintage_policy)), ("sender",label(&value.sender))])
}
fn read_request(value: &JsonValue) -> Result<Page700CosRequest, CosStoreError> {
    Ok(Page700CosRequest { mapping:read_reference(get(value,"mapping")?)?, anchor:field(value,"anchor")?.into(),
        decided_at:Instant::from_unix_seconds(integer(get(value,"decided_at")?)?),
        vintage_policy:read_policy(get(value,"vintage_policy")?)?, sender:read_label(get(value,"sender")?)? })
}
fn read_line(value: &JsonValue) -> Result<Page700Line, CosStoreError> {
    let value = string(value)?;
    Page700Line::ALL.into_iter().find(|line| line.printed_line() == value).ok_or_else(bad)
}
pub(super) fn encode_mapping(value: &MappingEvent) -> Result<Vec<u8>, CosStoreError> {
    encode(&object([
        ("schema",text("fpline.page700-mapping/1")), ("scope",scope(&value.scope)), ("key",text(&value.key)),
        ("source",encode_source_input(&value.source)?), ("anchor",text(&value.anchor)),
        ("decided_at",number(value.decided_at.unix_seconds())), ("available",availability(value.available_to_decider)),
        ("construction",text(value.construction.as_str())), ("year",number(value.calendar_year)),
        ("utc_offset",number(value.reporting_utc_offset_seconds)),
        ("seeds",JsonValue::Array(value.seeds.iter().map(|seed|
            object([("line",text(seed.line.printed_line())), ("fact",text(seed.fact.as_str()))])).collect())),
        ("restrictions",restrictions(&value.restrictions)), ("refs",references(&value.refs)),
    ]))
}
pub(super) fn decode_mapping(bytes: &[u8]) -> Result<MappingEvent, CosStoreError> {
    let value = parse(bytes)?;
    if field(&value,"schema")? != "fpline.page700-mapping/1" { return Err(bad()); }
    let event = MappingEvent { scope:read_scope(get(&value,"scope")?)?, key:field(&value,"key")?.into(),
        source:decode_source_input(get(&value,"source")?)?, anchor:field(&value,"anchor")?.into(),
        decided_at:Instant::from_unix_seconds(integer(get(&value,"decided_at")?)?),
        available_to_decider:read_availability(get(&value,"available")?)?, construction:id(get(&value,"construction")?)?,
        calendar_year:i32::try_from(integer(get(&value,"year")?)?).map_err(|_| bad())?,
        reporting_utc_offset_seconds:i32::try_from(integer(get(&value,"utc_offset")?)?).map_err(|_| bad())?,
        seeds:array(get(&value,"seeds")?)?.iter().map(|row| Ok(Page700Seed {
            line:read_line(get(row,"line")?)?, fact:FilingFactId::parse(field(row,"fact")?)? })).collect::<Result<Vec<_>,CosStoreError>>()?,
        restrictions:read_restrictions(get(&value,"restrictions")?)?, refs:read_references(get(&value,"refs")?)? };
    check_key(&event.key)?;
    if event.seeds.len() != 7 || encode_mapping(&event)? != bytes { return Err(bad()); }
    Ok(event)
}
fn event(value: &CosEvent, roots: bool) -> JsonValue {
    let mut value_json = object([
        ("schema",text("fpline.page700-result/1")), ("scope",scope(&value.scope)), ("key",text(&value.key)),
        ("request",request(&value.request)), ("archive_digest",text(value.archive_digest)),
        ("restrictions",restrictions(&value.restrictions)), ("refs",references(&value.refs)),
    ]);
    if roots && let JsonValue::Object(fields) = &mut value_json { fields.insert("archive_root".into(),text(value.archive_root)); }
    value_json
}
pub(super) fn cos_intent(value: &CosEvent) -> Result<Vec<u8>, CosStoreError> { encode(&event(value,false)) }
pub(super) fn encode_cos(value: &CosEvent) -> Result<Vec<u8>, CosStoreError> { encode(&event(value,true)) }
pub(super) fn decode_cos(bytes: &[u8]) -> Result<CosEvent, CosStoreError> {
    let value = parse(bytes)?;
    if field(&value,"schema")? != "fpline.page700-result/1" { return Err(bad()); }
    let event = CosEvent { scope:read_scope(get(&value,"scope")?)?, key:field(&value,"key")?.into(),
        request:read_request(get(&value,"request")?)?, archive_digest:digest(get(&value,"archive_digest")?)?,
        archive_root:digest(get(&value,"archive_root")?)?, restrictions:read_restrictions(get(&value,"restrictions")?)?,
        refs:read_references(get(&value,"refs")?)? };
    check_key(&event.key)?;
    if encode_cos(&event)? != bytes { return Err(bad()); }
    Ok(event)
}

pub(super) fn archive(scope_: &FilingDecisionScope, mapping: &MappingEvent,
    request_: &Page700CosRequest, view: &CostOfServiceView,
) -> Result<Vec<u8>, CosStoreError> {
    let money = |value: fpline_money::Money| object([("currency",text("USD")),("minor",text(value.minor()))]);
    let components = Page700Line::ALL.into_iter().map(|line| {
        let component = &view.components()[&line];
        let selection = component.selection(); let fact = selection.fact();
        object([("line",text(line.printed_line())), ("fact",text(fact.id().as_str())),
            ("filing_id",text(fact.filing_id().as_str())), ("filing_act",text(fact.filing_act())),
            ("source_sha256",text(fact.source_sha256().to_hex())), ("raw_token",text(fact.raw_token())),
            ("selection_digest",text(selection.selection_digest())), ("admission_witness",text(selection.admission_witness())),
            ("material_sources",JsonValue::Array(selection.material_source_sha256s().iter().map(|source| text(source.to_hex())).collect())),
            ("amount",money(component.amount())),
        ])
    }).collect();
    encode(&object([
        ("schema",text("fpline.cost-of-service/1")), ("scope",scope(scope_)), ("request",request(request_)),
        ("mapping_admission",text(mapping.digest()?)), ("mapping_sha256",text(mapping.source.raw.source_sha256.to_hex())),
        ("rules_version",text(view.rules().spec().rules_version.as_str())), ("construction",text(view.rules().spec().construction.as_str())),
        ("calendar_year",number(view.rules().spec().calendar_year)),
        ("reporting_utc_offset_seconds",number(view.rules().spec().reporting_utc_offset_seconds)),
        ("rules_fingerprint",text(view.rules().fingerprint())), ("calculation_fingerprint",text(view.fingerprint())),
        ("components",JsonValue::Array(components)), ("computed_total",money(view.computed_total())),
        ("filed_total",money(view.filed_total())), ("residual",money(view.residual())),
        ("status",text(view.status().as_str())), ("production_gate",text("not_evaluated")), ("row_oracle",text("not_evaluated")),
    ]))
}
