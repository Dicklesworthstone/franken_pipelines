#![cfg(feature = "m0")]
#![forbid(unsafe_code)]

//! Real-binary Cargo integration test wrapper for `tests/e2e/check_twins.sh`
//! (`BD-116` / `IW-10`: check twins, non-claiming keys, `also_failing[]`, stale-witness `561`,
//! and `Q-AGENT-04` `FIX-SIM-1` golden verification).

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
fn e2e_bd_116_check_twins() {
    let repo_root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("workspace root");
    let script = repo_root.join("tests/e2e/check_twins.sh");
    let fplined_bin = PathBuf::from(env!("CARGO_BIN_EXE_fplined"));
    let out_log = std::env::temp_dir().join(format!("fpline_bd116_{}.ndjson", std::process::id()));

    let mut cmd = Command::new("bash");
    cmd.arg(&script)
        .arg(&out_log)
        .env("FPLINED_BIN", &fplined_bin);
    if let Some(fb) = discover_sibling_bin(&fplined_bin, "FPLINE_BIN", "fpline") {
        cmd.env("FPLINE_BIN", fb);
    }

    let output = cmd.output().expect("execute tests/e2e/check_twins.sh");
    assert!(
        output.status.success(),
        "check_twins.sh failed ({:?}):\nstdout={}\nstderr={}",
        output.status.code(),
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );

    let raw = std::fs::read(&out_log).expect("read BD-116 testlog");
    let recs = decode_testlog(&raw).expect("decode canonical FMT-TESTLOG-1");
    // run.start + 16 live check-twin steps + run.end = 18
    assert_eq!(recs.len(), 18, "expected 18 FMT-TESTLOG-1 records, got {}", recs.len());
    let _ = std::fs::remove_file(&out_log);
}
