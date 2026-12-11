#![forbid(unsafe_code)]

//! Cargo integration test wrapper for `tests/e2e/bd-264-wording-corpus.sh` (`BD-264`, `GATE-WORD-01`).

mod common;

use std::fs;
use std::path::Path;
use std::process::Command;

#[test]
fn e2e_bd_264_wording_corpus() {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let repo_root = manifest_dir
        .parent()
        .expect("xtask crate sits directly under the repository root");
    let script = repo_root.join("tests/e2e/bd-264-wording-corpus.sh");
    assert!(script.is_file(), "missing BD-264 e2e script at {}", script.display());

    let log_path = std::env::temp_dir().join(format!(
        "fpline-e2e-bd-264-{}.ndjson",
        std::process::id()
    ));

    let output = Command::new("bash")
        .arg(&script)
        .arg(&log_path)
        .current_dir(repo_root)
        .env("XTASK_BIN", env!("CARGO_BIN_EXE_xtask"))
        .output()
        .expect("failed to launch bash for BD-264 e2e script");

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success(),
        "BD-264 e2e script failed ({}):\nstdout: {stdout}\nstderr: {stderr}",
        output.status
    );
    assert!(
        stdout.contains("\"log_digest\":\"blake3:") && stdout.contains("\"trace_digest\":\"blake3:"),
        "BD-264 e2e summary must cite both log_digest and trace_digest; stdout={stdout}"
    );

    let (pass_count, total_lines) = common::assert_testlog_pass(&log_path);
    assert!(
        pass_count >= 11 && total_lines >= 13,
        "expected >= 11 passed BD-264 steps, got pass={pass_count}, lines={total_lines}"
    );

    let log_text = fs::read_to_string(&log_path)
        .expect("BD-264 e2e script must emit a readable FMT-TESTLOG-1 NDJSON log");
    for required_step in [
        "\"step\":\"validate_v1_pre_review\"",
        "\"step\":\"strict_refuses_pending_review\"",
        "\"step\":\"validate_reviewed_strict_ok\"",
        "\"step\":\"fault_duplicate_pair_id\"",
        "\"step\":\"fault_retired_flag_alias\"",
        "\"step\":\"fault_wrong_code\"",
        "\"step\":\"fault_self_review\"",
        "\"step\":\"fault_reviewer_is_bd019_impl\"",
        "\"step\":\"fault_real_pipeline_name\"",
        "\"step\":\"fault_in_place_mutation\"",
        "\"step\":\"fault_150_pair_control\"",
    ] {
        assert!(
            log_text.contains(required_step),
            "BD-264 log missing required step {required_step}"
        );
    }
    let _ = fs::remove_file(&log_path);
}
