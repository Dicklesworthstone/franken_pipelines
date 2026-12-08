//! Contract tests for `fpline-projection` (BD-025, INT-FSQL-01, KILL-FSQL parity).

use std::collections::BTreeMap;

use fpline_core::OutputClass;
use fpline_core::hash::Hasher;
use fpline_runtime::storage::{DurableFs, OsDurableFs};
use fpline_projection::{
    DEFAULT_AMOUNT_SCALE, FilingFactRow, FilingQuery, KeyError, OrderedDecimalKey,
    ProjectionBackendKind, ProjectionBatch, ProjectionCut, ProjectionEvent,
    ProjectionError, ProjectionStore, RecoveryOrigin, RegisteredScale, SegmentCheckpoint,
    SegmentsEngine, TariffTextRow, checked_aggregate_i128, rescale_exact,
};

fn digest_of(tag: &[u8]) -> [u8; 32] {
    let mut h = Hasher::new();
    h.update(tag);
    *h.finalize().as_bytes()
}

fn sample_batches() -> (Vec<ProjectionBatch>, ProjectionCut) {
    // Representative 2020-2025 Form 2/2-A/3-Q and 6/6-Q facts spanning extreme negatives,
    // negative amounts, zero, normal dollars, and values far past i64::MAX / i64::MIN!
    let beyond_i64_pos: i128 = i128::from(i64::MAX) * 1000 + 7;
    let beyond_i64_neg: i128 = i128::from(i64::MIN) * 1000 - 9;

    let facts_b1 = vec![
        FilingFactRow {
            fact_id: "fact-neg-huge".into(),
            context: "CELL-FIL".into(),
            seq: 1,
            company_id: "FERC-001".into(),
            form_kind: "FORM-2".into(),
            report_year: 2020,
            schedule: "S110".into(),
            line_code: "L01".into(),
            account: "101".into(),
            amount_mantissa: beyond_i64_neg,
            amount_scale: 6,
            amount_unit: "USD".into(),
            source_cas_digest: digest_of(b"cas:f1"),
            effective_utc_ns: 1_577_836_800_000_000_000,
            decision_utc_ns: 1_585_699_200_000_000_000,
        },
        FilingFactRow {
            fact_id: "fact-neg-100".into(),
            context: "CELL-FIL".into(),
            seq: 1,
            company_id: "FERC-001".into(),
            form_kind: "FORM-2A".into(),
            report_year: 2021,
            schedule: "S110".into(),
            line_code: "L02".into(),
            account: "108".into(),
            amount_mantissa: -10_000, // -$100.00 at scale 2 -> exact at scale 6
            amount_scale: 2,
            amount_unit: "USD".into(),
            source_cas_digest: digest_of(b"cas:f2"),
            effective_utc_ns: 1_609_459_200_000_000_000,
            decision_utc_ns: 1_617_235_200_000_000_000,
        },
        FilingFactRow {
            fact_id: "fact-zero".into(),
            context: "CELL-FIL".into(),
            seq: 1,
            company_id: "FERC-002".into(),
            form_kind: "FORM-3Q".into(),
            report_year: 2022,
            schedule: "S114".into(),
            line_code: "L05".into(),
            account: "403".into(),
            amount_mantissa: 0,
            amount_scale: 0,
            amount_unit: "USD".into(),
            source_cas_digest: digest_of(b"cas:f3"),
            effective_utc_ns: 1_640_995_200_000_000_000,
            decision_utc_ns: 1_648_771_200_000_000_000,
        },
    ];

    let facts_b2 = vec![
        FilingFactRow {
            fact_id: "fact-pos-100".into(),
            context: "CELL-FIL".into(),
            seq: 2,
            company_id: "FERC-002".into(),
            form_kind: "FORM-6".into(),
            report_year: 2024,
            schedule: "P700".into(),
            line_code: "L09".into(),
            account: "300".into(),
            amount_mantissa: 100_000_000, // +$100.000000
            amount_scale: 6,
            amount_unit: "USD".into(),
            source_cas_digest: digest_of(b"cas:f4"),
            effective_utc_ns: 1_704_067_200_000_000_000,
            decision_utc_ns: 1_711_929_600_000_000_000,
        },
        FilingFactRow {
            fact_id: "fact-pos-huge".into(),
            context: "CELL-FIL".into(),
            seq: 2,
            company_id: "FERC-003".into(),
            form_kind: "FORM-6Q".into(),
            report_year: 2025,
            schedule: "P700".into(),
            line_code: "L12".into(),
            account: "301".into(),
            amount_mantissa: beyond_i64_pos,
            amount_scale: 6,
            amount_unit: "USD".into(),
            source_cas_digest: digest_of(b"cas:f5"),
            effective_utc_ns: 1_735_689_600_000_000_000,
            decision_utc_ns: 1_743_465_600_000_000_000,
        },
    ];

    let tariff_b1 = TariffTextRow {
        tariff_id: "trf-001".into(),
        context: "CELL-REG".into(),
        seq: 1,
        pipeline_id: "PIPE-ALPHA".into(),
        section_id: "GT&C §12.4".into(),
        title: "Indexing Ceiling Rate Adjustment".into(),
        body: "FERC 18 CFR 342.3 oil pipeline annual ceiling index multiplier effective July 1."
            .into(),
        effective_utc_ns: 1_751_328_000_000_000_000,
        source_cas_digest: digest_of(b"cas:t1"),
    };

    let batches = vec![
        ProjectionBatch {
            context: "CELL-FIL".into(),
            seq: 1,
            batch_digest: digest_of(b"batch:CELL-FIL:1"),
            events: facts_b1
                .into_iter()
                .map(ProjectionEvent::UpsertFilingFact)
                .collect(),
        },
        ProjectionBatch {
            context: "CELL-FIL".into(),
            seq: 2,
            batch_digest: digest_of(b"batch:CELL-FIL:2"),
            events: facts_b2
                .into_iter()
                .map(ProjectionEvent::UpsertFilingFact)
                .collect(),
        },
        ProjectionBatch {
            context: "CELL-REG".into(),
            seq: 1,
            batch_digest: digest_of(b"batch:CELL-REG:1"),
            events: vec![ProjectionEvent::UpsertTariffText(tariff_b1)],
        },
    ];

    let cut = ProjectionCut::from_heads(
        "anc_0000000000000003",
        BTreeMap::from([("CELL-FIL".to_owned(), 2), ("CELL-REG".to_owned(), 1)]),
    );
    (batches, cut)
}

