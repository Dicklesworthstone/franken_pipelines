//! Single-writer Trench authority log, cross-context combiner, non-mutating F2 verifier,
//! and reviewed immutable repair (BD-023, §39.3, §39.11, A-05, A-06, OPEN-SUB-13).

use crate::batch::{
    ContextId, DeltaRecord, HeadWitness, LedgerBatch, MmrAccumulator, SEG_VERSION_POLICY,
    SegmentFooter, encode_segment,
};
use crate::law::{AllocationConservationLaw, CellEpBoundaryLaw, CommitLaw, LawRefusal};
use fpline_core::determinism::{ClassifiedOutput, OutputClass};
use fpline_core::hash::{self, Digest};
use fpline_formats::{CodecError, frame};
use fpline_formats::json::{self, Value as JsonValue};
use fpline_formats::trench_m1::MeasVintageDelta;
use fpline_runtime::budget::RuntimeRefusal;
use fpline_runtime::storage::{
    BackendManifest, DurabilityClass, DurableFs, HeldLock, IntegrityCheck, OsDurableFs, PersistFault,
    publish_durable_with_fs,
};
use fpline_time::TimeEvidence;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

mod combiner;

/// Committed head pointer for one context.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct ContextHead {
    pub seq: u64,
    pub digest: Digest,
}

impl ContextHead {
    pub const GENESIS: Self = Self {
        seq: 0,
        digest: Digest::from_bytes([0u8; 32]),
    };
}

impl ClassifiedOutput for ContextHead {
    const OUTPUT_CLASS: OutputClass = OutputClass::BitwisePortable;
}

/// Receipt proving a batch committed durably under a pinned `BackendManifest`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CommitReceipt {
    pub batch_id: String,
    pub context: ContextId,
    pub seq: u64,
    pub digest: Digest,
    pub mmr_bag_digest: Digest,
    pub backend_manifest_digest: Digest,
    pub segment_file: String,
}

impl ClassifiedOutput for CommitReceipt {
    const OUTPUT_CLASS: OutputClass = OutputClass::BitwisePortable;
}

/// §39.11 F2 damage diagnosis produced without mutating any source segment bytes.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum F2Disposition {
    /// Segment chain, CRC32C, and MMR footer are completely intact.
    Healthy {
        context: ContextId,
        last_seq: u64,
        head_digest: Digest,
        mmr_peaks: Vec<Digest>,
        source_digest: Digest,
    },
    /// (a) Partial final record strictly beyond every acknowledged/published boundary.
    /// May be quarantined while preserving the original bytes.
    QuarantinedTornTail {
        context: ContextId,
        verified_prefix_seq: u64,
        verified_head_digest: Digest,
        torn_offset: usize,
        source_digest: Digest,
    },
    /// (b) Possibly committed or staged cross-context damage. Publication stops;
    /// requires reviewed `repair_prepare` + `repair_run`.
    StoppedPossiblyCommitted {
        context: ContextId,
        verified_prefix_seq: u64,
        verified_head_digest: Digest,
        damaged_seq: u64,
        source_digest: Digest,
        reason: String,
    },
    /// (c) Confirmed corrupt committed range with no recoverable evidence.
    /// Recorded loss; dependent claims withheld.
    RecordedLoss {
        context: ContextId,
        damaged_seq: u64,
        acked_boundary_seq: u64,
        source_digest: Digest,
        reason: String,
    },
}

impl ClassifiedOutput for F2Disposition {
    const OUTPUT_CLASS: OutputClass = OutputClass::BitwisePortable;
}

/// Immutable repair plan created by `repair_prepare` on an F2(b) context.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RepairPlan {
    pub plan_digest: Digest,
    pub context: ContextId,
    pub source_segment_digest: Digest,
    pub verified_prefix_seq: u64,
    pub verified_head_digest: Digest,
    pub expected_heads: BTreeMap<ContextId, ContextHead>,
    pub affected_anchors: Vec<String>,
}

impl RepairPlan {
    pub fn canonical_bytes(&self) -> Vec<u8> {
        let mut s = format!(
            "fpline.repair_plan/1\ncontext={}\nsource={}\nprefix_seq={}\nprefix_digest={}\n",
            self.context.as_str(),
            self.source_segment_digest.to_hex(),
            self.verified_prefix_seq,
            self.verified_head_digest.to_hex()
        );
        for (ctx, head) in &self.expected_heads {
            s.push_str(&format!(
                "head:{}={}:{}\n",
                ctx.as_str(),
                head.seq,
                head.digest.to_hex()
            ));
        }
        for anc in &self.affected_anchors {
            s.push_str(&format!("anchor:{anc}\n"));
        }
        s.into_bytes()
    }
}

impl ClassifiedOutput for RepairPlan {
    const OUTPUT_CLASS: OutputClass = OutputClass::BitwisePortable;
}

/// Result of an approved `repair_run`: new generation published with old bytes retained.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RepairReceipt {
    pub plan_digest: Digest,
    pub context: ContextId,
    pub retained_old_segment: PathBuf,
    pub retained_old_digest: Digest,
    pub new_generation: u64,
    pub new_segment_file: String,
    pub restored_head: ContextHead,
}

impl ClassifiedOutput for RepairReceipt {
    const OUTPUT_CLASS: OutputClass = OutputClass::BitwisePortable;
}

/// Typed ledger error carrying exact exit codes and refusal codes.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum LedgerError {
    /// 101 AllocationIncomplete (exit 3) or another registered commit-time law refusal.
    Law(LawRefusal),
    /// Stale optimistic witness (exit 6); no sequence number consumed.
    StaleWitness {
        context: ContextId,
        subject: String,
        expected_seq: u64,
        observed_seq: u64,
    },
    /// Duplicate writer attempted on context owned by another principal (INV-SUB-08).
    /// Caller's delta is redirected into `CELL-QUAR` as a correction request.
    DuplicateWriter {
        context: ContextId,
        owner: String,
        attempted: String,
        quarantined_seq: u64,
    },
    /// Missing required `TimeEvidence` before commit.
    MissingTimeEvidence,
    /// Another process or store handle already holds the exclusive single-writer store lock.
    StoreLocked { path: String },
    /// Persistence fault -> context degraded (542, exit 4) and in-flight batch 505 (exit 9).
    PersistenceFault {
        context: ContextId,
        degraded_refusal: Box<RuntimeRefusal>,
        indeterminate_refusal: Box<RuntimeRefusal>,
        cause: PersistFault,
    },
    /// Context is read-only degraded (542, exit 4).
    WriterDegraded(RuntimeRefusal),
    /// 561 `StaleAnchor` (exit 6): current heads moved since `repair_prepare`.
    StaleRepairHeads {
        code: u16,
        exit_code: u8,
        context: ContextId,
        expected: ContextHead,
        observed: ContextHead,
    },
    /// Repair plan digest mismatch or missing plan.
    InvalidRepairPlan { detail: String },
    /// A transaction id was reused with different submitted inputs (exit 6).
    CombinerConflict { transaction_id: String },
    /// Committed cross-context evidence is missing, corrupt, or inconsistent.
    /// No recovered store is published from an incomplete transaction (exit 4).
    CombinerIntegrity { detail: String },
    Codec(CodecError),
    Io { detail: String },
}

impl LedgerError {
    pub const fn exit_code(&self) -> u8 {
        match self {
            Self::Law(l) => l.exit_code,
            Self::StaleWitness { .. } => 6,
            Self::DuplicateWriter { .. } => 7,
            Self::MissingTimeEvidence => 3,
            Self::PersistenceFault { .. } => 9,
            Self::WriterDegraded(_) | Self::StoreLocked { .. } => 4,
            Self::StaleRepairHeads { exit_code, .. } => *exit_code,
            Self::InvalidRepairPlan { .. } => 6,
            Self::CombinerConflict { .. } => 6,
            Self::CombinerIntegrity { .. } => 4,
            Self::Codec(_) | Self::Io { .. } => 8,
        }
    }
}

impl fmt::Display for LedgerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Law(l) => write!(f, "{l}"),
            Self::StaleWitness {
                context,
                subject,
                expected_seq,
                observed_seq,
            } => write!(
                f,
                "stale witness on {context}/{subject}: expected seq {expected_seq}, observed {observed_seq} (exit 6)"
            ),
            Self::DuplicateWriter {
                context,
                owner,
                attempted,
                quarantined_seq,
            } => write!(
                f,
                "writer `{attempted}` refused on {context} (owned by `{owner}`); correction queued in CELL-QUAR seq {quarantined_seq}"
            ),
            Self::MissingTimeEvidence => {
                f.write_str("batch refused before commit: missing TimeEvidence")
            }
            Self::StoreLocked { path } => write!(
                f,
                "ledger store `{path}` is already locked by an active writer process (FPLINE-REF-542)"
            ),
            Self::PersistenceFault {
                context,
                cause,
                ..
            } => write!(
                f,
                "persistence fault on {context} (542 WriterDegraded / 505 Indeterminate): {cause}"
            ),
            Self::WriterDegraded(r) => write!(f, "{r}"),
            Self::StaleRepairHeads {
                context,
                expected,
                observed,
                ..
            } => write!(
                f,
                "FPLINE-REF-561 (StaleAnchor, exit 6) on {context}: expected seq {}, observed seq {}",
                expected.seq, observed.seq
            ),
            Self::InvalidRepairPlan { detail } => write!(f, "invalid repair plan: {detail}"),
            Self::CombinerConflict { transaction_id } => write!(
                f,
                "cross-context transaction `{transaction_id}` was already submitted with different inputs (exit 6)"
            ),
            Self::CombinerIntegrity { detail } => write!(
                f,
                "cross-context recovery stopped; committed evidence is incomplete: {detail} (FPLINE-REF-542, exit 4)"
            ),
            Self::Codec(c) => write!(f, "ledger codec error: {c}"),
            Self::Io { detail } => write!(f, "ledger I/O error: {detail}"),
        }
    }
}

impl std::error::Error for LedgerError {}

type CrossContextEntry = (ContextId, String, String, Vec<DeltaRecord>, Vec<HeadWitness>);

#[derive(Clone, Copy, PartialEq, Eq)]
enum SegmentOrigin {
    Current,
    Legacy,
    Snapshot,
}

// Remember the actual encoding that was verified, including legacy v1 bytes.
// A reconstructed head alone cannot detect an added tail or a damaged footer.
#[derive(Clone, Copy)]
struct SegmentPin {
    len: usize,
    digest: Digest,
    origin: SegmentOrigin,
}

impl SegmentPin {
    fn matches(&self, fs: &impl DurableFs, path: &Path) -> bool {
        // A fault-injection filesystem may own only the new write. Read
        // existing disk evidence directly, including its no-follow checks.
        let bytes = match OsDurableFs::new().read_bytes_bounded_opt(path, self.len) {
            Ok(None) if fs.path_present(path) => fs.read_bytes_bounded(path, self.len).ok(),
            Ok(value) => value,
            Err(_) => None,
        };
        bytes.is_some_and(|b| b.len() == self.len && hash::hash(&b) == self.digest)
    }
}

#[derive(Default)]
struct SegmentContents {
    batches: Vec<LedgerBatch>,
    legacy: bool,
}

// A witness described the state at submission. A later update to that
// subject is fine, provided the observed batch itself is still reachable.
fn retains_witness(history: &[LedgerBatch], witness: &HeadWitness) -> bool {
    if witness.expected_seq == 0 {
        return witness.expected_digest == ContextHead::GENESIS.digest;
    }
    usize::try_from(witness.expected_seq - 1).ok()
        .and_then(|i| history.get(i))
        .is_some_and(|batch| {
            batch.context == witness.context && batch.seq == witness.expected_seq
                && (witness.subject == "*" || batch.deltas.iter().any(|d| d.subject == witness.subject))
                && batch.digest() == witness.expected_digest
        })
}

