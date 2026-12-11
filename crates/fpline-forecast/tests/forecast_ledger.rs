//! Contract tests for `BD-038` forecast ledger in `fpline-forecast`:
//! - Frozen `ForecastRegistration` (`fc_...`) with canonical BLAKE3 digest
//! - High-entropy 256-bit blinding nonce (rejects all-zero / constant nonces)
//! - Blinded commitment open & tamper refusal
//! - Independent pre-resolution receipt (RFC 3161 TSA & Transparency Log)
//! - `FPLINE-REF-608` (`LateRegistration`, exit 7) when disclosure <= receipt
//! - `Counted`, `Nowcast`, and `Void` dispositions paired with `BD-039` proper scores
#![forbid(unsafe_code)]

use fpline_core::hash::{Hasher, hash};
use fpline_core::{CanonicalF64, DeploymentId, Opid, WorldId};
use fpline_forecast::{
    BlindedCommitment, BlindingNonce, COMMITMENT_DOMAIN_PREFIX, DisclosureEvidence, EventSpace,
    ForecastEstimand, ForecastOutcome, ForecastRegistration, IndependentTimeReceipt,
    LedgerForecastError, Probability, QuantitySpace, RegisteredLaw, ResolutionDisposition,
    TimeReceiptKind, correct_resolution, resolve_forecast,
};

fn test_world() -> WorldId {
    WorldId::ShadowOperator {
        deployment: DeploymentId::new("deptest").expect("deployment"),
        opid: Opid::new(1).expect("opid"),
    }
}

fn nonce_a() -> BlindingNonce {
    let bytes = *hash(b"bd038-fresh-entropy-nonce-a").as_bytes();
    BlindingNonce::from_bytes(bytes).expect("high-entropy nonce")
}

fn pinned_tsa_receipt(commitment: &BlindedCommitment, receipt_unix_secs: i64) -> IndependentTimeReceipt {
    let mut proof_bytes = b"RFC3161-TSTINFO-V1:".to_vec();
    proof_bytes.extend_from_slice(commitment.commitment_digest.as_bytes());
    proof_bytes.extend_from_slice(&receipt_unix_secs.to_le_bytes());
    let token_digest = hash(&proof_bytes);
    IndependentTimeReceipt {
        commitment_digest: commitment.commitment_digest,
        receipt_unix_secs,
        trust_anchor_digest: hash(b"rfc3161-root-ca-pin-v1"),
        proof_bytes,
        kind: TimeReceiptKind::Rfc3161Tsa {
            authority_id: "tsa.example.rfc3161".into(),
            token_digest,
        },
    }
}

fn pinned_tlog_receipt(
    commitment: &BlindedCommitment,
    receipt_unix_secs: i64,
    checkpoint_index: u64,
) -> IndependentTimeReceipt {
    let mut proof_bytes = format!("TLOG-CHECKPOINT-{checkpoint_index}:").into_bytes();
    proof_bytes.extend_from_slice(commitment.commitment_digest.to_hex().as_bytes());
    let inclusion_proof_digest = hash(&proof_bytes);
    IndependentTimeReceipt {
        commitment_digest: commitment.commitment_digest,
        receipt_unix_secs,
        trust_anchor_digest: hash(b"tlog-public-root-key-v1"),
        proof_bytes,
        kind: TimeReceiptKind::TransparencyLog {
            log_id: "tlog.public.v1".into(),
            checkpoint_index,
            inclusion_proof_digest,
        },
    }
}

