//! Civil observed dates are stored as source-bound evidence, without inventing
//! an instant, filling a list's gaps or promoting a date to a numerical total.
//! Source/issuer handoffs are synthetic, not official filing qualification.
mod common;
mod filing_common;
mod records_common;

use common::{digest, interval, scope, time};
use filing_common as fc;
use fpline_claim::*;
use fpline_money::{Ccy, Money};
use fpline_time::{AvailabilityTime, CivilDate, SupportedTime, TimeEvidence, TimeSource};
use fpline_units::{Registry, hash};
use records_common::{disclosure, known, visible};
use std::collections::BTreeSet;

fn date(value: &str) -> CivilDate { value.parse().unwrap() }
fn registry() -> Registry { Registry::new([], []).unwrap() }
fn specimen(support: FilingDateSupport, raw: &str) -> (FilingFactSpec, LegalFact) {
    let (mut spec, act) = fc::fixture(0, FilingVintage::OriginallyFiled, 11);
    spec.key.cell = fc::cell("518", "synthetic-peak-date");
    spec.value = FilingValue::date_support(support).unwrap(); spec.raw_token = raw.into();
    (spec, act)
}
fn make_fact(support: FilingDateSupport, raw: &str) -> (FilingFact, LegalFact) {
    let (spec, act) = specimen(support, raw); (fc::build(spec, &act), act)
}
fn archive(fact: &FilingFact, internal: bool) -> RecordArchive {
    let reader = disclosure(fact.world(), internal);
    visible(fact.project_archive(&reader.context()).unwrap()).unwrap()
}
fn view(fact: &FilingFact, internal: bool) -> FilingFactView {
    let reader = disclosure(fact.world(), internal);
    visible(fact.project(&reader.context()).unwrap()).unwrap()
}
fn value_start(body: &[u8]) -> usize {
    // The synthetic fixture's exact filing id immediately precedes the value.
    let mut marker = 9u32.to_le_bytes().to_vec(); marker.extend_from_slice(b"filing-11");
    let hits = body.windows(marker.len()).enumerate().filter_map(|(i, p)| (p == marker.as_slice()).then_some(i)).collect::<Vec<_>>();
    assert_eq!(hits.len(), 1); hits[0] + marker.len()
}
fn malformed(bytes: &[u8], act: &LegalFact) -> Result<FilingFact, RecordError> {
    let id = FilingFactId::parse(&format!("ff_{}", hash(bytes))).unwrap();
    FilingFact::restore(&id, &fc::world(), bytes, &registry(), act, None)
}

#[test]
fn exact_single_list_and_range_support_survives_guarded_cold_restore() {
    for (support, raw) in [
        (FilingDateSupport::Single(date("2022-02-04")), "February 4, 2022"),
        (FilingDateSupport::List(vec![date("2021-06-22"), date("2021-06-23"), date("2021-06-24")]), "06/22/2021, 06/23/2021, 06/24/2021"),
        (FilingDateSupport::InclusiveRange { start: date("2021-04-30"), end: date("2021-05-02") }, "April 30 - May 2, 2021"),
    ] {
        let (fact, act) = make_fact(support.clone(), raw); let saved = archive(&fact, false);
        let restored = FilingFact::restore(fact.id(), fact.world(), saved.body(), &registry(), &act, None).unwrap();
        assert!(restored.verify_identity()); assert_eq!(restored.id(), fact.id());
        assert_eq!(archive(&restored, false).body(), saved.body());
        let shown = view(&restored, false);
        assert_eq!(shown.value(), &FilingValueView::DateSupport(support));
        assert_eq!(shown.raw_token(), raw); assert_eq!(shown.source_sha256(), fc::source());
        assert_eq!(shown.key(), view(&fact, false).key());
        assert_eq!(shown.publication_time(), AvailabilityTime::at(time(11)));
        assert_eq!(shown.filing_act(), act.id()); assert_eq!(shown.filing_status(), LegalStatus::Filed);
    }
}

