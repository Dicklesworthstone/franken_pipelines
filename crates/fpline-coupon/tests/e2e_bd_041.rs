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
use fpline_coupon::mutation::{ControlId, FaultLibrary, MutationKind};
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

// One deterministic trial covers the full set of planted dependency edges.
struct ProductionLinkTrial {
    digest: fpline_core::Digest,
    controls: [ControlId; 1],
}

impl FaultLibrary for ProductionLinkTrial {
    fn library_digest(&self) -> fpline_core::Digest {
        self.digest
    }
    fn has_class(&self, class_id: &str) -> bool {
        class_id == "production_link"
    }
    fn controls(&self, class_id: &str) -> &[ControlId] {
        if self.has_class(class_id) { &self.controls } else { &[] }
    }
    fn trials(&self, class_id: &str) -> u32 {
        u32::from(self.has_class(class_id))
    }
    fn kind(&self, class_id: &str) -> Option<MutationKind> {
        self.has_class(class_id).then_some(MutationKind::Deterministic)
    }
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

// Fast manifest check for the probe. xtask check-layers separately walks
// the resolved graph, including renamed and transitive dependencies.
fn manifest_excludes_oracles(text: &str) -> bool {
    let forbidden = |name: &str| {
        let name = name.replace('_', "-");
        name.starts_with("fpline-coupon") || name.starts_with("fpline-lab")
            || (name.starts_with("fpline-") && (name.contains("fixture") || name.contains("oracle")))
    };
    let mut production = false;
    for raw in text.lines() {
        let line = raw.split('#').next().unwrap_or("").trim();
        if line.starts_with('[') && line.ends_with(']') {
            production = line.split(['[', ']', '.']).any(|s| matches!(s.trim(), "dependencies" | "build-dependencies"))
                && !line.contains("dev-dependencies");
        }
        if production && line.split(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '-' | '_')))
            .any(forbidden)
        {
            return false;
        }
    }
    true
}

fn production_crates_coupon_free(root: &Path) -> (bool, usize) {
    let mut paths = vec![root.join("xtask/Cargo.toml")];
    for entry in std::fs::read_dir(root.join("crates")).expect("read production crates") {
        let dir = entry.expect("read crate entry").path();
        if !matches!(dir.file_name().and_then(|n| n.to_str()), Some("fpline-coupon" | "fpline-lab"))
            && dir.join("Cargo.toml").is_file()
        {
            paths.push(dir.join("Cargo.toml"));
        }
    }
    let mut clean = true;
    for path in &paths {
        clean &= manifest_excludes_oracles(&std::fs::read_to_string(path).expect("read manifest"));
    }
    (clean && paths.len() > 25, paths.len() - 1)
}

