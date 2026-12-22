//! Real WNGSR parser, governed captures, source policy, CAS and authority log.
//! Source/publication witnesses below are explicitly synthetic handoffs, never
//! live observations, qualified first-disclosure proof, or gate evidence.
#![cfg(feature = "m0")]
#[path = "filing_capture_plan/mod.rs"] mod filing_capture_plan;
#[path = "../../fpline-harvest/tests/source_common/mod.rs"] mod source_common;
#[path = "../../fpline-harvest/tests/eia_common/mod.rs"] mod eia_common;
#[path = "wngsr_store/forecast.rs"] mod forecast;

use std::{collections::BTreeSet, fs, path::{Path, PathBuf},
    sync::{Arc, atomic::{AtomicBool, AtomicI64, AtomicU64, Ordering}},
    time::{SystemTime, UNIX_EPOCH}};
use fpline_claim::*;
use fpline_core::{Digest, hash::hash};
use fpline_harvest::{
    AcquisitionAction, ConditionalGet, HarvestCadence, HarvestPlanSpec,
    PolicyDocuments, SourceOperation,
    eia::{EiaError, EiaParserVersion, WngsrChangeSeriesView, WngsrHistoryError, WngsrRegion, WngsrSeriesView,
        WngsrVintagePolicy, WNGSR_SERIES_FIELD},
    governor::{GovernorConfig, HostClass, HostConfig},
    response::ReceivedResponse,
};
use fpline_ledger::ContextId;
use fpline_service::{
    CallerSurface, ProcessRole, ServiceNode, ServiceRoleCap, SessionCredential,
    clock::RecordClock, harvest_store::{CapturedBytes, CaptureReceipt, PrepareOutcome},
    wngsr_store::*,
};
use fpline_time::{AvailabilityTime, CivilDate, Instant, SupportedTime, TimeEvidence, TimeInterval, TimeSource};
use fpline_units::Rational;
use source_common::{Fixture, id, world};

const BASE: i64 = 4 * 86_400; // 2026-12-04, after the synthetic report's civil display.
const ENDPOINT: &str = "https://ir.eia.gov/ngs/wngsr.csv";
fn at(seconds: i64) -> Instant { source_common::at(BASE + seconds) }
fn time(seconds: i64, bound: u64) -> TimeEvidence { TimeEvidence::new(TimeSource::Ntp, at(seconds), Some(bound)).unwrap() }
fn visible<T>(value: Projected<T>) -> T {
    match value { Projected::Visible(value) => value, _ => panic!("expected visible synthetic input") }
}
fn scratch() -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    std::env::temp_dir().join(format!("fpline-wngsr-store-{}-{}-{}", std::process::id(),
        SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos(), NEXT.fetch_add(1, Ordering::Relaxed)))
}
fn config() -> GovernorConfig {
    GovernorConfig::new(vec![HostConfig { host: "ir.eia.gov".into(), class: HostClass::FederalBulk,
        initial_backoff_seconds: 2, maximum_backoff_seconds: 16 }], hash(b"synthetic WNGSR host budget")).unwrap()
}
fn cas_files(path: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    for entry in fs::read_dir(path).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() { files.extend(cas_files(&path)); } else { files.push(path); }
    }
    files.sort(); files
}

struct Report {
    bytes: Vec<u8>,
    publication: Vec<u8>,
    revision: Vec<u8>,
    delivery: Vec<u8>,
}
impl Report {
    fn new(bytes: Vec<u8>, name: &str) -> Self {
        let sha = eia_common::sha(&bytes).to_hex();
        Self { bytes, publication: format!("Synthetic public-channel evidence {name}: exact sha256 {sha}").into_bytes(),
            revision: format!("Synthetic issuer-order evidence {name}: exact sha256 {sha}").into_bytes(),
            delivery: format!("Synthetic decider delivery evidence {name}: exact sha256 {sha}").into_bytes() }
    }
    fn all_bytes(&self) -> [&[u8]; 4] { [&self.bytes, &self.publication, &self.revision, &self.delivery] }
}
struct Inputs { source: CapturedBytes, publication: CapturedBytes, revision: CapturedBytes, delivery: CapturedBytes }
impl Inputs {
    fn write<'a>(&'a self, key: &'a str, revision: u64, publication: AvailabilityTime, available: AvailabilityTime) -> WngsrWrite<'a> {
        WngsrWrite { key, source: &self.source, evidence: WngsrEvidence {
            publication, publication_witness: &self.publication,
            revision, revision_witness: &self.revision,
            available_to_decider: available, delivery_witness: &self.delivery,
        } }
    }
}

