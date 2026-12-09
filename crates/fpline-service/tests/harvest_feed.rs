//! Actual source log/CAS/parser composition over declared synthetic RSS bytes.
//! This does not qualify a live FERC endpoint, transport or submission cohort.
#![cfg(feature = "m0")]
#[path = "../../fpline-harvest/tests/ecollection_common/mod.rs"]
mod ecollection_common;
#[path = "../../fpline-harvest/tests/source_common/mod.rs"]
mod source_common;

use ecollection_common::{feed, item};
use fpline_claim::{AvailabilityTime, DisclosureForm, Label, Projected, RightsManifest};
use fpline_core::{
    Digest,
    hash::{hash, sha256_bytes},
};
use fpline_harvest::{
    AcquisitionAction, ConditionalGet, HarvestCadence, HarvestPlan, HarvestPlanSpec,
    PolicyDocuments, SourceOperation, SourceRequest,
    ecollection::{
        DocumentAcquisition, DocumentPlan, ECOLLECTION_INVENTORY_FIELD, FeedError, FeedScope,
        FeedSnapshot,
    },
    governor::{GovernorConfig, HostClass, HostConfig},
    response::{ReceivedResponse, ResponseDisposition},
};
use fpline_ledger::{ContextId, LedgerStore};
use fpline_object::CasStore;
use fpline_service::harvest_store::{
    CaptureCut, CaptureDisposition, CaptureError, CaptureReceipt, CaptureScope, DocumentWorkState,
    DurableRequest, GovernedCaptureStore, InvocationEnd, PrepareOutcome, TerminatedInvocation,
};
use fpline_time::{TimeEvidence, TimeInterval, TimeSource};
use source_common::{Fixture, LICENCE, ROBOTS, TERMS, at, digest, id, registry, visible, world};
use std::{
    collections::BTreeMap,
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
};

const KEY: &str = "ferc.ecollection";
const HOST: &str = "ecollection.ferc.gov";
const XBRL: &[u8] = b"<xbrl/>";

