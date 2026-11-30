#![forbid(unsafe_code)]

//! Cargo integration test wrapper and compiled probe entrypoints for
//! `tests/e2e/bd-012-core-determinism.sh` (BD-012, GATE-DET-01 M0 scope).
//!
//! Uses the shared `xtask/tests/common/mod.rs::assert_testlog_pass` helper so
//! the Cargo wrapper rejects `NOT-RUN`, interior `FAIL`, count mismatches, and
//! empty/malformed FMT-TESTLOG-1 logs.

#[allow(dead_code)]
#[path = "../../../xtask/tests/common/mod.rs"]
mod common;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use fpline_core::all_core_output_schemas;
use fpline_core::canon::{MIN_POSITIVE_SUBNORMAL_F64, encode_canonical_map};
use fpline_core::class::{
    FieldClass, OutputClass, OutputSchema, SchemaClassificationError, validate_output_schema,
};
use fpline_core::det::{DetOp, eval_ka_sub_12_op, exp, ln, sqrt};
use fpline_core::hash::{
    Hasher, derive_key, derive_key_with_context, derive_philox4x32_key, hash, keyed_hash,
};
use fpline_core::reduce::{CanonicalOrderKey, pairwise_sum_indexed, pairwise_sum_parallel};
use fpline_core::world::WorldId;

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

fn blake3_pattern(len: usize) -> Vec<u8> {
    (0..len).map(|i| (i % 251) as u8).collect()
}

fn extract_json_str(rest: &str) -> String {
    let s = rest.trim().trim_end_matches(',').trim();
    assert!(s.starts_with('"') && s.ends_with('"'));
    s[1..s.len() - 1].to_owned()
}

// ============================================================================
// Ignored compiled probes invoked by `tests/e2e/bd-012-core-determinism.sh`
// ============================================================================

