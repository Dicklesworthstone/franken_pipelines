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

fn sample_oil_card(key: &str, cid: &str, horizon: EstimandHorizon, ytd_present: bool) -> RealLaneQuestion {
    RealLaneQuestion {
        card_id: String::new(),
        card_key: key.to_owned(),
        kind: CardKind::OilPage700Cos,
        internal_respondent_name: format!("Synthetic Carrier {cid}"),
        internal_cid: cid.to_owned(),
        horizon,
        ytd_vintage_present: ytd_present,
        is_annual_labelled: true,
        is_t1_nowcast: true,
        unit: "USD_cents".to_owned(),
        anchor_id: "anc_m0_001".to_owned(),
        cutoff_unix_secs: 1_796_601_600,
        resolution_policy: "LatestAsKnownAt(Form6-2026-annual)".to_owned(),
        digest: zero_digest(),
    }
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

    // YTD-conditioned card accepted and unnamed in public_summaries.
    let mut reg = CohortRegistry::new();
    let ok = reg
        .admit(sample_oil_card(
            "oil:C000777:cos:2026",
            "C000777",
            EstimandHorizon::YtdConditioned {
                year: 2026,
                ytd_quarter: 3,
                ytd_fact_id: "ff_6q_q3_777".into(),
                ytd_digest: hash(b"6q-q3-777"),
            },
            true,
        ))
        .expect("admit ytd-conditioned");
    assert!(ok.card_id.starts_with("rlq_"));

    // Duplicate card_key rejected (FPLINE-REF-108).
    let dup = sample_oil_card(
        "oil:C000777:cos:2026",
        "C000777",
        EstimandHorizon::Q4Exact {
            year: 2026,
            ytd_q3_fact_id: "ff_6q_q3_777".into(),
            ytd_q3_digest: hash(b"6q-q3-777"),
        },
        true,
    );
    assert_eq!(reg.admit(dup).unwrap_err().refusal_code(), 108);

    reg.record_exclusion(CohortExclusion {
        internal_cid: "C000999".into(),
        sector: RealLaneSector::Gas,
        reason: "short_year_abandonment".into(),
        evidence_digest: hash(b"exclusion-999"),
    })
    .expect("record exclusion");

    let den = reg.denominators();
    assert_eq!(den.oil_distinct_filers, 1);
    assert_eq!(den.gas_distinct_filers, 0);
    assert_eq!(den.oil_shortfall, BD093_MIN_OIL_FILERS - 1);
    assert_eq!(den.gas_shortfall, BD093_MIN_GAS_FILERS);
    assert_eq!(den.excluded_count, 1);
    assert!(!den.meets_bd093_minimums);

    let pub_rendered = format!("{:?}", reg.public_summaries());
    assert!(!pub_rendered.contains("Synthetic Carrier"));
    assert!(!pub_rendered.contains("C000777"));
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
        index_multiplier_millionths: 1_014_290, // 1.014290x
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
    r_mod.index_multiplier_millionths = 1_014_291;
    let b_mod = evaluate_baseline_arms(&card, &r_mod, &h1).expect("b_mod");
    assert_ne!(b1.bundle_digest, b_mod.bundle_digest);

    // Future-published observation rejected with FPLINE-REF-208 HistoryLookahead!
    let future = vec![obs(2025, 1_200_000, recipe.cutoff_unix_secs + 1)];
    assert_eq!(
        evaluate_baseline_arms(&card, &recipe, &future).unwrap_err().refusal_code(),
        208
    );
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
        scoring_claim: ScoringClaimKind::CentralIntervalWinkler,
        receipt_unix_secs: Some(CALENDAR_2027_START_UNIX - 3_600), // 1h before 2027-01-01Z
        is_synthetic_receipt: false,
        commitment_digest: hash(b"cal2027-commit"),
    };

    // Valid pre-period receipt -> CountedCandidate.
    let ok = classify_pre_period_forecast(&base).expect("counted candidate");
    assert_eq!(ok.disposition, PrePeriodDisposition::CountedCandidate);
    assert!(ok.counted_eligible);
    assert_eq!(ok.refusal_code, None);

    // Synthetic receipt stays strictly outside counted evidence!
    let mut synth = base.clone();
    synth.is_synthetic_receipt = true;
    let sv = classify_pre_period_forecast(&synth).expect("synth excluded");
    assert_eq!(sv.disposition, PrePeriodDisposition::ExcludedSynthetic);
    assert!(!sv.counted_eligible);

    // In-period receipt (between target_start and first_disclosure) -> NowcastUnscored!
    let mut in_period = base.clone();
    in_period.receipt_unix_secs = Some(CALENDAR_2027_START_UNIX);
    let nv = classify_pre_period_forecast(&in_period).expect("in-period nowcast");
    assert_eq!(nv.disposition, PrePeriodDisposition::NowcastUnscored);
    assert!(!nv.counted_eligible);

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

    // AM-43: endpoint-only CRPS claim refused with FPLINE-REF-617!
    let mut bad_score = base;
    bad_score.scoring_claim = ScoringClaimKind::EndpointOnlyCrps;
    assert_eq!(classify_pre_period_forecast(&bad_score).unwrap_err().refusal_code(), 617);
}
