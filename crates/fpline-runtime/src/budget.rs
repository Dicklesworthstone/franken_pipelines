//! Budget classes, deadline enforcement, episodic checkpoints, and uncertain-commit
//! reconciliation (§39.9, BD-022).

use asupersync::types::{Budget, Time};
use fpline_core::determinism::{ClassifiedOutput, OutputClass};
use fpline_core::hash::Digest;
use std::collections::BTreeMap;
use std::fmt;
use std::time::Duration;

/// Durable commit target p99 deadline (250 ms) and scheduler priority (200).
pub const DURABLE_COMMIT_DEADLINE_MS: u64 = 250;
pub const DURABLE_COMMIT_PRIORITY: u8 = 200;

/// Episodic commit per-batch deadline target (1 ms).
pub const EPISODIC_COMMIT_DEADLINE_MS: u64 = 1;

/// Simworker resource envelope (frankensim RULE 1.1: 16 GiB, 8 cores, 1 hour).
pub const SIMWORKER_MEMORY_BYTES: u64 = 16 * 1024 * 1024 * 1024;
pub const SIMWORKER_CORES: u32 = 8;
pub const SIMWORKER_DEADLINE_SECS: u64 = 3_600;

/// FA post budgets (debug vs target).
pub const FA_POST_DEBUG_DEADLINE_SECS: u64 = 120;
pub const FA_POST_TARGET_DEADLINE_SECS: u64 = 10;

/// Typed runtime refusal codes owned by §39.9 / §40 / §7.6.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum RuntimeRefusalCode {
    /// 501 `SecondAsupersyncId` (exit 8)
    SecondAsupersyncId = 501,
    /// 502 `CxOutsideConfined` (exit 8)
    CxOutsideConfined = 502,
    /// 505 `Indeterminate` (exit 9)
    Indeterminate = 505,
    /// 506 `SimworkerFailure` (exit 4)
    SimworkerFailure = 506,
    /// 540 `ProjectionBehind` (exit 4)
    ProjectionBehind = 540,
    /// 541 `ProjectionRebuilding` (exit 4)
    ProjectionRebuilding = 541,
    /// 542 `WriterDegraded` (exit 4)
    WriterDegraded = 542,
}

impl RuntimeRefusalCode {
    pub const fn code(self) -> u16 {
        self as u16
    }

    pub const fn title(self) -> &'static str {
        match self {
            Self::SecondAsupersyncId => "SecondAsupersyncId",
            Self::CxOutsideConfined => "CxOutsideConfined",
            Self::Indeterminate => "Indeterminate",
            Self::SimworkerFailure => "SimworkerFailure",
            Self::ProjectionBehind => "ProjectionBehind",
            Self::ProjectionRebuilding => "ProjectionRebuilding",
            Self::WriterDegraded => "WriterDegraded",
        }
    }

    pub const fn exit_code(self) -> u8 {
        match self {
            Self::SecondAsupersyncId | Self::CxOutsideConfined => 8,
            Self::Indeterminate => 9,
            Self::SimworkerFailure
            | Self::ProjectionBehind
            | Self::ProjectionRebuilding
            | Self::WriterDegraded => 4,
        }
    }
}

impl ClassifiedOutput for RuntimeRefusalCode {
    const OUTPUT_CLASS: OutputClass = OutputClass::Exact;
}

/// Structured runtime refusal carrying exact code, exit code, diagnostic detail, and fix hint.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RuntimeRefusal {
    pub code: RuntimeRefusalCode,
    pub context: Option<String>,
    pub last_verified_seq: Option<u64>,
    pub detail: String,
    pub fix_commands: Vec<String>,
}

impl RuntimeRefusal {
    pub fn writer_degraded(context: impl Into<String>, last_verified_seq: u64, detail: impl Into<String>) -> Self {
        let ctx = context.into();
        let verify_cmd = format!("fpline log verify --context {ctx}");
        Self {
            code: RuntimeRefusalCode::WriterDegraded,
            context: Some(ctx),
            last_verified_seq: Some(last_verified_seq),
            detail: detail.into(),
            fix_commands: vec!["fpline doctor".to_owned(), verify_cmd],
        }
    }

