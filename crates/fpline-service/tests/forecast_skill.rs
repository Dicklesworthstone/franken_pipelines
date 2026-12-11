//! End-to-end daemon tests for wired `fpline-forecast::skill::{SkillSchedule, PairedSkill}`
//! evaluated over real committed `CELL-FCST` ledger replay (`ServiceNode::evaluate_paired_skill`).
#![cfg(feature = "m0")]

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicI64, AtomicU64, Ordering};
use std::sync::Arc;

use fpline_core::hash::{hash, keyed_hash};
use fpline_core::{CanonicalF64, DeploymentId, Digest, Opid, WorldId};
use fpline_envelope::{ExitCode, JsonValue, json};
use fpline_forecast::resolved_score::{
    ForecastResolutionRule, ResolutionTarget, ResolutionVintage, SourceOutcome, SourceResolution,
    VerifiedReceiptWindow,
};
use fpline_forecast::skill::{
    CutoffCensus, SelectedForecast, SkillChannel, SkillEvidenceKind, SkillEvidenceOwner,
    SkillSchedule, SkillSlot, SkillValue, SlotResult, WithholdReason,
};
use fpline_forecast::{
    BlindedCommitment, EventSpace, ForecastEstimand, ForecastOutcome, ForecastRegistration,
    IndependentTimeReceipt, LedgerForecastError, Probability, RegisteredLaw, TimeReceiptKind,
};
use fpline_service::clock::RecordClock;
use fpline_service::forecast_skill::{
    PairedSkillError, PairedSkillRequest, PairedSkillSlotRequest,
};
use fpline_service::forecast_verify::{
    AuthorizedForecastRead, ForecastReadScope, ForecastReadVerifier,
};
use fpline_service::{
    CallerSurface, ProcessRole, ServiceNode, ServiceReply, ServiceRequest, ServiceRoleCap,
    SessionCredential,
};
use fpline_time::{Instant, TimeEvidence, TimeSource};

const START_CLOCK: i64 = 1_500_000_000;
const ENROLLED_AT: i64 = 1_550_000_000;
const INFORMATION_CUTOFF: i64 = 1_600_000_000;
const VERIFIED_RECEIPT_TIME: i64 = 1_700_000_000;
const SUBMISSION_DEADLINE: i64 = 1_800_000_000;
const CENSUS_SEALED_AT: i64 = 1_850_000_000;
const TARGET_START: i64 = 2_000_000_000;
const TARGET_END: i64 = 2_010_000_000;
const DISCLOSURE: i64 = 2_020_000_000;
const RESOLUTION_CLOCK: i64 = 2_030_000_000;
const SEARCH: &str = "fixture: original paired skill observation";
const KEY: [u8; 32] = [29; 32];

fn scratch(label: &str) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let dir = std::env::temp_dir().join(format!(
        "fpline-forecast-skill-{label}-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed),
    ));
    fs::create_dir(&dir).expect("new isolated test directory");
    dir
}

fn world() -> WorldId {
    WorldId::ShadowOperator {
        deployment: DeploymentId::new("fcskill").unwrap(),
        opid: Opid::new(1).unwrap(),
    }
}

fn time_policy() -> Digest {
    hash(b"synthetic skill clock policy v1")
}
fn source_policy() -> Digest {
    hash(b"synthetic skill source policy v1")
}
fn proof_digest(tag: &str) -> Digest {
    hash(format!("skill-disclosure-proof:{tag}").as_bytes())
}
fn capture_bytes(event: &str, slot: &str) -> Vec<u8> {
    format!(r#"{{"event":"{event}","slot":"{slot}","occurred":true,"edition":"original-release"}}"#).into_bytes()
}
fn hex_encode(bytes: &[u8]) -> String {
    use std::fmt::Write;
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        write!(&mut s, "{b:02x}").unwrap();
    }
    s
}
fn signed_receipt(commitment: Digest) -> Vec<u8> {
    let mut buf = commitment.as_bytes().to_vec();
    buf.extend_from_slice(&VERIFIED_RECEIPT_TIME.to_le_bytes());
    let mac = keyed_hash(&KEY, &buf);
    buf.extend_from_slice(mac.as_bytes());
    buf
}

struct TestClock(Arc<AtomicI64>);
impl RecordClock for TestClock {
    fn observe(&self) -> Result<TimeEvidence, String> {
        TimeEvidence::new(
            TimeSource::Manual,
            Instant::from_unix_seconds(self.0.load(Ordering::SeqCst)),
            Some(0),
        )
        .map_err(|e| e.to_string())
    }
}

