#![forbid(unsafe_code)]

//! Cargo integration test for the shared Python FMT-TESTLOG-1 validator
//! (`tests/e2e/testlog_v1.py`, REVIEW-falsepass-2 S1).
//!
//! Runs `python3 tests/e2e/testlog_v1.py --self-test` to verify that
//! `validate_log_bytes` reconciles `run.end` `pass`, `fail`, and `not_run`
//! counts against interior step verdicts and rejects false `PASS` / mismatched
//! verdicts.

use std::path::Path;
use std::process::Command;

#[test]
fn testlog_v1_validate_log_bytes_reconciles_counts_and_rejects_false_passes() {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let repo_root = manifest_dir
        .parent()
        .expect("xtask crate sits directly under repository root");
    let validator = repo_root.join("tests/e2e/testlog_v1.py");
    assert!(
        validator.is_file(),
        "missing shared testlog validator at {}",
        validator.display()
    );

    let output = Command::new("python3")
        .arg(&validator)
        .arg("--self-test")
        .current_dir(repo_root)
        .output()
        .expect("failed to launch python3 for testlog_v1.py --self-test");

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success(),
        "testlog_v1.py --self-test failed ({}):\nstdout: {stdout}\nstderr: {stderr}",
        output.status
    );
    assert!(
        stdout.contains("\"check\":\"testlog_v1.self_test\"")
            && stdout.contains("\"verdict\":\"PASS\"")
            && stdout.contains("\"cases_passed\":14"),
        "unexpected testlog_v1.py --self-test output: {stdout}"
    );
}
