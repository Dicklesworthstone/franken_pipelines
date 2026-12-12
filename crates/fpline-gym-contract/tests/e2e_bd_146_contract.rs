#![forbid(unsafe_code)]

//! Cargo integration test wrapper and compiled probes for
//! `tests/e2e/bd146_contract_v0_roundtrip.sh` (BD-146).

#[allow(dead_code)]
#[path = "../../../xtask/tests/common/mod.rs"]
mod common;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use fpline_core::hash::hash;
use fpline_formats::frame;
use fpline_formats::json::{Value as JsonValue, encode_sorted, parse as parse_json};
use fpline_formats::testlog;
use fpline_gym_contract::{
    AccessView, ActionEnvelope, GymError, KIND_ACTION_ENVELOPE, KIND_OBSERVATION,
    KIND_SCORE_CLAIM, Observation, SCHEMA_SCORE_CLAIM_V0, ScoreRecord, SealReceipt,
    authorize_retired_release, canonical_hard_false_flag_names, decode_any, lint_actor_json,
};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("crates/fpline-gym-contract sits two levels below repository root")
        .to_path_buf()
}

fn gym_fixtures_dir() -> PathBuf {
    repo_root().join("fixtures/gym")
}

fn emit_probe_json(value: &JsonValue) {
    let bytes = encode_sorted(value).expect("encode probe JSON");
    println!("BD146_JSON:{}", String::from_utf8(bytes).expect("UTF-8"));
}

#[test]
#[ignore = "probe invoked by tests/e2e/bd146_contract_v0_roundtrip.sh"]
fn bd146_probe_all_goldens() {
    let dir = gym_fixtures_dir();
    let manifest_raw = fs::read(dir.join("manifest.json")).expect("read fixtures/gym/manifest.json");
    let JsonValue::Object(top) = parse_json(&manifest_raw).expect("parse manifest.json") else {
        panic!("manifest must be object");
    };
    let JsonValue::Object(files) = top
        .iter()
        .find(|(k, _)| k == "files")
        .map(|(_, v)| v)
        .expect("manifest.files")
    else {
        panic!("manifest.files must be object");
    };

    let mut digests = Vec::new();
    let mut actor_lint_checked = 0u64;
    let mut schemas_seen = std::collections::BTreeSet::new();

    for (rel_bin, meta_val) in files {
        let JsonValue::Object(meta) = meta_val else {
            panic!("entry {rel_bin} must be object");
        };
        let expected_b3 = meta
            .iter()
            .find(|(k, _)| k == "blake3")
            .and_then(|(_, v)| match v {
                JsonValue::String(s) => Some(s.as_str()),
                _ => None,
            })
            .unwrap();
        let rel_json = meta
            .iter()
            .find(|(k, _)| k == "json")
            .and_then(|(_, v)| match v {
                JsonValue::String(s) => Some(s.as_str()),
                _ => None,
            })
            .unwrap();
        let view = match meta
            .iter()
            .find(|(k, _)| k == "access_view")
            .and_then(|(_, v)| match v {
                JsonValue::String(s) => Some(s.as_str()),
                _ => None,
            })
            .unwrap()
        {
            "actor" => AccessView::Actor,
            "authorized_retired" => AccessView::AuthorizedRetired,
            other => panic!("unexpected access_view {other}"),
        };

        let raw = fs::read(dir.join(rel_bin)).unwrap();
        let observed_b3 = format!("blake3:{}", hash(&raw));
        assert_eq!(observed_b3, expected_b3, "digest mismatch for {rel_bin}");

        let rec = decode_any(&raw, view).unwrap();
        schemas_seen.insert(rec.schema_id().to_owned());
        let reencoded = rec.encode(view).unwrap();
        assert_eq!(reencoded, raw, "round-trip mismatch for {rel_bin}");

        let rendered_json_val = rec.to_json(view).unwrap();
        if view == AccessView::Actor {
            lint_actor_json(&rendered_json_val).expect("actor lint must pass");
            actor_lint_checked += 1;
        }
        let golden_json = encode_sorted(&parse_json(&fs::read(dir.join(rel_json)).unwrap()).unwrap()).unwrap();
        assert_eq!(encode_sorted(&rendered_json_val).unwrap(), golden_json);
        digests.push(format!("{rel_bin}={observed_b3}"));
    }

    let corpus_digest = format!("blake3:{}", hash(digests.join("\n").as_bytes()));
    emit_probe_json(&JsonValue::Object(vec![
        ("actor_lint_checked".into(), JsonValue::unsigned(actor_lint_checked)),
        ("corpus_digest".into(), JsonValue::string(corpus_digest)),
        ("fixtures_verified".into(), JsonValue::unsigned(digests.len() as u64)),
        ("schemas_verified".into(), JsonValue::unsigned(schemas_seen.len() as u64)),
        ("verdict".into(), JsonValue::string("PASS")),
    ]));
}