struct SkillVerifier {
    captures: BTreeMap<Digest, (String, String, String, Vec<u8>)>,
}
impl ForecastReadVerifier for SkillVerifier {
    fn source_policy(&self) -> Digest {
        source_policy()
    }
    fn time_policy(&self) -> Digest {
        time_policy()
    }
    fn authorize(&self, scope: &ForecastReadScope<'_>) -> bool {
        scope.rule.target.world == world() && self.captures.contains_key(&scope.source_digest)
    }
    fn read_source(&self, access: &AuthorizedForecastRead<'_>) -> Result<Vec<u8>, LedgerForecastError> {
        if access.scope().cut_earliest_unix_secs < DISCLOSURE {
            return Err(LedgerForecastError::InvalidReceipt("capture unavailable at cut"));
        }
        self.captures
            .get(&access.scope().source_digest)
            .map(|(_, _, _, bytes)| bytes.clone())
            .ok_or(LedgerForecastError::InvalidReceipt("unknown capture"))
    }
    fn resolve_source(
        &self,
        access: &AuthorizedForecastRead<'_>,
        bytes: &[u8],
    ) -> Result<SourceResolution, LedgerForecastError> {
        if access.scope().rule.first_disclosure_search != SEARCH {
            return Err(LedgerForecastError::InvalidReceipt("unknown search rule"));
        }
        let dig = hash(bytes);
        let (question, locator, event_name, _) = self
            .captures
            .get(&dig)
            .ok_or(LedgerForecastError::InvalidReceipt("unknown capture bytes"))?;
        let parsed = json::parse(bytes).map_err(|_| LedgerForecastError::InvalidReceipt("bad json"))?;
        let Some(JsonValue::Bool(occurred)) = parsed.get("occurred") else {
            return Err(LedgerForecastError::InvalidReceipt("missing occurred"));
        };
        Ok(SourceResolution {
            target: ResolutionTarget {
                question: question.clone(),
                respondent: "C999001".into(),
                world: world(),
                source_locator: locator.clone(),
                target_start: TARGET_START,
                target_end_exclusive: TARGET_END,
                vintage: ResolutionVintage::FirstPublished,
            },
            resolved_vintage: "original-release".into(),
            observation_source: dig,
            earliest_disclosure_unix_secs: DISCLOSURE,
            disclosure_locator: locator.clone(),
            disclosure_proof: proof_digest(question),
            outcome: SourceOutcome::Observed(ForecastOutcome::Binary {
                event: EventSpace::new(event_name)?,
                occurred: *occurred,
            }),
        })
    }
    fn verify_receipt(
        &self,
        _: &AuthorizedForecastRead<'_>,
        commitment: &BlindedCommitment,
        receipt: &IndependentTimeReceipt,
    ) -> Result<VerifiedReceiptWindow, LedgerForecastError> {
        if !matches!(&receipt.kind, TimeReceiptKind::Rfc3161Tsa { authority_id, .. } if authority_id == "synthetic.tsa")
            || receipt.trust_anchor_digest != time_policy()
            || receipt.proof_bytes != signed_receipt(commitment.commitment_digest)
        {
            return Err(LedgerForecastError::InvalidReceipt("bad receipt mac"));
        }
        Ok(VerifiedReceiptWindow {
            earliest_unix_secs: VERIFIED_RECEIPT_TIME,
            latest_unix_secs: VERIFIED_RECEIPT_TIME,
        })
    }
}

#[derive(Default)]
struct FixedSkillOwner {
    records: BTreeMap<(u8, Digest, Digest), i64>,
}
impl FixedSkillOwner {
    fn tag(kind: SkillEvidenceKind) -> u8 {
        match kind {
            SkillEvidenceKind::Enrollment => 1,
            SkillEvidenceKind::CutoffCensus => 2,
            SkillEvidenceKind::InvalidPrimary => 3,
        }
    }
    fn allow(&mut self, kind: SkillEvidenceKind, payload: Digest, evidence: Digest, latest: i64) {
        self.records.insert((Self::tag(kind), payload, evidence), latest);
    }
}
impl SkillEvidenceOwner for FixedSkillOwner {
    fn verified_latest_time(
        &self,
        kind: SkillEvidenceKind,
        _history_anchor: Digest,
        payload: Digest,
        evidence: Digest,
    ) -> Option<i64> {
        self.records.get(&(Self::tag(kind), payload, evidence)).copied()
    }
}

