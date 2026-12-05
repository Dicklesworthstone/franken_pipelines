#![forbid(unsafe_code)]

//! Cargo integration test wrapper for `tests/e2e/bd-956-bridge-integration.sh` (`BD-956`).

mod common;

use std::fs;
use std::path::Path;
use std::process::Command;

#[test]
fn e2e_bd_956_bridge_integration() {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let repo_root = manifest_dir
        .parent()
        .expect("xtask crate sits directly under the repository root");
    let script = repo_root.join("tests/e2e/bd-956-bridge-integration.sh");
    assert!(script.is_file(), "missing BD-956 e2e script at {}", script.display());

    let log_path = std::env::temp_dir().join(format!(
        "fpline-e2e-bd-956-{}.ndjson",
        std::process::id()
    ));

    let output = Command::new("bash")
        .arg(&script)
        .arg(&log_path)
        .current_dir(repo_root)
        .env("XTASK_BIN", env!("CARGO_BIN_EXE_xtask"))
        .output()
        .expect("failed to launch bash for BD-956 e2e script");

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success(),
        "BD-956 e2e script failed ({}):\nstdout: {stdout}\nstderr: {stderr}",
        output.status
    );
    assert!(
        stdout.contains("\"log_digest\":\"blake3:") && stdout.contains("\"trace_digest\":\"blake3:"),
        "BD-956 e2e summary must cite both log_digest and trace_digest; stdout={stdout}"
    );

    let (pass_count, total_lines) = common::assert_testlog_pass(&log_path);
    assert!(
        pass_count >= 8 && total_lines >= 10,
        "expected >= 8 passed BD-956 steps (>= 10 FMT-TESTLOG-1 records), got pass={pass_count}, lines={total_lines}"
    );

    let log_text = fs::read_to_string(&log_path)
        .expect("BD-956 e2e script must emit a readable FMT-TESTLOG-1 NDJSON log");
    for (idx, line) in log_text.lines().enumerate() {
        assert!(
            line.contains("\"bead\":\"BD-956\""),
            "seq {idx} missing bead BD-956: {line}"
        );
    }
}
