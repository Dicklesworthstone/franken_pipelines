//! Comprehensive BD-023, BD-026, and BD-027 contract tests for `fpline-ledger`.
#![forbid(unsafe_code)]

use fpline_core::hash;
use fpline_ledger::anchor::{
    AnchorError, LegalStampedRecord, ServedAnchor, ServedContextHead, StampedRecord, anchor_diff,
    publish_anchor, query_as_of_decision, query_as_of_effective, restore_snapshot_or_genesis,
};
use fpline_ledger::batch::{
    ContextId, ContextRef, DeltaRecord, HeadWitness, encode_segment,
};
use fpline_ledger::law::{GasAllocationCheck, encode_gas_allocation};
use fpline_ledger::store::{ContextHead, F2Disposition, LedgerError, LedgerStore, verify_segment_bytes};
use fpline_runtime::storage::{DurabilityClass, DurableFs, FlushMode, PersistFault};
use fpline_time::{
    AvailabilityTime, Instant, LegalTime, QuadTemporalStamp, SupportedTime, TimeEvidence,
    TimeInterval, TimeSource,
};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

fn temp_ledger_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "fpline-ledger-{tag}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(&dir).expect("create temp ledger dir");
    dir
}

fn time_ev(secs: i64) -> TimeEvidence {
    TimeEvidence::new(TimeSource::Ntp, Instant::from_unix_seconds(secs), Some(1))
        .expect("time evidence")
}

fn simple_delta(subject: &str, kind: &str, lane: &str, payload: &[u8]) -> DeltaRecord {
    DeltaRecord {
        subject: subject.to_owned(),
        kind: kind.to_owned(),
        lane: lane.to_owned(),
        cas_root: None,
        refs: Vec::new(),
        payload: payload.to_vec(),
    }
}

#[test]
fn batch_crc_chain_and_v1_v2_readers() {
    let dir = temp_ledger_dir("crc-chain");
    let mut store = LedgerStore::open(&dir, "local_testfs").expect("open");
    let lock_dig = hash::hash(b"stack-lock");

    for i in 1..=3_u64 {
        let r = store
            .append_batch(
                ContextId::CellFil,
                format!("bat_{i}"),
                "writer-fil",
                "rev1",
                lock_dig,
                DurabilityClass::Durable,
                vec![simple_delta("ff_001", "filing", "public", format!("v{i}").as_bytes())],
                Vec::new(),
                Some(time_ev(1_700_000_000 + i as i64)),
            )
            .expect("append");
        assert_eq!(r.seq, i);
    }

    // Healthy verify leaves source bytes untouched.
    let seg_path = store.active_segment_path(ContextId::CellFil);
    let orig_bytes = fs::read(&seg_path).expect("read seg");
    let orig_digest = hash::hash(&orig_bytes);
    let disp = store
        .log_verify_segment(ContextId::CellFil, 3, false)
        .expect("verify");
    assert!(matches!(disp, F2Disposition::Healthy { last_seq: 3, .. }));
    assert_eq!(hash::hash(&fs::read(&seg_path).unwrap()), orig_digest);

    // N and N-1 (v1 and v2) segment encoding and decoding both succeed.
    let batches = store.batches_for(ContextId::CellFil).to_vec();
    for ver in [1_u16, 2_u16] {
        let (encoded, _) = encode_segment(ContextId::CellFil, &batches, ver).expect("encode seg");
        let check = verify_segment_bytes(ContextId::CellFil, &encoded, 3, false);
        assert!(matches!(check, F2Disposition::Healthy { last_seq: 3, .. }));

        // Every prefix is a complete segment with its own correct footer.
        // A receipt for a later batch must still expose the first missing seq.
        for count in 0..=batches.len() {
            let (prefix, _) = encode_segment(ContextId::CellFil, &batches[..count], ver).unwrap();
            let digest = hash::hash(&prefix);
            for ack in [0, 1, 2, 3, u64::MAX] {
                for staged in [false, true] {
                    let result = verify_segment_bytes(ContextId::CellFil, &prefix, ack, staged);
                    let n = count as u64;
                    if ack > n {
                        assert!(matches!(result, F2Disposition::RecordedLoss {
                            context: ContextId::CellFil, damaged_seq, acked_boundary_seq, source_digest, ..
                        } if damaged_seq == n + 1 && acked_boundary_seq == ack && source_digest == digest),
                            "v{ver} prefix {n} ack {ack} staged {staged}: {result:?}");
                        assert!(store.compute_repair_plan(ContextId::CellFil, &result, vec![]).is_err());
                    } else {
                        assert!(matches!(result, F2Disposition::Healthy { last_seq, source_digest, .. }
                            if last_seq == n && source_digest == digest), "{result:?}");
                    }
                }
            }
        }
    }

    // Flip one byte inside batch 2 -> CRC32C fails and F2(c) RecordedLoss fires on acked range;
    // source bytes remain untouched.
    let mut corrupted = orig_bytes.clone();
    let mid = corrupted.len() / 2;
    corrupted[mid] ^= 0x80;
    let corrupt_digest = hash::hash(&corrupted);
    let f2c = verify_segment_bytes(ContextId::CellFil, &corrupted, 3, false);
    assert!(matches!(
        f2c,
        F2Disposition::RecordedLoss {
            acked_boundary_seq: 3,
            ..
        }
    ));
    assert_eq!(hash::hash(&corrupted), corrupt_digest);
}

