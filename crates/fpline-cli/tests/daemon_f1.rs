//! Tests for `fpline` daemon transport, §39.11 F1 stopped-daemon exit 4, and Public snapshot fallback (BD-045).

use std::fs;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use fpline_verbs::wire::{JsonValue, validate_ndjson};

#[test]
fn stopped_daemon_refuses_reads_and_writes_with_exit_4_and_valid_envelope() {
    for args in [
        vec!["doctor"],
        vec!["log", "show", "--context", "CELL-FIL"],
        vec!["filing", "query"],
        vec!["filing", "ingest", "--fact-id", "f1", "--amount-mantissa", "100"],
        vec!["repair", "prepare", "--context", "CELL-FIL"],
        vec!["cert", "show", "--cert-id", "cert_001"],
        vec!["explain", "FPLINE-REF-381"],
        vec!["packet", "prepare", "--kind", "ratebase"],
        vec![
            "ratebase",
            "pct",
            "--prior-rate-units",
            "10000",
            "--proposed-rate-units",
            "11500",
        ],
        vec![
            "ratebase",
            "kahn",
            "--ppi-base",
            "200",
            "--ppi-end",
            "220",
            "--rows-json",
            "[]",
        ],
        vec![
            "forecast",
            "register",
            "--question-id",
            "Q1",
            "--law-kind",
            "interval",
            "--lower",
            "90",
            "--upper",
            "110",
            "--alpha",
            "0.2",
        ],
        vec![
            "crosswalk",
            "normalize",
            "--name",
            "Alliance Pipeline L.P.",
            "--scheme",
            "ferc_cid",
            "--identifier",
            "C000118",
        ],
    ] {
        let out = Command::new(env!("CARGO_BIN_EXE_fpline"))
            .args(&args)
            .env_remove("FPLINE_SOCKET")
            .env_remove("FPLINE_PUBLIC_SNAPSHOT")
            .output()
            .expect("spawn fpline");
        assert_eq!(
            out.status.code(),
            Some(4),
            "expected F1 exit 4 for {args:?}, got {:?}",
            out
        );
        assert_eq!(out.stdout.iter().filter(|b| **b == b'\n').count(), 1);
        let env = validate_ndjson(&out.stdout).expect("schema-valid FMT-ENV-1 terminal line");
        let refusal = env.refusal().expect("refusal payload");
        assert_eq!(refusal.code(), 542);
    }
}

#[test]
fn stopped_daemon_serves_pre_exported_f1_public_snapshot_marked_stale() {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let snap = std::env::temp_dir().join(format!("fpline-f1-snap-{nanos}.json"));
    fs::write(
        &snap,
        br#"{"anchor":"anc_0000000000000007","lane":"public","stale":true,"projection_backend":"segments-only"}"#,
    )
    .expect("write snapshot");

    let out = Command::new(env!("CARGO_BIN_EXE_fpline"))
        .args(["anchor", "show", "--public-snapshot"])
        .arg(&snap)
        .env_remove("FPLINE_SOCKET")
        .output()
        .expect("spawn fpline");
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    let env = validate_ndjson(&out.stdout).expect("valid FMT-ENV-1 envelope");
    assert_eq!(env.anchor(), Some("anc_0000000000000007"));
    assert_eq!(env.data()["stale"], JsonValue::Bool(true));
    assert_eq!(env.data()["served_offline_f1"], JsonValue::Bool(true));
}
