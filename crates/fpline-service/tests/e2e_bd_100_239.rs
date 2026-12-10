#![cfg(feature = "m0")]
#![forbid(unsafe_code)]

//! Real-binary Cargo integration test wrapper for `tests/e2e/gate_store_restore_m0`
//! (`BD-100` `GATE-STORE-01` & `BD-239` `GATE-RESTORE-01`).
//!
//! Runs identically under both `segments-only` (`--features fpline-service/m0`) and
//! `fsqlite` (`--features fpline-service/m0,fpline-service/projection-fsqlite`).

use fpline_core::hash::hash;
use fpline_formats::testlog::parse_source_json;
use std::path::{Path, PathBuf};
use std::process::Command;

fn discover_fpline_bin(fplined_bin: &Path) -> Option<PathBuf> {
    if let Ok(p) = std::env::var("FPLINE_BIN")
        && !p.is_empty()
    {
        return Some(PathBuf::from(p));
    }
    for anc in fplined_bin.ancestors().skip(1).take(6) {
        let sibling = anc.join("fpline");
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
fn e2e_bd_100_239_store_and_clean_host_recovery() {
    let repo_root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("repo root");
    let script = repo_root.join("tests/e2e/gate_store_restore_m0");
    let fplined_bin = PathBuf::from(env!("CARGO_BIN_EXE_fplined"));
    let out_log = std::env::temp_dir().join(format!("fpline_bd100_{}.ndjson", std::process::id()));

    let mut cmd = Command::new("bash");
    cmd.arg(&script)
        .arg(&out_log)
        .env("FPLINED_BIN", &fplined_bin);
    if let Some(fb) = discover_fpline_bin(&fplined_bin) {
        cmd.env("FPLINE_BIN", fb);
    }

    let output = cmd.output().expect("execute tests/e2e/gate_store_restore_m0");
    assert!(
        output.status.success(),
        "gate_store_restore_m0 failed ({:?}):\nstdout={}\nstderr={}",
        output.status.code(),
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );
    let raw = std::fs::read(&out_log).expect("read BD-100 output log");
    let digest = format!("blake3:{}", hash(&raw).to_hex());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains(&digest), "stdout missing log digest {digest}: {stdout}");
    #[cfg(feature = "projection-fsqlite")]
    assert!(
        stdout.contains("\"projection_backend\":\"fsqlite\""),
        "expected fsqlite backend under projection-fsqlite feature: {stdout}"
    );
    #[cfg(not(feature = "projection-fsqlite"))]
    assert!(
        stdout.contains("\"projection_backend\":\"segments-only\""),
        "expected segments-only backend without projection-fsqlite: {stdout}"
    );
    if std::env::var("FPLINE_REQUIRE_CLI_BIN").as_deref() == Ok("1") {
        assert!(
            stdout.contains("\"client_transport\":\"fpline-cli\""),
            "expected live fpline-cli transport: {stdout}"
        );
    }
    let lines: Vec<&[u8]> = raw.split(|&b| b == b'\n').filter(|l| !l.is_empty()).collect();
    assert!(lines.len() >= 18, "expected >= 18 testlog lines, got {}", lines.len());
    for (idx, line) in lines.iter().enumerate() {
        parse_source_json(line).unwrap_or_else(|e| panic!("line {idx} invalid testlog JSON: {e}"));
    }
    let _ = std::fs::remove_file(&out_log);
}
