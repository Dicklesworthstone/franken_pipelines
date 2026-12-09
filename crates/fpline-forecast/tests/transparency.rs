//! Golden bytes were produced with OpenSSL-backed Python Ed25519, hashlib
//! SHA-256, LLVM BLAKE3, and recursive RFC 9162 proof generation. The fixture
//! advances a non-power-of-two checkpoint of size 3 to size 7 and proves leaf 4.
use ed25519_dalek::{Signer, SigningKey};
use fpline_core::{Digest, hash::{hash, sha256_bytes}};
use fpline_forecast::{BlindedCommitment, TimeReceiptKind, transparency::{LogReceiptProof, PinnedLog}};

const LOG: &str = "66be7e332c7a453332bd9d0a7f7db055f5c5ef1a06ada66d98b39fb6810c473a";
const WITNESS: &str = "1e2a137c7fe2279f9d7f0644030a0e9c0b45f781dce71ae4519c0f4384031654";
const INITIAL: &str = "8be871f13785b4c81a1700459c76ac2b3ae2caebb7876c376e223c6adff98c47";
const IMPRINT: &str = "4b227777d4dd1fc61c6f884f48641d02b4d121d3fd328cb08b5531fcacdabf8a";

fn bytes32(hex: &str) -> [u8; 32] { Digest::parse_hex(hex).unwrap().into_bytes() }
fn pin() -> PinnedLog {
    PinnedLog::new("fixture-log.example", bytes32(LOG), bytes32(WITNESS), 3, bytes32(INITIAL), 100).unwrap()
}
fn commitment() -> BlindedCommitment {
    BlindedCommitment { registration_id: format!("fc_{}", &IMPRINT[..16]), commitment_digest: Digest::parse_hex(IMPRINT).unwrap() }
}
fn golden() -> Vec<u8> {
    let text = include_str!("../fixtures/witnessed_log.hex").trim();
    (0..text.len()).step_by(2).map(|i| u8::from_str_radix(&text[i..i+2], 16).unwrap()).collect()
}

#[test]
fn independent_signed_receipt_opens_and_replays_with_exact_bounds() {
    let bytes = golden();
    let log = pin();
    assert_eq!(log.policy_digest().to_hex(), "78aa32f648c8befae7595db38dbc8586401fc36cafb2f4f9a5abe16d18cf396a");
    assert_eq!(hash(&bytes).to_hex(), "af2cddfbf51eb55d4cffb209bf6486a72b2b832cd0a82d9074086ffb288d5eb9");
    assert_eq!(LogReceiptProof::decode(&bytes).unwrap().encode().unwrap(), bytes);
    let (receipt, window) = log.verify_proof(&commitment(), &bytes).unwrap();
    assert_eq!(receipt.receipt_unix_secs, 151);
    assert_eq!((window.earliest_unix_secs, window.latest_unix_secs), (149, 153));
    let replay = log.verify(&commitment(), &receipt).unwrap();
    assert_eq!((replay.earliest_unix_secs, replay.latest_unix_secs), (149, 153));
    assert_eq!(log.receipt_from_proof(&commitment(), &bytes).unwrap(), receipt);

    for i in 0..bytes.len() {
        let mut damaged = bytes.clone(); damaged[i] ^= 1;
        assert!(log.verify_proof(&commitment(), &damaged).is_err(), "altered byte {i}");
    }
    let mut trailing = bytes.clone(); trailing.push(0);
    assert!(log.verify_proof(&commitment(), &trailing).is_err());
    assert!(log.verify_proof(&commitment(), &bytes[..bytes.len()-1]).is_err());
    let mut other = commitment(); other.commitment_digest = hash(b"another submission");
    assert!(log.verify_proof(&other, &bytes).is_err());
}

#[test]
fn structural_envelopes_cannot_replace_the_signed_checkpoint_or_timestamp() {
    let log = pin();
    let original = log.receipt_from_proof(&commitment(), &golden()).unwrap();
    for mutation in 0..5 {
        let mut receipt = original.clone();
        match mutation {
            0 => receipt.receipt_unix_secs += 1, // still inside the interval
            1 => receipt.trust_anchor_digest = hash(b"another authority"),
            2 => receipt.kind = TimeReceiptKind::Rfc3161Tsa { authority_id: "log".into(), token_digest: hash(&receipt.proof_bytes) },
            3 => if let TimeReceiptKind::TransparencyLog { checkpoint_index, .. } = &mut receipt.kind { *checkpoint_index += 1; },
            _ => if let TimeReceiptKind::TransparencyLog { log_id, .. } = &mut receipt.kind { *log_id = "another-log".into(); },
        }
        assert!(log.verify(&commitment(), &receipt).is_err());
    }
}

fn sign(proof: &mut LogReceiptProof, log: &PinnedLog) {
    proof.log_signature = SigningKey::from_bytes(&[11; 32]).sign(&proof.checkpoint_signing_bytes(log)).to_bytes();
    proof.witness_signature = SigningKey::from_bytes(&[27; 32]).sign(&proof.witness_signing_bytes(log)).to_bytes();
}

#[test]
fn signatures_cannot_override_a_fork_or_invalid_merkle_path_or_time_window() {
    let log = pin();
    for fault in 0..8 {
        let mut proof = LogReceiptProof::decode(&golden()).unwrap();
        match fault {
            0 => { proof.inclusion_path.pop(); }
            1 => proof.consistency_path[0][0] ^= 1,
            2 => proof.consistency_path.push([1; 32]),
            3 => proof.latest_unix_secs = proof.earliest_unix_secs - 1,
            4 => proof.earliest_unix_secs = 100,
            5 => proof.leaf_index = 2, // existed at the original pin
            6 => proof.leaf_index = proof.tree_size,
            _ => proof.root[4] ^= 1,
        }
        sign(&mut proof, &log);
        assert!(log.verify_proof(&commitment(), &proof.encode().unwrap()).is_err(), "fault {fault}");
    }
}

#[test]
fn empty_checkpoint_and_first_receipt_use_the_canonical_sha256_tree() {
    let make = |witness, root| PinnedLog::new("fixture-log.example", bytes32(LOG), witness, 0, root, 100);
    let empty = sha256_bytes(b"");
    assert!(make(bytes32(WITNESS), [0;32]).is_err());
    assert!(make(bytes32(LOG), empty).is_err());
    assert!(make([0;32], empty).is_err());
    let log = make(bytes32(WITNESS), empty).unwrap();
    let mut proof = LogReceiptProof::decode(&golden()).unwrap();
    let mut leaf = [0;33]; leaf[1..].copy_from_slice(commitment().commitment_digest.as_bytes());
    proof.leaf_index = 0; proof.tree_size = 1; proof.root = sha256_bytes(&leaf);
    proof.inclusion_path.clear(); proof.consistency_path.clear();
    sign(&mut proof, &log);
    assert!(log.verify_proof(&commitment(), &proof.encode().unwrap()).is_ok());
    proof.inclusion_path.push(proof.root);
    assert!(log.verify_proof(&commitment(), &proof.encode().unwrap()).is_err());
}
