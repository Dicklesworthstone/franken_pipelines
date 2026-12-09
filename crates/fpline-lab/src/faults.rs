//! Protocol boundaries, fault recipes, and PO-TRENCH-9 `FaultDurableFs` (`BD-029`).

use fpline_runtime::storage::{DurableFs, FlushMode, PersistFault};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Explicit protocol execution boundary eligible for fault injection (`BD-029`).
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum ProtocolBoundary {
    Reserve,
    Commit,
    Publish,
}

impl ProtocolBoundary {
    /// All three mandatory protocol boundaries in execution order.
    pub const ALL: [Self; 3] = [Self::Reserve, Self::Commit, Self::Publish];

    /// Canonical lowercase name.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Reserve => "reserve",
            Self::Commit => "commit",
            Self::Publish => "publish",
        }
    }

    /// Parse a canonical boundary name.
    #[must_use]
    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "reserve" => Some(Self::Reserve),
            "commit" => Some(Self::Commit),
            "publish" => Some(Self::Publish),
            _ => None,
        }
    }
}

/// Fault classes required by `BD-029` (protocol + PO-TRENCH-9 durability model).
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum FaultClass {
    /// Clean no-fault execution.
    None,
    /// Structured cancellation requested at the target boundary.
    Cancel,
    /// Process/writer crash at the target boundary.
    Crash,
    /// Partition/timeout leaving outcome indeterminate (`505 Indeterminate`, exit `9`).
    Partition,
    /// Replay of an in-flight/committed step across restart.
    Replay,
    /// PO-TRENCH-9: unpersisted eligible write dropped before durability.
    LostWrite,
    /// PO-TRENCH-9: eligible writes reordered prior to flush barrier.
    ReorderedWrite,
    /// PO-TRENCH-9: truncated/torn segment bytes on stage write (`ShortWrite`).
    TornSegment,
    /// PO-TRENCH-9: atomic rename / directory publication failure (`RenameFailed` / `DirFlushFailed`).
    FailedDirPublish,
    /// PO-TRENCH-9: file flush failure (`FileFlushFailed`).
    FlushError,
    /// Duplicate delivery of an already-committed batch key (idempotent reconciliation).
    DuplicateApply,
    /// Fresh read issued immediately after crash recovery.
    ReadAfterRecovery,
}

impl FaultClass {
    /// Canonical lowercase fault class identifier.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Cancel => "cancel",
            Self::Crash => "crash",
            Self::Partition => "partition",
            Self::Replay => "replay",
            Self::LostWrite => "lost_write",
            Self::ReorderedWrite => "reordered_write",
            Self::TornSegment => "torn_segment",
            Self::FailedDirPublish => "failed_dir_publish",
            Self::FlushError => "flush_error",
            Self::DuplicateApply => "duplicate_apply",
            Self::ReadAfterRecovery => "read_after_recovery",
        }
    }

    /// Whether this class injects an active fault requiring boundary observation.
    #[must_use]
    pub const fn is_active(self) -> bool {
        !matches!(self, Self::None)
    }
}

/// Declarative fault injection recipe bound to a lab case.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FaultRecipe {
    pub id: String,
    pub target_boundary: Option<ProtocolBoundary>,
    pub class: FaultClass,
    pub trial: u64,
    pub library: String,
    pub expected_control: String,
}

/// Canonical `blake3:<64hex>` digest of `fixtures/lab/protocol-faults.toml` (`FMT-TESTLOG-1` `fault.library`).
#[must_use]
pub fn reference_fault_library_digest() -> String {
    let d = fpline_core::hash::hash(include_bytes!("../../../fixtures/lab/protocol-faults.toml"));
    format!("blake3:{}", d.to_hex())
}

impl FaultRecipe {
    /// Clean no-fault recipe.
    #[must_use]
    pub fn no_fault() -> Self {
        Self {
            id: "no-fault".to_owned(),
            target_boundary: None,
            class: FaultClass::None,
            trial: 0,
            library: reference_fault_library_digest(),
            expected_control: "none".to_owned(),
        }
    }

    /// Construct a boundary fault recipe (0-based `trial` matching `FMT-TESTLOG-1` V-10).
    #[must_use]
    pub fn at_boundary(
        id: impl Into<String>,
        boundary: ProtocolBoundary,
        class: FaultClass,
        expected_control: impl Into<String>,
    ) -> Self {
        Self {
            id: id.into(),
            target_boundary: Some(boundary),
            class,
            trial: 0,
            library: reference_fault_library_digest(),
            expected_control: expected_control.into(),
        }
    }

