//! FMT-TESTLOG-1 for the actual composite measurement. Only the nine
//! blocking comparisons contribute to run.end. The two reports are separate
//! observations in run.start, including their selected digests when present.

use std::collections::BTreeMap;

use fpline_formats::testlog::{self, Record, Value, encode_sorted_json};

use super::{Digest, Hasher, JsonValue, hash, json, selection_digest, strict_json_i64, strict_json_u64};

const SHAPE: &str = "log_invalid:V-02 malformed Ratebase observation";
const PINS: &str = "log_invalid:V-18 Ratebase inputs differ from the recorded witnesses";
const COUNTS: &str = "log_invalid:V-22 Ratebase verdict disagrees with the blocking counts";

type Fields = BTreeMap<String, JsonValue>;
type Pins = BTreeMap<String, Value>;

fn pin(d: Digest) -> Value {
    Value::string(format!("blake3:{}", d.to_hex()))
}

fn text(s: &str) -> Value {
    Value::Object(vec![
        ("t".into(), Value::string("str")),
        ("v".into(), Value::string(s)),
    ])
}

fn rows<'a>(evidence: &'a JsonValue, name: &str, n: usize) -> Result<&'a [JsonValue], &'static str> {
    match evidence.get(name) {
        Some(JsonValue::Array(rows)) if rows.len() == n => Ok(rows),
        _ => Err(SHAPE),
    }
}

struct Log {
    ts: String,
    run: String,
    records: Vec<Record>,
}

impl Log {
    #[allow(clippy::too_many_arguments)]
    fn append(
        &mut self,
        step: &str,
        inputs: Pins,
        observed: Value,
        verdict: &str,
        reason: Option<&str>,
        comparison: Option<(&str, Option<&str>)>,
        elapsed_ms: u64,
        crash: Option<Digest>,
    ) -> Result<(), &'static str> {
        let inputs = Value::Object(inputs.into_iter().collect());
        let inputs_digest = hash(&encode_sorted_json(&inputs).map_err(|_| SHAPE)?);
        let (gate, stage, target, cmp, decision) = if let Some((gate, stage)) = comparison {
            let target = Value::Object(vec![
                ("t".into(), Value::string("str")),
                ("v".into(), Value::string("PASS")),
                ("src".into(), Value::string(format!("gate_row:{gate}"))),
            ]);
            let decision = match verdict {
                "PASS" => "accepted",
                "FAIL" => "refused",
                _ => "withheld",
            };
            (
                Value::string(gate),
                stage.map_or(Value::Null, Value::string),
                target,
                "eq",
                decision,
            )
        } else {
            (Value::Null, Value::Null, Value::Null, "none", "none")
        };
        let row = Record::from_fields(BTreeMap::from([
            ("schema".into(), Value::string(testlog::SCHEMA)),
            ("ts".into(), Value::string(&self.ts)),
            ("run_id".into(), Value::string(&self.run)),
            ("seq".into(), Value::unsigned(self.records.len() as u64)),
            ("bead".into(), Value::string("BD-236")),
            ("gate".into(), gate),
            ("stage".into(), stage),
            ("step".into(), Value::string(step)),
            (
                "seed".into(),
                Value::Object(vec![
                    ("kind".into(), Value::string("none")),
                    ("value".into(), Value::Null),
                ]),
            ),
            ("inputs".into(), inputs),
            ("inputs_digest".into(), pin(inputs_digest)),
            ("expected".into(), target),
            ("observed".into(), observed),
            ("cmp".into(), Value::string(cmp)),
            ("tolerance_id".into(), Value::Null),
            ("verdict".into(), Value::string(verdict)),
            ("decision".into(), Value::string(decision)),
            ("reason".into(), reason.map_or(Value::Null, Value::string)),
            ("refusal".into(), Value::Null),
            ("fault".into(), Value::Null),
            ("exec".into(), Value::Null),
            ("vt_ns".into(), Value::Null),
            ("elapsed_ms".into(), Value::unsigned(elapsed_ms)),
            ("crash_pack".into(), crash.map_or(Value::Null, pin)),
        ]))
        .map_err(|_| SHAPE)?;
        self.records.push(row);
        Ok(())
    }
}

