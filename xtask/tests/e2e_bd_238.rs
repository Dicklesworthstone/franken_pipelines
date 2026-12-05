#![forbid(unsafe_code)]

//! Cargo integration test wrapper for `tests/fault/int_as_matrix.sh` (`BD-238`, `INT-AS-001`).

mod common;

use std::fs;
use std::path::Path;
use std::process::Command;

#[test]
fn e2e_bd_238_int_as_matrix() {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let repo_root = manifest_dir
        .parent()
        .expect("xtask crate sits directly under repository root");
    let script = repo_root.join("tests/fault/int_as_matrix.sh");
    assert!(
        script.is_file(),
        "missing BD-238 fault script at {}",
        script.display()
    );

    let log_path = std::env::temp_dir().join(format!(
        "fpline-e2e-bd-238-{}.ndjson",
        std::process::id()
    ));

    let output = Command::new("bash")
        .arg(&script)
        .arg(&log_path)
        .current_dir(repo_root)
        .env("XTASK_BIN", env!("CARGO_BIN_EXE_xtask"))
        .output()
        .expect("failed to launch bash for BD-238 fault script");

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let failing_lines = fs::read_to_string(&log_path)
        .unwrap_or_default()
        .lines()
        .filter(|l| l.contains("\"verdict\":\"FAIL\""))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        output.status.success(),
        "BD-238 fault script failed ({}):\nstdout: {stdout}\nstderr: {stderr}\nfailing steps:\n{failing_lines}",
        output.status
    );
    assert!(
        stdout.contains("\"log_digest\":\"blake3:") && stdout.contains("\"trace_digest\":\"blake3:"),
        "BD-238 summary must cite both log_digest and trace_digest; stdout={stdout}"
    );

    let (pass_count, total_lines) = common::assert_testlog_pass(&log_path);
    assert!(
        pass_count >= 13 && total_lines >= 15,
        "expected >= 13 passed BD-238 steps, got pass={pass_count}, lines={total_lines}"
    );

    let log_text = fs::read_to_string(&log_path)
        .expect("BD-238 script must emit a readable FMT-TESTLOG-1 NDJSON log");
    for required in [
        "\"bead\":\"BD-238\"",
        "\"gate\":null,\"stage\":null",
        "\"step\":\"profile.m0.resolve\"",
        "\"step\":\"profile.m0_kill_fsql.resolve\"",
        "\"step\":\"fixture.m0.clean_pass\"",
        "\"step\":\"fixture.m0_kill_fsql.clean_pass\"",
        "\"step\":\"seeded.duplicate_identity\"",
        "\"step\":\"seeded.checksum_mismatch\"",
        "\"step\":\"seeded.smol_build_closure\"",
        "\"step\":\"seeded.executor_activation\"",
        "\"step\":\"seeded.fallback_with_fsqlite\"",
        "\"step\":\"seeded.fnx_pre_admission\"",
        "\"step\":\"seeded.workspace_union\"",
        "\"step\":\"seeded.swapped_row_digest\"",
        "\"step\":\"seeded.cx_in_kernel\"",
    ] {
        assert!(
            log_text.contains(required),
            "BD-238 log missing required marker {required}"
        );
    }
}