#[test]
fn only_partial_final_frames_beyond_the_acknowledged_boundary_can_be_quarantined() {
    let ctx = ContextId::CellFil;
    let dir = temp_ledger_dir("partial-only");
    let mut store = LedgerStore::open(&dir, "local_testfs").unwrap();
    for id in ["first", "second"] {
        store.append_batch(ctx, id, "writer", "rev", hash::hash(b"lock"), DurabilityClass::Durable,
            vec![simple_delta(id, "filing", "public", id.as_bytes())], vec![], Some(time_ev(1_700_000_000))).unwrap();
    }
    let batches = store.batches_for(ctx);
    for version in [1, 2] {
        let (bytes, _) = encode_segment(ctx, batches, version).unwrap();
        let first_end = 4 + batches[0].encode_frame(version).unwrap().len();
        let second_end = first_end + 4 + batches[1].encode_frame(version).unwrap().len();
        let digest = batches[0].digest();
        for cut in first_end + 1..second_end {
            let part = &bytes[..cut];
            assert!(matches!(verify_segment_bytes(ctx, part, 1, false),
                F2Disposition::QuarantinedTornTail { verified_prefix_seq: 1, verified_head_digest, torn_offset, .. }
                if verified_head_digest == digest && torn_offset == first_end), "v{version} cut {cut}");
            assert!(matches!(verify_segment_bytes(ctx, part, 1, true),
                F2Disposition::StoppedPossiblyCommitted { damaged_seq: 2, .. }), "staged v{version} cut {cut}");
            assert!(matches!(verify_segment_bytes(ctx, part, 2, false),
                F2Disposition::RecordedLoss { damaged_seq: 2, .. }), "ack v{version} cut {cut}");
        }

        let must_stop = |damaged: &[u8], prefix| {
            let original = hash::hash(damaged);
            let result = verify_segment_bytes(ctx, damaged, 1, false);
            assert!(matches!(result, F2Disposition::StoppedPossiblyCommitted {
                verified_prefix_seq, source_digest, ..
            } if verified_prefix_seq == prefix && source_digest == original), "v{version} {result:?}");
            assert!(fpline_ledger::read_segment_batches_readonly(damaged).is_err());
            assert_eq!(hash::hash(damaged), original);
        };
        // A full frame with an invalid checksum is not a partial append.
        let mut bad_crc = bytes[..second_end].to_vec();
        bad_crc[second_end - 1] ^= 1;
        must_stop(&bad_crc, 1);
        must_stop(&bytes[..second_end], 2); // no footer
        let mut bad_footer = bytes.clone();
        *bad_footer.last_mut().unwrap() ^= 1;
        must_stop(&bad_footer, 2);

        // An outer length can swallow the complete footer. Even a matching
        // corrupt inner length cannot prove this was a torn final record.
        let mut hidden = bytes.clone();
        let enlarged = (bytes.len() - first_end + 64) as u32;
        hidden[first_end..first_end + 4].copy_from_slice(&enlarged.to_le_bytes());
        must_stop(&hidden, 1);
        hidden[first_end + 12..first_end + 16].copy_from_slice(&(enlarged - 16).to_le_bytes());
        must_stop(&hidden, 1);
        let mut invalid = bytes[..first_end].to_vec();
        invalid.extend_from_slice(&u32::MAX.to_le_bytes());
        must_stop(&invalid, 1);

        let mut broken_chain = batches.to_vec();
        broken_chain[1].prev_hash = ContextHead::GENESIS.digest;
        let (broken, _) = encode_segment(ctx, &broken_chain, version).unwrap();
        must_stop(&broken, 1); // valid CRC and recomputed footer
        let mut after_footer = bytes.clone();
        after_footer.extend_from_slice(&bytes[first_end..second_end]);
        must_stop(&after_footer, 2);
        let mut unframed = bytes.clone();
        unframed.extend_from_slice(&bytes[first_end + 4..second_end]);
        must_stop(&unframed, 2);
        let mut tail = bytes.clone();
        tail.extend_from_slice(b"partial-uncommitted-tail");
        assert!(matches!(verify_segment_bytes(ctx, &tail, 1, false),
            F2Disposition::QuarantinedTornTail { torn_offset, .. } if torn_offset == bytes.len()));
        assert!(matches!(verify_segment_bytes(ctx, &tail, 1, true),
            F2Disposition::StoppedPossiblyCommitted { .. }));
        tail.extend_from_slice(&bytes[first_end..second_end]);
        must_stop(&tail, 2);
        assert_eq!(fpline_ledger::read_segment_batches_readonly(&bytes).unwrap(), batches);
        let (empty, _) = encode_segment(ctx, &[], version).unwrap();
        assert!(fpline_ledger::read_segment_batches_readonly(&empty).unwrap().is_empty());
    }
    assert!(fpline_ledger::read_segment_batches_readonly(&[]).is_err());
}

