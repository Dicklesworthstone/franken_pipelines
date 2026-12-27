//! `BD-161` comprehensive unit, known-answer (`KA-LIQ-02`..`KA-LIQ-05`), property, metamorphic,
//! golden-fixture, `NominationMonth`, and all-12-refusal negative test suite for `fpline-batch`.
#![forbid(unsafe_code)]

use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::path::Path;

use fpline_batch::{
    ApportionmentRule, Batch, BatchError, BillingBasis, Cycle, HistoryAccrualBasis,
    JurisdictionalBasis, LinefillLot, LinefillRecord, LiquidsNomination, QualitySchedule,
    QualityTender, ResourceConstraint, ReturnObligationState, SegmentFlowSpec, SegmentMonthBalance,
    ShipperHistory, ShipperMonthOutcome, ShipperStatus, Tank, TitleOwner, ZeroSumDeclaration,
    accrue_shipper_history, admit_tender, api_gravity_from_density_kg_m3,
    apportion_multi_constraint, apportion_segment, apportionment_effect_key, cmp_rat,
    compare_volume_weighted_diagnostic, compute_physical_blend, evaluate_batch_position,
    format_rat_scaled, handle_apportionment_prepare, handle_apportionment_show,
    handle_batch_position_show, handle_cycle_prepare, handle_linefill_show, handle_qbank_show,
    pipe_linefill_bbl_per_mile_exact, pipe_linefill_whole_bbl, quote_mass_against_price,
    reject_api_mean_as_blend, sequence_cycle, settle_quality_bank, verify_filed_apportionment,
};
use fpline_core::hash::hash;
use fpline_formats::json::{self, Value as JsonValue};
use fpline_money::{Ccy, Price};
use fpline_time::business::{
    BusinessCalendarRegistry, BusinessCalendarSpec, BusinessDayCalendar, CalendarRequest,
    CalendarScope, CalendarSource, DateRange, HolidayObservance, LocalDeadline, NominationRule,
    RollConvention,
};
use fpline_time::{CivilDate, Cycle as GasCycle, Month, ZoneDatabase};
use fpline_units::{
    BasisDefinition, BasisId, BasisRow, KindAndBasis, LiqBasis, Mass, Rational, Registry,
    RoundingMode, RoundingRule, RuleId, Source, Unit,
};

fn d(y: i32, m: u8, day: u8) -> CivilDate {
    CivilDate::new(y, m, day).expect("valid date")
}

fn r(n: i128) -> Rational {
    Rational::from_integer(n)
}

fn frac(n: i128, den: u128) -> Rational {
    Rational::new(n, den).expect("valid rational")
}

fn unit_source(label: &str) -> Source {
    Source::new(format!("fixture:{label}"), hash(label.as_bytes())).expect("source")
}

fn batch_unit_registry() -> (Registry, BasisId, BasisId, BasisId, RoundingRule) {
    let b_bbl: BasisId = "BASE-GSV60F-BBL".parse().unwrap();
    let b_kg: BasisId = "SI".parse().unwrap();
    let b_dens: BasisId = "BASE-DENS-GSV60F".parse().unwrap();
    let r_half_up = RoundingRule::new(
        RuleId::parse("ROUND-HALF-UP").unwrap(),
        RoundingMode::HalfUp,
        unit_source("round-half-up"),
    )
    .unwrap();
    let rows = vec![
        BasisRow::new(
            b_bbl.clone(),
            Unit::Barrel,
            BasisDefinition::Liquid(LiqBasis::Gsv60F),
            unit_source("gsv60f-bbl"),
        )
        .unwrap(),
        BasisRow::new(
            b_kg.clone(),
            Unit::Kilogram,
            BasisDefinition::Mass,
            unit_source("si-kg"),
        )
        .unwrap(),
        BasisRow::new(
            b_dens.clone(),
            Unit::KgPerCubicMetre,
            BasisDefinition::Density(LiqBasis::Gsv60F),
            unit_source("dens-gsv60f"),
        )
        .unwrap(),
    ];
    let reg = Registry::new(rows, vec![r_half_up.clone()]).unwrap();
    (reg, b_bbl, b_kg, b_dens, r_half_up)
}

fn mk_nom(
    id: &str,
    shipper: &str,
    month: Month,
    vol: Rational,
    segments: &[&str],
) -> LiquidsNomination {
    LiquidsNomination {
        nomination_id: id.into(),
        shipper_id: shipper.into(),
        month,
        nomination_month: None,
        forbidden_gas_cycle: None,
        origin: "ORG-1".into(),
        destination: "DST-1".into(),
        route_segments: segments.iter().map(|s| (*s).to_owned()).collect(),
        receiving_terminal: None,
        grade: "WCS".into(),
        submitted_volume: vol,
        verified_volume: Some(vol),
        committed: false,
        jurisdictional_basis: JurisdictionalBasis::IcaOil,
        agreement_ref: None,
        tariff_ref: "ENBRIDGE-ND-FERC-SYNTH".into(),
        clause_citation: "FERC-No-100-Item-14".into(),
        timestamp_unix_secs: 1_800_000_000,
        creditworthy: true,
        in_spec: true,
        rate_on_file: true,
    }
}

fn mk_hist(shipper: &str, status: ShipperStatus, shipments: Rational) -> ShipperHistory {
    ShipperHistory {
        history_id: format!("hst_{shipper}"),
        shipper_id: shipper.into(),
        base_period: "2026-03..2027-02".into(),
        shipments,
        status,
        status_change_date: None,
        transfer_restricted: true,
        transferred_from: None,
        transfer_approved: false,
    }
}

#[test]
fn ka_liq_02_linear_five_shipper_nets_to_zero() {
    let (reg, b_bbl, b_kg, b_dens, rounding) = batch_unit_registry();
    // 5 shippers on ONE additive measure (constant density 850 kg/m³ so barrel volume is strictly
    // proportional to mass -> linear sulfur schedule on barrels nets EXACTLY to $0.00 ± $0.01!).
    let specs = [
        ("S1", 1_000, frac(5, 1_000)),  // 0.5% S
        ("S2", 2_500, frac(10, 1_000)), // 1.0% S
        ("S3", 1_500, frac(15, 1_000)), // 1.5% S
        ("S4", 3_000, frac(8, 1_000)),  // 0.8% S
        ("S5", 2_000, frac(22, 1_000)), // 2.2% S
    ];
    let tenders: Vec<QualityTender> = specs
        .iter()
        .enumerate()
        .map(|(i, &(sid, bbl, s_frac))| {
            QualityTender::from_bbl_density_sulfur(
                sid,
                format!("asy_5s_{i}"),
                None,
                r(bbl),
                r(850),
                s_frac,
                LiqBasis::Gsv60F,
                b_bbl.clone(),
                b_kg.clone(),
                b_dens.clone(),
                &reg,
            )
            .unwrap()
        })
        .collect();

    let schedule = QualitySchedule::LinearSulfur {
        tariff_clause: "QB-ITEM-12".into(),
        ccy: Ccy::Usd,
        billing_basis: BillingBasis::PerBarrel { basis: b_bbl },
        dollars_per_1pct_sulfur: frac(-1, 2), // -$0.50/bbl per 1% S
    };
    let settled = settle_quality_bank(
        "NM2027-03",
        &tenders,
        &schedule,
        ZeroSumDeclaration::PoolBalancingAdditiveMeasure,
        &rounding,
    )
    .expect("5-shipper linear bank on one additive measure must net to zero within ±$0.01");

    assert!(
        settled.sum_qb_money.minor().unsigned_abs() <= 1,
        "expected Σ QB within ±$0.01, got {} cents",
        settled.sum_qb_money.minor()
    );
    assert_eq!(settled.entries.len(), 5);
}