#[test]
fn ordered_decimal_key_preserves_order_across_full_i128_and_i64_boundaries() {
    let values = [
        i128::MIN,
        i128::MIN + 1,
        i128::from(i64::MIN) * 1000,
        i128::from(i64::MIN) - 1,
        i128::from(i64::MIN),
        -1_000_000,
        -1,
        0,
        1,
        1_000_000,
        i128::from(i64::MAX),
        i128::from(i64::MAX) + 1,
        i128::from(i64::MAX) * 1000,
        i128::MAX - 1,
        i128::MAX,
    ];
    for pair in values.windows(2) {
        let k0 = OrderedDecimalKey::from_i128(pair[0]);
        let k1 = OrderedDecimalKey::from_i128(pair[1]);
        assert!(
            k0.as_bytes() < k1.as_bytes(),
            "byte order failed for {} < {}",
            pair[0],
            pair[1]
        );
        assert_eq!(k0.to_i128(), pair[0]);
        assert_eq!(k1.to_i128(), pair[1]);
    }
}

#[test]
fn inexact_scale_is_refused_without_rounding() {
    let scale = RegisteredScale::new("amount", 6).expect("valid scale");
    // Exact conversion: 123_450_000 at scale 8 -> 1_234_500 at scale 6 (trailing zeros only).
    assert_eq!(rescale_exact("amount", 123_450_000, 8, 6), Ok(1_234_500));
    // Non-exact conversion: 123_450_001 at scale 8 cannot fit in scale 6 without rounding!
    let err = scale
        .encode_exact(123_450_001, 8)
        .expect_err("must refuse rounding");
    assert!(matches!(err, KeyError::InexactScale { .. }));

    // Checked i128 aggregation rejects overflow instead of wrapping.
    let overflow = checked_aggregate_i128(&[i128::MAX, 1], 6);
    assert!(matches!(
        overflow,
        Err(KeyError::ArithmeticOverflow { operation: "sum" })
    ));
}