fn runner_field(key: &str) -> String {
    let value = std::env::var(key).unwrap_or_default();
    let value = value.trim();
    if value.is_empty() || value == "unknown" {
        assert_ne!(std::env::var("FPLINE_REQUIRE_RUNNER_IDENTITY").as_deref(), Ok("1"),
            "runner identity required, missing {key}");
        "unknown".into()
    } else {
        value.into()
    }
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
    let source = b3(include_bytes!("e2e_bd_041.rs"));
    let stack = b3(include_bytes!("../../../franken-stack.lock"));
    let registry = b3(include_bytes!("../../../registries/refusals.toml"));
    let fixtures = b3(tols_bytes);
    let head = Command::new("git").current_dir(&root).args(["rev-parse", "HEAD"]).output().ok()
        .filter(|o| o.status.success()).and_then(|o| String::from_utf8(o.stdout).ok())
        .filter(|s| matches!(s.trim().len(), 40 | 64) && s.trim().bytes().all(|b| b.is_ascii_hexdigit()));
    let commit = head.as_deref().map_or_else(
        || b3(format!("{self_dig}|{source}|{stack}|{registry}|{fixtures}").as_bytes()),
        |h| b3(h.trim().as_bytes()),
    );
    let mut planted = String::new();
    let mut declarations = Vec::new();
    for package in ["crates/fpline-service", "crates/fpline-cli", "crates/fpline-registry", "xtask"] {
        let original = std::fs::read_to_string(root.join(package).join("Cargo.toml")).unwrap();
        for target in ["fpline-coupon", "fpline-lab", "fpline-oracle-tools", "fpline-ka-fixtures"] {
            let edge = format!("\n[target.'cfg(unix)'.build-dependencies]\nrenamed = {{ package = \"{target}\", version = \"0.0.1\" }}\n");
            planted.push_str(package);
            planted.push_str(&edge);
            declarations.push((original.clone(), edge));
        }
    }
    let trial = ProductionLinkTrial {
        digest: hash(planted.as_bytes()),
        controls: [ControlId::new("GATE-COUP-01")],
    };
    let library = format!("blake3:{}", trial.library_digest().to_hex());
    let started = std::time::Instant::now();
    let mut previous = started;
    let mut elapsed_ms = || {
        let now = std::time::Instant::now();
        let duration = now.duration_since(previous);
        previous = now;
        duration.as_millis().to_string()
    };
    let mut vt = 1u64;
    let oracle_dir = work.join("oracle_store");
    let mut store = OracleStore::open(&oracle_dir, DEFAULT_FIXTURE_BUDGET_BYTES).expect("open oracle store");

    // 1. Empty store refusal (no vacuous Ok(0) on verify_all_active or verify_manifest).
    let empty_refused = matches!(store.verify_all_active(), Err(OracleError::EmptyStore))
        && matches!(store.verify_manifest(&["OR-BARLOW-192-105"]), Err(OracleError::OracleNotFound { .. }))
        && matches!(store.verify_manifest(&[]), Err(OracleError::IncompleteCapture(_)));
    let empty_step = StepInput {
        ts: ts.clone(), gate: None, stage: None, step: "oracle.refuse_empty_store".into(),
        seed: Seed::None, inputs: BTreeMap::new(),
        expected: Some((TypedValue::Bool(true), "spec:BD-041".into())),
        observed: Some(TypedValue::Bool(empty_refused)),
        cmp: "eq".into(), tolerance_id: None,
        verdict: if empty_refused { "PASS" } else { "FAIL" }.into(),
        decision: if empty_refused { "refused" } else { "accepted" }.into(),
        reason: (!empty_refused).then(|| "empty_oracle_store_accepted".into()),
        refusal: None, fault: None, exec: None, vt_ns: Some(vt), elapsed_ms: elapsed_ms(),
    };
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
    let provenance_step = StepInput {
        ts: ts.clone(), gate: None, stage: None, step: "oracle.refuse_invalid_provenance".into(),
        seed: Seed::None, inputs: BTreeMap::new(),
        expected: Some((TypedValue::Bool(true), "spec:BD-041".into())),
        observed: Some(TypedValue::Bool(prov_ok)),
        cmp: "eq".into(), tolerance_id: None,
        verdict: if prov_ok { "PASS" } else { "FAIL" }.into(),
        decision: if prov_ok { "refused" } else { "accepted" }.into(),
        reason: (!prov_ok).then(|| "invalid_provenance_accepted".into()),
        refusal: None, fault: None, exec: None, vt_ns: Some(vt), elapsed_ms: elapsed_ms(),
    };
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
    let pins = [
        ("OR-BARLOW-192-105", 1), ("OR-BARLOW-192-105", 2), ("OR-MFG-NET-01", 1),
        ("OR-RM26-6-NOPR", 1), ("OR-RM26-6-FINAL", 1),
    ].map(|(id, version)| {
        let pin = store.get_record(id, version).expect("pinned capture").record_digest();
        (id, version, fpline_core::Digest::from_bytes(pin))
    });
    let index_pin = b3(&std::fs::read(oracle_dir.join("oracles.fpln")).expect("read pinned index"));
    drop(store);
    let base_inputs = BTreeMap::from([
        ("oracles".into(), index_pin.clone()),
        ("mutation_library".into(), library.clone()),
        ("bin:coupon_ka_runner".into(), self_dig),
        ("commit".into(), commit),
        ("fixtures".into(), fixtures),
        ("registry".into(), registry),
        ("stack_lock".into(), stack),
        ("probe_source".into(), source),
    ]);
    let runner_manifest = RunnerManifest {
        operator: runner_field("FPLINE_RUNNER_OPERATOR"),
        model_family: runner_field("FPLINE_RUNNER_MODEL_FAMILY"),
        odr: runner_field("FPLINE_RUNNER_ODR"),
    };
    let lane = format!("{}-{}", std::env::consts::ARCH, std::env::consts::OS);
    let mut log = TestLog::start(
        &ts, &run_id, "BD-041", base_inputs, "local-worker", &lane, "m0",
        &b3(include_bytes!("../schema/testlog-1.json")), &runner_manifest, Some(0),
    ).expect("start BD-041 log");

    log.push_step(empty_step).unwrap();
    log.push_step(provenance_step).unwrap();
    // Exercise the same read-only inspection used by the production handler.
    for (id, version, expected) in pins {
        let result = fpline_object::capture::inspect_capture(&oracle_dir, id, Some(version), Some(expected));
        let actual = result.as_ref().ok().map(|v| fpline_core::Digest::from_bytes(v.record.record_digest()));
        let ok = actual == Some(expected);
        let label = id.to_ascii_lowercase().replace('-', "_");
        let mut inputs = BTreeMap::from([("oracle_record".into(), format!("blake3:{}", expected.to_hex()))]);
        if let Ok(v) = result {
            inputs.insert("oracles".into(), format!("blake3:{}", v.index_digest.to_hex()));
        }
        log.push_step(StepInput {
            ts: ts.clone(), gate: None, stage: None, step: format!("oracle.verify.{label}.v{version}"),
            seed: Seed::Fixture(label), inputs,
            expected: Some((TypedValue::Digest(format!("blake3:{}", expected.to_hex())), format!("oracle:{id}@{version}"))),
            observed: Some(actual.map_or_else(|| TypedValue::Str("unverifiable".into()),
                |d| TypedValue::Digest(format!("blake3:{}", d.to_hex())))),
            cmp: "eq".into(), tolerance_id: None,
            verdict: if ok { "PASS" } else { "FAIL" }.into(),
            decision: if ok { "accepted" } else { "refused" }.into(),
            reason: (!ok).then(|| "reopened_capture_mismatch".into()),
            refusal: None, fault: None, exec: None, vt_ns: Some(vt), elapsed_ms: elapsed_ms(),
        }).unwrap();
        vt += 1;
    }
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
        refusal: None, fault: None, exec: None, vt_ns: Some(vt), elapsed_ms: elapsed_ms(),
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
        ("ka.barlow_v1_historical", &r_b1, "1560.000000"),
        ("ka.barlow_v2_active", &r_b2, "1800.000000"),
        ("ka.manufactured_network", &r_net, "0.000000"),
        ("ka.rm26_6_nopr", &r_nopr, "-1.423294048624"),
        ("ka.rm26_6_final", &r_fin, "-0.547985307557"),
    ];
    for (st_name, receipt, exp_disp) in ka_cases {
        let row = tol.lookup(&receipt.gate_id).unwrap();
        let pin = fpline_core::Digest::from_bytes(receipt.oracle_record_digest.unwrap());
        let src = format!("oracle:{}@{}", receipt.oracle_id.as_deref().unwrap(), receipt.oracle_version.unwrap());
        let quantity = |display: &str| TypedValue::Exact {
            v: display.replace('.', "").parse::<i128>().unwrap().to_string(),
            scale: row.scale,
            kind: row.qoi.clone(),
            basis: row.ka_id.clone(),
        };
        let ok = receipt.passed && receipt.measured_display == exp_disp && receipt.expected_display == exp_disp;
        log.push_step(StepInput {
            ts: ts.clone(), gate: None, stage: None, step: st_name.into(),
            seed: Seed::Fixture(st_name.into()),
            inputs: BTreeMap::from([("oracle_record".into(), format!("blake3:{}", pin.to_hex()))]),
            expected: Some((quantity(exp_disp), src)),
            observed: Some(quantity(&receipt.measured_display)),
            cmp: "eq".into(), tolerance_id: None,
            verdict: if ok { "PASS" } else { "FAIL" }.into(),
            decision: "measured".into(),
            reason: (!ok).then(|| "ka_runner_mismatch".into()),
            refusal: None, fault: None, exec: None, vt_ns: Some(vt), elapsed_ms: elapsed_ms(),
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
        fault: None, exec: None, vt_ns: Some(vt), elapsed_ms: elapsed_ms(),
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
        refusal: None, fault: None, exec: None, vt_ns: Some(vt), elapsed_ms: elapsed_ms(),
    }).unwrap();
    vt += 1;

    let receipts = std::slice::from_ref(&comp);
    let delivery = ka.render_verified_delivery_markdown(receipts).expect("verify delivery");
    let rerender = ka.render_verified_delivery_markdown(receipts).expect("repeat delivery");
    assert!(delivery.contains("1800.000000") && delivery.contains("OR-BARLOW-192-105@v2"));
    assert!(delivery.contains("**PASS**") && delivery.contains("**FAIL**"));
    let stable = delivery == rerender;
    log.push_step(StepInput {
        ts: ts.clone(), gate: None, stage: None, step: "render.delivery".into(),
        seed: Seed::None,
        inputs: BTreeMap::from([
            ("delivery".into(), b3(delivery.as_bytes())),
            ("rerender".into(), b3(rerender.as_bytes())),
        ]),
        expected: Some((TypedValue::Bool(true), "spec:BD-041".into())),
        observed: Some(TypedValue::Bool(stable)),
        cmp: "eq".into(), tolerance_id: None,
        verdict: if stable { "PASS" } else { "FAIL" }.into(),
        decision: "measured".into(),
        reason: (!stable).then(|| "delivery_render_changed".into()),
        refusal: None, fault: None, exec: None, vt_ns: Some(vt), elapsed_ms: elapsed_ms(),
    }).unwrap();
    assert!(stable);
    vt += 1;

    // 6. Post-pin CAS chunk tamper detection.
    let mut originals = Vec::new();
    for entry in std::fs::read_dir(oracle_dir.join("chunks")).expect("read chunks").flatten() {
        let p = entry.path();
        if p.is_file() {
            let mut data = std::fs::read(&p).unwrap();
            originals.push((p.clone(), data.clone()));
            if let Some(b) = data.first_mut() {
                *b ^= 0xFF;
            }
            std::fs::write(&p, data).unwrap();
        }
    }
    let tamper_caught = !originals.is_empty()
        && matches!(store.verify_all_active(), Err(OracleError::TamperedPayload { .. }))
        && matches!(ka.render_verified_delivery_markdown(receipts),
            Err(fpline_coupon::CouponError::Oracle(OracleError::TamperedPayload { .. })));
    // Preserve usable evidence for the independent read-only verification below.
    for (path, bytes) in originals {
        std::fs::write(path, bytes).expect("restore original scratch capture");
    }
    drop(store);
    log.push_step(StepInput {
        ts: ts.clone(), gate: None, stage: None, step: "oracle.tamper_rejected".into(),
        seed: Seed::None, inputs: BTreeMap::new(),
        expected: Some((TypedValue::Bool(true), "spec:BD-041".into())),
        observed: Some(TypedValue::Bool(tamper_caught)),
        cmp: "eq".into(), tolerance_id: None,
        verdict: if tamper_caught { "PASS" } else { "FAIL" }.into(),
        decision: if tamper_caught { "refused" } else { "accepted" }.into(),
        reason: (!tamper_caught).then(|| "tampered_oracle_not_caught".into()),
        refusal: None, fault: None, exec: None, vt_ns: Some(vt), elapsed_ms: elapsed_ms(),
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
        refusal: None, fault: None, exec: None, vt_ns: Some(vt), elapsed_ms: elapsed_ms(),
    }).unwrap();

    vt += 1;
    let mut caught = true;
    for (original, edge) in &declarations {
        caught &= manifest_excludes_oracles(original);
        caught &= !manifest_excludes_oracles(&format!("{original}{edge}"));
    }
    log.push_step(StepInput {
        ts: ts.clone(), gate: None, stage: None, step: "closure.leak_planted".into(),
        seed: Seed::Fixture("bd041_production_edges".into()), inputs: BTreeMap::new(),
        expected: Some((TypedValue::Bool(true), "gate_row:GATE-COUP-01".into())),
        observed: Some(TypedValue::Bool(caught)), cmp: "eq".into(), tolerance_id: None,
        verdict: if caught { "PASS" } else { "FAIL" }.into(),
        decision: if caught { "caught" } else { "missed" }.into(),
        reason: (!caught).then(|| "production_leak_missed".into()),
        refusal: None, fault: Some(("production_link".into(), library, 0,
            if caught { "GATE-COUP-01" } else { "missed" }.into())),
        exec: None, vt_ns: Some(vt), elapsed_ms: elapsed_ms(),
    }).unwrap();

    let mut ctx = ValidationContext {
        expected_inputs: BTreeMap::from([("oracles".into(), index_pin)]),
        fault_library: Some(&trial),
        require_fault_steps: BTreeSet::from(["closure.leak_planted".into()]),
        oracle_store: Some(&oracle_dir),
        tolerances: Some(&tol),
        known_fixture_bins: BTreeSet::from(["coupon_ka_runner".into()]),
        ..ValidationContext::default()
    };
    let (bytes, rcpt) = log
        .finish(&ts, Some(&started.elapsed().as_millis().to_string()), None, "tests/e2e/coupon_ka_runner", &mut log_cas, &ctx)
        .expect("finish BD-041 log");
    let restored = rcpt.restore_verified(&log_cas, &ctx).expect("verify complete KA citation");
    assert_eq!(restored, bytes);
    let rep = validate_log_bytes(&restored, &mut ctx);
    let (rc, validation) = fpline_coupon::testlog::cli_dispatch(
        &["validate".into(), rcpt.log_digest.clone()], Some(&log_cas), &BTreeMap::new(), &ctx,
    );
    assert_eq!(rc, 0, "{validation}");
    assert_eq!(validation, rep.to_ndjson_line());
    let end_verdict = if rcpt.crash_pack.is_some() { "FAIL" } else { "PASS" };
    std::fs::write(&log_path, &bytes).expect("write BD-041 log");
    println!(
        "FPLINE_BD041_SUMMARY:{{\"lane\":\"{}\",\"verified_oracles\":{},\"scanned_prod_crates\":{},\"rust_validator_ok\":{},\"log_digest\":\"{}\",\"raw_log_digest\":\"{}\",\"trace_digest\":\"{}\",\"verdict\":\"{}\"}}",
        lane, verified_count, scanned_crates, rep.valid, rcpt.log_digest, rcpt.raw_log_digest, rcpt.trace_digest, end_verdict
    );
    let _ = std::fs::remove_dir_all(&work);
}

