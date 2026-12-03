//! Structured region tree, Spork supervision (`one_for_one` node, `rest_for_one` storage),
//! restart window tracking (5 restarts/60s), and read-only degraded mode (§39.9, BD-022).

use crate::budget::{RuntimeRefusal, RuntimeRefusalCode};
use crate::caps::{CapabilityRow, RegionKind};
use asupersync::supervision::{RestartConfig, RestartTracker, RestartVerdict};
use fpline_core::determinism::{ClassifiedOutput, OutputClass};
use fpline_core::hash::{self, Digest};
use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

/// Five restarts per 60 s per child (§39.9).
pub const MAX_RESTARTS_PER_WINDOW: u32 = 5;
pub const RESTART_WINDOW_SECS: u64 = 60;

/// Supervision topology strategy.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SupervisorTopology {
    /// Failure of one child never restarts siblings (NodeRegion).
    OneForOne,
    /// Failure of a child restarts downstream siblings started after it (StorageRegion, AuthorityRegion).
    RestForOne,
}

impl ClassifiedOutput for SupervisorTopology {
    const OUTPUT_CLASS: OutputClass = OutputClass::Exact;
}

/// Live operational state of a per-context ledger writer.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum WriterStatus {
    Active {
        writer_id: String,
        generation: u64,
        last_verified_seq: u64,
    },
    /// Read-only degraded mode: writer is NEVER restarted onto unverified authority.
    Degraded {
        last_verified_seq: u64,
        reason: String,
    },
}

impl ClassifiedOutput for WriterStatus {
    const OUTPUT_CLASS: OutputClass = OutputClass::Exact;
}

/// Live state of a downstream projection runner.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProjectionStatus {
    Ready { high_water_seq: u64 },
    Rebuilding { last_verified_seq: u64 },
}

impl ClassifiedOutput for ProjectionStatus {
    const OUTPUT_CLASS: OutputClass = OutputClass::Exact;
}

/// Reason a child region failed.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ChildFailure {
    /// Transient panic/crash eligible for bounded restart (up to 5 per 60 s).
    TransientPanic { detail: String },
    /// Persistence fault (short write, flush error, corrupt tail). NEVER silently restarted.
    PersistenceFault { detail: String },
}

/// Deterministic event recorded in a region failure trace.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TraceEvent {
    pub timestamp_ns: u64,
    pub region: RegionKind,
    pub context: Option<String>,
    pub action: String,
    pub refusal_code: Option<u16>,
}

/// Pinned trace of a region failure sequence with portable BLAKE3 digest.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RegionFailureTrace {
    pub events: Vec<TraceEvent>,
}

impl RegionFailureTrace {
    pub fn canonical_bytes(&self) -> Vec<u8> {
        let mut out = String::from("fpline.region_trace/1\n");
        for ev in &self.events {
            let ctx = ev.context.as_deref().unwrap_or("-");
            let code = ev
                .refusal_code
                .map(|c| c.to_string())
                .unwrap_or_else(|| "-".to_owned());
            out.push_str(&format!(
                "{}|{}|{}|{}|{}\n",
                ev.timestamp_ns,
                ev.region.name(),
                ctx,
                ev.action,
                code
            ));
        }
        out.into_bytes()
    }

    pub fn digest(&self) -> Digest {
        hash::hash(&self.canonical_bytes())
    }
}

impl ClassifiedOutput for RegionFailureTrace {
    const OUTPUT_CLASS: OutputClass = OutputClass::BitwisePortable;
}

/// Doctor probe snapshot served from `OperationsRegion` even when storage writers are degraded.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DoctorSnapshot {
    pub operations_generation: u64,
    pub degraded_contexts: BTreeMap<String, u64>,
    pub active_contexts: BTreeMap<String, u64>,
    pub projection_generation: u64,
    pub projection_status: ProjectionStatus,
}

impl ClassifiedOutput for DoctorSnapshot {
    const OUTPUT_CLASS: OutputClass = OutputClass::Exact;
}

struct ContextWriterEntry {
    status: WriterStatus,
    tracker: RestartTracker,
    restarts: u64,
}

/// Complete §39.9 `NodeRegion` supervisor tree (`one_for_one` at node, `rest_for_one` in storage).
pub struct NodeSupervisor {
    node_topology: SupervisorTopology,
    storage_topology: SupervisorTopology,
    authority_topology: SupervisorTopology,
    operations_generation: u64,
    projection_generation: u64,
    projection_status: ProjectionStatus,
    harvest_generations: BTreeMap<String, u64>,
    writers: BTreeMap<String, ContextWriterEntry>,
    active_writer_tokens: BTreeMap<String, String>,
    registered_regions: BTreeSet<RegionKind>,
    trace: Vec<TraceEvent>,
}

