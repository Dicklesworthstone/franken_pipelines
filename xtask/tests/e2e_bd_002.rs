#![forbid(unsafe_code)]

//! Cargo integration test wrapper for `tests/e2e/bd-002-contract-budgets.sh`.
//!
//! Runs the BD-002 end-to-end script on the remote build worker with `XTASK_BIN`
//! pointed at Cargo's freshly built `xtask` executable (`CARGO_BIN_EXE_xtask`),
//! so no local compilation is required and the script verifies the real binary.

use std::fs;
use std::path::Path;
use std::process::Command;

#[test]
fn e2e_bd_002_contract_budgets() {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let repo_root = manifest_dir
        .parent()
        .expect("xtask crate sits directly under the repository root");
    let script = repo_root.join("tests/e2e/bd-002-contract-budgets.sh");
    assert!(
        script.is_file(),
        "missing BD-002 e2e script at {}",
        script.display()
    );

    let log_path = std::env::temp_dir().join(format!(
        "fpline-e2e-bd-002-{}.ndjson",
        std::process::id()
    ));

    let status = Command::new("bash")
        .arg(&script)
        .arg(&log_path)
        .current_dir(repo_root)
        .env("XTASK_BIN", env!("CARGO_BIN_EXE_xtask"))
        .status()
        .expect("failed to launch bash for BD-002 e2e script");

    assert!(
        status.success(),
        "BD-002 e2e script failed with status {status} (log: {})",
        log_path.display()
    );

    let log_text = fs::read_to_string(&log_path)
        .expect("BD-002 e2e script must emit a readable FMT-TESTLOG-1 NDJSON log");
    let lines: Vec<&str> = log_text.lines().collect();
    assert!(
        lines.len() >= 11,
        "expected >= 11 FMT-TESTLOG-1 records (run.start + 9 steps + run.end), got {}",
        lines.len()
    );
    assert!(
        lines[0].contains("\"step\":\"run.start\""),
        "first NDJSON record must be run.start"
    );
    assert!(
        lines[lines.len() - 1].contains("\"step\":\"run.end\"")
            && lines[lines.len() - 1].contains("\"verdict\":\"PASS\""),
        "final NDJSON record must be run.end with PASS verdict"
    );
}
