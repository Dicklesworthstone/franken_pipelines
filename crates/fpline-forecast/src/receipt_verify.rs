//! Strict offline ASN.1/DER RFC 3161 `TSTInfo` parser and RFC 6962 Merkle inclusion-proof
//! verifier (`BD-038`, `D-26`, `GATE-CORE-12`).
//!
//! Pure Rust (`#![forbid(unsafe_code)]`, zero external crates beyond `fpline-core` per L-1).
//! Unlike structural `IndependentTimeReceipt::validate_for`, `verify_strict` rejects synthetic
//! substring wrappers (`b"RFC3161-TSTINFO-V1:..."`), refuses spoofed `receipt_unix_secs` values
//! that disagree with `TSTInfo.genTime`, verifies RFC 6962 §2.1 domain-separated Merkle audit
//! paths (`0x00` leaf / `0x01` interior), and requires an explicit cryptographic
//! [`ReceiptSignatureVerifier`] callback bound to `trust_anchor_digest`.

use fpline_core::Digest;
use fpline_core::hash::{Hasher, hash};

use crate::ledger::{
    BlindedCommitment, IndependentTimeReceipt, LedgerForecastError, TimeReceiptKind,
};

const TAG_INTEGER: u8 = 0x02;
const TAG_OCTET_STRING: u8 = 0x04;
const TAG_OID: u8 = 0x06;
const TAG_GENERALIZED_TIME: u8 = 0x18;
const TAG_SEQUENCE: u8 = 0x30;
const MERKLE_PROOF_MAGIC: &[u8; 8] = b"FPLMKL01";
const STH_DOMAIN_TAG: &[u8; 9] = b"FPLSTH01\0";
/// Maximum RFC 6962 audit-path length for any `u64`-indexed Merkle tree.
pub const MAX_MERKLE_AUDIT_PATH_LEN: usize = 64;

/// Build the canonical domain-separated bytes signed for a transparency-log Signed Tree Head.
#[must_use]
pub fn encode_sth_signed_bytes(
    log_id: &str,
    tree_size: u64,
    receipt_unix_secs: i64,
    expected_root: &[u8; 32],
) -> Vec<u8> {
    let id_bytes = log_id.as_bytes();
    let mut out = Vec::with_capacity(STH_DOMAIN_TAG.len() + 4 + id_bytes.len() + 8 + 8 + 32);
    out.extend_from_slice(STH_DOMAIN_TAG);
    let id_len = u32::try_from(id_bytes.len()).unwrap_or(u32::MAX);
    out.extend_from_slice(&id_len.to_le_bytes());
    out.extend_from_slice(&id_bytes[..id_len as usize]);
    out.extend_from_slice(&tree_size.to_le_bytes());
    out.extend_from_slice(&receipt_unix_secs.to_le_bytes());
    out.extend_from_slice(expected_root);
    out
}

/// Decoded RFC 3161 `TSTInfo` (RFC 3161 §2.4.2) parsed strictly under DER rules.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ParsedTstInfo {
    pub version: u64,
    pub policy_oid_der: Vec<u8>,
    pub hash_algorithm_oid_der: Vec<u8>,
    pub hashed_message: Vec<u8>,
    pub serial_number_der: Vec<u8>,
    pub gen_time_unix_secs: i64,
}

/// Decoded RFC 6962 transparency-log Merkle inclusion proof (`FPLMKL01` canonical binary frame).
///
/// Layout: `b"FPLMKL01"` (8B) || `leaf_index: u64 LE` || `tree_size: u64 LE` ||
/// `expected_root: [u8; 32]` || `path_len: u16 LE` || `path_len * [u8; 32]` ||
/// `sig_len: u16 LE` || `signature: [u8; sig_len]`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ParsedMerkleProof {
    pub leaf_index: u64,
    pub tree_size: u64,
    pub expected_root: [u8; 32],
    pub audit_path: Vec<[u8; 32]>,
    pub signature: Vec<u8>,
}

/// Attestation returned only after strict structural + cryptographic receipt verification.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct VerifiedReceiptAttestation {
    pub verified_unix_secs: i64,
    pub commitment_digest: Digest,
    pub trust_anchor_digest: Digest,
    pub proof_digest: Digest,
    pub authority_or_log_id: String,
}