fn call(
    node: &mut ServiceNode,
    who: &SessionCredential,
    verb: &str,
    args: BTreeMap<String, JsonValue>,
) -> ServiceReply {
    node.dispatch(ServiceRequest {
        credential: who.clone(),
        peer_uid: 501,
        audience: "fplined".into(),
        verb: verb.into(),
        args,
        idempotency_key: None,
    })
}

fn make_rule(question: &str, locator: &str) -> ForecastResolutionRule {
    ForecastResolutionRule {
        target: ResolutionTarget {
            question: question.into(),
            respondent: "C999001".into(),
            world: world(),
            source_locator: locator.into(),
            target_start: TARGET_START,
            target_end_exclusive: TARGET_END,
            vintage: ResolutionVintage::FirstPublished,
        },
        first_disclosure_search: SEARCH.into(),
        information_cutoff_unix_secs: INFORMATION_CUTOFF,
        source_policy: source_policy(),
        time_policy: time_policy(),
    }
}

fn register_bernoulli(
    node: &mut ServiceNode,
    who: &SessionCredential,
    info_anchor: &str,
    question: &str,
    locator: &str,
    event: &str,
    prob: &str,
    source_pin: Digest,
) -> (String, Digest) {
    let policy = BTreeMap::from([
        ("source_locator".into(), JsonValue::string(locator)),
        ("target_end_unix_secs".into(), JsonValue::Number(TARGET_END.to_string())),
        ("vintage".into(), JsonValue::string("first_published")),
        ("first_disclosure_search".into(), JsonValue::string(SEARCH)),
        (
            "information_cutoff_unix_secs".into(),
            JsonValue::Number(INFORMATION_CUTOFF.to_string()),
        ),
        ("source_policy".into(), JsonValue::string(source_policy().to_hex())),
        ("time_policy".into(), JsonValue::string(time_policy().to_hex())),
    ]);
    let args = BTreeMap::from([
        ("as_of".into(), JsonValue::string(info_anchor)),
        ("question_id".into(), JsonValue::string(question)),
        ("respondent_id".into(), JsonValue::string("C999001")),
        ("target_start_unix_secs".into(), JsonValue::unsigned(TARGET_START as u64)),
        ("law_kind".into(), JsonValue::string("bernoulli")),
        ("event".into(), JsonValue::string(event)),
        ("probability".into(), JsonValue::string(prob)),
        (
            "source_digests".into(),
            JsonValue::Array(vec![JsonValue::string(source_pin.to_hex())]),
        ),
        ("resolution_policy".into(), JsonValue::Object(policy)),
    ]);
    let reply = call(node, who, "forecast.register", args);
    assert_eq!(reply.exit, ExitCode::Ok, "{}", reply.human);
    let data = reply.envelope.data();
    (
        data["registration_id"].as_str().unwrap().to_owned(),
        Digest::parse_hex(data["commitment_digest"].as_str().unwrap()).unwrap(),
    )
}

fn resolve_bernoulli(
    node: &mut ServiceNode,
    who: &SessionCredential,
    id: &str,
    commitment: Digest,
    locator: &str,
    capture_digest: Digest,
) {
    let proof = signed_receipt(commitment);
    let args = BTreeMap::from([
        ("registration_id".into(), JsonValue::string(id)),
        ("receipt_kind".into(), JsonValue::string("rfc3161_tsa")),
        ("tsa_authority".into(), JsonValue::string("synthetic.tsa")),
        ("receipt_unix_secs".into(), JsonValue::Number(VERIFIED_RECEIPT_TIME.to_string())),
        ("disclosure_unix_secs".into(), JsonValue::Number(DISCLOSURE.to_string())),
        ("trust_anchor_digest".into(), JsonValue::string(time_policy().to_hex())),
        ("receipt_token_digest".into(), JsonValue::string(hash(&proof).to_hex())),
        ("proof_hex".into(), JsonValue::string(hex_encode(&proof))),
        ("observation_source_digest".into(), JsonValue::string(capture_digest.to_hex())),
        ("disclosure_locator".into(), JsonValue::string(locator)),
        ("outcome_occurred".into(), JsonValue::Bool(true)),
    ]);
    let reply = call(node, who, "forecast.resolve", args);
    assert_eq!(reply.exit, ExitCode::Ok, "{}", reply.human);
}

