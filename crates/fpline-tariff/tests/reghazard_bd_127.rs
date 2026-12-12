//! `BD-127` unit, property, metamorphic, mutant-detection, golden, and negative tests
//! for `fpline_tariff::reghazard`:
//! - `settlement_without_comeback_refuses_151`
//! - `settlement_with_comeback_loads`
//! - `sec4_case_has_exposure`
//! - `sec5_case_prospective`
//! - `moratorium_scoped`
//! - `moratorium_unresolved_scope`
//! - `owner_filing_is_marker`
//! - `xexcess_unknown_without_ka_rb_gas`
//! - `ror_not_in_xexcess`
//! - `hazard_interval_not_point`
//! - `screen_only_inherited`
//! - property & metamorphic: moratorium monotonicity, owner-filing invariance, lineage consolidation
//! - negative: `151 OrphanRight`, `221 VintageUnspecified`, `601 SealedTruthAccess`, structural mutants
#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use fpline_core::hash::hash;
use fpline_tariff::{
    CauseParams, ComebackPositionEvent, CosShadowQualification, ExcessReturnInput,
    HazardVintagePolicy, HazardCause, HazardInterval, HazardModelParams, HazardRunRequest,
    HazardWorldBoundary, MoratoriumScope, OperativeRoute, RateCaseKind, RateCaseRecord,
    RateCaseState, RateEventCalendar, RefundExposureClaim, RefundExposureKind, RegHazardError,
    RegHazardEvidenceClass, RetroactivityKind, ReturnOnRateBaseFeature, ShipperConcentrationInput,
    StateTransitionRecord, evaluate_reg_hazard, load_calendar_from_json,
    validate_m1_evidence_class_uncalibrated, validate_no_owner_filing_in_hazard_events,
    validate_no_ror_swap_into_xexcess,
};
use fpline_time::CivilDate;

fn d(y: i32, m: u8, day: u8) -> CivilDate {
    CivilDate::new(y, m, day).expect("valid date")
}

fn load_golden_calendar() -> RateEventCalendar {
    let p = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/tariff/reghazard/calendar_bd127.json");
    let raw = std::fs::read(&p).unwrap_or_else(|e| panic!("read {}: {e}", p.display()));
    load_calendar_from_json(&raw).expect("golden BD-127 calendar must load cleanly")
}

fn base_request(cid: &str, sys: &str, as_of: CivilDate) -> HazardRunRequest {
    HazardRunRequest {
        pipeline_cid: cid.into(),
        system_key: sys.into(),
        anchor_id: "anc_0000000000000001".into(),
        as_effective: as_of,
        as_known: as_of,
        horizon_label: "5y".into(),
        evaluating_party: None,
        excess_return: ExcessReturnInput::Unknown {
            reason: "KA-RB-GAS pending (BD-119)".into(),
        },
        ror_feature: ReturnOnRateBaseFeature {
            ror_low_bps: Some(980),
            ror_high_bps: Some(1_050),
            same_basis_benchmark_bps: None,
            basis_label: "total_capital_ror_page700".into(),
        },
        shipper_concentration: ShipperConcentrationInput {
            deduplicated_hhi_bps: Some(2_500),
            protest_count: 1,
            deduplicated_rights_only: true,
        },
        cos_shadow_qualification: CosShadowQualification::UnqualifiedScreenOnly,
        available_filing_vintages: vec!["FY2025-v1".into()],
        vintage_policy: HazardVintagePolicy::Unspecified,
        world_boundary: HazardWorldBoundary::ShadowOrLive,
        competing_precedence_lpr: None,
        params: HazardModelParams::m1_elicited_default(),
    }
}

