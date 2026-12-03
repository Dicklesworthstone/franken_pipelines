#![forbid(unsafe_code)]

//! Cargo integration test wrapper and compiled probe entrypoints for
//! `tests/e2e/bd-012-core-determinism.sh` (BD-012, GATE-DET-01 M0 scope,
//! adapted to upstream `fpline-core` with REVIEW-falsepass-3 12.1–12.5 fixes).
//!
//! Keeps the exact `bd012_probe_ka_sub_12` probe name and `BD012_JSON:` payload shape
//! required by `.github/workflows/ci.yml:193-195`.

#[allow(dead_code)]
#[path = "../../../xtask/tests/common/mod.rs"]
mod common;

#[path = "../../../data/fixtures/bd-012/world_id_cases.rs"]
mod world_id_cases;

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;

use fpline_core::det::{atan2, cbrt, cos, exp, ln, pow, sin};
use fpline_core::determinism::{ClassifiedOutput, OutputClass};
use fpline_core::hash::{Digest, Hasher, derive_key, hash, keyed_hash};
use fpline_core::ids::IdError;
use fpline_core::numeric::{CanonicalF64, NumericError, canonical_sum};
use fpline_core::world::WorldId;

const PINNED_BLAKE3_VECTORS_SHA256: &str =
    "dcb91ea8accc77e6d6e632af7cdc1a99a9f3ae78cf648da595c7d064db32f624";
const OFFICIAL_BLAKE3_CONTEXT: &str = "BLAKE3 2019-12-27 16:29:52 test vectors context";
const MIN_POSITIVE_SUBNORMAL_F64: f64 = f64::from_bits(1);

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("crates/fpline-core sits two levels below repository root")
        .to_path_buf()
}

fn sha256_hex(data: &[u8]) -> String {
    const K: [u32; 64] = [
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
    let mut h: [u32; 8] = [
        0x6a09_e667, 0xbb67_ae85, 0x3c6e_f372, 0xa54f_f53a, 0x510e_527f, 0x9b05_688c, 0x1f83_d9ab,
        0x5be0_cd19,
    ];
    let bit_len = (data.len() as u64) * 8;
    let mut msg = Vec::with_capacity((data.len() + 9).div_ceil(64) * 64);
    msg.extend_from_slice(data);
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());
    for chunk in msg.as_chunks::<64>().0 {
        let mut w = [0u32; 64];
        for (i, slot) in w.iter_mut().take(16).enumerate() {
            let off = i * 4;
            *slot = u32::from_be_bytes([chunk[off], chunk[off + 1], chunk[off + 2], chunk[off + 3]]);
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
        for (dst, add) in h.iter_mut().zip([a, b, c, d, e, f, g, hh]) {
            *dst = dst.wrapping_add(add);
        }
    }
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(64);
    for word in h {
        for b in word.to_be_bytes() {
            out.push(HEX[(b >> 4) as usize] as char);
            out.push(HEX[(b & 0x0f) as usize] as char);
        }
    }
    out
}

fn blake3_pattern(len: usize) -> Vec<u8> {
    (0..len).map(|i| (i % 251) as u8).collect()
}

fn extract_json_str(rest: &str) -> String {
    let s = rest.trim().trim_end_matches(',').trim();
    assert!(s.starts_with('"') && s.ends_with('"'));
    s[1..s.len() - 1].to_owned()
}

fn eval_ka_sub_12_opcode(opcode: u8, a: f64, b: f64) -> Result<f64, NumericError> {
    match opcode {
        0 => exp(a),
        1 => ln(a),
        2 => pow(a, b),
        3 => sin(a),
        4 => cos(a),
        5 => atan2(a, b),
        6 => cbrt(a),
        _ => panic!("invalid KA-SUB-12 opcode {opcode}"),
    }
}

// ============================================================================
// Ignored compiled probes invoked by `tests/e2e/bd-012-core-determinism.sh`
// and `.github/workflows/ci.yml:193`
// ============================================================================

#[test]
#[ignore = "probe invoked by tests/e2e/bd-012-core-determinism.sh"]
fn bd012_probe_blake3_vectors() {
    let path = repo_root().join("crates/fpline-core/fixtures/blake3/test_vectors.json");
    let text = fs::read_to_string(&path).expect("read blake3/test_vectors.json");

    let mut key_str = None::<String>;
    let mut ctx_str = None::<String>;
    let mut cur_len = None::<usize>;
    let mut cur_hash = None::<String>;
    let mut cur_keyed = None::<String>;
    let mut cur_derive = None::<String>;
    let mut cases: Vec<(usize, String, String, String)> = Vec::new();

    for line in text.lines() {
        let t = line.trim();
        if let Some(r) = t.strip_prefix("\"key\":") {
            key_str = Some(extract_json_str(r));
        } else if let Some(r) = t.strip_prefix("\"context_string\":") {
            ctx_str = Some(extract_json_str(r));
        } else if let Some(r) = t.strip_prefix("\"input_len\":") {
            cur_len = Some(r.trim().trim_end_matches(',').parse().unwrap());
        } else if let Some(r) = t.strip_prefix("\"hash\":") {
            cur_hash = Some(extract_json_str(r)[..64].to_owned());
        } else if let Some(r) = t.strip_prefix("\"keyed_hash\":") {
            cur_keyed = Some(extract_json_str(r)[..64].to_owned());
        } else if let Some(r) = t.strip_prefix("\"derive_key\":") {
            cur_derive = Some(extract_json_str(r)[..64].to_owned());
        }
        if let (Some(l), Some(h), Some(k), Some(d)) = (
            cur_len,
            cur_hash.as_ref(),
            cur_keyed.as_ref(),
            cur_derive.as_ref(),
        ) {
            cases.push((l, h.clone(), k.clone(), d.clone()));
            cur_len = None;
            cur_hash = None;
            cur_keyed = None;
            cur_derive = None;
        }
    }

    let key_s = key_str.expect("key");
    let mut key = [0u8; 32];
    key.copy_from_slice(key_s.as_bytes());
    let ctx = ctx_str.expect("context_string");
    assert_eq!(ctx, OFFICIAL_BLAKE3_CONTEXT);

    let mut agg = Hasher::new();
    let mut empty_hash = String::new();
    for (len, exp_h, exp_k, exp_d) in &cases {
        let input = blake3_pattern(*len);
        let h = hash(&input);
        let k = keyed_hash(&key, &input);
        let d = Digest::from_bytes(derive_key(OFFICIAL_BLAKE3_CONTEXT, &input));
        assert_eq!(&h.to_hex(), exp_h, "hash mismatch len={len}");
        assert_eq!(&k.to_hex(), exp_k, "keyed_hash mismatch len={len}");
        assert_eq!(&d.to_hex(), exp_d, "derive_key mismatch len={len}");
        if *len == 0 {
            empty_hash = h.to_hex();
        }
        agg.update(h.as_bytes())
            .update(k.as_bytes())
            .update(d.as_bytes());
    }

    let agg_digest = format!("blake3:{}", agg.finalize().to_hex());
    println!(
        "BD012_JSON:{{\"verdict\":\"PASS\",\"vectors\":{},\"modes\":3,\"empty_hash\":\"{}\",\"all_outputs_blake3\":\"{}\",\"expected_vectors_sha256\":\"{}\"}}",
        cases.len(),
        empty_hash,
        agg_digest,
        PINNED_BLAKE3_VECTORS_SHA256
    );
}

fn strip_toml_comment(raw: &str) -> &str {
    let mut in_quotes = false;
    let mut escaped = false;
    for (idx, ch) in raw.char_indices() {
        if in_quotes {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_quotes = false;
            }
        } else if ch == '"' {
            in_quotes = true;
        } else if ch == '#' {
            return &raw[..idx];
        }
    }
    raw
}

