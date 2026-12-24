//! Owner record time is sampled before persistence and survives retry and restart.
#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicUsize, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use fpline_core::{DeploymentId, Opid, WorldId, hash::hash};
use fpline_envelope::{ExitCode, JsonValue, json};
use fpline_ledger::{ContextId, DeltaRecord};
use fpline_runtime::storage::DurabilityClass;
use fpline_service::clock::RecordClock;
use fpline_service::{
    CallerSurface, ProcessRole, ServiceNode, ServiceReply, ServiceRequest,
    ServiceRoleCap, SessionCredential,
};
use fpline_time::{Instant, TimeEvidence, TimeSource};

const RECORD_SECONDS: i64 = 1_796_600_123;
const RECORD_BOUND: u64 = 17;

/// Advances on every successful observation, making a second sample observable.
#[derive(Clone)]
struct ControlledClock {
    seconds: Arc<AtomicI64>,
    failing: Arc<AtomicBool>,
    calls: Arc<AtomicUsize>,
}

impl ControlledClock {
    fn new(seconds: i64) -> Self {
        Self {
            seconds: Arc::new(AtomicI64::new(seconds)),
            failing: Arc::new(AtomicBool::new(false)),
            calls: Arc::new(AtomicUsize::new(0)),
        }
    }

    fn set_time(&self, seconds: i64) {
        self.seconds.store(seconds, Ordering::SeqCst);
    }

    fn set_failing(&self, failing: bool) {
        self.failing.store(failing, Ordering::SeqCst);
    }

    fn calls(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }
}

impl RecordClock for ControlledClock {
    fn observe(&self) -> Result<TimeEvidence, String> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        if self.failing.load(Ordering::SeqCst) {
            return Err("controlled record clock unavailable".into());
        }
        Ok(evidence(self.seconds.fetch_add(1, Ordering::SeqCst)))
    }
}

fn evidence(seconds: i64) -> TimeEvidence {
    TimeEvidence::new(
        TimeSource::DeviceRtc,
        Instant::from_unix_seconds(seconds),
        Some(RECORD_BOUND),
    )
    .expect("bounded test clock")
}

fn scratch(label: &str) -> PathBuf {
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "fpline-record-time-{label}-{}-{nanos}", std::process::id(),
    ));
    fs::create_dir(&dir).expect("unique test directory");
    dir
}

fn world() -> WorldId {
    WorldId::ShadowOperator {
        deployment: DeploymentId::new("recordclock").unwrap(),
        opid: Opid::new(1).unwrap(),
    }
}

fn open(dir: &Path, clock: &ControlledClock) -> ServiceNode {
    ServiceNode::open_with_clock(
        ProcessRole::Daemon, dir, world(), [31; 32], None, Box::new(clock.clone()),
    )
    .expect("open service with controlled record clock")
}

fn credential(node: &mut ServiceNode) -> SessionCredential {
    node.sessions_mut().issue(
        "clock-test-owner",
        [
            ServiceRoleCap::PublicRead, ServiceRoleCap::OperatorRead,
            ServiceRoleCap::FilingWrite, ServiceRoleCap::Owner, ServiceRoleCap::RepairAdmin,
        ].into_iter().collect(),
        CallerSurface::InteractiveHuman,
        "fplined",
        501,
    )
}

fn filing_request(credential: &SessionCredential, fact_id: &str) -> ServiceRequest {
    ServiceRequest {
        credential: credential.clone(),
        peer_uid: 501,
        audience: "fplined".into(),
        verb: "filing.ingest".into(),
        args: BTreeMap::from([
            ("fact_id".into(), JsonValue::string(fact_id)),
            ("company_id".into(), JsonValue::string("C000412")),
            ("form_kind".into(), JsonValue::string("FORM-6")),
            ("report_year".into(), JsonValue::unsigned(2024)),
            ("schedule".into(), JsonValue::string("S700")),
            ("line_code".into(), JsonValue::string("L09")),
            ("amount_unit".into(), JsonValue::string("USD")),
            ("amount_mantissa".into(), JsonValue::string("12")),
            ("amount_scale".into(), JsonValue::unsigned(0)),
        ]),
        idempotency_key: Some(format!("record-clock-{fact_id}")),
    }
}

fn assert_ok(reply: &ServiceReply) {
    assert_eq!(reply.exit, ExitCode::Ok, "{}", reply.human);
}

