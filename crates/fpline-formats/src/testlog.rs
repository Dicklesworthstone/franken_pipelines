//! `FMT-TESTLOG-1` (`fpline.testlog/1`) neutral canonical NDJSON wire codec
//! (BD-013 PR2, BDF-005, §39.12, §57.2).
//!
//! Responsibilities in S0 (`fpline-formats`):
//! - Canonical 24-key wire ordering, exact JSON serialization (no superfluous whitespace),
//!   version dispatch (`fpline.testlog/1` at v1; `0`, `2`, or unknown refused),
//!   tagged `seed` (`{kind, value}`, rejecting deprecated top-level `seed_commitment`),
//!   canonical key-sorted `inputs` + `inputs_digest` (`blake3:` via `fpline-core::hash`),
//!   and stream `log_digest` / `trace_digest`.
//! - Semantic validation, scorer custody, and sample-protocol qualification stay on the
//!   BD-042 side of the interface.

use std::collections::BTreeMap;

use fpline_core::class::{ClassifiedOutput, FieldClass, OutputClass, OutputSchema};
use fpline_core::hash::{Digest32, hash};

use crate::error::FormatError;
use crate::kit::VersionPolicy;

/// Canonical schema string for `FMT-TESTLOG-1` v1.
pub const FMT_TESTLOG_1_SCHEMA: &str = "fpline.testlog/1";

/// Schema prefix before the version number (`fpline.testlog/<v>`).
pub const FMT_TESTLOG_SCHEMA_PREFIX: &str = "fpline.testlog/";

/// Current shipped version of `FMT-TESTLOG-1` (no predecessor at v1).
pub const FMT_TESTLOG_1_VERSION: u16 = 1;

/// Maximum byte length of a single `FMT-TESTLOG-1` NDJSON line (1 MiB, bounded before parse).
pub const MAX_TESTLOG_LINE_BYTES: usize = 1024 * 1024;

/// Maximum JSON nesting depth enforced during decoding.
pub const MAX_JSON_DEPTH: usize = 32;

/// Live version-dispatch policy for `FMT-TESTLOG-1` (`current = 1`, `min_shipped = 1`).
pub const FMT_TESTLOG_1_POLICY: VersionPolicy = VersionPolicy {
    format_name: "FMT-TESTLOG-1",
    current: FMT_TESTLOG_1_VERSION,
    min_shipped: 1,
};

/// Exact 24 canonical keys of `FMT-TESTLOG-1` (`fpline.testlog/1`) in canonical order.
pub const CANONICAL_TESTLOG_KEYS: &[&str; 24] = &[
    "schema",
    "ts",
    "run_id",
    "seq",
    "bead",
    "gate",
    "stage",
    "step",
    "seed",
    "inputs",
    "inputs_digest",
    "expected",
    "observed",
    "cmp",
    "tolerance_id",
    "verdict",
    "decision",
    "reason",
    "refusal",
    "fault",
    "exec",
    "vt_ns",
    "elapsed_ms",
    "crash_pack",
];

/// Valid `seed.kind` discriminants in `FMT-TESTLOG-1`.
pub const VALID_SEED_KINDS: &[&str] = &["lab", "generator", "fixture", "commitment", "none"];

/// Minimal ordered JSON value preserving exact key order for strict canonical verification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JsonValue {
    Null,
    Bool(bool),
    /// Exact numeric lexeme preserved verbatim so canonical encoding never suffers `f64` drift.
    Number(String),
    Str(String),
    Array(Vec<JsonValue>),
    /// Ordered `(key, value)` pairs preserving wire key order for canonical-order validation.
    Object(Vec<(String, JsonValue)>),
}

impl JsonValue {
    /// Looks up a field in an object by key.
    #[must_use]
    pub fn get(&self, key: &str) -> Option<&Self> {
        let Self::Object(entries) = self else {
            return None;
        };
        entries.iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }

    /// Borrows string value.
    #[must_use]
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::Str(s) => Some(s.as_str()),
            _ => None,
        }
    }

    /// Borrows object entries.
    #[must_use]
    pub fn as_object(&self) -> Option<&[(String, Self)]> {
        match self {
            Self::Object(entries) => Some(entries.as_slice()),
            _ => None,
        }
    }

    /// Parses a non-negative integer value if this is an integer number.
    #[must_use]
    pub fn as_u64(&self) -> Option<u64> {
        match self {
            Self::Number(raw) => raw.parse::<u64>().ok(),
            _ => None,
        }
    }

    /// Serializes into compact canonical JSON (no extra whitespace, minimal escapes).
    #[must_use]
    pub fn to_compact_json(&self) -> String {
        let mut out = String::new();
        self.write_compact(&mut out);
        out
    }

    fn write_compact(&self, out: &mut String) {
        match self {
            Self::Null => out.push_str("null"),
            Self::Bool(true) => out.push_str("true"),
            Self::Bool(false) => out.push_str("false"),
            Self::Number(raw) => out.push_str(raw),
            Self::Str(s) => write_json_string(out, s),
            Self::Array(items) => {
                out.push('[');
                for (i, item) in items.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    item.write_compact(out);
                }
                out.push(']');
            }
            Self::Object(entries) => {
                out.push('{');
                for (i, (k, v)) in entries.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    write_json_string(out, k);
                    out.push(':');
                    v.write_compact(out);
                }
                out.push('}');
            }
        }
    }
}

