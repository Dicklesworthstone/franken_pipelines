#![forbid(unsafe_code)]

//! Cargo integration test wrapper and compiled probe for `tests/e2e/bd-029-lab-matrix.sh` (`BD-029`).
//!
//! Follows the `e2e_bd_013` probe convention (`autobins = false`, zero undeclared D-32 binaries).

use fpline_core::hash::Hasher;
use fpline_formats::testlog;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

#[test]
#[ignore = "probe invoked by tests/e2e/bd-029-lab-matrix.sh"]
fn bd029_probe_emit_e2e_log() {
    let log_path = PathBuf::from(
        std::env::var("FPLINE_BD029_LOG_PATH").expect("FPLINE_BD029_LOG_PATH required"),
    );
    let dpor_runs: usize = std::env::var("FPLINE_BD029_DPOR_RUNS")
        .unwrap_or_else(|_| "100".to_owned())
        .parse()
        .expect("valid FPLINE_BD029_DPOR_RUNS");
    let run_id = std::env::var("FPLINE_BD029_RUN_ID")
        .unwrap_or_else(|_| "BD-029.lab-matrix.v1".to_owned());
    let ts = std::env::var("FPLINE_BD029_TS")
        .unwrap_or_else(|_| "2026-12-08T00:00:00.000Z".to_owned());
    let summary = fpline_lab::e2e::emit_e2e_log(&log_path, dpor_runs, &run_id, &ts)
        .expect("BD-029 e2e log emit succeeded");
    println!("FPLINE_BD029_SUMMARY:{summary}");
}

#[test]
fn e2e_bd_029_lab_matrix() {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let repo_root = manifest_dir
        .parent()
        .and_then(Path::parent)
        .expect("crates/fpline-lab sits two levels below repo root");
    let script = repo_root.join("tests/e2e/bd-029-lab-matrix.sh");
    assert!(script.is_file(), "missing BD-029 e2e script at {}", script.display());

    let probe_bin = std::env::current_exe().expect("current test executable path");
    let log_path = std::env::var_os("FPLINE_TESTLOG_OUT").map_or_else(
        || {
            let scratch = std::env::var_os("BIG_SCRATCH")
                .map_or_else(std::env::temp_dir, PathBuf::from);
            let stamp = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("clock after epoch").as_nanos();
            scratch.join(format!("fpline-e2e-bd-029-{}-{stamp}.ndjson", std::process::id()))
        },
        |path| std::env::current_dir().expect("invocation directory").join(path),
    );

    let output = Command::new("bash")
        .arg(&script)
        .arg(&log_path)
        .current_dir(repo_root)
        .env("FPLINE_LAB_PROBE_BIN", &probe_bin)
        .env("FPLINE_DPOR_RUNS", std::env::var("FPLINE_DPOR_RUNS").unwrap_or_else(|_| "100".into()))
        .output()
        .expect("failed to launch bash for BD-029 e2e script");

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success(),
        "BD-029 e2e script failed ({}):\nstdout: {stdout}\nstderr: {stderr}",
        output.status
    );
    assert!(
        stdout.contains("\"log_digest\":\"blake3:") && stdout.contains("\"trace_digest\":\"blake3:"),
        "summary missing digests: stdout={stdout}"
    );

    let bytes = fs::read(&log_path).expect("readable BD-029 testlog");
    let records = testlog::decode(&bytes).expect("canonical FMT-TESTLOG-1 decode");
    assert_eq!(records.len(), 8, "expected run.start + 6 steps + run.end");
    for (idx, rec) in records.iter().enumerate() {
        assert_eq!(rec.get("bead").and_then(testlog::Value::as_str), Some("BD-029"));
        assert_eq!(
            rec.get("verdict").and_then(testlog::Value::as_str),
            Some("PASS"),
            "seq {idx} not PASS"
        );
    }
    let pins = records[1].get("inputs").expect("matrix inputs");
    let mut cases = 0;
    for first in (0..1000).step_by(100) {
        let role = format!("ci_{first:03}_{:03}", first + 99);
        let mut child = log_path.as_os_str().to_owned();
        child.push(format!(".{role}.ndjson"));
        let bytes = fs::read(child).expect("readable BD-029 seed range");
        assert!(bytes.len() <= testlog::MAX_LOG_BYTES);
        let mut trace = Hasher::new();
        let mut n = 0;
        for line in bytes.split_inclusive(|b| *b == b'\n') {
            let row = testlog::Record::decode_line(line).expect("canonical case record");
            assert_eq!(row.get("verdict").and_then(testlog::Value::as_str), Some("PASS"));
            trace.update(&row.encode_trace_line().expect("trace projection"));
            n += 1;
        }
        assert_eq!(n, 2002);
        let expected = format!("blake3:{}", trace.finalize().to_hex());
        assert_eq!(pins.get(&role).and_then(testlog::Value::as_str), Some(expected.as_str()));
        assert!(stdout.contains(&expected), "{role} missing in summary");
        cases += n - 2;
    }
    assert_eq!(cases, 20_000);
}
