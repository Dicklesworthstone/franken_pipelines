#![forbid(unsafe_code)]

//! Cargo integration test wrapper for `tests/e2e/bd_1045.py` (BD-1045).
//!
//! The bead quality check (`planning/tools/beads_check.py`) must read four-digit plan ids and beads without a plan
//! id. The script runs the real tool on constructed exports and on the repository's own export, with Python stdlib
//! only, and writes FMT-TESTLOG-1 NDJSON that `common::assert_testlog_pass` verifies.

mod common;

use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};

#[test]
fn e2e_bd_1045_beads_check_reads_four_digit_ids() {
    let repo_root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask crate must reside directly under repository root");
    let script = repo_root.join("tests/e2e/bd_1045.py");
    assert!(script.is_file(), "expected BD-1045 e2e script at {}", script.display());

    let log_out = common::external_temp_dir(repo_root)
        .join(format!("fpline-e2e-bd-1045-{}.ndjson", std::process::id()));
    let status = Command::new("python3")
        .arg(&script)
        .current_dir(repo_root)
        .env("FPLINE_TESTLOG_OUT", &log_out)
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit())
        .status()
        .expect("python3 is required to run tests/e2e/bd_1045.py");
    assert!(
        status.success(),
        "tests/e2e/bd_1045.py exited with {status} (log: {})\nNon-PASS steps:\n{}",
        log_out.display(),
        common::format_non_pass_steps(&log_out)
    );

    let (pass_count, total_lines) = common::assert_testlog_pass(&log_out);
    assert!(
        pass_count >= 9 && total_lines >= 11,
        "expected >= 9 passed BD-1045 steps (>= 11 records), got pass={pass_count}, lines={total_lines}"
    );
    let log_text = fs::read_to_string(&log_out).expect("BD-1045 e2e script must write its NDJSON log");
    for step in [
        "unit.suite",
        "golden.constructed",
        "negative.unnamed_upstream_without_plan_id",
        "negative.unknown_four_digit_reference",
        "negative.four_digit_missing_sections",
        "negative.second_bead_without_plan_id",
        "metamorphic.renumber",
        "metamorphic.reorder",
        "live.export",
    ] {
        assert!(log_text.contains(&format!("\"step\":\"{step}\"")), "BD-1045 log is missing step {step}");
    }
}