fn include_sources(contexts: &mut BTreeSet<ContextId>, batch: &LedgerBatch) {
    contexts.insert(batch.context);
    contexts.extend(batch.witnesses.iter().map(|w| w.context));
    contexts.extend(batch.deltas.iter().flat_map(|d| d.refs.iter().map(|r| r.context)));
}

struct WriterLock {
    _store_lock: HeldLock,
    #[cfg(unix)]
    pinned_root_id: (u64, u64),
    #[cfg(unix)]
    pinned_lock_id: (u64, u64),
}

/// Evidence extracted from the same verified histories used on writer restart.
/// No writable handle escapes a recovery scan.
#[derive(Default)]
pub(crate) struct RecoveryCut {
    pub batches: BTreeMap<ContextId, Vec<LedgerBatch>>,
    /// The latest ordinary file per context, before a committed snapshot
    /// can supersede it. Inventory must read these exact bytes.
    pub generations: BTreeMap<ContextId, (u64, Digest)>,
    /// Older generations travel as evidence but never enter writer replay.
    pub retired_lanes: BTreeSet<String>,
    pub retired_roots: BTreeSet<Digest>,
    pub snapshots: BTreeMap<(ContextId, u64), Digest>,
    pub decisions: BTreeMap<String, Digest>,
    pub checkpoint: Option<Digest>,
}

/// Single-writer Trench authority log across M0 contexts.
pub struct LedgerStore {
    root_dir: PathBuf,
    writer: Option<WriterLock>,
    backend_manifest: BackendManifest,
    owners: BTreeMap<ContextId, String>,
    batches: BTreeMap<ContextId, Vec<LedgerBatch>>,
    subject_heads: BTreeMap<(ContextId, String), ContextHead>,
    /// In-memory keyed vintage index for `CELL-MEAS`, rebuilt deterministically at open/repair (`BD-110`).
    /// Maps `(point_id, gas_day)` -> `{ vintage -> (batch_seq, claim_payload_digest) }`.
    meas_vintages: BTreeMap<(String, String), BTreeMap<u32, (u64, Digest)>>,
    degraded: BTreeMap<ContextId, RuntimeRefusal>,
    // Startup reads the highest ordinary generation even when a longer
    // transaction snapshot wins. Keep both pins until an ordinary rollover.
    generations: BTreeMap<ContextId, (u64, SegmentPin)>,
    snapshots: BTreeMap<ContextId, SegmentPin>,
    staged_combiner: BTreeMap<String, Vec<LedgerBatch>>,
    committed_combiner: BTreeMap<String, combiner::CommittedTransaction>,
    combiner_checkpoint: combiner::CommitCheckpoint,
    laws: Vec<Box<dyn CommitLaw>>,
}

fn norm_ledger_dir(path: &Path) -> Result<PathBuf, LedgerError> {
    if path.as_os_str().is_empty()
        || path
            .components()
            .any(|c| matches!(c, std::path::Component::ParentDir))
    {
        return Err(LedgerError::Io {
            detail: format!("refusing empty or parent-traversal ledger path `{}`", path.display()),
        });
    }
    Ok(path.components().collect())
}

fn ensure_ledger_child(path: &Path) -> Result<(), LedgerError> {
    // Never recursively recreate the root held by the writer lock.
    crate::recovery::ensure_directory_entry(path)
        .map_err(|e| LedgerError::Io { detail: e.to_string() })
}

// A successful flush can refer to a directory that has since been moved.
// Keep the original inode live until every dependent name is published.
struct PublicationDir<'a> {
    path: &'a Path,
    held: fs::File,
}

impl<'a> PublicationDir<'a> {
    fn pin(path: &'a Path) -> Result<Self, LedgerError> {
        let mut options = fs::OpenOptions::new();
        options.read(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.custom_flags(fpline_runtime::storage::unix_nofollow_nonblock_flags());
        }
        let held = options.open(path).map_err(|e| LedgerError::Io {
            detail: format!("pin ledger directory {}: {e}", path.display()),
        })?;
        let dir = Self { path, held };
        dir.check_name()?;
        Ok(dir)
    }

    fn check_name(&self) -> Result<(), LedgerError> {
        crate::recovery::check_directory_identity(self.path, &self.held, "ledger")
            .map_err(|e| LedgerError::Io { detail: e.to_string() })
    }

    fn confirm(&self, store: &LedgerStore) -> Result<(), PersistFault> {
        store.verify_pinned_root_dir().and_then(|()| self.check_name())
            .map_err(|e| PersistFault::InvalidPath { detail: e.to_string() })
    }
}

impl LedgerStore {
    fn flush_writer_directories(&self, fs: &mut impl DurableFs) -> Result<(), PersistFault> {
        let mode = fs.flush_mode();
        fs.flush_dir(&self.root_dir, mode)?;
        if let Some(parent) = self.root_dir.parent() {
            // Path::parent returns an empty path for a bare relative name.
            let parent = if parent.as_os_str().is_empty() { Path::new(".") } else { parent };
            fs.flush_dir(parent, mode)?;
        }
        Ok(())
    }

    pub fn open(root_dir: impl AsRef<Path>, filesystem_label: impl Into<String>) -> Result<Self, LedgerError> {
        let mut fs = OsDurableFs::new();
        let mode = fs.flush_mode();
        Self::open_with_recovery_sync(root_dir.as_ref(), filesystem_label, |dir| fs.flush_dir(dir, mode))
    }

