//! A synthetic publisher capture and a MAC-authenticated fixture clock drive the real
//! forecast.register, forecast.resolve, forecast.show, correction and restart paths.

use super::*;
use std::sync::{Arc, atomic::{AtomicBool, AtomicI64}};
use fpline_core::{Digest, hash::keyed_hash};
use fpline_forecast::{
    BlindedCommitment, EventSpace, ForecastOutcome, IndependentTimeReceipt, LedgerForecastError,
    TimeReceiptKind,
};
use fpline_forecast::resolved_score::{
    ResolutionTarget, ResolutionVintage, SourceOutcome, SourceResolution, VerifiedReceiptWindow,
};
use fpline_service::clock::RecordClock;
use fpline_service::forecast_verify::{AuthorizedForecastRead, ForecastReadScope, ForecastReadVerifier};

const START_CLOCK: i64 = 1_500_000_000;
const INFORMATION_CUTOFF: i64 = 1_600_000_000;
const VERIFIED_TIME: i64 = 1_900_000_000;
const TARGET_START: i64 = 2_000_000_000;
const TARGET_END: i64 = 2_010_000_000;
const DISCLOSURE: i64 = 2_020_000_000;
const RESOLUTION_TIME: i64 = 2_030_000_000;
const SEARCH: &str = "fixture: original event publication and mirrors";
const LOCATOR: &str = "fixture:original/event.replay";
const CAPTURE: &[u8] = br#"{"event":"event.replay","occurred":true,"edition":"original-release"}"#;
const KEY: [u8; 32] = [19; 32];

fn time_policy() -> Digest { hash(b"synthetic keyed fixture clock v1") }
fn source_policy() -> Digest { hash(b"synthetic original event capture reader v1") }
fn proof_digest() -> Digest { hash(b"fixture: original disclosure search evidence") }

struct Clock(Arc<AtomicI64>);
impl RecordClock for Clock {
    fn observe(&self) -> Result<TimeEvidence, String> {
        TimeEvidence::new(TimeSource::Manual, Instant::from_unix_seconds(self.0.load(Ordering::SeqCst)), Some(0))
            .map_err(|error| error.to_string())
    }
}

fn test_node(dir: &Path, clock: &Arc<AtomicI64>) -> ServiceNode {
    ServiceNode::open_with_clock(ProcessRole::Daemon, dir, world(), *hash(b"verified-show-test").as_bytes(),
        None, Box::new(Clock(Arc::clone(clock)))).unwrap()
}

fn signed_fixture(commitment: Digest) -> Vec<u8> {
    let mut signed = commitment.as_bytes().to_vec();
    signed.extend_from_slice(&VERIFIED_TIME.to_le_bytes());
    let mac = keyed_hash(&KEY, &signed);
    signed.extend_from_slice(mac.as_bytes());
    signed
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    let mut encoded = String::new();
    for byte in bytes { write!(&mut encoded, "{byte:02x}").unwrap(); }
    encoded
}

#[derive(Clone, Default)]
struct Publisher {
    revoke: Arc<AtomicBool>,
    reads: Arc<AtomicU64>,
}

impl ForecastReadVerifier for Publisher {
    fn source_policy(&self) -> Digest {
        // A revoked caller must not learn that the installed reader also changed.
        if self.revoke.load(Ordering::SeqCst) { hash(b"rotated fixture source policy") } else { source_policy() }
    }
    fn time_policy(&self) -> Digest { time_policy() }

    fn authorize(&self, scope: &ForecastReadScope<'_>) -> bool {
        !self.revoke.load(Ordering::SeqCst) && scope.session.principal_id == "forecast-owner"
            && scope.source_digest == hash(CAPTURE) && scope.rule.target.world == world()
    }

    fn read_source(&self, access: &AuthorizedForecastRead<'_>) -> Result<Vec<u8>, LedgerForecastError> {
        self.reads.fetch_add(1, Ordering::SeqCst);
        if access.scope().cut_earliest_unix_secs < DISCLOSURE {
            return Err(LedgerForecastError::InvalidReceipt("fixture publication is unavailable at this cut"));
        }
        Ok(CAPTURE.to_vec())
    }

