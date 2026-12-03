//! Dataset completeness uses the real CER parser/history. Admission, rights
//! and publication evidence in these tests are explicitly synthetic fixtures.
mod cer_common;

use cer_common::{Disclosure, at, capture, csv, cut, date, row, schema, snapshot};
use fpline_claim::{ClaimError, Label, Projected, Restriction, SourceSha256};
use fpline_core::hash::hash;
use fpline_harvest::cer::*;
use fpline_time::{AvailabilityTime, SupportedTime};
use std::collections::BTreeSet;

fn request(source: &CerGasSnapshot, start: u8, end: u8) -> CerCoverageRequest {
    CerCoverageRequest {
        key: source.rows()[0].key.clone(),
        start: date(start),
        end_exclusive: date(end),
        required: BTreeSet::from([CerCoverageQuantity::Volume, CerCoverageQuantity::Energy]),
        schema: source.schema().fingerprint(),
        read: CerCoverageRead::LatestAtCut,
    }
}

fn project(
    snapshots: Vec<CerGasSnapshot>,
    request: &CerCoverageRequest,
    cut: &fpline_claim::QueryCut,
) -> Result<Projected<Result<CerCoverageView, CerError>>, ClaimError> {
    let disclosure = Disclosure::new(&snapshots);
    CerGasHistory::new(snapshots).unwrap().project_coverage(
        request,
        cut,
        &Label::public(),
        &disclosure.context(),
    )
}

fn visible(
    result: Result<Projected<Result<CerCoverageView, CerError>>, ClaimError>,
) -> CerCoverageView {
    match result {
        Ok(Projected::Visible(Ok(view))) => view,
        other => panic!("expected visible coverage, got {other:?}"),
    }
}

fn error(result: Result<Projected<Result<CerCoverageView, CerError>>, ClaimError>) -> CerError {
    match result {
        Ok(Projected::Visible(Err(error))) => error,
        other => panic!("expected typed coverage refusal, got {other:?}"),
    }
}

#[test]
fn complete_exact_grid_keeps_zero_signed_values_and_distinct_time_coordinates() {
    let bytes = csv(&[row(1, "0", "0"), row(2, "-1.25", "-46.875")]);
    let mut metadata = capture(&bytes, 1, 0);
    metadata.publication = AvailabilityTime::Supported(SupportedTime::new(at(0), at(3)).unwrap());
    metadata.retrieved_at = at(5);
    metadata.admission.available_to_decider = AvailabilityTime::at(at(8));
    let source = CerGasSnapshot::parse(&bytes, schema(), metadata.clone()).unwrap();
    let request = request(&source, 1, 3);
    let view = visible(project(vec![source.clone()], &request, &cut(1, 10)));
    assert!(view.is_complete());
    assert!(view.require_complete().is_ok());
    assert_eq!(view.complete_count(), 2);
    assert!(view.missing_windows().is_empty());
    assert!(
        view.days()
            .iter()
            .all(|day| day.state == CerCoverageDayState::Complete)
    );
    assert_eq!(view.current().source_sha256, metadata.source_sha256);
    assert_eq!(view.current().publication, metadata.publication);
    assert_eq!(view.current().retrieved_at, at(5));
    assert_eq!(
        view.current().admission.available_to_decider,
        AvailabilityTime::at(at(8))
    );
    assert_eq!(view.current().snapshot, source.fingerprint());
    assert_eq!(view.cut(), &cut(1, 10));
    assert_eq!(view.schema(), schema().fingerprint());
    assert_ne!(view.parser_fingerprint(), hash(b""));
}

