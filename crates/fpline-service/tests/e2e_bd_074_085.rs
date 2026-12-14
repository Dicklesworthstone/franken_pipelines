#![cfg(feature = "m0")]
#![forbid(unsafe_code)]

//! Real-binary Cargo integration test wrapper for `tests/e2e/bd074_078_085_052_live_engines`
//! (`BD-074` COS + cohort, `BD-078` pct_source, `BD-085` ror_interval, and `BD-052` eCollection RSS).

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
fn e2e_bd_074_078_085_052_live_engines() {
    let repo_root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("repo root");
    let script = repo_root.join("tests/e2e/bd074_078_085_052_live_engines");
    let fplined_bin = PathBuf::from(env!("CARGO_BIN_EXE_fplined"));
    let out_log = std::env::temp_dir().join(format!("fpline_bd074_live_{}.ndjson", std::process::id()));

    let mut cmd = Command::new("bash");
    cmd.arg(&script)
        .arg(&out_log)
        .env("FPLINED_BIN", &fplined_bin);
    if let Some(fb) = discover_fpline_bin(&fplined_bin) {
        cmd.env("FPLINE_BIN", fb);
    }

    let output = cmd.output().expect("execute tests/e2e/bd074_078_085_052_live_engines");
    let failed_steps = if output.status.success() {
        String::new()
    } else {
        std::fs::read_to_string(&out_log)
            .map(|text| {
                text.lines()
                    .filter(|line| line.contains("\"verdict\":\"FAIL\"") || line.contains("\"verdict\": \"FAIL\""))
                    .collect::<Vec<_>>()
                    .join("\n")
            })
            .unwrap_or_else(|e| format!("<unreadable log: {e}>"))
    };
    assert!(
        output.status.success(),
        "bd074_078_085_052_live_engines failed ({:?}):\nstdout={}\nstderr={}\nfailed_steps={}",
        output.status.code(),
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
        failed_steps,
    );
    let raw = std::fs::read(&out_log).expect("read BD-074/078/085/052 output log");
    let digest = format!("blake3:{}", hash(&raw).to_hex());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains(&digest), "stdout missing log digest {digest}: {stdout}");
    if std::env::var("FPLINE_REQUIRE_CLI_BIN").as_deref() == Ok("1") {
        assert!(
            stdout.contains("\"client_transport\":\"fpline-cli\""),
            "expected live fpline-cli transport: {stdout}"
        );
    }
    let lines: Vec<&[u8]> = raw.split(|&b| b == b'\n').filter(|l| !l.is_empty()).collect();
    assert!(lines.len() >= 17, "expected >= 17 testlog lines, got {}", lines.len());
    let records: Vec<_> = lines.iter().enumerate().map(|(idx, line)| {
        parse_source_json(line).unwrap_or_else(|e| panic!("line {idx} invalid testlog JSON: {e}"))
    }).collect();
    let require_step = |name: &str| {
        let mut matches = records.iter().filter(|r| r.get("step").and_then(|s| s.as_str()) == Some(name));
        let record = matches.next().unwrap_or_else(|| panic!("missing {name}"));
        assert!(matches.next().is_none(), "duplicate {name}");
        assert_eq!(record.get("verdict").and_then(|s| s.as_str()), Some("PASS"), "{name}");
    };
    for name in [
        "ecollection_ingest_snap1", "ecollection_ingest_snap2", "ecollection_sha_mismatch_refusal",
        "ecollection_feed_history_cut_b", "ecollection_feed_cut_a_isolation", "rss_incomplete",
        "page_first", "require_capture_time", "staged_content_mismatch", "staged_symlink",
        "retained_excerpt", "staged_role", "staged_replay", "pinned_after_append",
        "cursor_filter", "cursor_anchor", "cursor_tampered", "official_descriptors",
        "generated_window", "retrieval_cut", "staged_verify",
    ] {
        require_step(&format!("bd052.{name}"));
    }
    for index in 1..=7 {
        require_step(&format!("bd052.generated_page_{index}"));
    }
    let _ = std::fs::remove_file(&out_log);
}
