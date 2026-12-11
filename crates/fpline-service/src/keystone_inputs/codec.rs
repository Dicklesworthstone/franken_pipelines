//! Canonical source-only declarations for the six-year Keystone reconciliation.
//! Decoding restores original capture handles and selectors, never permission,
//! extracted quantities, source authenticity or a reconciliation verdict.
use super::*;
use crate::fuel_inputs::{
    FuelInputError,
    codec::{atoms::*, read_selector, selector},
};
use crate::harvest_store::{decode_source_input, encode_source_input};
use fpline_core::{BasisId, hash::hash};
use fpline_envelope::{JsonValue, json};
use fpline_harvest::cer::{CerMonthlyDateConvention, MAX_CER_COLUMNS};
use fpline_units::{BasisDefinition, LiqBasis, Source, Unit};

const SCHEMA: &str = "fpline.keystone-input/1";
pub const MAX_KEYSTONE_DECLARATION_BYTES: usize = json::MAX_BYTES;

fn bad() -> FuelInputError {
    FuelInputError::Invalid("invalid canonical Keystone source declaration")
}
fn invalid() -> KeystoneInputError {
    KeystoneInputError::Invalid("invalid canonical Keystone source declaration")
}

fn liquid_basis(value: &BasisRow) -> Result<JsonValue, FuelInputError> {
    let BasisDefinition::Liquid(basis) = value.definition() else { return Err(bad()); };
    if value.unit() != Unit::Barrel { return Err(bad()); }
    Ok(object([
        ("id", text(value.id().as_str())),
        ("unit", text(value.unit().symbol())),
        ("liquid", text(match basis {
            LiqBasis::Gsv60F => "gsv60f", LiqBasis::Nsv60F => "nsv60f",
            LiqBasis::Gsv15C => "gsv15c", LiqBasis::Nsv15C => "nsv15c",
            LiqBasis::Observed => "observed",
        })),
        ("source", object([
            ("reference", bounded_text(value.source().reference())?),
            ("digest", text(value.source().digest())),
        ])),
    ]))
}
fn read_liquid_basis(value: &JsonValue) -> Result<BasisRow, FuelInputError> {
    fields(value, &["id", "unit", "liquid", "source"])?;
    if field(value, "unit")? != Unit::Barrel.symbol() { return Err(bad()); }
    let basis = match field(value, "liquid")? {
        "gsv60f" => LiqBasis::Gsv60F, "nsv60f" => LiqBasis::Nsv60F,
        "gsv15c" => LiqBasis::Gsv15C, "nsv15c" => LiqBasis::Nsv15C,
        "observed" => LiqBasis::Observed, _ => return Err(bad()),
    };
    let evidence = get(value, "source")?;
    fields(evidence, &["reference", "digest"])?;
    BasisRow::new(
        BasisId::parse(field(value, "id")?).map_err(|_| bad())?, Unit::Barrel,
        BasisDefinition::Liquid(basis),
        Source::new(field(evidence, "reference")?, digest(get(evidence, "digest")?)?).map_err(|_| bad())?,
    ).map_err(|_| bad())
}
fn schema(value: &CerOilSchema) -> Result<JsonValue, FuelInputError> {
    Ok(object([
        ("id", text(value.id().as_str())), ("source", text(value.source().to_hex())),
        ("headers", rows(value.headers(), MAX_CER_COLUMNS, |header| bounded_text(header))?),
        ("date_convention", text(match value.date_convention() {
            CerMonthlyDateConvention::MonthStart => "month_start",
            CerMonthlyDateConvention::MonthEnd => "month_end",
        })),
    ]))
}
fn read_schema(value: &JsonValue) -> Result<CerOilSchema, FuelInputError> {
    fields(value, &["id", "source", "headers", "date_convention"])?;
    CerOilSchema::new(
        id(get(value, "id")?)?, source(get(value, "source")?)?,
        array(get(value, "headers")?, MAX_CER_COLUMNS)?.iter()
            .map(|value| string(value).map(str::to_owned)).collect::<Result<Vec<_>, _>>()?,
        match field(value, "date_convention")? {
            "month_start" => CerMonthlyDateConvention::MonthStart,
            "month_end" => CerMonthlyDateConvention::MonthEnd, _ => return Err(bad()),
        },
    ).map_err(|_| bad())
}
fn series_key(value: &CerMonthlySeriesKey) -> Result<JsonValue, FuelInputError> {
    Ok(object([
        ("company", bounded_text(&value.company)?), ("pipeline", bounded_text(&value.pipeline)?),
        ("point", bounded_text(&value.point)?),
        ("direction", encode_optional(value.direction.as_ref(), |value| bounded_text(value))?),
        ("trade_type", encode_optional(value.trade_type.as_ref(), |value| bounded_text(value))?),
        ("commodity", encode_optional(value.commodity.as_ref(), |value| bounded_text(value))?),
        ("product", encode_optional(value.product.as_ref(), |value| bounded_text(value))?),
        ("service", encode_optional(value.service.as_ref(), |value| bounded_text(value))?),
    ]))
}
fn read_series_key(value: &JsonValue) -> Result<CerMonthlySeriesKey, FuelInputError> {
    fields(value, &["company", "pipeline", "point", "direction", "trade_type", "commodity", "product", "service"])?;
    let optional_text = |key| optional(get(value, key)?, |value| Ok(string(value)?.to_owned()));
    Ok(CerMonthlySeriesKey {
        company: field(value, "company")?.into(), pipeline: field(value, "pipeline")?.into(),
        point: field(value, "point")?.into(), direction: optional_text("direction")?,
        trade_type: optional_text("trade_type")?, commodity: optional_text("commodity")?,
        product: optional_text("product")?, service: optional_text("service")?,
    })
}
fn coordinate(value: &InterstateLine) -> Result<JsonValue, FuelInputError> {
    Ok(match value {
        InterstateLine::LegacyDbf { table, respondent, row, column } => object([
            ("kind", text("legacy_dbf")), ("table", bounded_text(table)?),
            ("respondent", number(respondent)), ("row", number(row)), ("column", bounded_text(column)?),
        ]),
        InterstateLine::Xbrl { taxonomy_namespace } => object([
            ("kind", text("xbrl")), ("taxonomy_namespace", bounded_text(taxonomy_namespace)?),
        ]),
    })
}
fn read_coordinate(value: &JsonValue) -> Result<InterstateLine, FuelInputError> {
    Ok(match field(value, "kind")? {
        "legacy_dbf" => {
            fields(value, &["kind", "table", "respondent", "row", "column"])?;
            InterstateLine::LegacyDbf {
                table: field(value, "table")?.into(), respondent: u32_value(get(value, "respondent")?)?,
                row: u32_value(get(value, "row")?)?, column: field(value, "column")?.into(),
            }
        },
        "xbrl" => {
            fields(value, &["kind", "taxonomy_namespace"])?;
            InterstateLine::Xbrl { taxonomy_namespace: field(value, "taxonomy_namespace")?.into() }
        },
        _ => return Err(bad()),
    })
}

