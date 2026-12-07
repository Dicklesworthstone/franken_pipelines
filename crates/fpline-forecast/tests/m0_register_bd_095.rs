#![forbid(unsafe_code)]
//! `BD-095` tests: pinned per-family receipt policies, M0 T-1 & 1 July 2027 ceiling nowcast
//! batch registration, `RM26-6` exact multiplier & `18 CFR 342.3` hundredth-of-a-cent ceiling
//! rounding, `BDF-070` GTN XPress holdout exclusions, `HC-XPRESS-2024` `255 HindcastAsSkill`,
//! missed-cutoff `608` exclusion manifest, and distinct-reviewer `GATE-CORE-12/M0/internal` audit.

use fpline_core::hash::{hash, keyed_hash};
use fpline_core::{CanonicalF64, DeploymentId, Digest, Opid, WorldId};
use fpline_forecast::m0_register::{
    FamilyReceiptPolicy, InternalOpeningPacket, M0_END_CUTOFF_2027_02_26_UTC, M0RegistrationBatch,
    M0Submission, M0TargetFamily, PinnedReceiptAuthority, compute_ceiling_hundredths_cent,
    compute_rm26_6_multiplier_millionths,
};
use fpline_forecast::{
    BlindedCommitment, BlindingNonce, ForecastEstimand, ForecastRegistration,
    IndependentTimeReceipt, ParsedMerkleProof, QuantitySpace, ReceiptSignatureVerifier,
    RegisteredLaw, TimeReceiptKind, encode_merkle_proof_frame, encode_sth_signed_bytes,
    merkle_leaf_hash_blake3, parse_der_generalized_time,
};

struct TestVerifier {
    anchor: Digest,
    key: [u8; 32],
}

impl ReceiptSignatureVerifier for TestVerifier {
    fn verify_signature(
        &self,
        _authority: &str,
        trust_anchor_digest: Digest,
        signed_bytes: &[u8],
        signature: &[u8],
    ) -> Result<(), &'static str> {
        if trust_anchor_digest != self.anchor {
            return Err("wrong anchor");
        }
        if signature == keyed_hash(&self.key, signed_bytes).as_bytes() {
            Ok(())
        } else {
            Err("bad signature")
        }
    }
}

fn make_nowcast_reg(qid: &str, cid: &str, is_nowcast: bool) -> (ForecastRegistration, BlindingNonce, BlindedCommitment) {
    let world = WorldId::ShadowOperator {
        deployment: DeploymentId::new("deptest").unwrap(),
        opid: Opid::new(1).unwrap(),
    };
    let space = QuantitySpace::new("ceiling_rate", "USD_cents").unwrap();
    let law = RegisteredLaw::Gaussian {
        space,
        mean: CanonicalF64::new(141.84).unwrap(),
        std_dev: CanonicalF64::new(0.50).unwrap(),
    };
    let reg = ForecastRegistration::freeze(
        world,
        qid,
        cid,
        "anc_m0_0001",
        "registrar-bot",
        ForecastEstimand::Observable,
        1_767_225_600, // 2026-01-01Z (already started -> nowcast)
        "ferc.ecollection:Form6:2026:earliest-filing",
        law,
        vec![hash(b"ppi-2025")],
        is_nowcast,
    )
    .unwrap();
    let nonce = BlindingNonce::from_bytes(*hash(format!("nonce:{qid}:{cid}").as_bytes()).as_bytes()).unwrap();
    let cmt = BlindedCommitment::commit(&reg, nonce);
    (reg, nonce, cmt)
}

fn make_signed_tlog_receipt(
    cmt: &BlindedCommitment,
    ts: i64,
    log_id: &str,
    anchor: Digest,
    key: &[u8; 32],
) -> IndependentTimeReceipt {
    let mut leaf = Vec::with_capacity(40);
    leaf.extend_from_slice(cmt.commitment_digest.as_bytes());
    leaf.extend_from_slice(&ts.to_le_bytes());
    let root = merkle_leaf_hash_blake3(&leaf);
    let sth = encode_sth_signed_bytes(log_id, 1, ts, &root);
    let sig = keyed_hash(key, &sth);
    let frame = encode_merkle_proof_frame(&ParsedMerkleProof {
        leaf_index: 0,
        tree_size: 1,
        expected_root: root,
        audit_path: vec![],
        signature: sig.as_bytes().to_vec(),
    });
    IndependentTimeReceipt {
        commitment_digest: cmt.commitment_digest,
        receipt_unix_secs: ts,
        trust_anchor_digest: anchor,
        kind: TimeReceiptKind::TransparencyLog {
            log_id: log_id.into(),
            checkpoint_index: 0,
            inclusion_proof_digest: hash(&frame),
        },
        proof_bytes: frame,
    }
}

