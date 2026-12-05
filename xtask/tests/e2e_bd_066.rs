#![forbid(unsafe_code)]

//! Cargo integration test wrapper for `tests/e2e/bd066_check_quotes.sh` (`BD-066`, `GATE-REG-01`).

mod common;

use std::fs;
use std::path::Path;
use std::process::Command;

#[test]
fn e2e_bd_066_check_quotes() {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let repo_root = manifest_dir
        .parent()
        .expect("xtask crate sits directly under the repository root");
    let script = repo_root.join("tests/e2e/bd066_check_quotes.sh");
    assert!(script.is_file(), "missing BD-066 e2e script at {}", script.display());

    let log_path = std::env::temp_dir().join(format!(
        "fpline-e2e-bd-066-{}.ndjson",
        std::process::id()
    ));

    let output = Command::new("bash")
        .arg(&script)
        .arg(&log_path)
        .current_dir(repo_root)
        .env("XTASK_BIN", env!("CARGO_BIN_EXE_xtask"))
        .output()
        .expect("failed to launch bash for BD-066 e2e script");

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success(),
        "BD-066 e2e script failed ({}):\nstdout: {stdout}\nstderr: {stderr}",
        output.status
    );
    assert!(
        stdout.contains("\"log_digest\":\"blake3:") && stdout.contains("\"trace_digest\":\"blake3:"),
        "BD-066 e2e summary must cite both log_digest and trace_digest; stdout={stdout}"
    );

    let (pass_count, total_lines) = common::assert_testlog_pass(&log_path);
    assert!(
        pass_count >= 20 && total_lines >= 22,
        "expected >= 20 passed BD-066 steps (7 main + 13 per-quote), got pass={pass_count}, lines={total_lines}"
    );

    let log_text = fs::read_to_string(&log_path)
        .expect("BD-066 e2e script must emit a readable FMT-TESTLOG-1 NDJSON log");
    for required_step in [
        "\"step\":\"load_registry\"",
        "\"step\":\"collect_plan_quotes\"",
        "\"step\":\"check_quotes\"",
        "\"step\":\"reg_show_asof\"",
        "\"step\":\"reg_diff\"",
        "\"step\":\"decision_edition_check\"",
        "\"step\":\"fault_one_word\"",
        "\"step\":\"fault_missing_edition\"",
    ] {
        assert!(
            log_text.contains(required_step),
            "BD-066 log missing required step {required_step}"
        );
    }
}
