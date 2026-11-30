#![forbid(unsafe_code)]

//! BD-012 acceptance, KA-SUB-12 golden, property, and REVIEW-falsepass-3 guard tests
//! adapted to upstream `fpline-core` (FD-CORE-00, ADR-SUB-001, GATE-DET-01 M0 scope).
//!
//! Covers:
//! - KA-SUB-12 10,000-input golden verification comparing BOTH `expected_output_blake3`
//!   AND `expected_output_sha256` (independent pure-Rust SHA-256) AND `det_crate_checksum`
//!   against `Cargo.lock`, `registries/fd-core-00.toml`, and `franken-stack.lock` (12.1);
//! - NaN input and domain guards across all `det` functions + `f64::sqrt` (12.4);
//! - Duplicate-key permutation property test on `canonical_sum` (12.4);
//! - Shared §6.3 `WorldId` corpus asserting exact `IdError` variants (12.4);
//! - `ThreadVariant` authority exclusion + `ClassifiedOutput` markers (AC3);
//! - Zero `[[lift]]` rows and zero `frankensim` crate dependencies (D-12 / L-6, AC1).

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::thread;

#[allow(dead_code)]
#[path = "../../../xtask/src/toml_lite.rs"]
mod toml_lite;

use fpline_core::det::{atan2, cbrt, cos, exp, ln, pow, sin};
use fpline_core::determinism::{
    BitwisePortable, Classified, ClassifiedOutput, Exact, OutputClass, ThreadVariant,
};
use fpline_core::hash::{Digest, EffectDigest, Hasher, derive_key, hash, keyed_hash};
use fpline_core::ids::{
    BasisId, CalendarId, ClaimId, ClauseId, DomainId, IdError, MeterId, ParsedId, PlanId, RuleId,
    RuntimeId, TariffId, Tombstones,
};
use fpline_core::numeric::{
    CanonicalF64, NumericError, canonical_sum, checked_sum_i128, pairwise_sum,
};
use fpline_core::world::{DeploymentId, EpisodeAlias, Opid, WorldId};

const PINNED_BLAKE3_VECTORS_SHA256: &str =
    "dcb91ea8accc77e6d6e632af7cdc1a99a9f3ae78cf648da595c7d064db32f624";
const MIN_POSITIVE_SUBNORMAL_F64: f64 = f64::from_bits(1);

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("crates/fpline-core sits two levels below repository root")
        .to_path_buf()
}

// Minimal pure-Rust SHA-256 (FIPS 180-4) so golden SHA-256 verification is independent
// of `fpline_core::hash` (REVIEW-falsepass-3 12.1).
fn sha256_bytes(data: &[u8]) -> [u8; 32] {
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
    let mut out = [0u8; 32];
    for (i, word) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&word.to_be_bytes());
    }
    out
}