    fn open_with_recovery_sync(
        root_dir: &Path, filesystem_label: impl Into<String>,
        mut sync: impl FnMut(&Path) -> Result<(), PersistFault>,
    ) -> Result<Self, LedgerError> {
        let root_dir = norm_ledger_dir(root_dir)?;
        crate::recovery::ensure_real_dir(&root_dir)
            .map_err(|e| LedgerError::Io { detail: e.to_string() })?;
        #[cfg(unix)]
        let pinned_root_id = {
            use std::os::unix::fs::MetadataExt;
            let rm = fs::symlink_metadata(&root_dir).map_err(|e| LedgerError::Io {
                detail: format!("failed stating ledger root `{}`: {e}", root_dir.display()),
            })?;
            if rm.file_type().is_symlink() || !rm.file_type().is_dir() {
                return Err(LedgerError::Io {
                    detail: format!("refusing symlink or non-directory `{}`", root_dir.display()),
                });
            }
            (rm.dev(), rm.ino())
        };
        let lock_path = root_dir.join(".ledger.lock");
        if let Ok(m) = fs::symlink_metadata(&lock_path)
            && (m.file_type().is_symlink() || !m.file_type().is_file())
        {
            return Err(LedgerError::Io {
                detail: format!("refusing symlink or non-regular ledger lock `{}`", lock_path.display()),
            });
        }
        let mut lock_opts = fs::OpenOptions::new();
        lock_opts.create(true).read(true).write(true).truncate(false);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            lock_opts.custom_flags(fpline_runtime::storage::unix_nofollow_nonblock_flags());
        }
        let lock_file = lock_opts
            .open(&lock_path)
            .map_err(|e| LedgerError::Io {
                detail: format!("failed opening ledger lock `{}`: {e}", lock_path.display()),
            })?;
        let fm = lock_file.metadata().map_err(|e| LedgerError::Io {
            detail: format!("failed fstat on ledger lock `{}`: {e}", lock_path.display()),
        })?;
        if !fm.file_type().is_file() {
            return Err(LedgerError::Io {
                detail: format!("refusing non-regular ledger lock `{}`", lock_path.display()),
            });
        }
        let lock_file = HeldLock::exclusive(lock_file).map_err(|_| LedgerError::StoreLocked {
            path: root_dir.display().to_string(),
        })?;
        #[cfg(unix)]
        let pinned_lock_id = {
            use std::os::unix::fs::MetadataExt;
            let rm_post = fs::symlink_metadata(&root_dir).map_err(|e| LedgerError::Io {
                detail: format!("post-lock stat ledger root `{}`: {e}", root_dir.display()),
            })?;
            if rm_post.file_type().is_symlink()
                || !rm_post.file_type().is_dir()
                || (rm_post.dev(), rm_post.ino()) != pinned_root_id
            {
                return Err(LedgerError::Io {
                    detail: format!("ledger root replaced during open `{}`", root_dir.display()),
                });
            }
            let sm = fs::symlink_metadata(&lock_path).map_err(|e| LedgerError::Io {
                detail: format!("post-lock stat `{}`: {e}", lock_path.display()),
            })?;
            if sm.file_type().is_symlink()
                || !sm.file_type().is_file()
                || (sm.dev(), sm.ino()) != (fm.dev(), fm.ino())
            {
                return Err(LedgerError::Io {
                    detail: format!("ledger lock replaced during open `{}`", lock_path.display()),
                });
            }
            (fm.dev(), fm.ino())
        };
        let writer = WriterLock {
            _store_lock: lock_file,
            #[cfg(unix)]
            pinned_root_id,
            #[cfg(unix)]
            pinned_lock_id,
        };
        let store = Self::load(root_dir, BackendManifest::current(filesystem_label), Some(writer), None)?;
        store.verify_pinned_root_dir()?;
        // A process can restart after rename but before the directory sync.
        // Replay verified the surviving bytes independently. Confirm their
        // names before a 505 lookup or a new dependent write can use them.
        // Keep this out of read-only recovery and never create a checkpoint
        // here. Reconciliation by transaction ID still owns that decision.
        let mut confirm = |dir: &Path| sync(dir).map_err(|cause| LedgerError::Io {
            detail: format!("sync recovered ledger directory `{}`: {cause}", dir.display()),
        });
        let mut dirs: Vec<_> = store.generations.keys().map(|&ctx| store.context_dir(ctx)).collect();
        if !store.committed_combiner.is_empty() {
            dirs.push(store.combiner_dir());
        }
        // A context synced first can move while the journal or root syncs.
        let pins = dirs.iter().map(|dir| PublicationDir::pin(dir)).collect::<Result<Vec<_>, _>>()?;
        for pin in &pins {
            confirm(pin.path)?;
        }
        if !pins.is_empty() {
            confirm(&store.root_dir)?;
        }
        for pin in pins {
            pin.check_name()?;
        }
        store.verify_pinned_root_dir()?;
        Ok(store)
    }

    fn load(
        root_dir: PathBuf, backend_manifest: BackendManifest, writer: Option<WriterLock>,
        recovery: Option<&mut RecoveryCut>,
    ) -> Result<Self, LedgerError> {
        let mut store = Self {
            root_dir,
            writer,
            backend_manifest,
            owners: BTreeMap::new(),
            batches: BTreeMap::new(),
            subject_heads: BTreeMap::new(),
            meas_vintages: BTreeMap::new(),
            degraded: BTreeMap::new(),
            generations: BTreeMap::new(),
            staged_combiner: BTreeMap::new(),
            committed_combiner: BTreeMap::new(),
            combiner_checkpoint: combiner::CommitCheckpoint::default(),
            snapshots: BTreeMap::new(),
            laws: vec![
                Box::new(AllocationConservationLaw),
                Box::new(CellEpBoundaryLaw),
            ],
        };
        store.load_existing_segments()?;
        if let Some(cut) = recovery {
            for (&ctx, &(generation, pin)) in &store.generations {
                cut.generations.insert(ctx, (generation, pin.digest));
            }
        }
        store.load_committed_transactions()?;
        // The provider may be installed by a different transaction, so only
        // check historical witnesses after every context has been recovered.
        for batch in store.batches.values().flatten() {
            for witness in &batch.witnesses {
                if !retains_witness(store.batches_for(witness.context), witness) {
                    return Err(LedgerError::WriterDegraded(RuntimeRefusal::writer_degraded(
                        batch.context.as_str(), batch.seq - 1,
                        format!("{} seq {} lost its witness to {} seq {}",
                            batch.context, batch.seq, witness.context, witness.expected_seq),
                    )));
                }
            }
        }
        Ok(store)
    }

    fn verify_pinned_root_dir(&self) -> Result<(), LedgerError> {
        let Some(writer) = &self.writer else {
            return Err(LedgerError::Io { detail: "read-only ledger inspection".into() });
        };
        let rm = fs::symlink_metadata(&self.root_dir).map_err(|e| LedgerError::Io {
            detail: format!("failed stating ledger root `{}`: {e}", self.root_dir.display()),
        })?;
        if rm.file_type().is_symlink() || !rm.file_type().is_dir() {
            return Err(LedgerError::Io {
                detail: format!("refusing symlink or non-directory `{}`", self.root_dir.display()),
            });
        }
        let lock_path = self.root_dir.join(".ledger.lock");
        let lm = fs::symlink_metadata(&lock_path).map_err(|e| LedgerError::Io {
            detail: format!("failed stating ledger lock `{}`: {e}", lock_path.display()),
        })?;
        if lm.file_type().is_symlink() || !lm.file_type().is_file() {
            return Err(LedgerError::Io {
                detail: format!("refusing symlink or non-regular ledger lock `{}`", lock_path.display()),
            });
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            if (rm.dev(), rm.ino()) != writer.pinned_root_id {
                return Err(LedgerError::Io {
                    detail: format!("ledger root identity changed since open `{}`", self.root_dir.display()),
                });
            }
            if (lm.dev(), lm.ino()) != writer.pinned_lock_id {
                return Err(LedgerError::Io {
                    detail: format!("ledger lock identity changed since open `{}`", lock_path.display()),
                });
            }
        }
        Ok(())
    }

    pub fn add_commit_law(&mut self, law: Box<dyn CommitLaw>) {
        self.laws.push(law);
    }

    pub fn backend_manifest(&self) -> &BackendManifest {
        &self.backend_manifest
    }

    pub fn backend_manifest_digest(&self) -> Digest {
        self.backend_manifest.digest()
    }

    /// Device observed at writer open, only while the ledger and lock still
    /// name the pinned objects. Never attest a replacement directory.
    #[cfg(unix)]
    pub fn verified_backend_device(&self) -> Result<u64, LedgerError> {
        self.verify_pinned_root_dir()?;
        self.writer.as_ref().map(|w| w.pinned_root_id.0).ok_or_else(|| {
            LedgerError::Io { detail: "read-only ledger inspection".into() }
        })
    }

    pub fn register_writer(&mut self, context: ContextId, principal: impl Into<String>) {
        self.owners.entry(context).or_insert_with(|| principal.into());
    }

    pub fn writer_owner(&self, context: ContextId) -> Option<&str> {
        self.owners.get(&context).map(String::as_str)
    }

    pub fn context_dir(&self, context: ContextId) -> PathBuf {
        self.root_dir.join(context.as_str())
    }

    fn generation(&self, context: ContextId) -> Option<u64> {
        self.generations.get(&context).map(|(number, _)| *number)
    }

    fn active_snapshot(&self, context: ContextId) -> Option<Digest> {
        self.snapshots.get(&context).map(|pin| pin.digest)
    }

    pub fn active_segment_name(&self, context: ContextId) -> String {
        if let Some(digest) = self.active_snapshot(context) {
            return combiner::snapshot_name(digest);
        }
        let generation = self.generation(context).unwrap_or(1);
        format!("gen-{generation:06}.seg")
    }

    pub fn active_segment_path(&self, context: ContextId) -> PathBuf {
        if self.active_snapshot(context).is_some() {
            return self.combiner_dir().join(self.active_segment_name(context));
        }
        self.context_dir(context).join(self.active_segment_name(context))
    }

    pub fn head(&self, context: ContextId) -> ContextHead {
        self.batches
            .get(&context)
            .and_then(|v| v.last())
            .map_or(ContextHead::GENESIS, |b| ContextHead {
                seq: b.seq,
                digest: b.digest(),
            })
    }

    pub fn all_heads(&self) -> BTreeMap<ContextId, ContextHead> {
        let mut out = BTreeMap::new();
        for ctx in ContextId::M0_CONTEXTS {
            out.insert(ctx, self.head(ctx));
        }
        for (&ctx, v) in &self.batches {
            if !v.is_empty() {
                out.insert(ctx, self.head(ctx));
            }
        }
        out
    }

    pub fn batches_for(&self, context: ContextId) -> &[LedgerBatch] {
        self.batches.get(&context).map_or(&[], Vec::as_slice)
    }

    /// Resolve a 505 lookup against the verified cut, including the original
    /// transaction id used for a combined write. Callers must apply visibility
    /// rules and handle ambiguous ids before reporting a committed result.
    /// A missing match alone does not establish that retrying is safe.
    pub fn verified_batch_matches<'a>(
        &'a self, context: ContextId, id: &'a str,
    ) -> Result<impl Iterator<Item = &'a LedgerBatch>, LedgerError> {
        self.verify_pinned_root_dir()?;
        if let Some((_, refusal)) = self.inspect_sources(
            &OsDurableFs::new(), BTreeSet::from([context]), false,
        )? {
            return Err(LedgerError::WriterDegraded(refusal));
        }
        Ok(self.batches_for(context).iter().filter(move |batch| {
            batch.batch_id == id || batch.combiner_tx_id.as_deref() == Some(id)
        }))
    }

    /// Before publishing a new cut, require every previously served head to
    /// survive recovery. A newer head is fine if it extends that exact chain.
    /// The only exception is a reviewed retirement that switched generations
    /// before the service could publish its replacement anchor.
    pub fn verify_published_cut(&self, anchor: &crate::anchor::Anchor) -> Result<(), LedgerError> {
        for (&ctx, &published) in &anchor.contexts {
            if published == ContextHead::GENESIS {
                continue;
            }
            if published.seq.checked_sub(1)
                .and_then(|index| usize::try_from(index).ok())
                .and_then(|index| self.batches_for(ctx).get(index))
                .is_some_and(|batch| batch.digest() == published.digest)
            {
                continue;
            }
            let current = self.head(ctx);
            if current.seq < published.seq && self.is_degraded(ctx).is_none()
                && self.active_snapshot(ctx).is_none()
                && let Some(generation) = self.generation(ctx).filter(|&n| n > 1)
            {
                let expected = retirement_digest(ctx, generation, &anchor.anchor_id, published, current);
                let path = self.context_dir(ctx).join(format!("gen-{generation:06}.retirement"));
                if OsDurableFs::new().read_bytes_bounded(&path, 32)
                    .is_ok_and(|bytes| bytes == expected.as_bytes())
                {
                    continue;
                }
            }
            // One mismatched head alone cannot prove any shared prefix.
            return Err(LedgerError::WriterDegraded(RuntimeRefusal::writer_degraded(
                ctx.as_str(), 0,
                format!("recovered {ctx} does not retain {} seq {} from published anchor {}",
                    published.digest, published.seq, anchor.anchor_id),
            )));
        }
        Ok(())
    }

    pub fn is_degraded(&self, context: ContextId) -> Option<&RuntimeRefusal> {
        self.degraded.get(&context)
    }

    /// Look up committed `(batch_seq, payload_digest)` for one `CELL-MEAS` `(point_id, gas_day, vintage)`.
    #[must_use]
    pub fn meas_vintage(&self, point_id: &str, gas_day: &str, vintage: u32) -> Option<(u64, Digest)> {
        self.meas_vintages
            .get(&(point_id.to_owned(), gas_day.to_owned()))
            .and_then(|vmap| vmap.get(&vintage).copied())
    }

    /// Return the latest committed `(vintage, batch_seq, payload_digest)` for `(point_id, gas_day)`.
    #[must_use]
    pub fn meas_latest_vintage(&self, point_id: &str, gas_day: &str) -> Option<(u32, u64, Digest)> {
        self.meas_vintages
            .get(&(point_id.to_owned(), gas_day.to_owned()))
            .and_then(|vmap| vmap.last_key_value().map(|(&v, &(seq, dig))| (v, seq, dig)))
    }

    /// True iff `(point_id, gas_day, vintage)` exists in `CELL-MEAS` and has NOT been superseded by `v + 1`.
    #[must_use]
    pub fn meas_vintage_is_active(&self, point_id: &str, gas_day: &str, vintage: u32) -> bool {
        self.meas_latest_vintage(point_id, gas_day)
            .is_some_and(|(latest_v, _, _)| latest_v == vintage)
    }

    /// Look up the last committed `ContextHead` for a keyed `(context, subject)`.
    #[must_use]
    pub fn subject_head(&self, context: ContextId, subject: &str) -> ContextHead {
        self.subject_heads
            .get(&(context, subject.to_owned()))
            .copied()
            .unwrap_or(ContextHead::GENESIS)
    }

    /// Append a single-context batch using the real OS durable filesystem.
    #[allow(clippy::too_many_arguments)]
    pub fn append_batch(
        &mut self,
        context: ContextId,
        batch_id: impl Into<String>,
        producer: impl Into<String>,
        code_rev: impl Into<String>,
        stack_lock_digest: Digest,
        durability: DurabilityClass,
        deltas: Vec<DeltaRecord>,
        witnesses: Vec<HeadWitness>,
        record_time: Option<TimeEvidence>,
    ) -> Result<CommitReceipt, LedgerError> {
        let mut fs = OsDurableFs::new();
        self.append_batch_with_fs(
            &mut fs,
            context,
            batch_id,
            producer,
            code_rev,
            stack_lock_digest,
            durability,
            deltas,
            witnesses,
            record_time,
            None,
        )
    }

    /// Same writer lock, witness checks and publication protocol as `append_batch`,
    /// with explicit filesystem operations for persistence fault injection.
    #[allow(clippy::too_many_arguments)]
    pub fn append_batch_with_fs<F: DurableFs>(
        &mut self,
        fs: &mut F,
        context: ContextId,
        batch_id: impl Into<String>,
        producer: impl Into<String>,
        code_rev: impl Into<String>,
        stack_lock_digest: Digest,
        durability: DurabilityClass,
        deltas: Vec<DeltaRecord>,
        witnesses: Vec<HeadWitness>,
        record_time: Option<TimeEvidence>,
        combiner_tx_id: Option<String>,
    ) -> Result<CommitReceipt, LedgerError> {
        let batch_id = batch_id.into();
        let producer = producer.into();
        let code_rev = code_rev.into();

        // Only the combiner may publish a batch that participates in a transaction.
        // Bypassing its commit record would make a partial transaction authoritative.
        if combiner_tx_id.is_some() {
            return Err(LedgerError::InvalidRepairPlan {
                detail: "cross-context batches must use stage_cross_context and commit_staged_transaction"
                    .to_owned(),
            });
        }

        // 1. Refuse if degraded (542 WriterDegraded, exit 4).
        if let Some(refusal) = self.degraded.get(&context) {
            return Err(LedgerError::WriterDegraded(refusal.clone()));
        }

        // 2. Require explicit TimeEvidence before commit.
        let Some(record_time) = record_time else {
            return Err(LedgerError::MissingTimeEvidence);
        };

        // 2b. Verify pinned root/lock before mutating in-memory owner state or running quarantine writes.
        self.verify_pinned_root_dir()?;

        // 3. Enforce single-writer scope (INV-SUB-08). A second writer's delta goes to CELL-QUAR.
        let mut new_owner: Option<String> = None;
        if let Some(owner) = self.owners.get(&context).cloned() {
            if owner != producer && context != ContextId::CellQuar {
                let quar_receipt = self.append_quarantine_correction(
                    fs,
                    &batch_id,
                    &producer,
                    &code_rev,
                    stack_lock_digest,
                    context,
                    deltas,
                    record_time,
                )?;
                return Err(LedgerError::DuplicateWriter {
                    context,
                    owner,
                    attempted: producer,
                    quarantined_seq: quar_receipt.seq,
                });
            }
        } else {
            new_owner = Some(producer.clone());
        }

        // 4. Validate all optimistic witnesses BEFORE consuming any sequence number.
        self.validate_witnesses(&witnesses)?;

        // 4b. Enforce CELL-MEAS immutability (`108 EditNotSupersede`) and supersession chain
        // against the writer's in-memory keyed vintage index BEFORE consuming any seq (`BD-110`).
        if context == ContextId::CellMeas {
            self.validate_cell_meas_deltas(&deltas)?;
        }

        // 5. Construct candidate batch and run all commit-time laws (D-08).
        let current = self.head(context);
        let next_seq = current.seq.checked_add(1).ok_or_else(|| LedgerError::InvalidRepairPlan {
            detail: format!("sequence overflow appending context `{context}`"),
        })?;
        let mut sorted_deltas = deltas;
        sorted_deltas.sort();
        let mut sorted_witnesses = witnesses;
        sorted_witnesses.sort();

        let batch = LedgerBatch {
            batch_id: batch_id.clone(),
            context,
            cell: 0,
            epoch: 0,
            seq: next_seq,
            prev_hash: current.digest,
            durability,
            deltas: sorted_deltas,
            witnesses: sorted_witnesses,
            producer,
            code_rev,
            stack_lock_digest,
            record_time,
            combiner_tx_id,
        };
        for law in &self.laws {
            law.check(&batch).map_err(LedgerError::Law)?;
        }

        // 6. Encode updated FMT-SEG-1 segment and publish durably via BD-022 helper.
        let mut candidate_batches = self.batches.get(&context).cloned().unwrap_or_default();
        candidate_batches.push(batch.clone());
        let (seg_bytes, footer) = encode_segment(
            context,
            &candidate_batches,
            SEG_VERSION_POLICY.current(),
        )
        .map_err(LedgerError::Codec)?;

        let dir = self.context_dir(context);
        self.verify_pinned_root_dir()?;
        self.check_append_sources(fs, std::slice::from_ref(&batch))?;
        ensure_ledger_child(&dir)?;
        let publication_dir = PublicationDir::pin(&dir)?;
        self.verify_pinned_root_dir()?;
        // Re-encoding a legacy frame is a migration, even if its canonical
        // digest is unchanged. Keep the source just as we keep a snapshot.
        let active = self.snapshots.get(&context)
            .or_else(|| self.generations.get(&context).map(|(_, pin)| pin));
        let new_file = active.is_none_or(|pin| pin.origin != SegmentOrigin::Current);
        let mut generation = self.generation(context).unwrap_or(1);
        if active.is_some() && new_file {
            generation = generation.checked_add(1).ok_or_else(|| LedgerError::Io {
                detail: "ledger generation exhausted".to_owned(),
            })?;
        }
        let seg_name = format!("gen-{generation:06}.seg");
        let seg_digest = hash::hash(&seg_bytes);
        let publication = (|| {
            // An existing directory may have survived an earlier failed flush.
            // Re-confirm its name before acknowledging any referenced segment.
            self.flush_writer_directories(fs)?;
            publication_dir.confirm(self)?;
            if let Some(old) = active.filter(|pin| pin.origin == SegmentOrigin::Legacy) {
                // Journal the source before publishing the new generation.
                // An interrupted migration can resume only from the same
                // bytes. The .seg name alone selects the active generation.
                let intent = format!(
                    "fpline.migration/1\n{context}\n{generation}\n{}\n{}\n{}:{}\n",
                    SEG_VERSION_POLICY.current(), old.digest, current.seq, current.digest,
                );
                publish_durable_with_fs(
                    fs, &dir, &format!("gen-{generation:06}.migration"), intent.as_bytes(),
                    IntegrityCheck::Blake3(hash::hash(intent.as_bytes())), DurabilityClass::Durable, true,
                )?;
                publication_dir.confirm(self)?;
            }
            publish_durable_with_fs(
                fs,
                &dir,
                &seg_name,
                &seg_bytes,
                IntegrityCheck::Blake3(seg_digest),
                durability,
                new_file,
            )?;
            publication_dir.confirm(self)
        })();
        if let Err(fault) = publication {
            let degraded_refusal = RuntimeRefusal::writer_degraded(
                context.as_str(),
                current.seq,
                format!("segment durability failed: {fault}"),
            );
            let indeterminate_refusal = RuntimeRefusal::indeterminate(
                context.as_str(),
                &batch_id,
                format!("batch persistence outcome uncertain after fault: {fault}"),
            );
            self.degraded.insert(context, degraded_refusal.clone());
            return Err(LedgerError::PersistenceFault {
                context,
                degraded_refusal: Box::new(degraded_refusal),
                indeterminate_refusal: Box::new(indeterminate_refusal),
                cause: fault,
            });
        }

        // 7. Commit in-memory heads and first-writer ownership only AFTER durable publish succeeded.
        if let Some(owner) = new_owner {
            self.owners.insert(context, owner);
        }
        let digest = batch.digest();
        let new_head = ContextHead {
            seq: next_seq,
            digest,
        };
        for d in &batch.deltas {
            self.subject_heads
                .insert((context, d.subject.clone()), new_head);
            if context == ContextId::CellMeas {
                self.index_cell_meas_delta(d, new_head);
            }
        }
        self.batches.insert(context, candidate_batches);
        self.snapshots.remove(&context);
        self.generations.insert(context, (generation, SegmentPin {
            len: seg_bytes.len(), digest: seg_digest, origin: SegmentOrigin::Current,
        }));

        let mut mmr = MmrAccumulator::new();
        for b in self.batches_for(context) {
            mmr.push(b.digest());
        }
        debug_assert_eq!(mmr.peaks(), footer.mmr_peaks);

        Ok(CommitReceipt {
            batch_id,
            context,
            seq: next_seq,
            digest,
            mmr_bag_digest: mmr.bag_peaks(),
            backend_manifest_digest: self.backend_manifest_digest(),
            segment_file: seg_name,
        })
    }

    /// Appends rebuild whole segments from memory. Before replacing a file or
    /// committing a dependency, make sure its original bytes are still there.
    /// Failure precedes submission: no uncertain write and no consumed seq.
    fn check_append_sources(
        &mut self,
        fs: &impl DurableFs,
        batches: &[LedgerBatch],
    ) -> Result<(), LedgerError> {
        let mut contexts = BTreeSet::new();
        for batch in batches {
            include_sources(&mut contexts, batch);
        }
        self.check_active_sources(fs, contexts, batches.iter().any(|b| b.combiner_tx_id.is_some()))
    }

    fn check_active_sources(
        &mut self,
        fs: &impl DurableFs,
        contexts: BTreeSet<ContextId>,
        publishing_checkpoint: bool,
    ) -> Result<(), LedgerError> {
        if let Some((ctx, refusal)) = self.inspect_sources(fs, contexts, publishing_checkpoint)? {
            self.degraded.insert(ctx, refusal.clone());
            return Err(LedgerError::WriterDegraded(refusal));
        }
        Ok(())
    }

    // Read-only status lookups must use the same evidence checks as writers
    // without changing writer state or attempting a repair.
    fn inspect_sources(
        &self,
        fs: &impl DurableFs,
        mut contexts: BTreeSet<ContextId>,
        publishing_checkpoint: bool,
    ) -> Result<Option<(ContextId, RuntimeRefusal)>, LedgerError> {
        // Re-encoding a whole history also carries forward old dependencies.
        // Visit each context once, including cycles between transaction members.
        let mut visited = BTreeSet::new();
        while let Some(ctx) = contexts.difference(&visited).next().copied() {
            visited.insert(ctx);
            for batch in self.batches_for(ctx) {
                include_sources(&mut contexts, batch);
                if let Some(id) = &batch.combiner_tx_id {
                    self.include_transaction_members(&mut contexts, id)?;
                }
            }
        }
        self.check_commit_markers(&contexts, publishing_checkpoint)?;
        for ctx in contexts {
            if let Some(refusal) = self.degraded.get(&ctx) {
                return Err(LedgerError::WriterDegraded(refusal.clone()));
            }
            if let Some(refusal) = self.inspect_segment_pin(fs, ctx)? {
                return Ok(Some((ctx, refusal)));
            }
        }
        Ok(None)
    }

    fn inspect_segment_pin(
        &self, fs: &impl DurableFs, ctx: ContextId,
    ) -> Result<Option<RuntimeRefusal>, LedgerError> {
        if let Some(refusal) = self.generation_conflict(ctx)? {
            return Ok(Some(refusal));
        }
        if let Some(pin) = self.snapshots.get(&ctx)
            && !pin.matches(fs, &self.active_segment_path(ctx))
        {
            return Ok(Some(RuntimeRefusal::writer_degraded(
                ctx.as_str(), 0, format!("active {ctx} snapshot missing, unreadable or changed since verification"),
            )));
        }
        Ok(self.inspect_ordinary_pin(fs, ctx))
    }

    fn inspect_ordinary_pin(&self, fs: &impl DurableFs, ctx: ContextId) -> Option<RuntimeRefusal> {
        let (generation, pin) = self.generations.get(&ctx)?;
        let path = self.context_dir(ctx).join(format!("gen-{generation:06}.seg"));
        (!pin.matches(fs, &path)).then(|| RuntimeRefusal::writer_degraded(
            ctx.as_str(), 0, format!("active {ctx} segment missing, unreadable or changed since verification"),
        ))
    }

    // A higher generation wins on restart. Neither verifying nor appending
    // to the cached generation can establish the state that will be reopened.
    fn generation_conflict(&self, ctx: ContextId) -> Result<Option<RuntimeRefusal>, LedgerError> {
        let latest = Self::latest_generation(&self.context_dir(ctx))?;
        Ok((latest > self.generation(ctx).unwrap_or(0)).then(|| {
            RuntimeRefusal::writer_degraded(
                ctx.as_str(), 0, format!("unexpected {ctx} generation {latest} since open"),
            )
        }))
    }

    fn check_real_context_dir(dir: &Path, allow_missing: bool) -> Result<(), LedgerError> {
        match fs::symlink_metadata(dir) {
            Ok(m) if !m.file_type().is_symlink() && m.file_type().is_dir() => Ok(()),
            Ok(_) => Err(LedgerError::Io {
                detail: format!("refusing symlink or non-directory context `{}`", dir.display()),
            }),
            Err(e) if allow_missing && e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(LedgerError::Io {
                detail: format!("failed stating context dir `{}`: {e}", dir.display()),
            }),
        }
    }

    fn validate_affected_anchors(anchors: &[String]) -> Result<(), LedgerError> {
        for anc in anchors {
            if anc.contains('\n') || anc.contains('\r') || anc.contains('\0') {
                return Err(LedgerError::InvalidRepairPlan {
                    detail: "affected_anchors must not contain newline or NUL bytes".to_owned(),
                });
            }
        }
        Ok(())
    }
    /// Non-mutating §39.11 F2 verifier: inspects segment bytes on disk without EVER modifying
    /// them and classifies exact damage into Healthy / F2(a) / F2(b) / F2(c).
    pub fn log_verify_segment(
        &self,
        context: ContextId,
        acked_boundary_seq: u64,
        has_staged_cross_context: bool,
    ) -> Result<F2Disposition, LedgerError> {
        self.inspect_segment(context, acked_boundary_seq, has_staged_cross_context, false)
            .map(|(disposition, _)| disposition)
    }

    /// Diagnose the on-disk segment against the writer's committed cut. Return
    /// the same bytes for quarantine so a second read cannot change the source.
    pub fn inspect_active_segment(
        &self,
        context: ContextId,
    ) -> Result<(F2Disposition, Vec<u8>), LedgerError> {
        self.inspect_segment(context, self.head(context).seq, false, true)
    }

    fn inspect_segment(
        &self,
        context: ContextId,
        acked_boundary_seq: u64,
        has_staged_cross_context: bool,
        diagnose_missing: bool,
    ) -> Result<(F2Disposition, Vec<u8>), LedgerError> {
        self.verify_pinned_root_dir()?;
        if let Some(refusal) = self.generation_conflict(context)? {
            return Err(LedgerError::WriterDegraded(refusal));
        }
        self.check_commit_markers(&BTreeSet::from([context]), false)?;
        let seg_path = self.active_segment_path(context);
        if let Some(parent) = seg_path.parent() {
            Self::check_real_context_dir(parent, diagnose_missing)?;
        }
        if diagnose_missing
            && matches!(fs::symlink_metadata(&seg_path), Err(e) if e.kind() == std::io::ErrorKind::NotFound)
        {
            let source_digest = hash::hash(b"");
            let disposition = if acked_boundary_seq == 0 {
                F2Disposition::Healthy {
                    context, last_seq: 0, head_digest: ContextHead::GENESIS.digest,
                    mmr_peaks: Vec::new(), source_digest,
                }
            } else {
                F2Disposition::RecordedLoss {
                    context, damaged_seq: 1, acked_boundary_seq, source_digest,
                    reason: "missing committed segment file".into(),
                }
            };
            return Ok((disposition, Vec::new()));
        }
        let bytes = OsDurableFs::new().read_bytes(&seg_path).map_err(|e| LedgerError::Io {
            detail: format!("failed reading segment `{}`: {e}", seg_path.display()),
        })?;
        let cross_context = has_staged_cross_context
            || self.active_snapshot(context).is_some()
            || self.staged_combiner.values().flatten().any(|batch| batch.context == context);
        let disposition = verify_segment_against_history(
            context,
            &bytes,
            acked_boundary_seq,
            cross_context,
            self.batches_for(context),
            None,
        );
        if let F2Disposition::QuarantinedTornTail {
            verified_prefix_seq, verified_head_digest, source_digest, ..
        } = &disposition
        {
            // A separate context can still refer to a missing suffix even
            // when no local receipt survived. Never auto-quarantine it.
            let referenced = self.batches.values().flatten()
                .chain(self.staged_combiner.values().flatten())
                .any(|b| {
                    b.witnesses.iter().any(|w| w.context == context && w.expected_seq > *verified_prefix_seq)
                        || b.deltas.iter().flat_map(|d| &d.refs)
                            .any(|r| r.context == context && r.seq > *verified_prefix_seq)
                });
            if referenced {
                return Ok((F2Disposition::StoppedPossiblyCommitted {
                    context,
                    verified_prefix_seq: *verified_prefix_seq,
                    verified_head_digest: *verified_head_digest,
                    damaged_seq: *verified_prefix_seq + 1,
                    source_digest: *source_digest,
                    reason: "another batch references the damaged suffix".into(),
                }, bytes));
            }
        }
        Ok((disposition, bytes))
    }

    /// `fpline repair prepare`: freezes an immutable `RepairPlan` for an F2(b) context,
    /// Compute a canonical immutable `RepairPlan` without mutating context degraded state.
    pub fn compute_repair_plan(
        &self,
        context: ContextId,
        disposition: &F2Disposition,
        affected_anchors: Vec<String>,
    ) -> Result<RepairPlan, LedgerError> {
        let (source_digest, prefix_seq, prefix_digest) = match disposition {
            F2Disposition::StoppedPossiblyCommitted {
                context: c,
                verified_prefix_seq,
                verified_head_digest,
                source_digest,
                ..
            }
            | F2Disposition::QuarantinedTornTail {
                context: c,
                verified_prefix_seq,
                verified_head_digest,
                source_digest,
                ..
            } if *c == context => (*source_digest, *verified_prefix_seq, *verified_head_digest),
            _ => {
                return Err(LedgerError::InvalidRepairPlan {
                    detail: format!(
                        "repair_prepare requires StoppedPossiblyCommitted or QuarantinedTornTail for {context}"
                    ),
                });
            }
        };
        Self::validate_affected_anchors(&affected_anchors)?;
        let mut plan = RepairPlan {
            plan_digest: Digest::from_bytes([0u8; 32]),
            context,
            source_segment_digest: source_digest,
            verified_prefix_seq: prefix_seq,
            verified_head_digest: prefix_digest,
            expected_heads: self.all_heads(),
            affected_anchors,
        };
        plan.plan_digest = hash::hash(&plan.canonical_bytes());
        Ok(plan)
    }

    /// `fpline repair prepare`: freezes a deterministic immutable `RepairPlan` for `context`,
    /// capturing current heads across all contexts so `repair_run` refuses 561 if any head moves.
    pub fn repair_prepare(
        &mut self,
        context: ContextId,
        disposition: &F2Disposition,
        affected_anchors: Vec<String>,
    ) -> Result<RepairPlan, LedgerError> {
        let plan = self.compute_repair_plan(context, disposition, affected_anchors)?;
        // Publication stops in affected context while repair is pending.
        self.degraded.insert(
            context,
            RuntimeRefusal::writer_degraded(
                context.as_str(),
                plan.verified_prefix_seq,
                "publication stopped pending reviewed immutable repair",
            ),
        );
        Ok(plan)
    }

    /// `fpline repair run <digest>`: verifies heads have not moved (else refuses 561 `StaleAnchor`
    /// exit 6), preserves the damaged old generation byte-for-byte, and publishes a new clean
    /// generation from the verified prefix.
    pub fn repair_run(
        &mut self,
        plan: &RepairPlan,
        approved_digest: Digest,
    ) -> Result<RepairReceipt, LedgerError> {
        Self::validate_affected_anchors(&plan.affected_anchors)?;
        let canonical_digest = hash::hash(&plan.canonical_bytes());
        if plan.plan_digest != approved_digest || canonical_digest != approved_digest {
            return Err(LedgerError::InvalidRepairPlan {
                detail: format!(
                    "repair digest mismatch: plan {}, canonical {}, approved {}",
                    plan.plan_digest, canonical_digest, approved_digest
                ),
            });
        }
        self.verify_pinned_root_dir()?;

        // Check every recorded head AND any newly populated context (e.g. CellGate / CellAud
        // advancing from genesis 0 -> 1) still matches current heads -> else refuse 561 StaleAnchor.
        let current_heads = self.all_heads();
        let all_ctxs: BTreeSet<ContextId> = plan
            .expected_heads
            .keys()
            .chain(current_heads.keys())
            .copied()
            .collect();
        for ctx in all_ctxs {
            let expected = plan.expected_heads.get(&ctx).copied().unwrap_or(ContextHead::GENESIS);
            let observed = current_heads.get(&ctx).copied().unwrap_or(ContextHead::GENESIS);
            if observed != expected {
                return Err(LedgerError::StaleRepairHeads {
                    code: 561,
                    exit_code: 6,
                    context: ctx,
                    expected,
                    observed,
                });
            }
        }

        let ctx = plan.context;
        let allow_empty_missing =
            plan.verified_prefix_seq == 0 && plan.source_segment_digest == hash::hash(b"");
        let old_path = self.active_segment_path(ctx);
        if let Some(parent) = old_path.parent() {
            Self::check_real_context_dir(parent, allow_empty_missing)?;
        }
        let old_bytes = match fs::symlink_metadata(&old_path) {
            Ok(_) => OsDurableFs::new().read_bytes(&old_path).map_err(|e| LedgerError::Io {
                detail: format!("failed reading old segment `{}`: {e}", old_path.display()),
            })?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                if plan.verified_prefix_seq == 0 && plan.source_segment_digest == hash::hash(b"") {
                    Vec::new()
                } else {
                    return Err(LedgerError::Io {
                        detail: format!("missing old segment `{}` for non-empty repair", old_path.display()),
                    });
                }
            }
            Err(e) => {
                return Err(LedgerError::Io {
                    detail: format!("failed stating old segment `{}`: {e}", old_path.display()),
                });
            }
        };
        let old_digest = hash::hash(&old_bytes);
        if old_digest != plan.source_segment_digest {
            return Err(LedgerError::InvalidRepairPlan {
                detail: format!(
                    "source segment digest changed: expected {}, observed {}",
                    plan.source_segment_digest, old_digest
                ),
            });
        }

        // Extract and cryptographically verify the exact prefix chain without touching the old segment file.
        let verified_batches = decode_verified_prefix(ctx, &old_bytes, plan.verified_prefix_seq)?;
        let restored_head = verified_batches.last().map_or(ContextHead::GENESIS, |b| ContextHead {
            seq: b.seq,
            digest: b.digest(),
        });
        if verified_batches.len() as u64 != plan.verified_prefix_seq
            || restored_head.seq != plan.verified_prefix_seq
            || restored_head.digest != plan.verified_head_digest
        {
            return Err(LedgerError::InvalidRepairPlan {
                detail: format!(
                    "verified prefix mismatch on {ctx}: plan expects seq {} ({}), decoded {} batches ending at seq {} ({})",
                    plan.verified_prefix_seq,
                    plan.verified_head_digest,
                    verified_batches.len(),
                    restored_head.seq,
                    restored_head.digest
                ),
            });
        }
        // A matching source digest only proves the file is unchanged since
        // prepare. It does not prove those bytes were the writer's history.
        if let Some(index) = verified_batches.len().checked_sub(1)
            && self.batches_for(ctx).get(index).is_none_or(|b| b.digest() != restored_head.digest)
        {
            return Err(LedgerError::InvalidRepairPlan {
                detail: format!("repair prefix differs from the committed history for {ctx}"),
            });
        }
        self.check_combiner_repair_prefix(ctx, &verified_batches)?;
        self.check_retained_references(ctx, &verified_batches)?;
        // A rename can land before a failed directory sync leaves the writer
        // with stale heads. Any peer, even one empty at review, could now cite
        // the suffix. Check disk evidence independently of writer health so
        // unchanged damaged contexts can still be repaired one at a time.
        self.check_repair_decisions()?;
        let mut os_fs = OsDurableFs::new();
        for peer in ContextId::ALL_KNOWN {
            if peer != ctx && let Some(refusal) = self.inspect_segment_pin(&os_fs, peer)? {
                return Err(LedgerError::WriterDegraded(refusal));
            }
        }
        // A snapshot repair reviewed the snapshot alone. Its ordinary
        // generation is a separate replay candidate, just like a peer's.
        if self.snapshots.contains_key(&ctx)
            && let Some(refusal) = self.inspect_ordinary_pin(&os_fs, ctx)
        {
            return Err(LedgerError::WriterDegraded(refusal));
        }
        let current_generation = self.generation(ctx);
        let new_gen = current_generation
            .unwrap_or(1)
            .checked_add(1)
            .ok_or_else(|| LedgerError::Io {
                detail: format!("segment generation overflowed u64::MAX for {ctx}"),
            })?;
        let new_seg_name = format!("gen-{new_gen:06}.seg");
        let (new_bytes, _footer) =
            encode_segment(ctx, &verified_batches, SEG_VERSION_POLICY.current())
                .map_err(LedgerError::Codec)?;
        let new_digest = hash::hash(&new_bytes);
        self.verify_pinned_root_dir()?;
        let ctx_dir = self.context_dir(ctx);
        ensure_ledger_child(&ctx_dir)?;
        let publication_dir = PublicationDir::pin(&ctx_dir)?;
        let confirm = || publication_dir.confirm(self).map_err(|cause| LedgerError::Io {
            detail: format!("repair publication lost its directory or lock: {cause}"),
        });
        // A prior attempt may have published the exact reviewed generation
        // before a directory sync failed. Never bless different bytes with
        // the retirement record or write behind a newer generation.
        let latest = Self::latest_generation(&ctx_dir)?;
        if latest > current_generation.unwrap_or(0)
            && (latest != new_gen || !os_fs.read_bytes_bounded(&ctx_dir.join(&new_seg_name), new_bytes.len())
                .is_ok_and(|bytes| bytes == new_bytes))
        {
            return Err(LedgerError::InvalidRepairPlan {
                detail: format!("unexpected {ctx} generation {latest} before repair"),
            });
        }
        self.flush_writer_directories(&mut os_fs).map_err(|cause| LedgerError::Io {
            detail: format!("repair directory publication failed: {cause}"),
        })?;
        confirm()?;
        // This commitment has no effect until its exact generation becomes
        // active. Persist it first so a crash after publication cannot turn
        // an approved retirement into an unexplained rollback on reopen.
        let before = self.head(ctx);
        if restored_head.seq < before.seq
            && let Some(anchor) = plan.affected_anchors.iter()
                .filter_map(|id| crate::anchor::anchor_number(id).map(|n| (n, id)))
                .max_by_key(|(n, _)| *n).map(|(_, id)| id)
        {
            let digest = retirement_digest(ctx, new_gen, anchor, before, restored_head);
            let bytes = digest.as_bytes();
            publish_durable_with_fs(
                &mut os_fs, &ctx_dir, &format!("gen-{new_gen:06}.retirement"),
                bytes, IntegrityCheck::Blake3(hash::hash(bytes)), DurabilityClass::Durable, false,
            ).map_err(|cause| LedgerError::Io {
                detail: format!("repair retirement publication failed: {cause}"),
            })?;
            confirm()?;
        }
        publish_durable_with_fs(
            &mut os_fs,
            &ctx_dir,
            &new_seg_name,
            &new_bytes,
            IntegrityCheck::Blake3(new_digest),
            DurabilityClass::Durable,
            true,
        )
        .map_err(|cause| LedgerError::Io {
            detail: format!("repair publish failed: {cause}"),
        })?;
        confirm()?;

        self.snapshots.remove(&ctx);
        self.generations.insert(ctx, (new_gen, SegmentPin {
            len: new_bytes.len(), digest: new_digest, origin: SegmentOrigin::Current,
        }));
        self.batches.insert(ctx, verified_batches);
        self.degraded.remove(&ctx);
        self.rebuild_subject_heads();

        Ok(RepairReceipt {
            plan_digest: plan.plan_digest,
            context: ctx,
            retained_old_segment: old_path,
            retained_old_digest: old_digest,
            new_generation: new_gen,
            new_segment_file: new_seg_name,
            restored_head: self.head(ctx),
        })
    }

    /// A surviving batch can depend on an ordinary batch outside its
    /// transaction. Check before publishing a generation, not only at reopen.
    fn check_retained_references(
        &self,
        context: ContextId,
        prefix: &[LedgerBatch],
    ) -> Result<(), LedgerError> {
        for (&source, batches) in &self.batches {
            let retained = if source == context { prefix } else { batches.as_slice() };
            for batch in retained {
                for witness in &batch.witnesses {
                    if witness.context == context && !retains_witness(prefix, witness) {
                        return Err(LedgerError::InvalidRepairPlan {
                            detail: format!(
                                "repair would break witness from {source} seq {} to {context} seq {}",
                                batch.seq, witness.expected_seq,
                            ),
                        });
                    }
                }
                for target in batch.deltas.iter().flat_map(|delta| &delta.refs) {
                    if target.context != context {
                        continue;
                    }
                    let found = target.seq.checked_sub(1)
                        .and_then(|index| usize::try_from(index).ok())
                        .and_then(|index| prefix.get(index));
                    if !found.is_some_and(|b| b.digest() == target.digest) {
                        return Err(LedgerError::InvalidRepairPlan {
                            detail: format!(
                                "repair would break reference from {source} seq {} to {context} seq {}",
                                batch.seq, target.seq,
                            ),
                        });
                    }
                }
            }
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn append_quarantine_correction<F: DurableFs>(
        &mut self,
        fs: &mut F,
        batch_id: &str,
        attempted_producer: &str,
        code_rev: &str,
        stack_lock_digest: Digest,
        target_context: ContextId,
        deltas: Vec<DeltaRecord>,
        record_time: TimeEvidence,
    ) -> Result<CommitReceipt, LedgerError> {
        let quar_deltas: Vec<DeltaRecord> = deltas
            .into_iter()
            .map(|d| DeltaRecord {
                subject: format!("correction:{}:{}", target_context.as_str(), d.subject),
                kind: format!("quarantine.{}", d.kind),
                lane: d.lane,
                cas_root: d.cas_root,
                refs: d.refs,
                payload: d.payload,
            })
            .collect();
        self.append_batch_with_fs(
            fs,
            ContextId::CellQuar,
            format!("quar:{batch_id}"),
            attempted_producer,
            code_rev,
            stack_lock_digest,
            DurabilityClass::Durable,
            quar_deltas,
            Vec::new(),
            Some(record_time),
            None,
        )
    }

    fn validate_witnesses(&self, witnesses: &[HeadWitness]) -> Result<(), LedgerError> {
        for w in witnesses {
            // For CELL-MEAS specific-vintage witnesses (`meas:<point>:<gas_day>:v<N>`),
            // verify BOTH that `(seq, digest)` matches AND that vintage N is NOT superseded!
            if w.context == ContextId::CellMeas
                && w.expected_seq > 0
                && let Some((point, day, vintage)) = parse_meas_vintage_subject(&w.subject)
                && !self.meas_vintage_is_active(point, day, vintage)
            {
                let obs_seq = self
                    .meas_latest_vintage(point, day)
                    .map_or(0, |(_, s, _)| s);
                return Err(LedgerError::StaleWitness {
                    context: w.context,
                    subject: w.subject.clone(),
                    expected_seq: w.expected_seq,
                    observed_seq: obs_seq,
                });
            }
            let observed = if w.subject == "*" {
                self.head(w.context)
            } else {
                self.subject_heads
                    .get(&(w.context, w.subject.clone()))
                    .copied()
                    .unwrap_or(ContextHead::GENESIS)
            };
            if observed.seq != w.expected_seq || observed.digest != w.expected_digest {
                return Err(LedgerError::StaleWitness {
                    context: w.context,
                    subject: w.subject.clone(),
                    expected_seq: w.expected_seq,
                    observed_seq: observed.seq,
                });
            }
        }
        Ok(())
    }

    pub(super) fn validate_cell_meas_deltas(&self, deltas: &[DeltaRecord]) -> Result<(), LedgerError> {
        let mut batch_seen: BTreeMap<(String, String), u32> = BTreeMap::new();
        for d in deltas {
            if !d.kind.starts_with("meas.vintage") {
                continue;
            }
            let Some((point_id, gas_day, vintage, supersedes)) = extract_meas_vintage_key(d) else {
                return Err(LedgerError::Law(LawRefusal::edit_not_supersede(format!(
                    "malformed CELL-MEAS `{}` delta on subject `{}`",
                    d.kind, d.subject
                ))));
            };
            let key = (point_id.clone(), gas_day.clone());
            // 1. Refuse editing an existing vintage in place (INV-SUB-10 -> FPLINE-REF-108).
            if self.meas_vintage(&point_id, &gas_day, vintage).is_some()
                || batch_seen.get(&key).is_some_and(|&v| v >= vintage)
            {
                return Err(LedgerError::Law(LawRefusal::edit_not_supersede(format!(
                    "CELL-MEAS vintage v{vintage} for ({point_id}, {gas_day}) already exists; PPAs must append v{} instead of editing v{vintage}",
                    vintage.saturating_add(1)
                ))));
            }
            // 2. For PPA `v > 0`, predecessor `v - 1` MUST exist and MUST be the current active vintage.
            if vintage > 0 {
                let expected_prev = vintage - 1;
                if supersedes.is_some_and(|s| s != expected_prev) {
                    return Err(LedgerError::Law(LawRefusal::edit_not_supersede(format!(
                        "CELL-MEAS v{vintage} for ({point_id}, {gas_day}) must supersede v{expected_prev}"
                    ))));
                }
                let latest_v = batch_seen
                    .get(&key)
                    .copied()
                    .or_else(|| self.meas_latest_vintage(&point_id, &gas_day).map(|(v, _, _)| v));
                if latest_v != Some(expected_prev) {
                    let obs_seq = self
                        .meas_latest_vintage(&point_id, &gas_day)
                        .map_or(0, |(_, s, _)| s);
                    return Err(LedgerError::StaleWitness {
                        context: ContextId::CellMeas,
                        subject: format!("meas:{point_id}:{gas_day}:v{expected_prev}"),
                        expected_seq: obs_seq.max(1),
                        observed_seq: obs_seq,
                    });
                }
            }
            batch_seen.insert(key, vintage);
        }
        Ok(())
    }

    fn index_cell_meas_delta(&mut self, d: &DeltaRecord, head: ContextHead) {
        if !d.kind.starts_with("meas.vintage") {
            return;
        }
        if let Some((point_id, gas_day, vintage, _)) = extract_meas_vintage_key(d) {
            let payload_digest = hash::hash(&d.payload);
            self.meas_vintages
                .entry((point_id.clone(), gas_day.clone()))
                .or_default()
                .insert(vintage, (head.seq, payload_digest));
            self.subject_heads
                .insert((ContextId::CellMeas, format!("meas:{point_id}:{gas_day}")), head);
            self.subject_heads.insert(
                (ContextId::CellMeas, format!("meas:{point_id}:{gas_day}:v{vintage}")),
                head,
            );
        }
    }

    fn rebuild_subject_heads(&mut self) {
        self.subject_heads.clear();
        self.meas_vintages.clear();
        let all_batches: Vec<(ContextId, Vec<LedgerBatch>)> = self
            .batches
            .iter()
            .map(|(&ctx, bs)| (ctx, bs.clone()))
            .collect();
        for (ctx, batches) in all_batches {
            for b in &batches {
                let head = ContextHead {
                    seq: b.seq,
                    digest: b.digest(),
                };
                for d in &b.deltas {
                    self.subject_heads.insert((ctx, d.subject.clone()), head);
                    if ctx == ContextId::CellMeas {
                        self.index_cell_meas_delta(d, head);
                    }
                }
            }
        }
    }

    fn latest_generation(dir: &Path) -> Result<u64, LedgerError> {
        match fs::symlink_metadata(dir) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(0),
            Err(e) => return Err(LedgerError::Io { detail: e.to_string() }),
            Ok(m) if m.is_dir() => {}
            Ok(_) => return Err(LedgerError::Io {
                detail: format!("refusing symlink or non-directory context `{}`", dir.display()),
            }),
        }
        let io = |e: std::io::Error| LedgerError::Io { detail: e.to_string() };
        let mut latest = 0;
        for entry in fs::read_dir(dir).map_err(io)? {
            let name = entry.map_err(io)?.file_name();
            let name = name.to_str().ok_or_else(|| LedgerError::Io {
                detail: format!("non-UTF-8 segment entry in `{}`", dir.display()),
            })?;
            let Some(digits) = name.strip_prefix("gen-").and_then(|s| s.strip_suffix(".seg"))
                .filter(|s| s.len() >= 6 && s.bytes().all(|b| b.is_ascii_digit())
                    && (s.len() == 6 || !s.starts_with('0')))
            else { continue };
            let generation = digits.parse::<u64>().map_err(|_| LedgerError::Io {
                detail: format!("segment generation overflow in `{}`", dir.join(name).display()),
            })?;
            latest = latest.max(generation);
        }
        Ok(latest)
    }

    fn load_existing_segments(&mut self) -> Result<(), LedgerError> {
        let mut contexts = BTreeSet::new();
        for ctx in ContextId::ALL_KNOWN {
            contexts.insert(ctx);
        }

        for ctx in contexts {
            let dir = self.context_dir(ctx);
            let max_gen = Self::latest_generation(&dir)?;
            if max_gen == 0 {
                continue;
            }
            let seg_path = dir.join(format!("gen-{max_gen:06}.seg"));
            let bytes = OsDurableFs::new().read_bytes(&seg_path).map_err(|e| LedgerError::Io {
                detail: e.to_string(),
            })?;
            let mut contents = SegmentContents::default();
            let disp = verify_segment_against_history(ctx, &bytes, 0, false, &[], Some(&mut contents));
            let (prefix_seq, damage_reason, source_digest) = match disp {
                F2Disposition::Healthy { last_seq, source_digest, .. } => (last_seq, None, source_digest),
                F2Disposition::QuarantinedTornTail {
                    verified_prefix_seq,
                    source_digest,
                    ..
                }
                | F2Disposition::StoppedPossiblyCommitted {
                    verified_prefix_seq,
                    source_digest,
                    ..
                } => (
                    verified_prefix_seq,
                    Some("segment damage detected at open; writer read-only"),
                    source_digest,
                ),
                F2Disposition::RecordedLoss { damaged_seq, source_digest, .. } => (
                    damaged_seq.saturating_sub(1),
                    Some("committed range corrupt (F2(c) recorded loss)"),
                    source_digest,
                ),
            };
            self.generations.insert(ctx, (max_gen, SegmentPin {
                len: bytes.len(),
                digest: source_digest,
                origin: if contents.legacy { SegmentOrigin::Legacy } else { SegmentOrigin::Current },
            }));
            let mut loaded = contents.batches;
            if loaded.len() as u64 != prefix_seq {
                return Err(LedgerError::InvalidRepairPlan {
                    detail: format!("verified {ctx} prefix and decoded batches disagree"),
                });
            }
            let mut mixed_producer_at: Option<u64> = None;
            if ctx != ContextId::CellQuar
                && let Some(first_producer) = loaded.first().map(|b| b.producer.clone())
            {
                if let Some(pos) = loaded.iter().position(|b| b.producer != first_producer) {
                    mixed_producer_at = Some(loaded[pos].seq);
                    // NEVER install a suspect mixed-producer suffix into live state or anchor inputs!
                    loaded.truncate(pos);
                }
                self.owners.entry(ctx).or_insert(first_producer);
            }
            let verified_seq = loaded.last().map_or(0, |b| b.seq);
            self.batches.insert(ctx, loaded);
            if let Some(bad_seq) = mixed_producer_at {
                self.degraded.insert(
                    ctx,
                    RuntimeRefusal::writer_degraded(
                        ctx.as_str(),
                        verified_seq,
                        format!(
                            "loaded segment for {ctx} contains mixed producer at seq {bad_seq} (INV-SUB-08 violation; truncated to verified single-producer prefix {verified_seq})"
                        ),
                    ),
                );
            } else if let Some(reason) = damage_reason {
                self.degraded.insert(
                    ctx,
                    RuntimeRefusal::writer_degraded(ctx.as_str(), verified_seq, reason),
                );
            }
        }
        self.rebuild_subject_heads();
        Ok(())
    }
}

