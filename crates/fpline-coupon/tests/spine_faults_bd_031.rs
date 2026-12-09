#![forbid(unsafe_code)]

//! Comprehensive M0 Trench spine fault-injection rehearsal test suite for `BD-031`
//! (`fpl-bd-031-2wa`, rehearsing `GATE-TRENCH-LAB-01` on `fpline-ledger`, `fpline-object`,
//! `fpline-projection`, `fpline-automata`, and `fpline-runtime` via `fpline-lab::FaultDurableFs`).
//!
//! Housed in `fpline-coupon` (Layer T) to respect `xtask check-layers` (`fpline-lab`'s
//! production dependency allowlist permits only `fpline-runtime` + its lab runtime).
//! Keeps deployment status strictly `unsupported` (`BackendSupportStatus::CandidateOnly`)
//! pending independent M1 `GATE-TRENCH-LAB-01` (`BD-109`) and the owner support ADR (`OPEN-SUB-13`).

use fpline_automata::{
    AutomatonTable, ObligationKind, ObligationLedger, ObligationTransition, TransitionDisposition,
};
use fpline_core::Digest;
use fpline_core::hash::{Hasher, hash};
use fpline_lab::{DiskFaultMode, FaultDurableFs};
use fpline_ledger::{
    ContextId, DeltaRecord, F2Disposition, HeadWitness, LedgerError, LedgerStore,
    verify_segment_bytes,
};
use fpline_object::CasStore;
use fpline_projection::{
    FilingFactRow, FilingQuery, ProjectionBatch, ProjectionCut, ProjectionError, ProjectionEvent,
    ProjectionStore, RegisteredScale,
};
use fpline_runtime::storage::{
    BackendManifest, BackendSupportStatus, DurabilityClass, FlushMode, IntegrityCheck,
    publish_durable_with_fs,
};
use fpline_time::{Instant, TimeEvidence, TimeSource};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("workspace root")
        .to_path_buf()
}

