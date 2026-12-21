//! Bounded logs for the 20,000 CI cases. Each seed range is independently
//! decodable with the BD-013 limit. Only its canonical trace digest enters the
//! parent trace, since a raw log includes wall time and the run identifier.

use super::{CRASH_PACK_UNAVAILABLE_MSG, bool_tv, dig_tv, expected_with_src, int_tv, map_tv};
use crate::faults::FaultRecipe;
use crate::oracles::{PINNED_RUNTIME_FED_ORACLES, all_observed_and_passed};
use crate::runner::{CaseEvidence, CaseFailureReason, CaseVerdict, MatrixSummary, visit_ci_matrix};
use crate::testlog_emit::{SeedTag, TestlogStep, build_verified_record};
use fpline_core::Digest;
use fpline_core::hash::{Hasher, hash};
use fpline_formats::testlog::{MAX_LOG_BYTES, Record, Value};
use fpline_runtime::storage::{DurabilityClass, IntegrityCheck, publish_durable};
use std::collections::BTreeMap;
use std::path::Path;

pub(super) const SEEDS_PER_LOG: usize = 100;

fn text(s: &str) -> Value {
    Value::Object(vec![
        ("t".into(), Value::string("str")),
        ("v".into(), Value::string(s)),
    ])
}

fn pin(d: Digest) -> String {
    format!("blake3:{}", d.to_hex())
}

fn case_record(
    ts: &str,
    run_id: &str,
    seq: u64,
    case: &CaseEvidence,
    replay: &CaseEvidence,
    mismatch: Option<&CaseFailureReason>,
) -> Result<Record, String> {
    let id = &case.identity;
    let recipe = &case.recipe;
    let active = recipe.class.is_active();
    let target = recipe.target_boundary.map_or("none", |b| b.as_str());
    let step = format!("ci.{:03}.{}", id.seed, recipe.id.replace('-', "_"));
    let expected = expected_with_src(
        map_tv(vec![
            ("batch", text(&format!("bat_lab_{:04}", id.seed))),
            ("control", text(&recipe.expected_control)),
            ("exact_replay", bool_tv(true)),
            ("oracles_passed", bool_tv(true)),
            ("target", text(target)),
            ("target_reached", bool_tv(true)),
        ]),
        "spec:BD-029",
    );
    let boundary_names = case
        .boundaries_reached
        .iter()
        .map(|b| b.as_str())
        .collect::<Vec<_>>();
    let target_reached = recipe.target_boundary.map_or_else(
        || case.boundaries_reached == crate::ProtocolBoundary::ALL,
        |b| case.boundaries_reached.contains(&b),
    );
    let oracles = case
        .oracle_observations
        .iter()
        .map(|o| {
            (
                o.name.as_str(),
                map_tv(vec![
                    ("entities", int_tv(o.entities_tracked as u64)),
                    ("events", int_tv(o.events_recorded as u64)),
                    ("passed", bool_tv(o.passed)),
                ]),
            )
        })
        .collect();
    let mut fields = vec![
        ("batch", text(&case.reconciled_batch_id)),
        ("boundaries", text(&boundary_names.join(","))),
        ("branch", text(&case.observed_branch)),
        ("control", text(&case.control)),
        ("exact_replay", bool_tv(mismatch.is_none())),
        ("oracles", map_tv(oracles)),
        (
            "oracles_passed",
            bool_tv(all_observed_and_passed(&case.oracle_observations)),
        ),
        (
            "replay_state",
            dig_tv(&replay.committed_state_digest.to_hex()),
        ),
        ("replay_trace", dig_tv(&replay.trace_digest.to_hex())),
        ("replay_vt_ns", int_tv(replay.vt_ns)),
        ("scheduler_steps", int_tv(case.scheduler_steps)),
        ("state", dig_tv(&case.committed_state_digest.to_hex())),
        ("target", text(target)),
        ("target_reached", bool_tv(target_reached)),
        ("trace", dig_tv(&case.trace_digest.to_hex())),
    ];
    if let Some(r) = &case.propagated_refusal {
        fields.push(("refusal_exit", int_tv(u64::from(r.exit))));
    }
    if let Some(CaseFailureReason::ReplayDivergence { index, vt_ns }) = mismatch {
        fields.push(("first_divergent_index", int_tv(*index as u64)));
        fields.push(("first_divergent_vt_ns", int_tv(*vt_ns)));
    }
    if let Some(CaseFailureReason::InconsistentEvidence { field }) = mismatch {
        fields.push(("inconsistent_field", text(field)));
    }
    // Keep both full traces on divergence. These are the open reference
    // protocol cases, never a sealed scorer input.
    if mismatch.is_some() {
        for (key, trace) in [
            ("original_bytes", &case.trace),
            ("repeat_bytes", &replay.trace),
        ] {
            let raw = trace.to_canonical_bytes();
            fields.push((
                key,
                text(std::str::from_utf8(&raw).map_err(|e| e.to_string())?),
            ));
        }
    }
    fields.sort_by_key(|(name, _)| *name);
    let reason = mismatch
        .or(case.failure_reason.as_ref())
        .map(CaseFailureReason::code);
    let passed = reason.is_none() && case.verdict == CaseVerdict::Pass;
    let decision = if active {
        if case.control == "missed" {
            "missed"
        } else {
            "caught"
        }
    } else if case.verdict == CaseVerdict::Pass {
        "admitted"
    } else {
        "rejected"
    };
    build_verified_record(TestlogStep {
        ts,
        run_id,
        seq,
        bead: "BD-029",
        gate: None,
        stage: None,
        step: &step,
        seed: SeedTag::Lab(id.seed),
        inputs: BTreeMap::from([
            ("case_identity".into(), pin(id.identity_digest())),
            ("code".into(), pin(id.code_digest)),
            ("input".into(), pin(id.input_digest)),
            ("initial_state".into(), pin(id.state_digest)),
            ("stack_lock".into(), pin(id.stack_lock_digest)),
        ]),
        expected,
        observed: map_tv(fields),
        cmp: "eq",
        tolerance_id: None,
        verdict: if passed { "PASS" } else { "FAIL" },
        decision,
        reason,
        refusal: case
            .propagated_refusal
            .as_ref()
            .map(|r| (r.code, r.title.as_str())),
        fault: active.then_some((
            recipe.class.as_str(),
            &recipe.library,
            recipe.trial,
            &case.control,
        )),
        vt_ns: Some(case.vt_ns),
        elapsed_ms: &case.elapsed_ms,
    })
    .map_err(|e| format!("{step}: {e}"))
}