/// Read one complete segment for recovery. A list of individually decodable
/// batches is insufficient: it must end at its authenticated MMR footer.
pub fn read_segment_batches_readonly(bytes: &[u8]) -> Result<Vec<LedgerBatch>, String> {
    let (len, rest) = bytes.split_first_chunk::<4>().ok_or("missing segment frame")?;
    let first = rest.get(..u32::from_le_bytes(*len) as usize).ok_or("truncated first frame")?;
    let context = if let Ok(footer) = SegmentFooter::decode_frame(first) {
        footer.context // A valid empty segment contains just its footer.
    } else {
        LedgerBatch::decode_frame(first).map_err(|e| e.to_string())?.0.context
    };
    read_segment_for_context(context, bytes)
}

/// Bind even an empty segment's footer to its owning directory.
pub(crate) fn read_segment_for_context(
    context: ContextId, bytes: &[u8],
) -> Result<Vec<LedgerBatch>, String> {
    let mut contents = SegmentContents::default();
    match verify_segment_against_history(context, bytes, 0, false, &[], Some(&mut contents)) {
        F2Disposition::Healthy { .. } => Ok(contents.batches),
        F2Disposition::QuarantinedTornTail { torn_offset, .. } => {
            Err(format!("incomplete {context} segment at byte {torn_offset}"))
        }
        F2Disposition::StoppedPossiblyCommitted { reason, .. }
        | F2Disposition::RecordedLoss { reason, .. } => Err(reason),
    }
}

