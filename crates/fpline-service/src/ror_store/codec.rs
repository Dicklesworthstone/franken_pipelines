//! Canonical source-owner population declarations. Decoding grants no authority.
//!
//! The archive preserves the original cut, admissions, source pins and concept
//! receipts. A durable owner may derive a mapping at another cut, but must keep
//! this declaration and its provenance distinct from that derived mapping.
use super::RorStoreError;
use crate::ror_compute::ReturnPopulationInput;
use fpline_claim::{
    FilingAdmission, FilingCell, FilingDecisionScope, FilingDimensionValue,
    FilingExtraction, FilingForm, FilingLocator, FilingPeriod, FilingQName,
    FilingRespondent, FilingVintagePolicy, Label, LegalFactId, QueryCut,
    Restriction, RightsManifest, ScopeId, SourceRestrictions, SourceRights,
    SourceSha256, MAX_LABEL_RESTRICTIONS, MAX_RIGHTS_SOURCES,
};
use fpline_core::{Digest, WorldId, hash::hash};
use fpline_envelope::{JsonValue, json};
use fpline_regscreen::ror_interval::{
    BaseTiming, CellPosition, ConceptReceipt, Construction, ConstructionCard,
    ReturnCellBinding, ReturnMemberSpec, ReturnMetric, ReturnPopulationMapping,
    ReturnPopulationSpec, ReturnTerm, TaxAllowanceRegime, MAX_RETURN_CELLS_PER_MEMBER,
    MAX_RETURN_MEMBERS, MAX_RETURN_SOURCE_PINS,
};
use fpline_time::{AvailabilityTime, Instant, SupportedTime, TimeInterval};
use fpline_units::{Rational, RuntimeId};
use std::collections::{BTreeMap, BTreeSet};

const SCHEMA: &str = "fpline.ror-population/1";
pub(super) const MAX_POPULATION_BYTES: usize = json::MAX_BYTES;
pub(super) const MAX_POPULATION_CELLS: usize = 4096;
const MAX_TEXT: usize = 4096;
const MAX_DIMENSIONS: usize = 256;

fn bad() -> RorStoreError {
    RorStoreError::Integrity("invalid canonical ROR population declaration")
}
fn object<const N: usize>(fields: [(&str, JsonValue); N]) -> JsonValue {
    JsonValue::Object(fields.into_iter().map(|(key, value)| (key.into(), value)).collect())
}
fn text(value: impl ToString) -> JsonValue { JsonValue::string(value.to_string()) }
fn number(value: impl ToString) -> JsonValue { JsonValue::Number(value.to_string()) }
fn get<'a>(value: &'a JsonValue, key: &str) -> Result<&'a JsonValue, RorStoreError> {
    value.get(key).ok_or_else(bad)
}
fn fields(value: &JsonValue, keys: &[&str]) -> Result<(), RorStoreError> {
    let JsonValue::Object(values) = value else { return Err(bad()); };
    if values.len() != keys.len() || keys.iter().any(|key| !values.contains_key(*key)) {
        return Err(bad());
    }
    Ok(())
}
fn string(value: &JsonValue) -> Result<&str, RorStoreError> {
    value.as_str().filter(|value| !value.is_empty() && value.len() <= MAX_TEXT).ok_or_else(bad)
}
fn field<'a>(value: &'a JsonValue, key: &str) -> Result<&'a str, RorStoreError> {
    string(get(value, key)?)
}
fn array(value: &JsonValue, limit: usize) -> Result<&[JsonValue], RorStoreError> {
    match value { JsonValue::Array(values) if values.len() <= limit => Ok(values), _ => Err(bad()) }
}
fn integer(value: &JsonValue) -> Result<i64, RorStoreError> {
    let JsonValue::Number(token) = value else { return Err(bad()); };
    let parsed: i64 = token.parse().map_err(|_| bad())?;
    if parsed.to_string() != *token { return Err(bad()); }
    Ok(parsed)
}
fn unsigned(value: &JsonValue) -> Result<u64, RorStoreError> {
    let JsonValue::Number(token) = value else { return Err(bad()); };
    let parsed: u64 = token.parse().map_err(|_| bad())?;
    if parsed.to_string() != *token { return Err(bad()); }
    Ok(parsed)
}
fn digest(value: &JsonValue) -> Result<Digest, RorStoreError> {
    Digest::parse_hex(string(value)?).map_err(|_| bad())
}
fn source(value: &JsonValue) -> Result<SourceSha256, RorStoreError> {
    SourceSha256::parse_hex(string(value)?).map_err(|_| bad())
}
fn id(value: &JsonValue) -> Result<ScopeId, RorStoreError> {
    ScopeId::parse(string(value)?).map_err(|_| bad())
}
fn optional<T>(value: &JsonValue, read: impl FnOnce(&JsonValue) -> Result<T, RorStoreError>)
    -> Result<Option<T>, RorStoreError>
{
    if *value == JsonValue::Null { Ok(None) } else { read(value).map(Some) }
}
fn rows<T>(
    values: impl IntoIterator<Item = T>, limit: usize,
    mut encode: impl FnMut(T) -> Result<JsonValue, RorStoreError>,
) -> Result<JsonValue, RorStoreError> {
    let mut result = Vec::new();
    let mut bytes = 2usize;
    for value in values {
        if result.len() == limit { return Err(bad()); }
        let row = encode(value)?;
        bytes = bytes.checked_add(json::encode(&row).map_err(|_| bad())?.len() + 1).ok_or_else(bad)?;
        if bytes > MAX_POPULATION_BYTES { return Err(bad()); }
        result.push(row);
    }
    Ok(JsonValue::Array(result))
}
fn unique<T: Ord>(
    value: &JsonValue, limit: usize, read: impl Fn(&JsonValue) -> Result<T, RorStoreError>,
) -> Result<BTreeSet<T>, RorStoreError> {
    let mut result = BTreeSet::new();
    for row in array(value, limit)? {
        if !result.insert(read(row)?) { return Err(bad()); }
    }
    Ok(result)
}

