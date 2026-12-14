//! Tests for `BD-093` (`RealLaneQuestion` + `RLQ-V-01`), `BD-094` (frozen baseline arms:
//! `persistence × index`, `N-PERSIST`, `N-CLIM`), and `BD-444` (dual-clock early Q1 / calendar-2027
//! pre-period filing schedule + `AM-43` scoring guard).

use fpline_core::Digest;
use fpline_core::hash::hash;
use fpline_forecast::real_lane::{
    ArmOutcome, BD093_MIN_GAS_FILERS, BD093_MIN_OIL_FILERS, BaselineArmKind,
    CALENDAR_2027_START_UNIX, CardKind, CohortExclusion, CohortRegistry, ComparatorRecipe,
    EstimandHorizon, ForecastFamily, HistoricalObservation, PrePeriodDisposition, RealLaneError,
    RealLaneQuestion, RealLaneSector, ScheduledFilingForecast, ScoringClaimKind,
    classify_pre_period_forecast, div_round_half_to_even, evaluate_baseline_arms,
    validate_and_freeze_card,
};

fn zero_digest() -> Digest {
    Digest::from_bytes([0u8; 32])
}

fn sample_card(
    key: &str,
    cid: &str,
    kind: CardKind,
    horizon: EstimandHorizon,
    ytd_present: bool,
) -> RealLaneQuestion {
    RealLaneQuestion {
        card_id: String::new(),
        card_key: key.to_owned(),
        kind,
        internal_respondent_name: format!("Synthetic Carrier {cid}"),
        internal_cid: cid.to_owned(),
        horizon,
        ytd_vintage_present: ytd_present,
        is_annual_labelled: kind.requires_annual_label(),
        is_t1_nowcast: true,
        unit: "USD_cents".to_owned(),
        anchor_id: "anc_m0_001".to_owned(),
        cutoff_unix_secs: 1_796_601_600,
        resolution_policy: "LatestAsKnownAt(Form6-2026-annual)".to_owned(),
        digest: zero_digest(),
    }
}

fn sample_oil_card(key: &str, cid: &str, horizon: EstimandHorizon, ytd_present: bool) -> RealLaneQuestion {
    sample_card(key, cid, CardKind::OilPage700Cos, horizon, ytd_present)
}

