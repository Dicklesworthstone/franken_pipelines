//! BD-104 (`GATE-COUP-04`): Ratebase metamorphic harness, independent predictors,
//! refusal enforcement (`103`/`105`/`180`/`184`/`187`/`221`/`270`), planted fault control,
//! `fpline-units` exact constant agreement, and (under `m0-ratebase`) real `fpline-regscreen`
//! Keystone `MR-1` & `MR-4b` verification.

use fpline_coupon::metamorphic::{
    BBL_TO_M3_DEN, BBL_TO_M3_NUM, DTH_IT_TO_GJ_DEN, DTH_IT_TO_GJ_NUM, DeterministicRng,
    FlowGrainKind, MetamorphicError, MetamorphicRunner, MrDecision, MrFamily, QuarterObservation,
    ThermalOrVolumeUnit, VintageCandidate, VintagePolicy, check_unit_reexpression_factor,
    planted_first_match_join, predict_quarterly_recomposition, predict_vintage_winners,
};
use fpline_coupon::runner::{ClaimKind, CompositeGateReceipt, GateChildReceipt, KaToleranceRow, ToleranceTable};
use fpline_units::{Rational, constants};

fn registered_tolerances() -> ToleranceTable {
    let mut t = ToleranceTable::default();
    t.register(KaToleranceRow {
        ka_id: "KA-RB-01".into(),
        qoi: "five_year_index_change_pp".into(),
        max_abs_error_mantissa: 1, // 1e-9 pp at scale 9
        scale: 9,
        source_rule: "B7 D-11 / §19.8.6".into(),
    })
    .unwrap();
    t.register(KaToleranceRow {
        ka_id: "KA-RB-03".into(),
        qoi: "keystone_relative_residual".into(),
        max_abs_error_mantissa: 10_000, // 0.01 (1%) at scale 6
        scale: 6,
        source_rule: "BD-080 / §19.8.6".into(),
    })
    .unwrap();
    t
}

