//! Exercise the offline byte reader on full-sized synthetic ZIP/SpreadsheetML packages.
use std::{path::Path, process::Command};

#[test]
fn read_rm26_workpaper_bytes() {
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/test_rm26_workpaper.py");
    let status = Command::new("python3")
        .arg("-B")
        .arg(script)
        .status()
        .expect("python3 is required for workbook byte-reader integration tests");
    assert!(status.success(), "workbook byte-reader regressions failed");
}