    /// Default CI boundary fault recipes covering no-fault and every applicable boundary fault (`BD-029` AC-1).
    #[must_use]
    pub fn ci_boundary_recipes() -> Vec<Self> {
        Self::full_reference_catalog()
    }

    /// Full §39.12 reference catalog including all protocol + PO-TRENCH-9 classes.
    #[must_use]
    pub fn full_reference_catalog() -> Vec<Self> {
        vec![
            Self::no_fault(),
            Self::at_boundary("reserve-cancel", ProtocolBoundary::Reserve, FaultClass::Cancel, "obligation_abort_on_cancel"),
            Self::at_boundary("reserve-crash", ProtocolBoundary::Reserve, FaultClass::Crash, "supervisor_transient_restart"),
            Self::at_boundary("reserve-partition", ProtocolBoundary::Reserve, FaultClass::Partition, "indeterminate_505_reconcile"),
            Self::at_boundary("reserve-replay", ProtocolBoundary::Reserve, FaultClass::Replay, "idempotent_reserve_replay"),
            Self::at_boundary("commit-cancel", ProtocolBoundary::Commit, FaultClass::Cancel, "abort_uncommitted_obligation"),
            Self::at_boundary("commit-crash", ProtocolBoundary::Commit, FaultClass::Crash, "supervisor_transient_restart"),
            Self::at_boundary("commit-partition", ProtocolBoundary::Commit, FaultClass::Partition, "indeterminate_505_reconcile"),
            Self::at_boundary("commit-replay", ProtocolBoundary::Commit, FaultClass::Replay, "idempotent_commit_replay"),
            Self::at_boundary("commit-lost-write", ProtocolBoundary::Commit, FaultClass::LostWrite, "checksum_mismatch_reject"),
            Self::at_boundary("commit-reordered-write", ProtocolBoundary::Commit, FaultClass::ReorderedWrite, "flush_barrier_order"),
            Self::at_boundary("commit-torn-segment", ProtocolBoundary::Commit, FaultClass::TornSegment, "short_write_reject_and_degrade"),
            Self::at_boundary("commit-flush-error", ProtocolBoundary::Commit, FaultClass::FlushError, "file_flush_fault_degrade"),
            Self::at_boundary("publish-cancel", ProtocolBoundary::Publish, FaultClass::Cancel, "post_commit_reconcile"),
            Self::at_boundary("publish-crash", ProtocolBoundary::Publish, FaultClass::Crash, "supervisor_rest_for_one_restart"),
            Self::at_boundary("publish-partition", ProtocolBoundary::Publish, FaultClass::Partition, "indeterminate_505_reconcile"),
            Self::at_boundary("publish-replay", ProtocolBoundary::Publish, FaultClass::Replay, "idempotent_publish_replay"),
            Self::at_boundary("publish-failed-dir", ProtocolBoundary::Publish, FaultClass::FailedDirPublish, "dir_flush_fault_refusal"),
            Self::at_boundary("publish-duplicate-apply", ProtocolBoundary::Publish, FaultClass::DuplicateApply, "duplicate_batch_dedup"),
            Self::at_boundary("publish-read-after-recovery", ProtocolBoundary::Publish, FaultClass::ReadAfterRecovery, "fresh_read_after_rebuild"),
        ]
    }
}

/// One-shot PO-TRENCH-9 disk fault mode injected by [`FaultDurableFs`].
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DiskFaultMode {
    None,
    /// Return `ShortWrite` writing only half the bytes (torn segment).
    TornStageWrite,
    /// Silently drop staged bytes so checksum readback fails (`VerificationFailed`).
    LostUnflushedWrite,
    /// Corrupt write ordering across unflushed buffer prior to flush verification.
    ReorderedUnflushedWrite,
    /// Fail `flush_file` with `FileFlushFailed`.
    FileFlushError,
    /// Fail `rename` with `RenameFailed`.
    RenameError,
    /// Fail `flush_dir` with `DirFlushFailed` after rename.
    DirFlushError,
}