#[test]
fn segments_backend_rebuild_ordering_freshness_and_snapshot() {
    let scale = RegisteredScale::new("amount", DEFAULT_AMOUNT_SCALE).expect("scale");
    let (batches, cut) = sample_batches();

    let mut store_a = ProjectionStore::open_segments(scale.clone());
    let rec_a = store_a
        .rebuild_from_log(&batches, cut.clone())
        .expect("rebuild a");

    let mut store_b = ProjectionStore::open_segments(scale);
    let rec_b = store_b
        .rebuild_from_log(&batches, cut.clone())
        .expect("rebuild b");

    assert_eq!(rec_a.projection_digest, rec_b.projection_digest);
    assert_eq!(rec_a.backend, ProjectionBackendKind::SegmentsOnly);

    // Ordering across negative-beyond-i64 -> -100 -> 0 -> +100 -> positive-beyond-i64.
    let all = store_a
        .query_filing_facts(&FilingQuery::default())
        .expect("query all");
    assert_eq!(all.anchor, cut);
    assert_eq!(all.evidence_class, OutputClass::Exact);
    let ids: Vec<&str> = all.value.iter().map(|r| r.fact_id.as_str()).collect();
    assert_eq!(
        ids,
        vec![
            "fact-neg-huge",
            "fact-neg-100",
            "fact-zero",
            "fact-pos-100",
            "fact-pos-huge"
        ]
    );

    // Range query spanning negative and positive across 0.
    let mid = store_a
        .query_filing_facts(&FilingQuery {
            min_amount: Some((-100, 0)),
            max_amount: Some((100, 0)),
            ..FilingQuery::default()
        })
        .expect("mid range");
    let mid_ids: Vec<&str> = mid.value.iter().map(|r| r.fact_id.as_str()).collect();
    assert_eq!(mid_ids, vec!["fact-neg-100", "fact-zero", "fact-pos-100"]);

    // Checked i128 aggregation across full dataset: (-100) + 0 + (+100) + beyond_pos + beyond_neg.
    // Note: i64::MAX*1000+7 + i64::MIN*1000-9 = -1000 - 2 = -1002!
    let agg = store_a
        .aggregate_filing_amounts(&FilingQuery::default())
        .expect("aggregate");
    assert_eq!(agg.value.count, 5);
    assert_eq!(agg.value.sum_mantissa, -1002);

    // Freshness refusal 540 (exit 4) when caller demands an anchor ahead of projection HWM.
    let future_cut = ProjectionCut::from_heads(
        "anc_0000000000000099",
        BTreeMap::from([("CELL-FIL".to_owned(), 5), ("CELL-REG".to_owned(), 1)]),
    );
    let behind_err = store_a
        .query_filing_facts(&FilingQuery {
            required_cut: Some(future_cut.clone()),
            allow_older_cut: false,
            ..FilingQuery::default()
        })
        .expect_err("must refuse 540");
    assert_eq!(behind_err.refusal_code(), Some("FPLINE-REF-540"));
    assert_eq!(behind_err.exit_code(), 4);

    // Explicitly allowing an older ready whole cut succeeds and names the served anchor!
    let older_ok = store_a
        .query_filing_facts(&FilingQuery {
            required_cut: Some(future_cut),
            allow_older_cut: true,
            ..FilingQuery::default()
        })
        .expect("allow_older_cut serves ready cut");
    assert_eq!(older_ok.anchor, cut);

    // Rebuilding state refuses 541 (exit 4).
    store_a.begin_rebuild("manual rebuild");
    let reb_err = store_a
        .search_tariffs("ceiling", None, false)
        .expect_err("must refuse 541");
    assert_eq!(reb_err.refusal_code(), Some("FPLINE-REF-541"));
    assert_eq!(reb_err.exit_code(), 4);

    // Recover same digest and anchor after rebuild.
    let rec_after = store_a
        .rebuild_from_log(&batches, cut)
        .expect("recover after rebuild");
    assert_eq!(rec_after.projection_digest, rec_a.projection_digest);

    // Tariff search works post-recovery.
    let tariffs = store_a
        .search_tariffs("ceiling 342", None, false)
        .expect("tariff search");
    assert_eq!(tariffs.value.len(), 1);
    assert_eq!(tariffs.value[0].tariff_id, "trf-001");
}

