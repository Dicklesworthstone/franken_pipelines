//! BD-046: the real transport binds kernel identity and the service audience.
//! These exercise the actual Unix socket handler, not a caller-selected UID
//! passed directly to `ServiceNode::dispatch`.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::Shutdown;
use std::os::unix::fs::{DirBuilderExt, MetadataExt};
use std::os::unix::net::UnixStream;
use std::thread;
use std::time::Duration;

use fpline_core::{DeploymentId, Opid, WorldId};
use fpline_envelope::{Envelope, ExitCode, JsonValue, json, validate_ndjson};
use fpline_ledger::ContextId;
use fpline_runtime::unix_peer::current_process_uid;
use fpline_service::{
    CallerSurface, ProcessRole, ServiceNode, ServiceRoleCap, SessionCredential,
    handle_connection,
};

fn node() -> (ServiceNode, u32) {
    let mut random = [0u8; 8];
    fs::File::open("/dev/urandom")
        .and_then(|mut file| file.read_exact(&mut random))
        .unwrap();
    let path = std::env::temp_dir().join(format!(
        "fpline-socket-identity-{}-{:016x}",
        std::process::id(),
        u64::from_ne_bytes(random),
    ));
    fs::DirBuilder::new().mode(0o700).create(&path).unwrap();
    // A newly created directory is an independent effective-UID witness for
    // this fixture. Production identity never comes from a data directory.
    let uid = fs::metadata(&path).unwrap().uid();
    assert_eq!(current_process_uid().unwrap(), uid);
    let world = WorldId::ShadowOperator {
        deployment: DeploymentId::new("socketidentity").unwrap(),
        opid: Opid::new(1).unwrap(),
    };
    (ServiceNode::open(ProcessRole::Daemon, &path, world, [43; 32], None).unwrap(), uid)
}

fn credential(node: &mut ServiceNode, uid: u32, audience: &str) -> SessionCredential {
    node.sessions_mut().issue(
        "socket-reader",
        BTreeSet::from([ServiceRoleCap::OperatorRead, ServiceRoleCap::FilingWrite]),
        CallerSurface::InteractiveHuman,
        audience,
        uid,
    )
}

fn request(credential: &SessionCredential, verb: &str) -> BTreeMap<String, JsonValue> {
    BTreeMap::from([
        ("credential_id".into(), JsonValue::string(&credential.credential_id)),
        ("token".into(), JsonValue::string(&credential.token)),
        ("verb".into(), JsonValue::string(verb)),
        ("args".into(), JsonValue::Object(BTreeMap::new())),
    ])
}

fn exchange(node: &mut ServiceNode, request: BTreeMap<String, JsonValue>) -> (ExitCode, Envelope) {
    let (server, mut client) = UnixStream::pair().unwrap();
    client.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    client.set_write_timeout(Some(Duration::from_secs(5))).unwrap();
    let client_thread = thread::spawn(move || {
        let mut bytes = json::encode(&JsonValue::Object(request)).unwrap();
        bytes.push(b'\n');
        client.write_all(&bytes).unwrap();
        client.shutdown(Shutdown::Write).unwrap();
        let mut reader = BufReader::new(client);
        let mut reply = String::new();
        reader.read_line(&mut reply).unwrap();
        assert!(reply.ends_with('\n'));
        let mut extra = Vec::new();
        reader.read_to_end(&mut extra).unwrap();
        assert!(extra.is_empty(), "exactly one terminal wire reply");
        reply
    });
    let handled = handle_connection(node, server);
    let reply = client_thread.join().unwrap();
    handled.expect("serve one authenticated transport request");
    let wire = json::parse(reply.as_bytes()).unwrap();
    let exit = match wire.get("exit").unwrap() {
        JsonValue::Number(exit) => ExitCode::try_from(exit.parse::<u8>().unwrap()).unwrap(),
        _ => panic!("missing numeric exit"),
    };
    let mut envelope_bytes = json::encode(wire.get("envelope").unwrap()).unwrap();
    envelope_bytes.push(b'\n');
    validate_ndjson(&envelope_bytes).unwrap();
    (exit, Envelope::from_value(wire.get("envelope").unwrap().clone()).unwrap())
}

