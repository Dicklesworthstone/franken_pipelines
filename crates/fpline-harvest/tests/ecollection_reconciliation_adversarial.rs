//! Regressions for independently identified false-completeness and provenance
//! counterexamples. All portal rows and capture admissions are synthetic.
#[path = "ecollection_common/mod.rs"]
mod common;

use common::*;
use fpline_claim::{Label, Projected};
use fpline_harvest::ecollection::*;
use std::collections::BTreeSet;

fn november() -> FeedMonth {
    FeedMonth::new(2026, 11).unwrap()
}

fn month_scope() -> FeedScope {
    FeedScope::Month { year: 2026, month: 11 }
}

fn official_row(filing_id: &str, source_class: FeedSourceClass) -> OfficialSubmission {
    OfficialSubmission {
        filing_id: filing_id.into(),
        status: "Accepted".into(),
        cid: "C000001".into(),
        form: FeedForm::Form6Q,
        year: 2026,
        period: FeedPeriod::Quarter(3),
        source_class,
    }
}

fn official(rows: Vec<OfficialSubmission>, sequence: u64, n: i64, complete: bool) -> OfficialInventory {
    let bytes = format!("synthetic admitted portal rows {rows:?}; {sequence}/{n}; complete={complete}");
    OfficialInventory::from_admitted_rows(
        november(), capture(bytes.as_bytes(), sequence, n, month_scope()), rows, complete,
    ).unwrap()
}

fn reader(snapshots: &[FeedSnapshot], official: &[OfficialInventory]) -> Disclosure {
    Disclosure::from_rights(
        snapshots.iter().map(|s| &s.capture().admission.restrictions.rights)
            .chain(official.iter().map(|s| &s.capture().admission.restrictions.rights))
            .flat_map(|rights| rights.sources().iter().copied()),
    )
}

fn cohort(snapshots: &[FeedSnapshot], official: &[OfficialInventory]) -> FeedCohort {
    let history = FeedHistory::new(snapshots.to_vec()).unwrap();
    let reader = reader(snapshots, official);
    match history.project_cohort(
        &BTreeSet::from([november()]), official, &cut(10, 30),
        &Label::public(), &reader.context(),
    ).unwrap() {
        Projected::Visible(Ok(value)) => value,
        other => panic!("expected an authorized cohort diagnostic, got {other:?}"),
    }
}

#[test]
fn agreement_of_month_sources_cannot_erase_an_already_observed_submission() {
    let snapshots = vec![
        snapshot(&[item("101", 1, "Accepted")], 1, 0, FeedScope::Current),
        snapshot(&[item("103", 3, "Accepted")], 2, 1, FeedScope::Current),
        snapshot(
            &[item("103", 3, "Accepted"), item("102", 2, "Accepted")],
            3, 2, month_scope(),
        ),
    ];
    let official = vec![official(vec![
        official_row("102", FeedSourceClass::Migrated),
        official_row("103", FeedSourceClass::Original),
    ], 4, 3, true)];
    let result = cohort(&snapshots, &official);
    assert_eq!(result.inventory().submissions().len(), 3, "usable captured rows remain visible");
    assert!(!result.complete(), "both later rosters omitted the already observed id101");
    assert!(result.months()[&november()].issues().iter().any(|issue| matches!(issue,
        MonthReconciliationIssue::MissingFromFeed { identity }
            | MonthReconciliationIssue::MissingFromOfficial { identity }
            if identity.filing_id == "101"
    )));
    assert!(!result.unresolved_gaps().is_empty());
}

#[test]
fn a_partial_official_snapshot_cannot_expand_a_conflicting_complete_roster() {
    let snapshots = vec![snapshot(
        &[item("102", 2, "Accepted"), item("101", 1, "Accepted")],
        1, 0, month_scope(),
    )];
    let first = official_row("101", FeedSourceClass::Original);
    let second = official_row("102", FeedSourceClass::Original);
    let official = vec![
        official(vec![first.clone()], 2, 1, true),
        official(vec![first, second], 3, 2, false),
    ];
    let result = cohort(&snapshots, &official);
    assert!(!result.complete());
    assert!(result.months()[&november()].issues().contains(
        &MonthReconciliationIssue::OfficialDisagreement,
    ));
}