impl NodeSupervisor {
    pub fn new() -> Self {
        let mut registered = BTreeSet::new();
        for leaf in RegionKind::ALL_LEAVES {
            registered.insert(leaf);
        }
        Self {
            node_topology: SupervisorTopology::OneForOne,
            storage_topology: SupervisorTopology::RestForOne,
            authority_topology: SupervisorTopology::RestForOne,
            operations_generation: 1,
            projection_generation: 1,
            projection_status: ProjectionStatus::Ready { high_water_seq: 0 },
            harvest_generations: BTreeMap::new(),
            writers: BTreeMap::new(),
            active_writer_tokens: BTreeMap::new(),
            registered_regions: registered,
            trace: Vec::new(),
        }
    }

    pub const fn node_topology(&self) -> SupervisorTopology {
        self.node_topology
    }

    pub const fn storage_topology(&self) -> SupervisorTopology {
        self.storage_topology
    }

    pub const fn authority_topology(&self) -> SupervisorTopology {
        self.authority_topology
    }

    pub fn capability_row_for(&self, region: RegionKind) -> CapabilityRow {
        region.capability_row()
    }

    /// Register a single authorized writer for `context` (`INV-SUB-08`).
    /// Attempting to attach a second concurrent active writer for the same context is refused,
    /// and a degraded context is NEVER silently overwritten without reviewed repair.
    pub fn register_writer(
        &mut self,
        context: impl Into<String>,
        writer_id: impl Into<String>,
        initial_seq: u64,
    ) -> Result<(), RuntimeRefusal> {
        let ctx = context.into();
        let wid = writer_id.into();
        if let Some(entry) = self.writers.get(&ctx)
            && let WriterStatus::Degraded {
                last_verified_seq,
                reason,
            } = &entry.status
        {
            return Err(RuntimeRefusal::writer_degraded(
                &ctx,
                *last_verified_seq,
                format!("cannot re-register degraded context `{ctx}` without reviewed repair: {reason}"),
            ));
        }
        if let Some(existing) = self.active_writer_tokens.get(&ctx) {
            if existing != &wid {
                return Err(RuntimeRefusal::writer_degraded(
                    &ctx,
                    initial_seq,
                    format!("context `{ctx}` already owned by writer `{existing}` (INV-SUB-08)"),
                ));
            }
            // Idempotent re-registration by the same active writer MUST preserve its
            // generation, restart count, and sliding RestartTracker window.
            if let Some(entry) = self.writers.get_mut(&ctx)
                && let WriterStatus::Active {
                    last_verified_seq, ..
                } = &mut entry.status
            {
                *last_verified_seq = (*last_verified_seq).max(initial_seq);
                return Ok(());
            }
        }
        let cfg = RestartConfig::new(
            MAX_RESTARTS_PER_WINDOW,
            Duration::from_secs(RESTART_WINDOW_SECS),
        );
        self.active_writer_tokens.insert(ctx.clone(), wid.clone());
        self.writers.insert(
            ctx,
            ContextWriterEntry {
                status: WriterStatus::Active {
                    writer_id: wid,
                    generation: 1,
                    last_verified_seq: initial_seq,
                },
                tracker: RestartTracker::from_restart_config(cfg),
                restarts: 0,
            },
        );
        Ok(())
    }

    /// Explicitly restore a degraded context ONLY after an operator-reviewed immutable repair.
    pub fn clear_degraded_after_reviewed_repair(
        &mut self,
        context: impl Into<String>,
        writer_id: impl Into<String>,
        verified_seq: u64,
    ) {
        let ctx = context.into();
        let wid = writer_id.into();
        let cfg = RestartConfig::new(
            MAX_RESTARTS_PER_WINDOW,
            Duration::from_secs(RESTART_WINDOW_SECS),
        );
        self.active_writer_tokens.insert(ctx.clone(), wid.clone());
        self.writers.insert(
            ctx.clone(),
            ContextWriterEntry {
                status: WriterStatus::Active {
                    writer_id: wid,
                    generation: 1,
                    last_verified_seq: verified_seq,
                },
                tracker: RestartTracker::from_restart_config(cfg),
                restarts: 0,
            },
        );
        self.trace.push(TraceEvent {
            timestamp_ns: 0,
            region: RegionKind::LedgerWriter,
            context: Some(ctx),
            action: format!("cleared_degraded_after_reviewed_repair_seq_{verified_seq}"),
            refusal_code: None,
        });
    }

