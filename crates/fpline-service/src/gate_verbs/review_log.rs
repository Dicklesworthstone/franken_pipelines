//! Admission for the two BD-076 observations used by KA-RB-01/M0. The
//! independently selected ledger witnesses determine the expected results.
use super::{Digest, Hasher, JsonValue, hash};
use fpline_formats::CodecError;
use fpline_formats::testlog::{self, Value, encode_sorted_json};
use std::collections::BTreeMap;

const BRACKETS: &str = "log_invalid:V-05 expected run.start, two review steps and run.end";
const SHAPE: &str = "log_invalid:V-02 invalid FMT-TESTLOG-1 review record";
const PINS: &str = "log_invalid:V-18 review inputs differ from the selected cut or candidate";
const COUNTS: &str = "log_invalid:V-22 terminal summary differs from the two observed passes";

fn pin(d: Digest) -> Value {
    Value::string(format!("blake3:{}", d.to_hex()))
}

/// The producer always orders these by review, independent of NDJSON order.
pub(super) fn verdict(nopr: Digest, final_review: Digest) -> Digest {
    let mut trace = Hasher::new();
    trace.update(b"fpline.ka-rb-01.reviews/1\0");
    trace.update(nopr.as_bytes());
    trace.update(final_review.as_bytes());
    trace.finalize()
}

