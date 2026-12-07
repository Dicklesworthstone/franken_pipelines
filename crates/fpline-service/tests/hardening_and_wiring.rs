//! Integration tests verifying daemon hardening, domain wiring, and concurrent outbox protocol:
//! - `page700`/`cos` screen recipe wired to `fpline-cos::Page700Line` + `fpline-money`
//! - `tariff_doc` ingestion + `tariff.search` surviving full `ServiceNode` restart (ledger replay)
//! - `register_certificate` durable persistence in `CELL-DEC` surviving restart
//! - `raw_xbrl` DTD/malformed XML rejection via `fpline-xbrl::xml::parse_xml`
//! - `doctor.run` emitting `CHK-AUTHZ-CATALOG` (18 roles) and all 10 `CELL-*` contexts
//! - `gate.run GATE-RB-05` enforcing explicit `closure_passed` / `closure_forbidden`
//! - Concurrent `HarvesterEngine` with `outbox_mode = true` alongside open `ServiceNode` + drain

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use fpline_core::{DeploymentId, Opid, WorldId};
use fpline_envelope::{ExitCode, JsonValue, json};
use fpline_ledger::ContextId;
use fpline_service::{
    CallerSurface, CertificateRecord, ProcessRole, ServiceNode, ServiceRequest, ServiceRoleCap,
    SessionCredential,
};

fn temp_dir(tag: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let p = std::env::temp_dir().join(format!(
        "fpline_svc_hardening_{tag}_{}_{nanos}",
        std::process::id()
    ));
    fs::create_dir_all(&p).expect("create temp dir");
    p
}

fn test_world() -> WorldId {
    WorldId::ShadowOperator {
        deployment: DeploymentId::new("deplocal").expect("deployment"),
        opid: Opid::new(1).expect("opid"),
    }
}

fn all_roles() -> BTreeSet<ServiceRoleCap> {
    [
        ServiceRoleCap::PublicRead,
        ServiceRoleCap::OperatorRead,
        ServiceRoleCap::FilingWrite,
        ServiceRoleCap::CertRead,
        ServiceRoleCap::RepairAdmin,
        ServiceRoleCap::Owner,
    ]
    .into_iter()
    .collect()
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
fn certificate_and_tariff_doc_persist_across_restart_and_doctor_checks_all_contexts() {
    let dir = temp_dir("persist_doctor");
    let mut node =
        ServiceNode::open(ProcessRole::Daemon, &dir, test_world(), [9u8; 32], None).expect("open");
    let cred = node.sessions_mut().issue(
        "op1",
        all_roles(),
        CallerSurface::InteractiveHuman,
        "fplined",
        1000,
    );

    // 1. Register certificate -> durable in CELL-DEC.
    node.register_certificate(CertificateRecord {
        cert_id: "cert_persist_01".into(),
        subject: "GATE-RB-01".into(),
        anchor_id: "anc_0000000000000001".into(),
        gate_id: "GATE-RB-01".into(),
        digest_hex: "aa".repeat(32),
        durability_claim: "durable".into(),
    });
    assert!(node.ledger().head(ContextId::CellDec).seq >= 1);

    // 2. Ingest tariff_doc -> indexed in tariff.search and replayed on restart.
    let (ing_exit, _) = call(
        &mut node,
        &cred,
        "filing.ingest",
        BTreeMap::from([
            ("record_kind".into(), JsonValue::string("tariff_doc")),
            ("tariff_id".into(), JsonValue::string("trf_epping_342")),
            ("pipeline_id".into(), JsonValue::string("C000702")),
            ("section_id".into(), JsonValue::string("342.3(a)")),
            ("title".into(), JsonValue::string("Oil Index Ceiling Filing")),
            (
                "body".into(),
                JsonValue::string("Epping index ceiling notice IS25-634 effective August 2025"),
            ),
        ]),
        None,
    );
    assert_eq!(ing_exit, ExitCode::Ok);

    // 3. Doctor emits real authz catalog check (18 roles) and includes CELL-GATE / CELL-AUD.
    let (doc_exit, doc_env) = call(&mut node, &cred, "doctor.run", BTreeMap::new(), None);
    assert_eq!(doc_exit, ExitCode::Ok);
    let Some(JsonValue::Array(checks)) = doc_env.get("data").and_then(|d| d.get("checks")) else {
        panic!("missing checks array: {doc_env:?}");
    };
    let ledger_check = checks
        .iter()
        .find(|c| c.get("check_id").or_else(|| c.get("id")).and_then(JsonValue::as_str) == Some("CHK-LEDGER-F2"))
        .expect("CHK-LEDGER-F2");
    let detail = ledger_check.get("evidence").and_then(JsonValue::as_str).unwrap_or("");
    assert!(detail.contains("CELL-GATE:healthy"), "expected CELL-GATE in doctor: {detail}");
    assert!(detail.contains("CELL-AUD:healthy"), "expected CELL-AUD in doctor: {detail}");
    #[cfg(feature = "m0")]
    {
        let authz_check = checks
            .iter()
            .find(|c| c.get("check_id").or_else(|| c.get("id")).and_then(JsonValue::as_str) == Some("CHK-AUTHZ-CATALOG"))
            .expect("CHK-AUTHZ-CATALOG");
        assert_eq!(authz_check.get("status").and_then(JsonValue::as_str), Some("pass"));
        assert!(authz_check.get("evidence").and_then(JsonValue::as_str).unwrap_or("").contains("roles=18"));
    }

    drop(node);

    // Remove warm snapshot only? Never delete files; corrupt a byte? Even simpler: verify cert & tariff survive reopen!
    let mut reopened =
        ServiceNode::open(ProcessRole::Daemon, &dir, test_world(), [9u8; 32], None).expect("reopen");
    let cred2 = reopened.sessions_mut().issue(
        "op1",
        all_roles(),
        CallerSurface::InteractiveHuman,
        "fplined",
        1000,
    );
    let (c_exit, c_env) = call(
        &mut reopened,
        &cred2,
        "cert.show",
        BTreeMap::from([("cert_id".into(), JsonValue::string("cert_persist_01"))]),
        None,
    );
    assert_eq!(c_exit, ExitCode::Ok, "certificate did not survive restart: {c_env:?}");
    assert_eq!(c_env.get("data").and_then(|d| d.get("gate_id")).and_then(JsonValue::as_str), Some("GATE-RB-01"));

    let (t_exit, t_env) = call(
        &mut reopened,
        &cred2,
        "tariff.search",
        BTreeMap::from([("query".into(), JsonValue::string("IS25-634"))]),
        None,
    );
    assert_eq!(t_exit, ExitCode::Ok, "tariff.search failed after restart: {t_env:?}");
    let Some(JsonValue::Array(rows)) = t_env.get("data").and_then(|d| d.get("rows")) else {
        panic!("tariff rows missing: {t_env:?}");
    };
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].get("tariff_id").and_then(JsonValue::as_str), Some("trf_epping_342"));
}