fn label(value: &Label) -> Result<JsonValue, RorStoreError> {
    rows(value.restrictions(), MAX_LABEL_RESTRICTIONS, |restriction| {
        let (kind, scope) = match restriction {
            Restriction::Internal => ("internal", None),
            Restriction::NonPublicTf => ("non_public_tf", None),
            Restriction::Ssi => ("ssi", None),
            Restriction::ShipperConfidential(scope) => ("shipper", Some(scope)),
            Restriction::OperatorConfidential(scope) => ("operator", Some(scope)),
            Restriction::Ceii(scope) => ("ceii", Some(scope)),
            Restriction::Restricted(scope) => ("restricted", Some(scope)),
        };
        Ok(object([("kind", text(kind)),
            ("scope", scope.map_or(JsonValue::Null, |value| text(value.as_str())))]))
    })
}
fn read_label(value: &JsonValue) -> Result<Label, RorStoreError> {
    let restrictions = unique(value, MAX_LABEL_RESTRICTIONS, |row| {
        fields(row, &["kind", "scope"])?;
        let scope = optional(get(row, "scope")?, id)?;
        Ok(match (field(row, "kind")?, scope) {
            ("internal", None) => Restriction::Internal,
            ("non_public_tf", None) => Restriction::NonPublicTf,
            ("ssi", None) => Restriction::Ssi,
            ("shipper", Some(scope)) => Restriction::ShipperConfidential(scope),
            ("operator", Some(scope)) => Restriction::OperatorConfidential(scope),
            ("ceii", Some(scope)) => Restriction::Ceii(scope),
            ("restricted", Some(scope)) => Restriction::Restricted(scope),
            _ => return Err(bad()),
        })
    })?;
    Label::new(restrictions).map_err(|_| bad())
}
fn restrictions(value: &SourceRestrictions) -> Result<JsonValue, RorStoreError> {
    Ok(object([
        ("label", label(&value.label)?),
        ("rights", rows(value.rights.sources(), MAX_RIGHTS_SOURCES, |right|
            Ok(object([("source", text(right.source)), ("terms", text(right.terms))])))?),
    ]))
}
fn read_restrictions(value: &JsonValue) -> Result<SourceRestrictions, RorStoreError> {
    fields(value, &["label", "rights"])?;
    let rights = unique(get(value, "rights")?, MAX_RIGHTS_SOURCES, |row| {
        fields(row, &["source", "terms"])?;
        Ok(SourceRights { source: digest(get(row, "source")?)?, terms: digest(get(row, "terms")?)? })
    })?;
    Ok(SourceRestrictions {
        label: read_label(get(value, "label")?)?,
        rights: RightsManifest::new(rights).map_err(|_| bad())?,
    })
}
fn availability(value: AvailabilityTime) -> JsonValue {
    match value {
        AvailabilityTime::Unknown => JsonValue::Null,
        AvailabilityTime::Supported(at) => JsonValue::Array(vec![
            number(at.earliest().unix_seconds()), number(at.latest().unix_seconds())]),
    }
}
fn read_availability(value: &JsonValue) -> Result<AvailabilityTime, RorStoreError> {
    if *value == JsonValue::Null { return Ok(AvailabilityTime::Unknown); }
    let values = array(value, 2)?;
    if values.len() != 2 { return Err(bad()); }
    Ok(AvailabilityTime::Supported(SupportedTime::new(
        Instant::from_unix_seconds(integer(&values[0])?),
        Instant::from_unix_seconds(integer(&values[1])?),
    ).map_err(|_| bad())?))
}
fn admission(value: &FilingAdmission) -> Result<JsonValue, RorStoreError> {
    value.fingerprint().map_err(|_| bad())?;
    Ok(object([
        ("sequence", number(value.sequence)), ("ordinal", number(value.ordinal)),
        ("available", availability(value.available_to_decider)),
        ("witness", text(value.witness)), ("restrictions", restrictions(&value.restrictions)?),
    ]))
}
fn read_admission(value: &JsonValue) -> Result<FilingAdmission, RorStoreError> {
    fields(value, &["sequence", "ordinal", "available", "witness", "restrictions"])?;
    let result = FilingAdmission {
        sequence: unsigned(get(value, "sequence")?)?,
        ordinal: u32::try_from(unsigned(get(value, "ordinal")?)?).map_err(|_| bad())?,
        available_to_decider: read_availability(get(value, "available")?)?,
        witness: digest(get(value, "witness")?)?,
        restrictions: read_restrictions(get(value, "restrictions")?)?,
    };
    result.fingerprint().map_err(|_| bad())?;
    Ok(result)
}
fn scope(value: &FilingDecisionScope) -> JsonValue {
    object([("world", text(&value.world)), ("context", text(value.context.as_str())),
        ("principal", text(value.principal.as_str())), ("observation_policy", text(value.observation_policy))])
}
fn read_scope(value: &JsonValue) -> Result<FilingDecisionScope, RorStoreError> {
    fields(value, &["world", "context", "principal", "observation_policy"])?;
    Ok(FilingDecisionScope {
        world: WorldId::parse(field(value, "world")?).map_err(|_| bad())?,
        context: id(get(value, "context")?)?, principal: id(get(value, "principal")?)?,
        observation_policy: digest(get(value, "observation_policy")?)?,
    })
}
fn cut(value: &QueryCut) -> JsonValue {
    object([("anchor", text(value.anchor().as_str())), ("sequence", number(value.sequence())),
        ("at", number(value.at().unix_seconds()))])
}
fn read_cut(value: &JsonValue) -> Result<QueryCut, RorStoreError> {
    fields(value, &["anchor", "sequence", "at"])?;
    QueryCut::new(RuntimeId::parse(field(value, "anchor")?).map_err(|_| bad())?,
        unsigned(get(value, "sequence")?)?,
        Instant::from_unix_seconds(integer(get(value, "at")?)?)).map_err(|_| bad())
}
fn vintage(value: &FilingVintagePolicy) -> JsonValue {
    match value {
        FilingVintagePolicy::AsOriginallyFiled => text("original"),
        FilingVintagePolicy::LatestAsKnownAt(at) => object([("latest_at", number(at.unix_seconds()))]),
        FilingVintagePolicy::AsUsedBy(order) => object([("order", text(order))]),
    }
}
fn read_vintage(value: &JsonValue) -> Result<FilingVintagePolicy, RorStoreError> {
    if value.as_str() == Some("original") { return Ok(FilingVintagePolicy::AsOriginallyFiled); }
    if let Some(at) = value.get("latest_at") {
        fields(value, &["latest_at"])?;
        return Ok(FilingVintagePolicy::LatestAsKnownAt(Instant::from_unix_seconds(integer(at)?)));
    }
    fields(value, &["order"])?;
    Ok(FilingVintagePolicy::AsUsedBy(LegalFactId::parse(field(value, "order")?).map_err(|_| bad())?))
}
fn interval(value: TimeInterval) -> JsonValue {
    JsonValue::Array(vec![number(value.start().unix_seconds()), number(value.end().unix_seconds())])
}
fn read_interval(value: &JsonValue) -> Result<TimeInterval, RorStoreError> {
    let values = array(value, 2)?;
    if values.len() != 2 { return Err(bad()); }
    TimeInterval::new(Instant::from_unix_seconds(integer(&values[0])?),
        Instant::from_unix_seconds(integer(&values[1])?)).map_err(|_| bad())
}
fn term(value: &ReturnTerm) -> JsonValue {
    text(match value {
        ReturnTerm::OperatingIncome => "operating_income",
        ReturnTerm::IncomeTaxAllowance => "income_tax_allowance",
        ReturnTerm::NetUtilityPlant => "net_utility_plant", ReturnTerm::AdIt => "adit",
        ReturnTerm::WorkingCapital => "working_capital", ReturnTerm::RegulatoryAssets => "regulatory_assets",
        ReturnTerm::RegulatoryLiabilities => "regulatory_liabilities", ReturnTerm::Cwip => "cwip",
        ReturnTerm::WorksheetAdjustment(id) => return object([("worksheet_adjustment", text(id.as_str()))]),
    })
}
fn read_term(value: &JsonValue) -> Result<ReturnTerm, RorStoreError> {
    Ok(match value.as_str() {
        Some("operating_income") => ReturnTerm::OperatingIncome,
        Some("income_tax_allowance") => ReturnTerm::IncomeTaxAllowance,
        Some("net_utility_plant") => ReturnTerm::NetUtilityPlant, Some("adit") => ReturnTerm::AdIt,
        Some("working_capital") => ReturnTerm::WorkingCapital, Some("regulatory_assets") => ReturnTerm::RegulatoryAssets,
        Some("regulatory_liabilities") => ReturnTerm::RegulatoryLiabilities, Some("cwip") => ReturnTerm::Cwip,
        None => { fields(value, &["worksheet_adjustment"])?; ReturnTerm::WorksheetAdjustment(id(get(value, "worksheet_adjustment")?)?) },
        _ => return Err(bad()),
    })
}
fn expression(value: &BTreeMap<ReturnTerm, Rational>, limit: usize) -> Result<JsonValue, RorStoreError> {
    rows(value, limit, |(key, weight)| Ok(object([
        ("term", term(key)), ("numerator", text(weight.numerator())),
        ("denominator", text(weight.denominator())),
    ])))
}
fn read_expression(value: &JsonValue, limit: usize) -> Result<BTreeMap<ReturnTerm, Rational>, RorStoreError> {
    let mut result = BTreeMap::new();
    for row in array(value, limit)? {
        fields(row, &["term", "numerator", "denominator"])?;
        let n: i128 = field(row, "numerator")?.parse().map_err(|_| bad())?;
        let d: u128 = field(row, "denominator")?.parse().map_err(|_| bad())?;
        if n.to_string() != field(row, "numerator")? || d.to_string() != field(row, "denominator")? { return Err(bad()); }
        let weight = Rational::new(n, d).map_err(|_| bad())?;
        if weight.numerator() != n || weight.denominator() != d
            || result.insert(read_term(get(row, "term")?)?, weight).is_some() { return Err(bad()); }
    }
    Ok(result)
}
fn card(value: &ConstructionCard) -> Result<JsonValue, RorStoreError> {
    Ok(object([
        ("construction", text(match value.construction { Construction::C1 => "C1", Construction::C2 => "C2",
            Construction::C3 => "C3", Construction::C4 => "C4", Construction::C5 => "C5" })),
        ("method", text(value.method.as_str())),
        ("metric", text(match value.metric { ReturnMetric::ReturnOnRateBase => "ReturnOnRateBase", ReturnMetric::EarnedEquityReturn => "EarnedEquityReturn" })),
        ("base_timing", text(match value.base_timing { BaseTiming::Ending => "ending", BaseTiming::MeanOpeningClosing => "mean_opening_closing" })),
        ("tax_regime", text(match value.tax_regime { TaxAllowanceRegime::Corporate => "corporate",
            TaxAllowanceRegime::PassThroughNoAllowance => "pass_through_no_allowance",
            TaxAllowanceRegime::PassThroughWithAddendum => "pass_through_with_addendum" })),
        ("noi_definition", text(value.noi_definition.as_str())),
        ("capital_structure_basis", text(value.capital_structure_basis.as_str())),
        ("debt_cost_basis", text(value.debt_cost_basis.as_str())),
        ("effective", interval(value.effective)), ("rate_base", expression(&value.rate_base, 32)?),
        ("operating_income", expression(&value.operating_income, 2)?),
        ("worksheet_501g", value.worksheet_501g.as_ref().map_or(JsonValue::Null, |id| text(id.as_str()))),
        ("source_sha256", text(value.source_sha256.to_hex())), ("admission", admission(&value.admission)?),
    ]))
}
fn read_card(value: &JsonValue) -> Result<ConstructionCard, RorStoreError> {
    fields(value, &["construction", "method", "metric", "base_timing", "tax_regime",
        "noi_definition", "capital_structure_basis", "debt_cost_basis", "effective",
        "rate_base", "operating_income", "worksheet_501g", "source_sha256", "admission"])?;
    Ok(ConstructionCard {
        construction: match field(value, "construction")? { "C1" => Construction::C1, "C2" => Construction::C2,
            "C3" => Construction::C3, "C4" => Construction::C4, "C5" => Construction::C5, _ => return Err(bad()) },
        method: id(get(value, "method")?)?,
        metric: match field(value, "metric")? { "ReturnOnRateBase" => ReturnMetric::ReturnOnRateBase,
            "EarnedEquityReturn" => ReturnMetric::EarnedEquityReturn, _ => return Err(bad()) },
        base_timing: match field(value, "base_timing")? { "ending" => BaseTiming::Ending,
            "mean_opening_closing" => BaseTiming::MeanOpeningClosing, _ => return Err(bad()) },
        tax_regime: match field(value, "tax_regime")? { "corporate" => TaxAllowanceRegime::Corporate,
            "pass_through_no_allowance" => TaxAllowanceRegime::PassThroughNoAllowance,
            "pass_through_with_addendum" => TaxAllowanceRegime::PassThroughWithAddendum, _ => return Err(bad()) },
        noi_definition: id(get(value, "noi_definition")?)?,
        capital_structure_basis: id(get(value, "capital_structure_basis")?)?,
        debt_cost_basis: id(get(value, "debt_cost_basis")?)?,
        effective: read_interval(get(value, "effective")?)?,
        rate_base: read_expression(get(value, "rate_base")?, 32)?,
        operating_income: read_expression(get(value, "operating_income")?, 2)?,
        worksheet_501g: optional(get(value, "worksheet_501g")?, id)?,
        source_sha256: source(get(value, "source_sha256")?)?, admission: read_admission(get(value, "admission")?)?,
    })
}