fn manifest_string(manifest: &str, wanted: &str) -> String {
    manifest.lines().find_map(|line| {
        let (key, value) = strip_toml_comment(line).split_once('=')?;
        (key.trim() == wanted).then(|| extract_json_str(value))
    }).unwrap_or_else(|| panic!("missing manifest pin {wanted}"))
}

fn opcode_name(opcode: u8) -> &'static str {
    match opcode {
        0 => "exp",
        1 => "ln",
        2 => "pow",
        3 => "sin",
        4 => "cos",
        5 => "atan2",
        6 => "cbrt",
        _ => panic!("invalid KA-SUB-12 opcode {opcode}"),
    }
}

#[derive(Clone, Copy, Default)]
struct UlpStats {
    count: usize,
    differing: usize,
    max_ulp: u64,
    first_difference: Option<(usize, u64, u64)>,
    violations: usize,
    first_violation: Option<(usize, u64, u64)>,
}

fn ulp_distance(expected: u64, observed: u64) -> u64 {
    let sign = 1u64 << 63;
    let rank = |bits| if bits & sign == 0 { sign + bits } else { sign - (bits & !sign) };
    rank(expected).abs_diff(rank(observed))
}

fn exact_ka_result(opcode: u8, a: f64, b: f64, expected_bits: u64) -> bool {
    expected_bits == 0 || match opcode {
        0 | 3 | 4 | 6 => a == 0.0,
        1 => a == 1.0,
        2 => a == 0.0 || a == 1.0 || b == 0.0,
        5 => a == 0.0 || b == 0.0,
        _ => unreachable!(),
    }
}

fn ka_mpfr_agreement(dir: &Path, inputs: &[u8], observed: &[u8]) -> (bool, String) {
    let manifest = fs::read_to_string(dir.join("mpfr-oracle.toml")).expect("read MPFR oracle pins");
    let oracle = fs::read(dir.join("mpfr-answers.bin")).expect("read independent MPFR answers");
    assert_eq!(manifest_string(&manifest, "inputs_sha256"), sha256_hex(inputs));
    assert_eq!(manifest_string(&manifest, "answers_sha256"), sha256_hex(&oracle));
    let oracle_digest = format!("blake3:{}", hash(&oracle).to_hex());
    assert_eq!(manifest_string(&manifest, "answers_blake3"), oracle_digest);
    assert_eq!(observed.len(), 90_000);
    assert_eq!(oracle.len(), observed.len());
    let (input_rows, input_tail) = inputs[16..].as_chunks::<24>();
    let (oracle_rows, oracle_tail) = oracle.as_chunks::<9>();
    let (observed_rows, observed_tail) = observed.as_chunks::<9>();
    assert!(input_tail.is_empty(), "partial KA-SUB-12 input record");
    assert!(oracle_tail.is_empty(), "partial KA-SUB-12 oracle record");
    assert!(observed_tail.is_empty(), "partial KA-SUB-12 observed record");
    let mut stats = [UlpStats::default(); 7];
    for (index, ((input, want), got)) in input_rows.iter().zip(oracle_rows).zip(observed_rows).enumerate() {
        assert_eq!((want[0], got[0]), (0, 0), "output tag at index {index}");
        let expected = u64::from_le_bytes(want[1..].try_into().unwrap());
        let actual = u64::from_le_bytes(got[1..].try_into().unwrap());
        assert!(CanonicalF64::new(f64::from_bits(expected)).is_ok(), "oracle bits at index {index}");
        let opcode = input[0];
        let row = &mut stats[usize::from(opcode)];
        row.count += 1;
        if expected == actual {
            continue;
        }
        let distance = ulp_distance(expected, actual);
        let a = f64::from_le_bytes(input[8..16].try_into().unwrap());
        let b = f64::from_le_bytes(input[16..24].try_into().unwrap());
        let difference = (index, expected, actual);
        row.differing += 1;
        row.max_ulp = row.max_ulp.max(distance);
        row.first_difference.get_or_insert(difference);
        if distance > 1 || exact_ka_result(opcode, a, b, expected) {
            row.violations += 1;
            row.first_violation.get_or_insert(difference);
        }
    }
    let format_difference = |difference: Option<(usize, u64, u64)>| {
        difference.map_or_else(|| "null".to_owned(), |(index, expected, observed)| format!(
            "{{\"index\":{index},\"expected_bits\":\"0x{expected:016x}\",\"observed_bits\":\"0x{observed:016x}\"}}"
        ))
    };
    for (index, row) in (0u8..7).zip(stats) {
        let opcode = opcode_name(index);
        println!(
            "KA_SUB_12_ULP:{{\"opcode\":\"{opcode}\",\"count\":{},\"differing\":{},\"max_ulp\":{},\"violations\":{},\"first_difference\":{},\"first_violation\":{}}}",
            row.count, row.differing, row.max_ulp, row.violations,
            format_difference(row.first_difference), format_difference(row.first_violation)
        );
    }
    assert_eq!(stats.iter().map(|row| row.count).sum::<usize>(), 10_000);
    (stats.iter().all(|row| row.violations == 0), oracle_digest)
}

