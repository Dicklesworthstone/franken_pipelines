#![cfg(feature = "testlog")]
#![forbid(unsafe_code)]

//! E2E Cargo wrappers & compiled probe for `tests/e2e/harness_sample` and
//! `tests/e2e/harness_protocol` (`BD-042`, D-32 zero-undeclared-binary convention).

use fpline_core::hash::hash;
use fpline_coupon::mutation::{ControlId, FaultLibrary, MutationKind};
use fpline_coupon::testlog::{
    RuleId, RunnerManifest, Seed, StepInput, TestLog, TypedValue, ValidationContext,
    TestlogError, append_validated_log, cli_dispatch, first_divergence, hash_binary_file, run_binary, trace_digest_bytes,
    validate_log_bytes,
};
use fpline_envelope::{Envelope, Mode, Refusal};
use fpline_lab::{
    CaseIdentity, ChaosProfile, FaultRecipe, LabSuiteKind, REF_PROTOCOL_ID, RunOptions,
    run_reference_protocol,
};
use fpline_object::CasStore;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;

struct FixtureFaultLib {
    digest: fpline_core::Digest,
    torn_ctrls: Vec<ControlId>,
    cas_ctrls: Vec<ControlId>,
}

impl FixtureFaultLib {
    fn new() -> Self {
        Self {
            digest: fpline_core::Digest::parse_hex(
                "e8f9438c7c46d8dcf437f369450d7f6e80d26d61add358c4437264c4c729e8eb",
            )
            .expect("valid fault library digest"),
            torn_ctrls: vec![ControlId("CTRL-TORN-01".to_owned())],
            cas_ctrls: vec![ControlId("CTRL-CAS-01".to_owned())],
        }
    }
}

impl FaultLibrary for FixtureFaultLib {
    fn library_digest(&self) -> fpline_core::Digest {
        self.digest
    }
    fn has_class(&self, class_id: &str) -> bool {
        matches!(class_id, "torn_segment" | "lost_cas_chunk")
    }
    fn controls(&self, class_id: &str) -> &[ControlId] {
        match class_id {
            "torn_segment" => &self.torn_ctrls,
            "lost_cas_chunk" => &self.cas_ctrls,
            _ => &[],
        }
    }
    fn trials(&self, _class_id: &str) -> u32 {
        4
    }
    fn kind(&self, _class_id: &str) -> Option<MutationKind> {
        Some(MutationKind::Deterministic)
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
    let dir = base.join(format!("fpline-bd042-{label}-{}-{nanos}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("create scratch dir");
    dir
}

fn make_ctx<'a>(flib: &'a FixtureFaultLib) -> ValidationContext<'a> {
    ValidationContext {
        extra_tolerance_ids: BTreeSet::from(["TOL-TEST-01".to_owned()]),
        fault_library: Some(flib),
        canaries: BTreeSet::from(["CANARY_RESTRICTED_BD042_TOKEN".to_owned()]),
        ungated_not_run_reasons: BTreeSet::from(["scheduled-window-closed".to_owned()]),
        known_fixture_bins: BTreeSet::from(["testlog-fixture-bin".to_owned()]),
        ..ValidationContext::default()
    }
}

fn b3(data: &[u8]) -> String {
    format!("blake3:{}", hash(data).to_hex())
}

fn sh_single_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

fn runner_field(key: &str) -> String {
    let value = std::env::var(key).unwrap_or_default();
    let field = match value.trim() {
        "" => "unknown",
        v => v,
    };
    if std::env::var("FPLINE_REQUIRE_RUNNER_IDENTITY").as_deref() == Ok("1") {
        assert_ne!(field, "unknown", "runner identity required, missing {key}");
    }
    field.to_owned()
}

fn discover_xtask_bin() -> Option<PathBuf> {
    if let Ok(p) = std::env::var("FPLINE_XTASK_BIN").or_else(|_| std::env::var("XTASK_BIN"))
        && !p.is_empty()
    {
        let pb = PathBuf::from(p);
        if pb.is_file() {
            return Some(pb);
        }
    }
    let bin_name = format!("xtask{}", std::env::consts::EXE_SUFFIX);
    let self_exe = std::env::current_exe().ok()?;
    for anc in self_exe.ancestors().skip(1).take(6) {
        let cand = anc.join(&bin_name);
        if cand.is_file() {
            return Some(cand);
        }
    }
    None
}

/// Normalize JSON whitespace and order here. V-20 separately enforces the
/// raw wire bytes, which a JSON Schema cannot observe.
fn structural_results(root: &Path) -> String {
    use fpline_formats::testlog::{Record, Value, parse_source_json};
    let corpus = root.join("data/fixtures/testlog");
    let mut results = BTreeMap::new();
    for group in ["early", "invalid", "protocol", "valid"] {
        for entry in std::fs::read_dir(corpus.join(group)).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().and_then(|s| s.to_str()) != Some("ndjson") {
                continue;
            }
            let name = format!("{group}/{}", path.file_name().unwrap().to_str().unwrap());
            let bytes = std::fs::read(path).unwrap();
            let lines = bytes.strip_suffix(b"\n").expect("fixture must end in LF");
            let shapes = lines.split(|b| *b == b'\n')
                .map(|line| Value::Bool(parse_source_json(line).and_then(Record::from_value).is_ok()))
                .collect();
            results.insert(name, Value::Array(shapes));
        }
    }
    let mut out = String::new();
    fpline_coupon::testlog::write_value_json(&mut out, &Value::Object(results.into_iter().collect()));
    out
}

