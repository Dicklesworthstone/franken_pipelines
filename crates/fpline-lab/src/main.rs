//! E2E log generator module for `tests/e2e/bd-029-lab-matrix.sh` (`BD-029`, Layer `T`).
//!
//! Included via `#[path = "main.rs"] pub mod e2e;` in `lib.rs` with `autobins = false`
//! in `Cargo.toml` so `fpline-lab` introduces ZERO undeclared D-32 product binaries
//! (`xtask check-names`, matching the `e2e_bd_013` probe-test convention).

use crate::faults::{FaultClass, FaultRecipe, ProtocolBoundary};
use crate::oracles::{RUNTIME_FED_ORACLE_COUNT, verify_pinned_oracle_registry};
use crate::profile::{CaseIdentity, ChaosProfile, LabSuiteKind};
use crate::runner::{
    BasicScheduleKind, CaseFailureReason, CaseVerdict, REF_PROTOCOL_ID, RunOptions,
    run_basic_schedule, run_ci_matrix, run_dpor_exploration, run_reference_protocol,
};
use crate::testlog_emit::{
    SeedTag, TestlogStep, build_verified_record, encode_log_with_digest, record_from_case,
};
use crate::trace::verify_replay;
use fpline_core::hash::{Hasher, hash};
use fpline_formats::testlog::Value;
use std::collections::BTreeMap;
use std::path::Path;

fn map_tv(entries: Vec<(&str, Value)>) -> Value {
    Value::Object(vec![
        ("t".into(), Value::string("map")),
        (
            "v".into(),
            Value::Object(entries.into_iter().map(|(k, v)| (k.into(), v)).collect()),
        ),
    ])
}

fn int_tv(n: u64) -> Value {
    Value::Object(vec![
        ("t".into(), Value::string("int")),
        ("v".into(), Value::string(n.to_string())),
    ])
}

fn bool_tv(b: bool) -> Value {
    Value::Object(vec![
        ("t".into(), Value::string("bool")),
        ("v".into(), Value::Bool(b)),
    ])
}

fn dig_tv(hex: &str) -> Value {
    Value::Object(vec![
        ("t".into(), Value::string("digest")),
        ("v".into(), Value::string(format!("blake3:{hex}"))),
    ])
}

fn expected_with_src(mut tv: Value, src: &str) -> Value {
    if let Value::Object(ref mut entries) = tv {
        entries.push(("src".into(), Value::string(src)));
    }
    tv
}

fn valid_safe_tok(s: &str) -> bool {
    !s.is_empty() && !s.bytes().any(|b| b < 0x20 || b == 0x7f || b == b'"' || b == b'\\')
}

