//! A signed, witnessed receipt for a daemon-generated (freshly blinded) commitment.
//! Check timing before any outcome exists, then audit the original retained envelope.
use super::*;
use std::sync::{Arc, atomic::AtomicI64};
use fpline_core::{Digest, hash::sha256_bytes};
use fpline_forecast::{
    ed25519_pubkey_from_seed, sign_ed25519,
    transparency::{LogReceiptProof, PinnedLog},
};
use fpline_service::{clock::RecordClock, forecast_log::ForecastLogPolicies};

const PINNED: i64 = 1_400_000_000;
const REGISTERED: i64 = 1_500_000_000;
const CUTOFF: i64 = 1_600_000_000;
const RECEIPT: i64 = 1_900_000_000;
const DISCLOSED: i64 = 2_100_000_000;
const LOG_ID: &str = "fixture-independent-log";

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    let mut out = String::new();
    for byte in bytes { write!(&mut out, "{byte:02x}").unwrap(); }
    out
}

struct Clock(Arc<AtomicI64>);
impl RecordClock for Clock {
    fn observe(&self) -> Result<TimeEvidence, String> {
        TimeEvidence::new(TimeSource::Manual, Instant::from_unix_seconds(self.0.load(Ordering::SeqCst)), Some(0))
            .map_err(|e| e.to_string())
    }
}

fn reopen(path: &Path, clock: &Arc<AtomicI64>) -> ServiceNode {
    ServiceNode::open_with_clock(ProcessRole::Daemon, path, world(), *hash(b"native-log-service").as_bytes(),
        None, Box::new(Clock(Arc::clone(clock)))).unwrap()
}

fn keys(witness_seed: u8) -> ([u8; 32], [u8; 32]) {
    ([11; 32], [witness_seed; 32])
}

fn try_install(node: &mut ServiceNode, witness_seed: u8) -> Result<PinnedLog, String> {
    let (log, witness) = keys(witness_seed);
    let log = ed25519_pubkey_from_seed(&log);
    let witness = ed25519_pubkey_from_seed(&witness);
    let root = sha256_bytes(b"");
    let policy = PinnedLog::new(LOG_ID, log, witness, 0, root, PINNED).unwrap();
    let entry = JsonValue::Object(BTreeMap::from([
        ("question_id".into(), JsonValue::string("Q-REPLAY")),
        ("log_id".into(), JsonValue::string(LOG_ID)),
        ("log_key".into(), JsonValue::string(hex(&log))),
        ("witness_key".into(), JsonValue::string(hex(&witness))),
        ("pinned_size".into(), JsonValue::unsigned(0)),
        ("pinned_root".into(), JsonValue::string(hex(&root))),
        ("pinned_at_unix_secs".into(), JsonValue::Number(PINNED.to_string())),
    ]));
    let config = JsonValue::Object(BTreeMap::from([
        ("schema".into(), JsonValue::string("fpline.forecast-log-policies/1")),
        ("logs".into(), JsonValue::Array(vec![entry])),
    ]));
    node.install_forecast_log_policies(ForecastLogPolicies::parse(&json::encode(&config).unwrap()).unwrap())?;
    Ok(policy)
}

fn install(node: &mut ServiceNode, witness_seed: u8) -> PinnedLog {
    try_install(node, witness_seed).unwrap()
}

fn sign(policy: &PinnedLog, commitment: Digest) -> Vec<u8> {
    sign_at(policy, commitment, RECEIPT)
}

fn sign_at(policy: &PinnedLog, commitment: Digest, nominal: i64) -> Vec<u8> {
    let (log, witness) = keys(27);
    let mut leaf = [0;33];
    leaf[1..].copy_from_slice(commitment.as_bytes());
    let mut proof = LogReceiptProof { commitment, root: sha256_bytes(&leaf), leaf_index: 0, tree_size: 1,
        receipt_unix_secs: nominal, earliest_unix_secs: nominal - 1, latest_unix_secs: nominal + 1,
        log_signature: [0;64], witness_signature: [0;64], inclusion_path: vec![], consistency_path: vec![] };
    proof.log_signature = sign_ed25519(&log, &proof.checkpoint_signing_bytes(policy)).1;
    proof.witness_signature = sign_ed25519(&witness, &proof.witness_signing_bytes(policy)).1;
    proof.encode().unwrap()
}