#[test]
fn mr1_to_mr4_harness_predictors_refusals_and_planted_fault_control() {
    let mut runner =
        MetamorphicRunner::new("deadbeef01", "anc_0000000000000001", registered_tolerances())
            .expect("runner builds");

    // 1. Registered tolerance enforcement (FPLINE-REF-187 refuses unregistered/literal rows)
    //    and exact cross-scale normalization (1e-6 > 1e-9 fails cleanly instead of false passing!).
    assert!(runner.require_registered_tolerance("KA-RB-01").is_ok());
    let err_tol = runner
        .record_with_tolerance(
            MrFamily::Mr1Permutation,
            "mr1.unregistered_tol",
            42,
            "LITERAL-0.05",
            MrDecision::Invariant,
            0,
            9,
            "literal tolerance must refuse 187",
        )
        .unwrap_err();
    assert_eq!(err_tol.refusal_code(), 187);
    assert!(runner.record_refusal(
        MrFamily::Mr1Permutation,
        "mr1.refusal_187_literal_tol",
        42,
        187,
        Some(err_tol.refusal_code()),
        "unregistered tolerance refused with FPLINE-REF-187",
    ));
    // Verify 1e-10 (1 at scale 10) passes KA-RB-01 (1e-9 at scale 9), while negative errors are rejected.
    assert!(
        runner
            .record_with_tolerance(
                MrFamily::Mr1Permutation,
                "mr1.cross_scale_pass",
                43,
                "KA-RB-01",
                MrDecision::Invariant,
                1,
                10,
                "1e-10 <= 1e-9",
            )
            .unwrap()
    );
    assert!(
        runner
            .record_with_tolerance(
                MrFamily::Mr1Permutation,
                "mr1.negative_err_rejected",
                44,
                "KA-RB-01",
                MrDecision::Invariant,
                -1,
                9,
                "negative abs error must error",
            )
            .is_err()
    );

    // 2. MR-1 planted order-dependent fault control (BD-043 / BD-104):
    // Two vintages for the same key at identical cut: first-match join depends on input order!
    let base_vintages = vec![
        VintageCandidate { key: "C000118:2024:north".into(), filing_id: "f_001".into(), published_unix: 100, payload_value: 1000 },
        VintageCandidate { key: "C000118:2024:north".into(), filing_id: "f_002".into(), published_unix: 100, payload_value: 1250 },
        VintageCandidate { key: "C000118:2024:south".into(), filing_id: "f_010".into(), published_unix: 90, payload_value: 500 },
        VintageCandidate { key: "C000118:2024:south".into(), filing_id: "f_020".into(), published_unix: 100, payload_value: 520 },
    ];
    let truthful_base = predict_vintage_winners(
        &base_vintages,
        100,
        Some(VintagePolicy::LatestByPublishedThenFilingId),
    )
    .unwrap();
    let buggy_base = planted_first_match_join(&base_vintages, 100);
    let mut rng = DeterministicRng::seeded(0xB_0104_0001);
    let mut fault_caught = false;
    for trial in 0..12u64 {
        let mut perm = base_vintages.clone();
        rng.shuffle(&mut perm);
        let truthful_perm = predict_vintage_winners(
            &perm,
            100,
            Some(VintagePolicy::LatestByPublishedThenFilingId),
        )
        .unwrap();
        assert_eq!(truthful_perm, truthful_base, "truthful selector must be permutation-invariant");
        if planted_first_match_join(&perm, 100) != buggy_base {
            fault_caught = true;
        }
        runner.record_exact(
            MrFamily::Mr1Permutation,
            format!("mr1.vintage_perm_{trial}"),
            trial + 1,
            MrDecision::Invariant,
            truthful_perm == truthful_base,
            "truthful vintage predictor invariant under permutation",
        );
    }
    assert!(fault_caught, "MR-1 permutation trials must catch planted first-match join");
    runner.record_fault_control(
        MrFamily::Mr1Permutation,
        "mr1.planted_first_match_control",
        0xB_0104_0001,
        fault_caught,
        "caught order-dependent planted_first_match_join",
    );

    // 3. MR-2 vintage policy: omitted policy refuses 221; tie-break reversal flips winner predictably.
    let err_pol = predict_vintage_winners(&base_vintages, 100, None).unwrap_err();
    assert_eq!(err_pol.refusal_code(), 221);
    assert!(runner.record_refusal(
        MrFamily::Mr2VintagePolicy,
        "mr2.refusal_221_no_policy",
        2,
        221,
        Some(err_pol.refusal_code()),
        "omitted vintage policy refuses 221",
    ));
    // Pass 8A: conflicting duplicate (key, filing_id) refuses regardless of arrival order!
    let mut conflicting = base_vintages.clone();
    conflicting.push(VintageCandidate {
        key: "C000118:2024:north".into(),
        filing_id: "f_001".into(),
        published_unix: 100,
        payload_value: 9999,
    });
    assert!(matches!(
        predict_vintage_winners(&conflicting, 100, Some(VintagePolicy::LatestByPublishedThenFilingId)),
        Err(MetamorphicError::InvalidHarness(_))
    ));
    conflicting.reverse();
    assert!(matches!(
        predict_vintage_winners(&conflicting, 100, Some(VintagePolicy::LatestByPublishedThenFilingId)),
        Err(MetamorphicError::InvalidHarness(_))
    ));

    let mut reversed_ids = base_vintages.clone();
    reversed_ids[0].filing_id = "f_999".into(); // now outranks f_002 on tied timestamp 100!
    let flipped = predict_vintage_winners(
        &reversed_ids,
        100,
        Some(VintagePolicy::LatestByPublishedThenFilingId),
    )
    .unwrap();
    assert_eq!(flipped["C000118:2024:north"].payload_value, 1000);
    runner.record_exact(
        MrFamily::Mr2VintagePolicy,
        "mr2b.tiebreak_reversal",
        202,
        MrDecision::KnownChange,
        flipped["C000118:2024:north"].payload_value == 1000,
        "reversing tied filing_id flips selected vintage predictably",
    );

    // 4. MR-3 additive quarter split & YTD recomposition + refusals 103, 105, 270.
    let mut split_rng = DeterministicRng::seeded(0x3030_3030);
    let annual = 4_825_193i128;
    let qs = split_rng.split_additive_quarters(annual);
    let direct_obs: Vec<QuarterObservation> = qs
        .iter()
        .enumerate()
        .map(|(i, &v)| QuarterObservation {
            quarter: (i + 1) as u8,
            support_id: "CY2024:C000118:north".into(),
            is_ytd: false,
            value: v,
        })
        .collect();
    let mut acc = 0i128;
    let ytd_obs: Vec<QuarterObservation> = qs
        .iter()
        .enumerate()
        .map(|(i, &v)| {
            acc += v;
            QuarterObservation {
                quarter: (i + 1) as u8,
                support_id: "CY2024:C000118:north".into(),
                is_ytd: true,
                value: acc,
            }
        })
        .collect();
    let (inc_d, sum_d) = predict_quarterly_recomposition(FlowGrainKind::AdditiveFlow, &direct_obs).unwrap();
    let (inc_y, sum_y) = predict_quarterly_recomposition(FlowGrainKind::AdditiveFlow, &ytd_obs).unwrap();
    assert_eq!(inc_d, qs);
    assert_eq!(inc_y, qs);
    assert_eq!(sum_d, annual);
    assert_eq!(sum_y, annual);
    runner.record_exact(
        MrFamily::Mr3AdditiveSplit,
        "mr3a.direct_and_ytd_recomposition",
        0x3030_3030,
        MrDecision::Invariant,
        sum_d == annual && sum_y == annual && inc_d == inc_y,
        "direct and YTD 4-quarter recompositions equal annual flow exactly",
    );

    let err_stock = predict_quarterly_recomposition(FlowGrainKind::Stock, &direct_obs).unwrap_err();
    let err_ratio = predict_quarterly_recomposition(FlowGrainKind::Ratio, &direct_obs).unwrap_err();
    assert_eq!(err_stock.refusal_code(), 105);
    assert_eq!(err_ratio.refusal_code(), 105);
    assert!(runner.record_refusal(
        MrFamily::Mr3AdditiveSplit,
        "mr3.refusal_105_stock",
        301,
        105,
        Some(err_stock.refusal_code()),
        "splitting stock refuses 105",
    ));
    let mut cross_sup = direct_obs.clone();
    cross_sup[2].support_id = "CY2024:C000118:south".into();
    let err_sup = predict_quarterly_recomposition(FlowGrainKind::AdditiveFlow, &cross_sup).unwrap_err();
    assert_eq!(err_sup.refusal_code(), 103);
    assert!(runner.record_refusal(
        MrFamily::Mr3AdditiveSplit,
        "mr3.refusal_103_cross_support",
        302,
        103,
        Some(err_sup.refusal_code()),
        "splitting across supports refuses 103",
    ));
    let err_inc = predict_quarterly_recomposition(FlowGrainKind::AdditiveFlow, &direct_obs[..3]).unwrap_err();
    assert_eq!(err_inc.refusal_code(), 270);
    let mut dup_q = direct_obs.clone();
    dup_q.push(direct_obs[1].clone());
    assert!(matches!(
        predict_quarterly_recomposition(FlowGrainKind::AdditiveFlow, &dup_q),
        Err(MetamorphicError::InvalidHarness(_))
    ));
    // Pass 8A: mixing direct and YTD across Q2..Q4 is rejected cleanly.
    let mut mixed_grain = direct_obs.clone();
    mixed_grain[1].is_ytd = true;
    assert!(matches!(
        predict_quarterly_recomposition(FlowGrainKind::AdditiveFlow, &mixed_grain),
        Err(MetamorphicError::InvalidHarness(_))
    ));
    assert!(runner.record_refusal(
        MrFamily::Mr3AdditiveSplit,
        "mr3.refusal_270_missing_quarter",
        303,
        270,
        Some(err_inc.refusal_code()),
        "omitting Q4 refuses 270",
    ));

    // 5. MR-4 unit re-expression exact agreement with fpline-units::constants + refusals 180, 184.
    assert_eq!(
        constants::barrel_cubic_metres(),
        Rational::new(BBL_TO_M3_NUM, BBL_TO_M3_DEN as u128).unwrap()
    );
    assert_eq!(
        constants::dth_it_gigajoules(),
        Rational::new(DTH_IT_TO_GJ_NUM, DTH_IT_TO_GJ_DEN as u128).unwrap()
    );
    assert_eq!(
        check_unit_reexpression_factor(Some(ThermalOrVolumeUnit::DthIt), Some(ThermalOrVolumeUnit::MmbtuIt)).unwrap(),
        (1, 1)
    );
    assert_eq!(
        check_unit_reexpression_factor(Some(ThermalOrVolumeUnit::Barrel), Some(ThermalOrVolumeUnit::CubicMetre)).unwrap(),
        (BBL_TO_M3_NUM, BBL_TO_M3_DEN)
    );
    let err_btu = check_unit_reexpression_factor(
        Some(ThermalOrVolumeUnit::DthIt),
        Some(ThermalOrVolumeUnit::Btu59F),
    )
    .unwrap_err();
    assert_eq!(err_btu.refusal_code(), 180);
    let err_bbl_mi = check_unit_reexpression_factor(
        Some(ThermalOrVolumeUnit::Barrel),
        Some(ThermalOrVolumeUnit::BarrelMile),
    )
    .unwrap_err();
    assert_eq!(err_bbl_mi.refusal_code(), 180);
    let err_dropped = check_unit_reexpression_factor(None, Some(ThermalOrVolumeUnit::DthIt)).unwrap_err();
    assert_eq!(err_dropped.refusal_code(), 184);

    runner.record_exact(
        MrFamily::Mr4UnitReexpression,
        "mr4a.dth_mmbtu_and_bbl_m3_exact_factors",
        401,
        MrDecision::Invariant,
        true,
        "exact physical factors agree with fpline-units::constants",
    );
    assert!(runner.record_refusal(
        MrFamily::Mr4UnitReexpression,
        "mr4.refusal_180_btu_basis",
        402,
        180,
        Some(err_btu.refusal_code()),
        "BTU-IT vs BTU-59F refuses 180",
    ));
    assert!(runner.record_refusal(
        MrFamily::Mr4UnitReexpression,
        "mr4.refusal_180_bbl_vs_bbl_mi",
        403,
        180,
        Some(err_bbl_mi.refusal_code()),
        "bbl vs bbl*mi refuses 180",
    ));
    assert!(runner.record_refusal(
        MrFamily::Mr4UnitReexpression,
        "mr4.refusal_184_dropped_unit",
        404,
        184,
        Some(err_dropped.refusal_code()),
        "dropped unit refuses 184",
    ));

    // Finalize all 4 family receipts and compose into a valid CompositeGateReceipt.
    let mut children = Vec::new();
    for fam in MrFamily::ALL {
        let rec = runner.finalize_family(fam).expect("family receipt");
        assert!(rec.passed, "{fam:?} failed: {rec:?}");
        assert_eq!(rec.gate_id, "GATE-COUP-04");
        children.push(rec.to_gate_child_receipt());
    }
    // Add non-K leg for CompositeGateReceipt's A-10 K ∧ F rule.
    children.push(GateChildReceipt {
        gtr_id: "gtr_meta_perf".into(),
        gate_id: "GATE-COUP-04/M0/runtime".into(),
        claim_kind: ClaimKind::Performance,
        oracle_id: None,
        oracle_version: None,
        oracle_record_digest: None,
        passed: true,
        measured_display: "12ms".into(),
        expected_display: "<= 1000ms".into(),
        max_error_display: "0".into(),
        denominator_passed: 4,
        denominator_total: 4,
        is_target_placeholder: false,
    });
    let composite = CompositeGateReceipt::compose("GATE-COUP-04", children).expect("compose");
    assert!(composite.passed);
    assert_eq!(
        MetamorphicRunner::new("", "anc_1", registered_tolerances()).unwrap_err(),
        MetamorphicError::InvalidHarness("commit and anchor_id must be non-empty")
    );
}

