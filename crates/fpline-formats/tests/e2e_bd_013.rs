#![forbid(unsafe_code)]

//! Cargo integration test wrapper and compiled probes for
//! `tests/e2e/bd-013-formats-codec.sh` (BD-013, `fpline-formats`).
//!
//! Uses shared `xtask/tests/common/mod.rs::{assert_testlog_pass, format_non_pass_steps}`
//! so central failures print every non-PASS step's name and reason immediately.

#[allow(dead_code)]
#[path = "../../../xtask/tests/common/mod.rs"]
mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use fpline_core::hash::{Hasher, hash};
use fpline_formats::{
    CanonReader, CanonWriter, DEFAULT_MAX_BODY_BYTES, DurableFormat, FormatError, HEADER_LEN,
    MAX_QTY_BODY_BYTES, SeedTag, decode_frame, decode_kit_dispatch_live,
    decode_kit_dispatch_v1_archived, decode_qty, decode_testlog_line, decode_testlog_stream,
    encode_kit_dispatch_v1, encode_kit_dispatch_v2, encode_kit_dispatch_v3, encode_qty,
    encode_testlog_stream, run_fuzz_smoke, crc32c,
};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("crates/fpline-formats sits two levels below repository root")
        .to_path_buf()
}

fn golden_dir(sub: &str) -> PathBuf {
    repo_root().join("fixtures/golden/formats").join(sub)
}

// ============================================================================
// Ignored compiled probes invoked by `tests/e2e/bd-013-formats-codec.sh`
// ============================================================================

#[test]
#[ignore = "probe invoked by tests/e2e/bd-013-formats-codec.sh"]
fn bd013_probe_crc32c_vectors() {
    let asc: Vec<u8> = (0u8..32).collect();
    let desc: Vec<u8> = (0u8..32).rev().collect();
    let iscsi: [u8; 48] = [
        0x01, 0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x14, 0x00, 0x00, 0x00, 0x00, 0x00, 0x04, 0x00,
        0x00, 0x00, 0x00, 0x14, 0x00, 0x00, 0x00, 0x18,
        0x28, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x02, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    ];
    println!(
        "BD013_JSON:{{\"verdict\":\"PASS\",\"check_123456789\":\"0x{:08x}\",\"zeros32\":\"0x{:08x}\",\"ones32\":\"0x{:08x}\",\"asc32\":\"0x{:08x}\",\"desc32\":\"0x{:08x}\",\"iscsi_read10\":\"0x{:08x}\"}}",
        crc32c(b"123456789"),
        crc32c(&[0x00u8; 32]),
        crc32c(&[0xFFu8; 32]),
        crc32c(&asc),
        crc32c(&desc),
        crc32c(&iscsi),
    );
}

#[test]
#[ignore = "probe invoked by tests/e2e/bd-013-formats-codec.sh"]
fn bd013_probe_qty_goldens() {
    let dir = golden_dir("fmt-qty-1/v1");
    let names = [
        "bbl_10_2",
        "dth_1234_567",
        "fraction_10_9",
        "i128_max",
        "i128_min",
        "mcf_10_3",
        "money_cad_123_45",
        "money_usd_neg_5_00",
        "negative_small_dth",
        "scale_distinct_1_50",
        "scale_distinct_1_500",
    ];
    let mut agg = Hasher::new();
    for name in names {
        let bin = fs::read(dir.join(format!("{name}.bin"))).expect("read qty bin");
        let exp_json = fs::read_to_string(dir.join(format!("{name}.json"))).expect("read qty json");
        let dec = decode_qty(&bin).unwrap_or_else(|e| panic!("decode {name} failed: {e}"));
        let re = encode_qty(&dec).unwrap_or_else(|e| panic!("encode {name} failed: {e}"));
        assert_eq!(re, bin, "byte round-trip drift on {name}");
        assert_eq!(dec.to_canonical_json(), exp_json.trim_end(), "json drift on {name}");
        agg.update(&(re.len() as u64).to_le_bytes()).update(&re);
    }
    let agg_digest = agg.finalize().to_prefixed_hex();
    println!(
        "BD013_JSON:{{\"verdict\":\"PASS\",\"count\":{},\"all_bytes_blake3\":\"{agg_digest}\"}}",
        names.len()
    );
}

