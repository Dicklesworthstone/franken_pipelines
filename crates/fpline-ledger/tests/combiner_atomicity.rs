//! BD-023: real-filesystem publication, restart, and refusal controls for the combiner.
#![forbid(unsafe_code)]

use fpline_core::hash;
use fpline_ledger::{
    ContextHead, ContextId, ContextRef, DeltaRecord, F2Disposition, HeadWitness, LedgerError, LedgerStore,
};
use fpline_runtime::storage::{DurabilityClass, DurableFs, FlushMode, OsDurableFs, PersistFault};
use fpline_time::{Instant, TimeEvidence, TimeSource};
use std::cell::{Cell, RefCell};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

type Entry = (ContextId, String, String, Vec<DeltaRecord>, Vec<HeadWitness>);
static NEXT_DIR: AtomicU64 = AtomicU64::new(0);

fn directory(label: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "fpline-combiner-{label}-{}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos(),
        NEXT_DIR.fetch_add(1, Ordering::Relaxed),
    ));
    fs::create_dir_all(&path).unwrap();
    path
}

fn time() -> TimeEvidence {
    TimeEvidence::new(TimeSource::Ntp, Instant::from_unix_seconds(1_700_000_000), Some(1)).unwrap()
}

fn delta(subject: &str, bytes: &[u8]) -> DeltaRecord {
    DeltaRecord {
        subject: subject.into(),
        kind: "fixture".into(),
        lane: "public".into(),
        cas_root: None,
        refs: Vec::new(),
        payload: bytes.to_vec(),
    }
}

fn entries() -> Vec<Entry> {
    vec![
        (ContextId::CellSrc, "batch-source".into(), "source-writer".into(), vec![delta("source", b"raw")], vec![]),
        (ContextId::CellFil, "batch-filing".into(), "filing-writer".into(), vec![delta("filing", b"fact")], vec![]),
    ]
}

fn stage(store: &mut LedgerStore, id: &str, entries: Vec<Entry>) -> Result<(), LedgerError> {
    store.stage_cross_context(id, entries, "test-rev", hash::hash(b"stack"), time())
}

fn append(store: &mut LedgerStore, context: ContextId, id: &str, producer: &str) {
    store.append_batch(
        context, id, producer, "test-rev", hash::hash(b"stack"), DurabilityClass::Durable,
        vec![delta(id, id.as_bytes())], vec![], Some(time()),
    ).unwrap();
}

fn heads(store: &LedgerStore) -> [ContextHead; 2] {
    [store.head(ContextId::CellSrc), store.head(ContextId::CellFil)]
}

fn baseline(path: &Path) -> LedgerStore {
    let mut store = LedgerStore::open(path, "local_testfs").unwrap();
    append(&mut store, ContextId::CellSrc, "source-before", "source-writer");
    append(&mut store, ContextId::CellFil, "filing-before", "filing-writer");
    store
}

fn commit_paths(path: &Path) -> Vec<PathBuf> {
    let mut paths: Vec<_> = fs::read_dir(path.join("combiner")).unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().and_then(|s| s.to_str()) == Some("commit"))
        .collect();
    paths.sort();
    paths
}

/// Records/faults the real filesystem operations used by production. It never
/// substitutes an in-memory persistence implementation for recovery from disk.
struct BoundaryFs {
    os: OsDurableFs,
    fail_at: Option<usize>,
    calls: Cell<usize>,
    operations: RefCell<Vec<&'static str>>,
    flushed_dirs: Vec<PathBuf>,
    #[cfg(unix)]
    displace: Option<(PathBuf, usize, PathBuf)>,
}

impl BoundaryFs {
    fn new(fail_at: Option<usize>) -> Self {
        Self {
            os: OsDurableFs::new(), fail_at, calls: Cell::new(0),
            operations: RefCell::new(Vec::new()), flushed_dirs: Vec::new(),
            #[cfg(unix)]
            displace: None,
        }
    }

    #[cfg(unix)]
    fn displacing(flushed: &Path, occurrence: usize, victim: &Path) -> Self {
        let mut fs = Self::new(None);
        fs.displace = Some((flushed.to_owned(), occurrence, victim.to_owned()));
        fs
    }

    fn boundary(&self, operation: &'static str) -> Result<(), PersistFault> {
        let index = self.calls.get();
        self.calls.set(index + 1);
        self.operations.borrow_mut().push(operation);
        if self.fail_at == Some(index) {
            let detail = format!("injected {operation} failure at boundary {index}");
            return Err(match operation {
                "write" => PersistFault::WriteError { detail },
                "read" => PersistFault::VerificationFailed { detail },
                "file-flush" => PersistFault::FileFlushFailed { detail },
                "rename" => PersistFault::RenameFailed { detail },
                "directory-flush" => PersistFault::DirFlushFailed { detail },
                _ => unreachable!(),
            });
        }
        Ok(())
    }
}

impl DurableFs for BoundaryFs {
    fn flush_mode(&self) -> FlushMode { self.os.flush_mode() }
    fn exists(&self, path: &Path) -> bool { self.os.exists(path) }
    fn read_bytes(&self, path: &Path) -> Result<Vec<u8>, PersistFault> {
        self.boundary("read")?;
        self.os.read_bytes(path)
    }
    fn write_temp(&mut self, path: &Path, bytes: &[u8]) -> Result<usize, PersistFault> {
        self.boundary("write")?;
        self.os.write_temp(path, bytes)
    }
    fn flush_file(&mut self, path: &Path, mode: FlushMode) -> Result<(), PersistFault> {
        self.boundary("file-flush")?;
        self.os.flush_file(path, mode)
    }
    fn rename(&mut self, from: &Path, to: &Path) -> Result<(), PersistFault> {
        self.boundary("rename")?;
        self.os.rename(from, to)
    }
    fn flush_dir(&mut self, path: &Path, mode: FlushMode) -> Result<(), PersistFault> {
        self.flushed_dirs.push(path.to_owned());
        self.boundary("directory-flush")?;
        self.os.flush_dir(path, mode)?;
        // The real sync succeeds. Replace a name before control returns to
        // the publisher, keeping the displaced bytes available for recovery.
        #[cfg(unix)]
        if let Some((trigger, occurrence, victim)) = &self.displace
            && path == trigger
            && self.flushed_dirs.iter().filter(|p| *p == trigger).count() == *occurrence
        {
            let directory = victim.is_dir();
            fs::rename(victim, victim.with_extension("displaced")).unwrap();
            if directory {
                fs::create_dir(victim).unwrap();
            } else {
                fs::File::create_new(victim).unwrap();
            }
        }
        Ok(())
    }
    fn remove_file(&mut self, path: &Path) -> Result<(), PersistFault> {
        // Failed publication may discard its own temporary file; these cleanups
        // do not participate in the successful protocol's boundary numbering.
        self.os.remove_file(path)
    }
}

#[test]
fn bare_relative_writer_requires_a_durable_parent_before_publication() {
    // Isolate the working directory without changing it for concurrent tests.
    const CHILD_DIR: &str = "FPLINE_BD023_RELATIVE_WRITER_DIR";
    let Some(sandbox) = std::env::var_os(CHILD_DIR) else {
        let dir = fs::canonicalize(directory("relative-root")).unwrap();
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "bare_relative_writer_requires_a_durable_parent_before_publication"])
            .current_dir(&dir).env(CHILD_DIR, &dir).status().unwrap();
        assert!(status.success());
        for (name, expected) in [("ordinary", [1, 0]), ("atomic", [1, 1])] {
            let root = dir.join(name);
            assert!(root.join(".ledger.lock").is_file());
            let reopened = LedgerStore::open(root, "local_testfs").unwrap();
            assert_eq!(heads(&reopened).map(|head| head.seq), expected);
        }
        return;
    };
    assert_eq!(std::env::current_dir().unwrap(), PathBuf::from(sandbox));
    for name in ["ordinary", "atomic"] {
        let root = Path::new(name);
        assert!(!root.exists());
        let mut store = LedgerStore::open(root, "local_testfs").unwrap();
        let mut fault = BoundaryFs::new(Some(1));
        let error = if name == "atomic" {
            stage(&mut store, "relative-tx", entries()).unwrap();
            store.commit_staged_transaction_with_fs(&mut fault, "relative-tx").unwrap_err()
        } else {
            store.append_batch_with_fs(
                &mut fault, ContextId::CellSrc, "source", "source-writer", "test-rev",
                hash::hash(b"stack"), DurabilityClass::Durable, vec![delta("source", b"source")],
                vec![], Some(time()), None,
            ).unwrap_err()
        };
        assert_eq!(error.exit_code(), 9);
        assert_eq!(fault.flushed_dirs, [root, Path::new(".")]);
        assert_eq!(fault.operations.borrow().as_slice(), ["directory-flush", "directory-flush"]);
        assert_eq!(heads(&store), [ContextHead::GENESIS; 2]);
        drop(store);
        let mut reopened = LedgerStore::open(root, "local_testfs").unwrap();
        assert_eq!(heads(&reopened), [ContextHead::GENESIS; 2]);
        if name == "atomic" {
            assert!(commit_paths(root).is_empty());
            stage(&mut reopened, "relative-tx", entries()).unwrap();
            reopened.commit_staged_transaction("relative-tx").unwrap();
        } else {
            assert!(!reopened.active_segment_path(ContextId::CellSrc).exists());
            append(&mut reopened, ContextId::CellSrc, "source", "source-writer");
        }
    }
}

#[test]
fn all_witnesses_observe_one_original_cut_and_commit_together() {
    let dir = directory("same-cut");
    let mut store = baseline(&dir);
    let before = heads(&store);
    let mut submitted = entries();
    // The old sequential append loop committed CELL-SRC, then rejected the
    // second member's now-stale witness, leaving exactly half the change.
    for entry in &mut submitted {
        entry.4.push(HeadWitness {
            context: ContextId::CellSrc,
            subject: "*".into(),
            expected_seq: before[0].seq,
            expected_digest: before[0].digest,
        });
    }
    stage(&mut store, "tx-common-cut", submitted).unwrap();
    assert_eq!(heads(&store), before);
    let receipts = store.commit_staged_transaction("tx-common-cut").unwrap();
    assert_eq!(receipts.len(), 2);
    assert_eq!([receipts[0].seq, receipts[1].seq], [2, 2]);
    let after = heads(&store);
    drop(store);
    let mut reopened = LedgerStore::open(&dir, "local_testfs").unwrap();
    assert_eq!(heads(&reopened), after);
    assert_eq!(reopened.commit_staged_transaction("tx-common-cut").unwrap(), receipts);
    assert_eq!(heads(&reopened), after);
}

