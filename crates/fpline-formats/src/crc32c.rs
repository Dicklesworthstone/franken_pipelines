//! Pure-Rust Castagnoli CRC32C (RFC 3720 / iSCSI polynomial `0x82F63B78`).
//!
//! Implemented in-house with `#![forbid(unsafe_code)]` and zero external
//! dependencies so `fpline-formats` depends solely on `fpline-core` (§42.3, L-1).
//! Verified against the standard RFC 3720 check value (`b"123456789"` -> `0xE3069283`)
//! and published Appendix B.4 test vectors.

use fpline_core::class::{ClassifiedOutput, FieldClass, OutputClass, OutputSchema};

/// Reversed Castagnoli CRC32C polynomial (`0x1EDC6F41` bit-reversed).
pub const CRC32C_POLY_REVERSED: u32 = 0x82F6_3B78;

/// Standard RFC 3720 / iSCSI check value for ASCII `b"123456789"`.
pub const CRC32C_CHECK_VALUE: u32 = 0xE306_9283;

/// Compile-time 256-entry Castagnoli lookup table.
const fn build_table() -> [u32; 256] {
    let mut table = [0u32; 256];
    let mut i = 0usize;
    while i < 256 {
        let mut crc = i as u32;
        let mut bit = 0;
        while bit < 8 {
            if (crc & 1) != 0 {
                crc = (crc >> 1) ^ CRC32C_POLY_REVERSED;
            } else {
                crc >>= 1;
            }
            bit += 1;
        }
        table[i] = crc;
        i += 1;
    }
    table
}

const CRC32C_TABLE: [u32; 256] = build_table();

/// Classified 32-bit Castagnoli CRC32C checksum (`Exact`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Crc32c(pub u32);

impl Crc32c {
    /// Returns the raw `u32` checksum value.
    #[must_use]
    pub const fn as_u32(self) -> u32 {
        self.0
    }

    /// Encodes as 4 little-endian bytes.
    #[must_use]
    pub const fn to_le_bytes(self) -> [u8; 4] {
        self.0.to_le_bytes()
    }
}

impl ClassifiedOutput for Crc32c {
    fn output_schema() -> OutputSchema {
        OutputSchema {
            type_name: "fpline_formats::crc32c::Crc32c",
            authoritative: true,
            fields: vec![FieldClass::classified("value", OutputClass::Exact)],
        }
    }
}

/// Incremental Castagnoli CRC32C hasher.
#[derive(Debug, Clone)]
pub struct Crc32cHasher {
    state: u32,
}

impl Default for Crc32cHasher {
    fn default() -> Self {
        Self::new()
    }
}

impl Crc32cHasher {
    /// Creates a new CRC32C hasher initialized to `0xFFFF_FFFF`.
    #[must_use]
    pub const fn new() -> Self {
        Self { state: 0xFFFF_FFFF }
    }

    /// Feeds bytes into the running CRC32C state.
    pub fn update(&mut self, bytes: &[u8]) -> &mut Self {
        let mut crc = self.state;
        for &b in bytes {
            let idx = ((crc ^ u32::from(b)) & 0xFF) as usize;
            crc = (crc >> 8) ^ CRC32C_TABLE[idx];
        }
        self.state = crc;
        self
    }

    /// Finalizes and returns the inverted 32-bit CRC32C value.
    #[must_use]
    pub const fn finalize(&self) -> u32 {
        !self.state
    }

    /// Finalizes and returns a classified [`Crc32c`] wrapper.
    #[must_use]
    pub const fn finalize_typed(&self) -> Crc32c {
        Crc32c(self.finalize())
    }
}

/// Computes the Castagnoli CRC32C checksum over `data` in one shot.
#[must_use]
pub fn crc32c(data: &[u8]) -> u32 {
    let mut h = Crc32cHasher::new();
    h.update(data);
    h.finalize()
}
