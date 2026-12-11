//! Canonical owner declarations. Decoding restores selectors and capture audits,
//! never a permission grant, extracted rate, legal selection or PCT verdict.
use super::{
    EtariffRateSelector, EtariffRateUnit, PctInput, PctInputError, PctRateSpec, PctSpec,
    MAX_PCT_RATE_SOURCES,
};
use std::collections::BTreeMap;
use crate::fuel_inputs::{FuelInputError, codec::{atoms::*, read_selector, selector}};
use crate::harvest_store::{decode_source_input, encode_source_input};
use fpline_claim::LegalFactId;
use fpline_core::{BasisId, Digest, hash::hash, rate_basis::{
    RateBasisCustomerScope, RateBasisInterval, RateBasisMovement, RateBasisService,
}};
use fpline_envelope::{JsonValue, json};
use fpline_filing::etariff::EtariffRecordKey;
use fpline_units::{BasisDefinition, BasisRow, LiqBasis, Source, Unit};

const SCHEMA: &str = "fpline.pct-input/1";
pub const MAX_PCT_DECLARATION_BYTES: usize = json::MAX_BYTES;
fn bad() -> FuelInputError { FuelInputError::Invalid("invalid canonical PCT source declaration") }
fn invalid() -> PctInputError { PctInputError::Invalid("invalid canonical PCT source declaration") }