#[test]
fn ka_liq_02_sulfur_counterexample_blend_first_and_three_cases() {
    let (reg, b_bbl, b_kg, b_dens, rounding) = batch_unit_registry();
    // R5-sims c07_qbank_basis.py counterexample:
    // Equal standard volumes (1,000 bbl each) at 800 and 1,000 kg/m³ carrying 0% and 2% S by mass.
    let t_a = QualityTender::from_bbl_density_sulfur(
        "SHIP-A",
        "asy_c07_a",
        None,
        r(1_000),
        r(800),
        Rational::ZERO,
        LiqBasis::Gsv60F,
        b_bbl.clone(),
        b_kg.clone(),
        b_dens.clone(),
        &reg,
    )
    .unwrap();
    let t_b = QualityTender::from_bbl_density_sulfur(
        "SHIP-B",
        "asy_c07_b",
        None,
        r(1_000),
        r(1_000),
        frac(2, 100),
        LiqBasis::Gsv60F,
        b_bbl.clone(),
        b_kg.clone(),
        b_dens.clone(),
        &reg,
    )
    .unwrap();
    let tenders = vec![t_a, t_b];

    // 1. Physical blend FIRST: 900.0 kg/m³, API 25.57, 1.1111% S!
    let blend = compute_physical_blend(&tenders).unwrap();
    assert_eq!(format_rat_scaled(blend.blend_density_kg_m3, 1).unwrap(), "900.0");
    assert_eq!(format_rat_scaled(blend.blend_api_60f, 2).unwrap(), "25.57");
    let blend_s_pct = blend
        .blend_sulfur_mass_fraction
        .checked_mul(r(100))
        .unwrap();
    assert_eq!(format_rat_scaled(blend_s_pct, 4).unwrap(), "1.1111");

    // 2. Reject arithmetic mean API 27.53 as a blend property!
    let api_a = api_gravity_from_density_kg_m3(r(800)).unwrap();
    let api_b = api_gravity_from_density_kg_m3(r(1_000)).unwrap();
    let mean_api = api_a.checked_add(api_b).unwrap().checked_div(r(2)).unwrap();
    assert_eq!(format_rat_scaled(mean_api, 2).unwrap(), "27.53");
    let api_err = reject_api_mean_as_blend(&[r(800), r(1_000)], mean_api).unwrap_err();
    assert_eq!(api_err.refusal_code(), 765);

    // 3. Barrel-settled bank on mass-correct blend with cited residual key -> nets +$111.11 EXACTLY!
    let barrel_schedule = QualitySchedule::LinearSulfur {
        tariff_clause: "QB-SULFUR-BBL-ITEM-20".into(),
        ccy: Ccy::Usd,
        billing_basis: BillingBasis::PerBarrel { basis: b_bbl.clone() },
        dollars_per_1pct_sulfur: frac(-1, 2), // -$0.50/bbl per 1% S
    };
    let settled_bbl = handle_qbank_show(
        "NM2027-03",
        &tenders,
        &barrel_schedule,
        ZeroSumDeclaration::CitedResidualKey {
            residual_key: "RES-QB-SULFUR-BBL-01".into(),
            tariff_clause: "QB-SULFUR-BBL-ITEM-20(d)".into(),
        },
        &rounding,
    )
    .unwrap();
    assert_eq!(settled_bbl.sum_qb_money.minor(), 11_111); // exact +$1000/9 = +$111.11!
    assert_eq!(settled_bbl.entries["SHIP-A"].adjustment.minor(), 55_556); // +$555.56
    assert_eq!(settled_bbl.entries["SHIP-B"].adjustment.minor(), -44_444); // -$444.44
    assert_eq!(settled_bbl.sum_qb_entries_money.minor(), 11_112); // sum of rounded postings (+$111.12)

    // 4. Without a cited residual key, barrel-settled non-zero bank MUST refuse 155!
    let err_155 = settle_quality_bank(
        "NM2027-03",
        &tenders,
        &barrel_schedule,
        ZeroSumDeclaration::Undeclared,
        &rounding,
    )
    .unwrap_err();
    assert_eq!(err_155.refusal_code(), 155);
    assert!(matches!(err_155, BatchError::QualityBankNotNetting { .. }));

    // 5. Volume-weighted diagnostic: nets $0.00 on barrels but prices quality 0.1111 pts too low!
    let diag = compare_volume_weighted_diagnostic(&tenders, frac(-1, 2)).unwrap();
    assert_eq!(
        format_rat_scaled(diag.volume_weighted_sulfur_fraction.checked_mul(r(100)).unwrap(), 4)
            .unwrap(),
        "1.0000"
    );
    assert_eq!(
        format_rat_scaled(diag.quality_underpricing_pct_points, 4).unwrap(),
        "0.1111"
    );
    assert_eq!(diag.volume_weighted_barrel_sum_major, Rational::ZERO);

    // 6. Mass-weighted blend settled on mass with a $/kg schedule nets EXACTLY $0.00!
    let mass_schedule = QualitySchedule::LinearSulfur {
        tariff_clause: "QB-SULFUR-KG-ITEM-21".into(),
        ccy: Ccy::Usd,
        billing_basis: BillingBasis::PerKilogram { basis: b_kg.clone() },
        dollars_per_1pct_sulfur: frac(-1, 100), // -$0.01/kg per 1% S
    };
    let settled_kg = settle_quality_bank(
        "NM2027-03",
        &tenders,
        &mass_schedule,
        ZeroSumDeclaration::PoolBalancingAdditiveMeasure,
        &rounding,
    )
    .unwrap();
    assert!(settled_kg.sum_qb_money.minor().unsigned_abs() <= 1);

    // 7. Prices law C-07: kg x $/bbl posting MUST refuse 182 before any money posts!
    let price_usd_per_bbl = Price::new(
        Ccy::Usd,
        -50,
        2,
        KindAndBasis {
            kind: "liq_volume",
            basis: b_bbl,
        },
    )
    .unwrap();
    let mass_qty = Mass::new(100_000, 0, 0, 3, b_kg, &reg).unwrap();
    let err_182 = quote_mass_against_price(&price_usd_per_bbl, &mass_qty, &rounding).unwrap_err();
    assert_eq!(err_182.refusal_code(), 182);
    assert!(matches!(err_182, BatchError::CurrencyMismatch { .. }));
}

