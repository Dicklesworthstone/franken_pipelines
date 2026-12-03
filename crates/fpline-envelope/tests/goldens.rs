#![forbid(unsafe_code)]
//! Independent FMT-ENV-1 fixture checks. Expected bytes were authored from the
//! specification without the candidate encoder.
use fpline_envelope::{Envelope, JsonValue, Mode, PageError, PageScope, PageTokenCodec, ScopeChange, json};
use fpline_registry::hash;
use std::collections::BTreeMap;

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
    fn encode_frame(value: &JsonValue) -> Vec<u8> {
        let mut bytes = json::encode(value).unwrap();
        bytes.push(b'\n');
        bytes
    }
    let fixtures: Vec<_> = GOLDENS.iter().map(|entry| json::parse(entry.1).unwrap()).collect();
    let mut true_rejected = 0;
    let mut missing_rejected = 0;
    let mut state = 0xBD00_0020_5EED_0001_u64;
    const POPULATION: usize = 10_000;
    for case in 0..POPULATION {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        let JsonValue::Object(mut frame) = fixtures[case % fixtures.len()].clone() else {
            panic!("golden frame object")
        };
        let Some(JsonValue::Object(data)) = frame.get_mut("data") else { panic!("golden data") };
        data.insert("seeded_case".into(), JsonValue::string(format!("{state}:{case}")));
        let varied = encode_frame(&JsonValue::Object(frame.clone()));
        let decoded = Envelope::decode_line(&varied).unwrap();
        assert_eq!(decoded.encode_line().unwrap(), varied);

        let Some(JsonValue::Object(flags)) = frame.get_mut("flags") else { panic!("golden flags") };
        assert_eq!(flags.len(), 10);
        assert!(flags.values().all(|value| value == &JsonValue::Bool(false)));
        let key = flags.keys().nth((state % 10) as usize).unwrap().clone();
        flags.insert(key.clone(), JsonValue::Bool(true));
        true_rejected += usize::from(matches!(
            Envelope::decode_line(&encode_frame(&JsonValue::Object(frame.clone()))),
            Err(fpline_envelope::EnvelopeError::InvalidFlags(_)),
        ));
        let Some(JsonValue::Object(flags)) = frame.get_mut("flags") else { panic!("golden flags") };
        flags.remove(&key);
        missing_rejected += usize::from(matches!(
            Envelope::decode_line(&encode_frame(&JsonValue::Object(frame))),
            Err(fpline_envelope::EnvelopeError::InvalidFlags(_)),
        ));
    }
    println!("BD020_COUNTS:{POPULATION},{true_rejected},{missing_rejected}");
    assert_eq!(true_rejected, POPULATION);
    assert_eq!(missing_rejected, POPULATION);
    println!("BD020_OK:seeded_export_mutations_preserve_exact_payloads");
}

#[test]
#[ignore = "compiled probe invoked by the BD-020 e2e harness"]
fn capped_page_continues_the_pinned_cut_after_append() {
    // The fixture's append-only rows and cut lengths belong to a test query
    // adapter. It serves actual page slices and uses the shipped token codec.
    fn page<'a>(rows: &[&'a str], cut: usize, after: &str) -> (&'a str, Vec<&'a str>, usize) {
        let mut visible: Vec<_> = rows[..cut].iter().copied().filter(|&row| row > after).collect();
        visible.sort_unstable();
        let remaining = visible.len();
        visible.truncate(2);
        (visible.last().copied().unwrap(), visible, remaining)
    }
    let codec = PageTokenCodec::new([7; 32]);
    let query = hash(b"all fixture rows ordered by stable key");
    let original = PageScope::new("anc_original", "alice", 1, query).unwrap();
    let mut rows = vec!["a", "c", "e", "g"];
    let original_cut = rows.len();
    let (last, first, coverage) = page(&rows, original_cut, "");
    assert_eq!(first, ["a", "c"]);
    assert_eq!(coverage, 4);
    let frame = Envelope::result("query.run", Some(original.anchor().into()), Mode::Shadow,
        BTreeMap::from([
            ("rows".into(), JsonValue::Array(first.into_iter().map(JsonValue::string).collect())),
            ("coverage".into(), JsonValue::unsigned(coverage as u64)),
            ("cursor".into(), JsonValue::string(codec.issue(&original, last).unwrap())),
        ])).unwrap();
    let frame = Envelope::decode_line(&frame.encode_line().unwrap()).unwrap();
    let token = frame.data()["cursor"].as_str().unwrap();
    let baseline = page(&rows, original_cut, "c");
    assert_eq!(baseline.1, ["e", "g"]);

    rows.push("d");
    assert_eq!(page(&rows, rows.len(), "c").1, ["d", "e"]);
    let latest = PageScope::new("anc_after_append", "alice", 1, query).unwrap();
    assert_eq!(codec.resume(token, &latest), Err(PageError::RestartRequired(ScopeChange::Anchor)));
    let changed_policy = PageScope::new("anc_original", "alice", 2, query).unwrap();
    assert_eq!(codec.resume(token, &changed_policy), Err(PageError::RestartRequired(ScopeChange::PolicyEpoch)));
    let cursor = codec.resume(token, &original).unwrap();
    let cut = match cursor.scope().anchor() {
        "anc_original" => original_cut,
        "anc_after_append" => rows.len(),
        _ => panic!("fixture cut was unavailable"),
    };
    assert_eq!(page(&rows, cut, cursor.sort_key()), baseline);
    println!("BD020_OK:capped_page_continues_the_pinned_cut_after_append");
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
        .env("FPLINE_E2E_BUILD_SOURCE", option_env!("RCH_BUILD_SOURCE").unwrap_or_default())
        .env("FPLINE_TESTLOG_OUT", &output_path)
        .current_dir(root)
        .output().expect("execute BD-020 harness");
    assert!(output.status.success(), "BD-020 e2e failed:\n{}\n{}",
        String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
    assert!(output_path.is_file(), "harness must retain its structured log");
    let summary = json::parse(&output.stdout).unwrap();
    let receipt = summary.get("receipt").unwrap();
    assert_eq!(receipt.get("stage_id").and_then(JsonValue::as_str), Some("GATE-CORE-02/M0/golden"));
    assert_eq!(receipt.get("library_verdict").and_then(JsonValue::as_str), Some("PASS"));
    assert_eq!(receipt.get("verdict").and_then(JsonValue::as_str), Some("NOT-RUN"));
    assert_eq!(receipt.get("eligible"), Some(&JsonValue::Bool(false)));
    assert_eq!(receipt.get("log_digest"), summary.get("log_digest"));
    assert_eq!(receipt.get("trace_digest"), summary.get("trace_digest"));
    let objects = receipt.get("cas_import").unwrap().get("objects").unwrap();
    for (kind, digest_key) in [("log", "log_digest"), ("trace", "trace_digest")] {
        let cited = objects.get(kind).unwrap();
        let digest = summary.get(digest_key).and_then(JsonValue::as_str).unwrap();
        assert_eq!(cited.get("digest").and_then(JsonValue::as_str), Some(digest));
        let bytes = std::fs::read(cited.get("path").and_then(JsonValue::as_str).unwrap()).unwrap();
        assert_eq!(format!("blake3:{}", hash(&bytes).to_hex()), digest);
    }
}
