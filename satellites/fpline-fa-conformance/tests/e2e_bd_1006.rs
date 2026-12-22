//! Required isolated FA test. Missing tools or build-manifest pins fail closed.
#![forbid(unsafe_code)]
use fpline_core::hash::hash;
use fpline_formats::testlog::{self, Value};
use std::{path::Path, process::Command};

#[test]
fn signed_month_key_compatibility() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let output = Command::new("bash")
        .current_dir(&root)
        .arg("tests/e2e/bd_1006.sh")
        // posting_keys requires the independently pinned compiler example
        // (FPLINE_FA_COMPILER and FPLINE_FA_COMPILER_BLAKE3) before launch.
        .output()
        .expect("start isolated posting check");
    assert!(
        output.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let report = testlog::parse_source_json(&output.stdout).unwrap();
    let field = |k: &str| report.get(k).and_then(Value::as_str).unwrap();
    assert_eq!(field("verdict"), "PASS");
    let raw = std::fs::read(root.join(field("log_path"))).unwrap();
    let records = testlog::decode(&raw).unwrap();
    let mut trace = Vec::new();
    for record in &records {
        trace.extend(record.encode_trace_line().unwrap());
    }
    assert_eq!(
        field("log_digest"),
        format!("blake3:{}", hash(&raw).to_hex())
    );
    assert_eq!(
        field("trace_digest"),
        format!("blake3:{}", hash(&trace).to_hex())
    );
    let steps = records
        .iter()
        .map(|r| r.get("step").and_then(Value::as_str).unwrap())
        .collect::<Vec<_>>();
    assert_eq!(
        steps,
        [
            "run.start",
            "pins",
            "compile.mixed",
            "feed.bound",
            "post.bound",
            "retry",
            "conflict",
            "lookup.other",
            "replay",
            "run.end"
        ]
    );
    for row in &records[2..records.len() - 1] {
        assert_eq!(row.get("verdict").and_then(Value::as_str), Some("PASS"));
        assert!(matches!(row.get("exec"), Some(Value::Object(_))));
    }
}
