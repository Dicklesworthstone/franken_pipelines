//! Real offline synthetic-source custody, CELL-SRC/CELL-MEAS and retained cuts.
//! These fixture permissions and KA values are local regression inputs, never
//! operator measurements, independent qualification, or gate PASS evidence.
#![cfg(feature = "m0")]

use std::{collections::{BTreeMap, BTreeSet}, fs, path::{Path, PathBuf},
    sync::{Arc, atomic::{AtomicBool, AtomicI64, AtomicU64, Ordering}},
    time::{SystemTime, UNIX_EPOCH}};
use fpline_claim::*;
use fpline_core::{Digest, WorldId, hash::{hash, sha256_bytes}};
use fpline_envelope::{JsonValue, json};
use fpline_ledger::ContextId;
use fpline_prover::reconciliation::{EvidenceLevel, ReconciliationPurpose, ResidualAssessment};
use fpline_registry::Registry;
use fpline_service::{CallerSurface, FilingReader, ProcessRole, ProverReadConfig, ServiceNode,
    ServiceRequest, ServiceRoleCap, SessionCredential,
    clock::RecordClock, prover_measurement::*};
use fpline_time::{CivilDate, Instant, TimeEvidence, TimeInterval, TimeSource};
use fpline_units::Rational;

fn id(value: &str) -> ScopeId { ScopeId::parse(value).unwrap() }
fn world() -> WorldId { WorldId::parse("sim.wprover.12345678").unwrap() }
fn at(seconds: i64) -> Instant {
    Instant::from_utc(CivilDate::new(2026, 12, 4).unwrap(), 0, 0, 0).unwrap()
        .checked_add_seconds(seconds).unwrap()
}
fn visible<T>(value: Projected<T>) -> T {
    match value { Projected::Visible(value) => value, _ => panic!("expected visible synthetic fixture") }
}
fn registry() -> Registry {
    Registry::load("tolerances", include_str!("../../../registries/tolerances.toml")).unwrap()
}
fn object<const N: usize>(fields: [(&str, JsonValue); N]) -> JsonValue {
    JsonValue::Object(fields.into_iter().map(|(key, value)| (key.to_owned(), value)).collect())
}
fn text(value: impl ToString) -> JsonValue { JsonValue::string(value.to_string()) }
fn number(value: impl ToString) -> JsonValue { JsonValue::Number(value.to_string()) }
fn quantity(value: i128) -> JsonValue { object([("mantissa", text(value)), ("scale", number(0))]) }
fn document(vintage: u32, predecessor: Option<&[u8]>, receipts: i128) -> Vec<u8> {
    let roles = ["receipts", "deliveries", "fuel", "flare_vent", "shrink", "linepack_change", "storage_change"];
    let quantities = [receipts, 9_850_000, 120_000, 0, 0, 10_000, 0];
    let sigmas = [50_000, 24_625, 2_400, 0, 0, 20_000, 0];
    json::encode(&object([
        ("schema", text("fpline.prover.synthetic-period/1")), ("world", text(world())),
        ("system", text("system-prover")), ("period", text("2026-11")),
        ("period_basis", text("utc_calendar_month")), ("vintage", number(vintage)),
        ("predecessor_sha256", predecessor.map_or(JsonValue::Null, |bytes| text(Digest::from_bytes(sha256_bytes(bytes))))),
        ("origin", text("synthetic_scenario")), ("unit", text("Dth")), ("basis", text("BTU-IT")),
        ("available", JsonValue::Array(vec![number(at(0).unix_seconds()), number(at(0).unix_seconds())])),
        ("independent_errors", text("independent_standard_uncertainty")),
        ("flows", JsonValue::Array(roles.into_iter().enumerate().map(|(index, role)| object([
            ("role", text(role)), ("quantity", quantity(quantities[index])),
            ("standard_uncertainty", quantity(sigmas[index])),
        ])).collect())),
    ])).unwrap()
}
fn change(bytes: &[u8], apply: impl FnOnce(&mut BTreeMap<String, JsonValue>)) -> Vec<u8> {
    let JsonValue::Object(mut value) = json::parse(bytes).unwrap() else { panic!("fixture object"); };
    apply(&mut value); json::encode(&JsonValue::Object(value)).unwrap()
}
fn source_right(bytes: &[u8]) -> SourceRights {
    SourceRights { source: Digest::from_bytes(sha256_bytes(bytes)), terms: hash(b"synthetic observation licence") }
}
fn restrictions(bytes: &[u8]) -> SourceRestrictions {
    SourceRestrictions { label: Label::public(), rights: RightsManifest::new([source_right(bytes)]).unwrap() }
}
fn files(path: &Path) -> Vec<PathBuf> {
    let mut result = Vec::new();
    for entry in fs::read_dir(path).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() { result.extend(files(&path)); } else { result.push(path); }
    }
    result.sort(); result
}

