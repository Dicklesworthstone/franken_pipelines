//! Actual CAS/ledger integration over synthetic .invalid source admissions.
//! These tests do not qualify a live source, transport, deployment or gate.
#![cfg(feature = "m0")]

#[path = "../../fpline-harvest/tests/source_common/mod.rs"]
mod source_common;

use std::{collections::{BTreeMap, BTreeSet}, fs, path::{Path, PathBuf}, sync::atomic::{AtomicU64, Ordering}, time::{SystemTime, UNIX_EPOCH}};
use fpline_claim::{EntitlementAccess, EntitlementGrant, Label, Projected, Restriction, RightsManifest};
use fpline_core::hash::hash;
use fpline_envelope::{ExitCode, JsonValue, json};
use fpline_harvest::{AcquisitionAction, ConditionalGet, HarvestCadence, HarvestPlan, HarvestPlanSpec, SourceOperation, SourceRequest,
    governor::{GovernorConfig, HostClass, HostConfig}, response::{ReceivedResponse, ResponseDisposition}};
use fpline_ledger::{ContextId, LedgerStore};
use fpline_object::CasStore;
use fpline_service::harvest_store::{CaptureDisposition, CaptureError, CaptureReceipt, CaptureScope, DurableRequest, GovernedCaptureStore, PrepareOutcome};
use fpline_service::{CallerSurface, ProcessRole, ServiceNode, ServiceRequest, ServiceRoleCap};
use fpline_time::{TimeEvidence, TimeInterval, TimeSource};
use source_common::{Fixture, at, digest, id, visible, world};

const BODY: &[u8] = b"day,value\r\n1,1.2500\r\n";
const HEADERS: &[(&str, &str)] = &[("Content-Type", "text/csv"), ("Content-Length", "21"), ("ETag", "W/\"csv-v1\"")];

fn scratch(label: &str) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    std::env::temp_dir().join(format!("fpline-durable-capture-{label}-{}-{}-{}", std::process::id(),
        SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos(), NEXT.fetch_add(1, Ordering::Relaxed)))
}
fn stores(path: &Path) -> (LedgerStore, CasStore) {
    (LedgerStore::open(path.join("ledger"), "local_testfs").unwrap(), CasStore::open(path.join("cas")).unwrap())
}
fn scope() -> CaptureScope {
    CaptureScope { world: world(), principal: id("reader"), producer: "source-writer".into(), code_revision: "capture-test".into(), stack_lock_digest: digest("test-stack") }
}
fn config() -> GovernorConfig {
    GovernorConfig::new(vec![HostConfig { host: "example.invalid".into(), class: HostClass::FederalBulk,
        initial_backoff_seconds: 2, maximum_backoff_seconds: 16 }], digest("durable-capture-test-budget")).unwrap()
}
fn grant_body(mut fixture: Fixture) -> Fixture {
    for permission in &mut fixture.spec.permissions { permission.rights.byte_objects.insert(hash(BODY)); }
    for grant in &mut fixture.current_rights { grant.byte_objects.insert(hash(BODY)); }
    fixture.refresh_disclosure(1); fixture
}
fn fixture() -> Fixture { grant_body(Fixture::one()) }
fn time(fixture: &Fixture) -> TimeEvidence { TimeEvidence::new(TimeSource::Ntp, fixture.viewer.at(), Some(1)).unwrap() }
fn plan(fixture: &Fixture) -> HarvestPlan { plan_with(fixture, HarvestCadence::EverySeconds(10), 1, vec![]) }
fn plan_with(fixture: &Fixture, cadence: HarvestCadence, generation: u64, extra: Vec<SourceRequest>) -> HarvestPlan {
    let mut requests = vec![fixture.request()]; requests.extend(extra);
    visible(HarvestPlan::prepare(HarvestPlanSpec { dataset: id("capture-fixture"), action: AcquisitionAction::Fetch,
        window: TimeInterval::new(at(0), at(3600)).unwrap(), cadence, coordinate: "2026-11-30".into(), generation,
        client: "fpline-source".into(), governor_config: config().fingerprint(), conditional_get: ConditionalGet::IfAvailable, requests },
        &fixture.catalog, &fixture.policy(), &fixture.context()))
}
fn dispatch(store: &mut GovernedCaptureStore<'_>, fixture: &Fixture, plan: &HarvestPlan, slot: u64) -> DurableRequest {
    match store.prepare(plan, &fixture.request(), slot, 0, None, &fixture.catalog, &fixture.policy(), &fixture.context(), time(fixture)).unwrap() {
        Projected::Visible(PrepareOutcome::Dispatch(request)) => request, other => panic!("expected new durable dispatch, got {other:?}"),
    }
}
fn accept(store: &mut GovernedCaptureStore<'_>, fixture: &Fixture, request: &DurableRequest) -> CaptureReceipt {
    match store.finish_response(request, ReceivedResponse { endpoint: &fixture.endpoint(), status: 200, headers: HEADERS,
        body: BODY, transfer_complete: true, retrieved_at: fixture.viewer.at() }, &fixture.catalog, &fixture.policy(), &fixture.context(), time(fixture)).unwrap() {
        Projected::Visible(receipt) => receipt, other => panic!("expected committed receipt, got {other:?}"),
    }
}
fn replay(fixture: &Fixture) -> Fixture { let mut result = fixture.clone(); result.set_operation(SourceOperation::ReplayOpen); result }

