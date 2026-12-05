#![forbid(unsafe_code)]

//! Cargo integration test wrapper for `tests/e2e/spec_bundle.sh` (`BD-243`, `BD-421`, `GATE-SPEC-02`).

mod common;

use std::fs;
use std::path::Path;
use std::process::Command;

#[test]
fn e2e_bd_243_spec_bundle() {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let repo_root = manifest_dir
        .parent()
        .expect("xtask crate sits directly under repository root");
    let script = repo_root.join("tests/e2e/spec_bundle.sh");
    assert!(
        script.is_file(),
        "missing BD-243 e2e script at {}",
        script.display()
    );

    let log_path = std::env::temp_dir().join(format!(
        "fpline-e2e-bd-243-{}.ndjson",
        std::process::id()
    ));

    let output = Command::new("bash")
        .arg(&script)
        .arg(&log_path)
        .current_dir(repo_root)
        .env("XTASK_BIN", env!("CARGO_BIN_EXE_xtask"))
        .output()
        .expect("failed to launch bash for BD-243 e2e script");

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success(),
        "BD-243 e2e script failed ({}):\nstdout: {stdout}\nstderr: {stderr}",
        output.status
    );
    assert!(
        stdout.contains("\"log_digest\":\"blake3:") && stdout.contains("\"trace_digest\":\"blake3:"),
        "BD-243 e2e summary must cite both log_digest and trace_digest; stdout={stdout}"
    );

    let (pass_count, total_lines) = common::assert_testlog_pass(&log_path);
    assert!(
        pass_count >= 11 && total_lines >= 13,
        "expected >= 11 passed BD-243 steps, got pass={pass_count}, lines={total_lines}"
    );

    let log_text = fs::read_to_string(&log_path)
        .expect("BD-243 e2e script must emit a readable FMT-TESTLOG-1 NDJSON log");
    for required_step in [
        "\"gate\":\"GATE-SPEC-02\"",
        "\"step\":\"build_bundle\"",
        "\"step\":\"resolve\"",
        "\"step\":\"seeded_regression.c01\"",
        "\"step\":\"seeded_regression.p03_reg\"",
        "\"step\":\"seeded_regression.p03_re2000\"",
        "\"step\":\"seeded_regression.a04\"",
        "\"step\":\"reproduce\"",
        "\"step\":\"open.replay.verify\"",
        "\"step\":\"transcript.original.verify\"",
        "\"step\":\"transcript.annotation.verify\"",
        "\"step\":\"transcript.capture.verify\"",
    ] {
        assert!(
            log_text.contains(required_step),
            "BD-243 log missing required marker {required_step}"
        );
    }
}