#[derive(Clone)]
struct Clock { now: Arc<AtomicI64>, uncertainty: Arc<AtomicU64>, fail: Arc<AtomicBool> }
impl RecordClock for Clock {
    fn observe(&self) -> Result<TimeEvidence, String> {
        if self.fail.load(Ordering::SeqCst) { return Err("synthetic unavailable clock".into()); }
        TimeEvidence::new(TimeSource::Ntp, at(self.now.load(Ordering::SeqCst)),
            Some(self.uncertainty.load(Ordering::SeqCst))).map_err(|error| error.to_string())
    }
}
struct Rig {
    dir: PathBuf, node: ServiceNode, credential: SessionCredential, scope: FilingDecisionScope,
    grants: Vec<RightsGrant>, policy: DisclosurePolicy, usage: DisclosureUse, viewer: ViewerContext, clock: Clock,
}
impl Rig {
    fn new(documents: &[&[u8]]) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let dir = std::env::temp_dir().join(format!("fpline-prover-period-{}-{}-{}", std::process::id(),
            SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos(), NEXT.fetch_add(1, Ordering::Relaxed)));
        let clock = Clock { now: Arc::new(AtomicI64::new(0)), uncertainty: Arc::new(AtomicU64::new(0)),
            fail: Arc::new(AtomicBool::new(false)) };
        let mut node = open(&dir, &clock);
        let credential = owner(&mut node, CallerSurface::Service);
        let mut grants = Vec::new(); let mut uses = BTreeMap::new();
        for (index, bytes) in documents.iter().enumerate() {
            let source = source_right(bytes);
            let fields = BTreeSet::from([id(PROVER_MEASUREMENT_FIELD)]);
            let byte_objects = BTreeSet::from([hash(bytes)]);
            grants.push(RightsGrant { id: id(&format!("synthetic-prover-{index}")), source,
                world: world(), recipients: BTreeSet::from([Recipient::Principal(id("gym-observer"))]),
                purposes: BTreeSet::from([id("analysis")]),
                venues: BTreeSet::from([DisclosureVenue::Internal(id("gym"))]),
                forms: BTreeSet::from([DisclosureForm::TypedValue, DisclosureForm::FreeText, DisclosureForm::Artifact]),
                fields: fields.clone(), byte_objects: byte_objects.clone(), reconstruction_inputs: BTreeSet::new(),
                required_conditions: BTreeSet::new(), validity: TimeInterval::new(at(-1000), at(10000)).unwrap() });
            uses.insert(source, SourceUse { fields, byte_objects, reconstruction_inputs: BTreeSet::new(), conditions: BTreeMap::new() });
        }
        let policy = DisclosurePolicy::new(1, vec![(world(), Label::public())], vec![], grants.clone()).unwrap();
        Self { dir, node, credential, scope: FilingDecisionScope { world: world(), context: id("CELL-MEAS"),
                principal: id("gym-observer"), observation_policy: hash(b"explicit synthetic period observation policy") },
            grants, policy, usage: DisclosureUse { venue: DisclosureVenue::Internal(id("gym")),
                form: DisclosureForm::TypedValue, sources: uses },
            viewer: ViewerContext::from_resolved(world(), Recipient::Principal(id("gym-observer")), id("analysis"), at(0)), clock }
    }
    fn context(&self) -> ViewContext<'_> { ViewContext { viewer: &self.viewer, policy: &self.policy, usage: &self.usage } }
    fn set_time(&mut self, seconds: i64) {
        self.clock.now.store(seconds, Ordering::SeqCst);
        self.viewer = ViewerContext::from_resolved(world(), Recipient::Principal(id("gym-observer")), id("analysis"), at(seconds));
    }
    fn refresh(&mut self, epoch: u64) {
        self.policy = DisclosurePolicy::new(epoch, vec![(world(), Label::public())], vec![], self.grants.clone()).unwrap();
    }
    fn capture(&mut self, bytes: &[u8], key: &str, seconds: i64) -> CapturedProverPeriod {
        self.set_time(seconds);
        let context = ViewContext { viewer: &self.viewer, policy: &self.policy, usage: &self.usage };
        visible(self.node.capture_prover_period_source(&self.credential, 501, &self.scope,
            &ProverSourceCapture { key, bytes, restrictions: &restrictions(bytes) }, &context).unwrap())
    }
    fn admit(&mut self, source: &CapturedProverPeriod, key: &str, seconds: i64) -> ProverMeasurementCommit {
        self.set_time(seconds);
        let context = ViewContext { viewer: &self.viewer, policy: &self.policy, usage: &self.usage };
        visible(self.node.admit_prover_measurement(&self.credential, 501, &self.scope,
            &ProverMeasurementWrite { key, source }, &context).unwrap())
    }
    fn read(&self, anchor: &str, seconds: i64, vintage: Option<u32>, level: EvidenceLevel)
        -> Result<Projected<ProverMeasurementView>, ProverMeasurementError> {
        self.node.read_prover_measurement_at(&self.credential, 501, &self.scope, &ProverMeasurementRead {
            anchor: anchor.into(), decided_at: at(seconds), system: id("system-prover"), period: "2026-11".into(),
            vintage, level, purpose: ReconciliationPurpose::BalanceEstimate,
        }, &self.context(), &registry())
    }
    fn reopen(self) -> Self {
        let Self { dir, node, scope, grants, policy, usage, viewer, clock, .. } = self; drop(node);
        let mut node = open(&dir, &clock); let credential = owner(&mut node, CallerSurface::Service);
        Self { dir, node, credential, scope, grants, policy, usage, viewer, clock }
    }
    fn configure_reader(&mut self) {
        self.node.configure_prover_reads(ProverReadConfig::new(registry(), self.policy.clone(),
            BTreeMap::from([(id("gym-observer"), FilingReader { scope: self.scope.clone(),
                purpose: id("analysis"), usage: self.usage.clone() })])).unwrap()).unwrap();
    }
    fn dispatch(&mut self, anchor: &str, extra: Option<(&str, JsonValue)>) -> fpline_service::ServiceReply {
        let mut args = BTreeMap::from([("system".into(), text("system-prover")), ("period".into(), text("2026-11")),
            ("level".into(), text("E1")), ("as_of".into(), text(anchor))]);
        if let Some((key, value)) = extra { args.insert(key.into(), value); }
        self.node.dispatch(ServiceRequest { credential: self.credential.clone(), peer_uid: 501,
            audience: "fplined".into(), verb: "prover.lauf-posterior.run".into(), args, idempotency_key: None })
    }
}
fn open(path: &Path, clock: &Clock) -> ServiceNode {
    ServiceNode::open_with_clock(ProcessRole::Daemon, path, world(), [74; 32], None, Box::new(clock.clone())).unwrap()
}
fn owner(node: &mut ServiceNode, surface: CallerSurface) -> SessionCredential {
    node.sessions_mut().issue("gym-observer", [ServiceRoleCap::Owner, ServiceRoleCap::FilingWrite, ServiceRoleCap::OperatorRead]
        .into_iter().collect(), surface, "fplined", 501)
}