pub(super) fn verify(
    raw: &str,
    fields: &BTreeMap<String, JsonValue>,
    selected: &[Digest],
    stack: Digest,
) -> Result<(Digest, Digest), &'static str> {
    if raw.len() > 64 * 1024 || !raw.ends_with('\n') || raw.lines().count() != 4 {
        return Err(BRACKETS);
    }
    let rows = testlog::decode(raw.as_bytes()).map_err(|error| match error {
        CodecError::MissingField(_) => "log_invalid:V-01 missing required review field",
        CodecError::UnsupportedVersion { .. } | CodecError::ArchivedDecoderRequired { .. }
        | CodecError::InvalidField("schema") | CodecError::NonCanonical("schema") =>
            "log_invalid:V-03 expected fpline.testlog/1",
        CodecError::InvalidField("vt_ns") =>
            "log_invalid:V-17 encode vt_ns as a decimal string or null",
        CodecError::NonCanonical(_) => "log_invalid:V-20 use canonical review JSON",
        _ => SHAPE,
    })?;
    let [start, left, right, end] = rows.as_slice() else { return Err(BRACKETS) };
    let [nopr, final_review] = selected else { return Err(BRACKETS) };
    if nopr == final_review {
        return Err("log_invalid:V-18 supply two distinct review witnesses");
    }
    if start.get("step").and_then(Value::as_str) != Some("run.start")
        || end.get("step").and_then(Value::as_str) != Some("run.end")
    {
        return Err(BRACKETS);
    }
    let run = start.get("run_id").and_then(Value::as_str).ok_or(SHAPE)?;
    if !testlog::is_valid_run_id(run) {
        return Err("log_invalid:V-02 invalid review run_id");
    }
    let mut trace = Hasher::new();
    for (index, row) in rows.iter().enumerate() {
        if row.get("seq") != Some(&Value::unsigned(index as u64)) {
            return Err("log_invalid:V-04 non-contiguous review sequence");
        }
        if row.get("run_id") != start.get("run_id") || row.get("bead").and_then(Value::as_str) != Some("BD-076") {
            return Err("log_invalid:V-06 expected one BD-076 producer run");
        }
        if !row.get("ts").and_then(Value::as_str).is_some_and(testlog::is_valid_ts) {
            return Err("log_invalid:V-02 supply a valid UTC ts with millisecond precision");
        }
        if let Some(Value::String(ns)) = row.get("vt_ns")
            && !testlog::is_valid_u64_str(ns)
        {
            return Err("log_invalid:V-02 supply a canonical u64 decimal string or null for vt_ns");
        }
        // This producer measures two positive witnesses. A fault control
        // or refusal cannot stand in for either observation.
        match row.get("decision").and_then(Value::as_str) {
            Some("none") => {}
            Some("accepted") if matches!(index, 1 | 2) => {}
            Some("caught" | "missed") => return Err("log_invalid:V-10 expected a review without a fault"),
            _ => return Err("log_invalid:V-02 invalid decision for a passing review"),
        }
        let inputs = row.get("inputs").ok_or(SHAPE)?;
        if row.get("inputs_digest") != Some(&pin(hash(&encode_sorted_json(inputs).map_err(|_| SHAPE)?))) {
            return Err("log_invalid:V-18 inputs_digest mismatch");
        }
        if row.get("verdict").and_then(Value::as_str) != Some("PASS")
            || ["refusal", "fault", "crash_pack", "exec", "tolerance_id", "reason"].iter()
                .any(|k| row.get(k) != Some(&Value::Null))
        {
            return Err(COUNTS);
        }
        trace.update(&row.encode_trace_line().map_err(|_| SHAPE)?);
    }
    let inputs = start.get("inputs").ok_or(SHAPE)?;
    let field = |name: &str| fields.get(name).and_then(JsonValue::as_str).ok_or(PINS);
    // The gate has no named registry stage (V-07). Bind the evaluator's
    // milestone stage as an input, leaving the log's stage field null.
    for name in ["commit", "subject", "scope", "anchor_id", "stage"] {
        if inputs.get(name) != Some(&pin(hash(field(name)?.as_bytes()))) { return Err(PINS); }
    }
    let profile = start.get("observed").and_then(|o| o.get("v"))
        .and_then(|m| m.get("build_profile")).and_then(|v| v.get("v")).and_then(Value::as_str);
    if profile != Some(field("build_profile")?) || inputs.get("stack_lock") != Some(&pin(stack))
        || inputs.get("registry") != Some(&pin(hash(include_bytes!("../../../../registries/gates.toml"))))
        || inputs.get("fixtures") != Some(&pin(hash(&[nopr.as_bytes().as_slice(), final_review.as_bytes()].concat())))
    {
        return Err(PINS);
    }
    for row in [start, end] {
        if row.get("cmp").and_then(Value::as_str) != Some("none") || row.get("expected") != Some(&Value::Null)
            || row.get("gate") != Some(&Value::Null) || row.get("stage") != Some(&Value::Null)
        {
            return Err(BRACKETS);
        }
    }
    let mut seen = [false; 2];
    for row in [left, right] {
        let (index, expected) = match row.get("step").and_then(Value::as_str) {
            Some("nopr") => (0, nopr),
            Some("final") => (1, final_review),
            _ => return Err(BRACKETS),
        };
        if seen[index] || row.get("gate").and_then(Value::as_str) != Some("KA-RB-01")
            || row.get("stage") != Some(&Value::Null)
        {
            return Err("log_invalid:V-07 expected one nopr and one final review for this gate and stage");
        }
        seen[index] = true;
        let operand = pin(*expected);
        if row.get("inputs").and_then(|m| m.get("witness")) != Some(&operand)
            || row.get("cmp").and_then(Value::as_str) != Some("eq")
            || row.get("expected").and_then(|m| m.get("src")).and_then(Value::as_str) != Some("spec:BD-076")
            || ["expected", "observed"].iter().any(|k| row.get(k).is_none_or(|v|
                v.get("t").and_then(Value::as_str) != Some("digest") || v.get("v") != Some(&operand)))
        {
            return Err("log_invalid:V-18 measured review does not match its retained witness");
        }
    }
    let counts = end.get("observed").ok_or(COUNTS)?;
    for (name, expected) in [("t", "counts"), ("n", "2"), ("pass", "2"), ("fail", "0"), ("not_run", "0")] {
        if counts.get(name).and_then(Value::as_str) != Some(expected) { return Err(COUNTS); }
    }
    Ok((hash(raw.as_bytes()), trace.finalize()))
}
