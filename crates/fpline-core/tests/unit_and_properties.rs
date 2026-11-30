#![forbid(unsafe_code)]

//! BD-012 unit, property/metamorphic, golden, and negative tests for `fpline-core`.
//!
//! Covers all 9 required unit tests, schedule-independent reduction (PO-NUM-2),
//! incremental hashing, 10⁶-stream domain isolation (ADR-RNG-01), map-order
//! invariance, KA-SUB-12 10⁴-input `det` golden verification, shared §6.3 `WorldId`
//! corpus round-trip/rejection, INV-SUB-23 classification and `ThreadVariant`
//! exclusion, and D-12 / L-6 zero-lift / zero-frankensim checks.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use fpline_core::canon::{
    CanonicalF64, FloatCanonError, MIN_POSITIVE_SUBNORMAL_F64, POS_ZERO_BITS, encode_canonical_map,
    reject_kernel_nan,
};
use fpline_core::class::{
    BitwisePortable, Classified, Exact, FieldClass, OutputClass, OutputSchema,
    SchemaClassificationError, ThreadVariant, validate_output_schema,
};
use fpline_core::det::{DetError, DetOp, atan2, cbrt, cos, eval_ka_sub_12_op, exp, ln, pow, sin, sqrt};
use fpline_core::hash::{
    Digest32, EffectDigest, HashError, Hasher, derive_key, derive_key_with_context,
    derive_philox4x32_key, hash, keyed_hash,
};
use fpline_core::ids::{
    BasisId, ClaimId, DomainIdKind, IdError, IdKind, MeterId, ParsedId, PlanIdKind, RuntimeIdKind,
    Tombstone, TombstoneRegistry,
};
use fpline_core::reduce::{
    ArithmeticError, CanonicalOrderKey, ReduceError, checked_add_i128, checked_mul_i128,
    checked_sub_i128, checked_sum_i128, pairwise_sum_f64, pairwise_sum_indexed,
    pairwise_sum_parallel,
};
use fpline_core::world::{DeploymentId, EpisodeAlias, Opid, WorldId, WorldIdError, WorldMode};
use fpline_core::all_core_output_schemas;

/// Pinned SHA-256 of official BLAKE3 1.8.8 `test_vectors.json` (`BLAKE3-team/BLAKE3` tag 1.8.8).
const PINNED_BLAKE3_VECTORS_SHA256: &str =
    "dcb91ea8accc77e6d6e632af7cdc1a99a9f3ae78cf648da595c7d064db32f624";

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("crates/fpline-core sits two levels below repository root")
        .to_path_buf()
}

struct SplitMix64(u64);
impl SplitMix64 {
    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
}

/// Minimal std-only SHA-256 for verifying pinned fixture SHA-256 digests in tests.
fn sha256_hex(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut msg = data.to_vec();
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());
    for chunk in msg.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[4 * i],
                chunk[4 * i + 1],
                chunk[4 * i + 2],
                chunk[4 * i + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        for (slot, delta) in h.iter_mut().zip([a, b, c, d, e, f, g, hh]) {
            *slot = slot.wrapping_add(delta);
        }
    }
    let mut out = String::with_capacity(64);
    for word in h {
        use std::fmt::Write;
        let _ = write!(&mut out, "{word:08x}");
    }
    out
}

struct Blake3VectorCase {
    input_len: usize,
    hash_hex_32: String,
    keyed_hash_hex_32: String,
    derive_key_hex_32: String,
}

struct Blake3Vectors {
    key: [u8; 32],
    context: String,
    cases: Vec<Blake3VectorCase>,
}

fn load_official_blake3_vectors() -> Blake3Vectors {
    let path = repo_root().join("data/fixtures/bd-012/blake3_test_vectors.json");
    let raw = fs::read(&path).expect("read official blake3_test_vectors.json");
    assert_eq!(
        sha256_hex(&raw),
        PINNED_BLAKE3_VECTORS_SHA256,
        "official blake3_test_vectors.json SHA-256 pin mismatch"
    );
    let text = String::from_utf8(raw).expect("UTF-8 test_vectors.json");

    let mut key_str = None::<String>;
    let mut ctx_str = None::<String>;
    let mut cases = Vec::new();
    let mut cur_len = None::<usize>;
    let mut cur_hash = None::<String>;
    let mut cur_keyed = None::<String>;
    let mut cur_derive = None::<String>;

    for line in text.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("\"key\":") {
            key_str = Some(extract_json_str(rest));
        } else if let Some(rest) = trimmed.strip_prefix("\"context_string\":") {
            ctx_str = Some(extract_json_str(rest));
        } else if let Some(rest) = trimmed.strip_prefix("\"input_len\":") {
            let num = rest.trim().trim_end_matches(',');
            cur_len = Some(num.parse::<usize>().expect("parse input_len"));
        } else if let Some(rest) = trimmed.strip_prefix("\"hash\":") {
            cur_hash = Some(extract_json_str(rest)[..64].to_owned());
        } else if let Some(rest) = trimmed.strip_prefix("\"keyed_hash\":") {
            cur_keyed = Some(extract_json_str(rest)[..64].to_owned());
        } else if let Some(rest) = trimmed.strip_prefix("\"derive_key\":") {
            cur_derive = Some(extract_json_str(rest)[..64].to_owned());
        }
        if let (Some(l), Some(h), Some(k), Some(d)) = (
            cur_len,
            cur_hash.as_ref(),
            cur_keyed.as_ref(),
            cur_derive.as_ref(),
        ) {
            cases.push(Blake3VectorCase {
                input_len: l,
                hash_hex_32: h.clone(),
                keyed_hash_hex_32: k.clone(),
                derive_key_hex_32: d.clone(),
            });
            cur_len = None;
            cur_hash = None;
            cur_keyed = None;
            cur_derive = None;
        }
    }

    let key_s = key_str.expect("missing key in test_vectors.json");
    let key_bytes = key_s.as_bytes();
    assert_eq!(key_bytes.len(), 32, "official BLAKE3 test key must be 32 bytes");
    let mut key = [0u8; 32];
    key.copy_from_slice(key_bytes);

    let context = ctx_str.expect("missing context_string in test_vectors.json");
    assert_eq!(cases.len(), 35, "official BLAKE3 test_vectors.json must contain 35 cases");
    Blake3Vectors {
        key,
        context,
        cases,
    }
}

