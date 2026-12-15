#![cfg(feature = "m0")]
#![forbid(unsafe_code)]

//! Real-binary Cargo integration test wrapper for `tests/e2e/bd077_080_079_038_live_engines`
//! (`BD-077` lineage_kahn, `BD-076` KahnOracle, `BD-080` keystone filing year/panel,
//! `BD-411`/`BD-084` Comparison C CER, `BD-079` tariff_pct, `BD-038` GaussianMixture,
//! and `BD-039` forecast_score).

use fpline_core::hash::hash;
use fpline_formats::testlog::{Value, parse_source_json};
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
fn e2e_bd_077_080_079_038_live_engines() {
    let repo_root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("repo root");
    let script = repo_root.join("tests/e2e/bd077_080_079_038_live_engines");
    let fplined_bin = PathBuf::from(env!("CARGO_BIN_EXE_fplined"));
    let out_log =
        std::env::temp_dir().join(format!("fpline_bd077_live_{}.ndjson", std::process::id()));

    let mut cmd = Command::new("bash");
    cmd.arg(&script)
        .arg(&out_log)
        .env("FPLINED_BIN", &fplined_bin);
    if let Some(fb) = discover_fpline_bin(&fplined_bin) {
        cmd.env("FPLINE_BIN", fb);
    }

    let output = cmd
        .output()
        .expect("execute tests/e2e/bd077_080_079_038_live_engines");
    assert!(
        output.status.success(),
        "bd077_080_079_038_live_engines failed ({:?}):\nstdout={}\nstderr={}",
        output.status.code(),
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );
    let raw = std::fs::read(&out_log).expect("read BD-077/080/079/038 output log");
    let digest = format!("blake3:{}", hash(&raw).to_hex());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains(&digest),
        "stdout missing log digest {digest}: {stdout}"
    );
    if std::env::var("FPLINE_REQUIRE_CLI_BIN").as_deref() == Ok("1") {
        assert!(
            stdout.contains("\"client_transport\":\"fpline-cli\""),
            "expected live fpline-cli transport: {stdout}"
        );
    }
    let lines: Vec<&[u8]> = raw
        .split(|&b| b == b'\n')
        .filter(|l| !l.is_empty())
        .collect();
    assert!(
        lines.len() >= 18,
        "expected >= 18 testlog lines, got {}",
        lines.len()
    );
    let records: Vec<_> = lines
        .iter()
        .enumerate()
        .map(|(idx, line)| {
            parse_source_json(line)
                .unwrap_or_else(|e| panic!("line {idx} invalid testlog JSON: {e}"))
        })
        .collect();
    for name in [
        "numeric",
        "review",
        "different",
        "conflict",
        "absent",
        "restricted",
        "future",
    ] {
        let step = format!("w25.question_identity_{name}");
        let mut matches = records
            .iter()
            .filter(|r| r.get("step").and_then(Value::as_str) == Some(step.as_str()));
        let record = matches.next().unwrap_or_else(|| panic!("missing {step}"));
        assert!(matches.next().is_none(), "duplicate {step}");
        assert_eq!(
            record.get("verdict").and_then(Value::as_str),
            Some("PASS"),
            "{step}"
        );
        assert_eq!(
            record
                .get("expected")
                .and_then(|v| v.get("src"))
                .and_then(Value::as_str),
            Some("spec:BD-048")
        );
    }
}

#[test]
fn startup_failure_publishes_the_referenced_crash_pack() {
    let script = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/e2e/bd077_080_079_038_live_engines");
    let log = std::env::temp_dir().join(format!(
        "fpline_bd077_failure_{}.ndjson",
        std::process::id()
    ));
    let output = Command::new("bash")
        .arg(script)
        .arg(&log)
        .env("FPLINED_BIN", "/usr/bin/false")
        .env_remove("FPLINE_BIN")
        .env_remove("FPLINE_REQUIRE_CLI_BIN")
        .output()
        .expect("run the startup failure case");
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let raw = std::fs::read(&log).unwrap();
    let records: Vec<_> = raw
        .split(|&b| b == b'\n')
        .filter(|line| !line.is_empty())
        .map(|line| parse_source_json(line).unwrap())
        .collect();
    assert_eq!(records.len(), 3);
    assert_eq!(
        records[1].get("step").and_then(Value::as_str),
        Some("w25.harness_exception")
    );
    assert!(
        records[1]
            .get("reason")
            .and_then(Value::as_str)
            .unwrap()
            .starts_with("fplined exited early with rc=1")
    );
    let end = &records[2];
    assert_eq!(end.get("verdict").and_then(Value::as_str), Some("FAIL"));
    let run = end.get("run_id").and_then(Value::as_str).unwrap();
    let pack = std::fs::read(format!("{}.{run}.crash_pack.json", log.display())).unwrap();
    let digest = format!("blake3:{}", hash(&pack).to_hex());
    assert_eq!(
        end.get("crash_pack").and_then(Value::as_str),
        Some(digest.as_str())
    );
    let summary = parse_source_json(&output.stdout).unwrap();
    assert_eq!(
        summary.get("log_path").and_then(Value::as_str),
        log.to_str()
    );
}
