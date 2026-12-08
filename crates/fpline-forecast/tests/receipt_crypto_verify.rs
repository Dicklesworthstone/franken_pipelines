#![forbid(unsafe_code)]
//! Strict offline ASN.1/DER RFC 3161 `TSTInfo` & RFC 6962 Merkle inclusion-proof tests (`BD-038`).

use fpline_core::hash::{hash, keyed_hash};
use fpline_core::{CanonicalF64, DeploymentId, Digest, Opid, WorldId};
use fpline_forecast::{
    BlindedCommitment, BlindingNonce, ForecastEstimand, ForecastRegistration,
    IndependentTimeReceipt, LedgerForecastError, ParsedMerkleProof, QuantitySpace,
    ReceiptSignatureVerifier, RegisteredLaw, TimeReceiptKind, encode_merkle_proof_frame,
    merkle_leaf_hash_blake3, merkle_node_hash_blake3, parse_der_generalized_time,
    parse_rfc3161_tst_info, verify_merkle_inclusion_proof,
};

fn der_tlv(tag: u8, body: &[u8]) -> Vec<u8> {
    let mut out = vec![tag];
    if body.len() < 0x80 {
        out.push(body.len() as u8);
    } else if body.len() <= 0xff {
        out.push(0x81);
        out.push(body.len() as u8);
    } else {
        out.push(0x82);
        out.extend_from_slice(&(body.len() as u16).to_be_bytes());
    }
    out.extend_from_slice(body);
    out
}

fn build_tst_info(imprint: &[u8], gen_time_ascii: &[u8]) -> Vec<u8> {
    let ver = der_tlv(0x02, &[1]);
    let policy = der_tlv(0x06, &[0x2a, 0x03, 0x04]);
    let alg = der_tlv(0x30, &der_tlv(0x06, &[0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x02, 0x01]));
    let mut mi_body = alg;
    mi_body.extend_from_slice(&der_tlv(0x04, imprint));
    let mi = der_tlv(0x30, &mi_body);
    let serial = der_tlv(0x02, &[0x01, 0x2a]);
    let gt = der_tlv(0x18, gen_time_ascii);
    let mut seq = Vec::new();
    seq.extend_from_slice(&ver);
    seq.extend_from_slice(&policy);
    seq.extend_from_slice(&mi);
    seq.extend_from_slice(&serial);
    seq.extend_from_slice(&gt);
    der_tlv(0x30, &seq)
}

fn wrap_signed_token(tst: &[u8], sig: &[u8]) -> Vec<u8> {
    let mut body = der_tlv(0x04, tst);
    body.extend_from_slice(&der_tlv(0x04, sig));
    der_tlv(0x30, &body)
}

struct KeyedBlake3TestVerifier {
    expected_anchor: Digest,
    key: [u8; 32],
}

impl ReceiptSignatureVerifier for KeyedBlake3TestVerifier {
    fn verify_signature(
        &self,
        _authority: &str,
        trust_anchor_digest: Digest,
        signed_bytes: &[u8],
        signature: &[u8],
    ) -> Result<(), &'static str> {
        if trust_anchor_digest != self.expected_anchor {
            return Err("unpinned trust anchor");
        }
        let expected = keyed_hash(&self.key, signed_bytes);
        if signature == expected.as_bytes() {
            Ok(())
        } else {
            Err("invalid receipt signature")
        }
    }
}

fn sample_commitment() -> BlindedCommitment {
    let world = WorldId::ShadowOperator {
        deployment: DeploymentId::new("deptest").expect("deployment"),
        opid: Opid::new(1).expect("opid"),
    };
    let space = QuantitySpace::new("oil_index_multiplier", "ratio").expect("space");
    let law = RegisteredLaw::Gaussian {
        space,
        mean: CanonicalF64::new(1.014_290).expect("mean"),
        std_dev: CanonicalF64::new(0.015).expect("sd"),
    };
    let reg = ForecastRegistration::freeze(
        world,
        "Q-RATES-2027-07",
        "C000118",
        "anc_0000000000000001",
        "analyst-alice",
        ForecastEstimand::Observable,
        1_798_761_600, // 2027-01-01T00:00:00Z
        "ferc.ecollection:Form6:Page700:Line9:earliest-filing",
        law,
        vec![hash(b"prior-2025-form6")],
        false,
    )
    .expect("freeze registration");
    let nonce = BlindingNonce::from_bytes(*hash(b"receipt-verify-nonce-1").as_bytes()).expect("nonce");
    BlindedCommitment::commit(&reg, nonce)
}

