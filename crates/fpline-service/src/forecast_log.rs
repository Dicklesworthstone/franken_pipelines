//! Owner-enrolled transparency logs for verifying a private forecast's blinded commitment.
use std::collections::BTreeMap;

use fpline_core::Digest;
use fpline_envelope::{JsonValue, json};
use fpline_forecast::transparency::PinnedLog;

use crate::ServiceNode;

mod enrollment;
pub(crate) fn enrolled_before(node: &ServiceNode, question: &str, policy: Digest, commit_seq: u64) -> bool {
    enrollment::enrolled_before(node, question, policy, commit_seq)
}

/// The question selects its enrolled logs. The immutable policy digest selects a particular
/// key pair and checkpoint, so a key rotation cannot reinterpret old forecast openings.
#[derive(Default)]
pub struct ForecastLogPolicies {
    logs: BTreeMap<String, BTreeMap<Digest, PinnedLog>>,
    enrolled: std::sync::OnceLock<enrollment::Index>,
}

impl ForecastLogPolicies {
    pub fn parse(bytes: &[u8]) -> Result<Self, &'static str> {
        let doc = json::parse(bytes).map_err(|_| "invalid forecast log configuration")?;
        exact_fields(&doc, &["schema", "logs"])?;
        if doc.get("schema").and_then(JsonValue::as_str) != Some("fpline.forecast-log-policies/1") {
            return Err("unknown forecast log configuration schema");
        }
        let Some(JsonValue::Array(rows)) = doc.get("logs") else { return Err("logs must be an array"); };
        if rows.len() > 1024 { return Err("too many forecast log policies"); }
        let mut policies = Self::default();
        for row in rows {
            exact_fields(row, &["question_id", "log_id", "log_key", "witness_key",
                "pinned_size", "pinned_root", "pinned_at_unix_secs"])?;
            let name = |key| row.get(key).and_then(JsonValue::as_str)
                .filter(|s| !s.is_empty() && s.len() <= 512 && s.trim() == *s && !s.chars().any(char::is_control))
                .ok_or("invalid forecast log identifier");
            let bytes32 = |key| -> Result<[u8; 32], &'static str> {
                let hex = name(key)?;
                let value = Digest::parse_hex(hex).map_err(|_| "expect 64 lowercase hexadecimal digits")?;
                if value.to_hex() != hex { return Err("expect 64 lowercase hexadecimal digits"); }
                Ok(*value.as_bytes())
            };
            let number = |key| match row.get(key) {
                Some(JsonValue::Number(value)) => value.parse::<u64>().map_err(|_| "invalid checkpoint integer"),
                _ => Err("invalid checkpoint integer"),
            };
            let log = PinnedLog::new(name("log_id")?, bytes32("log_key")?, bytes32("witness_key")?,
                number("pinned_size")?, bytes32("pinned_root")?,
                i64::try_from(number("pinned_at_unix_secs")?).map_err(|_| "checkpoint time overflow")?)
                .map_err(|_| "invalid log, independent witness, or pinned checkpoint")?;
            let entries = policies.logs.entry(name("question_id")?.to_owned()).or_default();
            if entries.insert(log.policy_digest(), log).is_some() {
                return Err("duplicate forecast log policy for the question");
            }
        }
        Ok(policies)
    }

    /// Stable lookup for operators preparing a registration's time_policy field.
    pub fn manifest(&self) -> JsonValue {
        JsonValue::Object(self.logs.iter().map(|(question, logs)| (question.clone(),
            JsonValue::Array(logs.keys().map(|id| JsonValue::string(id.to_hex())).collect())
        )).collect())
    }

    pub(crate) fn contains_question(&self, question: &str) -> bool { self.logs.contains_key(question) }

    pub(crate) fn find(&self, question: &str, policy: Digest) -> Option<&PinnedLog> {
        self.logs.get(question)?.get(&policy)
    }
}

fn exact_fields(input: &JsonValue, keys: &[&str]) -> Result<(), &'static str> {
    let JsonValue::Object(fields) = input else { return Err("expected a forecast log configuration object"); };
    if fields.len() != keys.len() || keys.iter().any(|key| !fields.contains_key(*key)) {
        return Err("unexpected forecast log configuration fields");
    }
    Ok(())
}

impl ServiceNode {
    /// Durably enroll each native trust policy before the first family commitment.
    /// An unsuccessful replacement withdraws this process's native verification authority.
    pub fn install_forecast_log_policies(&mut self, policies: ForecastLogPolicies) -> Result<(), String> {
        self.forecast_logs = ForecastLogPolicies::default();
        enrollment::enroll(self, &policies)?;
        self.forecast_logs = policies;
        Ok(())
    }
}
