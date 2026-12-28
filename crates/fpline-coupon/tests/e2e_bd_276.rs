#![cfg(feature = "testlog")]
#![forbid(unsafe_code)]

//! E2E Cargo integration test, Rust validator probe, and unit/property checks for
//! `tests/e2e/rule9_qualification` (`BD-276`).

use fpline_core::hash::hash;
use fpline_coupon::mutation::{ControlId, FaultLibrary, MutationKind};
use fpline_coupon::testlog::{
    LogReceipt, RuleId, TestlogError, ValidationContext, append_validated_log, hash_binary_file, is_secret_hit,
    validate_log_bytes,
};
use fpline_formats::testlog::{MAX_LOG_BYTES, Value, parse_source_json};
use fpline_object::CasStore;
use std::collections::{BTreeMap, BTreeSet};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;

#[path = "rule9/faults.rs"]
mod faults;

const EARLY_BEADS: [&str; 6] = ["BD-010", "BD-021", "BD-030", "BD-031", "BD-039", "BD-040"];

struct EarlyFaultLib {
    digest: fpline_core::Digest,
    torn_ctrls: Vec<ControlId>,
    cas_ctrls: Vec<ControlId>,
}

impl EarlyFaultLib {
    fn new() -> Self {
        Self {
            digest: fpline_core::Digest::parse_hex(
                "e8f9438c7c46d8dcf437f369450d7f6e80d26d61add358c4437264c4c729e8eb",
            )
            .expect("valid early fault library digest"),
            torn_ctrls: vec![ControlId("CTRL-TORN-01".to_owned())],
            cas_ctrls: vec![ControlId("CTRL-CAS-01".to_owned())],
        }
    }
}

impl FaultLibrary for EarlyFaultLib {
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

fn make_ctx<'a>(flib: &'a EarlyFaultLib) -> ValidationContext<'a> {
    ValidationContext {
        fault_library: Some(flib),
        known_fixture_bins: BTreeSet::from(["testlog".to_owned()]),
        ..ValidationContext::default()
    }
}

fn qualification_context(probe: &Path) -> ValidationContext<'static> {
    let mut ctx = ValidationContext::default();
    ctx.known_fixture_bins.insert("testlog".into());
    ctx.expected_bin_digests.insert("testlog".into(), hash_binary_file(probe).unwrap());
    ctx.ungated_not_run_reasons.extend([
        "no_log", "wrong_cut", "not_pass", "invalid_log", "no_citation",
        "no_replay", "trace_mismatch", "missing_provenance", "unverified_closure",
    ].map(String::from));
    ctx
}

fn probe_input() -> (CasStore, Vec<u8>) {
    let mut raw = Vec::new();
    std::io::stdin().take(MAX_LOG_BYTES as u64 + 1).read_to_end(&mut raw).unwrap();
    assert!(raw.len() <= MAX_LOG_BYTES, "Rule 9 input exceeds log limit");
    let cas = CasStore::open(std::env::var_os("FPLINE_BD276_CAS").expect("CAS directory")).unwrap();
    (cas, raw)
}

#[test]
#[ignore = "store the qualification manifest before sealing the containing log"]
fn bd276_store_manifest() {
    let (mut cas, raw) = probe_input();
    let manifest = parse_source_json(&raw).expect("qualification manifest JSON");
    assert_eq!(manifest.get("bead").and_then(Value::as_str), Some("BD-276"));
    assert!(matches!(manifest.get("sources"), Some(Value::Object(_))));
    let (stored, _) = cas.put_bytes(&raw).unwrap();
    assert_eq!(cas.get_verified(stored.root).unwrap().1, raw);
    println!("\nFPLINE_BD276_MANIFEST:{{\"digest\":\"blake3:{}\",\"cas_root\":\"blake3:{}\"}}",
        hash(&raw).to_hex(), stored.root.to_hex());
}