/// Normalize a virtual path by stripping `Component::CurDir` segments so `./a` and `a` match.
fn norm_vpath(path: &Path) -> PathBuf {
    use std::path::Component;
    let mut out = PathBuf::new();
    for c in path.components() {
        if c != Component::CurDir {
            out.push(c.as_os_str());
        }
    }
    if out.as_os_str().is_empty() && !path.as_os_str().is_empty() {
        out.push(".");
    }
    out
}

fn validate_vdir(dir: &Path, files: &BTreeMap<PathBuf, Vec<u8>>) -> Result<PathBuf, PersistFault> {
    use std::path::Component;
    if dir.as_os_str().is_empty() {
        return Err(PersistFault::InvalidPath {
            detail: "directory path must be non-empty".to_owned(),
        });
    }
    if dir.components().any(|c| matches!(c, Component::ParentDir)) {
        return Err(PersistFault::InvalidPath {
            detail: format!("parent-dir traversal refused in {}", dir.display()),
        });
    }
    let norm = norm_vpath(dir);
    if files.contains_key(&norm) {
        return Err(PersistFault::InvalidPath {
            detail: format!("directory path {} is occupied by a regular file", dir.display()),
        });
    }
    Ok(norm)
}

fn direct_parent(path: &Path) -> PathBuf {
    match path.parent() {
        Some(p) if !p.as_os_str().is_empty() => norm_vpath(p),
        _ => PathBuf::from("."),
    }
}

/// Deterministic in-memory [`DurableFs`] with volatile-vs-durable crash model and
/// PO-TRENCH-9 fault injection (`BD-029`/`BD-031`), matching `OsDurableFs` fault variants.
#[derive(Clone, Debug)]
pub struct FaultDurableFs {
    mode: FlushMode,
    /// Currently visible volatile namespace (includes unflushed writes/renames).
    files: BTreeMap<PathBuf, Vec<u8>>,
    /// Crash-durable namespace (only entries whose file AND parent directory were flushed).
    durable_files: BTreeMap<PathBuf, Vec<u8>>,
    /// Files whose contents passed `flush_file`, awaiting parent `flush_dir` to become durable.
    flushed_inodes: BTreeMap<PathBuf, Vec<u8>>,
    /// Paths removed in `files`, awaiting parent `flush_dir` before leaving `durable_files`.
    pending_unlinks: std::collections::BTreeSet<PathBuf>,
    pending_fault: DiskFaultMode,
    fault_skip: u64,
    fault_fired: bool,
    write_ops: u64,
    flush_ops: u64,
    rename_ops: u64,
    dir_flush_ops: u64,
}

impl Default for FaultDurableFs {
    fn default() -> Self {
        Self::new(FlushMode::PosixFsyncDir)
    }
}

impl FaultDurableFs {
    /// Create a clean in-memory filesystem with explicit `FlushMode`.
    #[must_use]
    pub fn new(mode: FlushMode) -> Self {
        Self {
            mode,
            files: BTreeMap::new(),
            durable_files: BTreeMap::new(),
            flushed_inodes: BTreeMap::new(),
            pending_unlinks: std::collections::BTreeSet::new(),
            pending_fault: DiskFaultMode::None,
            fault_skip: 0,
            fault_fired: false,
            write_ops: 0,
            flush_ops: 0,
            rename_ops: 0,
            dir_flush_ops: 0,
        }
    }

    /// Arm a one-shot PO-TRENCH-9 fault mode on the next matching I/O operation.
    pub fn arm_fault(&mut self, fault: DiskFaultMode) {
        self.pending_fault = fault;
        self.fault_skip = 0;
        self.fault_fired = false;
    }

    /// Arm a one-shot PO-TRENCH-9 fault mode after skipping `skip` matching I/O operations
    /// (enables injecting mid-transaction faults between cross-context batch 0 and batch 1).
    pub fn arm_fault_after(&mut self, skip: u64, fault: DiskFaultMode) {
        self.pending_fault = fault;
        self.fault_skip = skip;
        self.fault_fired = false;
    }

    /// True if the armed fault actually triggered during an I/O call.
    #[must_use]
    pub const fn fault_fired(&self) -> bool {
        self.fault_fired
    }

    /// Simulate power loss: discard all unflushed writes, un-synced renames, and un-synced unlinks,
    /// rolling `files` back to `durable_files`.
    pub fn simulate_crash(&mut self) {
        self.files = self.durable_files.clone();
        self.flushed_inodes = self.durable_files.clone();
        self.pending_unlinks.clear();
    }

