#[path = "eia_common/mod.rs"]
mod common;
use common::{csv, report, sha};
use common::history::*;
use fpline_claim::*;
use fpline_core::{Digest, WorldId, hash::hash};
use fpline_harvest::eia::*;
use fpline_time::{AvailabilityTime, SupportedTime};
use fpline_units::Rational;

fn read(history: &WngsrHistory, sequence: u64, n: i64, disclosure: &Disclosure) -> WngsrSeriesView {
    visible(history.project_region(WngsrRegion::East, WngsrVintagePolicy::LatestAsKnownAt,
        &cut(sequence, n), &Label::public(), &disclosure.context()).unwrap())
}

#[test]
fn rolling_report_revises_previous_week_without_withdrawing_older_weeks() {
    let first = snapshot(&csv(&report()), 1, 0);
    let later = snapshot(&csv(&next_report()), 2, 20);
    let entries = vec![first.clone(), later.clone()];
    let disclosure = Disclosure::new(&entries);
    let history = WngsrHistory::new(entries).unwrap();
    let latest = read(&history, 2, 30, &disclosure);
    assert_eq!(latest.observations().iter().map(|o| o.week_ending()).collect::<Vec<_>>(),
        vec![date(11, 20), date(11, 27), date(12, 4)]);
    let old = latest.observation(date(11, 20)).unwrap();
    assert_eq!(old.capture().revision, 1);
    assert_eq!(old.working_gas().unannotated_value().unwrap(), Some(Rational::new(4801, 4).unwrap()));
    let revised = latest.observation(date(11, 27)).unwrap();
    assert_eq!(revised.working_gas().unannotated_value().unwrap(), Some(Rational::new(1250, 1).unwrap()));
    assert_eq!(revised.role(), WngsrRole::PreviousWeek);
    assert_eq!(revised.capture().source_sha256, later.report().source_sha256());
    assert_eq!(revised.snapshot_fingerprint(), later.fingerprint());
    assert_eq!(revised.first_retained_publication().revision, 1);
    assert_eq!(revised.first_retained_publication().snapshot, first.fingerprint());
    assert_eq!(latest.last_available().unwrap().week_ending(), date(12, 4));
    let original = visible(history.project_region(WngsrRegion::East, WngsrVintagePolicy::FirstRetained,
        &cut(2, 30), &Label::public(), &disclosure.context()).unwrap());
    assert_eq!(original.vintage_policy(), WngsrVintagePolicy::FirstRetained);
    assert_eq!(original.observation(date(11, 27)).unwrap().working_gas().unannotated_value().unwrap(),
        Some(Rational::new(2469, 2).unwrap()));
    assert_ne!(original.fingerprint(), latest.fingerprint());
    // A history beginning with a repeated previous-week value cannot claim
    // that its missing earlier release was the original public observation.
    let partial = WngsrHistory::new(vec![later]).unwrap();
    assert_eq!(read(&partial, 2, 30, &disclosure).observation(date(11, 27)).unwrap()
        .first_retained_publication().revision, 2);
}

#[test]
fn later_appends_preserve_old_cut_and_ingest_permutations_are_identical() {
    let first = snapshot(&csv(&report()), 1, 0);
    let later = snapshot(&csv(&next_report()), 2, 20);
    let disclosure = Disclosure::new(&[first.clone(), later.clone()]);
    let before = WngsrHistory::new(vec![first.clone()]).unwrap();
    let forward = WngsrHistory::new(vec![first.clone(), later.clone()]).unwrap();
    let reversed = WngsrHistory::new(vec![later, first.clone(), first]).unwrap();
    assert_eq!(read(&before, 1, 10, &disclosure), read(&forward, 1, 10, &disclosure));
    assert_eq!(read(&forward, 2, 30, &disclosure), read(&reversed, 2, 30, &disclosure));
    assert_eq!(read(&forward, 2, 30, &disclosure).material_witnesses().len(), 2);
}