fn extract_json_str(rest: &str) -> String {
    let s = rest.trim().trim_end_matches(',').trim();
    assert!(s.starts_with('"') && s.ends_with('"'), "expected JSON string: {s}");
    s[1..s.len() - 1].to_owned()
}

fn blake3_pattern_input(len: usize) -> Vec<u8> {
    (0..len).map(|i| (i % 251) as u8).collect()
}

fn parse_simple_toml_kv(text: &str) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with('[') {
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            let key = k.trim().to_owned();
            let val = v.trim().trim_matches('"').to_owned();
            out.insert(key, val);
        }
    }
    out
}

fn parse_hex_u64(s: &str) -> u64 {
    let hex = s.strip_prefix("0x").unwrap_or(s);
    u64::from_str_radix(hex, 16).expect("parse 0x hex u64")
}

// ============================================================================
// Unit Tests 1..9 (BD-012)
// ============================================================================

#[test]
fn official_blake3_hash_mode() {
    let vecs = load_official_blake3_vectors();
    let mut seen_lens = Vec::new();
    for case in &vecs.cases {
        seen_lens.push(case.input_len);
        let input = blake3_pattern_input(case.input_len);
        let got = hash(&input);
        assert_eq!(
            got.to_hex(),
            case.hash_hex_32,
            "BLAKE3 hash mismatch at input_len={}",
            case.input_len
        );
        if case.input_len == 0 {
            assert!(
                got.to_hex().starts_with("af1349b9"),
                "empty-input BLAKE3 digest must start with af1349b9, got {}",
                got.to_hex()
            );
        }
    }
    for req_len in [0usize, 1, 1023, 1024, 1025, 102_400] {
        assert!(
            seen_lens.contains(&req_len),
            "official vectors missing required length {req_len}"
        );
    }
    // Digest32 canonical hex round-trip + uppercase rejection.
    let empty_d = hash(b"");
    assert_eq!(Digest32::from_hex(&empty_d.to_hex()).unwrap(), empty_d);
    assert_eq!(
        Digest32::from_prefixed_hex(&empty_d.to_prefixed_hex()).unwrap(),
        empty_d
    );
    assert!(matches!(
        Digest32::from_hex(&empty_d.to_hex().to_uppercase()),
        Err(HashError::InvalidHexChar { .. })
    ));
}

#[test]
fn official_blake3_keyed_and_derive() {
    let vecs = load_official_blake3_vectors();
    for case in &vecs.cases {
        let input = blake3_pattern_input(case.input_len);
        let got_keyed = keyed_hash(vecs.key, &input);
        assert_eq!(
            got_keyed.to_hex(),
            case.keyed_hash_hex_32,
            "BLAKE3 keyed_hash mismatch at input_len={}",
            case.input_len
        );
        let got_derive = derive_key_with_context(&vecs.context, &input);
        assert_eq!(
            got_derive.to_hex(),
            case.derive_key_hex_32,
            "BLAKE3 derive_key mismatch at input_len={}",
            case.input_len
        );
    }
    // Also verify static derive_key matches runtime context derive_key_with_context.
    let static_d = derive_key("BLAKE3 2019-12-27 16:29:52 test vectors context", b"");
    assert_eq!(static_d.to_hex(), vecs.cases[0].derive_key_hex_32);
}

#[test]
fn det_exact_points() {
    assert_eq!(exp(0.0).unwrap().to_bits(), 1.0_f64.to_bits());
    assert_eq!(ln(1.0).unwrap().to_bits(), 0.0_f64.to_bits());
    assert_eq!(pow(2.0, 10.0).unwrap().to_bits(), 1024.0_f64.to_bits());
    assert_eq!(cbrt(27.0).unwrap().to_bits(), 3.0_f64.to_bits());
    assert_eq!(sin(0.0).unwrap().to_bits(), 0.0_f64.to_bits());
    assert_eq!(cos(0.0).unwrap().to_bits(), 1.0_f64.to_bits());
    assert_eq!(atan2(0.0, 1.0).unwrap().to_bits(), 0.0_f64.to_bits());
    assert_eq!(sqrt(9.0).unwrap().to_bits(), 3.0_f64.to_bits());
}

