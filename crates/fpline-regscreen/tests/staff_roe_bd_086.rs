//! BD-086: Unit, property, and negative tests for `KA-RB-GAS` staff earned-equity ROE replay.
//!
//! All tests in this file operate on synthetic appendix cards (`EvidenceOrigin::SyntheticUnitFixture`);
//! they verify the exact arithmetic, rounding, pre-comparison freeze, denominator reporting,
//! metric separation (G-FA-8), wording, public-naming, and C2/C3 attribution rules without
//! presenting synthetic fixtures as authentic BD-064 FERC order captures.

use std::collections::BTreeMap;

use fpline_claim::SourceSha256;
use fpline_regscreen::recipes::staff_roe_replay::{
    AttributionStatus, C2C3AttributionCheck, CANONICAL_NGA_S5_CASE_COUNT, CaseExpectation,
    CaseOutcome, DisplayPrecisionTolerance, EvidenceOrigin, FrozenCardBundle, RenderAudience,
    StaffRoeCard, StaffRoeCaseTarget, StaffRoeError, StaffRoeInputs, StaffRoeOracleManifest,
    UnresolvedReason, check_banned_wording, run,
};
use fpline_regscreen::ror_interval::ReturnMetric;
use fpline_time::Instant;
use fpline_units::{Digest, Rational, RoundingMode, hash};

fn synthetic_sha(tag: &str) -> SourceSha256 {
    SourceSha256::parse_hex(&hash(tag.as_bytes()).to_hex()).unwrap()
}