#[test]
fn valid_alternate_chain_cannot_replace_an_acknowledged_batch_during_repair() {
    let dir = temp_ledger_dir("different-acknowledged-chain");
    let mut store = LedgerStore::open(&dir, "local_testfs").unwrap();
    let ctx = ContextId::CellFil;
    for i in 1..=3 {
        store.append_batch(
            ctx, format!("batch-{i}"), "writer", "rev", hash::hash(b"stack"),
            DurabilityClass::Durable, vec![simple_delta("ff", "fact", "public", &[i])],
            vec![], Some(time_ev(1_700_000_000 + i64::from(i))),
        ).unwrap();
    }
    let path = store.active_segment_path(ctx);
    let original = fs::read(&path).unwrap();
    let retained = dir.join("original.seg");
    let before = store.all_heads();
    let mut fork = store.batches_for(ctx).to_vec();
    fork[1].deltas[0].payload = b"alternate".to_vec();
    fork[2].prev_hash = fork[1].digest();
    let (bytes, footer) = encode_segment(ctx, &fork, 2).unwrap();
    assert_ne!(footer.head_digest, store.head(ctx).digest);
    assert!(matches!(verify_segment_bytes(ctx, &bytes, 3, false),
        F2Disposition::Healthy { last_seq: 3, .. }), "fixture has a complete chain");
    fs::rename(&path, &retained).unwrap();
    fs::write(&path, &bytes).unwrap();
    assert!(matches!(store.log_verify_segment(ctx, 1, false).unwrap(),
        F2Disposition::Healthy { last_seq: 3, .. }));
    for ack in [2, 3] {
        assert!(matches!(store.log_verify_segment(ctx, ack, false).unwrap(),
            F2Disposition::RecordedLoss { damaged_seq: 2, acked_boundary_seq, .. }
            if acked_boundary_seq == ack));
    }
    let (diagnosis, inspected) = store.inspect_active_segment(ctx).unwrap();
    assert_eq!(inspected, bytes);
    assert!(matches!(diagnosis, F2Disposition::RecordedLoss { damaged_seq: 2, .. }));

    // Even approval of a self-consistent source and plan must not install
    // a different chain under the live writer's acknowledged sequence.
    let alternate = F2Disposition::StoppedPossiblyCommitted {
        context: ctx, verified_prefix_seq: 3, verified_head_digest: footer.head_digest,
        damaged_seq: 4, source_digest: hash::hash(&bytes), reason: "alternate chain".into(),
    };
    let plan = store.repair_prepare(ctx, &alternate, vec![]).unwrap();
    assert!(matches!(store.repair_run(&plan, plan.plan_digest),
        Err(LedgerError::InvalidRepairPlan { .. })));
    assert_eq!(store.all_heads(), before);
    assert_eq!(store.active_segment_path(ctx), path);
    assert!(!path.with_file_name("gen-000002.seg").exists());
    assert_eq!(fs::read(&path).unwrap(), bytes);
    assert_eq!(fs::read(retained).unwrap(), original);
}

#[test]
fn stale_witness_duplicate_writer_and_time_evidence_rules() {
    let dir = temp_ledger_dir("witness-writer");
    let mut store = LedgerStore::open(&dir, "local_testfs").expect("open");
    let lock_dig = hash::hash(b"stack-lock");

    // Missing TimeEvidence refused before commit.
    let missing_t = store
        .append_batch(
            ContextId::CellFil,
            "bat_notime",
            "writer-fil",
            "rev1",
            lock_dig,
            DurabilityClass::Durable,
            vec![simple_delta("ff_1", "filing", "public", b"v1")],
            Vec::new(),
            None,
        )
        .expect_err("missing TimeEvidence must fail");
    assert_eq!(missing_t, LedgerError::MissingTimeEvidence);
    assert_eq!(store.head(ContextId::CellFil).seq, 0);

    // Manual TimeEvidence with no explicit bound defaults to 60s.
    let manual_t =
        TimeEvidence::new(TimeSource::Manual, Instant::from_unix_seconds(1_700_000_000), None)
            .expect("manual default 60s");
    assert_eq!(manual_t.offset_bound(), 60);

    let r1 = store
        .append_batch(
            ContextId::CellFil,
            "bat_1",
            "writer-fil",
            "rev1",
            lock_dig,
            DurabilityClass::Durable,
            vec![simple_delta("ff_1", "filing", "public", b"vintage1")],
            Vec::new(),
            Some(manual_t),
        )
        .expect("commit v1");
    let r2 = store
        .append_batch(
            ContextId::CellFil,
            "bat_2",
            "writer-fil",
            "rev1",
            lock_dig,
            DurabilityClass::Durable,
            vec![simple_delta("ff_1", "filing", "public", b"vintage2")],
            vec![HeadWitness {
                context: ContextId::CellFil,
                subject: "ff_1".to_owned(),
                expected_seq: r1.seq,
                expected_digest: r1.digest,
            }],
            Some(time_ev(1_700_000_010)),
        )
        .expect("commit v2");
    assert_eq!(r2.seq, 2);

    // Stale witness naming vintage 1 after vintage 2 committed -> exit 6, no seq consumed.
    let stale = store
        .append_batch(
            ContextId::CellFil,
            "bat_stale",
            "writer-fil",
            "rev1",
            lock_dig,
            DurabilityClass::Durable,
            vec![simple_delta("ff_1", "filing", "public", b"vintage3")],
            vec![HeadWitness {
                context: ContextId::CellFil,
                subject: "ff_1".to_owned(),
                expected_seq: r1.seq,
                expected_digest: r1.digest,
            }],
            Some(time_ev(1_700_000_020)),
        )
        .expect_err("stale witness must fail");
    assert_eq!(stale.exit_code(), 6);
    assert_eq!(store.head(ContextId::CellFil).seq, 2);

    // Duplicate writer refused on CELL-FIL and delta routed to CELL-QUAR as correction request.
    let dup = store
        .append_batch(
            ContextId::CellFil,
            "bat_rogue",
            "second-principal",
            "rev1",
            lock_dig,
            DurabilityClass::Durable,
            vec![simple_delta("ff_1", "filing", "lane-b", b"proposed")],
            Vec::new(),
            Some(time_ev(1_700_000_030)),
        )
        .expect_err("duplicate writer refused");
    assert!(matches!(
        dup,
        LedgerError::DuplicateWriter {
            context: ContextId::CellFil,
            quarantined_seq: 1,
            ..
        }
    ));
    assert_eq!(store.head(ContextId::CellFil).seq, 2);
    assert_eq!(store.head(ContextId::CellQuar).seq, 1);
}

