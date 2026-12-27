//! Self-checked `FMT-TESTLOG-1` (`fpline.testlog/1`) NDJSON record emitter (`BD-029`).
//!
//! Because `BD-029` is an ancestor of `BD-042` (`fpl-bd-042-c2s`), it builds canonical
//! records directly through `fpline-formats::testlog` (`BD-013`) and immediately checks
//! canonical decode roundtrip on every emitted line.

use crate::runner::{CaseEvidence, CaseVerdict};
use fpline_core::Digest;
use fpline_core::hash::hash;
use fpline_formats::CodecError;
use fpline_formats::testlog::{Record, SCHEMA, Value};
use std::collections::BTreeMap;

/// Tagged top-level `seed` object (`fpline.testlog/1`, `BD-029` / `BD-042`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SeedTag {
    /// No randomness (`{"kind":"none","value":null}`).
    None,
    /// Open deterministic `LabRuntime` seed (`{"kind":"lab","value":"<u64>"}`).
    Lab(u64),
    /// Sealed-run published commitment (`{"kind":"commitment","value":"blake3:<64hex>"}`).
    /// Raw sealed seed bytes never enter the log (`INV-SUB-33`).
    Commitment(Digest),
    /// Named fixture seed identifier.
    Fixture(String),
}

impl SeedTag {
    /// Convert to canonical `fpline_formats::testlog::Value`.
    #[must_use]
    pub fn to_value(&self) -> Value {
        match self {
            Self::None => Value::Object(vec![
                ("kind".into(), Value::string("none")),
                ("value".into(), Value::Null),
            ]),
            Self::Lab(s) => Value::Object(vec![
                ("kind".into(), Value::string("lab")),
                ("value".into(), Value::string(s.to_string())),
            ]),
            Self::Commitment(d) => Value::Object(vec![
                ("kind".into(), Value::string("commitment")),
                ("value".into(), Value::string(format!("blake3:{}", d.to_hex()))),
            ]),
            Self::Fixture(name) => Value::Object(vec![
                ("kind".into(), Value::string("fixture")),
                ("value".into(), Value::string(name.clone())),
            ]),
        }
    }
}