/// Tagged `seed` value on an `FMT-TESTLOG-1` record (`Exact`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SeedTag {
    None,
    Lab(String),
    Generator { value: String, range: Option<String> },
    Fixture(String),
    /// Sealed run commitment published by `fpline-scored` (raw seed bytes never appear).
    Commitment(String),
}

impl SeedTag {
    /// Converts this tagged seed to its canonical [`JsonValue`] object representation.
    #[must_use]
    pub fn to_json(&self) -> JsonValue {
        match self {
            Self::None => JsonValue::Object(vec![
                ("kind".to_owned(), JsonValue::Str("none".to_owned())),
                ("value".to_owned(), JsonValue::Null),
            ]),
            Self::Lab(v) => JsonValue::Object(vec![
                ("kind".to_owned(), JsonValue::Str("lab".to_owned())),
                ("value".to_owned(), JsonValue::Str(v.clone())),
            ]),
            Self::Generator { value, range } => {
                let mut fields = vec![
                    ("kind".to_owned(), JsonValue::Str("generator".to_owned())),
                    ("value".to_owned(), JsonValue::Str(value.clone())),
                ];
                if let Some(r) = range {
                    fields.push(("range".to_owned(), JsonValue::Str(r.clone())));
                }
                JsonValue::Object(fields)
            }
            Self::Fixture(v) => JsonValue::Object(vec![
                ("kind".to_owned(), JsonValue::Str("fixture".to_owned())),
                ("value".to_owned(), JsonValue::Str(v.clone())),
            ]),
            Self::Commitment(v) => JsonValue::Object(vec![
                ("kind".to_owned(), JsonValue::Str("commitment".to_owned())),
                ("value".to_owned(), JsonValue::Str(v.clone())),
            ]),
        }
    }

    /// Parses and validates a tagged `seed` JSON object.
    pub fn from_json(val: &JsonValue) -> Result<Self, FormatError> {
        let Some(entries) = val.as_object() else {
            return Err(FormatError::MalformedPayload {
                detail: "seed must be a JSON object".to_owned(),
            });
        };
        let kind = val
            .get("kind")
            .and_then(JsonValue::as_str)
            .ok_or(FormatError::MissingField { field: "seed.kind" })?;
        if !VALID_SEED_KINDS.contains(&kind) {
            return Err(FormatError::MalformedPayload {
                detail: format!("invalid seed.kind `{kind}`"),
            });
        }
        let value = val
            .get("value")
            .ok_or(FormatError::MissingField { field: "seed.value" })?;
        match kind {
            "none" => {
                if entries.len() != 2 || *value != JsonValue::Null {
                    return Err(FormatError::MalformedPayload {
                        detail: "seed kind=none requires exact {kind, value: null}".to_owned(),
                    });
                }
                Ok(Self::None)
            }
            "commitment" => {
                let s = value.as_str().filter(|s| !s.is_empty()).ok_or_else(|| {
                    FormatError::MalformedPayload {
                        detail: "seed kind=commitment requires non-empty string commitment".to_owned(),
                    }
                })?;
                if entries.len() != 2 {
                    return Err(FormatError::MalformedPayload {
                        detail: "unexpected extra keys in commitment seed".to_owned(),
                    });
                }
                Ok(Self::Commitment(s.to_owned()))
            }
            "generator" => {
                let s = value
                    .as_str()
                    .filter(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
                    .ok_or_else(|| FormatError::MalformedPayload {
                        detail: "seed kind=generator requires u64 decimal string value".to_owned(),
                    })?;
                let mut range = None;
                for (k, v) in entries {
                    match k.as_str() {
                        "kind" | "value" => {}
                        "range" => {
                            let rs = v.as_str().ok_or_else(|| FormatError::MalformedPayload {
                                detail: "seed.range must be a string".to_owned(),
                            })?;
                            range = Some(rs.to_owned());
                        }
                        other => {
                            return Err(FormatError::MalformedPayload {
                                detail: format!("unexpected key `{other}` in generator seed"),
                            });
                        }
                    }
                }
                Ok(Self::Generator {
                    value: s.to_owned(),
                    range,
                })
            }
            "lab" => {
                let s = value.as_str().filter(|s| !s.is_empty()).ok_or_else(|| {
                    FormatError::MalformedPayload {
                        detail: "seed kind=lab requires non-empty string value".to_owned(),
                    }
                })?;
                if entries.len() != 2 {
                    return Err(FormatError::MalformedPayload {
                        detail: "unexpected extra keys in lab seed".to_owned(),
                    });
                }
                Ok(Self::Lab(s.to_owned()))
            }
            "fixture" => {
                let s = value.as_str().filter(|s| !s.is_empty()).ok_or_else(|| {
                    FormatError::MalformedPayload {
                        detail: "seed kind=fixture requires non-empty string value".to_owned(),
                    }
                })?;
                if entries.len() != 2 {
                    return Err(FormatError::MalformedPayload {
                        detail: "unexpected extra keys in fixture seed".to_owned(),
                    });
                }
                Ok(Self::Fixture(s.to_owned()))
            }
            _ => Err(FormatError::MalformedPayload {
                detail: format!("unknown seed kind `{kind}`"),
            }),
        }
    }
}

/// Neutral `FMT-TESTLOG-1` (`fpline.testlog/1`) wire record (`BitwisePortable`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TestlogRecord {
    pub schema: String,
    pub ts: String,
    pub run_id: String,
    pub seq: u64,
    pub bead: String,
    pub gate: Option<String>,
    pub stage: Option<String>,
    pub step: String,
    pub seed: SeedTag,
    pub inputs: BTreeMap<String, String>,
    pub inputs_digest: String,
    pub expected: JsonValue,
    pub observed: JsonValue,
    pub cmp: String,
    pub tolerance_id: Option<String>,
    pub verdict: String,
    pub decision: String,
    pub reason: Option<String>,
    pub refusal: JsonValue,
    pub fault: JsonValue,
    pub exec: JsonValue,
    pub vt_ns: Option<String>,
    pub elapsed_ms: String,
    pub crash_pack: Option<String>,
}

