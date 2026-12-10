#![forbid(unsafe_code)]

//! Cargo integration test wrapper for `tests/e2e/bd-003-layers-scope.sh` (BD-003, GATE-SCOPE-01).
//!
//! Runs the BD-003 end-to-end script on the build worker with `XTASK_BIN` pointed at
//! Cargo's freshly built `xtask` executable (`CARGO_BIN_EXE_xtask`), verifying clean M0
//! profiles, every seeded violation fixture, clean restoration, and PR7 FMT-TESTLOG-1
//! (`fpline.testlog/1`) via the shared `common::assert_testlog_pass` helper.

mod common;

use std::fs;
use std::path::Path;
use std::process::Command;

#[test]
fn e2e_bd_003_layers_scope() {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let repo_root = manifest_dir
        .parent()
        .expect("xtask crate sits directly under the repository root");
    let script = repo_root.join("tests/e2e/bd-003-layers-scope.sh");
    assert!(
        script.is_file(),
        "missing BD-003 e2e script at {}",
        script.display()
    );

    let external_temp = common::external_temp_dir(repo_root);
    let log_path = external_temp.join(format!(
        "fpline-e2e-bd-003-{}.ndjson",
        std::process::id()
    ));

    let output = Command::new("bash")
        .arg(&script)
        .arg(&log_path)
        .current_dir(repo_root)
        .env("TMPDIR", &external_temp)
        .env("XTASK_BIN", env!("CARGO_BIN_EXE_xtask"))
        .output()
        .expect("failed to launch bash for BD-003 e2e script");

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    if !output.status.success() {
        let failing_steps = common::format_non_pass_steps(&log_path);
        let _ = fs::remove_file(&log_path);
        panic!(
            "BD-003 e2e script failed ({}):\nnon-PASS steps:\n{failing_steps}\nstdout: {stdout}\nstderr: {stderr}",
            output.status
        );
    }
    assert!(
        stdout.contains("\"log_digest\":\"blake3:") && stdout.contains("\"trace_digest\":\"blake3:"),
        "BD-003 e2e summary must cite both log_digest and trace_digest; stdout={stdout}"
    );

    let (pass_count, total_lines) = common::assert_testlog_pass(&log_path);
    assert!(
        pass_count >= 25 && total_lines >= 27,
        "expected >= 25 passed BD-003 steps (>= 27 records), got pass={pass_count}, lines={total_lines}"
    );

    let log_text = fs::read_to_string(&log_path)
        .expect("BD-003 e2e script must emit a readable FMT-TESTLOG-1 NDJSON log");
    for (idx, line) in log_text.lines().enumerate() {
        for required_key in [
            "\"bead\":\"BD-003\"",
            "\"seed\":{\"kind\":",
            "\"inputs\":{",
            "\"inputs_digest\":\"blake3:",
            "\"decision\":",
            "\"refusal\":",
            "\"fault\":",
        ] {
            assert!(
                line.contains(required_key),
                "seq {idx} missing required PR7/FMT-TESTLOG-1 fragment `{required_key}`: {line}"
            );
        }
        assert!(
            !line.contains("\"seed_commitment\""),
            "seq {idx} must not contain deprecated top-level seed_commitment"
        );
        assert!(
            !line.contains("FPLINE-REF-"),
            "seq {idx} must not emit product FPLINE-REF-* refusal codes for BD-003 CI checks"
        );
    }
    let _ = fs::remove_file(&log_path);
}
