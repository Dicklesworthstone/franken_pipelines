mod cer_common;
use cer_common::*;
use fpline_claim::*;
use fpline_harvest::cer::*;
use fpline_time::{AvailabilityTime, SupportedTime};
use fpline_units::Rational;

#[test]
fn immutable_revisions_withdrawals_first_publication_and_last_available() {
    let original = snapshot(&csv(&[row(1, "1", "37.5"), row(2, "2", "75")]), 1, 0);
    let revised = snapshot(&csv(&[row(1, "3", "112.5"), row(3, "", "")]), 2, 20);
    let key = original.rows()[0].key.clone();
    let all = vec![original.clone(), revised.clone()];
    let disclosure = Disclosure::new(&all);
    let history = CerGasHistory::new(all).unwrap();
    let old = visible(
        history
            .project_series(&key, &cut(1, 10), &Label::public(), &disclosure.context())
            .unwrap(),
    );
    assert_eq!(
        old.rows()[0].energy.as_ref().unwrap().value(),
        Rational::new(75, 2).unwrap()
    );
    let fresh = visible(
        history
            .project_series(&key, &cut(2, 30), &Label::public(), &disclosure.context())
            .unwrap(),
    );
    assert_eq!(
        fresh.rows()[0].energy.as_ref().unwrap().value(),
        Rational::new(225, 2).unwrap()
    );
    assert_eq!(
        fresh.withdrawn_dates().iter().copied().collect::<Vec<_>>(),
        vec![date(2)]
    );
    assert_eq!(fresh.first_publication(date(1)).unwrap().revision, 1);
    let latest = fresh.last_available().unwrap().unwrap();
    assert_eq!(latest.row.date, date(3));
    assert!(latest.row.energy.is_none());
    assert_eq!(latest.first_publication.revision, 2);
    assert!(
        fresh
            .material_sources()
            .contains(&original.capture().source_sha256)
    );
    assert!(
        fresh
            .material_sources()
            .contains(&revised.capture().source_sha256)
    );
    let earlier_history = CerGasHistory::new(vec![original.clone()]).unwrap();
    let again = visible(
        earlier_history
            .project_series(&key, &cut(1, 10), &Label::public(), &disclosure.context())
            .unwrap(),
    );
    assert_eq!(old, again);
    let reversed = CerGasHistory::new(vec![revised, original]).unwrap();
    assert_eq!(
        fresh,
        visible(
            reversed
                .project_series(&key, &cut(2, 30), &Label::public(), &disclosure.context())
                .unwrap()
        )
    );
}

#[test]
fn publication_uncertainty_retrieval_admission_and_sequence_each_block_lookahead() {
    let bytes = csv(&[row(1, "1", "37.5")]);
    let original = snapshot(&bytes, 1, 0);
    let key = original.rows()[0].key.clone();
    let later_bytes = csv(&[row(1, "2", "75")]);
    for coordinate in 0..5 {
        let mut meta = capture(&later_bytes, 2, 5);
        match coordinate {
            0 => {
                meta.publication =
                    AvailabilityTime::Supported(SupportedTime::new(at(5), at(11)).unwrap())
            }
            1 => meta.retrieved_at = at(11),
            2 => meta.admission.available_to_decider = AvailabilityTime::at(at(11)),
            3 => meta.admission.sequence = 11,
            _ => meta.publication = AvailabilityTime::Unknown,
        }
        let later = CerGasSnapshot::parse(&later_bytes, schema(), meta).unwrap();
        let entries = vec![original.clone(), later];
        let disclosure = Disclosure::new(&entries);
        let history = CerGasHistory::new(entries).unwrap();
        let value = visible(
            history
                .project_series(&key, &cut(10, 10), &Label::public(), &disclosure.context())
                .unwrap(),
        );
        assert_eq!(value.capture().revision, 1);
    }
}

#[test]
fn conflicting_issuer_revision_is_not_resolved_by_retrieval_time() {
    let a = snapshot(&csv(&[row(1, "1", "37.5")]), 1, 0);
    let b = snapshot(&csv(&[row(1, "2", "75")]), 1, 1);
    let key = a.rows()[0].key.clone();
    let entries = vec![a.clone(), b.clone()];
    let disclosure = Disclosure::new(&entries);
    for entries in [entries, vec![b, a]] {
        assert!(matches!(
            CerGasHistory::new(entries)
                .unwrap()
                .project_series(&key, &cut(10, 10), &Label::public(), &disclosure.context())
                .unwrap(),
            Projected::Visible(Err(CerError::Conflicted))
        ));
    }
}

#[test]
fn omitted_series_is_withdrawn_and_duplicate_latest_day_is_explicit_conflict() {
    let a = snapshot(&csv(&[row(1, "1", "37.5")]), 1, 0);
    let key = a.rows()[0].key.clone();
    let replaced = String::from_utf8(csv(&[row(1, "1", "37.5")]))
        .unwrap()
        .replace("Fixture Border", "Other Border");
    let b = snapshot(replaced.as_bytes(), 2, 1);
    let entries = vec![a, b];
    let disclosure = Disclosure::new(&entries);
    let empty = visible(
        CerGasHistory::new(entries)
            .unwrap()
            .project_series(&key, &cut(2, 10), &Label::public(), &disclosure.context())
            .unwrap(),
    );
    assert!(empty.rows().is_empty());
    assert!(empty.last_available().unwrap().is_none());
    assert!(empty.withdrawn_dates().contains(&date(1)));
    let dup = snapshot(&csv(&[row(1, "1", "37.5"), row(1, "1", "37.5")]), 1, 0);
    let key = dup.rows()[0].key.clone();
    let disclosure = Disclosure::new(std::slice::from_ref(&dup));
    let selected = visible(
        CerGasHistory::new(vec![dup])
            .unwrap()
            .project_series(&key, &cut(2, 10), &Label::public(), &disclosure.context())
            .unwrap(),
    );
    assert_eq!(selected.rows().len(), 2);
    assert_eq!(selected.last_available().unwrap_err(), CerError::Conflicted);
}