/// Caller-supplied cryptographic signature verifier bound to a pinned trust anchor
/// (CMS `SignedData` X.509/RSA/ECDSA for RFC 3161; Ed25519/ECDSA STH signature for logs).
///
/// Layer-K `fpline-forecast` carries zero external crypto crate dependencies (rule L-1);
/// implementations in Layer H/T verify signatures over `signed_bytes` against the pinned
/// key/certificate matching `trust_anchor_digest`.
pub trait ReceiptSignatureVerifier {
    fn verify_signature(
        &self,
        authority_or_log_id: &str,
        trust_anchor_digest: Digest,
        signed_bytes: &[u8],
        signature: &[u8],
    ) -> Result<(), &'static str>;
}

/// Read one strict DER tag-length-value item (rejecting indefinite & non-minimal lengths).
fn read_der_tlv(input: &[u8]) -> Result<(u8, &[u8], &[u8]), LedgerForecastError> {
    let (&tag, rest) = input
        .split_first()
        .ok_or(LedgerForecastError::InvalidReceipt("DER input truncated before tag"))?;
    // High-tag-number form (bits 0..5 all 1) is unnecessary for RFC 3161 TSTInfo.
    if tag & 0x1f == 0x1f {
        return Err(LedgerForecastError::InvalidReceipt("unsupported DER high-tag-number"));
    }
    let (&len_byte, rest) = rest
        .split_first()
        .ok_or(LedgerForecastError::InvalidReceipt("DER input truncated before length"))?;
    let (len, rest) = if len_byte < 0x80 {
        (usize::from(len_byte), rest)
    } else if len_byte == 0x80 {
        return Err(LedgerForecastError::InvalidReceipt("DER forbids indefinite length"));
    } else {
        let count = usize::from(len_byte & 0x7f);
        if count == 0 || count > 4 || rest.len() < count {
            return Err(LedgerForecastError::InvalidReceipt("invalid or truncated DER long length"));
        }
        if rest[0] == 0 {
            return Err(LedgerForecastError::InvalidReceipt("non-minimal DER length encoding"));
        }
        let mut n = 0usize;
        for &b in &rest[..count] {
            n = (n << 8) | usize::from(b);
        }
        if n < 0x80 {
            return Err(LedgerForecastError::InvalidReceipt("non-canonical DER long length (<128)"));
        }
        (n, &rest[count..])
    };
    if rest.len() < len {
        return Err(LedgerForecastError::InvalidReceipt("DER value length exceeds input"));
    }
    Ok((tag, &rest[..len], &rest[len..]))
}

fn read_der_expected(input: &[u8], expected_tag: u8) -> Result<(&[u8], &[u8]), LedgerForecastError> {
    let (tag, body, rest) = read_der_tlv(input)?;
    if tag != expected_tag {
        return Err(LedgerForecastError::InvalidReceipt("unexpected DER tag in RFC 3161 TSTInfo"));
    }
    Ok((body, rest))
}

fn parse_der_nonneg_u64(body: &[u8]) -> Result<u64, LedgerForecastError> {
    if body.is_empty() || (body[0] & 0x80) != 0 {
        return Err(LedgerForecastError::InvalidReceipt("invalid or negative DER integer"));
    }
    if body.len() > 1 && body[0] == 0x00 && (body[1] & 0x80) == 0 {
        return Err(LedgerForecastError::InvalidReceipt("non-minimal DER integer leading zero"));
    }
    let trimmed = if body.len() > 1 && body[0] == 0x00 { &body[1..] } else { body };
    if trimmed.len() > 8 {
        return Err(LedgerForecastError::InvalidReceipt("DER integer overflows u64"));
    }
    let mut val = 0u64;
    for &b in trimmed {
        val = (val << 8) | u64::from(b);
    }
    Ok(val)
}

fn parse_ascii_digits(bytes: &[u8]) -> Option<i64> {
    let mut v = 0i64;
    for &b in bytes {
        if !b.is_ascii_digit() {
            return None;
        }
        v = v.checked_mul(10)?.checked_add(i64::from(b - b'0'))?;
    }
    Some(v)
}