fn assert_clock_refusal(reply: &ServiceReply) {
    assert_eq!(reply.exit, ExitCode::Degraded, "{}", reply.human);
    let refusal = reply.envelope.refusal().expect("clock refusal");
    assert_eq!(refusal.code(), 542);
    assert_eq!(refusal.title(), "WriterDegraded");
    assert!(refusal.why().starts_with("ClockUnavailable: "), "{}", refusal.why());
}

/// Capture bytes and directory names, including staged files and OB-SEAL records.
fn durable_tree(root: &Path) -> BTreeMap<PathBuf, Option<Vec<u8>>> {
    fn visit(root: &Path, dir: &Path, out: &mut BTreeMap<PathBuf, Option<Vec<u8>>>) {
        for entry in fs::read_dir(dir).expect("read durable directory") {
            let entry = entry.expect("read durable entry");
            let path = entry.path();
            let relative = path.strip_prefix(root).unwrap().to_owned();
            let kind = entry.file_type().unwrap();
            if kind.is_dir() {
                out.insert(relative, None);
                visit(root, &path, out);
            } else {
                assert!(kind.is_file(), "unexpected test storage entry: {path:?}");
                out.insert(relative, Some(fs::read(path).unwrap()));
            }
        }
    }
    let mut out = BTreeMap::new();
    visit(root, root, &mut out);
    out
}

fn assert_anchor_time(dir: &Path, anchor_id: &str, expected: TimeEvidence) {
    let bytes = fs::read(dir.join("ops").join(format!("{anchor_id}.json"))).unwrap();
    let record = json::parse(&bytes).expect("durable anchor JSON");
    let body = record.get("body").expect("anchor body");
    assert_eq!(
        record.get("body_blake3"),
        Some(&JsonValue::string(hash(&json::encode(body).unwrap()).to_hex())),
    );
    assert_eq!(
        body.get("record_time"),
        Some(&JsonValue::Number(expected.observed_at().unix_seconds().to_string())),
    );
    assert_eq!(body.get("record_source"), Some(&JsonValue::string("device-rtc")));
    assert_eq!(body.get("record_bound"), Some(&JsonValue::unsigned(expected.offset_bound())));
    assert_eq!(
        body.get("observed_at"),
        Some(&JsonValue::Number(expected.observed_at().unix_seconds().to_string())),
    );
}

#[test]
fn filing_and_its_anchor_share_one_owner_record_clock_observation() {
    let dir = scratch("one-observation");
    let clock = ControlledClock::new(RECORD_SECONDS - 100);
    let mut node = open(&dir, &clock);
    let credential = credential(&mut node);
    clock.set_time(RECORD_SECONDS);
    let before = clock.calls();

    let mut request = filing_request(&credential, "ff_clock");
    // Request fields cannot replace the trusted owner's record-time evidence.
    request.args.insert("record_time".into(), JsonValue::unsigned(1));
    request.args.insert("record_source".into(), JsonValue::string("ntp"));
    request.args.insert("record_bound".into(), JsonValue::unsigned(0));
    let reply = node.dispatch(request);
    assert_ok(&reply);
    assert_eq!(clock.calls(), before + 1, "the anchor must reuse the batch observation");

    let batch = node.ledger().batches_for(ContextId::CellFil).last().unwrap();
    assert_eq!(batch.record_time, evidence(RECORD_SECONDS));
    let delta = &batch.deltas[0];
    let (_, source) = node.cas().get_verified(delta.cas_root.unwrap()).unwrap();
    assert_eq!(source, delta.payload);
    assert_anchor_time(&dir, reply.envelope.anchor().unwrap(), batch.record_time);
}

