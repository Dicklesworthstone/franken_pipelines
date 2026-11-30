#![forbid(unsafe_code)]

//! Cargo integration test wrapper for `tests/e2e/bd-003-layers-scope.sh` (BD-003, GATE-SCOPE-01).
//!
//! Runs the BD-003 end-to-end script on the build worker with `XTASK_BIN` pointed at
//! Cargo's freshly built `xtask` executable (`CARGO_BIN_EXE_xtask`), verifying clean M0
//! profiles, every seeded violation fixture, clean restoration, and PR7 FMT-TESTLOG-1
//! (`fpline.testlog/1`) 24-key completeness and log/trace digests.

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

    let log_path = std::env::temp_dir().join(format!(
        "fpline-e2e-bd-003-{}.ndjson",
        std::process::id()
    ));

    let output = Command::new("bash")
        .arg(&script)
        .arg(&log_path)
        .current_dir(repo_root)
        .env("XTASK_BIN", env!("CARGO_BIN_EXE_xtask"))
        .output()
        .expect("failed to launch bash for BD-003 e2e script");

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success(),
        "BD-003 e2e script failed ({}):\nstdout: {stdout}\nstderr: {stderr}",
        output.status
    );
    assert!(
        stdout.contains("\"log_digest\":\"blake3:") && stdout.contains("\"trace_digest\":\"blake3:"),
        "BD-003 e2e summary must cite both log_digest and trace_digest; stdout={stdout}"
    );

    let log_text = fs::read_to_string(&log_path)
        .expect("BD-003 e2e script must emit a readable FMT-TESTLOG-1 NDJSON log");
    let lines: Vec<&str> = log_text.lines().collect();
    // run.start + 1 pin/template check + 4 clean + 12 seeded mutations + 4 restored clean + run.end = 23 records
    assert!(
        lines.len() >= 23,
        "expected >= 23 FMT-TESTLOG-1 records, got {}",
        lines.len()
    );
    for (idx, line) in lines.iter().enumerate() {
        for required_key in [
            "\"schema\":\"fpline.testlog/1\"",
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
    assert!(
        lines[0].contains("\"step\":\"run.start\""),
        "first NDJSON record must be run.start"
    );
    let last = lines[lines.len() - 1];
    assert!(
        last.contains("\"step\":\"run.end\"") && last.contains("\"verdict\":\"PASS\""),
        "final NDJSON record must be run.end with PASS verdict; got: {last}"
    );
    assert!(
        last.contains("\"not_run\":{\"t\":\"int\",\"v\":\"0\"}")
            && !last.contains("\"pass\":{\"t\":\"int\",\"v\":\"0\"}"),
        "run.end must record not_run == 0 and pass > 0; got: {last}"
    );
    for (idx, line) in lines.iter().enumerate() {
        assert!(
            line.contains("\"verdict\":\"PASS\"") || line.contains("\"verdict\":\"FAIL\""),
            "seq {idx} must carry explicit PASS/FAIL verdict (never missing or NOT-RUN): {line}"
        );
    }
}
