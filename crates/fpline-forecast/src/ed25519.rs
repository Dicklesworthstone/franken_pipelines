//! Pure-Rust `#![forbid(unsafe_code)]` RFC 8032 Ed25519 signature verifier and pinned
//! [`ReceiptSignatureVerifier`] (`BD-038`, `BD-095`, `GATE-CORE-12`).
//!
//! Zero external crypto crate dependencies (workspace rule L-1). Implements FIPS 180-4 SHA-512,
//! GF(2^255 - 19) arithmetic, Edwards25519 extended-coordinate group operations, strict canonical
//! RFC 8032 §5.1.7 verification (rejecting non-canonical `y >= p`, non-canonical `S >= L`,
//! off-curve encodings, and small-order public keys), and deterministic signing for test fixtures.

use std::collections::BTreeMap;

use fpline_core::Digest;
use fpline_core::hash::hash;

use crate::receipt_verify::ReceiptSignatureVerifier;

// ============================================================================
// 1. FIPS 180-4 SHA-512
// ============================================================================

const SHA512_IV: [u64; 8] = [
    0x6a09e667f3bcc908, 0xbb67ae8584caa73b, 0x3c6ef372fe94f82b, 0xa54ff53a5f1d36f1,
    0x510e527fade682d1, 0x9b05688c2b3e6c1f, 0x1f83d9abfb41bd6b, 0x5be0cd19137e2179,
];

const SHA512_K: [u64; 80] = [
    0x428a2f98d728ae22, 0x7137449123ef65cd, 0xb5c0fbcfec4d3b2f, 0xe9b5dba58189dbbc,
    0x3956c25bf348b538, 0x59f111f1b605d019, 0x923f82a4af194f9b, 0xab1c5ed5da6d8118,
    0xd807aa98a3030242, 0x12835b0145706fbe, 0x243185be4ee4b28c, 0x550c7dc3d5ffb4e2,
    0x72be5d74f27b896f, 0x80deb1fe3b1696b1, 0x9bdc06a725c71235, 0xc19bf174cf692694,
    0xe49b69c19ef14ad2, 0xefbe4786384f25e3, 0x0fc19dc68b8cd5b5, 0x240ca1cc77ac9c65,
    0x2de92c6f592b0275, 0x4a7484aa6ea6e483, 0x5cb0a9dcbd41fbd4, 0x76f988da831153b5,
    0x983e5152ee66dfab, 0xa831c66d2db43210, 0xb00327c898fb213f, 0xbf597fc7beef0ee4,
    0xc6e00bf33da88fc2, 0xd5a79147930aa725, 0x06ca6351e003826f, 0x142929670a0e6e70,
    0x27b70a8546d22ffc, 0x2e1b21385c26c926, 0x4d2c6dfc5ac42aed, 0x53380d139d95b3df,
    0x650a73548baf63de, 0x766a0abb3c77b2a8, 0x81c2c92e47edaee6, 0x92722c851482353b,
    0xa2bfe8a14cf10364, 0xa81a664bbc423001, 0xc24b8b70d0f89791, 0xc76c51a30654be30,
    0xd192e819d6ef5218, 0xd69906245565a910, 0xf40e35855771202a, 0x106aa07032bbd1b8,
    0x19a4c116b8d2d0c8, 0x1e376c085141ab53, 0x2748774cdf8eeb99, 0x34b0bcb5e19b48a8,
    0x391c0cb3c5c95a63, 0x4ed8aa4ae3418acb, 0x5b9cca4f7763e373, 0x682e6ff3d6b2b8a3,
    0x748f82ee5defb2fc, 0x78a5636f43172f60, 0x84c87814a1f0ab72, 0x8cc702081a6439ec,
    0x90befffa23631e28, 0xa4506cebde82bde9, 0xbef9a3f7b2c67915, 0xc67178f2e372532b,
    0xca273eceea26619c, 0xd186b8c721c0c207, 0xeada7dd6cde0eb1e, 0xf57d4f7fee6ed178,
    0x06f067aa72176fba, 0x0a637dc5a2c898a6, 0x113f9804bef90dae, 0x1b710b35131c471b,
    0x28db77f523047d84, 0x32caab7b40c72493, 0x3c9ebe0a15c9bebc, 0x431d67c49c100d4c,
    0x4cc5d4becb3e42b6, 0x597f299cfc657e2a, 0x5fcb6fab3ad6faec, 0x6c44198c4a475817,
];