#[test]
fn bd093_rlq_v01_refuses_unconditioned_with_ytd_and_reports_cohort_shortfalls_unnamed() {
    // RLQ-V-01: unconditioned annual card refused when 3-Q/6-Q YTD vintage exists!
    let bad = sample_oil_card(
        "oil:C000001:cos:2026",
        "C000001",
        EstimandHorizon::AnnualUnconditioned { year: 2026 },
        true,
    );
    let err = validate_and_freeze_card(bad).expect_err("RLQ-V-01 must refuse");
    assert_eq!(err.refusal_code(), 201);
    assert!(matches!(err, RealLaneError::UnconditionedWithYtdVintage { year: 2026, .. }));

    // Unlabelled COS/barrel-miles annual card refused.
    let mut unlabelled = sample_oil_card(
        "oil:C000001:cos:2026",
        "C000001",
        EstimandHorizon::AnnualUnconditioned { year: 2026 },
        false,
    );
    unlabelled.is_annual_labelled = false;
    assert_eq!(validate_and_freeze_card(unlabelled).unwrap_err().refusal_code(), 201);

    // RLQ-V-07: quarterly/YTD horizon on annual-only OilPage700Cos / OilPage700BarrelMiles MUST refuse!
    let bad_cos_ytd = sample_card(
        "oil:C000777:cos:2026",
        "C000777",
        CardKind::OilPage700Cos,
        EstimandHorizon::YtdConditioned {
            year: 2026,
            ytd_quarter: 3,
            ytd_value_minor: 90,
            ytd_fact_id: "ff_6q_q3_777".into(),
            ytd_digest: hash(b"6q-q3-777"),
        },
        true,
    );
    assert_eq!(validate_and_freeze_card(bad_cos_ytd).unwrap_err().refusal_code(), 201);

    // Conditioned card claiming ytd_vintage_present=false rejected as inconsistent.
    let bad_flag = sample_card(
        "oil:C000777:rev:2026",
        "C000777",
        CardKind::OilPage700Revenue,
        EstimandHorizon::YtdConditioned {
            year: 2026,
            ytd_quarter: 3,
            ytd_value_minor: 90,
            ytd_fact_id: "ff_6q_q3_777".into(),
            ytd_digest: hash(b"6q-q3-777"),
        },
        false,
    );
    assert_eq!(validate_and_freeze_card(bad_flag).unwrap_err().refusal_code(), 201);

    // YTD-conditioned Revenue card accepted; partial oil filer (1/3 lines) does NOT satisfy complete-filer count!
    let mut reg = CohortRegistry::new();
    let ok = reg
        .admit(sample_card(
            "oil:C000777:rev:2026",
            "C000777",
            CardKind::OilPage700Revenue,
            EstimandHorizon::YtdConditioned {
                year: 2026,
                ytd_quarter: 3,
                ytd_value_minor: 90,
                ytd_fact_id: "ff_6q_q3_777".into(),
                ytd_digest: hash(b"6q-q3-777"),
            },
            true,
        ))
        .expect("admit ytd-conditioned revenue");
    assert!(ok.card_id.starts_with("rlq_"));
    assert_eq!(reg.denominators().oil_distinct_filers, 0);

    // Complete all 3 oil lines for C000777 -> counts as 1 distinct complete oil filer.
    reg.admit(sample_card(
        "oil:C000777:cos:2026",
        "C000777",
        CardKind::OilPage700Cos,
        EstimandHorizon::AnnualUnconditioned { year: 2026 },
        false,
    ))
    .expect("admit cos");
    reg.admit(sample_card(
        "oil:C000777:bm:2026",
        "C000777",
        CardKind::OilPage700BarrelMiles,
        EstimandHorizon::AnnualUnconditioned { year: 2026 },
        false,
    ))
    .expect("admit bm");

    // Duplicate card_key or duplicate (cid, kind, year) rejected (FPLINE-REF-108).
    let dup = sample_card(
        "oil:C000777:rev:2026:alias",
        "C000777",
        CardKind::OilPage700Revenue,
        EstimandHorizon::Q4Exact {
            year: 2026,
            ytd_q3_fact_id: "ff_6q_q3_777".into(),
            ytd_q3_digest: hash(b"6q-q3-777"),
        },
        true,
    );
    assert_eq!(reg.admit(dup).unwrap_err().refusal_code(), 108);

    // Cannot exclude already-admitted oil filer; duplicate exclusion on C000999 is idempotent.
    assert!(reg
        .record_exclusion(CohortExclusion {
            internal_cid: "C000777".into(),
            sector: RealLaneSector::Oil,
            reason: "conflict".into(),
            evidence_digest: hash(b"ex-777"),
        })
        .is_err());
    let ex_gas = CohortExclusion {
        internal_cid: "C000999".into(),
        sector: RealLaneSector::Gas,
        reason: "short_year_abandonment".into(),
        evidence_digest: hash(b"exclusion-999"),
    };
    reg.record_exclusion(ex_gas.clone()).expect("record exclusion");
    reg.record_exclusion(ex_gas).expect("idempotent duplicate exclusion");
    assert_eq!(reg.denominators().excluded_count, 1);

    let den = reg.denominators();
    assert_eq!(den.oil_distinct_filers, 1);
    assert_eq!(den.oil_cards, 3);
    assert_eq!(den.gas_distinct_filers, 0);
    assert_eq!(den.oil_shortfall, BD093_MIN_OIL_FILERS - 1);
    assert_eq!(den.gas_shortfall, BD093_MIN_GAS_FILERS);
    assert_eq!(den.excluded_count, 1);
    assert!(!den.meets_bd093_minimums);

    // Cross-year partial lines for C000888 MUST NOT count as a complete filer!
    reg.admit(sample_card("oil:C000888:cos:2025", "C000888", CardKind::OilPage700Cos, EstimandHorizon::AnnualUnconditioned { year: 2025 }, false)).unwrap();
    reg.admit(sample_card("oil:C000888:bm:2026", "C000888", CardKind::OilPage700BarrelMiles, EstimandHorizon::AnnualUnconditioned { year: 2026 }, false)).unwrap();
    reg.admit(sample_card("oil:C000888:rev:2027", "C000888", CardKind::OilPage700Revenue, EstimandHorizon::AnnualUnconditioned { year: 2027 }, false)).unwrap();
    assert_eq!(reg.denominators().oil_distinct_filers, 1);

    // Public summaries use 256-bit blinded card_id (zero unblinded digest prefix!) and reject constant keys.
    // Empty registry still rejects constant blinding key; unfrozen card rejects public_render!
    assert_eq!(CohortRegistry::new().public_summaries(&[0u8; 32]).unwrap_err().refusal_code(), 201);
    assert_eq!(reg.public_summaries(&[0u8; 32]).unwrap_err().refusal_code(), 201);
    let blind_key = *hash(b"rlq-public-blinding-key-v1").as_bytes();
    let unfrozen = sample_oil_card("oil:C000998:cos:2026", "C000998", EstimandHorizon::AnnualUnconditioned { year: 2026 }, false);
    assert_eq!(unfrozen.public_render(&blind_key).unwrap_err().refusal_code(), 201);
    let pubs = reg.public_summaries(&blind_key).expect("blinded public summaries");
    let pub_ids: Vec<&str> = pubs.iter().map(|p| p.card_id.as_str()).collect();
    let mut sorted_ids = pub_ids.clone();
    sorted_ids.sort_unstable();
    assert_eq!(pub_ids, sorted_ids);
    let pub_rendered = format!("{pubs:?}");
    assert!(!pub_rendered.contains("Synthetic Carrier"));
    assert!(!pub_rendered.contains("C000777"));
    assert!(!pub_rendered.contains(&ok.digest.to_hex()[..16]));
    assert!(!pub_rendered.contains(&ok.card_id));
}

