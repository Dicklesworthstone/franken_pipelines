//! Independent vintage-diff boundaries over real parsed synthetic CER CSV.
//! Captures, source evidence, admissions and grants are test fixtures only.
mod cer_common;

use cer_common::*;
use fpline_claim::*;
use fpline_core::hash::hash;
use fpline_harvest::cer::*;
use fpline_time::{AvailabilityTime, SupportedTime, TimeInterval};
use std::collections::BTreeSet;

fn pair() -> (CerGasSnapshot, CerGasSnapshot) {
    (
        snapshot(&csv(&[row(1, "1", "37.5"), row(2, "2", "75")]), 1, 0),
        snapshot(&csv(&[row(1, "3", "112.5"), row(2, "2", "75")]), 3, 20),
    )
}

fn request(before: &CerGasSnapshot, after: &CerGasSnapshot) -> CerVintageDiffRequest {
    CerVintageDiffRequest {
        key: before.rows()[0].key.clone(),
        start: date(1),
        end_exclusive: date(3),
        required: BTreeSet::from([CerCoverageQuantity::Volume, CerCoverageQuantity::Energy]),
        schema: before.schema().fingerprint(),
        before: CerVintageEndpoint {
            revision: before.capture().revision,
            source_sha256: before.capture().source_sha256,
            cut: cut(100, 100),
        },
        after: CerVintageEndpoint {
            revision: after.capture().revision,
            source_sha256: after.capture().source_sha256,
            cut: cut(100, 100),
        },
    }
}

fn diff(
    result: Result<Projected<Result<CerVintageDiffView, CerError>>, ClaimError>,
) -> CerVintageDiffView {
    match result {
        Ok(Projected::Visible(Ok(view))) => view,
        other => panic!("expected authorized diff: {other:?}"),
    }
}

fn assert_344(result: Result<Projected<Result<CerVintageDiffView, CerError>>, ClaimError>) {
    match result {
        Err(ClaimError::Refused(refusal)) => {
            assert_eq!(refusal.code, RefusalCode::GrantConditionsExceeded);
        }
        Ok(Projected::Visible(Err(error))) => assert_eq!(error.refusal_code(), Some(344)),
        other => panic!("expected full-lineage rights refusal: {other:?}"),
    }
}

#[test]
fn revoked_intermediate_lineage_and_partial_forms_guard_fresh_and_retained_diffs() {
    let (before, after) = pair();
    let intermediate = snapshot(&csv(&[row(1, "8", "300"), row(2, "2", "75")]), 2, 10);
    let requested = request(&before, &after);
    let entries = vec![before.clone(), intermediate.clone(), after.clone()];
    let history = CerGasHistory::new(entries.clone()).unwrap();
    for denial in 0..4 {
        let mut disclosure = Disclosure::new(&entries);
        let retained =
            diff(history.project_vintage_diff(&requested, &Label::public(), &disclosure.context()));
        assert!(
            retained
                .material_sources()
                .contains(&intermediate.capture().source_sha256)
        );
        match denial {
            0 => disclosure
                .grants
                .retain(|grant| grant.source != right(intermediate.capture().source_sha256)),
            1 => {
                for grant in &mut disclosure.grants {
                    if grant.source == right(before.capture().source_sha256) {
                        grant.forms.remove(&DisclosureForm::FreeText);
                    }
                }
            }
            2 => {
                for grant in &mut disclosure.grants {
                    if grant.source == right(after.capture().source_sha256) {
                        grant.forms.remove(&DisclosureForm::TypedValue);
                    }
                }
            }
            _ => {
                disclosure
                    .usage
                    .sources
                    .get_mut(&right(before.capture().publication_source))
                    .unwrap()
                    .fields
                    .clear();
            }
        }
        disclosure.replace_grants();
        assert_344(history.project_vintage_diff(
            &requested,
            &Label::public(),
            &disclosure.context(),
        ));
        assert_344(retained.project(&Label::public(), &disclosure.context()));
    }
}

#[test]
fn either_hidden_endpoint_suppresses_request_diagnostics() {
    let (before, after) = pair();
    for hidden_before in [true, false] {
        let hidden_bytes = if hidden_before {
            csv(&[row(1, "1", "37.5"), row(2, "2", "75")])
        } else {
            csv(&[row(1, "3", "112.5"), row(2, "2", "75")])
        };
        let mut metadata = if hidden_before {
            before.capture().clone()
        } else {
            after.capture().clone()
        };
        metadata.admission.restrictions.label = Label::new([Restriction::Internal]).unwrap();
        let hidden = CerGasSnapshot::parse(&hidden_bytes, schema(), metadata).unwrap();
        let entries = if hidden_before {
            vec![hidden, after.clone()]
        } else {
            vec![before.clone(), hidden]
        };
        let disclosure = Disclosure::new(&entries);
        let history = CerGasHistory::new(entries).unwrap();
        for malformed in 0..5 {
            let mut requested = request(&before, &after);
            match malformed {
                0 => requested.schema = hash(b"unrelated caller schema"),
                1 => requested.end_exclusive = requested.start,
                2 => requested.required.clear(),
                3 => requested.before.source_sha256 = sha(b"unknown exact endpoint bytes"),
                _ => {
                    if hidden_before {
                        requested.before.cut = cut(100, -1);
                    } else {
                        requested.after.cut = cut(100, 19);
                    }
                }
            }
            assert!(matches!(
                history
                    .project_vintage_diff(&requested, &Label::public(), &disclosure.context(),)
                    .unwrap(),
                Projected::NotFound
            ));
        }
    }
}

