//! Canonical M0 known-basis declarations. A checksum restores selectors and
//! capture audits, never source authenticity, a classification or a verdict.
use super::{
    EtariffClauseSelector, RevCosBasisSpec, RevCosInput, RevCosInputError, RevCosSpec,
    MAX_REV_COS_CLAUSES, MAX_REV_COS_INSTRUMENTS, REV_COS_BASIS_PROFILE,
};
use std::collections::BTreeMap;
use crate::fuel_inputs::{FuelInputError, codec::{atoms::*, read_selector, selector}};
use crate::harvest_store::{decode_source_input, encode_source_input};
use fpline_claim::{FilingRespondent, LegalFactId, ScopeId};
use fpline_core::{Digest, hash::hash, rate_basis::{
    RateBasisCustomerScope, RateBasisDisposition, RateBasisInterval, RateBasisKind,
    RateBasisMovement, RateBasisService, RateBasisUnresolvedReason,
}};
use fpline_envelope::{JsonValue, json};
use fpline_filing::etariff::EtariffRecordKey;
use fpline_regscreen::rev_cos::MAX_REVENUE_BASIS_ROWS;
use fpline_units::ClauseId;

const SCHEMA: &str = "fpline.rev-cos-input/1";
pub const MAX_REV_COS_DECLARATION_BYTES: usize = json::MAX_BYTES;
fn bad() -> FuelInputError { FuelInputError::Invalid("invalid canonical revenue/COS source declaration") }
fn invalid() -> RevCosInputError { RevCosInputError::Invalid("invalid canonical revenue/COS source declaration") }