#[test]
fn archive_selection_spends_once_and_original_bytes_survive_recovery() {
    use fpline_harvest::{OwnerDecisionScope, archive::{DuePage, Purpose}, governor::PipelineDay};
    let path = scratch("archive");
    let mut f = grant_body(Fixture::many(&["ebb.gtn"]));
    let owner = f.decision("odr_test_068", OwnerDecisionScope::Archive {
        source_key: "ebb.gtn".into(), operator: id("operator"), dataset: id("archive"),
        endpoint: f.endpoint(), actions: BTreeSet::from([AcquisitionAction::Fetch]),
    });
    f.spec.owner_decisions.push(owner);
    let governor = GovernorConfig::new(vec![HostConfig { host: "example.invalid".into(), class: HostClass::Ebb,
        initial_backoff_seconds: 2, maximum_backoff_seconds: 16 }], digest("archive-capture")).unwrap();
    let request = f.request();
    let plan = visible(HarvestPlan::prepare(HarvestPlanSpec {
        dataset: id("archive"), action: AcquisitionAction::Fetch,
        window: TimeInterval::new(at(0), at(3600)).unwrap(), cadence: HarvestCadence::EverySeconds(10),
        coordinate: "2026-11-30".into(), generation: 1, client: "fpline-source".into(),
        governor_config: governor.fingerprint(), conditional_get: ConditionalGet::Disabled, requests: vec![request.clone()],
    }, &f.catalog, &f.policy(), &f.context()));
    let day = PipelineDay { pipeline: "operator".into(), calendar: digest("gas"),
        interval: TimeInterval::new(at(0), at(86400)).unwrap() };
    let pages = [DuePage { plan: &plan, request: &request, slot: 0, attempt: 0, day: &day,
        purpose: Purpose::Forward, expires: Some((at(30), digest("notice expiry"))) }];
    let (mut ledger, mut cas) = stores(&path);
    let mut store = GovernedCaptureStore::recover(&mut ledger, &mut cas, scope(), governor.clone(), at(0)).unwrap();
    let Projected::Visible(turn) = store.prepare_archive(&pages, &f.catalog, &f.policy(), &f.context(), time(&f)).unwrap()
        else { panic!("authorized archive turn was hidden") };
    let Some(PrepareOutcome::Dispatch(reservation)) = turn.outcome else { panic!("missing reservation") };
    assert_eq!(reservation.request_id(), plan.request_id(0, 0).unwrap());
    let receipt = accept(&mut store, &f, &reservation);
    let handle = receipt.raw.clone().unwrap();
    drop(store);
    drop(ledger);
    drop(cas);
    let (mut ledger, mut cas) = stores(&path);
    let mut store = GovernedCaptureStore::recover(&mut ledger, &mut cas, scope(), governor, at(90)).unwrap();
    let Projected::Visible(repeated) = store.prepare_archive(&pages, &f.catalog, &f.policy(), &f.context(), time(&f)).unwrap()
        else { panic!("recovered archive turn was hidden") };
    assert!(repeated.outcome.is_none());
    assert!(repeated.expired.is_empty());
    let read = replay(&f);
    let Projected::Visible(raw) = store.read_raw(&handle, &read.request(), &read.catalog, &read.policy(), &read.context()).unwrap()
        else { panic!("original archive bytes hidden") };
    assert_eq!(raw.bytes(), BODY);
    assert_eq!(raw.metadata().request_id, reservation.request_id());
    assert_eq!(raw.metadata().retrieved_at, at(0));
    drop(store);
    assert_eq!(ledger.head(ContextId::CellSrc).seq, 2);
}