#[test]
fn wrong_i128_allocation_refused_101_and_shipper_split_invariance() {
    let dir = temp_ledger_dir("alloc-law");
    let mut store = LedgerStore::open(&dir, "local_testfs").expect("open");
    let lock_dig = hash::hash(b"stack-lock");
    let huge: i128 = 1_000_000_000_000_000_000_000_000_000_000; // 10^30

    // Σ ALC = M - 1 with OBA = 0 -> 101 AllocationIncomplete (exit 3).
    let bad = GasAllocationCheck {
        point_id: "PT-EMERSON".to_owned(),
        gas_day: "2027-01-15".to_owned(),
        vintage: 1,
        unit: "Dth".to_owned(),
        shipper_allocations: vec![("S1".to_owned(), huge - 1)],
        oba_imbalance: 0,
        metered_total: huge,
    };
    let err = store
        .append_batch(
            ContextId::CellFil,
            "bat_bad_alc",
            "writer-fil",
            "rev1",
            lock_dig,
            DurabilityClass::Durable,
            vec![simple_delta(
                "alc:PT-EMERSON:2027-01-15",
                "allocation.gas.v1",
                "public",
                &encode_gas_allocation(&bad),
            )],
            Vec::new(),
            Some(time_ev(1_700_000_100)),
        )
        .expect_err("unbalanced allocation must refuse 101");
    assert_eq!(err.exit_code(), 3);
    assert!(matches!(err, LedgerError::Law(ref l) if l.code == 101));

    // Same with OBA = 1 and split across two shippers -> admitted (PO-TRENCH-4).
    let good = GasAllocationCheck {
        point_id: "PT-EMERSON".to_owned(),
        gas_day: "2027-01-15".to_owned(),
        vintage: 1,
        unit: "Dth".to_owned(),
        shipper_allocations: vec![
            ("S1".to_owned(), huge / 2),
            ("S2".to_owned(), huge - (huge / 2) - 1),
        ],
        oba_imbalance: 1,
        metered_total: huge,
    };
    let ok = store
        .append_batch(
            ContextId::CellFil,
            "bat_good_alc",
            "writer-fil",
            "rev1",
            lock_dig,
            DurabilityClass::Durable,
            vec![simple_delta(
                "alc:PT-EMERSON:2027-01-15",
                "allocation.gas.v1",
                "public",
                &encode_gas_allocation(&good),
            )],
            Vec::new(),
            Some(time_ev(1_700_000_101)),
        )
        .expect("balanced i128 allocation with OBA=1 must commit");
    assert_eq!(ok.seq, 1);
}

#[derive(Default)]
struct DirFlushFaultFs {
    files: BTreeMap<PathBuf, Vec<u8>>,
}

impl DurableFs for DirFlushFaultFs {
    fn flush_mode(&self) -> FlushMode {
        FlushMode::PosixFsyncDir
    }
    fn exists(&self, path: &Path) -> bool {
        self.files.contains_key(path)
    }
    fn read_bytes(&self, path: &Path) -> Result<Vec<u8>, PersistFault> {
        self.files
            .get(path)
            .cloned()
            .ok_or_else(|| PersistFault::VerificationFailed {
                detail: "missing".to_owned(),
            })
    }
    fn write_temp(&mut self, temp_path: &Path, bytes: &[u8]) -> Result<usize, PersistFault> {
        self.files.insert(temp_path.to_path_buf(), bytes.to_vec());
        Ok(bytes.len())
    }
    fn flush_file(&mut self, _temp_path: &Path, _mode: FlushMode) -> Result<(), PersistFault> {
        Ok(())
    }
    fn rename(&mut self, from: &Path, to: &Path) -> Result<(), PersistFault> {
        let d = self.files.remove(from).unwrap();
        self.files.insert(to.to_path_buf(), d);
        Ok(())
    }
    fn flush_dir(&mut self, dir: &Path, _mode: FlushMode) -> Result<(), PersistFault> {
        // Parent names are now synced before publication. Keep this fault at
        // the segment directory flush, after its rename has made outcome unknown.
        if dir.file_name().and_then(|name| name.to_str()) == Some("CELL-SRC") {
            Err(PersistFault::DirFlushFailed {
                detail: "EIO on segment dir fsync after rename".to_owned(),
            })
        } else {
            Ok(())
        }
    }
    fn remove_file(&mut self, path: &Path) -> Result<(), PersistFault> {
        self.files.remove(path);
        Ok(())
    }
}