/// All volatile observations come from the original registration on replay.
/// The selection and verdict come from re-evaluating the pinned prefix.
pub(super) fn generate(
    fields: &Fields,
    evidence: &JsonValue,
    selected: &[Digest],
    stack: Digest,
    verdict: Digest,
    elapsed: u64,
) -> Result<Fields, &'static str> {
    let field = |k: &str| fields.get(k).and_then(JsonValue::as_str).ok_or(PINS);
    let digest = |s: &str| Digest::parse_hex(s).map_err(|_| PINS);
    let utc =
        fpline_time::Instant::from_unix_seconds(strict_json_i64(fields, "recorded_at_unix").ok_or(SHAPE)?)
            .to_utc()
            .map_err(|_| SHAPE)?;
    let stamp = format!("{}T{}", utc.date(), utc.time());
    let salt = hash(field("record_id")?.as_bytes()).to_hex();
    let mut log = Log {
        ts: format!("{stamp}.000Z"),
        run: format!("BD-236.{}Z.{}", stamp.replace(['-', ':'], ""), &salt[..8]),
        records: Vec::with_capacity(11),
    };
    let commit = hash(field("commit")?.as_bytes());
    let cut = digest(field("anchor_digest")?)?;
    let mut manifest = Pins::from([
        ("commit".into(), pin(commit)),
        ("cut".into(), pin(cut)),
        ("stack_lock".into(), pin(stack)),
        ("registry".into(), pin(digest(field("registry_digest")?)?)),
        ("fixtures".into(), pin(selection_digest(selected))),
        ("cohort".into(), pin(digest(field("filing_cohort_digest")?)?)),
        ("subject".into(), pin(hash(field("subject")?.as_bytes()))),
        ("scope".into(), pin(hash(field("scope")?.as_bytes()))),
    ]);
    let host = field("testlog_host")?;
    let mut context = vec![
        ("build_profile".into(), text(field("build_profile")?)),
        ("host".into(), text(host)),
        ("runner".into(), text("fplined")),
        ("determinism_lane".into(), text("exact")),
    ];
    let mut children = Vec::new();
    let blockers = rows(evidence, "blocking_stages", 9)?;
    let reports = rows(evidence, "report_stages", 2)?;
    for row in blockers.iter().chain(reports) {
        let slot = row.get("stage_key").and_then(JsonValue::as_str).ok_or(SHAPE)?;
        if let Some(raw) = row.get("selected_record_digest").and_then(JsonValue::as_str) {
            let child = digest(raw)?;
            children.push(child);
            manifest.insert(format!("child:{slot}"), pin(child));
        }
        if row.get("class").and_then(JsonValue::as_str) == Some("record") {
            let status = row
                .get("outcome")
                .and_then(JsonValue::as_str)
                .or_else(|| row.get("missing_reason").and_then(JsonValue::as_str))
                .ok_or(SHAPE)?;
            context.push((slot.into(), text(status)));
        }
    }
    if children != selected {
        return Err(PINS);
    }
    log.append(
        "run.start",
        manifest,
        Value::Object(vec![
            ("t".into(), Value::string("map")),
            ("v".into(), Value::Object(context)),
        ]),
        "PASS",
        None,
        None,
        0,
        None,
    )?;
    let mut child_ids = Vec::new();
    let mut passed = 0;
    let mut missing = 0;
    let mut failed = Vec::new();
    for (i, row) in blockers.iter().enumerate() {
        let get = |k: &str| row.get(k).and_then(JsonValue::as_str);
        let gate = get("child_gate").ok_or(SHAPE)?;
        let threshold = digest(get("threshold_row_digest").ok_or(PINS)?)?;
        let mut inputs = Pins::from([
            ("commit".into(), pin(commit)),
            ("cut".into(), pin(cut)),
            ("threshold".into(), pin(threshold)),
        ]);
        if let Some(raw) = get("selected_record_digest") {
            child_ids.push(JsonValue::string(get("selected_record_id").ok_or(SHAPE)?));
            inputs.insert("witness".into(), pin(digest(raw)?));
        }
        let outcome = get("outcome").unwrap_or("NOT-RUN");
        let reason = match outcome {
            "PASS" => {
                passed += 1;
                None
            }
            "FAIL" => {
                failed.push(JsonValue::string(get("selected_record_id").ok_or(SHAPE)?));
                Some(get("domain_failure_reason").unwrap_or("eligible_child_fail"))
            }
            "NOT-RUN" => {
                missing += 1;
                Some(get("missing_reason").ok_or(SHAPE)?)
            }
            _ => return Err(SHAPE),
        };
        let stage = (gate == "KA-RB-02")
            .then(|| get("child_stage")?.rsplit('/').next())
            .flatten();
        log.append(
            &format!("blocking.{i}"),
            inputs,
            text(outcome),
            outcome,
            reason,
            Some((gate, stage)),
            0,
            None,
        )?;
    }
    // The FACT checker follows precisely these edges. Failed or missing
    // reports are independent of the nine blocking requirements.
    let mut result = Fields::from([
        ("composite".into(), JsonValue::Bool(true)),
        ("children".into(), JsonValue::Array(child_ids)),
    ]);
    let (outcome, reason, crash) = if !failed.is_empty() {
        // Retain the diagnostic bytes in the same atomic CAS object as the log.
        let mut bytes = json::encode_object(&BTreeMap::from([
            ("bead".into(), JsonValue::string("BD-236")),
            ("run_id".into(), JsonValue::string(&log.run)),
            ("record_id".into(), JsonValue::string(field("record_id")?)),
            ("anchor_id".into(), JsonValue::string(field("anchor_id")?)),
            ("failing_children".into(), JsonValue::Array(failed.clone())),
            ("verdict_digest".into(), JsonValue::string(verdict.to_hex())),
        ]))
        .map_err(|_| SHAPE)?;
        bytes.push(b'\n');
        let root = hash(&bytes);
        result.insert(
            "ratebase_crash_pack".into(),
            JsonValue::string(String::from_utf8(bytes).map_err(|_| SHAPE)?),
        );
        ("FAIL", Some("eligible_child_fail"), Some(root))
    } else if missing > 0 {
        ("NOT-RUN", Some("incomplete"), None)
    } else {
        ("PASS", None, None)
    };
    if outcome != field("outcome")? || evidence.get("disposition").and_then(JsonValue::as_str) != Some(outcome)
    {
        return Err(COUNTS);
    }
    let counts = Value::Object(vec![
        ("t".into(), Value::string("counts")),
        ("n".into(), Value::string(blockers.len().to_string())),
        ("pass".into(), Value::string(passed.to_string())),
        ("fail".into(), Value::string(failed.len().to_string())),
        ("not_run".into(), Value::string(missing.to_string())),
    ]);
    log.append(
        "run.end",
        Pins::from([("verdict".into(), pin(verdict))]),
        counts,
        outcome,
        reason,
        None,
        elapsed,
        crash,
    )?;
    let raw = testlog::encode(&log.records).map_err(|_| SHAPE)?;
    let mut trace = Hasher::new();
    for row in testlog::decode(&raw).map_err(|_| SHAPE)? {
        trace.update(&row.encode_trace_line().map_err(|_| SHAPE)?);
    }
    result.insert("log_digest".into(), JsonValue::string(hash(&raw).to_hex()));
    result.insert(
        "trace_digest".into(),
        JsonValue::string(trace.finalize().to_hex()),
    );
    result.insert(
        "testlog".into(),
        JsonValue::string(String::from_utf8(raw).map_err(|_| SHAPE)?),
    );
    result.insert("evaluation_ms".into(), JsonValue::unsigned(elapsed));
    Ok(result)
}

pub(super) fn verify_retained(
    fields: &Fields,
    selected: &[Digest],
    stack: Digest,
    count: u64,
    verdict: Option<Digest>,
) -> Result<(), &'static str> {
    let evidence = fields.get("ratebase").ok_or(SHAPE)?;
    let observed = rows(evidence, "blocking_stages", 9)?
        .iter()
        .filter(|row| {
            row.get("selected_record_digest")
                .and_then(JsonValue::as_str)
                .is_some()
        })
        .count();
    if observed as u64 != count {
        return Err(COUNTS);
    }
    let elapsed = strict_json_u64(fields, "evaluation_ms").ok_or(SHAPE)?;
    let log = generate(fields, evidence, selected, stack, verdict.ok_or(PINS)?, elapsed)?;
    if log.iter().any(|(k, v)| fields.get(k) != Some(v))
        || log.contains_key("ratebase_crash_pack") != fields.contains_key("ratebase_crash_pack")
    {
        return Err(PINS);
    }
    Ok(())
}