fn settlement_case(with_comeback: bool, mor: Option<MoratoriumScope>) -> RateCaseRecord {
    let lf = "lf_test_settle_01";
    let rc = "RC-TEST-SETTLE-01";
    RateCaseRecord {
        case_id: rc.into(),
        legal_fact_id: lf.into(),
        pipeline_cid: "C000999".into(),
        system_key: "SYS-TEST".into(),
        docket: "RP25-999-000".into(),
        consolidated_dockets: vec![],
        lineage_id: "lin_test_settle".into(),
        kind: RateCaseKind::Settlement,
        test_period: None,
        filed_cos_cents: None,
        states: vec![StateTransitionRecord {
            state: RateCaseState::Settled {
                moratorium_until: d(2028, 1, 1),
            },
            effective_from: d(2025, 1, 1),
            effective_to: Some(d(2028, 1, 1)),
            known_at: d(2025, 1, 1),
            legal_status: "Final".into(),
            source_citation: "test-settlement-order".into(),
        }],
        moratorium: mor,
        comeback_pev: with_comeback.then(|| ComebackPositionEvent {
            event_id: "pev_test_comeback_20280101".into(),
            right_id: "rgt_test_settle".into(),
            system_key: "SYS-TEST".into(),
            legal_fact_id: lf.into(),
            legal_fact_digest: hash(b"test-settle-lf"),
            moratorium_end_date: d(2028, 1, 1),
            comeback_date: d(2028, 1, 1),
            opens_red: true,
            elibrary_accession: "20250101-3001".into(),
            available_at_unix_secs: 1_735_689_600,
        }),
        exposure: Some(
            RefundExposureClaim::new_prospective_only(
                "rfd_test_settle_01",
                rc,
                lf,
                "RP25-999-000",
                Some(d(2025, 1, 1)),
                "Final",
                "anc_0000000000000001",
            )
            .unwrap(),
        ),
        is_owner_action: false,
        operative_route: Some(OperativeRoute::CommissionOrder),
        recorded_roe_bps: None,
    }
}

#[test]
fn settlement_without_comeback_refuses_151() {
    let bad = settlement_case(false, None);
    let err = RateEventCalendar::load(vec![bad], vec![]).unwrap_err();
    assert_eq!(err.refusal_code(), Some(151));
    assert_eq!(err.refusal_title(), "OrphanRight");
    assert_eq!(err.exit_code(), 3);
    assert!(matches!(err, RegHazardError::OrphanRight { .. }));
}

#[test]
fn settlement_with_comeback_loads() {
    let ok = settlement_case(true, None);
    let cal = RateEventCalendar::load(vec![ok], vec![]).unwrap();
    assert_eq!(cal.comeback_events().len(), 1);
    assert_eq!(
        cal.comeback_events()[0].event_id,
        "pev_test_comeback_20280101"
    );

    // Also verify missing exposure claim fails completeness check with non-151 error!
    let mut no_exp = settlement_case(true, None);
    no_exp.exposure = None;
    let err = RateEventCalendar::load(vec![no_exp], vec![]).unwrap_err();
    assert_eq!(err.refusal_code(), None);
    assert!(matches!(err, RegHazardError::MissingExposureClaim { .. }));
}

#[test]
fn sec4_case_has_exposure() {
    let cal = load_golden_calendar();
    let exp = cal
        .exposure_for("lf_sys_gas_1_rp23_0001")
        .expect("SYS-GAS-1 §4 case must expose RefundExposureClaim");
    assert_eq!(
        exp.retroactivity,
        RetroactivityKind::SubjectToRefundWithInterest
    );
    match &exp.kind {
        RefundExposureKind::SubjectToRefundRange {
            collected_rate_cents_per_dth,
            r_final_low_cents_per_dth,
            r_final_high_cents_per_dth,
            billing_determinants_dth,
            exposure_low_cents,
            exposure_high_cents,
            currency,
        } => {
            assert_eq!(*collected_rate_cents_per_dth, 92);
            assert_eq!(*r_final_low_cents_per_dth, 78);
            assert_eq!(*r_final_high_cents_per_dth, 86);
            assert_eq!(*billing_determinants_dth, 50_000_000);
            // (92 - 86) * 50_000_000 = 300_000_000 cents; (92 - 78) * 50_000_000 = 700_000_000 cents
            assert_eq!(*exposure_low_cents, 300_000_000);
            assert_eq!(*exposure_high_cents, 700_000_000);
            assert_eq!(currency, "USD");
        }
        other => panic!("expected SubjectToRefundRange for §4 case, got {other:?}"),
    }
}

