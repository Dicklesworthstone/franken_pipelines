//! SHA-256 of immutable source bytes and exact text spans (BD-053/115).
//!
//! This is the source-format SHA-256 required by `RawObject` provenance, not the
//! workspace's BLAKE3 identity boundary. The algorithm follows FIPS 180-4,
//! sections 5.1.1, 5.3.3 and 6.2:
//! <https://nvlpubs.nist.gov/nistpubs/FIPS/NIST.FIPS.180-4.pdf>.
//! Processing borrows complete blocks and needs only fixed-size tail buffers;
//! it never copies or allocates a second source document. Incremental updates
//! enforce SHA-256's less-than-2^64-bit message-length limit before changing state.

use crate::determinism::{ClassifiedOutput, OutputClass};
use std::fmt;

const INITIAL_STATE: [u32; 8] = [
    0x6a09_e667, 0xbb67_ae85, 0x3c6e_f372, 0xa54f_f53a, 0x510e_527f, 0x9b05_688c, 0x1f83_d9ab,
    0x5be0_cd19,
];

const ROUND_CONSTANTS: [u32; 64] = [
    0x428a_2f98, 0x7137_4491, 0xb5c0_fbcf, 0xe9b5_dba5, 0x3956_c25b, 0x59f1_11f1, 0x923f_82a4,
    0xab1c_5ed5, 0xd807_aa98, 0x1283_5b01, 0x2431_85be, 0x550c_7dc3, 0x72be_5d74, 0x80de_b1fe,
    0x9bdc_06a7, 0xc19b_f174, 0xe49b_69c1, 0xefbe_4786, 0x0fc1_9dc6, 0x240c_a1cc, 0x2de9_2c6f,
    0x4a74_84aa, 0x5cb0_a9dc, 0x76f9_88da, 0x983e_5152, 0xa831_c66d, 0xb003_27c8, 0xbf59_7fc7,
    0xc6e0_0bf3, 0xd5a7_9147, 0x06ca_6351, 0x1429_2967, 0x27b7_0a85, 0x2e1b_2138, 0x4d2c_6dfc,
    0x5338_0d13, 0x650a_7354, 0x766a_0abb, 0x81c2_c92e, 0x9272_2c85, 0xa2bf_e8a1, 0xa81a_664b,
    0xc24b_8b70, 0xc76c_51a3, 0xd192_e819, 0xd699_0624, 0xf40e_3585, 0x106a_a070, 0x19a4_c116,
    0x1e37_6c08, 0x2748_774c, 0x34b0_bcb5, 0x391c_0cb3, 0x4ed8_aa4a, 0x5b9c_ca4f, 0x682e_6ff3,
    0x748f_82ee, 0x78a5_636f, 0x84c8_7814, 0x8cc7_0208, 0x90be_fffa, 0xa450_6ceb, 0xbef9_a3f7,
    0xc671_78f2,
];

/// An update would exceed the message-length domain defined by FIPS 180-4.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Sha256LengthError;

impl fmt::Display for Sha256LengthError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SHA-256 messages must contain fewer than 2^64 bits")
    }
}

impl std::error::Error for Sha256LengthError {}

impl ClassifiedOutput for Sha256LengthError {
    const OUTPUT_CLASS: OutputClass = OutputClass::Exact;
}

/// Incremental SHA-256 over exact source bytes with constant working storage.
///
/// Complete input blocks are borrowed; only an unfinished block is retained.
/// `finalize` snapshots the state, so repeated finalization and later updates
/// are well-defined. An oversized update refuses without changing the state.
#[derive(Clone)]
pub struct Sha256Hasher {
    state: [u32; 8],
    tail: [u8; 64],
    tail_len: usize,
    byte_len: u64,
}

impl Sha256Hasher {
    /// Largest byte-aligned message whose bit length fits the SHA-256 trailer.
    pub const MAX_MESSAGE_BYTES: u64 = u64::MAX / 8;

    pub const fn new() -> Self {
        Self { state: INITIAL_STATE, tail: [0; 64], tail_len: 0, byte_len: 0 }
    }

    pub fn update(&mut self, mut bytes: &[u8]) -> Result<&mut Self, Sha256LengthError> {
        let added = u64::try_from(bytes.len()).map_err(|_| Sha256LengthError)?;
        let new_len = self.byte_len.checked_add(added)
            .filter(|&length| length <= Self::MAX_MESSAGE_BYTES)
            .ok_or(Sha256LengthError)?;
        self.byte_len = new_len;

        if self.tail_len != 0 {
            let take = (64 - self.tail_len).min(bytes.len());
            self.tail[self.tail_len..self.tail_len + take].copy_from_slice(&bytes[..take]);
            self.tail_len += take;
            bytes = &bytes[take..];
            if self.tail_len < 64 {
                return Ok(self);
            }
            compress(&mut self.state, &self.tail);
            self.tail_len = 0;
        }

        let (blocks, remainder) = bytes.as_chunks::<64>();
        for block in blocks {
            compress(&mut self.state, block);
        }
        self.tail[..remainder.len()].copy_from_slice(remainder);
        self.tail_len = remainder.len();
        Ok(self)
    }

