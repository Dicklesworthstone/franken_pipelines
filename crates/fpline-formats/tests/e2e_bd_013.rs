#![forbid(unsafe_code)]

//! Cargo integration test wrapper and compiled probes for
//! `tests/e2e/bd-013-formats-codec.sh` (BD-013, adapted to upstream `fpline-formats`).

#[allow(dead_code)]
#[path = "../../../xtask/tests/common/mod.rs"]
mod common;

#[path = "../fuzz/fuzz_targets/fpln_codec_driver.rs"]
mod fpln_codec_driver;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use fpline_core::hash::hash;
use fpline_formats::frame::{self, VersionPolicy};
use fpline_formats::qty;
use fpline_formats::testlog::{self, Record, Value};
use fpline_formats::{CodecError, canonical_set, decode_f64, encode_f64};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("crates/fpline-formats sits two levels below repository root")
        .to_path_buf()
}

fn golden_dir() -> PathBuf {
    repo_root().join("fixtures/golden/formats")
}

fn cargo_profile_dir(executable: &Path) -> Option<&Path> {
    let dir = executable.parent()?;
    let profile_dir = match dir.file_name()?.to_str()? {
        "deps" => dir.parent()?,
        "out" => {
            let unit = dir.parent()?;
            let package = unit.parent()?;
            let build = package.parent()?;
            let hash = unit.file_name()?.to_str()?;
            if package.file_name()?.to_str()? != "fpline-formats" || build.file_name()?.to_str()? != "build"
                || hash.len() != 16 || !hash.bytes().all(|b| b.is_ascii_hexdigit())
            {
                return None;
            }
            build.parent()?
        }
        _ => return None,
    };
    matches!(profile_dir.file_name()?.to_str()?, "debug" | "release").then_some(profile_dir)
}

fn cargo_mode(executable: &Path) -> Option<&str> {
    cargo_profile_dir(executable)?.file_name()?.to_str()
}

fn compiled_target() -> &'static str {
    match (std::env::consts::ARCH, std::env::consts::OS) {
        ("x86_64", "linux") if cfg!(target_env = "gnu") => "x86_64-unknown-linux-gnu",
        ("aarch64", "macos") => "aarch64-apple-darwin",
        _ => "",
    }
}

// ============================================================================
// Ignored compiled probes invoked by `tests/e2e/bd-013-formats-codec.sh`
// ============================================================================

#[test]
#[ignore = "probe invoked by tests/e2e/bd-013-formats-codec.sh"]
fn bd013_probe_crc32c_vectors() {
    let inc: Vec<u8> = (0x00u8..=0x1Fu8).collect();
    let dec: Vec<u8> = (0x00u8..=0x1Fu8).rev().collect();
    const ISCSI_READ10_PDU: [u8; 48] = [
        0x01, 0xc0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x14, 0x00, 0x00, 0x00, 0x00, 0x00, 0x04, 0x00, 0x00, 0x00, 0x00, 0x14, 0x00, 0x00,
        0x00, 0x18, 0x28, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x02, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00,
    ];

    let empty = frame::crc32c(b"");
    let check = frame::crc32c(b"123456789");
    let zeros = frame::crc32c(&[0x00u8; 32]);
    let ones = frame::crc32c(&[0xFFu8; 32]);
    let inc_c = frame::crc32c(&inc);
    let dec_c = frame::crc32c(&dec);
    let pdu = frame::crc32c(&ISCSI_READ10_PDU);

    assert_eq!(empty, 0x0000_0000);
    assert_eq!(check, 0xE306_9283);
    assert_eq!(zeros, 0x8A91_36AA);
    assert_eq!(ones, 0x62A8_AB43);
    assert_eq!(inc_c, 0x46DD_794E);
    assert_eq!(dec_c, 0x113F_DB5C);
    assert_eq!(pdu, 0xD996_3A56);

    let executable = std::env::current_exe().and_then(fs::canonicalize).expect("resolve actual Cargo test executable");
    let mode = cargo_mode(&executable).unwrap_or("");
    let target = compiled_target();
    let explicit_target = !target.is_empty() && cargo_profile_dir(&executable).and_then(Path::parent)
        .and_then(Path::file_name).and_then(std::ffi::OsStr::to_str) == Some(target);
    println!(
        "BD013_JSON:{{\"verdict\":\"PASS\",\"empty\":\"0x{empty:08x}\",\"check\":\"0x{check:08x}\",\"zeros32\":\"0x{zeros:08x}\",\"ones32\":\"0x{ones:08x}\",\"inc32\":\"0x{inc_c:08x}\",\"dec32\":\"0x{dec_c:08x}\",\"iscsi_read10\":\"0x{pdu:08x}\",\"cargo_mode\":\"{mode}\",\"cargo_target\":\"{target}\",\"cargo_explicit_target\":{explicit_target}}}"
    );
}