    pub fn register_harvest_source(&mut self, source_key: impl Into<String>) {
        self.harvest_generations.entry(source_key.into()).or_insert(1);
    }

    /// Advance verified sequence for an active writer. Fails with 542 if degraded.
    pub fn record_verified_commit(&mut self, context: &str, new_seq: u64) -> Result<(), RuntimeRefusal> {
        let Some(entry) = self.writers.get_mut(context) else {
            return Err(RuntimeRefusal::writer_degraded(
                context,
                0,
                "context writer not registered",
            ));
        };
        match &mut entry.status {
            WriterStatus::Active {
                last_verified_seq, ..
            } => {
                *last_verified_seq = (*last_verified_seq).max(new_seq);
                Ok(())
            }
            WriterStatus::Degraded {
                last_verified_seq,
                reason,
            } => Err(RuntimeRefusal::writer_degraded(
                context,
                *last_verified_seq,
                reason.clone(),
            )),
        }
    }

    /// Report a failure in `LedgerWriterRegion{context}` at virtual time `now_ns`.
    ///
    /// - `PersistenceFault`: immediately degrades the context (542, exit 4); NEVER restarts.
    /// - `TransientPanic`: allows up to 5 restarts per 60 s via `asupersync::RestartTracker`;
    ///   the 6th failure escalates into read-only degraded mode (542, exit 4) with no 7th start.
    /// - Because `StorageRegion` is `rest_for_one`, any writer restart restarts `ProjectionRegion`
    ///   (`projection_generation += 1`, `ProjectionStatus::Rebuilding`).
    /// - Because `NodeRegion` is `one_for_one`, `OperationsRegion` is NEVER restarted.
    pub fn report_writer_failure(
        &mut self,
        context: &str,
        now_ns: u64,
        failure: ChildFailure,
    ) -> Result<u64, RuntimeRefusal> {
        let Some(entry) = self.writers.get_mut(context) else {
            return Err(RuntimeRefusal::writer_degraded(
                context,
                0,
                "context writer not registered",
            ));
        };

        let last_seq = match &entry.status {
            WriterStatus::Active {
                last_verified_seq, ..
            } => *last_verified_seq,
            WriterStatus::Degraded {
                last_verified_seq,
                reason,
            } => {
                let refusal = RuntimeRefusal::writer_degraded(
                    context,
                    *last_verified_seq,
                    reason.clone(),
                );
                self.trace.push(TraceEvent {
                    timestamp_ns: now_ns,
                    region: RegionKind::LedgerWriter,
                    context: Some(context.to_owned()),
                    action: "already_degraded_no_restart".to_owned(),
                    refusal_code: Some(RuntimeRefusalCode::WriterDegraded.code()),
                });
                return Err(refusal);
            }
        };

        match failure {
            ChildFailure::PersistenceFault { detail } => {
                entry.status = WriterStatus::Degraded {
                    last_verified_seq: last_seq,
                    reason: detail.clone(),
                };
                self.active_writer_tokens.remove(context);
                self.projection_status = ProjectionStatus::Rebuilding {
                    last_verified_seq: last_seq,
                };
                self.trace.push(TraceEvent {
                    timestamp_ns: now_ns,
                    region: RegionKind::LedgerWriter,
                    context: Some(context.to_owned()),
                    action: "persistence_fault_degraded".to_owned(),
                    refusal_code: Some(RuntimeRefusalCode::WriterDegraded.code()),
                });
                Err(RuntimeRefusal::writer_degraded(context, last_seq, detail))
            }
            ChildFailure::TransientPanic { detail } => match entry.tracker.evaluate(now_ns) {
                RestartVerdict::Allowed { attempt, .. } => {
                    entry.tracker.record(now_ns);
                    entry.restarts += 1;
                    let new_gen = if let WriterStatus::Active {
                        generation, ..
                    } = &mut entry.status
                    {
                        *generation += 1;
                        *generation
                    } else {
                        1
                    };
                    // StorageRegion rest_for_one: restart downstream projections.
                    self.projection_generation += 1;
                    self.projection_status = ProjectionStatus::Rebuilding {
                        last_verified_seq: last_seq,
                    };
                    self.trace.push(TraceEvent {
                        timestamp_ns: now_ns,
                        region: RegionKind::LedgerWriter,
                        context: Some(context.to_owned()),
                        action: format!("restarted_attempt_{attempt}_gen_{new_gen}"),
                        refusal_code: None,
                    });
                    self.trace.push(TraceEvent {
                        timestamp_ns: now_ns,
                        region: RegionKind::Projection,
                        context: Some(context.to_owned()),
                        action: format!(
                            "rest_for_one_restarted_gen_{}",
                            self.projection_generation
                        ),
                        refusal_code: None,
                    });
                    Ok(new_gen)
                }
                RestartVerdict::Denied { .. } => {
                    let msg = format!(
                        "restart window exhausted ({MAX_RESTARTS_PER_WINDOW} restarts/{RESTART_WINDOW_SECS}s): {detail}"
                    );
                    entry.status = WriterStatus::Degraded {
                        last_verified_seq: last_seq,
                        reason: msg.clone(),
                    };
                    self.active_writer_tokens.remove(context);
                    self.projection_status = ProjectionStatus::Rebuilding {
                        last_verified_seq: last_seq,
                    };
                    self.trace.push(TraceEvent {
                        timestamp_ns: now_ns,
                        region: RegionKind::LedgerWriter,
                        context: Some(context.to_owned()),
                        action: "escalated_to_degraded".to_owned(),
                        refusal_code: Some(RuntimeRefusalCode::WriterDegraded.code()),
                    });
                    Err(RuntimeRefusal::writer_degraded(context, last_seq, msg))
                }
            },
        }
    }

