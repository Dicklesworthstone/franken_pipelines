//! Real `asupersync =0.7.0` `LabRuntime` & `DporExplorer` execution engine (`BD-029`).

use crate::faults::{DiskFaultMode, FaultClass, FaultDurableFs, FaultRecipe, ProtocolBoundary};
use crate::oracles::{
    OracleObservation, extract_runtime_fed_observations, verify_pinned_oracle_registry,
};
use crate::profile::{CaseIdentity, ChaosProfile, LabProfile, LabSuiteKind};
use crate::trace::LabTrace;
use asupersync::lab::config::LabConfig;
use asupersync::lab::explorer::{DporExplorer, ExplorerConfig};
use asupersync::lab::oracle::registry::LAB_RUNTIME_FED_ORACLE_NAMES;
use asupersync::lab::runtime::LabRuntime;
use asupersync::record::region::RegionState;
use asupersync::record::{ObligationAbortReason, ObligationKind};
use asupersync::types::{Budget, CancelReason};
use fpline_core::Digest;
use fpline_core::hash::{Hasher, hash};
use fpline_runtime::budget::{
    BatchStatus, BatchStatusLedger, BudgetClass, CommitOutcome, RuntimeRefusal, RuntimeRefusalCode,
};
use fpline_runtime::region::{ChildFailure, NodeSupervisor, WriterStatus};
use fpline_runtime::storage::{DurabilityClass, FlushMode, IntegrityCheck, publish_durable_with_fs};
use std::collections::{BTreeMap, BTreeSet};
use std::future::Future;
use std::path::Path;
use std::pin::Pin;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex};
use std::task::{Context as TaskContext, Poll, Waker};
use std::time::{Duration, Instant as WallInstant};

struct PhaseGate {
    phase: Arc<AtomicU8>,
    waker: Arc<Mutex<Option<Waker>>>,
    target: u8,
}

impl Future for PhaseGate {
    type Output = ();

    fn poll(self: Pin<&mut Self>, cx: &mut TaskContext<'_>) -> Poll<()> {
        if asupersync::Cx::current().is_some_and(|c| c.is_cancel_requested())
            || self.phase.load(Ordering::Acquire) >= self.target
        {
            return Poll::Ready(());
        }
        *self.waker.lock().expect("phase waker lock") = Some(cx.waker().clone());
        if self.phase.load(Ordering::Acquire) >= self.target {
            Poll::Ready(())
        } else {
            Poll::Pending
        }
    }
}

fn wake_phase(phase: &AtomicU8, waker: &Mutex<Option<Waker>>, next: u8) {
    phase.store(next, Ordering::Release);
    if let Some(w) = waker.lock().expect("phase waker lock").take() {
        w.wake();
    }
}

fn valid_elapsed_ms_str(s: &str) -> bool {
    if s.is_empty() {
        return false;
    }
    let mut parts = s.split('.');
    let Some(whole) = parts.next() else { return false };
    if whole.is_empty()
        || !whole.bytes().all(|b| b.is_ascii_digit())
        || (whole.len() > 1 && whole.starts_with('0'))
    {
        return false;
    }
    match (parts.next(), parts.next()) {
        (None, None) => true,
        (Some(frac), None) => {
            !frac.is_empty()
                && frac.len() <= 3
                && frac.bytes().all(|b| b.is_ascii_digit())
                && !(frac.len() > 1 && frac.ends_with('0'))
        }
        _ => false,
    }
}

/// Canonical reference protocol ID from `fixtures/lab/protocol-faults.toml`.
pub const REF_PROTOCOL_ID: &str = "ref.reserve_commit_publish.v1";

/// Structured verdict for a single lab case.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CaseVerdict {
    Pass,
    Fail,
}

impl CaseVerdict {
    /// Canonical FMT-TESTLOG-1 verdict string.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Pass => "PASS",
            Self::Fail => "FAIL",
        }
    }
}

/// Machine-readable reason why a lab case failed (never silent/vacuous).
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CaseFailureReason {
    /// Disconnected oracle feed or missing observation among the 12 runtime-fed oracles.
    OracleMissing { missing: Vec<String> },
    /// One or more of the 12 runtime-fed oracles reported a violation.
    OracleViolation { failed_oracles: Vec<String> },
    /// A fault recipe targeted a boundary that the run never reached.
    BoundaryNotReached { target: ProtocolBoundary },
    /// The target boundary was reached and fault injected, but no control caught it (`missed`).
    FaultMissed { recipe_id: String },
    /// Runtime invariant violation reported by `LabRuntime`.
    RuntimeInvariant { violations: Vec<String> },
    /// Virtual clock regressed backward.
    NonMonotoneVirtualTime,
    /// The measured branch, control, or starting identity disagrees with its recipe.
    InconsistentEvidence { field: &'static str },
    /// First authority event that differed on an exact replay, or the final cut
    /// when the traces agreed but their recovery evidence did not.
    ReplayDivergence { index: usize, vt_ns: u64 },
}

impl CaseFailureReason {
    /// Stable short failure code required by `BD-029` assertions.
    #[must_use]
    pub const fn code(&self) -> &'static str {
        match self {
            Self::OracleMissing { .. } => "oracle_missing",
            Self::OracleViolation { .. } => "oracle_violation",
            Self::BoundaryNotReached { .. } => "boundary_not_reached",
            Self::FaultMissed { .. } => "missed",
            Self::RuntimeInvariant { .. } => "runtime_invariant",
            Self::NonMonotoneVirtualTime => "non_monotone_vt",
            Self::InconsistentEvidence { .. } => "inconsistent_evidence",
            Self::ReplayDivergence { .. } => "replay_diverged",
        }
    }
}

/// Propagated target refusal preserving exact numeric code and exit code (`BD-029`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PropagatedRefusal {
    pub code: u16,
    pub exit: u8,
    pub title: String,
    pub detail: String,
}

impl PropagatedRefusal {
    /// Convert a `fpline-runtime` [`RuntimeRefusal`] without altering code or exit status.
    #[must_use]
    pub fn from_runtime(r: &RuntimeRefusal) -> Self {
        Self {
            code: r.code.code(),
            exit: r.exit_code(),
            title: r.code.title().to_owned(),
            detail: r.detail.clone(),
        }
    }
}

/// Execution knobs for running the reference `reserve -> commit -> publish` protocol.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RunOptions {
    /// Whether to extract the live 12 runtime-fed oracles (`false` exercises `oracle_missing`).
    pub oracle_feed_connected: bool,
    /// Optional boundary at which the run halts early before entering it (`boundary_not_reached`).
    pub halt_before: Option<ProtocolBoundary>,
    /// Number of independent non-authority no-op tasks spawned on `LabRuntime`.
    pub noop_tasks: usize,
    /// Optional artificial reversal of independent non-authority task scheduling priority.
    pub reverse_non_authority_order: bool,
    /// Optional deterministic virtual-time step increment in nanoseconds (default `1_000_000` = 1 ms).
    pub step_ns: u64,
    /// Deliberately withhold the catching control to simulate a planted bug/failing case.
    pub plant_uncaught_fault: bool,
    /// Deliberately leak the protocol's obligation to exercise `OracleViolation` (`obligation_leak`).
    pub plant_obligation_leak: bool,
    /// Optional override for reported `elapsed_ms` (e.g. simulating a 50% slower host clock in tests).
    pub elapsed_ms_override: Option<String>,
}

impl Default for RunOptions {
    fn default() -> Self {
        Self {
            oracle_feed_connected: true,
            halt_before: None,
            noop_tasks: 0,
            reverse_non_authority_order: false,
            step_ns: 1_000_000,
            plant_uncaught_fault: false,
            plant_obligation_leak: false,
            elapsed_ms_override: None,
        }
    }
}

/// Complete evidence record for one executed lab case (`BD-029`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CaseEvidence {
    pub identity: CaseIdentity,
    pub recipe: FaultRecipe,
    pub vt_ns: u64,
    /// Host wall-clock timing — strictly OUTSIDE [`Self::trace`] and [`Self::trace_digest`].
    pub elapsed_ms: String,
    pub boundaries_reached: Vec<ProtocolBoundary>,
    pub observed_branch: String,
    /// Control name that caught the injected fault, `"none"` for no-fault, or `"missed"`.
    pub control: String,
    pub oracle_observations: Vec<OracleObservation>,
    pub reconciled_batch_id: String,
    pub committed_state_digest: Digest,
    pub trace: LabTrace,
    pub trace_digest: Digest,
    pub runtime_trace_fingerprint: u64,
    pub runtime_schedule_hash: u64,
    /// Actual `LabRuntime` scheduler poll steps executed during the case (`W14-LAB-03`).
    pub scheduler_steps: u64,
    pub propagated_refusal: Option<PropagatedRefusal>,
    pub verdict: CaseVerdict,
    pub failure_reason: Option<CaseFailureReason>,
}

fn expected_boundaries(recipe: &FaultRecipe) -> &'static [ProtocolBoundary] {
    match (recipe.target_boundary, recipe.class) {
        (_, FaultClass::Replay) => &ProtocolBoundary::ALL,
        (Some(ProtocolBoundary::Reserve), _) => &[ProtocolBoundary::Reserve],
        (Some(ProtocolBoundary::Commit), _) => &[ProtocolBoundary::Reserve, ProtocolBoundary::Commit],
        _ => &ProtocolBoundary::ALL,
    }
}

