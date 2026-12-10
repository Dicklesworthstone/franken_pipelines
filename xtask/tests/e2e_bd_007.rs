#![forbid(unsafe_code)]

//! Cargo integration test wrapper for `tests/e2e/bd-007-flags-claims.sh` (BD-007, GATE-CORE-02/M0/static, GATE-UNITS-01).
//!
//! Runs the BD-007 end-to-end script on the remote build worker with `XTASK_BIN`
//! pointed at Cargo's freshly built `xtask` executable (`CARGO_BIN_EXE_xtask`),
//! verifying all ten D-02 hard-false flags, retired aliases, SimAct boundaries,
//! K/E bare-float public signatures, dimensionless exemptions, bootstrap parity/drift,
//! and PR2 stage negative controls via the shared `common::assert_testlog_pass` helper.

mod common;

use std::fs;
use std::io::{self, Write};
use std::path::Path;
use std::process::Command;

#[test]
fn e2e_bd_007_flags_claims() {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let repo_root = manifest_dir
        .parent()
        .expect("xtask crate sits directly under the repository root");
    let script = repo_root.join("tests/e2e/bd-007-flags-claims.sh");
    assert!(
        script.is_file(),
        "missing BD-007 e2e script at {}",
        script.display()
    );

    let external_temp = common::external_temp_dir(repo_root);
    let log_path = external_temp.join(format!(
        "fpline-e2e-bd-007-{}.ndjson",
        std::process::id()
    ));

    let output = Command::new("bash")
        .arg(&script)
        .arg(&log_path)
        .current_dir(repo_root)
        .env("TMPDIR", &external_temp)
        .env("XTASK_BIN", env!("CARGO_BIN_EXE_xtask"))
        .output()
        .expect("failed to launch bash for BD-007 e2e script");

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success(),
        "BD-007 e2e script failed ({}):\nnon-PASS steps:\n{}\nstdout: {stdout}\nstderr: {stderr}",
        output.status,
        common::format_non_pass_steps(&log_path)
    );
    assert!(
        stdout.contains("\"log_digest\":\"blake3:") && stdout.contains("\"trace_digest\":\"blake3:"),
        "BD-007 e2e summary must cite both log_digest and trace_digest; stdout={stdout}"
    );
    io::stdout().write_all(&output.stdout).expect("print BD-007 receipt summary to the central test log");

    let (pass_count, total_lines) = common::assert_testlog_pass(&log_path);
    // run.start + 5 clean/pin/positive + 10 manifest mutations + 2 ten-flag/drift
    // + 4 F7.1/F7.3/F7.4/F7.5 checks + 5 stage checks + run.end = 28 records
    assert!(
        pass_count >= 26 && total_lines >= 28,
        "expected >= 26 passed BD-007 steps (>= 28 records), got pass={pass_count}, lines={total_lines}"
    );

    let log_text = fs::read_to_string(&log_path)
        .expect("BD-007 e2e script must emit a readable FMT-TESTLOG-1 NDJSON log");
    for (idx, line) in log_text.lines().enumerate() {
        for required_key in [
            "\"bead\":\"BD-007\"",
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
            "seq {idx} must not emit product FPLINE-REF-* refusal codes for BD-007 CI checks"
        );
    }
    let _ = fs::remove_file(&log_path);
}
