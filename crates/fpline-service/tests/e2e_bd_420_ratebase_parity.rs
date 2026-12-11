#![cfg(feature = "m0")]
#![forbid(unsafe_code)]

//! Real-binary Cargo integration test wrapper for `tests/e2e/m0/ratebase_runner_cli_parity.sh`
//! (`BD-420`: Independent Ratebase runner and shipped CLI evidence join for `BD-102` / `BD-105`).

use std::path::{Path, PathBuf};
use std::process::Command;

use fpline_formats::testlog::decode as decode_testlog;

fn discover_sibling_bin(fplined_bin: &Path, env_var: &str, bin_name: &str) -> Option<PathBuf> {
    if let Ok(p) = std::env::var(env_var)
        && !p.is_empty()
    {
        return Some(PathBuf::from(p));
    }
    for anc in fplined_bin.ancestors().skip(1).take(6) {
        let sibling = anc.join(bin_name);
        if sibling.is_file() {
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                if sibling.metadata().map(|m| m.permissions().mode() & 0o111 != 0).unwrap_or(false) {
                    return Some(sibling);
                }
            }
        }
    }
    None
}

#[test]
fn e2e_bd_420_ratebase_runner_cli_parity() {
    let repo_root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("workspace root");
    let script = repo_root.join("tests/e2e/m0/ratebase_runner_cli_parity.sh");
    let fplined_bin = PathBuf::from(env!("CARGO_BIN_EXE_fplined"));
    let out_log = std::env::temp_dir().join(format!("fpline_bd420_{}.ndjson", std::process::id()));

    let mut cmd = Command::new("bash");
    cmd.arg(&script)
        .arg(&out_log)
        .env("FPLINED_BIN", &fplined_bin);
    if let Some(fb) = discover_sibling_bin(&fplined_bin, "FPLINE_BIN", "fpline") {
        cmd.env("FPLINE_BIN", fb);
    }

    let output = cmd.output().expect("execute tests/e2e/m0/ratebase_runner_cli_parity.sh");
    assert!(
        output.status.success(),
        "ratebase_runner_cli_parity.sh failed ({:?}):\nstdout={}\nstderr={}",
        output.status.code(),
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );

    let raw = std::fs::read(&out_log).expect("read BD-420 output log");
    let recs = decode_testlog(&raw).expect("decode canonical FMT-TESTLOG-1");
    // run.start + sources.verify + runner.replay + 4 cli.replay + 3 gate.read + 4 compare.* + manifest.final + run.end = 16
    assert_eq!(recs.len(), 16, "expected 16 testlog records, got {}", recs.len());

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("\"non_shipped\":1"), "expected non_shipped=1 for KA-RB-GAS: {stdout}");
    assert!(stdout.contains("\"joined\":1"), "expected joined=1 for KA-RB-04: {stdout}");
    assert!(stdout.contains("\"withheld\":1"), "expected withheld=1 for KA-MEAS-05: {stdout}");
    assert!(stdout.contains("\"refused\":1"), "expected refused=1 for FIX-ROR-C1-B5Q5: {stdout}");
    let _ = std::fs::remove_file(&out_log);
}