fn show(node: &mut ServiceNode, who: &SessionCredential, id: &str,
    proof: Option<&[u8]>, cut: Option<&str>) -> ServiceReply {
    let mut args = BTreeMap::from([
        ("registration_id".into(), JsonValue::string(id)), ("verify_receipt".into(), JsonValue::Bool(true)),
    ]);
    if let Some(bytes) = proof { args.insert("log_proof_hex".into(), JsonValue::string(hex(bytes))); }
    if let Some(anchor) = cut { args.insert("as_of".into(), JsonValue::string(anchor)); }
    call(node, who, "forecast.show", args)
}

fn assert_timing(reply: &ServiceReply, source: &str) {
    assert_eq!(reply.exit, ExitCode::Ok, "{}", reply.human);
    let data = reply.envelope.data();
    assert_eq!(data["receipt_authentication"].as_str(), Some("timing_verified"));
    assert_eq!(data["receipt_source"].as_str(), Some(source));
    assert_eq!(data["counted_eligible"], JsonValue::Bool(false));
    assert_eq!(data["receipt_latest_unix_secs"], JsonValue::Number((RECEIPT + 1).to_string()));
    assert!(data.get("source_observation_digest").is_none());
}

fn withheld(reply: &ServiceReply) {
    assert_ne!(reply.exit, ExitCode::Ok, "{}", reply.human);
    for name in ["opening", "receipt_latest_unix_secs", "receipt_authentication", "original_resolution"] {
        assert!(reply.envelope.data().get(name).is_none(), "refusal exposed {name}");
    }
}

fn register_with_policy(node: &mut ServiceNode, who: &SessionCredential, policy: &PinnedLog)
    -> (String, Digest, String) {
    let mut args = registration_args("gaussian");
    let mut rule = fixture_resolution_policy();
    rule.insert("time_policy".into(), JsonValue::string(policy.policy_digest().to_hex()));
    rule.insert("information_cutoff_unix_secs".into(), JsonValue::Number(CUTOFF.to_string()));
    args.insert("resolution_policy".into(), JsonValue::Object(rule));
    let registration = call(node, who, "forecast.register", args);
    assert_eq!(registration.exit, ExitCode::Ok, "{}", registration.human);
    let id = registration.envelope.data()["registration_id"].as_str().unwrap().to_owned();
    let digest = Digest::parse_hex(registration.envelope.data()["commitment_digest"].as_str().unwrap()).unwrap();
    let before = registration.envelope.anchor().unwrap().to_owned();
    (id, digest, before)
}