#[test]
fn det_domain_edges() {
    let manifest_text =
        fs::read_to_string(repo_root().join("fixtures/golden/det/ka-sub-12/manifest.toml"))
            .expect("read KA-SUB-12 manifest.toml");
    let kv = parse_simple_toml_kv(&manifest_text);

    let max_exp_arg = f64::from_bits(0x4086_2e42_fefa_39ef);
    let exp_max = exp(max_exp_arg).expect("largest finite exp arg must succeed");
    assert!(exp_max.is_finite());
    assert_eq!(
        exp_max.to_bits(),
        parse_hex_u64(kv.get("exp_max_finite_bits").expect("exp_max_finite_bits")),
        "exp(largest finite arg) bit pattern drifted from golden"
    );

    let ln_sub = ln(MIN_POSITIVE_SUBNORMAL_F64).expect("ln(5e-324) must succeed without FTZ");
    assert!(ln_sub.is_finite());
    assert_eq!(
        ln_sub.to_bits(),
        parse_hex_u64(kv.get("ln_min_subnormal_bits").expect("ln_min_subnormal_bits")),
        "ln(5e-324) bit pattern drifted from golden"
    );

    assert_eq!(pow(0.0, 0.0).unwrap().to_bits(), 1.0_f64.to_bits());
    assert_eq!(cbrt(-8.0).unwrap().to_bits(), (-2.0_f64).to_bits());

    // NaN-producing arguments MUST return typed DetError, never NaN.
    assert!(matches!(
        ln(-1.0),
        Err(DetError::DomainError { op: DetOp::Ln, .. })
    ));
    assert!(matches!(
        pow(-2.0, 0.5),
        Err(DetError::DomainError { op: DetOp::Pow, .. })
    ));
    assert!(matches!(
        sqrt(-1.0),
        Err(DetError::DomainError { op: DetOp::Sqrt, .. })
    ));
    assert!(matches!(exp(f64::NAN), Err(DetError::NanInput { op: DetOp::Exp })));
    assert!(matches!(ln(f64::NAN), Err(DetError::NanInput { op: DetOp::Ln })));
    assert!(matches!(pow(f64::NAN, 1.0), Err(DetError::NanInput { op: DetOp::Pow })));
    assert!(matches!(sin(f64::NAN), Err(DetError::NanInput { op: DetOp::Sin })));
    assert!(matches!(cos(f64::NAN), Err(DetError::NanInput { op: DetOp::Cos })));
    assert!(matches!(atan2(f64::NAN, 1.0), Err(DetError::NanInput { op: DetOp::Atan2 })));
    assert!(matches!(cbrt(f64::NAN), Err(DetError::NanInput { op: DetOp::Cbrt })));
}

#[test]
fn canonical_float_rules() {
    assert_eq!(CanonicalF64::new(f64::NAN), Err(FloatCanonError::Nan));
    assert_eq!(CanonicalF64::new(-0.0), Err(FloatCanonError::NegativeZero));
    assert_eq!(reject_kernel_nan(f64::NAN), Err(FloatCanonError::Nan));

    let pos_zero = CanonicalF64::new(0.0).expect("+0.0 must be accepted");
    assert_eq!(pos_zero.to_bits(), POS_ZERO_BITS);
    assert_eq!(
        CanonicalF64::from_le_bytes(pos_zero.to_le_bytes()).unwrap(),
        pos_zero
    );

    let subnormal = CanonicalF64::new(MIN_POSITIVE_SUBNORMAL_F64)
        .expect("smallest subnormal 5e-324 must be kept unchanged");
    assert_eq!(subnormal.to_bits(), 1u64);
    assert_eq!(subnormal.value().to_bits(), 1u64);
    assert_eq!(
        CanonicalF64::from_le_bytes(subnormal.to_le_bytes()).unwrap().to_bits(),
        1u64
    );
    // Reject -0.0 and NaN encoded bytes on decode too.
    assert_eq!(
        CanonicalF64::from_le_bytes((-0.0_f64).to_bits().to_le_bytes()),
        Err(FloatCanonError::NegativeZero)
    );
    assert_eq!(
        CanonicalF64::from_le_bytes(f64::NAN.to_bits().to_le_bytes()),
        Err(FloatCanonError::Nan)
    );
}

#[test]
fn exact_sum_checked() {
    assert!(matches!(
        checked_sum_i128([i128::MAX, 1]),
        Err(ArithmeticError::I128Overflow { op: "add", .. })
    ));
    assert!(matches!(
        checked_sum_i128([i128::MIN, -1]),
        Err(ArithmeticError::I128Overflow { op: "add", .. })
    ));
    assert!(matches!(
        checked_add_i128(i128::MAX, 1),
        Err(ArithmeticError::I128Overflow { op: "add", .. })
    ));
    assert!(matches!(
        checked_sub_i128(i128::MIN, 1),
        Err(ArithmeticError::I128Overflow { op: "sub", .. })
    ));
    assert!(matches!(
        checked_mul_i128(i128::MAX, 2),
        Err(ArithmeticError::I128Overflow { op: "mul", .. })
    ));
    let million = checked_sum_i128(std::iter::repeat_n(1i128, 1_000_000))
        .expect("summing 10^6 ones must succeed");
    assert_eq!(million, 1_000_000);
}

