#![forbid(unsafe_code)]

//! Cargo integration test wrapper for `tests/e2e/bd-005-stack-lock-cx.sh`.
//!
//! Runs the BD-005 end-to-end script on the remote rch worker with `XTASK_BIN`
//! set to `env!("CARGO_BIN_EXE_xtask")`, verifying exit success and the emitted
//! FMT-TESTLOG-1 (`fpline.testlog/1`) NDJSON log through shared `common::assert_testlog_pass`.

mod common;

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

    let (pass_count, total_lines) = common::assert_testlog_pass(&log_out);
    assert!(
        pass_count >= 27 && total_lines >= 29,
        "expected >= 27 passed BD-005 steps (>= 29 records), got pass={pass_count}, lines={total_lines}"
    );

    let log_text = fs::read_to_string(&log_out)
        .expect("BD-005 e2e script must write a readable FMT-TESTLOG-1 NDJSON log");
    for required in [
        "\"code\":\"FPLINE-REF-500\"",
        "\"code\":\"FPLINE-REF-501\"",
        "\"code\":\"FPLINE-REF-502\"",
        "\"code\":\"FPLINE-REF-507\"",
        "\"code\":\"FPLINE-REF-509\"",
        "\"step\":\"slo.sub_05_combined_budget\"",
        "\"step\":\"profile.m0_kill_fsql.verify\"",
        "\"step\":\"fixtures.verify_suite\"",
        "\"step\":\"mutation.cx_metadata_second_identity_501\"",
    ] {
        assert!(
            log_text.contains(required),
            "BD-005 testlog missing required marker {required}"
        );
    }
    let _ = fs::remove_file(&log_out);
}