#[test]
fn sec5_case_prospective() {
    let cal = load_golden_calendar();
    for lf in [
        "lf_rp16_299_sec5",
        "lf_rp16_300_sec5",
        "lf_rp16_301_sec5",
        "lf_rp16_302_sec5",
        "lf_synth_sec5_01",
    ] {
        let exp = cal
            .exposure_for(lf)
            .unwrap_or_else(|| panic!("missing exposure for {lf}"));
        assert_eq!(exp.retroactivity, RetroactivityKind::ProspectiveOnly);
        assert_eq!(exp.max_retroactive_refund_cents(), Some(0));
        assert!(matches!(exp.kind, RefundExposureKind::ProspectiveOnly { .. }));
    }

    // Attempting to attach retroactive SubjectToRefundRange to a §5 case MUST fail structurally!
    let mut bad_sec5 = cal.get_case("RC-SYNTH-SEC5-01").unwrap().clone();
    bad_sec5.exposure = Some(
        RefundExposureClaim::new_section4_exposure(
            "rfd_bad_sec5",
            &bad_sec5.case_id,
            &bad_sec5.legal_fact_id,
            &bad_sec5.docket,
            100,
            80,
            90,
            1_000,
            "Pending",
            false,
            "anc_0000000000000001",
        )
        .unwrap(),
    );
    let err = RateEventCalendar::load(vec![bad_sec5], vec![]).unwrap_err();
    assert!(matches!(
        err,
        RegHazardError::StructuralViolation {
            rule: "NGA_SEC5_PROSPECTIVE_ONLY",
            ..
        }
    ));
}

#[test]
fn moratorium_scoped() {
    // Provision bars shipper complaints by `party_alpha` ONLY -> leaves CommissionAction and
    // ExogenousRegimeChange unmasked, AND leaves non-signatory `party_beta` unmasked!
    let mor = MoratoriumScope {
        provision_citation: "RP25-999 Art. IV".into(),
        barred_causes: BTreeSet::from([HazardCause::ShipperComplaint]),
        barred_parties: BTreeSet::from(["party_alpha".into()]),
        all_parties_barred: false,
        effective_from: d(2025, 1, 1),
        effective_until: d(2028, 1, 1),
        scope_resolved: true,
        unresolved_reason: None,
    };
    let cal = RateEventCalendar::load(vec![settlement_case(true, Some(mor))], vec![]).unwrap();

    // Signatory party_alpha inside interval: ShipperComplaint masked (M=1), other 2 causes unmasked (M=0)!
    let mut req_alpha = base_request("C000999", "SYS-TEST", d(2026, 6, 1));
    req_alpha.evaluating_party = Some("party_alpha".into());
    let out_alpha = evaluate_reg_hazard(&cal, &req_alpha).unwrap();
    assert_eq!(out_alpha.by_cause[&HazardCause::ShipperComplaint].moratorium_mask_m, 1);
    assert_eq!(
        out_alpha.by_cause[&HazardCause::ShipperComplaint]
            .lambda_interval
            .high_per_year_e8,
        0
    );
    assert_eq!(out_alpha.by_cause[&HazardCause::CommissionAction].moratorium_mask_m, 0);
    assert!(
        out_alpha.by_cause[&HazardCause::CommissionAction]
            .lambda_interval
            .low_per_year_e8
            > 0
    );
    assert_eq!(
        out_alpha.by_cause[&HazardCause::ExogenousRegimeChange].moratorium_mask_m,
        0
    );

    // Non-signatory party_beta inside interval: ShipperComplaint NOT masked (M=0)!
    let mut req_beta = base_request("C000999", "SYS-TEST", d(2026, 6, 1));
    req_beta.evaluating_party = Some("party_beta".into());
    let out_beta = evaluate_reg_hazard(&cal, &req_beta).unwrap();
    assert_eq!(out_beta.by_cause[&HazardCause::ShipperComplaint].moratorium_mask_m, 0);
    assert!(
        out_beta.by_cause[&HazardCause::ShipperComplaint]
            .lambda_interval
            .low_per_year_e8
            > 0
    );

    // After moratorium end (2028-01-01): party_alpha is no longer masked!
    let mut req_after = base_request("C000999", "SYS-TEST", d(2028, 1, 1));
    req_after.evaluating_party = Some("party_alpha".into());
    let out_after = evaluate_reg_hazard(&cal, &req_after).unwrap();
    assert_eq!(out_after.by_cause[&HazardCause::ShipperComplaint].moratorium_mask_m, 0);
}

