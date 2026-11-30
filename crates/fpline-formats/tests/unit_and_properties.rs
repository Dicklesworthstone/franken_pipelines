#![forbid(unsafe_code)]

//! BD-013 unit, property/metamorphic, golden, protocol, and negative tests for `fpline-formats`.
//!
//! Covers all 10 named unit tests (`qty_roundtrip_dth`, `qty_i128_extremes`,
//! `qty_source_scale_distinct`, `qty_negative_small`, `money_usd_cad`,
//! `crc32c_known_answer`, `crc_bitflip`, `bad_header`, `truncated`, `decode_overflow`),
//! all 5 property/metamorphic invariants, independently generated goldens for
//! `FMT-QTY-1`, `kit-dispatch` (v1/v2/v3), and `FMT-TESTLOG-1` (`fpline.testlog/1`),
//! explicit corruption-class negatives (non-canonical order, NaN/-0.0, trailing bytes,
//! currency rules), and INV-SUB-23 schema classification checks.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use fpline_core::class::{OutputClass, validate_output_schema};
use fpline_core::hash::hash;
use fpline_core::ids::BasisId;
use fpline_formats::{
    CRC32C_CHECK_VALUE, CanonReader, CanonWriter, Crc32cHasher, CurrencyCode,
    DEFAULT_MAX_BODY_BYTES, DURABLE_FORMATS, DurableFormat, FMT_QTY_1_VERSION,
    FMT_TESTLOG_1_SCHEMA, FormatError, HEADER_LEN, KitDispatchRecord, MAX_COLLECTION_ITEMS,
    MAX_QTY_BODY_BYTES, QuantityKind, SeedTag, TEST_DISPATCH_KIND_TAG, WireQty,
    all_formats_output_schemas, crc32c, decode_frame, decode_kit_dispatch_live,
    decode_kit_dispatch_v1_archived, decode_qty, decode_testlog_line, decode_testlog_stream,
    encode_frame, encode_kit_dispatch_v1, encode_kit_dispatch_v2, encode_kit_dispatch_v3,
    encode_qty, encode_testlog_line, encode_testlog_stream, run_fuzz_smoke,
};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("crates/fpline-formats sits two levels below repository root")
        .to_path_buf()
}

/// Minimal std-only SHA-256 for verifying golden manifest SHA-256 pins.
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
    for chunk in msg.as_chunks::<64>().0 {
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
        use core::fmt::Write;
        let _ = write!(&mut out, "{word:08x}");
    }
    out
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

fn parse_manifest_tables(text: &str) -> (BTreeMap<String, String>, Vec<BTreeMap<String, String>>) {
    let mut top = BTreeMap::new();
    let mut rows: Vec<BTreeMap<String, String>> = Vec::new();
    let mut in_row = false;
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line == "[[fixture]]" {
            in_row = true;
            rows.push(BTreeMap::new());
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            let key = k.trim().to_owned();
            let val = v.trim().trim_matches('"').to_owned();
            if in_row {
                if let Some(cur) = rows.last_mut() {
                    cur.insert(key, val);
                }
            } else {
                top.insert(key, val);
            }
        }
    }
    (top, rows)
}

fn golden_dir(sub: &str) -> PathBuf {
    repo_root().join("fixtures/golden/formats").join(sub)
}

// ============================================================================
// Named Unit Tests 1..10 (BD-013)
// ============================================================================

#[test]
fn qty_roundtrip_dth() {
    let q = WireQty::from_parts(
        1_234_567,
        3,
        QuantityKind::Energy,
        BasisId::new("BTU-IT").unwrap(),
        3,
        3,
        None,
    )
    .expect("valid Dth WireQty");

    let encoded = encode_qty(&q).expect("encode Dth WireQty");
    let golden_bin = fs::read(golden_dir("fmt-qty-1/v1").join("dth_1234_567.bin"))
        .expect("read dth_1234_567.bin golden");
    let golden_json = fs::read_to_string(golden_dir("fmt-qty-1/v1").join("dth_1234_567.json"))
        .expect("read dth_1234_567.json golden");

    assert_eq!(encoded, golden_bin, "Dth encoding must match independent golden bytes");
    let decoded = decode_qty(&golden_bin).expect("decode Dth golden");
    assert_eq!(decoded, q);
    assert_eq!(decoded.to_canonical_json(), golden_json.trim_end());
}

#[test]
fn qty_i128_extremes() {
    let basis = BasisId::new("BTU-IT").unwrap();
    for (mantissa, golden_opt) in [
        (i128::MIN, Some("i128_min.bin")),
        (-1i128, None),
        (0i128, None),
        (i128::MAX, Some("i128_max.bin")),
    ] {
        let q = WireQty::from_parts(mantissa, 0, QuantityKind::Energy, basis.clone(), 0, 0, None)
            .expect("valid extreme mantissa");
        let bytes = encode_qty(&q).expect("encode extreme mantissa");
        if let Some(fname) = golden_opt {
            let golden = fs::read(golden_dir("fmt-qty-1/v1").join(fname)).expect("read golden");
            assert_eq!(bytes, golden, "i128 extreme golden mismatch for {fname}");
        }
        let decoded = decode_qty(&bytes).expect("decode extreme mantissa");
        assert_eq!(decoded, q);
        assert_eq!(decoded.mantissa, mantissa);
    }
}

