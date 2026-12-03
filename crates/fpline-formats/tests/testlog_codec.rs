use fpline_formats::{
    CodecError,
    testlog::{self, Record, Value},
};
use std::collections::BTreeMap;
use std::path::PathBuf;

fn fixture() -> Vec<u8> {
    std::fs::read(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/golden/formats/fmt-testlog-1/v1/protocol.ndjson"),
    )
    .expect("pinned testlog fixture")
}

fn first_line() -> Vec<u8> {
    fixture()
        .split_inclusive(|byte| *byte == b'\n')
        .next()
        .unwrap()
        .to_vec()
}

#[test]
fn protocol_golden_roundtrips_exact_bytes() {
    let golden = fixture();
    let records = testlog::decode(&golden).unwrap();
    assert_eq!(records.len(), 3);
    assert_eq!(records[0].get("step").unwrap().as_str(), Some("run.start"));
    assert_eq!(records[2].get("step").unwrap().as_str(), Some("run.end"));
    assert_eq!(testlog::encode(&records).unwrap(), golden);
    assert_eq!(
        records[1]
            .get("seed")
            .unwrap()
            .get("kind")
            .unwrap()
            .as_str(),
        Some("commitment")
    );
}

#[test]
fn shared_python_typed_map_fixture_roundtrips_exact_bytes() {
    let golden =
        include_bytes!("../../../fixtures/golden/formats/fmt-testlog-1/v1/typed-map.ndjson");
    let records = testlog::decode(golden).expect("decode shared typed-map fixture");
    let [_, step, _] = records.as_slice() else {
        panic!("expected run.start, verify.live_all, run.end");
    };
    assert_eq!(
        step.get("step").and_then(Value::as_str),
        Some("verify.live_all")
    );
    let expected = step.get("expected").unwrap();
    assert_eq!(expected.get("t").and_then(Value::as_str), Some("map"));
    assert_eq!(
        expected.get("src").and_then(Value::as_str),
        Some("spec:BD-008")
    );
    let fields = expected.get("v").unwrap();
    assert_eq!(
        fields.get("rc").unwrap().get("v").and_then(Value::as_str),
        Some("0")
    );
    assert_eq!(
        fields.get("no_product_refusal").unwrap().get("v"),
        Some(&Value::Bool(true))
    );
    let observed = step.get("observed").unwrap();
    assert_eq!(observed.get("t").and_then(Value::as_str), Some("map"));
    let verdict = observed.get("v").unwrap().get("verdict_json").unwrap();
    assert_eq!(verdict.get("t").and_then(Value::as_str), Some("str"));
    assert_eq!(verdict.get("v").and_then(Value::as_str), Some("PASS"));
    assert_eq!(testlog::encode(&records).unwrap(), golden.as_slice());
}

#[test]
fn canonical_field_order_survives_unordered_construction() {
    let line = first_line();
    let record = Record::decode_line(&line).unwrap();
    let Value::Object(fields) = record.as_value() else {
        panic!("record object")
    };
    let values: BTreeMap<_, _> = fields.iter().rev().cloned().collect();
    assert_eq!(
        Record::from_fields(values).unwrap().encode_line().unwrap(),
        line
    );
}

#[test]
fn missing_fields_seed_aliases_and_versions_are_typed_errors() {
    let source = String::from_utf8(first_line()).unwrap();
    let without_seed = source.replace("\"seed\":{\"kind\":\"none\",\"value\":null},", "");
    assert_eq!(
        Record::decode_line(without_seed.as_bytes()),
        Err(CodecError::MissingField("seed"))
    );
    let alias = source.replace("\"seed\":", "\"seed_commitment\":");
    assert_eq!(
        Record::decode_line(alias.as_bytes()),
        Err(CodecError::MissingField("seed"))
    );
    let bumped = source.replace("fpline.testlog/1", "fpline.testlog/2");
    assert!(matches!(
        Record::decode_line(bumped.as_bytes()),
        Err(CodecError::UnsupportedVersion { observed: 2, .. })
    ));
    let zero = source.replace("fpline.testlog/1", "fpline.testlog/0");
    assert!(Record::decode_line(zero.as_bytes()).is_err());
}

#[test]
fn noncanonical_aliases_duplicates_and_truncation_are_rejected() {
    let source = String::from_utf8(first_line()).unwrap();
    for wrong in [
        format!(" {source}"),
        source.replace("\"schema\":", "\"schema\": "),
        source.replace("\"schema\"", "\"\\u0073chema\""),
        source.replace("\"schema\":", "\"extra\":null,\"schema\":"),
        source.replace("\"seq\":0", "\"seq\":00"),
        source.replace("\"seq\":0", "\"seq\":0,\"seq\":0"),
        source.replace("\"elapsed_ms\":0.0", "\"elapsed_ms\":0.00"),
        source.replace("\"elapsed_ms\":0.0", "\"elapsed_ms\":-0.0"),
        source.trim_end_matches('\n').to_owned(),
        format!("\u{feff}{source}"),
    ] {
        assert!(
            Record::decode_line(wrong.as_bytes()).is_err(),
            "accepted {wrong}"
        );
    }
    let bytes = first_line();
    for i in 0..bytes.len() {
        assert!(Record::decode_line(&bytes[..i]).is_err());
    }
}

