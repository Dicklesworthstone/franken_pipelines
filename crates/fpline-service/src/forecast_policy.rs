//! Typed forecast-resolution policy in the existing blinded registration opening.
use std::collections::BTreeMap;

use fpline_core::{Digest, WorldId};
use fpline_envelope::JsonValue;
use fpline_forecast::resolved_score::{ForecastResolutionRule, ResolutionTarget, ResolutionVintage};
use fpline_forecast::{ForecastEstimand, ForecastRegistration, LedgerForecastError};

const FIELDS: [&str; 7] = [
    "source_locator", "target_end_unix_secs", "vintage", "first_disclosure_search",
    "information_cutoff_unix_secs", "source_policy", "time_policy",
];

fn invalid(message: &'static str) -> LedgerForecastError {
    LedgerForecastError::InvalidRegistration(message)
}

pub(super) fn read(
    input: &JsonValue, world: &WorldId, question: &str, respondent: &str,
    target_start: i64, estimand: ForecastEstimand, t1_nowcast: bool,
) -> Result<ForecastResolutionRule, LedgerForecastError> {
    if estimand != ForecastEstimand::Observable {
        return Err(LedgerForecastError::EstimandEvidenceRequired);
    }
    let JsonValue::Object(fields) = input else {
        return Err(invalid("resolution_policy must be an object"));
    };
    if fields.len() != FIELDS.len() || !FIELDS.iter().all(|key| fields.contains_key(*key)) {
        return Err(invalid("resolution_policy requires exactly the registered source, support, vintage, disclosure, cutoff and two verifier fields"));
    }
    let string = |key: &str| fields.get(key).and_then(JsonValue::as_str)
        .ok_or_else(|| invalid("resolution policy text field requires a string"));
    let seconds = |key: &str| match fields.get(key) {
        Some(JsonValue::Number(value)) => value.parse::<i64>()
            .map_err(|_| invalid("resolution policy time must be an integer Unix timestamp")),
        _ => Err(invalid("resolution policy time must be an integer Unix timestamp")),
    };
    let pin = |key: &str| Digest::parse_hex(string(key)?)
        .map_err(|_| invalid("resolution policy verifier identities must be lowercase BLAKE3 digests"));
    let vintage = match fields.get("vintage") {
        Some(JsonValue::String(value)) if value == "first_published" => ResolutionVintage::FirstPublished,
        Some(JsonValue::Object(named)) if named.len() == 1 => ResolutionVintage::Named(
            named.get("named").and_then(JsonValue::as_str)
                .ok_or_else(|| invalid("named vintage requires exactly one named string"))?.to_owned(),
        ),
        _ => return Err(invalid("vintage requires first_published or an object with a named string")),
    };
    let rule = ForecastResolutionRule {
        target: ResolutionTarget {
            world: world.clone(), question: question.to_owned(), respondent: respondent.to_owned(),
            source_locator: string("source_locator")?.to_owned(), target_start,
            target_end_exclusive: seconds("target_end_unix_secs")?, vintage,
        },
        first_disclosure_search: string("first_disclosure_search")?.to_owned(),
        information_cutoff_unix_secs: seconds("information_cutoff_unix_secs")?,
        source_policy: pin("source_policy")?, time_policy: pin("time_policy")?,
    };
    if t1_nowcast { rule.validate_t1_fields()?; } else { rule.validate_fields()?; }
    Ok(rule)
}

/// Reconstruct from the same private bytes used to verify the blinded opening.
/// Legacy free-form descriptions remain visible in their existing text field.
pub(super) fn reviewer_view(registration: &ForecastRegistration) -> Option<JsonValue> {
    let rule = ForecastResolutionRule::for_registration(registration).ok()?;
    Some(resolution_view(&rule))
}

/// Export the same CLI policy before registration and after opening.
pub(crate) fn resolution_view(rule: &ForecastResolutionRule) -> JsonValue {
    let vintage = match &rule.target.vintage {
        ResolutionVintage::FirstPublished => JsonValue::string("first_published"),
        ResolutionVintage::Named(name) => JsonValue::Object(BTreeMap::from([
            ("named".into(), JsonValue::string(name)),
        ])),
    };
    JsonValue::Object(BTreeMap::from([
        ("source_locator".into(), JsonValue::string(&rule.target.source_locator)),
        ("target_end_unix_secs".into(), JsonValue::Number(rule.target.target_end_exclusive.to_string())),
        ("vintage".into(), vintage),
        ("first_disclosure_search".into(), JsonValue::string(&rule.first_disclosure_search)),
        ("information_cutoff_unix_secs".into(), JsonValue::Number(rule.information_cutoff_unix_secs.to_string())),
        ("source_policy".into(), JsonValue::string(rule.source_policy.to_hex())),
        ("time_policy".into(), JsonValue::string(rule.time_policy.to_hex())),
    ]))
}