fn push_json_str(out: &mut String, s: &str) {
    use std::fmt::Write as _;
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\x08' => out.push_str("\\b"),
            '\x0c' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

/// Compute canonical `inputs_digest` (`blake3:<64hex>`) over compact sorted-key canonical JSON,
/// rejecting non-NFC keys/values to match `tests/e2e/testlog_v1.py` (`W14-LAB-13`).
pub fn compute_inputs_digest(inputs: &BTreeMap<String, String>) -> Result<String, CodecError> {
    let mut json = String::from("{");
    for (idx, (k, v)) in inputs.iter().enumerate() {
        if !fpline_formats::unicode::is_nfc(k) || !fpline_formats::unicode::is_nfc(v) {
            return Err(CodecError::NonCanonical("inputs"));
        }
        if idx > 0 {
            json.push(',');
        }
        push_json_str(&mut json, k);
        json.push(':');
        push_json_str(&mut json, v);
    }
    json.push('}');
    Ok(format!("blake3:{}", hash(json.as_bytes()).to_hex()))
}

/// Input arguments for building one self-validated `fpline.testlog/1` record.
#[derive(Clone, Debug)]
pub struct TestlogStep<'a> {
    pub ts: &'a str,
    pub run_id: &'a str,
    pub seq: u64,
    pub bead: &'a str,
    pub gate: Option<&'a str>,
    pub stage: Option<&'a str>,
    pub step: &'a str,
    pub seed: SeedTag,
    pub inputs: BTreeMap<String, String>,
    pub expected: Value,
    pub observed: Value,
    pub cmp: &'a str,
    pub tolerance_id: Option<&'a str>,
    pub verdict: &'a str,
    pub decision: &'a str,
    pub reason: Option<&'a str>,
    pub refusal: Option<(u16, &'a str)>,
    pub fault: Option<(&'a str, &'a str, u64, &'a str)>,
    pub vt_ns: Option<u64>,
    pub elapsed_ms: &'a str,
}

/// Build and roundtrip-verify a canonical `fpline.testlog/1` NDJSON [`Record`].
pub fn build_verified_record(step: TestlogStep<'_>) -> Result<Record, CodecError> {
    let inputs_digest = compute_inputs_digest(&step.inputs)?;
    let inputs_val = Value::Object(
        step.inputs
            .into_iter()
            .map(|(k, v)| (k, Value::string(v)))
            .collect(),
    );
    let refusal_val = match step.refusal {
        None => Value::Null,
        Some((code, title)) => Value::Object(vec![
            ("code".into(), Value::string(format!("FPLINE-REF-{code:03}"))),
            ("title".into(), Value::string(title)),
        ]),
    };
    let fault_val = match step.fault {
        None => Value::Null,
        Some((class, library, trial, control)) => Value::Object(vec![
            ("class".into(), Value::string(class)),
            ("library".into(), Value::string(library)),
            ("trial".into(), Value::unsigned(trial)),
            ("control".into(), Value::string(control)),
        ]),
    };
    let mut fields = BTreeMap::new();
    fields.insert("schema".into(), Value::string(SCHEMA));
    fields.insert("ts".into(), Value::string(step.ts));
    fields.insert("run_id".into(), Value::string(step.run_id));
    fields.insert("seq".into(), Value::unsigned(step.seq));
    fields.insert("bead".into(), Value::string(step.bead));
    fields.insert(
        "gate".into(),
        step.gate.map_or(Value::Null, Value::string),
    );
    fields.insert(
        "stage".into(),
        step.stage.map_or(Value::Null, Value::string),
    );
    fields.insert("step".into(), Value::string(step.step));
    fields.insert("seed".into(), step.seed.to_value());
    fields.insert("inputs".into(), inputs_val);
    fields.insert("inputs_digest".into(), Value::string(inputs_digest));
    fields.insert("expected".into(), step.expected);
    fields.insert("observed".into(), step.observed);
    fields.insert("cmp".into(), Value::string(step.cmp));
    fields.insert(
        "tolerance_id".into(),
        step.tolerance_id.map_or(Value::Null, Value::string),
    );
    fields.insert("verdict".into(), Value::string(step.verdict));
    fields.insert("decision".into(), Value::string(step.decision));
    fields.insert(
        "reason".into(),
        step.reason.map_or(Value::Null, Value::string),
    );
    fields.insert("refusal".into(), refusal_val);
    fields.insert("fault".into(), fault_val);
    fields.insert("exec".into(), Value::Null);
    fields.insert(
        "vt_ns".into(),
        step.vt_ns
            .map_or(Value::Null, |v| Value::string(v.to_string())),
    );
    fields.insert("elapsed_ms".into(), Value::Number(step.elapsed_ms.to_owned()));
    fields.insert("crash_pack".into(), Value::Null);
    let rec = Record::from_fields(fields)?;
    let line = rec.encode_line()?;
    Record::decode_line(&line)
}

/// Convert a [`CaseEvidence`] into a canonical self-checked `fpline.testlog/1` record
/// against an explicit `expected_trace_digest` (non-tautological, `W14-LAB-09`).
#[allow(clippy::too_many_arguments)]
pub fn record_from_case(
    ts: &str,
    run_id: &str,
    seq: u64,
    step_name: &str,
    sealed_commitment: Option<Digest>,
    expected_trace_digest: Digest,
    expected_src: &str,
    ev: &CaseEvidence,
) -> Result<Record, CodecError> {
    let mut inputs = BTreeMap::new();
    inputs.insert(
        "case_identity".into(),
        format!("blake3:{}", ev.identity.identity_digest().to_hex()),
    );
    inputs.insert(
        "input".into(),
        format!("blake3:{}", ev.identity.input_digest.to_hex()),
    );
    inputs.insert(
        "code".into(),
        format!("blake3:{}", ev.identity.code_digest.to_hex()),
    );
    inputs.insert(
        "stack_lock".into(),
        format!("blake3:{}", ev.identity.stack_lock_digest.to_hex()),
    );
    let boundaries_str: String = ev
        .boundaries_reached
        .iter()
        .map(|b| b.as_str())
        .collect::<Vec<_>>()
        .join(",");
    let oracles_all_passed = crate::oracles::all_observed_and_passed(&ev.oracle_observations);
    let expected = Value::Object(vec![
        ("t".into(), Value::string("map")),
        (
            "v".into(),
            Value::Object(vec![
                (
                    "oracles_all_passed".into(),
                    Value::Object(vec![
                        ("t".into(), Value::string("bool")),
                        ("v".into(), Value::Bool(true)),
                    ]),
                ),
                (
                    "oracles_count".into(),
                    Value::Object(vec![
                        ("t".into(), Value::string("int")),
                        ("v".into(), Value::string(crate::oracles::RUNTIME_FED_ORACLE_COUNT.to_string())),
                    ]),
                ),
                (
                    "passed".into(),
                    Value::Object(vec![
                        ("t".into(), Value::string("bool")),
                        ("v".into(), Value::Bool(true)),
                    ]),
                ),
                (
                    "trace_digest".into(),
                    Value::Object(vec![
                        ("t".into(), Value::string("digest")),
                        ("v".into(), Value::string(format!("blake3:{}", expected_trace_digest.to_hex()))),
                    ]),
                ),
            ]),
        ),
        ("src".into(), Value::string(expected_src)),
    ]);
    let observed = Value::Object(vec![
        ("t".into(), Value::string("map")),
        (
            "v".into(),
            Value::Object(vec![
                (
                    "boundaries_reached".into(),
                    Value::Object(vec![
                        ("t".into(), Value::string("str")),
                        ("v".into(), Value::string(boundaries_str)),
                    ]),
                ),
                (
                    "observed_branch".into(),
                    Value::Object(vec![
                        ("t".into(), Value::string("str")),
                        ("v".into(), Value::string(ev.observed_branch.clone())),
                    ]),
                ),
                (
                    "oracles_all_passed".into(),
                    Value::Object(vec![
                        ("t".into(), Value::string("bool")),
                        ("v".into(), Value::Bool(oracles_all_passed)),
                    ]),
                ),
                (
                    "oracles_count".into(),
                    Value::Object(vec![
                        ("t".into(), Value::string("int")),
                        ("v".into(), Value::string(ev.oracle_observations.len().to_string())),
                    ]),
                ),
                (
                    "passed".into(),
                    Value::Object(vec![
                        ("t".into(), Value::string("bool")),
                        ("v".into(), Value::Bool(ev.verdict == CaseVerdict::Pass)),
                    ]),
                ),
                (
                    "reconciled_batch_id".into(),
                    Value::Object(vec![
                        ("t".into(), Value::string("str")),
                        ("v".into(), Value::string(if sealed_commitment.is_some() {
                            // Reference batch IDs contain the open seed.
                            format!("blake3:{}", hash(ev.reconciled_batch_id.as_bytes()).to_hex())
                        } else {
                            ev.reconciled_batch_id.clone()
                        })),
                    ]),
                ),
                (
                    "trace_digest".into(),
                    Value::Object(vec![
                        ("t".into(), Value::string("digest")),
                        ("v".into(), Value::string(format!("blake3:{}", ev.trace_digest.to_hex()))),
                    ]),
                ),
            ]),
        ),
    ]);
    let seed = match sealed_commitment {
        Some(c) => SeedTag::Commitment(c),
        None => SeedTag::Lab(ev.identity.seed),
    };
    let fault = ev.recipe.class.is_active().then_some((
        ev.recipe.class.as_str(),
        ev.recipe.library.as_str(),
        ev.recipe.trial,
        ev.control.as_str(),
    ));
    let refusal = ev
        .propagated_refusal
        .as_ref()
        .map(|r| (r.code, r.title.as_str()));
    let reason = match ev.verdict {
        CaseVerdict::Fail => Some(ev.failure_reason.as_ref()
            .map_or("case_failed", crate::runner::CaseFailureReason::code)),
        CaseVerdict::Pass if ev.trace_digest != expected_trace_digest => Some("trace_digest_mismatch"),
        CaseVerdict::Pass => ev.inconsistent_field(),
    };
    let decision = reason.unwrap_or("admitted");
    build_verified_record(TestlogStep {
        ts,
        run_id,
        seq,
        bead: "BD-029",
        gate: None,
        stage: None,
        step: step_name,
        seed,
        inputs,
        expected,
        observed,
        cmp: "eq",
        tolerance_id: None,
        verdict: if reason.is_none() { "PASS" } else { "FAIL" },
        decision,
        reason,
        refusal,
        fault,
        vt_ns: Some(ev.vt_ns),
        elapsed_ms: &ev.elapsed_ms,
    })
}

/// Encode a slice of verified records and compute `(ndjson_bytes, log_digest)`.
pub fn encode_log_with_digest(records: &[Record]) -> Result<(Vec<u8>, Digest), CodecError> {
    let bytes = fpline_formats::testlog::encode(records)?;
    let _ = fpline_formats::testlog::decode(&bytes)?;
    let dig = hash(&bytes);
    Ok((bytes, dig))
}
