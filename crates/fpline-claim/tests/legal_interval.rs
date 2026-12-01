//! Legal histories answer a whole requested interval at one original knowledge
//! cut. Synthetic cases below specify the issuer timeline directly; neither a
//! sample at its first instant nor a newer sequence replaces the full answer.
mod common;
mod records_common;

use common::{digest, interval, scope, time};
use fpline_claim::*;
use fpline_time::{AvailabilityTime, LegalTime, SupportedTime, TimeEvidence, TimeInterval, TimeSource};
use fpline_units::WorldId;
use records_common::{Disclosure, disclosure, known, legal_spec, version, visible};
use std::collections::BTreeSet;

fn world() -> WorldId { WorldId::parse("sim.w7kq2ma.3e81c0d9").unwrap() }
fn final_review() -> LegalStatus { LegalStatus::Final { judicial_review_pending: true } }
fn remanded() -> LegalStatus { LegalStatus::VacatedOrRemanded { vacatur: false } }
fn spec(at: i64, status: LegalStatus, span: TimeInterval) -> LegalFactSpec {
    let mut spec = legal_spec(&world(), at, status);
    spec.time = LegalTime::new(SupportedTime::at(time(at)), span,
        AvailabilityTime::at(time(at + 1)),
        TimeEvidence::new(TimeSource::Filing, time(at + 1), Some(0)).unwrap());
    spec
}
fn root(at: i64, status: LegalStatus, span: TimeInterval) -> LegalFact {
    LegalFact::from_admitted_act(spec(at, status, span), &Label::public()).unwrap()
}
fn next(previous: &LegalFact, at: i64, status: LegalStatus,
    span: TimeInterval, change: LegalChange) -> LegalFact {
    LegalFact::supersede(previous, spec(at, status, span), change,
        BTreeSet::new(), &Label::public()).unwrap()
}
fn select(history: &LegalHistory, span: TimeInterval, cut: &QueryCut,
    reader: &Disclosure) -> LegalIntervalSelection {
    visible(history.project_interval(&world(), span, cut, &reader.context()).unwrap()).unwrap()
}
fn timeline(selection: &LegalIntervalSelection) -> Vec<(i64, i64, LegalFactId, LegalStatus)> {
    selection.segments().iter().map(|segment| (
        segment.interval().start().unix_seconds(), segment.interval().end().unix_seconds(),
        segment.view().id(), segment.view().status(),
    )).collect()
}
fn assert_point(history: &LegalHistory, at: i64, cut: &QueryCut,
    reader: &Disclosure, expected: LegalFactId) {
    let view = visible(history.project_at(&world(), time(at), cut, &reader.context()).unwrap()).unwrap();
    assert_eq!(view.id(), expected);
}

#[test]
fn the_entire_half_open_status_timeline_is_selected_at_one_cut() {
    let a = root(10, LegalStatus::EffectiveSubjectToRefund, interval(100, 400));
    let b = next(&a, 20, final_review(), interval(200, 400), LegalChange::StatusTransition);
    let c = next(&b, 30, remanded(), interval(300, 400), LegalChange::StatusTransition);
    let d = next(&c, 40, LegalStatus::VacatedOrRemanded { vacatur: true },
        interval(350, 400), LegalChange::StatusTransition);
    let history = LegalHistory::from_admitted(vec![version(a.clone(), 1, 11),
        version(b.clone(), 2, 21), version(c.clone(), 3, 31), version(d.clone(), 4, 41)]).unwrap();
    let cut = known(4, 50);
    let reader = disclosure(&world(), false);
    let selection = select(&history, interval(150, 375), &cut, &reader);
    assert_eq!(selection.world(), &world());
    assert_eq!(selection.cut(), &cut);
    assert_eq!(selection.interval(), interval(150, 375));
    assert_eq!(timeline(&selection), vec![
        (150, 200, a.id(), LegalStatus::EffectiveSubjectToRefund),
        (200, 300, b.id(), final_review()),
        (300, 350, c.id(), remanded()),
        (350, 375, d.id(), LegalStatus::VacatedOrRemanded { vacatur: true }),
    ]);
    for segment in selection.segments() {
        assert_eq!(segment.view().query_cut(), Some(&cut));
        assert_eq!(segment.view().effective_at(), Some(segment.interval().start()));
        assert_eq!(segment.view().status_witness().unwrap().cut, cut);
        assert_eq!(segment.view().refund_conditions(), &BTreeSet::from([scope("refund-condition")]));
        assert_point(&history, segment.interval().start().unix_seconds(), &cut, &reader, segment.view().id());
        assert_point(&history, segment.interval().end().unix_seconds() - 1, &cut, &reader, segment.view().id());
    }
    assert_eq!(select(&history, interval(200, 300), &cut, &reader).segments().len(), 1);
    assert_eq!(history.project_at(&world(), time(400), &cut, &reader.context()).unwrap(), Projected::NotFound);
}

