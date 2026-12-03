use fpline_formats::{
    CodecError, canonical_set, decode_f64, encode_f64,
    frame::{self, VersionPolicy},
    qty::{self, QtyParts},
};
use std::path::PathBuf;

fn fixture(relative: &str) -> Vec<u8> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/golden/formats")
        .join(relative);
    std::fs::read(path).expect("pinned format fixture")
}

fn dth(mantissa: i128, scale: u8) -> QtyParts {
    QtyParts {
        mantissa,
        scale,
        kind: "energy".into(),
        basis: "BTU-IT".into(),
        source_scale: scale,
        reporting_scale: 3,
        currency: None,
    }
}

#[test]
fn qty_roundtrip_dth_matches_independent_golden() {
    let value = dth(1_234_567, 3);
    let golden = fixture("fmt-qty-1/v1/dth.bin");
    assert_eq!(qty::encode(&value).unwrap(), golden);
    assert_eq!(qty::decode(&golden).unwrap(), value);
}

#[test]
fn qty_preserves_signed_extremes_precision_and_large_integers() {
    for mantissa in [i128::MIN, -1, 0, 1, (1_i128 << 60) + 1, i128::MAX] {
        for scale in [0, 1, 2, 3, 9, 38] {
            let mut original = dth(mantissa, scale);
            original.source_scale = 17;
            let bytes = qty::encode(&original).unwrap();
            let decoded = qty::decode(&bytes).unwrap();
            assert_eq!(decoded, original);
            assert_eq!(qty::encode(&decoded).unwrap(), bytes);
        }
    }
    assert_eq!(
        qty::decode(&fixture("fmt-qty-1/v1/min.bin")).unwrap(),
        dth(i128::MIN, 3)
    );
    assert_eq!(
        qty::decode(&fixture("fmt-qty-1/v1/max.bin")).unwrap(),
        dth(i128::MAX, 3)
    );
    assert_eq!(
        qty::decode(&fixture("fmt-qty-1/v1/negative.bin")).unwrap(),
        dth(-1, 3)
    );
}

#[test]
fn qty_source_scale_is_not_normalized() {
    let a = dth(150, 2);
    let b = dth(1500, 3);
    let aa = qty::encode(&a).unwrap();
    let bb = qty::encode(&b).unwrap();
    assert_eq!(aa, fixture("fmt-qty-1/v1/precision2.bin"));
    assert_eq!(bb, fixture("fmt-qty-1/v1/precision3.bin"));
    assert_ne!(aa, bb);
    assert_eq!(qty::decode(&aa).unwrap().source_scale, 2);
    assert_eq!(qty::decode(&bb).unwrap().source_scale, 3);
}

#[test]
fn quantity_and_money_goldens_keep_all_metadata() {
    for (name, value) in [
        (
            "mcf",
            QtyParts {
                mantissa: 1_234_567,
                scale: 3,
                kind: "std_gas_volume".into(),
                basis: "BASE-US-1473-60F-DRY".into(),
                source_scale: 6,
                reporting_scale: 3,
                currency: None,
            },
        ),
        (
            "bbl",
            QtyParts {
                mantissa: 12_345,
                scale: 2,
                kind: "liq_volume".into(),
                basis: "BASE-BBL-60F-GSV".into(),
                source_scale: 4,
                reporting_scale: 2,
                currency: None,
            },
        ),
        (
            "fraction",
            QtyParts {
                mantissa: 12_000_000,
                scale: 9,
                kind: "fraction".into(),
                basis: "BASIS-DIMENSIONLESS".into(),
                source_scale: 2,
                reporting_scale: 9,
                currency: None,
            },
        ),
        (
            "cad",
            QtyParts {
                mantissa: 12_345,
                scale: 2,
                kind: "money".into(),
                basis: "CAD".into(),
                source_scale: 2,
                reporting_scale: 2,
                currency: Some("CAD".into()),
            },
        ),
        (
            "usd",
            QtyParts {
                mantissa: -500,
                scale: 2,
                kind: "money".into(),
                basis: "USD".into(),
                source_scale: 2,
                reporting_scale: 2,
                currency: Some("USD".into()),
            },
        ),
    ] {
        let bytes = fixture(&format!("fmt-qty-1/v1/{name}.bin"));
        assert_eq!(qty::decode(&bytes).unwrap(), value);
        assert_eq!(qty::encode(&value).unwrap(), bytes);
    }
}

