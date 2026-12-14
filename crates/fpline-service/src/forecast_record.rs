//! Versioned evidence needed to reproduce a committed forecast resolution.
//!
//! This codec preserves the calculation inputs. Replaying it does not authenticate
//! a timestamp authority or replace the independently pinned receipt verifier.

use std::collections::BTreeMap;

use fpline_core::{CanonicalF64, Digest, WorldId, hash::hash};
use fpline_envelope::{IdempotencyKey, JsonValue, json};
use fpline_forecast::{
    BlindedCommitment, BlindingNonce, DisclosureEvidence, EventSpace, ForecastOutcome,
    ForecastCorrection, ForecastRegistration, ForecastResolution, IndependentTimeReceipt,
    QuantitySpace, RegisteredLaw, ResolutionDisposition, TimeReceiptKind, correct_resolution,
    ledger::replay_recorded_resolution,
};

use super::{decode_hex_bytes, hex_bytes, json_u64};

const SCHEMA: &str = "fpline.forecast_resolution/2";
const CORRECTION_SCHEMA: &str = "fpline.forecast_correction/1";
const EVIDENCE_SCHEMA: &str = "fpline.forecast_correction_evidence/1";
pub(super) const MAX_CORRECTION_EVIDENCE_BYTES: usize = 65_536;
pub(super) const MAX_CORRECTION_TEXT_BYTES: usize = 4_096;

/// Presentation derived from the opened law. Keep the original commitment,
/// idempotency outcome and archived registration bytes stable.
pub(super) fn scoring_fields(law: &RegisteredLaw) -> BTreeMap<String, JsonValue> {
    use fpline_forecast::{ElicitedObject, ForecastScoreChannel};
    let representation = crate::forecast_filing::representation(law);
    let Ok(contract) = law.score_contract(ForecastScoreChannel::Primary) else { return BTreeMap::new(); };
    let object = match contract.elicited_object() {
        ElicitedObject::FullDistribution => "full_distribution",
        ElicitedObject::CentralInterval => "central_interval",
        ElicitedObject::FiniteQuantiles => "finite_quantiles",
        ElicitedObject::BinaryProbability => "binary_probability",
        ElicitedObject::DensityOnDeclaredMeasure => "density_on_declared_measure",
    };
    BTreeMap::from([
        ("representation".into(), JsonValue::string(representation.schema_name())),
        ("elicited_object".into(), JsonValue::string(object)),
        ("score_rule".into(), JsonValue::string(crate::forecast_filing::score_name(contract.rule()))),
    ])
}

/// Authorized reviewer materialization. Exact bits accompany readable values;
/// the separate canonical opening remains the source of commitment identity.
pub(super) fn registration_data(registration: &ForecastRegistration) -> BTreeMap<String, JsonValue> {
    let law = law_data(&registration.law);
    let mut data = BTreeMap::from([
        ("world".into(), JsonValue::string(registration.world.to_string())),
        ("question_id".into(), JsonValue::string(&registration.question_id)),
        ("respondent_id".into(), JsonValue::string(&registration.respondent_id)),
        ("anchor_id".into(), JsonValue::string(&registration.anchor_id)),
        ("author_principal".into(), JsonValue::string(&registration.author_principal)),
        ("estimand".into(), JsonValue::string(registration.estimand.as_str())),
        ("target_start_unix_secs".into(), JsonValue::Number(registration.target_start_unix_secs.to_string())),
        ("disclosure_search_rule".into(), JsonValue::string(&registration.disclosure_search_rule)),
        ("law".into(), JsonValue::Object(law)),
        ("source_digests".into(), JsonValue::Array(registration.source_digests.iter()
            .map(|digest| JsonValue::string(digest.to_hex())).collect())),
        ("is_nowcast_at_issue".into(), JsonValue::Bool(registration.is_nowcast_at_issue)),
    ]);
    data.extend(scoring_fields(&registration.law));
    if let Some(seal) = registration.comparator_digest() {
        data.insert("comparator_digest".into(), JsonValue::string(seal.to_hex()));
    }
    if let Some(policy) = super::forecast_policy::reviewer_view(registration) {
        data.insert("resolution_policy".into(), policy);
    }
    data
}

