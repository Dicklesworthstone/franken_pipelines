//! Layer-R Evidence Recovery Bundle (`FMT-ERB-1`, `erb_`) filesystem bundler, separate-failure-domain
//! backup copier, destination verifier, and five-step empty-host restore engine (`BD-308`, `§39.13`).
//!
//! Never trusts copied projections (`§39.5`), never adds a second writer (`D-29`), enforces monotone
//! confidentiality lane join (`INV-OT-04`), and reports honest per-class status (`met`, `partial`
//! naming every missing item, `not_met`).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use fpline_core::hash::{Digest, hash};
use fpline_formats::{CodecError, frame};
use fpline_formats::cas::{CasFormatError, CasManifest, MAX_MANIFEST_BYTES, ObSealRecord};
use fpline_formats::erb::{
    BundleAbsenceEntry, BundleCasEntry, BundleExternalReceipt, BundleSegmentEntry,
    DestinationInventory, ERB_CURRENT_VERSION, EvidenceRecoveryBundle, RecoveryVerificationReport,
    ANCHOR_RECEIPT, PROJECTION_DIGEST_RECEIPT, ReplayClass, ReplayClassStatus, STACK_LOCK_RECEIPT,
    TZIF_RECEIPT_PREFIX, TZ_SNAPSHOT, evaluate_replay_classes,
};
use fpline_formats::merkle::CHUNK_SIZE;
use fpline_runtime::storage::{
    DurabilityClass, DurableFs as _, FlushMode, HeldLock, IntegrityCheck, OsDurableFs,
    publish_durable_with_fs,
};
use fpline_time::ZoneDatabase;
use fpline_time::chicago::{CHICAGO_TZIF_BYTES, pinned_chicago_zones};

use crate::anchor::{Anchor, StateRoot, anchor_number, commit_record_head, decode_stored_anchor_json};
use crate::batch::{ContextId, DeltaRecord, LedgerBatch};
use crate::store::{ContextHead, LedgerStore, RecoveryCut, read_segment_for_context};

mod placement;
pub use placement::BackupPlacement;

fn read_regular_bytes(path: &Path) -> Result<Vec<u8>, RecoveryError> {
    // The inventory and copy passes read these files before their codecs do.
    // Apply the wire limits at open time, including the FPLN envelope.
    const OVERHEAD: usize = frame::HEADER_LEN + frame::CHECKSUM_LEN;
    let fs = OsDurableFs::new();
    match path.extension().and_then(|ext| ext.to_str()) {
        Some("chunk") => fs.read_bytes_bounded(path, CHUNK_SIZE),
        Some("root" | "obseal") => fs.read_bytes_bounded(path, MAX_MANIFEST_BYTES + OVERHEAD),
        Some("erb") => fs.read_bytes_bounded(path, fpline_formats::erb::MAX_ERB_BODY_BYTES + OVERHEAD),
        // The service cannot reopen a forecast vault above its JSON limit.
        // Apply it to retained files on resume as well as fresh transfers.
        Some("json") => fs.read_bytes_bounded(path, fpline_formats::json::MAX_BYTES),
        Some("toml" | "lock" | "tzif") => fs.read_bytes_bounded(path, MAX_POLICY_FILE_BYTES),
        _ => fs.read_bytes(path),
    }
    .map_err(|e| RecoveryError::Io(format!("read {}: {e}", path.display())))
}

fn is_regular_present(path: &Path) -> Result<bool, RecoveryError> {
    match fs::symlink_metadata(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(RecoveryError::Io(format!("stat {}: {e}", path.display()))),
        Ok(m) if m.file_type().is_file() => Ok(true),
        Ok(_) => Err(RecoveryError::Io(format!(
            "refusing symlink or non-regular file {}",
            path.display()
        ))),
    }
}

fn norm_dir_path(path: &Path) -> Result<PathBuf, RecoveryError> {
    if path.as_os_str().is_empty()
        || path
            .components()
            .any(|c| matches!(c, std::path::Component::ParentDir))
    {
        return Err(RecoveryError::Io(format!(
            "refusing empty or parent-traversal path {}",
            path.display()
        )));
    }
    Ok(path.components().collect())
}

fn is_real_dir_present(path: &Path) -> Result<bool, RecoveryError> {
    let norm = norm_dir_path(path)?;
    match fs::symlink_metadata(&norm) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(RecoveryError::Io(format!("stat {}: {e}", norm.display()))),
        Ok(m) if !m.file_type().is_symlink() && m.file_type().is_dir() => Ok(true),
        Ok(_) => Err(RecoveryError::Io(format!(
            "refusing symlink or non-directory {}",
            norm.display()
        ))),
    }
}

fn check_real_subdir_chain(root: &Path, parts: &[&str]) -> Result<Option<PathBuf>, RecoveryError> {
    let mut cur = norm_dir_path(root)?;
    if !is_real_dir_present(&cur)? {
        return Ok(None);
    }
    for part in parts {
        cur.push(part);
        if !is_real_dir_present(&cur)? {
            return Ok(None);
        }
    }
    Ok(Some(cur))
}

pub(crate) fn ensure_directory_entry(path: &Path) -> Result<(), RecoveryError> {
    let norm = norm_dir_path(path)?;
    match fs::symlink_metadata(&norm) {
        Ok(m) if !m.file_type().is_symlink() && m.file_type().is_dir() => Ok(()),
        Ok(_) => Err(RecoveryError::Io(format!(
            "refusing symlink or non-directory {}",
            norm.display()
        ))),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            let mut builder = fs::DirBuilder::new();
            #[cfg(unix)]
            {
                use std::os::unix::fs::DirBuilderExt;
                builder.mode(0o700);
            }
            match builder.create(&norm) {
                Ok(()) => {}
                Err(ce) if ce.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(ce) => {
                    return Err(RecoveryError::Io(format!(
                        "create {}: {ce}",
                        norm.display()
                    )));
                }
            }
            let post = fs::symlink_metadata(&norm)
                .map_err(|se| RecoveryError::Io(format!("stat {}: {se}", norm.display())))?;
            if post.file_type().is_symlink() || !post.file_type().is_dir() {
                return Err(RecoveryError::Io(format!(
                    "refusing symlink or non-directory {}",
                    norm.display()
                )));
            }
            Ok(())
        }
        Err(e) => Err(RecoveryError::Io(format!("stat {}: {e}", norm.display()))),
    }
}

pub(crate) fn ensure_real_dir(path: &Path) -> Result<(), RecoveryError> {
    ensure_real_dir_with(path, flush_directory)
}

fn ensure_real_dir_with(
    path: &Path, mut sync: impl FnMut(&Path) -> Result<(), RecoveryError>,
) -> Result<(), RecoveryError> {
    let path = norm_dir_path(path)?;
    // A durable file inside a directory does not persist the name of the
    // directory itself. Publish missing ancestors from the top down.
    let selected = canonical_best_effort(&path)?;
    let mut missing = Vec::new();
    for dir in path.ancestors().filter(|p| !p.as_os_str().is_empty()) {
        match fs::symlink_metadata(dir) {
            Ok(m) if dir == path && !m.is_dir() => {
                return Err(RecoveryError::Io(format!("refusing symlink or non-directory {}", dir.display())));
            }
            Ok(_) => {
                // A failed sync leaves the last mkdir visible. Reconfirm that
                // entry before descending, even on a retry in a new process.
                if let Some(parent) = canonical_best_effort(dir)?.parent() {
                    sync(parent)?;
                }
                break;
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => missing.push(dir),
            Err(e) => return Err(RecoveryError::Io(format!("stat {}: {e}", dir.display()))),
        }
    }
    for dir in missing.into_iter().rev() {
        ensure_directory_entry(dir)?;
        if let Some(parent) = canonical_best_effort(dir)?.parent() {
            sync(parent)?;
        }
    }
    if !is_real_dir_present(&path)? || canonical_best_effort(&path)? != selected {
        return Err(RecoveryError::Io("directory changed during creation".into()));
    }
    Ok(())
}

fn ensure_real_subdir(root: &Path, parts: &[&str]) -> Result<PathBuf, RecoveryError> {
    let mut cur = norm_dir_path(root)?;
    // All callers already established the root. Recreating it after a
    // rename would publish outside the directory held by the caller.
    if !is_real_dir_present(&cur)? {
        return Err(RecoveryError::Io(format!("missing recovery directory {}", cur.display())));
    }
    for part in parts {
        cur.push(part);
        ensure_directory_entry(&cur)?;
    }
    Ok(cur)
}

fn entry_utf8_name(path: &Path) -> Result<&str, RecoveryError> {
    path.file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| RecoveryError::Io(format!("non-UTF-8 directory entry {}", path.display())))
}

fn sorted_dir_paths(dir: &Path) -> Result<Vec<PathBuf>, RecoveryError> {
    let mut paths = Vec::new();
    for entry in fs::read_dir(dir)
        .map_err(|e| RecoveryError::Io(format!("read {}: {e}", dir.display())))?
    {
        paths.push(entry.map_err(|e| RecoveryError::Io(e.to_string()))?.path());
    }
    paths.sort();
    Ok(paths)
}

/// Typed errors for ERB prepare, backup, destination verify, and empty-host restore (`BD-308`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum RecoveryError {
    Io(String),
    Codec(CodecError),
    SameFailureDomain,
    TargetNotEmpty,
    BundleNotFound(String),
    BundleDigestMismatch { expected: String, observed: String },
    ProjectionRebuildFailed(String),
}

impl fmt::Display for RecoveryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(e) => write!(f, "recovery I/O error: {e}"),
            Self::Codec(e) => write!(f, "ERB codec error: {e}"),
            Self::SameFailureDomain => {
                f.write_str("backup/restore destination must be a separate failure domain")
            }
            Self::TargetNotEmpty => {
                f.write_str("restore target directory must be empty (§39.13 empty-host restore)")
            }
            Self::BundleNotFound(id) => write!(f, "evidence recovery bundle `{id}` not found"),
            Self::BundleDigestMismatch { expected, observed } => {
                write!(f, "ERB digest mismatch: expected {expected}, observed {observed}")
            }
            Self::ProjectionRebuildFailed(e) => {
                write!(f, "genesis projection rebuild failed: {e}")
            }
        }
    }
}

impl std::error::Error for RecoveryError {}

impl From<CasFormatError> for RecoveryError {
    fn from(e: CasFormatError) -> Self {
        Self::Io(e.to_string())
    }
}

impl From<CodecError> for RecoveryError {
    fn from(e: CodecError) -> Self {
        Self::Codec(e)
    }
}

/// Inputs required to prepare a sealed `FMT-ERB-1` recovery bundle at a published anchor cut.
#[derive(Clone, Debug)]
pub struct PrepareBundleInput {
    pub anchor_id: String,
    pub anchor_digest: [u8; 32],
    pub world_id: String,
    pub requested_class: ReplayClass,
    pub stack_lock_digest: [u8; 32],
    pub registry_epochs: BTreeMap<String, u64>,
    pub failure_domain_id: String,
    pub include_blinding_vault: bool,
    pub absence_list: Vec<BundleAbsenceEntry>,
    pub extra_lanes: BTreeSet<String>,
}

/// Prepared sealed ERB artifact persisted under `<data_dir>/erb/<erb_id>.erb`.
#[derive(Clone, Debug)]
pub struct PreparedErbArtifact {
    pub erb_id: String,
    pub bundle_digest_hex: String,
    pub bundle: EvidenceRecoveryBundle,
    pub frame_bytes: Vec<u8>,
    pub bundle_path: PathBuf,
}

// FMT-ERB-1 keys ordinary segments by generation. A combiner member instead
// uses its committed sequence in a distinct namespace and is addressed by
// its content digest. Decision records use the existing receipt inventory.
const MEMBER: &str = "combiner:";
const DECISION: &str = "ledger_commit:";
const RETIREMENT: &str = "ledger_retirement:";
const CHECKPOINT: &str = "ledger:combiner.heads";
const VAULT_RECEIPT: &str = "ops:forecast_vault.json";
const FORECAST_INPUT: &str = "ops:forecast_input:";
const REGISTRY_RECEIPT: &str = "registry:";
const MAX_POLICY_FILE_BYTES: usize = 4 * 1024 * 1024;

// A registry name is a manifest key, never a path. Historical versions can
// coexist on the primary even when a file keeps the same logical name.
fn registry_file(digest: &[u8; 32]) -> String {
    format!("registry-{}.toml", hex32(digest))
}

fn stack_lock_file(digest: &[u8; 32]) -> String {
    format!("franken-stack-{}.lock", hex32(digest))
}

fn tzif_file(digest: &[u8; 32]) -> String {
    format!("timezone-{}.tzif", hex32(digest))
}

// A historical lock is evidence. Never replace the running node's lock.
fn policy_file(id: &str, digest: &[u8; 32]) -> Option<String> {
    if id == STACK_LOCK_RECEIPT {
        Some(stack_lock_file(digest))
    } else if id.starts_with(TZIF_RECEIPT_PREFIX) {
        Some(tzif_file(digest))
    } else {
        id.starts_with(REGISTRY_RECEIPT).then(|| registry_file(digest))
    }
}

/// Look up an archive in a prepared or decoded (canonically ordered) bundle.
pub fn registry_digest(bundle: &EvidenceRecoveryBundle, name: &str) -> Option<[u8; 32]> {
    let id = format!("{REGISTRY_RECEIPT}{name}");
    let index = bundle.external_receipts.binary_search_by(|r| r.receipt_id.cmp(&id)).ok()?;
    bundle.external_receipts.get(index).map(|r| r.digest)
}

// Only a canonical service ID may become a filename. Detached ledger callers
// can supply their own cut identifiers without a service archive.
fn read_archive(dir: &Path, id: &str) -> Result<Option<Vec<u8>>, RecoveryError> {
    if anchor_number(id).is_none() {
        return Err(RecoveryError::Io("invalid service anchor ID".into()));
    }
    let Some(ops) = check_real_subdir_chain(dir, &["ops"])? else { return Ok(None) };
    OsDurableFs::new()
        .read_bytes_bounded_opt(&ops.join(format!("{id}.json")), fpline_formats::json::MAX_BYTES)
        .map_err(|e| RecoveryError::Io(format!("read sealed anchor {id}: {e}")))
}

struct ArchivedCut {
    anchor: Anchor,
    bytes: Vec<u8>,
}

impl ArchivedCut {
    fn load(dir: &Path, id: &str, world: &str) -> Result<Self, RecoveryError> {
        let bytes = read_archive(dir, id)?
            .ok_or_else(|| RecoveryError::Io(format!("missing sealed anchor {id}")))?;
        let (observed, anchor) = decode_stored_anchor_json(&bytes, id, world)
            .ok_or_else(|| RecoveryError::Io(format!("invalid or foreign sealed anchor {id}")))?;
        if observed != anchor.record_time.observed_at().unix_seconds() {
            return Err(RecoveryError::Io(format!("sealed anchor metadata mismatch for {id}")));
        }
        Ok(Self { anchor, bytes })
    }

    fn read(
        dir: &Path, id: &str, world: &str, digest: [u8; 32], stack: [u8; 32],
    ) -> Result<Self, RecoveryError> {
        let entry = Self::load(dir, id, world)?;
        if entry.anchor.stack_lock_digest.as_bytes() != &stack || entry.anchor.digest().as_bytes() != &digest {
            return Err(RecoveryError::Io(format!("sealed anchor metadata mismatch for {id}")));
        }
        Ok(entry)
    }

    fn pinned(dir: &Path, bundle: &EvidenceRecoveryBundle) -> Result<Option<Self>, RecoveryError> {
        let Some(receipt) = archive_receipt(bundle)? else { return Ok(None) };
        let entry = Self::read(dir, &bundle.anchor_id, &bundle.world_id,
            bundle.anchor_digest, bundle.stack_lock_digest)?;
        let observed = hash(&entry.bytes);
        if observed.as_bytes() != &receipt.digest {
            return Err(RecoveryError::BundleDigestMismatch {
                expected: hex32(&receipt.digest), observed: observed.to_hex(),
            });
        }
        Ok(Some(entry))
    }

    fn install(&self, dir: &Path) -> Result<(), RecoveryError> {
        let ops = ensure_real_subdir(dir, &["ops"])?;
        let name = format!("{}.json", self.anchor.anchor_id);
        publish_durable_with_fs(
            &mut OsDurableFs::new(), &ops, &name, &self.bytes,
            IntegrityCheck::Blake3(hash(&self.bytes)), DurabilityClass::Durable, true,
        ).map(|_| ()).map_err(|e| RecoveryError::Io(format!("install sealed anchor: {e}")))
    }
}

