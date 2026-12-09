#![cfg(feature = "testlog")]
#![forbid(unsafe_code)]

//! E2E Cargo wrapper & compiled probes for `tests/e2e/mutation_framework` (`BD-043`).
//!
//! Runs three separate invocations matching the `BD-043` end-to-end contract:
//! 1. `bd043_probe_passing_run`: registers the D-11 12-class 808-trial `MutationLibrary` in CAS,
//!    runs all 8 deterministic (`trial.det.<class>`) and 4 stochastic × 200 (`trial.sto.<class>`)
//!    seeded trials against a self-contained deterministic toy spine (incl. an actual CID-payload
//!    swap caught at the identity control while headline total and cohort stay identical), wires
//!    real `fpline-lab` (`LabRuntime` seeded virtual-time replay via `run_virtual_time_events`), verifies
//!    PR3 consumer extensions stay outside the 12-class `GATE-RB-04` denominator and D-11 F43
//!    `0.8` macro-average still fails, emits `report.render`, and writes the V-10 JSON manifest.
//! 2. `bd043_probe_planted_miss`: removes the direct identity control on a CID-payload swap
//!    whose headline total is unchanged, emitting `trial.planted_missed` (`decision: "missed"`,
//!    `verdict: "FAIL"`) and sealing a real CAS `CrashPack` on failing `run.end`.
//! 3. `bd043_probe_replay`: replays that exact sealed `CrashPack` digest in a fresh invocation
//!    via `fpline_coupon::testlog::cli_dispatch(&["replay", ...])` and verifies the recorded seed,
//!    mutated toy-spine digest, and `missed` outcome match bit-for-bit.

use fpline_core::Digest;
use fpline_core::hash::{Hasher, hash};
use fpline_coupon::mutation::{
    FaultLibrary, GATE_RB_04_BASE_TRIALS, GateRb04FixturePins, LibraryRegistry, MutationKind,
    MutationLibrary, MutationRunner, TrialOutcome, d11_gate_rb04_entries, derive_trial_seed,
    digest_label, pr3_consumer_extension_entries,
};
use fpline_coupon::testlog::{
    CrashPack, RunnerManifest, Seed, StepInput, TestLog, TypedValue, ValidationContext,
    cli_dispatch, hash_binary_file, validate_log_bytes,
};
use fpline_formats::testlog::{Value as LogValue, parse_source_json};
use fpline_lab::{LabProfile, run_virtual_time_events};
use fpline_object::CasStore;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Clone, Debug, Eq, PartialEq)]
struct ToyRow {
    cid: String,
    year: u16,
    vintage: u8,
    is_taps: bool,
    complete: bool,
    unit: &'static str,
    metric: &'static str,
    value_cents: i64,
    bbl_miles: i64,
}

fn baseline_toy_panel() -> Vec<ToyRow> {
    (0..20u16)
        .map(|i| ToyRow {
            cid: format!("C{:06}", 100 + i),
            year: 2024,
            vintage: 1,
            is_taps: false,
            complete: true,
            unit: "per_bbl_mile",
            metric: "service_cost",
            value_cents: 100_000 + i64::from(i) * 5_000,
            bbl_miles: 1_000_000 + i64::from(i) * 10_000,
        })
        .collect()
}

fn hash_panel(rows: &[ToyRow]) -> Digest {
    let mut h = Hasher::new();
    h.update(b"bd043.toy_panel.v1\0");
    h.update(&(rows.len() as u64).to_le_bytes());
    for r in rows {
        h.update(r.cid.as_bytes());
        h.update(&[0]);
        h.update(&r.year.to_le_bytes());
        h.update(&[r.vintage, u8::from(r.is_taps), u8::from(r.complete)]);
        h.update(r.unit.as_bytes());
        h.update(&[0]);
        h.update(r.metric.as_bytes());
        h.update(&[0]);
        h.update(&r.value_cents.to_le_bytes());
        h.update(&r.bbl_miles.to_le_bytes());
    }
    h.finalize()
}

fn panel_headline(rows: &[ToyRow]) -> (i64, usize) {
    let total: i64 = rows.iter().map(|r| r.value_cents).sum();
    let cohort: BTreeSet<&str> = rows.iter().map(|r| r.cid.as_str()).collect();
    (total, cohort.len())
}