#[test]
fn bd012_exact_float_classes_and_ulp_distance() {
    assert_eq!(ulp_distance((-f64::from_bits(1)).to_bits(), 0), 1);
    assert_eq!(ulp_distance((-1.0_f64).to_bits(), (-1.0_f64).to_bits() + 2), 2);
    assert_eq!(ulp_distance(1.0_f64.to_bits(), 1.0_f64.to_bits() + 1), 1);
    for opcode in 0..7 {
        for value in [f64::INFINITY, f64::NEG_INFINITY] {
            assert_eq!(eval_ka_sub_12_opcode(opcode, value, 1.0), Err(NumericError::NonFinite));
        }
        for nan in [f64::NAN, f64::from_bits(0xfff8_0000_0000_0001)] {
            assert_eq!(eval_ka_sub_12_opcode(opcode, nan, 1.0), Err(NumericError::NaN));
        }
    }
    for (opcode, argument, other, exact) in [
        (0, -0.0, 1.0, 1.0_f64), (1, 1.0, 0.0, 0.0), (2, -0.0, 3.0, 0.0),
        (3, -0.0, 0.0, 0.0), (4, -0.0, 0.0, 1.0), (5, -0.0, 1.0, 0.0),
        (6, -0.0, 0.0, 0.0), (6, -8.0, 0.0, -2.0),
    ] {
        assert_eq!(eval_ka_sub_12_opcode(opcode, argument, other).unwrap().to_bits(), exact.to_bits());
    }
    for (argument, exact) in [(0.0_f64, 0.0_f64), (-0.0, -0.0), (4.0, 2.0), (f64::INFINITY, f64::INFINITY)] {
        assert_eq!(argument.sqrt().to_bits(), exact.to_bits());
    }
    assert!(f64::NAN.sqrt().is_nan());
    assert!(f64::NEG_INFINITY.sqrt().is_nan());
}