impl CaseEvidence {
    /// Validate the evidence itself even if a caller kept the original verdict
    /// while editing a capture. Check the pinned names, not just the count.
    pub(crate) fn inconsistent_field(&self) -> Option<&'static str> {
        if self.trace.identity_digest != self.identity.identity_digest()
            || self.trace.seed != self.identity.seed
            || self.trace.protocol_id != self.identity.protocol_id
            || self.trace.schedule_id != self.identity.schedule_id
            || self.trace.fault_recipe_id != self.recipe.id
            || self.identity.fault_recipe_id != self.recipe.id
        {
            return Some("case_identity");
        }
        if self.trace_digest != self.trace.trace_digest() || !self.trace.is_vt_monotone()
            || self.vt_ns < self.trace.final_vt_ns()
        {
            return Some("trace");
        }
        if self.verdict == CaseVerdict::Fail {
            return self.failure_reason.is_none().then_some("missing_failure");
        }
        if self.failure_reason.is_some() {
            return Some("stale_verdict");
        }
        if !crate::oracles::all_observed_and_passed(&self.oracle_observations) {
            return Some("oracles");
        }
        if self.control != self.recipe.expected_control
            || self.recipe.class.is_active() != self.recipe.target_boundary.is_some()
            || self.control == "missed"
            || self.boundaries_reached.as_slice() != expected_boundaries(&self.recipe)
        {
            return Some("boundary_or_control");
        }
        let branch = self.recipe.target_boundary.map_or_else(
            || "complete".to_owned(),
            |b| format!("{}:{}", b.as_str(), self.recipe.class.as_str()),
        );
        if self.observed_branch != branch || self.scheduler_steps == 0 {
            return Some("schedule");
        }
        if self.reconciled_batch_id != format!("bat_lab_{:04}", self.identity.seed) {
            return Some("reconciled_batch");
        }
        let refusal = self.propagated_refusal.as_ref().map(|r| (r.code, r.exit));
        let mut recorded = self.trace.events.iter()
            .filter(|e| e.refusal_code.is_some() || e.refusal_exit.is_some());
        if recorded.next().map(|e| (e.refusal_code, e.refusal_exit))
            != refusal.map(|(code, exit)| (Some(code), Some(exit))) || recorded.next().is_some()
        {
            return Some("refusal");
        }
        None
    }

    /// Compare two independent runs. Wall time and host scheduler statistics
    /// are outside the authority trace. The recovery result is still required.
    #[must_use]
    pub fn replay_difference(&self, repeat: &Self) -> Option<CaseFailureReason> {
        if let Some(d) = self.trace.first_divergence(&repeat.trace) {
            return Some(CaseFailureReason::ReplayDivergence {
                index: d.first_divergent_index, vt_ns: d.vt_ns,
            });
        }
        if let Some(field) = self.inconsistent_field().or_else(|| repeat.inconsistent_field()) {
            return Some(CaseFailureReason::InconsistentEvidence { field });
        }
        let encoded = self.trace.to_canonical_bytes();
        if LabTrace::from_canonical_bytes(&encoded).as_ref().ok() != Some(&self.trace) {
            return Some(CaseFailureReason::InconsistentEvidence { field: "trace_encoding" });
        }
        if self.identity != repeat.identity || self.recipe != repeat.recipe
            || self.trace_digest != repeat.trace_digest || self.vt_ns != repeat.vt_ns
            || self.committed_state_digest != repeat.committed_state_digest
            || self.boundaries_reached != repeat.boundaries_reached
            || self.observed_branch != repeat.observed_branch || self.control != repeat.control
            || self.reconciled_batch_id != repeat.reconciled_batch_id
            || self.propagated_refusal != repeat.propagated_refusal
            || self.oracle_observations != repeat.oracle_observations
            || self.verdict != repeat.verdict || self.failure_reason != repeat.failure_reason
        {
            return Some(CaseFailureReason::ReplayDivergence {
                index: self.trace.events.len(), vt_ns: self.vt_ns.min(repeat.vt_ns),
            });
        }
        None
    }
}

/// The three basic schedules of `§39.9` (`fixtures/lab/basic-schedules/manifest.toml`).
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum BasicScheduleKind {
    WriterRestart,
    ProjectionRestart,
    HarvestCancellation,
}

impl BasicScheduleKind {
    /// All three §39.9 schedules.
    pub const ALL: [Self; 3] = [
        Self::WriterRestart,
        Self::ProjectionRestart,
        Self::HarvestCancellation,
    ];

    /// Canonical schedule identifier.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::WriterRestart => "writer_restart",
            Self::ProjectionRestart => "projection_restart",
            Self::HarvestCancellation => "harvest_cancellation",
        }
    }
}

/// Summary of running the full `0..=999` CI seed matrix.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MatrixSummary {
    pub profile: LabProfile,
    pub seed_count: usize,
    pub total_cases: usize,
    pub passed_cases: usize,
    pub failed_cases: usize,
    pub exact_replays: usize,
    pub complete_catalog: bool,
    pub boundary_hits: BTreeMap<ProtocolBoundary, u64>,
    pub matrix_digest: Digest,
    pub first_failure: Option<Box<CaseEvidence>>,
    pub first_divergence: Option<Box<crate::trace::ReplayMismatchError>>,
    pub total_vt_ns: u64,
    pub elapsed_ms: String,
}

/// Summary of a real `asupersync::lab::explorer::DporExplorer` exploration run over
/// the concurrent reference `reserve -> commit -> publish` protocol with 12-oracle checks.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DporSummary {
    pub base_seed: u64,
    pub configured_nightly_cases: usize,
    pub executed_runs: usize,
    /// Exact unique Mazurkiewicz trace-monoid class fingerprints (never conflated with raw order count).
    pub unique_classes: usize,
    /// Distinct observed sequential task interleaving orderings across unique explored seeds.
    pub distinct_orders: usize,
    /// Total runtime + protocol invariant + 12-oracle violations across all unique explored runs.
    pub violations: usize,
    pub boundary_hits: BTreeMap<ProtocolBoundary, u64>,
    pub summary_digest: Digest,
    pub elapsed_ms: String,
}

fn build_lab_config(seed: u64, chaos: ChaosProfile, trace_capacity: usize, max_steps: u64) -> LabConfig {
    let base = LabConfig::new(seed)
        .panic_on_leak(false)
        .trace_capacity(trace_capacity)
        .max_steps(max_steps)
        .with_oracles(LAB_RUNTIME_FED_ORACLE_NAMES)
        .expect("pinned 12 runtime-fed oracles exist in asupersync =0.7.0");
    match chaos {
        ChaosProfile::Off => base,
        ChaosProfile::Light => base.with_light_chaos(),
        ChaosProfile::Heavy => base.with_heavy_chaos(),
    }
}

/// Format an integer microsecond duration into canonical FMT-TESTLOG-1 `elapsed_ms` decimal text.
#[must_use]
pub fn format_elapsed_ms(dur: Duration) -> String {
    let micros = dur.as_micros();
    let whole = micros / 1_000;
    let frac = (micros % 1_000) as u64;
    if frac == 0 {
        return whole.to_string();
    }
    let s = format!("{frac:03}");
    let trimmed = s.trim_end_matches('0');
    format!("{whole}.{trimmed}")
}

fn hash_fs_state(fs: &FaultDurableFs) -> Digest {
    let mut h = Hasher::new();
    h.update(b"fpline.lab.fs_state.v2\0");
    h.update(&(fs.durable_files().len() as u64).to_le_bytes());
    for (p, bytes) in fs.durable_files() {
        let ps = p.to_string_lossy();
        h.update(&(ps.len() as u64).to_le_bytes());
        h.update(ps.as_bytes());
        h.update(&(bytes.len() as u64).to_le_bytes());
        h.update(bytes);
    }
    h.finalize()
}

/// Schedule `(label, delay_ns)` timers onto a real `LabRuntime` in submission order and
/// advance virtual time to each timer deadline deterministically (`virtual_time_order`).
pub fn run_virtual_time_events(
    seed: u64,
    submissions: &[(&str, u64)],
) -> (Vec<(String, u64)>, LabTrace, Vec<OracleObservation>) {
    let trace_cap = 256usize.saturating_add(submissions.len().saturating_mul(16));
    let max_steps = 4096u64.saturating_add((submissions.len() as u64).saturating_mul(16));
    let mut lab = LabRuntime::new(build_lab_config(seed, ChaosProfile::Off, trace_cap, max_steps));
    let root = lab.state.create_root_region(Budget::INFINITE);
    let fired: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let start = lab.state.now;
    let start_ns = start.as_nanos();

    for &(label, delay_ns) in submissions {
        let sink = Arc::clone(&fired);
        let name = label.to_owned();
        let (task, _handle) = lab
            .state
            .create_task(root, Budget::INFINITE, async move {
                asupersync::time::sleep(start, Duration::from_nanos(delay_ns)).await;
                sink.lock().expect("vt sink lock").push(name);
            })
            .expect("create timer task");
        lab.scheduler.lock().schedule(task, 0);
    }

    let mut observed: Vec<(String, u64)> = Vec::with_capacity(submissions.len());
    let mut trace = LabTrace::new(seed, "ref.virtual_time_order.v1", "timer_wheel", "no-fault");
    loop {
        let _ = lab.run_until_idle();
        let now_ns = lab.state.now.as_nanos();
        let rel_ns = now_ns
            .checked_sub(start_ns)
            .expect("virtual clock regressed below start epoch");
        let newly_fired: Vec<String> = {
            let mut guard = fired.lock().expect("vt sink lock");
            std::mem::take(&mut *guard)
        };
        for name in newly_fired {
            trace.push(rel_ns, None, "timer.fire", name.clone(), "awake", None);
            observed.push((name, rel_ns));
        }
        let Some(next_deadline) = lab.next_timer_deadline() else {
            break;
        };
        lab.advance_time_to(next_deadline);
        let _ = lab.advance_to_next_timer();
    }
    if let Some(reg) = lab.state.region(root) {
        reg.set_state(RegionState::Closed);
    }
    let report = lab.report();
    assert!(
        report.invariant_violations.is_empty(),
        "virtual time runtime invariant violation: {:?}",
        report.invariant_violations
    );
    let oracles = extract_runtime_fed_observations(Some(&report.oracle_report))
        .expect("12 runtime-fed oracles must be present");
    (observed, trace, oracles)
}

