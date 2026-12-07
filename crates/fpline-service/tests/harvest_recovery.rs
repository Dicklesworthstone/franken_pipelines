//! Real CAS/ledger/governor recovery over explicitly synthetic source-owner
//! admissions and termination receipts. No live transport or gate is qualified.
#![cfg(feature = "m0")]

#[path = "../../fpline-harvest/tests/source_common/mod.rs"]
mod source_common;

use std::{collections::{BTreeMap, BTreeSet}, fs, path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering}, time::{SystemTime, UNIX_EPOCH}};
use fpline_claim::{EntitlementAccess, EntitlementGrant, Label, Projected, Restriction};
use fpline_core::{Digest, hash::hash};
use fpline_harvest::{AcquisitionAction, ConditionalGet, HarvestCadence, HarvestPlan, HarvestPlanSpec, SourceRequest,
    governor::{Governor, GovernorConfig, HostClass, HostConfig}, response::ReceivedResponse};
use fpline_ledger::{ContextId, ContextRef, DeltaRecord, HeadWitness, LedgerStore};
use fpline_object::CasStore;
use fpline_runtime::storage::DurabilityClass;
use fpline_service::harvest_store::{CaptureDisposition, CaptureError, CaptureScope, DurableRequest,
    GovernedCaptureStore, InvocationEnd, MAX_TERMINATION_EVIDENCE_BYTES, PrepareOutcome,
    ReconciledCapture, TerminatedInvocation};
use fpline_time::{Instant, TimeEvidence, TimeInterval, TimeSource};
use source_common::{Fixture, at, digest, id, visible, world};

fn scratch(label: &str) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    std::env::temp_dir().join(format!("fpline-capture-recovery-{label}-{}-{}-{}", std::process::id(),
        SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos(), NEXT.fetch_add(1, Ordering::Relaxed)))
}
fn stores(path: &Path) -> (LedgerStore, CasStore) {
    (LedgerStore::open(path.join("ledger"), "local_testfs").unwrap(), CasStore::open(path.join("cas")).unwrap())
}
fn scope() -> CaptureScope {
    CaptureScope { world: world(), principal: id("reader"), producer: "source-writer".into(),
        code_revision: "recovery-test".into(), stack_lock_digest: digest("test-stack") }
}
fn config() -> GovernorConfig {
    GovernorConfig::new(vec![HostConfig { host: "example.invalid".into(), class: HostClass::FederalBulk,
        initial_backoff_seconds: 2, maximum_backoff_seconds: 16 }], digest("termination-budget")).unwrap()
}
fn time(fixture: &Fixture) -> TimeEvidence { TimeEvidence::new(TimeSource::Ntp, fixture.viewer.at(), Some(1)).unwrap() }
fn plan(fixture: &Fixture) -> (HarvestPlan, SourceRequest) {
    let mut retry = fixture.request_spec.clone(); retry.action = Some(AcquisitionAction::Retry);
    let retry = SourceRequest::new(retry).unwrap();
    let plan = visible(HarvestPlan::prepare(HarvestPlanSpec {
        dataset: id("recovery-fixture"), action: AcquisitionAction::Fetch,
        window: TimeInterval::new(at(0), at(3600)).unwrap(), cadence: HarvestCadence::EverySeconds(10),
        coordinate: "2026-11-30".into(), generation: 1, client: "fpline-source".into(),
        governor_config: config().fingerprint(), conditional_get: ConditionalGet::IfAvailable,
        requests: vec![fixture.request(), retry.clone()],
    }, &fixture.catalog, &fixture.policy(), &fixture.context()));
    (plan, retry)
}
fn dispatch(store: &mut GovernedCaptureStore<'_>, fixture: &Fixture, plan: &HarvestPlan) -> DurableRequest {
    match store.prepare(plan, &fixture.request(), 0, 0, None, &fixture.catalog, &fixture.policy(), &fixture.context(), time(fixture)).unwrap() {
        Projected::Visible(PrepareOutcome::Dispatch(request)) => request, other => panic!("expected dispatch: {other:?}"),
    }
}
fn terminated(request_id: Digest, reserved: ContextRef, ended_at: Instant) -> TerminatedInvocation {
    TerminatedInvocation { request_id, reserved, invocation: digest("synthetic finite client invocation"),
        started_at: at(0), deadline: at(60), ended_at, end: InvocationEnd::ProcessExited { code: 28 },
        evidence: format!("Synthetic owner receipt only: invocation ended; request={request_id}; reservation={}; no live HTTP.\n", reserved.digest).into_bytes() }
}
fn reconcile(store: &mut GovernedCaptureStore<'_>, fixture: &Fixture, report: &TerminatedInvocation) -> ReconciledCapture {
    match store.reconcile_terminated(&fixture.request(), report, &fixture.catalog, &fixture.policy(), &fixture.context(), time(fixture)).unwrap() {
        Projected::Visible(receipt) => receipt, other => panic!("expected reconciled owner receipt: {other:?}"),
    }
}
fn governor(ledger: &LedgerStore, cas: &CasStore) -> Governor {
    let delta = ledger.batches_for(ContextId::CellSrc).last().unwrap().deltas.iter()
        .find(|delta| delta.kind == "harvest.store.governor.after").unwrap();
    Governor::restore(config(), &cas.get_verified(delta.cas_root.unwrap()).unwrap().1).unwrap()
}
fn inventory(root: &Path) -> BTreeMap<PathBuf, Digest> {
    fn walk(root: &Path, out: &mut BTreeMap<PathBuf, Digest>) {
        for entry in fs::read_dir(root).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() { walk(&path, out); } else { out.insert(path.clone(), hash(&fs::read(path).unwrap())); }
        }
    }
    let mut result = BTreeMap::new(); walk(root, &mut result); result
}