#[test]
fn qty_source_scale_distinct() {
    let basis = BasisId::new("BTU-IT").unwrap();
    let q_1_50 = WireQty::from_parts(150, 2, QuantityKind::Energy, basis.clone(), 2, 2, None)
        .expect("1.50");
    let q_1_500 = WireQty::from_parts(1_500, 3, QuantityKind::Energy, basis, 3, 3, None)
        .expect("1.500");

    let b_1_50 = encode_qty(&q_1_50).unwrap();
    let b_1_500 = encode_qty(&q_1_500).unwrap();
    assert_ne!(
        b_1_50, b_1_500,
        "1.50 and 1.500 must encode to distinct bytes without scale normalization"
    );

    let g_1_50 = fs::read(golden_dir("fmt-qty-1/v1").join("scale_distinct_1_50.bin")).unwrap();
    let g_1_500 = fs::read(golden_dir("fmt-qty-1/v1").join("scale_distinct_1_500.bin")).unwrap();
    assert_eq!(b_1_50, g_1_50);
    assert_eq!(b_1_500, g_1_500);

    let d_1_50 = decode_qty(&b_1_50).unwrap();
    let d_1_500 = decode_qty(&b_1_500).unwrap();
    assert_eq!(d_1_50.mantissa, 150);
    assert_eq!(d_1_50.scale, 2);
    assert_eq!(d_1_50.source_precision, 2);
    assert_eq!(d_1_500.mantissa, 1_500);
    assert_eq!(d_1_500.scale, 3);
    assert_eq!(d_1_500.source_precision, 3);
}

#[test]
fn qty_negative_small() {
    let q = WireQty::from_parts(
        -1,
        3,
        QuantityKind::Energy,
        BasisId::new("BTU-IT").unwrap(),
        3,
        3,
        None,
    )
    .expect("-0.001 Dth");
    let encoded = encode_qty(&q).unwrap();
    let golden = fs::read(golden_dir("fmt-qty-1/v1").join("negative_small_dth.bin")).unwrap();
    assert_eq!(encoded, golden);
    let decoded = decode_qty(&encoded).unwrap();
    assert_eq!(decoded, q);
    assert_eq!(decoded.mantissa, -1);
    assert_eq!(decoded.scale, 3);
}

#[test]
fn money_usd_cad() {
    let basis = BasisId::new("ISO-4217").unwrap();
    let cad = WireQty::from_parts(
        12_345,
        2,
        QuantityKind::Money,
        basis.clone(),
        2,
        2,
        Some(CurrencyCode::CAD),
    )
    .expect("CAD 123.45");
    let usd = WireQty::from_parts(
        -500,
        2,
        QuantityKind::Money,
        basis,
        2,
        2,
        Some(CurrencyCode::USD),
    )
    .expect("USD -5.00");

    let cad_bytes = encode_qty(&cad).unwrap();
    let usd_bytes = encode_qty(&usd).unwrap();
    assert_eq!(
        cad_bytes,
        fs::read(golden_dir("fmt-qty-1/v1").join("money_cad_123_45.bin")).unwrap()
    );
    assert_eq!(
        usd_bytes,
        fs::read(golden_dir("fmt-qty-1/v1").join("money_usd_neg_5_00.bin")).unwrap()
    );

    let cad_dec = decode_qty(&cad_bytes).unwrap();
    let usd_dec = decode_qty(&usd_bytes).unwrap();
    assert_eq!(cad_dec, cad);
    assert_eq!(cad_dec.currency, Some(CurrencyCode::CAD));
    assert_eq!(usd_dec, usd);
    assert_eq!(usd_dec.currency, Some(CurrencyCode::USD));
}

#[test]
fn crc32c_known_answer() {
    // 1. Standard RFC 3720 / iSCSI check value
    assert_eq!(crc32c(b"123456789"), CRC32C_CHECK_VALUE);
    assert_eq!(crc32c(b"123456789"), 0xE306_9283);

    // 2. Published RFC 3720 Appendix B.4 test vectors
    assert_eq!(crc32c(&[0x00u8; 32]), 0x8A91_36AA);
    assert_eq!(crc32c(&[0xFFu8; 32]), 0x62A8_AB43);
    let asc: Vec<u8> = (0u8..32).collect();
    let desc: Vec<u8> = (0u8..32).rev().collect();
    assert_eq!(crc32c(&asc), 0x46DD_794E);
    assert_eq!(crc32c(&desc), 0x113F_DB5C);

    // 3. Official 48-byte iSCSI Read(10) PDU vector (RFC 3720 App. B.4)
    const ISCSI_READ10: [u8; 48] = [
        0x01, 0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x14, 0x00, 0x00, 0x00, 0x00, 0x00, 0x04, 0x00,
        0x00, 0x00, 0x00, 0x14, 0x00, 0x00, 0x00, 0x18,
        0x28, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x02, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    ];
    assert_eq!(crc32c(&ISCSI_READ10), 0xD996_3A56);

    // 4. Incremental streaming split invariance
    for cut in 0..=ISCSI_READ10.len() {
        let mut h = Crc32cHasher::new();
        h.update(&ISCSI_READ10[..cut]).update(&ISCSI_READ10[cut..]);
        assert_eq!(h.finalize(), 0xD996_3A56);
    }
}