/// Run two ready tasks under an explicitly pinned admissible dispatch priority schedule
/// (`different_seed_trace`: distinct declared orderings and schedule identities on seeds 42 & 43).
pub fn run_racy_pinned_schedule(
    seed: u64,
    schedule_id: &str,
    a_first: bool,
) -> (Vec<String>, LabTrace, Digest, Vec<OracleObservation>) {
    let mut lab = LabRuntime::new(build_lab_config(seed, ChaosProfile::Off, 128, 1024));
    let root = lab.state.create_root_region(Budget::INFINITE);
    let start_ns = lab.state.now.as_nanos();
    let order: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));

    let (sa, sb) = (Arc::clone(&order), Arc::clone(&order));
    let (ta, _) = lab
        .state
        .create_task(root, Budget::INFINITE, async move {
            sa.lock().expect("order lock").push("event_a".to_owned());
        })
        .expect("create task a");
    let (tb, _) = lab
        .state
        .create_task(root, Budget::INFINITE, async move {
            sb.lock().expect("order lock").push("event_b".to_owned());
        })
        .expect("create task b");
    {
        let mut sched = lab.scheduler.lock();
        if a_first {
            sched.schedule(ta, 1);
            sched.schedule(tb, 0);
        } else {
            sched.schedule(tb, 1);
            sched.schedule(ta, 0);
        }
    }
    let _ = lab.run_until_quiescent();
    let rel_ns = lab
        .state
        .now
        .as_nanos()
        .checked_sub(start_ns)
        .expect("virtual clock regressed");
    if let Some(reg) = lab.state.region(root) {
        reg.set_state(RegionState::Closed);
    }
    let report = lab.report();
    assert!(
        report.invariant_violations.is_empty(),
        "racy schedule runtime invariant violation: {:?}",
        report.invariant_violations
    );
    let seq = order.lock().expect("order lock").clone();
    let mut trace = LabTrace::new(seed, "ref.racy_pair.v1", schedule_id, "no-fault");
    for ev in &seq {
        trace.push(
            rel_ns,
            Some(ProtocolBoundary::Commit),
            "ready.dispatch",
            ev.clone(),
            schedule_id,
            None,
        );
    }
    let digest = trace.trace_digest();
    let oracles = extract_runtime_fed_observations(Some(&report.oracle_report))
        .expect("12 runtime-fed oracles present");
    (seq, trace, digest, oracles)
}

fn restart_writer(supervisor: &mut NodeSupervisor, ctx: &str, vt: u64, detail: &str) -> bool {
    let Some(WriterStatus::Active { generation, last_verified_seq, .. }) =
        supervisor.writer_status(ctx).cloned()
    else {
        return false;
    };
    let projection = supervisor.projection_generation();
    let operations = supervisor.operations_generation();
    let restarts = supervisor.writer_restart_count(ctx);
    let failure = ChildFailure::TransientPanic { detail: detail.into() };
    let Ok(next) = supervisor.report_writer_failure(ctx, vt, failure) else {
        return false;
    };
    next == generation + 1
        && matches!(supervisor.writer_status(ctx), Some(WriterStatus::Active {
            generation: current, last_verified_seq: seq, ..
        }) if *current == next && *seq == last_verified_seq)
        && supervisor.writer_restart_count(ctx) == restarts + 1
        && supervisor.active_writer_count(ctx) == 1
        && supervisor.projection_generation() == projection + 1
        && supervisor.operations_generation() == operations
        && supervisor.check_fresh_read(ctx, 1)
            .is_err_and(|r| r.code == RuntimeRefusalCode::ProjectionRebuilding)
}

fn degrade_writer(
    supervisor: &mut NodeSupervisor,
    ctx: &str,
    vt: u64,
    detail: String,
) -> (Option<PropagatedRefusal>, bool) {
    let failure = ChildFailure::PersistenceFault { detail };
    let refusal = supervisor.report_writer_failure(ctx, vt, failure).err();
    let degraded = refusal.as_ref().is_some_and(|r| r.code == RuntimeRefusalCode::WriterDegraded)
        && matches!(supervisor.writer_status(ctx),
            Some(WriterStatus::Degraded { last_verified_seq: 0, .. }))
        && supervisor.active_writer_count(ctx) == 0
        && supervisor.writer_restart_count(ctx) == 0
        && supervisor.check_fresh_read(ctx, 1)
            .is_err_and(|r| r.code == RuntimeRefusalCode::ProjectionRebuilding);
    (refusal.as_ref().map(PropagatedRefusal::from_runtime), degraded)
}

const LAB_PRINCIPAL: &str = "lab-reference";

// Lose the reply for longer than the durable budget. Settle the original id
// against the durable cut before allowing the caller to retry that same id.
fn reconcile_partition(
    ledger: &mut BatchStatusLedger,
    ctx: &str,
    batch: &str,
    durable: Option<Digest>,
) -> (Option<PropagatedRefusal>, bool) {
    let elapsed = BudgetClass::DurableCommit.deadline() + Duration::from_nanos(1);
    let CommitOutcome::Indeterminate { batch_id, refusal } =
        ledger.evaluate_durable_deadline(ctx, batch, elapsed, false)
    else {
        return (None, false);
    };
    let expected = match durable {
        Some(digest) => BatchStatus::Committed { seq: 1, digest },
        None => BatchStatus::DefiniteAbsent,
    };
    let settled = batch_id == batch
        && refusal.code == RuntimeRefusalCode::Indeterminate
        && (durable.is_some() || ledger.mark_definite_absent(ctx, batch, LAB_PRINCIPAL).is_ok())
        && ledger.lookup(ctx, batch, LAB_PRINCIPAL) == Ok(expected.clone())
        && ledger.submit(ctx, batch, LAB_PRINCIPAL) == Ok(if durable.is_some() {
            expected
        } else {
            BatchStatus::InFlight
        });
    (Some(PropagatedRefusal::from_runtime(&refusal)), settled)
}

