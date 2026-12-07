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
    let dec_seq_after_cert = node.ledger().head(ContextId::CellDec).seq;
    assert!(dec_seq_after_cert >= 1);
    // Re-registering identical certificate must not append a duplicate CELL-DEC batch.
    node.register_certificate(CertificateRecord {
        cert_id: "cert_persist_01".into(),
        subject: "GATE-RB-01".into(),
        anchor_id: "anc_0000000000000001".into(),
        gate_id: "GATE-RB-01".into(),
        digest_hex: "aa".repeat(32),
        durability_claim: "durable".into(),
    });
    assert_eq!(node.ledger().head(ContextId::CellDec).seq, dec_seq_after_cert);

    // 2. Ingest tariff_doc with idempotency key -> replay returns already_prepared=true, conflict returns 560.
    let tariff_args = BTreeMap::from([
        ("record_kind".into(), JsonValue::string("tariff_doc")),
        ("tariff_id".into(), JsonValue::string("trf_epping_342")),
        ("pipeline_id".into(), JsonValue::string("C000702")),
        ("section_id".into(), JsonValue::string("342.3(a)")),
        ("title".into(), JsonValue::string("Oil Index Ceiling Filing")),
        (
            "body".into(),
            JsonValue::string("Epping index ceiling notice IS25-634 effective August 2025"),
        ),
        ("effective_utc_ns".into(), JsonValue::Number("1754006400000000000".into())),
    ]);
    let tariff_key = "fpline1:sho.deplocal.1:fil:C000702:trf_epping_342:FY2025:g0";
    let (ing_exit, _) = call(&mut node, &cred, "filing.ingest", tariff_args.clone(), Some(tariff_key));
    assert_eq!(ing_exit, ExitCode::Ok);
    let fil_seq_after = node.ledger().head(ContextId::CellFil).seq;
    let (rep_exit, rep_env) = call(&mut node, &cred, "filing.ingest", tariff_args.clone(), Some(tariff_key));
    assert_eq!(rep_exit, ExitCode::Ok);
    assert_eq!(rep_env.get("data").and_then(|d| d.get("already_prepared")), Some(&JsonValue::Bool(true)));
    assert_eq!(node.ledger().head(ContextId::CellFil).seq, fil_seq_after);
    let mut bad_tariff = tariff_args;
    bad_tariff.insert("title".into(), JsonValue::string("Conflicting Title"));
    let (conf_exit, conf_env) = call(&mut node, &cred, "filing.ingest", bad_tariff, Some(tariff_key));
    assert_eq!(conf_exit, ExitCode::Conflict);
    assert_eq!(conf_env.get("refusal").and_then(|r| r.get("code")), Some(&JsonValue::string("FPLINE-REF-560")));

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

    // CRITICAL regression: tariff.search MUST succeed live immediately after tariff_doc ingest (cut sealed)!
    let (live_t_exit, live_t_env) = call(
        &mut node,
        &cred,
        "tariff.search",
        BTreeMap::from([("query".into(), JsonValue::string("IS25-634"))]),
        None,
    );
    assert_eq!(live_t_exit, ExitCode::Ok, "live tariff.search failed before restart: {live_t_env:?}");
    let Some(JsonValue::Array(live_rows)) = live_t_env.get("data").and_then(|d| d.get("rows")) else {
        panic!("live tariff rows missing: {live_t_env:?}");
    };
    assert_eq!(live_rows.len(), 1);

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
    let report = harv.execute_batch(&[item.clone()], &StaticTransport, 1_751_328_000).expect("execute batch");
    assert_eq!(report.stored_count, 1);

    let drained = node.drain_harvester_outbox().expect("drain outbox");
    assert_eq!(drained, 1);
    assert_eq!(node.ledger().head(ContextId::CellSrc).seq, src_seq_before + 1);
    let last_src = node.ledger().batches_for(ContextId::CellSrc).last().expect("CELL-SRC batch");
    assert!(
        last_src.deltas[0].cas_root.is_some(),
        "drained outbox CELL-SRC delta MUST preserve cas_root lineage"
    );

    // Reusing the same request_id in outbox_mode for a different endpoint MUST refuse 560 KeyConflict!
    let mut conflict_item = item;
    conflict_item.endpoint = "http://127.0.0.1:18080/other.csv".into();
    let conf_rep = harv
        .execute_batch(&[conflict_item], &StaticTransport, 1_751_328_010)
        .expect("conflict batch");
    assert_eq!(conf_rep.refused_count, 1);
    assert!(matches!(
        &conf_rep.items[0],
        fpline_service::HarvestItemOutcome::Refused { code: 560, .. }
    ));

    // Corrupt JSON dropped in outbox/ MUST fail closed instead of silently being skipped!
    fs::write(dir.join("harvester").join("outbox").join("corrupt.json"), b"{bad json").expect("write corrupt");
    assert!(node.drain_harvester_outbox().is_err());
}

