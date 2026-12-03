mod ecollection_common;
use ecollection_common::*;
use fpline_claim::{Label, Projected};
use fpline_harvest::ecollection::*;
use std::{collections::BTreeSet, fmt::Debug};

fn visible<T: Debug>(value: Projected<Result<T, FeedHistoryError>>) -> T {
    match value {
        Projected::Visible(Ok(value)) => value,
        other => panic!("expected authorized view, got {other:?}"),
    }
}
fn current(rows: &[(u32, u8)], sequence: u64, time: i64) -> FeedSnapshot {
    snapshot(&rows.iter().map(|(id, day)| item(&id.to_string(), *day, "Accepted")).collect::<Vec<_>>(),
        sequence, time, FeedScope::Current)
}
fn month_rows(rows: &[(u32, u8)], sequence: u64, time: i64) -> FeedSnapshot {
    snapshot(&rows.iter().map(|(id, day)| item(&id.to_string(), *day, "Accepted")).collect::<Vec<_>>(),
        sequence, time, FeedScope::Month { year: 2026, month: 11 })
}
fn november() -> FeedMonth { FeedMonth::new(2026, 11).unwrap() }
fn official_row(id: u32, class: FeedSourceClass) -> OfficialSubmission {
    OfficialSubmission {
        filing_id: id.to_string(), status: "Accepted".into(), cid: "C000001".into(),
        form: FeedForm::Form6Q, year: 2026, period: FeedPeriod::Quarter(3), source_class: class,
    }
}
fn official(
    month: FeedMonth, rows: Vec<OfficialSubmission>, sequence: u64, time: i64, complete: bool,
) -> OfficialInventory {
    // Explicit synthetic source-owner rows, not a pretend portal wire parser.
    let bytes = format!("synthetic inventory {month:?} {rows:?} {sequence}/{time} {complete}");
    let capture = capture(bytes.as_bytes(), sequence, time,
        FeedScope::Month { year: month.year(), month: month.month() });
    OfficialInventory::from_admitted_rows(month, capture, rows, complete).unwrap()
}
fn reader(feeds: &[FeedSnapshot], official: &[OfficialInventory]) -> Disclosure {
    Disclosure::from_rights(
        feeds.iter().flat_map(|s| s.capture().admission.restrictions.rights.sources().iter().copied())
            .chain(official.iter().flat_map(|s| s.capture().admission.restrictions.rights.sources().iter().copied()))
    )
}
fn inventory(feeds: &[FeedSnapshot]) -> FeedInventory {
    let reader = Disclosure::new(feeds);
    visible(FeedHistory::new(feeds.to_vec()).unwrap()
        .project(&cut(100, 100), &Label::public(), &reader.context()).unwrap())
}
fn cohort(
    feeds: &[FeedSnapshot], official: &[OfficialInventory], months: BTreeSet<FeedMonth>,
) -> FeedCohort {
    let reader = reader(feeds, official);
    visible(FeedHistory::new(feeds.to_vec()).unwrap()
        .project_cohort(&months, official, &cut(100, 100), &Label::public(), &reader.context()).unwrap())
}

#[test]
fn suffix_prefix_overlap_accepts_tail_eviction_and_retains_prior_submissions() {
    let old = current(&[(4, 4), (3, 3), (2, 2)], 1, 0);
    let new = current(&[(5, 5), (4, 4), (3, 3)], 2, 10);
    let view = inventory(&[old, new]);
    assert_eq!(view.submissions().len(), 4);
    assert!(view.submissions().iter().any(|row| row.filing_id() == "2"));
    let step = &view.transitions()[0];
    assert!(step.continuous());
    assert!(step.coverage_advanced());
    assert_eq!(step.overlap_len(), 2);
    assert_eq!(step.newly_exposed(), &[FeedIdentity { filing_id: "5".into(), status: "Accepted".into() }]);
    assert!(view.gaps().is_empty());
}