/// Run the `BD-029` reference `reserve -> commit -> publish` protocol on real
/// `LabRuntime` regions + obligations + `fpline-runtime` `NodeSupervisor` + `FaultDurableFs`.
pub fn run_reference_protocol(
    identity: CaseIdentity,
    recipe: FaultRecipe,
    opts: &RunOptions,
) -> CaseEvidence {
    let wall_start = WallInstant::now();
    let step_ns = opts.step_ns.max(1);
    let batch_id = format!("bat_lab_{:04}", identity.seed);
    let ctx = "CELL-FIL";
    let dir = Path::new("/lab/cell-fil");
    let final_name = format!("seg-{:06}.bin", identity.seed);
    let payload = format!(
        "v1|{}|{}|{}",
        identity.protocol_id,
        identity.seed,
        identity.input_digest.to_hex()
    )
    .into_bytes();
    let payload_digest = hash(&payload);

    let trace_cap = 256usize.saturating_add(opts.noop_tasks.saturating_mul(24));
    let max_steps = 2048u64.saturating_add((opts.noop_tasks as u64).saturating_mul(24));
    let mut lab = LabRuntime::new(build_lab_config(
        identity.seed,
        identity.chaos,
        trace_cap,
        max_steps,
    ));
    let root = lab.state.create_root_region(Budget::INFINITE);

    // Optional independent non-authority no-op tasks with `yield_now()` so they genuinely
    // interleave across scheduler rounds with `proto_task` (W14-LAB-03).
    let mut noop_ids = Vec::with_capacity(opts.noop_tasks);
    for _ in 0..opts.noop_tasks {
        let (nt, _) = lab
            .state
            .create_task(root, Budget::INFINITE, async {
                asupersync::runtime::yield_now().await;
                if let Some(cx) = asupersync::Cx::current()
                    && cx.checkpoint().is_err()
                {
                    return;
                }
                asupersync::runtime::yield_now().await;
            })
            .expect("spawn noop task");
        noop_ids.push(nt);
    }
    if opts.reverse_non_authority_order {
        noop_ids.reverse();
    }

    // Schedule `proto_task` onto `LabRuntime`'s scheduler across reserve/commit/publish
    // phase gates with real `yield_now()` and `Cx::checkpoint()` cancellation acknowledgment.
    let phase = Arc::new(AtomicU8::new(0));
    let proto_waker: Arc<Mutex<Option<Waker>>> = Arc::new(Mutex::new(None));
    let (phase_t, waker_t) = (Arc::clone(&phase), Arc::clone(&proto_waker));
    let (proto_task, _) = lab
        .state
        .create_task(root, Budget::INFINITE, async move {
            for target in 1u8..=3u8 {
                PhaseGate {
                    phase: Arc::clone(&phase_t),
                    waker: Arc::clone(&waker_t),
                    target,
                }
                .await;
                if let Some(cx) = asupersync::Cx::current()
                    && cx.checkpoint().is_err()
                {
                    return;
                }
                if phase_t.load(Ordering::Acquire) >= 4 {
                    return;
                }
                asupersync::runtime::yield_now().await;
                if let Some(cx) = asupersync::Cx::current()
                    && cx.checkpoint().is_err()
                {
                    return;
                }
            }
            PhaseGate {
                phase: phase_t,
                waker: waker_t,
                target: 4,
            }
            .await;
            if let Some(cx) = asupersync::Cx::current() {
                let _ = cx.checkpoint();
            }
        })
        .expect("spawn protocol task");
    // Dedicated obligation-holder task held unscheduled until boundaries settle so
    // `ChaosProfile::{Light,Heavy}` pre-poll cancel/budget exhaustion on `proto_task` cannot
    // retire the holder mid-step (`TaskNotOwned` / spurious `obligation_leak`), while
    // `plant_obligation_leak` still triggers `obligation_leak` when `ob_holder` exits at end.
    let (ob_holder, _) = lab
        .state
        .create_task(root, Budget::INFINITE, async {})
        .expect("spawn obligation holder task");
    {
        let mut sched = lab.scheduler.lock();
        sched.schedule(proto_task, 0);
        for (idx, nt) in noop_ids.into_iter().enumerate() {
            sched.schedule(nt, (idx % 4) as u8);
        }
    }
    let cancel_proto = |lab: &mut LabRuntime, phase: &AtomicU8, waker: &Mutex<Option<Waker>>| {
        let reason = CancelReason::user("lab_fault_cancel");
        let (published, wakes) = lab.state.cancel_task(proto_task, &reason).into_parts();
        if published {
            lab.scheduler.lock().schedule_cancel(proto_task, 0);
        }
        wakes.dispatch();
        wake_phase(phase, waker, 4);
        let _ = lab.run_until_idle();
        published
    };

    let mut supervisor = NodeSupervisor::new();
    let mut protocol_ok = supervisor.register_writer(ctx, "w-lab-fil", 0).is_ok();
    let mut batches = BatchStatusLedger::new();
    let mut fs = FaultDurableFs::new(FlushMode::PosixFsyncDir);
    let mut trace = LabTrace::new(
        identity.seed,
        identity.protocol_id.clone(),
        identity.schedule_id.clone(),
        recipe.id.clone(),
    )
    .with_identity_digest(identity.identity_digest());
    let mut reached: Vec<ProtocolBoundary> = Vec::new();
    let mut control = if recipe.class.is_active() {
        "missed".to_owned()
    } else {
        "none".to_owned()
    };
    let mut observed_branch = "complete".to_owned();
    let mut propagated_refusal: Option<PropagatedRefusal> = None;
    let mut fault_applied = false;
    let mut obligation_id = None;
    let mut aborted = false;

    // 1. RESERVE boundary
    if opts.halt_before != Some(ProtocolBoundary::Reserve) {
        lab.advance_time(step_ns);
        wake_phase(&phase, &proto_waker, 1);
        let _ = lab.run_until_idle();
        let vt = lab.state.now.as_nanos();
        reached.push(ProtocolBoundary::Reserve);
        protocol_ok &= batches.submit(ctx, &batch_id, LAB_PRINCIPAL) == Ok(BatchStatus::InFlight);
        let ob = lab
            .state
            .create_obligation(
                ObligationKind::Lease,
                ob_holder,
                root,
                Some(batch_id.clone()),
            )
            .expect("create lab obligation");
        obligation_id = Some(ob);
        trace.push(
            vt,
            Some(ProtocolBoundary::Reserve),
            "boundary.reserve",
            batch_id.clone(),
            "lease_reserved",
            None,
        );
        if recipe.target_boundary == Some(ProtocolBoundary::Reserve) && recipe.class.is_active() {
            fault_applied = true;
            match recipe.class {
                FaultClass::Cancel => {
                    observed_branch = "reserve:cancel".to_owned();
                    let aborted_ok = if opts.plant_obligation_leak {
                        false
                    } else {
                        obligation_id = None;
                        lab.state.abort_obligation(ob, ObligationAbortReason::Cancel).is_ok()
                    };
                    let cancelled = cancel_proto(&mut lab, &phase, &proto_waker);
                    aborted = true;
                    if cancelled && aborted_ok && !opts.plant_uncaught_fault {
                        control = "obligation_abort_on_cancel".to_owned();
                    }
                    trace.push(vt, Some(ProtocolBoundary::Reserve), "fault.cancel", batch_id.clone(), control.clone(), None);
                }
                FaultClass::Crash => {
                    observed_branch = "reserve:crash".to_owned();
                    let aborted_ok = if opts.plant_obligation_leak {
                        false
                    } else {
                        obligation_id = None;
                        lab.state.abort_obligation(ob, ObligationAbortReason::Error).is_ok()
                    };
                    fs.simulate_crash();
                    let restarted = restart_writer(&mut supervisor, ctx, vt, "reserve crash");
                    aborted = true;
                    if aborted_ok && restarted && fs.files().is_empty() && !opts.plant_uncaught_fault {
                        control = "supervisor_transient_restart".to_owned();
                    }
                    trace.push(vt, Some(ProtocolBoundary::Reserve), "fault.crash", batch_id.clone(), control.clone(), None);
                }
                FaultClass::Partition => {
                    observed_branch = "reserve:partition".to_owned();
                    let aborted_ok = if opts.plant_obligation_leak {
                        false
                    } else {
                        obligation_id = None;
                        lab.state.abort_obligation(ob, ObligationAbortReason::Cancel).is_ok()
                    };
                    let (refusal, settled) = reconcile_partition(&mut batches, ctx, &batch_id, None);
                    aborted = true;
                    if aborted_ok && settled && fs.durable_files().is_empty() && !opts.plant_uncaught_fault {
                        control = "indeterminate_505_reconcile".to_owned();
                    }
                    trace.push(vt, Some(ProtocolBoundary::Reserve), "fault.partition", batch_id.clone(), control.clone(), refusal.as_ref().map(|r| (r.code, r.exit)));
                    propagated_refusal = refusal;
                }
                FaultClass::Replay => {
                    observed_branch = "reserve:replay".to_owned();
                    // Verify idempotent reserve reconciliation on duplicate reserve of same batch_id.
                    let ob_dup = lab
                        .state
                        .create_obligation(ObligationKind::Lease, ob_holder, root, Some(format!("{batch_id}:dup")))
                        .expect("create duplicate reserve lease");
                    let dup_aborted = !opts.plant_obligation_leak
                        && lab.state.abort_obligation(ob_dup, ObligationAbortReason::Explicit).is_ok();
                    let retry = batches.submit(ctx, &batch_id, LAB_PRINCIPAL);
                    if dup_aborted && obligation_id.is_some() && retry == Ok(BatchStatus::InFlight)
                        && !opts.plant_uncaught_fault {
                        control = "idempotent_reserve_replay".to_owned();
                    }
                    trace.push(vt, Some(ProtocolBoundary::Reserve), "fault.replay", batch_id.clone(), control.clone(), None);
                }
                other => {
                    // Fail closed on unsupported (Reserve, class) pairs — never pass vacuously (W14-A-8).
                    observed_branch = format!("reserve:unsupported:{}", other.as_str());
                    trace.push(vt, Some(ProtocolBoundary::Reserve), "fault.unsupported", batch_id.clone(), "missed", None);
                }
            }
        }
    } else {
        observed_branch = "halted_before_reserve".to_owned();
        aborted = true;
    }

    // 2. COMMIT boundary
    if !aborted && opts.halt_before != Some(ProtocolBoundary::Commit) {
        lab.advance_time(step_ns);
        wake_phase(&phase, &proto_waker, 2);
        let _ = lab.run_until_idle();
        let vt = lab.state.now.as_nanos();
        reached.push(ProtocolBoundary::Commit);
        trace.push(
            vt,
            Some(ProtocolBoundary::Commit),
            "boundary.commit",
            batch_id.clone(),
            "stage_and_flush",
            None,
        );
        if recipe.target_boundary == Some(ProtocolBoundary::Commit) && recipe.class.is_active() {
            fault_applied = true;
            match recipe.class {
                FaultClass::Cancel => {
                    observed_branch = "commit:cancel".to_owned();
                    let aborted_ok = if opts.plant_obligation_leak {
                        false
                    } else if let Some(ob) = obligation_id.take() {
                        lab.state.abort_obligation(ob, ObligationAbortReason::Cancel).is_ok()
                    } else {
                        false
                    };
                    let cancelled = cancel_proto(&mut lab, &phase, &proto_waker);
                    aborted = true;
                    if cancelled && aborted_ok && !opts.plant_uncaught_fault {
                        control = "abort_uncommitted_obligation".to_owned();
                    }
                    trace.push(vt, Some(ProtocolBoundary::Commit), "fault.cancel", batch_id.clone(), control.clone(), None);
                }
                FaultClass::Crash => {
                    observed_branch = "commit:crash".to_owned();
                    let aborted_ok = if opts.plant_obligation_leak {
                        false
                    } else if let Some(ob) = obligation_id.take() {
                        lab.state.abort_obligation(ob, ObligationAbortReason::Error).is_ok()
                    } else {
                        false
                    };
                    fs.simulate_crash();
                    let restarted = restart_writer(&mut supervisor, ctx, vt, "commit crash");
                    aborted = true;
                    if aborted_ok && restarted && fs.files().is_empty() && !opts.plant_uncaught_fault {
                        control = "supervisor_transient_restart".to_owned();
                    }
                    trace.push(vt, Some(ProtocolBoundary::Commit), "fault.crash", batch_id.clone(), control.clone(), None);
                }
                FaultClass::Partition => {
                    observed_branch = "commit:partition".to_owned();
                    let aborted_ok = if opts.plant_obligation_leak {
                        false
                    } else if let Some(ob) = obligation_id.take() {
                        lab.state.abort_obligation(ob, ObligationAbortReason::Cancel).is_ok()
                    } else {
                        false
                    };
                    let (refusal, settled) = reconcile_partition(&mut batches, ctx, &batch_id, None);
                    aborted = true;
                    if aborted_ok && settled && fs.durable_files().is_empty() && !opts.plant_uncaught_fault {
                        control = "indeterminate_505_reconcile".to_owned();
                    }
                    trace.push(vt, Some(ProtocolBoundary::Commit), "fault.partition", batch_id.clone(), control.clone(), refusal.as_ref().map(|r| (r.code, r.exit)));
                    propagated_refusal = refusal;
                }
                FaultClass::TornSegment => fs.arm_fault(DiskFaultMode::TornStageWrite),
                FaultClass::LostWrite => fs.arm_fault(DiskFaultMode::LostUnflushedWrite),
                FaultClass::ReorderedWrite => fs.arm_fault(DiskFaultMode::ReorderedUnflushedWrite),
                FaultClass::FlushError => fs.arm_fault(DiskFaultMode::FileFlushError),
                FaultClass::Replay => {
                    observed_branch = "commit:replay".to_owned();
                    // Pre-stage first commit; control is earned ONLY when the second publish returns
                    // `Ok(receipt)` with `receipt.preserved_existing == true` (W14-LAB-08).
                    protocol_ok &= publish_durable_with_fs(
                        &mut fs,
                        dir,
                        &final_name,
                        &payload,
                        IntegrityCheck::Blake3(payload_digest),
                        DurabilityClass::Durable,
                        true,
                    ).is_ok_and(|receipt| !receipt.preserved_existing);
                }
                other => {
                    // Fail closed on unsupported (Commit, class) pairs (W14-A-8).
                    observed_branch = format!("commit:unsupported:{}", other.as_str());
                    trace.push(vt, Some(ProtocolBoundary::Commit), "fault.unsupported", batch_id.clone(), "missed", None);
                }
            }
        }
        if !aborted
            && opts.halt_before != Some(ProtocolBoundary::Publish)
            && recipe.target_boundary == Some(ProtocolBoundary::Publish)
            && recipe.class == FaultClass::FailedDirPublish
        {
            fs.arm_fault(DiskFaultMode::DirFlushError);
        }
        if !aborted {
            let pub_res = publish_durable_with_fs(
                &mut fs,
                dir,
                &final_name,
                &payload,
                IntegrityCheck::Blake3(payload_digest),
                DurabilityClass::Durable,
                true,
            );
            match pub_res {
                Ok(receipt) => {
                    if recipe.target_boundary == Some(ProtocolBoundary::Commit)
                        && recipe.class == FaultClass::Replay
                    {
                        if receipt.preserved_existing && !opts.plant_uncaught_fault && !opts.plant_obligation_leak {
                            control = "idempotent_commit_replay".to_owned();
                        }
                        trace.push(
                            vt,
                            Some(ProtocolBoundary::Commit),
                            "fault.replay",
                            batch_id.clone(),
                            control.clone(),
                            None,
                        );
                    }
                    if !opts.plant_obligation_leak {
                        protocol_ok &= obligation_id.take().is_some_and(|ob| lab.state.commit_obligation(ob).is_ok());
                    }
                    protocol_ok &= supervisor.record_verified_commit(ctx, 1).is_ok();
                    protocol_ok &= batches.mark_committed(ctx, &batch_id, LAB_PRINCIPAL, 1, payload_digest).is_ok();
                    trace.push(vt, Some(ProtocolBoundary::Commit), "durable.committed", batch_id.clone(), payload_digest.to_hex(), None);
                }
                Err(fault) => {
                    if recipe.target_boundary == Some(ProtocolBoundary::Publish)
                        && recipe.class == FaultClass::FailedDirPublish
                    {
                        // Rename completed; directory publication flush failed at publish boundary.
                        lab.advance_time(step_ns);
                        let pvt = lab.state.now.as_nanos();
                        reached.push(ProtocolBoundary::Publish);
                        fault_applied = true;
                        observed_branch = "publish:failed_dir_publish".to_owned();
                        let aborted_ok = if opts.plant_obligation_leak {
                            false
                        } else if let Some(ob) = obligation_id.take() {
                            lab.state.abort_obligation(ob, ObligationAbortReason::Error).is_ok()
                        } else {
                            false
                        };
                        let (refusal, degraded) = degrade_writer(&mut supervisor, ctx, pvt, fault.to_string());
                        if aborted_ok && degraded && !opts.plant_uncaught_fault && fs.fault_fired() {
                            control = "dir_flush_fault_refusal".to_owned();
                        }
                        trace.push(pvt, Some(ProtocolBoundary::Publish), "fault.dir_publish", batch_id.clone(), control.clone(), refusal.as_ref().map(|r| (r.code, r.exit)));
                        propagated_refusal = refusal;
                        aborted = true;
                    } else {
                        observed_branch = format!("commit:{}", recipe.class.as_str());
                        let aborted_ok = if opts.plant_obligation_leak {
                            false
                        } else if let Some(ob) = obligation_id.take() {
                            lab.state.abort_obligation(ob, ObligationAbortReason::Error).is_ok()
                        } else {
                            false
                        };
                        let (refusal, degraded) = degrade_writer(&mut supervisor, ctx, vt, fault.to_string());
                        if aborted_ok && degraded && !opts.plant_uncaught_fault && fs.fault_fired() {
                            control = match recipe.class {
                                FaultClass::TornSegment => "short_write_reject_and_degrade",
                                FaultClass::LostWrite => "checksum_mismatch_reject",
                                FaultClass::ReorderedWrite => "flush_barrier_order",
                                FaultClass::FlushError => "file_flush_fault_degrade",
                                _ => "missed",
                            }
                            .to_owned();
                        } else if recipe.class.is_active() {
                            control = "missed".to_owned();
                        }
                        trace.push(vt, Some(ProtocolBoundary::Commit), "fault.persist", batch_id.clone(), control.clone(), refusal.as_ref().map(|r| (r.code, r.exit)));
                        propagated_refusal = refusal;
                        aborted = true;
                    }
                }
            }
        }
    } else if !aborted {
        observed_branch = "halted_before_commit".to_owned();
        if !opts.plant_obligation_leak
            && let Some(ob) = obligation_id.take()
        {
            let _ = lab.state.abort_obligation(ob, ObligationAbortReason::Cancel);
        }
        aborted = true;
    }

    // 3. PUBLISH boundary
    if !aborted && opts.halt_before != Some(ProtocolBoundary::Publish) {
        lab.advance_time(step_ns);
        wake_phase(&phase, &proto_waker, 3);
        let _ = lab.run_until_idle();
        let vt = lab.state.now.as_nanos();
        reached.push(ProtocolBoundary::Publish);
        supervisor.set_projection_ready(1);
        trace.push(
            vt,
            Some(ProtocolBoundary::Publish),
            "boundary.publish",
            batch_id.clone(),
            "anchor_published",
            None,
        );
        if recipe.target_boundary == Some(ProtocolBoundary::Publish) && recipe.class.is_active() {
            fault_applied = true;
            match recipe.class {
                FaultClass::DuplicateApply => {
                    observed_branch = "publish:duplicate_apply".to_owned();
                    let dup = publish_durable_with_fs(
                        &mut fs,
                        dir,
                        &final_name,
                        &payload,
                        IntegrityCheck::Blake3(payload_digest),
                        DurabilityClass::Durable,
                        true,
                    );
                    if dup.is_ok_and(|r| r.preserved_existing) && !opts.plant_uncaught_fault && !opts.plant_obligation_leak {
                        control = "duplicate_batch_dedup".to_owned();
                    }
                    trace.push(vt, Some(ProtocolBoundary::Publish), "fault.duplicate_apply", batch_id.clone(), control.clone(), None);
                }
                FaultClass::ReadAfterRecovery => {
                    observed_branch = "publish:read_after_recovery".to_owned();
                    // Simulate crash rollback to durable_files -> restart -> rebuild -> verified readback.
                    fs.simulate_crash();
                    let restarted = restart_writer(&mut supervisor, ctx, vt, "projection restart recovery");
                    let readback_ok = fs
                        .files()
                        .get(&dir.join(&final_name))
                        .is_some_and(|b| hash(b) == payload_digest);
                    supervisor.set_projection_ready(1);
                    let fresh = supervisor.check_fresh_read(ctx, 1);
                    if restarted && readback_ok && fresh.is_ok() && !opts.plant_uncaught_fault && !opts.plant_obligation_leak {
                        control = "fresh_read_after_rebuild".to_owned();
                    }
                    trace.push(vt, Some(ProtocolBoundary::Publish), "fault.read_after_recovery", batch_id.clone(), control.clone(), None);
                }
                FaultClass::Partition => {
                    observed_branch = "publish:partition".to_owned();
                    let durable = fs.durable_files().get(&dir.join(&final_name)).map(|b| hash(b));
                    let (refusal, settled) = reconcile_partition(&mut batches, ctx, &batch_id, durable);
                    if settled && durable == Some(payload_digest) && !opts.plant_uncaught_fault && !opts.plant_obligation_leak {
                        control = "indeterminate_505_reconcile".to_owned();
                    }
                    trace.push(vt, Some(ProtocolBoundary::Publish), "fault.partition", batch_id.clone(), control.clone(), refusal.as_ref().map(|r| (r.code, r.exit)));
                    propagated_refusal = refusal;
                }
                FaultClass::Crash => {
                    observed_branch = "publish:crash".to_owned();
                    fs.simulate_crash();
                    let restarted = restart_writer(&mut supervisor, ctx, vt, "publish crash");
                    let recovered = fs.files().get(&dir.join(&final_name)) == Some(&payload);
                    if restarted && recovered && !opts.plant_uncaught_fault && !opts.plant_obligation_leak {
                        control = "supervisor_rest_for_one_restart".to_owned();
                    }
                    trace.push(vt, Some(ProtocolBoundary::Publish), "fault.crash", batch_id.clone(), control.clone(), None);
                }
                FaultClass::Cancel => {
                    observed_branch = "publish:cancel".to_owned();
                    // Cancel post-commit notify obligation + task via LabRuntime; verify durable payload survives.
                    let pub_ob = lab
                        .state
                        .create_obligation(ObligationKind::SendPermit, ob_holder, root, Some(format!("{batch_id}:pub")))
                        .expect("create publish notify obligation");
                    let aborted_ok = !opts.plant_obligation_leak
                        && lab.state.abort_obligation(pub_ob, ObligationAbortReason::Cancel).is_ok();
                    let cancelled = cancel_proto(&mut lab, &phase, &proto_waker);
                    let durable_ok = fs
                        .durable_files()
                        .get(&dir.join(&final_name))
                        .is_some_and(|b| hash(b) == payload_digest);
                    if cancelled && aborted_ok && durable_ok && !opts.plant_uncaught_fault {
                        control = "post_commit_reconcile".to_owned();
                    }
                    trace.push(vt, Some(ProtocolBoundary::Publish), "fault.cancel", batch_id.clone(), control.clone(), None);
                }
                FaultClass::Replay => {
                    observed_branch = "publish:replay".to_owned();
                    let dup_ok = publish_durable_with_fs(
                        &mut fs,
                        dir,
                        &final_name,
                        &payload,
                        IntegrityCheck::Blake3(payload_digest),
                        DurabilityClass::Durable,
                        true,
                    )
                    .is_ok_and(|r| r.preserved_existing);
                    let fresh_ok = supervisor.check_fresh_read(ctx, 1).is_ok();
                    if dup_ok && fresh_ok && !opts.plant_uncaught_fault && !opts.plant_obligation_leak {
                        control = "idempotent_publish_replay".to_owned();
                    }
                    trace.push(vt, Some(ProtocolBoundary::Publish), "fault.replay", batch_id.clone(), control.clone(), None);
                }
                other => {
                    // Fail closed on unsupported (Publish, class) pairs (W14-A-8).
                    observed_branch = format!("publish:unsupported:{}", other.as_str());
                    trace.push(vt, Some(ProtocolBoundary::Publish), "fault.unsupported", batch_id.clone(), "missed", None);
                }
            }
        }
    } else if !aborted {
        observed_branch = "halted_before_publish".to_owned();
        if !opts.plant_obligation_leak
            && let Some(ob) = obligation_id.take()
        {
            let _ = lab.state.abort_obligation(ob, ObligationAbortReason::Cancel);
        }
    }

    // Signal phase 4, schedule the obligation holder to finish (checking any planted leak),
    // drive scheduled protocol + non-authority tasks to quiescence, and close root.
    wake_phase(&phase, &proto_waker, 4);
    lab.scheduler.lock().schedule(ob_holder, 0);
    let _ = lab.run_until_quiescent();
    let scheduler_steps = lab.steps();
    if let Some(reg) = lab.state.region(root) {
        reg.set_state(RegionState::Closed);
    }
    let report = lab.report();
    let vt_ns = trace.final_vt_ns().max(lab.state.now.as_nanos());
    let committed_state_digest = hash_fs_state(&fs);
    let trace_digest = trace.trace_digest();
    // Strict fail-closed evidence evaluation (zero vacuous passes).
    let (oracle_observations, mut failure_reason) = if opts.oracle_feed_connected {
        match extract_runtime_fed_observations(Some(&report.oracle_report)) {
            Ok(obs) => {
                let bad: Vec<String> = obs
                    .iter()
                    .filter(|o| !o.passed || o.violation.is_some())
                    .map(|o| o.name.clone())
                    .collect();
                let fail = if bad.is_empty() {
                    None
                } else {
                    Some(CaseFailureReason::OracleViolation { failed_oracles: bad })
                };
                (obs, fail)
            }
            Err(crate::oracles::OracleEvidenceError::OracleMissing { missing }) => {
                (Vec::new(), Some(CaseFailureReason::OracleMissing { missing }))
            }
            Err(crate::oracles::OracleEvidenceError::PinnedListDrift { expected, .. }) => (
                Vec::new(),
                Some(CaseFailureReason::OracleMissing { missing: expected }),
            ),
        }
    } else {
        let err = extract_runtime_fed_observations(None).expect_err("disconnected feed must error");
        let missing = match err {
            crate::oracles::OracleEvidenceError::OracleMissing { missing } => missing,
            crate::oracles::OracleEvidenceError::PinnedListDrift { expected, .. } => expected,
        };
        (Vec::new(), Some(CaseFailureReason::OracleMissing { missing }))
    };

    if failure_reason.is_none() && !trace.is_vt_monotone() {
        failure_reason = Some(CaseFailureReason::NonMonotoneVirtualTime);
    }
    if failure_reason.is_none() && !report.invariant_violations.is_empty() {
        failure_reason = Some(CaseFailureReason::RuntimeInvariant {
            violations: report.invariant_violations.clone(),
        });
    }
    if failure_reason.is_none() && recipe.class.is_active() {
        failure_reason = match recipe.target_boundary {
            Some(target) if !reached.contains(&target) || !fault_applied => {
                Some(CaseFailureReason::BoundaryNotReached { target })
            }
            Some(_) if control != "missed" => None,
            _ => Some(CaseFailureReason::FaultMissed { recipe_id: recipe.id.clone() }),
        };
    }
    if failure_reason.is_none()
        && let Some(&target) = expected_boundaries(&recipe).iter().find(|b| !reached.contains(b))
    {
        failure_reason = Some(CaseFailureReason::BoundaryNotReached { target });
    }
    if failure_reason.is_none() {
        let expect_commit = !recipe.class.is_active() || recipe.class == FaultClass::Replay
            || (recipe.target_boundary == Some(ProtocolBoundary::Publish)
                && recipe.class != FaultClass::FailedDirPublish);
        let durable_ok = if expect_commit {
            fs.durable_files().len() == 1
                && fs.durable_files().get(&dir.join(&final_name)) == Some(&payload)
                && batches.lookup(ctx, &batch_id, LAB_PRINCIPAL)
                    == Ok(BatchStatus::Committed { seq: 1, digest: payload_digest })
        } else {
            fs.durable_files().is_empty()
        };
        let field = if !protocol_ok {
            Some("protocol_operation")
        } else if !durable_ok {
            Some("durable_state")
        } else if identity.fault_recipe_id != recipe.id {
            Some("recipe_id")
        } else if recipe.class.is_active() != recipe.target_boundary.is_some() {
            Some("target_boundary")
        } else if control != recipe.expected_control {
            Some("control")
        } else {
            None
        };
        failure_reason = field.map(|field| CaseFailureReason::InconsistentEvidence { field });
    }
    let elapsed_ms = match opts.elapsed_ms_override.as_deref() {
        Some(s) if valid_elapsed_ms_str(s) => s.to_owned(),
        Some(_) => {
            failure_reason.get_or_insert(CaseFailureReason::InconsistentEvidence { field: "elapsed_ms" });
            format_elapsed_ms(wall_start.elapsed())
        }
        None => format_elapsed_ms(wall_start.elapsed()),
    };
    let verdict = if failure_reason.is_none() {
        CaseVerdict::Pass
    } else {
        CaseVerdict::Fail
    };
    CaseEvidence {
        identity,
        recipe,
        vt_ns,
        elapsed_ms,
        boundaries_reached: reached,
        observed_branch,
        control,
        oracle_observations,
        reconciled_batch_id: batch_id,
        committed_state_digest,
        trace,
        trace_digest,
        runtime_trace_fingerprint: report.trace_fingerprint,
        runtime_schedule_hash: report.trace_certificate.schedule_hash,
        scheduler_steps,
        propagated_refusal,
        verdict,
        failure_reason,
    }
}