    fn resolve_source(&self, access: &AuthorizedForecastRead<'_>, bytes: &[u8]) -> Result<SourceResolution, LedgerForecastError> {
        if access.scope().rule.first_disclosure_search != SEARCH || hash(bytes) != hash(CAPTURE) {
            return Err(LedgerForecastError::InvalidReceipt("unknown fixture capture or search rule"));
        }
        let contents = json::parse(bytes).map_err(|_| LedgerForecastError::InvalidReceipt("invalid source capture"))?;
        let event = contents.get("event").and_then(JsonValue::as_str)
            .ok_or(LedgerForecastError::InvalidReceipt("missing source event"))?;
        let Some(JsonValue::Bool(occurred)) = contents.get("occurred") else {
            return Err(LedgerForecastError::InvalidReceipt("missing source observation"));
        };
        let vintage = contents.get("edition").and_then(JsonValue::as_str)
            .ok_or(LedgerForecastError::InvalidReceipt("missing captured vintage"))?;
        Ok(SourceResolution {
            target: ResolutionTarget {
                question: "Q-REPLAY".into(), respondent: "C999001".into(), world: world(),
                source_locator: LOCATOR.into(), target_start: TARGET_START, target_end_exclusive: TARGET_END,
                vintage: ResolutionVintage::FirstPublished,
            },
            resolved_vintage: vintage.into(), observation_source: hash(bytes),
            earliest_disclosure_unix_secs: DISCLOSURE, disclosure_locator: LOCATOR.into(), disclosure_proof: proof_digest(),
            outcome: SourceOutcome::Observed(ForecastOutcome::Binary { event: EventSpace::new(event)?, occurred: *occurred }),
        })
    }

    fn verify_receipt(&self, _: &AuthorizedForecastRead<'_>, commitment: &BlindedCommitment,
        receipt: &IndependentTimeReceipt) -> Result<VerifiedReceiptWindow, LedgerForecastError> {
        if !matches!(&receipt.kind, TimeReceiptKind::Rfc3161Tsa { authority_id, .. } if authority_id == "synthetic.tsa")
            || receipt.trust_anchor_digest != time_policy() || receipt.proof_bytes != signed_fixture(commitment.commitment_digest)
        {
            return Err(LedgerForecastError::InvalidReceipt("fixture clock signature or pin mismatch"));
        }
        Ok(VerifiedReceiptWindow { earliest_unix_secs: VERIFIED_TIME, latest_unix_secs: VERIFIED_TIME })
    }
}

fn policy_registration(node: &mut ServiceNode, who: &SessionCredential) -> (String, Digest) {
    let mut args = registration_args("bernoulli");
    let policy = BTreeMap::from([
        ("source_locator".into(), JsonValue::string(LOCATOR)),
        ("target_end_unix_secs".into(), JsonValue::Number(TARGET_END.to_string())),
        ("vintage".into(), JsonValue::string("first_published")),
        ("first_disclosure_search".into(), JsonValue::string(SEARCH)),
        ("information_cutoff_unix_secs".into(), JsonValue::Number(INFORMATION_CUTOFF.to_string())),
        ("source_policy".into(), JsonValue::string(source_policy().to_hex())),
        ("time_policy".into(), JsonValue::string(time_policy().to_hex())),
    ]);
    args.insert("resolution_policy".into(), JsonValue::Object(policy));
    let result = call(node, who, "forecast.register", args);
    assert_eq!(result.exit, ExitCode::Ok, "{}", result.human);
    let data = result.envelope.data();
    (data["registration_id"].as_str().unwrap().into(), Digest::parse_hex(data["commitment_digest"].as_str().unwrap()).unwrap())
}

fn resolve(node: &mut ServiceNode, who: &SessionCredential, id: &str, commitment: Digest,
    occurred: bool, forge_clock: bool) -> ServiceReply {
    let mut receipt = signed_fixture(commitment);
    if forge_clock {
        // Preserve the imprint and recompute the submitted proof digest. Only
        // the independent pinned verifier can detect the broken clock signature.
        *receipt.last_mut().unwrap() ^= 1;
    }
    let mut args = resolution_args(id, &commitment.to_hex(), false);
    args.insert("receipt_unix_secs".into(), JsonValue::Number(VERIFIED_TIME.to_string()));
    args.insert("disclosure_unix_secs".into(), JsonValue::Number(DISCLOSURE.to_string()));
    args.insert("trust_anchor_digest".into(), JsonValue::string(time_policy().to_hex()));
    args.insert("receipt_token_digest".into(), JsonValue::string(hash(&receipt).to_hex()));
    args.insert("proof_hex".into(), JsonValue::string(hex(&receipt)));
    args.insert("observation_source_digest".into(), JsonValue::string(hash(CAPTURE).to_hex()));
    args.insert("disclosure_locator".into(), JsonValue::string(LOCATOR));
    args.insert("outcome_occurred".into(), JsonValue::Bool(occurred));
    let result = call(node, who, "forecast.resolve", args);
    assert_eq!(result.exit, ExitCode::Ok, "{}", result.human);
    result
}

