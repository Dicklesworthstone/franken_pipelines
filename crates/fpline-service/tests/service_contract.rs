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
use std::net::Shutdown;
use std::os::unix::fs::DirBuilderExt;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use fpline_core::hash::hash;
use fpline_core::{DeploymentId, Opid, WorldId};
use fpline_envelope::{ExitCode, JsonValue, json};
use fpline_ledger::{ContextId, DeltaRecord, LedgerStore};
use fpline_runtime::storage::DurabilityClass;
use fpline_service::{
    CallerSurface, CertificateRecord, ProcessRole, ServiceNode, ServiceRequest, ServiceRoleCap,
    serve_unix_socket, serve_unix_socket_with_timeout,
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

#[cfg(feature = "m0")]
fn screen_key(family: &str, cid: &str, subject: &str, year: u64) -> String {
    format!("fpline1:{}:{family}:{cid}:{subject}:FY{year}:g0", shadow_world())
}

#[cfg(feature = "m0")]
fn raw_ror_args(cid: &str, year: u64) -> BTreeMap<String, JsonValue> {
    BTreeMap::from([
        ("recipe".into(), JsonValue::string("ror_interval")),
        ("company_id".into(), JsonValue::string(cid)),
        ("year".into(), JsonValue::unsigned(year)),
        ("operating_income_cents".into(), JsonValue::string("10000")),
        ("net_utility_plant_cents".into(), JsonValue::string("120000")),
        ("adit_cents".into(), JsonValue::string("20000")),
        ("cwip_cents".into(), JsonValue::string("25000")),
    ])
}

#[cfg(feature = "m0")]
fn ror_selector_args(cid: &str, year: u64) -> BTreeMap<String, JsonValue> {
    BTreeMap::from([
        ("recipe".into(), JsonValue::string("ror_interval")),
        ("company_id".into(), JsonValue::string(cid)),
        ("year".into(), JsonValue::unsigned(year)),
        ("vintage".into(), JsonValue::string("latest-at-cut")),
    ])
}

#[cfg(feature = "m0")]
fn kahn_screen_args(cid: &str, year: u64) -> BTreeMap<String, JsonValue> {
    BTreeMap::from([
        ("recipe".into(), JsonValue::string("kahn")),
        ("company_id".into(), JsonValue::string(cid)),
        ("year".into(), JsonValue::unsigned(year)),
        ("ppi_base".into(), JsonValue::string("1")),
        ("ppi_end".into(), JsonValue::string("1")),
        ("rows".into(), JsonValue::Array(vec![JsonValue::Object(BTreeMap::from([
            ("cid".into(), JsonValue::string(cid)),
            ("base_cost".into(), JsonValue::string("100")),
            ("end_cost".into(), JsonValue::string("3200")),
            ("base_barrel_miles".into(), JsonValue::string("1000")),
            ("end_barrel_miles".into(), JsonValue::string("1000")),
        ]))])),
    ])
}

fn wording_toml() -> String {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("registries/wording.toml");
    fs::read_to_string(p).expect("read wording.toml")
}

#[test]
fn refusal_guidance_uses_verified_roles_and_preserves_wait_reasons() {
    let dir = scratch_dir("refusal-guidance");
    let mut node = ServiceNode::open(
        ProcessRole::Daemon, &dir, shadow_world(), *hash(b"guidance").as_bytes(), Some(&wording_toml()),
    ).unwrap();
    let credential = node.sessions_mut().issue(
        "write-only", BTreeSet::from([ServiceRoleCap::FilingWrite]),
        CallerSurface::InteractiveHuman, "fplined", 501,
    );
    let mut request = ServiceRequest {
        credential, peer_uid: 501, audience: "fplined".into(), verb: "filing.get".into(),
        args: BTreeMap::new(), idempotency_key: None,
    };
    let no_role = node.dispatch(request.clone());
    assert_eq!(no_role.exit, ExitCode::Authorization);
    assert_eq!(no_role.envelope.refusal().unwrap().fix()[0].reason_code(), Some("FPLINE-REF-306"));
    assert!(no_role.human.ends_with("Disposition await_outcome (FPLINE-REF-306)"));
    assert!(!no_role.human.contains("fpline "));

    request.verb = "missing.read".into();
    let no_read = node.dispatch(request.clone());
    assert!(no_read.human.ends_with("Disposition terminal (FPLINE-REF-201)"));
    assert!(!no_read.human.contains("fpline "));

    let flags = fpline_registry::canonical::CanonicalFlags::embedded();
    let flag = &flags.flags()[0].name;
    request.args.insert(flag.clone(), JsonValue::Bool(true));
    let protected = node.dispatch(request.clone());
    assert!(protected.human.ends_with("Disposition terminal (FPLINE-REF-307)"));
    assert!(!protected.human.contains(flag) && !protected.human.contains("fpline "));

    request.peer_uid = 502;
    let denied = node.dispatch(request);
    assert!(denied.human.ends_with("Disposition await_outcome (FPLINE-REF-305)"));
    assert!(denied.envelope.next_actions().is_empty() && denied.envelope.anchor().is_none());
    assert!(!denied.human.contains(flag) && !denied.human.contains("fpline "));

    // A handler using the shared error constructor cannot assume PublicRead.
    for public in [false, true] {
        let mut roles = BTreeSet::from([ServiceRoleCap::OperatorRead]);
        if public { roles.insert(ServiceRoleCap::PublicRead); }
        let credential = node.sessions_mut().issue("ops", roles, CallerSurface::InteractiveHuman, "fplined", 501);
        let invalid = node.dispatch(ServiceRequest {
            credential, peer_uid: 501, audience: "fplined".into(), verb: "doctor.run".into(),
            args: BTreeMap::from([("rebuild_projections".into(), JsonValue::string("invalid"))]),
            idempotency_key: None,
        });
        assert_eq!(invalid.exit, ExitCode::Usage);
        let fixes = invalid.envelope.refusal().unwrap().fix();
        assert_eq!(invalid.envelope.next_actions(), fixes);
        if public {
            assert_eq!(fixes[0].verb_id(), Some("explain.id"));
            assert!(invalid.human.ends_with("\nFix\nfpline explain --id FPLINE-REF-201"));
        } else {
            assert!(fixes.is_empty());
            assert!(invalid.human.ends_with("Disposition terminal (FPLINE-REF-201)"));
        }
    }
}

#[test]
fn public_export_requires_operator_and_preserves_foreign_files() {
    let dir = scratch_dir("f1-refuse");
    let mut node = ServiceNode::open(
        ProcessRole::Daemon, &dir, shadow_world(), *hash(b"f1-refuse").as_bytes(), Some(&wording_toml()),
    ).unwrap();
    let path = dir.join("public-snapshot.json");
    let export = |node: &mut ServiceNode, cap| {
        let credential = node.sessions_mut().issue(
            "export-test", BTreeSet::from([cap]), CallerSurface::InteractiveHuman, "fplined", 501,
        );
        node.dispatch(ServiceRequest {
            credential, peer_uid: 501, audience: "fplined".into(),
            verb: "snapshot.export_public".into(), args: BTreeMap::new(), idempotency_key: None,
        })
    };
    let denied = export(&mut node, ServiceRoleCap::PublicRead);
    assert_eq!(denied.exit, ExitCode::Authorization);
    assert!(!path.exists());
    let first = export(&mut node, ServiceRoleCap::OperatorRead);
    assert_eq!(first.exit, ExitCode::Ok);
    let bytes = fs::read(&path).unwrap();
    assert_eq!(first.envelope.data()["snapshot_blake3"], JsonValue::string(hash(&bytes).to_hex()));
    let mut unexpected = json::parse(&bytes).unwrap();
    let JsonValue::Object(fields) = &mut unexpected else { panic!("snapshot must be an object") };
    fields.insert("rows".into(), JsonValue::string("private-canary"));
    let foreign = json::encode(&unexpected).unwrap();
    fs::write(&path, &foreign).unwrap();
    let failed = export(&mut node, ServiceRoleCap::OperatorRead);
    assert_eq!(failed.exit, ExitCode::Degraded);
    assert_eq!(failed.envelope.refusal().unwrap().code(), 542);
    assert!(!String::from_utf8_lossy(&failed.envelope.encode_line().unwrap()).contains("private-canary"));
    assert_eq!(fs::read(&path).unwrap(), foreign);
}

#[test]
fn doctor_uses_the_open_writer_device_and_refuses_to_identify_a_replacement() {
    use std::os::unix::fs::MetadataExt;
    let dir = scratch_dir("doctor-device");
    let mut node = ServiceNode::open(
        ProcessRole::Daemon, &dir, shadow_world(), *hash(b"doctor-device").as_bytes(), Some(&wording_toml()),
    ).unwrap();
    let credential = node.sessions_mut().issue(
        "operator", BTreeSet::from([ServiceRoleCap::OperatorRead]),
        CallerSurface::InteractiveHuman, "fplined", 501,
    );
    let ledger = dir.join("ledger");
    let device = fs::metadata(&ledger).unwrap().dev();
    let digest = node.ledger().backend_manifest_digest().to_hex();
    let mut other = node.ledger().backend_manifest().clone();
    other.filesystem_label = "other-device".into();
    let check = |node: &mut ServiceNode, pinned: bool| {
        let doc = node.dispatch(ServiceRequest {
            credential: credential.clone(), peer_uid: 501, audience: "fplined".into(),
            verb: "doctor.run".into(), args: BTreeMap::new(), idempotency_key: None,
        });
        assert_eq!(doc.exit, ExitCode::Ok);
        let data = doc.envelope.data();
        let manifest = &data["backend_manifest"];
        assert_eq!(manifest.get("digest"), Some(&JsonValue::string(&digest)));
        assert_ne!(manifest.get("digest"), Some(&JsonValue::string(other.digest().to_hex())));
        let expected = if pinned { JsonValue::unsigned(device) } else { JsonValue::Null };
        assert_eq!(manifest.get("device"), Some(&expected));
        assert_eq!(manifest.get("deployment_support"), Some(&JsonValue::string("unsupported")));
        assert_eq!(manifest.get("reference_host"), Some(&JsonValue::Null));
        let JsonValue::Array(checks) = &data["checks"] else { panic!("missing doctor checks") };
        let row = checks.iter().find(|c| c.get("id").and_then(JsonValue::as_str) == Some("CHK-DURABILITY-01")).unwrap();
        assert_eq!(row.get("status").and_then(JsonValue::as_str), Some(if pinned { "warn" } else { "fail" }));
        let evidence = row.get("evidence").unwrap().as_str().unwrap();
        assert!(evidence.contains(&digest));
        assert_eq!(evidence.contains("device=unverified"), !pinned);
        let support = checks.iter()
            .find(|c| c.get("id").and_then(JsonValue::as_str) == Some("CHK-DEPLOYMENT-SUPPORT"))
            .expect("independent deployment support decision");
        assert_eq!(support.get("status").and_then(JsonValue::as_str), Some("fail"));
        let detail = support.get("evidence").unwrap().as_str().unwrap();
        assert!(detail.contains("support=unsupported"));
        assert!(detail.contains("reason=m0_rehearsal_cannot_close_m1_gate"));
        assert!(detail.contains(&digest));
    };
    check(&mut node, true);
    let lock = ledger.join(".ledger.lock");
    let held = ledger.join("held.lock");
    fs::rename(&lock, &held).unwrap();
    fs::File::create_new(&lock).unwrap();
    check(&mut node, false);
    fs::rename(&lock, ledger.join("replacement.lock")).unwrap();
    fs::rename(&held, &lock).unwrap();
    check(&mut node, true);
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
    let page_cut = p1.envelope.anchor().expect("published log cut");
    let cursor = p1.envelope.data()["next_cursor"]
        .as_str()
        .expect("cursor for page 2")
        .to_owned();
    assert!(cursor.starts_with("cur_fpline-page1."));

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

    assert_ne!(third.envelope.anchor(), Some(page_cut));
    // BD-034: three commits moved the anchor. The deployment is still the same world.
    let oriented = node.dispatch(ServiceRequest {
        credential: alice_admin.clone(), peer_uid: 501, audience: "fplined".into(),
        verb: "world.show".into(), idempotency_key: None, args: BTreeMap::new(),
    });
    assert_eq!(oriented.exit, ExitCode::Ok);
    assert_ne!(oriented.envelope.anchor(), Some(anchor_before.as_str()));
    assert_eq!(oriented.envelope.data()["world"], JsonValue::string(shadow_world().to_string()));
    let replay = node.dispatch(ServiceRequest {
        credential: alice_admin.clone(), peer_uid: 501, audience: "fplined".into(),
        verb: "log.show".into(), idempotency_key: None,
        args: BTreeMap::from([
            ("as_of".into(), JsonValue::string(page_cut)),
            ("context".into(), JsonValue::string("CELL-FIL")),
            ("limit".into(), JsonValue::unsigned(1)),
        ]),
    });
    assert_eq!(replay.envelope.encode_line().unwrap(), p1.envelope.encode_line().unwrap());
    let heads = node.ledger().all_heads();
    let question = |id| ServiceRequest {
        credential: alice_admin.clone(), peer_uid: 501, audience: "fplined".into(),
        verb: "question.run".into(), idempotency_key: None,
        args: BTreeMap::from([
            ("question_id".into(), JsonValue::string(id)),
            ("as_of".into(), JsonValue::string(page_cut)),
        ]),
    };
    let mut record = question("Q-RATES-07");
    record.args.insert("year".into(), JsonValue::unsigned(2024));
    let answer = node.dispatch(record);
    assert_eq!(answer.exit, ExitCode::Ok, "{}", answer.human);
    assert_eq!(answer.envelope.anchor(), Some(page_cut));
    let JsonValue::Array(steps) = &answer.envelope.data()["steps"] else { panic!() };
    assert_eq!(steps.len(), 1);
    let log = steps[0].get("envelope").unwrap();
    assert_eq!(log.get("anchor").and_then(JsonValue::as_str), Some(page_cut));
    assert_eq!(log.get("data").unwrap().get("context"), Some(&JsonValue::string("CELL-SCR")));
    let stop = &answer.envelope.data()["next_action"];
    assert_eq!(stop.get("verb").unwrap().as_str(), Some("ratebase.screen.register"));
    if cfg!(feature = "m0") {
        let [action] = answer.envelope.next_actions() else { panic!("one record action required") };
        assert_eq!(action.anchor(), Some(page_cut));
        assert_eq!(action.args()["expect_anchor"], JsonValue::string(page_cut));
        assert_eq!(action.args()["as_of"], JsonValue::string(page_cut));
        assert_eq!(action.args()["year"], JsonValue::unsigned(2024));
        assert_eq!(action.disposition(), fpline_envelope::Disposition::CallerSubmit);
        assert_eq!(action.verb_id(), Some("ratebase.screen.register"));
        let fpline_envelope::ActionKey::Spec(key) = action.key() else { panic!("expected unclaimed key spec") };
        assert!(key.bind(&shadow_world()).unwrap().to_string().ends_with(":rsc:C000118:ror_interval:FY2024:g0"));
        let JsonValue::Object(typed) = action.to_value() else { panic!() };
        for (k, v) in typed { assert_eq!(stop.get(&k), Some(&v), "{k}"); }
    } else {
        assert!(answer.envelope.next_actions().is_empty());
        assert_eq!(stop.get("disposition").unwrap().as_str(), Some("await_outcome"));
    }
    // Doctor reports current health only. Never present it as historical health.
    let mixed = node.dispatch(question("Q-AGENT-01"));
    assert_eq!(mixed.envelope.refusal().unwrap().code(), 561);
    assert!(!mixed.envelope.data().contains_key("steps"));
    assert_eq!(node.ledger().all_heads(), heads);
    for (value, code) in [
        (JsonValue::unsigned(3), 201),
        (JsonValue::string("anc_1"), 201),
        (JsonValue::string("anc_9999999999999999"), 561),
    ] {
        let refused = node.dispatch(ServiceRequest {
            credential: alice_admin.clone(), peer_uid: 501, audience: "fplined".into(),
            verb: "log.show".into(), idempotency_key: None,
            args: BTreeMap::from([("as_of".into(), value)]),
        });
        assert_eq!(refused.envelope.refusal().unwrap().code(), code);
    }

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
    assert!(stolen_cur.human.ends_with("\nFix\nfpline log show"));
    let restart = stolen_cur.envelope.next_actions();
    assert_eq!(restart.len(), 1);
    assert_eq!(restart[0].verb_id(), Some("log.show"));
    assert!(restart[0].args().is_empty());
    assert_eq!(restart[0].anchor(), third.envelope.anchor());
    let rejected = stolen_cur.envelope.encode_line().unwrap();
    assert!(!String::from_utf8_lossy(&rejected).contains(&cursor));

    let mut damaged = cursor.clone();
    // Flip exactly one MAC bit while keeping the token syntactically valid.
    let nibble = damaged.pop().unwrap().to_digit(16).unwrap();
    damaged.push(char::from_digit(nibble ^ 1, 16).unwrap());
    for args in [
        BTreeMap::from([("cursor".into(), JsonValue::string(damaged))]),
        BTreeMap::from([("cursor".into(), JsonValue::string(&cursor)), ("as_of".into(), JsonValue::string(third.envelope.anchor().unwrap()))]),
        BTreeMap::from([("cursor".into(), JsonValue::string(&cursor)), ("context".into(), JsonValue::string("CELL-DEC"))]),
        BTreeMap::from([("cursor".into(), JsonValue::unsigned(1))]),
        BTreeMap::from([("cursor".into(), JsonValue::string("cur_000000000001"))]),
    ] {
        let reply = node.dispatch(ServiceRequest {
            credential: alice_admin.clone(), peer_uid: 501, audience: "fplined".into(),
            verb: "log.show".into(), args, idempotency_key: None,
        });
        assert_eq!(reply.exit, ExitCode::Authorization);
        assert_eq!(reply.envelope.encode_line().unwrap(), rejected);
    }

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
    assert_eq!(p2.envelope.anchor(), Some(page_cut));
    assert_eq!(p2.envelope.data()["pinned_max_seq"], JsonValue::unsigned(2));
    assert_eq!(p2.envelope.data()["next_cursor"], JsonValue::Null);
    let repeated = node.dispatch(ServiceRequest {
        credential: alice_admin.clone(), peer_uid: 501, audience: "fplined".into(),
        verb: "log.show".into(), idempotency_key: None,
        args: BTreeMap::from([
            ("cursor".into(), JsonValue::string(&cursor)), ("context".into(), JsonValue::string("CELL-FIL")),
            ("as_of".into(), JsonValue::string(page_cut)),
            ("limit".into(), JsonValue::unsigned(100)),
        ]),
    });
    assert_eq!(repeated.envelope.encode_line().unwrap(), p2.envelope.encode_line().unwrap());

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

    let nokey_rep = node.dispatch(ServiceRequest {
        credential: alice_admin.clone(),
        peer_uid: 501,
        audience: "fplined".into(),
        verb: "repair.prepare".into(),
        args: BTreeMap::from([("context".into(), JsonValue::string("CELL-FIL"))]),
        idempotency_key: None,
    });
    assert_eq!(nokey_rep.exit, ExitCode::Usage);
    assert_eq!(nokey_rep.envelope.refusal().unwrap().code(), 201);

    let badfam_rep = node.dispatch(ServiceRequest {
        credential: alice_admin.clone(),
        peer_uid: 501,
        audience: "fplined".into(),
        verb: "repair.prepare".into(),
        args: BTreeMap::from([("context".into(), JsonValue::string("CELL-FIL"))]),
        idempotency_key: Some("fpline1:sho.deptest.1:repair:CELL-FIL:p1:NT:g0".into()),
    });
    assert_eq!(badfam_rep.exit, ExitCode::Usage);
    assert_eq!(badfam_rep.envelope.refusal().unwrap().code(), 201);

    let prep = node.dispatch(ServiceRequest {
        credential: alice_admin.clone(),
        peer_uid: 501,
        audience: "fplined".into(),
        verb: "repair.prepare".into(),
        args: BTreeMap::from([("context".into(), JsonValue::string("CELL-FIL"))]),
        idempotency_key: Some("fpline1:sho.deptest.1:rep:CELL-FIL:p1:NT:g0".into()),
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
        idempotency_key: Some("fpline1:sho.deptest.1:rep:CELL-FIL:r1:NT:g0".into()),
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
        idempotency_key: Some("fpline1:sho.deptest.1:rep:CELL-FIL:p2:NT:g0".into()),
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
        idempotency_key: Some("fpline1:sho.deptest.1:rep:CELL-FIL:r2:NT:g0".into()),
    });
    assert_eq!(run_ok.exit, ExitCode::Ok);
    let run_replay = node.dispatch(ServiceRequest {
        credential: alice_admin.clone(),
        peer_uid: 501,
        audience: "fplined".into(),
        verb: "repair.run".into(),
        args: BTreeMap::from([("digest".into(), JsonValue::string(&plan2))]),
        idempotency_key: Some("fpline1:sho.deptest.1:rep:CELL-FIL:r2:NT:g0".into()),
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

    // 9b. Caller numbers cannot bypass retained movement and notice evidence.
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
        assert_eq!(ceil.exit, ExitCode::Usage);
        assert_eq!(ceil.envelope.refusal().unwrap().code(), 201);
        assert!(!ceil.envelope.data().contains_key("ceiling"));
        assert!(!ceil.envelope.data().contains_key("calculation_digest"));
    }

    // 10. Real local Unix domain socket round-trip with kernel-verified OS peer credentials!
    // Keep `node` on the owning thread (`fsqlite::Connection` is single-thread `!Send`) and run the client on a spawned thread.
    let real_uid = fpline_runtime::current_euid().expect("query real process euid");
    let sock_cred = node.sessions_mut().issue(
        "alice-sock",
        BTreeSet::from([ServiceRoleCap::OperatorRead, ServiceRoleCap::PublicRead]),
        CallerSurface::InteractiveHuman,
        "fplined",
        real_uid,
    );
    let socket_dir = SocketTestDir::new();
    let sock_path = socket_dir.socket_path();
    let sock_for_client = sock_path.clone();
    let cred_for_client = sock_cred.clone();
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
            ("peer_uid".into(), JsonValue::unsigned(u64::from(real_uid))),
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

        // Spoofed wire peer_uid MUST be rejected by kernel SO_PEERCRED / getpeereid (305 WorldMismatch)!
        let mut spoof_stream = UnixStream::connect(&sock_for_client).expect("connect spoof socket");
        let spoof_uid = real_uid.wrapping_add(1);
        let spoof_obj = JsonValue::Object(BTreeMap::from([
            ("credential_id".into(), JsonValue::string(&cred_for_client.credential_id)),
            ("token".into(), JsonValue::string(&cred_for_client.token)),
            ("peer_uid".into(), JsonValue::unsigned(u64::from(spoof_uid))),
            ("audience".into(), JsonValue::string("fplined")),
            ("verb".into(), JsonValue::string("filing.query")),
            ("args".into(), JsonValue::Object(BTreeMap::new())),
        ]));
        let mut sline = json::encode(&spoof_obj).unwrap();
        sline.push(b'\n');
        spoof_stream.write_all(&sline).unwrap();
        spoof_stream.flush().unwrap();
        let mut spoof_reply = String::new();
        BufReader::new(spoof_stream).read_line(&mut spoof_reply).unwrap();
        (reply_line, spoof_reply)
    });

    assert_eq!(serve_unix_socket(&mut node, &sock_path, Some(2)).unwrap(), 2);
    let (reply_line, spoof_reply) = client.join().unwrap();
    let spoof_val = json::parse(spoof_reply.as_bytes()).expect("parse spoof reply JSON");
    assert_eq!(spoof_val.get("exit"), Some(&JsonValue::unsigned(ExitCode::Authorization as u64)));
    assert_eq!(
        spoof_val.get("envelope").and_then(|e| e.get("refusal")).and_then(|r| r.get("code")),
        Some(&JsonValue::string("FPLINE-REF-305"))
    );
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
fn log_cursor_requires_the_same_roles_epoch_and_retained_position() {
    let dir = scratch_dir("log-scope");
    let open = || ServiceNode::open(ProcessRole::Daemon, &dir, shadow_world(), [43; 32], None).unwrap();
    let mut node = open();
    let roles = BTreeSet::from([ServiceRoleCap::OperatorRead, ServiceRoleCap::FilingWrite]);
    let issue = |node: &mut ServiceNode, caps| {
        node.sessions_mut().issue("reader", caps, CallerSurface::InteractiveHuman, "fplined", 501)
    };
    let session = issue(&mut node, roles.clone());
    let read = |credential, args| ServiceRequest {
        credential, peer_uid: 501, audience: "fplined".into(),
        verb: "log.show".into(), args, idempotency_key: None,
    };
    for id in ["ff_scope_a", "ff_scope_b"] {
        let reply = node.dispatch(ServiceRequest {
            verb: "filing.ingest".into(), ..read(session.clone(), BTreeMap::from([
                ("fact_id".into(), JsonValue::string(id)),
                ("amount_mantissa".into(), JsonValue::string("100")),
            ]))
        });
        assert_eq!(reply.exit, ExitCode::Ok, "{}", reply.human);
    }
    let first = node.dispatch(read(session, BTreeMap::from([("limit".into(), JsonValue::unsigned(1))])));
    let cursor = first.envelope.data()["next_cursor"].as_str().unwrap();
    let resume = |node: &mut ServiceNode, caps| {
        let current = issue(node, caps);
        node.dispatch(read(current, BTreeMap::from([("cursor".into(), JsonValue::string(cursor))])))
    };
    assert_eq!(resume(&mut node, roles.clone()).exit, ExitCode::Ok);
    let denied = |reply: fpline_service::ServiceReply| {
        assert_eq!(reply.exit, ExitCode::Authorization);
        assert_eq!(reply.envelope.refusal().unwrap().code(), 305);
        assert!(reply.human.ends_with("\nFix\nfpline log show"));
        assert_eq!(reply.envelope.data(), &BTreeMap::from([
            ("untrusted".into(), JsonValue::Array(Vec::new())),
        ]));
    };
    denied(resume(&mut node, BTreeSet::from([ServiceRoleCap::OperatorRead])));
    node.sessions_mut().bump_policy_epoch();
    denied(resume(&mut node, roles.clone()));
    drop(node);
    denied(resume(&mut open(), roles));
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

    // 4. Packet prose is linted (618), and raw amounts cannot create a source-backed ROR screen.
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

    #[cfg(feature = "m0")]
    {
        // Caller-supplied amounts and legacy scalar rows cannot establish an ROR
        // population. Source-backed packet success and explain.id are exercised
        // with admitted filing evidence in filing_ror.rs.
        let before = node.ledger().head(ContextId::CellScr).seq;
        let screen = node.dispatch(ServiceRequest {
            credential: op.clone(),
            peer_uid: 501,
            audience: "fplined".into(),
            verb: "ratebase.screen.register".into(),
            args: raw_ror_args("C000118", 2026),
            idempotency_key: Some(screen_key("rsc", "C000118", "ror_interval", 2026)),
        });
        assert_eq!(screen.exit, ExitCode::Usage);
        assert_eq!(screen.envelope.refusal().unwrap().code(), 201);
        assert!(!screen.envelope.data().contains_key("screen_id"));
        assert_eq!(node.ledger().head(ContextId::CellScr).seq, before);
    }

    // 5. All wired M0 domain engines (`ratebase.pct`, `ratebase.kahn`, `forecast.register/resolve`, `crosswalk.normalize`)
    #[cfg(feature = "m0")]
    {
        // 5a. PCT recovers legal rates and Page700 filings from retained owner
        // declarations. Caller-supplied arithmetic cannot manufacture evidence.
        let pct_head = node.ledger().head(ContextId::CellScr);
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
        assert_eq!(pct.exit, ExitCode::Usage);
        assert_eq!(pct.envelope.refusal().unwrap().code(), 201);
        assert!(!pct.envelope.data().contains_key("disposition"));
        assert!(!pct.envelope.data().contains_key("gap_pp_exact"));
        assert!(!pct.envelope.data().contains_key("screen_id"));
        assert_eq!(node.ledger().head(ContextId::CellScr), pct_head);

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
        let target_start = 1_767_225_600_u64; // 2026-01-01T00:00:00Z
        let freg = node.dispatch(ServiceRequest {
            credential: op.clone(),
            peer_uid: 501,
            audience: "fplined".into(),
            verb: "forecast.register".into(),
            args: BTreeMap::from([
                ("question_id".into(), JsonValue::string("Q-T1-C000118-COS")),
                ("respondent_id".into(), JsonValue::string("C000118")),
                ("target_start_unix_secs".into(), JsonValue::unsigned(target_start)),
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
        let reg_commit_hex = freg.envelope.data()["commitment_digest"]
            .as_str()
            .expect("commitment_digest")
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
                ("respondent_id".into(), JsonValue::string("C000118")),
                ("target_start_unix_secs".into(), JsonValue::unsigned(target_start)),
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
        let iv_commit_hex = ireg.envelope.data()["commitment_digest"]
            .as_str()
            .expect("interval commitment_digest")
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
        let trust_hex = hash(b"rfc3161-trust-anchor-service-test").to_hex();
        let obs_hex = hash(b"ferc-form6-obs-service-test").to_hex();
        let encode_hex = |bytes: &[u8]| -> String {
            let mut s = String::with_capacity(bytes.len() * 2);
            for b in bytes {
                use std::fmt::Write as _;
                let _ = write!(&mut s, "{b:02x}");
            }
            s
        };
        let reg_proof_bytes = format!("RFC3161-TSTINFO:{reg_commit_hex}").into_bytes();
        let reg_proof_hex = encode_hex(&reg_proof_bytes);
        let reg_token_hex = hash(&reg_proof_bytes).to_hex();

        let iv_proof_bytes = format!("TLOG-CP99:{iv_commit_hex}").into_bytes();
        let iv_proof_hex = encode_hex(&iv_proof_bytes);
        let iv_token_hex = hash(&iv_proof_bytes).to_hex();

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
                ("trust_anchor_digest".into(), JsonValue::string(&trust_hex)),
                ("proof_hex".into(), JsonValue::string(&reg_proof_hex)),
                ("receipt_token_digest".into(), JsonValue::string(&reg_token_hex)),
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
                ("disclosure_unix_secs".into(), JsonValue::unsigned(1_776_470_400)),
                ("trust_anchor_digest".into(), JsonValue::string(&trust_hex)),
                ("proof_hex".into(), JsonValue::string(&reg_proof_hex)),
                ("receipt_token_digest".into(), JsonValue::string(&reg_token_hex)),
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
                ("disclosure_unix_secs".into(), JsonValue::unsigned(1_776_470_400)),
                ("trust_anchor_digest".into(), JsonValue::string(&trust_hex)),
                ("proof_hex".into(), JsonValue::string(&iv_proof_hex)),
                ("receipt_token_digest".into(), JsonValue::string(&iv_token_hex)),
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

#[test]
fn hardening_locks_socket_framing_timeouts_idempotency_recovery_walls_and_legacy_upgrade() {
    let dir = scratch_dir("hardening");
    let secret = *hash(b"service-hardening-secret").as_bytes();
    let full_roles = BTreeSet::from([
        ServiceRoleCap::PublicRead,
        ServiceRoleCap::OperatorRead,
        ServiceRoleCap::FilingWrite,
        ServiceRoleCap::CertRead,
        ServiceRoleCap::RepairAdmin,
    ]);
    let analyst_roles = BTreeSet::from([
        ServiceRoleCap::PublicRead,
        ServiceRoleCap::OperatorRead,
        ServiceRoleCap::FilingWrite,
    ]);

    let mut node = ServiceNode::open(
        ProcessRole::Daemon,
        &dir,
        shadow_world(),
        secret,
        Some(&wording_toml()),
    )
    .expect("open primary node");

    // 1. Exclusive OS lock fences a second ServiceNode::open on the SAME data_dir!
    assert!(
        ServiceNode::open(ProcessRole::Daemon, &dir, shadow_world(), secret, None).is_err(),
        "second concurrent ServiceNode on same data_dir must fail closed"
    );

    let alice = node.sessions_mut().issue(
        "alice",
        analyst_roles.clone(),
        CallerSurface::InteractiveHuman,
        "fplined",
        501,
    );
    let bob = node.sessions_mut().issue(
        "bob",
        analyst_roles,
        CallerSurface::InteractiveHuman,
        "fplined",
        502,
    );
    let admin = node.sessions_mut().issue(
        "admin",
        full_roles.clone(),
        CallerSurface::InteractiveHuman,
        "fplined",
        503,
    );

    // 2. Socket hardening: (a) stalled peer times out cleanly without wedging peer 2,
    //    (b) unterminated NDJSON frame (EOF without '\n') refuses 201 and NEVER mutates state!
    let real_uid2 = fpline_runtime::current_euid().expect("query real process euid");
    let alice_sock = node.sessions_mut().issue(
        "alice-sock2",
        BTreeSet::from([ServiceRoleCap::OperatorRead, ServiceRoleCap::FilingWrite, ServiceRoleCap::PublicRead]),
        CallerSurface::InteractiveHuman,
        "fplined",
        real_uid2,
    );
    let sock_dir = SocketTestDir::new();
    let sock_path = sock_dir.socket_path();
    let sock_c = sock_path.clone();
    let alice_c = alice_sock;
    let client_thread = thread::spawn(move || {
        // Peer 1: connects and stalls without sending any bytes.
        let mut stalled = None;
        for _ in 0..100 {
            if let Ok(s) = UnixStream::connect(&sock_c) {
                stalled = Some(s);
                break;
            }
            thread::sleep(Duration::from_millis(10));
        }
        let _stalled_guard = stalled.expect("connect stalled peer");

        // Peer 2: sends unterminated NDJSON filing.ingest (NO trailing '\n') + shuts down write side.
        let mut s2 = UnixStream::connect(&sock_c).expect("connect unterminated peer");
        let bad_req = JsonValue::Object(BTreeMap::from([
            ("credential_id".into(), JsonValue::string(&alice_c.credential_id)),
            ("token".into(), JsonValue::string(&alice_c.token)),
            ("peer_uid".into(), JsonValue::unsigned(u64::from(real_uid2))),
            ("audience".into(), JsonValue::string("fplined")),
            ("verb".into(), JsonValue::string("filing.ingest")),
            (
                "args".into(),
                JsonValue::Object(BTreeMap::from([
                    ("fact_id".into(), JsonValue::string("ff_must_not_commit")),
                    ("amount_mantissa".into(), JsonValue::string("12345")),
                ])),
            ),
        ]));
        let raw_no_lf = json::encode(&bad_req).unwrap();
        s2.write_all(&raw_no_lf).unwrap();
        s2.flush().unwrap();
        s2.shutdown(Shutdown::Write).unwrap();
        let mut reply2 = String::new();
        BufReader::new(s2).read_line(&mut reply2).unwrap();

        // Peer 3: valid LF-terminated doctor.run succeeds cleanly right after stalled peer & bad frame!
        let mut s3 = UnixStream::connect(&sock_c).expect("connect valid peer");
        let ok_req = JsonValue::Object(BTreeMap::from([
            ("credential_id".into(), JsonValue::string(&alice_c.credential_id)),
            ("token".into(), JsonValue::string(&alice_c.token)),
            ("peer_uid".into(), JsonValue::unsigned(u64::from(real_uid2))),
            ("audience".into(), JsonValue::string("fplined")),
            ("verb".into(), JsonValue::string("doctor.run")),
            ("args".into(), JsonValue::Object(BTreeMap::new())),
        ]));
        let mut ok_line = json::encode(&ok_req).unwrap();
        ok_line.push(b'\n');
        s3.write_all(&ok_line).unwrap();
        s3.flush().unwrap();
        let mut reply3 = String::new();
        BufReader::new(s3).read_line(&mut reply3).unwrap();
        (reply2, reply3)
    });

    assert_eq!(
        serve_unix_socket_with_timeout(&mut node, &sock_path, Some(3), Duration::from_millis(150))
            .expect("serve 3 requests with timeout"),
        3
    );
    let (reply2, reply3) = client_thread.join().unwrap();
    let v2 = json::parse(reply2.as_bytes()).expect("parse reply2");
    assert_eq!(v2.get("exit"), Some(&JsonValue::unsigned(2)));
    assert_eq!(
        v2.get("envelope")
            .and_then(|e| e.get("refusal"))
            .and_then(|r| r.get("code")),
        Some(&JsonValue::string("FPLINE-REF-201"))
    );
    let v3 = json::parse(reply3.as_bytes()).expect("parse reply3");
    assert_eq!(v3.get("exit"), Some(&JsonValue::unsigned(0)));
    assert_eq!(
        node.ledger_mut().head(ContextId::CellFil).seq,
        0,
        "unterminated NDJSON frame must never mutate CELL-FIL"
    );

    #[cfg(feature = "m0")]
    {
        // No configured, admitted filing population means no screen and no
        // packet reference; callers cannot manufacture one from arithmetic.
        let before = node.ledger().head(ContextId::CellScr).seq;
        let screen = node.dispatch(ServiceRequest {
            credential: alice.clone(),
            peer_uid: 501,
            audience: "fplined".into(),
            verb: "ratebase.screen.register".into(),
            args: ror_selector_args("C999999", 2025),
            idempotency_key: Some(screen_key("rsc", "C999999", "ror_interval", 2025)),
        });
        assert_eq!(screen.exit, ExitCode::DomainLaw);
        assert_eq!(screen.envelope.refusal().unwrap().code(), 270);
        assert!(!screen.envelope.data().contains_key("screen_id"));
        assert_eq!(node.ledger().head(ContextId::CellScr).seq, before);
    }

    // 4. explain.id refuses nonexistent pkt_* and anc_* instead of returning Ok!
    for missing_id in ["pkt_deadbeefdeadbeef", "anc_9999999999999999"] {
        let ex = node.dispatch(ServiceRequest {
            credential: alice.clone(),
            peer_uid: 501,
            audience: "fplined".into(),
            verb: "explain.id".into(),
            args: BTreeMap::from([("id".into(), JsonValue::string(missing_id))]),
            idempotency_key: None,
        });
        assert_eq!(ex.exit, ExitCode::DomainLaw, "missing {missing_id} must refuse");
        assert_eq!(ex.envelope.refusal().unwrap().code(), 201);
    }

    // 5. Ingest USD and BBL facts; persist a keyed typed screen and reconcile it after restart.
    let usd_args = BTreeMap::from([
        ("fact_id".into(), JsonValue::string("ff_usd")),
        ("company_id".into(), JsonValue::string("C000118")),
        ("amount_mantissa".into(), JsonValue::string("100000000")),
        ("amount_unit".into(), JsonValue::string("USD")),
    ]);
    let r_usd = node.dispatch(ServiceRequest {
        credential: alice.clone(),
        peer_uid: 501,
        audience: "fplined".into(),
        verb: "filing.ingest".into(),
        args: usd_args.clone(),
        idempotency_key: Some("fpline1:fil:reconcile:usd".into()),
    });
    assert_eq!(r_usd.exit, ExitCode::Ok);

    let r_bbl = node.dispatch(ServiceRequest {
        credential: alice.clone(),
        peer_uid: 501,
        audience: "fplined".into(),
        verb: "filing.ingest".into(),
        args: BTreeMap::from([
            ("fact_id".into(), JsonValue::string("ff_bbl")),
            ("company_id".into(), JsonValue::string("C000118")),
            ("amount_mantissa".into(), JsonValue::string("250000000")),
            ("amount_unit".into(), JsonValue::string("BBL")),
        ]),
        idempotency_key: None,
    });
    assert_eq!(r_bbl.exit, ExitCode::Ok);

    // Mixed-unit aggregate (100 USD + 250 BBL) MUST refuse 101!
    let mix_agg = node.dispatch(ServiceRequest {
        credential: alice.clone(),
        peer_uid: 501,
        audience: "fplined".into(),
        verb: "filing.query".into(),
        args: BTreeMap::from([
            ("company_id".into(), JsonValue::string("C000118")),
            ("aggregate".into(), JsonValue::Bool(true)),
        ]),
        idempotency_key: None,
    });
    assert_eq!(mix_agg.exit, ExitCode::DomainLaw);
    assert_eq!(mix_agg.envelope.refusal().unwrap().code(), 101);

    #[cfg(feature = "m0")]
    let stored_screen = {
        // BD-092: caller-supplied Kahn arithmetic is compute-only and must refuse
        // durable CELL-SCR registration with 270 SourceScreenRequired (source-backed
        // registration and replay are covered by filing_{ror,fuel,keystone,pct,rev_cos,ceiling}).
        let request = kahn_screen_args("C000118", 2026);
        let key = screen_key("rsc", "C000118", "kahn", 2026);
        let seq = node.ledger().head(ContextId::CellScr).seq;
        let screen = node.dispatch(ServiceRequest {
            credential: alice.clone(),
            peer_uid: 501,
            audience: "fplined".into(),
            verb: "ratebase.screen.register".into(),
            args: request.clone(),
            idempotency_key: Some(key.clone()),
        });
        assert_eq!(screen.exit, ExitCode::DomainLaw, "{}", screen.human);
        assert_eq!(screen.envelope.refusal().unwrap().code(), 270);
        assert_eq!(node.ledger().head(ContextId::CellScr).seq, seq);
        (request, key, seq)
    };

    // 6. Forecast ownership wall (INV-SUB-32), idempotency, and derived Nowcast!
    #[cfg(feature = "m0")]
    {
        let target_start = 1_767_225_600_u64; // 2026-01-01
        let f_args = BTreeMap::from([
            ("question_id".into(), JsonValue::string("Q-WALL-1")),
            ("respondent_id".into(), JsonValue::string("C000118")),
            ("target_start_unix_secs".into(), JsonValue::unsigned(target_start)),
            ("law_kind".into(), JsonValue::string("gaussian")),
            ("mean".into(), JsonValue::string("100.0")),
            ("std_dev".into(), JsonValue::string("5.0")),
        ]);
        let reg1 = node.dispatch(ServiceRequest {
            credential: alice.clone(),
            peer_uid: 501,
            audience: "fplined".into(),
            verb: "forecast.register".into(),
            args: f_args.clone(),
            idempotency_key: Some("fpline1:fc:reg:1".into()),
        });
        assert_eq!(reg1.exit, ExitCode::Ok);
        let fc_id = reg1.envelope.data()["registration_id"].as_str().unwrap().to_owned();
        let fc_commit = reg1.envelope.data()["commitment_digest"].as_str().unwrap().to_owned();
        let fc_seq_before = node.ledger_mut().head(ContextId::CellFcst).seq;
        // Same idempotency key replays without advancing CELL-FCST; modified args -> 560!
        let reg_replay = node.dispatch(ServiceRequest {
            credential: alice.clone(),
            peer_uid: 501,
            audience: "fplined".into(),
            verb: "forecast.register".into(),
            args: f_args,
            idempotency_key: Some("fpline1:fc:reg:1".into()),
        });
        assert_eq!(reg_replay.exit, ExitCode::Ok);
        assert_eq!(reg_replay.envelope.data()["already_prepared"], JsonValue::Bool(true));
        assert_eq!(node.ledger_mut().head(ContextId::CellFcst).seq, fc_seq_before);

        // Bob (not author, not RepairAdmin) cannot explain or resolve Alice's forecast (uniform 201)!
        let bob_explain = node.dispatch(ServiceRequest {
            credential: bob.clone(),
            peer_uid: 502,
            audience: "fplined".into(),
            verb: "explain.id".into(),
            args: BTreeMap::from([("id".into(), JsonValue::string(&fc_id))]),
            idempotency_key: None,
        });
        assert_eq!(bob_explain.exit, ExitCode::DomainLaw);
        assert_eq!(bob_explain.envelope.refusal().unwrap().code(), 201);

        // RepairAdmin CAN explain Alice's forecast, whereas Bob got uniform 201!
        let admin_explain = node.dispatch(ServiceRequest {
            credential: admin.clone(),
            peer_uid: 503,
            audience: "fplined".into(),
            verb: "explain.id".into(),
            args: BTreeMap::from([("id".into(), JsonValue::string(&fc_id))]),
            idempotency_key: None,
        });
        assert_eq!(admin_explain.exit, ExitCode::Ok);
        assert_eq!(admin_explain.envelope.data()["kind"], JsonValue::string("forecast_registration"));

        let proof_bytes = format!("TSA:{fc_commit}").into_bytes();
        let mut proof_hex = String::new();
        for b in &proof_bytes {
            use std::fmt::Write as _;
            let _ = write!(&mut proof_hex, "{b:02x}");
        }
        let tok_hex = hash(&proof_bytes).to_hex();
        let trust_hex = hash(b"tsa-root-ca").to_hex();
        let obs_hex = hash(b"form6-obs").to_hex();
        let res_args = BTreeMap::from([
            ("registration_id".into(), JsonValue::string(&fc_id)),
            // Receipt on 2026-01-02 (after target_start 2026-01-01) -> derived Nowcast!
            ("receipt_unix_secs".into(), JsonValue::unsigned(target_start + 86_400)),
            ("disclosure_unix_secs".into(), JsonValue::unsigned(target_start + 10_000_000)),
            ("trust_anchor_digest".into(), JsonValue::string(&trust_hex)),
            ("proof_hex".into(), JsonValue::string(&proof_hex)),
            ("receipt_token_digest".into(), JsonValue::string(&tok_hex)),
            ("observation_source_digest".into(), JsonValue::string(&obs_hex)),
            ("outcome_value".into(), JsonValue::string("101.0")),
        ]);
        let bob_resolve = node.dispatch(ServiceRequest {
            credential: bob.clone(),
            peer_uid: 502,
            audience: "fplined".into(),
            verb: "forecast.resolve".into(),
            args: res_args.clone(),
            idempotency_key: None,
        });
        assert_eq!(bob_resolve.exit, ExitCode::DomainLaw);
        assert_eq!(bob_resolve.envelope.refusal().unwrap().code(), 201);

        // Alice resolves cleanly -> derived Nowcast + idempotent replay!
        let alice_res = node.dispatch(ServiceRequest {
            credential: alice.clone(),
            peer_uid: 501,
            audience: "fplined".into(),
            verb: "forecast.resolve".into(),
            args: res_args.clone(),
            idempotency_key: Some("fpline1:fc:res:1".into()),
        });
        assert_eq!(alice_res.exit, ExitCode::Ok, "alice resolve failed: {}", alice_res.human);
        assert_eq!(alice_res.envelope.data()["disposition"], JsonValue::string("nowcast"));
        let alice_res_replay = node.dispatch(ServiceRequest {
            credential: alice.clone(),
            peer_uid: 501,
            audience: "fplined".into(),
            verb: "forecast.resolve".into(),
            args: res_args,
            idempotency_key: Some("fpline1:fc:res:1".into()),
        });
        assert_eq!(alice_res_replay.exit, ExitCode::Ok);
        assert_eq!(alice_res_replay.envelope.data()["already_prepared"], JsonValue::Bool(true));
    }

    // 7. Crash-window reconciliation: wipe idempotency.json on disk, restart ServiceNode,
    //    verify ledger-reconciled idempotency STILL replays & detects 560 conflict!
    let fil_seq_before = node.ledger_mut().head(ContextId::CellFil).seq;
    drop(node);
    fs::write(
        dir.join("idempotency/idempotency.json"),
        br#"{"schema":"fpline.idempotency/1","records":[]}"#,
    )
    .expect("simulate crash-window empty idempotency table");

    let mut restarted = ServiceNode::open(
        ProcessRole::Daemon,
        &dir,
        shadow_world(),
        secret,
        Some(&wording_toml()),
    )
    .expect("reopen node with ledger idempotency reconciliation");
    let alice2 = restarted.sessions_mut().issue(
        "alice",
        full_roles.clone(),
        CallerSurface::InteractiveHuman,
        "fplined",
        501,
    );
    let rec_replay = restarted.dispatch(ServiceRequest {
        credential: alice2.clone(),
        peer_uid: 501,
        audience: "fplined".into(),
        verb: "filing.ingest".into(),
        args: usd_args,
        idempotency_key: Some("fpline1:fil:reconcile:usd".into()),
    });
    assert_eq!(rec_replay.exit, ExitCode::Ok);
    assert_eq!(rec_replay.envelope.data()["already_prepared"], JsonValue::Bool(true));
    assert_eq!(
        restarted.ledger_mut().head(ContextId::CellFil).seq,
        fil_seq_before,
        "ledger-reconciled idempotency replay must not duplicate CELL-FIL commit"
    );
    let rec_conflict = restarted.dispatch(ServiceRequest {
        credential: alice2.clone(),
        peer_uid: 501,
        audience: "fplined".into(),
        verb: "filing.ingest".into(),
        args: BTreeMap::from([
            ("fact_id".into(), JsonValue::string("ff_usd")),
            ("company_id".into(), JsonValue::string("C000118")),
            ("amount_mantissa".into(), JsonValue::string("999999999")),
            ("amount_unit".into(), JsonValue::string("USD")),
        ]),
        idempotency_key: Some("fpline1:fil:reconcile:usd".into()),
    });
    assert_eq!(rec_conflict.exit, ExitCode::Conflict);
    assert_eq!(rec_conflict.envelope.refusal().unwrap().code(), 560);

    #[cfg(feature = "m0")]
    {
        let (args, key, scr_seq) = stored_screen;
        let screen_refused = restarted.dispatch(ServiceRequest {
            credential: alice2.clone(),
            peer_uid: 501,
            audience: "fplined".into(),
            verb: "ratebase.screen.register".into(),
            args,
            idempotency_key: Some(key),
        });
        assert_eq!(screen_refused.exit, ExitCode::DomainLaw, "{}", screen_refused.human);
        assert_eq!(screen_refused.envelope.refusal().unwrap().code(), 270);
        assert_eq!(restarted.ledger_mut().head(ContextId::CellScr).seq, scr_seq);
    }

    // 8. Corrupt committed "filing.fact" delta fails closed on restart (never silently drops facts!).
    let fil_writer = restarted
        .ledger_mut()
        .writer_owner(ContextId::CellFil)
        .unwrap_or("fplined-CELL-FIL")
        .to_owned();
    let ts = Instant::from_unix_seconds(1_751_328_500);
    let ev = TimeEvidence::new(TimeSource::Filing, ts, Some(1)).unwrap();
    restarted
        .ledger_mut()
        .append_batch(
            ContextId::CellFil,
            "batch-corrupt-fact",
            &fil_writer,
            "m0-dev",
            hash(b"stack"),
            DurabilityClass::Durable,
            vec![DeltaRecord {
                subject: "ff_corrupt".into(),
                kind: "filing.fact".into(),
                lane: "public".into(),
                cas_root: None,
                refs: vec![],
                payload: b"NOT-VALID-JSON".to_vec(),
            }],
            vec![],
            Some(ev),
        )
        .expect("append corrupt filing.fact delta");
    let _ = (&bob, &admin);
    drop(restarted);
    assert!(
        ServiceNode::open(ProcessRole::Daemon, &dir, shadow_world(), secret, None).is_err(),
        "undecodable committed filing.fact delta must fail closed on startup"
    );

    // 9. Legacy CELL-FIL producer upgrade compatibility: existing segment written by `"alice"`
    //    still allows subsequent filing.ingest through ServiceNode without DuplicateWriter!
    let legacy_dir = scratch_dir("legacy-upgrade");
    {
        let mut raw_ledger = LedgerStore::open(legacy_dir.join("ledger"), "local_testfs").expect("open raw ledger");
        let legacy_ev = TimeEvidence::new(TimeSource::Filing, Instant::from_unix_seconds(1_751_328_000), Some(1)).unwrap();
        let valid_payload = br#"{"fact_id":"ff_legacy","company_id":"C000118","form_kind":"FORM-6","report_year":2024,"schedule":"P700","line_code":"L09","account":"300","amount_mantissa":"100000000","amount_scale":6,"amount_unit":"USD","effective_utc_ns":"1704067200000000000","decision_utc_ns":"1711929600000000000"}"#;
        let mut legacy_cas = fpline_object::CasStore::open(legacy_dir.join("cas")).unwrap();
        let (source, _) = legacy_cas.put_bytes(valid_payload).unwrap();
        raw_ledger
            .append_batch(
                ContextId::CellFil,
                "batch-legacy-1",
                "alice",
                "m0-dev",
                hash(b"stack"),
                DurabilityClass::Durable,
                vec![DeltaRecord {
                    subject: "ff_legacy".into(),
                    kind: "filing.fact".into(),
                    lane: "public".into(),
                    cas_root: Some(source.root),
                    refs: vec![],
                    payload: valid_payload.to_vec(),
                }],
                vec![],
                Some(legacy_ev),
            )
            .expect("append legacy alice batch");
    }
    let mut upgraded = ServiceNode::open(
        ProcessRole::Daemon,
        &legacy_dir,
        shadow_world(),
        secret,
        None,
    )
    .expect("open upgraded service node over legacy CELL-FIL");
    let bob_upg = upgraded.sessions_mut().issue(
        "bob-new",
        full_roles,
        CallerSurface::InteractiveHuman,
        "fplined",
        502,
    );
    let r_upg = upgraded.dispatch(ServiceRequest {
        credential: bob_upg,
        peer_uid: 502,
        audience: "fplined".into(),
        verb: "filing.ingest".into(),
        args: BTreeMap::from([
            ("fact_id".into(), JsonValue::string("ff_after_upgrade")),
            ("company_id".into(), JsonValue::string("C000118")),
            ("amount_mantissa".into(), JsonValue::string("50000000")),
        ]),
        idempotency_key: None,
    });
    assert_eq!(r_upg.exit, ExitCode::Ok, "upgraded CELL-FIL ingest failed: {}", r_upg.human);
}

#[test]
fn bd_047_and_bd_092_open_queue_odr_filing_get_screens_ka_and_next_actions() {
    let dir = scratch_dir("bd047-bd092");
    let secret = *hash(b"bd047-bd092-secret").as_bytes();
    let owner_roles = BTreeSet::from([
        ServiceRoleCap::PublicRead,
        ServiceRoleCap::OperatorRead,
        ServiceRoleCap::FilingWrite,
        ServiceRoleCap::Owner,
    ]);
    let admin_non_owner = BTreeSet::from([
        ServiceRoleCap::PublicRead,
        ServiceRoleCap::OperatorRead,
        ServiceRoleCap::FilingWrite,
        ServiceRoleCap::RepairAdmin,
    ]);

    // 1. Gym/Sim world refuses open.resolve with 305 WorldMismatch even for an interactive Owner!
    let sim_dir = scratch_dir("bd047-sim");
    let sim_world = WorldId::parse("sim.wabcdef.01234567").expect("valid sim world");
    let mut sim_node = ServiceNode::open(
        ProcessRole::Daemon,
        &sim_dir,
        sim_world,
        secret,
        Some(&wording_toml()),
    )
    .expect("open sim node");
    let sim_owner = sim_node.sessions_mut().issue(
        "owner-sim",
        owner_roles.clone(),
        CallerSurface::InteractiveHuman,
        "fplined",
        600,
    );
    let sim_res = sim_node.dispatch(ServiceRequest {
        credential: sim_owner,
        peer_uid: 600,
        audience: "fplined".into(),
        verb: "open.resolve".into(),
        args: BTreeMap::from([
            ("open_id".into(), JsonValue::string("OPEN-001")),
            ("decision".into(), JsonValue::string("Should refuse in gym")),
            ("evidence".into(), JsonValue::string(hash(b"ev").to_hex())),
        ]),
        idempotency_key: None,
    });
    assert_eq!(sim_res.exit, ExitCode::Authorization);
    assert_eq!(sim_res.envelope.refusal().unwrap().code(), 305);
    assert!(
        !sim_res.envelope.next_actions().is_empty(),
        "refusal envelopes must attach typed next_actions"
    );
    drop(sim_node);

    // 2. Shadow node: open.list, open.show (via alias), explain (OPEN alias + odr_), and open.resolve walls.
    let mut node = ServiceNode::open(
        ProcessRole::Daemon,
        &dir,
        shadow_world(),
        secret,
        Some(&wording_toml()),
    )
    .expect("open shadow node");

    let owner_human = node.sessions_mut().issue(
        "owner-human",
        owner_roles.clone(),
        CallerSurface::InteractiveHuman,
        "fplined",
        601,
    );
    let owner_mcp = node.sessions_mut().issue(
        "owner-mcp",
        owner_roles,
        CallerSurface::Mcp,
        "fplined",
        601,
    );
    let admin_human = node.sessions_mut().issue(
        "admin-non-owner",
        admin_non_owner,
        CallerSurface::InteractiveHuman,
        "fplined",
        602,
    );

    let list_r = node.dispatch(ServiceRequest {
        credential: admin_human.clone(),
        peer_uid: 602,
        audience: "fplined".into(),
        verb: "open.list".into(),
        args: BTreeMap::from([
            ("owner".into(), JsonValue::Bool(true)),
            ("blocking".into(), JsonValue::string("M0")),
        ]),
        idempotency_key: None,
    });
    assert_eq!(list_r.exit, ExitCode::Ok, "open.list failed: {}", list_r.human);
    let JsonValue::Array(m0_rows) = &list_r.envelope.data()["rows"] else {
        panic!("expected rows array");
    };
    assert!(m0_rows.len() >= 2);
    assert!(m0_rows.iter().any(|r| r.get("id") == Some(&JsonValue::string("OPEN-001"))));
    assert!(m0_rows.iter().any(|r| r.get("id") == Some(&JsonValue::string("OPEN-010"))));

    // Alias resolution on open.show and explain.id
    let show_alias = node.dispatch(ServiceRequest {
        credential: admin_human.clone(),
        peer_uid: 602,
        audience: "fplined".into(),
        verb: "open.show".into(),
        args: BTreeMap::from([("open_id".into(), JsonValue::string("OPEN-EBB-HARVEST"))]),
        idempotency_key: None,
    });
    assert_eq!(show_alias.exit, ExitCode::Ok);
    assert_eq!(show_alias.envelope.data()["id"], JsonValue::string("OPEN-010"));
    let packet = &show_alias.envelope.data()["ebb_decision_packet"];
    assert_eq!(packet.get("grants_access"), Some(&JsonValue::Bool(false)));
    assert_eq!(packet.get("default_requests"), Some(&JsonValue::unsigned(0)));
    assert_eq!(packet.get("independent_source"), Some(&JsonValue::string("ebb.ioc")));
    assert_eq!(packet.get("potential_gates"), show_alias.envelope.data().get("blocks"));
    assert!(show_alias.human.contains("4197 requests over 70 days at 60/day"));
    assert!(show_alias.human.contains("140 requests over 4 days at 40/day"));
    for item in ["Alliance US", "Viking", "NBPL", "GTN", "OPEN-DATA-8", "OPEN-DATA-9", "OPEN-DATA-10"] {
        assert!(show_alias.human.contains(item), "{item}");
    }

    let explain_alias = node.dispatch(ServiceRequest {
        credential: admin_human.clone(),
        peer_uid: 602,
        audience: "fplined".into(),
        verb: "explain.id".into(),
        args: BTreeMap::from([("id".into(), JsonValue::string("OPEN-FSIM-LICENSE"))]),
        idempotency_key: None,
    });
    assert_eq!(explain_alias.exit, ExitCode::Ok);
    assert_eq!(explain_alias.envelope.data()["id"], JsonValue::string("OPEN-001"));

    // BD-036: explain.id exposes 138 <-> 605 equivalence!
    let explain_138 = node.dispatch(ServiceRequest {
        credential: admin_human.clone(),
        peer_uid: 602,
        audience: "fplined".into(),
        verb: "explain.id".into(),
        args: BTreeMap::from([("id".into(), JsonValue::string("FPLINE-REF-138"))]),
        idempotency_key: None,
    });
    assert_eq!(explain_138.exit, ExitCode::Ok);
    assert_eq!(
        explain_138.envelope.data()["equivalent_codes"],
        JsonValue::Array(vec![JsonValue::string("FPLINE-REF-605")])
    );

    // MCP surface -> 309 MintSurface; non-owner RepairAdmin -> 306 RoleNotHeld.
    let mcp_res = node.dispatch(ServiceRequest {
        credential: owner_mcp,
        peer_uid: 601,
        audience: "fplined".into(),
        verb: "open.resolve".into(),
        args: BTreeMap::from([
            ("open_id".into(), JsonValue::string("OPEN-001")),
            ("decision".into(), JsonValue::string("Denied via MCP")),
            ("evidence".into(), JsonValue::string(hash(b"ev1").to_hex())),
        ]),
        idempotency_key: Some("fpline1:sho.deptest.1:odr:m0:open-001:2026-11-30:g1".into()),
    });
    assert_eq!(mcp_res.exit, ExitCode::Authorization);
    assert_eq!(mcp_res.envelope.refusal().unwrap().code(), 309);

    let non_owner_res = node.dispatch(ServiceRequest {
        credential: admin_human.clone(),
        peer_uid: 602,
        audience: "fplined".into(),
        verb: "open.resolve".into(),
        args: BTreeMap::from([
            ("open_id".into(), JsonValue::string("OPEN-001")),
            ("decision".into(), JsonValue::string("Denied for non-owner")),
            ("evidence".into(), JsonValue::string(hash(b"ev2").to_hex())),
        ]),
        idempotency_key: Some("fpline1:sho.deptest.1:odr:m0:open-001:2026-11-30:g1".into()),
    });
    assert_eq!(non_owner_res.exit, ExitCode::Authorization);
    assert_eq!(non_owner_res.envelope.refusal().unwrap().code(), 306);

    // Canonical IdempotencyKey enforcement on open.resolve:
    // missing -> 201, malformed -> 201, wrong world -> 305, wrong family -> 201!
    let base_odr_args = BTreeMap::from([
        ("open_id".into(), JsonValue::string("OPEN-001")),
        ("decision".into(), JsonValue::string("Key contract test")),
        ("evidence".into(), JsonValue::string(hash(b"ev-key").to_hex())),
    ]);
    let missing_key = node.dispatch(ServiceRequest {
        credential: owner_human.clone(),
        peer_uid: 601,
        audience: "fplined".into(),
        verb: "open.resolve".into(),
        args: base_odr_args.clone(),
        idempotency_key: None,
    });
    assert_eq!(missing_key.exit, ExitCode::Usage);
    assert_eq!(missing_key.envelope.refusal().unwrap().code(), 201);

    let bad_key = node.dispatch(ServiceRequest {
        credential: owner_human.clone(),
        peer_uid: 601,
        audience: "fplined".into(),
        verb: "open.resolve".into(),
        args: base_odr_args.clone(),
        idempotency_key: Some("fpline1:odr:open-001:v1".into()),
    });
    assert_eq!(bad_key.exit, ExitCode::Usage);
    assert_eq!(bad_key.envelope.refusal().unwrap().code(), 201);

    let wrong_world_key = node.dispatch(ServiceRequest {
        credential: owner_human.clone(),
        peer_uid: 601,
        audience: "fplined".into(),
        verb: "open.resolve".into(),
        args: base_odr_args.clone(),
        idempotency_key: Some("fpline1:sho.other.1:odr:m0:open-001:2026-11-30:g1".into()),
    });
    assert_eq!(wrong_world_key.exit, ExitCode::Authorization);
    assert_eq!(wrong_world_key.envelope.refusal().unwrap().code(), 305);

    let wrong_family_key = node.dispatch(ServiceRequest {
        credential: owner_human.clone(),
        peer_uid: 601,
        audience: "fplined".into(),
        verb: "open.resolve".into(),
        args: base_odr_args,
        idempotency_key: Some("fpline1:sho.deptest.1:fil:m0:open-001:2026-11-30:g1".into()),
    });
    assert_eq!(wrong_family_key.exit, ExitCode::Usage);
    assert_eq!(wrong_family_key.envelope.refusal().unwrap().code(), 201);

    // Unknown gate (and bogus scoped gate) refuses BEFORE any CELL-DEC write!
    for bogus_gate in ["GATE-BOGUS-99", "GATE-OPEN-01/bogus"] {
        let bad_gate = node.dispatch(ServiceRequest {
            credential: owner_human.clone(),
            peer_uid: 601,
            audience: "fplined".into(),
            verb: "open.resolve".into(),
            args: BTreeMap::from([
                ("open_id".into(), JsonValue::string("OPEN-001")),
                ("decision".into(), JsonValue::string("Bad gate test")),
                ("evidence".into(), JsonValue::string(hash(b"ev3").to_hex())),
                ("gates_rerun".into(), JsonValue::string(bogus_gate)),
            ]),
            idempotency_key: Some("fpline1:sho.deptest.1:odr:m0:open-001:2026-11-30:g1".into()),
        });
        assert_eq!(bad_gate.exit, ExitCode::DomainLaw);
        assert_eq!(bad_gate.envelope.refusal().unwrap().code(), 201);
    }
    assert_eq!(node.ledger().head(ContextId::CellDec).seq, 0);

    // Owner interactive SCOPED resolve (question (b) with scope M0-covered-roster):
    // MUST mark effective_status == "partial" (NOT "resolved") and closed_by == Null!
    let scoped_key = "fpline1:sho.deptest.1:odr:m0:open-001:2026-11-30:g1";
    let odr_args = BTreeMap::from([
        ("open_id".into(), JsonValue::string("OPEN-FSIM-LICENSE")),
        (
            "decision".into(),
            JsonValue::string("Permit documented M0 runner roster for question (b)."),
        ),
        ("decided_at".into(), JsonValue::string("2026-11-30")),
        ("evidence".into(), JsonValue::string(hash(b"owner-letter-2026-11-30").to_hex())),
        ("gates_rerun".into(), JsonValue::string("GATE-OPEN-01")),
        ("scope".into(), JsonValue::string("M0-covered-roster")),
    ]);
    let ok_odr = node.dispatch(ServiceRequest {
        credential: owner_human.clone(),
        peer_uid: 601,
        audience: "fplined".into(),
        verb: "open.resolve".into(),
        args: odr_args.clone(),
        idempotency_key: Some(scoped_key.into()),
    });
    assert_eq!(ok_odr.exit, ExitCode::Ok, "open.resolve failed: {}", ok_odr.human);
    let odr_id = ok_odr.envelope.data()["odr_id"]
        .as_str()
        .expect("odr_id")
        .to_owned();
    let anc_partial = ok_odr.envelope.anchor().expect("partial anchor").to_owned();
    assert!(odr_id.starts_with("odr_"));
    assert_eq!(ok_odr.envelope.data()["open_id"], JsonValue::string("OPEN-001"));
    assert_eq!(ok_odr.envelope.data()["decided_at"], JsonValue::string("2026-11-30"));
    assert_eq!(node.ledger().head(ContextId::CellDec).seq, 1);

    // Idempotent replay succeeds without second CELL-DEC append; conflicting payload -> 560 with CELL-DEC context!
    let replay_odr = node.dispatch(ServiceRequest {
        credential: owner_human.clone(),
        peer_uid: 601,
        audience: "fplined".into(),
        verb: "open.resolve".into(),
        args: odr_args,
        idempotency_key: Some(scoped_key.into()),
    });
    assert_eq!(replay_odr.exit, ExitCode::Ok);
    assert_eq!(replay_odr.envelope.data()["already_prepared"], JsonValue::Bool(true));
    assert_eq!(node.ledger().head(ContextId::CellDec).seq, 1);

    let conflict_odr = node.dispatch(ServiceRequest {
        credential: owner_human.clone(),
        peer_uid: 601,
        audience: "fplined".into(),
        verb: "open.resolve".into(),
        args: BTreeMap::from([
            ("open_id".into(), JsonValue::string("OPEN-001")),
            ("decision".into(), JsonValue::string("Different decision on same key")),
            ("evidence".into(), JsonValue::string(hash(b"ev4").to_hex())),
        ]),
        idempotency_key: Some(scoped_key.into()),
    });
    assert_eq!(conflict_odr.exit, ExitCode::Conflict);
    assert_eq!(conflict_odr.envelope.refusal().unwrap().code(), 560);
    assert_eq!(conflict_odr.envelope.next_actions()[0].verb_id(), Some("log.show"));
    assert!(conflict_odr.human.ends_with("\nFix\nfpline log show --context CELL-DEC"));
    assert_eq!(
        conflict_odr.envelope.next_actions()[0].args().get("context"),
        Some(&JsonValue::string("CELL-DEC"))
    );

    // Non-operator caller holding ONLY PublicRead | Owner MUST NOT be suggested log.show on 560!
    let owner_no_op = node.sessions_mut().issue(
        "owner-no-op",
        BTreeSet::from([ServiceRoleCap::PublicRead, ServiceRoleCap::Owner]),
        CallerSurface::InteractiveHuman,
        "fplined",
        603,
    );
    let no_op_key = "fpline1:sho.deptest.1:odr:m0:open-010:2026-01-01:g1";
    let expired_odr = node.dispatch(ServiceRequest {
        credential: owner_no_op.clone(),
        peer_uid: 603,
        audience: "fplined".into(),
        verb: "open.resolve".into(),
        args: BTreeMap::from([
            ("open_id".into(), JsonValue::string("OPEN-010")),
            ("decision".into(), JsonValue::string("Temporary harvest waiver")),
            ("decided_at".into(), JsonValue::string("2026-01-01")),
            ("expires_at".into(), JsonValue::string("2026-06-01")),
            ("evidence".into(), JsonValue::string(hash(b"ev-exp").to_hex())),
        ]),
        idempotency_key: Some(no_op_key.into()),
    });
    assert_eq!(expired_odr.exit, ExitCode::Ok, "expired odr write failed: {}", expired_odr.human);
    let no_op_conflict = node.dispatch(ServiceRequest {
        credential: owner_no_op,
        peer_uid: 603,
        audience: "fplined".into(),
        verb: "open.resolve".into(),
        args: BTreeMap::from([
            ("open_id".into(), JsonValue::string("OPEN-010")),
            ("decision".into(), JsonValue::string("Changed body for no-op owner")),
            ("evidence".into(), JsonValue::string(hash(b"ev-exp2").to_hex())),
        ]),
        idempotency_key: Some(no_op_key.into()),
    });
    assert_eq!(no_op_conflict.exit, ExitCode::Conflict);
    assert_eq!(no_op_conflict.envelope.refusal().unwrap().code(), 560);
    assert!(no_op_conflict.human.ends_with("\nFix\nfpline explain --id FPLINE-REF-560"));
    assert!(!no_op_conflict.human.contains("log show"));
    assert_eq!(
        no_op_conflict.envelope.next_actions()[0].verb_id(),
        Some("explain.id"),
        "caller without OperatorRead must receive explain.id, never log.show"
    );

    // Honest decision semantics:
    // 1. Scoped OPEN-001 -> effective_status == "partial", closed_by == Null, active_scopes == ["M0-covered-roster"].
    let show_partial = node.dispatch(ServiceRequest {
        credential: admin_human.clone(),
        peer_uid: 602,
        audience: "fplined".into(),
        verb: "open.show".into(),
        args: BTreeMap::from([("open_id".into(), JsonValue::string("OPEN-001"))]),
        idempotency_key: None,
    });
    assert_eq!(show_partial.exit, ExitCode::Ok);
    assert_eq!(
        show_partial.envelope.data()["effective_status"],
        JsonValue::string("partial")
    );
    assert_eq!(show_partial.envelope.data()["closed_by"], JsonValue::Null);
    assert_eq!(
        show_partial.envelope.data()["active_scopes"],
        JsonValue::Array(vec![JsonValue::string("M0-covered-roster")])
    );

    // 2. PublicRead-only caller sees redacted history on open.show and uniform RecordNotFound on explain.id odr_!
    let public_only = node.sessions_mut().issue(
        "public-reader",
        BTreeSet::from([ServiceRoleCap::PublicRead]),
        CallerSurface::Service,
        "fplined",
        604,
    );
    let pub_show = node.dispatch(ServiceRequest {
        credential: public_only.clone(),
        peer_uid: 604,
        audience: "fplined".into(),
        verb: "open.show".into(),
        args: BTreeMap::from([("open_id".into(), JsonValue::string("OPEN-001"))]),
        idempotency_key: None,
    });
    assert_eq!(pub_show.exit, ExitCode::Ok);
    assert_eq!(pub_show.envelope.data()["history_redacted"], JsonValue::Bool(true));
    assert!(!pub_show.envelope.data().contains_key("ebb_decision_packet"));
    let public_ebb = node.dispatch(ServiceRequest {
        credential: public_only.clone(),
        peer_uid: 604,
        audience: "fplined".into(),
        verb: "open.show".into(),
        args: BTreeMap::from([("open_id".into(), JsonValue::string("OPEN-DATA-10"))]),
        idempotency_key: None,
    });
    assert_eq!(public_ebb.exit, ExitCode::Ok);
    let public_data = public_ebb.envelope.data();
    assert_eq!(public_data.get("ebb_decision_packet"), Some(packet));
    assert_eq!(public_data["history_redacted"], JsonValue::Bool(true));
    assert_eq!(public_data["decision_history"], JsonValue::Array(Vec::new()));
    assert_eq!(pub_show.envelope.data()["decision_history"], JsonValue::Array(vec![]));
    let pub_odr = node.dispatch(ServiceRequest {
        credential: public_only,
        peer_uid: 604,
        audience: "fplined".into(),
        verb: "explain.id".into(),
        args: BTreeMap::from([("id".into(), JsonValue::string(&odr_id))]),
        idempotency_key: None,
    });
    assert_eq!(pub_odr.exit, ExitCode::DomainLaw);
    assert_eq!(pub_odr.envelope.refusal().unwrap().code(), 201);

    // 3. Expired OPEN-010 -> "open" on 2026-12-03 (expired_decision_count == 1), "resolved" on 2026-03-01!
    let show_exp_after = node.dispatch(ServiceRequest {
        credential: admin_human.clone(),
        peer_uid: 602,
        audience: "fplined".into(),
        verb: "open.show".into(),
        args: BTreeMap::from([
            ("open_id".into(), JsonValue::string("OPEN-010")),
            ("as_of_date".into(), JsonValue::string("2026-12-03")),
        ]),
        idempotency_key: None,
    });
    assert_eq!(show_exp_after.exit, ExitCode::Ok);
    assert_eq!(show_exp_after.envelope.data()["effective_status"], JsonValue::string("open"));
    assert_eq!(show_exp_after.envelope.data()["expired_decision_count"], JsonValue::unsigned(1));

    let show_exp_before = node.dispatch(ServiceRequest {
        credential: admin_human.clone(),
        peer_uid: 602,
        audience: "fplined".into(),
        verb: "open.show".into(),
        args: BTreeMap::from([
            ("open_id".into(), JsonValue::string("OPEN-010")),
            ("as_of_date".into(), JsonValue::string("2026-03-01")),
        ]),
        idempotency_key: None,
    });
    assert_eq!(show_exp_before.exit, ExitCode::Ok);
    assert_eq!(show_exp_before.envelope.data()["effective_status"], JsonValue::string("resolved"));
    // A historical queue resolution does not confer archive permissions or
    // change the installed catalogue included for decision support.
    for read in [&show_exp_before, &show_exp_after] {
        assert_eq!(read.envelope.data().get("ebb_decision_packet"), Some(packet));
    }

    // 4. Unconditional OPEN-001 resolution moves effective_status -> "resolved", while --as-of anc_partial stays "partial"!
    let uncond_odr = node.dispatch(ServiceRequest {
        credential: owner_human.clone(),
        peer_uid: 601,
        audience: "fplined".into(),
        verb: "open.resolve".into(),
        args: BTreeMap::from([
            ("open_id".into(), JsonValue::string("OPEN-001")),
            ("decision".into(), JsonValue::string("Unconditional license decision recorded.")),
            ("decided_at".into(), JsonValue::string("2026-12-01")),
            ("evidence".into(), JsonValue::string(hash(b"owner-uncond").to_hex())),
            ("gates_rerun".into(), JsonValue::string("GATE-OPEN-01")),
        ]),
        idempotency_key: Some("fpline1:sho.deptest.1:odr:m0:open-001:2026-12-01:g2".into()),
    });
    assert_eq!(uncond_odr.exit, ExitCode::Ok);
    let uncond_odr_id = uncond_odr.envelope.data()["odr_id"].as_str().unwrap().to_owned();
    assert_ne!(odr_id, uncond_odr_id);

    let show_resolved = node.dispatch(ServiceRequest {
        credential: admin_human.clone(),
        peer_uid: 602,
        audience: "fplined".into(),
        verb: "open.show".into(),
        args: BTreeMap::from([("open_id".into(), JsonValue::string("OPEN-001"))]),
        idempotency_key: None,
    });
    assert_eq!(show_resolved.exit, ExitCode::Ok);
    assert_eq!(show_resolved.envelope.data()["effective_status"], JsonValue::string("resolved"));
    assert_eq!(show_resolved.envelope.data()["closed_by"], JsonValue::string(&uncond_odr_id));

    let show_historical_cut = node.dispatch(ServiceRequest {
        credential: admin_human.clone(),
        peer_uid: 602,
        audience: "fplined".into(),
        verb: "open.show".into(),
        args: BTreeMap::from([
            ("open_id".into(), JsonValue::string("OPEN-001")),
            ("as_of".into(), JsonValue::string(&anc_partial)),
        ]),
        idempotency_key: None,
    });
    assert_eq!(show_historical_cut.exit, ExitCode::Ok);
    assert_eq!(show_historical_cut.envelope.data()["effective_status"], JsonValue::string("partial"));
    assert_eq!(show_historical_cut.envelope.data()["closed_by"], JsonValue::Null);

    let explain_odr = node.dispatch(ServiceRequest {
        credential: admin_human.clone(),
        peer_uid: 602,
        audience: "fplined".into(),
        verb: "explain.id".into(),
        args: BTreeMap::from([("id".into(), JsonValue::string(&odr_id))]),
        idempotency_key: None,
    });
    assert_eq!(explain_odr.exit, ExitCode::Ok);
    assert_eq!(explain_odr.envelope.data()["kind"], JsonValue::string("owner_decision"));
    assert_eq!(explain_odr.envelope.data()["found_live"], JsonValue::Bool(true));

    // 3. BD-092: Historical filing.get across overwriting revisions (--as-of AND --vintage)!
    let ing1 = node.dispatch(ServiceRequest {
        credential: admin_human.clone(),
        peer_uid: 602,
        audience: "fplined".into(),
        verb: "filing.ingest".into(),
        args: BTreeMap::from([
            ("fact_id".into(), JsonValue::string("ff_rb_001")),
            ("company_id".into(), JsonValue::string("C000412")),
            ("form_kind".into(), JsonValue::string("FORM-6")),
            ("report_year".into(), JsonValue::unsigned(2024)),
            ("amount_mantissa".into(), JsonValue::string("125000000")),
        ]),
        idempotency_key: None,
    });
    assert_eq!(ing1.exit, ExitCode::Ok);
    let anc1 = ing1.envelope.anchor().expect("anchor 1").to_owned();

    // Ingest a second revision of the EXACT SAME fact_id overwriting the live projection row!
    let ing2 = node.dispatch(ServiceRequest {
        credential: admin_human.clone(),
        peer_uid: 602,
        audience: "fplined".into(),
        verb: "filing.ingest".into(),
        args: BTreeMap::from([
            ("fact_id".into(), JsonValue::string("ff_rb_001")),
            ("company_id".into(), JsonValue::string("C000412")),
            ("form_kind".into(), JsonValue::string("FORM-6")),
            ("report_year".into(), JsonValue::unsigned(2024)),
            ("amount_mantissa".into(), JsonValue::string("250000000")),
        ]),
        idempotency_key: None,
    });
    assert_eq!(ing2.exit, ExitCode::Ok);
    let anc2 = ing2.envelope.anchor().expect("anchor 2").to_owned();

    // Historical --as-of anc1 MUST return vintage 1 (125000000), NEVER 201!
    let get_v1_cut = node.dispatch(ServiceRequest {
        credential: admin_human.clone(),
        peer_uid: 602,
        audience: "fplined".into(),
        verb: "filing.get".into(),
        args: BTreeMap::from([
            ("fact_id".into(), JsonValue::string("ff_rb_001")),
            ("as_of".into(), JsonValue::string(&anc1)),
        ]),
        idempotency_key: None,
    });
    assert_eq!(get_v1_cut.exit, ExitCode::Ok, "historical filing.get failed: {}", get_v1_cut.human);
    assert_eq!(get_v1_cut.envelope.data()["amount_mantissa"], JsonValue::string("125000000"));
    assert_eq!(get_v1_cut.envelope.data()["vintage"], JsonValue::unsigned(1));
    assert_eq!(get_v1_cut.envelope.data()["served_from"], JsonValue::string("ledger_cut"));
    assert!(get_v1_cut.envelope.data().contains_key("cut_anchor_digest"));

    // Explicit --vintage 1 returns 125000000; --as-of anc2 and live projection return 250000000!
    let get_v1_explicit = node.dispatch(ServiceRequest {
        credential: admin_human.clone(),
        peer_uid: 602,
        audience: "fplined".into(),
        verb: "filing.get".into(),
        args: BTreeMap::from([
            ("fact_id".into(), JsonValue::string("ff_rb_001")),
            ("vintage".into(), JsonValue::unsigned(1)),
        ]),
        idempotency_key: None,
    });
    assert_eq!(get_v1_explicit.exit, ExitCode::Ok);
    assert_eq!(get_v1_explicit.envelope.data()["amount_mantissa"], JsonValue::string("125000000"));

    for cut in [None, Some(anc2.as_str())] {
        let mut args = BTreeMap::from([("fact_id".into(), JsonValue::string("ff_rb_001"))]);
        if let Some(cut) = cut {
            args.insert("as_of".into(), JsonValue::string(cut));
        }
        let ambiguous = node.dispatch(ServiceRequest {
            credential: admin_human.clone(),
            peer_uid: 602,
            audience: "fplined".into(),
            verb: "filing.get".into(),
            args,
            idempotency_key: None,
        });
        assert_eq!(ambiguous.exit, ExitCode::DomainLaw);
        assert_eq!(ambiguous.envelope.refusal().unwrap().code(), 221);
        assert!(ambiguous.human.contains("vintage_required"));
        assert!(ambiguous.human.contains("latest-at-cut"));
        assert!(ambiguous.human.contains("1, 2"));
        assert_eq!(ambiguous.human.lines().filter(|line| line.starts_with("fpline ")).count(), 1);
        assert!(ambiguous.human.ends_with(&format!(
            "\nFix\nfpline filing get --as-of {anc2} --fact-id ff_rb_001 --vintage latest-at-cut"
        )));
        let fixes = ambiguous.envelope.refusal().unwrap().fix();
        assert_eq!(fixes.len(), 3);
        for (action, expected) in fixes.iter().zip([
            JsonValue::string("latest-at-cut"), JsonValue::unsigned(1), JsonValue::unsigned(2),
        ]) {
            assert_eq!(action.verb_id(), Some("filing.get"));
            assert_eq!(action.args()["vintage"], expected);
            assert_eq!(action.args()["as_of"].as_str(), ambiguous.envelope.anchor());
        }
    }

    let get_v2_cut = node.dispatch(ServiceRequest {
        credential: admin_human.clone(),
        peer_uid: 602,
        audience: "fplined".into(),
        verb: "filing.get".into(),
        args: BTreeMap::from([
            ("fact_id".into(), JsonValue::string("ff_rb_001")),
            ("as_of".into(), JsonValue::string(&anc2)),
            ("vintage".into(), JsonValue::string("latest-at-cut")),
        ]),
        idempotency_key: None,
    });
    assert_eq!(get_v2_cut.exit, ExitCode::Ok);
    assert_eq!(get_v2_cut.envelope.data()["amount_mantissa"], JsonValue::string("250000000"));
    assert_eq!(get_v2_cut.envelope.data()["vintage"], JsonValue::unsigned(2));

    let get_miss = node.dispatch(ServiceRequest {
        credential: admin_human.clone(),
        peer_uid: 602,
        audience: "fplined".into(),
        verb: "filing.get".into(),
        args: BTreeMap::from([("fact_id".into(), JsonValue::string("ff_absent"))]),
        idempotency_key: None,
    });
    assert_eq!(get_miss.exit, ExitCode::DomainLaw);
    assert_eq!(get_miss.envelope.refusal().unwrap().code(), 201);

    // 4. BD-092: ratebase.screen (all recipes + record_screen + verified packet.prepare) & KA-RB-01..04
    #[cfg(feature = "m0")]
    {
        // Scalar ceiling arguments refuse without changing the screen verb or emitting a calculation.
        let scr_ceil = node.dispatch(ServiceRequest {
            credential: admin_human.clone(),
            peer_uid: 602,
            audience: "fplined".into(),
            verb: "ratebase.screen".into(),
            args: BTreeMap::from([
                ("recipe".into(), JsonValue::string("ceiling")),
                ("prior_units".into(), JsonValue::string("13906")),
                ("multiplier_millionths".into(), JsonValue::string("1014290")),
            ]),
            idempotency_key: None,
        });
        assert_eq!(scr_ceil.exit, ExitCode::Usage);
        assert_eq!(scr_ceil.envelope.verb(), "ratebase.screen");
        assert_eq!(scr_ceil.envelope.refusal().unwrap().code(), 201);
        assert!(!scr_ceil.envelope.data().contains_key("ceiling"));
        assert!(!scr_ceil.envelope.data().contains_key("calculation_digest"));

        // The witness handler normally answers tariff.ceiling. Its refusal
        // here must settle the caller's screen, with the same typed reason.
        let delegated = node.dispatch(ServiceRequest {
            credential: admin_human.clone(), peer_uid: 602, audience: "fplined".into(),
            verb: "ratebase.screen".into(), idempotency_key: None,
            args: BTreeMap::from([
                ("recipe".into(), JsonValue::string("ceiling")),
                ("movement_id".into(), JsonValue::string("movement")),
                ("rollover_id".into(), JsonValue::string("rollover")),
            ]),
        });
        assert_eq!(delegated.exit, ExitCode::Usage);
        assert_eq!(delegated.envelope.verb(), "ratebase.screen");
        assert_eq!(delegated.envelope.refusal().unwrap().title(), "ConflictingArgs");
        assert_eq!(delegated.envelope.refusal().unwrap().code(), 201);

        // Source-backed rev_cos rejects caller amounts, currencies and basis rows before computation.
        let rc_no_basis = node.dispatch(ServiceRequest {
            credential: admin_human.clone(),
            peer_uid: 602,
            audience: "fplined".into(),
            verb: "ratebase.screen".into(),
            args: BTreeMap::from([
                ("recipe".into(), JsonValue::string("rev_cos")),
                ("revenue_cents".into(), JsonValue::string("500000")),
                ("filed_cos_cents".into(), JsonValue::string("400000")),
            ]),
            idempotency_key: None,
        });
        assert_eq!(rc_no_basis.exit, ExitCode::Usage);
        assert_eq!(rc_no_basis.envelope.refusal().unwrap().code(), 201);
        assert!(!rc_no_basis.envelope.data().contains_key("ratio_exact"));

        let rc_ccy = node.dispatch(ServiceRequest {
            credential: admin_human.clone(),
            peer_uid: 602,
            audience: "fplined".into(),
            verb: "ratebase.screen".into(),
            args: BTreeMap::from([
                ("recipe".into(), JsonValue::string("rev_cos")),
                ("basis_rows".into(), JsonValue::Array(vec![JsonValue::string("indexed-mainline")])),
                ("revenue_currency".into(), JsonValue::string("USD")),
                ("cos_currency".into(), JsonValue::string("CAD")),
                ("revenue_cents".into(), JsonValue::string("500000")),
                ("filed_cos_cents".into(), JsonValue::string("400000")),
            ]),
            idempotency_key: None,
        });
        assert_eq!(rc_ccy.exit, ExitCode::Usage);
        assert_eq!(rc_ccy.envelope.refusal().unwrap().code(), 201);
        assert!(!rc_ccy.envelope.data().contains_key("ratio_exact"));

        let unadmitted_rows = node.dispatch(ServiceRequest {
            credential: admin_human.clone(),
            peer_uid: 602,
            audience: "fplined".into(),
            verb: "ratebase.screen".into(),
            args: BTreeMap::from([
                ("recipe".into(), JsonValue::string("rev_cos")),
                ("basis_rows".into(), JsonValue::Array(vec![JsonValue::string("indexed-mainline")])),
                ("require_basis_join".into(), JsonValue::Bool(false)),
                ("revenue_cents".into(), JsonValue::string("500000")),
                ("filed_cos_cents".into(), JsonValue::string("400000")),
            ]),
            idempotency_key: None,
        });
        assert_eq!(unadmitted_rows.exit, ExitCode::Usage);
        assert_eq!(unadmitted_rows.envelope.refusal().unwrap().code(), 201);
        assert!(!unadmitted_rows.envelope.data().contains_key("ratio_exact"));

        // ROR rejects a different metric before evaluating source selectors or arithmetic.
        let ror_bad_metric = node.dispatch(ServiceRequest {
            credential: admin_human.clone(),
            peer_uid: 602,
            audience: "fplined".into(),
            verb: "ratebase.screen".into(),
            args: BTreeMap::from([
                ("recipe".into(), JsonValue::string("ror_interval")),
                ("metric".into(), JsonValue::string("earned_equity_return")),
                ("operating_income_cents".into(), JsonValue::string("10000")),
                ("net_utility_plant_cents".into(), JsonValue::string("120000")),
                ("adit_cents".into(), JsonValue::string("20000")),
            ]),
            idempotency_key: None,
        });
        assert_eq!(ror_bad_metric.exit, ExitCode::DomainLaw);
        assert_eq!(ror_bad_metric.envelope.refusal().unwrap().code(), 103);

        let invoke = |verb: &str, args, idempotency_key| ServiceRequest {
            credential: admin_human.clone(),
            peer_uid: 602,
            audience: "fplined".into(),
            verb: verb.into(),
            args,
            idempotency_key,
        };
        let initial_scr = node.ledger().head(ContextId::CellScr).seq;
        // Arithmetic-only ROR requests are no longer evidence. A valid selector
        // must resolve an owner-installed population of admitted filing facts.
        // The exact source-backed interval, rank refusal, packet provenance and
        // packet restart assertions live in filing_ror.rs.
        let raw = raw_ror_args("C000412", 2024);
        let raw_refusal = node.dispatch(invoke("ratebase.screen", raw.clone(), None));
        assert_eq!(raw_refusal.exit, ExitCode::Usage);
        assert_eq!(raw_refusal.envelope.refusal().unwrap().code(), 201);
        assert!(!raw_refusal.envelope.data().contains_key("min_return_exact"));
        assert!(!raw_refusal.envelope.data().contains_key("screen_id"));
        let raw_record = node.dispatch(invoke("ratebase.screen.register", raw,
            Some(screen_key("rsc", "C000412", "ror_interval", 2024))));
        assert_eq!(raw_record.exit, ExitCode::Usage);
        assert_eq!(raw_record.envelope.refusal().unwrap().code(), 201);
        let wire = raw_record.envelope.encode_line().expect("encode raw-input refusal");
        assert_eq!(fpline_envelope::validate_ndjson(&wire).unwrap(), raw_record.envelope);

        for median in ["9/100", "1/10", "1/5"] {
            let mut request = ror_selector_args("C000412", 2024);
            request.insert("rank".into(), JsonValue::Bool(true));
            request.insert("comparison_median".into(), JsonValue::string(median));
            let refused = node.dispatch(invoke("ratebase.screen", request, None));
            assert_eq!(refused.exit, ExitCode::Usage);
            assert_eq!(refused.envelope.refusal().unwrap().code(), 201);
            assert!(!refused.envelope.data().contains_key("rank"));
        }
        let no_population = node.dispatch(invoke("ratebase.screen",
            ror_selector_args("C000412", 2024), None));
        assert_eq!(no_population.exit, ExitCode::DomainLaw);
        assert_eq!(no_population.envelope.refusal().unwrap().code(), 270);
        assert_eq!(node.ledger().head(ContextId::CellScr).seq, initial_scr);

        // BD-092: caller-supplied Kahn arithmetic refuses source selectors (as_of,
        // company_id, year) and durable CELL-SCR registration, remaining compute-only
        // without an evidence anchor.
        let mut kahn_with_selectors = kahn_screen_args("C000412", 2024);
        kahn_with_selectors.insert("as_of".into(), JsonValue::string(&anc1));
        let key = screen_key("rsc", "C000412", "kahn", 2024);
        let rejected_selectors = node.dispatch(invoke("ratebase.screen", kahn_with_selectors.clone(), None));
        assert_eq!(rejected_selectors.exit, ExitCode::Usage);
        assert_eq!(rejected_selectors.envelope.refusal().unwrap().code(), 201);

        let mut pure_kahn = kahn_screen_args("C000412", 2024);
        pure_kahn.remove("company_id");
        pure_kahn.remove("year");
        let pure = node.dispatch(invoke("ratebase.screen", pure_kahn.clone(), None));
        assert_eq!(pure.exit, ExitCode::Ok, "{}", pure.human);
        assert_eq!(pure.envelope.anchor(), None);
        assert!(!pure.envelope.data().contains_key("screen_id"));
        assert_eq!(pure.envelope.data()["input_source"], JsonValue::string("caller_supplied"));
        assert_eq!(pure.envelope.data()["independent_comparison"], JsonValue::Bool(false));
        assert_eq!(pure.envelope.data()["eligible_count"], JsonValue::unsigned(1));
        assert_eq!(pure.envelope.data()["retained_count"], JsonValue::unsigned(1));
        let mut implicit_write = pure_kahn;
        implicit_write.insert("record_screen".into(), JsonValue::Bool(true));
        let refused = node.dispatch(invoke("ratebase.screen", implicit_write, None));
        assert_eq!(refused.envelope.refusal().unwrap().code(), 201);
        let missing_key = node.dispatch(invoke("ratebase.screen.register", kahn_with_selectors.clone(), None));
        assert_eq!(missing_key.envelope.refusal().unwrap().code(), 201);
        let refused_register = node.dispatch(invoke("ratebase.screen.register", kahn_with_selectors, Some(key)));
        assert_eq!(refused_register.exit, ExitCode::DomainLaw, "{}", refused_register.human);
        assert_eq!(refused_register.envelope.refusal().unwrap().code(), 270);
        let recorded = node.ledger().head(ContextId::CellScr).seq;
        assert_eq!(recorded, initial_scr);

        let packet_args = |id: &str| BTreeMap::from([
            ("kind".into(), JsonValue::string("ratebase")),
            ("company_id".into(), JsonValue::string("C000412")),
            ("screen_ref".into(), JsonValue::string(id)),
        ]);
        let nonexistent = "rsc_0000000000000000";
        let pkt_bad_ref = node.dispatch(invoke("packet.prepare", packet_args(nonexistent),
            Some(screen_key("pkt", "C000412", nonexistent, 2024))));
        assert_eq!(pkt_bad_ref.exit, ExitCode::DomainLaw);
        assert_eq!(pkt_bad_ref.envelope.refusal().unwrap().code(), 201);
        assert_eq!(node.ledger().head(ContextId::CellScr).seq, recorded);

        let basis_screen = BTreeMap::from([
            ("company_id".into(), JsonValue::string("C000412")),
            ("year".into(), JsonValue::unsigned(2024)),
            ("recipe".into(), JsonValue::string("ceiling")),
            ("prior_units".into(), JsonValue::string("13906")),
            ("multiplier_millionths".into(), JsonValue::string("1014290")),
        ]);
        let basis_screen = node.dispatch(invoke("ratebase.screen.register", basis_screen,
            Some(screen_key("rsc", "C000412", "ceiling", 2024))));
        assert_eq!(basis_screen.exit, ExitCode::Usage);
        assert_eq!(basis_screen.envelope.refusal().unwrap().code(), 201);
        assert!(!basis_screen.envelope.data().contains_key("screen_id"));
        assert!(!basis_screen.envelope.data().contains_key("calculation_digest"));
        let before_refusal = node.ledger().head(ContextId::CellScr).seq;
        assert_eq!(before_refusal, recorded, "unverified scalar ceilings cannot become retained screens");

        // Untrusted monetary terms never reach the typed ROR arithmetic. Its
        // full-width overflow cases remain in the regscreen kernel tests.
        for terms in [
            vec![("adit_cents", "-1")],
            vec![("adit_cents", "0"), ("working_capital_cents", "1"),
                ("reg_assets_cents", "0"), ("reg_liabilities_cents", "0")],
            vec![("adit_cents", "0"), ("cwip_cents", "1")],
        ] {
            let mut overflow = raw_ror_args("C000412", 2024);
            overflow.insert("net_utility_plant_cents".into(), JsonValue::string(i128::MAX.to_string()));
            for (term, value) in terms {
                overflow.insert(term.into(), JsonValue::string(value));
            }
            let reply = node.dispatch(invoke("ratebase.screen", overflow, None));
            assert_eq!(reply.exit, ExitCode::Usage);
            assert_eq!(reply.envelope.refusal().unwrap().code(), 201);
            assert!(!reply.envelope.data().contains_key("c1_return_exact"));
            assert_eq!(node.ledger().head(ContextId::CellScr).seq, before_refusal);
        }

        // A completeness flag cannot turn supplied rate operands into sources.
        let pct_inc = node.dispatch(ServiceRequest {
            credential: admin_human.clone(),
            peer_uid: 602,
            audience: "fplined".into(),
            verb: "ratebase.screen".into(),
            args: BTreeMap::from([
                ("recipe".into(), JsonValue::string("pct")),
                ("require_complete".into(), JsonValue::Bool(true)),
                ("prior_rate_units".into(), JsonValue::string("10000")),
                ("proposed_rate_units".into(), JsonValue::string("11500")),
            ]),
            idempotency_key: None,
        });
        assert_eq!(pct_inc.exit, ExitCode::Usage);
        assert_eq!(pct_inc.envelope.refusal().unwrap().code(), 201);
        assert!(!pct_inc.envelope.data().contains_key("gap_pp_exact"));
        assert!(!pct_inc.envelope.data().contains_key("screen_id"));
        assert_eq!(node.ledger().head(ContextId::CellScr).seq, before_refusal);

        // Exercise the exact synthetic cohort via the compute verb. Oracle verification requires custody.
        let ka1 = node.dispatch(ServiceRequest {
            credential: admin_human.clone(),
            peer_uid: 602,
            audience: "fplined".into(),
            verb: "ratebase.kahn".into(),
            args: BTreeMap::from([
                ("ppi_base".into(), JsonValue::string("1")),
                ("ppi_end".into(), JsonValue::string("1")),
                (
                    "rows".into(),
                    JsonValue::Array(vec![JsonValue::Object(BTreeMap::from([
                        ("cid".into(), JsonValue::string("C000001")),
                        ("base_cost".into(), JsonValue::string("100")),
                        ("end_cost".into(), JsonValue::string("3200")),
                        ("base_barrel_miles".into(), JsonValue::string("1000")),
                        ("end_barrel_miles".into(), JsonValue::string("1000")),
                    ]))]),
                ),
            ]),
            idempotency_key: None,
        });
        assert_eq!(ka1.exit, ExitCode::Ok, "KA-RB-01 failed: {}", ka1.human);
        assert_eq!(ka1.envelope.data()["eligible_count"], JsonValue::unsigned(1));
        assert_eq!(ka1.envelope.data()["retained_count"], JsonValue::unsigned(1));
        let differential: f64 = ka1.envelope.data()["differential_pp"].as_str().unwrap().parse().unwrap();
        assert!((differential - 100.0).abs() <= 1e-6);

        let mut index_only = BTreeMap::from([
            ("ka_id".into(), JsonValue::string("KA-RB-02")),
            ("index_year".into(), JsonValue::unsigned(2026)),
        ]);
        let ka2 = node.dispatch(invoke("ratebase.known_answer", index_only.clone(), None));
        assert_eq!(ka2.exit, ExitCode::DomainLaw);
        assert_eq!(ka2.envelope.refusal().unwrap().code(), 270);
        index_only.extend([
            ("prior_units".into(), JsonValue::string("13906")),
            ("multiplier_millionths".into(), JsonValue::string("1014290")),
        ]);
        let supplied = node.dispatch(invoke("ratebase.known_answer", index_only, None));
        assert_eq!(supplied.envelope.refusal().unwrap().code(), 270);
        for oracle in ["nopr", "final"] {
            let selected = node.dispatch(invoke("ratebase.known_answer", BTreeMap::from([
                ("ka_id".into(), JsonValue::string("KA-RB-01")),
                ("oracle".into(), JsonValue::string(oracle)),
            ]), None));
            assert_eq!(selected.exit, ExitCode::DomainLaw);
            assert_eq!(selected.envelope.refusal().unwrap().code(), 270);
        }
        for ka_req in [
            BTreeMap::from([("ka_id".into(), JsonValue::string("KA-RB-01"))]),
            BTreeMap::from([
                ("ka_id".into(), JsonValue::string("KA-RB-01")),
                ("oracle".into(), JsonValue::string("rm26-6")),
            ]),
            BTreeMap::from([("ka_id".into(), JsonValue::string("KA-RB-02"))]),
        ] {
            let unconfigured = node.dispatch(invoke("ratebase.known_answer", ka_req, None));
            assert_eq!(unconfigured.exit, ExitCode::DomainLaw);
            assert_eq!(unconfigured.envelope.refusal().unwrap().code(), 270);
        }
        let exact_pct = node.dispatch(invoke("ratebase.pct", BTreeMap::from([
            ("prior_rate_units".into(), JsonValue::string("10000")),
            ("proposed_rate_units".into(), JsonValue::string("11500")),
            ("earlier_cos_cents".into(), JsonValue::string("1000000")),
            ("later_cos_cents".into(), JsonValue::string("1020000")),
        ]), None));
        assert_eq!(exact_pct.exit, ExitCode::Usage);
        assert_eq!(exact_pct.envelope.refusal().unwrap().code(), 201);
        assert!(!exact_pct.envelope.data().contains_key("gap_pp_exact"));
        assert!(!exact_pct.envelope.data().contains_key("disposition"));
        assert!(!exact_pct.envelope.data().contains_key("screen_id"));
        assert_eq!(node.ledger().head(ContextId::CellScr).seq, before_refusal);

        // Keystone now resolves captured source bytes and selected filings.
        // Supplying numbers and plausible pins cannot bypass that source path.
        let mut cer_flows = Vec::with_capacity(24);
        let mut rec = 1u64;
        for month in 1u64..=12 {
            for product in ["heavy", "light"] {
                cer_flows.push(JsonValue::Object(BTreeMap::from([
                    ("record".into(), JsonValue::unsigned(rec)),
                    ("month".into(), JsonValue::unsigned(month)),
                    ("product".into(), JsonValue::string(product)),
                    ("daily_token".into(), JsonValue::string("50")),
                ])));
                rec += 1;
            }
        }
        let ka3_unpinned = node.dispatch(ServiceRequest {
            credential: admin_human.clone(),
            peer_uid: 602,
            audience: "fplined".into(),
            verb: "ratebase.screen".into(),
            args: BTreeMap::from([
                ("recipe".into(), JsonValue::string("keystone")),
                ("year".into(), JsonValue::unsigned(2023)),
                ("company".into(), JsonValue::string("TransCanada Keystone Pipeline, LP")),
                ("filed_barrels".into(), JsonValue::string("229578096")),
                ("cer_flows".into(), JsonValue::Array(cer_flows.clone())),
            ]),
            idempotency_key: None,
        });
        assert_eq!(ka3_unpinned.exit, ExitCode::Usage);
        assert_eq!(ka3_unpinned.envelope.refusal().unwrap().code(), 201);

        let mut keystone_inputs = BTreeMap::from([
                ("recipe".into(), JsonValue::string("keystone")),
                ("year".into(), JsonValue::unsigned(2023)),
                ("company".into(), JsonValue::string("TransCanada Keystone Pipeline, LP")),
                ("filed_barrels".into(), JsonValue::string("229578096")),
                ("source_sha256".into(), JsonValue::string("11".repeat(32))),
                ("receipt_digest".into(), JsonValue::string("22".repeat(32))),
                ("cer_flows".into(), JsonValue::Array(cer_flows)),
        ]);
        let ka3 = node.dispatch(invoke("ratebase.screen", keystone_inputs.clone(), None));
        assert_eq!(ka3.exit, ExitCode::Usage);
        assert_eq!(ka3.envelope.refusal().unwrap().code(), 201);
        assert!(!ka3.envelope.data().contains_key("within_one_percent"));
        assert!(!ka3.envelope.data().contains_key("ka_id"));
        keystone_inputs.insert("ka_id".into(), JsonValue::string("KA-RB-03"));
        let blocked = node.dispatch(invoke("ratebase.known_answer", keystone_inputs, None));
        assert_eq!(blocked.exit, ExitCode::DomainLaw);
        assert_eq!(blocked.envelope.refusal().unwrap().code(), 270);
        assert!(blocked.human.contains("BD-080"));
        assert!(!blocked.envelope.data().contains_key("within_one_percent"));

        // Page 520 compute still requires pins. Caller operands and pins cannot certify KA-RB-04.
        let ka4_unpinned = node.dispatch(ServiceRequest {
            credential: admin_human.clone(),
            peer_uid: 602,
            audience: "fplined".into(),
            verb: "ratebase.screen".into(),
            args: BTreeMap::from([
                ("recipe".into(), JsonValue::string("census")),
                (
                    "filings".into(),
                    JsonValue::Array(vec![JsonValue::Object(BTreeMap::from([
                        ("cid".into(), JsonValue::string("C000118")),
                        ("year".into(), JsonValue::unsigned(2024)),
                    ]))]),
                ),
            ]),
            idempotency_key: None,
        });
        assert_eq!(ka4_unpinned.exit, ExitCode::Usage);
        assert_eq!(ka4_unpinned.envelope.refusal().unwrap().code(), 201);

        let mut census_inputs = BTreeMap::from([
                ("recipe".into(), JsonValue::string("census")),
                ("snapshot_sha256".into(), JsonValue::string("33".repeat(32))),
                ("linkbase_sha256".into(), JsonValue::string("44".repeat(32))),
                ("tolerance_sha256".into(), JsonValue::string("55".repeat(32))),
                (
                    "filings".into(),
                    JsonValue::Array(vec![JsonValue::Object(BTreeMap::from([
                        ("cid".into(), JsonValue::string("C000118")),
                        ("year".into(), JsonValue::unsigned(2024)),
                        ("system".into(), JsonValue::string("mainline")),
                        ("filing_id".into(), JsonValue::string("fil-520-1")),
                        ("source_sha256".into(), JsonValue::string("66".repeat(32))),
                        ("receipts_16".into(), JsonValue::string("1000000")),
                        ("deliveries_30".into(), JsonValue::string("995000")),
                        ("lauf_32".into(), JsonValue::string("5000")),
                        ("filed_total_34".into(), JsonValue::string("1000000")),
                    ]))]),
                ),
        ]);
        let ka4 = node.dispatch(invoke("ratebase.screen", census_inputs.clone(), None));
        assert_eq!(ka4.exit, ExitCode::Ok, "KA-RB-04 failed: {}", ka4.human);
        assert_eq!(ka4.envelope.data()["row_count"], JsonValue::unsigned(1));
        assert_eq!(
            ka4.envelope.data()["complete_receipts"].get("matched"),
            Some(&JsonValue::unsigned(1))
        );
        assert!(!ka4.envelope.data().contains_key("ka_id"));
        census_inputs.insert("ka_id".into(), JsonValue::string("KA-RB-04"));
        let blocked = node.dispatch(invoke("ratebase.known_answer", census_inputs, None));
        assert_eq!(blocked.exit, ExitCode::DomainLaw);
        assert_eq!(blocked.envelope.refusal().unwrap().code(), 270);
        assert!(blocked.human.contains("BD-083"));
        assert!(!blocked.envelope.data().contains_key("complete_receipts"));
    }

    // 5. Real OS post-commit 505 Indeterminate fault injection (`EISDIR` on idempotency.json):
    //    Call 1 commits CELL-DEC seq once and returns 505 (exit 9, log.show CELL-DEC);
    //    Call 2 (same process, same key, same body) replays Ok without advancing CELL-DEC;
    //    Call 3 (same process, same key, changed body) refuses 560 without advancing CELL-DEC!
    let idem_file = dir.join("idempotency/idempotency.json");
    let _ = fs::remove_file(&idem_file);
    fs::create_dir_all(&idem_file).expect("seed EISDIR directory at idempotency.json");
    let seq_before_fault = node.ledger().head(ContextId::CellDec).seq;
    let fault_key = "fpline1:sho.deptest.1:odr:m0:open-002:2026-12-03:g1";
    let fault_args = BTreeMap::from([
        ("open_id".into(), JsonValue::string("OPEN-002")),
        ("decision".into(), JsonValue::string("Post-commit 505 fault test.")),
        ("decided_at".into(), JsonValue::string("2026-12-03")),
        ("evidence".into(), JsonValue::string(hash(b"ev-505").to_hex())),
    ]);
    let fault_1 = node.dispatch(ServiceRequest {
        credential: owner_human.clone(),
        peer_uid: 601,
        audience: "fplined".into(),
        verb: "open.resolve".into(),
        args: fault_args.clone(),
        idempotency_key: Some(fault_key.into()),
    });
    assert_eq!(fault_1.exit, ExitCode::Indeterminate, "expected 505 Indeterminate: {}", fault_1.human);
    assert_eq!(fault_1.envelope.refusal().unwrap().code(), 505);
    assert_eq!(fault_1.envelope.next_actions()[0].verb_id(), Some("log.show"));
    assert_eq!(
        fault_1.envelope.next_actions()[0].args().get("context"),
        Some(&JsonValue::string("CELL-DEC"))
    );
    assert_eq!(
        node.ledger().head(ContextId::CellDec).seq,
        seq_before_fault + 1,
        "CELL-DEC must advance exactly once"
    );

    let fault_2_replay = node.dispatch(ServiceRequest {
        credential: owner_human.clone(),
        peer_uid: 601,
        audience: "fplined".into(),
        verb: "open.resolve".into(),
        args: fault_args,
        idempotency_key: Some(fault_key.into()),
    });
    assert_eq!(fault_2_replay.exit, ExitCode::Ok, "same-process replay after 505 must succeed");
    assert_eq!(fault_2_replay.envelope.data()["already_prepared"], JsonValue::Bool(true));
    assert_eq!(
        node.ledger().head(ContextId::CellDec).seq,
        seq_before_fault + 1,
        "same-process replay after 505 must NOT append a second CELL-DEC sequence"
    );

    let fault_3_conflict = node.dispatch(ServiceRequest {
        credential: owner_human.clone(),
        peer_uid: 601,
        audience: "fplined".into(),
        verb: "open.resolve".into(),
        args: BTreeMap::from([
            ("open_id".into(), JsonValue::string("OPEN-002")),
            ("decision".into(), JsonValue::string("Changed body after 505")),
            ("decided_at".into(), JsonValue::string("2026-12-03")),
            ("evidence".into(), JsonValue::string(hash(b"ev-505-diff").to_hex())),
        ]),
        idempotency_key: Some(fault_key.into()),
    });
    assert_eq!(fault_3_conflict.exit, ExitCode::Conflict);
    assert_eq!(fault_3_conflict.envelope.refusal().unwrap().code(), 560);
    assert_eq!(
        node.ledger().head(ContextId::CellDec).seq,
        seq_before_fault + 1,
        "changed-body retry after 505 must NOT append a second CELL-DEC sequence"
    );
    let _ = fs::remove_dir(&idem_file);

    // 6. Restart persistence for CELL-DEC ODR & idempotency recovery even if idempotency.json is absent!
    drop(node);
    let mut restarted = ServiceNode::open(
        ProcessRole::Daemon,
        &dir,
        shadow_world(),
        secret,
        Some(&wording_toml()),
    )
    .expect("reopen node after odr commit");
    let owner_re = restarted.sessions_mut().issue(
        "owner-human",
        BTreeSet::from([
            ServiceRoleCap::PublicRead,
            ServiceRoleCap::OperatorRead,
            ServiceRoleCap::Owner,
        ]),
        CallerSurface::InteractiveHuman,
        "fplined",
        601,
    );
    let explain_after = restarted.dispatch(ServiceRequest {
        credential: owner_re.clone(),
        peer_uid: 601,
        audience: "fplined".into(),
        verb: "explain.id".into(),
        args: BTreeMap::from([("id".into(), JsonValue::string(&odr_id))]),
        idempotency_key: None,
    });
    assert_eq!(explain_after.exit, ExitCode::Ok);
    assert_eq!(explain_after.envelope.data()["found_live"], JsonValue::Bool(true));

    // Replaying the same CELL-DEC idempotency key with a changed body STILL returns 560 after crash recovery!
    let crash_conflict = restarted.dispatch(ServiceRequest {
        credential: owner_re,
        peer_uid: 601,
        audience: "fplined".into(),
        verb: "open.resolve".into(),
        args: BTreeMap::from([
            ("open_id".into(), JsonValue::string("OPEN-001")),
            ("decision".into(), JsonValue::string("Changed after restart")),
            ("evidence".into(), JsonValue::string(hash(b"ev5").to_hex())),
        ]),
        idempotency_key: Some(scoped_key.into()),
    });
    assert_eq!(crash_conflict.exit, ExitCode::Conflict);
    assert_eq!(crash_conflict.envelope.refusal().unwrap().code(), 560);
}

#[test]
fn bd_047_retains_filing_and_open_cuts_after_restart() {
    let dir = scratch_dir("bd047-retained-anchors");
    let secret = *hash(b"bd047-retained-anchors").as_bytes();
    let roles = BTreeSet::from([
        ServiceRoleCap::PublicRead, ServiceRoleCap::OperatorRead,
        ServiceRoleCap::FilingWrite, ServiceRoleCap::Owner,
    ]);
    let mut node = ServiceNode::open(ProcessRole::Daemon, &dir, shadow_world(), secret, None).unwrap();
    let credential = node.sessions_mut().issue(
        "owner", roles.clone(), CallerSurface::InteractiveHuman, "fplined", 501,
    );
    let invoke = |verb: &str, args, idempotency_key| ServiceRequest {
        credential: credential.clone(),
        peer_uid: 501,
        audience: "fplined".into(),
        verb: verb.into(),
        args,
        idempotency_key,
    };
    let filing = |amount| BTreeMap::from([
        ("fact_id".into(), JsonValue::string("ff_retained_cut")),
        ("company_id".into(), JsonValue::string("C000118")),
        ("amount_mantissa".into(), JsonValue::string(amount)),
    ]);
    let old = node.dispatch(invoke("filing.ingest", filing("10000"), None));
    assert_eq!(old.exit, ExitCode::Ok, "{}", old.human);
    let old_id = old.envelope.anchor().unwrap();
    let get_old = || invoke("filing.get", BTreeMap::from([
        ("fact_id".into(), JsonValue::string("ff_retained_cut")),
        ("as_of".into(), JsonValue::string(old_id)),
    ]), None);
    let before = node.dispatch(get_old());
    assert_eq!(before.exit, ExitCode::Ok, "{}", before.human);
    assert_eq!(before.envelope.data()["amount_mantissa"], JsonValue::string("10000"));

    let show_old = || invoke("open.show", BTreeMap::from([
        ("open_id".into(), JsonValue::string("OPEN-010")),
        ("as_of".into(), JsonValue::string(old_id)),
    ]), None);
    let open_before = node.dispatch(show_old());
    assert_eq!(open_before.exit, ExitCode::Ok, "{}", open_before.human);
    assert_eq!(open_before.envelope.data()["effective_status"], JsonValue::string("open"));

    #[cfg(feature = "m0")]
    let refused_kahn_register = {
        let mut args = kahn_screen_args("C000118", 2025);
        args.insert("as_of".into(), JsonValue::string(old_id));
        let key = screen_key("rsc", "C000118", "kahn", 2025);
        let screen = node.dispatch(invoke("ratebase.screen.register", args.clone(), Some(key.clone())));
        assert_eq!(screen.exit, ExitCode::DomainLaw, "{}", screen.human);
        assert_eq!(screen.envelope.refusal().unwrap().code(), 270);
        assert_eq!(node.ledger().head(ContextId::CellScr).seq, 0);
        (args, key)
    };

    let new = node.dispatch(invoke("filing.ingest", filing("20000"), None));
    assert_eq!(new.exit, ExitCode::Ok, "{}", new.human);
    let resolved = node.dispatch(invoke("open.resolve", BTreeMap::from([
        ("open_id".into(), JsonValue::string("OPEN-010")),
        ("decided_at".into(), JsonValue::string("2001-01-01")),
        ("decision".into(), JsonValue::string("Enable collection under this test decision.")),
        ("evidence".into(), JsonValue::string(hash(b"bd047-cut-test-evidence").to_hex())),
    ]), Some(format!("fpline1:{}:odr:OPEN-010:decision:NT:g0", shadow_world()))));
    assert_eq!(resolved.exit, ExitCode::Ok, "{}", resolved.human);

    let odr_id = resolved.envelope.data()["odr_id"].as_str().unwrap();
    let new_id = resolved.envelope.anchor().unwrap();
    drop(node);
    let mut reopened = ServiceNode::open(ProcessRole::Daemon, &dir, shadow_world(), secret, None).unwrap();
    let fresh = reopened.sessions_mut().issue("owner", roles, CallerSurface::InteractiveHuman, "fplined", 501);
    let after_restart = |request: ServiceRequest| ServiceRequest { credential: fresh.clone(), ..request };
    let retained = reopened.dispatch(after_restart(get_old()));
    assert_eq!(retained.exit, ExitCode::Ok, "{}", retained.human);
    assert_eq!(retained.envelope.anchor(), Some(old_id));
    assert_eq!(retained.envelope.data()["amount_mantissa"], JsonValue::string("10000"));
    assert_eq!(retained.envelope.data()["vintage"], JsonValue::unsigned(1));
    assert_eq!(retained.envelope.data()["cut_anchor_digest"], before.envelope.data()["cut_anchor_digest"]);
    let open_retained = reopened.dispatch(after_restart(show_old()));
    assert_eq!(open_retained.exit, ExitCode::Ok, "{}", open_retained.human);
    assert_eq!(open_retained.envelope.data()["effective_status"], JsonValue::string("open"));
    assert_eq!(open_retained.envelope.data()["as_of_unix_seconds"], open_before.envelope.data()["as_of_unix_seconds"]);

    let explain = |cut| after_restart(invoke("explain.id", BTreeMap::from([
        ("id".into(), JsonValue::string(odr_id)),
        ("as_of".into(), JsonValue::string(cut)),
    ]), None));
    assert_eq!(reopened.dispatch(explain(old_id)).envelope.refusal().unwrap().code(), 201);
    let found = reopened.dispatch(explain(new_id));
    assert_eq!(found.exit, ExitCode::Ok, "{}", found.human);
    assert_eq!(found.envelope.anchor(), Some(new_id));
    assert_eq!(found.envelope.data()["kind"], JsonValue::string("owner_decision"));

    #[cfg(feature = "m0")]
    {
        let head_before = reopened.ledger().head(ContextId::CellScr).seq;
        assert_eq!(head_before, 0, "compute-only Kahn registration writes no CELL-SCR batch");
        let (args, key) = refused_kahn_register;
        let retry = reopened.dispatch(after_restart(invoke("ratebase.screen.register", args, Some(key))));
        assert_eq!(retry.exit, ExitCode::DomainLaw, "{}", retry.human);
        assert_eq!(retry.envelope.refusal().unwrap().code(), 270);
        assert_eq!(reopened.ledger().head(ContextId::CellScr).seq, head_before);
    }
}

#[test]
fn bd_047_open_dates_and_supersession_govern_the_effective_approval() {
    let dir = scratch_dir("bd047-open-effective");
    let secret = *hash(b"bd047-open-effective").as_bytes();
    let mut node = ServiceNode::open(ProcessRole::Daemon, &dir, shadow_world(), secret, None).unwrap();
    let credential = node.sessions_mut().issue("owner", BTreeSet::from([
        ServiceRoleCap::PublicRead, ServiceRoleCap::OperatorRead, ServiceRoleCap::Owner,
    ]), CallerSurface::InteractiveHuman, "fplined", 501);
    let invoke = |verb: &str, args, idempotency_key| ServiceRequest {
        credential: credential.clone(),
        peer_uid: 501,
        audience: "fplined".into(),
        verb: verb.into(),
        args,
        idempotency_key,
    };
    let input = |when| BTreeMap::from([
        ("open_id".into(), JsonValue::string("OPEN-010")),
        ("decided_at".into(), JsonValue::string(when)),
        ("decision".into(), JsonValue::string("Enable fixture collection within the recorded scope.")),
        ("evidence".into(), JsonValue::string(hash(b"bd047-decision-test-evidence").to_hex())),
    ]);
    let key = |generation| Some(format!("fpline1:{}:odr:OPEN-010:decision:NT:g{generation}", shadow_world()));
    let first = node.dispatch(invoke("open.resolve", input("2026-01-01"), key(0)));
    assert_eq!(first.exit, ExitCode::Ok, "{}", first.human);
    let first_id = first.envelope.data()["odr_id"].as_str().unwrap();
    let first_cut = first.envelope.anchor().unwrap();

    let mut next = input("2026-03-01");
    next.insert("supersedes".into(), JsonValue::string(first_id));
    next.insert("scope".into(), JsonValue::string("named-fixture"));
    next.insert("expires_at".into(), JsonValue::string("2026-06-01"));
    let second = node.dispatch(invoke("open.resolve", next.clone(), key(1)));
    assert_eq!(second.exit, ExitCode::Ok, "{}", second.human);
    let final_seq = node.ledger_mut().head(ContextId::CellDec).seq;
    next.insert("supersedes".into(), JsonValue::string("odr_missing"));
    let invalid = node.dispatch(invoke("open.resolve", next, key(2)));
    assert_eq!(invalid.envelope.refusal().unwrap().code(), 201);
    assert_eq!(node.ledger_mut().head(ContextId::CellDec).seq, final_seq);

    let show_at = |date: &str, cut: Option<&str>| {
        let mut args = BTreeMap::from([
            ("open_id".into(), JsonValue::string("OPEN-010")),
            ("as_of_date".into(), JsonValue::string(date)),
        ]);
        if let Some(cut) = cut {
            args.insert("as_of".into(), JsonValue::string(cut));
        }
        invoke("open.show", args, None)
    };
    let before_decision = node.dispatch(show_at("2025-12-31", None));
    assert_eq!(before_decision.exit, ExitCode::Ok);
    assert_eq!(before_decision.envelope.data()["effective_status"], JsonValue::string("open"));
    assert_eq!(before_decision.envelope.data()["decision_count"], JsonValue::unsigned(0));
    let before_successor = node.dispatch(show_at("2026-02-01", None));
    assert_eq!(before_successor.envelope.data()["closed_by"], JsonValue::string(first_id));
    let narrowed = node.dispatch(show_at("2026-04-01", None));
    assert_eq!(narrowed.envelope.data()["effective_status"], JsonValue::string("partial"));
    assert_eq!(narrowed.envelope.data()["closed_by"], JsonValue::Null);
    assert_eq!(narrowed.envelope.data()["active_scopes"], JsonValue::Array(vec![JsonValue::string("named-fixture")]));
    let older_cut = node.dispatch(show_at("2026-04-01", Some(first_cut)));
    assert_eq!(older_cut.envelope.data()["closed_by"], JsonValue::string(first_id));
    let expired = node.dispatch(show_at("2026-07-01", None));
    assert_eq!(expired.envelope.data()["effective_status"], JsonValue::string("open"));
    assert_eq!(expired.envelope.data()["expired_decision_count"], JsonValue::unsigned(1));

    let now = || SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs();
    let current_start = now();
    let live = node.dispatch(invoke("open.show", BTreeMap::from([
        ("open_id".into(), JsonValue::string("OPEN-010")),
    ]), None));
    let JsonValue::Number(seconds) = &live.envelope.data()["as_of_unix_seconds"] else {
        panic!("missing live evaluation time");
    };
    assert!((current_start..=now()).contains(&seconds.parse().unwrap()));
    let mut implicit_timestamp = input("unused");
    implicit_timestamp.remove("decided_at");
    let implicit = node.dispatch(invoke("open.resolve", implicit_timestamp, key(3)));
    assert_eq!(implicit.exit, ExitCode::Ok, "{}", implicit.human);
    let stamp = implicit.envelope.data()["decided_at"].as_str().unwrap();
    let seconds = fpline_registry::open_queue::parse_iso_timestamp_unix_secs(stamp).unwrap();
    assert!((current_start..=now()).contains(&(seconds as u64)));
}

#[test]
fn bd_047_open_reads_stop_at_last_published_anchor_after_archive_failure() {
    let dir = scratch_dir("bd047-anchor-publication-fault");
    let secret = *hash(b"bd047-anchor-publication-fault").as_bytes();
    let roles = BTreeSet::from([ServiceRoleCap::PublicRead, ServiceRoleCap::OperatorRead, ServiceRoleCap::Owner]);
    let mut node = ServiceNode::open(ProcessRole::Daemon, &dir, shadow_world(), secret, None).unwrap();
    let credential = node.sessions_mut().issue(
        "owner", roles.clone(), CallerSurface::InteractiveHuman, "fplined", 501,
    );
    let invoke = |verb: &str, args, idempotency_key| ServiceRequest {
        credential: credential.clone(),
        peer_uid: 501,
        audience: "fplined".into(),
        verb: verb.into(),
        args,
        idempotency_key,
    };
    let show_args = || BTreeMap::from([("open_id".into(), JsonValue::string("OPEN-010"))]);
    let before = node.dispatch(invoke("open.show", show_args(), None));
    assert_eq!(before.exit, ExitCode::Ok);
    assert_eq!(before.envelope.data()["effective_status"], JsonValue::string("open"));
    let old_anchor = before.envelope.anchor().unwrap();
    let next = old_anchor.strip_prefix("anc_").unwrap().parse::<u64>().unwrap() + 1;
    let blocked_path = dir.join("ops").join(format!("anc_{next:016}.json"));
    fs::create_dir(&blocked_path).expect("occupy the next archive file with a directory");

    let head_before = node.ledger().head(ContextId::CellDec).seq;
    let write = node.dispatch(invoke("open.resolve", BTreeMap::from([
        ("open_id".into(), JsonValue::string("OPEN-010")),
        ("decision".into(), JsonValue::string("Enable the fixture collection.")),
        ("decided_at".into(), JsonValue::string("2001-01-01")),
        ("evidence".into(), JsonValue::string(hash(b"archive-fault-fixture").to_hex())),
    ]), Some(format!("fpline1:{}:odr:OPEN-010:decision:NT:g0", shadow_world()))));
    assert_eq!(write.exit, ExitCode::Indeterminate, "{}", write.human);
    assert_eq!(write.envelope.refusal().unwrap().code(), 505);
    assert!(write.human.contains("anchor publish failed"));
    assert_eq!(node.ledger().head(ContextId::CellDec).seq, head_before + 1);

    let live = node.dispatch(invoke("open.show", show_args(), None));
    let mut pinned_args = show_args();
    pinned_args.insert("as_of".into(), JsonValue::string(old_anchor));
    let pinned = node.dispatch(invoke("open.show", pinned_args, None));
    for reply in [&live, &pinned] {
        assert_eq!(reply.exit, ExitCode::Ok, "{}", reply.human);
        assert_eq!(reply.envelope.anchor(), Some(old_anchor));
        assert_eq!(reply.envelope.data()["effective_status"], JsonValue::string("open"));
        assert_eq!(reply.envelope.data()["decision_count"], JsonValue::unsigned(0));
    }

    drop(node);
    fs::rename(&blocked_path, blocked_path.with_extension("blocked")).expect("clear archive fault");
    let mut reopened = ServiceNode::open(ProcessRole::Daemon, &dir, shadow_world(), secret, None).unwrap();
    let credential = reopened.sessions_mut().issue("owner", roles, CallerSurface::InteractiveHuman, "fplined", 501);
    let live = reopened.dispatch(ServiceRequest { credential, ..invoke("open.show", show_args(), None) });
    assert_eq!(live.exit, ExitCode::Ok, "{}", live.human);
    assert_ne!(live.envelope.anchor(), Some(old_anchor));
    assert_eq!(live.envelope.data()["effective_status"], JsonValue::string("resolved"));
    assert_eq!(live.envelope.data()["decision_count"], JsonValue::unsigned(1));
    assert_eq!(reopened.ledger().head(ContextId::CellDec).seq, head_before + 1);
}

#[test]
fn fplined_production_binary_issues_0600_owner_credential_and_resolves_open_item_over_socket() {
    use std::os::unix::fs::PermissionsExt;
    use std::process::Command;

    let dir = scratch_dir("fplined_owner_bin");
    let sock_dir = SocketTestDir::new();
    let sock = sock_dir.socket_path();
    let op_cred = dir.join("operator.cred.json");
    let owner_cred = dir.join("owner.cred.json");

    let mut child = Command::new(env!("CARGO_BIN_EXE_fplined"))
        .args([
            "--role",
            "daemon",
            "--data-dir",
            dir.to_str().unwrap(),
            "--socket",
            sock.to_str().unwrap(),
            "--credential-out",
            op_cred.to_str().unwrap(),
            "--owner-credential-out",
            owner_cred.to_str().unwrap(),
            "--max-requests",
            "2",
        ])
        .spawn()
        .expect("spawn fplined");

    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    while (!owner_cred.is_file() || !sock.exists()) && std::time::Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(25));
    }
    assert!(owner_cred.is_file(), "fplined must write --owner-credential-out");
    let mode = fs::metadata(&owner_cred).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o600, "owner credential file must be 0o600");

    let cred_doc = fpline_envelope::json::parse(&fs::read(&owner_cred).unwrap()).unwrap();
    let cred_id = cred_doc.get("credential_id").unwrap().as_str().unwrap().to_owned();
    let token = cred_doc.get("token").unwrap().as_str().unwrap().to_owned();
    let peer_uid_val = cred_doc.get("peer_uid").cloned().unwrap_or(JsonValue::unsigned(0));

    let send_req = |verb: &str, args: BTreeMap<String, JsonValue>, idem: Option<&str>| -> JsonValue {
        let mut stream = UnixStream::connect(&sock).expect("connect fplined unix socket");
        let req = JsonValue::Object(BTreeMap::from([
            ("credential_id".into(), JsonValue::string(&cred_id)),
            ("token".into(), JsonValue::string(&token)),
            ("peer_uid".into(), peer_uid_val.clone()),
            ("audience".into(), JsonValue::string("fplined")),
            ("verb".into(), JsonValue::string(verb)),
            ("args".into(), JsonValue::Object(args)),
            (
                "idempotency_key".into(),
                idem.map_or(JsonValue::Null, JsonValue::string),
            ),
        ]));
        let mut bytes = fpline_envelope::json::encode(&req).unwrap();
        bytes.push(b'\n');
        stream.write_all(&bytes).unwrap();
        stream.flush().unwrap();
        let mut line = String::new();
        BufReader::new(stream).read_line(&mut line).unwrap();
        fpline_envelope::json::parse(line.trim_end().as_bytes()).unwrap()
    };

    // 1. Live open.list over Unix socket with production owner credential.
    let list_reply = send_req(
        "open.list",
        BTreeMap::from([("owner".into(), JsonValue::Bool(true))]),
        None,
    );
    assert_eq!(list_reply.get("exit"), Some(&JsonValue::unsigned(0)));
    let snapshot = dir.join("public-snapshot.json");
    let before = fs::read(&snapshot);

    // 2. Live open.resolve over Unix socket with production owner credential & canonical key!
    let resolve_reply = send_req(
        "open.resolve",
        BTreeMap::from([
            ("open_id".into(), JsonValue::string("OPEN-001")),
            ("decision".into(), JsonValue::string("Production owner binary resolve.")),
            ("decided_at".into(), JsonValue::string("2026-12-03")),
            ("evidence".into(), JsonValue::string(hash(b"prod-owner-ev").to_hex())),
            ("gates_rerun".into(), JsonValue::string("GATE-OPEN-01")),
        ]),
        Some("fpline1:sho.deplocal.1:odr:m0:open-001:2026-12-03:g1"),
    );
    assert_eq!(
        resolve_reply.get("exit"),
        Some(&JsonValue::unsigned(0)),
        "production fplined open.resolve failed: {resolve_reply:?}"
    );
    let odr_id = resolve_reply
        .get("envelope")
        .and_then(|e| e.get("data"))
        .and_then(|d| d.get("odr_id"))
        .and_then(JsonValue::as_str)
        .expect("production odr_id");
    assert!(odr_id.starts_with("odr_"));

    let status = child.wait().expect("wait fplined exit after max_requests=2");
    assert!(status.success(), "fplined must exit 0 after serving max_requests");
    // No explicit export request was made. Verify the two serving-loop
    // checkpoints independently against the actual read and write replies.
    let before = json::parse(&before.expect("startup public snapshot")).unwrap();
    let after = json::parse(&fs::read(&snapshot).expect("updated public snapshot")).unwrap();
    assert_ne!(before.get("anchor"), after.get("anchor"));
    for (snap, reply) in [(&before, &list_reply), (&after, &resolve_reply)] {
        let JsonValue::Object(fields) = snap else { panic!("expected public metadata") };
        assert_eq!(fields.len(), 4);
        let cut = reply.get("envelope").unwrap().get("anchor").unwrap().as_str().unwrap();
        assert_eq!(snap.get("anchor"), Some(&JsonValue::string(cut)));
        assert_eq!(snap.get("lane"), Some(&JsonValue::string("public")));
        assert_eq!(snap.get("stale"), Some(&JsonValue::Bool(true)));
        assert!(matches!(snap.get("projection_backend").and_then(JsonValue::as_str), Some("segments-only" | "fsqlite")));
    }
}
