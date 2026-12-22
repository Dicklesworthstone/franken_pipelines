//! The satellite never builds the producer or FA during a test.
#![forbid(unsafe_code)]

use std::io::Read;
use std::path::Path;
use std::process::Command;

use fpline_formats::testlog::{self, Value};
use fpline_registry::{canonical::CanonicalGates, gate_eval::OutcomeKind, hash};

// Cargo does not provide CARGO_BIN_EXE for examples. The harness snapshots
// this carrier as "compiler" in its private run directory and checks that
// copy's digest before launching it, even on workers without FA installed.
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let carrier = std::env::current_exe()?;
    if carrier.file_name() == Some(std::ffi::OsStr::new("compiler")) {
        return fpline_fa_conformance::run_compiler();
    }
    unavailable_accounting_can_be_logged_but_cannot_satisfy_a_gate();
    unqualified_runs_stay_out_of_admission();
    fa_subprocess_matrix(&carrier);
    Ok(())
}

fn unqualified_runs_stay_out_of_admission() {
    let controls = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/controls.py");
    let status = Command::new("python3")
        .arg("-B")
        .arg(controls)
        .status()
        .expect("start policy controls");
    assert!(status.success());
}

fn fa_subprocess_matrix(carrier: &Path) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    // The private snapshot must be this build of the integration target,
    // even if another compiler happens to be installed on the worker.
    let mut file = std::fs::File::open(carrier).expect("open integration carrier");
    let mut hasher = fpline_core::hash::Hasher::new();
    let mut buf = [0_u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf).expect("hash integration carrier");
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    let compiler_digest = format!("blake3:{}", hasher.finalize());
    let output = Command::new("bash")
        .arg("tests/e2e/fa_conformance_harness.sh")
        .current_dir(&root)
        .env("FPLINE_FA_COMPILER", carrier)
        .output()
        .expect("execute FA harness");
    let out = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success(),
        "{out}\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report = testlog::parse_source_json(&output.stdout).expect("harness summary");
    check_testlog(&root, &report, compiler_digest);
    let state = report.get("verdict").and_then(|v| v.as_str()).unwrap();
    assert!(matches!(state, "PASS" | "NOT-RUN"));
    assert_eq!(report.get("steps_fail").and_then(|v| v.as_str()), Some("0"));
    let n = report
        .get("steps_not_run")
        .and_then(|v| v.as_str())
        .unwrap();
    assert_eq!(state == "NOT-RUN", n != "0");
    if std::env::var_os("FPLINE_FA_REQUIRE_MATRIX").is_some() {
        assert_eq!(state, "PASS", "{out}");
    }
}

fn check_testlog(root: &Path, report: &Value, compiler_digest: String) {
    let path = report.get("log_path").and_then(Value::as_str).unwrap();
    let bytes = std::fs::read(root.join(path)).expect("read the cited log");
    let digest = format!("blake3:{}", hash(&bytes));
    assert_eq!(report.get("log_digest"), Some(&Value::string(digest)));
    let records = testlog::decode(&bytes).expect("canonical FMT-TESTLOG-1");
    let total = report.get("steps_total").and_then(Value::as_str).unwrap();
    assert_eq!(records.len(), total.parse::<usize>().unwrap() + 2);
    let start = &records[0];
    let end = records.last().unwrap();
    assert_eq!(start.get("step"), Some(&Value::string("run.start")));
    assert_eq!(end.get("step"), Some(&Value::string("run.end")));
    assert_eq!(end.get("verdict"), report.get("verdict"));
    let inputs = start.get("inputs").unwrap();
    let compiler = Value::string(compiler_digest);
    assert_eq!(inputs.get("bin:compiler"), Some(&compiler));
    for phase in [
        "outbox.preflight",
        "recovery.preflight",
        "page700.preflight",
    ] {
        let rows: Vec<_> = records
            .iter()
            .filter(|r| r.get("step").and_then(Value::as_str) == Some(phase))
            .collect();
        assert_eq!(rows.len(), 1, "expected exactly one {phase} measurement");
        let row = rows[0];
        assert_eq!(
            row.get("verdict").and_then(Value::as_str),
            Some("PASS"),
            "{phase}"
        );
        assert_eq!(
            row.get("inputs").and_then(|v| v.get("bin:compiler")),
            Some(&compiler),
            "{phase}"
        );
    }
    let source = std::fs::read(root.join("satellites/fpline-fa-conformance/recovery.py")).unwrap();
    let library = Value::string(format!("blake3:{}", hash(&source)));
    assert_eq!(inputs.get("mutation_library"), Some(&library));

    let gates = CanonicalGates::embedded()
        .build_stage_catalogue(None)
        .unwrap();
    let mut recovery = Vec::new();
    let mut outcome = None;
    for r in &records[1..records.len() - 1] {
        let step = r.get("step").and_then(Value::as_str).unwrap();
        let gate = r.get("gate").and_then(Value::as_str).unwrap();
        let spec = gates
            .show_stage(gate, "default")
            .expect("registered FA gate");
        let verdict = r.get("verdict").and_then(Value::as_str).unwrap();
        if step.starts_with("fa_acc_") {
            assert_eq!(gate, "INT-FA-PL-001");
        }
        if verdict == "NOT-RUN" {
            let reason = r.get("reason").and_then(Value::as_str).unwrap();
            assert!(
                spec.permitted_not_run_reasons.contains(reason),
                "{gate} {step} {reason}"
            );
        }
        if step == "fa_acc_pl_19" {
            assert!(outcome.replace(verdict).is_none());
        }
        if let Some(fault) = r.get("fault").filter(|f| **f != Value::Null) {
            assert_eq!(fault.get("library"), Some(&library));
            let seed = r
                .get("seed")
                .unwrap()
                .get("value")
                .and_then(Value::as_str)
                .unwrap();
            recovery.push((
                step,
                seed,
                fault.get("class").and_then(Value::as_str).unwrap(),
            ));
        }
    }
    if outcome.expect("PL-19 row") == "PASS" {
        assert_eq!(
            recovery,
            [
                ("recovery.42", "42", "lost_reply"),
                ("recovery.43", "43", "late_commit")
            ]
        );
    } else {
        assert!(recovery.is_empty());
    }
}

fn unavailable_accounting_can_be_logged_but_cannot_satisfy_a_gate() {
    let gates = CanonicalGates::embedded()
        .build_stage_catalogue(None)
        .unwrap();
    for gate in [
        "INT-FA-PL-001",
        "GATE-FA-01",
        "KILL-FA-SCALE",
        "KILL-FA-FIT",
    ] {
        let spec = gates.show_stage(gate, "default").unwrap();
        let reasons = &spec.permitted_not_run_reasons;
        assert!(reasons.contains("fa_unreachable") && reasons.contains("pin_mismatch"));
        assert!(!reasons.contains("unknown"));
        assert_eq!(
            reasons.contains("missing_replay_pins"),
            gate == "INT-FA-PL-001"
        );
        assert_eq!(
            reasons.contains("no_eligible_release_sample"),
            gate == "KILL-FA-SCALE"
        );
        assert_eq!(
            reasons.contains("no_eligible_chart_result"),
            gate == "KILL-FA-FIT"
        );
        assert!(!spec.permitted_outcomes.contains(&OutcomeKind::NotRun));
        assert!(!spec.not_run_preserves_prior_pass);
    }
}