#[test]
fn dir_flush_eio_triggers_542_degraded_and_505_indeterminate() {
    let dir = temp_ledger_dir("dir-flush-eio");
    let mut store = LedgerStore::open(&dir, "local_testfs").expect("open");
    let mut fault_fs = DirFlushFaultFs::default();
    let err = store
        .append_batch_with_fs(
            &mut fault_fs,
            ContextId::CellSrc,
            "bat_eio",
            "writer-src",
            "rev1",
            hash::hash(b"lock"),
            DurabilityClass::Durable,
            vec![simple_delta("src_1", "harvest", "public", b"raw")],
            Vec::new(),
            Some(time_ev(1_700_000_200)),
            None,
        )
        .expect_err("dir flush EIO must fail closed");
    assert_eq!(err.exit_code(), 9);
    match err {
        LedgerError::PersistenceFault {
            degraded_refusal,
            indeterminate_refusal,
            ..
        } => {
            assert_eq!(degraded_refusal.code.code(), 542);
            assert_eq!(degraded_refusal.exit_code(), 4);
            assert_eq!(indeterminate_refusal.code.code(), 505);
            assert_eq!(indeterminate_refusal.exit_code(), 9);
        }
        other => panic!("expected PersistenceFault, got {other:?}"),
    }
    assert!(store.is_degraded(ContextId::CellSrc).is_some());
    // Subsequent write returns 542 WriterDegraded (exit 4).
    let blocked = store
        .append_batch(
            ContextId::CellSrc,
            "bat_after",
            "writer-src",
            "rev1",
            hash::hash(b"lock"),
            DurabilityClass::Durable,
            vec![simple_delta("src_2", "harvest", "public", b"raw2")],
            Vec::new(),
            Some(time_ev(1_700_000_201)),
        )
        .expect_err("degraded context must refuse writes");
    assert_eq!(blocked.exit_code(), 4);
}

#[test]
fn combiner_staged_invisible_and_f2_three_dispositions_plus_repair_561() {
    let dir = temp_ledger_dir("combiner-f2");
    let mut store = LedgerStore::open(&dir, "local_testfs").expect("open");
    let lock_dig = hash::hash(b"lock");

    // Stage cross-context transaction across CELL-SRC and CELL-FIL -> invisible before commit!
    store
        .stage_cross_context(
            "tx_001",
            vec![
                (
                    ContextId::CellSrc,
                    "bat_src_1".to_owned(),
                    "writer-src".to_owned(),
                    vec![simple_delta("src_a", "receipt", "public", b"bytes")],
                    Vec::new(),
                ),
                (
                    ContextId::CellFil,
                    "bat_fil_1".to_owned(),
                    "writer-fil".to_owned(),
                    vec![simple_delta("ff_a", "filing", "public", b"fact")],
                    Vec::new(),
                ),
            ],
            "rev1",
            lock_dig,
            time_ev(1_700_000_300),
        )
        .expect("stage cross-context");
    assert_eq!(store.head(ContextId::CellSrc), ContextHead::GENESIS);
    assert_eq!(store.head(ContextId::CellFil), ContextHead::GENESIS);

    // Commit staged transaction -> both become visible together.
    let receipts = store.commit_staged_transaction("tx_001").expect("commit tx");
    assert_eq!(receipts.len(), 2);
    assert_eq!(store.head(ContextId::CellSrc).seq, 1);
    assert_eq!(store.head(ContextId::CellFil).seq, 1);

    // F2(a) fixture: append uncommitted torn tail bytes past acked seq 1 -> QuarantinedTornTail.
    let seg_path = store.active_segment_path(ContextId::CellFil);
    let healthy = fs::read(&seg_path).expect("read");
    let mut torn = healthy.clone();
    torn.extend_from_slice(&[0xff, 0x00, 0x10]); // partial length header at tail
    let f2a = verify_segment_bytes(ContextId::CellFil, &torn, 1, false);
    assert!(matches!(
        f2a,
        F2Disposition::QuarantinedTornTail {
            verified_prefix_seq: 1,
            ..
        }
    ));

    // F2(b) fixture: staged cross-context damage -> StoppedPossiblyCommitted + repair_prepare/run.
    fs::write(&seg_path, &torn).expect("write damaged fixture");
    let f2b = store
        .log_verify_segment(ContextId::CellFil, 1, true)
        .expect("verify f2b");
    assert!(matches!(
        f2b,
        F2Disposition::StoppedPossiblyCommitted {
            verified_prefix_seq: 1,
            ..
        }
    ));
    let plan = store
        .repair_prepare(ContextId::CellFil, &f2b, vec!["anc_001".to_owned()])
        .expect("repair_prepare");

    // Advance an unrelated context head (CELL-DEC) -> repair_run MUST refuse 561 StaleAnchor (exit 6).
    store
        .append_batch(
            ContextId::CellDec,
            "bat_dec_1",
            "lead",
            "rev1",
            lock_dig,
            DurabilityClass::Durable,
            vec![simple_delta("dec_stop", "decision", "public", b"stop")],
            Vec::new(),
            Some(time_ev(1_700_000_310)),
        )
        .expect("append dec");
    let stale_repair = store
        .repair_run(&plan, plan.plan_digest)
        .expect_err("advanced head must refuse 561");
    assert_eq!(stale_repair.exit_code(), 6);
    assert!(matches!(
        stale_repair,
        LedgerError::StaleRepairHeads { code: 561, .. }
    ));

    // Re-prepare on unchanged current heads -> repair_run publishes gen-000002 retaining gen-000001.
    let plan2 = store
        .repair_prepare(ContextId::CellFil, &f2b, vec!["anc_001".to_owned()])
        .expect("re-prepare");
    let rep = store
        .repair_run(&plan2, plan2.plan_digest)
        .expect("repair_run succeeds");
    assert_eq!(rep.new_generation, 2);
    assert!(rep.retained_old_segment.exists());
    assert_eq!(rep.retained_old_digest, hash::hash(&torn));
    assert_eq!(rep.restored_head.seq, 1);
    assert!(store.is_degraded(ContextId::CellFil).is_none());
}

