//! Single-writer Trench authority log, cross-context combiner, non-mutating F2 verifier,
//! and reviewed immutable repair (BD-023, §39.3, §39.11, A-05, A-06, OPEN-SUB-13).

use crate::batch::{
    ContextId, DeltaRecord, HeadWitness, LedgerBatch, MmrAccumulator, SEG_VERSION_POLICY,
    SegmentFooter, encode_segment,
};
use crate::law::{AllocationConservationLaw, CommitLaw, LawRefusal};
use fpline_core::determinism::{ClassifiedOutput, OutputClass};
use fpline_core::hash::{self, Digest};
use fpline_formats::CodecError;
use fpline_runtime::budget::RuntimeRefusal;
use fpline_runtime::storage::{
    BackendManifest, DurabilityClass, DurableFs, IntegrityCheck, OsDurableFs, PersistFault,
    publish_durable_with_fs,
};
use fpline_time::TimeEvidence;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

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
            Self::Codec(c) => write!(f, "ledger codec error: {c}"),
            Self::Io { detail } => write!(f, "ledger I/O error: {detail}"),
        }
    }
}

impl std::error::Error for LedgerError {}

type CrossContextEntry = (ContextId, String, String, Vec<DeltaRecord>, Vec<HeadWitness>);

/// Single-writer Trench authority log across M0 contexts.
pub struct LedgerStore {
    root_dir: PathBuf,
    _store_lock: fs::File,
    #[cfg(unix)]
    pinned_root_id: (u64, u64),
    #[cfg(unix)]
    pinned_lock_id: (u64, u64),
    backend_manifest: BackendManifest,
    owners: BTreeMap<ContextId, String>,
    batches: BTreeMap<ContextId, Vec<LedgerBatch>>,
    subject_heads: BTreeMap<(ContextId, String), ContextHead>,
    degraded: BTreeMap<ContextId, RuntimeRefusal>,
    generations: BTreeMap<ContextId, u64>,
    staged_combiner: BTreeMap<String, Vec<LedgerBatch>>,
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

fn ensure_real_ledger_dir(path: &Path, recursive: bool) -> Result<(), LedgerError> {
    let norm = norm_ledger_dir(path)?;
    match fs::symlink_metadata(&norm) {
        Ok(m) if !m.file_type().is_symlink() && m.file_type().is_dir() => Ok(()),
        Ok(_) => Err(LedgerError::Io {
            detail: format!("refusing symlink or non-directory `{}`", norm.display()),
        }),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            let cres = if recursive { fs::create_dir_all(&norm) } else { fs::create_dir(&norm) };
            match cres {
                Ok(()) => {}
                Err(ce) if ce.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(ce) => {
                    return Err(LedgerError::Io {
                        detail: format!("failed creating `{}`: {ce}", norm.display()),
                    });
                }
            }
            let post = fs::symlink_metadata(&norm).map_err(|se| LedgerError::Io {
                detail: format!("failed stating `{}`: {se}", norm.display()),
            })?;
            if post.file_type().is_symlink() || !post.file_type().is_dir() {
                return Err(LedgerError::Io {
                    detail: format!("refusing symlink or non-directory `{}`", norm.display()),
                });
            }
            Ok(())
        }
        Err(e) => Err(LedgerError::Io {
            detail: format!("failed stating `{}`: {e}", norm.display()),
        }),
    }
}

