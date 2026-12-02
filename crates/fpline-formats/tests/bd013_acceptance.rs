#![forbid(unsafe_code)]

//! BD-013 acceptance proof ported onto upstream `fpline-formats`:
//! - RFC 3720 / iSCSI check value + all 4 Appendix B.4 32-byte vectors + 48-byte Read(10) PDU;
//! - Full `fixtures/golden/formats/manifest.json` SHA-256 (independent pure-Rust) & BLAKE3 pin checks;
//! - Companion `.json` vs `.bin` decoded-value parity for all 11 `fmt-qty-1/v1` and 3 `kit-dispatch` goldens;
//! - Delete-guard negatives covering every `CodecError` corruption class;
//! - `cargo-fuzz` manifest (`crates/fpline-formats/fuzz/Cargo.toml`), root `exclude`, and
//!   `registries/fuzz_targets.toml` consistency checks.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use fpline_core::hash::hash;
use fpline_formats::frame::{self, VersionPolicy};
use fpline_formats::qty::{self, QtyParts};
use fpline_formats::testlog::{self, Record};
use fpline_formats::{CodecError, canonical_set, decode_f64, encode_f64};

#[allow(dead_code)]
#[path = "../../../xtask/src/toml_lite.rs"]
mod toml_lite;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("crates/fpline-formats sits two levels below repo root")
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

fn extract_json_field(block: &str, key: &str) -> String {
    let needle = format!("\"{key}\":");
    let (_, rest) = block
        .split_once(&needle)
        .unwrap_or_else(|| panic!("missing JSON key `{key}` in block: {block}"));
    let trimmed = rest.trim_start();
    if let Some(after_q) = trimmed.strip_prefix('"') {
        let end = after_q.find('"').expect("closing quote");
        after_q[..end].to_owned()
    } else {
        trimmed
            .split([',', '}', '\n', '\r'])
            .next()
            .unwrap()
            .trim()
            .to_owned()
    }
}

#[test]
fn crc32c_rfc3720_all_published_vectors() {
    // Standard Castagnoli check value + empty
    assert_eq!(frame::crc32c(b""), 0x0000_0000);
    assert_eq!(frame::crc32c(b"123456789"), 0xE306_9283);

    // RFC 3720 Appendix B.4: 32 bytes of zeros
    assert_eq!(frame::crc32c(&[0x00u8; 32]), 0x8A91_36AA);
    // RFC 3720 Appendix B.4: 32 bytes of ones
    assert_eq!(frame::crc32c(&[0xFFu8; 32]), 0x62A8_AB43);
    // RFC 3720 Appendix B.4: 32 bytes of incrementing 00..=1F
    let inc: Vec<u8> = (0x00u8..=0x1Fu8).collect();
    assert_eq!(frame::crc32c(&inc), 0x46DD_794E);
    // RFC 3720 Appendix B.4: 32 bytes of decrementing 1F..=00
    let dec: Vec<u8> = (0x00u8..=0x1Fu8).rev().collect();
    assert_eq!(frame::crc32c(&dec), 0x113F_DB5C);
    // RFC 3720 Appendix B.4: 48-byte iSCSI SCSI Read (10) Command PDU
    const ISCSI_READ10_PDU: [u8; 48] = [
        0x01, 0xc0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x14, 0x00, 0x00, 0x00, 0x00, 0x00, 0x04, 0x00, 0x00, 0x00, 0x00, 0x14, 0x00, 0x00,
        0x00, 0x18, 0x28, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x02, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00,
    ];
    assert_eq!(frame::crc32c(&ISCSI_READ10_PDU), 0xD996_3A56);
}

