//! FMT-CAS-1 durable content-addressed object store (BD-024).
//!
//! Splits objects into 4 MiB chunks, computes a fanout-16 portable BLAKE3 Merkle tree
//! (`fpline-core::hash`), publishes chunks before the root through `fpline-runtime::publish_durable`,
//! tracks staged sets through a journaled `OB-SEAL` lifecycle, records independent SHA-256
//! provenance for `RawObject`s, and performs reachability GC preserving all old and current anchors.
#![forbid(unsafe_code)]

pub mod capture;
pub mod cas;
pub use fpline_formats::merkle;
mod reader;

pub use reader::VerifiedObjectReader;

pub use cas::{
    AnchorRetention, CAS_VERSION_POLICY, CasError, CasManifest, CasStore, FMT_CAS_JOURNAL_KIND,
    FMT_CAS_ROOT_KIND, GcReport, ObSealConservation, ObSealRecord, ObSealStatus, RawObjectReceipt,
    RawProvenance, StreamWriteOptions,
};
pub use merkle::{
    CHUNK_SIZE, ChunkRef, MERKLE_FANOUT, MerkleLayout, build_merkle_layout,
    build_merkle_layout_with_chunk_size, chunk_content_digest, compute_root_from_chunks,
    merkle_leaf_digest, merkle_node_digest,
};
