//! Synthetic source/admission inputs through the real WNGSR parser and guards.
//! These are not live observations or authenticated first-publication evidence.
#[path = "eia_common/mod.rs"]
mod common;
use common::{csv, report, sha};
use common::history::*;
use fpline_claim::*;
use fpline_harvest::eia::*;
use fpline_time::{AvailabilityTime, SupportedTime};
use fpline_units::Rational;

fn visible_changes(value: Projected<Result<WngsrChangeSeriesView, WngsrHistoryError>>) -> WngsrChangeSeriesView {
    match value {
        Projected::Visible(Ok(value)) => value,
        other => panic!("expected WNGSR change series, got {other:?}"),
    }
}
fn read(history: &WngsrHistory, sequence: u64, n: i64, disclosure: &Disclosure) -> WngsrChangeSeriesView {
    visible_changes(history.project_region_changes(WngsrRegion::East, WngsrVintagePolicy::LatestAsKnownAt,
        &cut(sequence, n), &Label::public(), &disclosure.context()).unwrap())
}
fn value(row: &WngsrSelectedChange) -> Option<Rational> { row.net_change().unannotated_value().unwrap() }
fn exact(n: i128, d: u128) -> Rational { Rational::new(n, d).unwrap() }

#[test]
fn reported_change_keeps_its_exact_field_and_only_the_current_week() {
    let bytes = csv(&report());
    let captured = snapshot(&bytes, 1, 0);
    let disclosure = Disclosure::new(std::slice::from_ref(&captured));
    let history = WngsrHistory::new(vec![captured.clone()]).unwrap();
    let changes = read(&history, 1, 10, &disclosure);
    assert_eq!(changes.observations().len(), 1);
    assert!(changes.observation(date(11, 20)).is_none());
    let row = changes.last_available().unwrap();
    assert_eq!(row.region(), WngsrRegion::East);
    assert_eq!(row.previous_week_ending(), date(11, 20));
    assert_eq!(row.week_ending(), date(11, 27));
    assert_eq!(value(row), Some(exact(137, 4)));
    assert_eq!(row.net_change().unit, WngsrUnit::BillionCubicFeet);
    assert_eq!(row.net_change(), &captured.report().row(WngsrRegion::East).unwrap().net_change);
    assert_eq!(&bytes[row.net_change().field.bytes.clone()], row.net_change().field.raw_token.as_bytes());
    assert!(row.net_change().locator.contains("record=8;column=8"));
    assert_eq!(row.capture(), captured.capture());
    assert_eq!(row.capture().source_sha256, sha(&bytes));
    assert_eq!(row.snapshot_fingerprint(), captured.fingerprint());
    assert_eq!(row.first_retained_publication().snapshot, captured.fingerprint());
    assert_eq!(changes.scope(), &captured.capture().scope);
    assert_eq!(changes.cut(), &cut(1, 10));
    let stocks = visible(history.project_region(WngsrRegion::East, WngsrVintagePolicy::LatestAsKnownAt,
        &cut(1, 10), &Label::public(), &disclosure.context()).unwrap());
    assert_ne!(changes.fingerprint(), stocks.fingerprint());
    assert_eq!(changes.material_sources(), stocks.material_sources());
    assert_eq!(changes.material_witnesses(), stocks.material_witnesses());
    assert_eq!(changes.source_restrictions(), stocks.source_restrictions());
}