#[test]
fn an_available_descendant_replaces_ancestors_through_an_unavailable_intermediate() {
    let a = root(10, LegalStatus::Filed, interval(100, 300));
    let b = next(&a, 20, LegalStatus::Suspended, interval(100, 300), LegalChange::StatusTransition);
    let c = next(&b, 30, LegalStatus::EffectiveSubjectToRefund, interval(100, 300), LegalChange::StatusTransition);
    let mut unavailable = version(b, 2, 21);
    unavailable.available_to_decider = AvailabilityTime::Unknown;
    let history = LegalHistory::from_admitted(vec![version(a.clone(), 1, 11),
        unavailable, version(c.clone(), 3, 31)]).unwrap();
    let reader = disclosure(&world(), false);
    let old_cut = known(2, 100);
    assert_eq!(timeline(&select(&history, interval(100, 300), &old_cut, &reader)),
        vec![(100, 300, a.id(), LegalStatus::Filed)]);
    let cut = known(3, 100);
    assert_eq!(timeline(&select(&history, interval(100, 300), &cut, &reader)),
        vec![(100, 300, c.id(), LegalStatus::EffectiveSubjectToRefund)]);
    assert_point(&history, 175, &cut, &reader, c.id());
}

#[test]
fn an_unavailable_intermediates_wider_replacement_scope_is_not_imported() {
    let a = root(10, final_review(), interval(100, 300));
    let b = next(&a, 20, final_review(), interval(100, 200), LegalChange::Correction);
    let c = next(&b, 30, final_review(), interval(100, 150), LegalChange::Correction);
    let history = LegalHistory::from_admitted(vec![version(a.clone(), 1, 11),
        version(b, 2, 90), version(c.clone(), 3, 31)]).unwrap();
    let reader = disclosure(&world(), false);
    let early = known(3, 40);
    // C proves ordering inside its own [100,150) and direct replacement
    // [100,200). B's wider [100,300) replacement is still unavailable.
    assert_point(&history, 125, &early, &reader, c.id());
    assert_point(&history, 250, &early, &reader, a.id());
    assert_eq!(timeline(&select(&history, interval(200, 300), &early, &reader)),
        vec![(200, 300, a.id(), final_review())]);
    assert_eq!(visible(history.project_at(&world(), time(175), &early, &reader.context()).unwrap())
        .unwrap_err().refusal_code(), Some(222));
    assert_eq!(visible(history.project_interval(&world(), interval(100, 300), &early, &reader.context()).unwrap())
        .unwrap_err().refusal_code(), Some(222));
    let later = known(3, 100);
    assert_eq!(visible(history.project_at(&world(), time(250), &later, &reader.context()).unwrap())
        .unwrap_err().refusal_code(), Some(222));
    assert_eq!(visible(history.project_interval(&world(), interval(200, 300), &later, &reader.context()).unwrap())
        .unwrap_err().refusal_code(), Some(222));
}