#[test]
#[ignore = "probe invoked by tests/e2e/bd-013-formats-codec.sh"]
fn bd013_probe_kit_dispatch() {
    let dir = golden_dir("kit-dispatch");
    let v1 = fs::read(dir.join("v1/record.bin")).unwrap();
    let v2 = fs::read(dir.join("v2/record.bin")).unwrap();
    let v3 = fs::read(dir.join("v3/record.bin")).unwrap();

    // v1 (N-2) refused on live reader, accepted on archived v1 decoder
    let v1_live_refused = matches!(
        decode_kit_dispatch_live(&v1),
        Err(FormatError::ArchivedDecoderRequired {
            format: "kit-dispatch",
            version: 1,
            live_min_version: 2,
        })
    );
    assert!(v1_live_refused);
    let arch_v1 = decode_kit_dispatch_v1_archived(&v1).unwrap();
    assert_eq!(encode_kit_dispatch_v1(arch_v1.record.record_id, arch_v1.record.value).unwrap(), v1);

    // v2 (N-1) accepted on live reader and migrates losslessly to v3
    let live_v2 = decode_kit_dispatch_live(&v2).unwrap();
    assert_eq!(live_v2.wire_version, 2);
    assert_eq!(
        encode_kit_dispatch_v2(
            live_v2.record.record_id,
            live_v2.record.value,
            live_v2.record.labels.iter().map(String::as_str),
        )
        .unwrap(),
        v2
    );
    let migrated = encode_kit_dispatch_v3(&live_v2.record).unwrap();
    let migrated_dec = decode_kit_dispatch_live(&migrated).unwrap();
    assert_eq!(migrated_dec.wire_version, 3);
    assert_eq!(migrated_dec.record, live_v2.record);

    // v3 (N) accepted on live reader
    let live_v3 = decode_kit_dispatch_live(&v3).unwrap();
    assert_eq!(live_v3.wire_version, 3);
    let re_v3 = encode_kit_dispatch_v3(&live_v3.record).unwrap();
    assert_eq!(re_v3, v3);

    let mut agg = Hasher::new();
    agg.update(&v1).update(&v2).update(&re_v3).update(&migrated);
    let dig = agg.finalize().to_prefixed_hex();
    println!(
        "BD013_JSON:{{\"verdict\":\"PASS\",\"v1_live_refused\":true,\"v1_archived_ok\":true,\"v2_n_minus_1_ok\":true,\"v2_migrated_to_v3_ok\":true,\"v3_ok\":true,\"dispatch_bytes_blake3\":\"{dig}\"}}"
    );
}

#[test]
#[ignore = "probe invoked by tests/e2e/bd-013-formats-codec.sh"]
fn bd013_probe_testlog_v1() {
    let raw = fs::read(golden_dir("fmt-testlog-1/v1").join("sample_run.ndjson")).unwrap();
    let stream = decode_testlog_stream(&raw).expect("decode golden FMT-TESTLOG-1");
    let re = encode_testlog_stream(&stream.records).expect("re-encode FMT-TESTLOG-1");
    assert_eq!(re, raw);
    assert!(matches!(stream.records[1].seed, SeedTag::Commitment(_)));

    let text = std::str::from_utf8(&raw).unwrap();
    let sealed = text.lines().nth(1).unwrap();
    let neg_seed_commit = matches!(
        decode_testlog_line(&sealed.replace("\"seed\":", "\"seed_commitment\":")),
        Err(FormatError::ForbiddenField { field: "seed_commitment" })
    );
    let neg_v2 = matches!(
        decode_testlog_line(&sealed.replace("fpline.testlog/1", "fpline.testlog/2")),
        Err(FormatError::UnsupportedVersion { version: 2, .. })
    );
    let neg_trunc = decode_testlog_line(&sealed[..sealed.len() - 4]).is_err();
    let neg_noncanon = matches!(
        decode_testlog_line(&sealed.replacen("\"schema\":\"fpline.testlog/1\"", "\"schema\": \"fpline.testlog/1\"", 1)),
        Err(FormatError::NonCanonicalEncoding { .. })
    );
    let neg_missing = matches!(
        decode_testlog_line(&sealed.replace(",\"verdict\":\"PASS\"", "")),
        Err(FormatError::MissingField { field: "verdict" })
    );
    assert!(neg_seed_commit && neg_v2 && neg_trunc && neg_noncanon && neg_missing);

    println!(
        "BD013_JSON:{{\"verdict\":\"PASS\",\"records\":{},\"log_digest\":\"{}\",\"trace_digest\":\"{}\",\"negatives_caught\":5}}",
        stream.records.len(),
        stream.log_digest.to_prefixed_hex(),
        stream.trace_digest.to_prefixed_hex(),
    );
}