#[cfg(feature = "m0")]
#[test]
fn canonical_extracted_ids_refuse_before_clock_dedup_and_persistence() {
    let dir = scratch("reserved-filing-identity");
    let clock = ControlledClock::new(RECORD_SECONDS - 100);
    let mut node = open(&dir, &clock);
    let credential = credential(&mut node);
    clock.set_time(RECORD_SECONDS);

    let legacy = filing_request(&credential, "ff_input_a");
    let existing_key = legacy.idempotency_key.clone();
    assert_ok(&node.dispatch(legacy));

    clock.set_failing(true);
    let calls = clock.calls();
    let heads = node.ledger().all_heads();
    let roots = node.cas().published_roots().clone();
    let obligations = node.cas().obligations().clone();
    let files = durable_tree(&dir);
    let fresh_key = Some("reserved-filing-identity-fresh".to_owned());

    for (fact_id, key) in [
        (format!("ff_{}", hash(b"reserved source-backed filing").to_hex()), existing_key.clone()),
        (format!("  ff_{}  ", hash(b"whitespace-wrapped canonical filing").to_hex()), existing_key.clone()),
        (format!("ff_{}", "0".repeat(64)), existing_key),
        (format!("ff_{}", "f".repeat(64)), fresh_key.clone()),
    ] {
        let mut request = filing_request(&credential, &fact_id);
        request.idempotency_key = key;
        let refused = node.dispatch(request);
        assert_eq!(refused.exit, ExitCode::Usage, "{}", refused.human);
        let refusal = refused.envelope.refusal().expect("reserved identity refusal");
        assert_eq!(refusal.code(), 201);
        assert_eq!(refusal.title(), "ReservedFilingIdentity");
        assert_eq!(clock.calls(), calls, "reserved identities refuse before sampling time");
        assert_eq!(node.ledger().all_heads(), heads);
        assert_eq!(node.cas().published_roots(), &roots);
        assert_eq!(node.cas().obligations(), &obligations);
        assert_eq!(durable_tree(&dir), files, "reserved identities must not persist any state");
    }

    // The rejected fresh key remains available to the supported scalar route.
    clock.set_failing(false);
    clock.set_time(RECORD_SECONDS + 50);
    let mut legacy = filing_request(&credential, "ff_input_b");
    legacy.idempotency_key = fresh_key;
    let accepted = node.dispatch(legacy);
    assert_ok(&accepted);
    assert_eq!(accepted.envelope.data()["already_prepared"], JsonValue::Bool(false));
}

#[test]
fn committed_evidence_survives_restart_and_replay_with_a_failed_clock() {
    let dir = scratch("replay-restart");
    let clock = ControlledClock::new(RECORD_SECONDS - 100);
    let mut node = open(&dir, &clock);
    let mut credential = credential(&mut node);
    clock.set_time(RECORD_SECONDS);
    let first = node.dispatch(filing_request(&credential, "ff_replay"));
    assert_ok(&first);
    let original = node.ledger().batches_for(ContextId::CellFil)[0].clone();
    let anchor_id = first.envelope.anchor().unwrap().to_owned();
    let anchor_path = dir.join("ops").join(format!("{anchor_id}.json"));
    let original_anchor_bytes = fs::read(&anchor_path).unwrap();

    for restarted in [false, true] {
        if restarted {
            clock.set_failing(false);
            clock.set_time(RECORD_SECONDS + 500);
            drop(node);
            node = open(&dir, &clock);
            credential = self::credential(&mut node);
        }
        assert_eq!(node.ledger().batches_for(ContextId::CellFil), std::slice::from_ref(&original));
        assert_eq!(fs::read(&anchor_path).unwrap(), original_anchor_bytes);
        assert_anchor_time(&dir, &anchor_id, original.record_time);

        clock.set_failing(true);
        let calls = clock.calls();
        let heads = node.ledger().all_heads();
        let files = durable_tree(&dir);
        let replay = node.dispatch(filing_request(&credential, "ff_replay"));
        assert_ok(&replay);
        assert_eq!(replay.envelope.data()["already_prepared"], JsonValue::Bool(true));
        assert_eq!(clock.calls(), calls, "replay must not require a new clock observation");
        assert_eq!(node.ledger().all_heads(), heads);
        assert_eq!(node.ledger().batches_for(ContextId::CellFil), std::slice::from_ref(&original));
        assert_eq!(durable_tree(&dir), files, "replay must not republish durable evidence");
    }
}