#[test]
fn retained_diff_sender_label_cannot_be_lowered_on_public_reprojection() {
    let (before, after) = pair();
    let requested = request(&before, &after);
    let entries = vec![before, after];
    let mut disclosure = Disclosure::new(&entries);
    let history = CerGasHistory::new(entries).unwrap();
    let internal = Label::new([Restriction::Internal]).unwrap();
    disclosure.policy = DisclosurePolicy::new(
        1,
        vec![(world(), Label::public())],
        vec![EntitlementGrant {
            id: id("diff-internal-reader"),
            principal: id("reader"),
            world: world(),
            compartments: internal.clone(),
            purposes: BTreeSet::from([id("analysis")]),
            access: EntitlementAccess::Content,
            validity: TimeInterval::new(at(-1000), at(10000)).unwrap(),
        }],
        disclosure.grants.clone(),
    )
    .unwrap();
    let retained = diff(history.project_vintage_diff(&requested, &internal, &disclosure.context()));
    assert!(!format!("{retained:?}").contains("Synthetic"));
    assert!(!format!("{retained:?}").contains("Fixture Border"));
    disclosure.replace_grants();
    assert!(matches!(
        retained
            .project(&Label::public(), &disclosure.context())
            .unwrap(),
        Projected::NotFound
    ));
    assert!(
        !diff(history.project_vintage_diff(&requested, &Label::public(), &disclosure.context(),))
            .has_ambiguity()
    );
}

#[test]
fn both_explicit_endpoints_obey_publication_retrieval_admission_and_sequence_cuts() {
    let before_bytes = csv(&[row(1, "1", "37.5"), row(2, "2", "75")]);
    let after_bytes = csv(&[row(1, "3", "112.5"), row(2, "2", "75")]);
    for delayed_before in [true, false] {
        for coordinate in 0..4 {
            let mut before_meta = capture(&before_bytes, 1, 5);
            let mut after_meta = capture(&after_bytes, 2, 5);
            let delayed = if delayed_before {
                &mut before_meta
            } else {
                &mut after_meta
            };
            match coordinate {
                0 => {
                    delayed.publication =
                        AvailabilityTime::Supported(SupportedTime::new(at(5), at(11)).unwrap())
                }
                1 => delayed.retrieved_at = at(11),
                2 => delayed.admission.available_to_decider = AvailabilityTime::at(at(11)),
                _ => delayed.admission.sequence = 11,
            }
            let before = CerGasSnapshot::parse(&before_bytes, schema(), before_meta).unwrap();
            let after = CerGasSnapshot::parse(&after_bytes, schema(), after_meta).unwrap();
            let mut requested = request(&before, &after);
            requested.before.cut = cut(10, 10);
            requested.after.cut = cut(10, 10);
            let entries = vec![before, after];
            let disclosure = Disclosure::new(&entries);
            let history = CerGasHistory::new(entries).unwrap();
            assert!(matches!(
                history
                    .project_vintage_diff(&requested, &Label::public(), &disclosure.context(),)
                    .unwrap(),
                Projected::Visible(Err(CerError::AvailabilityLookahead))
            ));
            requested.before.cut = cut(20, 20);
            requested.after.cut = cut(20, 20);
            let available = diff(history.project_vintage_diff(
                &requested,
                &Label::public(),
                &disclosure.context(),
            ));
            assert_eq!(available.before().revision, 1);
            assert_eq!(available.after().revision, 2);
            assert!(
                available.days()[0]
                    .changes
                    .contains(&CerVintageChange::ValueChanged(CerCoverageQuantity::Volume))
            );
        }
    }
}

#[test]
fn same_headers_with_a_different_admitted_schema_pin_cannot_be_compared() {
    let before = snapshot(&csv(&[row(1, "1", "37.5"), row(2, "2", "75")]), 1, 0);
    let after_bytes = csv(&[row(1, "3", "112.5"), row(2, "2", "75")]);
    let different = CerGasSchema::new(
        id("synthetic.changed-schema"),
        schema().source(),
        schema().headers().to_vec(),
    )
    .unwrap();
    let after = CerGasSnapshot::parse(&after_bytes, different.clone(), capture(&after_bytes, 2, 5))
        .unwrap();
    let mut requested = request(&before, &after);
    let entries = vec![before, after];
    let disclosure = Disclosure::new(&entries);
    let history = CerGasHistory::new(entries).unwrap();
    for pin in [requested.schema, different.fingerprint()] {
        requested.schema = pin;
        assert!(matches!(
            history
                .project_vintage_diff(&requested, &Label::public(), &disclosure.context(),)
                .unwrap(),
            Projected::Visible(Err(CerError::SchemaDrift))
        ));
    }
}