#[derive(Clone)]
struct Clock { seconds: Arc<AtomicI64>, bound: Arc<AtomicU64>, fail: Arc<AtomicBool> }
impl RecordClock for Clock {
    fn observe(&self) -> Result<TimeEvidence, String> {
        if self.fail.load(Ordering::SeqCst) { Err("synthetic unavailable clock".into()) }
        else { TimeEvidence::new(TimeSource::Ntp, at(self.seconds.load(Ordering::SeqCst)),
            Some(self.bound.load(Ordering::SeqCst))).map_err(|error| error.to_string()) }
    }
}
struct Rig {
    dir: PathBuf, node: ServiceNode, credential: SessionCredential,
    fixture: Fixture, plan: HarvestPlanSpec, scope: FilingDecisionScope, clock: Clock,
}
impl Rig {
    fn new(reports: &[&Report]) -> Self { Self::with_endpoint(reports, ENDPOINT) }
    fn with_endpoint(reports: &[&Report], endpoint: &str) -> Self {
        let text = source_common::registry(&["eia.bulk"], source_common::ROBOTS)
            .replace("https://example.invalid/eia.bulk/data/{year}.csv", endpoint)
            .replace("https://example.invalid/terms", "https://ir.eia.gov/terms");
        let mut fixture = Fixture::from_text(text, source_common::ROBOTS);
        fixture.request_spec.parameters.clear();
        // This only creates synthetic policy evidence for a local replay;
        // it does not contact these URLs or assert a real source qualification.
        for state in &mut fixture.spec.states {
            let mut capture = state.current.as_ref().unwrap().capture().clone();
            capture.robots_url = "https://ir.eia.gov/robots.txt".into();
            let documents = PolicyDocuments::from_received_bytes(capture,
                source_common::LICENCE, source_common::TERMS, source_common::ROBOTS).unwrap();
            state.current = Some(documents.clone());
            state.reading.as_mut().unwrap().documents = documents;
        }
        for permission in &mut fixture.spec.permissions {
            if permission.operation == SourceOperation::Acquire {
                permission.endpoints.remove("https://example.invalid/robots.txt");
                permission.endpoints.insert("https://ir.eia.gov/robots.txt".into());
            }
        }
        let objects: BTreeSet<_> = reports.iter().flat_map(|report| report.all_bytes().into_iter().map(hash)).collect();
        for grant in &mut fixture.current_rights {
            grant.byte_objects.extend(objects.iter().copied());
            grant.fields.insert(id(WNGSR_SERIES_FIELD));
        }
        for permission in &mut fixture.spec.permissions {
            permission.rights.byte_objects.extend(objects.iter().copied());
            permission.rights.fields.insert(id(WNGSR_SERIES_FIELD));
        }
        for usage in fixture.usage.sources.values_mut() { usage.fields.insert(id(WNGSR_SERIES_FIELD)); }
        fixture.refresh_disclosure(1);
        fixture.set_time(BASE);
        let plan = HarvestPlanSpec {
            dataset: id("synthetic-wngsr"), action: AcquisitionAction::Fetch,
            window: TimeInterval::new(at(0), at(30 * 86_400)).unwrap(), cadence: HarvestCadence::EverySeconds(60),
            coordinate: "2026-12".into(), generation: 1, client: "fpline-source".into(),
            governor_config: config().fingerprint(), conditional_get: ConditionalGet::IfAvailable,
            requests: vec![fixture.request()],
        };
        let clock = Clock { seconds: Arc::new(AtomicI64::new(0)), bound: Arc::new(AtomicU64::new(0)),
            fail: Arc::new(AtomicBool::new(false)) };
        let dir = scratch();
        let mut node = open(&dir, &clock);
        let credential = credential(&mut node, CallerSurface::Service);
        fixture.usage.form = DisclosureForm::TypedValue;
        Self { dir, node, credential, fixture, plan, clock,
            scope: FilingDecisionScope { world: world(), context: id("CELL-FIL"), principal: id("reader"),
                observation_policy: hash(b"frozen synthetic WNGSR observation policy") } }
    }
    fn set_time(&mut self, seconds: i64) { self.fixture.set_time(BASE + seconds); }
    fn capture(&mut self, bytes: &[u8], seconds: i64, dispatch_bound: u64) -> CaptureReceipt {
        self.set_time(seconds); self.fixture.usage.form = DisclosureForm::Artifact;
        let fixture = &self.fixture;
        let request = fixture.request();
        let slot = u64::try_from(seconds).unwrap() / 60;
        let (plan, usage) = filing_capture_plan::for_slot(fixture, &self.plan, &request, slot);
        let context = ViewContext { usage: &usage, ..fixture.context() };
        let result = self.node.with_governed_capture(id("reader"), config(), at(0), |store| {
            let dispatched = visible(store.prepare(&plan, &request, slot, 0, None,
                &fixture.catalog, &fixture.policy(), &context, time(seconds, dispatch_bound))?);
            let PrepareOutcome::Dispatch(request) = dispatched else { panic!("expected a fresh source reservation"); };
            let length = bytes.len().to_string();
            let headers = [("Content-Type", "text/csv"), ("Content-Length", length.as_str())];
            Ok(visible(store.finish_response(&request, ReceivedResponse { endpoint: &fixture.endpoint(), status: 200,
                headers: &headers, body: bytes, transfer_complete: true, retrieved_at: at(seconds) },
                &fixture.catalog, &fixture.policy(), &context, time(seconds, 0))?))
        }).unwrap();
        self.fixture.usage.form = DisclosureForm::TypedValue;
        result
    }
    fn material(&mut self, receipts: &[CaptureReceipt], fence: i64, checked: i64) -> Vec<CapturedBytes> {
        let replay = self.fixture.request().replay_open().unwrap();
        let original = self.fixture.sources[0].clone();
        let mut requests = Vec::new();
        for receipt in receipts {
            let handle = receipt.raw.as_ref().unwrap();
            let material = self.fixture.catalog.bind_source("eia.bulk", original.artifact_scope(),
                Digest::from_bytes(*handle.source_sha256.as_bytes())).unwrap();
            if !self.fixture.spec.permissions.iter().any(|permission|
                permission.operation == SourceOperation::ReplayOpen && permission.source == material) {
                let mut permission = self.fixture.spec.permissions.iter().find(|permission|
                    permission.operation == SourceOperation::ReplayOpen && permission.source == original).unwrap().clone();
                permission.source = material.clone(); permission.rights.source = material.rights();
                permission.rights.id = id(&format!("eia.material.{}", material.rights().source));
                self.fixture.current_rights.push(permission.rights.clone());
                self.fixture.spec.permissions.push(permission);
            }
            let usage = self.fixture.usage.sources[&original.rights()].clone();
            self.fixture.usage.sources.insert(material.rights(), usage);
            requests.push(replay.replay_material(material).unwrap());
        }
        self.fixture.spec.epoch += 1; self.fixture.refresh_disclosure(self.fixture.spec.epoch);
        self.set_time(fence); self.fixture.usage.form = DisclosureForm::Artifact;
        let fixture = &self.fixture;
        self.node.with_governed_capture(id("reader"), config(), at(0), |store|
            store.record_policy_fence(&fixture.catalog, &fixture.policy(), &fixture.context(), time(fence, 0))).unwrap();
        self.set_time(checked);
        let fixture = &self.fixture;
        let result = self.node.with_governed_capture(id("reader"), config(), at(0), |store| {
            receipts.iter().zip(&requests).map(|(receipt, request)|
                store.read_material(receipt.raw.as_ref().unwrap(), &replay, request,
                    &fixture.catalog, &fixture.policy(), &fixture.context()).map(visible)).collect()
        }).unwrap();
        self.fixture.usage.form = DisclosureForm::TypedValue;
        result
    }
    fn inputs(&mut self, report: &Report, start: i64, dispatch_bound: u64) -> Inputs {
        let receipts: Vec<_> = report.all_bytes().iter().enumerate().map(|(index, bytes)|
            self.capture(bytes, start + index as i64 * 60, if index == 0 { dispatch_bound } else { 0 })).collect();
        let mut values = self.material(&receipts, start + 181, start + 182).into_iter();
        Inputs { source: values.next().unwrap(), publication: values.next().unwrap(),
            revision: values.next().unwrap(), delivery: values.next().unwrap() }
    }
    fn admit(&mut self, inputs: &Inputs, key: &str, revision: u64, at_record: i64,
        publication: AvailabilityTime, available: AvailabilityTime) -> WngsrCommit {
        self.set_time(at_record); self.clock.seconds.store(at_record, Ordering::SeqCst);
        visible(self.node.admit_wngsr(&self.credential, 501, &self.scope,
            &inputs.write(key, revision, publication, available), &self.fixture.context()).unwrap())
    }
    fn read(&self, anchor: &str, at_decision: i64, policy: WngsrVintagePolicy)
        -> Result<Projected<Result<WngsrSeriesView, WngsrHistoryError>>, WngsrStoreError> {
        self.node.read_wngsr_at(&self.credential, 501, &self.scope, &WngsrRead {
            anchor: anchor.into(), decided_at: at(at_decision), region: WngsrRegion::East, policy,
        }, &self.fixture.context())
    }
    fn read_changes(&self, anchor: &str, at_decision: i64, policy: WngsrVintagePolicy)
        -> Result<Projected<Result<WngsrChangeSeriesView, WngsrHistoryError>>, WngsrStoreError> {
        self.node.read_wngsr_changes_at(&self.credential, 501, &self.scope, &WngsrRead {
            anchor: anchor.into(), decided_at: at(at_decision), region: WngsrRegion::East, policy,
        }, &self.fixture.context())
    }
    fn reopen(self) -> Self {
        let Self { dir, node, fixture, plan, scope, clock, .. } = self; drop(node);
        let mut node = open(&dir, &clock); let credential = credential(&mut node, CallerSurface::Service);
        Self { dir, node, credential, fixture, plan, scope, clock }
    }
}
fn open(path: &Path, clock: &Clock) -> ServiceNode {
    ServiceNode::open_with_clock(ProcessRole::Harvester, path, world(), [92; 32], None, Box::new(clock.clone())).unwrap()
}
fn credential(node: &mut ServiceNode, surface: CallerSurface) -> SessionCredential {
    node.sessions_mut().issue("reader", [ServiceRoleCap::Harvester, ServiceRoleCap::FilingWrite, ServiceRoleCap::OperatorRead]
        .into_iter().collect(), surface, "fplined", 501)
}
fn last(view: &WngsrSeriesView) -> Option<Rational> { view.last_available().unwrap().working_gas().unannotated_value().unwrap() }
fn original() -> Report { Report::new(eia_common::csv(&eia_common::report()), "original") }
fn corrected(value: &str) -> Report {
    let mut rows = eia_common::report(); rows[7][1] = value.into();
    Report::new(eia_common::csv(&rows), "correction")
}

