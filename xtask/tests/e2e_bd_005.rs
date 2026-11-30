#![forbid(unsafe_code)]

//! Cargo integration test wrapper for `tests/e2e/bd-005-stack-lock-cx.sh`.
//!
//! Runs the BD-005 end-to-end script on the remote rch worker with `XTASK_BIN`
//! set to `env!("CARGO_BIN_EXE_xtask")`, verifying exit success and the emitted
//! FMT-TESTLOG-1 (`fpline.testlog/1`) NDJSON log.

use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};

#[test]
fn e2e_bd_005_stack_lock_cx() {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let repo_root = manifest_dir
        .parent()
        .expect("xtask crate must reside directly under repository root");
    let script = repo_root.join("tests/e2e/bd-005-stack-lock-cx.sh");
    assert!(
        script.is_file(),
        "expected BD-005 e2e script at {}",
        script.display()
    );

    let log_out = std::env::temp_dir().join(format!(
        "fpline-e2e-bd-005-{}.ndjson",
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
        .expect("failed to execute tests/e2e/bd-005-stack-lock-cx.sh");

    assert!(
        status.success(),
        "tests/e2e/bd-005-stack-lock-cx.sh exited with {status} (log: {})",
        log_out.display()
    );

    let log_text = fs::read_to_string(&log_out)
        .expect("BD-005 e2e script must write a readable FMT-TESTLOG-1 NDJSON log");
    let lines: Vec<&str> = log_text.lines().collect();
    assert!(
        lines.len() >= 28,
        "expected >= 28 FMT-TESTLOG-1 NDJSON lines (run.start + steps + run.end), got {}",
        lines.len()
    );
    assert!(
        lines[0].contains("\"schema\":\"fpline.testlog/1\"")
            && lines[0].contains("\"step\":\"run.start\""),
        "first record must be fpline.testlog/1 run.start"
    );
    let last = lines[lines.len() - 1];
    assert!(
        last.contains("\"step\":\"run.end\"") && last.contains("\"verdict\":\"PASS\"") && last.contains("\"fail\":\"0\""),
        "final record must be run.end PASS with zero failures, got: {last}"
    );
    for required in [
        "\"code\":\"FPLINE-REF-500\"",
        "\"code\":\"FPLINE-REF-501\"",
        "\"code\":\"FPLINE-REF-502\"",
        "\"code\":\"FPLINE-REF-507\"",
        "\"code\":\"FPLINE-REF-509\"",
        "\"step\":\"slo.sub_05_combined_budget\"",
        "\"step\":\"profile.m0_kill_fsql.verify\"",
        "\"step\":\"fixtures.verify_suite\"",
    ] {
        assert!(
            log_text.contains(required),
            "BD-005 testlog missing required marker {required}"
        );
    }
    let _ = fs::remove_file(&log_out);
}
