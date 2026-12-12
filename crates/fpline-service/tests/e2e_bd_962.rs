//! Exercise the two shipped executables and reject absent or malformed logs.
#![cfg(all(feature = "m0", unix))]
#![forbid(unsafe_code)]

use std::path::{Path, PathBuf};
use std::process::Command;

#[test]
fn rates_questions_and_gate_corrections_over_the_daemon_socket() {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().parent().unwrap();
    let daemon = Path::new(env!("CARGO_BIN_EXE_fplined"));
    let cli = std::env::var_os("FPLINE_BIN").map(PathBuf::from)
        .unwrap_or_else(|| daemon.with_file_name("fpline"));
    assert!(cli.is_file(), "provide the same-candidate fpline CLI through FPLINE_BIN");
    let started = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap();
    let dir = std::env::temp_dir().join(format!("bd962-{}-{}", std::process::id(), started.as_nanos()));
    std::fs::create_dir(&dir).expect("fresh BD-962 log directory");
    let log = dir.join("questions.ndjson");
    let run = Command::new("bash").arg(repo.join("tests/e2e/bd-962.sh"))
        .env("FPLINE_BIN", cli)
        .env("FPLINED_BIN", daemon)
        .env("FPLINE_TESTLOG_OUT", &log)
        .output().expect("launch BD-962");
    let bytes = std::fs::read(&log).expect("BD-962 test log");
    let records = fpline_formats::testlog::decode(&bytes).expect("valid FMT-TESTLOG-1");
    assert!(run.status.success(), "BD-962 {:?}, log {log:?}: {} {}",
        run.status.code(), String::from_utf8_lossy(&run.stdout), String::from_utf8_lossy(&run.stderr));
    assert!(records.len() >= 20, "incomplete discovery, refusal and replay evidence");
}
