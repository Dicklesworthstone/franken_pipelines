//! Real admitted-plan/response/governor composition over synthetic .invalid
//! policy. No HTTP client or live-source permission is substituted here.
mod source_common;

use fpline_claim::{
    ClaimError, EntitlementAccess, EntitlementGrant, Label, Projected, Restriction,
};
use fpline_harvest::{
    AcquisitionAction, CeaseNotice, ConditionalGet, HarvestCadence, HarvestError, HarvestPlan,
    HarvestPlanSpec, PlannedDispatch, SourceOperation, SourceRequest,
    governor::{Governor, GovernorConfig, GovernorError, HostClass, HostConfig},
    response::{CompletedResponse, PreparedRequest, ReceivedResponse, ResponseDisposition},
};
use fpline_time::TimeInterval;
use source_common::{Fixture, at, digest, id, refusal, visible};

const START: &str = "https://example.invalid/fixture.one/data/2026.csv";
const NEXT: &str = "https://example.invalid/fixture.one/data/2027.csv";
const OFFPLAN: &str = "https://example.invalid/fixture.one/data/2028.csv";
const CSV: &[u8] = b"day,value\r\n2026-11-30,7\r\n";

fn config() -> GovernorConfig {
    GovernorConfig::new(
        vec![HostConfig {
            host: "example.invalid".into(),
            class: HostClass::FederalBulk,
            initial_backoff_seconds: 2,
            maximum_backoff_seconds: 16,
        }],
        digest("synthetic redirect governor seed"),
    )
    .unwrap()
}

fn fixture() -> Fixture {
    let mut fixture = Fixture::one();
    for permission in &mut fixture.spec.permissions {
        if permission.operation == SourceOperation::Acquire {
            permission
                .endpoints
                .extend([NEXT.to_owned(), OFFPLAN.to_owned()]);
        }
    }
    fixture
}

fn request(fixture: &Fixture, action: AcquisitionAction, year: &str) -> SourceRequest {
    let mut request = fixture.request_spec.clone();
    request.action = Some(action);
    request.parameters.insert("year".into(), year.into());
    SourceRequest::new(request).unwrap()
}

fn specification(fixture: &Fixture) -> HarvestPlanSpec {
    HarvestPlanSpec {
        dataset: id("daily"),
        action: AcquisitionAction::Fetch,
        window: TimeInterval::new(at(0), at(120)).unwrap(),
        cadence: HarvestCadence::Once,
        coordinate: "2026-11-30".into(),
        generation: 1,
        client: "fpline-source".into(),
        governor_config: config().fingerprint(),
        conditional_get: ConditionalGet::IfAvailable,
        requests: vec![
            request(fixture, AcquisitionAction::Fetch, "2026"),
            request(fixture, AcquisitionAction::Retry, "2026"),
            request(fixture, AcquisitionAction::Retry, "2027"),
            request(fixture, AcquisitionAction::Redirect, "2026"),
            request(fixture, AcquisitionAction::Redirect, "2027"),
        ],
    }
}

fn plan(fixture: &Fixture) -> HarvestPlan {
    visible(HarvestPlan::prepare(
        specification(fixture),
        &fixture.catalog,
        &fixture.policy(),
        &fixture.context(),
    ))
}

fn first(fixture: &Fixture, plan: &HarvestPlan, governor: &mut Governor) -> PlannedDispatch {
    visible(plan.dispatch(
        &request(fixture, AcquisitionAction::Fetch, "2026"),
        0,
        0,
        None,
        governor,
        &fixture.catalog,
        &fixture.policy(),
        &fixture.context(),
    ))
}

fn complete_initial<'a>(
    fixture: &Fixture,
    plan: &HarvestPlan,
    governor: &mut Governor,
    status: u16,
    headers: &'a [(&'a str, &'a str)],
    body: &'a [u8],
) -> CompletedResponse<'a> {
    let prepared = visible(PreparedRequest::new(
        first(fixture, plan, governor),
        None,
        &fixture.catalog,
        &fixture.policy(),
        &fixture.context(),
    ));
    prepared
        .finish_response(
            governor,
            ReceivedResponse {
                endpoint: START,
                status,
                headers,
                body,
                transfer_complete: true,
                retrieved_at: fixture.viewer.at(),
            },
            &fixture.catalog,
            &fixture.policy(),
            &fixture.context(),
        )
        .unwrap()
}

