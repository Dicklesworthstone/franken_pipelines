//! Actual catalogue, admission and governor composition over synthetic .invalid
//! source policy. These tests provide no permission to collect a real source.
mod source_common;

use fpline_claim::{
    ClaimError, EntitlementAccess, EntitlementGrant, Label, Projected, Restriction,
};
use fpline_core::Digest;
use fpline_harvest::{
    AcquisitionAction, CeaseNotice, ConditionalGet, EndpointTarget, HarvestCadence, HarvestError,
    HarvestPlan, HarvestPlanSpec, PlannedDispatch, PolicyDocuments, SourceOperation, SourceRequest,
    governor::{Governor, GovernorConfig, GovernorError, HostClass, HostConfig, TransportOutcome},
};
use fpline_time::TimeInterval;
use source_common::{Fixture, LICENCE, ROBOTS, TERMS, at, digest, id, refusal, registry, visible};

fn config() -> GovernorConfig {
    GovernorConfig::new(
        vec![HostConfig {
            host: "example.invalid".into(),
            class: HostClass::FederalBulk,
            initial_backoff_seconds: 2,
            maximum_backoff_seconds: 16,
        }],
        digest("synthetic harvest-plan governor seed"),
    )
    .unwrap()
}

fn fixture() -> Fixture {
    let mut fixture = Fixture::one();
    for permission in &mut fixture.spec.permissions {
        if permission.operation == SourceOperation::Acquire {
            for year in ["2027", "2028"] {
                permission.endpoints.insert(format!(
                    "https://example.invalid/fixture.one/data/{year}.csv"
                ));
            }
        }
    }
    fixture
}

fn request(fixture: &Fixture, action: AcquisitionAction, year: &str) -> SourceRequest {
    let mut spec = fixture.request_spec.clone();
    spec.action = Some(action);
    spec.parameters.insert("year".into(), year.into());
    SourceRequest::new(spec).unwrap()
}

fn spec(fixture: &Fixture) -> HarvestPlanSpec {
    HarvestPlanSpec {
        dataset: id("daily"),
        action: AcquisitionAction::Fetch,
        window: TimeInterval::new(at(0), at(100)).unwrap(),
        cadence: HarvestCadence::EverySeconds(30),
        coordinate: "2026-11-30".into(),
        generation: 1,
        client: "fpline-source".into(),
        governor_config: config().fingerprint(),
        conditional_get: ConditionalGet::IfAvailable,
        requests: vec![
            request(fixture, AcquisitionAction::Fetch, "2026"),
            request(fixture, AcquisitionAction::Retry, "2026"),
            request(fixture, AcquisitionAction::Redirect, "2027"),
        ],
    }
}

fn prepared(fixture: &Fixture) -> HarvestPlan {
    visible(HarvestPlan::prepare(
        spec(fixture),
        &fixture.catalog,
        &fixture.policy(),
        &fixture.context(),
    ))
}

fn dispatch(
    fixture: &Fixture,
    plan: &HarvestPlan,
    governor: &mut Governor,
    request: &SourceRequest,
    slot: u64,
    attempt: u32,
) -> Result<Projected<Result<PlannedDispatch, HarvestError>>, ClaimError> {
    plan.dispatch(
        request,
        slot,
        attempt,
        None,
        governor,
        &fixture.catalog,
        &fixture.policy(),
        &fixture.context(),
    )
}

fn error<T: std::fmt::Debug>(
    value: Result<Projected<Result<T, HarvestError>>, ClaimError>,
) -> HarvestError {
    match value {
        Ok(Projected::Visible(Err(error))) => error,
        other => panic!("expected visible typed refusal: {other:?}"),
    }
}

fn assert_invalid<T: std::fmt::Debug>(
    value: Result<Projected<Result<T, HarvestError>>, ClaimError>,
) {
    assert!(matches!(
        error(value),
        HarvestError::Invalid {
            field: "harvest_plan",
            ..
        }
    ));
}