#[test]
#[ignore = "probe invoked by tests/e2e/bd-012-core-determinism.sh and .github/workflows/ci.yml:200"]
fn bd012_probe_ka_sub_12() {
    let dir = repo_root().join("fixtures/golden/det/ka-sub-12");
    let inputs_bytes = fs::read(dir.join("inputs.bin")).expect("read inputs.bin");
    let manifest_text = fs::read_to_string(dir.join("manifest.toml")).expect("read manifest.toml");
    assert_eq!(&inputs_bytes[0..8], b"FPLNKA12");
    assert_eq!(u32::from_le_bytes(inputs_bytes[8..12].try_into().unwrap()), 1);
    let count = u32::from_le_bytes(inputs_bytes[12..16].try_into().unwrap()) as usize;
    assert_eq!(count, 10_000);
    assert_eq!(inputs_bytes.len(), 16 + count * 24);

    let in_b3 = format!("blake3:{}", hash(&inputs_bytes).to_hex());
    let in_sha = sha256_hex(&inputs_bytes);
    let mut out_bytes = Vec::with_capacity(count * 9);
    for idx in 0..count {
        let off = 16 + idx * 24;
        let opcode = inputs_bytes[off];
        let a_bits = u64::from_le_bytes(inputs_bytes[off + 8..off + 16].try_into().unwrap());
        let b_bits = u64::from_le_bytes(inputs_bytes[off + 16..off + 24].try_into().unwrap());
        let out = eval_ka_sub_12_opcode(opcode, f64::from_bits(a_bits), f64::from_bits(b_bits))
            .unwrap_or_else(|e| panic!("KA-SUB-12 error at idx={idx} op={opcode}: {e}"));
        assert!(CanonicalF64::new(out).is_ok(), "non-canonical output at {idx}");
        out_bytes.push(0u8);
        out_bytes.extend_from_slice(&out.to_bits().to_le_bytes());
    }
    if let Some(path) = std::env::var_os("FPLINE_KA_SUB_12_OUTPUT") {
        fs::File::create_new(path).and_then(|mut file| file.write_all(&out_bytes))
            .expect("write ordered KA-SUB-12 output to a new file");
    }
    let (mpfr_ok, mpfr_digest) = ka_mpfr_agreement(&dir, &inputs_bytes, &out_bytes);

    // Parse [[delta_record]] array cleanly (never via flat map overwrite) and reconstruct
    // pre-upstream 90000-byte output by flipping ONLY the listed records back to old_output_bits.
    let mut delta_recs: Vec<std::collections::BTreeMap<String, String>> = Vec::new();
    let mut in_delta_rec = false;
    for raw_line in manifest_text.lines() {
        let line = strip_toml_comment(raw_line).trim();
        if line.is_empty() {
            continue;
        }
        if line == "[[delta_record]]" {
            in_delta_rec = true;
            delta_recs.push(std::collections::BTreeMap::new());
            continue;
        }
        if line.starts_with('[') {
            in_delta_rec = false;
            continue;
        }
        if in_delta_rec
            && let Some((k, v)) = line.split_once('=')
        {
            let val = v.trim();
            let unq = if val.starts_with('"') && val.ends_with('"') && val.len() >= 2 {
                val[1..val.len() - 1].to_owned()
            } else {
                val.to_owned()
            };
            delta_recs.last_mut().unwrap().insert(k.trim().to_owned(), unq);
        }
    }
    let parse_hex = |s: &str| {
        u64::from_str_radix(s.strip_prefix("0x").expect("0x hex"), 16).expect("valid hex u64")
    };
    let mut prior_out = out_bytes.clone();
    let mut seen_delta = std::collections::BTreeSet::new();
    for rec in &delta_recs {
        let idx: usize = rec["index"].parse().expect("delta index");
        assert!(seen_delta.insert(idx), "duplicate delta index {idx}");
        let off = 16 + idx * 24;
        assert_eq!(opcode_name(inputs_bytes[off]), rec["opcode"]);
        let a_bits = u64::from_le_bytes(inputs_bytes[off + 8..off + 16].try_into().unwrap());
        let b_bits = u64::from_le_bytes(inputs_bytes[off + 16..off + 24].try_into().unwrap());
        assert_eq!(a_bits, parse_hex(&rec["arg_a_bits"]));
        assert_eq!(b_bits, parse_hex(&rec["arg_b_bits"]));
        let out_off = idx * 9;
        let cur_bits = u64::from_le_bytes(out_bytes[out_off + 1..out_off + 9].try_into().unwrap());
        assert_eq!(cur_bits, parse_hex(&rec["new_output_bits"]));
        let old_bits = parse_hex(&rec["old_output_bits"]);
        assert_ne!(old_bits, cur_bits);
        prior_out[out_off + 1..out_off + 9].copy_from_slice(&old_bits.to_le_bytes());
    }
    let prior_b3 = format!("blake3:{}", hash(&prior_out).to_hex());
    let prior_sha = sha256_hex(&prior_out);
    let delta_cnt = delta_recs.len();

    let out_b3 = format!("blake3:{}", hash(&out_bytes).to_hex());
    let out_sha = sha256_hex(&out_bytes);
    let exp_max_bits = exp(f64::from_bits(0x4086_2e42_fefa_39ef))
        .unwrap()
        .to_bits();
    let ln_sub_bits = ln(MIN_POSITIVE_SUBNORMAL_F64).unwrap().to_bits();
    let verdict = if mpfr_ok { "PASS" } else { "FAIL" };
    println!(
        "BD012_JSON:{{\"verdict\":\"{verdict}\",\"count\":{count},\"inputs_blake3\":\"{in_b3}\",\"inputs_sha256\":\"{in_sha}\",\"output_blake3\":\"{out_b3}\",\"output_sha256\":\"{out_sha}\",\"prior_output_blake3\":\"{prior_b3}\",\"prior_output_sha256\":\"{prior_sha}\",\"delta_verified_count\":{delta_cnt},\"exp_max_finite_bits\":\"0x{exp_max_bits:016x}\",\"ln_min_subnormal_bits\":\"0x{ln_sub_bits:016x}\",\"mpfr_within_bound\":{mpfr_ok},\"mpfr_answers_blake3\":\"{mpfr_digest}\"}}"
    );
    assert!(mpfr_ok, "KA-SUB-12 exceeded the MPFR comparison bound; see KA_SUB_12_ULP rows");
}

#[test]
#[ignore = "probe invoked by tests/e2e/bd-012-core-determinism.sh (REVIEW-falsepass-3 12.2)"]
fn bd012_probe_sqrt_anchor() {
    // Python owns the input set and passes hex u64 bit lines via FPLINE_SQRT_INPUTS_FILE.
    let path = std::env::var("FPLINE_SQRT_INPUTS_FILE")
        .expect("FPLINE_SQRT_INPUTS_FILE must be provided by the e2e sqrt oracle");
    let text = fs::read_to_string(&path).expect("read FPLINE_SQRT_INPUTS_FILE");
    let mut pairs = Vec::new();
    for raw in text.lines() {
        let s = raw.trim();
        if s.is_empty() {
            continue;
        }
        let hex_body = s.strip_prefix("0x").unwrap_or(s);
        let in_bits = u64::from_str_radix(hex_body, 16)
            .unwrap_or_else(|e| panic!("invalid hex input `{s}`: {e}"));
        let out = f64::from_bits(in_bits).sqrt();
        let canon = CanonicalF64::new(out)
            .unwrap_or_else(|e| panic!("sqrt(0x{in_bits:016x}) non-canonical: {e}"));
        pairs.push(format!(
            "[\"0x{in_bits:016x}\",\"0x{:016x}\"]",
            canon.to_bits()
        ));
    }
    assert!(
        !pairs.is_empty(),
        "FPLINE_SQRT_INPUTS_FILE contained zero inputs"
    );
    println!(
        "BD012_JSON:{{\"verdict\":\"PASS\",\"count\":{},\"pairs\":[{}]}}",
        pairs.len(),
        pairs.join(",")
    );
}