fn follow(
    fixture: &Fixture,
    completed: &CompletedResponse<'_>,
    plan: &HarvestPlan,
    request: &SourceRequest,
    governor: &mut Governor,
) -> Result<Projected<Result<PlannedDispatch, HarvestError>>, ClaimError> {
    completed.follow_redirect(
        plan,
        request,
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
        other => panic!("expected visible refusal: {other:?}"),
    }
}

#[test]
fn an_observed_root_relative_redirect_follows_exact_target_and_spends_second_token() {
    let fixture = fixture();
    let plan = plan(&fixture);
    let mut governor = Governor::new(config(), at(0));
    let headers = [("Location", "/fixture.one/data/2027.csv")];
    let completed = complete_initial(&fixture, &plan, &mut governor, 302, &headers, &[]);
    assert_eq!(
        completed.disposition(),
        &ResponseDisposition::Redirect {
            location: NEXT.to_owned()
        }
    );
    assert!(governor.completed(plan.request_id(0, 0).unwrap()));
    assert_eq!(governor.host_state("example.invalid").unwrap().credits, 2);
    let redirect = request(&fixture, AcquisitionAction::Redirect, "2027");
    let followed = visible(follow(
        &fixture,
        &completed,
        &plan,
        &redirect,
        &mut governor,
    ));
    assert_eq!(followed.endpoint(), NEXT);
    assert_eq!(followed.action(), AcquisitionAction::Redirect);
    assert_eq!((followed.slot(), followed.attempt()), (0, 1));
    assert_eq!(followed.plan_fingerprint(), plan.fingerprint());
    assert_eq!(
        followed.governed().reservation().request_id(),
        plan.request_id(0, 1).unwrap()
    );
    assert!(governor.pending(plan.request_id(0, 1).unwrap()).is_some());
    assert_eq!(governor.host_state("example.invalid").unwrap().credits, 0);
    let before = governor.checkpoint().unwrap();
    assert_eq!(
        error(follow(
            &fixture,
            &completed,
            &plan,
            &redirect,
            &mut governor
        )),
        HarvestError::Governor(GovernorError::AlreadyReserved)
    );
    assert_eq!(governor.checkpoint().unwrap(), before);
}

#[test]
fn wrong_location_and_ordinary_retry_cannot_stand_in_for_an_observed_redirect() {
    let fixture = fixture();
    let plan = plan(&fixture);
    let mut governor = Governor::new(config(), at(0));
    let headers = [("Location", NEXT)];
    let completed = complete_initial(&fixture, &plan, &mut governor, 307, &headers, &[]);
    let before = governor.checkpoint().unwrap();
    for wrong in [
        request(&fixture, AcquisitionAction::Redirect, "2026"),
        request(&fixture, AcquisitionAction::Retry, "2027"),
        request(&fixture, AcquisitionAction::Fetch, "2026"),
    ] {
        assert!(matches!(
            error(follow(&fixture, &completed, &plan, &wrong, &mut governor)),
            HarvestError::Invalid {
                field: "harvest_redirect",
                ..
            }
        ));
        assert_eq!(governor.checkpoint().unwrap(), before);
    }
}

#[test]
fn a_returned_location_still_requires_membership_in_the_original_plan() {
    let fixture = fixture();
    let plan = plan(&fixture);
    let mut governor = Governor::new(config(), at(0));
    let headers = [("Location", OFFPLAN)];
    let completed = complete_initial(&fixture, &plan, &mut governor, 302, &headers, &[]);
    let offplan = request(&fixture, AcquisitionAction::Redirect, "2028");
    visible(
        fixture
            .catalog
            .admit(&offplan, &fixture.policy(), &fixture.context()),
    );
    let before = governor.checkpoint().unwrap();
    assert!(matches!(
        error(follow(&fixture, &completed, &plan, &offplan, &mut governor)),
        HarvestError::Invalid {
            field: "harvest_plan",
            ..
        }
    ));
    assert_eq!(governor.checkpoint().unwrap(), before);
}