// A filing-backed commitment freezes a historical CELL-FIL head. The service
// rechecks disclosure at that anchor on every private read. Only transport
// anchors named by the sealed commitments, never the rest of ops/.
fn visit_forecast_inputs(
    dir: &Path, world: &str, latest: &str, cut: &RecoveryCut,
    mut visit: impl FnMut(BundleExternalReceipt, ArchivedCut) -> Result<(), RecoveryError>,
) -> Result<(), RecoveryError> {
    let mut inputs = BTreeMap::new();
    for batch in cut.batches.get(&ContextId::CellFcst).into_iter().flatten() {
        for delta in batch.deltas.iter().filter(|d| d.kind == "forecast.commit") {
            let mut refs = delta.refs.iter().filter(|r| r.context == ContextId::CellFil);
            let Some(filing) = refs.next() else { continue };
            let invalid = || RecoveryError::Io("invalid forecast input anchor reference".into());
            let payload = fpline_formats::json::parse(&delta.payload).map_err(|_| invalid())?;
            let id = payload.get("anchor_id").and_then(|v| v.as_str()).ok_or_else(invalid)?;
            let number = anchor_number(id).ok_or_else(invalid)?;
            if refs.next().is_some() || filing.seq == 0 || number >= anchor_number(latest).ok_or_else(invalid)? {
                return Err(invalid());
            }
            let head = ContextHead { seq: filing.seq, digest: filing.digest };
            let input = inputs.entry(id.to_owned()).or_insert((head, batch.seq));
            if input.0 != head {
                return Err(invalid());
            }
        }
    }
    // Many forecasts share most of their history. Extend each context's
    // prefix once as the input anchors advance, including genesis roots.
    let mut prefixes = BTreeMap::new();
    for (id, (head, first_commit)) in inputs {
        let entry = ArchivedCut::load(dir, &id, world)?;
        let contexts = &entry.anchor.contexts;
        if contexts.get(&ContextId::CellFil) != Some(&head)
            || contexts.get(&ContextId::CellFcst).is_some_and(|h| h.seq >= first_commit)
            || !ContextId::M0_CONTEXTS.iter().all(|ctx| contexts.contains_key(ctx))
            || commit_record_head(contexts) != entry.anchor.commit_record_head
            || !contexts.iter().all(|(ctx, h)| {
                let (seen, root) = prefixes.entry(*ctx).or_insert_with(|| (ContextHead::GENESIS, StateRoot::new()));
                if h.seq < seen.seq {
                    *seen = ContextHead::GENESIS;
                    *root = StateRoot::new();
                }
                let history = cut.batches.get(ctx).map_or(&[][..], Vec::as_slice);
                let (Ok(start), Ok(end)) = (usize::try_from(seen.seq), usize::try_from(h.seq)) else { return false };
                let Some(suffix) = history.get(start..end) else { return false };
                for batch in suffix {
                    *seen = root.append(batch);
                }
                *seen == *h && entry.anchor.state_roots.get(ctx) == Some(&root.digest())
            })
        {
            return Err(RecoveryError::Io(format!("forecast input anchor {id} disagrees with sealed history")));
        }
        visit(BundleExternalReceipt {
            receipt_id: format!("{FORECAST_INPUT}{id}"), digest: *hash(&entry.bytes).as_bytes(),
        }, entry)?;
    }
    Ok(())
}

fn check_forecast_inputs(
    dir: &Path, bundle: &EvidenceRecoveryBundle, cut: &RecoveryCut, install_to: Option<&Path>,
) -> Result<(), RecoveryError> {
    let mut receipts = bundle.external_receipts.iter().filter(|r| r.receipt_id.starts_with(FORECAST_INPUT));
    visit_forecast_inputs(dir, &bundle.world_id, &bundle.anchor_id, cut, |receipt, entry| {
        if receipts.next() != Some(&receipt) {
            return Err(RecoveryError::Io("forecast input anchor is unsealed or changed".into()));
        }
        if let Some(dst) = install_to {
            entry.install(dst)?;
        }
        Ok(())
    })?;
    if receipts.next().is_some() {
        return Err(RecoveryError::Io("unreferenced forecast input anchor".into()));
    }
    Ok(())
}

fn archive_receipt(bundle: &EvidenceRecoveryBundle) -> Result<Option<&BundleExternalReceipt>, RecoveryError> {
    let receipt = bundle.external_receipts.iter().find(|r| r.receipt_id == ANCHOR_RECEIPT);
    if receipt.is_none() && anchor_number(&bundle.anchor_id).is_some() {
        return Err(RecoveryError::Io(
            "service bundle lacks a sealed anchor archive, prepare a new bundle at the source".into(),
        ));
    }
    Ok(receipt)
}

fn read_vault(dir: &Path) -> Result<Option<Vec<u8>>, RecoveryError> {
    let Some(ops) = check_real_subdir_chain(dir, &["ops"])? else { return Ok(None) };
    let path = ops.join("forecast_vault.json");
    if !is_regular_present(&path)? {
        return Ok(None);
    }
    read_regular_bytes(&path).map(Some)
}

fn install_vault(dir: &Path, bytes: &[u8]) -> Result<(), RecoveryError> {
    let ops = ensure_real_subdir(dir, &["ops"])?;
    let path = ops.join("forecast_vault.json");
    if is_regular_present(&path)? {
        // A resumed copy must retain the private inode. Never recreate a
        // missing vault through the general-purpose file publisher.
        check_retained_file(&path, hash(bytes).as_bytes(), true)?;
        OsDurableFs::new().flush_file(&path, FlushMode::for_current_target())
            .map_err(|e| RecoveryError::Io(format!("flush retained vault: {e}")))?;
        return flush_directory(&ops);
    }
    fpline_runtime::fs_ops::write_atomic_private(&ops, "forecast_vault.json", bytes)
        .map_err(RecoveryError::Io)
}

fn vault_digest(bundle: &EvidenceRecoveryBundle) -> Result<Option<[u8; 32]>, RecoveryError> {
    let receipt = bundle.external_receipts.iter().find(|r| r.receipt_id == VAULT_RECEIPT);
    if receipt.is_some() && (!bundle.blinding_vault_included || !bundle.lane_tags.contains("internal")) {
        return Err(RecoveryError::Io("inconsistent forecast vault declaration or lane".into()));
    }
    Ok(receipt.map(|r| r.digest))
}

/// Only return the private bytes that restore would install. Neither a loose
/// file nor a legacy inclusion flag authenticates recovery material.
fn verified_vault(dir: &Path, bundle: &EvidenceRecoveryBundle) -> Result<Option<Vec<u8>>, RecoveryError> {
    let Some(expected) = vault_digest(bundle)? else { return Ok(None) };
    let Some(bytes) = read_vault(dir)? else { return Ok(None) };
    let observed = hash(&bytes);
    if *observed.as_bytes() != expected {
        return Err(RecoveryError::BundleDigestMismatch {
            expected: hex32(&expected), observed: observed.to_hex(),
        });
    }
    Ok(Some(bytes))
}

// A generation can contain more than one decoder version. Inspect the same
// bytes during transfer admission and independent destination verification.
fn segment_versions(
    bytes: &[u8], digest: [u8; 32], first: u16, additional: &mut BTreeMap<[u8; 32], BTreeSet<u16>>,
) -> Result<(), RecoveryError> {
    let mut remaining = bytes;
    while !remaining.is_empty() {
        let (version, rest) = split_segment_frame(remaining)?;
        if version != first {
            additional.entry(digest).or_default().insert(version);
        }
        remaining = rest;
    }
    Ok(())
}

fn segment_entry(
    ctx: ContextId, seq: u64, member: bool, bytes: &[u8],
    additional: &mut BTreeMap<[u8; 32], BTreeSet<u16>>,
) -> Result<BundleSegmentEntry, RecoveryError> {
    let mut lanes = BTreeSet::new();
    if matches!(ctx, ContextId::CellFcst | ContextId::CellDec | ContextId::CellAud
        | ContextId::CellMeas | ContextId::CellEp)
    {
        lanes.insert("internal".into());
    }
    let format_version = split_segment_frame(bytes)?.0;
    let digest = *hash(bytes).as_bytes();
    segment_versions(bytes, digest, format_version, additional)?;
    Ok(BundleSegmentEntry {
        context: if member { format!("{MEMBER}{ctx}") } else { ctx.as_str().to_owned() },
        seq,
        format_version,
        digest,
        byte_len: bytes.len() as u64,
        lanes,
    })
}

#[derive(Default)]
struct SealedLedger {
    segments: Vec<BundleSegmentEntry>,
    additional_versions: BTreeMap<[u8; 32], BTreeSet<u16>>,
    receipts: Vec<BundleExternalReceipt>,
    omissions: Vec<BundleAbsenceEntry>,
    cut: RecoveryCut,
}

fn ledger_deltas(cut: &RecoveryCut) -> impl Iterator<Item = &DeltaRecord> {
    cut.batches.values().flatten().flat_map(|batch| &batch.deltas)
}

#[derive(Clone, Copy)]
enum LedgerSource {
    Primary,
    Backup,
}

impl LedgerSource {
    fn member_bytes(
        self, journal: &Path, cut: &RecoveryCut, ctx: ContextId, seq: u64, digest: Digest,
    ) -> Result<Vec<u8>, RecoveryError> {
        let path = journal.join(format!("segment-{digest}.seg"));
        match self {
            Self::Primary => {
                // A missing or damaged file can have a verified replacement.
                // A symlink or special file is never a permissible source.
                is_regular_present(&path)?;
                let history = cut.batches.get(&ctx)
                    .ok_or_else(|| RecoveryError::Io(format!("missing committed history for {ctx}")))?;
                LedgerStore::read_combiner_snapshot(journal, ctx, seq, digest, history)
                    .map_err(|e| RecoveryError::Io(e.to_string()))
            }
            // The backup promised the physical member. Do not reconstruct
            // missing evidence while checking, replaying or restoring it.
            Self::Backup => read_regular_bytes(&path),
        }
    }
}

fn sealed_ledger(
    data_dir: &Path, archive: Option<&ArchivedCut>, source: LedgerSource, include_retirements: bool,
) -> Result<SealedLedger, RecoveryError> {
    let Some(root) = check_real_subdir_chain(data_dir, &["ledger"])? else {
        if archive.is_some() {
            return Err(RecoveryError::Io("missing ledger for sealed anchor".into()));
        }
        return Ok(SealedLedger::default());
    };
    let cut = LedgerStore::read_recovery_cut(&root, archive.map(|a| &a.anchor))
        .map_err(|e| RecoveryError::Io(format!("cannot verify ledger cut: {e}")))?;
    inventory_ledger(&root, cut, source, include_retirements)
}

// The writer may still be running. A second file scan must match the exact
// generation and content that passed ledger recovery, including empty files.
fn inventory_ledger(
    root: &Path, mut cut: RecoveryCut, source: LedgerSource, include_retirements: bool,
) -> Result<SealedLedger, RecoveryError> {
    let mut segments = Vec::new();
    let mut additional_versions = BTreeMap::new();
    let mut receipts = Vec::new();
    let mut omissions = Vec::new();
    for ctx in ContextId::ALL_KNOWN {
        let dir = root.join(ctx.as_str());
        let expected = cut.generations.get(&ctx).copied();
        let changed = || RecoveryError::Io(format!("ledger generation changed during inventory for {ctx}"));
        if !is_real_dir_present(&dir)? {
            if expected.is_some() {
                return Err(changed());
            }
            continue;
        }
        let mut found = false;
        for path in sorted_dir_paths(&dir)? {
            let Some(seq) = parse_segment_gen(entry_utf8_name(&path)?, &path)? else { continue };
            let (latest, digest) = expected.filter(|(n, _)| seq <= *n).ok_or_else(changed)?;
            let bytes = read_regular_bytes(&path)?;
            if seq < latest {
                // A repair can leave a longer, differently classified
                // history behind. Never promote its records to live heads.
                let batches = match read_segment_for_context(ctx, &bytes) {
                    Ok(batches) => batches,
                    Err(_) if matches!(source, LedgerSource::Primary) => {
                        // Quarantined bytes stay at the source. Name the
                        // loss instead of sealing an undecodable segment.
                        omissions.push(BundleAbsenceEntry {
                            object_ref: format!("retired_segment:{ctx}#{seq}"),
                            reason: format!("unverified retired generation, digest {}", hash(&bytes)),
                        });
                        continue;
                    }
                    Err(e) => return Err(RecoveryError::Io(format!("invalid retained {ctx}#{seq}: {e}"))),
                };
                for delta in batches.into_iter().flat_map(|b| b.deltas) {
                    cut.retired_lanes.insert(delta.lane);
                    cut.retired_roots.extend(delta.cas_root);
                }
            }
            let entry = segment_entry(ctx, seq, false, &bytes, &mut additional_versions)?;
            if seq == latest {
                if &entry.digest != digest.as_bytes() {
                    return Err(changed());
                }
                found = true;
            }
            segments.push(entry);
            // Retirement is published before the generation it applies to.
            // A record left behind without that generation has no authority.
            let record = path.with_extension("retirement");
            if include_retirements && is_regular_present(&record)? {
                let bytes = read_regular_bytes(&record)?;
                if bytes.len() != 32 {
                    return Err(RecoveryError::Io(format!("invalid retirement record for {ctx} generation {seq}")));
                }
                receipts.push(BundleExternalReceipt {
                    receipt_id: format!("{RETIREMENT}{ctx}:{seq}"),
                    digest: *hash(&bytes).as_bytes(),
                });
            }
        }
        if expected.is_some() && !found {
            return Err(changed());
        }
    }
    for (&(ctx, seq), &digest) in &cut.snapshots {
        let bytes = source.member_bytes(&root.join("combiner"), &cut, ctx, seq, digest)?;
        let entry = segment_entry(ctx, seq, true, &bytes, &mut additional_versions)?;
        if entry.digest != *digest.as_bytes() {
            return Err(RecoveryError::BundleDigestMismatch {
                expected: digest.to_hex(), observed: hex32(&entry.digest),
            });
        }
        segments.push(entry);
    }
    for (name, digest) in &cut.decisions {
        receipts.push(BundleExternalReceipt {
            receipt_id: format!("{DECISION}{name}"), digest: *digest.as_bytes(),
        });
    }
    if let Some(digest) = cut.checkpoint {
        receipts.push(BundleExternalReceipt {
            receipt_id: CHECKPOINT.into(), digest: *digest.as_bytes(),
        });
    }
    Ok(SealedLedger { segments, additional_versions, receipts, omissions, cut })
}

/// Scan `<data_dir>` authority files (`ledger/`, `cas/`, `ops/forecast_vault.json`), seal a
/// canonical `FMT-ERB-1` `v2` frame, and persist it under `<data_dir>/erb/<erb_id>.erb`.
pub fn prepare_recovery_bundle(
    data_dir: &Path,
    input: PrepareBundleInput,
) -> Result<PreparedErbArtifact, RecoveryError> {
    prepare_recovery_bundle_with_projection(data_dir, input, None)
}

/// Seal the source projection's canonical digest into the original bundle
/// identity. Ledger-only callers can still prepare a cut without a projector.
pub fn prepare_recovery_bundle_with_projection(
    data_dir: &Path,
    input: PrepareBundleInput,
    projection_digest: Option<[u8; 32]>,
) -> Result<PreparedErbArtifact, RecoveryError> {
    prepare_recovery_bundle_checked(data_dir, input, projection_digest, None)
}

/// Validate private openings against the same CELL-FCST cut and vault bytes
/// used by the operation. An unbound file never supplies an opening.
pub type VaultCheck<'a> = dyn Fn(&[LedgerBatch], Option<&[u8]>) -> Result<(), String> + 'a;