impl TestlogRecord {
    /// Computes the canonical `blake3:` `inputs_digest` over sorted `inputs` JSON
    /// using `fpline-core::hash::hash`.
    #[must_use]
    pub fn compute_inputs_digest(inputs: &BTreeMap<String, String>) -> String {
        let obj = JsonValue::Object(
            inputs
                .iter()
                .map(|(k, v)| (k.clone(), JsonValue::Str(v.clone())))
                .collect(),
        );
        hash(obj.to_compact_json().as_bytes()).to_prefixed_hex()
    }

    /// Converts this record into its exact 24-key canonical [`JsonValue`].
    #[must_use]
    pub fn to_canonical_json_value(&self) -> JsonValue {
        let opt_s = |o: &Option<String>| match o {
            Some(s) => JsonValue::Str(s.clone()),
            None => JsonValue::Null,
        };
        let inputs_val = JsonValue::Object(
            self.inputs
                .iter()
                .map(|(k, v)| (k.clone(), JsonValue::Str(v.clone())))
                .collect(),
        );
        JsonValue::Object(vec![
            ("schema".to_owned(), JsonValue::Str(self.schema.clone())),
            ("ts".to_owned(), JsonValue::Str(self.ts.clone())),
            ("run_id".to_owned(), JsonValue::Str(self.run_id.clone())),
            ("seq".to_owned(), JsonValue::Number(self.seq.to_string())),
            ("bead".to_owned(), JsonValue::Str(self.bead.clone())),
            ("gate".to_owned(), opt_s(&self.gate)),
            ("stage".to_owned(), opt_s(&self.stage)),
            ("step".to_owned(), JsonValue::Str(self.step.clone())),
            ("seed".to_owned(), self.seed.to_json()),
            ("inputs".to_owned(), inputs_val),
            (
                "inputs_digest".to_owned(),
                JsonValue::Str(self.inputs_digest.clone()),
            ),
            ("expected".to_owned(), self.expected.clone()),
            ("observed".to_owned(), self.observed.clone()),
            ("cmp".to_owned(), JsonValue::Str(self.cmp.clone())),
            ("tolerance_id".to_owned(), opt_s(&self.tolerance_id)),
            ("verdict".to_owned(), JsonValue::Str(self.verdict.clone())),
            ("decision".to_owned(), JsonValue::Str(self.decision.clone())),
            ("reason".to_owned(), opt_s(&self.reason)),
            ("refusal".to_owned(), self.refusal.clone()),
            ("fault".to_owned(), self.fault.clone()),
            ("exec".to_owned(), self.exec.clone()),
            ("vt_ns".to_owned(), opt_s(&self.vt_ns)),
            (
                "elapsed_ms".to_owned(),
                JsonValue::Number(self.elapsed_ms.clone()),
            ),
            ("crash_pack".to_owned(), opt_s(&self.crash_pack)),
        ])
    }

    /// Serializes this record as a single canonical JSON line (no trailing `\n`).
    pub fn encode_line(&self) -> Result<String, FormatError> {
        encode_testlog_line(self)
    }