#[test]
#[ignore = "probe invoked by tests/e2e/rule9_qualification"]
fn bd276_rust_validator_probe() {
    // stdin binds validation and storage to the exact snapshot hashed by the
    // driver. Never reopen a potentially replaced producer file by path.
    let (mut cas, raw) = probe_input();
    let source = std::env::var("FPLINE_BD276_SOURCE").expect("producer");
    // Only a matching build pin can authorize the validator for a candidate.
    // A missing or dirty RCH revision is still useful for diagnostics.
    let revision = option_env!("RCH_BUILD_SOURCE").unwrap_or_default();
    let build_pin = hash(revision.as_bytes()).to_hex();
    let fixture = EarlyFaultLib::new();
    let registration = faults::registered(&source);
    let mut ctx = ValidationContext::default();
    match source.as_str() {
        "fixture" => ctx = make_ctx(&fixture),
        "BD-276" => ctx = qualification_context(&std::env::current_exe().unwrap()),
        "BD-021" => ctx.extra_tolerance_ids.extend(
            ["TOL-KA-SUB-01", "TOL-KA-SUB-02", "TOL-BD014-ROUNDTRIP"].map(String::from)),
        "BD-039" => {
            ctx.extra_tolerance_ids.extend(["TOL-SCORE-CLOSED-FORM", "TOL-SCORE-SHARPNESS"].map(String::from));
            ctx.known_fixture_bins.insert("score_kernel_ka".into());
        }
        _ => {}
    }
    if let Some(library) = &registration {
        ctx.fault_library = Some(library);
    }
    let oracle_store = std::env::var_os("FPLINE_BD276_ORACLES").map(PathBuf::from);
    ctx.oracle_store = oracle_store.as_deref();
    match append_validated_log(&raw, &mut cas, &ctx) {
        Ok(receipt) => {
            assert_eq!(receipt.restore_verified(&cas, &ctx).unwrap(), raw);
            println!(
                "\nFPLINE_BD276_VALIDATE:{{\"valid\":true,\"exit_code\":0,\"build_pin\":\"blake3:{build_pin}\",\"log_digest\":\"{}\",\"cas_root\":\"{}\",\"trace_digest\":\"{}\",\"report_digest\":\"{}\",\"failures\":[]}}",
                receipt.raw_log_digest, receipt.log_digest, receipt.trace_digest, receipt.validator_report_digest,
            );
        }
        Err(TestlogError::ValidationFailed(report)) => {
            assert_eq!(report.exit_code(), 8);
            // A rejected input can be an existing historical object. Verify
            // its retention without importing untrusted bytes into the CAS.
            let root = fpline_core::Digest::parse_hex(report.cas_root.strip_prefix("blake3:").unwrap()).unwrap();
            let archived = cas.get_verified(root).is_ok_and(|(_, bytes)| bytes == raw);
            let failures: Vec<_> = report.failures.iter().map(|failure| {
                let mut key = String::new();
                let field = if failure.key.len() > 512 || is_secret_hit(&failure.key) {
                    "[redacted]"
                } else {
                    &failure.key
                };
                fpline_coupon::testlog::push_json_str(&mut key, field);
                format!("{{\"rule\":\"{}\",\"seq\":{},\"key\":{key}}}", failure.rule.as_str(), failure.seq)
            }).collect();
            println!(
                "\nFPLINE_BD276_VALIDATE:{{\"valid\":false,\"exit_code\":8,\"build_pin\":\"blake3:{build_pin}\",\"log_digest\":\"{}\",\"cas_root\":\"{}\",\"archived\":{archived},\"trace_digest\":null,\"report_digest\":\"blake3:{}\",\"failures\":[{}]}}",
                report.log_digest, report.cas_root, hash(report.to_ndjson_line().as_bytes()).to_hex(), failures.join(","),
            );
            std::process::exit(8);
        }
        Err(err) => panic!("Rule 9 CAS failure: {err}"),
    }
}

#[test]
fn bd276_validate_six_early_goldens_rust_direct_and_order_independent() {
    let early_dir = repo_root().join("data/fixtures/testlog/early");
    let flib = EarlyFaultLib::new();
    let mut forward = BTreeMap::new();
    for bead in EARLY_BEADS {
        let raw = std::fs::read(early_dir.join(format!("{bead}.ndjson"))).expect("read early log");
        let mut ctx = make_ctx(&flib);
        let rep = validate_log_bytes(&raw, &mut ctx);
        assert!(rep.valid, "{bead} failed Rust validation: {:?}", rep.failures);
        assert_eq!(rep.exit_code(), 0, "{bead} expected exit 0");
        let td = rep.trace_digest.expect("trace_digest");
        forward.insert(bead, (format!("blake3:{}", hash(&raw).to_hex()), td));
    }
    for bead in EARLY_BEADS.iter().rev() {
        let raw = std::fs::read(early_dir.join(format!("{bead}.ndjson"))).expect("read early log");
        let mut ctx = make_ctx(&flib);
        let rep = validate_log_bytes(&raw, &mut ctx);
        assert!(rep.valid);
        assert_eq!(
            forward[bead],
            (format!("blake3:{}", hash(&raw).to_hex()), rep.trace_digest.unwrap()),
            "order independence violated for {bead}"
        );
    }
}