#[test]
fn crc_bitflip() {
    let valid = fs::read(golden_dir("fmt-qty-1/v1").join("dth_1234_567.bin")).unwrap();
    for offset in HEADER_LEN..valid.len() {
        let mut flipped = valid.clone();
        flipped[offset] ^= 0x01;
        let err = decode_qty(&flipped).expect_err("single payload bit flip MUST fail CRC");
        assert!(
            matches!(err, FormatError::CrcMismatch { .. }),
            "expected CrcMismatch at byte {offset}, got {err:?}"
        );
        assert!(!err.to_string().contains("FPLINE-REF-"));
    }
}

#[test]
fn bad_header() {
    let valid = fs::read(golden_dir("fmt-qty-1/v1").join("dth_1234_567.bin")).unwrap();

    // 1. Magic `FPLM` -> typed BadMagic
    let mut bad_magic = valid.clone();
    bad_magic[0..4].copy_from_slice(b"FPLM");
    assert_eq!(
        decode_qty(&bad_magic),
        Err(FormatError::BadMagic { got: *b"FPLM" })
    );

    // 2. FMT-QTY-1 at v1: v0 and v2 refused as UnsupportedVersion (no fictitious predecessor)
    for bad_ver in [0u16, FMT_QTY_1_VERSION + 1] {
        let mut mv = valid.clone();
        mv[6..8].copy_from_slice(&bad_ver.to_le_bytes());
        assert!(
            matches!(
                decode_qty(&mv),
                Err(FormatError::UnsupportedVersion {
                    format: "FMT-QTY-1",
                    version,
                    supported_current: 1,
                    supported_prev: None,
                }) if version == bad_ver
            ),
            "FMT-QTY-1 version {bad_ver} must fail with UnsupportedVersion"
        );
    }

    // 3. Test-only kit-dispatch kind is NEVER registered in DURABLE_FORMATS
    assert!(
        DurableFormat::from_tag(TEST_DISPATCH_KIND_TAG).is_none()
            && !DURABLE_FORMATS.iter().any(|f| f.tag() == TEST_DISPATCH_KIND_TAG),
        "test-only kit-dispatch kind must never appear in DURABLE_FORMATS"
    );

    // 4. kit-dispatch v1 (N-2) -> ArchivedDecoderRequired; v2 (N-1) & v3 (N) -> OK; v0 & v4 (N+1) -> UnsupportedVersion
    let kd_dir = golden_dir("kit-dispatch");
    let v1_bytes = fs::read(kd_dir.join("v1/record.bin")).unwrap();
    let v2_bytes = fs::read(kd_dir.join("v2/record.bin")).unwrap();
    let v3_bytes = fs::read(kd_dir.join("v3/record.bin")).unwrap();

    assert_eq!(
        decode_kit_dispatch_live(&v1_bytes),
        Err(FormatError::ArchivedDecoderRequired {
            format: "kit-dispatch",
            version: 1,
            live_min_version: 2,
        })
    );
    let arch_v1 = decode_kit_dispatch_v1_archived(&v1_bytes).expect("archived v1 decoder");
    assert_eq!(arch_v1.wire_version, 1);
    assert_eq!(arch_v1.record.record_id, 42);
    assert_eq!(arch_v1.record.value, -9_001_000_000_000_000_001);

    let live_v2 = decode_kit_dispatch_live(&v2_bytes).expect("live reader accepts N-1 (v2)");
    assert_eq!(live_v2.wire_version, 2);
    assert_eq!(live_v2.record.note, None);

    let live_v3 = decode_kit_dispatch_live(&v3_bytes).expect("live reader accepts N (v3)");
    assert_eq!(live_v3.wire_version, 3);
    assert_eq!(live_v3.record.note.as_deref(), Some("v3-audited-note"));

    let mut v4_bytes = v3_bytes.clone();
    v4_bytes[6..8].copy_from_slice(&4u16.to_le_bytes());
    assert!(matches!(
        decode_kit_dispatch_live(&v4_bytes),
        Err(FormatError::UnsupportedVersion {
            format: "kit-dispatch",
            version: 4,
            supported_current: 3,
            supported_prev: Some(2),
        })
    ));

    let mut v0_bytes = v3_bytes;
    v0_bytes[6..8].copy_from_slice(&0u16.to_le_bytes());
    assert!(matches!(
        decode_kit_dispatch_live(&v0_bytes),
        Err(FormatError::UnsupportedVersion {
            format: "kit-dispatch",
            version: 0,
            ..
        })
    ));
}