/// Run one of the three `§39.9` basic schedules (`writer_restart`, `projection_restart`,
/// `harvest_cancellation`) under real `LabRuntime` + `NodeSupervisor`.
pub fn run_basic_schedule(
    kind: BasicScheduleKind,
    seed: u64,
    code_digest: Digest,
    stack_lock_digest: Digest,
) -> CaseEvidence {
    let input_digest = hash(format!("basic-schedule:{}:{seed}", kind.as_str()).as_bytes());
    let state_digest = hash(b"genesis-empty-state");
    let (suite, recipe) = match kind {
        BasicScheduleKind::WriterRestart => (
            LabSuiteKind::Commit,
            FaultRecipe::at_boundary(
                "basic-writer-restart",
                ProtocolBoundary::Commit,
                FaultClass::Crash,
                "supervisor_transient_restart",
            ),
        ),
        BasicScheduleKind::ProjectionRestart => (
            LabSuiteKind::Posting,
            FaultRecipe::at_boundary(
                "basic-projection-restart",
                ProtocolBoundary::Publish,
                FaultClass::ReadAfterRecovery,
                "fresh_read_after_rebuild",
            ),
        ),
        BasicScheduleKind::HarvestCancellation => (
            LabSuiteKind::Harvest,
            FaultRecipe::at_boundary(
                "basic-harvest-cancellation",
                ProtocolBoundary::Reserve,
                FaultClass::Cancel,
                "obligation_abort_on_cancel",
            ),
        ),
    };
    let identity = CaseIdentity::new(
        seed,
        format!("basic.{}", kind.as_str()),
        suite,
        "lab-only",
        format!("sched.{}", kind.as_str()),
        recipe.id.clone(),
        input_digest,
        state_digest,
        code_digest,
        stack_lock_digest,
        ChaosProfile::Off,
    );
    let mut ev = run_reference_protocol(identity, recipe, &RunOptions::default());
    if kind == BasicScheduleKind::HarvestCancellation {
        // Also exercise `NodeSupervisor::report_harvest_failure` restart generation determinism (W14-LAB-05).
        let mut sup = NodeSupervisor::new();
        sup.register_harvest_source("ferc.etariff.ref");
        let new_gen = sup.report_harvest_failure("ferc.etariff.ref", ev.vt_ns);
        ev.trace.push(
            ev.vt_ns,
            Some(ProtocolBoundary::Reserve),
            "harvest.restart",
            "ferc.etariff.ref",
            format!("generation={new_gen}"),
            None,
        );
        ev.trace_digest = ev.trace.trace_digest();
    }
    ev
}