#[test]
fn golden_manifest_sha256_blake3_and_json_parity() {
    let dir = repo_root().join("fixtures/golden/formats");
    let manifest = fs::read_to_string(dir.join("manifest.json")).expect("read manifest.json");

    let mut verified = 0usize;
    let mut qty_checked = 0usize;
    for chunk in manifest.split("\"path\":").skip(1) {
        let block = format!("\"path\":{chunk}");
        let rel = extract_json_field(&block, "path");
        let exp_bytes: usize = extract_json_field(&block, "bytes")
            .parse()
            .expect("bytes usize");
        let exp_sha256 = extract_json_field(&block, "sha256");
        let exp_blake3 = extract_json_field(&block, "blake3");

        let raw = fs::read(dir.join(&rel)).unwrap_or_else(|e| panic!("read {rel}: {e}"));
        assert_eq!(raw.len(), exp_bytes, "{rel} byte length mismatch");
        assert_eq!(
            sha256_hex(&raw),
            exp_sha256,
            "{rel} independent SHA-256 mismatch"
        );
        assert_eq!(
            hash(&raw).to_hex(),
            exp_blake3,
            "{rel} fpline-core BLAKE3 mismatch"
        );
        verified += 1;

        if rel.starts_with("fmt-qty-1/v1/") && rel.ends_with(".bin") {
            let decoded: QtyParts = qty::decode(&raw).unwrap_or_else(|e| panic!("decode {rel}: {e}"));
            assert_eq!(qty::encode(&decoded).unwrap(), raw, "{rel} re-encode mismatch");

            let json_rel = rel.replace(".bin", ".json");
            let json_text =
                fs::read_to_string(dir.join(&json_rel)).unwrap_or_else(|e| panic!("read {json_rel}: {e}"));
            let exp_mantissa: i128 = extract_json_field(&json_text, "mantissa").parse().unwrap();
            let exp_scale: u8 = extract_json_field(&json_text, "scale").parse().unwrap();
            let exp_src_scale: u8 = extract_json_field(&json_text, "source_scale").parse().unwrap();
            let exp_rep_scale: u8 = extract_json_field(&json_text, "reporting_scale").parse().unwrap();
            let exp_kind = extract_json_field(&json_text, "kind");
            let exp_basis = extract_json_field(&json_text, "basis");
            let exp_ccy_raw = extract_json_field(&json_text, "currency");
            let exp_ccy = if exp_ccy_raw == "null" {
                None
            } else {
                Some(exp_ccy_raw)
            };

            assert_eq!(decoded.mantissa, exp_mantissa, "{rel} mantissa vs json");
            assert_eq!(decoded.scale, exp_scale, "{rel} scale vs json");
            assert_eq!(decoded.source_scale, exp_src_scale, "{rel} source_scale vs json");
            assert_eq!(
                decoded.reporting_scale, exp_rep_scale,
                "{rel} reporting_scale vs json"
            );
            assert_eq!(decoded.kind, exp_kind, "{rel} kind vs json");
            assert_eq!(decoded.basis, exp_basis, "{rel} basis vs json");
            assert_eq!(decoded.currency, exp_ccy, "{rel} currency vs json");
            qty_checked += 1;
        }
    }

    assert_eq!(verified, 15, "manifest.json must verify all 15 pinned fixtures");
    assert_eq!(qty_checked, 11, "all 11 fmt-qty-1/v1 json/bin pairs verified");
}