#[test]
fn truncated() {
    let valid = fs::read(golden_dir("fmt-qty-1/v1").join("dth_1234_567.bin")).unwrap();
    // Dropping the last byte MUST yield Truncated.
    let drop_last = &valid[..valid.len() - 1];
    assert_eq!(
        decode_qty(drop_last),
        Err(FormatError::Truncated {
            expected: valid.len(),
            actual: valid.len() - 1,
        })
    );
    // Every shorter prefix with valid magic (or <4 bytes) also yields Truncated.
    for cut in [0usize, 1, 3, 4, 8, 15, HEADER_LEN] {
        assert!(
            matches!(decode_qty(&valid[..cut]), Err(FormatError::Truncated { .. })),
            "prefix len {cut} must fail with Truncated"
        );
    }
}

#[test]
fn decode_overflow() {
    // Craft a 16-byte header claiming body_len = 0xFFFF_FFFF (4 GiB) while supplying 0 body bytes.
    // Must refuse with LengthExceedsBound BEFORE any allocation.
    let mut hdr = Vec::with_capacity(HEADER_LEN);
    hdr.extend_from_slice(b"FPLN");
    hdr.extend_from_slice(&DurableFormat::FmtQty.tag().to_le_bytes());
    hdr.extend_from_slice(&1u16.to_le_bytes());
    hdr.extend_from_slice(&u32::MAX.to_le_bytes());
    hdr.extend_from_slice(&0u32.to_le_bytes());

    assert_eq!(
        decode_qty(&hdr),
        Err(FormatError::LengthExceedsBound {
            declared: u64::from(u32::MAX),
            max: MAX_QTY_BODY_BYTES,
        })
    );
    assert_eq!(
        decode_frame(&hdr, DEFAULT_MAX_BODY_BYTES),
        Err(FormatError::LengthExceedsBound {
            declared: u64::from(u32::MAX),
            max: DEFAULT_MAX_BODY_BYTES,
        })
    );

    // Oversized inner collection count inside CanonReader must also fail before allocation.
    let mut bad_set = Vec::new();
    bad_set.extend_from_slice(&(MAX_COLLECTION_ITEMS as u32 + 1).to_le_bytes());
    let mut r = CanonReader::new(&bad_set);
    assert!(matches!(
        r.read_canonical_set(MAX_COLLECTION_ITEMS),
        Err(FormatError::LengthExceedsBound { .. })
    ));
}

// ============================================================================
// Golden Manifest Parity (FMT-QTY-1 v1, kit-dispatch v1..v3, FMT-TESTLOG-1 v1)
// ============================================================================

#[test]
fn golden_manifests_and_roundtrips() {
    // 1. FMT-QTY-1 v1 (all 11 goldens including 10^-3 Dth, 10^-3 Mcf, 10^-2 bbl, 10^-9 fraction, USD, CAD)
    let qty_dir = golden_dir("fmt-qty-1/v1");
    let (_, qty_rows) = parse_manifest_tables(&fs::read_to_string(qty_dir.join("manifest.toml")).unwrap());
    assert!(qty_rows.len() >= 11, "expected >= 11 FMT-QTY-1 v1 goldens");
    for row in &qty_rows {
        let bin_bytes = fs::read(qty_dir.join(&row["bin_file"])).unwrap();
        let json_bytes = fs::read(qty_dir.join(&row["json_file"])).unwrap();
        assert_eq!(sha256_hex(&bin_bytes), row["bin_sha256"]);
        assert_eq!(hash(&bin_bytes).to_prefixed_hex(), row["bin_blake3"]);
        assert_eq!(sha256_hex(&json_bytes), row["json_sha256"]);
        assert_eq!(hash(&json_bytes).to_prefixed_hex(), row["json_blake3"]);

        let decoded = decode_qty(&bin_bytes)
            .unwrap_or_else(|e| panic!("golden {} decode failed: {e}", row["name"]));
        let reencoded = encode_qty(&decoded).unwrap();
        assert_eq!(reencoded, bin_bytes, "golden {} encode(decode) drifted", row["name"]);
        let exp_json = std::str::from_utf8(&json_bytes).unwrap().trim_end();
        assert_eq!(decoded.to_canonical_json(), exp_json, "golden {} JSON mismatch", row["name"]);
    }

    // 2. kit-dispatch v1, v2, v3 goldens
    let kd_dir = golden_dir("kit-dispatch");
    let (_, kd_rows) = parse_manifest_tables(&fs::read_to_string(kd_dir.join("manifest.toml")).unwrap());
    assert_eq!(kd_rows.len(), 3);
    for row in &kd_rows {
        let bin_bytes = fs::read(kd_dir.join(&row["bin_file"])).unwrap();
        let json_bytes = fs::read(kd_dir.join(&row["json_file"])).unwrap();
        assert_eq!(sha256_hex(&bin_bytes), row["bin_sha256"]);
        assert_eq!(hash(&bin_bytes).to_prefixed_hex(), row["bin_blake3"]);
        assert_eq!(sha256_hex(&json_bytes), row["json_sha256"]);
        assert_eq!(hash(&json_bytes).to_prefixed_hex(), row["json_blake3"]);
        match row["version"].as_str() {
            "1" => {
                assert!(matches!(
                    decode_kit_dispatch_live(&bin_bytes),
                    Err(FormatError::ArchivedDecoderRequired { version: 1, .. })
                ));
                let rec = decode_kit_dispatch_v1_archived(&bin_bytes).unwrap();
                let re = encode_kit_dispatch_v1(rec.record.record_id, rec.record.value).unwrap();
                assert_eq!(re, bin_bytes);
            }
            "2" => {
                let rec = decode_kit_dispatch_live(&bin_bytes).unwrap();
                assert_eq!(rec.wire_version, 2);
                let re_v2 = encode_kit_dispatch_v2(
                    rec.record.record_id,
                    rec.record.value,
                    rec.record.labels.iter().map(String::as_str),
                )
                .unwrap();
                assert_eq!(re_v2, bin_bytes);
            }
            "3" => {
                let rec = decode_kit_dispatch_live(&bin_bytes).unwrap();
                assert_eq!(rec.wire_version, 3);
                assert_eq!(encode_kit_dispatch_v3(&rec.record).unwrap(), bin_bytes);
            }
            other => panic!("unexpected kit-dispatch version {other}"),
        }
    }
}