#[test]
fn publication_retrieval_admission_sequence_and_unknown_clocks_each_exclude_later_data() {
    let first = snapshot(&csv(&report()), 1, 0);
    let later_bytes = csv(&next_report());
    for coordinate in 0..6 {
        let mut meta = capture(&later_bytes, 2, 5);
        match coordinate {
            0 => meta.publication = AvailabilityTime::Supported(SupportedTime::new(at(5), at(11)).unwrap()),
            1 => meta.retrieved_at = at(11),
            2 => meta.admission.available_to_decider = AvailabilityTime::at(at(11)),
            3 => meta.admission.sequence = 11,
            4 => meta.publication = AvailabilityTime::Unknown,
            _ => meta.admission.available_to_decider = AvailabilityTime::Unknown,
        }
        let later = WngsrSnapshot::parse(&later_bytes, meta).unwrap();
        let disclosure = Disclosure::new(&[first.clone(), later.clone()]);
        let history = WngsrHistory::new(vec![first.clone(), later.clone()]).unwrap();
        let selected = read(&history, 10, 10, &disclosure);
        assert_eq!(selected.last_available().unwrap().week_ending(), date(11, 27), "coordinate {coordinate}");
        assert_eq!(selected.material_sequence(), 1);
        assert!(!selected.material_sources().contains(&later.report().source_sha256()));
        assert!(matches!(WngsrHistory::new(vec![later]).unwrap().project_region(
            WngsrRegion::East, WngsrVintagePolicy::LatestAsKnownAt, &cut(10, 10),
            &Label::public(), &disclosure.context()).unwrap(), Projected::NotFound));
    }
}

#[test]
fn available_endpoint_is_inclusive_and_material_availability_includes_all_clocks() {
    let bytes = csv(&report());
    let mut meta = capture(&bytes, 1, 1);
    meta.publication = AvailabilityTime::Supported(SupportedTime::new(at(5), at(8)).unwrap());
    meta.retrieved_at = at(6);
    meta.admission.available_to_decider = AvailabilityTime::Supported(SupportedTime::new(at(4), at(7)).unwrap());
    let value = WngsrSnapshot::parse(&bytes, meta).unwrap();
    let disclosure = Disclosure::new(std::slice::from_ref(&value));
    let history = WngsrHistory::new(vec![value]).unwrap();
    assert!(matches!(history.project_region(WngsrRegion::East, WngsrVintagePolicy::LatestAsKnownAt,
        &cut(1, 7), &Label::public(), &disclosure.context()).unwrap(), Projected::NotFound));
    let view = read(&history, 1, 8, &disclosure);
    assert_eq!(view.material_availability(), AvailabilityTime::Supported(SupportedTime::new(at(6), at(8)).unwrap()));
    assert_eq!(view.last_available().unwrap().first_retained_publication().publication,
        SupportedTime::new(at(5), at(8)).unwrap());
}

#[test]
fn equal_issuer_revision_conflict_is_not_resolved_by_retrieval_or_ingest_order() {
    let first = snapshot(&csv(&report()), 1, 0);
    let mut changed = report(); changed[7][1] = "999".into();
    let conflict = snapshot(&csv(&changed), 1, 1);
    let disclosure = Disclosure::new(&[first.clone(), conflict.clone()]);
    for entries in [vec![first.clone(), conflict.clone()], vec![conflict, first]] {
        let history = WngsrHistory::new(entries).unwrap();
        for policy in [WngsrVintagePolicy::FirstRetained, WngsrVintagePolicy::LatestAsKnownAt] {
            assert!(matches!(history.project_region(WngsrRegion::East, policy, &cut(10, 10),
                &Label::public(), &disclosure.context()).unwrap(),
                Projected::Visible(Err(WngsrHistoryError::Conflicted))));
        }
    }
    assert_eq!(WngsrHistoryError::Conflicted.refusal_code(), Some(207));
}

#[test]
fn issuer_order_is_independent_of_overlapping_publication_intervals() {
    let first_bytes = csv(&report());
    let mut changed = report(); changed[7][1] = "999".into();
    let later_bytes = csv(&changed);
    let mut first_meta = capture(&first_bytes, 1, 10);
    first_meta.publication = AvailabilityTime::Supported(SupportedTime::new(at(0), at(10)).unwrap());
    let mut later_meta = capture(&later_bytes, 2, 10);
    later_meta.publication = AvailabilityTime::Supported(SupportedTime::new(at(8), at(9)).unwrap());
    let entries = vec![WngsrSnapshot::parse(&first_bytes, first_meta).unwrap(),
        WngsrSnapshot::parse(&later_bytes, later_meta).unwrap()];
    let disclosure = Disclosure::new(&entries);
    let selected = read(&WngsrHistory::new(entries).unwrap(), 2, 20, &disclosure);
    let row = selected.last_available().unwrap();
    assert_eq!(row.capture().revision, 2);
    assert_eq!(row.first_retained_publication().revision, 1);
    assert_eq!(row.first_retained_publication().publication,
        SupportedTime::new(at(0), at(10)).unwrap());
}

