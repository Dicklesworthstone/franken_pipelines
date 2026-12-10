#![forbid(unsafe_code)]

//! Cargo integration test wrapper for `tests/e2e/bd-011-security-pack.sh` (BD-011, GATE-SEC-01 scaffold).
//!
//! Runs the BD-011 end-to-end script on the remote build worker with `XTASK_BIN`
//! pointed at Cargo's freshly built `xtask` executable (`CARGO_BIN_EXE_xtask`),
//! verifying PR7 FMT-TESTLOG-1 (`fpline.testlog/1`) fields and log/trace digests
//! via the shared `common::assert_testlog_pass` helper.

mod common;

use std::fs;
use std::path::Path;
use std::process::Command;

#[test]
fn e2e_bd_011_security_pack() {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let repo_root = manifest_dir
        .parent()
        .expect("xtask crate sits directly under the repository root");
    let script = repo_root.join("tests/e2e/bd-011-security-pack.sh");
    assert!(
        script.is_file(),
        "missing BD-011 e2e script at {}",
        script.display()
    );

    let external_temp = common::external_temp_dir(repo_root);
    let log_path = external_temp.join(format!("fpline-e2e-bd-011-{}.ndjson", std::process::id()));

    let output = Command::new("bash")
        .arg(&script)
        .arg(&log_path)
        .current_dir(repo_root)
        .env("TMPDIR", &external_temp)
        .env("XTASK_BIN", env!("CARGO_BIN_EXE_xtask"))
        .output()
        .expect("failed to launch bash for BD-011 e2e script");

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success(),
        "BD-011 e2e script failed ({}):\nnon-PASS steps:\n{}\nstdout: {stdout}\nstderr: {stderr}",
        output.status,
        common::format_non_pass_steps(&log_path)
    );
    assert!(
        stdout.contains("\"log_digest\":\"blake3:")
            && stdout.contains("\"trace_digest\":\"blake3:"),
        "BD-011 e2e summary must cite both log_digest and trace_digest; stdout={stdout}"
    );

    let (pass_count, total_lines) = common::assert_testlog_pass(&log_path);
    assert!(
        pass_count >= 29 && total_lines >= 31,
        "expected >= 29 passed BD-011 steps (>= 31 FMT-TESTLOG-1 records), got pass={pass_count}, lines={total_lines}"
    );

    let log_text = fs::read_to_string(&log_path)
        .expect("BD-011 e2e script must emit a readable FMT-TESTLOG-1 NDJSON log");
    assert!(
        log_text.lines().any(|line| {
            line.contains("\"step\":\"mutation.secret_process_temp_disposition\"")
                && line.contains("\"verdict\":\"PASS\"")
        }),
        "missing passing workspace-internal process temp control"
    );
    for (idx, line) in log_text.lines().enumerate() {
        for required_key in [
            "\"bead\":\"BD-011\"",
            "\"seed\":{\"kind\":",
            "\"inputs\":{",
            "\"inputs_digest\":\"blake3:",
            "\"decision\":",
            "\"refusal\":",
            "\"fault\":",
        ] {
            assert!(
                line.contains(required_key),
                "seq {idx} missing required PR7/FMT-TESTLOG-1 fragment `{required_key}`: {line}"
            );
        }
        assert!(
            !line.contains("\"seed_commitment\""),
            "seq {idx} must not contain deprecated top-level seed_commitment"
        );
    }
    let _ = fs::remove_file(&log_path);
}
