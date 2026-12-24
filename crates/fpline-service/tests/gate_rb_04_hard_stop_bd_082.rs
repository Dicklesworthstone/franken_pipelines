#![forbid(unsafe_code)]
//! `BD-082` (`GATE-RB-04`) PR6 `first_adverse_no_wait` integration test with `BD-310`
//! hard-stop dispatch on `ServiceNode` (`CELL-GATE` + `CELL-DEC` + `OB-M0-STOP`).

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use fpline_core::{DeploymentId, Opid, WorldId};
use fpline_envelope::{ExitCode, JsonValue, json};
use fpline_service::{
    CallerSurface, ProcessRole, ServiceNode, ServiceRequest, ServiceRoleCap, SessionCredential,
};

fn scratch_dir(tag: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let p = std::env::temp_dir().join(format!("b082_{tag}_{}_{:x}", std::process::id(), nanos & 0xFFFF));
    fs::create_dir_all(&p).expect("create temp dir");
    p
}

fn call(
    node: &mut ServiceNode,
    cred: &SessionCredential,
    verb: &str,
    args: BTreeMap<String, JsonValue>,
    idem: Option<&str>,
) -> (ExitCode, JsonValue) {
    let reply = node.dispatch(ServiceRequest {
        credential: cred.clone(),
        peer_uid: 1000,
        audience: "fplined".to_owned(),
        verb: verb.to_owned(),
        args,
        idempotency_key: idem.map(ToOwned::to_owned),
    });
    let line = reply.envelope.encode_line().expect("encode");
    (reply.exit, json::parse(line.trim_ascii_end()).expect("parse"))
}

