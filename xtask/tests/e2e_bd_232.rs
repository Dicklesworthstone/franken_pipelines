mod common;

use std::path::Path;
use std::process::{Command, Stdio};

#[test]
fn e2e_bd_232_bootstrap_capture_loopback() {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let repo_root = manifest_dir
        .parent()
        .expect("xtask crate must reside under repository root");
    let script = repo_root.join("tests/e2e/bootstrap_capture");
    assert!(
        script.is_file(),
        "expected BD-232 e2e script at {}",
        script.display()
    );

    let log_out = std::env::temp_dir().join(format!(
        "fpline-e2e-bd232-{}.ndjson",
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
        .expect("failed to execute tests/e2e/bootstrap_capture");

    assert!(
        status.success(),
        "tests/e2e/bootstrap_capture exited with {status}"
    );
    let (pass_count, line_count) = common::assert_testlog_pass(&log_out);
    assert!(
        pass_count >= 18 && line_count >= 20,
        "BD-232 e2e must record all expected passing steps (got pass={pass_count}, lines={line_count})"
    );
    let _ = std::fs::remove_file(&log_out);
}