#[test]
fn missing_values_and_annotations_never_restore_an_older_numeric_observation() {
    let first = snapshot(&csv(&report()), 1, 0);
    for (token, marker) in [("", UnavailableNumber::Blank), ("NA", UnavailableNumber::NotAvailable), ("--", UnavailableNumber::Dash)] {
        let mut next = next_report(); next[7][4] = token.into(); next[7][1] = "NA".into();
        let entries = vec![first.clone(), snapshot(&csv(&next), 2, 20)];
        let disclosure = Disclosure::new(&entries);
        let selected = read(&WngsrHistory::new(entries).unwrap(), 2, 30, &disclosure);
        assert_eq!(selected.observation(date(11, 27)).unwrap().working_gas().number, ReportNumber::Unavailable(marker));
        let last = selected.last_available().unwrap();
        assert_eq!(last.week_ending(), date(12, 4));
        assert_eq!(last.working_gas().unannotated_value().unwrap(), None);
    }
    let mut next = next_report(); next[7][5] = "r".into();
    let entries = vec![first, snapshot(&csv(&next), 2, 20)];
    let disclosure = Disclosure::new(&entries);
    let selected = read(&WngsrHistory::new(entries).unwrap(), 2, 30, &disclosure);
    let revised = selected.observation(date(11, 27)).unwrap();
    assert_eq!(revised.working_gas().annotations[0].value, "r");
    assert_eq!(revised.working_gas().unannotated_value(), Err(EiaError::AnnotatedValue));
}

#[test]
fn source_tokens_remain_bound_to_the_selected_raw_capture() {
    let original = snapshot(&csv(&report()), 1, 0);
    let next_bytes = csv(&next_report());
    let later = snapshot(&next_bytes, 2, 20);
    let entries = vec![original.clone(), later.clone()];
    let disclosure = Disclosure::new(&entries);
    let selected = read(&WngsrHistory::new(entries).unwrap(), 2, 30, &disclosure);
    for observation in selected.observations() {
        let bytes = if observation.capture().source_sha256 == original.report().source_sha256() {
            original.report().source_bytes()
        } else { &next_bytes };
        let value = observation.working_gas();
        assert_eq!(&bytes[value.field.bytes.clone()], value.field.raw_token.as_bytes());
        assert_eq!(sha(bytes), observation.capture().source_sha256);
        assert!(value.locator.contains("record=8;column="));
    }
    assert!(selected.material_sources().contains(&original.capture().publication_source));
    assert!(selected.material_sources().contains(&later.capture().revision_source));
    assert_eq!(selected.scope(), &original.capture().scope);
}

#[test]
fn distinct_receipts_for_identical_bytes_remain_in_lineage() {
    let bytes = csv(&report());
    let first = snapshot(&bytes, 1, 0);
    let mut meta = capture(&bytes, 1, 5); meta.admission.sequence = 2;
    let repeated = WngsrSnapshot::parse(&bytes, meta).unwrap();
    assert_ne!(first.fingerprint(), repeated.fingerprint());
    let entries = vec![repeated.clone(), first.clone()];
    let disclosure = Disclosure::new(&entries);
    let history = WngsrHistory::new(entries).unwrap();
    let selected = read(&history, 2, 10, &disclosure);
    assert_eq!(selected.material_witnesses().len(), 2);
    assert!(selected.material_witnesses().contains(&repeated.capture().admission.witness));
    assert_eq!(selected.material_sequence(), 2);
    assert_eq!(selected.material_availability(), AvailabilityTime::at(at(5)));
    assert_eq!(selected.last_available().unwrap().snapshot_fingerprint(), first.fingerprint());
    assert_eq!(read(&history, 1, 1, &disclosure).material_witnesses().len(), 1);
}

