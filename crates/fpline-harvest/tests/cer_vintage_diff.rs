//! Real parser/history comparisons over explicitly synthetic source authority.
//! A diff is descriptive evidence; these fixtures qualify no real source or gate.
mod cer_common;

use cer_common::{Disclosure, at, capture, csv, cut, date, row, schema, sha, snapshot};
use fpline_claim::{ClaimError, Label, Projected, Restriction};
use fpline_core::{Digest, hash::hash};
use fpline_harvest::cer::*;
use fpline_time::AvailabilityTime;
use fpline_units::Rational;
use std::collections::BTreeSet;

fn request(
    before: &CerGasSnapshot,
    after: &CerGasSnapshot,
    start: u8,
    end: u8,
) -> CerVintageDiffRequest {
    CerVintageDiffRequest {
        key: before.rows()[0].key.clone(),
        start: date(start),
        end_exclusive: date(end),
        required: BTreeSet::from([CerCoverageQuantity::Volume, CerCoverageQuantity::Energy]),
        schema: before.schema().fingerprint(),
        before: CerVintageEndpoint {
            revision: before.capture().revision,
            source_sha256: before.capture().source_sha256,
            cut: cut(10, 10),
        },
        after: CerVintageEndpoint {
            revision: after.capture().revision,
            source_sha256: after.capture().source_sha256,
            cut: cut(10, 50),
        },
    }
}

fn project(
    snapshots: Vec<CerGasSnapshot>,
    request: &CerVintageDiffRequest,
) -> Result<Projected<Result<CerVintageDiffView, CerError>>, ClaimError> {
    let disclosure = Disclosure::new(&snapshots);
    CerGasHistory::new(snapshots).unwrap().project_vintage_diff(
        request,
        &Label::public(),
        &disclosure.context(),
    )
}

fn visible(
    result: Result<Projected<Result<CerVintageDiffView, CerError>>, ClaimError>,
) -> CerVintageDiffView {
    match result {
        Ok(Projected::Visible(Ok(view))) => view,
        other => panic!("expected authorized vintage diff: {other:?}"),
    }
}

fn error(result: Result<Projected<Result<CerVintageDiffView, CerError>>, ClaimError>) -> CerError {
    match result {
        Ok(Projected::Visible(Err(error))) => error,
        other => panic!("expected typed vintage-diff refusal: {other:?}"),
    }
}

fn single(state: &CerVintageDayState) -> &CerVintageObservation {
    match state {
        CerVintageDayState::Single(value) => value,
        other => panic!("expected one source observation: {other:?}"),
    }
}

#[test]
fn exact_value_changes_blank_transitions_and_zero_are_distinct() {
    let before = snapshot(
        &csv(&[
            row(1, "1", "37.5"),
            row(2, "2", "75"),
            row(3, "", "0"),
            row(4, "0", ""),
        ]),
        1,
        0,
    );
    let after = snapshot(
        &csv(&[
            row(1, "2", "75"),
            row(2, "2", ""),
            row(3, "0", "0"),
            row(4, "0", "0"),
        ]),
        2,
        20,
    );
    let requested = request(&before, &after, 1, 5);
    let view = visible(project(vec![before, after], &requested));
    let flags = |index: usize| view.days()[index].changes.clone();
    assert_eq!(
        flags(0),
        BTreeSet::from([
            CerVintageChange::ValueChanged(CerCoverageQuantity::Volume),
            CerVintageChange::ValueChanged(CerCoverageQuantity::Energy),
            CerVintageChange::ProvenanceChanged,
        ])
    );
    assert_eq!(
        flags(1),
        BTreeSet::from([
            CerVintageChange::BecameBlank(CerCoverageQuantity::Energy),
            CerVintageChange::ProvenanceChanged,
        ])
    );
    assert_eq!(
        flags(2),
        BTreeSet::from([
            CerVintageChange::Populated(CerCoverageQuantity::Volume),
            CerVintageChange::ProvenanceChanged,
        ])
    );
    assert_eq!(
        flags(3),
        BTreeSet::from([
            CerVintageChange::Populated(CerCoverageQuantity::Energy),
            CerVintageChange::ProvenanceChanged,
        ])
    );
    assert_eq!(
        single(&view.days()[2].after).quantities[&CerCoverageQuantity::Volume]
            .as_ref()
            .unwrap()
            .value(),
        Rational::ZERO
    );
    assert!(single(&view.days()[1].after).quantities[&CerCoverageQuantity::Energy].is_none());
    assert_eq!(
        single(&view.days()[1].after).raw_tokens[&CerCoverageQuantity::Energy],
        Some(String::new())
    );
    assert!(!view.has_ambiguity());
    assert!(view.require_unambiguous().is_ok());
}

