#![forbid(unsafe_code)]
//! Independent FMT-ENV-1 fixture checks. Expected bytes were authored from the
//! specification without the candidate encoder; no delivery-gate claim is made.
use fpline_envelope::Envelope;
use fpline_registry::hash;

const GOLDENS: &[(&str, &[u8], &str)] = &[
    ("plan_example.ndjson", include_bytes!("../../../fixtures/golden/envelope/v1/plan_example.ndjson"), "313853656dc4b504071fb5588334d2d381e33bbdc96541a7deb3ea83fb0ad351"),
    ("gym_sim_act.ndjson", include_bytes!("../../../fixtures/golden/envelope/v1/gym_sim_act.ndjson"), "1fcbff2a68199157abe9c5722723b560c95cc6af5b78dac915251f1188ddf020"),
    ("live_exact_quantities.ndjson", include_bytes!("../../../fixtures/golden/envelope/v1/live_exact_quantities.ndjson"), "327717aca0a1bdbe37ce70faca378569be23347e7b5073363e493aaa1874e049"),
    ("progress.ndjson", include_bytes!("../../../fixtures/golden/envelope/v1/progress.ndjson"), "68949147e544ca4ca8f18cdb93ec91223293ef1089d6a5885c128a2f1db8a370"),
    ("refusal.ndjson", include_bytes!("../../../fixtures/golden/envelope/v1/refusal.ndjson"), "847b53a30196faa6214eaacb10139569400bdacb09969b640fc0abfc583d2846"),
    ("result.ndjson", include_bytes!("../../../fixtures/golden/envelope/v1/result.ndjson"), "c152b57d91852e527a79970a1c70b9d60bccd14e65dbc3f380c480308775fc9f"),
    ("untrusted_text.ndjson", include_bytes!("../../../fixtures/golden/envelope/v1/untrusted_text.ndjson"), "4b2e951c25705a82cc90255f6eb67180d0eac0a9a326302f61d3d190b563b83e"),
];

fn flags_body(text: &str) -> &str {
    text.split_once("\"flags\":{").expect("fixture flags").1
        .split_once('}').expect("flat flags object").0
}

#[test]
#[ignore = "compiled probe invoked by the BD-020 e2e harness"]
fn independent_golden_bytes_and_digests() {
    for &(name, bytes, expected_hash) in GOLDENS {
        assert_eq!(hash(bytes).to_hex(), expected_hash, "pinned fixture changed: {name}");
        let decoded = Envelope::decode_line(bytes)
            .unwrap_or_else(|error| panic!("{name}: {error}"));
        assert_eq!(decoded.encode_line().unwrap(), bytes, "round trip: {name}");
        assert_eq!(flags_body(std::str::from_utf8(bytes).unwrap()).split(',').count(), 10);
    }
    println!("BD020_OK:independent_golden_bytes_and_digests");
}

#[test]
#[ignore = "compiled probe invoked by the BD-020 e2e harness"]
fn every_flag_rejects_true_missing_and_numeric_values() {
    for &(name, bytes, _) in GOLDENS {
        let text = std::str::from_utf8(bytes).unwrap();
        let body = flags_body(text);
        let fields: Vec<_> = body.split(',').collect();
        assert_eq!(fields.len(), 10);
        for (index, field) in fields.iter().enumerate() {
            assert!(field.ends_with(":false"));
            for wrong in [":true", ":0", ":null", ":\"false\""] {
                let forged = text.replacen(*field, &field.replace(":false", wrong), 1);
                assert!(Envelope::decode_line(forged.as_bytes()).is_err(), "{name}: {field} -> {wrong}");
            }
            let remaining: Vec<_> = fields.iter().enumerate()
                .filter_map(|(i, value)| (i != index).then_some(*value)).collect();
            let missing = text.replace(body, &remaining.join(","));
            assert!(Envelope::decode_line(missing.as_bytes()).is_err(), "{name}: missing {field}");
        }
    }
    println!("BD020_OK:every_flag_rejects_true_missing_and_numeric_values");
}