#[test]
fn never_seen_missing_and_explicit_whole_vintage_withdrawals_remain_distinct() {
    let original = snapshot(
        &csv(&[row(1, "1", "37.5"), row(2, "2", "75"), row(4, "4", "150")]),
        1,
        0,
    );
    let latest = snapshot(&csv(&[row(1, "1", "37.5")]), 2, 20);
    let request = request(&original, 1, 5);
    let view = visible(project(vec![original, latest], &request, &cut(2, 30)));
    assert_eq!(
        view.days()
            .iter()
            .map(|day| day.state.clone())
            .collect::<Vec<_>>(),
        vec![
            CerCoverageDayState::Complete,
            CerCoverageDayState::Withdrawn,
            CerCoverageDayState::Missing,
            CerCoverageDayState::Withdrawn,
        ]
    );
    assert_eq!(
        view.missing_windows(),
        &[CerCoverageGap {
            start: date(2),
            end_exclusive: date(5)
        }]
    );
    assert_eq!(view.complete_count(), 1);
    assert_eq!(
        view.require_complete().unwrap_err(),
        CerError::NoObservation
    );
    assert!(
        view.last_complete().is_none(),
        "neither whole vintage covers the declared grid"
    );
}

#[test]
fn last_complete_is_a_separate_witness_and_never_fills_current_holes() {
    let original = snapshot(&csv(&[row(1, "1", "37.5"), row(2, "2", "75")]), 1, 0);
    let latest = snapshot(&csv(&[row(1, "3", "112.5")]), 2, 20);
    let request = request(&original, 1, 3);
    let view = visible(project(
        vec![original.clone(), latest.clone()],
        &request,
        &cut(2, 30),
    ));
    assert_eq!(view.current().revision, 2);
    assert_eq!(view.current().source_sha256, latest.capture().source_sha256);
    assert_eq!(view.last_complete().unwrap().revision, 1);
    assert_eq!(
        view.last_complete().unwrap().source_sha256,
        original.capture().source_sha256
    );
    assert_eq!(view.days()[1].state, CerCoverageDayState::Withdrawn);
    assert_eq!(view.scope(), &original.capture().scope);
    assert_eq!(view.material_sequence(), 2);
    assert_eq!(view.material_availability(), AvailabilityTime::at(at(20)));
    assert_eq!(
        view.material_witnesses(),
        &BTreeSet::from([
            original.capture().admission.witness,
            latest.capture().admission.witness,
        ])
    );
    for source in [
        original.capture().source_sha256,
        latest.capture().source_sha256,
    ] {
        assert!(view.material_sources().contains(&source));
        assert!(
            view.source_restrictions()
                .rights
                .sources()
                .contains(&cer_common::right(source))
        );
    }
    assert!(!view.is_complete());
    assert_eq!(
        view.require_complete().unwrap_err().refusal_code(),
        Some(201)
    );
}

#[test]
fn blank_required_quantities_and_duplicate_observations_do_not_become_complete() {
    let source = snapshot(
        &csv(&[
            row(1, "0", ""),
            row(2, "1", "37.5"),
            row(2, "1", "37.5"),
            row(3, "", "0"),
        ]),
        1,
        0,
    );
    let request = request(&source, 1, 4);
    let view = visible(project(vec![source], &request, &cut(1, 10)));
    assert_eq!(
        view.days()[0].state,
        CerCoverageDayState::MissingQuantities(BTreeSet::from([CerCoverageQuantity::Energy]))
    );
    assert_eq!(
        view.days()[1].state,
        CerCoverageDayState::Duplicate {
            records: vec![2, 3]
        }
    );
    assert_eq!(
        view.days()[2].state,
        CerCoverageDayState::MissingQuantities(BTreeSet::from([CerCoverageQuantity::Volume]))
    );
    assert_eq!(view.complete_count(), 0);
    assert!(view.last_complete().is_none());
    assert_eq!(
        view.missing_windows(),
        &[CerCoverageGap {
            start: date(1),
            end_exclusive: date(4)
        }]
    );
}