fn rfc6962_mth(leaves: &[[u8; 32]]) -> [u8; 32] {
    assert!(!leaves.is_empty());
    if leaves.len() == 1 {
        return leaves[0];
    }
    let k = leaves.len().next_power_of_two() >> 1;
    merkle_node_hash_blake3(&rfc6962_mth(&leaves[..k]), &rfc6962_mth(&leaves[k..]))
}

fn rfc6962_path(m: usize, leaves: &[[u8; 32]]) -> Vec<[u8; 32]> {
    let n = leaves.len();
    if n == 1 {
        return Vec::new();
    }
    let k = n.next_power_of_two() >> 1;
    if m < k {
        let mut p = rfc6962_path(m, &leaves[..k]);
        p.push(rfc6962_mth(&leaves[k..]));
        p
    } else {
        let mut p = rfc6962_path(m - k, &leaves[k..]);
        p.push(rfc6962_mth(&leaves[..k]));
        p
    }
}

#[test]
fn strict_rfc3161_accepts_valid_signed_der_and_rejects_forgeries() {
    let commitment = sample_commitment();
    let gen_secs = parse_der_generalized_time(b"20261207000000Z").expect("2026-12-07Z");
    assert_eq!(gen_secs, 1_796_601_600);
    // Reject non-canonical trailing zero fractional second.
    assert!(parse_der_generalized_time(b"20261207000000.50Z").is_err());
    assert_eq!(parse_der_generalized_time(b"20261207000000.5Z").unwrap(), gen_secs);

    let key = [0x42u8; 32];
    let anchor = hash(b"pinned-tsa-spki-v1");
    let verifier = KeyedBlake3TestVerifier { expected_anchor: anchor, key };

    let tst = build_tst_info(commitment.commitment_digest.as_bytes(), b"20261207000000Z");
    let parsed = parse_rfc3161_tst_info(&tst).expect("parse valid TSTInfo");
    assert_eq!(parsed.gen_time_unix_secs, gen_secs);
    let sig = keyed_hash(&key, &tst);
    let proof_bytes = wrap_signed_token(&tst, sig.as_bytes());
    let receipt = IndependentTimeReceipt {
        commitment_digest: commitment.commitment_digest,
        receipt_unix_secs: gen_secs,
        trust_anchor_digest: anchor,
        kind: TimeReceiptKind::Rfc3161Tsa {
            authority_id: "tsa.example.test".into(),
            token_digest: hash(&proof_bytes),
        },
        proof_bytes: proof_bytes.clone(),
    };
    let att = receipt.verify_strict(&commitment, &verifier).expect("valid signed TSTInfo");
    assert_eq!(att.verified_unix_secs, gen_secs);

    // 1. Spoofed earlier caller timestamp MUST refuse!
    let mut backdated = receipt.clone();
    backdated.receipt_unix_secs -= 60;
    assert!(matches!(backdated.verify_strict(&commitment, &verifier), Err(LedgerForecastError::InvalidReceipt(_))));

    // 2. Synthetic substring blob accepted by validate_for MUST be refused by verify_strict!
    let mut fake = b"RFC3161-TSTINFO-V1:".to_vec();
    fake.extend_from_slice(commitment.commitment_digest.as_bytes());
    let fake_rcpt = IndependentTimeReceipt {
        commitment_digest: commitment.commitment_digest,
        receipt_unix_secs: gen_secs,
        trust_anchor_digest: anchor,
        kind: TimeReceiptKind::Rfc3161Tsa { authority_id: "tsa.test".into(), token_digest: hash(&fake) },
        proof_bytes: fake,
    };
    assert!(fake_rcpt.validate_for(&commitment).is_ok());
    assert!(fake_rcpt.verify_strict(&commitment, &verifier).is_err());

    // 3. Bit-flipped signature MUST refuse!
    let mut bad_sig = sig.as_bytes().to_vec();
    bad_sig[0] ^= 0x01;
    let bad_tok = wrap_signed_token(&tst, &bad_sig);
    let bad_rcpt = IndependentTimeReceipt {
        commitment_digest: commitment.commitment_digest,
        receipt_unix_secs: gen_secs,
        trust_anchor_digest: anchor,
        kind: TimeReceiptKind::Rfc3161Tsa { authority_id: "tsa.test".into(), token_digest: hash(&bad_tok) },
        proof_bytes: bad_tok,
    };
    assert!(bad_rcpt.verify_strict(&commitment, &verifier).is_err());

    // 4. Unsigned raw TSTInfo MUST refuse!
    let unsigned_rcpt = IndependentTimeReceipt {
        commitment_digest: commitment.commitment_digest,
        receipt_unix_secs: gen_secs,
        trust_anchor_digest: anchor,
        kind: TimeReceiptKind::Rfc3161Tsa { authority_id: "tsa.test".into(), token_digest: hash(&tst) },
        proof_bytes: tst.clone(),
    };
    assert!(unsigned_rcpt.verify_strict(&commitment, &verifier).is_err());

    // 5. Trailing garbage and non-minimal DER length MUST refuse!
    let mut trailing = tst;
    trailing.push(0x00);
    assert!(parse_rfc3161_tst_info(&trailing).is_err());
    assert!(parse_rfc3161_tst_info(&[0x30, 0x81, 0x05, 0x02, 0x01, 0x01, 0x00, 0x00]).is_err());
}