#[test]
#[ignore = "probe invoked by tests/e2e/bd-013-formats-codec.sh"]
fn bd013_probe_mutations() {
    let valid = fs::read(golden_dir("fmt-qty-1/v1").join("dth_1234_567.bin")).unwrap();

    // 1. CRC bitflip
    let mut m_crc = valid.clone();
    m_crc[HEADER_LEN] ^= 0x01;
    let crc_caught = matches!(decode_qty(&m_crc), Err(FormatError::CrcMismatch { .. }));

    // 2. Truncated
    let trunc_caught = matches!(
        decode_qty(&valid[..valid.len() - 1]),
        Err(FormatError::Truncated { .. })
    );

    // 3. Bad magic
    let mut m_magic = valid.clone();
    m_magic[0..4].copy_from_slice(b"FPLM");
    let magic_caught = matches!(decode_qty(&m_magic), Err(FormatError::BadMagic { .. }));

    // 4. Unsupported version (v2 on FMT-QTY-1 v1)
    let mut m_ver = valid.clone();
    m_ver[6..8].copy_from_slice(&2u16.to_le_bytes());
    let ver_caught = matches!(decode_qty(&m_ver), Err(FormatError::UnsupportedVersion { version: 2, .. }));

    // 5. Oversized length before allocation
    let mut m_len = Vec::with_capacity(HEADER_LEN);
    m_len.extend_from_slice(b"FPLN");
    m_len.extend_from_slice(&DurableFormat::FmtQty.tag().to_le_bytes());
    m_len.extend_from_slice(&1u16.to_le_bytes());
    m_len.extend_from_slice(&u32::MAX.to_le_bytes());
    m_len.extend_from_slice(&0u32.to_le_bytes());
    let len_caught = matches!(
        decode_qty(&m_len),
        Err(FormatError::LengthExceedsBound { max: MAX_QTY_BODY_BYTES, .. })
    ) && matches!(
        decode_frame(&m_len, DEFAULT_MAX_BODY_BYTES),
        Err(FormatError::LengthExceedsBound { max: DEFAULT_MAX_BODY_BYTES, .. })
    );

    // 6. Non-canonical key order
    let mut bad_set = CanonWriter::new();
    bad_set.write_u32(2);
    bad_set.write_str("z").unwrap();
    bad_set.write_str("a").unwrap();
    let order_caught = matches!(
        CanonReader::new(bad_set.as_bytes()).read_canonical_set(16),
        Err(FormatError::NonCanonicalOrder { .. })
    );

    // 7. Canonical float NaN and -0.0
    let mut fw = CanonWriter::new();
    let float_caught = matches!(fw.write_canonical_f64(f64::NAN), Err(FormatError::InvalidFloat { .. }))
        && matches!(fw.write_canonical_f64(-0.0), Err(FormatError::InvalidFloat { .. }))
        && matches!(
            CanonReader::new(&(-0.0_f64).to_bits().to_le_bytes()).read_canonical_f64(),
            Err(FormatError::InvalidFloat { .. })
        );

    println!(
        "BD013_JSON:{{\"verdict\":\"PASS\",\"crc_bitflip\":{crc_caught},\"truncated\":{trunc_caught},\"bad_magic\":{magic_caught},\"unsupported_version\":{ver_caught},\"oversized_length\":{len_caught},\"non_canonical_order\":{order_caught},\"canonical_float\":{float_caught}}}"
    );
}

