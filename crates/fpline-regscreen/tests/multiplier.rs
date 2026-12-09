//! Synthetic arithmetic/source-boundary fixtures. These are not captured BLS
//! months, sealed FERC oracles, authority proofs or KA-RB-02 qualification.
use fpline_regscreen::multiplier::*;
use fpline_time::{AvailabilityTime, CivilDate, Instant, Month, SupportedTime, TimeInterval};
use fpline_units::{ClauseId, Rational, RoundingMode, RuntimeId, UnitError, WorldId, hash};
use fpline_units::rate_basis::{RateBasisAuthority, RateBasisAuthorityStatus, RateBasisKnowledgeCut};

fn at(year: i32, month: u8, day: u8) -> Instant {
    Instant::from_utc(CivilDate::new(year, month, day).unwrap(), 0, 0, 0).unwrap()
}
fn world() -> WorldId { WorldId::parse("shp.multiplier").unwrap() }
fn pin(label: &str, vintage: &str) -> SourcePin {
    SourcePin::from_supplied(SourcePinSpec {
        world: world(), receipt: RuntimeId::parse("rcpt_synthetic").unwrap(),
        receipt_digest: hash(label.as_bytes()), source_sha256: [17; 32],
        locator: label.into(), vintage: vintage.into(),
        publication_time: SupportedTime::at(at(2026, 5, 20)),
        available_to_decider: AvailabilityTime::at(at(2026, 5, 21)), sequence: 1,
    }).unwrap()
}
fn source_with(source: &SourcePin, change: impl FnOnce(&mut SourcePinSpec)) -> SourcePin {
    let mut spec = source.spec().clone();
    change(&mut spec);
    SourcePin::from_supplied(spec).unwrap()
}
fn monthly(year: i32, token: &str) -> MonthlySetSpec {
    let vintage = "synthetic-final-2026-05";
    MonthlySetSpec {
        series_id: "WPUFD49207".into(), calendar_year: year,
        release_vintage: vintage.into(), source: pin(&format!("monthly/{year}"), vintage),
        observations: (1..=12).map(|month| MonthlyObservation {
            series_id: "WPUFD49207".into(), period: Month::new(year, month).unwrap(),
            release_vintage: vintage.into(), raw_token: token.into(), status: ObservationStatus::Final,
            source: pin(&format!("monthly/{year}/{month}"), vintage),
        }).collect(),
    }
}
fn sets() -> (MonthlySet, MonthlySet) {
    (MonthlySet::from_supplied(monthly(2024, "257.7")).unwrap(),
        MonthlySet::from_supplied(monthly(2025, "262.8")).unwrap())
}
fn rounding() -> PinnedRounding {
    PinnedRounding { id: "synthetic.half_even@1".into(), mode: RoundingMode::HalfEven,
        source: pin("synthetic rounding rule", "synthetic-rule-1") }
}
fn notice_spec(prior: &MonthlySet, recent: &MonthlySet) -> NoticeBasisSpec {
    NoticeBasisSpec {
        context: NoticeContext {
            world: world(), cut: RateBasisKnowledgeCut {
                anchor: RuntimeId::parse("anc_synthetic").unwrap(), sequence: 100,
                at_unix_seconds: at(2026, 6, 30).unix_seconds(),
            },
            index_year: 2026, notice_version: "synthetic-2026-original".into(),
            accession: "FR-2026-09998/synthetic-arithmetic".into(), docket: "RM93-11-000".into(),
            effective: TimeInterval::new(at(2026, 7, 1), at(2027, 7, 1)).unwrap(),
            reporting_utc_offset_seconds: 0,
            notice_source: pin("notice", "synthetic-notice"),
            selection_source: pin("selected notice at cut", "synthetic-selection"),
            authority: RateBasisAuthority {
                fact: RuntimeId::parse("lf_synthetic_notice").unwrap(),
                clause: ClauseId::parse("CLAUSE-synthetic-index").unwrap(),
                status: RateBasisAuthorityStatus::Operative,
            }, history: Vec::new(),
        },
        series_id: "WPUFD49207".into(), monthly_calendar: MonthlyCalendar::CalendarYear,
        prior_monthly_set: prior.fingerprint(), recent_monthly_set: recent.fingerprint(),
        annual_precision: AnnualPrecision::PublishedFigures {
            decimal_places: 1,
            prior: PublishedAnnualFigure { year: 2024, raw_token: "257.7".into(),
                source: pin("notice/annual/2024", "synthetic-notice") },
            recent: PublishedAnnualFigure { year: 2025, raw_token: "262.8".into(),
                source: pin("notice/annual/2025", "synthetic-notice") },
        },
        adjustment_token: "PPI-FG − 0.55%".into(), signed_adjustment: Rational::new(-11, 2000).unwrap(),
        adjustment_source: pin("adjustment order", "synthetic-order"),
        multiplier_rounding: rounding(), published_multiplier_token: "1.014290".into(),
        published_multiplier_source: pin("notice/multiplier", "synthetic-notice"),
    }
}

