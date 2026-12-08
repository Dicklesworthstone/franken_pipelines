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
use asupersync::types::{Budget, Outcome};
use fpline_core::Digest;
use fpline_core::hash::{Hasher, hash};
use fpline_runtime::budget::RuntimeRefusal;
use fpline_runtime::region::{ChildFailure, NodeSupervisor};
use fpline_runtime::storage::{DurabilityClass, FlushMode, IntegrityCheck, publish_durable_with_fs};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant as WallInstant};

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
    pub propagated_refusal: Option<PropagatedRefusal>,
    pub verdict: CaseVerdict,
    pub failure_reason: Option<CaseFailureReason>,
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
    pub boundary_hits: BTreeMap<ProtocolBoundary, u64>,
    pub matrix_digest: Digest,
    pub first_failure: Option<Box<CaseEvidence>>,
    pub total_vt_ns: u64,
    pub elapsed_ms: String,
}

/// Summary of a real `asupersync::lab::explorer::DporExplorer` exploration run.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DporSummary {
    pub base_seed: u64,
    pub configured_nightly_cases: usize,
    pub executed_runs: usize,
    pub unique_classes: usize,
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
    h.update(b"fpline.lab.fs_state.v1\0");
    h.update(&(fs.files().len() as u64).to_le_bytes());
    for (p, bytes) in fs.files() {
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
    let mut lab = LabRuntime::new(build_lab_config(seed, ChaosProfile::Off, 128, 4096));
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
    if let Some(reg) = lab.state.region(root) {
        reg.set_state(RegionState::Closed);
    }
    let report = lab.report();
    let seq = order.lock().expect("order lock").clone();
    let mut trace = LabTrace::new(seed, "ref.racy_pair.v1", schedule_id, "no-fault");
    for (idx, ev) in seq.iter().enumerate() {
        trace.push(
            (idx as u64) * 100,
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
        &identity.input_digest.to_hex()[..16]
    )
    .into_bytes();
    let payload_digest = hash(&payload);

    let trace_cap = 256usize.saturating_add(opts.noop_tasks.saturating_mul(16));
    let mut lab = LabRuntime::new(build_lab_config(identity.seed, identity.chaos, trace_cap, 2048));
    let root = lab.state.create_root_region(Budget::INFINITE);

    // Optional independent non-authority no-op tasks: must NOT change authority trace digest.
    let mut noop_ids = Vec::with_capacity(opts.noop_tasks);
    for _ in 0..opts.noop_tasks {
        let (nt, _) = lab
            .state
            .create_task(root, Budget::INFINITE, async {})
            .expect("spawn noop task");
        noop_ids.push(nt);
    }
    if opts.reverse_non_authority_order {
        noop_ids.reverse();
    }
    {
        let mut sched = lab.scheduler.lock();
        for (idx, nt) in noop_ids.into_iter().enumerate() {
            sched.schedule(nt, (idx % 4) as u8);
        }
    }
    let (proto_task, _) = lab
        .state
        .create_task(root, Budget::INFINITE, async {})
        .expect("spawn protocol task");

    let mut supervisor = NodeSupervisor::new();
    let _ = supervisor.register_writer(ctx, "w-lab-fil", 0);
    let mut fs = FaultDurableFs::new(FlushMode::PosixFsyncDir);
    let mut trace = LabTrace::new(
        identity.seed,
        identity.protocol_id.clone(),
        identity.schedule_id.clone(),
        recipe.id.clone(),
    );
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
        let vt = lab.state.now.as_nanos();
        reached.push(ProtocolBoundary::Reserve);
        let ob = lab
            .state
            .create_obligation(
                ObligationKind::Lease,
                proto_task,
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
                    let _ = lab.state.abort_obligation(ob, ObligationAbortReason::Cancel);
                    obligation_id = None;
                    aborted = true;
                    if !opts.plant_uncaught_fault {
                        control = "obligation_abort_on_cancel".to_owned();
                    }
                    trace.push(vt, Some(ProtocolBoundary::Reserve), "fault.cancel", batch_id.clone(), control.clone(), None);
                }
                FaultClass::Crash => {
                    observed_branch = "reserve:crash".to_owned();
                    let _ = lab.state.abort_obligation(ob, ObligationAbortReason::Error);
                    obligation_id = None;
                    let _ = supervisor.report_writer_failure(
                        ctx,
                        vt,
                        ChildFailure::TransientPanic { detail: "reserve crash".into() },
                    );
                    aborted = true;
                    if !opts.plant_uncaught_fault {
                        control = "supervisor_transient_restart".to_owned();
                    }
                    trace.push(vt, Some(ProtocolBoundary::Reserve), "fault.crash", batch_id.clone(), control.clone(), None);
                }
                FaultClass::Partition => {
                    observed_branch = "reserve:partition".to_owned();
                    let _ = lab.state.abort_obligation(ob, ObligationAbortReason::Cancel);
                    obligation_id = None;
                    let r = RuntimeRefusal::indeterminate(ctx, &batch_id, "partition at reserve boundary");
                    let pr = PropagatedRefusal::from_runtime(&r);
                    aborted = true;
                    if !opts.plant_uncaught_fault {
                        control = "indeterminate_505_reconcile".to_owned();
                    }
                    trace.push(vt, Some(ProtocolBoundary::Reserve), "fault.partition", batch_id.clone(), control.clone(), Some((pr.code, pr.exit)));
                    propagated_refusal = Some(pr);
                }
                FaultClass::Replay => {
                    observed_branch = "reserve:replay".to_owned();
                    // Verify idempotent reserve reconciliation on duplicate reserve of same batch_id.
                    let ob_dup = lab
                        .state
                        .create_obligation(ObligationKind::Lease, proto_task, root, Some(format!("{batch_id}:dup")))
                        .expect("create duplicate reserve lease");
                    let dup_aborted = lab.state.abort_obligation(ob_dup, ObligationAbortReason::Explicit).is_ok();
                    if dup_aborted && obligation_id.is_some() && !opts.plant_uncaught_fault {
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
                    if let Some(ob) = obligation_id.take() {
                        let _ = lab.state.abort_obligation(ob, ObligationAbortReason::Cancel);
                    }
                    aborted = true;
                    if !opts.plant_uncaught_fault {
                        control = "abort_uncommitted_obligation".to_owned();
                    }
                    trace.push(vt, Some(ProtocolBoundary::Commit), "fault.cancel", batch_id.clone(), control.clone(), None);
                }
                FaultClass::Crash => {
                    observed_branch = "commit:crash".to_owned();
                    if let Some(ob) = obligation_id.take() {
                        let _ = lab.state.abort_obligation(ob, ObligationAbortReason::Error);
                    }
                    let _ = supervisor.report_writer_failure(
                        ctx,
                        vt,
                        ChildFailure::TransientPanic { detail: "commit crash".into() },
                    );
                    aborted = true;
                    if !opts.plant_uncaught_fault {
                        control = "supervisor_transient_restart".to_owned();
                    }
                    trace.push(vt, Some(ProtocolBoundary::Commit), "fault.crash", batch_id.clone(), control.clone(), None);
                }
                FaultClass::Partition => {
                    observed_branch = "commit:partition".to_owned();
                    if let Some(ob) = obligation_id.take() {
                        let _ = lab.state.abort_obligation(ob, ObligationAbortReason::Cancel);
                    }
                    let r = RuntimeRefusal::indeterminate(ctx, &batch_id, "partition after commit submit");
                    let pr = PropagatedRefusal::from_runtime(&r);
                    aborted = true;
                    if !opts.plant_uncaught_fault {
                        control = "indeterminate_505_reconcile".to_owned();
                    }
                    trace.push(vt, Some(ProtocolBoundary::Commit), "fault.partition", batch_id.clone(), control.clone(), Some((pr.code, pr.exit)));
                    propagated_refusal = Some(pr);
                }
                FaultClass::TornSegment => fs.arm_fault(DiskFaultMode::TornStageWrite),
                FaultClass::LostWrite => fs.arm_fault(DiskFaultMode::LostUnflushedWrite),
                FaultClass::ReorderedWrite => fs.arm_fault(DiskFaultMode::ReorderedUnflushedWrite),
                FaultClass::FlushError => fs.arm_fault(DiskFaultMode::FileFlushError),
                FaultClass::Replay => {
                    observed_branch = "commit:replay".to_owned();
                    // Pre-stage first commit and verify replay preserve_existing=true preserves identical bytes.
                    let first_ok = publish_durable_with_fs(
                        &mut fs,
                        dir,
                        &final_name,
                        &payload,
                        IntegrityCheck::Blake3(payload_digest),
                        DurabilityClass::Durable,
                        true,
                    )
                    .is_ok();
                    if first_ok && !opts.plant_uncaught_fault {
                        control = "idempotent_commit_replay".to_owned();
                    }
                    trace.push(vt, Some(ProtocolBoundary::Commit), "fault.replay", batch_id.clone(), control.clone(), None);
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
                Ok(_receipt) => {
                    if let Some(ob) = obligation_id.take() {
                        let _ = lab.state.commit_obligation(ob);
                    }
                    let _ = supervisor.record_verified_commit(ctx, 1);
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
                        if let Some(ob) = obligation_id.take() {
                            let _ = lab.state.abort_obligation(ob, ObligationAbortReason::Error);
                        }
                        let r = match supervisor.report_writer_failure(
                            ctx,
                            pvt,
                            ChildFailure::PersistenceFault { detail: fault.to_string() },
                        ) {
                            Err(refusal) => refusal,
                            Ok(_) => RuntimeRefusal::writer_degraded(ctx, 0, fault.to_string()),
                        };
                        let pr = PropagatedRefusal::from_runtime(&r);
                        if !opts.plant_uncaught_fault && fs.fault_fired() {
                            control = "dir_flush_fault_refusal".to_owned();
                        }
                        trace.push(pvt, Some(ProtocolBoundary::Publish), "fault.dir_publish", batch_id.clone(), control.clone(), Some((pr.code, pr.exit)));
                        propagated_refusal = Some(pr);
                        aborted = true;
                    } else {
                        observed_branch = format!("commit:{}", recipe.class.as_str());
                        if let Some(ob) = obligation_id.take() {
                            let _ = lab.state.abort_obligation(ob, ObligationAbortReason::Error);
                        }
                        let r = match supervisor.report_writer_failure(
                            ctx,
                            vt,
                            ChildFailure::PersistenceFault { detail: fault.to_string() },
                        ) {
                            Err(refusal) => refusal,
                            Ok(_) => RuntimeRefusal::writer_degraded(ctx, 0, fault.to_string()),
                        };
                        let pr = PropagatedRefusal::from_runtime(&r);
                        if !opts.plant_uncaught_fault && fs.fault_fired() {
                            control = match recipe.class {
                                FaultClass::TornSegment => "short_write_reject_and_degrade",
                                FaultClass::LostWrite => "checksum_mismatch_reject",
                                FaultClass::ReorderedWrite => "flush_barrier_order",
                                FaultClass::FlushError => "file_flush_fault_degrade",
                                _ => recipe.expected_control.as_str(),
                            }
                            .to_owned();
                        }
                        trace.push(vt, Some(ProtocolBoundary::Commit), "fault.persist", batch_id.clone(), control.clone(), Some((pr.code, pr.exit)));
                        propagated_refusal = Some(pr);
                        aborted = true;
                    }
                }
            }
        }
    } else if !aborted {
        observed_branch = "halted_before_commit".to_owned();
        if let Some(ob) = obligation_id.take() {
            let _ = lab.state.abort_obligation(ob, ObligationAbortReason::Cancel);
        }
        aborted = true;
    }

    // 3. PUBLISH boundary
    if !aborted && opts.halt_before != Some(ProtocolBoundary::Publish) {
        lab.advance_time(step_ns);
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
                    if dup.is_ok() && !opts.plant_uncaught_fault {
                        control = "duplicate_batch_dedup".to_owned();
                    }
                    trace.push(vt, Some(ProtocolBoundary::Publish), "fault.duplicate_apply", batch_id.clone(), control.clone(), None);
                }
                FaultClass::ReadAfterRecovery => {
                    observed_branch = "publish:read_after_recovery".to_owned();
                    // Inject genuine transient crash -> restart -> projection rebuild -> verified readback (W14-A-8).
                    let restarted = supervisor
                        .report_writer_failure(
                            ctx,
                            vt,
                            ChildFailure::TransientPanic { detail: "projection restart recovery".into() },
                        )
                        .is_ok();
                    let readback_ok = fs
                        .files()
                        .get(&dir.join(&final_name))
                        .is_some_and(|b| hash(b) == payload_digest);
                    supervisor.set_projection_ready(1);
                    let fresh = supervisor.check_fresh_read(ctx, 1);
                    if restarted && readback_ok && fresh.is_ok() && !opts.plant_uncaught_fault {
                        control = "fresh_read_after_rebuild".to_owned();
                    }
                    trace.push(vt, Some(ProtocolBoundary::Publish), "fault.read_after_recovery", batch_id.clone(), control.clone(), None);
                }
                FaultClass::Partition => {
                    observed_branch = "publish:partition".to_owned();
                    let r = RuntimeRefusal::indeterminate(ctx, &batch_id, "partition after publish");
                    let pr = PropagatedRefusal::from_runtime(&r);
                    if !opts.plant_uncaught_fault {
                        control = "indeterminate_505_reconcile".to_owned();
                    }
                    trace.push(vt, Some(ProtocolBoundary::Publish), "fault.partition", batch_id.clone(), control.clone(), Some((pr.code, pr.exit)));
                    propagated_refusal = Some(pr);
                }
                FaultClass::Crash => {
                    observed_branch = "publish:crash".to_owned();
                    let _ = supervisor.report_writer_failure(
                        ctx,
                        vt,
                        ChildFailure::TransientPanic { detail: "publish crash".into() },
                    );
                    if !opts.plant_uncaught_fault {
                        control = "supervisor_rest_for_one_restart".to_owned();
                    }
                    trace.push(vt, Some(ProtocolBoundary::Publish), "fault.crash", batch_id.clone(), control.clone(), None);
                }
                FaultClass::Cancel => {
                    observed_branch = "publish:cancel".to_owned();
                    // Cancel post-commit notify obligation and verify durable payload survives intact.
                    let pub_ob = lab
                        .state
                        .create_obligation(ObligationKind::SendPermit, proto_task, root, Some(format!("{batch_id}:pub")))
                        .expect("create publish notify obligation");
                    let aborted_ok = lab.state.abort_obligation(pub_ob, ObligationAbortReason::Cancel).is_ok();
                    let durable_ok = fs
                        .files()
                        .get(&dir.join(&final_name))
                        .is_some_and(|b| hash(b) == payload_digest);
                    if aborted_ok && durable_ok && !opts.plant_uncaught_fault {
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
                    .is_ok();
                    let fresh_ok = supervisor.check_fresh_read(ctx, 1).is_ok();
                    if dup_ok && fresh_ok && !opts.plant_uncaught_fault {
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
        if let Some(ob) = obligation_id.take() {
            let _ = lab.state.abort_obligation(ob, ObligationAbortReason::Cancel);
        }
    }

    // Complete task, run any non-authority tasks to quiescence, and close root region cleanly.
    let _ = lab
        .state
        .update_task(proto_task, |rec| rec.complete(Outcome::Ok(())));
    let _ = lab.run_until_quiescent();
    if let Some(reg) = lab.state.region(root) {
        reg.set_state(RegionState::Closed);
    }
    let report = lab.report();
    let vt_ns = lab.state.now.as_nanos();
    let committed_state_digest = hash_fs_state(&fs);
    let trace_digest = trace.trace_digest();

    // Strict fail-closed evidence evaluation (zero vacuous passes).
    let (oracle_observations, mut failure_reason) = if opts.oracle_feed_connected {
        match extract_runtime_fed_observations(Some(&report.oracle_report)) {
            Ok(obs) => {
                let bad: Vec<String> = obs
                    .iter()
                    .filter(|o| !o.passed)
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
        let Some(target) = recipe.target_boundary else {
            failure_reason = Some(CaseFailureReason::FaultMissed {
                recipe_id: recipe.id.clone(),
            });
            return CaseEvidence {
                identity,
                recipe,
                vt_ns,
                elapsed_ms: opts
                    .elapsed_ms_override
                    .clone()
                    .unwrap_or_else(|| format_elapsed_ms(wall_start.elapsed())),
                boundaries_reached: reached,
                observed_branch,
                control: "missed".to_owned(),
                oracle_observations,
                reconciled_batch_id: batch_id,
                committed_state_digest,
                trace,
                trace_digest,
                runtime_trace_fingerprint: report.trace_fingerprint,
                runtime_schedule_hash: report.trace_certificate.schedule_hash,
                propagated_refusal,
                verdict: CaseVerdict::Fail,
                failure_reason,
            };
        };
        if !reached.contains(&target) || !fault_applied {
            failure_reason = Some(CaseFailureReason::BoundaryNotReached { target });
        } else if control == "missed" {
            failure_reason = Some(CaseFailureReason::FaultMissed {
                recipe_id: recipe.id.clone(),
            });
        }
    }

    let verdict = if failure_reason.is_none() {
        CaseVerdict::Pass
    } else {
        CaseVerdict::Fail
    };
    let elapsed_ms = opts
        .elapsed_ms_override
        .clone()
        .unwrap_or_else(|| format_elapsed_ms(wall_start.elapsed()));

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
        // Also exercise `NodeSupervisor::report_harvest_failure` backoff determinism.
        let mut sup = NodeSupervisor::new();
        sup.register_harvest_source("ferc.etariff.ref");
        let backoff_ns = sup.report_harvest_failure("ferc.etariff.ref", ev.vt_ns);
        ev.trace.push(
            ev.vt_ns,
            Some(ProtocolBoundary::Reserve),
            "harvest.backoff",
            "ferc.etariff.ref",
            format!("backoff_ns={backoff_ns}"),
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
    let wall_start = WallInstant::now();
    let _ = verify_pinned_oracle_registry();
    let seeds = LabProfile::ci_seeds();
    let mut boundary_hits: BTreeMap<ProtocolBoundary, u64> = ProtocolBoundary::ALL
        .into_iter()
        .map(|b| (b, 0u64))
        .collect();
    let mut passed_cases = 0usize;
    let mut failed_cases = 0usize;
    let mut first_failure: Option<Box<CaseEvidence>> = None;
    let mut total_vt_ns = 0u64;
    let mut h = Hasher::new();
    h.update(b"fpline.lab.ci_matrix.v1\0");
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
            let ev = run_reference_protocol(id, recipe.clone(), &opts);
            total_vt_ns = total_vt_ns.saturating_add(ev.vt_ns);
            for b in &ev.boundaries_reached {
                *boundary_hits.entry(*b).or_insert(0) += 1;
            }
            h.update(&seed.to_le_bytes());
            h.update(ev.trace_digest.as_bytes());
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

    MatrixSummary {
        profile: LabProfile::Ci,
        seed_count: seeds.len(),
        total_cases: passed_cases + failed_cases,
        passed_cases,
        failed_cases,
        boundary_hits,
        matrix_digest: h.finalize(),
        first_failure,
        total_vt_ns,
        elapsed_ms: format_elapsed_ms(wall_start.elapsed()),
    }
}

/// Execute real `asupersync::lab::explorer::DporExplorer` exploration over equal-priority
/// concurrent tasks visiting all three mandatory boundaries (`reserve`, `commit`, `publish`).
///
/// Uses equal priority (`0`) and explicit `yield_now().await` points so `LabRuntime` explores
/// genuinely distinct interleavings (`unique_classes >= 2` for multi-run samples). When a
/// DPOR sleep-set round exhausts its race backtrack queue before `max_runs`, a fresh base
/// seed starts the next deterministic DPOR round until exactly `max_runs` runs execute.
pub fn run_dpor_exploration(base_seed: u64, max_runs: usize) -> DporSummary {
    let wall_start = WallInstant::now();
    let hits = Arc::new(Mutex::new(
        ProtocolBoundary::ALL
            .into_iter()
            .map(|b| (b, 0u64))
            .collect::<BTreeMap<_, _>>(),
    ));
    let observed_orders: Arc<Mutex<BTreeSet<Vec<&'static str>>>> =
        Arc::new(Mutex::new(BTreeSet::new()));
    let mut executed_runs = 0usize;
    let mut violations = 0usize;
    let mut dpor_classes: BTreeSet<u64> = BTreeSet::new();
    let mut next_seed = base_seed;

    while executed_runs < max_runs {
        let remaining = max_runs - executed_runs;
        let cfg = ExplorerConfig::new(next_seed, remaining).max_steps(2048);
        let mut explorer = DporExplorer::new(cfg);
        let hits_cb = Arc::clone(&hits);
        let orders_cb = Arc::clone(&observed_orders);
        let report = explorer.explore(move |lab: &mut LabRuntime| {
            let root = lab.state.create_root_region(Budget::INFINITE);
            let log: Arc<Mutex<Vec<(ProtocolBoundary, &'static str)>>> =
                Arc::new(Mutex::new(Vec::new()));
            let mut tasks = Vec::with_capacity(3);
            for (boundary, tag_a, tag_b) in [
                (ProtocolBoundary::Reserve, "r1", "r2"),
                (ProtocolBoundary::Commit, "c1", "c2"),
                (ProtocolBoundary::Publish, "p1", "p2"),
            ] {
                let l = Arc::clone(&log);
                let (tid, _) = lab
                    .state
                    .create_task(root, Budget::INFINITE, async move {
                        l.lock().expect("dpor log lock").push((boundary, tag_a));
                        asupersync::runtime::yield_now().await;
                        l.lock().expect("dpor log lock").push((boundary, tag_b));
                    })
                    .expect("create dpor task");
                tasks.push(tid);
            }
            {
                let mut sched = lab.scheduler.lock();
                for tid in tasks {
                    sched.schedule(tid, 0);
                }
            }
            let _ = lab.run_until_quiescent();
            if let Some(reg) = lab.state.region(root) {
                reg.set_state(RegionState::Closed);
            }
            let entries = log.lock().expect("dpor log lock").clone();
            let seen: BTreeSet<ProtocolBoundary> = entries.iter().map(|(b, _)| *b).collect();
            let mut hmap = hits_cb.lock().expect("dpor hits lock");
            for b in seen {
                *hmap.entry(b).or_insert(0) += 1;
            }
            let seq: Vec<&'static str> = entries.into_iter().map(|(_, t)| t).collect();
            orders_cb.lock().expect("dpor orders lock").insert(seq);
        });
        if report.total_runs == 0 {
            break;
        }
        executed_runs += report.total_runs;
        violations += report.violations.len();
        for run in &report.runs {
            dpor_classes.insert(run.fingerprint);
        }
        next_seed = next_seed.wrapping_add(report.total_runs as u64 + 1);
    }

    let distinct_orders = observed_orders.lock().expect("dpor orders lock").len();
    let unique_classes = dpor_classes.len().max(distinct_orders);
    let boundary_hits = hits.lock().expect("dpor hits lock").clone();
    let mut h = Hasher::new();
    h.update(b"fpline.lab.dpor.v1\0");
    h.update(&base_seed.to_le_bytes());
    h.update(&(executed_runs as u64).to_le_bytes());
    h.update(&(unique_classes as u64).to_le_bytes());
    h.update(&(violations as u64).to_le_bytes());
    for (b, c) in &boundary_hits {
        h.update(b.as_str().as_bytes());
        h.update(&c.to_le_bytes());
    }
    DporSummary {
        base_seed,
        configured_nightly_cases: LabProfile::Nightly.dpor_case_count(),
        executed_runs,
        unique_classes,
        violations,
        boundary_hits,
        summary_digest: h.finalize(),
        elapsed_ms: format_elapsed_ms(wall_start.elapsed()),
    }
}