#[test]
fn redirect_completion_cannot_be_grafted_onto_a_different_plan_generation() {
    let fixture = fixture();
    let original = plan(&fixture);
    let mut changed = specification(&fixture);
    changed.generation = 2;
    let different = visible(HarvestPlan::prepare(
        changed,
        &fixture.catalog,
        &fixture.policy(),
        &fixture.context(),
    ));
    let mut governor = Governor::new(config(), at(0));
    let headers = [("Location", NEXT)];
    let completed = complete_initial(&fixture, &original, &mut governor, 302, &headers, &[]);
    let before = governor.checkpoint().unwrap();
    let redirect = request(&fixture, AcquisitionAction::Redirect, "2027");
    assert!(matches!(
        error(follow(
            &fixture,
            &completed,
            &different,
            &redirect,
            &mut governor
        )),
        HarvestError::Invalid {
            field: "harvest_redirect",
            ..
        }
    ));
    assert_eq!(governor.checkpoint().unwrap(), before);
}

#[test]
fn candidate_error_and_invalid_redirect_completions_cannot_authorize_followup() {
    let fixture = fixture();
    let plan = plan(&fixture);
    let redirect = request(&fixture, AcquisitionAction::Redirect, "2027");
    let content = [("Content-Type", "text/csv")];
    let malformed = [("Location", "//other.invalid/data")];
    for (status, headers, body) in [
        (200, content.as_slice(), CSV),
        (404, content.as_slice(), CSV),
        (304, content.as_slice(), b"".as_slice()),
        (302, malformed.as_slice(), b"".as_slice()),
    ] {
        let mut governor = Governor::new(config(), at(0));
        let completed = complete_initial(&fixture, &plan, &mut governor, status, headers, body);
        assert!(!matches!(
            completed.disposition(),
            ResponseDisposition::Redirect { .. }
        ));
        let before = governor.checkpoint().unwrap();
        assert!(matches!(
            error(follow(
                &fixture,
                &completed,
                &plan,
                &redirect,
                &mut governor
            )),
            HarvestError::Invalid {
                field: "harvest_redirect",
                ..
            }
        ));
        assert_eq!(governor.checkpoint().unwrap(), before);
    }
}

#[test]
fn a_cross_source_redirect_cannot_change_the_logical_feed_lease() {
    let fixture = fixture();
    let plan = plan(&fixture);
    let other = Fixture::many(&["fixture.two"]);
    let foreign = request(&other, AcquisitionAction::Redirect, "2026");
    let mut governor = Governor::new(config(), at(0));
    let headers = [(
        "Location",
        "https://example.invalid/fixture.two/data/2026.csv",
    )];
    let completed = complete_initial(&fixture, &plan, &mut governor, 302, &headers, &[]);
    let before = governor.checkpoint().unwrap();
    assert!(matches!(
        error(follow(&fixture, &completed, &plan, &foreign, &mut governor)),
        HarvestError::Invalid {
            field: "harvest_redirect",
            ..
        }
    ));
    assert_eq!(governor.checkpoint().unwrap(), before);
}

#[test]
fn changed_source_epoch_refuses_redirect_without_spending_a_new_attempt() {
    let mut fixture = fixture();
    let plan = plan(&fixture);
    let mut governor = Governor::new(config(), at(0));
    let headers = [("Location", NEXT)];
    let completed = complete_initial(&fixture, &plan, &mut governor, 302, &headers, &[]);
    fixture.spec.epoch += 1;
    fixture.spec.states[0].cease = Some(CeaseNotice {
        since: at(0),
        record: digest("redirect fence"),
    });
    let before = governor.checkpoint().unwrap();
    let redirect = request(&fixture, AcquisitionAction::Redirect, "2027");
    assert_eq!(
        refusal(follow(
            &fixture,
            &completed,
            &plan,
            &redirect,
            &mut governor
        )),
        340
    );
    assert_eq!(governor.checkpoint().unwrap(), before);
}