#[cfg(feature = "fsqlite")]
#[test]
fn fsqlite_matches_segments_byte_for_byte_and_recovers_from_drift() {
    let scale = RegisteredScale::new("amount", DEFAULT_AMOUNT_SCALE).expect("scale");
    let (batches, cut) = sample_batches();

    // Two independent deterministic fsqlite rebuilds via ConnectionEnv::new_with_root_cx.
    let mut fsql_a =
        ProjectionStore::open_fsqlite_deterministic(scale.clone(), 42, 7, 1).expect("fsql a");
    let rec_a = fsql_a
        .rebuild_from_log(&batches, cut.clone())
        .expect("rebuild fsql a");

    let mut fsql_b =
        ProjectionStore::open_fsqlite_deterministic(scale.clone(), 42, 7, 1).expect("fsql b");
    let rec_b = fsql_b
        .rebuild_from_log(&batches, cut.clone())
        .expect("rebuild fsql b");

    // Independent KILL-FSQL segments rebuild.
    let mut seg = ProjectionStore::open_segments(scale);
    let rec_seg = seg
        .rebuild_from_log(&batches, cut.clone())
        .expect("rebuild seg");

    // INT-FSQL-01 + KILL-FSQL parity: identical digests across all three!
    assert_eq!(rec_a.projection_digest, rec_b.projection_digest);
    assert_eq!(rec_a.projection_digest, rec_seg.projection_digest);
    assert_eq!(rec_a.backend, ProjectionBackendKind::Fsqlite);

    // Verify exact ordering, range query, aggregate, and tariff search match segments-only!
    let q_all = FilingQuery::default();
    let fsql_all = fsql_a.query_filing_facts(&q_all).expect("fsql all");
    let seg_all = seg.query_filing_facts(&q_all).expect("seg all");
    assert_eq!(fsql_all.value, seg_all.value);
    assert_eq!(fsql_all.anchor, cut);

    let q_mid = FilingQuery {
        min_amount: Some((-100, 0)),
        max_amount: Some((100, 0)),
        ..FilingQuery::default()
    };
    assert_eq!(
        fsql_a.query_filing_facts(&q_mid).expect("fsql mid").value,
        seg.query_filing_facts(&q_mid).expect("seg mid").value
    );
    assert_eq!(
        fsql_a
            .aggregate_filing_amounts(&q_all)
            .expect("fsql agg")
            .value,
        seg.aggregate_filing_amounts(&q_all).expect("seg agg").value
    );
    assert_eq!(
        fsql_a
            .search_tariffs("ceiling multiplier", None, false)
            .expect("fsql tariff")
            .value,
        seg.search_tariffs("ceiling multiplier", None, false)
            .expect("seg tariff")
            .value
    );

    // Inject drift into fsqlite -> doctor_verify_digest detects drift and puts store into 541 rebuilding!
    fsql_a
        .inject_test_drift_corrupt_account("fact-pos-100", "999-CORRUPT")
        .expect("inject drift");
    let drift_err = fsql_a
        .doctor_verify_digest(rec_a.projection_digest)
        .expect_err("must detect drift");
    assert!(matches!(drift_err, fpline_projection::ProjectionError::DriftDetected { .. }));
    assert!(fsql_a.is_rebuilding());

    let blocked = fsql_a
        .query_filing_facts(&q_all)
        .expect_err("must refuse 541 during drift rebuild");
    assert_eq!(blocked.refusal_code(), Some("FPLINE-REF-541"));
    assert_eq!(blocked.exit_code(), 4);

    // Rebuild discards drifted projection and restores the exact original anchor & digest.
    let recovered = fsql_a
        .rebuild_from_log(&batches, cut.clone())
        .expect("rebuild after drift");
    assert_eq!(recovered.projection_digest, rec_a.projection_digest);
    assert_eq!(recovered.anchor, cut);
    assert!(!fsql_a.is_rebuilding());
    assert_eq!(
        fsql_a
            .doctor_verify_digest(rec_a.projection_digest)
            .expect("clean post-rebuild"),
        rec_a.projection_digest
    );
}