#[test]
fn bd094_baseline_arms_exact_rounding_lookahead_insufficient_history_and_digest_sensitivity() {
    assert_eq!(div_round_half_to_even(5, 2), Some(2));
    assert_eq!(div_round_half_to_even(7, 2), Some(4));
    assert_eq!(div_round_half_to_even(-5, 2), Some(-2));
    assert_eq!(div_round_half_to_even(-7, 2), Some(-4));

    let card = validate_and_freeze_card(sample_oil_card(
        "oil:C000101:cos:2026",
        "C000101",
        EstimandHorizon::AnnualUnconditioned { year: 2026 },
        false,
    ))
    .expect("card");
    let recipe = ComparatorRecipe {
        recipe_id: "rcp_oil_cos_v1".into(),
        index_ref: "FERC-2026-07-01-RM26".into(),
        index_multiplier_millionths: Some(1_014_290), // 1.014290x
        persistence_rule: "prior_annual_filed".into(),
        climatology_window_years: 3,
        min_clim_history_years: 2,
        anchor_id: "anc_m0_001".into(),
        cutoff_unix_secs: 1_796_601_600,
    };

    let obs = |year: u16, val: i128, pub_ts: i64| HistoricalObservation {
        year,
        value_minor: val,
        fact_id: format!("ff_{year}"),
        fact_digest: hash(format!("fact-{year}-{val}").as_bytes()),
        published_at_unix_secs: pub_ts,
    };

    // Empty history -> typed InsufficientHistory on all 3 arms (never imputed).
    let empty_bundle = evaluate_baseline_arms(&card, &recipe, &[]).expect("empty bundle");
    assert!(matches!(
        empty_bundle.arms[&BaselineArmKind::NPersist],
        ArmOutcome::InsufficientHistory { observed_periods: 0, required_periods: 1 }
    ));

    // Only 1 year -> N-PERSIST & persistence×index succeed, N-CLIM typed InsufficientHistory{1, 2}.
    let one = evaluate_baseline_arms(&card, &recipe, &[obs(2025, 1_000_000, 1_770_000_000)]).expect("one");
    assert!(matches!(
        one.arms[&BaselineArmKind::PersistenceTimesIndex],
        ArmOutcome::Forecast { value_minor: 1_014_290, .. }
    ));
    assert!(matches!(
        one.arms[&BaselineArmKind::NClim],
        ArmOutcome::InsufficientHistory { observed_periods: 1, required_periods: 2 }
    ));

    // 3 years in scrambled input order -> byte-identical digest rebuild!
    let h1 = vec![
        obs(2025, 1_200_000, 1_770_000_000),
        obs(2023, 1_000_000, 1_710_000_000),
        obs(2024, 1_100_000, 1_740_000_000),
    ];
    let mut h2 = h1.clone();
    h2.reverse();
    let b1 = evaluate_baseline_arms(&card, &recipe, &h1).expect("b1");
    let b2 = evaluate_baseline_arms(&card, &recipe, &h2).expect("b2");
    assert_eq!(b1.bundle_digest, b2.bundle_digest);
    assert!(matches!(
        b1.arms[&BaselineArmKind::NClim],
        ArmOutcome::Forecast { value_minor: 1_100_000, .. }
    ));

    // Changing any arm multiplier changes commitment digest with snapshot fixed.
    let mut r_mod = recipe.clone();
    r_mod.index_multiplier_millionths = Some(1_014_291);
    let b_mod = evaluate_baseline_arms(&card, &r_mod, &h1).expect("b_mod");
    assert_ne!(b1.bundle_digest, b_mod.bundle_digest);

    // Changing obs.fact_id alone MUST change bundle_digest (BD-094 AC #3).
    let mut h_alt_id = h1.clone();
    h_alt_id[0].fact_id = "ff_2025_alt".into();
    assert_ne!(evaluate_baseline_arms(&card, &recipe, &h_alt_id).unwrap().bundle_digest, b1.bundle_digest);

    // Ancient observations outside calendar window [2023, 2025] MUST NOT satisfy N-CLIM!
    let ancient = vec![
        obs(1995, 500_000, 1_700_000_000),
        obs(1998, 600_000, 1_700_000_000),
        obs(2025, 1_200_000, 1_770_000_000),
    ];
    let b_anc = evaluate_baseline_arms(&card, &recipe, &ancient).expect("ancient window");
    assert!(matches!(
        b_anc.arms[&BaselineArmKind::NClim],
        ArmOutcome::InsufficientHistory { observed_periods: 1, required_periods: 2 }
    ));

    // Missing multiplier produces typed MissingIndex (not misleading InsufficientHistory{0,1}).
    let mut r_no_idx = recipe.clone();
    r_no_idx.index_multiplier_millionths = None;
    let b_no_idx = evaluate_baseline_arms(&card, &r_no_idx, &h1).expect("no index");
    assert!(matches!(b_no_idx.arms[&BaselineArmKind::PersistenceTimesIndex], ArmOutcome::MissingIndex { observed_periods: 3 }));
    assert!(matches!(b_no_idx.arms[&BaselineArmKind::NPersist], ArmOutcome::Forecast { .. }));

    // CY2027 prospective card with latest filed annual FY2025 (target_year - 2) resolves N-PERSIST!
    let card_2027 = validate_and_freeze_card(sample_oil_card(
        "oil:C000101:cos:2027",
        "C000101",
        EstimandHorizon::AnnualUnconditioned { year: 2027 },
        false,
    ))
    .unwrap();
    let b_2027 = evaluate_baseline_arms(&card_2027, &recipe, &h1).expect("cy2027 n-persist");
    assert!(matches!(
        b_2027.arms[&BaselineArmKind::NPersist],
        ArmOutcome::Forecast { value_minor: 1_200_000, .. }
    ));

    // BD-094 YTD conditioning: Y=900, prior Q4 R=280, I=1.05 -> N-PERSIST=1180, P*I=1194 (never index Y!).
    let ytd_card = validate_and_freeze_card(sample_card(
        "oil:C000101:rev:2026",
        "C000101",
        CardKind::OilPage700Revenue,
        EstimandHorizon::YtdConditioned {
            year: 2026,
            ytd_quarter: 3,
            ytd_value_minor: 900,
            ytd_fact_id: "ff_6q_q3".into(),
            ytd_digest: hash(b"6q-q3"),
        },
        true,
    ))
    .expect("ytd card");
    let mut r_ytd = recipe.clone();
    r_ytd.index_multiplier_millionths = Some(1_050_000);
    let b_ytd = evaluate_baseline_arms(
        &ytd_card,
        &r_ytd,
        &[obs(2024, 260, 1_740_000_000), obs(2025, 280, 1_770_000_000)],
    )
    .expect("ytd bundle");
    assert!(matches!(b_ytd.arms[&BaselineArmKind::NPersist], ArmOutcome::Forecast { value_minor: 1_180, .. }));
    assert!(matches!(b_ytd.arms[&BaselineArmKind::PersistenceTimesIndex], ArmOutcome::Forecast { value_minor: 1_194, .. }));
    if let ArmOutcome::Forecast { value_minor, ref empirical_values_minor, ref source_fact_ids, ref source_digests, .. } = b_ytd.arms[&BaselineArmKind::NClim] {
        assert_eq!(value_minor, 1_170);
        assert_eq!(empirical_values_minor, &vec![1_160, 1_180]);
        assert!(source_fact_ids.iter().any(|id| id == "ff_6q_q3"));
        assert!(source_digests.contains(&hash(b"6q-q3")));
    } else {
        panic!("expected NClim forecast");
    }

    // Mutating a frozen card after validate_and_freeze_card rejected!
    let mut tampered = card.clone();
    tampered.unit = "USD_dollars".into();
    assert_eq!(evaluate_baseline_arms(&tampered, &recipe, &h1).unwrap_err().refusal_code(), 201);

    // Future-published OR target-year observation rejected with FPLINE-REF-208!
    let future = vec![obs(2025, 1_200_000, recipe.cutoff_unix_secs + 1)];
    assert_eq!(evaluate_baseline_arms(&card, &recipe, &future).unwrap_err().refusal_code(), 208);
    let same_year = vec![obs(2026, 1_200_000, recipe.cutoff_unix_secs)];
    assert_eq!(evaluate_baseline_arms(&card, &recipe, &same_year).unwrap_err().refusal_code(), 208);

    // ArithmeticOverflow emits canonical 505 Indeterminate (not 180 BasisMismatch!).
    let huge = vec![obs(2025, i128::MAX, 1_770_000_000)];
    assert_eq!(evaluate_baseline_arms(&card, &recipe, &huge).unwrap_err().refusal_code(), 505);
}