#[test]
fn admitted_revisions_preserve_old_cuts_and_idempotent_replay_after_restart() {
    let first = original(); let second = corrected("1,111.25");
    let mut rig = Rig::new(&[&first, &second]);
    let inputs = rig.inputs(&first, 0, 0);
    let original = rig.admit(&inputs, "original", 1, 300, AvailabilityTime::at(at(-20)), AvailabilityTime::at(at(250)));
    let before = visible(rig.read(&original.anchor, 300, WngsrVintagePolicy::LatestAsKnownAt).unwrap()).unwrap();
    assert_eq!(last(&before), Some(Rational::new(2469, 2).unwrap()));
    assert_eq!(original.receipt.committed.seq, 1);
    assert_eq!(before.material_sequence(), original.receipt.committed.seq);
    assert_eq!(before.material_availability(), AvailabilityTime::at(at(300)));
    let policy = inputs.source.evidence().material_policy_cut().unwrap();
    assert!(rig.node.ledger().batches_for(ContextId::CellFil)[0].deltas[0].refs.contains(&policy));
    let revised_inputs = rig.inputs(&second, 600, 0);
    let revised = rig.admit(&revised_inputs, "revised", 2, 900, AvailabilityTime::at(at(590)), AvailabilityTime::at(at(850)));
    assert_eq!(revised.receipt.committed.seq, 2);
    assert_eq!(before, visible(rig.read(&original.anchor, 300, WngsrVintagePolicy::LatestAsKnownAt).unwrap()).unwrap());
    let latest = visible(rig.read(&revised.anchor, 900, WngsrVintagePolicy::LatestAsKnownAt).unwrap()).unwrap();
    assert_eq!(last(&latest), Some(Rational::new(4445, 4).unwrap()));
    let early = visible(rig.read(&revised.anchor, 899, WngsrVintagePolicy::LatestAsKnownAt).unwrap()).unwrap();
    assert_eq!(last(&early), last(&before));
    let first_retained = visible(rig.read(&revised.anchor, 900, WngsrVintagePolicy::FirstRetained).unwrap()).unwrap();
    assert_eq!(last(&first_retained), last(&before));
    rig = rig.reopen();
    assert_eq!(latest, visible(rig.read(&revised.anchor, 900, WngsrVintagePolicy::LatestAsKnownAt).unwrap()).unwrap());
    rig.clock.fail.store(true, Ordering::SeqCst);
    let files = cas_files(rig.node.cas().root_dir());
    let replay = visible(rig.node.admit_wngsr(&rig.credential, 501, &rig.scope,
        &inputs.write("original", 1, AvailabilityTime::at(at(-20)), AvailabilityTime::at(at(250))),
        &rig.fixture.context()).unwrap());
    assert!(replay.already_prepared); assert_eq!(replay.receipt, original.receipt);
    assert_eq!(cas_files(rig.node.cas().root_dir()), files);
    assert!(matches!(rig.node.admit_wngsr(&rig.credential, 501, &rig.scope,
        &inputs.write("original", 9, AvailabilityTime::at(at(-20)), AvailabilityTime::at(at(250))),
        &rig.fixture.context()), Err(WngsrStoreError::Conflict(_))));
}

#[test]
fn rolling_report_keeps_older_weeks_and_retains_an_unavailable_latest_value() {
    let first = original();
    let mut rows = eia_common::history::next_report();
    rows[7][1] = "NA".into();
    let second = Report::new(eia_common::csv(&rows), "next-week");
    let mut rig = Rig::new(&[&first, &second]);
    let a = rig.inputs(&first, 0, 0);
    let old = rig.admit(&a, "week1", 1, 300, AvailabilityTime::at(at(-20)), AvailabilityTime::at(at(250)));
    let b = rig.inputs(&second, 7 * 86_400, 0);
    let admitted = rig.admit(&b, "week2", 2, 7 * 86_400 + 300,
        AvailabilityTime::at(at(7 * 86_400 - 20)), AvailabilityTime::at(at(7 * 86_400 + 250)));
    let view = visible(rig.read(&admitted.anchor, 7 * 86_400 + 300, WngsrVintagePolicy::LatestAsKnownAt).unwrap()).unwrap();
    assert_eq!(view.observations().len(), 3);
    assert!(view.observation(CivilDate::new(2026, 11, 20).unwrap()).is_some());
    assert_eq!(view.observation(CivilDate::new(2026, 11, 27).unwrap()).unwrap()
        .working_gas().unannotated_value().unwrap(), Some(Rational::new(1250, 1).unwrap()));
    assert_eq!(view.last_available().unwrap().week_ending(), CivilDate::new(2026, 12, 4).unwrap());
    assert_eq!(last(&view), None);
    let original = visible(rig.read(&old.anchor, 300, WngsrVintagePolicy::LatestAsKnownAt).unwrap()).unwrap();
    assert_eq!(last(&original), Some(Rational::new(2469, 2).unwrap()));
}