#[test]
fn offline_source_to_real_kernel_retains_both_vintages_and_replays_after_restart() {
    let first = document(1, None, 10_000_000);
    let second = document(2, Some(&first), 9_975_000);
    let mut rig = Rig::new(&[&first, &second]);
    let source = rig.capture(&first, "source-v1", 0);
    let old = rig.admit(&source, "period-v1", 100);
    let old_view = visible(rig.read(&old.anchor, 100, None, EvidenceLevel::E1).unwrap());
    assert_eq!(old_view.reconciliation.parity().residual_dth(), Rational::from_integer(20_000));
    assert_eq!(old_view.reconciliation.parity().variance_dth_squared(), Some(Rational::from_integer(3_512_150_625)));
    assert_eq!(old_view.reconciliation.posterior().unwrap().chi_squared(), Rational::new(400_000_000, 3_512_150_625).unwrap());
    assert!(old_view.reconciliation.posterior().unwrap().flows().iter().all(|flow| !flow.binding()));
    assert_eq!(old_view.receipt.source_sha256, source.source_sha256());
    assert!(rig.node.ledger().batches_for(ContextId::CellMeas)[0].deltas[0].refs.contains(&source.committed()));
    let revised_source = rig.capture(&second, "source-v2", 600);
    let revised = rig.admit(&revised_source, "period-v2", 700);
    let current = visible(rig.read(&revised.anchor, 700, None, EvidenceLevel::E1).unwrap());
    assert_eq!(current.receipt.vintage, 2);
    assert_eq!(current.reconciliation.parity().residual_dth(), Rational::from_integer(-5_000));
    assert!(current.reconciliation.parity().measurement_reconciliation_required());
    assert_eq!(current.reconciliation.parity().assessment(), ResidualAssessment::MeasurementDominated);
    assert_eq!(old_view, visible(rig.read(&old.anchor, 100, None, EvidenceLevel::E1).unwrap()));
    assert_eq!(visible(rig.read(&revised.anchor, 699, None, EvidenceLevel::E0).unwrap()).receipt.vintage, 1);
    assert!(rig.node.ledger().batches_for(ContextId::CellMeas)[1].deltas[0].refs.contains(&old.receipt.committed));
    rig = rig.reopen();
    assert_eq!(current, visible(rig.read(&revised.anchor, 700, None, EvidenceLevel::E1).unwrap()));
    let recovered = visible(rig.node.read_prover_period_source(&rig.credential, 501, &rig.scope,
        source.committed(), &rig.context()).unwrap());
    assert_eq!(recovered.bytes(), first);
    rig.clock.fail.store(true, Ordering::SeqCst);
    let before = files(rig.node.cas().root_dir());
    let context = ViewContext { viewer: &rig.viewer, policy: &rig.policy, usage: &rig.usage };
    let replay = visible(rig.node.admit_prover_measurement(&rig.credential, 501, &rig.scope,
        &ProverMeasurementWrite { key: "period-v1", source: &recovered }, &context).unwrap());
    assert!(replay.already_prepared); assert_eq!(replay.receipt, old.receipt);
    assert_eq!(files(rig.node.cas().root_dir()), before);
    assert_eq!(rig.node.ledger().head(ContextId::CellMeas).seq, 2);
}

