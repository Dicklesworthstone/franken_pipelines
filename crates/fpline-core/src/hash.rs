//! Portable pure-Rust BLAKE3 hashing (`core::hash`, §39.4, FD-CORE-00, L2-01).
//!
//! Wraps the crates.io `blake3 = "=1.8.8"` crate compiled with `pure` and all
//! SIMD features disabled (`no_sse2`, `no_sse41`, `no_avx2`, `no_avx512`,
//! `no_neon`), ensuring bit-identical pure-Rust digests across `x86_64-linux`
//! and `aarch64-darwin` with zero C, zero SIMD assembly, and zero `frankensim`
//! code (D-12, L-6).

use core::fmt;

use crate::class::{ClassifiedOutput, FieldClass, OutputClass, OutputSchema};

/// Byte width of a BLAKE3 digest.
pub const DIGEST_LEN: usize = 32;

/// Key width (in bytes) of Philox4x32-10 (`[u32; 2]` = 64 bits, §43.4 / ADR-RNG-01).
pub const PHILOX4X32_KEY_BYTES: usize = 8;

/// Typed errors produced when decoding a [`Digest32`] or [`EffectDigest`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HashError {
    /// Expected a `blake3:` prefix before the 64-character hex digest.
    MissingPrefix,
    /// Hex digest did not have exact length 64.
    InvalidHexLength { found: usize },
    /// Hex digest contained a non-lowercase-hexadecimal byte (uppercase rejected for canonicalism).
    InvalidHexChar { index: usize, byte: u8 },
    /// Canonical byte slice did not have exact length 32.
    InvalidByteLength { found: usize },
}

impl fmt::Display for HashError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingPrefix => f.write_str("digest string missing required `blake3:` prefix"),
            Self::InvalidHexLength { found } => {
                write!(f, "expected 64 lowercase hex characters, got {found}")
            }
            Self::InvalidHexChar { index, byte } => {
                write!(f, "invalid lowercase hex byte 0x{byte:02x} at offset {index}")
            }
            Self::InvalidByteLength { found } => {
                write!(f, "expected exactly 32 canonical digest bytes, got {found}")
            }
        }
    }
}

impl std::error::Error for HashError {}

/// Canonical 32-byte BLAKE3 digest value type (`BitwisePortable`).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Digest32([u8; DIGEST_LEN]);

impl Digest32 {
    /// Constructs a [`Digest32`] from raw 32 bytes.
    #[must_use]
    pub const fn from_bytes(bytes: [u8; DIGEST_LEN]) -> Self {
        Self(bytes)
    }

    /// Parses a [`Digest32`] from a canonical 32-byte slice.
    pub fn from_slice(bytes: &[u8]) -> Result<Self, HashError> {
        if bytes.len() != DIGEST_LEN {
            return Err(HashError::InvalidByteLength { found: bytes.len() });
        }
        let mut out = [0u8; DIGEST_LEN];
        out.copy_from_slice(bytes);
        Ok(Self(out))
    }

    /// Returns the raw 32-byte array.
    #[must_use]
    pub const fn as_bytes(&self) -> &[u8; DIGEST_LEN] {
        &self.0
    }

    /// Consumes `self` and returns the raw 32-byte array.
    #[must_use]
    pub const fn to_bytes(self) -> [u8; DIGEST_LEN] {
        self.0
    }

    /// Renders canonical 64-character lowercase hexadecimal.
    #[must_use]
    pub fn to_hex(&self) -> String {
        const HEX: &[u8; 16] = b"0123456789abcdef";
        let mut out = String::with_capacity(DIGEST_LEN * 2);
        for &b in &self.0 {
            out.push(HEX[(b >> 4) as usize] as char);
            out.push(HEX[(b & 0x0f) as usize] as char);
        }
        out
    }

    /// Renders canonical `blake3:<64 lowercase hex>`.
    #[must_use]
    pub fn to_prefixed_hex(&self) -> String {
        let mut out = String::with_capacity(7 + DIGEST_LEN * 2);
        out.push_str("blake3:");
        out.push_str(&self.to_hex());
        out
    }