#[test]
fn every_persistence_failure_reopens_to_the_previous_or_complete_cut() {
    let control_dir = directory("boundary-control");
    let mut control = baseline(&control_dir);
    stage(&mut control, "tx-boundary", entries()).unwrap();
    let mut recording = BoundaryFs::new(None);
    control.commit_staged_transaction_with_fs(&mut recording, "tx-boundary").unwrap();
    let operation_count = recording.calls.get();
    assert!(operation_count >= 15, "two five-step members and one five-step commit are exercised");
    let operations = recording.operations.into_inner();
    assert_eq!(operations.iter().filter(|op| **op == "rename").count(), 4,
        "two members, commit decision and checkpoint must each publish");
    let expected_checkpoint = fs::read(control_dir.join("combiner.heads")).unwrap();

    for (fail_at, operation) in operations.iter().enumerate() {
        let dir = directory(&format!("fault-{fail_at}"));
        let mut store = baseline(&dir);
        let before = heads(&store);
        let old_paths = [store.active_segment_path(ContextId::CellSrc), store.active_segment_path(ContextId::CellFil)];
        let old_bytes = [fs::read(&old_paths[0]).unwrap(), fs::read(&old_paths[1]).unwrap()];
        stage(&mut store, "tx-boundary", entries()).unwrap();
        let mut fault = BoundaryFs::new(Some(fail_at));
        let error = store.commit_staged_transaction_with_fs(&mut fault, "tx-boundary").unwrap_err();
        assert_eq!(error.exit_code(), 9, "{fail_at}: {operation}");
        assert_eq!(heads(&store), before, "no early in-memory publication at {fail_at}");
        for context in [ContextId::CellSrc, ContextId::CellFil] {
            assert!(store.is_degraded(context).is_some(), "all participants stop at {fail_at}");
        }
        for (path, bytes) in old_paths.iter().zip(&old_bytes) {
            assert_eq!(&fs::read(path).unwrap(), bytes, "prior evidence was rewritten at {fail_at}");
        }
        let marker_exists = !commit_paths(&dir).is_empty();
        let checkpoint = dir.join("combiner.heads");
        if checkpoint.exists() {
            assert!(marker_exists, "the checkpoint cannot anticipate a decision at {fail_at}");
            assert_eq!(fs::read(&checkpoint).unwrap(), expected_checkpoint);
        }
        drop(store);
        let mut reopened = LedgerStore::open(&dir, "local_testfs").unwrap();
        let recovered = heads(&reopened);
        if marker_exists {
            assert_eq!([recovered[0].seq, recovered[1].seq], [2, 2], "complete recovery at {fail_at}");
            let replay = reopened.commit_staged_transaction("tx-boundary").unwrap();
            assert_eq!([replay[0].seq, replay[1].seq], [2, 2]);
            assert_eq!(heads(&reopened), recovered);
        } else {
            assert_eq!(recovered, before, "no uncommitted member became visible at {fail_at}");
            assert!(reopened.commit_staged_transaction("tx-boundary").is_err());
            // Durable orphan members may be reused only through the full
            // verification and flush path before a new final commit record.
            stage(&mut reopened, "tx-boundary", entries()).unwrap();
            reopened.commit_staged_transaction("tx-boundary").unwrap();
            assert_eq!([heads(&reopened)[0].seq, heads(&reopened)[1].seq], [2, 2]);
        }
        assert_eq!(fs::read(&checkpoint).unwrap(), expected_checkpoint, "retry at {fail_at}");
        assert_eq!(commit_paths(&dir).len(), 1);
        drop(reopened);
        assert_eq!(heads(&LedgerStore::open(&dir, "local_testfs").unwrap()), heads(&control));
    }
    assert_eq!(operation_count, operations.len());
}

#[test]
fn losing_the_last_marker_or_the_whole_journal_never_reverts_to_the_ordinary_cut() {
    for entire_journal in [false, true] {
        let dir = directory("lost-decision");
        let mut store = baseline(&dir);
        let old = heads(&store);
        let ordinary = store.active_segment_path(ContextId::CellFil);
        let retained = fs::read(&ordinary).unwrap();
        stage(&mut store, "acknowledged", entries()).unwrap();
        let expected = store.commit_staged_transaction("acknowledged").unwrap();
        let committed = heads(&store);
        assert_ne!(old, committed);
        let checkpoint = dir.join("combiner.heads");
        let original = fs::read(&checkpoint).unwrap();
        let evidence = if entire_journal { dir.join("combiner") } else { commit_paths(&dir).pop().unwrap() };
        drop(store);
        let saved = dir.join("retained");
        fs::rename(&evidence, &saved).unwrap();
        let err = LedgerStore::open(&dir, "local_testfs").err().expect("missing acknowledged decision");
        assert_eq!(err.exit_code(), 4);
        assert!(matches!(err, LedgerError::CombinerIntegrity { detail } if detail.contains("checkpoint")));
        assert!(!evidence.exists());
        assert_eq!(fs::read(&ordinary).unwrap(), retained);
        assert_eq!(fs::read(&checkpoint).unwrap(), original);
        fs::rename(saved, evidence).unwrap();
        let mut recovered = LedgerStore::open(&dir, "local_testfs").unwrap();
        assert_eq!(heads(&recovered), committed);
        assert_eq!(recovered.commit_staged_transaction("acknowledged").unwrap(), expected);
        assert_eq!(fs::read(checkpoint).unwrap(), original);
    }
}

#[test]
fn checkpoint_covers_disjoint_contexts_and_an_older_checkpoint_allows_a_complete_new_commit() {
    let dir = directory("disjoint");
    let mut store = baseline(&dir);
    let checkpoint = dir.join("combiner.heads");
    let first = vec![entries().remove(0)];
    let second = vec![entries().remove(1)];
    stage(&mut store, "z-source", first).unwrap();
    let original = store.commit_staged_transaction("z-source").unwrap();
    let old_marker = commit_paths(&dir).pop().unwrap();
    let previous = fs::read(&checkpoint).unwrap();
    stage(&mut store, "a-filing", second).unwrap();
    let saved = old_marker.with_extension("saved");
    fs::rename(&old_marker, &saved).unwrap();
    let mut recording = BoundaryFs::new(None);
    assert!(matches!(store.commit_staged_transaction_with_fs(&mut recording, "a-filing"),
        Err(LedgerError::CombinerIntegrity { .. })));
    assert_eq!(recording.calls.get(), 0);
    assert_eq!(fs::read(&checkpoint).unwrap(), previous);
    fs::rename(&saved, &old_marker).unwrap();
    let current = store.commit_staged_transaction("a-filing").unwrap();
    let complete = fs::read(&checkpoint).unwrap();
    assert_ne!(complete, previous);
    let expected = heads(&store);
    drop(store);

    // Simulate a crash between durable marker and checkpoint publication.
    fs::rename(&checkpoint, dir.join("complete.heads")).unwrap();
    fs::write(&checkpoint, &previous).unwrap();
    let mut reopened = LedgerStore::open(&dir, "local_testfs").unwrap();
    assert_eq!(heads(&reopened), expected);
    assert_eq!(fs::read(&checkpoint).unwrap(), previous, "opening never advances the checkpoint");
    assert_eq!(reopened.commit_staged_transaction("a-filing").unwrap(), current);
    assert_eq!(fs::read(&checkpoint).unwrap(), complete);
    drop(reopened);
    fs::rename(&old_marker, &saved).unwrap();
    assert!(matches!(LedgerStore::open(&dir, "local_testfs"), Err(LedgerError::CombinerIntegrity { .. })));
    assert_eq!(fs::read(&checkpoint).unwrap(), complete);
    fs::rename(saved, old_marker).unwrap();
    let mut recovered = LedgerStore::open(&dir, "local_testfs").unwrap();
    assert_eq!(recovered.commit_staged_transaction("z-source").unwrap(), original);
    assert_eq!(heads(&recovered), expected);
}

#[test]
fn repeated_transactions_pin_only_the_latest_decision_regardless_of_marker_order() {
    use fpline_formats::frame::{self, VersionPolicy};

    let dir = directory("checkpoint-order");
    let mut store = baseline(&dir);
    let path = dir.join("combiner.heads");
    let mut ids = ["one", "two", "three", "four"];
    // Make the most recent commit sort first in the journal.
    ids.sort_by_cached_key(|id| {
        let mut h = hash::Hasher::new();
        h.update(b"fpline.ledger.combiner.id.v1\0");
        h.update(id.as_bytes());
        std::cmp::Reverse(h.finalize().to_hex())
    });
    let mut expected = Vec::new();
    for id in ids {
        stage(&mut store, id, entries()).unwrap();
        expected = store.commit_staged_transaction(id).unwrap();
        let marker = commit_paths(&dir).remove(0);
        let digest = hash::hash(&fs::read(marker).unwrap());
        let bytes = fs::read(&path).unwrap();
        let frame = frame::decode(&bytes, 0x4C48, VersionPolicy::initial(), 32).unwrap();
        assert_eq!(frame.body, digest.as_bytes());
    }
    let before = heads(&store);
    let checkpoint = fs::read(&path).unwrap();
    drop(store);
    let mut reopened = LedgerStore::open(&dir, "local_testfs").unwrap();
    assert_eq!(reopened.commit_staged_transaction(ids[3]).unwrap(), expected);
    assert_eq!(heads(&reopened), before);
    assert_eq!(fs::read(&path).unwrap(), checkpoint);
    drop(reopened);
    let newest = commit_paths(&dir).remove(0);
    fs::rename(&newest, newest.with_extension("saved")).unwrap();
    assert!(matches!(LedgerStore::open(&dir, "local_testfs"), Err(LedgerError::CombinerIntegrity { .. })));
    assert_eq!(fs::read(path).unwrap(), checkpoint);
}

#[test]
fn legacy_journal_reconciliation_never_returns_a_receipt_on_a_checkpoint_failure() {
    let dir = directory("legacy-journal");
    let mut store = baseline(&dir);
    stage(&mut store, "legacy", entries()).unwrap();
    let receipts = store.commit_staged_transaction("legacy").unwrap();
    let committed = heads(&store);
    drop(store);
    let checkpoint = dir.join("combiner.heads");
    let saved = dir.join("saved.heads");
    fs::rename(&checkpoint, &saved).unwrap();
    let mut reopened = LedgerStore::open(&dir, "another_candidate").unwrap();
    assert_eq!(heads(&reopened), committed);
    assert!(!checkpoint.exists());
    let mut failure = BoundaryFs::new(Some(1));
    let err = reopened.commit_staged_transaction_with_fs(&mut failure, "legacy").unwrap_err();
    assert_eq!(failure.operations.into_inner(), ["directory-flush", "write"]);
    assert_eq!(err.exit_code(), 9);
    assert!(!checkpoint.exists());
    assert_eq!(heads(&reopened), committed);
    for receipt in &receipts {
        assert!(reopened.is_degraded(receipt.context).is_some());
    }
    assert_eq!(reopened.commit_staged_transaction("legacy").unwrap_err().exit_code(), 4);
    drop(reopened);
    let mut recovered = LedgerStore::open(&dir, "another_candidate").unwrap();
    assert_eq!(recovered.commit_staged_transaction("legacy").unwrap(), receipts);
    assert_eq!(fs::read(&checkpoint).unwrap(), fs::read(saved).unwrap());
    assert_eq!(commit_paths(&dir).len(), 1);
}

#[cfg(unix)]
#[test]
fn retry_rechecks_the_journal_after_flushing_an_existing_or_rebuilt_checkpoint() {
    for rebuild in [false, true] {
        let dir = directory("retry-displaced");
        let mut store = baseline(&dir);
        stage(&mut store, "retry", entries()).unwrap();
        let receipts = store.commit_staged_transaction("retry").unwrap();
        drop(store);
        let journal = dir.join("combiner");
        let checkpoint = dir.join("combiner.heads");
        let bytes = fs::read(&checkpoint).unwrap();
        if rebuild {
            fs::rename(&checkpoint, dir.join("original.heads")).unwrap();
        }
        let mut recovered = LedgerStore::open(&dir, "local_testfs").unwrap();
        let mut fault = BoundaryFs::displacing(&dir, 1, &journal);
        let error = recovered.commit_staged_transaction_with_fs(&mut fault, "retry").unwrap_err();
        assert_eq!(error.exit_code(), 9, "{error}");
        for receipt in &receipts {
            assert!(recovered.is_degraded(receipt.context).is_some());
        }
        assert_eq!(fs::read(&checkpoint).unwrap(), bytes);
        drop(recovered);
        fs::rename(&journal, dir.join("replacement")).unwrap();
        fs::rename(journal.with_extension("displaced"), &journal).unwrap();
        let mut reopened = LedgerStore::open(&dir, "local_testfs").unwrap();
        assert_eq!(reopened.commit_staged_transaction("retry").unwrap(), receipts);
        assert_eq!(commit_paths(&dir).len(), 1);
    }
}

