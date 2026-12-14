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
fn bd_308_restore_from_an_independent_daemon_without_source_anchor_memory() {
    let source_dir = temp_dir("independent-source");
    let mut source = ServiceNode::open(ProcessRole::Daemon, &source_dir, shadow_world(), [31; 32], None).unwrap();
    let writer = source.sessions_mut().issue("source-writer", BTreeSet::from([
        ServiceRoleCap::PublicRead, ServiceRoleCap::OperatorRead, ServiceRoleCap::FilingWrite,
    ]), CallerSurface::InteractiveHuman, "fplined", 1000);
    let (exit, result) = invoke(&mut source, &writer, "filing.ingest", BTreeMap::from([
        ("fact_id".into(), JsonValue::string("ff_portable_01")),
        ("company_id".into(), JsonValue::string("C001060")),
        ("form_kind".into(), JsonValue::string("Form6")),
        ("report_year".into(), JsonValue::unsigned(2025)),
        ("schedule".into(), JsonValue::string("p700")),
        ("line_code".into(), JsonValue::string("11")),
        ("amount_unit".into(), JsonValue::string("bbl")),
        ("amount_mantissa".into(), JsonValue::string("207500000")),
        ("amount_scale".into(), JsonValue::unsigned(0)),
    ]), Some("fpline1:sho.deplocal.1:fil:C001060:ff_portable_01:FY2025:g0"));
    assert_eq!(exit, ExitCode::Ok, "{result:?}");
    let anchor = result.anchor().unwrap().to_owned();
    let expected_projection = source.projection().canonical_digest().unwrap();
    let backup = temp_dir("independent-backup");
    let (exit, prepared) = invoke(&mut source, &writer, "replay.bundle.prepare", BTreeMap::from([
        ("anchor".into(), JsonValue::string(&anchor)),
        ("class".into(), JsonValue::string("decode")),
        ("destination".into(), JsonValue::string(backup.to_string_lossy())),
        ("destination_domain".into(), JsonValue::string("backup-host")),
    ]), Some("fpline1:sho.deplocal.1:erb:m0:portable:FY2025:g0"));
    assert_eq!(exit, ExitCode::Ok, "{prepared:?}");
    let digest = prepared.data()["bundle_digest"].as_str().unwrap().to_owned();
    drop(source);
    fs::rename(&source_dir, source_dir.with_extension("unavailable")).unwrap();

    // This administration process has never opened the original data directory.
    let admin_dir = temp_dir("independent-admin");
    let mut admin = ServiceNode::open(ProcessRole::Daemon, &admin_dir, shadow_world(), [97; 32], None).unwrap();
    let operator = admin.sessions_mut().issue("recovery-operator", BTreeSet::from([
        ServiceRoleCap::PublicRead, ServiceRoleCap::OperatorRead, ServiceRoleCap::RepairAdmin,
    ]), CallerSurface::InteractiveHuman, "fplined", 1000);
    let target = temp_dir("independent-target");
    let (exit, restored) = invoke(&mut admin, &operator, "replay.restore.run", BTreeMap::from([
        ("digest".into(), JsonValue::string(&digest)),
        ("source_dir".into(), JsonValue::string(backup.to_string_lossy())),
        ("target".into(), JsonValue::string(target.to_string_lossy())),
        ("destination_domain".into(), JsonValue::string("fresh-host")),
    ]), Some("fpline1:sho.deplocal.1:erb:m0:restore-portable:FY2025:g0"));
    assert_eq!(exit, ExitCode::Ok, "fresh-host restore failed: {restored:?}");
    assert_eq!(restored.data()["report"].get("projections_rebuilt_from_genesis"), Some(&JsonValue::Bool(true)));
    assert_eq!(fs::read(target.join("ops").join(format!("{anchor}.json"))).unwrap(),
        fs::read(backup.join("ops").join(format!("{anchor}.json"))).unwrap());
    let mut reopened = ServiceNode::open(ProcessRole::Daemon, &target, shadow_world(), [101; 32], None).unwrap();
    let reader = reopened.sessions_mut().issue("restored-reader", BTreeSet::from([
        ServiceRoleCap::PublicRead, ServiceRoleCap::OperatorRead,
    ]), CallerSurface::InteractiveHuman, "fplined", 1000);
    let (exit, replay) = invoke(&mut reopened, &reader, "replay.verify", BTreeMap::from([
        ("anchor".into(), JsonValue::string(&anchor)),
        ("expected_projection_digest".into(), JsonValue::string(fpline_core::Digest::from_bytes(expected_projection).to_hex())),
    ]), None);
    assert_eq!(exit, ExitCode::Ok, "the original cut must reproduce its original projection digest: {replay:?}");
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
            "ratebase.screen",
            BTreeMap::from([
                ("recipe".into(), JsonValue::string("rm26_6")),
                ("prev_ceiling_hundredths_cent".into(), JsonValue::string("13906")),
                ("ppi_prev_scaled".into(), JsonValue::string("1019790")),
                ("ppi_prev2_scaled".into(), JsonValue::string("1000000")),
            ]),
        ),
        (
            "repair.prepare",
            BTreeMap::from([("context".into(), JsonValue::string("CELL-FIL"))]),
        ),
        ("snapshot.export_public", BTreeMap::new()),
    ];

    for (verb, args) in ok_cases {
        let key = (verb == "repair.prepare").then_some("fpline1:sho.deplocal.1:rep:CELL-FIL:bd102:p1:g0");
        let (exit, env) = invoke(&mut node, &operator, verb, args, key);
        assert_eq!(
            exit,
            ExitCode::Ok,
            "live M0 handler `{verb}` failed: refusal={:?} data={:?}",
            env.refusal(),
            env.data()
        );
    }

    // 1b. `tariff.ceiling` rejects unverified scalar operand injection (`201 Usage`).
    let (raw_ceil_exit, raw_ceil_env) = invoke(
        &mut node,
        &operator,
        "tariff.ceiling",
        BTreeMap::from([
            ("prior_units".into(), JsonValue::string("13906")),
            ("multiplier_millionths".into(), JsonValue::string("1014290")),
        ]),
        None,
    );
    assert_eq!(raw_ceil_exit, ExitCode::Usage, "raw scalar tariff.ceiling must refuse 201: {raw_ceil_env:?}");
    assert_eq!(raw_ceil_env.refusal().unwrap().code(), 201);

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