#[test]
fn blinded_commit_reveal_and_late_registration_608() {
    // Low-entropy constant nonces MUST be refused.
    assert_eq!(
        BlindingNonce::from_bytes([0u8; 32]),
        Err(LedgerForecastError::WeakNonce)
    );
    assert_eq!(
        BlindingNonce::from_bytes([0xAAu8; 32]),
        Err(LedgerForecastError::WeakNonce)
    );

    let space = QuantitySpace::new("page700_cos", "USD").expect("space");
    let law = RegisteredLaw::Gaussian {
        space: space.clone(),
        mean: CanonicalF64::new(100_000_000.0).expect("mean"),
        std_dev: CanonicalF64::new(5_000_000.0).expect("sd"),
    };
    let target_start = 1_767_225_600; // 2026-01-01T00:00:00Z
    let reg = ForecastRegistration::freeze(
        test_world(),
        "Q-T1-C000118-2026-COS",
        "C000118",
        "anc_0000000000000001",
        "analyst-alice",
        ForecastEstimand::Observable,
        target_start,
        "ferc.ecollection:Form6:Page700:Line9:earliest-filing",
        law,
        vec![hash(b"prior-2025-form6")],
        false,
    )
    .expect("freeze registration");

    let nonce = nonce_a();
    let commitment = BlindedCommitment::commit(&reg, nonce);
    assert!(commitment.registration_id.starts_with("fc_"));
    commitment.verify_reveal(&reg, nonce).expect("valid reveal");

    // Wrong nonce MUST refuse CommitmentMismatch (608, exit 7).
    let wrong_nonce = BlindingNonce::from_bytes(*hash(b"wrong-nonce").as_bytes()).unwrap();
    let mismatch = commitment
        .verify_reveal(&reg, wrong_nonce)
        .expect_err("wrong nonce must refuse");
    assert_eq!(mismatch, LedgerForecastError::CommitmentMismatch);
    assert_eq!(mismatch.refusal_code(), 608);
    assert_eq!(mismatch.exit_code(), 7);

    // Receipt strictly before target_start and disclosure -> eligible for Counted.
    let receipt = pinned_tsa_receipt(&commitment, 1_760_000_000);
    let outcome = ForecastOutcome::Real {
        space,
        value: CanonicalF64::new(102_500_000.0).expect("obs"),
    };

    // Late registration: earliest public disclosure <= receipt timestamp MUST refuse FPLINE-REF-608 (exit 7)!
    let late_disclosure = DisclosureEvidence {
        question_id: "Q-T1-C000118-2026-COS".into(),
        respondent_id: "C000118".into(),
        earliest_public_disclosure_unix_secs: 1_760_000_000,
        disclosure_locator: "ferc:elibrary:2025-10-09-early".into(),
        observation_source_digest: hash(b"early-disclosure"),
    };
    let err = resolve_forecast(
        &reg,
        &commitment,
        nonce,
        &receipt,
        &late_disclosure,
        Some(&outcome),
        None,
    )
    .expect_err("must refuse late registration");
    assert_eq!(err.refusal_code(), 608);
    assert_eq!(err.exit_code(), 7);

    // Valid pre-disclosure receipt -> Counted with exact BD-039 Gaussian CRPS & log score!
    let valid_disclosure = DisclosureEvidence {
        question_id: "Q-T1-C000118-2026-COS".into(),
        respondent_id: "C000118".into(),
        earliest_public_disclosure_unix_secs: 1_776_470_400,
        disclosure_locator: "ferc:elibrary:2026-04-18-form6".into(),
        observation_source_digest: hash(b"realized-form6"),
    };
    let resolved = resolve_forecast(
        &reg,
        &commitment,
        nonce,
        &receipt,
        &valid_disclosure,
        Some(&outcome),
        None,
    )
    .expect("resolve counted forecast");
    assert_eq!(resolved.disposition, ResolutionDisposition::Counted);
    assert!(resolved.primary_score.is_some());
    assert!(resolved.secondary_log_score.is_some());
    assert!(resolved.primary_score.as_ref().unwrap().require_full_law().is_ok());
}