fn read_movement(value: &JsonValue) -> Result<RateBasisMovement, FuelInputError> {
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

pub(crate) fn disposition(value: &RateBasisDisposition) -> Result<JsonValue, FuelInputError> {
    Ok(match value {
        RateBasisDisposition::Supported(kind) => object([
            ("state", text("supported")), ("kind", text(kind.as_str())),
        ]),
        RateBasisDisposition::Unresolved { reason, detail } => object([
            ("state", text("unresolved")),
            ("reason", text(match reason {
                RateBasisUnresolvedReason::Missing => "missing",
                RateBasisUnresolvedReason::Unavailable => "unavailable",
                RateBasisUnresolvedReason::Unrecognized => "unrecognized",
            })),
            ("detail", bounded_text(detail)?),
        ]),
        RateBasisDisposition::Conflicted { reason } => object([
            ("state", text("conflicted")), ("reason", bounded_text(reason)?),
        ]),
    })
}
pub(crate) fn read_disposition(value: &JsonValue) -> Result<RateBasisDisposition, FuelInputError> {
    Ok(match field(value, "state")? {
        "supported" => {
            fields(value, &["state", "kind"])?;
            RateBasisDisposition::Supported(RateBasisKind::parse(field(value, "kind")?).map_err(|_| bad())?)
        },
        "unresolved" => {
            fields(value, &["state", "reason", "detail"])?;
            RateBasisDisposition::Unresolved {
                reason: match field(value, "reason")? {
                    "missing" => RateBasisUnresolvedReason::Missing,
                    "unavailable" => RateBasisUnresolvedReason::Unavailable,
                    "unrecognized" => RateBasisUnresolvedReason::Unrecognized,
                    _ => return Err(bad()),
                },
                detail: field(value, "detail")?.into(),
            }
        },
        "conflicted" => {
            fields(value, &["state", "reason"])?;
            RateBasisDisposition::Conflicted { reason: field(value, "reason")?.into() }
        },
        _ => return Err(bad()),
    })
}

fn clause(value: &EtariffClauseSelector) -> Result<JsonValue, FuelInputError> {
    Ok(object([
        ("source", text(value.source.to_hex())),
        ("record", object([
            ("company_id", bounded_text(&value.record.company_id)?),
            ("tariff_id", text(value.record.tariff_id)), ("record_id", text(value.record.record_id)),
            ("option_code", bounded_text(&value.record.option_code)?), ("version", bounded_text(&value.record.version)?),
        ])),
        ("clause", text(value.clause.as_str())),
        ("decoded_text_start", number(value.text_start)), ("decoded_text_end", number(value.text_end)),
        ("original_tag", value.original_tag.as_ref().map_or(JsonValue::Null, text)),
    ]))
}
fn read_i128(value: &JsonValue) -> Result<i128, FuelInputError> {
    let token = string(value)?;
    let integer: i128 = token.parse().map_err(|_| bad())?;
    if integer.to_string() != token { return Err(bad()); }
    Ok(integer)
}
fn read_original_tag(value: &JsonValue) -> Result<String, FuelInputError> {
    value.as_str().filter(|value| value.len() <= MAX_TEXT).map(str::to_owned).ok_or_else(bad)
}
pub(crate) fn read_clause(value: &JsonValue) -> Result<EtariffClauseSelector, FuelInputError> {
    fields(value, &["source", "record", "clause", "decoded_text_start", "decoded_text_end", "original_tag"])?;
    let record = get(value, "record")?;
    fields(record, &["company_id", "tariff_id", "record_id", "option_code", "version"])?;
    Ok(EtariffClauseSelector {
        source: source(get(value, "source")?)?,
        record: EtariffRecordKey {
            company_id: field(record, "company_id")?.into(), tariff_id: read_i128(get(record, "tariff_id")?)?,
            record_id: read_i128(get(record, "record_id")?)?, option_code: field(record, "option_code")?.into(),
            version: field(record, "version")?.into(),
        },
        clause: ClauseId::parse(field(value, "clause")?).map_err(|_| bad())?,
        text_start: usize::try_from(unsigned(get(value, "decoded_text_start")?)?).map_err(|_| bad())?,
        text_end: usize::try_from(unsigned(get(value, "decoded_text_end")?)?).map_err(|_| bad())?,
        original_tag: optional(get(value, "original_tag")?, read_original_tag)?,
    })
}

pub(crate) fn instruments(value: &BTreeMap<ScopeId, BTreeMap<LegalFactId, EtariffClauseSelector>>)
    -> Result<JsonValue, FuelInputError>
{
    rows(value, MAX_REV_COS_INSTRUMENTS, |(instrument, sources)| Ok(object([
        ("instrument", text(instrument.as_str())),
        ("sources", rows(sources, MAX_REV_COS_CLAUSES, |(fact, selector)| Ok(object([
            ("fact", text(fact)), ("selector", clause(selector)?),
        ])))?),
    ])))
}
pub(crate) fn read_instruments(value: &JsonValue)
    -> Result<BTreeMap<ScopeId, BTreeMap<LegalFactId, EtariffClauseSelector>>, FuelInputError>
{
    let mut instruments = BTreeMap::new();
    let mut count = 0usize;
    for row in array(value, MAX_REV_COS_INSTRUMENTS)? {
        fields(row, &["instrument", "sources"])?;
        let mut sources = BTreeMap::new();
        for source in array(get(row, "sources")?, MAX_REV_COS_CLAUSES)? {
            count = count.checked_add(1).filter(|count| *count <= MAX_REV_COS_CLAUSES).ok_or_else(bad)?;
            fields(source, &["fact", "selector"])?;
            let fact = LegalFactId::parse(field(source, "fact")?).map_err(|_| bad())?;
            if sources.insert(fact, read_clause(get(source, "selector")?)?).is_some() { return Err(bad()); }
        }
        if instruments.insert(id(get(row, "instrument")?)?, sources).is_some() { return Err(bad()); }
    }
    Ok(instruments)
}
fn basis(value: &RevCosBasisSpec) -> Result<JsonValue, FuelInputError> {
    Ok(object([
        ("id", text(value.id.as_str())),
        ("movement", crate::pct_inputs::codec::movement(&value.movement)?),
        ("disposition", disposition(&value.disposition)?), ("instruments", instruments(&value.instruments)?),
        ("revenue", encode_optional(value.revenue.as_ref(), selector)?),
    ]))
}
fn read_basis(value: &JsonValue) -> Result<RevCosBasisSpec, FuelInputError> {
    fields(value, &["id", "movement", "disposition", "instruments", "revenue"])?;
    Ok(RevCosBasisSpec {
        id: id(get(value, "id")?)?, movement: read_movement(get(value, "movement")?)?,
        disposition: read_disposition(get(value, "disposition")?)?,
        instruments: read_instruments(get(value, "instruments")?)?,
        revenue: optional(get(value, "revenue")?, read_selector)?,
    })
}

fn payload(input: &RevCosInput) -> Result<JsonValue, FuelInputError> {
    input.validate().map_err(|_| bad())?;
    let spec = &input.spec;
    let FilingRespondent::Cid(cid) = &spec.respondent else { return Err(bad()); };
    Ok(object([
        ("id", text(spec.id.as_str())), ("scope", scope(&spec.scope)), ("cut", cut(&spec.cut)),
        ("policy", policy(&spec.policy)), ("admission", admission(&spec.admission)?),
        ("respondent", object([("cid", text(cid.as_str()))])),
        ("calendar_year", number(spec.calendar_year)),
        ("reporting_utc_offset_seconds", number(spec.reporting_utc_offset_seconds)),
        ("basis_profile", text(REV_COS_BASIS_PROFILE)),
        ("revenue", selector(&spec.revenue)?), ("filed_cos", selector(&spec.filed_cos)?),
        ("basis", rows(sorted(&spec.basis, MAX_REVENUE_BASIS_ROWS, |row| row.id.clone())?,
            MAX_REVENUE_BASIS_ROWS, basis)?),
        ("sender_taint", label(&input.sender_taint)?), ("mapping_capture", encode_source_input(&input.mapping)?),
    ]))
}
fn read_payload(value: &JsonValue) -> Result<RevCosInput, FuelInputError> {
    fields(value, &["id", "scope", "cut", "policy", "admission", "respondent", "calendar_year",
        "reporting_utc_offset_seconds", "basis_profile", "revenue", "filed_cos", "basis", "sender_taint", "mapping_capture"])?;
    if field(value, "basis_profile")? != REV_COS_BASIS_PROFILE { return Err(bad()); }
    let respondent = get(value, "respondent")?;
    fields(respondent, &["cid"])?;
    let mut basis = Vec::new();
    let mut clauses = 0usize;
    for row in array(get(value, "basis")?, MAX_REVENUE_BASIS_ROWS)? {
        let row = read_basis(row)?;
        for sources in row.instruments.values() {
            clauses = clauses.checked_add(sources.len())
                .filter(|count| *count <= MAX_REV_COS_CLAUSES).ok_or_else(bad)?;
        }
        basis.push(row);
    }
    let input = RevCosInput {
        spec: RevCosSpec {
            id: id(get(value, "id")?)?, scope: read_scope(get(value, "scope")?)?, cut: read_cut(get(value, "cut")?)?,
            policy: read_policy(get(value, "policy")?)?, admission: read_admission(get(value, "admission")?)?,
            respondent: FilingRespondent::Cid(id(get(respondent, "cid")?)?),
            calendar_year: i32_value(get(value, "calendar_year")?)?,
            reporting_utc_offset_seconds: i32_value(get(value, "reporting_utc_offset_seconds")?)?,
            revenue: read_selector(get(value, "revenue")?)?, filed_cos: read_selector(get(value, "filed_cos")?)?, basis,
        },
        sender_taint: read_label(get(value, "sender_taint")?)?, mapping: decode_source_input(get(value, "mapping_capture")?)?,
    };
    input.validate().map_err(|_| bad())?;
    Ok(input)
}

pub(crate) fn fingerprint(input: &RevCosInput) -> Result<Digest, RevCosInputError> {
    let mut bytes = b"fpline.rev-cos-declaration/1\0".to_vec();
    bytes.extend(json::encode(&payload(input).map_err(|_| invalid())?).map_err(|_| invalid())?);
    Ok(hash(&bytes))
}
pub fn encode_rev_cos_input(input: &RevCosInput) -> Result<Vec<u8>, RevCosInputError> {
    let payload = payload(input).map_err(|_| invalid())?;
    let restored = read_payload(&payload).map_err(|_| invalid())?;
    if fingerprint(&restored)? != fingerprint(input)? { return Err(invalid()); }
    let checksum = hash(&json::encode(&payload).map_err(|_| invalid())?);
    json::encode(&object([("schema", text(SCHEMA)), ("checksum", text(checksum)), ("payload", payload)]))
        .map_err(|_| invalid())
}
pub fn decode_rev_cos_input(bytes: &[u8]) -> Result<RevCosInput, RevCosInputError> {
    fn decode(bytes: &[u8]) -> Result<RevCosInput, FuelInputError> {
        if bytes.len() > MAX_REV_COS_DECLARATION_BYTES { return Err(bad()); }
        let value = json::parse(bytes).map_err(|_| bad())?;
        fields(&value, &["schema", "checksum", "payload"])?;
        if field(&value, "schema")? != SCHEMA { return Err(bad()); }
        let payload = get(&value, "payload")?;
        if hash(&json::encode(payload).map_err(|_| bad())?) != digest(get(&value, "checksum")?)? { return Err(bad()); }
        read_payload(payload)
    }
    let restored = decode(bytes).map_err(|_| invalid())?;
    if encode_rev_cos_input(&restored)? != bytes { return Err(invalid()); }
    Ok(restored)
}
