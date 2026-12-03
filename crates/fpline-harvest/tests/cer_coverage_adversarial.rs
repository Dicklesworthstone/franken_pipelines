//! Independent disclosure and operational-cut tests. Source, authority and
//! policy evidence is explicitly synthetic; every payload uses the real parser.
mod cer_common;

use cer_common::*;
use fpline_claim::*;
use fpline_core::hash::hash;
use fpline_harvest::cer::*;
use fpline_time::{AvailabilityTime, SupportedTime, TimeInterval};
use std::collections::BTreeSet;

fn request(snapshot: &CerGasSnapshot) -> CerCoverageRequest {
    CerCoverageRequest {
        key: snapshot.rows()[0].key.clone(),
        start: date(1),
        end_exclusive: date(4),
        required: BTreeSet::from([CerCoverageQuantity::Volume, CerCoverageQuantity::Energy]),
        schema: snapshot.schema().fingerprint(),
        read: CerCoverageRead::LatestAtCut,
    }
}

fn complete_snapshot(revision: u64, n: i64) -> CerGasSnapshot {
    snapshot(
        &csv(&[row(1, "1", "37.5"), row(2, "2", "75"), row(3, "0", "0")]),
        revision,
        n,
    )
}

fn coverage(
    result: Result<Projected<Result<CerCoverageView, CerError>>, ClaimError>,
) -> CerCoverageView {
    match result {
        Ok(Projected::Visible(Ok(view))) => view,
        other => panic!("expected authorized coverage: {other:?}"),
    }
}

fn assert_344(result: Result<Projected<Result<CerCoverageView, CerError>>, ClaimError>) {
    match result {
        Err(ClaimError::Refused(refusal)) => {
            assert_eq!(refusal.code, RefusalCode::GrantConditionsExceeded);
        }
        Ok(Projected::Visible(Err(error))) => assert_eq!(error.refusal_code(), Some(344)),
        other => panic!("expected rights refusal before any coverage payload: {other:?}"),
    }
}

#[test]
fn partial_rights_and_exact_field_use_guard_fresh_and_retained_coverage() {
    let source = complete_snapshot(1, 0);
    let requested = request(&source);
    let history = CerGasHistory::new(vec![source.clone()]).unwrap();
    for denial in 0..5 {
        let mut disclosure = Disclosure::new(std::slice::from_ref(&source));
        let selected = coverage(history.project_coverage(
            &requested,
            &cut(1, 10),
            &Label::public(),
            &disclosure.context(),
        ));
        assert!(selected.is_complete());
        assert_eq!(
            selected.complete_count(),
            3,
            "reported zero is a present quantity"
        );
        match denial {
            0 => disclosure
                .grants
                .retain(|grant| grant.source != right(source.capture().source_sha256)),
            1 => disclosure
                .grants
                .retain(|grant| grant.source != right(source.capture().publication_source)),
            2 => {
                let raw = right(source.capture().source_sha256);
                for grant in &mut disclosure.grants {
                    if grant.source == raw {
                        grant.forms.remove(&DisclosureForm::FreeText);
                    }
                }
            }
            3 => {
                let schema = right(sha(b"synthetic CER schema evidence"));
                disclosure
                    .usage
                    .sources
                    .get_mut(&schema)
                    .unwrap()
                    .fields
                    .clear();
            }
            _ => {
                for grant in &mut disclosure.grants {
                    grant.forms.remove(&DisclosureForm::TypedValue);
                }
            }
        }
        disclosure.replace_grants();
        assert_344(history.project_coverage(
            &requested,
            &cut(1, 10),
            &Label::public(),
            &disclosure.context(),
        ));
        assert_344(selected.project(&Label::public(), &disclosure.context()));
    }
}