#[test]
fn exact_direction_trade_and_point_spelling_never_become_cross_series_value_changes() {
    let before_bytes = csv(&[row(1, "1", "37.5"), row(2, "2", "75")]);
    for (old, new) in [
        ("South,Export", "North,Export"),
        ("South,Export", "South,Import"),
        ("Fixture Border,", "Fixture Border ,"),
    ] {
        let before = snapshot(&before_bytes, 1, 0);
        let changed = String::from_utf8(csv(&[row(1, "3", "112.5"), row(2, "4", "150")]))
            .unwrap()
            .replace(old, new);
        let after = snapshot(changed.as_bytes(), 2, 5);
        let mut requested = request(&before, &after);
        let new_key = after.rows()[0].key.clone();
        let entries = vec![before, after];
        let disclosure = Disclosure::new(&entries);
        let history = CerGasHistory::new(entries).unwrap();
        let removed =
            diff(history.project_vintage_diff(&requested, &Label::public(), &disclosure.context()));
        for day in removed.days() {
            assert!(matches!(&day.before, CerVintageDayState::Single(_)));
            assert!(matches!(&day.after, CerVintageDayState::Missing));
            assert!(day.changes.contains(&CerVintageChange::Withdrawn));
            assert!(
                !day.changes
                    .contains(&CerVintageChange::ValueChanged(CerCoverageQuantity::Volume))
            );
        }
        requested.key = new_key;
        let added =
            diff(history.project_vintage_diff(&requested, &Label::public(), &disclosure.context()));
        for day in added.days() {
            assert!(matches!(&day.before, CerVintageDayState::Missing));
            assert!(matches!(&day.after, CerVintageDayState::Single(_)));
            assert!(day.changes.contains(&CerVintageChange::Added));
            assert!(
                !day.changes
                    .contains(&CerVintageChange::ValueChanged(CerCoverageQuantity::Volume))
            );
        }
    }
}

#[test]
fn identical_duplicates_remain_ambiguous_and_keep_each_original_locator() {
    let before = snapshot(
        &csv(&[row(1, "1", "37.5"), row(1, "1", "37.5"), row(2, "2", "75")]),
        1,
        0,
    );
    let after = snapshot(
        &csv(&[row(1, "1", "37.5"), row(2, "2", "75"), row(2, "3", "112.5")]),
        2,
        5,
    );
    let requested = request(&before, &after);
    let entries = vec![before.clone(), after.clone()];
    let disclosure = Disclosure::new(&entries);
    let view = diff(CerGasHistory::new(entries).unwrap().project_vintage_diff(
        &requested,
        &Label::public(),
        &disclosure.context(),
    ));
    assert!(view.has_ambiguity());
    assert_eq!(
        view.require_unambiguous().unwrap_err(),
        CerError::Conflicted
    );
    assert_eq!(view.before().source_sha256, before.capture().source_sha256);
    assert_eq!(view.after().source_sha256, after.capture().source_sha256);
    let CerVintageDayState::Duplicate(originals) = &view.days()[0].before else {
        panic!("equal-valued records must not be deduplicated");
    };
    assert_eq!(originals.len(), 2);
    for (observed, original) in originals.iter().zip(&before.rows()[..2]) {
        assert_eq!(observed.record, original.record);
        assert_eq!(observed.locator, original.locator);
    }
    let CerVintageDayState::Duplicate(revisions) = &view.days()[1].after else {
        panic!("conflicting after records must retain separate provenance");
    };
    assert_eq!(revisions.len(), 2);
    for (observed, original) in revisions.iter().zip(&after.rows()[1..]) {
        assert_eq!(observed.record, original.record);
        assert_eq!(observed.locator, original.locator);
        assert_eq!(
            observed.quantities[&CerCoverageQuantity::Volume],
            original.volume
        );
        assert_eq!(
            observed.quantities[&CerCoverageQuantity::Energy],
            original.energy
        );
    }
    assert!(
        view.days()[0]
            .changes
            .contains(&CerVintageChange::DuplicateBefore)
    );
    assert!(
        view.days()[1]
            .changes
            .contains(&CerVintageChange::DuplicateAfter)
    );
    for day in view.days() {
        assert!(
            !day.changes
                .contains(&CerVintageChange::ValueChanged(CerCoverageQuantity::Volume))
        );
        assert!(
            !day.changes
                .contains(&CerVintageChange::ValueChanged(CerCoverageQuantity::Energy))
        );
    }
}