#[test]
fn crashed_attempt_requires_retained_termination_and_retries_only_after_backoff() {
    let path = scratch("crash"); let mut fixture = Fixture::one(); let (plan, retry) = plan(&fixture);
    let (mut ledger, mut cas) = stores(&path);
    let mut store = GovernedCaptureStore::recover(&mut ledger, &mut cas, scope(), config(), at(0)).unwrap();
    let request = dispatch(&mut store, &fixture, &plan);
    let (request_id, reserved) = (request.request_id(), request.reserved());
    drop(request); drop(store); drop(ledger); drop(cas);

    let (mut ledger, mut cas) = stores(&path);
    let mut store = GovernedCaptureStore::recover(&mut ledger, &mut cas, scope(), config(), at(100)).unwrap();
    assert!(matches!(store.prepare(&plan, &fixture.request(), 0, 0, None, &fixture.catalog, &fixture.policy(),
        &fixture.context(), time(&fixture)).unwrap(), Projected::Visible(PrepareOutcome::Pending(_))));
    let report = terminated(request_id, reserved, at(0));
    let receipt = reconcile(&mut store, &fixture, &report);
    assert_eq!(receipt.committed.seq, 2);
    assert_eq!(receipt.reserved, reserved); assert_eq!(receipt.prior_observation, None);
    assert_eq!(receipt.evidence_digest, hash(&report.evidence));
    assert!(receipt.retry_not_before > at(0));
    assert_eq!(reconcile(&mut store, &fixture, &report), receipt);
    match store.prepare(&plan, &fixture.request(), 0, 0, None, &fixture.catalog, &fixture.policy(), &fixture.context(), time(&fixture)).unwrap() {
        Projected::Visible(PrepareOutcome::Reconciled(replayed)) => assert_eq!(replayed, receipt),
        other => panic!("original request must never redispatch: {other:?}"),
    }
    assert!(store.prepare(&plan, &retry, 0, 1, None, &fixture.catalog, &fixture.policy(), &fixture.context(), time(&fixture)).is_err());
    drop(store);
    let after = governor(&ledger, &cas);
    assert_eq!(after.host_state("example.invalid").unwrap().credits, 2, "one FederalBulk token remains spent at the unchanged clock");
    assert_eq!(after.host_state("example.invalid").unwrap().consecutive_failures, 1);
    assert!(after.pending(request_id).is_none()); assert!(after.completed(request_id));
    assert_eq!(ledger.head(ContextId::CellSrc).seq, 2);
    assert!(ledger.batches_for(ContextId::CellSrc).iter().flat_map(|batch| &batch.deltas)
        .all(|delta| delta.kind != "harvest.store.raw"));
    drop(ledger); drop(cas);

    fixture.set_time(receipt.retry_not_before.unix_seconds() - at(0).unix_seconds());
    let (mut ledger, mut cas) = stores(&path);
    let mut store = GovernedCaptureStore::recover(&mut ledger, &mut cas, scope(), config(), at(200)).unwrap();
    assert_eq!(reconcile(&mut store, &fixture, &report), receipt);
    let next = match store.prepare(&plan, &retry, 0, 1, None, &fixture.catalog, &fixture.policy(), &fixture.context(), time(&fixture)).unwrap() {
        Projected::Visible(PrepareOutcome::Dispatch(next)) => {
            assert_ne!(next.request_id(), request_id); assert_eq!(next.reserved().seq, 3);
            next
        }
        other => panic!("a new admitted retry must become dispatchable: {other:?}"),
    };
    let mut reused = terminated(next.request_id(), next.reserved(), fixture.viewer.at());
    reused.started_at = fixture.viewer.at();
    reused.deadline = fixture.viewer.at().checked_add_seconds(60).unwrap();
    assert!(matches!(store.reconcile_terminated(&retry, &reused, &fixture.catalog, &fixture.policy(),
        &fixture.context(), time(&fixture)), Err(CaptureError::Conflict(_))));
    drop(store); assert_eq!(ledger.head(ContextId::CellSrc).seq, 3);
    assert!(governor(&ledger, &cas).pending(next.request_id()).is_some());
}