// ============================================================================
// Property and Metamorphic Invariants (BD-013)
// ============================================================================

#[test]
fn prop_roundtrip_value_and_canonical_bytes() {
    let mut rng = SplitMix64(0xBD00_0013_0001_0001);
    let bases = ["BTU-IT", "BASE-US-1473-60F", "BASE-API-60F", "UNITLESS", "ISO-4217"];
    let kinds = [
        QuantityKind::Energy,
        QuantityKind::Volume,
        QuantityKind::LiquidVolume,
        QuantityKind::TransportWork,
        QuantityKind::Fraction,
        QuantityKind::Money,
        QuantityKind::Rate,
    ];

    for _ in 0..512 {
        let hi = rng.next_u64() as u128;
        let lo = rng.next_u64() as u128;
        let mantissa = ((hi << 64) | lo) as i128;
        let kind = kinds[(rng.next_u64() as usize) % kinds.len()];
        let scale = (rng.next_u64() % 19) as u8;
        let src_prec = (rng.next_u64() % 19) as u8;
        let rep_scale = (rng.next_u64() % 19) as u8;
        let basis = BasisId::new(bases[(rng.next_u64() as usize) % bases.len()]).unwrap();
        let currency = match kind {
            QuantityKind::Money => Some(if (rng.next_u64() & 1) == 0 {
                CurrencyCode::USD
            } else {
                CurrencyCode::CAD
            }),
            QuantityKind::Rate if (rng.next_u64() & 1) == 0 => Some(CurrencyCode::USD),
            _ => None,
        };
        let q = WireQty::from_parts(mantissa, scale, kind, basis, src_prec, rep_scale, currency)
            .unwrap();
        let bytes = encode_qty(&q).unwrap();
        let dec = decode_qty(&bytes).unwrap();
        assert_eq!(dec, q, "decode(encode(v)) != v");
        assert_eq!(encode_qty(&dec).unwrap(), bytes, "encode(decode(b)) != b");
    }
}

#[test]
fn prop_unordered_input_canonical_bytes_identical() {
    let mut rng = SplitMix64(0xBD00_0013_0002_0002);
    let base_keys: Vec<String> = (0..64).map(|i| format!("key-{i:03}-seg")).collect();
    let base_vals: Vec<Vec<u8>> = (0..64).map(|i| vec![(i & 0xFF) as u8; (i % 7) + 1]).collect();

    let mut base_set_w = CanonWriter::new();
    base_set_w
        .write_canonical_set(base_keys.iter().map(String::as_str))
        .unwrap();
    let base_set_bytes = base_set_w.into_bytes();

    let mut base_map_w = CanonWriter::new();
    base_map_w
        .write_canonical_map(
            base_keys
                .iter()
                .zip(base_vals.iter())
                .map(|(k, v)| (k.as_str(), v.as_slice())),
        )
        .unwrap();
    let base_map_bytes = base_map_w.into_bytes();

    for trial in 0..32 {
        let mut perm: Vec<usize> = (0..base_keys.len()).collect();
        for i in (1..perm.len()).rev() {
            let j = (rng.next_u64() as usize) % (i + 1);
            perm.swap(i, j);
        }
        let mut sw = CanonWriter::new();
        sw.write_canonical_set(perm.iter().map(|&idx| base_keys[idx].as_str()))
            .unwrap();
        assert_eq!(sw.into_bytes(), base_set_bytes, "set bytes drifted on trial {trial}");

        let mut mw = CanonWriter::new();
        mw.write_canonical_map(
            perm.iter()
                .map(|&idx| (base_keys[idx].as_str(), base_vals[idx].as_slice())),
        )
        .unwrap();
        assert_eq!(mw.into_bytes(), base_map_bytes, "map bytes drifted on trial {trial}");
    }
}

