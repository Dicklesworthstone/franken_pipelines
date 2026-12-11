//! Synthetic RSS and source-owner policy. No network requests are made.
mod ecollection_common;
mod source_common;

use ecollection_common::{capture, feed, item, sha};
use fpline_claim::{DisclosureForm, Label, Projected, RightsManifest};
use fpline_core::Digest;
use fpline_harvest::{
    HarvestError, PolicyDocuments, SourceOperation,
    ecollection::{
        DocumentAcquisition, DocumentPlan, ECOLLECTION_INVENTORY_FIELD, FeedHistoryError,
        FeedScope, FeedSnapshot,
    },
    governor::{Governor, GovernorConfig, HostClass, HostConfig},
    response::{PreparedRequest, ReceivedResponse, ResponseDisposition},
};
use fpline_time::{AvailabilityTime, TimeInterval};
use source_common::{Fixture, LICENCE, ROBOTS, TERMS, at, digest, id, registry, visible, world};

const KEY: &str = "ferc.ecollection";
const HOST: &str = "ecollection.ferc.gov";

fn config() -> GovernorConfig {
    GovernorConfig::new(
        vec![HostConfig {
            host: HOST.into(),
            class: HostClass::FederalBulk,
            initial_backoff_seconds: 2,
            maximum_backoff_seconds: 16,
        }],
        digest("document test"),
    )
    .unwrap()
}

fn fixture(rows: &[String]) -> (Fixture, FeedSnapshot) {
    let bytes = feed(rows);
    let text = registry(&[KEY], ROBOTS)
        .replace("example.invalid", HOST)
        .replace("ferc.ecollection/data/{year}.csv", "api/rssfeed")
        .replace("format = \"csv\"", "format = \"rss\"");
    let mut fixture = Fixture::from_text(text, ROBOTS);
    let previous = &fixture.sources[0];
    let source = fixture
        .catalog
        .bind_source(
            KEY,
            previous.artifact_scope(),
            Digest::from_bytes(*sha(&bytes).as_bytes()),
        )
        .unwrap();
    let manifest = RightsManifest::new([source.rights()]).unwrap();
    let mut metadata = capture(&bytes, 1, 0, FeedScope::Current);
    metadata.decision.world = world();
    metadata.retrieved_at = at(0);
    metadata.admission.available_to_decider = AvailabilityTime::at(at(0));
    metadata.admission.restrictions.rights = manifest.clone();
    let snapshot = FeedSnapshot::parse(&bytes, metadata).unwrap();
    let state = &mut fixture.spec.states[0];
    let mut policy_capture = state.current.as_ref().unwrap().capture().clone();
    policy_capture.robots_url = format!("https://{HOST}/robots.txt");
    let docs =
        PolicyDocuments::from_received_bytes(policy_capture, LICENCE, TERMS, ROBOTS).unwrap();
    state.current = Some(docs.clone());
    state.reading.as_mut().unwrap().documents = docs;
    for permission in &mut fixture.spec.permissions {
        permission.source = source.clone();
        permission.rights.source = source.rights();
        permission
            .rights
            .fields
            .insert(id(ECOLLECTION_INVENTORY_FIELD));
        if permission.operation == SourceOperation::Acquire {
            permission.endpoints.extend(
                snapshot
                    .items()
                    .iter()
                    .flat_map(|item| item.eligible_files())
                    .map(|file| file.url.clone()),
            );
        }
    }
    let mut usage = fixture.usage.sources.remove(&previous.rights()).unwrap();
    usage.fields.insert(id(ECOLLECTION_INVENTORY_FIELD));
    fixture.usage.sources.insert(source.rights(), usage);
    fixture.current_rights = fixture
        .spec
        .permissions
        .iter()
        .map(|p| p.rights.clone())
        .collect();
    fixture.sources = vec![source.clone()];
    fixture.request_spec.primary = source;
    fixture.request_spec.material_rights = manifest;
    fixture.refresh_disclosure(1);
    (fixture, snapshot)
}

fn prepare(
    f: &Fixture,
    snapshot: &FeedSnapshot,
    record: u64,
    index: usize,
) -> Projected<Result<DocumentPlan, HarvestError>> {
    snapshot
        .prepare_document(
            record,
            index,
            DocumentAcquisition {
                primary: f.sources[0].clone(),
                inputs: Vec::new(),
                sender: Label::public(),
                window: TimeInterval::new(at(0), at(100)).unwrap(),
                generation: 1,
                client: "fpline-source".into(),
                governor_config: config().fingerprint(),
            },
            &f.catalog,
            &f.policy(),
            &f.context(),
        )
        .unwrap()
}

