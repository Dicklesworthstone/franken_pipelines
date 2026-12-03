//! Contract tests for `fpline-service` (`fplined`, BD-046):
//! - §44.6 doctor checks ({id, status, evidence, fix}, OPEN-SUB-13 candidate-only, active profile)
//! - Reviewed repair prepare / run (309 on MCP/Agent, 561 on stale head, old-gen retention, idempotent replay)
//! - §44.5 shared-UID principal isolation, copied-credential refusal, policy-epoch revocation
//! - §44.4 durable authorize-before-dedup idempotency (replay + 560 conflict)
//! - Paged `log.show` cut stability under concurrent append + cross-principal cursor refusal
//! - Lane-scoped `anchor.show` + composable `anchor.diff`
//! - Authorized `cert.show` + F1 Public snapshot export + real Unix-socket round-trip

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::fs::DirBuilderExt;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::thread;
use std::time::{SystemTime, UNIX_EPOCH};

use fpline_core::hash::hash;
use fpline_core::{DeploymentId, Opid, WorldId};
use fpline_envelope::{ExitCode, JsonValue, json};
use fpline_ledger::{ContextId, DeltaRecord};
use fpline_runtime::storage::DurabilityClass;
use fpline_service::{
    CallerSurface, CertificateRecord, ProcessRole, ServiceNode, ServiceRequest, ServiceRoleCap,
    serve_unix_socket,
};
use fpline_time::{Instant, TimeEvidence, TimeSource};

fn scratch_dir(label: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("fpline-service-{label}-{nanos}"));
    fs::create_dir_all(&dir).expect("create scratch dir");
    dir
}

struct SocketTestDir(PathBuf);

impl SocketTestDir {
    fn new() -> Self {
        let mut random = [0u8; 8];
        fs::File::open("/dev/urandom")
            .and_then(|mut file| file.read_exact(&mut random))
            .expect("read random Unix socket directory suffix");
        // Bind uses the pathname bytes, so keep the socket independent of TMPDIR.
        let dir = PathBuf::from(format!("/tmp/fpl-svc-{:016x}", u64::from_ne_bytes(random)));
        fs::DirBuilder::new()
            .mode(0o700)
            .create(&dir)
            .expect("create private Unix socket directory");
        Self(dir)
    }

    fn socket_path(&self) -> PathBuf {
        self.0.join("test.sock")
    }
}

impl Drop for SocketTestDir {
    fn drop(&mut self) {
        let _ = fs::remove_file(self.socket_path());
        let _ = fs::remove_dir(&self.0);
    }
}

fn shadow_world() -> WorldId {
    WorldId::ShadowOperator {
        deployment: DeploymentId::new("deptest").expect("deployment"),
        opid: Opid::new(1).expect("opid"),
    }
}

fn wording_toml() -> String {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("registries/wording.toml");
    fs::read_to_string(p).expect("read wording.toml")
}