#[test]
fn anchors_dangling_refs_adr_lead_08_as_of_and_composable_diffs() {
    let dir = temp_ledger_dir("anchors-diff");
    let mut store = LedgerStore::open(&dir, "local_testfs").expect("open");
    let lock_dig = hash::hash(b"lock");
    let tz_dig = hash::hash(b"iana-2026a");

    let r_src = store
        .append_batch(
            ContextId::CellSrc,
            "bat_s1",
            "harvester",
            "rev1",
            lock_dig,
            DurabilityClass::Durable,
            vec![simple_delta("src:rm26", "harvest", "public", b"raw")],
            Vec::new(),
            Some(time_ev(1_700_001_000)),
        )
        .expect("src1");
    let anc1 = publish_anchor(
        &store,
        "anc_0001",
        1,
        1,
        1,
        tz_dig,
        lock_dig,
        "rev1",
        time_ev(1_700_001_001),
    )
    .expect("anc1");

    // Valid cross-context ref from CELL-FIL -> CELL-SRC seq 1 succeeds.
    store
        .append_batch(
            ContextId::CellFil,
            "bat_f1",
            "filing-writer",
            "rev1",
            lock_dig,
            DurabilityClass::Durable,
            vec![DeltaRecord {
                subject: "ff:page700:2025".to_owned(),
                kind: "filing_fact".to_owned(),
                lane: "public".to_owned(),
                cas_root: Some(hash::hash(b"cas-obj")),
                refs: vec![ContextRef {
                    context: ContextId::CellSrc,
                    seq: r_src.seq,
                    digest: r_src.digest,
                }],
                payload: b"1000.00".to_vec(),
            }],
            Vec::new(),
            Some(time_ev(1_700_001_010)),
        )
        .expect("fil1");
    store
        .append_batch(
            ContextId::CellQuar,
            "bat_q1",
            "agent-lane-a",
            "rev1",
            lock_dig,
            DurabilityClass::Durable,
            vec![simple_delta("memo:1", "memo", "lane-a", b"private-a")],
            Vec::new(),
            Some(time_ev(1_700_001_015)),
        )
        .expect("quar1");
    let anc2 = publish_anchor(
        &store,
        "anc_0002",
        1,
        1,
        1,
        tz_dig,
        lock_dig,
        "rev1",
        time_ev(1_700_001_020),
    )
    .expect("anc2");

    // ADR-LEAD-08 lane-scoped ServedAnchor: clear head for CELL-FIL, opaque commitment for CELL-QUAR.
    let key = hash::derive_key("fpline.anchor.lane.v1", b"test-secret");
    let readable = BTreeSet::from([ContextId::CellSrc, ContextId::CellFil, ContextId::CellQuar]);
    let served = ServedAnchor::from_anchor(&anc2, "lane-a", &readable, &key);
    assert!(matches!(
        served.contexts.get(&ContextId::CellFil),
        Some(ServedContextHead::Clear(ContextHead { seq: 1, .. }))
    ));
    assert!(matches!(
        served.contexts.get(&ContextId::CellQuar),
        Some(ServedContextHead::OpaqueCommitment(_))
    ));
    // N and N-1 codec round-trip for ServedAnchor.
    for ver in [1_u16, 2_u16] {
        let frame = served.encode_frame(ver).expect("encode served anchor");
        let (decoded, observed_ver) = ServedAnchor::decode_frame(&frame).expect("decode");
        assert_eq!(observed_ver, ver);
        assert_eq!(decoded.contexts, served.contexts);
        assert_eq!(decoded.anchor_digest, served.anchor_digest);
    }

    // Snapshot mismatch discards snapshot and rebuilds authoritative roots from genesis.
    let mut bad_roots = anc2.state_roots.clone();
    bad_roots.insert(ContextId::CellFil, hash::hash(b"tampered"));
    let restored = restore_snapshot_or_genesis(&store, &anc2, &bad_roots, &anc2.contexts);
    assert!(!restored.used_snapshot);
    assert!(restored.discarded_mismatched_snapshot);
    assert_eq!(restored.verified_state_roots, anc2.state_roots);

    // Zero-lookahead as_of_decision & as_of_effective queries.
    let t_cut = Instant::from_unix_seconds(1_700_001_020);
    let interval = TimeInterval::new(
        Instant::from_unix_seconds(1_700_000_000),
        Instant::from_unix_seconds(1_700_002_000),
    )
    .unwrap();
    let rec_visible = StampedRecord {
        context: ContextId::CellFil,
        seq: 1,
        stamp: QuadTemporalStamp::new(
            interval,
            SupportedTime::at(Instant::from_unix_seconds(1_700_001_005)),
            AvailabilityTime::at(Instant::from_unix_seconds(1_700_001_010)),
            time_ev(1_700_001_010),
        ),
        value: "visible",
    };
    let rec_future_avail = StampedRecord {
        context: ContextId::CellFil,
        seq: 1,
        stamp: QuadTemporalStamp::new(
            interval,
            SupportedTime::at(Instant::from_unix_seconds(1_700_001_005)),
            AvailabilityTime::at(Instant::from_unix_seconds(1_700_001_500)), // after decision cut
            time_ev(1_700_001_010),
        ),
        value: "lookahead",
    };
    let rec_unknown_avail = StampedRecord {
        context: ContextId::CellFil,
        seq: 1,
        stamp: QuadTemporalStamp::new(
            interval,
            SupportedTime::at(Instant::from_unix_seconds(1_700_001_005)),
            AvailabilityTime::Unknown,
            time_ev(1_700_001_010),
        ),
        value: "unknown",
    };
    let stamped_records = [rec_visible, rec_future_avail, rec_unknown_avail];
    let res = query_as_of_decision(&anc2, t_cut, &stamped_records);
    assert_eq!(res.len(), 1);
    assert_eq!(res[0].value, "visible");

    let legal_ok = LegalStampedRecord {
        context: ContextId::CellFil,
        seq: 1,
        legal_time: LegalTime::new(
            SupportedTime::at(Instant::from_unix_seconds(1_700_001_000)),
            interval,
            AvailabilityTime::at(Instant::from_unix_seconds(1_700_001_005)),
            time_ev(1_700_001_010),
        ),
        value: "tariff-effective",
    };
    assert_eq!(
        query_as_of_effective(&anc2, Instant::from_unix_seconds(1_700_001_100), t_cut, &[legal_ok])
            .len(),
        1
    );

    // Append batches across MULTIPLE contexts (CELL-SRC + CELL-DEC) -> anc3, proving
    // composable anchor_diff(1,2) ∘ anchor_diff(2,3) == anchor_diff(1,3) even when contexts interleave!
    store
        .append_batch(
            ContextId::CellSrc,
            "bat_s2",
            "harvester",
            "rev1",
            lock_dig,
            DurabilityClass::Durable,
            vec![simple_delta("src:rm26-final", "harvest", "public", b"raw2")],
            Vec::new(),
            Some(time_ev(1_700_001_025)),
        )
        .expect("src2");
    store
        .append_batch(
            ContextId::CellDec,
            "bat_d1",
            "lead",
            "rev1",
            lock_dig,
            DurabilityClass::Durable,
            vec![simple_delta("dec:m0", "continue", "public", b"ok")],
            Vec::new(),
            Some(time_ev(1_700_001_030)),
        )
        .expect("dec1");
    let anc3 = publish_anchor(
        &store,
        "anc_0003",
        1,
        1,
        1,
        tz_dig,
        lock_dig,
        "rev1",
        time_ev(1_700_001_035),
    )
    .expect("anc3");

    let d12 = anchor_diff(&store, &anc1, &anc2, None, None, Some("lane-a"));
    let d23 = anchor_diff(&store, &anc2, &anc3, None, None, Some("lane-a"));
    let d13 = anchor_diff(&store, &anc1, &anc3, None, None, Some("lane-a"));
    let composed = d12.compose(&d23).expect("compose");
    assert_eq!(composed.entries, d13.entries);
    assert_eq!(composed.digest(), d13.digest());

    // Dangling cross-context reference MUST be rejected at anchor publication.
    store
        .append_batch(
            ContextId::CellScr,
            "bat_dangling",
            "screen-writer",
            "rev1",
            lock_dig,
            DurabilityClass::Durable,
            vec![DeltaRecord {
                subject: "scr:bad".to_owned(),
                kind: "screen".to_owned(),
                lane: "public".to_owned(),
                cas_root: None,
                refs: vec![ContextRef {
                    context: ContextId::CellSrc,
                    seq: 999,
                    digest: hash::hash(b"nonexistent"),
                }],
                payload: b"bad".to_vec(),
            }],
            Vec::new(),
            Some(time_ev(1_700_001_040)),
        )
        .expect("batch appends");
    let bad_anc = publish_anchor(
        &store,
        "anc_bad",
        1,
        1,
        1,
        tz_dig,
        lock_dig,
        "rev1",
        time_ev(1_700_001_045),
    )
    .expect_err("dangling reference must refuse anchor publication");
    assert!(matches!(bad_anc, AnchorError::DanglingReference { .. }));
}