#[test]
fn accepted_capture_reopens_with_exact_bytes_and_committed_conditional_validators() {
    let path = scratch("roundtrip");
    let mut fixture = fixture(); let plan = plan(&fixture);
    let (mut ledger, mut cas) = stores(&path);
    let mut store = GovernedCaptureStore::recover(&mut ledger, &mut cas, scope(), config(), at(0)).unwrap();
    let request = dispatch(&mut store, &fixture, &plan, 0);
    assert_eq!(request.reserved().seq, 1);
    assert_eq!(request.prepared().headers().if_none_match(), None);
    let receipt = accept(&mut store, &fixture, &request);
    assert_eq!(receipt.committed.seq, 2);
    assert_eq!(receipt.disposition, CaptureDisposition::Response(ResponseDisposition::Candidate));
    let handle = receipt.raw.clone().unwrap();
    // Exact response replay returns its original durable receipt, not a second
    // completion, CAS capture or spent request.
    assert_eq!(accept(&mut store, &fixture, &request), receipt);
    drop(store); assert_eq!(ledger.head(ContextId::CellSrc).seq, 2);
    let batches = ledger.batches_for(ContextId::CellSrc);
    assert_eq!(batches[0].deltas.len(), 3);
    assert_eq!(batches[1].deltas.len(), 4);
    assert!(batches.iter().flat_map(|b| &b.deltas).all(|d| d.cas_root.is_some()));
    drop(ledger); drop(cas);

    let (mut ledger, mut cas) = stores(&path);
    let mut store = GovernedCaptureStore::recover(&mut ledger, &mut cas, scope(), config(), at(600)).unwrap();
    let read = replay(&fixture);
    let Projected::Visible(raw) = store.read_raw(&handle, &read.request(), &read.catalog, &read.policy(), &read.context()).unwrap()
        else { panic!("committed raw must be readable under current replay rights"); };
    assert_eq!(raw.bytes(), BODY);
    assert_eq!(raw.metadata().retrieved_at, at(0));
    assert_eq!(raw.metadata().request_id, request.request_id());
    assert_eq!(raw.receipt(), &receipt);
    fixture.set_time(10);
    let conditional = dispatch(&mut store, &fixture, &plan, 1);
    assert_eq!(conditional.prepared().headers().if_none_match(), Some("W/\"csv-v1\""));
    let Projected::Visible(unchanged) = store.finish_response(&conditional, ReceivedResponse { endpoint: &fixture.endpoint(),
        status: 304, headers: &[("ETag", "W/\"csv-v1\"")], body: b"", transfer_complete: true, retrieved_at: at(10) },
        &fixture.catalog, &fixture.policy(), &fixture.context(), time(&fixture)).unwrap() else { panic!("304 receipt hidden"); };
    assert_eq!(unchanged.disposition, CaptureDisposition::Response(ResponseDisposition::NotModified));
    assert_eq!(unchanged.raw, Some(handle.clone()));
    drop(store); assert_eq!(ledger.head(ContextId::CellSrc).seq, 4);
    assert!(!ledger.batches_for(ContextId::CellSrc)[3].deltas.iter().any(|d| d.kind == "harvest.store.raw"));
    drop(ledger); drop(cas);
    let (mut ledger, mut cas) = stores(&path);
    let store = GovernedCaptureStore::recover(&mut ledger, &mut cas, scope(), config(), at(900)).unwrap();
    let read = replay(&fixture);
    let Projected::Visible(raw) = store.read_raw(&handle, &read.request(), &read.catalog, &read.policy(), &read.context()).unwrap() else { panic!("raw missing after conditional recovery"); };
    assert_eq!(raw.bytes(), BODY); assert_eq!(raw.metadata().retrieved_at, at(0));
}