    pub fn indeterminate(context: impl Into<String>, batch_id: &str, detail: impl Into<String>) -> Self {
        let ctx = context.into();
        let lookup_cmd = format!("fpline log show --context {ctx} --batch {batch_id}");
        Self {
            code: RuntimeRefusalCode::Indeterminate,
            context: Some(ctx),
            last_verified_seq: None,
            detail: detail.into(),
            fix_commands: vec![lookup_cmd],
        }
    }

    pub fn projection_behind(context: impl Into<String>, observed_seq: u64, required_seq: u64) -> Self {
        let ctx = context.into();
        Self {
            code: RuntimeRefusalCode::ProjectionBehind,
            context: Some(ctx),
            last_verified_seq: Some(observed_seq),
            detail: format!("projection at seq {observed_seq} is behind required seq {required_seq}"),
            fix_commands: vec!["fpline doctor".to_owned()],
        }
    }

    pub fn projection_rebuilding(context: impl Into<String>, last_verified_seq: u64) -> Self {
        let ctx = context.into();
        Self {
            code: RuntimeRefusalCode::ProjectionRebuilding,
            context: Some(ctx),
            last_verified_seq: Some(last_verified_seq),
            detail: "projection is rebuilding from authoritative log and CAS".to_owned(),
            fix_commands: vec!["fpline doctor".to_owned()],
        }
    }

    pub fn simworker_failure(detail: impl Into<String>) -> Self {
        Self {
            code: RuntimeRefusalCode::SimworkerFailure,
            context: None,
            last_verified_seq: None,
            detail: detail.into(),
            fix_commands: vec!["fpline doctor".to_owned()],
        }
    }

    pub const fn exit_code(&self) -> u8 {
        self.code.exit_code()
    }
}

impl fmt::Display for RuntimeRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "FPLINE-REF-{} ({}, exit {}): {}",
            self.code.code(),
            self.code.title(),
            self.exit_code(),
            self.detail
        )
    }
}

impl std::error::Error for RuntimeRefusal {}

impl ClassifiedOutput for RuntimeRefusal {
    const OUTPUT_CLASS: OutputClass = OutputClass::Exact;
}

/// The five §39.9 budget classes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BudgetClass {
    DurableCommit,
    EpisodicCommit,
    HarvestFetch { max_latency_ms: u64 },
    FaPost { debug_mode: bool },
    SimworkerJob,
}

impl BudgetClass {
    pub const fn deadline(self) -> Duration {
        match self {
            Self::DurableCommit => Duration::from_millis(DURABLE_COMMIT_DEADLINE_MS),
            Self::EpisodicCommit => Duration::from_millis(EPISODIC_COMMIT_DEADLINE_MS),
            Self::HarvestFetch { max_latency_ms } => Duration::from_millis(max_latency_ms),
            Self::FaPost { debug_mode: true } => Duration::from_secs(FA_POST_DEBUG_DEADLINE_SECS),
            Self::FaPost { debug_mode: false } => Duration::from_secs(FA_POST_TARGET_DEADLINE_SECS),
            Self::SimworkerJob => Duration::from_secs(SIMWORKER_DEADLINE_SECS),
        }
    }

    /// Construct a concrete `asupersync::types::Budget` anchored at `now`.
    pub fn to_asupersync_budget(self, now: Time) -> Budget {
        let mut budget = Budget::new().with_timeout(now, self.deadline());
        if matches!(self, Self::DurableCommit) {
            budget = budget.with_priority(DURABLE_COMMIT_PRIORITY);
        }
        budget
    }
}

impl ClassifiedOutput for BudgetClass {
    const OUTPUT_CLASS: OutputClass = OutputClass::Exact;
}