#[test]
fn admitted_plan_has_exact_schedule_source_client_and_request_metadata() {
    let fixture = fixture();
    let plan = prepared(&fixture);
    assert_eq!(
        plan.idempotency_key(),
        "fpline1:shp.fixture:harvest:fixture.one:daily:2026-11-30:g1"
    );
    assert_eq!(plan.slot_count(), 4);
    for (slot, seconds) in [(0, 0), (1, 30), (2, 60), (3, 90)] {
        assert_eq!(plan.scheduled_at(slot).unwrap(), at(seconds));
    }
    assert!(plan.scheduled_at(4).is_err());
    let mut governor = Governor::new(config(), at(0));
    let initial = request(&fixture, AcquisitionAction::Fetch, "2026");
    let sent = visible(dispatch(&fixture, &plan, &mut governor, &initial, 0, 0));
    assert_eq!(sent.plan_fingerprint(), plan.fingerprint());
    assert_eq!(sent.idempotency_key(), plan.idempotency_key());
    assert_eq!(sent.world(), fixture.viewer.world());
    assert_eq!(sent.source_key(), "fixture.one");
    assert_eq!(sent.dataset(), &id("daily"));
    assert_eq!(sent.client(), "fpline-source");
    assert_eq!(sent.source_format(), "csv");
    assert_eq!(sent.conditional_get(), ConditionalGet::IfAvailable);
    assert_eq!(sent.endpoint(), fixture.endpoint());
    assert_eq!(sent.request_fingerprint(), initial.fingerprint());
    assert_eq!((sent.slot(), sent.attempt()), (0, 0));
    assert_eq!(sent.scheduled_at(), at(0));
    assert_eq!(sent.dispatched_at(), at(0));
    assert_eq!(sent.action(), AcquisitionAction::Fetch);
    assert_eq!(
        sent.governed().reservation().request_id(),
        plan.request_id(0, 0).unwrap()
    );
    let admitted =
        visible(sent.revalidate(&fixture.catalog, &fixture.policy(), &fixture.context()));
    assert_eq!(admitted.data.request, initial.fingerprint());
    assert_eq!(
        admitted.fingerprint,
        sent.governed().reservation().binding()
    );
}

#[test]
fn reprepare_clock_and_allowlist_permutation_cannot_change_request_ids() {
    let mut fixture = fixture();
    let plan = prepared(&fixture);
    fixture.set_time(12);
    let mut reordered = spec(&fixture);
    reordered.requests.reverse();
    let again = visible(HarvestPlan::prepare(
        reordered,
        &fixture.catalog,
        &fixture.policy(),
        &fixture.context(),
    ));
    assert_eq!(plan.fingerprint(), again.fingerprint());
    assert_eq!(
        plan.request_id(1, 4).unwrap(),
        again.request_id(1, 4).unwrap()
    );
    assert_eq!(plan.idempotency_key(), again.idempotency_key());
    let mut changed = spec(&fixture);
    changed.conditional_get = ConditionalGet::Disabled;
    let changed = visible(HarvestPlan::prepare(
        changed,
        &fixture.catalog,
        &fixture.policy(),
        &fixture.context(),
    ));
    assert_ne!(plan.fingerprint(), changed.fingerprint());
    assert_eq!(
        plan.request_id(0, 0).unwrap(),
        changed.request_id(0, 0).unwrap()
    );
}

#[test]
fn replay_and_alternate_target_for_same_ordinal_never_spend_twice() {
    let fixture = fixture();
    let plan = prepared(&fixture);
    let mut governor = Governor::new(config(), at(0));
    let initial = request(&fixture, AcquisitionAction::Fetch, "2026");
    let retry = request(&fixture, AcquisitionAction::Retry, "2026");
    let redirect = request(&fixture, AcquisitionAction::Redirect, "2027");
    let sent = visible(dispatch(&fixture, &plan, &mut governor, &initial, 0, 0));
    governor
        .complete(
            sent.governed().reservation(),
            TransportOutcome::Http(302),
            None,
            at(0),
        )
        .unwrap();
    let retried = visible(dispatch(&fixture, &plan, &mut governor, &retry, 0, 1));
    let before = governor.checkpoint().unwrap();
    assert_eq!(
        error(dispatch(&fixture, &plan, &mut governor, &redirect, 0, 1)),
        HarvestError::Governor(GovernorError::AlreadyReserved)
    );
    assert_eq!(governor.checkpoint().unwrap(), before);
    governor
        .complete(
            retried.governed().reservation(),
            TransportOutcome::Http(200),
            None,
            at(0),
        )
        .unwrap();
    let before = governor.checkpoint().unwrap();
    assert_eq!(
        error(dispatch(&fixture, &plan, &mut governor, &redirect, 0, 1)),
        HarvestError::Governor(GovernorError::AlreadyReserved)
    );
    assert_eq!(
        error(dispatch(&fixture, &plan, &mut governor, &initial, 0, 0)),
        HarvestError::Governor(GovernorError::AlreadyReserved)
    );
    assert_eq!(governor.checkpoint().unwrap(), before);
}