#[test]
fn added_withdrawn_and_unobserved_days_never_borrow_other_vintage_values() {
    let before = snapshot(&csv(&[row(1, "1", "37.5"), row(2, "2", "75")]), 1, 0);
    let after = snapshot(&csv(&[row(1, "1", "37.5"), row(3, "3", "112.5")]), 2, 20);
    let requested = request(&before, &after, 1, 5);
    let view = visible(project(vec![before, after], &requested));
    assert_eq!(view.days()[1].after, CerVintageDayState::Missing);
    assert_eq!(
        view.days()[1].changes,
        BTreeSet::from([CerVintageChange::Withdrawn])
    );
    assert_eq!(view.days()[2].before, CerVintageDayState::Missing);
    assert_eq!(
        view.days()[2].changes,
        BTreeSet::from([CerVintageChange::Added])
    );
    assert_eq!(view.days()[3].before, CerVintageDayState::Missing);
    assert_eq!(view.days()[3].after, CerVintageDayState::Missing);
    assert!(view.days()[3].changes.is_empty());
    assert_eq!(
        single(&view.days()[1].before).quantities[&CerCoverageQuantity::Volume]
            .as_ref()
            .unwrap()
            .value(),
        Rational::new(2, 1).unwrap()
    );
    assert_eq!(
        single(&view.days()[2].after).quantities[&CerCoverageQuantity::Volume]
            .as_ref()
            .unwrap()
            .value(),
        Rational::new(3, 1).unwrap()
    );
}

#[test]
fn lexical_and_row_order_changes_are_provenance_changes_without_numeric_changes() {
    let before = snapshot(&csv(&[row(1, "1", "37.5"), row(2, "2", "75")]), 1, 0);
    let after = snapshot(
        &csv(&[row(2, "2.00", "75.0"), row(1, "1.000", "37.500")]),
        2,
        20,
    );
    let requested = request(&before, &after, 1, 3);
    let view = visible(project(vec![before.clone(), after.clone()], &requested));
    assert!(
        view.days()
            .iter()
            .all(|day| day.changes == BTreeSet::from([CerVintageChange::ProvenanceChanged]))
    );
    let left = single(&view.days()[0].before);
    let right = single(&view.days()[0].after);
    assert_eq!((left.record, right.record), (1, 2));
    assert_eq!(left.locator, before.rows()[0].locator);
    assert_eq!(right.locator, after.rows()[1].locator);
    assert_eq!(
        left.raw_tokens[&CerCoverageQuantity::Volume].as_deref(),
        Some("1")
    );
    assert_eq!(
        right.raw_tokens[&CerCoverageQuantity::Volume].as_deref(),
        Some("1.000")
    );
    assert_eq!(view.before().source_sha256, before.capture().source_sha256);
    assert_eq!(view.after().source_sha256, after.capture().source_sha256);
    assert_ne!(view.before().source_sha256, view.after().source_sha256);
}

#[test]
fn quoted_and_unquoted_blank_lexemes_remain_evidence_without_becoming_zero() {
    let before = snapshot(&csv(&[row(1, "1", "")]), 1, 0);
    let after = snapshot(&csv(&[row(1, "1", "\"\"")]), 2, 20);
    let requested = request(&before, &after, 1, 2);
    let view = visible(project(vec![before, after], &requested));
    assert_eq!(
        view.days()[0].changes,
        BTreeSet::from([CerVintageChange::ProvenanceChanged])
    );
    for state in [&view.days()[0].before, &view.days()[0].after] {
        assert!(single(state).quantities[&CerCoverageQuantity::Energy].is_none());
    }
    assert_eq!(
        single(&view.days()[0].before).raw_tokens[&CerCoverageQuantity::Energy].as_deref(),
        Some("")
    );
    assert_eq!(
        single(&view.days()[0].after).raw_tokens[&CerCoverageQuantity::Energy].as_deref(),
        Some("\"\"")
    );
}

#[test]
fn duplicate_observations_stay_visible_without_arbitrary_numeric_pairing() {
    let before = snapshot(&csv(&[row(1, "1", "37.5"), row(1, "2", "75")]), 1, 0);
    let after = snapshot(&csv(&[row(1, "9", "337.5")]), 2, 20);
    let requested = request(&before, &after, 1, 2);
    let view = visible(project(vec![before, after], &requested));
    let CerVintageDayState::Duplicate(rows) = &view.days()[0].before else {
        panic!("duplicate erased")
    };
    assert_eq!(
        rows.iter().map(|row| row.record).collect::<Vec<_>>(),
        vec![1, 2]
    );
    assert_eq!(
        view.days()[0].changes,
        BTreeSet::from([
            CerVintageChange::DuplicateBefore,
            CerVintageChange::ProvenanceChanged,
        ])
    );
    assert!(view.has_ambiguity());
    assert_eq!(
        view.require_unambiguous().unwrap_err().refusal_code(),
        Some(207)
    );
    assert_eq!(
        single(&view.days()[0].after).quantities[&CerCoverageQuantity::Volume]
            .as_ref()
            .unwrap()
            .value(),
        Rational::new(9, 1).unwrap()
    );
}