#[test]
fn public_lane_anchor_diff_filters_private_deltas_and_owner_persists_across_restart() {
    let dir = temp_ledger_dir("lane-isolation-restart");
    let lock_dig = hash::hash(b"lock");
    let tz_dig = hash::hash(b"iana-2026a");
    {
        let mut store = LedgerStore::open(&dir, "local_testfs").expect("open 1");
        let a0 = publish_anchor(&store, "anc_0", 1, 1, 1, tz_dig, lock_dig, "rev1", time_ev(1_700_002_000))
            .expect("anc0");
        store
            .append_batch(
                ContextId::CellFil,
                "bat_priv",
                "fplined-CELL-FIL",
                "rev1",
                lock_dig,
                DurabilityClass::Durable,
                vec![
                    simple_delta("ff_pub", "filing", "public", b"pub-data"),
                    simple_delta("ff_op", "filing", "operator", b"private-operator-data"),
                ],
                Vec::new(),
                Some(time_ev(1_700_002_010)),
            )
            .expect("append mixed lanes");
        let a1 = publish_anchor(&store, "anc_1", 1, 1, 1, tz_dig, lock_dig, "rev1", time_ev(1_700_002_020))
            .expect("anc1");

        // INV-RB-09: Public lane diff MUST hide operator-lane deltas even inside CELL-FIL!
        let pub_diff = anchor_diff(&store, &a0, &a1, None, None, Some("public"));
        assert_eq!(pub_diff.entries.len(), 1);
        assert_eq!(pub_diff.entries[0].delta.subject, "ff_pub");

        // Operator lane sees both public and operator deltas inside CELL-FIL.
        let op_diff = anchor_diff(&store, &a0, &a1, None, None, Some("operator"));
        assert_eq!(op_diff.entries.len(), 2);
    }

    // INV-SUB-08: Reopening LedgerStore MUST preserve CELL-FIL owner and refuse a rogue writer!
    let mut reopened = LedgerStore::open(&dir, "local_testfs").expect("reopen");
    let rogue = reopened
        .append_batch(
            ContextId::CellFil,
            "bat_rogue_after_restart",
            "rogue-writer",
            "rev1",
            lock_dig,
            DurabilityClass::Durable,
            vec![simple_delta("ff_rogue", "filing", "public", b"hijack")],
            Vec::new(),
            Some(time_ev(1_700_002_030)),
        )
        .expect_err("rogue writer after restart must be refused");
    assert!(matches!(rogue, LedgerError::DuplicateWriter { .. }));
}