#[test]
#[ignore = "probe invoked by tests/e2e/harness_sample and harness_protocol"]
fn bd042_probe_harness_e2e() {
    let mode = std::env::var("FPLINE_BD042_MODE").expect("FPLINE_BD042_MODE");
    let log_path = PathBuf::from(std::env::var("FPLINE_BD042_LOG_PATH").expect("FPLINE_BD042_LOG_PATH"));
    let run_id = std::env::var("FPLINE_BD042_RUN_ID").expect("FPLINE_BD042_RUN_ID");
    let ts = std::env::var("FPLINE_BD042_TS").expect("FPLINE_BD042_TS");
    let root = repo_root();
    let work = fresh_scratch(&mode);
    let mut cas = CasStore::open(work.join("cas")).expect("open CAS");
    let flib = FixtureFaultLib::new();
    let ctx = make_ctx(&flib);
    let runner = RunnerManifest {
        operator: runner_field("FPLINE_RUNNER_OPERATOR"),
        model_family: runner_field("FPLINE_RUNNER_MODEL_FAMILY"),
        odr: runner_field("FPLINE_RUNNER_ODR"),
    };
    let os = match std::env::consts::OS { "macos" => "darwin", other => other };
    let lane = format!("{}-{os}", std::env::consts::ARCH);
    let host = std::env::var("HOSTNAME").unwrap_or_else(|_| lane.clone());
    let harness = b3(concat!(
        include_str!("../src/testlog/mod.rs"),
        include_str!("../src/testlog/validator.rs"),
        include_str!("../src/testlog/schema.rs"),
        include_str!("../schema/testlog-1.json"),
        include_str!("e2e_bd_042.rs"),
    ).as_bytes());
    // An RCH worker can have a source snapshot without the caller's .git.
    let revision = option_env!("RCH_BUILD_SOURCE").filter(|s| !s.is_empty()).map(str::to_owned)
        .or_else(|| {
            let head = Command::new("git").current_dir(&root).args(["rev-parse", "HEAD"]).output().ok()?;
            let id = std::str::from_utf8(&head.stdout).ok()?.trim();
            (head.status.success() && matches!(id.len(), 40 | 64) && id.bytes().all(|b| b.is_ascii_hexdigit()))
                .then(|| id.to_owned())
        });
    let mut base_inputs = BTreeMap::from([
        ("fixtures".into(), b3(include_bytes!("../../../data/fixtures/testlog/capture_records.json"))),
        ("gates".into(), b3(include_bytes!("../../../registries/gates.toml"))),
        ("registry".into(), b3(include_bytes!("../../../registries/refusals.toml"))),
        ("stack_lock".into(), b3(include_bytes!("../../../franken-stack.lock"))),
        ("tolerances".into(), b3(include_bytes!("../../../registries/tolerances.toml"))),
    ]);
    let commit = revision.map_or_else(
        || hash_binary_file(&std::env::current_exe().unwrap()).expect("pin probe snapshot"),
        |id| b3(id.as_bytes()),
    );
    base_inputs.insert("commit".into(), commit);

    if mode == "sample" {
        let xtask_opt = std::env::var("FPLINE_BD042_XTASK_BIN").ok().filter(|s| !s.is_empty());
        // Build a pure zero-banner executable helper emitting real Rust-encoded FMT-ENV-1 bytes
        // (avoids Cargo libtest's `running 1 test` stdout prefix when classifying exec output).
        let rf = Refusal::new(221, "VintageUnspecified", "missing vintage", vec![], vec![]).unwrap();
        let env_line = Envelope::from_outcome("filing.show", None, Mode::Shadow, Err(rf))
            .unwrap()
            .encode_line()
            .unwrap();
        let fixture_bin = work.join("testlog-fixture-bin.sh");
        // Bind the exact envelope bytes into the helper digest, independent
        // of the random scratch directory and any mutable sidecar file.
        let payload_q = sh_single_quote(std::str::from_utf8(&env_line).unwrap());
        let script_body = format!(
            "#!/bin/sh\nif [ \"${{FPLINE_FIXTURE_MODE:-}}\" = \"refusal_221\" ]; then\n  printf '%s' {payload_q}\n  exit 3\nfi\nexit 2\n"
        );
        std::fs::write(&fixture_bin, script_body.as_bytes()).expect("write fixture helper");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            std::fs::set_permissions(&fixture_bin, std::fs::Permissions::from_mode(0o755))
                .expect("chmod fixture helper");
        }
        let fix_dig = hash_binary_file(&fixture_bin).expect("hash fixture helper");
        let mut sample_ctx = make_ctx(&flib);
        sample_ctx.expected_bin_digests.insert("testlog-fixture-bin".into(), fix_dig.clone());
        base_inputs.insert("bin:testlog-fixture-bin".into(), fix_dig);
        if let Some(ref xp) = xtask_opt {
            let xd = hash_binary_file(Path::new(xp)).expect("hash xtask");
            sample_ctx.expected_bin_digests.insert("xtask".into(), xd.clone());
            sample_ctx.require_exec_steps.extend(["exec.xtask_check_layers", "exec.xtask_check_scope"].map(String::from));
            base_inputs.insert("bin:xtask".into(), xd);
        }
        let recipe = FaultRecipe::no_fault();
        let lab_id = CaseIdentity::new(
            42,
            REF_PROTOCOL_ID,
            LabSuiteKind::Commit,
            "lab-only",
            "bd042.sample",
            recipe.id.clone(),
            hash(b"bd042-sample-input"),
            hash(b"genesis"),
            hash(include_bytes!("../../fpline-lab/src/runner.rs")),
            hash(include_bytes!("../../../franken-stack.lock")),
            ChaosProfile::Off,
        );
        base_inputs.insert("lab_profile".into(), format!("blake3:{}", lab_id.identity_digest().to_hex()));
        let mut log = TestLog::start(
            &ts,
            &run_id,
            "BD-042",
            base_inputs.clone(),
            &host,
            &lane,
            "m0",
            &harness,
            &runner,
            Some(0),
        )
        .expect("start TestLog");

        if let Some(ref xp) = xtask_opt {
            let env_allow = BTreeMap::from([("TZ".into(), "UTC".into())]);
            for (step_name, argv) in [
                ("exec.xtask_check_layers", &["check-layers", "--live", "--json"][..]),
                ("exec.xtask_check_scope", &["check-scope", "--live", "--json"][..]),
            ] {
                let cap = run_binary("xtask", Path::new(xp), argv, &env_allow, false, None, Some(&root))
                    .expect("run xtask");
                let ok = cap.record.exit == Some(0);
                log.push_step(StepInput {
                    ts: ts.clone(),
                    gate: None,
                    stage: None,
                    step: step_name.into(),
                    seed: Seed::None,
                    inputs: BTreeMap::new(),
                    expected: Some((TypedValue::Bool(true), "spec:BD-042".into())),
                    observed: Some(TypedValue::Bool(ok)),
                    cmp: "eq".into(),
                    tolerance_id: None,
                    verdict: if ok { "PASS" } else { "FAIL" }.into(),
                    decision: if ok { "accepted" } else { "refused" }.into(),
                    reason: (!ok).then(|| "xtask_nonzero".into()),
                    refusal: cap.refusal,
                    fault: None,
                    exec: Some(cap.record),
                    vt_ns: Some(10),
                    elapsed_ms: cap.elapsed_ms,
                })
                .expect("push xtask step");
            }
        }

        // Seeded BD-029 lab test.
        let ev = run_reference_protocol(lab_id, recipe, &RunOptions::default());
        let ev_ok = ev.verdict == fpline_lab::CaseVerdict::Pass;
        log.push_step(StepInput {
            ts: ts.clone(),
            gate: None,
            stage: None,
            step: "lab.seeded_run".into(),
            seed: Seed::Lab(42),
            inputs: BTreeMap::from([("trace".into(), format!("blake3:{}", ev.trace_digest.to_hex()))]),
            expected: Some((TypedValue::Bool(true), "spec:BD-029".into())),
            observed: Some(TypedValue::Bool(ev_ok)),
            cmp: "eq".into(),
            tolerance_id: None,
            verdict: if ev_ok { "PASS" } else { "FAIL" }.into(),
            decision: "measured".into(),
            reason: (!ev_ok).then(|| "lab_case_failed".into()),
            refusal: None,
            fault: None,
            exec: None,
            vt_ns: Some(ev.vt_ns),
            elapsed_ms: ev.elapsed_ms,
        })
        .expect("push lab step");

        // CAS write / read roundtrip.
        let sample_payload = b"bd-042-cas-roundtrip-payload";
        let expected_root = fpline_object::build_merkle_layout(sample_payload).root;
        let (cm, _) = cas.put_bytes(sample_payload).expect("cas put");
        let (_, restored) = cas.get_verified(cm.root).expect("cas get");
        let cas_ok = restored == sample_payload && cm.root == expected_root;
        log.push_step(StepInput {
            ts: ts.clone(),
            gate: None,
            stage: None,
            step: "cas.write".into(),
            seed: Seed::None,
            inputs: BTreeMap::from([("payload".into(), format!("blake3:{}", cm.root.to_hex()))]),
            expected: Some((TypedValue::Digest(format!("blake3:{}", expected_root.to_hex())), "spec:BD-042".into())),
            observed: Some(TypedValue::Digest(format!("blake3:{}", cm.root.to_hex()))),
            cmp: "eq".into(),
            tolerance_id: None,
            verdict: if cm.root == expected_root { "PASS" } else { "FAIL" }.into(),
            decision: "accepted".into(),
            reason: (cm.root != expected_root).then(|| "cas_root_mismatch".into()),
            refusal: None,
            fault: None,
            exec: None,
            vt_ns: Some(ev.vt_ns + 1),
            elapsed_ms: "0.1".into(),
        })
        .expect("push cas.write");
        log.push_step(StepInput {
            ts: ts.clone(),
            gate: None,
            stage: None,
            step: "cas.read".into(),
            seed: Seed::None,
            inputs: BTreeMap::from([("root".into(), format!("blake3:{}", cm.root.to_hex()))]),
            expected: Some((TypedValue::Bool(true), "spec:BD-042".into())),
            observed: Some(TypedValue::Bool(cas_ok)),
            cmp: "eq".into(),
            tolerance_id: None,
            verdict: if cas_ok { "PASS" } else { "FAIL" }.into(),
            decision: "accepted".into(),
            reason: (!cas_ok).then(|| "cas_read_mismatch".into()),
            refusal: None,
            fault: None,
            exec: None,
            vt_ns: Some(ev.vt_ns + 2),
            elapsed_ms: "0.1".into(),
        })
        .expect("push cas.read");

        // Mutated V-01..V-22 refusal checks.
        let mut mutated_rejected = 0u64;
        for rule in RuleId::ALL {
            let p = root.join(format!("data/fixtures/testlog/invalid/{}.ndjson", rule.as_str()));
            let raw = std::fs::read(&p).expect("read invalid golden");
            let vctx = make_ctx(&flib);
            let TestlogError::ValidationFailed(rep) = append_validated_log(&raw, &mut cas, &vctx).unwrap_err() else {
                panic!("{} should return its validation diagnostic", rule.as_str());
            };
            let (rc, diagnostic) = cli_dispatch(
                &["validate".into(), p.to_string_lossy().into_owned()], Some(&cas), &BTreeMap::new(), &vctx,
            );
            let exact = rc == 8 && diagnostic == rep.to_ndjson_line() && !rep.valid
                && rep.exit_code() == 8
                && !rep.failures.is_empty()
                && rep.failures.iter().all(|f| f.rule == rule);
            if exact {
                mutated_rejected += 1;
            }
            let step_tok = format!("validate.mutated.{}", rule.as_str().to_ascii_lowercase().replace('-', "_"));
            log.push_step(StepInput {
                ts: ts.clone(),
                gate: None,
                stage: None,
                step: step_tok,
                seed: Seed::None,
                inputs: BTreeMap::from([("fixture".into(), b3(&raw))]),
                expected: Some((TypedValue::Str(rule.as_str().into()), "spec:BD-042".into())),
                observed: Some(TypedValue::Str(
                    rep.failures.first().map_or("none", |f| f.rule.as_str()).into(),
                )),
                cmp: "eq".into(),
                tolerance_id: None,
                verdict: if exact { "PASS" } else { "FAIL" }.into(),
                decision: if exact { "refused" } else { "accepted" }.into(),
                reason: (!exact).then(|| format!("wrong_rule_for_{}", rule.as_str())),
                refusal: None,
                fault: None,
                exec: None,
                vt_ns: Some(ev.vt_ns + 10 + mutated_rejected),
                elapsed_ms: "0.1".into(),
            })
            .expect("push mutated step");
        }

        // Planted failing run -> crash pack stored in CAS -> replay via cli_dispatch.
        let mut failing_log = TestLog::start(
            &ts,
            "BD-042.20261208T120000Z.deadbeef",
            "BD-042",
            base_inputs.clone(),
            &host,
            &lane,
            "m0",
            &harness,
            &runner,
            None,
        )
        .expect("start failing log");
        let env_p = BTreeMap::from([("FPLINE_FIXTURE_MODE".into(), "refusal_221".into())]);
        let fail_cap = run_binary(
            "testlog-fixture-bin",
            &fixture_bin,
            &[],
            &env_p,
            false,
            None,
            None,
        )
        .expect("run fixture helper");
        assert_eq!(fail_cap.record.outcome, fpline_coupon::testlog::ExecOutcome::Envelope);
        assert_eq!(fail_cap.record.exit, Some(3));
        assert_eq!(fail_cap.record.envelope_event.as_deref(), Some("refusal"));
        failing_log
            .push_step(StepInput {
                ts: ts.clone(),
                gate: None,
                stage: None,
                step: "exec.planted_fail".into(),
                seed: Seed::None,
                inputs: BTreeMap::new(),
                expected: Some((TypedValue::Bool(true), "spec:BD-042".into())),
                observed: Some(TypedValue::Bool(false)),
                cmp: "eq".into(),
                tolerance_id: None,
                verdict: "FAIL".into(),
                decision: fail_cap.suggested_decision.into(),
                reason: Some("planted_refusal_failure".into()),
                refusal: fail_cap.refusal,
                fault: None,
                exec: Some(fail_cap.record),
                vt_ns: None,
                elapsed_ms: fail_cap.elapsed_ms,
            })
            .expect("push planted fail");
        let (_, fail_rcpt) = failing_log
            .finish(&ts, Some("1"), None, "testlog replay <cp>", &mut cas, &ctx)
            .expect("finish failing log");
        let fail_bytes = fail_rcpt.restore_verified(&cas, &ctx).expect("restore failure evidence");
        let cp_dig = fail_rcpt.crash_pack.expect("crash pack on FAIL");
        let bins = BTreeMap::from([("testlog-fixture-bin".into(), fixture_bin)]);
        let (rep_rc, replay_line) = cli_dispatch(&["replay".into(), cp_dig.clone()], Some(&cas), &bins, &ctx);
        let replay = fpline_formats::testlog::parse_source_json(replay_line.as_bytes()).unwrap();
        let replay_ok = rep_rc == 0
            && replay.get("canonical_only") == Some(&fpline_formats::testlog::Value::Bool(false))
            && replay.get("step").and_then(fpline_formats::testlog::Value::as_str) == Some("exec.planted_fail")
            && b3(&fail_bytes) == fail_rcpt.raw_log_digest;
        log.push_step(StepInput {
            ts: ts.clone(),
            gate: None,
            stage: None,
            step: "replay.crash_pack".into(),
            seed: Seed::None,
            inputs: BTreeMap::from([("crash_pack".into(), cp_dig)]),
            expected: Some((TypedValue::Bool(true), "spec:BD-042".into())),
            observed: Some(TypedValue::Bool(replay_ok)),
            cmp: "eq".into(),
            tolerance_id: None,
            verdict: if replay_ok { "PASS" } else { "FAIL" }.into(),
            decision: "accepted".into(),
            reason: (!replay_ok).then(|| "crash_pack_replay_failed".into()),
            refusal: None,
            fault: None,
            exec: None,
            vt_ns: Some(ev.vt_ns + 40),
            elapsed_ms: "1".into(),
        })
        .expect("push replay step");

        // Self-validate minimal valid golden as validate.self step before finishing full log.
        let min_bytes = include_bytes!("../../../data/fixtures/testlog/valid/minimal.ndjson");
        let mut sctx = make_ctx(&flib);
        let srep = validate_log_bytes(min_bytes, &mut sctx);
        log.push_step(StepInput {
            ts: ts.clone(),
            gate: None,
            stage: None,
            step: "validate.self".into(),
            seed: Seed::None,
            inputs: BTreeMap::from([("minimal".into(), b3(min_bytes))]),
            expected: Some((TypedValue::Bool(true), "spec:BD-042".into())),
            observed: Some(TypedValue::Bool(srep.valid)),
            cmp: "eq".into(),
            tolerance_id: None,
            verdict: if srep.valid { "PASS" } else { "FAIL" }.into(),
            decision: "accepted".into(),
            reason: (!srep.valid).then(|| "minimal_golden_invalid".into()),
            refusal: None,
            fault: None,
            exec: None,
            vt_ns: Some(ev.vt_ns + 41),
            elapsed_ms: "0.1".into(),
        })
        .expect("push validate.self");

        let (bytes, rcpt) = log
            .finish(&ts, Some("5"), None, "tests/e2e/harness_sample", &mut cas, &sample_ctx)
            .expect("finish sample log");
        let restored_log = rcpt.restore_verified(&cas, &sample_ctx).expect("restore log and validator report from CAS");
        let recomputed_td = format!("blake3:{}", trace_digest_bytes(&restored_log).unwrap().to_hex());
        let cas_restored_exact = restored_log == bytes && recomputed_td == rcpt.trace_digest
            && b3(&restored_log) == rcpt.raw_log_digest;
        let raw_log_dig = rcpt.raw_log_digest.clone();
        let end_verdict = if rcpt.crash_pack.is_some() { "FAIL" } else { "PASS" };
        std::fs::write(&log_path, &bytes).expect("write log_path");
        println!(
            "FPLINE_BD042_SUMMARY:{{\"log_digest\":\"{}\",\"raw_log_digest\":\"{}\",\"trace_digest\":\"{}\",\"cas_restored_exact\":{},\"mutated_rejected\":{},\"structural\":{},\"xtask_ran\":{},\"verdict\":\"{}\"}}",
            rcpt.log_digest, raw_log_dig, rcpt.trace_digest, cas_restored_exact, mutated_rejected, structural_results(&root), xtask_opt.is_some(), end_verdict
        );
    } else if mode == "protocol" {
        let inv_raw = include_bytes!("../../../data/fixtures/testlog/protocol/invalid.ndjson");
        let val_raw = include_bytes!("../../../data/fixtures/testlog/protocol/valid.ndjson");
        let rep_in = fpline_formats::testlog::parse_source_json(
            include_bytes!("../../../data/fixtures/testlog/protocol/replay_inputs.json"),
        )
        .expect("parse replay_inputs.json");
        let pinned_py_td = rep_in
            .get("valid_trace_digest_py")
            .and_then(fpline_formats::testlog::Value::as_str)
            .expect("valid_trace_digest_py");
        let pinned_inv_reason = rep_in
            .get("expected_invalid_reason")
            .and_then(fpline_formats::testlog::Value::as_str)
            .expect("expected_invalid_reason");
        let TestlogError::ValidationFailed(irep) = append_validated_log(inv_raw, &mut cas, &ctx).unwrap_err() else {
            panic!("invalid protocol log must return its validation diagnostic");
        };
        assert!(cas.open_verified(fpline_object::build_merkle_layout(inv_raw).root).is_err());
        let invalid_exit = irep.exit_code();
        let invalid_reason = irep.failures[0].rule.log_invalid_reason();
        assert_eq!(invalid_reason, pinned_inv_reason, "protocol invalid reason drifted from replay_inputs.json");
        let mut vctx = make_ctx(&flib);
        let Some(fpline_formats::testlog::Value::Object(pins)) = rep_in.get("inputs") else {
            panic!("protocol replay requires pinned inputs")
        };
        vctx.expected_inputs = pins.iter().map(|(role, value)| (role.clone(), value.as_str().unwrap().into())).collect();
        assert!(!vctx.expected_inputs.is_empty());
        let vrep = validate_log_bytes(val_raw, &mut vctx);
        assert_eq!(Some(vrep.log_digest.as_str()), rep_in.get("valid_log_digest").and_then(fpline_formats::testlog::Value::as_str));
        assert!(vrep.valid, "protocol/valid.ndjson must validate: {:?}", vrep.failures);
        let receipt = append_validated_log(val_raw, &mut cas, &vctx).expect("append validated log");
        let restored = receipt.restore_verified(&cas, &vctx).expect("restore validated citation");
        assert_eq!(restored, val_raw.as_slice());
        let citation = receipt.log_digest.clone();
        let (status, result) = cli_dispatch(&["validate".into(), citation], Some(&cas), &BTreeMap::new(), &vctx);
        assert_eq!(status, 0, "{result}");
        assert_eq!(result, vrep.to_ndjson_line());
        let td_val = format!("blake3:{}", trace_digest_bytes(val_raw).unwrap().to_hex());
        let td_rest = format!("blake3:{}", trace_digest_bytes(&restored).unwrap().to_hex());
        let replay_matched = first_divergence(val_raw, &restored).unwrap().is_none()
            && td_val == td_rest
            && td_val == pinned_py_td;

        let mut log = TestLog::start(
            &ts,
            &run_id,
            "BD-042",
            base_inputs,
            &host,
            &lane,
            "m0",
            &harness,
            &runner,
            None,
        )
        .expect("start proto log");
        log.push_step(StepInput {
            ts: ts.clone(),
            gate: Some("GATE-COUP-03".into()),
            stage: None,
            step: "protocol.reject_invalid".into(),
            seed: Seed::None,
            inputs: BTreeMap::from([("invalid".into(), b3(inv_raw))]),
            expected: Some((TypedValue::Str("log_invalid:V-08".into()), "spec:BD-042".into())),
            observed: Some(TypedValue::Str(invalid_reason.clone())),
            cmp: "eq".into(),
            tolerance_id: None,
            verdict: if invalid_exit == 8 && invalid_reason == "log_invalid:V-08" { "PASS" } else { "FAIL" }.into(),
            decision: "refused".into(),
            reason: (!(invalid_exit == 8 && invalid_reason == "log_invalid:V-08")).then(|| "unexpected_invalid_diagnostic".into()),
            refusal: None,
            fault: None,
            exec: None,
            vt_ns: None,
            elapsed_ms: "0.2".into(),
        })
        .expect("push reject");
        log.push_step(StepInput {
            ts: ts.clone(),
            gate: Some("GATE-COUP-03".into()),
            stage: None,
            step: "protocol.append_and_replay".into(),
            seed: Seed::None,
            inputs: BTreeMap::from([("valid".into(), receipt.log_digest)]),
            expected: Some((TypedValue::Bool(true), "spec:BD-042".into())),
            observed: Some(TypedValue::Bool(replay_matched)),
            cmp: "eq".into(),
            tolerance_id: None,
            verdict: if replay_matched { "PASS" } else { "FAIL" }.into(),
            decision: "accepted".into(),
            reason: (!replay_matched).then(|| "protocol_replay_diverged".into()),
            refusal: None,
            fault: None,
            exec: None,
            vt_ns: None,
            elapsed_ms: "0.2".into(),
        })
        .expect("push replay");
        let (bytes, rcpt) = log
            .finish(&ts, Some("1"), None, "tests/e2e/harness_protocol", &mut cas, &ctx)
            .expect("finish proto log");
        let raw_log_dig = b3(&bytes);
        let end_verdict = if rcpt.crash_pack.is_some() { "FAIL" } else { "PASS" };
        std::fs::write(&log_path, &bytes).expect("write log_path");
        println!(
            "FPLINE_BD042_SUMMARY:{{\"log_digest\":\"{}\",\"raw_log_digest\":\"{}\",\"trace_digest\":\"{}\",\"invalid_exit\":{},\"invalid_reason\":\"{}\",\"replay_matched\":{},\"verdict\":\"{}\"}}",
            rcpt.log_digest, raw_log_dig, rcpt.trace_digest, invalid_exit, invalid_reason, replay_matched, end_verdict
        );
    } else {
        panic!("unknown FPLINE_BD042_MODE `{mode}`");
    }
    let _ = std::fs::remove_dir_all(&work);
}