#[test]
fn moratorium_unresolved_scope() {
    let mor = MoratoriumScope {
        provision_citation: "RP25-999 Art. IV (ambiguous carve-out)".into(),
        barred_causes: BTreeSet::from([HazardCause::ShipperComplaint]),
        barred_parties: BTreeSet::new(),
        all_parties_barred: true,
        effective_from: d(2025, 1, 1),
        effective_until: d(2028, 1, 1),
        scope_resolved: false,
        unresolved_reason: Some("settlement text omits whether affiliate complaints are barred".into()),
    };
    let cal = RateEventCalendar::load(vec![settlement_case(true, Some(mor))], vec![]).unwrap();
    let req = base_request("C000999", "SYS-TEST", d(2026, 6, 1));
    let out = evaluate_reg_hazard(&cal, &req).unwrap();
    for cause in HazardCause::ALL {
        assert_eq!(
            out.by_cause[&cause].moratorium_mask_m, 0,
            "unresolved moratorium scope MUST NEVER mask cause {cause:?}"
        );
    }
    assert!(out
        .moratorium_evaluations
        .iter()
        .any(|e| e.status == "unresolved" && !e.masked && e.unresolved_reason.is_some()));
}

#[test]
fn owner_filing_is_marker() {
    let cal = load_golden_calendar();
    let req = base_request("C000118", "SYS-GAS-1", d(2024, 6, 1));
    let out = evaluate_reg_hazard(&cal, &req).unwrap();
    assert_eq!(out.owner_intervention_markers.len(), 1);
    let m = &out.owner_intervention_markers[0];
    assert_eq!(m.case_id, "RC-SYS-GAS-1-RP23-0001");
    assert!(m.censors_hazard_window);
    assert!(!m.counted_as_hazard_event);

    // Structural mutant detector catches any attempt to count a §4 filing as a hazard event (C-16)!
    let err = validate_no_owner_filing_in_hazard_events(&[
        RateCaseKind::Section5,
        RateCaseKind::Section4,
    ])
    .unwrap_err();
    assert!(matches!(
        err,
        RegHazardError::StructuralViolation {
            rule: "R5-EXT1-C16",
            ..
        }
    ));
}

#[test]
fn xexcess_unknown_without_ka_rb_gas() {
    let cal = load_golden_calendar();
    let req = base_request("C000118", "SYS-GAS-1", d(2025, 1, 1));
    let out = evaluate_reg_hazard(&cal, &req).unwrap();
    assert!(out.x_excess_status.starts_with("unknown:"));

    // Admitted KA-RB-GAS equity return raises λ monotonically over unknown (0 excess).
    let mut req_admitted = req.clone();
    req_admitted.excess_return = ExcessReturnInput::AdmittedKaRbGas {
        earned_equity_return_bps: 1_500, // 15%
        roe_allowed_bps: 1_000,          // 10% -> +5% excess
        ka_rb_gas_gate_record_id: "gtr_ka_rb_gas_0001".into(),
    };
    let out_admitted = evaluate_reg_hazard(&cal, &req_admitted).unwrap();
    assert!(out_admitted.x_excess_status.starts_with("admitted_ka_rb_gas:gtr_ka_rb_gas_0001"));
    assert!(
        out_admitted.lambda_total_interval.low_per_year_e8
            > out.lambda_total_interval.low_per_year_e8
    );
}