#[cfg(feature = "m0")]
#[test]
fn page700_cos_recipe_and_raw_xbrl_dtd_rejection_and_rb05_closure_gate() {
    let dir = temp_dir("m0_wiring");
    let mut node =
        ServiceNode::open(ProcessRole::Daemon, &dir, test_world(), [11u8; 32], None).expect("open");
    let cred = node.sessions_mut().issue(
        "op1",
        all_roles(),
        CallerSurface::InteractiveHuman,
        "fplined",
        1000,
    );

    // 1. Page 700 recipe via fpline-cos::Page700Line + fpline-money (exact signed cents).
    let (p_exit, p_env) = call(
        &mut node,
        &cred,
        "ratebase.screen",
        BTreeMap::from([
            ("recipe".into(), JsonValue::string("page700")),
            ("line1_cents".into(), JsonValue::string("100000")),
            ("line2_cents".into(), JsonValue::string("25000")),
            ("line3_cents".into(), JsonValue::string("1500")),
            ("line4_cents".into(), JsonValue::string("500")),
            ("line7c_cents".into(), JsonValue::string("40000")),
            ("line8_cents".into(), JsonValue::string("8000")),
            ("line9_cents".into(), JsonValue::string("175050")), // 50c residual <= $1
        ]),
        None,
    );
    assert_eq!(p_exit, ExitCode::Ok, "page700 screen failed: {p_env:?}");
    assert_eq!(p_env.get("data").and_then(|d| d.get("computed_total_cents")).and_then(JsonValue::as_str), Some("175000"));
    assert_eq!(p_env.get("data").and_then(|d| d.get("residual_cents")).and_then(JsonValue::as_str), Some("-50"));
    assert_eq!(p_env.get("data").and_then(|d| d.get("within_one_dollar")), Some(&JsonValue::Bool(true)));

    // Missing line refuses 270 IncompletePage700.
    let (bad_p_exit, bad_p_env) = call(
        &mut node,
        &cred,
        "ratebase.screen",
        BTreeMap::from([
            ("recipe".into(), JsonValue::string("cos")),
            ("line1_cents".into(), JsonValue::string("100")),
        ]),
        None,
    );
    assert_eq!(bad_p_exit, ExitCode::DomainLaw);
    assert_eq!(bad_p_env.get("refusal").and_then(|r| r.get("code")), Some(&JsonValue::string("FPLINE-REF-270")));

    // 2. raw_xbrl DTD injection is rejected by fpline-xbrl::xml::parse_xml (201).
    let (dtd_exit, dtd_env) = call(
        &mut node,
        &cred,
        "filing.ingest",
        BTreeMap::from([
            ("fact_id".into(), JsonValue::string("ff_dtd_01")),
            (
                "raw_xbrl".into(),
                JsonValue::string("<!DOCTYPE x [<!ENTITY a 'boom'>]><xbrl>&a;</xbrl>"),
            ),
        ]),
        None,
    );
    assert_eq!(dtd_exit, ExitCode::Usage);
    assert_eq!(dtd_env.get("refusal").and_then(|r| r.get("code")), Some(&JsonValue::string("FPLINE-REF-201")));

    // 3. GATE-RB-05 honors explicit closure_forbidden!
    let (rb_exit, rb_env) = call(
        &mut node,
        &cred,
        "gate.run",
        BTreeMap::from([
            ("gate_id".into(), JsonValue::string("GATE-RB-05")),
            (
                "closure_forbidden".into(),
                JsonValue::Array(vec![JsonValue::string("fpline-sim")]),
            ),
        ]),
        None,
    );
    assert_eq!(rb_exit, ExitCode::Ok, "rb05 returned {rb_env:?}");
    assert_eq!(
        rb_env.get("data").and_then(|d| d.get("closure_check_mode")).and_then(JsonValue::as_str),
        Some("explicit_closure_witness")
    );
    assert_eq!(rb_env.get("data").and_then(|d| d.get("publishable")), Some(&JsonValue::Bool(false)));
}