#[test]
fn an_expanded_correction_replaces_the_older_ancestor_in_its_added_period() {
    let a = root(10, final_review(), interval(100, 300));
    let b = next(&a, 20, remanded(), interval(200, 300), LegalChange::StatusTransition);
    let c = next(&b, 30, remanded(), interval(150, 300), LegalChange::Correction);
    let history = LegalHistory::from_admitted(vec![version(a.clone(), 1, 11),
        version(b.clone(), 2, 21), version(c.clone(), 3, 31)]).unwrap();
    let reader = disclosure(&world(), false);
    assert_eq!(timeline(&select(&history, interval(100, 300), &known(2, 100), &reader)), vec![
        (100, 200, a.id(), final_review()), (200, 300, b.id(), remanded()),
    ]);
    let cut = known(3, 100);
    assert_eq!(timeline(&select(&history, interval(100, 300), &cut, &reader)), vec![
        (100, 150, a.id(), final_review()), (150, 300, c.id(), remanded()),
    ]);
    assert_point(&history, 149, &cut, &reader, a.id());
    assert_point(&history, 150, &cut, &reader, c.id());
    assert_point(&history, 175, &cut, &reader, c.id());
    // The old B boundary at 200 must not create two identical C segments.
    assert_eq!(select(&history, interval(150, 300), &cut, &reader).segments().len(), 1);
}

#[test]
fn a_narrowed_correction_leaves_a_gap_instead_of_resurrecting_its_ancestor() {
    let a = root(10, final_review(), interval(100, 300));
    let b = next(&a, 20, final_review(), interval(150, 200), LegalChange::Correction);
    let history = LegalHistory::from_admitted(vec![version(a.clone(), 1, 11), version(b.clone(), 2, 21)]).unwrap();
    let reader = disclosure(&world(), false);
    assert_eq!(timeline(&select(&history, interval(100, 300), &known(1, 100), &reader)),
        vec![(100, 300, a.id(), final_review())]);
    let cut = known(2, 100);
    assert_eq!(timeline(&select(&history, interval(150, 200), &cut, &reader)),
        vec![(150, 200, b.id(), final_review())]);
    for span in [interval(100, 300), interval(125, 175), interval(175, 250)] {
        let result = visible(history.project_interval(&world(), span, &cut, &reader.context()).unwrap());
        assert_eq!(result.unwrap_err().refusal_code(), Some(222));
    }
    for point in [125, 200, 250] {
        assert_eq!(visible(history.project_at(&world(), time(point), &cut, &reader.context()).unwrap())
            .unwrap_err().refusal_code(), Some(222));
    }
}

#[test]
fn incomplete_coverage_never_returns_a_successful_prefix() {
    let a = root(10, final_review(), interval(100, 150));
    let history = LegalHistory::from_admitted(vec![version(a.clone(), 1, 11)]).unwrap();
    let reader = disclosure(&world(), false);
    let cut = known(1, 100);
    assert_eq!(timeline(&select(&history, interval(100, 150), &cut, &reader)),
        vec![(100, 150, a.id(), final_review())]);
    for span in [interval(99, 150), interval(100, 151), interval(99, 151)] {
        assert_eq!(visible(history.project_interval(&world(), span, &cut, &reader.context()).unwrap())
            .unwrap_err().refusal_code(), Some(222));
    }
    assert_eq!(history.project_interval(&world(), interval(150, 200), &cut, &reader.context()).unwrap(),
        Projected::NotFound);
}

#[test]
fn actual_sibling_forks_remain_conflicts_even_when_one_has_a_later_sequence() {
    let a = root(10, LegalStatus::Filed, interval(100, 300));
    let b = next(&a, 20, LegalStatus::EffectiveSubjectToRefund, interval(150, 300), LegalChange::StatusTransition);
    let c = next(&a, 30, LegalStatus::Final { judicial_review_pending: false },
        interval(200, 300), LegalChange::StatusTransition);
    let history = LegalHistory::from_admitted(vec![version(a.clone(), 1, 11),
        version(b.clone(), 2, 21), version(c, 3, 31)]).unwrap();
    let reader = disclosure(&world(), false);
    let cut = known(3, 100);
    assert_eq!(timeline(&select(&history, interval(100, 200), &cut, &reader)), vec![
        (100, 150, a.id(), LegalStatus::Filed), (150, 200, b.id(), LegalStatus::EffectiveSubjectToRefund),
    ]);
    assert_eq!(visible(history.project_at(&world(), time(250), &cut, &reader.context()).unwrap())
        .unwrap_err().refusal_code(), Some(222));
    assert_eq!(visible(history.project_interval(&world(), interval(100, 300), &cut, &reader.context()).unwrap())
        .unwrap_err().refusal_code(), Some(222));
}

