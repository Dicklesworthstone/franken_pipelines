//! Independent process, receipt and CAS checks for BD-963.
#![cfg(all(feature = "m0", unix))]
#![forbid(unsafe_code)]

use fpline_core::{Digest, hash::hash};
use fpline_envelope::{JsonValue, json};
use fpline_object::CasStore;
use std::{collections::BTreeSet, fs, path::Path, process::Command, time::SystemTime};

#[test]
fn authority_changes_between_enqueue_and_dispatch() {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap();
    let stamp = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap();
    let root =
        std::env::temp_dir().join(format!("bd963-{}-{}", std::process::id(), stamp.as_nanos()));
    fs::create_dir(&root).unwrap();
    let data = root.join("node");
    let log = root.join("dispatch.ndjson");
    let run = Command::new("bash")
        .arg(repo.join("tests/e2e/bd-963.sh"))
        .env("FPLINED_BIN", env!("CARGO_BIN_EXE_fplined"))
        .env("FPLINE_TESTLOG_OUT", &log)
        .env("FPLINE_BD963_ROOT", &data)
        .output()
        .expect("launch BD-963");
    let raw = fs::read(&log).expect("missing BD-963 log");
    let rows = fpline_formats::testlog::decode(&raw).expect("invalid FMT-TESTLOG-1");
    assert!(
        run.status.success(),
        "{:?} {log:?} {} {}",
        run.status.code(),
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
    for step in [
        "conflict",
        "dispatch.allow1",
        "dispatch.target",
        "dispatch.revoked",
        "stage.override",
        "dispatch.allow2",
        "dispatch.probe",
        "dispatch.redirect",
        "dispatch.retry",
        "dispatch.cooldown",
        "dispatch.backoff",
        "dispatch.challenge",
        "dispatch.robots",
        "dispatch.missing_key",
        "dispatch.restricted",
        "dispatch.cease",
        "dispatch.world",
        "stage.ebb",
        "stage.keyed",
        "stage.unresolved",
        "stage.extra",
        "dispatch.expired",
        "allow.revoke.allow",
        "run.end",
    ] {
        assert_eq!(
            rows.iter()
                .filter(|r| r.get("step").and_then(|v| v.as_str()) == Some(step)
                    && r.get("verdict").and_then(|v| v.as_str()) == Some("PASS"))
                .count(),
            1,
            "{step}"
        );
    }
    let cas = CasStore::open(data.join("cas")).unwrap();
    let mut admitted = BTreeSet::new();
    for entry in fs::read_dir(data.join("harvester/processed_outbox")).unwrap() {
        let bytes = fs::read(entry.unwrap().path()).unwrap();
        let envelope = json::parse(&bytes).unwrap();
        let body = envelope
            .get("payload_json")
            .and_then(JsonValue::as_str)
            .unwrap();
        assert_eq!(
            envelope.get("payload_blake3").unwrap(),
            &JsonValue::string(hash(body.as_bytes()).to_hex())
        );
        let payload = json::parse(body.as_bytes()).unwrap();
        let id = payload
            .get("request_id")
            .and_then(JsonValue::as_str)
            .unwrap();
        assert!(admitted.insert(id.to_owned()));
        let root = Digest::parse_hex(payload.get("cas_root").and_then(JsonValue::as_str).unwrap())
            .unwrap();
        let (_, bytes) = cas.get_verified(root).unwrap();
        assert_eq!(bytes, b"BD-963 isolated fixture\n");
    }
    assert_eq!(
        admitted,
        BTreeSet::from([
            "allow1".to_owned(),
            "allow2".to_owned(),
            "target".to_owned()
        ])
    );
}