#[test]
fn a_changed_checkpoint_blocks_live_retries_and_publication_without_erasing_evidence() {
    let dir = directory("checkpoint-change");
    let mut store = baseline(&dir);
    stage(&mut store, "confirmed", entries()).unwrap();
    store.commit_staged_transaction("confirmed").unwrap();
    let committed = heads(&store);
    stage(&mut store, "pending", entries()).unwrap();
    let checkpoint = dir.join("combiner.heads");
    let saved = dir.join("saved.heads");
    fs::rename(&checkpoint, &saved).unwrap();
    let mut damaged = fs::read(&saved).unwrap();
    *damaged.last_mut().unwrap() ^= 1;
    for missing in [true, false] {
        if !missing {
            fs::write(&checkpoint, &damaged).unwrap();
        }
        for id in ["confirmed", "pending"] {
            assert!(matches!(store.commit_staged_transaction(id), Err(LedgerError::CombinerIntegrity { .. })));
        }
        assert_eq!(heads(&store), committed);
        assert_eq!(commit_paths(&dir).len(), 1);
        assert_eq!(checkpoint.exists(), !missing);
    }
    drop(store);
    assert!(matches!(LedgerStore::open(&dir, "local_testfs"), Err(LedgerError::CombinerIntegrity { .. })));
    assert_eq!(fs::read(&checkpoint).unwrap(), damaged);
    fs::rename(&checkpoint, dir.join("damaged.heads")).unwrap();
    fs::rename(saved, checkpoint).unwrap();
    assert_eq!(heads(&LedgerStore::open(&dir, "local_testfs").unwrap()), committed);
}

#[test]
fn transaction_retries_survive_followup_appends_without_rewriting_members() {
    let dir = directory("retries");
    let mut store = baseline(&dir);
    stage(&mut store, "tx-retry", entries()).unwrap();
    let original = store.commit_staged_transaction("tx-retry").unwrap();
    let member = store.active_segment_path(ContextId::CellSrc);
    let member_bytes = fs::read(&member).unwrap();
    append(&mut store, ContextId::CellSrc, "source-after", "source-writer");
    assert_ne!(store.active_segment_path(ContextId::CellSrc), member);
    assert_eq!(fs::read(&member).unwrap(), member_bytes);
    let expected = heads(&store);
    drop(store);

    let mut reopened = LedgerStore::open(&dir, "different_candidate_manifest").unwrap();
    assert_eq!(heads(&reopened), expected);
    stage(&mut reopened, "tx-retry", entries()).unwrap();
    assert_eq!(reopened.commit_staged_transaction("tx-retry").unwrap(), original);
    assert_eq!(heads(&reopened), expected);
    let mut changed = entries();
    changed[1].3[0].payload = b"different fact".to_vec();
    assert!(matches!(stage(&mut reopened, "tx-retry", changed), Err(LedgerError::CombinerConflict { .. })));
    assert_eq!(heads(&reopened), expected);
}

#[test]
fn invalid_and_stale_transactions_have_no_durable_side_effects() {
    let dir = directory("preflight");
    let mut store = baseline(&dir);
    let before = heads(&store);
    assert!(stage(&mut store, "tx-empty", vec![]).is_err());
    let mut duplicates = entries();
    duplicates.push(duplicates[0].clone());
    assert!(stage(&mut store, "tx-duplicate", duplicates).is_err());
    assert!(!dir.join("combiner").exists());
    stage(&mut store, "tx-stale", entries()).unwrap();
    let mut conflict = entries();
    conflict[0].2 = "other-writer".into();
    assert!(matches!(stage(&mut store, "tx-stale", conflict), Err(LedgerError::CombinerConflict { .. })));
    append(&mut store, ContextId::CellFil, "advance-after-stage", "filing-writer");
    assert!(matches!(store.commit_staged_transaction("tx-stale"), Err(LedgerError::StaleWitness { .. })));
    assert_eq!(store.head(ContextId::CellSrc), before[0]);
    assert_eq!(store.head(ContextId::CellFil).seq, before[1].seq + 1);
    assert!(!dir.join("combiner").exists());

    let bypass = store.append_batch_with_fs(
        &mut OsDurableFs::new(), ContextId::CellSrc, "bypass", "source-writer", "rev",
        hash::hash(b"stack"), DurabilityClass::Durable, vec![delta("bypass", b"bad")],
        vec![], Some(time()), Some("uncommitted-transaction".into()),
    );
    assert!(bypass.is_err());
    assert_eq!(store.head(ContextId::CellSrc), before[0]);
}

#[test]
fn corrupt_or_missing_committed_member_stops_the_entire_reopen() {
    for missing in [false, true] {
        let dir = directory(if missing { "missing-member" } else { "corrupt-member" });
        let mut store = baseline(&dir);
        stage(&mut store, "tx-damage", entries()).unwrap();
        store.commit_staged_transaction("tx-damage").unwrap();
        let member = store.active_segment_path(ContextId::CellFil);
        let original = fs::read(&member).unwrap();
        drop(store);
        if missing {
            fs::rename(&member, member.with_extension("retained")).unwrap();
        } else {
            let mut corrupted = original.clone();
            corrupted[20] ^= 0x80;
            fs::write(&member, &corrupted).unwrap();
        }
        assert!(matches!(LedgerStore::open(&dir, "local_testfs"), Err(LedgerError::CombinerIntegrity { .. })));
        assert_eq!(commit_paths(&dir).len(), 1, "diagnosis never deletes the commit record");
        if missing {
            assert_eq!(fs::read(member.with_extension("retained")).unwrap(), original);
        }
    }
}

#[test]
fn later_decisions_reproduce_exact_earlier_members_in_either_marker_order() {
    // Swap the ids so the source successor sorts both before and after its
    // ancestor. Filing and source have different successor transactions.
    for [first, next] in [["one", "two"], ["two", "one"]] {
        let dir = directory("recover-prefix");
        let mut store = baseline(&dir);
        stage(&mut store, first, entries()).unwrap();
        let original = store.commit_staged_transaction(first).unwrap();
        let source = store.active_segment_path(ContextId::CellSrc);
        let filing = store.active_segment_path(ContextId::CellFil);
        let source_bytes = fs::read(&source).unwrap();
        let filing_bytes = fs::read(&filing).unwrap();
        let mut participants = entries();
        let filing_entry = participants.pop().unwrap();
        stage(&mut store, next, participants).unwrap();
        let source_receipt = store.commit_staged_transaction(next).unwrap();
        stage(&mut store, "three", vec![filing_entry]).unwrap();
        let filing_receipt = store.commit_staged_transaction("three").unwrap();
        let expected = store.all_heads();
        let active = [ContextId::CellSrc, ContextId::CellFil].map(|ctx| store.active_segment_path(ctx));
        let checkpoint = dir.join("combiner.heads");
        let saved = fs::read(&checkpoint).unwrap();
        drop(store);

        let retained = dir.join("retained-original");
        fs::rename(&source, &retained).unwrap();
        let damaged = &filing_bytes[..filing_bytes.len() - 1];
        fs::write(&filing, damaged).unwrap();
        let mut reopened = LedgerStore::open(&dir, "local_testfs").unwrap();
        assert_eq!(reopened.all_heads(), expected);
        assert_eq!([ContextId::CellSrc, ContextId::CellFil].map(|ctx| reopened.active_segment_path(ctx)), active);
        stage(&mut reopened, first, entries()).unwrap();
        assert_eq!(reopened.commit_staged_transaction(first).unwrap(), original);
        assert_eq!(reopened.commit_staged_transaction(next).unwrap(), source_receipt);
        assert_eq!(reopened.commit_staged_transaction("three").unwrap(), filing_receipt);
        assert_eq!(fs::read(&checkpoint).unwrap(), saved);
        assert_eq!(commit_paths(&dir).len(), 3);
        append(&mut reopened, ContextId::CellSrc, "ordinary-after", "source-writer");
        let after = reopened.all_heads();
        drop(reopened);
        let mut again = LedgerStore::open(&dir, "local_testfs").unwrap();
        assert_eq!(again.all_heads(), after);
        assert_eq!(again.commit_staged_transaction(first).unwrap(), original);
        assert!(!source.exists());
        assert_eq!(fs::read(retained).unwrap(), source_bytes);
        assert_eq!(fs::read(filing).unwrap(), damaged);
    }
}

#[test]
fn reconstruction_needs_both_decisions_and_the_exact_original_segment_digest() {
    use fpline_formats::frame::{self, VersionPolicy};

    let dir = directory("prefix-authority");
    let mut store = baseline(&dir);
    stage(&mut store, "parent", entries()).unwrap();
    let receipts = store.commit_staged_transaction("parent").unwrap();
    let parent = commit_paths(&dir).pop().unwrap();
    let checkpoint = dir.join("combiner.heads");
    let earlier = fs::read(&checkpoint).unwrap();
    let member = store.active_segment_path(ContextId::CellFil);
    stage(&mut store, "child", entries()).unwrap();
    store.commit_staged_transaction("child").unwrap();
    let child = commit_paths(&dir).into_iter().find(|path| path != &parent).unwrap();
    let later = fs::read(&checkpoint).unwrap();
    drop(store);
    fs::rename(&member, dir.join("saved-member")).unwrap();
    let refused = || {
        assert!(matches!(LedgerStore::open(&dir, "local_testfs"), Err(LedgerError::CombinerIntegrity { .. })));
        assert!(!member.exists());
    };
    // A crash before the child decision can leave fully flushed snapshots.
    // Neither the checkpoint nor those orphan bytes grant recovery authority.
    fs::rename(&child, dir.join("saved-child")).unwrap();
    fs::write(&checkpoint, earlier).unwrap();
    refused();
    fs::rename(dir.join("saved-child"), child).unwrap();
    fs::write(&checkpoint, &later).unwrap();
    fs::rename(&parent, dir.join("saved-parent")).unwrap();
    refused();

    // Change only the last member's snapshot digest, preserving its claimed
    // head, the request digest and the frame CRC. The child still matches.
    let marker = fs::read(dir.join("saved-parent")).unwrap();
    let mut body = frame::decode(&marker, 0x4C43, VersionPolicy::initial(), 65536).unwrap().body.to_vec();
    *body.last_mut().unwrap() ^= 1;
    let changed = frame::encode(0x4C43, 1, &body, 65536).unwrap();
    fs::write(&parent, &changed).unwrap();
    refused();
    assert_eq!(fs::read(&parent).unwrap(), changed);
    assert_eq!(fs::read(&checkpoint).unwrap(), later);
    fs::rename(&parent, dir.join("changed-parent")).unwrap();
    fs::rename(dir.join("saved-parent"), parent).unwrap();
    let mut recovered = LedgerStore::open(&dir, "local_testfs").unwrap();
    assert_eq!(recovered.commit_staged_transaction("parent").unwrap(), receipts);
    assert!(!member.exists());
}