#[test]
fn crashed_pending_attempt_is_not_redispatched_or_reset_by_another_scope() {
    let path = scratch("pending"); let mut fixture = fixture(); let plan = plan(&fixture);
    let (mut ledger, mut cas) = stores(&path);
    let mut store = GovernedCaptureStore::recover(&mut ledger, &mut cas, scope(), config(), at(0)).unwrap();
    let request = dispatch(&mut store, &fixture, &plan, 0); let reserved = request.reserved();
    drop(request); drop(store); drop(ledger); drop(cas);
    let (mut ledger, mut cas) = stores(&path);
    for change in ["principal", "world", "producer", "config"] {
        let mut wrong = scope(); let mut budget = config();
        match change {
            "principal" => wrong.principal = id("another-reader"),
            "world" => wrong.world = fpline_core::WorldId::parse("shp.other").unwrap(),
            "producer" => wrong.producer = "another-writer".into(),
            "config" => budget = GovernorConfig::new(vec![HostConfig { host: "example.invalid".into(), class: HostClass::FederalBulk,
                initial_backoff_seconds: 2, maximum_backoff_seconds: 16 }], digest("another-seed")).unwrap(),
            _ => unreachable!(),
        }
        assert!(matches!(GovernedCaptureStore::recover(&mut ledger, &mut cas, wrong, budget, at(100)), Err(CaptureError::ScopeMismatch)));
    }
    let mut store = GovernedCaptureStore::recover(&mut ledger, &mut cas, scope(), config(), at(100)).unwrap();
    fixture.set_time(10);
    match store.prepare(&plan, &fixture.request(), 0, 0, None, &fixture.catalog, &fixture.policy(), &fixture.context(), time(&fixture)).unwrap() {
        Projected::Visible(PrepareOutcome::Pending(pending)) => assert_eq!(pending.reserved, reserved), other => panic!("crashed attempt redispatched: {other:?}"),
    }
    assert!(store.prepare(&plan, &fixture.request(), 1, 0, None, &fixture.catalog, &fixture.policy(), &fixture.context(), time(&fixture)).is_err());
    drop(store); assert_eq!(ledger.head(ContextId::CellSrc).seq, 1);
}

#[test]
fn malformed_or_foreign_response_is_durable_uncertainty_not_success_or_refund() {
    for fault in ["foreign-endpoint", "invalid-retry-after"] {
        let path = scratch(fault); let mut fixture = fixture();
        let mut retry_spec = fixture.request_spec.clone(); retry_spec.action = Some(AcquisitionAction::Retry);
        let retry = SourceRequest::new(retry_spec).unwrap();
        let plan = plan_with(&fixture, HarvestCadence::EverySeconds(10), 1, vec![retry.clone()]);
        let (mut ledger, mut cas) = stores(&path);
        let mut store = GovernedCaptureStore::recover(&mut ledger, &mut cas, scope(), config(), at(0)).unwrap();
        let request = dispatch(&mut store, &fixture, &plan, 0);
        let endpoint = if fault == "foreign-endpoint" { "https://foreign.invalid/data".into() } else { fixture.endpoint() };
        let headers: &[(&str, &str)] = if fault == "invalid-retry-after" { &[("Retry-After", "unknown-delay")] } else { HEADERS };
        let Projected::Visible(receipt) = store.finish_response(&request, ReceivedResponse { endpoint: &endpoint, status: 429, headers,
            body: BODY, transfer_complete: true, retrieved_at: at(0) }, &fixture.catalog, &fixture.policy(), &fixture.context(), time(&fixture)).unwrap()
            else { panic!("actual uncertainty must have a guarded durable receipt"); };
        assert_eq!(receipt.disposition, CaptureDisposition::Uncertain);
        assert!(receipt.raw.is_none()); assert!(receipt.observation.is_none());
        assert!(matches!(store.finish_response(&request, ReceivedResponse { endpoint: &fixture.endpoint(), status: 200,
            headers: HEADERS, body: BODY, transfer_complete: true, retrieved_at: at(0) }, &fixture.catalog, &fixture.policy(),
            &fixture.context(), time(&fixture)), Err(CaptureError::Conflict(_))));
        drop(store); assert_eq!(ledger.head(ContextId::CellSrc).seq, 2); drop(ledger); drop(cas);
        let (mut ledger, mut cas) = stores(&path);
        let mut store = GovernedCaptureStore::recover(&mut ledger, &mut cas, scope(), config(), at(100)).unwrap();
        fixture.set_time(100);
        match store.prepare(&plan, &fixture.request(), 0, 0, None, &fixture.catalog, &fixture.policy(), &fixture.context(), time(&fixture)).unwrap() {
            Projected::Visible(PrepareOutcome::Recorded(replayed)) => assert_eq!(replayed, receipt), other => panic!("uncertainty did not replay: {other:?}"),
        }
        assert!(store.prepare(&plan, &retry, 0, 1, None, &fixture.catalog, &fixture.policy(), &fixture.context(), time(&fixture)).is_err());
        assert!(store.prepare(&plan, &fixture.request(), 1, 0, None, &fixture.catalog, &fixture.policy(), &fixture.context(), time(&fixture)).is_err());
        drop(store); assert_eq!(ledger.head(ContextId::CellSrc).seq, 2);
    }
}

