#![forbid(unsafe_code)]

//! Cargo integration test wrapper for `tests/e2e/bd-002-contract-budgets.sh`.
//!
//! Runs the BD-002 end-to-end script on the remote build worker with `XTASK_BIN`
//! pointed at Cargo's freshly built `xtask` executable (`CARGO_BIN_EXE_xtask`),
//! verifying PR7 FMT-TESTLOG-1 (`fpline.testlog/1`) fields and log/trace digests.

use std::fs;
use std::path::Path;
use std::process::Command;

#[test]
fn e2e_bd_002_contract_budgets() {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let repo_root = manifest_dir
        .parent()
        .expect("xtask crate sits directly under the repository root");
    let script = repo_root.join("tests/e2e/bd-002-contract-budgets.sh");
    assert!(
        script.is_file(),
        "missing BD-002 e2e script at {}",
        script.display()
    );

    let log_path = std::env::temp_dir().join(format!(
        "fpline-e2e-bd-002-{}.ndjson",
        std::process::id()
    ));

    let output = Command::new("bash")
        .arg(&script)
        .arg(&log_path)
        .current_dir(repo_root)
        .env("XTASK_BIN", env!("CARGO_BIN_EXE_xtask"))
        .output()
        .expect("failed to launch bash for BD-002 e2e script");

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success(),
        "BD-002 e2e script failed ({}):\nstdout: {stdout}\nstderr: {stderr}",
        output.status
    );
    assert!(
        stdout.contains("\"log_digest\":\"blake3:") && stdout.contains("\"trace_digest\":\"blake3:"),
        "BD-002 e2e summary must cite both log_digest and trace_digest; stdout={stdout}"
    );

    let log_text = fs::read_to_string(&log_path)
        .expect("BD-002 e2e script must emit a readable FMT-TESTLOG-1 NDJSON log");
    let lines: Vec<&str> = log_text.lines().collect();
    assert!(
        lines.len() >= 11,
        "expected >= 11 FMT-TESTLOG-1 records (run.start + 9 steps + run.end), got {}",
        lines.len()
    );
    for (idx, line) in lines.iter().enumerate() {
        for required_key in [
            "\"schema\":\"fpline.testlog/1\"",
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
    assert!(
        lines[0].contains("\"step\":\"run.start\""),
        "first NDJSON record must be run.start"
    );
    assert!(
        lines[lines.len() - 1].contains("\"step\":\"run.end\"")
            && lines[lines.len() - 1].contains("\"verdict\":\"PASS\""),
        "final NDJSON record must be run.end with PASS verdict"
    );
}