#[test]
fn id_prefix_parse() {
    let bd = ParsedId::parse("BD-012").expect("BD-012");
    assert_eq!(bd.kind(), IdKind::Plan(PlanIdKind::Bead));
    assert_eq!(bd.prefix(), "BD-");
    assert_eq!(bd.body(), "012");
    assert!(!bd.is_tombstoned());

    let inv = ParsedId::parse("INV-RB-03").expect("INV-RB-03");
    assert_eq!(inv.kind(), IdKind::Plan(PlanIdKind::Invariant));
    assert_eq!(inv.area(), Some("RB"));
    assert_eq!(inv.body(), "03");

    let clm = ParsedId::parse("clm_0194b8c0").expect("clm_");
    assert_eq!(clm.kind(), IdKind::Runtime(RuntimeIdKind::Claim));
    assert_eq!(clm.prefix(), "clm_");

    let mtr = ParsedId::parse("MTR-0042").expect("MTR-");
    assert_eq!(mtr.kind(), IdKind::Domain(DomainIdKind::Meter));
    assert_eq!(mtr.prefix(), "MTR-");

    // Unknown prefixes rejected.
    assert!(matches!(
        ParsedId::parse("UNKNOWN-1"),
        Err(IdError::UnknownPrefix { .. })
    ));
    assert!(matches!(
        ParsedId::parse("bogus_42"),
        Err(IdError::UnknownPrefix { .. })
    ));
    assert!(matches!(ParsedId::parse(""), Err(IdError::Empty)));
    assert!(matches!(
        ParsedId::parse("BD-012:extra"),
        Err(IdError::InvalidCharacter { byte: b':' })
    ));

    // Tombstoned ID parses and resolves to its tombstone without renumbering.
    let retired = ParsedId::parse("FPLINE-REF-381").expect("retired refusal 381 must still parse");
    assert_eq!(retired.kind(), IdKind::Plan(PlanIdKind::RefusalCode));
    assert!(retired.is_tombstoned());
    assert_eq!(
        retired.tombstone().and_then(|t| t.resolved_to.as_deref()),
        Some("FPLINE-REF-301")
    );

    // Custom tombstone registry extension (BD-018 hook).
    let mut custom = TombstoneRegistry::with_defaults();
    custom.insert(Tombstone {
        retired_id: "KA-OLD-01".to_owned(),
        resolved_to: Some("KA-SUB-12".to_owned()),
        reason: "superseded".to_owned(),
    });
    let custom_retired = ParsedId::parse_with_tombstones("KA-OLD-01", &custom).unwrap();
    assert_eq!(
        custom_retired.tombstone().and_then(|t| t.resolved_to.as_deref()),
        Some("KA-SUB-12")
    );

    // Spot-check full prefix catalog coverage across plan, domain, and runtime families.
    for sample in [
        "GOAL-01", "NONGOAL-01", "ANTIGOAL-01", "NS-01", "BET-01", "PO-NUM-3", "NL-20",
        "G-01", "GATE-DET-01", "GATE-DATA-02", "INT-AS-001", "KILL-FSQL", "ADR-SUB-01",
        "FMT-QTY-1", "FPLINE-REF-305", "RISK-01", "OPEN-001", "OB-PIN", "DEC-01",
        "EFFECT-REL-POST", "SLO-SUB-05", "KEY-WITHDRAW", "COST-01", "FD-CORE-00", "WP-01",
        "M0", "M6", "KA-SUB-12", "SYS-GAS-1", "E004", "H-B1-2", "H-P5-1", "CELL-FIL",
        "REFCLASS-01", "SCN-01", "TRK-01", "WF-01", "Q-SAFE-05", "LAW-HYD-FRICTION",
        "CLOSEPOL-01", "EQSET-01", "BUDGET-AMEND-001", "C002",
        "SEG-1", "NODE-1", "STA-1", "MTR-1", "PT-1", "VLV-1", "CTR-1", "NOM-1", "ALC-1",
        "TRF-1", "RC-1", "ILI-1", "ANOM-1", "DIG-1", "ALM-1",
        "clm_1", "lf_1", "fc_1", "hyp_1", "dec_1", "anc_1", "dsc_1", "amb_1", "eff_1",
        "tok_1", "rcpt_1", "ep_1", "cmp_1", "sc_1", "dfc_1", "ivq_1", "obo_1", "wcx_1",
        "avt_1", "ff_1", "pkt_1", "drf_1", "dsa_1", "dve_1", "mkc_1", "lpr_1", "sab_1",
        "bil_1", "tup_1", "wfr_1", "rcl_1", "erb_1", "vpk_1", "rdt_1", "gtr_1",
    ] {
        ParsedId::parse(sample).unwrap_or_else(|e| panic!("expected `{sample}` to parse: {e}"));
    }

    // Typed wrappers and BasisId.
    assert_eq!(BasisId::new("BTU-59F").unwrap().as_str(), "BTU-59F");
    assert_eq!(MeterId::parse("MTR-007").unwrap().as_str(), "MTR-007");
    assert!(matches!(MeterId::parse("SEG-007"), Err(IdError::WrongKind { .. })));
    assert_eq!(ClaimId::parse("clm_abc").unwrap().as_str(), "clm_abc");
}

#[test]
fn world_and_effect_digest() {
    let worlds = [
        WorldId::Sim {
            alias: EpisodeAlias::new("w7kq2ma", "3e81c0d9").unwrap(),
        },
        WorldId::ShadowPublic {
            deployment: DeploymentId::new("m2puba").unwrap(),
        },
        WorldId::ShadowOperator {
            deployment: DeploymentId::new("ops7k").unwrap(),
            opid: Opid::new("31618").unwrap(),
        },
        WorldId::Live {
            deployment: DeploymentId::new("prod2a").unwrap(),
            opid: Opid::new("18484").unwrap(),
        },
    ];
    for w in &worlds {
        let bytes = w.to_canonical_bytes();
        let decoded = WorldId::from_canonical_bytes(&bytes).expect("WorldId canonical bytes round-trip");
        assert_eq!(&decoded, w);
        // Trailing garbage must fail.
        let mut extended = bytes.clone();
        extended.push(0);
        assert!(matches!(
            WorldId::from_canonical_bytes(&extended),
            Err(WorldIdError::InvalidCanonicalBytes { .. })
        ));
    }

    let d1 = EffectDigest::from_canonical_body(b"fpline1:sim.w7kq2ma.3e81c0d9:nom:CTR-1:PT-1:GD2027-01-15.TIM:g0");
    let d2 = EffectDigest::from_canonical_body(b"fpline1:sim.w7kq2ma.3e81c0d9:nom:CTR-1:PT-1:GD2027-01-15.TIM:g0");
    let d3 = EffectDigest::from_canonical_body(b"fpline1:shp.m2puba:nom:CTR-1:PT-1:GD2027-01-15.TIM:g0");
    assert_eq!(d1, d2, "equal canonical bodies must yield equal EffectDigest");
    assert_ne!(d1, d3, "distinct worlds must yield distinct EffectDigest");
    assert_eq!(
        EffectDigest::from_canonical_bytes(d1.to_canonical_bytes()).unwrap(),
        d1
    );
    assert_eq!(
        EffectDigest::from_prefixed_hex(&d1.to_prefixed_hex()).unwrap(),
        d1
    );
}

