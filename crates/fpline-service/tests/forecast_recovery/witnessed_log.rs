//! A signed, witnessed receipt for a daemon-generated (freshly blinded) commitment.
//! Check timing before any outcome exists, then audit the original retained envelope.
use super::*;
use std::sync::{Arc, atomic::AtomicI64};
use ed25519_dalek::{Signer, SigningKey};
use fpline_core::{Digest, hash::sha256_bytes};
use fpline_forecast::transparency::{LogReceiptProof, PinnedLog};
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

fn keys(witness_seed: u8) -> (SigningKey, SigningKey) {
    (SigningKey::from_bytes(&[11;32]), SigningKey::from_bytes(&[witness_seed;32]))
}

fn install(node: &mut ServiceNode, witness_seed: u8) -> PinnedLog {
    let (log, witness) = keys(witness_seed);
    let log = log.verifying_key().to_bytes();
    let witness = witness.verifying_key().to_bytes();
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
    node.install_forecast_log_policies(ForecastLogPolicies::parse(&json::encode(&config).unwrap()).unwrap());
    policy
}

fn sign(policy: &PinnedLog, commitment: Digest) -> Vec<u8> {
    let (log, witness) = keys(27);
    let mut leaf = [0;33];
    leaf[1..].copy_from_slice(commitment.as_bytes());
    let mut proof = LogReceiptProof { commitment, root: sha256_bytes(&leaf), leaf_index: 0, tree_size: 1,
        receipt_unix_secs: RECEIPT, earliest_unix_secs: RECEIPT - 1, latest_unix_secs: RECEIPT + 1,
        log_signature: [0;64], witness_signature: [0;64], inclusion_path: vec![], consistency_path: vec![] };
    proof.log_signature = log.sign(&proof.checkpoint_signing_bytes(policy)).to_bytes();
    proof.witness_signature = witness.sign(&proof.witness_signing_bytes(policy)).to_bytes();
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

#[test]
fn native_log_authenticates_a_pending_commitment_and_replays_its_retained_receipt_at_the_same_cut() {
    let path = scratch("native-log");
    let clock = Arc::new(AtomicI64::new(REGISTERED));
    let mut node = reopen(&path, &clock);
    let policy = install(&mut node, 27);
    let who = owner(&mut node);
    let mut args = registration_args("gaussian");
    let mut rule = fixture_resolution_policy();
    rule.insert("time_policy".into(), JsonValue::string(policy.policy_digest().to_hex()));
    rule.insert("information_cutoff_unix_secs".into(), JsonValue::Number(CUTOFF.to_string()));
    args.insert("resolution_policy".into(), JsonValue::Object(rule));
    let registration = call(&mut node, &who, "forecast.register", args);
    assert_eq!(registration.exit, ExitCode::Ok, "{}", registration.human);
    let id = registration.envelope.data()["registration_id"].as_str().unwrap().to_owned();
    let digest = Digest::parse_hex(registration.envelope.data()["commitment_digest"].as_str().unwrap()).unwrap();
    let before = registration.envelope.anchor().unwrap().to_owned();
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
    let outsider = node.sessions_mut().issue("different-operator", [ServiceRoleCap::OperatorRead].into_iter().collect(),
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
    withheld(&show(&mut node, &who, &id, None, Some(&pending)));
    assert_timing(&show(&mut node, &who, &id, Some(&proof), Some(&pending)), "submitted");

    drop(node);
    let mut node = reopen(&path, &clock);
    let who = owner(&mut node);
    withheld(&show(&mut node, &who, &id, None, Some(&cut)));
    install(&mut node, 29);
    withheld(&show(&mut node, &who, &id, None, Some(&cut)));
    install(&mut node, 27);
    assert_timing(&show(&mut node, &who, &id, None, Some(&cut)), "retained_resolution");
}
