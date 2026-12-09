//! Unified `ProjectionStore` facade enforcing whole-cut anchor pinning,
//! 540/541 freshness refusals, drift diagnosis, and deterministic rebuild from log + CAS.

use std::collections::BTreeMap;
use std::path::Path;

use fpline_core::OutputClass;

#[cfg(feature = "fsqlite")]
use crate::fsqlite_engine::FsqliteEngine;
use crate::keys::{ExactAggregate, RegisteredScale};
use crate::model::{
    FilingFactRow, FilingQuery, ProjectedAnswer, ProjectionBackendKind, ProjectionBatch,
    ProjectionCut, ProjectionError, TariffTextRow,
};
use crate::segments::SegmentsEngine;

enum EngineImpl {
    #[cfg(feature = "fsqlite")]
    Fsqlite(FsqliteEngine),
    Segments(SegmentsEngine),
}

/// Receipt emitted after a deterministic rebuild from authoritative log + CAS.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RebuildReceipt {
    pub backend: ProjectionBackendKind,
    pub batches_replayed: u64,
    pub anchor: ProjectionCut,
    pub projection_digest: [u8; 32],
}

/// Bytes from a bounded snapshot read plus the independently pinned cut and state root.
/// The suffix contains only committed batches after that cut through the target.
pub struct SegmentCheckpoint<'a> {
    pub bytes: &'a [u8],
    pub cut: &'a ProjectionCut,
    pub projection_digest: [u8; 32],
    pub suffix: &'a [ProjectionBatch],
}

/// Source of a successful verified segment rebuild. A fallback preserves its cause.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum RecoveryOrigin {
    Snapshot,
    Genesis,
    GenesisAfterDiscard(ProjectionError),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SegmentRecoveryReceipt {
    pub origin: RecoveryOrigin,
    pub rebuild: RebuildReceipt,
}

/// Deterministic rebuildable projection store (INV-SUB-12: never authoritative).
pub struct ProjectionStore {
    engine: EngineImpl,
    backend_kind: ProjectionBackendKind,
    rebuilding: Option<String>,
    last_verified_digest: Option<[u8; 32]>,
}

impl ProjectionStore {
    /// Open the `KILL-FSQL` deterministic segment-backed projection store.
    #[must_use]
    pub fn open_segments(amount_scale: RegisteredScale) -> Self {
        Self {
            engine: EngineImpl::Segments(SegmentsEngine::new(amount_scale)),
            backend_kind: ProjectionBackendKind::SegmentsOnly,
            rebuilding: None,
            last_verified_digest: None,
        }
    }

    /// Open the pinned `fsqlite` projection store rooted in deterministic `ConnectionEnv::new_with_root_cx`.
    #[cfg(feature = "fsqlite")]
    pub fn open_fsqlite_deterministic(
        amount_scale: RegisteredScale,
        trace_id: u64,
        decision_id: u64,
        policy_id: u64,
    ) -> Result<Self, ProjectionError> {
        let eng = FsqliteEngine::open_deterministic(amount_scale, trace_id, decision_id, policy_id)?;
        Ok(Self {
            engine: EngineImpl::Fsqlite(eng),
            backend_kind: ProjectionBackendKind::Fsqlite,
            rebuilding: None,
            last_verified_digest: None,
        })
    }

    /// Open the default backend selected by the active BuildProfile feature flags.
    pub fn open_profile_default(
        amount_scale: RegisteredScale,
        trace_id: u64,
    ) -> Result<Self, ProjectionError> {
        #[cfg(feature = "fsqlite")]
        {
            Self::open_fsqlite_deterministic(amount_scale, trace_id, 1, 1)
        }
        #[cfg(not(feature = "fsqlite"))]
        {
            let _ = trace_id;
            Ok(Self::open_segments(amount_scale))
        }
    }

    #[must_use]
    pub const fn backend_kind(&self) -> ProjectionBackendKind {
        self.backend_kind
    }

    #[must_use]
    pub fn is_rebuilding(&self) -> bool {
        self.rebuilding.is_some()
    }

    #[must_use]
    pub fn cut(&self) -> &ProjectionCut {
        match &self.engine {
            #[cfg(feature = "fsqlite")]
            EngineImpl::Fsqlite(e) => e.cut(),
            EngineImpl::Segments(e) => e.cut(),
        }
    }

    #[must_use]
    pub fn high_water_marks(&self) -> BTreeMap<String, u64> {
        match &self.engine {
            #[cfg(feature = "fsqlite")]
            EngineImpl::Fsqlite(e) => e.high_water_marks(),
            EngineImpl::Segments(e) => e.high_water_marks(),
        }
    }

