//! Unified `ProjectionStore` facade enforcing whole-cut anchor pinning,
//! 540/541 freshness refusals, drift diagnosis, and deterministic rebuild from log + CAS.

use std::collections::BTreeMap;
use std::path::Path;

use fpline_core::OutputClass;

#[cfg(feature = "fsqlite")]
use crate::fsqlite_engine::FsqliteEngine;
use crate::keys::{ExactAggregate, RegisteredScale};
use crate::model::{
    EpisodeLeaderboardQuery, EpisodeLeaderboardRow, FilingFactRow, FilingQuery, MeasVintageQuery,
    MeasVintageRow, PeriodCloseRow, ProjectedAnswer, ProjectionBackendKind, ProjectionBatch,
    ProjectionCut, ProjectionError, TariffTextRow,
};
use crate::segments::SegmentsEngine;
use crate::snapshot::{
    SnapshotRejectReason, decode_verified_snapshot, persist_snapshot_bytes,
};

enum EngineImpl {
    #[cfg(feature = "fsqlite")]
    Fsqlite(FsqliteEngine),
    Segments(SegmentsEngine),
}

impl EngineImpl {
    fn hwm_digests(&self) -> BTreeMap<String, (u64, [u8; 32])> {
        match self {
            #[cfg(feature = "fsqlite")]
            Self::Fsqlite(e) => e.hwm_digests(),
            Self::Segments(e) => e.hwm_digests(),
        }
    }
}

/// Receipt emitted after a deterministic rebuild from authoritative log + CAS.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RebuildReceipt {
    pub backend: ProjectionBackendKind,
    pub batches_replayed: u64,
    pub anchor: ProjectionCut,
    pub projection_digest: [u8; 32],
}

/// Truthful disposition reported after attempting a disposable `FMT-PROJ-1` warm start (`BD-955`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum WarmStartDisposition {
    WarmSnapshot,
    RebuiltFromLog { reason: SnapshotRejectReason },
}

impl WarmStartDisposition {
    #[must_use]
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::WarmSnapshot => "warm_snapshot",
            Self::RebuiltFromLog { .. } => "rebuilt_from_log",
        }
    }
}