struct RangeLog {
    first: usize,
    run_id: String,
    count: usize,
    failed: usize,
    vt_ns: u64,
    bytes: Vec<u8>,
    trace: Hasher,
}

impl RangeLog {
    fn append(&mut self, record: Record) -> Result<(), String> {
        let line = record.encode_line().map_err(|e| e.to_string())?;
        if self.bytes.len().saturating_add(line.len()) > MAX_LOG_BYTES {
            return Err("BD-029 seed range exceeds the FMT-TESTLOG-1 byte limit".into());
        }
        self.trace
            .update(&record.encode_trace_line().map_err(|e| e.to_string())?);
        self.bytes.extend_from_slice(&line);
        Ok(())
    }

    fn open(
        first: usize,
        run_id: &str,
        ts: &str,
        base: &BTreeMap<String, String>,
    ) -> Result<Self, String> {
        let mut log = Self {
            first,
            run_id: format!("BD-029.ci.{first:03}.{}", hash(run_id.as_bytes()).to_hex()),
            count: 0,
            failed: 0,
            vt_ns: 0,
            bytes: Vec::new(),
            trace: Hasher::new(),
        };
        let record = build_verified_record(TestlogStep {
            ts,
            run_id: &log.run_id,
            seq: 0,
            bead: "BD-029",
            gate: None,
            stage: None,
            step: "run.start",
            seed: SeedTag::None,
            inputs: base.clone(),
            expected: Value::Null,
            observed: map_tv(vec![
                ("first_seed", int_tv(first as u64)),
                ("last_seed", int_tv((first + SEEDS_PER_LOG - 1) as u64)),
                (
                    "runtime_fed_oracles",
                    int_tv(PINNED_RUNTIME_FED_ORACLES.len() as u64),
                ),
            ]),
            cmp: "none",
            tolerance_id: None,
            verdict: "PASS",
            decision: "started",
            reason: None,
            refusal: None,
            fault: None,
            vt_ns: Some(0),
            elapsed_ms: "0",
        })
        .map_err(|e| e.to_string())?;
        log.append(record)?;
        Ok(log)
    }