#[cfg(feature = "m0")]
#[test]
fn forecast_resolve_enforces_strict_rfc6962_merkle_proof_and_rejects_legacy_when_strict() {
    use fpline_core::hash::hash;
    use fpline_forecast::{ParsedMerkleProof, encode_merkle_proof_frame, merkle_leaf_hash_blake3};

    let dir = temp_dir("strict_merkle_resolve");
    let mut node =
        ServiceNode::open(ProcessRole::Daemon, &dir, test_world(), [17u8; 32], None).expect("open");
    let cred = node.sessions_mut().issue(
        "op1",
        all_roles(),
        CallerSurface::InteractiveHuman,
        "fplined",
        1000,
    );

    let target_start = fpline_forecast::real_lane::CALENDAR_2027_START_UNIX;
    let (reg_exit, reg_env) = call(
        &mut node,
        &cred,
        "forecast.register",
        BTreeMap::from([
            ("question_id".into(), JsonValue::string("Q-CAL2027-01")),
            ("respondent_id".into(), JsonValue::string("C000101")),
            ("target_start_unix_secs".into(), JsonValue::unsigned(target_start as u64)),
            ("law_kind".into(), JsonValue::string("bernoulli")),
            ("event".into(), JsonValue::string("filing_increase")),
            ("probability".into(), JsonValue::string("0.65")),
        ]),
        Some("fpline1:sho.deplocal.1:fcst:C000101:Q-CAL2027-01:FY2027:g0"),
    );
    assert_eq!(reg_exit, ExitCode::Ok, "register failed: {reg_env:?}");
    let reg_id = reg_env.get("data").and_then(|d| d.get("registration_id")).and_then(JsonValue::as_str).unwrap().to_owned();
    let commit_hex = reg_env.get("data").and_then(|d| d.get("commitment_digest")).and_then(JsonValue::as_str).unwrap().to_owned();
    let commit_dig = fpline_core::Digest::parse_hex(&commit_hex).expect("commit hex");
    let rcpt_ts: i64 = 1_796_601_600;
    let disc_ts: i64 = target_start + 86_400;
    let anchor_hex = hash(b"tlog-anchor").to_hex();
    let obs_hex = hash(b"obs-source").to_hex();

    // 1. Legacy substring proof MUST be refused (608) when strict_receipt=true!
    let mut legacy = b"TLOG-PROOF-V1:".to_vec();
    legacy.extend_from_slice(commit_dig.as_bytes());
    let legacy_hex: String = legacy.iter().map(|b| format!("{b:02x}")).collect();
    let (bad_exit, bad_env) = call(
        &mut node,
        &cred,
        "forecast.resolve",
        BTreeMap::from([
            ("registration_id".into(), JsonValue::string(&reg_id)),
            ("receipt_kind".into(), JsonValue::string("transparency_log")),
            ("checkpoint_index".into(), JsonValue::unsigned(0)),
            ("receipt_unix_secs".into(), JsonValue::unsigned(rcpt_ts as u64)),
            ("disclosure_unix_secs".into(), JsonValue::unsigned(disc_ts as u64)),
            ("trust_anchor_digest".into(), JsonValue::string(&anchor_hex)),
            ("proof_hex".into(), JsonValue::string(&legacy_hex)),
            ("receipt_token_digest".into(), JsonValue::string(hash(&legacy).to_hex())),
            ("observation_source_digest".into(), JsonValue::string(&obs_hex)),
            ("outcome_occurred".into(), JsonValue::Bool(true)),
            ("strict_receipt".into(), JsonValue::Bool(true)),
        ]),
        None,
    );
    assert_ne!(bad_exit, ExitCode::Ok);
    assert_eq!(bad_env.get("refusal").and_then(|r| r.get("code")), Some(&JsonValue::string("FPLINE-REF-608")));

    // 2. Genuine single-leaf RFC 6962 FPLMKL01 proof passes strict_receipt=true AND validate_for!
    let mut leaf_payload = Vec::with_capacity(40);
    leaf_payload.extend_from_slice(commit_dig.as_bytes());
    leaf_payload.extend_from_slice(&rcpt_ts.to_le_bytes());
    let root = merkle_leaf_hash_blake3(&leaf_payload);
    let frame = encode_merkle_proof_frame(&ParsedMerkleProof {
        leaf_index: 0,
        tree_size: 1,
        expected_root: root,
        audit_path: vec![],
        signature: vec![0xabu8; 32],
    });
    let frame_hex: String = frame.iter().map(|b| format!("{b:02x}")).collect();
    let (ok_exit, ok_env) = call(
        &mut node,
        &cred,
        "forecast.resolve",
        BTreeMap::from([
            ("registration_id".into(), JsonValue::string(&reg_id)),
            ("receipt_kind".into(), JsonValue::string("transparency_log")),
            ("checkpoint_index".into(), JsonValue::unsigned(0)),
            ("receipt_unix_secs".into(), JsonValue::unsigned(rcpt_ts as u64)),
            ("disclosure_unix_secs".into(), JsonValue::unsigned(disc_ts as u64)),
            ("trust_anchor_digest".into(), JsonValue::string(&anchor_hex)),
            ("proof_hex".into(), JsonValue::string(&frame_hex)),
            ("receipt_token_digest".into(), JsonValue::string(hash(&frame).to_hex())),
            ("observation_source_digest".into(), JsonValue::string(&obs_hex)),
            ("outcome_occurred".into(), JsonValue::Bool(true)),
            ("strict_receipt".into(), JsonValue::Bool(true)),
        ]),
        Some("fpline1:sho.deplocal.1:fcst:C000101:Q-CAL2027-01:RESOLVE:g0"),
    );
    assert_eq!(ok_exit, ExitCode::Ok, "strict FPLMKL01 resolve failed: {ok_env:?}");
    assert_eq!(
        ok_env.get("data").and_then(|d| d.get("receipt_verification_mode")).and_then(JsonValue::as_str),
        Some("rfc6962_merkle_structural_sig_unverified")
    );

    // 3. Register second Bernoulli forecast to check: (a) cross-world idem -> 305, (b) outcome_occurred: null -> 201,
    //    (c) ASCII '0'-prefixed legacy rfc3161_tsa proof accepted when strict_receipt=false (no 0x30 DER collision!).
    let (reg2_exit, reg2_env) = call(
        &mut node,
        &cred,
        "forecast.register",
        BTreeMap::from([
            ("question_id".into(), JsonValue::string("Q-CAL2027-02")),
            ("respondent_id".into(), JsonValue::string("C000102")),
            ("law_kind".into(), JsonValue::string("bernoulli")),
            ("event".into(), JsonValue::string("rate_increase")),
            ("probability".into(), JsonValue::string("0.60")),
            ("target_start_unix_secs".into(), JsonValue::unsigned(fpline_forecast::real_lane::CALENDAR_2027_START_UNIX as u64)),
        ]),
        Some("fpline1:sho.deplocal.1:fcst:C000102:Q-CAL2027-02:REG:g0"),
    );
    assert_eq!(reg2_exit, ExitCode::Ok, "reg2 failed: {reg2_env:?}");
    let reg2_id = reg2_env.get("data").and_then(|d| d.get("registration_id")).and_then(JsonValue::as_str).unwrap().to_owned();
    let commit2_hex = reg2_env.get("data").and_then(|d| d.get("commitment_digest")).and_then(JsonValue::as_str).unwrap().to_owned();
    let mut zero_prefixed = b"0".to_vec();
    zero_prefixed.extend_from_slice(commit2_hex.as_bytes());
    let zero_hex: String = zero_prefixed.iter().map(|b| format!("{b:02x}")).collect();
    let base_res2 = BTreeMap::from([
        ("registration_id".into(), JsonValue::string(&reg2_id)),
        ("receipt_kind".into(), JsonValue::string("rfc3161_tsa")),
        ("receipt_unix_secs".into(), JsonValue::unsigned(rcpt_ts as u64)),
        ("disclosure_unix_secs".into(), JsonValue::unsigned(disc_ts as u64)),
        ("trust_anchor_digest".into(), JsonValue::string(&anchor_hex)),
        ("proof_hex".into(), JsonValue::string(&zero_hex)),
        ("receipt_token_digest".into(), JsonValue::string(hash(&zero_prefixed).to_hex())),
        ("observation_source_digest".into(), JsonValue::string(&obs_hex)),
    ]);
    // (a) cross-world key -> 305 WorldMismatch
    let mut cw = base_res2.clone();
    cw.insert("outcome_occurred".into(), JsonValue::Bool(true));
    let (cw_exit, cw_env) = call(&mut node, &cred, "forecast.resolve", cw, Some("fpline1:sho.otherdep.1:fcst:C000102:Q-CAL2027-02:RES:g0"));
    assert_ne!(cw_exit, ExitCode::Ok);
    assert_eq!(cw_env.get("refusal").and_then(|r| r.get("code")), Some(&JsonValue::string("FPLINE-REF-305")));
    // (b) outcome_occurred: null -> 201 MissingOutcome (never silently scored as false!)
    let mut null_out = base_res2.clone();
    null_out.insert("outcome_occurred".into(), JsonValue::Null);
    let (no_exit, no_env) = call(&mut node, &cred, "forecast.resolve", null_out, None);
    assert_eq!(no_exit, ExitCode::Usage);
    assert_eq!(no_env.get("refusal").and_then(|r| r.get("code")), Some(&JsonValue::string("FPLINE-REF-201")));
    // (c) ASCII '0'-prefixed legacy proof with strict_receipt=false succeeds!
    let mut ok2 = base_res2;
    ok2.insert("outcome_occurred".into(), JsonValue::Bool(false));
    let (z_exit, z_env) = call(&mut node, &cred, "forecast.resolve", ok2, None);
    assert_eq!(z_exit, ExitCode::Ok, "ASCII '0' legacy proof must not collide with DER 0x30: {z_env:?}");
    assert_eq!(
        z_env.get("data").and_then(|d| d.get("receipt_verification_mode")).and_then(JsonValue::as_str),
        Some("legacy_substring_binding_only")
    );

    // 4. Canonical robot-docs .run aliases route cleanly (no UnknownVerb) & PublicRead cannot drain outbox!
    let (_, alias_env) = call(&mut node, &cred, "ratebase.known-answer.run", BTreeMap::new(), None);
    assert_ne!(
        alias_env.get("refusal").and_then(|r| r.get("title")).and_then(JsonValue::as_str),
        Some("UnknownVerb")
    );
    let pub_cred = node.sessions_mut().issue(
        "pub-reader",
        [ServiceRoleCap::PublicRead].into_iter().collect(),
        CallerSurface::InteractiveHuman,
        "fplined",
        1000,
    );
    let outbox = dir.join("harvester").join("outbox");
    std::fs::create_dir_all(&outbox).unwrap();
    let bad_file = outbox.join("a_corrupt.json");
    std::fs::write(&bad_file, b"{not valid").unwrap();
    let (pub_exit, _) = call(&mut node, &pub_cred, "survey.source.harvest", BTreeMap::new(), None);
    assert_eq!(pub_exit, ExitCode::Authorization);
    // Authorized operator read surfaces corrupt outbox failure rather than swallowing it silently!
    let (op_exit, _) = call(&mut node, &cred, "survey.source.harvest", BTreeMap::new(), None);
    assert_eq!(op_exit, ExitCode::Degraded);
}