    pub fn finalize(&self) -> [u8; 32] {
        let mut state = self.state;
        let mut tail = [0u8; 128];
        tail[..self.tail_len].copy_from_slice(&self.tail[..self.tail_len]);
        tail[self.tail_len] = 0x80;
        let padded_len = if self.tail_len < 56 { 64 } else { 128 };
        let bit_len = self.byte_len * 8;
        tail[padded_len - 8..padded_len].copy_from_slice(&bit_len.to_be_bytes());
        for block in tail[..padded_len].as_chunks::<64>().0 {
            compress(&mut state, block);
        }
        let mut digest = [0; 32];
        for (output, word) in digest.as_chunks_mut::<4>().0.iter_mut().zip(state) {
            *output = word.to_be_bytes();
        }
        digest
    }
}

impl Default for Sha256Hasher {
    fn default() -> Self {
        Self::new()
    }
}

/// Hash exact bytes; callers retain the original bytes separately for replay.
///
/// This function neither normalizes text nor interprets XML or taxonomy URIs.
/// The input must fit SHA-256's message-length domain; incremental callers can
/// use `Sha256Hasher::update` to receive a typed length refusal.
pub fn sha256_bytes(bytes: &[u8]) -> [u8; 32] {
    let mut hasher = Sha256Hasher::new();
    hasher.update(bytes).expect("source bytes exceed SHA-256 message-length domain");
    hasher.finalize()
}

fn compress(state: &mut [u32; 8], block: &[u8; 64]) {
    let mut schedule = [0u32; 64];
    for (word, bytes) in schedule.iter_mut().zip(block.as_chunks::<4>().0) {
        *word = u32::from_be_bytes(*bytes);
    }
    for i in 16..64 {
        let small_sigma0 = schedule[i - 15].rotate_right(7)
            ^ schedule[i - 15].rotate_right(18)
            ^ (schedule[i - 15] >> 3);
        let small_sigma1 = schedule[i - 2].rotate_right(17)
            ^ schedule[i - 2].rotate_right(19)
            ^ (schedule[i - 2] >> 10);
        schedule[i] = schedule[i - 16]
            .wrapping_add(small_sigma0)
            .wrapping_add(schedule[i - 7])
            .wrapping_add(small_sigma1);
    }
    let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = *state;
    for (constant, word) in ROUND_CONSTANTS.into_iter().zip(schedule) {
        let big_sigma1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
        let choose = (e & f) ^ ((!e) & g);
        let t1 = h
            .wrapping_add(big_sigma1)
            .wrapping_add(choose)
            .wrapping_add(constant)
            .wrapping_add(word);
        let big_sigma0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
        let majority = (a & b) ^ (a & c) ^ (b & c);
        let t2 = big_sigma0.wrapping_add(majority);
        h = g;
        g = f;
        f = e;
        e = d.wrapping_add(t1);
        d = c;
        c = b;
        b = a;
        a = t1.wrapping_add(t2);
    }
    for (word, addition) in state.iter_mut().zip([a, b, c, d, e, f, g, h]) {
        *word = word.wrapping_add(addition);
    }
}

#[cfg(test)]
mod tests {
    use super::{Sha256Hasher, Sha256LengthError, sha256_bytes};

    fn hex(bytes: [u8; 32]) -> String {
        bytes.iter().map(|byte| format!("{byte:02x}")).collect()
    }

    #[test]
    fn published_sha256_known_answers() {
        for (input, expected) in [
            ("", "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"),
            ("abc", "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"),
            (
                "abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq",
                "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1",
            ),
            (
                concat!(
                    "abcdefghbcdefghicdefghijdefghijkefghijklfghijklmghijklmnhijklmnoijklmno",
                    "pjklmnopqklmnopqrlmnopqrsmnopqrstnopqrstu"
                ),
                "cf5b16a778af8380036ce59e7b0492370b249b11e8f07a51afac45037afee9d1",
            ),
        ] {
            assert_eq!(hex(sha256_bytes(input.as_bytes())), expected);
        }
    }