pub(super) fn law_data(law: &RegisteredLaw) -> BTreeMap<String, JsonValue> {
    match law {
        RegisteredLaw::Gaussian { space, mean, std_dev } => BTreeMap::from([
            ("kind".into(), JsonValue::string("gaussian")),
            ("quantity".into(), JsonValue::string(space.quantity())),
            ("unit".into(), JsonValue::string(space.unit())),
            ("mean".into(), JsonValue::string(mean.get().to_string())),
            ("std_dev".into(), JsonValue::string(std_dev.get().to_string())),
            ("mean_bits".into(), JsonValue::string(mean.to_bits().to_string())),
            ("std_dev_bits".into(), JsonValue::string(std_dev.to_bits().to_string())),
        ]),
        RegisteredLaw::CentralInterval { space, lower, upper, alpha } => BTreeMap::from([
            ("kind".into(), JsonValue::string("interval")),
            ("quantity".into(), JsonValue::string(space.quantity())),
            ("unit".into(), JsonValue::string(space.unit())),
            ("lower".into(), JsonValue::string(lower.get().to_string())),
            ("upper".into(), JsonValue::string(upper.get().to_string())),
            ("alpha".into(), JsonValue::string(alpha.value().get().to_string())),
            ("lower_bits".into(), JsonValue::string(lower.to_bits().to_string())),
            ("upper_bits".into(), JsonValue::string(upper.to_bits().to_string())),
            ("alpha_bits".into(), JsonValue::string(alpha.value().to_bits().to_string())),
        ]),
        RegisteredLaw::GaussianMixture(mixture) => super::forecast_mixture::data(mixture),
        RegisteredLaw::FiniteDiscrete(law) => table_data(
            "discrete", law.support()[0].space(),
            law.support().iter().zip(law.weights()).map(|(atom, weight)| [atom.value(), weight.value()]),
        ),
        RegisteredLaw::Quantiles(law) => table_data(
            "quantiles", law.rule().space(),
            law.rule().levels().iter().zip(law.values()).zip(law.rule().weights())
                .map(|((level, value), weight)| [level.value(), value.value(), weight.value()]),
        ),
        RegisteredLaw::Bernoulli { event, probability } => BTreeMap::from([
            ("kind".into(), JsonValue::string("bernoulli")),
            ("event".into(), JsonValue::string(event.id())),
            ("probability".into(), JsonValue::string(probability.value().get().to_string())),
            ("probability_bits".into(), JsonValue::string(probability.value().to_bits().to_string())),
        ]),
    }
}

/// Use one row format for submitted tables, authorized openings and private
/// recovery. Decimal input is converted to canonical binary64 exactly once.
fn table_data<const N: usize>(
    kind: &str,
    space: &QuantitySpace,
    rows: impl Iterator<Item = [CanonicalF64; N]>,
) -> BTreeMap<String, JsonValue> {
    let (points, bits): (Vec<_>, Vec<_>) = rows.map(|row| {
        let decimal = row.iter().map(|x| JsonValue::string(x.get().to_string())).collect();
        let bits = row.iter().map(|x| JsonValue::string(x.to_bits().to_string())).collect();
        (JsonValue::Array(decimal), JsonValue::Array(bits))
    }).unzip();
    BTreeMap::from([
        ("kind".into(), JsonValue::string(kind)),
        ("quantity".into(), JsonValue::string(space.quantity())),
        ("unit".into(), JsonValue::string(space.unit())),
        ("law_points".into(), JsonValue::Array(points)),
        ("point_bits".into(), JsonValue::Array(bits)),
    ])
}

#[derive(Clone, Copy)]
pub(super) enum PointEncoding { Decimal, Bits }

impl PointEncoding {
    pub(super) fn parse(self, entry: &JsonValue) -> Result<CanonicalF64, String> {
        let string = entry.as_str().ok_or("forecast point entries must be strings")?;
        let value = match self {
            PointEncoding::Decimal => string.parse::<f64>().map_err(|_| "invalid decimal in forecast point")?,
            PointEncoding::Bits => f64::from_bits(string.parse::<u64>().map_err(|_| "invalid bit pattern in forecast point")?),
        };
        CanonicalF64::new(value).map_err(|e| e.to_string())
    }
}