    /// Report a failure in `HarvestRegion{source}`. Because `NodeRegion` is `one_for_one`,
    /// storage and operations identities are completely unchanged.
    pub fn report_harvest_failure(&mut self, source_key: &str, now_ns: u64) -> u64 {
        let generation = self
            .harvest_generations
            .entry(source_key.to_owned())
            .or_insert(1);
        *generation += 1;
        let new_gen = *generation;
        self.trace.push(TraceEvent {
            timestamp_ns: now_ns,
            region: RegionKind::Harvest,
            context: Some(source_key.to_owned()),
            action: format!("one_for_one_restarted_gen_{new_gen}"),
            refusal_code: None,
        });
        new_gen
    }

    pub fn set_projection_ready(&mut self, high_water_seq: u64) {
        self.projection_status = ProjectionStatus::Ready { high_water_seq };
    }

    /// OperationsRegion doctor probe — always available even while writers are degraded.
    pub fn doctor_probe(&self) -> DoctorSnapshot {
        let mut degraded_contexts = BTreeMap::new();
        let mut active_contexts = BTreeMap::new();
        for (ctx, entry) in &self.writers {
            match &entry.status {
                WriterStatus::Active {
                    last_verified_seq, ..
                } => {
                    active_contexts.insert(ctx.clone(), *last_verified_seq);
                }
                WriterStatus::Degraded {
                    last_verified_seq, ..
                } => {
                    degraded_contexts.insert(ctx.clone(), *last_verified_seq);
                }
            }
        }
        DoctorSnapshot {
            operations_generation: self.operations_generation,
            degraded_contexts,
            active_contexts,
            projection_generation: self.projection_generation,
            projection_status: self.projection_status,
        }
    }

    /// Check whether a freshness-required read at `required_seq` on `context` can be served.
    /// Returns 541 during rebuild and 540 when behind, while `OperationsRegion` stays up.
    pub fn check_fresh_read(&self, context: &str, required_seq: u64) -> Result<u64, RuntimeRefusal> {
        match self.projection_status {
            ProjectionStatus::Rebuilding { last_verified_seq } => {
                Err(RuntimeRefusal::projection_rebuilding(context, last_verified_seq))
            }
            ProjectionStatus::Ready { high_water_seq } if high_water_seq < required_seq => Err(
                RuntimeRefusal::projection_behind(context, high_water_seq, required_seq),
            ),
            ProjectionStatus::Ready { high_water_seq } => Ok(high_water_seq),
        }
    }

    pub fn writer_status(&self, context: &str) -> Option<&WriterStatus> {
        self.writers.get(context).map(|e| &e.status)
    }

    pub fn writer_restart_count(&self, context: &str) -> u64 {
        self.writers.get(context).map_or(0, |e| e.restarts)
    }

    pub const fn operations_generation(&self) -> u64 {
        self.operations_generation
    }

    pub const fn projection_generation(&self) -> u64 {
        self.projection_generation
    }

    pub fn active_writer_count(&self, context: &str) -> usize {
        usize::from(self.active_writer_tokens.contains_key(context))
    }

    pub fn registered_region_count(&self) -> usize {
        self.registered_regions.len()
    }

    pub fn trace(&self) -> RegionFailureTrace {
        RegionFailureTrace {
            events: self.trace.clone(),
        }
    }
}

impl Default for NodeSupervisor {
    fn default() -> Self {
        Self::new()
    }
}