#[test]
fn unavailable_or_backward_clock_refuses_before_cas_ledger_or_anchor_changes() {
    for fault in ["unavailable", "backward"] {
        let dir = scratch(fault);
        let clock = ControlledClock::new(RECORD_SECONDS - 100);
        let mut node = open(&dir, &clock);
        let credential = credential(&mut node);
        clock.set_time(RECORD_SECONDS);
        assert_ok(&node.dispatch(filing_request(&credential, "ff_seed")));

        if fault == "unavailable" {
            clock.set_failing(true);
        } else {
            clock.set_time(RECORD_SECONDS - 1);
        }
        let calls = clock.calls();
        let heads = node.ledger().all_heads();
        let roots = node.cas().published_roots().clone();
        let obligations = node.cas().obligations().clone();
        let files = durable_tree(&dir);

        let refused = node.dispatch(filing_request(&credential, "ff_after_fault"));
        assert_clock_refusal(&refused);
        assert_eq!(clock.calls(), calls + 1);
        assert_eq!(node.ledger().all_heads(), heads);
        assert_eq!(node.cas().published_roots(), &roots);
        assert_eq!(node.cas().obligations(), &obligations);
        assert_eq!(durable_tree(&dir), files, "{fault} must refuse before any durable write");

        // A refusal must not consume the idempotency key or poison the writer.
        clock.set_failing(false);
        clock.set_time(RECORD_SECONDS + 50);
        let recovered = node.dispatch(filing_request(&credential, "ff_after_fault"));
        assert_ok(&recovered);
        assert_eq!(recovered.envelope.data()["already_prepared"], JsonValue::Bool(false));
        assert_eq!(node.ledger().head(ContextId::CellFil).seq, heads[&ContextId::CellFil].seq + 1);
    }
}

#[test]
fn record_time_cannot_precede_a_committed_head_in_another_context() {
    let dir = scratch("other-context");
    let clock = ControlledClock::new(RECORD_SECONDS - 100);
    let mut node = open(&dir, &clock);
    let credential = credential(&mut node);
    clock.set_time(RECORD_SECONDS);
    assert_ok(&node.dispatch(filing_request(&credential, "ff_before_audit")));

    // CELL-AUD is outside M0_CONTEXTS: a filing-only or M0-only check misses it.
    node.ledger_mut().append_batch(
        ContextId::CellAud,
        "clock-audit-1",
        "fplined-CELL-AUD",
        "record-clock-test",
        hash(b"record-clock-test-stack"),
        DurabilityClass::Durable,
        vec![DeltaRecord {
            subject: "clock-audit".into(),
            kind: "clock.test.audit".into(),
            lane: "operator".into(),
            cas_root: None,
            refs: vec![],
            payload: b"{}".to_vec(),
        }],
        vec![],
        Some(evidence(RECORD_SECONDS + 200)),
    ).expect("commit real audit head");

    clock.set_time(RECORD_SECONDS + 100);
    let heads = node.ledger().all_heads();
    let files = durable_tree(&dir);
    let refused = node.dispatch(filing_request(&credential, "ff_after_audit"));
    assert_clock_refusal(&refused);
    assert!(refused.human.contains("CELL-AUD"), "{}", refused.human);
    assert_eq!(node.ledger().all_heads(), heads);
    assert_eq!(durable_tree(&dir), files);
}

#[test]
fn owner_decision_legal_date_and_record_time_remain_distinct() {
    for explicit_date in [true, false] {
        let dir = scratch(if explicit_date { "legal-date" } else { "default-decision-date" });
        let clock = ControlledClock::new(RECORD_SECONDS - 100);
        let mut node = open(&dir, &clock);
        let credential = credential(&mut node);
        clock.set_time(RECORD_SECONDS);
        let calls = clock.calls();
        let mut args = BTreeMap::from([
            ("open_id".into(), JsonValue::string("OPEN-010")),
            ("decision".into(), JsonValue::string("Allow the recorded fixture scope.")),
            ("evidence".into(), JsonValue::string(hash(b"record-clock-owner-evidence").to_hex())),
        ]);
        let expected_date = if explicit_date {
            args.insert("decided_at".into(), JsonValue::string("2025-01-01"));
            "2025-01-01".to_owned()
        } else {
            let utc = Instant::from_unix_seconds(RECORD_SECONDS).to_utc().unwrap();
            format!("{}T{}Z", utc.date(), utc.time())
        };
        let reply = node.dispatch(ServiceRequest {
            credential,
            peer_uid: 501,
            audience: "fplined".into(),
            verb: "open.resolve".into(),
            args,
            idempotency_key: Some(format!(
                "fpline1:{}:odr:OPEN-010:decision:NT:g0", world(),
            )),
        });
        assert_ok(&reply);
        assert_eq!(clock.calls(), calls + 1);
        let batch = &node.ledger().batches_for(ContextId::CellDec)[0];
        assert_eq!(batch.record_time, evidence(RECORD_SECONDS));
        let payload = json::parse(&batch.deltas[0].payload).unwrap();
        assert_eq!(payload.get("decided_at"), Some(&JsonValue::string(expected_date)));
        assert_anchor_time(&dir, reply.envelope.anchor().unwrap(), batch.record_time);
    }
}

