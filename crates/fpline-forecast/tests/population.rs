//! BD-966. A receipt authenticates timing but cannot independently earn skill credit.
use fpline_core::CanonicalF64;
use fpline_forecast::{
    QuantitySpace, RegisteredLaw, ScoreRule,
    ledger::FilingForecastLaw,
    m0_register::M0_END_CUTOFF_2027_02_26_UTC as DEADLINE,
    population::{Eligibility, PopulationCounts, ReceiptStatus, State, TargetTiming},
    resolved_score::VerifiedReceiptWindow,
};

#[test]
fn time_bounds_require_the_whole_window() {
    for earliest in -2..=2 {
        for latest in -2..=2 {
            let window = VerifiedReceiptWindow { earliest_unix_secs: earliest, latest_unix_secs: latest };
            let supported = earliest..=latest;
            for t in -3..=3 {
                for cutoff in -3..=3 {
                    assert_eq!(window.supports_after(t, cutoff),
                        supported.contains(&t) && supported.clone().all(|s| s > cutoff));
                }
                if !supported.is_empty() {
                    let expected = if supported.clone().all(|s| s < t) { TargetTiming::Before }
                        else if supported.clone().all(|s| s >= t) { TargetTiming::InPeriod }
                        else { TargetTiming::Overlaps };
                    assert_eq!(window.target_timing(t), expected);
                }
                let at_close = VerifiedReceiptWindow {
                    earliest_unix_secs: DEADLINE + earliest, latest_unix_secs: DEADLINE + latest,
                };
                assert_eq!(at_close.within_t1_period(DEADLINE + t),
                    !supported.is_empty() && supported.clone().all(|s| t <= s && s < 0));
            }
        }
    }
}

#[test]
fn a_receipt_alone_never_admits_an_outcome() {
    use ReceiptStatus::{Missing, Unverified, Verified};
    let cases = [
        (Missing, State::Pending, "missing_receipt"),
        (Unverified, State::Excluded, "receipt_unverified"),
        (Verified(TargetTiming::Before), State::Pending, "awaiting_outcome"),
        (Verified(TargetTiming::Overlaps), State::Excluded, "receipt_not_before_target"),
        (Verified(TargetTiming::InPeriod), State::Nowcast, "in_period_receipt"),
    ];
    let mut totals = PopulationCounts::default();
    for (receipt, state, reason) in cases {
        for issued in [false, true] {
            let entry = Eligibility::unresolved(issued, receipt);
            assert_eq!(entry.state(), if issued { State::Nowcast } else { state });
            assert_eq!(entry.reason(), Some(if issued { "nowcast_at_issue" } else { reason }));
            assert_eq!(entry.refusal_code(), (receipt == Unverified).then_some(608));
            assert_eq!(entry.effective(), None);
            totals.record(entry);
        }
    }
    assert_eq!(totals, PopulationCounts { counted: 0, pending: 2, excluded: 2, nowcast: 6,
        authenticated: 6, admissible: 0, first_exclusion: Some("missing_receipt") });
}

#[test]
fn outcome_failure_keeps_timing_and_never_earns_credit() {
    for timing in [true, false] {
        for unavailable in [true, false] {
            let entry = Eligibility::unverifiable(false, timing, unavailable);
            assert_eq!(entry.authentication(), if timing { "timing_verified" } else { "not_verified" });
            assert_eq!(entry.refusal_code(), Some(608));
            assert_eq!(entry.reason(), Some(if unavailable { "verification_unavailable" } else { "verification_failed" }));
            assert_eq!(entry.state(), State::Excluded);
            assert!(!entry.admissible());
            let now = Eligibility::unverifiable(true, timing, unavailable);
            assert_eq!(now.state(), State::Nowcast);
            assert_eq!(now.reason(), Some("nowcast_at_issue"));
            assert_eq!(now.refusal_code(), Some(608));
        }
    }
}

#[test]
fn filing_contract_needs_exact_representation_quantity_and_units() {
    let law = RegisteredLaw::Gaussian {
        space: QuantitySpace::new("page700_cos", "USD").unwrap(),
        mean: CanonicalF64::new(100.0).unwrap(), std_dev: CanonicalF64::new(10.0).unwrap(),
    };
    use FilingForecastLaw::{Gaussian, Mixture, Discrete, Interval};
    assert!(Gaussian.accepts(&law, "page700_cos", "USD"));
    assert!(!Gaussian.accepts(&law, "page700_revenue", "USD"));
    assert!(!Gaussian.accepts(&law, "page700_cos", "CAD"));
    for other in [Mixture, Discrete, Interval] {
        assert!(!other.accepts(&law, "page700_cos", "USD"));
    }
    for (rule, stable) in [(ScoreRule::Crps, "crps"), (ScoreRule::Winkler, "winkler"),
        (ScoreRule::FiniteQuantile, "finite_quantile"), (ScoreRule::Brier, "brier"), (ScoreRule::Log, "log")] {
        assert_eq!(rule.as_str(), stable);
    }
}