    /// Parses canonical 64-character lowercase hexadecimal (rejects uppercase).
    pub fn from_hex(hex: &str) -> Result<Self, HashError> {
        let raw = hex.as_bytes();
        if raw.len() != DIGEST_LEN * 2 {
            return Err(HashError::InvalidHexLength { found: raw.len() });
        }
        let mut out = [0u8; DIGEST_LEN];
        for i in 0..DIGEST_LEN {
            let hi = decode_lower_nibble(raw[2 * i], 2 * i)?;
            let lo = decode_lower_nibble(raw[2 * i + 1], 2 * i + 1)?;
            out[i] = (hi << 4) | lo;
        }
        Ok(Self(out))
    }

    /// Parses canonical `blake3:<64 lowercase hex>`.
    pub fn from_prefixed_hex(s: &str) -> Result<Self, HashError> {
        let rest = s.strip_prefix("blake3:").ok_or(HashError::MissingPrefix)?;
        Self::from_hex(rest)
    }

    /// Constant-time digest comparison via `blake3::Hash`.
    #[must_use]
    pub fn ct_eq(&self, other: &Self) -> bool {
        blake3::Hash::from_bytes(self.0) == blake3::Hash::from_bytes(other.0)
    }
}

fn decode_lower_nibble(byte: u8, index: usize) -> Result<u8, HashError> {
    match byte {
        b'0'..=b'9' => Ok(byte - b'0'),
        b'a'..=b'f' => Ok(byte - b'a' + 10),
        _ => Err(HashError::InvalidHexChar { index, byte }),
    }
}

impl fmt::Display for Digest32 {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_hex())
    }
}

impl fmt::Debug for Digest32 {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Digest32(blake3:{})", self.to_hex())
    }
}

impl ClassifiedOutput for Digest32 {
    fn output_schema() -> OutputSchema {
        OutputSchema {
            type_name: "fpline_core::hash::Digest32",
            authoritative: true,
            fields: vec![FieldClass::classified("bytes", OutputClass::BitwisePortable)],
        }
    }
}

/// Shared `EffectDigest` value type living in S0 `fpline-core` (§42.2 L-1, §6.4).
///
/// Placed here so `fpline-claim` and `fpline-authz` share the exact digest value
/// type without introducing a dependency cycle.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EffectDigest(Digest32);

/// Versioned domain-separation context for canonical effect digests (§6.4).
pub const EFFECT_DIGEST_CONTEXT_V1: &str = "fpline.effect.digest/v1";

impl EffectDigest {
    /// Wraps an already-computed [`Digest32`].
    #[must_use]
    pub const fn from_digest(digest: Digest32) -> Self {
        Self(digest)
    }

    /// Computes a domain-separated [`EffectDigest`] over canonical frozen effect bytes.
    #[must_use]
    pub fn from_canonical_body(canonical_body: &[u8]) -> Self {
        Self(derive_key(EFFECT_DIGEST_CONTEXT_V1, canonical_body))
    }

    /// Parses an [`EffectDigest`] from its 32 canonical bytes.
    pub fn from_canonical_bytes(bytes: &[u8]) -> Result<Self, HashError> {
        Digest32::from_slice(bytes).map(Self)
    }

    /// Returns the 32 canonical bytes of this digest.
    #[must_use]
    pub const fn to_canonical_bytes(&self) -> &[u8; DIGEST_LEN] {
        self.0.as_bytes()
    }

    /// Returns the inner [`Digest32`].
    #[must_use]
    pub const fn as_digest(&self) -> Digest32 {
        self.0
    }

    /// Renders canonical lowercase hex (64 characters).
    #[must_use]
    pub fn to_hex(&self) -> String {
        self.0.to_hex()
    }

    /// Renders canonical `blake3:<64 lowercase hex>`.
    #[must_use]
    pub fn to_prefixed_hex(&self) -> String {
        self.0.to_prefixed_hex()
    }

    /// Parses canonical lowercase hex (64 characters).
    pub fn from_hex(hex: &str) -> Result<Self, HashError> {
        Digest32::from_hex(hex).map(Self)
    }

    /// Parses canonical `blake3:<64 lowercase hex>`.
    pub fn from_prefixed_hex(s: &str) -> Result<Self, HashError> {
        Digest32::from_prefixed_hex(s).map(Self)
    }
}

impl fmt::Display for EffectDigest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_prefixed_hex())
    }
}

impl fmt::Debug for EffectDigest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "EffectDigest({})", self.to_prefixed_hex())
    }
}