#[test]
fn malformed_response_keeps_original_observation_and_accepts_no_late_completion() {
    let path = scratch("malformed"); let mut fixture = Fixture::one(); let (plan, retry) = plan(&fixture);
    let (mut ledger, mut cas) = stores(&path);
    let mut store = GovernedCaptureStore::recover(&mut ledger, &mut cas, scope(), config(), at(0)).unwrap();
    let request = dispatch(&mut store, &fixture, &plan);
    let endpoint = fixture.endpoint();
    let response = || ReceivedResponse { endpoint: &endpoint, status: 429, headers: &[("Retry-After", "unknown-delay")],
        body: b"", transfer_complete: true, retrieved_at: at(0) };
    let Projected::Visible(uncertain) = store.finish_response(&request, response(), &fixture.catalog, &fixture.policy(),
        &fixture.context(), time(&fixture)).unwrap() else { panic!("uncertain receipt was hidden"); };
    assert_eq!(uncertain.disposition, CaptureDisposition::Uncertain); assert!(uncertain.raw.is_none());
    assert!(store.prepare(&plan, &retry, 0, 1, None, &fixture.catalog, &fixture.policy(), &fixture.context(), time(&fixture)).is_err());
    let mut report = terminated(request.request_id(), request.reserved(), at(0));
    report.end = InvocationEnd::TransportReturned;
    let reconciled = reconcile(&mut store, &fixture, &report);
    assert_eq!(reconciled.prior_observation, Some(uncertain.committed));
    assert_eq!(reconciled.committed.seq, 3);
    assert!(matches!(store.finish_response(&request, response(), &fixture.catalog, &fixture.policy(), &fixture.context(), time(&fixture)),
        Err(CaptureError::Conflict(_))));
    assert!(matches!(store.finish_failure(&request, at(0), &fixture.catalog, &fixture.policy(), &fixture.context(), time(&fixture)),
        Err(CaptureError::Conflict(_))));
    drop(store);
    let original = ledger.batches_for(ContextId::CellSrc)[1].clone();
    assert_eq!(original.digest(), uncertain.committed.digest);
    assert_eq!(ledger.head(ContextId::CellSrc).seq, 3);
    drop(ledger); drop(cas);
    fixture.set_time(100);
    let (mut ledger, mut cas) = stores(&path);
    let mut store = GovernedCaptureStore::recover(&mut ledger, &mut cas, scope(), config(), at(200)).unwrap();
    assert_eq!(reconcile(&mut store, &fixture, &report), reconciled);
    assert!(matches!(store.prepare(&plan, &retry, 0, 1, None, &fixture.catalog, &fixture.policy(), &fixture.context(), time(&fixture)).unwrap(),
        Projected::Visible(PrepareOutcome::Dispatch(_))));
}

