//! BD-110 `fpline-projection` unit, property, and negative tests for `CELL-MEAS` and `CELL-EP`:
//! - `exactqty_blob_key_orders_i128_range`
//! - rebuild digest purity across two rebuilds & `fsqlite` / `KILL-FSQL` `SegmentsEngine` parity
//! - `540 ProjectionBehind` and `541 ProjectionRebuilding` negative gates on both contexts
#![forbid(unsafe_code)]

use fpline_core::hash::hash;
use fpline_projection::{
    DEFAULT_AMOUNT_SCALE, EpisodeLeaderboardQuery, EpisodeLeaderboardRow, MeasVintageQuery,
    MeasVintageRow, PeriodCloseRow, ProjectionBatch, ProjectionCut, ProjectionError,
    ProjectionEvent, ProjectionStore, RegisteredScale,
};
use std::collections::BTreeMap;

fn make_meas_row(
    claim_id: &str,
    seq: u64,
    point: &str,
    day: &str,
    vintage: u32,
    mantissa: i128,
    scale: u8,
) -> MeasVintageRow {
    MeasVintageRow {
        claim_id: claim_id.into(),
        context: "CELL-MEAS".into(),
        seq,
        point_id: point.into(),
        gas_day: day.into(),
        vintage,
        superseded_by: None,
        qty_mantissa: mantissa,
        qty_scale: scale,
        qty_unit: "Dth".into(),
        qty_basis: "dry_60F_14.73psia".into(),
        source_cas_digest: *hash(format!("cas:{claim_id}").as_bytes()).as_bytes(),
        record_digest: *hash(format!("rec:{claim_id}").as_bytes()).as_bytes(),
    }
}

fn make_ep_row(ep_id: &str, seq: u64, score: i128, scale: u8) -> EpisodeLeaderboardRow {
    EpisodeLeaderboardRow {
        episode_id: ep_id.into(),
        context: "CELL-EP".into(),
        seq,
        campaign_id: "cmp_0000000000000001".into(),
        episode_bundle_root: *hash(format!("root:{ep_id}").as_bytes()).as_bytes(),
        campaign_manifest_digest: *hash(b"manifest_v0").as_bytes(),
        scorer_receipt_id: format!("rcpt_{ep_id}"),
        scorer_receipt_digest: *hash(format!("rcpt:{ep_id}").as_bytes()).as_bytes(),
        seed_commitment: *hash(format!("seed:{ep_id}").as_bytes()).as_bytes(),
        score_mantissa: score,
        score_scale: scale,
        score_unit: "score_pts".into(),
        aborted_reason: None,
    }
}

fn make_extreme_i128_batches() -> (Vec<ProjectionBatch>, ProjectionCut, Vec<i128>) {
    // Values spanning far below i64::MIN, across 0, and far above i64::MAX at scale 6.
    // Chosen so every value fits i128 at scale 6 and their sum also fits i128 cleanly.
    let extreme_neg: i128 = -10_000_000_000_000_000_000_000_000i128; // -1e25 (beyond i64::MIN!)
    let below_i64_min: i128 = (i64::MIN as i128) - 10_000_000;
    let small_neg: i128 = -1;
    let zero: i128 = 0;
    let small_pos: i128 = 1;
    let above_i64_max: i128 = (i64::MAX as i128) + 10_000_000;
    let extreme_pos: i128 = 10_000_000_000_000_000_000_000_000i128; // +1e25 (beyond i64::MAX!)

    // Deliberately insert in scrambled order!
    let scrambled = [
        ("c_pos_ext", extreme_pos),
        ("c_neg_ext", extreme_neg),
        ("c_zero", zero),
        ("c_above_i64", above_i64_max),
        ("c_below_i64", below_i64_min),
        ("c_small_pos", small_pos),
        ("c_small_neg", small_neg),
    ];

    let mut meas_events = Vec::new();
    let mut ep_events = Vec::new();
    for (idx, (tag, val)) in scrambled.iter().enumerate() {
        meas_events.push(ProjectionEvent::UpsertMeasVintage(make_meas_row(
            &format!("clm_m_{tag}"),
            1,
            &format!("pt_{idx:02}"),
            "2026-01-15",
            0,
            *val,
            DEFAULT_AMOUNT_SCALE,
        )));
        ep_events.push(ProjectionEvent::UpsertEpisodeRoot(make_ep_row(
            &format!("ep_{tag}"),
            1,
            *val,
            DEFAULT_AMOUNT_SCALE,
        )));
    }

    let batches = vec![
        ProjectionBatch {
            context: "CELL-MEAS".into(),
            seq: 1,
            batch_digest: *hash(b"meas_i128_batch").as_bytes(),
            events: meas_events,
        },
        ProjectionBatch {
            context: "CELL-EP".into(),
            seq: 1,
            batch_digest: *hash(b"ep_i128_batch").as_bytes(),
            events: ep_events,
        },
    ];
    let cut = ProjectionCut::from_heads(
        "anc_0000000000000001",
        BTreeMap::from([("CELL-MEAS".into(), 1), ("CELL-EP".into(), 1)]),
    );
    let expected_sorted = vec![
        extreme_neg,
        below_i64_min,
        small_neg,
        zero,
        small_pos,
        above_i64_max,
        extreme_pos,
    ];
    (batches, cut, expected_sorted)
}