#[test]
fn future_unknown_and_crossing_availability_do_not_change_an_eligible_interval() {
    let a = root(10, final_review(), interval(100, 300));
    let mut private = spec(20, remanded(), interval(150, 300));
    private.confidentiality = Label::new([Restriction::Internal]).unwrap();
    let b = LegalFact::supersede(&a, private, LegalChange::StatusTransition,
        BTreeSet::new(), &Label::public()).unwrap();
    let before = LegalHistory::from_admitted(vec![version(a.clone(), 1, 11)]).unwrap();
    let reader = disclosure(&world(), false);
    for (cut, availability) in [
        (known(1, 100), AvailabilityTime::at(time(21))),
        (known(2, 40), AvailabilityTime::at(time(90))),
        (known(2, 40), AvailabilityTime::Unknown),
        (known(2, 40), AvailabilityTime::Supported(SupportedTime::new(time(39), time(41)).unwrap())),
        (known(2, 19), AvailabilityTime::at(time(18))),
    ] {
        let mut later = version(b.clone(), 2, 21);
        later.available_to_decider = availability;
        let after = LegalHistory::from_admitted(vec![version(a.clone(), 1, 11), later]).unwrap();
        let expected = select(&before, interval(100, 300), &cut, &reader);
        let actual = select(&after, interval(100, 300), &cut, &reader);
        assert_eq!(actual, expected);
        assert_eq!(actual.fingerprint(), expected.fingerprint());
        assert_point(&after, 175, &cut, &reader, a.id());
    }
}

#[test]
fn consumed_ancestor_and_selected_witness_invalidations_are_cut_sensitive() {
    let a = root(10, final_review(), interval(100, 200));
    let b = next(&a, 20, final_review(), interval(200, 300), LegalChange::Correction);
    let reader = disclosure(&world(), false);
    for invalidate_ancestor in [false, true] {
        let mut av = version(a.clone(), 1, 11);
        let mut bv = version(b.clone(), 2, 21);
        if invalidate_ancestor { av.witness.invalidated_at_sequence = Some(3); }
        else { bv.witness.invalidated_at_sequence = Some(3); }
        let history = LegalHistory::from_admitted(vec![av, bv]).unwrap();
        assert_eq!(timeline(&select(&history, interval(200, 300), &known(2, 100), &reader)),
            vec![(200, 300, b.id(), final_review())]);
        let cut = known(3, 100);
        assert_eq!(visible(history.project_at(&world(), time(250), &cut, &reader.context()).unwrap())
            .unwrap_err().refusal_code(), Some(561));
        assert_eq!(visible(history.project_interval(&world(), interval(200, 300), &cut, &reader.context()).unwrap())
            .unwrap_err().refusal_code(), Some(561));
    }
}

#[test]
fn an_unavailable_intermediates_external_invalidation_cannot_rewrite_the_query() {
    let a = root(10, LegalStatus::Filed, interval(100, 300));
    let b = next(&a, 20, LegalStatus::Suspended, interval(100, 300), LegalChange::StatusTransition);
    let c = next(&b, 30, LegalStatus::EffectiveSubjectToRefund, interval(100, 300), LegalChange::StatusTransition);
    let reader = disclosure(&world(), false);
    let cut = known(4, 40);
    for unavailable in [AvailabilityTime::Unknown, AvailabilityTime::at(time(90))] {
        let mut bv = version(b.clone(), 2, 21);
        bv.available_to_decider = unavailable;
        let before = LegalHistory::from_admitted(vec![
            version(a.clone(), 1, 11), bv.clone(), version(c.clone(), 3, 31),
        ]).unwrap();
        bv.witness.invalidated_at_sequence = Some(4);
        let after = LegalHistory::from_admitted(vec![
            version(a.clone(), 1, 11), bv, version(c.clone(), 3, 31),
        ]).unwrap();
        // C binds B's immutable ID/order, not B's independently admitted
        // status witness. Its unavailable metadata cannot alter this answer.
        let expected = select(&before, interval(100, 300), &cut, &reader);
        assert_eq!(timeline(&expected), vec![(100, 300, c.id(), LegalStatus::EffectiveSubjectToRefund)]);
        assert_eq!(select(&after, interval(100, 300), &cut, &reader), expected);
        assert_point(&after, 175, &cut, &reader, c.id());
    }
    let mut now_available = version(b, 2, 90);
    now_available.witness.invalidated_at_sequence = Some(4);
    let history = LegalHistory::from_admitted(vec![version(a, 1, 11),
        now_available, version(c, 3, 31)]).unwrap();
    let later = known(4, 100);
    assert_eq!(visible(history.project_at(&world(), time(175), &later, &reader.context()).unwrap())
        .unwrap_err().refusal_code(), Some(561));
    assert_eq!(visible(history.project_interval(&world(), interval(100, 300), &later, &reader.context()).unwrap())
        .unwrap_err().refusal_code(), Some(561));
}