fn scratch(label: &str) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    std::env::temp_dir().join(format!(
        "fpline-harvest-feed-{label}-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ))
}
fn scope() -> CaptureScope {
    CaptureScope {
        world: world(),
        principal: id("reader"),
        producer: "source-writer".into(),
        code_revision: "feed-test".into(),
        stack_lock_digest: digest("feed-test-stack"),
    }
}
fn config() -> GovernorConfig {
    GovernorConfig::new(
        vec![HostConfig {
            host: HOST.into(),
            class: HostClass::FederalBulk,
            initial_backoff_seconds: 2,
            maximum_backoff_seconds: 16,
        }],
        digest("feed-test-budget"),
    )
    .unwrap()
}
fn time(f: &Fixture) -> TimeEvidence {
    TimeEvidence::new(TimeSource::Ntp, f.viewer.at(), Some(2)).unwrap()
}
fn open<T: std::fmt::Debug>(result: Result<Projected<T>, CaptureError>) -> T {
    match result.unwrap() {
        Projected::Visible(value) => value,
        other => panic!("expected visible source handoff: {other:?}"),
    }
}
fn fixture(bytes: &[u8], exact_material: bool) -> Fixture {
    let text = registry(&[KEY], ROBOTS)
        .replace("example.invalid", HOST)
        .replace("ferc.ecollection/data/{year}.csv", "api/rssfeed")
        .replace("format = \"csv\"", "format = \"rss\"");
    let mut f = Fixture::from_text(text, ROBOTS);
    let old = f.sources[0].clone();
    let source = if exact_material {
        f.catalog
            .bind_source(
                KEY,
                old.artifact_scope(),
                Digest::from_bytes(sha256_bytes(bytes)),
            )
            .unwrap()
    } else {
        old.clone()
    };
    let mut capture = f.spec.states[0].current.as_ref().unwrap().capture().clone();
    capture.robots_url = format!("https://{HOST}/robots.txt");
    let documents = PolicyDocuments::from_received_bytes(capture, LICENCE, TERMS, ROBOTS).unwrap();
    f.spec.states[0].current = Some(documents.clone());
    f.spec.states[0].reading.as_mut().unwrap().documents = documents;
    for p in &mut f.spec.permissions {
        p.source = source.clone();
        p.rights.source = source.rights();
        p.rights.fields.insert(id(ECOLLECTION_INVENTORY_FIELD));
        p.rights.byte_objects.extend([hash(bytes), hash(XBRL)]);
        p.rights.id = id(&format!(
            "right.{}.{}",
            source.rights().source.to_hex(),
            p.operation as u8
        ));
        if p.operation == SourceOperation::Acquire {
            p.endpoints.insert(format!(
                "https://{HOST}/api/DownloadDocument/10/1?filename=10-C000001-Form_6Q-2026-Q3.xbrl"
            ));
            p.endpoints.insert(format!(
                "https://{HOST}/api/DownloadDocument/10/3?filename=10-C000001-Form_6Q-2026-Q3.html"
            ));
        }
    }
    let mut usage = f.usage.sources.remove(&old.rights()).unwrap();
    usage.fields.insert(id(ECOLLECTION_INVENTORY_FIELD));
    usage.byte_objects = [hash(bytes)].into();
    f.usage.sources.insert(source.rights(), usage);
    f.sources = vec![source.clone()];
    f.request_spec.primary = source.clone();
    f.request_spec.material_rights = RightsManifest::new([source.rights()]).unwrap();
    f.request_spec.parameters = BTreeMap::new();
    f.current_rights = f
        .spec
        .permissions
        .iter()
        .map(|p| p.rights.clone())
        .collect();
    f.refresh_disclosure(1);
    f
}
fn plan(f: &Fixture, generation: u64) -> HarvestPlan {
    visible(HarvestPlan::prepare(
        HarvestPlanSpec {
            dataset: id("rss"),
            action: AcquisitionAction::Fetch,
            window: TimeInterval::new(at(0), at(3600)).unwrap(),
            cadence: HarvestCadence::EverySeconds(10),
            coordinate: "2026-11-30".into(),
            generation,
            client: "fpline-source".into(),
            governor_config: config().fingerprint(),
            conditional_get: ConditionalGet::IfAvailable,
            requests: vec![f.request()],
        },
        &f.catalog,
        &f.policy(),
        &f.context(),
    ))
}
fn dispatch(
    store: &mut GovernedCaptureStore<'_>,
    f: &Fixture,
    plan: &HarvestPlan,
    request: &SourceRequest,
    slot: u64,
    attempt: u32,
) -> DurableRequest {
    match open(store.prepare(
        plan,
        request,
        slot,
        attempt,
        None,
        &f.catalog,
        &f.policy(),
        &f.context(),
        time(f),
    )) {
        PrepareOutcome::Dispatch(request) => request,
        other => panic!("expected new dispatch, got {other:?}"),
    }
}
fn capture(
    store: &mut GovernedCaptureStore<'_>,
    f: &Fixture,
    plan: &HarvestPlan,
    bytes: &[u8],
) -> (DurableRequest, CaptureReceipt) {
    let request = dispatch(store, f, plan, &f.request(), 0, 0);
    let receipt = open(store.finish_response(
        &request,
        ReceivedResponse {
            endpoint: &f.endpoint(),
            status: 200,
            headers: &[
                ("Content-Type", "application/rss+xml"),
                ("ETag", "\"rss-v1\""),
            ],
            body: bytes,
            transfer_complete: true,
            retrieved_at: f.viewer.at(),
        },
        &f.catalog,
        &f.policy(),
        &f.context(),
        time(f),
    ));
    (request, receipt)
}
fn document(f: &Fixture, snapshot: &FeedSnapshot) -> DocumentPlan {
    document_generation(f, snapshot, 1, 0)
}
fn document_generation(f: &Fixture, snapshot: &FeedSnapshot, generation: u64, file_index: usize) -> DocumentPlan {
    visible(snapshot.prepare_document(
        1,
        file_index,
        DocumentAcquisition {
            primary: f.sources[0].clone(),
            inputs: Vec::new(),
            sender: Label::public(),
            window: TimeInterval::new(at(0), at(3600)).unwrap(),
            generation,
            client: "fpline-source".into(),
            governor_config: config().fingerprint(),
        },
        &f.catalog,
        &f.policy(),
        &f.context(),
    ))
}

#[test]
fn source_handoff_keeps_original_commit_clock_interval_and_snapshot_after_conditional_recovery() {
    let bytes = feed(&[item("10", 1, "Accepted")]);
    let mut f = fixture(&bytes, true);
    let plan = plan(&f, 1);
    let path = scratch("cut");
    let mut ledger = LedgerStore::open(path.join("ledger"), "local_testfs").unwrap();
    let mut cas = CasStore::open(path.join("cas")).unwrap();
    let mut store =
        GovernedCaptureStore::recover(&mut ledger, &mut cas, scope(), config(), at(0)).unwrap();
    let (request, receipt) = capture(&mut store, &f, &plan, &bytes);
    let handle = receipt.raw.clone().unwrap();
    f.set_time(3);
    let replay = f.request().replay_open().unwrap();
    let cut = CaptureCut {
        source: receipt.committed,
        at: at(3),
    };
    let raw = open(store.read_raw_at(&handle, &replay, cut, &f.catalog, &f.policy(), &f.context()));
    assert_eq!(raw.admission().sequence, 2);
    assert_eq!(raw.admission().witness, receipt.committed.digest);
    assert_eq!(raw.scope().context.as_str(), "CELL-SRC");
    assert_eq!(raw.scope().principal, id("reader"));
    assert_eq!(raw.evidence().record_time().offset_bound(), 2);
    assert_eq!(
        raw.admission().available_to_decider,
        AvailabilityTime::Supported(time(&fixture(&bytes, true)).supported())
    );
    assert!(raw.evidence().material_binding().is_none());
    let snapshot = open(store.read_ecollection_at(
        &handle,
        &replay,
        cut,
        &f.catalog,
        &f.policy(),
        &f.context(),
    ));
    assert_eq!(snapshot.capture().admission, *raw.admission());
    assert_eq!(snapshot.capture().retrieved_at, at(0));
    assert_eq!(snapshot.capture().feed_scope, FeedScope::Current);
    assert!(snapshot.items()[0].publication.instant < snapshot.capture().retrieved_at);
    for bad in [
        CaptureCut {
            source: request.reserved(),
            at: at(3),
        },
        CaptureCut {
            source: receipt.committed,
            at: at(1),
        },
        CaptureCut {
            source: receipt.committed,
            at: at(4),
        },
    ] {
        assert!(matches!(
            store.read_raw_at(&handle, &replay, bad, &f.catalog, &f.policy(), &f.context()),
            Err(CaptureError::AvailabilityLookahead)
        ));
    }
    let mut wrong = cut;
    wrong.source.digest = digest("foreign-cut");
    assert!(matches!(
        store.read_raw_at(
            &handle,
            &replay,
            wrong,
            &f.catalog,
            &f.policy(),
            &f.context()
        ),
        Err(CaptureError::Invalid(_))
    ));
    drop(store);
    let raw_delta =
        &ledger.batches_for(ContextId::CellSrc)[1].deltas[raw.admission().ordinal as usize];
    assert_eq!(raw_delta.kind, "harvest.store.raw");
    assert_eq!(raw_delta.cas_root, Some(handle.cas_root));
    drop(ledger);
    drop(cas);
    let mut ledger = LedgerStore::open(path.join("ledger"), "local_testfs").unwrap();
    let mut cas = CasStore::open(path.join("cas")).unwrap();
    let mut store =
        GovernedCaptureStore::recover(&mut ledger, &mut cas, scope(), config(), at(100)).unwrap();
    f.set_time(10);
    let next = dispatch(&mut store, &f, &plan, &f.request(), 1, 0);
    let conditional = open(store.finish_response(
        &next,
        ReceivedResponse {
            endpoint: &f.endpoint(),
            status: 304,
            headers: &[],
            body: b"",
            transfer_complete: true,
            retrieved_at: at(10),
        },
        &f.catalog,
        &f.policy(),
        &f.context(),
        time(&f),
    ));
    assert_eq!(
        conditional.disposition,
        CaptureDisposition::Response(ResponseDisposition::NotModified)
    );
    assert_eq!(conditional.raw, Some(handle.clone()));
    f.set_time(12);
    let later = open(store.read_ecollection_at(
        &handle,
        &replay,
        CaptureCut {
            source: conditional.committed,
            at: at(12),
        },
        &f.catalog,
        &f.policy(),
        &f.context(),
    ));
    assert_eq!(later.fingerprint(), snapshot.fingerprint());
}

#[test]
fn unknown_prefetch_material_needs_current_explicit_permission_and_preserves_artifact_rights() {
    let bytes = feed(&[item("10", 1, "Accepted")]);
    let mut f = fixture(&bytes, false);
    let plan = plan(&f, 1);
    let path = scratch("material");
    let mut ledger = LedgerStore::open(path.join("ledger"), "local_testfs").unwrap();
    let mut cas = CasStore::open(path.join("cas")).unwrap();
    let chunk = cas.chunk_path(fpline_object::merkle::chunk_content_digest(&bytes));
    let mut store =
        GovernedCaptureStore::recover(&mut ledger, &mut cas, scope(), config(), at(0)).unwrap();
    let (_, receipt) = capture(&mut store, &f, &plan, &bytes);
    let handle = receipt.raw.unwrap();
    f.set_time(3);
    let replay = f.request().replay_open().unwrap();
    let cut = CaptureCut {
        source: receipt.committed,
        at: at(3),
    };
    assert!(matches!(
        store.read_ecollection_at(&handle, &replay, cut, &f.catalog, &f.policy(), &f.context()),
        Err(CaptureError::Feed(FeedError::InvalidCapture))
    ));
    let material = f
        .catalog
        .bind_source(
            KEY,
            f.sources[0].artifact_scope(),
            Digest::from_bytes(sha256_bytes(&bytes)),
        )
        .unwrap();
    let material_request = replay.replay_material(material.clone()).unwrap();
    let usage = f.usage.sources[&f.sources[0].rights()].clone();
    f.usage.sources.insert(material.rights(), usage);
    // A reader without the exact-byte grant cannot distinguish a damaged
    // capture from an intact one. Both attempts take the authorization path.
    let denied = |store: &GovernedCaptureStore<'_>| {
        match store.read_material(&handle, &replay, &material_request, &f.catalog, &f.policy(), &f.context()) {
            Ok(Projected::NotFound) => "hidden".to_owned(),
            Err(err @ (CaptureError::Claim(_) | CaptureError::Harvest(_))) => err.to_string(),
            other => panic!("expected a material permission refusal, got {other:?}"),
        }
    };
    let intact = denied(&store);
    let original = std::fs::read(&chunk).unwrap();
    let mut damaged = original.clone();
    damaged[0] ^= 1;
    std::fs::write(&chunk, damaged).unwrap();
    assert_eq!(denied(&store), intact);
    std::fs::write(&chunk, original).unwrap();
    // This is an explicit source-owner policy change in a synthetic fixture.
    // Constructing the request above did not manufacture this permission.
    let mut permission = f
        .spec
        .permissions
        .iter()
        .find(|p| p.operation == SourceOperation::ReplayOpen)
        .unwrap()
        .clone();
    permission.source = material.clone();
    permission.rights.source = material.rights();
    permission.rights.id = id("explicit.material.replay");
    f.current_rights.push(permission.rights.clone());
    f.spec.permissions.push(permission);
    f.spec.epoch += 1;
    f.refresh_disclosure(2);
    assert!(matches!(store.read_material(&handle, &replay, &material_request, &f.catalog, &f.policy(), &f.context()), Err(CaptureError::Invalid(_))));
    store
        .record_policy_fence(&f.catalog, &f.policy(), &f.context(), time(&f))
        .unwrap();
    assert!(matches!(store.read_material(&handle, &replay, &material_request, &f.catalog, &f.policy(), &f.context()), Err(CaptureError::AvailabilityLookahead)));
    f.set_time(5);
    let bound = open(store.read_material_at(
        &handle,
        &replay,
        &material_request,
        cut,
        &f.catalog,
        &f.policy(),
        &f.context(),
    ));
    assert!(
        bound
            .admission()
            .restrictions
            .rights
            .sources()
            .contains(&f.sources[0].rights())
    );
    assert!(
        bound
            .admission()
            .restrictions
            .rights
            .sources()
            .contains(&material.rights())
    );
    assert_eq!(bound.admission().sequence, 2);
    assert_eq!(bound.admission().witness, receipt.committed.digest);
    assert_eq!(
        bound.evidence().material_binding().unwrap().data.checked_at,
        at(5)
    );
    assert_eq!(bound.evidence().material_policy_cut().unwrap().seq, 3);
    let snapshot = open(store.read_ecollection_material_at(
        &handle,
        &replay,
        &material_request,
        cut,
        &f.catalog,
        &f.policy(),
        &f.context(),
    ));
    assert_eq!(snapshot.items().len(), 1);
    f.current_rights
        .retain(|grant| grant.source != material.rights());
    f.spec
        .permissions
        .retain(|permission| permission.source.rights() != material.rights());
    f.spec.epoch += 1;
    f.refresh_disclosure(3);
    assert!(!matches!(
        store.read_material(
            &handle,
            &replay,
            &material_request,
            &f.catalog,
            &f.policy(),
            &f.context()
        ),
        Ok(Projected::Visible(_))
    ));
}