#[test]
fn ror_not_in_xexcess() {
    // P3d identity case: Rate Base 100, Equity 50, Operating Income 10, Debt return 2.5
    // -> ReturnOnRateBase = 10% (1000 bps) vs EarnedEquityReturn = 15% (1500 bps).
    // Swapping total-capital ROR into x_excess MUST be rejected structurally (C-11)!
    let swapped = ExcessReturnInput::TotalCapitalRorProxyRejected { ror_bps: 1_000 };
    let err = validate_no_ror_swap_into_xexcess(&swapped).unwrap_err();
    assert!(matches!(
        err,
        RegHazardError::StructuralViolation {
            rule: "R5-EXT1-C11",
            ..
        }
    ));

    let cal = load_golden_calendar();
    let mut req = base_request("C000118", "SYS-GAS-1", d(2025, 1, 1));
    req.excess_return = swapped;
    let run_err = evaluate_reg_hazard(&cal, &req).unwrap_err();
    assert!(matches!(
        run_err,
        RegHazardError::StructuralViolation {
            rule: "R5-EXT1-C11",
            ..
        }
    ));
}

#[test]
fn hazard_interval_not_point() {
    // Point estimate (low == high > 0) MUST be rejected!
    let err = HazardInterval::new(5_000_000, 5_000_000).unwrap_err();
    assert!(matches!(
        err,
        RegHazardError::StructuralViolation {
            rule: "HAZARD_INTERVAL_NOT_POINT",
            ..
        }
    ));

    // Silent promotion of M1 output to calibrated probability MUST be rejected!
    let promo_err = validate_m1_evidence_class_uncalibrated("Calibrated").unwrap_err();
    assert!(matches!(
        promo_err,
        RegHazardError::StructuralViolation {
            rule: "GATE-TRF-02-M1-UNCALIBRATED",
            ..
        }
    ));

    // Normal output is a strict non-degenerate interval labelled Elicited or ModelledUncalibrated!
    let cal = load_golden_calendar();
    let out = evaluate_reg_hazard(&cal, &base_request("C000118", "SYS-GAS-1", d(2025, 1, 1))).unwrap();
    assert!(out.lambda_total_interval.high_per_year_e8 > out.lambda_total_interval.low_per_year_e8);
    assert_eq!(out.evidence_class, RegHazardEvidenceClass::Elicited);
    // Also verify exp_e8 mathematical reference points (0 -> 1.0, +1 -> e, -1 -> 1/e)!
    assert_eq!(fpline_tariff::exp_e8(0).unwrap(), 100_000_000);
    assert!((fpline_tariff::exp_e8(100_000_000).unwrap() as i64 - 271_828_183).abs() <= 2);
    assert!((fpline_tariff::exp_e8(-100_000_000).unwrap() as i64 - 36_787_944).abs() <= 2);
    assert_eq!(fpline_tariff::format_e8(3_000_000), "0.03000000");
}

#[test]
fn screen_only_inherited() {
    let cal = load_golden_calendar();
    let req_unqual = base_request("C000118", "SYS-GAS-1", d(2025, 1, 1));
    let out_unqual = evaluate_reg_hazard(&cal, &req_unqual).unwrap();
    assert!(out_unqual.screen_only);
    assert!(out_unqual
        .drivers
        .iter()
        .any(|dr| dr.name == "cos_shadow_qualification" && dr.status == "screen-only"));

    // Qualified CosShadow clears screen_only; synthetic company v0 uses explicit synthetic params!
    let mut req_qual = req_unqual;
    req_qual.cos_shadow_qualification = CosShadowQualification::Qualified;
    let out_qual = evaluate_reg_hazard(&cal, &req_qual).unwrap();
    assert!(!out_qual.screen_only);
}