#[test]
fn required_quantity_selection_is_exact_and_missing_optional_columns_are_explicit() {
    let source = snapshot(&csv(&[row(1, "", "0")]), 1, 0);
    let mut request = request(&source, 1, 2);
    request.required = BTreeSet::from([
        CerCoverageQuantity::Energy,
        CerCoverageQuantity::CapacityVolume,
    ]);
    assert!(visible(project(vec![source.clone()], &request, &cut(1, 10))).is_complete());
    request.required.insert(CerCoverageQuantity::CapacityEnergy);
    let view = visible(project(vec![source], &request, &cut(1, 10)));
    assert_eq!(
        view.days()[0].state,
        CerCoverageDayState::MissingQuantities(BTreeSet::from([
            CerCoverageQuantity::CapacityEnergy
        ]))
    );
    assert!(!view.is_complete());
}

#[test]
fn exact_historical_read_keeps_an_older_complete_whole_vintage_at_the_original_cut() {
    let original = snapshot(&csv(&[row(1, "1", "37.5"), row(2, "2", "75")]), 1, 0);
    let latest = snapshot(&csv(&[row(1, "9", "337.5")]), 2, 20);
    let mut request = request(&original, 1, 3);
    request.read = CerCoverageRead::ExactAtCut {
        revision: 1,
        source_sha256: original.capture().source_sha256,
    };
    let view = visible(project(
        vec![original.clone(), latest.clone()],
        &request,
        &cut(2, 30),
    ));
    assert_eq!(view.read(), request.read);
    assert_eq!(view.current().revision, 1);
    assert!(view.is_complete());
    request.read = CerCoverageRead::ExactAtCut {
        revision: 2,
        source_sha256: latest.capture().source_sha256,
    };
    assert_eq!(
        error(project(vec![original, latest], &request, &cut(1, 10))),
        CerError::AvailabilityLookahead,
        "explicit later bytes cannot bypass original admission/publication eligibility"
    );
}

#[test]
fn exact_revision_sha_does_not_erase_a_same_revision_payload_conflict() {
    let a = snapshot(&csv(&[row(1, "1", "37.5")]), 1, 0);
    let b = snapshot(&csv(&[row(1, "2", "75")]), 1, 1);
    let mut request = request(&a, 1, 2);
    request.read = CerCoverageRead::ExactAtCut {
        revision: 1,
        source_sha256: a.capture().source_sha256,
    };
    assert_eq!(
        error(project(vec![a, b], &request, &cut(1, 10))),
        CerError::Conflicted
    );
}

#[test]
fn strict_schema_pin_refuses_new_structure_but_preserves_explicit_old_vintage() {
    let original = snapshot(&csv(&[row(1, "1", "37.5")]), 1, 0);
    let mut headers = schema().headers().to_vec();
    headers.push("Capacity (GJ/d)".into());
    let changed_schema = CerGasSchema::new(
        cer_common::id("cer.fixture.changed"),
        schema().source(),
        headers,
    )
    .unwrap();
    let changed_bytes = format!(
        "{}\r\n{},3750\r\n",
        changed_schema.headers().join(","),
        row(1, "1", "37.5").trim_end()
    )
    .into_bytes();
    let changed = CerGasSnapshot::parse(
        &changed_bytes,
        changed_schema.clone(),
        capture(&changed_bytes, 2, 20),
    )
    .unwrap();
    let mut request = request(&original, 1, 2);
    assert_eq!(
        error(project(
            vec![original.clone(), changed.clone()],
            &request,
            &cut(2, 30)
        )),
        CerError::SchemaDrift
    );
    request.read = CerCoverageRead::ExactAtCut {
        revision: 1,
        source_sha256: original.capture().source_sha256,
    };
    assert!(
        visible(project(
            vec![original.clone(), changed.clone()],
            &request,
            &cut(2, 30)
        ))
        .is_complete()
    );
    request.read = CerCoverageRead::LatestAtCut;
    request.schema = changed_schema.fingerprint();
    request.required.insert(CerCoverageQuantity::CapacityEnergy);
    let view = visible(project(vec![original, changed], &request, &cut(2, 30)));
    assert!(view.is_complete());
    assert_eq!(
        view.last_complete().unwrap().revision,
        2,
        "old structure cannot qualify a new pinned schema"
    );
}