#[test]
fn repeated_descriptors_keep_original_durable_work_across_restart_and_retry() {
    let first = feed(&[item("10", 1, "Accepted")]);
    let second = String::from_utf8(first.clone())
        .unwrap()
        .replace(
            "<title>Synthetic feed</title>",
            "<title>Refreshed feed</title>",
        )
        .into_bytes();
    let mut old = fixture(&first, true);
    let mut new = fixture(&second, true);
    let permissions = old
        .spec
        .permissions
        .iter()
        .chain(&new.spec.permissions)
        .cloned()
        .collect::<Vec<_>>();
    for f in [&mut old, &mut new] {
        f.spec.permissions = permissions.clone();
        f.current_rights = permissions.iter().map(|p| p.rights.clone()).collect();
        f.refresh_disclosure(1);
    }
    let path = scratch("work");
    let mut ledger = LedgerStore::open(path.join("ledger"), "local_testfs").unwrap();
    let mut cas = CasStore::open(path.join("cas")).unwrap();
    let mut store =
        GovernedCaptureStore::recover(&mut ledger, &mut cas, scope(), config(), at(0)).unwrap();
    let (_, older) = capture(&mut store, &old, &plan(&old, 1), &first);
    new.set_time(10);
    let (_, newer) = capture(&mut store, &new, &plan(&new, 2), &second);
    old.set_time(12);
    new.set_time(12);
    let cut = CaptureCut {
        source: newer.committed,
        at: at(12),
    };
    let old_snapshot = open(store.read_ecollection_at(
        &older.raw.unwrap(),
        &old.request().replay_open().unwrap(),
        cut,
        &old.catalog,
        &old.policy(),
        &old.context(),
    ));
    let new_snapshot = open(store.read_ecollection_at(
        &newer.raw.unwrap(),
        &new.request().replay_open().unwrap(),
        cut,
        &new.catalog,
        &new.policy(),
        &new.context(),
    ));
    let candidates = vec![document(&new, &new_snapshot), document(&old, &old_snapshot)];
    assert_eq!(
        candidates[0].plan.idempotency_key(),
        candidates[1].plan.idempotency_key()
    );
    assert_ne!(
        candidates[0].plan.fingerprint(),
        candidates[1].plan.fingerprint()
    );
    let mut all = old.clone();
    all.usage.sources.extend(new.usage.sources.clone());
    all.usage.form = DisclosureForm::Artifact;
    let work =
        open(store.select_document_work(&candidates, &all.catalog, &all.policy(), &all.context()));
    assert_eq!(work.len(), 1);
    assert_eq!(work[0].candidate, 1);
    assert_eq!(work[0].state, DocumentWorkState::Ready);
    let pending = dispatch(
        &mut store,
        &old,
        &candidates[1].plan,
        &candidates[1].fetch,
        0,
        0,
    );
    assert!(matches!(
        open(store.select_document_work(&candidates, &all.catalog, &all.policy(), &all.context()))
            [0]
        .state,
        DocumentWorkState::Pending(_)
    ));
    assert!(matches!(
        open(store.select_document_work(
            &candidates[..1],
            &all.catalog,
            &all.policy(),
            &all.context()
        ))[0]
            .state,
        DocumentWorkState::RetainedPlanRequired { .. }
    ));
    drop(store);
    drop(ledger);
    drop(cas);
    let mut ledger = LedgerStore::open(path.join("ledger"), "local_testfs").unwrap();
    let mut cas = CasStore::open(path.join("cas")).unwrap();
    let mut store =
        GovernedCaptureStore::recover(&mut ledger, &mut cas, scope(), config(), at(900)).unwrap();
    assert!(matches!(
        open(store.select_document_work(&candidates, &all.catalog, &all.policy(), &all.context()))
            [0]
        .state,
        DocumentWorkState::Pending(_)
    ));
    open(store.finish_failure(
        &pending,
        at(12),
        &old.catalog,
        &old.policy(),
        &old.context(),
        time(&old),
    ));
    old.set_time(30);
    all.set_time(30);
    let retry = dispatch(
        &mut store,
        &old,
        &candidates[1].plan,
        &candidates[1].retry,
        0,
        1,
    );
    let document_url = retry.prepared().dispatch().endpoint().to_owned();
    let accepted = open(store.finish_response(
        &retry,
        ReceivedResponse {
            endpoint: &document_url,
            status: 200,
            headers: &[("Content-Type", "application/xbrl+xml")],
            body: XBRL,
            transfer_complete: true,
            retrieved_at: at(30),
        },
        &old.catalog,
        &old.policy(),
        &old.context(),
        time(&old),
    ));
    let final_work =
        open(store.select_document_work(&candidates, &all.catalog, &all.policy(), &all.context()));
    assert_eq!(final_work[0].attempt, 1);
    assert_eq!(final_work[0].state, DocumentWorkState::Recorded(accepted));
    all.current_rights
        .retain(|grant| grant.source != old.sources[0].rights());
    all.refresh_disclosure(2);
    assert!(!matches!(
        store.select_document_work(
            &candidates[..1],
            &all.catalog,
            &all.policy(),
            &all.context()
        ),
        Ok(Projected::Visible(_))
    ));
}