#[test]
fn july_2026_notice_precision_and_signed_adjustment() {
    let (prior, recent) = sets();
    let basis = NoticeBasis::from_supplied(notice_spec(&prior, &recent)).unwrap();
    let result = reconstruct(&basis, &prior, &recent).unwrap();
    assert_eq!(result.exact_unrounded(), Rational::new(1_742_551, 1_718_000).unwrap());
    assert_eq!(result.matched_published_millionths(), Ok(1_014_290));
    assert_eq!(basis.derived_offset().unwrap(), Rational::new(11, 2000).unwrap());
    assert_eq!(result.prior().applied_annual_value(), Rational::new(2577, 10).unwrap());
    assert_eq!(result.recent().applied_annual_value(), Rational::new(2628, 10).unwrap());
    assert_eq!(result.residual_millionths(), Ok(0));
    assert!(!result.rounding().is_exact());
    assert_eq!(result, reconstruct(&basis, &prior, &recent).unwrap());
    assert_eq!(result.context().accession, "FR-2026-09998/synthetic-arithmetic");
}

#[test]
fn source_capture_sequence_is_independent_of_selected_notice_sequence() {
    let (prior, recent) = sets();
    let mut spec = notice_spec(&prior, &recent);
    spec.context.cut.sequence = 1;
    spec.adjustment_source = source_with(&spec.adjustment_source, |source| source.sequence = 40);
    let mut source_cut = spec.context.cut.clone(); source_cut.sequence = 40;
    assert_eq!(NoticeBasis::from_supplied(spec.clone()), Err(MultiplierError::AvailabilityLookahead));
    let basis = NoticeBasis::from_supplied_at_source_cut(spec.clone(), source_cut.clone()).unwrap();
    let result = reconstruct(&basis, &prior, &recent).unwrap();
    assert_eq!(result.matched_published_millionths(), Ok(1_014_290));
    assert_eq!(basis.context().cut.sequence, 1);
    assert_eq!(basis.source_cut().sequence, 40);
    source_cut.sequence = 39;
    assert_eq!(NoticeBasis::from_supplied_at_source_cut(spec, source_cut), Err(MultiplierError::AvailabilityLookahead));
}

#[test]
fn monthly_receipts_use_source_cap_even_when_legal_cap_is_larger() {
    let (prior, recent) = sets();
    let mut monthly = recent.spec().clone();
    monthly.observations[0].source = source_with(&monthly.observations[0].source, |source| source.sequence = 2);
    let recent = MonthlySet::from_supplied(monthly).unwrap();
    let spec = notice_spec(&prior, &recent);
    let mut source_cut = spec.context.cut.clone(); source_cut.sequence = 1;
    let basis = NoticeBasis::from_supplied_at_source_cut(spec, source_cut).unwrap();
    assert_eq!(reconstruct(&basis, &prior, &recent), Err(MultiplierError::AvailabilityLookahead));
}

