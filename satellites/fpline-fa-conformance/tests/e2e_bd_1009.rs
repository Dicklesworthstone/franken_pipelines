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
        // tracker_activity verifies the operator's FPLINE_FA_COMPILER
        // example against FPLINE_FA_COMPILER_BLAKE3 before launching it.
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
    let mut comparison: Option<(&str, Vec<&str>)> = None;
    let mut sources = 0;
    for row in &records {
        trace.extend(row.encode_trace_line().unwrap());
        assert_eq!(row.get("verdict").and_then(Value::as_str), Some("PASS"));
        if let Some(exec @ Value::Object(_)) = row.get("exec") {
            let name = row.get("step").and_then(Value::as_str).unwrap();
            let Some(Value::Array(args)) = exec.get("argv") else {
                panic!("missing command")
            };
            let args: Vec<_> = args.iter().map(|arg| arg.as_str().unwrap()).collect();
            if let Some(parent) = name.strip_suffix("_source") {
                let (step, base) = comparison.take().expect("source without controls");
                assert_eq!(step, parent);
                let (file, source_base) = args.split_last().unwrap();
                assert_eq!(*file, "--file=fuel.csv");
                assert_eq!(source_base, base.as_slice());
                sources += 1;
            } else {
                assert!(comparison.is_none(), "missing source selector");
                calls.push(name);
                if let Some(i) = args.iter().position(|&arg| arg == "--controls") {
                    assert_eq!(args[i - 4], "--expect-manifest");
                    assert_eq!(args[i - 2], "--expect-units");
                    assert_eq!(args[i + 2], "--expect-controls");
                    if !matches!(name, "hash" | "overlap") {
                        comparison = Some((name, args[..i].to_vec()));
                    }
                }
            }
            if row.get("decision").and_then(Value::as_str) == Some("refused") {
                refused.push(name);
            }
        }
    }
    assert!(comparison.is_none());
    assert_eq!(sources, 19);
    assert_eq!(
        field("trace_digest"),
        format!("blake3:{}", hash(&trace).to_hex())
    );
    assert_eq!(
        calls,
        [
            "compile",
            "original",
            "wrong_digest",
            "wrong_rows",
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
            "permuted",
            "duplicate",
            "duplicate_pair",
            "duplicate_moved",
            "partial",
            "empty",
            "double_reversal",
            "lost_correction",
            "side",
            "dated",
            "hash",
            "overlap"
        ]
    );
    // Gross totals still match on missing source rows, swaps and within-month date edits.
    // The separate source comparison must refuse each of them.
    assert_eq!(
        refused,
        [
            "wrong_digest",
            "wrong_rows",
            "removed",
            "churn",
            "missing",
            "skipped",
            "repeated",
            "entity",
            "unit",
            "swapped",
            "mixed",
            "duplicate",
            "duplicate_pair",
            "duplicate_moved",
            "partial",
            "empty",
            "double_reversal",
            "lost_correction",
            "side",
            "dated",
            "hash",
            "overlap"
        ]
    );
    // Each pinned FA file changed, then missing. Refused before the reader starts.
    assert!(
        records
            .iter()
            .any(|r| r.get("step").and_then(Value::as_str) == Some("changed_reader"))
    );
    assert_eq!(records.len(), 2 + calls.len() + sources + 24);
}