#[test]
fn hidden_segments_suppress_the_entire_answer_and_its_diagnostics() {
    let a = root(10, final_review(), interval(100, 300));
    let mut private = spec(20, remanded(), interval(200, 300));
    private.confidentiality = Label::new([Restriction::Internal]).unwrap();
    let b = LegalFact::supersede(&a, private, LegalChange::StatusTransition,
        BTreeSet::new(), &Label::public()).unwrap();
    let mut bv = version(b, 2, 21);
    bv.witness.invalidated_at_sequence = Some(3);
    let history = LegalHistory::from_admitted(vec![version(a.clone(), 1, 11), bv]).unwrap();
    let reader = disclosure(&world(), false);
    let absent = history.project_interval(&world(), interval(400, 500), &known(3, 100), &reader.context()).unwrap();
    for span in [interval(100, 300), interval(99, 300)] {
        // Even a visible gap before the hidden segment must not escape the
        // whole-query guard as an early coverage diagnostic.
        let hidden = history.project_interval(&world(), span, &known(3, 100), &reader.context()).unwrap();
        assert_eq!(hidden, Projected::NotFound);
        assert_eq!(hidden, absent);
        assert_eq!(hidden.suppressed_json(), absent.suppressed_json());
    }
    assert_eq!(timeline(&select(&history, interval(100, 200), &known(3, 100), &reader)),
        vec![(100, 200, a.id(), final_review())]);
    let authorized = disclosure(&world(), true);
    assert_eq!(visible(history.project_interval(&world(), interval(100, 300), &known(3, 100), &authorized.context()).unwrap())
        .unwrap_err().refusal_code(), Some(561));
}

#[test]
fn hidden_or_invalidated_replacement_evidence_guards_a_tombstone_only_interval() {
    let a = root(10, final_review(), interval(100, 300));
    let mut private = spec(20, final_review(), interval(100, 150));
    private.confidentiality = Label::new([Restriction::Internal]).unwrap();
    let b = LegalFact::supersede(&a, private, LegalChange::Correction,
        BTreeSet::new(), &Label::public()).unwrap();
    let mut bv = version(b, 2, 21);
    bv.witness.invalidated_at_sequence = Some(3);
    let history = LegalHistory::from_admitted(vec![version(a, 1, 11), bv]).unwrap();
    let cut = known(3, 100);
    let outsider = disclosure(&world(), false);
    assert_eq!(history.project_interval(&world(), interval(150, 200), &cut, &outsider.context()).unwrap(),
        Projected::NotFound);
    let authorized = disclosure(&world(), true);
    assert_eq!(visible(history.project_interval(&world(), interval(150, 200), &cut, &authorized.context()).unwrap())
        .unwrap_err().refusal_code(), Some(561));
}