/// A sealed commitment needs its private opening even if no projection uses it.
pub fn requires_forecast_vault(batches: &[LedgerBatch]) -> bool {
    batches.iter().flat_map(|b| &b.deltas).any(|d| d.kind == "forecast.commit")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ForecastRecovery {
    NotChecked,
    NotRequired,
    Verified,
    MissingVault,
    Unavailable,
}

/// Keep opening evidence separate from the format's byte and replay classes.
pub struct DestinationVerification {
    pub report: RecoveryVerificationReport,
    pub forecast_recovery: ForecastRecovery,
}

fn check_forecasts(
    check: Option<&VaultCheck<'_>>, cut: &RecoveryCut, vault: Option<&[u8]>,
) -> Result<(), RecoveryError> {
    if let Some(check) = check {
        let batches = cut.batches.get(&ContextId::CellFcst).map_or(&[][..], Vec::as_slice);
        check(batches, vault).map_err(RecoveryError::Io)?;
    }
    Ok(())
}

/// Apply the service's opening check before publishing a frame with a vault.
pub fn prepare_recovery_bundle_checked(
    data_dir: &Path,
    input: PrepareBundleInput,
    projection_digest: Option<[u8; 32]>,
    check_vault: Option<&VaultCheck<'_>>,
) -> Result<PreparedErbArtifact, RecoveryError> {
    prepare_recovery_bundle_with_registries(data_dir, input, projection_digest, check_vault, &BTreeMap::new())
}

/// Seal canonical registry bytes alongside the cut. Older callers can still
/// supply an epoch-only manifest, which cannot prove decoder content identity.
pub fn prepare_recovery_bundle_with_registries(
    data_dir: &Path,
    input: PrepareBundleInput,
    projection_digest: Option<[u8; 32]>,
    check_vault: Option<&VaultCheck<'_>>,
    registries: &BTreeMap<String, String>,
) -> Result<PreparedErbArtifact, RecoveryError> {
    prepare_recovery_bundle_with_policy(data_dir, input, projection_digest, check_vault, registries, None)
}

/// Seal the service's embedded policy files. A digest-only caller cannot
/// supply a substitute lock from the current working directory.
pub fn prepare_recovery_bundle_with_policy(
    data_dir: &Path,
    input: PrepareBundleInput,
    projection_digest: Option<[u8; 32]>,
    check_vault: Option<&VaultCheck<'_>>,
    registries: &BTreeMap<String, String>,
    stack_lock: Option<&[u8]>,
) -> Result<PreparedErbArtifact, RecoveryError> {
    prepare_recovery_bundle_with_admission(
        data_dir, input, projection_digest, check_vault, registries, stack_lock, |_, _, _| Ok(()),
    ).map(|(artifact, ())| artifact)
}

/// Check the caller's representation of the canonical cut before publishing
/// policy files or changing a manifest's destination label. Return the checked
/// value only after the manifest has been published durably.
pub fn prepare_recovery_bundle_with_admission<T>(
    data_dir: &Path,
    input: PrepareBundleInput,
    projection_digest: Option<[u8; 32]>,
    check_vault: Option<&VaultCheck<'_>>,
    registries: &BTreeMap<String, String>,
    stack_lock: Option<&[u8]>,
    admit: impl FnOnce(&str, &str, &EvidenceRecoveryBundle) -> Result<T, String>,
) -> Result<(PreparedErbArtifact, T), RecoveryError> {
    if let Some(bytes) = stack_lock {
        if bytes.is_empty() || bytes.len() > MAX_POLICY_FILE_BYTES {
            return Err(RecoveryError::Io("empty or oversized recovery stack lock".into()));
        }
        let observed = hash(bytes);
        if *observed.as_bytes() != input.stack_lock_digest {
            return Err(RecoveryError::BundleDigestMismatch {
                expected: hex32(&input.stack_lock_digest), observed: observed.to_hex(),
            });
        }
    }
    if !registries.is_empty() && (!registries.keys().eq(input.registry_epochs.keys())
        || registries.values().any(|s| s.is_empty() || s.len() > MAX_POLICY_FILE_BYTES))
    {
        return Err(RecoveryError::Io("incomplete or oversized recovery registry set".into()));
    }
    let archive = if anchor_number(&input.anchor_id).is_some() {
        Some(ArchivedCut::read(data_dir, &input.anchor_id, &input.world_id,
            input.anchor_digest, input.stack_lock_digest)?)
    } else {
        None
    };
    let SealedLedger { segments, receipts: mut external_receipts, omissions, cut, .. } =
        sealed_ledger(data_dir, archive.as_ref(), LedgerSource::Primary, true)?;
    let mut absence_list = input.absence_list;
    let mut tzif = None;
    if let Some(entry) = archive {
        // Use the same byte-pinned database as the publisher. Never relabel
        // today's zone file as evidence for a different historical release.
        let zones = pinned_chicago_zones().map_err(RecoveryError::Io)?;
        let snapshot = zones.snapshot();
        if snapshot.digest() == entry.anchor.tz_snapshot {
            let digest = *hash(CHICAGO_TZIF_BYTES).as_bytes();
            external_receipts.push(BundleExternalReceipt {
                receipt_id: format!("{TZIF_RECEIPT_PREFIX}{}", snapshot.release()), digest,
            });
            tzif = Some(digest);
        } else {
            absence_list.push(BundleAbsenceEntry {
                object_ref: TZ_SNAPSHOT.into(),
                reason: format!("unavailable sealed time zone snapshot {}", entry.anchor.tz_snapshot),
            });
        }
        external_receipts.push(BundleExternalReceipt {
            receipt_id: ANCHOR_RECEIPT.into(), digest: *hash(&entry.bytes).as_bytes(),
        });
        visit_forecast_inputs(data_dir, &input.world_id, &input.anchor_id, &cut, |receipt, _| {
            external_receipts.push(receipt);
            Ok(())
        })?;
    }
    if let Some(digest) = projection_digest {
        external_receipts.push(BundleExternalReceipt {
            receipt_id: PROJECTION_DIGEST_RECEIPT.into(), digest,
        });
    }
    let mut cas_objects = Vec::new();
    if let Some(chunks_dir) = check_real_subdir_chain(data_dir, &["cas", "chunks"])? {
        for path in sorted_dir_paths(&chunks_dir)? {
            let name = entry_utf8_name(&path)?;
            if name.starts_with('.') {
                continue;
            }
            let Some(stem) = name.strip_suffix(".chunk") else {
                continue;
            };
            let Some(expected_digest) = parse_hex32_lower(stem) else {
                return Err(RecoveryError::Io(format!("non-canonical chunk filename `{name}`")));
            };
            let bytes = read_regular_bytes(&path)?;
            let actual = *hash(&bytes).as_bytes();
            if actual != expected_digest {
                return Err(RecoveryError::BundleDigestMismatch {
                    expected: stem.to_owned(),
                    observed: hex32(&actual),
                });
            }
            cas_objects.push(BundleCasEntry {
                root_digest: expected_digest,
                byte_len: bytes.len() as u64,
                lanes: BTreeSet::new(),
            });
        }
    }

    if let Some(roots_dir) = check_real_subdir_chain(data_dir, &["cas", "roots"])? {
        for path in sorted_dir_paths(&roots_dir)? {
            let name = entry_utf8_name(&path)?;
            if name.starts_with('.') {
                continue;
            }
            let Some(stem) = name.strip_suffix(".root") else {
                continue;
            };
            if parse_hex32_lower(stem).is_none() {
                return Err(RecoveryError::Io(format!("non-canonical root filename `{name}`")));
            }
            let bytes = read_regular_bytes(&path)?;
            external_receipts.push(BundleExternalReceipt {
                receipt_id: format!("cas_root:{stem}"),
                digest: *hash(&bytes).as_bytes(),
            });
        }
    }

    if let Some(journal) = check_real_subdir_chain(data_dir, &["cas", "journal"])? {
        for path in sorted_dir_paths(&journal)? {
            let name = entry_utf8_name(&path)?;
            if name.starts_with('.') || !name.ends_with(".obseal") {
                continue;
            }
            let bytes = read_regular_bytes(&path)?;
            check_seal(name, &bytes)?;
            external_receipts.push(BundleExternalReceipt {
                receipt_id: format!("cas_seal:{name}"),
                digest: *hash(&bytes).as_bytes(),
            });
        }
    }

    let mut lane_tags = input.extra_lanes;
    lane_tags.extend(ledger_deltas(&cut).map(|delta| delta.lane.clone()));
    lane_tags.extend(cut.retired_lanes.iter().cloned());
    let blinding_vault_included = if input.include_blinding_vault && let Some(bytes) = read_vault(data_dir)? {
        check_forecasts(check_vault, &cut, Some(&bytes))?;
        lane_tags.insert("internal".into());
        external_receipts.push(BundleExternalReceipt {
            receipt_id: VAULT_RECEIPT.into(), digest: *hash(&bytes).as_bytes(),
        });
        true
    } else {
        false
    };

    if stack_lock.is_some() {
        external_receipts.push(BundleExternalReceipt {
            receipt_id: STACK_LOCK_RECEIPT.into(), digest: input.stack_lock_digest,
        });
    }
    for (name, text) in registries {
        external_receipts.push(BundleExternalReceipt {
            receipt_id: format!("{REGISTRY_RECEIPT}{name}"), digest: *hash(text.as_bytes()).as_bytes(),
        });
    }
    absence_list.extend(omissions);
    if segments.is_empty() && cas_objects.is_empty() && absence_list.is_empty() {
        absence_list.push(BundleAbsenceEntry {
            object_ref: "ledger:genesis-empty".into(),
            reason: "no durable segments or CAS objects committed yet at anchor cut".into(),
        });
    }

    let mut bundle = EvidenceRecoveryBundle {
        anchor_id: input.anchor_id,
        anchor_digest: input.anchor_digest,
        world_id: input.world_id,
        requested_class: input.requested_class,
        stack_lock_digest: input.stack_lock_digest,
        registry_epochs: input.registry_epochs,
        segments,
        cas_objects,
        external_receipts,
        absence_list,
        lane_tags,
        blinding_vault_included,
        failure_domain_id: input.failure_domain_id,
    }
    .with_computed_lane_join();
    for object_ref in referenced_cas_gaps(data_dir, &bundle, &cut, None)? {
        bundle.absence_list.push(BundleAbsenceEntry {
            object_ref,
            reason: "referenced by the sealed recovery cut but unavailable at preparation".into(),
        });
    }
    let bundle = bundle.canonicalized()?;

    let dig = bundle.bundle_digest()?;
    let bundle_digest_hex = hex32(&dig);
    let erb_id = bundle.erb_id()?;
    let admitted = admit(&erb_id, &bundle_digest_hex, &bundle).map_err(RecoveryError::Io)?;
    let filename = format!("{erb_id}.erb");
    // Filenames use a short id. Never overwrite a damaged frame or a
    // different full digest. Reuse a matching N-1 frame. Only the destination
    // label may change without changing the logical digest (FMT-ERB-1 v2).
    let (frame_bytes, preserve) = if let Some(erb_dir) = check_real_subdir_chain(data_dir, &["erb"])?
        && is_regular_present(&erb_dir.join(&filename))?
    {
        let mut saved = load_frame_in(&erb_dir, &bundle_digest_hex)?;
        if saved.bundle == bundle {
            (saved.frame_bytes, true)
        } else {
            saved.bundle.failure_domain_id.clone_from(&bundle.failure_domain_id);
            if saved.bundle != bundle {
                return Err(RecoveryError::Io("conflicting sealed recovery manifest".into()));
            }
            (bundle.encode_frame(ERB_CURRENT_VERSION)?, false)
        }
    } else {
        (bundle.encode_frame(ERB_CURRENT_VERSION)?, true)
    };
    ensure_real_dir(data_dir)?;
    if tzif.is_some() || stack_lock.is_some() || !registries.is_empty() {
        let ops = ensure_real_subdir(data_dir, &["ops"])?;
        if let Some(digest) = tzif {
            write_atomic(&ops.join(tzif_file(&digest)), CHICAGO_TZIF_BYTES, true)?;
        }
        if let Some(bytes) = stack_lock {
            write_atomic(&ops.join(stack_lock_file(&bundle.stack_lock_digest)), bytes, true)?;
        }
        for text in registries.values() {
            let path = ops.join(registry_file(hash(text.as_bytes()).as_bytes()));
            write_atomic(&path, text.as_bytes(), true)?;
        }
    }
    let bundle_path = ensure_real_subdir(data_dir, &["erb"])?.join(filename);
    flush_directory(data_dir)?;
    write_atomic(&bundle_path, &frame_bytes, preserve)?;

    Ok((PreparedErbArtifact {
        erb_id,
        bundle_digest_hex,
        bundle,
        frame_bytes,
        bundle_path,
    }, admitted))
}

/// Load a sealed `FMT-ERB-1` bundle from `<root_dir>/erb/` by `erb_` ID or full 64-hex `bundle_digest`.
pub fn load_bundle_by_id_or_digest(
    root_dir: &Path,
    id_or_digest: &str,
) -> Result<PreparedErbArtifact, RecoveryError> {
    let needle = id_or_digest.trim();
    let Some(erb_dir) = check_real_subdir_chain(root_dir, &["erb"])? else {
        return Err(RecoveryError::BundleNotFound(needle.to_owned()));
    };
    load_frame_in(&erb_dir, needle)
}

fn canonical_erb_id(id: &str) -> bool {
    id.len() == 20 && id.starts_with("erb_")
        && id[4..].bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

fn load_frame_in(erb_dir: &Path, needle: &str) -> Result<PreparedErbArtifact, RecoveryError> {
    // FMT-ERB-1 names the file with the first eight digest bytes. An
    // unrelated damaged cut must never prevent reading the selected one.
    let pinned = parse_hex32(needle);
    let id = if pinned.is_some() {
        format!("erb_{}", needle[..16].to_ascii_lowercase())
    } else if canonical_erb_id(needle) {
        needle.to_owned()
    } else {
        return Err(RecoveryError::BundleNotFound(needle.to_owned()));
    };
    let bundle_path = erb_dir.join(format!("{id}.erb"));
    if !is_regular_present(&bundle_path)? {
        // Preserve the misnamed-file diagnostic on a miss. Never accept
        // or decode an alternate file in place of the requested frame.
        if pinned.is_some() {
            for path in sorted_dir_paths(erb_dir)? {
                let name = entry_utf8_name(&path)?;
                if !name.starts_with('.') && name.strip_suffix(".erb").is_some_and(|s| !canonical_erb_id(s)) {
                    return Err(RecoveryError::BundleDigestMismatch {
                        expected: format!("{id}.erb"), observed: name.to_owned(),
                    });
                }
            }
        }
        return Err(RecoveryError::BundleNotFound(needle.to_owned()));
    }
    let frame_bytes = read_regular_bytes(&bundle_path)?;
    let (bundle, _) = EvidenceRecoveryBundle::decode_frame(&frame_bytes)?;
    let actual = bundle.bundle_digest()?;
    let bundle_digest_hex = hex32(&actual);
    let erb_id = format!("erb_{}", &bundle_digest_hex[..16]);
    if erb_id != id || pinned.is_some_and(|expected| expected != actual) {
        return Err(RecoveryError::BundleDigestMismatch {
            expected: needle.to_owned(),
            observed: if pinned.is_some() { bundle_digest_hex } else { erb_id },
        });
    }
    Ok(PreparedErbArtifact { erb_id, bundle_digest_hex, bundle, frame_bytes, bundle_path })
}

/// Copy immutable sealed authority artifacts (`ledger/`, `cas/`, `erb/`, and optional
/// `ops/forecast_vault.json` when included) to a separate failure-domain backup directory,
/// NEVER copying `projection/` or `idempotency/`, and verify at the destination (`BD-308`).
#[allow(clippy::too_many_arguments)]
pub fn backup_bundle_to_domain(
    source_data_dir: &Path,
    prepared: &PreparedErbArtifact,
    backup_dir: &Path,
    source_domain_id: &str,
    dest_domain_id: &str,
    live_segment_versions: &BTreeSet<u16>,
    available_registry_epochs: &BTreeMap<String, u64>,
) -> Result<RecoveryVerificationReport, RecoveryError> {
    backup_bundle_with_rebuild(
        source_data_dir, prepared, backup_dir, source_domain_id, dest_domain_id,
        live_segment_versions, available_registry_epochs, None,
    )
}

/// A byte transfer proves integrity only. A caller that also needs decode
/// supplies a genesis rebuild against the destination and the decoded frame.
pub type ProjectionRebuild<'a> = dyn Fn(&Path, &EvidenceRecoveryBundle) -> Result<[u8; 32], String> + 'a;

// One destination holds one ledger and one vault. Hold the directory itself
// across the emptiness check and publication so there is no lock file to copy.
fn lock_destination(dir: &Path) -> Result<HeldLock, RecoveryError> {
    let file = fs::File::open(dir)
        .map_err(|e| RecoveryError::Io(format!("open recovery directory {}: {e}", dir.display())))?;
    let lock = HeldLock::exclusive(file)
        .map_err(|e| RecoveryError::Io(format!("lock recovery directory {}: {e}", dir.display())))?;
    check_locked_directory(dir, &lock)?;
    Ok(lock)
}

fn lock_existing_backup(
    dir: &Path, sync: impl FnOnce(&Path) -> Result<(), RecoveryError>,
) -> Result<HeldLock, RecoveryError> {
    let lock = lock_destination(dir)?;
    // A previous mkdir can remain visible after its parent sync failed.
    // Persist the name before resuming or acknowledging this copy. Do not
    // recreate a destination that disappeared while acquiring the lock.
    if let Some(parent) = canonical_best_effort(dir)?.parent() {
        sync(parent)?;
    }
    check_locked_directory(dir, &lock)?;
    Ok(lock)
}

// The lock follows the open directory across a rename. Path-based I/O
// must still refer to that directory when we install or publish evidence.
fn check_locked_directory(dir: &Path, lock: &fs::File) -> Result<(), RecoveryError> {
    check_directory_identity(dir, lock, "locked recovery")
}

// Readers must not contend with the publisher or create files on a backup.
// Holding the directory open also keeps its inode from being reused.
fn pin_published_directory(dir: &Path) -> Result<fs::File, RecoveryError> {
    if !is_real_dir_present(dir)? {
        return Err(RecoveryError::Io(format!("missing recovery source {}", dir.display())));
    }
    let held = fs::File::open(dir)
        .map_err(|e| RecoveryError::Io(format!("open recovery directory {}: {e}", dir.display())))?;
    check_published_directory(dir, &held)?;
    Ok(held)
}

fn check_published_directory(dir: &Path, held: &fs::File) -> Result<(), RecoveryError> {
    check_directory_identity(dir, held, "selected recovery")?;
    if is_real_dir_present(&dir.join(PENDING_ERB))? {
        return Err(RecoveryError::Io("unpublished recovery requires a locked source and full digest".into()));
    }
    Ok(())
}

// The caller already decoded the frame and derived its canonical ID. Compare
// the wire bytes too, since different placement labels can share a digest.
fn check_published_frame(dir: &Path, id: &str, expected: &[u8]) -> Result<(), RecoveryError> {
    let Some(erb) = check_real_subdir_chain(dir, &["erb"])? else {
        return Err(RecoveryError::BundleNotFound(id.into()));
    };
    let path = erb.join(format!("{id}.erb"));
    if !is_regular_present(&path)? {
        return Err(RecoveryError::BundleNotFound(id.into()));
    }
    let current = read_regular_bytes(&path)?;
    if current != expected {
        return Err(RecoveryError::BundleDigestMismatch {
            expected: hash(expected).to_hex(), observed: hash(&current).to_hex(),
        });
    }
    Ok(())
}

pub(crate) fn check_directory_identity(dir: &Path, file: &fs::File, kind: &str) -> Result<(), RecoveryError> {
    let changed = || RecoveryError::Io(format!("{kind} directory changed: {}", dir.display()));
    let current = fs::symlink_metadata(dir).map_err(|_| changed())?;
    let held = file.metadata().map_err(|_| changed())?;
    if !current.is_dir() || !held.is_dir() {
        return Err(changed());
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if (current.dev(), current.ino()) != (held.dev(), held.ino()) {
            return Err(changed());
        }
    }
    Ok(())
}

fn flush_directory(dir: &Path) -> Result<(), RecoveryError> {
    OsDurableFs::new().flush_dir(dir, FlushMode::for_current_target())
        .map_err(|e| RecoveryError::Io(format!("flush directory {}: {e}", dir.display())))
}

// The only resume authority is the unpublished frame. Renaming its
// directory publishes it and consumes that authority in one operation.
const PENDING_ERB: &str = ".erb.pending";

fn occupied_backup() -> RecoveryError {
    RecoveryError::Io("backup destination is occupied by other data, use a fresh directory for a different cut".into())
}

#[cfg(unix)]
fn check_retained_metadata(path: &Path, private: bool) -> Result<(), RecoveryError> {
    use std::os::unix::fs::MetadataExt;
    let meta = fs::symlink_metadata(path)
        .map_err(|e| RecoveryError::Io(format!("inspect retained {}: {e}", path.display())))?;
    if !meta.is_file() || meta.nlink() != 1 || (private && meta.mode() & 0o7777 != 0o600) {
        return Err(RecoveryError::Io(format!("unsafe retained file {}", path.display())));
    }
    Ok(())
}

fn check_retained_file(path: &Path, expected: &[u8; 32], private: bool) -> Result<(), RecoveryError> {
    #[cfg(unix)]
    check_retained_metadata(path, private)?;
    let observed = hash(&read_regular_bytes(path)?);
    if observed.as_bytes() != expected {
        return Err(RecoveryError::BundleDigestMismatch { expected: hex32(expected), observed: observed.to_hex() });
    }
    Ok(())
}

fn check_pending_frame(pending: &Path, prepared: &PreparedErbArtifact) -> Result<(), RecoveryError> {
    let frame = pending.join(format!("{}.erb", prepared.erb_id));
    if !is_real_dir_present(pending)? || sorted_dir_paths(pending)?.as_slice() != std::slice::from_ref(&frame) {
        return Err(occupied_backup());
    }
    check_retained_file(&frame, hash(&prepared.frame_bytes).as_bytes(), false)
}

// A partial ledger cannot yet be opened for replay. Match every retained
// path directly to the seal. Only a retry with the primary can fill gaps.
fn check_unpublished_backup(
    dir: &Path, prepared: &PreparedErbArtifact,
) -> Result<Option<PathBuf>, RecoveryError> {
    let pending = dir.join(PENDING_ERB);
    check_pending_frame(&pending, prepared)?;
    let bundle = &prepared.bundle;
    let vault = dir.join("ops/forecast_vault.json");
    let mut files = BTreeMap::new();
    for s in &bundle.segments {
        let (_, parent, name) = segment_location(s)?;
        files.insert(dir.join("ledger").join(parent).join(name), s.digest);
    }
    for c in &bundle.cas_objects {
        files.insert(dir.join("cas/chunks").join(format!("{}.chunk", hex32(&c.root_digest))), c.root_digest);
    }
    for r in &bundle.external_receipts {
        let id = r.receipt_id.as_str();
        let path = if ledger_receipt(id) {
            let (parent, name) = ledger_receipt_location(id)?;
            dir.join("ledger").join(parent).join(name)
        } else if let Some((parent, name)) = cas_receipt_path(id)? {
            dir.join("cas").join(parent).join(name)
        } else if id == ANCHOR_RECEIPT && anchor_number(&bundle.anchor_id).is_some() {
            dir.join("ops").join(format!("{}.json", bundle.anchor_id))
        } else if let Some(input) = id.strip_prefix(FORECAST_INPUT).filter(|id| anchor_number(id).is_some()) {
            dir.join("ops").join(format!("{input}.json"))
        } else if let Some(name) = policy_file(id, &r.digest) {
            dir.join("ops").join(name)
        } else if id == VAULT_RECEIPT {
            vault.clone()
        } else if id == PROJECTION_DIGEST_RECEIPT {
            continue;
        } else {
            return Err(RecoveryError::Io(format!("unsupported unpublished receipt {id}")));
        };
        files.insert(path, r.digest);
    }
    // Empty CAS sections and an empty ledger are legitimate store layouts.
    let mut parents: BTreeSet<_> = ["ledger", "cas", "cas/chunks", "cas/roots", "cas/journal"]
        .map(|name| dir.join(name)).into_iter().collect();
    parents.extend(files.keys().filter_map(|p| p.parent().map(Path::to_owned)));
    let mut stack = vec![dir.to_owned()];
    while let Some(parent) = stack.pop() {
        for path in sorted_dir_paths(&parent)? {
            if path == pending {
                continue;
            }
            if parents.contains(&path) && is_real_dir_present(&path)? {
                stack.push(path);
            } else if let Some(expected) = files.remove(&path) {
                check_retained_file(&path, &expected, path == vault)?;
            } else {
                return Err(occupied_backup());
            }
        }
    }
    Ok(files.into_keys().next())
}

fn existing_backup(dir: &Path, prepared: &PreparedErbArtifact) -> Result<bool, RecoveryError> {
    let entries = sorted_dir_paths(dir)?;
    if entries.is_empty() {
        return Ok(false);
    }
    for entry in entries {
        let meta = fs::symlink_metadata(&entry)
            .map_err(|e| RecoveryError::Io(format!("inspect {}: {e}", entry.display())))?;
        if meta.file_type().is_symlink() {
            return Err(RecoveryError::Io(format!("refusing symlink {}", entry.display())));
        }
    }
    let pending = dir.join(PENDING_ERB);
    if is_real_dir_present(&pending)? {
        if is_real_dir_present(&dir.join("erb"))? {
            return Err(occupied_backup());
        }
        // Missing files will be supplied by the verified primary.
        let _missing = check_unpublished_backup(dir, prepared)?;
        return Ok(false);
    }
    match load_bundle_by_id_or_digest(dir, &prepared.erb_id) {
        Ok(saved) if saved.frame_bytes == prepared.frame_bytes => {
            // A retry can follow a successful rename but failed directory sync.
            flush_directory(dir)?;
            Ok(true)
        }
        Ok(_) | Err(RecoveryError::BundleNotFound(_)) => Err(occupied_backup()),
        Err(error) => Err(error),
    }
}

#[allow(clippy::too_many_arguments)]
pub fn backup_bundle_with_rebuild(
    source_data_dir: &Path,
    prepared: &PreparedErbArtifact,
    backup_dir: &Path,
    source_domain_id: &str,
    dest_domain_id: &str,
    live_segment_versions: &BTreeSet<u16>,
    available_registry_epochs: &BTreeMap<String, u64>,
    rebuild: Option<&ProjectionRebuild<'_>>,
) -> Result<RecoveryVerificationReport, RecoveryError> {
    backup_bundle_with_placement(
        source_data_dir, prepared, backup_dir, source_domain_id, dest_domain_id,
        live_segment_versions, available_registry_epochs, rebuild,
    ).map(|(report, _)| report)
}

/// Evaluate physical placement while holding the verified destination open.
/// The replay report alone compares logical domain names and file contents.
#[allow(clippy::too_many_arguments)]
pub fn backup_bundle_with_placement(
    source_data_dir: &Path,
    prepared: &PreparedErbArtifact,
    backup_dir: &Path,
    source_domain_id: &str,
    dest_domain_id: &str,
    live_segment_versions: &BTreeSet<u16>,
    available_registry_epochs: &BTreeMap<String, u64>,
    rebuild: Option<&ProjectionRebuild<'_>>,
) -> Result<(RecoveryVerificationReport, BackupPlacement), RecoveryError> {
    backup_bundle_with_openings(
        source_data_dir, prepared, backup_dir, source_domain_id, dest_domain_id,
        live_segment_versions, available_registry_epochs, rebuild, None,
    ).map(|(verified, placement)| (verified.report, placement))
}

/// Read-only preflight shared by the service and the copier. A missing
/// destination is fine. It must resolve outside the source and name a
/// different logical domain, even when a parent is an alias.
pub fn check_backup_destination(
    source: &Path, destination: &Path, source_domain: &str, destination_domain: &str,
) -> Result<(), RecoveryError> {
    if destination_domain.trim().is_empty() || source_domain.trim().is_empty()
        || destination_domain.trim() == source_domain.trim()
        || paths_overlap(&norm_dir_path(source)?, &norm_dir_path(destination)?)?
    {
        return Err(RecoveryError::SameFailureDomain);
    }
    is_real_dir_present(destination)?;
    Ok(())
}

/// Validate the installed cut and its openings under the same directory lock
/// on both the original copy and a retry against an existing destination.
#[allow(clippy::too_many_arguments)]
pub fn backup_bundle_with_openings(
    source_data_dir: &Path,
    prepared: &PreparedErbArtifact,
    backup_dir: &Path,
    source_domain_id: &str,
    dest_domain_id: &str,
    live_segment_versions: &BTreeSet<u16>,
    available_registry_epochs: &BTreeMap<String, u64>,
    rebuild: Option<&ProjectionRebuild<'_>>,
    check_vault: Option<&VaultCheck<'_>>,
) -> Result<(DestinationVerification, BackupPlacement), RecoveryError> {
    backup_bundle_with_report_check(
        source_data_dir, prepared, backup_dir, source_domain_id, dest_domain_id,
        live_segment_versions, available_registry_epochs, rebuild, check_vault, None,
    )
}

/// Check the expected report before installing any backup files. A published
/// copy is always verified in place, even if the primary has since changed.
#[allow(clippy::too_many_arguments)]
pub fn backup_bundle_with_report_check(
    source_data_dir: &Path,
    prepared: &PreparedErbArtifact,
    backup_dir: &Path,
    source_domain_id: &str,
    dest_domain_id: &str,
    live_segment_versions: &BTreeSet<u16>,
    available_registry_epochs: &BTreeMap<String, u64>,
    rebuild: Option<&ProjectionRebuild<'_>>,
    check_vault: Option<&VaultCheck<'_>>,
    report_check: Option<TransferReportCheck<'_>>,
) -> Result<(DestinationVerification, BackupPlacement), RecoveryError> {
    check_backup_destination(source_data_dir, backup_dir, source_domain_id, dest_domain_id)?;
    let norm_src = norm_dir_path(source_data_dir)?;
    let norm_backup = norm_dir_path(backup_dir)?;
    let (decoded, _) = EvidenceRecoveryBundle::decode_frame(&prepared.frame_bytes)?;
    let canon_id = decoded.erb_id()?;
    let canon_dig_hex = hex32(&decoded.bundle_digest()?);
    if prepared.erb_id != canon_id {
        return Err(RecoveryError::BundleDigestMismatch {
            expected: canon_id,
            observed: prepared.erb_id.clone(),
        });
    }
    if prepared.bundle_digest_hex != canon_dig_hex {
        return Err(RecoveryError::BundleDigestMismatch {
            expected: canon_dig_hex,
            observed: prepared.bundle_digest_hex.clone(),
        });
    }
    if prepared.bundle != decoded {
        let mut obs = prepared
            .bundle
            .bundle_digest()
            .map(|d| hex32(&d))
            .unwrap_or_else(|_| "<invalid-bundle>".to_owned());
        if obs == canon_dig_hex {
            obs.push_str(" (struct-mismatch)");
        }
        return Err(RecoveryError::BundleDigestMismatch {
            expected: canon_dig_hex,
            observed: obs,
        });
    }
    let verify = |lock: &fs::File| {
        check_locked_directory(&norm_backup, lock)?;
        let rebuilt = rebuild.and_then(|run| run(&norm_backup, &decoded).ok());
        let report = verify_recovery_evidence(
            &norm_backup, &prepared.frame_bytes, source_domain_id, dest_domain_id,
            live_segment_versions, available_registry_epochs, rebuilt, 0, check_vault,
        )?;
        let placement = BackupPlacement::observe(&norm_src, &norm_backup, lock, &decoded, dest_domain_id);
        check_locked_directory(&norm_backup, lock)?;
        Ok((report, placement))
    };
    // A retry must observe the original copy, even if the primary has moved
    // on or the destination is damaged. Never repair by overwriting evidence.
    let existing = if is_real_dir_present(&norm_backup)? {
        let lock = lock_existing_backup(&norm_backup, flush_directory)?;
        if existing_backup(&norm_backup, prepared)? {
            return verify(&lock);
        }
        Some(lock)
    } else {
        None
    };
    let transfer = SealedTransfer::read(&norm_src, &decoded, LedgerSource::Primary)?;
    transfer.check_report(report_check, source_domain_id, dest_domain_id,
        live_segment_versions, available_registry_epochs, 0)?;
    let guard = match existing {
        Some(lock) => lock,
        None => {
            check_backup_destination(&norm_src, &norm_backup, source_domain_id, dest_domain_id)?;
            ensure_real_dir(&norm_backup)?;
            let lock = lock_destination(&norm_backup)?;
            if existing_backup(&norm_backup, prepared)? {
                return verify(&lock);
            }
            lock
        }
    };
    install_backup(&norm_backup, &guard, transfer, prepared)?;
    verify(&guard)
}

// The caller holds the destination lock across installation and verification.
fn install_backup(
    dst: &Path, guard: &fs::File, transfer: SealedTransfer<'_>, prepared: &PreparedErbArtifact,
) -> Result<(), RecoveryError> {
    check_locked_directory(dst, guard)?;
    let pending = ensure_real_subdir(dst, &[PENDING_ERB])?;
    let frame = pending.join(format!("{}.erb", prepared.erb_id));
    write_atomic(&frame, &prepared.frame_bytes, true)?;
    flush_directory(dst)?;
    transfer.install(dst)?;
    check_locked_directory(dst, guard)?;
    check_pending_frame(&pending, prepared)?;
    if is_real_dir_present(&dst.join("erb"))? {
        return Err(occupied_backup());
    }
    fs::rename(&pending, dst.join("erb"))
        .map_err(|e| RecoveryError::Io(format!("publish recovery manifest: {e}")))?;
    flush_directory(dst)
}

fn ledger_receipt(id: &str) -> bool {
    id == CHECKPOINT || id.starts_with(DECISION) || id.starts_with(RETIREMENT)
}

fn segment_location(s: &BundleSegmentEntry) -> Result<(ContextId, &'static str, String), RecoveryError> {
    let member = s.context.strip_prefix(MEMBER);
    let context = member.unwrap_or(&s.context);
    let ctx = ContextId::parse(context).filter(|c| c.as_str() == context)
        .ok_or_else(|| RecoveryError::Io(format!("refusing non-canonical bundle segment context `{}`", s.context)))?;
    Ok(if member.is_some() {
        (ctx, "combiner", format!("segment-{}.seg", hex32(&s.digest)))
    } else {
        (ctx, ctx.as_str(), format!("gen-{:06}.seg", s.seq))
    })
}

fn ledger_receipt_location(id: &str) -> Result<(&'static str, String), RecoveryError> {
    if id == CHECKPOINT {
        return Ok(("", "combiner.heads".into()));
    }
    if let Some(name) = id.strip_prefix(DECISION) {
        let stem = name.strip_prefix("tx-").and_then(|s| s.strip_suffix(".commit"));
        if stem.and_then(parse_hex32_lower).is_none() {
            return Err(RecoveryError::Io("invalid ledger commit receipt".into()));
        }
        return Ok(("combiner", name.to_owned()));
    }
    if let Some((context, seq)) = id.strip_prefix(RETIREMENT).and_then(|s| s.split_once(':'))
        && let Some(ctx) = ContextId::parse(context)
        && let Ok(generation) = seq.parse::<u64>()
        && generation > 0 && id == format!("{RETIREMENT}{ctx}:{generation}")
    {
        return Ok((ctx.as_str(), format!("gen-{generation:06}.retirement")));
    }
    Err(RecoveryError::Io("invalid ledger retirement receipt".into()))
}

// Matching every listed hash is insufficient if another generation or
// unlisted commit would win on restart. Compare the complete replayable cut
// with the sealed inventory, including context, length, version and lanes.
fn verified_cut(
    dir: &Path, bundle: &EvidenceRecoveryBundle,
) -> Result<(RecoveryCut, Option<ArchivedCut>), RecoveryError> {
    verified_cut_from(dir, bundle, LedgerSource::Backup)
        .map(|(ledger, archive)| (ledger.cut, archive))
}

fn verified_cut_from(
    dir: &Path, bundle: &EvidenceRecoveryBundle, source: LedgerSource,
) -> Result<(SealedLedger, Option<ArchivedCut>), RecoveryError> {
    let archive = ArchivedCut::pinned(dir, bundle)?;
    // Older transfers copied the entire directory without sealing retirements.
    // Their loose records cannot authorize a rollback on the restored host.
    let include_retirements = matches!(source, LedgerSource::Primary)
        || bundle.external_receipts.iter().any(|r| r.receipt_id.starts_with(RETIREMENT));
    let mut actual = sealed_ledger(dir, archive.as_ref(), source, include_retirements)?;
    actual.segments.sort_by(|a, b| (&a.context, a.seq).cmp(&(&b.context, b.seq)));
    actual.receipts.sort_by(|a, b| a.receipt_id.cmp(&b.receipt_id));
    let expected = bundle.external_receipts.iter().filter(|r| ledger_receipt(&r.receipt_id));
    // Decoded absence entries are ordered by object_ref. The source digest
    // in the reason also has to match a loss recorded at preparation.
    let declared = |loss: &BundleAbsenceEntry| {
        bundle.absence_list.binary_search_by(|a| a.object_ref.cmp(&loss.object_ref))
            .is_ok_and(|i| bundle.absence_list.get(i) == Some(loss))
    };
    if actual.segments != bundle.segments || !actual.receipts.iter().eq(expected)
        || !actual.omissions.iter().all(declared)
    {
        return Err(RecoveryError::Io("ledger contents differ from the sealed recovery cut".into()));
    }
    // Segment metadata only gives the context's minimum classification.
    // Individual records can require additional lanes, even within one segment.
    if !actual.cut.retired_lanes.is_subset(&bundle.lane_tags)
        || ledger_deltas(&actual.cut).any(|delta| !bundle.lane_tags.contains(&delta.lane))
    {
        return Err(CodecError::InvalidField("lane_join").into());
    }
    Ok((actual, archive))
}

/// Read a context for disposable projection replay. This performs the same
/// recovery as opening the ledger without acquiring or creating a writer lock.
pub fn read_verified_bundle_context(
    dir: &Path, bundle: &EvidenceRecoveryBundle, context: ContextId,
) -> Result<Vec<LedgerBatch>, RecoveryError> {
    Ok(verified_cut(dir, bundle)?.0.batches.remove(&context).unwrap_or_default())
}

/// Recover all histories in a single pass so projection replay cannot mix cuts.
pub fn read_verified_bundle_histories(
    dir: &Path, bundle: &EvidenceRecoveryBundle,
) -> Result<BTreeMap<ContextId, Vec<LedgerBatch>>, RecoveryError> {
    Ok(verified_cut(dir, bundle)?.0.batches)
}

// Check every retained manifest, including objects outside ledger deltas.
// Track delta references separately to catch roots lost before preparation.
// Listed files lost after sealing already have their own inventory status.
fn referenced_cas_gaps(
    dir: &Path, bundle: &EvidenceRecoveryBundle, cut: &RecoveryCut,
    observed: Option<&DestinationInventory>,
) -> Result<BTreeSet<String>, RecoveryError> {
    let mut unlisted = cut.retired_roots.clone();
    unlisted.extend(ledger_deltas(cut).filter_map(|d| d.cas_root));
    let mut gaps = BTreeSet::new();
    let chunks: BTreeMap<_, _> = bundle.cas_objects.iter()
        .map(|c| (c.root_digest, c.byte_len)).collect();
    let chunks_dir = check_real_subdir_chain(dir, &["cas", "chunks"])?;
    for receipt in &bundle.external_receipts {
        let Some(root) = cas_receipt_root(&receipt.receipt_id)? else { continue };
        unlisted.remove(&root);
        let expected = &receipt.digest;
        if observed.is_some_and(|inv| inv.receipt_digests.get(&receipt.receipt_id) != Some(expected)) {
            continue;
        }
        let bytes = read_regular_bytes(&dir.join("cas/roots").join(format!("{root}.root")))?;
        let actual = hash(&bytes);
        if actual.as_bytes() != expected {
            return Err(RecoveryError::BundleDigestMismatch {
                expected: hex32(expected), observed: actual.to_hex(),
            });
        }
        let manifest = CasManifest::decode_frame(&bytes)?;
        if manifest.root != root {
            return Err(RecoveryError::BundleDigestMismatch {
                expected: root.to_hex(), observed: manifest.root.to_hex(),
            });
        }
        let mut available = true;
        for chunk in &manifest.chunks {
            let digest = chunk.digest.as_bytes();
            match chunks.get(digest) {
                None => {
                    gaps.insert(format!("cas_chunk:{}", chunk.digest));
                    available = false;
                }
                Some(&len) if len != u64::from(chunk.byte_len) => {
                    return Err(RecoveryError::Io(format!("wrong byte length for CAS chunk {}", chunk.digest)));
                }
                Some(_) if observed.is_some_and(|inv| inv.cas_digests.get(digest) != Some(digest)) => {
                    available = false;
                }
                Some(_) => {}
            }
        }
        if available {
            // Check the exact manifest whose receipt matched. Reopening the
            // store would rescan unrelated objects and fail on a lost journal
            // before we could report which seals are missing.
            let path = chunks_dir.as_deref().ok_or_else(|| {
                RecoveryError::Io(format!("missing chunk directory for CAS root {root}"))
            })?;
            verify_payload_in(&manifest, path)?;
        }
    }
    gaps.extend(unlisted.into_iter().map(|root| format!("cas_root:{root}")));
    for entry in &bundle.absence_list {
        gaps.remove(&entry.object_ref);
    }
    Ok(gaps)
}

/// Check a decoded manifest against the chunk files of one directory. Its frame
/// is already authenticated and the directory chain already checked.
fn verify_payload_in(manifest: &CasManifest, chunks_dir: &Path) -> Result<(), RecoveryError> {
    let fs = OsDurableFs::new();
    manifest.check_payload(
        |chunk| {
            let path = chunks_dir.join(format!("{}.chunk", chunk.digest));
            fs.read_bytes_bounded(&path, chunk.byte_len as usize)
                .map_err(|e| RecoveryError::Io(e.to_string()))
        },
        |_| Ok(()),
    )
}

fn check_cas_coverage(
    dir: &Path, bundle: &EvidenceRecoveryBundle, cut: &RecoveryCut, inv: &DestinationInventory,
) -> Result<(), RecoveryError> {
    if let Some(missing) = referenced_cas_gaps(dir, bundle, cut, Some(inv))?.first() {
        return Err(RecoveryError::Io(format!("unlisted ledger evidence {missing}")));
    }
    Ok(())
}

fn valid_seal_name(name: &str) -> bool {
    name.strip_prefix("obseal_").and_then(|s| s.strip_suffix(".obseal"))
        .and_then(|s| s.parse::<u64>().ok())
        .is_some_and(|n| n < u64::MAX && name == format!("obseal_{n:08}.obseal"))
}

fn check_seal(name: &str, bytes: &[u8]) -> Result<(), RecoveryError> {
    let record = ObSealRecord::decode_frame(bytes)?;
    if !valid_seal_name(name) || name != format!("{}.obseal", record.obligation_id) {
        return Err(RecoveryError::Io(format!("invalid CAS journal filename {name}")));
    }
    Ok(())
}

fn cas_receipt_root(id: &str) -> Result<Option<Digest>, RecoveryError> {
    let Some(stem) = id.strip_prefix("cas_root:") else { return Ok(None) };
    Digest::parse_hex(stem).map(Some).map_err(|_| {
        RecoveryError::Io(format!("refusing non-canonical bundle cas_root receipt `{id}`"))
    })
}

fn cas_receipt_path(id: &str) -> Result<Option<(&'static str, String)>, RecoveryError> {
    if let Some(root) = cas_receipt_root(id)? {
        return Ok(Some(("roots", format!("{root}.root"))));
    }
    if let Some(name) = id.strip_prefix("cas_seal:") {
        if !valid_seal_name(name) {
            return Err(RecoveryError::Io(format!("invalid CAS journal receipt {id}")));
        }
        return Ok(Some(("journal", name.to_owned())));
    }
    Ok(None)
}

// Resolve the source before the first destination write.
struct SealedTransfer<'a> {
    src: &'a Path,
    bundle: &'a EvidenceRecoveryBundle,
    source: LedgerSource,
    ledger: SealedLedger,
    archive: Option<ArchivedCut>,
    vault: Option<Vec<u8>>,
    sections: Vec<&'static str>,
    cas: DestinationInventory,
}

impl<'a> SealedTransfer<'a> {
    fn read(src: &'a Path, bundle: &'a EvidenceRecoveryBundle, source: LedgerSource) -> Result<Self, RecoveryError> {
        if !is_real_dir_present(src)? {
            return Err(RecoveryError::Io(format!("missing recovery source {}", src.display())));
        }
        // Keep empty store directories and reject unsafe entries even when
        // they are outside the seal. Only inventoried files will be copied.
        let mut sections = Vec::new();
        for section in ["chunks", "roots", "journal"] {
            let Some(dir) = check_real_subdir_chain(src, &["cas", section])? else { continue };
            for path in sorted_dir_paths(&dir)? {
                if is_regular_present(&path)? {
                    entry_utf8_name(&path)?;
                }
            }
            sections.push(section);
        }
        let (ledger, archive) = verified_cut_from(src, bundle, source)?;
        check_forecast_inputs(src, bundle, &ledger.cut, None)?;
        let vault = verified_vault(src, bundle)?;
        let cas = preflight_objects(src, bundle, &ledger.cut, archive.as_ref())?;
        // Absences declared at preparation are part of the cut. Losing a
        // promised file afterwards must not freeze a new incomplete backup.
        // Only a published backup permits partial restore after such loss.
        if matches!(source, LedgerSource::Primary) || is_real_dir_present(&src.join(PENDING_ERB))? {
            if vault.is_none() && vault_digest(bundle)?.is_some() {
                return Err(RecoveryError::Io(format!("missing sealed {VAULT_RECEIPT}")));
            }
            for chunk in &bundle.cas_objects {
                if !cas.cas_digests.contains_key(&chunk.root_digest) {
                    return Err(RecoveryError::Io(format!("missing sealed CAS chunk {}", hex32(&chunk.root_digest))));
                }
            }
            for r in &bundle.external_receipts {
                if (policy_file(&r.receipt_id, &r.digest).is_some() || cas_receipt_path(&r.receipt_id)?.is_some())
                    && !cas.receipt_digests.contains_key(&r.receipt_id)
                {
                    return Err(RecoveryError::Io(format!("missing sealed {}", r.receipt_id)));
                }
            }
        }
        Ok(Self { src, bundle, source, ledger, archive, vault, sections, cas })
    }

    fn check_report(
        &self, admission: Option<TransferReportCheck<'_>>, source: &str, destination: &str,
        versions: &BTreeSet<u16>, epochs: &BTreeMap<String, u64>, ignored: usize,
    ) -> Result<(), RecoveryError> {
        let Some(admission) = admission else { return Ok(()) };
        let preview = self.preview_report(replay_inventory(
            source, destination, versions, epochs, ProjectionReplay::Rebuilt(admission.replay_digest), ignored,
        ))?;
        (admission.check)(&preview).map_err(RecoveryError::Io)
    }

    // Forecast inputs, the anchor and the ledger have already passed exact
    // receipt checks. For objects that can be absent, count only bytes we
    // actually verified. Never use this preview as evidence of installation.
    fn preview_report(&self, mut inv: DestinationInventory) -> Result<RecoveryVerificationReport, RecoveryError> {
        inv.cas_digests.clone_from(&self.cas.cas_digests);
        inv.receipt_digests.clone_from(&self.cas.receipt_digests);
        inv.additional_segment_versions.clone_from(&self.ledger.additional_versions);
        for s in &self.ledger.segments {
            inv.segment_digests.insert((s.context.clone(), s.seq), s.digest);
        }
        for r in self.ledger.receipts.iter().chain(self.bundle.external_receipts.iter()
            .filter(|r| r.receipt_id.starts_with(FORECAST_INPUT)))
        {
            inv.receipt_digests.insert(r.receipt_id.clone(), r.digest);
        }
        if let Some(anchor) = &self.archive {
            inv.receipt_digests.insert(ANCHOR_RECEIPT.into(), *hash(&anchor.bytes).as_bytes());
        }
        if let Some(vault) = &self.vault {
            inv.blinding_vault_present = true;
            inv.receipt_digests.insert(VAULT_RECEIPT.into(), *hash(vault).as_bytes());
        }
        Ok(evaluate_replay_classes(self.bundle, &inv)?)
    }

    fn install(self, dst: &Path) -> Result<(), RecoveryError> {
        let Self { src, bundle, source, ledger, archive, vault, sections, cas } = self;
        let cut = ledger.cut;
        if let Some(entry) = archive {
            entry.install(dst)?;
        }
        check_forecast_inputs(src, bundle, &cut, Some(dst))?;
        copy_sealed_ledger(src, dst, bundle, &cut, source)?;
        drop(cut);
        copy_sealed_objects(src, dst, &sections, &cas)?;
        let has_vault = vault.is_some();
        if let Some(bytes) = vault {
            install_vault(dst, &bytes)?;
        }
        // Recheck the exact set we read, including on a partial restore.
        // Neither a later repair nor a new loss may change it mid-transfer.
        let (installed_cut, installed_anchor) = verified_cut(dst, bundle)?;
        check_forecast_inputs(dst, bundle, &installed_cut, None)?;
        let installed = preflight_objects(dst, bundle, &installed_cut, installed_anchor.as_ref())?;
        if installed.cas_digests != cas.cas_digests || installed.receipt_digests != cas.receipt_digests
            || verified_vault(dst, bundle)?.is_some() != has_vault
        {
            return Err(RecoveryError::Io("recovery inventory changed during transfer".into()));
        }
        // File publishers flush their immediate directories. Both backup
        // and restore must persist the intermediate names before making
        // the manifest visible, including when resuming an interrupted copy.
        for name in ["ledger", "cas"] {
            if let Some(dir) = check_real_subdir_chain(dst, &[name])? {
                flush_directory(&dir)?;
            }
        }
        flush_directory(dst)
    }
}

fn copy_sealed_objects(
    src: &Path, dst: &Path, sections: &[&str], cas: &DestinationInventory,
) -> Result<(), RecoveryError> {
    let copy = |from: &Path, to: &Path, name: &str, expected: &[u8; 32]| {
        let bytes = read_regular_bytes(&from.join(name))?;
        let actual = hash(&bytes);
        if actual.as_bytes() != expected {
            return Err(RecoveryError::BundleDigestMismatch {
                expected: hex32(expected), observed: actual.to_hex(),
            });
        }
        write_atomic(&to.join(name), &bytes, true)
    };
    for (id, digest) in &cas.receipt_digests {
        if let Some(name) = policy_file(id, digest) {
            let from = check_real_subdir_chain(src, &["ops"])?
                .ok_or_else(|| RecoveryError::Io(format!("missing sealed {id}")))?;
            copy(&from, &ensure_real_subdir(dst, &["ops"])?, &name, digest)?;
        }
    }
    for &section in sections {
        let from = check_real_subdir_chain(src, &["cas", section])?
            .ok_or_else(|| RecoveryError::Io(format!("missing CAS directory {section}")))?;
        let to = ensure_real_subdir(dst, &["cas", section])?;
        if section == "chunks" {
            for digest in cas.cas_digests.keys() {
                copy(&from, &to, &format!("{}.chunk", hex32(digest)), digest)?;
            }
        } else {
            for (id, digest) in &cas.receipt_digests {
                if let Some((parent, name)) = cas_receipt_path(id)? && parent == section {
                    copy(&from, &to, &name, digest)?;
                }
            }
        }
    }
    Ok(())
}

// Verification reports absent objects separately from changed bytes. Restore
// can still recover a partial inventory, but must never install known bad bytes.
fn inventory_objects(
    dir: &Path, bundle: &EvidenceRecoveryBundle, inv: &mut DestinationInventory,
) -> Result<Option<Digest>, RecoveryError> {
    let mut snapshot = None;
    if let Some(chunks) = check_real_subdir_chain(dir, &["cas", "chunks"])? {
        for c in &bundle.cas_objects {
            let path = chunks.join(format!("{}.chunk", hex32(&c.root_digest)));
            if is_regular_present(&path)? {
                let bytes = read_regular_bytes(&path)?;
                let actual = *hash(&bytes).as_bytes();
                if actual == c.root_digest && bytes.len() as u64 != c.byte_len {
                    return Err(RecoveryError::Io(format!("wrong byte length for CAS chunk {}", hex32(&actual))));
                }
                inv.cas_digests.insert(c.root_digest, actual);
            }
        }
    }
    let roots = check_real_subdir_chain(dir, &["cas", "roots"])?;
    let journal = check_real_subdir_chain(dir, &["cas", "journal"])?;
    for entry in &bundle.external_receipts {
        if let Some(file) = policy_file(&entry.receipt_id, &entry.digest) {
            if let Some(name) = entry.receipt_id.strip_prefix(REGISTRY_RECEIPT)
                && !bundle.registry_epochs.contains_key(name)
            {
                return Err(RecoveryError::Io("registry receipt lacks its declared epoch".into()));
            }
            if let Some(ops) = check_real_subdir_chain(dir, &["ops"])? {
                let path = ops.join(file);
                if is_regular_present(&path)? {
                    let bytes = read_regular_bytes(&path)?;
                    let digest = *hash(&bytes).as_bytes();
                    // Decode only the actual archived file. Changed bytes
                    // keep the evaluator's named receipt digest failure.
                    if digest == entry.digest
                        && let Some(release) = entry.receipt_id.strip_prefix(TZIF_RECEIPT_PREFIX)
                    {
                        let zones = ZoneDatabase::from_tzif(release, "America/Chicago", &bytes, Digest::from_bytes(digest))
                            .map_err(|e| RecoveryError::Io(format!("invalid archived TZif: {e}")))?;
                        snapshot = Some(zones.snapshot().digest());
                    }
                    inv.receipt_digests.insert(entry.receipt_id.clone(), digest);
                }
            }
            continue;
        }
        let Some((section, name)) = cas_receipt_path(&entry.receipt_id)? else { continue };
        let parent = if section == "roots" { &roots } else { &journal };
        if let Some(parent) = parent {
            let path = parent.join(&name);
            if is_regular_present(&path)? {
                let bytes = read_regular_bytes(&path)?;
                let digest = *hash(&bytes).as_bytes();
                // A historical seal can outlive its object. Check its identity
                // even when there is no complete root to open the store for.
                if section == "journal" && digest == entry.digest {
                    check_seal(&name, &bytes)?;
                }
                inv.receipt_digests.insert(entry.receipt_id.clone(), digest);
            }
        }
    }
    Ok(snapshot)
}

fn check_snapshot(snapshot: Option<Digest>, archive: Option<&ArchivedCut>) -> Result<(), RecoveryError> {
    if let Some(actual) = snapshot
        && archive.map(|a| a.anchor.tz_snapshot) != Some(actual)
    {
        return Err(RecoveryError::Io("archived TZif disagrees with sealed anchor snapshot".into()));
    }
    Ok(())
}

fn preflight_objects(
    dir: &Path, bundle: &EvidenceRecoveryBundle, cut: &RecoveryCut, archive: Option<&ArchivedCut>,
) -> Result<DestinationInventory, RecoveryError> {
    let mut inv = DestinationInventory::default();
    check_snapshot(inventory_objects(dir, bundle, &mut inv)?, archive)?;
    let chunks = inv.cas_digests.iter();
    let roots = bundle.external_receipts.iter().filter_map(|r| {
        inv.receipt_digests.get(&r.receipt_id).map(|observed| (&r.digest, observed))
    });
    for (expected, observed) in chunks.chain(roots) {
        if observed != expected {
            return Err(RecoveryError::BundleDigestMismatch {
                expected: hex32(expected), observed: hex32(observed),
            });
        }
    }
    check_cas_coverage(dir, bundle, cut, &inv)?;
    Ok(inv)
}

/// Evidence supplied by the destination projector. A success flag alone can
/// only satisfy older bundles with no sealed reference digest.
#[derive(Clone, Copy, Debug)]
pub enum ProjectionReplay {
    Skipped,
    RebuiltWithoutDigest,
    Rebuilt([u8; 32]),
}

impl From<bool> for ProjectionReplay {
    fn from(rebuilt: bool) -> Self {
        if rebuilt { Self::RebuiltWithoutDigest } else { Self::Skipped }
    }
}

impl From<Option<[u8; 32]>> for ProjectionReplay {
    fn from(digest: Option<[u8; 32]>) -> Self {
        digest.map_or(Self::Skipped, Self::Rebuilt)
    }
}

fn replay_inventory(
    source: &str, destination: &str, versions: &BTreeSet<u16>, epochs: &BTreeMap<String, u64>,
    replay: ProjectionReplay, ignored: usize,
) -> DestinationInventory {
    DestinationInventory {
        destination_domain_id: destination.to_owned(),
        source_domain_id: source.to_owned(),
        live_segment_versions: versions.clone(),
        available_registry_epochs: epochs.clone(),
        projections_rebuilt_from_genesis: !matches!(replay, ProjectionReplay::Skipped),
        rebuilt_projection_digest: match replay {
            ProjectionReplay::Rebuilt(digest) => Some(digest),
            _ => None,
        },
        copied_projections_ignored: ignored,
        ..DestinationInventory::default()
    }
}

/// Verify an `FMT-ERB-1` bundle against actual bytes present on disk at `dest_dir` (`BD-308`).
#[allow(clippy::too_many_arguments)]
pub fn verify_bundle_at_destination(
    dest_dir: &Path,
    frame_bytes: &[u8],
    source_domain_id: &str,
    dest_domain_id: &str,
    live_segment_versions: &BTreeSet<u16>,
    available_registry_epochs: &BTreeMap<String, u64>,
    replay: impl Into<ProjectionReplay>,
    copied_projections_ignored: usize,
) -> Result<RecoveryVerificationReport, RecoveryError> {
    verify_bundle_at_destination_checked(
        dest_dir, frame_bytes, source_domain_id, dest_domain_id, live_segment_versions,
        available_registry_epochs, replay, copied_projections_ignored, None,
    )
}

/// Check that a byte-complete backup can open its forecasts, including when
/// the requested replay class does not require a projection rebuild.
#[allow(clippy::too_many_arguments)]
pub fn verify_bundle_at_destination_checked(
    dest_dir: &Path,
    frame_bytes: &[u8],
    source_domain_id: &str,
    dest_domain_id: &str,
    live_segment_versions: &BTreeSet<u16>,
    available_registry_epochs: &BTreeMap<String, u64>,
    replay: impl Into<ProjectionReplay>,
    copied_projections_ignored: usize,
    check_vault: Option<&VaultCheck<'_>>,
) -> Result<RecoveryVerificationReport, RecoveryError> {
    verify_recovery_evidence(
        dest_dir, frame_bytes, source_domain_id, dest_domain_id, live_segment_versions,
        available_registry_epochs, replay, copied_projections_ignored, check_vault,
    ).map(|verified| verified.report)
}

/// Evaluate forecast availability even on a partial inventory. Never use a
/// loose vault, an unauthenticated ledger cut or bytes that failed integrity.
#[allow(clippy::too_many_arguments)]
pub fn verify_recovery_evidence(
    dest_dir: &Path,
    frame_bytes: &[u8],
    source_domain_id: &str,
    dest_domain_id: &str,
    live_segment_versions: &BTreeSet<u16>,
    available_registry_epochs: &BTreeMap<String, u64>,
    replay: impl Into<ProjectionReplay>,
    copied_projections_ignored: usize,
    check_vault: Option<&VaultCheck<'_>>,
) -> Result<DestinationVerification, RecoveryError> {
    let (bundle, _) = EvidenceRecoveryBundle::decode_frame(frame_bytes)?;
    let directory = pin_published_directory(dest_dir)?;
    let id = bundle.erb_id()?;
    if check_vault.is_some() {
        check_published_frame(dest_dir, &id, frame_bytes)?;
    }
    let replay = replay.into();
    let inventory = || replay_inventory(source_domain_id, dest_domain_id, live_segment_versions,
        available_registry_epochs, replay, copied_projections_ignored);
    let mut before = inventory();
    let mut verified = inspect_destination(dest_dir, &bundle, &mut before, check_vault)?;
    if check_vault.is_some() && verified.forecast_recovery != ForecastRecovery::NotChecked {
        check_published_directory(dest_dir, &directory)?;
        // The opening check may take long enough for a transfer to change.
        // A directory lock protects the publisher, not every file inside it.
        // Reobserve the cut once without running the private check again.
        let mut after = inventory();
        let current = inspect_destination(dest_dir, &bundle, &mut after, None)?;
        if after.segment_digests != before.segment_digests || after.cas_digests != before.cas_digests
            || after.receipt_digests != before.receipt_digests
        {
            // Preserve named losses and digest failures. A newly available
            // object was never checked with these openings and needs a retry.
            if after.segment_digests.keys().any(|k| !before.segment_digests.contains_key(k))
                || after.cas_digests.keys().any(|k| !before.cas_digests.contains_key(k))
                || after.receipt_digests.keys().any(|k| !before.receipt_digests.contains_key(k))
            {
                return Err(RecoveryError::Io("recovery evidence appeared during forecast verification, retry".into()));
            }
            verified = current;
            verified.forecast_recovery = ForecastRecovery::Unavailable;
        }
    }
    // A caller can retain the frame in memory after the on-disk copy has
    // disappeared or changed. Re-read it after replay and inventory checks.
    check_published_frame(dest_dir, &id, frame_bytes)?;
    check_published_directory(dest_dir, &directory)?;
    Ok(verified)
}

fn inspect_destination(
    dest_dir: &Path, bundle: &EvidenceRecoveryBundle, inv: &mut DestinationInventory,
    check_vault: Option<&VaultCheck<'_>>,
) -> Result<DestinationVerification, RecoveryError> {
    let expected_vault = vault_digest(bundle)?;
    let vault = if expected_vault.is_some() { read_vault(dest_dir)? } else { None };
    // A matching digest says nothing about who else can read or replace the
    // private openings. Check both before and after the opening callback.
    #[cfg(unix)]
    if vault.is_some() {
        check_retained_metadata(&dest_dir.join("ops/forecast_vault.json"), true)?;
    }
    let observed_vault = vault.as_deref().map(|bytes| *hash(bytes).as_bytes());
    inv.blinding_vault_present = expected_vault.is_some() && observed_vault == expected_vault;

    if let Some(digest) = observed_vault {
        inv.receipt_digests.insert(VAULT_RECEIPT.into(), digest);
    }
    let archive = archive_receipt(bundle)?;
    if archive.is_some() && let Some(bytes) = read_archive(dest_dir, &bundle.anchor_id)? {
        inv.receipt_digests.insert(ANCHOR_RECEIPT.into(), *hash(&bytes).as_bytes());
    }
    let ledger_dir = check_real_subdir_chain(dest_dir, &["ledger"])?;
    for s in &bundle.segments {
        let (_, dir, name) = segment_location(s)?;
        if let Some(ref ldir) = ledger_dir
            && let Some(cdir) = check_real_subdir_chain(ldir, &[dir])?
        {
            let p = cdir.join(name);
            if is_regular_present(&p)? {
                let bytes = read_regular_bytes(&p)?;
                let digest = *hash(&bytes).as_bytes();
                inv.segment_digests.insert((s.context.clone(), s.seq), digest);
                // Keep digest mismatches as integrity failures. Only inspect
                // decoder requirements in bytes authenticated by this entry.
                if digest == s.digest {
                    segment_versions(&bytes, digest, s.format_version, &mut inv.additional_segment_versions)?;
                }
            }
        }
    }

    let snapshot = inventory_objects(dest_dir, bundle, inv)?;
    let mut inputs_present = true;
    for r in &bundle.external_receipts {
        if let Some(id) = r.receipt_id.strip_prefix(FORECAST_INPUT) {
            if let Some(bytes) = read_archive(dest_dir, id)? {
                inv.receipt_digests.insert(r.receipt_id.clone(), *hash(&bytes).as_bytes());
            } else {
                inputs_present = false;
            }
        }
        if ledger_receipt(&r.receipt_id) {
            let (dir, name) = ledger_receipt_location(&r.receipt_id)?;
            if let Some(ref ldir) = ledger_dir
                && let Some(parent) = check_real_subdir_chain(ldir, &[dir])?
                && is_regular_present(&parent.join(&name))?
            {
                let bytes = read_regular_bytes(&parent.join(name))?;
                inv.receipt_digests.insert(r.receipt_id.clone(), *hash(&bytes).as_bytes());
            }
        }
    }

    let report = evaluate_replay_classes(bundle, inv)?;
    let mut forecast_recovery = ForecastRecovery::NotChecked;
    // Preserve the evaluator's named Partial/NotMet report when an expected
    // file is missing or damaged. Otherwise require an exact restart as well.
    if archive.is_none_or(|r| inv.receipt_digests.get(ANCHOR_RECEIPT) == Some(&r.digest))
        && bundle.segments.iter().all(|s| inv.segment_digests.get(&(s.context.clone(), s.seq)) == Some(&s.digest))
        && bundle.external_receipts.iter().filter(|r| ledger_receipt(&r.receipt_id))
            .all(|r| inv.receipt_digests.get(&r.receipt_id) == Some(&r.digest))
    {
        let (cut, pinned) = verified_cut(dest_dir, bundle)?;
        check_snapshot(snapshot, pinned.as_ref())?;
        // Preserve the evaluator's precise receipt and digest failures.
        let integrity = &report.class_statuses[&ReplayClass::Integrity];
        if !matches!(integrity, ReplayClassStatus::NotMet { .. }) {
            check_cas_coverage(dest_dir, bundle, &cut, inv)?;
            if !inputs_present {
                forecast_recovery = ForecastRecovery::Unavailable;
            } else {
                check_forecast_inputs(dest_dir, bundle, &cut, None)?;
                if let Some(check) = check_vault {
                    let batches = cut.batches.get(&ContextId::CellFcst).map_or(&[][..], Vec::as_slice);
                    let required = requires_forecast_vault(batches);
                    forecast_recovery = match check(batches, vault.as_deref()) {
                        Err(e) if matches!(integrity, ReplayClassStatus::Met) => return Err(RecoveryError::Io(e)),
                        _ if required && vault.is_none() => ForecastRecovery::MissingVault,
                        Err(_) => ForecastRecovery::Unavailable,
                        Ok(()) if required => ForecastRecovery::Verified,
                        Ok(()) => ForecastRecovery::NotRequired,
                    };
                }
            }
        }
    }
    Ok(DestinationVerification { report, forecast_recovery })
}

/// A manifest selected for restore. The admin can inspect its world and
/// projection cut before installation. Only a full digest can select an
/// unpublished transfer, and its publisher must no longer hold the lock.
pub struct RestoreSource {
    dir: PathBuf,
    artifact: PreparedErbArtifact,
    directory: SourceDirectory,
}

/// A published source is only held open. An unpublished one is also locked
/// against its publisher.
enum SourceDirectory {
    Published(fs::File),
    Unpublished(HeldLock),
}

/// Admission for consumers that must represent a transfer outcome. The
/// digest describes the source cut. Destination replay is still independent.
pub struct TransferReportCheck<'a> {
    pub replay_digest: [u8; 32],
    pub check: &'a dyn Fn(&RecoveryVerificationReport) -> Result<(), String>,
}