#[test]
fn current_complete_vintage_cannot_drop_revoked_older_lineage() {
    let old = snapshot(&csv(&[row(1, "9", "337.5")]), 1, 0);
    let current = complete_snapshot(2, 20);
    let requested = request(&current);
    let entries = vec![old.clone(), current.clone()];
    let mut disclosure = Disclosure::new(&entries);
    let history = CerGasHistory::new(entries).unwrap();
    let selected = coverage(history.project_coverage(
        &requested,
        &cut(2, 30),
        &Label::public(),
        &disclosure.context(),
    ));
    assert!(selected.is_complete());
    assert_eq!(
        selected.current().source_sha256,
        current.capture().source_sha256
    );
    disclosure
        .grants
        .retain(|grant| grant.source != right(old.capture().source_sha256));
    disclosure.replace_grants();
    assert_344(history.project_coverage(
        &requested,
        &cut(2, 30),
        &Label::public(),
        &disclosure.context(),
    ));
    assert_344(selected.project(&Label::public(), &disclosure.context()));
    // The current snapshot alone remains authorized: the refusal above is
    // specifically the withdrawn authority over historical source lineage.
    disclosure
        .usage
        .sources
        .remove(&right(old.capture().source_sha256));
    let current_only = CerGasHistory::new(vec![current]).unwrap();
    assert!(
        coverage(current_only.project_coverage(
            &requested,
            &cut(2, 30),
            &Label::public(),
            &disclosure.context(),
        ))
        .is_complete()
    );
}

#[test]
fn hidden_source_suppresses_malformed_request_diagnostics_before_materialization() {
    let bytes = csv(&[row(1, "1", "37.5"), row(2, "2", "75"), row(3, "3", "112.5")]);
    let public = snapshot(&bytes, 1, 0);
    let mut metadata = capture(&bytes, 1, 0);
    metadata.admission.restrictions.label = Label::new([Restriction::Internal]).unwrap();
    let hidden = CerGasSnapshot::parse(&bytes, schema(), metadata).unwrap();
    let disclosure = Disclosure::new(std::slice::from_ref(&hidden));
    let public_history = CerGasHistory::new(vec![public.clone()]).unwrap();
    let hidden_history = CerGasHistory::new(vec![hidden]).unwrap();
    for malformed in 0..4 {
        let mut requested = request(&public);
        match malformed {
            0 => requested.schema = hash(b"wrong caller schema"),
            1 => requested.end_exclusive = date(1),
            2 => requested.required.clear(),
            _ => {
                requested.read = CerCoverageRead::ExactAtCut {
                    revision: 99,
                    source_sha256: public.capture().source_sha256,
                }
            }
        }
        assert!(
            matches!(
                public_history
                    .project_coverage(
                        &requested,
                        &cut(1, 10),
                        &Label::public(),
                        &disclosure.context(),
                    )
                    .unwrap(),
                Projected::Visible(Err(_))
            ),
            "public control must actually reach the malformed request"
        );
        assert!(matches!(
            hidden_history
                .project_coverage(
                    &requested,
                    &cut(1, 10),
                    &Label::public(),
                    &disclosure.context(),
                )
                .unwrap(),
            Projected::NotFound
        ));
    }
}