#[test]
fn prop_kit_dispatch_n_minus_1_migration() {
    let mut rng = SplitMix64(0xBD00_0013_0003_0003);
    for trial in 0..64 {
        let record_id = rng.next_u64();
        let value = (((rng.next_u64() as u128) << 64) | (rng.next_u64() as u128)) as i128;
        let labels = [
            format!("lbl-{}-c", trial % 5),
            format!("lbl-{}-a", trial % 7),
            format!("lbl-{}-b", trial % 3),
        ];
        let v2_bytes = encode_kit_dispatch_v2(
            record_id,
            value,
            labels.iter().map(String::as_str),
        )
        .unwrap();
        let dec_v2 = decode_kit_dispatch_live(&v2_bytes).expect("live reader decodes N-1 (v2)");
        assert_eq!(dec_v2.wire_version, 2);

        let v3_bytes = encode_kit_dispatch_v3(&dec_v2.record).expect("re-encode at N (v3)");
        let dec_v3 = decode_kit_dispatch_live(&v3_bytes).expect("decode migrated N (v3)");
        assert_eq!(dec_v3.wire_version, 3);
        assert_eq!(
            dec_v3.record, dec_v2.record,
            "migration N-1 -> N must preserve typed value exactly"
        );
    }
}

#[test]
fn prop_exactness_no_f64_mantissa_2_60_plus_1_and_0_1() {
    // 2^60 + 1 cannot be represented in f64 (53-bit significand); 0.1 has infinite binary expansion.
    let basis = BasisId::new("BTU-IT").unwrap();
    for offset in -8i128..=8i128 {
        let m = (1i128 << 60) + offset;
        let q = WireQty::from_parts(m, 3, QuantityKind::Energy, basis.clone(), 3, 3, None).unwrap();
        let bytes = encode_qty(&q).unwrap();
        let dec = decode_qty(&bytes).unwrap();
        assert_eq!(dec.mantissa, m, "exact precision lost near 2^60");
        assert_eq!(dec.scale, 3);
    }

    let tenth = WireQty::from_parts(1, 1, QuantityKind::Fraction, BasisId::new("UNITLESS").unwrap(), 1, 9, None).unwrap();
    let dec_tenth = decode_qty(&encode_qty(&tenth).unwrap()).unwrap();
    assert_eq!(dec_tenth.mantissa, 1);
    assert_eq!(dec_tenth.scale, 1);
    assert_eq!(dec_tenth.source_precision, 1);
    assert_eq!(dec_tenth.reporting_scale, 9);
}

#[test]
fn prop_bounded_failure_and_fuzz_smoke_corpus() {
    let mut seeds: Vec<Vec<u8>> = Vec::new();
    for rel in [
        "fmt-qty-1/v1/dth_1234_567.bin",
        "fmt-qty-1/v1/money_cad_123_45.bin",
        "kit-dispatch/v1/record.bin",
        "kit-dispatch/v2/record.bin",
        "kit-dispatch/v3/record.bin",
        "fmt-testlog-1/v1/sample_run.ndjson",
    ] {
        seeds.push(fs::read(golden_dir(rel)).unwrap());
    }
    let refs: Vec<&[u8]> = seeds.iter().map(Vec::as_slice).collect();
    let report = run_fuzz_smoke(0xBD00_0013_F022_0001, &refs, 4_000);
    assert_eq!(report.crashes, 0);
    assert_eq!(report.inputs_executed, refs.len() as u64 + 4_000);
}

// ============================================================================
// FMT-TESTLOG-1 Protocol Golden & Negative Tests (PR2, BDF-005)
// ============================================================================

