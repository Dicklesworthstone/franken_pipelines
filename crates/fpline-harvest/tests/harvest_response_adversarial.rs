//! Independent composition tests for admitted plans, spent request budgets and
//! validated response bytes. All source-policy fixtures are synthetic. Nothing
//! in this suite claims a network request, durable CAS write or published receipt.
#[path = "ecollection_common/mod.rs"]
mod ec;
mod source_common;

use fpline_claim::{
    EntitlementAccess, EntitlementGrant, Label, Projected, Restriction, SourceSha256,
};
use fpline_harvest::governor::{Governor, GovernorConfig, HostClass, HostConfig, TransportOutcome};
use fpline_harvest::plan::{ConditionalGet, HarvestCadence, HarvestPlan, HarvestPlanSpec};
use fpline_harvest::response::*;
use fpline_harvest::{AcquisitionAction, SourceOperation, SourceRequest};
use fpline_time::TimeInterval;
use source_common::{Fixture, ROBOTS, at, digest, id, registry, visible};

/// One invalid-content case: HTTP status, response headers, body bytes, whether the
/// transfer completed, and the rejection the validator must report.
type InvalidContentCase = (
    u16,
    &'static [(&'static str, &'static str)],
    &'static [u8],
    bool,
    ContentRejection,
);

const ENDPOINT: &str = "https://example.invalid/fixture.one/data/2026.csv";
const OTHER_YEAR: &str = "https://example.invalid/fixture.one/data/2027.csv";
const BODY: &[u8] = b"day,value\r\n1,1.2500\r\n";
const CSV_HEADERS: &[(&str, &str)] = &[
    ("Content-Type", "text/csv"),
    ("Content-Length", "21"),
    ("Content-Encoding", "identity"),
    ("ETag", "W/\"csv-v1\""),
    ("Last-Modified", "Sun, 29 Nov 2026 12:00:00 GMT"),
];

struct Scenario {
    fixture: Fixture,
    governor: Governor,
    plan: HarvestPlan,
    initial: SourceRequest,
    prepared: PreparedRequest,
}

impl Scenario {
    fn new(conditional_get: ConditionalGet) -> Self {
        Self::from_fixture(Fixture::one(), conditional_get, vec![])
    }

    fn from_fixture(
        fixture: Fixture,
        conditional_get: ConditionalGet,
        extra_requests: Vec<SourceRequest>,
    ) -> Self {
        let config = GovernorConfig::new(
            vec![HostConfig {
                host: "example.invalid".into(),
                class: HostClass::FederalBulk,
                initial_backoff_seconds: 2,
                maximum_backoff_seconds: 16,
            }],
            digest("synthetic response governor seed"),
        )
        .unwrap();
        let mut governor = Governor::new(config, at(0));
        let initial = fixture.request();
        let mut requests = vec![initial.clone()];
        requests.extend(extra_requests);
        let plan = visible(HarvestPlan::prepare(
            HarvestPlanSpec {
                dataset: id("fixture-response"),
                action: AcquisitionAction::Fetch,
                window: TimeInterval::new(at(0), at(3600)).unwrap(),
                cadence: HarvestCadence::EverySeconds(10),
                coordinate: "2026-11-30".into(),
                generation: 1,
                client: "fpline-source".into(),
                governor_config: governor.config().fingerprint(),
                conditional_get,
                requests,
            },
            &fixture.catalog,
            &fixture.policy(),
            &fixture.context(),
        ));
        let dispatch = visible(plan.dispatch(
            &initial,
            0,
            0,
            None,
            &mut governor,
            &fixture.catalog,
            &fixture.policy(),
            &fixture.context(),
        ));
        let prepared = visible(PreparedRequest::new(
            dispatch,
            None,
            &fixture.catalog,
            &fixture.policy(),
            &fixture.context(),
        ));
        Self {
            fixture,
            governor,
            plan,
            initial,
            prepared,
        }
    }

    fn next_slot(&mut self, slot: u64, previous: Option<Representation>) {
        self.fixture.set_time(slot as i64 * 10);
        let dispatch = visible(self.plan.dispatch(
            &self.initial,
            slot,
            0,
            None,
            &mut self.governor,
            &self.fixture.catalog,
            &self.fixture.policy(),
            &self.fixture.context(),
        ));
        self.prepared = visible(PreparedRequest::new(
            dispatch,
            previous,
            &self.fixture.catalog,
            &self.fixture.policy(),
            &self.fixture.context(),
        ));
    }