pub type RestoreReportCheck<'a> = TransferReportCheck<'a>;

impl RestoreSource {
    pub fn open(dir: &Path, id_or_digest: &str) -> Result<Self, RecoveryError> {
        let dir = norm_dir_path(dir)?;
        let needle = id_or_digest.trim();
        let Some(pending) = check_real_subdir_chain(&dir, &[PENDING_ERB])? else {
            let directory = pin_published_directory(&dir)?;
            let artifact = load_bundle_by_id_or_digest(&dir, needle)?;
            check_published_directory(&dir, &directory)?;
            return Ok(Self { dir, artifact, directory: SourceDirectory::Published(directory) });
        };
        if parse_hex32(needle).is_none() {
            return Err(RecoveryError::Io("unpublished recovery requires the full bundle digest".into()));
        }
        let lock = lock_destination(&dir)?;
        if is_real_dir_present(&dir.join("erb"))? || !is_real_dir_present(&pending)? {
            return Err(occupied_backup());
        }
        let artifact = load_frame_in(&pending, needle)?;
        check_pending_frame(&pending, &artifact)?;
        check_locked_directory(&dir, &lock)?;
        Ok(Self { dir, artifact, directory: SourceDirectory::Unpublished(lock) })
    }

    pub fn artifact(&self) -> &PreparedErbArtifact {
        &self.artifact
    }