#[test]
fn native_source_cut_is_fingerprinted_and_cannot_change_anchor_or_time() {
    let (prior, recent) = sets();
    let spec = notice_spec(&prior, &recent);
    let mut source_cut = spec.context.cut.clone(); source_cut.sequence = 1;
    let first = NoticeBasis::from_supplied_at_source_cut(spec.clone(), source_cut.clone()).unwrap();
    source_cut.sequence = 2;
    let second = NoticeBasis::from_supplied_at_source_cut(spec.clone(), source_cut.clone()).unwrap();
    assert_ne!(first.fingerprint(), second.fingerprint());
    assert_ne!(reconstruct(&first, &prior, &recent).unwrap().fingerprint(),
        reconstruct(&second, &prior, &recent).unwrap().fingerprint());
    source_cut.anchor = RuntimeId::parse("anc_other").unwrap();
    assert!(NoticeBasis::from_supplied_at_source_cut(spec.clone(), source_cut).is_err());
    let mut source_cut = spec.context.cut.clone(); source_cut.at_unix_seconds += 1;
    assert!(NoticeBasis::from_supplied_at_source_cut(spec, source_cut).is_err());
}

#[test]
fn published_annual_figures_bind_and_monthly_difference_is_diagnostic() {
    let prior = MonthlySet::from_supplied(monthly(2024, "258")).unwrap();
    let recent = MonthlySet::from_supplied(monthly(2025, "263")).unwrap();
    let basis = NoticeBasis::from_supplied(notice_spec(&prior, &recent)).unwrap();
    let result = reconstruct(&basis, &prior, &recent).unwrap();
    assert_eq!(result.prior().raw_monthly_mean(), Rational::from_integer(258));
    assert_eq!(result.prior().mean_minus_published(), Some(Rational::new(3, 10).unwrap()));
    assert_eq!(result.recent().mean_minus_published(), Some(Rational::new(1, 5).unwrap()));
    assert_ne!(result.raw_monthly_unrounded(), result.exact_unrounded());
    assert_eq!(result.matched_published_millionths(), Ok(1_014_290));
    assert_eq!(result.prior().rounding(), None);
}

#[test]
fn rounded_monthly_profile_averages_before_rounding() {
    let mut prior = monthly(2024, "257.74");
    prior.observations[11].raw_token = "257.14".into();
    let prior = MonthlySet::from_supplied(prior).unwrap();
    let recent = MonthlySet::from_supplied(monthly(2025, "262.8")).unwrap();
    let mut spec = notice_spec(&prior, &recent);
    spec.annual_precision = AnnualPrecision::RoundedMonthlyMean { decimal_places: 1, rounding: rounding() };
    let result = reconstruct(&NoticeBasis::from_supplied(spec).unwrap(), &prior, &recent).unwrap();
    assert_eq!(result.prior().raw_monthly_mean(), Rational::new(25_769, 100).unwrap());
    assert_eq!(result.prior().applied_annual_value(), Rational::new(2577, 10).unwrap());
    assert_eq!(result.prior().rounding().unwrap().value, 2577);
    assert_eq!(result.prior().mean_minus_published(), None);
    assert_eq!(result.matched_published_millionths(), Ok(1_014_290));
    // Premature rounding of the individual months produces a 257.65 mean,
    // whose half-even annual result is 257.6, not the correctly applied 257.7.
    assert_eq!(Rational::new(25_765, 100).unwrap().round_scaled(1, RoundingMode::HalfEven).unwrap().value, 2576);
}

#[test]
fn published_multiplier_is_only_a_comparator_and_b5_miss_remains_failed() {
    let (prior, recent) = sets();
    let mut spec = notice_spec(&prior, &recent);
    let correct = reconstruct(&NoticeBasis::from_supplied(spec.clone()).unwrap(), &prior, &recent).unwrap();
    spec.published_multiplier_token = "1.014222".into();
    let mismatch = reconstruct(&NoticeBasis::from_supplied(spec).unwrap(), &prior, &recent).unwrap();
    assert_eq!(mismatch.exact_unrounded(), correct.exact_unrounded());
    assert_eq!(mismatch.computed_millionths(), correct.computed_millionths());
    assert_eq!(mismatch.residual_millionths(), Ok(68));
    assert_eq!(mismatch.matched_published_millionths(), Err(MultiplierError::PublishedMismatch {
        computed_millionths: 1_014_290, published_millionths: 1_014_222,
    }));
    assert_ne!(mismatch.fingerprint(), correct.fingerprint());
}