#[test]
fn ka_liq_02_density_sulfur_vector_and_nonlinear_corrected_assay() {
    let (reg, b_bbl, b_kg, b_dens, rounding) = batch_unit_registry();
    // Density-and-sulfur vector case: 2 shippers with different densities and sulfur levels.
    let t1 = QualityTender::from_bbl_density_sulfur(
        "VEC-A",
        "asy_vec_1",
        None,
        r(1_000),
        r(850),
        frac(5, 1_000), // 0.5% S
        LiqBasis::Gsv60F,
        b_bbl.clone(),
        b_kg.clone(),
        b_dens.clone(),
        &reg,
    )
    .unwrap();
    let t2 = QualityTender::from_bbl_density_sulfur(
        "VEC-B",
        "asy_vec_2",
        None,
        r(1_000),
        r(950),
        frac(15, 1_000), // 1.5% S
        LiqBasis::Gsv60F,
        b_bbl.clone(),
        b_kg.clone(),
        b_dens.clone(),
        &reg,
    )
    .unwrap();
    // Hand calculation:
    // Blend density = (850 + 950)/2 = 900 kg/m³.
    // Blend S = (850*0.005 + 950*0.015)/(850+950) = (4.25 + 14.25)/1800 = 18.5/1800 = 37/3600 = 1.027777...% S.
    // v(ρ, S) = -0.02*(ρ - 900) - 0.50*(S_pct - 1.0):
    //   v(blend) = -0.02*(0) - 0.50*(37/36 - 1) = -0.50*(1/36) = -1/72 $/bbl
    //   v(A) = -0.02*(-50) - 0.50*(-0.5) = +1.00 + 0.25 = +1.25 $/bbl -> diff_A = 1.25 + 1/72 = 91/72 -> *1000 = +$1263.89
    //   v(B) = -0.02*(+50) - 0.50*(+0.5) = -1.00 - 0.25 = -1.25 $/bbl -> diff_B = -1.25 + 1/72 = -89/72 -> *1000 = -$1236.11
    //   Σ QB = +1263.89 - 1236.11 = +$27.78 (exact 2000/72 = +$27.777... -> +2778 cents)!
    let vec_sched = QualitySchedule::DensityAndSulfurVector {
        tariff_clause: "QB-VEC-ITEM-30".into(),
        ccy: Ccy::Usd,
        billing_basis: BillingBasis::PerBarrel { basis: b_bbl.clone() },
        ref_density_kg_m3: r(900),
        dollars_per_kg_m3: frac(-2, 100),
        ref_sulfur_pct: r(1),
        dollars_per_1pct_sulfur: frac(-1, 2),
    };
    let vec_res = settle_quality_bank(
        "NM2027-03",
        &[t1.clone(), t2.clone()],
        &vec_sched,
        ZeroSumDeclaration::CitedResidualKey {
            residual_key: "RES-QB-VEC-01".into(),
            tariff_clause: "QB-VEC-ITEM-30(c)".into(),
        },
        &rounding,
    )
    .unwrap();
    assert_eq!(vec_res.entries["VEC-A"].adjustment.minor(), 126_389);
    assert_eq!(vec_res.entries["VEC-B"].adjustment.minor(), -123_611);
    assert_eq!(vec_res.sum_qb_money.minor(), 2_778);

    // Nonlinear filed-method fixture WITH rounding AND corrected assay supersession!
    // Initial assay `asy_vec_2` (1.5% S) is superseded by corrected assay `asy_vec_2_corr` (2.0% S)!
    let t2_corr = QualityTender::from_bbl_density_sulfur(
        "VEC-B",
        "asy_vec_2_corr",
        Some("asy_vec_2".into()),
        r(1_000),
        r(950),
        frac(20, 1_000), // corrected to 2.0% S!
        LiqBasis::Gsv60F,
        b_bbl.clone(),
        b_kg.clone(),
        b_dens.clone(),
        &reg,
    )
    .unwrap();
    // Nonlinear tiered schedule: v(S) = -0.50*S_pct - 1.00 * max(0, S_pct - 1.0)^2
    // Active tenders: VEC-A (850, 0.5% S) and VEC-B corrected (950, 2.0% S).
    // Blend S = (850*0.5 + 950*2.0)/1800 = (425 + 1900)/1800 = 2325/1800 = 31/24 = 1.291666...% S.
    // v(blend) = -0.50*(31/24) - (7/24)^2 = -31/48 - 49/576 = -(372 + 49)/576 = -421/576 $/bbl.
    // v(A, 0.5%) = -0.25 = -144/576 -> diff_A = (-144 + 421)/576 = 277/576 -> *1000 = +$480.9027... -> +48090 cents!
    // v(B, 2.0%) = -1.00 - (1.0)^2 = -2.00 = -1152/576 -> diff_B = (-1152 + 421)/576 = -731/576 -> *1000 = -$1269.0972... -> -126910 cents!
    // Sum = +48090 - 126910 = -78820 cents (-$788.20)!
    let nonlin_sched = QualitySchedule::NonlinearTieredSulfur {
        tariff_clause: "QB-NONLIN-ITEM-40".into(),
        ccy: Ccy::Usd,
        billing_basis: BillingBasis::PerBarrel { basis: b_bbl },
        base_dollars_per_1pct: frac(-1, 2),
        threshold_pct: r(1),
        excess_quadratic_dollars_per_pct2: r(-1),
    };
    let nl_res = settle_quality_bank(
        "NM2027-03",
        &[t1, t2, t2_corr], // includes superseded t2 + superseding t2_corr!
        &nonlin_sched,
        ZeroSumDeclaration::NonZeroSumNamedBearer {
            bearer: "CARRIER-QB-RESERVE".into(),
            tariff_clause: "QB-NONLIN-ITEM-40(f)".into(),
        },
        &rounding,
    )
    .unwrap();
    assert_eq!(nl_res.entries.len(), 2);
    assert_eq!(nl_res.entries["VEC-B"].assay_id, "asy_vec_2_corr");
    assert_eq!(
        nl_res.entries["VEC-B"].supersedes_assay_id.as_deref(),
        Some("asy_vec_2")
    );
    assert_eq!(nl_res.entries["VEC-A"].adjustment.minor(), 48_090);
    assert_eq!(nl_res.entries["VEC-B"].adjustment.minor(), -126_910);
    assert_eq!(nl_res.sum_qb_money.minor(), -78_819); // exact -454000/576 = -$788.1944 -> -$788.19
    assert_eq!(nl_res.sum_qb_entries_money.minor(), -78_820); // sum of rounded entries = -$788.20
}

/// Four tenders with the uneven volumes, densities and assays a real month has. The expected cents
/// come from a separate calculation with Python's `fractions`, not from this crate.
#[test]
fn ka_liq_02_uneven_tenders_settle_exactly_under_every_schedule() {
    let (reg, b_bbl, b_kg, b_dens, rounding) = batch_unit_registry();
    let tenders: Vec<_> = [
        ("S1", 48_213, frac(8_534, 10), frac(41, 10_000)),
        ("S2", 127_350, frac(9_271, 10), frac(3_312, 100_000)),
        ("S3", 20_489, frac(8_197, 10), frac(9, 10_000)),
        ("S4", 88_017, frac(9_018, 10), frac(1_875, 100_000)),
    ]
    .into_iter()
    .map(|(shipper, bbl, density, sulfur)| {
        QualityTender::from_bbl_density_sulfur(
            shipper,
            format!("asy_{shipper}"),
            None,
            r(bbl),
            density,
            sulfur,
            LiqBasis::Gsv60F,
            b_bbl.clone(),
            b_kg.clone(),
            b_dens.clone(),
            &reg,
        )
        .unwrap()
    })
    .collect();
    let blend = compute_physical_blend(&tenders).unwrap();
    assert_eq!(format_rat_scaled(blend.blend_density_kg_m3, 4).unwrap(), "899.0060");
    assert_eq!(
        format_rat_scaled(blend.blend_sulfur_mass_fraction, 8).unwrap(),
        "0.02185929"
    );

    let per_barrel = BillingBasis::PerBarrel { basis: b_bbl };
    let schedules = [
        (
            QualitySchedule::LinearSulfur {
                tariff_clause: "QB-LINEAR".into(),
                ccy: Ccy::Usd,
                billing_basis: per_barrel.clone(),
                dollars_per_1pct_sulfur: frac(-1, 2),
            },
            [4_281_143, -7_170_258, 2_147_174, 1_368_352],
            626_411,
        ),
        (
            QualitySchedule::DensityAndSulfurVector {
                tariff_clause: "QB-VECTOR".into(),
                ccy: Ccy::Usd,
                billing_basis: per_barrel.clone(),
                ref_density_kg_m3: r(900),
                dollars_per_kg_m3: frac(-2, 100),
                ref_sulfur_pct: r(1),
                dollars_per_1pct_sulfur: frac(-1, 2),
            },
            [8_678_743, -14_325_810, 5_396_974, 876_505],
            626_411,
        ),
        (
            QualitySchedule::NonlinearTieredSulfur {
                tariff_clause: "QB-TIERED".into(),
                ccy: Ccy::Usd,
                billing_basis: per_barrel,
                base_dollars_per_1pct: frac(-1, 2),
                threshold_pct: r(1),
                excess_quadratic_dollars_per_pct2: r(-1),
            },
            [11_061_952, -57_332_360, 5_028_804, 7_008_502],
            -34_233_103,
        ),
    ];
    for (schedule, entries, net) in schedules {
        let settled = settle_quality_bank(
            "NM2027-03",
            &tenders,
            &schedule,
            ZeroSumDeclaration::CitedResidualKey {
                residual_key: "RES-QB".into(),
                tariff_clause: "QB-RES".into(),
            },
            &rounding,
        )
        .unwrap();
        let cents: Vec<_> = settled.entries.values().map(|e| e.adjustment.minor()).collect();
        assert_eq!(cents, entries);
        assert_eq!(settled.sum_qb_money.minor(), net);
    }
}