#[test]
fn corrected_sources_cannot_overwrite_reuse_keys_or_skip_the_predecessor() {
    let first = document(1, None, 10_000_000);
    let replacement = document(1, None, 10_000_001);
    let skipped = document(3, Some(&first), 10_000_002);
    let mut rig = Rig::new(&[&first, &replacement, &skipped]);
    let source = rig.capture(&first, "first-source", 0); rig.admit(&source, "period", 100);
    let replacement = rig.capture(&replacement, "replacement-source", 200);
    let skipped = rig.capture(&skipped, "skipped-source", 300); rig.set_time(400);
    let before = files(rig.node.cas().root_dir());
    for (key, source) in [("period", &replacement), ("fresh-key", &replacement), ("skipped", &skipped)] {
        let context = ViewContext { viewer: &rig.viewer, policy: &rig.policy, usage: &rig.usage };
        assert!(matches!(rig.node.admit_prover_measurement(&rig.credential, 501, &rig.scope,
            &ProverMeasurementWrite { key, source }, &context), Err(ProverMeasurementError::Conflict(_))));
    }
    assert_eq!(rig.node.ledger().head(ContextId::CellMeas).seq, 1);
    assert_eq!(files(rig.node.cas().root_dir()), before);
}

#[test]
fn missing_uncertainty_keeps_e0_and_refuses_e1_without_inventing_variance() {
    let bytes = change(&document(1, None, 10_000_000), |value| {
        let JsonValue::Array(rows) = value.get_mut("flows").unwrap() else { panic!("flows"); };
        let JsonValue::Object(receipts) = &mut rows[0] else { panic!("flow"); };
        receipts.insert("standard_uncertainty".into(), JsonValue::Null);
    });
    let mut rig = Rig::new(&[&bytes]);
    let source = rig.capture(&bytes, "uncertain-source", 0);
    let committed = rig.admit(&source, "uncertain-period", 100);
    let view = visible(rig.read(&committed.anchor, 100, None, EvidenceLevel::E0).unwrap());
    assert_eq!(view.reconciliation.parity().variance_dth_squared(), None);
    assert!(matches!(rig.read(&committed.anchor, 100, None, EvidenceLevel::E1),
        Err(ProverMeasurementError::Reconciliation(error)) if error.code() == 103));
}