#[test]
fn signed_adjustment_is_checked_against_its_own_original_token() {
    let (prior, recent) = sets();
    let mut spec = notice_spec(&prior, &recent);
    spec.signed_adjustment = Rational::new(11, 2000).unwrap();
    assert_eq!(NoticeBasis::from_supplied(spec.clone()), Err(MultiplierError::AdjustmentMismatch));
    spec.adjustment_token = "PPI-FG + 0.55%".into();
    let positive = reconstruct(&NoticeBasis::from_supplied(spec).unwrap(), &prior, &recent).unwrap();
    assert_eq!(positive.computed_millionths(), 1_025_290);
    assert!(!positive.matches_published());
    for token in ["PPI-FG", "PPI-FG --0.55%", "PPI-FG − -0.55%", "PPI-FG 0.55%", "PPI-FG minus 0.55%"] {
        let mut spec = notice_spec(&prior, &recent);
        spec.adjustment_token = token.into();
        assert!(NoticeBasis::from_supplied(spec).is_err());
    }
}

#[test]
fn unknown_precision_never_passes_because_a_diagnostic_matches() {
    let (prior, recent) = sets();
    let mut spec = notice_spec(&prior, &recent);
    spec.annual_precision = AnnualPrecision::Unstated;
    assert_eq!(NoticeBasis::from_supplied(spec), Err(MultiplierError::PrecisionUnstated));
}

#[test]
fn published_multiplier_requires_exactly_six_decimal_places() {
    let (prior, recent) = sets();
    for token in ["1.01429", "1.0142900", "1e0", "NaN", "0.000000", "-1.014290", " 1.014290", "1.014290 "] {
        let mut spec = notice_spec(&prior, &recent);
        spec.published_multiplier_token = token.into();
        assert!(NoticeBasis::from_supplied(spec).is_err(), "{token}");
    }
}

#[test]
fn all_twelve_ordinary_months_are_required_without_repair() {
    let mut missing = monthly(2024, "257.7");
    missing.observations.pop();
    assert!(MonthlySet::from_supplied(missing).is_err());
    let mut duplicate = monthly(2024, "257.7");
    duplicate.observations[11].period = Month::new(2024, 11).unwrap();
    assert!(MonthlySet::from_supplied(duplicate).is_err());
    let mut wrong_year = monthly(2024, "257.7");
    wrong_year.observations[0].period = Month::new(2025, 1).unwrap();
    assert!(MonthlySet::from_supplied(wrong_year).is_err());
    assert!(Month::new(2024, 13).is_err());
}

#[test]
fn monthly_release_permutation_is_stable_but_source_precision_is_retained() {
    let (prior, recent) = sets();
    let mut reversed = prior.spec().clone();
    reversed.observations.reverse();
    assert_eq!(MonthlySet::from_supplied(reversed).unwrap(), prior);
    let mut scaled = prior.spec().clone();
    for row in &mut scaled.observations { row.raw_token = "257.700".into(); }
    let scaled = MonthlySet::from_supplied(scaled).unwrap();
    assert_ne!(scaled.fingerprint(), prior.fingerprint());
    let original = reconstruct(&NoticeBasis::from_supplied(notice_spec(&prior, &recent)).unwrap(), &prior, &recent).unwrap();
    let scaled_result = reconstruct(&NoticeBasis::from_supplied(notice_spec(&scaled, &recent)).unwrap(), &scaled, &recent).unwrap();
    assert_eq!(original.prior().raw_monthly_mean(), scaled_result.prior().raw_monthly_mean());
    assert_eq!(original.computed_millionths(), scaled_result.computed_millionths());
    assert_eq!(scaled_result.prior_monthly_set().spec().observations[0].raw_token, "257.700");
}