    fn push(
        &mut self,
        ts: &str,
        case: &CaseEvidence,
        replay: &CaseEvidence,
        mismatch: Option<&CaseFailureReason>,
    ) -> Result<(), String> {
        let record = case_record(
            ts,
            &self.run_id,
            (self.count + 1) as u64,
            case,
            replay,
            mismatch,
        )?;
        if record.get("verdict").and_then(Value::as_str) != Some("PASS") {
            self.failed += 1;
        }
        self.append(record)?;
        self.count += 1;
        self.vt_ns = self
            .vt_ns
            .checked_add(case.vt_ns)
            .ok_or("virtual clock overflow")?;
        Ok(())
    }

    fn publish(
        mut self,
        path: &Path,
        ts: &str,
        base: &BTreeMap<String, String>,
    ) -> Result<(String, String), String> {
        let ok = self.failed == 0;
        let end = build_verified_record(TestlogStep {
            ts,
            run_id: &self.run_id,
            seq: (self.count + 1) as u64,
            bead: "BD-029",
            gate: None,
            stage: None,
            step: "run.end",
            seed: SeedTag::None,
            inputs: base.clone(),
            expected: Value::Null,
            observed: Value::Object(vec![
                ("t".into(), Value::string("counts")),
                ("n".into(), Value::string(self.count.to_string())),
                (
                    "pass".into(),
                    Value::string((self.count - self.failed).to_string()),
                ),
                ("fail".into(), Value::string(self.failed.to_string())),
                ("not_run".into(), Value::string("0")),
            ]),
            cmp: "none",
            tolerance_id: None,
            verdict: if ok { "PASS" } else { "FAIL" },
            decision: if ok {
                "completed_pass"
            } else {
                "completed_fail"
            },
            reason: (!ok).then_some(CRASH_PACK_UNAVAILABLE_MSG),
            refusal: None,
            fault: None,
            vt_ns: Some(self.vt_ns),
            elapsed_ms: "0",
        })
        .map_err(|e| e.to_string())?;
        self.append(end)?;
        let key = format!("ci_{:03}_{:03}", self.first, self.first + SEEDS_PER_LOG - 1);
        let dir = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        let base_name = path
            .file_name()
            .and_then(|s| s.to_str())
            .ok_or("missing log name")?;
        let name = format!("{base_name}.{key}.ndjson");
        publish_durable(
            dir,
            &name,
            &self.bytes,
            IntegrityCheck::Blake3(hash(&self.bytes)),
            DurabilityClass::Checkpoint,
            false,
        )
        .map_err(|e| format!("{key}: {e}"))?;
        Ok((key, pin(self.trace.finalize())))
    }
}

pub(super) fn emit(
    path: &Path,
    ts: &str,
    run_id: &str,
    base: &BTreeMap<String, String>,
    recipes: &[FaultRecipe],
    code: Digest,
    stack: Digest,
) -> Result<(MatrixSummary, BTreeMap<String, String>), String> {
    if let Some(dir) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir)
            .map_err(|e| format!("cannot create lab output directory: {e}"))?;
    }
    let mut range: Option<RangeLog> = None;
    let mut traces = BTreeMap::new();
    let per_range = SEEDS_PER_LOG * recipes.len();
    let mut next = 0;
    let matrix = visit_ci_matrix(
        recipes,
        code,
        stack,
        "lab-only",
        |case, replay, mismatch| {
            let seed = next / recipes.len();
            if case.identity.seed != seed as u64
                || recipes.get(next % recipes.len()) != Some(&case.recipe)
            {
                return Err("missing, reordered or repeated lab case".to_owned());
            }
            if range.is_none() {
                range = Some(RangeLog::open(seed, run_id, ts, base)?);
            }
            let log = range.as_mut().ok_or("missing seed range")?;
            log.push(ts, case, replay, mismatch)?;
            next += 1;
            if log.count == per_range {
                let complete = range.take().ok_or("missing completed range")?;
                let (role, trace) = complete.publish(path, ts, base)?;
                if traces.insert(role, trace).is_some() {
                    return Err("duplicate range".to_owned());
                }
            }
            Ok(())
        },
    )?;
    if range.is_some()
        || traces.len() * SEEDS_PER_LOG != crate::CI_SEED_COUNT
        || next != matrix.total_cases
        || !matrix.complete_catalog
    {
        return Err("incomplete CI catalog or seed range".into());
    }
    Ok((matrix, traces))
}