#[test]
fn bd276_negative_early_mutations_yield_exact_v_ids() {
    let early_dir = repo_root().join("data/fixtures/testlog/early");
    let flib = EarlyFaultLib::new();

    // 1. Missing run.end -> V-05, exit 8.
    let bd010 = std::fs::read_to_string(early_dir.join("BD-010.ndjson")).expect("read BD-010");
    let lines: Vec<&str> = bd010.lines().collect();
    let no_end = format!("{}\n{}\n", lines[0], lines[1]);
    let mut ctx = make_ctx(&flib);
    let rep_end = validate_log_bytes(no_end.as_bytes(), &mut ctx);
    assert!(!rep_end.valid && rep_end.exit_code() == 8);
    assert!(rep_end.failures.iter().any(|f| f.rule == RuleId::V05), "{:?}", rep_end.failures);

    // 2. Missing tolerance_id on cmp=tol -> V-08, exit 8.
    let bd021 = std::fs::read_to_string(early_dir.join("BD-021.ndjson")).expect("read BD-021");
    let bad_tol = bd021.replacen("\"cmp\":\"eq\"", "\"cmp\":\"tol\"", 1);
    let mut ctx2 = make_ctx(&flib);
    let rep_tol = validate_log_bytes(bad_tol.as_bytes(), &mut ctx2);
    assert!(!rep_tol.valid && rep_tol.exit_code() == 8);
    assert!(rep_tol.failures.iter().any(|f| f.rule == RuleId::V08), "{:?}", rep_tol.failures);

    // 3. Tampered inputs_digest -> V-18, exit 8.
    let bad_dig = bd010.replacen(
        "\"inputs_digest\":\"blake3:6e46",
        "\"inputs_digest\":\"blake3:7e46",
        1,
    );
    let mut ctx3 = make_ctx(&flib);
    let rep_dig = validate_log_bytes(bad_dig.as_bytes(), &mut ctx3);
    assert!(!rep_dig.valid && rep_dig.exit_code() == 8);
    assert!(rep_dig.failures.iter().any(|f| f.rule == RuleId::V18), "{:?}", rep_dig.failures);

    // 4. Fault step without control -> exit 8, V-02/V-10/V-15.
    let bd031 = std::fs::read_to_string(early_dir.join("BD-031.ndjson")).expect("read BD-031");
    let bad_flt = bd031.replacen("\"control\":\"CTRL-TORN-01\"", "\"control\":\"\"", 1);
    let mut ctx4 = make_ctx(&flib);
    let rep_flt = validate_log_bytes(bad_flt.as_bytes(), &mut ctx4);
    assert!(!rep_flt.valid && rep_flt.exit_code() == 8);
    assert!(
        rep_flt
            .failures
            .iter()
            .any(|f| matches!(f.rule, RuleId::V02 | RuleId::V10 | RuleId::V15)),
        "{:?}",
        rep_flt.failures
    );
}

#[test]
fn e2e_bd_276_rule9_qualification() {
    let root = repo_root();
    let self_exe = std::env::current_exe().expect("current_exe");
    let dir = scratch("shape");
    let out_log = dir.join("shape.ndjson");

    let output = Command::new("bash")
        .arg(root.join("tests/e2e/rule9_qualification"))
        .arg(&out_log)
        .env("FPLINE_BD276_PROBE_BIN", &self_exe)
        .env("FPLINE_BD276_CAS", dir.join("cas"))
        .env_remove("FPLINE_RULE9_LOG_DIR")
        .output()
        .expect("execute tests/e2e/rule9_qualification");
    assert!(
        output.status.success(),
        "rule9_qualification failed ({:?}):\nstdout={}\nstderr={}",
        output.status.code(),
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );
    let raw = std::fs::read(&out_log).expect("read BD-276 output log");
    let flib = EarlyFaultLib::new();
    let mut ctx = make_ctx(&flib);
    let rep = validate_log_bytes(&raw, &mut ctx);
    assert!(rep.valid, "emitted BD-276 log failed Rust validator: {:?}", rep.failures);
    assert_eq!(rep.exit_code(), 0);
    let log_dig = format!("blake3:{}", hash(&raw).to_hex());
    let trace_dig = rep.trace_digest.expect("trace_digest");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains(&log_dig), "stdout missing log_digest {log_dig}: {stdout}");
    assert!(stdout.contains(&trace_dig), "stdout missing trace_digest {trace_dig}: {stdout}");
    let summary = parse_source_json(stdout.trim().as_bytes()).unwrap();
    assert_eq!(summary.get("eligible"), Some(&Value::Bool(false)));
    assert_eq!(summary.get("qualified"), Some(&Value::Object(Vec::new())));
    let Some(Value::Object(rows)) = summary.get("sources") else { panic!("missing sources") };
    assert_eq!(rows.len(), EARLY_BEADS.len());
    let cas = CasStore::open(dir.join("cas")).unwrap();
    check_receipt(&cas, &summary, &raw, &qualification_context(&self_exe));
    for (bead, row) in rows {
        let bytes = std::fs::read(root.join(format!("data/fixtures/testlog/early/{bead}.ndjson"))).unwrap();
        check_receipt(&cas, row, &bytes, &ctx);
    }
}

