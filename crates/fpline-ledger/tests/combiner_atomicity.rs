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
}

impl BoundaryFs {
    fn new(fail_at: Option<usize>) -> Self {
        Self { os: OsDurableFs::new(), fail_at, calls: Cell::new(0), operations: RefCell::new(Vec::new()) }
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
        self.boundary("directory-flush")?;
        self.os.flush_dir(path, mode)
    }
    fn remove_file(&mut self, path: &Path) -> Result<(), PersistFault> {
        // Failed publication may discard its own temporary file; these cleanups
        // do not participate in the successful protocol's boundary numbering.
        self.os.remove_file(path)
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
    }
    assert_eq!(operation_count, operations.len());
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
