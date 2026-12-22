//! The sole BLAKE3 boundary. FD-CORE-00 pins a portable, pure Rust build.
mod sha256;
pub use sha256::{Sha256Hasher, Sha256LengthError, sha256_bytes};

use crate::determinism::{ClassifiedOutput, OutputClass};
use std::{fmt, str::FromStr};

#[derive(Clone, Copy, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct Digest([u8; 32]);

impl Digest {
    pub const fn from_bytes(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }
    pub const fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }
    pub const fn into_bytes(self) -> [u8; 32] {
        self.0
    }
    /// Check a 32-byte authentication tag using BLAKE3's fixed-size
    /// constant-time comparison. Ordinary Digest equality remains suitable
    /// for public content addresses and ordering.
    #[must_use]
    pub fn matches_tag(&self, supplied: &[u8; 32]) -> bool {
        blake3::Hash::from(self.0).eq(supplied)
    }
    pub fn to_hex(self) -> String {
        const HEX: &[u8; 16] = b"0123456789abcdef";
        let mut text = String::with_capacity(64);
        for byte in self.0 {
            text.push(HEX[usize::from(byte >> 4)] as char);
            text.push(HEX[usize::from(byte & 15)] as char);
        }
        text
    }
    pub fn parse_hex(text: &str) -> Result<Self, DigestError> {
        if text.len() != 64 {
            return Err(DigestError::Length);
        }
        fn nibble(byte: u8) -> Result<u8, DigestError> {
            match byte {
                b'0'..=b'9' => Ok(byte - b'0'),
                b'a'..=b'f' => Ok(byte - b'a' + 10),
                _ => Err(DigestError::NonCanonicalHex),
            }
        }
        let mut bytes = [0; 32];
        for (index, pair) in text.as_bytes().as_chunks::<2>().0.iter().enumerate() {
            bytes[index] = (nibble(pair[0])? << 4) | nibble(pair[1])?;
        }
        Ok(Self(bytes))
    }
}
impl fmt::Display for Digest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_hex())
    }
}
impl fmt::Debug for Digest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Digest({self})")
    }
}
impl FromStr for Digest {
    type Err = DigestError;
    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::parse_hex(value)
    }
}
impl ClassifiedOutput for Digest {
    const OUTPUT_CLASS: OutputClass = OutputClass::BitwisePortable;
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DigestError {
    Length,
    NonCanonicalHex,
}
impl fmt::Display for DigestError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Length => "a digest must contain exactly 64 lowercase hexadecimal characters",
            Self::NonCanonicalHex => "noncanonical hexadecimal digest",
        })
    }
}
impl std::error::Error for DigestError {}

/// Effect digests cannot be accidentally interchanged with other digest kinds.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct EffectDigest(Digest);
impl EffectDigest {
    pub fn of(canonical_effect: &[u8]) -> Self {
        Self(hash(canonical_effect))
    }
    pub const fn from_bytes(bytes: [u8; 32]) -> Self {
        Self(Digest::from_bytes(bytes))
    }
    pub const fn as_bytes(&self) -> &[u8; 32] {
        self.0.as_bytes()
    }
    pub const fn digest(self) -> Digest {
        self.0
    }
}
impl fmt::Display for EffectDigest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, f)
    }
}
impl FromStr for EffectDigest {
    type Err = DigestError;
    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Digest::parse_hex(value).map(Self)
    }
}
impl ClassifiedOutput for EffectDigest {
    const OUTPUT_CLASS: OutputClass = OutputClass::BitwisePortable;
}

pub fn hash(input: &[u8]) -> Digest {
    Digest(*blake3::hash(input).as_bytes())
}
pub fn keyed_hash(key: &[u8; 32], input: &[u8]) -> Digest {
    Digest(*blake3::keyed_hash(key, input).as_bytes())
}
pub fn derive_key(context: &'static str, input: &[u8]) -> [u8; 32] {
    blake3::derive_key(context, input)
}

/// Incremental hashing retains the mode chosen at construction.
#[derive(Clone)]
pub struct Hasher(blake3::Hasher);
impl Hasher {
    pub fn new() -> Self {
        Self(blake3::Hasher::new())
    }
    pub fn new_keyed(key: &[u8; 32]) -> Self {
        Self(blake3::Hasher::new_keyed(key))
    }
    pub fn new_derive_key(context: &'static str) -> Self {
        Self(blake3::Hasher::new_derive_key(context))
    }
    pub fn update(&mut self, input: &[u8]) -> &mut Self {
        self.0.update(input);
        self
    }
    pub fn finalize(&self) -> Digest {
        Digest(*self.0.finalize().as_bytes())
    }
}
impl Default for Hasher {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn keyed_tag_requires_every_byte() {
        let mac = keyed_hash(&[7; 32], b"journal record");
        assert!(mac.matches_tag(mac.as_bytes()));
        for i in 0..32 {
            let mut altered = mac.into_bytes();
            altered[i] ^= 1;
            assert!(!mac.matches_tag(&altered));
        }
    }
    #[test]
    fn digest_canonical_hex() {
        let value = hash(b"");
        assert_eq!(
            value.to_hex(),
            "af1349b9f5f9a1a6a0404dea36dcc9499bcb25c9adc112b7cc9a93cae41f3262"
        );
        assert_eq!(value.to_hex().parse(), Ok(value));
        assert!(value.to_hex().to_uppercase().parse::<Digest>().is_err());
        assert!("abc".parse::<Digest>().is_err());
        assert_eq!(
            EffectDigest::of(b"effect").as_bytes(),
            hash(b"effect").as_bytes()
        );
    }
    #[test]
    fn effect_digest_round_trips_canonical_bytes() {
        let effect = EffectDigest::of(b"canonical effect");
        let same = EffectDigest::of(&[b"canonical ".as_slice(), b"effect"].concat());
        assert_eq!(effect, same);
        assert_eq!(EffectDigest::from_bytes(*effect.as_bytes()), effect);
        assert_eq!(effect.to_string().parse::<EffectDigest>(), Ok(effect));
    }
    #[test]
    fn incremental_hashing_at_every_boundary() {
        let input: Vec<_> = (0..4097).map(|i| (i % 251) as u8).collect();
        let expected = hash(&input);
        for split in 0..=input.len() {
            let mut hasher = Hasher::new();
            hasher.update(&input[..split]).update(&input[split..]);
            assert_eq!(hasher.finalize(), expected, "split {split}");
        }
    }
    #[test]
    fn hidden_and_observable_stream_keys_do_not_overlap_after_truncation() {
        // This checks the actual 64-bit Philox key width, not just the 256-bit
        // digest. It is a finite collision test, never a secrecy proof.
        let mut hidden = std::collections::BTreeSet::new();
        for stream in 0..1_000_000_u64 {
            let key = derive_key("franken_pipelines.hidden.v1", &stream.to_le_bytes());
            hidden.insert(u64::from_le_bytes(key[..8].try_into().unwrap()));
        }
        for stream in 0..1_000_000_u64 {
            let key = derive_key("franken_pipelines.observable.v1", &stream.to_le_bytes());
            assert!(
                !hidden.contains(&u64::from_le_bytes(key[..8].try_into().unwrap())),
                "stream {stream}"
            );
        }
    }
}