    /// Inject seeded on-disk durable file bytes (for PO-TRENCH-10 recovery/damage tests).
    pub fn set_durable_file_for_test(&mut self, path: &Path, bytes: Vec<u8>) {
        let p = norm_vpath(path);
        self.files.insert(p.clone(), bytes.clone());
        self.durable_files.insert(p.clone(), bytes.clone());
        self.flushed_inodes.insert(p.clone(), bytes);
        self.pending_unlinks.remove(&p);
    }

    /// Read-only view of live volatile namespace paths and bytes (deterministically sorted).
    #[must_use]
    pub fn files(&self) -> &BTreeMap<PathBuf, Vec<u8>> {
        &self.files
    }

    /// Read-only view of crash-durable paths and bytes (deterministically sorted).
    #[must_use]
    pub fn durable_files(&self) -> &BTreeMap<PathBuf, Vec<u8>> {
        &self.durable_files
    }

    /// Count of `(write, file_flush, rename, dir_flush)` operations executed.
    #[must_use]
    pub const fn counters(&self) -> (u64, u64, u64, u64) {
        (self.write_ops, self.flush_ops, self.rename_ops, self.dir_flush_ops)
    }

    fn take_fault(&mut self, expected: DiskFaultMode) -> bool {
        if self.pending_fault == expected && !self.fault_fired {
            if self.fault_skip > 0 {
                self.fault_skip -= 1;
                return false;
            }
            self.fault_fired = true;
            self.pending_fault = DiskFaultMode::None;
            true
        } else {
            false
        }
    }
}

impl DurableFs for FaultDurableFs {
    fn flush_mode(&self) -> FlushMode {
        self.mode
    }

    fn check_dir(&self, dir: &Path) -> Result<(), PersistFault> {
        validate_vdir(dir, &self.files).map(|_| ())
    }

    fn exists(&self, path: &Path) -> bool {
        self.files.contains_key(&norm_vpath(path))
    }

    fn read_bytes(&self, path: &Path) -> Result<Vec<u8>, PersistFault> {
        let p = norm_vpath(path);
        self.files
            .get(&p)
            .cloned()
            .ok_or_else(|| PersistFault::VerificationFailed {
                detail: format!("read_bytes {}: No such file or directory", path.display()),
            })
    }

    fn write_temp(&mut self, temp_path: &Path, bytes: &[u8]) -> Result<usize, PersistFault> {
        let p = norm_vpath(temp_path);
        if self.files.contains_key(&p) {
            return Err(PersistFault::WriteError {
                detail: format!("write_temp {}: file already exists (EEXIST)", temp_path.display()),
            });
        }
        self.write_ops += 1;
        // W15-LAB-1: keep `pending_unlinks` intact until `flush_file` promotes a flushed inode,
        // so an unflushed overwrite of a deleted/renamed durable path never resurrects old bytes.
        if self.durable_files.contains_key(&p) {
            self.pending_unlinks.insert(p.clone());
        }
        self.flushed_inodes.remove(&p);
        if self.take_fault(DiskFaultMode::TornStageWrite) {
            let kept = bytes.len() / 2;
            self.files.insert(p, bytes[..kept].to_vec());
            return Err(PersistFault::ShortWrite {
                expected: bytes.len(),
                written: kept,
            });
        }
        if self.take_fault(DiskFaultMode::LostUnflushedWrite) {
            let mut dropped = vec![0u8; bytes.len()];
            if dropped == bytes {
                if let Some(first) = dropped.first_mut() {
                    *first ^= 0xff;
                } else {
                    dropped.push(0x00);
                }
            }
            self.files.insert(p, dropped);
            return Ok(bytes.len());
        }
        if self.take_fault(DiskFaultMode::ReorderedUnflushedWrite) {
            let mut reordered = bytes.to_vec();
            if reordered.len() >= 2 {
                let last = reordered.len() - 1;
                reordered.swap(0, last);
                if reordered == bytes {
                    reordered[0] ^= 0xff;
                }
            } else if let Some(first) = reordered.first_mut() {
                *first ^= 0xaa;
            } else {
                reordered.push(0xaa);
            }
            self.files.insert(p, reordered);
            return Ok(bytes.len());
        }
        self.files.insert(p, bytes.to_vec());
        Ok(bytes.len())
    }