#[test]
fn redirect_retry_after_uses_existing_host_cooldown_and_cannot_be_bypassed() {
    let mut fixture = fixture();
    let plan = plan(&fixture);
    let mut governor = Governor::new(config(), at(0));
    let headers = [("Location", NEXT), ("Retry-After", "60")];
    let completed = complete_initial(&fixture, &plan, &mut governor, 302, &headers, &[]);
    let before = governor.checkpoint().unwrap();
    let redirect = request(&fixture, AcquisitionAction::Redirect, "2027");
    assert_eq!(
        error(follow(
            &fixture,
            &completed,
            &plan,
            &redirect,
            &mut governor
        )),
        HarvestError::Governor(GovernorError::HostBudgetExceeded { retry_at: at(60) })
    );
    assert_eq!(governor.checkpoint().unwrap(), before);
    fixture.set_time(60);
    let followed = visible(follow(
        &fixture,
        &completed,
        &plan,
        &redirect,
        &mut governor,
    ));
    assert_eq!(followed.dispatched_at(), at(60));
}

#[test]
fn redirect_requires_the_original_completed_attempt_in_the_same_governor_history() {
    let fixture = fixture();
    let plan = plan(&fixture);
    let mut observed = Governor::new(config(), at(0));
    let headers = [("Location", NEXT)];
    let completed = complete_initial(&fixture, &plan, &mut observed, 302, &headers, &[]);
    let mut empty = Governor::new(config(), at(0));
    let before = empty.checkpoint().unwrap();
    let redirect = request(&fixture, AcquisitionAction::Redirect, "2027");
    assert!(matches!(
        error(follow(&fixture, &completed, &plan, &redirect, &mut empty)),
        HarvestError::Invalid {
            field: "harvest_plan",
            ..
        }
    ));
    assert_eq!(empty.checkpoint().unwrap(), before);
}

#[test]
fn redirected_dispatch_retains_stricter_cached_input_taint_after_entitlement_expires() {
    let mut fixture = fixture();
    let internal = Label::new([Restriction::Internal]).unwrap();
    fixture.spec.states[0].label = internal.clone();
    fixture.entitlements.push(EntitlementGrant {
        id: id("short-internal-reader"),
        principal: id("reader"),
        world: fixture.viewer.world().clone(),
        compartments: internal,
        purposes: std::collections::BTreeSet::from([id("analysis")]),
        access: EntitlementAccess::Content,
        validity: TimeInterval::new(at(-1), at(20)).unwrap(),
    });
    fixture.refresh_disclosure(2);
    let original = plan(&fixture);
    let mut governor = Governor::new(config(), at(0));
    let headers = [
        ("Content-Type", "text/csv"),
        ("ETag", "\"private-representation\""),
    ];
    let captured = complete_initial(&fixture, &original, &mut governor, 200, &headers, CSV);
    let previous = captured.representation().unwrap().clone();

    fixture.spec.epoch += 1;
    fixture.spec.states[0].label = Label::public();
    let mut next = specification(&fixture);
    next.generation = 2;
    let public_plan = visible(HarvestPlan::prepare(
        next,
        &fixture.catalog,
        &fixture.policy(),
        &fixture.context(),
    ));
    let prepared = visible(PreparedRequest::new(
        first(&fixture, &public_plan, &mut governor),
        Some(previous),
        &fixture.catalog,
        &fixture.policy(),
        &fixture.context(),
    ));
    let redirect_headers = [("Location", NEXT)];
    let completed = prepared
        .finish_response(
            &mut governor,
            ReceivedResponse {
                endpoint: START,
                status: 302,
                headers: &redirect_headers,
                body: &[],
                transfer_complete: true,
                retrieved_at: at(0),
            },
            &fixture.catalog,
            &fixture.policy(),
            &fixture.context(),
        )
        .unwrap();
    fixture.set_time(2);
    let redirect = request(&fixture, AcquisitionAction::Redirect, "2027");
    let followed = visible(follow(
        &fixture,
        &completed,
        &public_plan,
        &redirect,
        &mut governor,
    ));
    fixture.set_time(21);
    assert!(matches!(
        followed
            .revalidate(&fixture.catalog, &fixture.policy(), &fixture.context())
            .unwrap(),
        Projected::NotFound
    ));
    assert!(matches!(
        PreparedRequest::new(
            followed,
            None,
            &fixture.catalog,
            &fixture.policy(),
            &fixture.context()
        )
        .unwrap(),
        Projected::NotFound
    ));
}