#[test]
#[ignore = "probe invoked by tests/e2e/bd-013-formats-codec.sh"]
fn bd013_probe_qty_goldens() {
    let dir = golden_dir().join("fmt-qty-1/v1");
    let names = [
        "bbl",
        "cad",
        "dth",
        "fraction",
        "max",
        "mcf",
        "min",
        "negative",
        "precision2",
        "precision3",
        "usd",
    ];
    let mut agg = fpline_core::hash::Hasher::new();
    agg.update(b"fpline.bd013.fmt_qty_1_v1/1\0");
    for name in names {
        let bytes = fs::read(dir.join(format!("{name}.bin"))).expect("read qty bin");
        let decoded = qty::decode(&bytes).unwrap_or_else(|e| panic!("decode {name}: {e}"));
        let reencoded = qty::encode(&decoded).unwrap_or_else(|e| panic!("encode {name}: {e}"));
        assert_eq!(reencoded, bytes, "byte-for-byte roundtrip mismatch on {name}");
        agg.update(&u64::try_from(name.len()).unwrap().to_le_bytes());
        agg.update(name.as_bytes());
        agg.update(&u64::try_from(reencoded.len()).unwrap().to_le_bytes());
        agg.update(&reencoded);
    }

    let p2 = fs::read(dir.join("precision2.bin")).unwrap();
    let p3 = fs::read(dir.join("precision3.bin")).unwrap();
    assert_ne!(p2, p3, "1.50 and 1.500 must remain distinct records");

    let mut huge = qty::decode(&fs::read(dir.join("dth.bin")).unwrap()).unwrap();
    huge.mantissa = (1_i128 << 60) + 1;
    let huge_rt = qty::decode(&qty::encode(&huge).unwrap()).unwrap();
    assert_eq!(huge_rt.mantissa, (1_i128 << 60) + 1);

    let digest = format!("blake3:{}", agg.finalize().to_hex());
    println!(
        "BD013_JSON:{{\"verdict\":\"PASS\",\"count\":{},\"scale_distinct\":true,\"exact_2_60_plus_1\":true,\"all_goldens_blake3\":\"{digest}\"}}",
        names.len()
    );
}

#[test]
#[ignore = "probe invoked by tests/e2e/bd-013-formats-codec.sh"]
fn bd013_probe_kit_dispatch() {
    let dir = golden_dir().join("kit-dispatch");
    let v1 = fs::read(dir.join("v1.bin")).unwrap();
    let v2 = fs::read(dir.join("v2.bin")).unwrap();
    let v3 = fs::read(dir.join("v3.bin")).unwrap();

    let policy_v3 = VersionPolicy::new(1, 3).unwrap();
    let f2 = frame::decode(&v2, u16::MAX, policy_v3, 64).unwrap();
    let f3 = frame::decode(&v3, u16::MAX, policy_v3, 64).unwrap();
    assert_eq!(f2.version, 2);
    assert_eq!(f3.version, 3);

    let v2_val = i64::from_le_bytes(f2.body.try_into().unwrap());
    let v3_val: i64 = std::str::from_utf8(f3.body).unwrap().parse().unwrap();
    assert_eq!(v2_val, 73);
    assert_eq!(v3_val, 73);

    // N-2 on live v3 policy refuses with ArchivedDecoderRequired.
    let n2_err = frame::decode(&v1, u16::MAX, policy_v3, 64);
    assert_eq!(
        n2_err,
        Err(CodecError::ArchivedDecoderRequired {
            observed: 1,
            oldest_live: 2
        })
    );

    // Explicit archived v1 reader decodes v1 to 73.
    let f1 = frame::decode(&v1, u16::MAX, VersionPolicy::initial(), 64).unwrap();
    let v1_val = i64::from(i32::from_le_bytes(f1.body.try_into().unwrap()));
    assert_eq!(v1_val, 73);

    // Migration from N-1 (v2) to N (v3) matches v3 golden bytes verbatim.
    let migrated = frame::encode(u16::MAX, 3, v2_val.to_string().as_bytes(), 64).unwrap();
    assert_eq!(migrated, v3);
    let migration_digest = hash(&migrated).to_hex();

    println!(
        "BD013_JSON:{{\"verdict\":\"PASS\",\"v1_archived_value\":{v1_val},\"v2_live_value\":{v2_val},\"v3_live_value\":{v3_val},\"n_minus_2_archived_error\":true,\"migration_exact\":true,\"migration_blake3\":\"blake3:{migration_digest}\"}}"
    );
}