#[test]
fn ka_liq_03_constant_flow_arrival_and_cycle_sequencing() {
    // Constant-Q, constant-A segment: L = 100 mi, A = 2772 bbl/mi -> V = 277,200 bbl; Q = 11,550 bbl/hr
    // Exact arrival duration = L * A / Q = 277,200 / 11,550 = 24 hours = 86,400 seconds EXACTLY!
    let spec = SegmentFlowSpec {
        segment_id: "SEG-LIQ-CONST-1".into(),
        basis: LiqBasis::Gsv60F,
        length: r(100),
        area_vol_per_len: r(2_772),
        flow_rate_vol_per_time: r(11_550),
        time_unit: "hours".into(),
        seconds_per_time_unit: 3_600,
    };
    assert_eq!(spec.arrival_duration_exact().unwrap(), r(24));
    assert_eq!(spec.arrival_duration_seconds().unwrap(), r(86_400));

    let t0 = 1_800_000_000_i64;
    let b1 = Batch {
        batch_id: "btch_wcs_001".into(),
        shipper_id: "SHIP-1".into(),
        grade: "WCS".into(),
        volume_bbl: r(27_720), // occupies exactly 10 miles (27,720 / 2,772)
        basis: LiqBasis::Gsv60F,
        origin: "HARDISTY".into(),
        destination: "CUSHING".into(),
        tender_time_unix_secs: t0,
        sequence_position: 1,
        head_mile: Rational::ZERO,
        tail_mile: Rational::ZERO,
        delivery_time_unix_secs: None,
        delivery_ticket_legal_fact_id: Some("lf_dtkt_001".into()),
        tracking_evidence_class: "ModelledSynthetic".into(),
    };
    let pos_mid = handle_batch_position_show(&b1, &spec, t0 + 43_200).unwrap(); // t0 + 12 hr = midpoint!
    assert_eq!(pos_mid.head_position, r(50)); // 50 miles!
    assert_eq!(pos_mid.tail_position, r(40)); // 50 - 10 = 40 miles!
    assert_eq!(pos_mid.arrival_duration_units, r(24));
    assert_eq!(pos_mid.eta_unix_secs, t0 + 86_400);

    let pos_arr = evaluate_batch_position(&b1, &spec, t0 + 86_400).unwrap();
    assert_eq!(pos_arr.head_position, r(100));

    // Cycle sequencing & 763 BatchBelowMinimum
    let cycle = Cycle {
        cycle_id: "cyc_2027_03_01".into(),
        segment_id: "SEG-LIQ-CONST-1".into(),
        period: "NM2027-03".into(),
        grade_sequence: vec!["MSW".into(), "WCS".into()],
        minimum_batch_sizes_bbl: BTreeMap::from([("MSW".into(), r(10_000)), ("WCS".into(), r(25_000))]),
    };
    let seq = handle_cycle_prepare(cycle.clone(), std::slice::from_ref(&b1), &spec).unwrap();
    assert_eq!(seq.batches.len(), 1);
    assert_eq!(seq.batches[0].delivery_time_unix_secs, Some(t0 + 86_400));

    let mut tiny = b1.clone();
    tiny.batch_id = "btch_tiny".into();
    tiny.volume_bbl = r(5_000); // below 25,000 bbl minimum -> REF-763!
    let err_min = sequence_cycle(cycle.clone(), &[tiny], &spec).unwrap_err();
    assert_eq!(err_min.refusal_code(), 763);

    let mut bad_grade = b1;
    bad_grade.batch_id = "btch_bad_grade".into();
    bad_grade.grade = "ULSD".into(); // outside grade_sequence -> REF-763!
    let err_grade = sequence_cycle(cycle, &[bad_grade], &spec).unwrap_err();
    assert_eq!(err_grade.refusal_code(), 763);
}

#[test]
fn a_cycle_queues_its_batches_and_refuses_what_it_cannot_place() {
    // 100 miles at 2,772 bbl/mile and 11,550 bbl/h: 24 h to cross, 1 h per 11,550 bbl pumped.
    let spec = SegmentFlowSpec {
        segment_id: "SEG-1".into(),
        basis: LiqBasis::Gsv60F,
        length: r(100),
        area_vol_per_len: r(2_772),
        flow_rate_vol_per_time: r(11_550),
        time_unit: "hours".into(),
        seconds_per_time_unit: 3_600,
    };
    let cycle = Cycle {
        cycle_id: "cyc_queue".into(),
        segment_id: "SEG-1".into(),
        period: "NM2027-03".into(),
        grade_sequence: vec!["MSW".into(), "WCS".into()],
        minimum_batch_sizes_bbl: BTreeMap::from([("MSW".into(), r(10_000)), ("WCS".into(), r(10_000))]),
    };
    let t0 = 1_800_000_000_i64;
    let batch = |id: &str, grade: &str, bbl: i128, after: i64| Batch {
        batch_id: id.into(),
        shipper_id: "SHIP-1".into(),
        grade: grade.into(),
        volume_bbl: r(bbl),
        basis: LiqBasis::Gsv60F,
        origin: "HARDISTY".into(),
        destination: "CUSHING".into(),
        tender_time_unix_secs: t0 + after,
        sequence_position: 0,
        head_mile: Rational::ZERO,
        tail_mile: Rational::ZERO,
        delivery_time_unix_secs: None,
        delivery_ticket_legal_fact_id: None,
        tracking_evidence_class: "ModelledSynthetic".into(),
    };
    let list = [
        batch("btch_a", "WCS", 27_720, 0),
        batch("btch_b", "WCS", 23_100, 1_800),
        batch("btch_c", "MSW", 11_550, 3_600),
        batch("btch_d", "WCS", 11_550, 50_000),
    ];
    #[allow(clippy::result_large_err)]
    let run = |list: &[Batch]| sequence_cycle(cycle.clone(), list, &spec);
    let s = run(&list).unwrap();
    let seen: Vec<_> = s
        .batches
        .iter()
        .map(|b| (b.batch_id.as_str(), b.sequence_position, b.delivery_time_unix_secs.unwrap() - t0))
        .collect();
    // c enters at its tender and is pumped by 7,200 s. a follows until 15,840 s and b until
    // 23,040 s, so d waits only for its own tender. Each head then takes 86,400 s.
    assert_eq!(
        seen,
        [("btch_c", 1, 90_000), ("btch_a", 2, 93_600), ("btch_b", 3, 102_240), ("btch_d", 4, 136_400)]
    );
    assert_eq!(s.total_volume_bbl, r(73_920));
    let mut shuffled = list.clone();
    shuffled.reverse();
    assert_eq!(run(&shuffled).unwrap().digest, s.digest);

    // The minimums are part of what was agreed, so they are part of the digest.
    let mut stricter = cycle.clone();
    stricter.minimum_batch_sizes_bbl.insert("MSW".into(), r(11_000));
    assert_ne!(sequence_cycle(stricter, &list, &spec).unwrap().digest, s.digest);

    let refused = |result: Result<_, BatchError>, code: u16| {
        let e: BatchError = Result::<fpline_batch::SequencedCycle, _>::err(result).unwrap();
        assert_eq!(e.refusal_code(), code, "{e}");
    };
    refused(run(&[list[0].clone(), list[0].clone()]), 201);
    let mut other_basis = list[0].clone();
    other_basis.basis = LiqBasis::Nsv60F;
    refused(run(&[other_basis]), 201);
    refused(run(&[batch("btch_small", "MSW", 9_999, 0)]), 763);
    let mut twice = cycle.clone();
    twice.grade_sequence.push("MSW".into());
    refused(sequence_cycle(twice, &list, &spec), 201);
    let mut elsewhere = spec.clone();
    elsewhere.segment_id = "SEG-2".into();
    refused(sequence_cycle(cycle.clone(), &list, &elsewhere), 201);
    // An arrival too late to write down must not come back as an instant one.
    let mut crawl = spec.clone();
    crawl.flow_rate_vol_per_time = frac(1, 1_000_000_000_000_000_000);
    refused(sequence_cycle(cycle.clone(), &list[..1], &crawl), 201);
}