#[test]
fn exactqty_blob_key_orders_i128_range() {
    let scale = RegisteredScale::new("amount", DEFAULT_AMOUNT_SCALE).unwrap();
    let (batches, cut, expected_sorted) = make_extreme_i128_batches();
    let expected_sum: i128 = expected_sorted.iter().copied().sum();

    // 1. KILL-FSQL SegmentsEngine backend
    let mut seg = ProjectionStore::open_segments(scale.clone());
    let seg_receipt = seg.rebuild_from_log(&batches, cut.clone()).unwrap();
    let seg_meas = seg
        .query_meas_vintages(&MeasVintageQuery::default())
        .unwrap();
    let seg_meas_vals: Vec<i128> = seg_meas.value.iter().map(|r| r.qty_mantissa).collect();
    assert_eq!(seg_meas_vals, expected_sorted);
    let seg_meas_agg = seg
        .aggregate_meas_quantities(&MeasVintageQuery::default())
        .unwrap();
    assert_eq!(seg_meas_agg.value.sum_mantissa, expected_sum);

    let seg_eps = seg
        .query_episode_leaderboard(&EpisodeLeaderboardQuery::default())
        .unwrap();
    let seg_ep_vals: Vec<i128> = seg_eps.value.iter().map(|r| r.score_mantissa).collect();
    assert_eq!(seg_ep_vals, expected_sorted);
    let seg_ep_agg = seg
        .aggregate_episode_scores(&EpisodeLeaderboardQuery::default())
        .unwrap();
    assert_eq!(seg_ep_agg.value.sum_mantissa, expected_sum);

    // 2. Pinned fsqlite backend (INT-FSQL-01) — exact SQL ORDER BY qty_key / score_key BLOB!
    #[cfg(feature = "fsqlite")]
    {
        let mut fsql = ProjectionStore::open_fsqlite_deterministic(scale, 42, 1, 1).unwrap();
        let fsql_receipt = fsql.rebuild_from_log(&batches, cut).unwrap();
        assert_eq!(
            fsql_receipt.projection_digest, seg_receipt.projection_digest,
            "fsqlite and KILL-FSQL SegmentsEngine MUST produce byte-identical digests"
        );
        let fsql_meas = fsql
            .query_meas_vintages(&MeasVintageQuery::default())
            .unwrap();
        let fsql_meas_vals: Vec<i128> = fsql_meas.value.iter().map(|r| r.qty_mantissa).collect();
        assert_eq!(fsql_meas_vals, expected_sorted);
        let fsql_meas_agg = fsql
            .aggregate_meas_quantities(&MeasVintageQuery::default())
            .unwrap();
        assert_eq!(fsql_meas_agg.value.sum_mantissa, expected_sum);

        let fsql_eps = fsql
            .query_episode_leaderboard(&EpisodeLeaderboardQuery::default())
            .unwrap();
        let fsql_ep_vals: Vec<i128> = fsql_eps.value.iter().map(|r| r.score_mantissa).collect();
        assert_eq!(fsql_ep_vals, expected_sorted);
        let fsql_ep_agg = fsql
            .aggregate_episode_scores(&EpisodeLeaderboardQuery::default())
            .unwrap();
        assert_eq!(fsql_ep_agg.value.sum_mantissa, expected_sum);
    }
    let _ = seg_receipt;
}