#[test]
fn listed_order_repetition_and_missing_days_remain_evidence() {
    let dates = vec![date("2021-06-24"), date("2021-06-22"), date("2021-06-24")];
    let support = FilingDateSupport::List(dates.clone());
    assert!(support.contains(date("2021-06-22"))); assert!(support.contains(date("2021-06-24")));
    assert!(!support.contains(date("2021-06-23")));
    let (fact, act) = make_fact(support, "06/24/2021, 06/22/2021, 06/24/2021");
    let saved = archive(&fact, false);
    let restored = FilingFact::restore(fact.id(), fact.world(), saved.body(), &registry(), &act, None).unwrap();
    assert_eq!(view(&restored, false).value(), &FilingValueView::DateSupport(FilingDateSupport::List(dates)));
    let range = FilingDateSupport::InclusiveRange { start: date("2021-06-22"), end: date("2021-06-24") };
    assert!(range.contains(date("2021-06-22"))); assert!(range.contains(date("2021-06-23"))); assert!(range.contains(date("2021-06-24")));
    assert!(!range.contains(date("2021-06-21"))); assert!(!range.contains(date("2021-06-25")));
}

#[test]
fn source_shape_and_list_order_change_identity_without_silent_normalization() {
    let first = date("2024-02-29"); let second = date("2024-03-02");
    let shapes = [
        FilingDateSupport::Single(first), FilingDateSupport::List(vec![first]),
        FilingDateSupport::InclusiveRange { start: first, end: first },
        FilingDateSupport::List(vec![first, second]), FilingDateSupport::List(vec![second, first]),
        FilingDateSupport::List(vec![first, first]),
    ];
    let mut ids = BTreeSet::new();
    for support in shapes {
        let (a, _) = make_fact(support.clone(), "synthetic date-token spelling");
        let (b, _) = make_fact(support, "synthetic date-token spelling");
        assert_eq!(a.id(), b.id()); assert!(ids.insert(a.id().clone()));
    }
    assert_eq!(ids.len(), 6);
}

#[test]
fn checked_date_support_bounds_and_nonempty_raw_tokens_are_required() {
    let day = date("2024-02-29");
    assert!(FilingValue::date_support(FilingDateSupport::List(vec![])).is_err());
    assert!(FilingValue::date_support(FilingDateSupport::List(vec![day; MAX_FILING_DATE_MEMBERS + 1])).is_err());
    let support = FilingDateSupport::List(vec![day; MAX_FILING_DATE_MEMBERS]);
    let (fact, act) = make_fact(support.clone(), "synthetic bounded date list"); let saved = archive(&fact, false);
    let restored = FilingFact::restore(fact.id(), fact.world(), saved.body(), &registry(), &act, None).unwrap();
    assert_eq!(view(&restored, false).value(), &FilingValueView::DateSupport(support));
    assert!(FilingValue::date_support(FilingDateSupport::InclusiveRange { start: date("2024-03-01"), end: day }).is_err());
    let (spec, act) = specimen(FilingDateSupport::Single(day), "");
    assert!(FilingFact::from_admitted_act(spec, &act, &fc::restrictions(), &Label::public()).is_err());
}

#[test]
fn civil_extremes_remain_dates_without_timezone_or_next_day_overflow() {
    for day in [date("0001-01-01"), date("2024-02-29"), date("9999-12-31")] {
        let (fact, act) = make_fact(FilingDateSupport::Single(day), &day.to_string()); let saved = archive(&fact, false);
        let restored = FilingFact::restore(fact.id(), fact.world(), saved.body(), &registry(), &act, None).unwrap();
        assert_eq!(view(&restored, false).value(), &FilingValueView::DateSupport(FilingDateSupport::Single(day)));
    }
}

