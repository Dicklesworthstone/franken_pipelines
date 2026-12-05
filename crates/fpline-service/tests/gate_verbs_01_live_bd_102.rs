//! `BD-102` (`GATE-VERBS-01`) live daemon handler execution proof against real `ServiceNode`.
//!
//! Executes real M0 CLI verb examples across read, compute, prepare, record, and admin classes,
//! proving:
//! - every handler produces a valid `FMT-ENV-1` NDJSON envelope with designed exit codes (0 or 2..=9, never 1);
//! - every emitted refusal code is a live (non-tombstoned) canonical refusal from `registries/refusals.toml`;
//! - `cert.show` enforces allowed vs denied caller views (`BD-102` / `BD-308`);
//! - `repair.run` (`admin`) refuses MCP, Agent, and non-interactive callers with `FPLINE-REF-309 MintSurface` (exit 7).
#![cfg(feature = "m0")]

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use fpline_core::{DeploymentId, Opid, WorldId};
use fpline_envelope::{Envelope, ExitCode, JsonValue, validate_ndjson};
use fpline_registry::canonical::CanonicalRefusals;
use fpline_service::{
    CallerSurface, CertificateRecord, ProcessRole, ServiceNode, ServiceRequest, ServiceRoleCap,
    SessionCredential,
};

fn temp_dir(tag: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let p = std::env::temp_dir().join(format!("fpline_bd102_live_{tag}_{}_{nanos}", std::process::id()));
    fs::create_dir_all(&p).expect("create temp dir");
    p
}

fn shadow_world() -> WorldId {
    WorldId::ShadowOperator {
        deployment: DeploymentId::new("deplocal").expect("deployment"),
        opid: Opid::new(1).expect("opid"),
    }
}

fn invoke(
    node: &mut ServiceNode,
    cred: &SessionCredential,
    verb: &str,
    args: BTreeMap<String, JsonValue>,
    idem_key: Option<&str>,
) -> (ExitCode, Envelope) {
    let reply = node.dispatch(ServiceRequest {
        credential: cred.clone(),
        peer_uid: 1000,
        audience: "fplined".into(),
        verb: verb.into(),
        args,
        idempotency_key: idem_key.map(ToOwned::to_owned),
    });
    let line = reply.envelope.encode_line().expect("encode FMT-ENV-1 line");
    let validated = validate_ndjson(&line).expect("envelope must satisfy FMT-ENV-1");
    assert_ne!(reply.exit as u8, 1, "designed exit must never be 1 for `{verb}`");
    if let Some(refusal) = validated.refusal() {
        let code: u16 = refusal.code();
        let canon = CanonicalRefusals::embedded();
        assert!(
            canon.tombstone(code).is_none(),
            "verb `{verb}` emitted tombstoned refusal {code}"
        );
        assert!(
            canon.by_code(code).is_some(),
            "verb `{verb}` emitted unregistered refusal {code}"
        );
    }
    (reply.exit, validated)
}