#[test]
fn csv_release_and_capture_success_do_not_fill_unknown_source_times() {
    for unknown_publication in [true, false] {
        let report = original(); let mut rig = Rig::new(&[&report]);
        let inputs = rig.inputs(&report, 0, 0);
        let admitted = rig.admit(&inputs, "unknown", 1, 300,
            if unknown_publication { AvailabilityTime::Unknown } else { AvailabilityTime::at(at(-20)) },
            if unknown_publication { AvailabilityTime::at(at(250)) } else { AvailabilityTime::Unknown });
        rig.set_time(1000);
        assert!(matches!(rig.read(&admitted.anchor, 1000, WngsrVintagePolicy::LatestAsKnownAt).unwrap(), Projected::NotFound));
        let rig = rig.reopen();
        assert!(matches!(rig.read(&admitted.anchor, 1000, WngsrVintagePolicy::FirstRetained).unwrap(), Projected::NotFound));
    }
}

#[test]
fn causal_clock_uncertainty_and_delivery_straddles_remain_outside_decision_time() {
    for dependency in ["dispatch", "record", "delivery"] {
        let report = original(); let mut rig = Rig::new(&[&report]);
        let inputs = rig.inputs(&report, 0, if dependency == "dispatch" { 800 } else { 0 });
        if dependency == "record" { rig.clock.bound.store(500, Ordering::SeqCst); }
        let available = if dependency == "delivery" {
            AvailabilityTime::Supported(SupportedTime::new(at(250), at(800)).unwrap())
        } else { AvailabilityTime::at(at(250)) };
        let admitted = rig.admit(&inputs, "clocked", 1, 300, AvailabilityTime::at(at(-20)), available);
        rig.set_time(1000);
        assert!(matches!(rig.read(&admitted.anchor, 799, WngsrVintagePolicy::LatestAsKnownAt).unwrap(), Projected::NotFound));
        let view = visible(rig.read(&admitted.anchor, 800, WngsrVintagePolicy::LatestAsKnownAt).unwrap()).unwrap();
        let AvailabilityTime::Supported(boundary) = view.material_availability() else { panic!("known complete boundary"); };
        assert_eq!(boundary.latest(), at(800));
        assert_eq!(view.last_available().unwrap().capture().retrieved_at, at(0));
        let rig = rig.reopen();
        assert!(matches!(rig.read(&admitted.anchor, 799, WngsrVintagePolicy::LatestAsKnownAt).unwrap(), Projected::NotFound));
    }
}

#[test]
fn fresh_record_checks_clock_and_expiring_grants_before_any_cas_write() {
    let report = original(); let mut rig = Rig::new(&[&report]);
    let inputs = rig.inputs(&report, 0, 0);
    rig.set_time(300); rig.clock.seconds.store(299, Ordering::SeqCst);
    let files = cas_files(rig.node.cas().root_dir());
    let write = inputs.write("clock", 1, AvailabilityTime::at(at(-20)), AvailabilityTime::at(at(250)));
    assert!(matches!(rig.node.admit_wngsr(&rig.credential, 501, &rig.scope, &write, &rig.fixture.context()),
        Err(WngsrStoreError::Clock(_))));
    for grant in &mut rig.fixture.current_rights { grant.validity = TimeInterval::new(at(-1000), at(350)).unwrap(); }
    rig.fixture.refresh_disclosure(3); rig.clock.seconds.store(400, Ordering::SeqCst);
    assert!(matches!(rig.node.admit_wngsr(&rig.credential, 501, &rig.scope, &write, &rig.fixture.context()).unwrap(), Projected::NotFound));
    assert_eq!(rig.node.ledger().head(ContextId::CellFil).seq, 0);
    assert_eq!(cas_files(rig.node.cas().root_dir()), files);
}

#[test]
fn different_bytes_at_the_same_issuer_order_remain_conflicted() {
    let first = original(); let second = corrected("999");
    let mut rig = Rig::new(&[&first, &second]);
    let a = rig.inputs(&first, 0, 0);
    let old = rig.admit(&a, "a", 1, 300, AvailabilityTime::at(at(-20)), AvailabilityTime::at(at(250)));
    let b = rig.inputs(&second, 600, 0);
    let latest = rig.admit(&b, "b", 1, 900, AvailabilityTime::at(at(590)), AvailabilityTime::at(at(850)));
    assert!(matches!(rig.read(&latest.anchor, 900, WngsrVintagePolicy::LatestAsKnownAt).unwrap(),
        Projected::Visible(Err(WngsrHistoryError::Conflicted))));
    assert!(matches!(rig.read(&old.anchor, 300, WngsrVintagePolicy::LatestAsKnownAt).unwrap(),
        Projected::Visible(Ok(_))));
    let rig = rig.reopen();
    assert!(matches!(rig.read(&latest.anchor, 900, WngsrVintagePolicy::FirstRetained).unwrap(),
        Projected::Visible(Err(WngsrHistoryError::Conflicted))));
}

#[test]
fn current_material_and_text_grants_hide_missing_policy_objects_before_diagnostics() {
    let report = original(); let mut rig = Rig::new(&[&report]);
    let inputs = rig.inputs(&report, 0, 0);
    let admitted = rig.admit(&inputs, "rights", 1, 300, AvailabilityTime::at(at(-20)), AvailabilityTime::at(at(250)));
    let policy = inputs.source.evidence().material_policy_cut().unwrap();
    let root = rig.node.ledger().batches_for(ContextId::CellSrc).iter().find(|batch| batch.seq == policy.seq).unwrap()
        .deltas.iter().find(|delta| delta.kind == "harvest.store.event").unwrap().cas_root.unwrap();
    let path = rig.node.cas().root_path(root);
    fs::rename(&path, path.with_extension("withheld")).unwrap();
    assert!(rig.read(&admitted.anchor, 300, WngsrVintagePolicy::LatestAsKnownAt).is_err());
    let grants = rig.fixture.current_rights.clone();
    for grant in &mut rig.fixture.current_rights { grant.forms.remove(&DisclosureForm::FreeText); }
    rig.fixture.refresh_disclosure(3);
    assert!(matches!(rig.read(&admitted.anchor, 300, WngsrVintagePolicy::LatestAsKnownAt).unwrap(), Projected::NotFound));
    rig.fixture.current_rights = grants;
    let denied = inputs.publication.metadata().source_sha256;
    rig.fixture.current_rights.retain(|grant| grant.source.source.as_bytes() != denied.as_bytes());
    rig.fixture.refresh_disclosure(4);
    assert!(matches!(rig.read(&admitted.anchor, 300, WngsrVintagePolicy::LatestAsKnownAt).unwrap(), Projected::NotFound));
    let mut absent = rig.scope.clone(); absent.observation_policy = hash(b"scope with no admitted WNGSR report");
    assert!(matches!(rig.node.read_wngsr_at(&rig.credential, 501, &absent, &WngsrRead {
        anchor: admitted.anchor.clone(), decided_at: at(300), region: WngsrRegion::East,
        policy: WngsrVintagePolicy::LatestAsKnownAt,
    }, &rig.fixture.context()).unwrap(), Projected::NotFound));
    // Same-key replay also rechecks original material rights before diagnostics.
    rig.clock.fail.store(true, Ordering::SeqCst);
    assert!(matches!(rig.node.admit_wngsr(&rig.credential, 501, &rig.scope,
        &inputs.write("rights", 1, AvailabilityTime::at(at(-20)), AvailabilityTime::at(at(250))),
        &rig.fixture.context()).unwrap(), Projected::NotFound));
}

