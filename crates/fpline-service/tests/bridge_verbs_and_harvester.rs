//! End-to-end service tests for BD-955 (warm checkpoints), BD-097/BD-310 (CELL-GATE & OB-M0-STOP),
//! BD-048/BD-096 (question runner & NS-10 orient), and BD-953 (governed loopback harvester).

#[cfg(feature = "m0")]
mod loopback_policy;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
#[cfg(feature = "m0")]
use std::io::{Read, Write};
#[cfg(feature = "m0")]
use std::net::TcpListener;
use std::path::{Path, PathBuf};
#[cfg(feature = "m0")]
use std::sync::Arc;
#[cfg(feature = "m0")]
use std::sync::atomic::{AtomicUsize, Ordering};
#[cfg(feature = "m0")]
use std::thread;
use std::time::{SystemTime, UNIX_EPOCH};

use fpline_core::{DeploymentId, Opid, WorldId};
#[cfg(feature = "m0")]
#[path = "support/ratebase_closure.rs"]
mod ratebase_closure;
#[cfg(feature = "m0")]
mod gate_inputs;
use fpline_envelope::{ExitCode, JsonValue, json};
use fpline_service::{
    CallerSurface, ProcessRole, ServiceNode, ServiceRequest, ServiceRoleCap, SessionCredential,
};

fn temp_dir(tag: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let p = std::env::temp_dir().join(format!("fpline_svc_bridge_{tag}_{}_{nanos}", std::process::id()));
    fs::create_dir_all(&p).expect("create temp dir");
    p
}

fn test_world() -> WorldId {
    WorldId::ShadowOperator {
        deployment: DeploymentId::new("deplocal").expect("deployment"),
        opid: Opid::new(1).expect("opid"),
    }
}

fn open_node(dir: &Path) -> ServiceNode {
    ServiceNode::open(ProcessRole::Daemon, dir, test_world(), [7u8; 32], None).expect("open node")
}

fn call(
    node: &mut ServiceNode,
    cred: &SessionCredential,
    verb: &str,
    args: BTreeMap<String, JsonValue>,
    idem_key: Option<&str>,
) -> (ExitCode, JsonValue) {
    let reply = node.dispatch(ServiceRequest {
        credential: cred.clone(),
        peer_uid: 1000,
        audience: "fplined".into(),
        verb: verb.into(),
        args,
        idempotency_key: idem_key.map(ToOwned::to_owned),
    });
    let line = reply.envelope.encode_line().expect("encode envelope");
    let parsed = json::parse(line.trim_ascii_end()).expect("parse envelope");
    (reply.exit, parsed)
}

#[test]
fn warm_projection_checkpoint_restarts_warm_and_recovers_from_bitflip() {
    let dir = temp_dir("warm");
    let mut node = open_node(&dir);
    let roles: BTreeSet<ServiceRoleCap> = [
        ServiceRoleCap::PublicRead,
        ServiceRoleCap::OperatorRead,
        ServiceRoleCap::FilingWrite,
    ]
    .into_iter()
    .collect();
    let cred = node
        .sessions_mut()
        .issue("op1", roles.clone(), CallerSurface::InteractiveHuman, "fplined", 1000);

    let ingest_args = BTreeMap::from([
        ("fact_id".into(), JsonValue::string("ff_warm_001")),
        ("company_id".into(), JsonValue::string("C000118")),
        ("form_kind".into(), JsonValue::string("Form6")),
        ("report_year".into(), JsonValue::unsigned(2025)),
        ("schedule".into(), JsonValue::string("Page700")),
        ("line_code".into(), JsonValue::string("L9")),
        ("account".into(), JsonValue::string("400")),
        ("amount_mantissa".into(), JsonValue::string("150000")),
        ("amount_scale".into(), JsonValue::unsigned(2)),
        ("amount_unit".into(), JsonValue::string("USD")),
    ]);
    let (exit, _) = call(
        &mut node,
        &cred,
        "filing.ingest",
        ingest_args,
        Some("fpline1:sho.deplocal.1:fil:C000118:ff_warm_001:FY2025:g0"),
    );
    assert_eq!(exit, ExitCode::Ok);
    let digest_before = node.projection().canonical_digest().expect("digest before");
    let snap_path = dir.join("projection").join("snapshot.fproj");
    assert!(snap_path.is_file(), "warm snapshot must be persisted after filing.ingest");
    drop(node);

    // 1. Clean restart must warm-load without log replay.
    let mut reopened = open_node(&dir);
    assert_eq!(reopened.projection_warm_status(), "warm_snapshot");
    let cred2 = reopened
        .sessions_mut()
        .issue("op1", roles.clone(), CallerSurface::InteractiveHuman, "fplined", 1000);
    let (q_exit, q_env) = call(&mut reopened, &cred2, "filing.query", BTreeMap::new(), None);
    assert_eq!(q_exit, ExitCode::Ok);
    let rows = q_env.get("data").and_then(|d| d.get("rows"));
    assert!(matches!(rows, Some(JsonValue::Array(a)) if a.len() == 1));
    let _ = digest_before;
    drop(reopened);

    // 2. Single-byte corruption must reject warm checkpoint and deterministically rebuild from log.
    let mut bytes = fs::read(&snap_path).expect("read snapshot");
    bytes[24] ^= 0xFF;
    fs::write(&snap_path, &bytes).expect("write corrupted snapshot");
    let mut recovered = open_node(&dir);
    assert!(
        recovered.projection_warm_status().starts_with("rebuilt_from_log:"),
        "expected rebuilt_from_log after corruption, got {}",
        recovered.projection_warm_status()
    );
    let cred3 = recovered
        .sessions_mut()
        .issue("op1", roles, CallerSurface::InteractiveHuman, "fplined", 1000);
    let (q_exit2, q_env2) = call(&mut recovered, &cred3, "filing.query", BTreeMap::new(), None);
    assert_eq!(q_exit2, ExitCode::Ok);
    let rows2 = q_env2.get("data").and_then(|d| d.get("rows"));
    assert!(matches!(rows2, Some(JsonValue::Array(a)) if a.len() == 1));
}

#[test]
fn gate_authority_cell_gate_and_bd310_hard_stop_dispatch() {
    let dir = temp_dir("gate");
    let mut node = open_node(&dir);
    let pub_cred = node.sessions_mut().issue(
        "reader",
        BTreeSet::from([ServiceRoleCap::PublicRead]),
        CallerSurface::InteractiveHuman,
        "fplined",
        1000,
    );
    let ci_cred = node.sessions_mut().issue(
        "ci-bot",
        BTreeSet::from([ServiceRoleCap::PublicRead, ServiceRoleCap::CiGateRunner]),
        CallerSurface::Service,
        "fplined",
        1000,
    );
    let lead_cred = node.sessions_mut().issue(
        "lead-human",
        BTreeSet::from([ServiceRoleCap::PublicRead, ServiceRoleCap::LeadDecision]),
        CallerSurface::InteractiveHuman,
        "fplined",
        1000,
    );
    let mcp_lead = node.sessions_mut().issue(
        "lead-mcp",
        BTreeSet::from([ServiceRoleCap::PublicRead, ServiceRoleCap::LeadDecision]),
        CallerSurface::Mcp,
        "fplined",
        1000,
    );

    // 1. Non-CI cannot register a gate record (306 RoleNotHeld).
    let (ex, _) = call(
        &mut node,
        &pub_cred,
        "gate.register",
        BTreeMap::from([("gate_id".into(), JsonValue::string("GATE-RB-01"))]),
        Some("fpline1:sho.deplocal.1:gate:m0:GATE-RB-01:c1:g0"),
    );
    assert_eq!(ex, ExitCode::Authorization);

    // 2. CI registers adverse FAIL on GATE-RB-01 -> opens OB-M0-STOP and increments ka_rb_01_fix_cycle.
    let (ex_fail, fail_env) = call(
        &mut node,
        &ci_cred,
        "gate.register",
        BTreeMap::from([
            ("gate_id".into(), JsonValue::string("GATE-RB-01")),
            ("stage".into(), JsonValue::string("M0")),
            ("outcome".into(), JsonValue::string("FAIL")),
            ("reason".into(), JsonValue::string("seeded Kahn discrepancy")),
        ]),
        Some("fpline1:sho.deplocal.1:gate:m0:GATE-RB-01:fail1:g0"),
    );
    assert_eq!(ex_fail, ExitCode::Ok);
    let gtr_fail_id = fail_env
        .get("data")
        .and_then(|d| d.get("record_id"))
        .and_then(JsonValue::as_str)
        .expect("record_id")
        .to_owned();
    assert_eq!(
        fail_env.get("data").and_then(|d| d.get("ob_m0_stop_open")),
        Some(&JsonValue::Bool(true))
    );

    // 3. obligation.list --live shows OB-M0-STOP open.
    let (ex_ob, ob_env) = call(
        &mut node,
        &pub_cred,
        "obligation.list",
        BTreeMap::from([("live".into(), JsonValue::Bool(true))]),
        None,
    );
    assert_eq!(ex_ob, ExitCode::Ok);
    assert_eq!(
        ob_env.get("data").and_then(|d| d.get("open_count")),
        Some(&JsonValue::unsigned(1))
    );

    // 4. MCP surface cannot run gate.decision.register (309 MintSurface).
    let (ex_mcp, _) = call(
        &mut node,
        &mcp_lead,
        "gate.decision.register",
        BTreeMap::from([
            ("decision".into(), JsonValue::string("stop")),
            ("cite".into(), JsonValue::string(&gtr_fail_id)),
            ("reason".into(), JsonValue::string("T-0 diagnosis")),
        ]),
        Some("fpline1:sho.deplocal.1:dec:m0:GATE-RB-01:stop1:g0"),
    );
    assert_eq!(ex_mcp, ExitCode::Authorization);

    // 5. Lead cannot lift stop before a newer PASS on GATE-RB-01.
    let (ex_lift_early, _) = call(
        &mut node,
        &lead_cred,
        "gate.decision.register",
        BTreeMap::from([
            ("decision".into(), JsonValue::string("resume")),
            ("cite".into(), JsonValue::string(&gtr_fail_id)),
            ("reason".into(), JsonValue::string("premature lift")),
            ("lift_stop".into(), JsonValue::Bool(true)),
        ]),
        Some("fpline1:sho.deplocal.1:dec:m0:GATE-RB-01:lift0:g0"),
    );
    assert_eq!(ex_lift_early, ExitCode::DomainLaw);

    // 6. Lead records `stop` -> discharges OB-M0-STOP while delivery_stopped remains true; replay returns already_prepared.
    let stop_args = BTreeMap::from([
        ("decision".into(), JsonValue::string("stop")),
        ("cite".into(), JsonValue::string(&gtr_fail_id)),
        ("reason".into(), JsonValue::string("B5 T-0 hard stop acknowledged")),
    ]);
    let (ex_stop, stop_env) = call(
        &mut node,
        &lead_cred,
        "gate.decision.register",
        stop_args.clone(),
        Some("fpline1:sho.deplocal.1:dec:m0:GATE-RB-01:stop1:g0"),
    );
    assert_eq!(ex_stop, ExitCode::Ok);
    assert_eq!(
        stop_env.get("data").and_then(|d| d.get("ob_m0_stop_open")),
        Some(&JsonValue::Bool(false))
    );
    assert_eq!(
        stop_env.get("data").and_then(|d| d.get("delivery_stopped")),
        Some(&JsonValue::Bool(true))
    );
    let (ex_replay, replay_env) = call(
        &mut node,
        &lead_cred,
        "gate.decision.register",
        stop_args,
        Some("fpline1:sho.deplocal.1:dec:m0:GATE-RB-01:stop1:g0"),
    );
    assert_eq!(ex_replay, ExitCode::Ok);
    assert_eq!(
        replay_env.get("data").and_then(|d| d.get("already_prepared")),
        Some(&JsonValue::Bool(true))
    );

    // 7. gate.check invokes BD-397 evaluate_gates over M0.
    let (ex_chk, chk_env) = call(
        &mut node,
        &pub_cred,
        "gate.check",
        BTreeMap::from([
            ("milestone".into(), JsonValue::string("M0")),
            ("gate_id".into(), JsonValue::string("GATE-RB-01")),
        ]),
        None,
    );
    assert_eq!(ex_chk, ExitCode::Ok);
    assert_eq!(
        chk_env.get("data").and_then(|d| d.get("overall_pass")),
        Some(&JsonValue::Bool(false))
    );
}

#[test]
fn question_coverage_is_cumulative_and_declarations_never_execute() {
    let mut node = open_node(&temp_dir("qst_coverage"));
    let reader = node.sessions_mut().issue("reader", BTreeSet::from([ServiceRoleCap::PublicRead]),
        CallerSurface::Agent, "fplined", 1000);
    let heads = node.ledger().all_heads();
    for (through, expected) in [("M0", 0), ("M1", 2), ("M2", 5)] {
        let (exit, listing) = call(&mut node, &reader, "question.list", BTreeMap::from([
            ("milestone".into(), JsonValue::string(through)), ("coverage".into(), JsonValue::Bool(true)),
        ]), None);
        assert_eq!(exit, ExitCode::Ok);
        let JsonValue::Array(rows) = jpath(&listing, &["data", "questions"]) else { panic!() };
        assert_eq!(jpath(&listing, &["data", "coverage_through"]).as_str(), Some(through));
        assert!(rows.iter().any(|r| r.get("id").unwrap().as_str() == Some("Q-AGENT-03")));
        assert!(rows.iter().all(|r| !r.get("owner").unwrap().as_str().unwrap().is_empty()));
        assert_eq!(rows.iter().filter(|r| r.get("id").unwrap().as_str().unwrap().starts_with("Q-DEC-")).count(), expected);
    }
    let (bad, _) = call(&mut node, &reader, "question.list", BTreeMap::from([
        ("milestone".into(), JsonValue::string("M11")), ("coverage".into(), JsonValue::Bool(true)),
    ]), None);
    assert_eq!(bad, ExitCode::Usage);
    for id in ["Q-DEC-01", "Q-DEC-02", "Q-DEC-03", "Q-DEC-04", "Q-DEC-05"] {
        let args = BTreeMap::from([("question_id".into(), JsonValue::string(id))]);
        let (exit, show) = call(&mut node, &reader, "question.show", args.clone(), None);
        assert_eq!(exit, ExitCode::Ok);
        let card = jpath(&show, &["data", "card"]);
        assert_eq!(card.get("status").unwrap().as_str(), Some("declared"));
        assert!(card.get("access").unwrap().as_str().is_some());
        assert!(matches!(card.get("sources"), Some(JsonValue::Array(items)) if !items.is_empty()));
        let (exit, run) = call(&mut node, &reader, "question.run", args, None);
        assert_eq!(exit, if id == "Q-DEC-05" { ExitCode::Authorization } else { ExitCode::DomainLaw });
        assert!(run.get("data").unwrap().get("steps").is_none());
    }
    assert_eq!(node.ledger().all_heads(), heads);
}