#[test]
fn retry_follows_its_actual_committed_failure_and_plan_generation_cannot_change() {
    let path = scratch("retry"); let mut fixture = fixture();
    let mut retry_spec = fixture.request_spec.clone(); retry_spec.action = Some(AcquisitionAction::Retry);
    let retry = SourceRequest::new(retry_spec).unwrap();
    let plan = plan_with(&fixture, HarvestCadence::EverySeconds(10), 1, vec![retry.clone()]);
    let (mut ledger, mut cas) = stores(&path);
    let mut store = GovernedCaptureStore::recover(&mut ledger, &mut cas, scope(), config(), at(0)).unwrap();
    let request = dispatch(&mut store, &fixture, &plan, 0);
    let Projected::Visible(failed) = store.finish_failure(&request, at(0), &fixture.catalog, &fixture.policy(), &fixture.context(), time(&fixture)).unwrap()
        else { panic!("failure receipt missing"); };
    assert!(failed.raw.is_none()); drop(store); drop(ledger); drop(cas);
    fixture.set_time(100);
    let changed = plan_with(&fixture, HarvestCadence::EverySeconds(20), 1, vec![retry.clone()]);
    let (mut ledger, mut cas) = stores(&path);
    let mut store = GovernedCaptureStore::recover(&mut ledger, &mut cas, scope(), config(), at(100)).unwrap();
    assert!(matches!(store.prepare(&changed, &fixture.request(), 1, 0, None, &fixture.catalog, &fixture.policy(), &fixture.context(), time(&fixture)), Err(CaptureError::Conflict(_))));
    let Projected::Visible(PrepareOutcome::Dispatch(retried)) = store.prepare(&plan, &retry, 0, 1, None,
        &fixture.catalog, &fixture.policy(), &fixture.context(), time(&fixture)).unwrap() else { panic!("committed failure cannot be retried"); };
    let receipt = accept(&mut store, &fixture, &retried); assert!(receipt.raw.is_some());
    assert_ne!(receipt.request_id, failed.request_id);
}

#[test]
fn current_replay_rights_and_retained_labels_guard_raw_bytes_and_validator_reuse() {
    let path = scratch("rights"); let fixture = fixture(); let original = fixture.clone(); let plan = plan(&fixture);
    let (mut ledger, mut cas) = stores(&path);
    let mut store = GovernedCaptureStore::recover(&mut ledger, &mut cas, scope(), config(), at(0)).unwrap();
    let request = dispatch(&mut store, &fixture, &plan, 0); let handle = accept(&mut store, &fixture, &request).raw.unwrap();
    let mut revoked = fixture.clone(); revoked.set_time(10);
    revoked.spec.epoch += 1;
    revoked.spec.permissions.retain(|p| p.operation != SourceOperation::ReplayOpen);
    let current_plan = plan_with(&revoked, HarvestCadence::EverySeconds(10), 2, vec![]);
    let read = replay(&revoked);
    assert!(store.read_raw(&handle, &read.request(), &read.catalog, &read.policy(), &read.context()).is_err());
    // The current Acquire request still prepares, but retained bytes cannot
    // supply a conditional header without their independently current replay grant.
    assert!(store.prepare(&current_plan, &revoked.request(), 1, 0, None, &revoked.catalog, &revoked.policy(), &revoked.context(), time(&revoked)).is_err());
    store.record_policy_fence(&revoked.catalog, &revoked.policy(), &revoked.context(), time(&revoked)).unwrap();
    let stale = replay(&original);
    assert!(matches!(store.read_raw(&handle, &stale.request(), &stale.catalog, &stale.policy(), &stale.context()), Err(CaptureError::Conflict(_))));
    drop(store); drop(ledger); drop(cas);
    let (mut ledger, mut cas) = stores(&path);
    let store = GovernedCaptureStore::recover(&mut ledger, &mut cas, scope(), config(), at(100)).unwrap();
    assert!(matches!(store.read_raw(&handle, &stale.request(), &stale.catalog, &stale.policy(), &stale.context()), Err(CaptureError::Conflict(_))));
}

