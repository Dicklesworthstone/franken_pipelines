#![forbid(unsafe_code)]

//! Cargo integration test wrapper for BD-385 (`planning/tools/plan_render.py`
//! and `tests/e2e/bd-385-registry-render.sh`).
//!
//! Modeled on `testlog_v1_validator.rs` and `e2e_bd_005.rs`: keeps the renderer
//! completely out of `xtask/src` (pure Python stdlib) while ensuring central
//! `cargo test -p xtask` runs both its self-test suite (unit, property/metamorphic,
//! golden pins, and isolated negatives) and its FMT-TESTLOG-1 e2e script.

mod common;

use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};

#[test]
fn plan_render_self_test_and_fixtures_pass() {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let repo_root = manifest_dir
        .parent()
        .expect("xtask crate sits directly under repository root");
    let script = repo_root.join("planning/tools/plan_render.py");
    assert!(
        script.is_file(),
        "missing BD-385 renderer at {}",
        script.display()
    );

    let output = Command::new("python3")
        .arg(&script)
        .arg("--self-test")
        .arg("--root")
        .arg(repo_root)
        .arg("--json")
        .current_dir(repo_root)
        .output()
        .expect("failed to launch python3 for plan_render.py --self-test");

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success(),
        "plan_render.py --self-test failed ({}):\nstdout: {stdout}\nstderr: {stderr}",
        output.status
    );
    assert!(
        stdout.contains("\"check\":\"plan_render.self_test\"")
            && stdout.contains("\"verdict\":\"PASS\"")
            && stdout.contains("\"cases_failed\":0")
            && stdout.contains("\"cases_passed\":39"),
        "unexpected plan_render.py --self-test output: {stdout}"
    );
}

#[test]
fn e2e_bd_385_registry_render() {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let repo_root = manifest_dir
        .parent()
        .expect("xtask crate sits directly under repository root");
    let script = repo_root.join("tests/e2e/bd-385-registry-render.sh");
    assert!(
        script.is_file(),
        "expected BD-385 e2e script at {}",
        script.display()
    );

    let log_out = std::env::temp_dir().join(format!(
        "fpline-e2e-bd-385-{}.ndjson",
        std::process::id()
    ));

    let status = Command::new("bash")
        .arg(&script)
        .current_dir(repo_root)
        .env("FPLINE_TESTLOG_OUT", &log_out)
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit())
        .status()
        .expect("failed to execute tests/e2e/bd-385-registry-render.sh");

    if !status.success() {
        let diag = fs::read_to_string(&log_out)
            .map(|text| {
                text.lines()
                    .filter(|l| l.contains("\"verdict\":\"FAIL\"") || l.contains("\"verdict\":\"NOT-RUN\""))
                    .collect::<Vec<_>>()
                    .join("\n")
            })
            .unwrap_or_else(|e| format!("<could not read log: {e}>"));
        panic!(
            "tests/e2e/bd-385-registry-render.sh exited with {status} (log: {}):\n{diag}",
            log_out.display()
        );
    }

    let (pass_count, total_lines) = common::assert_testlog_pass(&log_out);
    assert!(
        pass_count >= 19 && total_lines >= 21,
        "expected >= 19 passed BD-385 steps (>= 21 records), got pass={pass_count}, lines={total_lines}"
    );

    let log_text = fs::read_to_string(&log_out)
        .expect("BD-385 e2e script must write a readable FMT-TESTLOG-1 NDJSON log");
    for required in [
        "\"step\":\"fixtures.verify_golden_pins\"",
        "\"step\":\"render.clean_output_run_1\"",
        "\"step\":\"render.clean_output_run_2_reproducible\"",
        "\"step\":\"metamorphic.permuted_input_order\"",
        "\"step\":\"metamorphic.outside_span_prose_invariance\"",
        "\"v\":\"HAND_EDIT_DRIFT\"",
        "\"v\":\"MISSING_REQUIRED_VIEW\"",
        "\"v\":\"MARKER_AMBIGUOUS\"",
        "\"v\":\"MARKER_UNCLOSED\"",
        "\"v\":\"FILTER_SCOPE_MISMATCH\"",
        "\"v\":\"RULE_DRIFT_SAME_ID\"",
        "\"v\":\"DUPLICATE_VIEW_TARGET\"",
        "\"v\":\"ORDER_KEY_MISSING\"",
        "\"v\":\"ORDER_KEY_COLLISION\"",
        "\"step\":\"mutation.omitted_pinned_views_and_destination\"",
        "\"step\":\"selftest.plan_render_full_suite\"",
    ] {
        assert!(
            log_text.contains(required),
            "BD-385 testlog missing required marker {required}"
        );
    }
    let _ = fs::remove_file(&log_out);
}