#[test]
fn ka_liq_04_enbridge_nd_equal_share_multiconstraint_and_history_rules() {
    let m = Month::new(2027, 3).unwrap();

    // 1. Enbridge ND phi=0.10, kappa=0.025 vs kappa=0.01 on synthetic month (C_m = 100,000 bpd)
    //    N_m = 10,000; R_m = 90,000.
    //    Regular: R1 (H=60k, nom=70k), R2 (H=30k, nom=50k) -> pro-rata of 90k: R1=60k, R2=30k.
    //    New (5 shippers each nominating 5,000 bpd):
    //      - At kappa=0.025 (cap=2,500): Σ b_s = 12,500 > 10,000 -> equal share 10,000 / 5 = 2,000 each!
    //      - At kappa=0.01  (cap=1,000): Σ b_s = 5,000 < 10,000 -> each new gets 1,000 (total 5,000);
    //        unused 5,000 returns to regular pool (95,000) -> R1 = 95k*2/3 = 63,333.333..., R2 = 95k*1/3 = 31,666.666...!
    let mut noms = vec![
        mk_nom("lnm_r1", "REG-1", m, r(70_000), &["SEG-ND-1"]),
        mk_nom("lnm_r2", "REG-2", m, r(50_000), &["SEG-ND-1"]),
    ];
    for i in 1..=5 {
        noms.push(mk_nom(
            &format!("lnm_n{i}"),
            &format!("NEW-{i}"),
            m,
            r(5_000),
            &["SEG-ND-1"],
        ));
    }
    let hists = BTreeMap::from([
        ("REG-1".into(), mk_hist("REG-1", ShipperStatus::Regular, r(60_000))),
        ("REG-2".into(), mk_hist("REG-2", ShipperStatus::Regular, r(30_000))),
    ]);

    let rule_25 = ApportionmentRule::enbridge_nd(25, 1_000, "ENBRIDGE-ND-ITEM-14-2010").unwrap();
    let prep_25 = handle_apportionment_prepare(
        "C900001",
        "scn1",
        "deadbeef",
        "SYS-LIQ-1",
        "SEG-ND-1",
        m,
        r(100_000),
        &rule_25,
        &noms,
        &hists,
    )
    .unwrap();
    assert_eq!(
        prep_25.effect_key,
        apportionment_effect_key("scn1", "deadbeef", "SYS-LIQ-1", "SEG-ND-1", m)
    );
    assert_eq!(
        prep_25.effect_key,
        "fpline1:sim.scn1.deadbeef:apr:SYS-LIQ-1:SEG-ND-1:NM2027-03:g0"
    );
    let ev_25 = handle_apportionment_show(&prep_25.event);
    assert!(ev_25.identity_swap_self_check_passed);
    assert_eq!(ev_25.allocations["REG-1"].awarded_volume, r(60_000));
    assert_eq!(ev_25.allocations["REG-2"].awarded_volume, r(30_000));
    for i in 1..=5 {
        assert_eq!(ev_25.allocations[&format!("NEW-{i}")].awarded_volume, r(2_000));
    }
    assert_eq!(ev_25.total_awarded, r(100_000));
    // Apportionment % = (145,000 - 100,000) / 145,000 = 45/145 = 9/29!
    assert_eq!(ev_25.apportionment_pct, frac(9, 29));

    let rule_01 = ApportionmentRule::enbridge_nd(1, 100, "ENBRIDGE-ND-ITEM-14-2013").unwrap();
    let ev_01 = apportion_segment("SEG-ND-1", m, r(100_000), &rule_01, &noms, &hists).unwrap();
    for i in 1..=5 {
        assert_eq!(ev_01.allocations[&format!("NEW-{i}")].awarded_volume, r(1_000));
    }
    assert_eq!(ev_01.allocations["REG-1"].awarded_volume, frac(190_000, 3));
    assert_eq!(ev_01.allocations["REG-2"].awarded_volume, frac(95_000, 3));
    assert_eq!(ev_01.total_awarded, r(100_000));

    // 2. Separate equal-share reserve = 10, cap = 8, tenders (2, 8) -> awards (2, 8), zero spill!
    let eq_rule = ApportionmentRule::synthetic_equal_share_reserve(10, 8, "SYNTH-EQ-ITEM-5").unwrap();
    let eq_noms = vec![
        mk_nom("lnm_eq1", "NEW-1", m, r(2), &["SEG-EQ"]),
        mk_nom("lnm_eq2", "NEW-2", m, r(8), &["SEG-EQ"]),
    ];
    let ev_eq = apportion_segment("SEG-EQ", m, r(10), &eq_rule, &eq_noms, &BTreeMap::new()).unwrap();
    assert_eq!(ev_eq.allocations["NEW-1"].awarded_volume, r(2));
    assert_eq!(ev_eq.allocations["NEW-2"].awarded_volume, r(8));
    assert_eq!(ev_eq.total_awarded, r(10));

    // 3. Cross-segment + receiving-terminal bottleneck -> ONE atomic award naming limiting resource!
    //    SEG-UP cap=60, SEG-DN cap=40, TERM-RCV cap=35.
    //    Single regular shipper nominates 100 crossing SEG-UP -> SEG-DN -> TERM-RCV.
    //    Atomic award MUST be 35 (NOT 60 on SEG-UP and 40 on SEG-DN!) naming `TERM-RCV`!
    let mut n_multi = mk_nom("lnm_m1", "REG-1", m, r(100), &["SEG-UP", "SEG-DN"]);
    n_multi.receiving_terminal = Some("TERM-RCV".into());
    let constraints = vec![
        ResourceConstraint {
            resource_id: "SEG-UP".into(),
            capacity: r(60),
            rule: rule_25.clone(),
        },
        ResourceConstraint {
            resource_id: "SEG-DN".into(),
            capacity: r(40),
            rule: rule_25.clone(),
        },
        ResourceConstraint {
            resource_id: "TERM-RCV".into(),
            capacity: r(35),
            rule: rule_25.clone(),
        },
    ];
    let multi = apportion_multi_constraint(m, &constraints, &[n_multi], &hists).unwrap();
    let a = &multi.atomic_awards["REG-1"];
    assert_eq!(a.awarded_volume, r(35));
    assert_eq!(a.limiting_resource.as_deref(), Some("TERM-RCV"));
    assert_eq!(multi.per_resource_used["SEG-UP"], r(35));
    assert_eq!(multi.per_resource_used["SEG-DN"], r(35));
    assert_eq!(multi.per_resource_used["TERM-RCV"], r(35));

    // Also test downstream bottleneck releasing upstream slack to an upstream-only regular shipper!
    // SEG-UP (C=60), SEG-DN (C=20). REG-1 uses SEG-UP + SEG-DN (nom=100, H=60k); REG-2 uses SEG-UP only (nom=100, H=30k).
    // REG-1 is bottlenecked at 20 on SEG-DN -> releases 40 on SEG-UP to REG-2 (used 60/60 on SEG-UP, 20/20 on SEG-DN)!
    let n_thru = mk_nom("lnm_thru", "REG-1", m, r(100), &["SEG-UP", "SEG-DN"]);
    let n_up_only = mk_nom("lnm_up", "REG-2", m, r(100), &["SEG-UP"]);
    let slack_constraints = vec![
        ResourceConstraint { resource_id: "SEG-UP".into(), capacity: r(60), rule: rule_25.clone() },
        ResourceConstraint { resource_id: "SEG-DN".into(), capacity: r(20), rule: rule_25.clone() },
    ];
    let slack_res = apportion_multi_constraint(m, &slack_constraints, &[n_thru, n_up_only], &hists).unwrap();
    assert_eq!(slack_res.atomic_awards["REG-1"].awarded_volume, r(20));
    assert_eq!(slack_res.atomic_awards["REG-1"].limiting_resource.as_deref(), Some("SEG-DN"));
    assert_eq!(slack_res.atomic_awards["REG-2"].awarded_volume, r(40));
    assert_eq!(slack_res.atomic_awards["REG-2"].limiting_resource.as_deref(), Some("SEG-UP"));
    assert_eq!(slack_res.per_resource_used["SEG-UP"], r(60));
    assert_eq!(slack_res.per_resource_used["SEG-DN"], r(20));

    // 4. Empty new pool: unused 10% flows to regulars when rule permits; stays unused when forbidden!
    let reg_only_noms = vec![
        mk_nom("lnm_r1", "REG-1", m, r(70_000), &["SEG-ND-1"]),
        mk_nom("lnm_r2", "REG-2", m, r(50_000), &["SEG-ND-1"]),
    ];
    let ev_empty_spill = apportion_segment("SEG-ND-1", m, r(100_000), &rule_25, &reg_only_noms, &hists).unwrap();
    assert_eq!(ev_empty_spill.total_awarded, r(100_000));
    assert_eq!(ev_empty_spill.allocations["REG-1"].awarded_volume, frac(200_000, 3));
    assert_eq!(ev_empty_spill.allocations["REG-2"].awarded_volume, frac(100_000, 3));

    let mut rule_no_spill = rule_25.clone();
    rule_no_spill.unused_new_to_regular = false;
    let ev_empty_nospill =
        apportion_segment("SEG-ND-1", m, r(100_000), &rule_no_spill, &reg_only_noms, &hists).unwrap();
    assert_eq!(ev_empty_nospill.total_awarded, r(90_000)); // 10k new pool held, not spilled!

    // 5. Transfer restriction: unapproved transferred history is stripped to New (H = 0)!
    let mut bad_transfer = mk_hist("TRANSFEREE", ShipperStatus::Regular, r(50_000));
    bad_transfer.transfer_restricted = true;
    bad_transfer.transferred_from = Some("OLD-SHIPPER".into());
    bad_transfer.transfer_approved = false;
    let mut h_tr = hists.clone();
    h_tr.insert("TRANSFEREE".into(), bad_transfer);
    let mut tr_noms = reg_only_noms;
    tr_noms.push(mk_nom("lnm_tr", "TRANSFEREE", m, r(20_000), &["SEG-ND-1"]));
    let ev_tr = apportion_segment("SEG-ND-1", m, r(100_000), &rule_25, &tr_noms, &h_tr).unwrap();
    assert_eq!(ev_tr.allocations["TRANSFEREE"].effective_status, ShipperStatus::New);
    // Capped at kappa * C_m = 2,500 instead of getting regular history share!
    assert_eq!(ev_tr.allocations["TRANSFEREE"].awarded_volume, r(2_500));

    // 6. Inflating nomination that fails verification earns ZERO history on shipment-accrual tariff!
    let prior_new = mk_hist("INFLATOR", ShipperStatus::New, Rational::ZERO);
    let failed_outcome = ShipperMonthOutcome {
        shipper_id: "INFLATOR".into(),
        submitted: r(500_000), // inflated submission!
        verified: Rational::ZERO, // failed verification!
        accepted: Rational::ZERO,
        shipped: Rational::ZERO,
    };
    let next_h = accrue_shipper_history(&prior_new, &failed_outcome, HistoryAccrualBasis::Shipments).unwrap();
    assert_eq!(next_h, Rational::ZERO);

    // 7. NominationMonth due date for September 2027 = noon local time on Friday 2027-08-13 (BD-016)!
    let tz_bytes = include_bytes!("../../fpline-time/fixtures/iana-2026c/America_Chicago.tzif");
    let tz_digest = "c297c8c60400f9a5c0051faad0b44086318366dfd490d09753c7712627929f05"
        .parse()
        .unwrap();
    let zones = ZoneDatabase::from_tzif("2026c", "America/Chicago", tz_bytes, tz_digest).unwrap();
    let cal_req = CalendarRequest::new(
        "CAL-LIQ-DKL".parse().unwrap(),
        CalendarScope::new("US-NM", "synthetic-DKL", "tariff-item-6").unwrap(),
        "America/Chicago",
    )
    .unwrap();
    let dr = DateRange::new(d(2026, 1, 1), d(2031, 1, 1)).unwrap();
    let cal_src = CalendarSource::new("fixture:dkl-nom-rule", hash(b"dkl-nom-rule")).unwrap();
    let bcal = BusinessDayCalendar::new(BusinessCalendarSpec {
        request: cal_req.clone(),
        epoch: 1,
        effective: dr,
        weekend: vec![6, 7],
        holidays: vec![],
        observance: HolidayObservance::ListedDates,
        roll: RollConvention::Preceding,
        sources: vec![cal_src.clone()],
    })
    .unwrap();
    let cal_reg = BusinessCalendarRegistry::new(vec![bcal]).unwrap();
    let nom_rule = NominationRule::new(
        "fixture:DKL-prior-month-15-noon",
        dr,
        1,
        15,
        LocalDeadline::new(12, 0, 0).unwrap(),
        cal_req,
        vec![cal_src],
    )
    .unwrap();
    // 2027-08-15 is a Sunday -> rolls to preceding business day Friday 2027-08-13 at 12:00:00 America/Chicago!
    let sep_2027 = nom_rule
        .for_month(Month::new(2027, 9).unwrap(), &cal_reg, &zones)
        .unwrap();
    assert_eq!(sep_2027.adjusted().date(), d(2027, 8, 13));
    assert_eq!(sep_2027.adjusted().date().weekday().iso_number(), 5); // Friday!
    assert_eq!(sep_2027.local_tz(), "America/Chicago");
}