#[test]
#[ignore = "probe invoked by tests/e2e/bd-013-formats-codec.sh"]
fn bd013_probe_fuzz_smoke() {
    let seed_paths = [
        "fmt-qty-1/v1/dth_1234_567.bin",
        "fmt-qty-1/v1/mcf_10_3.bin",
        "fmt-qty-1/v1/bbl_10_2.bin",
        "fmt-qty-1/v1/fraction_10_9.bin",
        "fmt-qty-1/v1/scale_distinct_1_50.bin",
        "fmt-qty-1/v1/scale_distinct_1_500.bin",
        "fmt-qty-1/v1/negative_small_dth.bin",
        "fmt-qty-1/v1/money_cad_123_45.bin",
        "fmt-qty-1/v1/money_usd_neg_5_00.bin",
        "fmt-qty-1/v1/i128_min.bin",
        "fmt-qty-1/v1/i128_max.bin",
        "kit-dispatch/v1/record.bin",
        "kit-dispatch/v2/record.bin",
        "kit-dispatch/v3/record.bin",
        "fmt-testlog-1/v1/sample_run.ndjson",
    ];
    let blobs: Vec<Vec<u8>> = seed_paths.iter().map(|p| fs::read(golden_dir(p)).unwrap()).collect();
    let refs: Vec<&[u8]> = blobs.iter().map(Vec::as_slice).collect();
    let seed = 0xBD00_0013_F022_1000u64;
    let rep = run_fuzz_smoke(seed, &refs, 10_000);
    assert_eq!(rep.crashes, 0);
    // Also verify corpus digest matches direct hash over length-prefixed blobs.
    let mut flat = Vec::new();
    for b in &blobs {
        flat.extend_from_slice(&(b.len() as u64).to_le_bytes());
        flat.extend_from_slice(b);
    }
    assert_eq!(rep.corpus_digest, hash(&flat));
    println!(
        "BD013_JSON:{{\"verdict\":\"PASS\",\"seed\":\"{seed}\",\"inputs_executed\":{},\"crashes\":{},\"corpus_digest\":\"{}\",\"soak_24h_status\":\"not_run_in_ci\"}}",
        rep.inputs_executed,
        rep.crashes,
        rep.corpus_digest.to_prefixed_hex(),
    );
}

// ============================================================================
// Main Cargo E2E integration test wrapper (`tests/e2e/bd-013-formats-codec.sh`)
// ============================================================================

#[test]
fn e2e_bd_013_formats_codec() {
    let root = repo_root();
    let script = root.join("tests/e2e/bd-013-formats-codec.sh");
    assert!(
        script.is_file(),
        "missing BD-013 e2e script at {}",
        script.display()
    );

    let current_exe = std::env::current_exe().expect("resolve compiled e2e_bd_013 test binary");
    let log_path = std::env::temp_dir().join(format!(
        "fpline-e2e-bd-013-{}.ndjson",
        std::process::id()
    ));
    let receipt_path = std::env::temp_dir().join(format!(
        "fpline-e2e-bd-013-lane-{}.json",
        std::process::id()
    ));

    let output = Command::new("bash")
        .arg(&script)
        .arg(&log_path)
        .current_dir(&root)
        .env("FPLINE_FORMATS_TEST_BIN", &current_exe)
        .env("FPLINE_LANE_RECEIPT_OUT", &receipt_path)
        .output()
        .expect("failed to execute tests/e2e/bd-013-formats-codec.sh");

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    if !output.status.success() {
        let failing = common::format_non_pass_steps(&log_path);
        let _ = fs::remove_file(&log_path);
        let _ = fs::remove_file(&receipt_path);
        panic!(
            "BD-013 e2e script failed ({}):\nnon-PASS steps:\n{failing}\nstdout: {stdout}\nstderr: {stderr}",
            output.status
        );
    }
    assert!(
        stdout.contains("\"log_digest\":\"blake3:") && stdout.contains("\"trace_digest\":\"blake3:"),
        "BD-013 e2e summary must cite both log_digest and trace_digest; stdout={stdout}"
    );

    let (pass_count, total_lines) = common::assert_testlog_pass(&log_path);
    assert!(
        pass_count >= 14 && total_lines >= 16,
        "expected >= 14 passed BD-013 steps (>= 16 FMT-TESTLOG-1 records), got pass={pass_count}, lines={total_lines}"
    );

    // Also round-trip our own emitted FMT-TESTLOG-1 NDJSON log through our new S0 Rust codec!
    let log_bytes = fs::read(&log_path).expect("read BD-013 emitted FMT-TESTLOG-1 log");
    let parsed_stream =
        decode_testlog_stream(&log_bytes).expect("BD-013 emitted log must decode under fpline-formats::testlog");
    assert_eq!(parsed_stream.records.len(), total_lines);
    let reencoded = encode_testlog_stream(&parsed_stream.records)
        .expect("re-encoding BD-013 emitted log must succeed");
    assert_eq!(
        reencoded, log_bytes,
        "fpline-formats::testlog must round-trip testlog_v1.py canonical NDJSON byte for byte"
    );

    let log_text = std::str::from_utf8(&log_bytes).unwrap();
    for (idx, line) in log_text.lines().enumerate() {
        for required_key in [
            "\"bead\":\"BD-013\"",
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
            "seq {idx} must not emit product FPLINE-REF-* refusal codes for S0 fpline-formats"
        );
    }

    let _ = fs::remove_file(&log_path);
    let _ = fs::remove_file(&receipt_path);
}