/// Exact civil-date-to-days-since-Unix-epoch (Howard Hinnant algorithm).
fn days_from_civil(year: i64, month: i64, day: i64) -> Option<i64> {
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    let leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
    let max_day = match month {
        2 if leap => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    };
    if day > max_day {
        return None;
    }
    let y = year - i64::from(month <= 2);
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let m = month + if month > 2 { -3 } else { 9 };
    let doy = (153 * m + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some(era * 146_097 + doe - 719_468)
}

/// Strictly parse DER UTC `GeneralizedTime` (`YYYYMMDDHHMMSS[.frac]Z`, RFC 3161 §2.4.2 / X.690 §11.7).
pub fn parse_der_generalized_time(bytes: &[u8]) -> Result<i64, LedgerForecastError> {
    if bytes.len() < 15 || *bytes.last().unwrap_or(&0) != b'Z' {
        return Err(LedgerForecastError::InvalidReceipt("GeneralizedTime must be UTC ending in 'Z'"));
    }
    let core = &bytes[..14];
    let frac = &bytes[14..bytes.len() - 1];
    if !frac.is_empty() {
        if frac[0] != b'.' || frac.len() < 2 || !frac[1..].iter().all(u8::is_ascii_digit) {
            return Err(LedgerForecastError::InvalidReceipt("malformed GeneralizedTime fractional seconds"));
        }
        if *frac.last().unwrap_or(&0) == b'0' {
            return Err(LedgerForecastError::InvalidReceipt("DER forbids trailing zero in GeneralizedTime fraction"));
        }
    }
    let year = parse_ascii_digits(&core[0..4])
        .ok_or(LedgerForecastError::InvalidReceipt("invalid GeneralizedTime year"))?;
    let month = parse_ascii_digits(&core[4..6])
        .ok_or(LedgerForecastError::InvalidReceipt("invalid GeneralizedTime month"))?;
    let day = parse_ascii_digits(&core[6..8])
        .ok_or(LedgerForecastError::InvalidReceipt("invalid GeneralizedTime day"))?;
    let hour = parse_ascii_digits(&core[8..10])
        .ok_or(LedgerForecastError::InvalidReceipt("invalid GeneralizedTime hour"))?;
    let min = parse_ascii_digits(&core[10..12])
        .ok_or(LedgerForecastError::InvalidReceipt("invalid GeneralizedTime minute"))?;
    let sec = parse_ascii_digits(&core[12..14])
        .ok_or(LedgerForecastError::InvalidReceipt("invalid GeneralizedTime second"))?;
    if !(0..=23).contains(&hour) || !(0..=59).contains(&min) || !(0..=59).contains(&sec) {
        return Err(LedgerForecastError::InvalidReceipt("GeneralizedTime HMS out of range"));
    }
    let days = days_from_civil(year, month, day)
        .ok_or(LedgerForecastError::InvalidReceipt("invalid GeneralizedTime calendar date"))?;
    days.checked_mul(86_400)
        .and_then(|s| s.checked_add(hour * 3_600 + min * 60 + sec))
        .ok_or(LedgerForecastError::InvalidReceipt("GeneralizedTime timestamp overflow"))
}

/// Strictly parse an RFC 3161 DER-encoded `TSTInfo` sequence (rejecting trailing bytes).
pub fn parse_rfc3161_tst_info(der: &[u8]) -> Result<ParsedTstInfo, LedgerForecastError> {
    let (seq_body, trailing) = read_der_expected(der, TAG_SEQUENCE)?;
    if !trailing.is_empty() {
        return Err(LedgerForecastError::InvalidReceipt("trailing bytes after DER TSTInfo"));
    }
    let (ver_body, rest) = read_der_expected(seq_body, TAG_INTEGER)?;
    let version = parse_der_nonneg_u64(ver_body)?;
    if version != 1 {
        return Err(LedgerForecastError::InvalidReceipt("RFC 3161 TSTInfo version must be 1"));
    }
    let (policy_oid, rest) = read_der_expected(rest, TAG_OID)?;
    if policy_oid.is_empty() {
        return Err(LedgerForecastError::InvalidReceipt("empty TSTInfo policy OID"));
    }
    let (mi_body, rest) = read_der_expected(rest, TAG_SEQUENCE)?;
    let (alg_body, mi_rest) = read_der_expected(mi_body, TAG_SEQUENCE)?;
    let (alg_oid, alg_params) = read_der_expected(alg_body, TAG_OID)?;
    if alg_oid.is_empty() {
        return Err(LedgerForecastError::InvalidReceipt("empty MessageImprint algorithm OID"));
    }
    if !alg_params.is_empty() {
        let (_, _, alg_tail) = read_der_tlv(alg_params)?;
        if !alg_tail.is_empty() {
            return Err(LedgerForecastError::InvalidReceipt(
                "trailing bytes after AlgorithmIdentifier parameters",
            ));
        }
    }
    let (hashed_message, mi_tail) = read_der_expected(mi_rest, TAG_OCTET_STRING)?;
    if !mi_tail.is_empty() || hashed_message.is_empty() {
        return Err(LedgerForecastError::InvalidReceipt("invalid MessageImprint octet string"));
    }
    let (serial_body, rest) = read_der_expected(rest, TAG_INTEGER)?;
    if serial_body.is_empty() || (serial_body[0] & 0x80) != 0 {
        return Err(LedgerForecastError::InvalidReceipt("invalid or negative TSTInfo serialNumber"));
    }
    if serial_body.len() > 1 && serial_body[0] == 0x00 && (serial_body[1] & 0x80) == 0 {
        return Err(LedgerForecastError::InvalidReceipt(
            "non-minimal DER integer encoding in TSTInfo serialNumber",
        ));
    }
    let (gt_body, mut optional_tail) = read_der_expected(rest, TAG_GENERALIZED_TIME)?;
    let gen_time_unix_secs = parse_der_generalized_time(gt_body)?;
    while !optional_tail.is_empty() {
        let (_, _, next) = read_der_tlv(optional_tail)?;
        optional_tail = next;
    }
    Ok(ParsedTstInfo {
        version,
        policy_oid_der: policy_oid.to_vec(),
        hash_algorithm_oid_der: alg_oid.to_vec(),
        hashed_message: hashed_message.to_vec(),
        serial_number_der: serial_body.to_vec(),
        gen_time_unix_secs,
    })
}

/// Unwrap either raw DER `TSTInfo` (returning empty signature) or a signed envelope
/// `SEQUENCE { tstInfo OCTET STRING, signature OCTET STRING }`.
pub fn split_tst_info_and_signature(proof_bytes: &[u8]) -> Result<(&[u8], &[u8]), LedgerForecastError> {
    let (seq_body, trailing) = read_der_expected(proof_bytes, TAG_SEQUENCE)?;
    if !trailing.is_empty() {
        return Err(LedgerForecastError::InvalidReceipt("trailing bytes after RFC 3161 token"));
    }
    if let Ok((first_tag, first_body, rest)) = read_der_tlv(seq_body)
        && first_tag == TAG_OCTET_STRING
    {
        let (sig, tail) = read_der_expected(rest, TAG_OCTET_STRING)?;
        if !tail.is_empty() {
            return Err(LedgerForecastError::InvalidReceipt("trailing bytes after RFC 3161 signature"));
        }
        return Ok((first_body, sig));
    }
    Ok((proof_bytes, &[]))
}

/// Compute RFC 6962 §2.1 domain-separated leaf hash (`BLAKE3(0x00 || leaf_bytes)`).
#[must_use]
pub fn merkle_leaf_hash_blake3(leaf_bytes: &[u8]) -> [u8; 32] {
    let mut h = Hasher::new();
    h.update(&[0x00]);
    h.update(leaf_bytes);
    *h.finalize().as_bytes()
}

/// Compute RFC 6962 §2.1 domain-separated interior node hash (`BLAKE3(0x01 || left || right)`).
#[must_use]
pub fn merkle_node_hash_blake3(left: &[u8; 32], right: &[u8; 32]) -> [u8; 32] {
    let mut h = Hasher::new();
    h.update(&[0x01]);
    h.update(left);
    h.update(right);
    *h.finalize().as_bytes()
}

/// Verify an RFC 6962 §2.1.3 Merkle audit path using a domain-separated leaf & node hash.
pub fn verify_merkle_inclusion_proof(
    leaf_index: u64,
    tree_size: u64,
    leaf_hash: [u8; 32],
    audit_path: &[[u8; 32]],
    expected_root: &[u8; 32],
    node_hash: impl Fn(&[u8; 32], &[u8; 32]) -> [u8; 32],
) -> Result<(), LedgerForecastError> {
    if tree_size == 0 || leaf_index >= tree_size {
        return Err(LedgerForecastError::InvalidReceipt("Merkle leaf_index out of tree_size range"));
    }
    let mut fn_idx = leaf_index;
    let mut sn = tree_size - 1;
    let mut r = leaf_hash;
    for sibling in audit_path {
        if sn == 0 {
            return Err(LedgerForecastError::InvalidReceipt("Merkle audit path has excess nodes"));
        }
        if (fn_idx & 1) == 1 || fn_idx == sn {
            r = node_hash(sibling, &r);
            while (fn_idx & 1) == 0 && fn_idx != 0 {
                fn_idx >>= 1;
                sn >>= 1;
            }
        } else {
            r = node_hash(&r, sibling);
        }
        fn_idx >>= 1;
        sn >>= 1;
    }
    if sn != 0 {
        return Err(LedgerForecastError::InvalidReceipt("Merkle audit path is truncated"));
    }
    if &r != expected_root {
        return Err(LedgerForecastError::ReceiptBindingMismatch);
    }
    Ok(())
}

/// Encode a canonical `FPLMKL01` transparency-log Merkle inclusion proof frame.
#[must_use]
pub fn encode_merkle_proof_frame(proof: &ParsedMerkleProof) -> Vec<u8> {
    let mut out = Vec::with_capacity(8 + 8 + 8 + 32 + 2 + proof.audit_path.len() * 32 + 2 + proof.signature.len());
    out.extend_from_slice(MERKLE_PROOF_MAGIC);
    out.extend_from_slice(&proof.leaf_index.to_le_bytes());
    out.extend_from_slice(&proof.tree_size.to_le_bytes());
    out.extend_from_slice(&proof.expected_root);
    let path_len = u16::try_from(proof.audit_path.len()).expect("audit_path exceeds u16::MAX");
    out.extend_from_slice(&path_len.to_le_bytes());
    for node in &proof.audit_path {
        out.extend_from_slice(node);
    }
    let sig_len = u16::try_from(proof.signature.len()).expect("signature exceeds u16::MAX");
    out.extend_from_slice(&sig_len.to_le_bytes());
    out.extend_from_slice(&proof.signature);
    out
}

/// Decode a strict `FPLMKL01` Merkle inclusion proof frame (rejecting trailing bytes).
pub fn decode_merkle_proof_frame(bytes: &[u8]) -> Result<ParsedMerkleProof, LedgerForecastError> {
    if bytes.len() < 58 || &bytes[..8] != MERKLE_PROOF_MAGIC {
        return Err(LedgerForecastError::InvalidReceipt("invalid FPLMKL01 Merkle proof magic"));
    }
    let leaf_index = u64::from_le_bytes(bytes[8..16].try_into().unwrap());
    let tree_size = u64::from_le_bytes(bytes[16..24].try_into().unwrap());
    let expected_root: [u8; 32] = bytes[24..56].try_into().unwrap();
    let path_len = usize::from(u16::from_le_bytes(bytes[56..58].try_into().unwrap()));
    if path_len > MAX_MERKLE_AUDIT_PATH_LEN {
        return Err(LedgerForecastError::InvalidReceipt("Merkle audit path exceeds 64-node u64 bound"));
    }
    let path_bytes = path_len
        .checked_mul(32)
        .ok_or(LedgerForecastError::InvalidReceipt("Merkle path length overflow"))?;
    let sig_len_off = 58usize
        .checked_add(path_bytes)
        .ok_or(LedgerForecastError::InvalidReceipt("Merkle frame offset overflow"))?;
    let sig_off = sig_len_off
        .checked_add(2)
        .ok_or(LedgerForecastError::InvalidReceipt("Merkle signature offset overflow"))?;
    if bytes.len() < sig_off {
        return Err(LedgerForecastError::InvalidReceipt("truncated FPLMKL01 Merkle proof"));
    }
    let mut audit_path = Vec::with_capacity(path_len);
    for chunk in bytes[58..sig_len_off].chunks_exact(32) {
        audit_path.push(chunk.try_into().unwrap());
    }
    let sig_len = usize::from(u16::from_le_bytes(bytes[sig_len_off..sig_off].try_into().unwrap()));
    let end = sig_off
        .checked_add(sig_len)
        .ok_or(LedgerForecastError::InvalidReceipt("Merkle frame end overflow"))?;
    if bytes.len() != end {
        return Err(LedgerForecastError::InvalidReceipt("FPLMKL01 length mismatch or trailing bytes"));
    }
    Ok(ParsedMerkleProof {
        leaf_index,
        tree_size,
        expected_root,
        audit_path,
        signature: bytes[sig_off..end].to_vec(),
    })
}

/// Strictly verify an [`IndependentTimeReceipt`] using DER RFC 3161 `TSTInfo` parsing or
/// RFC 6962 Merkle audit-path verification plus a pinned [`ReceiptSignatureVerifier`].
pub fn verify_receipt_strict(
    receipt: &IndependentTimeReceipt,
    commitment: &BlindedCommitment,
    sig_verifier: &dyn ReceiptSignatureVerifier,
) -> Result<VerifiedReceiptAttestation, LedgerForecastError> {
    if receipt.commitment_digest != commitment.commitment_digest {
        return Err(LedgerForecastError::ReceiptBindingMismatch);
    }
    if receipt.receipt_unix_secs <= 0 {
        return Err(LedgerForecastError::InvalidReceipt("receipt timestamp must be positive unix seconds"));
    }
    if receipt.trust_anchor_digest.as_bytes() == &[0u8; 32] {
        return Err(LedgerForecastError::InvalidReceipt("trust_anchor_digest must be non-zero"));
    }
    let proof_digest = hash(&receipt.proof_bytes);
    match &receipt.kind {
        TimeReceiptKind::Rfc3161Tsa { authority_id, token_digest } => {
            if authority_id.trim().is_empty() || *token_digest != proof_digest {
                return Err(LedgerForecastError::ReceiptBindingMismatch);
            }
            let (tst_der, sig) = split_tst_info_and_signature(&receipt.proof_bytes)?;
            let parsed = parse_rfc3161_tst_info(tst_der)?;
            if parsed.hashed_message.as_slice() != commitment.commitment_digest.as_bytes() {
                return Err(LedgerForecastError::ReceiptBindingMismatch);
            }
            if parsed.gen_time_unix_secs != receipt.receipt_unix_secs {
                return Err(LedgerForecastError::InvalidReceipt(
                    "caller receipt_unix_secs disagrees with authoritative RFC 3161 TSTInfo.genTime",
                ));
            }
            if sig.is_empty() {
                return Err(LedgerForecastError::InvalidReceipt(
                    "unsigned RFC 3161 TSTInfo rejected under strict verification",
                ));
            }
            sig_verifier
                .verify_signature(authority_id, receipt.trust_anchor_digest, tst_der, sig)
                .map_err(LedgerForecastError::InvalidReceipt)?;
            Ok(VerifiedReceiptAttestation {
                verified_unix_secs: parsed.gen_time_unix_secs,
                commitment_digest: commitment.commitment_digest,
                trust_anchor_digest: receipt.trust_anchor_digest,
                proof_digest,
                authority_or_log_id: authority_id.clone(),
            })
        }
        TimeReceiptKind::TransparencyLog { log_id, checkpoint_index, inclusion_proof_digest } => {
            if log_id.trim().is_empty() || *inclusion_proof_digest != proof_digest {
                return Err(LedgerForecastError::ReceiptBindingMismatch);
            }
            let proof = decode_merkle_proof_frame(&receipt.proof_bytes)?;
            if proof.leaf_index != *checkpoint_index {
                return Err(LedgerForecastError::ReceiptBindingMismatch);
            }
            let mut leaf_payload = Vec::with_capacity(40);
            leaf_payload.extend_from_slice(commitment.commitment_digest.as_bytes());
            leaf_payload.extend_from_slice(&receipt.receipt_unix_secs.to_le_bytes());
            let leaf_hash = merkle_leaf_hash_blake3(&leaf_payload);
            verify_merkle_inclusion_proof(
                proof.leaf_index,
                proof.tree_size,
                leaf_hash,
                &proof.audit_path,
                &proof.expected_root,
                merkle_node_hash_blake3,
            )?;
            if proof.signature.is_empty() {
                return Err(LedgerForecastError::InvalidReceipt(
                    "unsigned transparency-log checkpoint rejected under strict verification",
                ));
            }
            let sth_msg = encode_sth_signed_bytes(
                log_id,
                proof.tree_size,
                receipt.receipt_unix_secs,
                &proof.expected_root,
            );
            sig_verifier
                .verify_signature(log_id, receipt.trust_anchor_digest, &sth_msg, &proof.signature)
                .map_err(LedgerForecastError::InvalidReceipt)?;
            Ok(VerifiedReceiptAttestation {
                verified_unix_secs: receipt.receipt_unix_secs,
                commitment_digest: commitment.commitment_digest,
                trust_anchor_digest: receipt.trust_anchor_digest,
                proof_digest,
                authority_or_log_id: log_id.clone(),
            })
        }
    }
}
