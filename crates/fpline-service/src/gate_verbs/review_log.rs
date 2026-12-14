//! Admission for the two BD-076 observations used by KA-RB-01/M0. The
//! independently selected ledger witnesses determine the expected results.
use super::{Digest, Hasher, JsonValue, hash};
use fpline_formats::CodecError;
use fpline_formats::testlog::{self, Value, encode_sorted_json};
use fpline_registry::canonical::CanonicalRefusals;
use std::collections::BTreeMap;

const BRACKETS: &str = "log_invalid:V-05 expected run.start, two review steps and run.end";
const SHAPE: &str = "log_invalid:V-02 invalid FMT-TESTLOG-1 review record";
const PINS: &str = "log_invalid:V-18 review inputs differ from the selected cut or candidate";
const SOURCE: &str = "log_invalid:V-19 pin the independent expectation to spec:BD-076";
const REFUSAL: &str = "log_invalid:V-09 supply a registered refusal code and title";
const ENVELOPE: &str = "log_invalid:V-13 inconsistent review refusal envelope";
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

// These two observations are positive reads. Never admit a refusal as a
// pass, but diagnose an inconsistent envelope before reporting the verdict.
fn check_control(row: &testlog::Record, manifest: &Value) -> Result<(), &'static str> {
    let refusal = match row.get("refusal") {
        Some(Value::Null) => None,
        Some(value) => {
            let code = value.get("code").and_then(Value::as_str)
                .and_then(|s| s.strip_prefix("FPLINE-REF-"))
                .and_then(|s| s.parse::<u16>().ok()).ok_or(REFUSAL)?;
            let registry = CanonicalRefusals::embedded();
            let entry = registry.by_code(code).ok_or(REFUSAL)?;
            if registry.tombstone(code).is_some()
                || value.get("title").and_then(Value::as_str) != Some(entry.name.as_str())
            {
                return Err(REFUSAL);
            }
            Some(entry)
        }
        None => return Err(SHAPE),
    };
    if let Some(exec) = row.get("exec").filter(|v| **v != Value::Null) {
        let bin = exec.get("bin").and_then(Value::as_str).ok_or(SHAPE)?;
        if bin != "fpline" || manifest.get("bin:fpline") != exec.get("bin_digest") {
            return Err("log_invalid:V-12 unpinned review executable");
        }
        if exec.get("outcome").and_then(Value::as_str) == Some("envelope") {
            let matches_exit = match (exec.get("envelope_event").and_then(Value::as_str), refusal) {
                (Some("refusal"), Some(entry)) => {
                    let exit = if entry.exit_display == "0/8" { 8 } else { u64::from(entry.exit) };
                    (2..=9).contains(&exit) && exec.get("exit") == Some(&Value::unsigned(exit))
                }
                (Some("result"), None) => exec.get("exit") == Some(&Value::unsigned(0)),
                _ => false,
            };
            if !matches_exit || exec.get("signal") != Some(&Value::Null)
                || !exec.get("envelope_digest").and_then(Value::as_str).is_some_and(|s| {
                    s.strip_prefix("blake3:").is_some_and(|hex| hex.len() == 64
                        && hex.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)))
                })
            {
                return Err(ENVELOPE);
            }
        }
        return Err(COUNTS);
    }
    if refusal.is_some() { return Err(COUNTS); }
    if row.get("fault") != Some(&Value::Null) {
        return Err("log_invalid:V-10 expected a review without a fault");
    }
    if row.get("crash_pack") != Some(&Value::Null) {
        return Err("log_invalid:V-21 passing review cannot cite a crash pack");
    }
    if row.get("tolerance_id") != Some(&Value::Null) {
        return Err("log_invalid:V-08 exact reviews cannot use tolerances");
    }
    Ok(())
}

/// Revalidate the actual log on every ledger read, independently of the
/// current selection. Historical reads must use the original pair.
pub(super) fn verify_retained(
    fields: &BTreeMap<String, JsonValue>,
    selected: &[Digest],
    stack: Digest,
    count: u64,
    result: Option<Digest>,
    digests: Option<(Digest, Digest)>,
) -> Result<(), &'static str> {
    let raw = fields.get("testlog").and_then(JsonValue::as_str).ok_or(BRACKETS)?;
    let [nopr, final_review] = selected else { return Err(PINS) };
    let measured = verify(raw, fields, selected, stack)?;
    if count != 2 { return Err(COUNTS); }
    if result != Some(verdict(*nopr, *final_review)) || digests != Some(measured) {
        return Err(PINS);
    }
    Ok(())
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
        CodecError::MissingField("src") | CodecError::InvalidField("expected.src") => SOURCE,
        CodecError::InvalidField("refusal.code") => REFUSAL,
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
    let manifest = start.get("inputs").ok_or(SHAPE)?;
    for name in ["commit", "stack_lock", "registry", "fixtures"] {
        if manifest.get(name).is_none() {
            return Err("log_invalid:V-02 run.start requires commit, stack_lock, registry and fixtures");
        }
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
        check_control(row, manifest)?;
        if row.get("verdict").and_then(Value::as_str) != Some("PASS")
            || row.get("reason") != Some(&Value::Null)
        {
            return Err(COUNTS);
        }
        trace.update(&row.encode_trace_line().map_err(|_| SHAPE)?);
    }
    let inputs = manifest;
    let field = |name: &str| fields.get(name).and_then(JsonValue::as_str).ok_or(PINS);
    // The gate has no named registry stage (V-07). Bind the evaluator's
    // milestone stage as an input, leaving the log's stage field null.
    for name in ["commit", "subject", "scope", "anchor_id", "stage"] {
        if inputs.get(name) != Some(&pin(hash(field(name)?.as_bytes()))) { return Err(PINS); }
    }
    let profile = start.get("observed").and_then(|o| o.get("v"))
        .and_then(|m| m.get("build_profile"))
        .filter(|v| v.get("t").and_then(Value::as_str) == Some("str"))
        .and_then(|v| v.get("v")).and_then(Value::as_str);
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
        let pins = row.get("inputs").ok_or(SHAPE)?;
        let target = row.get("expected").ok_or(SHAPE)?;
        let actual = row.get("observed").ok_or(SHAPE)?;
        if target.get("src").and_then(Value::as_str) != Some("spec:BD-076") {
            return Err(SOURCE);
        }
        if row.get("cmp").and_then(Value::as_str) != Some("eq") { return Err(SHAPE); }
        // Recompute equality from the two recorded reads. Neither a bare
        // true nor two copies of the wrong child's digest are evidence.
        let matches_witness = match target.get("t").and_then(Value::as_str) {
            Some("digest") => pins.get("replay").is_none()
                && target.get("v") == Some(&operand) && actual.get("v") == Some(&operand),
            Some("bool") => {
                let equal = pins.get("replay") == Some(&operand);
                target.get("v") == Some(&Value::Bool(true)) && equal
                    && actual.get("v") == Some(&Value::Bool(equal))
            }
            _ => false,
        };
        if pins.get("witness") != Some(&operand) || actual.get("t") != target.get("t") || !matches_witness {
            return Err("log_invalid:V-18 measured review does not match its retained witness");
        }
    }
    let counts = end.get("observed").ok_or(COUNTS)?;
    for (name, expected) in [("t", "counts"), ("n", "2"), ("pass", "2"), ("fail", "0"), ("not_run", "0")] {
        if counts.get(name).and_then(Value::as_str) != Some(expected) { return Err(COUNTS); }
    }
    Ok((hash(raw.as_bytes()), trace.finalize()))
}