#[test]
fn property_moratorium_monotonicity_owner_invariance_and_lineage_consolidation() {
    // 1. Adding a moratorium NEVER raises any λ_i,c; removing an uncovered cause's mask changes nothing!
    let cal_none = RateEventCalendar::new();
    let mor_ship = MoratoriumScope {
        provision_citation: "Art. IV".into(),
        barred_causes: BTreeSet::from([HazardCause::ShipperComplaint]),
        barred_parties: BTreeSet::new(),
        all_parties_barred: true,
        effective_from: d(2025, 1, 1),
        effective_until: d(2028, 1, 1),
        scope_resolved: true,
        unresolved_reason: None,
    };
    let cal_mor = RateEventCalendar::load(vec![settlement_case(true, Some(mor_ship))], vec![]).unwrap();
    let req = base_request("C000999", "SYS-TEST", d(2026, 6, 1));
    let out_none = evaluate_reg_hazard(&cal_none, &req).unwrap();
    let out_mor = evaluate_reg_hazard(&cal_mor, &req).unwrap();
    for cause in HazardCause::ALL {
        assert!(
            out_mor.by_cause[&cause].lambda_interval.low_per_year_e8
                <= out_none.by_cause[&cause].lambda_interval.low_per_year_e8
        );
        assert!(
            out_mor.by_cause[&cause].lambda_interval.high_per_year_e8
                <= out_none.by_cause[&cause].lambda_interval.high_per_year_e8
        );
    }
    // Uncovered causes (CommissionAction, ExogenousRegimeChange) are bitwise identical!
    assert_eq!(
        out_mor.by_cause[&HazardCause::CommissionAction].lambda_interval,
        out_none.by_cause[&HazardCause::CommissionAction].lambda_interval
    );
    assert_eq!(
        out_mor.by_cause[&HazardCause::ExogenousRegimeChange].lambda_interval,
        out_none.by_cause[&HazardCause::ExogenousRegimeChange].lambda_interval
    );

    // 2. Inserting an owner §4 filing changes NO λ₀,c and NO β, only z_i(t) and censoring!
    let mut params_zero_z = HazardModelParams::m1_elicited_default();
    for p in params_zero_z.by_cause.values_mut() {
        p.beta_regime_z_bps = 0;
    }
    let cal_golden = load_golden_calendar();
    let mut req_owner = base_request("C000118", "SYS-GAS-1", d(2024, 6, 1));
    req_owner.params = params_zero_z.clone();
    let mut req_empty = base_request("C000118", "SYS-GAS-1", d(2024, 6, 1));
    req_empty.params = params_zero_z;
    let out_with_owner = evaluate_reg_hazard(&cal_golden, &req_owner).unwrap();
    let out_without_owner = evaluate_reg_hazard(&cal_none, &req_empty).unwrap();
    assert_eq!(
        out_with_owner.lambda_total_interval,
        out_without_owner.lambda_total_interval
    );
    assert_eq!(out_with_owner.owner_intervention_markers.len(), 1);
    assert!(out_with_owner.owner_intervention_markers[0].censors_hazard_window);

    // 3. Consolidated dockets in one lineage (RP27-9001 + RP27-9002 on SYS-SYNTH-01) produce
    //    ONE competing-event lineage (consolidated_reset_count == 1) and report both OPEN-TRF-4 orders!
    let mut req_synth = base_request("C900001", "SYS-SYNTH-01", d(2027, 6, 1));
    req_synth.params = HazardModelParams::synthetic_company_v0();
    req_synth.world_boundary = HazardWorldBoundary::GymActorVisible;
    req_synth.evaluating_party = Some("party_alpha_shipper".into());
    let out_synth = evaluate_reg_hazard(&cal_golden, &req_synth).unwrap();
    assert_eq!(out_synth.competing_event_lineages.len(), 1);
    assert_eq!(out_synth.competing_event_lineages[0].consolidated_reset_count, 1);
    assert_eq!(out_synth.competing_event_lineages[0].reported_orders.len(), 2);
    assert_eq!(out_synth.distinct_lineage_count, 2); // 1 competing lineage + 1 settlement lineage (3 cases -> 2 lineages!)
    // Moratorium on SYS-SYNTH-01 bars ShipperComplaint for party_alpha_shipper!
    assert_eq!(
        out_synth.by_cause[&HazardCause::ShipperComplaint].moratorium_mask_m,
        1
    );
    assert_eq!(
        out_synth.by_cause[&HazardCause::CommissionAction].moratorium_mask_m,
        0
    );
}