#[test]
fn bd095_rm26_6_multiplier_and_ceiling_rounding_exact_to_hundredth_cent() {
    assert_eq!(
        parse_der_generalized_time(b"20270226000000Z").unwrap(),
        M0_END_CUTOFF_2027_02_26_UTC
    );
    // Epping 139.06c * 1.019976 = 141.83786256c -> 141.84c (18 CFR 342.3 exact to $0.0001).
    assert_eq!(compute_ceiling_hundredths_cent(13_906, 1_019_976).unwrap(), 14_184);
    // SFPP 2026 multiplier example: 100.00c * 1.014290 = 101.43c (101.429 -> 101.43).
    assert_eq!(compute_ceiling_hundredths_cent(10_000, 1_014_290).unwrap(), 10_143);
    // RM26-6 hypothesis check: 278.1 / 262.8 - 0.0055 = 1.058219 - 0.0055 = 1.052719!
    let m2027 = compute_rm26_6_multiplier_millionths(2_781, 2_628).unwrap();
    assert_eq!(m2027, 1_052_719);
    // Non-positive operands rejected (201); overflow emits 505 Indeterminate.
    assert_eq!(compute_rm26_6_multiplier_millionths(0, 2_628).unwrap_err().refusal_code(), 201);
    assert_eq!(compute_ceiling_hundredths_cent(i128::MAX, 2).unwrap_err().refusal_code(), 505);
}

