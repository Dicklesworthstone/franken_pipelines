//! End-to-end service tests for BD-955 (warm checkpoints), BD-097/BD-310 (CELL-GATE & OB-M0-STOP),
//! BD-048/BD-096 (question runner & NS-10 orient), and BD-953 (governed loopback harvester).

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use std::time::{SystemTime, UNIX_EPOCH};

use fpline_core::{DeploymentId, Opid, WorldId};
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

fn open_node(dir: &PathBuf) -> ServiceNode {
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
    let (ex7, env7) = call(
        &mut node,
        &cred,
        "question.run",
        BTreeMap::from([("question_id".into(), JsonValue::string("Q-RATES-07"))]),
        None,
    );
    assert_eq!(ex7, ExitCode::Ok);
    let d7 = env7.get("data").expect("data");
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
    assert!(matches!(rep_live.items[1], HarvestItemOutcome::Refused { code: 342, .. }));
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
        Some("DPlus3ForbiddenForOac")
    );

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

#[test]
fn gate_rerun_invalidation_multi_fail_stop_and_explain_id_resolution() {
    let dir = temp_dir("gate_exp");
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

    // 1. Register PASS on GATE-RB-01/M0, verify gate.check passes.
    let (ex_p1, env_p1) = call(
        &mut node,
        &ci_cred,
        "gate.register",
        BTreeMap::from([
            ("gate_id".into(), JsonValue::string("GATE-RB-01")),
            ("stage".into(), JsonValue::string("M0")),
            ("outcome".into(), JsonValue::string("PASS")),
        ]),
        Some("fpline1:sho.deplocal.1:gate:m0:GATE-RB-01:p1:g0"),
    );
    assert_eq!(ex_p1, ExitCode::Ok, "{env_p1:?}");
    let gtr_pass_id = jpath(&env_p1, &["data", "record_id"]).as_str().expect("gtr id").to_owned();
    let (ex_c1, env_c1) = call(
        &mut node,
        &lead_owner,
        "gate.check",
        BTreeMap::from([
            ("milestone".into(), JsonValue::string("M0")),
            ("gate_id".into(), JsonValue::string("GATE-RB-01")),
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
            ("decision".into(), JsonValue::string("Force rerun of GATE-RB-01 after scope decision")),
            ("evidence".into(), JsonValue::Array(vec![JsonValue::string(&ev_hex)])),
            ("gates_rerun".into(), JsonValue::Array(vec![JsonValue::string("GATE-RB-01")])),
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
            ("gate_id".into(), JsonValue::string("GATE-RB-01")),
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
            ("gate_id".into(), JsonValue::string("GATE-RB-01")),
            ("stage".into(), JsonValue::string("M0")),
            ("outcome".into(), JsonValue::string("FAIL")),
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

    let (ex_p2, _) = call(
        &mut node,
        &ci_cred,
        "gate.register",
        BTreeMap::from([
            ("gate_id".into(), JsonValue::string("GATE-RB-01")),
            ("stage".into(), JsonValue::string("M0")),
            ("outcome".into(), JsonValue::string("PASS")),
        ]),
        Some("fpline1:sho.deplocal.1:gate:m0:GATE-RB-01:p2:g0"),
    );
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
            ("gate_id".into(), JsonValue::string("GATE-RB-04")),
            ("stage".into(), JsonValue::string("M0")),
            ("outcome".into(), JsonValue::string("FAIL")),
            ("reason".into(), JsonValue::string("rb04 defect")),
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
    assert_eq!(next_args.get("year"), Some(&JsonValue::string("2024")));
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

    // 3. CRLF endpoint rejected with 342 (zero bytes sent), AND real `100 Continue` + chunked body succeeds!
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
    assert!(matches!(rep.items[0], HarvestItemOutcome::Refused { code: 342, .. }));
    match &rep.items[1] {
        HarvestItemOutcome::Stored { bytes, .. } => assert_eq!(*bytes, 11, "hello world == 11 bytes"),
        other => panic!("expected Stored for chunked 100-continue response, got {other:?}"),
    }
}
