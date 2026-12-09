#![cfg(feature = "testlog")]
#![forbid(unsafe_code)]

//! E2E Cargo wrapper and compiled probe for `tests/fault/m0/live_dependency.sh` (`BD-106`,
//! `GATE-COUP-02/M0/live-dependency`).
//!
//! Exercises `fpline_coupon::live_dependency` (`LiveDependencyEvaluator`, `compute_croot`,
//! P-20 three-digest separation), 4 planted defective-candidate controls (hard-coded literal,
//! over-broad leak, no-op perturbation, wrong refusal), and — when built with `m0-ratebase` —
//! real `fpline_regscreen::keystone::compare_volumes` live-dependency edges. Writes a
//! `FMT-TESTLOG-1` NDJSON log backed by `CasStore` and cross-validated by both the Rust
//! validator and `tests/e2e/testlog_v1.py`.

use fpline_core::Digest;
use fpline_core::hash::hash;
use fpline_coupon::live_dependency::{
    ArtifactDependencyManifest, CandidateSnapshot, ClaimScopedRootInput, EdgeRole, EdgeVerdict,
    ExpectedPerturbationEffect, GATE_COUP_02_STAGE, LiveDependencyEvaluator, RegisteredEdge,
    compute_croot,
};
use fpline_coupon::mutation::{ControlId, FaultLibrary, MutationKind};
use fpline_coupon::testlog::{
    RunnerManifest, Seed, StepInput, TestLog, TypedValue, ValidationContext, hash_binary_file,
    validate_log_bytes,
};
use fpline_object::CasStore;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;

fn b3(bytes: &[u8]) -> String {
    format!("blake3:{}", hash(bytes).to_hex())
}

struct Bd106FaultLib {
    digest: Digest,
    ctrls: BTreeMap<&'static str, Vec<ControlId>>,
}

impl Bd106FaultLib {
    fn new() -> Self {
        let mut ctrls = BTreeMap::new();
        for (cls, ctrl) in [
            ("hardcoded_literal", "live_dep_missed_dependency"),
            ("overbroad_leak", "live_dep_unexpected_leak"),
            ("noop_perturbation", "live_dep_raw_unchanged_guard"),
            ("wrong_refusal", "live_dep_wrong_refusal_code"),
        ] {
            ctrls.insert(cls, vec![ControlId(ctrl.to_owned())]);
        }
        Self {
            digest: hash(b"bd106.live_dependency_fault_library.v1"),
            ctrls,
        }
    }
}

impl FaultLibrary for Bd106FaultLib {
    fn library_digest(&self) -> Digest {
        self.digest
    }
    fn has_class(&self, class_id: &str) -> bool {
        self.ctrls.contains_key(class_id)
    }
    fn controls(&self, class_id: &str) -> &[ControlId] {
        self.ctrls.get(class_id).map_or(&[], Vec::as_slice)
    }
    fn trials(&self, class_id: &str) -> u32 {
        u32::from(self.ctrls.contains_key(class_id))
    }
    fn kind(&self, class_id: &str) -> Option<MutationKind> {
        self.ctrls.contains_key(class_id).then_some(MutationKind::Deterministic)
    }
}

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("repo root")
        .to_path_buf()
}

fn ka_rb_01_croot(val: &str, cohort: [u8; 32], evidence: Vec<(String, String)>) -> [u8; 32] {
    compute_croot(&ClaimScopedRootInput {
        claim_id: "KA-RB-01/nopr".into(),
        value_fmt_qty: val.into(),
        unit: "pp".into(),
        disposition_or_refusal: "PASS".into(),
        recipe_id_version: "kahn@1".into(),
        selection_rule_id_version: "type7-10-90@1".into(),
        cohort_membership_digest: cohort,
        tolerance_id: "KA-RB-01".into(),
        ordered_value_bearing_evidence: evidence,
    })
}

fn runner_manifest() -> RunnerManifest {
    RunnerManifest {
        operator: "owner".into(),
        model_family: "gemini".into(),
        odr: "odr_open_001_b_20261202_01".into(),
    }
}