#[test]
fn question_runner_stops_at_first_write_and_orient_returns_three_questions() {
    let dir = temp_dir("qst");
    let mut node = open_node(&dir);
    let cred = node.sessions_mut().issue(
        "agent-1",
        BTreeSet::from([ServiceRoleCap::PublicRead, ServiceRoleCap::OperatorRead]),
        CallerSurface::Agent,
        "fplined",
        1000,
    );

    // 1. Q-RATES-07 has record-before-prepare: must stop at ratebase.screen.register with zero authority writes.
    let heads = node.ledger().all_heads();
    for (key, bad) in [
        ("year", JsonValue::Bool(true)), ("year", JsonValue::Null),
        ("year", JsonValue::Array(vec![])), ("year", JsonValue::unsigned(4_294_969_320)),
        ("year", JsonValue::string("02024")), ("yeer", JsonValue::unsigned(2024)),
        ("company_id", JsonValue::string("C118")), ("company_id", JsonValue::unsigned(118)),
    ] {
        let (exit, refusal) = call(&mut node, &cred, "question.run", BTreeMap::from([
            ("question_id".into(), JsonValue::string("Q-RATES-07")), (key.into(), bad),
        ]), None);
        assert_eq!(exit, ExitCode::Usage);
        assert_eq!(jpath(&refusal, &["refusal", "code"]).as_str(), Some("FPLINE-REF-201"));
        assert!(refusal.get("data").unwrap().get("steps").is_none());
    }
    for (qid, field, invalid) in [
        ("Q-RATES-02", "screen_ref", "rsc_0123456789ABCDE0"),
        ("Q-RATES-02", "movement", " leading-space"),
        ("Q-REGR-01", "fact_id", "ff_0123456789abcdef"),
        ("Q-RATES-08", "registration_id", "rsc_0123456789abcdef"),
        ("Q-RATES-08", "registration_id", "fc_0123456789abcdef0"),
    ] {
        let mut args = BTreeMap::from([
            ("question_id".into(), JsonValue::string(qid)), (field.into(), JsonValue::string(invalid)),
        ]);
        if qid != "Q-RATES-08" {
            args.insert("company_id".into(), JsonValue::string("C001060"));
            args.insert("index_year".into(), JsonValue::unsigned(2025));
            if field != "movement" {
                args.insert("movement".into(), JsonValue::string("declared-movement"));
            }
        }
        let (exit, refusal) = call(&mut node, &cred, "question.run", args, None);
        assert_eq!(exit, ExitCode::Usage);
        assert_eq!(jpath(&refusal, &["refusal", "code"]).as_str(), Some("FPLINE-REF-201"));
        assert!(refusal.get("data").unwrap().get("steps").is_none());
    }
    let (ex7, env7) = call(
        &mut node,
        &cred,
        "question.run",
        BTreeMap::from([("question_id".into(), JsonValue::string("Q-RATES-07"))]),
        None,
    );
    assert_eq!(ex7, ExitCode::Ok);
    let d7 = env7.get("data").expect("data");
    assert_eq!(env7.get("next_actions"), Some(&JsonValue::Array(vec![])));
    let stop = d7.get("next_action").unwrap();
    assert_eq!(stop.get("disposition").unwrap().as_str(), Some("await_outcome"));
    assert!(stop.get("key_spec").is_none());
    assert_eq!(node.ledger().all_heads(), heads);
    assert_eq!(d7.get("authority_unchanged"), Some(&JsonValue::Bool(true)));
    assert_eq!(
        d7.get("next_action").and_then(|n| n.get("verb")).and_then(JsonValue::as_str),
        Some("ratebase.screen.register")
    );

    // 2. Q-AGENT-06 runs gate.list + gate.check read/compute steps cleanly.
    let (ex6, env6) = call(
        &mut node,
        &cred,
        "question.run",
        BTreeMap::from([("question_id".into(), JsonValue::string("Q-AGENT-06"))]),
        None,
    );
    assert_eq!(ex6, ExitCode::Ok);
    assert_eq!(
        env6.get("data").and_then(|d| d.get("authority_unchanged")),
        Some(&JsonValue::Bool(true))
    );

    // 3. Bare `fpline` orientation returns 3 eligible question run next_actions.
    let (exo, envo) = call(&mut node, &cred, "orient.show", BTreeMap::new(), None);
    assert_eq!(exo, ExitCode::Ok);
    let actions = envo.get("data").and_then(|d| d.get("next_actions"));
    assert!(matches!(actions, Some(JsonValue::Array(a)) if a.len() == 3));
    let public = node.sessions_mut().issue(
        "reader", BTreeSet::from([ServiceRoleCap::PublicRead]), CallerSurface::Agent, "fplined", 1000,
    );
    let heads = node.ledger().all_heads();
    for reader in [&cred, &public] {
        let (exit, orientation) = call(&mut node, reader, "world.show", BTreeMap::new(), None);
        assert_eq!(exit, ExitCode::Ok);
        let JsonValue::Array(actions) = jpath(&orientation, &["data", "next_actions"]) else { panic!() };
        assert_eq!(actions.len(), 3);
        let mut ids = BTreeSet::new();
        let JsonValue::Array(typed) = orientation.get("next_actions").unwrap() else { panic!() };
        assert_eq!(typed.len(), actions.len());
        let (again_exit, again) = call(&mut node, reader, "world.show", BTreeMap::new(), None);
        assert_eq!(again_exit, ExitCode::Ok);
        assert_eq!(again.get("next_actions"), orientation.get("next_actions"));
        for (action, wire) in actions.iter().zip(typed) {
            assert_eq!(wire.get("verb_id").unwrap().as_str(), Some("question.run"));
            assert_eq!(wire.get("class").unwrap().as_str(), Some("compute"));
            assert_eq!(wire.get("disposition").unwrap().as_str(), Some("read_or_compute"));
            assert_eq!(wire.get("mcp_cluster").unwrap().as_str(), Some("question"));
            assert_eq!(wire.get("mcp_tool").unwrap().as_str(), Some("question_run"));
            assert_eq!(wire.get("anchor"), orientation.get("anchor"));
            assert_eq!(wire.get("args"), action.get("args"));
            let JsonValue::Object(args) = action.get("args").unwrap() else { panic!() };
            let id = args["question_id"].as_str().unwrap();
            assert!(ids.insert(id));
            assert_eq!(action.get("cli"), Some(&JsonValue::string(format!("fpline question run {id}"))));
            let (exit, answer) = call(&mut node, reader, "question.run", args.clone(), None);
            assert_eq!(exit, ExitCode::Ok, "{id}: {:?}", answer.get("refusal"));
            assert_eq!(answer.get("anchor"), wire.get("anchor"));
            assert_eq!(jpath(&answer, &["data", "authority_unchanged"]), &JsonValue::Bool(true));
        }
    }
    assert_eq!(node.ledger().all_heads(), heads);
}

#[cfg(feature = "m0")]
#[test]
fn governed_harvester_enforces_walls_and_persists_cas_and_cell_src_over_loopback() {
    use fpline_harvest::governor::{HostClass, HostConfig};
    use fpline_service::harvester::{
        HarvestItemOutcome, HarvestWorkItem, HarvesterConfig, HarvesterEngine,
        LoopbackHttpTransport,
    };

    let listener = TcpListener::bind("127.0.0.1:0").expect("bind loopback");
    let addr = listener.local_addr().expect("local addr");
    let hits = Arc::new(AtomicUsize::new(0));
    let hits_srv = Arc::clone(&hits);
    let srv = thread::spawn(move || {
        // Serve exactly 2 real HTTP requests (one 200 OK, one 302 redirect).
        for _ in 0..2 {
            let Ok((mut stream, _)) = listener.accept() else { break };
            hits_srv.fetch_add(1, Ordering::SeqCst);
            let mut buf = [0u8; 2048];
            let n = stream.read(&mut buf).unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]);
            let resp = if req.starts_with("GET /redirect ") {
                "HTTP/1.1 302 Found\r\nLocation: http://127.0.0.1/other\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                    .to_owned()
            } else {
                let body = "cer,pipeline,throughput\n2025-01,enbridge,12345\n";
                format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: text/csv\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                )
            };
            let _ = stream.write_all(resp.as_bytes());
            let _ = stream.flush();
        }
    });

    let dir = temp_dir("harv");
    let now = 1_767_225_600i64;
    let hosts = vec![HostConfig {
        host: "127.0.0.1".into(),
        class: HostClass::FederalBulk,
        initial_backoff_seconds: 2,
        maximum_backoff_seconds: 60,
    }];
    let mut cfg = HarvesterConfig::new(dir.clone());
    cfg.allow_loopback = true;

    let mut engine = HarvesterEngine::open(cfg.clone(), hosts.clone(), now).expect("open harvester");

    // 1. All 4 policy walls must refuse with ZERO network hits.
    let blocked = vec![
        HarvestWorkItem {
            request_id: "req-ebb".into(),
            source_key: "ebb.sample".into(),
            feed: "ebb".into(),
            endpoint: format!("http://{addr}/ebb"),
            host_class: HostClass::Ebb,
            requires_api_key: false,
            terms_resolved: true,
            terms_reviewed_at_unix: now,
            robots_disallowed: false,
            expected_format: "text/csv".into(),
        },
        HarvestWorkItem {
            request_id: "req-keyed".into(),
            source_key: "eia.keyed".into(),
            feed: "eia".into(),
            endpoint: format!("http://{addr}/keyed"),
            host_class: HostClass::EiaApi,
            requires_api_key: true,
            terms_resolved: true,
            terms_reviewed_at_unix: now,
            robots_disallowed: false,
            expected_format: "application/json".into(),
        },
        HarvestWorkItem {
            request_id: "req-terms".into(),
            source_key: "cer.unreviewed".into(),
            feed: "cer".into(),
            endpoint: format!("http://{addr}/unreviewed"),
            host_class: HostClass::FederalBulk,
            requires_api_key: false,
            terms_resolved: false,
            terms_reviewed_at_unix: 0,
            robots_disallowed: false,
            expected_format: "text/csv".into(),
        },
        HarvestWorkItem {
            request_id: "req-robots".into(),
            source_key: "cer.robots".into(),
            feed: "cer".into(),
            endpoint: format!("http://{addr}/robots"),
            host_class: HostClass::FederalBulk,
            requires_api_key: false,
            terms_resolved: true,
            terms_reviewed_at_unix: now,
            robots_disallowed: true,
            expected_format: "text/csv".into(),
        },
    ];
    loopback_policy::install(&dir, now, &[
        ("cer.throughput", "cer.bulk", &format!("http://{addr}/ok")),
        ("cer.redir", "cer.redir", &format!("http://{addr}/redirect")),
        ("cer.unreviewed", "cer", &format!("http://{addr}/unreviewed")),
        ("cer.robots", "cer", &format!("http://{addr}/robots")),
    ]);
    let rep_blocked = engine
        .execute_batch(&blocked, &LoopbackHttpTransport, now)
        .expect("execute blocked");
    assert_eq!(rep_blocked.refused_count, 4);
    assert_eq!(hits.load(Ordering::SeqCst), 0, "blocked items must emit zero network bytes");

    // 2. Valid public item stores RawObject in CAS + HarvestRun receipt in CELL-SRC; 302 refused without following.
    let live = vec![
        HarvestWorkItem {
            request_id: "req-ok-1".into(),
            source_key: "cer.throughput".into(),
            feed: "cer.bulk".into(),
            endpoint: format!("http://{addr}/ok"),
            host_class: HostClass::FederalBulk,
            requires_api_key: false,
            terms_resolved: true,
            terms_reviewed_at_unix: now,
            robots_disallowed: false,
            expected_format: "text/csv".into(),
        },
        HarvestWorkItem {
            request_id: "req-redir-1".into(),
            source_key: "cer.redir".into(),
            feed: "cer.redir".into(),
            endpoint: format!("http://{addr}/redirect"),
            host_class: HostClass::FederalBulk,
            requires_api_key: false,
            terms_resolved: true,
            terms_reviewed_at_unix: now,
            robots_disallowed: false,
            expected_format: "text/csv".into(),
        },
    ];
    let rep_live = engine
        .execute_batch(&live, &LoopbackHttpTransport, now + 10)
        .expect("execute live");
    assert_eq!(rep_live.stored_count, 1);
    assert_eq!(rep_live.refused_count, 1);
    assert_eq!(hits.load(Ordering::SeqCst), 2);
    assert!(matches!(rep_live.items[0], HarvestItemOutcome::Stored { cell_src_seq: 1, .. }));
    assert!(matches!(rep_live.items[1], HarvestItemOutcome::Refused { code: 344, ref title, network_attempted: true, .. } if title == "GrantConditionsExceeded"));
    drop(engine);
    let _ = srv.join();

    // 3. Restarting harvester and replaying req-ok-1 returns AlreadyCompleted with 0 new hits.
    let mut restarted = HarvesterEngine::open(cfg, hosts, now + 20).expect("reopen harvester");
    let rep_again = restarted
        .execute_batch(&live[..1], &LoopbackHttpTransport, now + 20)
        .expect("replay completed");
    assert_eq!(rep_again.already_completed_count, 1);
    assert_eq!(hits.load(Ordering::SeqCst), 2);
    drop(restarted);

    // 4. Daemon-role survey.source.harvest inspects CELL-SRC receipts with zero outbound network.
    let mut daemon = open_node(&dir);
    let op_cred = daemon.sessions_mut().issue(
        "op-survey",
        BTreeSet::from([ServiceRoleCap::OperatorRead, ServiceRoleCap::Harvester]),
        CallerSurface::InteractiveHuman,
        "fplined",
        1000,
    );
    let (ex_s, env_s) = call(&mut daemon, &op_cred, "survey.source.harvest", BTreeMap::new(), None);
    assert_eq!(ex_s, ExitCode::Ok);
    assert_eq!(
        env_s.get("data").and_then(|d| d.get("receipt_count")),
        Some(&JsonValue::unsigned(1))
    );
    assert_eq!(
        env_s.get("data").and_then(|d| d.get("daemon_outbound_network")),
        Some(&JsonValue::Bool(false))
    );
}

#[test]
fn automata_obligation_register_conserves_tokens_and_rejects_oac_d_plus_3_and_forged_stop() {
    let dir = temp_dir("automata");
    let mut node = open_node(&dir);
    let writer_cred = node.sessions_mut().issue(
        "op-post",
        BTreeSet::from([
            ServiceRoleCap::PublicRead,
            ServiceRoleCap::OperatorRead,
            ServiceRoleCap::FilingWrite,
        ]),
        CallerSurface::InteractiveHuman,
        "fplined",
        1000,
    );

    // 1. OB-OAC refuses D+3 clock (§9.3 / MOR C079).
    let (ex_d3, env_d3) = call(
        &mut node,
        &writer_cred,
        "obligation.register",
        BTreeMap::from([
            ("id".into(), JsonValue::string("ob-oac-bad")),
            ("kind".into(), JsonValue::string("OB-OAC")),
            ("event".into(), JsonValue::string("reserve")),
            ("due_label".into(), JsonValue::string("D+3 11:30 CCT")),
        ]),
        Some("fpline1:sho.deplocal.1:post:oac:ob-oac-bad:2025-07-01:g0"),
    );
    assert_eq!(ex_d3, ExitCode::DomainLaw);
    assert_eq!(
        env_d3.get("refusal").and_then(|e| e.get("title")).and_then(JsonValue::as_str),
        Some("NoClaimInDomain")
    );
    let why_d3 = env_d3.get("refusal").and_then(|e| e.get("why")).and_then(JsonValue::as_str);
    assert!(why_d3.is_some_and(|w| w.starts_with("DPlus3ForbiddenForOac: ")), "{env_d3:?}");

    // 2. Forging OB-M0-STOP via obligation.register is refused (306 RoleNotHeld).
    let (ex_stop_forge, _) = call(
        &mut node,
        &writer_cred,
        "obligation.register",
        BTreeMap::from([
            ("id".into(), JsonValue::string("OB-M0-STOP")),
            ("kind".into(), JsonValue::string("OB-M0-STOP")),
            ("event".into(), JsonValue::string("reserve")),
        ]),
        Some("fpline1:sho.deplocal.1:post:stop:forge1:2025-07-01:g0"),
    );
    assert_eq!(ex_stop_forge, ExitCode::Authorization);

    // 3. Reserve OB-OAC -> world.show counts it open -> replay is already_prepared -> key conflict is 560.
    let res_args = BTreeMap::from([
        ("id".into(), JsonValue::string("ob-oac-001")),
        ("kind".into(), JsonValue::string("OB-OAC")),
        ("event".into(), JsonValue::string("reserve")),
        ("subject".into(), JsonValue::string("pipe:C000118:TIM")),
        ("due_label".into(), JsonValue::string("TIM")),
    ]);
    let res_key = "fpline1:sho.deplocal.1:post:oac:ob-oac-001:reserve:g0";
    let (ex_res, env_res) = call(&mut node, &writer_cred, "obligation.register", res_args.clone(), Some(res_key));
    assert_eq!(ex_res, ExitCode::Ok, "{env_res:?}");
    assert_eq!(
        env_res.get("data").and_then(|d| d.get("automaton_state")).and_then(JsonValue::as_str),
        Some("reserved")
    );
    assert_eq!(
        env_res.get("data").and_then(|d| d.get("conservation_verified")),
        Some(&JsonValue::Bool(true))
    );

    let (ex_ws, env_ws) = call(&mut node, &writer_cred, "world.show", BTreeMap::new(), None);
    assert_eq!(ex_ws, ExitCode::Ok);
    assert_eq!(env_ws.get("verb").and_then(JsonValue::as_str), Some("world.show"));
    assert_eq!(
        env_ws.get("data").and_then(|d| d.get("open_obligations")),
        Some(&JsonValue::unsigned(1))
    );
    assert_eq!(
        env_ws.get("data").and_then(|d| d.get("conservation_verified")),
        Some(&JsonValue::Bool(true))
    );

    let (ex_rep, env_rep) = call(&mut node, &writer_cred, "obligation.register", res_args, Some(res_key));
    assert_eq!(ex_rep, ExitCode::Ok);
    assert_eq!(
        env_rep.get("data").and_then(|d| d.get("already_prepared")),
        Some(&JsonValue::Bool(true))
    );

    let mut bad_args = BTreeMap::from([
        ("id".into(), JsonValue::string("ob-oac-001")),
        ("kind".into(), JsonValue::string("OB-OAC")),
        ("event".into(), JsonValue::string("reserve")),
        ("subject".into(), JsonValue::string("pipe:DIFFERENT")),
    ]);
    let (ex_conf, _) = call(&mut node, &writer_cred, "obligation.register", bad_args.clone(), Some(res_key));
    assert_eq!(ex_conf, ExitCode::Conflict);

    // 4. Advance reserved -> overdue -> committed, verifying conservation.
    bad_args.insert("subject".into(), JsonValue::string("pipe:C000118:TIM"));
    bad_args.insert("event".into(), JsonValue::string("deadline_passed"));
    let (ex_ov, env_ov) = call(
        &mut node,
        &writer_cred,
        "obligation.register",
        bad_args.clone(),
        Some("fpline1:sho.deplocal.1:post:oac:ob-oac-001:overdue:g0"),
    );
    assert_eq!(ex_ov, ExitCode::Ok, "{env_ov:?}");
    assert_eq!(
        env_ov.get("data").and_then(|d| d.get("status")).and_then(JsonValue::as_str),
        Some("overdue")
    );

    bad_args.insert("event".into(), JsonValue::string("post_late"));
    let (ex_post, env_post) = call(
        &mut node,
        &writer_cred,
        "obligation.register",
        bad_args,
        Some("fpline1:sho.deplocal.1:post:oac:ob-oac-001:posted:g0"),
    );
    assert_eq!(ex_post, ExitCode::Ok, "{env_post:?}");
    assert_eq!(
        env_post.get("data").and_then(|d| d.get("status")).and_then(JsonValue::as_str),
        Some("committed")
    );

    let (ex_list, env_list) = call(
        &mut node,
        &writer_cred,
        "obligation.list",
        BTreeMap::from([("live".into(), JsonValue::Bool(true))]),
        None,
    );
    assert_eq!(ex_list, ExitCode::Ok);
    assert_eq!(env_list.get("data").and_then(|d| d.get("open_count")), Some(&JsonValue::unsigned(0)));
    assert_eq!(
        env_list.get("data").and_then(|d| d.get("conservation_verified")),
        Some(&JsonValue::Bool(true))
    );
}