#[test]
fn prospective_only_capture_cannot_stand_in_for_actual_byte_permission() {
    let report = original(); let mut rig = Rig::new(&[&report]);
    let receipts: Vec<_> = report.all_bytes().iter().enumerate()
        .map(|(index, bytes)| rig.capture(bytes, index as i64 * 60, 0)).collect();
    rig.set_time(200); rig.fixture.usage.form = DisclosureForm::Artifact;
    let fixture = &rig.fixture;
    let mut values = rig.node.with_governed_capture(id("reader"), config(), at(0), |store| {
        receipts.iter().map(|receipt| store.read_raw(receipt.raw.as_ref().unwrap(),
            &fixture.request().replay_open().unwrap(), &fixture.catalog, &fixture.policy(), &fixture.context())
            .map(visible)).collect::<Result<Vec<_>, _>>()
    }).unwrap().into_iter();
    let inputs = Inputs { source: values.next().unwrap(), publication: values.next().unwrap(),
        revision: values.next().unwrap(), delivery: values.next().unwrap() };
    assert!(inputs.source.evidence().material_binding().is_none());
    rig.fixture.usage.form = DisclosureForm::TypedValue;
    rig.set_time(300); rig.clock.seconds.store(300, Ordering::SeqCst);
    let files = cas_files(rig.node.cas().root_dir());
    assert!(matches!(rig.node.admit_wngsr(&rig.credential, 501, &rig.scope,
        &inputs.write("unbound", 1, AvailabilityTime::at(at(-20)), AvailabilityTime::at(at(250))),
        &rig.fixture.context()), Err(WngsrStoreError::Capture(_))));
    assert_eq!(rig.node.ledger().head(ContextId::CellFil).seq, 0);
    assert_eq!(cas_files(rig.node.cas().root_dir()), files);
}

#[test]
fn a_lookalike_csv_at_another_endpoint_never_becomes_admitted_wngsr() {
    let report = original();
    let mut rig = Rig::with_endpoint(&[&report], "https://ir.eia.gov/ngs/lookalike.csv");
    let inputs = rig.inputs(&report, 0, 0);
    rig.set_time(300); rig.clock.seconds.store(300, Ordering::SeqCst);
    let files = cas_files(rig.node.cas().root_dir());
    assert!(matches!(rig.node.admit_wngsr(&rig.credential, 501, &rig.scope,
        &inputs.write("lookalike", 1, AvailabilityTime::at(at(-20)), AvailabilityTime::at(at(250))),
        &rig.fixture.context()), Err(WngsrStoreError::Invalid(_))));
    assert_eq!(rig.node.ledger().head(ContextId::CellFil).seq, 0);
    assert_eq!(cas_files(rig.node.cas().root_dir()), files);
}

#[test]
fn schema_rejection_keeps_raw_evidence_without_partial_admitted_observations() {
    let report = original();
    let mut rows = eia_common::report(); rows[4][1] = "Changed source quantity schema".into();
    let drift = Report::new(eia_common::csv(&rows), "drift");
    let mut rig = Rig::new(&[&report, &drift]);
    let inputs = rig.inputs(&report, 0, 0);
    let admitted = rig.admit(&inputs, "supported", 1, 300, AvailabilityTime::at(at(-20)), AvailabilityTime::at(at(250)));
    let before = visible(rig.read(&admitted.anchor, 300, WngsrVintagePolicy::LatestAsKnownAt).unwrap()).unwrap();
    let changed = rig.inputs(&drift, 600, 0);
    rig.set_time(900); rig.clock.seconds.store(900, Ordering::SeqCst);
    let files = cas_files(rig.node.cas().root_dir());
    match rig.node.admit_wngsr(&rig.credential, 501, &rig.scope,
        &changed.write("drift", 2, AvailabilityTime::at(at(590)), AvailabilityTime::at(at(850))),
        &rig.fixture.context()) {
        Err(WngsrStoreError::History(error)) => assert_eq!(error.refusal_code(), Some(242)),
        _ => panic!("schema drift must refuse the complete candidate"),
    }
    assert_eq!(rig.node.ledger().head(ContextId::CellFil).seq, 1);
    assert_eq!(cas_files(rig.node.cas().root_dir()), files);
    let raw = changed.source.receipt().raw.as_ref().unwrap();
    assert_eq!(rig.node.cas().get_verified(raw.cas_root).unwrap().1, drift.bytes);
    assert_eq!(before, visible(rig.read(&admitted.anchor, 300, WngsrVintagePolicy::LatestAsKnownAt).unwrap()).unwrap());
}

#[test]
fn authenticated_service_owner_is_required_before_source_diagnostics_or_writes() {
    let report = original(); let mut rig = Rig::new(&[&report]);
    let inputs = rig.inputs(&report, 0, 0);
    rig.set_time(300); rig.clock.seconds.store(300, Ordering::SeqCst);
    let write = inputs.write("authority", 1, AvailabilityTime::at(at(-20)), AvailabilityTime::at(at(250)));
    let files = cas_files(rig.node.cas().root_dir());
    assert!(matches!(rig.node.admit_wngsr(&rig.credential, 502, &rig.scope, &write, &rig.fixture.context()),
        Err(WngsrStoreError::Authorization(_))));
    let reader = rig.node.sessions_mut().issue("reader", BTreeSet::from([ServiceRoleCap::OperatorRead]),
        CallerSurface::Service, "fplined", 501);
    assert!(matches!(rig.node.admit_wngsr(&reader, 501, &rig.scope, &write, &rig.fixture.context()),
        Err(WngsrStoreError::Authorization(_))));
    let mcp = credential(&mut rig.node, CallerSurface::Mcp);
    assert!(matches!(rig.node.admit_wngsr(&mcp, 501, &rig.scope, &write, &rig.fixture.context()),
        Err(WngsrStoreError::Authorization(_))));
    let mut other = rig.scope.clone(); other.principal = id("other-decider");
    assert!(matches!(rig.node.admit_wngsr(&rig.credential, 501, &other, &write, &rig.fixture.context()),
        Err(WngsrStoreError::Invalid(_))));
    assert_eq!(rig.node.ledger().head(ContextId::CellFil).seq, 0);
    assert_eq!(cas_files(rig.node.cas().root_dir()), files);
}