/// Result of submitting a Durable batch to a context writer.
///
/// Crucially distinguishes a proven absence (`DefiniteNoCommit`, exit 6) from an
/// uncertain post-submission outcome (`Indeterminate`, 505, exit 9).
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CommitOutcome {
    Committed {
        batch_id: String,
        context: String,
        seq: u64,
        digest: Digest,
    },
    /// The writer proved the batch never crossed its durable point (exit 6, NOT 505).
    DefiniteNoCommit {
        batch_id: String,
        context: String,
        exit_code: u8,
        reason: String,
    },
    /// Submission crossed the point of uncertainty (e.g. >250ms timeout or persistence fault).
    /// Caller MUST settle by `batch_id` before retrying with that same `batch_id`.
    Indeterminate {
        batch_id: String,
        refusal: RuntimeRefusal,
    },
}

impl CommitOutcome {
    pub const fn exit_code(&self) -> u8 {
        match self {
            Self::Committed { .. } => 0,
            Self::DefiniteNoCommit { exit_code, .. } => *exit_code,
            Self::Indeterminate { refusal, .. } => refusal.exit_code(),
        }
    }
}

impl ClassifiedOutput for CommitOutcome {
    const OUTPUT_CLASS: OutputClass = OutputClass::Exact;
}

/// Settlement record for an uncertain `batch_id` lookup, preserving caller authorization.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum BatchStatus {
    Committed { seq: u64, digest: Digest },
    DefiniteAbsent,
    InFlight,
}

impl ClassifiedOutput for BatchStatus {
    const OUTPUT_CLASS: OutputClass = OutputClass::Exact;
}

/// Authorization-scoped batch-id registry ensuring uncertain retries reuse the original
/// batch id and never create a duplicate effect or cross principal boundaries.
#[derive(Clone, Debug, Default)]
pub struct BatchStatusLedger {
    records: BTreeMap<(String, String), BatchRecord>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct BatchRecord {
    principal: String,
    status: BatchStatus,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum BatchLookupError {
    PrincipalMismatch { batch_id: String },
    StateConflict { batch_id: String, detail: String },
}

impl fmt::Display for BatchLookupError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::PrincipalMismatch { batch_id } => {
                write!(f, "principal not authorized to inspect batch `{batch_id}`")
            }
            Self::StateConflict { batch_id, detail } => {
                write!(f, "batch `{batch_id}` monotonic state conflict: {detail}")
            }
        }
    }
}

impl std::error::Error for BatchLookupError {}

impl BatchStatusLedger {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn submit(
        &mut self,
        context: &str,
        batch_id: &str,
        principal: &str,
    ) -> Result<BatchStatus, BatchLookupError> {
        let key = (context.to_owned(), batch_id.to_owned());
        if let Some(existing) = self.records.get_mut(&key) {
            if existing.principal != principal {
                return Err(BatchLookupError::PrincipalMismatch {
                    batch_id: batch_id.to_owned(),
                });
            }
            if existing.status == BatchStatus::DefiniteAbsent {
                // §39.9: a batch proven absent before the durable point may safely retry under the same batch_id.
                existing.status = BatchStatus::InFlight;
            }
            return Ok(existing.status.clone());
        }
        self.records.insert(
            key,
            BatchRecord {
                principal: principal.to_owned(),
                status: BatchStatus::InFlight,
            },
        );
        Ok(BatchStatus::InFlight)
    }