#[test]
fn property_rebuild_digest_is_pure_function_of_log_and_cas_across_two_rebuilds() {
    let scale = RegisteredScale::new("amount", DEFAULT_AMOUNT_SCALE).unwrap();
    let batches = vec![
        ProjectionBatch {
            context: "CELL-MEAS".into(),
            seq: 1,
            batch_digest: *hash(b"m1").as_bytes(),
            events: vec![ProjectionEvent::UpsertMeasVintage(make_meas_row(
                "clm_pt01_v0",
                1,
                "pt_01",
                "2026-01-15",
                0,
                12_500_000,
                2,
            ))],
        },
        ProjectionBatch {
            context: "CELL-MEAS".into(),
            seq: 2,
            batch_digest: *hash(b"m2").as_bytes(),
            events: vec![
                ProjectionEvent::UpsertMeasVintage(make_meas_row(
                    "clm_pt01_v1",
                    2,
                    "pt_01",
                    "2026-01-15",
                    1,
                    12_545_000,
                    2,
                )),
                ProjectionEvent::UpsertPeriodClose(PeriodCloseRow {
                    close_id: "clm_close_202601".into(),
                    context: "CELL-MEAS".into(),
                    seq: 2,
                    period: "2026-01".into(),
                    close_policy_id: "CLOSEPOL-STD-GAS-01".into(),
                    vintage: 1,
                    physical_status: "provisional".into(),
                    evidence_status: "closed".into(),
                    title_status: "closed".into(),
                    tracker_status: "provisional".into(),
                    settlement_status: "provisional".into(),
                    imbalance_mantissa: -1250,
                    imbalance_scale: 2,
                    imbalance_unit: "Dth".into(),
                    source_cas_digest: *hash(b"close_cas").as_bytes(),
                }),
            ],
        },
        ProjectionBatch {
            context: "CELL-EP".into(),
            seq: 1,
            batch_digest: *hash(b"e1").as_bytes(),
            events: vec![ProjectionEvent::UpsertEpisodeRoot(make_ep_row(
                "ep_0000000000000001",
                1,
                987_654_321,
                6,
            ))],
        },
    ];
    let cut = ProjectionCut::from_heads(
        "anc_0000000000000005",
        BTreeMap::from([("CELL-MEAS".into(), 2), ("CELL-EP".into(), 1)]),
    );

    // Two independent rebuilds from log + CAS MUST produce identical digests!
    let mut s1 = ProjectionStore::open_segments(scale.clone());
    let r1 = s1.rebuild_from_log(&batches, cut.clone()).unwrap();
    let r2 = s1.rebuild_from_log(&batches, cut.clone()).unwrap();
    assert_eq!(r1.projection_digest, r2.projection_digest);

    // Active query returns ONLY v1; include_superseded returns v0 (marked superseded_by=Some(1)) AND v1!
    let active = s1
        .query_meas_vintages(&MeasVintageQuery::default())
        .unwrap();
    assert_eq!(active.value.len(), 1);
    assert_eq!(active.value[0].vintage, 1);
    let all = s1
        .query_meas_vintages(&MeasVintageQuery {
            include_superseded: true,
            ..MeasVintageQuery::default()
        })
        .unwrap();
    assert_eq!(all.value.len(), 2);
    let v0 = all.value.iter().find(|r| r.vintage == 0).unwrap();
    assert_eq!(v0.qty_mantissa, 12_500_000);
    assert_eq!(v0.superseded_by, Some(1));

    // Warm snapshot v2 round-trip preserves M1 tables and canonical digest identically!
    let snap_bytes = s1.export_verified_snapshot().unwrap();
    let expected_hwms = s1.hwm_digests();
    let mut s2 = ProjectionStore::open_segments(scale.clone());
    assert!(s2.load_verified_snapshot(&snap_bytes, &expected_hwms).unwrap());
    assert_eq!(s2.canonical_digest().unwrap(), r1.projection_digest);

    // The superseded measurement at seq 1 is valid at head 2. No M1
    // family may contribute rows from a future batch, even if re-encoded.
    for family in ["measurement", "close", "episode"] {
        let mut rows = fpline_projection::snapshot::decode_verified_snapshot(
            &snap_bytes, &scale, &expected_hwms,
        ).unwrap();
        match family {
            "measurement" => rows.meas_vintages[0].1.seq = 3,
            "close" => rows.period_closes[0].seq = 3,
            "episode" => rows.episodes[0].1.seq = 2,
            _ => unreachable!(),
        }
        let (invalid, _) = fpline_projection::snapshot::encode_verified_snapshot_full(
            &scale, &cut, &expected_hwms, &[], &[],
            &rows.meas_vintages.iter().map(|(k, r)| (*k, r)).collect::<Vec<_>>(),
            &rows.period_closes.iter().collect::<Vec<_>>(),
            &rows.episodes.iter().map(|(k, r)| (*k, r)).collect::<Vec<_>>(),
        );
        assert!(matches!(
            s2.try_warm_load_for_cut(&invalid, &expected_hwms, cut.clone()).unwrap(),
            Err(fpline_projection::SnapshotRejectReason::CutMismatch(_))
        ), "{family}");
        assert_eq!(s2.export_verified_snapshot().unwrap(), snap_bytes);
    }

    #[cfg(feature = "fsqlite")]
    {
        let mut f1 = ProjectionStore::open_fsqlite_deterministic(scale.clone(), 7, 1, 1).unwrap();
        let fr1 = f1.rebuild_from_log(&batches, cut.clone()).unwrap();
        let fr2 = f1.rebuild_from_log(&batches, cut).unwrap();
        assert_eq!(fr1.projection_digest, fr2.projection_digest);
        assert_eq!(fr1.projection_digest, r1.projection_digest);
        let mut f2 = ProjectionStore::open_fsqlite_deterministic(scale, 8, 1, 1).unwrap();
        assert!(f2.load_verified_snapshot(&snap_bytes, &expected_hwms).unwrap());
        assert_eq!(f2.canonical_digest().unwrap(), fr1.projection_digest);
    }
}