#[test]
fn civil_support_appends_value_tag_four_and_has_exact_known_wire_shapes() {
    let day = date("2024-02-29");
    let mut single = vec![4, 0, 10, 0, 0, 0]; single.extend_from_slice(b"2024-02-29");
    let mut list = vec![4, 1, 1, 0, 0, 0, 10, 0, 0, 0]; list.extend_from_slice(b"2024-02-29");
    let mut range = vec![4, 2, 10, 0, 0, 0]; range.extend_from_slice(b"2024-02-29");
    range.extend_from_slice(&[10, 0, 0, 0]); range.extend_from_slice(b"2024-02-29");
    for (support, expected) in [(FilingDateSupport::Single(day), single),
        (FilingDateSupport::List(vec![day]), list), (FilingDateSupport::InclusiveRange { start: day, end: day }, range)] {
        let (fact, _) = make_fact(support, "synthetic date wire case"); let saved = archive(&fact, false);
        let at = value_start(saved.body()); assert_eq!(&saved.body()[at..at + expected.len()], expected.as_slice());
    }
    for (value, raw, tag) in [
        (FilingValue::quantity(&common::energy(1)).unwrap(), "1", 0),
        (FilingValue::money(Money::new(Ccy::Usd, 100)), "1.00", 1),
        (FilingValue::nil(scope("source-nil")), "", 2),
        (FilingValue::withdrawn(scope("explicit-withdrawal")), "withdrawn", 3),
    ] {
        let (mut spec, act) = fc::fixture(0, FilingVintage::OriginallyFiled, 11); spec.value = value; spec.raw_token = raw.into();
        let saved = archive(&fc::build(spec, &act), false); assert_eq!(saved.body()[value_start(saved.body())], tag);
    }
}

#[test]
fn archive_rejects_invalid_civil_dates_and_unknown_shape_tags_after_rehash() {
    let (fact, act) = make_fact(FilingDateSupport::Single(date("2024-02-29")), "February 29, 2024");
    let saved = archive(&fact, false); let at = value_start(saved.body());
    for invalid in ["2023-02-29", "2024-13-01", "2024-00-29", "0000-01-01", "2024/02/29", "2024-2-029"] {
        let mut bytes = saved.body().to_vec(); bytes[at + 6..at + 16].copy_from_slice(invalid.as_bytes());
        assert!(malformed(&bytes, &act).is_err(), "accepted {invalid}");
    }
    let mut unknown = saved.body().to_vec(); unknown[at + 1] = 255;
    assert!(malformed(&unknown, &act).is_err());
    let mut huge_text = saved.body().to_vec(); huge_text[at + 2..at + 6].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(malformed(&huge_text, &act).is_err());
}

#[test]
fn archive_rejects_empty_count_bombs_reversed_ranges_and_truncated_payloads() {
    let (fact, act) = make_fact(FilingDateSupport::List(vec![date("2021-04-30"), date("2021-05-02")]), "April 30, May 2, 2021");
    let saved = archive(&fact, false); let at = value_start(saved.body());
    for count in [0, (MAX_FILING_DATE_MEMBERS + 1) as u32, u32::MAX] {
        let mut bytes = saved.body().to_vec(); bytes[at + 2..at + 6].copy_from_slice(&count.to_le_bytes());
        assert!(malformed(&bytes, &act).is_err());
    }
    let (fact, act) = make_fact(FilingDateSupport::InclusiveRange { start: date("2021-04-30"), end: date("2021-05-02") }, "April 30 - May 2, 2021");
    let saved = archive(&fact, false); let at = value_start(saved.body());
    let mut reversed = saved.body().to_vec();
    reversed[at + 6..at + 16].copy_from_slice(b"2021-05-02");
    reversed[at + 20..at + 30].copy_from_slice(b"2021-04-30");
    assert!(malformed(&reversed, &act).is_err());
    for end in at..at + 30 { assert!(malformed(&saved.body()[..end], &act).is_err()); }
    let mut trailing = saved.body().to_vec(); trailing.push(0);
    assert!(malformed(&trailing, &act).is_err());
}