#[test]
fn testlog_v1_golden_roundtrip_and_sealed_commitment() {
    let dir = golden_dir("fmt-testlog-1/v1");
    let (top, _) = parse_manifest_tables(&fs::read_to_string(dir.join("manifest.toml")).unwrap());
    let raw = fs::read(dir.join(&top["file"])).expect("read sample_run.ndjson");

    assert_eq!(sha256_hex(&raw), top["sha256"]);
    assert_eq!(hash(&raw).to_prefixed_hex(), top["blake3"]);

    let stream = decode_testlog_stream(&raw).expect("decode canonical FMT-TESTLOG-1 golden");
    assert_eq!(stream.records.len(), 3);
    assert_eq!(stream.records[0].schema, FMT_TESTLOG_1_SCHEMA);
    assert_eq!(stream.records[0].step, "run.start");
    assert_eq!(stream.records[1].step, "codec.sealed_commitment_sample");
    assert_eq!(
        stream.records[1].seed,
        SeedTag::Commitment(top["sealed_commitment"].clone())
    );
    assert_eq!(stream.records[2].step, "run.end");
    assert_eq!(stream.log_digest.to_prefixed_hex(), top["log_digest"]);
    assert_eq!(stream.trace_digest.to_prefixed_hex(), top["trace_digest"]);

    let reencoded = encode_testlog_stream(&stream.records).expect("re-encode FMT-TESTLOG-1");
    assert_eq!(reencoded, raw, "FMT-TESTLOG-1 round-trip bytes must match byte for byte");
}

#[test]
fn testlog_v1_negatives_version_truncation_noncanonical_missing_field_and_seed_commitment() {
    let raw = fs::read_to_string(golden_dir("fmt-testlog-1/v1").join("sample_run.ndjson")).unwrap();
    let lines: Vec<&str> = raw.lines().collect();
    let sealed_line = lines[1];

    // 1. Replacing `seed` with top-level `seed_commitment` MUST fail v1 shape check.
    let bad_seed_commit = sealed_line.replace("\"seed\":", "\"seed_commitment\":");
    assert_eq!(
        decode_testlog_line(&bad_seed_commit),
        Err(FormatError::ForbiddenField {
            field: "seed_commitment"
        })
    );

    // 2. Changed version (`fpline.testlog/2` and `fpline.testlog/0`) MUST fail UnsupportedVersion.
    let v2_line = sealed_line.replace("fpline.testlog/1", "fpline.testlog/2");
    assert!(matches!(
        decode_testlog_line(&v2_line),
        Err(FormatError::UnsupportedVersion {
            format: "FMT-TESTLOG-1",
            version: 2,
            ..
        })
    ));
    let v0_line = sealed_line.replace("fpline.testlog/1", "fpline.testlog/0");
    assert!(matches!(
        decode_testlog_line(&v0_line),
        Err(FormatError::UnsupportedVersion {
            format: "FMT-TESTLOG-1",
            version: 0,
            ..
        })
    ));

    // 3. Truncation MUST fail.
    let trunc_line = &sealed_line[..sealed_line.len() - 5];
    assert!(decode_testlog_line(trunc_line).is_err());
    let no_lf = &raw.as_bytes()[..raw.len() - 1];
    assert!(matches!(
        decode_testlog_stream(no_lf),
        Err(FormatError::Truncated { .. })
    ));

    // 4. Non-canonical encoding (extra space after colon) MUST fail.
    let spaced = sealed_line.replacen("\"schema\":\"fpline.testlog/1\"", "\"schema\": \"fpline.testlog/1\"", 1);
    assert!(matches!(
        decode_testlog_line(&spaced),
        Err(FormatError::NonCanonicalEncoding { .. })
    ));

    // 5. Missing required field (`verdict`) MUST fail with MissingField.
    let missing_verdict = sealed_line.replace(",\"verdict\":\"PASS\"", "");
    assert_eq!(
        decode_testlog_line(&missing_verdict),
        Err(FormatError::MissingField { field: "verdict" })
    );

    // 6. Unsorted `inputs` keys MUST fail with NonCanonicalOrder.
    let start_line = lines[0];
    let unsorted_inputs = start_line.replace(
        "\"commit\":",
        "\"zzz_first\":",
    );
    assert!(matches!(
        decode_testlog_line(&unsorted_inputs),
        Err(FormatError::NonCanonicalOrder {
            context: "fmt_testlog_1.inputs"
        })
    ));

    // 7. Re-encoding a single line round-trips identically.
    let rec = decode_testlog_line(sealed_line).unwrap();
    assert_eq!(encode_testlog_line(&rec).unwrap(), sealed_line);
}

// ============================================================================
// Explicit Corruption-Class & Classification Negatives
// ============================================================================