#[test]
#[ignore = "probe invoked by tests/e2e/bd-013-formats-codec.sh"]
fn bd013_probe_testlog_v1() {
    let raw = fs::read(golden_dir().join("fmt-testlog-1/v1/protocol.ndjson")).unwrap();
    let recs = testlog::decode(&raw).expect("decode protocol.ndjson");
    assert_eq!(recs.len(), 3);
    let reencoded = testlog::encode(&recs).expect("re-encode protocol.ndjson");
    assert_eq!(reencoded, raw);

    let sealed_kind = recs[1]
        .get("seed")
        .and_then(|s| s.get("kind"))
        .and_then(Value::as_str);
    assert_eq!(sealed_kind, Some("commitment"));

    let line0 = raw.split_inclusive(|b| *b == b'\n').next().unwrap();
    let line0_str = std::str::from_utf8(line0).unwrap();
    let deprecated = line0_str.replace("\"seed\":", "\"seed_commitment\":");
    let seed_commitment_rejected =
        Record::decode_line(deprecated.as_bytes()) == Err(CodecError::MissingField("seed"));
    assert!(seed_commitment_rejected);

    let Value::Object(fields) = recs[0].as_value() else {
        panic!("record object");
    };
    let mut map: BTreeMap<_, _> = fields.iter().cloned().collect();
    map.insert("reason".into(), Value::string("cafe\u{301}"));
    let non_nfc_rejected = Record::from_fields(map) == Err(CodecError::NonCanonical("non-NFC string"));
    assert!(non_nfc_rejected);

    let dig = format!("blake3:{}", hash(&reencoded).to_hex());
    println!(
        "BD013_JSON:{{\"verdict\":\"PASS\",\"records\":{},\"sealed_commitment\":true,\"seed_commitment_rejected\":{seed_commitment_rejected},\"non_nfc_rejected\":{non_nfc_rejected},\"golden_blake3\":\"{dig}\"}}",
        recs.len()
    );
}