#[test]
fn document_work_replays_termination_before_pending_or_uncertain_and_selects_new_retry() {
    for uncertain in [false, true] {
        let bytes = feed(&[item("10", 1, "Accepted")]);
        let mut f = fixture(&bytes, true);
        let path = scratch(if uncertain { "reconciled-uncertain" } else { "reconciled-pending" });
        let mut ledger = LedgerStore::open(path.join("ledger"), "local_testfs").unwrap();
        let mut cas = CasStore::open(path.join("cas")).unwrap();
        let mut store = GovernedCaptureStore::recover(&mut ledger, &mut cas, scope(), config(), at(0)).unwrap();
        let (_, receipt) = capture(&mut store, &f, &plan(&f, 1), &bytes);
        f.set_time(3);
        let snapshot = open(store.read_ecollection_at(
            &receipt.raw.unwrap(), &f.request().replay_open().unwrap(),
            CaptureCut { source: receipt.committed, at: at(3) },
            &f.catalog, &f.policy(), &f.context(),
        ));
        let candidates = vec![document(&f, &snapshot)];
        let pending = dispatch(&mut store, &f, &candidates[0].plan, &candidates[0].fetch, 0, 0);
        if uncertain {
            let observation = open(store.finish_response(
                &pending,
                ReceivedResponse {
                    endpoint: "https://unrelated.invalid/wrong-endpoint",
                    status: 200, headers: &[], body: XBRL, transfer_complete: true, retrieved_at: at(3),
                },
                &f.catalog, &f.policy(), &f.context(), time(&f),
            ));
            assert_eq!(observation.disposition, CaptureDisposition::Uncertain);
            assert!(matches!(
                open(store.select_document_work(&candidates, &f.catalog, &f.policy(), &f.context()))[0].state,
                DocumentWorkState::Recorded(_)
            ));
        } else {
            assert!(matches!(
                open(store.select_document_work(&candidates, &f.catalog, &f.policy(), &f.context()))[0].state,
                DocumentWorkState::Pending(_)
            ));
        }
        let termination = TerminatedInvocation {
            request_id: pending.request_id(), reserved: pending.reserved(),
            invocation: digest("synthetic document invocation"),
            started_at: at(3), deadline: at(63), ended_at: at(3),
            end: InvocationEnd::ProcessExited { code: 28 },
            evidence: b"Synthetic fixture only: owner observed finite document invocation exit.".to_vec(),
        };
        let reconciled = open(store.reconcile_terminated(
            &candidates[0].fetch, &termination, &f.catalog, &f.policy(), &f.context(), time(&f),
        ));
        assert_eq!(reconciled.prior_observation.is_some(), uncertain);
        assert!(reconciled.retry_not_before > at(3));
        let work = open(store.select_document_work(&candidates, &f.catalog, &f.policy(), &f.context()));
        assert_eq!(work[0].attempt, 0);
        assert_eq!(work[0].state, DocumentWorkState::Reconciled(reconciled.clone()));
        assert!(store.prepare(
            &candidates[0].plan, &candidates[0].retry, 0, 1, None,
            &f.catalog, &f.policy(), &f.context(), time(&f),
        ).is_err(), "reconciliation does not bypass backoff");
        drop(store);
        drop(ledger);
        drop(cas);

        let mut ledger = LedgerStore::open(path.join("ledger"), "local_testfs").unwrap();
        let mut cas = CasStore::open(path.join("cas")).unwrap();
        let mut store = GovernedCaptureStore::recover(&mut ledger, &mut cas, scope(), config(), at(900)).unwrap();
        let work = open(store.select_document_work(&candidates, &f.catalog, &f.policy(), &f.context()));
        assert_eq!(work[0].state, DocumentWorkState::Reconciled(reconciled.clone()));
        assert!(matches!(
            open(store.prepare(
                &candidates[0].plan, &candidates[0].fetch, 0, 0, None,
                &f.catalog, &f.policy(), &f.context(), time(&f),
            )),
            PrepareOutcome::Reconciled(old) if old == reconciled
        ));
        f.set_time(reconciled.retry_not_before.unix_seconds() - at(0).unix_seconds());
        let retry = dispatch(&mut store, &f, &candidates[0].plan, &candidates[0].retry, 0, 1);
        assert_ne!(retry.request_id(), pending.request_id());
        let work = open(store.select_document_work(&candidates, &f.catalog, &f.policy(), &f.context()));
        assert_eq!(work[0].attempt, 1);
        assert!(matches!(&work[0].state, DocumentWorkState::Pending(next) if next.request_id == retry.request_id()));
    }
}