#[test]
#[ignore = "probe invoked by tests/e2e/bd-012-core-determinism.sh"]
fn bd012_probe_properties() {
    // 1. Schedule-independent canonical_sum across 1, 2, 8 workers + shuffled order.
    let items: Vec<(u32, f64)> = (0..2048u32)
        .map(|i| {
            let val = if i % 2 == 0 {
                1e10 + f64::from(i % 500) * 0.01
            } else {
                -1e10 + f64::from(i % 500) * 0.01
            };
            (i, val)
        })
        .collect();
    let base_bits = canonical_sum(items.clone()).unwrap().to_bits();
    for workers in [1usize, 2, 8] {
        let mut collected = thread::scope(|scope| {
            let handles: Vec<_> = (0..workers)
                .map(|w| {
                    let slice = &items;
                    scope.spawn(move || {
                        slice
                            .iter()
                            .skip(w)
                            .step_by(workers)
                            .copied()
                            .collect::<Vec<_>>()
                    })
                })
                .collect();
            handles
                .into_iter()
                .rev()
                .flat_map(|h| h.join().unwrap())
                .collect::<Vec<_>>()
        });
        collected.reverse();
        assert_eq!(canonical_sum(collected).unwrap().to_bits(), base_bits);
    }

    // 2. Duplicate-key permutation refusal (REVIEW-falsepass-3 12.4).
    for perm in [
        [("k", 1e16), ("k", -1e16), ("k", 1.0)],
        [("k", 1e16), ("k", 1.0), ("k", -1e16)],
        [("k", -1e16), ("k", 1e16), ("k", 1.0)],
        [("k", -1e16), ("k", 1.0), ("k", 1e16)],
        [("k", 1.0), ("k", 1e16), ("k", -1e16)],
        [("k", 1.0), ("k", -1e16), ("k", 1e16)],
    ] {
        assert_eq!(
            canonical_sum(perm),
            Err(NumericError::DuplicateCanonicalIndex)
        );
    }

    // 3. NaN rejection across det ops + sqrt (REVIEW-falsepass-3 12.4).
    assert_eq!(exp(f64::NAN), Err(NumericError::NaN));
    assert_eq!(ln(f64::NAN), Err(NumericError::NaN));
    assert_eq!(pow(f64::NAN, 2.0), Err(NumericError::NaN));
    assert_eq!(pow(2.0, f64::NAN), Err(NumericError::NaN));
    assert_eq!(atan2(f64::NAN, 1.0), Err(NumericError::NaN));
    assert_eq!(atan2(1.0, f64::NAN), Err(NumericError::NaN));
    assert_eq!(CanonicalF64::new(f64::NAN.sqrt()), Err(NumericError::NaN));

    // 4. Incremental BLAKE3 hashing across 1024-byte chunk boundary.
    let sample = blake3_pattern(2051);
    let one = hash(&sample);
    let mut h = Hasher::new();
    h.update(&sample[..1023])
        .update(&sample[1023..1025])
        .update(&sample[1025..]);
    assert_eq!(h.finalize(), one);

    // 5. 10^6 stream domain isolation at 64-bit Philox key width.
    const N: u64 = 1_000_000;
    let mut hk_all = Vec::with_capacity(N as usize);
    let mut ok_all = Vec::with_capacity(N as usize);
    let mut sid = [0u8; 24];
    sid[..8].copy_from_slice(b"MTR-0001");
    for i in 0..N {
        sid[8..16].copy_from_slice(&i.to_le_bytes());
        sid[16..24].copy_from_slice(&(2027_0101u64 + (i % 365)).to_le_bytes());
        let hk = derive_key("fpline.gym.hidden.meter_noise/v1", &sid);
        let ok = derive_key("fpline.pub.observable.meter_noise/v1", &sid);
        hk_all.push(u64::from_le_bytes(hk[..8].try_into().unwrap()));
        ok_all.push(u64::from_le_bytes(ok[..8].try_into().unwrap()));
    }
    hk_all.sort_unstable();
    ok_all.sort_unstable();
    let (mut i, mut j, mut collisions) = (0usize, 0usize, 0u64);
    while i < hk_all.len() && j < ok_all.len() {
        match hk_all[i].cmp(&ok_all[j]) {
            std::cmp::Ordering::Equal => {
                collisions += 1;
                i += 1;
                j += 1;
            }
            std::cmp::Ordering::Less => i += 1,
            std::cmp::Ordering::Greater => j += 1,
        }
    }
    assert_eq!(collisions, 0);

    println!(
        "BD012_JSON:{{\"verdict\":\"PASS\",\"reduction_bits\":\"0x{base_bits:016x}\",\"duplicate_key_rejected\":true,\"nan_guards_ok\":true,\"incremental_ok\":true,\"domain_streams\":{N},\"domain_collisions\":{collisions}}}"
    );
}

#[test]
#[ignore = "probe invoked by tests/e2e/bd-012-core-determinism.sh"]
fn bd012_probe_world_and_classification() {
    let corpus = world_id_cases::load().unwrap();
    let valid_count = corpus.valid.len();
    let malformed_exact_matched = corpus.malformed.len();
    for raw in corpus.valid {
        let world = WorldId::parse(&raw).unwrap_or_else(|err| panic!("{raw:?}: {err}"));
        let printed = world.to_string();
        assert_eq!(printed, raw);
        assert!(!printed.contains(':'));
        assert_eq!(WorldId::parse(&printed).unwrap(), world);
        assert_eq!(
            WorldId::from_canonical_bytes(&world.to_canonical_bytes()).unwrap(),
            world
        );
    }
    for (raw, expected_error) in corpus.malformed {
        let error = WorldId::parse(&raw).expect_err(&format!("accepted {raw:?}"));
        assert_eq!(format!("{error:?}"), expected_error, "{raw:?}");
    }

    assert_eq!(
        WorldId::from_canonical_bytes(&[0xff]),
        Err(IdError::InvalidUtf8)
    );
    let tv_excluded = !OutputClass::ThreadVariant.is_authority_eligible()
        && OutputClass::ThreadVariant.require_authority().is_err()
        && WorldId::OUTPUT_CLASS == OutputClass::Exact
        && Digest::OUTPUT_CLASS == OutputClass::BitwisePortable
        && CanonicalF64::OUTPUT_CLASS == OutputClass::BitwisePortable;
    assert!(tv_excluded);

    println!(
        "BD012_JSON:{{\"verdict\":\"PASS\",\"valid_worlds\":{valid_count},\"malformed_exact_matched\":{malformed_exact_matched},\"thread_variant_excluded\":{tv_excluded}}}"
    );
}