fn sha512_compress(state: &mut [u64; 8], block: &[u8; 128]) {
    let mut w = [0u64; 80];
    for i in 0..16 {
        let j = i * 8;
        w[i] = u64::from_be_bytes([
            block[j], block[j + 1], block[j + 2], block[j + 3],
            block[j + 4], block[j + 5], block[j + 6], block[j + 7],
        ]);
    }
    for i in 16..80 {
        let s0 = w[i - 15].rotate_right(1) ^ w[i - 15].rotate_right(8) ^ (w[i - 15] >> 7);
        let s1 = w[i - 2].rotate_right(19) ^ w[i - 2].rotate_right(61) ^ (w[i - 2] >> 6);
        w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
    }
    let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = *state;
    for i in 0..80 {
        let s1 = e.rotate_right(14) ^ e.rotate_right(18) ^ e.rotate_right(41);
        let ch = (e & f) ^ ((!e) & g);
        let t1 = h.wrapping_add(s1).wrapping_add(ch).wrapping_add(SHA512_K[i]).wrapping_add(w[i]);
        let s0 = a.rotate_right(28) ^ a.rotate_right(34) ^ a.rotate_right(39);
        let maj = (a & b) ^ (a & c) ^ (b & c);
        let t2 = s0.wrapping_add(maj);
        h = g; g = f; f = e; e = d.wrapping_add(t1);
        d = c; c = b; b = a; a = t1.wrapping_add(t2);
    }
    for (s, v) in state.iter_mut().zip([a, b, c, d, e, f, g, h]) {
        *s = s.wrapping_add(v);
    }
}

/// Compute FIPS 180-4 SHA-512 over concatenated byte slices.
#[must_use]
pub fn sha512_parts(parts: &[&[u8]]) -> [u8; 64] {
    let mut state = SHA512_IV;
    let mut buf = [0u8; 128];
    let mut fill = 0usize;
    let mut total_bytes: u128 = 0;
    for part in parts {
        total_bytes = total_bytes.wrapping_add(part.len() as u128);
        let mut slice = *part;
        if fill > 0 {
            let take = (128 - fill).min(slice.len());
            buf[fill..fill + take].copy_from_slice(&slice[..take]);
            fill += take;
            slice = &slice[take..];
            if fill == 128 {
                sha512_compress(&mut state, &buf);
                fill = 0;
            }
        }
        while slice.len() >= 128 {
            let mut blk = [0u8; 128];
            blk.copy_from_slice(&slice[..128]);
            sha512_compress(&mut state, &blk);
            slice = &slice[128..];
        }
        if !slice.is_empty() {
            buf[..slice.len()].copy_from_slice(slice);
            fill = slice.len();
        }
    }
    buf[fill] = 0x80;
    fill += 1;
    if fill > 112 {
        buf[fill..128].fill(0);
        sha512_compress(&mut state, &buf);
        buf.fill(0);
    } else {
        buf[fill..112].fill(0);
    }
    buf[112..128].copy_from_slice(&(total_bytes << 3).to_be_bytes());
    sha512_compress(&mut state, &buf);
    let mut out = [0u8; 64];
    for (i, word) in state.iter().enumerate() {
        out[i * 8..i * 8 + 8].copy_from_slice(&word.to_be_bytes());
    }
    out
}

/// Compute FIPS 180-4 SHA-512 over a single byte slice.
#[must_use]
pub fn sha512(data: &[u8]) -> [u8; 64] {
    sha512_parts(&[data])
}

// ============================================================================
// 2. Field GF(2^255 - 19) in radix 2^51 (`[u64; 5]`)
// ============================================================================

const MASK51: u64 = (1u64 << 51) - 1;
const P_MINUS_2: [u64; 4] = [0xffffffffffffffeb, 0xffffffffffffffff, 0xffffffffffffffff, 0x7fffffffffffffff];
const P_MINUS_1_DIV_4: [u64; 4] = [0xfffffffffffffffb, 0xffffffffffffffff, 0xffffffffffffffff, 0x1fffffffffffffff];
const P_MINUS_5_DIV_8: [u64; 4] = [0xfffffffffffffffd, 0xffffffffffffffff, 0xffffffffffffffff, 0x0fffffffffffffff];

#[derive(Clone, Copy, Debug)]
struct Fe([u64; 5]);

impl Fe {
    const ZERO: Self = Self([0, 0, 0, 0, 0]);
    const ONE: Self = Self([1, 0, 0, 0, 0]);

    const fn from_u64(v: u64) -> Self {
        Self([v & MASK51, v >> 51, 0, 0, 0])
    }

    fn from_bytes_unchecked(b: &[u8; 32]) -> Self {
        let u = |off: usize| u64::from_le_bytes([
            b[off], b[off + 1], b[off + 2], b[off + 3], b[off + 4], b[off + 5], b[off + 6], b[off + 7],
        ]);
        let w0 = u(0);
        let w1 = u(8);
        let w2 = u(16);
        let w3 = u(24) & 0x7fffffffffffffff;
        Self([
            w0 & MASK51,
            ((w0 >> 51) | (w1 << 13)) & MASK51,
            ((w1 >> 38) | (w2 << 26)) & MASK51,
            ((w2 >> 25) | (w3 << 39)) & MASK51,
            (w3 >> 12) & MASK51,
        ])
    }