#[test]
fn equal_endpoint_is_a_real_noop_while_parser_readmission_changes_only_lineage() {
    let bytes = csv(&[row(1, "1", "37.5")]);
    let original = snapshot(&bytes, 1, 0);
    let mut requested = request(&original, &original, 1, 2);
    requested.after = requested.before.clone();
    let noop = visible(project(vec![original.clone()], &requested));
    assert!(noop.days()[0].changes.is_empty());
    assert!(!noop.lineage_changed());
    assert_eq!(noop.before(), noop.after());
    let mut metadata = original.capture().clone();
    metadata.retrieved_at = at(20);
    metadata.admission.sequence = 20;
    metadata.admission.available_to_decider = AvailabilityTime::at(at(25));
    metadata.admission.witness = hash(b"synthetic parser re-admission receipt");
    let readmission = CerGasSnapshot::parse(&bytes, schema(), metadata).unwrap();
    requested.after.cut = cut(20, 30);
    let view = visible(project(
        vec![original.clone(), readmission.clone()],
        &requested,
    ));
    assert!(view.days()[0].changes.is_empty());
    assert!(view.lineage_changed());
    assert_eq!(
        view.before(),
        view.after(),
        "receipt order preserves the original source representative"
    );
    assert_eq!(view.material_sequence(), 20);
    assert_eq!(view.material_availability(), AvailabilityTime::at(at(25)));
    assert_eq!(
        view.material_witnesses(),
        &BTreeSet::from([
            original.capture().admission.witness,
            readmission.capture().admission.witness,
        ])
    );
}

#[test]
fn exact_targets_and_both_cuts_are_pinned_without_importing_higher_private_revisions() {
    let before = snapshot(&csv(&[row(1, "1", "37.5")]), 1, 0);
    let after = snapshot(&csv(&[row(1, "2", "75")]), 2, 20);
    let requested = request(&before, &after, 1, 2);
    let baseline = visible(project(vec![before.clone(), after.clone()], &requested));
    let later_bytes = csv(&[row(1, "3", "112.5")]);
    let mut metadata = capture(&later_bytes, 3, 25);
    metadata.admission.restrictions.label = Label::new([Restriction::Internal]).unwrap();
    let later = CerGasSnapshot::parse(&later_bytes, schema(), metadata).unwrap();
    let unchanged = visible(project(
        vec![later, after.clone(), before.clone()],
        &requested,
    ));
    assert_eq!(baseline, unchanged);
    assert_eq!(baseline.request().before.cut, requested.before.cut);
    assert_eq!(baseline.request().after.cut, requested.after.cut);
    let mut changed_cut = requested.clone();
    changed_cut.after.cut = cut(10, 60);
    let different = visible(project(vec![before, after], &changed_cut));
    assert_eq!(baseline.days(), different.days());
    assert_ne!(baseline.fingerprint(), different.fingerprint());
}

#[test]
fn explicit_sha_does_not_resolve_same_issuer_revision_conflicts() {
    let before = snapshot(&csv(&[row(1, "1", "37.5")]), 1, 0);
    let after = snapshot(&csv(&[row(1, "2", "75")]), 2, 20);
    let conflict = snapshot(&csv(&[row(1, "3", "112.5")]), 2, 21);
    let requested = request(&before, &after, 1, 2);
    assert_eq!(
        error(project(vec![before, after, conflict], &requested)),
        CerError::Conflicted
    );
}

#[test]
fn absent_exact_raw_identity_is_no_observation_not_a_substitute_vintage() {
    let before = snapshot(&csv(&[row(1, "1", "37.5")]), 1, 0);
    let after = snapshot(&csv(&[row(1, "2", "75")]), 2, 20);
    let mut requested = request(&before, &after, 1, 2);
    requested.after.source_sha256 = sha(b"not one of the admitted captures");
    assert_eq!(
        error(project(vec![before, after], &requested)),
        CerError::NoObservation
    );
}

