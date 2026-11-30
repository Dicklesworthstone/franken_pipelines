#![forbid(unsafe_code)]

//! Cargo integration test wrapper for `tests/e2e/bd-004-check-deps.sh`.
//!
//! Runs the BD-004 end-to-end script on the remote rch worker with `XTASK_BIN`
//! pointed at Cargo's freshly built `xtask` executable (`CARGO_BIN_EXE_xtask`),
//! avoiding any local compilation on macOS and asserting both exit success and
//! FMT-TESTLOG-1 NDJSON record completeness.

use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};

#[test]
fn e2e_bd_004_check_deps() {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let repo_root = manifest_dir
        .parent()
        .expect("xtask crate must reside directly under repository root");
    let script = repo_root.join("tests/e2e/bd-004-check-deps.sh");
    assert!(
        script.is_file(),
        "expected BD-004 e2e script at {}",
        script.display()
    );

    let log_out = std::env::temp_dir().join(format!(
        "fpline-e2e-bd-004-{}.ndjson",
        std::process::id()
    ));

    let status = Command::new("bash")
        .arg(&script)
        .current_dir(repo_root)
        .env("XTASK_BIN", env!("CARGO_BIN_EXE_xtask"))
        .env("FPLINE_TESTLOG_OUT", &log_out)
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit())
        .status()
        .expect("failed to execute tests/e2e/bd-004-check-deps.sh");

    assert!(
        status.success(),
        "tests/e2e/bd-004-check-deps.sh exited with {status} (log: {})",
        log_out.display()
    );

    let log_text = fs::read_to_string(&log_out)
        .expect("BD-004 e2e script must write a readable FMT-TESTLOG-1 NDJSON log");
    let lines: Vec<&str> = log_text.lines().collect();
    assert!(
        lines.len() >= 25,
        "expected >= 25 FMT-TESTLOG-1 NDJSON lines (run.start + steps + run.end), got {}",
        lines.len()
    );
    assert!(
        lines[0].contains("\"schema\":\"fpline.testlog/1\"")
            && lines[0].contains("\"step\":\"run.start\""),
        "first record must be fpline.testlog/1 run.start"
    );
    let last = lines[lines.len() - 1];
    assert!(
        last.contains("\"step\":\"run.end\"") && last.contains("\"fail\":\"0\""),
        "final record must be run.end with zero failures, got: {last}"
    );
    assert!(
        log_text.contains("\"step\":\"fault.second_asupersync_501\"")
            && log_text.contains("\"code\":\"FPLINE-REF-501\""),
        "log must record the FPLINE-REF-501 refusal step"
    );
    assert!(
        log_text.contains("\"step\":\"fault.cargo_deny_wrong_arg_order\""),
        "log must record the cargo-deny wrong-argument-order negative step"
    );
    assert!(
        log_text.contains("\"step\":\"profile.m0.check_deps\"")
            && log_text.contains("\"step\":\"profile.m0_kill_fsql.check_deps\"")
            && log_text.contains("\"step\":\"fixtures.verify_suite\""),
        "log must record m0, m0-kill-fsql, and fixture verification steps"
    );
}