#[test]
fn testlog_preserves_integers_above_double_precision_and_checks_nfc() {
    let record = Record::decode_line(&first_line()).unwrap();
    let Value::Object(fields) = record.as_value() else {
        panic!("record object")
    };
    let mut fields: BTreeMap<_, _> = fields.iter().cloned().collect();
    fields.insert("seq".into(), Value::unsigned(u64::MAX));
    fields.insert(
        "seed".into(),
        Value::Object(vec![
            ("kind".into(), Value::string("generator")),
            ("value".into(), Value::string(u64::MAX.to_string())),
        ]),
    );
    fields.insert("reason".into(), Value::string("café 각"));
    let encoded = Record::from_fields(fields.clone())
        .unwrap()
        .encode_line()
        .unwrap();
    let decoded = Record::decode_line(&encoded).unwrap();
    assert_eq!(decoded.get("seq").unwrap(), &Value::unsigned(u64::MAX));
    assert_eq!(
        decoded.get("seed").unwrap().get("value").unwrap().as_str(),
        Some("18446744073709551615")
    );
    fields.insert("reason".into(), Value::string("cafe\u{301}"));
    assert_eq!(
        Record::from_fields(fields),
        Err(CodecError::NonCanonical("non-NFC string"))
    );
}

#[test]
fn resource_limits_and_malformed_utf8_fail_boundedly() {
    let oversize = vec![b' '; testlog::MAX_RECORD_BYTES + 1];
    assert!(matches!(
        Record::decode_line(&oversize),
        Err(CodecError::LengthLimit { .. })
    ));
    let mut bad_utf8 = first_line();
    bad_utf8[0] = 0xff;
    assert_eq!(Record::decode_line(&bad_utf8), Err(CodecError::InvalidUtf8));
    let record = Record::decode_line(&first_line()).unwrap();
    let Value::Object(fields) = record.as_value() else {
        panic!("record object")
    };
    let mut fields: BTreeMap<_, _> = fields.iter().cloned().collect();
    let mut nested = Value::Null;
    for _ in 0..40 {
        nested = Value::Array(vec![nested]);
    }
    fields.insert("observed".into(), nested);
    assert_eq!(Record::from_fields(fields), Err(CodecError::DepthLimit));
    assert!(testlog::decode(b"").is_err());
    assert!(testlog::encode(&[]).is_err());
}

#[test]
fn seeded_testlog_mutation_smoke_never_panics() {
    let golden = first_line();
    let mut seed = 0x7465_7374_6c6f_6731_u64;
    for trial in 0..10_000 {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        let mut input = golden.clone();
        let offset = seed as usize % input.len();
        input[offset] = (seed >> 32) as u8;
        if trial % 3 == 0 {
            input.truncate(offset);
        }
        if let Ok(record) = Record::decode_line(&input) {
            assert_eq!(record.encode_line().unwrap(), input);
        }
    }
}

#[test]
fn typed_numeric_lexemes_cannot_admit_nan_negative_zero_or_float_aliases() {
    let record = Record::decode_line(&first_line()).unwrap();
    let Value::Object(fields) = record.as_value() else {
        panic!("record object")
    };
    let base: BTreeMap<_, _> = fields.iter().cloned().collect();
    for (spelling, bits, succeeds) in [
        ("1", "3ff0000000000000", true),
        ("1.0", "3ff0000000000000", false),
        ("1", "4000000000000000", false),
        ("NaN", "7ff8000000000000", false),
        ("inf", "7ff0000000000000", false),
        ("-0", "8000000000000000", false),
        ("+1", "3ff0000000000000", false),
    ] {
        let mut values = base.clone();
        values.insert(
            "observed".into(),
            Value::Object(vec![
                ("t".into(), Value::string("f64")),
                ("v".into(), Value::string(spelling)),
                ("bits".into(), Value::string(bits)),
            ]),
        );
        assert_eq!(
            Record::from_fields(values).is_ok(),
            succeeds,
            "{spelling}/{bits}"
        );
    }
    for mantissa in [
        "",
        "+1",
        "00",
        "-0",
        "1.0",
        "170141183460469231731687303715884105728",
    ] {
        let mut values = base.clone();
        values.insert(
            "observed".into(),
            Value::Object(vec![
                ("t".into(), Value::string("exact")),
                ("v".into(), Value::string(mantissa)),
                ("scale".into(), Value::unsigned(3)),
                ("kind".into(), Value::string("energy")),
                ("basis".into(), Value::string("BTU-IT")),
            ]),
        );
        assert!(
            Record::from_fields(values).is_err(),
            "accepted invalid i128 {mantissa}"
        );
    }
}