#[test]
fn reviewed_generation_roll_checks_clock_before_switch_and_reuses_one_observation() {
    let dir = scratch("repair-clock");
    let clock = ControlledClock::new(RECORD_SECONDS - 100);
    let mut node = open(&dir, &clock);
    let credential = credential(&mut node);
    clock.set_time(RECORD_SECONDS);
    assert_ok(&node.dispatch(filing_request(&credential, "ff_repair_first")));
    clock.set_time(RECORD_SECONDS + 200);
    assert_ok(&node.dispatch(filing_request(&credential, "ff_repair_second")));
    let original_batches = node.ledger().batches_for(ContextId::CellFil).to_vec();
    let original_path = node.ledger().active_segment_path(ContextId::CellFil);
    let original_bytes = fs::read(&original_path).unwrap();

    // A reviewed healthy generation roll retains both committed filings.
    let prepared = node.dispatch(ServiceRequest {
        credential: credential.clone(),
        peer_uid: 501,
        audience: "fplined".into(),
        verb: "repair.prepare".into(),
        args: BTreeMap::from([("context".into(), JsonValue::string("CELL-FIL"))]),
        idempotency_key: Some("fpline1:sho.recordclock.1:rep:CELL-FIL:repair:p1:g0".into()),
    });
    assert_ok(&prepared);
    assert_eq!(prepared.envelope.data()["verified_prefix_seq"], JsonValue::unsigned(2));
    let digest = prepared.envelope.data()["plan_digest"].as_str().unwrap().to_owned();
    let run = || ServiceRequest {
        credential: credential.clone(),
        peer_uid: 501,
        audience: "fplined".into(),
        verb: "repair.run".into(),
        args: BTreeMap::from([("digest".into(), JsonValue::string(&digest))]),
        idempotency_key: Some("fpline1:sho.recordclock.1:rep:CELL-FIL:repair:r1:g0".into()),
    };

    let heads = node.ledger().all_heads();
    let prepared_files = durable_tree(&dir);
    for unavailable in [true, false] {
        clock.set_failing(unavailable);
        // This is later than the first filing, but earlier than the second
        // filing retained by the plan, so it cannot timestamp the repaired cut.
        clock.set_time(RECORD_SECONDS + 100);
        let calls = clock.calls();
        let refused = node.dispatch(run());
        assert_clock_refusal(&refused);
        assert_eq!(clock.calls(), calls + 1);
        assert_eq!(node.ledger().active_segment_path(ContextId::CellFil), original_path);
        assert_eq!(node.ledger().all_heads(), heads);
        assert_eq!(durable_tree(&dir), prepared_files, "clock refusal must precede generation publication");
    }

    clock.set_failing(false);
    clock.set_time(RECORD_SECONDS + 300);
    let calls = clock.calls();
    let repaired = node.dispatch(run());
    assert_ok(&repaired);
    assert_eq!(clock.calls(), calls + 1, "repair and anchor must share one observation");
    assert_eq!(repaired.envelope.data()["already_prepared"], JsonValue::Bool(false));
    let new_path = node.ledger().active_segment_path(ContextId::CellFil);
    assert_ne!(new_path, original_path);
    assert_eq!(fs::read(&original_path).unwrap(), original_bytes, "retain the original generation");
    assert_eq!(fs::read(&new_path).unwrap(), original_bytes, "retain the complete verified prefix");
    assert_eq!(node.ledger().all_heads(), heads);
    assert_eq!(node.ledger().batches_for(ContextId::CellFil), original_batches.as_slice());
    assert_anchor_time(
        &dir, repaired.envelope.anchor().unwrap(), evidence(RECORD_SECONDS + 300),
    );

    // A completed repair can replay without another clock read or generation.
    clock.set_failing(true);
    let calls = clock.calls();
    let repaired_files = durable_tree(&dir);
    let replay = node.dispatch(run());
    assert_ok(&replay);
    assert_eq!(replay.envelope.data()["already_prepared"], JsonValue::Bool(true));
    assert_eq!(clock.calls(), calls);
    assert_eq!(node.ledger().active_segment_path(ContextId::CellFil), new_path);
    assert_eq!(durable_tree(&dir), repaired_files);
}
