//! BD-308 on one worker. BD-239 separately requires distinct devices and hosts.
#![cfg(feature = "m0")]
#![forbid(unsafe_code)]

use fpline_core::hash::Hasher;
use fpline_coupon::testlog::{ValidationContext, validate_log_bytes};
use fpline_formats::testlog::{Value, decode, parse_source_json};
use fpline_object::CasStore;
use std::fs;
use std::io::Read;
use std::path::Path;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn binary_digest(path: &Path) -> String {
    let mut file = fs::File::open(path).unwrap();
    let mut hash = Hasher::new();
    let mut buf = [0; 65536];
    loop {
        let n = file.read(&mut buf).unwrap();
        if n == 0 {
            return format!("blake3:{}", hash.finalize().to_hex());
        }
        hash.update(&buf[..n]);
    }
}

#[test]
fn cold_restore_retains_the_filing_cut_and_reports_the_missing_vault() {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let daemon = Path::new(env!("CARGO_BIN_EXE_fplined"));
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
    let dir = std::env::temp_dir().join(format!("bd308-log-{}-{stamp}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let log = dir.join("roundtrip.ndjson");
    let mut cmd = Command::new("bash");
    cmd.arg(repo.join("tests/e2e/m0/erb_roundtrip.sh"))
        .arg(&log)
        .env("FPLINED_BIN", daemon);
    let mut ctx = ValidationContext::default();
    ctx.expected_bin_digests.insert("fplined".into(), binary_digest(daemon));
    if let Some(cli) = std::env::var_os("FPLINE_BIN").filter(|s| !s.is_empty()) {
        ctx.expected_bin_digests.insert("fpline".into(), binary_digest(Path::new(&cli)));
        ctx.require_exec_steps.extend([
            "erb.ingest", "erb.source_replay", "erb.prepare", "erb.backup.show", "erb.backup.verify_dest",
            "restore.step1_digest", "restore.step2_install", "restore.step3_rebuild", "restore.step4_verify",
            "forecast.register", "forecast.source", "forecast.omitted", "forecast.prepare",
            "registry.missing", "stack_lock.missing", "tzif.missing", "forecast.verify_dest", "forecast.install",
            "registry.reopen", "forecast.reopen",
        ].map(String::from));
    }
    let result = cmd.output().expect("run the M0 ERB script");
    assert!(result.status.success(), "log {}\n{}\n{}", log.display(),
        String::from_utf8_lossy(&result.stdout), String::from_utf8_lossy(&result.stderr));
    let summary = parse_source_json(&result.stdout).unwrap();
    let raw = fs::read(&log).unwrap();
    let checked = validate_log_bytes(&raw, &mut ctx);
    assert!(checked.valid, "BD-042 validation at {}: {:?}", log.display(), checked.failures);
    assert_eq!(summary.get("log_digest").and_then(Value::as_str), Some(checked.log_digest.as_str()));
    let records = decode(&raw).unwrap();
    let steps = records.iter().map(|r| r.get("step").and_then(Value::as_str).unwrap()).collect::<Vec<_>>();
    assert_eq!(steps, [
        "run.start", "erb.ingest", "erb.source_replay", "erb.prepare", "erb.backup.copy",
        "forecast.register", "forecast.source", "forecast.omitted", "forecast.prepare",
        "erb.backup.show", "erb.backup.verify_dest", "restore.step1_digest", "restore.step2_install",
        "registry.missing", "stack_lock.missing", "tzif.missing", "forecast.verify_dest", "forecast.install",
        "restore.step3_rebuild", "restore.step4_verify", "restore.step5_report",
        "registry.reopen", "forecast.reopen", "run.end",
    ]);
    for row in &records {
        assert_eq!(row.get("bead").and_then(Value::as_str), Some("BD-308"));
        assert_eq!(row.get("verdict").and_then(Value::as_str), Some("PASS"));
    }
    let pins = records[0].get("inputs").unwrap();
    for (name, digest) in &ctx.expected_bin_digests {
        assert_eq!(pins.get(&format!("bin:{name}")).and_then(Value::as_str), Some(digest.as_str()));
    }
    let mut cas = CasStore::open(dir.join("cas")).unwrap();
    let (manifest, _) = cas.put_bytes(&raw).unwrap();
    assert_eq!(checked.cas_root, format!("blake3:{}", manifest.root.to_hex()));
    assert_eq!(cas.get_verified(manifest.root).unwrap().1, raw);
    println!("{} {} {}", log.display(), checked.log_digest, checked.cas_root);
}