    /// Builds the trace-canonical JSON line (volatile fields `ts`, `run_id`, `elapsed_ms`,
    /// `crash_pack`, and `run.start` `host`/`runner` stripped) matching `testlog_v1.py`.
    #[must_use]
    pub fn to_trace_json_line(&self) -> String {
        let JsonValue::Object(entries) = self.to_canonical_json_value() else {
            return String::new();
        };
        let mut kept = Vec::with_capacity(entries.len());
        for (k, v) in entries {
            if matches!(k.as_str(), "ts" | "run_id" | "elapsed_ms" | "crash_pack") {
                continue;
            }
            if self.seq == 0 && k == "observed" {
                kept.push((k, strip_run_start_volatile_observed(v)));
            } else {
                kept.push((k, v));
            }
        }
        JsonValue::Object(kept).to_compact_json()
    }
}

impl ClassifiedOutput for TestlogRecord {
    fn output_schema() -> OutputSchema {
        OutputSchema {
            type_name: "fpline_formats::testlog::TestlogRecord",
            authoritative: true,
            fields: vec![
                FieldClass::classified("schema", OutputClass::Exact),
                FieldClass::classified("seq", OutputClass::Exact),
                FieldClass::classified("step", OutputClass::Exact),
                FieldClass::classified("seed", OutputClass::Exact),
                FieldClass::classified("inputs_digest", OutputClass::BitwisePortable),
                FieldClass::classified("verdict", OutputClass::Exact),
            ],
        }
    }
}

/// Decoded `FMT-TESTLOG-1` NDJSON stream plus its `fpline-core::hash` digests (`BitwisePortable`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TestlogStream {
    pub records: Vec<TestlogRecord>,
    pub log_digest: Digest32,
    pub trace_digest: Digest32,
}

impl ClassifiedOutput for TestlogStream {
    fn output_schema() -> OutputSchema {
        OutputSchema {
            type_name: "fpline_formats::testlog::TestlogStream",
            authoritative: true,
            fields: vec![
                FieldClass::classified("records", OutputClass::BitwisePortable),
                FieldClass::classified("log_digest", OutputClass::BitwisePortable),
                FieldClass::classified("trace_digest", OutputClass::BitwisePortable),
            ],
        }
    }
}

fn strip_run_start_volatile_observed(obs: JsonValue) -> JsonValue {
    let JsonValue::Object(mut top) = obs else {
        return obs;
    };
    for (k, v) in &mut top {
        if k == "v"
            && let JsonValue::Object(inner) = v
        {
            inner.retain(|(ik, _)| ik != "host" && ik != "runner");
        }
    }
    JsonValue::Object(top)
}

/// Validates schema version and digests on a [`TestlogRecord`] and emits its canonical JSON line.
pub fn encode_testlog_line(rec: &TestlogRecord) -> Result<String, FormatError> {
    parse_testlog_schema_version(&rec.schema)?;
    let expected_digest = TestlogRecord::compute_inputs_digest(&rec.inputs);
    if rec.inputs_digest != expected_digest {
        return Err(FormatError::DigestMismatch {
            field: "inputs_digest",
        });
    }
    let line = rec.to_canonical_json_value().to_compact_json();
    if line.len() > MAX_TESTLOG_LINE_BYTES {
        return Err(FormatError::LengthExceedsBound {
            declared: line.len() as u64,
            max: MAX_TESTLOG_LINE_BYTES,
        });
    }
    Ok(line)
}

