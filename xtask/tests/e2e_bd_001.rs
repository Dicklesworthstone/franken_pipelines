use std::path::Path;
use std::process::{Command, Stdio};

#[test]
fn e2e_bd_001_workspace_roster_script() {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let repo_root = manifest_dir
        .parent()
        .expect("xtask crate must reside under repository root");
    let script = repo_root.join("tests/e2e/bd-001-workspace-roster.sh");
    assert!(
        script.is_file(),
        "expected BD-001 e2e script at {}",
        script.display()
    );

    let log_out = std::env::temp_dir().join(format!(
        "fpline-e2e-bd001-{}.ndjson",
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
        .expect("failed to execute tests/e2e/bd-001-workspace-roster.sh");

    assert!(
        status.success(),
        "tests/e2e/bd-001-workspace-roster.sh exited with {status}"
    );
    let log_meta = std::fs::metadata(&log_out)
        .expect("BD-001 e2e script must write FMT-TESTLOG-1 NDJSON log");
    assert!(
        log_meta.len() > 0,
        "BD-001 e2e FMT-TESTLOG-1 NDJSON log must be non-empty"
    );
    let _ = std::fs::remove_file(&log_out);
}