pub(crate) fn liquid_basis(value: &BasisRow) -> Result<JsonValue, FuelInputError> {
    let BasisDefinition::Liquid(basis) = value.definition() else { return Err(bad()); };
    if value.unit() != Unit::Barrel { return Err(bad()); }
    Ok(object([
        ("id", text(value.id().as_str())), ("unit", text(value.unit().symbol())),
        ("liquid", text(match basis {
            LiqBasis::Gsv60F => "gsv60f", LiqBasis::Nsv60F => "nsv60f",
            LiqBasis::Gsv15C => "gsv15c", LiqBasis::Nsv15C => "nsv15c", LiqBasis::Observed => "observed",
        })),
        ("source", object([("reference", bounded_text(value.source().reference())?),
            ("digest", text(value.source().digest()))])),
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
    BasisRow::new(BasisId::parse(field(value, "id")?).map_err(|_| bad())?, Unit::Barrel,
        BasisDefinition::Liquid(basis),
        Source::new(field(evidence, "reference")?, digest(get(evidence, "digest")?)?).map_err(|_| bad())?)
        .map_err(|_| bad())
}
pub(crate) fn movement(value: &RateBasisMovement) -> Result<JsonValue, FuelInputError> {
    let (kind, name) = match &value.service_or_tariff_item {
        RateBasisService::Service(name) => ("service", name),
        RateBasisService::TariffItem(name) => ("tariff_item", name),
    };
    let customer = match &value.customer_scope {
        RateBasisCustomerScope::Unspecified => JsonValue::Null,
        RateBasisCustomerScope::AllCustomers(name) => object([("kind", text("all")), ("name", bounded_text(name)?)]),
        RateBasisCustomerScope::Specific(name) => object([("kind", text("specific")), ("name", bounded_text(name)?)]),
    };
    Ok(object([
        ("carrier", bounded_text(&value.carrier)?), ("origin", bounded_text(&value.origin)?),
        ("destination", bounded_text(&value.destination)?),
        ("service", object([("kind", text(kind)), ("name", bounded_text(name)?)])),
        ("customer", customer),
        ("effective", JsonValue::Array(vec![number(value.effective.start_unix_seconds()),
            number(value.effective.end_unix_seconds())])),
    ]))
}
pub(crate) fn read_movement(value: &JsonValue) -> Result<RateBasisMovement, FuelInputError> {
    fields(value, &["carrier", "origin", "destination", "service", "customer", "effective"])?;
    let service = get(value, "service")?;
    fields(service, &["kind", "name"])?;
    let service_or_tariff_item = match field(service, "kind")? {
        "service" => RateBasisService::Service(field(service, "name")?.into()),
        "tariff_item" => RateBasisService::TariffItem(field(service, "name")?.into()),
        _ => return Err(bad()),
    };
    let customer = get(value, "customer")?;
    let customer_scope = if *customer == JsonValue::Null { RateBasisCustomerScope::Unspecified } else {
        fields(customer, &["kind", "name"])?;
        match field(customer, "kind")? {
            "all" => RateBasisCustomerScope::AllCustomers(field(customer, "name")?.into()),
            "specific" => RateBasisCustomerScope::Specific(field(customer, "name")?.into()),
            _ => return Err(bad()),
        }
    };
    let effective = array(get(value, "effective")?, 2)?;
    if effective.len() != 2 { return Err(bad()); }
    Ok(RateBasisMovement {
        carrier: field(value, "carrier")?.into(), origin: field(value, "origin")?.into(),
        destination: field(value, "destination")?.into(), service_or_tariff_item, customer_scope,
        effective: RateBasisInterval::new(integer(&effective[0])?, integer(&effective[1])?).map_err(|_| bad())?,
    })
}
fn rate_token(value: &EtariffRateSelector) -> Result<JsonValue, FuelInputError> {
    Ok(object([
        ("source", text(value.source.to_hex())),
        ("record", object([
            ("company_id", bounded_text(&value.record.company_id)?),
            ("tariff_id", text(value.record.tariff_id)), ("record_id", text(value.record.record_id)),
            ("option_code", bounded_text(&value.record.option_code)?), ("version", bounded_text(&value.record.version)?),
        ])),
        ("decoded_token_start", number(value.token_start)), ("decoded_token_end", number(value.token_end)),
        ("printed_unit", text(match value.unit {
            EtariffRateUnit::DollarsPerBarrel => "usd_per_barrel",
            EtariffRateUnit::CentsPerBarrel => "cents_per_barrel",
        })),
    ]))
}
fn read_i128(value: &JsonValue) -> Result<i128, FuelInputError> {
    let token = string(value)?;
    let integer: i128 = token.parse().map_err(|_| bad())?;
    if integer.to_string() != token { return Err(bad()); }
    Ok(integer)
}
fn read_rate_token(value: &JsonValue) -> Result<EtariffRateSelector, FuelInputError> {
    fields(value, &["source", "record", "decoded_token_start", "decoded_token_end", "printed_unit"])?;
    let record = get(value, "record")?;
    fields(record, &["company_id", "tariff_id", "record_id", "option_code", "version"])?;
    Ok(EtariffRateSelector {
        source: source(get(value, "source")?)?, record: EtariffRecordKey {
            company_id: field(record, "company_id")?.into(), tariff_id: read_i128(get(record, "tariff_id")?)?,
            record_id: read_i128(get(record, "record_id")?)?, option_code: field(record, "option_code")?.into(),
            version: field(record, "version")?.into(),
        },
        token_start: usize::try_from(unsigned(get(value, "decoded_token_start")?)?).map_err(|_| bad())?,
        token_end: usize::try_from(unsigned(get(value, "decoded_token_end")?)?).map_err(|_| bad())?,
        unit: match field(value, "printed_unit")? {
            "usd_per_barrel" => EtariffRateUnit::DollarsPerBarrel,
            "cents_per_barrel" => EtariffRateUnit::CentsPerBarrel, _ => return Err(bad()),
        },
    })
}
pub(crate) fn rate(value: &PctRateSpec) -> Result<JsonValue, FuelInputError> {
    Ok(object([
        ("instrument", text(value.instrument.as_str())), ("movement", movement(&value.movement)?),
        ("schedule", text(value.schedule.as_str())), ("component", text(value.component.as_str())),
        ("denominator", liquid_basis(&value.denominator)?),
        ("sources", rows(&value.sources, MAX_PCT_RATE_SOURCES, |(fact, token)|
            Ok(object([("fact", text(fact)), ("token", rate_token(token)?)])))?),
    ]))
}
pub(crate) fn read_rate(value: &JsonValue) -> Result<PctRateSpec, FuelInputError> {
    fields(value, &["instrument", "movement", "schedule", "component", "denominator", "sources"])?;
    let mut sources = BTreeMap::new();
    for row in array(get(value, "sources")?, MAX_PCT_RATE_SOURCES)? {
        fields(row, &["fact", "token"])?;
        let fact = LegalFactId::parse(field(row, "fact")?).map_err(|_| bad())?;
        if sources.insert(fact, read_rate_token(get(row, "token")?)?).is_some() { return Err(bad()); }
    }
    Ok(PctRateSpec {
        instrument: id(get(value, "instrument")?)?, movement: read_movement(get(value, "movement")?)?,
        schedule: id(get(value, "schedule")?)?, component: id(get(value, "component")?)?,
        denominator: read_liquid_basis(get(value, "denominator")?)?, sources,
    })
}
fn payload(input: &PctInput) -> Result<JsonValue, FuelInputError> {
    input.validate().map_err(|_| bad())?;
    let spec = &input.spec;
    Ok(object([
        ("id", text(spec.id.as_str())), ("scope", scope(&spec.scope)), ("cut", cut(&spec.cut)),
        ("policy", policy(&spec.policy)), ("admission", admission(&spec.admission)?),
        ("index_year", number(spec.index_year)), ("reporting_utc_offset_seconds", number(spec.reporting_utc_offset_seconds)),
        ("movement", movement(&spec.movement)?), ("earlier_total", selector(&spec.earlier_total)?),
        ("later_total", selector(&spec.later_total)?),
        ("prior_rate", encode_optional(spec.prior_rate.as_ref(), rate)?),
        ("proposed_rate", encode_optional(spec.proposed_rate.as_ref(), rate)?),
        ("sender_taint", label(&input.sender_taint)?), ("mapping_capture", encode_source_input(&input.mapping)?),
    ]))
}
fn read_payload(value: &JsonValue) -> Result<PctInput, FuelInputError> {
    fields(value, &["id", "scope", "cut", "policy", "admission", "index_year", "reporting_utc_offset_seconds",
        "movement", "earlier_total", "later_total", "prior_rate", "proposed_rate", "sender_taint", "mapping_capture"])?;
    let input = PctInput {
        spec: PctSpec {
            id: id(get(value, "id")?)?, scope: read_scope(get(value, "scope")?)?, cut: read_cut(get(value, "cut")?)?,
            policy: read_policy(get(value, "policy")?)?, admission: read_admission(get(value, "admission")?)?,
            index_year: i32_value(get(value, "index_year")?)?,
            reporting_utc_offset_seconds: i32_value(get(value, "reporting_utc_offset_seconds")?)?,
            movement: read_movement(get(value, "movement")?)?, earlier_total: read_selector(get(value, "earlier_total")?)?,
            later_total: read_selector(get(value, "later_total")?)?, prior_rate: optional(get(value, "prior_rate")?, read_rate)?,
            proposed_rate: optional(get(value, "proposed_rate")?, read_rate)?,
        },
        sender_taint: read_label(get(value, "sender_taint")?)?, mapping: decode_source_input(get(value, "mapping_capture")?)?,
    };
    input.validate().map_err(|_| bad())?;
    Ok(input)
}
pub(crate) fn fingerprint(input: &PctInput) -> Result<Digest, PctInputError> {
    let mut bytes = b"fpline.pct-declaration/1\0".to_vec();
    bytes.extend(json::encode(&payload(input).map_err(|_| invalid())?).map_err(|_| invalid())?);
    Ok(hash(&bytes))
}
pub fn encode_pct_input(input: &PctInput) -> Result<Vec<u8>, PctInputError> {
    let payload = payload(input).map_err(|_| invalid())?;
    let restored = read_payload(&payload).map_err(|_| invalid())?;
    if fingerprint(&restored)? != fingerprint(input)? { return Err(invalid()); }
    let checksum = hash(&json::encode(&payload).map_err(|_| invalid())?);
    json::encode(&object([("schema", text(SCHEMA)), ("checksum", text(checksum)), ("payload", payload)]))
        .map_err(|_| invalid())
}
pub fn decode_pct_input(bytes: &[u8]) -> Result<PctInput, PctInputError> {
    fn decode(bytes: &[u8]) -> Result<PctInput, FuelInputError> {
        if bytes.len() > MAX_PCT_DECLARATION_BYTES { return Err(bad()); }
        let value = json::parse(bytes).map_err(|_| bad())?;
        fields(&value, &["schema", "checksum", "payload"])?;
        if field(&value, "schema")? != SCHEMA { return Err(bad()); }
        let payload = get(&value, "payload")?;
        if hash(&json::encode(payload).map_err(|_| bad())?) != digest(get(&value, "checksum")?)? { return Err(bad()); }
        read_payload(payload)
    }
    let restored = decode(bytes).map_err(|_| invalid())?;
    if encode_pct_input(&restored)? != bytes { return Err(invalid()); }
    Ok(restored)
}