#[test]
fn retry_chain_requires_a_completed_predecessor_in_the_same_slot() {
    let fixture = fixture();
    let plan = prepared(&fixture);
    let mut governor = Governor::new(config(), at(0));
    let initial = request(&fixture, AcquisitionAction::Fetch, "2026");
    let retry = request(&fixture, AcquisitionAction::Retry, "2026");
    let empty = governor.checkpoint().unwrap();
    assert_invalid(dispatch(&fixture, &plan, &mut governor, &retry, 0, 0));
    assert_invalid(dispatch(&fixture, &plan, &mut governor, &retry, 0, 1));
    assert_eq!(governor.checkpoint().unwrap(), empty);
    let sent = visible(dispatch(&fixture, &plan, &mut governor, &initial, 0, 0));
    let pending = governor.checkpoint().unwrap();
    assert_invalid(dispatch(&fixture, &plan, &mut governor, &retry, 0, 1));
    assert_invalid(dispatch(&fixture, &plan, &mut governor, &retry, 0, 2));
    assert_invalid(dispatch(&fixture, &plan, &mut governor, &initial, 0, 1));
    assert_eq!(governor.checkpoint().unwrap(), pending);
    governor
        .complete(
            sent.governed().reservation(),
            TransportOutcome::Http(200),
            None,
            at(0),
        )
        .unwrap();
    let before = governor.checkpoint().unwrap();
    assert_invalid(dispatch(&fixture, &plan, &mut governor, &retry, 0, 2));
    assert_eq!(governor.checkpoint().unwrap(), before);
}

#[test]
fn offplan_target_refuses_even_when_independently_permitted_by_source_policy() {
    let fixture = fixture();
    let plan = prepared(&fixture);
    let offplan = request(&fixture, AcquisitionAction::Redirect, "2028");
    visible(
        fixture
            .catalog
            .admit(&offplan, &fixture.policy(), &fixture.context()),
    );
    let mut governor = Governor::new(config(), at(0));
    let before = governor.checkpoint().unwrap();
    assert_invalid(dispatch(&fixture, &plan, &mut governor, &offplan, 0, 1));
    assert_eq!(governor.checkpoint().unwrap(), before);
}

#[test]
fn every_allowed_alternative_needs_real_admission_before_plan_is_prepared() {
    let fixture = Fixture::one();
    assert_eq!(
        refusal(HarvestPlan::prepare(
            spec(&fixture),
            &fixture.catalog,
            &fixture.policy(),
            &fixture.context()
        )),
        344
    );
    let archive = Fixture::many(&["ebb.archive"]);
    let mut specification = spec(&archive);
    specification.requests.truncate(1);
    assert_eq!(
        refusal(HarvestPlan::prepare(
            specification,
            &archive.catalog,
            &archive.policy(),
            &archive.context()
        )),
        340
    );
}