#[test]
fn wrong_series_cannot_be_substituted_even_with_identical_values() {
    let (prior, recent) = sets();
    let basis = NoticeBasis::from_supplied(notice_spec(&prior, &recent)).unwrap();
    let mut adjusted = prior.spec().clone();
    adjusted.series_id = "SYNTHETIC-ADJUSTED".into();
    for row in &mut adjusted.observations { row.series_id = adjusted.series_id.clone(); }
    let adjusted = MonthlySet::from_supplied(adjusted).unwrap();
    assert_eq!(reconstruct(&basis, &adjusted, &recent), Err(MultiplierError::SeriesMismatch));
    let mut inconsistent = monthly(2024, "257.7");
    inconsistent.observations[0].series_id = "SYNTHETIC-ADJUSTED".into();
    assert_eq!(MonthlySet::from_supplied(inconsistent), Err(MultiplierError::SeriesMismatch));
}

#[test]
fn mixed_monthly_vintages_are_refused() {
    let mut spec = monthly(2024, "257.7");
    spec.observations[3].release_vintage = "another release".into();
    assert_eq!(MonthlySet::from_supplied(spec), Err(MultiplierError::MonthlyVintageMismatch));
    let mut spec = monthly(2024, "257.7");
    spec.observations[3].source = source_with(&spec.observations[3].source, |pin| pin.vintage = "another release".into());
    assert_eq!(MonthlySet::from_supplied(spec), Err(MultiplierError::MonthlyVintageMismatch));
}

#[test]
fn later_same_value_release_cannot_replace_an_exact_monthly_pin() {
    let (prior, recent) = sets();
    let basis = NoticeBasis::from_supplied(notice_spec(&prior, &recent)).unwrap();
    let mut changed = prior.spec().clone();
    changed.source = source_with(&changed.source, |source| source.receipt_digest = hash(b"other receipt"));
    let changed = MonthlySet::from_supplied(changed).unwrap();
    assert_eq!(reconstruct(&basis, &changed, &recent), Err(MultiplierError::MonthlySetMismatch));
    assert_eq!(reconstruct(&basis, &prior, &recent).unwrap().matched_published_millionths(), Ok(1_014_290));
}

#[test]
fn publication_availability_and_sequence_are_separate_cut_checks() {
    let (prior, recent) = sets();
    for field in 0..3 {
        let mut spec = notice_spec(&prior, &recent);
        spec.context.notice_source = source_with(&spec.context.notice_source, |source| match field {
            0 => source.publication_time = SupportedTime::at(at(2026, 7, 1)),
            1 => source.available_to_decider = AvailabilityTime::at(at(2026, 7, 1)),
            _ => source.sequence = 101,
        });
        assert_eq!(NoticeBasis::from_supplied(spec), Err(MultiplierError::AvailabilityLookahead));
    }
    let mut spec = notice_spec(&prior, &recent);
    spec.context.notice_source = source_with(&spec.context.notice_source, |source| source.available_to_decider = AvailabilityTime::Unknown);
    assert_eq!(NoticeBasis::from_supplied(spec), Err(MultiplierError::VintageUnspecified));
}

#[test]
fn later_monthly_release_is_rejected_even_if_explicitly_rebound() {
    let (prior, recent) = sets();
    let mut later = prior.spec().clone();
    later.observations[5].source = source_with(&later.observations[5].source, |source| {
        source.available_to_decider = AvailabilityTime::at(at(2026, 7, 1));
    });
    let later = MonthlySet::from_supplied(later).unwrap();
    let basis = NoticeBasis::from_supplied(notice_spec(&later, &recent)).unwrap();
    assert_eq!(reconstruct(&basis, &later, &recent), Err(MultiplierError::AvailabilityLookahead));
}

#[test]
fn source_world_and_notice_year_are_not_inferred_from_labels() {
    let (prior, recent) = sets();
    let mut spec = notice_spec(&prior, &recent);
    spec.context.world = WorldId::parse("shp.another").unwrap();
    assert_eq!(NoticeBasis::from_supplied(spec), Err(MultiplierError::WorldMismatch));
    let mut spec = notice_spec(&prior, &recent);
    spec.context.effective = TimeInterval::new(at(2025, 8, 1), at(2026, 7, 1)).unwrap();
    assert!(NoticeBasis::from_supplied(spec).is_err());
    let mut spec = notice_spec(&prior, &recent);
    spec.context.index_year = 2025;
    assert!(NoticeBasis::from_supplied(spec).is_err());
}

