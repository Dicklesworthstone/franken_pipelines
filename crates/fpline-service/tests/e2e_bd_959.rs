//! A real CLI and four daemon lifetimes on one isolated shadow deployment.
#![cfg(all(feature = "m0", unix))]
#![forbid(unsafe_code)]

use std::path::{Path, PathBuf};
use std::process::Command;
mod gate_inputs;

#[test]
fn gate_measurement_replay_across_restart() {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().parent().unwrap();
    let daemon = Path::new(env!("CARGO_BIN_EXE_fplined"));
    let cli = std::env::var_os("FPLINE_BIN").map(PathBuf::from)
        .unwrap_or_else(|| daemon.with_file_name("fpline"));
    assert!(cli.is_file(), "provide the same-candidate fpline CLI through FPLINE_BIN");
    let started = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap();
    let dir = std::env::temp_dir().join(format!("bd959-{}-{}", std::process::id(), started.as_nanos()));
    std::fs::create_dir(&dir).expect("fresh BD-959 log directory");
    let log = dir.join("gate.ndjson");
    let data = dir.join("node");
    let source = gate_inputs::seed(&data);
    let run = Command::new("bash").arg(repo.join("tests/e2e/bd-959.sh"))
        .env("FPLINE_TEST_CAPTURE_DIR", data)
        .env("FPLINE_TEST_CAPTURE_DIGEST", source.content_digest.to_hex())
        .env("FPLINE_TEST_CAPTURE_ROOT", source.cas_root.to_hex())
        .env("FPLINE_BIN", cli).env("FPLINED_BIN", daemon)
        .env("FPLINE_TESTLOG_OUT", &log).output().expect("launch BD-959");
    let raw = std::fs::read(&log).expect("BD-959 test log");
    let rows = fpline_formats::testlog::decode(&raw).expect("valid FMT-TESTLOG-1");
    assert!(run.status.success(), "BD-959 {:?}, log {log:?}: {} {}",
        run.status.code(), String::from_utf8_lossy(&run.stdout), String::from_utf8_lossy(&run.stderr));
    for step in [
        "unauthorized", "foreign.world", "short", "no.inputs", "no.append", "missing.nopr",
        "truncated", "wrong.producer", "copied.witness", "producer", "counts", "observation", "timestamp", "calendar",
        "overflow", "negative", "padded", "numeric", "decision", "caught", "missed",
        "manifest.commit", "manifest.stack_lock", "manifest.registry", "manifest.fixtures",
        "missing.source", "candidate.source", "refusal.exit", "refusal.title",
        "missing.replay", "swapped.replay",
        "mismatch", "empty.count", "copied.trace", "wrong.log", "wrong.input",
        "rejected.unchanged", "registered", "filtered", "milestone", "retry", "conflict",
        "original", "unavailable", "failed.child", "changed", "substitution", "substitution.cas_root",
        "substitution.witness_digest", "historical", "unchanged",
        "historical.check", "replacement.pending", "show.replacement", "publish.interrupted",
        "first.writer", "one.append", "recovered.conflict", "recovered.retry",
        "recovered.history", "recovered.check", "recovered.rerun",
        "review.lost", "review.restored", "review.unchanged",
        "source.empty", "source.missing", "source.unknown", "source.unverified",
        "source.forged", "source.disabled", "source.retained", "source.selected",
        "source.lost", "source.pin.lost", "source.restored",
        "lost.client", "lost.conflict", "lost.retry", "lost.history",
        "profile.swapped", "profile.no.pins.0", "profile.no.pins.1", "profile.register.0",
        "profile.register.1", "profile.pair", "profile.partial",
        "restart.conflict", "restart.retry", "restart.earlier", "restart.history", "restart.replay",
    ] {
        assert!(rows.iter().any(|r| r.get("step").and_then(|v| v.as_str()) == Some(step)
            && r.get("verdict").and_then(|v| v.as_str()) == Some("PASS")), "missing {step}");
    }
    assert_eq!(rows.last().unwrap().get("step").and_then(|v| v.as_str()), Some("run.end"));
    assert_eq!(rows.last().unwrap().get("verdict").and_then(|v| v.as_str()), Some("PASS"));
}
