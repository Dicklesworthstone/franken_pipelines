#![cfg(feature = "testlog")]
#![forbid(unsafe_code)]

//! E2E Cargo wrapper & compiled probe for `tests/e2e/coupon_ka_runner` (`BD-041`).
//!
//! Exercises `OracleStore` (empty-store refusal, `FMT-ORACLE-1` provenance validation,
//! `reviewer != captured_by`, anti-circularity candidate rejection, `cfr_edition` enforcement,
//! v2 erratum tombstoning with v1 historical preservation, exclusive OS lock, reopen reload,
//! post-pin CAS tamper rejection, `verify_manifest` + `verify_all_active`), `KaRunner` parsing
//! real pinned `&[u8]` oracle inputs (Barlow 49 CFR 192.105, manufactured 3-node loop network,
//! RM26-6 NOPR & Final hooks, `FPLINE-REF-187` missing tolerance refusal), `CompositeGateReceipt`
//! (`K ∧ F` umbrella), and `GATE-COUP-01` dev-only closure check (no production crate links
//! `fpline-coupon`). Cross-validated by both Rust `validate_log_bytes` and `testlog_v1.py`.

use fpline_core::hash::hash;
use fpline_coupon::testlog::{
    RunnerManifest, Seed, StepInput, TestLog, TypedValue, ValidationContext, hash_binary_file,
    validate_log_bytes,
};
use fpline_coupon::{
    ClaimKind, CompositeGateReceipt, DEFAULT_FIXTURE_BUDGET_BYTES, GateChildReceipt, KaRunner,
    KaToleranceRow, OracleCaptureRecord, OracleError, OracleStore, ToleranceTable,
    barlow_192_105_micro_psi, manufactured_network_mass_residual,
};
use fpline_object::CasStore;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;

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
    let dir = base.join(format!("fpline-bd041-{label}-{}-{nanos}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("create scratch dir");
    dir
}

fn b3(data: &[u8]) -> String {
    format!("blake3:{}", hash(data).to_hex())
}

fn capture(oracle_id: &str, version: u32, reg_derived: bool, source: &str, cfr: Option<&str>) -> OracleCaptureRecord {
    OracleCaptureRecord {
        oracle_id: oracle_id.to_owned(),
        version,
        source: source.to_owned(),
        retrieved_at: "2026-12-08T00:00:00Z".into(),
        publisher_version: "2026-11-01".into(),
        licence: "US-Federal-Public-Domain".into(),
        inputs_digest: [0u8; 32],
        outputs_digest: [0u8; 32],
        command: format!("python3 lab_oracles/capture.py --id {oracle_id} --ver {version}"),
        captured_by: "analyst-alice".into(),
        reviewer: "reviewer-bob".into(),
        cohort_ids: vec!["M0-KA".into()],
        cfr_edition: cfr.map(str::to_owned),
        regulation_derived: reg_derived,
        bead_ref: (version > 1).then(|| "BD-041-ERR-1".into()),
        erratum_reason: (version > 1).then(|| "Independent erratum revision".into()),
        tombstoned_by_version: None,
        payload_bytes: 0,
    }
}

fn parse_barlow_inputs(raw: &[u8]) -> Result<i128, String> {
    let s = std::str::from_utf8(raw).map_err(|e| e.to_string())?;
    let v: Vec<i128> = s
        .split(',')
        .map(|t| t.trim().parse::<i128>().map_err(|e| e.to_string()))
        .collect::<Result<_, _>>()?;
    if v.len() != 6 {
        return Err("expected 6 Barlow params".into());
    }
    barlow_192_105_micro_psi(v[0], v[1], v[2], v[3], v[4], v[5])
}

fn parse_network_inputs(raw: &[u8]) -> Result<i128, String> {
    let s = std::str::from_utf8(raw).map_err(|e| e.to_string())?;
    let (mut rcpts, mut delivs, mut linepack): (Option<Vec<i128>>, Option<Vec<i128>>, Option<i128>) = (None, None, None);
    for part in s.split(';') {
        let (k, v) = part.split_once('=').ok_or_else(|| format!("bad kv `{part}`"))?;
        match k.trim() {
            "receipts" => {
                rcpts = Some(
                    v.split(',')
                        .map(|t| t.trim().parse::<i128>().map_err(|e| e.to_string()))
                        .collect::<Result<_, _>>()?,
                );
            }
            "deliveries" => {
                delivs = Some(
                    v.split(',')
                        .map(|t| t.trim().parse::<i128>().map_err(|e| e.to_string()))
                        .collect::<Result<_, _>>()?,
                );
            }
            "linepack" => {
                linepack = Some(v.trim().parse::<i128>().map_err(|e| e.to_string())?);
            }
            other => return Err(format!("unknown key `{other}`")),
        }
    }
    let (Some(r), Some(d), Some(lp)) = (rcpts, delivs, linepack) else {
        return Err("missing receipts, deliveries, or linepack".into());
    };
    Ok(manufactured_network_mass_residual(&r, &d, lp))
}

fn parse_ratio_inputs(raw: &[u8], exp_inc: u64, exp_tot: u64) -> Result<i128, String> {
    let s = std::str::from_utf8(raw).map_err(|e| e.to_string())?;
    let (mut num, mut den, mut inc, mut tot) = (None, None, None, None);
    for part in s.split(';') {
        let (k, v) = part.split_once('=').ok_or_else(|| format!("bad kv `{part}`"))?;
        match k.trim() {
            "num" => num = Some(v.trim().parse::<i128>().map_err(|e| e.to_string())?),
            "den" => den = Some(v.trim().parse::<i128>().map_err(|e| e.to_string())?),
            "included" => inc = Some(v.trim().parse::<u64>().map_err(|e| e.to_string())?),
            "total" => tot = Some(v.trim().parse::<u64>().map_err(|e| e.to_string())?),
            other => return Err(format!("unknown key `{other}`")),
        }
    }
    match (num, den, inc, tot) {
        (Some(n), Some(d), Some(i), Some(t)) if d > 1 && i == exp_inc && t == exp_tot && d == i128::from(i) && n % d == 0 => Ok(n / d),
        _ => Err("missing or invalid num/den/included/total".into()),
    }
}

fn production_crates_coupon_free(root: &Path) -> (bool, usize) {
    let crates_dir = root.join("crates");
    let Ok(rd) = std::fs::read_dir(&crates_dir) else {
        return (false, 0);
    };
    let mut scanned = 0usize;
    let mut clean = true;
    for entry in rd.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if matches!(name, "fpline-coupon" | "fpline-lab") {
            continue;
        }
        let manifest = path.join("Cargo.toml");
        if !manifest.is_file() {
            continue;
        }
        scanned += 1;
        let Ok(txt) = std::fs::read_to_string(&manifest) else {
            return (false, scanned);
        };
        let mut in_prod_deps = false;
        for raw in txt.lines() {
            let line = raw.split('#').next().unwrap_or("").trim();
            if line.starts_with('[') && line.ends_with(']') {
                let inner = line[1..line.len() - 1].trim();
                let is_dev = inner == "dev-dependencies"
                    || inner.starts_with("dev-dependencies.")
                    || inner.contains(".dev-dependencies");
                if !is_dev && (inner == "dependencies.fpline-coupon" || inner == "build-dependencies.fpline-coupon" || inner.ends_with(".dependencies.fpline-coupon") || inner.ends_with(".build-dependencies.fpline-coupon")) {
                    clean = false;
                }
                in_prod_deps = !is_dev
                    && (inner == "dependencies"
                        || inner == "build-dependencies"
                        || inner.starts_with("dependencies.")
                        || inner.starts_with("build-dependencies.")
                        || (inner.starts_with("target.") && (inner.contains(".dependencies") || inner.contains(".build-dependencies"))));
                continue;
            }
            if in_prod_deps
                && (line
                    .strip_prefix("fpline-coupon")
                    .is_some_and(|rest| rest.starts_with(|c: char| c.is_ascii_whitespace() || c == '=' || c == '.'))
                    || line.contains("\"fpline-coupon\"")
                    || line.contains("'fpline-coupon'"))
            {
                clean = false;
            }
        }
    }
    (clean && scanned >= 25, scanned)
}