#[test]
fn a_noncontiguous_shared_roster_is_not_overlap() {
    let old = current(&[(4, 4), (3, 3), (2, 2)], 1, 0);
    let new = current(&[(5, 5), (4, 4), (2, 2)], 2, 10);
    let view = inventory(&[old, new]);
    assert!(!view.transitions()[0].continuous());
    assert!(!view.transitions()[0].coverage_advanced());
    assert_eq!(view.transitions()[0].overlap_len(), 0);
    assert_eq!(view.gaps()[0].reason(), FeedCoverageGapReason::Discontinuity);
    assert!(view.submissions().iter().any(|row| row.filing_id() == "3"));
}

#[test]
fn disjoint_windows_pin_both_admissions_and_the_publisher_time_brackets() {
    let old = current(&[(4, 4), (3, 3), (2, 2)], 1, 0);
    let new = current(&[(7, 7), (6, 6), (5, 5)], 2, 10);
    let view = inventory(&[old.clone(), new.clone()]);
    let gap = &view.gaps()[0];
    assert_eq!(gap.before().unwrap().fingerprint, old.fingerprint());
    assert_eq!(gap.after().fingerprint, new.fingerprint());
    assert_eq!(gap.before().unwrap().admission_sequence, 1);
    assert_eq!(gap.after().admission_sequence, 2);
    assert_eq!(gap.affected_months(), &BTreeSet::from([november()]));
    assert_eq!(gap.unresolved_interval(),
        Some((old.items()[0].publication.instant, new.items()[2].publication.instant)));
    let brackets: BTreeSet<_> = gap.brackets().iter().map(|id| id.filing_id.as_str()).collect();
    assert_eq!(brackets, BTreeSet::from(["4", "5"]));
}

#[test]
fn tied_or_contradictory_publication_order_never_advances_coverage() {
    let old = current(&[(4, 4), (3, 3), (2, 2)], 1, 0);
    let tied = current(&[(6, 5), (5, 5), (4, 4)], 2, 10);
    let view = inventory(&[old.clone(), tied]);
    assert_eq!(view.gaps()[0].reason(), FeedCoverageGapReason::AmbiguousSourceOrder);
    assert!(!view.transitions()[0].coverage_advanced());
    let changed = item("5", 5, "Accepted")
        .replace("2026-11-05T12:00:00Z", "2026-11-05T12:00:01Z");
    let contradictory = snapshot(&[changed, item("4", 4, "Accepted"), item("3", 3, "Accepted")],
        2, 10, FeedScope::Current);
    let view = inventory(&[old, contradictory]);
    assert_eq!(view.gaps()[0].reason(), FeedCoverageGapReason::AmbiguousSourceOrder);
}

#[test]
fn repeat_poll_has_no_new_coverage_and_canonical_inventory_deduplicates_pages() {
    let first = current(&[(4, 4), (3, 3), (2, 2)], 1, 0);
    let repeat = current(&[(4, 4), (3, 3), (2, 2)], 2, 10);
    let before = inventory(std::slice::from_ref(&first));
    let after = inventory(&[first, repeat]);
    assert_eq!(before.inventory_digest(), after.inventory_digest());
    assert_ne!(before.fingerprint(), after.fingerprint());
    assert!(after.transitions()[0].continuous());
    assert!(!after.transitions()[0].coverage_advanced());
    assert_eq!(after.submissions()[0].first_seen(), at(0));
    assert_eq!(after.submissions()[0].evidence().len(), 1);
    assert_eq!(after.submissions()[0].evidence()[0].captures().len(), 2);
    assert!(after.submissions()[0].evidence()[0].item().publication.instant < at(0));
}

#[test]
fn an_unparsed_new_prefix_is_an_explicit_gap_and_keeps_usable_older_rows() {
    let old = current(&[(4, 4), (3, 3), (2, 2)], 1, 0);
    let broken = item("5", 5, "Accepted").replace("<ferc:CID>C000001</ferc:CID>", "");
    let new = snapshot(&[broken, item("4", 4, "Accepted"), item("3", 3, "Accepted")],
        2, 10, FeedScope::Current);
    assert_eq!(new.gaps().len(), 1);
    let view = inventory(&[old, new]);
    assert_eq!(view.gaps()[0].reason(), FeedCoverageGapReason::MalformedItem);
    assert_eq!(view.parse_gaps().len(), 1);
    assert_eq!(view.submissions().len(), 3);
    assert!(!view.transitions()[0].continuous());
}