    /// Transition into rebuilding state; every read refuses `541 ProjectionRebuilding` (exit 4)
    /// until `finish_rebuild_from_log` completes.
    pub fn begin_rebuild(&mut self, reason: impl Into<String>) {
        self.rebuilding = Some(reason.into());
    }

    /// Apply one committed batch from the authority log.
    pub fn apply_batch(&mut self, batch: &ProjectionBatch) -> Result<(), ProjectionError> {
        self.last_verified_digest = None;
        match &mut self.engine {
            #[cfg(feature = "fsqlite")]
            EngineImpl::Fsqlite(e) => e.apply_batch(batch),
            EngineImpl::Segments(e) => e.apply_batch(batch),
        }
    }

    /// Seal a verified whole cut once all context high-water marks equal the cut's context heads.
    pub fn seal_cut(&mut self, cut: ProjectionCut) -> Result<[u8; 32], ProjectionError> {
        self.last_verified_digest = None;
        match &mut self.engine {
            #[cfg(feature = "fsqlite")]
            EngineImpl::Fsqlite(e) => e.seal_cut(cut)?,
            EngineImpl::Segments(e) => e.seal_cut(cut)?,
        }
        let digest = self.canonical_digest()?;
        self.last_verified_digest = Some(digest);
        Ok(digest)
    }

    /// Compute the deterministic canonical BLAKE3 digest of the entire projected state.
    pub fn canonical_digest(&self) -> Result<[u8; 32], ProjectionError> {
        match &self.engine {
            #[cfg(feature = "fsqlite")]
            EngineImpl::Fsqlite(e) => e.canonical_digest(),
            EngineImpl::Segments(e) => Ok(e.canonical_digest()),
        }
    }

    /// Digest recorded at the last whole-cut seal, invalidated by any apply.
    #[must_use]
    pub const fn sealed_digest(&self) -> Option<[u8; 32]> {
        self.last_verified_digest
    }

    /// Doctor drift check: compare current projection digest against `expected_digest`.
    /// On mismatch, transitions into `rebuilding` state (`541`) and returns `DriftDetected`.
    /// Authority is never mutated in place.
    pub fn doctor_verify_digest(
        &mut self,
        expected_digest: [u8; 32],
    ) -> Result<[u8; 32], ProjectionError> {
        let actual = self.canonical_digest()?;
        if actual != expected_digest {
            self.begin_rebuild("doctor digest mismatch");
            return Err(ProjectionError::DriftDetected {
                expected: expected_digest,
                actual,
            });
        }
        self.last_verified_digest = Some(actual);
        Ok(actual)
    }

    /// Discard all derived projection state and rebuild deterministically from authoritative
    /// log batches + verified CAS bytes to the target whole-cut anchor.
    pub fn rebuild_from_log(
        &mut self,
        batches: &[ProjectionBatch],
        target_cut: ProjectionCut,
    ) -> Result<RebuildReceipt, ProjectionError> {
        self.begin_rebuild("rebuild from authoritative log and CAS");
        match &mut self.engine {
            #[cfg(feature = "fsqlite")]
            EngineImpl::Fsqlite(e) => e.clear()?,
            EngineImpl::Segments(e) => e.clear(),
        }

        let mut replayed: u64 = 0;
        for batch in batches {
            self.apply_batch(batch)?;
            replayed += 1;
        }
        let digest = self.seal_cut(target_cut.clone())?;
        self.rebuilding = None;
        Ok(RebuildReceipt {
            backend: self.backend_kind,
            batches_replayed: replayed,
            anchor: target_cut,
            projection_digest: digest,
        })
    }