    pub fn is_unpublished(&self) -> bool {
        matches!(self.directory, SourceDirectory::Unpublished(_))
    }

    /// Keep the source read-only. A missing file in a staged transfer must
    /// never be interpreted as a recoverable loss from a published backup.
    #[allow(clippy::too_many_arguments)]
    pub fn restore_to_empty_host<F, T>(
        &self, target_dir: &Path, source_domain_id: &str, dest_domain_id: &str,
        live_segment_versions: &BTreeSet<u16>, available_registry_epochs: &BTreeMap<String, u64>,
        check_vault: Option<&VaultCheck<'_>>, rebuild_projections: F,
    ) -> Result<RecoveryVerificationReport, RecoveryError>
    where
        F: FnOnce(&Path) -> Result<T, String>,
        T: Into<ProjectionReplay>,
    {
        self.restore_with_report_check(target_dir, source_domain_id, dest_domain_id,
            live_segment_versions, available_registry_epochs, check_vault, None, rebuild_projections)
    }

    /// Check the proposed report before touching the target. Always rebuild
    /// and verify the installed copy independently, even after admission.
    #[allow(clippy::too_many_arguments)]
    pub fn restore_with_report_check<F, T>(
        &self, target_dir: &Path, source_domain_id: &str, dest_domain_id: &str,
        live_segment_versions: &BTreeSet<u16>, available_registry_epochs: &BTreeMap<String, u64>,
        check_vault: Option<&VaultCheck<'_>>, report_check: Option<RestoreReportCheck<'_>>,
        rebuild_projections: F,
    ) -> Result<RecoveryVerificationReport, RecoveryError>
    where
        F: FnOnce(&Path) -> Result<T, String>,
        T: Into<ProjectionReplay>,
    {
        restore_checked(
            &self.dir, &self.artifact.frame_bytes, Some(&self.artifact.bundle_digest_hex),
            Some(self), target_dir, source_domain_id, dest_domain_id,
            live_segment_versions, available_registry_epochs, check_vault, report_check, rebuild_projections,
        )
    }
}

