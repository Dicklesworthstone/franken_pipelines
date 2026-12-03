//! Conditional-response boundary regressions using synthetic admitted sources.
//! A 304 updates transport metadata; it never creates a new raw-byte capture.
mod source_common;

use fpline_harvest::AcquisitionAction;
use fpline_harvest::governor::{Governor, GovernorConfig, HostClass, HostConfig};
use fpline_harvest::plan::{ConditionalGet, HarvestCadence, HarvestPlan, HarvestPlanSpec};
use fpline_harvest::response::{
    CompletedResponse, ContentRejection, MAX_RESPONSE_BYTES, PreparedRequest, ReceivedResponse,
    Representation, ResponseDisposition,
};
use fpline_time::TimeInterval;
use source_common::{Fixture, at, digest, id, visible};

const ENDPOINT: &str = "https://example.invalid/fixture.one/data/2026.csv";
const BODY: &[u8] = b"v\n1\n";
const MODIFIED: &str = "Sun, 29 Nov 2026 00:00:00 GMT";
const EARLIER: &str = "Sat, 28 Nov 2026 00:00:00 GMT";
const LATER: &str = "Sun, 29 Nov 2026 01:00:00 GMT";

struct Exchange {
    fixture: Fixture,
    governor: Governor,
    plan: HarvestPlan,
}

impl Exchange {
    fn new() -> Self {
        let fixture = Fixture::one();
        let config = GovernorConfig::new(
            vec![HostConfig {
                host: "example.invalid".into(),
                class: HostClass::FederalBulk,
                initial_backoff_seconds: 2,
                maximum_backoff_seconds: 16,
            }],
            digest("synthetic response boundary seed"),
        )
        .unwrap();
        let governor = Governor::new(config, at(0));
        let plan = visible(HarvestPlan::prepare(
            HarvestPlanSpec {
                dataset: id("fixture-response-boundaries"),
                action: AcquisitionAction::Fetch,
                window: TimeInterval::new(at(0), at(3600)).unwrap(),
                cadence: HarvestCadence::EverySeconds(10),
                coordinate: "2026-11-30".into(),
                generation: 1,
                client: "fpline-source".into(),
                governor_config: governor.config().fingerprint(),
                conditional_get: ConditionalGet::IfAvailable,
                requests: vec![fixture.request()],
            },
            &fixture.catalog,
            &fixture.policy(),
            &fixture.context(),
        ));
        Self {
            fixture,
            governor,
            plan,
        }
    }

    fn prepare(&mut self, slot: u64, previous: Option<Representation>) -> PreparedRequest {
        self.fixture.set_time(slot as i64 * 10);
        let dispatch = visible(self.plan.dispatch(
            &self.fixture.request(),
            slot,
            0,
            None,
            &mut self.governor,
            &self.fixture.catalog,
            &self.fixture.policy(),
            &self.fixture.context(),
        ));
        visible(PreparedRequest::new(
            dispatch,
            previous,
            &self.fixture.catalog,
            &self.fixture.policy(),
            &self.fixture.context(),
        ))
    }

    fn complete<'a>(
        &mut self,
        prepared: &PreparedRequest,
        status: u16,
        headers: &'a [(&'a str, &'a str)],
        body: &'a [u8],
    ) -> CompletedResponse<'a> {
        prepared
            .finish_response(
                &mut self.governor,
                ReceivedResponse {
                    endpoint: ENDPOINT,
                    status,
                    headers,
                    body,
                    transfer_complete: true,
                    retrieved_at: self.fixture.viewer.at(),
                },
                &self.fixture.catalog,
                &self.fixture.policy(),
                &self.fixture.context(),
            )
            .unwrap()
    }

    fn initial(&mut self, etag: Option<&str>) -> Representation {
        let prepared = self.prepare(0, None);
        let mut headers = vec![("Content-Type", "text/csv"), ("Last-Modified", MODIFIED)];
        if let Some(etag) = etag {
            headers.push(("ETag", etag));
        }
        let completed = self.complete(&prepared, 200, &headers, BODY);
        assert_eq!(completed.disposition(), &ResponseDisposition::Candidate);
        completed.representation().unwrap().clone()
    }
}