#[test]
fn repeated_raw_capture_and_parser_readmission_never_refresh_original_complete_coordinates() {
    let bytes = csv(&[row(1, "1", "37.5"), row(2, "2", "75")]);
    let original = snapshot(&bytes, 1, 0);
    let recapture = snapshot(&bytes, 2, 20);
    let mut metadata = recapture.capture().clone();
    metadata.retrieved_at = at(40);
    metadata.admission.sequence = 3;
    metadata.admission.available_to_decider = AvailabilityTime::at(at(45));
    metadata.admission.witness = hash(b"synthetic parser readmission");
    let readmission = CerGasSnapshot::parse(&bytes, schema(), metadata).unwrap();
    let request = request(&original, 1, 3);
    let view = visible(project(
        vec![readmission, original.clone(), recapture],
        &request,
        &cut(3, 50),
    ));
    assert_eq!(view.current().revision, 2);
    assert_eq!(
        view.current().retrieved_at,
        at(20),
        "original same-revision receipt remains represented"
    );
    let last = view.last_complete().unwrap();
    assert_eq!(last.revision, 1);
    assert_eq!(last.publication, original.capture().publication);
    assert_eq!(last.retrieved_at, original.capture().retrieved_at);
    assert_eq!(last.admission, original.capture().admission);
}

#[test]
fn canonical_decimal_and_row_order_changes_do_not_refresh_scoped_complete_origin() {
    let original = snapshot(&csv(&[row(1, "1", "37.5"), row(2, "2", "75")]), 1, 0);
    let respelled = snapshot(
        &csv(&[row(2, "2.000", "75.0"), row(1, "1.00", "37.500")]),
        2,
        20,
    );
    assert_ne!(
        original.capture().source_sha256,
        respelled.capture().source_sha256
    );
    let request = request(&original, 1, 3);
    let view = visible(project(
        vec![original.clone(), respelled.clone()],
        &request,
        &cut(2, 30),
    ));
    assert_eq!(
        view.current().source_sha256,
        respelled.capture().source_sha256
    );
    assert_eq!(
        view.last_complete().unwrap().source_sha256,
        original.capture().source_sha256
    );
    assert_eq!(view.last_complete().unwrap().revision, 1);
}

#[test]
fn real_amendment_or_incomplete_intervening_state_makes_reinstatement_a_new_complete_run() {
    let a_bytes = csv(&[row(1, "1", "37.5"), row(2, "2", "75")]);
    let a = snapshot(&a_bytes, 1, 0);
    let reversion = snapshot(&a_bytes, 3, 40);
    for intervening in [
        csv(&[row(1, "9", "337.5"), row(2, "2", "75")]),
        csv(&[row(1, "1", "37.5")]),
        csv(&[row(1, "1", "37.5"), row(2, "2", "75"), row(2, "2", "75")]),
        csv(&[row(1, "1", "37.5"), row(2, "2", "")]),
    ] {
        let middle = snapshot(&intervening, 2, 20);
        let request = request(&a, 1, 3);
        let view = visible(project(
            vec![a.clone(), middle, reversion.clone()],
            &request,
            &cut(3, 50),
        ));
        assert!(view.is_complete());
        assert_eq!(view.last_complete().unwrap().revision, 3);
        assert_eq!(
            view.last_complete().unwrap().publication,
            AvailabilityTime::at(at(40))
        );
    }
}

