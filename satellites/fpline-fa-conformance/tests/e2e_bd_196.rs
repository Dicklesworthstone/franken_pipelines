//! The satellite never builds the producer or FA during a test.
#![forbid(unsafe_code)]

use std::path::Path;
use std::process::Command;

#[test]
fn unqualified_runs_stay_out_of_admission() {
    let controls = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/controls.py");
    let status = Command::new("python3")
        .arg("-B")
        .arg(controls)
        .status()
        .expect("start policy controls");
    assert!(status.success());
}

#[test]
fn fa_subprocess_matrix() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let output = Command::new("bash")
        .arg("tests/e2e/fa_conformance_harness.sh")
        .current_dir(root)
        .env(
            "FPLINE_FA_COMPILER",
            env!("CARGO_BIN_EXE_fpline-fa-conformance"),
        )
        .output()
        .expect("execute FA harness");
    let out = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success(),
        "{out}\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report =
        fpline_formats::testlog::parse_source_json(&output.stdout).expect("harness summary");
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