#[test]
fn ka_liq_05_linefill_lots_custody_exit_and_idempotency() {
    // 1. 23.25-inch ID -> 2,772.6 bbl/mi and 100 mi -> 277,262 bbl (R5-sims c08_linefill_lots.py)!
    let id_in = frac(2_325, 100); // 23.25 in
    let per_mile = pipe_linefill_bbl_per_mile_exact(id_in).unwrap();
    assert_eq!(format_rat_scaled(per_mile, 1).unwrap(), "2772.6");
    let total_bbl = pipe_linefill_whole_bbl(id_in, r(100)).unwrap();
    assert_eq!(total_bbl, 277_262);

    // 2. Mixed-title 40% shipper / 45% carrier / 15% JV = 110,905 + 124,768 + 41,589 = 277,262 bbl!
    //    Carrier-custodied shipper lot MUST stay in shipper's title column (C-08)!
    let lots = vec![
        LinefillLot {
            lot_id: "lot_ship_40".into(),
            owner: TitleOwner::Shipper("SHIP-ALPHA".into()),
            custodian: "CARRIER-MAIN".into(), // carrier holds custody, shipper retains title!
            quantity_bbl: r(110_905),
            basis: LiqBasis::Gsv60F,
            grade: "WCS".into(),
            funded_by: "SHIP-ALPHA".into(),
            accounting_policy: "shipper_inventory_at_cost".into(),
            tariff_clause: "TRF-LIQ-LF-ITEM-18".into(),
            tariff_cap_bbl: Some(r(120_000)),
            return_obligation: None,
            rate_base_treatment_asserted: false,
            booked_as_carrier_revenue: false,
        },
        LinefillLot {
            lot_id: "lot_carr_45".into(),
            owner: TitleOwner::Carrier("CARRIER-MAIN".into()),
            custodian: "CARRIER-MAIN".into(),
            quantity_bbl: r(124_768),
            basis: LiqBasis::Gsv60F,
            grade: "WCS".into(),
            funded_by: "CARRIER-MAIN".into(),
            accounting_policy: "carrier_linefill_non_ratebase_unasserted".into(),
            tariff_clause: "TRF-LIQ-LF-ITEM-18".into(),
            tariff_cap_bbl: None,
            return_obligation: None,
            rate_base_treatment_asserted: false,
            booked_as_carrier_revenue: false,
        },
        LinefillLot {
            lot_id: "lot_jv_15".into(),
            owner: TitleOwner::JointVenture("JV-CO-OWN".into()),
            custodian: "CARRIER-MAIN".into(),
            quantity_bbl: r(41_589),
            basis: LiqBasis::Gsv60F,
            grade: "WCS".into(),
            funded_by: "JV-CO-OWN".into(),
            accounting_policy: "jv_proportional_inventory".into(),
            tariff_clause: "TRF-LIQ-LF-ITEM-18".into(),
            tariff_cap_bbl: None,
            return_obligation: None,
            rate_base_treatment_asserted: false,
            booked_as_carrier_revenue: false,
        },
    ];
    let mut rec = LinefillRecord::build_validated(
        "SEG-MAIN-100",
        LiqBasis::Gsv60F,
        r(total_bbl),
        Rational::ZERO,
        "working_capital_60_usd_per_bbl_synthetic",
        lots.clone(),
    )
    .unwrap();

    let view = handle_linefill_show(&rec, Some("SHIP-ALPHA")).unwrap();
    assert!(!view.rate_base_treatment_asserted);
    assert_eq!(view.owner_columns["shipper:SHIP-ALPHA"], r(110_905));
    assert_eq!(view.owner_columns["carrier:CARRIER-MAIN"], r(124_768));
    assert_eq!(view.owner_columns["jv:JV-CO-OWN"], r(41_589));
    assert_eq!(view.matching_lots.len(), 1);
    assert_eq!(view.matching_lots[0].custodian, "CARRIER-MAIN");

    // 3. Shipper exit creates a 110,905 bbl return obligation + replacement need; replay is idempotent!
    let obs1 = rec
        .process_shipper_exit("SHIP-ALPHA", d(2027, 9, 30), "TRF-LIQ-LF-ITEM-18(e)")
        .unwrap();
    assert_eq!(obs1.len(), 1);
    assert_eq!(obs1[0].quantity_bbl, r(110_905));
    assert_eq!(obs1[0].replacement_needed_bbl, r(110_905));
    assert_eq!(obs1[0].state, ReturnObligationState::OpenDue);
    let dig_after_first = rec.digest;

    let obs2 = rec
        .process_shipper_exit("SHIP-ALPHA", d(2027, 9, 30), "TRF-LIQ-LF-ITEM-18(e)")
        .unwrap();
    assert_eq!(obs1, obs2, "replaying shipper exit must preserve obligation idempotently");
    assert_eq!(rec.digest, dig_after_first);

    // 4. Tank working capacity = shell - heel (`tnk_`, OPEN-LIQ-3)
    let tnk = Tank::new(
        "tnk_cushing_01",
        "CUSHING",
        r(500_000),
        r(40_000),
        BTreeMap::from([("SHIP-ALPHA".into(), r(200_000))]),
        "breakout_unbundled_service",
    )
    .unwrap();
    assert_eq!(tnk.working_capacity_bbl, r(460_000));
}

