#![forbid(unsafe_code)]
//! `BD-095` tests: pinned per-family receipt policies, M0 T-1 & 1 July 2027 ceiling nowcast
//! batch registration, `RM26-6` exact multiplier & `18 CFR 342.3` hundredth-of-a-cent ceiling
//! rounding, `BDF-070` GTN XPress holdout exclusions, `HC-XPRESS-2024` `255 HindcastAsSkill`,
//! missed-cutoff `608` exclusion manifest, and distinct-reviewer `GATE-CORE-12/M0/internal` audit.

use fpline_core::hash::{hash, keyed_hash};
use fpline_core::{CanonicalF64, DeploymentId, Digest, Opid, WorldId};
use fpline_forecast::m0_register::{
    FamilyReceiptPolicy, InternalOpeningPacket, M0_END_CUTOFF_2027_02_26_UTC, M0RegisterError,
    M0RegistrationBatch, M0Submission, M0TargetFamily, PinnedReceiptAuthority,
    compute_ceiling_hundredths_cent, compute_rm26_6_multiplier_millionths,
};
use fpline_forecast::{
    BlindedCommitment, BlindingNonce, ForecastEstimand, ForecastRegistration,
    IndependentTimeReceipt, ParsedMerkleProof, QuantitySpace, ReceiptSignatureVerifier,
    RegisteredLaw, TimeReceiptKind, encode_merkle_proof_frame, encode_sth_signed_bytes,
    merkle_leaf_hash_blake3, merkle_node_hash_blake3, parse_der_generalized_time,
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

fn leaf_hash_for(cmt: &BlindedCommitment, ts: i64) -> [u8; 32] {
    let mut leaf = Vec::with_capacity(40);
    leaf.extend_from_slice(cmt.commitment_digest.as_bytes());
    leaf.extend_from_slice(&ts.to_le_bytes());
    merkle_leaf_hash_blake3(&leaf)
}

#[allow(clippy::too_many_arguments)]
fn make_signed_tlog_receipt_in_tree(
    cmt: &BlindedCommitment,
    ts: i64,
    leaf_index: u64,
    tree_size: u64,
    root: [u8; 32],
    audit_path: Vec<[u8; 32]>,
    log_id: &str,
    anchor: Digest,
    key: &[u8; 32],
) -> IndependentTimeReceipt {
    let sth = encode_sth_signed_bytes(log_id, tree_size, ts, &root);
    let sig = keyed_hash(key, &sth);
    let frame = encode_merkle_proof_frame(&ParsedMerkleProof {
        leaf_index,
        tree_size,
        expected_root: root,
        audit_path,
        signature: sig.as_bytes().to_vec(),
    });
    IndependentTimeReceipt {
        commitment_digest: cmt.commitment_digest,
        receipt_unix_secs: ts,
        trust_anchor_digest: anchor,
        kind: TimeReceiptKind::TransparencyLog {
            log_id: log_id.into(),
            checkpoint_index: leaf_index,
            inclusion_proof_digest: hash(&frame),
        },
        proof_bytes: frame,
    }
}

fn make_signed_tlog_receipt(
    cmt: &BlindedCommitment,
    ts: i64,
    log_id: &str,
    anchor: Digest,
    key: &[u8; 32],
) -> IndependentTimeReceipt {
    let root = leaf_hash_for(cmt, ts);
    make_signed_tlog_receipt_in_tree(cmt, ts, 0, 1, root, vec![], log_id, anchor, key)
}

#[test]
fn bd095_rm26_6_multiplier_and_ceiling_rounding_exact_to_hundredth_cent() {
    assert_eq!(
        parse_der_generalized_time(b"20270226000000Z").unwrap(),
        M0_END_CUTOFF_2027_02_26_UTC
    );
    // Epping 139.06c * 1.019976 = 141.83786256c -> 141.84c (18 CFR 342.3 exact to $0.0001).
    assert_eq!(compute_ceiling_hundredths_cent(13_906, 1_019_976).unwrap(), 14_184);
    let chained = compute_ceiling_hundredths_cent(14_184, 1_014_290).unwrap();
    assert_eq!(chained, 14_387);
    assert_eq!(compute_ceiling_hundredths_cent(chained, 1_050_000).unwrap(), 15_106);
    // SFPP 2026 multiplier example: 100.00c * 1.014290 = 101.43c (101.429 -> 101.43).
    assert_eq!(compute_ceiling_hundredths_cent(10_000, 1_014_290).unwrap(), 10_143);
    // RM26-6 hypothesis check: 278.1 / 262.8 - 0.0055 = 1.058219 - 0.0055 = 1.052719!
    let m2027 = compute_rm26_6_multiplier_millionths(2_781, 2_628).unwrap();
    assert_eq!(m2027, 1_052_719);
    // Non-positive operands rejected (201); overflow emits 505; exact .5 tie emits RoundingTie (505)!
    assert_eq!(compute_rm26_6_multiplier_millionths(0, 2_628).unwrap_err().refusal_code(), 201);
    assert_eq!(compute_ceiling_hundredths_cent(i128::MAX, u64::MAX).unwrap_err().refusal_code(), 505);
    assert_eq!(
        compute_ceiling_hundredths_cent(50_000, 1_014_290),
        Err(M0RegisterError::RoundingTie { lower: 50_714, upper: 50_715 })
    );
    // Exact ratio 1.0 at i128::MAX avoids premature overflow; gcd(scale, b) handles 10^33 & i128::MAX*1.0!
    assert_eq!(compute_rm26_6_multiplier_millionths(i128::MAX, i128::MAX).unwrap(), 994_500);
    assert_eq!(compute_rm26_6_multiplier_millionths(10i128.pow(33) - 1, 10i128.pow(33)).unwrap(), 994_500);
    assert_eq!(compute_ceiling_hundredths_cent(i128::MAX, 1_000_000).unwrap(), i128::MAX);
    // Ties where both candidates <= 0 -> InvalidInput (201); ties > u64::MAX -> ArithmeticOverflow!
    assert_eq!(compute_rm26_6_multiplier_millionths(1, 2_000_000).unwrap_err().refusal_code(), 201);
    assert_eq!(
        compute_rm26_6_multiplier_millionths(40_000_000_000_000_000_001, 2_000_000),
        Err(M0RegisterError::ArithmeticOverflow)
    );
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
    let (_, _, cmt_late) = make_nowcast_reg("Q-T1-P700-LATE", "C000702", true);
    let rcpt_ts = M0_END_CUTOFF_2027_02_26_UTC - 86_400; // 2027-02-25Z
    let late_ts = M0_END_CUTOFF_2027_02_26_UTC - 10;
    // Build a real 2-leaf RFC 6962 Merkle tree and pin its exact checkpoint root!
    let l0 = leaf_hash_for(&cmt, rcpt_ts);
    let l1 = leaf_hash_for(&cmt_late, late_ts);
    let pinned_root = merkle_node_hash_blake3(&l0, &l1);
    let rcpt = make_signed_tlog_receipt_in_tree(&cmt, rcpt_ts, 0, 2, pinned_root, vec![l1], "tlog.m0.v1", anchor, &key);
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

    // Unpinned family refused (BD-095 AC #1); malformed DER OID & tampered policy_digest refused.
    assert_eq!(batch.register_verified(&sub, &verifier).unwrap_err().refusal_code(), 201);
    assert_eq!(
        FamilyReceiptPolicy::pin(
            "bad_oid",
            M0TargetFamily::T1Page520,
            rcpt_ts - 10,
            PinnedReceiptAuthority::Rfc3161Tsa {
                authority_id: "tsa.m0".into(),
                policy_oid_der: vec![0x2a, 0x86],
                trust_anchor_digest: anchor,
            },
        )
        .unwrap_err()
        .refusal_code(),
        201
    );

    let pol = FamilyReceiptPolicy::pin(
        "pol_t1_p700_v1",
        M0TargetFamily::T1Page700,
        rcpt_ts - 7_200,
        PinnedReceiptAuthority::TransparencyLog {
            log_id: "tlog.m0.v1".into(),
            trust_anchor_digest: anchor,
            checkpoint_root_digest: Digest::from_bytes(pinned_root),
        },
    )
    .unwrap();
    let mut tampered_pol = pol.clone();
    tampered_pol.policy_digest = hash(b"forged-policy-digest");
    assert_eq!(batch.pin_policy(tampered_pol).unwrap_err().refusal_code(), 201);
    batch.pin_policy(pol.clone()).unwrap();

    // Split-view/unpinned Merkle root rejected with 608!
    let split_rcpt = make_signed_tlog_receipt(&cmt, rcpt_ts, "tlog.m0.v1", anchor, &key);
    let mut split_sub = sub.clone();
    split_sub.receipt = &split_rcpt;
    assert_eq!(batch.register_verified(&split_sub, &verifier).unwrap_err().refusal_code(), 608);

    // Spoofed public registration_id rejected (OPEN-NAMING-PUBLIC); information_cutoff > receipt -> 208!
    let spoof_cmt = BlindedCommitment {
        registration_id: "C001060-Alliance".into(),
        commitment_digest: cmt.commitment_digest,
    };
    let mut spoof_sub = sub.clone();
    spoof_sub.commitment = &spoof_cmt;
    assert_eq!(batch.register_verified(&spoof_sub, &verifier).unwrap_err().refusal_code(), 608);
    let mut lookahead_sub = sub.clone();
    lookahead_sub.information_cutoff_unix_secs = rcpt_ts + 1;
    assert_eq!(batch.register_verified(&lookahead_sub, &verifier).unwrap_err().refusal_code(), 208);
    lookahead_sub.information_cutoff_unix_secs = rcpt_ts;
    assert_eq!(batch.register_verified(&lookahead_sub, &verifier).unwrap_err().refusal_code(), 208);
    let mut tied_policy = M0RegistrationBatch::new();
    tied_policy.pin_policy(FamilyReceiptPolicy::pin("same_second", sub.family, rcpt_ts, pol.authority.clone()).unwrap()).unwrap();
    assert_eq!(tied_policy.register_verified(&sub, &verifier).unwrap_err().refusal_code(), 608);
    assert!(tied_policy.public_manifest().is_empty());

    // BDF-070 holdouts (incl. case/whitespace/canonical wrapper) & HC-XPRESS-2024 hindcasts rejected!
    for key_bad in [
        "gtn.xpress.athol_hp",
        "GTN.XPRESS.ATHOL_HP",
        " gtn.xpress.athol_hp",
        "fpline1:shp.deptest:fc:GTN:gtn.xpress.athol_hp:2026:g0",
    ] {
        let mut hold_sub = sub.clone();
        hold_sub.target_key = key_bad;
        assert_eq!(batch.register_verified(&hold_sub, &verifier).unwrap_err().refusal_code(), 201);
    }
    for key_hc in ["HC-XPRESS-2024:athol", "hc-xpress-2024:athol"] {
        let mut hind_sub = sub.clone();
        hind_sub.target_key = key_hc;
        assert_eq!(batch.register_verified(&hind_sub, &verifier).unwrap_err().refusal_code(), 255);
    }
    // Derived July 2027 family requires explicit extra_cutoff_unix_secs (BLS Jan 2027 PPI-FG release).
    let mut derived_sub = sub.clone();
    derived_sub.family = M0TargetFamily::July2027Multiplier;
    assert_eq!(batch.register_verified(&derived_sub, &verifier).unwrap_err().refusal_code(), 201);

    // Use the same signed log leaf against each possible binding M0 deadline.
    for family in [M0TargetFamily::July2027Multiplier, M0TargetFamily::SysLiq2July2027Ceiling] {
        let mut cohort = M0RegistrationBatch::new();
        cohort.pin_policy(FamilyReceiptPolicy::pin("july", family, rcpt_ts - 7_200, pol.authority.clone()).unwrap()).unwrap();
        let mut item = M0Submission { family, ..sub.clone() };
        assert_eq!(cohort.register_july_verified(&item, rcpt_ts + 5, &verifier).unwrap_err().refusal_code(), 608);
        item.extra_cutoff_unix_secs = Some(rcpt_ts + 10);
        let mut missed = cohort.clone();
        assert_eq!(missed.register_july_verified(&item, rcpt_ts, &verifier).unwrap_err().refusal_code(), 608);
        assert_eq!(missed.exclusions().len(), 1);
        assert_eq!(missed.ceiling_nowcasts().count(), 0);
        let mut later_order = cohort.clone();
        let accepted = cohort.register_july_verified(&item, rcpt_ts + 20, &verifier).unwrap();
        assert_eq!(accepted.effective_cutoff_unix_secs, rcpt_ts + 10);
        assert_eq!(cohort.register_july_verified(&item, rcpt_ts + 21, &verifier).unwrap_err().refusal_code(), 560);
        later_order.register_july_verified(&item, rcpt_ts + 21, &verifier).unwrap();
        assert_ne!(cohort.manifest_digest(), later_order.manifest_digest());
        let records: Vec<_> = cohort.ceiling_nowcasts().collect();
        if family == M0TargetFamily::SysLiq2July2027Ceiling {
            assert_eq!(records.len(), 1);
            assert_eq!(records[0].entry, &accepted);
            assert_eq!(records[0].bls_release_unix_secs, rcpt_ts + 10);
            assert_eq!(records[0].index_order_unix_secs, rcpt_ts + 20);
            assert_eq!(records[0].disclosure_unix_secs, sub.earliest_verifiable_disclosure_unix_secs);
        } else {
            assert!(records.is_empty());
        }
    }

    // These are relative test instants, never predictions of a release date.
    for (family, first, extra, deadline) in [
        (M0TargetFamily::T1Page520, rcpt_ts + 1, None, rcpt_ts + 1),
        (M0TargetFamily::July2027Multiplier, rcpt_ts + 10, Some(rcpt_ts), rcpt_ts),
        (M0TargetFamily::SysLiq2July2027Ceiling, rcpt_ts, Some(rcpt_ts + 10), rcpt_ts),
        (M0TargetFamily::July2027Multiplier, rcpt_ts + 20, Some(rcpt_ts + 1), rcpt_ts + 1),
        (M0TargetFamily::T1Page700, rcpt_ts + 90_000, None, M0_END_CUTOFF_2027_02_26_UTC),
    ] {
        let mut cohort = M0RegistrationBatch::new();
        cohort.pin_policy(FamilyReceiptPolicy::pin("isolated", family, rcpt_ts - 7_200, pol.authority.clone()).unwrap()).unwrap();
        let mut item = M0Submission { family, earliest_verifiable_disclosure_unix_secs: first,
            extra_cutoff_unix_secs: extra, ..sub.clone() };
        if deadline == rcpt_ts {
            for _ in 0..2 {
                assert_eq!(cohort.register_verified(&item, &verifier).unwrap_err().refusal_code(), 608);
            }
            item.earliest_verifiable_disclosure_unix_secs += 30;
            item.extra_cutoff_unix_secs = Some(rcpt_ts + 30);
            assert_eq!(cohort.register_verified(&item, &verifier).unwrap_err().refusal_code(), 560);
            assert_eq!(cohort.exclusions()[0].refusal_code, Some(608));
            assert!(cohort.public_manifest().is_empty());
        } else {
            let accepted = cohort.register_verified(&item, &verifier).unwrap();
            assert_eq!(accepted.effective_cutoff_unix_secs, deadline);
            assert!(accepted.is_nowcast);
            assert_eq!(cohort.register_verified(&item, &verifier).unwrap(), accepted);
            assert_eq!(cohort.public_manifest().len(), 1);
        }
    }

    // Valid T-1 registration succeeds; exact repeat is idempotent; altered commitment or cross-key reuse -> 560!
    let entry = batch.register_verified(&sub, &verifier).expect("register valid T-1");
    assert!(entry.is_nowcast);
    assert_eq!(batch.register_verified(&sub, &verifier).unwrap(), entry);
    let mut alias_sub = sub.clone();
    alias_sub.target_key = "fpline1:shp.deptest:fc:SYS-LIQ-1:page700.cos:2026:alias";
    assert_eq!(batch.register_verified(&alias_sub, &verifier).unwrap_err().refusal_code(), 560);
    let (_, _, cmt_alt) = make_nowcast_reg("Q-T1-P700-01-ALT", "C001060", true);
    let rcpt_alt = make_signed_tlog_receipt(&cmt_alt, rcpt_ts, "tlog.m0.v1", anchor, &key);
    let mut conflict_sub = sub.clone();
    conflict_sub.commitment = &cmt_alt;
    conflict_sub.receipt = &rcpt_alt;
    assert_eq!(batch.register_verified(&conflict_sub, &verifier).unwrap_err().refusal_code(), 560);

    // Missed cutoff (receipt at/after earliest disclosure) -> 608 and recorded in exclusion manifest!
    let rcpt_late = make_signed_tlog_receipt_in_tree(&cmt_late, late_ts, 1, 2, pinned_root, vec![l0], "tlog.m0.v1", anchor, &key);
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
    // Exact replay of already-excluded key returns 608; altered payload returns 560 KeyConflict!
    assert_eq!(batch.register_verified(&late_sub, &verifier).unwrap_err().refusal_code(), 608);
    assert_eq!(batch.exclusions().len(), 1);
    assert_eq!(batch.exclusions()[0].refusal_code, Some(608));
    let mut retry_excluded = late_sub.clone();
    retry_excluded.earliest_verifiable_disclosure_unix_secs = M0_END_CUTOFF_2027_02_26_UTC + 100;
    assert_eq!(batch.register_verified(&retry_excluded, &verifier).unwrap_err().refusal_code(), 560);
    // Reusing an excluded late commitment under a NEW target_key with looser cutoff -> 560 KeyConflict!
    let mut rekey_excluded = retry_excluded.clone();
    rekey_excluded.target_key = "fpline1:shp.deptest:fc:SYS-LIQ-2:page700.cos:2026:rekey";
    assert_eq!(batch.register_verified(&rekey_excluded, &verifier).unwrap_err().refusal_code(), 560);
    // Mutating model_spec_digest on same excluded key -> 560 KeyConflict (not 608)!
    let mut mut_spec_ex = late_sub.clone();
    mut_spec_ex.model_spec_digest = hash(b"engine@altered");
    assert_eq!(batch.register_verified(&mut_spec_ex, &verifier).unwrap_err().refusal_code(), 560);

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
            .audit_gate_core_12_m0_internal("registrar-alice", std::slice::from_ref(&pkt), &verifier)
            .unwrap_err()
            .refusal_code(),
        201
    );
    assert_eq!(
        batch
            .audit_gate_core_12_m0_internal("registrar-bot", std::slice::from_ref(&pkt), &verifier)
            .unwrap_err()
            .refusal_code(),
        201
    );
    // Extra unreferenced opening packet refused (201).
    let mut extra_pkt = pkt.clone();
    extra_pkt.target_key = "fpline1:shp.deptest:fc:UNKNOWN:0";
    assert_eq!(
        batch
            .audit_gate_core_12_m0_internal("reviewer-bob", &[pkt.clone(), extra_pkt], &verifier)
            .unwrap_err()
            .refusal_code(),
        201
    );
    // A later discovery can only tighten the bound. Use the publication
    // instant, not the time a mirror was crawled or a snapshot was restarted.
    let original_manifest = batch.manifest_digest();
    let posting = fpline_forecast::DisclosureEvidence {
        question_id: reg.question_id.clone(), respondent_id: reg.respondent_id.clone(),
        earliest_public_disclosure_unix_secs: rcpt_ts + 60,
        disclosure_locator: "fixture:ecollection".into(), observation_source_digest: hash(b"posting"),
    };
    let mirror = fpline_forecast::DisclosureEvidence {
        earliest_public_disclosure_unix_secs: rcpt_ts, disclosure_locator: "fixture:public-mirror".into(),
        observation_source_digest: hash(b"mirror"), ..posting.clone()
    };
    let mut wrong = mirror.clone();
    wrong.respondent_id = "C000702".into();
    assert_eq!(batch.at_disclosures([(&pkt, &wrong)]).unwrap_err().refusal_code(), 608);
    let mut earlier = batch.at_disclosures([(&pkt, &posting)]).unwrap();
    assert_eq!(earlier.register_verified(&sub, &verifier).unwrap().effective_cutoff_unix_secs, rcpt_ts + 60);
    let mut corrected = earlier.at_disclosures([(&pkt, &mirror), (&pkt, &posting)]).unwrap();
    let reversed = batch.at_disclosures([(&pkt, &posting), (&pkt, &mirror)]).unwrap();
    assert_eq!(corrected.manifest_digest(), reversed.manifest_digest());
    assert_ne!(corrected.manifest_digest(), original_manifest);
    assert_eq!(corrected.exclusions().len(), 2);
    let excluded = corrected.exclusions().into_iter().find(|x| x.target_key == sub.target_key).unwrap();
    assert_eq!(excluded.refusal_code, Some(608));
    assert_eq!(excluded.evidence_digest, mirror.observation_source_digest);
    assert!(corrected.public_manifest().is_empty());
    assert_eq!(corrected.register_verified(&sub, &verifier).unwrap_err().refusal_code(), 608);
    let alias = M0Submission { target_key: "retry-via-new-key", ..sub.clone() };
    assert_eq!(corrected.register_verified(&alias, &verifier).unwrap_err().refusal_code(), 560);
    let invalidated = corrected.audit_gate_core_12_m0_internal("reviewer-bob", &[], &verifier).unwrap();
    assert!(!invalidated.passed);
    assert_eq!(invalidated.counted_prospective_count, 0);
    assert_eq!(invalidated.excluded_missed_cutoff_count, 2);
    assert_eq!(batch.manifest_digest(), original_manifest);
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

    // Wave-6 B-#7: overflow-free RM26-6 multiplier for coprime 10^33, Mersenne prime i128::MAX, and r >= b2 (gcd(10^6, b) > 1).
    let huge_base: i128 = 1_000_000_000_000_000_000_000_000_000_000_000;
    assert_eq!(
        compute_rm26_6_multiplier_millionths(huge_base, huge_base + 1).expect("coprime 10^33"),
        994_500
    );
    assert_eq!(
        compute_rm26_6_multiplier_millionths(i128::MAX - 1, i128::MAX).expect("Mersenne prime i128::MAX"),
        994_500
    );
    assert_eq!(
        compute_rm26_6_multiplier_millionths(599, 300).expect("gcd(10^6, 300)=100 with r=299 >= b2=3"),
        1_991_167
    );

    // Wave-6/7 B-#12 & M-3: separator/window-normalized holdout check catches cross-delimiter & duplicate-sep bypasses.
    for key_bad in [
        "gtn-xpress-athol-hp",
        "gtn:xpress:athol_hp",
        "fpline1:shp.deptest:fc:GTN:gtn-xpress-athol-hp:2026:g0",
        "fpline1:shp.deptest:fc:gtn:xpress:athol_hp:2026:g0",
        "gtn/xpress/athol_hp:2026",
        "fc:gtn:xpress:athol:hp",
        "gtn xpress athol hp",
        "gtn--xpress--athol__hp.",
        "(gtn.xpress.athol_hp)",
        "key=gtn.xpress.athol_hp",
        // Wave-8 D-MED #4: unlisted delimiters and Unicode hyphens.
        "gtn+xpress+athol+hp",
        "{gtn.xpress.athol_hp}",
        "\"gtn.xpress.athol_hp\"",
        "'gtn.xpress.athol_hp'",
        "<gtn.xpress.athol_hp>",
        "gtn.xpress.athol_hp?v=1",
        "gtn.xpress.athol_hp#1",
        "gtn.xpress.athol_hp&x=1",
        "id@gtn.xpress.athol_hp",
        "~gtn.xpress.athol_hp",
        "gtn%xpress%athol%hp",
        "gtn\u{2010}xpress\u{2010}athol\u{2010}hp",
        "gtn\u{2212}xpress\u{2013}athol\u{2014}hp",
    ] {
        let mut hold_sub = sub.clone();
        hold_sub.target_key = key_bad;
        assert_eq!(batch.register_verified(&hold_sub, &verifier).unwrap_err().refusal_code(), 201, "missed holdout {key_bad}");
    }
    for key_ok in ["gtn.xpress.athol_hp_v2", "non_gtn.xpress.athol_hp"] {
        let mut ok_batch = M0RegistrationBatch::new();
        ok_batch.pin_policy(pol.clone()).unwrap();
        let mut ok_sub = sub.clone();
        ok_sub.target_key = key_ok;
        assert!(ok_batch.register_verified(&ok_sub, &verifier).is_ok(), "false-positive holdout on {key_ok}");
    }

    // Wave-6/7/8 B-#8, M-8 & D-MED #6: mutating NON-BINDING extra_cutoff_unix_secs (> effective_cutoff so
    // effective_cutoff stays unchanged!) or receipt.kind triggers 560 KeyConflict on BOTH excluded and registered keys!
    let mut mut_extra = late_sub.clone();
    mut_extra.extra_cutoff_unix_secs = Some(late_ts + 50);
    assert_eq!(batch.register_verified(&mut_extra, &verifier).unwrap_err().refusal_code(), 560);
    let mut alt_kind_rcpt = rcpt_late.clone();
    alt_kind_rcpt.kind = TimeReceiptKind::TransparencyLog {
        log_id: "tlog.m0.alt".into(),
        checkpoint_index: 1,
        inclusion_proof_digest: hash(&rcpt_late.proof_bytes),
    };
    let mut mut_kind = late_sub.clone();
    mut_kind.receipt = &alt_kind_rcpt;
    assert_eq!(batch.register_verified(&mut_kind, &verifier).unwrap_err().refusal_code(), 560);

    let mut reg_mut_extra = sub.clone();
    reg_mut_extra.extra_cutoff_unix_secs = Some(M0_END_CUTOFF_2027_02_26_UTC + 123);
    assert_eq!(batch.register_verified(&reg_mut_extra, &verifier).unwrap_err().refusal_code(), 560);
    let mut reg_alt_rcpt = sub.receipt.clone();
    reg_alt_rcpt.kind = TimeReceiptKind::TransparencyLog {
        log_id: "tlog.m0.reg.alt".into(),
        checkpoint_index: 2,
        inclusion_proof_digest: hash(&sub.receipt.proof_bytes),
    };
    let mut reg_mut_kind = sub.clone();
    reg_mut_kind.receipt = &reg_alt_rcpt;
    assert_eq!(batch.register_verified(&reg_mut_kind, &verifier).unwrap_err().refusal_code(), 560);
}