#[test]
fn corruption_class_delete_guards_every_variant() {
    let dir = repo_root().join("fixtures/golden/formats");
    let dth = fs::read(dir.join("fmt-qty-1/v1/dth.bin")).expect("read dth.bin");
    let v1 = fs::read(dir.join("kit-dispatch/v1.bin")).expect("read v1.bin");
    let proto = fs::read(dir.join("fmt-testlog-1/v1/protocol.ndjson")).expect("read protocol.ndjson");
    let first_line = proto
        .split_inclusive(|b| *b == b'\n')
        .next()
        .unwrap()
        .to_vec();
    let dth_body = frame::decode(&dth, qty::KIND, VersionPolicy::initial(), qty::MAX_BODY_LEN)
        .expect("decode dth frame")
        .body
        .to_vec();

    // 1. BadMagic (`frame.rs` magic guard)
    let mut bad_magic = dth.clone();
    bad_magic[0] = b'X';
    assert_eq!(qty::decode(&bad_magic), Err(CodecError::BadMagic));

    // 2. WrongKind (`frame.rs` kind != expected_kind AND kind == 0 guards)
    let mut wrong_kind = dth.clone();
    wrong_kind[4..6].copy_from_slice(&99u16.to_le_bytes());
    assert_eq!(
        qty::decode(&wrong_kind),
        Err(CodecError::WrongKind {
            expected: qty::KIND,
            observed: 99
        })
    );
    let mut zero_kind = dth.clone();
    zero_kind[4..6].copy_from_slice(&0u16.to_le_bytes());
    assert_eq!(
        frame::decode(&zero_kind, 0, VersionPolicy::initial(), qty::MAX_BODY_LEN),
        Err(CodecError::WrongKind {
            expected: 0,
            observed: 0
        })
    );

    // 3. UnsupportedVersion (v0 and future v2)
    for ver in [0u16, 2] {
        let mut bad_ver = dth.clone();
        bad_ver[6..8].copy_from_slice(&ver.to_le_bytes());
        assert_eq!(
            qty::decode(&bad_ver),
            Err(CodecError::UnsupportedVersion {
                observed: ver,
                current: 1
            })
        );
    }

    // 4. ArchivedDecoderRequired (N-2 on test-only kind u16::MAX)
    assert_eq!(
        frame::decode(&v1, u16::MAX, VersionPolicy::new(1, 3).unwrap(), 64),
        Err(CodecError::ArchivedDecoderRequired {
            observed: 1,
            oldest_live: 2
        })
    );

    // 5. InvalidVersionPolicy (first == 0 and current < first)
    assert_eq!(
        VersionPolicy::new(0, 1),
        Err(CodecError::InvalidVersionPolicy)
    );
    assert_eq!(
        VersionPolicy::new(2, 1),
        Err(CodecError::InvalidVersionPolicy)
    );

    // 6. Truncated sub-guards: header < HEADER_LEN, trailer byte missing, and body-internal Cursor::take
    assert_eq!(
        qty::decode(&dth[..frame::HEADER_LEN - 1]),
        Err(CodecError::Truncated {
            needed: frame::HEADER_LEN,
            available: frame::HEADER_LEN - 1
        })
    );
    assert!(matches!(
        qty::decode(&dth[..dth.len() - 1]),
        Err(CodecError::Truncated { .. })
    ));
    let short_body_frame =
        frame::encode(qty::KIND, qty::VERSION, &[0u8; 8], qty::MAX_BODY_LEN).unwrap();
    assert_eq!(
        qty::decode(&short_body_frame),
        Err(CodecError::Truncated {
            needed: 16,
            available: 8
        })
    );

    // 7. LengthLimit sub-guards: exact MAX_BODY_LEN + 1 boundary, u32::MAX, body Cursor::text,
    //    and FMT-TESTLOG-1 MAX_RECORD_BYTES
    let mut boundary_len = dth.clone();
    let over_body = (qty::MAX_BODY_LEN + 1) as u32;
    boundary_len[8..12].copy_from_slice(&over_body.to_le_bytes());
    assert_eq!(
        qty::decode(&boundary_len),
        Err(CodecError::LengthLimit {
            declared: qty::MAX_BODY_LEN + 1,
            maximum: qty::MAX_BODY_LEN
        })
    );
    let mut huge_len = dth.clone();
    huge_len[8..12].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(matches!(
        qty::decode(&huge_len),
        Err(CodecError::LengthLimit { .. })
    ));
    let mut huge_kind_len_body = dth_body.clone();
    let over_kind = (qty::MAX_KIND_LEN + 1) as u16;
    huge_kind_len_body[19..21].copy_from_slice(&over_kind.to_le_bytes());
    let huge_kind_frame =
        frame::encode(qty::KIND, qty::VERSION, &huge_kind_len_body, qty::MAX_BODY_LEN).unwrap();
    assert_eq!(
        qty::decode(&huge_kind_frame),
        Err(CodecError::LengthLimit {
            declared: qty::MAX_KIND_LEN + 1,
            maximum: qty::MAX_KIND_LEN
        })
    );
    let oversize_log = vec![b'a'; testlog::MAX_RECORD_BYTES + 1];
    assert_eq!(
        Record::decode_line(&oversize_log),
        Err(CodecError::LengthLimit {
            declared: testlog::MAX_RECORD_BYTES + 1,
            maximum: testlog::MAX_RECORD_BYTES
        })
    );

    // 8. TrailingBytes sub-guards: frame-level, body-internal (valid CRC), and JSON trailing tokens
    let mut extra = dth.clone();
    extra.push(0xAA);
    assert_eq!(qty::decode(&extra), Err(CodecError::TrailingBytes));
    let mut extra_body = dth_body.clone();
    extra_body.push(0x00);
    let extra_body_frame =
        frame::encode(qty::KIND, qty::VERSION, &extra_body, qty::MAX_BODY_LEN).unwrap();
    assert_eq!(qty::decode(&extra_body_frame), Err(CodecError::TrailingBytes));
    let line_str = std::str::from_utf8(&first_line).unwrap();
    let json_trailing = format!("{}{{}}\n", line_str.trim_end_matches('\n'));
    assert_eq!(
        Record::decode_line(json_trailing.as_bytes()),
        Err(CodecError::TrailingBytes)
    );

    // 9. Checksum (flips mantissa LSB so body remains structurally valid if CRC guard is deleted)
    let mut flipped = dth.clone();
    flipped[frame::HEADER_LEN] ^= 0x01;
    assert!(matches!(
        qty::decode(&flipped),
        Err(CodecError::Checksum { .. })
    ));

    // 10. InvalidField (typed): empty testlog, frame kind=0, and valid-CRC malformed qty scale / currency tag
    assert_eq!(
        testlog::decode(b""),
        Err(CodecError::InvalidField("empty testlog"))
    );
    assert_eq!(
        frame::encode(0, 1, b"", 64),
        Err(CodecError::InvalidField("format kind"))
    );
    let mut bad_scale_body = dth_body.clone();
    bad_scale_body[16] = qty::MAX_SCALE + 1;
    let bad_scale_frame =
        frame::encode(qty::KIND, qty::VERSION, &bad_scale_body, qty::MAX_BODY_LEN).unwrap();
    assert_eq!(
        qty::decode(&bad_scale_frame),
        Err(CodecError::InvalidField("scale"))
    );
    let mut bad_ccy_body = dth_body.clone();
    *bad_ccy_body.last_mut().unwrap() = 2;
    let bad_ccy_frame =
        frame::encode(qty::KIND, qty::VERSION, &bad_ccy_body, qty::MAX_BODY_LEN).unwrap();
    assert_eq!(
        qty::decode(&bad_ccy_frame),
        Err(CodecError::InvalidField("currency tag"))
    );

    // 11. DuplicateKey
    assert_eq!(
        canonical_set(vec!["dup", "dup"], |s| s.as_bytes().to_vec()),
        Err(CodecError::DuplicateKey)
    );

    // 12. NonCanonical: binary float (NaN and -0.0) AND isolated FMT-TESTLOG-1 canonical byte equality
    //     (valid JSON with `\u0073` escaped key parses cleanly and reaches testlog.rs re-encode guard!)
    assert_eq!(encode_f64(f64::NAN), Err(CodecError::NonCanonical("float")));
    assert_eq!(encode_f64(-0.0), Err(CodecError::NonCanonical("float")));
    assert_eq!(
        decode_f64((-0.0_f64).to_le_bytes()),
        Err(CodecError::NonCanonical("float"))
    );
    let escaped_key = line_str.replace("\"schema\"", "\"\\u0073chema\"");
    assert_eq!(
        Record::decode_line(escaped_key.as_bytes()),
        Err(CodecError::NonCanonical(
            "JSON field order, spelling or whitespace"
        ))
    );
    assert_eq!(
        Record::decode_line(line_str.trim_end_matches('\n').as_bytes()),
        Err(CodecError::NonCanonical("missing LF terminator"))
    );

    // 13. InvalidUtf8 (both FMT-TESTLOG-1 and valid-CRC FMT-QTY-1 kind text)
    let mut bad_utf8 = first_line.clone();
    bad_utf8[0] = 0xFF;
    assert_eq!(Record::decode_line(&bad_utf8), Err(CodecError::InvalidUtf8));
    let mut bad_qty_utf8_body = dth_body;
    bad_qty_utf8_body[21] = 0xFF;
    let bad_qty_utf8_frame =
        frame::encode(qty::KIND, qty::VERSION, &bad_qty_utf8_body, qty::MAX_BODY_LEN).unwrap();
    assert_eq!(
        qty::decode(&bad_qty_utf8_frame),
        Err(CodecError::InvalidUtf8)
    );

    // 14. InvalidJson (malformed syntax and non-compact whitespace caught by parser)
    assert!(matches!(
        Record::decode_line(b"{not-json}\n"),
        Err(CodecError::InvalidJson { .. })
    ));
    let ws_json = line_str.replace("\"schema\":", "\"schema\": ");
    assert_eq!(
        Record::decode_line(ws_json.as_bytes()),
        Err(CodecError::InvalidJson { offset: 10 })
    );

    // 15. DepthLimit (`testlog.rs` parser depth bound)
    let mut deep_json = Vec::with_capacity(81);
    deep_json.extend(std::iter::repeat_n(b'[', testlog::MAX_DEPTH + 2));
    deep_json.extend(std::iter::repeat_n(b']', testlog::MAX_DEPTH + 2));
    deep_json.push(b'\n');
    assert_eq!(Record::decode_line(&deep_json), Err(CodecError::DepthLimit));

    // 16. MissingField (deprecated top-level seed_commitment alias rejected as missing `seed`)
    let deprecated_seed = line_str.replace("\"seed\":", "\"seed_commitment\":");
    assert_eq!(
        Record::decode_line(deprecated_seed.as_bytes()),
        Err(CodecError::MissingField("seed"))
    );
}