#[test]
fn world_text_round_trip() {
    let corpus_path = repo_root().join("data/fixtures/bd-012/world_id_corpus.toml");
    let text = fs::read_to_string(&corpus_path).expect("read shared world_id_corpus.toml");

    let mut valid_rows: Vec<BTreeMap<String, String>> = Vec::new();
    let mut malformed_rows: Vec<BTreeMap<String, String>> = Vec::new();
    let mut in_valid = false;
    let mut in_malformed = false;

    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line == "[[valid]]" {
            in_valid = true;
            in_malformed = false;
            valid_rows.push(BTreeMap::new());
            continue;
        }
        if line == "[[malformed]]" {
            in_valid = false;
            in_malformed = true;
            malformed_rows.push(BTreeMap::new());
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            let key = k.trim().to_owned();
            let val = v.trim().trim_matches('"').to_owned();
            if in_valid {
                if let Some(cur) = valid_rows.last_mut() {
                    cur.insert(key, val);
                }
            } else if in_malformed {
                if let Some(cur) = malformed_rows.last_mut() {
                    cur.insert(key, val);
                }
            }
        }
    }

    assert!(valid_rows.len() >= 12, "expected rich valid WorldId corpus");
    assert!(malformed_rows.len() >= 20, "expected rich malformed WorldId corpus");

    let mut seen_modes = [false; 4];
    for row in &valid_rows {
        let s = row.get("raw").expect("valid.raw");
        let parsed = WorldId::parse(s).unwrap_or_else(|e| panic!("valid world `{s}` failed: {e}"));
        let printed = parsed.to_canonical_string();
        assert_eq!(&printed, s, "print(parse(s)) != s for `{s}`");
        assert_eq!(WorldId::parse(&printed).unwrap(), parsed, "parse(print(w)) != w");
        assert!(!printed.contains(':'), "printed world `{printed}` must be `:`-free (§6.4)");
        let expected_mode = match row.get("mode").map(String::as_str) {
            Some("Gym") => { seen_modes[0] = true; WorldMode::Gym }
            Some("ShadowPublic") => { seen_modes[1] = true; WorldMode::ShadowPublic }
            Some("ShadowOperator") => { seen_modes[2] = true; WorldMode::ShadowOperator }
            Some("Live") => { seen_modes[3] = true; WorldMode::Live }
            other => panic!("unexpected mode {other:?}"),
        };
        assert_eq!(parsed.mode(), expected_mode);
        let canon = parsed.to_canonical_bytes();
        assert_eq!(WorldId::from_canonical_bytes(&canon).unwrap(), parsed);
    }
    assert!(seen_modes.iter().all(|&b| b), "corpus must cover all 4 WorldId variants");

    for row in &malformed_rows {
        let s = row.get("raw").expect("malformed.raw");
        let reason = row.get("reason").map(String::as_str).unwrap_or("malformed");
        assert!(
            WorldId::parse(s).is_err(),
            "malformed world `{s}` ({reason}) MUST be rejected"
        );
    }
}

// ============================================================================
// Property and Metamorphic Invariants (BD-012)
// ============================================================================

#[test]
fn prop_schedule_independent_pairwise_reduction() {
    let mut rng = SplitMix64(0xBD00_0012_504F_0002);
    let n = 4096usize;
    let mut items: Vec<(CanonicalOrderKey, f64)> = Vec::with_capacity(n);
    for i in 0..n {
        let route = format!("SEG-{:03}", i / 32);
        let measure = ((i % 32) as i64) * 1000;
        // Include alternating large/small magnitudes so non-associative re-parenthesization would diverge.
        let val = match i % 4 {
            0 => 1e12 + (rng.next_u64() % 1000) as f64 * 1e-3,
            1 => -1e12 + (rng.next_u64() % 1000) as f64 * 1e-3,
            2 => 1e-4 * ((rng.next_u64() & 0xffff) as f64),
            _ => -1e-4 * ((rng.next_u64() & 0xffff) as f64),
        };
        items.push((CanonicalOrderKey { route, measure }, val));
    }

    let baseline = pairwise_sum_indexed(&items).expect("baseline pairwise sum");
    let baseline_bits = baseline.to_bits();
    let ordered_vals: Vec<f64> = items.iter().map(|(_, v)| *v).collect();
    assert_eq!(pairwise_sum_f64(&ordered_vals).unwrap().to_bits(), baseline_bits);

    for trial in 0..16 {
        let mut shuffled = items.clone();
        for i in (1..shuffled.len()).rev() {
            let j = (rng.next_u64() as usize) % (i + 1);
            shuffled.swap(i, j);
        }
        for workers in [1usize, 2, 8] {
            let got = pairwise_sum_parallel(&shuffled, workers).expect("parallel pairwise sum");
            assert_eq!(
                got.to_bits(),
                baseline_bits,
                "PO-NUM-2 bit drift on trial={trial}, workers={workers}"
            );
        }
    }

    // NaN inside a reduction must return typed ReduceError::NanEncountered.
    assert!(matches!(
        pairwise_sum_f64(&[1.0, f64::NAN, 2.0]),
        Err(ReduceError::NanEncountered { .. })
    ));
}