fn jpath<'a>(mut v: &'a JsonValue, keys: &[&str]) -> &'a JsonValue {
    for k in keys {
        v = v.get(k).unwrap_or_else(|| panic!("missing json key '{k}' in {v:?}"));
    }
    v
}

#[cfg(feature = "m0")]
#[test]
fn rates_questions_replay_only_the_requested_cut_and_never_infer_a_year_from_a_gate() {
    use fpline_core::hash::hash;
    // Inject one unrelated record at every possible position in PASS, FAIL, repair.
    // Every history runs through the real writer. The expected fold uses only
    // the input order and the identities returned at publication.
    for (position, sibling_year) in (0..=3).flat_map(|i| [(i, false), (i, true)]) {
        let dir = temp_dir(&format!("rates_history_{position}_{sibling_year}"));
        let mut node = open_node(&dir);
        let ci = node.sessions_mut().issue("ci-bot",
            BTreeSet::from([ServiceRoleCap::PublicRead, ServiceRoleCap::CiGateRunner]),
            CallerSurface::Service, "fplined", 1000);
        let mut events = vec![("M0/multiplier", "PASS"), ("M0/multiplier", "FAIL"), ("M0/multiplier", "PASS")];
        events.insert(position, (if sibling_year { "M0/multiplier" } else { "M0/ceiling-nowcast" }, "PASS"));
        let mut expected = None;
        let mut cuts = Vec::new();
        for (i, (stage, outcome)) in events.into_iter().enumerate() {
            let key = format!("fpline1:sho.deplocal.1:gate:KA-RB-02:M0:R962{i}:g0");
            let mut args = BTreeMap::from([
                ("gate_id".into(), JsonValue::string("KA-RB-02")),
                ("stage".into(), JsonValue::string(stage)),
                ("commit".into(), JsonValue::string("rates962")),
                ("profile".into(), JsonValue::string("m0")),
                ("claim_kind".into(), JsonValue::string("K")),
                ("outcome".into(), JsonValue::string(outcome)),
                ("measured_denominators".into(), JsonValue::unsigned(1)),
                ("log_digest".into(), JsonValue::string(hash(key.as_bytes()).to_hex())),
                ("trace_digest".into(), JsonValue::string(hash(format!("trace-{i}").as_bytes()).to_hex())),
            ]);
            if i == position && sibling_year {
                args.insert("subject".into(), JsonValue::string("subject:KA-RB-02/M0/multiplier/2025"));
            }
            if outcome == "FAIL" {
                args.insert("reason".into(), JsonValue::string("corrected source invalidates prior result"));
            }
            let (exit, receipt) = call(&mut node, &ci, "gate.register", args, Some(&key));
            assert_eq!(exit, ExitCode::Ok, "{receipt:?}");
            if i != position {
                expected = (outcome == "PASS").then(|| jpath(&receipt, &["data", "record_id"]).clone());
            }
            cuts.push((receipt.get("anchor").unwrap().clone(), expected.clone()));
        }
        drop(node);
        let mut node = open_node(&dir);
        let reader = node.sessions_mut().issue("reader",
            BTreeSet::from([ServiceRoleCap::PublicRead, ServiceRoleCap::OperatorRead]),
            CallerSurface::Agent, "fplined", 1000);
        let heads = node.ledger().all_heads();
        let roots = node.cas().published_roots().clone();
        let (usage, _) = call(&mut node, &reader, "question.run", BTreeMap::from([
            ("question_id".into(), JsonValue::string("Q-RATES-06")),
            ("index_year".into(), JsonValue::unsigned(2026)),
        ]), None);
        assert_eq!(usage, ExitCode::Usage);
        for (i, (anchor, expected)) in cuts.iter().enumerate().rev() {
            let (exit, answer) = call(&mut node, &reader, "question.run", BTreeMap::from([
                ("question_id".into(), JsonValue::string("Q-RATES-06")),
                ("commit".into(), JsonValue::string("rates962")),
                ("as_of".into(), anchor.clone()),
            ]), None);
            assert_eq!(exit, ExitCode::Ok, "{:?}", answer.get("refusal"));
            assert_eq!(answer.get("anchor"), Some(anchor));
            let JsonValue::Array(steps) = jpath(&answer, &["data", "steps"]) else { panic!() };
            assert_eq!(steps.len(), 2);
            for step in steps {
                assert_eq!(jpath(step, &["envelope", "anchor"]), anchor);
                assert_eq!(step.get("ok"), Some(&JsonValue::Bool(true)));
            }
            let JsonValue::Array(records) = jpath(&steps[0], &["envelope", "data", "records"]) else { panic!() };
            assert_eq!(records.len(), i + 1);
            let JsonValue::Array(stages) = jpath(&steps[1], &["envelope", "data", "stages"]) else { panic!() };
            let multiplier = stages.iter().find(|s| s.get("stage").and_then(JsonValue::as_str) == Some("M0/multiplier")).unwrap();
            assert_eq!(multiplier.get("satisfied"), Some(&JsonValue::Bool(expected.is_some())));
            assert_eq!(multiplier.get("selected_record_id"), Some(expected.as_ref().unwrap_or(&JsonValue::Null)));
            for year in [2025, 2026] {
                let (exit, direct) = call(&mut node, &reader, "ratebase.known_answer", BTreeMap::from([
                    ("ka_id".into(), JsonValue::string("KA-RB-02")),
                    ("index_year".into(), JsonValue::unsigned(year)),
                    ("as_of".into(), anchor.clone()),
                    ("allow_older_cut".into(), JsonValue::Bool(true)),
                ]), None);
                assert_eq!(exit, ExitCode::DomainLaw, "{direct:?}");
                assert_eq!(jpath(&direct, &["refusal", "code"]).as_str(), Some("FPLINE-REF-270"));
                for key in ["status", "passed", "record_id", "index_year"] {
                    assert!(jpath(&direct, &["data"]).get(key).is_none());
                }
            }
        }
        assert_eq!(node.ledger().all_heads(), heads);
        assert_eq!(node.cas().published_roots(), &roots);
    }
}

#[test]
fn gate_rerun_invalidation_multi_fail_stop_and_explain_id_resolution() {
    let dir = temp_dir("gate_exp");
    #[cfg(feature = "m0")]
    let input = gate_inputs::seed(&dir);
    let mut node = open_node(&dir);
    let ci_cred = node.sessions_mut().issue(
        "ci-bot",
        BTreeSet::from([ServiceRoleCap::PublicRead, ServiceRoleCap::CiGateRunner]),
        CallerSurface::Service,
        "fplined",
        1000,
    );
    let lead_owner = node.sessions_mut().issue(
        "owner-lead",
        BTreeSet::from([
            ServiceRoleCap::PublicRead,
            ServiceRoleCap::OperatorRead,
            ServiceRoleCap::LeadDecision,
            ServiceRoleCap::Owner,
        ]),
        CallerSurface::InteractiveHuman,
        "fplined",
        1000,
    );

    // No profile may turn a bare assertion into a passing composite.
    for alias in ["GATE-RB-01", "GATE-RB-KA"] {
        let previous = node.ledger().head(fpline_ledger::ContextId::CellGate);
        let (exit, refusal) = call(&mut node, &ci_cred, "gate.register", BTreeMap::from([
            ("gate_id".into(), JsonValue::string(alias)),
            ("stage".into(), JsonValue::string("M0")),
            ("outcome".into(), JsonValue::string("PASS")),
        ]), Some("fpline1:sho.deplocal.1:gate:m0:GATE-RB-01:p1:g0"));
        assert_eq!(exit, ExitCode::Verification, "{refusal:?}");
        assert_eq!(node.ledger().head(fpline_ledger::ContextId::CellGate), previous);
    }
    // Exercise both directions of the two-gate stop lifecycle. Only an M0
    // service can execute the GATE-RB-01 producer.
    let (first, second) = if cfg!(feature = "m0") {
        ("GATE-RB-01", "GATE-RB-04")
    } else {
        ("GATE-RB-04", "GATE-RB-01")
    };
    let register_pass = |node: &mut ServiceNode, generation: u64| {
        let mut args = BTreeMap::from([
            ("gate_id".into(), JsonValue::string(first)),
            ("stage".into(), JsonValue::string("M0")),
            ("outcome".into(), JsonValue::string("PASS")),
            ("subject".into(), JsonValue::string("M0")),
            ("commit".into(), JsonValue::string("bd047")),
        ]);
        if first == "GATE-RB-01" {
            let (_, world) = call(node, &ci_cred, "world.show", BTreeMap::new(), None);
            let anchor = jpath(&world, &["anchor"]).clone();
            args.insert("anchor".into(), anchor);
            for (i, (gate, stage)) in [
                ("GATE-DATA-02", "M0"), ("GATE-STORE-01", "k"),
                ("KA-RB-01", "nopr"), ("KA-RB-01", "final"),
                ("KA-RB-02", "M0/multiplier"), ("KA-RB-02", "M0/movement"),
                ("KA-RB-03", "M0"), ("KA-RB-04", "M0"), ("GATE-RB-04", "M0"),
            ].into_iter().enumerate() {
                let mut child = args.clone();
                #[cfg(feature = "m0")]
                child.insert("input_digests".into(), JsonValue::Array(vec![JsonValue::string(input.content_digest.to_hex())]));
                child.insert("gate_id".into(), JsonValue::string(gate));
                child.insert("stage".into(), JsonValue::string(stage));
                let key = format!("fpline1:sho.deplocal.1:gate:{gate}:M0:CHILD{i}:g{generation}");
                let (exit, reply) = call(node, &ci_cred, "gate.register", child, Some(&key));
                assert_eq!(exit, ExitCode::Ok, "{reply:?}");
            }
            let (exit, run) = call(node, &ci_cred, "gate.run", args.clone(), None);
            assert_eq!(exit, ExitCode::Ok, "{run:?}");
            assert_eq!(jpath(&run, &["data", "acceptance_permitted"]), &JsonValue::Bool(true));
            args.insert("expected_digest".into(), jpath(&run, &["data", "verdict_digest"]).clone());
        }
        let key = format!("fpline1:sho.deplocal.1:gate:m0:{first}:p{generation}:g0");
        call(node, &ci_cred, "gate.register", args, Some(&key))
    };
    let (ex_p1, env_p1) = register_pass(&mut node, 1);
    assert_eq!(ex_p1, ExitCode::Ok, "{env_p1:?}");
    let gtr_pass_id = jpath(&env_p1, &["data", "record_id"]).as_str().expect("gtr id").to_owned();
    let (ex_c1, env_c1) = call(
        &mut node,
        &lead_owner,
        "gate.check",
        BTreeMap::from([
            ("milestone".into(), JsonValue::string("M0")),
            ("gate_id".into(), JsonValue::string(first)),
            ("commit".into(), JsonValue::string("bd047")),
        ]),
        None,
    );
    assert_eq!(ex_c1, ExitCode::Ok);
    assert_eq!(jpath(&env_c1, &["data", "overall_pass"]), &JsonValue::Bool(true));

    // 2. BD-047 AC #5: open.resolve with gates_rerun=[GATE-RB-01] invalidates prior PASS in gate.check!
    let ev_hex = "a".repeat(64);
    let (ex_odr, env_odr) = call(
        &mut node,
        &lead_owner,
        "open.resolve",
        BTreeMap::from([
            ("open_id".into(), JsonValue::string("OPEN-001")),
            ("decision".into(), JsonValue::string(format!("Force rerun of {first} after scope decision"))),
            ("evidence".into(), JsonValue::Array(vec![JsonValue::string(&ev_hex)])),
            ("gates_rerun".into(), JsonValue::Array(vec![JsonValue::string(first)])),
        ]),
        Some("fpline1:sho.deplocal.1:odr:m0:OPEN-001:2025-07-01:g0"),
    );
    assert_eq!(ex_odr, ExitCode::Ok, "{env_odr:?}");
    let (ex_c2, env_c2) = call(
        &mut node,
        &lead_owner,
        "gate.check",
        BTreeMap::from([
            ("milestone".into(), JsonValue::string("M0")),
            ("gate_id".into(), JsonValue::string(first)),
            ("commit".into(), JsonValue::string("bd047")),
        ]),
        None,
    );
    assert_eq!(ex_c2, ExitCode::Ok);
    assert_eq!(
        jpath(&env_c2, &["data", "overall_pass"]),
        &JsonValue::Bool(false),
        "BD-047 AC #5: prior PASS must be invalidated by gates_rerun"
    );

    // 3. Bug #25: Ineligible claim_kind=D FAIL does NOT open OB-M0-STOP!
    let (ex_inelig, env_inelig) = call(
        &mut node,
        &ci_cred,
        "gate.register",
        BTreeMap::from([
            ("gate_id".into(), JsonValue::string("GATE-RB-01")),
            ("stage".into(), JsonValue::string("M0")),
            ("outcome".into(), JsonValue::string("FAIL")),
            ("claim_kind".into(), JsonValue::string("D")),
            ("reason".into(), JsonValue::string("non-K diagnostic note")),
        ]),
        Some("fpline1:sho.deplocal.1:gate:m0:GATE-RB-01:d_fail:g0"),
    );
    assert_eq!(ex_inelig, ExitCode::Ok);
    assert_eq!(jpath(&env_inelig, &["data", "ob_m0_stop_open"]), &JsonValue::Bool(false));
    assert_eq!(jpath(&env_inelig, &["data", "ka_rb_01_fix_cycle"]), &JsonValue::unsigned(0));

    // 4. Bug #9: GATE-RB-01 FAIL -> stop -> PASS -> resume(lift_stop) -> subsequent GATE-RB-04 FAIL MUST reopen stop!
    let (ex_f1, env_f1) = call(
        &mut node,
        &ci_cred,
        "gate.register",
        BTreeMap::from([
            ("gate_id".into(), JsonValue::string(first)),
            ("stage".into(), JsonValue::string("M0")),
            ("outcome".into(), JsonValue::string("FAIL")),
            ("subject".into(), JsonValue::string("M0")),
            ("reason".into(), JsonValue::string("cycle 1 defect")),
        ]),
        Some("fpline1:sho.deplocal.1:gate:m0:GATE-RB-01:f1:g0"),
    );
    assert_eq!(ex_f1, ExitCode::Ok);
    let gtr_f1 = jpath(&env_f1, &["data", "record_id"]).as_str().unwrap().to_owned();
    assert_eq!(jpath(&env_f1, &["data", "ob_m0_stop_open"]), &JsonValue::Bool(true));

    let (ex_st1, _) = call(
        &mut node,
        &lead_owner,
        "gate.decision.register",
        BTreeMap::from([
            ("decision".into(), JsonValue::string("stop")),
            ("cite".into(), JsonValue::string(&gtr_f1)),
            ("reason".into(), JsonValue::string("ack f1")),
        ]),
        Some("fpline1:sho.deplocal.1:dec:m0:GATE-RB-01:st1:g0"),
    );
    assert_eq!(ex_st1, ExitCode::Ok);

    let (ex_p2, _) = register_pass(&mut node, 2);
    assert_eq!(ex_p2, ExitCode::Ok);

    let (ex_res1, env_res1) = call(
        &mut node,
        &lead_owner,
        "gate.decision.register",
        BTreeMap::from([
            ("decision".into(), JsonValue::string("resume")),
            ("cite".into(), JsonValue::string(&gtr_f1)),
            ("reason".into(), JsonValue::string("fixed cycle 1")),
            ("lift_stop".into(), JsonValue::Bool(true)),
        ]),
        Some("fpline1:sho.deplocal.1:dec:m0:GATE-RB-01:res1:g0"),
    );
    assert_eq!(ex_res1, ExitCode::Ok, "{env_res1:?}");
    let dec_res1_id = jpath(&env_res1, &["data", "decision_id"]).as_str().unwrap().to_owned();
    assert_eq!(jpath(&env_res1, &["data", "delivery_stopped"]), &JsonValue::Bool(false));

    // Now a fresh adverse GATE-RB-04 FAIL MUST reopen OB-M0-STOP and delivery_stopped = true!
    let (ex_f4, env_f4) = call(
        &mut node,
        &ci_cred,
        "gate.register",
        BTreeMap::from([
            ("gate_id".into(), JsonValue::string(second)),
            ("stage".into(), JsonValue::string("M0")),
            ("outcome".into(), JsonValue::string("FAIL")),
            ("reason".into(), JsonValue::string("second gate defect")),
        ]),
        Some("fpline1:sho.deplocal.1:gate:m0:GATE-RB-04:f4:g0"),
    );
    assert_eq!(ex_f4, ExitCode::Ok);
    assert_eq!(jpath(&env_f4, &["data", "ob_m0_stop_open"]), &JsonValue::Bool(true));
    assert_eq!(jpath(&env_f4, &["data", "delivery_stopped"]), &JsonValue::Bool(true));

    // 5. BD-047 AC #3: explain.id resolves canonical registries + live gtr_* & dec_* records!
    for (id, expected_kind) in [
        ("FPLINE-REF-507", "refusal_code"),
        ("FPLINE-REF-381", "refusal_code"),
        ("GATE-RB-01", "gate"),
        ("Q-RATES-02", "question_card"),
        ("OB-OAC", "obligation"),
        ("fpline-automata", "crate"),
        ("fpline-effect", "retired_crate_synonym"),
        (gtr_pass_id.as_str(), "gate_record"),
        (dec_res1_id.as_str(), "gate_decision"),
    ] {
        let (ex, env) = call(
            &mut node,
            &lead_owner,
            "explain.id",
            BTreeMap::from([("id".into(), JsonValue::string(id))]),
            None,
        );
        assert_eq!(ex, ExitCode::Ok, "explain.id failed for {id}: {env:?}");
        assert_eq!(
            jpath(&env, &["data", "kind"]).as_str(),
            Some(expected_kind),
            "wrong kind for {id}: {env:?}"
        );
    }

    // 6. Bug #2: question.run accepts numeric slot override (`year: 2024`).
    let (ex_q, env_q) = call(
        &mut node,
        &lead_owner,
        "question.run",
        BTreeMap::from([
            ("question_id".into(), JsonValue::string("Q-RATES-07")),
            ("year".into(), JsonValue::unsigned(2024)),
        ]),
        None,
    );
    assert_eq!(ex_q, ExitCode::Ok, "{env_q:?}");
    let next_args = jpath(&env_q, &["data", "next_action", "args"]);
    assert_eq!(next_args.get("year"), Some(&JsonValue::unsigned(2024)));
}