/// Execute the full `BD-029` E2E matrix (1,000 CI seeds × 4 recipes = 4,000 cases, 3 §39.9
/// basic schedules with exact replay, planted failing-seed 777 replay, and `dpor_runs`-case
/// `DporExplorer` sample), write a canonical `FMT-TESTLOG-1` NDJSON log to `log_path` via
/// `fpline_runtime::storage::publish_durable`, and return the compact JSON summary line.
pub fn emit_e2e_log(
    log_path: &Path,
    dpor_runs: usize,
    run_id: &str,
    ts: &str,
) -> Result<String, String> {
    if dpor_runs == 0 || dpor_runs > 10_000 {
        return Err("dpor_runs must be in 1..=10000".to_owned());
    }
    if !valid_safe_tok(run_id) || !valid_safe_tok(ts) {
        return Err("run_id and ts must be non-empty control/quote-free strings".to_owned());
    }
    verify_pinned_oracle_registry().map_err(|e| e.to_string())?;

    let code_digest = hash(b"fpline-lab:0.0.1:bd-029");
    let stack_lock_digest = hash(include_bytes!("../../../franken-stack.lock"));
    let fixtures_faults = hash(include_bytes!("../../../fixtures/lab/protocol-faults.toml"));
    let fixtures_basic = hash(include_bytes!("../../../fixtures/lab/basic-schedules/manifest.toml"));
    let fixtures_oracles =
        hash(include_bytes!("../../../fixtures/lab/oracles-asupersync-0.7.0.toml"));
    let mut fix_h = Hasher::new();
    fix_h.update(fixtures_faults.as_bytes());
    fix_h.update(fixtures_basic.as_bytes());
    fix_h.update(fixtures_oracles.as_bytes());
    let fixtures_bundle = fix_h.finalize();
    let registry_digest = hash(include_bytes!("../../../registries/budgets.toml"));

    // Mandatory `run.start` keys per FMT-TESTLOG-1 / `testlog_v1.py`: commit, stack_lock, registry, fixtures.
    let mut base_inputs = BTreeMap::new();
    base_inputs.insert("commit".into(), format!("blake3:{}", code_digest.to_hex()));
    base_inputs.insert("stack_lock".into(), format!("blake3:{}", stack_lock_digest.to_hex()));
    base_inputs.insert("registry".into(), format!("blake3:{}", registry_digest.to_hex()));
    base_inputs.insert("fixtures".into(), format!("blake3:{}", fixtures_bundle.to_hex()));

    let mut records = Vec::new();
    let mut trace_acc = Hasher::new();
    trace_acc.update(b"fpline.lab.e2e_trace.v1\0");

    // seq 0: run.start
    records.push(
        build_verified_record(TestlogStep {
            ts,
            run_id,
            seq: 0,
            bead: "BD-029",
            gate: None,
            stage: None,
            step: "run.start",
            seed: SeedTag::None,
            inputs: base_inputs.clone(),
            expected: Value::Null,
            observed: map_tv(vec![(
                "runtime_fed_oracles",
                int_tv(RUNTIME_FED_ORACLE_COUNT as u64),
            )]),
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
        .map_err(|e| format!("start record error: {e}"))?,
    );

    // Step 1: Full CI seed matrix 0..=999 with no-fault + boundary faults (4,000 cases).
    let recipes = FaultRecipe::ci_boundary_recipes();
    let matrix = run_ci_matrix(&recipes, code_digest, stack_lock_digest, "lab-only");
    let all_boundaries_hit = ProtocolBoundary::ALL
        .iter()
        .all(|b| matrix.boundary_hits.get(b).copied().unwrap_or(0) >= 1_000);
    let matrix_ok = matrix.seed_count == 1_000
        && matrix.total_cases == 4_000
        && matrix.failed_cases == 0
        && all_boundaries_hit;
    trace_acc.update(matrix.matrix_digest.as_bytes());
    let mut m_inputs = base_inputs.clone();
    m_inputs.insert(
        "matrix_digest".into(),
        format!("blake3:{}", matrix.matrix_digest.to_hex()),
    );
    let matrix_expected = expected_with_src(
        map_tv(vec![
            ("all_boundaries_ge_1000", bool_tv(true)),
            ("failed_cases", int_tv(0)),
            ("passed_cases", int_tv(4_000)),
            ("seed_count", int_tv(1_000)),
            ("total_cases", int_tv(4_000)),
        ]),
        "BD-029:AC-1",
    );
    let matrix_observed = map_tv(vec![
        ("all_boundaries_ge_1000", bool_tv(all_boundaries_hit)),
        ("failed_cases", int_tv(matrix.failed_cases as u64)),
        ("passed_cases", int_tv(matrix.passed_cases as u64)),
        ("seed_count", int_tv(matrix.seed_count as u64)),
        ("total_cases", int_tv(matrix.total_cases as u64)),
    ]);
    records.push(
        build_verified_record(TestlogStep {
            ts,
            run_id,
            seq: records.len() as u64,
            bead: "BD-029",
            gate: None,
            stage: None,
            step: "ci.seed_matrix_0_999",
            seed: SeedTag::Fixture("ci:0..=999".into()),
            inputs: m_inputs,
            expected: matrix_expected,
            observed: matrix_observed,
            cmp: "eq",
            tolerance_id: None,
            verdict: if matrix_ok { "PASS" } else { "FAIL" },
            decision: if matrix_ok { "matrix_verified" } else { "matrix_failed" },
            reason: if matrix_ok {
                None
            } else {
                Some("ci_matrix_incomplete_or_failed")
            },
            refusal: None,
            fault: None,
            vt_ns: Some(matrix.total_vt_ns),
            elapsed_ms: &matrix.elapsed_ms,
        })
        .map_err(|e| format!("matrix record error: {e}"))?,
    );

    // Step 2: §39.9 basic schedules + exact replay (override verdict to FAIL on replay divergence, W14-A-10).
    for kind in BasicScheduleKind::ALL {
        let mut ev1 = run_basic_schedule(kind, 42, code_digest, stack_lock_digest);
        let ev2 = run_basic_schedule(kind, 42, code_digest, stack_lock_digest);
        let replay_ok = verify_replay(&ev1.trace, &ev2.trace).is_ok()
            && ev1.verdict == CaseVerdict::Pass
            && ev1.oracle_observations.len() == RUNTIME_FED_ORACLE_COUNT;
        if !replay_ok {
            ev1.verdict = CaseVerdict::Fail;
            if ev1.failure_reason.is_none() {
                ev1.failure_reason = Some(CaseFailureReason::RuntimeInvariant {
                    violations: vec!["replay_mismatch".to_owned()],
                });
            }
        }
        trace_acc.update(ev1.trace_digest.as_bytes());
        records.push(
            record_from_case(
                ts,
                run_id,
                records.len() as u64,
                &format!("basic_schedule.{}", kind.as_str()),
                None,
                &ev1,
            )
            .map_err(|e| format!("basic schedule record error: {e}"))?,
        );
    }

    // Step 3: Planted failing case (seed 777, uncaught fault at commit) + deterministic replay.
    let planted_recipe = FaultRecipe::at_boundary(
        "planted-commit-torn",
        ProtocolBoundary::Commit,
        FaultClass::TornSegment,
        "short_write_reject_and_degrade",
    );
    let planted_id = CaseIdentity::new(
        777,
        REF_PROTOCOL_ID,
        LabSuiteKind::Commit,
        "lab-only",
        "planted.failure",
        planted_recipe.id.clone(),
        hash(b"planted-seed-777"),
        hash(b"ref-initial-state"),
        code_digest,
        stack_lock_digest,
        ChaosProfile::Off,
    );
    let planted_opts = RunOptions {
        plant_uncaught_fault: true,
        ..RunOptions::default()
    };
    let pf1 = run_reference_protocol(planted_id.clone(), planted_recipe.clone(), &planted_opts);
    let pf2 = run_reference_protocol(planted_id, planted_recipe, &planted_opts);
    let planted_ok = pf1.verdict == CaseVerdict::Fail
        && pf2.verdict == CaseVerdict::Fail
        && pf1.control == "missed"
        && verify_replay(&pf1.trace, &pf2.trace).is_ok();
    trace_acc.update(pf1.trace_digest.as_bytes());
    let mut p_inputs = base_inputs.clone();
    p_inputs.insert(
        "planted_trace".into(),
        format!("blake3:{}", pf1.trace_digest.to_hex()),
    );
    records.push(
        build_verified_record(TestlogStep {
            ts,
            run_id,
            seq: records.len() as u64,
            bead: "BD-029",
            gate: None,
            stage: None,
            step: "replay.planted_failing_seed_777",
            seed: SeedTag::Lab(777),
            inputs: p_inputs,
            expected: expected_with_src(dig_tv(&pf1.trace_digest.to_hex()), "BD-029:replay-original"),
            observed: dig_tv(&pf2.trace_digest.to_hex()),
            cmp: "eq",
            tolerance_id: None,
            verdict: if planted_ok { "PASS" } else { "FAIL" },
            decision: if planted_ok {
                "failure_reproduced_exact"
            } else {
                "replay_diverged"
            },
            reason: if planted_ok {
                None
            } else {
                Some("planted_failure_replay_mismatch")
            },
            refusal: pf1.propagated_refusal.as_ref().map(|r| (r.code, r.title.as_str())),
            fault: Some((
                pf1.recipe.class.as_str(),
                pf1.recipe.library.as_str(),
                pf1.recipe.trial,
                "missed",
            )),
            vt_ns: Some(pf1.vt_ns),
            elapsed_ms: &pf2.elapsed_ms,
        })
        .map_err(|e| format!("planted replay record error: {e}"))?,
    );

    // Step 4: DPOR exploration sample (default 100 cases; reports 10,000 nightly config + boundary visits).
    let dpor = run_dpor_exploration(0, dpor_runs);
    let all_dpor_boundaries = ProtocolBoundary::ALL
        .iter()
        .all(|b| dpor.boundary_hits.get(b).copied().unwrap_or(0) == dpor_runs as u64);
    let multi_class_ok = dpor_runs < 10 || dpor.unique_classes >= 2;
    let dpor_ok = dpor.executed_runs == dpor_runs
        && dpor.configured_nightly_cases == 10_000
        && dpor.violations == 0
        && all_dpor_boundaries
        && multi_class_ok;
    trace_acc.update(dpor.summary_digest.as_bytes());
    let mut d_inputs = base_inputs.clone();
    d_inputs.insert(
        "dpor_summary".into(),
        format!("blake3:{}", dpor.summary_digest.to_hex()),
    );
    records.push(
        build_verified_record(TestlogStep {
            ts,
            run_id,
            seq: records.len() as u64,
            bead: "BD-029",
            gate: None,
            stage: None,
            step: "dpor.sample_boundary_coverage",
            seed: SeedTag::Lab(0),
            inputs: d_inputs,
            expected: expected_with_src(
                map_tv(vec![
                    ("all_boundaries_visited", bool_tv(true)),
                    ("executed_runs", int_tv(dpor_runs as u64)),
                    ("multi_class_ok", bool_tv(true)),
                    ("nightly_configured", int_tv(10_000)),
                    ("violations", int_tv(0)),
                ]),
                "BD-029:AC-2",
            ),
            observed: map_tv(vec![
                ("all_boundaries_visited", bool_tv(all_dpor_boundaries)),
                ("executed_runs", int_tv(dpor.executed_runs as u64)),
                ("multi_class_ok", bool_tv(multi_class_ok)),
                ("nightly_configured", int_tv(dpor.configured_nightly_cases as u64)),
                ("violations", int_tv(dpor.violations as u64)),
            ]),
            cmp: "eq",
            tolerance_id: None,
            verdict: if dpor_ok { "PASS" } else { "FAIL" },
            decision: if dpor_ok {
                "dpor_boundaries_visited"
            } else {
                "dpor_failed"
            },
            reason: if dpor_ok {
                None
            } else {
                Some("dpor_coverage_or_violation")
            },
            refusal: None,
            fault: None,
            vt_ns: Some(0),
            elapsed_ms: &dpor.elapsed_ms,
        })
        .map_err(|e| format!("dpor record error: {e}"))?,
    );

    // Final seq: run.end with canonical typed `counts` matching interior step verdicts (`testlog_v1.py`).
    let step_count = (records.len() - 1) as u64;
    let pass_count = records
        .iter()
        .skip(1)
        .filter(|r| r.get("verdict").and_then(Value::as_str) == Some("PASS"))
        .count() as u64;
    let fail_count = step_count - pass_count;
    let all_ok = fail_count == 0;
    let trace_digest = trace_acc.finalize();
    let end_counts = Value::Object(vec![
        ("t".into(), Value::string("counts")),
        ("n".into(), Value::string(step_count.to_string())),
        ("pass".into(), Value::string(pass_count.to_string())),
        ("fail".into(), Value::string(fail_count.to_string())),
        ("not_run".into(), Value::string("0")),
    ]);
    records.push(
        build_verified_record(TestlogStep {
            ts,
            run_id,
            seq: records.len() as u64,
            bead: "BD-029",
            gate: None,
            stage: None,
            step: "run.end",
            seed: SeedTag::None,
            inputs: base_inputs,
            expected: Value::Null,
            observed: end_counts,
            cmp: "none",
            tolerance_id: None,
            verdict: if all_ok { "PASS" } else { "FAIL" },
            decision: if all_ok { "completed_pass" } else { "completed_fail" },
            reason: if all_ok {
                None
            } else {
                Some("CRASH_PACK_UNAVAILABLE: one or more BD-029 matrix steps failed")
            },
            refusal: None,
            fault: None,
            vt_ns: Some(matrix.total_vt_ns),
            elapsed_ms: "0",
        })
        .map_err(|e| format!("end record error: {e}"))?,
    );

    let (bytes, log_digest) =
        encode_log_with_digest(&records).map_err(|e| format!("log encode/self-check failed: {e}"))?;
    if let Some(parent) = log_path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent).map_err(|e| format!("mkdir {}: {e}", parent.display()))?;
    }
    let dir = log_path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let fname = log_path
        .file_name()
        .and_then(|s| s.to_str())
        .ok_or_else(|| "invalid log file name".to_owned())?;
    fpline_runtime::storage::publish_durable(
        dir,
        fname,
        &bytes,
        fpline_runtime::storage::IntegrityCheck::Blake3(log_digest),
        fpline_runtime::storage::DurabilityClass::Checkpoint,
        false,
    )
    .map_err(|e| format!("write log {}: {e}", log_path.display()))?;

    let summary = format!(
        "{{\"bead\":\"BD-029\",\"run_id\":\"{run_id}\",\"records\":{},\"ci_seeds\":{},\"ci_cases\":{},\"dpor_runs\":{},\"dpor_unique_classes\":{},\"nightly_dpor_cases\":{},\"log_digest\":\"blake3:{}\",\"matrix_trace_digest\":\"blake3:{}\",\"verdict\":\"{}\"}}",
        records.len(),
        matrix.seed_count,
        matrix.total_cases,
        dpor.executed_runs,
        dpor.unique_classes,
        dpor.configured_nightly_cases,
        log_digest.to_hex(),
        trace_digest.to_hex(),
        if all_ok { "PASS" } else { "FAIL" },
    );
    if all_ok {
        Ok(summary)
    } else {
        Err(format!("BD-029 matrix failed: {summary}"))
    }
}