#[test]
fn prop_incremental_hashing_any_split() {
    let mut rng = SplitMix64(0xBD00_0012_1C2E_5017);
    let key = [0x42u8; 32];
    const CTX: &str = "fpline.test.incremental/v1";

    for len in [0usize, 1, 2, 63, 64, 65, 1023, 1024, 1025, 2048, 4097] {
        let data = blake3_pattern_input(len);
        let one_plain = hash(&data);
        let one_keyed = keyed_hash(key, &data);
        let one_derive = derive_key(CTX, &data);

        // Single-split sweep across representative cut points (including 0, 1, 64, 1024, len).
        let mut cuts = vec![0usize, len];
        for c in [1usize, 63, 64, 65, 1023, 1024, 1025, len / 2] {
            if c <= len {
                cuts.push(c);
            }
        }
        for cut in cuts {
            let (a, b) = data.split_at(cut);
            let mut hp = Hasher::new();
            hp.update(a).update(b);
            assert_eq!(hp.finalize(), one_plain, "plain split mismatch len={len} cut={cut}");

            let mut hk = Hasher::new_keyed(key);
            hk.update(a).update(b);
            assert_eq!(hk.finalize(), one_keyed, "keyed split mismatch len={len} cut={cut}");

            let mut hd = Hasher::new_derive_key(CTX);
            hd.update(a).update(b);
            assert_eq!(hd.finalize(), one_derive, "derive split mismatch len={len} cut={cut}");
        }

        // Random multi-chunk streaming split.
        let mut hp = Hasher::new();
        let mut hk = Hasher::new_keyed(key);
        let mut hd = Hasher::new_derive_key(CTX);
        let mut pos = 0usize;
        while pos < len {
            let step = 1 + ((rng.next_u64() as usize) % 257);
            let end = (pos + step).min(len);
            hp.update(&data[pos..end]);
            hk.update(&data[pos..end]);
            hd.update(&data[pos..end]);
            pos = end;
        }
        assert_eq!(hp.finalize(), one_plain);
        assert_eq!(hk.finalize(), one_keyed);
        assert_eq!(hd.finalize(), one_derive);
    }
}

#[test]
fn prop_domain_isolation_million_streams() {
    const STREAM_COUNT: u64 = 1_000_000;
    const HIDDEN_CTX: &str = "fpline.gym.hidden.meter_noise/v1";
    const OBS_CTX: &str = "fpline.pub.observable.meter_noise/v1";

    let mut hidden_keys: Vec<u64> = Vec::with_capacity(STREAM_COUNT as usize);
    let mut obs_keys: Vec<u64> = Vec::with_capacity(STREAM_COUNT as usize);

    // Zero-allocation stack buffer encoding ("meter_noise", MTR-id, gas_day).
    let mut sid = [0u8; 24];
    sid[..8].copy_from_slice(b"MTR-0001");
    for i in 0..STREAM_COUNT {
        sid[8..16].copy_from_slice(&i.to_le_bytes());
        sid[16..24].copy_from_slice(&(2027_0101u64 + (i % 365)).to_le_bytes());

        let hk = derive_philox4x32_key(HIDDEN_CTX, &sid);
        let ok = derive_philox4x32_key(OBS_CTX, &sid);
        hidden_keys.push((u64::from(hk[1]) << 32) | u64::from(hk[0]));
        obs_keys.push((u64::from(ok[1]) << 32) | u64::from(ok[0]));
    }

    hidden_keys.sort_unstable();
    obs_keys.sort_unstable();

    // Verify no internal duplicates inside either 10^6 key table.
    for w in hidden_keys.windows(2) {
        assert_ne!(w[0], w[1], "hidden domain internal 64-bit Philox key collision");
    }
    for w in obs_keys.windows(2) {
        assert_ne!(w[0], w[1], "observable domain internal 64-bit Philox key collision");
    }

    // Two-pointer sorted intersection: MUST be empty (zero hidden/observable overlap).
    let (mut i, mut j) = (0usize, 0usize);
    while i < hidden_keys.len() && j < obs_keys.len() {
        match hidden_keys[i].cmp(&obs_keys[j]) {
            std::cmp::Ordering::Equal => {
                panic!(
                    "ADR-RNG-01 domain isolation breach: truncated 64-bit Philox key 0x{:016x} collided between hidden and observable domains",
                    hidden_keys[i]
                );
            }
            std::cmp::Ordering::Less => i += 1,
            std::cmp::Ordering::Greater => j += 1,
        }
    }
}

#[test]
fn prop_map_order_invariance() {
    let mut rng = SplitMix64(0xBD00_0012_B7EE_0001);
    let pairs: Vec<(String, Vec<u8>)> = (0..256)
        .map(|i| (format!("k-{i:04}"), format!("val-{i}-{}", i * 17).into_bytes()))
        .collect();

    let base_map: BTreeMap<String, Vec<u8>> = pairs.iter().cloned().collect();
    let base_bytes = encode_canonical_map(&base_map);
    let base_digest = hash(&base_bytes);

    for trial in 0..32 {
        let mut perm = pairs.clone();
        for i in (1..perm.len()).rev() {
            let j = (rng.next_u64() as usize) % (i + 1);
            perm.swap(i, j);
        }
        let map: BTreeMap<String, Vec<u8>> = perm.into_iter().collect();
        let bytes = encode_canonical_map(&map);
        assert_eq!(bytes, base_bytes, "canonical map bytes drifted on trial {trial}");
        assert_eq!(hash(&bytes), base_digest);
    }
}

