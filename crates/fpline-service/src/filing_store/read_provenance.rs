//! Decode the existing canonical provenance for typed, guarded wire output.
use super::*;
use fpline_claim::{FilingForm, ScopeId, SourceSha256};
use fpline_filing::{admission::{ExtractionCoordinate, PeriodConvention}, mapping::{MemberRole, ScheduleAddress}};
use fpline_time::CivilDate;
use fpline_xbrl::xbrl::SourceLocator;

fn bad() -> FilingStoreError { FilingStoreError::Integrity("invalid retained extraction provenance") }
fn get<'a>(value: &'a JsonValue, key: &str) -> Result<&'a JsonValue, FilingStoreError> { value.get(key).ok_or_else(bad) }
fn text(value: &JsonValue) -> Result<&str, FilingStoreError> { value.as_str().filter(|s| s.len() <= 8192).ok_or_else(bad) }
fn field<'a>(value: &'a JsonValue, key: &str) -> Result<&'a str, FilingStoreError> { text(get(value, key)?) }
fn number<T: std::str::FromStr>(value: &JsonValue) -> Result<T, FilingStoreError> {
    let JsonValue::Number(value) = value else { return Err(bad()); };
    value.parse().map_err(|_| bad())
}
fn optional<T>(value: &JsonValue, decode: impl FnOnce(&JsonValue) -> Result<T, FilingStoreError>) -> Result<Option<T>, FilingStoreError> {
    if value == &JsonValue::Null { Ok(None) } else { decode(value).map(Some) }
}
fn optional_text(value: &JsonValue) -> Result<Option<String>, FilingStoreError> { optional(value, |v| Ok(text(v)?.into())) }
fn sha(value: &JsonValue) -> Result<SourceSha256, FilingStoreError> { SourceSha256::parse_hex(text(value)?).map_err(Into::into) }
fn range(value: &JsonValue) -> Result<std::ops::Range<usize>, FilingStoreError> {
    let JsonValue::Array(values) = value else { return Err(bad()); };
    if values.len() != 2 { return Err(bad()); }
    let start = number(&values[0])?; let end = number(&values[1])?;
    if start > end { return Err(bad()); }
    Ok(start..end)
}
fn form(value: &JsonValue) -> Result<FilingForm, FilingStoreError> {
    Ok(match value.as_str() {
        Some("2") => FilingForm::Form2, Some("2-A") => FilingForm::Form2A,
        Some("3-Q") => FilingForm::Form3Q, Some("6") => FilingForm::Form6,
        Some("6-Q") => FilingForm::Form6Q,
        None if value.get("cer").is_some() => FilingForm::Cer(ScopeId::parse(field(value, "cer")?)?),
        None if value.get("other").is_some() => FilingForm::Other(ScopeId::parse(field(value, "other")?)?),
        _ => return Err(bad()),
    })
}

pub(in crate::filing_store) fn decode(value: &JsonValue) -> Result<ExtractionProvenance, FilingStoreError> {
    let (source_sha256, parser) = codec::provenance_binding(value)?;
    let address = get(value, "address")?;
    let coordinate = get(value, "coordinate")?;
    let coordinate = match field(coordinate, "kind")? {
        "xbrl" => ExtractionCoordinate::Xbrl {
            locator: SourceLocator {
                document_sha256: *sha(get(coordinate, "document_sha256")?)?.as_bytes(),
                element_path: field(coordinate, "element_path")?.into(),
                byte_range: range(get(coordinate, "byte_range")?)?,
                node_index: number(get(coordinate, "node_index")?)?,
            },
            context: field(coordinate, "context")?.into(), unit_ref: optional_text(get(coordinate, "unit_ref")?)?,
            decimals: optional_text(get(coordinate, "decimals")?)?, precision: optional_text(get(coordinate, "precision")?)?,
        },
        "dbf" => ExtractionCoordinate::Dbf {
            table: field(coordinate, "table")?.into(), record_index: number(get(coordinate, "record_index")?)?,
            record_byte_range: range(get(coordinate, "record_range")?)?, field_index: number(get(coordinate, "field_index")?)?,
            field_name: field(coordinate, "field")?.into(), byte_range: range(get(coordinate, "byte_range")?)?,
            declared_decimal_count: number(get(coordinate, "decimal_count")?)?,
            memo_sha256: optional(get(coordinate, "memo_sha256")?, |v| Ok(*sha(v)?.as_bytes()))?,
        },
        _ => return Err(bad()),
    };
    let convention = get(value, "period_convention")?;
    let period_convention = if convention.as_str() == Some("require_timezone") {
        PeriodConvention::RequireTimezone
    } else {
        let minutes: i16 = number(get(convention, "minutes_east_of_utc")?)?;
        if !(-840..=840).contains(&minutes) { return Err(bad()); }
        PeriodConvention::FixedOffset { minutes_east_of_utc: minutes, authority: sha(get(convention, "authority")?)? }
    };
    let JsonValue::Object(attributes) = get(value, "attributes")? else { return Err(bad()); };
    if attributes.len() > 4096 { return Err(bad()); }
    let result = ExtractionProvenance {
        source_sha256, parser, mapping_sha256: *sha(get(value, "mapping_sha256")?)?.as_bytes(),
        rule_id: field(value, "rule")?.into(),
        address: ScheduleAddress { form: form(get(address, "form")?)?, page: field(address, "page")?.into(),
            line: field(address, "line")?.into(), column: field(address, "column")?.into() },
        coordinate, member_role: match field(value, "member_role")? {
            "reported" => MemberRole::Reported, "member" => MemberRole::Member, "total" => MemberRole::Total,
            _ => return Err(bad()),
        },
        attributes: attributes.iter().map(|(key, value)| Ok((key.clone(), text(value)?.to_owned())))
            .collect::<Result<_, FilingStoreError>>()?,
        mapping_authority: field(value, "mapping_authority")?.into(),
        mapping_effective_on: optional(get(value, "mapping_effective_on")?, |v| text(v)?.parse::<CivilDate>().map_err(|_| bad()))?,
        period_convention, respondent_authority: optional(get(value, "respondent_authority")?, sha)?,
    };
    if codec::provenance(&result) != *value { return Err(bad()); }
    Ok(result)
}
