//! A real CLI and two daemon lifetimes on one isolated shadow deployment.
#![cfg(all(feature = "m0", unix))]
#![forbid(unsafe_code)]

use std::path::{Path, PathBuf};
use std::process::Command;
mod gate_inputs;

#[test]
fn ratebase_partial_failure_and_recovery_across_restart() {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap();
    let daemon = Path::new(env!("CARGO_BIN_EXE_fplined"));
    let cli = std::env::var_os("FPLINE_BIN")
        .map(PathBuf::from)
        .unwrap_or_else(|| daemon.with_file_name("fpline"));
    assert!(
        cli.is_file(),
        "provide the same-candidate fpline CLI through FPLINE_BIN"
    );
    let started = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap();
    let dir = std::env::temp_dir().join(format!("bd236-{}-{}", std::process::id(), started.as_nanos()));
    std::fs::create_dir(&dir).expect("fresh BD-236 log directory");
    let log = dir.join("gate.ndjson");
    let data = dir.join("node");
    let source = gate_inputs::seed(&data);
    let run = Command::new("bash")
        .arg(repo.join("tests/e2e/gate_rb01.sh"))
        .env("FPLINE_TEST_CAPTURE_DIR", data)
        .env("FPLINE_TEST_CAPTURE_DIGEST", source.content_digest.to_hex())
        .env("FPLINE_TEST_CAPTURE_ROOT", source.cas_root.to_hex())
        .env("FPLINE_BIN", cli)
        .env("FPLINED_BIN", daemon)
        .env("FPLINE_TESTLOG_OUT", &log)
        .output()
        .expect("launch BD-236");
    let raw = std::fs::read(&log).expect("BD-236 test log");
    let rows = fpline_formats::testlog::decode(&raw).expect("valid FMT-TESTLOG-1");
    assert!(
        run.status.success(),
        "BD-236 {:?}, log {log:?}: {} {}",
        run.status.code(),
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
    for step in [
        "empty",
        "incomplete",
        "unauthorized",
        "missing.register",
        "missing.retry",
        "missing.conflict",
        "missed.control",
        "partial.failure",
        "stop.register",
        "stop.retry",
        "unadmitted",
        "correction",
        "wrong.cut",
        "sibling",
        "movement.missing",
        "complete",
        "forged",
        "complete.register",
        "check",
        "reports",
        "changed.cut",
        "restart.history",
        "restart.incomplete",
        "restart.failure",
        "restart.complete",
        "reports.preserved",
        "reports.register",
        "denominators",
        "invalidate",
        "stale",
        "rerun.required",
        "rerun.register",
        "retained.incomplete",
        "retained.failure",
        "retained.complete",
        "retained.attended",
        "retained.invalidated",
        "retained.changed",
        "restart.attended",
        "restart.invalidated",
        "restart.changed",
        "restart.substitution",
        "restart.verify",
    ] {
        assert!(
            rows.iter()
                .any(|r| r.get("step").and_then(|v| v.as_str()) == Some(step)
                    && r.get("verdict").and_then(|v| v.as_str()) == Some("PASS")),
            "missing {step}"
        );
    }
    assert_eq!(
        rows.last().unwrap().get("step").and_then(|v| v.as_str()),
        Some("run.end")
    );
    assert_eq!(
        rows.last().unwrap().get("verdict").and_then(|v| v.as_str()),
        Some("PASS")
    );
}