#[test]
fn native_log_authenticates_a_pending_commitment_and_replays_its_retained_receipt_at_the_same_cut() {
    let path = scratch("native-log");
    let clock = Arc::new(AtomicI64::new(REGISTERED));
    let mut node = reopen(&path, &clock);
    let policy = install(&mut node, 27);
    let who = owner(&mut node);
    let pinned_head = node.ledger().head(ContextId::CellFcst);
    assert!(pinned_head.seq > 0);
    let mut unknown_policy = fixture_resolution_policy();
    unknown_policy.insert("information_cutoff_unix_secs".into(), JsonValue::Number(CUTOFF.to_string()));
    let mut unknown_args = registration_args("gaussian");
    unknown_args.insert("resolution_policy".into(), JsonValue::Object(unknown_policy));
    let rejected = call(&mut node, &who, "forecast.register", unknown_args);
    assert_ne!(rejected.exit, ExitCode::Ok);
    assert_eq!(node.ledger().head(ContextId::CellFcst), pinned_head);
    let (id, digest, before) = register_with_policy(&mut node, &who, &policy);
    let proof = sign(&policy, digest);
    withheld(&show(&mut node, &who, &id, Some(&proof), Some(&before)));

    // Advance the retained ledger cut with a different question, before the
    // original target period or its resolving observation.
    clock.store(RECEIPT + 10, Ordering::SeqCst);
    let mut other = registration_args("gaussian");
    other.insert("question_id".into(), JsonValue::string("Q-OTHER"));
    let later = call(&mut node, &who, "forecast.register", other);
    assert_eq!(later.exit, ExitCode::Ok, "{}", later.human);
    let pending = later.envelope.anchor().unwrap().to_owned();
    let head = node.ledger().head(ContextId::CellFcst);
    let check = show(&mut node, &who, &id, Some(&proof), Some(&pending));
    assert_timing(&check, "submitted");
    withheld(&show(&mut node, &who, &id, None, Some(&pending)));
    let mut corrupt = proof.clone(); corrupt[102] ^= 1;
    withheld(&show(&mut node, &who, &id, Some(&corrupt), Some(&pending)));
    let outsider = node.sessions_mut().issue("different-operator", [ServiceRoleCap::PublicRead, ServiceRoleCap::OperatorRead].into_iter().collect(),
        CallerSurface::InteractiveHuman, "fplined", 501);
    withheld(&show(&mut node, &outsider, &id, Some(&proof), Some(&pending)));
    assert_eq!(node.ledger().head(ContextId::CellFcst), head);

    clock.store(DISCLOSED + 10, Ordering::SeqCst);
    let mut args = resolution_args(&id, &digest.to_hex(), true);
    for (key, value) in [
        ("log_id", JsonValue::string(LOG_ID)), ("checkpoint_index", JsonValue::unsigned(1)),
        ("trust_anchor_digest", JsonValue::string(policy.policy_digest().to_hex())),
        ("receipt_token_digest", JsonValue::string(hash(&proof).to_hex())),
        ("proof_hex", JsonValue::string(hex(&proof))), ("outcome_value", JsonValue::string("0.5")),
    ] { args.insert(key.into(), value); }
    let resolved = call(&mut node, &who, "forecast.resolve", args);
    assert_eq!(resolved.exit, ExitCode::Ok, "{}", resolved.human);
    let cut = resolved.envelope.anchor().unwrap().to_owned();
    assert_timing(&show(&mut node, &who, &id, None, Some(&cut)), "retained_resolution");
    // A later retained outcome must not affect a historical pending read.
    let question = |anchor: &str| BTreeMap::from([
        ("question_id".into(), JsonValue::string("Q-RATES-08")),
        ("registration_id".into(), JsonValue::string(&id)),
        ("as_of".into(), JsonValue::string(anchor)),
    ]);
    let heads = node.ledger().all_heads();
    let timing = call(&mut node, &who, "question.run", question(&cut));
    assert_eq!(timing.exit, ExitCode::Ok, "{}", timing.human);
    let JsonValue::Array(steps) = &timing.envelope.data()["steps"] else { panic!("missing steps") };
    let status = steps[0].get("envelope").unwrap().get("data").unwrap();
    assert_eq!(status.get("receipt_authentication"), Some(&JsonValue::string("timing_verified")));
    assert_eq!(status.get("receipt_latest_unix_secs"), Some(&JsonValue::Number((RECEIPT + 1).to_string())));
    assert!(status.get("opening").is_none());
    assert!(status.get("registration").is_none());
    for (reader, anchor) in [(&who, &pending), (&outsider, &cut)] {
        let blocked = call(&mut node, reader, "question.run", question(anchor));
        withheld(&blocked);
        let JsonValue::Array(steps) = &blocked.envelope.data()["steps"] else { panic!("missing forecast step") };
        assert_eq!(steps.len(), 1);
        assert_eq!(steps[0].get("verb"), Some(&JsonValue::string("forecast.show")));
        assert_eq!(steps[0].get("ok"), Some(&JsonValue::Bool(false)));
        let inner = steps[0].get("envelope").unwrap().get("data").unwrap();
        for name in ["opening", "registration", "receipt_latest_unix_secs", "receipt_authentication", "original_resolution"] {
            assert!(inner.get(name).is_none(), "forecast step exposed {name}");
        }
    }
    assert_eq!(heads, node.ledger().all_heads());
    withheld(&show(&mut node, &who, &id, None, Some(&pending)));
    assert_timing(&show(&mut node, &who, &id, Some(&proof), Some(&pending)), "submitted");

    drop(node);
    let mut node = reopen(&path, &clock);
    let who = owner(&mut node);
    withheld(&show(&mut node, &who, &id, None, Some(&cut)));
    assert!(try_install(&mut node, 29).is_err());
    withheld(&show(&mut node, &who, &id, None, Some(&cut)));
    install(&mut node, 27);
    assert_timing(&show(&mut node, &who, &id, None, Some(&cut)), "retained_resolution");
}

fn record(node: &mut ServiceNode, who: &SessionCredential, id: &str, proof: &[u8],
    key: &str, anchor: &str) -> ServiceReply {
    node.dispatch(ServiceRequest { credential: who.clone(), peer_uid: 501, audience: "fplined".into(),
        verb: "forecast.receipt.record".into(), idempotency_key: Some(key.into()),
        args: BTreeMap::from([
            ("registration_id".into(), JsonValue::string(id)),
            ("log_proof_hex".into(), JsonValue::string(hex(proof))),
            ("expect_anchor".into(), JsonValue::string(anchor)),
        ]) })
}