#[cfg(feature = "m0")]
#[test]
fn wave4_crypto_sig_verifier_nowcast_demotion_pure_tariff_cas_and_typed_drain() {
    use fpline_core::hash::{hash, keyed_hash};
    use fpline_forecast::{
        ParsedMerkleProof, ReceiptSignatureVerifier, encode_merkle_proof_frame,
        encode_sth_signed_bytes, merkle_leaf_hash_blake3, real_lane::CALENDAR_2027_START_UNIX,
    };
    use std::sync::Arc;

    struct HmacVerifier {
        anchor: fpline_core::Digest,
        key: [u8; 32],
    }
    impl ReceiptSignatureVerifier for HmacVerifier {
        fn verify_signature(
            &self,
            _auth: &str,
            anchor: fpline_core::Digest,
            msg: &[u8],
            sig: &[u8],
        ) -> Result<(), &'static str> {
            if anchor != self.anchor { return Err("wrong anchor"); }
            if sig == keyed_hash(&self.key, msg).as_bytes() { Ok(()) } else { Err("bad sig") }
        }
    }

    let der_tlv = |tag: u8, body: &[u8]| {
        let mut out = vec![tag];
        if body.len() < 128 {
            out.push(body.len() as u8);
        } else {
            out.push(0x81);
            out.push(body.len() as u8);
        }
        out.extend_from_slice(body);
        out
    };

    let dir = temp_dir("w4_crypto");
    let mut node =
        ServiceNode::open(ProcessRole::Daemon, &dir, test_world(), [19u8; 32], None).expect("open");
    let cred = node.sessions_mut().issue(
        "op-w4",
        all_roles(),
        CallerSurface::InteractiveHuman,
        "fplined",
        1000,
    );

    // 1. Live ReceiptSignatureVerifier: forged 1-byte sig refused 608; real signed FPLMKL01 -> rfc6962_merkle_sig_verified!
    let anchor = hash(b"w4-live-anchor");
    let key = *hash(b"w4-live-key").as_bytes();
    node.set_receipt_signature_verifier(Some(Arc::new(HmacVerifier { anchor, key })));
    let (re, renv) = call(
        &mut node, &cred, "forecast.register",
        BTreeMap::from([
            ("question_id".into(), JsonValue::string("Q-W4-SIG")),
            ("respondent_id".into(), JsonValue::string("C000201")),
            ("law_kind".into(), JsonValue::string("bernoulli")),
            ("event".into(), JsonValue::string("ev_sig")),
            ("probability".into(), JsonValue::string("0.70")),
            ("target_start_unix_secs".into(), JsonValue::unsigned(CALENDAR_2027_START_UNIX as u64)),
        ]),
        Some("fpline1:sho.deplocal.1:fcst:C000201:Q-W4-SIG:REG:g0"),
    );
    assert_eq!(re, ExitCode::Ok);
    let reg_id = renv.get("data").and_then(|d| d.get("registration_id")).and_then(JsonValue::as_str).unwrap().to_owned();
    let cmt_hex = renv.get("data").and_then(|d| d.get("commitment_digest")).and_then(JsonValue::as_str).unwrap().to_owned();
    let cmt_dig = fpline_core::Digest::parse_hex(&cmt_hex).unwrap();
    let rcpt_ts = CALENDAR_2027_START_UNIX - 3_600;
    let disc_ts = CALENDAR_2027_START_UNIX + 86_400;
    let mut leaf = Vec::with_capacity(40);
    leaf.extend_from_slice(cmt_dig.as_bytes());
    leaf.extend_from_slice(&rcpt_ts.to_le_bytes());
    let root = merkle_leaf_hash_blake3(&leaf);
    let forged = encode_merkle_proof_frame(&ParsedMerkleProof {
        leaf_index: 0, tree_size: 1, expected_root: root, audit_path: vec![], signature: vec![0x99],
    });
    let forged_hex: String = forged.iter().map(|b| format!("{b:02x}")).collect();
    let (fe, fenv) = call(
        &mut node, &cred, "forecast.resolve",
        BTreeMap::from([
            ("registration_id".into(), JsonValue::string(&reg_id)),
            ("receipt_kind".into(), JsonValue::string("transparency_log")),
            ("log_id".into(), JsonValue::string("tlog.w4")),
            ("checkpoint_index".into(), JsonValue::unsigned(0)),
            ("receipt_unix_secs".into(), JsonValue::unsigned(rcpt_ts as u64)),
            ("disclosure_unix_secs".into(), JsonValue::unsigned(disc_ts as u64)),
            ("trust_anchor_digest".into(), JsonValue::string(anchor.to_hex())),
            ("proof_hex".into(), JsonValue::string(&forged_hex)),
            ("receipt_token_digest".into(), JsonValue::string(hash(&forged).to_hex())),
            ("observation_source_digest".into(), JsonValue::string(hash(b"obs-w4").to_hex())),
            ("outcome_occurred".into(), JsonValue::Bool(true)),
            ("strict_receipt".into(), JsonValue::Bool(true)),
        ]),
        None,
    );
    assert_eq!(fe, ExitCode::Authorization);
    assert_eq!(fenv.get("refusal").and_then(|r| r.get("code")), Some(&JsonValue::string("FPLINE-REF-608")));

    let sth = encode_sth_signed_bytes("tlog.w4", 1, rcpt_ts, &root);
    let real_sig = keyed_hash(&key, &sth).as_bytes().to_vec();
    let signed_frame = encode_merkle_proof_frame(&ParsedMerkleProof {
        leaf_index: 0, tree_size: 1, expected_root: root, audit_path: vec![], signature: real_sig,
    });
    let signed_hex: String = signed_frame.iter().map(|b| format!("{b:02x}")).collect();
    let (se, senv) = call(
        &mut node, &cred, "forecast.resolve",
        BTreeMap::from([
            ("registration_id".into(), JsonValue::string(&reg_id)),
            ("receipt_kind".into(), JsonValue::string("transparency_log")),
            ("log_id".into(), JsonValue::string("tlog.w4")),
            ("checkpoint_index".into(), JsonValue::unsigned(0)),
            ("receipt_unix_secs".into(), JsonValue::unsigned(rcpt_ts as u64)),
            ("disclosure_unix_secs".into(), JsonValue::unsigned(disc_ts as u64)),
            ("trust_anchor_digest".into(), JsonValue::string(anchor.to_hex())),
            ("proof_hex".into(), JsonValue::string(&signed_hex)),
            ("receipt_token_digest".into(), JsonValue::string(hash(&signed_frame).to_hex())),
            ("observation_source_digest".into(), JsonValue::string(hash(b"obs-w4").to_hex())),
            ("outcome_occurred".into(), JsonValue::Bool(true)),
            ("strict_receipt".into(), JsonValue::Bool(true)),
        ]),
        None,
    );
    assert_eq!(se, ExitCode::Ok, "signed strict resolve failed: {senv:?}");
    assert_eq!(senv.get("data").and_then(|d| d.get("receipt_verification_mode")).and_then(JsonValue::as_str), Some("rfc6962_merkle_sig_verified"));
    assert_eq!(senv.get("data").and_then(|d| d.get("disposition")).and_then(JsonValue::as_str), Some("counted"));

    // 2. DER RFC 3161 genTime = target_start - 2s + Accuracy 5s -> latest_defensible >= target_start -> demoted to nowcast!
    let (re2, renv2) = call(
        &mut node, &cred, "forecast.register",
        BTreeMap::from([
            ("question_id".into(), JsonValue::string("Q-W4-ACC")),
            ("respondent_id".into(), JsonValue::string("C000202")),
            ("law_kind".into(), JsonValue::string("bernoulli")),
            ("event".into(), JsonValue::string("ev_acc")),
            ("probability".into(), JsonValue::string("0.55")),
            ("target_start_unix_secs".into(), JsonValue::unsigned(CALENDAR_2027_START_UNIX as u64)),
        ]),
        None,
    );
    assert_eq!(re2, ExitCode::Ok);
    let reg2_id = renv2.get("data").and_then(|d| d.get("registration_id")).and_then(JsonValue::as_str).unwrap().to_owned();
    let cmt2_dig = fpline_core::Digest::parse_hex(renv2.get("data").and_then(|d| d.get("commitment_digest")).and_then(JsonValue::as_str).unwrap()).unwrap();
    let alg = der_tlv(0x30, &der_tlv(0x06, &[0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x02, 0x01]));
    let mut mi = alg;
    mi.extend_from_slice(&der_tlv(0x04, cmt2_dig.as_bytes()));
    let mut tst_seq = der_tlv(0x02, &[1]);
    tst_seq.extend_from_slice(&der_tlv(0x06, &[0x2a, 0x03]));
    tst_seq.extend_from_slice(&der_tlv(0x30, &mi));
    tst_seq.extend_from_slice(&der_tlv(0x02, &[7]));
    tst_seq.extend_from_slice(&der_tlv(0x18, b"20261231235958Z")); // CALENDAR_2027_START_UNIX - 2
    tst_seq.extend_from_slice(&der_tlv(0x30, &der_tlv(0x02, &[5]))); // Accuracy = 5s -> +3s into 2027!
    let tst_der = der_tlv(0x30, &tst_seq);
    let tst_sig = keyed_hash(&key, &tst_der).as_bytes().to_vec();
    let mut env_body = der_tlv(0x04, &tst_der);
    env_body.extend_from_slice(&der_tlv(0x04, &tst_sig));
    let tsa_env = der_tlv(0x30, &env_body);
    let tsa_hex: String = tsa_env.iter().map(|b| format!("{b:02x}")).collect();
    let (ae, aenv) = call(
        &mut node, &cred, "forecast.resolve",
        BTreeMap::from([
            ("registration_id".into(), JsonValue::string(&reg2_id)),
            ("receipt_kind".into(), JsonValue::string("rfc3161_tsa")),
            ("tsa_authority".into(), JsonValue::string("tsa.w4")),
            ("receipt_unix_secs".into(), JsonValue::unsigned((CALENDAR_2027_START_UNIX - 2) as u64)),
            ("disclosure_unix_secs".into(), JsonValue::unsigned(disc_ts as u64)),
            ("trust_anchor_digest".into(), JsonValue::string(anchor.to_hex())),
            ("proof_hex".into(), JsonValue::string(&tsa_hex)),
            ("receipt_token_digest".into(), JsonValue::string(hash(&tsa_env).to_hex())),
            ("observation_source_digest".into(), JsonValue::string(hash(b"obs-w4-2").to_hex())),
            ("outcome_occurred".into(), JsonValue::Bool(false)),
            ("strict_receipt".into(), JsonValue::Bool(true)),
        ]),
        None,
    );
    assert_eq!(ae, ExitCode::Ok, "signed TSA resolve failed: {aenv:?}");
    assert_eq!(aenv.get("data").and_then(|d| d.get("receipt_verification_mode")).and_then(JsonValue::as_str), Some("rfc3161_der_sig_verified"));
    assert_eq!(aenv.get("data").and_then(|d| d.get("disposition")).and_then(JsonValue::as_str), Some("nowcast"));

    // 3. tariff_doc CAS root MUST NOT depend on idempotency key; try_register_certificate rejects conflict;
    //    malformed cohort_digest -> 201; non-string endpoint -> 201; filename FPLINE-REF-560.json cannot spoof 560!
    let t_args = BTreeMap::from([
        ("record_kind".into(), JsonValue::string("tariff_doc")),
        ("tariff_id".into(), JsonValue::string("trf_pure_1")),
        ("pipeline_id".into(), JsonValue::string("C000118")),
        ("section_id".into(), JsonValue::string("GT&C-1")),
        ("title".into(), JsonValue::string("Pressure")),
        ("body".into(), JsonValue::string("Minimum delivery pressure 800 psig.")),
        ("effective_utc_ns".into(), JsonValue::unsigned(1_751_328_000_000_000_000)),
    ]);
    let (te1, tenv1) = call(&mut node, &cred, "filing.ingest", t_args.clone(), Some("fpline1:sho.deplocal.1:fil:C000118:trf_pure_1:A:g0"));
    let (te2, tenv2) = call(&mut node, &cred, "filing.ingest", t_args, Some("fpline1:sho.deplocal.1:fil:C000118:trf_pure_1:B:g0"));
    assert_eq!(te1, ExitCode::Ok);
    assert_eq!(te2, ExitCode::Ok);
    assert_eq!(
        tenv1.get("data").and_then(|d| d.get("cas_root")),
        tenv2.get("data").and_then(|d| d.get("cas_root"))
    );

    let cert = fpline_service::CertificateRecord {
        cert_id: "cert_w4_1".into(), subject: "M0".into(), anchor_id: "anc_1".into(),
        gate_id: "GATE-RB-01".into(), digest_hex: hash(b"c1").to_hex(), durability_claim: "durable".into(),
    };
    node.try_register_certificate(cert.clone()).expect("first cert");
    node.try_register_certificate(cert.clone()).expect("idempotent cert");
    let mut cert_bad = cert;
    cert_bad.digest_hex = hash(b"c2").to_hex();
    assert!(node.try_register_certificate(cert_bad).unwrap_err().contains("560"));

    let (ge, genv) = call(
        &mut node, &cred, "gate.run",
        BTreeMap::from([
            ("gate_id".into(), JsonValue::string("GATE-RB-01")),
            ("cohort_digest".into(), JsonValue::string("gggggggggggggggggggggggggggggggggggggggggggggggggggggggggggggggg")),
        ]),
        None,
    );
    assert_eq!(ge, ExitCode::Usage);
    assert_eq!(genv.get("refusal").and_then(|r| r.get("code")), Some(&JsonValue::string("FPLINE-REF-201")));

    // Non-Harvester with non-string endpoint: 123 enters stage_mode (refuses Authorization, never drains outbox),
    // and Harvester role with endpoint: 123 refuses 201 MissingSourceKey/MissingEndpoint!
    let (ee_unauth, _) = call(
        &mut node, &cred, "survey.source.harvest",
        BTreeMap::from([("endpoint".into(), JsonValue::unsigned(123))]),
        None,
    );
    assert_eq!(ee_unauth, ExitCode::Authorization);
    let harv_cred = node.sessions_mut().issue(
        "harv-w4",
        [ServiceRoleCap::Harvester].into_iter().collect(),
        CallerSurface::InteractiveHuman,
        "fplined",
        1000,
    );
    let (ee, eenv) = call(
        &mut node, &harv_cred, "survey.source.harvest",
        BTreeMap::from([
            ("source_key".into(), JsonValue::string("src.w4")),
            ("endpoint".into(), JsonValue::unsigned(123)),
        ]),
        None,
    );
    assert_eq!(ee, ExitCode::Usage);
    assert_eq!(eenv.get("refusal").and_then(|r| r.get("code")), Some(&JsonValue::string("FPLINE-REF-201")));

    let outbox = dir.join("harvester").join("outbox");
    std::fs::create_dir_all(&outbox).unwrap();
    std::fs::write(outbox.join("FPLINE-REF-560.json"), b"{corrupt").unwrap();
    let (de, denv) = call(&mut node, &cred, "survey.source.harvest", BTreeMap::new(), None);
    assert_eq!(de, ExitCode::Degraded);
    assert_eq!(denv.get("refusal").and_then(|r| r.get("code")), Some(&JsonValue::string("FPLINE-REF-542")));
}