fn payload(input: &KeystoneInput) -> Result<JsonValue, FuelInputError> {
    input.validate().map_err(|_| bad())?;
    let spec = &input.spec;
    let mut encoded = object([
        ("scope", scope(&spec.scope)), ("cut", cut(&spec.cut)), ("policy", policy(&spec.policy)),
        ("admission", admission(&spec.admission)?), ("mapping_source", text(spec.mapping_source.to_hex())),
        ("schema", schema(&spec.schema)?), ("reporting_utc_offset_seconds", number(spec.reporting_utc_offset_seconds)),
        ("filed_basis", liquid_basis(&spec.filed_basis)?), ("sender_taint", label(&input.sender_taint)?),
        ("years", rows(&spec.years, 6, |(year, value)| Ok(object([
            ("year", number(year)), ("heavy_key", series_key(&value.heavy_key)?),
            ("light_key", series_key(&value.light_key)?), ("coordinate", coordinate(&value.coordinate)?),
            ("filing", encode_optional(value.filing.as_ref(), selector)?),
        ])))?),
        ("mapping_capture", encode_source_input(&input.mapping)?),
        ("captures", rows(sorted(&input.captures, MAX_KEYSTONE_CAPTURES, |capture|
            (capture.revision, capture.source.raw.source_sha256, capture.source.committed))?, MAX_KEYSTONE_CAPTURES,
            |capture| Ok(object([
                ("source", encode_source_input(&capture.source)?), ("revision", number(capture.revision)),
                ("revision_source", text(capture.revision_source.to_hex())),
                ("publication", availability(capture.publication)),
                ("publication_source", text(capture.publication_source.to_hex())),
            ])))?),
        ("supporting", rows(sorted(&input.supporting, MAX_KEYSTONE_CAPTURES, |source|
            (source.raw.source_sha256, source.committed))?, MAX_KEYSTONE_CAPTURES,
            |source| encode_source_input(source).map_err(Into::into))?),
    ]);
    if let (Some(catalog), JsonValue::Object(payload)) = (&input.decision_catalog, &mut encoded) {
        payload.insert("decision_catalog".into(), text(&catalog.source));
    }
    Ok(encoded)
}
fn read_payload(value: &JsonValue) -> Result<KeystoneInput, FuelInputError> {
    let mut allowed = vec!["scope", "cut", "policy", "admission", "mapping_source", "schema",
        "reporting_utc_offset_seconds", "filed_basis", "sender_taint", "years", "mapping_capture", "captures", "supporting"];
    let catalog = value.get("decision_catalog");
    if catalog.is_some() { allowed.push("decision_catalog"); }
    fields(value, &allowed)?;
    let mut years = BTreeMap::new();
    for value in array(get(value, "years")?, 6)? {
        fields(value, &["year", "heavy_key", "light_key", "coordinate", "filing"])?;
        if years.insert(i32_value(get(value, "year")?)?, KeystoneYearSpec {
            heavy_key: read_series_key(get(value, "heavy_key")?)?, light_key: read_series_key(get(value, "light_key")?)?,
            coordinate: read_coordinate(get(value, "coordinate")?)?,
            filing: optional(get(value, "filing")?, read_selector)?,
        }).is_some() { return Err(bad()); }
    }
    let mut captures = Vec::new();
    for value in array(get(value, "captures")?, MAX_KEYSTONE_CAPTURES)? {
        fields(value, &["source", "revision", "revision_source", "publication", "publication_source"])?;
        captures.push(RetainedKeystoneCapture {
            source: decode_source_input(get(value, "source")?)?, revision: unsigned(get(value, "revision")?)?,
            revision_source: source(get(value, "revision_source")?)?,
            publication: read_availability(get(value, "publication")?)?,
            publication_source: source(get(value, "publication_source")?)?,
        });
    }
    let input = KeystoneInput {
        spec: KeystoneSpec {
            scope: read_scope(get(value, "scope")?)?, cut: read_cut(get(value, "cut")?)?,
            policy: read_policy(get(value, "policy")?)?, admission: read_admission(get(value, "admission")?)?,
            mapping_source: source(get(value, "mapping_source")?)?, schema: read_schema(get(value, "schema")?)?,
            reporting_utc_offset_seconds: i32_value(get(value, "reporting_utc_offset_seconds")?)?,
            filed_basis: read_liquid_basis(get(value, "filed_basis")?)?, years,
        },
        decision_catalog: None,
        sender_taint: read_label(get(value, "sender_taint")?)?, mapping: decode_source_input(get(value, "mapping_capture")?)?,
        captures, supporting: array(get(value, "supporting")?, MAX_KEYSTONE_CAPTURES)?.iter()
            .map(decode_source_input).collect::<Result<Vec<_>, _>>()?,
    };
    let input = match catalog {
        Some(value) => input.with_decision_catalog(value.as_str().ok_or_else(bad)?.to_owned()).map_err(|_| bad())?,
        None => input,
    };
    input.validate().map_err(|_| bad())?;
    Ok(input)
}