#[test]
fn a_month_feed_alone_cannot_close_a_rollover_gap() {
    let feeds = [
        current(&[(4, 4), (3, 3), (2, 2)], 1, 0),
        current(&[(7, 7), (6, 6), (5, 5)], 2, 10),
        month_rows(&[(7, 7), (6, 6), (5, 5), (4, 4), (3, 3), (2, 2)], 3, 20),
    ];
    let view = inventory(&feeds);
    assert_eq!(view.transitions().len(), 1);
    assert_eq!(view.gaps().len(), 1);
    let result = cohort(&feeds, &[], BTreeSet::from([november()]));
    assert!(!result.complete());
    assert_eq!(result.unresolved_gaps().len(), 1);
    assert!(result.months()[&november()].issues().contains(&MonthReconciliationIssue::MissingOfficial));
}

#[test]
fn complete_official_roster_reconciles_every_exact_month_identity_and_status() {
    let feeds = [
        current(&[(4, 4), (3, 3), (2, 2)], 1, 0),
        current(&[(7, 7), (6, 6), (5, 5)], 2, 10),
        month_rows(&[(7, 7), (6, 6), (5, 5), (4, 4), (3, 3), (2, 2)], 3, 20),
        // An overlapping repeated month page must not count identities twice.
        month_rows(&[(4, 4), (3, 3), (2, 2)], 4, 30),
    ];
    let source = official(november(),
        (2..=7).map(|id| official_row(id, FeedSourceClass::Original)).collect(),
        5, 40, true);
    let result = cohort(&feeds, &[source], BTreeSet::from([november()]));
    assert!(result.complete());
    assert!(result.unresolved_gaps().is_empty());
    assert_eq!(result.months()[&november()].reconciled().len(), 6);
    // RSS classification stays Unknown. The known Original class is a
    // separate, source-bearing official inventory handoff.
    assert!(result.inventory().submissions().iter().all(|row| {
        row.evidence().iter().all(|e| e.item().source_class == FeedSourceClass::Unknown)
    }));
}

#[test]
fn migrated_rows_never_fill_a_missing_original() {
    let feeds = [month_rows(&[(2, 2)], 1, 0)];
    let source = official(november(), vec![
        official_row(1, FeedSourceClass::Original),
        official_row(2, FeedSourceClass::Migrated),
    ], 2, 10, true);
    let result = cohort(&feeds, &[source], BTreeSet::from([november()]));
    assert!(!result.complete());
    assert!(result.months()[&november()].issues().iter().any(|issue| {
        matches!(issue, MonthReconciliationIssue::MissingFromFeed { identity } if identity.filing_id == "1")
    }));
    assert_eq!(result.months()[&november()].reconciled(),
        &BTreeSet::from([official_row(2, FeedSourceClass::Migrated)]));
}

#[test]
fn unknown_class_cannot_satisfy_conflicting_original_and_migrated_evidence() {
    let feeds = [month_rows(&[(1, 1)], 1, 0)];
    for classes in [
        vec![FeedSourceClass::Original, FeedSourceClass::Migrated],
        vec![FeedSourceClass::Unknown],
    ] {
        let source = official(november(), classes.into_iter().map(|class| official_row(1, class)).collect(),
            2, 10, true);
        let result = cohort(&feeds, &[source], BTreeSet::from([november()]));
        assert!(!result.complete());
        assert!(result.months()[&november()].issues().iter().any(|issue| {
            matches!(issue, MonthReconciliationIssue::SourceClassConflict { identity } if identity.filing_id == "1")
        }));
    }
}

#[test]
fn changed_status_is_visible_in_both_directions_and_is_not_an_identity_match() {
    let feeds = [month_rows(&[(1, 1)], 1, 0)];
    let mut amended = official_row(1, FeedSourceClass::Amended);
    amended.status = "Amended".into();
    let source = official(november(), vec![amended], 2, 10, true);
    let result = cohort(&feeds, &[source], BTreeSet::from([november()]));
    let issues = result.months()[&november()].issues();
    assert!(issues.iter().any(|issue| matches!(issue,
        MonthReconciliationIssue::MissingFromFeed { identity } if identity.status == "Amended")));
    assert!(issues.iter().any(|issue| matches!(issue,
        MonthReconciliationIssue::MissingFromOfficial { identity } if identity.status == "Accepted")));
    assert!(!result.complete());
}

