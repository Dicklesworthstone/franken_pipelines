//! Offline verification of witnessed forecast commitments in an append-only log.
//!
//! An operator obtains the Ed25519 keys and checkpoint independently before
//! enrolling a family. The registered time-policy digest commits to all of
//! these inputs. A log signs a tree head. A separate timing authority attests
//! to issuance of the specific receipt in a UTC interval. Merkle inclusion
//! and consistency use the SHA-256 tree construction in RFC 9162 §2.1.
//! The signatures and envelope are specific to this forecast protocol.
mod merkle;
mod wire;

use ed25519_dalek::{Signature, VerifyingKey};
use fpline_core::{Digest, hash::{hash, sha256_bytes}};

use crate::{BlindedCommitment, IndependentTimeReceipt, LedgerForecastError, TimeReceiptKind,
    resolved_score::VerifiedReceiptWindow};

pub use wire::LogReceiptProof;

/// Recognize this receipt protocol before selecting a trusted verification implementation.
pub fn is_witnessed_log_proof(bytes: &[u8]) -> bool { bytes.starts_with(wire::PREFIX) }

type Result<T> = std::result::Result<T, LedgerForecastError>;

fn invalid() -> LedgerForecastError {
    LedgerForecastError::InvalidReceipt("invalid witnessed transparency log receipt")
}

/// Initial log checkpoint, verification key and independent timing key from
/// the operator's trust deployment. All digests from the log itself use SHA-256.
#[derive(Clone, Debug)]
pub struct PinnedLog {
    id: String,
    log_key: VerifyingKey,
    witness_key: VerifyingKey,
    pinned_size: u64,
    pinned_root: [u8; 32],
    pinned_at: i64,
    policy: Digest,
}

impl PinnedLog {
    pub fn new(log_id: &str, log_key: [u8; 32], witness_key: [u8; 32], pinned_size: u64,
        pinned_root: [u8; 32], pinned_at_unix_secs: i64) -> Result<Self> {
        if log_id.is_empty() || log_id.len() > 1024 || log_id.trim() != log_id
            || log_id.chars().any(char::is_control) || pinned_at_unix_secs <= 0
            || (pinned_size == 0 && pinned_root != sha256_bytes(b""))
        {
            return Err(invalid());
        }
        let key = |bytes: &[u8; 32]| -> Result<VerifyingKey> {
            let key = VerifyingKey::from_bytes(bytes).map_err(|_| invalid())?;
            if key.is_weak() { return Err(invalid()); }
            Ok(key)
        };
        let log_key = key(&log_key)?;
        let witness_key = key(&witness_key)?;
        if log_key.to_edwards() == witness_key.to_edwards() { return Err(invalid()); }

        let mut bytes = b"fpline.forecast.log-policy/1\0".to_vec();
        bytes.extend_from_slice(&(log_id.len() as u32).to_be_bytes());
        bytes.extend_from_slice(log_id.as_bytes());
        bytes.extend_from_slice(log_key.as_bytes());
        bytes.extend_from_slice(witness_key.as_bytes());
        bytes.extend_from_slice(&pinned_size.to_be_bytes());
        bytes.extend_from_slice(&pinned_root);
        bytes.extend_from_slice(&pinned_at_unix_secs.to_be_bytes());
        Ok(Self { id: log_id.to_owned(), log_key, witness_key, pinned_size, pinned_root,
            pinned_at: pinned_at_unix_secs, policy: hash(&bytes) })
    }

    pub fn policy_digest(&self) -> Digest { self.policy }
    pub fn pinned_at_unix_secs(&self) -> i64 { self.pinned_at }

    /// Recover the envelope without trusting caller-supplied time or tree size,
    /// and authenticate it before making it available for recording.
    pub fn receipt_from_proof(&self, commitment: &BlindedCommitment, bytes: &[u8])
        -> Result<IndependentTimeReceipt> {
        let (receipt, _) = self.verify_proof(commitment, bytes)?;
        Ok(receipt)
    }

    /// Verify newly returned proof bytes before an outcome is known.
    pub fn verify_proof(&self, commitment: &BlindedCommitment, bytes: &[u8])
        -> Result<(IndependentTimeReceipt, VerifiedReceiptWindow)> {
        let proof = LogReceiptProof::decode(bytes)?;
        let receipt = IndependentTimeReceipt {
            commitment_digest: commitment.commitment_digest,
            receipt_unix_secs: proof.receipt_unix_secs,
            trust_anchor_digest: self.policy,
            proof_bytes: bytes.to_vec(),
            kind: TimeReceiptKind::TransparencyLog {
                log_id: self.id.clone(), checkpoint_index: proof.tree_size, inclusion_proof_digest: hash(bytes),
            },
        };
        let window = self.verify_decoded(commitment, &receipt, &proof)?;
        Ok((receipt, window))
    }

    /// Authenticate the retained envelope, append-only log and independent
    /// time attestation before returning a timing window to the scoring path.
    pub fn verify(&self, commitment: &BlindedCommitment, receipt: &IndependentTimeReceipt)
        -> Result<VerifiedReceiptWindow> {
        if receipt.proof_bytes.len() > wire::MAX_PROOF_BYTES { return Err(invalid()); }
        let proof = LogReceiptProof::decode(&receipt.proof_bytes)?;
        self.verify_decoded(commitment, receipt, &proof)
    }

    fn verify_decoded(&self, commitment: &BlindedCommitment, receipt: &IndependentTimeReceipt,
        proof: &LogReceiptProof) -> Result<VerifiedReceiptWindow> {
        let TimeReceiptKind::TransparencyLog { log_id, checkpoint_index, .. } = &receipt.kind
            else { return Err(invalid()); };
        if log_id != &self.id || receipt.trust_anchor_digest != self.policy { return Err(invalid()); }
        receipt.validate_for(commitment)?;
        if proof.commitment != commitment.commitment_digest
            || proof.tree_size != *checkpoint_index || proof.receipt_unix_secs != receipt.receipt_unix_secs
            || proof.earliest_unix_secs <= self.pinned_at
            || !(proof.earliest_unix_secs..=proof.latest_unix_secs).contains(&proof.receipt_unix_secs)
            || proof.leaf_index < self.pinned_size || proof.leaf_index >= proof.tree_size
        {
            return Err(invalid());
        }
        self.log_key.verify_strict(&proof.checkpoint_signing_bytes(self), &Signature::from_bytes(&proof.log_signature))
            .map_err(|_| invalid())?;
        self.witness_key.verify_strict(&proof.witness_signing_bytes(self), &Signature::from_bytes(&proof.witness_signature))
            .map_err(|_| invalid())?;
        if !merkle::included(proof.commitment.as_bytes(), proof.leaf_index, proof.tree_size,
            &proof.inclusion_path, proof.root)
            || !merkle::consistent(self.pinned_size, self.pinned_root, proof.tree_size, proof.root,
                &proof.consistency_path)
        {
            return Err(invalid());
        }
        Ok(VerifiedReceiptWindow { earliest_unix_secs: proof.earliest_unix_secs,
            latest_unix_secs: proof.latest_unix_secs })
    }
}
