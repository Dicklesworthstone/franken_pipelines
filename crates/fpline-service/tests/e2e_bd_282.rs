#![forbid(unsafe_code)]

//! E2E Cargo integration test wrapper for `tests/e2e/slo_faceplate_m0` (`BD-282`).
//!
//! Spawns the real compiled `fplined` and sibling `fpline` CLI binaries (honoring
//! `FPLINE_BIN` and `FPLINE_REQUIRE_CLI_BIN=1`), verifies host-manifest refusal before
//! measurement (`OPEN-SUB-4`), runs the five §39.12 M0 read verbs (bare `fpline`,
//! `explain`, `anchor show --latest`, `gate list --milestone M0`, `question list`) plus
//! no-replay `fpline doctor`, verifies planted 51 ms / 5.001 s offline adjudication,
//! and validates the emitted `BD-282` `FMT-TESTLOG-1` log.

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
fn e2e_bd_282_slo_faceplate_m0_and_host_manifest_refusal() {
    let repo_root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("repo root");
    let script = repo_root.join("tests/e2e/slo_faceplate_m0");
    let fplined_bin = PathBuf::from(env!("CARGO_BIN_EXE_fplined"));
    let fpline_bin = discover_fpline_bin(&fplined_bin);

    // 1. Negative refusal check: mismatched pinned host manifest MUST refuse with exit 2
    //    BEFORE launching fplined or creating a log.
    let refused_log = std::env::temp_dir().join(format!("fpline_bd282_refused_{}.ndjson", std::process::id()));
    let mut ref_cmd = Command::new("bash");
    ref_cmd
        .arg(&script)
        .arg(&refused_log)
        .env("FPLINED_BIN", &fplined_bin)
        .env("FPLINE_BD282_MODE", "smoke")
        .env("FPLINE_PINNED_HOST_MANIFEST_DIGEST", "blake3:ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff");
    if let Some(ref fb) = fpline_bin {
        ref_cmd.env("FPLINE_BIN", fb);
    }
    let ref_out = ref_cmd.output().expect("execute host-manifest refusal check");
    assert_eq!(
        ref_out.status.code(),
        Some(2),
        "expected exit 2 on mismatched host manifest:\nstdout={}\nstderr={}",
        String::from_utf8_lossy(&ref_out.stdout),
        String::from_utf8_lossy(&ref_out.stderr),
    );
    assert!(!refused_log.exists(), "refused run must not write certified log");

    // 2. Live smoke benchmark across all five §39.12 M0 read verbs + no-replay doctor.
    let out_log = std::env::temp_dir().join(format!("fpline_bd282_{}.ndjson", std::process::id()));
    let mut cmd = Command::new("bash");
    cmd.arg(&script)
        .arg(&out_log)
        .env("FPLINED_BIN", &fplined_bin)
        .env("FPLINE_BD282_MODE", "smoke");
    if let Some(ref fb) = fpline_bin {
        cmd.env("FPLINE_BIN", fb);
    }
    let output = cmd.output().expect("execute tests/e2e/slo_faceplate_m0");
    assert!(
        output.status.success(),
        "slo_faceplate_m0 failed ({:?}):\nstdout={}\nstderr={}",
        output.status.code(),
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );
    let raw = std::fs::read(&out_log).expect("read BD-282 output log");
    let digest = format!("blake3:{}", hash(&raw).to_hex());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains(&digest), "stdout missing log digest {digest}: {stdout}");
    assert!(stdout.contains("\"kind\":\"F\""), "stdout missing kind F marker: {stdout}");
    if std::env::var("FPLINE_REQUIRE_CLI_BIN").as_deref() == Ok("1") {
        assert!(
            stdout.contains("\"client_transport\":\"fpline-cli\""),
            "expected live fpline-cli transport: {stdout}"
        );
    }
    let lines: Vec<&[u8]> = raw.split(|&b| b == b'\n').filter(|l| !l.is_empty()).collect();
    // run.start + fplined_start + 25 slo06 calls + batch + max + 5 slo08 runs + batch + max + 6 negatives + run.end = 43
    assert!(lines.len() >= 40, "expected >= 40 BD-282 testlog lines, got {}", lines.len());
    for (idx, line) in lines.iter().enumerate() {
        parse_source_json(line).unwrap_or_else(|e| panic!("line {idx} invalid testlog JSON: {e}"));
    }
    let _ = std::fs::remove_file(&out_log);
}