    fn write_temp_exclusive(
        &mut self,
        temp_path: &Path,
        bytes: &[u8],
    ) -> Result<Option<usize>, PersistFault> {
        let p = norm_vpath(temp_path);
        if self.files.contains_key(&p) {
            return Ok(None);
        }
        match self.write_temp(&p, bytes) {
            Ok(n) => Ok(Some(n)),
            Err(err) => {
                self.files.remove(&p);
                self.flushed_inodes.remove(&p);
                if self.durable_files.contains_key(&p) {
                    self.pending_unlinks.insert(p);
                }
                Err(err)
            }
        }
    }

    fn flush_file(&mut self, temp_path: &Path, _mode: FlushMode) -> Result<(), PersistFault> {
        self.flush_ops += 1;
        let p = norm_vpath(temp_path);
        let Some(data) = self.files.get(&p).cloned() else {
            return Err(PersistFault::FileFlushFailed {
                detail: format!("cannot flush absent temp {}", temp_path.display()),
            });
        };
        if self.take_fault(DiskFaultMode::FileFlushError) {
            return Err(PersistFault::FileFlushFailed {
                detail: "injected PO-TRENCH-9 flush error".to_owned(),
            });
        }
        self.flushed_inodes.insert(p.clone(), data);
        self.pending_unlinks.remove(&p);
        Ok(())
    }

    fn rename(&mut self, from: &Path, to: &Path) -> Result<(), PersistFault> {
        self.rename_ops += 1;
        let src = norm_vpath(from);
        let dst = norm_vpath(to);
        if !self.files.contains_key(&src) {
            return Err(PersistFault::RenameFailed {
                detail: format!("source missing {}", from.display()),
            });
        }
        if self.take_fault(DiskFaultMode::RenameError) {
            return Err(PersistFault::RenameFailed {
                detail: "injected PO-TRENCH-9 rename failure".to_owned(),
            });
        }
        let data = self.files.remove(&src).expect("checked src exists");
        self.files.insert(dst.clone(), data);
        if src == dst {
            if let Some(flushed) = self.flushed_inodes.remove(&src) {
                self.flushed_inodes.insert(dst.clone(), flushed);
                self.pending_unlinks.remove(&dst);
            }
            return Ok(());
        }
        let src_was_flushed = if let Some(flushed) = self.flushed_inodes.remove(&src) {
            self.flushed_inodes.insert(dst.clone(), flushed);
            true
        } else {
            self.flushed_inodes.remove(&dst);
            false
        };
        if self.durable_files.contains_key(&src) {
            self.pending_unlinks.insert(src);
        }
        if src_was_flushed {
            self.pending_unlinks.remove(&dst);
        } else if self.durable_files.contains_key(&dst) {
            self.pending_unlinks.insert(dst);
        }
        Ok(())
    }

    fn flush_dir(&mut self, dir: &Path, _mode: FlushMode) -> Result<(), PersistFault> {
        self.dir_flush_ops += 1;
        let norm_dir = validate_vdir(dir, &self.files)?;
        if self.take_fault(DiskFaultMode::DirFlushError) {
            return Err(PersistFault::DirFlushFailed {
                detail: "injected PO-TRENCH-9 directory publication flush error".to_owned(),
            });
        }
        let to_promote: Vec<(PathBuf, Vec<u8>)> = self
            .flushed_inodes
            .iter()
            .filter(|(p, _)| direct_parent(p) == norm_dir)
            .map(|(p, b)| (p.clone(), b.clone()))
            .collect();
        for (p, b) in to_promote {
            self.durable_files.insert(p, b);
        }
        let to_remove: Vec<PathBuf> = self
            .pending_unlinks
            .iter()
            .filter(|p| direct_parent(p) == norm_dir)
            .cloned()
            .collect();
        for p in to_remove {
            self.durable_files.remove(&p);
            self.pending_unlinks.remove(&p);
        }
        Ok(())
    }

    fn remove_file(&mut self, path: &Path) -> Result<(), PersistFault> {
        let p = norm_vpath(path);
        if self.files.remove(&p).is_none() {
            return Err(PersistFault::UnlinkFailed {
                detail: format!("remove_file {}: No such file or directory", path.display()),
            });
        }
        self.flushed_inodes.remove(&p);
        if self.durable_files.contains_key(&p) {
            self.pending_unlinks.insert(p);
        }
        Ok(())
    }
}
