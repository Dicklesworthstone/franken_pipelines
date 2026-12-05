//! Versioned evidence needed to reproduce a committed forecast resolution.
//!
//! This codec preserves the calculation inputs. Replaying it does not authenticate
//! a timestamp authority or replace the independently pinned receipt verifier.

use std::collections::BTreeMap;

use fpline_core::{CanonicalF64, Digest};
use fpline_envelope::JsonValue;
use fpline_forecast::{
    BlindedCommitment, BlindingNonce, DisclosureEvidence, EventSpace, ForecastOutcome,
    ForecastRegistration, ForecastResolution, IndependentTimeReceipt, QuantitySpace,
    TimeReceiptKind, resolve_forecast,
};

use super::{decode_hex_bytes, hex_bytes, json_u64};

const SCHEMA: &str = "fpline.forecast_resolution/2";

pub(super) fn resolution_data(resolved: &ForecastResolution) -> BTreeMap<String, JsonValue> {
    let mut data = BTreeMap::from([
        ("registration_id".into(), JsonValue::string(&resolved.registration_id)),
        ("disposition".into(), JsonValue::string(resolved.disposition.as_str())),
        ("resolution_digest".into(), JsonValue::string(resolved.resolution_digest.to_hex())),
    ]);
    if let Some(score) = &resolved.primary_score {
        data.insert("rule".into(), JsonValue::string(format!("{:?}", score.contract().rule())));
        data.insert("primary_loss".into(), score.loss().finite().map_or_else(
            || JsonValue::string("+inf"),
            |value| JsonValue::string(format!("{:.12}", value.get())),
        ));
    }
    if let Some(score) = &resolved.secondary_log_score {
        data.insert("log_loss".into(), score.loss().finite().map_or_else(
            || JsonValue::string("+inf"),
            |value| JsonValue::string(format!("{:.12}", value.get())),
        ));
    }
    if let Some(coverage) = resolved.coverage_diagnostic {
        data.insert("interval_covered".into(), JsonValue::Bool(coverage.covered()));
    }
    data
}

pub(super) fn resolution_record(
    resolved: &ForecastResolution,
    receipt: &IndependentTimeReceipt,
    disclosure: &DisclosureEvidence,
    outcome: Option<&ForecastOutcome>,
    void_reason: Option<&str>,
) -> BTreeMap<String, JsonValue> {
    let mut record = resolution_data(resolved);
    record.insert("schema".into(), JsonValue::string(SCHEMA));
    record.insert("commitment_digest".into(), JsonValue::string(resolved.commitment_digest.to_hex()));
    record.insert("question_id".into(), JsonValue::string(&disclosure.question_id));
    record.insert("respondent_id".into(), JsonValue::string(&disclosure.respondent_id));
    record.insert("receipt_unix_secs".into(), JsonValue::Number(receipt.receipt_unix_secs.to_string()));
    record.insert("disclosure_unix_secs".into(), JsonValue::Number(disclosure.earliest_public_disclosure_unix_secs.to_string()));
    record.insert("trust_anchor_digest".into(), JsonValue::string(receipt.trust_anchor_digest.to_hex()));
    record.insert("proof_hex".into(), JsonValue::string(hex_bytes(&receipt.proof_bytes)));
    record.insert("disclosure_locator".into(), JsonValue::string(&disclosure.disclosure_locator));
    record.insert("observation_source_digest".into(), JsonValue::string(disclosure.observation_source_digest.to_hex()));
    match &receipt.kind {
        TimeReceiptKind::Rfc3161Tsa { authority_id, token_digest } => {
            record.insert("receipt_kind".into(), JsonValue::string("rfc3161_tsa"));
            record.insert("tsa_authority".into(), JsonValue::string(authority_id));
            record.insert("receipt_token_digest".into(), JsonValue::string(token_digest.to_hex()));
        }
        TimeReceiptKind::TransparencyLog { log_id, checkpoint_index, inclusion_proof_digest } => {
            record.insert("receipt_kind".into(), JsonValue::string("transparency_log"));
            record.insert("log_id".into(), JsonValue::string(log_id));
            record.insert("checkpoint_index".into(), JsonValue::unsigned(*checkpoint_index));
            record.insert("receipt_token_digest".into(), JsonValue::string(inclusion_proof_digest.to_hex()));
        }
    }
    let outcome = match outcome {
        Some(ForecastOutcome::Real { space, value }) => JsonValue::Object(BTreeMap::from([
            ("kind".into(), JsonValue::string("real")),
            ("quantity".into(), JsonValue::string(space.quantity())),
            ("unit".into(), JsonValue::string(space.unit())),
            // Preserve the exact canonical binary64 operand, not its display precision.
            ("value_bits".into(), JsonValue::string(value.to_bits().to_string())),
        ])),
        Some(ForecastOutcome::Binary { event, occurred }) => JsonValue::Object(BTreeMap::from([
            ("kind".into(), JsonValue::string("binary")),
            ("event".into(), JsonValue::string(event.id())),
            ("occurred".into(), JsonValue::Bool(*occurred)),
        ])),
        None => JsonValue::Null,
    };
    record.insert("outcome".into(), outcome);
    record.insert("void_reason".into(), void_reason.map_or(JsonValue::Null, JsonValue::string));
    record
}