fn name(value: &FilingQName) -> Result<JsonValue, RorStoreError> {
    if value.namespace.is_empty() || value.namespace.len() > MAX_TEXT
        || value.local_name.is_empty() || value.local_name.len() > MAX_TEXT { return Err(bad()); }
    let result = JsonValue::Array(vec![text(&value.namespace), text(&value.local_name)]);
    read_name(&result)?;
    Ok(result)
}
fn read_name(value: &JsonValue) -> Result<FilingQName, RorStoreError> {
    let values = array(value, 2)?;
    if values.len() != 2 { return Err(bad()); }
    let namespace = string(&values[0])?;
    let local_name = string(&values[1])?;
    if namespace.chars().any(|c| c.is_control() || c.is_whitespace())
        || local_name.chars().any(|c| c.is_control() || c.is_whitespace() || c == ':') { return Err(bad()); }
    Ok(FilingQName { namespace: namespace.into(), local_name: local_name.into() })
}
fn locator(value: &FilingLocator) -> Result<JsonValue, RorStoreError> {
    match value {
        FilingLocator::PageLine { page, line, column } => {
            for value in [Some(page.as_str()), Some(line.as_str()), column.as_deref()].into_iter().flatten() {
                if value.is_empty() || value.len() > MAX_TEXT { return Err(bad()); }
            }
            Ok(object([("kind", text("page_line")), ("page", text(page)), ("line", text(line)),
                ("column", column.as_ref().map_or(JsonValue::Null, text))]))
        }
        FilingLocator::Xbrl { element, context, dimensions } => {
            if context.is_empty() || context.len() > MAX_TEXT { return Err(bad()); }
            Ok(object([("kind", text("xbrl")), ("element", name(element)?), ("context", text(context)),
                ("dimensions", rows(dimensions, MAX_DIMENSIONS, |(axis, member)| {
                    let value = match member {
                        FilingDimensionValue::Explicit(value) => object([("explicit", name(value)?)]),
                        FilingDimensionValue::Typed(value) => {
                            if value.is_empty() || value.len() > MAX_TEXT { return Err(bad()); }
                            object([("typed", text(value))])
                        }
                    };
                    Ok(object([("axis", name(axis)?), ("value", value)]))
                })?)]))
        }
        FilingLocator::XbrlText { .. } => Err(bad()),
    }
}
fn read_locator(value: &JsonValue) -> Result<FilingLocator, RorStoreError> {
    match field(value, "kind")? {
        "page_line" => {
            fields(value, &["kind", "page", "line", "column"])?;
            Ok(FilingLocator::PageLine { page: field(value, "page")?.into(), line: field(value, "line")?.into(),
                column: optional(get(value, "column")?, |value| Ok(string(value)?.to_owned()))? })
        }
        "xbrl" => {
            fields(value, &["kind", "element", "context", "dimensions"])?;
            let mut dimensions = BTreeMap::new();
            for row in array(get(value, "dimensions")?, MAX_DIMENSIONS)? {
                fields(row, &["axis", "value"])?;
                let member = get(row, "value")?;
                let decoded = if let Some(name) = member.get("explicit") {
                    fields(member, &["explicit"])?;
                    FilingDimensionValue::Explicit(read_name(name)?)
                } else {
                    fields(member, &["typed"])?;
                    FilingDimensionValue::Typed(field(member, "typed")?.into())
                };
                if dimensions.insert(read_name(get(row, "axis")?)?, decoded).is_some() { return Err(bad()); }
            }
            Ok(FilingLocator::Xbrl { element: read_name(get(value, "element")?)?,
                context: field(value, "context")?.into(), dimensions })
        }
        _ => Err(bad()),
    }
}
fn respondent(value: &FilingRespondent) -> Result<JsonValue, RorStoreError> {
    let FilingRespondent::Cid(value) = value else { return Err(bad()); };
    let result = text(value.as_str());
    read_respondent(&result)?;
    Ok(result)
}
fn read_respondent(value: &JsonValue) -> Result<FilingRespondent, RorStoreError> {
    let cid = string(value)?;
    if cid.len() != 7 || !cid.starts_with('C') || !cid.as_bytes()[1..].iter().all(u8::is_ascii_digit) {
        return Err(bad());
    }
    Ok(FilingRespondent::Cid(id(value)?))
}
fn cell(value: &FilingCell) -> Result<JsonValue, RorStoreError> {
    if value.form != FilingForm::Form2 { return Err(bad()); }
    let period = match value.period {
        FilingPeriod::Instant(at) => object([("instant", number(at.unix_seconds()))]),
        FilingPeriod::Duration(value) => object([("duration", interval(value))]),
    };
    Ok(object([("respondent", respondent(&value.respondent)?), ("form", text("2")),
        ("period", period), ("locator", locator(&value.locator)?)]))
}
fn read_cell(value: &JsonValue) -> Result<FilingCell, RorStoreError> {
    fields(value, &["respondent", "form", "period", "locator"])?;
    if field(value, "form")? != "2" { return Err(bad()); }
    let value_period = get(value, "period")?;
    let period = if let Some(at) = value_period.get("instant") {
        fields(value_period, &["instant"])?;
        FilingPeriod::Instant(Instant::from_unix_seconds(integer(at)?))
    } else {
        fields(value_period, &["duration"])?;
        FilingPeriod::Duration(read_interval(get(value_period, "duration")?)?)
    };
    Ok(FilingCell { respondent: read_respondent(get(value, "respondent")?)?, form: FilingForm::Form2,
        period, locator: read_locator(get(value, "locator")?)? })
}
fn binding(value: &ReturnCellBinding) -> Result<JsonValue, RorStoreError> {
    let receipt = value.concept_receipt.as_ref().map_or(JsonValue::Null, |value| object([
        ("concept_contract", text(value.concept_contract)), ("binding_digest", text(value.binding_digest)),
        ("independent_check_sha256", text(value.independent_check_sha256.to_hex())),
    ]));
    Ok(object([
        ("id", text(value.id.as_str())), ("term", term(&value.term)),
        ("position", text(match value.position { CellPosition::Annual => "annual", CellPosition::Opening => "opening", CellPosition::Closing => "closing" })),
        ("part_201_account", text(value.part_201_account.as_str())), ("cell", cell(&value.cell)?),
        ("extraction", object([("parser", text(value.extraction.parser.as_str())),
            ("parser_version", text(value.extraction.parser_version.as_str()))])),
        ("source_sha256s", rows(&value.source_sha256s, MAX_RETURN_SOURCE_PINS, |value| Ok(text(value.to_hex())))?),
        ("concept_receipt", receipt),
    ]))
}
fn read_binding(value: &JsonValue) -> Result<ReturnCellBinding, RorStoreError> {
    fields(value, &["id", "term", "position", "part_201_account", "cell", "extraction", "source_sha256s", "concept_receipt"])?;
    let extraction = get(value, "extraction")?;
    fields(extraction, &["parser", "parser_version"])?;
    Ok(ReturnCellBinding {
        id: id(get(value, "id")?)?, term: read_term(get(value, "term")?)?,
        position: match field(value, "position")? { "annual" => CellPosition::Annual,
            "opening" => CellPosition::Opening, "closing" => CellPosition::Closing, _ => return Err(bad()) },
        part_201_account: id(get(value, "part_201_account")?)?, cell: read_cell(get(value, "cell")?)?,
        extraction: FilingExtraction { parser: id(get(extraction, "parser")?)?, parser_version: id(get(extraction, "parser_version")?)? },
        source_sha256s: unique(get(value, "source_sha256s")?, MAX_RETURN_SOURCE_PINS, source)?,
        concept_receipt: optional(get(value, "concept_receipt")?, |receipt| {
            fields(receipt, &["concept_contract", "binding_digest", "independent_check_sha256"])?;
            Ok(ConceptReceipt { concept_contract: digest(get(receipt, "concept_contract")?)?,
                binding_digest: digest(get(receipt, "binding_digest")?)?,
                independent_check_sha256: source(get(receipt, "independent_check_sha256")?)? })
        })?,
    })
}

