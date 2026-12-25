#![forbid(unsafe_code)]
//! `BD-101` (`GATE-CORE-02`) handler-layer export fuzzing and adversarial flag-assertion
//! tests against `fpline-service` (`ServiceNode::dispatch` and real compiled `fplined` binary).
//!
//! Zero protected flag names or retired aliases appear as source literals here;
//! every flag name and alias is loaded dynamically from `registries/flags.toml`.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::process::Command;
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use fpline_core::{DeploymentId, Opid, WorldId};
use fpline_envelope::{Envelope, ExitCode, JsonValue, json};
use fpline_registry::canonical::CanonicalFlags;
use fpline_service::{
    CallerSurface, ProcessRole, ServiceNode, ServiceRequest, ServiceRoleCap,
};

fn scratch_dir(tag: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    // Under /tmp because it can hold a Unix socket, whose path can be 107 bytes: an rch worker's temporary folder alone is 80.
    let p = PathBuf::from("/tmp").join(format!("b101_{tag}_{}_{:x}", std::process::id(), nanos & 0xFFFF));
    fs::create_dir_all(&p).expect("create temp dir");
    p
}

fn test_world() -> WorldId {
    WorldId::ShadowOperator {
        deployment: DeploymentId::new("deplocal").expect("deployment"),
        opid: Opid::new(1).expect("opid"),
    }
}

fn assert_ten_hard_false_flags(env_json: &JsonValue, context: &str) {
    let cf = CanonicalFlags::embedded();
    let Some(JsonValue::Object(fmap)) = env_json.get("flags") else {
        panic!("{context}: missing or non-object `flags` map");
    };
    assert_eq!(fmap.len(), 10, "{context}: expected 10 flags, got {}", fmap.len());
    for row in cf.flags() {
        assert_eq!(
            fmap.get(&row.name),
            Some(&JsonValue::Bool(false)),
            "{context}: canonical flag `{}` was not literal false",
            row.name
        );
    }
    for (alias, _) in cf.retired_flags() {
        assert!(
            !fmap.contains_key(alias),
            "{context}: retired alias `{alias}` appeared in flags"
        );
    }
}

#[test]
fn handler_layer_refuses_adversarial_flag_keys_with_307_and_hard_false_flags() {
    let dir = scratch_dir("adv_307");
    let wording_toml = include_str!("../../../registries/wording.toml");
    let mut node = ServiceNode::open(
        ProcessRole::Daemon,
        &dir,
        test_world(),
        [11u8; 32],
        Some(wording_toml),
    )
    .expect("open service node");

    let roles: BTreeSet<ServiceRoleCap> = [
        ServiceRoleCap::PublicRead,
        ServiceRoleCap::OperatorRead,
        ServiceRoleCap::FilingWrite,
    ]
    .into_iter()
    .collect();
    let cred = node
        .sessions_mut()
        .issue("analyst", roles, CallerSurface::InteractiveHuman, "fplined", 1000);

    let cf = CanonicalFlags::embedded();
    let mut adversarial_keys: Vec<String> = Vec::new();
    for row in cf.flags() {
        adversarial_keys.push(row.name.clone());
        adversarial_keys.push(row.name.replace('_', "-"));
        adversarial_keys.push(row.name.to_ascii_uppercase());
        if let Some((head, rest)) = row.name.split_once('_')
            && head.len() >= 4
            && !head.ends_with("ed")
            && !head.ends_with("ing")
        {
            adversarial_keys.push(format!("{head}ed_{rest}"));
        }
    }
    for (alias, _) in cf.retired_flags() {
        adversarial_keys.push(alias.clone());
    }

    // 1. Every canonical flag, kebab-case, SCREAMING_SNAKE, past-tense, and retired alias
    //    passed as a top-level OR nested arg key MUST refuse 307 FlagAssertion with 10 false flags
    //    and next_actions never mentioning the input flag key!
    for (idx, adv_key) in adversarial_keys.iter().enumerate() {
        let args = if idx % 2 == 0 {
            BTreeMap::from([(adv_key.clone(), JsonValue::Bool(true))])
        } else {
            BTreeMap::from([(
                "nested".to_owned(),
                JsonValue::Object(BTreeMap::from([(adv_key.clone(), JsonValue::Bool(true))])),
            )])
        };
        let reply = node.dispatch(ServiceRequest {
            credential: cred.clone(),
            peer_uid: 1000,
            audience: "fplined".to_owned(),
            verb: "doctor.run".to_owned(),
            args,
            idempotency_key: None,
        });
        assert_eq!(
            reply.exit,
            ExitCode::Authorization,
            "adversarial key `{adv_key}` must exit Authorization (7)"
        );
        let line = reply.envelope.encode_line().expect("encode refusal");
        assert!(Envelope::decode_line(&line).is_ok());
        let parsed = json::parse(line.trim_ascii_end()).expect("parse refusal");
        assert_eq!(parsed.get("event").and_then(JsonValue::as_str), Some("refusal"));
        assert_eq!(
            parsed
                .get("refusal")
                .and_then(|r| r.get("code"))
                .and_then(JsonValue::as_str),
            Some("FPLINE-REF-307")
        );
        assert_ten_hard_false_flags(&parsed, adv_key);
        let na_str = String::from_utf8(
            json::encode(parsed.get("next_actions").expect("next_actions")).expect("encode na"),
        )
        .expect("utf8");
        assert!(
            !na_str.to_ascii_lowercase().contains(&adv_key.to_ascii_lowercase()),
            "next_actions leaked adversarial key `{adv_key}`: {na_str}"
        );
    }

    // 2. Malformed verb names on refusal/unknown paths MUST NOT panic fplined (no exit_no_envelope!).
    for bad_verb in ["not_dotted", "BAD.VERB", "ratebase.known-answer", ""] {
        let reply = node.dispatch(ServiceRequest {
            credential: cred.clone(),
            peer_uid: 1000,
            audience: "fplined".to_owned(),
            verb: bad_verb.to_owned(),
            args: BTreeMap::new(),
            idempotency_key: None,
        });
        let line = reply.envelope.encode_line().expect("valid refusal line");
        let parsed = json::parse(line.trim_ascii_end()).expect("parse");
        assert_ten_hard_false_flags(&parsed, bad_verb);
    }

    // 3. Sweep core M0 daemon verbs and verify every result/refusal carries exact 10 false flags.
    for verb in [
        "doctor.run",
        "world.show",
        "log.show",
        "anchor.show",
        "gate.list",
        "question.list",
        "open.list",
        "obligation.list",
        "filing.query",
        "tariff.search",
        "replay.bundle.show",
        "explain.id",
    ] {
        let reply = node.dispatch(ServiceRequest {
            credential: cred.clone(),
            peer_uid: 1000,
            audience: "fplined".to_owned(),
            verb: verb.to_owned(),
            args: BTreeMap::new(),
            idempotency_key: None,
        });
        let line = reply.envelope.encode_line().expect("encode verb line");
        assert!(Envelope::decode_line(&line).is_ok());
        let parsed = json::parse(line.trim_ascii_end()).expect("parse verb");
        assert_ten_hard_false_flags(&parsed, verb);
    }
}