/// Decodes and strictly validates a single canonical `FMT-TESTLOG-1` (`fpline.testlog/1`) JSON line.
///
/// Rejects:
/// - lines exceeding `MAX_TESTLOG_LINE_BYTES`,
/// - deprecated top-level `seed_commitment`,
/// - missing fields or non-canonical key order / whitespace (`NonCanonicalEncoding`),
/// - unsupported schema version (`fpline.testlog/0`, `fpline.testlog/2`, unknown schema),
/// - unsorted `inputs` keys (`NonCanonicalOrder`),
/// - mismatched `inputs_digest` (`DigestMismatch`),
/// - invalid `seed` tag or invalid `verdict`.
pub fn decode_testlog_line(line: &str) -> Result<TestlogRecord, FormatError> {
    if line.len() > MAX_TESTLOG_LINE_BYTES {
        return Err(FormatError::LengthExceedsBound {
            declared: line.len() as u64,
            max: MAX_TESTLOG_LINE_BYTES,
        });
    }
    if line.is_empty() {
        return Err(FormatError::Truncated {
            expected: 2,
            actual: 0,
        });
    }

    let val = parse_json_strict(line)?;
    let Some(entries) = val.as_object() else {
        return Err(FormatError::MalformedPayload {
            detail: "FMT-TESTLOG-1 record must be a JSON object".to_owned(),
        });
    };

    // Explicitly refuse deprecated top-level `seed_commitment` before generic key-count errors.
    if entries.iter().any(|(k, _)| k == "seed_commitment") {
        return Err(FormatError::ForbiddenField {
            field: "seed_commitment",
        });
    }

    // Check schema & version first so version swaps produce `UnsupportedVersion` deterministically.
    let schema = val
        .get("schema")
        .and_then(JsonValue::as_str)
        .ok_or(FormatError::MissingField { field: "schema" })?;
    parse_testlog_schema_version(schema)?;

    // Check every required key is present (missing-field error precedes order check).
    for &req in CANONICAL_TESTLOG_KEYS {
        if !entries.iter().any(|(k, _)| k == req) {
            return Err(FormatError::MissingField { field: req });
        }
    }

    // Exact 24-key canonical order check (no extra keys, no reordered keys).
    if entries.len() != CANONICAL_TESTLOG_KEYS.len() {
        return Err(FormatError::NonCanonicalEncoding {
            detail: "unexpected extra keys in FMT-TESTLOG-1 record",
        });
    }
    for (idx, &expected_key) in CANONICAL_TESTLOG_KEYS.iter().enumerate() {
        if entries[idx].0 != expected_key {
            return Err(FormatError::NonCanonicalEncoding {
                detail: "FMT-TESTLOG-1 keys are not in canonical 24-key order",
            });
        }
    }

    // Strict byte-for-byte canonical JSON check (rejects extra whitespace or non-minimal escapes).
    if val.to_compact_json() != line {
        return Err(FormatError::NonCanonicalEncoding {
            detail: "FMT-TESTLOG-1 line is not canonical compact JSON",
        });
    }

    let req_str = |k: &'static str| -> Result<String, FormatError> {
        val.get(k)
            .and_then(JsonValue::as_str)
            .map(ToOwned::to_owned)
            .ok_or_else(|| FormatError::MalformedPayload {
                detail: format!("field `{k}` must be a string"),
            })
    };
    let opt_str = |k: &'static str| -> Result<Option<String>, FormatError> {
        match val.get(k) {
            Some(JsonValue::Null) => Ok(None),
            Some(JsonValue::Str(s)) => Ok(Some(s.clone())),
            _ => Err(FormatError::MalformedPayload {
                detail: format!("field `{k}` must be a string or null"),
            }),
        }
    };

    let seq = val
        .get("seq")
        .and_then(JsonValue::as_u64)
        .ok_or_else(|| FormatError::MalformedPayload {
            detail: "field `seq` must be a non-negative integer".to_owned(),
        })?;
    let seed = SeedTag::from_json(val.get("seed").ok_or(FormatError::MissingField {
        field: "seed",
    })?)?;

    // Inputs object must be strictly key-sorted (`prev < cur`) with string values.
    let Some(in_entries) = val.get("inputs").and_then(JsonValue::as_object) else {
        return Err(FormatError::MalformedPayload {
            detail: "field `inputs` must be a JSON object".to_owned(),
        });
    };
    let mut inputs = BTreeMap::new();
    let mut prev_in_key: Option<&str> = None;
    for (k, v) in in_entries {
        if let Some(p) = prev_in_key {
            match p.as_bytes().cmp(k.as_bytes()) {
                std::cmp::Ordering::Less => {}
                std::cmp::Ordering::Equal => {
                    return Err(FormatError::DuplicateKey {
                        context: "fmt_testlog_1.inputs",
                    });
                }
                std::cmp::Ordering::Greater => {
                    return Err(FormatError::NonCanonicalOrder {
                        context: "fmt_testlog_1.inputs",
                    });
                }
            }
        }
        let dig = v.as_str().ok_or_else(|| FormatError::MalformedPayload {
            detail: format!("inputs.{k} must be a digest string"),
        })?;
        prev_in_key = Some(k.as_str());
        inputs.insert(k.clone(), dig.to_owned());
    }

    let inputs_digest = req_str("inputs_digest")?;
    let computed_in_dig = TestlogRecord::compute_inputs_digest(&inputs);
    if inputs_digest != computed_in_dig {
        return Err(FormatError::DigestMismatch {
            field: "inputs_digest",
        });
    }

    let verdict = req_str("verdict")?;
    if !matches!(verdict.as_str(), "PASS" | "FAIL" | "NOT-RUN") {
        return Err(FormatError::MalformedPayload {
            detail: format!("invalid verdict `{verdict}`"),
        });
    }

    let elapsed_ms = match val.get("elapsed_ms") {
        Some(JsonValue::Number(raw)) if !raw.starts_with('-') => raw.clone(),
        _ => {
            return Err(FormatError::MalformedPayload {
                detail: "field `elapsed_ms` must be a non-negative JSON number".to_owned(),
            });
        }
    };

    Ok(TestlogRecord {
        schema: schema.to_owned(),
        ts: req_str("ts")?,
        run_id: req_str("run_id")?,
        seq,
        bead: req_str("bead")?,
        gate: opt_str("gate")?,
        stage: opt_str("stage")?,
        step: req_str("step")?,
        seed,
        inputs,
        inputs_digest,
        expected: val.get("expected").cloned().unwrap_or(JsonValue::Null),
        observed: val.get("observed").cloned().unwrap_or(JsonValue::Null),
        cmp: req_str("cmp")?,
        tolerance_id: opt_str("tolerance_id")?,
        verdict,
        decision: req_str("decision")?,
        reason: opt_str("reason")?,
        refusal: val.get("refusal").cloned().unwrap_or(JsonValue::Null),
        fault: val.get("fault").cloned().unwrap_or(JsonValue::Null),
        exec: val.get("exec").cloned().unwrap_or(JsonValue::Null),
        vt_ns: opt_str("vt_ns")?,
        elapsed_ms,
        crash_pack: opt_str("crash_pack")?,
    })
}