fn payload(value: &ReturnPopulationInput) -> Result<JsonValue, RorStoreError> {
    let spec = value.mapping.spec();
    if spec.members.iter().try_fold(0usize, |count, member| count.checked_add(member.cells.len()))
        .is_none_or(|count| count > MAX_POPULATION_CELLS) { return Err(bad()); }
    let mapping = object([
        ("id", text(spec.id.as_str())), ("recipe_digest", text(spec.recipe_digest)),
        ("scope", scope(&spec.scope)), ("cut", cut(&spec.cut)), ("vintage_policy", vintage(&spec.vintage_policy)),
        ("calendar_year", number(spec.calendar_year)), ("reporting_utc_offset_seconds", number(spec.reporting_utc_offset_seconds)),
        ("cards", rows(&spec.cards, 5, card)?),
        ("members", rows(&spec.members, MAX_RETURN_MEMBERS, |member| Ok(object([
            ("respondent", respondent(&member.respondent)?),
            ("cells", rows(&member.cells, MAX_RETURN_CELLS_PER_MEMBER, binding)?),
        ])))?),
        ("admission", admission(&spec.admission)?),
    ]);
    Ok(object([("mapping", mapping), ("mapping_digest", text(value.mapping.fingerprint())),
        ("sender_taint", label(&value.sender_taint)?)]))
}
fn read_payload(value: &JsonValue) -> Result<ReturnPopulationInput, RorStoreError> {
    fields(value, &["mapping", "mapping_digest", "sender_taint"])?;
    let spec = get(value, "mapping")?;
    fields(spec, &["id", "recipe_digest", "scope", "cut", "vintage_policy", "calendar_year",
        "reporting_utc_offset_seconds", "cards", "members", "admission"])?;
    let mut members = Vec::new();
    let mut total_cells = 0usize;
    for row in array(get(spec, "members")?, MAX_RETURN_MEMBERS)? {
        fields(row, &["respondent", "cells"])?;
        let cells = array(get(row, "cells")?, MAX_RETURN_CELLS_PER_MEMBER)?;
        total_cells = total_cells.checked_add(cells.len()).ok_or_else(bad)?;
        if total_cells > MAX_POPULATION_CELLS { return Err(bad()); }
        members.push(ReturnMemberSpec { respondent: read_respondent(get(row, "respondent")?)?,
            cells: cells.iter().map(read_binding).collect::<Result<Vec<_>, _>>()? });
    }
    let mapping = ReturnPopulationMapping::from_admitted(ReturnPopulationSpec {
        id: id(get(spec, "id")?)?, recipe_digest: digest(get(spec, "recipe_digest")?)?,
        scope: read_scope(get(spec, "scope")?)?, cut: read_cut(get(spec, "cut")?)?,
        vintage_policy: read_vintage(get(spec, "vintage_policy")?)?,
        calendar_year: i32::try_from(integer(get(spec, "calendar_year")?)?).map_err(|_| bad())?,
        reporting_utc_offset_seconds: i32::try_from(integer(get(spec, "reporting_utc_offset_seconds")?)?).map_err(|_| bad())?,
        cards: array(get(spec, "cards")?, 5)?.iter().map(read_card).collect::<Result<Vec<_>, _>>()?,
        members, admission: read_admission(get(spec, "admission")?)?,
    }).map_err(|_| bad())?;
    if mapping.fingerprint() != digest(get(value, "mapping_digest")?)? { return Err(bad()); }
    Ok(ReturnPopulationInput { mapping, sender_taint: read_label(get(value, "sender_taint")?)? })
}