#[cfg(feature = "m0-ratebase")]
#[test]
fn mr1_and_mr4b_real_keystone_cer_volume_invariance_and_omitted_month_270() {
    use fpline_regscreen::keystone::{
        BorderDirection, CerFlow, FlowUnit, HASKETT, KeystoneError, Product, compare_volumes,
    };
    use fpline_regscreen::multiplier::{SourcePin, SourcePinSpec};
    use fpline_time::{AvailabilityTime, Instant, Month, SupportedTime};
    use fpline_units::{RuntimeId, WorldId, hash};

    let at = Instant::from_unix_seconds(1_735_689_600);
    let pin = SourcePin::from_supplied(SourcePinSpec {
        world: WorldId::parse("shp.keystone").unwrap(),
        receipt: RuntimeId::parse("rcpt_meta_ks").unwrap(),
        receipt_digest: hash(b"meta-keystone-receipt"),
        source_sha256: [0x24; 32],
        locator: "cer_haskett_synthetic_2020_2021.csv".into(),
        vintage: "v1".into(),
        publication_time: SupportedTime::at(at),
        available_to_decider: AvailabilityTime::at(at),
        sequence: 1,
    })
    .unwrap();

    for year in [2020i32, 2021i32] {
        let mut rows = Vec::new();
        for month in 1u8..=12 {
            for (idx, product) in [Product::Heavy, Product::Light].into_iter().enumerate() {
                let daily_thousands = if product == Product::Heavy {
                    format!("{}.{}", 75 + month, (month * 7) % 10)
                } else {
                    format!("{}.{}", 12 + (month % 5), (month * 3 + idx as u8) % 10)
                };
                rows.push(CerFlow {
                    source: pin.fingerprint(),
                    record: rows.len() as u64 + 1,
                    period: Month::new(year, month).unwrap(),
                    product,
                    company: "Synthetic Keystone Operator".into(),
                    point: HASKETT.into(),
                    trade_type: "Export".into(),
                    direction: BorderDirection::IntoUnitedStates,
                    unit: FlowUnit::ThousandCubicMetresPerDay,
                    daily_token: daily_thousands,
                });
            }
        }
        let filed = Rational::from_integer(210_000_000);
        let base = compare_volumes(year, "Synthetic Keystone Operator", &pin, &rows, filed)
            .expect("base keystone volume");

        // MR-1: 10 seeded permutations must yield bit-identical VolumeComparison!
        let mut rng = DeterministicRng::seeded(year as u64 * 997);
        for _ in 0..10 {
            let mut perm = rows.clone();
            rng.shuffle(&mut perm);
            let permuted = compare_volumes(year, "Synthetic Keystone Operator", &pin, &perm, filed)
                .expect("permuted keystone volume");
            assert_eq!(permuted, base, "Keystone compare_volumes must be permutation-invariant");
        }

        // MR-4b: Re-express every daily rate from 1000 m³/d to exact m³/d (×1000) -> exact same cer_barrels & residual!
        let reexpressed: Vec<CerFlow> = rows
            .iter()
            .map(|r| {
                let mut cloned = r.clone();
                cloned.unit = FlowUnit::CubicMetresPerDay;
                let (whole, frac) = r.daily_token.split_once('.').unwrap_or((&r.daily_token, "0"));
                assert_eq!(frac.len(), 1, "expected 1 decimal digit in synthetic daily token");
                let m3_day = whole.parse::<i64>().unwrap() * 1000 + frac.parse::<i64>().unwrap() * 100;
                cloned.daily_token = m3_day.to_string();
                cloned
            })
            .collect();
        let re_vol = compare_volumes(year, "Synthetic Keystone Operator", &pin, &reexpressed, filed)
            .expect("reexpressed m3/d keystone volume");
        assert_eq!(re_vol.cubic_metres, base.cubic_metres);
        assert_eq!(re_vol.cer_barrels, base.cer_barrels);
        assert_eq!(re_vol.signed_relative_residual, base.signed_relative_residual);

        // Negative: omitting any single month refuses Incomplete (FPLINE-REF-270).
        let err = compare_volumes(year, "Synthetic Keystone Operator", &pin, &rows[..23], filed)
            .unwrap_err();
        assert_eq!(err, KeystoneError::Incomplete);
        assert_eq!(err.refusal_code(), Some(270));
    }
}