#[test]
fn published_net_change_survives_corrections_rolling_reports_and_durable_replay() {
    let first = original();
    let mut rows = eia_common::report(); rows[7][7] = "-12.50".into();
    let corrected = Report::new(eia_common::csv(&rows), "corrected-change");
    let mut rows = eia_common::history::next_report(); rows[7][7] = "42.75".into();
    let next = Report::new(eia_common::csv(&rows), "next-change");
    let mut rig = Rig::new(&[&first, &corrected, &next]);
    let a = rig.inputs(&first, 0, 0);
    let old = rig.admit(&a, "change-original", 1, 300,
        AvailabilityTime::at(at(-20)), AvailabilityTime::at(at(250)));
    let before = visible(rig.read_changes(&old.anchor, 300, WngsrVintagePolicy::LatestAsKnownAt).unwrap()).unwrap();
    assert_eq!(before.observations().len(), 1);
    assert_eq!(before.last_available().unwrap().net_change().unannotated_value().unwrap(), Some(Rational::new(137, 4).unwrap()));
    assert_eq!(before.material_sequence(), old.receipt.committed.seq);
    assert_eq!(before.material_availability(), AvailabilityTime::at(at(300)));
    assert_eq!(before.last_available().unwrap().snapshot_fingerprint(), old.receipt.snapshot);
    let b = rig.inputs(&corrected, 600, 0);
    let correction = rig.admit(&b, "change-correction", 2, 900,
        AvailabilityTime::at(at(590)), AvailabilityTime::at(at(850)));
    let early = visible(rig.read_changes(&correction.anchor, 899, WngsrVintagePolicy::LatestAsKnownAt).unwrap()).unwrap();
    assert_eq!(early.last_available(), before.last_available());
    let c = rig.inputs(&next, 7 * 86_400, 0);
    let now = 7 * 86_400 + 300;
    let admitted = rig.admit(&c, "change-next", 3, now,
        AvailabilityTime::at(at(7 * 86_400 - 20)), AvailabilityTime::at(at(7 * 86_400 + 250)));
    let latest = visible(rig.read_changes(&admitted.anchor, now, WngsrVintagePolicy::LatestAsKnownAt).unwrap()).unwrap();
    assert_eq!(latest.observations().len(), 2);
    assert!(latest.observation(CivilDate::new(2026, 11, 20).unwrap()).is_none());
    let original_week = latest.observation(CivilDate::new(2026, 11, 27).unwrap()).unwrap();
    assert_eq!(original_week.net_change().unannotated_value().unwrap(), Some(Rational::new(-25, 2).unwrap()));
    assert_eq!(original_week.capture().source_sha256, b.source.metadata().source_sha256);
    assert_eq!(original_week.snapshot_fingerprint(), correction.receipt.snapshot);
    assert_eq!(original_week.first_retained_publication().snapshot, old.receipt.snapshot);
    assert_eq!(latest.last_available().unwrap().net_change().unannotated_value().unwrap(), Some(Rational::new(171, 4).unwrap()));
    assert_eq!(latest.material_witnesses().len(), 3);
    for input in [&a.publication, &b.revision, &c.source] {
        assert!(latest.material_sources().contains(&input.metadata().source_sha256));
    }
    let stocks = visible(rig.read(&admitted.anchor, now, WngsrVintagePolicy::LatestAsKnownAt).unwrap()).unwrap();
    assert_eq!(stocks.observation(CivilDate::new(2026, 11, 27).unwrap()).unwrap()
        .working_gas().unannotated_value().unwrap(), Some(Rational::new(1250, 1).unwrap()));
    assert_ne!(stocks.fingerprint(), latest.fingerprint());
    let earliest = visible(rig.read_changes(&admitted.anchor, now, WngsrVintagePolicy::FirstRetained).unwrap()).unwrap();
    assert_eq!(earliest.observation(CivilDate::new(2026, 11, 27).unwrap()).unwrap()
        .net_change().unannotated_value().unwrap(), Some(Rational::new(137, 4).unwrap()));
    assert_eq!(before, visible(rig.read_changes(&old.anchor, 300, WngsrVintagePolicy::LatestAsKnownAt).unwrap()).unwrap());
    let rig = rig.reopen();
    assert_eq!(latest, visible(rig.read_changes(&admitted.anchor, now, WngsrVintagePolicy::LatestAsKnownAt).unwrap()).unwrap());
    assert_eq!(before, visible(rig.read_changes(&old.anchor, 300, WngsrVintagePolicy::LatestAsKnownAt).unwrap()).unwrap());
}

#[test]
fn durable_change_reads_preserve_missing_and_annotated_latest_releases() {
    for annotated in [false, true] {
        let first = original();
        let mut rows = eia_common::history::next_report();
        rows[7][7] = if annotated { "-4" } else { "NA" }.into();
        if annotated { rows[7][8] = "r".into(); }
        let next = Report::new(eia_common::csv(&rows), "missing-or-annotated-change");
        let mut rig = Rig::new(&[&first, &next]);
        let a = rig.inputs(&first, 0, 0);
        rig.admit(&a, "change-a", 1, 300, AvailabilityTime::at(at(-20)), AvailabilityTime::at(at(250)));
        let b = rig.inputs(&next, 600, 0);
        let admitted = rig.admit(&b, "change-b", 2, 900, AvailabilityTime::at(at(590)), AvailabilityTime::at(at(850)));
        let rig = rig.reopen();
        let changes = visible(rig.read_changes(&admitted.anchor, 900, WngsrVintagePolicy::LatestAsKnownAt).unwrap()).unwrap();
        assert_eq!(changes.observations().len(), 2);
        let last = changes.last_available().unwrap();
        assert_eq!(last.week_ending(), CivilDate::new(2026, 12, 4).unwrap());
        assert_eq!(last.capture().revision, 2);
        assert_eq!(last.net_change().unannotated_value(), if annotated { Err(EiaError::AnnotatedValue) } else { Ok(None) });
    }
}