#[test]
fn content_length_on_304_describes_the_retained_representation_not_its_empty_body() {
    // RFC 9110 section 8.6 permits Content-Length on 304 only when it is the
    // size of the hypothetical 200 representation, not zero for an empty body.
    for (length, expected) in [
        ("4", ResponseDisposition::NotModified),
        (
            "0",
            ResponseDisposition::Rejected(ContentRejection::UnexpectedNotModified),
        ),
        (
            "5",
            ResponseDisposition::Rejected(ContentRejection::UnexpectedNotModified),
        ),
    ] {
        let mut exchange = Exchange::new();
        let original = exchange.initial(Some("\"v1\""));
        let prepared = exchange.prepare(1, Some(original.clone()));
        let headers = [("ETag", "\"v1\""), ("Content-Length", length)];
        let completed = exchange.complete(&prepared, 304, &headers, b"");
        assert_eq!(completed.disposition(), &expected);
        assert!(completed.candidate().is_none());
        assert_eq!(completed.observation().received_bytes(), 0);
        assert!(
            exchange
                .governor
                .completed(exchange.plan.request_id(1, 0).unwrap())
        );
        if length == "4" {
            let retained = completed.representation().unwrap();
            assert_eq!(retained.source_sha256(), original.source_sha256());
            assert_eq!(retained.size(), 4);
            assert_eq!(retained.retrieved_at(), at(0));
            assert_eq!(retained.observed_at(), at(10));
        } else {
            assert!(completed.representation().is_none());
        }
    }
}

#[test]
fn last_modified_only_304_cannot_claim_a_later_modification() {
    let mut exchange = Exchange::new();
    let original = exchange.initial(None);
    let prepared = exchange.prepare(1, Some(original.clone()));
    assert_eq!(prepared.headers().if_none_match(), None);
    assert_eq!(prepared.headers().if_modified_since(), Some(MODIFIED));
    let completed = exchange.complete(&prepared, 304, &[("Last-Modified", LATER)], b"");
    // Both dates precede processing time. Comparing retry deadlines that clamp
    // past dates to now would incorrectly treat these distinct instants equal.
    assert_eq!(
        completed.disposition(),
        &ResponseDisposition::Rejected(ContentRejection::UnexpectedNotModified)
    );
    assert!(completed.candidate().is_none());
    assert!(completed.representation().is_none());
    assert_eq!(original.last_modified(), Some(MODIFIED));
    assert_eq!(original.observed_at(), at(0));
    assert!(
        exchange
            .governor
            .completed(exchange.plan.request_id(1, 0).unwrap())
    );
}

#[test]
fn accepted_304_carries_a_weak_etag_downgrade_into_the_next_request() {
    let mut exchange = Exchange::new();
    let original = exchange.initial(Some("\"v1\""));
    let prepared = exchange.prepare(1, Some(original.clone()));
    let completed = exchange.complete(&prepared, 304, &[("ETag", "W/\"v1\"")], b"");
    assert_eq!(completed.disposition(), &ResponseDisposition::NotModified);
    let refreshed = completed.representation().unwrap().clone();
    assert_eq!(refreshed.etag(), Some("W/\"v1\""));
    assert_eq!(
        refreshed.last_modified(),
        Some(MODIFIED),
        "absent metadata is preserved"
    );
    assert_eq!(refreshed.source_sha256(), original.source_sha256());
    assert_eq!(refreshed.retrieved_at(), at(0));
    assert_eq!(refreshed.observed_at(), at(10));
    let next = exchange.prepare(2, Some(refreshed));
    assert_eq!(next.headers().if_none_match(), Some("W/\"v1\""));
    assert_eq!(next.headers().if_modified_since(), Some(MODIFIED));
}

#[test]
fn last_modified_only_304_cannot_attach_an_unmatched_strong_etag_to_old_bytes() {
    let mut exchange = Exchange::new();
    let original = exchange.initial(None);
    let prepared = exchange.prepare(1, Some(original.clone()));
    let completed = exchange.complete(
        &prepared,
        304,
        &[("ETag", "\"introduced\""), ("Last-Modified", EARLIER)],
        b"",
    );
    // RFC 9111 section 4.3.4 requires a matching strong validator before
    // updating a stored response from a 304 that supplies a strong validator.
    assert_eq!(
        completed.disposition(),
        &ResponseDisposition::Rejected(ContentRejection::UnexpectedNotModified)
    );
    assert!(completed.candidate().is_none());
    assert!(completed.representation().is_none());
    assert_eq!(original.etag(), None);
    assert_eq!(original.last_modified(), Some(MODIFIED));
    assert_eq!(original.observed_at(), at(0));
    let next = exchange.prepare(2, Some(original));
    assert_eq!(next.headers().if_none_match(), None);
    assert_eq!(next.headers().if_modified_since(), Some(MODIFIED));
}

