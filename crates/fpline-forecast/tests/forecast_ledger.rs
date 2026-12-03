//! Contract tests for `BD-038` forecast ledger in `fpline-forecast`:
//! - Frozen `ForecastRegistration` (`fc_...`) with canonical BLAKE3 digest
//! - High-entropy 256-bit blinding nonce (rejects all-zero / constant nonces)
//! - Blinded commitment open & tamper refusal
//! - Independent pre-resolution receipt (RFC 3161 TSA & Transparency Log)
//! - `FPLINE-REF-608` (`LateRegistration`, exit 7) when disclosure <= receipt
//! - `Counted`, `Nowcast`, and `Void` dispositions paired with `BD-039` proper scores
#![forbid(unsafe_code)]

use fpline_core::hash::hash;
use fpline_core::{CanonicalF64, DeploymentId, Opid, WorldId};
use fpline_forecast::{
    BlindedCommitment, BlindingNonce, DisclosureEvidence, EventSpace, ForecastEstimand,
    ForecastOutcome, ForecastRegistration, IndependentTimeReceipt, LedgerForecastError,
    Probability, QuantitySpace, RegisteredLaw, ResolutionDisposition, TimeReceiptKind,
    resolve_forecast,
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
    let reg = ForecastRegistration::freeze(
        test_world(),
        "Q-T1-C000118-2026-COS",
        "anc_0000000000000001",
        "analyst-alice",
        ForecastEstimand::Observable,
        "ferc.ecollection:Form6:Page700:Line9:earliest-filing",
        law,
        vec![hash(b"prior-2025-form6")],
        false,
    )
    .expect("freeze registration");
    assert!(reg.registration_id.starts_with("fc_"));

    let nonce = nonce_a();
    let commitment = BlindedCommitment::commit(&reg, nonce);
    commitment.verify_reveal(&reg, nonce).expect("valid reveal");

    // Wrong nonce MUST refuse CommitmentMismatch.
    let wrong_nonce = BlindingNonce::from_bytes(*hash(b"wrong-nonce").as_bytes()).unwrap();
    assert_eq!(
        commitment.verify_reveal(&reg, wrong_nonce),
        Err(LedgerForecastError::CommitmentMismatch)
    );

    let receipt = IndependentTimeReceipt {
        commitment_digest: commitment.commitment_digest,
        receipt_unix_secs: 1_760_000_000,
        kind: TimeReceiptKind::Rfc3161Tsa {
            authority_id: "tsa.example.rfc3161".into(),
            token_digest: hash(b"tsa-token-1"),
        },
    };
    let outcome = ForecastOutcome::Real {
        space,
        value: CanonicalF64::new(102_500_000.0).expect("obs"),
    };

    // Late registration: earliest public disclosure <= receipt timestamp MUST refuse FPLINE-REF-608 (exit 7)!
    let late_disclosure = DisclosureEvidence {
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
        earliest_public_disclosure_unix_secs: 1_760_086_400,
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
        "anc_0000000000000002",
        "analyst-bob",
        ForecastEstimand::Observable,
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
    let receipt = IndependentTimeReceipt {
        commitment_digest: commit.commitment_digest,
        receipt_unix_secs: 1_770_000_000,
        kind: TimeReceiptKind::TransparencyLog {
            log_id: "tlog.public.v1".into(),
            checkpoint_index: 42,
            inclusion_proof_digest: hash(b"merkle-inclusion-42"),
        },
    };
    let disclosure = DisclosureEvidence {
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