#[test]
fn one_feed_slot_and_host_budget_remain_shared_across_plan_generations() {
    let mut fixture = fixture();
    let plan = prepared(&fixture);
    let mut next_spec = spec(&fixture);
    next_spec.generation = 2;
    let next = visible(HarvestPlan::prepare(
        next_spec,
        &fixture.catalog,
        &fixture.policy(),
        &fixture.context(),
    ));
    let initial = request(&fixture, AcquisitionAction::Fetch, "2026");
    let retry = request(&fixture, AcquisitionAction::Retry, "2026");
    let mut governor = Governor::new(config(), at(0));
    let a = visible(dispatch(&fixture, &plan, &mut governor, &initial, 0, 0));
    let before = governor.checkpoint().unwrap();
    assert_eq!(
        error(dispatch(&fixture, &next, &mut governor, &initial, 0, 0)),
        HarvestError::Governor(GovernorError::FeedBusy)
    );
    assert_eq!(governor.checkpoint().unwrap(), before);
    governor
        .complete(
            a.governed().reservation(),
            TransportOutcome::Http(200),
            None,
            at(0),
        )
        .unwrap();
    let b = visible(dispatch(&fixture, &next, &mut governor, &initial, 0, 0));
    governor
        .complete(
            b.governed().reservation(),
            TransportOutcome::Http(200),
            None,
            at(0),
        )
        .unwrap();
    let before = governor.checkpoint().unwrap();
    assert_eq!(
        error(dispatch(&fixture, &plan, &mut governor, &retry, 0, 1)),
        HarvestError::Governor(GovernorError::HostBudgetExceeded { retry_at: at(2) })
    );
    assert_eq!(governor.checkpoint().unwrap(), before);
    fixture.set_time(2);
    visible(dispatch(&fixture, &plan, &mut governor, &retry, 0, 1));
}

#[test]
fn due_slots_and_half_open_window_are_checked_before_budget_mutation() {
    let mut fixture = fixture();
    let plan = prepared(&fixture);
    let initial = request(&fixture, AcquisitionAction::Fetch, "2026");
    let retry = request(&fixture, AcquisitionAction::Retry, "2026");
    let mut governor = Governor::new(config(), at(0));
    let before = governor.checkpoint().unwrap();
    assert_invalid(dispatch(&fixture, &plan, &mut governor, &initial, 1, 0));
    assert_invalid(dispatch(&fixture, &plan, &mut governor, &initial, 4, 0));
    assert_eq!(governor.checkpoint().unwrap(), before);
    fixture.set_time(30);
    assert_invalid(dispatch(&fixture, &plan, &mut governor, &retry, 1, 1));
    let scheduled = visible(dispatch(&fixture, &plan, &mut governor, &initial, 1, 0));
    assert_eq!(scheduled.scheduled_at(), at(30));
    governor
        .complete(
            scheduled.governed().reservation(),
            TransportOutcome::Http(200),
            None,
            at(30),
        )
        .unwrap();
    fixture.set_time(100);
    let before = governor.checkpoint().unwrap();
    assert_invalid(dispatch(&fixture, &plan, &mut governor, &initial, 3, 0));
    assert_eq!(governor.checkpoint().unwrap(), before);
}

#[test]
fn changed_source_epoch_fences_dispatch_and_an_already_inflight_response() {
    let mut fixture = fixture();
    let plan = prepared(&fixture);
    let initial = request(&fixture, AcquisitionAction::Fetch, "2026");
    let mut governor = Governor::new(config(), at(0));
    let sent = visible(dispatch(&fixture, &plan, &mut governor, &initial, 0, 0));
    fixture.spec.epoch += 1;
    fixture.spec.states[0].cease = Some(CeaseNotice {
        since: at(0),
        record: digest("plan fence"),
    });
    let before = governor.checkpoint().unwrap();
    assert_eq!(
        refusal(dispatch(&fixture, &plan, &mut governor, &initial, 0, 0)),
        340
    );
    assert_eq!(
        refusal(sent.revalidate(&fixture.catalog, &fixture.policy(), &fixture.context())),
        340
    );
    assert_eq!(governor.checkpoint().unwrap(), before);
}

#[test]
fn unchanged_policy_is_rechecked_for_current_terms_age() {
    let mut fixture = fixture();
    let mut specification = spec(&fixture);
    specification.window = TimeInterval::new(at(0), at(365 * 86_400)).unwrap();
    specification.cadence = HarvestCadence::Once;
    let plan = visible(HarvestPlan::prepare(
        specification,
        &fixture.catalog,
        &fixture.policy(),
        &fixture.context(),
    ));
    fixture.set_time(91 * 86_400);
    let initial = request(&fixture, AcquisitionAction::Fetch, "2026");
    let mut governor = Governor::new(config(), at(0));
    let before = governor.checkpoint().unwrap();
    assert_eq!(
        refusal(dispatch(&fixture, &plan, &mut governor, &initial, 0, 0)),
        340
    );
    assert_eq!(governor.checkpoint().unwrap(), before);
}