#[test]
fn crc32c_known_answers_and_all_single_body_bit_errors() {
    assert_eq!(frame::crc32c(b"123456789"), 0xe306_9283);
    assert_eq!(frame::crc32c(b""), 0);
    let valid = fixture("fmt-qty-1/v1/dth.bin");
    for offset in frame::HEADER_LEN..valid.len() - frame::CHECKSUM_LEN {
        for bit in 0..8 {
            let mut corrupt = valid.clone();
            corrupt[offset] ^= 1 << bit;
            assert!(
                matches!(qty::decode(&corrupt), Err(CodecError::Checksum { .. })),
                "uncaught body bit flip at byte {offset}, bit {bit}"
            );
        }
    }
}

#[test]
fn binary_header_truncation_and_allocation_limits() {
    let bytes = fixture("fmt-qty-1/v1/dth.bin");
    for length in 0..bytes.len() {
        assert!(
            qty::decode(&bytes[..length]).is_err(),
            "accepted truncated length {length}"
        );
    }
    assert!(matches!(
        qty::decode(&bytes[..bytes.len() - 1]),
        Err(CodecError::Truncated { .. })
    ));
    let mut wrong = bytes.clone();
    wrong[3] = b'M';
    assert_eq!(qty::decode(&wrong), Err(CodecError::BadMagic));
    for version in [0_u16, 2, u16::MAX] {
        let mut wrong = bytes.clone();
        wrong[6..8].copy_from_slice(&version.to_le_bytes());
        assert_eq!(
            qty::decode(&wrong),
            Err(CodecError::UnsupportedVersion {
                observed: version,
                current: 1
            })
        );
    }
    let mut wrong = bytes.clone();
    wrong[4..6].copy_from_slice(&22_u16.to_le_bytes());
    assert_eq!(
        qty::decode(&wrong),
        Err(CodecError::WrongKind {
            expected: 1,
            observed: 22
        })
    );
    let mut wrong = bytes.clone();
    wrong[8..12].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(matches!(
        qty::decode(&wrong),
        Err(CodecError::LengthLimit { .. })
    ));
    let mut trailing = bytes;
    trailing.push(0);
    assert_eq!(qty::decode(&trailing), Err(CodecError::TrailingBytes));
}

#[test]
fn malformed_payload_with_valid_crc_is_not_admitted() {
    let bytes = fixture("fmt-qty-1/v1/dth.bin");
    let original_body = frame::decode(
        &bytes,
        qty::KIND,
        VersionPolicy::initial(),
        qty::MAX_BODY_LEN,
    )
    .unwrap()
    .body;
    let mut body = original_body.to_vec();
    body[16] = 39;
    assert_eq!(
        qty::decode(&frame::encode(1, 1, &body, qty::MAX_BODY_LEN).unwrap()),
        Err(CodecError::InvalidField("scale"))
    );
    let mut body = original_body.to_vec();
    body[19..21].copy_from_slice(&u16::MAX.to_le_bytes());
    assert!(matches!(
        qty::decode(&frame::encode(1, 1, &body, qty::MAX_BODY_LEN).unwrap()),
        Err(CodecError::LengthLimit { .. })
    ));
    let mut body = original_body.to_vec();
    *body.last_mut().unwrap() = 2;
    assert_eq!(
        qty::decode(&frame::encode(1, 1, &body, qty::MAX_BODY_LEN).unwrap()),
        Err(CodecError::InvalidField("currency tag"))
    );
    let mut body = original_body.to_vec();
    body.push(0);
    assert_eq!(
        qty::decode(&frame::encode(1, 1, &body, qty::MAX_BODY_LEN).unwrap()),
        Err(CodecError::TrailingBytes)
    );
}

#[test]
fn unregistered_semantics_remain_the_adapters_responsibility() {
    let mut value = dth(1, 3);
    value.kind = "future_kind".into();
    value.basis = "BASE-UNREGISTERED".into();
    assert_eq!(qty::decode(&qty::encode(&value).unwrap()).unwrap(), value);
    for currency in ["usd", "US", "USDD", "U$D"] {
        value.currency = Some(currency.into());
        assert_eq!(
            qty::encode(&value),
            Err(CodecError::InvalidField("currency"))
        );
    }
    value.currency = None;
    value.basis = "../not-an-id".into();
    assert_eq!(qty::encode(&value), Err(CodecError::InvalidField("basis")));
}