#[test]
fn exclusive_store_lock_fences_second_handle_and_mixed_producer_prefix_truncation() {
    let dir = temp_ledger_dir("lock-and-mixed-producer");
    let lock_dig = hash::hash(b"lock");
    let tz_dig = hash::hash(b"iana-2026a");

    // 1. Live LedgerStore holds exclusive OS lock; second open on SAME dir MUST refuse StoreLocked (exit 4)!
    let (seg_path, legitimate_batch) = {
        let mut store = LedgerStore::open(&dir, "local_testfs").expect("open 1");
        let second = LedgerStore::open(&dir, "local_testfs");
        assert!(
            matches!(second, Err(LedgerError::StoreLocked { .. })),
            "second concurrent handle on same data_dir must fail with StoreLocked"
        );
        assert_eq!(second.err().unwrap().exit_code(), 4);

        // Empty combiner staging must also be refused cleanly.
        let empty_tx = store.stage_cross_context("tx_empty", vec![], "rev1", lock_dig, time_ev(1_700_003_000));
        assert!(empty_tx.is_err());

        store
            .append_batch(
                ContextId::CellFil,
                "bat_legit_1",
                "writer-alpha",
                "rev1",
                lock_dig,
                DurabilityClass::Durable,
                vec![simple_delta("ff_legit", "filing", "public", b"legit")],
                Vec::new(),
                Some(time_ev(1_700_003_010)),
            )
            .expect("append legit batch 1");
        let seg_path = store.active_segment_path(ContextId::CellFil);
        let b1 = store.batches_for(ContextId::CellFil)[0].clone();
        (seg_path, b1)
    };

    // 2. Forge a valid-CRC mixed-producer suffix (batch 2 by rogue writer) on disk (healthy segment case).
    let mut forged_batch2 = legitimate_batch.clone();
    forged_batch2.seq = 2;
    forged_batch2.batch_id = "bat_rogue_2".into();
    forged_batch2.producer = "rogue-writer".into();
    forged_batch2.prev_hash = legitimate_batch.digest();
    forged_batch2.deltas = vec![simple_delta("ff_rogue", "filing", "public", b"poison")];
    let (mixed_bytes, _) = encode_segment(
        ContextId::CellFil,
        &[legitimate_batch.clone(), forged_batch2.clone()],
        2,
    )
    .expect("encode forged mixed-producer segment");
    fs::write(&seg_path, &mixed_bytes).expect("write forged mixed segment");

    // Reopen MUST mark CELL-FIL degraded AND truncate live batches strictly to verified prefix [seq 1]!
    {
        let reopened = LedgerStore::open(&dir, "local_testfs").expect("reopen degraded mixed-producer");
        assert!(
            reopened.is_degraded(ContextId::CellFil).is_some(),
            "mixed-producer segment must degrade CELL-FIL"
        );
        assert_eq!(
            reopened.batches_for(ContextId::CellFil).len(),
            1,
            "suspect mixed-producer suffix must NOT be installed into live state"
        );
        assert_eq!(reopened.head(ContextId::CellFil).seq, 1);
        assert_eq!(reopened.writer_owner(ContextId::CellFil), Some("writer-alpha"));
        let anc = publish_anchor(&reopened, "anc_prefix_only", 1, 1, 1, tz_dig, lock_dig, "rev1", time_ev(1_700_003_020))
            .expect("publish anchor over verified prefix");
        assert_eq!(anc.contexts.get(&ContextId::CellFil).unwrap().seq, 1);
    }

    // 3. Same mixed-producer prefix PLUS torn tail bytes at EOF -> STILL truncates strictly to seq 1!
    let mut mixed_plus_torn = mixed_bytes;
    mixed_plus_torn.extend_from_slice(&[0xff, 0x00, 0x10]);
    fs::write(&seg_path, &mixed_plus_torn).expect("write mixed + torn segment");
    let reopened_torn = LedgerStore::open(&dir, "local_testfs").expect("reopen mixed+torn");
    assert!(reopened_torn.is_degraded(ContextId::CellFil).is_some());
    assert_eq!(reopened_torn.batches_for(ContextId::CellFil).len(), 1);
    assert_eq!(reopened_torn.head(ContextId::CellFil).seq, 1);
}