#[test]
fn rolling_stock_revisions_cannot_change_an_earlier_reported_net_change() {
    let first = snapshot(&csv(&report()), 1, 0);
    let mut next = next_report(); next[7][7] = "42.75".into();
    let later = snapshot(&csv(&next), 2, 20);
    let entries = vec![first.clone(), later.clone()];
    let disclosure = Disclosure::new(&entries);
    let history = WngsrHistory::new(entries).unwrap();
    let changes = read(&history, 2, 30, &disclosure);
    assert_eq!(changes.observations().iter().map(|row| row.week_ending()).collect::<Vec<_>>(),
        vec![date(11, 27), date(12, 4)]);
    let older = changes.observation(date(11, 27)).unwrap();
    assert_eq!(value(older), Some(exact(137, 4)));
    assert_eq!(older.snapshot_fingerprint(), first.fingerprint());
    let stocks = visible(history.project_region(WngsrRegion::East, WngsrVintagePolicy::LatestAsKnownAt,
        &cut(2, 30), &Label::public(), &disclosure.context()).unwrap());
    let revised = stocks.observation(date(11, 27)).unwrap().working_gas().unannotated_value().unwrap().unwrap();
    let previous = stocks.observation(date(11, 20)).unwrap().working_gas().unannotated_value().unwrap().unwrap();
    assert_eq!(revised.checked_sub(previous).unwrap(), exact(199, 4));
    assert_ne!(Some(revised.checked_sub(previous).unwrap()), value(older));
    let last = changes.last_available().unwrap();
    assert_eq!(last.previous_week_ending(), date(11, 27));
    assert_eq!(value(last), Some(exact(171, 4)));
    let report_row = later.report().row(WngsrRegion::East).unwrap();
    assert_ne!(value(last), report_row.printed_stock_change().unwrap());
    assert_ne!(value(last), report_row.implied_flow.unannotated_value().unwrap());
    let only_later = WngsrHistory::new(vec![later]).unwrap();
    assert!(read(&only_later, 2, 30, &disclosure).observation(date(11, 27)).is_none());
}

#[test]
fn corrected_changes_use_issuer_order_and_leave_old_cuts_and_first_retained_intact() {
    let first = snapshot(&csv(&report()), 1, 0);
    let mut correction = report(); correction[7][7] = "-12.50".into();
    let revised = snapshot(&csv(&correction), 2, 20);
    let disclosure = Disclosure::new(&[first.clone(), revised.clone()]);
    let before = WngsrHistory::new(vec![first.clone()]).unwrap();
    let forward = WngsrHistory::new(vec![first.clone(), revised.clone()]).unwrap();
    let reversed = WngsrHistory::new(vec![revised.clone(), first.clone(), first.clone()]).unwrap();
    assert_eq!(read(&before, 1, 10, &disclosure), read(&forward, 1, 10, &disclosure));
    let latest = read(&forward, 2, 30, &disclosure);
    assert_eq!(latest, read(&reversed, 2, 30, &disclosure));
    assert_eq!(value(latest.last_available().unwrap()), Some(exact(-25, 2)));
    assert_eq!(latest.last_available().unwrap().snapshot_fingerprint(), revised.fingerprint());
    assert_eq!(latest.last_available().unwrap().first_retained_publication().snapshot, first.fingerprint());
    assert_eq!(latest.material_witnesses().len(), 2);
    assert!(latest.material_sources().contains(&first.capture().publication_source));
    assert!(latest.material_sources().contains(&revised.capture().revision_source));
    let original = visible_changes(forward.project_region_changes(WngsrRegion::East,
        WngsrVintagePolicy::FirstRetained, &cut(2, 30), &Label::public(), &disclosure.context()).unwrap());
    assert_eq!(value(original.last_available().unwrap()), Some(exact(137, 4)));
    assert_eq!(original.vintage_policy(), WngsrVintagePolicy::FirstRetained);
    assert_ne!(latest.fingerprint(), original.fingerprint());
}

#[test]
fn selected_missing_and_annotated_changes_never_fall_back_to_a_number() {
    let first = snapshot(&csv(&report()), 1, 0);
    for (token, marker) in [("", UnavailableNumber::Blank), ("NA", UnavailableNumber::NotAvailable), ("--", UnavailableNumber::Dash)] {
        for mut changed in [report(), next_report()] {
            changed[7][7] = token.into();
            let revised = snapshot(&csv(&changed), 2, 20);
            let disclosure = Disclosure::new(&[first.clone(), revised.clone()]);
            let history = WngsrHistory::new(vec![first.clone(), revised.clone()]).unwrap();
            let view = read(&history, 2, 30, &disclosure);
            let row = view.last_available().unwrap();
            assert_eq!(row.week_ending(), revised.report().current_week());
            assert_eq!(row.net_change().number, ReportNumber::Unavailable(marker));
            assert_eq!(value(row), None);
            assert_eq!(row.capture().revision, 2);
        }
    }
    for column in [8, 9] {
        let mut changed = report(); changed[7][7] = "0".into(); changed[7][column] = "r".into();
        let revised = snapshot(&csv(&changed), 2, 20);
        let disclosure = Disclosure::new(&[first.clone(), revised.clone()]);
        let history = WngsrHistory::new(vec![first.clone(), revised]).unwrap();
        let view = read(&history, 2, 30, &disclosure);
        let measure = view.last_available().unwrap().net_change();
        assert_eq!(measure.number.exact(), Some(exact(0, 1)));
        assert_eq!(measure.annotations[column - 8].value, "r");
        assert_eq!(measure.unannotated_value(), Err(EiaError::AnnotatedValue));
    }
}