#[test]
fn current_grants_fields_form_world_and_expiry_guard_retained_selections() {
    let first = snapshot(&csv(&report()), 1, 0);
    let entries = vec![first.clone()];
    let authorized = Disclosure::new(&entries);
    let selected = read(&WngsrHistory::new(entries.clone()).unwrap(), 1, 10, &authorized);
    assert_eq!(selected, visible(selected.project(&Label::public(), &authorized.context()).unwrap()));
    for denial in 0..6 {
        let mut disclosure = Disclosure::new(&entries);
        match denial {
            0 => { disclosure.grants.clear(); disclosure.replace_grants(); }
            1 => { for grant in &mut disclosure.grants { grant.forms.remove(&DisclosureForm::FreeText); } disclosure.replace_grants(); }
            2 => { for usage in disclosure.usage.sources.values_mut() { usage.fields.clear(); } }
            3 => disclosure.usage.form = DisclosureForm::Artifact,
            4 => disclosure.viewer = ViewerContext::from_resolved(WorldId::parse("shp.other").unwrap(),
                Recipient::Principal(id("reader")), id("analysis"), at(100)),
            _ => disclosure.viewer = ViewerContext::from_resolved(world(), Recipient::Principal(id("reader")), id("analysis"), at(10001)),
        }
        assert!(matches!(selected.project(&Label::public(), &disclosure.context()).unwrap(), Projected::NotFound), "denial {denial}");
    }
}

#[test]
fn hidden_or_uncovered_inputs_do_not_disclose_conflicts() {
    let bytes = csv(&report());
    let mut hidden_meta = capture(&bytes, 1, 0);
    hidden_meta.admission.restrictions.label = Label::new([Restriction::Internal]).unwrap();
    let hidden = WngsrSnapshot::parse(&bytes, hidden_meta).unwrap();
    let conflicting = snapshot(&csv(&next_report()), 1, 1);
    let entries = vec![hidden, conflicting];
    let disclosure = Disclosure::new(&entries);
    let history = WngsrHistory::new(entries).unwrap();
    assert!(matches!(history.project_region(WngsrRegion::East, WngsrVintagePolicy::LatestAsKnownAt,
        &cut(2, 10), &Label::public(), &disclosure.context()).unwrap(), Projected::NotFound));
    assert!(!format!("{history:?}").contains("1,234"));
    for invalid in 0..3 {
        let mut meta = capture(&bytes, 1, 0);
        let rights = meta.admission.restrictions.rights.sources().iter().copied().filter(|right| {
            invalid != 0 || right.source.as_bytes() != meta.publication_source.as_bytes()
        }).map(|right| if invalid == 1 { SourceRights { terms: Digest::from_bytes([0; 32]), ..right } } else { right });
        meta.admission.restrictions.rights = RightsManifest::new(rights).unwrap();
        if invalid == 2 { meta.admission.restrictions.rights = RightsManifest::new([]).unwrap(); }
        let snapshot = WngsrSnapshot::parse(&bytes, meta).unwrap();
        let disclosure = Disclosure::new(std::slice::from_ref(&snapshot));
        assert!(matches!(WngsrHistory::new(vec![snapshot]).unwrap().project_region(
            WngsrRegion::East, WngsrVintagePolicy::LatestAsKnownAt, &cut(1, 10),
            &Label::public(), &disclosure.context()).unwrap(), Projected::NotFound));
    }
}

#[test]
fn another_capture_cannot_supply_a_missing_admission_right() {
    let first_bytes = csv(&report());
    let mut first_meta = capture(&first_bytes, 1, 0);
    let missing = right(first_meta.publication_source);
    first_meta.admission.restrictions.rights = RightsManifest::new(
        first_meta.admission.restrictions.rights.sources().iter().copied().filter(|source| *source != missing),
    ).unwrap();
    let first = WngsrSnapshot::parse(&first_bytes, first_meta).unwrap();
    let later = snapshot(&csv(&next_report()), 2, 20);
    assert!(later.capture().admission.restrictions.rights.sources().contains(&missing));
    let entries = vec![first, later];
    let disclosure = Disclosure::new(&entries);
    assert!(matches!(WngsrHistory::new(entries).unwrap().project_region(
        WngsrRegion::East, WngsrVintagePolicy::LatestAsKnownAt, &cut(2, 30),
        &Label::public(), &disclosure.context()).unwrap(), Projected::NotFound));
}

