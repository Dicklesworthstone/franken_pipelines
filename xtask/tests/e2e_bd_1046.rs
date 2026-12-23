#![forbid(unsafe_code)]

//! Cargo integration test wrapper for `tests/e2e/bd_1046.py` (BD-1046).
//!
//! The README's honest status must agree with the repository files it counts (Cargo.toml workspace members,
//! registries/refusals.toml, registries/gates.toml) and name the plan's M0 date. Planted errors must be caught.

mod common;

use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};

#[test]
fn e2e_bd_1046_readme_status_matches_repository() {
    let repo_root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask crate must reside directly under repository root");
    let script = repo_root.join("tests/e2e/bd_1046.py");
    assert!(script.is_file(), "expected BD-1046 e2e script at {}", script.display());

    let log_out = common::external_temp_dir(repo_root)
        .join(format!("fpline-e2e-bd-1046-{}.ndjson", std::process::id()));
    let status = Command::new("python3")
        .arg(&script)
        .current_dir(repo_root)
        .env("FPLINE_TESTLOG_OUT", &log_out)
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit())
        .status()
        .expect("python3 is required to run tests/e2e/bd_1046.py");
    assert!(
        status.success(),
        "tests/e2e/bd_1046.py exited with {status} (log: {})\nNon-PASS steps:\n{}",
        log_out.display(),
        common::format_non_pass_steps(&log_out)
    );

    let (pass_count, total_lines) = common::assert_testlog_pass(&log_out);
    assert!(
        pass_count >= 4 && total_lines >= 6,
        "expected >= 4 passed BD-1046 steps (>= 6 records), got pass={pass_count}, lines={total_lines}"
    );
    let log_text = fs::read_to_string(&log_out).expect("BD-1046 e2e script must write its NDJSON log");
    for step in [
        "readme.matches_repository",
        "negative.wrong_crate_count",
        "negative.wrong_gate_count",
        "negative.missing_m0_date",
    ] {
        assert!(log_text.contains(&format!("\"step\":\"{step}\"")), "BD-1046 log is missing step {step}");
    }
}