#[test]
fn restart_retains_uncertain_request_and_cannot_reprepare_a_fresh_budget_identity() {
    let mut fixture = fixture();
    let plan = prepared(&fixture);
    let initial = request(&fixture, AcquisitionAction::Fetch, "2026");
    let mut original = Governor::new(config(), at(0));
    let sent = visible(dispatch(&fixture, &plan, &mut original, &initial, 0, 0));
    let checkpoint = original.checkpoint().unwrap();
    let mut restored = Governor::restore(config(), &checkpoint).unwrap();
    fixture.set_time(1);
    let again = prepared(&fixture);
    assert_eq!(again.fingerprint(), plan.fingerprint());
    assert_eq!(
        error(dispatch(&fixture, &again, &mut restored, &initial, 0, 0)),
        HarvestError::Governor(GovernorError::AlreadyReserved)
    );
    assert_eq!(restored.checkpoint().unwrap(), checkpoint);
    restored
        .complete(
            sent.governed().reservation(),
            TransportOutcome::Http(200),
            None,
            at(1),
        )
        .unwrap();
    let retry = request(&fixture, AcquisitionAction::Retry, "2026");
    let sent = visible(dispatch(&fixture, &again, &mut restored, &retry, 0, 1));
    assert_eq!(
        sent.governed().reservation().request_id(),
        plan.request_id(0, 1).unwrap()
    );
}

#[test]
fn malformed_or_ambiguous_plans_are_refused_as_authored_structure() {
    let fixture = fixture();
    let base = spec(&fixture);
    let mut variants = Vec::new();
    let mut changed = base.clone();
    changed.requests.clear();
    variants.push(changed);
    let mut changed = base.clone();
    changed.requests.push(changed.requests[1].clone());
    variants.push(changed);
    let mut changed = base.clone();
    changed.requests.remove(0);
    variants.push(changed);
    let mut changed = base.clone();
    changed
        .requests
        .push(request(&fixture, AcquisitionAction::Fetch, "2027"));
    variants.push(changed);
    let mut changed = base.clone();
    changed.cadence = HarvestCadence::EverySeconds(0);
    variants.push(changed);
    let mut changed = base.clone();
    changed.cadence = HarvestCadence::EverySeconds(u64::MAX);
    variants.push(changed);
    let mut changed = base.clone();
    changed.cadence = HarvestCadence::EverySeconds(1);
    changed.window = TimeInterval::new(at(0), at(65_537)).unwrap();
    variants.push(changed);
    let mut changed = base.clone();
    changed.coordinate = "date:ambiguous".into();
    variants.push(changed);
    let mut changed = base.clone();
    changed.client = "unrecorded-client".into();
    variants.push(changed);
    let mut changed = base.clone();
    changed.governor_config = Digest::from_bytes([0; 32]);
    variants.push(changed);
    let mut changed = base.clone();
    changed.action = AcquisitionAction::ManualRegister;
    variants.push(changed);
    for changed in variants {
        assert_invalid(HarvestPlan::prepare(
            changed,
            &fixture.catalog,
            &fixture.policy(),
            &fixture.context(),
        ));
    }
}