fn assert_auth_refusal(exit: ExitCode, envelope: &Envelope) {
    assert_eq!(exit, ExitCode::Authorization);
    assert_eq!(envelope.refusal().unwrap().code(), 305);
    assert_eq!(envelope.anchor(), None);
    assert_eq!(envelope.data(), &BTreeMap::from([
        ("untrusted".into(), JsonValue::Array(Vec::new())),
    ]));
    assert!(envelope.next_actions().is_empty());
}

#[test]
fn forged_wire_uid_cannot_redeem_a_different_users_credential_or_append() {
    let (mut node, uid) = node();
    let other_uid = uid ^ 1;
    let copied = credential(&mut node, other_uid, "fplined");
    let context = ContextId::parse("CELL-FIL").unwrap();
    let before = node.ledger().head(context);
    for verb in ["doctor.run", "filing.ingest"] {
        let mut req = request(&copied, verb);
        req.insert("peer_uid".into(), JsonValue::unsigned(u64::from(other_uid)));
        req.insert("audience".into(), JsonValue::string("fplined"));
        let (exit, envelope) = exchange(&mut node, req);
        assert_auth_refusal(exit, &envelope);
        assert_eq!(node.ledger().head(context), before);
    }
}

#[test]
fn true_peer_identity_is_used_when_legacy_uid_is_omitted_or_null_and_mismatch_refuses() {
    let (mut node, uid) = node();
    let authorized = credential(&mut node, uid, "fplined");
    for claimed_uid in [None, Some(JsonValue::Null), Some(JsonValue::unsigned(u64::from(uid)))] {
        let mut req = request(&authorized, "doctor.run");
        if let Some(claimed_uid) = claimed_uid {
            req.insert("peer_uid".into(), claimed_uid);
        }
        let (exit, envelope) = exchange(&mut node, req);
        assert_eq!(exit, ExitCode::Ok);
        assert!(envelope.refusal().is_none());
        assert!(matches!(envelope.data().get("checks"), Some(JsonValue::Array(checks)) if !checks.is_empty()));
    }
    // Fail-closed: an explicitly conflicting wire peer_uid must refuse 305 WorldMismatch.
    let mut forged = request(&authorized, "doctor.run");
    forged.insert("peer_uid".into(), JsonValue::unsigned(u64::from(uid ^ 1)));
    let (exit, envelope) = exchange(&mut node, forged);
    assert_auth_refusal(exit, &envelope);
}

#[test]
fn caller_audience_cannot_retarget_a_credential_to_this_service() {
    let (mut node, uid) = node();
    let foreign = credential(&mut node, uid, "other-service");
    for supplied_audience in [None, Some("fplined"), Some("other-service")] {
        let mut req = request(&foreign, "doctor.run");
        if let Some(audience) = supplied_audience {
            req.insert("audience".into(), JsonValue::string(audience));
        }
        let (exit, envelope) = exchange(&mut node, req);
        assert_auth_refusal(exit, &envelope);
    }
    let authorized = credential(&mut node, uid, "fplined");
    let mut req = request(&authorized, "doctor.run");
    req.insert("audience".into(), JsonValue::string("other-service"));
    let (exit, envelope) = exchange(&mut node, req);
    assert_auth_refusal(exit, &envelope);
}

#[test]
fn malformed_legacy_identity_fields_refuse_without_dispatch() {
    let (mut node, uid) = node();
    let authorized = credential(&mut node, uid, "fplined");
    let context = ContextId::parse("CELL-FIL").unwrap();
    let before = node.ledger().head(context);
    for (field, value) in [
        ("peer_uid", JsonValue::string("501")),
        ("peer_uid", JsonValue::unsigned(u64::from(u32::MAX) + 1)),
        ("audience", JsonValue::Bool(true)),
    ] {
        let mut req = request(&authorized, "filing.ingest");
        req.insert(field.into(), value);
        let (exit, envelope) = exchange(&mut node, req);
        assert_eq!(exit, ExitCode::Usage);
        assert_eq!(envelope.refusal().unwrap().code(), 201);
        assert_eq!(node.ledger().head(context), before);
    }
}