#[test]
fn displaced_journal_cannot_publish_or_silently_lose_committed_members() {
    let dir = directory("displaced-journal");
    let mut store = baseline(&dir);
    stage(&mut store, "first", entries()).unwrap();
    let receipts = store.commit_staged_transaction("first").unwrap();
    let committed = heads(&store);
    stage(&mut store, "next", entries()).unwrap();
    let journal = dir.join("combiner");
    let retained = dir.join("original-journal");
    fs::rename(&journal, &retained).unwrap();
    assert!(matches!(store.commit_staged_transaction("next"), Err(LedgerError::Io { .. })));
    assert!(!journal.exists());
    assert_eq!(heads(&store), committed);
    fs::write(&journal, b"not a directory").unwrap();
    assert!(matches!(store.commit_staged_transaction("next"), Err(LedgerError::Io { .. })));
    assert_eq!(heads(&store), committed);
    drop(store);
    assert!(matches!(LedgerStore::open(&dir, "local_testfs"), Err(LedgerError::CombinerIntegrity { .. })));
    assert_eq!(fs::read(&journal).unwrap(), b"not a directory");
    fs::rename(&journal, dir.join("displaced-file")).unwrap();
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(&retained, &journal).unwrap();
        assert!(matches!(LedgerStore::open(&dir, "local_testfs"), Err(LedgerError::CombinerIntegrity { .. })));
        fs::rename(&journal, dir.join("displaced-link")).unwrap();
    }
    fs::rename(retained, journal).unwrap();
    let mut recovered = LedgerStore::open(&dir, "local_testfs").unwrap();
    assert_eq!(heads(&recovered), committed);
    assert_eq!(recovered.commit_staged_transaction("first").unwrap(), receipts);
    assert_eq!(commit_paths(&dir).len(), 1);
}

#[cfg(unix)]
#[test]
fn successful_sync_of_a_displaced_directory_or_lock_cannot_acknowledge_an_append() {
    let ctx = ContextId::CellSrc;
    for (early, swap_lock) in [(true, false), (true, true), (false, false), (false, true)] {
        let dir = directory("moved-on-sync");
        let mut store = LedgerStore::open(&dir, "local_testfs").unwrap();
        let context = store.context_dir(ctx);
        let victim = if swap_lock { dir.join(".ledger.lock") } else { context.clone() };
        let mut fault = BoundaryFs::displacing(if early { &dir } else { &context }, 1, &victim);
        let try_append = |store: &mut LedgerStore, fs: &mut BoundaryFs| store.append_batch_with_fs(
            fs, ctx, "moving", "source-writer", "test-rev", hash::hash(b"stack"),
            DurabilityClass::Durable, vec![delta("new", b"new")], vec![], Some(time()), None,
        );
        let error = try_append(&mut store, &mut fault).unwrap_err();
        assert_eq!(error.exit_code(), 9, "{error}");
        assert_eq!(store.head(ctx), ContextHead::GENESIS);
        assert!(store.writer_owner(ctx).is_none());
        assert!(store.is_degraded(ctx).is_some());
        assert_eq!(try_append(&mut store, &mut fault).unwrap_err().exit_code(), 4);
        assert_eq!(fault.operations.borrow().contains(&"write"), !early);
        drop(store);
        fs::rename(&victim, victim.with_extension("replacement")).unwrap();
        fs::rename(victim.with_extension("displaced"), &victim).unwrap();
        let mut recovered = LedgerStore::open(&dir, "local_testfs").unwrap();
        assert_eq!(recovered.verified_batch_matches(ctx, "moving").unwrap().count(), usize::from(!early));
        if early {
            append(&mut recovered, ctx, "moving", "source-writer");
        }
        assert_eq!(recovered.head(ctx).seq, 1);
        assert_eq!(recovered.verified_batch_matches(ctx, "moving").unwrap().count(), 1);
    }
}

#[cfg(unix)]
#[test]
fn journal_displacement_stops_before_the_next_name_and_reconciles_the_original_transaction() {
    // Displace the journal after a member, the decision, or the checkpoint.
    for (member_flushes, decided, checkpointed) in [(1, false, false), (2, false, false),
        (3, true, false), (3, true, true)]
    {
        let dir = directory("moved-journal");
        let mut store = baseline(&dir);
        let before = heads(&store);
        let journal = dir.join("combiner");
        let mut fault = if checkpointed {
            BoundaryFs::displacing(&dir, 2, &journal)
        } else {
            BoundaryFs::displacing(&journal, member_flushes, &journal)
        };
        stage(&mut store, "displaced", entries()).unwrap();
        let error = store.commit_staged_transaction_with_fs(&mut fault, "displaced").unwrap_err();
        assert_eq!(error.exit_code(), 9, "{error}");
        assert_eq!(heads(&store), before);
        for ctx in [ContextId::CellSrc, ContextId::CellFil] {
            assert!(store.is_degraded(ctx).is_some());
        }
        assert_eq!(store.commit_staged_transaction("displaced").unwrap_err().exit_code(), 4);
        assert_eq!(fs::read_dir(&journal).unwrap().count(), 0);
        assert_eq!(dir.join("combiner.heads").exists(), checkpointed);
        drop(store);
        fs::rename(&journal, dir.join("replacement")).unwrap();
        fs::rename(journal.with_extension("displaced"), &journal).unwrap();
        assert_eq!(commit_paths(&dir).len(), usize::from(decided));
        let mut reopened = LedgerStore::open(&dir, "local_testfs").unwrap();
        assert_eq!(heads(&reopened).map(|h| h.seq), if decided { [2, 2] } else { [1, 1] });
        if !decided {
            stage(&mut reopened, "displaced", entries()).unwrap();
        }
        let receipts = reopened.commit_staged_transaction("displaced").unwrap();
        assert_eq!(receipts.len(), 2);
        assert_eq!(heads(&reopened).map(|h| h.seq), [2, 2]);
        assert_eq!(commit_paths(&dir).len(), 1);
        assert_eq!(reopened.commit_staged_transaction("displaced").unwrap(), receipts);
    }
}

#[cfg(unix)]
#[test]
fn explicit_filesystem_cannot_write_or_quarantine_after_lock_replacement() {
    let dir = directory("displaced-append-lock");
    let mut store = baseline(&dir);
    let before = store.all_heads();
    let segment = store.active_segment_path(ContextId::CellSrc);
    let original = fs::read(&segment).unwrap();
    let lock = dir.join(".ledger.lock");
    fs::rename(&lock, dir.join("original-lock")).unwrap();
    let replacement = LedgerStore::open(&dir, "local_testfs").unwrap();
    for producer in ["source-writer", "another-writer"] {
        let mut writer = BoundaryFs::new(None);
        let result = store.append_batch_with_fs(
            &mut writer, ContextId::CellSrc, "displaced", producer, "test-rev",
            hash::hash(b"stack"), DurabilityClass::Durable, vec![delta("next", b"next")],
            vec![], Some(time()), None,
        );
        assert!(matches!(result, Err(LedgerError::Io { .. })));
        assert!(writer.operations.borrow().is_empty());
        assert_eq!(store.all_heads(), before);
        assert!(!store.context_dir(ContextId::CellQuar).exists());
        assert_eq!(fs::read(&segment).unwrap(), original);
    }
    assert_eq!(replacement.all_heads(), before);
    assert_eq!(replacement.verified_batch_matches(ContextId::CellSrc, "displaced").unwrap().count(), 0);
}

#[cfg(unix)]
#[test]
fn staged_commit_rechecks_the_original_store_lock_before_writing() {
    let dir = directory("displaced-lock");
    let mut store = baseline(&dir);
    let before = heads(&store);
    stage(&mut store, "pending", entries()).unwrap();
    let lock = dir.join(".ledger.lock");
    fs::rename(&lock, dir.join("original-lock")).unwrap();
    fs::File::create_new(&lock).unwrap();
    assert!(matches!(store.commit_staged_transaction("pending"), Err(LedgerError::Io { .. })));
    assert_eq!(heads(&store), before);
    assert!(!dir.join("combiner").exists());
}

#[test]
fn missing_ancestor_marker_cannot_be_hidden_by_a_later_complete_transaction() {
    let dir = directory("ancestor");
    let mut store = baseline(&dir);
    stage(&mut store, "tx-first", entries()).unwrap();
    store.commit_staged_transaction("tx-first").unwrap();
    let first_marker = commit_paths(&dir).pop().unwrap();
    append(&mut store, ContextId::CellSrc, "ordinary-between", "source-writer");
    stage(&mut store, "tx-second", entries()).unwrap();
    store.commit_staged_transaction("tx-second").unwrap();
    drop(store);
    fs::rename(&first_marker, first_marker.with_extension("retained")).unwrap();
    assert!(matches!(LedgerStore::open(&dir, "local_testfs"), Err(LedgerError::CombinerIntegrity { .. })));
}

#[test]
fn reviewed_repair_keeps_committed_members_and_replays_exact_prefix_evidence() {
    let dir = directory("repair");
    let mut store = baseline(&dir);
    stage(&mut store, "tx-repair", entries()).unwrap();
    let original_receipts = store.commit_staged_transaction("tx-repair").unwrap();
    let member = store.active_segment_path(ContextId::CellFil);
    let original = fs::read(&member).unwrap();
    let mut damaged = original.clone();
    damaged.extend_from_slice(&[0xff, 0x01]);
    fs::write(&member, &damaged).unwrap();
    let disposition = store.log_verify_segment(ContextId::CellFil, 2, true).unwrap();
    let plan = store.repair_prepare(ContextId::CellFil, &disposition, vec![]).unwrap();
    let receipt = store.repair_run(&plan, plan.plan_digest).unwrap();
    assert_eq!(receipt.restored_head.seq, 2);
    assert_eq!(fs::read(&member).unwrap(), damaged, "damaged member is preserved");
    assert_eq!(fs::read(store.active_segment_path(ContextId::CellFil)).unwrap(), original);
    drop(store);
    let mut reopened = LedgerStore::open(&dir, "local_testfs").unwrap();
    assert_eq!(reopened.commit_staged_transaction("tx-repair").unwrap(), original_receipts);
    assert_eq!([heads(&reopened)[0].seq, heads(&reopened)[1].seq], [2, 2]);
}

#[test]
fn repair_cannot_remove_one_committed_member() {
    let dir = directory("split-repair");
    let mut store = LedgerStore::open(&dir, "local_testfs").unwrap();
    stage(&mut store, "tx-no-split", entries()).unwrap();
    store.commit_staged_transaction("tx-no-split").unwrap();
    let before = heads(&store);
    let member = store.active_segment_path(ContextId::CellFil);
    let mut damaged = fs::read(&member).unwrap();
    damaged[20] ^= 0x80;
    fs::write(&member, &damaged).unwrap();
    let disposition = store.log_verify_segment(ContextId::CellFil, 0, true).unwrap();
    let plan = store.repair_prepare(ContextId::CellFil, &disposition, vec![]).unwrap();
    assert_eq!(plan.verified_prefix_seq, 0);
    assert!(matches!(store.repair_run(&plan, plan.plan_digest), Err(LedgerError::InvalidRepairPlan { .. })));
    assert_eq!(heads(&store), before);
    assert_eq!(fs::read(&member).unwrap(), damaged);
}

