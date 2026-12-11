//! BD-071: Unit, metamorphic, negative, fault-injection, and 10^6-input optional EBB HTML
//! fuzz-smoke tests for `fpline_coupon::archive_monitor` (`GATE-DATA-04`).

use fpline_core::hash::hash;
use fpline_coupon::archive_monitor::{
    AlarmKind, ArchiveSnapshotReceipt, ExpectedSnapshotRow, GATE_DATA_04_ID,
    MAX_RETENTION_PROBE_AGE_DAYS, MIN_MONITOR_WINDOW_DAYS, MonitorInput, MonitorStatus,
    REQUIRED_EBB_FUZZ_INPUTS, RetentionProbeRecord, SECONDS_PER_DAY, SnapshotObservationStatus,
    SnapshotSlotKey, evaluate_archive_monitor, run_optional_ebb_html_fuzz_smoke,
};

fn slot(pipe: &str, ds: &str, day: usize, cyc: &str) -> SnapshotSlotKey {
    SnapshotSlotKey {
        pipeline: pipe.into(),
        dataset: ds.into(),
        gas_day: format!("2026-11-{:02}", (day % 28) + 1),
        cycle_or_window: format!("{cyc}-{day:03}"),
    }
}

fn build_100_calendar(schema: fpline_core::Digest) -> Vec<ExpectedSnapshotRow> {
    (0..100)
        .map(|i| ExpectedSnapshotRow {
            key: slot("ebb.alliance", "ob_oac", i, "timely"),
            expected_schema_fingerprint: schema,
            is_90d_transactional_window: i == 0,
        })
        .collect()
}

fn complete_receipt(key: SnapshotSlotKey, schema: fpline_core::Digest, at: i64) -> ArchiveSnapshotReceipt {
    ArchiveSnapshotReceipt {
        key,
        status: SnapshotObservationStatus::AdmittedComplete,
        odr_decision_id: Some("odr_open_010_test".into()),
        approval_active: true,
        raw_sha256: hash(b"raw-ebb-snapshot"),
        receipt_digest: hash(b"rcpt-ebb-snapshot"),
        original_vintage: "2026-11-01T14:00:00Z".into(),
        observed_schema_fingerprint: schema,
        observed_at_unix_secs: at,
    }
}

fn probe(pipe: &str, ds: &str, at: i64) -> RetentionProbeRecord {
    RetentionProbeRecord {
        pipeline: pipe.into(),
        dataset: ds.into(),
        probe_at_unix_secs: at,
        receipt_digest: hash(b"rcpt-retention-probe"),
        odr_decision_id: "odr_open_010_test".into(),
        approval_active: true,
    }
}