#[test]
fn descriptor_conflicts_keep_all_evidence_and_cannot_cherry_pick_a_matching_row() {
    let first = item("1", 1, "Accepted");
    let incompatible = first.replace("C000001", "C000002");
    let feeds = [snapshot(&[first, incompatible], 1, 0,
        FeedScope::Month { year: 2026, month: 11 })];
    let source = official(november(), vec![official_row(1, FeedSourceClass::Original)], 2, 10, true);
    let result = cohort(&feeds, &[source], BTreeSet::from([november()]));
    assert_eq!(result.inventory().submissions()[0].evidence().len(), 2);
    assert!(!result.complete());
    assert!(result.months()[&november()].issues().iter().any(|issue| {
        matches!(issue, MonthReconciliationIssue::DescriptorConflict { identity } if identity.filing_id == "1")
    }));
}

#[test]
fn partial_or_disagreeing_official_inventories_never_become_complete() {
    let feeds = [month_rows(&[(2, 2), (1, 1)], 1, 0)];
    let rows = vec![official_row(1, FeedSourceClass::Original), official_row(2, FeedSourceClass::Original)];
    let partial = official(november(), rows.clone(), 2, 10, false);
    let result = cohort(&feeds, &[partial], BTreeSet::from([november()]));
    assert!(!result.complete());
    assert!(result.months()[&november()].issues().contains(&MonthReconciliationIssue::IncompleteOfficial));
    let complete = official(november(), rows, 2, 10, true);
    let disagreeing = official(november(), vec![official_row(2, FeedSourceClass::Original)], 3, 20, true);
    let result = cohort(&feeds, &[complete, disagreeing], BTreeSet::from([november()]));
    assert!(!result.complete());
    assert!(result.months()[&november()].issues().contains(&MonthReconciliationIssue::OfficialDisagreement));
}

fn october_item(id: &str, day: u8, weekday: &str) -> String {
    item(id, 1, "Accepted")
        .replace("Sun, 01 Nov 2026", &format!("{weekday}, {day:02} Oct 2026"))
        .replace("2026-11-01T", &format!("2026-10-{day:02}T"))
        .replace("11/1/2026", &format!("10/{day}/2026"))
}

#[test]
fn every_affected_month_is_required_before_a_multimonth_gap_closes() {
    let october = FeedMonth::new(2026, 10).unwrap();
    let october_items = [october_item("3", 31, "Sat"), october_item("2", 30, "Fri")];
    let older = snapshot(&october_items, 1, 0, FeedScope::Current);
    let newer = current(&[(6, 3), (5, 2)], 2, 10);
    let november_feed = month_rows(&[(6, 3), (5, 2)], 3, 20);
    let november_official = official(november(), vec![
        official_row(5, FeedSourceClass::Original), official_row(6, FeedSourceClass::Original),
    ], 4, 30, true);
    let months = BTreeSet::from([october, november()]);
    let partial = cohort(&[older.clone(), newer.clone(), november_feed.clone()],
        std::slice::from_ref(&november_official), months.clone());
    assert!(!partial.complete());
    assert_eq!(partial.unresolved_gaps()[0].affected_months(), &months);
    assert!(partial.months()[&october].issues().contains(&MonthReconciliationIssue::MissingFeed));
    let october_feed = snapshot(&october_items, 5, 40, FeedScope::Month { year: 2026, month: 10 });
    let october_official = official(october, vec![
        official_row(2, FeedSourceClass::Original), official_row(3, FeedSourceClass::Original),
    ], 6, 50, true);
    let full = cohort(&[older, newer, november_feed, october_feed],
        &[november_official, october_official], months);
    assert!(full.complete());
}