#[test]
fn repair_preserves_external_dependencies_of_ordinary_and_combined_batches() {
    for combined in [false, true] {
        let dir = directory("repair-reference");
        let mut store = baseline(&dir);
        let context = ContextId::CellReg;
        append(&mut store, context, "registry-used", "registry-writer");
        let cited = store.head(context);
        append(&mut store, context, "registry-unused", "registry-writer");
        let mut consumers = entries();
        consumers[1].3[0].refs.push(ContextRef { context, seq: cited.seq, digest: cited.digest });
        if combined {
            stage(&mut store, "tx-ref", consumers).unwrap();
            store.commit_staged_transaction("tx-ref").unwrap();
        } else {
            let (ctx, id, producer, deltas, witnesses) = consumers.pop().unwrap();
            store.append_batch(ctx, id, producer, "test-rev", hash::hash(b"stack"),
                DurabilityClass::Durable, deltas, witnesses, Some(time())).unwrap();
        }
        let before = store.all_heads();
        let path = store.active_segment_path(context);
        let source = fs::read(&path).unwrap();
        let disposition = |head: ContextHead| F2Disposition::StoppedPossiblyCommitted {
            context,
            verified_prefix_seq: head.seq,
            verified_head_digest: head.digest,
            damaged_seq: head.seq + 1,
            source_digest: hash::hash(&source),
            reason: "explicitly reviewed prefix".into(),
        };
        // CELL-REG is not a member of the transaction. Dropping its first
        // batch would make the retained filing's reference impossible to open.
        let plan = store.repair_prepare(context, &disposition(ContextHead::GENESIS), vec![]).unwrap();
        assert!(matches!(store.repair_run(&plan, plan.plan_digest),
            Err(LedgerError::InvalidRepairPlan { detail }) if detail.contains("CELL-FIL")
                && detail.contains("CELL-REG")));
        assert_eq!(store.all_heads(), before);
        assert_eq!(store.active_segment_path(context), path);
        assert!(store.is_degraded(context).is_some());
        assert!(!path.with_file_name("gen-000002.seg").exists());
        assert_eq!(fs::read(&path).unwrap(), source);

        // Dropping only the unreferenced suffix must still work and the
        // complete transaction must be visible after a real reopen.
        let plan = store.repair_prepare(context, &disposition(cited), vec![]).unwrap();
        let result = store.repair_run(&plan, plan.plan_digest).unwrap();
        assert_eq!(result.restored_head, cited);
        assert_eq!(result.retained_old_segment, path);
        assert_eq!(fs::read(&path).unwrap(), source);
        let expected = heads(&store);
        drop(store);
        let mut reopened = LedgerStore::open(&dir, "local_testfs").unwrap();
        assert_eq!(reopened.head(context), cited);
        assert_eq!(heads(&reopened), expected);
        if combined {
            assert_eq!(reopened.commit_staged_transaction("tx-ref").unwrap().len(), 2);
            assert_eq!(heads(&reopened), expected);
        }
    }
}

fn witnessed_entries(store: &LedgerStore, subject: &str) -> Vec<Entry> {
    let mut members = entries();
    let observed = store.head(ContextId::CellReg);
    members[1].4 = vec![
        HeadWitness {
            context: ContextId::CellReg, subject: subject.into(),
            expected_seq: observed.seq, expected_digest: observed.digest,
        },
        HeadWitness {
            context: ContextId::CellReg, subject: "unseen".into(),
            expected_seq: 0, expected_digest: ContextHead::GENESIS.digest,
        },
    ];
    members
}

fn witnessed_filing(store: &mut LedgerStore, combined: bool, subject: &str) {
    let mut members = witnessed_entries(store, subject);
    if combined {
        stage(store, "witnessed", members).unwrap();
        store.commit_staged_transaction("witnessed").unwrap();
    } else {
        let (ctx, id, producer, deltas, witnesses) = members.pop().unwrap();
        store.append_batch(ctx, id, producer, "test-rev", hash::hash(b"stack"),
            DurabilityClass::Durable, deltas, witnesses, Some(time())).unwrap();
    }
}

fn registry_retirement(store: &LedgerStore) -> fpline_ledger::RepairPlan {
    let context = ContextId::CellReg;
    let original = fs::read(store.active_segment_path(context)).unwrap();
    let review = F2Disposition::StoppedPossiblyCommitted {
        context, verified_prefix_seq: 0, verified_head_digest: ContextHead::GENESIS.digest,
        damaged_seq: 1, source_digest: hash::hash(&original), reason: "reviewed retirement".into(),
    };
    store.compute_repair_plan(context, &review, vec!["anc_0000000000000001".into()]).unwrap()
}

#[test]
fn repair_cannot_retire_a_witness_after_an_indeterminate_publication() {
    let reg = ContextId::CellReg;
    let fil = ContextId::CellFil;
    let setup = |dir: &Path| {
        let mut store = baseline(dir);
        append(&mut store, reg, "used", "registry");
        store
    };
    for combined in [false, true] {
        let publish = |store: &mut LedgerStore, writer: &mut BoundaryFs| {
            let mut members = witnessed_entries(store, "*");
            if combined {
                stage(store, "witnessed", members).unwrap();
                store.commit_staged_transaction_with_fs(writer, "witnessed").map(|_| ())
            } else {
                let (ctx, id, producer, deltas, witnesses) = members.pop().unwrap();
                store.append_batch_with_fs(writer, ctx, id, producer, "test-rev", hash::hash(b"stack"),
                    DurabilityClass::Durable, deltas, witnesses, Some(time()), None).map(|_| ())
            }
        };
        let mut control = setup(&directory("witness-control"));
        let mut recording = BoundaryFs::new(None);
        publish(&mut control, &mut recording).unwrap();
        let ops = recording.operations.into_inner();
        // The two combined snapshots precede the only authoritative marker.
        let (rename, _) = ops.iter().enumerate().filter(|(_, op)| **op == "rename")
            .nth(if combined { 2 } else { 0 }).unwrap();
        assert_eq!(ops[rename + 1], "directory-flush");

        for landed in [false, true] {
            let dir = directory("witness-boundary");
            let mut store = setup(&dir);
            let before = store.all_heads();
            let path = store.active_segment_path(reg);
            let original = fs::read(&path).unwrap();
            let plan = registry_retirement(&store);
            let mut fault = BoundaryFs::new(Some(rename + usize::from(landed)));
            assert!(matches!(publish(&mut store, &mut fault),
                Err(LedgerError::PersistenceFault { indeterminate_refusal, .. })
                    if indeterminate_refusal.code.code() == 505));
            assert_eq!(store.all_heads(), before);
            assert!(store.is_degraded(fil).is_some());
            assert!(!dir.join("combiner.heads").exists());
            if combined {
                assert_eq!(commit_paths(&dir).len(), usize::from(landed));
            }
            let result = store.repair_run(&plan, plan.plan_digest);
            assert_eq!(fs::read(&path).unwrap(), original);
            if !landed {
                // A failed rename and abandoned snapshots introduce no witness.
                assert_eq!(result.unwrap().restored_head, ContextHead::GENESIS);
                drop(store);
                let reopened = LedgerStore::open(&dir, "local_testfs").unwrap();
                assert_eq!(reopened.head(reg), ContextHead::GENESIS);
                assert_eq!(reopened.head(fil), before[&fil]);
                continue;
            }
            if combined {
                assert!(matches!(result, Err(LedgerError::CombinerIntegrity { .. })));
            } else {
                assert!(matches!(result, Err(LedgerError::WriterDegraded(r)) if r.code.code() == 542));
            }
            assert_eq!(store.all_heads(), before);
            assert!(!path.with_file_name("gen-000002.retirement").exists());
            assert!(!path.with_file_name("gen-000002.seg").exists());
            drop(store);
            let mut reopened = LedgerStore::open(&dir, "local_testfs").unwrap();
            assert_eq!(reopened.all_heads(), control.all_heads());
            assert!(matches!(reopened.repair_run(&plan, plan.plan_digest),
                Err(LedgerError::StaleRepairHeads { code: 561, exit_code: 6, .. })));
            let fresh = registry_retirement(&reopened);
            assert!(matches!(reopened.repair_run(&fresh, fresh.plan_digest),
                Err(LedgerError::InvalidRepairPlan { detail }) if detail.contains("witness")));
            assert_eq!(fs::read(&path).unwrap(), original);
        }
    }
}

#[test]
fn repair_rechecks_other_generations_even_for_initially_empty_contexts() {
    let dir = directory("repair-peer");
    let mut store = baseline(&dir);
    let reg = ContextId::CellReg;
    let fil = ContextId::CellFil;
    append(&mut store, reg, "used", "registry");
    let before = store.all_heads();
    let plan = registry_retirement(&store);
    let source = store.active_segment_path(reg);
    let peer = store.active_segment_path(fil);
    let saved = dir.join("saved.seg");
    let refuse = |store: &mut LedgerStore| {
        assert!(matches!(store.repair_run(&plan, plan.plan_digest),
            Err(LedgerError::WriterDegraded(r)) if r.code.code() == 542));
        assert_eq!(store.all_heads(), before);
        assert_eq!(hash::hash(&fs::read(&source).unwrap()), plan.source_segment_digest);
        assert!(!source.with_file_name("gen-000002.retirement").exists());
        assert!(!source.with_file_name("gen-000002.seg").exists());
    };
    fs::rename(&peer, &saved).unwrap();
    refuse(&mut store);
    let mut other = store.batches_for(fil).to_vec();
    other[0].deltas[0].payload[0] ^= 1;
    let fork = fpline_ledger::encode_segment(fil, &other, 2).unwrap().0;
    assert_eq!(fork.len(), fs::read(&saved).unwrap().len());
    fs::write(&peer, &fork).unwrap();
    refuse(&mut store);
    let newer = peer.with_file_name("gen-000002.seg");
    fs::rename(&peer, &newer).unwrap();
    fs::rename(&saved, &peer).unwrap();
    refuse(&mut store);
    assert_eq!(fs::read(&newer).unwrap(), fork);
    fs::rename(newer, dir.join("retained-fork.seg")).unwrap();

    let gate = ContextId::CellGate;
    let first = store.active_segment_path(gate);
    fs::create_dir_all(store.context_dir(gate)).unwrap();
    other[0].context = gate;
    fs::write(&first, fpline_ledger::encode_segment(gate, &other, 2).unwrap().0).unwrap();
    refuse(&mut store);
    fs::rename(first, dir.join("retained-gate.seg")).unwrap();
    assert_eq!(store.repair_run(&plan, plan.plan_digest).unwrap().restored_head, ContextHead::GENESIS);
    let expected = store.all_heads();
    drop(store);
    assert_eq!(LedgerStore::open(&dir, "local_testfs").unwrap().all_heads(), expected);
}

#[test]
fn repair_rechecks_disjoint_transaction_evidence_before_retirement() {
    let dir = directory("repair-disjoint");
    let mut store = baseline(&dir);
    append(&mut store, ContextId::CellReg, "used", "registry");
    stage(&mut store, "other", entries()).unwrap();
    let receipts = store.commit_staged_transaction("other").unwrap();
    let plan = registry_retirement(&store);
    let source = store.active_segment_path(plan.context);
    let marker = commit_paths(&dir).pop().unwrap();
    let checkpoint = dir.join("combiner.heads");
    let snapshot = store.active_segment_path(ContextId::CellFil);
    for file in [&marker, &checkpoint, &snapshot] {
        // Keep the count of decisions unchanged even when a name changes.
        let moved = file.with_file_name("different").with_extension(file.extension().unwrap());
        fs::rename(file, &moved).unwrap();
        let err = store.repair_run(&plan, plan.plan_digest).unwrap_err();
        if file == &snapshot {
            assert!(matches!(err, LedgerError::WriterDegraded(r) if r.code.code() == 542));
        } else {
            assert!(matches!(err, LedgerError::CombinerIntegrity { .. }));
        }
        assert_eq!(store.all_heads(), plan.expected_heads);
        assert!(!source.with_file_name("gen-000002.retirement").exists());
        assert!(!source.with_file_name("gen-000002.seg").exists());
        fs::rename(moved, file).unwrap();
    }
    store.repair_run(&plan, plan.plan_digest).unwrap();
    drop(store);
    let mut reopened = LedgerStore::open(&dir, "local_testfs").unwrap();
    assert_eq!(reopened.head(plan.context), ContextHead::GENESIS);
    assert_eq!(reopened.commit_staged_transaction("other").unwrap(), receipts);
}