#[test]
fn bd095_policy_pinning_holdouts_missed_cutoff_608_and_distinct_reviewer_audit() {
    let key = [0x33u8; 32];
    let anchor = hash(b"m0-tlog-anchor");
    let verifier = TestVerifier { anchor, key };
    let mut batch = M0RegistrationBatch::new();
    assert_eq!(batch.holdouts().len(), 3);
    assert!(batch.holdouts().iter().all(|h| h.status == "not_registered{spec_unreviewed}"));

    let (reg, nonce, cmt) = make_nowcast_reg("Q-T1-P700-01", "C001060", true);
    let rcpt_ts = M0_END_CUTOFF_2027_02_26_UTC - 86_400; // 2027-02-25Z
    let rcpt = make_signed_tlog_receipt(&cmt, rcpt_ts, "tlog.m0.v1", anchor, &key);
    let sub = M0Submission {
        target_key: "fpline1:shp.deptest:fc:SYS-LIQ-1:page700.cos:2026:g0",
        family: M0TargetFamily::T1Page700,
        commitment: &cmt,
        receipt: &rcpt,
        information_cutoff_unix_secs: rcpt_ts - 3_600,
        earliest_verifiable_disclosure_unix_secs: M0_END_CUTOFF_2027_02_26_UTC + 50 * 86_400,
        extra_cutoff_unix_secs: None,
        is_hindcast: false,
        model_spec_digest: hash(b"engine@373a21a"),
    };

    // Unpinned family refused (BD-095 AC #1).
    assert_eq!(batch.register_verified(&sub, &verifier).unwrap_err().refusal_code(), 201);

    let pol = FamilyReceiptPolicy::pin(
        "pol_t1_p700_v1",
        M0TargetFamily::T1Page700,
        rcpt_ts - 7_200,
        PinnedReceiptAuthority::TransparencyLog {
            log_id: "tlog.m0.v1".into(),
            trust_anchor_digest: anchor,
            checkpoint_root_digest: hash(b"trusted-ckpt-0"),
        },
    )
    .unwrap();
    batch.pin_policy(pol).unwrap();

    // BDF-070 GTN XPress undefined items held out; HC-XPRESS-2024 refused with 255 HindcastAsSkill!
    let mut hold_sub = sub.clone();
    hold_sub.target_key = "gtn.xpress.athol_hp";
    assert_eq!(batch.register_verified(&hold_sub, &verifier).unwrap_err().refusal_code(), 201);
    let mut hind_sub = sub.clone();
    hind_sub.target_key = "HC-XPRESS-2024:athol";
    assert_eq!(batch.register_verified(&hind_sub, &verifier).unwrap_err().refusal_code(), 255);

    // Valid T-1 registration succeeds; exact repeat is idempotent; altered commitment -> 560 KeyConflict.
    let entry = batch.register_verified(&sub, &verifier).expect("register valid T-1");
    assert!(entry.is_nowcast);
    assert_eq!(batch.register_verified(&sub, &verifier).unwrap(), entry);
    let (_, _, cmt_alt) = make_nowcast_reg("Q-T1-P700-01-ALT", "C001060", true);
    let rcpt_alt = make_signed_tlog_receipt(&cmt_alt, rcpt_ts, "tlog.m0.v1", anchor, &key);
    let mut conflict_sub = sub.clone();
    conflict_sub.commitment = &cmt_alt;
    conflict_sub.receipt = &rcpt_alt;
    assert_eq!(batch.register_verified(&conflict_sub, &verifier).unwrap_err().refusal_code(), 560);

    // Missed cutoff (receipt at/after earliest disclosure) -> 608 and recorded in exclusion manifest!
    let (_, _, cmt_late) = make_nowcast_reg("Q-T1-P700-LATE", "C000702", true);
    let late_ts = M0_END_CUTOFF_2027_02_26_UTC - 10;
    let rcpt_late = make_signed_tlog_receipt(&cmt_late, late_ts, "tlog.m0.v1", anchor, &key);
    let late_sub = M0Submission {
        target_key: "fpline1:shp.deptest:fc:SYS-LIQ-2:page700.cos:2026:g0",
        family: M0TargetFamily::T1Page700,
        commitment: &cmt_late,
        receipt: &rcpt_late,
        information_cutoff_unix_secs: late_ts - 100,
        earliest_verifiable_disclosure_unix_secs: late_ts, // equal -> strict < violated -> 608!
        extra_cutoff_unix_secs: None,
        is_hindcast: false,
        model_spec_digest: hash(b"engine@373a21a"),
    };
    assert_eq!(batch.register_verified(&late_sub, &verifier).unwrap_err().refusal_code(), 608);
    assert_eq!(batch.exclusions().len(), 1);
    assert_eq!(batch.exclusions()[0].refusal_code, Some(608));
    // Re-registering an already-excluded key refuses 560 KeyConflict (never back-dates!).
    let mut retry_excluded = late_sub.clone();
    retry_excluded.earliest_verifiable_disclosure_unix_secs = M0_END_CUTOFF_2027_02_26_UTC + 100;
    assert_eq!(batch.register_verified(&retry_excluded, &verifier).unwrap_err().refusal_code(), 560);

    // Public manifest omits target_key and respondent CIDs!
    let pub_str = format!("{:?}", batch.public_manifest());
    assert!(!pub_str.contains("C001060"));
    assert!(!pub_str.contains("SYS-LIQ-1"));

    // GATE-CORE-12/M0/internal refuses self-audit against both registrar and author_principal!
    let pkt = InternalOpeningPacket {
        target_key: sub.target_key,
        registrar_principal: "registrar-alice",
        registration: &reg,
        commitment: &cmt,
        nonce,
        receipt: &rcpt,
    };
    assert_eq!(
        batch
            .audit_gate_core_12_m0_internal("registrar-alice", &[pkt.clone()], &verifier)
            .unwrap_err()
            .refusal_code(),
        201
    );
    assert_eq!(
        batch
            .audit_gate_core_12_m0_internal("registrar-bot", &[pkt.clone()], &verifier)
            .unwrap_err()
            .refusal_code(),
        201
    );
    let audit = batch
        .audit_gate_core_12_m0_internal("reviewer-bob", &[pkt], &verifier)
        .expect("distinct reviewer audit");
    assert!(audit.passed);
    assert_eq!(audit.stage, "GATE-CORE-12/M0/internal");
    assert_eq!(audit.verified_external_receipts, 1);
    assert_eq!(audit.nowcast_count, 1);
    assert_eq!(audit.counted_prospective_count, 0);
    assert_eq!(audit.holdout_count, 3);
    assert_eq!(audit.excluded_missed_cutoff_count, 1);
}