/// Execute the five `§39.13` restore steps onto an EMPTY target host directory (`BD-308`):
/// 1. Check bundle frame, CRC32C, digest, and anchor metadata.
/// 2. Install sealed `ledger/`, `cas/`, `erb/`, and optional `ops/forecast_vault.json`,
///    explicitly ignoring any copied `projection/` files in `backup_dir` (`§39.5`).
/// 3. Rebuild projections from genesis via `rebuild_projections` (never trusting copies).
/// 4. Re-hash every retained segment, CAS object, and receipt on `target_dir`.
/// 5. Emit honest per-class `RecoveryVerificationReport`.
#[allow(clippy::too_many_arguments)]
pub fn restore_bundle_to_empty_host<F, T>(
    backup_dir: &Path,
    bundle_frame_bytes: &[u8],
    expected_digest_hex: Option<&str>,
    target_dir: &Path,
    source_domain_id: &str,
    dest_domain_id: &str,
    live_segment_versions: &BTreeSet<u16>,
    available_registry_epochs: &BTreeMap<String, u64>,
    rebuild_projections: F,
) -> Result<RecoveryVerificationReport, RecoveryError>
where
    F: FnOnce(&Path) -> Result<T, String>,
    T: Into<ProjectionReplay>,
{
    restore_bundle_to_empty_host_checked(
        backup_dir, bundle_frame_bytes, expected_digest_hex, target_dir, source_domain_id, dest_domain_id,
        live_segment_versions, available_registry_epochs, None, rebuild_projections,
    )
}