#[test]
fn a_later_official_recovery_does_not_rewrite_the_earlier_cut() {
    let feeds = [month_rows(&[(1, 1)], 1, 0)];
    let source = official(november(), vec![official_row(1, FeedSourceClass::Original)], 2, 20, true);
    let history = FeedHistory::new(feeds.to_vec()).unwrap();
    let reader = reader(&feeds, std::slice::from_ref(&source));
    let months = BTreeSet::from([november()]);
    let early = visible(history.project_cohort(&months, std::slice::from_ref(&source),
        &cut(1, 10), &Label::public(), &reader.context()).unwrap());
    assert!(!early.complete());
    assert!(early.months()[&november()].issues().contains(&MonthReconciliationIssue::MissingOfficial));
    let late = visible(history.project_cohort(&months, &[source],
        &cut(2, 30), &Label::public(), &reader.context()).unwrap());
    assert!(late.complete());
}

#[test]
fn current_poll_timestamp_ties_do_not_invent_a_capture_order() {
    let old = current(&[(4, 4), (3, 3), (2, 2)], 1, 0);
    let new = current(&[(5, 5), (4, 4), (3, 3)], 2, 0);
    let view = inventory(&[old, new]);
    assert_eq!(view.gaps()[0].reason(), FeedCoverageGapReason::AmbiguousCaptureOrder);
    assert!(!view.transitions()[0].coverage_advanced());
}

#[test]
fn publisher_civil_and_utc_months_are_both_required_at_an_offset_boundary() {
    let november_item = item("30", 30, "Accepted")
        .replace("Mon, 30 Nov 2026 12:00:00 +0000", "Mon, 30 Nov 2026 23:30:00 -0500")
        .replace("2026-11-30T12:00:00Z", "2026-11-30T23:30:00-05:00");
    let december_item = item("32", 2, "Accepted")
        .replace("Mon, 02 Nov 2026", "Wed, 02 Dec 2026")
        .replace("2026-11-02T", "2026-12-02T")
        .replace("11/2/2026", "12/2/2026");
    let december = FeedMonth::new(2026, 12).unwrap();
    let older = snapshot(std::slice::from_ref(&november_item), 1, 0, FeedScope::Current);
    let newer = snapshot(std::slice::from_ref(&december_item), 2, 10, FeedScope::Current);
    let december_feed = snapshot(&[december_item, november_item.clone()], 3, 20,
        FeedScope::Month { year: 2026, month: 12 });
    let december_official = official(december, vec![
        official_row(30, FeedSourceClass::Original), official_row(32, FeedSourceClass::Original),
    ], 4, 30, true);
    let partial = cohort(&[older.clone(), newer.clone(), december_feed.clone()],
        std::slice::from_ref(&december_official), BTreeSet::from([december]));
    assert!(partial.months()[&december].complete());
    assert!(!partial.complete());
    assert_eq!(partial.unresolved_gaps()[0].affected_months(), &BTreeSet::from([november(), december]));
    let november_feed = snapshot(&[november_item], 5, 40,
        FeedScope::Month { year: 2026, month: 11 });
    let november_official = official(november(), vec![official_row(30, FeedSourceClass::Original)],
        6, 50, true);
    let full = cohort(&[older, newer, december_feed, november_feed],
        &[december_official, november_official], BTreeSet::from([november(), december]));
    assert!(full.complete());
}

#[test]
fn an_empty_intermediate_window_cannot_supply_a_bounded_publication_interval() {
    let feeds = [
        current(&[(4, 4), (3, 3), (2, 2)], 1, 0),
        snapshot(&[], 2, 10, FeedScope::Current),
        current(&[(7, 7), (6, 6), (5, 5)], 3, 20),
        month_rows(&[(7, 7), (6, 6), (5, 5), (4, 4), (3, 3), (2, 2)], 4, 30),
    ];
    let source = official(november(),
        (2..=7).map(|id| official_row(id, FeedSourceClass::Original)).collect(),
        5, 40, true);
    let result = cohort(&feeds, &[source], BTreeSet::from([november()]));
    assert!(result.months()[&november()].complete());
    assert!(!result.complete(), "the empty window cannot bound its unknown publication interval");
    assert!(result.unresolved_gaps().iter().any(|gap| {
        gap.reason() == FeedCoverageGapReason::EmptyWindow
            && gap.affected_months().is_empty()
            && gap.unresolved_interval().is_none()
    }));
}