fn table_rows<const N: usize>(
    input: Option<&JsonValue>,
    encoding: PointEncoding,
) -> Result<Vec<[CanonicalF64; N]>, String> {
    let Some(JsonValue::Array(points)) = input else {
        return Err("forecast law requires an array of points".into());
    };
    if points.is_empty() || points.len() > 4096 {
        return Err("forecast law must contain between 1 and 4096 points".into());
    }
    points.iter().map(|point| {
        let JsonValue::Array(entries) = point else { return Err("forecast point must be an array".into()) };
        let entries: &[JsonValue; N] = entries.as_slice().try_into().map_err(|_| "incorrect forecast point width")?;
        let mut values = [CanonicalF64::new(0.0).map_err(|e| e.to_string())?; N];
        for (slot, entry) in values.iter_mut().zip(entries) {
            *slot = encoding.parse(entry)?;
        }
        Ok(values)
    }).collect()
}

pub(super) fn table_law(
    kind: &str,
    space: QuantitySpace,
    input: Option<&JsonValue>,
    encoding: PointEncoding,
) -> Result<RegisteredLaw, String> {
    use fpline_forecast::{DiscreteDistribution, PositiveWeight, Probability, QuantileForecast, QuantileRule, TargetValue};
    let weight = |x| PositiveWeight::new(x).map_err(|e| e.to_string());
    match kind {
        "discrete" => {
            let mut atoms = Vec::new();
            let mut weights = Vec::new();
            for [atom, mass] in table_rows(input, encoding)? {
                atoms.push(TargetValue::new(space.clone(), atom));
                weights.push(weight(mass)?);
            }
            DiscreteDistribution::new(atoms, weights).map(RegisteredLaw::FiniteDiscrete).map_err(|e| e.to_string())
        }
        "quantiles" => {
            let mut levels = Vec::new();
            let mut values = Vec::new();
            let mut weights = Vec::new();
            for [level, value, importance] in table_rows(input, encoding)? {
                levels.push(Probability::new(level).map_err(|e| e.to_string())?);
                values.push(TargetValue::new(space.clone(), value));
                weights.push(weight(importance)?);
            }
            let rule = QuantileRule::new(space, levels, weights).map_err(|e| e.to_string())?;
            QuantileForecast::new(rule, values).map(RegisteredLaw::Quantiles).map_err(|e| e.to_string())
        }
        _ => Err("unsupported tabulated forecast law".into()),
    }
}

pub(super) fn exclusion_disposition(kind: &str, reason: &str) -> Result<ResolutionDisposition, String> {
    if reason.trim().is_empty() || reason.len() > MAX_CORRECTION_TEXT_BYTES {
        return Err("correction reason must contain 1..4096 bytes of nonblank text".into());
    }
    match kind {
        "withheld" => Ok(ResolutionDisposition::Withheld { reason: reason.trim().to_owned() }),
        "uncounted" => Ok(ResolutionDisposition::Uncounted { reason: reason.trim().to_owned() }),
        _ => Err("correction must be withheld or uncounted; it cannot grant counted eligibility".into()),
    }
}

pub(super) fn correction_evidence(locator: &str, bytes: &[u8]) -> Result<JsonValue, String> {
    if locator.trim().is_empty() || locator.len() > MAX_CORRECTION_TEXT_BYTES {
        return Err("evidence_locator must contain 1..4096 bytes of nonblank text".into());
    }
    if bytes.is_empty() || bytes.len() > MAX_CORRECTION_EVIDENCE_BYTES {
        return Err("correction evidence must contain 1..65536 bytes".into());
    }
    Ok(JsonValue::Object(BTreeMap::from([
        ("schema".into(), JsonValue::string(EVIDENCE_SCHEMA)),
        ("locator".into(), JsonValue::string(locator.trim())),
        ("content_hex".into(), JsonValue::string(hex_bytes(bytes))),
    ])))
}

pub(super) fn correction_evidence_digest(evidence: &JsonValue) -> Result<Digest, String> {
    if text(evidence, "schema")? != EVIDENCE_SCHEMA {
        return Err("unsupported forecast correction evidence schema".into());
    }
    let raw = text(evidence, "content_hex")?;
    if raw.len() > MAX_CORRECTION_EVIDENCE_BYTES * 2 {
        return Err("forecast correction evidence exceeds the byte limit".into());
    }
    let bytes = decode_hex_bytes(raw).map_err(str::to_owned)?;
    let canonical = correction_evidence(text(evidence, "locator")?, &bytes)?;
    if &canonical != evidence {
        return Err("forecast correction evidence is not canonical".into());
    }
    let bytes = json::encode(&canonical).map_err(|error| error.to_string())?;
    Ok(hash(&bytes))
}