#[test]
fn source_clock_uncertainty_and_unknown_release_never_become_early_observations() {
    for unknown in [false, true] {
        let bytes = change(&document(1, None, 10_000_000), |value| {
            if unknown { value.insert("available".into(), JsonValue::Null); }
        });
        let mut rig = Rig::new(&[&bytes]);
        rig.clock.uncertainty.store(800, Ordering::SeqCst);
        let source = rig.capture(&bytes, "clocked-source", 0);
        rig.clock.uncertainty.store(0, Ordering::SeqCst);
        let committed = rig.admit(&source, "clocked-period", 100); rig.set_time(1000);
        assert!(matches!(rig.read(&committed.anchor, 799, None, EvidenceLevel::E0).unwrap(), Projected::NotFound));
        if unknown {
            assert!(matches!(rig.read(&committed.anchor, 1000, None, EvidenceLevel::E0).unwrap(), Projected::NotFound));
        } else {
            assert_eq!(visible(rig.read(&committed.anchor, 800, None, EvidenceLevel::E0).unwrap()).receipt.vintage, 1);
        }
    }
}

#[test]
fn revoked_rights_hide_corrupt_source_before_integrity_diagnostics() {
    let bytes = document(1, None, 10_000_000);
    let mut rig = Rig::new(&[&bytes]); let source = rig.capture(&bytes, "source", 0);
    let committed = rig.admit(&source, "period", 100);
    let path = rig.node.cas().root_path(source.cas_root());
    fs::rename(&path, path.with_extension("withheld")).unwrap();
    assert!(rig.read(&committed.anchor, 100, None, EvidenceLevel::E0).is_err());
    for grant in &mut rig.grants { grant.forms.remove(&DisclosureForm::FreeText); }
    rig.refresh(2);
    assert!(matches!(rig.read(&committed.anchor, 100, None, EvidenceLevel::E0).unwrap(), Projected::NotFound));
    let context = ViewContext { viewer: &rig.viewer, policy: &rig.policy, usage: &rig.usage };
    assert!(matches!(rig.node.admit_prover_measurement(&rig.credential, 501, &rig.scope,
        &ProverMeasurementWrite { key: "period", source: &source }, &context).unwrap(), Projected::NotFound));
}

#[test]
fn later_and_unrelated_source_damage_cannot_change_an_earlier_period_read() {
    let first = document(1, None, 10_000_000);
    let second = document(2, Some(&first), 9_975_000);
    let october = change(&first, |value| { value.insert("period".into(), text("2026-10")); });
    let mut rig = Rig::new(&[&first, &second, &october]);
    let a = rig.capture(&first, "first-source", 0); let original = rig.admit(&a, "first-period", 100);
    let b = rig.capture(&second, "later-source", 200); rig.admit(&b, "later-period", 300);
    let c = rig.capture(&october, "other-source", 400); let latest = rig.admit(&c, "other-period", 500);
    let original_view = visible(rig.read(&original.anchor, 100, None, EvidenceLevel::E0).unwrap());
    for source in [&b, &c] {
        let path = rig.node.cas().root_path(source.cas_root());
        fs::rename(&path, path.with_extension("withheld")).unwrap();
        rig.grants.retain(|grant| grant.source.source.as_bytes() != source.source_sha256().as_bytes());
    }
    rig.refresh(2);
    let past = visible(rig.read(&latest.anchor, 100, None, EvidenceLevel::E0).unwrap());
    assert_eq!(past.receipt, original_view.receipt);
    assert_eq!(past.reconciliation.parity(), original_view.reconciliation.parity());
    let explicit = visible(rig.read(&latest.anchor, 500, Some(1), EvidenceLevel::E0).unwrap());
    assert_eq!(explicit.receipt, original_view.receipt);
    assert!(matches!(rig.read(&latest.anchor, 500, None, EvidenceLevel::E0).unwrap(), Projected::NotFound));
}

