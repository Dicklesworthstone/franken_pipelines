//! BD-961 exercises the packaged CLI, daemon and independent tracker audit.
#![cfg(all(feature = "m0", unix))]
#![forbid(unsafe_code)]

use std::path::{Path, PathBuf};
use std::process::Command;
mod gate_inputs;

#[test]
fn release_requires_the_candidate_graph_and_replays_its_checked_digest() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().parent().unwrap();
    let daemon = Path::new(env!("CARGO_BIN_EXE_fplined"));
    let companion = |key: &str, name: &str| {
        let path = std::env::var_os(key).map(PathBuf::from).unwrap_or_else(|| daemon.with_file_name(name));
        assert!(path.is_file(), "provide the same-candidate {name} via {key}");
        path
    };
    let start = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap();
    let dir = std::env::temp_dir().join(format!("bd961-{}-{}", std::process::id(), start.as_nanos()));
    std::fs::create_dir(&dir).expect("fresh BD-961 testlog directory");
    let log = dir.join("publication.ndjson");
    let data = dir.join("node");
    let source = gate_inputs::seed(&data);
    let result = Command::new("bash").arg(root.join("tests/e2e/bd-961.sh"))
        .env("FPLINE_TEST_CAPTURE_DIR", data)
        .env("FPLINE_TEST_CAPTURE_DIGEST", source.content_digest.to_hex())
        .env("FPLINE_BIN", companion("FPLINE_BIN", "fpline"))
        .env("FPLINED_BIN", daemon)
        .env("XTASK_BIN", companion("XTASK_BIN", "xtask"))
        .env("FPLINE_TESTLOG_OUT", &log)
        .output().expect("launch BD-961");
    let bytes = std::fs::read(&log).expect("read BD-961 testlog");
    let records = fpline_formats::testlog::decode(&bytes).expect("valid FMT-TESTLOG-1");
    assert!(result.status.success(), "BD-961 {:?} {log:?}: {} {}",
        result.status.code(), String::from_utf8_lossy(&result.stdout), String::from_utf8_lossy(&result.stderr));
    assert!(records.len() >= 25, "truncated BD-961 scenario");
    let digest = format!("blake3:{}", fpline_core::hash::hash(&bytes).to_hex());
    assert!(String::from_utf8_lossy(&result.stdout).contains(&digest));
}