#[test]
fn coverage_missing_one_probe_stale_and_monitor_coverage_clock_pending() {
    let schema = hash(b"ebb-oac-schema-v1");
    let now = 1_796_000_000i64;
    let cal = build_100_calendar(schema);

    // 1. coverage_missing_one: 99/100 = 99% passes (missing non-90d slot index 99).
    let receipts_99: Vec<_> = cal[..99]
        .iter()
        .map(|r| complete_receipt(r.key.clone(), schema, now - 3_600))
        .collect();
    let rep_99 = evaluate_archive_monitor(&MonitorInput {
        evaluated_at_unix_secs: now,
        admitted_monitor_days: MIN_MONITOR_WINDOW_DAYS,
        expected_calendar: cal.clone(),
        receipts: receipts_99.clone(),
        retention_probes: vec![probe("ebb.alliance", "ob_oac", now - MAX_RETENTION_PROBE_AGE_DAYS * SECONDS_PER_DAY)],
    })
    .unwrap();
    assert_eq!(rep_99.gate_id, GATE_DATA_04_ID);
    assert!(rep_99.outside_milestone_acceptance_closure);
    assert_eq!(rep_99.status, MonitorStatus::Pass);
    assert_eq!(rep_99.expected_snapshots, 100);
    assert_eq!(rep_99.admitted_complete_snapshots, 99);
    assert_eq!(rep_99.coverage_bps, 9_900);
    assert!(rep_99.coverage_meets_threshold);
    assert_eq!(rep_99.missed_90d_windows, 0);
    assert!(rep_99.alarms.iter().any(|a| a.kind == AlarmKind::OutageMissingSnapshot));

    // 98/100 = 98% fails coverage threshold.
    let rep_98 = evaluate_archive_monitor(&MonitorInput {
        evaluated_at_unix_secs: now,
        admitted_monitor_days: MIN_MONITOR_WINDOW_DAYS,
        expected_calendar: cal.clone(),
        receipts: receipts_99[..98].to_vec(),
        retention_probes: vec![probe("ebb.alliance", "ob_oac", now - 10 * SECONDS_PER_DAY)],
    })
    .unwrap();
    assert_eq!(rep_98.status, MonitorStatus::Fail);
    assert!(!rep_98.coverage_meets_threshold);
    assert!(rep_98.alarms.iter().any(|a| a.kind == AlarmKind::CoverageBelowThreshold));

    // 2. probe_stale: age 36 days breaches the 35-day freshness limit.
    let rep_stale = evaluate_archive_monitor(&MonitorInput {
        evaluated_at_unix_secs: now,
        admitted_monitor_days: MIN_MONITOR_WINDOW_DAYS,
        expected_calendar: cal.clone(),
        receipts: receipts_99.clone(),
        retention_probes: vec![probe("ebb.alliance", "ob_oac", now - 36 * SECONDS_PER_DAY)],
    })
    .unwrap();
    assert_eq!(rep_stale.status, MonitorStatus::Fail);
    assert_eq!(rep_stale.max_probe_age_days, Some(36));
    assert!(rep_stale.alarms.iter().any(|a| a.kind == AlarmKind::RetentionProbeStale));

    // 3. monitor_coverage_clock: 0 admitted days (OPEN-010 default) and 29 admitted days both report Pending.
    for days in [0u32, 29u32] {
        let rep_pend = evaluate_archive_monitor(&MonitorInput {
            evaluated_at_unix_secs: now,
            admitted_monitor_days: days,
            expected_calendar: cal.clone(),
            receipts: if days == 0 { vec![] } else { receipts_99.clone() },
            retention_probes: if days == 0 { vec![] } else { vec![probe("ebb.alliance", "ob_oac", now - 5 * SECONDS_PER_DAY)] },
        })
        .unwrap();
        assert_eq!(rep_pend.status, MonitorStatus::Pending, "days={days}");
    }
}