fn show(node: &mut ServiceNode, who: &SessionCredential, id: &str, verify: bool, as_of: Option<&str>) -> ServiceReply {
    let mut args = BTreeMap::from([("registration_id".into(), JsonValue::string(id))]);
    if verify { args.insert("verify".into(), JsonValue::Bool(true)); }
    if let Some(anchor) = as_of { args.insert("as_of".into(), JsonValue::string(anchor)); }
    call(node, who, "forecast.show", args)
}

fn assert_verified(reply: &ServiceReply, eligible: bool) {
    assert_eq!(reply.exit, ExitCode::Ok, "{}", reply.human);
    assert_eq!(reply.envelope.data()["receipt_authentication"].as_str(), Some("independently_verified"));
    assert_eq!(reply.envelope.data()["counted_eligible"], JsonValue::Bool(eligible));
    assert_eq!(reply.envelope.data()["resolved_vintage"].as_str(), Some("original-release"));
    assert_eq!(reply.envelope.data()["observation_source_digest"].as_str(), Some(hash(CAPTURE).to_hex().as_str()));
    assert_eq!(reply.envelope.data()["disclosure_proof_digest"].as_str(), Some(proof_digest().to_hex().as_str()));
}

#[test]
fn verified_show_reads_the_original_source_and_replays_corrections_at_the_requested_cut() {
    let dir = scratch("verified-show");
    let clock = Arc::new(AtomicI64::new(START_CLOCK));
    let publisher = Publisher::default();
    let mut node = test_node(&dir, &clock);
    node.install_forecast_verifier(Box::new(publisher.clone()));
    let who = owner(&mut node);
    let (id, commitment) = policy_registration(&mut node, &who);
    clock.store(RESOLUTION_TIME, Ordering::SeqCst);
    let resolved = resolve(&mut node, &who, &id, commitment, true, false);
    let original_anchor = resolved.envelope.anchor().unwrap().to_owned();
    let original_digest = resolved.envelope.data()["resolution_digest"].as_str().unwrap().to_owned();
    let ordinary = show(&mut node, &who, &id, false, None);
    assert_eq!(ordinary.envelope.data()["receipt_authentication"].as_str(), Some("not_verified"));
    assert_eq!(ordinary.envelope.data()["counted_eligible"], JsonValue::Bool(false));
    assert_eq!(publisher.reads.load(Ordering::SeqCst), 0);
    let verified = show(&mut node, &who, &id, true, None);
    assert_verified(&verified, true);
    assert_eq!(verified.envelope.data()["history_tip"].as_str(), Some(original_digest.as_str()));
    assert_eq!(verified.envelope.data()["original_resolution"].get("primary_loss").and_then(JsonValue::as_str),
        Some("0.562500000000"));

    clock.store(RESOLUTION_TIME + 1, Ordering::SeqCst);
    let corrected = node.dispatch(ServiceRequest {
        credential: who.clone(), peer_uid: 501, audience: "fplined".into(), verb: "forecast.resolve".into(),
        idempotency_key: Some(format!("fpline1:{}:fc:C999001:{id}:correction:g0", world())),
        args: BTreeMap::from([
            ("registration_id".into(), JsonValue::string(&id)), ("correction".into(), JsonValue::string("uncounted")),
            ("reason".into(), JsonValue::string("review: earlier disclosure")),
            ("expect_predecessor".into(), JsonValue::string(&original_digest)),
            ("evidence_locator".into(), JsonValue::string("fixture:revision-notice")),
            ("evidence_hex".into(), JsonValue::string(hex(b"fixture audit evidence"))),
        ]),
    });
    assert_eq!(corrected.exit, ExitCode::Ok, "{}", corrected.human);
    let corrected_tip = corrected.envelope.data()["correction_digest"].clone();
    for reopened in [false, true] {
        if reopened {
            drop(node);
            node = test_node(&dir, &clock);
            node.install_forecast_verifier(Box::new(publisher.clone()));
        }
        let who = owner(&mut node);
        let current = show(&mut node, &who, &id, true, None);
        let historical = show(&mut node, &who, &id, true, Some(&original_anchor));
        assert_verified(&current, false);
        assert_verified(&historical, true);
        assert_eq!(current.envelope.data()["effective_disposition"].as_str(), Some("uncounted"));
        assert_eq!(historical.envelope.data()["effective_disposition"].as_str(), Some("counted"));
        assert_eq!(current.envelope.data()["history_tip"], corrected_tip);
    }
    publisher.revoke.store(true, Ordering::SeqCst);
    let before = publisher.reads.load(Ordering::SeqCst);
    let who = owner(&mut node);
    let denied = show(&mut node, &who, &id, true, Some(&original_anchor));
    assert_eq!(denied.envelope.refusal().unwrap().code(), 201);
    assert_eq!(publisher.reads.load(Ordering::SeqCst), before);
}

