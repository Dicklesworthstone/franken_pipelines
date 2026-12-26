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
    format_elapsed_ms, run_basic_schedule, run_dpor_exploration,
    run_reference_protocol,
};
use crate::testlog_emit::{
    SeedTag, TestlogStep, build_verified_record, encode_log_with_digest, record_from_case,
};
use crate::trace::verify_replay;
use fpline_core::Digest;
use fpline_core::hash::{Hasher, hash};
use fpline_formats::testlog::Value;
use std::collections::BTreeMap;
use std::path::Path;
use std::time::Instant as WallInstant;

#[path = "matrix_log.rs"]
mod matrix_log;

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

/// Exact missing-crash-pack explanation required by `tests/e2e/testlog_v1.py::CRASH_PACK_UNAVAILABLE`.
pub const CRASH_PACK_UNAVAILABLE_MSG: &str = "crash pack could not be persisted";

fn valid_run_id(s: &str) -> bool {
    (8..=128).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b':' | b'-'))
}

fn valid_rfc3339_ms_utc(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() != 24
        || b[4] != b'-'
        || b[7] != b'-'
        || b[10] != b'T'
        || b[13] != b':'
        || b[16] != b':'
        || b[19] != b'.'
        || b[23] != b'Z'
    {
        return false;
    }
    let dig = |r: std::ops::Range<usize>| {
        let sl = &b[r];
        if sl.iter().all(u8::is_ascii_digit) {
            std::str::from_utf8(sl).ok()?.parse::<u32>().ok()
        } else {
            None
        }
    };
    let (Some(y), Some(m), Some(d), Some(hh), Some(mm), Some(ss), Some(_ms)) = (
        dig(0..4), dig(5..7), dig(8..10), dig(11..13), dig(14..16), dig(17..19), dig(20..23),
    ) else {
        return false;
    };
    let leap = (y.is_multiple_of(4) && !y.is_multiple_of(100)) || y.is_multiple_of(400);
    let max_d = match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return false,
    };
    (1..=max_d).contains(&d) && hh <= 23 && mm <= 59 && ss <= 59
}

fn current_commit_digest() -> Digest {
    // Anchor git inspection to this crate's repository root (never caller's arbitrary CWD)
    // and fall back to the compiled source snapshot whenever dirty or outside git (`W15-LAB-5`).
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    if let Ok(status_out) = std::process::Command::new("git")
        .args(["-C"])
        .arg(manifest_dir)
        .args(["status", "--porcelain", "--untracked-files=no"])
        .output()
        && status_out.status.success()
        && status_out.stdout.is_empty()
        && let Ok(out) = std::process::Command::new("git")
            .args(["-C"])
            .arg(manifest_dir)
            .args(["rev-parse", "HEAD"])
            .output()
        && out.status.success()
    {
        let sha = String::from_utf8_lossy(&out.stdout);
        let trimmed = sha.trim();
        if trimmed.len() >= 40 && trimmed.bytes().all(|b| b.is_ascii_hexdigit()) {
            return hash(format!("git:{trimmed}").as_bytes());
        }
    }
    let mut h = Hasher::new();
    h.update(b"fpline-lab.src.snapshot.v1\0");
    for src in [
        include_bytes!("lib.rs").as_slice(),
        include_bytes!("profile.rs").as_slice(),
        include_bytes!("oracles.rs").as_slice(),
        include_bytes!("faults.rs").as_slice(),
        include_bytes!("trace.rs").as_slice(),
        include_bytes!("runner.rs").as_slice(),
        include_bytes!("testlog_emit.rs").as_slice(),
        include_bytes!("matrix_log.rs").as_slice(),
        include_bytes!("main.rs").as_slice(),
    ] {
        h.update(&(src.len() as u64).to_le_bytes());
        h.update(src);
    }
    h.finalize()
}