#[test]
#[ignore = "compiled probe invoked by the BD-020 e2e harness"]
fn duplicate_fields_and_abnormal_framing_refuse() {
    let text = std::str::from_utf8(GOLDENS.iter().find(|g| g.0 == "result.ndjson").unwrap().1).unwrap();
    let flag = flags_body(text).split(',').next().unwrap();
    let duplicate_flag = text.replace("\"flags\":{", &format!("\"flags\":{{{flag},"));
    assert!(Envelope::decode_line(duplicate_flag.as_bytes()).is_err());
    let duplicate_top = text.replacen('{', "{\"v\":1,", 1);
    assert!(Envelope::decode_line(duplicate_top.as_bytes()).is_err());
    assert!(Envelope::decode_line(include_bytes!(
        "../../../fixtures/golden/envelope/v1/invalid/retired_alias.ndjson"
    )).is_err());
    let unknown_top = text.replacen('{', "{\"unregistered\":0,", 1);
    assert!(Envelope::decode_line(unknown_top.as_bytes()).is_err());
    let mismatched_refusal = text.replace("\"event\":\"result\"", "\"event\":\"refusal\"");
    assert!(Envelope::decode_line(mismatched_refusal.as_bytes()).is_err());
    assert!(Envelope::decode_line(text.trim_end().as_bytes()).is_err());
    assert!(Envelope::decode_line(format!("{text}{text}").as_bytes()).is_err());
    assert!(Envelope::decode_line(format!("{text}garbage").as_bytes()).is_err());
    println!("BD020_OK:duplicate_fields_and_abnormal_framing_refuse");
}

#[test]
#[ignore = "compiled probe invoked by the BD-020 e2e harness"]
fn seeded_export_mutations_preserve_exact_payloads() {
    let text = std::str::from_utf8(GOLDENS.iter().find(|g| g.0 == "result.ndjson").unwrap().1).unwrap();
    let mut state = 0xBD00_0020_5EED_0001_u64;
    for case in 0..10_000_u32 {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        let varied = text.replace("synthetic_fixture", &format!("fixture_{state}_{case}"));
        let decoded = Envelope::decode_line(varied.as_bytes()).unwrap();
        assert_eq!(decoded.encode_line().unwrap(), varied.as_bytes());
        let body = flags_body(&varied);
        let fields: Vec<_> = body.split(',').collect();
        let index = (state % 10) as usize;
        let forged = varied.replacen(fields[index], &fields[index].replace(":false", ":true"), 1);
        assert!(Envelope::decode_line(forged.as_bytes()).is_err(), "true flag at {case}");
        let remaining: Vec<_> = fields.iter().enumerate()
            .filter_map(|(i, value)| (i != index).then_some(*value)).collect();
        let missing = varied.replace(body, &remaining.join(","));
        assert!(Envelope::decode_line(missing.as_bytes()).is_err(), "missing flag at {case}");
    }
    println!("BD020_OK:seeded_export_mutations_preserve_exact_payloads");
}

#[test]
fn e2e_bd_020_envelope_flags() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent().unwrap().parent().unwrap();
    let output_path = std::env::temp_dir().join(format!(
        "fpline-bd020-{}.ndjson", std::process::id()
    ));
    let output = std::process::Command::new("bash")
        .arg(root.join("tests/e2e/bd-020-envelope-flags.sh"))
        .env("FPLINE_ENVELOPE_TEST_BIN", std::env::current_exe().unwrap())
        .env("FPLINE_TESTLOG_OUT", &output_path)
        .current_dir(root)
        .output().expect("execute BD-020 harness");
    assert!(output.status.success(), "BD-020 e2e failed:\n{}\n{}",
        String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
    assert!(output_path.is_file(), "harness must retain its structured log");
    assert!(String::from_utf8_lossy(&output.stdout).contains("\"log_digest\""));
}
