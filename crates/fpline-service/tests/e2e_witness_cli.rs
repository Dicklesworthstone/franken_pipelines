#![cfg(feature = "m0")]
#![forbid(unsafe_code)]

//! Real-binary `fpline` CLI -> `fplined` Unix-socket E2E wrapper for `tests/e2e/bd091_witness_cli`
//! proving persisted `CELL-FIL` witness ingestion (`--payload-file`), all four live Layer-K M0
//! engines (`rev_cos`, `assess_movement`, `rollover`, `stamp.draft.prepare`), `explain.id`/`lane.show`
//! observability, `replay.verify` witness/stamp validation, and post-`SIGKILL` `--as-of` determinism.

use fpline_core::hash::hash;
use fpline_formats::testlog::parse_source_json;
use std::path::{Path, PathBuf};
use std::process::Command;

#[test]
fn e2e_bd_091_witness_cli_real_socket() {
    let repo_root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("repo root");
    let script = repo_root.join("tests/e2e/bd091_witness_cli");
    let fplined_bin = PathBuf::from(env!("CARGO_BIN_EXE_fplined"));
    let out_log = std::env::temp_dir().join(format!("fpline_bd091_cli_{}.ndjson", std::process::id()));

    let mut cmd = Command::new("bash");
    cmd.arg(&script)
        .arg(&out_log)
        .env("FPLINED_BIN", &fplined_bin);

    if std::env::var_os("FPLINE_BIN").is_none()
        && let Some(sibling) = fplined_bin.ancestors().skip(1).take(6).map(|d| d.join("fpline")).find(|p| {
            p.is_file() && {
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    p.metadata().map(|m| m.permissions().mode() & 0o111 != 0).unwrap_or(false)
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

    let output = cmd.output().expect("execute tests/e2e/bd091_witness_cli");
    assert!(
        output.status.success(),
        "bd091_witness_cli failed ({:?}):\nstdout={}\nstderr={}",
        output.status.code(),
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );
    let raw = std::fs::read(&out_log).expect("read bd091_witness_cli output log");
    let digest = format!("blake3:{}", hash(&raw).to_hex());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains(&digest), "stdout summary missing log digest {digest}: {stdout}");
    let lines: Vec<&[u8]> = raw.split(|&b| b == b'\n').filter(|l| !l.is_empty()).collect();
    assert!(lines.len() >= 14, "expected >= 14 testlog lines, got {}", lines.len());
    for (idx, line) in lines.iter().enumerate() {
        parse_source_json(line).unwrap_or_else(|e| panic!("line {idx} invalid testlog JSON: {e}"));
    }
    if std::env::var("FPLINE_REQUIRE_CLI_BIN").as_deref() == Ok("1") {
        assert!(stdout.contains("\"client_transport\":\"fpline-cli\""), "expected live fpline-cli transport: {stdout}");
    }
    let _ = std::fs::remove_file(&out_log);
}
