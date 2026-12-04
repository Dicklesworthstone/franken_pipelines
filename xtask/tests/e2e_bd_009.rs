#![forbid(unsafe_code)]

//! Cargo integration test wrapper for BD-009 (`planning/tools/plan_lint.py`
//! and `tests/e2e/bd-009-plan-lint.sh`, closing GATE-PLAN-LINT-01 at M0).
//!
//! Keeps `plan_lint.py` pure Python stdlib (+0 non-test LOC in `xtask/src`)
//! while ensuring central `cargo test -p xtask` executes both the built-in
//! unit/property/golden/negative `--self-test` suite and the FMT-TESTLOG-1
//! end-to-end verification script.

mod common;

use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};

#[test]
fn plan_lint_self_test_and_fixtures_pass() {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let repo_root = manifest_dir
        .parent()
        .expect("xtask crate sits directly under repository root");
    let script = repo_root.join("planning/tools/plan_lint.py");
    assert!(
        script.is_file(),
        "missing BD-009 linter at {}",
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
        .expect("failed to launch python3 for plan_lint.py --self-test");

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success(),
        "plan_lint.py --self-test failed ({}):\nstdout: {stdout}\nstderr: {stderr}",
        output.status
    );
    assert!(
        stdout.contains("\"check\":\"plan_lint.self_test\""),
        "plan_lint.py --self-test missing check field: {stdout}"
    );
    assert!(
        stdout.contains("\"verdict\":\"PASS\""),
        "plan_lint.py --self-test missing verdict=PASS: {stdout}"
    );
    assert!(
        stdout.contains("\"cases_failed\":0"),
        "plan_lint.py --self-test reported non-zero cases_failed: {stdout}"
    );
    assert!(
        stdout.contains("\"cases_passed\":51"),
        "plan_lint.py --self-test expected cases_passed=51: {stdout}"
    );
    for case in [
        "mutation.lmeaning_source_denominator",
        "mutation.live_owner_inventory",
        "mutation.historical_parity_input_substitution",
        "case.parity_pr4_known_answer",
        "case.parity_pr4_l8_07_clean",
        "ci.dsr_aggregate_bypass_negatives",
        "ci.dsr_required_steps_and_receipts",
    ] {
        assert!(stdout.contains(case), "plan_lint.py --self-test did not run {case}: {stdout}");
    }
}

#[test]
fn e2e_bd_009_plan_lint() {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let repo_root = manifest_dir
        .parent()
        .expect("xtask crate sits directly under repository root");
    let script = repo_root.join("tests/e2e/bd-009-plan-lint.sh");
    assert!(
        script.is_file(),
        "expected BD-009 e2e script at {}",
        script.display()
    );

    let log_out = std::env::temp_dir().join(format!(
        "fpline-e2e-bd-009-{}.ndjson",
        std::process::id()
    ));

    let status = Command::new("bash")
        .arg(&script)
        .current_dir(repo_root)
        .env("FPLINE_TESTLOG_OUT", &log_out)
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit())
        .status()
        .expect("failed to execute tests/e2e/bd-009-plan-lint.sh");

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
            "tests/e2e/bd-009-plan-lint.sh exited with {status} (log: {}):\n{diag}",
            log_out.display()
        );
    }

    let (pass_count, total_lines) = common::assert_testlog_pass(&log_out);
    assert!(
        pass_count >= 49 && total_lines >= 51,
        "expected >= 49 passed BD-009 steps (>= 51 records), got pass={pass_count}, lines={total_lines}"
    );

    let log_text = fs::read_to_string(&log_out)
        .expect("BD-009 e2e script must write a readable FMT-TESTLOG-1 NDJSON log");
    for required in [
        "\"gate\":\"GATE-PLAN-LINT-01\"",
        "\"step\":\"fixtures.verify_golden_pins\"",
        "\"step\":\"lint.assembled_plan_bootstrap\"",
        "\"step\":\"lint.live_docs_clean\"",
        "\"step\":\"lint.live_draft_parts_and_spine_clean\"",
        "\"step\":\"lint.owner_repeat_ok\"",
        "\"step\":\"lint.parity_clean\"",
        "\"step\":\"mutation.bad_refusal\"",
        "\"step\":\"mutation.tombstone\"",
        "\"step\":\"mutation.bad_verb\"",
        "\"step\":\"mutation.bad_crate\"",
        "\"step\":\"mutation.bad_flag\"",
        "\"step\":\"mutation.meaning_pair_without_decision\"",
        "\"step\":\"mutation.meaning_pair_merged_138_605\"",
        "\"step\":\"mutation.meaning_pair_missing_date\"",
        "\"step\":\"mutation.edited_generated_block\"",
        "\"step\":\"mutation.owner_drift\"",
        "\"step\":\"mutation.suppression_blocked\"",
        "\"step\":\"mutation.bootstrap_provenance_only\"",
        "\"step\":\"mutation.bootstrap_625_exit_drift\"",
        "\"step\":\"mutation.bootstrap_711_name_drift\"",
        "\"step\":\"mutation.stale_704_name\"",
        "\"step\":\"mutation.parity_five_defects_current_inputs\"",
        "\"step\":\"mutation.parity_pr4_known_answer\"",
        "\"step\":\"lint.parity_pr4_l8_07_clean\"",
        "\"step\":\"mutation.malformed_registry_exits_2\"",
        "\"step\":\"lint.toml_source_assembled_plan_clean\"",
        "\"step\":\"lint.auto_switch_toml_source\"",
        "\"step\":\"mutation.tariff_hazard_missing_221\"",
        "\"step\":\"mutation.tariff_hazard_verb_601\"",
        "\"step\":\"mutation.sec76_case_heading_625_drift\"",
        "\"step\":\"mutation.sec76_unparseable_heading\"",
        "\"step\":\"mutation.bootstrap_tariff_hazard_no_221\"",
        "\"step\":\"mutation.toml_tariff_hazard_omitted_refusals\"",
        "\"step\":\"mutation.registry_duplicate_code_625\"",
        "\"step\":\"mutation.meaning_pair_missing_parents\"",
        "\"step\":\"mutation.meaning_pair_tbd_undecided\"",
        "\"step\":\"mutation.meaning_pair_no_decision_verb\"",
        "\"step\":\"mutation.fence_four_backtick_nested\"",
        "\"step\":\"mutation.bad_flag_invented_claim\"",
        "\"step\":\"mutation.bad_verb_bypasses\"",
        "\"step\":\"mutation.owner_drift_pointer_and_unclosed\"",
        "\"step\":\"mutation.partial_toml_registry_set\"",
        "\"step\":\"renderer.double_render_and_lint_clean\"",
        "\"step\":\"mutation.renderer_reports_success_without_writing\"",
        "\"step\":\"lint.scope_classification_clean\"",
        "\"step\":\"mutation.scope_unclassified_file\"",
        "\"step\":\"ci.dsr_plan_lint_wiring\"",
        "\"step\":\"mutation.dsr_bypass_guards\"",
        "\"step\":\"mutation.dsr_empty_inventory\"",
    ] {
        assert!(
            log_text.contains(required),
            "BD-009 e2e log missing required marker {required}"
        );
    }
    let scope_record = log_text
        .lines()
        .find(|line| line.contains("\"step\":\"lint.scope_classification_clean\""))
        .expect("scope classification record");
    for field in ["overlapping_count", "unclassified_count"] {
        let observed_zero = format!("\"{field}\":{{\"t\":\"int\",\"v\":\"0\"}}");
        assert!(
            scope_record.contains(&observed_zero),
            "scope receipt must preserve the measured zero for {field}"
        );
    }
}
