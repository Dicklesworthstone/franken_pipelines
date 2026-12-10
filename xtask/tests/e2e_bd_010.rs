#![forbid(unsafe_code)]

mod common;

use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

#[test]
fn e2e_bd_010_gate_scope() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("workspace root");
    let canonical_root = root.canonicalize().expect("resolve workspace root");
    let external_temp = [
        std::env::temp_dir(),
        PathBuf::from("/tmp"),
        PathBuf::from("/var/tmp"),
    ]
    .into_iter()
    .filter_map(|path| path.canonicalize().ok())
    .find(|path| path.is_dir() && !path.starts_with(&canonical_root))
    .expect("BD-010 requires a temporary directory outside the scanned checkout");
    let self_test = Command::new("python3")
        .arg(root.join("tests/e2e/bd-010-gate-scope-01.py"))
        .arg("--self-test")
        .current_dir(root)
        .env("TMPDIR", &external_temp)
        .env("PYTHONDONTWRITEBYTECODE", "1")
        .output()
        .expect("run BD-010 validator controls");
    assert!(
        self_test.status.success(),
        "BD-010 validator controls failed: {}",
        String::from_utf8_lossy(&self_test.stderr),
    );
    let started_at_ns = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("time since epoch")
        .as_nanos();
    let log = external_temp.join(format!(
        "fpline-bd-010-{}-{started_at_ns}.ndjson",
        std::process::id()
    ));
    let output = Command::new("bash")
        .arg(root.join("tests/e2e/bd-010-gate-scope-01.sh"))
        .arg(&log)
        .current_dir(root)
        .env("TMPDIR", &external_temp)
        .env("XTASK_BIN", env!("CARGO_BIN_EXE_xtask"))
        .env(
            "FPLINE_BD010_BUILD_SOURCE",
            option_env!("RCH_BUILD_SOURCE").unwrap_or_default(),
        )
        .output()
        .expect("run the BD-010 evidence producer");
    assert!(
        output.status.success(),
        "BD-010 producer ({})\n{}\n{}\n{}",
        output.status,
        common::format_non_pass_steps(&log),
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );
    common::assert_testlog_pass(&log);

    let summary = common::json::parse(String::from_utf8_lossy(&output.stdout).trim())
        .expect("BD-010 producer must print its pack citation");
    let record = summary.get("gate_record").expect("gate record summary");
    assert_eq!(
        record.get("gate_id").and_then(common::json::Json::as_str),
        Some("GATE-SCOPE-01")
    );
    let denominators = record.get("denominators").expect("measured denominators");
    for key in [
        "rows_required",
        "rows_seeded",
        "rows_detected",
        "fixture_controls_passed",
    ] {
        assert_eq!(
            denominators.get(key).and_then(common::json::Json::as_i64),
            Some(28),
            "{key}"
        );
    }
    for key in ["log_digest", "trace_digest"] {
        let digest = record
            .get(key)
            .and_then(common::json::Json::as_str)
            .expect("digest citation");
        assert!(digest.starts_with("blake3:") && digest.len() == 71);
    }

    // Write directly to stdout so the central run carries citations even for a passing test.
    io::stdout()
        .lock()
        .write_all(&output.stdout)
        .expect("emit BD-010 evidence citation");
}
