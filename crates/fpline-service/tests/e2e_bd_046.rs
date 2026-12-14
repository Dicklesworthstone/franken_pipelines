#![forbid(unsafe_code)]

//! E2E Cargo integration test wrapper for `tests/e2e/fplined_doctor_repair` (`BD-046`).
//!
//! Spawns the real compiled `fplined` binary (auto-discovering sibling executable `fpline` or
//! honoring `FPLINE_BIN` / `FPLINE_REQUIRE_CLI_BIN=1`), runs the doctor/repair, cross-role,
//! same-UID credential isolation, cut-pinned `log.show` pagination, F1 public snapshot export,
//! and daemon-down exit-4 checks, and verifies the emitted `FMT-TESTLOG-1` NDJSON records.

use fpline_core::hash::hash;
use fpline_formats::testlog::parse_source_json;
use std::path::{Path, PathBuf};
use std::process::Command;

#[cfg(unix)]
#[test]
fn early_process_exit_publishes_failed_start_and_matching_replay_pack() {
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/e2e/fplined_doctor_repair");
    let log = std::env::temp_dir().join(format!("fpline_bd046_start_{}.ndjson", std::process::id()));
    let output = Command::new("bash")
        .arg(script)
        .arg(&log)
        .env("FPLINED_BIN", "/usr/bin/false")
        .env_remove("FPLINE_BIN")
        .env_remove("FPLINE_REQUIRE_CLI_BIN")
        .output()
        .expect("run startup failure case");
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let raw = std::fs::read(&log).expect("published failure log");
    let records: Vec<_> = raw
        .split(|&b| b == b'\n')
        .filter(|line| !line.is_empty())
        .map(|line| parse_source_json(line).unwrap())
        .collect();
    assert_eq!(records.len(), 3);
    for (record, (step, verdict)) in records.iter().zip([
        ("run.start", "PASS"),
        ("daemon.start_daemon", "FAIL"),
        ("run.end", "FAIL"),
    ]) {
        assert_eq!(record.get("step").unwrap().as_str(), Some(step));
        assert_eq!(record.get("verdict").unwrap().as_str(), Some(verdict));
    }
    let end = &records[2];
    let run = end.get("run_id").unwrap().as_str().unwrap();
    let pack = std::fs::read(format!("{}.{run}.crash_pack.json", log.display())).unwrap();
    let digest = format!("blake3:{}", hash(&pack).to_hex());
    assert_eq!(end.get("crash_pack").unwrap().as_str(), Some(digest.as_str()));
}

#[test]
fn e2e_bd_046_fplined_doctor_repair() {
    let repo_root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("repo root");
    let script = repo_root.join("tests/e2e/fplined_doctor_repair");
    let fplined_bin = PathBuf::from(env!("CARGO_BIN_EXE_fplined"));
    let out_log = std::env::temp_dir().join(format!("fpline_bd046_{}.ndjson", std::process::id()));

    let mut cmd = Command::new("bash");
    cmd.arg(&script)
        .arg(&out_log)
        .env("FPLINED_BIN", &fplined_bin)
        .env("FPLINE_EXPECT_M0", if cfg!(feature = "m0") { "1" } else { "0" });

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

    let output = cmd.output().expect("execute tests/e2e/fplined_doctor_repair");
    assert!(
        output.status.success(),
        "fplined_doctor_repair failed ({:?}):\nstdout={}\nstderr={}",
        output.status.code(),
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );
    let raw = std::fs::read(&out_log).expect("read BD-046 output log");
    let digest = format!("blake3:{}", hash(&raw).to_hex());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains(&digest),
        "stdout summary missing log digest {digest}: {stdout}"
    );
    let lines: Vec<&[u8]> = raw.split(|&b| b == b'\n').filter(|l| !l.is_empty()).collect();
    assert!(lines.len() >= 18, "expected >= 18 BD-046 testlog lines, got {}", lines.len());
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