#[test]
fn change_reads_enforce_authenticated_scope_cut_and_current_material_rights() {
    let report = original(); let mut rig = Rig::new(&[&report]);
    let inputs = rig.inputs(&report, 0, 0);
    let admitted = rig.admit(&inputs, "change-rights", 1, 300,
        AvailabilityTime::at(at(-20)), AvailabilityTime::at(at(250)));
    let read = WngsrRead { anchor: admitted.anchor.clone(), decided_at: at(300),
        region: WngsrRegion::East, policy: WngsrVintagePolicy::LatestAsKnownAt };
    assert!(matches!(rig.node.read_wngsr_changes_at(&rig.credential, 502, &rig.scope, &read,
        &rig.fixture.context()), Err(WngsrStoreError::Authorization(_))));
    let denied = rig.node.sessions_mut().issue("reader", BTreeSet::from([ServiceRoleCap::Harvester]),
        CallerSurface::Service, "fplined", 501);
    assert!(matches!(rig.node.read_wngsr_changes_at(&denied, 501, &rig.scope, &read,
        &rig.fixture.context()), Err(WngsrStoreError::Authorization(_))));
    let mut other = rig.scope.clone(); other.world = fpline_core::WorldId::parse("shp.other").unwrap();
    assert!(matches!(rig.node.read_wngsr_changes_at(&rig.credential, 501, &other, &read,
        &rig.fixture.context()), Err(WngsrStoreError::Invalid(_))));
    assert!(matches!(rig.read_changes(&admitted.anchor, 301, WngsrVintagePolicy::LatestAsKnownAt),
        Err(WngsrStoreError::History(WngsrHistoryError::AvailabilityLookahead))));
    assert!(matches!(rig.read_changes(&admitted.anchor, 299, WngsrVintagePolicy::LatestAsKnownAt).unwrap(), Projected::NotFound));
    let retained = visible(rig.read_changes(&admitted.anchor, 300, WngsrVintagePolicy::LatestAsKnownAt).unwrap()).unwrap();
    let grants = rig.fixture.current_rights.clone();
    for grant in &mut rig.fixture.current_rights { grant.forms.remove(&DisclosureForm::FreeText); }
    rig.fixture.refresh_disclosure(3);
    assert!(matches!(rig.read_changes(&admitted.anchor, 300, WngsrVintagePolicy::LatestAsKnownAt).unwrap(), Projected::NotFound));
    assert!(matches!(retained.project(&Label::public(), &rig.fixture.context()).unwrap(), Projected::NotFound));
    rig.fixture.current_rights = grants;
    let denied = inputs.publication.metadata().source_sha256;
    rig.fixture.current_rights.retain(|grant| grant.source.source.as_bytes() != denied.as_bytes());
    rig.fixture.refresh_disclosure(4);
    assert!(matches!(rig.read_changes(&admitted.anchor, 300, WngsrVintagePolicy::LatestAsKnownAt).unwrap(), Projected::NotFound));
    assert!(matches!(retained.project(&Label::public(), &rig.fixture.context()).unwrap(), Projected::NotFound));
}

#[test]
fn original_parser_prefix_reopens_replays_exactly_and_accepts_current_parser_captures() {
    let first = original();
    let mut rows = eia_common::report(); rows[7][1] = "1,111.25".into(); rows[7][7] = "-12.50".into();
    let second = Report::new(eia_common::csv(&rows), "new-parser-correction");
    let mut rig = Rig::new(&[&first, &second]);
    let a = rig.inputs(&first, 0, 0);
    let write = a.write("old-parser", 1, AvailabilityTime::at(at(-20)), AvailabilityTime::at(at(250)));
    rig.set_time(300); rig.clock.seconds.store(300, Ordering::SeqCst);
    let old = visible(rig.node.admit_wngsr_with_parser(&rig.credential, 501, &rig.scope,
        &write, EiaParserVersion::V1, &rig.fixture.context()).unwrap());
    let old_batch = rig.node.ledger().batches_for(ContextId::CellFil)[0].clone();
    assert!(String::from_utf8(old_batch.deltas[0].payload.clone()).unwrap()
        .contains(&EiaParserVersion::V1.fingerprint().to_hex()));
    let before = visible(rig.read(&old.anchor, 300, WngsrVintagePolicy::LatestAsKnownAt).unwrap()).unwrap();
    let old_changes = visible(rig.read_changes(&old.anchor, 300, WngsrVintagePolicy::LatestAsKnownAt).unwrap()).unwrap();
    assert_eq!(before.last_available().unwrap().snapshot_fingerprint(), old.receipt.snapshot);
    assert_eq!(old_changes.last_available().unwrap().snapshot_fingerprint(), old.receipt.snapshot);
    rig = rig.reopen();
    assert_eq!(before, visible(rig.read(&old.anchor, 300, WngsrVintagePolicy::LatestAsKnownAt).unwrap()).unwrap());
    assert_eq!(old_changes, visible(rig.read_changes(&old.anchor, 300, WngsrVintagePolicy::LatestAsKnownAt).unwrap()).unwrap());
    // A new binary/default does not reinterpret the old idempotency key, and
    // replay still succeeds without observing another service clock.
    rig.clock.fail.store(true, Ordering::SeqCst);
    let files = cas_files(rig.node.cas().root_dir());
    let replay = visible(rig.node.admit_wngsr(&rig.credential, 501, &rig.scope, &write,
        &rig.fixture.context()).unwrap());
    assert!(replay.already_prepared);
    assert_eq!(replay.receipt, old.receipt);
    assert_eq!(rig.node.ledger().head(ContextId::CellFil).seq, 1);
    assert_eq!(cas_files(rig.node.cas().root_dir()), files);
    assert!(matches!(rig.node.admit_wngsr(&rig.credential, 501, &rig.scope,
        &a.write("old-parser", 2, AvailabilityTime::at(at(-20)), AvailabilityTime::at(at(250))),
        &rig.fixture.context()), Err(WngsrStoreError::Conflict(_))));
    rig.clock.fail.store(false, Ordering::SeqCst);
    let b = rig.inputs(&second, 600, 0);
    let new = rig.admit(&b, "current-parser", 2, 900,
        AvailabilityTime::at(at(590)), AvailabilityTime::at(at(850)));
    assert_eq!(new.receipt.committed.seq, 2);
    let batches = rig.node.ledger().batches_for(ContextId::CellFil);
    assert_eq!(batches[0], old_batch);
    assert!(String::from_utf8(batches[1].deltas[0].payload.clone()).unwrap()
        .contains(&EiaParserVersion::CURRENT.fingerprint().to_hex()));
    let latest = visible(rig.read(&new.anchor, 900, WngsrVintagePolicy::LatestAsKnownAt).unwrap()).unwrap();
    assert_eq!(last(&latest), Some(Rational::new(4445, 4).unwrap()));
    assert_eq!(latest.last_available().unwrap().first_retained_publication().snapshot, old.receipt.snapshot);
    let changes = visible(rig.read_changes(&new.anchor, 900, WngsrVintagePolicy::LatestAsKnownAt).unwrap()).unwrap();
    assert_eq!(changes.last_available().unwrap().net_change().unannotated_value().unwrap(), Some(Rational::new(-25, 2).unwrap()));
    assert_eq!(changes.last_available().unwrap().first_retained_publication().snapshot, old.receipt.snapshot);
    let early = visible(rig.read_changes(&new.anchor, 899, WngsrVintagePolicy::LatestAsKnownAt).unwrap()).unwrap();
    assert_eq!(early.last_available(), old_changes.last_available());
    let rig = rig.reopen();
    assert_eq!(latest, visible(rig.read(&new.anchor, 900, WngsrVintagePolicy::LatestAsKnownAt).unwrap()).unwrap());
    assert_eq!(changes, visible(rig.read_changes(&new.anchor, 900, WngsrVintagePolicy::LatestAsKnownAt).unwrap()).unwrap());
    assert_eq!(before, visible(rig.read(&old.anchor, 300, WngsrVintagePolicy::LatestAsKnownAt).unwrap()).unwrap());
    assert_eq!(old_changes, visible(rig.read_changes(&old.anchor, 300, WngsrVintagePolicy::LatestAsKnownAt).unwrap()).unwrap());
}