fn dispatch_value(bytes: &[u8], current: u16) -> Result<i64, CodecError> {
    let record = frame::decode(bytes, u16::MAX, VersionPolicy::new(1, current)?, 64)?;
    match record.version {
        1 => {
            let value: [u8; 4] = record
                .body
                .try_into()
                .map_err(|_| CodecError::InvalidField("fixture v1"))?;
            Ok(i64::from(i32::from_le_bytes(value)))
        }
        2 => {
            let value: [u8; 8] = record
                .body
                .try_into()
                .map_err(|_| CodecError::InvalidField("fixture v2"))?;
            Ok(i64::from_le_bytes(value))
        }
        3 => std::str::from_utf8(record.body)
            .map_err(|_| CodecError::InvalidUtf8)?
            .parse()
            .map_err(|_| CodecError::InvalidField("fixture v3")),
        _ => Err(CodecError::InvalidField("test-only fixture version")),
    }
}

#[test]
fn n_and_previous_dispatch_uses_test_only_kind_not_fictitious_qty_versions() {
    let v1 = fixture("kit-dispatch/v1.bin");
    let v2 = fixture("kit-dispatch/v2.bin");
    let v3 = fixture("kit-dispatch/v3.bin");
    assert_eq!(dispatch_value(&v1, 1).unwrap(), 73);
    assert_eq!(dispatch_value(&v1, 2).unwrap(), 73);
    assert_eq!(dispatch_value(&v2, 2).unwrap(), 73);
    assert_eq!(dispatch_value(&v2, 3).unwrap(), 73);
    assert_eq!(dispatch_value(&v3, 3).unwrap(), 73);
    assert_eq!(
        dispatch_value(&v1, 3),
        Err(CodecError::ArchivedDecoderRequired {
            observed: 1,
            oldest_live: 2
        })
    );
    assert!(matches!(
        dispatch_value(&v3, 2),
        Err(CodecError::UnsupportedVersion { .. })
    ));
    let previous = dispatch_value(&v2, 3).unwrap();
    let migrated = frame::encode(u16::MAX, 3, previous.to_string().as_bytes(), 64).unwrap();
    assert_eq!(migrated, v3);
    assert_eq!(dispatch_value(&migrated, 3).unwrap(), previous);
    assert!(VersionPolicy::new(0, 1).is_err());
    assert!(VersionPolicy::new(2, 1).is_err());
}

#[test]
fn canonical_sets_floats_and_subnormals() {
    let sorted = canonical_set(vec!["c", "a", "b"], |value| value.as_bytes().to_vec()).unwrap();
    assert_eq!(sorted, vec!["a", "b", "c"]);
    assert_eq!(
        canonical_set(vec!["b", "c", "a"], |value| value.as_bytes().to_vec()).unwrap(),
        sorted
    );
    assert_eq!(
        canonical_set(vec!["a", "a"], |value| value.as_bytes().to_vec()),
        Err(CodecError::DuplicateKey)
    );
    assert!(encode_f64(f64::NAN).is_err());
    assert!(encode_f64(-0.0).is_err());
    assert!(decode_f64((-0.0_f64).to_le_bytes()).is_err());
    assert_eq!(encode_f64(0.0).unwrap(), [0; 8]);
    let subnormal = f64::from_bits(1);
    assert_eq!(
        decode_f64(encode_f64(subnormal).unwrap())
            .unwrap()
            .to_bits(),
        1
    );
}

#[test]
fn seeded_codec_smoke_never_panics_and_only_admits_canonical_bytes() {
    let golden = fixture("fmt-qty-1/v1/dth.bin");
    let mut state = 0x6163_7475_616c_7365_u64;
    let next = |state: &mut u64| {
        *state ^= *state << 13;
        *state ^= *state >> 7;
        *state ^= *state << 17;
        *state
    };
    for case in 0..20_000 {
        let length = (next(&mut state) % 300) as usize;
        let mut input = if case % 2 == 0 {
            let mut bytes = golden.clone();
            let index = (next(&mut state) as usize) % bytes.len();
            bytes[index] ^= next(&mut state) as u8;
            bytes
        } else {
            (0..length)
                .map(|_| next(&mut state) as u8)
                .collect::<Vec<_>>()
        };
        if case % 7 == 0 && !input.is_empty() {
            input.truncate(input.len() / 2);
        }
        if let Ok(value) = qty::decode(&input) {
            assert_eq!(qty::encode(&value).unwrap(), input);
        }
        let _ = frame::decode(&input, u16::MAX, VersionPolicy::new(1, 3).unwrap(), 256);
    }
}