#[test]
fn property_and_metamorphic_invariants() {
    let m = Month::new(2027, 3).unwrap();
    let rule = ApportionmentRule::enbridge_nd(25, 1_000, "ENBRIDGE-ND-ITEM-14").unwrap();
    let cap = r(100_000);
    let noms = vec![
        mk_nom("lnm_a", "S-A", m, r(55_000), &["SEG-1"]),
        mk_nom("lnm_b", "S-B", m, r(45_000), &["SEG-1"]),
        mk_nom("lnm_c", "S-C", m, r(40_000), &["SEG-1"]),
        mk_nom("lnm_d", "S-D", m, r(4_000), &["SEG-1"]),
        mk_nom("lnm_e", "S-E", m, r(1_500), &["SEG-1"]),
    ];
    let hists = BTreeMap::from([
        ("S-A".into(), mk_hist("S-A", ShipperStatus::Regular, r(50_000))),
        ("S-B".into(), mk_hist("S-B", ShipperStatus::Regular, r(30_000))),
        ("S-C".into(), mk_hist("S-C", ShipperStatus::Regular, r(20_000))),
    ]);

    let base = apportion_segment("SEG-1", m, cap, &rule, &noms, &hists).unwrap();
    // 1. Bounds: Σ a_s <= C_m, every award <= nomination, no new shipper exceeds kappa * C_m
    assert!(cmp_rat(base.total_awarded, cap).unwrap() != Ordering::Greater);
    let max_new = rule.kappa.checked_mul(cap).unwrap();
    for (sid, alloc) in &base.allocations {
        assert!(cmp_rat(alloc.awarded_volume, alloc.verified_volume).unwrap() != Ordering::Greater);
        if alloc.effective_status == ShipperStatus::New {
            assert!(
                cmp_rat(alloc.awarded_volume, max_new).unwrap() != Ordering::Greater,
                "new shipper {sid} exceeded kappa * C_m"
            );
        }
        assert!(!alloc.clause_citation.is_empty());
    }
    assert!(base.identity_swap_self_check_passed);

    // 2. Monotonicity: raising S-B's history never lowers S-B's regular award
    let mut hists_raised = hists.clone();
    hists_raised.get_mut("S-B").unwrap().shipments = r(60_000);
    let raised = apportion_segment("SEG-1", m, cap, &rule, &noms, &hists_raised).unwrap();
    assert!(
        cmp_rat(
            raised.allocations["S-B"].awarded_volume,
            base.allocations["S-B"].awarded_volume
        )
        .unwrap()
            != Ordering::Less
    );

    // 3. Exact scaling invariance: scaling every nomination AND C_m by 3/2 (histories unchanged)
    //    scales EVERY award by 3/2 EXACTLY!
    let k = frac(3, 2);
    let scaled_noms: Vec<LiquidsNomination> = noms
        .iter()
        .map(|n| {
            let mut c = n.clone();
            c.submitted_volume = c.submitted_volume.checked_mul(k).unwrap();
            c.verified_volume = c.verified_volume.map(|v| v.checked_mul(k).unwrap());
            c
        })
        .collect();
    let scaled = apportion_segment("SEG-1", m, cap.checked_mul(k).unwrap(), &rule, &scaled_noms, &hists).unwrap();
    for (sid, alloc) in &base.allocations {
        assert_eq!(
            scaled.allocations[sid].awarded_volume,
            alloc.awarded_volume.checked_mul(k).unwrap()
        );
    }

    // 4. Permutation invariance: reversing nomination order produces identical awards & digest!
    let mut rev_noms = noms.clone();
    rev_noms.reverse();
    let rev = apportion_segment("SEG-1", m, cap, &rule, &rev_noms, &hists).unwrap();
    assert_eq!(rev.digest, base.digest);
    assert_eq!(rev.allocations, base.allocations);

    // 5. Quality-bank blend-vs-money separation: raising price differential leaves PhysicalBlend bit-identical!
    let (reg, b_bbl, b_kg, b_dens, rounding) = batch_unit_registry();
    let tenders = vec![
        QualityTender::from_bbl_density_sulfur(
            "A", "a1", None, r(1_000), r(800), Rational::ZERO, LiqBasis::Gsv60F,
            b_bbl.clone(), b_kg.clone(), b_dens.clone(), &reg,
        ).unwrap(),
        QualityTender::from_bbl_density_sulfur(
            "B", "b1", None, r(1_000), r(1_000), frac(2, 100), LiqBasis::Gsv60F,
            b_bbl.clone(), b_kg, b_dens, &reg,
        ).unwrap(),
    ];
    let s_low = QualitySchedule::LinearSulfur {
        tariff_clause: "QB-1".into(),
        ccy: Ccy::Usd,
        billing_basis: BillingBasis::PerBarrel { basis: b_bbl.clone() },
        dollars_per_1pct_sulfur: frac(-1, 2),
    };
    let s_high = QualitySchedule::LinearSulfur {
        tariff_clause: "QB-1".into(),
        ccy: Ccy::Usd,
        billing_basis: BillingBasis::PerBarrel { basis: b_bbl },
        dollars_per_1pct_sulfur: r(-5), // 10x steeper price slope!
    };
    let decl = ZeroSumDeclaration::CitedResidualKey {
        residual_key: "RES-1".into(),
        tariff_clause: "QB-1(d)".into(),
    };
    let q_low = settle_quality_bank("NM2027-03", &tenders, &s_low, decl.clone(), &rounding).unwrap();
    let q_high = settle_quality_bank("NM2027-03", &tenders, &s_high, decl, &rounding).unwrap();
    assert_eq!(q_low.physical_blend, q_high.physical_blend);
    assert_ne!(q_low.sum_qb_money, q_high.sum_qb_money);
}

