//! Canonical retained admission metadata. Decoding never grants source rights.
use super::*;
use fpline_claim::{Label, Restriction, RightsManifest, ScopeId, SourceRights, SourceSha256};
use fpline_core::WorldId;
use fpline_envelope::json;
use fpline_filing::{admission::{ExtractionCoordinate, ExtractionProvenance, PeriodConvention}, mapping::MemberRole};
use crate::harvest_store::{decode_source_input, encode_source_input};

const SCHEMA: &str = "fpline.admitted-filing/1";
const MATERIAL_SCHEMA: &str = "fpline.admitted-filing/2";
fn bad() -> FilingStoreError { FilingStoreError::Integrity("invalid canonical typed filing admission") }
fn object<const N: usize>(fields: [(&str, JsonValue); N]) -> JsonValue {
    JsonValue::Object(fields.into_iter().map(|(k,v)| (k.into(),v)).collect())
}
fn text(value: impl ToString) -> JsonValue { JsonValue::string(value.to_string()) }
fn number(value: impl ToString) -> JsonValue { JsonValue::Number(value.to_string()) }
fn maybe<'a, T>(value: Option<&'a T>, encode: impl FnOnce(&'a T) -> JsonValue) -> JsonValue { value.map_or(JsonValue::Null, encode) }
fn get<'a>(value: &'a JsonValue, key: &str) -> Result<&'a JsonValue, FilingStoreError> { value.get(key).ok_or_else(bad) }
fn string(value: &JsonValue) -> Result<&str, FilingStoreError> { value.as_str().filter(|s| s.len() <= 8192).ok_or_else(bad) }
fn field<'a>(value: &'a JsonValue, key: &str) -> Result<&'a str, FilingStoreError> { string(get(value,key)?) }
fn array(value: &JsonValue) -> Result<&[JsonValue], FilingStoreError> {
    match value { JsonValue::Array(v) if v.len() <= 4096 => Ok(v), _ => Err(bad()) }
}
fn integer(value: &JsonValue) -> Result<i64, FilingStoreError> {
    match value { JsonValue::Number(s) => { let n: i64 = s.parse().map_err(|_| bad())?;
        if n.to_string() != *s { return Err(bad()); } Ok(n) }, _ => Err(bad()) }
}
fn unsigned(value: &JsonValue) -> Result<u64, FilingStoreError> {
    match value { JsonValue::Number(s) => { let n: u64 = s.parse().map_err(|_| bad())?;
        if n.to_string() != *s { return Err(bad()); } Ok(n) }, _ => Err(bad()) }
}
fn digest(value: &JsonValue) -> Result<Digest, FilingStoreError> { Digest::parse_hex(string(value)?).map_err(|_| bad()) }
fn dig(value: &JsonValue, key: &str) -> Result<Digest, FilingStoreError> { digest(get(value,key)?) }
fn optional<T>(value: &JsonValue, decode: impl FnOnce(&JsonValue) -> Result<T,FilingStoreError>) -> Result<Option<T>,FilingStoreError> {
    if value == &JsonValue::Null { Ok(None) } else { decode(value).map(Some) }
}
fn id(value: &JsonValue) -> Result<ScopeId,FilingStoreError> { ScopeId::parse(string(value)?).map_err(Into::into) }
fn source_sha(value: &JsonValue) -> Result<SourceSha256,FilingStoreError> { SourceSha256::parse_hex(string(value)?).map_err(Into::into) }
fn supported(value: SupportedTime) -> JsonValue { JsonValue::Array(vec![number(value.earliest().unix_seconds()), number(value.latest().unix_seconds())]) }
fn read_supported(value: &JsonValue) -> Result<SupportedTime,FilingStoreError> {
    let row = array(value)?; if row.len() != 2 { return Err(bad()); }
    SupportedTime::new(Instant::from_unix_seconds(integer(&row[0])?), Instant::from_unix_seconds(integer(&row[1])?)).map_err(|_| bad())
}
fn availability(value: AvailabilityTime) -> JsonValue {
    match value { AvailabilityTime::Unknown => JsonValue::Null, AvailabilityTime::Supported(t) => supported(t) }
}
fn read_availability(value: &JsonValue) -> Result<AvailabilityTime,FilingStoreError> {
    optional(value,read_supported).map(|t| t.map_or(AvailabilityTime::Unknown,AvailabilityTime::Supported))
}
fn scope(value: &FilingDecisionScope) -> JsonValue {
    object([("world",text(&value.world)), ("context",text(value.context.as_str())),
        ("principal",text(value.principal.as_str())), ("observation_policy",text(value.observation_policy))])
}
fn read_scope(value: &JsonValue) -> Result<FilingDecisionScope,FilingStoreError> {
    Ok(FilingDecisionScope { world: WorldId::parse(field(value,"world")?).map_err(|_| bad())?,
        context:id(get(value,"context")?)?, principal:id(get(value,"principal")?)?, observation_policy:dig(value,"observation_policy")? })
}
fn reference(value: &ContextRef) -> JsonValue { object([("context",text(value.context.as_str())), ("seq",number(value.seq)), ("digest",text(value.digest))]) }
fn read_reference(value: &JsonValue) -> Result<ContextRef,FilingStoreError> {
    let context = ContextId::parse(field(value,"context")?).ok_or_else(bad)?;
    Ok(ContextRef { context, seq:unsigned(get(value,"seq")?)?, digest:dig(value,"digest")? })
}
fn source(value: &RetainedFilingSource) -> JsonValue {
    object([("request",text(value.raw.request_id)), ("sha256",text(value.raw.source_sha256.to_hex())),
        ("root",text(value.raw.cas_root)), ("content",text(value.raw.content_digest)), ("committed",reference(&value.committed))])
}
fn read_source(value: &JsonValue) -> Result<RetainedFilingSource,FilingStoreError> {
    Ok(RetainedFilingSource { raw:RawHandle { request_id:dig(value,"request")?, source_sha256:source_sha(get(value,"sha256")?)?,
        cas_root:dig(value,"root")?, content_digest:dig(value,"content")? }, committed:read_reference(get(value,"committed")?)? })
}
fn restrictions(value: &SourceRestrictions) -> JsonValue {
    let label = JsonValue::Array(value.label.restrictions().iter().map(|r| {
        let (kind,scope) = match r {
            Restriction::Internal => ("internal",None), Restriction::NonPublicTf => ("non_public_tf",None),
            Restriction::Ssi => ("ssi",None), Restriction::ShipperConfidential(s) => ("shipper",Some(s)),
            Restriction::OperatorConfidential(s) => ("operator",Some(s)), Restriction::Ceii(s) => ("ceii",Some(s)),
            Restriction::Restricted(s) => ("restricted",Some(s)),
        };
        object([("kind",text(kind)), ("scope",maybe(scope,|s| text(s.as_str())))])
    }).collect());
    let rights = JsonValue::Array(value.rights.sources().iter().map(|r| object([("source",text(r.source)), ("terms",text(r.terms))])).collect());
    object([("label",label), ("rights",rights)])
}
fn read_restrictions(value: &JsonValue) -> Result<SourceRestrictions,FilingStoreError> {
    let label = Label::new(array(get(value,"label")?)?.iter().map(|v| {
        let scope = optional(get(v,"scope")?,id)?;
        Ok(match (field(v,"kind")?,scope) {
            ("internal",None) => Restriction::Internal, ("non_public_tf",None) => Restriction::NonPublicTf,
            ("ssi",None) => Restriction::Ssi, ("shipper",Some(s)) => Restriction::ShipperConfidential(s),
            ("operator",Some(s)) => Restriction::OperatorConfidential(s), ("ceii",Some(s)) => Restriction::Ceii(s),
            ("restricted",Some(s)) => Restriction::Restricted(s), _ => return Err(bad()),
        })
    }).collect::<Result<Vec<_>,FilingStoreError>>()?)?;
    let rights = RightsManifest::new(array(get(value,"rights")?)?.iter().map(|v| Ok(SourceRights { source:dig(v,"source")?, terms:dig(v,"terms")? }))
        .collect::<Result<Vec<_>,FilingStoreError>>()?)?;
    Ok(SourceRestrictions { label,rights })
}
fn disclosure(value: &RecordDisclosure) -> JsonValue {
    let existence = match &value.existence { Existence::ContentOnly => JsonValue::Null,
        Existence::Under(label) => restrictions(&SourceRestrictions { label:label.clone(),rights:RightsManifest::new([]).expect("empty rights") }) };
    object([("world",text(&value.world)),("digest",text(value.digest)),("existence",existence),
        ("restrictions",restrictions(&SourceRestrictions { label:value.label.clone(),rights:value.rights.clone() }))])
}
fn read_disclosure(value: &JsonValue) -> Result<RecordDisclosure,FilingStoreError> {
    let retained = read_restrictions(get(value,"restrictions")?)?;
    let existence = match optional(get(value,"existence")?,read_restrictions)? {
        None => Existence::ContentOnly,
        Some(visible) if visible.rights.sources().is_empty() => Existence::Under(visible.label),
        _ => return Err(bad()),
    };
    Ok(RecordDisclosure { world:WorldId::parse(field(value,"world")?).map_err(|_| bad())?,digest:dig(value,"digest")?,
        label:retained.label,rights:retained.rights,existence })
}
fn event(value: &Event, roots: bool) -> Result<JsonValue, FilingStoreError> {
    let mut result = object([
        ("schema",text(if value.material.is_some() { MATERIAL_SCHEMA } else { SCHEMA })),
        ("scope",scope(&value.scope)), ("key",text(&value.key)),
        ("fact",text(value.fact.as_str())), ("act",text(value.act)),
        ("fact_disclosure",disclosure(&value.fact_disclosure)), ("act_disclosure",disclosure(&value.act_disclosure)),
        ("previous_fact",maybe(value.previous_fact.as_ref(),|v| text(v.as_str()))),
        ("previous_act",maybe(value.previous_act.as_ref(),text)),
        ("replaces",maybe(value.replaces.as_ref(),|v| text(v.as_str()))),
        ("source",source(&value.source)), ("witness",source(&value.evidence.witness)),
        ("available",availability(value.evidence.available_to_decider)),
        ("public_at",maybe(value.evidence.public_at.as_ref(),|v| supported(*v))),
        ("restrictions",restrictions(&value.restrictions)), ("provenance",value.provenance.clone()),
        ("source_refs",JsonValue::Array(value.source_refs.iter().map(reference).collect())),
        ("refs",JsonValue::Array(value.refs.iter().map(reference).collect())),
    ]);
    if roots && let JsonValue::Object(ref mut fields) = result {
        fields.insert("fact_root".into(),text(value.fact_root)); fields.insert("act_root".into(),text(value.act_root));
        if let Some(binding) = &value.material_binding {
            fields.insert("material_binding".into(), text(binding.iter().map(|b| format!("{b:02x}")).collect::<String>()));
        }
    }
    if let Some(inputs) = &value.material
        && let JsonValue::Object(ref mut fields) = result {
        fields.insert("material".into(),JsonValue::Array(inputs.iter().map(encode_source_input)
            .collect::<Result<Vec<_>, _>>()?));
    }
    Ok(result)
}
pub(super) fn intent(value: &Event) -> Result<Vec<u8>,FilingStoreError> {
    let mut encoded = event(value,false)?;
    if let Some(binding) = &value.material_binding {
        let cut = material_binding_reference(binding)?;
        // A fresh permission check may have a newer audit time or policy fence.
        // Retain source/witness identities, joined restrictions and predecessors.
        if let JsonValue::Object(ref mut fields) = encoded {
            fields.insert("refs".into(), JsonValue::Array(value.refs.iter()
                .filter(|r| **r != cut || value.source_refs.contains(*r)).map(reference).collect()));
        }
    }
    json::encode(&encoded).map_err(|_| bad())
}
pub(super) fn encode(value: &Event) -> Result<Vec<u8>,FilingStoreError> { json::encode(&event(value,true)?).map_err(|_| bad()) }
pub(super) fn decode(bytes: &[u8]) -> Result<Event,FilingStoreError> {
    let value = json::parse(bytes).map_err(|_| bad())?;
    let material = match field(&value,"schema")? {
        SCHEMA => None,
        MATERIAL_SCHEMA => {
            let inputs = array(get(&value,"material")?)?;
            if inputs.len() != 2 { return Err(bad()); }
            Some([decode_source_input(&inputs[0])?,decode_source_input(&inputs[1])?])
        }
        _ => return Err(bad()),
    };
    let read_fact = |v: &JsonValue| -> Result<FilingFactId,FilingStoreError> { FilingFactId::parse(string(v)?).map_err(Into::into) };
    let read_act = |v: &JsonValue| -> Result<LegalFactId,FilingStoreError> { LegalFactId::parse(string(v)?).map_err(Into::into) };
    let result = Event { scope:read_scope(get(&value,"scope")?)?, key:field(&value,"key")?.into(),
        fact:read_fact(get(&value,"fact")?)?, fact_root:dig(&value,"fact_root")?,fact_disclosure:read_disclosure(get(&value,"fact_disclosure")?)?,
        act:read_act(get(&value,"act")?)?, act_root:dig(&value,"act_root")?,act_disclosure:read_disclosure(get(&value,"act_disclosure")?)?,
        previous_fact:optional(get(&value,"previous_fact")?,read_fact)?, previous_act:optional(get(&value,"previous_act")?,read_act)?,
        replaces:optional(get(&value,"replaces")?,read_fact)?, source:read_source(get(&value,"source")?)?,
        evidence:FilingAvailabilityEvidence { witness:read_source(get(&value,"witness")?)?, available_to_decider:read_availability(get(&value,"available")?)?,
            public_at:optional(get(&value,"public_at")?,read_supported)? },
        restrictions:read_restrictions(get(&value,"restrictions")?)?, material, provenance:get(&value,"provenance")?.clone(),
        source_refs:array(get(&value,"source_refs")?)?.iter().map(read_reference).collect::<Result<Vec<_>,_>>()?,
        refs:array(get(&value,"refs")?)?.iter().map(read_reference).collect::<Result<Vec<_>,_>>()?,
        material_binding: value.get("material_binding").map(read_binding).transpose()? };
    if result.material.is_some() && result.material_binding.is_some() { return Err(bad()); }
    if result.key.is_empty() || result.key.len() > 1024 || encode(&result)? != bytes { return Err(bad()); }
    provenance_binding(&result.provenance)?;
    Ok(result)
}