    pub fn mark_committed(
        &mut self,
        context: &str,
        batch_id: &str,
        principal: &str,
        seq: u64,
        digest: Digest,
    ) -> Result<(), BatchLookupError> {
        let key = (context.to_owned(), batch_id.to_owned());
        let Some(existing) = self.records.get_mut(&key) else {
            return Err(BatchLookupError::StateConflict {
                batch_id: batch_id.to_owned(),
                detail: "cannot mark a never-submitted batch as Committed".to_owned(),
            });
        };
        if existing.principal != principal {
            return Err(BatchLookupError::PrincipalMismatch {
                batch_id: batch_id.to_owned(),
            });
        }
        match existing.status {
            BatchStatus::Committed {
                seq: existing_seq,
                digest: existing_digest,
            } => {
                if existing_seq == seq && existing_digest == digest {
                    Ok(())
                } else {
                    Err(BatchLookupError::StateConflict {
                        batch_id: batch_id.to_owned(),
                        detail: format!(
                            "already committed at seq {existing_seq} ({existing_digest}), cannot overwrite with seq {seq} ({digest})"
                        ),
                    })
                }
            }
            BatchStatus::DefiniteAbsent => Err(BatchLookupError::StateConflict {
                batch_id: batch_id.to_owned(),
                detail: "cannot mark a DefiniteAbsent batch as Committed without resubmitting it first".to_owned(),
            }),
            BatchStatus::InFlight => {
                existing.status = BatchStatus::Committed { seq, digest };
                Ok(())
            }
        }
    }

    pub fn mark_definite_absent(
        &mut self,
        context: &str,
        batch_id: &str,
        principal: &str,
    ) -> Result<(), BatchLookupError> {
        let key = (context.to_owned(), batch_id.to_owned());
        if let Some(existing) = self.records.get(&key) {
            if existing.principal != principal {
                return Err(BatchLookupError::PrincipalMismatch {
                    batch_id: batch_id.to_owned(),
                });
            }
            if matches!(existing.status, BatchStatus::Committed { .. }) {
                return Err(BatchLookupError::StateConflict {
                    batch_id: batch_id.to_owned(),
                    detail: "cannot mark an already-committed batch as DefiniteAbsent".to_owned(),
                });
            }
        }
        self.records.insert(
            key,
            BatchRecord {
                principal: principal.to_owned(),
                status: BatchStatus::DefiniteAbsent,
            },
        );
        Ok(())
    }

    /// Evaluate a submitted Durable commit against its 250ms budget.
    /// Never returns `DefiniteNoCommit` unless the ledger itself recorded `BatchStatus::DefiniteAbsent`.
    pub fn evaluate_durable_deadline(
        &self,
        context: &str,
        batch_id: &str,
        elapsed: Duration,
        proven_not_committed: bool,
    ) -> CommitOutcome {
        let existing = self.records.get(&(context.to_owned(), batch_id.to_owned()));
        if elapsed <= BudgetClass::DurableCommit.deadline()
            && let Some(rec) = existing
            && let BatchStatus::Committed { seq, digest } = rec.status
        {
            return CommitOutcome::Committed {
                batch_id: batch_id.to_owned(),
                context: context.to_owned(),
                seq,
                digest,
            };
        }
        let recorded_absent =
            existing.is_some_and(|rec| rec.status == BatchStatus::DefiniteAbsent);
        if proven_not_committed && recorded_absent {
            return CommitOutcome::DefiniteNoCommit {
                batch_id: batch_id.to_owned(),
                context: context.to_owned(),
                exit_code: 6,
                reason: "writer proved batch absent before durable point".to_owned(),
            };
        }
        CommitOutcome::Indeterminate {
            batch_id: batch_id.to_owned(),
            refusal: RuntimeRefusal::indeterminate(
                context,
                batch_id,
                format!(
                    "durable commit exceeded {} ms budget or faulted after submission",
                    DURABLE_COMMIT_DEADLINE_MS
                ),
            ),
        }
    }

    pub fn lookup(
        &self,
        context: &str,
        batch_id: &str,
        principal: &str,
    ) -> Result<BatchStatus, BatchLookupError> {
        let key = (context.to_owned(), batch_id.to_owned());
        match self.records.get(&key) {
            None => Ok(BatchStatus::DefiniteAbsent),
            Some(rec) if rec.principal != principal => Err(BatchLookupError::PrincipalMismatch {
                batch_id: batch_id.to_owned(),
            }),
            Some(rec) => Ok(rec.status.clone()),
        }
    }
}

