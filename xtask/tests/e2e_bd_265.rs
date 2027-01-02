#![forbid(unsafe_code)]

mod common;

use std::{path::Path, process::Command};

/// The pack's tables rebuild from the signed release, its gaps are the recorded ones, and each seeded defect is caught.
#[test]
fn temporal_oracle_pack_rebuilds_and_catches_seeded_defects() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let log = common::external_temp_dir(root)
        .join(format!("fpline-bd-265-{}", std::process::id()))
        .join("log.ndjson");
    let status = Command::new("bash")
        .arg("tests/e2e/bd-265-temporal-oracles.sh")
        .current_dir(root)
        .env("XTASK_BIN", env!("CARGO_BIN_EXE_xtask"))
        .env("FPLINE_TESTLOG_OUT", &log)
        .status()
        .expect("run the BD-265 oracle script");
    assert!(
        status.success(),
        "{status}: {}",
        common::format_non_pass_steps(&log)
    );
    assert_eq!(common::assert_testlog_pass(&log), (14, 16));
}