#[test]
fn ordinary_replay_input_cannot_change_behind_a_committed_snapshot() {
    let fil = ContextId::CellFil;
    let reg = ContextId::CellReg;
    for restart in [false, true] {
        let dir = directory("snapshot-peer");
        let mut store = baseline(&dir);
        append(&mut store, reg, "used", "registry");
        let ordinary = store.active_segment_path(fil);
        stage(&mut store, "other", entries()).unwrap();
        let receipts = store.commit_staged_transaction("other").unwrap();
        let snapshot = store.active_segment_path(fil);
        assert_ne!(snapshot, ordinary);
        if restart {
            drop(store);
            store = LedgerStore::open(&dir, "local_testfs").unwrap();
        }
        let before = store.all_heads();
        let plan = registry_retirement(&store);
        let original = fs::read(&snapshot).unwrap();
        let review = F2Disposition::StoppedPossiblyCommitted {
            context: fil, verified_prefix_seq: before[&fil].seq,
            verified_head_digest: before[&fil].digest, damaged_seq: before[&fil].seq + 1,
            source_digest: hash::hash(&original), reason: "reviewed snapshot".into(),
        };
        let retain_snapshot = store.compute_repair_plan(fil, &review, vec![]).unwrap();

        // The replacement extends the exact committed snapshot, so replay
        // will prefer this longer ordinary history and its new witness.
        let mut longer = store.batches_for(fil).to_vec();
        let mut next = longer.last().unwrap().clone();
        next.batch_id = "witness-after-snapshot".into();
        next.prev_hash = before[&fil].digest;
        next.seq += 1;
        next.combiner_tx_id = None;
        next.witnesses = witnessed_entries(&store, "*").pop().unwrap().4;
        let extended = ContextHead { seq: next.seq, digest: next.digest() };
        longer.push(next);
        let replacement = fpline_ledger::encode_segment(fil, &longer, 2).unwrap().0;
        fs::rename(&ordinary, dir.join("prior.seg")).unwrap();
        fs::write(&ordinary, &replacement).unwrap();
        for review in [&plan, &retain_snapshot] {
            assert!(matches!(store.repair_run(review, review.plan_digest),
                Err(LedgerError::WriterDegraded(r)) if r.code.code() == 542));
            let context = store.context_dir(review.context);
            assert!(!context.join("gen-000002.retirement").exists());
            assert!(!context.join("gen-000002.seg").exists());
        }
        let mut writer = BoundaryFs::new(None);
        assert!(matches!(store.append_batch_with_fs(&mut writer, fil, "stale", "filing-writer",
            "test-rev", hash::hash(b"stack"), DurabilityClass::Durable,
            vec![delta("later", b"x")], vec![], Some(time()), None),
            Err(LedgerError::WriterDegraded(r)) if r.code.code() == 542));
        assert_eq!(writer.calls.get(), 0);
        assert_eq!(store.all_heads(), before);
        assert_eq!(fs::read(&ordinary).unwrap(), replacement);
        assert_eq!(fs::read(&snapshot).unwrap(), original);
        drop(store);
        let mut reopened = LedgerStore::open(&dir, "local_testfs").unwrap();
        assert_eq!(reopened.head(fil), extended);
        assert_eq!(reopened.head(reg), before[&reg]);
        assert_eq!(reopened.commit_staged_transaction("other").unwrap(), receipts);
    }
}

#[test]
fn witnessed_history_survives_supersession_and_cannot_be_retired_by_repair() {
    for (combined, subject) in [(false, "*"), (false, "used"), (true, "*"), (true, "used")] {
        let dir = directory("witness-retirement");
        let mut store = baseline(&dir);
        let reg = ContextId::CellReg;
        append(&mut store, reg, "used", "registry");
        let used = store.head(reg);
        witnessed_filing(&mut store, combined, subject);
        // Both the original subject and a previously absent subject change.
        // Neither change invalidates the filing's original submission cut.
        store.append_batch(reg, "supersede", "registry", "rev2", hash::hash(b"stack"),
            DurabilityClass::Durable, vec![delta("used", b"new"), delta("unseen", b"first")],
            vec![], Some(time())).unwrap();
        let before = store.all_heads();
        let source = store.active_segment_path(reg);
        let original = fs::read(&source).unwrap();
        drop(store);
        let mut store = LedgerStore::open(&dir, "local_testfs").unwrap();
        assert_eq!(store.all_heads(), before);
        assert_eq!(store.subject_head(reg, "used").seq, 2);
        assert_eq!(store.subject_head(reg, "unseen").seq, 2);
        let review = |head: ContextHead| F2Disposition::StoppedPossiblyCommitted {
            context: reg, verified_prefix_seq: head.seq, verified_head_digest: head.digest,
            damaged_seq: head.seq + 1, source_digest: hash::hash(&original),
            reason: "reviewed prefix".into(),
        };
        let unsafe_plan = store.repair_prepare(reg, &review(ContextHead::GENESIS), vec![]).unwrap();
        assert!(matches!(store.repair_run(&unsafe_plan, unsafe_plan.plan_digest),
            Err(LedgerError::InvalidRepairPlan { detail }) if detail.contains("witness")
                && detail.contains("CELL-FIL") && detail.contains("CELL-REG")));
        assert_eq!(store.all_heads(), before);
        assert!(!source.with_file_name("gen-000002.seg").exists());
        assert_eq!(fs::read(&source).unwrap(), original);

        let plan = store.repair_prepare(reg, &review(used), vec![]).unwrap();
        let receipt = store.repair_run(&plan, plan.plan_digest).unwrap();
        assert_eq!(receipt.restored_head, used);
        assert_eq!(store.subject_head(reg, "unseen"), ContextHead::GENESIS);
        append(&mut store, reg, "after-repair", "registry");
        let expected = store.all_heads();
        drop(store);
        let mut restored = LedgerStore::open(&dir, "local_testfs").unwrap();
        assert_eq!(restored.all_heads(), expected);
        assert_eq!(restored.subject_head(reg, "used"), used);
        if combined {
            assert_eq!(restored.commit_staged_transaction("witnessed").unwrap().len(), 2);
            assert_eq!(restored.all_heads(), expected);
        }
        assert_eq!(fs::read(&source).unwrap(), original);
    }
}

#[test]
fn reopening_requires_the_exact_witness_provider_even_without_a_service_anchor() {
    for combined in [false, true] {
        let dir = directory("witness-reopen");
        let mut store = baseline(&dir);
        let reg = ContextId::CellReg;
        append(&mut store, reg, "used", "registry");
        witnessed_filing(&mut store, combined, "used");
        let before = store.all_heads();
        let mut alternate = store.batches_for(reg).to_vec();
        alternate[0].deltas[0].payload = b"alternative".to_vec();
        let (fork, _) = fpline_ledger::encode_segment(reg, &alternate, 2).unwrap();
        let provider = store.active_segment_path(reg);
        let consumer = store.active_segment_path(ContextId::CellFil);
        let retained = fs::read(&consumer).unwrap();
        drop(store);
        let saved = dir.join("original.seg");
        fs::rename(&provider, &saved).unwrap();
        for missing in [true, false] {
            if !missing {
                fs::write(&provider, &fork).unwrap();
            }
            let error = LedgerStore::open(&dir, "local_testfs").err().expect("lost witness");
            assert_eq!(error.exit_code(), 4);
            let message = error.to_string();
            assert!(message.contains("FPLINE-REF-542") && message.contains("CELL-FIL")
                && message.contains("CELL-REG"), "{message}");
            assert_eq!(fs::read(&consumer).unwrap(), retained);
            if missing {
                assert!(!provider.exists());
            } else {
                assert_eq!(fs::read(&provider).unwrap(), fork);
                fs::rename(&provider, dir.join("alternate.seg")).unwrap();
            }
        }
        fs::rename(saved, provider).unwrap();
        assert_eq!(LedgerStore::open(&dir, "local_testfs").unwrap().all_heads(), before);
    }
}

#[test]
fn changed_active_bytes_stop_writes_before_publication_and_survive_reviewed_recovery() {
    let ctx = ContextId::CellFil;
    for snapshot in [false, true] {
        for combined in [false, true] {
            let dir = directory("changed-active-segment");
            let mut store = baseline(&dir);
            if snapshot {
                stage(&mut store, "initial", entries()).unwrap();
                store.commit_staged_transaction("initial").unwrap();
            }
            let before = store.all_heads();
            let path = store.active_segment_path(ctx);
            let mut damaged = fs::read(&path).unwrap();
            drop(store);
            let mut store = LedgerStore::open(&dir, "local_testfs").unwrap();
            assert_eq!(store.active_segment_path(ctx), path);
            let mut members = entries();
            members[0].1 = "next-source".into();
            members[1].1 = "next-filing".into();
            if combined {
                stage(&mut store, "pending", members).unwrap();
            }
            damaged.extend_from_slice(&[0xfa, 0xce]);
            fs::rename(&path, dir.join("healthy.seg")).unwrap();
            fs::write(&path, &damaged).unwrap();
            let error = if combined {
                store.commit_staged_transaction("pending").unwrap_err()
            } else {
                store.append_batch(ctx, "next-filing", "filing-writer", "test-rev",
                    hash::hash(b"stack"), DurabilityClass::Durable, vec![delta("next", b"new")],
                    vec![], Some(time())).unwrap_err()
            };
            assert!(matches!(error, LedgerError::WriterDegraded(ref r) if r.code.code() == 542));
            assert_eq!(store.all_heads(), before);
            assert!(store.is_degraded(ctx).is_some());
            assert!(store.is_degraded(ContextId::CellSrc).is_none());
            assert_eq!(store.active_segment_path(ctx), path);
            assert_eq!(fs::read(&path).unwrap(), damaged);
            if snapshot {
                assert_eq!(commit_paths(&dir).len(), 1);
            } else {
                assert!(!dir.join("combiner").exists());
            }

            let (diagnosis, bytes) = store.inspect_active_segment(ctx).unwrap();
            assert_eq!(bytes, damaged);
            let plan = store.repair_prepare(ctx, &diagnosis, vec![]).unwrap();
            assert_eq!(plan.verified_prefix_seq, before[&ctx].seq);
            let receipt = store.repair_run(&plan, plan.plan_digest).unwrap();
            assert_eq!(receipt.retained_old_segment, path);
            assert_eq!(receipt.restored_head, before[&ctx]);
            if combined {
                assert_eq!(store.commit_staged_transaction("pending").unwrap().len(), 2);
            } else {
                append(&mut store, ctx, "next-filing", "filing-writer");
            }
            let after = store.all_heads();
            assert_eq!(after[&ctx].seq, before[&ctx].seq + 1);
            drop(store);
            let restored = LedgerStore::open(&dir, "local_testfs").unwrap();
            assert_eq!(restored.all_heads(), after);
            assert_eq!(fs::read(&path).unwrap(), damaged);
        }
    }
}

#[test]
fn a_damaged_witness_provider_blocks_the_dependent_write_without_degrading_the_consumer() {
    let dir = directory("live-provider");
    let mut store = baseline(&dir);
    let reg = ContextId::CellReg;
    append(&mut store, reg, "used", "registry");
    let before = store.all_heads();
    let provider = store.active_segment_path(reg);
    let mut damaged = fs::read(&provider).unwrap();
    let consumer = store.active_segment_path(ContextId::CellFil);
    let untouched = fs::read(&consumer).unwrap();
    // Same size and valid batch prefix, corrupt footer.
    *damaged.last_mut().unwrap() ^= 1;
    fs::rename(&provider, dir.join("prior.seg")).unwrap();
    fs::write(&provider, &damaged).unwrap();
    let witness = HeadWitness {
        context: reg, subject: "used".into(),
        expected_seq: before[&reg].seq, expected_digest: before[&reg].digest,
    };
    let error = store.append_batch(ContextId::CellFil, "new", "filing-writer", "rev",
        hash::hash(b"stack"), DurabilityClass::Durable, vec![delta("new", b"new")],
        vec![witness], Some(time())).unwrap_err();
    assert_eq!(error.exit_code(), 4);
    assert!(store.is_degraded(reg).is_some());
    assert!(store.is_degraded(ContextId::CellFil).is_none());
    assert_eq!(store.all_heads(), before);
    assert_eq!(fs::read(&provider).unwrap(), damaged);
    assert_eq!(fs::read(&consumer).unwrap(), untouched);
    append(&mut store, ContextId::CellFil, "independent", "filing-writer");
    assert_eq!(store.head(ContextId::CellFil).seq, before[&ContextId::CellFil].seq + 1);
}