fn enrolled_reg(
    anchor_id: &str,
    author: &str,
    rule: &ForecastResolutionRule,
    event: &str,
    prob: f64,
    source_pin: Digest,
) -> ForecastRegistration {
    let law = RegisteredLaw::Bernoulli {
        event: EventSpace::new(event).unwrap(),
        probability: Probability::new(CanonicalF64::new(prob).unwrap()).unwrap(),
    };
    ForecastRegistration::freeze(
        world(),
        &rule.target.question,
        &rule.target.respondent,
        anchor_id,
        author,
        ForecastEstimand::Observable,
        TARGET_START,
        rule.registration_binding(),
        law,
        vec![source_pin],
        false,
    )
    .unwrap()
}

#[test]
fn paired_skill_evaluates_committed_primary_fallback_and_rejection_through_cell_fcst() {
    let dir = scratch("paired-skill");
    let clock = Arc::new(AtomicI64::new(START_CLOCK));
    let mut node = ServiceNode::open_with_clock(
        ProcessRole::Daemon,
        &dir,
        world(),
        *hash(b"skill-test-secret").as_bytes(),
        None,
        Box::new(TestClock(Arc::clone(&clock))),
    )
    .unwrap();

    let cand_cred = node.sessions_mut().issue(
        "candidate-arm",
        BTreeSet::from([
            ServiceRoleCap::PublicRead,
            ServiceRoleCap::OperatorRead,
            ServiceRoleCap::FilingWrite,
        ]),
        CallerSurface::InteractiveHuman,
        "fplined",
        501,
    );
    let ref_cred = node.sessions_mut().issue(
        "reference-arm",
        BTreeSet::from([
            ServiceRoleCap::PublicRead,
            ServiceRoleCap::OperatorRead,
            ServiceRoleCap::FilingWrite,
        ]),
        CallerSurface::InteractiveHuman,
        "fplined",
        501,
    );
    let auditor_cred = node.sessions_mut().issue(
        "skill-auditor",
        BTreeSet::from([
            ServiceRoleCap::PublicRead,
            ServiceRoleCap::OperatorRead,
            ServiceRoleCap::RepairAdmin,
        ]),
        CallerSurface::InteractiveHuman,
        "fplined",
        501,
    );

    let info_anchor = call(&mut node, &auditor_cred, "world.show", BTreeMap::new())
        .envelope
        .anchor()
        .unwrap()
        .to_owned();
    let rule1 = make_rule("Q-SKILL-1", "fixture:skill/slot1");
    let rule2 = make_rule("Q-SKILL-2", "fixture:skill/slot2");
    let cap1 = capture_bytes("ev.ratebase.exceedance", "slot1");
    let cap2 = capture_bytes("ev.ratebase.exceedance", "slot2");
    let cap1_dig = hash(&cap1);
    let cap2_dig = hash(&cap2);

    let fb_pin = hash(b"training-vintage:fallback-v1");
    let ref_pin = hash(b"training-vintage:reference-v1");
    let prim_pin = hash(b"training-vintage:primary-v1");

    // Slot 1: primary (0.90 -> Brier 0.01), fallback (0.60 -> Brier 0.16), reference (0.50 -> Brier 0.25).
    let (s1_prim_id, s1_prim_com) = register_bernoulli(
        &mut node, &cand_cred, &info_anchor, "Q-SKILL-1", "fixture:skill/slot1", "ev.ratebase.exceedance", "0.9", prim_pin,
    );
    let (s1_fb_id, s1_fb_com) = register_bernoulli(
        &mut node, &cand_cred, &info_anchor, "Q-SKILL-1", "fixture:skill/slot1", "ev.ratebase.exceedance", "0.6", fb_pin,
    );
    let (s1_ref_id, s1_ref_com) = register_bernoulli(
        &mut node, &ref_cred, &info_anchor, "Q-SKILL-1", "fixture:skill/slot1", "ev.ratebase.exceedance", "0.5", ref_pin,
    );

    // Slot 2: primary absent from census -> enrolled fallback (0.70 -> Brier 0.09) vs reference (0.50 -> Brier 0.25).
    let (s2_fb_id, s2_fb_com) = register_bernoulli(
        &mut node, &cand_cred, &info_anchor, "Q-SKILL-2", "fixture:skill/slot2", "ev.ratebase.exceedance", "0.7", fb_pin,
    );
    let (s2_ref_id, s2_ref_com) = register_bernoulli(
        &mut node, &ref_cred, &info_anchor, "Q-SKILL-2", "fixture:skill/slot2", "ev.ratebase.exceedance", "0.5", ref_pin,
    );

    // Advance clock past disclosure and resolve all committed forecasts on CELL-FCST.
    clock.store(RESOLUTION_CLOCK, Ordering::SeqCst);
    resolve_bernoulli(&mut node, &cand_cred, &s1_prim_id, s1_prim_com, "fixture:skill/slot1", cap1_dig);
    resolve_bernoulli(&mut node, &cand_cred, &s1_fb_id, s1_fb_com, "fixture:skill/slot1", cap1_dig);
    resolve_bernoulli(&mut node, &ref_cred, &s1_ref_id, s1_ref_com, "fixture:skill/slot1", cap1_dig);
    resolve_bernoulli(&mut node, &cand_cred, &s2_fb_id, s2_fb_com, "fixture:skill/slot2", cap2_dig);
    resolve_bernoulli(&mut node, &ref_cred, &s2_ref_id, s2_ref_com, "fixture:skill/slot2", cap2_dig);

    let enrolled_s1_fb = enrolled_reg("anc_enroll_v1", "candidate-arm", &rule1, "ev.ratebase.exceedance", 0.6, fb_pin);
    let enrolled_s1_ref = enrolled_reg("anc_enroll_v1", "reference-arm", &rule1, "ev.ratebase.exceedance", 0.5, ref_pin);
    let enrolled_s2_fb = enrolled_reg("anc_enroll_v1", "candidate-arm", &rule2, "ev.ratebase.exceedance", 0.7, fb_pin);
    let enrolled_s2_ref = enrolled_reg("anc_enroll_v1", "reference-arm", &rule2, "ev.ratebase.exceedance", 0.5, ref_pin);

    let schedule = SkillSchedule::freeze(
        "ratebase.binary",
        SkillChannel::Primary,
        vec![
            SkillSlot {
                id: "slot-1".into(),
                submission_deadline: SUBMISSION_DEADLINE,
                target_rule: rule1.clone(),
                fallback: enrolled_s1_fb.clone(),
                reference: enrolled_s1_ref.clone(),
            },
            SkillSlot {
                id: "slot-2".into(),
                submission_deadline: SUBMISSION_DEADLINE,
                target_rule: rule2.clone(),
                fallback: enrolled_s2_fb.clone(),
                reference: enrolled_s2_ref.clone(),
            },
        ],
    )
    .unwrap();

    let enrollment_ev = hash(b"enrollment-receipt-v1");
    let c1_ev = hash(b"census-slot-1");
    let c2_ev = hash(b"census-slot-2");
    let c1 = CutoffCensus {
        information_anchor: info_anchor.clone(),
        primary: Some(s1_prim_com),
        fallback: Some(s1_fb_com),
        reference: Some(s1_ref_com),
        evidence: c1_ev,
    };
    let c2 = CutoffCensus {
        information_anchor: info_anchor.clone(),
        primary: None,
        fallback: Some(s2_fb_com),
        reference: Some(s2_ref_com),
        evidence: c2_ev,
    };
    let rej1_ev = hash(b"invalid-primary-slot-1");

    let mut skill_owner = FixedSkillOwner::default();
    skill_owner.allow(SkillEvidenceKind::Enrollment, schedule.digest(), enrollment_ev, ENROLLED_AT);
    skill_owner.allow(
        SkillEvidenceKind::CutoffCensus,
        c1.payload(schedule.digest(), "slot-1"),
        c1_ev,
        CENSUS_SEALED_AT,
    );
    skill_owner.allow(
        SkillEvidenceKind::CutoffCensus,
        c2.payload(schedule.digest(), "slot-2"),
        c2_ev,
        CENSUS_SEALED_AT,
    );
    skill_owner.allow(
        SkillEvidenceKind::InvalidPrimary,
        c1.payload(schedule.digest(), "slot-1"),
        rej1_ev,
        CENSUS_SEALED_AT,
    );

    let base_req = PairedSkillRequest {
        family: "ratebase.binary".into(),
        channel: SkillChannel::Primary,
        as_of: None,
        enrollment: enrollment_ev,
        slots: vec![
            PairedSkillSlotRequest {
                slot_id: "slot-1".into(),
                submission_deadline: SUBMISSION_DEADLINE,
                target_rule: rule1.clone(),
                enrolled_fallback: enrolled_s1_fb.clone(),
                enrolled_reference: enrolled_s1_ref.clone(),
                census: c1.clone(),
                primary_rejection: None,
                primary_registration_id: Some(s1_prim_id.clone()),
                fallback_registration_id: Some(s1_fb_id.clone()),
                reference_registration_id: Some(s1_ref_id.clone()),
            },
            PairedSkillSlotRequest {
                slot_id: "slot-2".into(),
                submission_deadline: SUBMISSION_DEADLINE,
                target_rule: rule2.clone(),
                enrolled_fallback: enrolled_s2_fb.clone(),
                enrolled_reference: enrolled_s2_ref.clone(),
                census: c2.clone(),
                primary_rejection: None,
                primary_registration_id: None,
                fallback_registration_id: Some(s2_fb_id.clone()),
                reference_registration_id: Some(s2_ref_id.clone()),
            },
        ],
    };

    // 1. Fails closed when SkillEvidenceOwner / ForecastReadVerifier are not installed.
    {
        let auditor = node
            .sessions()
            .authenticate(&auditor_cred, 501, "fplined")
            .unwrap();
        let err = node.evaluate_paired_skill(&auditor, &base_req).unwrap_err();
        assert_eq!(err, PairedSkillError::OwnerUnavailable);
        assert_eq!(err.refusal_code(), 608);
    }

    // Install both operator verifiers.
    node.install_forecast_verifier(Box::new(SkillVerifier {
        captures: BTreeMap::from([
            (cap1_dig, ("Q-SKILL-1".into(), "fixture:skill/slot1".into(), "ev.ratebase.exceedance".into(), cap1)),
            (cap2_dig, ("Q-SKILL-2".into(), "fixture:skill/slot2".into(), "ev.ratebase.exceedance".into(), cap2)),
        ]),
    }));
    node.install_skill_evidence_owner(Box::new(skill_owner));
    let auditor = node
        .sessions()
        .authenticate(&auditor_cred, 501, "fplined")
        .unwrap();

    // 2. Full paired evaluation: slot-1 uses primary (0.01), slot-2 uses fallback (0.09) -> mean 0.05 vs ref 0.25 -> SS = 0.80.
    let paired = node.evaluate_paired_skill(&auditor, &base_req).unwrap();
    assert_eq!(paired.primary_count, 1);
    assert_eq!(paired.fallback_count, 1);
    assert_eq!(paired.void_count, 0);
    assert_eq!(paired.withheld_count, 0);
    let SkillValue::Finite(ss) = paired.skill else {
        panic!("expected finite skill score, got {:?}", paired.skill);
    };
    assert!((ss.get() - 0.8).abs() < 1e-12, "expected SS=0.80, got {}", ss.get());
    assert!(matches!(
        paired.slots["slot-1"].result,
        SlotResult::Paired { selected: SelectedForecast::Primary, .. }
    ));
    assert!(matches!(
        paired.slots["slot-2"].result,
        SlotResult::Paired { selected: SelectedForecast::FallbackMissingPrimary, .. }
    ));

    // 3. Omitting a committed primary without owner InvalidPrimary evidence withholds the arm.
    let mut omit_req = base_req.clone();
    omit_req.slots[0].primary_registration_id = None;
    let withheld = node.evaluate_paired_skill(&auditor, &omit_req).unwrap();
    assert_eq!(withheld.withheld_count, 1);
    assert_eq!(withheld.skill, SkillValue::Incomplete);
    assert_eq!(
        withheld.slots["slot-1"].result,
        SlotResult::Withheld(WithholdReason::MissingPrimaryResolution)
    );

    // 4. Supplying owner-certified InvalidPrimary evidence falls back to slot-1 fallback (0.16) -> mean 0.125 vs 0.25 -> SS = 0.50.
    omit_req.slots[0].primary_rejection = Some(rej1_ev);
    let rejected = node.evaluate_paired_skill(&auditor, &omit_req).unwrap();
    assert_eq!(rejected.primary_count, 0);
    assert_eq!(rejected.fallback_count, 2);
    assert_eq!(rejected.withheld_count, 0);
    let SkillValue::Finite(ss_fb) = rejected.skill else {
        panic!("expected finite fallback skill score, got {:?}", rejected.skill);
    };
    assert!((ss_fb.get() - 0.5).abs() < 1e-12, "expected SS=0.50, got {}", ss_fb.get());
    assert!(matches!(
        rejected.slots["slot-1"].result,
        SlotResult::Paired { selected: SelectedForecast::FallbackInvalidPrimary, .. }
    ));
}