#[test]
fn every_segment_requires_current_source_rights_and_public_naming_stays_closed() {
    let a = root(10, final_review(), interval(100, 300));
    let licensed = SourceRights { source: digest("licensed status source"), terms: digest("source terms") };
    let mut restricted = spec(20, remanded(), interval(200, 300));
    restricted.rights = RightsManifest::new([licensed]).unwrap();
    let b = LegalFact::supersede(&a, restricted, LegalChange::StatusTransition,
        BTreeSet::new(), &Label::public()).unwrap();
    let history = LegalHistory::from_admitted(vec![version(a.clone(), 1, 11), version(b.clone(), 2, 21)]).unwrap();
    let mut reader = disclosure(&world(), false);
    let cut = known(2, 100);
    assert_eq!(select(&history, interval(100, 200), &cut, &reader).segments()[0].view().id(), a.id());
    assert!(matches!(history.project_interval(&world(), interval(100, 300), &cut, &reader.context()),
        Err(ClaimError::Refused(Refusal { code: RefusalCode::GrantConditionsExceeded, .. }))));
    reader.usage.sources.insert(licensed, SourceUse::default());
    reader.policy = DisclosurePolicy::new(2, vec![(world(), Label::public())], vec![], vec![RightsGrant {
        id: scope("status-grant"), source: licensed, world: world(),
        recipients: BTreeSet::from([reader.viewer.recipient().clone()]),
        purposes: BTreeSet::from([reader.viewer.purpose().clone()]),
        venues: BTreeSet::from([reader.usage.venue.clone()]),
        forms: BTreeSet::from([DisclosureForm::TypedValue]), fields: BTreeSet::new(),
        byte_objects: BTreeSet::new(), reconstruction_inputs: BTreeSet::new(),
        required_conditions: BTreeSet::new(), validity: interval(0, 2000),
    }]).unwrap();
    assert_eq!(timeline(&select(&history, interval(100, 300), &cut, &reader)), vec![
        (100, 200, a.id(), final_review()), (200, 300, b.id(), remanded()),
    ]);
    reader.policy = DisclosurePolicy::new(3, vec![(world(), Label::public())], vec![], vec![]).unwrap();
    assert!(matches!(history.project_interval(&world(), interval(100, 300), &cut, &reader.context()),
        Err(ClaimError::Refused(Refusal { code: RefusalCode::GrantConditionsExceeded, .. }))));

    let public_history = LegalHistory::from_admitted(vec![version(a, 1, 11)]).unwrap();
    let mut public = disclosure(&world(), false);
    public.usage.venue = DisclosureVenue::Public(scope("public-interval"));
    assert_eq!(visible(public_history.project_interval(&world(), interval(100, 300), &cut, &public.context()).unwrap())
        .unwrap_err().refusal_code(), Some(346));
}

#[test]
fn fingerprints_bind_the_requested_cut_interval_and_consumed_witnesses_only() {
    let a = root(10, final_review(), interval(100, 300));
    let b = next(&a, 20, remanded(), interval(200, 300), LegalChange::StatusTransition);
    let rows = vec![version(a.clone(), 1, 11), version(b.clone(), 2, 21)];
    let forward = LegalHistory::from_admitted(rows.clone()).unwrap();
    let backward = LegalHistory::from_admitted(rows.into_iter().rev().collect()).unwrap();
    let reader = disclosure(&world(), false);
    let cut = known(2, 100);
    let expected = select(&forward, interval(100, 300), &cut, &reader);
    assert_eq!(select(&backward, interval(100, 300), &cut, &reader), expected);
    assert_ne!(select(&forward, interval(100, 299), &cut, &reader).fingerprint(), expected.fingerprint());
    assert_ne!(select(&forward, interval(100, 300), &known(2, 101), &reader).fingerprint(), expected.fingerprint());

    let mut changed = version(b.clone(), 2, 21);
    changed.witness.digest = digest("different admitted status witness");
    let replacement = LegalHistory::from_admitted(vec![version(a.clone(), 1, 11), changed]).unwrap();
    assert_ne!(select(&replacement, interval(100, 300), &cut, &reader).fingerprint(), expected.fingerprint());

    let mut future_invalidation = version(b, 2, 21);
    future_invalidation.witness.invalidated_at_sequence = Some(3);
    let later = LegalHistory::from_admitted(vec![version(a, 1, 11), future_invalidation]).unwrap();
    assert_eq!(select(&later, interval(100, 300), &cut, &reader), expected);
}