/// Apply one seeded mutation to the toy panel and run direct controls.
/// Returns `(mutated_digest, affected_filer, caught, headline_unchanged)`.
fn run_toy_mutation(
    class_id: &str,
    seed: u64,
    disable_identity_control: bool,
) -> (Digest, String, bool, bool) {
    let base = baseline_toy_panel();
    let base_head = panel_headline(&base);
    let mut mutated = base.clone();
    let idx = usize::try_from(seed % (mutated.len() as u64)).unwrap();
    let idx2 = (idx + 1) % mutated.len();
    let filer = mutated[idx].cid.clone();
    let caught = match class_id {
        "rb04.det.unit_basis_bbl_for_bbl_mile" => {
            mutated[0].unit = "per_bbl";
            mutated.iter().any(|r| r.unit != "per_bbl_mile")
        }
        "rb04.det.revenue_for_service_cost" => {
            mutated[0].metric = "revenue";
            mutated.iter().any(|r| r.metric != "service_cost")
        }
        "rb04.det.base_year_2018" => {
            mutated[0].year = 2018;
            mutated.iter().any(|r| r.year != 2024)
        }
        "rb04.det.end_year_2023" => {
            mutated[0].year = 2023;
            mutated.iter().any(|r| r.year != 2024)
        }
        "rb04.det.latest_vintage_for_first_2024" => {
            mutated[0].vintage = 2;
            mutated.iter().any(|r| r.vintage != 1)
        }
        "rb04.det.2019_current_for_2020_prior" => {
            mutated[0].year = 2019;
            mutated.iter().any(|r| r.year != 2024)
        }
        "rb04.det.taps_exclusion_dropped" => {
            mutated[0].is_taps = true;
            mutated.iter().any(|r| r.is_taps)
        }
        "rb04.det.completeness_filter_dropped" => {
            mutated[0].complete = false;
            mutated.iter().any(|r| !r.complete)
        }
        "rb04.sto.cross_entity_mismatch_5pct" => {
            // Actual CID-payload swap: swaps value_cents & bbl_miles between two distinct filers!
            // Both headline total AND cohort cardinality are IDENTICAL to baseline!
            let (v_a, bm_a) = (mutated[idx].value_cents, mutated[idx].bbl_miles);
            mutated[idx].value_cents = mutated[idx2].value_cents;
            mutated[idx].bbl_miles = mutated[idx2].bbl_miles;
            mutated[idx2].value_cents = v_a;
            mutated[idx2].bbl_miles = bm_a;
            if disable_identity_control {
                false
            } else {
                mutated.iter().zip(base.iter()).any(|(m, b)| m.cid == b.cid && m.value_cents != b.value_cents)
            }
        }
        "rb04.sto.scale_1000x_2024_bbl_miles" => {
            for k in 0..5 {
                let pos = (idx + k) % mutated.len();
                mutated[pos].bbl_miles *= 1_000;
            }
            mutated.iter().zip(base.iter()).any(|(m, b)| m.bbl_miles >= b.bbl_miles * 100)
        }
        "rb04.sto.silent_omission_10pct" => {
            let (a, b) = if idx < idx2 { (idx2, idx) } else { (idx, idx2) };
            mutated.remove(a);
            mutated.remove(b);
            mutated.len() != base.len()
        }
        "rb04.sto.duplicate_rows_5" => {
            for k in 0..5 {
                let row = base[(idx + k) % base.len()].clone();
                mutated.push(row);
            }
            let uniq: BTreeSet<&str> = mutated.iter().map(|r| r.cid.as_str()).collect();
            uniq.len() != mutated.len()
        }
        other => panic!("unexpected class_id `{other}`"),
    };
    let head_unchanged = panel_headline(&mutated) == base_head;
    (hash_panel(&mutated), filer, caught, head_unchanged)
}

fn build_d11_library() -> MutationLibrary {
    let pins = GateRb04FixturePins {
        form6_workpaper: digest_label("fixture:bd043_toy_form6_v1"),
        form2_page520: digest_label("fixture:bd043_toy_form2_v1"),
        tariff_ceiling: digest_label("fixture:bd043_toy_tariff_v1"),
        bls_multipliers: digest_label("fixture:bd043_toy_bls_v1"),
    };
    MutationLibrary::build(
        "gate-rb-04-m0-toy-v1",
        digest_label("candidate:bd043-m0-v1"),
        digest_label("registry:bd043-m0-v1"),
        d11_gate_rb04_entries(pins),
    )
    .expect("build D-11 12-class library")
}

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("workspace root")
        .to_path_buf()
}