#[test]
fn strict_rfc6962_merkle_proofs_across_tree_sizes_1_to_17_and_forgeries() {
    for n in 1usize..=17 {
        let leaves: Vec<[u8; 32]> = (0..n)
            .map(|i| merkle_leaf_hash_blake3(&format!("entry-{n}-{i}").into_bytes()))
            .collect();
        let root = rfc6962_mth(&leaves);
        for m in 0..n {
            let path = rfc6962_path(m, &leaves);
            verify_merkle_inclusion_proof(
                m as u64, n as u64, leaves[m], &path, &root, merkle_node_hash_blake3,
            )
            .unwrap_or_else(|e| panic!("n={n} m={m} failed: {e:?}"));
            if !path.is_empty() {
                let mut flipped = path.clone();
                flipped[0][0] ^= 0x80;
                assert!(verify_merkle_inclusion_proof(
                    m as u64, n as u64, leaves[m], &flipped, &root, merkle_node_hash_blake3,
                ).is_err());
                assert!(verify_merkle_inclusion_proof(
                    m as u64, n as u64, leaves[m], &path[..path.len() - 1], &root, merkle_node_hash_blake3,
                ).is_err());
            }
        }
    }

    // End-to-end signed transparency-log receipt verification.
    let commitment = sample_commitment();
    let ts = 1_796_601_600i64;
    let mut target_leaf_bytes = Vec::with_capacity(40);
    target_leaf_bytes.extend_from_slice(commitment.commitment_digest.as_bytes());
    target_leaf_bytes.extend_from_slice(&ts.to_le_bytes());
    let mut leaves: Vec<[u8; 32]> = (0..9)
        .map(|i| merkle_leaf_hash_blake3(&format!("other-{i}").into_bytes()))
        .collect();
    leaves[5] = merkle_leaf_hash_blake3(&target_leaf_bytes);
    let root = rfc6962_mth(&leaves);
    let path = rfc6962_path(5, &leaves);
    let key = [0x99u8; 32];
    let anchor = hash(b"pinned-tlog-key-v1");
    let verifier = KeyedBlake3TestVerifier { expected_anchor: anchor, key };
    let sth = fpline_forecast::receipt_verify::encode_sth_signed_bytes(
        "tlog.example.test",
        9,
        ts,
        &root,
    );
    let sig = keyed_hash(&key, &sth);
    let frame = encode_merkle_proof_frame(&ParsedMerkleProof {
        leaf_index: 5,
        tree_size: 9,
        expected_root: root,
        audit_path: path,
        signature: sig.as_bytes().to_vec(),
    });
    let rcpt = IndependentTimeReceipt {
        commitment_digest: commitment.commitment_digest,
        receipt_unix_secs: ts,
        trust_anchor_digest: anchor,
        kind: TimeReceiptKind::TransparencyLog {
            log_id: "tlog.example.test".into(),
            checkpoint_index: 5,
            inclusion_proof_digest: hash(&frame),
        },
        proof_bytes: frame,
    };
    let att = rcpt.verify_strict(&commitment, &verifier).expect("valid signed Merkle receipt");
    assert_eq!(att.verified_unix_secs, ts);
    // Cross-log replay under identical key MUST fail domain-separated STH signature check!
    let mut cross_log = rcpt.clone();
    cross_log.kind = TimeReceiptKind::TransparencyLog {
        log_id: "other-log.example.test".into(),
        checkpoint_index: 5,
        inclusion_proof_digest: hash(&rcpt.proof_bytes),
    };
    assert!(cross_log.verify_strict(&commitment, &verifier).is_err());
    // Oversized audit path (> 64 nodes for u64 tree) MUST be rejected during frame decode.
    let huge_frame = encode_merkle_proof_frame(&ParsedMerkleProof {
        leaf_index: 0,
        tree_size: 1,
        expected_root: root,
        audit_path: vec![[0u8; 32]; 65],
        signature: vec![1u8; 32],
    });
    assert!(fpline_forecast::receipt_verify::decode_merkle_proof_frame(&huge_frame).is_err());
    let mut wrong_idx = rcpt;
    wrong_idx.receipt_unix_secs -= 1;
    assert!(wrong_idx.verify_strict(&commitment, &verifier).is_err());
}