/// Run the full CI seed matrix `0..=999` with no-fault and every provided boundary fault recipe.
pub fn run_ci_matrix(
    recipes: &[FaultRecipe],
    code_digest: Digest,
    stack_lock_digest: Digest,
    build_profile: &str,
) -> MatrixSummary {
    visit_ci_matrix(
        recipes, code_digest, stack_lock_digest, build_profile,
        |_, _, _| Ok::<(), std::convert::Infallible>(()),
    ).unwrap_or_else(|never| match never {})
}

impl MatrixSummary {
    /// A partial catalog can be useful for diagnosis but cannot certify a CI matrix.
    #[must_use]
    pub fn is_complete(&self) -> bool {
        let recipes = FaultRecipe::ci_boundary_recipes();
        self.profile == LabProfile::Ci && self.complete_catalog
            && self.seed_count == crate::profile::CI_SEED_COUNT
            && self.total_cases == self.seed_count * recipes.len()
            && self.total_cases == self.passed_cases
            && self.total_cases == self.exact_replays
            && self.failed_cases == 0
            && self.first_failure.is_none()
            && self.first_divergence.is_none()
            && ProtocolBoundary::ALL.iter().all(|b| {
                let visits = recipes.iter().filter(|r| expected_boundaries(r).contains(b)).count();
                self.boundary_hits.get(b).copied() == Some((visits * self.seed_count) as u64)
            })
    }
}