#[test]
fn a_compatible_partial_official_snapshot_does_not_destroy_complete_evidence() {
    let snapshots = vec![snapshot(
        &[item("102", 2, "Accepted"), item("101", 1, "Accepted")],
        1, 0, month_scope(),
    )];
    let first = official_row("101", FeedSourceClass::Original);
    let second = official_row("102", FeedSourceClass::Original);
    let official = vec![
        official(vec![first.clone(), second], 2, 1, true),
        official(vec![first], 3, 2, false),
    ];
    let result = cohort(&snapshots, &official);
    assert!(result.complete(), "a proper partial subset has no contradictory evidence");
    assert_eq!(result.months()[&november()].reconciled().len(), 2);
}

#[test]
fn official_rows_cannot_use_a_zero_admission_sequence() {
    let bytes = b"synthetic unadmitted portal rows";
    let bad = capture(bytes, 0, 0, month_scope());
    assert!(OfficialInventory::from_admitted_rows(
        november(), bad, vec![official_row("101", FeedSourceClass::Original)], true,
    ).is_err());
}

#[test]
fn repeated_semantic_evidence_retains_an_exact_raw_locator_source_binding() {
    let first_bytes = feed(&[item("101", 1, "Accepted")]);
    let second_bytes = String::from_utf8(first_bytes.clone()).unwrap()
        .replace("<title>Synthetic feed</title>", "<title>Synthetic feed with a longer wrapper</title>")
        .into_bytes();
    let snapshots = vec![
        FeedSnapshot::parse(
            &first_bytes, capture(&first_bytes, 1, 0, FeedScope::Current),
        ).unwrap(),
        FeedSnapshot::parse(
            &second_bytes, capture(&second_bytes, 2, 1, FeedScope::Current),
        ).unwrap(),
    ];
    assert_eq!(snapshots[0].inventory_digest(), snapshots[1].inventory_digest());
    let history = FeedHistory::new(snapshots.clone()).unwrap();
    let reader = Disclosure::new(&snapshots);
    let inventory = match history.project(&cut(2, 10), &Label::public(), &reader.context()).unwrap() {
        Projected::Visible(Ok(value)) => value,
        other => panic!("expected inventory, got {other:?}"),
    };
    let evidence = &inventory.submissions()[0].evidence()[0];
    assert_eq!(evidence.captures().len(), 2);
    let item = evidence.item();
    let exact_source = evidence.item_capture().source_sha256;
    let original = if exact_source == sha(&first_bytes) {
        &first_bytes
    } else if exact_source == sha(&second_bytes) {
        &second_bytes
    } else {
        panic!("retained locator must name one of the original source objects")
    };
    assert_eq!(original.get(item.locator.bytes.clone()), Some(item.raw_xml.as_bytes()));
    assert_eq!(evidence.observations().len(), 2);
    for observed in evidence.observations() {
        let bytes = if observed.capture().source_sha256 == sha(&first_bytes) {
            &first_bytes
        } else if observed.capture().source_sha256 == sha(&second_bytes) {
            &second_bytes
        } else {
            panic!("every observation must keep its exact original source")
        };
        assert_eq!(
            bytes.get(observed.locator().bytes.clone()),
            Some(item.raw_xml.as_bytes()),
        );
    }
    assert_ne!(
        first_bytes.get(item.locator.bytes.clone()),
        second_bytes.get(item.locator.bytes.clone()),
        "the same span cannot be assigned indiscriminately to every semantic confirmation",
    );
}

#[test]
fn a_roster_taken_from_the_feed_it_checks_cannot_close_the_month() {
    let items = [item("102", 2, "Accepted"), item("101", 1, "Accepted")];
    let bytes = feed(&items);
    let snapshots = vec![
        snapshot(&[item("101", 1, "Accepted")], 1, 0, FeedScope::Current),
        FeedSnapshot::parse(&bytes, capture(&bytes, 2, 1, month_scope())).unwrap(),
    ];
    let rows = vec![
        official_row("101", FeedSourceClass::Original),
        official_row("102", FeedSourceClass::Original),
    ];

    // Identical rows from separate portal bytes do close it.
    let separate = cohort(&snapshots, &[official(rows.clone(), 3, 2, true)]);
    assert!(separate.months()[&november()].complete());

    for source in [bytes, feed(&[item("101", 1, "Accepted")])] {
        let copied = OfficialInventory::from_admitted_rows(
            november(), capture(&source, 3, 2, month_scope()), rows.clone(), true,
        ).unwrap();
        let result = cohort(&snapshots, &[copied]);
        assert!(!result.complete());
        assert_eq!(result.months()[&november()].issues(), [
            MonthReconciliationIssue::OfficialSharesFeedSource { source: sha(&source) },
        ]);
    }
}