pub(crate) fn fingerprint(input: &KeystoneInput) -> Result<Digest, KeystoneInputError> {
    let payload = payload(input).map_err(|_| invalid())?;
    let mut bytes = b"fpline.keystone-declaration/1\0".to_vec();
    bytes.extend(json::encode(&payload).map_err(|_| invalid())?);
    Ok(hash(&bytes))
}

/// Persist a complete declaration with exact selectors and retained capture
/// audits. This stores no already-selected filing or caller-supplied oil flow.
pub fn encode_keystone_input(input: &KeystoneInput) -> Result<Vec<u8>, KeystoneInputError> {
    let payload = payload(input).map_err(|_| invalid())?;
    let restored = read_payload(&payload).map_err(|_| invalid())?;
    if fingerprint(&restored)? != fingerprint(input)? { return Err(invalid()); }
    let checksum = hash(&json::encode(&payload).map_err(|_| invalid())?);
    json::encode(&object([("schema", text(SCHEMA)), ("checksum", text(checksum)), ("payload", payload)]))
        .map_err(|_| invalid())
}

/// Restore data only; every read still verifies actual source authority,
/// operational availability and current disclosure rights before opening CAS.
pub fn decode_keystone_input(bytes: &[u8]) -> Result<KeystoneInput, KeystoneInputError> {
    fn decode(bytes: &[u8]) -> Result<KeystoneInput, FuelInputError> {
        if bytes.len() > MAX_KEYSTONE_DECLARATION_BYTES { return Err(bad()); }
        let value = json::parse(bytes).map_err(|_| bad())?;
        fields(&value, &["schema", "checksum", "payload"])?;
        if field(&value, "schema")? != SCHEMA { return Err(bad()); }
        let payload = get(&value, "payload")?;
        if hash(&json::encode(payload).map_err(|_| bad())?) != digest(get(&value, "checksum")?)? { return Err(bad()); }
        read_payload(payload)
    }
    let restored = decode(bytes).map_err(|_| invalid())?;
    if encode_keystone_input(&restored)? != bytes { return Err(invalid()); }
    Ok(restored)
}
