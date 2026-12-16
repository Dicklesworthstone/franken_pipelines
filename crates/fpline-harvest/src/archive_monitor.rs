//! BD-071. Deterministic evaluation of a supplied archive calendar and its
//! original observations. No collection, registration or network transport.
//! The evidence owner must independently establish authority and custody.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use fpline_core::Digest;
use fpline_core::hash::Hasher;
use fpline_registry::open_queue::parse_iso_timestamp_unix_secs;
use fpline_time::CivilDate;

pub const GATE_DATA_04_ID: &str = "GATE-DATA-04";
pub const MIN_MONITOR_WINDOW_DAYS: u32 = 30;
pub const MIN_COVERAGE_PCT_NUM: u64 = 99;
pub const MIN_COVERAGE_PCT_DEN: u64 = 100;
pub const MAX_RETENTION_PROBE_AGE_DAYS: i64 = 35;
pub const SECONDS_PER_DAY: i64 = 86_400;
pub const TRANSACTIONAL_WINDOW_DAYS: u32 = 90;
pub const OUTSIDE_MILESTONE_CLOSURE: bool = true;

fn put_str(h: &mut Hasher, s: &str) {
    h.update(&(s.len() as u64).to_le_bytes());
    h.update(s.as_bytes());
}

fn nonzero(d: Digest) -> bool {
    d.as_bytes().iter().any(|&b| b != 0)
}

fn valid_tok(s: &str) -> bool {
    !s.is_empty() && s == s.trim() && s.len() <= 256 && !s.chars().any(char::is_control)
}

pub fn valid_decision_ref(id: &str) -> bool {
    valid_tok(id)
        && id.strip_prefix("odr_").is_some_and(|suffix| {
            !suffix.is_empty()
                && suffix
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
        })
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum MonitorError {
    Invalid(&'static str),
}

impl fmt::Display for MonitorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(msg) => write!(f, "GATE-DATA-04 invalid input: {msg}"),
        }
    }
}

impl std::error::Error for MonitorError {}

/// Canonical expected snapshot key `(pipeline, dataset, gas_day, cycle_or_window)`.
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct SnapshotSlotKey {
    pub pipeline: String,
    pub dataset: String,
    pub gas_day: String,
    pub cycle_or_window: String,
}

impl SnapshotSlotKey {
    pub fn validate(&self) -> Result<(), MonitorError> {
        if !valid_tok(&self.pipeline)
            || !valid_tok(&self.dataset)
            || self.gas_day.parse::<CivilDate>().is_err()
            || self.pipeline == "ebb.ioc"
            || !valid_tok(&self.cycle_or_window)
        {
            return Err(MonitorError::Invalid(
                "expected archive slot with canonical gas day",
            ));
        }
        Ok(())
    }