#[test]
fn first_adverse_no_wait_dispatches_single_stop_and_ignores_not_run_or_ineligible() {
    let dir = scratch_dir("stop");
    let world = WorldId::ShadowOperator {
        deployment: DeploymentId::new("deplocal").expect("dep"),
        opid: Opid::new(1).expect("opid"),
    };
    let mut node = ServiceNode::open(ProcessRole::Daemon, &dir, world, [42u8; 32], None)
        .expect("open node");

    let ci_roles: BTreeSet<ServiceRoleCap> = [
        ServiceRoleCap::PublicRead,
        ServiceRoleCap::OperatorRead,
        ServiceRoleCap::CiGateRunner,
    ]
    .into_iter()
    .collect();
    let owner_roles: BTreeSet<ServiceRoleCap> = [
        ServiceRoleCap::PublicRead,
        ServiceRoleCap::OperatorRead,
        ServiceRoleCap::Owner,
        ServiceRoleCap::LeadDecision,
    ]
    .into_iter()
    .collect();

    let ci_cred = node
        .sessions_mut()
        .issue("ci-runner", ci_roles, CallerSurface::Service, "fplined", 1000);
    let owner_cred = node
        .sessions_mut()
        .issue("lead-owner", owner_roles, CallerSurface::InteractiveHuman, "fplined", 1000);

    // 1. NOT-RUN GATE-RB-04 witness MUST NOT open OB-M0-STOP.
    let (e_nr, r_nr) = call(
        &mut node,
        &ci_cred,
        "gate.register",
        BTreeMap::from([
            ("gate_id".into(), JsonValue::string("GATE-RB-04")),
            ("stage".into(), JsonValue::string("M0")),
            ("outcome".into(), JsonValue::string("NOT-RUN")),
            ("reason".into(), JsonValue::string("mutation library unavailable")),
            ("claim_kind".into(), JsonValue::string("K")),
            ("measured_denominators".into(), JsonValue::unsigned(0)),
            ("log_valid".into(), JsonValue::Bool(true)),
            ("log_digest".into(), JsonValue::string("11".repeat(32))),
        ]),
        Some("fpline1:sho.deplocal.1:gate:m0:GATE-RB-04:nr1:g0"),
    );
    assert_eq!(e_nr, ExitCode::Ok, "NOT-RUN register failed: {r_nr:?}");
    assert_eq!(
        r_nr.get("data").and_then(|d| d.get("ob_m0_stop_open")),
        Some(&JsonValue::Bool(false)),
        "NOT-RUN must leave OB-M0-STOP closed: {r_nr:?}"
    );

    // 2. Ineligible FAIL (measured_denominators = 0 or log_valid = false) MUST NOT open OB-M0-STOP.
    let (_e_in, r_in) = call(
        &mut node,
        &ci_cred,
        "gate.register",
        BTreeMap::from([
            ("gate_id".into(), JsonValue::string("GATE-RB-04")),
            ("stage".into(), JsonValue::string("M0")),
            ("outcome".into(), JsonValue::string("FAIL")),
            ("claim_kind".into(), JsonValue::string("K")),
            ("measured_denominators".into(), JsonValue::unsigned(0)),
            ("log_valid".into(), JsonValue::Bool(false)),
            ("log_digest".into(), JsonValue::string("22".repeat(32))),
        ]),
        Some("fpline1:sho.deplocal.1:gate:m0:GATE-RB-04:inelig1:g0"),
    );
    assert_eq!(
        r_in.get("data").and_then(|d| d.get("ob_m0_stop_open")),
        Some(&JsonValue::Bool(false)),
        "ineligible FAIL must leave OB-M0-STOP closed: {r_in:?}"
    );

    // 3. First ELIGIBLE adverse GATE-RB-04 FAIL immediately opens OB-M0-STOP!
    let adv_args = BTreeMap::from([
        ("gate_id".into(), JsonValue::string("GATE-RB-04")),
        ("stage".into(), JsonValue::string("M0")),
        ("outcome".into(), JsonValue::string("FAIL")),
        ("claim_kind".into(), JsonValue::string("K")),
        ("measured_denominators".into(), JsonValue::unsigned(808)),
        ("log_valid".into(), JsonValue::Bool(true)),
        ("reason".into(), JsonValue::string("199/200 stochastic CID swap control miss")),
    ]);
    let adv_key = "fpline1:sho.deplocal.1:gate:m0:GATE-RB-04:adv1:g0";
    let (e_adv1, r_adv1) = call(&mut node, &ci_cred, "gate.register", adv_args.clone(), Some(adv_key));
    assert_eq!(e_adv1, ExitCode::Ok, "adverse register failed: {r_adv1:?}");
    assert_eq!(
        r_adv1.get("data").and_then(|d| d.get("ob_m0_stop_open")),
        Some(&JsonValue::Bool(true)),
        "eligible adverse GATE-RB-04 FAIL must open OB-M0-STOP immediately: {r_adv1:?}"
    );
    assert_eq!(
        r_adv1.get("data").and_then(|d| d.get("delivery_stopped")),
        Some(&JsonValue::Bool(true)),
        "eligible adverse GATE-RB-04 FAIL must set delivery_stopped=true: {r_adv1:?}"
    );
    let adv_gtr = r_adv1
        .get("data")
        .and_then(|d| d.get("record_id"))
        .and_then(JsonValue::as_str)
        .expect("adverse gtr record_id")
        .to_owned();

    // 4. Replaying the exact same adverse record & key yields the same single record (idempotent).
    let (e_adv2, r_adv2) = call(&mut node, &ci_cred, "gate.register", adv_args, Some(adv_key));
    assert_eq!(e_adv2, ExitCode::Ok);
    assert_eq!(
        r_adv2.get("data").and_then(|d| d.get("record_id")).and_then(JsonValue::as_str),
        Some(adv_gtr.as_str())
    );

    // 5. Record lead stop decision discharging OB-M0-STOP notification; delivery stays stopped
    //    until a NEW eligible PASS rerun is registered AND resumed!
    let (e_stop, r_stop) = call(
        &mut node,
        &owner_cred,
        "gate.decision.register",
        BTreeMap::from([
            ("decision".into(), JsonValue::string("stop")),
            ("cite".into(), JsonValue::string(&adv_gtr)),
            ("reason".into(), JsonValue::string("Immediate B5 T-0 stop on GATE-RB-04 CID swap miss")),
        ]),
        Some("fpline1:sho.deplocal.1:dec:m0:GATE-RB-04:stop1:g0"),
    );
    assert_eq!(e_stop, ExitCode::Ok, "stop decision failed: {r_stop:?}");
    assert_eq!(
        r_stop.get("data").and_then(|d| d.get("delivery_stopped")),
        Some(&JsonValue::Bool(true)),
        "stop decision without new eligible PASS rerun must NOT clear delivery_stopped: {r_stop:?}"
    );

    // 5b. Attempting resume(lift_stop=true) BEFORE a new eligible PASS must refuse with 206!
    let (e_prem, r_prem) = call(
        &mut node,
        &owner_cred,
        "gate.decision.register",
        BTreeMap::from([
            ("decision".into(), JsonValue::string("resume")),
            ("cite".into(), JsonValue::string(&adv_gtr)),
            ("lift_stop".into(), JsonValue::Bool(true)),
            ("reason".into(), JsonValue::string("Premature resume without rerun")),
        ]),
        Some("fpline1:sho.deplocal.1:dec:m0:GATE-RB-04:prem1:g0"),
    );
    assert_eq!(e_prem, ExitCode::DomainLaw, "premature resume must refuse: {r_prem:?}");
    assert_eq!(
        r_prem.get("refusal").and_then(|r| r.get("title")).and_then(JsonValue::as_str),
        Some("Stale"),
        "expected 206 Stale: {r_prem:?}"
    );
    let why = r_prem.get("refusal").and_then(|r| r.get("why")).and_then(JsonValue::as_str);
    assert!(why.is_some_and(|w| w.starts_with("StopCannotLiftWithoutNewerPass: ")), "{r_prem:?}");

    // 6. New eligible GATE-RB-04 PASS rerun (808/808) + lead resume(lift_stop=true) clears delivery_stopped!
    let (e_pass, r_pass) = call(
        &mut node,
        &ci_cred,
        "gate.register",
        BTreeMap::from([
            ("gate_id".into(), JsonValue::string("GATE-RB-04")),
            ("stage".into(), JsonValue::string("M0")),
            ("outcome".into(), JsonValue::string("PASS")),
            ("claim_kind".into(), JsonValue::string("K")),
            ("measured_denominators".into(), JsonValue::unsigned(808)),
            ("log_valid".into(), JsonValue::Bool(true)),
        ]),
        Some("fpline1:sho.deplocal.1:gate:m0:GATE-RB-04:pass1:g0"),
    );
    assert_eq!(e_pass, ExitCode::Ok, "PASS register failed: {r_pass:?}");
    let (e_res, r_res) = call(
        &mut node,
        &owner_cred,
        "gate.decision.register",
        BTreeMap::from([
            ("decision".into(), JsonValue::string("resume")),
            ("cite".into(), JsonValue::string(&adv_gtr)),
            ("lift_stop".into(), JsonValue::Bool(true)),
            ("reason".into(), JsonValue::string("Identity direct control restored; 808/808 rerun passed")),
        ]),
        Some("fpline1:sho.deplocal.1:dec:m0:GATE-RB-04:resume1:g0"),
    );
    assert_eq!(e_res, ExitCode::Ok, "resume failed: {r_res:?}");
    assert_eq!(
        r_res.get("data").and_then(|d| d.get("delivery_stopped")),
        Some(&JsonValue::Bool(false)),
        "eligible PASS rerun + resume must clear delivery_stopped: {r_res:?}"
    );
}