/// Episodic commit accumulator: triggers early durable checkpoints when latency exceeds
/// 1 ms or buffer hits its cap, and NEVER drops a batch (`batches_in == batches_out`).
#[derive(Clone, Debug)]
pub struct EpisodicBuffer<T> {
    pending: Vec<T>,
    checkpoints: Vec<Vec<T>>,
    max_pending: usize,
    total_in: u64,
    total_checkpointed: u64,
}

impl<T> EpisodicBuffer<T> {
    pub fn new(max_pending: usize) -> Self {
        Self {
            pending: Vec::new(),
            checkpoints: Vec::new(),
            max_pending: max_pending.max(1),
            total_in: 0,
            total_checkpointed: 0,
        }
    }

    /// Push a batch with its observed elapsed time. If over the 1ms budget or buffer limit,
    /// triggers an early checkpoint without dropping any batch.
    pub fn push(&mut self, item: T, elapsed: Duration) -> bool {
        self.pending.push(item);
        self.total_in += 1;
        if elapsed > BudgetClass::EpisodicCommit.deadline() || self.pending.len() >= self.max_pending {
            self.checkpoint();
            true
        } else {
            false
        }
    }

    pub fn checkpoint(&mut self) {
        if !self.pending.is_empty() {
            let drained = std::mem::take(&mut self.pending);
            self.total_checkpointed += drained.len() as u64;
            self.checkpoints.push(drained);
        }
    }

    pub fn flush_all(&mut self) -> Vec<Vec<T>> {
        self.checkpoint();
        std::mem::take(&mut self.checkpoints)
    }

    pub const fn total_in(&self) -> u64 {
        self.total_in
    }

    pub const fn total_checkpointed(&self) -> u64 {
        self.total_checkpointed
    }

    pub fn pending_len(&self) -> usize {
        self.pending.len()
    }

    pub fn checkpoint_count(&self) -> usize {
        self.checkpoints.len()
    }
}

/// Evaluate a simworker execution against RULE 1.1 (16 GiB, 8 cores, 1 hour).
/// Exceeding any bound cancels execution, returns 506 (exit 4), and publishes no CAS root.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SimworkerRunOutcome {
    pub cancelled: bool,
    pub published_cas_root: Option<Digest>,
    pub refusal: Option<RuntimeRefusal>,
}

impl ClassifiedOutput for SimworkerRunOutcome {
    const OUTPUT_CLASS: OutputClass = OutputClass::Exact;
}

pub fn evaluate_simworker_budget(
    elapsed: Duration,
    peak_memory_bytes: u64,
    cores_used: u32,
    candidate_root: Option<Digest>,
) -> SimworkerRunOutcome {
    if elapsed > Duration::from_secs(SIMWORKER_DEADLINE_SECS) {
        return SimworkerRunOutcome {
            cancelled: true,
            published_cas_root: None,
            refusal: Some(RuntimeRefusal::simworker_failure(format!(
                "simworker exceeded {SIMWORKER_DEADLINE_SECS}s deadline ({}s elapsed)",
                elapsed.as_secs()
            ))),
        };
    }
    if peak_memory_bytes > SIMWORKER_MEMORY_BYTES {
        return SimworkerRunOutcome {
            cancelled: true,
            published_cas_root: None,
            refusal: Some(RuntimeRefusal::simworker_failure(format!(
                "simworker exceeded {SIMWORKER_MEMORY_BYTES} byte limit ({peak_memory_bytes} bytes)"
            ))),
        };
    }
    if cores_used > SIMWORKER_CORES {
        return SimworkerRunOutcome {
            cancelled: true,
            published_cas_root: None,
            refusal: Some(RuntimeRefusal::simworker_failure(format!(
                "simworker exceeded {SIMWORKER_CORES} core limit ({cores_used} cores)"
            ))),
        };
    }
    SimworkerRunOutcome {
        cancelled: false,
        published_cas_root: candidate_root,
        refusal: None,
    }
}