#[test]
fn identical_bytes_keep_distinct_source_provenance_and_restrictions() {
    let path = scratch("same-bytes"); let mut common = grant_body(Fixture::many(&["fixture.one", "fixture.two"]));
    let internal = Label::new([Restriction::Internal]).unwrap();
    common.spec.states.iter_mut().find(|s| s.source_key == "fixture.two").unwrap().label = internal.clone();
    common.entitlements.push(EntitlementGrant { id: id("internal-reader"), principal: id("reader"), world: world(), compartments: internal,
        purposes: BTreeSet::from([id("analysis")]), access: EntitlementAccess::Content, validity: source_common::validity() });
    common.refresh_disclosure(2);
    let select = |index: usize| {
        let mut fixture = common.clone(); let source = fixture.sources[index].clone();
        fixture.request_spec.primary = source.clone(); fixture.request_spec.inputs.clear();
        fixture.request_spec.material_rights = RightsManifest::new([source.rights()]).unwrap();
        fixture.usage.sources.retain(|key, _| *key == source.rights()); fixture
    };
    let first = select(0); let second = select(1);
    let first_plan = plan(&first); let second_plan = plan(&second);
    let (mut ledger, mut cas) = stores(&path);
    let mut store = GovernedCaptureStore::recover(&mut ledger, &mut cas, scope(), config(), at(0)).unwrap();
    let a = dispatch(&mut store, &first, &first_plan, 0); let a = accept(&mut store, &first, &a).raw.unwrap();
    let b = dispatch(&mut store, &second, &second_plan, 0); let b = accept(&mut store, &second, &b).raw.unwrap();
    assert_eq!(a.source_sha256, b.source_sha256); assert_eq!(a.cas_root, b.cas_root); assert_ne!(a.request_id, b.request_id);
    let first_read = replay(&first);
    assert!(matches!(store.read_raw(&b, &first_read.request(), &first_read.catalog, &first_read.policy(), &first_read.context()).unwrap(), Projected::NotFound));
    drop(store); drop(ledger); drop(cas);
    let (mut ledger, mut cas) = stores(&path);
    let store = GovernedCaptureStore::recover(&mut ledger, &mut cas, scope(), config(), at(100)).unwrap();
    let mut allowed = replay(&first); allowed.entitlements.clear(); allowed.refresh_disclosure(3);
    assert!(matches!(store.read_raw(&a, &allowed.request(), &allowed.catalog, &allowed.policy(), &allowed.context()).unwrap(), Projected::Visible(_)));
    let mut hidden = replay(&second); hidden.entitlements.clear(); hidden.refresh_disclosure(3);
    assert!(matches!(store.read_raw(&b, &hidden.request(), &hidden.catalog, &hidden.policy(), &hidden.context()).unwrap(), Projected::NotFound));
}

#[test]
fn missing_raw_or_checkpoint_evidence_refuses_recovery_and_validator_dispatch() {
    for damage in ["raw", "checkpoint"] {
        let path = scratch(damage); let mut fixture = fixture(); let plan = plan(&fixture);
        let (mut ledger, mut cas) = stores(&path);
        let mut store = GovernedCaptureStore::recover(&mut ledger, &mut cas, scope(), config(), at(0)).unwrap();
        let request = dispatch(&mut store, &fixture, &plan, 0); let raw = accept(&mut store, &fixture, &request).raw.unwrap();
        drop(store);
        let root = if damage == "raw" { raw.cas_root } else {
            ledger.batches_for(ContextId::CellSrc)[0].deltas.iter().find(|d| d.kind == "harvest.store.governor.after").unwrap().cas_root.unwrap()
        };
        let manifest_path = cas.root_path(root);
        fs::rename(&manifest_path, manifest_path.with_extension("withheld")).unwrap();
        assert!(GovernedCaptureStore::recover(&mut ledger, &mut cas, scope(), config(), at(100)).is_err());
        // Restore solely to test the live retained-object read boundary.
        fs::rename(manifest_path.with_extension("withheld"), &manifest_path).unwrap();
        let mut store = GovernedCaptureStore::recover(&mut ledger, &mut cas, scope(), config(), at(100)).unwrap();
        fs::rename(&manifest_path, manifest_path.with_extension("withheld-again")).unwrap();
        if damage == "raw" {
            fixture.set_time(10);
            assert!(store.prepare(&plan, &fixture.request(), 1, 0, None, &fixture.catalog, &fixture.policy(), &fixture.context(), time(&fixture)).is_err());
            let read = replay(&fixture);
            assert!(store.read_raw(&raw, &read.request(), &read.catalog, &read.policy(), &read.context()).is_err());
        }
        drop(store); assert_eq!(ledger.head(ContextId::CellSrc).seq, 2);
    }
}