#[test]
fn rejects_malformed_tst_info_serial_alg_params_and_optional_tail_garbage() {
    let commitment = sample_commitment();
    let base = build_tst_info(commitment.commitment_digest.as_bytes(), b"20261207000000Z");
    assert!(parse_rfc3161_tst_info(&base).is_ok());
    // Append invalid truncated DER byte 0x30 0x80 (indefinite length) inside the outer TSTInfo SEQUENCE.
    let hdr_len = if base[1] < 0x80 { 2 } else { 2 + usize::from(base[1] & 0x7f) };
    let mut inner = base[hdr_len..].to_vec();
    inner.extend_from_slice(&[0x30, 0x80]);
    let mut wrapped = vec![0x30];
    if inner.len() < 0x80 {
        wrapped.push(inner.len() as u8);
    } else if inner.len() <= 0xff {
        wrapped.push(0x81);
        wrapped.push(inner.len() as u8);
    } else {
        wrapped.push(0x82);
        wrapped.extend_from_slice(&(inner.len() as u16).to_be_bytes());
    }
    wrapped.extend_from_slice(&inner);
    assert!(parse_rfc3161_tst_info(&wrapped).is_err());

    // Helper to rebuild TSTInfo with custom policy OID, alg params, or optional tail.
    let build_custom = |policy_oid: &[u8], alg_params: &[u8], gt: &[u8], tail: &[u8]| {
        let mut alg_body = der_tlv(0x06, &[0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x02, 0x01]);
        alg_body.extend_from_slice(alg_params);
        let mut mi = der_tlv(0x30, &alg_body);
        mi.extend_from_slice(&der_tlv(0x04, commitment.commitment_digest.as_bytes()));
        let mut seq = der_tlv(0x02, &[1]);
        seq.extend_from_slice(&der_tlv(0x06, policy_oid));
        seq.extend_from_slice(&der_tlv(0x30, &mi));
        seq.extend_from_slice(&der_tlv(0x02, &[0x01, 0x2a]));
        seq.extend_from_slice(&der_tlv(0x18, gt));
        seq.extend_from_slice(tail);
        der_tlv(0x30, &seq)
    };
    // Canonical DER NULL in alg_params passes; non-NULL / non-empty NULL fails.
    assert!(parse_rfc3161_tst_info(&build_custom(&[0x2a, 0x03], &[0x05, 0x00], b"20261207000000Z", &[])).is_ok());
    assert!(parse_rfc3161_tst_info(&build_custom(&[0x2a, 0x03], &[0x05, 0x01, 0xff], b"20261207000000Z", &[])).is_err());
    // Truncated / non-minimal OID subidentifiers rejected.
    assert!(parse_rfc3161_tst_info(&build_custom(&[0x2a, 0x86], &[], b"20261207000000Z", &[])).is_err());
    assert!(parse_rfc3161_tst_info(&build_custom(&[0x2a, 0x80, 0x01], &[], b"20261207000000Z", &[])).is_err());
    // Non-canonical ordering=FALSE (0x00), BER EOC, and out-of-order optional fields rejected.
    assert!(parse_rfc3161_tst_info(&build_custom(&[0x2a, 0x03], &[], b"20261207000000Z", &[0x01, 0x01, 0x00])).is_err());
    assert!(parse_rfc3161_tst_info(&build_custom(&[0x2a, 0x03], &[], b"20261207000000Z", &[0x00, 0x00])).is_err());
    let mut bad_order = der_tlv(0x02, &[0x07]); // nonce before ordering
    bad_order.extend_from_slice(&[0x01, 0x01, 0xff]);
    assert!(parse_rfc3161_tst_info(&build_custom(&[0x2a, 0x03], &[], b"20261207000000Z", &bad_order)).is_err());
    // Indefinite length nested inside constructed tsa [0] rejected.
    assert!(parse_rfc3161_tst_info(&build_custom(&[0x2a, 0x03], &[], b"20261207000000Z", &[0xA0, 0x02, 0x30, 0x80])).is_err());

    // Valid Accuracy (seconds=5, millis=200 -> ceil 6s) + fractional .5Z -> exact ceil(.5 + 5.2 = 5.7) = +6s (no double rounding)!
    let mut acc_body = der_tlv(0x02, &[5]);
    acc_body.extend_from_slice(&der_tlv(0x80, &[0x00, 0xc8])); // 200ms
    let acc = der_tlv(0x30, &acc_body);
    let parsed_acc = parse_rfc3161_tst_info(&build_custom(&[0x2a, 0x03], &[], b"20261231235958.5Z", &acc))
        .expect("valid accuracy + fraction");
    assert_eq!(parsed_acc.gen_time_unix_secs, 1_798_761_598);
    assert!(parsed_acc.gen_time_has_fraction);
    assert_eq!(parsed_acc.accuracy_ceil_secs, 6);
    assert_eq!(parsed_acc.earliest_defensible_unix_secs, 1_798_761_593);
    assert_eq!(parsed_acc.latest_defensible_unix_secs, 1_798_761_604);

    // Exact sub-second carry: .2Z + 300ms = .5s -> ceil +1s (< 2027-01-01Z); .5000001Z + 500ms = 1.0000001s -> ceil +2s!
    let acc_300ms = der_tlv(0x30, &der_tlv(0x80, &[0x01, 0x2c]));
    let p_300 = parse_rfc3161_tst_info(&build_custom(&[0x2a, 0x03], &[], b"20261231235958.2Z", &acc_300ms)).unwrap();
    assert_eq!(p_300.latest_defensible_unix_secs, 1_798_761_599);
    assert_eq!(p_300.earliest_defensible_unix_secs, 1_798_761_597);
    let acc_500ms = der_tlv(0x30, &der_tlv(0x80, &[0x01, 0xf4]));
    let p_carry = parse_rfc3161_tst_info(&build_custom(&[0x2a, 0x03], &[], b"20261231235958.5000001Z", &acc_500ms)).unwrap();
    assert_eq!(p_carry.latest_defensible_unix_secs, 1_798_761_600);

    // tsa [0] empty / multi-TLV, empty extensions [1], constructed OCTET STRING (0x24), non-minimal INT inside tsa rejected!
    assert!(parse_rfc3161_tst_info(&build_custom(&[0x2a, 0x03], &[], b"20261207000000Z", &[0xA0, 0x00])).is_err());
    assert!(parse_rfc3161_tst_info(&build_custom(&[0x2a, 0x03], &[], b"20261207000000Z", &[0xA0, 0x04, 0x05, 0x00, 0x05, 0x00])).is_err());
    assert!(parse_rfc3161_tst_info(&build_custom(&[0x2a, 0x03], &[], b"20261207000000Z", &[0xA1, 0x00])).is_err());
    assert!(parse_rfc3161_tst_info(&build_custom(&[0x2a, 0x03], &[], b"20261207000000Z", &[0xA0, 0x02, 0x24, 0x00])).is_err());
    assert!(parse_rfc3161_tst_info(&build_custom(&[0x2a, 0x03], &[], b"20261207000000Z", &[0xA0, 0x04, 0x02, 0x02, 0x00, 0x01])).is_err());

    // ASCII '0'-prefixed legacy hex imprint is NOT misclassified as DER!
    let mut ascii_hex = b"0".to_vec();
    ascii_hex.extend_from_slice(commitment.commitment_digest.to_hex().as_bytes());
    assert!(!fpline_forecast::looks_like_der_rfc3161_token(&ascii_hex));
    assert!(fpline_forecast::looks_like_der_rfc3161_token(&base));

    // Appending a trailing byte OR mutating to BER indefinite (0x80), >4B long-form (0x85), 0xff, or TimeStampResp
    // MUST STILL be classified as DER and fail validate_for (zero legacy substring downgrade)!
    let mut trailing_der = base.clone();
    trailing_der.push(0x00);
    assert!(fpline_forecast::looks_like_der_rfc3161_token(&trailing_der));
    let mut ber_indef = vec![0x30, 0x80];
    ber_indef.extend_from_slice(&base[2..]);
    ber_indef.extend_from_slice(&[0x00, 0x00]);
    assert!(fpline_forecast::looks_like_der_rfc3161_token(&ber_indef));
    let mut long5 = vec![0x30, 0x85, 0x00, 0x00, 0x00, 0x00, base[1]];
    long5.extend_from_slice(&base[2..]);
    assert!(fpline_forecast::looks_like_der_rfc3161_token(&long5));
    let mut reserved_ff = vec![0x30, 0xff];
    reserved_ff.extend_from_slice(&base[2..]);
    assert!(fpline_forecast::looks_like_der_rfc3161_token(&reserved_ff));
    let mut ts_resp = vec![0x30, 0x81, 0x80, 0x30, 0x03, 0x02, 0x01, 0x00];
    ts_resp.extend_from_slice(&base);
    assert!(fpline_forecast::looks_like_der_rfc3161_token(&ts_resp));
    assert!(!fpline_forecast::looks_like_der_rfc3161_token(b"000000abcdef123456"));
    assert!(!fpline_forecast::looks_like_der_rfc3161_token(b"0\n0abcdef1234567890"));
    assert!(!fpline_forecast::looks_like_der_rfc3161_token(b"0\t0abcdef1234567890"));
    // Wave-7 M-1: multiline ASCII text starting with '0' must NOT misclassify as DER.
    for ascii_edge in [
        &b"01\nabcdef1234567890"[..],
        &b"0\r\nabcdef1234567890"[..],
        &b"0000\nabcdef1234567890"[..],
    ] {
        assert!(!fpline_forecast::looks_like_der_rfc3161_token(ascii_edge), "false-positive DER on {ascii_edge:?}");
    }
    // Wave-6/7 B-#1 & H-1: truncated/empty DER, context/constructed OCTET STRING, ENUMERATED with DER length,
    // and deeply nested SEQUENCE/SET headers must all sniff as DER.
    for der_edge in [
        &[0x30u8, 0x00][..],
        &[0x30, 0x00, 0x41, 0x42][..],
        &[0x30, 0x81][..],
        &[0x30, 0x82, 0x00][..],
        &[0x30, 0x04, 0x06, 0x02, 0x2a, 0x03][..],
        &[0x30, 0x03, 0x04, 0x01, 0xaa][..],
        &[0x30, 0x02, 0x30, 0x00][..],
        &[0x30, 0x04, 0x30, 0x80, 0x00, 0x00][..],
        &[0x30, 0x04, 0x31, 0x02, 0x05, 0x00][..],
        &[0x30, 0x03, 0xa0, 0x01, 0x00][..],
        &[0x30, 0x22, 0x80, 0x20, 0xaa][..],
        &[0x30, 0x24, 0x24, 0x22, 0x04, 0x20, 0xaa][..],
        &[0x30, 0x29, 0x30, 0x27, 0x30, 0x25, 0x02, 0x01, 0x01][..],
        &[0x30, 0x22, 0x0a, 0x01, 0x00][..],
    ] {
        assert!(fpline_forecast::looks_like_der_rfc3161_token(der_edge), "missed DER edge {der_edge:02x?}");
    }
    // Wave-8 D-MED #3: printable lengths (0x22/0x20, 0x25/0x23, 0x24/0x22) on ENUMERATED, BIT STRING (0x23),
    // and APPLICATION primitive (0x40) / constructed (0x60) must all sniff as DER.
    let mut enum_printable = vec![0x30u8, 0x22, 0x0a, 0x20];
    enum_printable.extend_from_slice(&[0xaa; 32]);
    let mut bitstr_c = vec![0x30u8, 0x25, 0x23, 0x23, 0x03, 0x21, 0x00];
    bitstr_c.extend_from_slice(&[0xaa; 32]);
    let mut app_prim = vec![0x30u8, 0x22, 0x40, 0x20];
    app_prim.extend_from_slice(&[0xaa; 32]);
    let mut app_cons = vec![0x30u8, 0x24, 0x60, 0x22, 0x04, 0x20];
    app_cons.extend_from_slice(&[0x41; 32]);
    for tok in [&enum_printable, &bitstr_c, &app_prim, &app_cons] {
        assert!(fpline_forecast::looks_like_der_rfc3161_token(tok), "missed printable-length DER {:02x?}", &tok[..6]);
    }
    // Wave-9 SD-MED #3: constructed Numeric/Teletex/VideotexString (0x32/0x34/0x35), truncated ENUMERATED,
    // malformed trailing sibling under APPLICATION tag, and high-tag-number APPLICATION 0x5f.
    let mut numstr_c = vec![0x30u8, 0x24, 0x32, 0x22, 0x12, 0x20];
    numstr_c.extend_from_slice(&[0xaa; 32]);
    let mut trunc_enum = vec![0x30u8, 0x26, 0x0a, 0x20];
    trunc_enum.extend_from_slice(&[0xaa; 32]);
    let mut bad_sib = vec![0x30u8, 0x25, 0x40, 0x20];
    bad_sib.extend_from_slice(&[0xaa; 32]);
    bad_sib.extend_from_slice(&[0xff, 0xff, 0xff]);
    let mut hi_app = vec![0x30u8, 0x23, 0x5f, 0x21, 0x20];
    hi_app.extend_from_slice(&[0xaa; 32]);
    for tok in [&numstr_c, &trunc_enum, &bad_sib, &hi_app] {
        assert!(fpline_forecast::looks_like_der_rfc3161_token(tok), "missed Wave-9 DER edge {:02x?}", &tok[..5]);
    }
    // Wave-10 SD-MED #3: high-tag universal 0x3f, BER constructed ObjectDescriptor 0x27,
    // malformed constructed INTEGER 0x22, and nested printable-first inner binary payload.
    let mut hi_univ = vec![0x30u8, 0x27, 0x3f, 0x21, 0x22, 0x04, 0x20];
    hi_univ.extend_from_slice(&[0xaa; 32]);
    let mut obj_desc = vec![0x30u8, 0x24, 0x27, 0x22, 0x04, 0x20];
    obj_desc.extend_from_slice(&[0xaa; 32]);
    let mut cons_int = vec![0x30u8, 0x24, 0x22, 0x22, 0x02, 0x20];
    cons_int.extend_from_slice(&[0xaa; 32]);
    let mut inner_bin = vec![0x30u8, 0x22, 0x30, 0x20, 0x20];
    inner_bin.extend_from_slice(&[0xaa; 31]);
    for tok in [&hi_univ, &obj_desc, &cons_int, &inner_bin] {
        assert!(fpline_forecast::looks_like_der_rfc3161_token(tok), "missed Wave-10 DER edge {:02x?}", &tok[..5]);
    }
    // Wave-8 D-LOW #7: >64-deep nested SEQUENCE headers must still sniff as DER.
    let mut deep65 = Vec::with_capacity(65 * 2 + 4);
    for _ in 0..65 {
        deep65.extend_from_slice(&[0x30, 0x7e]);
    }
    deep65.extend_from_slice(&[0x04, 0x02, 0xde, 0xad]);
    assert!(fpline_forecast::looks_like_der_rfc3161_token(&deep65), "missed 65-deep DER nesting");
    // Pure printable ASCII starting with '0' (incl. '?', '\'', '"', spaces, APPLICATION letters) must NOT false-positive.
    assert!(!fpline_forecast::looks_like_der_rfc3161_token(b"0\"@ ABCDEFGHIJKLMNOPQRSTUVWXYZ012345"));
    assert!(!fpline_forecast::looks_like_der_rfc3161_token(b"0?' !#%&()*+,-./:;<=>?~ \t\r\n0123456789abcdef"));
    for mutated in [trailing_der, ber_indef, long5, reserved_ff, ts_resp] {
        let rcpt = IndependentTimeReceipt {
            commitment_digest: commitment.commitment_digest,
            receipt_unix_secs: 1_796_601_500,
            trust_anchor_digest: hash(b"tsa-anchor"),
            kind: TimeReceiptKind::Rfc3161Tsa {
                authority_id: "tsa.test".into(),
                token_digest: hash(&mutated),
            },
            proof_bytes: mutated,
        };
        assert_eq!(rcpt.validate_for(&commitment).unwrap_err().refusal_code(), 608);
    }

    // Non-strict validate_for_latest_ts exposes latest_defensible_unix_secs incl. accuracy.
    let acc_der = build_custom(&[0x2a, 0x03], &[], b"20261231235958.5Z", &acc);
    let acc_rcpt = IndependentTimeReceipt {
        commitment_digest: commitment.commitment_digest,
        receipt_unix_secs: 1_798_761_598,
        trust_anchor_digest: hash(b"tsa-anchor"),
        kind: TimeReceiptKind::Rfc3161Tsa {
            authority_id: "tsa.test".into(),
            token_digest: hash(&acc_der),
        },
        proof_bytes: acc_der,
    };
    assert_eq!(acc_rcpt.validate_for_latest_ts(&commitment).unwrap(), 1_798_761_604);

    // validate_for rejects backdated DER Rfc3161Tsa even without verify_strict!
    let backdated_der = IndependentTimeReceipt {
        commitment_digest: commitment.commitment_digest,
        receipt_unix_secs: 1_796_601_500, // 100s earlier than base's 2026-12-07Z!
        trust_anchor_digest: hash(b"tsa-anchor"),
        kind: TimeReceiptKind::Rfc3161Tsa {
            authority_id: "tsa.test".into(),
            token_digest: hash(&base),
        },
        proof_bytes: base,
    };
    assert!(backdated_der.validate_for(&commitment).is_err());

    // Wave-12 SD-8: bare 32-byte raw legacy digest starting with 0x30 (even when sniffing as DER)
    // must NOT false-positive as malformed RFC 3161 DER (608).
    let mut raw30 = [0xaa_u8; 32];
    raw30[0] = 0x30;
    raw30[1] = 0x1e;
    assert!(
        fpline_forecast::looks_like_der_rfc3161_token(&raw30),
        "test fixture must exercise the DER sniffer overlap"
    );
    let d30 = fpline_core::hash::Digest::from_bytes(raw30);
    let mut c30 = sample_commitment();
    c30.commitment_digest = d30;
    c30.registration_id = format!("fc_{}", &d30.to_hex()[..16]);
    let legacy_rcpt = IndependentTimeReceipt {
        commitment_digest: d30,
        receipt_unix_secs: 1_796_601_500,
        trust_anchor_digest: hash(b"tsa-anchor"),
        kind: TimeReceiptKind::Rfc3161Tsa {
            authority_id: "tsa.test".into(),
            token_digest: hash(&raw30),
        },
        proof_bytes: raw30.to_vec(),
    };
    assert_eq!(legacy_rcpt.validate_for_latest_ts(&c30).unwrap(), 1_796_601_500);
    // Wave-13 W12-SD-14: raw_digest || suffix legacy wrapper with digest[0]==0x30 also accepted in non-strict mode.
    let mut raw30_suf = raw30.to_vec();
    raw30_suf.extend_from_slice(b":tsa-legacy-v0");
    let suf_rcpt = IndependentTimeReceipt {
        commitment_digest: d30,
        receipt_unix_secs: 1_796_601_500,
        trust_anchor_digest: hash(b"tsa-anchor"),
        kind: TimeReceiptKind::Rfc3161Tsa {
            authority_id: "tsa.test".into(),
            token_digest: hash(&raw30_suf),
        },
        proof_bytes: raw30_suf,
    };
    assert_eq!(suf_rcpt.validate_for_latest_ts(&c30).unwrap(), 1_796_601_500);
}