#[test]
fn vacuous_inverted_unbounded_or_unknown_series_requests_cannot_claim_completeness() {
    let source = snapshot(&csv(&[row(1, "1", "37.5")]), 1, 0);
    let base = request(&source, 1, 2);
    let mut invalid = base.clone();
    invalid.required.clear();
    assert_eq!(
        error(project(vec![source.clone()], &invalid, &cut(1, 10))),
        CerError::InvalidCapture
    );
    let mut invalid = base.clone();
    invalid.end_exclusive = invalid.start;
    assert_eq!(
        error(project(vec![source.clone()], &invalid, &cut(1, 10))),
        CerError::InvalidCapture
    );
    let mut invalid = base.clone();
    invalid.start = date(3);
    assert_eq!(
        error(project(vec![source.clone()], &invalid, &cut(1, 10))),
        CerError::InvalidCapture
    );
    let mut invalid = base.clone();
    invalid.end_exclusive = invalid
        .start
        .checked_add_days(MAX_CER_COVERAGE_DAYS as i64 + 1)
        .unwrap();
    assert_eq!(
        error(project(vec![source.clone()], &invalid, &cut(1, 10))),
        CerError::Limit
    );
    let mut unknown = base;
    unknown.key.direction = "south".into();
    assert_eq!(
        error(project(vec![source], &unknown, &cut(1, 10))),
        CerError::NoObservation
    );
}

#[test]
fn retained_projection_and_input_permutation_reproduce_identical_coverage() {
    let first = snapshot(&csv(&[row(1, "1", "37.5"), row(2, "2", "75")]), 1, 0);
    let second = snapshot(&csv(&[row(1, "3", "112.5"), row(2, "4", "150")]), 2, 20);
    let request = request(&first, 1, 3);
    let snapshots = vec![first.clone(), second.clone()];
    let disclosure = Disclosure::new(&snapshots);
    let a = visible(project(snapshots, &request, &cut(2, 30)));
    let b = visible(project(vec![second, first], &request, &cut(2, 30)));
    assert_eq!(a, b);
    assert_eq!(a.fingerprint(), b.fingerprint());
    assert_eq!(
        visible(a.project(&Label::public(), &disclosure.context())),
        a
    );
    assert!(!format!("{a:?}").contains("Fixture Border"));
    assert!(!format!("{a:?}").contains(
        &fpline_core::Digest::from_bytes(*a.current().source_sha256.as_bytes()).to_hex()
    ));
}

#[test]
fn actual_cer_excerpt_is_validated_with_original_field_identity_and_explicit_fixture_authority() {
    // Exact downloaded excerpt, with synthetic disclosure/admission/publication
    // metadata. This does not qualify it as an official admitted vintage.
    let bytes = include_bytes!("fixtures/cer/tcpl-mainline-excerpt.csv");
    let source = snapshot(bytes, 1, 0);
    let first = &source.rows()[0];
    let request = CerCoverageRequest {
        key: first.key.clone(),
        start: first.date,
        end_exclusive: first.date.checked_add_days(1).unwrap(),
        required: BTreeSet::from([CerCoverageQuantity::Energy, CerCoverageQuantity::Volume]),
        schema: source.schema().fingerprint(),
        read: CerCoverageRead::LatestAtCut,
    };
    let expected: SourceSha256 = source.capture().source_sha256;
    let view = visible(project(vec![source], &request, &cut(1, 10)));
    assert!(view.is_complete());
    assert!(view.key().pipeline.contains("\r\n"));
    assert_eq!(view.current().source_sha256, expected);
}