#[test]
#[ignore = "probe invoked by tests/e2e/coupon_ka_runner"]
fn bd041_probe_coupon_ka_runner() {
    let log_path = PathBuf::from(std::env::var("FPLINE_BD041_LOG_PATH").expect("FPLINE_BD041_LOG_PATH"));
    let run_id = std::env::var("FPLINE_BD041_RUN_ID").expect("FPLINE_BD041_RUN_ID");
    let ts = std::env::var("FPLINE_BD041_TS").expect("FPLINE_BD041_TS");
    let root = repo_root();
    let work = fresh_scratch("e2e");
    let mut log_cas = CasStore::open(work.join("log_cas")).expect("open log CAS");

    let self_exe = std::env::current_exe().expect("current_exe");
    let self_dig = hash_binary_file(&self_exe).expect("hash probe binary");
    let tols_bytes = include_bytes!("../../../fixtures/golden/registry/tolerances/canonical.toml");
    let base_inputs = BTreeMap::from([
        ("bin:coupon_ka_runner".into(), self_dig),
        ("commit".into(), b3(b"bd041.coupon_ka_runner.commit")),
        ("fixtures".into(), b3(tols_bytes)),
        ("registry".into(), b3(include_bytes!("../../../registries/refusals.toml"))),
        ("stack_lock".into(), b3(include_bytes!("../../../franken-stack.lock"))),
    ]);
    let runner_manifest = RunnerManifest {
        operator: "owner".into(),
        model_family: "gemini".into(),
        odr: "odr_open_001_b_20261202_01".into(),
    };
    let lane = format!("{}-{}", std::env::consts::ARCH, std::env::consts::OS);
    let mut log = TestLog::start(
        &ts, &run_id, "BD-041", base_inputs, "local-worker", &lane, "m0",
        &b3(include_bytes!("../schema/testlog-1.json")), &runner_manifest, Some(0),
    ).expect("start BD-041 log");

    let mut vt = 1u64;
    let oracle_dir = work.join("oracle_store");
    let mut store = OracleStore::open(&oracle_dir, DEFAULT_FIXTURE_BUDGET_BYTES).expect("open oracle store");

    // 1. Empty store refusal (no vacuous Ok(0) on verify_all_active or verify_manifest).
    let empty_refused = matches!(store.verify_all_active(), Err(OracleError::EmptyStore))
        && matches!(store.verify_manifest(&["OR-BARLOW-192-105"]), Err(OracleError::OracleNotFound { .. }))
        && matches!(store.verify_manifest(&[]), Err(OracleError::IncompleteCapture(_)));
    log.push_step(StepInput {
        ts: ts.clone(), gate: None, stage: None, step: "oracle.refuse_empty_store".into(),
        seed: Seed::None, inputs: BTreeMap::new(),
        expected: Some((TypedValue::Bool(true), "spec:BD-041".into())),
        observed: Some(TypedValue::Bool(empty_refused)),
        cmp: "eq".into(), tolerance_id: None,
        verdict: if empty_refused { "PASS" } else { "FAIL" }.into(),
        decision: if empty_refused { "refused" } else { "accepted" }.into(),
        reason: (!empty_refused).then(|| "empty_oracle_store_accepted".into()),
        refusal: None, fault: None, exec: None, vt_ns: Some(vt), elapsed_ms: "0.1".into(),
    }).unwrap();
    vt += 1;

    // 2. Provenance & anti-circularity negative controls.
    let mut self_rev = capture("OR-SELF", 1, false, "https://example.gov/s", None);
    self_rev.reviewer = self_rev.captured_by.clone();
    let mut cand_gen = capture("OR-CAND", 1, false, "https://example.gov/c", None);
    cand_gen.command = "/usr/local/bin/fpline ratebase screen".into();
    let no_cfr = capture("OR-NOCFR", 1, true, "https://www.ecfr.gov/49/192.105", None);
    let prov_ok = matches!(store.pin_oracle(self_rev, b"1", b"1"), Err(OracleError::SelfReviewed { .. }))
        && matches!(store.pin_oracle(cand_gen, b"1", b"1"), Err(OracleError::CandidateGenerated { .. }))
        && matches!(store.pin_oracle(no_cfr, b"1", b"1"), Err(OracleError::MissingCfrEdition { .. }));
    log.push_step(StepInput {
        ts: ts.clone(), gate: None, stage: None, step: "oracle.refuse_invalid_provenance".into(),
        seed: Seed::None, inputs: BTreeMap::new(),
        expected: Some((TypedValue::Bool(true), "spec:BD-041".into())),
        observed: Some(TypedValue::Bool(prov_ok)),
        cmp: "eq".into(), tolerance_id: None,
        verdict: if prov_ok { "PASS" } else { "FAIL" }.into(),
        decision: if prov_ok { "refused" } else { "accepted" }.into(),
        reason: (!prov_ok).then(|| "invalid_provenance_accepted".into()),
        refusal: None, fault: None, exec: None, vt_ns: Some(vt), elapsed_ms: "0.1".into(),
    }).unwrap();
    vt += 1;

    // 3. Pin 4 oracles + v2 erratum tombstoning + exclusive lock + reopen reload + verify_manifest.
    store.pin_oracle(
        capture("OR-BARLOW-192-105", 1, true, "https://www.ecfr.gov/49/192.105", Some("49 CFR 192.105 (2026-10-01)")),
        b"52000,500000,24000000,720000,1000000,1000000", b"1560000000",
    ).expect("pin barlow v1");
    store.pin_oracle(
        capture("OR-BARLOW-192-105", 2, true, "https://www.ecfr.gov/49/192.105", Some("49 CFR 192.105 (2026-11-01)")),
        b"60000,500000,24000000,720000,1000000,1000000", b"1800000000",
    ).expect("pin barlow v2");
    store.pin_oracle(
        capture("OR-MFG-NET-01", 1, false, "manufactured:3-node-loop-v1", None),
        b"receipts=100000000,50000000;deliveries=90000000,55000000;linepack=5000000", b"0",
    ).expect("pin network");
    store.pin_oracle(
        capture("OR-RM26-6-NOPR", 1, true, "FERC eLibrary 20251120-3018 Exh1!C11", Some("18 CFR 342.3 (2025-11-20)")),
        b"num=-222033871585344;den=156;total=196;included=156", b"-1423294048624",
    ).expect("pin nopr");
    store.pin_oracle(
        capture("OR-RM26-6-FINAL", 1, true, "FERC eLibrary 20260424-4000 Exh1!D12", Some("18 CFR 342.3 (2026-04-24)")),
        b"num=-84937722671335;den=155;total=195;included=155", b"-547985307557",
    ).expect("pin final");
    let lock_fenced = matches!(OracleStore::open(&oracle_dir, DEFAULT_FIXTURE_BUDGET_BYTES), Err(OracleError::StoreLocked { .. }));
    drop(store);
    let store = OracleStore::open(&oracle_dir, DEFAULT_FIXTURE_BUDGET_BYTES).expect("reopen oracle store");
    let req_manifest = ["OR-BARLOW-192-105", "OR-MFG-NET-01", "OR-RM26-6-NOPR", "OR-RM26-6-FINAL"];
    let verified_count = store.verify_manifest(&req_manifest).unwrap_or(0);
    let pin_ok = lock_fenced
        && verified_count == 4
        && store.active_version("OR-BARLOW-192-105") == Some(2)
        && store.get_record("OR-BARLOW-192-105", 1).is_some_and(|r| r.tombstoned_by_version == Some(2))
        && store.verify_and_read("OR-BARLOW-192-105", 1).is_ok();
    log.push_step(StepInput {
        ts: ts.clone(), gate: None, stage: None, step: "oracle.pin_reload_verify_manifest".into(),
        seed: Seed::Fixture("bd041_4_oracles_v1".into()), inputs: BTreeMap::new(),
        expected: Some((TypedValue::from_u64(4), "spec:BD-041".into())),
        observed: Some(if pin_ok || verified_count != 4 {
            TypedValue::from_u64(verified_count as u64)
        } else {
            TypedValue::Str("lock_or_tombstone_invariant_failed".into())
        }),
        cmp: "eq".into(), tolerance_id: None,
        verdict: if pin_ok { "PASS" } else { "FAIL" }.into(),
        decision: "measured".into(),
        reason: (!pin_ok).then(|| "oracle_manifest_verification_failed".into()),
        refusal: None, fault: None, exec: None, vt_ns: Some(vt), elapsed_ms: "0.5".into(),
    }).unwrap();
    vt += 1;

    // 4. Input-driven KA runner evaluations + FPLINE-REF-187 refusal.
    let mut tol = ToleranceTable::default();
    tol.register(KaToleranceRow { ka_id: "KA-BARLOW-192-105".into(), qoi: "design_pressure_psig".into(), max_abs_error_mantissa: 0, scale: 6, source_rule: "49 CFR 192.105 exact".into() }).unwrap();
    tol.register(KaToleranceRow { ka_id: "KA-MFG-NET-01".into(), qoi: "mass_residual_mmscfd".into(), max_abs_error_mantissa: 0, scale: 6, source_rule: "exact conservation".into() }).unwrap();
    tol.register(KaToleranceRow { ka_id: "KA-RB-01-NOPR".into(), qoi: "index_adder_pp".into(), max_abs_error_mantissa: 1000, scale: 12, source_rule: "RM26-6 NOPR".into() }).unwrap();
    tol.register(KaToleranceRow { ka_id: "KA-RB-01-FINAL".into(), qoi: "index_adder_pp".into(), max_abs_error_mantissa: 1000, scale: 12, source_rule: "RM26-6 Final".into() }).unwrap();
    let ka = KaRunner::new(&store, &tol);
    let r_b1 = ka.run_exact_scalar_ka("KA-BARLOW-192-105", "OR-BARLOW-192-105", 1, 1, 1, parse_barlow_inputs).unwrap();
    let r_b2 = ka.run_exact_scalar_ka("KA-BARLOW-192-105", "OR-BARLOW-192-105", 2, 1, 1, parse_barlow_inputs).unwrap();
    let r_net = ka.run_exact_scalar_ka("KA-MFG-NET-01", "OR-MFG-NET-01", 1, 3, 3, parse_network_inputs).unwrap();
    let r_nopr = ka.run_exact_scalar_ka("KA-RB-01-NOPR", "OR-RM26-6-NOPR", 1, 156, 196, |raw| parse_ratio_inputs(raw, 156, 196)).unwrap();
    let r_fin = ka.run_exact_scalar_ka("KA-RB-01-FINAL", "OR-RM26-6-FINAL", 1, 155, 195, |raw| parse_ratio_inputs(raw, 155, 195)).unwrap();
    let ka_cases = [
        ("ka.barlow_v1_historical", "oracle:OR-BARLOW-192-105@1", r_b1.passed, "1560.000000", r_b1.measured_display.as_str()),
        ("ka.barlow_v2_active", "oracle:OR-BARLOW-192-105@2", r_b2.passed, "1800.000000", r_b2.measured_display.as_str()),
        ("ka.manufactured_network", "oracle:OR-MFG-NET-01@1", r_net.passed, "0.000000", r_net.measured_display.as_str()),
        ("ka.rm26_6_nopr", "oracle:OR-RM26-6-NOPR@1", r_nopr.passed, "-1.423294048624", r_nopr.measured_display.as_str()),
        ("ka.rm26_6_final", "oracle:OR-RM26-6-FINAL@1", r_fin.passed, "-0.547985307557", r_fin.measured_display.as_str()),
    ];
    for (st_name, src, passed, exp_disp, obs_disp) in ka_cases {
        let ok = passed && obs_disp == exp_disp;
        log.push_step(StepInput {
            ts: ts.clone(), gate: None, stage: None, step: st_name.into(),
            seed: Seed::Fixture(st_name.into()), inputs: BTreeMap::new(),
            expected: Some((TypedValue::Str(exp_disp.into()), src.into())),
            observed: Some(TypedValue::Str(obs_disp.into())),
            cmp: "eq".into(), tolerance_id: None,
            verdict: if ok { "PASS" } else { "FAIL" }.into(),
            decision: "measured".into(),
            reason: (!ok).then(|| "ka_runner_mismatch".into()),
            refusal: None, fault: None, exec: None, vt_ns: Some(vt), elapsed_ms: "0.1".into(),
        }).unwrap();
        vt += 1;
    }

    let ok187 = ka
        .run_exact_scalar_ka("KA-UNREGISTERED", "OR-BARLOW-192-105", 2, 1, 1, parse_barlow_inputs)
        .err()
        .is_some_and(|e| e.refusal_code() == Some("FPLINE-REF-187"));
    log.push_step(StepInput {
        ts: ts.clone(), gate: None, stage: None, step: "refuse.missing_tolerance".into(),
        seed: Seed::None, inputs: BTreeMap::new(),
        expected: Some((TypedValue::Refusal { code: "FPLINE-REF-187".into(), title: "ToleranceUnregistered".into() }, "spec:BD-041".into())),
        observed: Some(if ok187 {
            TypedValue::Refusal { code: "FPLINE-REF-187".into(), title: "ToleranceUnregistered".into() }
        } else {
            TypedValue::Str("expected_187".into())
        }),
        cmp: "eq".into(), tolerance_id: None,
        verdict: if ok187 { "PASS" } else { "FAIL" }.into(),
        decision: if ok187 { "refused" } else { "accepted" }.into(),
        reason: (!ok187).then(|| "expected_187".into()),
        refusal: ok187.then(|| ("FPLINE-REF-187".into(), "ToleranceUnregistered".into())),
        fault: None, exec: None, vt_ns: Some(vt), elapsed_ms: "0.1".into(),
    }).unwrap();
    vt += 1;

    // 5. Composite K ∧ F receipt (A-10): passing K child (real oracle pin!) + failing F child -> umbrella fails.
    let comp = CompositeGateReceipt::compose(
        "GATE-STORE-01",
        vec![
            r_b2.clone(),
            GateChildReceipt {
                gtr_id: "gtr_f1".into(),
                gate_id: "GATE-STORE-01-F".into(),
                claim_kind: ClaimKind::Performance,
                oracle_id: None,
                oracle_version: None,
                oracle_record_digest: None,
                passed: false,
                measured_display: "120ms".into(),
                expected_display: "50ms".into(),
                max_error_display: "0ms".into(),
                denominator_passed: 0,
                denominator_total: 1,
                is_target_placeholder: false,
            },
        ],
    ).expect("compose K∧F");
    let comp_ok = !comp.passed && comp.children.len() == 2 && comp.children[0].passed;
    log.push_step(StepInput {
        ts: ts.clone(), gate: None, stage: None, step: "composite.k_and_f_conjunction".into(),
        seed: Seed::None, inputs: BTreeMap::new(),
        expected: Some((TypedValue::Bool(true), "spec:BD-041".into())),
        observed: Some(TypedValue::Bool(comp_ok)),
        cmp: "eq".into(), tolerance_id: None,
        verdict: if comp_ok { "PASS" } else { "FAIL" }.into(),
        decision: "measured".into(),
        reason: (!comp_ok).then(|| "composite_conjunction_mismatch".into()),
        refusal: None, fault: None, exec: None, vt_ns: Some(vt), elapsed_ms: "0.1".into(),
    }).unwrap();
    vt += 1;

    // 6. Post-pin CAS chunk tamper detection.
    let mut tampered = 0usize;
    for entry in std::fs::read_dir(oracle_dir.join("chunks")).expect("read chunks").flatten() {
        let p = entry.path();
        if p.is_file() {
            let mut data = std::fs::read(&p).unwrap();
            if let Some(b) = data.first_mut() {
                *b ^= 0xFF;
            }
            std::fs::write(&p, data).unwrap();
            tampered += 1;
        }
    }
    let tamper_caught = tampered > 0 && matches!(store.verify_all_active(), Err(OracleError::TamperedPayload { .. }));
    log.push_step(StepInput {
        ts: ts.clone(), gate: None, stage: None, step: "oracle.tamper_rejected".into(),
        seed: Seed::None, inputs: BTreeMap::new(),
        expected: Some((TypedValue::Bool(true), "spec:BD-041".into())),
        observed: Some(TypedValue::Bool(tamper_caught)),
        cmp: "eq".into(), tolerance_id: None,
        verdict: if tamper_caught { "PASS" } else { "FAIL" }.into(),
        decision: if tamper_caught { "refused" } else { "accepted" }.into(),
        reason: (!tamper_caught).then(|| "tampered_oracle_not_caught".into()),
        refusal: None, fault: None, exec: None, vt_ns: Some(vt), elapsed_ms: "0.2".into(),
    }).unwrap();
    vt += 1;

    // 7. GATE-COUP-01 dev-only boundary: zero production crates link `fpline-coupon`.
    let (link_clean, scanned_crates) = production_crates_coupon_free(&root);
    log.push_step(StepInput {
        ts: ts.clone(), gate: None, stage: None, step: "closure.production_coupon_free".into(),
        seed: Seed::None, inputs: BTreeMap::new(),
        expected: Some((TypedValue::Bool(true), "spec:BD-041".into())),
        observed: Some(TypedValue::Bool(link_clean)),
        cmp: "eq".into(), tolerance_id: None,
        verdict: if link_clean { "PASS" } else { "FAIL" }.into(),
        decision: "measured".into(),
        reason: (!link_clean).then(|| "production_crate_depends_on_fpline_coupon".into()),
        refusal: None, fault: None, exec: None, vt_ns: Some(vt), elapsed_ms: "0.3".into(),
    }).unwrap();

    let mut ctx = ValidationContext {
        known_fixture_bins: BTreeSet::from(["coupon_ka_runner".into()]),
        ..ValidationContext::default()
    };
    let (bytes, rcpt) = log
        .finish(&ts, Some("3"), None, "tests/e2e/coupon_ka_runner", &mut log_cas, &ctx)
        .expect("finish BD-041 log");
    let rep = validate_log_bytes(&bytes, &mut ctx);
    let end_verdict = if rcpt.crash_pack.is_some() { "FAIL" } else { "PASS" };
    std::fs::write(&log_path, &bytes).expect("write BD-041 log");
    println!(
        "FPLINE_BD041_SUMMARY:{{\"lane\":\"{}\",\"verified_oracles\":{},\"scanned_prod_crates\":{},\"rust_validator_ok\":{},\"log_digest\":\"{}\",\"raw_log_digest\":\"{}\",\"trace_digest\":\"{}\",\"verdict\":\"{}\"}}",
        lane, verified_count, scanned_crates, rep.valid, rcpt.log_digest, rcpt.raw_log_digest, rcpt.trace_digest, end_verdict
    );
    let _ = std::fs::remove_dir_all(&work);
}

#[test]
fn e2e_bd_041_coupon_ka_runner() {
    let root = repo_root();
    let self_exe = std::env::current_exe().expect("current_exe");
    let work = fresh_scratch("wrapper");
    let out_path = work.join("bd-041-coupon-ka-runner.ndjson");
    let output = Command::new("bash")
        .arg(root.join("tests/e2e/coupon_ka_runner"))
        .arg(&out_path)
        .env("FPLINE_BD041_PROBE_BIN", &self_exe)
        .output()
        .expect("spawn coupon_ka_runner");
    assert!(
        output.status.success(),
        "coupon_ka_runner failed (rc={:?})\nstdout: {}\nstderr: {}",
        output.status.code(),
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );
    assert!(out_path.is_file());
    let _ = std::fs::remove_dir_all(&work);
}
