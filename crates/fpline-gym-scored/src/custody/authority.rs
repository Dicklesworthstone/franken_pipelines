//! Scorer commitments, externally attested time and receipt signatures.
//! The only accepted time proof is the signed TSTInfo wire profile used by
//! BD-038. The trust key, policy and algorithm come from the sealed plan.

use super::*;
use fpline_core::hash::Hasher;
use fpline_forecast::{
    is_valid_strong_ed25519_pubkey, receipt_verify::verify_pinned_tst_info, sign_ed25519,
    verify_ed25519,
};

fn join(parts: &[&[u8]]) -> Digest {
    let mut h = Hasher::new();
    for part in parts {
        h.update(part);
    }
    h.finalize()
}

/// Fixed-width digest bytes followed by unsigned Unix seconds in big endian.
pub fn agent_commitment(build: Digest, config: Digest, at: u64) -> Digest {
    join(&[build.as_bytes(), config.as_bytes(), &at.to_be_bytes()])
}
pub fn seed_commitment(manifest: Digest, nonce: &[u8; 32]) -> Digest {
    join(&[b"FPLINE-GYM-SEED-V1", manifest.as_bytes(), nonce])
}
pub fn truth_commitment(truth: Digest, nonce: &[u8; 32]) -> Digest {
    join(&[b"FPLINE-GYM-TRUTH-V1", nonce, truth.as_bytes()])
}

pub(super) fn public_key(s: &str) -> Result<[u8; 32]> {
    let key = fixed(s)?;
    check(is_valid_strong_ed25519_pubkey(&key), Error::Invalid)?;
    Ok(key)
}

#[derive(Clone)]
pub(super) struct Clock {
    pub key: [u8; 32],
    policy: Vec<u8>,
    algorithm: Vec<u8>,
}
#[derive(Clone)]
pub(super) struct Stamp {
    pub proof: Vec<u8>,
    pub earliest: u64,
    pub latest: u64,
}
impl Stamp {
    pub fn anchor(&self) -> String {
        format!("anc_{}", &hash(&self.proof).to_hex()[..16])
    }
}

impl Clock {
    pub fn parse(v: &V) -> Result<Self> {
        v.keys(&["key", "policy", "algorithm"])?;
        let key = public_key(v.text("key")?)?;
        let policy = unhex(v.text("policy")?)?;
        let algorithm = unhex(v.text("algorithm")?)?;
        check(!policy.is_empty() && !algorithm.is_empty(), Error::Clock)?;
        Ok(Self {
            key,
            policy,
            algorithm,
        })
    }
    pub fn enrollment(&self, arm: &protocol::Arm, registered: Option<Digest>) -> V {
        // Only this caller's public registration data, including the
        // timestamp authority's verification key. No board or scorer key.
        obj([
            ("agent", pin(arm.build)),
            ("config", pin(arm.config)),
            ("issuer", V::string(hex(&self.key))),
            ("policy", V::string(hex(&self.policy))),
            ("algorithm", V::string(hex(&self.algorithm))),
            ("registered", registered.map_or(V::Null, pin)),
        ])
    }
    pub fn verify(&self, expected: Digest, raw: &str) -> Result<Stamp> {
        let proof = unhex(raw).map_err(|_| Error::Clock)?;
        let parsed = verify_pinned_tst_info(
            &proof,
            &self.key,
            &self.policy,
            &self.algorithm,
            expected.as_bytes(),
        )
        .map_err(|_| Error::Clock)?;
        Ok(Stamp {
            proof,
            earliest: parsed.earliest_defensible_unix_secs as u64,
            latest: parsed.latest_defensible_unix_secs as u64,
        })
    }
}

fn message(domain: &[u8], value: &V) -> Result<Vec<u8>> {
    let mut bytes = Vec::from(domain);
    bytes.extend(canonical(value)?);
    Ok(bytes)
}

pub(super) fn verify_statement(
    key: &[u8; 32],
    domain: &[u8],
    body: &V,
    signature: &str,
    failure: Error,
) -> Result<()> {
    let sig = fixed(signature).map_err(|_| failure)?;
    check(verify_ed25519(key, &message(domain, body)?, &sig), failure)
}

const SEAL: &[u8] = b"FPLINE-GYM-SEAL-V1\0";
pub(super) fn sign_fields(key: &[u8; 32], mut body: V) -> Result<SealReceipt> {
    let msg = message(SEAL, &body)?;
    let V::Object(fields) = &mut body else {
        return Err(Error::Invalid);
    };
    check(
        !fields.iter().any(|(n, _)| n == "signature"),
        Error::Invalid,
    )?;
    let (public, signature) = sign_ed25519(key, &msg);
    fields.push((
        "signature".into(),
        V::string(format!("ed25519:{}", hex(&signature))),
    ));
    let record = SealReceipt::from_json(&body, AccessView::Actor)?;
    verify_seal(&public, &record)?;
    Ok(record)
}

fn unsigned(record: &SealReceipt) -> Result<V> {
    check(record.revealed_seed.is_none(), Error::Sealed)?;
    let mut value = record.to_json_for_view(AccessView::Actor)?;
    let V::Object(fields) = &mut value else {
        return Err(Error::Invalid);
    };
    fields.retain(|(k, _)| k != "signature");
    Ok(value)
}

/// Verify the exact public BD-146 record. A later authorized opening is
/// carried separately and does not modify this object.
pub fn verify_seal(public: &[u8; 32], record: &SealReceipt) -> Result<()> {
    let signature = record
        .signature
        .strip_prefix("ed25519:")
        .ok_or(Error::Replay)?;
    verify_statement(public, SEAL, &unsigned(record)?, signature, Error::Replay)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn seal_receipt_signature_verifies() -> Result<()> {
        let bytes =
            include_bytes!("../../../../fixtures/gym/seal_receipt/v0/pre_retirement_sealed.bin");
        let original = SealReceipt::decode_for_view(bytes, AccessView::Actor)?;
        let key = [0x43; 32];
        let public = fpline_forecast::ed25519_pubkey_from_seed(&key);
        let mut signed = sign_fields(&key, unsigned(&original)?)?;
        assert_eq!(unsigned(&original)?, unsigned(&signed)?);
        verify_seal(&public, &signed)?;
        signed.log_root = DigestHex::from_digest(hash(b"unrelated log"));
        assert_eq!(verify_seal(&public, &signed), Err(Error::Replay));
        Ok(())
    }

    #[test]
    fn seed_commitment_formula() {
        let m = hash(b"window");
        let n = [11; 32];
        let mut bytes = b"FPLINE-GYM-SEED-V1".to_vec();
        bytes.extend_from_slice(m.as_bytes());
        bytes.extend(n);
        assert_eq!(seed_commitment(m, &n), hash(&bytes));
    }
    #[test]
    fn truth_commitment_blinded() {
        let m = hash(b"equal truths");
        let n = [11; 32];
        let mut bytes = b"FPLINE-GYM-TRUTH-V1".to_vec();
        bytes.extend(n);
        bytes.extend_from_slice(m.as_bytes());
        assert_eq!(truth_commitment(m, &n), hash(&bytes));
        assert_ne!(truth_commitment(m, &n), truth_commitment(m, &[12; 32]));
        assert_ne!(truth_commitment(m, &n), seed_commitment(m, &n));
    }
}