/// Encodes a sequence of `FMT-TESTLOG-1` records into canonical LF-terminated NDJSON bytes.
pub fn encode_testlog_stream(records: &[TestlogRecord]) -> Result<Vec<u8>, FormatError> {
    if records.len() < 3 {
        return Err(FormatError::MalformedPayload {
            detail: "FMT-TESTLOG-1 stream requires run.start, >=1 step, and run.end".to_owned(),
        });
    }
    let mut out = String::new();
    for rec in records {
        let line = encode_testlog_line(rec)?;
        out.push_str(&line);
        out.push('\n');
    }
    Ok(out.into_bytes())
}

/// Decodes and validates a complete canonical LF-terminated `FMT-TESTLOG-1` NDJSON stream,
/// verifying run boundaries (`run.start` .. `run.end`), monotonic `seq`, consistent `run_id`,
/// and computing both `log_digest` and `trace_digest` via `fpline-core::hash::hash`.
pub fn decode_testlog_stream(bytes: &[u8]) -> Result<TestlogStream, FormatError> {
    if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        return Err(FormatError::NonCanonicalEncoding {
            detail: "UTF-8 BOM is forbidden in FMT-TESTLOG-1",
        });
    }
    if bytes.is_empty() {
        return Err(FormatError::Truncated {
            expected: 3,
            actual: 0,
        });
    }
    if !bytes.ends_with(b"\n") {
        return Err(FormatError::Truncated {
            expected: bytes.len() + 1,
            actual: bytes.len(),
        });
    }
    let text = std::str::from_utf8(bytes).map_err(|_| FormatError::InvalidUtf8 {
        field: "fmt_testlog_1.stream",
    })?;
    if text.contains('\r') {
        return Err(FormatError::NonCanonicalEncoding {
            detail: "CRLF is forbidden in FMT-TESTLOG-1; use LF only",
        });
    }

    let raw_lines: Vec<&str> = text.strip_suffix('\n').unwrap_or(text).split('\n').collect();
    if raw_lines.len() < 3 {
        return Err(FormatError::MalformedPayload {
            detail: "FMT-TESTLOG-1 stream must contain run.start, >=1 step, and run.end".to_owned(),
        });
    }

    let mut records = Vec::with_capacity(raw_lines.len());
    let mut trace_buf = String::new();
    let mut expected_run_id: Option<String> = None;

    for (idx, line) in raw_lines.iter().enumerate() {
        let rec = decode_testlog_line(line)?;
        if rec.seq != idx as u64 {
            return Err(FormatError::MalformedPayload {
                detail: format!("non-contiguous seq {} at line {idx}", rec.seq),
            });
        }
        match &expected_run_id {
            None => expected_run_id = Some(rec.run_id.clone()),
            Some(rid) if *rid != rec.run_id => {
                return Err(FormatError::MalformedPayload {
                    detail: format!("run_id changed at seq {idx}"),
                });
            }
            Some(_) => {}
        }
        trace_buf.push_str(&rec.to_trace_json_line());
        trace_buf.push('\n');
        records.push(rec);
    }

    if records[0].step != "run.start" {
        return Err(FormatError::MalformedPayload {
            detail: "first FMT-TESTLOG-1 record must be run.start".to_owned(),
        });
    }
    if records[records.len() - 1].step != "run.end" {
        return Err(FormatError::MalformedPayload {
            detail: "final FMT-TESTLOG-1 record must be run.end".to_owned(),
        });
    }

    Ok(TestlogStream {
        records,
        log_digest: hash(bytes),
        trace_digest: hash(trace_buf.as_bytes()),
    })
}

fn parse_testlog_schema_version(schema: &str) -> Result<u16, FormatError> {
    let Some(ver_str) = schema.strip_prefix(FMT_TESTLOG_SCHEMA_PREFIX) else {
        return Err(FormatError::MalformedPayload {
            detail: format!("unexpected FMT-TESTLOG-1 schema `{schema}`"),
        });
    };
    if ver_str.is_empty() || !ver_str.bytes().all(|b| b.is_ascii_digit()) {
        return Err(FormatError::MalformedPayload {
            detail: format!("malformed version suffix in `{schema}`"),
        });
    }
    let version = ver_str.parse::<u16>().map_err(|_| FormatError::UnsupportedVersion {
        format: FMT_TESTLOG_1_POLICY.format_name,
        version: u16::MAX,
        supported_current: FMT_TESTLOG_1_POLICY.current,
        supported_prev: FMT_TESTLOG_1_POLICY.previous(),
    })?;
    FMT_TESTLOG_1_POLICY.dispatch(version)?;
    Ok(version)
}