#[test]
#[ignore = "probe invoked by tests/e2e/bd-012-core-determinism.sh"]
fn bd012_probe_blake3_vectors() {
    let path = repo_root().join("data/fixtures/bd-012/blake3_test_vectors.json");
    let text = fs::read_to_string(&path).expect("read blake3_test_vectors.json");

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

    let mut agg = Hasher::new();
    let mut empty_hash = String::new();
    for (len, exp_h, exp_k, exp_d) in &cases {
        let input = blake3_pattern(*len);
        let h = hash(&input);
        let k = keyed_hash(key, &input);
        let d = derive_key_with_context(&ctx, &input);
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

    let agg_digest = agg.finalize().to_prefixed_hex();
    println!(
        "BD012_JSON:{{\"verdict\":\"PASS\",\"vectors\":{},\"modes\":3,\"empty_hash\":\"{}\",\"all_outputs_blake3\":\"{}\",\"expected_vectors_sha256\":\"{}\"}}",
        cases.len(),
        empty_hash,
        agg_digest,
        PINNED_BLAKE3_VECTORS_SHA256
    );
}

#[test]
#[ignore = "probe invoked by tests/e2e/bd-012-core-determinism.sh"]
fn bd012_probe_ka_sub_12() {
    let dir = repo_root().join("fixtures/golden/det/ka-sub-12");
    let inputs_bytes = fs::read(dir.join("inputs.bin")).expect("read inputs.bin");
    assert_eq!(&inputs_bytes[0..8], b"FPLNKA12");
    let count = u32::from_le_bytes([
        inputs_bytes[12],
        inputs_bytes[13],
        inputs_bytes[14],
        inputs_bytes[15],
    ]) as usize;
    assert_eq!(count, 10_000);
    assert_eq!(inputs_bytes.len(), 16 + count * 24);

    let in_b3 = hash(&inputs_bytes).to_prefixed_hex();
    let mut out_hasher = Hasher::new();
    for idx in 0..count {
        let off = 16 + idx * 24;
        let op = DetOp::from_ka_sub_12_opcode(inputs_bytes[off]).expect("opcode");
        let a_bits = u64::from_le_bytes(inputs_bytes[off + 8..off + 16].try_into().unwrap());
        let b_bits = u64::from_le_bytes(inputs_bytes[off + 16..off + 24].try_into().unwrap());
        let out = eval_ka_sub_12_op(op, f64::from_bits(a_bits), f64::from_bits(b_bits))
            .unwrap_or_else(|e| panic!("KA-SUB-12 error at idx={idx}: {e}"));
        assert!(!out.is_nan(), "NaN at idx={idx}");
        let mut rec = [0u8; 9];
        rec[0] = 0;
        rec[1..9].copy_from_slice(&out.to_bits().to_le_bytes());
        out_hasher.update(&rec);
    }

    let out_b3 = out_hasher.finalize().to_prefixed_hex();
    let exp_max_bits = exp(f64::from_bits(0x4086_2e42_fefa_39ef))
        .unwrap()
        .to_bits();
    let ln_sub_bits = ln(MIN_POSITIVE_SUBNORMAL_F64).unwrap().to_bits();
    println!(
        "BD012_JSON:{{\"verdict\":\"PASS\",\"count\":{count},\"inputs_blake3\":\"{in_b3}\",\"output_blake3\":\"{out_b3}\",\"exp_max_finite_bits\":\"0x{exp_max_bits:016x}\",\"ln_min_subnormal_bits\":\"0x{ln_sub_bits:016x}\"}}"
    );
}

#[test]
#[ignore = "probe invoked by tests/e2e/bd-012-core-determinism.sh"]
fn bd012_probe_sqrt_anchor() {
    let mut inputs: Vec<u64> = vec![
        0.0_f64.to_bits(),
        1u64, // 5e-324 smallest subnormal
        f64::MIN_POSITIVE.to_bits(),
        0.25_f64.to_bits(),
        2.0_f64.to_bits(),
        3.0_f64.to_bits(),
        9.0_f64.to_bits(),
        1e-300_f64.to_bits(),
        1e300_f64.to_bits(),
        f64::MAX.to_bits(),
    ];
    let mut rng = SplitMix64(0xBD00_0012_5052_0064);
    while inputs.len() < 64 {
        let exp_e = 1 + (rng.next_u64() % 2045);
        let mant = rng.next_u64() & ((1u64 << 52) - 1);
        inputs.push((exp_e << 52) | mant);
    }

    let mut pairs = Vec::with_capacity(inputs.len());
    for bits in inputs {
        let out = sqrt(f64::from_bits(bits)).expect("non-negative finite sqrt");
        pairs.push(format!("[\"0x{bits:016x}\",\"0x{:016x}\"]", out.to_bits()));
    }
    println!(
        "BD012_JSON:{{\"verdict\":\"PASS\",\"count\":{},\"pairs\":[{}]}}",
        pairs.len(),
        pairs.join(",")
    );
}

#[test]
#[ignore = "probe invoked by tests/e2e/bd-012-core-determinism.sh"]
fn bd012_probe_properties() {
    // 1. Schedule-independent pairwise reduction (1, 2, 8 threads + shuffled order).
    let mut rng = SplitMix64(0xBD00_0012_504F_0002);
    let mut items = Vec::with_capacity(2048);
    for i in 0..2048usize {
        let route = format!("SEG-{:03}", i / 16);
        let measure = ((i % 16) as i64) * 500;
        let val = if i % 2 == 0 {
            1e10 + (rng.next_u64() % 500) as f64 * 1e-2
        } else {
            -1e10 + (rng.next_u64() % 500) as f64 * 1e-2
        };
        items.push((CanonicalOrderKey { route, measure }, val));
    }
    let base_bits = pairwise_sum_indexed(&items).unwrap().to_bits();
    for trial in 0..8 {
        let mut shuf = items.clone();
        for i in (1..shuf.len()).rev() {
            let j = (rng.next_u64() as usize) % (i + 1);
            shuf.swap(i, j);
        }
        for w in [1usize, 2, 8] {
            let got = pairwise_sum_parallel(&shuf, w).unwrap().to_bits();
            assert_eq!(got, base_bits, "reduction mismatch trial={trial} w={w}");
        }
    }

    // 2. Incremental hashing across chunk boundary.
    let sample = blake3_pattern(2051);
    let one = hash(&sample);
    let mut h = Hasher::new();
    h.update(&sample[..1023])
        .update(&sample[1023..1025])
        .update(&sample[1025..]);
    assert_eq!(h.finalize(), one);

    // 3. Map-order invariance.
    let mut m1 = BTreeMap::new();
    let mut m2 = BTreeMap::new();
    for i in 0..64 {
        m1.insert(format!("k{i:02}"), vec![i as u8]);
    }
    for i in (0..64).rev() {
        m2.insert(format!("k{i:02}"), vec![i as u8]);
    }
    assert_eq!(encode_canonical_map(&m1), encode_canonical_map(&m2));

    // 4. 10^6 stream domain isolation (truncated to Philox4x32-10 64-bit key width).
    const N: u64 = 1_000_000;
    const H_CTX: &str = "fpline.gym.hidden.meter_noise/v1";
    const O_CTX: &str = "fpline.pub.observable.meter_noise/v1";
    let mut hk_all = Vec::with_capacity(N as usize);
    let mut ok_all = Vec::with_capacity(N as usize);
    let mut sid = [0u8; 24];
    sid[..8].copy_from_slice(b"MTR-0001");
    for i in 0..N {
        sid[8..16].copy_from_slice(&i.to_le_bytes());
        sid[16..24].copy_from_slice(&(2027_0101u64 + (i % 365)).to_le_bytes());
        let hk = derive_philox4x32_key(H_CTX, &sid);
        let ok = derive_philox4x32_key(O_CTX, &sid);
        hk_all.push((u64::from(hk[1]) << 32) | u64::from(hk[0]));
        ok_all.push((u64::from(ok[1]) << 32) | u64::from(ok[0]));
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

    // Static derive_key sanity check.
    let _ = derive_key("fpline.test.probe/v1", b"ok");
    println!(
        "BD012_JSON:{{\"verdict\":\"PASS\",\"reduction_bits\":\"0x{base_bits:016x}\",\"domain_streams\":{N},\"domain_collisions\":{collisions},\"incremental_ok\":true,\"map_order_ok\":true}}"
    );
}

#[test]
#[ignore = "probe invoked by tests/e2e/bd-012-core-determinism.sh"]
fn bd012_probe_world_and_classification() {
    let text = fs::read_to_string(repo_root().join("data/fixtures/bd-012/world_id_corpus.toml"))
        .expect("read world_id_corpus.toml");
    let mut valid_count = 0usize;
    let mut malformed_rejected = 0usize;
    let mut section = "";
    for raw in text.lines() {
        let line = raw.trim();
        if line == "[[valid]]" {
            section = "valid";
            continue;
        }
        if line == "[[malformed]]" {
            section = "malformed";
            continue;
        }
        if let Some(rest) = line.strip_prefix("raw =") {
            let s = rest.trim().trim_matches('"');
            if section == "valid" {
                let w = WorldId::parse(s).unwrap_or_else(|e| panic!("valid `{s}` failed: {e}"));
                let printed = w.to_canonical_string();
                assert_eq!(printed, s);
                assert!(!printed.contains(':'));
                assert_eq!(WorldId::parse(&printed).unwrap(), w);
                assert_eq!(WorldId::from_canonical_bytes(&w.to_canonical_bytes()).unwrap(), w);
                valid_count += 1;
            } else if section == "malformed" {
                assert!(WorldId::parse(s).is_err(), "malformed `{s}` must fail");
                malformed_rejected += 1;
            }
        }
    }

    let schemas = all_core_output_schemas();
    for s in &schemas {
        validate_output_schema(s, true).expect("core schema must pass");
    }

    let uncl = OutputSchema {
        type_name: "ProbeUnclassified",
        authoritative: true,
        fields: vec![FieldClass::unclassified("raw_num")],
    };
    let uncl_caught = validate_output_schema(&uncl, true)
        .err()
        .is_some_and(|e| {
            e.iter()
                .any(|x| matches!(x, SchemaClassificationError::UnclassifiedField { .. }))
        });
    assert!(uncl_caught);

    let tv = OutputSchema {
        type_name: "ProbeThreadVariant",
        authoritative: true,
        fields: vec![FieldClass::classified("profile_ns", OutputClass::ThreadVariant)],
    };
    let tv_excluded = !OutputClass::ThreadVariant.is_certifiable()
        && !OutputClass::ThreadVariant.is_scorable()
        && !OutputClass::ThreadVariant.is_authoritative()
        && validate_output_schema(&tv, true).err().is_some_and(|e| {
            e.iter().any(|x| {
                matches!(
                    x,
                    SchemaClassificationError::ThreadVariantInAuthority { .. }
                )
            })
        });
    assert!(tv_excluded);

    println!(
        "BD012_JSON:{{\"verdict\":\"PASS\",\"valid_worlds\":{valid_count},\"malformed_rejected\":{malformed_rejected},\"core_schemas\":{},\"unclassified_caught\":{uncl_caught},\"thread_variant_excluded\":{tv_excluded}}}",
        schemas.len()
    );
}

// ============================================================================
// Main Cargo E2E integration test wrapper (`tests/e2e/bd-012-core-determinism.sh`)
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
    // Walk up from `<profile>/deps/<exe>` or `<profile>/build/<pkg>/<hash>/out/<exe>`
    // to `<profile>` so the e2e script locates compiled `.rlib`/`.rmeta` artifacts under
    // both classic Cargo `deps/` and nightly Cargo `build-dir` layouts.
    let deps_dir = current_exe
        .ancestors()
        .find(|p| matches!(p.file_name().and_then(|n| n.to_str()), Some("deps" | "build")))
        .and_then(Path::parent)
        .or_else(|| current_exe.parent())
        .expect("test binary must reside inside Cargo target directory");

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
        .env("FPLINE_CORE_DEPS_DIR", deps_dir)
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
        pass_count >= 12 && total_lines >= 14,
        "expected >= 12 passed BD-012 steps (>= 14 FMT-TESTLOG-1 records), got pass={pass_count}, lines={total_lines}"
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
                "seq {idx} missing required PR7/FMT-TESTLOG-1 fragment `{required_key}`: {line}"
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

    let _ = fs::remove_file(&log_path);
    let _ = fs::remove_file(&receipt_path);
}