#[test]
fn supported_publication_interval_must_be_wholly_known() {
    let (prior, recent) = sets();
    let mut spec = notice_spec(&prior, &recent);
    spec.context.notice_source = source_with(&spec.context.notice_source, |source| {
        source.publication_time = SupportedTime::new(at(2026, 6, 29), at(2026, 7, 1)).unwrap();
    });
    assert_eq!(NoticeBasis::from_supplied(spec), Err(MultiplierError::AvailabilityLookahead));
}

#[test]
fn history_and_authority_are_preserved_without_status_promotion() {
    let (prior, recent) = sets();
    let mut spec = notice_spec(&prior, &recent);
    spec.context.authority.status = RateBasisAuthorityStatus::Filed;
    spec.context.history.push(NoticeHistoryEvidence {
        role: NoticeHistoryRole::Erratum, accession: "synthetic-erratum".into(),
        effective: spec.context.effective, source: pin("erratum", "synthetic-erratum"),
    });
    let result = reconstruct(&NoticeBasis::from_supplied(spec.clone()).unwrap(), &prior, &recent).unwrap();
    assert_eq!(result.context().authority.status, RateBasisAuthorityStatus::Filed);
    assert_eq!(result.context().history[0].accession, "synthetic-erratum");
    assert_eq!(result.matched_published_millionths(), Ok(1_014_290));
    spec.context.history[0].source = source_with(&spec.context.history[0].source, |source| source.sequence = 101);
    assert_eq!(NoticeBasis::from_supplied(spec), Err(MultiplierError::AvailabilityLookahead));
}

#[test]
fn history_import_order_changes_neither_identity_nor_arithmetic() {
    let (prior, recent) = sets();
    let mut spec = notice_spec(&prior, &recent);
    for role in [NoticeHistoryRole::Erratum, NoticeHistoryRole::Order] {
        spec.context.history.push(NoticeHistoryEvidence {
            role, accession: format!("synthetic-{role:?}"), effective: spec.context.effective,
            source: pin(&format!("history-{role:?}"), "history"),
        });
    }
    let original = NoticeBasis::from_supplied(spec.clone()).unwrap();
    spec.context.history.reverse();
    let permuted = NoticeBasis::from_supplied(spec).unwrap();
    assert_eq!(original, permuted);
    assert_eq!(reconstruct(&original, &prior, &recent).unwrap(), reconstruct(&permuted, &prior, &recent).unwrap());
}

#[test]
fn exact_final_rounding_tie_uses_the_supplied_frozen_rule() {
    let prior = MonthlySet::from_supplied(monthly(2024, "1.0000000")).unwrap();
    let recent = MonthlySet::from_supplied(monthly(2025, "1.0000005")).unwrap();
    let mut spec = notice_spec(&prior, &recent);
    spec.annual_precision = AnnualPrecision::PublishedFigures {
        decimal_places: 7,
        prior: PublishedAnnualFigure { year: 2024, raw_token: "1.0000000".into(), source: pin("prior figure", "notice") },
        recent: PublishedAnnualFigure { year: 2025, raw_token: "1.0000005".into(), source: pin("recent figure", "notice") },
    };
    spec.adjustment_token = "PPI-FG + 0%".into();
    spec.signed_adjustment = Rational::ZERO;
    spec.published_multiplier_token = "1.000000".into();
    let even = reconstruct(&NoticeBasis::from_supplied(spec.clone()).unwrap(), &prior, &recent).unwrap();
    assert_eq!(even.exact_unrounded(), Rational::new(2_000_001, 2_000_000).unwrap());
    assert_eq!(even.matched_published_millionths(), Ok(1_000_000));
    spec.multiplier_rounding.id = "synthetic.half_away@1".into();
    spec.multiplier_rounding.mode = RoundingMode::HalfAwayFromZero;
    let away = reconstruct(&NoticeBasis::from_supplied(spec).unwrap(), &prior, &recent).unwrap();
    assert_eq!(away.computed_millionths(), 1_000_001);
    assert!(!away.matches_published());
    assert_ne!(even.notice().fingerprint(), away.notice().fingerprint());
}