    fn reduce(mut self) -> Self {
        let mut c = self.0[0] >> 51; self.0[0] &= MASK51; self.0[1] += c;
        c = self.0[1] >> 51; self.0[1] &= MASK51; self.0[2] += c;
        c = self.0[2] >> 51; self.0[2] &= MASK51; self.0[3] += c;
        c = self.0[3] >> 51; self.0[3] &= MASK51; self.0[4] += c;
        c = self.0[4] >> 51; self.0[4] &= MASK51; self.0[0] += c * 19;
        c = self.0[0] >> 51; self.0[0] &= MASK51; self.0[1] += c;
        self
    }

    fn add(self, rhs: Self) -> Self {
        Self([
            self.0[0] + rhs.0[0], self.0[1] + rhs.0[1], self.0[2] + rhs.0[2],
            self.0[3] + rhs.0[3], self.0[4] + rhs.0[4],
        ]).reduce()
    }

    fn sub(self, rhs: Self) -> Self {
        let a = self.reduce();
        let b = rhs.reduce();
        Self([
            a.0[0] + 2 * (MASK51 - 18) - b.0[0],
            a.0[1] + 2 * MASK51 - b.0[1],
            a.0[2] + 2 * MASK51 - b.0[2],
            a.0[3] + 2 * MASK51 - b.0[3],
            a.0[4] + 2 * MASK51 - b.0[4],
        ]).reduce()
    }

    fn neg(self) -> Self {
        Self::ZERO.sub(self)
    }

    fn mul(self, rhs: Self) -> Self {
        let a = self.reduce().0;
        let b = rhs.reduce().0;
        let p = |x: u64, y: u64| u128::from(x) * u128::from(y);
        let t0 = p(a[0], b[0]) + 19 * (p(a[1], b[4]) + p(a[2], b[3]) + p(a[3], b[2]) + p(a[4], b[1]));
        let t1 = p(a[0], b[1]) + p(a[1], b[0]) + 19 * (p(a[2], b[4]) + p(a[3], b[3]) + p(a[4], b[2]));
        let t2 = p(a[0], b[2]) + p(a[1], b[1]) + p(a[2], b[0]) + 19 * (p(a[3], b[4]) + p(a[4], b[3]));
        let t3 = p(a[0], b[3]) + p(a[1], b[2]) + p(a[2], b[1]) + p(a[3], b[0]) + 19 * p(a[4], b[4]);
        let t4 = p(a[0], b[4]) + p(a[1], b[3]) + p(a[2], b[2]) + p(a[3], b[1]) + p(a[4], b[0]);
        let m = u128::from(MASK51);
        let r0 = (t0 & m) as u64; let t1 = t1 + (t0 >> 51);
        let r1 = (t1 & m) as u64; let t2 = t2 + (t1 >> 51);
        let r2 = (t2 & m) as u64; let t3 = t3 + (t2 >> 51);
        let r3 = (t3 & m) as u64; let t4 = t4 + (t3 >> 51);
        let r4 = (t4 & m) as u64;
        let r0 = u128::from(r0) + (t4 >> 51) * 19;
        let f0 = (r0 & m) as u64;
        let f1 = u128::from(r1) + (r0 >> 51);
        Self([f0, (f1 & m) as u64, r2 + (f1 >> 51) as u64, r3, r4]).reduce()
    }

    fn sq(self) -> Self { self.mul(self) }

    fn pow_u64x4(self, exp: &[u64; 4]) -> Self {
        let mut acc = Self::ONE;
        let mut base = self;
        for &word in exp {
            for bit in 0..64 {
                if (word >> bit) & 1 == 1 {
                    acc = acc.mul(base);
                }
                base = base.sq();
            }
        }
        acc
    }

    fn invert(self) -> Self { self.pow_u64x4(&P_MINUS_2) }

    fn to_bytes(self) -> [u8; 32] {
        let x = self.reduce().reduce().0;
        let mut t = [x[0] + 19, x[1], x[2], x[3], x[4]];
        let c = t[0] >> 51; t[0] &= MASK51; t[1] += c;
        let c = t[1] >> 51; t[1] &= MASK51; t[2] += c;
        let c = t[2] >> 51; t[2] &= MASK51; t[3] += c;
        let c = t[3] >> 51; t[3] &= MASK51; t[4] += c;
        let q = t[4] >> 51; t[4] &= MASK51;
        let l = if q != 0 { t } else { x };
        let w0 = l[0] | (l[1] << 51);
        let w1 = (l[1] >> 13) | (l[2] << 38);
        let w2 = (l[2] >> 26) | (l[3] << 25);
        let w3 = (l[3] >> 39) | (l[4] << 12);
        let mut out = [0u8; 32];
        out[0..8].copy_from_slice(&w0.to_le_bytes());
        out[8..16].copy_from_slice(&w1.to_le_bytes());
        out[16..24].copy_from_slice(&w2.to_le_bytes());
        out[24..32].copy_from_slice(&w3.to_le_bytes());
        out
    }