    fn hash_into(&self, h: &mut Hasher) {
        put_str(h, &self.pipeline);
        put_str(h, &self.dataset);
        put_str(h, &self.gas_day);
        put_str(h, &self.cycle_or_window);
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ExpectedSnapshotRow {
    pub key: SnapshotSlotKey,
    pub expected_schema_fingerprint: Digest,
    pub is_90d_transactional_window: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum SnapshotObservationStatus {
    AdmittedComplete,
    PartialOrMalformed,
    FailoverOrUnchangedUnsupported,
    OutageMissing,
    UnapprovedOrRevoked,
}

/// One admitted (or fault-injected) observation for an expected archive slot.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ArchiveSnapshotReceipt {
    pub key: SnapshotSlotKey,
    pub status: SnapshotObservationStatus,
    pub odr_decision_id: Option<String>,
    pub approval_active: bool,
    pub raw_sha256: Digest,
    pub receipt_digest: Digest,
    pub original_vintage: String,
    pub observed_schema_fingerprint: Digest,
    pub observed_at_unix_secs: i64,
}

impl ArchiveSnapshotReceipt {
    fn is_eligible_complete(&self, expected_schema: Digest) -> bool {
        self.status == SnapshotObservationStatus::AdmittedComplete
            && self.approval_active
            && self
                .odr_decision_id
                .as_deref()
                .is_some_and(valid_decision_ref)
            && nonzero(self.raw_sha256)
            && nonzero(self.receipt_digest)
            && valid_tok(&self.original_vintage)
            && parse_iso_timestamp_unix_secs(&self.original_vintage)
                .is_ok_and(|publication| publication <= self.observed_at_unix_secs)
            && nonzero(self.observed_schema_fingerprint)
            && self.observed_schema_fingerprint == expected_schema
    }
}

/// Admitted `RetentionProbe` record for one `(pipeline, dataset)` pair.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RetentionProbeRecord {
    pub pipeline: String,
    pub dataset: String,
    pub probe_at_unix_secs: i64,
    pub receipt_digest: Digest,
    pub odr_decision_id: String,
    pub approval_active: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum AlarmKind {
    OutageMissingSnapshot,
    SchemaDrift,
    MissedTransactionalWindow90d,
    RetentionProbeStale,
    UnapprovedOrRevokedAccess,
    CoverageBelowThreshold,
}

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct MonitorAlarm {
    pub kind: AlarmKind,
    pub pipeline: String,
    pub dataset: String,
    pub target: String,
    pub detected_at_unix_secs: i64,
    pub refusal_code: Option<u16>,
    pub detail: String,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MonitorStatus {
    /// Fewer than 30 full admitted monitoring days (or default OPEN-010 with 0 admitted days).
    Pending,
    Pass,
    Fail,
}

impl MonitorStatus {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Pass => "pass",
            Self::Fail => "fail",
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MonitorInput {
    pub evaluated_at_unix_secs: i64,
    pub admitted_monitor_days: u32,
    pub expected_calendar: Vec<ExpectedSnapshotRow>,
    pub receipts: Vec<ArchiveSnapshotReceipt>,
    pub retention_probes: Vec<RetentionProbeRecord>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ArchiveMonitorReport {
    pub gate_id: &'static str,
    pub outside_milestone_acceptance_closure: bool,
    pub status: MonitorStatus,
    pub evaluated_at_unix_secs: i64,
    pub admitted_monitor_days: u32,
    pub required_monitor_days: u32,
    /// Number of distinct gas days in the selected contiguous calendar.
    pub calendar_days: u32,
    pub window_complete: bool,
    pub expected_snapshots: u64,
    pub admitted_complete_snapshots: u64,
    pub coverage_bps: u64,
    pub coverage_meets_threshold: bool,
    pub missed_90d_windows: u64,
    pub probe_ages_days: BTreeMap<(String, String), Option<i64>>,
    pub max_probe_age_days: Option<i64>,
    pub latest_probe_receipts: BTreeMap<(String, String), Digest>,
    pub distinct_admissions: u64,
    pub disallowed_admissions: u64,
    pub alarms: Vec<MonitorAlarm>,
    pub report_digest: Digest,
}

/// Evaluate `GATE-DATA-04` over pinned expected calendar rows, admitted receipts, and retention probes.
pub fn evaluate_archive_monitor(
    input: &MonitorInput,
) -> Result<ArchiveMonitorReport, MonitorError> {
    let mut dates = BTreeSet::new();
    let mut expected_by_key: BTreeMap<SnapshotSlotKey, ExpectedSnapshotRow> = BTreeMap::new();
    let mut tracked_pairs: BTreeSet<(String, String)> = BTreeSet::new();
    for row in &input.expected_calendar {
        row.key.validate()?;
        let date = row
            .key
            .gas_day
            .parse::<CivilDate>()
            .map_err(|_| MonitorError::Invalid("invalid gas day"))?
            .unix_days();
        if date > input.evaluated_at_unix_secs.div_euclid(SECONDS_PER_DAY) {
            return Err(MonitorError::Invalid(
                "calendar extends beyond evaluation cut",
            ));
        }
        dates.insert(date);
        if !nonzero(row.expected_schema_fingerprint) {
            return Err(MonitorError::Invalid(
                "expected_schema_fingerprint must be non-zero",
            ));
        }
        if expected_by_key
            .insert(row.key.clone(), row.clone())
            .is_some()
        {
            return Err(MonitorError::Invalid(
                "duplicate expected snapshot slot in calendar",
            ));
        }
        tracked_pairs.insert((row.key.pipeline.clone(), row.key.dataset.clone()));
    }

    if dates.len() > MIN_MONITOR_WINDOW_DAYS as usize
        || dates
            .iter()
            .zip(dates.iter().skip(1))
            .any(|(a, b)| *b != *a + 1)
    {
        return Err(MonitorError::Invalid(
            "select one contiguous window of at most 30 gas days",
        ));
    }
    let calendar_days = dates.len() as u32;
    let window_complete = input.admitted_monitor_days >= MIN_MONITOR_WINDOW_DAYS
        && calendar_days == MIN_MONITOR_WINDOW_DAYS;
    let mut complete_slots: BTreeSet<SnapshotSlotKey> = BTreeSet::new();
    let mut lineage = BTreeMap::new();
    let mut denied = BTreeSet::new();
    let mut alarms: BTreeSet<MonitorAlarm> = BTreeSet::new();

    for rcpt in &input.receipts {
        rcpt.key.validate()?;
        if rcpt.observed_at_unix_secs > input.evaluated_at_unix_secs {
            return Err(MonitorError::Invalid(
                "snapshot observed after evaluation cut",
            ));
        }
        if !rcpt.approval_active
            || rcpt.status == SnapshotObservationStatus::UnapprovedOrRevoked
            || rcpt
                .odr_decision_id
                .as_deref()
                .is_none_or(|id| !valid_decision_ref(id))
        {
            denied.insert(rcpt.receipt_digest);
            alarms.insert(MonitorAlarm {
                kind: AlarmKind::UnapprovedOrRevokedAccess,
                pipeline: rcpt.key.pipeline.clone(),
                dataset: rcpt.key.dataset.clone(),
                target: format!("{}:{}", rcpt.key.gas_day, rcpt.key.cycle_or_window),
                detected_at_unix_secs: rcpt.observed_at_unix_secs,
                refusal_code: Some(340),
                detail: "unapproved or revoked EBB archive receipt rejected under OPEN-010".into(),
            });
            continue;
        }
        let Some(exp) = expected_by_key.get(&rcpt.key) else {
            continue;
        };
        if (rcpt.status == SnapshotObservationStatus::AdmittedComplete
            || (rcpt.status == SnapshotObservationStatus::PartialOrMalformed
                && nonzero(rcpt.observed_schema_fingerprint)))
            && rcpt.observed_schema_fingerprint != exp.expected_schema_fingerprint
        {
            alarms.insert(MonitorAlarm {
                kind: AlarmKind::SchemaDrift,
                pipeline: rcpt.key.pipeline.clone(),
                dataset: rcpt.key.dataset.clone(),
                target: format!("{}:{}", rcpt.key.gas_day, rcpt.key.cycle_or_window),
                detected_at_unix_secs: rcpt.observed_at_unix_secs,
                refusal_code: Some(242),
                detail: "EBB archive snapshot schema fingerprint drifted from expected pin".into(),
            });
            continue;
        }
        if rcpt.is_eligible_complete(exp.expected_schema_fingerprint) {
            // Several slots may share a raw response. A slot receipt, however,
            // identifies one observation and cannot be relabelled for another.
            if lineage
                .insert(rcpt.receipt_digest, rcpt)
                .is_some_and(|prior| prior != rcpt)
            {
                return Err(MonitorError::Invalid(
                    "conflicting snapshot receipt lineage",
                ));
            }
            complete_slots.insert(rcpt.key.clone());
        }
    }

    let mut missed_90d_windows: u64 = 0;
    let collection_started = input.admitted_monitor_days > 0;
    for (slot, exp) in &expected_by_key {
        if !complete_slots.contains(slot) {
            if collection_started {
                alarms.insert(MonitorAlarm {
                    kind: AlarmKind::OutageMissingSnapshot,
                    pipeline: slot.pipeline.clone(),
                    dataset: slot.dataset.clone(),
                    target: format!("{}:{}", slot.gas_day, slot.cycle_or_window),
                    detected_at_unix_secs: input.evaluated_at_unix_secs,
                    refusal_code: None,
                    detail: "expected EBB archive snapshot missing or incomplete".into(),
                });
                if exp.is_90d_transactional_window {
                    missed_90d_windows = missed_90d_windows.saturating_add(1);
                    alarms.insert(MonitorAlarm {
                        kind: AlarmKind::MissedTransactionalWindow90d,
                        pipeline: slot.pipeline.clone(),
                        dataset: slot.dataset.clone(),
                        target: format!("{}:{}", slot.gas_day, slot.cycle_or_window),
                        detected_at_unix_secs: input.evaluated_at_unix_secs,
                        refusal_code: None,
                        detail: "missed 18 CFR 284.13(b) 90-day transactional archive window"
                            .into(),
                    });
                }
            }
        }
    }

    // Track latest valid admitted RetentionProbe per (pipeline, dataset).
    let mut latest_probe: BTreeMap<(String, String), &RetentionProbeRecord> = BTreeMap::new();
    let mut probes = BTreeMap::new();
    for p in &input.retention_probes {
        if !valid_tok(&p.pipeline) || !valid_tok(&p.dataset) {
            return Err(MonitorError::Invalid(
                "retention probe pipeline/dataset invalid",
            ));
        }
        if p.probe_at_unix_secs > input.evaluated_at_unix_secs {
            return Err(MonitorError::Invalid("probe observed after evaluation cut"));
        }
        if !p.approval_active
            || !valid_decision_ref(&p.odr_decision_id)
            || !nonzero(p.receipt_digest)
        {
            denied.insert(p.receipt_digest);
            alarms.insert(MonitorAlarm {
                kind: AlarmKind::UnapprovedOrRevokedAccess,
                pipeline: p.pipeline.clone(),
                dataset: p.dataset.clone(),
                target: "retention_probe".into(),
                detected_at_unix_secs: p.probe_at_unix_secs,
                refusal_code: Some(340),
                detail: "unapproved or revoked RetentionProbe rejected".into(),
            });
            continue;
        }
        let pk = (p.pipeline.clone(), p.dataset.clone());
        if !tracked_pairs.contains(&pk) {
            continue;
        }
        if lineage.contains_key(&p.receipt_digest)
            || probes
                .insert(p.receipt_digest, p)
                .is_some_and(|prior| prior != p)
        {
            return Err(MonitorError::Invalid("conflicting probe receipt lineage"));
        }
        latest_probe
            .entry(pk)
            .and_modify(|current| {
                if (p.probe_at_unix_secs, p.receipt_digest)
                    > (current.probe_at_unix_secs, current.receipt_digest)
                {
                    *current = p;
                }
            })
            .or_insert(p);
    }

    let mut probe_ages_days: BTreeMap<(String, String), Option<i64>> = BTreeMap::new();
    let mut max_probe_age_days: Option<i64> = None;
    let mut any_probe_stale = false;
    for pair in &tracked_pairs {
        match latest_probe.get(pair) {
            Some(p) => {
                let delta_secs = input.evaluated_at_unix_secs.abs_diff(p.probe_at_unix_secs);
                let age_days = delta_secs.div_ceil(SECONDS_PER_DAY as u64) as i64;
                probe_ages_days.insert(pair.clone(), Some(age_days));
                max_probe_age_days = Some(max_probe_age_days.map_or(age_days, |m| m.max(age_days)));
                if age_days > MAX_RETENTION_PROBE_AGE_DAYS {
                    any_probe_stale = true;
                    alarms.insert(MonitorAlarm {
                        kind: AlarmKind::RetentionProbeStale,
                        pipeline: pair.0.clone(),
                        dataset: pair.1.clone(),
                        target: "retention_probe".into(),
                        detected_at_unix_secs: input.evaluated_at_unix_secs,
                        refusal_code: Some(241),
                        detail: format!(
                            "last admitted RetentionProbe age {age_days}d exceeds 35d limit"
                        ),
                    });
                }
            }
            None => {
                probe_ages_days.insert(pair.clone(), None);
                if window_complete {
                    any_probe_stale = true;
                    alarms.insert(MonitorAlarm {
                        kind: AlarmKind::RetentionProbeStale,
                        pipeline: pair.0.clone(),
                        dataset: pair.1.clone(),
                        target: "retention_probe".into(),
                        detected_at_unix_secs: input.evaluated_at_unix_secs,
                        refusal_code: Some(241),
                        detail: "no admitted RetentionProbe recorded for tracked pipeline/dataset"
                            .into(),
                    });
                }
            }
        }
    }

    let expected_snapshots = expected_by_key.len() as u64;
    let admitted_complete_snapshots = complete_slots.len() as u64;
    let coverage_bps = if expected_snapshots == 0 {
        0
    } else {
        admitted_complete_snapshots.saturating_mul(10_000) / expected_snapshots
    };
    let coverage_meets_threshold = expected_snapshots > 0
        && admitted_complete_snapshots.saturating_mul(MIN_COVERAGE_PCT_DEN)
            >= expected_snapshots.saturating_mul(MIN_COVERAGE_PCT_NUM);

    if window_complete && !coverage_meets_threshold {
        alarms.insert(MonitorAlarm {
            kind: AlarmKind::CoverageBelowThreshold,
            pipeline: "*".into(),
            dataset: "*".into(),
            target: "30d_window".into(),
            detected_at_unix_secs: input.evaluated_at_unix_secs,
            refusal_code: None,
            detail: format!(
                "admitted complete coverage {admitted_complete_snapshots}/{expected_snapshots} below 99% threshold"
            ),
        });
    }

    let has_hard_alarm = alarms.iter().any(|a| {
        matches!(
            a.kind,
            AlarmKind::SchemaDrift
                | AlarmKind::MissedTransactionalWindow90d
                | AlarmKind::RetentionProbeStale
                | AlarmKind::UnapprovedOrRevokedAccess
                | AlarmKind::CoverageBelowThreshold
        )
    });

    let status = if !window_complete {
        if !denied.is_empty() {
            MonitorStatus::Fail
        } else {
            MonitorStatus::Pending
        }
    } else if coverage_meets_threshold
        && missed_90d_windows == 0
        && !any_probe_stale
        && !has_hard_alarm
    {
        MonitorStatus::Pass
    } else {
        MonitorStatus::Fail
    };

    let alarm_vec: Vec<MonitorAlarm> = alarms.into_iter().collect();
    let mut h = Hasher::new();
    h.update(b"fpline.coupon.gate_data_04.report.v2\0");
    put_str(&mut h, GATE_DATA_04_ID);
    put_str(&mut h, status.as_str());
    h.update(&input.evaluated_at_unix_secs.to_le_bytes());
    h.update(&input.admitted_monitor_days.to_le_bytes());
    h.update(&expected_snapshots.to_le_bytes());
    h.update(&admitted_complete_snapshots.to_le_bytes());
    h.update(&missed_90d_windows.to_le_bytes());
    for (slot, row) in &expected_by_key {
        slot.hash_into(&mut h);
        h.update(row.expected_schema_fingerprint.as_bytes());
        h.update(&[u8::from(row.is_90d_transactional_window)]);
        h.update(&[u8::from(complete_slots.contains(slot))]);
    }
    h.update(&(lineage.len() as u64).to_le_bytes());
    for (id, receipt) in &lineage {
        h.update(id.as_bytes());
        receipt.key.hash_into(&mut h);
        h.update(receipt.raw_sha256.as_bytes());
        put_str(&mut h, &receipt.original_vintage);
        put_str(
            &mut h,
            receipt.odr_decision_id.as_deref().unwrap_or_default(),
        );
        h.update(&receipt.observed_at_unix_secs.to_le_bytes());
    }
    h.update(&(latest_probe.len() as u64).to_le_bytes());
    for ((pipeline, dataset), probe) in &latest_probe {
        put_str(&mut h, pipeline);
        put_str(&mut h, dataset);
        h.update(probe.receipt_digest.as_bytes());
        h.update(&probe.probe_at_unix_secs.to_le_bytes());
        put_str(&mut h, &probe.odr_decision_id);
    }
    h.update(&(denied.len() as u64).to_le_bytes());
    for id in &denied {
        h.update(id.as_bytes());
    }
    h.update(&(alarm_vec.len() as u64).to_le_bytes());
    for a in &alarm_vec {
        h.update(&[a.kind as u8]);
        put_str(&mut h, &a.pipeline);
        put_str(&mut h, &a.dataset);
        put_str(&mut h, &a.target);
        h.update(&a.detected_at_unix_secs.to_le_bytes());
        h.update(&a.refusal_code.unwrap_or_default().to_le_bytes());
        put_str(&mut h, &a.detail);
    }

    Ok(ArchiveMonitorReport {
        gate_id: GATE_DATA_04_ID,
        outside_milestone_acceptance_closure: OUTSIDE_MILESTONE_CLOSURE,
        status,
        evaluated_at_unix_secs: input.evaluated_at_unix_secs,
        admitted_monitor_days: input.admitted_monitor_days,
        required_monitor_days: MIN_MONITOR_WINDOW_DAYS,
        calendar_days,
        window_complete,
        latest_probe_receipts: latest_probe
            .into_iter()
            .map(|(k, p)| (k, p.receipt_digest))
            .collect(),
        distinct_admissions: (lineage.len() + probes.len()) as u64,
        disallowed_admissions: denied.len() as u64,
        expected_snapshots,
        admitted_complete_snapshots,
        coverage_bps,
        coverage_meets_threshold,
        missed_90d_windows,
        probe_ages_days,
        max_probe_age_days,
        alarms: alarm_vec,
        report_digest: h.finalize(),
    })
}