// ============================================================================
// Main Cargo E2E integration test wrapper + --compare-lanes negatives (12.5)
// ============================================================================

#[test]
fn e2e_bd_012_core_determinism() {
    let root = repo_root();
    let script = root.join("tests/e2e/bd-012-core-determinism.sh");
    assert!(
        script.is_file(),
        "missing BD-012 e2e script at {}",
        script.display()
    );

    let current_exe = std::env::current_exe().expect("resolve compiled e2e_bd_012 test binary");
    let cargo_bin = std::env::var_os("CARGO").unwrap_or_else(|| std::ffi::OsString::from("cargo"));

    let log_path = std::env::temp_dir().join(format!(
        "fpline-e2e-bd-012-{}.ndjson",
        std::process::id()
    ));
    let receipt_path = std::env::temp_dir().join(format!(
        "fpline-e2e-bd-012-lane-{}.json",
        std::process::id()
    ));

    let output = Command::new("bash")
        .arg(&script)
        .arg(&log_path)
        .current_dir(&root)
        .env("FPLINE_CORE_TEST_BIN", &current_exe)
        .env("FPLINE_CARGO_BIN", &cargo_bin)
        .env("FPLINE_LANE_RECEIPT_OUT", &receipt_path)
        .output()
        .expect("failed to execute tests/e2e/bd-012-core-determinism.sh");

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    if !output.status.success() {
        let failing_steps = common::format_non_pass_steps(&log_path);
        let _ = fs::remove_file(&log_path);
        let _ = fs::remove_file(&receipt_path);
        panic!(
            "BD-012 e2e script failed ({}):\nnon-PASS steps:\n{failing_steps}\nstdout: {stdout}\nstderr: {stderr}",
            output.status
        );
    }
    assert!(
        stdout.contains("\"log_digest\":\"blake3:") && stdout.contains("\"trace_digest\":\"blake3:"),
        "BD-012 e2e summary must cite both log_digest and trace_digest; stdout={stdout}"
    );

    let (pass_count, total_lines) = common::assert_testlog_pass(&log_path);
    assert!(
        pass_count >= 13 && total_lines >= 15,
        "expected >= 13 passed BD-012 steps (>= 15 FMT-TESTLOG-1 records), got pass={pass_count}, lines={total_lines}"
    );

    let log_text = fs::read_to_string(&log_path)
        .expect("BD-012 e2e script must emit a readable FMT-TESTLOG-1 NDJSON log");
    for (idx, line) in log_text.lines().enumerate() {
        for required_key in [
            "\"bead\":\"BD-012\"",
            "\"seed\":{\"kind\":",
            "\"inputs\":{",
            "\"inputs_digest\":\"blake3:",
            "\"decision\":",
            "\"refusal\":",
            "\"fault\":",
        ] {
            assert!(
                line.contains(required_key),
                "seq {idx} missing required FMT-TESTLOG-1 fragment `{required_key}`: {line}"
            );
        }
        assert!(
            !line.contains("\"seed_commitment\""),
            "seq {idx} must not contain deprecated top-level seed_commitment"
        );
        assert!(
            !line.contains("FPLINE-REF-"),
            "seq {idx} must not emit product FPLINE-REF-* refusal codes for S0 fpline-core"
        );
    }
    assert!(
        log_text.contains("\"step\":\"lane.emit_and_validate_receipt\""),
        "default mode must emit lane.emit_and_validate_receipt (not self-comparison)"
    );
    assert!(
        !log_text.contains("single_lane_receipt_and_comparator_selfcheck"),
        "default mode must not perform self-comparison (REVIEW-falsepass-3 12.5)"
    );

    let _ = fs::remove_file(&log_path);
    let _ = fs::remove_file(&receipt_path);
}