#[cfg(feature = "m0")]
#[test]
fn harvester_security_chunked_100_continue_and_multihost_plan_inference() {
    use fpline_harvest::governor::HostClass;
    use fpline_service::harvester::{
        HarvestItemOutcome, HarvestWorkItem, HarvesterConfig, HarvesterEngine,
        LoopbackHttpTransport, load_plan_file,
    };

    // 1. Path traversal request_id rejected by daemon survey.source.harvest --stage-plan.
    let dir = temp_dir("harv_sec");
    let mut daemon = open_node(&dir);
    let harv_cred = daemon.sessions_mut().issue(
        "op-harv",
        BTreeSet::from([ServiceRoleCap::OperatorRead, ServiceRoleCap::Harvester]),
        CallerSurface::InteractiveHuman,
        "fplined",
        1000,
    );
    let (ex_trav, env_trav) = call(
        &mut daemon,
        &harv_cred,
        "survey.source.harvest",
        BTreeMap::from([
            ("stage_plan".into(), JsonValue::Bool(true)),
            ("source_key".into(), JsonValue::string("cer.test")),
            ("request_id".into(), JsonValue::string("../escape")),
            ("endpoint".into(), JsonValue::string("http://127.0.0.1:8080/x")),
        ]),
        None,
    );
    assert_eq!(ex_trav, ExitCode::Usage, "{env_trav:?}");
    assert_eq!(
        jpath(&env_trav, &["refusal", "title"]).as_str(),
        Some("InvalidRequestId")
    );
    drop(daemon);

    // 2. Multi-host plan file without explicit `hosts` infers ALL unique hosts (Bug #7).
    let plan_path = dir.join("multi_host_plan.json");
    fs::write(
        &plan_path,
        r#"{
          "items": [
            {"request_id":"r1","source_key":"s1","feed":"f","endpoint":"http://host-a.example/1","host_class":"federal_bulk","terms_resolved":true},
            {"request_id":"r2","source_key":"s2","feed":"f","endpoint":"http://host-b.example/2","host_class":"federal_bulk","terms_resolved":true}
          ]
        }"#,
    )
    .expect("write plan");
    let (hosts, items) = load_plan_file(&plan_path).expect("load multi-host plan");
    assert_eq!(items.len(), 2);
    let host_names: BTreeSet<String> = hosts.into_iter().map(|h| h.host).collect();
    assert!(host_names.contains("host-a.example"));
    assert!(host_names.contains("host-b.example"));

    // 3. CRLF endpoint rejected with 240 (zero bytes sent), AND real `100 Continue` + chunked body succeeds!
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind loopback");
    let addr = listener.local_addr().expect("local addr");
    let srv = thread::spawn(move || {
        if let Ok((mut stream, _)) = listener.accept() {
            let mut buf = [0u8; 1024];
            let _ = stream.read(&mut buf);
            let resp = "HTTP/1.1 100 Continue\r\n\r\n\
                        HTTP/1.1 200 OK\r\n\
                        Content-Type: text/plain\r\n\
                        Transfer-Encoding: chunked\r\n\
                        Connection: close\r\n\r\n\
                        5\r\nhello\r\n\
                        6\r\n world\r\n\
                        0\r\n\r\n";
            let _ = stream.write_all(resp.as_bytes());
            let _ = stream.flush();
        }
    });

    let now = 1_767_225_600i64;
    let host_cfg = vec![fpline_harvest::governor::HostConfig {
        host: "127.0.0.1".into(),
        class: HostClass::FederalBulk,
        initial_backoff_seconds: 1,
        maximum_backoff_seconds: 10,
    }];
    loopback_policy::install(&dir.join("harv_data"), now, &[("cer.chunked", "cer", &format!("http://{addr}/chunked"))]);
    let mut cfg = HarvesterConfig::new(dir.join("harv_data"));
    cfg.allow_loopback = true;
    let mut engine = HarvesterEngine::open(cfg, host_cfg, now).expect("open harvester");
    let work = vec![
        HarvestWorkItem {
            request_id: "req-crlf".into(),
            source_key: "cer.bad".into(),
            feed: "cer".into(),
            endpoint: format!("http://{addr}/ok\r\nX-Injected: evil"),
            host_class: HostClass::FederalBulk,
            requires_api_key: false,
            terms_resolved: true,
            terms_reviewed_at_unix: now,
            robots_disallowed: false,
            expected_format: "text/plain".into(),
        },
        HarvestWorkItem {
            request_id: "req-chunked".into(),
            source_key: "cer.chunked".into(),
            feed: "cer".into(),
            endpoint: format!("http://{addr}/chunked"),
            host_class: HostClass::FederalBulk,
            requires_api_key: false,
            terms_resolved: true,
            terms_reviewed_at_unix: now,
            robots_disallowed: false,
            expected_format: "text/plain".into(),
        },
    ];
    let rep = engine
        .execute_batch(&work, &LoopbackHttpTransport, now + 5)
        .expect("execute security+chunked batch");
    let _ = srv.join();
    assert_eq!(rep.refused_count, 1);
    assert_eq!(rep.stored_count, 1);
    assert!(matches!(rep.items[0], HarvestItemOutcome::Refused { code: 240, ref title, network_attempted: false, .. } if title == "NoSourceCard"));
    match &rep.items[1] {
        HarvestItemOutcome::Stored { bytes, .. } => assert_eq!(*bytes, 11, "hello world == 11 bytes"),
        other => panic!("expected Stored for chunked 100-continue response, got {other:?}"),
    }
}

#[test]
fn gate_record_identity_and_keyed_retries_have_the_same_principal_scope() {
    let dir = temp_dir("gate_identity");
    let mut node = open_node(&dir);
    let key = "fpline1:sho.deplocal.1:gate:m0:GATE-RB-01:shared:g0";
    let mut ids = BTreeSet::new();
    for principal in ["ci-account-a", "ci-account-b"] {
        let ci = node.sessions_mut().issue(principal,
            BTreeSet::from([ServiceRoleCap::PublicRead, ServiceRoleCap::CiGateRunner]),
            CallerSurface::Service, "fplined", 1000);
        let mut args = BTreeMap::from([
            ("gate_id".into(), JsonValue::string("GATE-RB-01")),
            ("outcome".into(), JsonValue::string("NOT-RUN")),
        ]);
        let head = node.ledger().head(fpline_ledger::ContextId::CellGate);
        assert_eq!(call(&mut node, &ci, "gate.register", args.clone(), Some(key)).0, ExitCode::Usage);
        assert_eq!(head, node.ledger().head(fpline_ledger::ContextId::CellGate));
        args.insert("reason".into(), JsonValue::string("no observations"));
        let (exit, rec) = call(&mut node, &ci, "gate.register", args.clone(), Some(key));
        assert_eq!(exit, ExitCode::Ok, "{rec:?}");
        let id = jpath(&rec, &["data", "record_id"]).clone();
        assert!(ids.insert(id.as_str().unwrap().to_owned()));
        let (exit, replay) = call(&mut node, &ci, "gate.register", args, Some(key));
        assert_eq!(exit, ExitCode::Ok, "{replay:?}");
        assert_eq!(jpath(&replay, &["data", "already_prepared"]), &JsonValue::Bool(true));
        assert_eq!(jpath(&replay, &["data", "record_id"]), &id);
        let (exit, show) = call(&mut node, &ci, "gate.show", BTreeMap::from([("id".into(), id)]), None);
        assert_eq!(exit, ExitCode::Ok, "{show:?}");
        assert_eq!(jpath(&show, &["data", "cas_root"]), jpath(&rec, &["data", "cas_root"]));
        assert_eq!(jpath(&show, &["data", "measured_denominators"]), &JsonValue::unsigned(0));
        assert_eq!(node.ledger().head(fpline_ledger::ContextId::CellGate).seq, head.seq + 1);
    }
}