/// The sink sees the two *actual* executions before either is discarded.
/// It can serialize one bounded seed range without retaining 40,000 traces.
pub(crate) fn visit_ci_matrix<E>(
    recipes: &[FaultRecipe],
    code_digest: Digest,
    stack_lock_digest: Digest,
    build_profile: &str,
    mut visit: impl FnMut(&CaseEvidence, &CaseEvidence, Option<&CaseFailureReason>) -> Result<(), E>,
) -> Result<MatrixSummary, E> {
    let wall_start = WallInstant::now();
    verify_pinned_oracle_registry().expect("pinned 12 runtime-fed oracles drifted");
    let seeds = LabProfile::ci_seeds();
    let mut boundary_hits: BTreeMap<ProtocolBoundary, u64> = ProtocolBoundary::ALL
        .into_iter()
        .map(|b| (b, 0u64))
        .collect();
    let mut passed_cases = 0usize;
    let mut failed_cases = 0usize;
    let mut exact_replays = 0usize;
    let mut first_divergence = None;
    let mut first_failure: Option<Box<CaseEvidence>> = None;
    let mut total_vt_ns = 0u64;
    let mut h = Hasher::new();
    h.update(b"fpline.lab.ci_matrix.v3\0");
    h.update(&(recipes.len() as u64).to_le_bytes());
    let opts = RunOptions::default();
    let state_digest = hash(b"ref-initial-state");

    for &seed in &seeds {
        let input_digest = hash(&seed.to_le_bytes());
        for recipe in recipes {
            let id = CaseIdentity::new(
                seed,
                REF_PROTOCOL_ID,
                LabSuiteKind::Commit,
                build_profile,
                "ci.default",
                recipe.id.clone(),
                input_digest,
                state_digest,
                code_digest,
                stack_lock_digest,
                ChaosProfile::Off,
            );
            let mut ev = run_reference_protocol(id.clone(), recipe.clone(), &opts);
            let repeat = run_reference_protocol(id, recipe.clone(), &opts);
            let mismatch = ev.replay_difference(&repeat);
            visit(&ev, &repeat, mismatch.as_ref())?;
            if let Some(reason) = mismatch {
                if first_divergence.is_none() {
                    first_divergence = crate::trace::verify_replay(&ev.trace, &repeat.trace).err();
                }
                ev.verdict = CaseVerdict::Fail;
                ev.failure_reason = Some(reason);
            } else {
                exact_replays += 1;
            }
            total_vt_ns = total_vt_ns.saturating_add(ev.vt_ns);
            for b in &ev.boundaries_reached {
                *boundary_hits.entry(*b).or_insert(0) += 1;
            }
            h.update(&seed.to_le_bytes());
            h.update(ev.identity.identity_digest().as_bytes());
            h.update(ev.trace_digest.as_bytes());
            h.update(ev.committed_state_digest.as_bytes());
            h.update(repeat.trace_digest.as_bytes());
            h.update(repeat.committed_state_digest.as_bytes());
            h.update(ev.verdict.as_str().as_bytes());
            h.update(&[0]);
            if ev.verdict == CaseVerdict::Pass {
                passed_cases += 1;
            } else {
                failed_cases += 1;
                if first_failure.is_none() {
                    first_failure = Some(Box::new(ev));
                }
            }
        }
    }

    Ok(MatrixSummary {
        profile: LabProfile::Ci,
        seed_count: seeds.len(),
        total_cases: passed_cases + failed_cases,
        passed_cases,
        failed_cases,
        exact_replays,
        complete_catalog: recipes == FaultRecipe::ci_boundary_recipes().as_slice(),
        boundary_hits,
        matrix_digest: h.finalize(),
        first_failure,
        first_divergence,
        total_vt_ns,
        elapsed_ms: format_elapsed_ms(wall_start.elapsed()),
    })
}