pub(super) fn replay_resolution(
    record: &JsonValue,
    registration: &ForecastRegistration,
    commitment: &BlindedCommitment,
    nonce: BlindingNonce,
) -> Result<ForecastResolution, String> {
    if record.get("schema").and_then(JsonValue::as_str) != Some(SCHEMA) {
        return Err("forecast resolution lacks a supported complete replay record; legacy scores require their original evidence".into());
    }
    if text(record, "registration_id")? != commitment.registration_id
        || digest(record, "commitment_digest")? != commitment.commitment_digest
    {
        return Err("forecast resolution does not bind its committed registration".into());
    }
    let token_digest = digest(record, "receipt_token_digest")?;
    let kind = match text(record, "receipt_kind")? {
        "rfc3161_tsa" => TimeReceiptKind::Rfc3161Tsa {
            authority_id: text(record, "tsa_authority")?.to_owned(),
            token_digest,
        },
        "transparency_log" => TimeReceiptKind::TransparencyLog {
            log_id: text(record, "log_id")?.to_owned(),
            checkpoint_index: record.get("checkpoint_index").and_then(json_u64)
                .ok_or("forecast resolution missing checkpoint_index")?,
            inclusion_proof_digest: token_digest,
        },
        _ => return Err("forecast resolution has an unsupported receipt kind".into()),
    };
    let receipt = IndependentTimeReceipt {
        commitment_digest: commitment.commitment_digest,
        receipt_unix_secs: timestamp(record, "receipt_unix_secs")?,
        trust_anchor_digest: digest(record, "trust_anchor_digest")?,
        proof_bytes: decode_hex_bytes(text(record, "proof_hex")?).map_err(str::to_owned)?,
        kind,
    };
    let disclosure = DisclosureEvidence {
        question_id: text(record, "question_id")?.to_owned(),
        respondent_id: text(record, "respondent_id")?.to_owned(),
        earliest_public_disclosure_unix_secs: timestamp(record, "disclosure_unix_secs")?,
        disclosure_locator: text(record, "disclosure_locator")?.to_owned(),
        observation_source_digest: digest(record, "observation_source_digest")?,
    };
    let outcome = match record.get("outcome") {
        Some(JsonValue::Null) => None,
        Some(value @ JsonValue::Object(_)) => match text(value, "kind")? {
            "real" => {
                let bits = text(value, "value_bits")?.parse::<u64>()
                    .map_err(|_| "forecast resolution has invalid outcome bits")?;
                Some(ForecastOutcome::Real {
                    space: QuantitySpace::new(text(value, "quantity")?, text(value, "unit")?)
                        .map_err(|error| format!("forecast outcome space: {error}"))?,
                    value: CanonicalF64::new(f64::from_bits(bits))
                        .map_err(|error| format!("forecast outcome value: {error}"))?,
                })
            }
            "binary" => {
                let Some(JsonValue::Bool(occurred)) = value.get("occurred") else {
                    return Err("forecast resolution missing binary outcome".into());
                };
                Some(ForecastOutcome::Binary {
                    event: EventSpace::new(text(value, "event")?)
                        .map_err(|error| format!("forecast outcome event: {error}"))?,
                    occurred: *occurred,
                })
            }
            _ => return Err("forecast resolution has an unsupported outcome kind".into()),
        },
        _ => return Err("forecast resolution missing outcome evidence".into()),
    };
    let void_reason = match record.get("void_reason") {
        Some(JsonValue::Null) => None,
        Some(JsonValue::String(reason)) => Some(reason.as_str()),
        _ => return Err("forecast resolution missing void disposition evidence".into()),
    };
    let resolved = resolve_forecast(registration, commitment, nonce, &receipt, &disclosure, outcome.as_ref(), void_reason)
        .map_err(|error| format!("forecast resolution replay: {error}"))?;
    let expected = resolution_data(&resolved);
    for key in ["registration_id", "disposition", "resolution_digest", "rule", "primary_loss", "log_loss", "interval_covered"] {
        if record.get(key) != expected.get(key) {
            return Err(format!("forecast resolution replay disagrees with committed {key}"));
        }
    }
    Ok(resolved)
}

fn text<'a>(record: &'a JsonValue, key: &str) -> Result<&'a str, String> {
    record.get(key).and_then(JsonValue::as_str)
        .ok_or_else(|| format!("forecast resolution missing {key}"))
}

fn digest(record: &JsonValue, key: &str) -> Result<Digest, String> {
    Digest::parse_hex(text(record, key)?)
        .map_err(|error| format!("forecast resolution invalid {key}: {error}"))
}

fn timestamp(record: &JsonValue, key: &str) -> Result<i64, String> {
    record.get(key).and_then(json_u64).and_then(|value| i64::try_from(value).ok())
        .ok_or_else(|| format!("forecast resolution missing {key}"))
}