// ============================================================================
// Strict Pure-Rust Ordered JSON Parser & Escaper (zero external deps)
// ============================================================================

fn write_json_string(out: &mut String, s: &str) {
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{08}' => out.push_str("\\b"),
            '\u{0C}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                use core::fmt::Write;
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

struct JsonParser<'a> {
    src: &'a [u8],
    pos: usize,
}

fn parse_json_strict(input: &str) -> Result<JsonValue, FormatError> {
    let mut p = JsonParser {
        src: input.as_bytes(),
        pos: 0,
    };
    p.skip_ws();
    let val = p.parse_value(0)?;
    p.skip_ws();
    if p.pos != p.src.len() {
        return Err(FormatError::TrailingBytes {
            expected: p.pos,
            actual: p.src.len(),
        });
    }
    Ok(val)
}

impl<'a> JsonParser<'a> {
    fn peek(&self) -> Option<u8> {
        self.src.get(self.pos).copied()
    }

    fn skip_ws(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\t' | b'\r' | b'\n')) {
            self.pos += 1;
        }
    }

    fn parse_value(&mut self, depth: usize) -> Result<JsonValue, FormatError> {
        if depth > MAX_JSON_DEPTH {
            return Err(FormatError::LengthExceedsBound {
                declared: depth as u64,
                max: MAX_JSON_DEPTH,
            });
        }
        self.skip_ws();
        match self.peek() {
            Some(b'n') => self.expect_lit(b"null").map(|()| JsonValue::Null),
            Some(b't') => self.expect_lit(b"true").map(|()| JsonValue::Bool(true)),
            Some(b'f') => self.expect_lit(b"false").map(|()| JsonValue::Bool(false)),
            Some(b'"') => self.parse_string().map(JsonValue::Str),
            Some(b'[') => self.parse_array(depth + 1),
            Some(b'{') => self.parse_object(depth + 1),
            Some(b'-' | b'0'..=b'9') => self.parse_number().map(JsonValue::Number),
            Some(b) => Err(FormatError::MalformedPayload {
                detail: format!("unexpected JSON byte 0x{b:02x} at offset {}", self.pos),
            }),
            None => Err(FormatError::Truncated {
                expected: self.pos + 1,
                actual: self.src.len(),
            }),
        }
    }

    fn expect_lit(&mut self, lit: &[u8]) -> Result<(), FormatError> {
        if self.src.len().saturating_sub(self.pos) < lit.len() {
            return Err(FormatError::Truncated {
                expected: self.pos + lit.len(),
                actual: self.src.len(),
            });
        }
        if &self.src[self.pos..self.pos + lit.len()] != lit {
            return Err(FormatError::MalformedPayload {
                detail: format!("invalid JSON literal at offset {}", self.pos),
            });
        }
        self.pos += lit.len();
        Ok(())
    }

    fn parse_string(&mut self) -> Result<String, FormatError> {
        self.pos += 1; // opening '"'
        let mut out = String::new();
        while let Some(b) = self.peek() {
            match b {
                b'"' => {
                    self.pos += 1;
                    return Ok(out);
                }
                b'\\' => {
                    self.pos += 1;
                    let esc = self.peek().ok_or(FormatError::Truncated {
                        expected: self.pos + 1,
                        actual: self.src.len(),
                    })?;
                    self.pos += 1;
                    match esc {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'b' => out.push('\u{08}'),
                        b'f' => out.push('\u{0C}'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' => {
                            let code = self.parse_hex4()?;
                            let ch = if (0xD800..=0xDBFF).contains(&code) {
                                if self.src.get(self.pos..self.pos + 2) != Some(b"\\u") {
                                    return Err(FormatError::MalformedPayload {
                                        detail: "unpaired high surrogate in JSON string".to_owned(),
                                    });
                                }
                                self.pos += 2;
                                let low = self.parse_hex4()?;
                                if !(0xDC00..=0xDFFF).contains(&low) {
                                    return Err(FormatError::MalformedPayload {
                                        detail: "invalid low surrogate in JSON string".to_owned(),
                                    });
                                }
                                let cp = 0x10000
                                    + ((u32::from(code) - 0xD800) << 10)
                                    + (u32::from(low) - 0xDC00);
                                char::from_u32(cp).ok_or_else(|| FormatError::MalformedPayload {
                                    detail: "invalid surrogate codepoint".to_owned(),
                                })?
                            } else {
                                char::from_u32(u32::from(code)).ok_or_else(|| {
                                    FormatError::MalformedPayload {
                                        detail: "invalid \\uXXXX codepoint".to_owned(),
                                    }
                                })?
                            };
                            out.push(ch);
                        }
                        _ => {
                            return Err(FormatError::MalformedPayload {
                                detail: "invalid escape in JSON string".to_owned(),
                            });
                        }
                    }
                }
                0x00..=0x1F => {
                    return Err(FormatError::MalformedPayload {
                        detail: "unescaped control character in JSON string".to_owned(),
                    });
                }
                _ => {
                    let rest = std::str::from_utf8(&self.src[self.pos..]).map_err(|_| {
                        FormatError::InvalidUtf8 {
                            field: "json_string",
                        }
                    })?;
                    let ch = rest.chars().next().ok_or(FormatError::Truncated {
                        expected: self.pos + 1,
                        actual: self.src.len(),
                    })?;
                    self.pos += ch.len_utf8();
                    out.push(ch);
                }
            }
        }
        Err(FormatError::Truncated {
            expected: self.src.len() + 1,
            actual: self.src.len(),
        })
    }

    fn parse_hex4(&mut self) -> Result<u16, FormatError> {
        if self.src.len().saturating_sub(self.pos) < 4 {
            return Err(FormatError::Truncated {
                expected: self.pos + 4,
                actual: self.src.len(),
            });
        }
        let hex = std::str::from_utf8(&self.src[self.pos..self.pos + 4]).map_err(|_| {
            FormatError::MalformedPayload {
                detail: "invalid hex escape".to_owned(),
            }
        })?;
        self.pos += 4;
        u16::from_str_radix(hex, 16).map_err(|_| FormatError::MalformedPayload {
            detail: format!("invalid \\u{hex} escape"),
        })
    }

    fn parse_number(&mut self) -> Result<String, FormatError> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        match self.peek() {
            Some(b'0') => self.pos += 1,
            Some(b'1'..=b'9') => {
                self.pos += 1;
                while matches!(self.peek(), Some(b'0'..=b'9')) {
                    self.pos += 1;
                }
            }
            _ => {
                return Err(FormatError::MalformedPayload {
                    detail: format!("invalid JSON number at offset {start}"),
                });
            }
        }
        if self.peek() == Some(b'.') {
            self.pos += 1;
            if !matches!(self.peek(), Some(b'0'..=b'9')) {
                return Err(FormatError::MalformedPayload {
                    detail: "missing fractional digits in JSON number".to_owned(),
                });
            }
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            self.pos += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.pos += 1;
            }
            if !matches!(self.peek(), Some(b'0'..=b'9')) {
                return Err(FormatError::MalformedPayload {
                    detail: "missing exponent digits in JSON number".to_owned(),
                });
            }
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        let s = std::str::from_utf8(&self.src[start..self.pos]).map_err(|_| {
            FormatError::MalformedPayload {
                detail: "non-UTF8 JSON number".to_owned(),
            }
        })?;
        Ok(s.to_owned())
    }

    fn parse_array(&mut self, depth: usize) -> Result<JsonValue, FormatError> {
        self.pos += 1; // '['
        let mut items = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(JsonValue::Array(items));
        }
        loop {
            items.push(self.parse_value(depth)?);
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b']') => {
                    self.pos += 1;
                    return Ok(JsonValue::Array(items));
                }
                Some(_) => {
                    return Err(FormatError::MalformedPayload {
                        detail: format!("expected `,` or `]` at offset {}", self.pos),
                    });
                }
                None => {
                    return Err(FormatError::Truncated {
                        expected: self.src.len() + 1,
                        actual: self.src.len(),
                    });
                }
            }
        }
    }

    fn parse_object(&mut self, depth: usize) -> Result<JsonValue, FormatError> {
        self.pos += 1; // '{'
        let mut entries: Vec<(String, JsonValue)> = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(JsonValue::Object(entries));
        }
        loop {
            self.skip_ws();
            if self.peek() != Some(b'"') {
                return Err(FormatError::MalformedPayload {
                    detail: format!("expected JSON object string key at offset {}", self.pos),
                });
            }
            let key = self.parse_string()?;
            if entries.iter().any(|(k, _)| *k == key) {
                return Err(FormatError::DuplicateKey {
                    context: "fmt_testlog_1.json_object",
                });
            }
            self.skip_ws();
            if self.peek() != Some(b':') {
                return Err(FormatError::MalformedPayload {
                    detail: format!("expected `:` after JSON key at offset {}", self.pos),
                });
            }
            self.pos += 1;
            let val = self.parse_value(depth)?;
            entries.push((key, val));
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b'}') => {
                    self.pos += 1;
                    return Ok(JsonValue::Object(entries));
                }
                Some(_) => {
                    return Err(FormatError::MalformedPayload {
                        detail: format!("expected `,` or `}}` at offset {}", self.pos),
                    });
                }
                None => {
                    return Err(FormatError::Truncated {
                        expected: self.src.len() + 1,
                        actual: self.src.len(),
                    });
                }
            }
        }
    }
}