/// Receipt emitted by `ProjectionStore::restore_or_rebuild_from_log`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WarmStartReceipt {
    pub disposition: WarmStartDisposition,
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
    #[cfg(feature = "fsqlite")]
    fsqlite_ids: (u64, u64, u64),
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
            #[cfg(feature = "fsqlite")]
            fsqlite_ids: (1, 1, 1),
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
            fsqlite_ids: (trace_id, decision_id, policy_id),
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
    pub fn amount_scale(&self) -> &RegisteredScale {
        match &self.engine {
            #[cfg(feature = "fsqlite")]
            EngineImpl::Fsqlite(e) => e.amount_scale(),
            EngineImpl::Segments(e) => e.amount_scale(),
        }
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

    #[must_use]
    pub fn hwm_digests(&self) -> BTreeMap<String, (u64, [u8; 32])> {
        self.engine.hwm_digests()
    }

    /// Transition into rebuilding state; every read refuses `541 ProjectionRebuilding` (exit 4)
    /// until `finish_rebuild_from_log` completes.
    pub fn begin_rebuild(&mut self, reason: impl Into<String>) {
        self.rebuilding = Some(reason.into());
        self.last_verified_digest = None;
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
        #[cfg(feature = "fsqlite")]
        let prev_cut = self.cut().clone();
        match &mut self.engine {
            #[cfg(feature = "fsqlite")]
            EngineImpl::Fsqlite(e) => e.seal_cut(cut)?,
            EngineImpl::Segments(e) => e.seal_cut(cut)?,
        }
        let digest = match self.canonical_digest() {
            Ok(d) => d,
            Err(err) => {
                #[cfg(feature = "fsqlite")]
                if let EngineImpl::Fsqlite(e) = &mut self.engine {
                    e.restore_cut(prev_cut);
                }
                return Err(err);
            }
        };
        if self.rebuilding.is_none() {
            self.last_verified_digest = Some(digest);
        }
        Ok(digest)
    }

    fn read_digest(&self) -> Result<[u8; 32], ProjectionError> {
        match self.last_verified_digest {
            Some(d) => Ok(d),
            None => self.canonical_digest(),
        }
    }

    fn restore_into_candidate(
        &self,
        decoded: crate::snapshot::DecodedSnapshot,
    ) -> Result<(EngineImpl, [u8; 32]), ProjectionError> {
        let scale = self.amount_scale().clone();
        match &self.engine {
            #[cfg(feature = "fsqlite")]
            EngineImpl::Fsqlite(_) => {
                let (t, d, p) = self.fsqlite_ids;
                let mut cand = FsqliteEngine::open_deterministic(scale, t, d, p)?;
                cand.restore_decoded_snapshot(decoded)?;
                let dig = cand.canonical_digest()?;
                Ok((EngineImpl::Fsqlite(cand), dig))
            }
            EngineImpl::Segments(_) => {
                let mut cand = SegmentsEngine::new(scale);
                cand.restore_decoded_snapshot(decoded);
                let dig = cand.canonical_digest();
                Ok((EngineImpl::Segments(cand), dig))
            }
        }
    }

    /// Return the last verified projection digest, if anchored by commit, restore, rebuild, or doctor.
    #[must_use]
    pub fn last_verified_digest(&self) -> Option<[u8; 32]> {
        self.last_verified_digest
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
        if self.rebuilding.is_none() {
            self.last_verified_digest = Some(actual);
        }
        Ok(actual)
    }

    /// Discard all derived projection state and rebuild deterministically from authoritative
    /// log batches + verified CAS bytes to the target whole-cut anchor.
    /// Replays into a fresh candidate engine before swapping so failed rebuilds never expose
    /// half-replayed state via metadata/digest getters.
    pub fn rebuild_from_log(
        &mut self,
        batches: &[ProjectionBatch],
        target_cut: ProjectionCut,
    ) -> Result<RebuildReceipt, ProjectionError> {
        self.rebuild_candidate(batches, target_cut, None)
    }

    fn rebuild_candidate(
        &mut self,
        batches: &[ProjectionBatch],
        target_cut: ProjectionCut,
        expected_hwms: Option<&BTreeMap<String, (u64, [u8; 32])>>,
    ) -> Result<RebuildReceipt, ProjectionError> {
        self.begin_rebuild("rebuild from authoritative log and CAS");
        let scale = self.amount_scale().clone();
        let mut candidate = match &self.engine {
            #[cfg(feature = "fsqlite")]
            EngineImpl::Fsqlite(_) => {
                let (t, d, p) = self.fsqlite_ids;
                EngineImpl::Fsqlite(FsqliteEngine::open_deterministic(scale, t, d, p)?)
            }
            EngineImpl::Segments(_) => EngineImpl::Segments(SegmentsEngine::new(scale)),
        };
        let mut replayed: u64 = 0;
        for batch in batches {
            match &mut candidate {
                #[cfg(feature = "fsqlite")]
                EngineImpl::Fsqlite(e) => e.apply_batch(batch)?,
                EngineImpl::Segments(e) => e.apply_batch(batch)?,
            }
            replayed += 1;
        }
        // Sealing checks sequence numbers. Recovery also has an independent
        // batch digest for each context, even if the checkpoint was missing.
        if let Some(expected) = expected_hwms
            && !crate::snapshot::hwms_equal(&candidate.hwm_digests(), expected)
        {
            return Err(ProjectionError::CutIntegrityViolation {
                detail: "replayed projection heads disagree with the expected ledger digests".into(),
            });
        }
        let digest = match &mut candidate {
            #[cfg(feature = "fsqlite")]
            EngineImpl::Fsqlite(e) => {
                e.seal_cut(target_cut.clone())?;
                e.canonical_digest()?
            }
            EngineImpl::Segments(e) => {
                e.seal_cut(target_cut.clone())?;
                e.canonical_digest()
            }
        };
        self.engine = candidate;
        self.last_verified_digest = Some(digest);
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
            _ => self.read_digest()?,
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
        let digest = self.read_digest()?;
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
        let digest = self.read_digest()?;
        Ok(ProjectedAnswer {
            value: rows,
            anchor: self.cut().clone(),
            projection_digest: digest,
            backend: self.backend_kind,
            evidence_class: OutputClass::Exact,
        })
    }

    /// Query `CELL-MEAS` measurement vintages ordered strictly by 16-byte `OrderedDecimalKey`,
    /// enforcing 540 `ProjectionBehind` and 541 `ProjectionRebuilding` (`BD-110`).
    pub fn query_meas_vintages(
        &self,
        query: &MeasVintageQuery,
    ) -> Result<ProjectedAnswer<Vec<MeasVintageRow>>, ProjectionError> {
        self.check_read_gates(query.required_cut.as_ref(), query.allow_older_cut)?;
        let rows = match &self.engine {
            #[cfg(feature = "fsqlite")]
            EngineImpl::Fsqlite(e) => e.query_meas_vintages(query)?,
            EngineImpl::Segments(e) => e.query_meas_vintages(query)?,
        };
        let digest = self.read_digest()?;
        Ok(ProjectedAnswer {
            value: rows,
            anchor: self.cut().clone(),
            projection_digest: digest,
            backend: self.backend_kind,
            evidence_class: OutputClass::Exact,
        })
    }

    /// Checked Rust `i128` aggregation over `CELL-MEAS` quantities (never SQL `SUM`/`AVG`).
    pub fn aggregate_meas_quantities(
        &self,
        query: &MeasVintageQuery,
    ) -> Result<ProjectedAnswer<ExactAggregate>, ProjectionError> {
        self.check_read_gates(query.required_cut.as_ref(), query.allow_older_cut)?;
        let agg = match &self.engine {
            #[cfg(feature = "fsqlite")]
            EngineImpl::Fsqlite(e) => e.aggregate_meas_quantities(query)?,
            EngineImpl::Segments(e) => e.aggregate_meas_quantities(query)?,
        };
        let digest = self.read_digest()?;
        Ok(ProjectedAnswer {
            value: agg,
            anchor: self.cut().clone(),
            projection_digest: digest,
            backend: self.backend_kind,
            evidence_class: OutputClass::Exact,
        })
    }

    /// Query `CELL-MEAS` period-close claims pinned to the active whole cut (`BD-110`).
    pub fn query_period_closes(
        &self,
        period: Option<&str>,
        required_cut: Option<&ProjectionCut>,
        allow_older_cut: bool,
    ) -> Result<ProjectedAnswer<Vec<PeriodCloseRow>>, ProjectionError> {
        self.check_read_gates(required_cut, allow_older_cut)?;
        let rows = match &self.engine {
            #[cfg(feature = "fsqlite")]
            EngineImpl::Fsqlite(e) => e.query_period_closes(period)?,
            EngineImpl::Segments(e) => e.query_period_closes(period),
        };
        let digest = self.read_digest()?;
        Ok(ProjectedAnswer {
            value: rows,
            anchor: self.cut().clone(),
            projection_digest: digest,
            backend: self.backend_kind,
            evidence_class: OutputClass::Exact,
        })
    }

    /// Query `CELL-EP` leaderboard ordered strictly by 16-byte `OrderedDecimalKey` (`BD-110`).
    pub fn query_episode_leaderboard(
        &self,
        query: &EpisodeLeaderboardQuery,
    ) -> Result<ProjectedAnswer<Vec<EpisodeLeaderboardRow>>, ProjectionError> {
        self.check_read_gates(query.required_cut.as_ref(), query.allow_older_cut)?;
        let rows = match &self.engine {
            #[cfg(feature = "fsqlite")]
            EngineImpl::Fsqlite(e) => e.query_episode_leaderboard(query)?,
            EngineImpl::Segments(e) => e.query_episode_leaderboard(query)?,
        };
        let digest = self.read_digest()?;
        Ok(ProjectedAnswer {
            value: rows,
            anchor: self.cut().clone(),
            projection_digest: digest,
            backend: self.backend_kind,
            evidence_class: OutputClass::Exact,
        })
    }

    /// Checked Rust `i128` aggregation over `CELL-EP` leaderboard scores.
    pub fn aggregate_episode_scores(
        &self,
        query: &EpisodeLeaderboardQuery,
    ) -> Result<ProjectedAnswer<ExactAggregate>, ProjectionError> {
        self.check_read_gates(query.required_cut.as_ref(), query.allow_older_cut)?;
        let agg = match &self.engine {
            #[cfg(feature = "fsqlite")]
            EngineImpl::Fsqlite(e) => e.aggregate_episode_scores(query)?,
            EngineImpl::Segments(e) => e.aggregate_episode_scores(query)?,
        };
        let digest = self.read_digest()?;
        Ok(ProjectedAnswer {
            value: agg,
            anchor: self.cut().clone(),
            projection_digest: digest,
            backend: self.backend_kind,
            evidence_class: OutputClass::Exact,
        })
    }

    /// Export a canonically ordered, CRC32C + BLAKE3 framed `FMT-PROJ-1` disposable checkpoint
    /// usable by both `fsqlite` and `segments-only` backends (`BD-955`).
    pub fn export_verified_snapshot(&self) -> Result<Vec<u8>, ProjectionError> {
        self.check_read_gates(None, true)?;
        let (frame, _digest) = match &self.engine {
            #[cfg(feature = "fsqlite")]
            EngineImpl::Fsqlite(e) => e.export_verified_snapshot()?,
            EngineImpl::Segments(e) => e.export_verified_snapshot(),
        };
        Ok(frame)
    }

    /// Atomically publish a verified `FMT-PROJ-1` checkpoint to `dir/filename` via `fpline-runtime`.
    pub fn persist_warm_checkpoint(
        &self,
        dir: &Path,
        filename: &str,
    ) -> Result<[u8; 32], ProjectionError> {
        self.check_read_gates(None, true)?;
        let (frame, digest) = match &self.engine {
            #[cfg(feature = "fsqlite")]
            EngineImpl::Fsqlite(e) => e.export_verified_snapshot()?,
            EngineImpl::Segments(e) => e.export_verified_snapshot(),
        };
        persist_snapshot_bytes(dir, filename, &frame)?;
        Ok(digest)
    }

    /// Verify `FMT-PROJ-1` bytes against authoritative `expected_hwms` and active scale; on exact
    /// match bulk-load into the active backend, seal to `target_cut` (whose context heads must
    /// equal `expected_hwms`), and return `Ok(Ok(new_digest))`. On ANY corruption, scale drift,
    /// HWM mismatch, or digest disagreement, leave the store untouched and return `Ok(Err(reason))`.
    pub fn try_warm_load_for_cut(
        &mut self,
        bytes: &[u8],
        expected_hwms: &BTreeMap<String, (u64, [u8; 32])>,
        target_cut: ProjectionCut,
    ) -> Result<Result<[u8; 32], SnapshotRejectReason>, ProjectionError> {
        if target_cut.anchor_id.is_empty() || target_cut.anchor_digest == [0u8; 32] {
            return Ok(Err(SnapshotRejectReason::CutMismatch(
                "target cut must carry a non-empty anchor_id and non-zero anchor_digest".into(),
            )));
        }
        let decoded = match decode_verified_snapshot(bytes, self.amount_scale(), expected_hwms) {
            Ok(d) => d,
            Err(reason) => return Ok(Err(reason)),
        };
        for (ctx, &expected_seq) in &target_cut.context_heads {
            let have_seq = decoded.hwm.get(ctx).map_or(0, |(s, _)| *s);
            if have_seq != expected_seq {
                return Ok(Err(SnapshotRejectReason::CutMismatch(format!(
                    "target cut context '{ctx}' seq {expected_seq} != checkpoint hwm {have_seq}"
                ))));
            }
        }
        for (ctx, &(have_seq, _)) in &decoded.hwm {
            let expected_seq = target_cut.context_heads.get(ctx).copied().unwrap_or(0);
            if have_seq != expected_seq {
                return Ok(Err(SnapshotRejectReason::CutMismatch(format!(
                    "checkpoint hwm context '{ctx}' seq {have_seq} != target cut seq {expected_seq}"
                ))));
            }
        }
        let expected_snapshot_digest = decoded.canonical_digest;
        let (mut candidate, restored_digest) = self.restore_into_candidate(decoded)?;
        if restored_digest != expected_snapshot_digest {
            return Ok(Err(SnapshotRejectReason::DigestMismatch {
                stored: expected_snapshot_digest,
                recomputed: restored_digest,
            }));
        }
        match &mut candidate {
            #[cfg(feature = "fsqlite")]
            EngineImpl::Fsqlite(e) => e.seal_cut(target_cut)?,
            EngineImpl::Segments(e) => e.seal_cut(target_cut)?,
        }
        let sealed_digest = match &candidate {
            #[cfg(feature = "fsqlite")]
            EngineImpl::Fsqlite(e) => e.canonical_digest()?,
            EngineImpl::Segments(e) => e.canonical_digest(),
        };
        self.engine = candidate;
        self.rebuilding = None;
        self.last_verified_digest = Some(sealed_digest);
        Ok(Ok(sealed_digest))
    }

    /// Verify `FMT-PROJ-1` bytes against authoritative `expected_hwms` and active scale; on exact
    /// match bulk-load into the active backend and return `Ok(true)`. On ANY corruption, scale
    /// drift, HWM mismatch, or digest disagreement, leave the store untouched and return `Ok(false)`.
    pub fn load_verified_snapshot(
        &mut self,
        bytes: &[u8],
        expected_hwms: &BTreeMap<String, (u64, [u8; 32])>,
    ) -> Result<bool, ProjectionError> {
        Ok(self
            .try_load_verified_snapshot_detailed(bytes, expected_hwms, None)?
            .is_ok())
    }

    fn try_load_verified_snapshot_detailed(
        &mut self,
        bytes: &[u8],
        expected_hwms: &BTreeMap<String, (u64, [u8; 32])>,
        expected_cut: Option<&ProjectionCut>,
    ) -> Result<Result<[u8; 32], SnapshotRejectReason>, ProjectionError> {
        let decoded = match decode_verified_snapshot(bytes, self.amount_scale(), expected_hwms) {
            Ok(d) => d,
            Err(reason) => return Ok(Err(reason)),
        };
        if let Some(target_cut) = expected_cut
            && &decoded.cut != target_cut
        {
            return Ok(Err(SnapshotRejectReason::CutMismatch(format!(
                "checkpoint cut '{}' does not match target cut '{}'",
                decoded.cut.anchor_id, target_cut.anchor_id
            ))));
        }
        let expected_digest = decoded.canonical_digest;
        let (candidate, post_digest) = self.restore_into_candidate(decoded)?;
        if post_digest != expected_digest {
            return Ok(Err(SnapshotRejectReason::DigestMismatch {
                stored: expected_digest,
                recomputed: post_digest,
            }));
        }
        self.engine = candidate;
        self.rebuilding = None;
        self.last_verified_digest = Some(post_digest);
        Ok(Ok(post_digest))
    }

    /// Attempt to warm-load `checkpoint_path` verified against `expected_hwms` and `target_cut`.
    /// On ANY missing file, read error, bit-flip, truncation, scale mismatch, cut mismatch, or
    /// HWM mismatch, deterministically rebuild from `batches` and return `RebuiltFromLog { reason }`.
    pub fn restore_or_rebuild_from_log(
        &mut self,
        checkpoint_path: &Path,
        expected_hwms: &BTreeMap<String, (u64, [u8; 32])>,
        batches: &[ProjectionBatch],
        target_cut: ProjectionCut,
    ) -> Result<WarmStartReceipt, ProjectionError> {
        let reject_reason = match fpline_runtime::storage::OsDurableFs::new()
            .read_bytes_bounded_opt(checkpoint_path, crate::snapshot::MAX_CHECKPOINT_BYTES)
        {
            Ok(None) => SnapshotRejectReason::Missing,
            Err(e) => SnapshotRejectReason::IoError(e.to_string()),
            Ok(Some(bytes)) => match self.try_load_verified_snapshot_detailed(
                &bytes,
                expected_hwms,
                Some(&target_cut),
            )? {
                Ok(digest) => {
                    return Ok(WarmStartReceipt {
                        disposition: WarmStartDisposition::WarmSnapshot,
                        backend: self.backend_kind,
                        batches_replayed: 0,
                        anchor: target_cut,
                        projection_digest: digest,
                    });
                }
                Err(reason) => reason,
            },
        };

        let rebuilt = self.rebuild_candidate(batches, target_cut, Some(expected_hwms))?;
        Ok(WarmStartReceipt {
            disposition: WarmStartDisposition::RebuiltFromLog {
                reason: reject_reason,
            },
            backend: rebuilt.backend,
            batches_replayed: rebuilt.batches_replayed,
            anchor: rebuilt.anchor,
            projection_digest: rebuilt.projection_digest,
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