#[test]
fn requested_quantities_and_half_open_date_range_control_comparison() {
    let before = snapshot(&csv(&[row(1, "1", "37.5"), row(2, "2", "75")]), 1, 0);
    let after = snapshot(&csv(&[row(1, "1", "999"), row(2, "999", "999")]), 2, 20);
    let mut requested = request(&before, &after, 1, 2);
    requested.required = BTreeSet::from([
        CerCoverageQuantity::Volume,
        CerCoverageQuantity::CapacityVolume,
        CerCoverageQuantity::CapacityEnergy,
    ]);
    let view = visible(project(vec![before, after], &requested));
    assert_eq!(view.days().len(), 1);
    assert_eq!(
        view.days()[0].changes,
        BTreeSet::from([CerVintageChange::ProvenanceChanged])
    );
    let observed = single(&view.days()[0].after);
    assert!(
        !observed
            .quantities
            .contains_key(&CerCoverageQuantity::Energy)
    );
    assert_eq!(
        observed.quantities[&CerCoverageQuantity::CapacityVolume]
            .as_ref()
            .unwrap()
            .unit(),
        CerQuantityUnit::ThousandCubicMetresPerDay
    );
    assert_eq!(
        observed.quantities[&CerCoverageQuantity::CapacityEnergy],
        None
    );
    assert_eq!(
        observed.raw_tokens[&CerCoverageQuantity::CapacityEnergy],
        None
    );
}

#[test]
fn malformed_reverse_empty_and_unobserved_requests_cannot_claim_a_comparison() {
    let before = snapshot(&csv(&[row(1, "1", "37.5")]), 1, 0);
    let after = snapshot(&csv(&[row(1, "2", "75")]), 2, 20);
    let base = request(&before, &after, 1, 2);
    for invalid in 0..5 {
        let mut requested = base.clone();
        match invalid {
            0 => requested.required.clear(),
            1 => requested.end_exclusive = requested.start,
            2 => {
                requested.before = base.after.clone();
                requested.after = base.before.clone();
            }
            3 => requested.schema = Digest::from_bytes([0; 32]),
            _ => requested.key.point.clear(),
        }
        assert_eq!(
            error(project(vec![before.clone(), after.clone()], &requested)),
            CerError::InvalidCapture
        );
    }
    let mut too_large = base.clone();
    too_large.end_exclusive = too_large
        .start
        .checked_add_days(MAX_CER_VINTAGE_DIFF_DAYS as i64 + 1)
        .unwrap();
    assert_eq!(
        error(project(vec![before.clone(), after.clone()], &too_large)),
        CerError::Limit
    );
    let mut absent = base;
    absent.start = date(2);
    absent.end_exclusive = date(3);
    assert_eq!(
        error(project(vec![before, after], &absent)),
        CerError::NoObservation
    );
}

#[test]
fn input_permutation_retained_projection_and_full_evidence_are_deterministic() {
    let before = snapshot(&csv(&[row(1, "1", "37.5")]), 1, 0);
    let after = snapshot(&csv(&[row(1, "2", "75")]), 2, 20);
    let requested = request(&before, &after, 1, 2);
    let snapshots = vec![before.clone(), after.clone()];
    let disclosure = Disclosure::new(&snapshots);
    let view = visible(project(snapshots, &requested));
    assert_eq!(
        view,
        visible(project(vec![after.clone(), before.clone()], &requested))
    );
    assert_eq!(
        view,
        visible(view.project(&Label::public(), &disclosure.context()))
    );
    assert_eq!(view.scope(), &before.capture().scope);
    assert_eq!(view.before().publication, AvailabilityTime::at(at(0)));
    assert_eq!(view.after().publication, AvailabilityTime::at(at(20)));
    assert_eq!(view.before().retrieved_at, at(0));
    assert_eq!(view.after().retrieved_at, at(20));
    assert_eq!(view.before().admission, before.capture().admission);
    assert_eq!(view.after().admission, after.capture().admission);
    for source in [
        before.capture().source_sha256,
        after.capture().source_sha256,
    ] {
        assert!(view.material_sources().contains(&source));
        assert!(
            view.source_restrictions()
                .rights
                .sources()
                .contains(&cer_common::right(source))
        );
    }
    assert!(!format!("{view:?}").contains("Synthetic"));
    assert!(!format!("{view:?}").contains("Fixture Border"));
}

#[test]
fn actual_source_excerpt_preserves_embedded_crlf_in_the_exact_series_key() {
    // Downloaded source bytes, but synthetic revision/publication/admission
    // evidence: this test does not create a qualified real source vintage.
    let bytes = include_bytes!("fixtures/cer/tcpl-mainline-excerpt.csv");
    let before = snapshot(bytes, 1, 0);
    let after = snapshot(bytes, 2, 20);
    let mut requested = request(&before, &after, 1, 2);
    requested.start = before.rows()[0].date;
    requested.end_exclusive = requested.start.checked_add_days(1).unwrap();
    let view = visible(project(vec![before, after], &requested));
    assert!(view.request().key.pipeline.contains("\r\n"));
    assert_eq!(
        view.days()[0].changes,
        BTreeSet::from([CerVintageChange::ProvenanceChanged])
    );
    assert_eq!(view.before().source_sha256, sha(bytes));
    assert_eq!(view.after().source_sha256, sha(bytes));
}