fn sha256_hex(data: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let digest = sha256_bytes(data);
    let mut s = String::with_capacity(64);
    for b in digest {
        s.push(HEX[(b >> 4) as usize] as char);
        s.push(HEX[(b & 0x0f) as usize] as char);
    }
    s
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct DeltaRecord {
    index: usize,
    opcode: String,
    arg_a_bits: u64,
    arg_b_bits: u64,
    old_output_bits: u64,
    new_output_bits: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct KaManifest {
    top: BTreeMap<String, String>,
    delta: BTreeMap<String, String>,
    delta_records: Vec<DeltaRecord>,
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

fn unquote_toml_value(raw: &str) -> String {
    let val = raw.trim();
    if val.starts_with('"') && val.ends_with('"') && val.len() >= 2 {
        val[1..val.len() - 1].to_owned()
    } else {
        val.to_owned()
    }
}

fn parse_hex_u64(s: &str, field: &str) -> Result<u64, String> {
    let body = s
        .strip_prefix("0x")
        .ok_or_else(|| format!("{field} missing 0x prefix: `{s}`"))?;
    u64::from_str_radix(body, 16).map_err(|e| format!("{field} invalid hex `{s}`: {e}"))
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

fn parse_ka_manifest(text: &str) -> Result<KaManifest, String> {
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Section {
        Top,
        Delta,
        DeltaRecord,
    }

    let mut section = Section::Top;
    let mut top = BTreeMap::new();
    let mut delta = BTreeMap::new();
    let mut raw_records: Vec<BTreeMap<String, String>> = Vec::new();

    for raw_line in text.lines() {
        let line = strip_toml_comment(raw_line).trim();
        if line.is_empty() {
            continue;
        }
        if line == "[delta_from_pre_upstream]" {
            section = Section::Delta;
            continue;
        }
        if line == "[[delta_record]]" {
            section = Section::DeltaRecord;
            raw_records.push(BTreeMap::new());
            continue;
        }
        if line.starts_with('[') {
            return Err(format!("unexpected TOML section header `{line}` in KA-SUB-12 manifest"));
        }
        let (k, v) = line
            .split_once('=')
            .ok_or_else(|| format!("malformed TOML line `{line}` in KA-SUB-12 manifest"))?;
        let key = k.trim().to_owned();
        let val = unquote_toml_value(v);
        match section {
            Section::Top => {
                if top.insert(key.clone(), val).is_some() {
                    return Err(format!("duplicate top-level key `{key}` in KA-SUB-12 manifest"));
                }
            }
            Section::Delta => {
                if delta.insert(key.clone(), val).is_some() {
                    return Err(format!("duplicate [delta_from_pre_upstream] key `{key}`"));
                }
            }
            Section::DeltaRecord => {
                let rec = raw_records
                    .last_mut()
                    .ok_or_else(|| "delta_record entry before [[delta_record]]".to_owned())?;
                if rec.insert(key.clone(), val).is_some() {
                    return Err(format!("duplicate [[delta_record]] key `{key}`"));
                }
            }
        }
    }

    let mut delta_records = Vec::with_capacity(raw_records.len());
    for (i, rec) in raw_records.iter().enumerate() {
        let req = |k: &str| -> Result<&str, String> {
            rec.get(k)
                .map(String::as_str)
                .ok_or_else(|| format!("delta_record[{i}] missing `{k}`"))
        };
        let index: usize = req("index")?
            .parse()
            .map_err(|e| format!("delta_record[{i}].index invalid usize: {e}"))?;
        let opcode = req("opcode")?.to_owned();
        let arg_a_bits = parse_hex_u64(req("arg_a_bits")?, "arg_a_bits")?;
        let arg_b_bits = parse_hex_u64(req("arg_b_bits")?, "arg_b_bits")?;
        let old_output_bits = parse_hex_u64(req("old_output_bits")?, "old_output_bits")?;
        let new_output_bits = parse_hex_u64(req("new_output_bits")?, "new_output_bits")?;
        delta_records.push(DeltaRecord {
            index,
            opcode,
            arg_a_bits,
            arg_b_bits,
            old_output_bits,
            new_output_bits,
        });
    }

    Ok(KaManifest {
        top,
        delta,
        delta_records,
    })
}

fn verify_ka_sub_12_delta(
    manifest: &KaManifest,
    inputs_bytes: &[u8],
    out_bytes: &[u8],
) -> Result<(), String> {
    let count = out_bytes.len() / 9;
    let delta_count: usize = manifest
        .delta
        .get("delta_count")
        .ok_or("missing [delta_from_pre_upstream].delta_count")?
        .parse()
        .map_err(|e| format!("invalid delta_count: {e}"))?;
    let unchanged_records: usize = manifest
        .delta
        .get("unchanged_records")
        .ok_or("missing [delta_from_pre_upstream].unchanged_records")?
        .parse()
        .map_err(|e| format!("invalid unchanged_records: {e}"))?;
    let prior_b3 = manifest
        .delta
        .get("prior_output_blake3")
        .ok_or("missing [delta_from_pre_upstream].prior_output_blake3")?;
    let prior_sha = manifest
        .delta
        .get("prior_output_sha256")
        .ok_or("missing [delta_from_pre_upstream].prior_output_sha256")?;

    if delta_count == 0 || delta_count != manifest.delta_records.len() {
        return Err(format!(
            "delta_count ({delta_count}) does not match [[delta_record]] count ({})",
            manifest.delta_records.len()
        ));
    }
    if delta_count.checked_add(unchanged_records) != Some(count) {
        return Err(format!(
            "delta_count ({delta_count}) + unchanged_records ({unchanged_records}) != {count}"
        ));
    }

    let mut prior_out = out_bytes.to_vec();
    let mut seen_indices = BTreeSet::new();
    for rec in &manifest.delta_records {
        if rec.index >= count {
            return Err(format!("delta_record index {} out of range 0..{count}", rec.index));
        }
        if !seen_indices.insert(rec.index) {
            return Err(format!("duplicate delta_record index {}", rec.index));
        }
        if rec.old_output_bits == rec.new_output_bits {
            return Err(format!(
                "delta_record index {} has identical old and new output bits",
                rec.index
            ));
        }
        let in_off = 16 + rec.index * 24;
        let actual_op = opcode_name(inputs_bytes[in_off]);
        let actual_a = u64::from_le_bytes(inputs_bytes[in_off + 8..in_off + 16].try_into().unwrap());
        let actual_b = u64::from_le_bytes(inputs_bytes[in_off + 16..in_off + 24].try_into().unwrap());
        if actual_op != rec.opcode {
            return Err(format!(
                "delta_record index {} opcode mismatch: manifest={} inputs.bin={actual_op}",
                rec.index, rec.opcode
            ));
        }
        if actual_a != rec.arg_a_bits {
            return Err(format!(
                "delta_record index {} arg_a_bits mismatch: manifest=0x{:016x} inputs.bin=0x{actual_a:016x}",
                rec.index, rec.arg_a_bits
            ));
        }
        if actual_b != rec.arg_b_bits {
            return Err(format!(
                "delta_record index {} arg_b_bits mismatch: manifest=0x{:016x} inputs.bin=0x{actual_b:016x}",
                rec.index, rec.arg_b_bits
            ));
        }

        let out_off = rec.index * 9;
        if out_bytes[out_off] != 0 {
            return Err(format!(
                "delta_record index {} unexpected output tag {}",
                rec.index, out_bytes[out_off]
            ));
        }
        let actual_new = u64::from_le_bytes(out_bytes[out_off + 1..out_off + 9].try_into().unwrap());
        if actual_new != rec.new_output_bits {
            return Err(format!(
                "delta_record index {} new_output_bits mismatch: manifest=0x{:016x} computed=0x{actual_new:016x}",
                rec.index, rec.new_output_bits
            ));
        }

        // Flip ONLY this listed record back to its pre-upstream bit pattern.
        prior_out[out_off + 1..out_off + 9].copy_from_slice(&rec.old_output_bits.to_le_bytes());
    }

    let recomputed_prior_b3 = format!("blake3:{}", hash(&prior_out).to_hex());
    let recomputed_prior_sha = sha256_hex(&prior_out);
    if &recomputed_prior_b3 != prior_b3 {
        return Err(format!(
            "prior_output_blake3 mismatch after flipping {} delta record(s): got {recomputed_prior_b3}, manifest={prior_b3}",
            manifest.delta_records.len()
        ));
    }
    if &recomputed_prior_sha != prior_sha {
        return Err(format!(
            "prior_output_sha256 mismatch after flipping {} delta record(s): got {recomputed_prior_sha}, manifest={prior_sha}",
            manifest.delta_records.len()
        ));
    }
    Ok(())
}

/// Verifies a `lifts.toml` document contains zero `lift` entries using BD-006's real std-only
/// TOML parser (`xtask/src/toml_lite.rs`, no new crate added to `Cargo.lock`).
///
/// Succeeds only when `src` parses cleanly and the top-level `lift` key is either absent or an
/// empty array; any `[[lift]]`, `[[ lift ]]`, `[["lift"]]`, `[lift]`, `[lift.sub]`, non-empty
/// `lift = [...]`, non-array `lift` scalar/table, or TOML parse error fails closed.
fn check_zero_lifts_toml(src: &str) -> Result<toml_lite::Document, String> {
    let doc = toml_lite::parse(src)?;
    match doc.root.get("lift") {
        None => Ok(doc),
        Some(toml_lite::Value::Array(arr)) if arr.is_empty() => Ok(doc),
        Some(toml_lite::Value::Array(arr)) => {
            Err(format!("M0 lifts.toml must have 0 lift rows, found {}", arr.len()))
        }
        Some(other) => Err(format!(
            "`lift` key must be absent or an empty array, found non-array value: {other:?}"
        )),
    }
}

fn cargo_lock_package_checksum(lock_text: &str, pkg_name: &str, pkg_version: &str) -> Option<String> {
    let mut cur_name: Option<String> = None;
    let mut cur_ver: Option<String> = None;
    let mut cur_cs: Option<String> = None;
    for raw in lock_text.lines().chain(std::iter::once("[[package]]")) {
        let line = raw.trim();
        if line == "[[package]]" {
            if cur_name.as_deref() == Some(pkg_name) && cur_ver.as_deref() == Some(pkg_version) {
                return cur_cs;
            }
            cur_name = None;
            cur_ver = None;
            cur_cs = None;
            continue;
        }
        if let Some(rest) = line.strip_prefix("name =") {
            cur_name = Some(rest.trim().trim_matches('"').to_owned());
        } else if let Some(rest) = line.strip_prefix("version =") {
            cur_ver = Some(rest.trim().trim_matches('"').to_owned());
        } else if let Some(rest) = line.strip_prefix("checksum =") {
            cur_cs = Some(rest.trim().trim_matches('"').to_owned());
        }
    }
    None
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

fn parse_expected_id_error(name: &str) -> IdError {
    match name {
        "Empty" => IdError::Empty,
        "TooLong" => IdError::TooLong,
        "InvalidCharacter" => IdError::InvalidCharacter,
        "UnknownPrefix" => IdError::UnknownPrefix,
        "WrongPrefix" => IdError::WrongPrefix,
        "InvalidSuffix" => IdError::InvalidSuffix,
        "InvalidUtf8" => IdError::InvalidUtf8,
        "InvalidWorld" => IdError::InvalidWorld,
        "InvalidOpid" => IdError::InvalidOpid,
        other => panic!("unexpected expected_error label `{other}` in world_id_corpus.toml"),
    }
}

// ============================================================================
// 1. KA-SUB-12 10,000-Input Golden + Independent SHA-256 & Cargo.lock Pins (12.1)
// ============================================================================

#[test]
fn golden_ka_sub_12_ten_thousand_inputs() {
    let root = repo_root();
    let dir = root.join("fixtures/golden/det/ka-sub-12");
    let manifest_text =
        fs::read_to_string(dir.join("manifest.toml")).expect("read ka-sub-12/manifest.toml");
    let manifest = parse_ka_manifest(&manifest_text).expect("parse ka-sub-12/manifest.toml");
    let kv = &manifest.top;
    let inputs_bytes = fs::read(dir.join("inputs.bin")).expect("read ka-sub-12/inputs.bin");

    // 1. Verify inputs.bin pins (both BLAKE3 and independent pure-Rust SHA-256).
    let actual_in_b3 = format!("blake3:{}", hash(&inputs_bytes).to_hex());
    let actual_in_sha = sha256_hex(&inputs_bytes);
    assert_eq!(
        &actual_in_b3,
        kv.get("inputs_blake3").expect("inputs_blake3"),
        "KA-SUB-12 inputs.bin BLAKE3 mismatch"
    );
    assert_eq!(
        &actual_in_sha,
        kv.get("inputs_sha256").expect("inputs_sha256"),
        "KA-SUB-12 inputs.bin SHA-256 mismatch"
    );

    // 2. Verify det_crate_checksum against Cargo.lock, registries/fd-core-00.toml, and franken-stack.lock (12.1).
    let lock_text = fs::read_to_string(root.join("Cargo.lock")).expect("read Cargo.lock");
    let det_ver = kv.get("det_crate_version").expect("det_crate_version");
    let det_cs = kv.get("det_crate_checksum").expect("det_crate_checksum");
    let lock_libm_cs = cargo_lock_package_checksum(&lock_text, "libm", det_ver)
        .unwrap_or_else(|| panic!("Cargo.lock missing libm@{det_ver}"));
    assert_eq!(
        det_cs, &lock_libm_cs,
        "KA-SUB-12 manifest det_crate_checksum must match Cargo.lock libm@{det_ver}"
    );
    let fd_core_toml =
        fs::read_to_string(root.join("registries/fd-core-00.toml")).expect("read fd-core-00.toml");
    assert!(
        fd_core_toml.contains(det_cs),
        "registries/fd-core-00.toml must pin libm checksum {det_cs}"
    );
    let stack_lock =
        fs::read_to_string(root.join("franken-stack.lock")).expect("read franken-stack.lock");
    assert!(
        stack_lock.contains("id = \"FD-CORE-00\"") && stack_lock.contains(det_cs),
        "franken-stack.lock FD-CORE-00 must pin libm checksum {det_cs}"
    );

    // 3. Parse binary header and evaluate all 10,000 inputs through upstream `fpline_core::det`.
    assert_eq!(&inputs_bytes[0..8], b"FPLNKA12", "bad KA-SUB-12 magic");
    let version = u32::from_le_bytes(inputs_bytes[8..12].try_into().unwrap());
    let count = u32::from_le_bytes(inputs_bytes[12..16].try_into().unwrap()) as usize;
    assert_eq!(version, 1);
    assert_eq!(count, 10_000);
    assert_eq!(inputs_bytes.len(), 16 + count * 24);

    let mut out_bytes = Vec::with_capacity(count * 9);
    let mut op_counts = [0usize; 7];
    for idx in 0..count {
        let off = 16 + idx * 24;
        let opcode = inputs_bytes[off];
        assert!(usize::from(opcode) < 7, "invalid opcode {opcode} at {idx}");
        op_counts[usize::from(opcode)] += 1;
        let a_bits = u64::from_le_bytes(inputs_bytes[off + 8..off + 16].try_into().unwrap());
        let b_bits = u64::from_le_bytes(inputs_bytes[off + 16..off + 24].try_into().unwrap());
        let out = eval_ka_sub_12_opcode(opcode, f64::from_bits(a_bits), f64::from_bits(b_bits))
            .unwrap_or_else(|e| panic!("KA-SUB-12 unexpected error at idx={idx} op={opcode}: {e}"));
        assert!(
            CanonicalF64::new(out).is_ok(),
            "KA-SUB-12 output must be canonical finite non-negative-zero at idx={idx} op={opcode} bits=0x{:016x}",
            out.to_bits()
        );
        out_bytes.push(0u8);
        out_bytes.extend_from_slice(&out.to_bits().to_le_bytes());
    }
    assert!(
        op_counts.iter().all(|&c| c >= 1400),
        "all 7 det ops must be well-represented in KA-SUB-12: {op_counts:?}"
    );

    // 4. Compare BOTH expected_output_blake3 AND expected_output_sha256 (REVIEW-falsepass-3 12.1).
    let actual_out_b3 = format!("blake3:{}", hash(&out_bytes).to_hex());
    let actual_out_sha = sha256_hex(&out_bytes);
    let expected_out_b3 = kv
        .get("expected_output_blake3")
        .expect("expected_output_blake3 in manifest.toml");
    let expected_out_sha = kv
        .get("expected_output_sha256")
        .expect("expected_output_sha256 in manifest.toml");
    assert_eq!(
        &actual_out_b3, expected_out_b3,
        "KA-SUB-12 output BLAKE3 mismatch"
    );
    assert_eq!(
        &actual_out_sha, expected_out_sha,
        "KA-SUB-12 output SHA-256 mismatch (independent of fpline_core::hash)"
    );

    // 5. Verify pinned domain edge bit patterns.
    let exp_max_bits = format!(
        "0x{:016x}",
        exp(f64::from_bits(0x4086_2e42_fefa_39ef))
            .unwrap()
            .to_bits()
    );
    let ln_sub_bits = format!("0x{:016x}", ln(MIN_POSITIVE_SUBNORMAL_F64).unwrap().to_bits());
    assert_eq!(
        &exp_max_bits,
        kv.get("exp_max_finite_bits").expect("exp_max_finite_bits")
    );
    assert_eq!(
        &ln_sub_bits,
        kv.get("ln_min_subnormal_bits")
            .expect("ln_min_subnormal_bits")
    );

    // 6. Enforce the KA-SUB-12 [delta_from_pre_upstream] + [[delta_record]] proof (REVIEW-falsepass-7 7.1):
    //    assert inputs.bin parity at every delta index, flip only those listed records back to
    //    old_output_bits, and verify BOTH prior_output_blake3 AND prior_output_sha256 verbatim.
    verify_ka_sub_12_delta(&manifest, &inputs_bytes, &out_bytes)
        .expect("KA-SUB-12 delta proof must verify inputs and both prior digests");
}

#[test]
fn neg_ka_sub_12_corrupted_delta_fails() {
    let dir = repo_root().join("fixtures/golden/det/ka-sub-12");
    let manifest_text =
        fs::read_to_string(dir.join("manifest.toml")).expect("read ka-sub-12/manifest.toml");
    let base_manifest = parse_ka_manifest(&manifest_text).expect("parse manifest.toml");
    let inputs_bytes = fs::read(dir.join("inputs.bin")).expect("read inputs.bin");
    let count = u32::from_le_bytes(inputs_bytes[12..16].try_into().unwrap()) as usize;
    let mut out_bytes = Vec::with_capacity(count * 9);
    for idx in 0..count {
        let off = 16 + idx * 24;
        let opcode = inputs_bytes[off];
        let a_bits = u64::from_le_bytes(inputs_bytes[off + 8..off + 16].try_into().unwrap());
        let b_bits = u64::from_le_bytes(inputs_bytes[off + 16..off + 24].try_into().unwrap());
        let out = eval_ka_sub_12_opcode(opcode, f64::from_bits(a_bits), f64::from_bits(b_bits))
            .expect("KA-SUB-12 eval");
        out_bytes.push(0u8);
        out_bytes.extend_from_slice(&out.to_bits().to_le_bytes());
    }
    verify_ka_sub_12_delta(&base_manifest, &inputs_bytes, &out_bytes).expect("baseline passes");

    // 1. Corrupted prior_output_blake3 must fail.
    let mut m_b3 = base_manifest.clone();
    m_b3.delta.insert(
        "prior_output_blake3".to_owned(),
        format!("blake3:{}", "0".repeat(64)),
    );
    let e_b3 = verify_ka_sub_12_delta(&m_b3, &inputs_bytes, &out_bytes)
        .expect_err("corrupted prior_output_blake3 must fail");
    assert!(e_b3.contains("prior_output_blake3"), "got: {e_b3}");

    // 2. Corrupted prior_output_sha256 must fail even when prior_output_blake3 matches.
    let mut m_sha = base_manifest.clone();
    m_sha.delta
        .insert("prior_output_sha256".to_owned(), "0".repeat(64));
    let e_sha = verify_ka_sub_12_delta(&m_sha, &inputs_bytes, &out_bytes)
        .expect_err("corrupted prior_output_sha256 must fail");
    assert!(e_sha.contains("prior_output_sha256"), "got: {e_sha}");

    // 3. Corrupted delta_count must fail.
    let mut m_cnt = base_manifest.clone();
    m_cnt.delta.insert("delta_count".to_owned(), "999".to_owned());
    let e_cnt = verify_ka_sub_12_delta(&m_cnt, &inputs_bytes, &out_bytes)
        .expect_err("corrupted delta_count must fail");
    assert!(e_cnt.contains("delta_count"), "got: {e_cnt}");

    // 4. Corrupted delta_record[0].arg_a_bits must fail input-parity check.
    let mut m_arg = base_manifest.clone();
    m_arg.delta_records[0].arg_a_bits ^= 1;
    let e_arg = verify_ka_sub_12_delta(&m_arg, &inputs_bytes, &out_bytes)
        .expect_err("corrupted arg_a_bits must fail");
    assert!(e_arg.contains("arg_a_bits"), "got: {e_arg}");

    // 5. Corrupted delta_record[1].old_output_bits must fail prior digest reconstruction.
    let mut m_old = base_manifest.clone();
    m_old.delta_records[1].old_output_bits ^= 1;
    let e_old = verify_ka_sub_12_delta(&m_old, &inputs_bytes, &out_bytes)
        .expect_err("corrupted old_output_bits must fail");
    assert!(e_old.contains("prior_output_blake3"), "got: {e_old}");

    // 6. Corrupted delta_record[0].index must fail.
    let mut m_idx = base_manifest;
    m_idx.delta_records[0].index = 9999;
    verify_ka_sub_12_delta(&m_idx, &inputs_bytes, &out_bytes)
        .expect_err("corrupted delta_record index must fail");
}

/// Ignored read-only golden generator for KA-SUB-12 on upstream `fpline-core::det`.
/// Prints observed `libm = "=0.2.15"` (`force-soft-floats`) digests; never writes files.
#[test]
#[ignore = "manual KA-SUB-12 golden generator (read-only; never writes manifest.toml)"]
fn ka_sub_12_generate_golden_digest() {
    let dir = repo_root().join("fixtures/golden/det/ka-sub-12");
    let inputs_bytes = fs::read(dir.join("inputs.bin")).expect("read inputs.bin");
    assert_eq!(&inputs_bytes[0..8], b"FPLNKA12");
    let count = u32::from_le_bytes(inputs_bytes[12..16].try_into().unwrap()) as usize;
    assert_eq!(count, 10_000);
    assert_eq!(inputs_bytes.len(), 16 + count * 24);

    let mut out_bytes = Vec::with_capacity(count * 9);
    for idx in 0..count {
        let off = 16 + idx * 24;
        let opcode = inputs_bytes[off];
        let a_bits = u64::from_le_bytes(inputs_bytes[off + 8..off + 16].try_into().unwrap());
        let b_bits = u64::from_le_bytes(inputs_bytes[off + 16..off + 24].try_into().unwrap());
        let out = eval_ka_sub_12_opcode(opcode, f64::from_bits(a_bits), f64::from_bits(b_bits))
            .unwrap_or_else(|e| panic!("unexpected error at idx={idx} op={opcode}: {e}"));
        assert!(CanonicalF64::new(out).is_ok(), "non-canonical output at {idx}");
        out_bytes.push(0u8);
        out_bytes.extend_from_slice(&out.to_bits().to_le_bytes());
    }

    let in_b3 = format!("blake3:{}", hash(&inputs_bytes).to_hex());
    let in_sha = sha256_hex(&inputs_bytes);
    let out_b3 = format!("blake3:{}", hash(&out_bytes).to_hex());
    let out_sha = sha256_hex(&out_bytes);
    let exp_max = exp(f64::from_bits(0x4086_2e42_fefa_39ef)).unwrap().to_bits();
    let ln_sub = ln(MIN_POSITIVE_SUBNORMAL_F64).unwrap().to_bits();
    println!("KA_SUB_12_INPUTS_BLAKE3={in_b3}");
    println!("KA_SUB_12_INPUTS_SHA256={in_sha}");
    println!("KA_SUB_12_OUTPUT_BLAKE3={out_b3}");
    println!("KA_SUB_12_OUTPUT_SHA256={out_sha}");
    println!("KA_SUB_12_OUTPUT_LEN={}", out_bytes.len());
    println!("KA_SUB_12_EXP_MAX_FINITE_BITS=0x{exp_max:016x}");
    println!("KA_SUB_12_LN_MIN_SUBNORMAL_BITS=0x{ln_sub:016x}");
    const HEX: &[u8; 16] = b"0123456789abcdef";
    for (chunk_idx, chunk) in out_bytes.chunks(900).enumerate() {
        let mut s = String::with_capacity(chunk.len() * 2);
        for &b in chunk {
            s.push(HEX[(b >> 4) as usize] as char);
            s.push(HEX[(b & 0x0f) as usize] as char);
        }
        println!("KA_SUB_12_HEX:{chunk_idx:03}:{s}");
    }
}

// ============================================================================
// 2. REVIEW-falsepass-3 12.4: NaN Guards (det + sqrt), Duplicate-Key Reduce,
//    and Exact WorldId Error Variants
// ============================================================================

#[test]
fn det_nan_and_domain_guards_all_ops_including_sqrt_pow_atan2() {
    // Explicit NaN rejection on every `det` function (both arguments for binary ops).
    assert_eq!(exp(f64::NAN), Err(NumericError::NaN));
    assert_eq!(ln(f64::NAN), Err(NumericError::NaN));
    assert_eq!(pow(f64::NAN, 2.0), Err(NumericError::NaN));
    assert_eq!(pow(2.0, f64::NAN), Err(NumericError::NaN));
    assert_eq!(pow(f64::NAN, f64::NAN), Err(NumericError::NaN));
    assert_eq!(sin(f64::NAN), Err(NumericError::NaN));
    assert_eq!(cos(f64::NAN), Err(NumericError::NaN));
    assert_eq!(atan2(f64::NAN, 1.0), Err(NumericError::NaN));
    assert_eq!(atan2(1.0, f64::NAN), Err(NumericError::NaN));
    assert_eq!(atan2(f64::NAN, f64::NAN), Err(NumericError::NaN));
    assert_eq!(cbrt(f64::NAN), Err(NumericError::NaN));

    // IEEE-754 f64::sqrt NaN/negative inputs rejected at the CanonicalF64 boundary.
    assert_eq!(CanonicalF64::new(f64::NAN.sqrt()), Err(NumericError::NaN));
    assert_eq!(CanonicalF64::new((-1.0_f64).sqrt()), Err(NumericError::NaN));
    assert_eq!(
        CanonicalF64::new(f64::INFINITY.sqrt()),
        Err(NumericError::NonFinite)
    );
    assert_eq!(
        CanonicalF64::new((-0.0_f64).sqrt()),
        Err(NumericError::NegativeZero)
    );
    assert_eq!(CanonicalF64::new(0.0_f64.sqrt()).unwrap().to_bits(), 0);

    // Negative-zero outputs from det are canonicalized to +0.0.
    assert_eq!(atan2(-0.0, 1.0).unwrap().to_bits(), 0);
    assert_eq!(cbrt(-0.0).unwrap().to_bits(), 0);
    assert_eq!(sin(-0.0).unwrap().to_bits(), 0);
}

#[test]
fn reduce_duplicate_key_permutation_property() {
    // REVIEW-falsepass-3 12.4: all 6 arrival permutations of `[(k, 1e16), (k, -1e16), (k, 1.0)]`
    // MUST refuse with `NumericError::DuplicateCanonicalIndex` rather than depending on order.
    let triples = [
        [("k", 1e16_f64), ("k", -1e16_f64), ("k", 1.0_f64)],
        [("k", 1e16_f64), ("k", 1.0_f64), ("k", -1e16_f64)],
        [("k", -1e16_f64), ("k", 1e16_f64), ("k", 1.0_f64)],
        [("k", -1e16_f64), ("k", 1.0_f64), ("k", 1e16_f64)],
        [("k", 1.0_f64), ("k", 1e16_f64), ("k", -1e16_f64)],
        [("k", 1.0_f64), ("k", -1e16_f64), ("k", 1e16_f64)],
    ];
    for perm in triples {
        assert_eq!(
            canonical_sum(perm),
            Err(NumericError::DuplicateCanonicalIndex),
            "duplicate key permutation {perm:?} must return DuplicateCanonicalIndex"
        );
    }

    // Distinct keys over all 6 permutations MUST produce bit-identical results.
    let distinct_perms = [
        [("k1", 1e16_f64), ("k2", -1e16_f64), ("k3", 1.0_f64)],
        [("k1", 1e16_f64), ("k3", 1.0_f64), ("k2", -1e16_f64)],
        [("k2", -1e16_f64), ("k1", 1e16_f64), ("k3", 1.0_f64)],
        [("k2", -1e16_f64), ("k3", 1.0_f64), ("k1", 1e16_f64)],
        [("k3", 1.0_f64), ("k1", 1e16_f64), ("k2", -1e16_f64)],
        [("k3", 1.0_f64), ("k2", -1e16_f64), ("k1", 1e16_f64)],
    ];
    let baseline = canonical_sum(distinct_perms[0]).unwrap().to_bits();
    for perm in &distinct_perms[1..] {
        assert_eq!(canonical_sum(*perm).unwrap().to_bits(), baseline);
    }

    // Parallel worker-count independence (1, 2, 8 workers) over canonical order.
    let items: Vec<(u32, f64)> = (0..1024u32)
        .map(|i| {
            let v = match i % 4 {
                0 => 1e12 + f64::from(i) * 0.125,
                1 => -1e12 + f64::from(i) * 0.25,
                2 => 0.0625,
                _ => -0.03125,
            };
            (i, v)
        })
        .collect();
    let expected = canonical_sum(items.clone()).unwrap().to_bits();
    for workers in [1usize, 2, 8] {
        let collected = thread::scope(|scope| {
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
        assert_eq!(canonical_sum(collected).unwrap().to_bits(), expected);
    }
    assert_eq!(pairwise_sum(&[f64::INFINITY]), Err(NumericError::NonFinite));
    assert_eq!(checked_sum_i128([i128::MAX, 1]), Err(NumericError::Overflow));
}

#[test]
fn world_id_shared_corpus_exact_error_variants() {
    let root = repo_root();
    let text = fs::read_to_string(root.join("data/fixtures/bd-012/world_id_corpus.toml"))
        .expect("read data/fixtures/bd-012/world_id_corpus.toml");

    let mut valid_rows: Vec<String> = Vec::new();
    let mut malformed_rows: Vec<(String, String)> = Vec::new();
    let mut section = "";
    let mut cur_raw: Option<String> = None;
    let mut cur_err: Option<String> = None;

    let flush = |sec: &str,
                 raw: &mut Option<String>,
                 err: &mut Option<String>,
                 valids: &mut Vec<String>,
                 mals: &mut Vec<(String, String)>| {
        if let Some(r) = raw.take() {
            if sec == "valid" {
                valids.push(r);
            } else if sec == "malformed" {
                let e = err
                    .take()
                    .unwrap_or_else(|| panic!("malformed `{r}` missing expected_error"));
                mals.push((r, e));
            }
        }
        *err = None;
    };

    for line_raw in text.lines() {
        let line = line_raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line == "[[valid]]" {
            flush(section, &mut cur_raw, &mut cur_err, &mut valid_rows, &mut malformed_rows);
            section = "valid";
            continue;
        }
        if line == "[[malformed]]" {
            flush(section, &mut cur_raw, &mut cur_err, &mut valid_rows, &mut malformed_rows);
            section = "malformed";
            continue;
        }
        if let Some(rest) = line.strip_prefix("raw =") {
            let v = rest.trim();
            assert!(v.starts_with('"') && v.ends_with('"'));
            cur_raw = Some(v[1..v.len() - 1].to_owned());
        } else if let Some(rest) = line.strip_prefix("expected_error =") {
            let v = rest.trim();
            assert!(v.starts_with('"') && v.ends_with('"'));
            cur_err = Some(v[1..v.len() - 1].to_owned());
        }
    }
    flush(section, &mut cur_raw, &mut cur_err, &mut valid_rows, &mut malformed_rows);

    assert!(valid_rows.len() >= 16, "expected >= 16 valid worlds");
    assert!(malformed_rows.len() >= 30, "expected >= 30 malformed worlds");

    for raw in &valid_rows {
        let w = WorldId::parse(raw).unwrap_or_else(|e| panic!("valid `{raw}` failed: {e}"));
        let printed = w.to_string();
        assert_eq!(&printed, raw);
        assert!(!printed.contains(':'));
        assert_eq!(WorldId::parse(&printed).unwrap(), w);
        assert_eq!(
            WorldId::from_canonical_bytes(&w.to_canonical_bytes()).unwrap(),
            w
        );
    }

    let mut seen_error_variants = BTreeSet::new();
    for (raw, expected_label) in &malformed_rows {
        let expected = parse_expected_id_error(expected_label);
        let actual = WorldId::parse(raw)
            .expect_err(&format!("malformed world `{raw}` must fail with {expected:?}"));
        assert_eq!(
            actual, expected,
            "malformed world `{raw}` returned wrong IdError variant"
        );
        seen_error_variants.insert(expected_label.clone());
    }

    // Also test TooLong (segment > 256 and whole string > 528) and InvalidUtf8 explicitly.
    let long_seg = format!("shp.{}", "a".repeat(257));
    assert_eq!(WorldId::parse(&long_seg), Err(IdError::TooLong));
    let long_total = format!("shp.{}", "a".repeat(530));
    assert_eq!(WorldId::parse(&long_total), Err(IdError::TooLong));
    assert_eq!(
        WorldId::from_canonical_bytes(&[0xff, 0xfe]),
        Err(IdError::InvalidUtf8)
    );
    for req in ["InvalidWorld", "InvalidOpid", "Empty", "InvalidCharacter", "InvalidSuffix"] {
        assert!(
            seen_error_variants.contains(req),
            "corpus must exercise IdError::{req}"
        );
    }
}

// ============================================================================
// 3. Pin Integrity, Classification, IDs, and D-12 / L-6 Closure Guards
// ============================================================================

#[test]
fn blake3_vectors_sha256_and_fd_core_00_pins_match() {
    let root = repo_root();
    let vec_bytes = fs::read(root.join("crates/fpline-core/fixtures/blake3/test_vectors.json"))
        .expect("read blake3/test_vectors.json");
    assert_eq!(
        sha256_hex(&vec_bytes),
        PINNED_BLAKE3_VECTORS_SHA256,
        "upstream BLAKE3 test_vectors.json SHA-256 drift"
    );

    let lock_text = fs::read_to_string(root.join("Cargo.lock")).expect("read Cargo.lock");
    let fd_toml =
        fs::read_to_string(root.join("registries/fd-core-00.toml")).expect("read fd-core-00.toml");
    let stack_lock =
        fs::read_to_string(root.join("franken-stack.lock")).expect("read franken-stack.lock");

    let blake3_cs = cargo_lock_package_checksum(&lock_text, "blake3", "1.8.2")
        .expect("Cargo.lock blake3@1.8.2");
    let libm_cs =
        cargo_lock_package_checksum(&lock_text, "libm", "0.2.15").expect("Cargo.lock libm@0.2.15");
    assert!(fd_toml.contains(&blake3_cs) && fd_toml.contains(&libm_cs));
    assert!(stack_lock.contains("id = \"FD-CORE-00\""));
    assert!(stack_lock.contains(&blake3_cs) && stack_lock.contains(&libm_cs));

    // Verify all 3 BLAKE3 modes + EffectDigest + Hasher streaming.
    let key = *b"whats the Elvish word for friend";
    let h = hash(b"abc");
    let kh = keyed_hash(&key, b"abc");
    let dk = Digest::from_bytes(derive_key("fpline.bd012.test/v1", b"abc"));
    assert_ne!(h, kh);
    assert_ne!(h, dk);
    assert_ne!(kh, dk);
    assert_eq!(EffectDigest::of(b"abc").as_bytes(), h.as_bytes());
    let mut inc = Hasher::new();
    inc.update(b"a").update(b"bc");
    assert_eq!(inc.finalize(), h);
}

#[test]
fn output_classification_and_ids_smoke() {
    assert_eq!(Digest::OUTPUT_CLASS, OutputClass::BitwisePortable);
    assert_eq!(EffectDigest::OUTPUT_CLASS, OutputClass::BitwisePortable);
    assert_eq!(CanonicalF64::OUTPUT_CLASS, OutputClass::BitwisePortable);
    assert_eq!(WorldId::OUTPUT_CLASS, OutputClass::Exact);
    assert_eq!(DeploymentId::OUTPUT_CLASS, OutputClass::Exact);
    assert_eq!(EpisodeAlias::OUTPUT_CLASS, OutputClass::Exact);
    assert_eq!(Opid::OUTPUT_CLASS, OutputClass::Exact);
    assert_eq!(BasisId::OUTPUT_CLASS, OutputClass::Exact);
    assert_eq!(ClaimId::OUTPUT_CLASS, OutputClass::Exact);
    assert_eq!(MeterId::OUTPUT_CLASS, OutputClass::Exact);
    assert_eq!(CalendarId::OUTPUT_CLASS, OutputClass::Exact);
    assert_eq!(ClauseId::OUTPUT_CLASS, OutputClass::Exact);
    assert_eq!(DomainId::OUTPUT_CLASS, OutputClass::Exact);
    assert_eq!(PlanId::OUTPUT_CLASS, OutputClass::Exact);
    assert_eq!(RuleId::OUTPUT_CLASS, OutputClass::Exact);
    assert_eq!(RuntimeId::OUTPUT_CLASS, OutputClass::Exact);
    assert_eq!(TariffId::OUTPUT_CLASS, OutputClass::Exact);

    assert!(!OutputClass::ThreadVariant.is_authority_eligible());
    assert!(OutputClass::ThreadVariant.require_authority().is_err());
    assert_eq!(Classified::<u64, Exact>::new(1).into_authority(), 1);
    assert_eq!(
        Classified::<u64, BitwisePortable>::new(2).into_authority(),
        2
    );
    let tv = Classified::<u64, ThreadVariant>::new(99);
    assert_eq!(*tv.get(), 99);

    let retired = ParsedId::parse("FPLINE-REF-381").unwrap();
    let target = ParsedId::parse("FPLINE-REF-301").unwrap();
    let mut tombstones = Tombstones::default();
    tombstones.insert(retired.clone(), target.clone()).unwrap();
    assert_eq!(tombstones.resolve(&retired), &target);
}

#[test]
fn neg_no_lift_row_and_no_frankensim_deps() {
    let root = repo_root();
    let lifts = fs::read_to_string(root.join("registries/lifts.toml")).expect("read lifts.toml");
    // Parse with BD-006's real TOML parser (`xtask/src/toml_lite.rs`) rather than a hand-rolled
    // line scanner so comments, literal/multiline strings, quoted/spaced table headers, dotted
    // subtables, and inline arrays are all handled faithfully (int2 failure 1).
    let live_doc = check_zero_lifts_toml(&lifts)
        .expect("M0 lifts.toml must parse cleanly with zero [[lift]] rows (D-12 / L-6)");
    assert_eq!(
        live_doc.root.get("schema_version").and_then(toml_lite::Value::as_i64),
        Some(2),
        "M0 lifts.toml must declare schema_version = 2"
    );

    // Edge matrix — cases that MUST pass with zero lifts:
    let clean_cases: &[(&str, &str, Option<(&str, &str)>)] = &[
        (
            "comment_only",
            "# [[lift]] comment only\nschema_version = 2\n",
            None,
        ),
        (
            "double_quoted_hash",
            "schema_version = 2\nnote = \"a # [[lift]]\"\n",
            Some(("note", "a # [[lift]]")),
        ),
        (
            "single_quoted_hash",
            "schema_version = 2\nnote = 'a # [[lift]]'\n",
            Some(("note", "a # [[lift]]")),
        ),
        (
            "single_quoted_dquote_with_trailing_comment",
            "schema_version = 2\nnote = 'a\"b' # [[lift]]\n",
            Some(("note", "a\"b")),
        ),
        (
            "multiline_basic_string_holding_lift",
            "schema_version = 2\nnote = \"\"\"\n[[lift]]\n\"\"\"\n",
            Some(("note", "[[lift]]\n")),
        ),
        (
            "multiline_literal_string_holding_lift",
            "schema_version = 2\nnote = '''\n[[lift]]\n'''\n",
            Some(("note", "[[lift]]\n")),
        ),
        (
            "explicit_empty_lift_array",
            "schema_version = 2\nlift = []\n",
            None,
        ),
    ];
    for (label, sample, exp_kv) in clean_cases {
        let doc = check_zero_lifts_toml(sample)
            .unwrap_or_else(|e| panic!("clean TOML edge case `{label}` must pass: {e}"));
        if let Some((k, exp_v)) = exp_kv {
            assert_eq!(
                doc.root.get(*k).and_then(toml_lite::Value::as_str),
                Some(*exp_v),
                "clean TOML edge case `{label}` misparsed `{k}`"
            );
        }
    }

    // Edge matrix — cases that MUST fail closed (non-empty lift array, non-array lift key, or parse error):
    let rejected_cases: &[(&str, &str)] = &[
        ("standard_lift_row", "schema_version = 2\n[[lift]]\nsource = \"a\"\n"),
        (
            "lift_row_trailing_comment",
            "schema_version = 2\n[[lift]] # trailing comment\nsource = \"a\"\n",
        ),
        ("spaced_brackets_lift", "schema_version = 2\n[[ lift ]]\nsource = \"a\"\n"),
        ("double_quoted_table_key", "schema_version = 2\n[[\"lift\"]]\nsource = \"a\"\n"),
        ("single_quoted_table_key", "schema_version = 2\n[['lift']]\nsource = \"a\"\n"),
        ("empty_lift_table", "schema_version = 2\n[lift]\n"),
        ("dotted_lift_subtable", "schema_version = 2\n[lift.sub]\nsource = \"a\"\n"),
        ("inline_lift_array", "schema_version = 2\nlift = [{ source = \"a\" }]\n"),
        (
            "inline_lift_array_extra_spaces",
            "schema_version = 2\nlift  = [{ source = \"a\" }]\n",
        ),
        ("scalar_empty_string_lift", "schema_version = 2\nlift = \"\"\n"),
        ("malformed_toml", "schema_version = 2\n[[lift\n"),
    ];
    for (label, sample) in rejected_cases {
        assert!(
            check_zero_lifts_toml(sample).is_err(),
            "TOML lift case `{label}` MUST be rejected"
        );
    }

    let lock = fs::read_to_string(root.join("Cargo.lock")).expect("read Cargo.lock");
    for forbidden in ["name = \"fs-blake3\"", "name = \"fs-math\"", "name = \"frankensim"] {
        assert!(
            !lock.contains(forbidden),
            "forbidden frankensim crate `{forbidden}` found in Cargo.lock (D-12 / L2-01)"
        );
    }
}
