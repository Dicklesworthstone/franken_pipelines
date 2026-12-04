#![forbid(unsafe_code)]

//! Cargo integration test wrapper for `tests/e2e/bd-008-ci-lanes.sh` (BD-008, PO-NUM-3, BDF-010).
//!
//! Runs the BD-008 end-to-end script with `XTASK_BIN` pointed at Cargo's freshly built `xtask`
//! executable (`CARGO_BIN_EXE_xtask`), validating all four determinism lanes (L1-L4), repeatable
//! BD-001 target scaffold checks, BDF-010 receipt emission/aggregation, all 10 ADRs against
//! golden rulings, roster-first refusal, seeded L3 failure propagation, and FMT-TESTLOG-1
//! (`fpline.testlog/1`) compliance via `common::assert_testlog_pass`.

mod common;

use std::fs;
use std::path::Path;
use std::process::Command;

#[test]
fn e2e_bd_008_ci_lanes() {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let repo_root = manifest_dir
        .parent()
        .expect("xtask crate sits directly under the repository root");
    let script = repo_root.join("tests/e2e/bd-008-ci-lanes.sh");
    assert!(
        script.is_file(),
        "missing BD-008 e2e script at {}",
        script.display()
    );

    let log_path = std::env::temp_dir().join(format!(
        "fpline-e2e-bd-008-{}.ndjson",
        std::process::id()
    ));

    let output = Command::new("bash")
        .arg(&script)
        .arg(&log_path)
        .current_dir(repo_root)
        .env("XTASK_BIN", env!("CARGO_BIN_EXE_xtask"))
        .output()
        .expect("failed to launch bash for BD-008 e2e script");

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    if !output.status.success() {
        let failing_steps = common::format_non_pass_steps(&log_path);
        let _ = fs::remove_file(&log_path);
        assert!(
            output.status.success(),
            "BD-008 e2e script failed ({}):\nnon-PASS steps:\n{failing_steps}\nstdout: {stdout}\nstderr: {stderr}",
            output.status
        );
    }
    assert!(
        stdout.contains("\"log_digest\":\"blake3:") && stdout.contains("\"trace_digest\":\"blake3:"),
        "BD-008 e2e summary must cite both log_digest and trace_digest; stdout={stdout}"
    );

    let (pass_count, total_lines) = common::assert_testlog_pass(&log_path);
    // 3 live/fixture/ADR + 8 lane scaffold/emit + 3 agg/metamorphic + 25 negative/mutation = 39 steps (+ run.start/run.end = 41)
    assert!(
        pass_count >= 39 && total_lines >= 41,
        "expected >= 39 passed BD-008 steps (>= 41 records), got pass={pass_count}, lines={total_lines}"
    );

    let log_text = fs::read_to_string(&log_path)
        .expect("BD-008 e2e script must emit a readable FMT-TESTLOG-1 NDJSON log");
    for required_step in [
        "\"step\":\"mutation.emit_rejects_not_run\"",
        "\"step\":\"mutation.emit_rejects_missing_plan\"",
        "\"step\":\"mutation.emit_rejects_absent_resolved_profiles\"",
        "\"step\":\"mutation.ka_sub_12_divergence_blocks_aggregate\"",
        "\"step\":\"mutation.derived_covered_fsqlite_core_blocks_unlisted\"",
        "\"step\":\"mutation.check_matrix_missing_workflow\"",
        "\"step\":\"mutation.noop_dsr_driver\"",
        "\"step\":\"mutation.missing_dsr_driver\"",
        "\"step\":\"mutation.wf_cargo_deny_env_only\"",
        "\"step\":\"mutation.wf_missing_needs_result\"",
        "\"step\":\"mutation.wf_fixture_in_live_ci\"",
        "\"step\":\"mutation.adr_lead_05_non_305\"",
        "\"step\":\"mutation.adr_lead_05_no_ded_clause\"",
        "\"step\":\"mutation.adr_rng_01_shared_key\"",
    ] {
        assert!(
            log_text.contains(required_step),
            "BD-008 e2e log missing required REVIEW-falsepass-3 step {required_step}"
        );
    }
    let ref_prefix = ["FPLINE", "REF", ""].join("-");
    for (idx, line) in log_text.lines().enumerate() {
        for required_key in [
            "\"bead\":\"BD-008\"",
            "\"seed\":{\"kind\":",
            "\"inputs\":{",
            "\"inputs_digest\":\"blake3:",
            "\"decision\":",
            "\"refusal\":",
            "\"fault\":",
        ] {
            assert!(
                line.contains(required_key),
                "seq {idx} missing required FMT-TESTLOG-1 fragment `{required_key}`: {line}"
            );
        }
        assert!(
            !line.contains("\"seed_commitment\""),
            "seq {idx} must not contain deprecated top-level seed_commitment"
        );
        assert!(
            !line.contains(&ref_prefix),
            "seq {idx} must not emit product refusal codes for BD-008 CI diagnostics"
        );
    }
    let _ = fs::remove_file(&log_path);
}