#[test]
fn gate_verbs_01_live_m0_handlers_cert_views_and_admin_309_refusal() {
    let dir = temp_dir("handlers");
    let secret = [0x5Au8; 32];
    let mut node = ServiceNode::open(ProcessRole::Daemon, &dir, shadow_world(), secret, None)
        .expect("open daemon");

    node.register_certificate(CertificateRecord {
        cert_id: "cert_bd102_001".into(),
        subject: "m0-ratebase-cut".into(),
        anchor_id: "anc_0000000000000001".into(),
        gate_id: "GATE-VERBS-01".into(),
        digest_hex: "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef".into(),
        durability_claim: "decode".into(),
    });

    let operator = node.sessions_mut().issue(
        "operator-m0",
        BTreeSet::from([
            ServiceRoleCap::PublicRead,
            ServiceRoleCap::OperatorRead,
            ServiceRoleCap::CertRead,
            ServiceRoleCap::FilingWrite,
            ServiceRoleCap::RepairAdmin,
        ]),
        CallerSurface::InteractiveHuman,
        "fplined",
        1000,
    );
    let public_only = node.sessions_mut().issue(
        "public-reader",
        BTreeSet::from([ServiceRoleCap::PublicRead]),
        CallerSurface::Mcp,
        "fplined",
        1000,
    );
    let mcp_admin = node.sessions_mut().issue(
        "mcp-admin-attempt",
        BTreeSet::from([
            ServiceRoleCap::PublicRead,
            ServiceRoleCap::OperatorRead,
            ServiceRoleCap::RepairAdmin,
        ]),
        CallerSurface::Mcp,
        "fplined",
        1000,
    );
    let agent_admin = node.sessions_mut().issue(
        "agent-admin-attempt",
        BTreeSet::from([
            ServiceRoleCap::PublicRead,
            ServiceRoleCap::OperatorRead,
            ServiceRoleCap::RepairAdmin,
        ]),
        CallerSurface::Agent,
        "fplined",
        1000,
    );
    let noninteractive_admin = node.sessions_mut().issue(
        "noninteractive-admin-attempt",
        BTreeSet::from([
            ServiceRoleCap::PublicRead,
            ServiceRoleCap::OperatorRead,
            ServiceRoleCap::RepairAdmin,
        ]),
        CallerSurface::NoninteractiveHuman,
        "fplined",
        1000,
    );

    // 1. Live read / compute / prepare M0 examples execute against real handlers returning exit 0.
    let ok_cases: Vec<(&str, BTreeMap<String, JsonValue>)> = vec![
        ("doctor.run", BTreeMap::new()),
        ("world.show", BTreeMap::new()),
        (
            "world.explain",
            BTreeMap::from([("id".into(), JsonValue::string("FPLINE-REF-507"))]),
        ),
        (
            "world.explain",
            BTreeMap::from([("id".into(), JsonValue::string("GATE-RB-01"))]),
        ),
        ("gate.list", BTreeMap::new()),
        (
            "gate.show",
            BTreeMap::from([("gate_id".into(), JsonValue::string("GATE-RB-01"))]),
        ),
        (
            "question.list",
            BTreeMap::from([("milestone".into(), JsonValue::string("M0"))]),
        ),
        (
            "question.show",
            BTreeMap::from([("question_id".into(), JsonValue::string("Q-RATES-02"))]),
        ),
        (
            "open.list",
            BTreeMap::from([("blocking".into(), JsonValue::string("M0"))]),
        ),
        (
            "open.show",
            BTreeMap::from([("open_id".into(), JsonValue::string("OPEN-001"))]),
        ),
        ("obligation.list", BTreeMap::new()),
        ("anchor.show", BTreeMap::new()),
        (
            "log.show",
            BTreeMap::from([("context".into(), JsonValue::string("CELL-FIL"))]),
        ),
        (
            "log.verify",
            BTreeMap::from([("context".into(), JsonValue::string("CELL-FIL"))]),
        ),
        ("survey.source.list", BTreeMap::new()),
        (
            "survey.source.show",
            BTreeMap::from([("source_key".into(), JsonValue::string("ferc.ecollection"))]),
        ),
        (
            "survey.terms.show",
            BTreeMap::from([("source_key".into(), JsonValue::string("ebb.alliance"))]),
        ),
        ("reg.list", BTreeMap::new()),
        (
            "reg.show",
            BTreeMap::from([
                ("cite".into(), JsonValue::string("18 CFR 342.3")),
                ("as_of".into(), JsonValue::string("2025-07-01")),
            ]),
        ),
        (
            "reg.diff",
            BTreeMap::from([
                ("cite".into(), JsonValue::string("18 CFR 342.3")),
                ("from".into(), JsonValue::string("2025-07-01")),
                ("to".into(), JsonValue::string("2026-11-25")),
            ]),
        ),
        (
            "tariff.ceiling",
            BTreeMap::from([
                ("prior_units".into(), JsonValue::string("13906")),
                ("multiplier_millionths".into(), JsonValue::string("1014290")),
            ]),
        ),
        (
            "repair.prepare",
            BTreeMap::from([("context".into(), JsonValue::string("CELL-FIL"))]),
        ),
        ("snapshot.export_public", BTreeMap::new()),
    ];

    for (verb, args) in ok_cases {
        let (exit, env) = invoke(&mut node, &operator, verb, args, None);
        assert_eq!(
            exit,
            ExitCode::Ok,
            "live M0 handler `{verb}` failed: refusal={:?} data={:?}",
            env.refusal(),
            env.data()
        );
    }

    // 2. `survey.source.check` dry-run: admits or refuses with a registered §47.12 refusal, zero network I/O.
    let (chk_exit, chk_env) = invoke(
        &mut node,
        &operator,
        "survey.source.check",
        BTreeMap::from([
            ("source_key".into(), JsonValue::string("ferc.ecollection")),
            (
                "params".into(),
                JsonValue::Object(BTreeMap::from([
                    ("month".into(), JsonValue::string("11")),
                    ("year".into(), JsonValue::string("2026")),
                ])),
            ),
        ]),
        None,
    );
    assert!(
        matches!(chk_exit, ExitCode::Ok | ExitCode::DomainLaw | ExitCode::Authorization),
        "unexpected survey.source.check exit={chk_exit:?} env={chk_env:?}"
    );

    // 3. `cert.show` allowed vs denied views (`BD-102` / `BD-308`):
    //    - Public-only caller without CertRead is DENIED with ExitCode::Authorization (exit 7).
    let (denied_exit, denied_env) = invoke(
        &mut node,
        &public_only,
        "cert.show",
        BTreeMap::from([("cert_id".into(), JsonValue::string("cert_bd102_001"))]),
        None,
    );
    assert_eq!(denied_exit, ExitCode::Authorization);
    assert!(denied_env.refusal().is_some());

    //    - Authorized CertRead caller sees the registered certificate cleanly (exit 0).
    let (allowed_exit, allowed_env) = invoke(
        &mut node,
        &operator,
        "cert.show",
        BTreeMap::from([("cert_id".into(), JsonValue::string("cert_bd102_001"))]),
        None,
    );
    assert_eq!(allowed_exit, ExitCode::Ok);
    assert_eq!(
        allowed_env.data().get("cert_id"),
        Some(&JsonValue::string("cert_bd102_001"))
    );
    assert_eq!(
        allowed_env.data().get("durability_claim"),
        Some(&JsonValue::string("decode"))
    );

    // 4. `repair.run` (`admin`) invoked by MCP, Agent, or NoninteractiveHuman callers MUST refuse
    //    with `FPLINE-REF-309 MintSurface` (exit 7), even when carrying RepairAdmin!
    for bad_caller in [&mcp_admin, &agent_admin, &noninteractive_admin] {
        let (admin_exit, admin_env) = invoke(
            &mut node,
            bad_caller,
            "repair.run",
            BTreeMap::from([(
                "digest".into(),
                JsonValue::string(
                    "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
                ),
            )]),
            None,
        );
        assert_eq!(admin_exit, ExitCode::Authorization);
        assert_eq!(
            admin_env.refusal().unwrap().code(),
            309,
            "non-interactive/agent/MCP admin call must refuse FPLINE-REF-309 MintSurface"
        );
    }
}