#[test]
fn retained_sender_taint_survives_later_public_projection() {
    let source = complete_snapshot(1, 0);
    let requested = request(&source);
    let mut disclosure = Disclosure::new(std::slice::from_ref(&source));
    let history = CerGasHistory::new(vec![source]).unwrap();
    let internal = Label::new([Restriction::Internal]).unwrap();
    disclosure.policy = DisclosurePolicy::new(
        1,
        vec![(world(), Label::public())],
        vec![EntitlementGrant {
            id: id("coverage-internal-reader"),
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
    let retained = coverage(history.project_coverage(
        &requested,
        &cut(1, 10),
        &internal,
        &disclosure.context(),
    ));
    assert!(retained.is_complete());
    assert!(!format!("{retained:?}").contains("Synthetic"));
    disclosure.replace_grants(); // Keeps rights; removes the Internal entitlement.
    assert!(matches!(
        retained
            .project(&Label::public(), &disclosure.context())
            .unwrap(),
        Projected::NotFound
    ));
    assert!(
        coverage(history.project_coverage(
            &requested,
            &cut(1, 10),
            &Label::public(),
            &disclosure.context(),
        ))
        .is_complete()
    );
}

#[test]
fn a_later_complete_capture_cannot_enter_current_or_last_complete_before_every_cut_coordinate() {
    let original = snapshot(&csv(&[row(1, "1", "37.5")]), 1, 0);
    let requested = request(&original);
    let later_bytes = csv(&[row(1, "2", "75"), row(2, "2", "75"), row(3, "0", "0")]);
    for coordinate in 0..4 {
        let mut metadata = capture(&later_bytes, 2, 5);
        match coordinate {
            0 => {
                metadata.publication =
                    AvailabilityTime::Supported(SupportedTime::new(at(5), at(11)).unwrap())
            }
            1 => metadata.retrieved_at = at(11),
            2 => metadata.admission.available_to_decider = AvailabilityTime::at(at(11)),
            _ => metadata.admission.sequence = 11,
        }
        let later = CerGasSnapshot::parse(&later_bytes, schema(), metadata).unwrap();
        let entries = vec![later, original.clone()];
        let disclosure = Disclosure::new(&entries);
        let baseline = coverage(
            CerGasHistory::new(vec![original.clone()])
                .unwrap()
                .project_coverage(
                    &requested,
                    &cut(10, 10),
                    &Label::public(),
                    &disclosure.context(),
                ),
        );
        let history = CerGasHistory::new(entries).unwrap();
        let early = coverage(history.project_coverage(
            &requested,
            &cut(10, 10),
            &Label::public(),
            &disclosure.context(),
        ));
        assert_eq!(early.fingerprint(), baseline.fingerprint());
        assert_eq!(early.current().revision, 1);
        assert_eq!(early.complete_count(), 1);
        assert!(early.last_complete().is_none());
        assert_eq!(
            early.require_complete().unwrap_err().refusal_code(),
            Some(201)
        );
        let late = coverage(history.project_coverage(
            &requested,
            &cut(20, 20),
            &Label::public(),
            &disclosure.context(),
        ));
        assert_eq!(late.current().revision, 2);
        assert_eq!(late.complete_count(), 3);
        assert!(late.is_complete());
        assert!(late.require_complete().is_ok());
        assert_eq!(
            coverage(history.project_coverage(
                &requested,
                &cut(10, 10),
                &Label::public(),
                &disclosure.context(),
            ))
            .fingerprint(),
            baseline.fingerprint()
        );
    }
}

#[test]
fn a_later_retrieved_conflicting_revision_does_not_rewrite_an_old_coverage_cut() {
    let original = complete_snapshot(1, 0);
    let requested = request(&original);
    let conflicting_bytes = csv(&[row(1, "8", "300"), row(2, "2", "75"), row(3, "0", "0")]);
    let mut metadata = capture(&conflicting_bytes, 1, 0);
    metadata.admission.sequence = 2;
    metadata.admission.witness = hash(b"synthetic independently admitted conflicting CER revision");
    metadata.retrieved_at = at(20);
    let conflicting = CerGasSnapshot::parse(&conflicting_bytes, schema(), metadata).unwrap();
    let entries = vec![conflicting, original.clone()];
    let disclosure = Disclosure::new(&entries);
    let baseline = coverage(
        CerGasHistory::new(vec![original])
            .unwrap()
            .project_coverage(
                &requested,
                &cut(10, 10),
                &Label::public(),
                &disclosure.context(),
            ),
    );
    let history = CerGasHistory::new(entries).unwrap();
    let old_cut = coverage(history.project_coverage(
        &requested,
        &cut(10, 10),
        &Label::public(),
        &disclosure.context(),
    ));
    assert_eq!(old_cut.fingerprint(), baseline.fingerprint());
    assert!(old_cut.is_complete());
    assert!(matches!(
        history
            .project_coverage(
                &requested,
                &cut(10, 30),
                &Label::public(),
                &disclosure.context(),
            )
            .unwrap(),
        Projected::Visible(Err(CerError::Conflicted))
    ));
    let retained = coverage(old_cut.project(&Label::public(), &disclosure.context()));
    assert_eq!(retained.fingerprint(), baseline.fingerprint());
    assert!(retained.is_complete());
}