#[test]
fn verified_show_refuses_a_substituted_outcome_or_forged_proof() {
    for (occurred, forge_clock) in [(false, false), (true, true)] {
        let dir = scratch("verified-substitution");
        let clock = Arc::new(AtomicI64::new(START_CLOCK));
        let mut node = test_node(&dir, &clock);
        node.install_forecast_verifier(Box::new(Publisher::default()));
        let who = owner(&mut node);
        let (id, commitment) = policy_registration(&mut node, &who);
        clock.store(RESOLUTION_TIME, Ordering::SeqCst);
        resolve(&mut node, &who, &id, commitment, occurred, forge_clock);
        let before = node.ledger().head(ContextId::CellFcst);
        let denied = show(&mut node, &who, &id, true, None);
        assert_eq!(denied.envelope.refusal().unwrap().code(), 608, "{}", denied.human);
        assert!(denied.envelope.data().get("opening").is_none());
        assert_eq!(node.ledger().head(ContextId::CellFcst), before);

        drop(node);
        let mut bare = test_node(&dir, &clock);
        let who = owner(&mut bare);
        let ordinary = show(&mut bare, &who, &id, false, None);
        assert_eq!(ordinary.exit, ExitCode::Ok);
        assert_eq!(ordinary.envelope.data()["counted_eligible"], JsonValue::Bool(false));
        let missing = show(&mut bare, &who, &id, true, None);
        assert_eq!(missing.envelope.refusal().unwrap().code(), 608);
    }
}

#[test]
fn historical_verified_read_refuses_an_outcome_published_after_its_anchor_without_opening_capture() {
    let dir = scratch("verified-release-cut");
    let clock = Arc::new(AtomicI64::new(START_CLOCK));
    let publisher = Publisher::default();
    let mut node = test_node(&dir, &clock);
    node.install_forecast_verifier(Box::new(publisher.clone()));
    let who = owner(&mut node);
    let (id, commitment) = policy_registration(&mut node, &who);

    // The ledger can retain a claimant's proposed observation and publication
    // timestamp even when that publication is still in the future at this cut.
    clock.store(DISCLOSURE - 100, Ordering::SeqCst);
    let stored = resolve(&mut node, &who, &id, commitment, true, false);
    let before_release = stored.envelope.anchor().unwrap().to_owned();
    let raw = show(&mut node, &who, &id, false, Some(&before_release));
    assert_eq!(raw.exit, ExitCode::Ok);
    assert_eq!(raw.envelope.data()["counted_eligible"], JsonValue::Bool(false));

    clock.store(RESOLUTION_TIME, Ordering::SeqCst);
    drop(node);
    let mut node = test_node(&dir, &clock);
    node.install_forecast_verifier(Box::new(publisher.clone()));
    let who = owner(&mut node);
    let historical = show(&mut node, &who, &id, true, Some(&before_release));
    assert_eq!(historical.envelope.refusal().unwrap().code(), 608, "{}", historical.human);
    assert!(historical.envelope.data().get("original_resolution").is_none());
    assert!(historical.envelope.data().get("opening").is_none());
    assert_eq!(publisher.reads.load(Ordering::SeqCst), 0);
}