fn retirement_digest(
    context: ContextId, generation: u64, anchor_id: &str, before: ContextHead, after: ContextHead,
) -> Digest {
    hash::hash(format!(
        "fpline.retirement/1\n{context}\n{generation}\n{anchor_id}\n{}:{}\n{}:{}\n",
        before.seq, before.digest, after.seq, after.digest,
    ).as_bytes())
}

// Only a physically incomplete final record can be F2(a). Cross-check
// the available inner FPLN header against the outer length. A damaged size
// word must not hide a complete later frame inside the alleged torn tail.
fn plausible_partial_frame(fragment: &[u8], declared: usize, after_footer: bool) -> bool {
    // A verified footer already closes the segment. An incomplete append
    // beyond it may have torn before even its header was durable. Only
    // accept opaque trailing bytes if they contain no possible FPLN frame.
    if after_footer && !fragment.windows(frame::MAGIC.len()).any(|w| w == frame::MAGIC) {
        return true;
    }
    let Some(bytes) = fragment.get(4..) else { return false };
    let overhead = frame::HEADER_LEN + frame::CHECKSUM_LEN;
    if !(overhead..=overhead + crate::batch::MAX_BATCH_BYTES).contains(&declared) {
        return false;
    }
    let header = &bytes[..bytes.len().min(frame::HEADER_LEN)];
    let body_len = (declared - overhead) as u32;
    let valid_prefix = [crate::batch::FMT_SEG_RECORD_KIND, crate::batch::FMT_SEG_FOOTER_KIND]
        .into_iter().any(|kind| {
            (SEG_VERSION_POLICY.oldest_live()..=SEG_VERSION_POLICY.current()).any(|version| {
                let mut expected = [0u8; frame::HEADER_LEN];
                expected[..4].copy_from_slice(&frame::MAGIC);
                expected[4..6].copy_from_slice(&kind.to_le_bytes());
                expected[6..8].copy_from_slice(&version.to_le_bytes());
                expected[8..].copy_from_slice(&body_len.to_le_bytes());
                expected.starts_with(header)
            })
        });
    valid_prefix && !bytes.windows(frame::HEADER_LEN).skip(1).enumerate().any(|(i, candidate)| {
        if !candidate.starts_with(&frame::MAGIC) {
            return false;
        }
        let size = u32::from_le_bytes([candidate[8], candidate[9], candidate[10], candidate[11]]) as usize;
        size.saturating_add(overhead) <= bytes.len() - (i + 1)
    })
}