#[test]
fn nowcast_bernoulli_and_void_dispositions() {
    let event = EventSpace::new("ceiling_increase_july_2027").expect("event");
    let reg = ForecastRegistration::freeze(
        test_world(),
        "Q-CEIL-2027",
        "RM93-11",
        "anc_0000000000000002",
        "analyst-bob",
        ForecastEstimand::Observable,
        1_800_000_000,
        "ferc.rm93-11:notice:2027-05",
        RegisteredLaw::Bernoulli {
            event: event.clone(),
            probability: Probability::new(CanonicalF64::new(0.8).unwrap()).unwrap(),
        },
        vec![],
        true, // flagged nowcast at issue (e.g. Form 3-Q partial year already public)
    )
    .expect("freeze nowcast");
    let nonce = nonce_a();
    let commit = BlindedCommitment::commit(&reg, nonce);
    let receipt = pinned_tlog_receipt(&commit, 1_770_000_000, 42);
    let disclosure = DisclosureEvidence {
        question_id: "Q-CEIL-2027".into(),
        respondent_id: "RM93-11".into(),
        earliest_public_disclosure_unix_secs: 1_770_100_000,
        disclosure_locator: "ferc:notice:2027-05-15".into(),
        observation_source_digest: hash(b"notice-2027"),
    };
    let out = ForecastOutcome::Binary {
        event,
        occurred: true,
    };
    let res = resolve_forecast(&reg, &commit, nonce, &receipt, &disclosure, Some(&out), None)
        .expect("resolve nowcast");
    assert_eq!(res.disposition, ResolutionDisposition::Nowcast);
    let brier = res.primary_score.expect("brier").loss().finite().unwrap().get();
    assert!((brier - 0.04).abs() < 1e-12);

    // Void disposition scores nothing and retains reason; supplying BOTH outcome & void_reason fails.
    assert!(matches!(
        resolve_forecast(
            &reg,
            &commit,
            nonce,
            &receipt,
            &disclosure,
            Some(&out),
            Some("conflicting void"),
        ),
        Err(LedgerForecastError::OutcomeLawMismatch(_))
    ));
    let voided = resolve_forecast(
        &reg,
        &commit,
        nonce,
        &receipt,
        &disclosure,
        None,
        Some("pipeline cancelled before target period"),
    )
    .expect("resolve void");
    assert!(matches!(voided.disposition, ResolutionDisposition::Void { .. }));
    assert!(voided.primary_score.is_none());

    // Distinct outcomes and void reasons MUST produce distinct resolution digests!
    let out_false = ForecastOutcome::Binary {
        event: EventSpace::new("ceiling_increase_july_2027").expect("event"),
        occurred: false,
    };
    let res_false = resolve_forecast(
        &reg,
        &commit,
        nonce,
        &receipt,
        &disclosure,
        Some(&out_false),
        None,
    )
    .expect("resolve false");
    assert_ne!(res.resolution_digest, res_false.resolution_digest);
    let voided2 = resolve_forecast(
        &reg,
        &commit,
        nonce,
        &receipt,
        &disclosure,
        None,
        Some("different void reason"),
    )
    .expect("resolve void 2");
    assert_ne!(voided.resolution_digest, voided2.resolution_digest);
}