impl LedgerStore {
    pub fn open(root_dir: impl AsRef<Path>, filesystem_label: impl Into<String>) -> Result<Self, LedgerError> {
        let root_dir = norm_ledger_dir(root_dir.as_ref())?;
        ensure_real_ledger_dir(&root_dir, true)?;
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
        lock_file.try_lock().map_err(|_| LedgerError::StoreLocked {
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
        let mut store = Self {
            root_dir,
            _store_lock: lock_file,
            #[cfg(unix)]
            pinned_root_id,
            #[cfg(unix)]
            pinned_lock_id,
            backend_manifest: BackendManifest::current(filesystem_label),
            owners: BTreeMap::new(),
            batches: BTreeMap::new(),
            subject_heads: BTreeMap::new(),
            degraded: BTreeMap::new(),
            generations: BTreeMap::new(),
            staged_combiner: BTreeMap::new(),
            laws: vec![Box::new(AllocationConservationLaw)],
        };
        store.load_existing_segments()?;
        Ok(store)
    }

    fn verify_pinned_root_dir(&self) -> Result<(), LedgerError> {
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
            if (rm.dev(), rm.ino()) != self.pinned_root_id {
                return Err(LedgerError::Io {
                    detail: format!("ledger root identity changed since open `{}`", self.root_dir.display()),
                });
            }
            if (lm.dev(), lm.ino()) != self.pinned_lock_id {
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

    pub fn register_writer(&mut self, context: ContextId, principal: impl Into<String>) {
        self.owners.entry(context).or_insert_with(|| principal.into());
    }

    pub fn writer_owner(&self, context: ContextId) -> Option<&str> {
        self.owners.get(&context).map(String::as_str)
    }

    pub fn context_dir(&self, context: ContextId) -> PathBuf {
        self.root_dir.join(context.as_str())
    }

    pub fn active_segment_name(&self, context: ContextId) -> String {
        let generation = self.generations.get(&context).copied().unwrap_or(1);
        format!("gen-{generation:06}.seg")
    }

    pub fn active_segment_path(&self, context: ContextId) -> PathBuf {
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

    pub fn is_degraded(&self, context: ContextId) -> Option<&RuntimeRefusal> {
        self.degraded.get(&context)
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
        self.append_batch_inner(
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
            true,
        )
    }

    /// Virtual/fault-injection variant of `append_batch` that skips OS directory pinning and
    /// directory creation (`verify_os_dirs = false`); callers must pass either a virtual
    /// `DurableFs` or pre-verified, pre-created context directories.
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
        self.append_batch_inner(
            fs,
            context,
            batch_id,
            producer,
            code_rev,
            stack_lock_digest,
            durability,
            deltas,
            witnesses,
            record_time,
            combiner_tx_id,
            false,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn append_batch_inner<F: DurableFs>(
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
        verify_os_dirs: bool,
    ) -> Result<CommitReceipt, LedgerError> {
        self.append_batch_core(
            fs, context, batch_id, producer, code_rev, stack_lock_digest, durability, deltas,
            witnesses, record_time, combiner_tx_id, verify_os_dirs, false,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn append_batch_core<F: DurableFs>(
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
        verify_os_dirs: bool,
        witnesses_prevalidated: bool,
    ) -> Result<CommitReceipt, LedgerError> {
        let batch_id = batch_id.into();
        let producer = producer.into();
        let code_rev = code_rev.into();

        // 1. Refuse if degraded (542 WriterDegraded, exit 4).
        if let Some(refusal) = self.degraded.get(&context) {
            return Err(LedgerError::WriterDegraded(refusal.clone()));
        }

        // 2. Require explicit TimeEvidence before commit.
        let Some(record_time) = record_time else {
            return Err(LedgerError::MissingTimeEvidence);
        };

        // 2b. Verify pinned root/lock before mutating in-memory owner state or running quarantine writes.
        if verify_os_dirs {
            self.verify_pinned_root_dir()?;
        }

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
                    verify_os_dirs,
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
        if !witnesses_prevalidated {
            self.validate_witnesses(&witnesses)?;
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
        if verify_os_dirs {
            self.verify_pinned_root_dir()?;
            ensure_real_ledger_dir(&dir, false)?;
        }
        let seg_name = self.active_segment_name(context);
        let seg_digest = hash::hash(&seg_bytes);
        if let Err(fault) = publish_durable_with_fs(
            fs,
            &dir,
            &seg_name,
            &seg_bytes,
            IntegrityCheck::Blake3(seg_digest),
            durability,
            false,
        ) {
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
        }
        self.batches.insert(context, candidate_batches);
        self.generations.entry(context).or_insert(1);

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

    /// Stage a multi-context transaction invisibly inside the Combiner.
    /// Readers at current committed heads see NONE of the staged deltas until
    /// `commit_staged_transaction` lands its durable commit record (`combiner_invisible`).
    #[allow(clippy::too_many_arguments)]
    pub fn stage_cross_context(
        &mut self,
        tx_id: impl Into<String>,
        entries: Vec<CrossContextEntry>,
        code_rev: impl Into<String>,
        stack_lock_digest: Digest,
        record_time: TimeEvidence,
    ) -> Result<(), LedgerError> {
        let tx_id = tx_id.into();
        let code_rev = code_rev.into();
        if entries.is_empty() {
            return Err(LedgerError::InvalidRepairPlan {
                detail: format!("cross-context combiner tx `{tx_id}` must contain at least one entry"),
            });
        }
        if self.staged_combiner.contains_key(&tx_id) {
            return Err(LedgerError::InvalidRepairPlan {
                detail: format!("duplicate staged combiner transaction `{tx_id}`"),
            });
        }
        let mut staged = Vec::with_capacity(entries.len());
        let mut seen_contexts = BTreeSet::new();
        for (ctx, batch_id, producer, mut deltas, mut witnesses) in entries {
            if !seen_contexts.insert(ctx) {
                return Err(LedgerError::InvalidRepairPlan {
                    detail: format!(
                        "cross-context combiner tx `{tx_id}` contains duplicate context {ctx}"
                    ),
                });
            }
            if let Some(refusal) = self.degraded.get(&ctx) {
                return Err(LedgerError::WriterDegraded(refusal.clone()));
            }
            if let Some(owner) = self.owners.get(&ctx)
                && owner != &producer
                && ctx != ContextId::CellQuar
            {
                return Err(LedgerError::DuplicateWriter {
                    context: ctx,
                    owner: owner.clone(),
                    attempted: producer,
                    quarantined_seq: 0,
                });
            }
            self.validate_witnesses(&witnesses)?;
            deltas.sort();
            witnesses.sort();
            let head = self.head(ctx);
            let next_seq = head.seq.checked_add(1).ok_or_else(|| LedgerError::InvalidRepairPlan {
                detail: format!("sequence overflow staging context `{ctx}`"),
            })?;
            let batch = LedgerBatch {
                batch_id,
                context: ctx,
                cell: 0,
                epoch: 0,
                seq: next_seq,
                prev_hash: head.digest,
                durability: DurabilityClass::Durable,
                deltas,
                witnesses,
                producer,
                code_rev: code_rev.clone(),
                stack_lock_digest,
                record_time,
                combiner_tx_id: Some(tx_id.clone()),
            };
            for law in &self.laws {
                law.check(&batch).map_err(LedgerError::Law)?;
            }
            staged.push(batch);
        }
        self.staged_combiner.insert(tx_id, staged);
        Ok(())
    }

    /// Atomically validate all witnesses and commit a staged cross-context transaction.
    pub fn commit_staged_transaction(
        &mut self,
        tx_id: &str,
    ) -> Result<Vec<CommitReceipt>, LedgerError> {
        let mut fs = OsDurableFs::new();
        self.commit_staged_transaction_inner(&mut fs, tx_id, true)
    }

    /// Atomically validate all witnesses and commit a staged cross-context transaction
    /// using an explicit [`DurableFs`] (enables PO-TRENCH-9 fault injection in `BD-031`).
    pub fn commit_staged_transaction_with_fs<F: DurableFs>(
        &mut self,
        fs: &mut F,
        tx_id: &str,
    ) -> Result<Vec<CommitReceipt>, LedgerError> {
        self.commit_staged_transaction_inner(fs, tx_id, false)
    }

    fn commit_staged_transaction_inner<F: DurableFs>(
        &mut self,
        fs: &mut F,
        tx_id: &str,
        verify_os_dirs: bool,
    ) -> Result<Vec<CommitReceipt>, LedgerError> {
        // Re-validate every witness (against shared pre-tx snapshot), owner, law, OS dir, and
        // segment encoding BEFORE removing `tx_id` so intra-tx cross-context witnesses stay valid
        // and validation/encoding errors never leave partial state or drop the staged tx (`W15-LD-1`).
        {
            let Some(staged) = self.staged_combiner.get(tx_id) else {
                return Err(LedgerError::InvalidRepairPlan {
                    detail: format!("unknown staged combiner transaction `{tx_id}`"),
                });
            };
            if verify_os_dirs {
                self.verify_pinned_root_dir()?;
            }
            for batch in staged {
                if let Some(refusal) = self.degraded.get(&batch.context) {
                    return Err(LedgerError::WriterDegraded(refusal.clone()));
                }
                if let Some(owner) = self.owners.get(&batch.context)
                    && owner != &batch.producer
                    && batch.context != ContextId::CellQuar
                {
                    return Err(LedgerError::DuplicateWriter {
                        context: batch.context,
                        owner: owner.clone(),
                        attempted: batch.producer.clone(),
                        quarantined_seq: 0,
                    });
                }
                self.validate_witnesses(&batch.witnesses)?;
                let live_head = self.head(batch.context);
                let expected_next = live_head.seq.checked_add(1);
                if expected_next != Some(batch.seq) || live_head.digest != batch.prev_hash {
                    return Err(LedgerError::StaleWitness {
                        context: batch.context,
                        subject: "<context-head>".to_owned(),
                        expected_seq: batch.seq.saturating_sub(1),
                        observed_seq: live_head.seq,
                    });
                }
                for law in &self.laws {
                    law.check(batch).map_err(LedgerError::Law)?;
                }
                let mut cand = self.batches.get(&batch.context).cloned().unwrap_or_default();
                cand.push(batch.clone());
                let _ = encode_segment(batch.context, &cand, SEG_VERSION_POLICY.current())
                    .map_err(LedgerError::Codec)?;
            }
            if verify_os_dirs {
                // Validate every participating real directory BEFORE creating any directory.
                for batch in staged {
                    Self::check_real_context_dir(&self.context_dir(batch.context), true)?;
                }
                for batch in staged {
                    ensure_real_ledger_dir(&self.context_dir(batch.context), false)?;
                }
            } else {
                for batch in staged {
                    fs.check_dir(&self.context_dir(batch.context)).map_err(|fault| {
                        LedgerError::Io {
                            detail: format!("preflight context dir check failed for `{tx_id}`: {fault}"),
                        }
                    })?;
                }
            }
        }
        let staged = self
            .staged_combiner
            .remove(tx_id)
            .expect("validated staged tx present");
        let staged_backup = staged.clone();
        let participating: Vec<ContextId> = staged.iter().map(|b| b.context).collect();
        let mut receipts = Vec::with_capacity(staged.len());
        for batch in staged {
            let b_ctx = batch.context;
            let b_id = batch.batch_id.clone();
            // Preserve all pre-validated witnesses (both same-context and cross-context);
            // `witnesses_prevalidated = true` skips redundant live re-checks so committing
            // `batch 0` does not falsely invalidate `batch 1`'s pre-tx snapshot witness.
            match self.append_batch_core(
                fs,
                batch.context,
                batch.batch_id,
                batch.producer,
                batch.code_rev,
                batch.stack_lock_digest,
                batch.durability,
                batch.deltas,
                batch.witnesses,
                Some(batch.record_time),
                batch.combiner_tx_id,
                verify_os_dirs,
                true,
            ) {
                Ok(r) => receipts.push(r),
                Err(err) => {
                    let is_persist = matches!(err, LedgerError::PersistenceFault { .. });
                    if !is_persist && receipts.is_empty() {
                        // Pre-publish failure on batch 0 leaves nothing committed; restore staged tx!
                        self.staged_combiner.insert(tx_id.to_owned(), staged_backup);
                        return Err(err);
                    }
                    // On any mid-commit failure (persistence fault OR partial commit after >=1 batch),
                    // halt publication across EVERY participating context for reviewed F2(b) repair.
                    for ctx in &participating {
                        let verified_seq = self.head(*ctx).seq;
                        self.degraded.entry(*ctx).or_insert_with(|| {
                            RuntimeRefusal::writer_degraded(
                                ctx.as_str(),
                                verified_seq,
                                format!("cross-context tx `{tx_id}` failed mid-commit; publication stopped pending F2(b) repair"),
                            )
                        });
                    }
                    if is_persist {
                        return Err(err);
                    }
                    let degraded_refusal = self.degraded[&b_ctx].clone();
                    let indeterminate_refusal = RuntimeRefusal::indeterminate(
                        b_ctx.as_str(),
                        &b_id,
                        format!("cross-context tx `{tx_id}` partially committed before error: {err}"),
                    );
                    return Err(LedgerError::PersistenceFault {
                        context: b_ctx,
                        degraded_refusal: Box::new(degraded_refusal),
                        indeterminate_refusal: Box::new(indeterminate_refusal),
                        cause: PersistFault::VerificationFailed {
                            detail: format!("partial cross-context commit in tx `{tx_id}`: {err}"),
                        },
                    });
                }
            }
        }
        Ok(receipts)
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
        self.verify_pinned_root_dir()?;
        Self::check_real_context_dir(&self.context_dir(context), false)?;
        let seg_path = self.active_segment_path(context);
        let bytes = OsDurableFs::new().read_bytes(&seg_path).map_err(|e| LedgerError::Io {
            detail: format!("failed reading segment `{}`: {e}", seg_path.display()),
        })?;
        Ok(verify_segment_bytes(
            context,
            &bytes,
            acked_boundary_seq,
            has_staged_cross_context,
        ))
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
        Self::check_real_context_dir(&self.context_dir(ctx), allow_empty_missing)?;
        let old_path = self.active_segment_path(ctx);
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
        let new_gen = self
            .generations
            .get(&ctx)
            .copied()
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
        ensure_real_ledger_dir(&ctx_dir, false)?;
        let mut os_fs = OsDurableFs::new();
        publish_durable_with_fs(
            &mut os_fs,
            &ctx_dir,
            &new_seg_name,
            &new_bytes,
            IntegrityCheck::Blake3(new_digest),
            DurabilityClass::Durable,
            false,
        )
        .map_err(|cause| LedgerError::Io {
            detail: format!("repair publish failed: {cause}"),
        })?;

        self.generations.insert(ctx, new_gen);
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
        verify_os_dirs: bool,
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
        self.append_batch_inner(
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
            verify_os_dirs,
        )
    }

    fn validate_witnesses(&self, witnesses: &[HeadWitness]) -> Result<(), LedgerError> {
        for w in witnesses {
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

    fn rebuild_subject_heads(&mut self) {
        self.subject_heads.clear();
        for (&ctx, batches) in &self.batches {
            for b in batches {
                let head = ContextHead {
                    seq: b.seq,
                    digest: b.digest(),
                };
                for d in &b.deltas {
                    self.subject_heads.insert((ctx, d.subject.clone()), head);
                }
            }
        }
    }

    fn load_existing_segments(&mut self) -> Result<(), LedgerError> {
        let mut contexts = BTreeSet::new();
        for ctx in ContextId::M0_CONTEXTS {
            contexts.insert(ctx);
        }
        contexts.insert(ContextId::CellGate);
        contexts.insert(ContextId::CellAud);

        for ctx in contexts {
            let dir = self.context_dir(ctx);
            match fs::symlink_metadata(&dir) {
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
                Err(e) => return Err(LedgerError::Io { detail: e.to_string() }),
                Ok(m) if !m.file_type().is_symlink() && m.file_type().is_dir() => {}
                Ok(_) => {
                    return Err(LedgerError::Io {
                        detail: format!("refusing symlink or non-directory context `{}`", dir.display()),
                    });
                }
            }
            let mut max_gen = 0u64;
            for entry in fs::read_dir(&dir).map_err(|e| LedgerError::Io {
                detail: e.to_string(),
            })? {
                let entry = entry.map_err(|e| LedgerError::Io {
                    detail: e.to_string(),
                })?;
                let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
                    return Err(LedgerError::Io {
                        detail: format!("non-UTF-8 segment entry in `{}`", dir.display()),
                    });
                };
                if let Some(digits) = name
                    .strip_prefix("gen-")
                    .and_then(|s| s.strip_suffix(".seg"))
                    .filter(|s| {
                        s.len() >= 6
                            && s.bytes().all(|b| b.is_ascii_digit())
                            && !(s.len() > 6 && s.starts_with('0'))
                    })
                {
                    let num = digits.parse::<u64>().map_err(|_| LedgerError::Io {
                        detail: format!("segment generation overflow in `{}`", dir.join(&name).display()),
                    })?;
                    if num > 0 && format!("gen-{num:06}.seg") == name {
                        max_gen = max_gen.max(num);
                    }
                }
            }
            if max_gen == 0 {
                continue;
            }
            self.generations.insert(ctx, max_gen);
            let seg_path = dir.join(format!("gen-{max_gen:06}.seg"));
            let bytes = OsDurableFs::new().read_bytes(&seg_path).map_err(|e| LedgerError::Io {
                detail: e.to_string(),
            })?;
            let disp = verify_segment_bytes(ctx, &bytes, 0, false);
            let (prefix_seq, damage_reason): (u64, Option<&'static str>) = match disp {
                F2Disposition::Healthy { last_seq, .. } => (last_seq, None),
                F2Disposition::QuarantinedTornTail {
                    verified_prefix_seq,
                    ..
                }
                | F2Disposition::StoppedPossiblyCommitted {
                    verified_prefix_seq,
                    ..
                } => (
                    verified_prefix_seq,
                    Some("segment damage detected at open; writer read-only"),
                ),
                F2Disposition::RecordedLoss { damaged_seq, .. } => (
                    damaged_seq.saturating_sub(1),
                    Some("committed range corrupt (F2(c) recorded loss)"),
                ),
            };
            let mut loaded = decode_verified_prefix(ctx, &bytes, prefix_seq)?;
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

/// Decode all `LedgerBatch` frames from raw `.seg` bytes without creating or mutating any files.
pub fn read_segment_batches_readonly(bytes: &[u8]) -> Result<Vec<LedgerBatch>, LedgerError> {
    let mut cursor = 0usize;
    let mut out = Vec::new();
    while cursor < bytes.len() {
        if cursor + 4 > bytes.len() {
            return Err(LedgerError::CorruptSegment("truncated record length header".into()));
        }
        let frame_len = u32::from_le_bytes(bytes[cursor..cursor + 4].try_into().unwrap()) as usize;
        cursor += 4;
        if cursor.saturating_add(frame_len) > bytes.len() {
            return Err(LedgerError::CorruptSegment("truncated record payload".into()));
        }
        let slice = &bytes[cursor..cursor + frame_len];
        cursor += frame_len;
        if SegmentFooter::decode_frame(slice).is_ok() {
            continue;
        }
        let (batch, _) = LedgerBatch::decode_frame(slice)
            .map_err(|e| LedgerError::CorruptSegment(e.to_string()))?;
        out.push(batch);
    }
    Ok(out)
}

/// Pure, non-mutating §39.11 F2 segment verifier over raw segment bytes.
pub fn verify_segment_bytes(
    context: ContextId,
    bytes: &[u8],
    acked_boundary_seq: u64,
    has_staged_cross_context: bool,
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
                true,
                "truncated record payload",
            );
        }
        let frame_slice = &bytes[cursor..cursor + frame_len];
        cursor += frame_len;
        let is_final_record = cursor == bytes.len();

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
                is_final_record,
                "trailing frame after segment MMR footer",
            );
        }

        // Check if this is a footer frame or batch frame.
        if let Ok(footer) = SegmentFooter::decode_frame(frame_slice) {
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
                    is_final_record,
                    "segment footer MMR/head mismatch",
                );
            }
            saw_footer = true;
            footer_peaks = footer.mmr_peaks;
            continue;
        }

        match LedgerBatch::decode_frame(frame_slice) {
            Ok((batch, _ver)) => {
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
                        is_final_record,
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
                                is_final_record,
                                "mixed producer violates INV-SUB-08 single-writer scope",
                            );
                        }
                    } else {
                        first_producer = Some(batch.producer.clone());
                    }
                }
                let dig = batch.digest();
                verified_seq = batch.seq;
                verified_head = dig;
                expected_prev = dig;
                expected_seq += 1;
                mmr.push(dig);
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
                    is_final_record,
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
            true,
            "missing segment MMR footer",
        );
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
    is_final_tail: bool,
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
    // F2(b): staged cross-context damage or interior corruption that could have been committed.
    if has_staged_cross_context || !is_final_tail {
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