    /// Recover the segment backend to an independently pinned projection state root (§39.8).
    /// The genesis reader runs only if there is no usable checkpoint. Both replay paths
    /// stage their complete state privately. Failed full replay leaves reads gated by 541.
    pub fn recover_segments<B: AsRef<[ProjectionBatch]>>(
        &mut self,
        checkpoint: Option<SegmentCheckpoint<'_>>,
        target_cut: ProjectionCut,
        expected_root: [u8; 32],
        read_genesis: impl FnOnce() -> Result<B, ProjectionError>,
    ) -> Result<SegmentRecoveryReceipt, ProjectionError> {
        let scale = match &self.engine {
            EngineImpl::Segments(engine) => engine.registered_scale().clone(),
            #[cfg(feature = "fsqlite")]
            EngineImpl::Fsqlite(_) => return Err(ProjectionError::Backend {
                detail: "segment recovery requires the segments-only backend".into(),
            }),
        };
        self.begin_rebuild("verifying segment checkpoint and authoritative replay");
        self.last_verified_digest = None;
        let from_checkpoint = checkpoint.map(|checkpoint| {
            let engine = SegmentsEngine::from_snapshot(
                scale.clone(), checkpoint.bytes, checkpoint.cut, checkpoint.projection_digest,
            )?;
            replay_verified(engine, checkpoint.suffix, &target_cut, expected_root)
        });
        let (engine, replayed, origin) = match from_checkpoint {
            Some(Ok((engine, replayed))) => (engine, replayed, RecoveryOrigin::Snapshot),
            other => {
                let origin = match other {
                    Some(Err(reason)) => RecoveryOrigin::GenesisAfterDiscard(reason),
                    _ => RecoveryOrigin::Genesis,
                };
                let batches = read_genesis()?;
                let (engine, replayed) = replay_verified(
                    SegmentsEngine::new(scale), batches.as_ref(), &target_cut, expected_root,
                )?;
                (engine, replayed, origin)
            }
        };
        self.engine = EngineImpl::Segments(engine);
        self.last_verified_digest = Some(expected_root);
        self.rebuilding = None;
        Ok(SegmentRecoveryReceipt {
            origin,
            rebuild: RebuildReceipt {
                backend: self.backend_kind,
                batches_replayed: replayed,
                anchor: target_cut,
                projection_digest: expected_root,
            },
        })
    }

    /// Enforce freshness, whole-cut sealing, and rebuild gates before serving any read.
    pub fn check_read_gates(
        &self,
        required_cut: Option<&ProjectionCut>,
        allow_older_cut: bool,
    ) -> Result<(), ProjectionError> {
        if let Some(ref reason) = self.rebuilding {
            return Err(ProjectionError::rebuilding(reason.clone()));
        }
        let hwm = self.high_water_marks();
        let sealed = &self.cut().context_heads;
        for (ctx, &have_seq) in &hwm {
            if have_seq > 0 && sealed.get(ctx).copied().unwrap_or(0) != have_seq {
                return Err(ProjectionError::CutIntegrityViolation {
                    detail: format!(
                        "projection context '{ctx}' has unsealed hwm {have_seq} vs sealed cut {}",
                        sealed.get(ctx).copied().unwrap_or(0)
                    ),
                });
            }
        }
        for (ctx, &sealed_seq) in sealed {
            if sealed_seq > 0 && hwm.get(ctx).copied().unwrap_or(0) != sealed_seq {
                return Err(ProjectionError::CutIntegrityViolation {
                    detail: format!(
                        "projection context '{ctx}' sealed cut {sealed_seq} disagrees with hwm {}",
                        hwm.get(ctx).copied().unwrap_or(0)
                    ),
                });
            }
        }
        if let Some(req) = required_cut {
            let lagging = self.cut().lagging_contexts_against(req);
            if !lagging.is_empty() && !allow_older_cut {
                return Err(ProjectionError::behind(
                    &req.anchor_id,
                    &self.cut().anchor_id,
                    lagging,
                ));
            }
        }
        Ok(())
    }

    /// Query indexed filing facts ordered strictly by exact 16-byte decimal key, returning
    /// an anchor-pinned answer (§39.8).
    pub fn query_filing_facts(
        &self,
        query: &FilingQuery,
    ) -> Result<ProjectedAnswer<Vec<FilingFactRow>>, ProjectionError> {
        self.query_filing_window(query, None)
    }

    /// Return a bounded slice of the filtered total order at the sealed cut.
    pub fn query_filing_page(
        &self, query: &FilingQuery, offset: u64, limit: u32,
    ) -> Result<ProjectedAnswer<Vec<FilingFactRow>>, ProjectionError> {
        self.query_filing_window(query, Some((offset, limit)))
    }

    fn query_filing_window(
        &self, query: &FilingQuery, window: Option<(u64, u32)>,
    ) -> Result<ProjectedAnswer<Vec<FilingFactRow>>, ProjectionError> {
        self.check_read_gates(query.required_cut.as_ref(), query.allow_older_cut)?;
        let rows = match &self.engine {
            #[cfg(feature = "fsqlite")]
            EngineImpl::Fsqlite(e) => e.query_filing_window(query, window)?,
            EngineImpl::Segments(e) => e.query_filing_window(query, window)?,
        };
        // No row can change through the writer between sealing and this
        // read: mutations invalidate the digest and unsealed reads refuse.
        // In particular a bounded SQL page must not scan and decode the
        // entire filing table again just to reproduce its cut digest.
        let digest = match (window, self.last_verified_digest) {
            (Some(_), Some(sealed)) => sealed,
            _ => self.canonical_digest()?,
        };
        Ok(ProjectedAnswer {
            value: rows,
            anchor: self.cut().clone(),
            projection_digest: digest,
            backend: self.backend_kind,
            evidence_class: OutputClass::Exact,
        })
    }