#[test]
fn cross_source_mirror_and_policy_document_requests_cannot_join_data_allowlist() {
    let mixed = Fixture::many(&["fixture.one", "fixture.two"]);
    let mut specification = spec(&mixed);
    specification.requests.truncate(1);
    let mut other = mixed.request_spec.clone();
    other.primary = mixed.sources[1].clone();
    other.inputs = vec![mixed.sources[0].clone()];
    other.action = Some(AcquisitionAction::Redirect);
    specification
        .requests
        .push(SourceRequest::new(other).unwrap());
    assert_invalid(HarvestPlan::prepare(
        specification,
        &mixed.catalog,
        &mixed.policy(),
        &mixed.context(),
    ));

    let fixture = fixture();
    let mut specification = spec(&fixture);
    let mut policy_request = fixture.request_spec.clone();
    policy_request.target = EndpointTarget::Terms;
    policy_request.parameters.clear();
    policy_request.action = Some(AcquisitionAction::Redirect);
    specification
        .requests
        .push(SourceRequest::new(policy_request).unwrap());
    assert_invalid(HarvestPlan::prepare(
        specification,
        &fixture.catalog,
        &fixture.policy(),
        &fixture.context(),
    ));
}

#[test]
fn canonical_http_source_is_insufficient_for_an_https_transport_plan() {
    let text = registry(&["fixture.one"], ROBOTS).replace(
        "https://example.invalid/fixture.one/data",
        "http://example.invalid/fixture.one/data",
    );
    let mut fixture = Fixture::from_text(text, ROBOTS);
    let mut capture = fixture.spec.states[0]
        .current
        .as_ref()
        .unwrap()
        .capture()
        .clone();
    capture.robots_url = "http://example.invalid/robots.txt".into();
    let documents = PolicyDocuments::from_received_bytes(capture, LICENCE, TERMS, ROBOTS).unwrap();
    fixture.spec.states[0].current = Some(documents.clone());
    fixture.spec.states[0].reading.as_mut().unwrap().documents = documents;
    let mut specification = spec(&fixture);
    specification.requests.truncate(1);
    // The source layer independently accepts canonical HTTP; this transport
    // plan imposes its stricter HTTPS boundary before any governor transition.
    visible(fixture.catalog.admit(
        &specification.requests[0],
        &fixture.policy(),
        &fixture.context(),
    ));
    assert_invalid(HarvestPlan::prepare(
        specification,
        &fixture.catalog,
        &fixture.policy(),
        &fixture.context(),
    ));
}

#[test]
fn hidden_current_source_suppresses_plan_diagnostics_and_debug_keeps_metadata_opaque() {
    let mut fixture = fixture();
    let plan = prepared(&fixture);
    let initial = request(&fixture, AcquisitionAction::Fetch, "2026");
    let mut governor = Governor::new(config(), at(0));
    let sent = visible(dispatch(&fixture, &plan, &mut governor, &initial, 0, 0));
    for debug in [
        format!("{plan:?}"),
        format!("{sent:?}"),
        format!("{:?}", spec(&fixture)),
    ] {
        assert!(!debug.contains("fixture.one"));
        assert!(!debug.contains("example.invalid"));
        assert!(!debug.contains("2026-11-30"));
    }
    fixture.spec.states[0].label = Label::new([Restriction::Internal]).unwrap();
    let before = governor.checkpoint().unwrap();
    let offplan = request(&fixture, AcquisitionAction::Redirect, "2028");
    assert!(matches!(
        dispatch(&fixture, &plan, &mut governor, &offplan, 0, 1).unwrap(),
        Projected::NotFound
    ));
    let mut invalid = spec(&fixture);
    invalid.cadence = HarvestCadence::EverySeconds(0);
    assert!(matches!(
        HarvestPlan::prepare(
            invalid,
            &fixture.catalog,
            &fixture.policy(),
            &fixture.context()
        )
        .unwrap(),
        Projected::NotFound
    ));
    assert_eq!(governor.checkpoint().unwrap(), before);
}

#[test]
fn changed_governor_configuration_cannot_reprice_an_admitted_plan() {
    let fixture = fixture();
    let plan = prepared(&fixture);
    let different = GovernorConfig::new(
        vec![HostConfig {
            host: "example.invalid".into(),
            class: HostClass::EiaApi,
            initial_backoff_seconds: 2,
            maximum_backoff_seconds: 16,
        }],
        digest("different seed"),
    )
    .unwrap();
    let mut governor = Governor::new(different, at(0));
    let before = governor.checkpoint().unwrap();
    let initial = request(&fixture, AcquisitionAction::Fetch, "2026");
    assert_invalid(dispatch(&fixture, &plan, &mut governor, &initial, 0, 0));
    assert_eq!(governor.checkpoint().unwrap(), before);
}

