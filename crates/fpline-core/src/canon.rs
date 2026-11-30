//! Canonical float encoding and deterministic map serialization (§43.4).
//!
//! - Rejects `NaN` and `-0.0` with typed [`FloatCanonError`].
//! - Accepts `+0.0` (`0x0000_0000_0000_0000`) and preserves IEEE-754 subnormals
//!   (such as `5e-324 = f64::from_bits(1)`) without flush-to-zero.
//! - Serializes `BTreeMap` outputs in canonical sorted key order (never iterating `HashMap`).

use core::cmp::Ordering;
use core::fmt;
use std::collections::BTreeMap;

use crate::class::{ClassifiedOutput, FieldClass, OutputClass, OutputSchema};

/// IEEE-754 bit pattern of `-0.0_f64`.
pub const NEG_ZERO_BITS: u64 = (-0.0_f64).to_bits();

/// IEEE-754 bit pattern of `+0.0_f64`.
pub const POS_ZERO_BITS: u64 = 0x0000_0000_0000_0000;

/// Smallest positive IEEE-754 subnormal `f64` (`5e-324`, bit pattern `0x0000_0000_0000_0001`).
pub const MIN_POSITIVE_SUBNORMAL_F64: f64 = f64::from_bits(1);

/// Typed error for canonical float validation and kernel NaN rejection (§43.4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FloatCanonError {
    /// IEEE-754 NaN is forbidden in kernels and canonical encodings.
    Nan,
    /// Negative zero (`-0.0`) is forbidden in canonical encodings.
    NegativeZero,
}

impl fmt::Display for FloatCanonError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Nan => f.write_str("canonical float rejected: IEEE-754 NaN is forbidden (§43.4)"),
            Self::NegativeZero => {
                f.write_str("canonical float rejected: negative zero (-0.0) is forbidden (§43.4)")
            }
        }
    }
}

impl std::error::Error for FloatCanonError {}

/// Rejects NaN inside a kernel boundary (§43.4: a NaN inside a kernel is a refusal, never an output).
#[inline]
pub fn reject_kernel_nan(value: f64) -> Result<f64, FloatCanonError> {
    if value.is_nan() {
        Err(FloatCanonError::Nan)
    } else {
        Ok(value)
    }
}

/// Canonical IEEE-754 `f64` wrapper guaranteeing non-NaN and non-`-0.0` bit patterns.
#[derive(Debug, Clone, Copy)]
pub struct CanonicalF64(f64);

impl CanonicalF64 {
    /// Validates and wraps `value`, rejecting `NaN` and `-0.0` while keeping `+0.0`
    /// and all subnormals bit-exact (no flush-to-zero).
    pub fn new(value: f64) -> Result<Self, FloatCanonError> {
        if value.is_nan() {
            return Err(FloatCanonError::Nan);
        }
        if value.to_bits() == NEG_ZERO_BITS {
            return Err(FloatCanonError::NegativeZero);
        }
        Ok(Self(value))
    }

    /// Returns the underlying validated `f64`.
    #[must_use]
    pub const fn value(self) -> f64 {
        self.0
    }

    /// Returns the canonical IEEE-754 `u64` bit representation.
    #[must_use]
    pub const fn to_bits(self) -> u64 {
        self.0.to_bits()
    }

    /// Encodes as canonical 8-byte little-endian IEEE-754 bytes.
    #[must_use]
    pub const fn to_le_bytes(self) -> [u8; 8] {
        self.0.to_bits().to_le_bytes()
    }

    /// Decodes from canonical 8-byte little-endian IEEE-754 bytes, rejecting NaN and `-0.0`.
    pub fn from_le_bytes(bytes: [u8; 8]) -> Result<Self, FloatCanonError> {
        Self::new(f64::from_bits(u64::from_le_bytes(bytes)))
    }
}

impl PartialEq for CanonicalF64 {
    fn eq(&self, other: &Self) -> bool {
        self.to_bits() == other.to_bits()
    }
}

impl Eq for CanonicalF64 {}

impl PartialOrd for CanonicalF64 {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for CanonicalF64 {
    fn cmp(&self, other: &Self) -> Ordering {
        self.0.total_cmp(&other.0)
    }
}

impl core::hash::Hash for CanonicalF64 {
    fn hash<H: core::hash::Hasher>(&self, state: &mut H) {
        self.to_bits().hash(state);
    }
}

impl ClassifiedOutput for CanonicalF64 {
    fn output_schema() -> OutputSchema {
        OutputSchema {
            type_name: "fpline_core::canon::CanonicalF64",
            authoritative: true,
            fields: vec![FieldClass::classified("bits", OutputClass::BitwisePortable)],
        }
    }
}

/// Encodes a `BTreeMap` into deterministic length-prefixed little-endian bytes.
///
/// Format: `u64_le(entry_count)` followed by each `(u64_le(key_len), key_bytes, u64_le(val_len), val_bytes)`
/// in ascending `BTreeMap` key order, independent of insertion order (§43.4).
#[must_use]
pub fn encode_canonical_map<K: AsRef<[u8]>, V: AsRef<[u8]>>(map: &BTreeMap<K, V>) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&(map.len() as u64).to_le_bytes());
    for (k, v) in map {
        let kb = k.as_ref();
        let vb = v.as_ref();
        out.extend_from_slice(&(kb.len() as u64).to_le_bytes());
        out.extend_from_slice(kb);
        out.extend_from_slice(&(vb.len() as u64).to_le_bytes());
        out.extend_from_slice(vb);
    }
    out
}