#[test]
fn newer_generations_fence_stale_writers_and_survive_conflicting_repairs() {
    let ctx = ContextId::CellFil;
    for generation in [2, 9] {
        let dir = directory("stale-generation");
        let mut store = baseline(&dir);
        let before = store.all_heads();
        let path = store.active_segment_path(ctx);
        let original = fs::read(&path).unwrap();
        let mut fork = store.batches_for(ctx).to_vec();
        fork[0].batch_id = "other-filing".into();
        let (other, _) = fpline_ledger::encode_segment(ctx, &fork, 2).unwrap();
        let newer = path.with_file_name(format!("gen-{generation:06}.seg"));
        fs::write(&newer, &other).unwrap();
        assert!(matches!(store.inspect_active_segment(ctx), Err(LedgerError::WriterDegraded(_))));
        assert!(store.is_degraded(ctx).is_none(), "inspection must not mutate writer state");
        let err = store.append_batch(ctx, "stale", "filing-writer", "test-rev",
            hash::hash(b"stack"), DurabilityClass::Durable, vec![delta("next", b"new")],
            vec![], Some(time())).unwrap_err();
        assert!(matches!(err, LedgerError::WriterDegraded(ref r) if r.code.code() == 542));
        assert_eq!(store.all_heads(), before);
        assert_eq!(fs::read(&path).unwrap(), original);
        assert_eq!(fs::read(&newer).unwrap(), other);

        let disposition = F2Disposition::StoppedPossiblyCommitted {
            context: ctx, verified_prefix_seq: 0, verified_head_digest: ContextHead::GENESIS.digest,
            damaged_seq: 1, source_digest: hash::hash(&original), reason: "reviewed loss".into(),
        };
        let plan = store.repair_prepare(ctx, &disposition, vec!["anc_0000000000000001".into()]).unwrap();
        assert!(matches!(store.repair_run(&plan, plan.plan_digest),
            Err(LedgerError::InvalidRepairPlan { detail }) if detail.contains("generation")));
        assert_eq!(store.all_heads(), before);
        assert_eq!(fs::read(&path).unwrap(), original);
        assert_eq!(fs::read(&newer).unwrap(), other);
        let marker = path.with_file_name("gen-000002.retirement");
        assert!(!marker.exists());
        let repaired = path.with_file_name("gen-000002.seg");
        if generation > 2 {
            assert!(!repaired.exists());
        }

        // Resolve the conflict, then retry with the exact generation already
        // visible as it could be after an interrupted directory flush.
        let retained = dir.join("other.seg");
        fs::rename(&newer, &retained).unwrap();
        let (empty, _) = fpline_ledger::encode_segment(ctx, &[], 2).unwrap();
        fs::write(&repaired, &empty).unwrap();
        let receipt = store.repair_run(&plan, plan.plan_digest).unwrap();
        assert_eq!(receipt.restored_head, ContextHead::GENESIS);
        assert_eq!(receipt.new_generation, 2);
        assert_eq!(fs::read(&repaired).unwrap(), empty);
        assert!(marker.is_file());
        append(&mut store, ctx, "post-repair", "filing-writer");
        let after = store.all_heads();
        assert_ne!(after[&ctx], before[&ctx]);
        drop(store);
        assert_eq!(LedgerStore::open(&dir, "local_testfs").unwrap().all_heads(), after);
        assert_eq!(fs::read(&path).unwrap(), original);
        assert_eq!(fs::read(&retained).unwrap(), other);
    }
}

#[test]
fn an_unchanged_legacy_segment_accepts_an_append_and_reopens_with_the_same_prefix() {
    let dir = directory("legacy-segment");
    let store = baseline(&dir);
    let ctx = ContextId::CellFil;
    let path = store.active_segment_path(ctx);
    let before = store.head(ctx);
    let (legacy, _) = fpline_ledger::encode_segment(ctx, store.batches_for(ctx), 1).unwrap();
    drop(store);
    assert_ne!(fs::read(&path).unwrap(), legacy);
    fs::rename(&path, dir.join("previous.seg")).unwrap();
    fs::write(&path, &legacy).unwrap();

    let mut store = LedgerStore::open(&dir, "local_testfs").unwrap();
    assert_eq!(store.head(ctx), before);
    append(&mut store, ctx, "next", "filing-writer");
    let current = path.with_file_name("gen-000002.seg");
    assert_eq!(store.active_segment_path(ctx), current);
    assert_eq!(fs::read(&path).unwrap(), legacy);
    let journal = path.with_file_name("gen-000002.migration");
    let intent = fs::read_to_string(&journal).unwrap();
    assert_eq!(intent, format!("fpline.migration/1\nCELL-FIL\n2\n2\n{}\n1:{}\n",
        hash::hash(&legacy), before.digest));
    let (upgraded, _) = fpline_ledger::encode_segment(ctx, store.batches_for(ctx), 2).unwrap();
    assert_eq!(fs::read(&current).unwrap(), upgraded);
    let expected = store.head(ctx);
    assert_eq!(expected.seq, 2);
    drop(store);
    let mut reopened = LedgerStore::open(&dir, "local_testfs").unwrap();
    assert_eq!(reopened.head(ctx), expected);
    assert_eq!(reopened.batches_for(ctx)[0].digest(), before.digest);
    append(&mut reopened, ctx, "third", "filing-writer");
    assert_eq!(reopened.active_segment_path(ctx), current);
    assert_eq!(fs::read(&path).unwrap(), legacy);
    assert_eq!(fs::read_to_string(journal).unwrap(), intent);
}

#[test]
fn every_migration_boundary_retains_the_source_and_reconciles_a_single_append() {
    let ctx = ContextId::CellFil;
    let setup = |dir: &Path| {
        let store = baseline(dir);
        let path = store.active_segment_path(ctx);
        let (legacy, _) = fpline_ledger::encode_segment(ctx, store.batches_for(ctx), 1).unwrap();
        drop(store);
        fs::rename(&path, dir.join("previous.seg")).unwrap();
        fs::write(&path, &legacy).unwrap();
        (LedgerStore::open(dir, "local_testfs").unwrap(), path, legacy)
    };
    let migrate = |store: &mut LedgerStore, fs: &mut BoundaryFs| {
        store.append_batch_with_fs(fs, ctx, "next", "filing-writer", "test-rev",
            hash::hash(b"stack"), DurabilityClass::Durable, vec![delta("next", b"next")],
            vec![], Some(time()), None)
    };
    let (mut control, _, _) = setup(&directory("migration-control"));
    #[cfg(unix)]
    {
        let dir = directory("migration-displacement");
        let (mut writer, path, legacy) = setup(&dir);
        let context = writer.context_dir(ctx);
        let mut fault = BoundaryFs::displacing(&context, 1, &context);
        assert_eq!(migrate(&mut writer, &mut fault).unwrap_err().exit_code(), 9);
        assert!(writer.is_degraded(ctx).is_some());
        assert_eq!(fs::read_dir(&context).unwrap().count(), 0);
        drop(writer);
        fs::rename(&context, dir.join("replacement")).unwrap();
        fs::rename(context.with_extension("displaced"), &context).unwrap();
        assert_eq!(fs::read(&path).unwrap(), legacy);
        assert!(context.join("gen-000002.migration").is_file());
        assert!(!context.join("gen-000002.seg").exists());
        let mut recovered = LedgerStore::open(&dir, "local_testfs").unwrap();
        assert_eq!(recovered.head(ctx).seq, 1);
        assert_eq!(migrate(&mut recovered, &mut BoundaryFs::new(None)).unwrap().seq, 2);
        assert_eq!(fs::read(path).unwrap(), legacy);
    }
    let mut fs_log = BoundaryFs::new(None);
    let receipt = migrate(&mut control, &mut fs_log).unwrap();
    assert_eq!(receipt.segment_file, "gen-000002.seg");
    let operations = fs_log.operations.into_inner();
    assert_eq!(operations.iter().filter(|op| **op == "rename").count(), 2);
    for (index, operation) in operations.iter().enumerate() {
        let dir = directory("migration-fault");
        let (mut store, path, legacy) = setup(&dir);
        let before = store.head(ctx);
        let err = migrate(&mut store, &mut BoundaryFs::new(Some(index))).unwrap_err();
        assert_eq!(err.exit_code(), 9, "{operation} at {index}");
        assert_eq!(store.head(ctx), before);
        assert!(store.is_degraded(ctx).is_some());
        assert_eq!(fs::read(&path).unwrap(), legacy);
        let visible = path.with_file_name("gen-000002.seg").exists();
        if visible {
            assert!(path.with_file_name("gen-000002.migration").is_file());
        }
        drop(store);
        let mut recovered = LedgerStore::open(&dir, "local_testfs").unwrap();
        assert_eq!(recovered.head(ctx).seq, if visible { 2 } else { 1 });
        if !visible {
            append(&mut recovered, ctx, "next", "filing-writer");
        }
        drop(recovered);
        let reopened = LedgerStore::open(&dir, "local_testfs").unwrap();
        assert_eq!(reopened.head(ctx), control.head(ctx));
        let [first, next] = reopened.batches_for(ctx) else { panic!("expected one migration append") };
        assert_eq!(first.digest(), before.digest);
        assert_eq!(next.batch_id, "next");
        assert_eq!(next.prev_hash, before.digest);
        assert_eq!(fs::read(&path).unwrap(), legacy);
    }
}

#[test]
fn a_conflicting_migration_intent_cannot_be_replaced_by_an_append() {
    let dir = directory("migration-conflict");
    let store = baseline(&dir);
    let ctx = ContextId::CellFil;
    let path = store.active_segment_path(ctx);
    let before = store.head(ctx);
    let (legacy, _) = fpline_ledger::encode_segment(ctx, store.batches_for(ctx), 1).unwrap();
    drop(store);
    fs::rename(&path, dir.join("previous.seg")).unwrap();
    fs::write(&path, &legacy).unwrap();
    let intent = path.with_file_name("gen-000002.migration");
    let other = b"unresolved earlier migration";
    fs::write(&intent, other).unwrap();
    let mut reopened = LedgerStore::open(&dir, "local_testfs").unwrap();
    let err = reopened.append_batch(ctx, "next", "filing-writer", "test-rev",
        hash::hash(b"stack"), DurabilityClass::Durable, vec![delta("next", b"next")],
        vec![], Some(time())).unwrap_err();
    assert!(matches!(err, LedgerError::PersistenceFault {
        cause: PersistFault::VerificationFailed { .. }, ..
    }));
    assert!(reopened.is_degraded(ctx).is_some());
    assert_eq!(reopened.head(ctx), before);
    assert!(!path.with_file_name("gen-000002.seg").exists());
    assert_eq!(fs::read(&path).unwrap(), legacy);
    assert_eq!(fs::read(&intent).unwrap(), other);
}