#[test]
fn failed_ledger_publication_never_hands_out_a_dispatch_or_capture_receipt() {
    for phase in ["reservation", "completion"] {
        let path = scratch(phase); let fixture = fixture(); let plan = plan(&fixture);
        let (mut ledger, mut cas) = stores(&path);
        let context_dir = ledger.context_dir(ContextId::CellSrc);
        let saved = context_dir.with_extension("retained-directory");
        let blocker = context_dir.with_extension("retained-blocker");
        let mut store = GovernedCaptureStore::recover(&mut ledger, &mut cas, scope(), config(), at(0)).unwrap();
        let request = (phase == "completion").then(|| dispatch(&mut store, &fixture, &plan, 0));
        // This is the real durable filesystem. Withhold the owned test context
        // directory and put a non-directory at its path to fail publication.
        fs::create_dir_all(&context_dir).unwrap(); fs::rename(&context_dir, &saved).unwrap();
        fs::write(&context_dir, b"intentional capture publication obstruction").unwrap();
        if let Some(request) = &request {
            assert!(matches!(store.finish_response(request, ReceivedResponse { endpoint: &fixture.endpoint(), status: 200,
                headers: HEADERS, body: BODY, transfer_complete: true, retrieved_at: at(0) },
                &fixture.catalog, &fixture.policy(), &fixture.context(), time(&fixture)), Err(CaptureError::Ledger(_))));
        } else {
            assert!(matches!(store.prepare(&plan, &fixture.request(), 0, 0, None,
                &fixture.catalog, &fixture.policy(), &fixture.context(), time(&fixture)), Err(CaptureError::Ledger(_))));
        }
        assert!(matches!(store.prepare(&plan, &fixture.request(), 0, 0, None,
            &fixture.catalog, &fixture.policy(), &fixture.context(), time(&fixture)), Err(CaptureError::Stopped)));
        drop(store);
        assert_eq!(ledger.head(ContextId::CellSrc).seq, u64::from(phase == "completion"));
        fs::rename(&context_dir, &blocker).unwrap(); fs::rename(&saved, &context_dir).unwrap();
        drop(ledger); drop(cas);
        let (mut ledger, mut cas) = stores(&path);
        let mut store = GovernedCaptureStore::recover(&mut ledger, &mut cas, scope(), config(), at(0)).unwrap();
        let result = store.prepare(&plan, &fixture.request(), 0, 0, None, &fixture.catalog, &fixture.policy(), &fixture.context(), time(&fixture)).unwrap();
        match (phase, result) {
            ("reservation", Projected::Visible(PrepareOutcome::Dispatch(_))) => {},
            ("completion", Projected::Visible(PrepareOutcome::Pending(_))) => {},
            (_, other) => panic!("publication failure invented a durable receipt: {other:?}"),
        }
    }
}

#[test]
fn recovery_refuses_stronger_raw_metadata_when_its_read_guard_would_be_weaker() {
    let path = scratch("retained-label"); let fixture = fixture(); let plan = plan(&fixture);
    let (mut ledger, mut cas) = stores(&path);
    let mut store = GovernedCaptureStore::recover(&mut ledger, &mut cas, scope(), config(), at(0)).unwrap();
    let request = dispatch(&mut store, &fixture, &plan, 0); accept(&mut store, &fixture, &request); drop(store);
    let batches = ledger.batches_for(ContextId::CellSrc).to_vec();
    let mut altered = batches[1].deltas.clone();
    let event = altered.iter_mut().find(|d| d.kind == "harvest.store.event").unwrap();
    let mut value = json::parse(&event.payload).unwrap();
    fn set(value: &mut JsonValue, path: &[&str], replacement: JsonValue) {
        if let Some((key, rest)) = path.split_first() {
            let JsonValue::Object(map) = value else { panic!("fixture object missing"); };
            set(map.get_mut(*key).unwrap(), rest, replacement);
        } else { *value = replacement; }
    }
    let internal = JsonValue::Array(vec![JsonValue::Object(BTreeMap::from([
        ("kind".into(), JsonValue::string("internal")), ("scope".into(), JsonValue::Null),
    ]))]);
    set(&mut value, &["record", "raw", "metadata", "label"], internal.clone());
    set(&mut value, &["record", "representation", "raw", "label"], internal.clone());
    set(&mut value, &["record", "representation", "label"], internal);
    event.payload = json::encode(&value).unwrap();
    event.cas_root = Some(cas.put_bytes(&event.payload).unwrap().0.root);
    // Re-encode an internally inconsistent committed history through the real
    // authority and CAS APIs. The raw hash and governor checkpoints still agree.
    let mut invalid = LedgerStore::open(path.join("inconsistent-ledger"), "local_testfs").unwrap();
    for (index, batch) in batches.iter().enumerate() {
        invalid.append_batch(batch.context, batch.batch_id.clone(), batch.producer.clone(), batch.code_rev.clone(), batch.stack_lock_digest,
            batch.durability, if index == 0 { batch.deltas.clone() } else { altered.clone() }, batch.witnesses.clone(), Some(batch.record_time)).unwrap();
    }
    assert!(matches!(GovernedCaptureStore::recover(&mut invalid, &mut cas, scope(), config(), at(100)), Err(CaptureError::Integrity(_))));
}