pub(super) fn correction_record(
    original: &ForecastResolution,
    correction: &ForecastCorrection,
    evidence: JsonValue,
    author_principal: &str,
) -> BTreeMap<String, JsonValue> {
    BTreeMap::from([
        ("schema".into(), JsonValue::string(CORRECTION_SCHEMA)),
        ("registration_id".into(), JsonValue::string(&correction.registration_id)),
        ("original_resolution_digest".into(), JsonValue::string(original.resolution_digest.to_hex())),
        ("prior_proof_digest".into(), JsonValue::string(correction.prior_resolution_digest.to_hex())),
        ("correction_digest".into(), JsonValue::string(correction.correction_digest.to_hex())),
        ("disposition".into(), JsonValue::string(correction.new_disposition.as_str())),
        ("reason".into(), correction.new_disposition.reason().map_or(JsonValue::Null, JsonValue::string)),
        ("evidence_blake3".into(), JsonValue::string(correction.evidence_digest.to_hex())),
        ("evidence".into(), evidence),
        ("author_principal".into(), JsonValue::string(author_principal)),
    ])
}

/// Recompute every exclusion against its actual predecessor and exact retained
/// evidence. The evidence is an operator submission, not authenticated TSA proof.
pub(super) fn replay_correction(
    record: &JsonValue,
    original: &ForecastResolution,
    prior: Option<&ForecastCorrection>,
    world: &WorldId,
) -> Result<ForecastCorrection, String> {
    if text(record, "schema")? != CORRECTION_SCHEMA
        || text(record, "registration_id")? != original.registration_id
        || digest(record, "original_resolution_digest")? != original.resolution_digest
    {
        return Err("forecast correction does not bind its original resolution".into());
    }
    let disposition = exclusion_disposition(text(record, "disposition")?, text(record, "reason")?)?;
    if disposition.reason() != Some(text(record, "reason")?) {
        return Err("forecast correction reason is not canonical".into());
    }
    let evidence = record.get("evidence").ok_or("forecast correction missing retained evidence")?;
    let evidence_digest = correction_evidence_digest(evidence)?;
    let correction = match prior {
        Some(prior) => prior.append(disposition, evidence_digest),
        None => correct_resolution(original, disposition, evidence_digest),
    }.map_err(|error| format!("forecast correction replay: {error}"))?;
    let author = text(record, "author_principal")?;
    if author.trim().is_empty() {
        return Err("forecast correction has no author".into());
    }
    let raw_key = text(record, "_idem_raw_key")?;
    let key = IdempotencyKey::parse(raw_key).map_err(|error| error.to_string())?;
    if key.world() != world || key.family() != "fc"
        || text(record, "_idem_key")? != super::scoped_idem_key(world, author, raw_key)
        || text(record, "_idem_principal")? != author
        || text(record, "_idem_status_ref")? != correction.correction_digest.to_hex()
        || digest(record, "_idem_req_digest")?.to_hex() != text(record, "_idem_req_digest")?
    {
        return Err("forecast correction has inconsistent idempotency ownership".into());
    }
    let expected = correction_record(original, &correction, evidence.clone(), author);
    let JsonValue::Object(fields) = record else {
        return Err("forecast correction must be an object".into());
    };
    if fields.keys().any(|key| !expected.contains_key(key) && !matches!(key.as_str(),
        "_idem_key" | "_idem_raw_key" | "_idem_req_digest" | "_idem_principal" | "_idem_status_ref"
    )) {
        return Err("forecast correction contains unsupported fields".into());
    }
    for (key, value) in &expected {
        if record.get(key) != Some(value) {
            return Err(format!("forecast correction replay disagrees with committed {key}"));
        }
    }
    Ok(correction)
}

pub(super) fn visible_record(record: &JsonValue) -> BTreeMap<String, JsonValue> {
    match record {
        JsonValue::Object(map) => map.iter().filter(|(key, _)| !key.starts_with("_idem_"))
            .map(|(key, value)| (key.clone(), value.clone())).collect(),
        _ => BTreeMap::new(),
    }
}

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