#[test]
fn migration_recognizes_a_legacy_footer_or_a_legacy_batch_in_a_mixed_segment() {
    let ctx = ContextId::CellFil;
    for (batch_version, footer_version) in [(1, 2), (2, 1)] {
        let dir = directory("mixed-version");
        let store = baseline(&dir);
        let path = store.active_segment_path(ctx);
        let batches = store.batches_for(ctx);
        let (mut mixed, footer) = fpline_ledger::encode_segment(ctx, batches, batch_version).unwrap();
        mixed.truncate(4 + batches[0].encode_frame(batch_version).unwrap().len());
        let frame = footer.encode_frame(footer_version).unwrap();
        mixed.extend_from_slice(&(frame.len() as u32).to_le_bytes());
        mixed.extend_from_slice(&frame);
        drop(store);
        fs::rename(&path, dir.join("current.seg")).unwrap();
        fs::write(&path, &mixed).unwrap();
        let mut reopened = LedgerStore::open(&dir, "local_testfs").unwrap();
        append(&mut reopened, ctx, "migrated", "filing-writer");
        assert_eq!(reopened.active_segment_name(ctx), "gen-000002.seg");
        assert_eq!(fs::read(&path).unwrap(), mixed);
    }
}

#[test]
fn a_surviving_reference_to_a_torn_suffix_requires_review_even_after_restart() {
    let ctx = ContextId::CellReg;
    let dir = directory("referenced-tail");
    let mut store = baseline(&dir);
    append(&mut store, ctx, "first", "registry");
    append(&mut store, ctx, "used", "registry");
    let used = store.head(ctx);
    let mut fact = delta("fact", b"filing");
    fact.refs.push(ContextRef { context: ctx, seq: used.seq, digest: used.digest });
    store.append_batch(ContextId::CellFil, "dependent", "filing-writer", "rev", hash::hash(b"stack"),
        DurabilityClass::Durable, vec![fact], vec![], Some(time())).unwrap();
    let path = store.active_segment_path(ctx);
    let first_end = 4 + store.batches_for(ctx)[0].encode_frame(2).unwrap().len();
    let torn = fs::read(&path).unwrap()[..first_end + 9].to_vec();
    drop(store);
    fs::rename(&path, dir.join("original.seg")).unwrap();
    fs::write(&path, &torn).unwrap();
    let mut reopened = LedgerStore::open(&dir, "local_testfs").unwrap();
    assert!(reopened.is_degraded(ctx).is_some());
    assert_eq!(reopened.head(ctx).seq, 1);
    let (report, bytes) = reopened.inspect_active_segment(ctx).unwrap();
    assert!(matches!(report, F2Disposition::StoppedPossiblyCommitted {
        verified_prefix_seq: 1, damaged_seq: 2, ..
    }));
    assert_eq!(bytes, torn);
    let plan = reopened.repair_prepare(ctx, &report, vec![]).unwrap();
    assert!(matches!(reopened.repair_run(&plan, plan.plan_digest),
        Err(LedgerError::InvalidRepairPlan { detail }) if detail.contains("reference")));
    assert_eq!(fs::read(&path).unwrap(), torn);
    assert!(!path.with_file_name("gen-000002.seg").exists());
}

#[test]
fn live_marker_loss_blocks_retries_repairs_and_new_writes_even_after_rollover() {
    let dir = directory("live-marker");
    let mut store = baseline(&dir);
    stage(&mut store, "first", entries()).unwrap();
    let receipts = store.commit_staged_transaction("first").unwrap();
    let marker = commit_paths(&dir).pop().unwrap();
    let decision = fs::read(&marker).unwrap();
    let ctx = ContextId::CellSrc;
    append(&mut store, ctx, "ordinary", "source-writer");
    let before = store.all_heads();
    let path = store.active_segment_path(ctx);
    let original = fs::read(&path).unwrap();
    let disposition = F2Disposition::StoppedPossiblyCommitted {
        context: ctx, verified_prefix_seq: before[&ctx].seq, verified_head_digest: before[&ctx].digest,
        damaged_seq: before[&ctx].seq + 1, source_digest: hash::hash(&original),
        reason: "reviewed full prefix".into(),
    };
    let plan = store.compute_repair_plan(ctx, &disposition, vec![]).unwrap();
    stage(&mut store, "pending", entries()).unwrap();
    let saved = marker.with_extension("saved");
    fs::rename(&marker, &saved).unwrap();
    for missing in [true, false] {
        if !missing {
            let mut corrupt = decision.clone();
            *corrupt.last_mut().unwrap() ^= 1;
            fs::write(&marker, &corrupt).unwrap();
        }
        for id in ["first", "pending"] {
            assert!(matches!(store.commit_staged_transaction(id), Err(LedgerError::CombinerIntegrity { .. })));
        }
        assert!(matches!(store.inspect_active_segment(ctx), Err(LedgerError::CombinerIntegrity { .. })));
        assert!(matches!(store.repair_run(&plan, plan.plan_digest), Err(LedgerError::CombinerIntegrity { .. })));
        let err = store.append_batch(ctx, "another", "source-writer", "test-rev",
            hash::hash(b"stack"), DurabilityClass::Durable, vec![delta("new", b"new")],
            vec![], Some(time())).unwrap_err();
        assert!(matches!(err, LedgerError::CombinerIntegrity { .. }));
        assert_eq!(store.all_heads(), before);
        assert_eq!(fs::read(&path).unwrap(), original);
        assert!(!path.with_file_name("gen-000003.seg").exists());
        assert_eq!(commit_paths(&dir).len(), usize::from(!missing));
    }
    fs::rename(&marker, marker.with_extension("corrupt")).unwrap();
    fs::rename(saved, marker).unwrap();
    assert_eq!(store.commit_staged_transaction("first").unwrap(), receipts);
    assert_eq!(store.commit_staged_transaction("pending").unwrap().len(), 2);
    let after = store.all_heads();
    assert_eq!(after[&ctx].seq, before[&ctx].seq + 1);
    drop(store);
    assert_eq!(LedgerStore::open(&dir, "local_testfs").unwrap().all_heads(), after);
}

#[test]
fn a_retry_or_an_append_through_a_sibling_cannot_hide_a_lost_witness() {
    let dir = directory("indirect-witness");
    let mut store = baseline(&dir);
    let reg = ContextId::CellReg;
    append(&mut store, reg, "used", "registry");
    witnessed_filing(&mut store, true, "used");
    let ctx = ContextId::CellSrc;
    append(&mut store, ctx, "ordinary", "source-writer");
    let before = store.all_heads();
    let source = store.active_segment_path(ctx);
    let original = fs::read(&source).unwrap();
    let provider = store.active_segment_path(reg);
    let saved = dir.join("saved-registry.seg");
    fs::rename(&provider, &saved).unwrap();

    // CELL-SRC only reaches CELL-REG via the CELL-FIL transaction member.
    let err = store.append_batch(ctx, "after", "source-writer", "test-rev",
        hash::hash(b"stack"), DurabilityClass::Durable, vec![delta("new", b"new")],
        vec![], Some(time())).unwrap_err();
    assert!(matches!(err, LedgerError::WriterDegraded(ref r) if r.code.code() == 542));
    assert!(store.is_degraded(reg).is_some());
    assert!(store.is_degraded(ctx).is_none());
    assert!(matches!(store.commit_staged_transaction("witnessed"), Err(LedgerError::WriterDegraded(_))));
    assert_eq!(store.all_heads(), before);
    assert_eq!(fs::read(&source).unwrap(), original);
    assert!(!provider.exists());
    append(&mut store, ContextId::CellDec, "unrelated", "decision-writer");
    let expected = store.all_heads();
    drop(store);
    fs::rename(saved, provider).unwrap();
    let mut reopened = LedgerStore::open(&dir, "local_testfs").unwrap();
    assert_eq!(reopened.all_heads(), expected);
    assert_eq!(reopened.commit_staged_transaction("witnessed").unwrap().len(), 2);
    append(&mut reopened, ctx, "after", "source-writer");
    assert_eq!(reopened.head(ctx).seq, before[&ctx].seq + 1);
}

#[test]
fn staged_transaction_prevents_automatic_torn_tail_quarantine() {
    let dir = directory("staged-tail");
    let mut store = baseline(&dir);
    let context = ContextId::CellFil;
    let path = store.active_segment_path(context);
    let mut tail = fs::read(&path).unwrap();
    tail.extend_from_slice(&[0xff, 0x01]);
    fs::rename(&path, dir.join("original.seg")).unwrap();
    fs::write(&path, &tail).unwrap();
    assert!(matches!(store.inspect_active_segment(context).unwrap().0,
        F2Disposition::QuarantinedTornTail { verified_prefix_seq: 1, .. }));
    stage(&mut store, "tx-pending", entries()).unwrap();
    let (diagnosis, bytes) = store.inspect_active_segment(context).unwrap();
    assert!(matches!(diagnosis, F2Disposition::StoppedPossiblyCommitted {
        verified_prefix_seq: 1, damaged_seq: 2, ..
    }));
    assert_eq!(bytes, tail);
    assert_eq!(fs::read(&path).unwrap(), tail);
}

#[test]
fn unjournaled_legacy_cross_context_history_fails_closed_without_rewriting_bytes() {
    let dir = directory("legacy-transaction");
    let store = baseline(&dir);
    let path = store.active_segment_path(ContextId::CellSrc);
    let mut legacy = store.batches_for(ContextId::CellSrc).to_vec();
    legacy[0].combiner_tx_id = Some("old-partial-commit".into());
    let (bytes, _) = fpline_ledger::encode_segment(ContextId::CellSrc, &legacy, 2).unwrap();
    drop(store);
    fs::write(&path, &bytes).unwrap();
    assert!(matches!(LedgerStore::open(&dir, "local_testfs"), Err(LedgerError::CombinerIntegrity { .. })));
    assert_eq!(fs::read(&path).unwrap(), bytes);
}

#[test]
fn first_ordinary_append_after_a_transaction_syncs_the_context_directory_entry() {
    let dir = directory("ordinary-parent-flush");
    let mut store = LedgerStore::open(&dir, "local_testfs").unwrap();
    stage(&mut store, "tx-before-ordinary", entries()).unwrap();
    store.commit_staged_transaction("tx-before-ordinary").unwrap();
    let before = heads(&store);
    let member = store.active_segment_path(ContextId::CellSrc);
    assert!(!store.context_dir(ContextId::CellSrc).exists());
    let mut fault = BoundaryFs::new(Some(0));
    let error = store.append_batch_with_fs(
        &mut fault, ContextId::CellSrc, "first-ordinary", "source-writer", "test-rev",
        hash::hash(b"stack"), DurabilityClass::Durable, vec![delta("next", b"next")],
        vec![], Some(time()), None,
    ).unwrap_err();
    assert_eq!(error.exit_code(), 9);
    assert_eq!(fault.operations.borrow().as_slice(), ["directory-flush"]);
    assert_eq!(heads(&store), before);
    assert_eq!(store.active_segment_path(ContextId::CellSrc), member);
    drop(store);
    let mut reopened = LedgerStore::open(&dir, "local_testfs").unwrap();
    assert_eq!(heads(&reopened), before);
    assert!(reopened.context_dir(ContextId::CellSrc).is_dir());
    // Mere directory existence after a failed flush does not authorize a retry.
    let mut still_failing = BoundaryFs::new(Some(0));
    let retry = reopened.append_batch_with_fs(
        &mut still_failing, ContextId::CellSrc, "first-ordinary", "source-writer", "test-rev",
        hash::hash(b"stack"), DurabilityClass::Durable, vec![delta("next", b"next")],
        vec![], Some(time()), None,
    ).unwrap_err();
    assert_eq!(retry.exit_code(), 9);
    assert_eq!(heads(&reopened), before);
}
