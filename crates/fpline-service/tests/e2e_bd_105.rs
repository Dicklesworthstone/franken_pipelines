#![cfg(feature = "m0")]
#![forbid(unsafe_code)]

//! Real-binary Cargo integration test wrapper for `tests/e2e/m0_end_to_end`
//! (`BD-105` M0 vertical slice & `BD-097` AC #6 live `xtask check-facts`).

use fpline_core::hash::hash;
use fpline_formats::testlog::parse_source_json;
use std::path::{Path, PathBuf};
use std::process::Command;
mod gate_inputs;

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
fn e2e_bd_105_m0_vertical_slice_and_check_facts() {
    let repo_root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("repo root");
    let script = repo_root.join("tests/e2e/m0_end_to_end");
    let fplined_bin = PathBuf::from(env!("CARGO_BIN_EXE_fplined"));
    let out_log = std::env::temp_dir().join(format!("fpline_bd105_{}.ndjson", std::process::id()));

    let mut cmd = Command::new("bash");
    let start = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap();
    let data = std::env::temp_dir().join(format!("bd105-{}-{}", std::process::id(), start.as_nanos()));
    let source = gate_inputs::seed(&data);
    cmd.arg(&script)
        .env("FPLINE_TEST_CAPTURE_DIR", data)
        .env("FPLINE_TEST_CAPTURE_DIGEST", source.content_digest.to_hex())
        .arg(&out_log)
        .env("FPLINED_BIN", &fplined_bin);
    if let Some(fb) = discover_sibling_bin(&fplined_bin, "FPLINE_BIN", "fpline") {
        cmd.env("FPLINE_BIN", fb);
    }
    if let Some(xb) = discover_sibling_bin(&fplined_bin, "XTASK_BIN", "xtask") {
        cmd.env("XTASK_BIN", xb);
    }

    let output = cmd.output().expect("execute tests/e2e/m0_end_to_end");
    assert!(
        output.status.success(),
        "m0_end_to_end failed ({:?}):\nstdout={}\nstderr={}",
        output.status.code(),
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );
    let raw = std::fs::read(&out_log).expect("read BD-105 output log");
    let digest = format!("blake3:{}", hash(&raw).to_hex());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains(&digest), "stdout missing log digest {digest}: {stdout}");
    if std::env::var("FPLINE_REQUIRE_CLI_BIN").as_deref() == Ok("1") {
        assert!(
            stdout.contains("\"client_transport\":\"fpline-cli\""),
            "expected live fpline-cli transport: {stdout}"
        );
    }
    if std::env::var("FPLINE_REQUIRE_XTASK_BIN").as_deref() == Ok("1") {
        assert!(
            stdout.contains("\"xtask_check_facts\":\"live-xtask\""),
            "expected live xtask check-facts run: {stdout}"
        );
    }
    let lines: Vec<&[u8]> = raw.split(|&b| b == b'\n').filter(|l| !l.is_empty()).collect();
    let min_lines = if stdout.contains("\"xtask_check_facts\":\"live-xtask\"") { 19 } else { 15 };
    assert!(lines.len() >= min_lines, "expected >= {min_lines} testlog lines, got {}", lines.len());
    for (idx, line) in lines.iter().enumerate() {
        parse_source_json(line).unwrap_or_else(|e| panic!("line {idx} invalid testlog JSON: {e}"));
    }
    let _ = std::fs::remove_file(&out_log);
}
