#![cfg(feature = "testlog")]
#![forbid(unsafe_code)]

//! E2E Cargo integration test, Rust validator probe, and unit/property checks for
//! `tests/e2e/rule9_qualification` (`BD-276`).

use fpline_core::hash::hash;
use fpline_coupon::mutation::{ControlId, FaultLibrary, MutationKind};
use fpline_coupon::testlog::{RuleId, ValidationContext, validate_log_bytes};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;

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

fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[test]
#[ignore = "probe invoked by tests/e2e/rule9_qualification"]
fn bd276_rust_validator_probe() {
    let path = PathBuf::from(
        std::env::var("FPLINE_BD276_TARGET_LOG").expect("FPLINE_BD276_TARGET_LOG must be set"),
    );
    let raw = std::fs::read(&path).expect("read target testlog");
    let flib = EarlyFaultLib::new();
    let mut ctx = make_ctx(&flib);
    let rep = validate_log_bytes(&raw, &mut ctx);
    let failures_json: Vec<String> = rep
        .failures
        .iter()
        .map(|f| {
            format!(
                "{{\"rule\":{},\"seq\":{},\"field\":{}}}",
                json_escape(f.rule.as_str()),
                f.seq,
                json_escape(&f.key),
            )
        })
        .collect();
    let log_dig = format!("blake3:{}", hash(&raw).to_hex());
    let trace_field = rep
        .trace_digest
        .as_deref()
        .map(json_escape)
        .unwrap_or_else(|| "null".to_owned());
    let exit_code = rep.exit_code();
    println!(
        "FPLINE_BD276_VALIDATE:{{\"valid\":{},\"exit_code\":{},\"log_digest\":{},\"trace_digest\":{},\"failures\":[{}]}}",
        rep.valid,
        exit_code,
        json_escape(&log_dig),
        trace_field,
        failures_json.join(","),
    );
    if exit_code != 0 {
        std::process::exit(i32::from(exit_code));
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
    let out_log = std::env::temp_dir().join(format!("fpline_bd276_{}.ndjson", std::process::id()));

    let output = Command::new("bash")
        .arg(root.join("tests/e2e/rule9_qualification"))
        .arg(&out_log)
        .env("FPLINE_BD276_PROBE_BIN", &self_exe)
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
    let _ = std::fs::remove_file(&out_log);
}