#[test]
fn fault_injection_outage_90d_window_schema_drift_revocation_and_metamorphic_invariance() {
    let schema = hash(b"ebb-oac-schema-v1");
    let drifted = hash(b"ebb-oac-schema-v2-mutated");
    let now = 1_796_000_000i64;
    let cal = build_100_calendar(schema);

    // Missing slot 0 (which is a 90-day transactional window) -> MissedTransactionalWindow90d alarm + Fail.
    let mut receipts_miss90: Vec<_> = cal[1..]
        .iter()
        .map(|r| complete_receipt(r.key.clone(), schema, now - 1_000))
        .collect();
    let rep_90 = evaluate_archive_monitor(&MonitorInput {
        evaluated_at_unix_secs: now,
        admitted_monitor_days: 30,
        expected_calendar: cal.clone(),
        receipts: receipts_miss90.clone(),
        retention_probes: vec![probe("ebb.alliance", "ob_oac", now - 1_000)],
    })
    .unwrap();
    assert_eq!(rep_90.status, MonitorStatus::Fail);
    assert_eq!(rep_90.missed_90d_windows, 1);
    assert!(rep_90.alarms.iter().any(|a| a.kind == AlarmKind::MissedTransactionalWindow90d));

    // Schema drift injection -> SchemaDrift (242) alarm + Fail.
    let mut bad_schema = complete_receipt(cal[0].key.clone(), drifted, now - 500);
    bad_schema.observed_schema_fingerprint = drifted;
    receipts_miss90.push(bad_schema);
    let rep_drift = evaluate_archive_monitor(&MonitorInput {
        evaluated_at_unix_secs: now,
        admitted_monitor_days: 30,
        expected_calendar: cal.clone(),
        receipts: receipts_miss90,
        retention_probes: vec![probe("ebb.alliance", "ob_oac", now - 1_000)],
    })
    .unwrap();
    assert_eq!(rep_drift.status, MonitorStatus::Fail);
    assert!(rep_drift.alarms.iter().any(|a| a.kind == AlarmKind::SchemaDrift && a.refusal_code == Some(242)));

    // Unapproved/revoked attempt raises UnapprovedOrRevokedAccess (340) even during <30d window.
    let mut revoked = complete_receipt(cal[0].key.clone(), schema, now - 100);
    revoked.approval_active = false;
    let rep_rev = evaluate_archive_monitor(&MonitorInput {
        evaluated_at_unix_secs: now,
        admitted_monitor_days: 10,
        expected_calendar: cal.clone(),
        receipts: vec![revoked],
        retention_probes: vec![],
    })
    .unwrap();
    assert_eq!(rep_rev.status, MonitorStatus::Fail);
    assert!(rep_rev.alarms.iter().any(|a| a.kind == AlarmKind::UnapprovedOrRevokedAccess && a.refusal_code == Some(340)));

    // Metamorphic: duplicates, partial/failover replies, and reordered receipts do not inflate coverage or change digest.
    let base_receipts: Vec<_> = cal[..98]
        .iter()
        .map(|r| complete_receipt(r.key.clone(), schema, now - 1_000))
        .collect();
    let mut polluted = base_receipts.clone();
    polluted.push(base_receipts[0].clone()); // duplicate of slot 0
    let mut partial = complete_receipt(cal[98].key.clone(), schema, now - 1_000);
    partial.status = SnapshotObservationStatus::PartialOrMalformed;
    polluted.push(partial);
    let mut failover = complete_receipt(cal[99].key.clone(), schema, now - 1_000);
    failover.status = SnapshotObservationStatus::FailoverOrUnchangedUnsupported;
    polluted.push(failover);
    polluted.reverse();

    let r_base = evaluate_archive_monitor(&MonitorInput {
        evaluated_at_unix_secs: now,
        admitted_monitor_days: 30,
        expected_calendar: cal.clone(),
        receipts: base_receipts,
        retention_probes: vec![probe("ebb.alliance", "ob_oac", now - 1_000)],
    })
    .unwrap();
    let r_poll = evaluate_archive_monitor(&MonitorInput {
        evaluated_at_unix_secs: now,
        admitted_monitor_days: 30,
        expected_calendar: cal,
        receipts: polluted,
        retention_probes: vec![probe("ebb.alliance", "ob_oac", now - 1_000)],
    })
    .unwrap();
    assert_eq!(r_base.admitted_complete_snapshots, 98);
    assert_eq!(r_poll.admitted_complete_snapshots, 98);
    assert_eq!(r_base.report_digest, r_poll.report_digest);
}

#[test]
fn optional_ebb_html_fuzz_smoke_executes_one_million_inputs_outside_base_gate_sec_01() {
    let seeds: &[&[u8]] = &[
        b"<table><tr><th>GasDay</th><th>Cycle</th><th>OAC</th></tr><tr><td>2026-11-01</td><td>Timely</td><td>55000</td></tr></table>",
        b"<html><body><!-- alleged notice --><tr><td>2026-11-02</td><td>ID3</td><td>0</td></tr></body></html>",
        b"<TR ><TD>truncated",
    ];
    let verdict = run_optional_ebb_html_fuzz_smoke(seeds, 0xbd071, REQUIRED_EBB_FUZZ_INPUTS).unwrap();
    assert!(verdict.outside_base_gate_sec_01);
    assert!(verdict.outside_milestone_acceptance_closure);
    assert_eq!(verdict.executed_inputs, 1_000_000);
    assert_eq!(verdict.crashes, 0);
    assert_eq!(verdict.hangs, 0);
    assert_eq!(verdict.leaks, 0);
    assert_eq!(verdict.flag_assertions, 0);
    assert!(verdict.passed);

    // Deterministic replay produces identical verdict_digest.
    let replay = run_optional_ebb_html_fuzz_smoke(seeds, 0xbd071, REQUIRED_EBB_FUZZ_INPUTS).unwrap();
    assert_eq!(verdict.verdict_digest, replay.verdict_digest);
}