#[test]
fn explicit_old_parser_admission_and_replay_keep_current_authorization_and_rights() {
    let report = original(); let mut rig = Rig::new(&[&report]);
    let inputs = rig.inputs(&report, 0, 0);
    rig.set_time(300); rig.clock.seconds.store(300, Ordering::SeqCst);
    let write = inputs.write("old-parser-rights", 1, AvailabilityTime::at(at(-20)), AvailabilityTime::at(at(250)));
    assert!(matches!(rig.node.admit_wngsr_with_parser(&rig.credential, 502, &rig.scope,
        &write, EiaParserVersion::V1, &rig.fixture.context()), Err(WngsrStoreError::Authorization(_))));
    let old = visible(rig.node.admit_wngsr_with_parser(&rig.credential, 501, &rig.scope,
        &write, EiaParserVersion::V1, &rig.fixture.context()).unwrap());
    for grant in &mut rig.fixture.current_rights { grant.forms.remove(&DisclosureForm::FreeText); }
    rig.fixture.refresh_disclosure(3);
    rig.clock.fail.store(true, Ordering::SeqCst);
    let files = cas_files(rig.node.cas().root_dir());
    assert!(matches!(rig.node.admit_wngsr(&rig.credential, 501, &rig.scope, &write,
        &rig.fixture.context()).unwrap(), Projected::NotFound));
    assert!(matches!(rig.read(&old.anchor, 300, WngsrVintagePolicy::LatestAsKnownAt).unwrap(), Projected::NotFound));
    assert_eq!(cas_files(rig.node.cas().root_dir()), files);
    assert_eq!(rig.node.ledger().head(ContextId::CellFil).seq, 1);
}

#[test]
fn supported_replay_still_rejects_unknown_parsers_and_changed_snapshot_pins() {
    use fpline_envelope::{JsonValue, json};
    use fpline_ledger::HeadWitness;
    use fpline_object::CasStore;
    use fpline_runtime::storage::DurabilityClass;

    for unknown_parser in [true, false] {
        let report = original(); let mut rig = Rig::new(&[&report]);
        let inputs = rig.inputs(&report, 0, 0);
        rig.set_time(300); rig.clock.seconds.store(300, Ordering::SeqCst);
        let write = inputs.write("legacy", 1, AvailabilityTime::at(at(-20)), AvailabilityTime::at(at(250)));
        visible(rig.node.admit_wngsr_with_parser(&rig.credential, 501, &rig.scope,
            &write, EiaParserVersion::V1, &rig.fixture.context()).unwrap());
        // Append a deliberately invalid but canonically encoded synthetic
        // authority event using the real CAS and ledger. All source references,
        // permissions and authority framing remain valid, so refusal must come
        // from parser availability or exact snapshot reparse, not a broken mock.
        let mut delta = rig.node.ledger().batches_for(ContextId::CellFil)[0].deltas[0].clone();
        let JsonValue::Object(mut fields) = json::parse(&delta.payload).unwrap() else { panic!("object event"); };
        fields.insert("key".into(), JsonValue::string("invalid-retained-event"));
        if unknown_parser {
            fields.insert("parser".into(), JsonValue::string(Digest::from_bytes([97; 32]).to_hex()));
        } else {
            fields.insert("snapshot".into(), JsonValue::string(Digest::from_bytes([43; 32]).to_hex()));
        }
        delta.payload = json::encode(&JsonValue::Object(fields.clone())).unwrap();
        fields.remove("snapshot");
        delta.subject = hash(&json::encode(&JsonValue::Object(fields)).unwrap()).to_hex();
        let mut cas = CasStore::open(rig.node.cas().root_dir()).unwrap();
        delta.cas_root = Some(cas.put_bytes(&delta.payload).unwrap().0.root);
        drop(cas);
        let head = rig.node.ledger().head(ContextId::CellFil);
        let witness = HeadWitness { context: ContextId::CellFil, subject: "*".into(),
            expected_seq: head.seq, expected_digest: head.digest };
        let producer = rig.node.ledger().writer_owner(ContextId::CellFil).unwrap().to_owned();
        rig.node.ledger_mut().append_batch(ContextId::CellFil, "invalid-wngsr-replay-event", producer,
            "m0-dev", hash(include_bytes!("../../../franken-stack.lock")), DurabilityClass::Durable,
            vec![delta], vec![witness], Some(time(350, 0))).unwrap();
        rig.set_time(400); rig.clock.fail.store(true, Ordering::SeqCst);
        let files = cas_files(rig.node.cas().root_dir());
        let error = match rig.node.admit_wngsr(&rig.credential, 501, &rig.scope, &write, &rig.fixture.context()) {
            Err(error) => error,
            _ => panic!("an unrecognized implementation or changed snapshot must refuse replay"),
        };
        if unknown_parser {
            assert!(matches!(error, WngsrStoreError::ParserUnavailable));
        } else {
            assert!(matches!(error, WngsrStoreError::Integrity(message) if message.starts_with("247 ReparseMismatch")));
        }
        assert_eq!(rig.node.ledger().head(ContextId::CellFil).seq, 2);
        assert_eq!(cas_files(rig.node.cas().root_dir()), files);
        for grant in &mut rig.fixture.current_rights { grant.forms.remove(&DisclosureForm::FreeText); }
        rig.fixture.refresh_disclosure(3);
        assert!(matches!(rig.node.admit_wngsr(&rig.credential, 501, &rig.scope, &write,
            &rig.fixture.context()).unwrap(), Projected::NotFound));
    }
}



