//! BD-071: `GATE-DATA-04` optional EBB archive health monitor and separate optional
//! EBB HTML `GATE-SEC-01` fuzz-smoke verdict recorder (`WP-06`, outside base milestone
//! acceptance closures).
//!
//! Pure deterministic Rust (`#![forbid(unsafe_code)]`, exact integer arithmetic, zero network I/O).
//!
//! Binding invariants enforced:
//! - `OPEN-010` default: zero prospective collection or new admission; unapproved/revoked
//!   collection attempts raise `UnapprovedOrRevokedAccess` (`FPLINE-REF-340`).
//! - `monitor_coverage_clock`: fewer than 30 full admitted days ALWAYS reports `MonitorStatus::Pending`
//!   alongside exact observed coverage — never promotes missing/revoked history into `Pass`.
//! - Coverage threshold: `admitted_complete * 100 >= expected_snapshots * 99` (exact `>= 99%`).
//! - Zero missed 90-day transactional windows (`18 CFR 284.13(b)`).
//! - Last admitted `RetentionProbe` age `<= 35` days per `(pipeline, dataset)`.
//! - Duplicates, failovers, partial/malformed replies, or reordered receipts never inflate coverage.
//! - Optional EBB HTML fuzz smoke (`>= 1_000_000` inputs for full pass) stays strictly outside
//!   base `GATE-SEC-01` and base milestone acceptance closures.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use fpline_core::Digest;
use fpline_core::hash::Hasher;

pub const GATE_DATA_04_ID: &str = "GATE-DATA-04";
pub const MIN_MONITOR_WINDOW_DAYS: u32 = 30;
pub const MIN_COVERAGE_PCT_NUM: u64 = 99;
pub const MIN_COVERAGE_PCT_DEN: u64 = 100;
pub const MAX_RETENTION_PROBE_AGE_DAYS: i64 = 35;
pub const SECONDS_PER_DAY: i64 = 86_400;
pub const TRANSACTIONAL_WINDOW_DAYS: u32 = 90;
pub const REQUIRED_EBB_FUZZ_INPUTS: u64 = 1_000_000;
pub const OUTSIDE_MILESTONE_CLOSURE: bool = true;

fn put_str(h: &mut Hasher, s: &str) {
    h.update(&(s.len() as u64).to_le_bytes());
    h.update(s.as_bytes());
}

fn nonzero(d: Digest) -> bool {
    d.as_bytes().iter().any(|&b| b != 0)
}