#[test]
fn bd012_lane_identity_uses_cargo_profile_and_actual_toolchain() {
    let root = repo_root();
    let output = Command::new("python3")
        .arg(root.join("tests/e2e/bd-012-core-determinism.py"))
        .arg("--test-lane-identity")
        .current_dir(&root)
        .output()
        .expect("run BD-012 lane identity regression checks");
    assert!(
        output.status.success(),
        "lane identity checks failed ({}):\n{}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn bd012_compare_lanes_enforces_distinct_lanes_and_equal_toolchain() {
    let root = repo_root();
    let script = root.join("tests/e2e/bd-012-core-determinism.sh");
    let pid = std::process::id();
    let dir = std::env::temp_dir().join(format!("fpline-bd012-cmp-{pid}"));
    fs::create_dir_all(&dir).expect("create temp dir");

    // These receipts exercise the comparator with checked-in expectations.
    // They do not constitute a compiled run on either machine.
    let vectors = fs::read_to_string(root.join("crates/fpline-core/fixtures/blake3/test_vectors.json")).unwrap();
    assert_eq!(sha256_hex(vectors.as_bytes()), PINNED_BLAKE3_VECTORS_SHA256);
    let mut vector_hashes = Hasher::new();
    for line in vectors.lines() {
        let Some((key, value)) = line.trim().split_once(':') else { continue };
        if matches!(key, "\"hash\"" | "\"keyed_hash\"" | "\"derive_key\"") {
            let hex = extract_json_str(value);
            let bytes: Vec<u8> = (0..64).step_by(2)
                .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
                .collect();
            vector_hashes.update(&bytes);
        }
    }
    let vector_pin = format!("blake3:{}", vector_hashes.finalize().to_hex());
    let manifest = fs::read_to_string(root.join("fixtures/golden/det/ka-sub-12/manifest.toml")).unwrap();
    let pin = |wanted: &str| manifest_string(&manifest, wanted);
    let pin_ka = pin("expected_output_blake3");
    let inputs_pin = pin("inputs_blake3");
    let sha_pin = pin("expected_output_sha256");
    let exp_pin = pin("exp_max_finite_bits");
    let ln_pin = pin("ln_min_subnormal_bits");
    let toolchain = "nightly-2026-08-31";
    let linux_debug = ("x86_64-linux", "debug", "L1", "x86_64-unknown-linux-gnu");
    let linux_release = ("x86_64-linux", "release", "L2", "x86_64-unknown-linux-gnu");
    let darwin_debug = ("aarch64-darwin", "debug", "L3", "aarch64-apple-darwin");
    let mk_receipt_schema = |schema: &str, identity: (&str, &str, &str, &str), tc: &str, ka_b3: &str| {
        let (lane, profile, id, target) = identity;
        format!(
            "{{\"blake3_vectors_all_outputs_blake3\":\"{vector_pin}\",\"exp_max_finite_bits\":\"{exp_pin}\",\"ka_sub_12_inputs_blake3\":\"{inputs_pin}\",\"ka_sub_12_output_blake3\":\"{ka_b3}\",\"ka_sub_12_output_sha256\":\"{sha_pin}\",\"lane_id\":\"{id}\",\"lane_machine\":\"{lane}\",\"lane_profile\":\"{profile}\",\"ln_min_subnormal_bits\":\"{ln_pin}\",\"schema\":\"{schema}\",\"target_triple\":\"{target}\",\"toolchain\":\"{tc}\",\"verdict\":\"PASS\"}}\n",
        )
    };
    let mk_receipt = |identity, tc: &str, ka_b3: &str| {
        mk_receipt_schema("fpline.bd012_lane_receipt/1", identity, tc, ka_b3)
    };

    let drifted_ka = format!("blake3:{}", "f".repeat(64));

    let linux_a = dir.join("linux_a.json");
    let linux_b = dir.join("linux_b.json");
    let linux_rel = dir.join("linux_rel.json");
    let linux_empty_prof = dir.join("linux_empty_prof.json");
    let darwin_bad_prof = dir.join("darwin_bad_prof.json");
    let darwin_bad_schema = dir.join("darwin_bad_schema.json");
    let darwin_ok = dir.join("darwin_ok.json");
    let darwin_bad_tc = dir.join("darwin_bad_tc.json");
    let darwin_drift = dir.join("darwin_drift.json");

    fs::write(&linux_a, mk_receipt(linux_debug, toolchain, &pin_ka)).unwrap();
    fs::write(&linux_b, mk_receipt(linux_debug, toolchain, &pin_ka)).unwrap();
    fs::write(&linux_rel, mk_receipt(linux_release, toolchain, &pin_ka)).unwrap();
    fs::write(&linux_empty_prof, mk_receipt((linux_debug.0, "", linux_debug.2, linux_debug.3), toolchain, &pin_ka)).unwrap();
    fs::write(&darwin_bad_prof, mk_receipt((darwin_debug.0, "custom", darwin_debug.2, darwin_debug.3), toolchain, &pin_ka)).unwrap();
    fs::write(&darwin_bad_schema, mk_receipt_schema("fpline.wrong/99", darwin_debug, toolchain, &pin_ka)).unwrap();
    fs::write(&darwin_ok, mk_receipt(darwin_debug, toolchain, &pin_ka)).unwrap();
    fs::write(&darwin_bad_tc, mk_receipt(darwin_debug, "nightly-2026-09-15", &pin_ka)).unwrap();
    fs::write(&darwin_drift, mk_receipt(darwin_debug, toolchain, &drifted_ka)).unwrap();

    let run_cmp = |a: &Path, b: &Path| {
        Command::new("bash")
            .arg(&script)
            .arg("--compare-only")
            .arg(a)
            .arg(b)
            .current_dir(&root)
            .output()
            .expect("invoke --compare-only")
    };

    // 1. Negative: identical lane identity MUST be rejected (no self-compare!).
    let r_same = run_cmp(&linux_a, &linux_b);
    assert!(
        !r_same.status.success(),
        "same-lane comparison must fail; stdout={}",
        String::from_utf8_lossy(&r_same.stdout)
    );
    let same_msg = format!(
        "{}{}",
        String::from_utf8_lossy(&r_same.stdout),
        String::from_utf8_lossy(&r_same.stderr)
    );
    assert!(
        same_msg.contains("same_lane_comparison_forbidden"),
        "expected same_lane_comparison_forbidden, got: {same_msg}"
    );

    // 1b. Negative (REVIEW-falsepass-7 7.5): empty or invalid lane_profile MUST be rejected.
    for (label, path) in [("empty", &linux_empty_prof), ("custom", &darwin_bad_prof)] {
        let r_prof = run_cmp(&linux_a, path);
        assert!(
            !r_prof.status.success(),
            "{label} lane_profile must fail; stdout={}",
            String::from_utf8_lossy(&r_prof.stdout)
        );
        let prof_msg = format!(
            "{}{}",
            String::from_utf8_lossy(&r_prof.stdout),
            String::from_utf8_lossy(&r_prof.stderr)
        );
        assert!(
            prof_msg.contains("invalid_lane_profile"),
            "{label}: expected invalid_lane_profile, got: {prof_msg}"
        );
    }

    // 1c. Negative (REVIEW-falsepass-7 7.5): invalid receipt schema MUST be rejected.
    let r_schema = run_cmp(&linux_a, &darwin_bad_schema);
    assert!(
        !r_schema.status.success(),
        "bad schema must fail; stdout={}",
        String::from_utf8_lossy(&r_schema.stdout)
    );
    let schema_msg = format!(
        "{}{}",
        String::from_utf8_lossy(&r_schema.stdout),
        String::from_utf8_lossy(&r_schema.stderr)
    );
    assert!(
        schema_msg.contains("invalid_receipt_schema"),
        "expected invalid_receipt_schema, got: {schema_msg}"
    );

    // 2. Negative: mismatched toolchain MUST be rejected.
    let r_tc = run_cmp(&linux_a, &darwin_bad_tc);
    assert!(
        !r_tc.status.success(),
        "mismatched toolchain must fail; stdout={}",
        String::from_utf8_lossy(&r_tc.stdout)
    );
    let tc_msg = format!(
        "{}{}",
        String::from_utf8_lossy(&r_tc.stdout),
        String::from_utf8_lossy(&r_tc.stderr)
    );
    assert!(
        tc_msg.contains("toolchain_mismatch"),
        "expected toolchain_mismatch, got: {tc_msg}"
    );

    // 3. Negative: drifted KA-SUB-12 digest MUST be rejected.
    let r_drift = run_cmp(&linux_a, &darwin_drift);
    assert!(!r_drift.status.success(), "drifted KA-SUB-12 digest must fail");
    let drift_msg = format!(
        "{}{}",
        String::from_utf8_lossy(&r_drift.stdout),
        String::from_utf8_lossy(&r_drift.stderr)
    );
    assert!(
        drift_msg.contains("ka_sub_12_output_blake3"),
        "expected ka_sub_12_output_blake3 drift diagnostic, got: {drift_msg}"
    );

    // A pair with identical unpinned results still has no evidentiary value.
    for (name, bad_a, bad_b, diagnostic) in [
        ("equal-drift", mk_receipt(linux_debug, toolchain, &drifted_ka), mk_receipt(darwin_debug, toolchain, &drifted_ka), "ka_sub_12_output_blake3"),
        ("equal-wrong-toolchain", mk_receipt(linux_debug, "nightly-2026-09-15", &pin_ka), mk_receipt(darwin_debug, "nightly-2026-09-15", &pin_ka), "toolchain_mismatch"),
        ("wrong-target", mk_receipt(linux_debug, toolchain, &pin_ka), mk_receipt((darwin_debug.0, darwin_debug.1, darwin_debug.2, linux_debug.3), toolchain, &pin_ka), "invalid_lane_target"),
        ("wrong-lane-id", mk_receipt(linux_debug, toolchain, &pin_ka), mk_receipt((darwin_debug.0, darwin_debug.1, "L2", darwin_debug.3), toolchain, &pin_ka), "invalid_lane_target"),
        ("failed-receipt", mk_receipt(linux_debug, toolchain, &pin_ka), mk_receipt(darwin_debug, toolchain, &pin_ka).replace("\"verdict\":\"PASS\"", "\"verdict\":\"FAIL\""), "receipt_not_pass"),
        ("duplicate-field", mk_receipt(linux_debug, toolchain, &pin_ka), mk_receipt(darwin_debug, toolchain, &pin_ka).replace("\"lane_id\":\"L3\"", "\"lane_id\":\"L3\",\"lane_id\":\"L3\""), "duplicate field"),
    ] {
        let a = dir.join(format!("{name}-a.json"));
        let b = dir.join(format!("{name}-b.json"));
        fs::write(&a, bad_a).unwrap();
        fs::write(&b, bad_b).unwrap();
        let report = run_cmp(&a, &b);
        let stderr = String::from_utf8_lossy(&report.stderr);
        assert!(!report.status.success() && stderr.contains(diagnostic), "{name}: {stderr}");
    }

    // Keep distinct-machine inputs separate from the same-host profile control.
    for (kind, path) in [("cross_machine", &darwin_ok), ("same_host_profile", &linux_rel)] {
        let r_ok = run_cmp(&linux_a, path);
        assert!(
            r_ok.status.success(),
            "{kind} comparator check must pass; stderr={}",
            String::from_utf8_lossy(&r_ok.stderr)
        );
        let stdout = String::from_utf8_lossy(&r_ok.stdout);
        assert!(stdout.contains(&format!("\"comparison\":\"{kind}\"")), "{stdout}");
        for (side, input) in [("a", &linux_a), ("b", path)] {
            let digest = hash(&fs::read(input).unwrap()).to_hex();
            assert!(stdout.contains(&format!("\"lane_receipt_{side}\":\"blake3:{digest}\"")), "{stdout}");
        }
    }

    // Both lanes agree on the wrong value. Only checking the pin can refuse it.
    let baseline_a = fs::read_to_string(&linux_a).unwrap();
    let baseline_b = fs::read_to_string(&darwin_ok).unwrap();
    let mutated_a = dir.join("pin-mutation-a.json");
    let mutated_b = dir.join("pin-mutation-b.json");
    for (field, pin) in [
        ("blake3_vectors_all_outputs_blake3", &vector_pin),
        ("ka_sub_12_inputs_blake3", &inputs_pin),
        ("ka_sub_12_output_blake3", &pin_ka),
        ("ka_sub_12_output_sha256", &sha_pin),
        ("exp_max_finite_bits", &exp_pin),
        ("ln_min_subnormal_bits", &ln_pin),
    ] {
        let (prefix, last_digit) = pin.split_at(pin.len() - 1);
        let changed_digit = if last_digit == "0" { '1' } else { '0' };
        let original = format!("\"{field}\":\"{pin}\"");
        let replacement = format!("\"{field}\":\"{prefix}{changed_digit}\"");
        for (path, baseline) in [(&mutated_a, &baseline_a), (&mutated_b, &baseline_b)] {
            assert_eq!(baseline.matches(&original).count(), 1, "missing pin in {field}");
            fs::write(path, baseline.replacen(&original, &replacement, 1)).unwrap();
        }
        let output = run_cmp(&mutated_a, &mutated_b);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(!output.status.success(), "{field} drift was accepted");
        for side in ['a', 'b'] {
            assert!(
                stderr.contains(&format!("digest_drift({field}) ({side})")),
                "missing pinned-output diagnostic for {field} in receipt {side}: {stderr}"
            );
        }
    }

    let _ = fs::remove_dir_all(&dir);
}