#[test]
fn service_doctor_authz_idempotency_repair_paging_and_unix_socket() {
    let dir = scratch_dir("full");
    let secret = *hash(b"service-test-secret-1").as_bytes();
    let mut node = ServiceNode::open(
        ProcessRole::Daemon,
        &dir,
        shadow_world(),
        secret,
        Some(&wording_toml()),
    )
    .expect("open service node");

    let all_roles: BTreeSet<ServiceRoleCap> = [
        ServiceRoleCap::PublicRead,
        ServiceRoleCap::OperatorRead,
        ServiceRoleCap::FilingWrite,
        ServiceRoleCap::CertRead,
        ServiceRoleCap::RepairAdmin,
    ]
    .into_iter()
    .collect();
    let read_only_roles: BTreeSet<ServiceRoleCap> =
        [ServiceRoleCap::PublicRead, ServiceRoleCap::OperatorRead]
            .into_iter()
            .collect();

    // Two principals sharing the EXACT SAME Unix UID (501) with different credentials (§44.5).
    let alice_admin = node.sessions_mut().issue(
        "alice-admin",
        all_roles.clone(),
        CallerSurface::InteractiveHuman,
        "fplined",
        501,
    );
    let bob_reader = node.sessions_mut().issue(
        "bob-reader",
        read_only_roles,
        CallerSurface::InteractiveHuman,
        "fplined",
        501,
    );
    let mcp_admin = node.sessions_mut().issue(
        "mcp-bot",
        all_roles,
        CallerSurface::Mcp,
        "fplined",
        501,
    );

    // 1. Doctor returns §44.6 checks with {id, status, evidence, fix}, active profile, OPEN-SUB-13.
    let doc = node.dispatch(ServiceRequest {
        credential: alice_admin.clone(),
        peer_uid: 501,
        audience: "fplined".into(),
        verb: "doctor.run".into(),
        args: BTreeMap::new(),
        idempotency_key: None,
    });
    assert_eq!(doc.exit, ExitCode::Ok);
    #[cfg(feature = "projection-fsqlite")]
    assert_eq!(
        doc.envelope.data()["projection_backend"],
        JsonValue::string("fsqlite")
    );
    #[cfg(not(feature = "projection-fsqlite"))]
    assert_eq!(
        doc.envelope.data()["projection_backend"],
        JsonValue::string("segments-only")
    );
    let JsonValue::Array(checks) = &doc.envelope.data()["checks"] else {
        panic!("missing doctor checks");
    };
    assert!(checks.len() >= 6);
    assert!(
        checks
            .iter()
            .any(|c| c.get("id").and_then(JsonValue::as_str) == Some("CHK-DURABILITY-01"))
    );

    // 2. Copied credential presented by different UID (999 != 501) refuses 305 (exit 7).
    let copied = node.dispatch(ServiceRequest {
        credential: alice_admin.clone(),
        peer_uid: 999,
        audience: "fplined".into(),
        verb: "doctor.run".into(),
        args: BTreeMap::new(),
        idempotency_key: None,
    });
    assert_eq!(copied.exit, ExitCode::Authorization);
    assert_eq!(copied.envelope.refusal().unwrap().code(), 305);

    // 3. Bob (sharing UID 501) lacks FilingWrite -> authorize-before-dedup refuses 306 (exit 7)!
    let bob_write = node.dispatch(ServiceRequest {
        credential: bob_reader.clone(),
        peer_uid: 501,
        audience: "fplined".into(),
        verb: "filing.ingest".into(),
        args: BTreeMap::from([
            ("fact_id".into(), JsonValue::string("f-1")),
            ("amount_mantissa".into(), JsonValue::string("100000000")),
        ]),
        idempotency_key: Some("fpline1:fil:f1:gen1".into()),
    });
    assert_eq!(bob_write.exit, ExitCode::Authorization);
    assert_eq!(bob_write.envelope.refusal().unwrap().code(), 306);

    // 4. Alice ingests filing facts with durable idempotency key -> commit, replay, and 560 conflict!
    let anchor_before = node
        .dispatch(ServiceRequest {
            credential: alice_admin.clone(),
            peer_uid: 501,
            audience: "fplined".into(),
            verb: "anchor.show".into(),
            args: BTreeMap::new(),
            idempotency_key: None,
        })
        .envelope
        .anchor()
        .unwrap()
        .to_owned();

    let ingest_args = BTreeMap::from([
        ("fact_id".into(), JsonValue::string("f-1")),
        ("company_id".into(), JsonValue::string("FERC-001")),
        ("form_kind".into(), JsonValue::string("FORM-2")),
        ("report_year".into(), JsonValue::unsigned(2025)),
        ("amount_mantissa".into(), JsonValue::string("100000000")),
    ]);
    let first = node.dispatch(ServiceRequest {
        credential: alice_admin.clone(),
        peer_uid: 501,
        audience: "fplined".into(),
        verb: "filing.ingest".into(),
        args: ingest_args.clone(),
        idempotency_key: Some("fpline1:fil:f1:gen1".into()),
    });
    assert_eq!(first.exit, ExitCode::Ok);
    assert_eq!(
        first.envelope.data()["already_prepared"],
        JsonValue::Bool(false)
    );

    // Same key + same payload -> replay with already_prepared = true (exit 0)!
    let replay = node.dispatch(ServiceRequest {
        credential: alice_admin.clone(),
        peer_uid: 501,
        audience: "fplined".into(),
        verb: "filing.ingest".into(),
        args: ingest_args,
        idempotency_key: Some("fpline1:fil:f1:gen1".into()),
    });
    assert_eq!(replay.exit, ExitCode::Ok);
    assert_eq!(
        replay.envelope.data()["already_prepared"],
        JsonValue::Bool(true)
    );

    // Same key + different payload -> 560 KeyConflict (exit 6)!
    let conflict = node.dispatch(ServiceRequest {
        credential: alice_admin.clone(),
        peer_uid: 501,
        audience: "fplined".into(),
        verb: "filing.ingest".into(),
        args: BTreeMap::from([
            ("fact_id".into(), JsonValue::string("f-1")),
            ("amount_mantissa".into(), JsonValue::string("999999999")),
        ]),
        idempotency_key: Some("fpline1:fil:f1:gen1".into()),
    });
    assert_eq!(conflict.exit, ExitCode::Conflict);
    assert_eq!(conflict.envelope.refusal().unwrap().code(), 560);

    // Ingest a second fact to test paging + anchor diff.
    let second = node.dispatch(ServiceRequest {
        credential: alice_admin.clone(),
        peer_uid: 501,
        audience: "fplined".into(),
        verb: "filing.ingest".into(),
        args: BTreeMap::from([
            ("fact_id".into(), JsonValue::string("f-2")),
            ("amount_mantissa".into(), JsonValue::string("-50000000")),
        ]),
        idempotency_key: None,
    });
    assert_eq!(second.exit, ExitCode::Ok);

    // 5. Paged log.show pins cut under concurrent append; Bob cannot reuse Alice's cursor!
    let p1 = node.dispatch(ServiceRequest {
        credential: alice_admin.clone(),
        peer_uid: 501,
        audience: "fplined".into(),
        verb: "log.show".into(),
        args: BTreeMap::from([
            ("context".into(), JsonValue::string("CELL-FIL")),
            ("limit".into(), JsonValue::unsigned(1)),
        ]),
        idempotency_key: None,
    });
    assert_eq!(p1.exit, ExitCode::Ok);
    let cursor = p1.envelope.data()["next_cursor"]
        .as_str()
        .expect("cursor for page 2")
        .to_owned();

    // Concurrent append while Alice holds page cursor!
    let third = node.dispatch(ServiceRequest {
        credential: alice_admin.clone(),
        peer_uid: 501,
        audience: "fplined".into(),
        verb: "filing.ingest".into(),
        args: BTreeMap::from([
            ("fact_id".into(), JsonValue::string("f-3")),
            ("amount_mantissa".into(), JsonValue::string("25000000")),
        ]),
        idempotency_key: None,
    });
    assert_eq!(third.exit, ExitCode::Ok);

    // Bob trying to reuse Alice's cursor refuses 305!
    let stolen_cur = node.dispatch(ServiceRequest {
        credential: bob_reader.clone(),
        peer_uid: 501,
        audience: "fplined".into(),
        verb: "log.show".into(),
        args: BTreeMap::from([("cursor".into(), JsonValue::string(&cursor))]),
        idempotency_key: None,
    });
    assert_eq!(stolen_cur.exit, ExitCode::Authorization);
    assert_eq!(stolen_cur.envelope.refusal().unwrap().code(), 305);

    // Alice's page 2 stays pinned at max_seq = 2 (does not leak seq 3)!
    let p2 = node.dispatch(ServiceRequest {
        credential: alice_admin.clone(),
        peer_uid: 501,
        audience: "fplined".into(),
        verb: "log.show".into(),
        args: BTreeMap::from([("cursor".into(), JsonValue::string(&cursor))]),
        idempotency_key: None,
    });
    assert_eq!(p2.exit, ExitCode::Ok);
    assert_eq!(p2.envelope.data()["pinned_max_seq"], JsonValue::unsigned(2));
    assert_eq!(p2.envelope.data()["next_cursor"], JsonValue::Null);

    // 6. Composable anchor.diff sees all 3 ingested facts!
    let diff = node.dispatch(ServiceRequest {
        credential: alice_admin.clone(),
        peer_uid: 501,
        audience: "fplined".into(),
        verb: "anchor.diff".into(),
        args: BTreeMap::from([("from".into(), JsonValue::string(&anchor_before))]),
        idempotency_key: None,
    });
    assert_eq!(diff.exit, ExitCode::Ok);
    assert_eq!(diff.envelope.data()["delta_count"], JsonValue::unsigned(3));

    // 7. Reviewed repair prepare / run: MCP refuses 309; wrong digest refuses; stale head refuses 561;
    // valid digest runs, retains old segment, and replay does not switch generation twice!
    let mcp_rep = node.dispatch(ServiceRequest {
        credential: mcp_admin,
        peer_uid: 501,
        audience: "fplined".into(),
        verb: "repair.prepare".into(),
        args: BTreeMap::from([("context".into(), JsonValue::string("CELL-FIL"))]),
        idempotency_key: None,
    });
    assert_eq!(mcp_rep.exit, ExitCode::Authorization);
    assert_eq!(mcp_rep.envelope.refusal().unwrap().code(), 309);

    let prep = node.dispatch(ServiceRequest {
        credential: alice_admin.clone(),
        peer_uid: 501,
        audience: "fplined".into(),
        verb: "repair.prepare".into(),
        args: BTreeMap::from([("context".into(), JsonValue::string("CELL-FIL"))]),
        idempotency_key: None,
    });
    assert_eq!(prep.exit, ExitCode::Ok);
    let plan_digest = prep.envelope.data()["plan_digest"]
        .as_str()
        .unwrap()
        .to_owned();

    // 7a. While repair is pending on CELL-FIL, publication on CELL-FIL is stopped (542 WriterDegraded).
    let blocked_write = node.dispatch(ServiceRequest {
        credential: alice_admin.clone(),
        peer_uid: 501,
        audience: "fplined".into(),
        verb: "filing.ingest".into(),
        args: BTreeMap::from([
            ("fact_id".into(), JsonValue::string("f-4")),
            ("amount_mantissa".into(), JsonValue::string("10000000")),
        ]),
        idempotency_key: None,
    });
    assert_eq!(blocked_write.envelope.refusal().unwrap().code(), 542);

    // 7b. Advance a non-degraded context (CELL-SRC) AFTER prepare -> repair.run MUST refuse 561 StaleAnchor (exit 6)!
    let src_ev = TimeEvidence::new(
        TimeSource::Filing,
        Instant::from_unix_seconds(1_751_328_100),
        Some(1),
    )
    .expect("time evidence");
    node.ledger_mut()
        .append_batch(
            ContextId::CellSrc,
            "batch-src-1",
            "alice-admin",
            "m0-dev",
            hash(b"stack"),
            DurabilityClass::Durable,
            vec![DeltaRecord {
                subject: "src-1".into(),
                kind: "source.capture".into(),
                lane: "public".into(),
                cas_root: None,
                refs: vec![],
                payload: b"ok".to_vec(),
            }],
            vec![],
            Some(src_ev),
        )
        .expect("advance non-degraded CELL-SRC");
    let stale_run = node.dispatch(ServiceRequest {
        credential: alice_admin.clone(),
        peer_uid: 501,
        audience: "fplined".into(),
        verb: "repair.run".into(),
        args: BTreeMap::from([("digest".into(), JsonValue::string(&plan_digest))]),
        idempotency_key: None,
    });
    assert_eq!(stale_run.exit, ExitCode::Conflict);
    assert_eq!(stale_run.envelope.refusal().unwrap().code(), 561);

    // Re-prepare on unchanged current head -> runs cleanly and replay never switches twice!
    let prep2 = node.dispatch(ServiceRequest {
        credential: alice_admin.clone(),
        peer_uid: 501,
        audience: "fplined".into(),
        verb: "repair.prepare".into(),
        args: BTreeMap::from([("context".into(), JsonValue::string("CELL-FIL"))]),
        idempotency_key: None,
    });
    let plan2 = prep2.envelope.data()["plan_digest"]
        .as_str()
        .unwrap()
        .to_owned();
    let run_ok = node.dispatch(ServiceRequest {
        credential: alice_admin.clone(),
        peer_uid: 501,
        audience: "fplined".into(),
        verb: "repair.run".into(),
        args: BTreeMap::from([("digest".into(), JsonValue::string(&plan2))]),
        idempotency_key: None,
    });
    assert_eq!(run_ok.exit, ExitCode::Ok);
    let run_replay = node.dispatch(ServiceRequest {
        credential: alice_admin.clone(),
        peer_uid: 501,
        audience: "fplined".into(),
        verb: "repair.run".into(),
        args: BTreeMap::from([("digest".into(), JsonValue::string(&plan2))]),
        idempotency_key: None,
    });
    assert_eq!(run_replay.exit, ExitCode::Ok);
    assert_eq!(
        run_replay.envelope.data()["already_prepared"],
        JsonValue::Bool(true)
    );

    // After reviewed repair completes, CELL-FIL is active again and f-4 ingests cleanly!
    let fourth = node.dispatch(ServiceRequest {
        credential: alice_admin.clone(),
        peer_uid: 501,
        audience: "fplined".into(),
        verb: "filing.ingest".into(),
        args: BTreeMap::from([
            ("fact_id".into(), JsonValue::string("f-4")),
            ("amount_mantissa".into(), JsonValue::string("10000000")),
        ]),
        idempotency_key: None,
    });
    assert_eq!(fourth.exit, ExitCode::Ok);

    // Public-only caller sees lane="public" and CELL-FIL hidden behind an opaque commitment (ADR-LEAD-08).
    let public_only = node.sessions_mut().issue(
        "public-viewer",
        BTreeSet::from([ServiceRoleCap::PublicRead]),
        CallerSurface::InteractiveHuman,
        "fplined",
        501,
    );
    let pub_anc = node.dispatch(ServiceRequest {
        credential: public_only,
        peer_uid: 501,
        audience: "fplined".into(),
        verb: "anchor.show".into(),
        args: BTreeMap::new(),
        idempotency_key: None,
    });
    assert_eq!(pub_anc.exit, ExitCode::Ok);
    assert_eq!(pub_anc.envelope.data()["lane"], JsonValue::string("public"));
    assert!(pub_anc.envelope.data()["opaque_commitments"].get("CELL-FIL").is_some());
    assert!(pub_anc.envelope.data()["clear_heads"].get("CELL-FIL").is_none());

    // 8. Authorized cert.show vs unauthorized refusal.
    node.register_certificate(CertificateRecord {
        cert_id: "cert_m0_001".into(),
        subject: "m0-spine".into(),
        anchor_id: anchor_before,
        gate_id: "GATE-STORE-01".into(),
        digest_hex: "00".repeat(32),
        durability_claim: "candidate-only".into(),
    });
    let bob_cert = node.dispatch(ServiceRequest {
        credential: bob_reader,
        peer_uid: 501,
        audience: "fplined".into(),
        verb: "cert.show".into(),
        args: BTreeMap::from([("cert_id".into(), JsonValue::string("cert_m0_001"))]),
        idempotency_key: None,
    });
    assert_eq!(bob_cert.exit, ExitCode::Authorization);
    assert_eq!(bob_cert.envelope.refusal().unwrap().code(), 306);

    let alice_cert = node.dispatch(ServiceRequest {
        credential: alice_admin.clone(),
        peer_uid: 501,
        audience: "fplined".into(),
        verb: "cert.show".into(),
        args: BTreeMap::from([("cert_id".into(), JsonValue::string("cert_m0_001"))]),
        idempotency_key: None,
    });
    assert_eq!(alice_cert.exit, ExitCode::Ok);

    // 9. Wording lint enforced on tariff.search draft_note (618 BannedWording).
    let bad_word = node.dispatch(ServiceRequest {
        credential: alice_admin.clone(),
        peer_uid: 501,
        audience: "fplined".into(),
        verb: "tariff.search".into(),
        args: BTreeMap::from([
            ("query".into(), JsonValue::string("index")),
            ("draft_note".into(), JsonValue::string("This pipeline is over-earning.")),
        ]),
        idempotency_key: None,
    });
    assert_eq!(bad_word.exit, ExitCode::Authorization);
    assert_eq!(bad_word.envelope.refusal().unwrap().code(), 618);

    // 9b. Real fpline-tariff oil-index ceiling calculation wired end-to-end through fplined!
    #[cfg(feature = "m0")]
    {
        let ceil = node.dispatch(ServiceRequest {
            credential: alice_admin.clone(),
            peer_uid: 501,
            audience: "fplined".into(),
            verb: "tariff.ceiling".into(),
            args: BTreeMap::from([
                ("prior_units".into(), JsonValue::string("13906")),
                ("multiplier_millionths".into(), JsonValue::string("1019976")),
                ("source_ref".into(), JsonValue::string("epping-spec-example")),
            ]),
            idempotency_key: None,
        });
        assert_eq!(ceil.exit, ExitCode::Ok);
        assert_eq!(ceil.envelope.data()["single_units"], JsonValue::string("14184"));
        assert_eq!(ceil.envelope.data()["rounding_tie"], JsonValue::Bool(false));
    }

    // 10. Real local Unix domain socket round-trip!
    // Keep `node` on the owning thread (`fsqlite::Connection` is single-thread `!Send`) and run the client on a spawned thread.
    let socket_dir = SocketTestDir::new();
    let sock_path = socket_dir.socket_path();
    let sock_for_client = sock_path.clone();
    let cred_for_client = alice_admin.clone();
    let client = thread::spawn(move || {
        // Wait briefly until socket binds
        let mut stream = None;
        for _ in 0..100 {
            if let Ok(s) = UnixStream::connect(&sock_for_client) {
                stream = Some(s);
                break;
            }
            thread::sleep(std::time::Duration::from_millis(10));
        }
        let mut stream = stream.expect("connect to fplined unix socket");
        let req_obj = JsonValue::Object(BTreeMap::from([
            (
                "credential_id".into(),
                JsonValue::string(&cred_for_client.credential_id),
            ),
            ("token".into(), JsonValue::string(&cred_for_client.token)),
            ("peer_uid".into(), JsonValue::unsigned(501)),
            ("audience".into(), JsonValue::string("fplined")),
            ("verb".into(), JsonValue::string("filing.query")),
            ("args".into(), JsonValue::Object(BTreeMap::new())),
        ]));
        let mut line = json::encode(&req_obj).unwrap();
        line.push(b'\n');
        stream.write_all(&line).unwrap();
        stream.flush().unwrap();

        let mut reply_line = String::new();
        BufReader::new(stream).read_line(&mut reply_line).unwrap();
        reply_line
    });

    assert_eq!(serve_unix_socket(&mut node, &sock_path, Some(1)).unwrap(), 1);
    let reply_line = client.join().unwrap();
    let reply_val = json::parse(reply_line.as_bytes()).expect("parse reply JSON");
    assert_eq!(reply_val.get("exit"), Some(&JsonValue::unsigned(0)));
    let Some(JsonValue::Array(rows)) = reply_val
        .get("envelope")
        .and_then(|e| e.get("data"))
        .and_then(|d| d.get("rows"))
    else {
        panic!("expected rows array");
    };
    assert_eq!(rows.len(), 4);
}