// ============================================================================
// Golden KA-SUB-12 10^4-input `det` Corpus Verification (GATE-DET-01)
// ============================================================================

#[test]
fn golden_ka_sub_12_ten_thousand_inputs() {
    let dir = repo_root().join("fixtures/golden/det/ka-sub-12");
    let inputs_bytes = fs::read(dir.join("inputs.bin")).expect("read KA-SUB-12 inputs.bin");
    let manifest_text =
        fs::read_to_string(dir.join("manifest.toml")).expect("read KA-SUB-12 manifest.toml");
    let kv = parse_simple_toml_kv(&manifest_text);

    // 1. Verify pinned input digests before running.
    let actual_in_b3 = hash(&inputs_bytes).to_prefixed_hex();
    let actual_in_sha = sha256_hex(&inputs_bytes);
    assert_eq!(
        actual_in_b3,
        *kv.get("inputs_blake3").expect("inputs_blake3"),
        "KA-SUB-12 inputs.bin BLAKE3 pin mismatch"
    );
    assert_eq!(
        actual_in_sha,
        *kv.get("inputs_sha256").expect("inputs_sha256"),
        "KA-SUB-12 inputs.bin SHA-256 pin mismatch"
    );

    // 2. Parse header & verify 10,000 records.
    assert!(inputs_bytes.len() >= 16);
    assert_eq!(&inputs_bytes[0..8], b"FPLNKA12", "bad KA-SUB-12 magic");
    let version = u32::from_le_bytes([inputs_bytes[8], inputs_bytes[9], inputs_bytes[10], inputs_bytes[11]]);
    let count = u32::from_le_bytes([inputs_bytes[12], inputs_bytes[13], inputs_bytes[14], inputs_bytes[15]]) as usize;
    assert_eq!(version, 1);
    assert_eq!(count, 10_000);
    assert_eq!(inputs_bytes.len(), 16 + count * 24);

    // 3. Evaluate all 10,000 inputs and hash deterministic 9-byte tagged outputs.
    let mut out_hasher = Hasher::new();
    let mut op_counts = [0usize; 7];
    for idx in 0..count {
        let off = 16 + idx * 24;
        let opcode = inputs_bytes[off];
        let op = DetOp::from_ka_sub_12_opcode(opcode)
            .unwrap_or_else(|| panic!("invalid opcode {opcode} at index {idx}"));
        op_counts[opcode as usize] += 1;
        let a_bits = u64::from_le_bytes(inputs_bytes[off + 8..off + 16].try_into().unwrap());
        let b_bits = u64::from_le_bytes(inputs_bytes[off + 16..off + 24].try_into().unwrap());
        let out = eval_ka_sub_12_op(op, f64::from_bits(a_bits), f64::from_bits(b_bits))
            .unwrap_or_else(|e| panic!("KA-SUB-12 unexpected DetError at index {idx} ({op}): {e}"));
        assert!(!out.is_nan(), "KA-SUB-12 produced NaN at index {idx} ({op})");
        let mut rec = [0u8; 9];
        rec[0] = 0;
        rec[1..9].copy_from_slice(&out.to_bits().to_le_bytes());
        out_hasher.update(&rec);
    }
    assert!(
        op_counts.iter().all(|&c| c >= 1400),
        "all 7 det functions must be well-represented in KA-SUB-12: {op_counts:?}"
    );

    let actual_out_b3 = out_hasher.finalize().to_prefixed_hex();
    let expected_out_b3 = kv
        .get("expected_output_blake3")
        .expect("expected_output_blake3 in manifest.toml");
    assert_eq!(
        &actual_out_b3, expected_out_b3,
        "KA-SUB-12 10^4-input output digest mismatch (expected {expected_out_b3}, got {actual_out_b3})"
    );
}

/// Ignored read-only golden generator for KA-SUB-12 (PeachKite #40326).
/// Prints the observed `libm = "=0.2.16"` (`default-features = false`) output digest
/// and domain-edge bit patterns to stdout; never modifies `manifest.toml`.
#[test]
#[ignore = "manual KA-SUB-12 golden generator (read-only; never writes manifest.toml)"]
fn ka_sub_12_generate_golden_digest() {
    let dir = repo_root().join("fixtures/golden/det/ka-sub-12");
    let inputs_bytes = fs::read(dir.join("inputs.bin")).expect("read KA-SUB-12 inputs.bin");
    assert_eq!(&inputs_bytes[0..8], b"FPLNKA12");
    let count = u32::from_le_bytes([inputs_bytes[12], inputs_bytes[13], inputs_bytes[14], inputs_bytes[15]]) as usize;
    assert_eq!(count, 10_000);
    assert_eq!(inputs_bytes.len(), 16 + count * 24);

    let mut out_bytes = Vec::with_capacity(count * 9);
    for idx in 0..count {
        let off = 16 + idx * 24;
        let op = DetOp::from_ka_sub_12_opcode(inputs_bytes[off]).expect("valid opcode");
        let a_bits = u64::from_le_bytes(inputs_bytes[off + 8..off + 16].try_into().unwrap());
        let b_bits = u64::from_le_bytes(inputs_bytes[off + 16..off + 24].try_into().unwrap());
        let out = eval_ka_sub_12_op(op, f64::from_bits(a_bits), f64::from_bits(b_bits))
            .unwrap_or_else(|e| panic!("unexpected error at index {idx} ({op}): {e}"));
        assert!(!out.is_nan(), "NaN at index {idx} ({op})");
        out_bytes.push(0u8);
        out_bytes.extend_from_slice(&out.to_bits().to_le_bytes());
    }

    let out_b3 = hash(&out_bytes).to_prefixed_hex();
    let out_sha = sha256_hex(&out_bytes);
    let in_b3 = hash(&inputs_bytes).to_prefixed_hex();
    let in_sha = sha256_hex(&inputs_bytes);
    let exp_max = exp(f64::from_bits(0x4086_2e42_fefa_39ef)).unwrap();
    let ln_sub = ln(MIN_POSITIVE_SUBNORMAL_F64).unwrap();
    println!("KA_SUB_12_INPUTS_BLAKE3={in_b3}");
    println!("KA_SUB_12_INPUTS_SHA256={in_sha}");
    println!("KA_SUB_12_OUTPUT_BLAKE3={out_b3}");
    println!("KA_SUB_12_OUTPUT_SHA256={out_sha}");
    println!("KA_SUB_12_EXP_MAX_FINITE_BITS=0x{:016x}", exp_max.to_bits());
    println!("KA_SUB_12_LN_MIN_SUBNORMAL_BITS=0x{:016x}", ln_sub.to_bits());
}

