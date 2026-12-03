//! Stable filing-format SHA-256 entry point.
//!
//! The shared S0 implementation computes exact source-byte hashes for both
//! filing decoders and the untrusted-text boundary. BLAKE3 record identities
//! remain separate.

pub use fpline_core::hash::sha256_bytes;