#[test]
fn pending_receipt_is_durable_and_resolution_inherits_the_exact_proof() {
    let path = scratch("pending-receipt");
    let clock = Arc::new(AtomicI64::new(REGISTERED));
    let mut node = reopen(&path, &clock);
    let policy = install(&mut node, 27);
    let who = owner(&mut node);
    let (id, digest, before) = register_with_policy(&mut node, &who, &policy);
    let key = format!("fpline1:{}:fc:C999001:{id}:receipt:g0", world());
    let proof = sign(&policy, digest);
    let first = node.ledger().head(ContextId::CellFcst);
    let early = record(&mut node, &who, &id, &proof, &key, &before);
    assert_ne!(early.exit, ExitCode::Ok);
    assert_eq!(node.ledger().head(ContextId::CellFcst), first);
    clock.store(RECEIPT + 10, Ordering::SeqCst);
    let stored = record(&mut node, &who, &id, &proof, &key, &before);
    assert_timing(&stored, "retained_commitment");
    assert_eq!(stored.envelope.data()["already_prepared"], JsonValue::Bool(false));
    let receipt_root = stored.envelope.data()["cas_blake3"].clone();
    let receipt_cut = stored.envelope.anchor().unwrap().to_owned();
    assert_eq!(stored.envelope.data()["receipt_proof_digest"].as_str(), Some(hash(&proof).to_hex().as_str()));
    let attached = node.ledger().head(ContextId::CellFcst);
    assert_eq!(attached.seq, first.seq + 1);
    assert_timing(&show(&mut node, &who, &id, None, Some(&receipt_cut)), "retained_commitment");
    withheld(&show(&mut node, &who, &id, None, Some(&before)));

    // A new independently signed time for the very same leaf cannot replace
    // the first receipt, whether the caller reuses the request key or changes it.
    let replacement = sign_at(&policy, digest, RECEIPT + 2);
    for request_key in [&key, &format!("fpline1:{}:fc:C999001:{id}:receipt:g1", world())] {
        let conflicting = record(&mut node, &who, &id, &replacement, request_key, &before);
        assert_ne!(conflicting.exit, ExitCode::Ok);
    }
    assert_eq!(node.ledger().head(ContextId::CellFcst), attached);
    drop(node);
    let sidecar = path.join("idempotency").join("idempotency.json");
    fs::rename(&sidecar, sidecar.with_extension("before-restart")).unwrap();

    let mut node = reopen(&path, &clock);
    install(&mut node, 27);
    let who = owner(&mut node);
    let replay = record(&mut node, &who, &id, &proof, &key, &before);
    assert_timing(&replay, "retained_commitment");
    assert_eq!(replay.envelope.data()["already_prepared"], JsonValue::Bool(true));
    assert_eq!(replay.envelope.data()["cas_blake3"], receipt_root);
    assert_eq!(node.ledger().head(ContextId::CellFcst), attached);

    clock.store(DISCLOSED + 10, Ordering::SeqCst);
    let resolved = call(&mut node, &who, "forecast.resolve", BTreeMap::from([
        ("registration_id".into(), JsonValue::string(&id)),
        ("disclosure_unix_secs".into(), JsonValue::Number(DISCLOSED.to_string())),
        ("disclosure_locator".into(), JsonValue::string("fixture:forecast-recovery")),
        ("observation_source_digest".into(), JsonValue::string(hash(b"synthetic-observation").to_hex())),
        ("outcome_value".into(), JsonValue::string("0.5")),
    ]));
    assert_eq!(resolved.exit, ExitCode::Ok, "{}", resolved.human);
    let final_cut = resolved.envelope.anchor().unwrap().to_owned();
    let final_read = show(&mut node, &who, &id, None, Some(&final_cut));
    assert_eq!(final_read.exit, ExitCode::Ok, "{}", final_read.human);
    assert_eq!(final_read.envelope.data()["receipt_proof_digest"].as_str(), Some(hash(&proof).to_hex().as_str()));
    let payload = &node.ledger().batches_for(ContextId::CellFcst).last().unwrap().deltas[0].payload;
    let original = json::parse(payload).unwrap();
    assert_eq!(original.get("proof_hex").and_then(JsonValue::as_str), Some(hex(&proof).as_str()));
    assert_timing(&show(&mut node, &who, &id, None, Some(&receipt_cut)), "retained_commitment");
    let final_head = node.ledger().head(ContextId::CellFcst);
    assert_timing(&record(&mut node, &who, &id, &proof, &key, &before), "retained_commitment");
    assert_eq!(node.ledger().head(ContextId::CellFcst), final_head);
}