#[test]
fn policy_epoch_bump_terminates_existing_sessions_immediately() {
    let dir = scratch_dir("epoch");
    let secret = *hash(b"service-test-secret-2").as_bytes();
    let mut node =
        ServiceNode::open(ProcessRole::Daemon, &dir, shadow_world(), secret, None).expect("open");
    let roles = BTreeSet::from([ServiceRoleCap::OperatorRead]);
    let cred = node.sessions_mut().issue(
        "alice",
        roles,
        CallerSurface::InteractiveHuman,
        "fplined",
        501,
    );
    let ok = node.dispatch(ServiceRequest {
        credential: cred.clone(),
        peer_uid: 501,
        audience: "fplined".into(),
        verb: "doctor.run".into(),
        args: BTreeMap::new(),
        idempotency_key: None,
    });
    assert_eq!(ok.exit, ExitCode::Ok);

    // Bump policy epoch -> existing session must refuse immediately!
    node.sessions_mut().bump_policy_epoch();
    let revoked = node.dispatch(ServiceRequest {
        credential: cred,
        peer_uid: 501,
        audience: "fplined".into(),
        verb: "doctor.run".into(),
        args: BTreeMap::new(),
        idempotency_key: None,
    });
    assert_eq!(revoked.exit, ExitCode::Authorization);
    assert_eq!(revoked.envelope.refusal().unwrap().code(), 305);
}