// ============================================================================
// Negative Tests: Classification, ThreadVariant Exclusion, D-12 / L-6
// ============================================================================

#[test]
fn neg_unclassified_field_and_thread_variant_excluded() {
    // Every public output type in fpline-core must be fully classified and authoritative-safe (AC3).
    let schemas = all_core_output_schemas();
    assert!(schemas.len() >= 25, "expected all public output types registered");
    for s in &schemas {
        validate_output_schema(s, true)
            .unwrap_or_else(|e| panic!("core schema `{}` failed INV-SUB-23: {e:?}", s.type_name));
    }

    // Negative: unclassified_field fails classification check.
    let bad_unclassified = OutputSchema {
        type_name: "SyntheticOutput",
        authoritative: true,
        fields: vec![
            FieldClass::classified("id", OutputClass::Exact),
            FieldClass::unclassified("mystery_metric"),
        ],
    };
    let errs = validate_output_schema(&bad_unclassified, true)
        .expect_err("unclassified field MUST fail schema validation");
    assert!(
        errs.iter().any(|e| matches!(
            e,
            SchemaClassificationError::UnclassifiedField {
                field_name: "mystery_metric",
                ..
            }
        )),
        "expected UnclassifiedField diagnostic, got: {errs:?}"
    );

    // Negative: ThreadVariant rejected from certification, scoring, and authority.
    assert!(!OutputClass::ThreadVariant.is_certifiable());
    assert!(!OutputClass::ThreadVariant.is_scorable());
    assert!(!OutputClass::ThreadVariant.is_authoritative());
    assert!(OutputClass::Exact.is_certifiable() && OutputClass::BitwisePortable.is_certifiable());
    assert!(OutputClass::DeterministicPerIsa.requires_tolerance_row());

    let tv_schema = OutputSchema {
        type_name: "SyntheticAuthoritative",
        authoritative: true,
        fields: vec![
            FieldClass::classified("digest", OutputClass::BitwisePortable),
            FieldClass::classified("elapsed_ns", OutputClass::ThreadVariant),
        ],
    };
    let tv_errs = validate_output_schema(&tv_schema, true)
        .expect_err("ThreadVariant in authoritative schema MUST fail");
    assert!(tv_errs.iter().any(|e| matches!(
        e,
        SchemaClassificationError::ThreadVariantInAuthority {
            field_name: "elapsed_ns",
            ..
        }
    )));

    // Compile-time marker wrappers: Exact and BitwisePortable expose `as_certified_ref`;
    // ThreadVariant only exposes diagnostic inspection.
    let exact_val: Classified<u64, Exact> = Classified::new(42);
    let portable_val: Classified<f64, BitwisePortable> = Classified::new(1.0);
    let diag_val: Classified<u64, ThreadVariant> = Classified::new(99);
    assert_eq!(*exact_val.as_certified_ref(), 42);
    assert_eq!(portable_val.as_certified_ref().to_bits(), 1.0_f64.to_bits());
    assert_eq!(*diag_val.as_diagnostic_ref(), 99);
    assert_eq!(diag_val.output_class(), OutputClass::ThreadVariant);
}

#[test]
fn neg_no_lift_row_and_no_frankensim_deps() {
    let root = repo_root();
    let lifts_text = fs::read_to_string(root.join("registries/lifts.toml"))
        .expect("read registries/lifts.toml");
    // Strip comments so policy comments mentioning fs-blake3/fs-math do not false-positive,
    // and assert zero [[lift]] rows exist for hash/det/fpline-core (L-6).
    let non_comment: String = lifts_text
        .lines()
        .filter(|l| !l.trim_start().starts_with('#'))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        !non_comment.contains("[[lift]]"),
        "M0 registries/lifts.toml must carry zero [[lift]] rows (L-6, D-12)"
    );
    assert!(!non_comment.contains("fs-blake3") && !non_comment.contains("fs-math"));

    // Confirm crates/fpline-core/Cargo.toml carries only FD-CORE-00 (portable blake3 + libm)
    // and zero frankensim/asupersync/fsqlite/rand/serde dependencies.
    let manifest = fs::read_to_string(root.join("crates/fpline-core/Cargo.toml"))
        .expect("read crates/fpline-core/Cargo.toml");
    for forbidden in ["fs-blake3", "fs-math", "frankensim", "asupersync", "fsqlite", "rand", "serde"] {
        assert!(
            !manifest.contains(forbidden),
            "crates/fpline-core/Cargo.toml must not reference `{forbidden}`"
        );
    }
    assert!(manifest.contains("blake3 = { version = \"=1.8.8\""));
    assert!(manifest.contains("\"pure\""));
    assert!(manifest.contains("libm = { version = \"=0.2.16\", default-features = false }"));
}