fn scratch(name: &str) -> PathBuf {
    let base = std::env::var_os("BIG_SCRATCH").map_or_else(std::env::temp_dir, PathBuf::from);
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
    let dir = base.join(format!("bd276-{name}-{}-{nanos}", std::process::id()));
    let mut builder = std::fs::DirBuilder::new();
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(&dir).expect("exclusive Rule 9 scratch directory");
    dir
}

fn check_receipt(cas: &CasStore, row: &Value, raw: &[u8], ctx: &ValidationContext<'_>) {
    let field = |name| row.get(name).and_then(Value::as_str).unwrap().to_owned();
    let receipt = LogReceipt {
        log_digest: field("log_cas"),
        raw_log_digest: field("log_digest"),
        trace_digest: field("trace_digest"),
        validator_report_digest: field("report_cas"),
        crash_pack: None,
    };
    assert_eq!(receipt.restore_verified(cas, ctx).unwrap(), raw);
    if row.get("manifest_cas").is_some() {
        let root = fpline_core::Digest::parse_hex(field("manifest_cas").strip_prefix("blake3:").unwrap()).unwrap();
        let bytes = cas.get_verified(root).unwrap().1;
        assert_eq!(format!("blake3:{}", hash(&bytes).to_hex()), field("qualification_manifest_digest"));
        let stored = parse_source_json(&bytes).unwrap();
        assert_eq!(stored.get("sources"), row.get("sources"));
        assert_eq!(stored.get("eligible"), row.get("eligible"));
    }
}

#[test]
fn candidate_rejects_fixture_wrong_cut_and_invalid_log_but_retains_missing_rows_and_receipt() {
    let root = repo_root();
    let dir = scratch("candidate");
    let out_log = dir.join("report.ndjson");
    let probe = std::env::current_exe().unwrap();
    let graph = dir.join("graph.jsonl");
    let wrong = include_bytes!("../../../data/fixtures/testlog/early/BD-010.ndjson");
    let invalid = include_bytes!("../../../data/fixtures/testlog/invalid/V-18.ndjson");
    std::fs::write(dir.join("BD-010.ndjson"), wrong).unwrap();
    std::fs::write(dir.join("BD-021.ndjson"), invalid).unwrap();
    std::fs::write(&graph, concat!(
        r#"{"id":"root","external_ref":"BD-276","dependencies":[{"type":"blocks","depends_on_id":"up"}]}"#, "\n",
        r#"{"id":"up","external_ref":"BD-008","status":"closed","close_reason":"log_digest: blake3:0000000000000000000000000000000000000000000000000000000000000001"}"#,
    )).unwrap();
    let run = || Command::new("bash")
        .arg(root.join("tests/e2e/rule9_qualification")).arg(&out_log)
        .env("FPLINE_BD276_PROBE_BIN", &probe)
        .env("FPLINE_BD276_CAS", dir.join("cas"))
        .env("FPLINE_RULE9_LOG_DIR", &dir)
        .env("FPLINE_RULE9_GRAPH", &graph)
        .env("FPLINE_RULE9_COMMIT", "1234567890abcdef1234567890abcdef12345678")
        .env_remove("FPLINE_RULE9_ANCHOR")
        .output().unwrap();
    let mut previous = None;
    for _ in 0..2 {
        let result = run();
        assert_eq!(result.status.code(), Some(8), "{}", String::from_utf8_lossy(&result.stderr));
        let summary = parse_source_json(String::from_utf8_lossy(&result.stdout).trim().as_bytes()).unwrap();
        assert_eq!(summary.get("verdict").and_then(Value::as_str), Some("NOT-RUN"));
        assert_eq!(summary.get("eligible"), Some(&Value::Bool(false)));
        let rows = summary.get("sources").unwrap();
        for (bead, reason) in [("BD-010","wrong_cut"), ("BD-021","invalid_log"), ("BD-008","no_log"), ("BD-040","no_log")] {
            assert_eq!(rows.get(bead).unwrap().get("reason").and_then(Value::as_str), Some(reason));
        }
        let rejected = rows.get("BD-021").unwrap().get("original").unwrap();
        assert_eq!(rejected.get("exit_code"), Some(&Value::unsigned(8)));
        assert_eq!(rejected.get("archived"), Some(&Value::Bool(false)));
        assert_eq!(rejected.get("log_invalid").and_then(Value::as_str), Some("log_invalid:V-18"));
        let Some(Value::Array(failures)) = rejected.get("failures") else { panic!("missing diagnostics") };
        assert_eq!(failures[0].get("rule").and_then(Value::as_str), Some("V-18"));
        assert_eq!(failures[0].get("seq"), Some(&Value::unsigned(1)));
        assert_eq!(failures[0].get("key").and_then(Value::as_str), Some("inputs_digest"));
        let raw = std::fs::read(&out_log).unwrap();
        let cas = CasStore::open(dir.join("cas")).unwrap();
        check_receipt(&cas, &summary, &raw, &qualification_context(&probe));
        assert!(cas.open_verified(fpline_object::build_merkle_layout(invalid).root).is_err());
        let trace = summary.get("trace_digest").cloned().unwrap();
        if let Some(last) = previous.replace(trace.clone()) {
            assert_eq!(last, trace);
        }
    }
    assert_eq!(std::fs::read(dir.join("BD-010.ndjson")).unwrap().as_slice(), wrong);
    assert_eq!(std::fs::read(dir.join("BD-021.ndjson")).unwrap().as_slice(), invalid);
}

