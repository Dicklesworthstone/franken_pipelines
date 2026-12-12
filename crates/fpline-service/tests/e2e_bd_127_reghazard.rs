#![cfg(feature = "m0")]
#![forbid(unsafe_code)]

//! Real-binary Cargo integration test wrapper for `tests/e2e/bd127_reghazard_calendar.sh` (`BD-127`).

use std::path::{Path, PathBuf};
use std::process::Command;

use fpline_core::hash::hash;
use fpline_formats::testlog;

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
                if sibling
                    .metadata()
                    .map(|m| m.permissions().mode() & 0o111 != 0)
                    .unwrap_or(false)
                {
                    return Some(sibling);
                }
            }
        }
    }
    None
}

#[test]
fn e2e_bd_127_reghazard_calendar() {
    let repo_root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("workspace root");
    let script = repo_root.join("tests/e2e/bd127_reghazard_calendar.sh");
    let fplined_bin = PathBuf::from(env!("CARGO_BIN_EXE_fplined"));
    let out_log = std::env::temp_dir().join(format!(
        "fpline_bd127_reghazard_{}.ndjson",
        std::process::id()
    ));

    let mut cmd = Command::new("bash");
    cmd.arg(&script)
        .arg(&out_log)
        .env("FPLINED_BIN", &fplined_bin);
    if let Some(fb) = discover_sibling_bin(&fplined_bin, "FPLINE_BIN", "fpline") {
        cmd.env("FPLINE_BIN", fb);
    }

    let output = cmd
        .output()
        .expect("execute tests/e2e/bd127_reghazard_calendar.sh");
    assert!(
        output.status.success(),
        "bd127_reghazard_calendar.sh failed ({:?}):\nstdout={}\nstderr={}",
        output.status.code(),
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );

    let raw = std::fs::read(&out_log).expect("read BD-127 output log");
    let digest = format!("blake3:{}", hash(&raw).to_hex());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains(&digest),
        "stdout summary missing log digest {digest}: {stdout}"
    );
    let records = testlog::decode(&raw).expect("decode FMT-TESTLOG-1 BD-127 stream");
    assert!(
        records.len() >= 10,
        "expected >= 10 FMT-TESTLOG-1 records (start + 8 steps + end), got {}",
        records.len()
    );
    let _ = std::fs::remove_file(&out_log);
}