    fn finish<'a>(&mut self, response: ReceivedResponse<'a>) -> CompletedResponse<'a> {
        self.prepared
            .finish_response(
                &mut self.governor,
                response,
                &self.fixture.catalog,
                &self.fixture.policy(),
                &self.fixture.context(),
            )
            .unwrap()
    }
}

fn response<'a>(
    status: u16,
    headers: &'a [(&'a str, &'a str)],
    body: &'a [u8],
    seconds: i64,
) -> ReceivedResponse<'a> {
    ReceivedResponse {
        endpoint: ENDPOINT,
        status,
        headers,
        body,
        transfer_complete: true,
        retrieved_at: at(seconds),
    }
}

#[test]
fn accepted_bytes_keep_exact_hash_representation_and_request_provenance() {
    let mut case = Scenario::new(ConditionalGet::IfAvailable);
    assert_eq!(case.prepared.headers().user_agent(), "fpline-source");
    assert_eq!(case.prepared.headers().accept_encoding(), "identity");
    assert_eq!(case.prepared.method(), "GET");
    assert!(case.prepared.body().is_empty());
    assert_eq!(case.prepared.headers().if_none_match(), None);
    assert_eq!(case.prepared.headers().if_modified_since(), None);
    let request_id = case.plan.request_id(0, 0).unwrap();
    let before = case.governor.checkpoint().unwrap();
    let completed = case.finish(response(200, CSV_HEADERS, BODY, 0));
    assert_eq!(completed.disposition(), &ResponseDisposition::Candidate);
    let candidate = completed
        .candidate()
        .expect("complete allowed response has a pre-CAS candidate");
    let view = visible(candidate.project(
        &case.fixture.catalog,
        &case.fixture.policy(),
        &case.fixture.context(),
    ));
    assert_eq!(view.bytes(), BODY);
    let metadata = view.metadata();
    // Independent Python hashlib known answer for these exact 21 CRLF bytes.
    let expected =
        SourceSha256::parse_hex("f342c66667af405302ffa10f1b1d5504f997c02bd6f40fc1f8b51ce899a4033f")
            .unwrap();
    assert_eq!(metadata.source_sha256, expected);
    assert_eq!(metadata.request_method, "GET");
    assert_eq!(
        metadata.request_body_sha256.to_hex(),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    assert_ne!(metadata.source_sha256, SourceSha256::parse_hex(
        "72dd2f8b83b52307b1b5d83c69c0a87880969f3db15740e7e1991193827d7e34",
    ).unwrap(), "normalizing line endings changes the source object");
    assert_eq!(metadata.size, 21);
    assert_eq!(metadata.media_type, "text/csv");
    assert_eq!(metadata.endpoint, ENDPOINT);
    assert_eq!(metadata.status, 200);
    assert_eq!(metadata.retrieved_at, at(0));
    assert_eq!(metadata.request_id, request_id);
    assert_eq!(metadata.plan, case.plan.fingerprint());
    assert_eq!(metadata.etag.as_deref(), Some("W/\"csv-v1\""));
    assert_eq!(
        metadata.last_modified.as_deref(),
        Some("Sun, 29 Nov 2026 12:00:00 GMT")
    );
    assert_eq!(completed.observation().request_id(), request_id);
    assert_eq!(completed.observation().status(), Some(200));
    assert_eq!(completed.observation().received_bytes(), 21);
    assert_eq!(completed.observation().retrieved_at(), at(0));
    assert_eq!(completed.completion().request_id, request_id);
    assert!(case.governor.completed(request_id));
    assert!(case.governor.pending(request_id).is_none());
    assert_ne!(case.governor.checkpoint().unwrap(), before);
    assert_ne!(
        completed.observation().governor_before(),
        completed.observation().governor_after()
    );
}

#[test]
fn invalid_content_is_accounted_once_without_a_candidate_or_validator_poisoning() {
    let cases: &[InvalidContentCase] = &[
        (
            200,
            CSV_HEADERS,
            BODY,
            false,
            ContentRejection::IncompleteTransfer,
        ),
        (
            200,
            &[("Content-Type", "text/csv")],
            b"",
            true,
            ContentRejection::EmptyBody,
        ),
        (
            200,
            &[("Content-Type", "text/csv"), ("Content-Length", "99")],
            BODY,
            true,
            ContentRejection::LengthMismatch,
        ),
        (
            200,
            &[("Content-Type", "text/html")],
            BODY,
            true,
            ContentRejection::MediaTypeMismatch,
        ),
        (
            200,
            &[("Content-Type", "text/csv"), ("Content-Encoding", "gzip")],
            BODY,
            true,
            ContentRejection::ContentEncoding,
        ),
        (
            206,
            CSV_HEADERS,
            BODY,
            true,
            ContentRejection::PartialContent,
        ),
        (
            500,
            CSV_HEADERS,
            BODY,
            true,
            ContentRejection::UnexpectedStatus,
        ),
        (
            200,
            &[
                ("Content-Type", "text/csv"),
                ("Content-Length", "21"),
                ("Content-Length", "99"),
            ],
            BODY,
            true,
            ContentRejection::InvalidHeaders,
        ),
        (
            200,
            &[
                ("Content-Type", "text/csv"),
                ("ETag", "\"ok\"\r\nInjected: secret"),
            ],
            BODY,
            true,
            ContentRejection::InvalidHeaders,
        ),
    ];
    for (status, headers, bytes, complete, expected) in cases {
        let mut case = Scenario::new(ConditionalGet::IfAvailable);
        let mut received = response(*status, headers, bytes, 0);
        received.transfer_complete = *complete;
        let completed = case.finish(received);
        assert_eq!(
            completed.disposition(),
            &ResponseDisposition::Rejected(*expected)
        );
        assert!(completed.candidate().is_none());
        assert!(completed.representation().is_none());
        assert_eq!(completed.observation().status(), Some(*status));
        assert_eq!(completed.observation().received_bytes(), bytes.len() as u64);
        assert!(case.governor.completed(case.plan.request_id(0, 0).unwrap()));
        assert!(
            case.governor
                .pending(case.plan.request_id(0, 0).unwrap())
                .is_none()
        );
    }
}

/// A response for another endpoint never reaches the reserved host's governor. A 200 does not clear
/// that host's failure streak, a 503 with Retry-After does not set its cooldown, and the reservation
/// stays pending until the caller settles it.
#[test]
fn a_response_cannot_be_assigned_to_a_different_reserved_endpoint() {
    #[allow(clippy::type_complexity)]
    let cases: &[(u16, &[(&str, &str)], &[u8])] =
        &[(200, CSV_HEADERS, BODY), (503, &[("Retry-After", "86400")], b"")];
    for (status, headers, body) in cases {
        let mut case = Scenario::new(ConditionalGet::IfAvailable);
        let request_id = case.plan.request_id(0, 0).unwrap();
        let before = case.governor.checkpoint().unwrap();
        let mut received = response(*status, headers, body, 0);
        received.endpoint = OTHER_YEAR;
        let result = case.prepared.finish_response(
            &mut case.governor,
            received,
            &case.fixture.catalog,
            &case.fixture.policy(),
            &case.fixture.context(),
        );
        assert!(result.is_err(), "{status}");
        assert_eq!(case.governor.checkpoint().unwrap(), before, "{status}");
        assert!(case.governor.pending(request_id).is_some(), "{status}");
        assert!(!case.governor.completed(request_id), "{status}");
        // The same response at the reserved endpoint does settle it, so the refusal above is the
        // endpoint binding and not some other check.
        let settled = case.finish(response(*status, headers, body, 0));
        assert!(case.governor.completed(request_id), "{status}");
        assert_eq!(settled.observation().status(), Some(*status));
    }
}

#[test]
fn conditional_304_preserves_the_original_representation_and_retrieval_time() {
    let fixture = Fixture::one();
    let mut retry_spec = fixture.request_spec.clone();
    retry_spec.action = Some(AcquisitionAction::Retry);
    let retry = SourceRequest::new(retry_spec).unwrap();
    let mut case =
        Scenario::from_fixture(fixture, ConditionalGet::IfAvailable, vec![retry.clone()]);
    let captured = case.finish(response(200, CSV_HEADERS, BODY, 0));
    let original = captured.representation().unwrap().clone();
    case.fixture.set_time(10);
    let dispatch = visible(case.plan.dispatch(
        &retry,
        0,
        1,
        None,
        &mut case.governor,
        &case.fixture.catalog,
        &case.fixture.policy(),
        &case.fixture.context(),
    ));
    case.prepared = visible(PreparedRequest::new(
        dispatch,
        Some(original.clone()),
        &case.fixture.catalog,
        &case.fixture.policy(),
        &case.fixture.context(),
    ));
    assert_eq!(
        case.prepared.headers().if_none_match(),
        Some("W/\"csv-v1\"")
    );
    assert_eq!(
        case.prepared.headers().if_modified_since(),
        Some("Sun, 29 Nov 2026 12:00:00 GMT")
    );
    let unchanged = case.finish(response(304, &[("ETag", "W/\"csv-v1\"")], b"", 10));
    assert_eq!(unchanged.disposition(), &ResponseDisposition::NotModified);
    assert!(unchanged.candidate().is_none());
    let retained = unchanged.representation().unwrap();
    assert_eq!(retained.source_sha256(), original.source_sha256());
    assert_eq!(retained.size(), original.size());
    assert_eq!(retained.retrieved_at(), at(0));
    assert_eq!(retained.observed_at(), at(10));
    assert_eq!(unchanged.observation().retrieved_at(), at(10));
    assert_eq!(unchanged.observation().received_bytes(), 0);
}

#[test]
fn repeated_200_bytes_are_transport_observations_without_a_new_raw_candidate() {
    let mut case = Scenario::new(ConditionalGet::IfAvailable);
    let first = case.finish(response(200, CSV_HEADERS, BODY, 0));
    let original = first.representation().unwrap().clone();
    case.next_slot(1, Some(original.clone()));
    let repeated = case.finish(response(200, CSV_HEADERS, BODY, 10));
    assert_eq!(repeated.disposition(), &ResponseDisposition::Unchanged);
    assert!(repeated.candidate().is_none());
    assert_eq!(
        repeated.representation().unwrap().source_sha256(),
        original.source_sha256()
    );
    assert_eq!(repeated.representation().unwrap().retrieved_at(), at(0));
    assert_eq!(repeated.observation().retrieved_at(), at(10));
    assert_ne!(
        first.observation().fingerprint(),
        repeated.observation().fingerprint()
    );
}

#[test]
fn unsolicited_304_cannot_manufacture_a_prior_representation() {
    let mut case = Scenario::new(ConditionalGet::IfAvailable);
    let result = case.finish(response(304, &[("ETag", "\"unsolicited\"")], b"", 0));
    assert_eq!(
        result.disposition(),
        &ResponseDisposition::Rejected(ContentRejection::UnexpectedNotModified)
    );
    assert!(result.candidate().is_none());
    assert!(result.representation().is_none());
    assert!(case.governor.completed(case.plan.request_id(0, 0).unwrap()));
}

#[test]
fn disabled_conditional_get_does_not_send_retained_validators() {
    let mut case = Scenario::new(ConditionalGet::Disabled);
    let first = case.finish(response(200, CSV_HEADERS, BODY, 0));
    case.next_slot(1, first.representation().cloned());
    assert_eq!(case.prepared.headers().if_none_match(), None);
    assert_eq!(case.prepared.headers().if_modified_since(), None);
    let response = case.finish(response(304, &[], b"", 10));
    assert_eq!(
        response.disposition(),
        &ResponseDisposition::Rejected(ContentRejection::UnexpectedNotModified)
    );
    assert!(response.candidate().is_none());
}

#[test]
fn validators_cannot_cross_endpoints_even_inside_the_same_source_plan() {
    let mut fixture = Fixture::one();
    for permission in &mut fixture.spec.permissions {
        if permission.operation == SourceOperation::Acquire {
            permission.endpoints.insert(OTHER_YEAR.into());
        }
    }
    let mut alternate_spec = fixture.request_spec.clone();
    alternate_spec
        .parameters
        .insert("year".into(), "2027".into());
    alternate_spec.action = Some(AcquisitionAction::Retry);
    let alternate = SourceRequest::new(alternate_spec).unwrap();
    let mut case = Scenario::from_fixture(
        fixture,
        ConditionalGet::IfAvailable,
        vec![alternate.clone()],
    );
    let first = case.finish(response(200, CSV_HEADERS, BODY, 0));
    let previous = first.representation().unwrap().clone();
    case.fixture.set_time(10);
    let dispatch = visible(case.plan.dispatch(
        &alternate,
        0,
        1,
        None,
        &mut case.governor,
        &case.fixture.catalog,
        &case.fixture.policy(),
        &case.fixture.context(),
    ));
    assert_eq!(dispatch.endpoint(), OTHER_YEAR);
    let before = case.governor.checkpoint().unwrap();
    let result = PreparedRequest::new(
        dispatch,
        Some(previous),
        &case.fixture.catalog,
        &case.fixture.policy(),
        &case.fixture.context(),
    );
    assert!(!matches!(result, Ok(Projected::Visible(Ok(_)))));
    assert_eq!(
        case.governor.checkpoint().unwrap(),
        before,
        "preparation never spends another token"
    );
}

#[test]
fn rejected_body_cannot_replace_a_previously_accepted_validator() {
    let mut case = Scenario::new(ConditionalGet::IfAvailable);
    let first = case.finish(response(200, CSV_HEADERS, BODY, 0));
    let previous = first.representation().unwrap().clone();
    case.next_slot(1, Some(previous.clone()));
    let rejected = case.finish(response(
        200,
        &[("Content-Type", "text/html"), ("ETag", "\"poison\"")],
        BODY,
        10,
    ));
    assert_eq!(
        rejected.disposition(),
        &ResponseDisposition::Rejected(ContentRejection::MediaTypeMismatch)
    );
    assert!(rejected.candidate().is_none());
    if let Some(retained) = rejected.representation() {
        assert_eq!(retained.source_sha256(), previous.source_sha256());
        assert_eq!(retained.etag(), previous.etag());
    }
    case.next_slot(2, rejected.representation().cloned().or(Some(previous)));
    assert_eq!(
        case.prepared.headers().if_none_match(),
        Some("W/\"csv-v1\"")
    );
}

#[test]
fn a_response_after_an_epoch_fence_is_accounted_but_has_no_candidate() {
    let mut case = Scenario::new(ConditionalGet::IfAvailable);
    case.fixture.spec.epoch += 1;
    let completed = case.finish(response(200, CSV_HEADERS, BODY, 0));
    assert_eq!(
        completed.disposition(),
        &ResponseDisposition::AdmissionRefused { code: Some(340) }
    );
    assert!(completed.candidate().is_none());
    assert!(completed.representation().is_none());
    assert_eq!(completed.observation().status(), Some(200));
    assert_eq!(completed.observation().received_bytes(), 21);
    assert!(case.governor.completed(case.plan.request_id(0, 0).unwrap()));
}

#[test]
fn retained_candidate_rechecks_current_rights_instead_of_retaining_a_byte_grant() {
    let mut case = Scenario::new(ConditionalGet::IfAvailable);
    let completed = case.finish(response(200, CSV_HEADERS, BODY, 0));
    let candidate = completed.candidate().unwrap();
    let view = visible(candidate.project(
        &case.fixture.catalog,
        &case.fixture.policy(),
        &case.fixture.context(),
    ));
    assert_eq!(view.bytes(), BODY);
    case.fixture.current_rights.clear();
    case.fixture.refresh_disclosure(2);
    let refused = candidate.project(
        &case.fixture.catalog,
        &case.fixture.policy(),
        &case.fixture.context(),
    );
    assert!(!matches!(refused, Ok(Projected::Visible(Ok(_)))));
}

#[test]
fn cached_internal_validators_do_not_follow_a_new_public_dispatch_after_entitlement_loss() {
    let mut fixture = Fixture::one();
    let internal = Label::new([Restriction::Internal]).unwrap();
    fixture.spec.states[0].label = internal.clone();
    fixture.entitlements.push(EntitlementGrant {
        id: id("internal-response-reader"),
        principal: id("reader"),
        world: fixture.viewer.world().clone(),
        compartments: internal,
        purposes: std::collections::BTreeSet::from([id("analysis")]),
        access: EntitlementAccess::Content,
        validity: source_common::validity(),
    });
    fixture.refresh_disclosure(2);
    let mut original = Scenario::from_fixture(fixture, ConditionalGet::IfAvailable, vec![]);
    let captured = original.finish(response(200, CSV_HEADERS, BODY, 0));
    let previous = captured.representation().unwrap().clone();

    let mut current = original.fixture.clone();
    current.spec.epoch += 1;
    current.spec.states[0].label = Label::public();
    current.entitlements.clear();
    current.refresh_disclosure(3);
    // Fresh acquisition of the newly public source still works. Only retained
    // material carries the original Internal restriction across this change.
    let public = Scenario::from_fixture(current, ConditionalGet::IfAvailable, vec![]);
    assert_eq!(public.prepared.headers().if_none_match(), None);
    let checkpoint = public.governor.checkpoint().unwrap();
    let result = PreparedRequest::new(
        public.prepared.dispatch().clone(),
        Some(previous),
        &public.fixture.catalog,
        &public.fixture.policy(),
        &public.fixture.context(),
    )
    .unwrap();
    assert!(matches!(result, Projected::NotFound));
    assert_eq!(public.governor.checkpoint().unwrap(), checkpoint);
    assert!(matches!(
        captured
            .candidate()
            .unwrap()
            .project(
                &public.fixture.catalog,
                &public.fixture.policy(),
                &public.fixture.context(),
            )
            .unwrap(),
        Projected::NotFound
    ));
}

#[test]
fn access_control_responses_record_342_and_never_become_raw_candidates() {
    let cases: &[&[(&str, &str)]] = &[
        &[("Content-Type", "text/html")],
        &[("Content-Type", "text/html"), ("Content-Encoding", "gzip")],
        &[("Content-Length", "7"), ("Content-Length", "700")],
    ];
    for status in [401, 403] {
        for headers in cases {
            let mut case = Scenario::new(ConditionalGet::IfAvailable);
            let completed = case.finish(response(status, headers, b"sign in", 0));
            assert_eq!(
                completed.disposition(),
                &ResponseDisposition::AdmissionRefused { code: Some(342) }
            );
            assert!(completed.candidate().is_none());
            assert!(completed.representation().is_none());
            assert_eq!(completed.observation().status(), Some(status));
            assert!(case.governor.completed(case.plan.request_id(0, 0).unwrap()));
        }
    }
}

#[test]
fn duplicate_completion_cannot_replace_the_original_outcome_or_mutate_governor_state() {
    let mut case = Scenario::new(ConditionalGet::IfAvailable);
    let first = case.finish(response(200, CSV_HEADERS, BODY, 0));
    let original_fingerprint = first.observation().fingerprint();
    let checkpoint = case.governor.checkpoint().unwrap();
    let duplicate = case.prepared.finish_response(
        &mut case.governor,
        response(503, &[("Retry-After", "864000")], b"different response", 0),
        &case.fixture.catalog,
        &case.fixture.policy(),
        &case.fixture.context(),
    );
    assert!(duplicate.is_err());
    assert_eq!(case.governor.checkpoint().unwrap(), checkpoint);
    assert_eq!(first.observation().fingerprint(), original_fingerprint);
    assert_eq!(first.disposition(), &ResponseDisposition::Candidate);
    assert_eq!(
        case.governor
            .host_state("example.invalid")
            .unwrap()
            .consecutive_failures,
        0
    );
}

#[test]
fn transport_failure_consumes_exactly_one_attempt_and_records_backoff_without_a_body() {
    let mut case = Scenario::new(ConditionalGet::IfAvailable);
    let request_id = case.plan.request_id(0, 0).unwrap();
    let pending = case.governor.checkpoint().unwrap();
    case.fixture.set_time(3);
    let future = case
        .prepared
        .finish_failure(&mut case.governor, at(4), &case.fixture.context());
    assert!(
        future.is_err(),
        "a future response cannot consume a pending attempt"
    );
    assert_eq!(case.governor.checkpoint().unwrap(), pending);
    let failed = case
        .prepared
        .finish_failure(&mut case.governor, at(2), &case.fixture.context())
        .unwrap();
    assert_eq!(
        failed.disposition(),
        &ResponseDisposition::Rejected(ContentRejection::IncompleteTransfer)
    );
    assert_eq!(failed.observation().request_id(), request_id);
    assert_eq!(failed.observation().status(), None);
    assert_eq!(failed.observation().received_bytes(), 0);
    assert_eq!(failed.observation().retrieved_at(), at(2));
    assert_eq!(failed.completion().outcome, TransportOutcome::Failure);
    assert_eq!(failed.completion().completed_at, at(3));
    assert_eq!(failed.completion().consecutive_failures, 1);
    assert!(
        failed
            .completion()
            .cooldown_until
            .is_some_and(|until| until > at(3))
    );
    assert!(failed.candidate().is_none());
    assert!(failed.representation().is_none());
    assert!(case.governor.completed(request_id));
    assert!(case.governor.pending(request_id).is_none());
    let completed = case.governor.checkpoint().unwrap();
    assert!(
        case.prepared
            .finish_failure(&mut case.governor, at(3), &case.fixture.context(),)
            .is_err()
    );
    assert_eq!(case.governor.checkpoint().unwrap(), completed);
}

#[test]
fn invalid_or_ambiguous_retry_after_preserves_the_exact_pending_budget_state() {
    let malformed: &[&[(&str, &str)]] = &[
        &[("Retry-After", "soon")],
        &[("Retry-After", "-1")],
        &[("Retry-After", "30"), ("retry-after", "0")],
        &[("Retry-After", "30\r\nInjected: 0")],
    ];
    for headers in malformed {
        let mut case = Scenario::new(ConditionalGet::IfAvailable);
        let request_id = case.plan.request_id(0, 0).unwrap();
        let before = case.governor.checkpoint().unwrap();
        let result = case.prepared.finish_response(
            &mut case.governor,
            response(503, headers, b"", 0),
            &case.fixture.catalog,
            &case.fixture.policy(),
            &case.fixture.context(),
        );
        assert!(result.is_err());
        assert_eq!(case.governor.checkpoint().unwrap(), before);
        assert!(case.governor.pending(request_id).is_some());
        assert!(!case.governor.completed(request_id));
    }
    let mut case = Scenario::new(ConditionalGet::IfAvailable);
    let result = case.finish(response(503, &[("Retry-After", "30")], b"", 0));
    assert_eq!(
        result.disposition(),
        &ResponseDisposition::Rejected(ContentRejection::UnexpectedStatus)
    );
    assert_eq!(result.completion().consecutive_failures, 1);
    assert!(
        result
            .completion()
            .cooldown_until
            .is_some_and(|until| until >= at(30))
    );
    assert!(result.candidate().is_none());
    assert!(result.representation().is_none());
}

#[test]
fn validated_source_bytes_handoff_to_the_real_rss_parser_without_rehashing_normalized_text() {
    let text = registry(&["fixture.one"], ROBOTS).replace("format = \"csv\"", "format = \"rss\"");
    let fixture = Fixture::from_text(text, ROBOTS);
    let mut case = Scenario::from_fixture(fixture, ConditionalGet::IfAvailable, vec![]);
    let bytes = ec::feed(&[ec::item("101", 1, "Accepted")]);
    let completed = case.finish(response(
        200,
        &[("Content-Type", "application/rss+xml")],
        &bytes,
        0,
    ));
    let view = visible(completed.candidate().unwrap().project(
        &case.fixture.catalog,
        &case.fixture.policy(),
        &case.fixture.context(),
    ));
    // The existing helper supplies an explicitly synthetic source-owner filing
    // admission. The response kernel neither authenticates nor creates it.
    let mut capture = ec::capture(
        view.bytes(),
        1,
        0,
        fpline_harvest::ecollection::FeedScope::Current,
    );
    capture.source_sha256 = view.metadata().source_sha256;
    capture.retrieved_at = view.metadata().retrieved_at;
    let parsed =
        fpline_harvest::ecollection::FeedSnapshot::parse(view.bytes(), capture.clone()).unwrap();
    assert_eq!(parsed.items().len(), 1);
    assert_eq!(parsed.items()[0].filing_id, "101");
    assert_eq!(parsed.capture().retrieved_at, at(0));
    let mut altered = view.bytes().to_vec();
    altered.push(b'\n');
    assert_eq!(
        fpline_harvest::ecollection::FeedSnapshot::parse(&altered, capture).unwrap_err(),
        fpline_harvest::ecollection::FeedError::DigestMismatch,
    );
}