#[test]
#[ignore = "probe invoked by tests/e2e/bd-013-formats-codec.sh"]
fn bd013_probe_mutations() {
    let dth = fs::read(golden_dir().join("fmt-qty-1/v1/dth.bin")).unwrap();

    let mut flipped = dth.clone();
    flipped[frame::HEADER_LEN] ^= 1;
    let crc_bitflip = matches!(qty::decode(&flipped), Err(CodecError::Checksum { .. }));

    let truncated = (0..dth.len()).all(|n| qty::decode(&dth[..n]).is_err())
        && matches!(
            qty::decode(&dth[..dth.len() - 1]),
            Err(CodecError::Truncated { .. })
        );

    let mut bad_m = dth.clone();
    bad_m[3] = b'Z';
    let bad_magic = qty::decode(&bad_m) == Err(CodecError::BadMagic);

    let mut bad_v0 = dth.clone();
    bad_v0[6..8].copy_from_slice(&0u16.to_le_bytes());
    let mut bad_v2 = dth.clone();
    bad_v2[6..8].copy_from_slice(&2u16.to_le_bytes());
    let unsupported_version = matches!(
        qty::decode(&bad_v0),
        Err(CodecError::UnsupportedVersion { observed: 0, current: 1 })
    ) && matches!(
        qty::decode(&bad_v2),
        Err(CodecError::UnsupportedVersion { observed: 2, current: 1 })
    );

    let mut huge = dth.clone();
    huge[8..12].copy_from_slice(&u32::MAX.to_le_bytes());
    let oversized_length = matches!(qty::decode(&huge), Err(CodecError::LengthLimit { .. }));

    let mut extra = dth.clone();
    extra.push(0);
    let trailing_and_duplicate = qty::decode(&extra) == Err(CodecError::TrailingBytes)
        && canonical_set(vec!["a", "a"], |s| s.as_bytes().to_vec()) == Err(CodecError::DuplicateKey);

    let canonical_float = encode_f64(f64::NAN) == Err(CodecError::NonCanonical("float"))
        && encode_f64(-0.0) == Err(CodecError::NonCanonical("float"))
        && decode_f64((-0.0_f64).to_le_bytes()) == Err(CodecError::NonCanonical("float"));

    assert!(
        crc_bitflip
            && truncated
            && bad_magic
            && unsupported_version
            && oversized_length
            && trailing_and_duplicate
            && canonical_float
    );
    println!(
        "BD013_JSON:{{\"verdict\":\"PASS\",\"crc_bitflip\":{crc_bitflip},\"truncated\":{truncated},\"bad_magic\":{bad_magic},\"unsupported_version\":{unsupported_version},\"oversized_length\":{oversized_length},\"trailing_and_duplicate\":{trailing_and_duplicate},\"canonical_float\":{canonical_float}}}"
    );
}