    fn eq_canon(self, other: Self) -> bool { self.to_bytes() == other.to_bytes() }
    fn is_zero(self) -> bool { self.to_bytes() == [0u8; 32] }
}

fn fe_d() -> Fe { Fe::from_u64(121665).neg().mul(Fe::from_u64(121666).invert()) }
fn fe_sqrt_m1() -> Fe { Fe::from_u64(2).pow_u64x4(&P_MINUS_1_DIV_4) }

/// Check strictly canonical y < 2^255 - 19 (ignoring top sign bit).
fn is_canonical_field_encoding(b: &[u8; 32]) -> bool {
    let mut c = *b;
    c[31] &= 0x7f;
    let p_bytes: [u8; 32] = [
        0xed, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
        0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x7f,
    ];
    for i in (0..32).rev() {
        if c[i] < p_bytes[i] { return true; }
        if c[i] > p_bytes[i] { return false; }
    }
    false
}

// ============================================================================
// 3. Edwards25519 Extended Coordinates (X : Y : Z : T)
// ============================================================================

#[derive(Clone, Copy)]
struct ExtPoint { x: Fe, y: Fe, z: Fe, t: Fe }

impl ExtPoint {
    const IDENTITY: Self = Self { x: Fe::ZERO, y: Fe::ONE, z: Fe::ONE, t: Fe::ZERO };

    fn add(self, o: Self, d2: Fe) -> Self {
        let a = self.y.sub(self.x).mul(o.y.sub(o.x));
        let b = self.y.add(self.x).mul(o.y.add(o.x));
        let c = self.t.mul(d2).mul(o.t);
        let d = self.z.add(self.z).mul(o.z);
        let e = b.sub(a);
        let f = d.sub(c);
        let g = d.add(c);
        let h = b.add(a);
        Self { x: e.mul(f), y: g.mul(h), z: f.mul(g), t: e.mul(h) }
    }

    fn double(self, d2: Fe) -> Self { self.add(self, d2) }

    fn mul_scalar(self, scalar_le: &[u8; 32], d2: Fe) -> Self {
        let mut acc = Self::IDENTITY;
        let mut cur = self;
        for &byte in scalar_le {
            for bit in 0..8 {
                if (byte >> bit) & 1 == 1 {
                    acc = acc.add(cur, d2);
                }
                cur = cur.double(d2);
            }
        }
        acc
    }

    fn compress(self) -> [u8; 32] {
        let zinv = self.z.invert();
        let x = self.x.mul(zinv).to_bytes();
        let mut y = self.y.mul(zinv).to_bytes();
        y[31] |= (x[0] & 1) << 7;
        y
    }

    fn is_identity(self) -> bool {
        let zinv = self.z.invert();
        self.x.mul(zinv).is_zero() && self.y.mul(zinv).eq_canon(Fe::ONE)
    }

    fn decompress(bytes: &[u8; 32], d: Fe) -> Option<Self> {
        if !is_canonical_field_encoding(bytes) { return None; }
        let sign = (bytes[31] >> 7) & 1;
        let y = Fe::from_bytes_unchecked(bytes);
        let y2 = y.sq();
        let u = y2.sub(Fe::ONE);
        let v = d.mul(y2).add(Fe::ONE);
        let v2 = v.sq();
        let v3 = v2.mul(v);
        let v7 = v3.sq().mul(v);
        let uv7 = u.mul(v7);
        let mut x = u.mul(v3).mul(uv7.pow_u64x4(&P_MINUS_5_DIV_8));
        let check = v.mul(x.sq());
        if check.eq_canon(u) {
            // ok
        } else if check.eq_canon(u.neg()) {
            x = x.mul(fe_sqrt_m1());
        } else {
            return None;
        }
        if x.is_zero() {
            if sign == 1 { return None; }
        } else if (x.to_bytes()[0] & 1) != sign {
            x = x.neg();
        }
        Some(Self { x, y, z: Fe::ONE, t: x.mul(y) })
    }

    fn basepoint(d: Fe) -> Self {
        let y = Fe::from_u64(4).mul(Fe::from_u64(5).invert());
        Self::decompress(&y.to_bytes(), d).expect("Ed25519 basepoint")
    }
}

// ============================================================================
// 4. Scalar Arithmetic mod L = 2^252 + 27742317777372353535851937790883648493
// ============================================================================