#[test]
fn capture_citations_require_the_exact_version_payload_and_quantity() {
    use fpline_coupon::testlog::{RuleId, TestlogError, cli_dispatch};
    let work = fresh_scratch("pinned-citations");
    let root = work.join("oracles");
    let mut store = OracleStore::open(&root, DEFAULT_FIXTURE_BUDGET_BYTES).unwrap();
    let pin = |record: OracleCaptureRecord| {
        format!("blake3:{}", fpline_core::Digest::from_bytes(record.record_digest()).to_hex())
    };
    let first = pin(store.pin_oracle(
        capture("OR-MASS", 1, false, "manufactured:mass-v1", None), b"before", b"100",
    ).unwrap());
    let second = pin(store.pin_oracle(
        capture("OR-MASS", 2, false, "manufactured:mass-v2", None), b"after", b"200",
    ).unwrap());
    let index = b3(&std::fs::read(root.join("oracles.fpln")).unwrap());
    drop(store);
    let mut tol = ToleranceTable::default();
    tol.register(KaToleranceRow {
        ka_id: "KA-MASS".into(), qoi: "mass".into(), max_abs_error_mantissa: 0,
        scale: 2, source_rule: "exact".into(),
    }).unwrap();
    let ctx = ValidationContext {
        tolerances: Some(&tol), oracle_store: Some(&root),
        expected_inputs: BTreeMap::from([("oracles".into(), index.clone())]),
        ..ValidationContext::default()
    };
    let mut cas = CasStore::open(work.join("logs")).unwrap();
    let ts = "2026-12-08T12:00:00.000Z";
    let quantity = |v: &str, scale| TypedValue::Exact {
        v: v.into(), scale, kind: "mass".into(), basis: "KA-MASS".into(),
    };
    let write = |cas: &mut CasStore, source: &str, record: &str, value: TypedValue| {
        let mut log = TestLog::start(
            ts, "BD-041.20261208T120000Z.a1b2c3d4", "BD-041",
            BTreeMap::from([
                ("commit".into(), b3(b"commit")), ("registry".into(), b3(b"registry")),
                ("stack_lock".into(), b3(b"stack")), ("fixtures".into(), b3(b"fixtures")),
                ("oracles".into(), index.clone()),
            ]),
            "local-worker", "x86_64-linux", "m0", &b3(b"harness"),
            &RunnerManifest { operator: "owner".into(), model_family: "codex".into(), odr: "unknown".into() },
            None,
        ).unwrap();
        log.push_step(StepInput {
            ts: ts.into(), gate: None, stage: None, step: "ka.mass".into(), seed: Seed::None,
            inputs: BTreeMap::from([("oracle_record".into(), record.into())]),
            expected: Some((value.clone(), source.into())), observed: Some(value),
            cmp: "eq".into(), tolerance_id: None, verdict: "PASS".into(), decision: "measured".into(),
            reason: None, refusal: None, fault: None, exec: None, vt_ns: None, elapsed_ms: "0".into(),
        }).unwrap();
        log.finish(ts, Some("1"), None, "testlog replay", cas, &ctx)
    };
    let (bytes, receipt) = write(&mut cas, "oracle:OR-MASS@1", &first, quantity("100", 2)).unwrap();
    assert_eq!(receipt.restore_verified(&cas, &ctx).unwrap(), bytes);
    write(&mut cas, "oracle:OR-MASS", &second, quantity("200", 2)).unwrap();
    write(&mut cas, "oracle:OR-MASS@2", &second, TypedValue::Digest(second.clone())).unwrap();
    for (src, record, value) in [
        ("oracle:OR-MASS", &first, quantity("100", 2)),
        ("oracle:OR-MASS@1", &second, quantity("200", 2)),
        ("oracle:OR-MASS@3", &second, quantity("200", 2)),
        ("oracle:OR-MASS@01", &first, quantity("100", 2)),
        ("oracle:OR-MASS@0", &first, quantity("100", 2)),
        ("oracle:OR-MASS@1", &first, quantity("200", 2)),
        ("oracle:OR-MASS@1", &first, quantity("100", 1)),
        ("oracle:OR-MASS@1", &first, TypedValue::Digest(second.clone())),
        ("oracle:OR-MASS@1", &index, quantity("100", 2)),
        ("spec:BD-041", &first, quantity("100", 2)),
    ] {
        let err = write(&mut cas, src, record, value).unwrap_err();
        assert!(matches!(err, TestlogError::ValidationFailed(ref report)
            if report.failures.len() == 1 && report.failures[0].seq == 1
                && report.failures[0].rule == RuleId::V19 && report.failures[0].key == "expected.src"),
            "{src}: {err:?}");
    }

    let args = ["validate".into(), receipt.log_digest.clone()];
    let verify = |context: &ValidationContext<'_>| cli_dispatch(&args, Some(&cas), &BTreeMap::new(), context);
    let missing = work.join("absent");
    for store in [None, Some(missing.as_path())] {
        let (status, msg) = verify(&ValidationContext {
            oracle_store: store, tolerances: Some(&tol), ..ValidationContext::default()
        });
        assert_eq!(status, 8);
        assert!(msg.contains("V-19") && !msg.contains(work.to_string_lossy().as_ref()));
        assert!(!missing.exists());
    }
    let mut update = OracleStore::open(&root, DEFAULT_FIXTURE_BUDGET_BYTES).unwrap();
    assert_eq!(verify(&ctx).0, 8, "writer holds the exclusive lock");
    update.pin_oracle(capture("OR-MASS", 3, false, "manufactured:mass-v3", None), b"later", b"300").unwrap();
    drop(update);
    let (status, msg) = verify(&ctx);
    assert_eq!(status, 8);
    assert!(msg.contains("oracle index does not match"), "{msg}");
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
