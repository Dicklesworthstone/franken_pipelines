#![forbid(unsafe_code)]

//! E2E Cargo integration test wrapper for `tests/e2e/keys_m0_matrix` (`BD-281`).
//!
//! Spawns the real compiled `fplined` binary (and auto-discovers the sibling `fpline` CLI
//! binary in the Cargo target directory, or honors `FPLINE_BIN` / `FPLINE_REQUIRE_CLI_BIN=1`),
//! executes the full M0 keyed-write matrix (`repair.prepare`, `open.resolve`, `repair.run`)
//! plus post-commit daemon-restart replay settlement, and verifies the emitted `FMT-TESTLOG-1`
//! stream parses as valid JSON records matching the reported BLAKE3 digest.

use fpline_core::hash::hash;
use fpline_formats::testlog::parse_source_json;
use std::path::{Path, PathBuf};
use std::process::Command;

#[test]
fn e2e_bd_281_keys_m0_matrix() {
    let repo_root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("repo root");
    let script = repo_root.join("tests/e2e/keys_m0_matrix");
    let fplined_bin = PathBuf::from(env!("CARGO_BIN_EXE_fplined"));
    let out_log = std::env::temp_dir().join(format!("fpline_bd281_{}.ndjson", std::process::id()));

    let mut cmd = Command::new("bash");
    cmd.arg(&script)
        .arg(&out_log)
        .env("FPLINED_BIN", &fplined_bin);

    if std::env::var_os("FPLINE_BIN").is_none()
        && let Some(sibling) = fplined_bin
            .ancestors()
            .skip(1)
            .take(6)
            .map(|d| d.join("fpline"))
            .find(|cand| {
                cand.is_file() && {
                    #[cfg(unix)]
                    {
                        use std::os::unix::fs::PermissionsExt;
                        cand.metadata().map(|m| m.permissions().mode() & 0o111 != 0).unwrap_or(false)
                    }
                    #[cfg(not(unix))]
                    {
                        true
                    }
                }
            })
    {
        cmd.env("FPLINE_BIN", sibling);
    }

    let output = cmd.output().expect("execute tests/e2e/keys_m0_matrix");
    assert!(
        output.status.success(),
        "keys_m0_matrix failed ({:?}):\nstdout={}\nstderr={}",
        output.status.code(),
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );
    let raw = std::fs::read(&out_log).expect("read BD-281 output log");
    let digest = format!("blake3:{}", hash(&raw).to_hex());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains(&digest),
        "stdout summary missing log digest {digest}: {stdout}"
    );
    let lines: Vec<&[u8]> = raw.split(|&b| b == b'\n').filter(|l| !l.is_empty()).collect();
    assert!(lines.len() >= 24, "expected >= 24 BD-281 testlog lines, got {}", lines.len());
    for (idx, line) in lines.iter().enumerate() {
        parse_source_json(line).unwrap_or_else(|e| panic!("line {idx} invalid testlog JSON: {e}"));
    }
    if std::env::var("FPLINE_REQUIRE_CLI_BIN").as_deref() == Ok("1") {
        assert!(
            stdout.contains("\"client_transport\":\"fpline-cli\""),
            "expected live fpline-cli transport: {stdout}"
        );
    }
    let _ = std::fs::remove_file(&out_log);
}