#[test]
#[ignore = "probe invoked by tests/e2e/bd146_contract_v0_roundtrip.sh"]
fn bd146_probe_access_pair_boundary() {
    let dir = gym_fixtures_dir();
    let actor_score_bytes = fs::read(dir.join("score_record/v0/pre_retirement_actor.bin")).unwrap();
    let retired_score_bytes = fs::read(dir.join("score_record/v0/post_retirement_authorized.bin")).unwrap();
    let sealed_rcpt_bytes = fs::read(dir.join("seal_receipt/v0/pre_retirement_sealed.bin")).unwrap();
    let retired_rcpt_bytes = fs::read(dir.join("seal_receipt/v0/post_retirement_authorized.bin")).unwrap();

    let retired_score =
        ScoreRecord::decode_for_view(&retired_score_bytes, AccessView::AuthorizedRetired).unwrap();
    let retired_rcpt =
        SealReceipt::decode_for_view(&retired_rcpt_bytes, AccessView::AuthorizedRetired).unwrap();

    assert_eq!(retired_score.encode_for_view(AccessView::Actor).unwrap(), actor_score_bytes);
    assert_eq!(retired_rcpt.encode_for_view(AccessView::Actor).unwrap(), sealed_rcpt_bytes);
    assert_eq!(retired_score.encode_for_view(AccessView::CustodySealed).unwrap(), actor_score_bytes);
    assert_eq!(retired_rcpt.encode_for_view(AccessView::CustodySealed).unwrap(), sealed_rcpt_bytes);

    let open_sibling_refused = matches!(
        authorize_retired_release(&retired_rcpt, &retired_score, false, true),
        Err(GymError::CustodyRequired(_))
    );
    let bundle = authorize_retired_release(&retired_rcpt, &retired_score, true, true).unwrap();
    let retired_match = bundle.score_bytes == retired_score_bytes && bundle.receipt_bytes == retired_rcpt_bytes;
    assert!(open_sibling_refused && retired_match);

    emit_probe_json(&JsonValue::Object(vec![
        ("actor_redaction_exact".into(), JsonValue::Bool(true)),
        ("open_sibling_refused".into(), JsonValue::Bool(open_sibling_refused)),
        ("retired_bundle_exact".into(), JsonValue::Bool(retired_match)),
        ("verdict".into(), JsonValue::string("PASS")),
    ]));
}