#[test]
fn every_material_source_is_exposed_to_the_admission_adapter() {
    let (prior, recent) = sets();
    let mut spec = notice_spec(&prior, &recent);
    spec.context.history.push(NoticeHistoryEvidence {
        role: NoticeHistoryRole::Order, accession: "synthetic-order".into(),
        effective: spec.context.effective, source: pin("history order", "order"),
    });
    let result = reconstruct(&NoticeBasis::from_supplied(spec).unwrap(), &prior, &recent).unwrap();
    let sources = result.material_sources();
    // 5 notice/rule/comparator sources + 1 history + 2 annual + 2 set + 24 months.
    assert_eq!(sources.len(), 34);
    for expected in ["notice", "selected notice at cut", "history order", "adjustment order",
        "synthetic rounding rule", "notice/multiplier", "notice/annual/2024", "notice/annual/2025",
        "monthly/2024", "monthly/2025", "monthly/2024/1", "monthly/2025/12"] {
        assert!(sources.iter().any(|source| source.spec().locator == expected), "{expected}");
    }
    let mut spec = notice_spec(&prior, &recent);
    spec.annual_precision = AnnualPrecision::RoundedMonthlyMean { decimal_places: 1, rounding: rounding() };
    let result = reconstruct(&NoticeBasis::from_supplied(spec).unwrap(), &prior, &recent).unwrap();
    assert_eq!(result.material_sources().len(), 32);
    assert_eq!(result.material_sources().iter().filter(|source| source.spec().locator == "synthetic rounding rule").count(), 2);
}

#[test]
fn malformed_numeric_tokens_and_source_bounds_refuse_without_echo() {
    for token in ["", "0", "-1", "1e3", "1,000", ".5", "5.", "1.2.3", "secret-canary"] {
        let mut spec = monthly(2024, "257.7");
        spec.observations[0].raw_token = token.into();
        let error = MonthlySet::from_supplied(spec).unwrap_err();
        assert!(!error.to_string().contains("secret-canary"));
    }
    let mut invalid = pin("valid", "vintage").spec().clone();
    invalid.source_sha256 = [0; 32];
    assert!(SourcePin::from_supplied(invalid).is_err());
    let mut invalid = pin("valid", "vintage").spec().clone();
    invalid.locator = "x".repeat(MAX_MULTIPLIER_TEXT_BYTES + 1);
    assert!(SourcePin::from_supplied(invalid).is_err());
    let (prior, recent) = sets();
    let mut spec = notice_spec(&prior, &recent);
    spec.context.history = (0..=MAX_NOTICE_HISTORY).map(|_| NoticeHistoryEvidence {
        role: NoticeHistoryRole::Order, accession: "order".into(),
        effective: spec.context.effective, source: pin("history", "vintage"),
    }).collect();
    assert!(NoticeBasis::from_supplied(spec).is_err());
}

#[test]
fn arithmetic_overflow_and_zero_after_rounding_fail_closed() {
    let prior = MonthlySet::from_supplied(monthly(2024, "100000000000000000000000000000000000000")).unwrap();
    let recent = MonthlySet::from_supplied(monthly(2025, "262.8")).unwrap();
    let basis = NoticeBasis::from_supplied(notice_spec(&prior, &recent)).unwrap();
    assert_eq!(reconstruct(&basis, &prior, &recent), Err(MultiplierError::Arithmetic(UnitError::Overflow)));
    let prior = MonthlySet::from_supplied(monthly(2024, "0.0001")).unwrap();
    let mut spec = notice_spec(&prior, &recent);
    spec.annual_precision = AnnualPrecision::RoundedMonthlyMean { decimal_places: 1, rounding: rounding() };
    assert!(reconstruct(&NoticeBasis::from_supplied(spec).unwrap(), &prior, &recent).is_err());
}