#[test]
fn negative_all_twelve_refusal_codes() {
    let (reg, b_bbl, b_kg, b_dens, rounding) = batch_unit_registry();
    let m = Month::new(2027, 3).unwrap();
    let rule = ApportionmentRule::enbridge_nd(25, 1_000, "ENBRIDGE-ND-ITEM-14").unwrap();

    // 102 TitleUnbalanced: linefill lots off physical
    let off_lot = LinefillLot {
        lot_id: "lot_off".into(),
        owner: TitleOwner::Carrier("CARRIER".into()),
        custodian: "CARRIER".into(),
        quantity_bbl: r(277_000), // 262 bbl short of 277,262!
        basis: LiqBasis::Gsv60F,
        grade: "WCS".into(),
        funded_by: "CARRIER".into(),
        accounting_policy: "cost".into(),
        tariff_clause: "ITEM-18".into(),
        tariff_cap_bbl: None,
        return_obligation: None,
        rate_base_treatment_asserted: false,
        booked_as_carrier_revenue: false,
    };
    let e102 = LinefillRecord::build_validated(
        "SEG-1", LiqBasis::Gsv60F, r(277_262), Rational::ZERO, "cost", vec![off_lot.clone()],
    ).unwrap_err();
    assert_eq!(e102.refusal_code(), 102);

    // 103 SupportMismatch: gas Cycle on liquids nomination
    let mut bad_cycle_nom = mk_nom("lnm_gas_cyc", "S1", m, r(1_000), &["SEG-1"]);
    bad_cycle_nom.forbidden_gas_cycle = Some(GasCycle::Timely);
    let e103 = admit_tender(&bad_cycle_nom, JurisdictionalBasis::IcaOil, r(10_000), false).unwrap_err();
    assert_eq!(e103.refusal_code(), 103);

    // 154 SegmentMonthUnbalanced: outside meter-uncertainty band refuses; inside band closes!
    let e154 = SegmentMonthBalance::close(
        "SEG-1", "NM2027-03", r(100_000), r(98_000), r(500), r(500), r(250),
    ).unwrap_err(); // residual = 1,000 > 250 -> REF-154!
    assert_eq!(e154.refusal_code(), 154);
    let ok_bal = SegmentMonthBalance::close(
        "SEG-1", "NM2027-03", r(100_000), r(98_800), r(500), r(500), r(250),
    ).unwrap(); // residual = 200 <= 250 -> closes cleanly!
    assert!(ok_bal.closed);

    // 155 QualityBankNotNetting: nonlinear bank with no residual key
    let t_a = QualityTender::from_bbl_density_sulfur(
        "A", "a", None, r(1_000), r(800), Rational::ZERO, LiqBasis::Gsv60F,
        b_bbl.clone(), b_kg.clone(), b_dens.clone(), &reg,
    ).unwrap();
    let t_b = QualityTender::from_bbl_density_sulfur(
        "B", "b", None, r(1_000), r(1_000), frac(2, 100), LiqBasis::Gsv60F,
        b_bbl.clone(), b_kg.clone(), b_dens, &reg,
    ).unwrap();
    let nl = QualitySchedule::NonlinearTieredSulfur {
        tariff_clause: "QB-NL".into(),
        ccy: Ccy::Usd,
        billing_basis: BillingBasis::PerBarrel { basis: b_bbl.clone() },
        base_dollars_per_1pct: frac(-1, 2),
        threshold_pct: r(1),
        excess_quadratic_dollars_per_pct2: r(-1),
    };
    let e155 = settle_quality_bank("NM2027-03", &[t_a.clone(), t_b.clone()], &nl, ZeroSumDeclaration::Undeclared, &rounding).unwrap_err();
    assert_eq!(e155.refusal_code(), 155);

    // 158 ApportionedAboveCapacity: over-capacity proposed awards
    let nom = mk_nom("lnm_1", "S1", m, r(200), &["SEG-1"]);
    let h = BTreeMap::from([("S1".into(), mk_hist("S1", ShipperStatus::Regular, r(200)))]);
    let e158 = verify_filed_apportionment(
        "SEG-1", m, r(100), &rule, std::slice::from_ref(&nom), &h,
        &BTreeMap::from([("S1".into(), r(120))]), Some("ITEM-14"),
    ).unwrap_err();
    assert_eq!(e158.refusal_code(), 158);

    // 182 CurrencyMismatch: kg x $/bbl
    let p_bbl = Price::new(Ccy::Usd, 50, 2, KindAndBasis { kind: "liq_volume", basis: b_bbl }).unwrap();
    let m_kg = Mass::new(100, 0, 0, 3, b_kg, &reg).unwrap();
    let e182 = quote_mass_against_price(&p_bbl, &m_kg, &rounding).unwrap_err();
    assert_eq!(e182.refusal_code(), 182);

    // 760 ProrationNotFiled: hand-edited allocation disagreeing with filed rule
    let e760 = verify_filed_apportionment(
        "SEG-1", m, r(100), &rule, std::slice::from_ref(&nom), &h,
        &BTreeMap::from([("S1".into(), r(50))]), Some("ITEM-14"),
    ).unwrap_err();
    assert_eq!(e760.refusal_code(), 760);

    // 761 TenderRefused: feasible, creditworthy, in-spec tender refused when capacity available
    let e761 = admit_tender(&nom, JurisdictionalBasis::IcaOil, r(100), true).unwrap_err();
    assert_eq!(e761.refusal_code(), 761);

    // 763 BatchBelowMinimum
    let spec = SegmentFlowSpec {
        segment_id: "SEG-1".into(), basis: LiqBasis::Gsv60F, length: r(10),
        area_vol_per_len: r(100), flow_rate_vol_per_time: r(100),
        time_unit: "hours".into(), seconds_per_time_unit: 3_600,
    };
    let cyc = Cycle {
        cycle_id: "cyc_01".into(), segment_id: "SEG-1".into(), period: "NM2027-03".into(),
        grade_sequence: vec!["WCS".into()], minimum_batch_sizes_bbl: BTreeMap::from([("WCS".into(), r(10_000))]),
    };
    let b_small = Batch {
        batch_id: "btch_small".into(), shipper_id: "S1".into(), grade: "WCS".into(),
        volume_bbl: r(500), basis: LiqBasis::Gsv60F, origin: "O".into(), destination: "D".into(),
        tender_time_unix_secs: 0, sequence_position: 1, head_mile: Rational::ZERO,
        tail_mile: Rational::ZERO, delivery_time_unix_secs: None,
        delivery_ticket_legal_fact_id: None, tracking_evidence_class: "ModelledSynthetic".into(),
    };
    let e763 = sequence_cycle(cyc, &[b_small], &spec).unwrap_err();
    assert_eq!(e763.refusal_code(), 763);

    // 764 LinefillBeyondTariff (excess cap AND OPEN-LIQ-4 rate-base assertion)
    let mut excess_lot = off_lot.clone();
    excess_lot.quantity_bbl = r(277_262);
    excess_lot.tariff_cap_bbl = Some(r(200_000));
    let e764_cap = LinefillRecord::build_validated(
        "SEG-1", LiqBasis::Gsv60F, r(277_262), Rational::ZERO, "cost", vec![excess_lot],
    ).unwrap_err();
    assert_eq!(e764_cap.refusal_code(), 764);

    let mut rb_lot = off_lot;
    rb_lot.quantity_bbl = r(277_262);
    rb_lot.rate_base_treatment_asserted = true;
    let e764_rb = LinefillRecord::build_validated(
        "SEG-1", LiqBasis::Gsv60F, r(277_262), Rational::ZERO, "cost", vec![rb_lot],
    ).unwrap_err();
    assert_eq!(e764_rb.refusal_code(), 764);

    // 765 QualityBankMethodUnfiled
    let e765 = settle_quality_bank(
        "NM2027-03", &[t_a, t_b], &QualitySchedule::UnfiledMethod { reason: "ad-hoc".into() },
        ZeroSumDeclaration::Undeclared, &rounding,
    ).unwrap_err();
    assert_eq!(e765.refusal_code(), 765);

    // 767 MovementNotOnFile (unfiled rate AND INV-LIQ-06 ICA-oil on CER service)
    let mut no_rate = nom.clone();
    no_rate.rate_on_file = false;
    let e767_rate = admit_tender(&no_rate, JurisdictionalBasis::IcaOil, r(100), false).unwrap_err();
    assert_eq!(e767_rate.refusal_code(), 767);
    let e767_cer = admit_tender(&nom, JurisdictionalBasis::CerOil, r(100), false).unwrap_err();
    assert_eq!(e767_cer.refusal_code(), 767);
}

#[test]
fn golden_fixture_parity() {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/batch/bd161_golden.json");
    let raw = std::fs::read(&p).unwrap_or_else(|e| panic!("read {}: {e}", p.display()));
    let root = json::parse(&raw).expect("parse bd161_golden.json");
    assert_eq!(root.get("bead").and_then(JsonValue::as_str), Some("BD-161"));
    assert_eq!(
        root.get("ka_liq_05_linefill_lots")
            .and_then(|v| v.get("expected_total_whole_bbl"))
            .and_then(|v| match v {
                JsonValue::Number(s) => s.parse::<i128>().ok(),
                _ => None,
            }),
        Some(pipe_linefill_whole_bbl(frac(2_325, 100), r(100)).unwrap())
    );
}