#[test]
fn bd281_keyed_write_admission_matrix_and_gate_run_replay_mismatch() {
    let dir = temp_dir("bd281_grun");
    let mut node = open_node(&dir);
    let op_admin = node.sessions_mut().issue(
        "op-admin",
        BTreeSet::from([
            ServiceRoleCap::PublicRead,
            ServiceRoleCap::OperatorRead,
            ServiceRoleCap::FilingWrite,
            ServiceRoleCap::RepairAdmin,
            ServiceRoleCap::Owner,
        ]),
        CallerSurface::InteractiveHuman,
        "fplined",
        1000,
    );
    let other_unauth = node.sessions_mut().issue(
        "unauth-reader",
        BTreeSet::from([ServiceRoleCap::PublicRead]),
        CallerSurface::InteractiveHuman,
        "fplined",
        1000,
    );
    let ci_cred = node.sessions_mut().issue(
        "ci-bot",
        BTreeSet::from([ServiceRoleCap::PublicRead, ServiceRoleCap::CiGateRunner]),
        CallerSurface::Service,
        "fplined",
        1000,
    );

    // === Part A: BD-281 keyed-write admission matrix (repair.prepare, repair.run, open.resolve) ===
    let prep_args = BTreeMap::from([("context".into(), JsonValue::string("CELL-FIL"))]);
    let prep_key = "fpline1:sho.deplocal.1:rep:cell-fil:plan1:2025-07-01:g0";

    // A1: Missing key on open.resolve -> 201 Usage.
    let (ex_nokey, _) = call(&mut node, &op_admin, "open.resolve", BTreeMap::new(), None);
    assert_eq!(ex_nokey, ExitCode::Usage);

    // A2a: Well-formed foreign Sim world key -> 305 WorldMismatch Authorization (BD-281 PR3).
    let (ex_sim, env_sim) = call(
        &mut node,
        &op_admin,
        "repair.prepare",
        prep_args.clone(),
        Some("fpline1:sim.w7kq2ma.000f7fff:rep:cell-fil:plan1:2025-07-01:g0"),
    );
    assert_eq!(ex_sim, ExitCode::Authorization, "{env_sim:?}");
    assert_eq!(jpath(&env_sim, &["refusal", "code"]).as_str(), Some("FPLINE-REF-305"));

    // A2b: Malformed Sim alias key -> 201 InvalidIdempotencyKey Usage (BD-281 PR3).
    let (ex_mal, env_mal) = call(
        &mut node,
        &op_admin,
        "repair.prepare",
        prep_args.clone(),
        Some("fpline1:sim.s1.01234567:rep:cell-fil:plan1:2025-07-01:g0"),
    );
    assert_eq!(ex_mal, ExitCode::Usage, "{env_mal:?}");
    assert_eq!(jpath(&env_mal, &["refusal", "code"]).as_str(), Some("FPLINE-REF-201"));

    // A3: First call commits plan digest; unchanged replay returns already_prepared.
    let (ex_first, env_first) = call(&mut node, &op_admin, "repair.prepare", prep_args.clone(), Some(prep_key));
    assert_eq!(ex_first, ExitCode::Ok, "{env_first:?}");
    let plan_digest = jpath(&env_first, &["data", "plan_digest"]).as_str().unwrap().to_owned();
    let (ex_rep, env_rep) = call(&mut node, &op_admin, "repair.prepare", prep_args.clone(), Some(prep_key));
    assert_eq!(ex_rep, ExitCode::Ok);
    assert_eq!(jpath(&env_rep, &["data", "already_prepared"]), &JsonValue::Bool(true));

    // A4: Changed body on same key -> 560 KeyConflict.
    let (ex_conf, env_conf) = call(
        &mut node,
        &op_admin,
        "repair.prepare",
        BTreeMap::from([("context".into(), JsonValue::string("CELL-SRC"))]),
        Some(prep_key),
    );
    assert_eq!(ex_conf, ExitCode::Conflict);
    assert_eq!(jpath(&env_conf, &["refusal", "code"]).as_str(), Some("FPLINE-REF-560"));

    // A5: Unauthorized replay MUST fail 306 and leak ZERO bytes of original plan_digest!
    let (ex_unauth, env_unauth) = call(&mut node, &other_unauth, "repair.prepare", prep_args.clone(), Some(prep_key));
    assert_eq!(ex_unauth, ExitCode::Authorization);
    let raw_unauth = String::from_utf8_lossy(&json::encode(&env_unauth).unwrap()).into_owned();
    assert!(!raw_unauth.contains(&plan_digest), "BD-281 AC #3: unauthorized replay leaked original digest");

    // A6: open.resolve first call -> stale repair.run refuses 561 -> fresh repair.prepare + repair.run advances anchor -> replay open.resolve returns already_prepared!
    let ev_hex = "b".repeat(64);
    let odr_args = BTreeMap::from([
        ("open_id".into(), JsonValue::string("OPEN-001")),
        ("decision".into(), JsonValue::string("BD-281 matrix secret decision 987654")),
        ("evidence".into(), JsonValue::Array(vec![JsonValue::string(&ev_hex)])),
    ]);
    let odr_key = "fpline1:sho.deplocal.1:odr:m0:OPEN-001:bd281:g0";
    let (ex_o1, env_o1) = call(&mut node, &op_admin, "open.resolve", odr_args.clone(), Some(odr_key));
    assert_eq!(ex_o1, ExitCode::Ok, "{env_o1:?}");
    let odr_id = jpath(&env_o1, &["data", "odr_id"]).as_str().unwrap().to_owned();

    // Stale plan_digest from before open.resolve MUST refuse 561 StaleAnchor!
    let (ex_stale_rr, env_stale_rr) = call(
        &mut node,
        &op_admin,
        "repair.run",
        BTreeMap::from([("digest".into(), JsonValue::string(&plan_digest))]),
        Some("fpline1:sho.deplocal.1:rep:cell-fil:stale1:2025-07-01:g0"),
    );
    assert_eq!(ex_stale_rr, ExitCode::Conflict);
    assert_eq!(jpath(&env_stale_rr, &["refusal", "code"]).as_str(), Some("FPLINE-REF-561"));

    // Prepare a fresh plan at the new anchor and apply it via repair.run to advance the anchor cleanly.
    let (ex_p2, env_p2) = call(
        &mut node,
        &op_admin,
        "repair.prepare",
        prep_args.clone(),
        Some("fpline1:sho.deplocal.1:rep:cell-fil:plan2:2025-07-01:g0"),
    );
    assert_eq!(ex_p2, ExitCode::Ok, "{env_p2:?}");
    let plan2_digest = jpath(&env_p2, &["data", "plan_digest"]).as_str().unwrap().to_owned();
    let rrun_args = BTreeMap::from([("digest".into(), JsonValue::string(&plan2_digest))]);
    let rrun_key = "fpline1:sho.deplocal.1:rep:cell-fil:run2:2025-07-01:g0";
    let (ex_rr1, env_rr1) = call(&mut node, &op_admin, "repair.run", rrun_args.clone(), Some(rrun_key));
    assert_eq!(ex_rr1, ExitCode::Ok, "{env_rr1:?}");
    let (ex_rr2, env_rr2) = call(&mut node, &op_admin, "repair.run", rrun_args, Some(rrun_key));
    assert_eq!(ex_rr2, ExitCode::Ok);
    assert_eq!(jpath(&env_rr2, &["data", "already_prepared"]), &JsonValue::Bool(true));

    // Replay open.resolve AFTER anchor advanced -> still already_prepared with zero second write!
    let dec_head_before = node.ledger().head(fpline_ledger::ContextId::CellDec);
    let (ex_o2, env_o2) = call(&mut node, &op_admin, "open.resolve", odr_args.clone(), Some(odr_key));
    assert_eq!(ex_o2, ExitCode::Ok);
    assert_eq!(jpath(&env_o2, &["data", "already_prepared"]), &JsonValue::Bool(true));
    assert_eq!(node.ledger().head(fpline_ledger::ContextId::CellDec), dec_head_before);

    // Unauthorized replay of open.resolve leaks zero bytes of odr_id or decision text.
    let (ex_ou, env_ou) = call(&mut node, &other_unauth, "open.resolve", odr_args, Some(odr_key));
    assert_eq!(ex_ou, ExitCode::Authorization);
    let raw_ou = String::from_utf8_lossy(&json::encode(&env_ou).unwrap()).into_owned();
    assert!(!raw_ou.contains(&odr_id) && !raw_ou.contains("987654"));

    // BD-097/959: an intact ledger witness alone cannot reproduce a producer.
    let (ex_g, env_g) = call(
        &mut node,
        &ci_cred,
        "gate.register",
        BTreeMap::from([
            ("gate_id".into(), JsonValue::string("GATE-CORE-02")),
            ("stage".into(), JsonValue::string("M0")),
            ("outcome".into(), JsonValue::string("PASS")),
        ]),
        Some("fpline1:sho.deplocal.1:gate:m0:GATE-CORE-02:grun1:g0"),
    );
    assert_eq!(ex_g, ExitCode::Ok);
    let gtr_id = jpath(&env_g, &["data", "record_id"]).as_str().unwrap().to_owned();
    let gate_head_before = node.ledger().head(fpline_ledger::ContextId::CellGate);

    let (ex_run_ok, env_run_ok) = call(
        &mut node,
        &other_unauth,
        "gate.run",
        BTreeMap::from([("from_record".into(), JsonValue::string(&gtr_id))]),
        None,
    );
    assert_eq!(ex_run_ok, ExitCode::Ok, "{env_run_ok:?}");
    assert_eq!(jpath(&env_run_ok, &["data", "cas_payload_verified"]), &JsonValue::Bool(true));
    assert_eq!(jpath(&env_run_ok, &["data", "witness_decoded"]), &JsonValue::Bool(true));
    assert_eq!(jpath(&env_run_ok, &["data", "reproduced"]), &JsonValue::Bool(false));
    assert_eq!(jpath(&env_run_ok, &["data", "execution_status"]).as_str(), Some("unavailable"));
    let root = jpath(&env_g, &["data", "cas_root"]).as_str().unwrap();
    let seq = gate_head_before.seq;
    let witness = fpline_core::hash::hash(format!("gtr:{gtr_id}:{seq}:{root}").as_bytes()).to_hex();
    assert_eq!(jpath(&env_run_ok, &["data", "recomputed_witness_digest"]).as_str(), Some(witness.as_str()));
    let legacy = fpline_core::hash::hash(format!("gtr:{gtr_id}:{seq}").as_bytes()).to_hex();
    for (field, v) in [
        ("expected_digest", JsonValue::string(legacy)),
        ("stage", JsonValue::string("substitution")),
        ("gate_id", JsonValue::string("GATE-CORE-01")),
        ("anchor", JsonValue::string("anc_changed")),
        ("profile", JsonValue::string("alternate")),
        ("candidate_commit", JsonValue::string("changed")),
        ("subject", JsonValue::string("another")),
        ("scope", JsonValue::string("m1")),
        ("outcome", JsonValue::string("FAIL")),
        ("measured_denominators", JsonValue::unsigned(0)),
        ("trace_digest", JsonValue::string(&witness)),
        ("log_digest", JsonValue::string(&witness)),
        ("registry_digest", JsonValue::string(&witness)),
        ("input_digests", JsonValue::Array(vec![JsonValue::string(&witness)])),
        ("cited_prerequisites", JsonValue::string("gtr_changed")),
        ("filing_cohort_digest", JsonValue::Null),
        ("producer", JsonValue::string("arbitrary")),
    ] {
        let (exit, reply) = call(&mut node, &other_unauth, "gate.run", BTreeMap::from([
            ("from_record".into(), JsonValue::string(&gtr_id)),
            ("commit".into(), JsonValue::string("HEAD")),
            (field.into(), v),
        ]), None);
        assert_eq!(exit, ExitCode::Authorization, "{field}: {reply:?}");
        assert_eq!(jpath(&reply, &["refusal", "code"]).as_str(), Some("FPLINE-REF-614"));
        assert_eq!(node.ledger().head(fpline_ledger::ContextId::CellGate), gate_head_before);
    }
    assert_eq!(jpath(&env_run_ok, &["data", "cell_gate_unchanged"]), &JsonValue::Bool(true));
    assert_eq!(node.ledger().head(fpline_ledger::ContextId::CellGate), gate_head_before);

    let (ex_run_bad, env_run_bad) = call(
        &mut node,
        &other_unauth,
        "gate.run",
        BTreeMap::from([
            ("from_record".into(), JsonValue::string(&gtr_id)),
            ("expected_digest".into(), JsonValue::string("0".repeat(64))),
        ]),
        None,
    );
    assert_eq!(ex_run_bad, ExitCode::Authorization);
    assert_eq!(jpath(&env_run_bad, &["refusal", "code"]).as_str(), Some("FPLINE-REF-614"));

    // === Part C: BD-048 AC #2 expected refusal (Q-AGENT-03 missing anchor 561) + world.show since_last_anchor ===
    let (ex_q3, env_q3) = call(
        &mut node,
        &op_admin,
        "question.run",
        BTreeMap::from([
            ("question_id".into(), JsonValue::string("Q-AGENT-03")),
            ("from".into(), JsonValue::string("anc_9999999999999999")),
        ]),
        None,
    );
    assert_eq!(ex_q3, ExitCode::Ok, "{env_q3:?}");
    assert_eq!(jpath(&env_q3, &["data", "answered_by_expected_refusal"]), &JsonValue::Bool(true));
    assert_eq!(jpath(&env_q3, &["data", "authority_unchanged"]), &JsonValue::Bool(true));

    let (ex_w, env_w) = call(&mut node, &op_admin, "world.show", BTreeMap::new(), None);
    assert_eq!(ex_w, ExitCode::Ok);
    assert!(jpath(&env_w, &["data", "questions_registry_digest"]).as_str().is_some());
    assert!(matches!(jpath(&env_w, &["data", "since_last_anchor"]), JsonValue::Object(_)));
}

#[cfg(feature = "m0")]
#[test]
fn real_multiprocess_daemon_and_harvester_over_unix_socket() {
    use std::io::{BufRead, BufReader};
    use std::os::unix::fs::DirBuilderExt;
    use std::os::unix::net::UnixStream;
    use std::process::Command;
    use std::time::Duration;

    let dir = temp_dir("mp_bin");
    let sock_dir = PathBuf::from(format!(
        "/tmp/fpl-mp-{}-{}",
        std::process::id(),
        SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos() % 1_000_000
    ));
    let mut db = fs::DirBuilder::new();
    db.recursive(true).mode(0o700);
    db.create(&sock_dir).expect("create 0700 sock dir");
    let sock = sock_dir.join("d.sock");
    let op_cred_path = dir.join("op.cred.json");
    let owner_cred_path = dir.join("owner.cred.json");
    let ci_cred_path = dir.join("ci.cred.json");

    // 1. Start real loopback HTTP server for the separate harvester OS process.
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind loopback");
    let addr = listener.local_addr().expect("local addr");
    let srv = thread::spawn(move || {
        if let Ok((mut stream, _)) = listener.accept() {
            let mut buf = [0u8; 1024];
            let _ = stream.read(&mut buf);
            let body = "pipeline,date,vol\nalliance,2025-07-01,4200\n";
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/csv\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = stream.write_all(resp.as_bytes());
            let _ = stream.flush();
        }
    });

    // 2. Spawn REAL `fplined --role daemon` with operator, owner/lead, and CI 0600 credentials.
    let daemon_child = Command::new(env!("CARGO_BIN_EXE_fplined"))
        .args([
            "--role", "daemon",
            "--data-dir", dir.to_str().unwrap(),
            "--socket", sock.to_str().unwrap(),
            "--credential-out", op_cred_path.to_str().unwrap(),
            "--owner-credential-out", owner_cred_path.to_str().unwrap(),
            "--ci-credential-out", ci_cred_path.to_str().unwrap(),
            "--max-requests", "8",
        ])
        .spawn()
        .expect("spawn fplined daemon");

    struct ChildGuard(Option<std::process::Child>);
    impl Drop for ChildGuard {
        fn drop(&mut self) {
            if let Some(mut c) = self.0.take() {
                let _ = c.kill();
                let _ = c.wait();
            }
        }
    }
    let mut daemon_guard = ChildGuard(Some(daemon_child));

    let deadline = std::time::Instant::now() + Duration::from_secs(20);
    while (!ci_cred_path.is_file() || !sock.exists()) && std::time::Instant::now() < deadline {
        thread::sleep(Duration::from_millis(25));
    }
    assert!(ci_cred_path.is_file() && sock.exists(), "fplined daemon did not start cleanly");

    let send = |cred_path: &PathBuf, verb: &str, args: BTreeMap<String, JsonValue>, idem: Option<&str>| -> JsonValue {
        let doc = json::parse(&fs::read(cred_path).unwrap()).unwrap();
        let mut stream = UnixStream::connect(&sock).expect("connect unix socket");
        let req = JsonValue::Object(BTreeMap::from([
            ("credential_id".into(), doc.get("credential_id").unwrap().clone()),
            ("token".into(), doc.get("token").unwrap().clone()),
            ("peer_uid".into(), doc.get("peer_uid").unwrap().clone()),
            ("audience".into(), JsonValue::string("fplined")),
            ("verb".into(), JsonValue::string(verb)),
            ("args".into(), JsonValue::Object(args)),
            ("idempotency_key".into(), idem.map_or(JsonValue::Null, JsonValue::string)),
        ]));
        let mut bytes = json::encode(&req).unwrap();
        bytes.push(b'\n');
        stream.write_all(&bytes).unwrap();
        stream.flush().unwrap();
        let mut line = String::new();
        BufReader::new(stream).read_line(&mut line).unwrap();
        json::parse(line.trim_end().as_bytes()).unwrap()
    };

    // Req 1: world.show over real Unix socket.
    let r1 = send(&op_cred_path, "world.show", BTreeMap::new(), None);
    assert_eq!(jpath(&r1, &["exit"]).as_str(), None);
    assert_eq!(jpath(&r1, &["envelope", "verb"]).as_str(), Some("world.show"));

    // Req 2: with no child measurements the only truthful record is NOT-RUN.
    let r2 = send(
        &ci_cred_path,
        "gate.register",
        BTreeMap::from([
            ("gate_id".into(), JsonValue::string("GATE-RB-01")),
            ("stage".into(), JsonValue::string("M0")),
            ("outcome".into(), JsonValue::string("NOT-RUN")),
            ("reason".into(), JsonValue::string("no measured children installed")),
            ("measured_denominators".into(), JsonValue::unsigned(0)),
        ]),
        Some("fpline1:sho.deplocal.1:gate:m0:GATE-RB-01:mp1:g0"),
    );
    let gtr_id = jpath(&r2, &["envelope", "data", "record_id"]).as_str().unwrap().to_owned();

    // Req 3: a CAS read over a real Unix socket verifies the record only.
    let r3 = send(
        &op_cred_path,
        "gate.run",
        BTreeMap::from([("from_record".into(), JsonValue::string(&gtr_id))]),
        None,
    );
    assert_eq!(jpath(&r3, &["envelope", "data", "cas_payload_verified"]), &JsonValue::Bool(true));
    assert_eq!(jpath(&r3, &["envelope", "data", "cell_gate_unchanged"]), &JsonValue::Bool(true));
    assert_eq!(jpath(&r3, &["envelope", "data", "reproduced"]), &JsonValue::Bool(false));

    // Req 4: obligation.register reserves OB-OAC over real Unix socket.
    let r4 = send(
        &op_cred_path,
        "obligation.register",
        BTreeMap::from([
            ("id".into(), JsonValue::string("ob-mp-1")),
            ("kind".into(), JsonValue::string("OB-OAC")),
            ("event".into(), JsonValue::string("reserve")),
        ]),
        Some("fpline1:sho.deplocal.1:post:oac:ob-mp-1:r:g0"),
    );
    assert_eq!(jpath(&r4, &["envelope", "data", "conservation_verified"]), &JsonValue::Bool(true));

    // Req 5: explain.id resolves OB-OAC over real Unix socket.
    let r5 = send(&op_cred_path, "explain.id", BTreeMap::from([("id".into(), JsonValue::string("OB-OAC"))]), None);
    assert_eq!(jpath(&r5, &["envelope", "data", "kind"]).as_str(), Some("obligation"));

    // Req 6: owner resolves OPEN-001 with gates_rerun=[GATE-RB-01] over real Unix socket.
    let r6 = send(
        &owner_cred_path,
        "open.resolve",
        BTreeMap::from([
            ("open_id".into(), JsonValue::string("OPEN-001")),
            ("decision".into(), JsonValue::string("Multiprocess rerun check")),
            ("evidence".into(), JsonValue::Array(vec![JsonValue::string(&"c".repeat(64))])),
            ("gates_rerun".into(), JsonValue::Array(vec![JsonValue::string("GATE-RB-01")])),
        ]),
        Some("fpline1:sho.deplocal.1:odr:m0:OPEN-001:mp1:g0"),
    );
    assert!(jpath(&r6, &["envelope", "data", "odr_id"]).as_str().is_some());

    let review = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs() as i64;
    loopback_policy::install(&dir, review, &[("cer.mp", "public.feed", &format!("http://{addr}/mp.csv"))]);
    // Req 7: operator stages a real harvest plan via survey.source.harvest --stage-plan (zero outbound network in daemon!).
    let r7 = send(
        &op_cred_path,
        "survey.source.harvest",
        BTreeMap::from([
            ("stage_plan".into(), JsonValue::Bool(true)),
            ("request_id".into(), JsonValue::string("mp-req-001")),
            ("source_key".into(), JsonValue::string("cer.mp")),
            ("endpoint".into(), JsonValue::string(format!("http://{addr}/mp.csv"))),
            ("host_class".into(), JsonValue::string("federal_bulk")),
            ("terms_resolved".into(), JsonValue::Bool(true)),
        ]),
        None,
    );
    assert_eq!(jpath(&r7, &["envelope", "data", "staged"]), &JsonValue::Bool(true));

    // 3a. Single-writer ledger lock enforcement: running harvester while daemon holds ledger lock MUST refuse 542!
    let locked_out = Command::new(env!("CARGO_BIN_EXE_fplined"))
        .args([
            "--role", "harvester",
            "--data-dir", dir.to_str().unwrap(),
            "--once",
            "--loopback-allow",
        ])
        .output()
        .expect("run fplined --role harvester while locked");
    assert!(
        !locked_out.status.success()
            && String::from_utf8_lossy(&locked_out.stderr).contains("FPLINE-REF-542"),
        "expected single-writer FPLINE-REF-542 while daemon holds lock, got status={:?} stderr={}",
        locked_out.status,
        String::from_utf8_lossy(&locked_out.stderr)
    );

    // Req 8 (final request): close daemon cleanly so single-writer lock is released cleanly.
    let _ = send(&op_cred_path, "world.show", BTreeMap::new(), None);
    let status = daemon_guard.0.take().unwrap().wait().expect("wait daemon child");
    assert!(status.success(), "daemon child exited non-zero: {status:?}");

    // 3b. Spawn SEPARATE REAL OS PROCESS `fplined --role harvester --once --loopback-allow` cleanly!
    let harv_out = Command::new(env!("CARGO_BIN_EXE_fplined"))
        .args([
            "--role", "harvester",
            "--data-dir", dir.to_str().unwrap(),
            "--once",
            "--loopback-allow",
        ])
        .output()
        .expect("run fplined --role harvester");
    assert!(
        harv_out.status.success(),
        "fplined --role harvester failed: stdout={} stderr={}",
        String::from_utf8_lossy(&harv_out.stdout),
        String::from_utf8_lossy(&harv_out.stderr)
    );
    let _ = srv.join();
    // Staged plan was archived into processed_plans/ (never deleted!).
    assert!(
        dir.join("harvester").join("processed_plans").join("mp-req-001.json").is_file(),
        "harvester --once must archive staged plan into processed_plans/ without deleting it"
    );

    // 4. Reopen daemon ServiceNode and verify CELL-SRC receipt committed by harvester OS process!
    let mut reopened = open_node(&dir);
    let op_re = reopened.sessions_mut().issue(
        "op-re",
        BTreeSet::from([ServiceRoleCap::OperatorRead]),
        CallerSurface::InteractiveHuman,
        "fplined",
        1000,
    );
    let (ex_s, env_s) = call(&mut reopened, &op_re, "survey.source.harvest", BTreeMap::new(), None);
    assert_eq!(ex_s, ExitCode::Ok);
    assert_eq!(jpath(&env_s, &["data", "receipt_count"]), &JsonValue::unsigned(1));
    assert_eq!(jpath(&env_s, &["data", "daemon_outbound_network"]), &JsonValue::Bool(false));
}

