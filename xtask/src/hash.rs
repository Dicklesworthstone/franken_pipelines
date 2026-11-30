#![forbid(unsafe_code)]

//! Shared std-only cryptographic hashes (BLAKE3 and SHA-256) and digest format validators
//! for all `xtask` subcommands (`fpl-nbol`, §42.3 budget discipline).

const HEX: &[u8; 16] = b"0123456789abcdef";

fn encode_hex32(bytes: [u8; 32]) -> String {
    let mut out = String::with_capacity(64);
    for b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

fn is_lower_hex_64(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

pub fn is_valid_blake3_digest(s: &str) -> bool {
    s.strip_prefix("blake3:").is_some_and(is_lower_hex_64)
}

pub fn is_valid_sha256_digest(s: &str) -> bool {
    s.strip_prefix("sha256:").is_some_and(is_lower_hex_64)
}

// ============================================================================
// Pure-Rust std-only BLAKE3 (official spec, single-threaded Merkle tree)
// ============================================================================

pub mod blake3 {
    use super::encode_hex32;

    const IV: [u32; 8] = [
        0x6A09_E667, 0xBB67_AE85, 0x3C6E_F372, 0xA54F_F53A,
        0x510E_527F, 0x9B05_688C, 0x1F83_D9AB, 0x5BE0_CD19,
    ];
    const MSG_PERMUTATION: [usize; 16] =
        [2, 6, 3, 10, 7, 0, 4, 13, 1, 11, 12, 5, 9, 14, 15, 8];
    const BLOCK_LEN: usize = 64;
    const CHUNK_LEN: usize = 1024;
    const CHUNK_START: u32 = 1 << 0;
    const CHUNK_END: u32 = 1 << 1;
    const PARENT: u32 = 1 << 2;
    const ROOT: u32 = 1 << 3;

    #[inline]
    fn g(s: &mut [u32; 16], a: usize, b: usize, c: usize, d: usize, mx: u32, my: u32) {
        s[a] = s[a].wrapping_add(s[b]).wrapping_add(mx);
        s[d] = (s[d] ^ s[a]).rotate_right(16);
        s[c] = s[c].wrapping_add(s[d]);
        s[b] = (s[b] ^ s[c]).rotate_right(12);
        s[a] = s[a].wrapping_add(s[b]).wrapping_add(my);
        s[d] = (s[d] ^ s[a]).rotate_right(8);
        s[c] = s[c].wrapping_add(s[d]);
        s[b] = (s[b] ^ s[c]).rotate_right(7);
    }

    fn compress(cv: &[u32; 8], block_words: &[u32; 16], counter: u64, block_len: u32, flags: u32) -> [u32; 16] {
        let mut s = [
            cv[0], cv[1], cv[2], cv[3], cv[4], cv[5], cv[6], cv[7],
            IV[0], IV[1], IV[2], IV[3],
            counter as u32, (counter >> 32) as u32, block_len, flags,
        ];
        let mut m = *block_words;
        for r in 0..7 {
            g(&mut s, 0, 4, 8, 12, m[0], m[1]);
            g(&mut s, 1, 5, 9, 13, m[2], m[3]);
            g(&mut s, 2, 6, 10, 14, m[4], m[5]);
            g(&mut s, 3, 7, 11, 15, m[6], m[7]);
            g(&mut s, 0, 5, 10, 15, m[8], m[9]);
            g(&mut s, 1, 6, 11, 12, m[10], m[11]);
            g(&mut s, 2, 7, 8, 13, m[12], m[13]);
            g(&mut s, 3, 4, 9, 14, m[14], m[15]);
            if r < 6 {
                let mut next = [0u32; 16];
                for (i, &src) in MSG_PERMUTATION.iter().enumerate() {
                    next[i] = m[src];
                }
                m = next;
            }
        }
        for i in 0..8 {
            s[i] ^= s[i + 8];
            s[i + 8] ^= cv[i];
        }
        s
    }

    fn first8(out: [u32; 16]) -> [u32; 8] {
        [out[0], out[1], out[2], out[3], out[4], out[5], out[6], out[7]]
    }

    fn words_le(bytes: &[u8; BLOCK_LEN]) -> [u32; 16] {
        let mut words = [0u32; 16];
        for (w, ch) in words.iter_mut().zip(bytes.chunks_exact(4)) {
            *w = u32::from_le_bytes([ch[0], ch[1], ch[2], ch[3]]);
        }
        words
    }

    struct Output {
        cv: [u32; 8],
        words: [u32; 16],
        counter: u64,
        block_len: u32,
        flags: u32,
    }

    impl Output {
        fn chaining_value(&self) -> [u32; 8] {
            first8(compress(&self.cv, &self.words, self.counter, self.block_len, self.flags))
        }

        fn root_bytes(&self) -> [u8; 32] {
            let w = compress(&self.cv, &self.words, 0, self.block_len, self.flags | ROOT);
            let mut out = [0u8; 32];
            for (i, word) in w[..8].iter().enumerate() {
                out[i * 4..i * 4 + 4].copy_from_slice(&word.to_le_bytes());
            }
            out
        }
    }

    fn parent_output(left: [u32; 8], right: [u32; 8]) -> Output {
        let mut words = [0u32; 16];
        words[..8].copy_from_slice(&left);
        words[8..].copy_from_slice(&right);
        Output { cv: IV, words, counter: 0, block_len: BLOCK_LEN as u32, flags: PARENT }
    }

    fn chunk_output(chunk: &[u8], counter: u64) -> Output {
        let mut cv = IV;
        let mut pos = 0usize;
        let mut blocks = 0u32;
        while chunk.len().saturating_sub(pos) > BLOCK_LEN {
            let mut blk = [0u8; BLOCK_LEN];
            blk.copy_from_slice(&chunk[pos..pos + BLOCK_LEN]);
            let fl = if blocks == 0 { CHUNK_START } else { 0 };
            cv = first8(compress(&cv, &words_le(&blk), counter, BLOCK_LEN as u32, fl));
            blocks += 1;
            pos += BLOCK_LEN;
        }
        let rem = &chunk[pos..];
        let mut blk = [0u8; BLOCK_LEN];
        blk[..rem.len()].copy_from_slice(rem);
        let fl = (if blocks == 0 { CHUNK_START } else { 0 }) | CHUNK_END;
        Output { cv, words: words_le(&blk), counter, block_len: rem.len() as u32, flags: fl }
    }

    pub fn hash(input: &[u8]) -> [u8; 32] {
        let mut stack: Vec<[u32; 8]> = Vec::new();
        let mut pos = 0usize;
        let mut counter = 0u64;
        while input.len().saturating_sub(pos) > CHUNK_LEN {
            let mut cv = chunk_output(&input[pos..pos + CHUNK_LEN], counter).chaining_value();
            counter += 1;
            let mut tc = counter;
            while (tc & 1) == 0 {
                if let Some(left) = stack.pop() {
                    cv = parent_output(left, cv).chaining_value();
                }
                tc >>= 1;
            }
            stack.push(cv);
            pos += CHUNK_LEN;
        }
        let mut out = chunk_output(&input[pos..], counter);
        while let Some(left) = stack.pop() {
            out = parent_output(left, out.chaining_value());
        }
        out.root_bytes()
    }

    pub fn hex_digest(input: &[u8]) -> String {
        encode_hex32(hash(input))
    }

    pub fn prefixed_digest(input: &[u8]) -> String {
        format!("blake3:{}", hex_digest(input))
    }
}

// ============================================================================
// Pure-Rust std-only SHA-256 (FIPS 180-4)
// ============================================================================

pub mod sha256 {
    use super::encode_hex32;

    const H0: [u32; 8] = [
        0x6a09_e667, 0xbb67_ae85, 0x3c6e_f372, 0xa54f_f53a,
        0x510e_527f, 0x9b05_688c, 0x1f83_d9ab, 0x5be0_cd19,
    ];
    const K: [u32; 64] = [
        0x428a_2f98, 0x7137_4491, 0xb5c0_fbcf, 0xe9b5_dba5, 0x3956_c25b, 0x59f1_11f1, 0x923f_82a4, 0xab1c_5ed5,
        0xd807_aa98, 0x1283_5b01, 0x2431_85be, 0x550c_7dc3, 0x72be_5d74, 0x80de_b1fe, 0x9bdc_06a7, 0xc19b_f174,
        0xe49b_69c1, 0xefbe_4786, 0x0fc1_9dc6, 0x240c_a1cc, 0x2de9_2c6f, 0x4a74_84aa, 0x5cb0_a9dc, 0x76f9_88da,
        0x983e_5152, 0xa831_c66d, 0xb003_27c8, 0xbf59_7fc7, 0xc6e0_0bf3, 0xd5a7_9147, 0x06ca_6351, 0x1429_2967,
        0x27b7_0a85, 0x2e1b_2138, 0x4d2c_6dfc, 0x5338_0d13, 0x650a_7354, 0x766a_0abb, 0x81c2_c92e, 0x9272_2c85,
        0xa2bf_e8a1, 0xa81a_664b, 0xc24b_8b70, 0xc76c_51a3, 0xd192_e819, 0xd699_0624, 0xf40e_3585, 0x106a_a070,
        0x19a4_c116, 0x1e37_6c08, 0x2748_774c, 0x34b0_bcb5, 0x391c_0cb3, 0x4ed8_aa4a, 0x5b9c_ca4f, 0x682e_6ff3,
        0x748f_82ee, 0x78a5_636f, 0x84c8_7814, 0x8cc7_0208, 0x90be_fffa, 0xa450_6ceb, 0xbef9_a3f7, 0xc671_78f2,
    ];

    fn compress(state: &mut [u32; 8], block: &[u8; 64]) {
        let mut w = [0u32; 64];
        for (i, ch) in block.chunks_exact(4).enumerate() {
            w[i] = u32::from_be_bytes([ch[0], ch[1], ch[2], ch[3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = *state;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = h.wrapping_add(s1).wrapping_add(ch).wrapping_add(K[i]).wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            h = g; g = f; f = e; e = d.wrapping_add(t1);
            d = c; c = b; b = a; a = t1.wrapping_add(t2);
        }
        for (slot, delta) in state.iter_mut().zip([a, b, c, d, e, f, g, h]) {
            *slot = slot.wrapping_add(delta);
        }
    }

    pub fn hash(data: &[u8]) -> [u8; 32] {
        let mut state = H0;
        let bit_len = (data.len() as u64).wrapping_mul(8);
        let mut chunks = data.chunks_exact(64);
        for chunk in &mut chunks {
            let mut block = [0u8; 64];
            block.copy_from_slice(chunk);
            compress(&mut state, &block);
        }
        let rem = chunks.remainder();
        let mut pad = [0u8; 64];
        pad[..rem.len()].copy_from_slice(rem);
        pad[rem.len()] = 0x80;
        if rem.len() >= 56 {
            compress(&mut state, &pad);
            pad = [0u8; 64];
        }
        pad[56..64].copy_from_slice(&bit_len.to_be_bytes());
        compress(&mut state, &pad);
        let mut out = [0u8; 32];
        for (i, word) in state.iter().enumerate() {
            out[i * 4..i * 4 + 4].copy_from_slice(&word.to_be_bytes());
        }
        out
    }

    pub fn hex_digest(data: &[u8]) -> String {
        encode_hex32(hash(data))
    }

    pub fn prefixed_digest(data: &[u8]) -> String {
        format!("sha256:{}", hex_digest(data))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blake3_official_reference_vectors() {
        assert_eq!(
            blake3::hex_digest(b"abc"),
            "6437b3ac38465133ffb63b75273a8db548c558465d79db03fd359c6cd5bd9d85"
        );
        let vectors: &[(usize, &str)] = &[
            (0, "af1349b9f5f9a1a6a0404dea36dcc9499bcb25c9adc112b7cc9a93cae41f3262"),
            (1, "2d3adedff11b61f14c886e35afa036736dcd87a74d27b5c1510225d0f592e213"),
            (63, "e9bc37a594daad83be9470df7f7b3798297c3d834ce80ba85d6e207627b7db7b"),
            (64, "4eed7141ea4a5cd4b788606bd23f46e212af9cacebacdc7d1f4c6dc7f2511b98"),
            (65, "de1e5fa0be70df6d2be8fffd0e99ceaa8eb6e8c93a63f2d8d1c30ecb6b263dee"),
            (1024, "42214739f095a406f3fc83deb889744ac00df831c10daa55189b5d121c855af7"),
            (1025, "d00278ae47eb27b34faecf67b4fe263f82d5412916c1ffd97c8cb7fb814b8444"),
            (2048, "e776b6028c7cd22a4d0ba182a8bf62205d2ef576467e838ed6f2529b85fba24a"),
            (2049, "5f4d72f40d7a5f82b15ca2b2e44b1de3c2ef86c426c95c1af0b6879522563030"),
            (4096, "015094013f57a5277b59d8475c0501042c0b642e531b0a1c8f58d2163229e969"),
            (5000, "ee78d92070de3df1c57c37002abf0a6b1a6589acdeef4d8ffac7cf3d9e8f2836"),
            (10240, "dccc225642830d32489c56d1e65478fb790324dc9ebbcc0de9aaa64944e6fe7e"),
        ];
        for &(len, expected) in vectors {
            let data: Vec<u8> = (0..len).map(|i| (i % 251) as u8).collect();
            assert_eq!(blake3::hex_digest(&data), expected, "BLAKE3 mismatch at len {len}");
        }
        assert!(is_valid_blake3_digest(&blake3::prefixed_digest(b"abc")));
        assert!(!is_valid_blake3_digest("sha256:6437b3ac38465133ffb63b75273a8db548c558465d79db03fd359c6cd5bd9d85"));
    }

    #[test]
    fn sha256_nist_reference_vectors() {
        assert_eq!(
            sha256::hex_digest(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256::hex_digest(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            sha256::hex_digest(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
        assert_eq!(
            sha256::hex_digest(&[b'a'; 55]),
            "9f4390f8d30c2dd92ec9f095b65e2b9ae9b0a925a5258e241c9f1e910f734318"
        );
        assert_eq!(
            sha256::hex_digest(&[b'a'; 56]),
            "b35439a4ac6f0948b6d6f9e3c6af0f5f590ce20f1bde7090ef7970686ec6738a"
        );
        assert_eq!(
            sha256::hex_digest(&[b'a'; 64]),
            "ffe054fe7ae0cb6dc65c3af9b61d5209f439851db43d0ba5997337df154668eb"
        );
        let seq: Vec<u8> = (0..1025).map(|i| (i % 251) as u8).collect();
        assert_eq!(
            sha256::hex_digest(&seq),
            "bc0b6b10b89b9487a12fda2a8cc13194e7091c217aabf8b92846274026f4bcd0"
        );
        assert!(is_valid_sha256_digest(&sha256::prefixed_digest(b"abc")));
        assert!(!is_valid_sha256_digest("blake3:ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"));
    }
}