pub(super) fn receipt_fields(receipt: &IndependentTimeReceipt) -> BTreeMap<String, JsonValue> {
    let mut record = BTreeMap::new();
    record.insert("receipt_unix_secs".into(), JsonValue::Number(receipt.receipt_unix_secs.to_string()));
    record.insert("trust_anchor_digest".into(), JsonValue::string(receipt.trust_anchor_digest.to_hex()));
    record.insert("proof_hex".into(), JsonValue::string(hex_bytes(&receipt.proof_bytes)));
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
    record
}

/// Recheck the committed opening and the frozen policy without consulting current keys.
/// Each timing-verification request authenticates the retained proof under the installed policy.
pub(super) fn replay_attached_receipt(
    record: &JsonValue, registration: &ForecastRegistration, commitment: &BlindedCommitment,
) -> Result<IndependentTimeReceipt, String> {
    if text(record, "schema")? != "fpline.forecast_receipt/1"
        || text(record, "registration_id")? != commitment.registration_id
        || digest(record, "commitment_digest")? != commitment.commitment_digest {
        return Err("forecast receipt names a different committed opening".into());
    }
    let receipt = retained_time_receipt(record, commitment)?;
    receipt.validate_for(commitment).map_err(|error| error.to_string())?;
    let rule = fpline_forecast::resolved_score::ForecastResolutionRule::for_registration(registration)
        .map_err(|error| error.to_string())?;
    if receipt.trust_anchor_digest != rule.time_policy || !matches!(receipt.kind, TimeReceiptKind::TransparencyLog { .. }) {
        return Err("recorded forecast receipt differs from the registered log policy".into());
    }
    Ok(receipt)
}

pub(super) fn check_receipt_at_resolution(early: &JsonValue, resolved: &JsonValue, commitment: &BlindedCommitment)
    -> Result<(), String> {
    if retained_time_receipt(early, commitment)? != retained_time_receipt(resolved, commitment)? {
        return Err("forecast resolution substituted the pre-outcome receipt".into());
    }
    Ok(())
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
    record.insert("disclosure_unix_secs".into(), JsonValue::Number(disclosure.earliest_public_disclosure_unix_secs.to_string()));
    record.insert("disclosure_locator".into(), JsonValue::string(&disclosure.disclosure_locator));
    record.insert("observation_source_digest".into(), JsonValue::string(disclosure.observation_source_digest.to_hex()));
    record.extend(receipt_fields(receipt));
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
    let receipt = retained_time_receipt(record, commitment)?;
    let disclosure = retained_disclosure(record)?;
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
    let resolved = replay_recorded_resolution(registration, commitment, nonce, &receipt, &disclosure,
        outcome.as_ref(), void_reason, digest(record, "resolution_digest")?)
        .map_err(|error| format!("forecast resolution replay: {error}"))?;
    let expected = resolution_data(&resolved);
    for key in ["registration_id", "disposition", "resolution_digest", "rule", "primary_loss", "log_loss", "interval_covered"] {
        if record.get(key) != expected.get(key) {
            return Err(format!("forecast resolution replay disagrees with committed {key}"));
        }
    }
    Ok(resolved)
}

pub(super) fn retained_time_receipt(
    record: &JsonValue, commitment: &BlindedCommitment,
) -> Result<IndependentTimeReceipt, String> {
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
    Ok(receipt)
}

pub(super) fn retained_observation_source(record: &JsonValue) -> Result<Digest, String> {
    digest(record, "observation_source_digest")
}

pub(super) fn retained_disclosure(record: &JsonValue) -> Result<DisclosureEvidence, String> {
    Ok(DisclosureEvidence {
        question_id: text(record, "question_id")?.to_owned(),
        respondent_id: text(record, "respondent_id")?.to_owned(),
        earliest_public_disclosure_unix_secs: retained_disclosure_time(record)?,
        disclosure_locator: text(record, "disclosure_locator")?.to_owned(),
        observation_source_digest: retained_observation_source(record)?,
    })
}

pub(super) fn retained_disclosure_time(record: &JsonValue) -> Result<i64, String> {
    timestamp(record, "disclosure_unix_secs")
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