#[test]
fn every_material_clock_and_sequence_fences_change_selection() {
    let first = snapshot(&csv(&report()), 1, 0);
    let bytes = csv(&next_report());
    for coordinate in 0..6 {
        let mut meta = capture(&bytes, 2, 5);
        match coordinate {
            0 => meta.publication = AvailabilityTime::Supported(SupportedTime::new(at(5), at(11)).unwrap()),
            1 => meta.retrieved_at = at(11),
            2 => meta.admission.available_to_decider = AvailabilityTime::at(at(11)),
            3 => meta.admission.sequence = 11,
            4 => meta.publication = AvailabilityTime::Unknown,
            _ => meta.admission.available_to_decider = AvailabilityTime::Unknown,
        }
        let later = WngsrSnapshot::parse(&bytes, meta).unwrap();
        let disclosure = Disclosure::new(&[first.clone(), later.clone()]);
        let history = WngsrHistory::new(vec![first.clone(), later.clone()]).unwrap();
        let selected = read(&history, 10, 10, &disclosure);
        assert_eq!(selected.last_available().unwrap().week_ending(), date(11, 27), "coordinate {coordinate}");
        assert_eq!(selected.material_sequence(), 1);
        assert!(!selected.material_sources().contains(&later.capture().source_sha256));
        assert!(matches!(WngsrHistory::new(vec![later]).unwrap().project_region_changes(
            WngsrRegion::East, WngsrVintagePolicy::LatestAsKnownAt, &cut(10, 10),
            &Label::public(), &disclosure.context()).unwrap(), Projected::NotFound));
    }
}

#[test]
fn repeated_receipts_preserve_original_value_provenance_and_complete_material_time() {
    let bytes = csv(&report());
    let first = snapshot(&bytes, 1, 0);
    let mut meta = capture(&bytes, 1, 5); meta.admission.sequence = 2;
    meta.publication = AvailabilityTime::Supported(SupportedTime::new(at(4), at(8)).unwrap());
    meta.retrieved_at = at(6);
    meta.admission.available_to_decider = AvailabilityTime::Supported(SupportedTime::new(at(3), at(7)).unwrap());
    let repeated = WngsrSnapshot::parse(&bytes, meta).unwrap();
    let disclosure = Disclosure::new(&[first.clone(), repeated.clone()]);
    let history = WngsrHistory::new(vec![repeated.clone(), first.clone()]).unwrap();
    let early = read(&history, 2, 7, &disclosure);
    assert_eq!(early.material_witnesses().len(), 1);
    let view = read(&history, 2, 8, &disclosure);
    assert_eq!(view.material_witnesses().len(), 2);
    assert!(view.material_witnesses().contains(&repeated.capture().admission.witness));
    assert_eq!(view.material_sequence(), 2);
    assert_eq!(view.material_availability(), AvailabilityTime::Supported(SupportedTime::new(at(6), at(8)).unwrap()));
    assert_eq!(view.last_available().unwrap().snapshot_fingerprint(), first.fingerprint());
    assert_eq!(view.last_available().unwrap().first_retained_publication().publication, SupportedTime::at(at(0)));
}