#[test]
fn last_modified_only_304_refreshes_a_corrected_earlier_source_timestamp() {
    let mut exchange = Exchange::new();
    let original = exchange.initial(None);
    let prepared = exchange.prepare(1, Some(original.clone()));
    let completed = exchange.complete(&prepared, 304, &[("Last-Modified", EARLIER)], b"");
    assert_eq!(completed.disposition(), &ResponseDisposition::NotModified);
    let refreshed = completed.representation().unwrap().clone();
    assert_eq!(refreshed.etag(), None);
    assert_eq!(refreshed.last_modified(), Some(EARLIER));
    assert_eq!(refreshed.source_sha256(), original.source_sha256());
    assert_eq!(refreshed.retrieved_at(), at(0));
    assert_eq!(refreshed.observed_at(), at(10));
    let next = exchange.prepare(2, Some(refreshed));
    assert_eq!(next.headers().if_none_match(), None);
    assert_eq!(next.headers().if_modified_since(), Some(EARLIER));
}

#[test]
fn weak_to_strong_304_cannot_upgrade_validator_strength_without_matching_strong_evidence() {
    let mut exchange = Exchange::new();
    let original = exchange.initial(Some("W/\"v1\""));
    let prepared = exchange.prepare(1, Some(original.clone()));
    let completed = exchange.complete(&prepared, 304, &[("ETag", "\"v1\"")], b"");
    // Weak comparison can establish semantic equivalence while the bytes
    // differ. It cannot bind a new strong validator to the old raw-byte hash.
    assert_eq!(
        completed.disposition(),
        &ResponseDisposition::Rejected(ContentRejection::UnexpectedNotModified)
    );
    assert!(completed.candidate().is_none());
    assert!(completed.representation().is_none());
    assert_eq!(original.etag(), Some("W/\"v1\""));
    assert_eq!(original.observed_at(), at(0));
    let next = exchange.prepare(2, Some(original));
    assert_eq!(next.headers().if_none_match(), Some("W/\"v1\""));
}

#[test]
fn matching_etag_takes_precedence_over_a_later_last_modified_timestamp() {
    let mut exchange = Exchange::new();
    let original = exchange.initial(Some("\"v1\""));
    let prepared = exchange.prepare(1, Some(original.clone()));
    assert_eq!(prepared.headers().if_none_match(), Some("\"v1\""));
    assert_eq!(prepared.headers().if_modified_since(), Some(MODIFIED));
    let completed = exchange.complete(
        &prepared,
        304,
        &[("ETag", "\"v1\""), ("Last-Modified", LATER)],
        b"",
    );
    assert_eq!(completed.disposition(), &ResponseDisposition::NotModified);
    let refreshed = completed.representation().unwrap();
    assert_eq!(refreshed.last_modified(), Some(LATER));
    assert_eq!(refreshed.source_sha256(), original.source_sha256());
    assert_eq!(refreshed.retrieved_at(), at(0));
}

#[test]
fn oversized_200_is_accounted_without_a_candidate_or_replacement_validator() {
    let mut exchange = Exchange::new();
    let original = exchange.initial(Some("\"v1\""));
    let prepared = exchange.prepare(1, Some(original.clone()));
    let oversized = vec![b'x'; MAX_RESPONSE_BYTES + 1];
    let completed = exchange.complete(
        &prepared,
        200,
        &[("Content-Type", "text/csv"), ("ETag", "\"oversized\"")],
        &oversized,
    );
    assert_eq!(
        completed.disposition(),
        &ResponseDisposition::Rejected(ContentRejection::TooLarge)
    );
    assert_eq!(
        completed.observation().received_bytes(),
        (MAX_RESPONSE_BYTES + 1) as u64
    );
    assert!(completed.candidate().is_none());
    assert!(completed.representation().is_none());
    assert!(
        exchange
            .governor
            .completed(exchange.plan.request_id(1, 0).unwrap())
    );
    assert_eq!(original.etag(), Some("\"v1\""));
    assert_eq!(original.retrieved_at(), at(0));
}