#[test]
fn raw_source_release_is_checked_before_opening_a_damaged_cas_object() {
    for unknown in [false, true] {
        let bytes = change(&document(1, None, 10_000_000), |value| {
            value.insert("available".into(), if unknown { JsonValue::Null }
                else { JsonValue::Array(vec![number(at(800).unix_seconds()), number(at(800).unix_seconds())]) });
        });
        let mut rig = Rig::new(&[&bytes]); let source = rig.capture(&bytes, "future-source", 0);
        let path = rig.node.cas().root_path(source.cas_root());
        fs::rename(&path, path.with_extension("withheld")).unwrap();
        rig.set_time(799);
        assert!(matches!(rig.node.read_prover_period_source(&rig.credential, 501, &rig.scope,
            source.committed(), &rig.context()).unwrap(), Projected::NotFound));
        rig.set_time(800);
        let read = rig.node.read_prover_period_source(&rig.credential, 501, &rig.scope,
            source.committed(), &rig.context());
        if unknown { assert!(matches!(read.unwrap(), Projected::NotFound)); }
        else { assert!(read.is_err()); }
    }
}

#[test]
fn incomplete_roles_sealed_truth_and_agent_surfaces_cannot_create_source_authority() {
    let original = document(1, None, 10_000_000);
    let truth = change(&original, |value| { value.insert("origin".into(), text("sealed_truth")); });
    let missing = change(&original, |value| {
        let JsonValue::Array(rows) = value.get_mut("flows").unwrap() else { panic!("flows"); }; rows.pop();
    });
    let mut rig = Rig::new(&[&original, &truth, &missing]);
    let before = files(rig.node.cas().root_dir());
    for bytes in [&truth, &missing] {
        let context = ViewContext { viewer: &rig.viewer, policy: &rig.policy, usage: &rig.usage };
        assert!(matches!(rig.node.capture_prover_period_source(&rig.credential, 501, &rig.scope,
            &ProverSourceCapture { key: "invalid", bytes, restrictions: &restrictions(bytes) }, &context),
            Err(ProverMeasurementError::Invalid(_))));
    }
    let agent = owner(&mut rig.node, CallerSurface::Agent);
    let context = ViewContext { viewer: &rig.viewer, policy: &rig.policy, usage: &rig.usage };
    assert!(matches!(rig.node.capture_prover_period_source(&agent, 501, &rig.scope,
        &ProverSourceCapture { key: "agent", bytes: &original, restrictions: &restrictions(&original) }, &context),
        Err(ProverMeasurementError::Authorization(_))));
    assert_eq!(rig.node.ledger().head(ContextId::CellSrc).seq, 0);
    assert_eq!(files(rig.node.cas().root_dir()), before);
}

#[test]
fn authenticated_dispatch_uses_source_values_and_revocation_withholds_the_same_cut() {
    let bytes = document(1, None, 10_000_000);
    let mut rig = Rig::new(&[&bytes]); let source = rig.capture(&bytes, "dispatch-source", 0);
    let committed = rig.admit(&source, "dispatch-period", 100);
    rig.configure_reader();
    let reply = rig.dispatch(&committed.anchor, None);
    assert!(reply.envelope.refusal().is_none(), "{}", reply.human);
    let data = reply.envelope.data();
    assert_eq!(data["origin"], text("synthetic_scenario"));
    assert_eq!(data["source_sha256"], text(source.source_sha256().to_hex()));
    assert_eq!(data["residual_dth"], object([("numerator", text("20000")), ("denominator", text("1"))]));
    assert_eq!(data["screen_only"], JsonValue::Bool(true));
    assert_eq!(data["allocation_binding_refusal"], number(144));
    let forged = rig.dispatch(&committed.anchor, Some(("receipts", text("999999999"))));
    assert_eq!(forged.envelope.refusal().unwrap().code(), 201);
    let cause = rig.dispatch(&committed.anchor, Some(("purpose", text("attribute-cause"))));
    assert_eq!(cause.envelope.refusal().unwrap().code(), 104);
    let before = rig.node.ledger().head(ContextId::CellMeas);
    for grant in &mut rig.grants { grant.forms.remove(&DisclosureForm::FreeText); }
    rig.refresh(2); rig.configure_reader();
    let denied = rig.dispatch(&committed.anchor, None);
    assert_eq!(denied.envelope.refusal().unwrap().code(), 270);
    assert!(!denied.envelope.data().contains_key("observations"));
    assert!(!denied.envelope.data().contains_key("source_sha256"));
    assert_eq!(rig.node.ledger().head(ContextId::CellMeas), before);
}