#[test]
fn future_sources_need_no_current_grant_at_an_earlier_cut() {
    let first = snapshot(&csv(&report()), 1, 0);
    let later = snapshot(&csv(&next_report()), 2, 20);
    let entries = vec![first, later.clone()];
    let mut disclosure = Disclosure::new(&entries);
    disclosure.grants.retain(|grant| grant.source.source.as_bytes() != later.capture().source_sha256.as_bytes());
    disclosure.usage.sources.retain(|source, _| source.source.as_bytes() != later.capture().source_sha256.as_bytes());
    disclosure.replace_grants();
    let history = WngsrHistory::new(entries).unwrap();
    assert_eq!(read(&history, 1, 10, &disclosure).last_available().unwrap().week_ending(), date(11, 27));
    assert!(matches!(history.project_region(WngsrRegion::East, WngsrVintagePolicy::LatestAsKnownAt,
        &cut(2, 30), &Label::public(), &disclosure.context()).unwrap(), Projected::NotFound));
}

#[test]
fn invalid_witnesses_source_bytes_and_mixed_decision_scopes_are_rejected() {
    let bytes = csv(&report());
    let first = snapshot(&bytes, 1, 0);
    for invalid in 0..3 {
        let mut meta = capture(&bytes, 1, 0);
        match invalid {
            0 => meta.revision = 0,
            1 => meta.admission.witness = Digest::from_bytes([0; 32]),
            _ => meta.scope.observation_policy = Digest::from_bytes([0; 32]),
        }
        assert!(WngsrSnapshot::parse(&bytes, meta).is_err());
    }
    assert!(SourceSha256::parse_hex(&"0".repeat(64)).is_err());
    let mut other_bytes = report(); other_bytes[7][1] = "0".into();
    assert_eq!(WngsrSnapshot::parse(&csv(&other_bytes), capture(&bytes, 1, 0)).unwrap_err().refusal_code(), Some(247));
    for coordinate in 0..4 {
        let mut meta = capture(&bytes, 2, 1);
        match coordinate {
            0 => meta.scope.world = WorldId::parse("shp.other").unwrap(),
            1 => meta.scope.principal = id("other-principal"),
            2 => meta.scope.context = id("other-authority"),
            _ => meta.scope.observation_policy = hash(b"another policy"),
        }
        let other = WngsrSnapshot::parse(&bytes, meta).unwrap();
        assert_eq!(WngsrHistory::new(vec![first.clone(), other]).unwrap_err(), WngsrHistoryError::SourceMismatch);
    }
    assert_eq!(WngsrHistory::new(vec![]).unwrap_err(), WngsrHistoryError::Limit);
}

#[test]
fn regions_components_and_reported_total_remain_independent_series() {
    let value = snapshot(&csv(&report()), 1, 0);
    let disclosure = Disclosure::new(std::slice::from_ref(&value));
    let history = WngsrHistory::new(vec![value]).unwrap();
    for (region, expected) in [(WngsrRegion::SouthCentral, 500), (WngsrRegion::SouthCentralSalt, 200),
        (WngsrRegion::SouthCentralNonsalt, 300)] {
        let view = visible(history.project_region(region, WngsrVintagePolicy::LatestAsKnownAt,
            &cut(1, 10), &Label::public(), &disclosure.context()).unwrap());
        assert_eq!(view.observations().len(), 2);
        assert_eq!(view.last_available().unwrap().region(), region);
        assert_eq!(view.last_available().unwrap().working_gas().unannotated_value().unwrap(), Some(Rational::new(expected, 1).unwrap()));
    }
    let total = visible(history.project_region(WngsrRegion::Lower48, WngsrVintagePolicy::LatestAsKnownAt,
        &cut(1, 10), &Label::public(), &disclosure.context()).unwrap());
    assert_eq!(total.last_available().unwrap().working_gas().unannotated_value().unwrap(), Some(Rational::new(5269, 2).unwrap()));
}