#[test]
fn pass_a_hardening_anchor_lookup_obligation_family_ineligible_lift_and_harvester_560() {
    let dir = temp_dir("pass_a");
    let mut node = open_node(&dir);
    let admin = node.sessions_mut().issue(
        "admin-a",
        BTreeSet::from([
            ServiceRoleCap::PublicRead,
            ServiceRoleCap::OperatorRead,
            ServiceRoleCap::FilingWrite,
            ServiceRoleCap::CiGateRunner,
            ServiceRoleCap::LeadDecision,
        ]),
        CallerSurface::InteractiveHuman,
        "fplined",
        1000,
    );

    // 1. Bug A9: anchor.show --anchor <anc_> returns named anchor or refuses 561 UnknownAnchor.
    let (ex_a0, env_a0) = call(&mut node, &admin, "anchor.show", BTreeMap::new(), None);
    assert_eq!(ex_a0, ExitCode::Ok);
    let first_anc = jpath(&env_a0, &["data", "anchor_id"]).as_str().unwrap().to_owned();
    let (ex_a1, env_a1) = call(
        &mut node,
        &admin,
        "anchor.show",
        BTreeMap::from([("anchor".into(), JsonValue::string(&first_anc))]),
        None,
    );
    assert_eq!(ex_a1, ExitCode::Ok);
    assert_eq!(jpath(&env_a1, &["data", "anchor_id"]).as_str(), Some(first_anc.as_str()));
    let (ex_abad, env_abad) = call(
        &mut node,
        &admin,
        "anchor.show",
        BTreeMap::from([("anchor".into(), JsonValue::string("anc_9999999999999999"))]),
        None,
    );
    assert_eq!(ex_abad, ExitCode::Conflict);
    assert_eq!(jpath(&env_abad, &["refusal", "code"]).as_str(), Some("FPLINE-REF-561"));

    // 2. Bug A6: obligation.register rejects wrong key family (non-'post') with 201 InvalidKeyFamily.
    let (ex_fam, env_fam) = call(
        &mut node,
        &admin,
        "obligation.register",
        BTreeMap::from([
            ("id".into(), JsonValue::string("ob-bad-fam")),
            ("kind".into(), JsonValue::string("OB-OAC")),
            ("event".into(), JsonValue::string("reserve")),
        ]),
        Some("fpline1:sho.deplocal.1:gate:oac:ob-bad-fam:2025-07-01:g0"),
    );
    assert_eq!(ex_fam, ExitCode::Usage);
    assert_eq!(jpath(&env_fam, &["refusal", "title"]).as_str(), Some("InvalidKeyFamily"));

    // 3. Bug A4 + A1 + A3: zero-denominator FAIL does not open stop; ineligible PASS cannot lift stop; bad lift_stop bool refuses 201.
    let (ex_z0, env_z0) = call(
        &mut node,
        &admin,
        "gate.register",
        BTreeMap::from([
            ("gate_id".into(), JsonValue::string("GATE-RB-01")),
            ("stage".into(), JsonValue::string("M0")),
            ("outcome".into(), JsonValue::string("FAIL")),
            ("measured_denominators".into(), JsonValue::unsigned(0)),
            ("reason".into(), JsonValue::string("zero denom")),
        ]),
        Some("fpline1:sho.deplocal.1:gate:m0:GATE-RB-01:z0:g0"),
    );
    assert_eq!(ex_z0, ExitCode::Ok, "{env_z0:?}");
    assert_eq!(jpath(&env_z0, &["data", "ob_m0_stop_open"]), &JsonValue::Bool(false));

    // Real eligible FAIL -> opens stop.
    let (ex_f, env_f) = call(
        &mut node,
        &admin,
        "gate.register",
        BTreeMap::from([
            ("gate_id".into(), JsonValue::string("GATE-RB-01")),
            ("stage".into(), JsonValue::string("M0")),
            ("outcome".into(), JsonValue::string("FAIL")),
            ("reason".into(), JsonValue::string("real fail")),
        ]),
        Some("fpline1:sho.deplocal.1:gate:m0:GATE-RB-01:f_elig:g0"),
    );
    assert_eq!(ex_f, ExitCode::Ok);
    let gtr_fail = jpath(&env_f, &["data", "record_id"]).as_str().unwrap().to_owned();
    assert_eq!(jpath(&env_f, &["data", "ob_m0_stop_open"]), &JsonValue::Bool(true));

    // Ineligible claim_kind=D PASS MUST NOT satisfy stop-lift requirement (Bug A1)!
    let (ex_pd, _) = call(
        &mut node,
        &admin,
        "gate.register",
        BTreeMap::from([
            ("gate_id".into(), JsonValue::string("GATE-RB-01")),
            ("stage".into(), JsonValue::string("M0")),
            ("outcome".into(), JsonValue::string("PASS")),
            ("claim_kind".into(), JsonValue::string("D")),
        ]),
        Some("fpline1:sho.deplocal.1:gate:m0:GATE-RB-01:p_inelig:g0"),
    );
    assert_eq!(ex_pd, ExitCode::Ok);
    let (ex_lift_bad, env_lift_bad) = call(
        &mut node,
        &admin,
        "gate.decision.register",
        BTreeMap::from([
            ("decision".into(), JsonValue::string("resume")),
            ("cite".into(), JsonValue::string(&gtr_fail)),
            ("reason".into(), JsonValue::string("cannot lift on D pass")),
            ("lift_stop".into(), JsonValue::Bool(true)),
        ]),
        Some("fpline1:sho.deplocal.1:dec:m0:GATE-RB-01:badlift:g0"),
    );
    assert_eq!(ex_lift_bad, ExitCode::DomainLaw);
    assert_eq!(jpath(&env_lift_bad, &["refusal", "code"]).as_str(), Some("FPLINE-REF-206"));

    // Invalid non-bool lift_stop refuses 201 Usage (Bug A3).
    let (ex_type, env_type) = call(
        &mut node,
        &admin,
        "gate.decision.register",
        BTreeMap::from([
            ("decision".into(), JsonValue::string("resume")),
            ("cite".into(), JsonValue::string(&gtr_fail)),
            ("reason".into(), JsonValue::string("bad type")),
            ("lift_stop".into(), JsonValue::string("yes")),
        ]),
        Some("fpline1:sho.deplocal.1:dec:m0:GATE-RB-01:badtype:g0"),
    );
    assert_eq!(ex_type, ExitCode::Usage);
    assert_eq!(jpath(&env_type, &["refusal", "title"]).as_str(), Some("InvalidLiftStop"));

    // Bug A2: gate.run --from-record returns cas_payload_verified == true.
    let (ex_gr, env_gr) = call(
        &mut node,
        &admin,
        "gate.run",
        BTreeMap::from([("from_record".into(), JsonValue::string(&gtr_fail))]),
        None,
    );
    assert_eq!(ex_gr, ExitCode::Ok, "{env_gr:?}");
    assert_eq!(jpath(&env_gr, &["data", "cas_payload_verified"]), &JsonValue::Bool(true));

    // 4. Bug A8: Harvester refuses 560 KeyConflict when completed request_id is reused with a different endpoint!
    #[cfg(feature = "m0")]
    {
        use fpline_harvest::governor::{HostClass, HostConfig};
        use fpline_service::harvester::{
            HarvestItemOutcome, HarvestWorkItem, HarvesterConfig, HarvesterEngine, LoopbackHttpTransport,
        };
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
        let addr = listener.local_addr().expect("addr");
        let srv = thread::spawn(move || {
            if let Ok((mut s, _)) = listener.accept() {
                let mut b = [0u8; 512];
                let _ = s.read(&mut b);
                let _ = s.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok");
            }
        });
        let hdir = temp_dir("pass_a_h560");
        let now = 1_767_225_600i64;
        let hosts = vec![HostConfig {
            host: "127.0.0.1".into(),
            class: HostClass::FederalBulk,
            initial_backoff_seconds: 1,
            maximum_backoff_seconds: 10,
        }];
        loopback_policy::install(&hdir, now, &[("cer.one", "cer", &format!("http://{addr}/one"))]);
        let mut cfg = HarvesterConfig::new(hdir);
        cfg.allow_loopback = true;
        let mut eng = HarvesterEngine::open(cfg, hosts, now).expect("open harvester");
        let item1 = HarvestWorkItem {
            request_id: "req-dup-560".into(),
            source_key: "cer.one".into(),
            feed: "cer".into(),
            endpoint: format!("http://{addr}/one"),
            host_class: HostClass::FederalBulk,
            requires_api_key: false,
            terms_resolved: true,
            terms_reviewed_at_unix: now,
            robots_disallowed: false,
            expected_format: "text/plain".into(),
        };
        let r1 = eng.execute_batch(&[item1.clone()], &LoopbackHttpTransport, now).expect("b1");
        let _ = srv.join();
        assert_eq!(r1.stored_count, 1);

        let mut item_conflict = item1;
        item_conflict.endpoint = format!("http://{addr}/DIFFERENT");
        let r2 = eng.execute_batch(&[item_conflict], &LoopbackHttpTransport, now + 5).expect("b2");
        assert_eq!(r2.refused_count, 1);
        assert!(matches!(r2.items[0], HarvestItemOutcome::Refused { code: 560, .. }));
    }
}

#[cfg(feature = "m0")]
#[test]
fn bd066_reg_show_diff_and_list_verbs_enforce_vintages_and_pending_floor() {
    let dir = temp_dir("bd066_reg");
    let mut node = open_node(&dir);
    let reader = node.sessions_mut().issue(
        "pub-reg",
        BTreeSet::from([ServiceRoleCap::PublicRead]),
        CallerSurface::InteractiveHuman,
        "fplined",
        1000,
    );

    // 1. reg.show without --as-of refuses 221 VintageUnspecified.
    let (ex_no_vint, env_no_vint) = call(
        &mut node,
        &reader,
        "reg.show",
        BTreeMap::from([("cite".into(), JsonValue::string("18 CFR 342.3"))]),
        None,
    );
    assert_eq!(ex_no_vint, ExitCode::DomainLaw);
    assert_eq!(
        env_no_vint.get("refusal").and_then(|r| r.get("code")).and_then(JsonValue::as_str),
        Some("FPLINE-REF-221")
    );

    // 2. Historical reg.show at 2025-07-01 replays the historical 2025-07-01 edition with sha256 + locators.
    let (ex_hist, env_hist) = call(
        &mut node,
        &reader,
        "reg.show",
        BTreeMap::from([
            ("cite".into(), JsonValue::string("18 CFR 342.3")),
            ("as_of".into(), JsonValue::string("2025-07-01")),
        ]),
        None,
    );
    assert_eq!(ex_hist, ExitCode::Ok, "{env_hist:?}");
    assert_eq!(
        env_hist.get("data").and_then(|d| d.get("edition")).and_then(JsonValue::as_str),
        Some("2025-07-01")
    );

    // 3. reg.show on 49 CFR 192.933 reports regime_pending == true (PHMSA-2025-0019) while serving in-force edition.
    let (ex_192, env_192) = call(
        &mut node,
        &reader,
        "reg.show",
        BTreeMap::from([
            ("cite".into(), JsonValue::string("49 CFR 192.933")),
            ("as_of".into(), JsonValue::string("2026-11-27")),
        ]),
        None,
    );
    assert_eq!(ex_192, ExitCode::Ok, "{env_192:?}");
    assert_eq!(
        env_192.get("data").and_then(|d| d.get("regime_pending")),
        Some(&JsonValue::Bool(true))
    );

    // 4. reg.diff compares 2025-07-01 vs 2026-11-25 preserving hashes and locators.
    let (ex_diff, env_diff) = call(
        &mut node,
        &reader,
        "reg.diff",
        BTreeMap::from([
            ("cite".into(), JsonValue::string("18 CFR 342.3")),
            ("from".into(), JsonValue::string("2025-07-01")),
            ("to".into(), JsonValue::string("2026-11-25")),
        ]),
        None,
    );
    assert_eq!(ex_diff, ExitCode::Ok, "{env_diff:?}");
    assert_eq!(
        env_diff.get("data").and_then(|d| d.get("changed_count")),
        Some(&JsonValue::unsigned(1))
    );
    let Some(JsonValue::Array(diff_entries)) = env_diff.get("data").and_then(|d| d.get("entries")) else {
        panic!("expected entries array in reg.diff reply");
    };
    assert!(
        diff_entries[1]
            .get("from_raw_sha256")
            .and_then(JsonValue::as_str)
            .is_some_and(|s| s.starts_with("sha256:"))
    );
    assert!(
        diff_entries[1]
            .get("to_text")
            .and_then(JsonValue::as_str)
            .is_some_and(|s| s.contains("operative 2026–2031"))
    );

    // 5. reg.list --pending returns exactly the 5 PHMSA-2025-0019 pending rows.
    let (ex_list, env_list) = call(
        &mut node,
        &reader,
        "reg.list",
        BTreeMap::from([("pending".into(), JsonValue::Bool(true))]),
        None,
    );
    assert_eq!(ex_list, ExitCode::Ok, "{env_list:?}");
    assert_eq!(
        env_list.get("data").and_then(|d| d.get("count")),
        Some(&JsonValue::unsigned(5))
    );
}