/// Pure, non-mutating §39.11 F2 segment verifier over raw segment bytes.
pub fn verify_segment_bytes(
    context: ContextId,
    bytes: &[u8],
    acked_boundary_seq: u64,
    has_staged_cross_context: bool,
) -> F2Disposition {
    verify_segment_against_history(context, bytes, acked_boundary_seq, has_staged_cross_context, &[], None)
}

fn verify_segment_against_history(
    context: ContextId,
    bytes: &[u8],
    acked_boundary_seq: u64,
    has_staged_cross_context: bool,
    history: &[LedgerBatch],
    mut recovered: Option<&mut SegmentContents>,
) -> F2Disposition {
    let source_digest = hash::hash(bytes);
    let mut cursor = 0usize;
    let mut expected_seq = 1u64;
    let mut expected_prev = Digest::from_bytes([0u8; 32]);
    let mut verified_seq = 0u64;
    let mut verified_head = Digest::from_bytes([0u8; 32]);
    let mut mmr = MmrAccumulator::new();
    let mut saw_footer = false;
    let mut footer_peaks = Vec::new();
    let mut first_producer: Option<String> = None;

    while cursor < bytes.len() {
        let record_start = cursor;
        if cursor + 4 > bytes.len() {
            return classify_damage(
                context,
                verified_seq,
                verified_head,
                expected_seq,
                record_start,
                acked_boundary_seq,
                has_staged_cross_context,
                source_digest,
                true,
                "truncated record length header",
            );
        }
        let frame_len =
            u32::from_le_bytes(bytes[cursor..cursor + 4].try_into().unwrap()) as usize;
        cursor += 4;
        if cursor.saturating_add(frame_len) > bytes.len() {
            return classify_damage(
                context,
                verified_seq,
                verified_head,
                expected_seq,
                record_start,
                acked_boundary_seq,
                has_staged_cross_context,
                source_digest,
                plausible_partial_frame(&bytes[record_start..], frame_len, saw_footer),
                "truncated record payload",
            );
        }
        let frame_slice = &bytes[cursor..cursor + frame_len];
        cursor += frame_len;

        if saw_footer {
            return classify_damage(
                context,
                verified_seq,
                verified_head,
                expected_seq,
                record_start,
                acked_boundary_seq,
                has_staged_cross_context,
                source_digest,
                false,
                "trailing frame after segment MMR footer",
            );
        }

        // Check if this is a footer frame or batch frame.
        if let Ok((footer, version)) = SegmentFooter::decode_frame_with_version(frame_slice) {
            let expected_first_seq = if verified_seq == 0 { 0 } else { 1 };
            if footer.context != context
                || footer.first_seq != expected_first_seq
                || footer.last_seq != verified_seq
                || footer.head_digest != verified_head
                || footer.mmr_peaks != mmr.peaks()
            {
                return classify_damage(
                    context,
                    verified_seq,
                    verified_head,
                    verified_seq,
                    record_start,
                    acked_boundary_seq,
                    has_staged_cross_context,
                    source_digest,
                    false,
                    "segment footer MMR/head mismatch",
                );
            }
            if let Some(out) = recovered.as_deref_mut() {
                out.legacy |= version != SEG_VERSION_POLICY.current();
            }
            saw_footer = true;
            footer_peaks = footer.mmr_peaks;
            continue;
        }

        match LedgerBatch::decode_frame(frame_slice) {
            Ok((batch, version)) => {
                if batch.context != context
                    || batch.seq != expected_seq
                    || batch.prev_hash != expected_prev
                {
                    return classify_damage(
                        context,
                        verified_seq,
                        verified_head,
                        expected_seq,
                        record_start,
                        acked_boundary_seq,
                        has_staged_cross_context,
                        source_digest,
                        false,
                        "hash chain or sequence break",
                    );
                }
                if context != ContextId::CellQuar {
                    if let Some(ref owner) = first_producer {
                        if batch.producer != *owner {
                            return classify_damage(
                                context,
                                verified_seq,
                                verified_head,
                                expected_seq,
                                record_start,
                                acked_boundary_seq,
                                has_staged_cross_context,
                                source_digest,
                                false,
                                "mixed producer violates INV-SUB-08 single-writer scope",
                            );
                        }
                    } else {
                        first_producer = Some(batch.producer.clone());
                    }
                }
                // A different, internally consistent chain can have a valid
                // footer and the same length. Bind every known acknowledged
                // batch, including when the segment has an additional tail.
                let dig = batch.digest();
                if batch.seq <= acked_boundary_seq
                    && let Ok(index) = usize::try_from(verified_seq)
                    && let Some(known) = history.get(index)
                    && known != &batch && known.digest() != dig
                {
                    return F2Disposition::RecordedLoss {
                        context, damaged_seq: batch.seq, acked_boundary_seq, source_digest,
                        reason: "batch differs from acknowledged history".into(),
                    };
                }
                verified_seq = batch.seq;
                verified_head = dig;
                expected_prev = dig;
                expected_seq += 1;
                mmr.push(dig);
                if let Some(out) = recovered.as_deref_mut() {
                    out.legacy |= version != SEG_VERSION_POLICY.current();
                    out.batches.push(batch);
                }
            }
            Err(err) => {
                return classify_damage(
                    context,
                    verified_seq,
                    verified_head,
                    expected_seq,
                    record_start,
                    acked_boundary_seq,
                    has_staged_cross_context,
                    source_digest,
                    false,
                    &format!("CRC32C or frame decode error: {err}"),
                );
            }
        }
    }

    if !saw_footer {
        return classify_damage(
            context,
            verified_seq,
            verified_head,
            expected_seq,
            bytes.len(),
            acked_boundary_seq,
            has_staged_cross_context,
            source_digest,
            false,
            "missing segment MMR footer",
        );
    }

    // The footer authenticates what is present. A complete older generation
    // can still be missing one or more acknowledged batches.
    if verified_seq < acked_boundary_seq {
        return F2Disposition::RecordedLoss {
            context, damaged_seq: expected_seq, acked_boundary_seq, source_digest,
            reason: "segment ends before the acknowledged boundary".into(),
        };
    }

    F2Disposition::Healthy {
        context,
        last_seq: verified_seq,
        head_digest: verified_head,
        mmr_peaks: footer_peaks,
        source_digest,
    }
}