    /// Compute exact checked `i128` aggregation over matching filing facts in Rust,
    /// pinned to the active whole cut.
    pub fn aggregate_filing_amounts(
        &self,
        query: &FilingQuery,
    ) -> Result<ProjectedAnswer<ExactAggregate>, ProjectionError> {
        self.check_read_gates(query.required_cut.as_ref(), query.allow_older_cut)?;
        let agg = match &self.engine {
            #[cfg(feature = "fsqlite")]
            EngineImpl::Fsqlite(e) => e.aggregate_filing_amounts(query)?,
            EngineImpl::Segments(e) => e.aggregate_filing_amounts(query)?,
        };
        let digest = self.canonical_digest()?;
        Ok(ProjectedAnswer {
            value: agg,
            anchor: self.cut().clone(),
            projection_digest: digest,
            backend: self.backend_kind,
            evidence_class: OutputClass::Exact,
        })
    }

    /// Deterministic tariff full-text query pinned to the active whole cut.
    pub fn search_tariffs(
        &self,
        query_text: &str,
        required_cut: Option<&ProjectionCut>,
        allow_older_cut: bool,
    ) -> Result<ProjectedAnswer<Vec<TariffTextRow>>, ProjectionError> {
        self.check_read_gates(required_cut, allow_older_cut)?;
        let rows = match &self.engine {
            #[cfg(feature = "fsqlite")]
            EngineImpl::Fsqlite(e) => e.search_tariffs(query_text)?,
            EngineImpl::Segments(e) => e.search_tariffs(query_text),
        };
        let digest = self.canonical_digest()?;
        Ok(ProjectedAnswer {
            value: rows,
            anchor: self.cut().clone(),
            projection_digest: digest,
            backend: self.backend_kind,
            evidence_class: OutputClass::Exact,
        })
    }

    /// Obtain the same sealed snapshot bytes used by the file publisher for storage in CAS.
    pub fn segments_snapshot_bytes(&self) -> Result<Vec<u8>, ProjectionError> {
        self.check_read_gates(None, false)?;
        match &self.engine {
            EngineImpl::Segments(e) => e.snapshot_bytes(),
            #[cfg(feature = "fsqlite")]
            EngineImpl::Fsqlite(_) => Err(ProjectionError::Backend {
                detail: "segment snapshots require the segments-only backend".into(),
            }),
        }
    }

    /// Persist a segment snapshot when using the `KILL-FSQL` segment backend.
    pub fn persist_segments_snapshot(&self, dir: &Path) -> Result<[u8; 32], ProjectionError> {
        self.check_read_gates(None, false)?;
        match &self.engine {
            EngineImpl::Segments(e) => e.persist_snapshot(dir),
            #[cfg(feature = "fsqlite")]
            EngineImpl::Fsqlite(_) => Err(ProjectionError::Backend {
                detail: "persist_segments_snapshot applies only to segments-only backend".into(),
            }),
        }
    }

    /// Test helper: simulate on-disk/memory drift inside `fsqlite` to verify doctor rebuild.
    #[cfg(feature = "fsqlite")]
    pub fn inject_test_drift_corrupt_account(
        &self,
        fact_id: &str,
        corrupted_account: &str,
    ) -> Result<(), ProjectionError> {
        match &self.engine {
            EngineImpl::Fsqlite(e) => {
                e.inject_test_drift_corrupt_account(fact_id, corrupted_account)
            }
            EngineImpl::Segments(_) => Err(ProjectionError::Backend {
                detail: "drift injection requires fsqlite backend".into(),
            }),
        }
    }
}

fn replay_verified(
    mut engine: SegmentsEngine,
    batches: &[ProjectionBatch],
    target_cut: &ProjectionCut,
    expected: [u8; 32],
) -> Result<(SegmentsEngine, u64), ProjectionError> {
    for batch in batches {
        engine.apply_batch(batch)?;
    }
    engine.seal_cut(target_cut.clone())?;
    let actual = engine.canonical_digest();
    if actual != expected {
        return Err(ProjectionError::DriftDetected { expected, actual });
    }
    Ok((engine, batches.len() as u64))
}