    #[test]
    fn million_byte_published_known_answer() {
        assert_eq!(
            hex(sha256_bytes(&vec![b'a'; 1_000_000])),
            "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0"
        );
        let mut streamed = Sha256Hasher::new();
        for _ in 0..1_000 {
            streamed.update(&[b'a'; 1_000]).unwrap();
        }
        assert_eq!(
            hex(streamed.finalize()),
            "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0"
        );
    }

    #[test]
    fn block_and_padding_boundaries_match_independent_digest_vectors() {
        // Values captured using Python hashlib.sha256, not this implementation.
        for (length, expected) in [
            (1, "6e340b9cffb37a989ca544e6bb780a2c78901d3fb33738768511a30617afa01d"),
            (55, "463eb28e72f82e0a96c0a4cc53690c571281131f672aa229e0d45ae59b598b59"),
            (56, "da2ae4d6b36748f2a318f23e7ab1dfdf45acdc9d049bd80e59de82a60895f562"),
            (63, "29af2686fd53374a36b0846694cc342177e428d1647515f078784d69cdb9e488"),
            (64, "fdeab9acf3710362bd2658cdc9a29e8f9c757fcf9811603a8c447cd1d9151108"),
            (65, "4bfd2c8b6f1eec7a2afeb48b934ee4b2694182027e6d0fc075074f2fabb31781"),
            (119, "da18797ed7c3a777f0847f429724a2d8cd5138e6ed2895c3fa1a6d39d18f7ec6"),
            (120, "f52b23db1fbb6ded89ef42a23ce0c8922c45f25c50b568a93bf1c075420bbb7c"),
            (127, "92ca0fa6651ee2f97b884b7246a562fa71250fedefe5ebf270d31c546bfea976"),
            (128, "471fb943aa23c511f6f72f8d1652d9c880cfa392ad80503120547703e56a2be5"),
            (129, "5099c6a56203f9687f7d33f4bfdf576d31dc91f6b695ecea38b2770c87631135"),
            (1024, "2bce1ba628720664be4b9fdd77aae0678e5f0f3f02fc6ff641ec879094f6a404"),
        ] {
            let input: Vec<u8> = (0..length).map(|index| (index % 251) as u8).collect();
            assert_eq!(hex(sha256_bytes(&input)), expected, "length {length}");
            for split in 0..=length {
                let mut streamed = Sha256Hasher::new();
                streamed.update(&input[..split]).unwrap();
                // Taking a checkpoint digest cannot finalize or consume the state.
                assert_eq!(streamed.finalize(), sha256_bytes(&input[..split]));
                streamed.update(&[]).unwrap();
                streamed.update(&input[split..]).unwrap();
                assert_eq!(hex(streamed.finalize()), expected, "length {length}, split {split}");
            }
            for chunk_size in [1, 3, 7, 55, 56, 63, 64, 65, 127] {
                let mut streamed = Sha256Hasher::default();
                for chunk in input.chunks(chunk_size) {
                    streamed.update(chunk).unwrap();
                    streamed.update(&[]).unwrap();
                }
                assert_eq!(hex(streamed.finalize()), expected, "length {length}, chunk {chunk_size}");
            }
        }
    }

    #[test]
    fn empty_stream_and_cloned_prefix_keep_independent_state() {
        let mut streamed = Sha256Hasher::new();
        assert_eq!(
            hex(streamed.finalize()),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        streamed.update(b"a").unwrap();
        let prefix = streamed.clone();
        streamed.update(b"bc").unwrap();
        assert_eq!(
            hex(streamed.finalize()),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            hex(prefix.finalize()),
            "ca978112ca1bbdcafac231b39a23dc4da786eff8147c4e72b9807785afee48bb"
        );
    }

    #[test]
    fn oversized_update_refuses_atomically_instead_of_wrapping_the_length() {
        // Inspect the boundary counter directly; allocating a 2 EiB message is
        // unnecessary to prove that an overlong append cannot wrap or mutate it.
        let mut streamed = Sha256Hasher::new();
        streamed.byte_len = Sha256Hasher::MAX_MESSAGE_BYTES - 1;
        streamed.tail_len = (streamed.byte_len % 64) as usize;
        streamed.update(&[7]).expect("last supported byte");
        assert_eq!(streamed.byte_len, Sha256Hasher::MAX_MESSAGE_BYTES);
        let before = streamed.clone();
        assert!(matches!(streamed.update(&[8]), Err(Sha256LengthError)));
        assert_eq!(streamed.byte_len, before.byte_len);
        assert_eq!(streamed.tail, before.tail);
        assert_eq!(streamed.tail_len, before.tail_len);
        assert_eq!(streamed.state, before.state);
        streamed.update(&[]).expect("empty append remains allowed");
        assert_eq!(streamed.finalize(), before.finalize());
    }
}