fn served_source_seq(node: &mut ServiceNode) -> (String, JsonValue) {
    let credential = node.sessions_mut().issue("capture-reader", BTreeSet::from([ServiceRoleCap::PublicRead, ServiceRoleCap::OperatorRead]),
        CallerSurface::InteractiveHuman, "fplined", 501);
    let reply = node.dispatch(ServiceRequest { credential, peer_uid: 501, audience: "fplined".into(), verb: "anchor.show".into(),
        args: BTreeMap::new(), idempotency_key: None });
    assert_eq!(reply.exit, ExitCode::Ok, "{}", reply.human);
    (reply.envelope.anchor().unwrap().into(), reply.envelope.data()["clear_heads"].get(ContextId::CellSrc.as_str()).unwrap().clone())
}

#[test]
fn harvester_node_uses_its_existing_writer_and_publishes_capture_anchor() {
    let path = scratch("service-owner"); let fixture = fixture(); let plan = plan(&fixture);
    let mut node = ServiceNode::open(ProcessRole::Harvester, &path, world(), [53; 32], None).unwrap();
    let before = served_source_seq(&mut node);
    assert_eq!(before.1, JsonValue::unsigned(0));
    let receipt = node.with_governed_capture(id("reader"), config(), at(0), |store| {
        let request = dispatch(store, &fixture, &plan, 0);
        Ok(accept(store, &fixture, &request))
    }).unwrap();
    assert_eq!(node.ledger().head(ContextId::CellSrc).seq, 2);
    assert_eq!(node.cas().get_verified(receipt.raw.as_ref().unwrap().cas_root).unwrap().1, BODY);
    let after = served_source_seq(&mut node); assert_ne!(after.0, before.0); assert_eq!(after.1, JsonValue::unsigned(2));
    // A second invocation borrows the same owner; it returns the original
    // receipt and cannot mint a second writer, reservation or raw capture.
    node.with_governed_capture(id("reader"), config(), at(600), |store| {
        match store.prepare(&plan, &fixture.request(), 0, 0, None, &fixture.catalog, &fixture.policy(), &fixture.context(), time(&fixture))? {
            Projected::Visible(PrepareOutcome::Recorded(old)) => assert_eq!(old, receipt), other => panic!("node replay changed: {other:?}"),
        }
        Ok(())
    }).unwrap();
    assert_eq!(node.ledger().head(ContextId::CellSrc).seq, 2);
    drop(node);
    let mut node = ServiceNode::open(ProcessRole::Harvester, &path, world(), [53; 32], None).unwrap();
    let read = replay(&fixture);
    node.with_governed_capture(id("reader"), config(), at(600), |store| {
        let Projected::Visible(raw) = store.read_raw(receipt.raw.as_ref().unwrap(), &read.request(), &read.catalog, &read.policy(), &read.context())?
            else { panic!("node lost committed raw on restart"); };
        assert_eq!(raw.bytes(), BODY); Ok(())
    }).unwrap();
    let mut next = fixture.clone(); next.set_time(10);
    let result: Result<(), CaptureError> = node.with_governed_capture(id("reader"), config(), at(0), |store| {
        let _reserved = dispatch(store, &next, &plan, 1);
        Err(CaptureError::Invalid("caller stopped after committing its reservation"))
    });
    assert!(matches!(result, Err(CaptureError::Invalid(_))));
    assert_eq!(node.ledger().head(ContextId::CellSrc).seq, 3);
    assert_eq!(served_source_seq(&mut node).1, JsonValue::unsigned(3));
    let daemon_path = scratch("daemon-no-capture");
    let mut daemon = ServiceNode::open(ProcessRole::Daemon, &daemon_path, world(), [54; 32], None).unwrap();
    let mut called = false;
    assert!(daemon.with_governed_capture(id("reader"), config(), at(0), |_| { called = true; Ok(()) }).is_err());
    assert!(!called); assert_eq!(daemon.ledger().head(ContextId::CellSrc).seq, 0);
}
