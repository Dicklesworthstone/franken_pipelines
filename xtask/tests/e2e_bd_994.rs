#![forbid(unsafe_code)]

mod common;

use std::{path::Path, process::Command};

#[test]
fn contract_examples_and_aggregate_inputs() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let log = common::external_temp_dir(root)
        .join(format!("fpline-bd-994-{}.ndjson", std::process::id()));
    let status = Command::new("bash")
        .arg("tests/e2e/bd-994.sh")
        .current_dir(root)
        .env("XTASK_BIN", env!("CARGO_BIN_EXE_xtask"))
        .env("FPLINE_TESTLOG_OUT", &log)
        .status()
        .expect("run the BD-994 contract examples");
    assert!(
        status.success(),
        "{status}: {}",
        common::format_non_pass_steps(&log)
    );
    let (passed, lines) = common::assert_testlog_pass(&log);
    assert_eq!((passed, lines), (24, 26));
    let raw = std::fs::read_to_string(log).unwrap();
    let rows: Vec<_> = raw
        .lines()
        .map(|line| common::json::parse(line).unwrap())
        .collect();
    for row in &rows {
        assert_eq!(
            row.get("bead").and_then(common::json::Json::as_str),
            Some("BD-994")
        );
    }
    let steps: Vec<_> = rows
        .iter()
        .map(|row| row.get("step").unwrap().as_str().unwrap())
        .collect();
    assert_eq!(
        steps,
        [
            "run.start",
            "example.books",
            "example.authz",
            "example.cli",
            "example.service",
            "example.prover",
            "mutation.books",
            "mutation.authz",
            "mutation.cli",
            "mutation.service",
            "mutation.prover",
            "mutation.combined",
            "mutation.expansion.key_world",
            "mutation.expansion.key_hash",
            "mutation.expansion.key_time",
            "mutation.expansion.ingest_hash",
            "mutation.expansion.ingest_time",
            "mutation.expansion.ingest_key",
            "mutation.expansion.survey_cut",
            "names",
            "scope",
            "primary",
            "draft",
            "self_test",
            "bd009",
            "run.end",
        ]
    );
}