#[test]
fn mixed_unit_aggregation_refuses_101_across_backends() {
    let scale = RegisteredScale::new("amount", DEFAULT_AMOUNT_SCALE).expect("scale");
    let mixed_batch = vec![ProjectionBatch {
        context: "CELL-FIL".into(),
        seq: 1,
        batch_digest: digest_of(b"batch:mixed-units"),
        events: vec![
            ProjectionEvent::UpsertFilingFact(FilingFactRow {
                fact_id: "fact-usd".into(),
                context: "CELL-FIL".into(),
                seq: 1,
                company_id: "FERC-MIX".into(),
                form_kind: "FORM-6".into(),
                report_year: 2025,
                schedule: "P700".into(),
                line_code: "L09".into(),
                account: "300".into(),
                amount_mantissa: 100_000_000,
                amount_scale: 6,
                amount_unit: "USD".into(),
                source_cas_digest: digest_of(b"cas:usd"),
                effective_utc_ns: 1_735_689_600_000_000_000,
                decision_utc_ns: 1_743_465_600_000_000_000,
            }),
            ProjectionEvent::UpsertFilingFact(FilingFactRow {
                fact_id: "fact-bbl".into(),
                context: "CELL-FIL".into(),
                seq: 1,
                company_id: "FERC-MIX".into(),
                form_kind: "FORM-6".into(),
                report_year: 2025,
                schedule: "P700".into(),
                line_code: "L10".into(),
                account: "300".into(),
                amount_mantissa: 250_000_000,
                amount_scale: 6,
                amount_unit: "BBL".into(),
                source_cas_digest: digest_of(b"cas:bbl"),
                effective_utc_ns: 1_735_689_600_000_000_000,
                decision_utc_ns: 1_743_465_600_000_000_000,
            }),
        ],
    }];
    let cut = ProjectionCut::from_heads(
        "anc_0000000000000010",
        BTreeMap::from([("CELL-FIL".to_owned(), 1)]),
    );

    let mut seg = ProjectionStore::open_segments(scale.clone());
    seg.rebuild_from_log(&mixed_batch, cut.clone())
        .expect("rebuild seg mixed");
    let err_seg = seg
        .aggregate_filing_amounts(&FilingQuery::default())
        .expect_err("segments backend must refuse mixed USD + BBL sum");
    assert_eq!(err_seg.refusal_code(), Some("FPLINE-REF-101"));
    assert_eq!(err_seg.exit_code(), 3);
    assert!(matches!(
        err_seg,
        fpline_projection::ProjectionError::MixedUnits { .. }
    ));

    #[cfg(feature = "fsqlite")]
    {
        let mut fsql =
            ProjectionStore::open_fsqlite_deterministic(scale, 7, 1, 1).expect("open fsql");
        fsql.rebuild_from_log(&mixed_batch, cut)
            .expect("rebuild fsql mixed");
        let err_fsql = fsql
            .aggregate_filing_amounts(&FilingQuery::default())
            .expect_err("fsqlite backend must refuse mixed USD + BBL sum");
        assert_eq!(err_fsql.refusal_code(), Some("FPLINE-REF-101"));
        assert_eq!(err_fsql.exit_code(), 3);
        assert!(matches!(
            err_fsql,
            fpline_projection::ProjectionError::MixedUnits { .. }
        ));
    }
}

fn segment_store() -> ProjectionStore {
    ProjectionStore::open_segments(RegisteredScale::new("amount", DEFAULT_AMOUNT_SCALE).unwrap())
}

fn cut_at(filing_head: u64, tariff_head: u64) -> ProjectionCut {
    ProjectionCut::from_heads(
        format!("anc_{filing_head}_{tariff_head}"),
        BTreeMap::from([("CELL-FIL".into(), filing_head), ("CELL-REG".into(), tariff_head)]),
    )
}