fn fresh_scratch(label: &str) -> PathBuf {
    let base = std::env::var_os("BIG_SCRATCH")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let dir = base.join(format!("fpline-bd031-unit-{label}-{}-{nanos}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("create scratch dir");
    dir
}

fn sample_delta(subject: &str, body: &str) -> DeltaRecord {
    DeltaRecord {
        kind: "filing.fact".into(),
        lane: "public".into(),
        subject: subject.into(),
        cas_root: None,
        refs: vec![],
        payload: body.as_bytes().to_vec(),
    }
}

fn head_witness(store: &LedgerStore, ctx: ContextId) -> HeadWitness {
    let h = store.head(ctx);
    HeadWitness {
        context: ctx,
        subject: "*".into(),
        expected_seq: h.seq,
        expected_digest: h.digest,
    }
}

fn sample_fact_batch(seq: u64, seed: u64, dig: Digest) -> ProjectionBatch {
    ProjectionBatch {
        context: "CELL-FIL".into(),
        seq,
        batch_digest: *dig.as_bytes(),
        events: vec![ProjectionEvent::UpsertFilingFact(FilingFactRow {
            fact_id: format!("ff-{seed}-{seq}"),
            context: "CELL-FIL".into(),
            seq,
            company_id: "C000640".into(),
            form_kind: "Form2".into(),
            report_year: 2026,
            schedule: "S200".into(),
            line_code: "L010".into(),
            account: "400".into(),
            amount_mantissa: 10_000 + i128::from(seed),
            amount_scale: 2,
            amount_unit: "USD".into(),
            source_cas_digest: *dig.as_bytes(),
            effective_utc_ns: 1_767_225_600_000_000_000,
            decision_utc_ns: 1_767_225_600_000_000_000,
        })],
    }
}

fn fixed_time_evidence() -> TimeEvidence {
    TimeEvidence::new(TimeSource::Manual, Instant::from_unix_seconds(1_796_731_200), None)
        .expect("time evidence")
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct SupportAdrRef {
    adr_id: String,
    qualified_manifest_digest: Digest,
    is_m1_gate_trench_lab_01: bool,
}

/// Pure BDF-004 backend admission gate for candidate M0 vs qualified M1 support claims.
fn admit_backend_support(
    target: &BackendManifest,
    evidence_manifest_digest: Digest,
    evidence_is_m0_rehearsal: bool,
    adr: Option<&SupportAdrRef>,
) -> (&'static str, &'static str) {
    if target.digest() != evidence_manifest_digest {
        return ("unsupported", "manifest_digest_mismatch");
    }
    if evidence_is_m0_rehearsal {
        return ("unsupported", "m0_rehearsal_cannot_close_m1_gate");
    }
    match adr {
        None => ("unsupported", "missing_support_adr"),
        Some(a) if a.adr_id.trim().is_empty() => ("unsupported", "empty_adr_id"),
        Some(a) if !a.is_m1_gate_trench_lab_01 => ("unsupported", "adr_not_m1_gate_qualified"),
        Some(a) if a.qualified_manifest_digest != target.digest() => {
            ("unsupported", "adr_cites_different_backend")
        }
        Some(_) => ("supported", "qualified"),
    }
}

// ---------------------------------------------------------------------------
// 1. All 8 unit tests explicitly named in BD-031
// ---------------------------------------------------------------------------

#[test]
fn lost_dirent_pre_ack() {
    for mode in [FlushMode::PosixFsyncDir, FlushMode::DarwinFullFsync] {
        let mut fs = FaultDurableFs::new(mode);
        let dir = Path::new("/trench/cell-fil");
        let base = b"committed-seq-1";
        let next = b"unacked-seq-2";
        publish_durable_with_fs(
            &mut fs, dir, "gen-1.seg", base, IntegrityCheck::Blake3(hash(base)), DurabilityClass::Durable, false,
        ).expect("base durable");

        // Rename lands in volatile namespace, then directory flush fails before ack.
        fs.arm_fault(DiskFaultMode::DirFlushError);
        let err = publish_durable_with_fs(
            &mut fs, dir, "gen-2.seg", next, IntegrityCheck::Blake3(hash(next)), DurabilityClass::Durable, false,
        );
        assert!(err.is_err(), "dir flush failure must prevent acknowledgement");
        fs.simulate_crash();
        assert!(!fs.durable_files().contains_key(&dir.join("gen-2.seg")), "un-synced dirent must vanish on crash");
        assert_eq!(fs.durable_files().get(&dir.join("gen-1.seg")).map(Vec::as_slice), Some(base.as_slice()));
    }
}

#[test]
fn corrupted_committed_receipt() {
    let work = fresh_scratch("corrupt_rcpt");
    let mut store = LedgerStore::open(work.join("ledger"), "ext4-local").expect("open");
    let w1 = head_witness(&store, ContextId::CellFil);
    let rcpt1 = store.append_batch(
        ContextId::CellFil, "bat-1", "w-fil", "rev1", hash(b"lock"),
        DurabilityClass::Durable, vec![sample_delta("s1", "{\"v\":1}")], vec![w1], Some(fixed_time_evidence()),
    ).expect("bat-1");
    let w2 = head_witness(&store, ContextId::CellFil);
    let rcpt2 = store.append_batch(
        ContextId::CellFil, "bat-2", "w-fil", "rev1", hash(b"lock"),
        DurabilityClass::Durable, vec![sample_delta("s2", "{\"v\":2}")], vec![w2], Some(fixed_time_evidence()),
    ).expect("bat-2");
    let independent_receipt_seq = rcpt2.seq;
    assert_eq!(independent_receipt_seq, 2);
    assert_eq!(rcpt1.seq, 1);

    let seg_path = store.active_segment_path(ContextId::CellFil);
    let orig = std::fs::read(&seg_path).expect("read seg");

    // Flip byte in committed seq=1 before independently receipted seq=2 -> F2(c) RecordedLoss.
    let mut corrupt = orig.clone();
    corrupt[0] ^= 0xff;
    let corrupt_dig = hash(&corrupt);
    let disp_c = verify_segment_bytes(ContextId::CellFil, &corrupt, independent_receipt_seq, false);
    assert!(matches!(disp_c, F2Disposition::RecordedLoss { .. }), "expected F2(c), got {disp_c:?}");
    assert_eq!(hash(&corrupt), corrupt_dig, "verifier must never rewrite source bytes");

    // Trailing damage past verified seq=1 with staged cross-context ambiguity -> F2(b) reviewed repair.
    let mut partial_b = orig;
    partial_b.extend_from_slice(b"damaged-staged-commit-frame");
    let disp_b = verify_segment_bytes(ContextId::CellFil, &partial_b, independent_receipt_seq, true);
    assert!(matches!(disp_b, F2Disposition::StoppedPossiblyCommitted { .. }), "expected F2(b), got {disp_b:?}");

    let _ = std::fs::remove_dir_all(&work);
}

#[test]
fn verified_torn_tail() {
    let work = fresh_scratch("torn_tail");
    let mut store = LedgerStore::open(work.join("ledger"), "ext4-local").expect("open");
    let w1 = head_witness(&store, ContextId::CellFil);
    let r1 = store.append_batch(
        ContextId::CellFil, "bat-1", "w-fil", "rev1", hash(b"lock"),
        DurabilityClass::Durable, vec![sample_delta("s1", "{\"v\":1}")], vec![w1], Some(fixed_time_evidence()),
    ).expect("bat-1");

    let seg_path = store.active_segment_path(ContextId::CellFil);
    let mut torn = std::fs::read(&seg_path).expect("read seg");
    torn.extend_from_slice(b"uncommitted-partial-tail-bytes");
    std::fs::write(&seg_path, &torn).expect("plant torn tail");
    let before_dig = hash(&torn);

    let disp = store.log_verify_segment(ContextId::CellFil, r1.seq, false).expect("verify");
    assert!(
        matches!(disp, F2Disposition::QuarantinedTornTail { verified_prefix_seq: 1, .. }),
        "expected F2(a) QuarantinedTornTail, got {disp:?}"
    );
    assert_eq!(hash(&std::fs::read(&seg_path).unwrap()), before_dig, "log verify must never rewrite source");

    // Reviewed repair prepares and chains a new generation while preserving damaged bytes verbatim.
    let plan = store.repair_prepare(ContextId::CellFil, &disp, vec!["anc_0001".into()]).expect("prepare");
    assert_eq!(plan.verified_prefix_seq, 1);
    let repair_rcpt = store.repair_run(&plan, plan.plan_digest).expect("repair run");
    assert_eq!(hash(&std::fs::read(&seg_path).unwrap()), before_dig, "old segment bytes must stay intact");
    assert_ne!(store.active_segment_path(ContextId::CellFil), seg_path, "new chained segment published");
    assert_eq!(repair_rcpt.retained_old_digest, before_dig);

    let _ = std::fs::remove_dir_all(&work);
}

#[test]
fn staged_tx_ambiguous() {
    let work = fresh_scratch("staged_ambig");
    let mut store = LedgerStore::open(work.join("ledger"), "ext4-local").expect("open");
    let w_fil = head_witness(&store, ContextId::CellFil);
    let w_aud = head_witness(&store, ContextId::CellAud);
    store.stage_cross_context(
        "tx-bd031-1",
        vec![
            (ContextId::CellFil, "bat-x-fil".into(), "w-comb".into(), vec![sample_delta("s1", "{}")], vec![w_fil]),
            (ContextId::CellAud, "bat-x-aud".into(), "w-comb".into(), vec![sample_delta("a1", "{}")], vec![w_aud]),
        ],
        "rev1",
        hash(b"lock"),
        fixed_time_evidence(),
    ).expect("stage cross-context");

    // Inject FileFlushError inside `commit_staged_transaction_with_fs` mid-commit!
    let mut fs = FaultDurableFs::new(FlushMode::PosixFsyncDir);
    fs.arm_fault(DiskFaultMode::FileFlushError);
    let err = store.commit_staged_transaction_with_fs(&mut fs, "tx-bd031-1").unwrap_err();
    assert_eq!(err.exit_code(), 9, "in-flight persistence fault must surface 505 exit 9, got {err:?}");
    assert!(store.is_degraded(ContextId::CellFil).is_some(), "context must stop publication (542)");
    assert!(store.is_degraded(ContextId::CellAud).is_some(), "all participating tx contexts must halt on mid-commit fault");

    // Classify staged cross-context ambiguity -> F2(b) and freeze immutable repair plan.
    let seg_bytes = store
        .active_segment_path(ContextId::CellFil)
        .pipe_read_or_empty();
    let mut ambig = seg_bytes;
    ambig.extend_from_slice(b"half-committed-combiner");
    let disp = verify_segment_bytes(ContextId::CellFil, &ambig, 0, true);
    assert!(matches!(disp, F2Disposition::StoppedPossiblyCommitted { .. }), "{disp:?}");
    let plan = store.repair_prepare(ContextId::CellFil, &disp, vec!["anc_0000".into()]).expect("freeze plan");
    assert_eq!(plan.context, ContextId::CellFil);

    let _ = std::fs::remove_dir_all(&work);
}

trait ReadOrEmpty {
    fn pipe_read_or_empty(self) -> Vec<u8>;
}
impl ReadOrEmpty for PathBuf {
    fn pipe_read_or_empty(self) -> Vec<u8> {
        std::fs::read(self).unwrap_or_default()
    }
}

#[test]
fn changed_head_after_review() {
    let work = fresh_scratch("stale_repair");
    let mut store = LedgerStore::open(work.join("ledger"), "ext4-local").expect("open");
    let w1 = head_witness(&store, ContextId::CellFil);
    store.append_batch(
        ContextId::CellFil, "bat-1", "w-fil", "rev1", hash(b"lock"),
        DurabilityClass::Durable, vec![sample_delta("s1", "{\"v\":1}")], vec![w1], Some(fixed_time_evidence()),
    ).expect("bat-1");
    let seg_path = store.active_segment_path(ContextId::CellFil);
    let mut torn = std::fs::read(&seg_path).unwrap();
    torn.extend_from_slice(b"torn");
    std::fs::write(&seg_path, &torn).unwrap();
    let disp = store.log_verify_segment(ContextId::CellFil, 1, false).unwrap();
    let plan = store.repair_prepare(ContextId::CellFil, &disp, vec!["anc_0001".into()]).unwrap();

    // Advance another context's head (`CELL-AUD`) after `repair_prepare`.
    let wa = head_witness(&store, ContextId::CellAud);
    store.append_batch(
        ContextId::CellAud, "bat-aud-1", "w-aud", "rev1", hash(b"lock"),
        DurabilityClass::Durable, vec![sample_delta("aud", "{\"e\":1}")], vec![wa], Some(fixed_time_evidence()),
    ).expect("advance aud head");

    let err = store.repair_run(&plan, plan.plan_digest).unwrap_err();
    assert!(
        matches!(err, LedgerError::StaleRepairHeads { code: 561, exit_code: 6, .. }),
        "expected 561 StaleAnchor exit 6, got {err:?}"
    );
    assert_eq!(err.exit_code(), 6);

    let _ = std::fs::remove_dir_all(&work);
}

#[test]
fn duplicate_apply() {
    let work = fresh_scratch("dup_apply");
    let mut store = LedgerStore::open(work.join("ledger"), "ext4-local").expect("open");
    let w1 = head_witness(&store, ContextId::CellFil);
    let delta = sample_delta("s1", "{\"v\":42}");
    let r1 = store.append_batch(
        ContextId::CellFil, "bat-idem-1", "w-fil", "rev1", hash(b"lock"),
        DurabilityClass::Durable, vec![delta.clone()], vec![w1.clone()], Some(fixed_time_evidence()),
    ).expect("first apply");
    assert_eq!(r1.seq, 1);
    // Re-applying with the stale pre-crash witness is refused (StaleWitness, exit 6);
    // exactly one authoritative batch stands in `CELL-FIL`.
    let dup_err = store.append_batch(
        ContextId::CellFil, "bat-idem-1", "w-fil", "rev1", hash(b"lock"),
        DurabilityClass::Durable, vec![delta], vec![w1], Some(fixed_time_evidence()),
    ).unwrap_err();
    assert!(
        matches!(dup_err, LedgerError::StaleWitness { expected_seq: 0, observed_seq: 1, .. }),
        "expected StaleWitness on stale duplicate append, got {dup_err:?}"
    );
    assert_eq!(dup_err.exit_code(), 6);
    assert_eq!(store.head(ContextId::CellFil).seq, 1, "exactly one authoritative effect");
    assert_eq!(store.head(ContextId::CellFil).digest, r1.digest);

    // DurableFs rename-preserve duplicate apply after simulated crash.
    let mut fs = FaultDurableFs::new(FlushMode::PosixFsyncDir);
    let payload = b"durable-dup-payload";
    let dir = Path::new("/trench/dup");
    let p1 = publish_durable_with_fs(&mut fs, dir, "x.seg", payload, IntegrityCheck::Blake3(hash(payload)), DurabilityClass::Durable, true).unwrap();
    assert!(!p1.preserved_existing);
    fs.simulate_crash();
    let p2 = publish_durable_with_fs(&mut fs, dir, "x.seg", payload, IntegrityCheck::Blake3(hash(payload)), DurabilityClass::Durable, true).unwrap();
    assert!(p2.preserved_existing);

    let _ = std::fs::remove_dir_all(&work);
}

#[test]
fn lost_cas_chunk() {
    let work = fresh_scratch("lost_cas");
    let mut cas = CasStore::open(work.join("cas")).expect("open CAS");

    // Inject real LostUnflushedWrite during chunk staging before root publication -> root absent.
    let mut fs_lost = FaultDurableFs::new(FlushMode::PosixFsyncDir);
    let data_lost = b"bd031-cas-payload-lost-chunk";
    fs_lost.arm_fault(DiskFaultMode::LostUnflushedWrite);
    assert!(cas.stage_bytes_with_fs(&mut fs_lost, data_lost, None).is_err(), "chunk fault must reject staging");
    fs_lost.simulate_crash();
    let lost_root = fpline_object::build_merkle_layout(data_lost).root;
    assert!(cas.get_verified_with_fs(&fs_lost, lost_root).is_err(), "root must remain invisible after lost chunk");

    // Staged set interrupted by root-publish DirFlushError + crash -> deterministic OB-SEAL abort once.
    let mut fs_abort = FaultDurableFs::new(FlushMode::PosixFsyncDir);
    let data_a = b"bd031-cas-payload-abort-seed-0";
    let (cm_a, ob_a) = cas.stage_bytes_with_fs(&mut fs_abort, data_a, None).expect("stage a");
    assert!(cas.get_verified_with_fs(&fs_abort, cm_a.root).is_err(), "root must not be visible before commit");
    fs_abort.arm_fault(DiskFaultMode::DirFlushError);
    assert!(cas.commit_root_with_fs(&mut fs_abort, &cm_a, &ob_a).is_err(), "root dir flush fault must refuse commit");
    fs_abort.simulate_crash();
    assert!(cas.get_verified_with_fs(&fs_abort, cm_a.root).is_err(), "root must not become visible after crashed commit");
    cas.abort_seal_with_fs(&mut fs_abort, &ob_a).expect("abort seal once");
    assert!(cas.abort_seal_with_fs(&mut fs_abort, &ob_a).is_err(), "second abort must refuse");
    assert!(cas.get_verified_with_fs(&fs_abort, cm_a.root).is_err(), "root remains invisible after abort");

    // Odd seed -> deterministic re-stage after fault + commit_root resolves OB-SEAL once.
    let mut fs_ok = FaultDurableFs::new(FlushMode::DarwinFullFsync);
    let data_b = b"bd031-cas-payload-restage-seed-1";
    let (cm_b, ob_b) = cas.stage_bytes_with_fs(&mut fs_ok, data_b, None).expect("stage b");
    cas.commit_root_with_fs(&mut fs_ok, &cm_b, &ob_b).expect("commit root once");
    let (_, restored) = cas.get_verified_with_fs(&fs_ok, cm_b.root).expect("root visible after commit");
    assert_eq!(restored, data_b);

    let cons = cas.ob_seal_conservation();
    assert!(cons.holds(), "OB-SEAL conservation broken: {cons:?}");
    assert_eq!(cons.live, 0);
    assert_eq!(cons.committed, 1);
    assert!(cons.aborted >= 1);

    let _ = std::fs::remove_dir_all(&work);
}

#[test]
fn flush_error_degraded_and_projection_540_541() {
    let work = fresh_scratch("flush_eio");
    let mut store = LedgerStore::open(work.join("ledger"), "ext4-local").expect("open");
    let mut fs = FaultDurableFs::new(FlushMode::PosixFsyncDir);
    fs.arm_fault(DiskFaultMode::FileFlushError);
    let w1 = head_witness(&store, ContextId::CellFil);
    let err = store.append_batch_with_fs(
        &mut fs, ContextId::CellFil, "bat-eio-1", "w-fil", "rev1", hash(b"lock"),
        DurabilityClass::Durable, vec![sample_delta("s1", "{}")], vec![w1], Some(fixed_time_evidence()), None,
    ).unwrap_err();
    match &err {
        LedgerError::PersistenceFault { degraded_refusal, indeterminate_refusal, .. } => {
            assert_eq!(degraded_refusal.code.code(), 542);
            assert_eq!(degraded_refusal.code.exit_code(), 4);
            assert_eq!(indeterminate_refusal.code.code(), 505);
            assert_eq!(indeterminate_refusal.code.exit_code(), 9);
        }
        other => panic!("expected PersistenceFault (542/505), got {other:?}"),
    }
    assert_eq!(err.exit_code(), 9);

    // Subsequent writes to degraded context fail with 542 WriterDegraded (exit 4).
    let w2 = head_witness(&store, ContextId::CellFil);
    let err2 = store.append_batch(
        ContextId::CellFil, "bat-eio-2", "w-fil", "rev1", hash(b"lock"),
        DurabilityClass::Durable, vec![sample_delta("s2", "{}")], vec![w2], Some(fixed_time_evidence()),
    ).unwrap_err();
    assert!(matches!(err2, LedgerError::WriterDegraded(ref r) if r.code.code() == 542 && r.code.exit_code() == 4), "{err2:?}");
    assert_eq!(err2.exit_code(), 4);

    // Projection 540 ProjectionBehind (exit 4) & 541 ProjectionRebuilding (exit 4).
    let scale = RegisteredScale::new("amount", 2).unwrap();
    let mut proj = ProjectionStore::open_segments(scale);
    let ahead_cut = ProjectionCut::from_heads("anc_ahead", BTreeMap::from([("CELL-FIL".into(), 5)]));
    let q_behind = FilingQuery { required_cut: Some(ahead_cut), allow_older_cut: false, ..FilingQuery::default() };
    let e540 = proj.query_filing_facts(&q_behind).unwrap_err();
    assert!(matches!(e540, ProjectionError::ProjectionBehind { .. }), "{e540:?}");
    assert_eq!(e540.exit_code(), 4);

    proj.begin_rebuild("bd031 rebuild test");
    let e541 = proj.query_filing_facts(&FilingQuery::default()).unwrap_err();
    assert!(matches!(e541, ProjectionError::ProjectionRebuilding { .. }), "{e541:?}");
    assert_eq!(e541.exit_code(), 4);

    let _ = std::fs::remove_dir_all(&work);
}

// ---------------------------------------------------------------------------
// 2. 1,000-seed matrix (both candidate modes) + 5 property invariants + ObligationLedger
// ---------------------------------------------------------------------------

fn run_matrix(mode: FlushMode) -> Digest {
    let mut h = Hasher::new();
    h.update(b"bd031.matrix.unit.v1\0");
    h.update(mode.as_str().as_bytes());
    let work = fresh_scratch(mode.as_str());
    let mut cas = CasStore::open(work.join("cas")).unwrap();
    let scale = RegisteredScale::new("amount", 2).unwrap();
    let posting_tbl = AutomatonTable::load(include_str!("../../../registries/automata/posting.toml"))
        .expect("load posting.toml");
    let mut ob_ledger = ObligationLedger::new();

    for seed in 0u64..1_000 {
        let mut fs = FaultDurableFs::new(mode);
        let dir = Path::new("/trench/spine");
        let base_bytes = format!("base|{}|{seed}", mode.as_str()).into_bytes();
        let base_dig = hash(&base_bytes);
        publish_durable_with_fs(
            &mut fs, dir, "base.seg", &base_bytes, IntegrityCheck::Blake3(base_dig), DurabilityClass::Durable, true,
        ).unwrap();

        let batch = sample_fact_batch(1, seed, base_dig);
        let mut proj = ProjectionStore::open_segments(scale.clone());
        proj.apply_batch(&batch).unwrap();
        let cut = ProjectionCut::from_heads(format!("anc_{seed:04}"), proj.high_water_marks());
        let cut_dig = proj.seal_cut(cut.clone()).unwrap();

        let next_bytes = format!("next|{}|{seed}", mode.as_str()).into_bytes();
        let next_dig = hash(&next_bytes);
        let fault_opt = match seed % 5 {
            0 => Some(DiskFaultMode::LostUnflushedWrite),
            1 => Some(DiskFaultMode::ReorderedUnflushedWrite),
            2 => Some(DiskFaultMode::TornStageWrite),
            3 => Some(DiskFaultMode::DirFlushError),
            _ => Some(DiskFaultMode::FileFlushError),
        };
        if let Some(fm) = fault_opt {
            fs.arm_fault(fm);
            assert!(publish_durable_with_fs(&mut fs, dir, "next.seg", &next_bytes, IntegrityCheck::Blake3(next_dig), DurabilityClass::Durable, false).is_err());
            fs.simulate_crash();
            assert!(!fs.durable_files().contains_key(&dir.join("next.seg")), "seed {seed} leaked uncommitted write");
        }
        // Complete reachable baseline survives crash.
        assert_eq!(fs.durable_files().get(&dir.join("base.seg")).map(Vec::as_slice), Some(base_bytes.as_slice()));

        // Deterministic obligation reserve -> commit/abort + duplicate idempotency.
        let ob_id = format!("ob-oac-{seed}");
        let tx_res = ObligationTransition {
            transition_id: format!("tx-res-{seed}"),
            batch_id: seed * 2 + 1,
            obligation_id: ob_id.clone(),
            kind: ObligationKind::ObOac,
            event: "reserve".into(),
            subject: "PIPE-01".into(),
            due_label: None,
            evidence_digest: base_dig,
        };
        assert_eq!(ob_ledger.apply_transition(&posting_tbl, &tx_res).unwrap(), TransitionDisposition::Applied);
        assert_eq!(ob_ledger.apply_transition(&posting_tbl, &tx_res).unwrap(), TransitionDisposition::AlreadyApplied);
        let close_ev = if seed % 2 == 0 { "post_timely" } else { "abort" };
        let tx_close = ObligationTransition {
            transition_id: format!("tx-close-{seed}"),
            batch_id: seed * 2 + 2,
            obligation_id: ob_id,
            kind: ObligationKind::ObOac,
            event: close_ev.into(),
            subject: "PIPE-01".into(),
            due_label: None,
            evidence_digest: next_dig,
        };
        assert_eq!(ob_ledger.apply_transition(&posting_tbl, &tx_close).unwrap(), TransitionDisposition::Applied);

        // CAS stage + commit/abort every 10th seed to exercise OB-SEAL conservation across all seeds.
        if seed % 10 == 0 {
            let (cm, seal_id) = cas.stage_bytes_with_fs(&mut fs, &next_bytes, None).unwrap();
            if (seed / 10) % 2 == 0 {
                cas.commit_root_with_fs(&mut fs, &cm, &seal_id).unwrap();
            } else {
                cas.abort_seal_with_fs(&mut fs, &seal_id).unwrap();
            }
        }

        // Rebuild projection from baseline log -> zero divergence.
        let mut rebuilt = ProjectionStore::open_segments(scale.clone());
        let rd = rebuilt.rebuild_from_log(&[batch], cut).unwrap().projection_digest;
        assert_eq!(rd, cut_dig, "seed {seed} projection diverged");
        h.update(&seed.to_le_bytes());
        h.update(&rd);
    }

    let summary = ob_ledger.verify_conservation().expect("exact Petri conservation");
    let c = &summary.by_kind[&ObligationKind::ObOac];
    assert_eq!(c.reserved, 1_000);
    assert_eq!(c.committed, 500);
    assert_eq!(c.aborted, 500);
    assert_eq!(c.live, 0);
    let seal = cas.ob_seal_conservation();
    assert!(seal.holds() && seal.reserved == 100 && seal.live == 0, "{seal:?}");

    let _ = std::fs::remove_dir_all(&work);
    h.finalize()
}

#[test]
fn matrix_1000_seeds_both_modes_deterministic_and_zero_leaks() {
    let linux_a = run_matrix(FlushMode::PosixFsyncDir);
    let linux_b = run_matrix(FlushMode::PosixFsyncDir);
    assert_eq!(linux_a, linux_b, "same seed/mode must produce identical recovered digest");

    let darwin_a = run_matrix(FlushMode::DarwinFullFsync);
    let darwin_b = run_matrix(FlushMode::DarwinFullFsync);
    assert_eq!(darwin_a, darwin_b, "darwin mode must be deterministic");
    assert_ne!(linux_a, darwin_a, "distinct flush modes must carry distinct digest domains");
}

// ---------------------------------------------------------------------------
// 3. BDF-004 negative backend admission substitution + PO-TRENCH-9/10 golden TOMLs
// ---------------------------------------------------------------------------

#[test]
fn bdf_004_backend_admission_rejects_substitutions_and_m0_rehearsal_for_m1() {
    let base = BackendManifest {
        os: "linux".into(),
        arch: "x86_64".into(),
        filesystem_label: "ext4-nvme0".into(),
        flush_mode: FlushMode::PosixFsyncDir,
        support_status: BackendSupportStatus::CandidateOnly,
    };
    let good_adr = SupportAdrRef {
        adr_id: "ADR-TRENCH-01".into(),
        qualified_manifest_digest: base.digest(),
        is_m1_gate_trench_lab_01: true,
    };

    // Matching M0 rehearsal MUST stay unsupported (cannot close M1 GATE-TRENCH-LAB-01).
    assert_eq!(admit_backend_support(&base, base.digest(), true, Some(&good_adr)).0, "unsupported");
    // Missing support ADR -> unsupported.
    assert_eq!(admit_backend_support(&base, base.digest(), false, None).0, "unsupported");
    // ADR not from M1 gate -> unsupported.
    let m0_adr = SupportAdrRef { is_m1_gate_trench_lab_01: false, ..good_adr.clone() };
    assert_eq!(admit_backend_support(&base, base.digest(), false, Some(&m0_adr)).0, "unsupported");
    // ADR citing another backend -> unsupported.
    let other_adr = SupportAdrRef { qualified_manifest_digest: hash(b"other-backend"), ..good_adr.clone() };
    assert_eq!(admit_backend_support(&base, base.digest(), false, Some(&other_adr)).0, "unsupported");

    // Substitute host/os, arch, filesystem/device, and flush_mode one at a time -> ineligible.
    let variants = [
        BackendManifest { os: "macos".into(), ..base.clone() },
        BackendManifest { arch: "aarch64".into(), ..base.clone() },
        BackendManifest { filesystem_label: "xfs-nvme1".into(), ..base.clone() },
        BackendManifest { flush_mode: FlushMode::DarwinFullFsync, ..base.clone() },
    ];
    for v in &variants {
        assert_ne!(v.digest(), base.digest());
        assert_eq!(admit_backend_support(v, base.digest(), false, Some(&good_adr)).0, "unsupported");
    }

    // Only exact matching manifest + independent M1 qualification + matching support ADR qualifies.
    assert_eq!(admit_backend_support(&base, base.digest(), false, Some(&good_adr)), ("supported", "qualified"));
}

#[test]
fn golden_po_trench_9_and_10_fixture_files_pinned_and_complete() {
    let root = repo_root();
    let t9_files = [
        "01_lost_unflushed_write.toml",
        "02_reordered_unflushed_write.toml",
        "03_torn_segment.toml",
        "04_failed_dir_publish.toml",
        "05_flush_error.toml",
    ];
    for name in t9_files {
        let text = std::fs::read_to_string(root.join("fixtures/trench/po-trench-9").join(name))
            .unwrap_or_else(|e| panic!("missing {name}: {e}"));
        assert!(text.contains("schema = \"fpline.trench.po_trench_9/1\""), "{name}");
        assert!(text.contains("bead = \"BD-031\""), "{name}");
        assert!(text.contains("support_status = \"candidate_only_unsupported\""), "{name}");
    }

    let t10_files = [
        "01_corrupt_before_receipt.toml",
        "02_uncommitted_torn_tail.toml",
        "03_staged_tx_ambiguous.toml",
    ];
    for name in t10_files {
        let text = std::fs::read_to_string(root.join("fixtures/trench/po-trench-10").join(name))
            .unwrap_or_else(|e| panic!("missing {name}: {e}"));
        assert!(text.contains("schema = \"fpline.trench.po_trench_10/1\""), "{name}");
        assert!(text.contains("zero_source_rewrite = true"), "{name}");
        if name.starts_with("01_") {
            assert!(text.contains("independent_receipt_digest = \"blake3:"), "{name}");
        }
    }
}
