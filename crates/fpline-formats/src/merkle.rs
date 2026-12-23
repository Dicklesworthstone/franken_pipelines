//! FMT-CAS-1 chunking and fanout-16 BLAKE3 Merkle tree (BD-024).
//!
//! Uses `fpline-core::hash` portable BLAKE3 exclusively (D-12, L2-01).

use fpline_core::determinism::{ClassifiedOutput, OutputClass};
use fpline_core::hash::{self, Digest, Hasher};

/// Fixed CAS chunk size: 4 MiB (`4_194_304` bytes).
pub const CHUNK_SIZE: usize = 4 * 1024 * 1024;

/// Fixed Merkle tree branching factor: fanout 16.
pub const MERKLE_FANOUT: usize = 16;

const LEAF_DOMAIN: &[u8] = b"fpline.cas.v1.leaf\0";
const NODE_DOMAIN: &[u8] = b"fpline.cas.v1.node\0";

/// One chunk digest and byte length inside a `MerkleLayout`.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct ChunkRef {
    pub index: u32,
    pub digest: Digest,
    pub byte_len: u32,
}

impl ClassifiedOutput for ChunkRef {
    const OUTPUT_CLASS: OutputClass = OutputClass::BitwisePortable;
}

/// Complete deterministic chunk + fanout-16 Merkle layout for an object's canonical bytes.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MerkleLayout {
    pub root: Digest,
    pub total_bytes: u64,
    pub levels: u8,
    pub chunks: Vec<ChunkRef>,
    /// Independent SHA-256 of the complete raw payload (§47.6 RawObject identity).
    pub raw_sha256: [u8; 32],
}

impl MerkleLayout {
    pub fn raw_sha256_hex(&self) -> String {
        bytes_to_hex(&self.raw_sha256)
    }
}

impl ClassifiedOutput for MerkleLayout {
    const OUTPUT_CLASS: OutputClass = OutputClass::BitwisePortable;
}

/// Hash a single raw chunk into its portable BLAKE3 content digest.
pub fn chunk_content_digest(chunk_bytes: &[u8]) -> Digest {
    hash::hash(chunk_bytes)
}

/// Domain-separated Merkle leaf digest binding chunk index, length, and content digest.
pub fn merkle_leaf_digest(index: u32, byte_len: u32, content_digest: Digest) -> Digest {
    let mut h = Hasher::new();
    h.update(LEAF_DOMAIN);
    h.update(&index.to_le_bytes());
    h.update(&byte_len.to_le_bytes());
    h.update(content_digest.as_bytes());
    h.finalize()
}

/// Domain-separated Merkle internal node digest over 1..=16 child digests at `level`.
pub fn merkle_node_digest(level: u8, children: &[Digest]) -> Digest {
    let mut h = Hasher::new();
    h.update(NODE_DOMAIN);
    h.update(&[level]);
    h.update(&(children.len() as u32).to_le_bytes());
    for child in children {
        h.update(child.as_bytes());
    }
    h.finalize()
}

/// Split `bytes` into `CHUNK_SIZE` (4 MiB) chunks and compute the fanout-16 BLAKE3 Merkle root.
///
/// Boundary rules (BD-024):
/// - empty input -> 1 empty chunk (0 bytes), 1 leaf level;
/// - exactly 4 MiB -> 1 chunk, 1 leaf level;
/// - 4 MiB + 1 byte -> 2 chunks (second of 1 byte);
/// - 17 chunks -> 2 Merkle internal levels above leaves (fanout-16 transition).
pub fn build_merkle_layout(bytes: &[u8]) -> MerkleLayout {
    build_merkle_layout_with_chunk_size(bytes, CHUNK_SIZE)
}

/// Same algorithm with configurable chunk size (for fast testing of 17+ chunk Merkle levels).
pub fn build_merkle_layout_with_chunk_size(bytes: &[u8], chunk_size: usize) -> MerkleLayout {
    assert!(chunk_size > 0, "chunk_size must be positive");
    let raw_sha256 = hash::sha256_bytes(bytes);

    let mut chunks = Vec::new();
    if bytes.is_empty() {
        let digest = chunk_content_digest(&[]);
        chunks.push(ChunkRef {
            index: 0,
            digest,
            byte_len: 0,
        });
    } else {
        for (idx, slice) in bytes.chunks(chunk_size).enumerate() {
            let digest = chunk_content_digest(slice);
            chunks.push(ChunkRef {
                index: idx as u32,
                digest,
                byte_len: slice.len() as u32,
            });
        }
    }

    let (root, levels) = compute_root_from_chunks(&chunks);
    MerkleLayout {
        root,
        total_bytes: bytes.len() as u64,
        levels,
        chunks,
        raw_sha256,
    }
}

/// Recompute the fanout-16 Merkle root and tree depth directly from chunk metadata.
pub fn compute_root_from_chunks(chunks: &[ChunkRef]) -> (Digest, u8) {
    assert!(!chunks.is_empty(), "FMT-CAS-1 requires at least one chunk");
    let mut current: Vec<Digest> = chunks
        .iter()
        .map(|c| merkle_leaf_digest(c.index, c.byte_len, c.digest))
        .collect();

    if current.len() == 1 {
        return (current[0], 1);
    }

    let mut level: u8 = 1;
    while current.len() > 1 {
        let mut next = Vec::with_capacity(current.len().div_ceil(MERKLE_FANOUT));
        for group in current.chunks(MERKLE_FANOUT) {
            next.push(merkle_node_digest(level, group));
        }
        current = next;
        level = level.saturating_add(1);
    }
    (current[0], level)
}

pub fn bytes_to_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[usize::from(b >> 4)] as char);
        out.push(HEX[usize::from(b & 15)] as char);
    }
    out
}