#[test]
#[ignore = "probe invoked by tests/fault/m0/live_dependency.sh"]
fn bd106_probe_live_dependency() {
    let log_path = PathBuf::from(std::env::var("FPLINE_BD106_LOG_PATH").expect("LOG_PATH"));
    let run_id = std::env::var("FPLINE_BD106_RUN_ID").expect("RUN_ID");
    let ts = std::env::var("FPLINE_BD106_TS").expect("TS");
    let scratch = log_path
        .parent()
        .expect("log parent")
        .join(format!(".bd106_cas_{}", std::process::id()));
    struct DirGuard(PathBuf);
    impl Drop for DirGuard {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    let _scratch_guard = DirGuard(scratch.clone());
    let mut cas = CasStore::open(&scratch).expect("open CasStore");
    let lib = Bd106FaultLib::new();
    let lib_dig = format!("blake3:{}", lib.library_digest().to_hex());

    let self_exe = std::env::current_exe().expect("current_exe");
    let self_dig = hash_binary_file(&self_exe).expect("hash probe binary");
    let manifest = ArtifactDependencyManifest {
        artifact_id: "KA-RB-01/nopr".into(),
        recipe_id_version: "kahn@1".into(),
        selection_rule_id_version: "type7-10-90@1".into(),
        tolerance_id: "KA-RB-01".into(),
        edges: vec![
            RegisteredEdge {
                edge_id: "e.cos_end".into(),
                role: EdgeRole::ValueBearing,
                expected: ExpectedPerturbationEffect::ValueAndCrootMove,
                description: "Perturbing retained filer COS_end moves value and croot".into(),
            },
            RegisteredEdge {
                edge_id: "e.taps_excluded".into(),
                role: EdgeRole::Selection,
                expected: ExpectedPerturbationEffect::UnaffectedExcludedRow,
                description: "Perturbing excluded TAPS row leaves value, cohort, and croot identical".into(),
            },
            RegisteredEdge {
                edge_id: "e.locator_provenance".into(),
                role: EdgeRole::Provenance,
                expected: ExpectedPerturbationEffect::ProvenanceOnlyUnchanged,
                description: "Changing source locator moves raw and provenance digests only".into(),
            },
            RegisteredEdge {
                edge_id: "e.missing_row_refusal".into(),
                role: EdgeRole::Selection,
                expected: ExpectedPerturbationEffect::RefusesCode(270),
                description: "Withholding required row refuses FPLINE-REF-270".into(),
            },
        ],
    };

    let manifest_bytes = format!(
        "stage={GATE_COUP_02_STAGE};artifact={};edges=4;keystone={}\n",
        manifest.artifact_id,
        cfg!(feature = "m0-ratebase")
    );
    let (manifest_cas, _) = cas.put_bytes(manifest_bytes.as_bytes()).expect("put manifest CAS");
    let manifest_dig = format!("blake3:{}", manifest_cas.root.to_hex());

    let start_inputs = BTreeMap::from([
        ("bin:live_dependency_probe".into(), self_dig),
        ("commit".into(), b3(b"bd106.live_dependency.commit")),
        ("fixtures".into(), manifest_dig.clone()),
        ("mutation_library".into(), lib_dig.clone()),
        ("registry".into(), b3(include_bytes!("../../../registries/gates.toml"))),
        ("stack_lock".into(), b3(include_bytes!("../../../franken-stack.lock"))),
    ]);
    let lane = format!("{}-{}", std::env::consts::ARCH, std::env::consts::OS);
    let mut log = TestLog::start(
        &ts,
        &run_id,
        "BD-106",
        start_inputs,
        "local-worker",
        &lane,
        "m0",
        &b3(include_bytes!("../schema/testlog-1.json")),
        &runner_manifest(),
        Some(0),
    )
    .expect("start BD-106 TestLog");

    let mut eval = LiveDependencyEvaluator::new("commit-bd106", "anc_bd106_0001").unwrap();
    eval.register_manifest(manifest.clone()).unwrap();
    #[cfg(feature = "m0-ratebase")]
    eval.register_manifest(ArtifactDependencyManifest {
        artifact_id: "KA-RB-03".into(),
        recipe_id_version: "keystone-haskett@1".into(),
        selection_rule_id_version: "24-product-months@1".into(),
        tolerance_id: "KA-RB-03".into(),
        edges: vec![
            RegisteredEdge {
                edge_id: "cer.jan_heavy".into(),
                role: EdgeRole::ValueBearing,
                expected: ExpectedPerturbationEffect::ValueAndCrootMove,
                description: "Perturbing Jan heavy CER flow moves cer_barrels and croot".into(),
            },
            RegisteredEdge {
                edge_id: "cer.locator_only".into(),
                role: EdgeRole::Provenance,
                expected: ExpectedPerturbationEffect::ProvenanceOnlyUnchanged,
                description: "Relocating pin locator moves raw and provenance digests only".into(),
            },
        ],
    })
    .unwrap();

    let cohort0 = *hash(b"cohort-196").as_bytes();
    let croot0 = ka_rb_01_croot("-1.423294048624", cohort0, vec![("C001:end_cost".into(), "1000".into())]);
    let base = CandidateSnapshot {
        artifact_id: "KA-RB-01/nopr".into(),
        cut_anchor: "anc_bd106_0001".into(),
        raw_fixture_digest: *hash(b"raw-base").as_bytes(),
        full_world_root: *hash(b"world-base").as_bytes(),
        croot: croot0,
        cohort_membership_digest: cohort0,
        provenance_digest: *hash(b"prov-base").as_bytes(),
        diagnostic_digest: *hash(b"diag-base").as_bytes(),
        value_repr: "-1.423294048624".into(),
        refusal_code: None,
    };
    let cases = [
        (
            "edge.ka_rb_01.cos_end",
            "e.cos_end",
            CandidateSnapshot {
                raw_fixture_digest: *hash(b"raw-pert-cos").as_bytes(),
                full_world_root: *hash(b"world-pert-cos").as_bytes(),
                croot: ka_rb_01_croot("-1.400000000000", cohort0, vec![("C001:end_cost".into(), "1500".into())]),
                value_repr: "-1.400000000000".into(),
                ..base.clone()
            },
            true,
        ),
        (
            "edge.ka_rb_01.taps_excluded",
            "e.taps_excluded",
            CandidateSnapshot {
                raw_fixture_digest: *hash(b"raw-pert-taps").as_bytes(),
                full_world_root: *hash(b"world-pert-taps").as_bytes(),
                ..base.clone()
            },
            false,
        ),
        (
            "edge.ka_rb_01.locator_provenance",
            "e.locator_provenance",
            CandidateSnapshot {
                raw_fixture_digest: *hash(b"raw-pert-prov").as_bytes(),
                full_world_root: *hash(b"world-pert-prov").as_bytes(),
                provenance_digest: *hash(b"prov-alt").as_bytes(),
                ..base.clone()
            },
            false,
        ),
        (
            "edge.ka_rb_01.missing_row_refusal",
            "e.missing_row_refusal",
            CandidateSnapshot {
                raw_fixture_digest: *hash(b"raw-withheld").as_bytes(),
                refusal_code: Some(270),
                ..base.clone()
            },
            false,
        ),
    ];

    let mut vt = 1u64;
    for (step_name, edge_id, pert, expect_croot_change) in cases {
        let res = eval.evaluate_edge("KA-RB-01/nopr", edge_id, &base, &pert).unwrap();
        let ok = res.verdict.is_covered() && res.raw_changed && res.croot_changed == expect_croot_change;
        log.push_step(StepInput {
            ts: ts.clone(),
            gate: Some("GATE-COUP-02".into()),
            stage: Some(GATE_COUP_02_STAGE.into()),
            step: step_name.into(),
            seed: Seed::Fixture(manifest_dig.clone()),
            inputs: BTreeMap::new(),
            expected: Some((TypedValue::Str("covered".into()), "spec:BD-106".into())),
            observed: Some(TypedValue::Str(res.verdict.tag().into())),
            cmp: "eq".into(),
            tolerance_id: None,
            verdict: if ok { "PASS" } else { "FAIL" }.into(),
            decision: "measured".into(),
            reason: (!ok).then(|| format!("unexpected edge verdict {:?}", res.verdict)),
            refusal: None,
            fault: None,
            exec: None,
            vt_ns: Some(vt),
            elapsed_ms: "0.1".into(),
        })
        .unwrap();
        vt += 1;
    }

    let keystone_real_edges = cfg!(feature = "m0-ratebase");
    #[cfg(feature = "m0-ratebase")]
    {
        use fpline_regscreen::keystone::{
            BorderDirection, CerFlow, FlowUnit, HASKETT, Product, compare_volumes,
        };
        use fpline_regscreen::multiplier::{SourcePin, SourcePinSpec};
        use fpline_time::{AvailabilityTime, Instant, Month, SupportedTime};
        use fpline_units::{Rational, RuntimeId, WorldId};

        let at = Instant::from_unix_seconds(1_735_689_600);
        let mk_pin = |loc: &str| {
            SourcePin::from_supplied(SourcePinSpec {
                world: WorldId::parse("shp.keystone").unwrap(),
                receipt: RuntimeId::parse("rcpt_ld_ks").unwrap(),
                receipt_digest: hash(loc.as_bytes()),
                source_sha256: [0x33; 32],
                locator: loc.into(),
                vintage: "v1".into(),
                publication_time: SupportedTime::at(at),
                available_to_decider: AvailabilityTime::at(at),
                sequence: 1,
            })
            .unwrap()
        };
        let mk_rows = |pin: &SourcePin, heavy_jan: &str| -> Vec<CerFlow> {
            let mut rows = Vec::new();
            for month in 1u8..=12 {
                for product in [Product::Heavy, Product::Light] {
                    rows.push(CerFlow {
                        source: pin.fingerprint(),
                        record: rows.len() as u64 + 1,
                        period: Month::new(2024, month).unwrap(),
                        product,
                        company: "Synthetic Keystone".into(),
                        point: HASKETT.into(),
                        trade_type: "Export".into(),
                        direction: BorderDirection::IntoUnitedStates,
                        unit: FlowUnit::ThousandCubicMetresPerDay,
                        daily_token: if product == Product::Heavy && month == 1 {
                            heavy_jan.into()
                        } else if product == Product::Heavy {
                            "80.0".into()
                        } else {
                            "10.0".into()
                        },
                    });
                }
            }
            rows
        };
        let ks_snap = |pin: &SourcePin, rows: &[CerFlow]| -> CandidateSnapshot {
            let mut raw_h = fpline_core::hash::Hasher::new();
            raw_h.update(pin.fingerprint().as_bytes());
            for row in rows {
                raw_h.update(row.source.as_bytes());
                raw_h.update(&row.record.to_le_bytes());
                raw_h.update(row.company.as_bytes());
                raw_h.update(row.point.as_bytes());
                raw_h.update(row.daily_token.as_bytes());
                raw_h.update(&[0xff]);
            }
            let raw_dig = *raw_h.finalize().as_bytes();
            let cohort = *hash(format!("2024:{}", rows.len()).as_bytes()).as_bytes();
            let vol = compare_volumes(2024, "Synthetic Keystone", pin, rows, Rational::from_integer(200_000_000)).unwrap();
            let val_str = format!("{}/{}", vol.cer_barrels.numerator(), vol.cer_barrels.denominator());
            let croot = compute_croot(&ClaimScopedRootInput {
                claim_id: "KA-RB-03".into(),
                value_fmt_qty: val_str.clone(),
                unit: "bbl".into(),
                disposition_or_refusal: format!("within_1pct={}", vol.within_one_percent),
                recipe_id_version: "keystone-haskett@1".into(),
                selection_rule_id_version: "24-product-months@1".into(),
                cohort_membership_digest: cohort,
                tolerance_id: "KA-RB-03".into(),
                ordered_value_bearing_evidence: vec![(
                    "cer_m3".into(),
                    format!("{}/{}", vol.cubic_metres.numerator(), vol.cubic_metres.denominator()),
                )],
            });
            CandidateSnapshot {
                artifact_id: "KA-RB-03".into(),
                cut_anchor: "anc_bd106_0001".into(),
                raw_fixture_digest: raw_dig,
                full_world_root: raw_dig,
                croot,
                cohort_membership_digest: cohort,
                provenance_digest: *pin.fingerprint().as_bytes(),
                diagnostic_digest: *hash(format!("{:?}", vol.signed_relative_residual).as_bytes()).as_bytes(),
                value_repr: val_str,
                refusal_code: None,
            }
        };
        let pin1 = mk_pin("cer://2024/haskett/v1");
        let pin2 = mk_pin("cer://2024/haskett/v1-mirror");
        let s_base = ks_snap(&pin1, &mk_rows(&pin1, "80.0"));
        let s_val = ks_snap(&pin1, &mk_rows(&pin1, "95.0"));
        let s_loc = ks_snap(&pin2, &mk_rows(&pin2, "80.0"));
        for (step_name, edge_id, pert, expect_croot) in [
            ("edge.ka_rb_03.cer_jan_heavy", "cer.jan_heavy", s_val, true),
            ("edge.ka_rb_03.locator_only", "cer.locator_only", s_loc, false),
        ] {
            let r = eval.evaluate_edge("KA-RB-03", edge_id, &s_base, &pert).unwrap();
            let ok = r.verdict.is_covered() && r.croot_changed == expect_croot;
            log.push_step(StepInput {
                ts: ts.clone(),
                gate: Some("GATE-COUP-02".into()),
                stage: Some(GATE_COUP_02_STAGE.into()),
                step: step_name.into(),
                seed: Seed::Fixture(manifest_dig.clone()),
                inputs: BTreeMap::new(),
                expected: Some((TypedValue::Str("covered".into()), "spec:BD-106".into())),
                observed: Some(TypedValue::Str(r.verdict.tag().into())),
                cmp: "eq".into(),
                tolerance_id: None,
                verdict: if ok { "PASS" } else { "FAIL" }.into(),
                decision: "measured".into(),
                reason: (!ok).then(|| format!("unexpected keystone verdict {:?}", r.verdict)),
                refusal: None,
                fault: None,
                exec: None,
                vt_ns: Some(vt),
                elapsed_ms: "0.2".into(),
            })
            .unwrap();
            vt += 1;
        }
    }

    let receipt = eval.finalize().unwrap();
    let child = receipt.to_gate_child_receipt();
    let rec_ok = receipt.passed && child.passed && receipt.covered_edges == receipt.total_edges;
    let rec_hex = receipt.receipt_digest.iter().map(|b| format!("{b:02x}")).collect::<String>();
    log.push_step(StepInput {
        ts: ts.clone(),
        gate: Some("GATE-COUP-02".into()),
        stage: Some(GATE_COUP_02_STAGE.into()),
        step: "census.finalize".into(),
        seed: Seed::None,
        inputs: BTreeMap::new(),
        expected: Some((TypedValue::Bool(true), "spec:BD-106".into())),
        observed: Some(TypedValue::Bool(rec_ok)),
        cmp: "eq".into(),
        tolerance_id: None,
        verdict: if rec_ok { "PASS" } else { "FAIL" }.into(),
        decision: "measured".into(),
        reason: (!rec_ok).then(|| "live dependency census failed".into()),
        refusal: None,
        fault: None,
        exec: None,
        vt_ns: Some(vt),
        elapsed_ms: "0.1".into(),
    })
    .unwrap();
    vt += 1;

    // Planted defective candidate controls.
    let mut bad_eval = LiveDependencyEvaluator::new("commit-bd106-fault", "anc_bd106_0001").unwrap();
    bad_eval.register_manifest(manifest).unwrap();
    let f_hardcoded = matches!(
        bad_eval
            .evaluate_edge(
                "KA-RB-01/nopr",
                "e.cos_end",
                &base,
                &CandidateSnapshot { raw_fixture_digest: *hash(b"raw-f1").as_bytes(), ..base.clone() },
            )
            .unwrap()
            .verdict,
        EdgeVerdict::MissedDependency(_)
    );
    let f_leak = matches!(
        bad_eval
            .evaluate_edge(
                "KA-RB-01/nopr",
                "e.taps_excluded",
                &base,
                &CandidateSnapshot {
                    raw_fixture_digest: *hash(b"raw-f2").as_bytes(),
                    croot: *hash(b"leaked-croot").as_bytes(),
                    ..base.clone()
                },
            )
            .unwrap()
            .verdict,
        EdgeVerdict::UnexpectedLeak(_)
    );
    let f_noop = matches!(
        bad_eval.evaluate_edge("KA-RB-01/nopr", "e.locator_provenance", &base, &base).unwrap().verdict,
        EdgeVerdict::MissedDependency(_)
    );
    let f_wrong_ref = matches!(
        bad_eval
            .evaluate_edge(
                "KA-RB-01/nopr",
                "e.missing_row_refusal",
                &base,
                &CandidateSnapshot {
                    raw_fixture_digest: *hash(b"raw-f4").as_bytes(),
                    refusal_code: Some(201),
                    ..base.clone()
                },
            )
            .unwrap()
            .verdict,
        EdgeVerdict::WrongRefusal { expected: 270, observed: Some(201) }
    );
    let mut faults_caught = 0u64;
    for (cls, ctrl, caught) in [
        ("hardcoded_literal", "live_dep_missed_dependency", f_hardcoded),
        ("overbroad_leak", "live_dep_unexpected_leak", f_leak),
        ("noop_perturbation", "live_dep_raw_unchanged_guard", f_noop),
        ("wrong_refusal", "live_dep_wrong_refusal_code", f_wrong_ref),
    ] {
        if caught {
            faults_caught += 1;
        }
        log.push_step(StepInput {
            ts: ts.clone(),
            gate: Some("GATE-COUP-02".into()),
            stage: Some(GATE_COUP_02_STAGE.into()),
            step: format!("fault.{cls}"),
            seed: Seed::Fixture(lib_dig.clone()),
            inputs: BTreeMap::new(),
            expected: Some((TypedValue::Str("caught".into()), "spec:BD-106".into())),
            observed: Some(TypedValue::Str(if caught { "caught" } else { "missed" }.into())),
            cmp: "eq".into(),
            tolerance_id: None,
            verdict: if caught { "PASS" } else { "FAIL" }.into(),
            decision: if caught { "caught" } else { "missed" }.into(),
            reason: (!caught).then(|| format!("planted fault {cls} escaped")),
            refusal: None,
            fault: Some((cls.into(), lib_dig.clone(), 0, if caught { ctrl } else { "missed" }.into())),
            exec: None,
            vt_ns: Some(vt),
            elapsed_ms: "0.1".into(),
        })
        .unwrap();
        vt += 1;
    }

    let mut vctx = ValidationContext {
        fault_library: Some(&lib),
        known_fixture_bins: BTreeSet::from(["live_dependency_probe".into()]),
        ..ValidationContext::default()
    };
    let (bytes, rcpt) = log
        .finish(&ts, Some("1"), None, "tests/fault/m0/live_dependency.sh", &mut cas, &vctx)
        .expect("finish BD-106 log");
    let vres = validate_log_bytes(&bytes, &mut vctx);
    let rust_validator_ok = vres.valid;
    assert!(rust_validator_ok, "Rust testlog validator failed: {vres:?}");
    std::fs::write(&log_path, &bytes).expect("write BD-106 temp log");
    let verdict_s = if rcpt.crash_pack.is_none() { "PASS" } else { "FAIL" };

    println!(
        "FPLINE_BD106_SUMMARY:{{\"verdict\":\"{}\",\"rust_validator_ok\":{},\"stage_key\":\"{}\",\"ka_rb_01_mode\":\"synthetic_evaluator_contract\",\"covered_edges\":{},\"total_edges\":{},\"faults_caught\":{},\"keystone_real_edges\":{},\"receipt_digest\":\"blake3:{}\",\"raw_log_digest\":\"{}\",\"trace_digest\":\"{}\"}}",
        verdict_s,
        rust_validator_ok,
        receipt.stage_key,
        receipt.covered_edges,
        receipt.total_edges,
        faults_caught,
        keystone_real_edges,
        rec_hex,
        rcpt.raw_log_digest,
        rcpt.trace_digest,
    );
}

#[test]
fn e2e_bd_106_live_dependency_script() {
    let root = repo_root();
    let script = root.join("tests/fault/m0/live_dependency.sh");
    let out_log = std::env::temp_dir().join(format!("fpline_bd106_{}.ndjson", std::process::id()));
    let self_exe = std::env::current_exe().expect("current_exe");
    let output = Command::new("bash")
        .arg(&script)
        .arg(&out_log)
        .env("FPLINE_BD106_PROBE_BIN", &self_exe)
        .output()
        .expect("run live_dependency.sh");
    assert!(
        output.status.success(),
        "live_dependency.sh failed ({:?}):\nstdout={}\nstderr={}",
        output.status.code(),
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    if cfg!(feature = "m0-ratebase") {
        assert!(stdout.contains("\"keystone_real_edges\":true"), "expected keystone_real_edges=true: {stdout}");
    }
    assert!(out_log.is_file(), "expected BD-106 testlog output file");
    let _ = std::fs::remove_file(&out_log);
}