impl ClassifiedOutput for EffectDigest {
    fn output_schema() -> OutputSchema {
        OutputSchema {
            type_name: "fpline_core::hash::EffectDigest",
            authoritative: true,
            fields: vec![FieldClass::classified("digest", OutputClass::BitwisePortable)],
        }
    }
}

/// Plain BLAKE3 hash mode over arbitrary bytes (`core::hash::hash`).
#[must_use]
pub fn hash(input: &[u8]) -> Digest32 {
    Digest32::from_bytes(*blake3::hash(input).as_bytes())
}

/// Keyed BLAKE3 MAC/PRF mode over arbitrary bytes (`core::hash::keyed_hash`).
#[must_use]
pub fn keyed_hash(key: [u8; DIGEST_LEN], input: &[u8]) -> Digest32 {
    Digest32::from_bytes(*blake3::keyed_hash(&key, input).as_bytes())
}

/// BLAKE3 key-derivation mode with a static context string (`core::hash::derive_key`).
///
/// The context string MUST be hardcoded, globally unique, and application-specific
/// per BLAKE3 specification and §43.4 / ADR-RNG-01.
#[must_use]
pub fn derive_key(context: &'static str, key_material: &[u8]) -> Digest32 {
    Digest32::from_bytes(blake3::derive_key(context, key_material))
}

/// BLAKE3 key-derivation mode accepting a runtime `&str` context (e.g., for verifying
/// external reference test vectors whose context string is loaded from a fixture).
#[must_use]
pub fn derive_key_with_context(context: &str, key_material: &[u8]) -> Digest32 {
    Digest32::from_bytes(blake3::derive_key(context, key_material))
}

/// Incremental portable BLAKE3 hasher supporting all three modes (`hash`, `keyed_hash`, `derive_key`).
#[derive(Clone)]
pub struct Hasher {
    inner: blake3::Hasher,
}

impl Hasher {
    /// Creates an incremental hasher in plain hash mode.
    #[must_use]
    pub fn new() -> Self {
        Self {
            inner: blake3::Hasher::new(),
        }
    }

    /// Creates an incremental hasher in keyed hash mode.
    #[must_use]
    pub fn new_keyed(key: [u8; DIGEST_LEN]) -> Self {
        Self {
            inner: blake3::Hasher::new_keyed(&key),
        }
    }

    /// Creates an incremental hasher in key-derivation mode with a static context string.
    #[must_use]
    pub fn new_derive_key(context: &'static str) -> Self {
        Self {
            inner: blake3::Hasher::new_derive_key(context),
        }
    }

    /// Creates an incremental hasher in key-derivation mode with a runtime context string.
    #[must_use]
    pub fn new_derive_key_with_context(context: &str) -> Self {
        Self {
            inner: blake3::Hasher::new_derive_key(context),
        }
    }

    /// Feeds additional bytes into the incremental hasher.
    pub fn update(&mut self, input: &[u8]) -> &mut Self {
        self.inner.update(input);
        self
    }

    /// Finalizes and returns the 32-byte digest without consuming the hasher state.
    #[must_use]
    pub fn finalize(&self) -> Digest32 {
        Digest32::from_bytes(*self.inner.finalize().as_bytes())
    }
}

impl Default for Hasher {
    fn default() -> Self {
        Self::new()
    }
}

/// Domain separation tag for per-stream key derivation (§43.4, ADR-RNG-01).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StreamDomain {
    /// Sealed hidden-domain stream (never shares a truncated key with observable streams).
    Hidden,
    /// Observable stream (e.g., public or observable replay streams).
    Observable,
}

/// Derives a 64-bit Philox4x32-10 key (`[u32; 2]`) from a static component/version
/// context string and logical stream identifier bytes via BLAKE3 `derive_key` (§43.4, ADR-RNG-01).
///
/// NOTE (AM-44): Philox4x32-10's 64-bit key width provides reproducibility only and
/// carries **no** cryptographic secrecy claim. Secrecy-bearing draws must use
/// [`keyed_hash`] directly as a cryptographic PRF (§35.5).
#[must_use]
pub fn derive_philox4x32_key(context: &'static str, stream_id: &[u8]) -> [u32; 2] {
    let full = derive_key(context, stream_id);
    let b = full.as_bytes();
    let k0 = u32::from_le_bytes([b[0], b[1], b[2], b[3]]);
    let k1 = u32::from_le_bytes([b[4], b[5], b[6], b[7]]);
    [k0, k1]
}