#[test]
fn forced_exact_vintage_obeys_every_cut_coordinate_and_checks_rights_before_208() {
    let old = snapshot(&csv(&[row(1, "1", "37.5")]), 1, 0);
    let bytes = csv(&[row(1, "2", "75")]);
    for fence in 0..6 {
        let mut metadata = capture(&bytes, 2, 0);
        metadata.admission.sequence = 1;
        metadata.admission.ordinal = 1;
        match fence {
            0 => {
                metadata.publication =
                    AvailabilityTime::Supported(SupportedTime::new(at(0), at(20)).unwrap())
            }
            1 => metadata.retrieved_at = at(20),
            2 => {
                metadata.admission.available_to_decider =
                    AvailabilityTime::Supported(SupportedTime::new(at(0), at(20)).unwrap())
            }
            3 => metadata.admission.sequence = 2,
            4 => metadata.publication = AvailabilityTime::Unknown,
            _ => metadata.publication = AvailabilityTime::at(at(20)),
        }
        let target = CerGasSnapshot::parse(&bytes, schema(), metadata).unwrap();
        let mut requested = request(&target, 1, 2);
        requested.read = CerCoverageRead::ExactAtCut {
            revision: 2,
            source_sha256: target.capture().source_sha256,
        };
        let entries = if fence == 5 {
            vec![target.clone()]
        } else {
            vec![old.clone(), target.clone()]
        };
        assert_eq!(
            error(project(entries.clone(), &requested, &cut(1, 10))),
            CerError::AvailabilityLookahead,
            "forced exact evidence must not cross fence {fence}"
        );
        if fence == 0 {
            let mut disclosure = Disclosure::new(&entries);
            disclosure
                .grants
                .retain(|grant| grant.source != cer_common::right(target.capture().source_sha256));
            disclosure.replace_grants();
            let history = CerGasHistory::new(entries).unwrap();
            match history.project_coverage(
                &requested,
                &cut(1, 10),
                &Label::public(),
                &disclosure.context(),
            ) {
                Err(ClaimError::Refused(refusal)) => assert_eq!(refusal.code.number(), 344),
                Ok(Projected::Visible(Err(error))) => assert_eq!(error.refusal_code(), Some(344)),
                other => panic!("the unavailable target must be authorized before 208: {other:?}"),
            }
        }
    }
}

#[test]
fn hidden_fenced_target_is_suppressed_and_an_unknown_sha_is_not_lookahead_evidence() {
    let old = snapshot(&csv(&[row(1, "1", "37.5")]), 1, 0);
    let bytes = csv(&[row(1, "2", "75")]);
    let mut metadata = capture(&bytes, 2, 20);
    metadata.admission.restrictions.label = Label::new([Restriction::Internal]).unwrap();
    let target = CerGasSnapshot::parse(&bytes, schema(), metadata).unwrap();
    let mut requested = request(&old, 1, 2);
    requested.read = CerCoverageRead::ExactAtCut {
        revision: 2,
        source_sha256: target.capture().source_sha256,
    };
    assert!(matches!(
        project(vec![old.clone(), target.clone()], &requested, &cut(1, 10)).unwrap(),
        Projected::NotFound
    ));
    requested.read = CerCoverageRead::ExactAtCut {
        revision: 2,
        source_sha256: cer_common::sha(b"unknown raw capture"),
    };
    assert_eq!(
        error(project(vec![old, target], &requested, &cut(1, 10))),
        CerError::NoObservation
    );
}

#[test]
fn an_eligible_exact_capture_is_not_tainted_by_a_later_private_duplicate() {
    let bytes = csv(&[row(1, "1", "37.5")]);
    let original = snapshot(&bytes, 1, 0);
    let mut metadata = original.capture().clone();
    metadata.publication = AvailabilityTime::Supported(SupportedTime::new(at(0), at(20)).unwrap());
    metadata.retrieved_at = at(20);
    metadata.admission.sequence = 2;
    metadata.admission.available_to_decider = AvailabilityTime::at(at(25));
    metadata.admission.restrictions.label = Label::new([Restriction::Internal]).unwrap();
    metadata.admission.witness = hash(b"synthetic later private recapture");
    let later = CerGasSnapshot::parse(&bytes, schema(), metadata).unwrap();
    let mut requested = request(&original, 1, 2);
    requested.read = CerCoverageRead::ExactAtCut {
        revision: 1,
        source_sha256: original.capture().source_sha256,
    };
    let before = visible(project(vec![original.clone()], &requested, &cut(1, 10)));
    let after = visible(project(vec![original, later], &requested, &cut(1, 10)));
    assert_eq!(before, after);
    assert_eq!(before.fingerprint(), after.fingerprint());
}
