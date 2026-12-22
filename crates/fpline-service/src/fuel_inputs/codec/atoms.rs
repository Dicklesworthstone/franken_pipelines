//! Bounded canonical field encodings shared within this declaration version.
use super::*;
use fpline_claim::{
    FilingAdmission, FilingDecisionScope, FilingDimensionValue, FilingQName,
    FilingVintagePolicy, Label, LegalFactId, QueryCut, Restriction,
    RightsManifest, ScopeId, SourceRestrictions, SourceRights, SourceSha256,
    MAX_LABEL_RESTRICTIONS, MAX_RIGHTS_SOURCES,
};
use fpline_core::{BasisId, WorldId};
use fpline_time::{AvailabilityTime, Instant, SupportedTime, TimeInterval};
use fpline_units::{BasisDefinition, BasisRow, BtuDef, Rational, RuntimeId, Source, Unit};

pub(crate) const MAX_TEXT: usize = 4096;
const MAX_DIMENSIONS: usize = 256;

pub(crate) fn object<const N: usize>(values: [(&str, JsonValue); N]) -> JsonValue {
    JsonValue::Object(values.into_iter().map(|(key, value)| (key.into(), value)).collect())
}
pub(crate) fn text(value: impl ToString) -> JsonValue { JsonValue::string(value.to_string()) }
pub(crate) fn number(value: impl ToString) -> JsonValue { JsonValue::Number(value.to_string()) }
pub(crate) fn bounded_text(value: &str) -> Result<JsonValue, FuelInputError> {
    if value.is_empty() || value.len() > MAX_TEXT { return Err(bad()); }
    Ok(text(value))
}
pub(crate) fn get<'a>(value: &'a JsonValue, key: &str) -> Result<&'a JsonValue, FuelInputError> {
    value.get(key).ok_or_else(bad)
}
pub(crate) fn fields(value: &JsonValue, keys: &[&str]) -> Result<(), FuelInputError> {
    let JsonValue::Object(values) = value else { return Err(bad()); };
    if values.len() != keys.len() || keys.iter().any(|key| !values.contains_key(*key)) { return Err(bad()); }
    Ok(())
}
pub(crate) fn string(value: &JsonValue) -> Result<&str, FuelInputError> {
    value.as_str().filter(|text| !text.is_empty() && text.len() <= MAX_TEXT).ok_or_else(bad)
}
pub(crate) fn field<'a>(value: &'a JsonValue, key: &str) -> Result<&'a str, FuelInputError> {
    string(get(value, key)?)
}
pub(crate) fn array(value: &JsonValue, limit: usize) -> Result<&[JsonValue], FuelInputError> {
    match value { JsonValue::Array(values) if values.len() <= limit => Ok(values), _ => Err(bad()) }
}
pub(crate) fn integer(value: &JsonValue) -> Result<i64, FuelInputError> {
    let JsonValue::Number(token) = value else { return Err(bad()); };
    let parsed: i64 = token.parse().map_err(|_| bad())?;
    if parsed.to_string() != *token { return Err(bad()); }
    Ok(parsed)
}
pub(crate) fn unsigned(value: &JsonValue) -> Result<u64, FuelInputError> {
    let JsonValue::Number(token) = value else { return Err(bad()); };
    let parsed: u64 = token.parse().map_err(|_| bad())?;
    if parsed.to_string() != *token { return Err(bad()); }
    Ok(parsed)
}
pub(crate) fn i32_value(value: &JsonValue) -> Result<i32, FuelInputError> {
    i32::try_from(integer(value)?).map_err(|_| bad())
}
pub(crate) fn u32_value(value: &JsonValue) -> Result<u32, FuelInputError> {
    u32::try_from(unsigned(value)?).map_err(|_| bad())
}
pub(crate) fn digest(value: &JsonValue) -> Result<Digest, FuelInputError> {
    Digest::parse_hex(string(value)?).map_err(|_| bad())
}
pub(crate) fn source(value: &JsonValue) -> Result<SourceSha256, FuelInputError> {
    SourceSha256::parse_hex(string(value)?).map_err(|_| bad())
}
pub(crate) fn id(value: &JsonValue) -> Result<ScopeId, FuelInputError> {
    ScopeId::parse(string(value)?).map_err(|_| bad())
}
pub(crate) fn optional<T>(value: &JsonValue, read: impl FnOnce(&JsonValue) -> Result<T, FuelInputError>)
    -> Result<Option<T>, FuelInputError>
{
    if *value == JsonValue::Null { Ok(None) } else { read(value).map(Some) }
}
pub(crate) fn encode_optional<T>(value: Option<&T>, encode: impl FnOnce(&T) -> Result<JsonValue, FuelInputError>)
    -> Result<JsonValue, FuelInputError>
{
    value.map(encode).transpose().map(|value| value.unwrap_or(JsonValue::Null))
}
pub(crate) fn rows<T>(values: impl IntoIterator<Item = T>, limit: usize,
    mut encode: impl FnMut(T) -> Result<JsonValue, FuelInputError>) -> Result<JsonValue, FuelInputError>
{
    let mut result = Vec::new();
    let mut bytes = 2usize;
    for value in values {
        if result.len() == limit { return Err(bad()); }
        let row = encode(value)?;
        bytes = bytes.checked_add(json::encode(&row).map_err(|_| bad())?.len() + 1).ok_or_else(bad)?;
        if bytes > MAX_CROSS_SCHEDULE_DECLARATION_BYTES { return Err(bad()); }
        result.push(row);
    }
    Ok(JsonValue::Array(result))
}
pub(crate) fn unique<T: Ord>(value: &JsonValue, limit: usize,
    read: impl Fn(&JsonValue) -> Result<T, FuelInputError>) -> Result<BTreeSet<T>, FuelInputError>
{
    let mut result = BTreeSet::new();
    for row in array(value, limit)? { if !result.insert(read(row)?) { return Err(bad()); } }
    Ok(result)
}
pub(crate) fn sorted<T, K: Ord>(values: &[T], limit: usize, key: impl Fn(&T) -> K)
    -> Result<Vec<&T>, FuelInputError>
{
    if values.len() > limit { return Err(bad()); }
    let mut result: Vec<_> = values.iter().collect();
    result.sort_by_key(|value| key(value));
    if result.windows(2).any(|pair| key(pair[0]) == key(pair[1])) { return Err(bad()); }
    Ok(result)
}