#[cfg(feature = "m0")]
#[test]
fn identity_question_rejects_bad_selectors_before_reads_and_never_elevates_a_reader() {
    let mut node = open_node(&temp_dir("qst_identity"));
    let reader = node.sessions_mut().issue("reader", BTreeSet::from([ServiceRoleCap::PublicRead]),
        CallerSurface::Agent, "fplined", 1000);
    let operator = node.sessions_mut().issue("operator", BTreeSet::from([
        ServiceRoleCap::PublicRead, ServiceRoleCap::OperatorRead,
    ]), CallerSurface::Agent, "fplined", 1000);
    let heads = node.ledger().all_heads();
    let JsonValue::Object(request) = json::parse(br#"{
        "question_id":"Q-DATA-06","company_id":"C000101","opid":"47",
        "history_id":"f6-respondents","policy_id":"pol-w25","cut_unix_secs":1735689600,
        "disclosure_use":{"venue":{"type":"internal","name":"internal-crosswalk"},"form":"typed_value","sources":[]}
    }"#).unwrap() else { panic!("object expected") };
    for field in request.keys() {
        let mut missing = request.clone();
        missing.remove(field);
        let (exit, env) = call(&mut node, &operator, "question.run", missing, None);
        assert_eq!(exit, ExitCode::Usage, "{field}");
        assert!(env.get("data").unwrap().get("steps").is_none());
    }
    for (field, bad) in [
        ("company_id", JsonValue::string("c000101")),
        ("opid", JsonValue::string("047")),
        ("opid", JsonValue::string("0")),
        ("opid", JsonValue::string("100000")),
        ("opid", JsonValue::unsigned(47)),
        ("history_id", JsonValue::string(" history")),
        ("cut_unix_secs", JsonValue::string("0123")),
        ("valid_at_unix_secs", JsonValue::string("9223372036854775808")),
        ("disclosure_use", JsonValue::string("{}")),
        ("disclosure_use", json::parse(br#"{"form":"free_text"}"#).unwrap()),
        ("disclosure_use", json::parse(br#"{"venue":{"type":"public","name":"internal-crosswalk"}}"#).unwrap()),
        ("disclosure_use", json::parse(br#"{"sources":[{"source":"x"}]}"#).unwrap()),
        ("link_id", JsonValue::string("override")),
        ("join_floor", JsonValue::string("0.01")),
    ] {
        let mut invalid = request.clone();
        invalid.insert(field.into(), bad);
        let (exit, env) = call(&mut node, &operator, "question.run", invalid, None);
        assert_eq!(exit, ExitCode::Usage, "{field}");
        assert!(env.get("data").unwrap().get("steps").is_none());
    }
    // Without an admitted history only an operator can reach the domain refusal.
    for (user, expected) in [(&reader, ExitCode::Authorization), (&operator, ExitCode::DomainLaw)] {
        let (exit, env) = call(&mut node, user, "question.run", request.clone(), None);
        assert_eq!(exit, expected, "{env:?}");
        let data = env.get("data").unwrap();
        assert!(data.get("same_company").is_none());
        assert_eq!(data.get("authority_unchanged"), Some(&JsonValue::Bool(true)));
        let Some(JsonValue::Array(steps)) = data.get("steps") else { panic!("missing failed read") };
        assert_eq!(steps.len(), 1);
        assert_eq!(steps[0].get("verb").unwrap().as_str(), Some("alignment.xwalk.get"));
        assert_eq!(steps[0].get("ok"), Some(&JsonValue::Bool(false)));
        assert_eq!(steps[0].get("envelope").unwrap().get("refusal"), env.get("refusal"));
    }
    assert_eq!(node.ledger().all_heads(), heads);
}

#[cfg(feature = "m0")]
#[test]
fn terminal_question_discovery_exposes_selectors_and_declared_boundaries() {
    let mut node = open_node(&temp_dir("qst_terminal"));
    let reader = node.sessions_mut().issue("reader", BTreeSet::from([ServiceRoleCap::PublicRead]),
        CallerSurface::Agent, "fplined", 1000);
    let heads = node.ledger().all_heads();
    let mut human = |verb: &str, key: &str, value: &str| {
        let reply = node.dispatch(ServiceRequest {
            credential: reader.clone(), peer_uid: 1000, audience: "fplined".into(),
            verb: verb.into(), args: BTreeMap::from([(key.into(), JsonValue::string(value))]),
            idempotency_key: None,
        });
        assert_eq!(reply.exit, ExitCode::Ok);
        reply.human
    };
    let list = human("question.list", "match", "q-data-01");
    assert!(list.contains("Q-DATA-01  M0 active") && !list.contains("Q-AGENT-01"));
    let shown = human("question.show", "question_id", "Q-DATA-01");
    assert!(shown.contains("--feeds  source_feed (required)"));
    assert!(shown.contains("survey.source.list [read] feeds={feeds}"));
    assert!(shown.contains("survey.terms.show [read] source_key=$previous.sources[].source_key"));
    let rates = human("question.show", "question_id", "Q-RATES-01");
    assert!(rates.contains("--oracle") && rates.contains("(default final)"));
    let declared = human("question.show", "question_id", "Q-DEC-01");
    assert!(declared.contains("M2 declared") && !declared.contains("--family"));
    assert!(declared.contains("visible event and decision inputs"));
    assert_eq!(node.ledger().all_heads(), heads);
}

#[cfg(feature = "m0")]
#[test]
fn data_question_joins_the_matching_policy_for_every_source_without_writes() {
    let mut node = open_node(&temp_dir("qst_source_terms"));
    let reader = node.sessions_mut().issue("reader", BTreeSet::from([ServiceRoleCap::PublicRead]),
        CallerSurface::Agent, "fplined", 1000);
    let args = BTreeMap::from([("question_id".to_string(), JsonValue::string("Q-DATA-01"))]);
    let heads = node.ledger().all_heads();
    let (exit, shown) = call(&mut node, &reader, "question.show", args.clone(), None);
    assert_eq!(exit, ExitCode::Ok);
    let card = shown.get("data").unwrap().get("card").unwrap();
    let Some(JsonValue::Array(recipe)) = card.get("recipe") else { panic!("missing recipe") };
    assert_eq!(recipe[0].get("args").unwrap().get("feeds").unwrap().as_str(), Some("{feeds}"));
    assert_eq!(recipe[1].get("args").unwrap().get("source_key").unwrap().as_str(),
        Some("$previous.sources[].source_key"));
    for (feed, keys) in [
        ("48.6", &["phmsa.files", "phmsa.files.npms_county_mileage"][..]),
        ("crosswalk.identity", &["eia.files.ngqs_176", "phmsa.files.npms_county_mileage", "phmsa.files.opid_list"][..]),
        ("ferc.552", &["ferc.data_api", "ferc.data_api.0", "ferc.data_api.1"][..]),
        ("48.60", &[][..]),
    ] {
        let mut selectors = args.clone();
        selectors.insert("feeds".into(), JsonValue::string(feed));
        let (exit, run) = call(&mut node, &reader, "question.run", selectors.clone(), None);
        assert_eq!(exit, ExitCode::Ok, "{run:?}");
        let data = run.get("data").unwrap();
        assert_eq!(data.get("authority_unchanged"), Some(&JsonValue::Bool(true)));
        assert_eq!(data.get("pinned_anchor"), run.get("anchor"));
        assert_eq!(data.get("questions_registry_digest"), shown.get("data").unwrap().get("questions_registry_digest"));
        assert_eq!(data.get("next_action"), Some(&JsonValue::Null));
        assert_eq!(data.get("feeds").unwrap().as_str(), Some(feed));
        assert_eq!(data.get("publication").unwrap().as_str(), Some(if keys.is_empty() { "no_matching_sources" } else { "blocked" }));
        let Some(JsonValue::Array(steps)) = data.get("steps") else { panic!("missing trace") };
        let Some(JsonValue::Array(sources)) = data.get("sources") else { panic!("missing summaries") };
        assert_eq!(steps.len(), 1 + keys.len());
        assert_eq!(sources.len(), keys.len());
        assert_eq!(steps[0].get("verb").unwrap().as_str(), Some("survey.source.list"));
        assert_eq!(data.get("source_count"), Some(&JsonValue::unsigned(keys.len() as u64)));
        for ((summary, step), key) in sources.iter().zip(&steps[1..]).zip(keys) {
            assert_eq!(step.get("verb").unwrap().as_str(), Some("survey.terms.show"));
            let envelope = step.get("envelope").unwrap();
            assert_eq!(envelope.get("anchor"), run.get("anchor"));
            let terms = envelope.get("data").unwrap();
            assert_eq!(summary.get("source_key").unwrap().as_str(), Some(*key));
            assert_eq!(summary.get("publication").unwrap().as_str(), Some("terms_unresolved"));
            assert_eq!(terms.get("catalog_digest"), data.get("catalog_digest"));
            for field in ["source_key", "terms_id", "terms_digest", "licence_class", "attribution", "publication"] {
                assert_eq!(summary.get(field), terms.get(field), "{field}");
            }
        }
        assert_eq!(call(&mut node, &reader, "question.run", selectors, None).1.get("data"), Some(data));
    }
    for bad in [None, Some(JsonValue::unsigned(15)), Some(JsonValue::string(" 15")),
                Some(JsonValue::string("48..6")), Some(JsonValue::string("{feeds}")),
                Some(JsonValue::string("x".repeat(257)))] {
        let mut selectors = args.clone();
        if let Some(feed) = bad { selectors.insert("feeds".into(), feed); }
        let (exit, err) = call(&mut node, &reader, "question.run", selectors, None);
        assert_eq!(exit, ExitCode::Usage, "{err:?}");
        assert!(err.get("data").unwrap().get("steps").is_none());
    }
    assert_eq!(node.ledger().all_heads(), heads);
}

#[cfg(feature = "m0")]
#[test]
fn survey_source_and_terms_verbs_serve_live_catalog_and_refuse_240() {
    let dir = temp_dir("survey-sources");
    let mut node = open_node(&dir);
    let reader = node.sessions_mut().issue(
        "reader-1",
        BTreeSet::from([ServiceRoleCap::PublicRead]),
        CallerSurface::InteractiveHuman,
        "fplined",
        1000,
    );

    // 1. The parent cards, individual FERC datasets and identity inputs are discoverable.
    let (ex_list, env_list) = call(&mut node, &reader, "survey.source.list", BTreeMap::new(), None);
    assert_eq!(ex_list, ExitCode::Ok, "{env_list:?}");
    assert_eq!(
        env_list.get("data").and_then(|d| d.get("count")),
        Some(&JsonValue::unsigned(33))
    );
    let mut filters = BTreeMap::from([
        ("family".into(), JsonValue::string("ferc.data_api")),
        ("feeds".into(), JsonValue::string("ferc.552")),
        ("licence".into(), JsonValue::string("L0")),
        ("access".into(), JsonValue::string("keyed")),
    ]);
    let (ex_filtered, env_filtered) = call(&mut node, &reader, "survey.source.list", filters.clone(), None);
    assert_eq!(ex_filtered, ExitCode::Ok, "{env_filtered:?}");
    let filtered = env_filtered.get("data").unwrap();
    assert_eq!(filtered.get("catalog_digest"), env_list.get("data").unwrap().get("catalog_digest"));
    let Some(JsonValue::Array(rows)) = filtered.get("sources") else { panic!("missing source rows") };
    let keys: Vec<_> = rows.iter().map(|r| r.get("source_key").unwrap().as_str().unwrap()).collect();
    assert_eq!(keys, ["ferc.data_api", "ferc.data_api.0", "ferc.data_api.1"]);
    for row in rows {
        assert_eq!(row.get("terms_valid"), Some(&JsonValue::Bool(false)));
        assert!(row.get("latency").and_then(|l| l.get("expected_seconds")).is_some());
    }
    filters.insert("access".into(), JsonValue::string("public_keyless"));
    let (ex_empty, env_empty) = call(&mut node, &reader, "survey.source.list", filters, None);
    assert_eq!(ex_empty, ExitCode::Ok);
    assert_eq!(env_empty.get("data").unwrap().get("count"), Some(&JsonValue::unsigned(0)));
    for (key, value) in [("family", JsonValue::string("phmsa.")), ("feeds", JsonValue::Bool(false)),
                         ("licence", JsonValue::string("L8")), ("access", JsonValue::string("automatic")),
                         ("unknown", JsonValue::string("ignored"))] {
        let (ex, _) = call(&mut node, &reader, "survey.source.list", BTreeMap::from([(key.into(), value)]), None);
        assert_eq!(ex, ExitCode::Usage, "{key}");
    }

    // A qualified dataset has a classified, zero-probe link plan even while
    // ordinary access is blocked. The terms pin belongs to that exact row.
    for row in &rows[1..] {
        let key = row.get("source_key").unwrap();
        let args = BTreeMap::from([("source_key".into(), key.clone())]);
        let (ex_denied, denied) = call(&mut node, &reader, "survey.source.check", args.clone(), None);
        assert_eq!(ex_denied, ExitCode::Authorization);
        assert_eq!(denied.get("refusal").unwrap().get("code").unwrap().as_str(), Some("FPLINE-REF-342"));
        let mut plan_args = args;
        plan_args.insert("link_check".into(), JsonValue::Bool(true));
        let (ex_plan, env_plan) = call(&mut node, &reader, "survey.source.check", plan_args.clone(), None);
        assert_eq!(ex_plan, ExitCode::Ok, "{env_plan:?}");
        let plan = env_plan.get("data").unwrap();
        assert_eq!(plan.get("catalog_digest"), filtered.get("catalog_digest"));
        assert_eq!(plan.get("source_key"), Some(key));
        assert_eq!(plan.get("terms_digest"), row.get("terms_digest"));
        let Some(JsonValue::Array(entries)) = plan.get("entries") else { panic!("missing link plan") };
        assert_eq!(entries.iter().map(|e| e.get("target").unwrap().as_str().unwrap()).collect::<Vec<_>>(),
                   ["data", "terms", "robots"]);
        assert_eq!(entries[0].get("endpoint"), row.get("url_template"));
        for entry in entries {
            assert_eq!(entry.get("attempt"), Some(&JsonValue::Bool(false)));
            assert_eq!(entry.get("refusal_code"), Some(&JsonValue::unsigned(340)));
            assert_eq!(entry.get("admission_fingerprint"), Some(&JsonValue::Null));
        }
        for invalid in [JsonValue::Bool(true), JsonValue::Object(BTreeMap::from([
            ("dataset".into(), JsonValue::string("45")),
        ]))] {
            plan_args.insert("params".into(), invalid);
            let (ex, _) = call(&mut node, &reader, "survey.source.check", plan_args.clone(), None);
            assert_eq!(ex, ExitCode::Usage);
        }
    }

    // 2. survey.source.show returns exact FERC eCollection SourceCard metadata with fail-closed terms_valid=false.
    let (ex_show, env_show) = call(
        &mut node,
        &reader,
        "survey.source.show",
        BTreeMap::from([("source_key".into(), JsonValue::string("ferc.ecollection"))]),
        None,
    );
    assert_eq!(ex_show, ExitCode::Ok, "{env_show:?}");
    let d_show = env_show.get("data").expect("source data");
    assert_eq!(d_show.get("publisher").and_then(JsonValue::as_str), Some("FERC"));
    assert_eq!(d_show.get("access").and_then(JsonValue::as_str), Some("public_keyless"));
    assert_eq!(d_show.get("terms_valid"), Some(&JsonValue::Bool(false)));
    let (ex_bound, env_bound) = call(
        &mut node, &reader, "survey.terms.show",
        BTreeMap::from([("source_key".into(), JsonValue::string("ferc.ecollection"))]), None,
    );
    assert_eq!(ex_bound, ExitCode::Ok);
    for key in ["catalog_digest", "catalog_epoch", "terms_digest", "licence_class", "access_method"] {
        assert!(d_show.get(key).is_some());
        assert_eq!(d_show.get(key), env_bound.get("data").unwrap().get(key));
    }

    // 3. survey.terms.show returns bound AccessTerms with OPEN-010 ruling ref and valid=false for ebb.alliance.
    let (ex_terms, env_terms) = call(
        &mut node,
        &reader,
        "survey.terms.show",
        BTreeMap::from([("source_key".into(), JsonValue::string("ebb.alliance"))]),
        None,
    );
    assert_eq!(ex_terms, ExitCode::Ok, "{env_terms:?}");
    let d_terms = env_terms.get("data").expect("terms data");
    assert_eq!(d_terms.get("terms_id").and_then(JsonValue::as_str), Some("TERMS-ebb-alliance"));
    assert_eq!(d_terms.get("valid"), Some(&JsonValue::Bool(false)));
    assert_eq!(d_terms.get("grants_count"), Some(&JsonValue::unsigned(0)));
    assert!(matches!(
        d_terms.get("owner_ruling_refs"),
        Some(JsonValue::Array(arr)) if arr.iter().any(|v| v.as_str() == Some("OPEN-010"))
    ));

    // 4. Unknown source key refuses 240 NoSourceCard on source.show, terms.show, and source.check.
    for verb in ["survey.source.show", "survey.terms.show", "survey.source.check"] {
        let (ex_miss, env_miss) = call(
            &mut node,
            &reader,
            verb,
            BTreeMap::from([("source_key".into(), JsonValue::string("unknown.source"))]),
            None,
        );
        assert_eq!(ex_miss, ExitCode::DomainLaw, "{verb}: {env_miss:?}");
        assert_eq!(
            env_miss.get("refusal").and_then(|r| r.get("code")).and_then(JsonValue::as_str),
            Some("FPLINE-REF-240")
        );
    }

    // 5. survey.source.check runs real fpline-harvest::SourceCatalog::admit dry-run:
    //    missing template param -> 201 Usage; uncaptured valid=false source -> fail-closed refusal (exit 7).
    let (ex_mp, env_mp) = call(
        &mut node,
        &reader,
        "survey.source.check",
        BTreeMap::from([("source_key".into(), JsonValue::string("ferc.ecollection"))]),
        None,
    );
    assert_eq!(ex_mp, ExitCode::Usage, "{env_mp:?}");

    let (ex_fc, env_fc) = call(
        &mut node,
        &reader,
        "survey.source.check",
        BTreeMap::from([
            ("source_key".into(), JsonValue::string("ebb.alliance")),
            ("params".into(), JsonValue::Object(BTreeMap::from([("dataset".into(), JsonValue::string("oac"))]))),
        ]),
        None,
    );
    assert_eq!(ex_fc, ExitCode::Authorization, "{env_fc:?}");
    assert!(
        matches!(
            env_fc.get("refusal").and_then(|r| r.get("code")).and_then(JsonValue::as_str),
            Some("FPLINE-REF-340" | "FPLINE-REF-341" | "FPLINE-REF-343" | "FPLINE-REF-344")
        ),
        "expected fail-closed §47.12 refusal, got {env_fc:?}"
    );
}

#[cfg(feature = "m0")]
#[test]
fn gate_run_gate_rb_01_evaluates_composite_and_refuses_live_mode_305() {
    // 1. Live-advisory mode refuses gate.run GATE-RB-01 with 305 WorldMismatch while gate.check succeeds!
    let live_dir = temp_dir("rb01-live");
    let mut live_node = ServiceNode::open(
        ProcessRole::Daemon,
        &live_dir,
        WorldId::parse("live.deplocal.1").expect("live world"),
        [0x77; 32],
        None,
    )
    .expect("open live node");
    let live_reader = live_node.sessions_mut().issue(
        "reader-live",
        BTreeSet::from([ServiceRoleCap::PublicRead]),
        CallerSurface::InteractiveHuman,
        "fplined",
        1000,
    );
    let (ex_live_run, env_live_run) = call(
        &mut live_node,
        &live_reader,
        "gate.run",
        BTreeMap::from([("gate_id".into(), JsonValue::string("GATE-RB-01"))]),
        None,
    );
    assert_eq!(ex_live_run, ExitCode::Authorization);
    assert_eq!(
        env_live_run.get("refusal").and_then(|r| r.get("code")).and_then(JsonValue::as_str),
        Some("FPLINE-REF-305")
    );
    let (ex_live_chk, _) = call(
        &mut live_node,
        &live_reader,
        "gate.check",
        BTreeMap::from([("milestone".into(), JsonValue::string("M0"))]),
        None,
    );
    assert_eq!(ex_live_chk, ExitCode::Ok);

    // 2. Shadow mode: mint a real cut anchor first, then evaluate incomplete -> FAIL + stop_request -> PASS.
    let dir = temp_dir("rb01-shadow");
    let input = gate_inputs::seed(&dir);
    let cited = JsonValue::Array(vec![JsonValue::string(input.content_digest.to_hex())]);
    let mut node = open_node(&dir);
    let ci = node.sessions_mut().issue(
        "ci-runner",
        BTreeSet::from([
            ServiceRoleCap::PublicRead,
            ServiceRoleCap::OperatorRead,
            ServiceRoleCap::FilingWrite,
            ServiceRoleCap::CiGateRunner,
        ]),
        CallerSurface::Agent,
        "fplined",
        1000,
    );
    // Mint a real candidate cut anchor via filing.ingest (unknown --anchor must refuse 201).
    let (ex_bad_anc, _) = call(
        &mut node,
        &ci,
        "gate.run",
        BTreeMap::from([
            ("gate_id".into(), JsonValue::string("GATE-RB-01")),
            ("anchor".into(), JsonValue::string("anc_nonexistent")),
        ]),
        None,
    );
    assert_eq!(ex_bad_anc, ExitCode::DomainLaw);

    let (ex_ing, env_ing) = call(
        &mut node,
        &ci,
        "filing.ingest",
        BTreeMap::from([
            ("fact_id".into(), JsonValue::string("ff_rb01_seed")),
            ("company_id".into(), JsonValue::string("C001060")),
            ("form_kind".into(), JsonValue::string("Form6")),
            ("report_year".into(), JsonValue::unsigned(2025)),
            ("schedule".into(), JsonValue::string("p700")),
            ("line_code".into(), JsonValue::string("11")),
            ("amount_unit".into(), JsonValue::string("bbl")),
            ("amount_mantissa".into(), JsonValue::string("1000")),
            ("amount_scale".into(), JsonValue::unsigned(0)),
        ]),
        Some("fpline1:sho.deplocal.1:fil:C001060:ff_rb01_seed:FY2025:g0"),
    );
    assert_eq!(ex_ing, ExitCode::Ok, "{env_ing:?}");
    let cut_anc = env_ing
        .get("anchor")
        .and_then(JsonValue::as_str)
        .expect("real anchor minted by filing.ingest")
        .to_owned();
    let cut_anc = cut_anc.as_str();
    let (ex_inc, env_inc) = call(
        &mut node,
        &ci,
        "gate.run",
        BTreeMap::from([
            ("gate_id".into(), JsonValue::string("GATE-RB-01")),
            ("anchor".into(), JsonValue::string(cut_anc)),
            ("commit".into(), JsonValue::string("deadbeef")),
        ]),
        None,
    );
    assert_eq!(ex_inc, ExitCode::Ok, "{env_inc:?}");
    let d_inc = env_inc.get("data").expect("data");
    assert_eq!(d_inc.get("disposition").and_then(JsonValue::as_str), Some("NOT-RUN"));
    assert_eq!(d_inc.get("acceptance_permitted"), Some(&JsonValue::Bool(false)));
    assert_eq!(d_inc.get("stop_request"), Some(&JsonValue::Null));

    // Seed an eligible blocking FAIL on GATE-RB-04 -> immediate FAIL + stop_request!
    let (ex_f, _) = call(
        &mut node,
        &ci,
        "gate.register",
        BTreeMap::from([
            ("gate_id".into(), JsonValue::string("GATE-RB-04")),
            ("stage".into(), JsonValue::string("M0")),
            ("outcome".into(), JsonValue::string("FAIL")),
            ("subject".into(), JsonValue::string("M0")),
            ("commit".into(), JsonValue::string("deadbeef")),
            ("input_digests".into(), cited.clone()),
            ("anchor".into(), JsonValue::string(cut_anc)),
        ]),
        Some("fpline1:sho.deplocal.1:gate:GATE-RB-04:M0:NT:g1"),
    );
    assert_eq!(ex_f, ExitCode::Ok);
    let (ex_adv, env_adv) = call(
        &mut node,
        &ci,
        "gate.run",
        BTreeMap::from([
            ("gate_id".into(), JsonValue::string("GATE-RB-01")),
            ("anchor".into(), JsonValue::string(cut_anc)),
            ("commit".into(), JsonValue::string("deadbeef")),
        ]),
        None,
    );
    assert_eq!(ex_adv, ExitCode::Ok, "{env_adv:?}");
    let d_adv = env_adv.get("data").expect("data");
    assert_eq!(d_adv.get("disposition").and_then(JsonValue::as_str), Some("FAIL"));
    assert!(d_adv.get("stop_request").and_then(|s| s.get("failing_stages")).is_some());

    // Register all 9 blocking PASS witnesses at the same cut (including newer PASS for GATE-RB-04).
    let stages = [
        ("GATE-DATA-02", "M0", "g1"),
        ("GATE-STORE-01", "k", "g1"),
        ("KA-RB-01", "nopr", "g1"),
        ("KA-RB-01", "final", "g2"),
        ("KA-RB-02", "M0/multiplier", "g1"),
        ("KA-RB-02", "M0/movement", "g2"),
        ("KA-RB-03", "M0", "g1"),
        ("KA-RB-04", "M0", "g1"),
        ("GATE-RB-04", "M0", "g2"),
    ];
    for (gid, stg, gen_s) in stages {
        let key = format!("fpline1:sho.deplocal.1:gate:{gid}:M0:NT:{gen_s}");
        let (ex_r, env_r) = call(
            &mut node,
            &ci,
            "gate.register",
            BTreeMap::from([
                ("gate_id".into(), JsonValue::string(gid)),
                ("stage".into(), JsonValue::string(stg)),
                ("outcome".into(), JsonValue::string("PASS")),
                ("subject".into(), JsonValue::string("M0")),
                ("commit".into(), JsonValue::string("deadbeef")),
                ("input_digests".into(), cited.clone()),
                ("anchor".into(), JsonValue::string(cut_anc)),
            ]),
            Some(&key),
        );
        assert_eq!(ex_r, ExitCode::Ok, "{gid}/{stg}: {env_r:?}");
    }
    let (ex_ok, env_ok) = call(
        &mut node,
        &ci,
        "gate.run",
        BTreeMap::from([
            ("gate_id".into(), JsonValue::string("GATE-RB-01")),
            ("anchor".into(), JsonValue::string(cut_anc)),
            ("commit".into(), JsonValue::string("deadbeef")),
        ]),
        None,
    );
    assert_eq!(ex_ok, ExitCode::Ok, "{env_ok:?}");
    let d_ok = env_ok.get("data").expect("data");
    assert_eq!(d_ok.get("disposition").and_then(JsonValue::as_str), Some("PASS"));
    assert_eq!(d_ok.get("acceptance_permitted"), Some(&JsonValue::Bool(true)));
    assert_eq!(d_ok.get("bd_107_report_attendance_met"), Some(&JsonValue::Bool(false)));
    assert_eq!(d_ok.get("stop_request"), Some(&JsonValue::Null));

    // 3. GATE-RB-05 in Live-advisory refuses 305 WorldMismatch while gate.show GATE-RB-05 succeeds.
    let (ex_live5, env_live5) = call(
        &mut live_node,
        &live_reader,
        "gate.run",
        BTreeMap::from([("gate_id".into(), JsonValue::string("GATE-RB-05"))]),
        None,
    );
    assert_eq!(ex_live5, ExitCode::Authorization);
    assert_eq!(
        env_live5.get("refusal").and_then(|r| r.get("code")).and_then(JsonValue::as_str),
        Some("FPLINE-REF-305")
    );
    let (ex_show5, _) = call(
        &mut live_node,
        &live_reader,
        "gate.show",
        BTreeMap::from([("gate_id".into(), JsonValue::string("GATE-RB-05"))]),
        None,
    );
    assert_eq!(ex_show5, ExitCode::Ok);

    // 4. GATE-RB-05 on shadow node: before common-set witnesses -> NOT-RUN (attends=true, publishable=false).
    let (ex_rb5_inc, env_rb5_inc) = call(
        &mut node,
        &ci,
        "gate.run",
        BTreeMap::from([
            ("gate_id".into(), JsonValue::string("GATE-RB-05")),
            ("release".into(), JsonValue::string("rel-m0-test")),
            ("anchor".into(), JsonValue::string(cut_anc)),
            ("commit".into(), JsonValue::string("deadbeef")),
        ]),
        None,
    );
    assert_eq!(ex_rb5_inc, ExitCode::Ok, "{env_rb5_inc:?}");
    let d5i = env_rb5_inc.get("data").expect("rb5 data");
    assert_eq!(d5i.get("outcome").and_then(JsonValue::as_str), Some("NOT-RUN"));
    assert_eq!(d5i.get("attends"), Some(&JsonValue::Bool(true)));
    assert_eq!(d5i.get("publishable"), Some(&JsonValue::Bool(false)));

    // Pass 7A: Malformed or all-zero catalogue_plan_digest in gate.register refuses 201 Usage!
    let (ex_bad_plan, env_bad_plan) = call(
        &mut node,
        &ci,
        "gate.register",
        BTreeMap::from([
            ("gate_id".into(), JsonValue::string("GATE-DATA-01")),
            ("stage".into(), JsonValue::string("M0/catalogue")),
            ("outcome".into(), JsonValue::string("PASS")),
            ("catalogue_plan_digest".into(), JsonValue::string("not-a-64-hex-digest")),
        ]),
        Some("fpline1:sho.deplocal.1:gate:GATE-DATA-01:M0:NT:g99"),
    );
    assert_eq!(ex_bad_plan, ExitCode::Usage, "{env_bad_plan:?}");
    assert_eq!(
        env_bad_plan.get("refusal").and_then(|r| r.get("title")).and_then(JsonValue::as_str),
        Some("InvalidCataloguePlanDigest")
    );

    // Register common-set + GATE-QST-01 PASS (with matched BDF-033 plan digest) AND a failed KA-FA-01!
    let plan_hex = fpline_core::hash::hash(b"data01-plan-live").to_hex();
    let extra_stages = [
        ("GATE-DATA-01", "M0/catalogue", "PASS", Some(plan_hex.as_str()), "g1"),
        ("GATE-DATA-01", "M0/linkcheck.weekly", "PASS", Some(plan_hex.as_str()), "g2"),
        ("GATE-SEC-01", "M0", "PASS", None, "g1"),
        ("GATE-WORD-01", "M0", "PASS", None, "g1"),
        ("GATE-QST-01", "M0", "PASS", None, "g1"),
        ("KA-FA-01", "M0", "FAIL", None, "g1"),
    ];
    for (gid, stg, out, plan, gen_s) in extra_stages {
        let key = format!("fpline1:sho.deplocal.1:gate:{gid}:M0:NT:{gen_s}");
        let mut a = BTreeMap::from([
            ("gate_id".into(), JsonValue::string(gid)),
            ("stage".into(), JsonValue::string(stg)),
            ("outcome".into(), JsonValue::string(out)),
            ("subject".into(), JsonValue::string("M0")),
            ("commit".into(), JsonValue::string("deadbeef")),
            ("anchor".into(), JsonValue::string(cut_anc)),
        ]);
        if let Some(p) = plan {
            a.insert("catalogue_plan_digest".into(), JsonValue::string(p));
        }
        let (ex_e, env_e) = call(&mut node, &ci, "gate.register", a, Some(&key));
        assert_eq!(ex_e, ExitCode::Ok, "{gid}/{stg}: {env_e:?}");
    }
    // The same otherwise complete cut must stay unpublished while the
    // tracker check is absent, count-only, or a zero-count positive.
    let release_args = BTreeMap::from([
        ("gate_id".into(), JsonValue::string("GATE-RB-05")),
        ("release".into(), JsonValue::string("rel-m0-test")),
        ("anchor".into(), JsonValue::string(cut_anc)),
        ("commit".into(), JsonValue::string("deadbeef")),
    ]);
    for (passed, count) in [(None, None), (None, Some(17)), (Some(true), Some(0)), (Some(true), None)] {
        let mut args = release_args.clone();
        if let Some(value) = passed { args.insert("closure_passed".into(), JsonValue::Bool(value)); }
        if let Some(value) = count { args.insert("closure_count".into(), JsonValue::unsigned(value)); }
        let (exit, envelope) = call(&mut node, &ci, "gate.run", args, None);
        assert_eq!(exit, ExitCode::Ok);
        let data = envelope.get("data").unwrap();
        assert_eq!(data.get("outcome").and_then(JsonValue::as_str), Some("NOT-RUN"));
        assert_eq!(data.get("attends"), Some(&JsonValue::Bool(true)));
        assert_eq!(data.get("publishable"), Some(&JsonValue::Bool(false)));
        assert_eq!(data.get("closure_passed"), Some(&JsonValue::Bool(false)));
        assert_eq!(data.get("cell_gate_unchanged"), Some(&JsonValue::Bool(true)));
    }
    // An accurate caller assertion and even a checked graph on a sibling
    // candidate cannot stand in for this candidate's installed snapshot.
    let count = ratebase_closure::install(&mut node, "other-candidate");
    let (exit, reply) = call(&mut node, &ci, "gate.run",
        ratebase_closure::checked_release(release_args.clone(), count), None);
    assert_eq!(exit, ExitCode::Ok);
    let data = reply.get("data").unwrap();
    assert_eq!(data.get("closure_check_mode").and_then(JsonValue::as_str), Some("missing_candidate_graph"));
    assert_eq!(data.get("outcome").and_then(JsonValue::as_str), Some("NOT-RUN"));
    assert_eq!(data.get("publishable"), Some(&JsonValue::Bool(false)));
    assert_eq!(data.get("closure_graph_digest"), Some(&JsonValue::Null));
    assert_eq!(ratebase_closure::install(&mut node, "deadbeef"), count);
    assert!(node.install_ratebase_issues("deadbeef", "").is_err());
    for wrong in [count - 1, count + 1] {
        let (exit, reply) = call(&mut node, &ci, "gate.run",
            ratebase_closure::checked_release(release_args.clone(), wrong), None);
        assert_eq!(exit, ExitCode::Ok);
        let data = reply.get("data").unwrap();
        assert_eq!(data.get("closure_check_mode").and_then(JsonValue::as_str), Some("closure_count_mismatch"));
        assert_eq!(data.get("outcome").and_then(JsonValue::as_str), Some("FAIL"));
        assert_eq!(data.get("attends"), Some(&JsonValue::Bool(true)));
        assert_eq!(data.get("publishable"), Some(&JsonValue::Bool(false)));
    }
    let (ex_rb5_ok, env_rb5_ok) = call(
        &mut node,
        &ci,
        "gate.run",
        ratebase_closure::checked_release(release_args, count),
        None,
    );
    assert_eq!(ex_rb5_ok, ExitCode::Ok, "{env_rb5_ok:?}");
    let d5o = env_rb5_ok.get("data").expect("rb5 ok data");
    assert_eq!(d5o.get("closure_check_mode").and_then(JsonValue::as_str), Some("verified_candidate_graph"));
    assert_eq!(d5o.get("closure_graph_digest").and_then(JsonValue::as_str).unwrap().len(), 64);
    assert_eq!(d5o.get("outcome").and_then(JsonValue::as_str), Some("PASS"));
    assert_eq!(d5o.get("attends"), Some(&JsonValue::Bool(true)));
    assert_eq!(d5o.get("publishable"), Some(&JsonValue::Bool(true)));
    assert_eq!(d5o.get("data_01_plan_digest_matched"), Some(&JsonValue::Bool(true)));

    // Register GATE-RB-05 into CELL-GATE and verify gate.run GATE-RB-01 does NOT falsely fail ProofCycle!
    let (ex_reg5, _) = call(
        &mut node,
        &ci,
        "gate.register",
        BTreeMap::from([
            ("gate_id".into(), JsonValue::string("GATE-RB-05")),
            ("stage".into(), JsonValue::string("M0")),
            ("outcome".into(), JsonValue::string("PASS")),
            ("subject".into(), JsonValue::string("M0")),
            ("commit".into(), JsonValue::string("deadbeef")),
            ("anchor".into(), JsonValue::string(cut_anc)),
        ]),
        Some("fpline1:sho.deplocal.1:gate:GATE-RB-05:M0:NT:g1"),
    );
    assert_eq!(ex_reg5, ExitCode::Ok);
    let (ex_recheck1, env_recheck1) = call(
        &mut node,
        &ci,
        "gate.run",
        BTreeMap::from([
            ("gate_id".into(), JsonValue::string("GATE-RB-01")),
            ("anchor".into(), JsonValue::string(cut_anc)),
            ("commit".into(), JsonValue::string("deadbeef")),
        ]),
        None,
    );
    assert_eq!(ex_recheck1, ExitCode::Ok, "CELL-GATE holding GATE-RB-05 must not trigger false ProofCycle: {env_recheck1:?}");
    assert_eq!(
        env_recheck1.get("data").and_then(|d| d.get("disposition")).and_then(JsonValue::as_str),
        Some("PASS")
    );
}