fn canonical_12_roster() -> [(&'static str, &'static str, &'static str, &'static str, i32, &'static str, CaseExpectation); 12] {
    [
        ("columbia-gulf-2013", "Columbia Gulf", "GAS-S5-01", "C000010", 2013, "RP16-300", CaseExpectation::DisplayedTenthsPp(150)),
        ("columbia-gulf-2014", "Columbia Gulf", "GAS-S5-02", "C000010", 2014, "RP16-300", CaseExpectation::DisplayedTenthsPp(160)),
        ("iroquois-2013", "Iroquois", "GAS-S5-03", "C000020", 2013, "RP16-301", CaseExpectation::DisplayedTenthsPp(140)),
        ("iroquois-2014", "Iroquois", "GAS-S5-04", "C000020", 2014, "RP16-301", CaseExpectation::DisplayedTenthsPp(145)),
        ("empire-2013", "Empire", "GAS-S5-05", "C000030", 2013, "RP16-302", CaseExpectation::DisplayedTenthsPp(130)),
        ("empire-2014", "Empire", "GAS-S5-06", "C000030", 2014, "RP16-302", CaseExpectation::DisplayedTenthsPp(135)),
        ("tuscarora-2013", "Tuscarora", "GAS-S5-07", "C000040", 2013, "RP16-303", CaseExpectation::DisplayedTenthsPp(120)),
        ("tuscarora-2014", "Tuscarora", "GAS-S5-08", "C000040", 2014, "RP16-303", CaseExpectation::DisplayedTenthsPp(125)),
        ("wic-2014", "WIC", "GAS-S5-09", "C000050", 2014, "RP16-304", CaseExpectation::DisplayedTenthsPp(170)),
        ("wic-2015", "WIC", "GAS-S5-10", "C000050", 2015, "RP16-304", CaseExpectation::DisplayedTenthsPp(175)),
        ("ngpl-2014", "NGPL", "GAS-S5-11", "C000060", 2014, "RP16-305", CaseExpectation::Unresolved(UnresolvedReason::InputNotDisclosed)),
        ("ngpl-2015", "NGPL", "GAS-S5-12", "C000060", 2015, "RP16-305", CaseExpectation::Unresolved(UnresolvedReason::InputNotDisclosed)),
    ]
}

fn build_manifest_and_cards(scale_thousands: bool) -> (StaffRoeOracleManifest, Vec<StaffRoeCard>) {
    let roster = canonical_12_roster();
    let mut targets = Vec::with_capacity(12);
    let mut cards = Vec::with_capacity(12);
    let scale = if scale_thousands {
        Rational::from_integer(1_000)
    } else {
        Rational::ONE
    };

    for (idx, (case_id, name, alias, cid, year, docket, expected)) in roster.iter().enumerate() {
        targets.push(StaffRoeCaseTarget {
            case_id: (*case_id).into(),
            pipeline_name: (*name).into(),
            public_alias: (*alias).into(),
            cid: (*cid).into(),
            year: *year,
            docket: (*docket).into(),
            order_locator: format!("elibrary:synthetic-{docket}"),
            order_vintage: "2016-01-21".into(),
            appendix_page_row: format!("Appendix A p.{} row 1", idx + 1),
            source_sha256: synthetic_sha(case_id),
            expected: *expected,
        });

        let inputs = match *expected {
            CaseExpectation::DisplayedTenthsPp(tenths) => {
                // Choose exact inputs with rate_base=1_000_000, debt_share=1/2, debt_cost=5%, equity_share=1/2
                // so equity_base=500_000, debt_return=25_000, operating_income = 25_000 + 500_000 * (tenths/1000).
                let rb = Rational::from_integer(1_000_000).checked_div(scale).unwrap();
                let debt_ret = Rational::from_integer(25_000).checked_div(scale).unwrap();
                let eq_inc = Rational::from_integer(500 * i128::from(tenths))
                    .checked_div(scale)
                    .unwrap();
                StaffRoeInputs::Supported {
                    operating_income: debt_ret.checked_add(eq_inc).unwrap(),
                    tax_and_other_adjustment: Rational::ZERO,
                    rate_base: rb,
                    debt_share: Rational::new(1, 2).unwrap(),
                    debt_cost: Rational::new(5, 100).unwrap(),
                    equity_share: Rational::new(1, 2).unwrap(),
                    dollar_scale_factor: scale,
                    citations: BTreeMap::from([
                        ("rate_base".into(), format!("Appendix A p.{} line 1", idx + 1)),
                        ("operating_income".into(), format!("Appendix A p.{} line 8", idx + 1)),
                    ]),
                }
            }
            CaseExpectation::Unresolved(reason) => StaffRoeInputs::Undisclosed {
                missing_terms: vec!["undisclosed_adit_adjustment".into()],
                reason,
            },
        };

        // PR2 test requirement: valid cards with missing balance-sheet locator, wrong vintage,
        // and independently qualified C2/C3 support.
        let c2_c3_attribution = match idx {
            0 => Some(C2C3AttributionCheck {
                concept_id: "bd055:form2.p520.c2".into(),
                balance_sheet_locator: None,
                expected_vintage: "2015-04-18".into(),
                actual_vintage: "2015-04-18".into(),
                independent_support_sha256: Some(synthetic_sha("c2-support-0")),
            }),
            1 => Some(C2C3AttributionCheck {
                concept_id: "bd055:form2.p520.c3".into(),
                balance_sheet_locator: Some("Form2:p110:L12".into()),
                expected_vintage: "2015-04-18".into(),
                actual_vintage: "2016-04-18".into(),
                independent_support_sha256: Some(synthetic_sha("c3-support-1")),
            }),
            2 => Some(C2C3AttributionCheck {
                concept_id: "bd055:form2.p520.c2".into(),
                balance_sheet_locator: Some("Form2:p110:L12".into()),
                expected_vintage: "2015-04-18".into(),
                actual_vintage: "2015-04-18".into(),
                independent_support_sha256: Some(synthetic_sha("c2-support-2")),
            }),
            _ => None,
        };

        cards.push(StaffRoeCard {
            case_id: (*case_id).into(),
            version: 1,
            metric: ReturnMetric::EarnedEquityReturn,
            rounding_mode: RoundingMode::HalfUp,
            author: "analyst-a".into(),
            reviewer: "reviewer-b".into(),
            inputs,
            c2_c3_attribution,
        });
    }

    let manifest = StaffRoeOracleManifest::from_cases(
        "KA-RB-GAS-SYNTH-FIXTURE",
        "capturer-1",
        "reviewer-2",
        EvidenceOrigin::SyntheticUnitFixture,
        targets,
    )
    .unwrap();
    (manifest, cards)
}

fn reg_tolerance() -> DisplayPrecisionTolerance {
    DisplayPrecisionTolerance::new(
        "TOL-KA-RB-GAS-DISPLAY-TENTH",
        hash(b"registries/tolerances:TOL-KA-RB-GAS-DISPLAY-TENTH"),
        0,
    )
    .unwrap()
}

#[test]
fn replay_card_arith_rounding_rule_and_residual_sign() {
    // 10.45% under HalfUp -> 10.5% (105 tenths); under HalfEven -> 10.4% (104 tenths).
    let card_half_up = StaffRoeCard {
        case_id: "synth-round".into(),
        version: 1,
        metric: ReturnMetric::EarnedEquityReturn,
        rounding_mode: RoundingMode::HalfUp,
        author: "a".into(),
        reviewer: "b".into(),
        inputs: StaffRoeInputs::Supported {
            operating_income: Rational::from_decimal(1045, 2).unwrap(),
            tax_and_other_adjustment: Rational::ZERO,
            rate_base: Rational::from_integer(100),
            debt_share: Rational::ZERO,
            debt_cost: Rational::ZERO,
            equity_share: Rational::ONE,
            dollar_scale_factor: Rational::ONE,
            citations: BTreeMap::from([("rb".into(), "p.1".into())]),
        },
        c2_c3_attribution: None,
    };
    let (_, pct, tenths_up) = card_half_up.compute_roe().unwrap().unwrap();
    assert_eq!(pct, Rational::from_decimal(1045, 2).unwrap());
    assert_eq!(tenths_up, 105);

    let mut card_half_even = card_half_up;
    card_half_even.rounding_mode = RoundingMode::HalfEven;
    let (_, _, tenths_even) = card_half_even.compute_roe().unwrap().unwrap();
    assert_eq!(tenths_even, 104);

    // Residual sign: recomputed 11.24% vs displayed 11.3% -> -0.06 pp unrounded, -0.1 pp display.
    let (mut manifest, mut cards) = build_manifest_and_cards(false);
    manifest.cases.get_mut("columbia-gulf-2013").unwrap().expected =
        CaseExpectation::DisplayedTenthsPp(113);
    manifest.manifest_digest = manifest.compute_digest();
    cards[0].inputs = StaffRoeInputs::Supported {
        operating_income: Rational::from_decimal(1124, 2).unwrap(),
        tax_and_other_adjustment: Rational::ZERO,
        rate_base: Rational::from_integer(100),
        debt_share: Rational::ZERO,
        debt_cost: Rational::ZERO,
        equity_share: Rational::ONE,
        dollar_scale_factor: Rational::ONE,
        citations: BTreeMap::from([("rb".into(), "p.1".into())]),
    };
    let frozen = FrozenCardBundle::freeze(Instant::from_unix_seconds(1_796_000_000), cards).unwrap();
    let res = run(
        "anc_0000000000000001",
        hash(b"anc1"),
        Instant::from_unix_seconds(1_796_000_100),
        &manifest,
        &frozen,
        &reg_tolerance(),
    )
    .unwrap();
    assert_eq!(res.matched, 9);
    assert_eq!(res.mismatched, 1);
    assert_eq!(res.unresolved, 2);
    assert_eq!(res.denominator_all, 12);
    assert_eq!(res.denominator_supported, 10);
    match &res.cases["columbia-gulf-2013"].outcome {
        CaseOutcome::Mismatch {
            recomputed_display_tenths_pp,
            expected_display_tenths_pp,
            unrounded_residual_pp,
            display_residual_tenths_pp,
            ..
        } => {
            assert_eq!(*recomputed_display_tenths_pp, 112);
            assert_eq!(*expected_display_tenths_pp, 113);
            assert_eq!(*unrounded_residual_pp, Rational::new(-6, 100).unwrap());
            assert_eq!(*display_residual_tenths_pp, -1);
        }
        other => panic!("expected Mismatch, got {other:?}"),
    }
}

#[test]
fn full_12_case_panel_two_denominators_ngpl_retained_and_c2_c3_attribution_withholding() {
    let (manifest, cards) = build_manifest_and_cards(false);
    let frozen = FrozenCardBundle::freeze(Instant::from_unix_seconds(1_796_000_000), cards).unwrap();
    let res = run(
        "anc_0000000000000001",
        hash(b"anc1"),
        Instant::from_unix_seconds(1_796_000_100),
        &manifest,
        &frozen,
        &reg_tolerance(),
    )
    .unwrap();

    assert_eq!(res.gate_id, "KA-RB-GAS");
    assert_eq!(res.stage, "replay");
    assert_eq!(res.claim_kind, "K");
    assert_eq!(res.gate_class, "record");
    assert_eq!(res.determinism_class, "Exact");
    assert!(!res.staff_comparable_claim);
    assert_eq!(res.evidence_origin, EvidenceOrigin::SyntheticUnitFixture);
    assert_eq!(res.prerequisite_witnesses, vec![manifest.manifest_digest]);
    assert_eq!(res.matched, 10);
    assert_eq!(res.mismatched, 0);
    assert_eq!(res.unresolved, 2);
    assert_eq!(res.denominator_all, CANONICAL_NGA_S5_CASE_COUNT);
    assert_eq!(res.denominator_supported, 10);

    // Both NGPL years remain in the 12-case denominator as unresolved.
    assert_eq!(
        res.cases["ngpl-2014"].outcome,
        CaseOutcome::Unresolved { reason: UnresolvedReason::InputNotDisclosed }
    );
    assert_eq!(
        res.cases["ngpl-2015"].outcome,
        CaseOutcome::Unresolved { reason: UnresolvedReason::InputNotDisclosed }
    );

    // PR2 C2/C3 attribution checks: missing locator & wrong vintage withhold attribution only,
    // preserving staff replay evidence and the 12-case denominator.
    assert!(matches!(
        res.cases["columbia-gulf-2013"].attribution_status,
        AttributionStatus::Withheld { reason: "missing_balance_sheet_locator", .. }
    ));
    assert!(matches!(
        res.cases["columbia-gulf-2014"].attribution_status,
        AttributionStatus::Withheld { reason: "vintage_mismatch", .. }
    ));
    assert!(matches!(
        res.cases["iroquois-2013"].attribution_status,
        AttributionStatus::Qualified { .. }
    ));
    assert!(matches!(res.cases["columbia-gulf-2013"].outcome, CaseOutcome::Match { .. }));
    assert!(matches!(res.cases["columbia-gulf-2014"].outcome, CaseOutcome::Match { .. }));
}

#[test]
fn negative_guards_metric_freeze_tamper_tolerance_wording_and_public_naming() {
    let (manifest, cards) = build_manifest_and_cards(false);
    let frozen = FrozenCardBundle::freeze(Instant::from_unix_seconds(1_796_000_500), cards.clone()).unwrap();
    let tol = reg_tolerance();

    // 1. Compare before freeze fails.
    assert_eq!(
        run(
            "anc_0000000000000001",
            hash(b"anc1"),
            Instant::from_unix_seconds(1_796_000_100),
            &manifest,
            &frozen,
            &tol,
        )
        .unwrap_err(),
        StaffRoeError::CompareBeforeFreeze
    );

    // 2. Metric basis confusion (G-FA-8) -> FPLINE-REF-103.
    let mut bad_metric_cards = cards.clone();
    bad_metric_cards[0].metric = ReturnMetric::ReturnOnRateBase;
    assert_eq!(
        FrozenCardBundle::freeze(Instant::from_unix_seconds(1_796_000_000), bad_metric_cards)
            .unwrap_err()
            .refusal_code(),
        Some(103)
    );

    // 3. Dropping a case from the 12-case denominator fails.
    let dropped_cards = cards[..11].to_vec();
    assert!(matches!(
        FrozenCardBundle::freeze(Instant::from_unix_seconds(1_796_000_000), dropped_cards),
        Err(StaffRoeError::CohortCountMismatch { expected: 12, observed: 11 })
    ));

    // 4. Oracle edited after pinning fails verify_integrity -> 247.
    let mut tampered_manifest = manifest.clone();
    tampered_manifest.cases.get_mut("wic-2014").unwrap().expected =
        CaseExpectation::DisplayedTenthsPp(999);
    assert_eq!(
        run(
            "anc_0000000000000001",
            hash(b"anc1"),
            Instant::from_unix_seconds(1_796_000_600),
            &tampered_manifest,
            &frozen,
            &tol,
        )
        .unwrap_err()
        .refusal_code(),
        Some(247)
    );

    // 5. Card edited after freeze without new version fails -> 247.
    let mut tampered_bundle = frozen.clone();
    tampered_bundle.cards.get_mut("wic-2014").unwrap().version = 2;
    assert_eq!(
        run(
            "anc_0000000000000001",
            hash(b"anc1"),
            Instant::from_unix_seconds(1_796_000_600),
            &manifest,
            &tampered_bundle,
            &tol,
        )
        .unwrap_err()
        .refusal_code(),
        Some(247)
    );

    // 6. Unregistered / literal tolerance refused -> 187.
    assert_eq!(
        DisplayPrecisionTolerance::new("literal-0.1", hash(b"x"), 0)
            .unwrap_err()
            .refusal_code(),
        Some(187)
    );
    assert_eq!(
        DisplayPrecisionTolerance::new("TOL-KA-RB-GAS", Digest::from_bytes([0; 32]), 0)
            .unwrap_err()
            .refusal_code(),
        Some(187)
    );
    assert_eq!(
        DisplayPrecisionTolerance::new("TOL-", hash(b"x"), 0)
            .unwrap_err()
            .refusal_code(),
        Some(187)
    );
    // Negative debt_cost or blank citation values refused on freeze.
    let mut bad_debt = cards.clone();
    if let StaffRoeInputs::Supported { ref mut debt_cost, .. } = bad_debt[0].inputs {
        *debt_cost = Rational::new(-1, 100).unwrap();
    }
    assert!(FrozenCardBundle::freeze(Instant::from_unix_seconds(1_796_000_000), bad_debt).is_err());
    let mut bad_cit = cards.clone();
    if let StaffRoeInputs::Supported { ref mut citations, .. } = bad_cit[0].inputs {
        citations.insert("empty".into(), "   ".into());
    }
    assert!(FrozenCardBundle::freeze(Instant::from_unix_seconds(1_796_000_000), bad_cit).is_err());

    let res = run(
        "anc_0000000000000001",
        hash(b"anc1"),
        Instant::from_unix_seconds(1_796_000_600),
        &manifest,
        &frozen,
        &tol,
    )
    .unwrap();
    assert_eq!(
        res.check_comparable_with(ReturnMetric::ReturnOnRateBase)
            .unwrap_err()
            .refusal_code(),
        Some(103)
    );

    // 7. Banned wording (618) in both Internal and Public contexts; balanced quote citation allowed;
    // unclosed quote still refused!
    assert_eq!(
        res.render_summary(RenderAudience::Internal, Some("shows over-earning behavior"))
            .unwrap_err()
            .refusal_code(),
        Some(618)
    );
    assert_eq!(
        res.render_summary(
            RenderAudience::Public { naming_odr: None },
            Some("shows over-earning behavior"),
        )
        .unwrap_err()
        .refusal_code(),
        Some(618)
    );
    assert_eq!(
        check_banned_wording("unclosed \"quote over-earning")
            .unwrap_err()
            .refusal_code(),
        Some(618)
    );
    assert_eq!(
        res.render_summary(RenderAudience::Internal, Some("now staff-comparable"))
            .unwrap_err()
            .refusal_code(),
        Some(618)
    );
    for variant in ["shows over earning", "over\u{2013}earning", "staff\u{2014}comparable"] {
        assert_eq!(check_banned_wording(variant).unwrap_err().refusal_code(), Some(618));
    }
    assert!(check_banned_wording("order quotes \"over-earning\" as statutory term").is_ok());

    // 8. Public export uses unnamed aliases; real pipeline name without odr_ -> 346 RealPipelineNamed.
    let public_text = res
        .render_summary(RenderAudience::Public { naming_odr: None }, None)
        .unwrap();
    assert!(public_text.contains("GAS-S5-01"));
    assert!(!public_text.contains("Columbia Gulf"));
    // Word-boundary check: English words containing "wic" (twice, switching) must NOT false-positive,
    // while token mentions of "WIC" / "(WIC)" / "WIC's" / "WIC-2014" MUST refuse with 346.
    assert!(
        res.validate_public_export_text(
            "GAS-S5-09 was checked twice after switching rounding modes",
            None,
        )
        .is_ok()
    );
    for leaked in ["mentioning WIC here", "pipeline (WIC)", "WIC's appendix", "WIC-2014"] {
        assert_eq!(
            res.validate_public_export_text(leaked, None).unwrap_err().refusal_code(),
            Some(346),
            "expected 346 for {leaked:?}"
        );
    }
    assert_eq!(
        res.validate_public_export_text("Public note mentioning Columbia Gulf", None)
            .unwrap_err()
            .refusal_code(),
        Some(346)
    );
    assert!(
        res.validate_public_export_text(
            "Public note mentioning Columbia Gulf",
            Some("odr_naming_2026_01"),
        )
        .is_ok()
    );

    // 9. Result digest binds attribution status & evidence origin.
    let mut no_attr_cards = cards.clone();
    no_attr_cards[0].c2_c3_attribution = None;
    let frozen_no_attr =
        FrozenCardBundle::freeze(Instant::from_unix_seconds(1_796_000_500), no_attr_cards).unwrap();
    let res_no_attr = run(
        "anc_0000000000000001",
        hash(b"anc1"),
        Instant::from_unix_seconds(1_796_000_600),
        &manifest,
        &frozen_no_attr,
        &tol,
    )
    .unwrap();
    assert_ne!(res.result_digest, res_no_attr.result_digest);
}

#[test]
fn property_case_order_scale_invariance_and_card_isolation() {
    let (manifest_a, mut cards_a) = build_manifest_and_cards(false);
    let frozen_a = FrozenCardBundle::freeze(Instant::from_unix_seconds(1_796_000_000), cards_a.clone()).unwrap();

    // Reverse case & card insertion order -> bit-identical manifest digest and result digest.
    let mut rev_targets: Vec<_> = manifest_a.cases.values().cloned().collect();
    rev_targets.reverse();
    let manifest_rev = StaffRoeOracleManifest::from_cases(
        "KA-RB-GAS-SYNTH-FIXTURE",
        "capturer-1",
        "reviewer-2",
        EvidenceOrigin::SyntheticUnitFixture,
        rev_targets,
    )
    .unwrap();
    cards_a.reverse();
    let frozen_rev = FrozenCardBundle::freeze(Instant::from_unix_seconds(1_796_000_000), cards_a).unwrap();

    let res_a = run(
        "anc_0000000000000001",
        hash(b"anc1"),
        Instant::from_unix_seconds(1_796_000_100),
        &manifest_a,
        &frozen_a,
        &reg_tolerance(),
    )
    .unwrap();
    let res_rev = run(
        "anc_0000000000000001",
        hash(b"anc1"),
        Instant::from_unix_seconds(1_796_000_100),
        &manifest_rev,
        &frozen_rev,
        &reg_tolerance(),
    )
    .unwrap();
    assert_eq!(manifest_a.manifest_digest, manifest_rev.manifest_digest);
    assert_eq!(res_a.result_digest, res_rev.result_digest);

    // Re-expressing all dollar inputs in thousands leaves every case's recomputed ROE identical.
    let (manifest_k, cards_k) = build_manifest_and_cards(true);
    let frozen_k = FrozenCardBundle::freeze(Instant::from_unix_seconds(1_796_000_000), cards_k).unwrap();
    let res_k = run(
        "anc_0000000000000001",
        hash(b"anc1"),
        Instant::from_unix_seconds(1_796_000_100),
        &manifest_k,
        &frozen_k,
        &reg_tolerance(),
    )
    .unwrap();
    for (id, rec_a) in &res_a.cases {
        assert_eq!(rec_a.outcome, res_k.cases[id].outcome, "scale invariance broke on {id}");
    }

    // Changing one card leaves the other 11 cases' outcomes and card digests unchanged.
    let (_, mut mod_cards) = build_manifest_and_cards(false);
    mod_cards[0].version = 2;
    mod_cards[0].inputs = StaffRoeInputs::Supported {
        operating_income: Rational::from_integer(50_000),
        tax_and_other_adjustment: Rational::ZERO,
        rate_base: Rational::from_integer(1_000_000),
        debt_share: Rational::new(1, 2).unwrap(),
        debt_cost: Rational::new(5, 100).unwrap(),
        equity_share: Rational::new(1, 2).unwrap(),
        dollar_scale_factor: Rational::ONE,
        citations: BTreeMap::from([("rb".into(), "p.1".into())]),
    };
    let frozen_mod = FrozenCardBundle::freeze(Instant::from_unix_seconds(1_796_000_000), mod_cards).unwrap();
    let res_mod = run(
        "anc_0000000000000001",
        hash(b"anc1"),
        Instant::from_unix_seconds(1_796_000_100),
        &manifest_a,
        &frozen_mod,
        &reg_tolerance(),
    )
    .unwrap();
    assert!(matches!(res_mod.cases["columbia-gulf-2013"].outcome, CaseOutcome::Mismatch { .. }));
    for (id, rec_a) in &res_a.cases {
        if id != "columbia-gulf-2013" {
            assert_eq!(rec_a.outcome, res_mod.cases[id].outcome);
            assert_eq!(rec_a.card_digest, res_mod.cases[id].card_digest);
        }
    }
}