/// Run the service's restart check on the exact bytes to be installed,
/// before creating the target or running its projection writer.
#[allow(clippy::too_many_arguments)]
pub fn restore_bundle_to_empty_host_checked<F, T>(
    backup_dir: &Path,
    bundle_frame_bytes: &[u8],
    expected_digest_hex: Option<&str>,
    target_dir: &Path,
    source_domain_id: &str,
    dest_domain_id: &str,
    live_segment_versions: &BTreeSet<u16>,
    available_registry_epochs: &BTreeMap<String, u64>,
    check_vault: Option<&VaultCheck<'_>>,
    rebuild_projections: F,
) -> Result<RecoveryVerificationReport, RecoveryError>
where
    F: FnOnce(&Path) -> Result<T, String>,
    T: Into<ProjectionReplay>,
{
    restore_checked(
        backup_dir, bundle_frame_bytes, expected_digest_hex, None, target_dir,
        source_domain_id, dest_domain_id, live_segment_versions, available_registry_epochs,
        check_vault, None, rebuild_projections,
    )
}

/// Read-only admission before expensive replay. Installation repeats the
/// emptiness check under the target lock before writing any evidence.
pub fn check_empty_restore_target(target_dir: &Path) -> Result<(), RecoveryError> {
    let norm_target = norm_dir_path(target_dir)?;
    match fs::symlink_metadata(&norm_target) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => {
            return Err(RecoveryError::Io(format!(
                "stat target {}: {e}",
                norm_target.display()
            )));
        }
        Ok(m) if m.file_type().is_symlink() => {
            return Err(RecoveryError::Io(format!(
                "refusing symlink restore target {}",
                norm_target.display()
            )));
        }
        Ok(m) if !m.file_type().is_dir() => return Err(RecoveryError::TargetNotEmpty),
        Ok(_) => {
            let mut iter = fs::read_dir(&norm_target).map_err(|e| {
                RecoveryError::Io(format!("read target {}: {e}", norm_target.display()))
            })?;
            if iter.next().is_some() {
                return Err(RecoveryError::TargetNotEmpty);
            }
        }
    }

    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn restore_checked<F, T>(
    backup_dir: &Path, bundle_frame_bytes: &[u8], expected_digest_hex: Option<&str>,
    source: Option<&RestoreSource>, target_dir: &Path, source_domain_id: &str, dest_domain_id: &str,
    live_segment_versions: &BTreeSet<u16>, available_registry_epochs: &BTreeMap<String, u64>,
    check_vault: Option<&VaultCheck<'_>>, report_check: Option<RestoreReportCheck<'_>>, rebuild_projections: F,
) -> Result<RecoveryVerificationReport, RecoveryError>
where
    F: FnOnce(&Path) -> Result<T, String>,
    T: Into<ProjectionReplay>,
{
    let norm_backup = norm_dir_path(backup_dir)?;
    let norm_target = norm_dir_path(target_dir)?;
    if paths_overlap(&norm_backup, &norm_target)? {
        return Err(RecoveryError::SameFailureDomain);
    }
    check_empty_restore_target(&norm_target)?;
    let selected_target = canonical_best_effort(&norm_target)?;

    // Step 1: Decode and verify bundle frame & optional pinned digest.
    let (bundle, _) = EvidenceRecoveryBundle::decode_frame(bundle_frame_bytes)?;
    let observed_hex = hex32(&bundle.bundle_digest()?);
    if let Some(exp) = expected_digest_hex
        && !observed_hex.eq_ignore_ascii_case(exp.trim())
    {
        return Err(RecoveryError::BundleDigestMismatch {
            expected: exp.trim().to_owned(),
            observed: observed_hex,
        });
    }

    // A detached historical frame need not be in erb/. If a copy is
    // published, it must agree and remain present throughout installation.
    let id = bundle.erb_id()?;
    let detached;
    let held = if let Some(selected) = source {
        match &selected.directory {
            SourceDirectory::Published(file) => file,
            SourceDirectory::Unpublished(lock) => lock,
        }
    } else {
        detached = pin_published_directory(&norm_backup)?;
        &detached
    };
    let pending = source.filter(|s| s.is_unpublished());
    let require_frame = source.is_some() || (check_real_subdir_chain(&norm_backup, &["erb"])?.is_some()
        && is_regular_present(&norm_backup.join("erb").join(format!("{id}.erb")))?);
    let check_source = || {
        if let Some(selected) = pending {
            check_locked_directory(&norm_backup, held)?;
            if is_real_dir_present(&norm_backup.join("erb"))? {
                return Err(occupied_backup());
            }
            return check_pending_frame(&norm_backup.join(PENDING_ERB), selected.artifact());
        }
        check_published_directory(&norm_backup, held)?;
        if require_frame {
            check_published_frame(&norm_backup, &id, bundle_frame_bytes)?;
        }
        Ok(())
    };
    check_source()?;
    let transfer = SealedTransfer::read(&norm_backup, &bundle, LedgerSource::Backup)?;
    check_forecasts(check_vault, &transfer.ledger.cut, transfer.vault.as_deref())?;
    // Ignored projections have no authority. Even their directory walk can
    // fail, so finish it before claiming an empty host or installing an anchor.
    let copied_projections_ignored = match check_real_subdir_chain(&norm_backup, &["projection"])? {
        Some(pdir) => count_files_recursive(&pdir)?,
        None => 0,
    };
    transfer.check_report(report_check, source_domain_id, dest_domain_id,
        live_segment_versions, available_registry_epochs, copied_projections_ignored)?;
    check_source()?;
    if let Some(selected) = pending
        && let Some(path) = check_unpublished_backup(&norm_backup, selected.artifact())?
    {
        return Err(RecoveryError::Io(format!("unpublished backup lacks {}", path.display())));
    }

    // Step 2: Install authority log, CAS, ERB frame, and optional blinding vault;
    // count and IGNORE any copied projection files present in backup_dir (§39.5).
    // Inventory and private opening checks can be slow. A parent symlink
    // may now route the same spelling into a different host's live files.
    if canonical_best_effort(&norm_target)? != selected_target {
        return Err(RecoveryError::Io("restore target changed during verification".into()));
    }
    if paths_overlap(&norm_backup, &norm_target)? {
        return Err(RecoveryError::SameFailureDomain);
    }
    ensure_real_dir(&norm_target)?;
    let guard = lock_destination(&norm_target)?;
    if !sorted_dir_paths(&norm_target)?.is_empty() {
        return Err(RecoveryError::TargetNotEmpty);
    }
    transfer.install(&norm_target)?;
    check_source()?;
    check_locked_directory(&norm_target, &guard)?;
    let erb = ensure_real_subdir(&norm_target, &["erb"])?;
    flush_directory(&norm_target)?;
    write_atomic(&erb.join(format!("{id}.erb")), bundle_frame_bytes, true)?;
    // Step 3: Rebuild projections from genesis (never copy projections).
    let projections_rebuilt = rebuild_projections(&norm_target)
        .map_err(RecoveryError::ProjectionRebuildFailed)?;

    // Steps 4 & 5: Verify every retained object on target_dir and produce per-class report.
    // Reopening a daemon can take time. A second copy of the same bundle
    // at this path does not identify the directory we locked and installed.
    check_locked_directory(&norm_target, &guard)?;
    let report = verify_bundle_at_destination(
        &norm_target,
        bundle_frame_bytes,
        source_domain_id,
        dest_domain_id,
        live_segment_versions,
        available_registry_epochs,
        projections_rebuilt,
        copied_projections_ignored,
    )?;
    check_locked_directory(&norm_target, &guard)?;
    Ok(report)
}

/// Return `true` if `a` and `b` resolve to the same path or one is nested inside the other.
pub fn paths_overlap(a: &Path, b: &Path) -> Result<bool, RecoveryError> {
    let ca = canonical_best_effort(a)?;
    let cb = canonical_best_effort(b)?;
    if ca.starts_with(&cb) || cb.starts_with(&ca) {
        return Ok(true);
    }
    // Case-insensitive filesystems and bind mounts can give an existing
    // directory multiple names. Check ancestors even for a new leaf.
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let identity = |path: &Path| match fs::metadata(path) {
            Ok(m) => Ok(Some((m.dev(), m.ino()))),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(RecoveryError::Io(format!("stat {}: {e}", path.display()))),
        };
        for (root, other) in [(&ca, &cb), (&cb, &ca)] {
            if let Some(id) = identity(root)? {
                for ancestor in other.ancestors() {
                    if identity(ancestor)? == Some(id) {
                        return Ok(true);
                    }
                }
            }
        }
    }
    Ok(false)
}

fn canonical_best_effort(path: &Path) -> Result<PathBuf, RecoveryError> {
    use std::collections::VecDeque;
    use std::ffi::OsString;
    use std::path::Component;
    if path.as_os_str().is_empty() {
        return Err(RecoveryError::Io("refusing empty path".into()));
    }
    let abs = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .map_err(|e| RecoveryError::Io(format!("current_dir: {e}")))?
            .join(path)
    };
    let mut resolved = PathBuf::new();
    let mut pending: VecDeque<OsString> = VecDeque::new();
    for comp in abs.components() {
        match comp {
            Component::Prefix(p) => resolved.push(p.as_os_str()),
            Component::RootDir => resolved.push(comp.as_os_str()),
            Component::CurDir => {}
            Component::ParentDir => pending.push_back(OsString::from("..")),
            Component::Normal(s) => pending.push_back(s.to_os_string()),
        }
    }
    let mut hops = 0usize;
    while let Some(seg) = pending.pop_front() {
        if seg == "." || seg.is_empty() {
            continue;
        }
        if seg == ".." {
            let _ = resolved.pop();
            continue;
        }
        resolved.push(&seg);
        match fs::symlink_metadata(&resolved) {
            Ok(m) if m.file_type().is_symlink() => {
                hops += 1;
                if hops > 40 {
                    return Err(RecoveryError::Io(format!(
                        "symlink loop resolving {}",
                        path.display()
                    )));
                }
                let target = fs::read_link(&resolved).map_err(|e| {
                    RecoveryError::Io(format!("read_link {}: {e}", resolved.display()))
                })?;
                let _ = resolved.pop();
                if target.is_absolute() {
                    resolved.clear();
                }
                let mut t_comps = Vec::new();
                for c in target.components() {
                    match c {
                        Component::Prefix(p) => resolved.push(p.as_os_str()),
                        Component::RootDir => resolved.push(c.as_os_str()),
                        Component::CurDir => {}
                        Component::ParentDir => t_comps.push(OsString::from("..")),
                        Component::Normal(s) => t_comps.push(s.to_os_string()),
                    }
                }
                for tc in t_comps.into_iter().rev() {
                    pending.push_front(tc);
                }
            }
            Ok(_) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => {
                return Err(RecoveryError::Io(format!(
                    "stat {}: {e}",
                    resolved.display()
                )));
            }
        }
    }
    Ok(resolved)
}

// Inventory only the envelope. The restart verifier checks frame bodies,
// checksums, ordering and the MMR footer against the actual ledger history.
fn split_segment_frame(bytes: &[u8]) -> Result<(u16, &[u8]), CodecError> {
    let (record, rest) = if bytes.starts_with(&frame::MAGIC) {
        (bytes, &[][..]) // Standalone frame.
    } else {
        let (len, body) = bytes.split_first_chunk::<4>().ok_or(CodecError::Truncated {
            needed: 4, available: bytes.len(),
        })?;
        let len = u32::from_le_bytes(*len) as usize;
        body.split_at_checked(len).ok_or(CodecError::Truncated {
            needed: len, available: body.len(),
        })?
    };
    let header = record.first_chunk::<{ frame::HEADER_LEN }>().ok_or(CodecError::Truncated {
        needed: frame::HEADER_LEN, available: record.len(),
    })?;
    if !header.starts_with(&frame::MAGIC) {
        return Err(CodecError::BadMagic);
    }
    let ver = u16::from_le_bytes([header[6], header[7]]);
    if ver == 0 {
        return Err(CodecError::UnsupportedVersion {
            observed: 0,
            current: crate::batch::SEG_VERSION_POLICY.current(),
        });
    }
    Ok((ver, rest))
}