#[test]
fn bd444_dual_clock_dispositions_and_am43_scoring_guard() {
    let first_disclosure = CALENDAR_2027_START_UNIX + 120 * 86_400; // late April 2027
    let base = ScheduledFilingForecast {
        schedule_key: "cal2027:oil:C000101:cos".into(),
        family: ForecastFamily::Calendar2027,
        card_id: "rlq_0123456789abcdef".into(),
        target_start_unix_secs: CALENDAR_2027_START_UNIX,
        earliest_public_disclosure_unix_secs: first_disclosure,
        information_cutoff_unix_secs: Some(CALENDAR_2027_START_UNIX - 7_200),
        scoring_claim: ScoringClaimKind::CentralIntervalWinkler,
        receipt_unix_secs: Some(CALENDAR_2027_START_UNIX - 3_600), // 1h before 2027-01-01Z
        is_synthetic_receipt: false,
        commitment_digest: hash(b"cal2027-commit"),
    };

    // Valid pre-period receipt -> CountedCandidate.
    let ok = classify_pre_period_forecast(&base).expect("counted candidate");
    assert_eq!(ok.disposition, PrePeriodDisposition::CountedCandidate);
    assert!(ok.timing_candidate());
    assert_eq!(ok.refusal_code, None);

    // Synthetic receipt stays strictly outside counted evidence!
    let mut synth = base.clone();
    synth.is_synthetic_receipt = true;
    let sv = classify_pre_period_forecast(&synth).expect("synth excluded");
    assert_eq!(sv.disposition, PrePeriodDisposition::ExcludedSynthetic);
    assert!(!sv.timing_candidate());

    // In-period receipt (between target_start and first_disclosure) -> NowcastUnscored!
    let mut in_period = base.clone();
    in_period.receipt_unix_secs = Some(CALENDAR_2027_START_UNIX);
    let nv = classify_pre_period_forecast(&in_period).expect("in-period nowcast");
    assert_eq!(nv.disposition, PrePeriodDisposition::NowcastUnscored);
    assert!(!nv.timing_candidate());

    // At/after first_disclosure or missing receipt -> MissedDeadline (FPLINE-REF-608).
    let mut late = base.clone();
    late.receipt_unix_secs = Some(first_disclosure);
    let lv = classify_pre_period_forecast(&late).expect("late");
    assert_eq!(lv.disposition, PrePeriodDisposition::MissedDeadline);
    assert_eq!(lv.refusal_code, Some(608));
    let mut missing = base.clone();
    missing.receipt_unix_secs = None;
    assert_eq!(classify_pre_period_forecast(&missing).unwrap().refusal_code, Some(608));

    // Changing family or scoring_claim MUST change schedule verdict digest!
    let mut alt_family = base.clone();
    alt_family.family = ForecastFamily::EarlyQ1;
    assert_ne!(classify_pre_period_forecast(&alt_family).unwrap().digest, ok.digest);
    let mut alt_claim = base.clone();
    alt_claim.scoring_claim = ScoringClaimKind::FullLawCrps;
    assert_ne!(classify_pre_period_forecast(&alt_claim).unwrap().digest, ok.digest);

    // Advance public disclosure before target_start evaluated independently under D-26 (608 if late, Counted if before both!).
    let mut early_disc = base.clone();
    early_disc.earliest_public_disclosure_unix_secs = CALENDAR_2027_START_UNIX - 3_600;
    early_disc.receipt_unix_secs = Some(CALENDAR_2027_START_UNIX - 1_800);
    assert_eq!(classify_pre_period_forecast(&early_disc).unwrap().refusal_code, Some(608));
    early_disc.receipt_unix_secs = Some(CALENDAR_2027_START_UNIX - 3_601);
    assert_eq!(
        classify_pre_period_forecast(&early_disc).unwrap().disposition,
        PrePeriodDisposition::CountedCandidate
    );

    // Calendar2027/EarlyQ1 with wrong target_start_unix_secs MUST be rejected!
    let mut wrong_start = base.clone();
    wrong_start.target_start_unix_secs = 1_900_000_000;
    assert_eq!(classify_pre_period_forecast(&wrong_start).unwrap_err().refusal_code(), 201);

    // The verifier needs the entire receipt window strictly after the cutoff.
    for offset in [-1, 0, 1] {
        let mut edge = base.clone();
        edge.receipt_unix_secs = Some(base.information_cutoff_unix_secs.unwrap() + offset);
        let verdict = classify_pre_period_forecast(&edge).unwrap();
        assert_eq!(verdict.timing_candidate(), offset > 0);
        assert_eq!(verdict.refusal_code, (offset <= 0).then_some(208));
        edge.family = ForecastFamily::T1Nowcast;
        assert!(!classify_pre_period_forecast(&edge).unwrap().timing_candidate());
    }
    let mut bad_cut = base.clone();
    bad_cut.information_cutoff_unix_secs = Some(first_disclosure);
    assert_eq!(classify_pre_period_forecast(&bad_cut).unwrap().refusal_code, Some(208));
    // Synthetic receipt must NOT swallow 208 refusal code!
    let mut synth_bad = bad_cut.clone();
    synth_bad.is_synthetic_receipt = true;
    let sb = classify_pre_period_forecast(&synth_bad).unwrap();
    assert_eq!(sb.disposition, PrePeriodDisposition::ExcludedSynthetic);
    assert_eq!(sb.refusal_code, Some(208));
    // info_cut > receipt_unix_secs -> 208 lookahead!
    bad_cut.information_cutoff_unix_secs = Some(CALENDAR_2027_START_UNIX - 1_800);
    assert_eq!(classify_pre_period_forecast(&bad_cut).unwrap().refusal_code, Some(208));
    // Missing info_cut on prospective Calendar2027 cannot become CountedCandidate!
    bad_cut.information_cutoff_unix_secs = None;
    assert_eq!(classify_pre_period_forecast(&bad_cut).unwrap().refusal_code, Some(208));
    // Valid in-period info_cut < receipt < disclosure -> NowcastUnscored.
    bad_cut.information_cutoff_unix_secs = Some(CALENDAR_2027_START_UNIX);
    bad_cut.receipt_unix_secs = Some(CALENDAR_2027_START_UNIX + 60);
    assert_eq!(
        classify_pre_period_forecast(&bad_cut).unwrap().disposition,
        PrePeriodDisposition::NowcastUnscored
    );

    // AM-43: endpoint-only CRPS claim refused with FPLINE-REF-617!
    let mut bad_score = base;
    bad_score.scoring_claim = ScoringClaimKind::EndpointOnlyCrps;
    assert_eq!(classify_pre_period_forecast(&bad_score).unwrap_err().refusal_code(), 617);

    // Wave-6/7 M-2 & L-4: non-constant blinding key proves forged card_id fails canonical digest check
    // and stateless card validation runs inside public_render.
    let mut key = [0x42u8; 32];
    key[0] = 0x43;
    let valid_card = validate_and_freeze_card(sample_oil_card(
        "oil:C000101:cos:2026",
        "C000101",
        EstimandHorizon::AnnualUnconditioned { year: 2026 },
        false,
    ))
    .unwrap();
    assert!(valid_card.public_render(&key).is_ok(), "unforged card must render with non-constant key");
    let mut forged_card = valid_card.clone();
    forged_card.card_id = "rlq_0000000000000000".into();
    let forged_err = forged_card.public_render(&key).unwrap_err();
    assert_eq!(forged_err.refusal_code(), 201);
    assert!(format!("{forged_err:?}").contains("canonical digest"), "unexpected error: {forged_err:?}");
    let mut bad_unit = valid_card;
    bad_unit.unit = String::new();
    let unit_err = bad_unit.public_render(&key).unwrap_err();
    assert_eq!(unit_err.refusal_code(), 201);
    assert!(!format!("{unit_err:?}").contains("canonical digest"), "stateless validation must run first: {unit_err:?}");
}
