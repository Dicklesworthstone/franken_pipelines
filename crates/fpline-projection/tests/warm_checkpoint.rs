//! Cut-verified disposable `FMT-PROJ-1` warm-start checkpoint tests (`BD-955`, `INV-SUB-12`).

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use fpline_core::hash::hash;
use fpline_projection::snapshot::{FORMAT_VERSION, KIND_PROJ_SEG, MAGIC, decode_verified_snapshot};
use fpline_projection::{
    DEFAULT_AMOUNT_SCALE, FilingFactRow, FilingQuery, ProjectionBatch, ProjectionCut,
    ProjectionError, ProjectionEvent, ProjectionStore, RegisteredScale, SnapshotRejectReason, TariffTextRow,
    WarmStartDisposition,
};

fn scratch_dir(tag: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!(
        "fpline_proj_warm_{tag}_{}_{nanos}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

#[allow(clippy::type_complexity)]
fn fixture_batches() -> (Vec<ProjectionBatch>, ProjectionCut, BTreeMap<String, (u64, [u8; 32])>) {
    let d1 = *hash(b"batch-fil-1").as_bytes();
    let d2 = *hash(b"batch-reg-1").as_bytes();
    let b1 = ProjectionBatch {
        context: "CELL-FIL".into(),
        seq: 1,
        batch_digest: d1,
        events: vec![
            ProjectionEvent::UpsertFilingFact(FilingFactRow {
                fact_id: "ff_2025_001".into(),
                context: "CELL-FIL".into(),
                seq: 1,
                company_id: "C000118".into(),
                form_kind: "Form6".into(),
                report_year: 2025,
                schedule: "Page700".into(),
                line_code: "L10".into(),
                account: "400".into(),
                amount_mantissa: 12_345_678_901_234,
                amount_scale: 2,
                amount_unit: "USD".into(),
                source_cas_digest: *hash(b"cas-ff-1").as_bytes(),
                effective_utc_ns: 1_767_225_600_000_000_000,
                decision_utc_ns: 1_767_225_600_000_000_000,
            }),
            ProjectionEvent::UpsertFilingFact(FilingFactRow {
                fact_id: "ff_2025_002".into(),
                context: "CELL-FIL".into(),
                seq: 1,
                company_id: "C000118".into(),
                form_kind: "Form6".into(),
                report_year: 2025,
                schedule: "Page700".into(),
                line_code: "L11".into(),
                account: "401".into(),
                amount_mantissa: -42_500_000,
                amount_scale: 2,
                amount_unit: "USD".into(),
                source_cas_digest: *hash(b"cas-ff-2").as_bytes(),
                effective_utc_ns: 1_767_225_600_000_000_000,
                decision_utc_ns: 1_767_225_600_000_000_000,
            }),
        ],
    };
    let b2 = ProjectionBatch {
        context: "CELL-REG".into(),
        seq: 1,
        batch_digest: d2,
        events: vec![ProjectionEvent::UpsertTariffText(TariffTextRow {
            tariff_id: "trf_oil_342_3".into(),
            context: "CELL-REG".into(),
            seq: 1,
            pipeline_id: "C000118".into(),
            section_id: "18-CFR-342.3".into(),
            title: "Oil Indexing Ceiling".into(),
            body: "Annual July 1 ceiling multiplier computation under 18 CFR 342.3".into(),
            effective_utc_ns: 1_782_864_000_000_000_000,
            source_cas_digest: *hash(b"cas-trf-1").as_bytes(),
        })],
    };
    let cut = ProjectionCut::from_heads(
        "anc_0000000000000002",
        BTreeMap::from([("CELL-FIL".into(), 1), ("CELL-REG".into(), 1)]),
    );
    let hwms = BTreeMap::from([("CELL-FIL".into(), (1, d1)), ("CELL-REG".into(), (1, d2))]);
    (vec![b1, b2], cut, hwms)
}

#[test]
fn segments_warm_checkpoint_roundtrip_and_golden_header() {
    let scale = RegisteredScale::new("amount", DEFAULT_AMOUNT_SCALE).expect("scale");
    let (batches, cut, hwms) = fixture_batches();
    let dir = scratch_dir("seg_rt");

    let mut producer = ProjectionStore::open_segments(scale.clone());
    let rebuilt = producer
        .rebuild_from_log(&batches, cut.clone())
        .expect("rebuild");
    let exported = producer.export_verified_snapshot().expect("export");
    assert_eq!(&exported[0..4], MAGIC);
    assert_eq!(u16::from_le_bytes([exported[4], exported[5]]), KIND_PROJ_SEG);
    assert_eq!(u16::from_le_bytes([exported[6], exported[7]]), FORMAT_VERSION);

    let saved_digest = producer
        .persist_warm_checkpoint(&dir, "snapshot.fproj")
        .expect("persist warm checkpoint");
    assert_eq!(saved_digest, rebuilt.projection_digest);

    let mut consumer = ProjectionStore::open_segments(scale);
    let warm = consumer
        .restore_or_rebuild_from_log(&dir.join("snapshot.fproj"), &hwms, &batches, cut.clone())
        .expect("warm restore");
    assert_eq!(warm.disposition, WarmStartDisposition::WarmSnapshot);
    assert_eq!(warm.batches_replayed, 0);
    assert_eq!(warm.projection_digest, rebuilt.projection_digest);

    let q_prod = producer.query_filing_facts(&FilingQuery::default()).expect("prod query");
    let q_cons = consumer.query_filing_facts(&FilingQuery::default()).expect("cons query");
    assert_eq!(q_prod.value, q_cons.value);
    assert_eq!(q_prod.projection_digest, q_cons.projection_digest);

    let a_prod = producer
        .aggregate_filing_amounts(&FilingQuery::default())
        .expect("prod agg");
    let a_cons = consumer
        .aggregate_filing_amounts(&FilingQuery::default())
        .expect("cons agg");
    assert_eq!(a_prod.value, a_cons.value);

    let t_prod = producer.search_tariffs("ceiling", None, false).expect("prod tariff");
    let t_cons = consumer.search_tariffs("ceiling", None, false).expect("cons tariff");
    assert_eq!(t_prod.value, t_cons.value);
}

#[test]
fn warm_checkpoint_rejects_corruption_truncation_scale_hwm_and_cut_drift() {
    let scale = RegisteredScale::new("amount", DEFAULT_AMOUNT_SCALE).expect("scale");
    let (batches, cut, hwms) = fixture_batches();
    let dir = scratch_dir("neg");

    let mut producer = ProjectionStore::open_segments(scale.clone());
    let rebuilt = producer
        .rebuild_from_log(&batches, cut.clone())
        .expect("rebuild");
    let frame = producer.export_verified_snapshot().expect("export");

    // 1. Single bit-flip in body triggers ChecksumMismatch and clean rebuild fallback.
    let mut flipped = frame.clone();
    flipped[24] ^= 0x01;
    assert!(matches!(
        decode_verified_snapshot(&flipped, &scale, &hwms),
        Err(SnapshotRejectReason::ChecksumMismatch(_))
    ));
    let corrupt_path = dir.join("corrupt.fproj");
    fs::write(&corrupt_path, &flipped).expect("write corrupt");
    let mut consumer = ProjectionStore::open_segments(scale.clone());
    let receipt = consumer
        .restore_or_rebuild_from_log(&corrupt_path, &hwms, &batches, cut.clone())
        .expect("fallback rebuild");
    assert!(matches!(
        receipt.disposition,
        WarmStartDisposition::RebuiltFromLog {
            reason: SnapshotRejectReason::ChecksumMismatch(_)
        }
    ));
    assert_eq!(receipt.batches_replayed, batches.len() as u64);
    assert_eq!(receipt.projection_digest, rebuilt.projection_digest);

    // 2. Truncated frame rejected.
    let truncated = &frame[..frame.len() - 7];
    assert!(matches!(
        decode_verified_snapshot(truncated, &scale, &hwms),
        Err(SnapshotRejectReason::CorruptFrame(_))
    ));

    // 3. Wrong RegisteredScale rejected.
    let wrong_scale = RegisteredScale::new("amount", 4).expect("scale 4");
    assert!(matches!(
        decode_verified_snapshot(&frame, &wrong_scale, &hwms),
        Err(SnapshotRejectReason::ScaleMismatch { .. })
    ));

    // 4. Advanced HWM seq or changed batch digest rejected.
    let mut advanced_hwms = hwms.clone();
    advanced_hwms.insert("CELL-FIL".into(), (2, *hash(b"batch-fil-2").as_bytes()));
    assert!(matches!(
        decode_verified_snapshot(&frame, &scale, &advanced_hwms),
        Err(SnapshotRejectReason::HwmMismatch(_))
    ));

    // 5. Cut anchor mismatch rejected via restore_or_rebuild_from_log.
    let other_cut = ProjectionCut::from_heads(
        "anc_0000000000000099",
        BTreeMap::from([("CELL-FIL".into(), 1), ("CELL-REG".into(), 1)]),
    );
    let good_path = dir.join("good.fproj");
    fs::write(&good_path, &frame).expect("write good");
    let mut cut_consumer = ProjectionStore::open_segments(scale);
    let cut_receipt = cut_consumer
        .restore_or_rebuild_from_log(&good_path, &hwms, &batches, other_cut)
        .expect("cut mismatch rebuild");
    assert!(matches!(
        cut_receipt.disposition,
        WarmStartDisposition::RebuiltFromLog {
            reason: SnapshotRejectReason::CutMismatch(_)
        }
    ));
}

#[test]
fn inconsistent_row_positions_refuse_the_entire_batch_on_both_backends() {
    fn check(mut store: ProjectionStore) {
        let (batches, cut, hwms) = fixture_batches();
        let original = store.canonical_digest().unwrap();
        for (ctx, seq) in [("CELL-REG", 1), ("CELL-FIL", 2), ("CELL-FIL", 0)] {
            let mut wrong = batches[0].clone();
            let ProjectionEvent::UpsertFilingFact(row) = &mut wrong.events[1] else { panic!("fixture fact") };
            row.context = ctx.to_owned();
            row.seq = seq;
            assert!(matches!(store.apply_batch(&wrong), Err(ProjectionError::CutIntegrityViolation { .. })));
            assert!(store.hwm_digests().is_empty());
            assert_eq!(store.canonical_digest().unwrap(), original);
        }
        for batch in &batches {
            store.apply_batch(batch).unwrap();
        }
        store.seal_cut(cut).unwrap();
        assert_eq!(store.hwm_digests(), hwms);
        assert_eq!(store.query_filing_facts(&FilingQuery::default()).unwrap().value.len(), 2);
    }
    let scale = RegisteredScale::new("amount", DEFAULT_AMOUNT_SCALE).unwrap();
    check(ProjectionStore::open_segments(scale.clone()));
    #[cfg(feature = "fsqlite")]
    check(ProjectionStore::open_fsqlite_deterministic(scale, 23, 1, 1).unwrap());
}

#[test]
fn recovery_rejects_an_unrelated_log_at_the_same_sequence_before_installing_it() {
    let scale = RegisteredScale::new("amount", DEFAULT_AMOUNT_SCALE).unwrap();
    let (batches, cut, hwms) = fixture_batches();
    let dir = scratch_dir("other_log");
    let mut store = ProjectionStore::open_segments(scale);
    let original = store.rebuild_from_log(&batches, cut.clone()).unwrap();
    let mut unrelated = batches.clone();
    unrelated[0].batch_digest = *hash(b"another CELL-FIL batch at seq 1").as_bytes();
    let path = dir.join("snapshot.fproj");
    for missing in [true, false] {
        if !missing { fs::write(&path, b"truncated").unwrap(); }
        let failure = store.restore_or_rebuild_from_log(&path, &hwms, &unrelated, cut.clone());
        assert!(matches!(failure, Err(ProjectionError::CutIntegrityViolation { .. })));
        assert_eq!(store.hwm_digests(), hwms);
        assert_eq!(store.sealed_digest(), None);
        assert!(matches!(
            store.query_filing_facts(&FilingQuery::default()),
            Err(ProjectionError::ProjectionRebuilding { .. })
        ));
        let recovered = store.restore_or_rebuild_from_log(&path, &hwms, &batches, cut.clone()).unwrap();
        assert_eq!(recovered.projection_digest, original.projection_digest);
        assert_eq!(store.sealed_digest(), Some(original.projection_digest));
    }
}

#[test]
fn fresh_checksums_cannot_put_a_row_outside_the_retained_ledger_cut() {
    let scale = RegisteredScale::new("amount", DEFAULT_AMOUNT_SCALE).unwrap();
    let (batches, cut, hwms) = fixture_batches();
    let dir = scratch_dir("row_cut");
    let mut store = ProjectionStore::open_segments(scale.clone());
    let original = store.rebuild_from_log(&batches, cut.clone()).unwrap();
    let frame = store.export_verified_snapshot().unwrap();
    let facts = store.query_filing_facts(&FilingQuery::default()).unwrap().value;
    for (case, context, seq) in [("genesis", "CELL-FIL", 0), ("future", "CELL-FIL", 2),
        ("unknown", "CELL-UNKNOWN", 1), ("tariff", "CELL-REG", u64::MAX)]
    {
        let mut rows = decode_verified_snapshot(&frame, &scale, &hwms).unwrap();
        if case == "tariff" {
            rows.tariffs[0].seq = seq;
        } else {
            rows.facts[0].1.context = context.into();
            rows.facts[0].1.seq = seq;
        }
        // Use the production encoder to bind the altered rows into all three
        // digests. A checksum-only test would never exercise the cut check.
        let (changed, digest) = fpline_projection::snapshot::encode_verified_snapshot(
            &scale, &cut, &hwms,
            &rows.facts.iter().map(|(k, r)| (*k, r)).collect::<Vec<_>>(),
            &rows.tariffs.iter().collect::<Vec<_>>(),
        );
        assert_ne!(digest, original.projection_digest);
        assert!(matches!(
            store.try_warm_load_for_cut(&changed, &hwms, cut.clone()).unwrap(),
            Err(SnapshotRejectReason::CutMismatch(_))
        ), "{case}");
        assert_eq!(store.sealed_digest(), Some(original.projection_digest));
        assert_eq!(store.export_verified_snapshot().unwrap(), frame);
        let path = dir.join(format!("{case}.fproj"));
        fs::write(&path, changed).unwrap();
        let mut other = ProjectionStore::open_segments(scale.clone());
        let restored = other.restore_or_rebuild_from_log(&path, &hwms, &batches, cut.clone()).unwrap();
        assert!(matches!(restored.disposition, WarmStartDisposition::RebuiltFromLog {
            reason: SnapshotRejectReason::CutMismatch(_)
        }));
        assert_eq!(restored.batches_replayed, batches.len() as u64);
        assert_eq!(restored.projection_digest, original.projection_digest);
        assert_eq!(other.query_filing_facts(&FilingQuery::default()).unwrap().value, facts);
    }
}

#[test]
fn metadata_permutations_are_rejected_before_map_insertion_can_hide_them() {
    let scale = RegisteredScale::new("amount", DEFAULT_AMOUNT_SCALE).unwrap();
    let (batches, cut, hwms) = fixture_batches();
    let mut store = ProjectionStore::open_segments(scale.clone());
    store.rebuild_from_log(&batches, cut).unwrap();
    let frame = store.export_verified_snapshot().unwrap();
    let body = &frame[16..frame.len() - 36];
    let first = body.windows(8).position(|s| s == b"CELL-FIL").unwrap() - 4;
    let head_len = 4 + 8 + 8;
    for (start, width) in [(first, head_len), (first + 2 * head_len + 4, head_len + 32)] {
        let mut swapped = body.to_vec();
        assert_eq!(&swapped[start + width + 4..start + width + 12], b"CELL-REG");
        swapped[start..start + 2 * width].rotate_left(width);
        let mutated = rechecksum_frame(&swapped);
        assert!(matches!(decode_verified_snapshot(&mutated, &scale, &hwms),
            Err(SnapshotRejectReason::CorruptFrame(msg)) if msg.contains("canonical wire order")));
    }
}

fn rechecksum_frame(body: &[u8]) -> Vec<u8> {
    let mut frame = Vec::with_capacity(16 + body.len() + 36);
    frame.extend_from_slice(MAGIC);
    frame.extend_from_slice(&KIND_PROJ_SEG.to_le_bytes());
    frame.extend_from_slice(&FORMAT_VERSION.to_le_bytes());
    frame.extend_from_slice(&(body.len() as u64).to_le_bytes());
    frame.extend_from_slice(body);
    // Portable CRC32C (Castagnoli) matching snapshot.rs
    let mut crc = 0xFFFF_FFFFu32;
    for &b in &frame {
        crc ^= u32::from(b);
        for _ in 0..8 {
            crc = if (crc & 1) != 0 {
                (crc >> 1) ^ 0x82F6_3B78
            } else {
                crc >> 1
            };
        }
    }
    crc = !crc;
    frame.extend_from_slice(&crc.to_le_bytes());
    let trailer = hash(&frame);
    frame.extend_from_slice(trailer.as_bytes());
    frame
}

#[test]
fn warm_checkpoint_rejects_oversized_counts_without_oom_empty_anchor_and_out_of_order_rows() {
    let scale = RegisteredScale::new("amount", DEFAULT_AMOUNT_SCALE).expect("scale");
    let (batches, cut, hwms) = fixture_batches();
    let mut producer = ProjectionStore::open_segments(scale.clone());
    producer.rebuild_from_log(&batches, cut.clone()).expect("rebuild");
    let valid = producer.export_verified_snapshot().expect("export");

    // 1. Crafted frame with empty anchor_id (re-checksummed) must fail with CorruptFrame.
    let mut empty_anchor_body = Vec::new();
    empty_anchor_body.extend_from_slice(&[0x11u8; 32]); // stored_digest
    empty_anchor_body.extend_from_slice(&(6u32).to_le_bytes());
    empty_anchor_body.extend_from_slice(b"amount");
    empty_anchor_body.push(DEFAULT_AMOUNT_SCALE);
    empty_anchor_body.extend_from_slice(&(0u32).to_le_bytes()); // empty anchor_id
    empty_anchor_body.extend_from_slice(&[0x22u8; 32]);
    let empty_anchor_frame = rechecksum_frame(&empty_anchor_body);
    assert!(matches!(
        decode_verified_snapshot(&empty_anchor_frame, &scale, &hwms),
        Err(SnapshotRejectReason::CorruptFrame(ref msg)) if msg.contains("anchor_id")
    ));

    // 2. Crafted tiny frame declaring fact_count = 5_000_000 (re-checksummed) must fail with
    //    CorruptFrame (EOF) without attempting a 1.5 GB upfront Vec allocation!
    let mut oom_body = Vec::new();
    oom_body.extend_from_slice(&[0x11u8; 32]); // stored_digest
    oom_body.extend_from_slice(&(6u32).to_le_bytes());
    oom_body.extend_from_slice(b"amount");
    oom_body.push(DEFAULT_AMOUNT_SCALE);
    oom_body.extend_from_slice(&(cut.anchor_id.len() as u32).to_le_bytes());
    oom_body.extend_from_slice(cut.anchor_id.as_bytes());
    oom_body.extend_from_slice(&cut.anchor_digest);
    oom_body.extend_from_slice(&(cut.context_heads.len() as u32).to_le_bytes());
    for (ctx, seq) in &cut.context_heads {
        oom_body.extend_from_slice(&(ctx.len() as u32).to_le_bytes());
        oom_body.extend_from_slice(ctx.as_bytes());
        oom_body.extend_from_slice(&seq.to_le_bytes());
    }
    oom_body.extend_from_slice(&(hwms.len() as u32).to_le_bytes());
    for (ctx, (seq, dig)) in &hwms {
        oom_body.extend_from_slice(&(ctx.len() as u32).to_le_bytes());
        oom_body.extend_from_slice(ctx.as_bytes());
        oom_body.extend_from_slice(&seq.to_le_bytes());
        oom_body.extend_from_slice(dig);
    }
    oom_body.extend_from_slice(&5_000_000u32.to_le_bytes()); // malicious fact_count
    let oom_frame = rechecksum_frame(&oom_body);
    assert!(matches!(
        decode_verified_snapshot(&oom_frame, &scale, &hwms),
        Err(SnapshotRejectReason::CorruptFrame(_))
    ));

    // 3. Out-of-order facts in a re-checksummed frame must be rejected (never silently re-sorted).
    //    In fixture_batches, ff_2025_002 (-42.5M) precedes ff_2025_001 (+12.3T) in canonical order.
    let valid_body = &valid[16..valid.len() - 36];
    let f2_pos = valid_body
        .windows(b"ff_2025_002".len())
        .position(|w| w == b"ff_2025_002")
        .expect("ff_2025_002 offset")
        - 20; // 16-byte OrderedDecimalKey + 4-byte str len
    let f1_pos = valid_body
        .windows(b"ff_2025_001".len())
        .position(|w| w == b"ff_2025_001")
        .expect("ff_2025_001 offset")
        - 20;
    let tariffs_pos = valid_body
        .windows(b"trf_oil_342_3".len())
        .position(|w| w == b"trf_oil_342_3")
        .expect("tariff offset")
        - 8; // 4-byte tariff_count + 4-byte str len
    assert!(f2_pos < f1_pos && f1_pos < tariffs_pos);
    let mut swapped_body = Vec::with_capacity(valid_body.len());
    swapped_body.extend_from_slice(&valid_body[..f2_pos]);
    swapped_body.extend_from_slice(&valid_body[f1_pos..tariffs_pos]);
    swapped_body.extend_from_slice(&valid_body[f2_pos..f1_pos]);
    swapped_body.extend_from_slice(&valid_body[tariffs_pos..]);
    let swapped_frame = rechecksum_frame(&swapped_body);
    assert!(matches!(
        decode_verified_snapshot(&swapped_frame, &scale, &hwms),
        Err(SnapshotRejectReason::CorruptFrame(ref msg)) if msg.contains("canonical wire order")
    ));
}

#[cfg(feature = "fsqlite")]
#[test]
fn fsqlite_and_segments_warm_checkpoint_cross_backend_bit_parity() {
    let scale = RegisteredScale::new("amount", DEFAULT_AMOUNT_SCALE).expect("scale");
    let (batches, cut, hwms) = fixture_batches();
    let dir = scratch_dir("fsqlite_parity");

    let mut fsql_prod =
        ProjectionStore::open_fsqlite_deterministic(scale.clone(), 7, 1, 1).expect("fsqlite prod");
    let fsql_rebuilt = fsql_prod
        .rebuild_from_log(&batches, cut.clone())
        .expect("fsqlite rebuild");
    fsql_prod
        .persist_warm_checkpoint(&dir, "snapshot.fproj")
        .expect("persist from fsqlite");

    // Warm-load fsqlite-exported checkpoint into fresh fsqlite AND into fresh segments-only.
    let mut fsql_warm =
        ProjectionStore::open_fsqlite_deterministic(scale.clone(), 8, 1, 1).expect("fsqlite warm");
    let fsql_receipt = fsql_warm
        .restore_or_rebuild_from_log(&dir.join("snapshot.fproj"), &hwms, &batches, cut.clone())
        .expect("fsqlite warm load");
    assert_eq!(fsql_receipt.disposition, WarmStartDisposition::WarmSnapshot);
    assert_eq!(fsql_receipt.batches_replayed, 0);
    assert_eq!(fsql_receipt.projection_digest, fsql_rebuilt.projection_digest);

    let mut seg_warm = ProjectionStore::open_segments(scale);
    let seg_receipt = seg_warm
        .restore_or_rebuild_from_log(&dir.join("snapshot.fproj"), &hwms, &batches, cut)
        .expect("segments warm load");
    assert_eq!(seg_receipt.disposition, WarmStartDisposition::WarmSnapshot);
    assert_eq!(seg_receipt.projection_digest, fsql_rebuilt.projection_digest);

    assert_eq!(
        fsql_warm
            .query_filing_facts(&FilingQuery::default())
            .expect("fsql query")
            .value,
        seg_warm
            .query_filing_facts(&FilingQuery::default())
            .expect("seg query")
            .value
    );
    assert_eq!(
        fsql_warm
            .search_tariffs("342.3", None, false)
            .expect("fsql tariff")
            .value,
        seg_warm
            .search_tariffs("342.3", None, false)
            .expect("seg tariff")
            .value
    );
}

#[cfg(unix)]
#[test]
fn wave8_warm_checkpoint_rejects_symlink_even_to_valid_snapshot_and_rebuilds() {
    let scale = RegisteredScale::new("amount", DEFAULT_AMOUNT_SCALE).expect("scale");
    let (batches, cut, hwms) = fixture_batches();
    let dir = std::env::temp_dir().join(format!("fpline_proj_sym_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("mkdir");
    let mut producer = ProjectionStore::open_segments(scale.clone());
    let expected = producer.rebuild_from_log(&batches, cut.clone()).expect("rebuild");
    let valid_bytes = producer.export_verified_snapshot().expect("export");
    let real_snap = dir.join("real_valid.fproj");
    let sym_snap = dir.join("snapshot.fproj");
    std::fs::write(&real_snap, &valid_bytes).expect("write valid snap");
    std::os::unix::fs::symlink(&real_snap, &sym_snap).expect("symlink snap");

    let mut consumer = ProjectionStore::open_segments(scale);
    let receipt = consumer
        .restore_or_rebuild_from_log(&sym_snap, &hwms, &batches, cut)
        .expect("fallback rebuild");
    assert!(
        matches!(
            receipt.disposition,
            WarmStartDisposition::RebuiltFromLog { reason: SnapshotRejectReason::IoError(ref msg) }
                if msg.contains("symlink")
        ),
        "expected IoError mentioning symlink, got {:?}",
        receipt.disposition
    );
    assert_eq!(receipt.projection_digest, expected.projection_digest);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn wave12_oversized_checkpoint_rebuilds_via_shared_cap() {
    let scale = RegisteredScale::new("amount", DEFAULT_AMOUNT_SCALE).expect("scale");
    let (batches, cut, hwms) = fixture_batches();
    let dir = scratch_dir("w12_cap_sparse");
    let mut producer = ProjectionStore::open_segments(scale.clone());
    let expected = producer.rebuild_from_log(&batches, cut.clone()).expect("rebuild");
    let big_path = dir.join("oversized.fproj");
    let f = std::fs::File::create(&big_path).expect("create sparse");
    f.set_len((fpline_projection::MAX_CHECKPOINT_BYTES as u64) + 1)
        .expect("set_len");
    drop(f);

    let mut consumer = ProjectionStore::open_segments(scale.clone());
    let receipt = consumer
        .restore_or_rebuild_from_log(&big_path, &hwms, &batches, cut)
        .expect("fallback rebuild");
    assert!(
        matches!(
            receipt.disposition,
            WarmStartDisposition::RebuiltFromLog { reason: SnapshotRejectReason::IoError(ref msg) }
                if msg.contains("cap")
        ),
        "expected IoError mentioning cap, got {:?}",
        receipt.disposition
    );
    assert_eq!(receipt.projection_digest, expected.projection_digest);
    // Wave-13/14 W12-SD-9 + W13-SC-8: save-side & decode-side bounded caps refuse oversized frames.
    let small_path = dir.join("capped_save.fproj");
    let save_err = fpline_projection::snapshot::persist_snapshot_bytes_bounded(
        &dir,
        "capped_save.fproj",
        b"0123456789",
        8,
    )
    .expect_err("oversized save frame must fail cap");
    assert!(save_err.to_string().contains("cap"), "got {save_err}");
    assert!(std::fs::symlink_metadata(&small_path).is_err());
    let dec_err = fpline_projection::snapshot::decode_verified_snapshot_bounded(
        b"0123456789",
        &scale,
        &hwms,
        8,
    )
    .expect_err("oversized decode frame must fail with CorruptFrame");
    assert!(
        matches!(dec_err, SnapshotRejectReason::CorruptFrame(ref msg) if msg.contains("cap")),
        "expected CorruptFrame mentioning cap, got {dec_err:?}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