#[test]
fn negative_vintage_unspecified_221_and_sealed_truth_601_and_golden_replay_determinism() {
    let cal = load_golden_calendar();

    // 1. Multi-vintage input with HazardVintagePolicy::Unspecified -> FPLINE-REF-221 VintageUnspecified!
    let mut req_221 = base_request("C000118", "SYS-GAS-1", d(2025, 1, 1));
    req_221.available_filing_vintages = vec!["FY2025-v1".into(), "FY2025-v2".into()];
    req_221.vintage_policy = HazardVintagePolicy::Unspecified;
    let err_221 = evaluate_reg_hazard(&cal, &req_221).unwrap_err();
    assert_eq!(err_221.refusal_code(), Some(221));
    assert_eq!(err_221.refusal_title(), "VintageUnspecified");
    assert_eq!(err_221.exit_code(), 3);

    // Replaying same anchor with explicit policy succeeds and is bit-identical across runs!
    req_221.vintage_policy = HazardVintagePolicy::ExplicitVintage("FY2025-v2".into());
    let r1 = evaluate_reg_hazard(&cal, &req_221).unwrap();
    let r2 = evaluate_reg_hazard(&cal, &req_221).unwrap();
    assert_eq!(r1.digest, r2.digest);
    assert_eq!(r1.claim_id, r2.claim_id);
    assert_eq!(r1.selected_filing_vintage.as_deref(), Some("FY2025-v2"));

    // 2. Direct sealed-law read in Gym -> FPLINE-REF-601 SealedTruthAccess (exit 7)!
    let mut req_601 = base_request("C900001", "SYS-SYNTH-01", d(2027, 6, 1));
    req_601.params = HazardModelParams::synthetic_company_v0();
    req_601.world_boundary = HazardWorldBoundary::GymDirectSealedLawRead;
    let err_601 = evaluate_reg_hazard(&cal, &req_601).unwrap_err();
    assert_eq!(err_601.refusal_code(), Some(601));
    assert_eq!(err_601.refusal_title(), "SealedTruthAccess");
    assert_eq!(err_601.exit_code(), 7);

    // 3. Verify golden BD-088 fixtures (SYS-GAS-1 coverage, SYS-GAS-2 settlement/comeback,
    //    NBPL 2024-07-01 comeback, RP16-299..302 calibration entries)!
    assert_eq!(cal.coverage_for("SYS-GAS-1").unwrap().outcome, "none_found");
    let nbpl = cal.get_case("RC-NBPL-RP18-0287").unwrap();
    assert_eq!(nbpl.comeback_pev.as_ref().unwrap().comeback_date, d(2024, 7, 1));
    let rp16_roes: BTreeMap<&str, i64> = ["RC-RP16-299", "RC-RP16-300", "RC-RP16-301", "RC-RP16-302"]
        .into_iter()
        .map(|id| (id, cal.get_case(id).unwrap().recorded_roe_bps.unwrap()))
        .collect();
    assert_eq!(rp16_roes["RC-RP16-299"], 2490);
    assert_eq!(rp16_roes["RC-RP16-302"], 1580);
    // Point-estimate baseline in params is rejected too!
    let mut bad_params_req = base_request("C000118", "SYS-GAS-1", d(2025, 1, 1));
    bad_params_req.params.by_cause.insert(
        HazardCause::ShipperComplaint,
        CauseParams {
            lambda0_low_e8: 3_000_000,
            lambda0_high_e8: 3_000_000,
            beta_excess_bps: 40_000,
            beta_shipper_bps: 6_000,
            beta_regime_z_bps: 2_500,
        },
    );
    assert!(matches!(
        evaluate_reg_hazard(&cal, &bad_params_req),
        Err(RegHazardError::StructuralViolation {
            rule: "HAZARD_INTERVAL_NOT_POINT",
            ..
        })
    ));
}