const L_U64: [u64; 4] = [0x5812631a5cf5d3ed, 0x14def9dea2f79cd6, 0x0000000000000000, 0x1000000000000000];

fn u256_ge(a: &[u64; 5], b: &[u64; 4]) -> bool {
    if a[4] != 0 { return true; }
    for i in (0..4).rev() {
        if a[i] > b[i] { return true; }
        if a[i] < b[i] { return false; }
    }
    true
}

fn u256_sub_l(a: &mut [u64; 5]) {
    let mut borrow = 0u64;
    for i in 0..4 {
        let (d1, b1) = a[i].overflowing_sub(L_U64[i]);
        let (d2, b2) = d1.overflowing_sub(borrow);
        a[i] = d2;
        borrow = u64::from(b1 || b2);
    }
    a[4] = a[4].wrapping_sub(borrow);
}

fn scalar_is_canonical(s: &[u8; 32]) -> bool {
    let w = [
        u64::from_le_bytes([s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7]]),
        u64::from_le_bytes([s[8], s[9], s[10], s[11], s[12], s[13], s[14], s[15]]),
        u64::from_le_bytes([s[16], s[17], s[18], s[19], s[20], s[21], s[22], s[23]]),
        u64::from_le_bytes([s[24], s[25], s[26], s[27], s[28], s[29], s[30], s[31]]),
        0,
    ];
    !u256_ge(&w, &L_U64)
}

fn reduce_mod_l(wide_le: &[u8; 64]) -> [u8; 32] {
    let mut rem = [0u64; 5];
    for i in (0..64).rev() {
        for bit in (0..8).rev() {
            let mut carry = u64::from((wide_le[i] >> bit) & 1);
            for slot in &mut rem {
                let next_carry = *slot >> 63;
                *slot = (*slot << 1) | carry;
                carry = next_carry;
            }
            if u256_ge(&rem, &L_U64) {
                u256_sub_l(&mut rem);
            }
        }
    }
    let mut out = [0u8; 32];
    for i in 0..4 {
        out[i * 8..i * 8 + 8].copy_from_slice(&rem[i].to_le_bytes());
    }
    out
}

fn mul_add_mod_l(k: &[u8; 32], a: &[u8; 32], r: &[u8; 32]) -> [u8; 32] {
    let mut prod = [0u128; 64];
    for i in 0..32 {
        for j in 0..32 {
            prod[i + j] += u128::from(k[i]) * u128::from(a[j]);
        }
    }
    for i in 0..32 {
        prod[i] += u128::from(r[i]);
    }
    let mut wide = [0u8; 64];
    let mut carry = 0u128;
    for i in 0..64 {
        let sum = prod[i] + carry;
        wide[i] = (sum & 0xff) as u8;
        carry = sum >> 8;
    }
    reduce_mod_l(&wide)
}

// ============================================================================
// 5. Public RFC 8032 Ed25519 Functions & PinnedReceiptVerifier
// ============================================================================

/// Derive the 32-byte RFC 8032 Ed25519 public key from a 32-byte private seed.
#[must_use]
pub fn ed25519_pubkey_from_seed(seed: &[u8; 32]) -> [u8; 32] {
    let h = sha512(seed);
    let mut a = [0u8; 32];
    a.copy_from_slice(&h[..32]);
    a[0] &= 248;
    a[31] &= 127;
    a[31] |= 64;
    let d = fe_d();
    let d2 = d.add(d);
    ExtPoint::basepoint(d).mul_scalar(&a, d2).compress()
}

/// Sign `message` with a 32-byte RFC 8032 Ed25519 private seed, returning `(public_key, signature)`.
#[must_use]
pub fn sign_ed25519(seed: &[u8; 32], message: &[u8]) -> ([u8; 32], [u8; 64]) {
    let h = sha512(seed);
    let mut a = [0u8; 32];
    a.copy_from_slice(&h[..32]);
    a[0] &= 248;
    a[31] &= 127;
    a[31] |= 64;
    let prefix = &h[32..64];
    let d = fe_d();
    let d2 = d.add(d);
    let base = ExtPoint::basepoint(d);
    let pubkey = base.mul_scalar(&a, d2).compress();
    let r_hash = sha512_parts(&[prefix, message]);
    let r = reduce_mod_l(&r_hash);
    let r_enc = base.mul_scalar(&r, d2).compress();
    let k_hash = sha512_parts(&[&r_enc, &pubkey, message]);
    let k = reduce_mod_l(&k_hash);
    let s = mul_add_mod_l(&k, &a, &r);
    let mut sig = [0u8; 64];
    sig[..32].copy_from_slice(&r_enc);
    sig[32..64].copy_from_slice(&s);
    (pubkey, sig)
}

