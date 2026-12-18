//! Required FA source intake test. No FA journal, daemon or main-workspace gate.
#![forbid(unsafe_code)]
use fpline_core::hash::hash;
use fpline_formats::testlog::{self, Value};
use std::{fs, path::Path, process::Command};

#[test]
fn gross_fuel_activity_and_tracker_drilldown() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let output = Command::new("bash")
        .current_dir(&root)
        .arg("tests/e2e/bd_1009.sh")
        .env(
            "FPLINE_FA_COMPILER",
            env!("CARGO_BIN_EXE_fpline-fa-conformance"),
        )
        .output()
        .expect("fuel controls");
    assert!(
        output.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let report = testlog::parse_source_json(&output.stdout).unwrap();
    let field = |k: &str| report.get(k).and_then(Value::as_str).unwrap();
    let bytes = fs::read(root.join(field("log_path"))).unwrap();
    let records = testlog::decode(&bytes).unwrap();
    assert_eq!(field("verdict"), "PASS");
    assert_eq!(
        field("log_digest"),
        format!("blake3:{}", hash(&bytes).to_hex())
    );
    let mut trace = Vec::new();
    let mut calls = Vec::new();
    let mut refused = Vec::new();
    for row in &records {
        trace.extend(row.encode_trace_line().unwrap());
        assert_eq!(row.get("verdict").and_then(Value::as_str), Some("PASS"));
        if matches!(row.get("exec"), Some(Value::Object(_))) {
            let name = row.get("step").and_then(Value::as_str).unwrap();
            calls.push(name);
            if row.get("decision").and_then(Value::as_str) == Some("refused") {
                refused.push(name);
            }
        }
    }
    assert_eq!(
        field("trace_digest"),
        format!("blake3:{}", hash(&trace).to_hex())
    );
    assert_eq!(
        calls,
        [
            "compile",
            "original",
            "removed",
            "churn",
            "drill",
            "missing",
            "skipped",
            "repeated",
            "entity",
            "unit",
            "swapped",
            "mixed",
            "mixed_drill",
            "hash",
            "overlap"
        ]
    );
    // Gross totals still match on skipped, repeated, swapped and mixed.
    // The separate source comparison must refuse each of them.
    assert_eq!(
        refused,
        [
            "removed", "churn", "missing", "skipped", "repeated", "entity", "unit", "swapped",
            "mixed", "hash", "overlap"
        ]
    );
    assert_eq!(records.len(), 2 + calls.len() + 14);
}