pub(crate) fn label(value: &Label) -> Result<JsonValue, FuelInputError> {
    rows(value.restrictions(), MAX_LABEL_RESTRICTIONS, |restriction| {
        let (kind, scope) = match restriction {
            Restriction::Internal => ("internal", None), Restriction::NonPublicTf => ("non_public_tf", None),
            Restriction::Ssi => ("ssi", None), Restriction::ShipperConfidential(scope) => ("shipper", Some(scope)),
            Restriction::OperatorConfidential(scope) => ("operator", Some(scope)), Restriction::Ceii(scope) => ("ceii", Some(scope)),
            Restriction::Restricted(scope) => ("restricted", Some(scope)),
        };
        Ok(object([("kind", text(kind)), ("scope", scope.map_or(JsonValue::Null, |scope| text(scope.as_str())))]))
    })
}
pub(crate) fn read_label(value: &JsonValue) -> Result<Label, FuelInputError> {
    let values = unique(value, MAX_LABEL_RESTRICTIONS, |row| {
        fields(row, &["kind", "scope"])?;
        Ok(match (field(row, "kind")?, optional(get(row, "scope")?, id)?) {
            ("internal", None) => Restriction::Internal, ("non_public_tf", None) => Restriction::NonPublicTf,
            ("ssi", None) => Restriction::Ssi, ("shipper", Some(scope)) => Restriction::ShipperConfidential(scope),
            ("operator", Some(scope)) => Restriction::OperatorConfidential(scope), ("ceii", Some(scope)) => Restriction::Ceii(scope),
            ("restricted", Some(scope)) => Restriction::Restricted(scope), _ => return Err(bad()),
        })
    })?;
    Label::new(values).map_err(|_| bad())
}
pub(crate) fn restrictions(value: &SourceRestrictions) -> Result<JsonValue, FuelInputError> {
    Ok(object([("label", label(&value.label)?),
        ("rights", rows(value.rights.sources(), MAX_RIGHTS_SOURCES, |right|
            Ok(object([("source", text(right.source)), ("terms", text(right.terms))])))?)]))
}
pub(crate) fn read_restrictions(value: &JsonValue) -> Result<SourceRestrictions, FuelInputError> {
    fields(value, &["label", "rights"])?;
    let rights = unique(get(value, "rights")?, MAX_RIGHTS_SOURCES, |row| {
        fields(row, &["source", "terms"])?;
        Ok(SourceRights { source: digest(get(row, "source")?)?, terms: digest(get(row, "terms")?)? })
    })?;
    Ok(SourceRestrictions { label: read_label(get(value, "label")?)?,
        rights: RightsManifest::new(rights).map_err(|_| bad())? })
}
pub(crate) fn availability(value: AvailabilityTime) -> JsonValue {
    match value {
        AvailabilityTime::Unknown => JsonValue::Null,
        AvailabilityTime::Supported(at) => JsonValue::Array(vec![number(at.earliest().unix_seconds()), number(at.latest().unix_seconds())]),
    }
}
pub(crate) fn read_availability(value: &JsonValue) -> Result<AvailabilityTime, FuelInputError> {
    if *value == JsonValue::Null { return Ok(AvailabilityTime::Unknown); }
    let values = array(value, 2)?;
    if values.len() != 2 { return Err(bad()); }
    Ok(AvailabilityTime::Supported(SupportedTime::new(Instant::from_unix_seconds(integer(&values[0])?),
        Instant::from_unix_seconds(integer(&values[1])?)).map_err(|_| bad())?))
}
pub(crate) fn admission(value: &FilingAdmission) -> Result<JsonValue, FuelInputError> {
    value.fingerprint().map_err(|_| bad())?;
    Ok(object([("sequence", number(value.sequence)), ("ordinal", number(value.ordinal)),
        ("available", availability(value.available_to_decider)), ("witness", text(value.witness)),
        ("restrictions", restrictions(&value.restrictions)?)]))
}
pub(crate) fn read_admission(value: &JsonValue) -> Result<FilingAdmission, FuelInputError> {
    fields(value, &["sequence", "ordinal", "available", "witness", "restrictions"])?;
    let result = FilingAdmission { sequence: unsigned(get(value, "sequence")?)?, ordinal: u32_value(get(value, "ordinal")?)?,
        available_to_decider: read_availability(get(value, "available")?)?, witness: digest(get(value, "witness")?)?,
        restrictions: read_restrictions(get(value, "restrictions")?)? };
    result.fingerprint().map_err(|_| bad())?;
    Ok(result)
}
pub(crate) fn scope(value: &FilingDecisionScope) -> JsonValue {
    object([("world", text(&value.world)), ("context", text(value.context.as_str())),
        ("principal", text(value.principal.as_str())), ("observation_policy", text(value.observation_policy))])
}
pub(crate) fn read_scope(value: &JsonValue) -> Result<FilingDecisionScope, FuelInputError> {
    fields(value, &["world", "context", "principal", "observation_policy"])?;
    Ok(FilingDecisionScope { world: WorldId::parse(field(value, "world")?).map_err(|_| bad())?,
        context: id(get(value, "context")?)?, principal: id(get(value, "principal")?)?,
        observation_policy: digest(get(value, "observation_policy")?)? })
}
pub(crate) fn cut(value: &QueryCut) -> JsonValue {
    object([("anchor", text(value.anchor().as_str())), ("sequence", number(value.sequence())),
        ("at", number(value.at().unix_seconds()))])
}
pub(crate) fn read_cut(value: &JsonValue) -> Result<QueryCut, FuelInputError> {
    fields(value, &["anchor", "sequence", "at"])?;
    QueryCut::new(RuntimeId::parse(field(value, "anchor")?).map_err(|_| bad())?, unsigned(get(value, "sequence")?)?,
        Instant::from_unix_seconds(integer(get(value, "at")?)?)).map_err(|_| bad())
}
pub(crate) fn policy(value: &FilingVintagePolicy) -> JsonValue {
    match value {
        FilingVintagePolicy::AsOriginallyFiled => text("original"),
        FilingVintagePolicy::LatestAsKnownAt(at) => object([("latest_at", number(at.unix_seconds()))]),
        FilingVintagePolicy::AsUsedBy(order) => object([("order", text(order))]),
    }
}
pub(crate) fn read_policy(value: &JsonValue) -> Result<FilingVintagePolicy, FuelInputError> {
    if value.as_str() == Some("original") { return Ok(FilingVintagePolicy::AsOriginallyFiled); }
    if let Some(at) = value.get("latest_at") {
        fields(value, &["latest_at"])?;
        return Ok(FilingVintagePolicy::LatestAsKnownAt(Instant::from_unix_seconds(integer(at)?)));
    }
    fields(value, &["order"])?;
    Ok(FilingVintagePolicy::AsUsedBy(LegalFactId::parse(field(value, "order")?).map_err(|_| bad())?))
}
pub(crate) fn interval(value: TimeInterval) -> JsonValue {
    JsonValue::Array(vec![number(value.start().unix_seconds()), number(value.end().unix_seconds())])
}
pub(crate) fn read_interval(value: &JsonValue) -> Result<TimeInterval, FuelInputError> {
    let values = array(value, 2)?;
    if values.len() != 2 { return Err(bad()); }
    TimeInterval::new(Instant::from_unix_seconds(integer(&values[0])?), Instant::from_unix_seconds(integer(&values[1])?)).map_err(|_| bad())
}
pub(crate) fn name(value: &FilingQName) -> Result<JsonValue, FuelInputError> {
    let result = JsonValue::Array(vec![bounded_text(&value.namespace)?, bounded_text(&value.local_name)?]);
    read_name(&result)?;
    Ok(result)
}
pub(crate) fn read_name(value: &JsonValue) -> Result<FilingQName, FuelInputError> {
    let values = array(value, 2)?;
    if values.len() != 2 { return Err(bad()); }
    let namespace = string(&values[0])?; let local_name = string(&values[1])?;
    if namespace.chars().any(|c| c.is_control() || c.is_whitespace())
        || local_name.chars().any(|c| c.is_control() || c.is_whitespace() || c == ':') { return Err(bad()); }
    Ok(FilingQName { namespace: namespace.into(), local_name: local_name.into() })
}
pub(crate) fn dimension(value: &FilingDimensionValue) -> Result<JsonValue, FuelInputError> {
    Ok(match value {
        FilingDimensionValue::Explicit(value) => object([("explicit", name(value)?)]),
        FilingDimensionValue::Typed(value) => object([("typed", bounded_text(value)?)]),
    })
}
pub(crate) fn read_dimension(value: &JsonValue) -> Result<FilingDimensionValue, FuelInputError> {
    if let Some(value_name) = value.get("explicit") {
        fields(value, &["explicit"])?;
        Ok(FilingDimensionValue::Explicit(read_name(value_name)?))
    } else {
        fields(value, &["typed"])?;
        Ok(FilingDimensionValue::Typed(field(value, "typed")?.into()))
    }
}
pub(crate) fn dimensions(value: &BTreeMap<FilingQName, FilingDimensionValue>) -> Result<JsonValue, FuelInputError> {
    rows(value, MAX_DIMENSIONS, |(axis, member)| Ok(object([("axis", name(axis)?), ("value", dimension(member)?)])))
}
pub(crate) fn read_dimensions(value: &JsonValue) -> Result<BTreeMap<FilingQName, FilingDimensionValue>, FuelInputError> {
    let mut result = BTreeMap::new();
    for row in array(value, MAX_DIMENSIONS)? {
        fields(row, &["axis", "value"])?;
        if result.insert(read_name(get(row, "axis")?)?, read_dimension(get(row, "value")?)?).is_some() { return Err(bad()); }
    }
    Ok(result)
}
pub(crate) fn basis(value: &BasisRow) -> Result<JsonValue, FuelInputError> {
    let BasisDefinition::Energy { btu, joules_per_btu } = value.definition() else { return Err(bad()); };
    Ok(object([("id", text(value.id().as_str())), ("unit", text(value.unit().symbol())),
        ("btu", text(match btu { BtuDef::It => "it", BtuDef::F59 => "f59", BtuDef::F60 => "f60", BtuDef::Thermochemical => "thermochemical" })),
        ("joules_per_btu", object([("numerator", text(joules_per_btu.numerator())), ("denominator", text(joules_per_btu.denominator()))])),
        ("source", object([("reference", bounded_text(value.source().reference())?), ("digest", text(value.source().digest()))]))]))
}
pub(crate) fn read_basis(value: &JsonValue) -> Result<BasisRow, FuelInputError> {
    fields(value, &["id", "unit", "btu", "joules_per_btu", "source"])?;
    let ratio = get(value, "joules_per_btu")?;
    fields(ratio, &["numerator", "denominator"])?;
    let numerator: i128 = field(ratio, "numerator")?.parse().map_err(|_| bad())?;
    let denominator: u128 = field(ratio, "denominator")?.parse().map_err(|_| bad())?;
    let joules_per_btu = Rational::new(numerator, denominator).map_err(|_| bad())?;
    if numerator.to_string() != field(ratio, "numerator")? || denominator.to_string() != field(ratio, "denominator")?
        || joules_per_btu.numerator() != numerator || joules_per_btu.denominator() != denominator { return Err(bad()); }
    let definition = BasisDefinition::Energy { btu: match field(value, "btu")? {
        "it" => BtuDef::It, "f59" => BtuDef::F59, "f60" => BtuDef::F60,
        "thermochemical" => BtuDef::Thermochemical, _ => return Err(bad()),
    }, joules_per_btu };
    let provenance = get(value, "source")?;
    fields(provenance, &["reference", "digest"])?;
    BasisRow::new(BasisId::parse(field(value, "id")?).map_err(|_| bad())?, Unit::parse(field(value, "unit")?).map_err(|_| bad())?,
        definition, Source::new(field(provenance, "reference")?, digest(get(provenance, "digest")?)?).map_err(|_| bad())?).map_err(|_| bad())
}