/// Check that `public_key` is a canonically encoded Edwards25519 curve point
/// that is NOT one of the 8 small-order torsion points (`[8]A == O`).
#[must_use]
pub fn is_valid_strong_ed25519_pubkey(public_key: &[u8; 32]) -> bool {
    let d = fe_d();
    let d2 = d.add(d);
    let Some(pt) = ExtPoint::decompress(public_key, d) else {
        return false;
    };
    !pt.double(d2).double(d2).double(d2).is_identity()
}

/// Strictly verify an RFC 8032 Ed25519 signature over `message`.
/// Rejects non-canonical `S >= L`, non-canonical `y >= p`, off-curve encodings,
/// and small-order torsion public keys (`[8]A == O`).
#[must_use]
pub fn verify_ed25519(public_key: &[u8; 32], message: &[u8], signature: &[u8; 64]) -> bool {
    let mut r_bytes = [0u8; 32];
    let mut s_bytes = [0u8; 32];
    r_bytes.copy_from_slice(&signature[..32]);
    s_bytes.copy_from_slice(&signature[32..64]);
    if !scalar_is_canonical(&s_bytes) {
        return false;
    }
    let d = fe_d();
    let d2 = d.add(d);
    let Some(a_pt) = ExtPoint::decompress(public_key, d) else {
        return false;
    };
    // Reject all 8 small-order torsion public keys ([8]A == O).
    let a8 = a_pt.double(d2).double(d2).double(d2);
    if a8.is_identity() {
        return false;
    }
    let Some(r_pt) = ExtPoint::decompress(&r_bytes, d) else {
        return false;
    };
    if r_pt.double(d2).double(d2).double(d2).is_identity() {
        return false;
    }
    let k_hash = sha512_parts(&[&r_bytes, public_key, message]);
    let k = reduce_mod_l(&k_hash);
    let lhs = ExtPoint::basepoint(d).mul_scalar(&s_bytes, d2);
    let rhs = r_pt.add(a_pt.mul_scalar(&k, d2), d2);
    lhs.compress() == rhs.compress()
}

/// One pinned Ed25519 receipt verification trust anchor (`authority_or_log_id`,
/// `trust_anchor_digest = BLAKE3(public_key)`, `public_key`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PinnedTrustAnchor {
    pub authority_or_log_id: String,
    pub trust_anchor_digest: Digest,
    pub public_key: [u8; 32],
}

impl PinnedTrustAnchor {
    /// Construct a validated trust anchor pinning `public_key` to `authority_or_log_id`.
    /// If `expected_digest` is provided, it must equal `BLAKE3(public_key)`.
    pub fn new(
        authority_or_log_id: impl Into<String>,
        public_key: [u8; 32],
        expected_digest: Option<Digest>,
    ) -> Result<Self, &'static str> {
        let id = authority_or_log_id.into();
        if id.trim().is_empty() || id != id.trim() {
            return Err("trust anchor authority_or_log_id must be non-empty trimmed");
        }
        let d = fe_d();
        let d2 = d.add(d);
        let Some(pt) = ExtPoint::decompress(&public_key, d) else {
            return Err("trust anchor public_key is not a valid canonical Ed25519 point");
        };
        if pt.double(d2).double(d2).double(d2).is_identity() {
            return Err("trust anchor public_key is a small-order torsion point");
        }
        let computed = hash(&public_key);
        if let Some(exp) = expected_digest
            && exp != computed
        {
            return Err("trust_anchor_digest does not match BLAKE3(public_key)");
        }
        Ok(Self {
            authority_or_log_id: id,
            trust_anchor_digest: computed,
            public_key,
        })
    }
}

/// Cryptographic [`ReceiptSignatureVerifier`] backed by a pinned set of RFC 8032 Ed25519 trust anchors.
#[derive(Clone, Debug, Default)]
pub struct PinnedReceiptVerifier {
    anchors: BTreeMap<(String, Digest), [u8; 32]>,
}

impl PinnedReceiptVerifier {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn from_anchors(anchors: Vec<PinnedTrustAnchor>) -> Result<Self, &'static str> {
        let mut out = Self::new();
        for a in anchors {
            out.add_anchor(a)?;
        }
        Ok(out)
    }

    pub fn add_anchor(&mut self, anchor: PinnedTrustAnchor) -> Result<(), &'static str> {
        let key = (anchor.authority_or_log_id, anchor.trust_anchor_digest);
        if let Some(prev) = self.anchors.get(&key)
            && prev != &anchor.public_key
        {
            return Err("conflicting Ed25519 public key for same (authority, trust_anchor_digest)");
        }
        self.anchors.insert(key, anchor.public_key);
        Ok(())
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.anchors.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.anchors.is_empty()
    }
}