#[test]
fn neg_non_canonical_set_and_map_order_rejected() {
    // Hand-craft unsorted set ["z", "a"] -> must return NonCanonicalOrder.
    let mut bad_set = CanonWriter::new();
    bad_set.write_u32(2);
    bad_set.write_str("z").unwrap();
    bad_set.write_str("a").unwrap();
    let mut r_set = CanonReader::new(bad_set.as_bytes());
    assert_eq!(
        r_set.read_canonical_set(16),
        Err(FormatError::NonCanonicalOrder {
            context: "canonical_set"
        })
    );

    // Hand-craft duplicate set ["a", "a"] -> must return DuplicateKey.
    let mut dup_set = CanonWriter::new();
    dup_set.write_u32(2);
    dup_set.write_str("a").unwrap();
    dup_set.write_str("a").unwrap();
    let mut r_dup = CanonReader::new(dup_set.as_bytes());
    assert_eq!(
        r_dup.read_canonical_set(16),
        Err(FormatError::DuplicateKey {
            context: "canonical_set"
        })
    );

    // Hand-craft unsorted map [("b", [1]), ("a", [2])] -> must return NonCanonicalOrder.
    let mut bad_map = CanonWriter::new();
    bad_map.write_u32(2);
    bad_map.write_str("b").unwrap();
    bad_map.write_bytes(&[1]).unwrap();
    bad_map.write_str("a").unwrap();
    bad_map.write_bytes(&[2]).unwrap();
    let mut r_map = CanonReader::new(bad_map.as_bytes());
    assert_eq!(
        r_map.read_canonical_map(16),
        Err(FormatError::NonCanonicalOrder {
            context: "canonical_map"
        })
    );
}

#[test]
fn neg_canonical_float_nan_and_neg_zero_rejected() {
    let mut w = CanonWriter::new();
    assert!(matches!(
        w.write_canonical_f64(f64::NAN),
        Err(FormatError::InvalidFloat { .. })
    ));
    assert!(matches!(
        w.write_canonical_f64(-0.0),
        Err(FormatError::InvalidFloat { .. })
    ));
    w.write_canonical_f64(0.0).expect("+0.0 allowed");
    w.write_canonical_f64(f64::from_bits(1)).expect("subnormal 5e-324 allowed");

    let mut r = CanonReader::new(w.as_bytes());
    assert_eq!(r.read_canonical_f64().unwrap().to_bits(), 0u64);
    assert_eq!(r.read_canonical_f64().unwrap().to_bits(), 1u64);
    r.finish().unwrap();

    // Decode-side rejection of raw NaN and -0.0 bytes.
    let nan_bytes = f64::NAN.to_bits().to_le_bytes();
    assert!(matches!(
        CanonReader::new(&nan_bytes).read_canonical_f64(),
        Err(FormatError::InvalidFloat { .. })
    ));
    let neg_zero_bytes = (-0.0_f64).to_bits().to_le_bytes();
    assert!(matches!(
        CanonReader::new(&neg_zero_bytes).read_canonical_f64(),
        Err(FormatError::InvalidFloat { .. })
    ));
}

#[test]
fn neg_trailing_bytes_and_currency_and_schema_classification() {
    // 1. Trailing byte after valid FPLN frame MUST fail with TrailingBytes.
    let mut extended = fs::read(golden_dir("fmt-qty-1/v1").join("dth_1234_567.bin")).unwrap();
    let orig_len = extended.len();
    extended.push(0x00);
    assert_eq!(
        decode_qty(&extended),
        Err(FormatError::TrailingBytes {
            expected: orig_len,
            actual: orig_len + 1,
        })
    );

    // 2. Money without currency & Energy with currency & lowercase currency MUST fail.
    let basis = BasisId::new("ISO-4217").unwrap();
    assert!(matches!(
        WireQty::from_parts(100, 2, QuantityKind::Money, basis.clone(), 2, 2, None),
        Err(FormatError::InvalidCurrency { .. })
    ));
    assert!(matches!(
        WireQty::from_parts(100, 3, QuantityKind::Energy, basis, 3, 3, Some(CurrencyCode::USD)),
        Err(FormatError::InvalidCurrency { .. })
    ));
    assert!(matches!(
        CurrencyCode::new("usd"),
        Err(FormatError::InvalidCurrency { .. })
    ));

    // 3. Invalid frame version 0 refused by encode_frame.
    assert!(matches!(
        encode_frame(DurableFormat::FmtQty.tag(), 0, b"", 64),
        Err(FormatError::UnsupportedVersion { version: 0, .. })
    ));

    // 4. Every public output type in fpline-formats is classified Exact or BitwisePortable (INV-SUB-23).
    let schemas = all_formats_output_schemas();
    assert!(schemas.len() >= 9);
    for s in &schemas {
        validate_output_schema(s, true)
            .unwrap_or_else(|e| panic!("schema {} failed INV-SUB-23: {e:?}", s.type_name));
        for f in &s.fields {
            assert!(
                matches!(f.class, Some(OutputClass::Exact | OutputClass::BitwisePortable)),
                "S0 formats field {}.{} must be Exact or BitwisePortable",
                s.type_name,
                f.name
            );
        }
    }

    // 5. Unused KitDispatchRecord field smoke check (ensure BTreeSet ordering preserved).
    let rec = KitDispatchRecord {
        record_id: 7,
        value: 99,
        labels: BTreeSet::from(["b".to_owned(), "a".to_owned()]),
        note: Some("ok".to_owned()),
    };
    let enc = encode_kit_dispatch_v3(&rec).unwrap();
    assert_eq!(decode_kit_dispatch_live(&enc).unwrap().record, rec);
}