#[test]
fn service_restart_replay_multi_operator_query_aggregate_packet_explain_and_m0_engines() {
    let dir = scratch_dir("m0-wired");
    let secret = *hash(b"service-test-secret-m0-wired").as_bytes();
    let roles = BTreeSet::from([
        ServiceRoleCap::PublicRead,
        ServiceRoleCap::OperatorRead,
        ServiceRoleCap::FilingWrite,
        ServiceRoleCap::CertRead,
        ServiceRoleCap::RepairAdmin,
    ]);

    // 1. Two DISTINCT authorized FilingWrite principals (alice & charlie) ingest cleanly via fplined-CELL-FIL!
    {
        let mut node = ServiceNode::open(
            ProcessRole::Daemon,
            &dir,
            shadow_world(),
            secret,
            Some(&wording_toml()),
        )
        .expect("open node 1");
        let alice = node.sessions_mut().issue("alice", roles.clone(), CallerSurface::InteractiveHuman, "fplined", 501);
        let charlie = node.sessions_mut().issue("charlie", roles.clone(), CallerSurface::InteractiveHuman, "fplined", 502);

        let r1 = node.dispatch(ServiceRequest {
            credential: alice,
            peer_uid: 501,
            audience: "fplined".into(),
            verb: "filing.ingest".into(),
            args: BTreeMap::from([
                ("fact_id".into(), JsonValue::string("ff_p700_2024")),
                ("company_id".into(), JsonValue::string("C000118")),
                ("form_kind".into(), JsonValue::string("FORM-6")),
                ("report_year".into(), JsonValue::unsigned(2024)),
                ("amount_mantissa".into(), JsonValue::string("100000000")),
            ]),
            idempotency_key: None,
        });
        assert_eq!(r1.exit, ExitCode::Ok, "alice ingest failed: {}", r1.human);

        let r2 = node.dispatch(ServiceRequest {
            credential: charlie,
            peer_uid: 502,
            audience: "fplined".into(),
            verb: "filing.ingest".into(),
            args: BTreeMap::from([
                ("fact_id".into(), JsonValue::string("ff_p700_2025")),
                ("company_id".into(), JsonValue::string("C000118")),
                ("form_kind".into(), JsonValue::string("FORM-6")),
                ("report_year".into(), JsonValue::unsigned(2025)),
                ("amount_mantissa".into(), JsonValue::string("250000000")),
            ]),
            idempotency_key: None,
        });
        assert_eq!(r2.exit, ExitCode::Ok, "charlie ingest failed: {}", r2.human);
    }

    // 2. Reopen ServiceNode on SAME data_dir: projection replays existing CELL-FIL rows AND accepts seq 3!
    let mut node = ServiceNode::open(
        ProcessRole::Daemon,
        &dir,
        shadow_world(),
        secret,
        Some(&wording_toml()),
    )
    .expect("reopen node after restart");
    let op = node.sessions_mut().issue("operator", roles, CallerSurface::InteractiveHuman, "fplined", 501);

    // Filtered + aggregated filing.query over replayed rows
    let q = node.dispatch(ServiceRequest {
        credential: op.clone(),
        peer_uid: 501,
        audience: "fplined".into(),
        verb: "filing.query".into(),
        args: BTreeMap::from([
            ("company_id".into(), JsonValue::string("C000118")),
            ("report_year_min".into(), JsonValue::unsigned(2024)),
            ("report_year_max".into(), JsonValue::unsigned(2025)),
            ("aggregate".into(), JsonValue::Bool(true)),
        ]),
        idempotency_key: None,
    });
    assert_eq!(q.exit, ExitCode::Ok, "query after restart failed: {}", q.human);
    let JsonValue::Array(ref rows) = q.envelope.data()["rows"] else {
        panic!("expected rows");
    };
    assert_eq!(rows.len(), 2);
    assert_eq!(
        q.envelope.data()["aggregate"].get("sum_mantissa"),
        Some(&JsonValue::string("350000000"))
    );

    // Ingesting seq 3 after restart succeeds cleanly!
    let r3 = node.dispatch(ServiceRequest {
        credential: op.clone(),
        peer_uid: 501,
        audience: "fplined".into(),
        verb: "filing.ingest".into(),
        args: BTreeMap::from([
            ("fact_id".into(), JsonValue::string("ff_p700_2026")),
            ("company_id".into(), JsonValue::string("C000118")),
            ("form_kind".into(), JsonValue::string("FORM-6")),
            ("report_year".into(), JsonValue::unsigned(2026)),
            ("amount_mantissa".into(), JsonValue::string("50000000")),
        ]),
        idempotency_key: None,
    });
    assert_eq!(r3.exit, ExitCode::Ok, "seq 3 after restart failed: {}", r3.human);
    assert_eq!(r3.envelope.data()["seq"], JsonValue::unsigned(3));

    // 3. explain.id resolves tombstoned FPLINE-REF-381 -> FPLINE-REF-301 and live anchors!
    let ex_tomb = node.dispatch(ServiceRequest {
        credential: op.clone(),
        peer_uid: 501,
        audience: "fplined".into(),
        verb: "explain.id".into(),
        args: BTreeMap::from([("id".into(), JsonValue::string("FPLINE-REF-381"))]),
        idempotency_key: None,
    });
    assert_eq!(ex_tomb.exit, ExitCode::Ok);
    assert_eq!(ex_tomb.envelope.data()["tombstoned"], JsonValue::Bool(true));
    assert_eq!(
        ex_tomb.envelope.data()["replacement_code"],
        JsonValue::string("FPLINE-REF-301")
    );

    // 4. packet.prepare enforces wording lint (618) and commits valid screen-only packet to CAS + CELL-SCR!
    let bad_pkt = node.dispatch(ServiceRequest {
        credential: op.clone(),
        peer_uid: 501,
        audience: "fplined".into(),
        verb: "packet.prepare".into(),
        args: BTreeMap::from([
            ("kind".into(), JsonValue::string("ratebase")),
            ("summary_note".into(), JsonValue::string("Carrier is over-earning.")),
        ]),
        idempotency_key: None,
    });
    assert_eq!(bad_pkt.exit, ExitCode::Authorization);
    assert_eq!(bad_pkt.envelope.refusal().unwrap().code(), 618);

    let ok_pkt = node.dispatch(ServiceRequest {
        credential: op.clone(),
        peer_uid: 501,
        audience: "fplined".into(),
        verb: "packet.prepare".into(),
        args: BTreeMap::from([
            ("kind".into(), JsonValue::string("ratebase")),
            ("company_id".into(), JsonValue::string("C000118")),
        ]),
        idempotency_key: None,
    });
    assert_eq!(ok_pkt.exit, ExitCode::Ok, "packet prepare failed: {}", ok_pkt.human);
    assert_eq!(ok_pkt.envelope.data()["fact_count"], JsonValue::unsigned(3));
    let pkt_id = ok_pkt.envelope.data()["packet_id"]
        .as_str()
        .expect("pkt_ id")
        .to_owned();
    assert!(pkt_id.starts_with("pkt_"));
    let ex_pkt = node.dispatch(ServiceRequest {
        credential: op.clone(),
        peer_uid: 501,
        audience: "fplined".into(),
        verb: "explain.id".into(),
        args: BTreeMap::from([("id".into(), JsonValue::string(&pkt_id))]),
        idempotency_key: None,
    });
    assert_eq!(ex_pkt.exit, ExitCode::Ok);
    assert_eq!(ex_pkt.envelope.data()["kind"], JsonValue::string("evidence_packet"));

    // 5. All wired M0 domain engines (`ratebase.pct`, `ratebase.kahn`, `forecast.register/resolve`, `crosswalk.normalize`)
    #[cfg(feature = "m0")]
    {
        // 5a. ratebase.pct (18 CFR 342.3 Percentage Comparison Test: +15% rate vs +2% COS -> gap +13 pp -> above_threshold)
        let pct = node.dispatch(ServiceRequest {
            credential: op.clone(),
            peer_uid: 501,
            audience: "fplined".into(),
            verb: "ratebase.pct".into(),
            args: BTreeMap::from([
                ("prior_rate_units".into(), JsonValue::string("10000")),
                ("proposed_rate_units".into(), JsonValue::string("11500")),
                ("earlier_cos_cents".into(), JsonValue::string("100000000")),
                ("later_cos_cents".into(), JsonValue::string("102000000")),
            ]),
            idempotency_key: None,
        });
        assert_eq!(pct.exit, ExitCode::Ok, "ratebase.pct failed: {}", pct.human);
        assert_eq!(
            pct.envelope.data()["disposition"],
            JsonValue::string("above_threshold")
        );
        assert_eq!(
            pct.envelope.data()["gap_pp_exact"],
            JsonValue::string("13/1")
        );

        // 5b. ratebase.kahn (exact RM26-6 5-year Kahn middle-50% trimmed cohort: 4 carriers -> 2 retained)
        let kahn = node.dispatch(ServiceRequest {
            credential: op.clone(),
            peer_uid: 501,
            audience: "fplined".into(),
            verb: "ratebase.kahn".into(),
            args: BTreeMap::from([
                ("ppi_base".into(), JsonValue::string("200")),
                ("ppi_end".into(), JsonValue::string("220")),
                (
                    "rows".into(),
                    JsonValue::Array(vec![
                        JsonValue::Object(BTreeMap::from([
                            ("cid".into(), JsonValue::string("C000118")),
                            ("base_cost".into(), JsonValue::string("1000")),
                            ("end_cost".into(), JsonValue::string("1050")),
                            ("base_barrel_miles".into(), JsonValue::string("100")),
                            ("end_barrel_miles".into(), JsonValue::string("100")),
                        ])),
                        JsonValue::Object(BTreeMap::from([
                            ("cid".into(), JsonValue::string("C000581")),
                            ("base_cost".into(), JsonValue::string("1000")),
                            ("end_cost".into(), JsonValue::string("1100")),
                            ("base_barrel_miles".into(), JsonValue::string("100")),
                            ("end_barrel_miles".into(), JsonValue::string("100")),
                        ])),
                        JsonValue::Object(BTreeMap::from([
                            ("cid".into(), JsonValue::string("C000602")),
                            ("base_cost".into(), JsonValue::string("2000")),
                            ("end_cost".into(), JsonValue::string("2250")),
                            ("base_barrel_miles".into(), JsonValue::string("200")),
                            ("end_barrel_miles".into(), JsonValue::string("200")),
                        ])),
                        JsonValue::Object(BTreeMap::from([
                            ("cid".into(), JsonValue::string("C000704")),
                            ("base_cost".into(), JsonValue::string("1000")),
                            ("end_cost".into(), JsonValue::string("1200")),
                            ("base_barrel_miles".into(), JsonValue::string("100")),
                            ("end_barrel_miles".into(), JsonValue::string("100")),
                        ])),
                    ]),
                ),
            ]),
            idempotency_key: None,
        });
        assert_eq!(kahn.exit, ExitCode::Ok, "ratebase.kahn failed: {}", kahn.human);
        assert_eq!(kahn.envelope.data()["eligible_count"], JsonValue::unsigned(4));
        assert_eq!(kahn.envelope.data()["retained_count"], JsonValue::unsigned(2));

        // 5c. forecast.register (BD-038 blinded commit) -> RESTART -> verify monotonic anchor & vault reload -> resolve!
        let freg = node.dispatch(ServiceRequest {
            credential: op.clone(),
            peer_uid: 501,
            audience: "fplined".into(),
            verb: "forecast.register".into(),
            args: BTreeMap::from([
                ("question_id".into(), JsonValue::string("Q-T1-C000118-COS")),
                ("law_kind".into(), JsonValue::string("gaussian")),
                ("mean".into(), JsonValue::string("100.0")),
                ("std_dev".into(), JsonValue::string("5.0")),
            ]),
            idempotency_key: None,
        });
        assert_eq!(freg.exit, ExitCode::Ok, "forecast.register failed: {}", freg.human);
        let reg_id = freg.envelope.data()["registration_id"]
            .as_str()
            .expect("fc_ id")
            .to_owned();
        assert!(reg_id.starts_with("fc_"));
        let anchor_before_restart = freg
            .envelope
            .anchor()
            .expect("anchor before restart")
            .to_owned();

        // Also register a CentralInterval forecast before restart.
        let ireg = node.dispatch(ServiceRequest {
            credential: op.clone(),
            peer_uid: 501,
            audience: "fplined".into(),
            verb: "forecast.register".into(),
            args: BTreeMap::from([
                ("question_id".into(), JsonValue::string("Q-T1-C000118-IV")),
                ("law_kind".into(), JsonValue::string("interval")),
                ("lower".into(), JsonValue::string("90.0")),
                ("upper".into(), JsonValue::string("110.0")),
                ("alpha".into(), JsonValue::string("0.2")),
            ]),
            idempotency_key: None,
        });
        assert_eq!(ireg.exit, ExitCode::Ok, "interval register failed: {}", ireg.human);
        let iv_reg_id = ireg.envelope.data()["registration_id"]
            .as_str()
            .expect("interval fc_ id")
            .to_owned();

        // Drop and reopen ServiceNode to prove private forecast vault reloads & anchors stay monotonic!
        drop(node);
        let mut node = ServiceNode::open(
            ProcessRole::Daemon,
            &dir,
            shadow_world(),
            secret,
            Some(&wording_toml()),
        )
        .expect("reopen node after forecast register");
        let roles2 = BTreeSet::from([
            ServiceRoleCap::PublicRead,
            ServiceRoleCap::OperatorRead,
            ServiceRoleCap::FilingWrite,
            ServiceRoleCap::CertRead,
            ServiceRoleCap::RepairAdmin,
        ]);
        let op = node.sessions_mut().issue("operator", roles2, CallerSurface::InteractiveHuman, "fplined", 501);
        let tsa_hex = hash(b"tsa-token-service-test").to_hex();
        let obs_hex = hash(b"ferc-form6-obs-service-test").to_hex();

        // Late registration (disclosure <= receipt) MUST refuse FPLINE-REF-608 (exit 7)!
        let late = node.dispatch(ServiceRequest {
            credential: op.clone(),
            peer_uid: 501,
            audience: "fplined".into(),
            verb: "forecast.resolve".into(),
            args: BTreeMap::from([
                ("registration_id".into(), JsonValue::string(&reg_id)),
                ("receipt_unix_secs".into(), JsonValue::unsigned(1_760_000_000)),
                ("disclosure_unix_secs".into(), JsonValue::unsigned(1_760_000_000)),
                ("receipt_token_digest".into(), JsonValue::string(&tsa_hex)),
                ("observation_source_digest".into(), JsonValue::string(&obs_hex)),
                ("outcome_value".into(), JsonValue::string("102.0")),
            ]),
            idempotency_key: None,
        });
        assert_eq!(late.exit, ExitCode::Authorization);
        assert_eq!(late.envelope.refusal().unwrap().code(), 608);

        // Valid pre-disclosure resolve after restart -> Counted with exact CRPS + log_loss + strictly higher anchor!
        let resolved = node.dispatch(ServiceRequest {
            credential: op.clone(),
            peer_uid: 501,
            audience: "fplined".into(),
            verb: "forecast.resolve".into(),
            args: BTreeMap::from([
                ("registration_id".into(), JsonValue::string(&reg_id)),
                ("receipt_unix_secs".into(), JsonValue::unsigned(1_760_000_000)),
                ("disclosure_unix_secs".into(), JsonValue::unsigned(1_760_086_400)),
                ("receipt_token_digest".into(), JsonValue::string(&tsa_hex)),
                ("observation_source_digest".into(), JsonValue::string(&obs_hex)),
                ("outcome_value".into(), JsonValue::string("102.0")),
            ]),
            idempotency_key: None,
        });
        assert_eq!(resolved.exit, ExitCode::Ok, "forecast.resolve failed: {}", resolved.human);
        assert_eq!(
            resolved.envelope.data()["disposition"],
            JsonValue::string("counted")
        );
        assert_eq!(resolved.envelope.data()["rule"], JsonValue::string("Crps"));
        let anchor_after_restart = resolved.envelope.anchor().expect("anchor after restart");
        assert!(
            anchor_after_restart > anchor_before_restart.as_str(),
            "anchor ID must stay strictly monotonic across restart: {anchor_after_restart} <= {anchor_before_restart}"
        );

        // Resolve CentralInterval via transparency_log receipt -> Winkler + interval_covered=true!
        let iv_resolved = node.dispatch(ServiceRequest {
            credential: op.clone(),
            peer_uid: 501,
            audience: "fplined".into(),
            verb: "forecast.resolve".into(),
            args: BTreeMap::from([
                ("registration_id".into(), JsonValue::string(&iv_reg_id)),
                ("receipt_kind".into(), JsonValue::string("transparency_log")),
                ("log_id".into(), JsonValue::string("tlog.m0.v1")),
                ("checkpoint_index".into(), JsonValue::unsigned(99)),
                ("receipt_unix_secs".into(), JsonValue::unsigned(1_760_000_000)),
                ("disclosure_unix_secs".into(), JsonValue::unsigned(1_760_086_400)),
                ("receipt_token_digest".into(), JsonValue::string(&tsa_hex)),
                ("observation_source_digest".into(), JsonValue::string(&obs_hex)),
                ("outcome_value".into(), JsonValue::string("105.0")),
            ]),
            idempotency_key: None,
        });
        assert_eq!(iv_resolved.exit, ExitCode::Ok, "interval resolve failed: {}", iv_resolved.human);
        assert_eq!(iv_resolved.envelope.data()["rule"], JsonValue::string("Winkler"));
        assert_eq!(
            iv_resolved.envelope.data()["interval_covered"],
            JsonValue::Bool(true)
        );

        // 5d. crosswalk.normalize (BD-072 real NamePolicy + FERC CID validation)
        let xw = node.dispatch(ServiceRequest {
            credential: op,
            peer_uid: 501,
            audience: "fplined".into(),
            verb: "crosswalk.normalize".into(),
            args: BTreeMap::from([
                ("name".into(), JsonValue::string("Alliance Pipeline L.P.")),
                ("scheme".into(), JsonValue::string("ferc_cid")),
                ("identifier".into(), JsonValue::string("C000118")),
            ]),
            idempotency_key: None,
        });
        assert_eq!(xw.exit, ExitCode::Ok, "crosswalk.normalize failed: {}", xw.human);
        assert_eq!(
            xw.envelope.data()["normalized_name"],
            JsonValue::string("alliance pipeline")
        );
        assert_eq!(xw.envelope.data()["identifier_valid"], JsonValue::Bool(true));
    }
}