#[test]
fn persisted_checkpoint_restores_both_indexes_and_replays_only_suffix() {
    let (mut batches, _) = sample_batches();
    batches.swap(1, 2);
    let mut correction = batches[1].clone();
    correction.seq = 2;
    correction.batch_digest = digest_of(b"tariff correction");
    let ProjectionEvent::UpsertTariffText(row) = &mut correction.events[0] else {
        panic!("fixture needs a tariff")
    };
    row.seq = 2;
    row.title = "Negotiated rate".into();
    row.body = "winter service agreement".into();
    batches.push(correction);
    let ProjectionEvent::UpsertFilingFact(mut revised) = batches[0].events[1].clone() else {
        panic!("fixture needs a filing")
    };
    revised.seq = 2;
    revised.amount_mantissa = 123_456;
    batches[2].events.push(ProjectionEvent::UpsertFilingFact(revised));

    let base = cut_at(1, 1);
    let target = cut_at(2, 2);
    let mut writer = segment_store();
    let root = writer.rebuild_from_log(&batches[..2], base.clone()).unwrap().projection_digest;
    let dir = std::env::temp_dir().join(format!("fpline-snapshot-restart-{}-{}",
        std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir(&dir).unwrap();
    assert_eq!(writer.persist_segments_snapshot(&dir).unwrap(), root);
    let stored = OsDurableFs::new()
        .read_bytes_bounded(&dir.join("projection.seg"), 64 * 1024)
        .unwrap();
    assert_eq!(stored, writer.segments_snapshot_bytes().unwrap());
    std::fs::remove_dir_all(dir).unwrap();

    let mut fresh = segment_store();
    let checkpoint = |suffix| SegmentCheckpoint {
        bytes: &stored, cut: &base, projection_digest: root, suffix,
    };
    let no_genesis = || -> Result<Vec<ProjectionBatch>, ProjectionError> {
        panic!("a valid snapshot must not read the prefix")
    };
    let receipt = fresh.recover_segments(Some(checkpoint(&[])), base.clone(), root, no_genesis).unwrap();
    assert_eq!(receipt.origin, RecoveryOrigin::Snapshot);
    assert_eq!(receipt.rebuild.batches_replayed, 0);
    assert_eq!(fresh.search_tariffs("CEILING 342", None, false).unwrap().value.len(), 1);
    assert_eq!(fresh.segments_snapshot_bytes().unwrap(), stored);

    let mut oracle = segment_store();
    let expected = oracle.rebuild_from_log(&batches, target.clone()).unwrap().projection_digest;
    let receipt = fresh.recover_segments(Some(checkpoint(&batches[2..])), target.clone(), expected, no_genesis).unwrap();
    assert_eq!(receipt.origin, RecoveryOrigin::Snapshot);
    assert_eq!(receipt.rebuild.anchor, target);
    assert_eq!(receipt.rebuild.batches_replayed, 2);
    let query = FilingQuery::default();
    assert_eq!(fresh.query_filing_facts(&query).unwrap(), oracle.query_filing_facts(&query).unwrap());
    assert_eq!(fresh.aggregate_filing_amounts(&query).unwrap(), oracle.aggregate_filing_amounts(&query).unwrap());
    assert!(fresh.search_tariffs("ceiling", None, false).unwrap().value.is_empty());
    assert_eq!(fresh.search_tariffs("winter negotiated", None, false).unwrap().value.len(), 1);
    assert_eq!(fresh.segments_snapshot_bytes().unwrap(), oracle.segments_snapshot_bytes().unwrap());
}

fn reseal_frame(frame: &mut [u8]) {
    let crc_at = frame.len() - 36;
    let hash_at = frame.len() - 32;
    let crc = fpline_runtime::storage::crc32c_portable(&frame[..crc_at]);
    frame[crc_at..hash_at].copy_from_slice(&crc.to_le_bytes());
    let hash = digest_of(&frame[..hash_at]);
    frame[hash_at..].copy_from_slice(&hash);
}

#[test]
fn decoder_rejects_truncation_forged_counts_and_correctly_checksummed_state_drift() {
    let (batches, cut) = sample_batches();
    let mut writer = segment_store();
    let root = writer.rebuild_from_log(&batches, cut.clone()).unwrap().projection_digest;
    let bytes = writer.segments_snapshot_bytes().unwrap();
    // Independently encoded original v1 layout, including the signed decimal keys and Unicode section.
    assert_eq!(fpline_core::Digest::from_bytes(root).to_hex(), "de3ff48ef9f28c43281426e348e2e6452b46b9d9f6b26b48e1fd81ba84fbb124");
    assert_eq!(fpline_core::hash::hash(&bytes).to_hex(), "5aaec43b644dd57e23ad4eb8520e8eac8906763f69ce29ba11bd4b665aa64899");
    let scale = RegisteredScale::new("amount", DEFAULT_AMOUNT_SCALE).unwrap();
    let decode = |input: &[u8]| SegmentsEngine::from_snapshot(scale.clone(), input, &cut, root);
    for end in 0..bytes.len() {
        assert!(decode(&bytes[..end]).is_err(), "accepted prefix of {end} bytes");
    }
    let mut trailing = bytes.clone();
    trailing.push(0);
    assert!(decode(&trailing).is_err());
    let mut forged = bytes.clone();
    forged[8..16].copy_from_slice(&u64::MAX.to_le_bytes());
    assert!(decode(&forged).is_err());
    let mut bad_count = bytes.clone();
    let count_at = 16 + 32 + 4 + cut.anchor_id.len() + 32;
    bad_count[count_at..count_at + 4].copy_from_slice(&u32::MAX.to_le_bytes());
    reseal_frame(&mut bad_count);
    assert!(decode(&bad_count).is_err());
    let mut duplicate_head = bytes.clone();
    let first_context = count_at + 8;
    let second_context = first_context + "CELL-FIL".len() + 8 + 32 + 4;
    duplicate_head[second_context..second_context + 8].copy_from_slice(b"CELL-FIL");
    reseal_frame(&mut duplicate_head);
    assert!(decode(&duplicate_head).is_err());
    let mut invalid_text = bytes.clone();
    invalid_text[first_context] = 0xff;
    reseal_frame(&mut invalid_text);
    assert!(decode(&invalid_text).is_err());
    let mut wrong_key = bytes.clone();
    let id_pos = bytes.windows(b"fact-neg-huge".len()).position(|w| w == b"fact-neg-huge").unwrap();
    wrong_key[id_pos - 4 - 16] ^= 1;
    reseal_frame(&mut wrong_key);
    assert!(decode(&wrong_key).is_err());
    let mut wrong_data = bytes.clone();
    let p = bytes.windows(b"PIPE-ALPHA".len()).position(|w| w == b"PIPE-ALPHA").unwrap();
    wrong_data[p] = b'X';
    reseal_frame(&mut wrong_data);
    assert!(matches!(decode(&wrong_data), Err(ProjectionError::DriftDetected { .. })));
    assert!(SegmentsEngine::from_snapshot(scale.clone(), &bytes, &cut_at(1, 1), root).is_err());
    assert!(SegmentsEngine::from_snapshot(RegisteredScale::new("other-column", 6).unwrap(), &bytes, &cut, root).is_err());
}

#[test]
fn unusable_checkpoint_falls_back_and_bad_genesis_keeps_every_read_gated() {
    let (batches, target) = sample_batches();
    let base = cut_at(1, 0);
    let mut store = segment_store();
    let root = store.rebuild_from_log(&batches[..1], base.clone()).unwrap().projection_digest;
    let bytes = store.segments_snapshot_bytes().unwrap();
    let expected = store.rebuild_from_log(&batches, target.clone()).unwrap().projection_digest;
    let mut drifted = batches.clone();
    drifted[2].batch_digest = digest_of(b"other log branch");
    // A replay can reach the right sequence at a different state root; it still must discard.
    for (frame, suffix) in [
        (&bytes[..], &drifted[1..]),
        (&bytes[..bytes.len() - 1], &batches[1..]),
        (&bytes[..], &batches[2..]),
    ] {
        let candidate = SegmentCheckpoint { bytes: frame, cut: &base, projection_digest: root, suffix };
        let rec = store.recover_segments(Some(candidate), target.clone(), expected, || Ok(&batches)).unwrap();
        assert!(matches!(rec.origin, RecoveryOrigin::GenesisAfterDiscard(_)));
        assert_eq!(rec.rebuild.batches_replayed, batches.len() as u64);
        assert_eq!(rec.rebuild.projection_digest, expected);
    }
    let error = store.recover_segments(None, target.clone(), expected, || Ok(&drifted)).unwrap_err();
    assert!(matches!(error, ProjectionError::DriftDetected { .. }));
    assert_eq!(store.query_filing_facts(&FilingQuery::default()).unwrap_err().refusal_code(), Some("FPLINE-REF-541"));
    assert!(store.segments_snapshot_bytes().is_err());
    let rec = store.recover_segments(None, target, expected, || Ok(&batches)).unwrap();
    assert_eq!(rec.origin, RecoveryOrigin::Genesis);
    assert!(!store.is_rebuilding());
}

#[test]
fn unsealed_or_rebuilding_projection_cannot_publish_a_checkpoint() {
    let (batches, _) = sample_batches();
    let mut store = segment_store();
    store.apply_batch(&batches[0]).unwrap();
    assert!(store.segments_snapshot_bytes().is_err());
    store.seal_cut(cut_at(1, 0)).unwrap();
    assert!(store.segments_snapshot_bytes().is_ok());
    store.begin_rebuild("drift");
    assert_eq!(store.segments_snapshot_bytes().unwrap_err().refusal_code(), Some("FPLINE-REF-541"));
}