#[test]
fn filing_document_replay_authenticates_rss_coordinates_original_bytes_and_each_conditional_observation() {
    let bytes = feed(&[item("10", 1, "Accepted")]);
    let mut f = fixture(&bytes, true);
    let path = scratch("document-replay");
    let mut ledger = LedgerStore::open(path.join("ledger"), "local_testfs").unwrap();
    let mut cas = CasStore::open(path.join("cas")).unwrap();
    let chunk = cas.chunk_path(hash(XBRL));
    let mut store = GovernedCaptureStore::recover(&mut ledger, &mut cas, scope(), config(), at(0)).unwrap();
    let (_, rss) = capture(&mut store, &f, &plan(&f, 1), &bytes);
    f.set_time(10);
    let feed_cut = CaptureCut { source: rss.committed, at: at(10) };
    let handle = rss.raw.unwrap();
    let replay = f.request().replay_open().unwrap();
    let source = open(store.read_raw_at(&handle, &replay, feed_cut, &f.catalog, &f.policy(), &f.context()));
    let snapshot = open(store.read_ecollection_at(&handle, &replay, feed_cut, &f.catalog, &f.policy(), &f.context()));
    let initial = document(&f, &snapshot);
    let req = dispatch(&mut store, &f, &initial.plan, &initial.fetch, 0, 0);
    let url = req.prepared().dispatch().endpoint().to_owned();
    let success = open(store.finish_response(&req, ReceivedResponse {
        endpoint: &url, status: 200, headers: &[("Content-Type", "application/xbrl+xml"), ("ETag", "\"filing-1\"")],
        body: XBRL, transfer_complete: true, retrieved_at: at(10),
    }, &f.catalog, &f.policy(), &f.context(), time(&f)));
    let original_cut = CaptureCut { source: success.committed, at: at(12) };
    f.set_time(12);
    let read = open(store.read_ecollection_document_at(&source, &initial, 0, None, original_cut,
        &f.catalog, &f.policy(), &f.context()));
    assert_eq!(read.filing_id(), "10");
    assert_eq!(read.cid(), "C000001");
    assert_eq!(read.descriptor(), &snapshot.items()[0].files[0]);
    assert_eq!(read.feed(), &handle);
    assert_eq!(read.document().bytes(), XBRL);
    assert_eq!(read.observation(), &success);
    assert_eq!(read.document().receipt(), &success);
    assert!(matches!(store.read_ecollection_document_at(&source, &initial, 0, None, feed_cut,
        &f.catalog, &f.policy(), &f.context()), Err(CaptureError::AvailabilityLookahead)));

    f.set_time(20);
    let next = document_generation(&f, &snapshot, 2, 0);
    let req = dispatch(&mut store, &f, &next.plan, &next.fetch, 0, 0);
    assert_eq!(req.prepared().headers().if_none_match(), Some("\"filing-1\""));
    let unchanged = open(store.finish_response(&req, ReceivedResponse {
        endpoint: &url, status: 304, headers: &[], body: b"", transfer_complete: true, retrieved_at: at(20),
    }, &f.catalog, &f.policy(), &f.context(), time(&f)));
    drop(store);
    let store = GovernedCaptureStore::recover(&mut ledger, &mut cas, scope(), config(), at(100)).unwrap();
    f.set_time(22);
    let later_cut = CaptureCut { source: unchanged.committed, at: at(22) };
    let read = open(store.read_ecollection_document_at(&source, &next, 0, None, later_cut,
        &f.catalog, &f.policy(), &f.context()));
    assert_eq!(read.document().receipt(), &success);
    assert_eq!(read.document().bytes(), XBRL);
    assert_eq!(read.observation().status, Some(304));
    assert_eq!(read.observation().committed, unchanged.committed);
    assert!(matches!(store.read_ecollection_document_at(&source, &next, 0, None, original_cut,
        &f.catalog, &f.policy(), &f.context()), Err(CaptureError::AvailabilityLookahead)));
    let exact_source = f.catalog.bind_source(KEY, f.sources[0].artifact_scope(),
        Digest::from_bytes(sha256_bytes(XBRL))).unwrap();
    let mut invalid_cut = later_cut;
    invalid_cut.source.digest = digest("unknown-source-head");
    for cut in [original_cut, later_cut, invalid_cut] {
        assert!(matches!(store.read_ecollection_document_at(&source, &next, 0, Some(exact_source.clone()),
            cut, &f.catalog, &f.policy(), &f.context()), Ok(Projected::NotFound)));
    }
    let mut original = initial;
    original.descriptor = snapshot.items()[0].files[1].locator.clone();
    assert!(matches!(store.read_ecollection_document_at(&source, &original, 0, None, later_cut,
        &f.catalog, &f.policy(), &f.context()), Err(CaptureError::Conflict(_))));
    std::fs::write(&chunk, b"damaged bytes").unwrap();
    assert!(matches!(store.read_ecollection_document_at(&source, &next, 0, None, later_cut,
        &f.catalog, &f.policy(), &f.context()), Err(CaptureError::Cas(_) | CaptureError::Integrity(_))));
    std::fs::write(&chunk, XBRL).unwrap();
    drop(store);
    drop(ledger);
    drop(cas);

    // Reload the actual source history after a grant renewal. Rebuilding the
    // request from the same RSS bytes pins the new policy for scheduling while
    // the historical download still names its original plan and response.
    f.set_time(40);
    f.spec.epoch += 1;
    f.refresh_disclosure(2);
    let mut ledger = LedgerStore::open(path.join("ledger"), "local_testfs").unwrap();
    let mut cas = CasStore::open(path.join("cas")).unwrap();
    let mut store = GovernedCaptureStore::recover(&mut ledger, &mut cas, scope(), config(), at(0)).unwrap();
    store.record_policy_fence(&f.catalog, &f.policy(), &f.context(), time(&f)).unwrap();
    let replay = f.request().replay_open().unwrap();
    let restored = open(store.read_raw_at(&handle, &replay, feed_cut, &f.catalog, &f.policy(), &f.context()));
    let snapshot = open(store.read_ecollection_at(&handle, &replay, feed_cut, &f.catalog, &f.policy(), &f.context()));
    let mut rebuilt = document_generation(&f, &snapshot, 2, 0);
    assert_ne!(rebuilt.plan.fingerprint(), unchanged.plan);
    let read = open(store.read_ecollection_document_at(&restored, &rebuilt, 0, None, later_cut,
        &f.catalog, &f.policy(), &f.context()));
    assert_eq!(read.observation(), &unchanged);
    assert_eq!(read.document().receipt(), &success);
    let html = document_generation(&f, &snapshot, 2, 1);
    rebuilt.fetch = html.fetch;
    assert!(matches!(store.read_ecollection_document_at(&restored, &rebuilt, 0, None, later_cut,
        &f.catalog, &f.policy(), &f.context()), Ok(Projected::NotFound)));
}