#[test]
fn feed_links_drive_distinct_governed_acquisitions_with_source_specific_mime_and_replay() {
    let (f, snapshot) = fixture(&[item("10", 1, "Accepted")]);
    let mut governor = Governor::new(config(), at(0));
    let mut keys = std::collections::BTreeSet::new();
    for (index, media, format, body) in [
        (0, "application/xbrl+xml", "xbrl", "<xbrl/>"),
        (1, "text/html", "html", "<html/>"),
    ] {
        let document = visible(Ok(prepare(&f, &snapshot, 1, index)));
        let file = &snapshot.items()[0].files[index];
        assert_eq!(document.descriptor, file.locator);
        assert_eq!(document.snapshot, snapshot.fingerprint());
        assert!(keys.insert(document.plan.idempotency_key().to_owned()));
        assert_eq!(
            document.plan.fingerprint(),
            visible(Ok(prepare(&f, &snapshot, 1, index)))
                .plan
                .fingerprint()
        );
        assert_ne!(document.retry.fingerprint(), document.fetch.fingerprint());
        let dispatch = visible(document.plan.dispatch(
            &document.fetch,
            0,
            0,
            None,
            &mut governor,
            &f.catalog,
            &f.policy(),
            &f.context(),
        ));
        assert_eq!(dispatch.endpoint(), file.url);
        assert_eq!(dispatch.source_format(), format);
        let request = visible(PreparedRequest::new(
            dispatch,
            None,
            &f.catalog,
            &f.policy(),
            &f.context(),
        ));
        let headers = [("Content-Type", media)];
        let received = request
            .finish_response(
                &mut governor,
                ReceivedResponse {
                    endpoint: &file.url,
                    status: 200,
                    headers: &headers,
                    body: body.as_bytes(),
                    transfer_complete: true,
                    retrieved_at: at(0),
                },
                &f.catalog,
                &f.policy(),
                &f.context(),
            )
            .unwrap();
        assert_eq!(received.disposition(), &ResponseDisposition::Candidate);
        assert_eq!(
            received.representation().unwrap().source_sha256(),
            sha(body.as_bytes())
        );
        let replay = visible(PreparedRequest::project_replay_for_storage(
            &document.fetch,
            &f.catalog,
            &f.policy(),
            &f.context(),
        ));
        let replay_request = document.fetch.replay_open().unwrap();
        assert_eq!(replay_request.operation(), SourceOperation::ReplayOpen);
        assert_eq!(replay_request.fingerprint(), replay.data.request);
        assert_eq!(replay.data.endpoint, file.url);
        assert_eq!(
            replay.data.rights,
            snapshot.capture().admission.restrictions.rights
        );
    }
}

#[test]
fn malformed_rows_do_not_shift_ordinals_and_inventory_only_forms_and_private_files_are_skipped() {
    let rows = [
        item("10", 1, "Accepted").replace("<ferc:CID>C000001</ferc:CID>", ""),
        item("11", 1, "Accepted").replace("availability=\"Public\"", "availability=\"Privileged\""),
        item("12", 1, "Accepted"),
        item("13", 1, "Accepted")
            .replace("Form 6Q", "Form 1")
            .replace("<ferc:Period>Q3", "<ferc:Period>Annual"),
    ];
    let (f, snapshot) = fixture(&rows);
    assert!(snapshot.items().iter().any(|i| i.filing_id == "13"));
    assert_eq!(
        visible(Ok(prepare(&f, &snapshot, 3, 0))).descriptor.record,
        3
    );
    for row in [1, 2, 4] {
        assert!(matches!(
            prepare(&f, &snapshot, row, 0),
            Projected::Visible(Err(HarvestError::Feed(FeedHistoryError::InvalidInput)))
        ));
    }
}

#[test]
fn independently_authorized_endpoint_is_required_and_feed_rights_are_rechecked() {
    let (mut f, snapshot) = fixture(&[item("10", 1, "Accepted")]);
    let document = visible(Ok(prepare(&f, &snapshot, 1, 0)));
    let endpoint = &snapshot.items()[0].files[0].url;
    for permission in &mut f.spec.permissions {
        permission.endpoints.remove(endpoint);
    }
    assert!(
        matches!(prepare(&f, &snapshot, 1, 0), Projected::Visible(Err(e)) if e.refusal_code() == Some(344))
    );
    for grant in &mut f.current_rights {
        grant.forms.remove(&DisclosureForm::FreeText);
    }
    f.refresh_disclosure(2);
    let mut governor = Governor::new(config(), at(0));
    assert!(matches!(
        document
            .plan
            .dispatch(
                &document.fetch,
                0,
                0,
                None,
                &mut governor,
                &f.catalog,
                &f.policy(),
                &f.context()
            )
            .unwrap(),
        Projected::NotFound
    ));
    for record in [1, 200] {
        assert!(matches!(
            prepare(&f, &snapshot, record, 0),
            Projected::NotFound
        ));
    }
}

#[test]
fn repeated_document_keeps_one_work_key_and_distinct_observation_evidence() {
    let row = item("10", 1, "Accepted");
    let (f, snapshot) = fixture(&[row.clone(), row]);
    let first = visible(Ok(prepare(&f, &snapshot, 1, 0)));
    let repeated = visible(Ok(prepare(&f, &snapshot, 2, 0)));
    assert_eq!(
        first.plan.request_id(0, 0).unwrap(),
        repeated.plan.request_id(0, 0).unwrap()
    );
    assert_ne!(first.fetch.fingerprint(), repeated.fetch.fingerprint());
    assert_ne!(first.descriptor.bytes, repeated.descriptor.bytes);
    let mut governor = Governor::new(config(), at(0));
    assert!(matches!(
        first
            .plan
            .dispatch(
                &repeated.fetch,
                0,
                0,
                None,
                &mut governor,
                &f.catalog,
                &f.policy(),
                &f.context()
            )
            .unwrap(),
        Projected::Visible(Err(HarvestError::Invalid { .. }))
    ));
}