#[allow(clippy::too_many_arguments)]
fn classify_damage(
    context: ContextId,
    verified_seq: u64,
    verified_head: Digest,
    damaged_seq: u64,
    offset: usize,
    acked_boundary_seq: u64,
    has_staged_cross_context: bool,
    source_digest: Digest,
    partial_final_record: bool,
    reason: &str,
) -> F2Disposition {
    // F2(c): confirmed damage inside an already acknowledged committed range.
    if damaged_seq <= acked_boundary_seq && acked_boundary_seq > 0 {
        return F2Disposition::RecordedLoss {
            context,
            damaged_seq,
            acked_boundary_seq,
            source_digest,
            reason: reason.to_owned(),
        };
    }
    // A full but invalid record is ambiguous, even at the end of the file.
    if has_staged_cross_context || !partial_final_record {
        return F2Disposition::StoppedPossiblyCommitted {
            context,
            verified_prefix_seq: verified_seq,
            verified_head_digest: verified_head,
            damaged_seq,
            source_digest,
            reason: reason.to_owned(),
        };
    }
    // F2(a): uncommitted torn final tail strictly beyond all committed/acknowledged boundaries.
    F2Disposition::QuarantinedTornTail {
        context,
        verified_prefix_seq: verified_seq,
        verified_head_digest: verified_head,
        torn_offset: offset,
        source_digest,
    }
}

