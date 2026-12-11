//! Canonical captured selectors. Numeric prices, legal status, classifications
//! and cached calculations are not accepted as declaration fields.
use super::*;
use crate::fuel_inputs::{FuelInputError, codec::atoms::*};
use crate::harvest_store::{decode_source_input, encode_source_input};
use crate::notice_inputs::{decode_notice_input, encode_notice_input};
use crate::pct_inputs::codec::{movement, rate, read_movement, read_rate};
use crate::rev_cos_inputs::codec::{disposition, instruments, read_disposition, read_instruments};
use fpline_core::hash::hash;
use fpline_envelope::{JsonValue, json};

const SCHEMA: &str = "fpline.ceiling-input/1";
pub const MAX_CEILING_DECLARATION_BYTES: usize = json::MAX_BYTES;
fn bad() -> FuelInputError { FuelInputError::Invalid("invalid canonical movement ceiling declaration") }
fn invalid() -> CeilingInputError { CeilingInputError::Invalid("invalid canonical movement ceiling declaration") }

fn basis(value: &CeilingBasisSpec) -> Result<JsonValue, FuelInputError> {
    Ok(object([
        ("id", text(value.id.as_str())), ("movement", movement(&value.movement)?),
        ("disposition", disposition(&value.disposition)?), ("instruments", instruments(&value.instruments)?),
    ]))
}
fn read_basis(value: &JsonValue) -> Result<CeilingBasisSpec, FuelInputError> {
    fields(value, &["id", "movement", "disposition", "instruments"])?;
    Ok(CeilingBasisSpec {
        id: id(get(value, "id")?)?, movement: read_movement(get(value, "movement")?)?,
        disposition: read_disposition(get(value, "disposition")?)?,
        instruments: read_instruments(get(value, "instruments")?)?,
    })
}
fn seed(value: &CeilingSeedSpec) -> Result<JsonValue, FuelInputError> {
    Ok(match value {
        CeilingSeedSpec::Indexed { previous_basis, prior_ceiling, prior_rate } => object([
            ("kind", text("indexed")), ("previous_basis", basis(previous_basis)?),
            ("prior_ceiling", rate(prior_ceiling)?), ("prior_rate", rate(prior_rate)?),
        ]),
        CeilingSeedSpec::ResetFromNonIndex { previous_basis, prior_rate } => object([
            ("kind", text("reset_from_non_index")), ("previous_basis", basis(previous_basis)?),
            ("prior_rate", rate(prior_rate)?),
        ]),
        CeilingSeedSpec::InitialRate { rate: value } => object([
            ("kind", text("initial_rate")), ("rate", rate(value)?),
        ]),
    })
}
fn read_seed(value: &JsonValue) -> Result<CeilingSeedSpec, FuelInputError> {
    Ok(match field(value, "kind")? {
        "indexed" => {
            fields(value, &["kind", "previous_basis", "prior_ceiling", "prior_rate"])?;
            CeilingSeedSpec::Indexed {
                previous_basis: read_basis(get(value, "previous_basis")?)?,
                prior_ceiling: Box::new(read_rate(get(value, "prior_ceiling")?)?),
                prior_rate: read_rate(get(value, "prior_rate")?)?,
            }
        },
        "reset_from_non_index" => {
            fields(value, &["kind", "previous_basis", "prior_rate"])?;
            CeilingSeedSpec::ResetFromNonIndex {
                previous_basis: read_basis(get(value, "previous_basis")?)?,
                prior_rate: read_rate(get(value, "prior_rate")?)?,
            }
        },
        "initial_rate" => {
            fields(value, &["kind", "rate"])?;
            CeilingSeedSpec::InitialRate { rate: read_rate(get(value, "rate")?)? }
        },
        _ => return Err(bad()),
    })
}
fn notice(value: &NoticeInput) -> Result<JsonValue, FuelInputError> {
    json::parse(&encode_notice_input(value).map_err(|_| bad())?).map_err(|_| bad())
}
fn read_notice(value: &JsonValue) -> Result<NoticeInput, FuelInputError> {
    decode_notice_input(&json::encode(value).map_err(|_| bad())?).map_err(|_| bad())
}
fn payload(input: &CeilingInput) -> Result<JsonValue, FuelInputError> {
    input.validate().map_err(|_| bad())?;
    let spec = &input.spec;
    Ok(object([
        ("id", text(spec.id.as_str())), ("scope", scope(&spec.scope)), ("cut", cut(&spec.cut)),
        ("policy", policy(&spec.policy)), ("admission", admission(&spec.admission)?),
        ("index_year", number(spec.index_year)), ("reporting_utc_offset_seconds", number(spec.reporting_utc_offset_seconds)),
        ("evaluated_at_unix_seconds", number(spec.evaluated_at.unix_seconds())),
        ("basis_profile", text(CEILING_BASIS_PROFILE)),
        ("rules_version", text(fpline_tariff::ceiling::RULES_VERSION)),
        ("rounding_id", text(fpline_tariff::ceiling::ROUNDING_ID)),
        ("basis", basis(&spec.basis)?), ("seed", seed(&spec.seed)?),
        ("proposed_rate", encode_optional(spec.proposed_rate.as_ref(), rate)?),
        ("grandfathered_floor", encode_optional(spec.grandfathered_floor.as_ref(), rate)?),
        ("notice", encode_optional(spec.notice.as_ref(), notice)?),
        ("sender_taint", label(&input.sender_taint)?), ("mapping_capture", encode_source_input(&input.mapping)?),
    ]))
}
fn read_payload(value: &JsonValue) -> Result<CeilingInput, FuelInputError> {
    fields(value, &["id", "scope", "cut", "policy", "admission", "index_year", "reporting_utc_offset_seconds",
        "evaluated_at_unix_seconds", "basis_profile", "rules_version", "rounding_id", "basis", "seed",
        "proposed_rate", "grandfathered_floor", "notice", "sender_taint", "mapping_capture"])?;
    if field(value, "basis_profile")? != CEILING_BASIS_PROFILE
        || field(value, "rules_version")? != fpline_tariff::ceiling::RULES_VERSION
        || field(value, "rounding_id")? != fpline_tariff::ceiling::ROUNDING_ID
    { return Err(bad()); }
    let input = CeilingInput {
        spec: CeilingSpec {
            id: id(get(value, "id")?)?, scope: read_scope(get(value, "scope")?)?, cut: read_cut(get(value, "cut")?)?,
            policy: read_policy(get(value, "policy")?)?, admission: read_admission(get(value, "admission")?)?,
            index_year: i32_value(get(value, "index_year")?)?,
            reporting_utc_offset_seconds: i32_value(get(value, "reporting_utc_offset_seconds")?)?,
            evaluated_at: Instant::from_unix_seconds(integer(get(value, "evaluated_at_unix_seconds")?)?),
            basis: read_basis(get(value, "basis")?)?, seed: read_seed(get(value, "seed")?)?,
            proposed_rate: optional(get(value, "proposed_rate")?, read_rate)?,
            grandfathered_floor: optional(get(value, "grandfathered_floor")?, read_rate)?,
            notice: optional(get(value, "notice")?, read_notice)?,
        },
        sender_taint: read_label(get(value, "sender_taint")?)?,
        mapping: decode_source_input(get(value, "mapping_capture")?)?,
    };
    input.validate().map_err(|_| bad())?;
    Ok(input)
}
pub(crate) fn fingerprint(input: &CeilingInput) -> Result<Digest, CeilingInputError> {
    let mut bytes = b"fpline.ceiling-declaration/1\0".to_vec();
    bytes.extend(json::encode(&payload(input).map_err(|_| invalid())?).map_err(|_| invalid())?);
    Ok(hash(&bytes))
}
pub fn encode_ceiling_input(input: &CeilingInput) -> Result<Vec<u8>, CeilingInputError> {
    let payload = payload(input).map_err(|_| invalid())?;
    let restored = read_payload(&payload).map_err(|_| invalid())?;
    if fingerprint(&restored)? != fingerprint(input)? { return Err(invalid()); }
    let checksum = hash(&json::encode(&payload).map_err(|_| invalid())?);
    json::encode(&object([("schema", text(SCHEMA)), ("checksum", text(checksum)), ("payload", payload)]))
        .map_err(|_| invalid())
}
pub fn decode_ceiling_input(bytes: &[u8]) -> Result<CeilingInput, CeilingInputError> {
    fn decode(bytes: &[u8]) -> Result<CeilingInput, FuelInputError> {
        if bytes.len() > MAX_CEILING_DECLARATION_BYTES { return Err(bad()); }
        let value = json::parse(bytes).map_err(|_| bad())?;
        fields(&value, &["schema", "checksum", "payload"])?;
        if field(&value, "schema")? != SCHEMA { return Err(bad()); }
        let payload = get(&value, "payload")?;
        if hash(&json::encode(payload).map_err(|_| bad())?) != digest(get(&value, "checksum")?)? { return Err(bad()); }
        read_payload(payload)
    }
    let input = decode(bytes).map_err(|_| invalid())?;
    if encode_ceiling_input(&input)? != bytes { return Err(invalid()); }
    Ok(input)
}