#[test]
fn invalid_or_foreign_termination_cannot_write_or_release_a_reservation() {
    let path = scratch("invalid"); let fixture = Fixture::one(); let (plan, retry) = plan(&fixture);
    let (mut ledger, mut cas) = stores(&path);
    let mut store = GovernedCaptureStore::recover(&mut ledger, &mut cas, scope(), config(), at(0)).unwrap();
    let request = dispatch(&mut store, &fixture, &plan);
    let original = inventory(&path);
    for fault in ["empty", "oversized", "deadline", "unbounded", "future", "starts-before-dispatch", "invocation", "reservation", "signal"] {
        let mut report = terminated(request.request_id(), request.reserved(), at(0));
        match fault {
            "empty" => report.evidence.clear(),
            "oversized" => report.evidence = vec![b'x'; MAX_TERMINATION_EVIDENCE_BYTES + 1],
            "deadline" => report.deadline = at(0),
            "unbounded" => report.deadline = at(3601),
            "future" => report.ended_at = at(1),
            "starts-before-dispatch" => report.started_at = at(-1),
            "invocation" => report.invocation = Digest::from_bytes([0; 32]),
            "reservation" => report.reserved.digest = digest("another reservation"),
            "signal" => report.end = InvocationEnd::ProcessReaped { signal: 0 },
            _ => unreachable!(),
        }
        assert!(store.reconcile_terminated(&fixture.request(), &report, &fixture.catalog, &fixture.policy(),
            &fixture.context(), time(&fixture)).is_err(), "{fault}");
        assert_eq!(inventory(&path), original, "{fault} wrote before validation");
    }
    let unknown = terminated(digest("unknown attempt"), request.reserved(), at(0));
    assert!(matches!(store.reconcile_terminated(&fixture.request(), &unknown, &fixture.catalog, &fixture.policy(),
        &fixture.context(), time(&fixture)).unwrap(), Projected::NotFound));
    assert!(store.prepare(&plan, &retry, 0, 1, None, &fixture.catalog, &fixture.policy(), &fixture.context(), time(&fixture)).is_err());
    drop(store); assert_eq!(ledger.head(ContextId::CellSrc).seq, 1);
    assert!(governor(&ledger, &cas).pending(request.request_id()).is_some());
}

#[test]
fn current_rights_hide_reconciliation_state_before_diagnostics() {
    let path = scratch("hidden"); let mut fixture = Fixture::one();
    let internal = Label::new([Restriction::Internal]).unwrap();
    fixture.spec.states[0].label = internal.clone();
    fixture.entitlements.push(EntitlementGrant { id: id("internal-reader"), principal: id("reader"), world: world(),
        compartments: internal, purposes: BTreeSet::from([id("analysis")]), access: EntitlementAccess::Content,
        validity: source_common::validity() });
    fixture.refresh_disclosure(2);
    let (plan, _) = plan(&fixture);
    let (mut ledger, mut cas) = stores(&path);
    let mut store = GovernedCaptureStore::recover(&mut ledger, &mut cas, scope(), config(), at(0)).unwrap();
    let request = dispatch(&mut store, &fixture, &plan);
    fixture.entitlements.clear(); fixture.refresh_disclosure(3);
    let original = inventory(&path);
    for request_id in [request.request_id(), digest("unknown hidden attempt")] {
        let mut report = terminated(request_id, request.reserved(), at(0));
        report.evidence.clear(); report.deadline = at(-1);
        assert!(matches!(store.reconcile_terminated(&fixture.request(), &report, &fixture.catalog, &fixture.policy(),
            &fixture.context(), time(&fixture)).unwrap(), Projected::NotFound));
    }
    assert_eq!(inventory(&path), original);
    drop(store); assert_eq!(ledger.head(ContextId::CellSrc).seq, 1);
}