fn read_binding(value: &JsonValue) -> Result<Vec<u8>,FilingStoreError> {
    let text = value.as_str().filter(|s| !s.is_empty() && s.len() <= 512 * 1024 && s.len().is_multiple_of(2)).ok_or_else(bad)?;
    if !text.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)) { return Err(bad()); }
    text.as_bytes().chunks_exact(2).map(|pair| {
        let digit = |b: u8| if b.is_ascii_digit() { b - b'0' } else { b - b'a' + 10 };
        Ok(digit(pair[0]) * 16 + digit(pair[1]))
    }).collect()
}

fn range(value: &std::ops::Range<usize>) -> JsonValue { JsonValue::Array(vec![number(value.start),number(value.end)]) }
fn sha(value: [u8;32]) -> JsonValue { text(Digest::from_bytes(value)) }
pub(super) fn provenance(value: &ExtractionProvenance) -> JsonValue {
    use fpline_claim::FilingForm;
    let form = match &value.address.form { FilingForm::Form2 => text("2"), FilingForm::Form2A => text("2-A"),
        FilingForm::Form3Q => text("3-Q"), FilingForm::Form6 => text("6"), FilingForm::Form6Q => text("6-Q"),
        FilingForm::Cer(s) => object([("cer",text(s.as_str()))]), FilingForm::Other(s) => object([("other",text(s.as_str()))]) };
    let coordinate = match &value.coordinate {
        ExtractionCoordinate::Xbrl { locator,context,unit_ref,decimals,precision } => object([
            ("kind",text("xbrl")), ("document_sha256",sha(locator.document_sha256)), ("element_path",text(&locator.element_path)),
            ("byte_range",range(&locator.byte_range)), ("node_index",number(locator.node_index)), ("context",text(context)),
            ("unit_ref",maybe(unit_ref.as_ref(),text)), ("decimals",maybe(decimals.as_ref(),text)), ("precision",maybe(precision.as_ref(),text)),
        ]),
        ExtractionCoordinate::Dbf { table,record_index,record_byte_range,field_index,field_name,byte_range,declared_decimal_count,memo_sha256 } => object([
            ("kind",text("dbf")), ("table",text(table)), ("record_index",number(record_index)), ("record_range",range(record_byte_range)),
            ("field_index",number(field_index)), ("field",text(field_name)), ("byte_range",range(byte_range)),
            ("decimal_count",number(declared_decimal_count)), ("memo_sha256",maybe(memo_sha256.as_ref(),|v| sha(*v))),
        ]),
    };
    let convention = match value.period_convention { PeriodConvention::RequireTimezone => text("require_timezone"),
        PeriodConvention::FixedOffset { minutes_east_of_utc,authority } => object([
            ("minutes_east_of_utc",number(minutes_east_of_utc)), ("authority",text(authority.to_hex()))]) };
    object([
        ("schema",text("fpline.extracted-filing-provenance/1")), ("source_sha256",text(value.source_sha256.to_hex())),
        ("mapping_sha256",sha(value.mapping_sha256)), ("parser",text(value.parser.parser.as_str())),
        ("parser_version",text(value.parser.parser_version.as_str())), ("rule",text(&value.rule_id)),
        ("address",object([("form",form), ("page",text(&value.address.page)), ("line",text(&value.address.line)), ("column",text(&value.address.column))])),
        ("coordinate",coordinate), ("member_role",text(match value.member_role { MemberRole::Reported => "reported", MemberRole::Member => "member", MemberRole::Total => "total" })),
        ("attributes",JsonValue::Object(value.attributes.iter().map(|(k,v)| (k.clone(),text(v))).collect())),
        ("mapping_authority",text(&value.mapping_authority)), ("mapping_effective_on",maybe(value.mapping_effective_on.as_ref(),text)),
        ("period_convention",convention), ("respondent_authority",maybe(value.respondent_authority.as_ref(),|v| text(v.to_hex()))),
    ])
}
pub(super) fn provenance_binding(value: &JsonValue) -> Result<(SourceSha256,FilingExtraction),FilingStoreError> {
    if field(value,"schema")? != "fpline.extracted-filing-provenance/1" { return Err(bad()); }
    Ok((source_sha(get(value,"source_sha256")?)?, FilingExtraction { parser:id(get(value,"parser")?)?, parser_version:id(get(value,"parser_version")?)? }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> Event {
        let world = WorldId::parse("shp.fixture").unwrap();
        let restrictions = SourceRestrictions { label:Label::public(),rights:RightsManifest::new([]).unwrap() };
        let fact_digest = hash(b"synthetic codec fact");
        let act_digest = hash(b"synthetic codec act");
        let captured = RetainedFilingSource { raw:RawHandle { request_id:hash(b"synthetic request"),
            source_sha256:SourceSha256::parse_hex(&hash(b"synthetic source").to_hex()).unwrap(),
            cas_root:hash(b"synthetic source root"),content_digest:hash(b"synthetic bytes") },
            committed:ContextRef { context:ContextId::CellSrc,seq:2,digest:hash(b"synthetic source batch") } };
        let header = |digest| RecordDisclosure { world:world.clone(),label:Label::public(),rights:RightsManifest::new([]).unwrap(),
            existence:Existence::ContentOnly,digest };
        let provenance = object([("schema",text("fpline.extracted-filing-provenance/1")),
            ("source_sha256",text(captured.raw.source_sha256.to_hex())),("parser",text("synthetic")),("parser_version",text("v1"))]);
        Event { scope:FilingDecisionScope { world:world.clone(),context:ScopeId::parse("CELL-FIL").unwrap(),
            principal:ScopeId::parse("reader").unwrap(),observation_policy:hash(b"synthetic policy") },key:"bounded-codec".into(),
            fact:FilingFactId::parse(&format!("ff_{fact_digest}")).unwrap(),fact_root:hash(b"fact root"),fact_disclosure:header(fact_digest),
            act:LegalFactId::parse(&format!("lf_{act_digest}")).unwrap(),act_root:hash(b"act root"),act_disclosure:header(act_digest),
            previous_fact:None,previous_act:None,replaces:None,source:captured.clone(),
            evidence:FilingAvailabilityEvidence { witness:captured.clone(),available_to_decider:AvailabilityTime::Unknown,public_at:None },
            restrictions,material:None,source_refs:vec![captured.committed],provenance,refs:vec![captured.committed],material_binding:None }
    }

    #[test]
    fn fresh_admission_checks_decoder_bounds_and_history_capacity() {
        let mut value = fixture();
        assert!(preflight_fresh_event(&value,MAX_EVENTS-1).is_ok());
        assert!(preflight_fresh_event(&value,MAX_EVENTS).is_err());
        // Existing records remain decodable at capacity; prepare returns the
        // retained receipt before invoking this fresh-admission preflight.
        assert_eq!(decode(&encode(&value).unwrap()).unwrap().input_digest().unwrap(),value.input_digest().unwrap());
        value.refs.resize(4096,value.source.committed);
        assert!(preflight_fresh_event(&value,0).is_ok());
        value.refs.push(value.source.committed);
        assert!(encode(&value).is_ok());
        assert!(preflight_fresh_event(&value,0).is_err());
        value.refs.truncate(1);
        value.source_refs.resize(4097,value.source.committed);
        assert!(preflight_fresh_event(&value,0).is_err());
        value.source_refs.truncate(1);
        value.key = "x".repeat(1025);
        assert!(encode(&value).is_ok());
        assert!(preflight_fresh_event(&value,0).is_err());
    }

    #[test]
    fn material_events_are_versioned_without_rewriting_legacy_intents() {
        let mut value = fixture();
        let legacy = encode(&value).unwrap();
        let legacy_intent = value.input_digest().unwrap();
        let parsed = json::parse(&legacy).unwrap();
        assert_eq!(parsed.get("schema").and_then(JsonValue::as_str),Some(SCHEMA));
        assert!(parsed.get("material").is_none());
        let source = RetainedSourceInput { raw:value.source.raw.clone(),committed:value.source.committed,
            world:value.scope.world.clone(),restrictions:value.restrictions.clone(),material:None };
        value.material = Some([source.clone(),source]);
        let retained = encode(&value).unwrap();
        assert_ne!(value.input_digest().unwrap(),legacy_intent);
        assert_eq!(decode(&retained).unwrap().material,value.material);
        let mut downgrade = json::parse(&retained).unwrap();
        if let JsonValue::Object(ref mut fields) = downgrade { fields.insert("schema".into(),text(SCHEMA)); }
        assert!(decode(&json::encode(&downgrade).unwrap()).is_err());
        assert_eq!(encode(&decode(&legacy).unwrap()).unwrap(),legacy);
        assert_eq!(decode(&legacy).unwrap().input_digest().unwrap(),legacy_intent);
    }
}