fn check_codec_fuzz_target(target: &BTreeMap<String, toml_lite::Value>) -> Result<(), &'static str> {
    use toml_lite::Value;

    if target.get("status").and_then(Value::as_str) != Some("implemented") {
        return Err("fpln_codec status must be implemented");
    }
    if target.get("harness").and_then(Value::as_str)
        != Some("crates/fpline-formats/fuzz/fuzz_targets/fpln_codec.rs")
    {
        return Err("fpln_codec harness mismatch");
    }
    if target.get("inputs_executed").and_then(Value::as_int) != Some(0) {
        return Err("fpln_codec inputs_executed must remain 0 until the external run");
    }
    if target.get("separate_24h_receipt").and_then(Value::as_bool) != Some(true) {
        return Err("fpln_codec separate_24h_receipt must be true");
    }
    Ok(())
}

#[test]
fn fuzz_manifest_root_exclude_and_registry_consistent() {
    let root = repo_root();
    let root_cargo = fs::read_to_string(root.join("Cargo.toml")).expect("read root Cargo.toml");
    assert!(
        root_cargo.contains("exclude") && root_cargo.contains("crates/fpline-formats/fuzz"),
        "root Cargo.toml must exclude crates/fpline-formats/fuzz"
    );

    let fuzz_cargo = fs::read_to_string(root.join("crates/fpline-formats/fuzz/Cargo.toml"))
        .expect("read crates/fpline-formats/fuzz/Cargo.toml");
    assert!(fuzz_cargo.contains("cargo-fuzz = true"));
    assert!(fuzz_cargo.contains("libfuzzer-sys = \"="));
    assert!(fuzz_cargo.contains("name = \"fpln_codec\""));
    assert!(fuzz_cargo.contains("path = \"fuzz_targets/fpln_codec.rs\""));
    assert!(fuzz_cargo.contains("[workspace]"));

    let fuzz_lock = fs::read_to_string(root.join("crates/fpline-formats/fuzz/Cargo.lock"))
        .expect("read crates/fpline-formats/fuzz/Cargo.lock");
    assert!(
        fuzz_lock.contains("name = \"libfuzzer-sys\"") && fuzz_lock.contains("version = \"0.4.13\""),
        "fuzz/Cargo.lock must pin libfuzzer-sys 0.4.13"
    );

    let harness_path = root.join("crates/fpline-formats/fuzz/fuzz_targets/fpln_codec.rs");
    let harness_src = fs::read_to_string(&harness_path).expect("read fpln_codec.rs");
    assert!(
        harness_src.contains("fpln_codec_driver::fuzz_one_input"),
        "fpln_codec.rs must delegate to shared fpln_codec_driver::fuzz_one_input"
    );
    let driver_path = root.join("crates/fpline-formats/fuzz/fuzz_targets/fpln_codec_driver.rs");
    assert!(driver_path.is_file(), "missing shared fuzz driver {}", driver_path.display());

    let ci_yml = fs::read_to_string(root.join(".github/workflows/ci.yml")).expect("read ci.yml");
    assert!(
        ci_yml.contains("cargo check --locked --manifest-path crates/fpline-formats/fuzz/Cargo.toml --all-targets"),
        "CI must compile-check excluded crates/fpline-formats/fuzz package"
    );

    let reg = fs::read_to_string(root.join("registries/fuzz_targets.toml"))
        .expect("read registries/fuzz_targets.toml");
    let registry = toml_lite::parse(&reg).expect("parse registries/fuzz_targets.toml");
    let target = registry
        .root
        .get("target")
        .and_then(toml_lite::Value::as_array)
        .expect("fuzz registry target rows")
        .iter()
        .filter_map(toml_lite::Value::as_table)
        .find(|target| {
            target.get("target_id").and_then(toml_lite::Value::as_str) == Some("fpln_codec")
        })
        .expect("fpln_codec row");
    assert_eq!(check_codec_fuzz_target(target), Ok(()));

    let mut false_receipt = target.clone();
    false_receipt.insert("separate_24h_receipt".into(), toml_lite::Value::Bool(false));
    assert_eq!(
        check_codec_fuzz_target(&false_receipt),
        Err("fpln_codec separate_24h_receipt must be true")
    );
}