#[test]
fn current_rights_guard_fresh_and_retained_change_views() {
    let captured = snapshot(&csv(&report()), 1, 0);
    let entries = vec![captured];
    let authorized = Disclosure::new(&entries);
    let history = WngsrHistory::new(entries.clone()).unwrap();
    let view = read(&history, 1, 10, &authorized);
    assert_eq!(view, visible_changes(view.project(&Label::public(), &authorized.context()).unwrap()));
    for denial in 0..4 {
        let mut disclosure = Disclosure::new(&entries);
        match denial {
            0 => { disclosure.grants.clear(); disclosure.replace_grants(); }
            1 => { for grant in &mut disclosure.grants { grant.forms.remove(&DisclosureForm::FreeText); } disclosure.replace_grants(); }
            2 => { for usage in disclosure.usage.sources.values_mut() { usage.fields.clear(); } }
            _ => disclosure.usage.form = DisclosureForm::Artifact,
        }
        assert!(matches!(view.project(&Label::public(), &disclosure.context()).unwrap(), Projected::NotFound));
        assert!(matches!(history.project_region_changes(WngsrRegion::East, WngsrVintagePolicy::LatestAsKnownAt,
            &cut(1, 10), &Label::public(), &disclosure.context()).unwrap(), Projected::NotFound));
    }
    assert!(matches!(view.project(&Label::new([Restriction::Internal]).unwrap(),
        &authorized.context()).unwrap(), Projected::NotFound));
}

#[test]
fn conflicting_revisions_are_diagnosed_only_after_complete_provenance_rights() {
    let first = snapshot(&csv(&report()), 1, 0);
    let mut changed = report(); changed[7][7] = "-8".into();
    let conflict = snapshot(&csv(&changed), 1, 1);
    let entries = vec![first.clone(), conflict];
    let mut disclosure = Disclosure::new(&entries);
    let history = WngsrHistory::new(entries).unwrap();
    for policy in [WngsrVintagePolicy::FirstRetained, WngsrVintagePolicy::LatestAsKnownAt] {
        assert!(matches!(history.project_region_changes(WngsrRegion::East, policy, &cut(2, 10),
            &Label::public(), &disclosure.context()).unwrap(), Projected::Visible(Err(WngsrHistoryError::Conflicted))));
    }
    disclosure.grants.retain(|grant| grant.source.source.as_bytes() != first.capture().publication_source.as_bytes());
    disclosure.replace_grants();
    assert!(matches!(history.project_region_changes(WngsrRegion::East, WngsrVintagePolicy::LatestAsKnownAt,
        &cut(2, 10), &Label::public(), &disclosure.context()).unwrap(), Projected::NotFound));
    let bytes = csv(&report());
    let mut meta = capture(&bytes, 1, 0);
    let missing = right(meta.publication_source);
    meta.admission.restrictions.rights = RightsManifest::new(meta.admission.restrictions.rights.sources()
        .iter().copied().filter(|source| *source != missing)).unwrap();
    let uncovered = WngsrSnapshot::parse(&bytes, meta).unwrap();
    let later = snapshot(&csv(&next_report()), 2, 20);
    assert!(later.capture().admission.restrictions.rights.sources().contains(&missing));
    let entries = vec![uncovered, later];
    let disclosure = Disclosure::new(&entries);
    assert!(matches!(WngsrHistory::new(entries).unwrap().project_region_changes(WngsrRegion::East,
        WngsrVintagePolicy::LatestAsKnownAt, &cut(2, 30), &Label::public(), &disclosure.context()).unwrap(), Projected::NotFound));
}

#[test]
fn regions_components_and_the_reported_total_use_their_own_change_fields() {
    let mut rows = report();
    for (index, value) in [(11, "2"), (12, "-3"), (13, "5"), (14, "17")] { rows[index][7] = value.into(); }
    let captured = snapshot(&csv(&rows), 1, 0);
    let disclosure = Disclosure::new(std::slice::from_ref(&captured));
    let history = WngsrHistory::new(vec![captured]).unwrap();
    for (region, expected) in [(WngsrRegion::SouthCentral, 2), (WngsrRegion::SouthCentralSalt, -3),
        (WngsrRegion::SouthCentralNonsalt, 5), (WngsrRegion::Lower48, 17)] {
        let view = visible_changes(history.project_region_changes(region, WngsrVintagePolicy::LatestAsKnownAt,
            &cut(1, 10), &Label::public(), &disclosure.context()).unwrap());
        assert_eq!(view.region(), region);
        assert_eq!(view.observations().len(), 1);
        assert_eq!(view.last_available().unwrap().region(), region);
        assert_eq!(value(view.last_available().unwrap()), Some(exact(expected, 1)));
    }
}
