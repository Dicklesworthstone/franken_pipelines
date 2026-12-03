//! Contract tests for `fpline-projection` (BD-025, INT-FSQL-01, KILL-FSQL parity).

use std::collections::BTreeMap;

use fpline_core::OutputClass;
use fpline_core::hash::Hasher;
use fpline_projection::{
    DEFAULT_AMOUNT_SCALE, FilingFactRow, FilingQuery, KeyError, OrderedDecimalKey,
    ProjectionBackendKind, ProjectionBatch, ProjectionCut, ProjectionEvent,
    ProjectionStore, RegisteredScale, TariffTextRow, checked_aggregate_i128, rescale_exact,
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