fn parse_pinned_basic_schedule_digests(toml_src: &str) -> BTreeMap<String, Digest> {
    let mut out = BTreeMap::new();
    let mut cur_id: Option<String> = None;
    for raw in toml_src.lines() {
        let line = raw.trim();
        if line == "[[schedule]]" {
            cur_id = None;
        } else if let Some(rest) = line.strip_prefix("id = \"")
            && let Some(id) = rest.strip_suffix('"')
        {
            cur_id = Some(id.to_owned());
        } else if let Some(rest) = line.strip_prefix("pinned_trace_digest = \"blake3:")
            && let Some(hex) = rest.strip_suffix('"')
            && let (Some(id), Ok(dig)) = (cur_id.as_ref(), Digest::parse_hex(hex))
        {
            out.insert(id.clone(), dig);
        }
    }
    out
}

/// Execute the full `BD-029` E2E matrix (1,000 CI seeds × 20 recipes = 20,000 cases, 3 §39.9
/// basic schedules checked against `fixtures/lab/basic-schedules/manifest.toml` + exact replay,
/// failing-seed replay, and `dpor_runs`-case concurrent `DporExplorer` sample with 12-oracle checks),
/// write a canonical `FMT-TESTLOG-1` NDJSON log to `log_path` via `publish_durable`, and return the
/// compact JSON summary line.
pub fn emit_e2e_log(
    log_path: &Path,
    dpor_runs: usize,
    run_id: &str,
    ts: &str,
) -> Result<String, String> {
    let total_wall = WallInstant::now();
    if dpor_runs == 0 || dpor_runs > 10_000 {
        return Err("dpor_runs must be in 1..=10000".to_owned());
    }
    if !valid_run_id(run_id) || !valid_rfc3339_ms_utc(ts) {
        return Err(
            "run_id must match ^[A-Za-z0-9._:-]{8,128}$ and ts must be RFC3339 UTC ms (YYYY-MM-DDTHH:MM:SS.mmmZ)"
                .to_owned(),
        );
    }
    verify_pinned_oracle_registry().map_err(|e| e.to_string())?;

    let commit_digest = current_commit_digest();
    let fixture_code_digest = hash(b"fpline-lab:0.0.1:bd-029");
    let stack_lock_digest = hash(include_bytes!("../../../franken-stack.lock"));
    let fixtures_faults = hash(include_bytes!("../../../fixtures/lab/protocol-faults.toml"));
    let basic_manifest_str = include_str!("../../../fixtures/lab/basic-schedules/manifest.toml");
    let pinned_basic = parse_pinned_basic_schedule_digests(basic_manifest_str);
    let fixtures_basic = hash(basic_manifest_str.as_bytes());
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
    base_inputs.insert("commit".into(), format!("blake3:{}", commit_digest.to_hex()));
    base_inputs.insert("stack_lock".into(), format!("blake3:{}", stack_lock_digest.to_hex()));
    base_inputs.insert("registry".into(), format!("blake3:{}", registry_digest.to_hex()));
    base_inputs.insert("fixtures".into(), format!("blake3:{}", fixtures_bundle.to_hex()));
    base_inputs.insert(
        "mutation_library".into(),
        crate::faults::reference_fault_library_digest(),
    );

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

    // Step 1: Full CI seed matrix 0..=999 × all 20 reference recipes = 20,000 cases (`W14-LAB-02`).
    let recipes = FaultRecipe::ci_boundary_recipes();
    let expected_ci_cases = 1_000 * recipes.len();
    let (matrix, traces) = matrix_log::emit(
        log_path, ts, run_id, &base_inputs, &recipes, commit_digest, stack_lock_digest,
    )?;
    let hits_reserve = matrix.boundary_hits.get(&ProtocolBoundary::Reserve).copied().unwrap_or(0);
    let hits_commit = matrix.boundary_hits.get(&ProtocolBoundary::Commit).copied().unwrap_or(0);
    let hits_publish = matrix.boundary_hits.get(&ProtocolBoundary::Publish).copied().unwrap_or(0);
    let all_boundaries_hit = hits_reserve >= 1_000 && hits_commit >= 1_000 && hits_publish >= 1_000;
    let matrix_ok = matrix.is_complete()
        && matrix.seed_count == 1_000
        && matrix.total_cases == expected_ci_cases
        && matrix.failed_cases == 0
        && all_boundaries_hit;
    trace_acc.update(matrix.matrix_digest.as_bytes());
    let mut m_inputs = base_inputs.clone();
    for (role, digest) in traces {
        trace_acc.update(digest.as_bytes());
        m_inputs.insert(role, digest);
    }
    m_inputs.insert(
        "matrix_digest".into(),
        format!("blake3:{}", matrix.matrix_digest.to_hex()),
    );
    let matrix_expected = expected_with_src(
        map_tv(vec![
            ("all_boundaries_ge_1000", bool_tv(true)),
            ("exact_replays", int_tv(expected_ci_cases as u64)),
            ("failed_cases", int_tv(0)),
            ("passed_cases", int_tv(expected_ci_cases as u64)),
            ("recipe_count", int_tv(recipes.len() as u64)),
            ("seed_count", int_tv(1_000)),
            ("total_cases", int_tv(expected_ci_cases as u64)),
        ]),
        "spec:BD-029",
    );
    let matrix_observed = map_tv(vec![
        ("all_boundaries_ge_1000", bool_tv(all_boundaries_hit)),
        ("exact_replays", int_tv(matrix.exact_replays as u64)),
        ("failed_cases", int_tv(matrix.failed_cases as u64)),
        ("hits_commit", int_tv(hits_commit)),
        ("hits_publish", int_tv(hits_publish)),
        ("hits_reserve", int_tv(hits_reserve)),
        ("passed_cases", int_tv(matrix.passed_cases as u64)),
        ("recipe_count", int_tv(recipes.len() as u64)),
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

    // Step 2: §39.9 basic schedules checked against pinned manifest + exact replay (`W14-LAB-09`).
    for kind in BasicScheduleKind::ALL {
        let ev1 = run_basic_schedule(kind, 42, fixture_code_digest, stack_lock_digest);
        let mut ev2 = run_basic_schedule(kind, 42, fixture_code_digest, stack_lock_digest);
        let pinned_opt = pinned_basic.get(kind.as_str()).copied();
        let expected_dig = pinned_opt.unwrap_or(ev1.trace_digest);
        let pin_ok = pinned_opt.is_some_and(|p| p == ev1.trace_digest && p == ev2.trace_digest);
        let replay_ok = pin_ok
            && verify_replay(&ev1.trace, &ev2.trace).is_ok()
            && ev1.replay_difference(&ev2).is_none()
            && ev1.verdict == CaseVerdict::Pass
            && ev2.verdict == CaseVerdict::Pass
            && ev2.oracle_observations.len() == RUNTIME_FED_ORACLE_COUNT;
        if !replay_ok {
            ev2.verdict = CaseVerdict::Fail;
            if ev2.failure_reason.is_none() {
                let msg = if !pin_ok {
                    "pinned_digest_mismatch"
                } else {
                    "replay_mismatch"
                };
                ev2.failure_reason = Some(CaseFailureReason::RuntimeInvariant {
                    violations: vec![msg.to_owned()],
                });
            }
        }
        trace_acc.update(ev2.trace_digest.as_bytes());
        let expected_src = format!("fixture:blake3:{}", fixtures_basic.to_hex());
        records.push(
            record_from_case(
                ts,
                run_id,
                records.len() as u64,
                &format!("basic_schedule.{}", kind.as_str()),
                None,
                expected_dig,
                &expected_src,
                &ev2,
            )
            .map_err(|e| format!("basic schedule record error: {e}"))?,
        );
    }

    // Step 3: Replay `matrix.first_failure` when Step 1 failed, else planted failing case (seed 777).
    let (pf1, pf2, replay_step_name, replay_seed) = if let Some(ref real_fail) = matrix.first_failure {
        let r_ev = run_reference_protocol(
            real_fail.identity.clone(),
            real_fail.recipe.clone(),
            &RunOptions::default(),
        );
        (
            real_fail.as_ref().clone(),
            r_ev,
            "replay.matrix_first_failure",
            real_fail.identity.seed,
        )
    } else {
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
            commit_digest,
            stack_lock_digest,
            ChaosProfile::Off,
        );
        let planted_opts = RunOptions {
            plant_uncaught_fault: true,
            ..RunOptions::default()
        };
        let a = run_reference_protocol(planted_id.clone(), planted_recipe.clone(), &planted_opts);
        let b = run_reference_protocol(planted_id, planted_recipe, &planted_opts);
        (a, b, "replay.planted_failing_seed_777", 777)
    };
    let planted_ok = pf1.verdict == CaseVerdict::Fail
        && pf2.verdict == CaseVerdict::Fail
        && (matrix.first_failure.is_some() || pf1.control == "missed")
        && verify_replay(&pf1.trace, &pf2.trace).is_ok()
        && pf1.replay_difference(&pf2).is_none();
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
            step: replay_step_name,
            seed: SeedTag::Lab(replay_seed),
            inputs: p_inputs,
            expected: expected_with_src(dig_tv(&pf1.trace_digest.to_hex()), "spec:BD-029"),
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
            fault: pf1.recipe.class.is_active().then_some((
                pf1.recipe.class.as_str(),
                pf1.recipe.library.as_str(),
                pf1.recipe.trial,
                pf1.control.as_str(),
            )),
            vt_ns: Some(pf1.vt_ns),
            elapsed_ms: &pf2.elapsed_ms,
        })
        .map_err(|e| format!("planted replay record error: {e}"))?,
    );

    // Step 4: DPOR exploration sample over real concurrent protocol with 12-oracle verification.
    let dpor = run_dpor_exploration(0, dpor_runs);
    let all_dpor_boundaries = ProtocolBoundary::ALL
        .iter()
        .all(|b| dpor.boundary_hits.get(b).copied().unwrap_or(0) == dpor_runs as u64);
    let multi_order_ok = dpor_runs < 10 || dpor.distinct_orders >= 2;
    let dpor_ok = dpor.executed_runs == dpor_runs
        && dpor.configured_nightly_cases == 10_000
        && dpor.violations == 0
        && dpor.unique_classes >= 1
        && all_dpor_boundaries
        && multi_order_ok;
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
                    ("multi_order_ok", bool_tv(true)),
                    ("nightly_configured", int_tv(10_000)),
                    ("violations", int_tv(0)),
                ]),
                "spec:BD-029",
            ),
            observed: map_tv(vec![
                ("all_boundaries_visited", bool_tv(all_dpor_boundaries)),
                ("distinct_orders", int_tv(dpor.distinct_orders as u64)),
                ("executed_runs", int_tv(dpor.executed_runs as u64)),
                ("multi_order_ok", bool_tv(multi_order_ok)),
                ("nightly_configured", int_tv(dpor.configured_nightly_cases as u64)),
                ("unique_classes", int_tv(dpor.unique_classes as u64)),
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
    let total_elapsed = format_elapsed_ms(total_wall.elapsed());
    let fail_reason = format!("one or more BD-029 matrix steps failed; {CRASH_PACK_UNAVAILABLE_MSG}");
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
            reason: if all_ok { None } else { Some(fail_reason.as_str()) },
            refusal: None,
            fault: None,
            vt_ns: Some(matrix.total_vt_ns),
            elapsed_ms: &total_elapsed,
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
        "{{\"bead\":\"BD-029\",\"run_id\":\"{run_id}\",\"records\":{},\"ci_seeds\":{},\"ci_cases\":{},\"dpor_runs\":{},\"dpor_unique_classes\":{},\"dpor_distinct_orders\":{},\"nightly_dpor_cases\":{},\"log_digest\":\"blake3:{}\",\"matrix_trace_digest\":\"blake3:{}\",\"verdict\":\"{}\"}}",
        records.len(),
        matrix.seed_count,
        matrix.total_cases,
        dpor.executed_runs,
        dpor.unique_classes,
        dpor.distinct_orders,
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