#[test]
#[ignore = "probe invoked by tests/e2e/bd146_contract_v0_roundtrip.sh"]
fn bd146_probe_fault_matrix() {
    let dir = gym_fixtures_dir();
    let mut results: BTreeMap<String, JsonValue> = BTreeMap::new();

    // 1. Unknown schema id
    let bad_schema = frame::encode(
        KIND_SCORE_CLAIM,
        1,
        br#"{"schema":"franken.gym.unknown.v0","schema_version":0}"#,
        1024,
    )
    .unwrap();
    let r_schema = matches!(decode_any(&bad_schema, AccessView::Actor), Err(GymError::UnknownSchema(_)));
    results.insert(
        "unknown_schema_id".into(),
        JsonValue::Object(vec![
            ("caught".into(), JsonValue::Bool(r_schema)),
            ("control".into(), JsonValue::string("fpline_gym_contract::decode_schema_header/UnknownSchema")),
        ]),
    );

    // 2. Unsupported schema version (v1)
    let bad_ver = frame::encode(
        KIND_SCORE_CLAIM,
        1,
        format!(r#"{{"schema":"{SCHEMA_SCORE_CLAIM_V0}","schema_version":1,"slo":"x","variant":"performance"}}"#).as_bytes(),
        1024,
    )
    .unwrap();
    let r_ver = matches!(
        decode_any(&bad_ver, AccessView::Actor),
        Err(GymError::UnsupportedVersion { observed: 1, .. })
    );
    results.insert(
        "unsupported_schema_version".into(),
        JsonValue::Object(vec![
            ("caught".into(), JsonValue::Bool(r_ver)),
            ("control".into(), JsonValue::string("fpline_gym_contract::decode_schema_header/UnsupportedVersion")),
        ]),
    );

    // 3. HardFalse D-02 flag flipped to true across all 10 canonical flags
    let act_val = ActionEnvelope::decode(&fs::read(dir.join("action_envelope/v0/prepare_action.bin")).unwrap())
        .unwrap()
        .to_json()
        .unwrap();
    let mut flags_caught = 0u64;
    for flag_name in canonical_hard_false_flag_names() {
        let mut mutated = act_val.clone();
        if let JsonValue::Object(ref mut top) = mutated
            && let Some((_, JsonValue::Object(flag_entries))) = top.iter_mut().find(|(k, _)| k == "flags")
            && let Some((_, val)) = flag_entries.iter_mut().find(|(k, _)| k == flag_name)
        {
            *val = JsonValue::Bool(true);
        }
        let framed = frame::encode(KIND_ACTION_ENVELOPE, 1, &encode_sorted(&mutated).unwrap(), 65536).unwrap();
        if matches!(decode_any(&framed, AccessView::Actor), Err(GymError::HardFalseViolation(_))) {
            flags_caught += 1;
        }
    }
    let r_flags = flags_caught == 10;
    results.insert(
        "hard_false_d02_flag_true".into(),
        JsonValue::Object(vec![
            ("caught".into(), JsonValue::Bool(r_flags)),
            ("caught_count".into(), JsonValue::unsigned(flags_caught)),
            ("control".into(), JsonValue::string("fpline_gym_contract::GymFlags::from_json/HardFalseViolation")),
        ]),
    );

    // 4. Observation with access_class != actor refuses FPLINE-REF-602
    let mut obs_val = Observation::decode_actor(&fs::read(dir.join("observation/v0/actor_claim_with_untrusted.bin")).unwrap())
        .unwrap()
        .to_json()
        .unwrap();
    if let JsonValue::Object(ref mut top) = obs_val
        && let Some((_, val)) = top.iter_mut().find(|(k, _)| k == "access_class")
    {
        *val = JsonValue::string("custody_only");
    }
    let bad_obs_framed =
        frame::encode(KIND_OBSERVATION, 1, &encode_sorted(&obs_val).unwrap(), 65536).unwrap();
    let r_obs602 = matches!(
        decode_any(&bad_obs_framed, AccessView::Actor),
        Err(GymError::ActorAccessDenied { refusal_code: 602, .. })
    );
    results.insert(
        "observation_non_actor_602".into(),
        JsonValue::Object(vec![
            ("caught".into(), JsonValue::Bool(r_obs602)),
            ("control".into(), JsonValue::string("fpline_gym_contract::Observation::decode_actor/FPLINE-REF-602")),
            ("refusal_code".into(), JsonValue::string("FPLINE-REF-602")),
        ]),
    );

    // 5. Forbidden actor key (`seed_root`) in Observation payload refused by lint_actor_json
    let mut leak_obs = Observation::decode_actor(&fs::read(dir.join("observation/v0/actor_claim_with_untrusted.bin")).unwrap())
        .unwrap()
        .to_json()
        .unwrap();
    if let JsonValue::Object(ref mut top) = leak_obs
        && let Some((_, JsonValue::Object(payload))) = top.iter_mut().find(|(k, _)| k == "payload")
    {
        payload.push(("seed_root".into(), JsonValue::string("leaked")));
    }
    let bad_leak_framed =
        frame::encode(KIND_OBSERVATION, 1, &encode_sorted(&leak_obs).unwrap(), 65536).unwrap();
    let r_leak = matches!(
        decode_any(&bad_leak_framed, AccessView::Actor),
        Err(GymError::ForbiddenActorField(_))
    );
    results.insert(
        "actor_forbidden_seed_key".into(),
        JsonValue::Object(vec![
            ("caught".into(), JsonValue::Bool(r_leak)),
            ("control".into(), JsonValue::string("fpline_gym_contract::lint_actor_json/INV-GYM-02")),
        ]),
    );

    assert!(r_schema && r_ver && r_flags && r_obs602 && r_leak);
    emit_probe_json(&JsonValue::Object(vec![
        ("faults".into(), JsonValue::Object(results.into_iter().collect())),
        ("verdict".into(), JsonValue::string("PASS")),
    ]));
}

#[test]
fn e2e_bd_146_contract_v0_roundtrip() {
    let root = repo_root();
    let script = root.join("tests/e2e/bd146_contract_v0_roundtrip.sh");
    assert!(script.is_file(), "missing BD-146 E2E script at {}", script.display());

    let current_exe = std::env::current_exe().expect("resolve e2e_bd_146_contract binary");
    let retained_log = std::env::var_os("FPLINE_TESTLOG_OUT").filter(|p| !p.is_empty());
    let log_path = retained_log.as_ref().map_or_else(
        || std::env::temp_dir().join(format!("fpline-e2e-bd-146-{}.ndjson", std::process::id())),
        PathBuf::from,
    );

    let output = Command::new("bash")
        .arg(&script)
        .arg("--log-out")
        .arg(&log_path)
        .current_dir(&root)
        .env("BD146_PROBE_BIN", &current_exe)
        .output()
        .expect("execute tests/e2e/bd146_contract_v0_roundtrip.sh");

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    if !output.status.success() {
        let failing_steps = common::format_non_pass_steps(&log_path);
        if retained_log.is_none() {
            let _ = fs::remove_file(&log_path);
        }
        panic!(
            "BD-146 E2E script failed ({}):\nnon-PASS steps:\n{failing_steps}\nstdout: {stdout}\nstderr: {stderr}",
            output.status
        );
    }

    assert!(
        stdout.contains("\"log_digest\":\"blake3:") && stdout.contains("\"trace_digest\":\"blake3:"),
        "BD-146 E2E summary must cite log_digest and trace_digest; stdout={stdout}"
    );

    let (pass_count, total_lines) = common::assert_testlog_pass(&log_path);
    assert!(
        pass_count >= 9 && total_lines >= 11,
        "expected >= 9 passed BD-146 steps (>= 11 FMT-TESTLOG-1 records), got pass={pass_count}, lines={total_lines}"
    );

    let log_bytes = fs::read(&log_path).expect("read BD-146 NDJSON log");
    let decoded = testlog::decode(&log_bytes).expect("decode BD-146 log via fpline_formats::testlog");
    assert_eq!(decoded.len(), total_lines);
    assert_eq!(testlog::encode(&decoded).unwrap(), log_bytes);

    if retained_log.is_none() {
        let _ = fs::remove_file(&log_path);
    }
}