#[test]
fn bd_308_live_replay_bundle_and_restore_lifecycle() {
    let dir = temp_dir("bd308-live");
    let secret = [0x6Bu8; 32];
    let mut node = ServiceNode::open(ProcessRole::Daemon, &dir, shadow_world(), secret, None)
        .expect("open daemon");

    let operator = node.sessions_mut().issue(
        "operator-bd308",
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
    let mcp_admin = node.sessions_mut().issue(
        "mcp-admin-bd308",
        BTreeSet::from([ServiceRoleCap::OperatorRead, ServiceRoleCap::RepairAdmin]),
        CallerSurface::Mcp,
        "fplined",
        1000,
    );
    let agent_admin = node.sessions_mut().issue(
        "agent-admin-bd308",
        BTreeSet::from([ServiceRoleCap::OperatorRead, ServiceRoleCap::RepairAdmin]),
        CallerSurface::Agent,
        "fplined",
        1000,
    );
    let noninteractive_admin = node.sessions_mut().issue(
        "noninteractive-admin-bd308",
        BTreeSet::from([ServiceRoleCap::OperatorRead, ServiceRoleCap::RepairAdmin]),
        CallerSurface::NoninteractiveHuman,
        "fplined",
        1000,
    );

    // 1. Ingest a real M0 filing fact so CELL-FIL has a committed durable segment & published anchor.
    let (ing_ex, ing_env) = invoke(
        &mut node,
        &operator,
        "filing.ingest",
        BTreeMap::from([
            ("fact_id".into(), JsonValue::string("ff_bd308_live_01")),
            ("company_id".into(), JsonValue::string("C001060")),
            ("form_kind".into(), JsonValue::string("Form6")),
            ("report_year".into(), JsonValue::unsigned(2025)),
            ("schedule".into(), JsonValue::string("p700")),
            ("line_code".into(), JsonValue::string("11")),
            ("amount_unit".into(), JsonValue::string("bbl")),
            ("amount_mantissa".into(), JsonValue::string("207500000")),
            ("amount_scale".into(), JsonValue::unsigned(0)),
        ]),
        Some("fpline1:sho.deplocal.1:fil:C001060:ff_bd308_live_01:FY2025:g0"),
    );
    assert_eq!(ing_ex, ExitCode::Ok, "filing.ingest failed: {ing_env:?}");
    let anchor1 = ing_env.anchor().expect("published anchor after filing.ingest").to_owned();

    let backup_dir = temp_dir("bd308-backup");
    let restore_dir = temp_dir("bd308-restore");
    let erb_key = "fpline1:sho.deplocal.1:erb:m0:cut1:FY2025:g0";

    // Unsealed/unknown anchor refused.
    let (unsealed_ex, unsealed_env) = invoke(
        &mut node,
        &operator,
        "replay.bundle.prepare",
        BTreeMap::from([
            ("anchor".into(), JsonValue::string("anc_9999999999999999")),
            ("class".into(), JsonValue::string("decode")),
        ]),
        Some("fpline1:sho.deplocal.1:erb:m0:bad:FY2025:g0"),
    );
    assert_eq!(unsealed_ex, ExitCode::DomainLaw);
    assert_eq!(unsealed_env.refusal().unwrap().code(), 201);

    // Prepare + copy + verify on separate failure domain.
    let prep_args = BTreeMap::from([
        ("anchor".into(), JsonValue::string(&anchor1)),
        ("class".into(), JsonValue::string("decode")),
        ("destination".into(), JsonValue::string(backup_dir.to_string_lossy())),
        ("destination_domain".into(), JsonValue::string("backup-host-b")),
    ]);
    let (prep_ex, prep_env) = invoke(
        &mut node,
        &operator,
        "replay.bundle.prepare",
        prep_args.clone(),
        Some(erb_key),
    );
    assert_eq!(prep_ex, ExitCode::Ok, "replay.bundle.prepare failed: {prep_env:?}");
    assert_eq!(prep_env.data().get("already_prepared"), Some(&JsonValue::Bool(false)));
    assert_eq!(prep_env.data().get("backup_verified"), Some(&JsonValue::Bool(false)),
        "a partial backup without its vault must not be recorded as complete");
    let erb_id = prep_env.data()["erb_id"].as_str().expect("erb_id").to_owned();
    let bundle_digest = prep_env.data()["bundle_digest"].as_str().expect("bundle_digest").to_owned();
    assert!(erb_id.starts_with("erb_"));
    assert_eq!(bundle_digest.len(), 64);

    // Identical key replay returns already_prepared = true.
    let (replay_ex, replay_env) = invoke(
        &mut node,
        &operator,
        "replay.bundle.prepare",
        prep_args,
        Some(erb_key),
    );
    assert_eq!(replay_ex, ExitCode::Ok);
    assert_eq!(replay_env.data().get("already_prepared"), Some(&JsonValue::Bool(true)));

    // Same key with changed body refuses 560 KeyConflict.
    let (conf_ex, conf_env) = invoke(
        &mut node,
        &operator,
        "replay.bundle.prepare",
        BTreeMap::from([
            ("anchor".into(), JsonValue::string(&anchor1)),
            ("class".into(), JsonValue::string("integrity")),
        ]),
        Some(erb_key),
    );
    assert_eq!(conf_ex, ExitCode::Conflict);
    assert_eq!(conf_env.refusal().unwrap().code(), 560);

    // Show & verify succeed with honest per-class statuses.
    let (show_ex, show_env) = invoke(
        &mut node,
        &operator,
        "replay.bundle.show",
        BTreeMap::from([("erb_id".into(), JsonValue::string(&erb_id))]),
        None,
    );
    assert_eq!(show_ex, ExitCode::Ok);
    assert_eq!(show_env.data().get("bundle_digest"), Some(&JsonValue::string(&bundle_digest)));

    let (ver_ex, ver_env) = invoke(
        &mut node,
        &operator,
        "replay.bundle.verify",
        BTreeMap::from([
            ("erb_id".into(), JsonValue::string(&erb_id)),
            ("destination".into(), JsonValue::string(backup_dir.to_string_lossy())),
            ("destination_domain".into(), JsonValue::string("backup-host-b")),
        ]),
        None,
    );
    assert_eq!(ver_ex, ExitCode::Ok);
    let rep = ver_env.data().get("report").expect("verify report");
    assert_eq!(rep.get("separate_failure_domain"), Some(&JsonValue::Bool(true)));
    let classes = rep.get("classes").expect("classes");
    // Blinding vault was not included on this node -> honest Partial naming forecast_blinding_vault(OPEN-SUB-14),
    // while reproduce & reexecute remain honest NotMet in M0!
    assert_eq!(classes.get("integrity").and_then(|c| c.get("status")).and_then(JsonValue::as_str), Some("partial"));
    assert_eq!(classes.get("reproduce").and_then(|c| c.get("status")).and_then(JsonValue::as_str), Some("not_met"));
    assert_eq!(classes.get("reexecute").and_then(|c| c.get("status")).and_then(JsonValue::as_str), Some("not_met"));

    // Verify without --destination (same primary directory) MUST honestly report separate_failure_domain = false!
    let (same_ex, same_env) = invoke(
        &mut node,
        &operator,
        "replay.bundle.verify",
        BTreeMap::from([("erb_id".into(), JsonValue::string(&erb_id))]),
        None,
    );
    assert_eq!(same_ex, ExitCode::Ok);
    assert_eq!(
        same_env.data().get("report").and_then(|r| r.get("separate_failure_domain")),
        Some(&JsonValue::Bool(false))
    );

    // Admin restore refused 309 MintSurface for MCP, Agent, and NoninteractiveHuman callers!
    for bad_caller in [&mcp_admin, &agent_admin, &noninteractive_admin] {
        let (rx, renv) = invoke(
            &mut node,
            bad_caller,
            "replay.restore.run",
            BTreeMap::from([
                ("digest".into(), JsonValue::string(&bundle_digest)),
                ("source_dir".into(), JsonValue::string(backup_dir.to_string_lossy())),
                ("target".into(), JsonValue::string(restore_dir.to_string_lossy())),
            ]),
            None,
        );
        assert_eq!(rx, ExitCode::Authorization);
        assert_eq!(renv.refusal().unwrap().code(), 309);
    }

    // Plant untrusted copied projection in backup_dir -> interactive admin restore ignores it & rebuilds from genesis!
    fs::create_dir_all(backup_dir.join("projection")).unwrap();
    fs::write(backup_dir.join("projection").join("stale.db"), b"untrusted-copy").unwrap();
    let restore_key = "fpline1:sho.deplocal.1:erb:m0:restore1:FY2025:g0";
    let restore_args = BTreeMap::from([
        ("digest".into(), JsonValue::string(&bundle_digest)),
        ("source_dir".into(), JsonValue::string(backup_dir.to_string_lossy())),
        ("target".into(), JsonValue::string(restore_dir.to_string_lossy())),
        ("destination_domain".into(), JsonValue::string("recovery-host-c")),
    ]);
    let (rest_ex, rest_env) = invoke(
        &mut node,
        &operator,
        "replay.restore.run",
        restore_args.clone(),
        Some(restore_key),
    );
    assert_eq!(rest_ex, ExitCode::Ok, "replay.restore.run failed: {rest_env:?}");
    assert_eq!(rest_env.data().get("already_prepared"), Some(&JsonValue::Bool(false)));
    let rrep = rest_env.data().get("report").expect("restore report");
    assert_eq!(rrep.get("projections_rebuilt_from_genesis"), Some(&JsonValue::Bool(true)));
    assert_eq!(rrep.get("copied_projections_ignored"), Some(&JsonValue::unsigned(1)));

    // Retrying with the SAME idempotency key & payload replays already_prepared=true without hitting TargetNotEmpty!
    let (rest_replay_ex, rest_replay_env) = invoke(
        &mut node,
        &operator,
        "replay.restore.run",
        restore_args,
        Some(restore_key),
    );
    assert_eq!(rest_replay_ex, ExitCode::Ok);
    assert_eq!(rest_replay_env.data().get("already_prepared"), Some(&JsonValue::Bool(true)));

    // Reusing the same restore key with a DIFFERENT payload refuses 560 KeyConflict!
    let (rest_conf_ex, rest_conf_env) = invoke(
        &mut node,
        &operator,
        "replay.restore.run",
        BTreeMap::from([
            ("digest".into(), JsonValue::string(&bundle_digest)),
            ("source_dir".into(), JsonValue::string(backup_dir.to_string_lossy())),
            ("target".into(), JsonValue::string(restore_dir.to_string_lossy())),
            ("destination_domain".into(), JsonValue::string("different-host-d")),
        ]),
        Some(restore_key),
    );
    assert_eq!(rest_conf_ex, ExitCode::Conflict);
    assert_eq!(rest_conf_env.refusal().unwrap().code(), 560);

    // Restoring onto the now non-empty target directory WITHOUT a matching replay key MUST be refused!
    let (ne_ex, ne_env) = invoke(
        &mut node,
        &operator,
        "replay.restore.run",
        BTreeMap::from([
            ("digest".into(), JsonValue::string(&bundle_digest)),
            ("source_dir".into(), JsonValue::string(backup_dir.to_string_lossy())),
            ("target".into(), JsonValue::string(restore_dir.to_string_lossy())),
        ]),
        None,
    );
    assert_eq!(ne_ex, ExitCode::DomainLaw);
    assert_eq!(ne_env.refusal().unwrap().code(), 201);

    // Advance anchor via a second ingest -> preparing against old anchor1 refuses 561 StaleAnchor!
    let (ing2_ex, ing2_env) = invoke(
        &mut node,
        &operator,
        "filing.ingest",
        BTreeMap::from([
            ("fact_id".into(), JsonValue::string("ff_bd308_live_02")),
            ("company_id".into(), JsonValue::string("C001060")),
            ("form_kind".into(), JsonValue::string("Form6")),
            ("report_year".into(), JsonValue::unsigned(2024)),
            ("schedule".into(), JsonValue::string("p700")),
            ("line_code".into(), JsonValue::string("11")),
            ("amount_unit".into(), JsonValue::string("bbl")),
            ("amount_mantissa".into(), JsonValue::string("199000000")),
            ("amount_scale".into(), JsonValue::unsigned(0)),
        ]),
        Some("fpline1:sho.deplocal.1:fil:C001060:ff_bd308_live_02:FY2024:g0"),
    );
    assert_eq!(ing2_ex, ExitCode::Ok, "second filing.ingest failed: {ing2_env:?}");
    let (stale_ex, stale_env) = invoke(
        &mut node,
        &operator,
        "replay.bundle.prepare",
        BTreeMap::from([
            ("anchor".into(), JsonValue::string(&anchor1)),
            ("class".into(), JsonValue::string("decode")),
        ]),
        Some("fpline1:sho.deplocal.1:erb:m0:stale:FY2025:g0"),
    );
    assert_eq!(stale_ex, ExitCode::Conflict);
    assert_eq!(stale_env.refusal().unwrap().code(), 561);
}