#[test]
fn reconciliation_retains_stronger_current_source_restrictions_on_replay() {
    let path = scratch("retained-label"); let mut fixture = Fixture::one(); let (plan, _) = plan(&fixture);
    let (mut ledger, mut cas) = stores(&path);
    let mut store = GovernedCaptureStore::recover(&mut ledger, &mut cas, scope(), config(), at(0)).unwrap();
    let request = dispatch(&mut store, &fixture, &plan);
    let report = terminated(request.request_id(), request.reserved(), at(0));
    let internal = Label::new([Restriction::Internal]).unwrap();
    fixture.spec.epoch = 2; fixture.spec.states[0].label = internal.clone();
    fixture.entitlements.push(EntitlementGrant { id: id("temporary-internal-reader"), principal: id("reader"), world: world(),
        compartments: internal, purposes: BTreeSet::from([id("analysis")]), access: EntitlementAccess::Content,
        validity: source_common::validity() });
    fixture.refresh_disclosure(2);
    let receipt = reconcile(&mut store, &fixture, &report);
    assert_eq!(receipt.committed.seq, 2);
    fixture.spec.epoch = 3; fixture.spec.states[0].label = Label::public();
    fixture.entitlements.clear(); fixture.refresh_disclosure(3);
    let before = inventory(&path);
    assert!(matches!(store.reconcile_terminated(&fixture.request(), &report, &fixture.catalog, &fixture.policy(),
        &fixture.context(), time(&fixture)).unwrap(), Projected::NotFound));
    assert!(matches!(store.prepare(&plan, &fixture.request(), 0, 0, None, &fixture.catalog, &fixture.policy(),
        &fixture.context(), time(&fixture)).unwrap(), Projected::NotFound));
    assert_eq!(inventory(&path), before);
}

#[test]
fn reconciliation_conflict_and_missing_retained_evidence_survive_restart() {
    let path = scratch("evidence"); let fixture = Fixture::one(); let (plan, _) = plan(&fixture);
    let (mut ledger, mut cas) = stores(&path);
    let mut store = GovernedCaptureStore::recover(&mut ledger, &mut cas, scope(), config(), at(0)).unwrap();
    let request = dispatch(&mut store, &fixture, &plan);
    let mut report = terminated(request.request_id(), request.reserved(), at(0));
    let receipt = reconcile(&mut store, &fixture, &report);
    drop(store); drop(ledger); drop(cas);
    let (mut ledger, mut cas) = stores(&path);
    let mut store = GovernedCaptureStore::recover(&mut ledger, &mut cas, scope(), config(), at(10)).unwrap();
    assert_eq!(reconcile(&mut store, &fixture, &report), receipt);
    report.evidence.extend_from_slice(b"changed receipt");
    assert!(matches!(store.reconcile_terminated(&fixture.request(), &report, &fixture.catalog, &fixture.policy(),
        &fixture.context(), time(&fixture)), Err(CaptureError::Conflict(_))));
    drop(store); assert_eq!(ledger.head(ContextId::CellSrc).seq, 2);
    let marker = ledger.batches_for(ContextId::CellSrc)[1].deltas.iter().find(|delta| delta.kind == "harvest.store.termination").unwrap();
    let root = marker.cas_root.unwrap();
    let object = cas.root_path(root);
    fs::rename(&object, object.with_extension("withheld-evidence")).unwrap();
    assert!(GovernedCaptureStore::recover(&mut ledger, &mut cas, scope(), config(), at(20)).is_err());
}

#[test]
fn source_mutation_checks_every_retained_context_before_writing_cas() {
    let path = scratch("global-clock"); let mut fixture = Fixture::one(); let (plan, _) = plan(&fixture);
    let (mut ledger, mut cas) = stores(&path);
    let head = ledger.head(ContextId::CellFil);
    ledger.append_batch(ContextId::CellFil, "filing-clock", "filing-writer", "recovery-test", digest("stack"),
        DurabilityClass::Durable,
        vec![DeltaRecord { subject: "clock-evidence".into(), kind: "fixture.clock".into(), lane: "operator".into(),
            cas_root: None, refs: vec![], payload: b"synthetic later filing record".to_vec() }],
        vec![HeadWitness { context: ContextId::CellFil, subject: "*".into(), expected_seq: head.seq, expected_digest: head.digest }],
        Some(TimeEvidence::new(TimeSource::Ntp, at(10), Some(1)).unwrap())).unwrap();
    let mut store = GovernedCaptureStore::recover(&mut ledger, &mut cas, scope(), config(), at(0)).unwrap();
    let before = inventory(&path);
    assert!(matches!(store.prepare(&plan, &fixture.request(), 0, 0, None, &fixture.catalog, &fixture.policy(),
        &fixture.context(), time(&fixture)), Err(CaptureError::Invalid(_))));
    assert_eq!(inventory(&path), before);
    fixture.set_time(10);
    assert!(matches!(store.prepare(&plan, &fixture.request(), 0, 0, None, &fixture.catalog, &fixture.policy(),
        &fixture.context(), time(&fixture)).unwrap(), Projected::Visible(PrepareOutcome::Dispatch(_))));
}