#[test]
fn corrected_date_interpretation_preserves_ancestry_source_vintage_and_restrictions() {
    let (mut spec, act) = specimen(FilingDateSupport::Single(date("2021-04-30")), "April 30 - May 2, 2021");
    spec.confidentiality = Label::new([Restriction::Internal]).unwrap();
    let first = fc::build(spec.clone(), &act);
    let corrected = FilingDateSupport::InclusiveRange { start: date("2021-04-30"), end: date("2021-05-02") };
    spec.value = FilingValue::date_support(corrected.clone()).unwrap(); spec.extraction = fc::parser("v2");
    spec.confidentiality = Label::public();
    let second = FilingFact::reextract(&first, spec, &act, &fc::restrictions(), &Label::public()).unwrap();
    let saved = archive(&second, true);
    assert!(FilingFact::restore(second.id(), second.world(), saved.body(), &registry(), &act, None).is_err());
    let restored = FilingFact::restore(second.id(), second.world(), saved.body(), &registry(), &act, Some(&first)).unwrap();
    let shown = view(&restored, true);
    assert_eq!(shown.supersedes_extraction(), Some(first.id())); assert_eq!(shown.key(), view(&first, true).key());
    assert_eq!(shown.source_sha256(), fc::source()); assert_eq!(shown.raw_token(), "April 30 - May 2, 2021");
    assert_eq!(shown.value(), &FilingValueView::DateSupport(corrected));
    assert_eq!(view(&first, true).value(), &FilingValueView::DateSupport(FilingDateSupport::Single(date("2021-04-30"))));
    let reader = disclosure(restored.world(), false);
    assert!(matches!(restored.project(&reader.context()).unwrap(), Projected::NotFound));
    assert!(matches!(restored.project_archive(&reader.context()).unwrap(), Projected::NotFound));
}

#[test]
fn reported_civil_support_cannot_become_a_numeric_interval_total() {
    for support in [FilingDateSupport::Single(date("2021-04-30")),
        FilingDateSupport::List(vec![date("2021-04-30"), date("2021-05-02")]),
        FilingDateSupport::InclusiveRange { start: date("2021-04-30"), end: date("2021-05-02") }] {
        let (fact, _) = make_fact(support, "synthetic civil support");
        let history = FilingHistory::from_admitted(FilingDecisionScope { world: fc::world(), context: scope("dates-context"),
            principal: scope("decider"), observation_policy: digest("synthetic date reporting policy") },
            vec![AdmittedFilingFact { fact: fact.clone(), admission: FilingAdmission { sequence: 1, ordinal: 0,
                available_to_decider: AvailabilityTime::at(time(11)), witness: digest("synthetic date admission"),
                restrictions: fc::restrictions() }, public_proof: None }], vec![], vec![]).unwrap();
        let reader = disclosure(fact.world(), false);
        let query = FilingQuery { cell: view(&fact, false).key().cell.clone(), policy: Some(FilingVintagePolicy::LatestAsKnownAt(time(150))),
            cut: known(1, 150), parser: fc::parser("v1"), mode: FilingReadMode::Operational, require_fact: None };
        let Projected::Visible(selection) = history.project(&query, &reader.context()).unwrap() else { panic!("selection required") };
        let selection = selection.unwrap();
        let timing = FilingClaimTiming { collection_time: SupportedTime::at(time(12)),
            record_time: TimeEvidence::new(TimeSource::Filing, time(14), Some(1)).unwrap(), validity: interval(0, 2000), review_by: None };
        let total = FilingIntervalTotalAdmission { fact: fact.id().clone(), admission: FilingAdmission { sequence: 1, ordinal: 1,
            available_to_decider: AvailabilityTime::at(time(15)), witness: digest("unsupported date total"), restrictions: fc::restrictions() } };
        let Projected::Visible(numeric) = selection.project_reported_numeric(&timing, &total, &registry(), &reader.context()).unwrap()
            else { panic!("guarded typed refusal required") };
        assert_eq!(numeric.unwrap_err().refusal_code(), Some(105));
        let Projected::Visible(claim) = selection.project_reported_claim(&timing, &total, &registry(), &reader.context()).unwrap()
            else { panic!("guarded typed refusal required") };
        assert_eq!(claim.unwrap_err().refusal_code(), Some(105));
    }
}