#[test]
fn bd038_exact_wire_formula_derived_nowcast_target_binding_proof_608_and_corrections() {
    let space = QuantitySpace::new("page700_cos", "USD").expect("space");
    let target_start = 1_767_225_600; // 2026-01-01T00:00:00Z
    let reg = ForecastRegistration::freeze(
        test_world(),
        "Q-T1-C000118-2026-COS",
        "C000118",
        "anc_0000000000000003",
        "analyst-alice",
        ForecastEstimand::Observable,
        target_start,
        "ferc.ecollection:Form6:Page700:Line9:earliest-filing",
        RegisteredLaw::Gaussian {
            space: space.clone(),
            mean: CanonicalF64::new(100.0).unwrap(),
            std_dev: CanonicalF64::new(10.0).unwrap(),
        },
        vec![],
        false, // NOT flagged nowcast at issue
    )
    .expect("freeze");
    let nonce1 = nonce_a();
    let nonce2 = BlindingNonce::from_bytes(*hash(b"bd038-fresh-entropy-nonce-b").as_bytes()).unwrap();
    let c1 = BlindedCommitment::commit(&reg, nonce1);
    let c2 = BlindedCommitment::commit(&reg, nonce2);

    // 1. Exact BD-038 wire commitment formula: BLAKE3("fpline.fc.v1" || nonce_32 || canonical_record_bytes).
    let mut h = Hasher::new();
    h.update(COMMITMENT_DOMAIN_PREFIX);
    h.update(nonce1.as_bytes());
    h.update(&reg.canonical_record_bytes());
    assert_eq!(c1.commitment_digest, h.finalize());
    assert_eq!(
        c1.registration_id,
        format!("fc_{}", &c1.commitment_digest.to_hex()[..16])
    );
    // Changing ONLY the blinding nonce changes BOTH commitment_digest AND public registration_id (zero unblinded leak).
    assert_ne!(c1.commitment_digest, c2.commitment_digest);
    assert_ne!(c1.registration_id, c2.registration_id);

    // 2. Relabelled fc_ registration_id MUST refuse CommitmentMismatch (608, exit 7).
    let relabelled = BlindedCommitment {
        registration_id: "fc_0000000000000000".into(),
        commitment_digest: c1.commitment_digest,
    };
    let relabel_err = relabelled.verify_reveal(&reg, nonce1).expect_err("relabel must fail");
    assert_eq!(relabel_err, LedgerForecastError::CommitmentMismatch);
    assert_eq!(relabel_err.refusal_code(), 608);

    // 3. Unverifiable / missing proof bytes or missing imprint or zero trust anchor ALL refuse 608 (exit 7).
    let outcome = ForecastOutcome::Real {
        space,
        value: CanonicalF64::new(105.0).unwrap(),
    };
    let valid_disc = DisclosureEvidence {
        question_id: "Q-T1-C000118-2026-COS".into(),
        respondent_id: "C000118".into(),
        earliest_public_disclosure_unix_secs: 1_776_470_400,
        disclosure_locator: "ferc:elibrary:2026-04-18".into(),
        observation_source_digest: hash(b"realized-form6"),
    };
    let mut bad_imprint = pinned_tsa_receipt(&c1, 1_760_000_000);
    bad_imprint.proof_bytes = b"proof-without-commitment-imprint".to_vec();
    bad_imprint.kind = TimeReceiptKind::Rfc3161Tsa {
        authority_id: "tsa.example".into(),
        token_digest: hash(&bad_imprint.proof_bytes),
    };
    let e_imprint = resolve_forecast(&reg, &c1, nonce1, &bad_imprint, &valid_disc, Some(&outcome), None)
        .expect_err("missing imprint must refuse 608");
    assert_eq!(e_imprint.refusal_code(), 608);
    assert_eq!(e_imprint.exit_code(), 7);

    let mut bad_anchor = pinned_tsa_receipt(&c1, 1_760_000_000);
    bad_anchor.trust_anchor_digest = fpline_core::Digest::from_bytes([0u8; 32]);
    let e_anchor = resolve_forecast(&reg, &c1, nonce1, &bad_anchor, &valid_disc, Some(&outcome), None)
        .expect_err("zero trust anchor must refuse 608");
    assert_eq!(e_anchor.refusal_code(), 608);

    // 4. Cross-respondent disclosure MUST refuse OutcomeLawMismatch (617)!
    let good_early_receipt = pinned_tsa_receipt(&c1, 1_760_000_000);
    let wrong_resp_disc = DisclosureEvidence {
        respondent_id: "C000999".into(),
        ..valid_disc.clone()
    };
    let e_resp = resolve_forecast(&reg, &c1, nonce1, &good_early_receipt, &wrong_resp_disc, Some(&outcome), None)
        .expect_err("cross-respondent disclosure must fail");
    assert!(matches!(e_resp, LedgerForecastError::OutcomeLawMismatch(_)));
    assert_eq!(e_resp.refusal_code(), 617);

    // 5. AUTOMATIC DERIVED NOWCAST: receipt on 2026-01-02 (after target_start 2026-01-01)
    //    even with is_nowcast_at_issue == false MUST resolve as Nowcast, NOT Counted!
    let post_start_receipt = pinned_tsa_receipt(&c1, target_start + 86_400);
    let derived_nowcast =
        resolve_forecast(&reg, &c1, nonce1, &post_start_receipt, &valid_disc, Some(&outcome), None)
            .expect("resolve post-start pre-disclosure as nowcast");
    assert_eq!(derived_nowcast.disposition, ResolutionDisposition::Nowcast);

    // 6. Append-only post-resolution correction (Counted -> Uncounted / Withheld) chains prior_resolution_digest!
    let counted =
        resolve_forecast(&reg, &c1, nonce1, &good_early_receipt, &valid_disc, Some(&outcome), None)
            .expect("resolve counted");
    assert_eq!(counted.disposition, ResolutionDisposition::Counted);
    let corr = correct_resolution(
        &counted,
        ResolutionDisposition::Uncounted {
            reason: "later audit found prior 10-K pre-announcement".into(),
        },
        hash(b"audit-erratum-evidence"),
    )
    .expect("append correction");
    assert_eq!(corr.registration_id, counted.registration_id);
    assert_eq!(corr.prior_resolution_digest, counted.resolution_digest);
    assert_eq!(corr.new_disposition.as_str(), "uncounted");

    let withheld = correct_resolution(
        &counted,
        ResolutionDisposition::Withheld {
            reason: "pending independent reviewer sign-off".into(),
        },
        hash(b"withheld-evidence"),
    )
    .expect("withheld correction");
    assert_eq!(withheld.new_disposition.as_str(), "withheld");
    assert_ne!(corr.correction_digest, withheld.correction_digest);

    // Promoting non-Counted -> Counted refuses 608 (exit 7); promoting Void/Uncounted -> Nowcast refuses 608;
    // vacuous no-op correction refuses 201; bare "anc_" rejected by freeze.
    let promo_err = correct_resolution(&derived_nowcast, ResolutionDisposition::Counted, hash(b"ev"))
        .expect_err("cannot promote Nowcast to Counted");
    assert_eq!(promo_err.refusal_code(), 608);
    assert_eq!(promo_err.exit_code(), 7);
    let noop_err = correct_resolution(&counted, ResolutionDisposition::Counted, hash(b"ev"))
        .expect_err("vacuous no-op rejected");
    assert_eq!(noop_err.refusal_code(), 201);
    let voided = resolve_forecast(&reg, &c1, nonce1, &good_early_receipt, &valid_disc, None, Some("cancelled"))
        .expect("voided");
    assert_eq!(
        correct_resolution(&voided, ResolutionDisposition::Nowcast, hash(b"ev"))
            .unwrap_err()
            .refusal_code(),
        608
    );
    assert_eq!(
        ForecastRegistration::freeze(
            test_world(),
            "Q",
            "C1",
            "anc_",
            "alice",
            ForecastEstimand::Observable,
            target_start,
            "rule",
            reg.law.clone(),
            vec![],
            false,
        )
        .unwrap_err()
        .refusal_code(),
        201
    );
    // Struct-literal invalid ForecastRegistration is rejected by resolve_forecast; spoofed fc_ rejected by validate_for!
    let mut bad_lit = reg.clone();
    bad_lit.question_id = String::new();
    let bad_cmt = BlindedCommitment::commit(&bad_lit, nonce1);
    let bad_rcpt = pinned_tsa_receipt(&bad_cmt, 1_760_000_000);
    let mut bad_disc = valid_disc.clone();
    bad_disc.question_id = String::new();
    assert_eq!(
        resolve_forecast(&bad_lit, &bad_cmt, nonce1, &bad_rcpt, &bad_disc, None, Some("void"))
            .unwrap_err()
            .refusal_code(),
        201
    );
    let spoof_cmt = BlindedCommitment {
        registration_id: "C001060-Alliance".into(),
        commitment_digest: c1.commitment_digest,
    };
    assert_eq!(good_early_receipt.validate_for(&spoof_cmt), Err(LedgerForecastError::CommitmentMismatch));

    // Wave-6 B-#10: unsorted or duplicate source_digests on struct-literal ForecastRegistration fail validate().
    let d_lo = hash(b"src-alpha");
    let d_hi = hash(b"src-beta");
    let (a, b) = if d_lo < d_hi { (d_lo, d_hi) } else { (d_hi, d_lo) };
    let mut unsorted = reg.clone();
    unsorted.source_digests = vec![b, a];
    assert_eq!(unsorted.validate().unwrap_err().refusal_code(), 201);
    let mut dup_src = reg.clone();
    dup_src.source_digests = vec![a, a];
    assert_eq!(dup_src.validate().unwrap_err().refusal_code(), 201);

    // A later correction must extend the current proof, not branch silently
    // from the original resolution. Original registration and losses are intact.
    let original_resolution = counted.clone();
    let original_registration = reg.canonical_record_bytes();
    let first_correction = corr.clone();
    let evidence = hash(b"later-disclosure-review");
    let disposition = ResolutionDisposition::Withheld {
        reason: "uncertain publication precision requires withholding".into(),
    };
    let next = corr.append(disposition.clone(), evidence).expect("extend correction");
    assert_eq!(next.registration_id, counted.registration_id);
    assert_eq!(next.prior_resolution_digest, corr.correction_digest);
    assert_eq!(next, corr.append(disposition.clone(), evidence).unwrap());
    let branched = correct_resolution(&counted, disposition.clone(), evidence).unwrap();
    assert_ne!(next.correction_digest, branched.correction_digest);
    let third = next.append(disposition, evidence).expect("retain another review");
    assert_eq!(third.prior_resolution_digest, next.correction_digest);
    assert_ne!(third.correction_digest, next.correction_digest);
    assert_eq!(corr, first_correction);
    assert_eq!(counted, original_resolution);
    assert_eq!(reg.canonical_record_bytes(), original_registration);
    assert!(next.append(
        ResolutionDisposition::Uncounted { reason: "  ".into() }, evidence,
    ).is_err());
    assert!(next.append(
        ResolutionDisposition::Uncounted { reason: "source evidence unavailable".into() },
        fpline_core::Digest::from_bytes([0; 32]),
    ).is_err());
}
