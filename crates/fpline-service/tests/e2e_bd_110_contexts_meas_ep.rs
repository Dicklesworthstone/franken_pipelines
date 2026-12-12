#![forbid(unsafe_code)]

//! E2E Cargo integration test wrapper for `tests/e2e/contexts_meas_ep.sh` (`BD-110`).
//!
//! Spawns the real compiled `fplined` binary, exercises `CELL-MEAS` (measurement vintage v0,
//! PPA v1 leaving v0 byte-identical, period close citing `CLOSEPOL-STD-GAS-01`, stale witness
//! exit 6, edit-in-place `108`, second writer -> `CELL-QUAR`, `540 ProjectionBehind`) and
//! `CELL-EP` (sealed bundle root with `fpline-scored` `rcpt_` resolving `OB-EP`, plant-state
//! refusal `601`, unreceipted refusal `602`), wipes & rebuilds projections twice across restarts,
//! verifies `replay.verify --anchor`, `log.verify`, `log.show`, `anchor.show`, and `obligation.list`
//! Petri conservation, and validates the emitted `FMT-TESTLOG-1` NDJSON log.

use fpline_core::hash::hash;
use fpline_formats::testlog;
use std::path::{Path, PathBuf};
use std::process::Command;

#[test]
fn e2e_bd_110_contexts_meas_ep() {
    let repo_root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("repo root");
    let script = repo_root.join("tests/e2e/contexts_meas_ep.sh");
    let fplined_bin = PathBuf::from(env!("CARGO_BIN_EXE_fplined"));
    let out_log = std::env::temp_dir().join(format!(
        "fpline_bd110_meas_ep_{}.ndjson",
        std::process::id()
    ));

    let output = Command::new("bash")
        .arg(&script)
        .arg(&out_log)
        .env("FPLINED_BIN", &fplined_bin)
        .output()
        .expect("execute tests/e2e/contexts_meas_ep.sh");

    assert!(
        output.status.success(),
        "contexts_meas_ep.sh failed ({:?}):\nstdout={}\nstderr={}",
        output.status.code(),
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );

    let raw = std::fs::read(&out_log).expect("read BD-110 output log");
    let digest = format!("blake3:{}", hash(&raw).to_hex());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains(&digest),
        "stdout summary missing log digest {digest}: {stdout}"
    );

    let records = testlog::decode(&raw).expect("decode FMT-TESTLOG-1 BD-110 stream");
    assert!(
        records.len() >= 14,
        "expected >= 14 FMT-TESTLOG-1 records (start + 12 steps + end), got {}",
        records.len()
    );
    let _ = std::fs::remove_file(&out_log);
}