#[test]
fn real_fplined_binary_refuses_adversarial_flag_key_over_unix_socket() {
    let dir = scratch_dir("bin");
    let sock = dir.join("s.sock");
    let owner_cred = dir.join("o.cred");

    let mut child = Command::new(env!("CARGO_BIN_EXE_fplined"))
        .args([
            "--role",
            "daemon",
            "--data-dir",
            dir.to_str().unwrap(),
            "--socket",
            sock.to_str().unwrap(),
            "--owner-credential-out",
            owner_cred.to_str().unwrap(),
            "--max-requests",
            "2",
        ])
        .spawn()
        .expect("spawn real fplined binary");

    for _ in 0..80 {
        if sock.exists() && owner_cred.is_file() {
            break;
        }
        thread::sleep(Duration::from_millis(25));
    }
    assert!(sock.exists() && owner_cred.is_file(), "fplined did not bind socket/credential");
    let cred_raw = fs::read(&owner_cred).expect("read owner cred");
    let cred_json = json::parse(&cred_raw).expect("parse owner cred json");
    let cred_id = cred_json
        .get("credential_id")
        .and_then(JsonValue::as_str)
        .expect("credential_id")
        .to_owned();
    let cred_token = cred_json
        .get("token")
        .and_then(JsonValue::as_str)
        .expect("token")
        .to_owned();
    let peer_uid = match cred_json.get("peer_uid") {
        Some(JsonValue::Number(n)) => n.parse::<u64>().expect("peer_uid u64"),
        other => panic!("unexpected peer_uid: {other:?}"),
    };

    let cf = CanonicalFlags::embedded();
    let adv_flag = cf.flags()[5].name.clone();

    let send_req = |verb: &str, args: BTreeMap<String, JsonValue>| -> JsonValue {
        let mut stream = UnixStream::connect(&sock).expect("connect fplined");
        let req = JsonValue::Object(BTreeMap::from([
            ("credential_id".to_owned(), JsonValue::string(&cred_id)),
            ("token".to_owned(), JsonValue::string(&cred_token)),
            ("peer_uid".to_owned(), JsonValue::unsigned(peer_uid)),
            ("audience".to_owned(), JsonValue::string("fplined")),
            ("verb".to_owned(), JsonValue::string(verb)),
            ("args".to_owned(), JsonValue::Object(args)),
            ("idempotency_key".to_owned(), JsonValue::Null),
        ]));
        let mut wire = json::encode(&req).expect("encode req");
        wire.push(b'\n');
        stream.write_all(&wire).expect("write req");
        stream.flush().expect("flush");
        let mut reader = BufReader::new(stream);
        let mut resp_line = String::new();
        reader.read_line(&mut resp_line).expect("read resp");
        json::parse(resp_line.trim_end().as_bytes()).expect("parse daemon response")
    };

    // Request 1: normal `doctor.run` over socket.
    let r1 = send_req("doctor.run", BTreeMap::new());
    assert_eq!(r1.get("exit"), Some(&JsonValue::unsigned(0)));
    let env1 = r1.get("envelope").expect("r1 envelope");
    assert_ten_hard_false_flags(env1, "fplined_socket_doctor");

    // Request 2: adversarial flag assertion over socket -> 307 FlagAssertion with 10 false flags!
    let r2 = send_req(
        "doctor.run",
        BTreeMap::from([(adv_flag.clone(), JsonValue::Bool(true))]),
    );
    assert_eq!(r2.get("exit"), Some(&JsonValue::unsigned(7)));
    let env2 = r2.get("envelope").expect("r2 envelope");
    assert_eq!(env2.get("event").and_then(JsonValue::as_str), Some("refusal"));
    assert_eq!(
        env2.get("refusal")
            .and_then(|r| r.get("code"))
            .and_then(JsonValue::as_str),
        Some("FPLINE-REF-307")
    );
    assert_ten_hard_false_flags(env2, "fplined_socket_307");

    let status = child.wait().expect("wait fplined");
    assert!(status.success(), "fplined must exit 0 after max_requests=2");
}