#[test]
fn negative_projection_behind_540_and_rebuilding_541_on_meas_and_ep() {
    let scale = RegisteredScale::new("amount", DEFAULT_AMOUNT_SCALE).unwrap();
    let mut store = ProjectionStore::open_profile_default(scale, 1).unwrap();
    let batches = vec![
        ProjectionBatch {
            context: "CELL-MEAS".into(),
            seq: 1,
            batch_digest: *hash(b"m1").as_bytes(),
            events: vec![ProjectionEvent::UpsertMeasVintage(make_meas_row(
                "clm_1", 1, "pt_01", "2026-01-15", 0, 500_000, 2,
            ))],
        },
        ProjectionBatch {
            context: "CELL-EP".into(),
            seq: 1,
            batch_digest: *hash(b"e1").as_bytes(),
            events: vec![ProjectionEvent::UpsertEpisodeRoot(make_ep_row(
                "ep_0001", 1, 100_000, 6,
            ))],
        },
    ];
    let cut_1 = ProjectionCut::from_heads(
        "anc_0000000000000001",
        BTreeMap::from([("CELL-MEAS".into(), 1), ("CELL-EP".into(), 1)]),
    );
    store.rebuild_from_log(&batches, cut_1).unwrap();

    // Freshness-required read against an ahead cut -> 540 ProjectionBehind (exit 4)!
    let ahead_cut = ProjectionCut::from_heads(
        "anc_0000000000000002",
        BTreeMap::from([("CELL-MEAS".into(), 2), ("CELL-EP".into(), 2)]),
    );
    let err_meas_540 = store
        .query_meas_vintages(&MeasVintageQuery {
            required_cut: Some(ahead_cut.clone()),
            allow_older_cut: false,
            ..MeasVintageQuery::default()
        })
        .unwrap_err();
    assert_eq!(err_meas_540.refusal_code(), Some("FPLINE-REF-540"));
    assert_eq!(err_meas_540.exit_code(), 4);

    let err_ep_540 = store
        .query_episode_leaderboard(&EpisodeLeaderboardQuery {
            required_cut: Some(ahead_cut),
            allow_older_cut: false,
            ..EpisodeLeaderboardQuery::default()
        })
        .unwrap_err();
    assert_eq!(err_ep_540.refusal_code(), Some("FPLINE-REF-540"));
    assert_eq!(err_ep_540.exit_code(), 4);

    // Transition to rebuilding -> freshness-required reads refuse 541 ProjectionRebuilding (exit 4)!
    store.begin_rebuild("doctor digest mismatch on CELL-MEAS/CELL-EP");
    let err_meas_541 = store
        .query_meas_vintages(&MeasVintageQuery::default())
        .unwrap_err();
    assert_eq!(err_meas_541.refusal_code(), Some("FPLINE-REF-541"));
    assert_eq!(err_meas_541.exit_code(), 4);
    assert!(matches!(
        err_meas_541,
        ProjectionError::ProjectionRebuilding { .. }
    ));

    let err_ep_541 = store
        .query_episode_leaderboard(&EpisodeLeaderboardQuery::default())
        .unwrap_err();
    assert_eq!(err_ep_541.refusal_code(), Some("FPLINE-REF-541"));
    assert_eq!(err_ep_541.exit_code(), 4);
}