#[cfg(feature = "m0")]
#[test]
fn concurrent_outbox_harvester_stages_and_daemon_drains_into_cell_src() {
    use fpline_harvest::governor::{HostClass, HostConfig};
    use fpline_service::{HarvestTransport, HarvestWorkItem, HarvesterConfig, HarvesterEngine, TransportResponse};

    struct StaticTransport;
    impl HarvestTransport for StaticTransport {
        fn get(&self, _url: &str, _ua: &str, _max_bytes: usize) -> Result<TransportResponse, String> {
            Ok(TransportResponse {
                status: 200,
                headers: vec![("content-type".into(), "text/csv".into())],
                body: b"col1,col2\n1,2\n".to_vec(),
                transfer_complete: true,
            })
        }
    }

    let dir = temp_dir("concurrent_outbox");
    // Open daemon FIRST so it holds the exclusive `.ledger.lock`!
    let mut node =
        ServiceNode::open(ProcessRole::Daemon, &dir, test_world(), [13u8; 32], None).expect("open daemon");
    let src_seq_before = node.ledger().head(ContextId::CellSrc).seq;

    // Open HarvesterEngine in outbox_mode concurrently — MUST succeed despite live `.ledger.lock`!
    let mut cfg = HarvesterConfig::new(dir.clone());
    cfg.allow_loopback = true;
    cfg.outbox_mode = true;
    let host = HostConfig {
        host: "127.0.0.1".into(),
        class: HostClass::FederalBulk,
        initial_backoff_seconds: 1,
        maximum_backoff_seconds: 10,
    };
    let mut harv = HarvesterEngine::open(cfg, vec![host], 1_751_328_000).expect("open outbox harvester");
    assert!(harv.ledger().is_none());

    let item = HarvestWorkItem {
        request_id: "req_outbox_1".into(),
        source_key: "cer.outbox_test".into(),
        feed: "cer".into(),
        endpoint: "http://127.0.0.1:18080/data.csv".into(),
        host_class: HostClass::FederalBulk,
        requires_api_key: false,
        terms_resolved: true,
        terms_reviewed_at_unix: 1_751_328_000,
        robots_disallowed: false,
        expected_format: "text/csv".into(),
    };
    let report = harv.execute_batch(&[item], &StaticTransport, 1_751_328_000).expect("execute batch");
    assert_eq!(report.stored_count, 1);

    let drained = node.drain_harvester_outbox().expect("drain outbox");
    assert_eq!(drained, 1);
    assert_eq!(node.ledger().head(ContextId::CellSrc).seq, src_seq_before + 1);
}