#[test]
fn historical_refusal_keeps_original_and_every_failure_coordinate() {
    let dir = scratch("history");
    let bytes = include_bytes!("../../../data/fixtures/testlog/invalid/V-18.ndjson");
    // A stale inputs digest followed by a missing run.end gives two
    // independent failures on one retained producer log.
    let prefix: Vec<_> = bytes.split_inclusive(|b| *b == b'\n').take(2).flatten().copied().collect();
    let mut cas = CasStore::open(dir.join("cas")).unwrap();
    let (manifest, _) = cas.put_bytes(&prefix).unwrap();
    drop(cas);
    let path = dir.join("history.ndjson");
    std::fs::write(&path, &prefix).unwrap();
    let result = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "bd276_rust_validator_probe", "--ignored", "--nocapture"])
        .env("FPLINE_BD276_CAS", dir.join("cas"))
        .env("FPLINE_BD276_SOURCE", "BD-021")
        .stdin(std::fs::File::open(&path).unwrap())
        .output().unwrap();
    assert_eq!(result.status.code(), Some(8), "{}", String::from_utf8_lossy(&result.stderr));
    let stdout = String::from_utf8(result.stdout).unwrap();
    // On a one-thread worker libtest prints `test bd276_rust_validator_probe ... ` before the probe's first line.
    let raw = stdout.lines().find_map(|line| line.split_once("FPLINE_BD276_VALIDATE:").map(|(_, raw)| raw)).unwrap();
    let report = parse_source_json(raw.as_bytes()).unwrap();
    assert_eq!(report.get("archived"), Some(&Value::Bool(true)));
    let Some(Value::Array(rows)) = report.get("failures") else { panic!("missing failure list") };
    let expected = validate_log_bytes(&prefix, &mut ValidationContext::default());
    assert!(expected.failures.iter().any(|f| f.rule == RuleId::V05));
    assert!(expected.failures.iter().any(|f| f.rule == RuleId::V18));
    assert_eq!(rows.len(), expected.failures.len());
    for (row, failure) in rows.iter().zip(expected.failures) {
        assert_eq!(row.get("rule").and_then(Value::as_str), Some(failure.rule.as_str()));
        assert_eq!(row.get("seq"), Some(&Value::unsigned(failure.seq)));
        assert_eq!(row.get("key").and_then(Value::as_str), Some(failure.key.as_str()));
    }
    let cas = CasStore::open(dir.join("cas")).unwrap();
    assert_eq!(cas.get_verified(manifest.root).unwrap().1, prefix);
}