impl ReceiptSignatureVerifier for PinnedReceiptVerifier {
    fn verify_signature(
        &self,
        authority_or_log_id: &str,
        trust_anchor_digest: Digest,
        signed_bytes: &[u8],
        signature: &[u8],
    ) -> Result<(), &'static str> {
        let Some(pubkey) = self
            .anchors
            .get(&(authority_or_log_id.to_owned(), trust_anchor_digest))
        else {
            return Err("unpinned receipt authority_or_log_id or trust_anchor_digest");
        };
        if signature.len() != 64 {
            return Err("Ed25519 signature must be exactly 64 bytes");
        }
        let mut sig_arr = [0u8; 64];
        sig_arr.copy_from_slice(signature);
        if verify_ed25519(pubkey, signed_bytes, &sig_arr) {
            Ok(())
        } else {
            Err("Ed25519 receipt signature verification failed")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ledger::{
        BlindedCommitment, BlindingNonce, ForecastEstimand, ForecastRegistration,
        IndependentTimeReceipt, RegisteredLaw, TimeReceiptKind,
    };
    use crate::receipt_verify::{
        ParsedMerkleProof, encode_merkle_proof_frame, encode_sth_signed_bytes,
        merkle_leaf_hash_blake3, verify_receipt_strict,
    };
    use fpline_core::{CanonicalF64, DeploymentId, Opid, WorldId};

    fn hex_to_vec(s: &str) -> Vec<u8> {
        assert_eq!(s.len() % 2, 0);
        (0..s.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
            .collect()
    }

    fn hex32(s: &str) -> [u8; 32] {
        hex_to_vec(s).try_into().unwrap()
    }

    fn hex64(s: &str) -> [u8; 64] {
        hex_to_vec(s).try_into().unwrap()
    }

    #[test]
    fn sha512_nist_vectors() {
        assert_eq!(
            sha512(b""),
            hex64(
                "cf83e1357eefb8bdf1542850d66d8007d620e4050b5715dc83f4a921d36ce9ce\
                 47d0d13c5d85f2b0ff8318d2877eec2f63b931bd47417a81a538327af927da3e"
            )
        );
        assert_eq!(
            sha512(b"abc"),
            hex64(
                "ddaf35a193617abacc417349ae20413112e6fa4e89a97ea20a9eeee64b55d39a\
                 2192992a274fc1a836ba3c23a3feebbd454d4423643ce80e2a9ac94fa54ca49f"
            )
        );
    }

    #[test]
    fn rfc8032_section_7_1_vectors_sign_and_verify() {
        // RFC 8032 §7.1 TEST 1 (empty message)
        let sk1 = hex32("9d61b19deffd5a60ba844af492ec2cc44449c5697b326919703bac031cae7f60");
        let pk1 = hex32("d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a");
        let sig1 = hex64(
            "e5564300c360ac729086e2cc806e828a84877f1eb8e5d974d873e06522490155\
             5fb8821590a33bacc61e39701cf9b46bd25bf5f0595bbe24655141438e7a100b",
        );
        let (got_pk1, got_sig1) = sign_ed25519(&sk1, b"");
        assert_eq!(got_pk1, pk1);
        assert_eq!(got_sig1, sig1);
        assert!(verify_ed25519(&pk1, b"", &sig1));
        assert!(!verify_ed25519(&pk1, b"x", &sig1));

        // RFC 8032 §7.1 TEST 2 (1-byte message 0x72)
        let sk2 = hex32("4ccd089b28ff96da9db6c346ec114e0f5b8a319f35aba624da8cf6ed4fb8a6fb");
        let pk2 = hex32("3d4017c3e843895a92b70aa74d1b7ebc9c982ccf2ec4968cc0cd55f12af4660c");
        let sig2 = hex64(
            "92a009a9f0d4cab8720e820b5f642540a2b27b5416503f8fb3762223ebdb69da\
             085ac1e43e15996e458f3613d0f11d8c387b2eaeb4302aeeb00d291612bb0c00",
        );
        let (got_pk2, got_sig2) = sign_ed25519(&sk2, &[0x72]);
        assert_eq!(got_pk2, pk2);
        assert_eq!(got_sig2, sig2);
        assert!(verify_ed25519(&pk2, &[0x72], &sig2));

        // RFC 8032 §7.1 TEST 3 (2-byte message 0xaf82)
        let sk3 = hex32("c5aa8df43f9f837bedb7442f31dcb7b166d38535076f094b85ce3a2e0b4458f7");
        let pk3 = hex32("fc51cd8e6218a1a38da47ed00230f0580816ed13ba3303ac5deb911548908025");
        let sig3 = hex64(
            "6291d657deec24024827e69c3abe01a30ce548a284743a445e3680d7db5ac3ac\
             18ff9b538d16f290ae67f760984dc6594a7c15e9716ed28dc027beceea1ec40a",
        );
        let (got_pk3, got_sig3) = sign_ed25519(&sk3, &[0xaf, 0x82]);
        assert_eq!(got_pk3, pk3);
        assert_eq!(got_sig3, sig3);
        assert!(verify_ed25519(&pk3, &[0xaf, 0x82], &sig3));

        // Negative: tampered S, non-canonical S >= L, identity small-order pubkey
        let mut bad_sig = sig1;
        bad_sig[63] ^= 0x01;
        assert!(!verify_ed25519(&pk1, b"", &bad_sig));
        let mut non_canon_s = sig1;
        non_canon_s[32..64].copy_from_slice(&[0xff; 32]);
        assert!(!verify_ed25519(&pk1, b"", &non_canon_s));
        let mut ident_pk = [0u8; 32];
        ident_pk[0] = 1; // Edwards identity point (0, 1) has order 1
        assert!(!verify_ed25519(&ident_pk, b"", &sig1));
        assert!(PinnedTrustAnchor::new("log-1", ident_pk, None).is_err());
    }

    #[test]
    fn pinned_receipt_verifier_verifies_real_ed25519_merkle_sth_and_rejects_tamper() {
        let seed = hex32("9d61b19deffd5a60ba844af492ec2cc44449c5697b326919703bac031cae7f60");
        let pubkey = ed25519_pubkey_from_seed(&seed);
        let anchor = PinnedTrustAnchor::new("rekor-m0-log", pubkey, None).unwrap();
        let verifier = PinnedReceiptVerifier::from_anchors(vec![anchor.clone()]).unwrap();

        let world = WorldId::ShadowOperator {
            deployment: DeploymentId::new("deplocal").unwrap(),
            opid: Opid::new(1).unwrap(),
        };
        let reg = ForecastRegistration::freeze(
            world,
            "Q-M0-ED25519",
            "C000640",
            "anc_0000000000000001",
            "operator-local",
            ForecastEstimand::Observable,
            1_800_000_000,
            "ferc.ecollection:earliest-public-filing",
            RegisteredLaw::Gaussian {
                space: crate::QuantitySpace::new("page700_cos", "USD").unwrap(),
                mean: CanonicalF64::new(100.0).unwrap(),
                std_dev: CanonicalF64::new(5.0).unwrap(),
            },
            vec![],
            true,
        )
        .unwrap();
        let nonce = BlindingNonce::from_bytes(hex32("0123456789abcdef1032547698badcfe2468ace013579bdf0f1e2d3c4b5a6978")).unwrap();
        let commit = BlindedCommitment::commit(&reg, nonce);
        let rcpt_ts: i64 = 1_790_000_000;
        let mut leaf_payload = Vec::with_capacity(40);
        leaf_payload.extend_from_slice(commit.commitment_digest.as_bytes());
        leaf_payload.extend_from_slice(&rcpt_ts.to_le_bytes());
        let leaf_root = merkle_leaf_hash_blake3(&leaf_payload);
        let sth_bytes = encode_sth_signed_bytes("rekor-m0-log", 1, rcpt_ts, &leaf_root);
        let (_, sig) = sign_ed25519(&seed, &sth_bytes);
        let frame = encode_merkle_proof_frame(&ParsedMerkleProof {
            leaf_index: 0,
            tree_size: 1,
            expected_root: leaf_root,
            audit_path: vec![],
            signature: sig.to_vec(),
        });
        let receipt = IndependentTimeReceipt {
            kind: TimeReceiptKind::TransparencyLog {
                log_id: "rekor-m0-log".into(),
                checkpoint_index: 0,
                inclusion_proof_digest: hash(&frame),
            },
            commitment_digest: commit.commitment_digest,
            receipt_unix_secs: 1_790_000_000,
            trust_anchor_digest: anchor.trust_anchor_digest,
            proof_bytes: frame,
        };
        let att = verify_receipt_strict(&receipt, &commit, &verifier).expect("valid Ed25519 STH");
        assert_eq!(att.verified_unix_secs, 1_790_000_000);
        assert_eq!(att.checkpoint_root, Some(leaf_root));

        // Tamper 1 bit of signature -> refused
        let mut tampered_sig = sig;
        tampered_sig[0] ^= 0x80;
        let bad_frame = encode_merkle_proof_frame(&ParsedMerkleProof {
            leaf_index: 0,
            tree_size: 1,
            expected_root: leaf_root,
            audit_path: vec![],
            signature: tampered_sig.to_vec(),
        });
        let bad_receipt = IndependentTimeReceipt {
            kind: TimeReceiptKind::TransparencyLog {
                log_id: "rekor-m0-log".into(),
                checkpoint_index: 0,
                inclusion_proof_digest: hash(&bad_frame),
            },
            proof_bytes: bad_frame,
            ..receipt
        };
        assert!(verify_receipt_strict(&bad_receipt, &commit, &verifier).is_err());
    }
}