fn parse_segment_gen(filename: &str, path: &Path) -> Result<Option<u64>, RecoveryError> {
    let Some(body) = filename
        .strip_prefix("gen-")
        .and_then(|s| s.strip_suffix(".seg"))
    else {
        return Ok(None);
    };
    if body.len() < 6
        || !body.bytes().all(|b| b.is_ascii_digit())
        || (body.len() > 6 && body.starts_with('0'))
    {
        return Ok(None);
    }
    let v = body.parse::<u64>().map_err(|_| {
        RecoveryError::Io(format!("segment generation overflow in `{}`", path.display()))
    })?;
    Ok((v > 0 && format!("gen-{v:06}.seg") == filename).then_some(v))
}

fn hex32(dig: &[u8; 32]) -> String {
    let mut s = String::with_capacity(64);
    for b in dig {
        use std::fmt::Write as _;
        let _ = write!(&mut s, "{b:02x}");
    }
    s
}

fn parse_hex32(hex: &str) -> Option<[u8; 32]> {
    if hex.len() != 64 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let mut out = [0u8; 32];
    for (i, chunk) in hex.as_bytes().as_chunks::<2>().0.iter().enumerate() {
        let s = std::str::from_utf8(chunk).ok()?;
        out[i] = u8::from_str_radix(s, 16).ok()?;
    }
    Some(out)
}

fn parse_hex32_lower(hex: &str) -> Option<[u8; 32]> {
    if !hex.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
        return None;
    }
    parse_hex32(hex)
}

fn write_atomic(path: &Path, bytes: &[u8], preserve_existing: bool) -> Result<(), RecoveryError> {
    let parent = path
        .parent()
        .ok_or_else(|| RecoveryError::Io("invalid target parent directory".into()))?;
    let fname = path
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| RecoveryError::Io("invalid target filename".into()))?;
    let mut fs_impl = OsDurableFs::new();
    publish_durable_with_fs(
        &mut fs_impl,
        parent,
        fname,
        bytes,
        IntegrityCheck::Blake3(hash(bytes)),
        DurabilityClass::Durable,
        preserve_existing,
    )
    .map_err(|e| RecoveryError::Io(format!("durable write {}: {e}", path.display())))?;
    Ok(())
}

// Directory contents can change after preparation. Only a named segment
// or receipt can cross the boundary, never writer locks or staged members.
fn copy_sealed_ledger(
    src: &Path, dst: &Path, bundle: &EvidenceRecoveryBundle, cut: &RecoveryCut, source: LedgerSource,
) -> Result<(), RecoveryError> {
    let Some(root) = check_real_subdir_chain(src, &["ledger"])? else { return Ok(()) };
    let out = ensure_real_subdir(dst, &["ledger"])?;
    let parent = |dir: &str| {
        check_real_subdir_chain(&root, &[dir])?
            .ok_or_else(|| RecoveryError::Io(format!("missing sealed ledger directory {dir}")))
    };
    let install = |dir: &str, name: &str, expected: &[u8; 32], bytes: &[u8]| {
        let actual = hash(bytes);
        if actual.as_bytes() != expected {
            return Err(RecoveryError::BundleDigestMismatch {
                expected: hex32(expected), observed: actual.to_hex(),
            });
        }
        write_atomic(&ensure_real_subdir(&out, &[dir])?.join(name), bytes, true)
    };
    let install_receipt = |r: &BundleExternalReceipt| {
        let (dir, name) = ledger_receipt_location(&r.receipt_id)?;
        let bytes = read_regular_bytes(&parent(dir)?.join(&name))?;
        install(dir, &name, &r.digest, &bytes)
    };
    // Keep the writer's publication order. A retirement precedes its new
    // generation, all members precede decisions, and the checkpoint is last.
    for r in bundle.external_receipts.iter().filter(|r| r.receipt_id.starts_with(RETIREMENT)) {
        install_receipt(r)?;
    }
    for s in &bundle.segments {
        let (ctx, dir, name) = segment_location(s)?;
        let from = parent(dir)?;
        let bytes = if dir == "combiner" {
            source.member_bytes(&from, cut, ctx, s.seq, Digest::from_bytes(s.digest))?
        } else {
            read_regular_bytes(&from.join(&name))?
        };
        install(dir, &name, &s.digest, &bytes)?;
    }
    for r in bundle.external_receipts.iter().filter(|r| r.receipt_id.starts_with(DECISION)) {
        install_receipt(r)?;
    }
    if let Some(checkpoint) = bundle.external_receipts.iter().find(|r| r.receipt_id == CHECKPOINT) {
        install_receipt(checkpoint)?;
    }
    Ok(())
}

fn count_files_recursive(dir: &Path) -> Result<usize, RecoveryError> {
    if !is_real_dir_present(dir)? {
        return Ok(0);
    }
    let mut count = 0usize;
    for path in sorted_dir_paths(dir)? {
        let _ = entry_utf8_name(&path)?;
        let ty = fs::symlink_metadata(&path)
            .map_err(|e| RecoveryError::Io(format!("stat {}: {e}", path.display())))?
            .file_type();
        if ty.is_symlink() {
            return Err(RecoveryError::Io(format!(
                "refusing symlink {} under projection/",
                path.display()
            )));
        } else if ty.is_dir() {
            count += count_files_recursive(&path)?;
        } else if ty.is_file() {
            count += 1;
        } else {
            return Err(RecoveryError::Io(format!(
                "refusing non-regular entry {} under projection/",
                path.display()
            )));
        }
    }
    Ok(count)
}

#[cfg(test)]
mod tests {
    use super::{ContextId, LedgerSource, LedgerStore, RecoveryError, fs, inventory_ledger};

    #[test]
    fn ledger_root_retry_syncs_the_last_visible_entry_before_creating_children() {
        let started = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        for fail_at in 0..4 {
            let base = std::env::temp_dir().join(format!("bd023-root-{}-{started}-{fail_at}", std::process::id()));
            fs::create_dir(&base).unwrap();
            let base = fs::canonicalize(base).unwrap();
            let entries = [base.clone(), base.join("host"), base.join("host/data"), base.join("host/data/ledger")];
            let root = &entries[3];
            let mut seen = 0;
            let failure = super::ensure_real_dir_with(root, |parent| {
                assert_eq!(Some(parent), entries[seen].parent());
                assert!(entries[seen].is_dir());
                if let Some(child) = entries.get(seen + 1) {
                    assert!(!child.exists(), "created a child before its parent was persisted");
                }
                if seen == fail_at {
                    return Err(RecoveryError::Io("injected directory sync failure".into()));
                }
                seen += 1;
                super::flush_directory(parent)
            });
            assert_eq!(failure, Err(RecoveryError::Io("injected directory sync failure".into())));
            assert_eq!(seen, fail_at);
            assert_eq!(fs::read_dir(&entries[fail_at]).unwrap().count(), 0);
            super::ensure_real_dir_with(root, |parent| {
                assert_eq!(Some(parent), entries[seen].parent(), "retry skipped an unconfirmed name");
                seen += 1;
                super::flush_directory(parent)
            }).unwrap();
            assert_eq!(seen, entries.len());
            let writer = LedgerStore::open(root, "local_testfs").unwrap();
            assert!(LedgerStore::open(root, "local_testfs").is_err());
            drop(writer);
            LedgerStore::open(root, "local_testfs").unwrap();
        }
    }

    #[test]
    fn installing_children_never_recreates_a_displaced_recovery_root() {
        let started = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let base = std::env::temp_dir().join(format!("bd308-root-{}-{started}", std::process::id()));
        let dst = base.join("host/backup");
        super::ensure_real_dir(&dst).unwrap();
        let guard = super::lock_destination(&dst).unwrap();
        let retained = base.join("moved");
        fs::rename(&dst, &retained).unwrap();
        assert!(matches!(super::ensure_real_subdir(&dst, &["cas", "chunks"]),
            Err(RecoveryError::Io(e)) if e.contains("missing recovery directory")));
        assert!(!dst.exists());
        assert_eq!(fs::read_dir(&retained).unwrap().count(), 0);
        super::check_locked_directory(&retained, &guard).unwrap();
        fs::rename(&retained, &dst).unwrap();
        super::check_locked_directory(&dst, &guard).unwrap();
        assert!(super::ensure_real_subdir(&dst, &["cas", "chunks"]).unwrap().is_dir());
    }

    #[test]
    fn backup_retry_reconfirms_the_visible_root_under_lock() {
        let started = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let base = std::env::temp_dir().join(format!("bd308-retry-{}-{started}", std::process::id()));
        fs::create_dir(&base).unwrap();
        let base = fs::canonicalize(base).unwrap();
        let dst = base.join("backup");
        let fault = || RecoveryError::Io("backup parent sync failed".into());
        let first = super::ensure_real_dir_with(&dst, |parent| {
            if parent == base { Err(fault()) } else { super::flush_directory(parent) }
        });
        assert_eq!(first, Err(fault()));
        assert!(dst.is_dir());
        let retry = super::lock_existing_backup(&dst, |parent| {
            assert_eq!(parent, base);
            assert!(super::lock_destination(&dst).is_err());
            Err(fault())
        });
        assert_eq!(retry.unwrap_err(), fault());
        assert_eq!(fs::read_dir(&dst).unwrap().count(), 0);
        let guard = super::lock_existing_backup(&dst, super::flush_directory).unwrap();
        super::check_locked_directory(&dst, &guard).unwrap();
        drop(guard);

        #[cfg(unix)]
        {
            let moved = base.join("moved");
            let displaced = super::lock_existing_backup(&dst, |parent| {
                fs::rename(&dst, &moved).unwrap();
                fs::create_dir(&dst).unwrap();
                super::flush_directory(parent)
            });
            assert!(matches!(displaced, Err(RecoveryError::Io(e)) if e.contains("locked recovery directory changed")));
            for path in [&dst, &moved] {
                assert_eq!(fs::read_dir(path).unwrap().count(), 0);
                super::lock_destination(path).unwrap();
            }
        }
    }

    #[test]
    fn interrupted_backup_resumes_the_unpublished_frame_after_source_recovery() {
        use super::{
            BTreeMap, BTreeSet, PENDING_ERB, PrepareBundleInput, ReplayClass, SealedTransfer,
            backup_bundle_to_domain, hash, install_backup, load_bundle_by_id_or_digest,
            lock_destination, prepare_recovery_bundle, restore_bundle_to_empty_host,
        };
        use fpline_formats::erb::ReplayClassStatus;
        use fpline_object::CasStore;

        let started = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let base = std::env::temp_dir().join(format!("bd308-interrupt-{}-{started}", std::process::id()));
        let src = base.join("primary");
        let dst = base.join("backup");
        let target = base.join("target");
        fs::create_dir_all(src.join("ops")).unwrap();
        fs::create_dir(&dst).unwrap();
        fs::write(src.join("ops/forecast_vault.json"), b"{}").unwrap();
        let mut cas = CasStore::open(src.join("cas")).unwrap();
        let (obj, id) = cas.put_bytes(b"interrupted transfer").unwrap();
        let prepared = prepare_recovery_bundle(&src, PrepareBundleInput {
            anchor_id: "anc_2026_12_05_000100".into(),
            anchor_digest: *hash(b"anchor:100").as_bytes(),
            world_id: "sho.deplocal.1".into(),
            requested_class: ReplayClass::Integrity,
            stack_lock_digest: *hash(b"stack").as_bytes(),
            registry_epochs: BTreeMap::from([("verbs.toml".into(), 1)]),
            failure_domain_id: "backup".into(),
            include_blinding_vault: true,
            absence_list: Vec::new(),
            extra_lanes: BTreeSet::new(),
        }).unwrap();

        let seal = format!("cas/journal/{id}.obseal");
        let saved = base.join("retained");
        {
            let guard = lock_destination(&dst).unwrap();
            let transfer = SealedTransfer::read(&src, &prepared.bundle, LedgerSource::Primary).unwrap();
            // Force a real read failure after the chunks and root are installed.
            fs::rename(src.join(&seal), &saved).unwrap();
            assert!(matches!(install_backup(&dst, &guard, transfer, &prepared),
                Err(RecoveryError::Io(m)) if m.contains(".obseal")));
        }
        super::verify_payload_in(&obj, &dst.join("cas/chunks")).unwrap();
        assert!(dst.join(format!("cas/roots/{}.root", obj.root)).exists());
        assert!(!dst.join(&seal).exists());
        assert!(!dst.join("erb").exists());
        let frame = format!("{}.erb", prepared.erb_id);
        assert_eq!(fs::read(dst.join(PENDING_ERB).join(&frame)).unwrap(), prepared.frame_bytes);
        for needle in [&prepared.erb_id, &prepared.bundle_digest_hex] {
            assert!(matches!(load_bundle_by_id_or_digest(&dst, needle), Err(RecoveryError::BundleNotFound(_))));
        }
        let versions = BTreeSet::from([1, 2]);
        let epochs = &prepared.bundle.registry_epochs;
        let restore = || restore_bundle_to_empty_host(&dst, &prepared.frame_bytes,
            Some(&prepared.bundle_digest_hex), &target, "origin", "restore", &versions, epochs, |_| Ok(false));
        assert!(matches!(restore(), Err(RecoveryError::Io(m)) if m.contains("unpublished")));
        assert!(!target.exists());
        let copy = || backup_bundle_to_domain(&src, &prepared, &dst, "origin", "backup", &versions, epochs);
        assert!(matches!(copy(), Err(RecoveryError::Io(m)) if m.contains("missing sealed cas_seal")));
        fs::rename(&saved, src.join(&seal)).unwrap();
        let report = copy().unwrap();
        assert_eq!(report.class_statuses[&ReplayClass::Integrity], ReplayClassStatus::Met);
        assert!(!dst.join(PENDING_ERB).exists());
        let published = dst.join("erb").join(frame);
        assert_eq!(fs::read(&published).unwrap(), prepared.frame_bytes);
        assert_eq!(fs::read(dst.join(&seal)).unwrap(), fs::read(src.join(&seal)).unwrap());
        // The existing-copy fast path must also require confirmation when
        // the only available evidence is the published destination itself.
        fs::rename(&src, base.join("offline")).unwrap();
        let failed = super::lock_existing_backup(&dst, |parent| {
            assert_eq!(parent, fs::canonicalize(&base).unwrap());
            Err(RecoveryError::Io("failed published parent sync".into()))
        });
        assert!(matches!(failed, Err(RecoveryError::Io(m)) if m == "failed published parent sync"));
        assert_eq!(fs::read(&published).unwrap(), prepared.frame_bytes);
        assert_eq!(copy().unwrap(), report);
        assert_eq!(fs::read(&published).unwrap(), prepared.frame_bytes);
        assert_eq!(restore().unwrap().class_statuses[&ReplayClass::Integrity], ReplayClassStatus::Met);
        super::verify_payload_in(&obj, &target.join("cas/chunks")).unwrap();
    }

    #[test]
    fn generation_inventory_must_match_the_files_seen_by_restart() {
        let started = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let root = std::env::temp_dir().join(format!("bd308-inventory-{}-{started}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let ctx = ContextId::CellFil;
        let dir = root.join(ctx.as_str());
        fs::create_dir(&dir).unwrap();
        let read = || LedgerStore::read_recovery_cut(&root, None).unwrap();
        let capture = |cut| inventory_ledger(&root, cut, LedgerSource::Primary, true);
        let changed = |cut| {
            assert!(matches!(capture(cut), Err(RecoveryError::Io(m))
                if m.contains("generation changed") && m.contains(ctx.as_str())));
        };

        // Both encodings have the same valid empty head. Changing only the
        // version between replay and inventory must still invalidate the cut.
        let before = read();
        let first = dir.join("gen-000001.seg");
        fs::write(&first, crate::encode_segment(ctx, &[], 1).unwrap().0).unwrap();
        changed(before);
        let legacy = read();
        let bytes = crate::encode_segment(ctx, &[], 2).unwrap().0;
        fs::write(&first, &bytes).unwrap();
        changed(legacy);
        let current = read();
        fs::write(dir.join("gen-000002.seg"), &bytes).unwrap();
        changed(current);
        assert_eq!(capture(read()).unwrap().segments.len(), 2);
        let both = read();
        fs::rename(&dir, root.join("retained")).unwrap();
        changed(both);
    }
}
