//! Canonical binary envelope. Both signatures are Ed25519. Every integer uses
//! big-endian encoding. A path is a one-byte count followed by SHA-256 hashes.
use super::{Digest, PinnedLog, Result, invalid};

pub(super) const PREFIX: &[u8] = b"fpline.forecast.log-receipt/1\0";
const MAX_INCLUSION: usize = 64;
const MAX_CONSISTENCY: usize = 65;
pub(super) const MAX_PROOF_BYTES: usize = PREFIX.len() + 32 + 16 + 32 + 24 + 128 + 2
    + (MAX_INCLUSION + MAX_CONSISTENCY) * 32;

/// Public proof material from the log and its independent timing witness.
/// `checkpoint_index` on the enclosing receipt denotes the signed tree size.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LogReceiptProof {
    pub commitment: Digest,
    pub leaf_index: u64,
    pub tree_size: u64,
    pub root: [u8; 32],
    pub receipt_unix_secs: i64,
    pub earliest_unix_secs: i64,
    pub latest_unix_secs: i64,
    pub log_signature: [u8; 64],
    pub witness_signature: [u8; 64],
    pub inclusion_path: Vec<[u8; 32]>,
    pub consistency_path: Vec<[u8; 32]>,
}

impl LogReceiptProof {
    /// Message signed by the log. A given tree head is the same for all its subscribers.
    pub fn checkpoint_signing_bytes(&self, policy: &PinnedLog) -> Vec<u8> {
        let mut out = b"fpline.forecast.log-checkpoint/1\0".to_vec();
        out.extend_from_slice(&(policy.id.len() as u32).to_be_bytes());
        out.extend_from_slice(policy.id.as_bytes());
        out.extend_from_slice(&self.tree_size.to_be_bytes());
        out.extend_from_slice(&self.root);
        out
    }

    /// Message signed by the independent clock. It attests receipt issuance
    /// for this particular leaf and log head in the stated inclusive UTC window.
    pub fn witness_signing_bytes(&self, policy: &PinnedLog) -> Vec<u8> {
        let mut out = b"fpline.forecast.log-witness/1\0".to_vec();
        out.extend_from_slice(policy.policy_digest().as_bytes());
        out.extend_from_slice(&self.checkpoint_signing_bytes(policy));
        out.extend_from_slice(&self.log_signature);
        out.extend_from_slice(self.commitment.as_bytes());
        out.extend_from_slice(&self.leaf_index.to_be_bytes());
        self.write_times(&mut out);
        out
    }

    fn write_times(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&self.receipt_unix_secs.to_be_bytes());
        out.extend_from_slice(&self.earliest_unix_secs.to_be_bytes());
        out.extend_from_slice(&self.latest_unix_secs.to_be_bytes());
    }

    pub fn encode(&self) -> Result<Vec<u8>> {
        if self.inclusion_path.len() > MAX_INCLUSION || self.consistency_path.len() > MAX_CONSISTENCY {
            return Err(invalid());
        }
        let mut out = PREFIX.to_vec();
        out.extend_from_slice(self.commitment.as_bytes());
        out.extend_from_slice(&self.leaf_index.to_be_bytes());
        out.extend_from_slice(&self.tree_size.to_be_bytes());
        out.extend_from_slice(&self.root);
        self.write_times(&mut out);
        out.extend_from_slice(&self.log_signature);
        out.extend_from_slice(&self.witness_signature);
        for path in [&self.inclusion_path, &self.consistency_path] {
            out.push(path.len() as u8);
            for node in path { out.extend_from_slice(node); }
        }
        Ok(out)
    }

    pub fn decode(bytes: &[u8]) -> Result<Self> {
        if bytes.len() > MAX_PROOF_BYTES { return Err(invalid()); }
        let mut reader = Reader(bytes.strip_prefix(PREFIX).ok_or_else(invalid)?);
        let proof = Self {
            commitment: Digest::from_bytes(reader.field()?),
            leaf_index: u64::from_be_bytes(reader.field()?),
            tree_size: u64::from_be_bytes(reader.field()?),
            root: reader.field()?,
            receipt_unix_secs: i64::from_be_bytes(reader.field()?),
            earliest_unix_secs: i64::from_be_bytes(reader.field()?),
            latest_unix_secs: i64::from_be_bytes(reader.field()?),
            log_signature: reader.field()?,
            witness_signature: reader.field()?,
            inclusion_path: reader.path(MAX_INCLUSION)?,
            consistency_path: reader.path(MAX_CONSISTENCY)?,
        };
        if !reader.0.is_empty() { return Err(invalid()); }
        Ok(proof)
    }
}

struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn field<const N: usize>(&mut self) -> Result<[u8; N]> {
        let (field, rest) = self.0.split_first_chunk::<N>().ok_or_else(invalid)?;
        self.0 = rest;
        Ok(*field)
    }

    fn path(&mut self, max: usize) -> Result<Vec<[u8; 32]>> {
        let [count] = self.field()?;
        if usize::from(count) > max { return Err(invalid()); }
        (0..count).map(|_| self.field()).collect()
    }
}