fn run_concurrent_protocol_in_lab(
    lab: &mut LabRuntime,
) -> (BTreeSet<ProtocolBoundary>, Vec<&'static str>, bool) {
    let root = lab.state.create_root_region(Budget::INFINITE);
    let payload: Arc<Vec<u8>> = Arc::new(b"v1|dpor.reserve_commit_publish".to_vec());
    let payload_digest = hash(&payload);
    struct SharedProto {
        fs: FaultDurableFs,
        sup: NodeSupervisor,
        reserved: bool,
        committed: bool,
        published: bool,
        log: Vec<(ProtocolBoundary, &'static str)>,
        invariant_ok: bool,
    }
    let mut sup = NodeSupervisor::new();
    let registered = sup.register_writer("CELL-FIL", "w-dpor", 0).is_ok();
    let shared = Arc::new(Mutex::new(SharedProto {
        fs: FaultDurableFs::new(FlushMode::PosixFsyncDir),
        sup,
        reserved: false,
        committed: false,
        published: false,
        log: Vec::new(),
        invariant_ok: registered,
    }));

    // Primary writer: reserve -> yield -> durable commit (idempotent preserve_existing=true).
    let (sh_w1, p_w1) = (Arc::clone(&shared), Arc::clone(&payload));
    let (t_w1, _) = lab
        .state
        .create_task(root, Budget::INFINITE, async move {
            {
                let mut g = sh_w1.lock().expect("dpor proto lock");
                g.reserved = true;
                g.log.push((ProtocolBoundary::Reserve, "w1.reserve"));
            }
            asupersync::runtime::yield_now().await;
            {
                let mut g = sh_w1.lock().expect("dpor proto lock");
                let res = publish_durable_with_fs(
                    &mut g.fs,
                    Path::new("/lab/dpor"),
                    "seg-000001.bin",
                    &p_w1,
                    IntegrityCheck::Blake3(payload_digest),
                    DurabilityClass::Durable,
                    true,
                );
                match res {
                    Ok(r) => {
                        if g.committed != r.preserved_existing {
                            g.invariant_ok = false;
                        }
                        if !g.committed {
                            if g.sup.record_verified_commit("CELL-FIL", 1).is_err() {
                                g.invariant_ok = false;
                            }
                            g.committed = true;
                        }
                        g.log.push((ProtocolBoundary::Commit, "w1.commit"));
                    }
                    Err(_) => g.invariant_ok = false,
                }
            }
        })
        .expect("spawn dpor writer 1");

    // Racing idempotent retry writer: yields, then commits identical payload with preserve_existing=true.
    let (sh_w2, p_w2) = (Arc::clone(&shared), Arc::clone(&payload));
    let (t_w2, _) = lab
        .state
        .create_task(root, Budget::INFINITE, async move {
            asupersync::runtime::yield_now().await;
            let mut g = sh_w2.lock().expect("dpor proto lock");
            let res = publish_durable_with_fs(
                &mut g.fs,
                Path::new("/lab/dpor"),
                "seg-000001.bin",
                &p_w2,
                IntegrityCheck::Blake3(payload_digest),
                DurabilityClass::Durable,
                true,
            );
            match res {
                Ok(r) => {
                    if g.committed != r.preserved_existing {
                        g.invariant_ok = false;
                    }
                    if !g.committed {
                        if g.sup.record_verified_commit("CELL-FIL", 1).is_err() {
                            g.invariant_ok = false;
                        }
                        g.committed = true;
                    }
                    g.log.push((ProtocolBoundary::Commit, "w2.retry"));
                }
                Err(_) => g.invariant_ok = false,
            }
        })
        .expect("spawn dpor writer 2");

    // Concurrent publisher/reader: probes before/after commit and publishes once durable.
    let sh_pub = Arc::clone(&shared);
    let (t_pub, _) = lab
        .state
        .create_task(root, Budget::INFINITE, async move {
            for _ in 0..128 {
                let done = {
                    let mut g = sh_pub.lock().expect("dpor proto lock");
                    if g.committed {
                        let durable_ok = g
                            .fs
                            .durable_files()
                            .get(Path::new("/lab/dpor/seg-000001.bin"))
                            .is_some_and(|b| hash(b) == payload_digest);
                        if !durable_ok {
                            g.invariant_ok = false;
                        }
                        g.sup.set_projection_ready(1);
                        if g.sup.check_fresh_read("CELL-FIL", 1).is_err() {
                            g.invariant_ok = false;
                        }
                        g.published = true;
                        g.log.push((ProtocolBoundary::Publish, "pub.ready"));
                        true
                    } else {
                        // Before commit is durable, fresh read at seq 1 must refuse (not serve stale).
                        if g.sup.check_fresh_read("CELL-FIL", 1).is_ok() {
                            g.invariant_ok = false;
                        }
                        g.log.push((ProtocolBoundary::Reserve, "pub.wait"));
                        false
                    }
                };
                if done {
                    return;
                }
                asupersync::runtime::yield_now().await;
            }
            sh_pub.lock().expect("dpor proto lock").invariant_ok = false;
        })
        .expect("spawn dpor publisher");

    // Hold runtime obligation on a dedicated task scheduled ONLY after commit_obligation succeeds,
    // avoiding `ObligationLeakResponse::Panic` when `t_w1` completes before quiescence returns.
    let (ob_holder, _) = lab
        .state
        .create_task(root, Budget::INFINITE, async {})
        .expect("spawn dpor obligation holder");
    let ob = lab
        .state
        .create_obligation(ObligationKind::Lease, ob_holder, root, Some("bat_dpor_1".to_owned()))
        .expect("create dpor obligation");
    {
        let mut sched = lab.scheduler.lock();
        sched.schedule(t_w1, 0);
        sched.schedule(t_w2, 0);
        sched.schedule(t_pub, 0);
    }
    let _ = lab.run_until_idle();
    let did_commit = shared.lock().expect("dpor proto lock").committed;
    let settled_ok = if did_commit {
        lab.state.commit_obligation(ob).is_ok()
    } else {
        let _ = lab.state.abort_obligation(ob, ObligationAbortReason::Error);
        false
    };
    lab.scheduler.lock().schedule(ob_holder, 0);
    let _ = lab.run_until_quiescent();
    if let Some(reg) = lab.state.region(root) {
        reg.set_state(RegionState::Closed);
    }
    let g = shared.lock().expect("dpor proto lock");
    let final_ok = settled_ok && g.invariant_ok && g.reserved && g.committed && g.published
        && g.fs.durable_files().len() == 1
        && g.fs.durable_files().get(Path::new("/lab/dpor/seg-000001.bin"))
            .is_some_and(|bytes| hash(bytes) == payload_digest)
        && g.log.iter().filter(|(b, _)| *b == ProtocolBoundary::Commit).count() == 2;
    let seen: BTreeSet<ProtocolBoundary> = g.log.iter().map(|(b, _)| *b).collect();
    let order: Vec<&'static str> = g.log.iter().map(|(_, tag)| *tag).collect();
    (seen, order, final_ok)
}

/// Execute real `asupersync::lab::explorer::DporExplorer` exploration over the concurrent
/// `reserve -> commit -> publish` reference protocol, deduplicating seeds globally across
/// rounds and verifying ALL 12 runtime-fed oracles on every unique seed (`W14-LAB-04`).
pub fn run_dpor_exploration(base_seed: u64, max_runs: usize) -> DporSummary {
    let wall_start = WallInstant::now();
    verify_pinned_oracle_registry().expect("pinned 12 runtime-fed oracles drifted");
    let mut boundary_hits: BTreeMap<ProtocolBoundary, u64> = ProtocolBoundary::ALL
        .into_iter()
        .map(|b| (b, 0u64))
        .collect();
    let mut observed_orders: BTreeSet<Vec<&'static str>> = BTreeSet::new();
    let mut seen_seeds: BTreeSet<u64> = BTreeSet::new();
    let mut dpor_classes: BTreeSet<u64> = BTreeSet::new();
    let mut executed_runs = 0usize;
    let mut violations = 0usize;
    let mut next_seed = base_seed;
    let max_rounds = max_runs.saturating_mul(4).max(16);

    for _ in 0..max_rounds {
        if executed_runs >= max_runs {
            break;
        }
        while seen_seeds.contains(&next_seed) {
            next_seed = next_seed.wrapping_add(1);
        }
        let remaining = max_runs - executed_runs;
        let cfg = ExplorerConfig::new(next_seed, remaining).max_steps(4096);
        let mut explorer = DporExplorer::new(cfg);
        #[allow(clippy::type_complexity)]
        let round_outcomes: Arc<Mutex<Vec<(BTreeSet<ProtocolBoundary>, Vec<&'static str>, bool)>>> =
            Arc::new(Mutex::new(Vec::new()));
        let outcomes_cb = Arc::clone(&round_outcomes);
        let report = explorer.explore(move |lab: &mut LabRuntime| {
            let outcome = run_concurrent_protocol_in_lab(lab);
            outcomes_cb.lock().expect("dpor outcomes lock").push(outcome);
        });
        if report.total_runs == 0 {
            break;
        }
        let outcomes = round_outcomes.lock().expect("dpor outcomes lock").clone();
        let failed_seeds: BTreeSet<u64> = report.violations.iter().map(|v| v.seed).collect();
        for (idx, run) in report.runs.iter().enumerate() {
            if executed_runs >= max_runs {
                break;
            }
            if !seen_seeds.insert(run.seed) {
                continue;
            }
            executed_runs += 1;
            dpor_classes.insert(run.fingerprint);
            let (outcome_ok, exp_order) = if let Some((seen, order, inv_ok)) = outcomes.get(idx) {
                for &b in seen {
                    *boundary_hits.entry(b).or_insert(0) += 1;
                }
                observed_orders.insert(order.clone());
                (*inv_ok, Some(order.as_slice()))
            } else {
                (false, None)
            };
            // DporExplorer::run_once omits `.with_oracles(LAB_RUNTIME_FED_ORACLE_NAMES)`; replay
            // each unique discovered seed with all 12 runtime-fed oracles enabled (`BD-029` AC-3)
            // and verify exact schedule-order reproduction (`W15-LAB-3`).
            let mut olab = LabRuntime::new(build_lab_config(run.seed, ChaosProfile::Off, 4096, 4096));
            let (o_seen, o_order, o_inv_ok) = run_concurrent_protocol_in_lab(&mut olab);
            let orep = olab.report();
            let order_matches = exp_order.is_some_and(|eo| eo == o_order.as_slice());
            let oracles_ok = o_inv_ok
                && order_matches
                && ProtocolBoundary::ALL.iter().all(|b| o_seen.contains(b))
                && orep.invariant_violations.is_empty()
                && extract_runtime_fed_observations(Some(&orep.oracle_report))
                    .is_ok_and(|obs| crate::oracles::all_observed_and_passed(&obs));
            if failed_seeds.contains(&run.seed) || !outcome_ok || !oracles_ok {
                violations += 1;
            }
        }
        next_seed = next_seed.wrapping_add(report.total_runs as u64 + 1);
    }

    let unique_classes = dpor_classes.len();
    let distinct_orders = observed_orders.len();
    let mut h = Hasher::new();
    h.update(b"fpline.lab.dpor.v2\0");
    h.update(&base_seed.to_le_bytes());
    h.update(&(executed_runs as u64).to_le_bytes());
    h.update(&(unique_classes as u64).to_le_bytes());
    h.update(&(distinct_orders as u64).to_le_bytes());
    h.update(&(violations as u64).to_le_bytes());
    for (b, c) in &boundary_hits {
        h.update(b.as_str().as_bytes());
        h.update(&c.to_le_bytes());
    }
    for fp in &dpor_classes {
        h.update(&fp.to_le_bytes());
    }
    for ord in &observed_orders {
        h.update(&(ord.len() as u64).to_le_bytes());
        for tag in ord {
            h.update(&(tag.len() as u64).to_le_bytes());
            h.update(tag.as_bytes());
        }
    }
    DporSummary {
        base_seed,
        configured_nightly_cases: LabProfile::Nightly.dpor_case_count(),
        executed_runs,
        unique_classes,
        distinct_orders,
        violations,
        boundary_hits,
        summary_digest: h.finalize(),
        elapsed_ms: format_elapsed_ms(wall_start.elapsed()),
    }
}