#[test]
fn e2e_bd_042_harness_sample_and_protocol() {
    let root = repo_root();
    let self_exe = std::env::current_exe().expect("current_exe");
    let work = fresh_scratch("runner");
    let xtask_bin = discover_xtask_bin();
    let require_xtask = std::env::var("FPLINE_REQUIRE_XTASK_BIN").as_deref() == Ok("1");
    if require_xtask {
        assert!(
            xtask_bin.is_some(),
            "FPLINE_REQUIRE_XTASK_BIN=1 but xtask binary was not found via FPLINE_XTASK_BIN/XTASK_BIN or sibling target dir"
        );
    }
    for (script, out_name) in [
        ("tests/e2e/harness_sample", "sample.ndjson"),
        ("tests/e2e/harness_protocol", "protocol.ndjson"),
    ] {
        let out_path = work.join(out_name);
        let mut cmd = Command::new("bash");
        cmd.arg(root.join(script))
            .arg(&out_path)
            .env("FPLINE_BD042_PROBE_BIN", &self_exe);
        if let Some(ref xb) = xtask_bin {
            cmd.env("FPLINE_XTASK_BIN", xb);
        }
        if require_xtask && script == "tests/e2e/harness_sample" {
            cmd.env("FPLINE_REQUIRE_XTASK_BIN", "1");
        }
        let output = cmd.output().expect("spawn e2e script");
        assert!(
            output.status.success(),
            "{script} failed (rc={:?})\nstdout: {}\nstderr: {}",
            output.status.code(),
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr),
        );
        assert!(out_path.is_file(), "missing emitted log at {}", out_path.display());
        if require_xtask && script == "tests/e2e/harness_sample" {
            let txt = std::fs::read_to_string(&out_path).expect("read sample.ndjson");
            assert!(txt.contains("\"step\":\"exec.xtask_check_layers\""), "missing exec.xtask_check_layers in sample.ndjson");
            assert!(txt.contains("\"step\":\"exec.xtask_check_scope\""), "missing exec.xtask_check_scope in sample.ndjson");
            let stdout = String::from_utf8_lossy(&output.stdout);
            assert!(stdout.contains("\"xtask_ran\":true"), "expected xtask_ran=true in harness_sample summary: {stdout}");
        }
    }
    let _ = std::fs::remove_dir_all(&work);
}