#[test]
fn expired_disclosure_rights_cannot_authorize_a_later_slot_with_unchanged_pins() {
    let mut fixture = fixture();
    let validity = TimeInterval::new(at(-1), at(10)).unwrap();
    for permission in &mut fixture.spec.permissions {
        permission.rights.validity = validity;
    }
    for right in &mut fixture.current_rights {
        right.validity = validity;
    }
    fixture.refresh_disclosure(1);
    let plan = prepared(&fixture);
    let initial = request(&fixture, AcquisitionAction::Fetch, "2026");
    let mut governor = Governor::new(config(), at(0));
    fixture.set_time(11);
    let before = governor.checkpoint().unwrap();
    assert_eq!(
        refusal(dispatch(&fixture, &plan, &mut governor, &initial, 0, 0)),
        344
    );
    assert_eq!(governor.checkpoint().unwrap(), before);
}

#[test]
fn retained_source_taint_precedes_diagnostics_after_current_label_becomes_public() {
    let mut fixture = fixture();
    let internal = Label::new([Restriction::Internal]).unwrap();
    fixture.spec.states[0].label = internal.clone();
    fixture.entitlements.push(EntitlementGrant {
        id: id("internal-reader"),
        principal: id("reader"),
        world: fixture.viewer.world().clone(),
        compartments: internal,
        purposes: std::collections::BTreeSet::from([id("analysis")]),
        access: EntitlementAccess::Content,
        validity: source_common::validity(),
    });
    fixture.refresh_disclosure(2);
    let plan = prepared(&fixture);
    fixture.spec.epoch += 1;
    fixture.spec.states[0].label = Label::public();
    fixture.entitlements.clear();
    fixture.refresh_disclosure(3);
    let initial = request(&fixture, AcquisitionAction::Fetch, "2026");
    let mut governor = Governor::new(config(), at(0));
    let before = governor.checkpoint().unwrap();
    assert!(matches!(
        dispatch(&fixture, &plan, &mut governor, &initial, 0, 0).unwrap(),
        Projected::NotFound
    ));
    let offplan = request(&fixture, AcquisitionAction::Redirect, "2028");
    assert!(matches!(
        dispatch(&fixture, &plan, &mut governor, &offplan, 999, 99).unwrap(),
        Projected::NotFound
    ));
    assert_eq!(governor.checkpoint().unwrap(), before);
}

#[test]
fn changed_plan_or_refreshed_policy_cannot_respend_one_declared_intent_ordinal() {
    let mut fixture = fixture();
    let plan = prepared(&fixture);
    let initial = request(&fixture, AcquisitionAction::Fetch, "2026");
    let mut governor = Governor::new(config(), at(0));
    let sent = visible(dispatch(&fixture, &plan, &mut governor, &initial, 0, 0));
    governor
        .complete(
            sent.governed().reservation(),
            TransportOutcome::Http(200),
            None,
            at(0),
        )
        .unwrap();
    let before = governor.checkpoint().unwrap();
    let mut changed = spec(&fixture);
    changed.conditional_get = ConditionalGet::Disabled;
    let changed = visible(HarvestPlan::prepare(
        changed,
        &fixture.catalog,
        &fixture.policy(),
        &fixture.context(),
    ));
    assert_ne!(changed.fingerprint(), plan.fingerprint());
    assert_eq!(changed.idempotency_key(), plan.idempotency_key());
    assert_eq!(
        error(dispatch(&fixture, &changed, &mut governor, &initial, 0, 0)),
        HarvestError::Governor(GovernorError::AlreadyReserved)
    );
    fixture.spec.epoch += 1;
    let refreshed = prepared(&fixture);
    assert_ne!(refreshed.fingerprint(), plan.fingerprint());
    assert_eq!(
        error(dispatch(
            &fixture,
            &refreshed,
            &mut governor,
            &initial,
            0,
            0
        )),
        HarvestError::Governor(GovernorError::AlreadyReserved)
    );
    assert_eq!(governor.checkpoint().unwrap(), before);
}