pub(super) fn encode_population(value: &ReturnPopulationInput) -> Result<Vec<u8>, RorStoreError> {
    let payload = payload(value)?;
    // Reconstruct through the public typed boundary before archiving. This
    // also validates the otherwise public cell/card fields and all bounds.
    let restored = read_payload(&payload)?;
    if restored.mapping != value.mapping || restored.sender_taint != value.sender_taint { return Err(bad()); }
    let bytes = json::encode(&payload).map_err(|_| bad())?;
    json::encode(&object([
        ("schema", text(SCHEMA)), ("checksum", text(hash(&bytes))), ("payload", payload),
    ])).map_err(|_| RorStoreError::Invalid("ROR population archive exceeds its canonical JSON bound"))
}

pub(super) fn decode_population(bytes: &[u8]) -> Result<ReturnPopulationInput, RorStoreError> {
    if bytes.len() > MAX_POPULATION_BYTES { return Err(bad()); }
    let value = json::parse(bytes).map_err(|_| bad())?;
    fields(&value, &["schema", "checksum", "payload"])?;
    if field(&value, "schema")? != SCHEMA { return Err(bad()); }
    let payload = get(&value, "payload")?;
    if hash(&json::encode(payload).map_err(|_| bad())?) != digest(get(&value, "checksum")?)? { return Err(bad()); }
    let restored = read_payload(payload)?;
    if encode_population(&restored)? != bytes { return Err(bad()); }
    Ok(restored)
}

#[cfg(test)]
#[path = "codec/tests.rs"]
mod tests;