#[test]
fn current_rights_field_form_and_free_text_gate_every_projection() {
    let a = snapshot(&csv(&[row(1, "1", "37.5")]), 1, 0);
    let key = a.rows()[0].key.clone();
    let mut disclosure = Disclosure::new(std::slice::from_ref(&a));
    let history = CerGasHistory::new(vec![a]).unwrap();
    let selected = visible(
        history
            .project_series(&key, &cut(1, 10), &Label::public(), &disclosure.context())
            .unwrap(),
    );
    for grant in &mut disclosure.grants {
        grant.forms.remove(&DisclosureForm::FreeText);
    }
    disclosure.replace_grants();
    assert!(
        matches!(selected.project(&Label::public(), &disclosure.context()).unwrap(), Projected::Visible(Err(error)) if error.refusal_code() == Some(344))
    );
    for grant in &mut disclosure.grants {
        grant.forms.insert(DisclosureForm::FreeText);
    }
    disclosure.replace_grants();
    for used in disclosure.usage.sources.values_mut() {
        used.fields.clear();
    }
    assert!(matches!(
        selected
            .project(&Label::public(), &disclosure.context())
            .unwrap(),
        Projected::Visible(Err(CerError::GrantConditionsExceeded))
    ));
    for used in disclosure.usage.sources.values_mut() {
        used.fields.insert(id(CER_GAS_SERIES_FIELD));
    }
    disclosure.grants.clear();
    disclosure.replace_grants();
    assert!(
        matches!(selected.project(&Label::public(), &disclosure.context()), Err(ClaimError::Refused(refusal)) if refusal.code == RefusalCode::GrantConditionsExceeded)
    );
}

#[test]
fn hidden_content_suppresses_conflicts_and_opaque_debug_withholds_text() {
    let bytes = csv(&[row(1, "1", "37.5")]);
    let mut meta = capture(&bytes, 1, 0);
    meta.admission.restrictions.label = Label::new([Restriction::Internal]).unwrap();
    let a = CerGasSnapshot::parse(&bytes, schema(), meta).unwrap();
    let key = a.rows()[0].key.clone();
    let b = snapshot(&csv(&[row(1, "2", "75")]), 1, 0);
    let entries = vec![a, b];
    let disclosure = Disclosure::new(&entries);
    let history = CerGasHistory::new(entries).unwrap();
    assert!(matches!(
        history
            .project_series(&key, &cut(1, 10), &Label::public(), &disclosure.context())
            .unwrap(),
        Projected::NotFound
    ));
    assert!(!format!("{history:?}").contains("Synthetic"));
}

#[test]
fn first_vintage_follows_issuer_order_even_when_publication_intervals_overlap() {
    let first_bytes = csv(&[row(1, "1", "37.5")]);
    let later_bytes = csv(&[row(1, "2", "75")]);
    let mut first_meta = capture(&first_bytes, 1, 10);
    first_meta.publication =
        AvailabilityTime::Supported(SupportedTime::new(at(0), at(10)).unwrap());
    let mut later_meta = capture(&later_bytes, 2, 10);
    later_meta.publication = AvailabilityTime::Supported(SupportedTime::new(at(8), at(9)).unwrap());
    let first = CerGasSnapshot::parse(&first_bytes, schema(), first_meta).unwrap();
    let later = CerGasSnapshot::parse(&later_bytes, schema(), later_meta).unwrap();
    let key = first.rows()[0].key.clone();
    let entries = vec![first, later];
    let disclosure = Disclosure::new(&entries);
    let selected = visible(
        CerGasHistory::new(entries)
            .unwrap()
            .project_series(&key, &cut(2, 20), &Label::public(), &disclosure.context())
            .unwrap(),
    );
    assert_eq!(selected.capture().revision, 2);
    let first = selected.first_publication(date(1)).unwrap();
    assert_eq!(first.revision, 1);
    assert_eq!(
        first.publication,
        SupportedTime::new(at(0), at(10)).unwrap()
    );
}

#[test]
fn zero_terms_metadata_cannot_authorize_a_source_even_with_a_matching_grant() {
    let bytes = csv(&[row(1, "1", "37.5")]);
    let mut meta = capture(&bytes, 1, 0);
    meta.admission.restrictions.rights = RightsManifest::new(
        meta.admission
            .restrictions
            .rights
            .sources()
            .iter()
            .map(|source| SourceRights {
                source: source.source,
                terms: fpline_core::Digest::from_bytes([0; 32]),
            }),
    )
    .unwrap();
    let parsed = CerGasSnapshot::parse(&bytes, schema(), meta).unwrap();
    let key = parsed.rows()[0].key.clone();
    let disclosure = Disclosure::new(std::slice::from_ref(&parsed));
    let history = CerGasHistory::new(vec![parsed]).unwrap();
    assert!(matches!(
        history
            .project_series(&key, &cut(1, 10), &Label::public(), &disclosure.context())
            .unwrap(),
        Projected::NotFound
    ));
}