fn fresh_scratch(label: &str) -> PathBuf {
    let base = std::env::var_os("BIG_SCRATCH")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let dir = base.join(format!("fpline-bd043-{label}-{}-{nanos}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("create scratch dir");
    dir
}

fn b3(data: &[u8]) -> String {
    format!("blake3:{}", hash(data).to_hex())
}

fn runner_manifest() -> RunnerManifest {
    RunnerManifest {
        operator: "owner".into(),
        model_family: "gemini".into(),
        odr: "odr_open_001_b_20261202_01".into(),
    }
}

#[test]
#[ignore = "probe invoked by tests/e2e/mutation_framework"]
fn bd043_probe_passing_run() {
    let log_path = PathBuf::from(std::env::var("FPLINE_BD043_LOG_PATH").expect("FPLINE_BD043_LOG_PATH"));
    let v10_path = PathBuf::from(std::env::var("FPLINE_BD043_V10_PATH").expect("FPLINE_BD043_V10_PATH"));
    let cas_dir = PathBuf::from(std::env::var("FPLINE_BD043_CAS_DIR").expect("FPLINE_BD043_CAS_DIR"));
    let run_id = std::env::var("FPLINE_BD043_RUN_ID").expect("FPLINE_BD043_RUN_ID");
    let ts = std::env::var("FPLINE_BD043_TS").expect("FPLINE_BD043_TS");

    let mut cas = CasStore::open(&cas_dir).expect("open shared CAS");
    let lib = build_d11_library();
    let lib_dig = format!("blake3:{}", lib.library_digest().to_hex());
    std::fs::write(&v10_path, lib.to_v10_json()).expect("write V-10 manifest");

    // Pre-registration proof: running before registering refuses UnregisteredLibrary!
    let mut reg = LibraryRegistry::new();
    let unreg_refused = MutationRunner::evaluate_trials(&reg, lib.library_digest(), Vec::new()).is_err();
    let registered = reg.register_in_cas(&mut cas, lib.clone()).expect("register library in CAS");
    let reg_ok = unreg_refused && registered.library_digest == lib.library_digest() && registered.entry_count == 12;

    let self_exe = std::env::current_exe().expect("current_exe");
    let self_dig = hash_binary_file(&self_exe).expect("hash probe binary");
    let lab_prof = LabProfile::Ci;
    let lab_prof_dig = b3(format!("lab_profile:{}", lab_prof.as_str()).as_bytes());
    let base_panel_dig = hash_panel(&baseline_toy_panel());
    let base_inputs = BTreeMap::from([
        ("bin:mutation_framework".into(), self_dig),
        ("commit".into(), b3(b"bd043.mutation_framework.commit")),
        ("fixtures".into(), format!("blake3:{}", base_panel_dig.to_hex())),
        ("lab_profile".into(), lab_prof_dig),
        ("mutation_library".into(), lib_dig.clone()),
        ("registry".into(), b3(include_bytes!("../../../registries/refusals.toml"))),
        ("stack_lock".into(), b3(include_bytes!("../../../franken-stack.lock"))),
    ]);
    let lane = format!("{}-{}", std::env::consts::ARCH, std::env::consts::OS);
    let mut log = TestLog::start(
        &ts, &run_id, "BD-043", base_inputs, "local-worker", &lane, "m0",
        &b3(include_bytes!("../schema/testlog-1.json")), &runner_manifest(), Some(0),
    ).expect("start BD-043 log");

    let mut vt = 1u64;
    // library.register
    log.push_step(StepInput {
        ts: ts.clone(), gate: None, stage: None, step: "library.register".into(),
        seed: Seed::None, inputs: BTreeMap::new(),
        expected: Some((TypedValue::Digest(lib_dig.clone()), "spec:BD-043".into())),
        observed: Some(if reg_ok {
            TypedValue::Digest(format!("blake3:{}", registered.library_digest.to_hex()))
        } else {
            TypedValue::Str("unregistered_run_not_refused".into())
        }),
        cmp: "eq".into(), tolerance_id: None,
        verdict: if reg_ok { "PASS" } else { "FAIL" }.into(),
        decision: "measured".into(),
        reason: (!reg_ok).then(|| "library_registration_failed".into()),
        refusal: None, fault: None, exec: None, vt_ns: Some(vt), elapsed_ms: "0.2".into(),
    }).unwrap();
    vt += 1;

    // Run all 8 deterministic (×1) + 4 stochastic (×200) = 808 seeded trials on the toy spine.
    let mut all_trials = Vec::with_capacity(GATE_RB_04_BASE_TRIALS as usize);
    let mut swap_headline_unchanged_count = 0u64;
    for entry in lib.entries() {
        let ctrl_id = entry.controls[0].as_str().to_owned();
        if entry.kind == MutationKind::Deterministic {
            let seed = derive_trial_seed(lib.library_digest(), &entry.class_id, 0);
            let (mut_dig, filer, caught, head_unchanged) = run_toy_mutation(&entry.class_id, seed, false);
            let mut co = BTreeMap::new();
            co.insert(ctrl_id.clone(), caught);
            all_trials.push(TrialOutcome {
                class_id: entry.class_id.clone(),
                trial_idx: 0,
                seed,
                original_digest: base_panel_dig,
                mutated_digest: mut_dig,
                applicable: true,
                affected_filers: vec![filer],
                affected_fields: vec!["row".into()],
                before_value: "baseline".into(),
                after_value: "mutated".into(),
                control_outcomes: co,
                headline_unchanged: head_unchanged,
                output_summary: "toy_spine_det".into(),
            });
            let short = entry.class_id.strip_prefix("rb04.det.").unwrap_or(&entry.class_id);
            log.push_step(StepInput {
                ts: ts.clone(), gate: None, stage: None, step: format!("trial.det.{short}"),
                seed: Seed::Lab(seed), inputs: BTreeMap::new(),
                expected: Some((TypedValue::Bool(true), "spec:BD-043".into())),
                observed: Some(TypedValue::Bool(caught)),
                cmp: "eq".into(), tolerance_id: None,
                verdict: if caught { "PASS" } else { "FAIL" }.into(),
                decision: if caught { "caught" } else { "missed" }.into(),
                reason: (!caught).then(|| "det_mutation_missed".into()),
                refusal: None,
                fault: Some((entry.class_id.clone(), lib_dig.clone(), 0, if caught { ctrl_id } else { "missed".into() })),
                exec: None, vt_ns: Some(vt), elapsed_ms: "0.1".into(),
            }).unwrap();
            vt += 1;
        } else {
            let mut pass_n = 0u64;
            let mut fail_n = 0u64;
            for ti in 0..entry.trials {
                let seed = derive_trial_seed(lib.library_digest(), &entry.class_id, ti);
                let (mut_dig, filer, caught, head_unchanged) = run_toy_mutation(&entry.class_id, seed, false);
                if entry.class_id == "rb04.sto.cross_entity_mismatch_5pct" && head_unchanged {
                    swap_headline_unchanged_count += 1;
                }
                if caught { pass_n += 1; } else { fail_n += 1; }
                let mut co = BTreeMap::new();
                co.insert(ctrl_id.clone(), caught);
                all_trials.push(TrialOutcome {
                    class_id: entry.class_id.clone(),
                    trial_idx: ti,
                    seed,
                    original_digest: base_panel_dig,
                    mutated_digest: mut_dig,
                    applicable: true,
                    affected_filers: vec![filer],
                    affected_fields: vec!["row".into()],
                    before_value: "baseline".into(),
                    after_value: "mutated".into(),
                    control_outcomes: co,
                    headline_unchanged: head_unchanged,
                    output_summary: if head_unchanged { "headline_identical_caught" } else { "headline_changed" }.into(),
                });
            }
            let all_caught = pass_n == u64::from(entry.trials) && fail_n == 0;
            let short = entry.class_id.strip_prefix("rb04.sto.").unwrap_or(&entry.class_id);
            log.push_step(StepInput {
                ts: ts.clone(), gate: None, stage: None, step: format!("trial.sto.{short}"),
                seed: Seed::Generator { value: 0, range: Some((0, u64::from(entry.trials - 1))) },
                inputs: BTreeMap::new(),
                expected: Some((
                    TypedValue::Counts { n: u64::from(entry.trials), pass: u64::from(entry.trials), fail: 0, not_run: 0 },
                    "spec:BD-043".into(),
                )),
                observed: Some(TypedValue::Counts { n: pass_n + fail_n, pass: pass_n, fail: fail_n, not_run: 0 }),
                cmp: "eq".into(), tolerance_id: None,
                verdict: if all_caught { "PASS" } else { "FAIL" }.into(),
                decision: if all_caught { "caught" } else { "missed" }.into(),
                reason: (!all_caught).then(|| "sto_mutation_missed".into()),
                refusal: None,
                fault: Some((entry.class_id.clone(), lib_dig.clone(), 0, if all_caught { ctrl_id } else { "missed".into() })),
                exec: None, vt_ns: Some(vt), elapsed_ms: "0.5".into(),
            }).unwrap();
            vt += 1;
        }
    }

    // Wire real fpline-lab LabRuntime seeded execution using derive_trial_seed.
    let lab_seed = derive_trial_seed(lib.library_digest(), "rb04.sto.cross_entity_mismatch_5pct", 0);
    let subs = [("trial_a", 5_000_u64), ("trial_b", 15_000), ("trial_c", 30_000), ("trial_d", 60_000)];
    let (ev_a, tr_a, obs_a) = run_virtual_time_events(lab_seed, &subs);
    let (ev_b, tr_b, obs_b) = run_virtual_time_events(lab_seed, &subs);
    let lab_ok = ev_a == ev_b && tr_a == tr_b && obs_a == obs_b && swap_headline_unchanged_count == 200;
    log.push_step(StepInput {
        ts: ts.clone(), gate: None, stage: None, step: "lab.seeded_trial_replay".into(),
        seed: Seed::Lab(lab_seed), inputs: BTreeMap::new(),
        expected: Some((TypedValue::Bool(true), "spec:BD-043".into())),
        observed: Some(TypedValue::Bool(lab_ok)),
        cmp: "eq".into(), tolerance_id: None,
        verdict: if lab_ok { "PASS" } else { "FAIL" }.into(),
        decision: "measured".into(),
        reason: (!lab_ok).then(|| "lab_seeded_replay_or_swap_mismatch".into()),
        refusal: None, fault: None, exec: None, vt_ns: Some(vt), elapsed_ms: "0.3".into(),
    }).unwrap();
    vt += 1;

    // D-11 F43 diagnostic check: 8 det @ 100% + 4 sto @ 40% => 80% macro-average, MUST FAIL gate!
    let mut f43_trials = all_trials.clone();
    for tr in &mut f43_trials {
        if tr.class_id.starts_with("rb04.sto.") && tr.trial_idx >= 80 {
            for v in tr.control_outcomes.values_mut() {
                *v = false;
            }
        }
    }
    let f43_rep = MutationRunner::evaluate_trials(&reg, lib.library_digest(), f43_trials).unwrap();
    let ext_entries = pr3_consumer_extension_entries(base_panel_dig);
    let f43_ok = !f43_rep.passed
        && f43_rep.macro_average_diagnostic_ppm == 800_000
        && !ext_entries.is_empty()
        && ext_entries.iter().all(|e| !e.in_gate_rb04_denominator);
    log.push_step(StepInput {
        ts: ts.clone(), gate: None, stage: None, step: "diag.macro_average_nonbinding".into(),
        seed: Seed::None, inputs: BTreeMap::new(),
        expected: Some((TypedValue::Bool(true), "spec:BD-043".into())),
        observed: Some(TypedValue::Bool(f43_ok)),
        cmp: "eq".into(), tolerance_id: None,
        verdict: if f43_ok { "PASS" } else { "FAIL" }.into(),
        decision: "measured".into(),
        reason: (!f43_ok).then(|| "macro_average_or_pr3_extension_failed".into()),
        refusal: None, fault: None, exec: None, vt_ns: Some(vt), elapsed_ms: "0.4".into(),
    }).unwrap();
    vt += 1;

    // report.render: order-invariant MutationReport over all 808 trials.
    let rep_fwd = MutationRunner::evaluate_trials(&reg, lib.library_digest(), all_trials.clone()).unwrap();
    let mut rev_trials = all_trials;
    rev_trials.reverse();
    let rep_rev = MutationRunner::evaluate_trials(&reg, lib.library_digest(), rev_trials).unwrap();
    let rep_ok = rep_fwd.passed
        && rep_fwd.binding_classes_total == 12
        && rep_fwd.binding_classes_passed == 12
        && rep_fwd.binding_applicable_total == 808
        && rep_fwd.binding_detected_total == 808
        && rep_fwd.binding_missed_total == 0
        && rep_fwd.report_digest == rep_rev.report_digest
        && rep_fwd.per_filer.len() == 20;
    let rep_dig = format!("blake3:{}", rep_fwd.report_digest.to_hex());
    log.push_step(StepInput {
        ts: ts.clone(), gate: None, stage: None, step: "report.render".into(),
        seed: Seed::None, inputs: BTreeMap::new(),
        expected: Some((TypedValue::Digest(rep_dig.clone()), "spec:BD-043".into())),
        observed: Some(if rep_ok {
            TypedValue::Digest(format!("blake3:{}", rep_rev.report_digest.to_hex()))
        } else {
            TypedValue::Str("report_order_or_count_mismatch".into())
        }),
        cmp: "eq".into(), tolerance_id: None,
        verdict: if rep_ok { "PASS" } else { "FAIL" }.into(),
        decision: "measured".into(),
        reason: (!rep_ok).then(|| "report_render_failed".into()),
        refusal: None, fault: None, exec: None, vt_ns: Some(vt), elapsed_ms: "0.4".into(),
    }).unwrap();

    let mut ctx = ValidationContext {
        fault_library: Some(&lib),
        known_fixture_bins: BTreeSet::from(["mutation_framework".into()]),
        ..ValidationContext::default()
    };
    let (bytes, rcpt) = log
        .finish(&ts, Some("4"), None, "tests/e2e/mutation_framework", &mut cas, &ctx)
        .expect("finish BD-043 passing log");
    let vrep = validate_log_bytes(&bytes, &mut ctx);
    let end_verdict = if rcpt.crash_pack.is_some() { "FAIL" } else { "PASS" };
    std::fs::write(&log_path, &bytes).expect("write BD-043 passing log");
    println!(
        "FPLINE_BD043_PASS:{{\"library_digest\":\"{}\",\"report_digest\":\"{}\",\"trials\":{},\"swap_headline_unchanged\":{},\"pr3_extensions\":{},\"rust_validator_ok\":{},\"log_digest\":\"{}\",\"raw_log_digest\":\"{}\",\"trace_digest\":\"{}\",\"verdict\":\"{}\"}}",
        lib_dig, rep_dig, rep_fwd.binding_applicable_total, swap_headline_unchanged_count, ext_entries.len(), vrep.valid, rcpt.log_digest, rcpt.raw_log_digest, rcpt.trace_digest, end_verdict
    );
}

#[test]
#[ignore = "probe invoked by tests/e2e/mutation_framework"]
fn bd043_probe_planted_miss() {
    let log_path = PathBuf::from(std::env::var("FPLINE_BD043_MISS_LOG").expect("FPLINE_BD043_MISS_LOG"));
    let cas_dir = PathBuf::from(std::env::var("FPLINE_BD043_CAS_DIR").expect("FPLINE_BD043_CAS_DIR"));
    let run_id = std::env::var("FPLINE_BD043_RUN_ID").expect("FPLINE_BD043_RUN_ID");
    let ts = std::env::var("FPLINE_BD043_TS").expect("FPLINE_BD043_TS");

    let mut cas = CasStore::open(&cas_dir).expect("open shared CAS");
    let lib = build_d11_library();
    let lib_dig = format!("blake3:{}", lib.library_digest().to_hex());
    let class_id = "rb04.sto.cross_entity_mismatch_5pct";
    let seed = derive_trial_seed(lib.library_digest(), class_id, 7);
    let (mut_dig, _, caught, head_unchanged) = run_toy_mutation(class_id, seed, true);
    assert!(!caught && head_unchanged, "planted CID swap with disabled control must miss while preserving headline");

    let self_exe = std::env::current_exe().expect("current_exe");
    let self_dig = hash_binary_file(&self_exe).expect("hash probe binary");
    let base_inputs = BTreeMap::from([
        ("bin:mutation_framework".into(), self_dig),
        ("commit".into(), b3(b"bd043.mutation_framework.commit")),
        ("fixtures".into(), format!("blake3:{}", hash_panel(&baseline_toy_panel()).to_hex())),
        ("lab_profile".into(), b3(b"lab_profile:ci")),
        ("mutation_library".into(), lib_dig.clone()),
        ("registry".into(), b3(include_bytes!("../../../registries/refusals.toml"))),
        ("stack_lock".into(), b3(include_bytes!("../../../franken-stack.lock"))),
    ]);
    let lane = format!("{}-{}", std::env::consts::ARCH, std::env::consts::OS);
    let mut log = TestLog::start(
        &ts, &run_id, "BD-043", base_inputs, "local-worker", &lane, "m0",
        &b3(include_bytes!("../schema/testlog-1.json")), &runner_manifest(), Some(0),
    ).expect("start planted-miss log");
    log.push_step(StepInput {
        ts: ts.clone(), gate: None, stage: None, step: "trial.planted_missed".into(),
        seed: Seed::Lab(seed),
        inputs: BTreeMap::from([("mutated_panel".into(), format!("blake3:{}", mut_dig.to_hex()))]),
        expected: Some((TypedValue::Bool(true), "spec:BD-043".into())),
        observed: Some(TypedValue::Bool(false)),
        cmp: "eq".into(), tolerance_id: None,
        verdict: "FAIL".into(),
        decision: "missed".into(),
        reason: Some("planted_absent_identity_control_headline_unchanged".into()),
        refusal: None,
        fault: Some((class_id.into(), lib_dig, 7, "missed".into())),
        exec: None, vt_ns: Some(1), elapsed_ms: "0.1".into(),
    }).unwrap();

    let ctx = ValidationContext {
        fault_library: Some(&lib),
        known_fixture_bins: BTreeSet::from(["mutation_framework".into()]),
        ..ValidationContext::default()
    };
    let (bytes, rcpt) = log
        .finish(&ts, Some("1"), None, "tests/e2e/mutation_framework", &mut cas, &ctx)
        .expect("finish planted-miss log with crash pack");
    let mut vctx = ValidationContext {
        cas: Some(&cas),
        fault_library: Some(&lib),
        known_fixture_bins: BTreeSet::from(["mutation_framework".into()]),
        ..ValidationContext::default()
    };
    let vrep = validate_log_bytes(&bytes, &mut vctx);
    let pack_dig = rcpt.crash_pack.expect("failing run.end must seal CAS crash pack");
    std::fs::write(&log_path, &bytes).expect("write planted-miss log");
    println!(
        "FPLINE_BD043_MISS:{{\"seed\":\"{}\",\"mutated_digest\":\"blake3:{}\",\"crash_pack\":\"{}\",\"raw_log_digest\":\"{}\",\"trace_digest\":\"{}\",\"rust_validator_ok\":{},\"verdict\":\"FAIL\"}}",
        seed, mut_dig.to_hex(), pack_dig, rcpt.raw_log_digest, rcpt.trace_digest, vrep.valid
    );
}

#[test]
#[ignore = "probe invoked by tests/e2e/mutation_framework"]
fn bd043_probe_replay() {
    let log_path = PathBuf::from(std::env::var("FPLINE_BD043_REPLAY_LOG").expect("FPLINE_BD043_REPLAY_LOG"));
    let cas_dir = PathBuf::from(std::env::var("FPLINE_BD043_CAS_DIR").expect("FPLINE_BD043_CAS_DIR"));
    let pack_dig = std::env::var("FPLINE_BD043_CRASH_PACK").expect("FPLINE_BD043_CRASH_PACK");
    let expected_seed: u64 = std::env::var("FPLINE_BD043_SEED").expect("FPLINE_BD043_SEED").parse().unwrap();
    let expected_mut = std::env::var("FPLINE_BD043_MUT_DIG").expect("FPLINE_BD043_MUT_DIG");
    let run_id = std::env::var("FPLINE_BD043_RUN_ID").expect("FPLINE_BD043_RUN_ID");
    let ts = std::env::var("FPLINE_BD043_TS").expect("FPLINE_BD043_TS");

    let mut cas = CasStore::open(&cas_dir).expect("reopen shared CAS");
    let lib = build_d11_library();
    let lib_dig = format!("blake3:{}", lib.library_digest().to_hex());
    let ctx = ValidationContext {
        fault_library: Some(&lib),
        known_fixture_bins: BTreeSet::from(["mutation_framework".into()]),
        ..ValidationContext::default()
    };
    let (rc, out_json) = cli_dispatch(
        &["replay".into(), pack_dig.clone()],
        Some(&cas),
        &BTreeMap::new(),
        &ctx,
    );
    // Inspect the actual sealed CAS CrashPack (never trust env vars alone!).
    let pack = CrashPack::load_from_cas(&cas, &pack_dig).expect("load sealed crash pack from CAS");
    let last_rec = pack
        .log_prefix
        .last()
        .and_then(|ln| parse_source_json(ln.as_bytes()).ok())
        .expect("parse final failing record inside sealed crash pack");
    let pack_seed: u64 = last_rec
        .get("seed")
        .and_then(|s| s.get("value"))
        .and_then(LogValue::as_str)
        .and_then(|s| s.parse().ok())
        .expect("extract seed from sealed crash pack");
    let pack_class = last_rec
        .get("fault")
        .and_then(|f| f.get("class"))
        .and_then(LogValue::as_str)
        .expect("extract fault.class from sealed crash pack")
        .to_owned();
    let pack_ctrl = last_rec
        .get("fault")
        .and_then(|f| f.get("control"))
        .and_then(LogValue::as_str);
    let pack_mut = last_rec
        .get("inputs")
        .and_then(|m| m.get("mutated_panel"))
        .and_then(LogValue::as_str);
    let (replayed_dig, _, caught, head_unchanged) = run_toy_mutation(&pack_class, pack_seed, true);
    let got_mut = format!("blake3:{}", replayed_dig.to_hex());
    let replay_ok = rc == 0
        && out_json.contains("\"matched\":true")
        && out_json.contains("\"trial.planted_missed\"")
        && pack_seed == expected_seed
        && pack_ctrl == Some("missed")
        && pack_mut == Some(expected_mut.as_str())
        && got_mut == expected_mut
        && !caught
        && head_unchanged;

    let self_exe = std::env::current_exe().expect("current_exe");
    let self_dig = hash_binary_file(&self_exe).expect("hash probe binary");
    let base_inputs = BTreeMap::from([
        ("bin:mutation_framework".into(), self_dig),
        ("commit".into(), b3(b"bd043.mutation_framework.commit")),
        ("crash_pack".into(), pack_dig),
        ("fixtures".into(), format!("blake3:{}", hash_panel(&baseline_toy_panel()).to_hex())),
        ("lab_profile".into(), b3(b"lab_profile:ci")),
        ("mutation_library".into(), lib_dig),
        ("registry".into(), b3(include_bytes!("../../../registries/refusals.toml"))),
        ("stack_lock".into(), b3(include_bytes!("../../../franken-stack.lock"))),
    ]);
    let lane = format!("{}-{}", std::env::consts::ARCH, std::env::consts::OS);
    let mut log = TestLog::start(
        &ts, &run_id, "BD-043", base_inputs, "local-worker", &lane, "m0",
        &b3(include_bytes!("../schema/testlog-1.json")), &runner_manifest(), Some(0),
    ).expect("start replay log");
    log.push_step(StepInput {
        ts: ts.clone(), gate: None, stage: None, step: format!("replay.{expected_seed}"),
        seed: Seed::Lab(expected_seed), inputs: BTreeMap::new(),
        expected: Some((TypedValue::Digest(expected_mut), "spec:BD-043".into())),
        observed: Some(if replay_ok {
            TypedValue::Digest(got_mut)
        } else {
            TypedValue::Str(format!("replay_failed:rc={rc}:{out_json}"))
        }),
        cmp: "eq".into(), tolerance_id: None,
        verdict: if replay_ok { "PASS" } else { "FAIL" }.into(),
        decision: "measured".into(),
        reason: (!replay_ok).then(|| "crash_pack_replay_diverged".into()),
        refusal: None, fault: None, exec: None, vt_ns: Some(1), elapsed_ms: "0.2".into(),
    }).unwrap();

    let mut vctx = ValidationContext {
        fault_library: Some(&lib),
        known_fixture_bins: BTreeSet::from(["mutation_framework".into()]),
        ..ValidationContext::default()
    };
    let (bytes, rcpt) = log
        .finish(&ts, Some("1"), None, "tests/e2e/mutation_framework", &mut cas, &vctx)
        .expect("finish replay log");
    let vrep = validate_log_bytes(&bytes, &mut vctx);
    let end_verdict = if rcpt.crash_pack.is_some() { "FAIL" } else { "PASS" };
    std::fs::write(&log_path, &bytes).expect("write replay log");
    println!(
        "FPLINE_BD043_REPLAY:{{\"replay_rc\":{},\"rust_validator_ok\":{},\"raw_log_digest\":\"{}\",\"trace_digest\":\"{}\",\"verdict\":\"{}\"}}",
        rc, vrep.valid, rcpt.raw_log_digest, rcpt.trace_digest, end_verdict
    );
}

#[test]
fn e2e_bd_043_mutation_framework() {
    let root = repo_root();
    let self_exe = std::env::current_exe().expect("current_exe");
    let work = fresh_scratch("wrapper");
    let out_path = work.join("bd-043-mutation-framework.ndjson");
    let output = Command::new("bash")
        .arg(root.join("tests/e2e/mutation_framework"))
        .arg(&out_path)
        .env("FPLINE_BD043_PROBE_BIN", &self_exe)
        .output()
        .expect("spawn mutation_framework");
    assert!(
        output.status.success(),
        "mutation_framework failed (rc={:?})\nstdout: {}\nstderr: {}",
        output.status.code(),
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );
    assert!(out_path.is_file());
    let _ = std::fs::remove_dir_all(&work);
}