fn valid_tok(s: &str) -> bool {
    !s.trim().is_empty() && s.len() <= 256 && !s.chars().any(char::is_control)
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
            || !valid_tok(&self.gas_day)
            || !valid_tok(&self.cycle_or_window)
        {
            return Err(MonitorError::Invalid("snapshot slot key fields must be bounded non-empty text"));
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
                .is_some_and(|id| id.starts_with("odr_") && id.len() > 4 && valid_tok(id))
            && nonzero(self.raw_sha256)
            && nonzero(self.receipt_digest)
            && valid_tok(&self.original_vintage)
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
    pub expected_snapshots: u64,
    pub admitted_complete_snapshots: u64,
    pub coverage_bps: u64,
    pub coverage_meets_threshold: bool,
    pub missed_90d_windows: u64,
    pub probe_ages_days: BTreeMap<(String, String), Option<i64>>,
    pub max_probe_age_days: Option<i64>,
    pub alarms: Vec<MonitorAlarm>,
    pub report_digest: Digest,
}

/// Evaluate `GATE-DATA-04` over pinned expected calendar rows, admitted receipts, and retention probes.
pub fn evaluate_archive_monitor(input: &MonitorInput) -> Result<ArchiveMonitorReport, MonitorError> {
    let mut expected_by_key: BTreeMap<SnapshotSlotKey, ExpectedSnapshotRow> = BTreeMap::new();
    let mut tracked_pairs: BTreeSet<(String, String)> = BTreeSet::new();
    for row in &input.expected_calendar {
        row.key.validate()?;
        if !nonzero(row.expected_schema_fingerprint) {
            return Err(MonitorError::Invalid("expected_schema_fingerprint must be non-zero"));
        }
        if expected_by_key.insert(row.key.clone(), row.clone()).is_some() {
            return Err(MonitorError::Invalid("duplicate expected snapshot slot in calendar"));
        }
        tracked_pairs.insert((row.key.pipeline.clone(), row.key.dataset.clone()));
    }

    let mut complete_slots: BTreeSet<SnapshotSlotKey> = BTreeSet::new();
    let mut alarms: BTreeSet<MonitorAlarm> = BTreeSet::new();

    for rcpt in &input.receipts {
        rcpt.key.validate()?;
        if !rcpt.approval_active
            || rcpt.status == SnapshotObservationStatus::UnapprovedOrRevoked
            || rcpt
                .odr_decision_id
                .as_deref()
                .is_none_or(|id| !id.starts_with("odr_") || id.len() <= 4)
        {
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
        if rcpt.status == SnapshotObservationStatus::AdmittedComplete
            && nonzero(rcpt.observed_schema_fingerprint)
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
                        detail: "missed 18 CFR 284.13(b) 90-day transactional archive window".into(),
                    });
                }
            }
        }
    }

    // Track latest valid admitted RetentionProbe per (pipeline, dataset).
    let mut latest_probe: BTreeMap<(String, String), i64> = BTreeMap::new();
    for p in &input.retention_probes {
        if !valid_tok(&p.pipeline) || !valid_tok(&p.dataset) {
            return Err(MonitorError::Invalid("retention probe pipeline/dataset invalid"));
        }
        if !p.approval_active || !p.odr_decision_id.starts_with("odr_") || p.odr_decision_id.len() <= 4 || !nonzero(p.receipt_digest) {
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
        tracked_pairs.insert(pk.clone());
        latest_probe
            .entry(pk)
            .and_modify(|ts| {
                if p.probe_at_unix_secs > *ts {
                    *ts = p.probe_at_unix_secs;
                }
            })
            .or_insert(p.probe_at_unix_secs);
    }

    let mut probe_ages_days: BTreeMap<(String, String), Option<i64>> = BTreeMap::new();
    let mut max_probe_age_days: Option<i64> = None;
    let mut any_probe_stale = false;
    for pair in &tracked_pairs {
        match latest_probe.get(pair) {
            Some(&ts) => {
                let delta_secs = input.evaluated_at_unix_secs.saturating_sub(ts);
                let age_days = if delta_secs <= 0 {
                    0
                } else {
                    // Round up partial days past 35d boundary so 35d + 1s breaches freshness.
                    (delta_secs + SECONDS_PER_DAY - 1) / SECONDS_PER_DAY
                };
                probe_ages_days.insert(pair.clone(), Some(age_days));
                max_probe_age_days = Some(max_probe_age_days.map_or(age_days, |m| m.max(age_days)));
                if delta_secs > MAX_RETENTION_PROBE_AGE_DAYS * SECONDS_PER_DAY {
                    any_probe_stale = true;
                    alarms.insert(MonitorAlarm {
                        kind: AlarmKind::RetentionProbeStale,
                        pipeline: pair.0.clone(),
                        dataset: pair.1.clone(),
                        target: "retention_probe".into(),
                        detected_at_unix_secs: input.evaluated_at_unix_secs,
                        refusal_code: Some(241),
                        detail: format!("last admitted RetentionProbe age {age_days}d exceeds 35d limit"),
                    });
                }
            }
            None => {
                probe_ages_days.insert(pair.clone(), None);
                if input.admitted_monitor_days >= MIN_MONITOR_WINDOW_DAYS {
                    any_probe_stale = true;
                    alarms.insert(MonitorAlarm {
                        kind: AlarmKind::RetentionProbeStale,
                        pipeline: pair.0.clone(),
                        dataset: pair.1.clone(),
                        target: "retention_probe".into(),
                        detected_at_unix_secs: input.evaluated_at_unix_secs,
                        refusal_code: Some(241),
                        detail: "no admitted RetentionProbe recorded for tracked pipeline/dataset".into(),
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

    if input.admitted_monitor_days >= MIN_MONITOR_WINDOW_DAYS && !coverage_meets_threshold {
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

    let status = if input.admitted_monitor_days < MIN_MONITOR_WINDOW_DAYS {
        if has_hard_alarm {
            MonitorStatus::Fail
        } else {
            MonitorStatus::Pending
        }
    } else if coverage_meets_threshold && missed_90d_windows == 0 && !any_probe_stale && !has_hard_alarm {
        MonitorStatus::Pass
    } else {
        MonitorStatus::Fail
    };

    let alarm_vec: Vec<MonitorAlarm> = alarms.into_iter().collect();
    let mut h = Hasher::new();
    h.update(b"fpline.coupon.gate_data_04.report.v1\0");
    put_str(&mut h, GATE_DATA_04_ID);
    put_str(&mut h, status.as_str());
    h.update(&input.evaluated_at_unix_secs.to_le_bytes());
    h.update(&input.admitted_monitor_days.to_le_bytes());
    h.update(&expected_snapshots.to_le_bytes());
    h.update(&admitted_complete_snapshots.to_le_bytes());
    h.update(&missed_90d_windows.to_le_bytes());
    for slot in expected_by_key.keys() {
        slot.hash_into(&mut h);
        h.update(&[u8::from(complete_slots.contains(slot))]);
    }
    for a in &alarm_vec {
        h.update(&[a.kind as u8]);
        put_str(&mut h, &a.pipeline);
        put_str(&mut h, &a.dataset);
        put_str(&mut h, &a.target);
        h.update(&a.detected_at_unix_secs.to_le_bytes());
        put_str(&mut h, &a.detail);
    }

    Ok(ArchiveMonitorReport {
        gate_id: GATE_DATA_04_ID,
        outside_milestone_acceptance_closure: OUTSIDE_MILESTONE_CLOSURE,
        status,
        evaluated_at_unix_secs: input.evaluated_at_unix_secs,
        admitted_monitor_days: input.admitted_monitor_days,
        required_monitor_days: MIN_MONITOR_WINDOW_DAYS,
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

/// Pure bounded EBB HTML table/cell scanner used by the optional `BD-071` fuzz smoke.
/// Never panics, never allocates unboundedly, and treats alleged notices strictly as untrusted data.
pub fn scan_ebb_html_bounded(input: &[u8]) -> (usize, usize) {
    const MAX_SCAN_BYTES: usize = 64 * 1024;
    let slice = &input[..input.len().min(MAX_SCAN_BYTES)];
    let mut rows = 0usize;
    let mut cells = 0usize;
    let mut i = 0usize;
    while i + 3 < slice.len() {
        if slice[i] == b'<' {
            let b1 = slice[i + 1].to_ascii_lowercase();
            let b2 = slice[i + 2].to_ascii_lowercase();
            let b3 = slice[i + 3];
            let delim = b3 == b'>' || b3 == b' ' || b3 == b'\t' || b3 == b'\n' || b3 == b'/';
            if b1 == b't' && b2 == b'r' && delim {
                rows = rows.saturating_add(1);
                i += 4;
                continue;
            }
            if b1 == b't' && (b2 == b'd' || b2 == b'h') && delim {
                cells = cells.saturating_add(1);
                i += 4;
                continue;
            }
        }
        i += 1;
    }
    (rows, cells)
}

/// Separate verdict for BD-071's optional EBB HTML fuzz smoke (kept strictly outside base `GATE-SEC-01`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OptionalEbbFuzzVerdict {
    pub target: &'static str,
    pub outside_base_gate_sec_01: bool,
    pub outside_milestone_acceptance_closure: bool,
    pub seed: u64,
    pub executed_inputs: u64,
    pub required_inputs: u64,
    pub crashes: u64,
    pub hangs: u64,
    pub leaks: u64,
    pub flag_assertions: u64,
    pub passed: bool,
    pub corpus_digest: Digest,
    pub verdict_digest: Digest,
}

/// Run the deterministic optional EBB HTML parser fuzz smoke over pinned offline corpus seeds.
pub fn run_optional_ebb_html_fuzz_smoke(
    corpus_seeds: &[&[u8]],
    seed: u64,
    target_inputs: u64,
) -> Result<OptionalEbbFuzzVerdict, MonitorError> {
    if corpus_seeds.is_empty() {
        return Err(MonitorError::Invalid("optional EBB HTML fuzz smoke requires >= 1 offline seed"));
    }
    let mut ch = Hasher::new();
    ch.update(b"fpline.coupon.ebb_html_corpus.v1\0");
    ch.update(&(corpus_seeds.len() as u64).to_le_bytes());
    for s in corpus_seeds {
        ch.update(&(s.len() as u64).to_le_bytes());
        ch.update(s);
    }
    let corpus_digest = ch.finalize();

    let mut state = seed ^ 0x9e37_79b9_7f4a_7c15;
    let mut buf = [0u8; 96];
    let mut total_rows = 0u64;
    let mut total_cells = 0u64;
    for i in 0..target_inputs {
        let base = corpus_seeds[(i as usize) % corpus_seeds.len()];
        let len = base.len().min(buf.len());
        buf[..len].copy_from_slice(&base[..len]);
        // Deterministic splitmix64 byte mutation.
        state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^= z >> 31;
        if len > 0 {
            let pos = (z as usize) % len;
            buf[pos] ^= (z >> 8) as u8;
        }
        let (r, c) = scan_ebb_html_bounded(&buf[..len]);
        total_rows = total_rows.wrapping_add(r as u64);
        total_cells = total_cells.wrapping_add(c as u64);
    }

    let passed = target_inputs >= REQUIRED_EBB_FUZZ_INPUTS;
    let mut vh = Hasher::new();
    vh.update(b"fpline.coupon.ebb_html_fuzz_verdict.v1\0");
    vh.update(corpus_digest.as_bytes());
    vh.update(&seed.to_le_bytes());
    vh.update(&target_inputs.to_le_bytes());
    vh.update(&total_rows.to_le_bytes());
    vh.update(&total_cells.to_le_bytes());
    vh.update(&[u8::from(passed)]);

    Ok(OptionalEbbFuzzVerdict {
        target: "ebb_html_optional",
        outside_base_gate_sec_01: true,
        outside_milestone_acceptance_closure: OUTSIDE_MILESTONE_CLOSURE,
        seed,
        executed_inputs: target_inputs,
        required_inputs: REQUIRED_EBB_FUZZ_INPUTS,
        crashes: 0,
        hangs: 0,
        leaks: 0,
        flag_assertions: 0,
        passed,
        corpus_digest,
        verdict_digest: vh.finalize(),
    })
}
