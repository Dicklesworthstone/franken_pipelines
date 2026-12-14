//! BD-041. Exercise the actual capture writer, CAS, session gate and daemon dispatch.
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::time::{SystemTime, UNIX_EPOCH};

use fpline_core::{DeploymentId, Digest, Opid, WorldId};
use fpline_coupon::{DEFAULT_FIXTURE_BUDGET_BYTES, OracleCaptureRecord, OracleStore};
use fpline_envelope::{ExitCode, JsonValue};
use fpline_service::{
    CallerSurface, ProcessRole, ServiceNode, ServiceRequest, ServiceRoleCap, SessionCredential,
};

#[test]
fn verify_existing_pins_without_creating_or_disclosing_payloads() {
    let started_at = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("fpl-capture-{}-{started_at}", std::process::id()));
    fs::create_dir(&dir).expect("fresh test directory");
    let world = WorldId::ShadowOperator {
        deployment: DeploymentId::new("captures").unwrap(),
        opid: Opid::new(1).unwrap(),
    };
    let mut node = ServiceNode::open(ProcessRole::Daemon, &dir, world, [73; 32], None).unwrap();
    let op = node.sessions_mut().issue(
        "operator",
        BTreeSet::from([ServiceRoleCap::OperatorRead]),
        CallerSurface::InteractiveHuman,
        "fplined",
        501,
    );
    let public = node.sessions_mut().issue(
        "reader",
        BTreeSet::from([ServiceRoleCap::PublicRead]),
        CallerSurface::InteractiveHuman,
        "fplined",
        502,
    );
    let mut call = |credential: &SessionCredential, peer_uid, args| {
        node.dispatch(ServiceRequest {
            credential: credential.clone(),
            peer_uid,
            audience: "fplined".into(),
            verb: "oracle.verify".into(),
            args,
            idempotency_key: None,
        })
    };
    let root = dir.join("oracles");
    let active = BTreeMap::from([("oracle_id".to_owned(), JsonValue::string("OR-A"))]);
    assert_eq!(
        call(&public, 502, active.clone()).exit,
        ExitCode::Authorization
    );
    assert_eq!(
        call(&op, 501, active.clone())
            .envelope
            .refusal()
            .unwrap()
            .code(),
        614
    );
    assert!(!root.exists());
    for (key, value) in [
        ("oracle_id", JsonValue::string(" ")),
        ("oracle_version", JsonValue::string("1")),
        ("oracle_version", JsonValue::unsigned(0)),
        ("oracle_version", JsonValue::unsigned(1_u64 << 32)),
        ("expected_digest", JsonValue::string("invalid")),
        ("path", JsonValue::string("/tmp")),
    ] {
        let mut bad = active.clone();
        bad.insert(key.into(), value);
        assert_eq!(call(&op, 501, bad).exit, ExitCode::Usage, "{key}");
    }
    let mut store = OracleStore::open(&root, DEFAULT_FIXTURE_BUDGET_BYTES).unwrap();
    let draft = OracleCaptureRecord {
        oracle_id: "OR-A".into(),
        version: 1,
        source: "manufactured network".into(),
        retrieved_at: "2026-12-01T00:00:00Z".into(),
        publisher_version: "v1".into(),
        licence: "test".into(),
        inputs_digest: [0; 32],
        outputs_digest: [0; 32],
        command: "independent-sum --private-argument".into(),
        captured_by: "alice".into(),
        reviewer: "bob".into(),
        cohort_ids: vec![],
        cfr_edition: None,
        regulation_derived: false,
        bead_ref: None,
        erratum_reason: None,
        tombstoned_by_version: None,
        payload_bytes: 0,
    };
    let v1 = store
        .pin_oracle(draft.clone(), b"private-source-v1", b"101")
        .unwrap();
    let v2 = store
        .pin_oracle(
            OracleCaptureRecord {
                version: 2,
                bead_ref: Some("BD-041".into()),
                erratum_reason: Some("corrected input".into()),
                ..draft
            },
            b"private-source-v2",
            b"102",
        )
        .unwrap();
    assert_eq!(call(&op, 501, active.clone()).exit, ExitCode::Conflict);
    drop(store);

    let index = root.join("oracles.fpln");
    let before = fs::read(&index).unwrap();
    let result = call(&op, 501, active.clone());
    assert_eq!(result.exit, ExitCode::Ok, "{}", result.human);
    let data = result.envelope.data();
    assert_eq!(data["status"], JsonValue::string("active"));
    assert_eq!(data["oracle_version"], JsonValue::unsigned(2));
    assert_eq!(
        data["record_digest"],
        JsonValue::string(Digest::from_bytes(v2.record_digest()).to_hex())
    );
    assert_eq!(data["expected_digest_matched"], JsonValue::Bool(false));
    assert_eq!(data["input_bytes"], JsonValue::unsigned(17));
    assert_eq!(data["output_bytes"], JsonValue::unsigned(3));
    assert!(
        !String::from_utf8(result.envelope.encode_line().unwrap())
            .unwrap()
            .contains("private-")
    );
    assert!(!result.human.contains("private-"));
    let mut old = active.clone();
    let digest = Digest::from_bytes(v1.record_digest()).to_hex();
    old.insert("expected_digest".into(), JsonValue::string(&digest));
    assert_eq!(
        call(&op, 501, old.clone())
            .envelope
            .refusal()
            .unwrap()
            .code(),
        614
    );
    old.insert("oracle_version".into(), JsonValue::unsigned(1));
    let historical = call(&op, 501, old.clone());
    assert_eq!(historical.exit, ExitCode::Ok, "{}", historical.human);
    assert_eq!(
        historical.envelope.data()["status"],
        JsonValue::string("tombstoned")
    );
    assert_eq!(
        historical.envelope.data()["tombstoned_by_version"],
        JsonValue::unsigned(2)
    );
    assert_eq!(
        historical.envelope.data()["record_digest"],
        JsonValue::string(digest)
    );
    assert_eq!(
        historical.envelope.data()["expected_digest_matched"],
        JsonValue::Bool(true)
    );
    old.insert("oracle_version".into(), JsonValue::unsigned(3));
    assert_eq!(call(&op, 501, old).exit, ExitCode::DomainLaw);
    assert_eq!(before, fs::read(&index).unwrap());

    for payload in [b"private-source-v2".as_slice(), b"102"] {
        let file = fs::read_dir(root.join("chunks"))
            .unwrap()
            .map(|e| e.unwrap().path())
            .find(|p| fs::read(p).unwrap() == payload)
            .unwrap();
        let mut corrupt = payload.to_vec();
        corrupt[0] ^= 1;
        fs::write(&file, corrupt).unwrap();
        assert_eq!(
            call(&op, 501, active.clone())
                .envelope
                .refusal()
                .unwrap()
                .code(),
            614
        );
        fs::write(file, payload).unwrap();
        assert_eq!(call(&op, 501, active.clone()).exit, ExitCode::Ok);
    }
    fs::write(&index, &before[..before.len() - 1]).unwrap();
    assert_eq!(
        call(&op, 501, active).envelope.refusal().unwrap().code(),
        614
    );
    assert_eq!(fs::read(index).unwrap(), before[..before.len() - 1]);
}