#[test]
#[ignore = "probe invoked by tests/e2e/bd-013-formats-codec.sh"]
fn bd013_probe_fuzz_smoke() {
    let dth = fs::read(golden_dir().join("fmt-qty-1/v1/dth.bin")).unwrap();
    let v1 = fs::read(golden_dir().join("kit-dispatch/v1.bin")).unwrap();
    let v2 = fs::read(golden_dir().join("kit-dispatch/v2.bin")).unwrap();
    let v3 = fs::read(golden_dir().join("kit-dispatch/v3.bin")).unwrap();
    let proto = fs::read(golden_dir().join("fmt-testlog-1/v1/protocol.ndjson")).unwrap();
    let line0 = proto
        .split_inclusive(|b| *b == b'\n')
        .next()
        .unwrap()
        .to_vec();

    // First exercise every unmutated golden directly through the shared fuzz_one_input driver.
    for seed_buf in [&dth, &v1, &v2, &v3, &proto, &line0] {
        fpln_codec_driver::fuzz_one_input(seed_buf);
    }

    let mut state = 0xBD00_0013_F022_0001_u64;
    let next = |s: &mut u64| {
        *s ^= *s << 13;
        *s ^= *s >> 7;
        *s ^= *s << 17;
        *s
    };

    const CASES: usize = 5_000;
    for case in 0..CASES {
        let mut buf = match case % 4 {
            0 => {
                let mut b = dth.clone();
                let idx = (next(&mut state) as usize) % b.len();
                b[idx] ^= next(&mut state) as u8;
                b
            }
            1 => {
                let mut b = line0.clone();
                let idx = (next(&mut state) as usize) % b.len();
                b[idx] ^= next(&mut state) as u8;
                b
            }
            2 => {
                let mut b = if case % 8 == 2 { v2.clone() } else { v3.clone() };
                let idx = (next(&mut state) as usize) % b.len();
                b[idx] ^= next(&mut state) as u8;
                b
            }
            _ => {
                let len = (next(&mut state) as usize) % 256;
                (0..len).map(|_| next(&mut state) as u8).collect()
            }
        };
        if case % 5 == 0 && !buf.is_empty() {
            buf.truncate(buf.len() / 2);
        }
        fpln_codec_driver::fuzz_one_input(&buf);
    }

    println!("BD013_JSON:{{\"verdict\":\"PASS\",\"cases\":{CASES},\"crashes\":0}}");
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
    let retained_log = std::env::var_os("FPLINE_TESTLOG_OUT").filter(|path| !path.is_empty());
    let log_path = retained_log.as_ref().map_or_else(|| {
        std::env::temp_dir().join(format!("fpline-e2e-bd-013-{}.ndjson", std::process::id()))
    }, PathBuf::from);
    // The shell inherits FPLINE_LANE_RECEIPT_OUT when CI asks to retain the receipt.
    let output = Command::new("bash")
        .arg(&script)
        .arg("--log-out")
        .arg(&log_path)
        .current_dir(&root)
        .env("FPLINE_FORMATS_TEST_BIN", &current_exe)
        .output()
        .expect("failed to execute tests/e2e/bd-013-formats-codec.sh");

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    if !output.status.success() {
        let failing_steps = common::format_non_pass_steps(&log_path);
        if retained_log.is_none() {
            let _ = fs::remove_file(&log_path);
        }
        panic!(
            "BD-013 e2e script failed ({}):\nnon-PASS steps:\n{failing_steps}\nstdout: {stdout}\nstderr: {stderr}",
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

    // Cross-check the live emitted FMT-TESTLOG-1 log through upstream `fpline_formats::testlog::decode`.
    let log_bytes = fs::read(&log_path).expect("read emitted BD-013 NDJSON log");
    let decoded_records = testlog::decode(&log_bytes)
        .expect("live BD-013 e2e NDJSON log must decode cleanly through upstream fpline_formats::testlog");
    assert_eq!(decoded_records.len(), total_lines);
    let reencoded = testlog::encode(&decoded_records)
        .expect("re-encoding decoded BD-013 e2e log must succeed");
    assert_eq!(
        reencoded, log_bytes,
        "upstream fpline_formats::testlog must round-trip live testlog_v1.py output byte-for-byte"
    );

    let log_text = String::from_utf8(log_bytes).expect("UTF-8 log");
    for (idx, line) in log_text.lines().enumerate() {
        assert!(
            !line.contains("\"seed_commitment\""),
            "seq {idx} must not emit deprecated seed_commitment"
        );
        assert!(
            !line.contains("FPLINE-REF-"),
            "seq {idx} must not emit product refusal codes for S0 fpline-formats"
        );
    }

    if retained_log.is_none() {
        let _ = fs::remove_file(&log_path);
    }
}

#[test]
fn e2e_bd_013_refuses_mislabeled_cargo_mode() {
    let root = repo_root();
    let executable = std::env::current_exe().and_then(fs::canonicalize).expect("resolve actual Cargo test executable");
    let observed = cargo_mode(&executable).expect("Cargo debug or release profile directory");
    let mislabeled = if observed == "debug" { "release" } else { "debug" };
    let log_path = std::env::temp_dir().join(format!("fpline-bd013-mislabeled-{}.ndjson", std::process::id()));
    let output = Command::new("bash")
        .arg(root.join("tests/e2e/bd-013-formats-codec.sh"))
        .arg(&log_path)
        .current_dir(root)
        .env("FPLINE_FORMATS_TEST_BIN", &executable)
        .env("FPLINE_FORMATS_MODE", mislabeled)
        .env_remove("FPLINE_FORMATS_TARGET")
        .env_remove("FPLINE_TESTLOG_OUT")
        .env_remove("FPLINE_LANE_RECEIPT_OUT")
        .output()
        .expect("run BD-013 with mislabeled Cargo mode");
    let stderr = String::from_utf8_lossy(&output.stderr);
    let reason = format!("observed Cargo mode {observed} disagrees with declared {mislabeled}");
    assert_eq!(output.status.code(), Some(1), "{stderr}");
    assert!(stderr.contains(&reason), "{stderr}");
    let rows = testlog::decode(&fs::read(&log_path).expect("read failed BD-013 log")).expect("decode failed log");
    let lane = rows.iter().find(|row| row.get("step") == Some(&Value::string("lane.emit_and_validate_receipt")))
        .expect("log contains refused lane step");
    assert_eq!(lane.get("verdict"), Some(&Value::string("FAIL")));
    assert_eq!(lane.get("reason"), Some(&Value::string(reason)));
    assert_eq!(rows.last().unwrap().get("step"), Some(&Value::string("run.end")));
    let _ = fs::remove_file(&log_path);
}