fn decode_verified_prefix(
    context: ContextId,
    bytes: &[u8],
    max_seq: u64,
) -> Result<Vec<LedgerBatch>, LedgerError> {
    let mut out = Vec::new();
    let mut cursor = 0usize;
    let mut expected_seq = 1u64;
    let mut expected_prev = Digest::from_bytes([0u8; 32]);
    while cursor + 4 <= bytes.len() && (out.len() as u64) < max_seq {
        let len = u32::from_le_bytes(bytes[cursor..cursor + 4].try_into().unwrap()) as usize;
        cursor += 4;
        if cursor.saturating_add(len) > bytes.len() {
            break;
        }
        let slice = &bytes[cursor..cursor + len];
        cursor += len;
        if SegmentFooter::decode_frame(slice).is_ok() {
            break;
        }
        let (batch, _) = LedgerBatch::decode_frame(slice).map_err(LedgerError::Codec)?;
        if batch.context != context || batch.seq != expected_seq || batch.prev_hash != expected_prev {
            return Err(LedgerError::InvalidRepairPlan {
                detail: format!(
                    "prefix hash-chain break on {context}: expected seq {expected_seq} prev {expected_prev}, got ctx {} seq {} prev {}",
                    batch.context, batch.seq, batch.prev_hash
                ),
            });
        }
        expected_prev = batch.digest();
        expected_seq += 1;
        out.push(batch);
    }
    Ok(out)
}

/// Parse a `CELL-MEAS` specific-vintage witness subject `"meas:<point_id>:<gas_day>:v<N>"`.
fn parse_meas_vintage_subject(subject: &str) -> Option<(&str, &str, u32)> {
    let rest = subject.strip_prefix("meas:")?;
    let (head, v_part) = rest.rsplit_once(":v")?;
    let vintage = v_part.parse::<u32>().ok()?;
    let (point, day) = head.rsplit_once(':')?;
    if point.is_empty() || day.is_empty() {
        return None;
    }
    Some((point, day, vintage))
}

/// Extract `(point_id, gas_day, vintage, supersedes_vintage)` from either an `FPLN`-framed
/// `MeasVintageDelta` or a canonical JSON `meas.vintage*` delta payload.
fn extract_meas_vintage_key(delta: &DeltaRecord) -> Option<(String, String, u32, Option<u32>)> {
    if delta.payload.starts_with(b"FPLN") {
        let (rec, _) = MeasVintageDelta::decode_frame(&delta.payload).ok()?;
        return Some((rec.point_id, rec.gas_day, rec.vintage, rec.supersedes_vintage));
    }
    let val = json::parse(&delta.payload).ok()?;
    let JsonValue::Object(_) = &val else {
        return None;
    };
    let point_id = val
        .get("point_id")
        .and_then(JsonValue::as_str)
        .filter(|s| !s.trim().is_empty())?
        .to_owned();
    let gas_day = val
        .get("gas_day")
        .and_then(JsonValue::as_str)
        .filter(|s| !s.trim().is_empty())?
        .to_owned();
    let vintage = match val.get("vintage")? {
        JsonValue::Number(s) => s.parse::<u32>().ok()?,
        _ => return None,
    };
    let supersedes_vintage = match val.get("supersedes_vintage") {
        None | Some(JsonValue::Null) => None,
        Some(JsonValue::Number(s)) => Some(s.parse::<u32>().ok()?),
        _ => return None,
    };
    Some((point_id, gas_day, vintage, supersedes_vintage))
}

#[cfg(test)]
mod tests {
    use super::*;
    use fpline_time::{Instant, TimeSource};

    #[test]
    fn writer_recovery_confirms_every_replayed_name_before_batch_lookup() {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap();
        let root = std::env::temp_dir().join(format!("bd023-replay-{}-{}", std::process::id(), now.as_nanos()));
        let mut store = LedgerStore::open(&root, "local_testfs").unwrap();
        let src = ContextId::CellSrc;
        let fil = ContextId::CellFil;
        let stack = hash::hash(b"stack");
        let time = || TimeEvidence::new(TimeSource::Ntp, Instant::from_unix_seconds(1_700_000_000), Some(1)).unwrap();
        let delta = |id: &str| DeltaRecord {
            subject: id.into(), kind: "fixture".into(), lane: "public".into(),
            cas_root: None, refs: vec![], payload: id.as_bytes().to_vec(),
        };
        store.append_batch(src, "original", "writer", "rev", stack, DurabilityClass::Durable,
            vec![delta("original")], vec![], Some(time())).unwrap();
        let ordinary = store.active_segment_path(src);
        store.stage_cross_context("tx", vec![
            (src, "next".into(), "writer".into(), vec![delta("next")], vec![]),
            (fil, "filing".into(), "filer".into(), vec![delta("filing")], vec![]),
        ], "rev", stack, time()).unwrap();
        let receipts = store.commit_staged_transaction("tx").unwrap();
        let heads = store.all_heads();
        let expected = [store.context_dir(src), store.combiner_dir(), root.clone()];
        let checkpoint = root.join("combiner.heads");
        let original = fs::read(&ordinary).unwrap();
        let saved = fs::read(&checkpoint).unwrap();
        drop(store);

        let mut os = OsDurableFs::new();
        let mode = os.flush_mode();
        for fail_at in 0..expected.len() {
            let mut seen = Vec::new();
            let result = LedgerStore::open_with_recovery_sync(&root, "local_testfs", |dir| {
                seen.push(dir.to_owned());
                if dir == expected[fail_at] {
                    return Err(PersistFault::DirFlushFailed { detail: "injected recovery fault".into() });
                }
                os.flush_dir(dir, mode)
            });
            assert!(matches!(result, Err(LedgerError::Io { detail }) if detail.contains("injected recovery fault")));
            assert_eq!(seen, expected[..=fail_at]);
            assert_eq!(fs::read(&ordinary).unwrap(), original);
            assert_eq!(fs::read(&checkpoint).unwrap(), saved);
        }
        #[cfg(unix)]
        for child in &expected[..2] {
            let moved = child.with_extension("moved");
            let result = LedgerStore::open_with_recovery_sync(&root, "local_testfs", |dir| {
                os.flush_dir(dir, mode)?;
                if dir == root {
                    fs::rename(child, &moved).unwrap();
                    fs::create_dir(child).unwrap();
                }
                Ok(())
            });
            assert!(matches!(result, Err(LedgerError::Io { detail }) if detail.contains("ledger directory changed")));
            fs::rename(child, child.with_extension("replacement")).unwrap();
            fs::rename(&moved, child).unwrap();
            assert_eq!(fs::read(&ordinary).unwrap(), original);
            assert_eq!(fs::read(&checkpoint).unwrap(), saved);
        }
        // A marker without its checkpoint is a possible post-rename 505.
        // Opening and lookup must not synthesize a new checkpoint or batch.
        fs::rename(&checkpoint, root.join("saved.heads")).unwrap();
        let mut seen = Vec::new();
        let mut recovered = LedgerStore::open_with_recovery_sync(&root, "local_testfs", |dir| {
            seen.push(dir.to_owned());
            os.flush_dir(dir, mode)
        }).unwrap();
        assert_eq!(seen, expected);
        assert_eq!(recovered.all_heads(), heads);
        for (ctx, id, seq) in [(src, "original", 1), (src, "tx", 2), (fil, "tx", 1)] {
            let matches: Vec<_> = recovered.verified_batch_matches(ctx, id).unwrap().map(|b| b.seq).collect();
            assert_eq!(matches, [seq]);
        }
        assert!(!checkpoint.exists());
        assert_eq!(recovered.commit_staged_transaction("tx").unwrap(), receipts);
        assert_eq!(fs::read(&checkpoint).unwrap(), saved);
        assert_eq!(recovered.all_heads(), heads);
    }
}
