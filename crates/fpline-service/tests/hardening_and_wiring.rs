//! Integration tests verifying daemon hardening, domain wiring, and concurrent outbox protocol:
//! - `page700`/`cos` screen recipe wired to `fpline-cos::Page700Line` + `fpline-money`
//! - `tariff_doc` ingestion + `tariff.search` surviving full `ServiceNode` restart (ledger replay)
//! - `register_certificate` durable persistence in `CELL-DEC` surviving restart
//! - `raw_xbrl` DTD/malformed XML rejection via `fpline-xbrl::xml::parse_xml`
//! - `doctor.run` emitting `CHK-AUTHZ-CATALOG` (18 roles) and all 10 `CELL-*` contexts
//! - `gate.run GATE-RB-05` enforcing explicit `closure_passed` / `closure_forbidden`
//! - Concurrent `HarvesterEngine` with `outbox_mode = true` alongside open `ServiceNode` + drain

#[cfg(feature = "m0")]
#[path = "support/gate_reply.rs"]
mod gate_reply;
#[cfg(feature = "m0")]
mod loopback_policy;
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

fn call_as(
    node: &mut ServiceNode,
    cred: &SessionCredential,
    peer_uid: u32,
    verb: &str,
    args: BTreeMap<String, JsonValue>,
    idem_key: Option<&str>,
) -> (ExitCode, JsonValue) {
    let reply = node.dispatch(ServiceRequest {
        credential: cred.clone(),
        peer_uid,
        audience: "fplined".into(),
        verb: verb.into(),
        args,
        idempotency_key: idem_key.map(ToOwned::to_owned),
    });
    let line = reply.envelope.encode_line().expect("encode envelope");
    let parsed = json::parse(line.trim_ascii_end()).expect("parse envelope");
    (reply.exit, parsed)
}

fn call(
    node: &mut ServiceNode,
    cred: &SessionCredential,
    verb: &str,
    args: BTreeMap<String, JsonValue>,
    idem_key: Option<&str>,
) -> (ExitCode, JsonValue) {
    call_as(node, cred, 1000, verb, args, idem_key)
}

/// Two separate child submissions exercise the real ledger and CAS. These are
/// test inputs to the aggregate, never evidence of Commission workpaper accuracy.
#[cfg(feature = "m0")]
fn register_reviews(node: &mut ServiceNode, cred: &SessionCredential, commit: &str) -> (JsonValue, JsonValue) {
    use fpline_core::hash::hash;
    use fpline_formats::testlog::{Record, Value, encode, encode_sorted_json};
    let (exit, world) = call(node, cred, "world.show", BTreeMap::new(), None);
    assert_eq!(exit, ExitCode::Ok);
    let cut = world.get("anchor").unwrap().clone();
    let mut pins = Vec::new();
    for review in ["nopr", "final"] {
        let key = format!("fpline1:sho.deplocal.1:gate:KA-RB-01:{review}:{commit}:g1");
        let (exit, receipt) = call(node, cred, "gate.register", BTreeMap::from([
            ("gate_id".into(), JsonValue::string("KA-RB-01")),
            ("stage".into(), JsonValue::string(review)),
            ("outcome".into(), JsonValue::string("PASS")),
            ("commit".into(), JsonValue::string(commit)),
            ("subject".into(), JsonValue::string("subject:KA-RB-01/M0")),
            ("anchor".into(), cut.clone()),
        ]), Some(&key));
        assert_eq!(exit, ExitCode::Ok, "{receipt:?}");
        assert_eq!(receipt.get("data").unwrap().get("log_evidence").and_then(JsonValue::as_str),
            Some("unverified_digests"));
        let root = receipt.get("data").unwrap().get("cas_root").unwrap().as_str().unwrap();
        let (_, bytes) = node.cas().get_verified(fpline_core::Digest::parse_hex(root).unwrap()).unwrap();
        assert_eq!(json::parse(&bytes).unwrap().get("stage").unwrap().as_str(), Some(review));
        let id = receipt.get("data").unwrap().get("record_id").unwrap().as_str().unwrap();
        let seq = node.ledger().head(fpline_ledger::ContextId::CellGate).seq;
        pins.push(hash(format!("gtr:{id}:{seq}:{root}").as_bytes()));
    }
    let pin = |bytes: &[u8]| Value::string(format!("blake3:{}", hash(bytes).to_hex()));
    let mut records = Vec::new();
    for (seq, step) in ["run.start", "nopr", "final", "run.end"].into_iter().enumerate() {
        let mut fields: BTreeMap<String, Value> = fpline_formats::testlog::KEYS
            .into_iter().map(|k| (k.to_owned(), Value::Null)).collect();
        let mut inputs = vec![];
        fields.extend([
            ("schema".into(), Value::string("fpline.testlog/1")),
            ("ts".into(), Value::string("2026-12-12T00:00:00.000Z")),
            ("seq".into(), Value::unsigned(seq as u64)),
            ("run_id".into(), Value::string(format!("review.{commit}"))),
            ("bead".into(), Value::string("BD-076")),
            ("step".into(), Value::string(step)),
            ("seed".into(), Value::Object(vec![("kind".into(), Value::string("none")), ("value".into(), Value::Null)])),
            ("verdict".into(), Value::string("PASS")),
            ("decision".into(), Value::string("none")),
            ("cmp".into(), Value::string("none")),
            ("elapsed_ms".into(), Value::unsigned(0)),
        ]);
        let observed = if seq == 0 {
            inputs = vec![
                ("anchor_id".into(), pin(cut.as_str().unwrap().as_bytes())),
                ("commit".into(), pin(commit.as_bytes())),
                ("fixtures".into(), pin(&[pins[0].as_bytes().as_slice(), pins[1].as_bytes()].concat())),
                ("registry".into(), pin(include_bytes!("../../../registries/gates.toml"))),
                ("scope".into(), pin(b"m0")),
                ("stack_lock".into(), pin(include_bytes!("../../../franken-stack.lock"))),
                ("stage".into(), pin(b"M0")),
                ("subject".into(), pin(b"subject:KA-RB-01/M0")),
            ];
            let profile = Value::Object(vec![("t".into(), Value::string("str")), ("v".into(), Value::string("m0"))]);
            vec![("t".into(), Value::string("map")), ("v".into(), Value::Object(vec![("build_profile".into(), profile)]))]
        } else if seq == 3 {
            [("t", "counts"), ("n", "2"), ("pass", "2"), ("fail", "0"), ("not_run", "0")]
                .into_iter().map(|(k, v)| (k.into(), Value::string(v))).collect()
        } else {
            let witness = Value::string(format!("blake3:{}", pins[seq - 1].to_hex()));
            inputs.push(("witness".into(), witness.clone()));
            let value = vec![("t".into(), Value::string("digest")), ("v".into(), witness)];
            let mut expected = value.clone();
            expected.push(("src".into(), Value::string("spec:BD-076")));
            fields.insert("expected".into(), Value::Object(expected));
            fields.insert("cmp".into(), Value::string("eq"));
            fields.insert("gate".into(), Value::string("KA-RB-01"));
            value
        };
        let inputs = Value::Object(inputs);
        fields.insert("inputs_digest".into(), pin(&encode_sorted_json(&inputs).unwrap()));
        fields.insert("inputs".into(), inputs);
        fields.insert("observed".into(), Value::Object(observed));
        records.push(Record::from_fields(fields).unwrap());
    }
    (cut, JsonValue::string(String::from_utf8(encode(&records).unwrap()).unwrap()))
}

#[test]
fn certificate_and_tariff_doc_persist_across_restart_and_doctor_checks_all_contexts() {
    let host = temp_dir("persist_doctor").join("host");
    let dir = host.join("data");
    assert!(!host.exists());
    let mut node =
        ServiceNode::open(ProcessRole::Daemon, &dir, test_world(), [9u8; 32], None).expect("open");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        for path in [&host, &dir, &dir.join("ledger")] {
            let meta = fs::symlink_metadata(path).unwrap();
            assert!(meta.is_dir());
            assert_eq!(meta.permissions().mode() & 0o777, 0o700, "{}", path.display());
        }
    }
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
    loopback_policy::install(&dir, 1_751_328_000, &[("cer.outbox_test", "cer", "http://127.0.0.1:18080/data.csv")]);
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

#[test]
fn wave5_stack_verify_and_survey_raw_register_end_to_end() {
    use fpline_core::hash::sha256_bytes;
    let dir = temp_dir("w5_core");
    let mut node = ServiceNode::open(ProcessRole::Daemon, &dir, test_world(), [0x55; 32], None).expect("open daemon");
    let pub_cred = node.sessions_mut().issue(
        "reader-w5",
        [ServiceRoleCap::PublicRead].into_iter().collect(),
        CallerSurface::InteractiveHuman,
        "fplined",
        1000,
    );
    let harv_cred = node.sessions_mut().issue(
        "harv-w5",
        [ServiceRoleCap::Harvester].into_iter().collect(),
        CallerSurface::InteractiveHuman,
        "fplined",
        1000,
    );

    // stack.verify: happy path, matching digest, mismatch -> 614, malformed -> 201
    let (se, senv) = call(&mut node, &pub_cred, "stack.verify", BTreeMap::new(), None);
    assert_eq!(se, ExitCode::Ok, "stack.verify failed: {senv:?}");
    let lock_dig = senv.get("data").and_then(|d| d.get("stack_lock_digest")).and_then(JsonValue::as_str).unwrap().to_owned();
    assert_eq!(senv.get("data").and_then(|d| d.get("verified")), Some(&JsonValue::Bool(true)));
    let (se_ok, _) = call(&mut node, &pub_cred, "stack.verify", BTreeMap::from([("expected_digest".into(), JsonValue::string(&lock_dig))]), None);
    assert_eq!(se_ok, ExitCode::Ok);
    let (se_bad, senv_bad) = call(&mut node, &pub_cred, "stack.verify", BTreeMap::from([("expected_digest".into(), JsonValue::string("11".repeat(32)))]), None);
    assert_eq!(se_bad, ExitCode::Authorization);
    assert_eq!(senv_bad.get("refusal").and_then(|r| r.get("code")), Some(&JsonValue::string("FPLINE-REF-614")));
    let (se_mal, senv_mal) = call(&mut node, &pub_cred, "stack.verify", BTreeMap::from([("expected_digest".into(), JsonValue::string("not-hex"))]), None);
    assert_eq!(se_mal, ExitCode::Usage);
    assert_eq!(senv_mal.get("refusal").and_then(|r| r.get("code")), Some(&JsonValue::string("FPLINE-REF-201")));

    // survey.raw.register: non-Harvester -> 306, terms_resolved=false -> 340, EBB (case/prefix) -> 340, robots -> 341
    let base_raw = || BTreeMap::from([
        ("source_key".into(), JsonValue::string("cer.throughput")),
        ("locator".into(), JsonValue::string("https://example.invalid/cer.csv")),
        ("terms_resolved".into(), JsonValue::Bool(true)),
        ("raw_text".into(), JsonValue::string("date,vol\n2026-01,42")),
    ]);
    let (re_role, _) = call(&mut node, &pub_cred, "survey.raw.register", base_raw(), None);
    assert_eq!(re_role, ExitCode::Authorization);

    let mut no_terms = base_raw();
    no_terms.insert("terms_resolved".into(), JsonValue::Bool(false));
    let (_, env_nt) = call(&mut node, &harv_cred, "survey.raw.register", no_terms, Some("fpline1:sho.deplocal.1:raw:cer:noterms:202601:g0"));
    assert_eq!(env_nt.get("refusal").and_then(|r| r.get("code")), Some(&JsonValue::string("FPLINE-REF-340")));

    // Wave-6 A-#6, #10, #11: missing key -> 201, wrong family -> 201, bad host_class -> 201, "+a+b" raw_hex -> 201!
    let (mk_e, mk_env) = call(&mut node, &harv_cred, "survey.raw.register", base_raw(), None);
    assert_eq!(mk_e, ExitCode::Usage);
    assert_eq!(mk_env.get("refusal").and_then(|r| r.get("code")), Some(&JsonValue::string("FPLINE-REF-201")));
    let (wf_e, wf_env) = call(&mut node, &harv_cred, "survey.raw.register", base_raw(), Some("fpline1:sho.deplocal.1:gate:cer:wrongfam:202601:g0"));
    assert_eq!(wf_e, ExitCode::Usage);
    assert_eq!(wf_env.get("refusal").and_then(|r| r.get("code")), Some(&JsonValue::string("FPLINE-REF-201")));
    let mut bad_hc = base_raw();
    bad_hc.insert("host_class".into(), JsonValue::string("bogus_host"));
    let (hc_e, hc_env) = call(&mut node, &harv_cred, "survey.raw.register", bad_hc, Some("fpline1:sho.deplocal.1:raw:cer:badhc:202601:g0"));
    assert_eq!(hc_e, ExitCode::Usage);
    assert_eq!(hc_env.get("refusal").and_then(|r| r.get("code")), Some(&JsonValue::string("FPLINE-REF-201")));
    let mut plus_hex = base_raw();
    plus_hex.remove("raw_text");
    plus_hex.insert("raw_hex".into(), JsonValue::string("+a+b"));
    let (ph_e, ph_env) = call(&mut node, &harv_cred, "survey.raw.register", plus_hex, Some("fpline1:sho.deplocal.1:raw:cer:plushex:202601:g0"));
    assert_eq!(ph_e, ExitCode::Usage);
    assert_eq!(ph_env.get("refusal").and_then(|r| r.get("code")), Some(&JsonValue::string("FPLINE-REF-201")));
    let mut ok_hex = base_raw();
    ok_hex.remove("raw_text");
    ok_hex.insert("raw_hex".into(), JsonValue::string("deadbeef"));
    let (oh_e, _) = call(&mut node, &harv_cred, "survey.raw.register", ok_hex, Some("fpline1:sho.deplocal.1:raw:cer:okhex:202601:g0"));
    assert_eq!(oh_e, ExitCode::Ok);

    let mut ebb_cls = base_raw();
    ebb_cls.insert("host_class".into(), JsonValue::string(" EBB "));
    let (_, env_ebb) = call(&mut node, &harv_cred, "survey.raw.register", ebb_cls, Some("fpline1:sho.deplocal.1:raw:cer:ebbcls:202601:g0"));
    assert_eq!(env_ebb.get("refusal").and_then(|r| r.get("code")), Some(&JsonValue::string("FPLINE-REF-340")));

    let mut ebb_src = base_raw();
    ebb_src.insert("source_key".into(), JsonValue::string("ebb.alliance"));
    let (_, env_ebbs) = call(&mut node, &harv_cred, "survey.raw.register", ebb_src, Some("fpline1:sho.deplocal.1:raw:cer:ebbsrc:202601:g0"));
    assert_eq!(env_ebbs.get("refusal").and_then(|r| r.get("code")), Some(&JsonValue::string("FPLINE-REF-340")));

    let mut rob = base_raw();
    rob.insert("robots_disallowed".into(), JsonValue::Bool(true));
    let (_, env_rob) = call(&mut node, &harv_cred, "survey.raw.register", rob, Some("fpline1:sho.deplocal.1:raw:cer:robots:202601:g0"));
    assert_eq!(env_rob.get("refusal").and_then(|r| r.get("code")), Some(&JsonValue::string("FPLINE-REF-341")));

    // Valid raw_text -> raw_... + exact SHA-256 + idempotent replay + 560 on mutated payload
    let key = "fpline1:sho.deplocal.1:raw:cer:intake:202601:g0";
    let (ok_e, ok_env) = call(&mut node, &harv_cred, "survey.raw.register", base_raw(), Some(key));
    assert_eq!(ok_e, ExitCode::Ok, "survey.raw.register failed: {ok_env:?}");
    let raw_id = ok_env.get("data").and_then(|d| d.get("raw_id")).and_then(JsonValue::as_str).unwrap().to_owned();
    assert!(raw_id.starts_with("raw_"));
    let expected_sha: String = sha256_bytes(b"date,vol\n2026-01,42").iter().map(|b| format!("{b:02x}")).collect();
    assert_eq!(ok_env.get("data").and_then(|d| d.get("raw_sha256")).and_then(JsonValue::as_str), Some(expected_sha.as_str()));

    let (rep_e, rep_env) = call(&mut node, &harv_cred, "survey.raw.register", base_raw(), Some(key));
    assert_eq!(rep_e, ExitCode::Ok);
    assert_eq!(rep_env.get("data").and_then(|d| d.get("already_prepared")), Some(&JsonValue::Bool(true)));
    assert_eq!(rep_env.get("data").and_then(|d| d.get("status_ref")).and_then(JsonValue::as_str), Some(raw_id.as_str()));

    let mut mutated = base_raw();
    mutated.insert("raw_text".into(), JsonValue::string("tampered"));
    let (conf_e, conf_env) = call(&mut node, &harv_cred, "survey.raw.register", mutated, Some(key));
    assert_eq!(conf_e, ExitCode::Conflict);
    assert_eq!(conf_env.get("refusal").and_then(|r| r.get("code")), Some(&JsonValue::string("FPLINE-REF-560")));

    // Gym mode -> 305 WorldMismatch
    let gym_dir = temp_dir("w5_gym_raw");
    let gym_world = WorldId::Sim {
        alias: fpline_core::EpisodeAlias::new("w7kq2ma", [0, 15, 127, 255]).expect("alias"),
    };
    let mut gnode = ServiceNode::open(ProcessRole::Daemon, &gym_dir, gym_world, [0x56; 32], None).expect("open gym");
    let gharv = gnode.sessions_mut().issue("harv-gym", [ServiceRoleCap::Harvester].into_iter().collect(), CallerSurface::InteractiveHuman, "fplined", 1000);
    let (ge, genv) = call(&mut gnode, &gharv, "survey.raw.register", base_raw(), None);
    assert_eq!(ge, ExitCode::Authorization);
    assert_eq!(genv.get("refusal").and_then(|r| r.get("code")), Some(&JsonValue::string("FPLINE-REF-305")));
}

#[cfg(feature = "m0")]
#[test]
fn wave5_sig_verifier_downgrade_closed_pure_fcst_cas_harvester_bindings_and_sys_slot_gate() {
    use fpline_core::hash::{hash, keyed_hash};
    use fpline_forecast::real_lane::CALENDAR_2027_START_UNIX;
    use fpline_forecast::receipt_verify::ReceiptSignatureVerifier;
    use fpline_harvest::governor::{HostClass, HostConfig};
    use fpline_service::{HarvestItemOutcome, HarvestTransport, HarvestWorkItem, HarvesterConfig, HarvesterEngine, TransportResponse};
    use std::sync::Arc;

    struct HmacVerifier([u8; 32]);
    impl ReceiptSignatureVerifier for HmacVerifier {
        fn verify_signature(&self, _authority: &str, _anchor: fpline_core::Digest, payload: &[u8], sig: &[u8]) -> Result<(), &'static str> {
            if sig == keyed_hash(&self.0, payload).as_bytes() { Ok(()) } else { Err("bad sig") }
        }
    }

    let dir = temp_dir("w5_m0");
    let mut node = ServiceNode::open(ProcessRole::Daemon, &dir, test_world(), [0x55; 32], None).expect("open daemon");
    let cred = node.sessions_mut().issue("op-w5", all_roles(), CallerSurface::InteractiveHuman, "fplined", 1000);
    let key = *hash(b"w5-verifier-key").as_bytes();
    node.set_receipt_signature_verifier(Some(Arc::new(HmacVerifier(key))));

    // 1. HIGH bypass closed: with verifier installed, strict_receipt=false + legacy substring proof MUST refuse 608!
    let (re, renv) = call(
        &mut node, &cred, "forecast.register",
        BTreeMap::from([
            ("question_id".into(), JsonValue::string("Q-W5-BYPASS")),
            ("respondent_id".into(), JsonValue::string("C000118")),
            ("law_kind".into(), JsonValue::string("bernoulli")),
            ("event".into(), JsonValue::string("ev_bp")),
            ("probability".into(), JsonValue::string("0.60")),
            ("target_start_unix_secs".into(), JsonValue::unsigned(CALENDAR_2027_START_UNIX as u64)),
        ]),
        None,
    );
    assert_eq!(re, ExitCode::Ok);
    let reg_id = renv.get("data").and_then(|d| d.get("registration_id")).and_then(JsonValue::as_str).unwrap().to_owned();
    let cmt_hex = renv.get("data").and_then(|d| d.get("commitment_digest")).and_then(JsonValue::as_str).unwrap().to_owned();
    let legacy_proof_hex: String = cmt_hex.as_bytes().iter().map(|b| format!("{b:02x}")).collect();
    let anchor = hash(b"w5-trust-anchor");
    let (be, benv) = call(
        &mut node, &cred, "forecast.resolve",
        BTreeMap::from([
            ("registration_id".into(), JsonValue::string(&reg_id)),
            ("receipt_kind".into(), JsonValue::string("transparency_log")),
            ("log_id".into(), JsonValue::string("log.w5")),
            ("checkpoint_index".into(), JsonValue::unsigned(0)),
            ("receipt_unix_secs".into(), JsonValue::unsigned((CALENDAR_2027_START_UNIX - 300) as u64)),
            ("disclosure_unix_secs".into(), JsonValue::unsigned((CALENDAR_2027_START_UNIX + 60) as u64)),
            ("trust_anchor_digest".into(), JsonValue::string(anchor.to_hex())),
            ("proof_hex".into(), JsonValue::string(&legacy_proof_hex)),
            ("receipt_token_digest".into(), JsonValue::string(hash(cmt_hex.as_bytes()).to_hex())),
            ("observation_source_digest".into(), JsonValue::string(hash(b"obs-w5").to_hex())),
            ("outcome_occurred".into(), JsonValue::Bool(true)),
            ("strict_receipt".into(), JsonValue::Bool(false)),
        ]),
        None,
    );
    assert_eq!(be, ExitCode::Authorization, "legacy proof with verifier installed must fail: {benv:?}");
    assert_eq!(benv.get("refusal").and_then(|r| r.get("code")), Some(&JsonValue::string("FPLINE-REF-608")));
    let bwhy = benv.get("refusal").and_then(|r| r.get("why")).and_then(JsonValue::as_str).unwrap_or("");
    assert!(!bwhy.contains("checkpoint_index"), "step 1 failed on wrong check: {bwhy}");

    // 2. forecast.resolve CAS payload must NOT contain `_idem_*`, while CELL-FCST delta carries `_idem_outcome`.
    node.set_receipt_signature_verifier(None);
    let idem_fc = "fpline1:sho.deplocal.1:fc:C000118:resolve:w5_pure:g0";
    let (fe, fenv) = call(
        &mut node, &cred, "forecast.resolve",
        BTreeMap::from([
            ("registration_id".into(), JsonValue::string(&reg_id)),
            ("receipt_kind".into(), JsonValue::string("transparency_log")),
            ("log_id".into(), JsonValue::string("log.w5")),
            ("checkpoint_index".into(), JsonValue::unsigned(0)),
            ("receipt_unix_secs".into(), JsonValue::unsigned((CALENDAR_2027_START_UNIX - 300) as u64)),
            ("disclosure_unix_secs".into(), JsonValue::unsigned((CALENDAR_2027_START_UNIX + 60) as u64)),
            ("trust_anchor_digest".into(), JsonValue::string(anchor.to_hex())),
            ("proof_hex".into(), JsonValue::string(&legacy_proof_hex)),
            ("receipt_token_digest".into(), JsonValue::string(hash(cmt_hex.as_bytes()).to_hex())),
            ("observation_source_digest".into(), JsonValue::string(hash(b"obs-w5").to_hex())),
            ("outcome_occurred".into(), JsonValue::Bool(true)),
            ("strict_receipt".into(), JsonValue::Bool(false)),
        ]),
        Some(idem_fc),
    );
    assert_eq!(fe, ExitCode::Ok, "forecast.resolve failed: {fenv:?}");
    let last_fc = node.ledger().batches_for(ContextId::CellFcst).into_iter().last().expect("fcst batch");
    let fc_cas = last_fc.deltas[0].cas_root.expect("fcst cas_root");
    let (_, cas_bytes) = node.cas().get_verified(fc_cas).expect("verified cas");
    let cas_text = String::from_utf8_lossy(&cas_bytes);
    assert!(!cas_text.contains("_idem_"), "forecast.resolve CAS polluted with _idem_*: {cas_text}");
    let delta_text = String::from_utf8_lossy(&last_fc.deltas[0].payload);
    assert!(delta_text.contains("_idem_outcome"), "CELL-FCST delta missing _idem_outcome: {delta_text}");

    // 3. Harvester per-request checksummed bindings across direct -> outbox switch + malformed Retry-After does not wedge feed.
    struct BadRetryTransport;
    impl HarvestTransport for BadRetryTransport {
        fn get(&self, _endpoint: &str, _ua: &str, _max: usize) -> Result<TransportResponse, String> {
            Ok(TransportResponse {
                status: 200,
                headers: vec![("Retry-After".into(), "totally-not-a-date-or-seconds".into())],
                body: b"csv,ok\n1,2\n".to_vec(),
                transfer_complete: true,
            })
        }
    }
    let hdir = temp_dir("w5_harv");
    let host = HostConfig { host: "127.0.0.1".into(), class: HostClass::FederalBulk, initial_backoff_seconds: 1, maximum_backoff_seconds: 10 };
    let mut cfg = HarvesterConfig::new(hdir.clone());
    cfg.allow_loopback = true;
    cfg.outbox_mode = false;
    let mut h1 = HarvesterEngine::open(cfg.clone(), vec![host.clone()], 1_751_328_000).expect("open direct harvester");
    let mk_item = |id: &str| HarvestWorkItem {
        request_id: id.into(),
        source_key: "cer.w5".into(),
        feed: "cer".into(),
        endpoint: "http://127.0.0.1:18081/w5.csv".into(),
        host_class: HostClass::FederalBulk,
        requires_api_key: false,
        terms_resolved: true,
        terms_reviewed_at_unix: 1_751_327_000,
        robots_disallowed: false,
        expected_format: "csv".into(),
    };
    loopback_policy::install(&hdir, 1_751_327_000, &[("cer.w5", "cer", "http://127.0.0.1:18081/w5.csv")]);
    let r1 = h1.execute_batch(&[mk_item("req_w5_1")], &BadRetryTransport, 1_751_328_000).expect("batch 1");
    assert!(matches!(r1.items[0], HarvestItemOutcome::Stored { .. }), "r1={r1:?}");
    let r2 = h1.execute_batch(&[mk_item("req_w5_2")], &BadRetryTransport, 1_751_328_005).expect("batch 2 not wedged");
    assert!(matches!(r2.items[0], HarvestItemOutcome::Stored { .. }), "malformed Retry-After wedged feed: {r2:?}");
    assert!(hdir.join("harvester").join("bindings").is_dir());
    drop(h1);
    cfg.outbox_mode = true;
    let mut h2 = HarvesterEngine::open(cfg, vec![host], 1_751_328_010).expect("open outbox harvester");
    let r_rep = h2.execute_batch(&[mk_item("req_w5_1")], &BadRetryTransport, 1_751_328_010).expect("replay across mode switch");
    assert!(matches!(r_rep.items[0], HarvestItemOutcome::AlreadyCompleted { .. }), "expected AlreadyCompleted: {r_rep:?}");

    // 4. BD-087 survey.slot.register + GATE-SYS-01/M0/coverage end-to-end (incl. restart supersession & blinding).
    let w_dig = hash(b"bcv-win-1").to_hex();
    let nbpl_ev = JsonValue::Object(BTreeMap::from([
        ("kind".into(), JsonValue::string("gas_boundary_rule1")),
        ("bcv_id".into(), JsonValue::string("bcv_nbpl")),
        ("min_quarter_bps".into(), JsonValue::unsigned(7200)),
        ("b7_reference_min_bps".into(), JsonValue::unsigned(7200)),
        ("windows".into(), JsonValue::Array(vec![
            JsonValue::Object(BTreeMap::from([("label".into(), JsonValue::string("2025-FY")), ("kind".into(), JsonValue::string("annual")), ("coverage_bps".into(), JsonValue::unsigned(8100)), ("receipt_digest".into(), JsonValue::string(&w_dig))])),
            JsonValue::Object(BTreeMap::from([("label".into(), JsonValue::string("2025-Q3")), ("kind".into(), JsonValue::string("quarterly")), ("coverage_bps".into(), JsonValue::unsigned(7200)), ("receipt_digest".into(), JsonValue::string(&w_dig))])),
        ])),
    ]));
    let (ne, nenv) = call(&mut node, &cred, "survey.slot.register", BTreeMap::from([
        ("slot_key".into(), JsonValue::string("DEMOTED-NBPL")),
        ("slot".into(), JsonValue::string("SYS-GAS-1")),
        ("version".into(), JsonValue::unsigned(1)),
        ("slot_state".into(), JsonValue::string("active")),
        ("internal_name".into(), JsonValue::string("Northern Border Pipeline")),
        ("internal_cids".into(), JsonValue::Array(vec![JsonValue::string("C000999")])),
        ("decision_class".into(), JsonValue::string("D-14")),
        ("evidence".into(), nbpl_ev),
    ]), Some("fpline1:sho.deplocal.1:sys:DEMOTED-NBPL:register:v1:g0"));
    assert_eq!(ne, ExitCode::DomainLaw);
    assert_eq!(nenv.get("refusal").and_then(|r| r.get("code")), Some(&JsonValue::string("FPLINE-REF-254")));
    let nmsg = nenv.get("refusal").and_then(|r| r.get("why")).and_then(JsonValue::as_str).unwrap_or("");
    assert!(nmsg.contains("2025-Q3"), "254 refusal must name failing window: {nmsg}");

    let gas1_ev = |min_q: u64, b7_ref: u64| JsonValue::Object(BTreeMap::from([
        ("kind".into(), JsonValue::string("gas_boundary_rule1")),
        ("bcv_id".into(), JsonValue::string("bcv_alliance_1")),
        ("min_quarter_bps".into(), JsonValue::unsigned(min_q)),
        ("b7_reference_min_bps".into(), JsonValue::unsigned(b7_ref)),
        ("windows".into(), JsonValue::Array(vec![
            JsonValue::Object(BTreeMap::from([("label".into(), JsonValue::string("2025-FY")), ("kind".into(), JsonValue::string("annual")), ("coverage_bps".into(), JsonValue::unsigned(8900)), ("receipt_digest".into(), JsonValue::string(&w_dig))])),
            JsonValue::Object(BTreeMap::from([("label".into(), JsonValue::string("2025-Q1")), ("kind".into(), JsonValue::string("quarterly")), ("coverage_bps".into(), JsonValue::unsigned(min_q)), ("receipt_digest".into(), JsonValue::string(&w_dig))])),
        ])),
    ]));
    let slot_v1_args = BTreeMap::from([
        ("slot_key".into(), JsonValue::string("SYS-GAS-1")),
        ("slot".into(), JsonValue::string("SYS-GAS-1")),
        ("version".into(), JsonValue::unsigned(1)),
        ("slot_state".into(), JsonValue::string("active")),
        ("internal_name".into(), JsonValue::string("Alliance Pipeline L.P.")),
        ("internal_cids".into(), JsonValue::Array(vec![JsonValue::string("C000118")])),
        ("decision_class".into(), JsonValue::string("D-14")),
        ("evidence".into(), gas1_ev(8757, 8757)),
    ]);
    let (v1e, v1env) = call(&mut node, &cred, "survey.slot.register", slot_v1_args.clone(), Some("fpline1:sho.deplocal.1:sys:SYS-GAS-1:register:v1:g0"));
    assert_eq!(v1e, ExitCode::Ok, "SYS-GAS-1 v1 failed: {v1env:?}");
    let v1_id = v1env.get("data").and_then(|d| d.get("record_id")).and_then(JsonValue::as_str).unwrap().to_owned();
    let v1_pub_id = v1env.get("data").and_then(|d| d.get("public_record_id")).and_then(JsonValue::as_str).unwrap().to_owned();
    assert!(v1_id.starts_with("sys_") && v1_pub_id.starts_with("sys_") && v1_id != v1_pub_id);
    let pub_json = String::from_utf8_lossy(&json::encode(v1env.get("data").unwrap().get("public_summary").unwrap()).unwrap()).into_owned();
    assert!(!pub_json.contains("Alliance") && !pub_json.contains("C000118") && !pub_json.contains(&v1_id), "public_summary leaked private info: {pub_json}");

    // Wave-6 A-#6: missing idempotency key or wrong key family on survey.slot.register -> 201!
    let (smk_e, smk_env) = call(&mut node, &cred, "survey.slot.register", slot_v1_args.clone(), None);
    assert_eq!(smk_e, ExitCode::Usage);
    assert_eq!(smk_env.get("refusal").and_then(|r| r.get("code")), Some(&JsonValue::string("FPLINE-REF-201")));
    let (swf_e, swf_env) = call(&mut node, &cred, "survey.slot.register", slot_v1_args.clone(), Some("fpline1:sho.deplocal.1:gate:SYS-GAS-1:register:v1:g0"));
    assert_eq!(swf_e, ExitCode::Usage);
    assert_eq!(swf_env.get("refusal").and_then(|r| r.get("code")), Some(&JsonValue::string("FPLINE-REF-201")));

    // In-place v1 edit under a distinct canonical idem key -> 108 EditNotSupersede
    let (ede, edenv) = call(&mut node, &cred, "survey.slot.register", slot_v1_args, Some("fpline1:sho.deplocal.1:sys:SYS-GAS-1:edit:v1:g0"));
    assert_eq!(ede, ExitCode::DomainLaw);
    assert_eq!(edenv.get("refusal").and_then(|r| r.get("code")), Some(&JsonValue::string("FPLINE-REF-108")));

    // Restart daemon and supersede v1 -> v2
    drop(node);
    let mut node2 = ServiceNode::open(ProcessRole::Daemon, &dir, test_world(), [0x55; 32], None).expect("reopen daemon");
    let cred2 = node2.sessions_mut().issue("op-w5-2", all_roles(), CallerSurface::InteractiveHuman, "fplined", 1000);
    let (v2e, v2env) = call(&mut node2, &cred2, "survey.slot.register", BTreeMap::from([
        ("slot_key".into(), JsonValue::string("SYS-GAS-1")),
        ("slot".into(), JsonValue::string("SYS-GAS-1")),
        ("version".into(), JsonValue::unsigned(2)),
        ("supersedes".into(), JsonValue::string(&v1_id)),
        ("slot_state".into(), JsonValue::string("active")),
        ("internal_name".into(), JsonValue::string("Alliance Pipeline L.P.")),
        ("internal_cids".into(), JsonValue::Array(vec![JsonValue::string("C000118")])),
        ("decision_class".into(), JsonValue::string("D-14")),
        ("evidence".into(), gas1_ev(8762, 8757)),
    ]), Some("fpline1:sho.deplocal.1:sys:SYS-GAS-1:register:v2:g0"));
    assert_eq!(v2e, ExitCode::Ok, "SYS-GAS-1 v2 after restart failed: {v2env:?}");
    let v2_id = v2env.get("data").and_then(|d| d.get("record_id")).and_then(JsonValue::as_str).unwrap().to_owned();
    let v2_cut = v2env.get("data").and_then(|d| d.get("cut_anchor_id")).and_then(JsonValue::as_str).unwrap().to_owned();

    // GATE-SYS-01: bare (includes_bd059_witness=false) -> 561; stale v1 -> 561; valid v2 <= 10 bps -> pass; > 10 bps -> requires_supersession
    let wit_dig = hash(b"bd059-witness").to_hex();
    let (g_bare, g_bare_env) = call(&mut node2, &cred2, "gate.run", BTreeMap::from([
        ("gate_id".into(), JsonValue::string("GATE-SYS-01")),
        ("slot_key".into(), JsonValue::string("SYS-GAS-1")),
        ("bound_slot_record_id".into(), JsonValue::string(&v2_id)),
        ("bound_slot_version".into(), JsonValue::unsigned(2)),
        ("cut_anchor_id".into(), JsonValue::string(&v2_cut)),
        ("bcv_id".into(), JsonValue::string("bcv_alliance_1")),
        ("observed_min_quarter_bps".into(), JsonValue::unsigned(8762)),
        ("b7_reference_min_bps".into(), JsonValue::unsigned(8757)),
        ("includes_bd059_witness".into(), JsonValue::Bool(false)),
        ("witness_digest".into(), JsonValue::string(&wit_dig)),
    ]), None);
    assert_eq!(g_bare, ExitCode::Conflict);
    assert_eq!(g_bare_env.get("refusal").and_then(|r| r.get("code")), Some(&JsonValue::string("FPLINE-REF-561")));

    let (g_stale, g_stale_env) = call(&mut node2, &cred2, "gate.run", BTreeMap::from([
        ("gate_id".into(), JsonValue::string("GATE-SYS-01")),
        ("slot_key".into(), JsonValue::string("SYS-GAS-1")),
        ("bound_slot_record_id".into(), JsonValue::string(&v1_id)),
        ("bound_slot_version".into(), JsonValue::unsigned(1)),
        ("cut_anchor_id".into(), JsonValue::string(&v2_cut)),
        ("bcv_id".into(), JsonValue::string("bcv_alliance_1")),
        ("observed_min_quarter_bps".into(), JsonValue::unsigned(8757)),
        ("b7_reference_min_bps".into(), JsonValue::unsigned(8757)),
        ("includes_bd059_witness".into(), JsonValue::Bool(true)),
        ("witness_digest".into(), JsonValue::string(&wit_dig)),
    ]), None);
    assert_eq!(g_stale, ExitCode::Conflict);
    assert_eq!(g_stale_env.get("refusal").and_then(|r| r.get("code")), Some(&JsonValue::string("FPLINE-REF-561")));

    let (g_ok, g_ok_env) = call(&mut node2, &cred2, "gate.run", BTreeMap::from([
        ("gate_id".into(), JsonValue::string("GATE-SYS-01")),
        ("slot_key".into(), JsonValue::string("SYS-GAS-1")),
        ("bound_slot_record_id".into(), JsonValue::string(&v2_id)),
        ("bound_slot_version".into(), JsonValue::unsigned(2)),
        ("cut_anchor_id".into(), JsonValue::string(&v2_cut)),
        ("bcv_id".into(), JsonValue::string("bcv_alliance_1")),
        ("observed_min_quarter_bps".into(), JsonValue::unsigned(8762)),
        ("b7_reference_min_bps".into(), JsonValue::unsigned(8757)),
        ("includes_bd059_witness".into(), JsonValue::Bool(true)),
        ("witness_digest".into(), JsonValue::string(&wit_dig)),
    ]), None);
    assert_eq!(g_ok, ExitCode::Ok, "GATE-SYS-01 failed: {g_ok_env:?}");
    assert_eq!(g_ok_env.get("data").and_then(|d| d.get("passed")), Some(&JsonValue::Bool(true)));
    assert_eq!(g_ok_env.get("data").and_then(|d| d.get("cell_gate_unchanged")), Some(&JsonValue::Bool(true)));
    assert_eq!(g_ok_env.get("data").and_then(|d| d.get("discrepancy_bps")), Some(&JsonValue::unsigned(5)));
    gate_reply::check(g_ok_env.get("data").unwrap());

    let (g_drift, g_drift_env) = call(&mut node2, &cred2, "gate.run", BTreeMap::from([
        ("gate_id".into(), JsonValue::string("GATE-SYS-01")),
        ("slot_key".into(), JsonValue::string("SYS-GAS-1")),
        ("bound_slot_record_id".into(), JsonValue::string(&v2_id)),
        ("bound_slot_version".into(), JsonValue::unsigned(2)),
        ("cut_anchor_id".into(), JsonValue::string(&v2_cut)),
        ("bcv_id".into(), JsonValue::string("bcv_alliance_1")),
        ("observed_min_quarter_bps".into(), JsonValue::unsigned(8775)),
        ("b7_reference_min_bps".into(), JsonValue::unsigned(8757)),
        ("includes_bd059_witness".into(), JsonValue::Bool(true)),
        ("witness_digest".into(), JsonValue::string(&wit_dig)),
    ]), None);
    assert_eq!(g_drift, ExitCode::Ok);
    assert_eq!(g_drift_env.get("data").and_then(|d| d.get("passed")), Some(&JsonValue::Bool(false)));
    assert_eq!(g_drift_env.get("data").and_then(|d| d.get("requires_supersession")), Some(&JsonValue::Bool(true)));

    // Wave-6 A-HIGH #2: PublicRead-only credential MUST receive 306 RoleNotHeld on gate.run GATE-SYS-01 (closes lane-blinding oracle),
    // and unknown cut_anchor_id MUST receive 561 StaleAnchor!
    let pub_only = node2.sessions_mut().issue("pub-w6", [ServiceRoleCap::PublicRead].into_iter().collect(), CallerSurface::InteractiveHuman, "fplined", 1000);
    let (g_pub, g_pub_env) = call(&mut node2, &pub_only, "gate.run", BTreeMap::from([
        ("gate_id".into(), JsonValue::string("GATE-SYS-01")),
        ("slot_key".into(), JsonValue::string("SYS-GAS-1")),
        ("bound_slot_record_id".into(), JsonValue::string(&v2_id)),
        ("bound_slot_version".into(), JsonValue::unsigned(2)),
        ("cut_anchor_id".into(), JsonValue::string(&v2_cut)),
        ("bcv_id".into(), JsonValue::string("bcv_alliance_1")),
        ("observed_min_quarter_bps".into(), JsonValue::unsigned(8762)),
        ("b7_reference_min_bps".into(), JsonValue::unsigned(8757)),
        ("includes_bd059_witness".into(), JsonValue::Bool(true)),
        ("witness_digest".into(), JsonValue::string(&wit_dig)),
    ]), None);
    assert_eq!(g_pub, ExitCode::Authorization);
    assert_eq!(g_pub_env.get("refusal").and_then(|r| r.get("code")), Some(&JsonValue::string("FPLINE-REF-306")));

    let (g_unk, g_unk_env) = call(&mut node2, &cred2, "gate.run", BTreeMap::from([
        ("gate_id".into(), JsonValue::string("GATE-SYS-01")),
        ("slot_key".into(), JsonValue::string("SYS-GAS-1")),
        ("bound_slot_record_id".into(), JsonValue::string(&v2_id)),
        ("bound_slot_version".into(), JsonValue::unsigned(2)),
        ("cut_anchor_id".into(), JsonValue::string("anc_9999999999999999")),
        ("bcv_id".into(), JsonValue::string("bcv_alliance_1")),
        ("observed_min_quarter_bps".into(), JsonValue::unsigned(8762)),
        ("b7_reference_min_bps".into(), JsonValue::unsigned(8757)),
        ("includes_bd059_witness".into(), JsonValue::Bool(true)),
        ("witness_digest".into(), JsonValue::string(&wit_dig)),
    ]), None);
    assert_eq!(g_unk, ExitCode::Conflict);
    assert_eq!(g_unk_env.get("refusal").and_then(|r| r.get("code")), Some(&JsonValue::string("FPLINE-REF-561")));

    // Wave-6 A-#6: survey.slot.register rejects non-existent explicit cut_anchor_id with 561 StaleAnchor!
    let (s_unk, s_unk_env) = call(&mut node2, &cred2, "survey.slot.register", BTreeMap::from([
        ("slot_key".into(), JsonValue::string("SYS-GAS-1")),
        ("slot".into(), JsonValue::string("SYS-GAS-1")),
        ("version".into(), JsonValue::unsigned(3)),
        ("supersedes".into(), JsonValue::string(&v2_id)),
        ("slot_state".into(), JsonValue::string("active")),
        ("internal_name".into(), JsonValue::string("Alliance Pipeline L.P.")),
        ("decision_class".into(), JsonValue::string("D-14")),
        ("cut_anchor_id".into(), JsonValue::string("anc_9999999999999999")),
        ("evidence".into(), gas1_ev(8762, 8757)),
    ]), Some("fpline1:sho.deplocal.1:sys:SYS-GAS-1:register:v3:g0"));
    assert_eq!(s_unk, ExitCode::Conflict);
    assert_eq!(s_unk_env.get("refusal").and_then(|r| r.get("code")), Some(&JsonValue::string("FPLINE-REF-561")));

    // Gym mode -> 305 WorldMismatch on survey.slot.register
    let gym_dir = temp_dir("w5_gym_slot");
    let gym_world = WorldId::Sim {
        alias: fpline_core::EpisodeAlias::new("w7kq2ma", [1, 2, 3, 4]).expect("alias"),
    };
    let mut gnode = ServiceNode::open(ProcessRole::Daemon, &gym_dir, gym_world, [0x56; 32], None).expect("open gym");
    let gowner = gnode.sessions_mut().issue("own-gym", [ServiceRoleCap::Owner].into_iter().collect(), CallerSurface::InteractiveHuman, "fplined", 1000);
    let (gse, gsenv) = call(&mut gnode, &gowner, "survey.slot.register", BTreeMap::new(), None);
    assert_eq!(gse, ExitCode::Authorization);
    assert_eq!(gsenv.get("refusal").and_then(|r| r.get("code")), Some(&JsonValue::string("FPLINE-REF-305")));
}

#[test]
fn gasday_reference_cycles_retain_civil_deadlines_and_separate_obligation_clocks() {
    let dir = temp_dir("bd016_clock");
    let mut node = ServiceNode::open(ProcessRole::Daemon, &dir, test_world(), [0x66; 32], None).unwrap();
    let cred = node.sessions_mut().issue("clock-reader", BTreeSet::from([ServiceRoleCap::PublicRead]),
        CallerSurface::InteractiveHuman, "fplined", 1000);
    let before = node.ledger().all_heads();
    let request = |date: &str, cycle: &str| BTreeMap::from([
        ("date".into(), JsonValue::string(date)),
        ("calendar".into(), JsonValue::string("CAL-NAESB-CCT")),
        ("cycle".into(), JsonValue::string(cycle)),
    ]);
    // Independently transcribed UTC seconds for the stipulated July reference table.
    for (cycle, seconds, elapsed, bump) in [
        ("TIM", [1814378400, 1814391000, 1814392800, 1814450400], 0, "none"),
        ("EVE", [1814396400, 1814405400, 1814407200, 1814450400], 0, "allowed"),
        ("ID1", [1814454000, 1814463000, 1814464800, 1814468400], 5, "with_epsq"),
        ("ID2", [1814470200, 1814479200, 1814481000, 1814482800], 9, "with_epsq"),
        ("ID3", [1814486400, 1814495400, 1814497200, 1814497200], 13, "forbidden"),
    ] {
        let reply = node.dispatch(ServiceRequest {
            credential: cred.clone(), peer_uid: 1000, audience: "fplined".into(),
            verb: "time.gasday.show".into(), args: request("2027-07-01", cycle), idempotency_key: None,
        });
        assert_eq!(reply.exit, ExitCode::Ok, "{}", reply.human);
        if cycle == "TIM" {
            assert!(reply.human.contains("2027-06-30T18:00:00Z"));
            assert!(reply.human.contains("2027-07-01T14:00:00Z"));
        }
        let data = reply.envelope.data();
        assert_eq!(data["qualified_tariff"], JsonValue::Bool(false));
        assert_eq!(data["calendar_id"], JsonValue::string("CAL-NAESB-CCT"));
        assert_eq!(data["oac_schedule"].get("vintage_key"), Some(&JsonValue::string(format!("oac:2027-07-01:{cycle}"))));
        assert!(!data.contains_key("nonotice_deadlines"));
        let schedule = &data["cycle_schedule"];
        assert_eq!(schedule.get("cycle"), Some(&JsonValue::string(cycle)));
        assert_eq!(schedule.get("elapsed_hours"), Some(&JsonValue::unsigned(elapsed)));
        assert_eq!(schedule.get("bumping"), Some(&JsonValue::string(bump)));
        assert_eq!(schedule.get("table_digest"), Some(&JsonValue::string(
            "e61a47129ab8daaf28394a211871932604744839e499aac6a13916b26954fb6f")));
        for (key, moment) in ["nominations_unix_secs", "confirmations_unix_secs",
            "scheduled_unix_secs", "flow_start_unix_secs"].into_iter().zip(seconds) {
            assert_eq!(schedule.get(key), Some(&JsonValue::unsigned(moment)), "{cycle} {key}");
        }
    }
    for (date, hours, start, end, cutoff) in [
        ("2027-03-13", 23, 1804950000, 1805032800, 1805214600),
        ("2027-11-06", 25, 1825509600, 1825599600, 1825781400),
    ] {
        let mut args = request(date, "intraday2");
        args.insert("include_nonotice".into(), JsonValue::Bool(true));
        let (exit, env) = call(&mut node, &cred, "time.gasday.show", args, None);
        assert_eq!(exit, ExitCode::Ok, "{env:?}");
        let data = env.get("data").unwrap();
        assert_eq!(data.get("hours"), Some(&JsonValue::unsigned(hours)));
        assert_eq!(data.get("start_unix_secs"), Some(&JsonValue::unsigned(start)));
        assert_eq!(data.get("end_unix_secs"), Some(&JsonValue::unsigned(end)));
        assert_eq!(data.get("cycle_schedule").unwrap().get("elapsed_hours"), Some(&JsonValue::unsigned(9)));
        assert_eq!(data.get("nonotice_deadlines").unwrap().get("estimate_cutoff_exclusive_unix"),
            Some(&JsonValue::unsigned(cutoff)));
    }
    let (exit, env) = call(&mut node, &cred, "time.gasday.show", request("1883-11-18", "ID2"), None);
    assert_eq!(exit, ExitCode::Ok, "{env:?}");
    let data = env.get("data").unwrap();
    assert_eq!(data.get("hours"), Some(&JsonValue::Null));
    assert_eq!(data.get("cycle_schedule").unwrap().get("elapsed_hours"), Some(&JsonValue::Null));
    for (key, value, code) in [
        ("calendar", JsonValue::string("CAL-MISSING"), "FPLINE-REF-184"),
        ("calendar", JsonValue::Bool(true), "FPLINE-REF-201"),
        ("cycle", JsonValue::string("ID4"), "FPLINE-REF-201"),
        ("attach_d_plus_3", JsonValue::Bool(true), "FPLINE-REF-201"),
        ("calendar_json", JsonValue::string("{}"), "FPLINE-REF-201"),
    ] {
        let mut args = request("2027-07-01", "TIM");
        args.insert(key.into(), value);
        let (exit, env) = call(&mut node, &cred, "time.gasday.show", args, None);
        assert_ne!(exit, ExitCode::Ok, "{key}");
        assert_eq!(env.get("refusal").and_then(|r| r.get("code")), Some(&JsonValue::string(code)));
    }
    assert_eq!(node.ledger().all_heads(), before);
}

#[test]
fn wave6_time_units_verbs_real_tzif_and_archive_dest() {
    use fpline_core::hash::hash;
    use fpline_service::daemon::unique_archive_dest;
    use std::ffi::OsStr;

    let dir = temp_dir("w6_core");
    let mut node = ServiceNode::open(ProcessRole::Daemon, &dir, test_world(), [0x66; 32], None).expect("open daemon");
    let pub_cred = node.sessions_mut().issue("pub-w6", [ServiceRoleCap::PublicRead].into_iter().collect(), CallerSurface::InteractiveHuman, "fplined", 1000);

    // 1. Real pinned IANA 2026c TZif digest (no fake static string placeholder!).
    let (se, senv) = call(&mut node, &pub_cred, "stack.verify", BTreeMap::new(), None);
    assert_eq!(se, ExitCode::Ok);
    let tz_hex = senv.get("data").and_then(|d| d.get("tz_snapshot_digest")).and_then(JsonValue::as_str).unwrap();
    assert_eq!(tz_hex.len(), 64);
    assert_ne!(tz_hex, hash(b"fpline.service.tz_snapshot.2026c.v1").to_hex(), "tz_snapshot_digest must use real TZif snapshot");

    // 2. BD-016 time.gasday.show: exact normal (24h), spring-forward (23h on 2026-03-07), fall-back (25h on 2026-10-31).
    let (gn_e, gn_env) = call(&mut node, &pub_cred, "time.gasday.show", BTreeMap::from([("date".into(), JsonValue::string("2026-01-15"))]), None);
    assert_eq!(gn_e, ExitCode::Ok, "{gn_env:?}");
    let gn = gn_env.get("data").unwrap();
    assert_eq!(gn.get("hours"), Some(&JsonValue::Number("24".into())));
    assert_eq!(gn.get("duration_seconds"), Some(&JsonValue::Number("86400".into())));
    assert_eq!(gn.get("is_dst_transition"), Some(&JsonValue::Bool(false)));
    assert_eq!(gn.get("qualified_tariff"), Some(&JsonValue::Bool(false)));
    assert_eq!(gn.get("tz_snapshot_digest").and_then(JsonValue::as_str), Some(tz_hex));

    let (gs_e, gs_env) = call(&mut node, &pub_cred, "time.gasday.show", BTreeMap::from([("date".into(), JsonValue::string("2026-03-07"))]), None);
    assert_eq!(gs_e, ExitCode::Ok, "{gs_env:?}");
    let gs = gs_env.get("data").unwrap();
    assert_eq!(gs.get("hours"), Some(&JsonValue::Number("23".into())));
    assert_eq!(gs.get("start_unix_secs"), Some(&JsonValue::Number("1772895600".into())));
    assert_eq!(gs.get("end_unix_secs"), Some(&JsonValue::Number("1772978400".into())));
    assert_eq!(gs.get("is_dst_transition"), Some(&JsonValue::Bool(true)));

    let (gf_e, gf_env) = call(&mut node, &pub_cred, "time.gasday.show", BTreeMap::from([("date".into(), JsonValue::string("2026-10-31"))]), None);
    assert_eq!(gf_e, ExitCode::Ok, "{gf_env:?}");
    let gf = gf_env.get("data").unwrap();
    assert_eq!(gf.get("hours"), Some(&JsonValue::Number("25".into())));
    assert_eq!(gf.get("start_unix_secs"), Some(&JsonValue::Number("1793455200".into())));
    assert_eq!(gf.get("end_unix_secs"), Some(&JsonValue::Number("1793545200".into())));
    assert_eq!(gf.get("is_dst_transition"), Some(&JsonValue::Bool(true)));

    // Wave-7 A-#5: historical 1883-11-18 Chicago railroad-standard-time transition is non-integral (86964s -> hours: null).
    let (gh_e, gh_env) = call(&mut node, &pub_cred, "time.gasday.show", BTreeMap::from([("date".into(), JsonValue::string("1883-11-18"))]), None);
    assert_eq!(gh_e, ExitCode::Ok, "{gh_env:?}");
    let gh = gh_env.get("data").unwrap();
    assert_eq!(gh.get("duration_seconds"), Some(&JsonValue::Number("86964".into())));
    assert_eq!(gh.get("hours"), Some(&JsonValue::Null));
    assert_eq!(gh.get("is_offset_transition"), Some(&JsonValue::Bool(true)));
    assert_eq!(gh.get("is_dst_transition"), Some(&JsonValue::Bool(false)));

    // Wave-8 S-LOW #9: non-DST whole-hour standard-offset shifts (1936-02-29 CST->EST 23h, 1936-11-14 EST->CST 25h)
    // must report is_offset_transition=true and is_dst_transition=false (using real TZif tt_isdst).
    for (dt_s, exp_h, exp_dur) in [("1936-02-29", "23", "82800"), ("1936-11-14", "25", "90000")] {
        let (ex, env) = call(&mut node, &pub_cred, "time.gasday.show", BTreeMap::from([("date".into(), JsonValue::string(dt_s))]), None);
        assert_eq!(ex, ExitCode::Ok, "{dt_s}: {env:?}");
        let d = env.get("data").unwrap();
        assert_eq!(d.get("hours"), Some(&JsonValue::Number(exp_h.into())));
        assert_eq!(d.get("duration_seconds"), Some(&JsonValue::Number(exp_dur.into())));
        assert_eq!(d.get("is_offset_transition"), Some(&JsonValue::Bool(true)));
        assert_eq!(d.get("is_dst_transition"), Some(&JsonValue::Bool(false)), "{dt_s} is standard-offset shift, not DST");
    }

    let (gz_e, gz_env) = call(&mut node, &pub_cred, "time.gasday.show", BTreeMap::from([("date".into(), JsonValue::string("2026-01-15")), ("zone".into(), JsonValue::string("America/New_York"))]), None);
    assert_eq!(gz_e, ExitCode::DomainLaw);
    assert_eq!(gz_env.get("refusal").and_then(|r| r.get("code")), Some(&JsonValue::string("FPLINE-REF-184")));
    let (gd_e, gd_env) = call(&mut node, &pub_cred, "time.gasday.show", BTreeMap::from([("date".into(), JsonValue::string("2026-02-30"))]), None);
    assert_eq!(gd_e, ExitCode::Usage);
    assert_eq!(gd_env.get("refusal").and_then(|r| r.get("code")), Some(&JsonValue::string("FPLINE-REF-201")));

    // 3. BD-014 units.basis.list
    let (ub_e, ub_env) = call(&mut node, &pub_cred, "units.basis.list", BTreeMap::new(), None);
    assert_eq!(ub_e, ExitCode::Ok);
    let JsonValue::Array(all_u) = ub_env.get("data").unwrap().get("units").unwrap() else { panic!("units array"); };
    let JsonValue::Array(all_c) = ub_env.get("data").unwrap().get("constants").unwrap() else { panic!("constants array"); };
    assert_eq!(all_u.len(), 19);
    assert_eq!(all_c.len(), 18);
    assert!(all_c.iter().any(|c| c.get("id") == Some(&JsonValue::string("CONST-BTU-IT-J"))));
    let (ue_e, ue_env) = call(&mut node, &pub_cred, "units.basis.list", BTreeMap::from([("kind".into(), JsonValue::string("energy"))]), None);
    assert_eq!(ue_e, ExitCode::Ok);
    let JsonValue::Array(en_u) = ue_env.get("data").unwrap().get("units").unwrap() else { panic!("energy units"); };
    assert_eq!(en_u.len(), 3);
    let (uk_e, uk_env) = call(&mut node, &pub_cred, "units.basis.list", BTreeMap::from([("kind".into(), JsonValue::string("bogus"))]), None);
    assert_eq!(uk_e, ExitCode::Usage);
    assert_eq!(uk_env.get("refusal").and_then(|r| r.get("code")), Some(&JsonValue::string("FPLINE-REF-201")));

    // 4. BD-014 units.conversion.run (exact rational arithmetic + 180/181/184 refusals)
    let conv = |n: &mut ServiceNode, v: &str, f: &str, t: &str, sb: Option<bool>| {
        let mut a = BTreeMap::from([("value".into(), JsonValue::string(v)), ("from".into(), JsonValue::string(f)), ("to".into(), JsonValue::string(t))]);
        if let Some(b) = sb { a.insert("same_base".into(), JsonValue::Bool(b)); }
        call(n, &pub_cred, "units.conversion.run", a, None)
    };
    let (ce1, cv1) = conv(&mut node, "1", "Dth", "MMBtu", None);
    let (exit, pressure) = conv(&mut node, "101.325", "kPa", "psia", None);
    assert_eq!(exit, ExitCode::Ok, "{pressure:?}");
    let p = pressure.get("data").unwrap();
    assert_eq!(p.get("result_numerator"), Some(&JsonValue::string("18677382000000")));
    assert_eq!(p.get("result_denominator"), Some(&JsonValue::string("1270920461503")));
    assert_eq!(p.get("exact_decimal"), Some(&JsonValue::Null));
    assert_eq!(p.get("source_scale"), Some(&JsonValue::unsigned(3)));
    assert_eq!(p.get("evidence_cap"), Some(&JsonValue::string("exact_definition")));
    let Some(JsonValue::Array(factors)) = p.get("factors") else { panic!("missing pressure factors") };
    assert_eq!(factors[1].get("source").and_then(|s| s.get("id")), Some(&JsonValue::string("CONST-PSI-PA")));
    for (from, to) in [("psig", "Pa"), ("kPa", "kPag")] {
        let (exit, gauge) = conv(&mut node, "1", from, to, None);
        assert_eq!(exit, ExitCode::DomainLaw);
        assert_eq!(gauge.get("refusal").and_then(|r| r.get("code")), Some(&JsonValue::string("FPLINE-REF-183")));
    }
    assert_eq!(ce1, ExitCode::Ok);
    assert_eq!(cv1.get("data").unwrap().get("exact_decimal"), Some(&JsonValue::string("1")));
    let (ce2, cv2) = conv(&mut node, "1", "Dth", "GJ", None);
    assert_eq!(ce2, ExitCode::Ok);
    assert_eq!(cv2.get("data").unwrap().get("result_numerator"), Some(&JsonValue::string("52752792631")));
    assert_eq!(cv2.get("data").unwrap().get("result_denominator"), Some(&JsonValue::string("50000000000")));
    assert_eq!(cv2.get("data").unwrap().get("exact_decimal"), Some(&JsonValue::string("1.05505585262")));
    let (ce3, cv3) = conv(&mut node, "1", "GJ", "Dth", None);
    assert_eq!(ce3, ExitCode::Ok);
    assert_eq!(cv3.get("data").unwrap().get("exact_decimal"), Some(&JsonValue::Null));
    let (ce4, cv4) = conv(&mut node, "2.5", "h", "s", None);
    assert_eq!(ce4, ExitCode::Ok);
    assert_eq!(cv4.get("data").unwrap().get("exact_decimal"), Some(&JsonValue::string("9000")));
    let (ce_hv, cv_hv) = conv(&mut node, "1", "Mcf", "Dth", None);
    assert_eq!(ce_hv, ExitCode::DomainLaw);
    assert_eq!(cv_hv.get("refusal").and_then(|r| r.get("code")), Some(&JsonValue::string("FPLINE-REF-181")));
    let (ce_kind, cv_kind) = conv(&mut node, "1", "Mcf", "m", None);
    assert_eq!(ce_kind, ExitCode::DomainLaw);
    assert_eq!(cv_kind.get("refusal").and_then(|r| r.get("code")), Some(&JsonValue::string("FPLINE-REF-180")));
    let (ce_sb0, cv_sb0) = conv(&mut node, "1", "Mcf", "10^3m3", None);
    assert_eq!(ce_sb0, ExitCode::DomainLaw);
    assert_eq!(cv_sb0.get("refusal").and_then(|r| r.get("code")), Some(&JsonValue::string("FPLINE-REF-180")));
    let (ce_sb1, cv_sb1) = conv(&mut node, "1", "Mcf", "10^3m3", Some(true));
    assert_eq!(ce_sb1, ExitCode::Ok);
    assert_eq!(cv_sb1.get("data").unwrap().get("exact_decimal"), Some(&JsonValue::string("0.028316846592")));
    assert_eq!(cv_sb1.get("data").unwrap().get("same_base_assumed"), Some(&JsonValue::Bool(true)));
    let (ce_bbl0, cv_bbl0) = conv(&mut node, "1", "bbl", "m3", None);
    assert_eq!(ce_bbl0, ExitCode::DomainLaw);
    assert_eq!(cv_bbl0.get("refusal").and_then(|r| r.get("code")), Some(&JsonValue::string("FPLINE-REF-180")));
    let (ce_bbl1, cv_bbl1) = conv(&mut node, "1", "bbl", "m3", Some(true));
    assert_eq!(ce_bbl1, ExitCode::Ok);
    assert_eq!(cv_bbl1.get("data").unwrap().get("result_numerator"), Some(&JsonValue::string("9936705933")));
    assert_eq!(cv_bbl1.get("data").unwrap().get("result_denominator"), Some(&JsonValue::string("62500000000")));
    assert_eq!(cv_bbl1.get("data").unwrap().get("exact_decimal"), Some(&JsonValue::string("0.158987294928")));
    assert_eq!(cv_bbl1.get("data").unwrap().get("same_base_assumed"), Some(&JsonValue::Bool(true)));
    let (ce_unk, cv_unk) = conv(&mut node, "1", "foo", "m", None);
    assert_eq!(ce_unk, ExitCode::DomainLaw);
    assert_eq!(cv_unk.get("refusal").and_then(|r| r.get("code")), Some(&JsonValue::string("FPLINE-REF-184")));
    // Wave-7 A-#14: Repr::validate rejects non-positive K/Pa and out-of-range fractions [0, 1].
    for (bad_v, bad_u) in [("-1", "K"), ("0", "K"), ("0", "Pa"), ("-10", "Pa"), ("1.5", "fraction"), ("-0.1", "fraction")] {
        let (ex, env) = conv(&mut node, bad_v, bad_u, bad_u, None);
        assert_eq!(ex, ExitCode::Usage, "expected 201 for {bad_v} {bad_u}: {env:?}");
        assert_eq!(env.get("refusal").and_then(|r| r.get("code")), Some(&JsonValue::string("FPLINE-REF-201")));
    }
    // Wave-7 A-#3: split (int_p, rem) prevents spurious u128 overflow in format_terminating_decimal.
    let (ce_big, cv_big) = conv(&mut node, "500000000000000000000000000000001", "mi", "m", None);
    assert_eq!(ce_big, ExitCode::Ok, "{cv_big:?}");
    assert_eq!(
        cv_big.get("data").unwrap().get("exact_decimal"),
        Some(&JsonValue::string("804672000000000000000000000000001609.344"))
    );

    // 5. Wave-6/7 A-#9: unique_archive_dest rejects traversal, trailing '/', '/.', and preserves `.json` on >245-byte collisions.
    let adir = temp_dir("w6_archive");
    for bad_name in ["../escape.json", "receipt.json/", "receipt.json/."] {
        let err_trav = unique_archive_dest(&adir, OsStr::new(bad_name), b"x").unwrap_err();
        assert_eq!(err_trav.kind(), std::io::ErrorKind::InvalidInput, "accepted bad name {bad_name}");
    }
    let long_name = format!("{}.json", "a".repeat(246));
    std::fs::write(adir.join(&long_name), b"orig").expect("seed collision");
    let dest = unique_archive_dest(&adir, OsStr::new(&long_name), b"new").expect("archive dest");
    let fname = dest.file_name().unwrap().to_str().unwrap();
    assert!(fname.len() <= 255, "filename exceeded 255 bytes: {}", fname.len());
    assert!(fname.ends_with(".json"), "extension lost: {fname}");

    // 6. Wave-7 A-#10: IdempotencyTable tracks dirty state and clears on durable persist().
    let idir = temp_dir("w7_idem_dirty");
    let mut itab = fpline_service::idempotency::IdempotencyTable::open(&idir).expect("open idem");
    assert!(!itab.is_dirty());
    itab.record_committed_in_memory(fpline_service::idempotency::StoredIdempotencyRecord {
        key: "k1".into(),
        request_digest: "d1".into(),
        origin_principal: "p1".into(),
        status_ref: "s1".into(),
        outcome_json: "{}".into(),
    });
    assert!(itab.is_dirty());
    itab.persist().expect("persist idem");
    assert!(!itab.is_dirty());

    // 7. Wave-7 A-#2: gate.run --from-record honors --candidate-commit alias -> 614 ReplayMismatch.
    let mut ci_roles = all_roles();
    ci_roles.insert(ServiceRoleCap::CiGateRunner);
    let ci_cred = node.sessions_mut().issue("ci-w7", ci_roles, CallerSurface::InteractiveHuman, "fplined", 1000);
    let (gr_e, gr_env) = call(
        &mut node,
        &ci_cred,
        "gate.register",
        BTreeMap::from([
            ("gate_id".into(), JsonValue::string("KA-RB-03")),
            ("stage".into(), JsonValue::string("M0")),
            ("outcome".into(), JsonValue::string("PASS")),
            ("commit".into(), JsonValue::string("abc1234")),
        ]),
        Some("fpline1:sho.deplocal.1:gate:KA-RB-03:M0:W7:g0"),
    );
    assert_eq!(gr_e, ExitCode::Ok, "{gr_env:?}");
    let gtr_id = gr_env.get("data").unwrap().get("record_id").unwrap().as_str().unwrap().to_owned();
    let (grm_e, grm_env) = call(
        &mut node,
        &ci_cred,
        "gate.run",
        BTreeMap::from([
            ("from_record".into(), JsonValue::string(&gtr_id)),
            ("candidate_commit".into(), JsonValue::string("wrong_sha")),
        ]),
        None,
    );
    assert_eq!(grm_e, ExitCode::Authorization, "{grm_env:?}");
    assert_eq!(grm_env.get("refusal").and_then(|r| r.get("code")), Some(&JsonValue::string("FPLINE-REF-614")));
    // Wave-8 S-MED #3: whitespace-padded claim_kind (" K ") must be refused at gate.register (never commit a 614-poisoned record).
    let (gp_e, gp_env) = call(
        &mut node,
        &ci_cred,
        "gate.register",
        BTreeMap::from([
            ("gate_id".into(), JsonValue::string("KA-RB-03")),
            ("stage".into(), JsonValue::string("M0")),
            ("outcome".into(), JsonValue::string("PASS")),
            ("claim_kind".into(), JsonValue::string(" K ")),
            ("commit".into(), JsonValue::string("abc1234")),
        ]),
        Some("fpline1:sho.deplocal.1:gate:KA-RB-03:M0:W8PAD:g0"),
    );
    assert_eq!(gp_e, ExitCode::Usage, "{gp_env:?}");
    assert_eq!(gp_env.get("refusal").and_then(|r| r.get("code")), Some(&JsonValue::string("FPLINE-REF-201")));

    // 8. Wave-7/8 symlink hardening (S-MED #8): symlink pointing to a VALID exported snapshot.fproj must STILL be rejected
    //    (not warm-loaded!) with projection_warm_status() naming `symlink` and safely rebuilt from ledger.
    #[cfg(unix)]
    {
        let valid_snap_bytes = node.projection().export_verified_snapshot().expect("export valid snapshot");
        drop(node);
        let snap = dir.join("projection").join("snapshot.fproj");
        std::fs::create_dir_all(snap.parent().unwrap()).expect("mkdir projection");
        if snap.exists() {
            std::fs::rename(&snap, dir.join("projection").join("snapshot.fproj.bak")).expect("move snap");
        }
        let ext = dir.join("valid_outside.fproj");
        std::fs::write(&ext, &valid_snap_bytes).expect("write valid external snap");
        std::os::unix::fs::symlink(&ext, &snap).expect("plant snapshot symlink");
        let mut rebuilt = ServiceNode::open(ProcessRole::Daemon, &dir, test_world(), [0x66; 32], None)
            .expect("daemon must reject symlinked valid snapshot and rebuild from ledger");
        assert!(
            rebuilt.projection_warm_status().contains("symlink"),
            "expected symlink reject in warm status, got: {}",
            rebuilt.projection_warm_status()
        );
        let p2 = rebuilt.sessions_mut().issue("op-w7", [ServiceRoleCap::PublicRead, ServiceRoleCap::OperatorRead].into_iter().collect(), CallerSurface::InteractiveHuman, "fplined", 1000);
        let (de, denv) = call(&mut rebuilt, &p2, "doctor.run", BTreeMap::new(), None);
        assert_eq!(de, ExitCode::Ok, "{denv:?}");
    }
}

#[cfg(feature = "m0")]
#[test]
fn wave6_harvester_bindings_and_retry_after_hardening() {
    use fpline_harvest::governor::{HostClass, HostConfig};
    use fpline_service::harvester::{
        HarvestItemOutcome, HarvestTransport, HarvestWorkItem, HarvesterConfig, HarvesterEngine,
        TransportResponse,
    };
    use std::sync::atomic::{AtomicUsize, Ordering};

    // 6. Wave-6 A-HIGH #1 & A-#8: Harvester bindings survive missing governor.chk (no network call on 560/replay),
    //    multi Retry-After honors valid 120s header alongside malformed header, and obstructed bindings/ settles reservation!
    struct CountingMultiRetryTransport { calls: AtomicUsize }
    impl HarvestTransport for CountingMultiRetryTransport {
        fn get(&self, _endpoint: &str, _ua: &str, _max: usize) -> Result<TransportResponse, String> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            Ok(TransportResponse {
                status: 200,
                headers: vec![
                    ("Retry-After".into(), "not-a-valid-header".into()),
                    ("Retry-After".into(), "120".into()),
                ],
                body: b"col\n1\n".to_vec(),
                transfer_complete: true,
            })
        }
    }
    let hdir = temp_dir("w6_harv_hardening");
    let host = HostConfig { host: "127.0.0.1".into(), class: HostClass::FederalBulk, initial_backoff_seconds: 1, maximum_backoff_seconds: 10 };
    let mut cfg = HarvesterConfig::new(hdir.clone());
    cfg.allow_loopback = true;
    cfg.outbox_mode = true;
    let mk_item = |id: &str, path: &str| HarvestWorkItem {
        request_id: id.into(),
        source_key: "cer.w6".into(),
        feed: "cer".into(),
        endpoint: format!("http://127.0.0.1:18082/{path}"),
        host_class: HostClass::FederalBulk,
        requires_api_key: false,
        terms_resolved: true,
        terms_reviewed_at_unix: 1_751_327_000,
        robots_disallowed: false,
        expected_format: "csv".into(),
    };
    let tr = CountingMultiRetryTransport { calls: AtomicUsize::new(0) };
    loopback_policy::install(&hdir, 1_751_327_000, &[("cer.w6", "cer", "http://127.0.0.1:18082/a.csv"), ("cer.w6", "cer", "http://127.0.0.1:18082/b.csv")]);
    let mut eng = HarvesterEngine::open(cfg.clone(), vec![host.clone()], 1_751_328_000).expect("open harvester");
    let r1 = eng.execute_batch(&[mk_item("req_w6_1", "a.csv")], &tr, 1_751_328_000).expect("batch 1");
    assert!(matches!(r1.items[0], HarvestItemOutcome::Stored { .. }), "{r1:?}");
    assert_eq!(tr.calls.load(Ordering::SeqCst), 1);
    // Second distinct request at t+10s MUST respect the valid Retry-After: 120 header (refused 345 without network!),
    // and succeeds once t+120s is reached.
    let r_wait = eng.execute_batch(&[mk_item("req_w6_2", "b.csv")], &tr, 1_751_328_010).expect("batch wait");
    assert!(matches!(r_wait.items[0], HarvestItemOutcome::Refused { code: 345, network_attempted: false, .. }), "expected 345 Retry-After hold: {r_wait:?}");
    assert_eq!(tr.calls.load(Ordering::SeqCst), 1);
    let r_go = eng.execute_batch(&[mk_item("req_w6_2", "b.csv")], &tr, 1_751_328_120).expect("batch after retry-after");
    assert!(matches!(r_go.items[0], HarvestItemOutcome::Stored { .. }), "expected Stored at t+120s: {r_go:?}");
    assert_eq!(tr.calls.load(Ordering::SeqCst), 2);
    drop(eng);
    // Simulate absent/reinitialized governor.chk while bindings/<req_digest>.json persists!
    let chk = hdir.join("harvester").join("governor.chk");
    std::fs::rename(&chk, hdir.join("harvester").join("governor.chk.bak")).expect("move governor.chk");
    let mut eng2 = HarvesterEngine::open(cfg.clone(), vec![host.clone()], 1_751_328_300).expect("reopen without governor.chk");
    let r_conf = eng2.execute_batch(&[mk_item("req_w6_1", "tampered.csv")], &tr, 1_751_328_300).expect("conflict batch");
    assert!(matches!(r_conf.items[0], HarvestItemOutcome::Refused { code: 560, network_attempted: false, .. }), "expected 560 without network: {r_conf:?}");
    assert_eq!(tr.calls.load(Ordering::SeqCst), 2);
    let r_rep = eng2.execute_batch(&[mk_item("req_w6_1", "a.csv")], &tr, 1_751_328_300).expect("replay batch");
    assert!(matches!(r_rep.items[0], HarvestItemOutcome::AlreadyCompleted { .. }), "expected AlreadyCompleted without network: {r_rep:?}");
    assert_eq!(tr.calls.load(Ordering::SeqCst), 2);
    // Wave-7 A-#6: corrupt bindings/<req_digest>.json MUST fail closed (Err), even with matching outbox/ and present governor.chk!
    let req1_dig = fpline_core::hash::hash(b"fpline.harvest.req.v1:req_w6_1").to_hex();
    let bind_file = hdir.join("harvester").join("bindings").join(format!("{req1_dig}.json"));
    assert!(bind_file.is_file(), "expected existing binding file at {}", bind_file.display());
    std::fs::rename(hdir.join("harvester").join("governor.chk.bak"), &chk).expect("restore governor.chk");
    std::fs::write(&bind_file, b"{not-valid-json").expect("corrupt binding");
    // One worker at a time holds the harvester directory.
    drop(eng2);
    let mut eng_corrupt = HarvesterEngine::open(cfg, vec![host.clone()], 1_751_328_310).expect("reopen w/ corrupt binding");
    assert!(
        eng_corrupt.execute_batch(&[mk_item("req_w6_1", "a.csv")], &tr, 1_751_328_310).is_err(),
        "corrupt binding file must fail closed instead of silently returning AlreadyCompleted"
    );
    assert_eq!(tr.calls.load(Ordering::SeqCst), 2);

    // Obstructed harvester/bindings/ failure AFTER governor.reserve() MUST still settle pending reservation (no 345 FeedBusy wedge!).
    struct PlantingTransport { obstacle: std::path::PathBuf }
    impl HarvestTransport for PlantingTransport {
        fn get(&self, _endpoint: &str, _ua: &str, _max: usize) -> Result<TransportResponse, String> {
            std::fs::create_dir_all(self.obstacle.parent().unwrap()).map_err(|e| e.to_string())?;
            std::fs::write(&self.obstacle, b"blocker-file").map_err(|e| e.to_string())?;
            Ok(TransportResponse { status: 200, headers: vec![], body: b"col\n1\n".to_vec(), transfer_complete: true })
        }
    }
    let hdir_obs = temp_dir("w6_harv_obs");
    let mut cfg_obs = HarvesterConfig::new(hdir_obs.clone());
    cfg_obs.allow_loopback = true;
    cfg_obs.outbox_mode = true;
    loopback_policy::install(&hdir_obs, 1_751_327_000, &[("cer.w6", "cer", "http://127.0.0.1:18082/x.csv"), ("cer.w6", "cer", "http://127.0.0.1:18082/y.csv")]);
    let mut eng_obs = HarvesterEngine::open(cfg_obs, vec![host.clone()], 1_751_328_000).expect("open obs");
    let obstacle = hdir_obs.join("harvester").join("bindings");
    let r_fail = eng_obs.execute_batch(&[mk_item("req_obs_1", "x.csv")], &PlantingTransport { obstacle: obstacle.clone() }, 1_751_328_000);
    assert!(r_fail.is_err(), "expected post-reserve bindings publish error with obstacle file");
    assert!(obstacle.is_file(), "transport must have executed after governor.reserve()");
    std::fs::rename(&obstacle, hdir_obs.join("harvester").join("bindings.blocker")).expect("clear obstacle");
    let tr_ok = CountingMultiRetryTransport { calls: AtomicUsize::new(0) };
    let r_after = eng_obs.execute_batch(&[mk_item("req_obs_2", "y.csv")], &tr_ok, 1_751_328_010).expect("subsequent batch not wedged");
    assert!(matches!(r_after.items[0], HarvestItemOutcome::Stored { .. }), "governor reservation leaked after binding write failure: {r_after:?}");
    assert_eq!(tr_ok.calls.load(Ordering::SeqCst), 1);

    // Wave-7 A-HIGH #1: req_obs_1 succeeded into outbox/ while bindings/ failed; removing governor.chk must STILL
    // scan outbox/ before step 7 -> 560 KeyConflict on tampered.csv and AlreadyCompleted on x.csv with ZERO network calls!
    drop(eng_obs);
    let obs_chk = hdir_obs.join("harvester").join("governor.chk");
    std::fs::rename(&obs_chk, hdir_obs.join("harvester").join("governor.chk.bak")).expect("move obs governor.chk");
    let mut cfg_obs2 = HarvesterConfig::new(hdir_obs.clone());
    cfg_obs2.allow_loopback = true;
    cfg_obs2.outbox_mode = true;
    let mut eng_obs2 = HarvesterEngine::open(cfg_obs2, vec![host.clone()], 1_751_328_200).expect("reopen obs without governor.chk");
    let obs_conf = eng_obs2.execute_batch(&[mk_item("req_obs_1", "tampered.csv")], &tr_ok, 1_751_328_200).expect("obs conflict");
    assert!(matches!(obs_conf.items[0], HarvestItemOutcome::Refused { code: 560, network_attempted: false, .. }), "expected 560 from outbox scan: {obs_conf:?}");
    let obs_rep = eng_obs2.execute_batch(&[mk_item("req_obs_1", "x.csv")], &tr_ok, 1_751_328_200).expect("obs replay");
    assert!(matches!(obs_rep.items[0], HarvestItemOutcome::AlreadyCompleted { .. }), "expected AlreadyCompleted from outbox scan: {obs_rep:?}");
    assert_eq!(tr_ok.calls.load(Ordering::SeqCst), 1, "no network calls allowed on outbox dedup");

    // Wave-8 S-HIGH #2 / Wave-9 S-MED #6: corrupt outbox receipt with absent governor.chk (gov_completed == false)
    // MUST fail closed (Err, 0 HTTP calls) BOTH for fresh request_id AND even when another receipt matches!
    let outbox_dir = hdir_obs.join("harvester").join("outbox");
    // Valid checksummed JSON envelope whose inner payload lacks `request_id` also fails closed!
    let no_rid_p = "{}";
    let no_rid_env = format!("{{\"payload_blake3\":\"{}\",\"payload_json\":\"{{}}\"}}", fpline_core::hash::hash(no_rid_p.as_bytes()).to_hex());
    let no_rid_path = outbox_dir.join("aaa_missing_rid.receipt.json");
    std::fs::write(&no_rid_path, no_rid_env.as_bytes()).expect("plant missing-rid receipt");
    assert!(eng_obs2.execute_batch(&[mk_item("req_obs_fresh", "z.csv")], &tr_ok, 1_751_328_204).is_err(), "missing request_id in outbox must fail closed");
    assert!(eng_obs2.execute_batch(&[mk_item("req_obs_1", "x.csv")], &tr_ok, 1_751_328_204).is_err(), "missing request_id must not be swallowed by matching replay");
    std::fs::rename(&no_rid_path, hdir_obs.join("harvester").join("no_rid.aside")).expect("move aside");
    std::fs::write(outbox_dir.join("aaa_corrupt.receipt.json"), b"{bad-json").expect("plant corrupt receipt");
    let err_scan = eng_obs2.execute_batch(&[mk_item("req_obs_fresh", "z.csv")], &tr_ok, 1_751_328_205);
    assert!(err_scan.is_err(), "corrupt outbox receipt with missing governor.chk must return Err, not issue HTTP GET");
    assert!(eng_obs2.execute_batch(&[mk_item("req_obs_1", "x.csv")], &tr_ok, 1_751_328_205).is_err(), "corrupt outbox must not be swallowed by matching replay");
    assert_eq!(tr_ok.calls.load(Ordering::SeqCst), 1, "no HTTP call allowed on corrupt outbox scan");

    // Wave-8 S-MED #7: pre-rename write-ahead checkpoint failure (EISDIR at governor.chk) rolls back governor cleanly
    // so retrying the SAME request_id after clearing the obstacle succeeds (no 560 burn, no failure backoff)!
    let hdir_rb = temp_dir("w8_harv_rollback");
    let mut cfg_rb = HarvesterConfig::new(hdir_rb.clone());
    cfg_rb.allow_loopback = true;
    cfg_rb.outbox_mode = true;
    loopback_policy::install(&hdir_rb, 1_751_327_000, &[("cer.w6", "cer", "http://127.0.0.1:18082/ok.csv")]);
    let mut eng_rb = HarvesterEngine::open(cfg_rb, vec![host], 1_751_328_000).expect("open rb");
    let chk_dir = hdir_rb.join("harvester").join("governor.chk");
    let chk_orig = hdir_rb.join("harvester").join("governor.chk.orig");
    if chk_dir.exists() {
        std::fs::rename(&chk_dir, &chk_orig).expect("move initial governor.chk aside");
    }
    std::fs::create_dir_all(&chk_dir).expect("seed EISDIR at governor.chk");
    let tr_rb = CountingMultiRetryTransport { calls: AtomicUsize::new(0) };
    assert!(eng_rb.execute_batch(&[mk_item("req_rb_1", "ok.csv")], &tr_rb, 1_751_328_000).is_err());
    assert_eq!(tr_rb.calls.load(Ordering::SeqCst), 0, "pre-rename failure must never dispatch network");
    std::fs::rename(&chk_dir, hdir_rb.join("harvester").join("governor.chk.eisdir")).expect("clear EISDIR");
    if chk_orig.exists() {
        std::fs::rename(&chk_orig, &chk_dir).expect("restore initial governor.chk");
    }
    let rb_retry = eng_rb.execute_batch(&[mk_item("req_rb_1", "ok.csv")], &tr_rb, 1_751_328_000).expect("clean retry same id/ts");
    assert!(matches!(rb_retry.items[0], HarvestItemOutcome::Stored { ref request_id, .. } if request_id == "req_rb_1"), "rollback should avoid 560/backoff: {rb_retry:?}");
    assert_eq!(tr_rb.calls.load(Ordering::SeqCst), 1);

    // Wave-10/11 SC-HIGH #3, SC-MED #6/#10/#12: strict plan JSON typing & work item validation.
    let bad_plan_path = hdir_rb.join("bad_bool_plan.json");
    for (desc, body, needle) in [
        ("str requires_api_key", "{\"items\":[{\"request_id\":\"r1\",\"source_key\":\"s1\",\"endpoint\":\"http://127.0.0.1:9/a\",\"requires_api_key\":\"true\"}]}", "boolean"),
        ("str robots_disallowed", "{\"items\":[{\"request_id\":\"r1\",\"source_key\":\"s1\",\"endpoint\":\"http://127.0.0.1:9/a\",\"robots_disallowed\":\"true\"}]}", "boolean"),
        ("str terms_resolved", "{\"items\":[{\"request_id\":\"r1\",\"source_key\":\"s1\",\"endpoint\":\"http://127.0.0.1:9/a\",\"terms_resolved\":\"true\"}]}", "boolean"),
        ("null requires_api_key", "{\"items\":[{\"request_id\":\"r1\",\"source_key\":\"s1\",\"endpoint\":\"http://127.0.0.1:9/a\",\"requires_api_key\":null}]}", "boolean"),
        ("non-array hosts", "{\"hosts\":\"bad\",\"items\":[{\"request_id\":\"r1\",\"source_key\":\"s1\",\"endpoint\":\"http://127.0.0.1:9/a\"}]}", "array"),
        ("u32 backoff overflow", "{\"hosts\":[{\"host\":\"127.0.0.1\",\"initial_backoff_seconds\":4294967296}],\"items\":[{\"request_id\":\"r1\",\"source_key\":\"s1\",\"endpoint\":\"http://127.0.0.1:9/a\"}]}", "u32"),
        ("bad terms_reviewed_at_unix", "{\"items\":[{\"request_id\":\"r1\",\"source_key\":\"s1\",\"endpoint\":\"http://127.0.0.1:9/a\",\"terms_reviewed_at_unix\":\"bad\"}]}", "integer"),
        ("blank feed", "{\"items\":[{\"request_id\":\"r1\",\"source_key\":\"s1\",\"feed\":\"   \",\"endpoint\":\"http://127.0.0.1:9/a\"}]}", "trimmed"),
    ] {
        std::fs::write(&bad_plan_path, body).unwrap();
        let err = fpline_service::harvester::load_plan_file(&bad_plan_path).expect_err(desc);
        assert!(err.contains(needle), "{desc}: expected '{needle}' in '{err}'");
    }
    let mut bad_src = mk_item("req_ok_1", "a.csv");
    bad_src.source_key = "  ".into();
    let mut bad_feed = mk_item("req_ok_2", "a.csv");
    bad_feed.feed = "".into();
    for bad_item in [mk_item("   ", "blank.csv"), mk_item("req\0nul", "n.csv"), mk_item(" pad ", "p.csv"), bad_src, bad_feed] {
        assert!(eng_rb.execute_batch(&[bad_item], &tr_rb, 1_751_328_010).is_err());
    }
    assert_eq!(tr_rb.calls.load(Ordering::SeqCst), 1, "rejected invalid items must never invoke transport");
}

#[cfg(feature = "m0")]
#[test]
fn wave7_lane_show_guard_zero_oracle_and_controller_wall() {
    use fpline_core::hash::hash;

    let dir = temp_dir("w7_lane_show");
    let mut node = ServiceNode::open(ProcessRole::Daemon, &dir, test_world(), [0x77; 32], None).expect("open daemon");
    let pub_cred = node.sessions_mut().issue("pub-u", [ServiceRoleCap::PublicRead].into_iter().collect(), CallerSurface::InteractiveHuman, "fplined", 1000);
    let own_cred = node.sessions_mut().issue("own-u", [ServiceRoleCap::PublicRead, ServiceRoleCap::Owner].into_iter().collect(), CallerSurface::InteractiveHuman, "fplined", 1000);
    let op_cred = node.sessions_mut().issue("op-u", [ServiceRoleCap::PublicRead, ServiceRoleCap::OperatorRead].into_iter().collect(), CallerSurface::InteractiveHuman, "fplined", 1000);
    let mut adm_roles = all_roles();
    adm_roles.insert(ServiceRoleCap::Harvester);
    adm_roles.insert(ServiceRoleCap::CiGateRunner);
    let admin_cred = node.sessions_mut().issue("adm-u", adm_roles, CallerSurface::InteractiveHuman, "fplined", 1000);

    // 1. Named lane descriptors backed by real fpline-claim::Label + request_declassification_m0().
    let (pe, penv) = call(&mut node, &pub_cred, "lane.show", BTreeMap::from([("id".into(), JsonValue::string("public"))]), None);
    assert_eq!(pe, ExitCode::Ok, "{penv:?}");
    let pd = penv.get("data").unwrap();
    assert_eq!(pd.get("kind"), Some(&JsonValue::string("lane_descriptor")));
    assert_eq!(pd.get("is_public"), Some(&JsonValue::Bool(true)));
    assert_eq!(pd.get("declassification_m0_allowed"), Some(&JsonValue::Bool(false)));
    assert_eq!(pd.get("controller_reachable"), Some(&JsonValue::Bool(false)));
    // Structural D-02 check: all 10 envelope hard-false flags are false (without repeating forbidden flag literals per check-flags).
    let Some(JsonValue::Object(env_flags)) = penv.get("flags") else { panic!("missing flags object") };
    let expected_keys: BTreeSet<String> = fpline_registry::canonical::CanonicalFlags::embedded().flags().iter().map(|r| r.name.clone()).collect();
    let actual_keys: BTreeSet<String> = env_flags.keys().cloned().collect();
    assert_eq!(actual_keys, expected_keys);
    assert!(env_flags.values().all(|v| v == &JsonValue::Bool(false)));

    let (ce, cenv) = call(&mut node, &pub_cred, "lane.show", BTreeMap::from([("id".into(), JsonValue::string("ceii:ferc.review"))]), None);
    assert_eq!(ce, ExitCode::Ok, "{cenv:?}");
    assert_eq!(cenv.get("data").unwrap().get("has_ceii"), Some(&JsonValue::Bool(true)));
    assert_eq!(cenv.get("data").unwrap().get("is_public"), Some(&JsonValue::Bool(false)));

    let (bm_e, bm_env) = call(&mut node, &pub_cred, "lane.show", BTreeMap::from([("id".into(), JsonValue::string("ceii"))]), None);
    assert_eq!(bm_e, ExitCode::Usage);
    assert_eq!(bm_env.get("refusal").and_then(|r| r.get("code")), Some(&JsonValue::string("FPLINE-REF-201")));
    let (bs_e, bs_env) = call(&mut node, &pub_cred, "lane.show", BTreeMap::from([("id".into(), JsonValue::string("ceii:../bad"))]), None);
    assert_eq!(bs_e, ExitCode::Usage);
    assert_eq!(bs_env.get("refusal").and_then(|r| r.get("code")), Some(&JsonValue::string("FPLINE-REF-201")));

    // 2. Controller-facing wall (Q-CTRL-02 / D-04, Wave-8 S-MED #6): exact, scoped, compound, and empty-id + controller venue -> 408.
    for (id, venue) in [
        ("controller", None),
        ("SCADA", None),
        ("public", Some("controller")),
        ("restricted:controller", None),
        ("ceii:scada", None),
        ("control room", None),
        ("controller-facing", None),
        ("", Some("controller")),
        ("public", Some("scada-1")),
        ("restricted:scada1", None),
        ("ceii:ctrl0", None),
        ("restricted:controller2", None),
        ("operator_confidential:console1", None),
        ("restricted:control_room1", None),
        ("1scada", None),
        ("public", Some("scada1")),
        ("restricted:control2room", None),
        ("restricted:control_1_room", None),
        ("restricted:controllers", None),
        ("restricted:consoles", None),
        ("restricted:scadav2", None),
        ("restricted:mycontroller", None),
        ("restricted:ctrlroom", None),
        ("restricted:room_control", None),
        ("restricted:control_the_room", None),
        ("restricted:plc", None),
    ] {
        let mut a = BTreeMap::from([("id".into(), JsonValue::string(id))]);
        if let Some(v) = venue { a.insert("venue".into(), JsonValue::string(v)); }
        let (ex, env) = call(&mut node, &op_cred, "lane.show", a, None);
        assert_eq!(ex, ExitCode::Authorization, "{id}/{venue:?}: {env:?}");
        assert_eq!(env.get("refusal").and_then(|r| r.get("code")), Some(&JsonValue::string("FPLINE-REF-408")));
    }
    // Wave-11 SC-11 benign negative controls must NOT false-positive 408.
    for benign in ["restricted:cascada.pipeline", "restricted:unconsoled", "restricted:access_control"] {
        let (ex, env) = call(&mut node, &op_cred, "lane.show", BTreeMap::from([("id".into(), JsonValue::string(benign))]), None);
        assert_eq!(ex, ExitCode::Ok, "benign id `{benign}` false-positived: {env:?}");
    }
    // Wave-9 S-MED #2: non-string venue must not mask controller-facing id (still 408).
    let (nv_e, nv_env) = call(&mut node, &op_cred, "lane.show", BTreeMap::from([("id".into(), JsonValue::string("controller")), ("venue".into(), JsonValue::unsigned(123))]), None);
    assert_eq!(nv_e, ExitCode::Authorization, "{nv_env:?}");
    assert_eq!(nv_env.get("refusal").and_then(|r| r.get("code")), Some(&JsonValue::string("FPLINE-REF-408")));

    // 3. Register live raw_ (CELL-SRC), sys_ (CELL-DEC), gtr_ (CELL-GATE).
    let (re, renv) = call(&mut node, &admin_cred, "survey.raw.register", BTreeMap::from([
        ("source_key".into(), JsonValue::string("cer.lane")),
        ("locator".into(), JsonValue::string("https://example.invalid/lane.csv")),
        ("terms_resolved".into(), JsonValue::Bool(true)),
        ("raw_text".into(), JsonValue::string("k,v\n1,2\n")),
    ]), Some("fpline1:sho.deplocal.1:raw:cer:lane:202601:g0"));
    assert_eq!(re, ExitCode::Ok, "{renv:?}");
    let raw_id = renv.get("data").unwrap().get("raw_id").unwrap().as_str().unwrap().to_owned();

    let w_dig = hash(b"w7-lane-bcv").to_hex();
    let ev = JsonValue::Object(BTreeMap::from([
        ("kind".into(), JsonValue::string("gas_boundary_rule1")),
        ("bcv_id".into(), JsonValue::string("bcv_w7")),
        ("min_quarter_bps".into(), JsonValue::unsigned(8800)),
        ("b7_reference_min_bps".into(), JsonValue::unsigned(8800)),
        ("windows".into(), JsonValue::Array(vec![
            JsonValue::Object(BTreeMap::from([("label".into(), JsonValue::string("2025-FY")), ("kind".into(), JsonValue::string("annual")), ("coverage_bps".into(), JsonValue::unsigned(9100)), ("receipt_digest".into(), JsonValue::string(&w_dig))])),
            JsonValue::Object(BTreeMap::from([("label".into(), JsonValue::string("2025-Q1")), ("kind".into(), JsonValue::string("quarterly")), ("coverage_bps".into(), JsonValue::unsigned(8800)), ("receipt_digest".into(), JsonValue::string(&w_dig))])),
        ])),
    ]));
    let (se, senv) = call(&mut node, &admin_cred, "survey.slot.register", BTreeMap::from([
        ("slot_key".into(), JsonValue::string("SYS-GAS-1")),
        ("slot".into(), JsonValue::string("SYS-GAS-1")),
        ("version".into(), JsonValue::unsigned(1)),
        ("slot_state".into(), JsonValue::string("active")),
        ("internal_name".into(), JsonValue::string("Blinded Pipeline LLC")),
        ("internal_cids".into(), JsonValue::Array(vec![JsonValue::string("C000118")])),
        ("decision_class".into(), JsonValue::string("D-14")),
        ("evidence".into(), ev),
    ]), Some("fpline1:sho.deplocal.1:sys:SYS-GAS-1:lane:v1:g0"));
    assert_eq!(se, ExitCode::Ok, "{senv:?}");
    let sys_id = senv.get("data").unwrap().get("record_id").unwrap().as_str().unwrap().to_owned();
    let anc_id = senv.get("data").unwrap().get("cut_anchor_id").unwrap().as_str().unwrap().to_owned();

    // Register live gtr_ (CELL-GATE) and erb_ (recovery bundle) too.
    let (ge, genv) = call(&mut node, &admin_cred, "gate.register", BTreeMap::from([
        ("gate_id".into(), JsonValue::string("KA-RB-03")),
        ("stage".into(), JsonValue::string("M0")),
        ("outcome".into(), JsonValue::string("PASS")),
        ("commit".into(), JsonValue::string("lane01")),
    ]), Some("fpline1:sho.deplocal.1:gate:KA-RB-03:M0:LANE:g0"));
    assert_eq!(ge, ExitCode::Ok, "{genv:?}");
    let gtr_id = genv.get("record_id").or_else(|| genv.get("data").and_then(|d| d.get("record_id"))).unwrap().as_str().unwrap().to_owned();
    let latest_anc = genv.get("anchor").unwrap().as_str().unwrap().to_owned();
    let (ee, eenv) = call(&mut node, &admin_cred, "replay.bundle.prepare", BTreeMap::from([
        ("anchor".into(), JsonValue::string(&latest_anc)),
        ("class".into(), JsonValue::string("decode")),
    ]), Some("fpline1:sho.deplocal.1:erb:m0:decode:lane:g0"));
    assert_eq!(ee, ExitCode::Ok, "{eenv:?}");
    let erb_id = eenv.get("data").unwrap().get("erb_id").unwrap().as_str().unwrap().to_owned();
    let erb_dig = eenv.get("data").unwrap().get("bundle_digest").unwrap().as_str().unwrap().to_owned();

    // Public anchor & gtr_ visible to PublicRead (both default and --venue external).
    for pub_id in [&anc_id, &gtr_id] {
        for v in [None, Some("external")] {
            let mut a = BTreeMap::from([("id".into(), JsonValue::string(pub_id))]);
            if let Some(vn) = v { a.insert("venue".into(), JsonValue::string(vn)); }
            let (ae, aenv) = call(&mut node, &pub_cred, "lane.show", a, None);
            assert_eq!(ae, ExitCode::Ok, "{pub_id}/{v:?}: {aenv:?}");
            assert_eq!(aenv.get("data").unwrap().get("projection"), Some(&JsonValue::string("visible")));
            assert_eq!(aenv.get("data").unwrap().get("lane"), Some(&JsonValue::string("public")));
        }
    }

    // Zero existence oracle (Wave-8 S-MED #8): compare FULL encoded FMT-ENV-1 line AND real `reply.human` via dispatch!
    let disp_lane = |n: &mut ServiceNode, cred: &SessionCredential, id: &str, venue: Option<&str>| {
        let mut args = BTreeMap::from([("id".into(), JsonValue::string(id))]);
        if let Some(v) = venue { args.insert("venue".into(), JsonValue::string(v)); }
        n.dispatch(ServiceRequest { credential: cred.clone(), peer_uid: 1000, audience: "fplined".into(), verb: "lane.show".into(), args, idempotency_key: None })
    };
    let m_rep = disp_lane(&mut node, &pub_cred, "sys_nonexistent0000", None);
    assert_eq!(m_rep.exit, ExitCode::Ok);
    assert_eq!(m_rep.human, "lane: not_found");
    let m_line = m_rep.envelope.encode_line().unwrap();
    for hidden_id in [&raw_id, &sys_id, &erb_id] {
        let h_rep = disp_lane(&mut node, &pub_cred, hidden_id, None);
        assert_eq!(h_rep.exit, ExitCode::Ok);
        assert_eq!(h_rep.envelope.encode_line().unwrap(), m_line, "full-envelope oracle leak on {hidden_id}");
        assert_eq!(h_rep.human, m_rep.human, "human-text oracle leak on {hidden_id}");
        // Wave-8 S-HIGH #1: BOTH --venue public AND --venue external suppress internal entitlements to NotFound!
        for v in ["public", "external"] {
            let v_rep = disp_lane(&mut node, &op_cred, hidden_id, Some(v));
            assert_eq!(v_rep.exit, ExitCode::Ok);
            assert_eq!(v_rep.envelope.encode_line().unwrap(), m_line, "--venue {v} leaked {hidden_id}");
            assert_eq!(v_rep.human, m_rep.human);
        }
    }

    // OperatorRead default venue sees internal raw_, sys_, and erb_ (with exact un-double-hashed bundle_digest, S-MED #4!).
    for (oid, expected_kind) in [(&raw_id, "raw_object"), (&sys_id, "sys_slot"), (&erb_id, "replay_bundle")] {
        let (oe, oenv) = call(&mut node, &op_cred, "lane.show", BTreeMap::from([("id".into(), JsonValue::string(oid))]), None);
        assert_eq!(oe, ExitCode::Ok, "{oenv:?}");
        let od = oenv.get("data").unwrap();
        assert_eq!(od.get("projection"), Some(&JsonValue::string("visible")));
        assert_eq!(od.get("object_kind"), Some(&JsonValue::string(expected_kind)));
        assert_eq!(od.get("lane"), Some(&JsonValue::string("internal")));
        assert_eq!(od.get("policy_digest").and_then(JsonValue::as_str).map(str::len), Some(64));
        if oid == &erb_id {
            assert_eq!(od.get("object_digest").and_then(JsonValue::as_str), Some(erb_dig.as_str()));
        }
    }

    // Wave-8 S-MED #4: foreign-world .erb planted on disk returns NotFound even for OperatorRead!
    let loaded_erb = fpline_ledger::recovery::load_bundle_by_id_or_digest(&dir, &erb_id).expect("load erb");
    let mut foreign = loaded_erb.bundle;
    foreign.world_id = "sim:foreign01:01020304".into();
    let foreign_id = foreign.erb_id().expect("foreign id");
    std::fs::write(dir.join("erb").join(format!("{foreign_id}.erb")), foreign.encode_frame(fpline_formats::erb::ERB_CURRENT_VERSION).unwrap()).unwrap();
    assert!(fpline_ledger::recovery::load_bundle_by_id_or_digest(&dir, &foreign_id).is_ok(), "foreign erb fixture must actually load from disk");
    let f_rep = disp_lane(&mut node, &op_cred, &foreign_id, None);
    assert_eq!(f_rep.envelope.encode_line().unwrap(), m_line, "foreign-world erb must return NotFound");
    // Wave-11 SC-7: replay.bundle.show and replay.bundle.verify must also refuse foreign-world ERB with 305.
    for rv in ["replay.bundle.show", "replay.bundle.verify"] {
        let (re, renv) = call(&mut node, &op_cred, rv, BTreeMap::from([("erb_id".into(), JsonValue::string(&foreign_id))]), None);
        assert_eq!(re, ExitCode::Authorization, "{rv} foreign erb: {renv:?}");
        assert_eq!(renv.get("refusal").and_then(|r| r.get("code")), Some(&JsonValue::string("FPLINE-REF-305")));
    }

    // Least-privilege compartment isolation: Owner (without OperatorRead/Harvester) sees sys_ but NOT raw_ or erb_!
    let (os_e, os_env) = call(&mut node, &own_cred, "lane.show", BTreeMap::from([("id".into(), JsonValue::string(&sys_id))]), None);
    assert_eq!(os_e, ExitCode::Ok);
    assert_eq!(os_env.get("data").unwrap().get("projection"), Some(&JsonValue::string("visible")));
    for denied in [&raw_id, &erb_id] {
        let d_rep = disp_lane(&mut node, &own_cred, denied, None);
        assert_eq!(d_rep.envelope.encode_line().unwrap(), m_line, "Owner-only must not probe {denied}");
    }

    // Wave-9 S-LOW #7: cert_ reports CELL-DEC owning_context and uppercase digest_hex parses without double-hashing.
    let cert_dig_lower = hash(b"w9-cert-upper").to_hex();
    node.try_register_certificate(fpline_service::CertificateRecord {
        cert_id: "cert_w9_upper".into(),
        subject: "M0".into(),
        anchor_id: latest_anc.clone(),
        gate_id: "KA-RB-03".into(),
        digest_hex: cert_dig_lower.to_ascii_uppercase(),
        durability_claim: "durable".into(),
    }).expect("register cert");
    let (ce_c, cenv_c) = call(&mut node, &admin_cred, "lane.show", BTreeMap::from([("id".into(), JsonValue::string("cert_w9_upper"))]), None);
    assert_eq!(ce_c, ExitCode::Ok, "{cenv_c:?}");
    let cd = cenv_c.get("data").unwrap();
    assert_eq!(cd.get("owning_context"), Some(&JsonValue::string("CELL-DEC")));
    assert_eq!(cd.get("object_digest").and_then(JsonValue::as_str), Some(cert_dig_lower.as_str()));
    let (ex_e, ex_env) = call(&mut node, &admin_cred, "explain.id", BTreeMap::from([("id".into(), JsonValue::string("cert_w9_upper"))]), None);
    assert_eq!(ex_e, ExitCode::Ok, "{ex_env:?}");
    assert_eq!(ex_env.get("data").and_then(|d| d.get("owning_context")), Some(&JsonValue::string("CELL-DEC")));
}

#[cfg(feature = "m0")]
#[test]
fn wave9_repair_restart_replay_unkeyed_durability_and_gate_register_strict_args() {
    let dir = temp_dir("w9_repair_gate");
    let mut roles = all_roles();
    roles.insert(ServiceRoleCap::CiGateRunner);
    let mut node = ServiceNode::open(ProcessRole::Daemon, &dir, test_world(), [0x99; 32], None).expect("open");
    let cred = node.sessions_mut().issue("adm-w9", roles.clone(), CallerSurface::InteractiveHuman, "fplined", 1000);

    // 1. Wave-9 S-MED #5: gate.register rejects non-string args (never coerces outcome:false -> PASS or claim_kind:123 -> K)
    // and rejects leading/trailing whitespace on stage/commit/profile.
    for (idx, extra) in [
        ("outcome", JsonValue::Bool(false)),
        ("claim_kind", JsonValue::unsigned(123)),
        ("stage", JsonValue::string(" M0 ")),
        ("commit", JsonValue::string(" abc123 ")),
        ("profile", JsonValue::string(" m0 ")),
        ("subject", JsonValue::Bool(true)),
        ("anchor", JsonValue::Bool(false)),
        ("anchor", JsonValue::string("   ")),
    ].into_iter().enumerate() {
        let mut a = BTreeMap::from([("gate_id".into(), JsonValue::string("KA-RB-03")), ("outcome".into(), JsonValue::string("PASS"))]);
        a.insert(extra.0.into(), extra.1);
        let key = format!("fpline1:sho.deplocal.1:gate:KA-RB-03:M0:W9BAD{idx}:g0");
        let (ex, env) = call(&mut node, &cred, "gate.register", a, Some(&key));
        assert_eq!(ex, ExitCode::Usage, "field {} must refuse 201: {env:?}", extra.0);
        assert_eq!(env.get("refusal").and_then(|r| r.get("code")), Some(&JsonValue::string("FPLINE-REF-201")));
    }

    // 2. Wave-9 S-MED #3: repair.prepare keyed write persists across daemon restart AND replay re-hydrates
    // an executable plan for repair.run; once head advances, restart replay returns 561 StaleAnchor without degrading CELL-FIL!
    let k1 = "fpline1:sho.deplocal.1:rep:CELL-FIL:w9:p1:g0";
    let (p1e, p1env) = call(&mut node, &cred, "repair.prepare", BTreeMap::from([("context".into(), JsonValue::string("CELL-FIL"))]), Some(k1));
    assert_eq!(p1e, ExitCode::Ok, "{p1env:?}");
    let p1_dig = p1env.get("data").unwrap().get("plan_digest").unwrap().as_str().unwrap().to_owned();
    drop(node);

    let mut node2 = ServiceNode::open(ProcessRole::Daemon, &dir, test_world(), [0x99; 32], None).expect("reopen");
    let cred2 = node2.sessions_mut().issue("adm-w9", roles.clone(), CallerSurface::InteractiveHuman, "fplined", 1000);
    let (rpe, rpenv) = call(&mut node2, &cred2, "repair.prepare", BTreeMap::from([("context".into(), JsonValue::string("CELL-FIL"))]), Some(k1));
    assert_eq!(rpe, ExitCode::Ok, "restart replay of reproducible repair.prepare must succeed: {rpenv:?}");
    assert_eq!(rpenv.get("data").unwrap().get("already_prepared"), Some(&JsonValue::Bool(true)));
    assert_eq!(rpenv.get("data").unwrap().get("plan_digest").and_then(JsonValue::as_str), Some(p1_dig.as_str()));

    // 3. Wave-9/10/20: keyed repair.run failing idempotency.persist() (505) sets projection.is_rebuilding()
    // immediately; missing raw-socket key is refused (201 MissingIdempotencyKey); fresh-key replay hitting
    // executed_repairs flushes dirty idempotency -> 505 while EISDIR persists, then Ok once cleared!
    let (rr_nokey, rr_nkenv) = call(&mut node2, &cred2, "repair.run", BTreeMap::from([("digest".into(), JsonValue::string(&p1_dig))]), None);
    assert_eq!(rr_nokey, ExitCode::Usage, "raw-socket repair.run without key must refuse 201: {rr_nkenv:?}");
    let idem_path = dir.join("idempotency").join("idempotency.json");
    let idem_orig = dir.join("idempotency").join("idempotency.json.orig");
    std::fs::rename(&idem_path, &idem_orig).expect("move idem aside");
    std::fs::create_dir_all(&idem_path).expect("seed EISDIR at idempotency.json");
    let rk1 = "fpline1:sho.deplocal.1:rep:CELL-FIL:w9:r1:g0";
    let (rr_fail, rr_fenv) = call(&mut node2, &cred2, "repair.run", BTreeMap::from([("digest".into(), JsonValue::string(&p1_dig))]), Some(rk1));
    assert_eq!(rr_fail, ExitCode::Indeterminate, "{rr_fenv:?}");
    assert_eq!(rr_fenv.get("refusal").and_then(|r| r.get("code")), Some(&JsonValue::string("FPLINE-REF-505")));
    assert!(node2.projection().is_rebuilding(), "repair.run must set projection.is_rebuilding() before idempotency.persist()");
    let rk1_fresh = "fpline1:sho.deplocal.1:rep:CELL-FIL:w9:r1b:g0";
    let (rr_unkey_fail, rr_ufenv) = call(&mut node2, &cred2, "repair.run", BTreeMap::from([("digest".into(), JsonValue::string(&p1_dig))]), Some(rk1_fresh));
    assert_eq!(rr_unkey_fail, ExitCode::Indeterminate, "executed_repairs replay must flush dirty idempotency -> 505: {rr_ufenv:?}");
    assert_eq!(rr_ufenv.get("refusal").and_then(|r| r.get("code")), Some(&JsonValue::string("FPLINE-REF-505")));
    std::fs::rename(&idem_path, dir.join("idempotency").join("idempotency.json.eisdir")).expect("clear EISDIR");
    std::fs::rename(&idem_orig, &idem_path).expect("restore idem");
    let (rr_unkey_ok, rr_uenv) = call(&mut node2, &cred2, "repair.run", BTreeMap::from([("digest".into(), JsonValue::string(&p1_dig))]), Some(rk1_fresh));
    assert_eq!(rr_unkey_ok, ExitCode::Ok, "executed_repairs replay heals durability cleanly: {rr_uenv:?}");
    assert_eq!(rr_uenv.get("data").unwrap().get("already_prepared"), Some(&JsonValue::Bool(true)));
    assert!(!node2.projection().is_rebuilding(), "replay must rebuild projection out of rebuilding state");

    // Wave-10 SC-MED #4: replaying already-executed repair with a fresh key RK2 records RK2 (560 on different digest!).
    let rk2 = "fpline1:sho.deplocal.1:rep:CELL-FIL:w10:r2:g0";
    let (rk2_ok, _) = call(&mut node2, &cred2, "repair.run", BTreeMap::from([("digest".into(), JsonValue::string(&p1_dig))]), Some(rk2));
    assert_eq!(rk2_ok, ExitCode::Ok);
    let (rk2_conf, rk2_cenv) = call(&mut node2, &cred2, "repair.run", BTreeMap::from([("digest".into(), JsonValue::string("0".repeat(64)))]), Some(rk2));
    assert_eq!(rk2_conf, ExitCode::Conflict, "fresh replay key must refuse 560 on mutated payload: {rk2_cenv:?}");
    assert_eq!(rk2_cenv.get("refusal").and_then(|r| r.get("code")), Some(&JsonValue::string("FPLINE-REF-560")));

    // 4. Stale repair.prepare restart replay -> 561 StaleAnchor WITHOUT degrading CELL-FIL!
    let k2 = "fpline1:sho.deplocal.1:rep:CELL-FIL:w9:p2:g0";
    let (p2e, _) = call(&mut node2, &cred2, "repair.prepare", BTreeMap::from([("context".into(), JsonValue::string("CELL-FIL"))]), Some(k2));
    assert_eq!(p2e, ExitCode::Ok);
    let (ge, _) = call(&mut node2, &cred2, "gate.register", BTreeMap::from([("gate_id".into(), JsonValue::string("KA-RB-03")), ("stage".into(), JsonValue::string("M0")), ("outcome".into(), JsonValue::string("PASS")), ("commit".into(), JsonValue::string("adv01"))]), Some("fpline1:sho.deplocal.1:gate:KA-RB-03:M0:ADV01:g0"));
    assert_eq!(ge, ExitCode::Ok);
    drop(node2);

    let mut node3 = ServiceNode::open(ProcessRole::Daemon, &dir, test_world(), [0x99; 32], None).expect("reopen3");
    let cred3 = node3.sessions_mut().issue("adm-w9", roles, CallerSurface::InteractiveHuman, "fplined", 1000);
    // Wave-11 SC-16: verify RK2 persisted to idempotency.json across daemon restart!
    let (rk2_re, rk2_renv) = call(&mut node3, &cred3, "repair.run", BTreeMap::from([("digest".into(), JsonValue::string("0".repeat(64)))]), Some(rk2));
    assert_eq!(rk2_re, ExitCode::Conflict, "RK2 must survive daemon restart with 560: {rk2_renv:?}");
    assert_eq!(rk2_renv.get("refusal").and_then(|r| r.get("code")), Some(&JsonValue::string("FPLINE-REF-560")));
    let (st_e, st_env) = call(&mut node3, &cred3, "repair.prepare", BTreeMap::from([("context".into(), JsonValue::string("CELL-FIL"))]), Some(k2));
    assert_eq!(st_e, ExitCode::Conflict, "stale restart replay must return 561: {st_env:?}");
    assert_eq!(st_env.get("refusal").and_then(|r| r.get("code")), Some(&JsonValue::string("FPLINE-REF-561")));
    assert!(node3.ledger().is_degraded(fpline_ledger::ContextId::CellFil).is_none(), "stale repair.prepare replay must NOT degrade healthy CELL-FIL");

    // 5. Wave-10 SC-HIGH #1: after rolling a NON-EMPTY healthy segment (CELL-GATE gen-000001 -> gen-000002,
    // byte-identical payload & unchanged heads!) and restarting daemon, replaying repair.prepare with the
    // old key MUST refuse 561 StaleAnchor (NEVER re-degrade CELL-GATE or allow a second generation switch!).
    let kg = "fpline1:sho.deplocal.1:rep:CELL-GATE:w10:pg:g0";
    let (pge, pgenv) = call(&mut node3, &cred3, "repair.prepare", BTreeMap::from([("context".into(), JsonValue::string("CELL-GATE"))]), Some(kg));
    assert_eq!(pge, ExitCode::Ok, "{pgenv:?}");
    let pg_dig = pgenv.get("data").unwrap().get("plan_digest").unwrap().as_str().unwrap().to_owned();
    let (rge, rgenv) = call(&mut node3, &cred3, "repair.run", BTreeMap::from([("digest".into(), JsonValue::string(&pg_dig))]), Some("fpline1:sho.deplocal.1:rep:CELL-GATE:w10:rg:g0"));
    assert_eq!(rge, ExitCode::Ok, "{rgenv:?}");
    assert_eq!(node3.ledger().active_segment_name(fpline_ledger::ContextId::CellGate), "gen-000002.seg");
    drop(node3);

    let mut node4 = ServiceNode::open(ProcessRole::Daemon, &dir, test_world(), [0x99; 32], None).expect("reopen4");
    let cred4 = node4.sessions_mut().issue("adm-w9", all_roles(), CallerSurface::InteractiveHuman, "fplined", 1000);
    let (dbl_e, dbl_env) = call(&mut node4, &cred4, "repair.prepare", BTreeMap::from([("context".into(), JsonValue::string("CELL-GATE"))]), Some(kg));
    assert_eq!(dbl_e, ExitCode::Conflict, "post-repair restart replay must refuse 561 (no double gen switch): {dbl_env:?}");
    assert_eq!(dbl_env.get("refusal").and_then(|r| r.get("code")), Some(&JsonValue::string("FPLINE-REF-561")));
    assert!(node4.ledger().is_degraded(fpline_ledger::ContextId::CellGate).is_none(), "post-repair replay must NOT re-degrade healthy CELL-GATE");
    let (dbl_run, _) = call(&mut node4, &cred4, "repair.run", BTreeMap::from([("digest".into(), JsonValue::string(&pg_dig))]), Some("fpline1:sho.deplocal.1:rep:CELL-GATE:w10:rg2:g0"));
    assert_eq!(dbl_run, ExitCode::DomainLaw, "old repair digest must not execute a second time after restart");
    assert_eq!(node4.ledger().active_segment_name(fpline_ledger::ContextId::CellGate), "gen-000002.seg");
}

#[test]
fn profile_admission_is_scoped_keyed_and_cut_sensitive() {
    let dir = temp_dir("bd097_profiles");
    let mut node = ServiceNode::open(ProcessRole::Daemon, &dir, test_world(), [0x54; 32], None).unwrap();
    let mut roles = all_roles();
    roles.insert(ServiceRoleCap::CiGateRunner);
    let ci = node.sessions_mut().issue("profile-ci", roles, CallerSurface::InteractiveHuman, "fplined", 1000);
    let check = |node: &mut ServiceNode, prior: Option<&JsonValue>| {
        let mut args = BTreeMap::from([
            ("gate_id".into(), JsonValue::string("INT-AS-001")),
            ("commit".into(), JsonValue::string("profile-cut")),
        ]);
        if let Some(anchor) = prior { args.insert("as_of".into(), anchor.clone()); }
        let (exit, report) = call(node, &ci, "gate.check", args, None);
        assert_eq!(exit, ExitCode::Ok, "{report:?}");
        let data = report.get("data").unwrap();
        let Some(JsonValue::Array(stages)) = data.get("stages") else { panic!("missing profile stages") };
        assert_eq!(stages.len(), 2);
        stages.iter().map(|stage| (
            stage.get("stage").unwrap().as_str().unwrap().to_owned(), stage.clone()
        )).collect::<BTreeMap<_, _>>()
    };
    let normal = "M0/profile:m0";
    let fallback = "M0/profile:m0-kill-fsql";
    let missing = JsonValue::string("incomplete{missing_profile}");
    assert_eq!(check(&mut node, None)[normal].get("missing_reason"), Some(&missing));
    // Only the two opaque CI pin pairs are taken from BD-304. This exercises
    // registration and selection, never qualification of an actual build.
    let inputs = include_str!("../../../tests/fixtures/gate_gate_01/int_as_001_both_profiles_pass/records.ndjson");
    let mut ids = Vec::new();
    let mut prior = None;
    for (i, (profile, line)) in ["m0", "m0-kill-fsql"].into_iter().zip(inputs.lines()).enumerate() {
        let fixture = json::parse(line.as_bytes()).unwrap();
        let key = format!("fpline1:sho.deplocal.1:gate:INT-AS-001:M0:PROFILE:g{}", i + 1);
        let head = node.ledger().head(ContextId::CellGate);
        let mut args = BTreeMap::from([
            ("gate_id".into(), JsonValue::string("INT-AS-001")),
            ("stage".into(), JsonValue::string(format!("M0/profile:{profile}"))),
            ("profile".into(), JsonValue::string(profile)),
            ("commit".into(), JsonValue::string("profile-cut")),
            ("outcome".into(), JsonValue::string("PASS")),
        ]);
        for (arg, value) in [
            ("profile", if i == 0 { "m0-kill-fsql" } else { "m0" }),
            ("scope", "profile:other"),
            ("subject", "subject:INT-AS-001/M0/profile:other"),
            ("stage", "M0/profile:unknown"),
            ("claim_kind", "K"),
        ] {
            let mut bad = args.clone();
            bad.insert(arg.into(), JsonValue::string(value));
            let (exit, reply) = call(&mut node, &ci, "gate.register", bad, Some(&key));
            assert_eq!(exit, ExitCode::Usage, "{reply:?}");
            assert!(reply.get("refusal").unwrap().get("why").unwrap().as_str().unwrap().contains("subject_selector_mismatch"));
            assert_eq!(node.ledger().head(ContextId::CellGate), head);
        }
        for pin in ["log_digest", "trace_digest", "measured_denominators"] {
            let (exit, reply) = call(&mut node, &ci, "gate.register", args.clone(), Some(&key));
            assert_eq!(exit, ExitCode::Verification, "{reply:?}");
            assert_eq!(reply.get("refusal").unwrap().get("code").unwrap().as_str(), Some("FPLINE-REF-515"));
            assert_eq!(node.ledger().head(ContextId::CellGate), head);
            args.insert(pin.into(), fixture.get(pin).unwrap().clone());
        }
        let (exit, reply) = call(&mut node, &ci, "gate.register", args, Some(&key));
        assert_eq!(exit, ExitCode::Ok, "{reply:?}");
        assert_eq!(node.ledger().head(ContextId::CellGate).seq, head.seq + 1);
        ids.push(reply.get("data").unwrap().get("record_id").unwrap().clone());
        if i == 0 { prior = reply.get("anchor").cloned(); }
    }
    assert_eq!(ids.len(), 2);
    let before = node.ledger().head(ContextId::CellGate);
    let both = check(&mut node, None);
    assert_eq!(both[normal].get("selected_record_id"), Some(&ids[0]));
    assert_eq!(both[fallback].get("selected_record_id"), Some(&ids[1]));
    let old = check(&mut node, Some(prior.as_ref().expect("first registration anchor")));
    assert_eq!(old[normal].get("selected_record_id"), Some(&ids[0]));
    assert_eq!(old[fallback].get("missing_reason"), Some(&missing));
    assert_eq!(node.ledger().head(ContextId::CellGate), before);
}

#[cfg(feature = "m0")]
#[test]
fn review_rejections_preserve_the_key_and_replay_requires_the_measured_result() {
    use fpline_ledger::ContextId;

    let dir = temp_dir("bd959_review");
    let mut node = ServiceNode::open(ProcessRole::Daemon, &dir, test_world(), [0x42; 32], None).unwrap();
    let mut roles = all_roles();
    roles.insert(ServiceRoleCap::CiGateRunner);
    let ci = node.sessions_mut().issue("review-ci", roles, CallerSurface::InteractiveHuman, "fplined", 1000);
    let (cut, log) = register_reviews(&mut node, &ci, "bd959");
    let raw = log.as_str().unwrap();
    let key = "fpline1:sho.deplocal.1:gate:KA-RB-01:M0:PAIR:g1";
    let args = BTreeMap::from([
        ("gate_id".into(), JsonValue::string("KA-RB-01")),
        ("stage".into(), JsonValue::string("M0")),
        ("outcome".into(), JsonValue::string("PASS")),
        ("commit".into(), JsonValue::string("bd959")),
        ("anchor".into(), cut),
        ("testlog".into(), log.clone()),
    ]);
    let head = node.ledger().head(ContextId::CellGate);
    for (from, to, rule) in [
        ("2026-12-12T00:00:00.000Z", "not-a-date", "V-02"),
        ("2026-12-12T00:00:00.000Z", "2026-02-30T00:00:00.000Z", "V-02"),
        (r#""vt_ns":null"#, r#""vt_ns":"18446744073709551616""#, "V-02"),
        (r#""vt_ns":null"#, r#""vt_ns":"-1""#, "V-02"),
        (r#""vt_ns":null"#, r#""vt_ns":1"#, "V-17"),
        (r#""decision":"none""#, r#""decision":"bad decision""#, "V-02"),
        (r#""decision":"none""#, r#""decision":"missed""#, "V-10"),
        (r#""decision":"none""#, r#""decision":"caught""#, "V-10"),
        (r#","src":"spec:BD-076""#, "", "V-19"),
        (r#""src":"spec:BD-076""#, r#""src":"candidate:output""#, "V-19"),
        (r#""src":"spec:BD-076""#, r#""src":null"#, "V-19"),
        (r#""refusal":null"#, r#""refusal":{"code":"FPLINE-REF-515","title":"WrongTitle"}"#, "V-09"),
        (r#""tolerance_id":null"#, r#""tolerance_id":"1e-3""#, "V-08"),
    ] {
        let changed = raw.replacen(from, to, 1);
        assert_ne!(changed, raw, "{from}");
        let mut bad = args.clone();
        bad.insert("testlog".into(), JsonValue::string(changed));
        let (exit, response) = call(&mut node, &ci, "gate.register", bad, Some(key));
        assert_eq!(exit, ExitCode::Verification, "{response:?}");
        let refusal = response.get("refusal").unwrap();
        assert_eq!(refusal.get("code").unwrap().as_str(), Some("FPLINE-REF-504"));
        let why = refusal.get("why").unwrap().as_str().unwrap();
        assert!(why.contains(&format!("log_invalid:{rule}")), "{why}");
        assert_eq!(node.ledger().head(ContextId::CellGate), head);
    }
    use fpline_formats::testlog::{self, Record, Value, encode_sorted_json};
    let rows = testlog::decode(raw.as_bytes()).unwrap();
    let mutate = |index: usize, fields: BTreeMap<String, Value>| {
        let mut updated = rows.clone();
        let mut fields = fields;
        let inputs = encode_sorted_json(&fields["inputs"]).unwrap();
        fields.insert("inputs_digest".into(), Value::string(format!("blake3:{}", fpline_core::hash::hash(&inputs).to_hex())));
        updated[index] = Record::from_fields(fields).unwrap();
        let mut request = args.clone();
        request.insert("testlog".into(), JsonValue::string(String::from_utf8(testlog::encode(&updated).unwrap()).unwrap()));
        request
    };
    let fields = |index: usize| -> BTreeMap<String, Value> {
        testlog::KEYS.into_iter().map(|key| (key.into(), rows[index].get(key).unwrap().clone())).collect()
    };
    let mut cases = Vec::new();
    for role in ["commit", "stack_lock", "registry", "fixtures"] {
        let mut start = fields(0);
        let Some(Value::Object(inputs)) = start.get_mut("inputs") else { panic!("missing manifest") };
        inputs.retain(|(k, _)| k != role);
        cases.push((mutate(0, start), "V-02"));
    }
    let mut comparison = fields(1);
    let witness = comparison["inputs"].get("witness").unwrap().clone();
    let replay = comparison["observed"].get("v").unwrap().clone();
    comparison.insert("expected".into(), Value::Object(vec![
        ("t".into(), Value::string("bool")), ("v".into(), Value::Bool(true)),
        ("src".into(), Value::string("spec:BD-076")),
    ]));
    comparison.insert("observed".into(), Value::Object(vec![
        ("t".into(), Value::string("bool")), ("v".into(), Value::Bool(witness == replay)),
    ]));
    cases.push((mutate(1, comparison.clone()), "V-18"));
    let mut swapped = comparison.clone();
    swapped.insert("inputs".into(), Value::Object(vec![
        ("replay".into(), fields(2)["observed"].get("v").unwrap().clone()),
        ("witness".into(), witness.clone()),
    ]));
    cases.push((mutate(1, swapped), "V-18"));
    comparison.insert("inputs".into(), Value::Object(vec![
        ("replay".into(), replay), ("witness".into(), witness),
    ]));
    for key in ["observed", "expected"] {
        let mut wrong = comparison.clone();
        let Some(Value::Object(obj)) = wrong.get_mut(key) else { panic!("missing comparison") };
        obj.iter_mut().find(|(name, _)| name == "v").unwrap().1 = Value::Bool(false);
        cases.push((mutate(1, wrong), "V-18"));
    }
    for (bad, rule) in cases {
        let (exit, response) = call(&mut node, &ci, "gate.register", bad, Some(key));
        assert_eq!(exit, ExitCode::Verification, "{response:?}");
        let refusal = response.get("refusal").unwrap();
        assert_eq!(refusal.get("code").unwrap().as_str(), Some("FPLINE-REF-504"));
        let why = refusal.get("why").unwrap().as_str().unwrap();
        assert!(why.contains(&format!("log_invalid:{rule}")), "{why}");
        assert_eq!(node.ledger().head(ContextId::CellGate), head);
    }
    let positive = mutate(1, comparison);
    let (exit, receipt) = call(&mut node, &ci, "gate.register", positive.clone(), Some(key));
    assert_eq!(exit, ExitCode::Ok, "{receipt:?}");
    let data = receipt.get("data").unwrap();
    assert_eq!(data.get("log_evidence").and_then(JsonValue::as_str), Some("review_testlog"));
    let id = data.get("record_id").unwrap();
    let registered = node.ledger().head(ContextId::CellGate);
    assert_eq!(registered.seq, head.seq + 1);
    let (exit, shown) = call(&mut node, &ci, "gate.show", BTreeMap::from([("gate_id".into(), id.clone())]), None);
    assert_eq!(exit, ExitCode::Ok);
    let details = shown.get("data").unwrap();
    assert_eq!(details.get("log_evidence"), data.get("log_evidence"));
    assert_eq!(details.get("log_error"), Some(&JsonValue::Null));
    let raw = positive["testlog"].as_str().unwrap();
    assert_eq!(details.get("log_digest"), Some(&JsonValue::string(fpline_core::hash::hash(raw.as_bytes()).to_hex())));
    for field in ["cas_root", "witness_digest", "verdict_digest"] {
        let pin = details.get(field).unwrap();
        let (exit, reply) = call(&mut node, &ci, "gate.run", BTreeMap::from([
            ("from_record".into(), id.clone()), ("expected_digest".into(), pin.clone()),
        ]), None);
        if field == "verdict_digest" {
            assert_eq!(exit, ExitCode::Ok, "{reply:?}");
            let replay = reply.get("data").unwrap();
            assert_eq!(replay.get("reproduced"), Some(&JsonValue::Bool(true)));
            assert_eq!(replay.get("verification_mode").and_then(JsonValue::as_str), Some("review_pair"));
            assert_eq!(replay.get("log_evidence"), data.get("log_evidence"));
        } else {
            assert_eq!(exit, ExitCode::Authorization, "{reply:?}");
            assert_eq!(reply.get("refusal").unwrap().get("code").unwrap().as_str(), Some("FPLINE-REF-614"));
        }
        assert_eq!(node.ledger().head(ContextId::CellGate), registered);
    }
}

#[cfg(feature = "m0")]
#[test]
fn current_review_needs_retained_inputs_and_the_latest_same_cut_witness() {
    let dir = temp_dir("bd959_current");
    let mut node = ServiceNode::open(ProcessRole::Daemon, &dir, test_world(), [0x72; 32], None).unwrap();
    let mut roles = all_roles();
    roles.insert(ServiceRoleCap::CiGateRunner);
    let ci = node.sessions_mut().issue("review-ci", roles, CallerSurface::InteractiveHuman, "fplined", 1000);
    let (cut, log) = register_reviews(&mut node, &ci, "current959");
    let gate = JsonValue::string("KA-RB-01");
    let query = BTreeMap::from([
        ("gate_id".to_owned(), gate.clone()),
        ("commit".into(), JsonValue::string("current959")),
    ]);
    let mut write = query.clone();
    write.insert("anchor".into(), cut);
    write.insert("outcome".into(), JsonValue::string("PASS"));
    let mut pair = write.clone();
    pair.insert("testlog".into(), log);
    let key = "fpline1:sho.deplocal.1:gate:KA-RB-01:M0:CURRENT:g1";
    let check = |node: &mut ServiceNode, as_of: Option<&JsonValue>, eligible: bool| {
        let mut args = query.clone();
        if let Some(anchor) = as_of { args.insert("as_of".into(), anchor.clone()); }
        let head = node.ledger().head(ContextId::CellGate);
        let (exit, result) = call(node, &ci, "gate.check", args, None);
        assert_eq!(exit, ExitCode::Ok, "{result:?}");
        let data = result.get("data").unwrap();
        assert_eq!(data.get("overall_pass"), Some(&JsonValue::Bool(eligible)), "{data:?}");
        assert_eq!(data.get("satisfied_stages"), Some(&JsonValue::unsigned(u64::from(eligible))));
        assert_eq!(head, node.ledger().head(ContextId::CellGate));
    };
    let (exit, reviews) = call(&mut node, &ci, "gate.show", BTreeMap::from([("gate_id".into(), gate)]), None);
    assert_eq!(exit, ExitCode::Ok);
    let JsonValue::Array(children) = reviews.get("data").unwrap().get("records").unwrap() else { panic!("missing reviews") };
    assert_eq!(children.len(), 2);
    let root = |row: &JsonValue| fpline_core::Digest::parse_hex(row.get("cas_root").unwrap().as_str().unwrap()).unwrap();
    let child_manifest = node.cas().root_path(root(&children[0]));
    let parked = dir.join("child-manifest");
    let head = node.ledger().head(ContextId::CellGate);
    fs::rename(&child_manifest, &parked).unwrap();
    let (exit, refused) = call(&mut node, &ci, "gate.register", pair.clone(), Some(key));
    assert_eq!(exit, ExitCode::Verification, "{refused:?}");
    assert_eq!(head, node.ledger().head(ContextId::CellGate));
    fs::rename(&parked, &child_manifest).unwrap();
    let (exit, receipt) = call(&mut node, &ci, "gate.register", pair, Some(key));
    assert_eq!(exit, ExitCode::Ok, "{receipt:?}");
    let registered = receipt.get("anchor").unwrap();
    let data = receipt.get("data").unwrap();
    let replay = BTreeMap::from([("from_record".to_owned(), data.get("record_id").unwrap().clone())]);
    check(&mut node, None, true);
    for manifest in [child_manifest, node.cas().root_path(root(data))] {
        fs::rename(&manifest, &parked).unwrap();
        check(&mut node, None, false);
        let (exit, missing) = call(&mut node, &ci, "gate.run", replay.clone(), None);
        assert_eq!(exit, ExitCode::Authorization, "{missing:?}");
        assert_eq!(missing.get("refusal").unwrap().get("code").unwrap().as_str(), Some("FPLINE-REF-614"));
        fs::rename(&parked, &manifest).unwrap();
        check(&mut node, None, true);
    }

    write.insert("subject".into(), JsonValue::string("subject:KA-RB-01/M0"));
    write.insert("stage".into(), JsonValue::string("M0/nopr"));
    for (index, sibling) in [
        Some(("subject", "other")), Some(("scope", "other")),
        Some(("commit", "other")), Some(("profile", "other")),
        Some(("filing_cohort_digest", "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa")),
        None,
    ].into_iter().enumerate() {
        let mut child = write.clone();
        if let Some((field, value)) = sibling { child.insert(field.into(), JsonValue::string(value)); }
        let key = format!("fpline1:sho.deplocal.1:gate:KA-RB-01:M0:NEW:g{index}");
        let (exit, reply) = call(&mut node, &ci, "gate.register", child, Some(&key));
        assert_eq!(exit, ExitCode::Ok, "{reply:?}");
        check(&mut node, None, sibling.is_some());
    }
    check(&mut node, Some(registered), true);
    let (exit, historical) = call(&mut node, &ci, "gate.run", replay, None);
    assert_eq!(exit, ExitCode::Ok, "{historical:?}");
    assert_eq!(historical.get("data").unwrap().get("reproduced"), Some(&JsonValue::Bool(true)));
    assert_eq!(historical.get("data").unwrap().get("verdict_digest"), data.get("verdict_digest"));
}

fn ledger_failure_args(reason: &str) -> BTreeMap<String, JsonValue> {
    BTreeMap::from([
        ("gate_id".into(), JsonValue::string("GATE-RB-04")),
        ("stage".into(), JsonValue::string("M0")),
        ("outcome".into(), JsonValue::string("FAIL")),
        ("subject".into(), JsonValue::string("M0")),
        ("reason".into(), JsonValue::string(reason)),
    ])
}

#[test]
fn acknowledged_gate_history_is_checked_before_repair_and_before_restart_publication() {
    let ctx = ContextId::CellGate;
    for shorter in [true, false] {
        let dir = temp_dir("bd023_published_head");
        let open = || ServiceNode::open(ProcessRole::Daemon, &dir, test_world(), [0x23; 32], None);
        let mut node = open().unwrap();
        let mut roles = all_roles();
        roles.insert(ServiceRoleCap::CiGateRunner);
        let ci = node.sessions_mut().issue("ci", roles, CallerSurface::InteractiveHuman, "fplined", 1000);
        let mut latest = String::new();
        for n in 1..=2 {
            let key = format!("fpline1:sho.deplocal.1:gate:m0:GATE-RB-04:loss:g{n}");
            let (exit, env) = call(&mut node, &ci, "gate.register", ledger_failure_args("check"), Some(&key));
            assert_eq!(exit, ExitCode::Ok, "{env:?}");
            latest = env.get("anchor").unwrap().as_str().unwrap().to_owned();
            assert_eq!(node.ledger().head(ctx).seq, n);
        }
        let query = BTreeMap::from([("anchor".into(), JsonValue::string(&latest))]);
        let (exit, prior) = call(&mut node, &ci, "anchor.show", query.clone(), None);
        assert_eq!(exit, ExitCode::Ok, "{prior:?}");
        let head = node.ledger().head(ctx);
        let path = node.ledger().active_segment_path(ctx);
        let saved = dir.join("retained.seg");
        let original = fs::read(&path).unwrap();
        let mut history = node.ledger().batches_for(ctx).to_vec();
        if shorter {
            history.pop();
        } else {
            history[1].batch_id = "different-second-batch".into();
        }
        let (replacement, _) = fpline_ledger::encode_segment(ctx, &history, 2).unwrap();
        fs::rename(&path, &saved).unwrap();
        fs::write(&path, &replacement).unwrap();
        let args = BTreeMap::from([("context".into(), JsonValue::string("CELL-GATE"))]);
        let (exit, env) = call(&mut node, &ci, "log.verify", args.clone(), None);
        assert_eq!(exit, ExitCode::Ok, "{env:?}");
        let report = env.get("data").unwrap();
        assert_eq!(report.get("damage_class"), Some(&JsonValue::string("F2(c):recorded_loss")));
        assert_eq!(report.get("damaged_seq"), Some(&JsonValue::unsigned(2)));
        assert_eq!(report.get("auto_repaired"), Some(&JsonValue::Bool(false)));
        let key = "fpline1:sho.deplocal.1:rep:CELL-GATE:loss:prepare:g1";
        let (exit, refused) = call(&mut node, &ci, "repair.prepare", args, Some(key));
        assert_eq!(exit, ExitCode::Degraded, "{refused:?}");
        assert_eq!(refused.get("refusal").unwrap().get("code"), Some(&JsonValue::string("FPLINE-REF-542")));
        assert_eq!(node.ledger().head(ctx), head);
        drop(node);
        let keys = dir.join("idempotency/idempotency.json");
        let receipts = fs::read(&keys).unwrap();
        let archive_size = || fs::read_dir(dir.join("ops")).unwrap().count();
        let count = archive_size();
        let error = open().err().expect("startup must refuse an unexplained change to a served cut");
        assert!(error.contains("CELL-GATE") && error.contains("FPLINE-REF-542"), "{error}");
        assert_eq!(archive_size(), count);
        assert_eq!(fs::read(&keys).unwrap(), receipts);
        assert_eq!(fs::read(&path).unwrap(), replacement);
        assert_eq!(fs::read(&saved).unwrap(), original);

        // Now lose the latest numbered archive as well. The preceding cut
        // must not become authoritative or allow reuse of the second ID.
        let entry = dir.join("ops").join(format!("{latest}.json"));
        let copy = dir.join("published.anchor");
        let archive = fs::read(&entry).unwrap();
        assert_eq!(fs::read(&copy).unwrap(), archive);
        fs::rename(&entry, dir.join("saved.anchor")).unwrap();
        let error = open().err().expect("a missing archive cannot excuse a rollback");
        assert!(error.contains("CELL-GATE") && error.contains("FPLINE-REF-542"), "{error}");
        assert!(!entry.exists());
        assert_eq!(archive_size(), count - 1);
        assert_eq!(fs::read(&copy).unwrap(), archive);
        assert_eq!(fs::read(&keys).unwrap(), receipts);
        assert_eq!(fs::read(&path).unwrap(), replacement);
        fs::rename(&path, dir.join("diagnosed.seg")).unwrap();
        fs::rename(saved, &path).unwrap();
        let mut recovered = open().unwrap();
        assert_eq!(recovered.ledger().head(ctx), head);
        assert_eq!(fs::read(&entry).unwrap(), archive);
        let ci = recovered.sessions_mut().issue("ci", all_roles(), CallerSurface::InteractiveHuman, "fplined", 1000);
        let (exit, restored) = call(&mut recovered, &ci, "anchor.show", query, None);
        assert_eq!(exit, ExitCode::Ok, "{restored:?}");
        assert_eq!(restored.get("anchor"), prior.get("anchor"));
        assert_eq!(restored.get("data"), prior.get("data"));
        drop(recovered);
        assert_eq!(open().unwrap().ledger().head(ctx), head);
        assert_eq!(fs::read(&entry).unwrap(), archive);
    }
}

#[test]
fn published_cut_rejects_corrupt_foreign_and_conflicting_copies_and_upgrades_legacy_stores() {
    use fpline_ledger::anchor::{decode_stored_anchor_json, encode_stored_anchor_json};

    let dir = temp_dir("bd023_anchor_conflict");
    let open = || ServiceNode::open(ProcessRole::Daemon, &dir, test_world(), [0x36; 32], None);
    let mut node = open().unwrap();
    let user = node.sessions_mut().issue("op", all_roles(), CallerSurface::InteractiveHuman, "fplined", 1000);
    let (exit, view) = call(&mut node, &user, "anchor.show", BTreeMap::new(), None);
    assert_eq!(exit, ExitCode::Ok, "{view:?}");
    let id = view.get("anchor").unwrap().as_str().unwrap();
    drop(node);
    let entry = dir.join("ops").join(format!("{id}.json"));
    let copy = dir.join("published.anchor");
    let original = fs::read(&entry).unwrap();
    let world = test_world().to_string();
    let (observed, mut anchor) = decode_stored_anchor_json(&original, id, &world).unwrap();
    let foreign = encode_stored_anchor_json(&anchor, observed, "sho.deplocal.2").unwrap();
    anchor.policy_epoch += 1;
    let conflict = encode_stored_anchor_json(&anchor, observed, &world).unwrap();
    assert!(decode_stored_anchor_json(&conflict, id, &world).is_some());
    fs::rename(&copy, dir.join("saved.anchor")).unwrap();
    for (name, invalid) in [("corrupt", b"{}".to_vec()), ("foreign", foreign), ("conflict", conflict)] {
        fs::write(&copy, &invalid).unwrap();
        let error = open().err().expect("invalid copy cannot authorize publication");
        assert!(error.contains("FPLINE-REF-542"), "{name} {error}");
        assert_eq!(fs::read(&entry).unwrap(), original);
        assert_eq!(fs::read(&copy).unwrap(), invalid);
        fs::rename(&copy, dir.join(name)).unwrap();
    }
    // Stores predating the independent copy have only the numbered archive.
    let mut node = open().unwrap();
    let user = node.sessions_mut().issue("op", all_roles(), CallerSurface::InteractiveHuman, "fplined", 1000);
    let (exit, next) = call(&mut node, &user, "anchor.show", BTreeMap::new(), None);
    assert_eq!(exit, ExitCode::Ok, "{next:?}");
    let next = next.get("anchor").unwrap().as_str().unwrap();
    assert_ne!(next, id);
    assert_eq!(fs::read(&copy).unwrap(), fs::read(dir.join("ops").join(format!("{next}.json"))).unwrap());
    assert_eq!(fs::read(&entry).unwrap(), original);
}

#[test]
fn interrupted_publication_recovers_the_committed_gate_once_even_if_the_copy_lags() {
    let dir = temp_dir("bd023_interrupted_copy");
    let open = || ServiceNode::open(ProcessRole::Daemon, &dir, test_world(), [0x37; 32], None).unwrap();
    let issue = |node: &mut ServiceNode| node.sessions_mut().issue(
        "ci", BTreeSet::from([ServiceRoleCap::CiGateRunner, ServiceRoleCap::PublicRead]),
        CallerSurface::Service, "fplined", 1000,
    );
    let mut node = open();
    let ci = issue(&mut node);
    let copy = dir.join("published.anchor");
    let older = dir.join("older.anchor");
    fs::rename(&copy, &older).unwrap();
    // An actual directory in the way of the second atomic rename forces
    // the failure after the new immutable entry has become durable.
    fs::create_dir(&copy).unwrap();
    let key = "fpline1:sho.deplocal.1:gate:m0:GATE-RB-04:interrupted:g1";
    let args = ledger_failure_args("interrupted publication");
    let (exit, refused) = call(&mut node, &ci, "gate.register", args.clone(), Some(key));
    assert_eq!(exit, ExitCode::Indeterminate, "{refused:?}");
    assert_eq!(refused.get("refusal").unwrap().get("code"), Some(&JsonValue::string("FPLINE-REF-505")));
    let committed = node.ledger().head(ContextId::CellGate);
    assert_eq!(committed.seq, 1);
    let archive = fs::read_dir(dir.join("ops")).unwrap().map(|p| p.unwrap().path())
        .filter(|p| p.file_stem().unwrap().to_string_lossy().starts_with("anc_")).max().unwrap();
    let bytes = fs::read(&archive).unwrap();
    let id = archive.file_stem().unwrap().to_str().unwrap();
    let (_, cut) = fpline_ledger::anchor::decode_stored_anchor_json(&bytes, id, &test_world().to_string()).unwrap();
    assert_eq!(cut.contexts[&ContextId::CellGate], committed);
    drop(node);
    fs::rename(&copy, dir.join("blocked-copy")).unwrap();
    fs::rename(older, &copy).unwrap();
    let mut node = open();
    let ci = issue(&mut node);
    let (exit, retry) = call(&mut node, &ci, "gate.register", args, Some(key));
    assert_eq!(exit, ExitCode::Ok, "{retry:?}");
    assert_eq!(retry.get("data").unwrap().get("already_prepared"), Some(&JsonValue::Bool(true)));
    assert_eq!(node.ledger().head(ContextId::CellGate), committed);
    let next = retry.get("anchor").unwrap().as_str().unwrap();
    assert_ne!(next, id);
    assert_eq!(fs::read(&copy).unwrap(), fs::read(dir.join("ops").join(format!("{next}.json"))).unwrap());
    assert_eq!(fs::read(&archive).unwrap(), bytes);
}

#[test]
fn reviewed_gate_retirement_cannot_transfer_a_lead_decision_to_a_reused_key() {
    let dir = temp_dir("bd023_reviewed");
    let open = || ServiceNode::open(ProcessRole::Daemon, &dir, test_world(), [0x42; 32], None);
    let issue = |node: &mut ServiceNode| node.sessions_mut().issue(
        "ci", BTreeSet::from([ServiceRoleCap::CiGateRunner, ServiceRoleCap::PublicRead]),
        CallerSurface::Service, "fplined", 1000,
    );
    let mut node = open().unwrap();
    let ci = issue(&mut node);
    let lead = node.sessions_mut().issue(
        "lead", BTreeSet::from([ServiceRoleCap::LeadDecision, ServiceRoleCap::PublicRead]),
        CallerSurface::InteractiveHuman, "fplined", 1000,
    );
    let key = "fpline1:sho.deplocal.1:gate:m0:GATE-RB-04:review:g1";
    let args = ledger_failure_args("requires a lead decision");
    let (exit, first) = call(&mut node, &ci, "gate.register", args.clone(), Some(key));
    assert_eq!(exit, ExitCode::Ok, "{first:?}");
    let first = first.get("data").unwrap();
    assert_eq!(first.get("ob_m0_stop_open"), Some(&JsonValue::Bool(true)));
    let old_id = first.get("record_id").unwrap();
    let (exit, stop) = call(&mut node, &lead, "gate.decision.register", BTreeMap::from([
        ("cite".into(), old_id.clone()),
        ("decision".into(), JsonValue::string("stop")),
        ("reason".into(), JsonValue::string("acknowledge the first failure")),
    ]), Some("fpline1:sho.deplocal.1:dec:m0:GATE-RB-04:ack:g1"));
    assert_eq!(exit, ExitCode::Ok, "{stop:?}");
    assert_eq!(stop.get("data").unwrap().get("ob_m0_stop_open"), Some(&JsonValue::Bool(false)));

    let ctx = ContextId::CellGate;
    let path = node.ledger().active_segment_path(ctx);
    let bytes = fs::read(&path).unwrap();
    let disposition = fpline_ledger::F2Disposition::StoppedPossiblyCommitted {
        context: ctx, verified_prefix_seq: 0, verified_head_digest: fpline_ledger::ContextHead::GENESIS.digest,
        damaged_seq: 1, source_digest: fpline_core::hash::hash(&bytes),
        reason: "test input requesting retirement of first failure".into(),
    };
    let affected = vec![stop.get("anchor").unwrap().as_str().unwrap().to_owned()];
    let plan = node.ledger_mut().repair_prepare(ctx, &disposition, affected).unwrap();
    let switched = node.ledger_mut().repair_run(&plan, plan.plan_digest).unwrap();
    assert_eq!(switched.restored_head, fpline_ledger::ContextHead::GENESIS);
    let active = node.ledger().active_segment_path(ctx);
    let empty = fs::read(&active).unwrap();
    drop(node);

    // Stop after generation switch, before anchor publication. Neither the
    // generation number alone nor a damaged retirement can authorize recovery.
    let proof = path.with_file_name(format!("gen-{:06}.retirement", switched.new_generation));
    let retained = dir.join("retained.retirement");
    fs::rename(&proof, &retained).unwrap();
    assert!(open().err().unwrap().contains("FPLINE-REF-542"));
    fs::write(&proof, [0; 32]).unwrap();
    assert!(open().err().unwrap().contains("FPLINE-REF-542"));
    fs::rename(&proof, dir.join("corrupt.retirement")).unwrap();
    fs::rename(retained, proof).unwrap();
    let mut node = open().unwrap();
    let ci = issue(&mut node);
    let (exit, fresh) = call(&mut node, &ci, "gate.register", args.clone(), Some(key));
    assert_eq!(exit, ExitCode::Ok, "{fresh:?}");
    let data = fresh.get("data").unwrap();
    assert_ne!(data.get("record_id").unwrap(), old_id);
    assert_eq!(data.get("ob_m0_stop_open"), Some(&JsonValue::Bool(true)));
    assert_eq!(data.get("already_prepared"), Some(&JsonValue::Bool(false)));
    assert_eq!(fs::read(path).unwrap(), bytes);
    drop(node);
    let mut node = open().unwrap();
    let ci = issue(&mut node);
    let (exit, retry) = call(&mut node, &ci, "gate.register", args, Some(key));
    assert_eq!(exit, ExitCode::Ok, "{retry:?}");
    let replay = retry.get("data").unwrap();
    assert_eq!(replay.get("record_id"), data.get("record_id"));
    assert_eq!(replay.get("already_prepared"), Some(&JsonValue::Bool(true)));
    assert_eq!(node.ledger().head(ctx).seq, 1);
    drop(node);

    // The retirement still exists, but a later submission in this generation
    // has its own published anchor. Rolling it back needs a new review.
    let current = dir.join("current.seg");
    fs::rename(&active, &current).unwrap();
    fs::write(&active, &empty).unwrap();
    assert!(open().err().unwrap().contains("FPLINE-REF-542"));
    assert_eq!(fs::read(&active).unwrap(), empty);
    fs::rename(&active, dir.join("rolled-back.seg")).unwrap();
    fs::rename(current, active).unwrap();
    assert_eq!(open().unwrap().ledger().head(ctx).seq, 1);
}

#[cfg(feature = "m0")]
#[test]
fn gate_retries_recover_the_ledger_winner_over_a_well_formed_stale_table() {
    use fpline_envelope::wire_args::{encode_idempotency_table_json, parse_idempotency_table_json};

    let dir = temp_dir("bd959_stale_retry");
    let open = || {
        let mut node = ServiceNode::open(ProcessRole::Daemon, &dir, test_world(), [0x37; 32], None).unwrap();
        let mut roles = all_roles();
        roles.insert(ServiceRoleCap::CiGateRunner);
        let ci = node.sessions_mut().issue("review:ci", roles, CallerSurface::InteractiveHuman, "fplined", 1000);
        (node, ci)
    };
    let (mut node, ci) = open();
    let (cut, log) = register_reviews(&mut node, &ci, "retry959");
    let args = BTreeMap::from([
        ("gate_id".to_owned(), JsonValue::string("KA-RB-01")),
        ("anchor".into(), cut),
        ("testlog".into(), log),
        ("commit".into(), JsonValue::string("retry959")),
        ("outcome".into(), JsonValue::string("PASS")),
    ]);
    let key = "fpline1:sho.deplocal.1:gate:KA-RB-01:M0:RETRY:g1";
    let (exit, receipt) = call(&mut node, &ci, "gate.register", args.clone(), Some(key));
    assert_eq!(exit, ExitCode::Ok, "{receipt:?}");
    let id = receipt.get("data").unwrap().get("record_id").unwrap();
    let head = node.ledger().head(ContextId::CellGate);
    drop(node);
    let path = dir.join("idempotency").join("idempotency.json");
    let read = || parse_idempotency_table_json(&fs::read(&path).unwrap()).unwrap();
    let expected = read();
    let scoped = expected.keys().find(|k| k.ends_with(key)).unwrap();
    let winner = expected.get(scoped).unwrap();
    assert_eq!(Some(winner.status_ref.as_str()), id.as_str());
    let other = expected.values().find(|r| r.key != *scoped).unwrap();

    // Substitute one field at a time with another genuine receipt's value.
    // No failed attempt is allowed to overwrite the recovered first writer.
    for field in ["request", "principal", "reference", "outcome", "missing"] {
        let mut stale = expected.clone();
        let entry = stale.get_mut(scoped).unwrap();
        match field {
            "request" => entry.request_digest.clone_from(&other.request_digest),
            "principal" => entry.origin_principal = "another-ci".into(),
            "reference" => entry.status_ref.clone_from(&other.status_ref),
            "outcome" => entry.outcome_json.clone_from(&other.outcome_json),
            _ => { stale.remove(scoped); }
        }
        assert_ne!(stale, expected);
        fs::write(&path, encode_idempotency_table_json(&stale).unwrap()).unwrap();
        let (mut node, ci) = open();
        let mut different = args.clone();
        different.insert("reason".into(), JsonValue::string("competing request"));
        let (exit, conflict) = call(&mut node, &ci, "gate.register", different, Some(key));
        assert_eq!(exit, ExitCode::Conflict, "{field}: {conflict:?}");
        let (exit, retry) = call(&mut node, &ci, "gate.register", args.clone(), Some(key));
        assert_eq!(exit, ExitCode::Ok, "{field}: {retry:?}");
        let data = retry.get("data").unwrap();
        assert_eq!(data.get("already_prepared"), Some(&JsonValue::Bool(true)));
        assert_eq!(data.get("record_id"), Some(id));
        assert_eq!(data.get("outcome_json").and_then(JsonValue::as_str), Some(winner.outcome_json.as_str()));
        assert_eq!(node.ledger().head(ContextId::CellGate), head);
        assert_eq!(read(), expected, "repair the durable table after {field}");
    }

    // A syntactically valid extra row must not manufacture an earlier
    // registration. Other families and worlds have independent lifetimes.
    let orphan = key.replace(":g1", ":g2");
    let mut table = expected.clone();
    let mut keep = expected.clone();
    for (name, retained) in [
        (scoped.replace(key, &orphan), false),
        (scoped.replace(":gate:", ":rep:"), true),
        (scoped.replace("sho.deplocal.1", "sho.deplocal.2"), true),
    ] {
        let mut row = winner.clone();
        row.key.clone_from(&name);
        if retained { keep.insert(name.clone(), row.clone()); }
        table.insert(name, row);
    }
    fs::write(&path, encode_idempotency_table_json(&table).unwrap()).unwrap();
    let (mut node, ci) = open();
    let (exit, retry) = call(&mut node, &ci, "gate.register", args.clone(), Some(key));
    assert_eq!(exit, ExitCode::Ok, "{retry:?}");
    assert_eq!(read(), keep);
    let (exit, invalid) = call(&mut node, &ci, "gate.register", BTreeMap::new(), Some(&orphan));
    assert_eq!(exit, ExitCode::Usage, "{invalid:?}");
    assert_eq!(node.ledger().head(ContextId::CellGate), head);
    let (exit, fresh) = call(&mut node, &ci, "gate.register", args.clone(), Some(&orphan));
    assert_eq!(exit, ExitCode::Ok, "{fresh:?}");
    let data = fresh.get("data").unwrap();
    assert_eq!(data.get("already_prepared"), Some(&JsonValue::Bool(false)));
    assert_ne!(data.get("record_id").unwrap(), id);
    assert_eq!(node.ledger().head(ContextId::CellGate).seq, head.seq + 1);

    // Model an explicitly reviewed retirement of just the last batch.
    // Stop after the real generation switch, before the service can flush
    // its retry table. The old segment and the old receipt both still exist.
    let context = ContextId::CellGate;
    let segment = node.ledger().active_segment_path(context);
    let bytes = fs::read(&segment).unwrap();
    let disposition = fpline_ledger::F2Disposition::StoppedPossiblyCommitted {
        context,
        verified_prefix_seq: head.seq,
        verified_head_digest: head.digest,
        damaged_seq: head.seq + 1,
        source_digest: fpline_core::hash::hash(&bytes),
        reason: "BD-959 test input requesting retirement to the preceding gate head".into(),
    };
    let affected = vec![fresh.get("anchor").unwrap().as_str().unwrap().to_owned()];
    let plan = node.ledger_mut().repair_prepare(context, &disposition, affected).unwrap();
    let switched = node.ledger_mut().repair_run(&plan, plan.plan_digest).unwrap();
    assert_eq!(switched.restored_head, head);
    assert_eq!(switched.retained_old_segment, segment);
    drop(node);
    assert_eq!(fs::read(&segment).unwrap(), bytes);
    assert_eq!(read()[&scoped.replace(key, &orphan)].status_ref, data.get("record_id").unwrap().as_str().unwrap());

    let (mut node, ci) = open();
    let (exit, invalid) = call(&mut node, &ci, "gate.register", BTreeMap::new(), Some(&orphan));
    assert_eq!(exit, ExitCode::Usage, "retired key must be fresh: {invalid:?}");
    let (exit, replay) = call(&mut node, &ci, "gate.register", args, Some(key));
    assert_eq!(exit, ExitCode::Ok, "{replay:?}");
    let retained = replay.get("data").unwrap();
    assert_eq!(retained.get("already_prepared"), Some(&JsonValue::Bool(true)));
    assert_eq!(retained.get("record_id"), Some(id));
    assert_eq!(node.ledger().head(context), head);
    assert_eq!(read(), keep);
}

#[cfg(feature = "m0")]
#[test]
fn review_recovery_keeps_only_the_committed_request_across_write_failures_and_lost_reply() {
    for block_anchor in [false, true] {
        for (first, second) in [("a", "b"), ("b", "a")] {
            let dir = temp_dir("bd959_restart");
            let open = || {
                let mut node = ServiceNode::open(ProcessRole::Daemon, &dir, test_world(), [0x34; 32], None).unwrap();
                let mut roles = all_roles();
                roles.insert(ServiceRoleCap::CiGateRunner);
                let ci = node.sessions_mut().issue("review-ci", roles, CallerSurface::InteractiveHuman, "fplined", 1000);
                (node, ci)
            };
            let (mut node, ci) = open();
            let (cut, log) = register_reviews(&mut node, &ci, "restart959");
            let request = |label: &str| BTreeMap::from([
                ("gate_id".to_owned(), JsonValue::string("KA-RB-01")),
                ("anchor".into(), cut.clone()),
                ("testlog".into(), log.clone()),
                ("commit".into(), JsonValue::string("restart959")),
                ("outcome".into(), JsonValue::string("PASS")),
                ("reason".into(), JsonValue::string(label)),
            ]);
            let key = "fpline1:sho.deplocal.1:gate:KA-RB-01:M0:RESTART:g1";
            let before = node.ledger().head(ContextId::CellGate);
            let roots = node.cas().published_roots().clone();

            // Fail the competing request before CAS publication. Another
            // holder of the journal lock stops the store's first write, even
            // as root. An occupied journal name would not: the store takes
            // the next free one.
            let journal = fs::File::open(node.cas().root_dir().join("journal")).unwrap();
            journal.try_lock().unwrap();
            let (exit, rejected) = call(&mut node, &ci, "gate.register", request(second), Some(key));
            assert_eq!(exit, ExitCode::Degraded, "{rejected:?}");
            assert_eq!(rejected.get("refusal").unwrap().get("code").unwrap().as_str(), Some("FPLINE-REF-542"));
            assert_eq!(node.cas().published_roots(), &roots);
            assert_eq!(node.ledger().head(ContextId::CellGate), before);
            drop(node);
            journal.unlock().unwrap();

            // Now permit CAS publication but prevent the segment replacement.
            // A retained object alone cannot reserve the key or earn a PASS.
            let (mut node, ci) = open();
            assert_eq!(node.ledger().head(ContextId::CellGate), before);
            let segment = node.ledger().active_segment_path(ContextId::CellGate);
            let saved = dir.join("committed-segment");
            fs::rename(&segment, &saved).unwrap();
            fs::create_dir(&segment).unwrap();
            let (exit, rejected) = call(&mut node, &ci, "gate.register", request(second), Some(key));
            assert_eq!(exit, ExitCode::Degraded, "{rejected:?}");
            assert_eq!(rejected.get("refusal").unwrap().get("code").unwrap().as_str(), Some("FPLINE-REF-542"));
            assert_eq!(node.cas().published_roots().difference(&roots).count(), 1);
            assert_eq!(node.ledger().head(ContextId::CellGate), before);
            drop(node);
            fs::rename(&segment, dir.join("blocked-segment")).unwrap();
            fs::rename(saved, segment).unwrap();

            let (mut node, ci) = open();
            assert_eq!(node.ledger().head(ContextId::CellGate), before);
            let (exit, report) = call(&mut node, &ci, "gate.check", BTreeMap::from([
                ("gate_id".into(), JsonValue::string("KA-RB-01")),
                ("commit".into(), JsonValue::string("restart959")),
            ]), None);
            assert_eq!(exit, ExitCode::Ok, "{report:?}");
            assert_eq!(report.get("data").unwrap().get("satisfied_stages"), Some(&JsonValue::unsigned(0)));
            if block_anchor {
                let (exit, world) = call(&mut node, &ci, "world.show", BTreeMap::new(), None);
                assert_eq!(exit, ExitCode::Ok);
                let current = world.get("anchor").unwrap().as_str().unwrap();
                let next = current.strip_prefix("anc_").unwrap().parse::<u64>().unwrap() + 1;
                let obstacle = dir.join("ops").join(format!("anc_{next:016}.json"));
                fs::create_dir(&obstacle).unwrap();
                let (exit, response) = call(&mut node, &ci, "gate.register", request(first), Some(key));
                assert_eq!(exit, ExitCode::Indeterminate, "{response:?}");
                let refusal = response.get("refusal").unwrap();
                assert_eq!(refusal.get("code").unwrap().as_str(), Some("FPLINE-REF-505"));
                assert!(refusal.get("why").unwrap().as_str().unwrap().contains("anchor publish failed"));
                fs::rename(obstacle, dir.join("blocked-anchor")).unwrap();
            } else {
                // No receipt is available to the caller. Recovery must start
                // with the original request and cannot use a returned ID.
                drop(node.dispatch(ServiceRequest {
                    credential: ci.clone(), peer_uid: 1000, audience: "fplined".into(),
                    verb: "gate.register".into(), args: request(first), idempotency_key: Some(key.into()),
                }));
            }
            let committed = node.ledger().head(ContextId::CellGate);
            assert_eq!(committed.seq, before.seq + 1);
            drop(node);
            let (mut node, ci) = open();
            assert_eq!(node.ledger().head(ContextId::CellGate), committed);
            let (exit, conflict) = call(&mut node, &ci, "gate.register", request(second), Some(key));
            assert_eq!(exit, ExitCode::Conflict, "{conflict:?}");
            assert_eq!(conflict.get("refusal").unwrap().get("code").unwrap().as_str(), Some("FPLINE-REF-560"));
            let (exit, retry) = call(&mut node, &ci, "gate.register", request(first), Some(key));
            assert_eq!(exit, ExitCode::Ok, "{retry:?}");
            let data = retry.get("data").unwrap();
            assert_eq!(data.get("already_prepared"), Some(&JsonValue::Bool(true)));
            let (exit, replay) = call(&mut node, &ci, "gate.run", BTreeMap::from([
                ("from_record".into(), data.get("record_id").unwrap().clone()),
                ("reason".into(), JsonValue::string(first)),
            ]), None);
            assert_eq!(exit, ExitCode::Ok, "{replay:?}");
            assert_eq!(replay.get("data").unwrap().get("reproduced"), Some(&JsonValue::Bool(true)));
            assert_eq!(node.ledger().head(ContextId::CellGate), committed);
        }
    }
}

#[cfg(feature = "m0")]
#[test]
fn wave11_audit_fixes_witness_integrity_and_gate_core12() {
    use fpline_core::hash::{hash, keyed_hash};
    use fpline_forecast::{
        ParsedMerkleProof, ReceiptSignatureVerifier, encode_merkle_proof_frame,
        encode_sth_signed_bytes, merkle_leaf_hash_blake3, real_lane::CALENDAR_2027_START_UNIX,
    };
    use fpline_service::harvester::{HarvestTransport, HarvesterConfig, HarvesterEngine, PinnedCurlTransport};
    use std::sync::Arc;

    // 1. SC-1: parent `<data_dir>/harvester` symlink bypass refused everywhere.
    #[cfg(unix)]
    {
        let base = temp_dir("w11_harv_parent_sym");
        let ext = temp_dir("w11_harv_ext");
        std::fs::create_dir_all(ext.join("outbox")).unwrap();
        std::fs::create_dir_all(ext.join("pending_plans")).unwrap();
        std::os::unix::fs::symlink(&ext, base.join("harvester")).unwrap();
        assert!(fpline_service::daemon::ensure_harvester_dir(&base, Some("outbox"), false).is_err());
        assert!(HarvesterEngine::open(HarvesterConfig::new(base.clone()), vec![], 1_751_328_000).is_err());
        let mut snode = ServiceNode::open(ProcessRole::Daemon, &base, test_world(), [0x11; 32], None).expect("open");
        let mut hr = all_roles();
        hr.insert(ServiceRoleCap::Harvester);
        let hcred = snode.sessions_mut().issue("h-sym", hr, CallerSurface::InteractiveHuman, "fplined", 1000);
        assert!(snode.drain_harvester_outbox().is_err(), "symlinked parent harvester dir must block drain");
        let (se, senv) = call(&mut snode, &hcred, "survey.source.harvest", BTreeMap::from([
            ("source_key".into(), JsonValue::string("src.1")),
            ("endpoint".into(), JsonValue::string("https://example.gov/data.csv")),
        ]), None);
        assert_eq!(se, ExitCode::Degraded, "symlinked parent harvester dir must block staging: {senv:?}");
        // Gap #3: PinnedCurlTransport fails closed on non-zero exit even when stdout has HTTP 200 headers (no Content-Length).
        use std::os::unix::fs::PermissionsExt;
        let fake_curl = ext.join("fake_curl.sh");
        std::fs::write(&fake_curl, "#!/bin/sh\nprintf 'HTTP/1.1 200 OK\\r\\n\\r\\npartial-body'\nexit 18\n").unwrap();
        std::fs::set_permissions(&fake_curl, std::fs::Permissions::from_mode(0o755)).unwrap();
        let ct = PinnedCurlTransport { curl_bin: fake_curl };
        let cerr = ct.get("https://example.gov/x", "ua/1", 1024).expect_err("curl exit 18 must fail closed");
        assert!(cerr.contains("curl exited"), "got {cerr}");
    }

    let dir = temp_dir("w11_main");
    let mut node = ServiceNode::open(ProcessRole::Daemon, &dir, test_world(), [0x42; 32], None).expect("open");
    let mut r_all = all_roles();
    r_all.insert(ServiceRoleCap::Harvester);
    r_all.insert(ServiceRoleCap::CiGateRunner);
    r_all.insert(ServiceRoleCap::LeadDecision);
    let cred = node.sessions_mut().issue("author-w11", r_all.clone(), CallerSurface::InteractiveHuman, "fplined", 1000);
    let rev_cred = node.sessions_mut().issue("reviewer-w11", r_all, CallerSurface::InteractiveHuman, "fplined", 1000);

    // 2. SC-4: invalid host_class or endpoint rejected BEFORE creating pending_plans files.
    for (hc, ep) in [
        (" federal_bulk ", "https://example.gov/a"),
        ("SEC_EDGAR", "https://example.gov/a"),
        ("ebb.foo", "https://example.gov/a"),
        ("bogus", "https://example.gov/a"),
        ("federal_bulk", "not-a-url"),
    ] {
        let (ex, _) = call(&mut node, &cred, "survey.source.harvest", BTreeMap::from([
            ("source_key".into(), JsonValue::string("src.bad")),
            ("host_class".into(), JsonValue::string(hc)),
            ("endpoint".into(), JsonValue::string(ep)),
        ]), None);
        assert_eq!(ex, ExitCode::Usage, "bad ({hc}, {ep}) must fail 201");
    }
    assert!(std::fs::symlink_metadata(dir.join("harvester").join("pending_plans")).is_err());

    // 3. SC-13: explain.id bare prefixes resolve as id_prefix and FPLINE-REF-+01 is rejected.
    let (bp_e, bp_env) = call(&mut node, &cred, "explain.id", BTreeMap::from([("id".into(), JsonValue::string("cert_"))]), None);
    assert_eq!(bp_e, ExitCode::Ok, "{bp_env:?}");
    assert_eq!(bp_env.get("data").and_then(|d| d.get("kind")), Some(&JsonValue::string("id_prefix")));
    let (pr_e, _) = call(&mut node, &cred, "explain.id", BTreeMap::from([("id".into(), JsonValue::string("FPLINE-REF-+01"))]), None);
    assert_eq!(pr_e, ExitCode::DomainLaw, "FPLINE-REF-+01 must not parse as FPLINE-REF-001");

    // 4. Gap #1 + Wave-12 HIGH #1/#5a: gate.check rejects stale committed registry_digest at canonical
    // stage "M0" with missing_reason="registry_digest_mismatch", accepts canonical positive control,
    // honors real historical --as-of cut (no future CELL-GATE/CELL-DEC/stop leak, envelope anchor pinned),
    // and CAS omits _idem_*.
    let stale_reg = hash(b"stale-gates-registry").to_hex();
    let original = node.ledger().head(fpline_ledger::ContextId::CellGate);
    let mut short = BTreeMap::from([
        ("gate_id".to_owned(), JsonValue::string("KA-RB-01")),
        ("stage".to_owned(), JsonValue::string("M0")),
        ("commit".to_owned(), JsonValue::string("c11")),
    ]);
    let positive_key = "fpline1:sho.deplocal.1:gate:KA-RB-01:M0:C11OK:g0";
    assert_eq!(call(&mut node, &cred, "gate.register", short.clone(), Some(positive_key)).0, ExitCode::Usage);
    short.insert("outcome".into(), JsonValue::string("PASS"));
    let (rejected, refusal) = call(&mut node, &cred, "gate.register", short, Some(positive_key));
    assert_eq!(rejected, ExitCode::Verification, "{refusal:?}");
    assert_eq!(original, node.ledger().head(fpline_ledger::ContextId::CellGate));
    let reviews = register_reviews(&mut node, &cred, "c11");
    let (gr_e, gr_env) = call(&mut node, &cred, "gate.register", BTreeMap::from([
        ("anchor".into(), reviews.0.clone()), ("testlog".into(), reviews.1.clone()),
        ("gate_id".into(), JsonValue::string("KA-RB-01")),
        ("stage".into(), JsonValue::string("M0")),
        ("outcome".into(), JsonValue::string("PASS")),
        ("commit".into(), JsonValue::string("c11")),
        ("registry_digest".into(), JsonValue::string(&stale_reg)),
    ]), Some("fpline1:sho.deplocal.1:gate:KA-RB-01:M0:C11S:g0"));
    assert_eq!(gr_e, ExitCode::Ok, "{gr_env:?}");
    let cas_hex = gr_env.get("data").unwrap().get("cas_root").unwrap().as_str().unwrap();
    let (_, cas_bytes) = node.cas().get_verified(fpline_core::Digest::parse_hex(cas_hex).unwrap()).unwrap();
    assert!(!String::from_utf8_lossy(&cas_bytes).contains("_idem_"), "gate.register CAS must not contain _idem_*");
    let (gc_e, gc_env) = call(&mut node, &cred, "gate.check", BTreeMap::from([
        ("gate_id".into(), JsonValue::string("KA-RB-01")),
        ("commit".into(), JsonValue::string("c11")),
    ]), None);
    assert_eq!(gc_e, ExitCode::Ok, "{gc_env:?}");
    assert_eq!(gc_env.get("data").unwrap().get("satisfied_stages"), Some(&JsonValue::unsigned(0)), "stale registry_digest must exclude witness: {gc_env:?}");
    assert_eq!(gc_env.get("data").unwrap().get("overall_pass"), Some(&JsonValue::Bool(false)));
    let JsonValue::Array(stages) = gc_env.get("data").unwrap().get("stages").unwrap() else { panic!("expected stages array") };
    let JsonValue::Object(st0) = &stages[0] else { panic!("expected stage object") };
    assert_eq!(st0.get("missing_reason"), Some(&JsonValue::string("no_eligible_witness")), "{st0:?}");
    let JsonValue::Array(exs) = st0.get("exclusions").unwrap() else { panic!("expected exclusions array") };
    assert!(exs.iter().any(|x| x.get("reason") == Some(&JsonValue::string("registry_digest_mismatch"))), "expected registry_digest_mismatch exclusion: {st0:?}");
    // The same idempotency key is still available after both refusals.
    let (gp_e, gp_env) = call(&mut node, &cred, "gate.register", BTreeMap::from([
        ("anchor".into(), reviews.0), ("testlog".into(), reviews.1),
        ("gate_id".into(), JsonValue::string("KA-RB-01")),
        ("stage".into(), JsonValue::string("M0")),
        ("outcome".into(), JsonValue::string("PASS")),
        ("commit".into(), JsonValue::string("c11")),
    ]), Some("fpline1:sho.deplocal.1:gate:KA-RB-01:M0:C11OK:g0"));
    assert_eq!(gp_e, ExitCode::Ok, "{gp_env:?}");
    let anc_clean = gp_env.get("anchor").unwrap().as_str().unwrap().to_owned();
    let (gc_ok_e, gc_ok_env) = call(&mut node, &cred, "gate.check", BTreeMap::from([
        ("gate_id".into(), JsonValue::string("KA-RB-01")),
        ("commit".into(), JsonValue::string("c11")),
    ]), None);
    assert_eq!(gc_ok_e, ExitCode::Ok, "{gc_ok_env:?}");
    assert_eq!(gc_ok_env.get("data").unwrap().get("satisfied_stages"), Some(&JsonValue::unsigned(1)), "{gc_ok_env:?}");
    assert_eq!(gc_ok_env.get("data").unwrap().get("overall_pass"), Some(&JsonValue::Bool(true)));
    let (bad_ao, bad_ao_env) = call(&mut node, &cred, "gate.check", BTreeMap::from([("as_of".into(), JsonValue::string("anc_missing"))]), None);
    assert_eq!(bad_ao, ExitCode::Conflict);
    assert_eq!(bad_ao_env.get("refusal").and_then(|r| r.get("code")), Some(&JsonValue::string("FPLINE-REF-561")));

    // 5. Gap #1: cross-stage PASS does NOT lift OB-M0-STOP for KA-RB-01/M0/nopr FAIL; matching stage PASS lifts it.
    let (f_e, f_env) = call(&mut node, &cred, "gate.register", BTreeMap::from([
        ("gate_id".into(), JsonValue::string("KA-RB-01")),
        ("stage".into(), JsonValue::string("M0/nopr")),
        ("outcome".into(), JsonValue::string("FAIL")),
        ("commit".into(), JsonValue::string("c12")),
    ]), Some("fpline1:sho.deplocal.1:gate:KA-RB-01:M0NOPR:C12F:g0"));
    assert_eq!(f_e, ExitCode::Ok);
    let fail_gtr = f_env.get("data").unwrap().get("record_id").unwrap().as_str().unwrap().to_owned();
    let (xs_e, xs_env) = call(&mut node, &cred, "gate.register", BTreeMap::from([
        ("gate_id".into(), JsonValue::string("KA-RB-01")),
        ("stage".into(), JsonValue::string("M0/final")),
        ("outcome".into(), JsonValue::string("PASS")),
        ("commit".into(), JsonValue::string("c12")),
    ]), Some("fpline1:sho.deplocal.1:gate:KA-RB-01:M0FIN:C12P:g0"));
    assert_eq!(xs_e, ExitCode::Ok);
    assert_eq!(xs_env.get("data").unwrap().get("delivery_stopped"), Some(&JsonValue::Bool(true)));
    let (bad_lift, bad_lift_env) = call(&mut node, &cred, "gate.decision.register", BTreeMap::from([
        ("decision".into(), JsonValue::string("resume")),
        ("cite".into(), JsonValue::string(&fail_gtr)),
        ("reason".into(), JsonValue::string("cross-stage lift attempt")),
        ("lift_stop".into(), JsonValue::Bool(true)),
    ]), Some("fpline1:sho.deplocal.1:dec:m0:KA-RB-01:C12X:g0"));
    assert_eq!(bad_lift, ExitCode::DomainLaw, "M0/final PASS must NOT authorize lift of M0/nopr FAIL: {bad_lift_env:?}");
    assert_eq!(bad_lift_env.get("refusal").and_then(|r| r.get("code")), Some(&JsonValue::string("FPLINE-REF-206")));
    // Wave-12 HIGH #4: `--decision continue` without unbroken newer same-scope PASS must ALSO refuse 206!
    let (bad_cont, bad_cont_env) = call(&mut node, &cred, "gate.decision.register", BTreeMap::from([
        ("decision".into(), JsonValue::string("continue")),
        ("cite".into(), JsonValue::string(&fail_gtr)),
        ("reason".into(), JsonValue::string("bypass continue attempt")),
    ]), Some("fpline1:sho.deplocal.1:dec:m0:KA-RB-01:C12CT:g0"));
    assert_eq!(bad_cont, ExitCode::DomainLaw, "continue without newer PASS must refuse 206: {bad_cont_env:?}");
    assert_eq!(bad_cont_env.get("refusal").and_then(|r| r.get("code")), Some(&JsonValue::string("FPLINE-REF-206")));
    // Wave-12 HIGH #1: historical gate.check --as-of anc_clean MUST remain clean despite the later FAIL and rerun!
    let ev_hex = "b".repeat(64);
    let (odr_e, odr_env) = call(&mut node, &cred, "open.resolve", BTreeMap::from([
        ("open_id".into(), JsonValue::string("OPEN-001")),
        ("decision".into(), JsonValue::string("Force rerun of KA-RB-01 after anc_clean")),
        ("evidence".into(), JsonValue::Array(vec![JsonValue::string(&ev_hex)])),
        ("gates_rerun".into(), JsonValue::Array(vec![JsonValue::string("KA-RB-01")])),
    ]), Some("fpline1:sho.deplocal.1:odr:m0:OPEN-001:W12RR:g0"));
    assert_eq!(odr_e, ExitCode::Ok, "{odr_env:?}");
    // Wave-12 MED #7: open.resolve replay preserves cell_dec_seq and cas_blake3!
    let (odr_rep_e, odr_rep_env) = call(&mut node, &cred, "open.resolve", BTreeMap::from([
        ("open_id".into(), JsonValue::string("OPEN-001")),
        ("decision".into(), JsonValue::string("Force rerun of KA-RB-01 after anc_clean")),
        ("evidence".into(), JsonValue::Array(vec![JsonValue::string(&ev_hex)])),
        ("gates_rerun".into(), JsonValue::Array(vec![JsonValue::string("KA-RB-01")])),
    ]), Some("fpline1:sho.deplocal.1:odr:m0:OPEN-001:W12RR:g0"));
    assert_eq!(odr_rep_e, ExitCode::Ok, "{odr_rep_env:?}");
    let odr_out = odr_rep_env.get("data").unwrap().get("outcome_json").and_then(JsonValue::as_str).unwrap();
    assert!(odr_out.contains("\"cell_dec_seq\":1") && odr_out.contains("\"cas_blake3\":\""), "replay outcome_json missing cell_dec_seq/cas_blake3: {odr_out}");
    let (hist_e, hist_env) = call(&mut node, &cred, "gate.check", BTreeMap::from([
        ("gate_id".into(), JsonValue::string("KA-RB-01")),
        ("commit".into(), JsonValue::string("c11")),
        ("as_of".into(), JsonValue::string(&anc_clean)),
    ]), None);
    assert_eq!(hist_e, ExitCode::Ok, "{hist_env:?}");
    assert_eq!(hist_env.get("anchor"), Some(&JsonValue::string(&anc_clean)), "envelope anchor must pin requested --as-of");
    assert_eq!(hist_env.get("data").unwrap().get("satisfied_stages"), Some(&JsonValue::unsigned(1)), "future rerun leaked into --as-of: {hist_env:?}");
    assert_eq!(hist_env.get("data").unwrap().get("ob_m0_stop_open"), Some(&JsonValue::Bool(false)), "future FAIL leaked into --as-of");
    assert_eq!(hist_env.get("data").unwrap().get("delivery_stopped"), Some(&JsonValue::Bool(false)));
    assert_eq!(hist_env.get("data").unwrap().get("overall_pass"), Some(&JsonValue::Bool(true)));
    let (ms_e, _) = call(&mut node, &cred, "gate.register", BTreeMap::from([
        ("gate_id".into(), JsonValue::string("KA-RB-01")),
        ("stage".into(), JsonValue::string("M0/nopr")),
        ("outcome".into(), JsonValue::string("PASS")),
        ("commit".into(), JsonValue::string("c12")),
    ]), Some("fpline1:sho.deplocal.1:gate:KA-RB-01:M0NOPR:C12P:g0"));
    assert_eq!(ms_e, ExitCode::Ok);
    // Discharge the open stop obligation first so KILL-TRIGGERED proves a real false -> true transition (HIGH #5c)!
    let (stop_e, stop_env) = call(&mut node, &cred, "gate.decision.register", BTreeMap::from([
        ("decision".into(), JsonValue::string("stop")),
        ("cite".into(), JsonValue::string(&fail_gtr)),
        ("reason".into(), JsonValue::string("discharge KA-RB-01 stop")),
    ]), Some("fpline1:sho.deplocal.1:dec:m0:KA-RB-01:C12ST:g0"));
    assert_eq!(stop_e, ExitCode::Ok, "{stop_env:?}");
    assert_eq!(stop_env.get("data").unwrap().get("ob_m0_stop_open"), Some(&JsonValue::Bool(false)));
    let (ok_lift, ok_lift_env) = call(&mut node, &cred, "gate.decision.register", BTreeMap::from([
        ("decision".into(), JsonValue::string("resume")),
        ("cite".into(), JsonValue::string(&fail_gtr)),
        ("reason".into(), JsonValue::string("matching M0/nopr PASS")),
        ("lift_stop".into(), JsonValue::Bool(true)),
    ]), Some("fpline1:sho.deplocal.1:dec:m0:KA-RB-01:C12R:g0"));
    assert_eq!(ok_lift, ExitCode::Ok, "{ok_lift_env:?}");
    assert_eq!(ok_lift_env.get("data").unwrap().get("ob_m0_stop_open"), Some(&JsonValue::Bool(false)));
    assert_eq!(ok_lift_env.get("data").unwrap().get("delivery_stopped"), Some(&JsonValue::Bool(false)), "matching M0/nopr PASS must lift stop");
    // Also verify KILL-TRIGGERED transitions ob_m0_stop_open AND delivery_stopped from false -> true!
    let (kt_e, kt_env) = call(&mut node, &cred, "gate.register", BTreeMap::from([
        ("gate_id".into(), JsonValue::string("GATE-RB-04")),
        ("stage".into(), JsonValue::string("M0")),
        ("outcome".into(), JsonValue::string("KILL-TRIGGERED")),
        ("commit".into(), JsonValue::string("c13")),
    ]), Some("fpline1:sho.deplocal.1:gate:GATE-RB-04:M0:C13K:g0"));
    assert_eq!(kt_e, ExitCode::Ok, "{kt_env:?}");
    assert_eq!(kt_env.get("data").unwrap().get("ob_m0_stop_open"), Some(&JsonValue::Bool(true)));
    assert_eq!(kt_env.get("data").unwrap().get("delivery_stopped"), Some(&JsonValue::Bool(true)));

    // 6. Gap #6 & #7 + Wave-12 HIGH #5b: question.run refuses unknown --as-of with 561; keystone refuses year 2^32+2024 specifically!
    let (qa_e, qa_env) = call(&mut node, &cred, "question.run", BTreeMap::from([
        ("question_id".into(), JsonValue::string("Q-AGENT-06")),
        ("as_of".into(), JsonValue::string("anc_unknown")),
    ]), None);
    assert_eq!(qa_e, ExitCode::Conflict);
    assert_eq!(qa_env.get("refusal").and_then(|r| r.get("code")), Some(&JsonValue::string("FPLINE-REF-561")));
    let (ks_e, ks_env) = call(&mut node, &cred, "ratebase.screen", BTreeMap::from([
        ("recipe".into(), JsonValue::string("keystone")),
        ("year".into(), JsonValue::unsigned(2024)),
        ("filed_barrels".into(), JsonValue::string("1000")),
        ("source_sha256".into(), JsonValue::string(hash(b"ks-src").to_hex())),
        ("receipt_digest".into(), JsonValue::string(hash(b"ks-rcpt").to_hex())),
        ("cer_flows".into(), JsonValue::Array(vec![JsonValue::Object(BTreeMap::from([
            ("month".into(), JsonValue::unsigned(1)),
            ("year".into(), JsonValue::unsigned(4_294_969_320)),
            ("product".into(), JsonValue::string("heavy")),
            ("daily_token".into(), JsonValue::string("1.0")),
        ]))])),
    ]), None);
    assert_eq!(ks_e, ExitCode::Usage, "truncated year 2^32+2024 must refuse 201: {ks_env:?}");
    assert!(
        ks_env.get("refusal").and_then(|r| r.get("why")).and_then(JsonValue::as_str).is_some_and(|w| w.contains("invalid year")),
        "must fail on invalid year, not missing daily_token: {ks_env:?}"
    );

    // 7. Gap #5 (BD-095): live gate.run GATE-CORE-12/M0/internal with real verifier + distinct reviewer!
    let (nv_e, nv_env) = call(&mut node, &rev_cred, "gate.run", BTreeMap::from([("gate_id".into(), JsonValue::string("GATE-CORE-12"))]), None);
    assert_eq!(nv_e, ExitCode::Authorization);
    assert_eq!(nv_env.get("refusal").and_then(|r| r.get("code")), Some(&JsonValue::string("FPLINE-REF-608")));
    struct W11Verifier { anchor: fpline_core::Digest, key: [u8; 32] }
    impl ReceiptSignatureVerifier for W11Verifier {
        fn verify_signature(&self, _: &str, anchor: fpline_core::Digest, msg: &[u8], sig: &[u8]) -> Result<(), &'static str> {
            if anchor == self.anchor && sig == keyed_hash(&self.key, msg).as_bytes() { Ok(()) } else { Err("bad sig") }
        }
    }
    let anchor_d = hash(b"w11-tlog-anchor");
    let key = [0x5au8; 32];
    node.set_receipt_signature_verifier(Some(Arc::new(W11Verifier { anchor: anchor_d, key })));
    let (fe, fenv) = call(&mut node, &cred, "forecast.register", BTreeMap::from([
        ("question_id".into(), JsonValue::string("Q-W11-CORE12")),
        ("respondent_id".into(), JsonValue::string("C000201")),
        ("law_kind".into(), JsonValue::string("bernoulli")),
        ("event".into(), JsonValue::string("ev_c12")),
        ("probability".into(), JsonValue::string("0.65")),
        ("target_start_unix_secs".into(), JsonValue::unsigned((CALENDAR_2027_START_UNIX - 86_400) as u64)),
    ]), Some("fpline1:sho.deplocal.1:fcst:C000201:Q-W11-CORE12:REG:g0"));
    assert_eq!(fe, ExitCode::Ok, "{fenv:?}");
    let fc_id = fenv.get("data").unwrap().get("registration_id").unwrap().as_str().unwrap().to_owned();
    let cmt_dig = fpline_core::Digest::parse_hex(fenv.get("data").unwrap().get("commitment_digest").unwrap().as_str().unwrap()).unwrap();
    let rcpt_ts = CALENDAR_2027_START_UNIX - 7_200;
    let mut leaf = Vec::with_capacity(40);
    leaf.extend_from_slice(cmt_dig.as_bytes());
    leaf.extend_from_slice(&rcpt_ts.to_le_bytes());
    let root = merkle_leaf_hash_blake3(&leaf);
    let sig = keyed_hash(&key, &encode_sth_signed_bytes("tlog.w11", 1, rcpt_ts, &root)).as_bytes().to_vec();
    let frame = encode_merkle_proof_frame(&ParsedMerkleProof { leaf_index: 0, tree_size: 1, expected_root: root, audit_path: vec![], signature: sig });
    let proof_hex: String = frame.iter().map(|b| format!("{b:02x}")).collect();
    let c12_args = BTreeMap::from([
        ("gate_id".into(), JsonValue::string("GATE-CORE-12")),
        ("policies".into(), JsonValue::Array(vec![JsonValue::Object(BTreeMap::from([
            ("policy_id".into(), JsonValue::string("pol-p700")),
            ("family".into(), JsonValue::string("t1.page700")),
            ("pinned_at_unix_secs".into(), JsonValue::unsigned((rcpt_ts - 3_600) as u64)),
            ("kind".into(), JsonValue::string("transparency_log")),
            ("log_id".into(), JsonValue::string("tlog.w11")),
            ("trust_anchor_digest".into(), JsonValue::string(anchor_d.to_hex())),
            ("checkpoint_root_digest".into(), JsonValue::string(fpline_core::Digest::from_bytes(root).to_hex())),
        ]))])),
        ("items".into(), JsonValue::Array(vec![JsonValue::Object(BTreeMap::from([
            ("target_key".into(), JsonValue::string("C000201:p700:2026")),
            ("registration_id".into(), JsonValue::string(&fc_id)),
            ("family".into(), JsonValue::string("t1.page700")),
            ("registrar_principal".into(), JsonValue::string("registrar-w11")),
            ("information_cutoff_unix_secs".into(), JsonValue::unsigned((rcpt_ts - 600) as u64)),
            ("earliest_verifiable_disclosure_unix_secs".into(), JsonValue::unsigned((CALENDAR_2027_START_UNIX + 86_400) as u64)),
            ("model_spec_digest".into(), JsonValue::string(hash(b"spec-w11").to_hex())),
            ("receipt_unix_secs".into(), JsonValue::unsigned(rcpt_ts as u64)),
            ("trust_anchor_digest".into(), JsonValue::string(anchor_d.to_hex())),
            ("proof_hex".into(), JsonValue::string(&proof_hex)),
            ("receipt_kind".into(), JsonValue::string("transparency_log")),
            ("log_id".into(), JsonValue::string("tlog.w11")),
            ("checkpoint_index".into(), JsonValue::unsigned(0)),
            ("inclusion_proof_digest".into(), JsonValue::string(hash(&frame).to_hex())),
        ]))])),
    ]);
    // Author principal cannot audit its own registration.
    let (self_e, self_env) = call(&mut node, &cred, "gate.run", c12_args.clone(), None);
    assert_eq!(self_e, ExitCode::DomainLaw, "same-principal author reviewer must be refused: {self_env:?}");
    assert_eq!(self_env.get("refusal").and_then(|r| r.get("code")), Some(&JsonValue::string("FPLINE-REF-201")));
    assert!(self_env.get("refusal").and_then(|r| r.get("why")).and_then(JsonValue::as_str).is_some_and(|w| w.contains("distinct")), "{self_env:?}");
    // Independent reviewer principal passes GATE-CORE-12/M0/internal with 1 nowcast, 0 counted M0 rows, and 3 GTN holdouts!
    let (ok_e, ok_env) = call(&mut node, &rev_cred, "gate.run", c12_args.clone(), None);
    assert_eq!(ok_e, ExitCode::Ok, "{ok_env:?}");
    let c12d = ok_env.get("data").unwrap();
    assert_eq!(c12d.get("passed"), Some(&JsonValue::Bool(true)));
    assert_eq!(c12d.get("nowcast_count"), Some(&JsonValue::unsigned(1)));
    assert_eq!(c12d.get("verified_external_receipts"), Some(&JsonValue::unsigned(1)));
    assert_eq!(c12d.get("counted_prospective_count"), Some(&JsonValue::unsigned(0)));
    assert_eq!(c12d.get("holdout_count"), Some(&JsonValue::unsigned(3)));
    assert_eq!(c12d.get("cell_gate_unchanged"), Some(&JsonValue::Bool(true)));
    assert!(c12d.get("ceiling_nowcast").is_none());
    gate_reply::check(c12d);

    // Keep the valid signed checkpoint. A different stage, a different cut,
    // or a different issuer scope cannot turn this registration into July evidence.
    let cut = fenv.get("anchor").and_then(JsonValue::as_str).unwrap();
    let ceiling = fpline_forecast::m0_register::CEILING_NOWCAST_STAGE;
    for (stage, candidate, scope) in [
        ("GATE-CORE-12/M0/internal", cut, "SYS-LIQ-2"),
        (ceiling, "anc_0000000000000000", "SYS-LIQ-2"),
        (ceiling, cut, "SYS-LIQ-1"),
    ] {
        let mut args = c12_args.clone();
        for name in ["policies", "items"] {
            let Some(JsonValue::Array(rows)) = args.get_mut(name) else { panic!("missing {name}") };
            let JsonValue::Object(fields) = &mut rows[0] else { panic!("missing row") };
            fields.insert("family".into(), JsonValue::string("july2027.sys_liq_2.ceiling"));
            if name == "items" {
                fields.insert("stage".into(), JsonValue::string(stage));
                fields.insert("cut_anchor_id".into(), JsonValue::string(candidate));
                fields.insert("target_key".into(), JsonValue::string(format!("fpline1:sho.deplocal.1:fc:{scope}:ceiling:PM2027-07:g0")));
                fields.insert("extra_cutoff_unix_secs".into(), JsonValue::unsigned((rcpt_ts + 86_400) as u64));
                fields.insert("index_order_unix_secs".into(), JsonValue::unsigned((rcpt_ts + 172_800) as u64));
            }
        }
        let (exit, reply) = call(&mut node, &rev_cred, "gate.run", args, None);
        assert_eq!(exit, ExitCode::Authorization, "{reply:?}");
        assert_eq!(reply.get("refusal").and_then(|v| v.get("code")), Some(&JsonValue::string("FPLINE-REF-608")));
        assert!(reply.get("data").and_then(|v| v.get("ceiling_nowcast")).is_none());
    }

    // A well-formed transport token, even with its matching digest, is not a
    // signed checkpoint. Keep the valid policy and commitment fixed.
    let slice = format!("RFC3161-SLICE:{}", cmt_dig.to_hex());
    let mut synthetic = c12_args.clone();
    let Some(JsonValue::Array(items)) = synthetic.get_mut("items") else { panic!("missing items") };
    let JsonValue::Object(item) = &mut items[0] else { panic!("missing item") };
    item.insert("proof_hex".into(), JsonValue::string(slice.bytes().map(|b| format!("{b:02x}")).collect::<String>()));
    item.insert("inclusion_proof_digest".into(), JsonValue::string(hash(slice.as_bytes()).to_hex()));
    let (denied, negative) = call(&mut node, &rev_cred, "gate.run", synthetic, None);
    assert_eq!(denied, ExitCode::Authorization);
    assert_eq!(negative.get("refusal").unwrap().get("code"), Some(&JsonValue::string("FPLINE-REF-608")));
    assert_ne!(negative.get("data").and_then(|d| d.get("passed")), Some(&JsonValue::Bool(true)));

    // Wave-12 HIGH #3 & MED #10a: zero fc_ existence oracle, malformed hex checked before lookup, dup target_key rejected.
    let make_probe = |rid: &str, phex: &str| {
        let mut m = c12_args.clone();
        if let Some(JsonValue::Array(items)) = m.get_mut("items")
            && let Some(JsonValue::Object(obj)) = items.first_mut()
        {
            obj.insert("registration_id".into(), JsonValue::string(rid));
            obj.insert("proof_hex".into(), JsonValue::string(phex));
        }
        m
    };
    let (hx1, _) = call(&mut node, &rev_cred, "gate.run", make_probe(&fc_id, "zz"), None);
    let (hx2, _) = call(&mut node, &rev_cred, "gate.run", make_probe("fc_0000000000000000", "zz"), None);
    assert_eq!((hx1, hx2), (ExitCode::Usage, ExitCode::Usage), "proof_hex must validate before forecast lookup");
    let (o1, e1) = call(&mut node, &rev_cred, "gate.run", make_probe(&fc_id, "deadbeef"), None);
    let (o2, e2) = call(&mut node, &rev_cred, "gate.run", make_probe("fc_0000000000000000", "deadbeef"), None);
    assert_eq!((o1, o2), (ExitCode::Authorization, ExitCode::Authorization));
    assert_eq!(e1.get("refusal"), e2.get("refusal"), "cross-author fc_ existence oracle detected");
    let mut dup_args = c12_args.clone();
    if let Some(JsonValue::Array(items)) = dup_args.get_mut("items") {
        let clone0 = items[0].clone();
        items.push(clone0);
    }
    let (dup_e, _) = call(&mut node, &rev_cred, "gate.run", dup_args, None);
    assert_eq!(dup_e, ExitCode::Usage, "duplicate target_key must refuse 201");
}

#[cfg(feature = "m0")]
#[test]
fn wave12_audit_fixes_and_m0_engine_wiring() {
    use fpline_core::hash::hash;
    use fpline_forecast::m0_register::RM26_6_ADDER_MILLIONTHS;
    use fpline_forecast::real_lane::CALENDAR_2027_START_UNIX;
    let dir = temp_dir("w12-engines");
    let mut node = ServiceNode::open(ProcessRole::Daemon, &dir, test_world(), [0x51u8; 32], None).unwrap();
    let roles: BTreeSet<ServiceRoleCap> = [
        ServiceRoleCap::PublicRead, ServiceRoleCap::OperatorRead, ServiceRoleCap::FilingWrite,
        ServiceRoleCap::Harvester, ServiceRoleCap::Owner, ServiceRoleCap::CiGateRunner,
        ServiceRoleCap::LeadDecision, ServiceRoleCap::RepairAdmin,
    ].into_iter().collect();
    let cred = node.sessions_mut().issue("op-w12", roles.clone(), CallerSurface::InteractiveHuman, "fplined", 1000);

    // 1. MED #6 & #12: strict Url::parse parity + ebb. source_key 340 + Gym 305.
    for bad_ep in [
        "https://Example.COM/a.csv",
        "https://.bad/x",
        "https://a..b/x",
        "https://example.gov:0/x",
        "https://example.gov:080/x",
        "https://example.gov:443/x",
        "https://example.gov/x#frag",
        "https://example.gov/a/../b",
        "https://example.gov/a//b",
    ] {
        let (ex, _) = call(&mut node, &cred, "survey.source.harvest", BTreeMap::from([
            ("source_key".into(), JsonValue::string("src.ok")),
            ("endpoint".into(), JsonValue::string(bad_ep)),
        ]), None);
        assert_eq!(ex, ExitCode::Usage, "bad endpoint {bad_ep} must fail 201");
    }
    let (ebb_e, ebb_env) = call(&mut node, &cred, "survey.source.harvest", BTreeMap::from([
        ("source_key".into(), JsonValue::string("ebb.alliance")),
        ("endpoint".into(), JsonValue::string("https://example.gov/oac.csv")),
    ]), None);
    assert_eq!(ebb_e, ExitCode::Authorization);
    assert_eq!(ebb_env.get("refusal").and_then(|r| r.get("code")), Some(&JsonValue::string("FPLINE-REF-340")));

    // 2. MED #11: lane.show is_ctrl blocks suffixes while allowing benign words.
    for blocked in ["restricted:myconsole", "restricted:opsscada", "restricted:myctrl", "restricted:control_roomv2", "restricted:plcv2", "restricted:hmis"] {
        let (be, benv) = call(&mut node, &cred, "lane.show", BTreeMap::from([("id".into(), JsonValue::string(blocked))]), None);
        assert_eq!(be, ExitCode::Authorization, "{blocked} must refuse 408: {benv:?}");
        assert_eq!(benv.get("refusal").and_then(|r| r.get("code")), Some(&JsonValue::string("FPLINE-REF-408")));
    }
    for ok_id in ["restricted:cascada", "restricted:unconsoled", "restricted:uncontrolled"] {
        let (oe, oenv) = call(&mut node, &cred, "lane.show", BTreeMap::from([("id".into(), JsonValue::string(ok_id))]), None);
        assert_ne!(oenv.get("refusal").and_then(|r| r.get("code")), Some(&JsonValue::string("FPLINE-REF-408")), "benign {ok_id} wrongly hit 408: {oe:?} {oenv:?}");
    }

    // 3. MED #9: gate.check excludes witness citing missing prerequisite gtr_!
    let reviews = register_reviews(&mut node, &cred, "c_pre");
    let (mp_e, _) = call(&mut node, &cred, "gate.register", BTreeMap::from([
        ("anchor".into(), reviews.0), ("testlog".into(), reviews.1),
        ("gate_id".into(), JsonValue::string("KA-RB-01")),
        ("stage".into(), JsonValue::string("M0")),
        ("outcome".into(), JsonValue::string("PASS")),
        ("commit".into(), JsonValue::string("c_pre")),
        ("cited_prerequisites".into(), JsonValue::Array(vec![JsonValue::string("gtr_nonexistent_future")])),
    ]), Some("fpline1:sho.deplocal.1:gate:KA-RB-01:M0:CPRE:g0"));
    assert_eq!(mp_e, ExitCode::Ok);
    let (mpc_e, mpc_env) = call(&mut node, &cred, "gate.check", BTreeMap::from([
        ("gate_id".into(), JsonValue::string("KA-RB-01")),
        ("commit".into(), JsonValue::string("c_pre")),
    ]), None);
    assert_eq!(mpc_e, ExitCode::Ok);
    assert_eq!(mpc_env.get("data").unwrap().get("satisfied_stages"), Some(&JsonValue::unsigned(0)), "missing prerequisite must exclude witness: {mpc_env:?}");
    let JsonValue::Array(mp_stages) = mpc_env.get("data").unwrap().get("stages").unwrap() else { panic!("stages") };
    let JsonValue::Array(mp_exs) = mp_stages[0].get("exclusions").unwrap() else { panic!("exclusions") };
    assert!(mp_exs.iter().any(|x| x.get("reason") == Some(&JsonValue::string("upstream_excluded"))), "expected upstream_excluded: {mp_exs:?}");
    // LOW #19: whitespace-only commit refuses 201!
    let (ws_e, _) = call(&mut node, &cred, "gate.check", BTreeMap::from([("commit".into(), JsonValue::string("   "))]), None);
    assert_eq!(ws_e, ExitCode::Usage);

    // 4. HIGH #2: replay.restore.run refuses foreign-world ERB with 305 WorldMismatch without populating target!
    let latest_anc = mpc_env.get("anchor").unwrap().as_str().unwrap().to_owned();
    let (bp_e, bp_env) = call(&mut node, &cred, "replay.bundle.prepare", BTreeMap::from([("anchor".into(), JsonValue::string(&latest_anc))]), Some("fpline1:sho.deplocal.1:erb:m0:w12:prep:g0"));
    assert_eq!(bp_e, ExitCode::Ok, "{bp_env:?}");
    let erb_id = bp_env.get("data").unwrap().get("erb_id").unwrap().as_str().unwrap().to_owned();
    let other_dir = temp_dir("w12-gym-world");
    let gym_world = WorldId::Sim {
        alias: fpline_core::EpisodeAlias::new("w7kq2mb", [1, 2, 3, 4]).expect("alias"),
    };
    let mut gym_node = ServiceNode::open(ProcessRole::Daemon, &other_dir, gym_world, [0x52u8; 32], None).unwrap();
    let gym_cred = gym_node.sessions_mut().issue("op-gym", roles.clone(), CallerSurface::InteractiveHuman, "fplined", 1000);
    let tgt_dir = temp_dir("w12-restore-tgt").join("empty");
    let (re_e, re_env) = call(&mut gym_node, &gym_cred, "replay.restore.run", BTreeMap::from([
        ("digest".into(), JsonValue::string(&erb_id)),
        ("source_dir".into(), JsonValue::string(dir.display().to_string())),
        ("target".into(), JsonValue::string(tgt_dir.display().to_string())),
    ]), None);
    assert_eq!(re_e, ExitCode::Authorization, "foreign-world restore must fail 305: {re_env:?}");
    assert_eq!(re_env.get("refusal").and_then(|r| r.get("code")), Some(&JsonValue::string("FPLINE-REF-305")));
    assert!(std::fs::symlink_metadata(&tgt_dir).is_err(), "refused restore must not create target dir");
    // Also verify survey.source.harvest staging and position.event.register refuse 305 in Gym!
    let (gh_e, gh_env) = call(&mut gym_node, &gym_cred, "survey.source.harvest", BTreeMap::from([
        ("source_key".into(), JsonValue::string("src.gym")),
        ("endpoint".into(), JsonValue::string("https://example.gov/x")),
    ]), None);
    assert_eq!(gh_e, ExitCode::Authorization);
    assert_eq!(gh_env.get("refusal").and_then(|r| r.get("code")), Some(&JsonValue::string("FPLINE-REF-305")));
    let (gpv_e, gpv_env) = call(&mut gym_node, &gym_cred, "position.event.register", BTreeMap::new(), None);
    assert_eq!(gpv_e, ExitCode::Authorization);
    assert_eq!(gpv_env.get("refusal").and_then(|r| r.get("code")), Some(&JsonValue::string("FPLINE-REF-305")));

    // 5. Wiring #1 (BD-028): evaluate_pin_cadence, OAC/NONOTICE clocks, PostingMissed 748, ScheduledAsMeasured 245, check_quiescence.
    let (sv_warn_e, sv_warn_env) = call(&mut node, &cred, "stack.verify", BTreeMap::from([
        ("row_id".into(), JsonValue::string("FD-FSQL-00")),
        ("last_verified_date".into(), JsonValue::string("2026-01-01")),
        ("as_of_date".into(), JsonValue::string("2026-03-01")),
        ("cadence_days".into(), JsonValue::unsigned(30)),
        ("freshness_required".into(), JsonValue::Bool(false)),
    ]), None);
    assert_eq!(sv_warn_e, ExitCode::Ok, "{sv_warn_env:?}");
    assert_eq!(sv_warn_env.get("data").unwrap().get("pin_evaluation").unwrap().get("certificate_tag"), Some(&JsonValue::string("stale_foundation")));
    let (sv_fail_e, sv_fail_env) = call(&mut node, &cred, "stack.verify", BTreeMap::from([
        ("last_verified_date".into(), JsonValue::string("2026-01-01")),
        ("as_of_date".into(), JsonValue::string("2026-03-01")),
        ("cadence_days".into(), JsonValue::unsigned(30)),
        ("freshness_required".into(), JsonValue::Bool(true)),
    ]), None);
    assert_eq!(sv_fail_e, ExitCode::Verification);
    assert_eq!(sv_fail_env.get("refusal").and_then(|r| r.get("code")), Some(&JsonValue::string("FPLINE-REF-507")));

    let (gd_e, gd_env) = call(&mut node, &cred, "time.gasday.show", BTreeMap::from([
        ("date".into(), JsonValue::string("2026-03-07")),
        ("cycle".into(), JsonValue::string("timely")),
        ("include_nonotice".into(), JsonValue::Bool(true)),
    ]), None);
    assert_eq!(gd_e, ExitCode::Ok, "{gd_env:?}");
    assert_eq!(gd_env.get("data").unwrap().get("hours"), Some(&JsonValue::unsigned(23)));
    assert_eq!(gd_env.get("data").unwrap().get("oac_schedule").unwrap().get("vintage_key"), Some(&JsonValue::string("oac:2026-03-07:TIM")));
    let JsonValue::Number(nn_cut_s) = gd_env.get("data").unwrap().get("nonotice_deadlines").unwrap().get("estimate_cutoff_exclusive_unix").unwrap() else { panic!("expected number") };
    let nn_cut: i64 = nn_cut_s.parse().unwrap();
    let (gd_d3, _) = call(&mut node, &cred, "time.gasday.show", BTreeMap::from([
        ("date".into(), JsonValue::string("2026-03-07")),
        ("cycle".into(), JsonValue::string("timely")),
        ("attach_d_plus_3".into(), JsonValue::Bool(true)),
    ]), None);
    assert_eq!(gd_d3, ExitCode::DomainLaw);

    // Reserve OB-OAC with cycle vintage key, reject ScheduledAsMeasured 245, reject OB-NONOTICE late post_timely 748!
    let (ob_res_e, ob_res_env) = call(&mut node, &cred, "obligation.register", BTreeMap::from([
        ("id".into(), JsonValue::string("ob_w12_oac_1")),
        ("kind".into(), JsonValue::string("OB-OAC")),
        ("event".into(), JsonValue::string("reserve")),
        ("gas_day".into(), JsonValue::string("2026-03-07")),
        ("cycle".into(), JsonValue::string("evening")),
    ]), Some("fpline1:sho.deplocal.1:post:m0:OBW12:RES1:g0"));
    assert_eq!(ob_res_e, ExitCode::Ok, "{ob_res_env:?}");
    assert_eq!(ob_res_env.get("data").unwrap().get("oac_vintage_key"), Some(&JsonValue::string("oac:2026-03-07:EVE")));
    let (ob_245_e, ob_245_env) = call(&mut node, &cred, "obligation.register", BTreeMap::from([
        ("id".into(), JsonValue::string("ob_w12_sched")),
        ("kind".into(), JsonValue::string("OB-OAC")),
        ("event".into(), JsonValue::string("reserve")),
        ("quantity_class".into(), JsonValue::string("scheduled")),
        ("require_measured".into(), JsonValue::Bool(true)),
    ]), Some("fpline1:sho.deplocal.1:post:m0:OBW12:SCH245:g0"));
    assert_eq!(ob_245_e, ExitCode::DomainLaw);
    assert_eq!(ob_245_env.get("refusal").and_then(|r| r.get("code")), Some(&JsonValue::string("FPLINE-REF-245")));
    let (ob_748_e, ob_748_env) = call(&mut node, &cred, "obligation.register", BTreeMap::from([
        ("id".into(), JsonValue::string("ob_w12_nn")),
        ("kind".into(), JsonValue::string("OB-NONOTICE")),
        ("event".into(), JsonValue::string("post_timely")),
        ("gas_day".into(), JsonValue::string("2026-03-07")),
        ("published_at_unix".into(), JsonValue::Number(nn_cut.to_string())),
    ]), Some("fpline1:sho.deplocal.1:post:m0:OBW12:NN748:g0"));
    assert_eq!(ob_748_e, ExitCode::DomainLaw);
    assert_eq!(ob_748_env.get("refusal").and_then(|r| r.get("code")), Some(&JsonValue::string("FPLINE-REF-748")));
    let (ol_ok_e, ol_ok_env) = call(&mut node, &cred, "obligation.list", BTreeMap::new(), None);
    assert_eq!(ol_ok_e, ExitCode::Ok);
    assert_eq!(ol_ok_env.get("data").unwrap().get("quiescent"), Some(&JsonValue::Bool(true)));

    // 6. Wiring #2 (BD-095): ratebase.screen --recipe rm26_6 multiplier, ceiling, and 505 RoundingTie!
    let (rm_e, rm_env) = call(&mut node, &cred, "ratebase.screen", BTreeMap::from([
        ("recipe".into(), JsonValue::string("rm26_6")),
        ("ppi_prev_scaled".into(), JsonValue::string("100")),
        ("ppi_prev2_scaled".into(), JsonValue::string("100")),
        ("prev_ceiling_hundredths_cent".into(), JsonValue::string("1000000")),
    ]), None);
    assert_eq!(rm_e, ExitCode::Ok, "{rm_env:?}");
    let exp_mult = (1_000_000i128 + RM26_6_ADDER_MILLIONTHS) as u64;
    assert_eq!(rm_env.get("data").unwrap().get("multiplier_millionths"), Some(&JsonValue::unsigned(exp_mult)));
    assert_eq!(rm_env.get("data").unwrap().get("ceiling_hundredths_cent"), Some(&JsonValue::string(exp_mult.to_string())));
    let (tie_e, tie_env) = call(&mut node, &cred, "ratebase.screen", BTreeMap::from([
        ("recipe".into(), JsonValue::string("rm26_6")),
        ("ppi_prev_scaled".into(), JsonValue::string("2000001")),
        ("ppi_prev2_scaled".into(), JsonValue::string("2000000")),
    ]), None);
    assert_eq!(tie_e, ExitCode::Indeterminate, "exact .5 tie must refuse 505: {tie_env:?}");
    assert_eq!(tie_env.get("refusal").and_then(|r| r.get("code")), Some(&JsonValue::string("FPLINE-REF-505")));
    assert_eq!(tie_env.get("data").unwrap().get("lower"), Some(&JsonValue::string(exp_mult.to_string())));
    assert_eq!(tie_env.get("data").unwrap().get("upper"), Some(&JsonValue::string((exp_mult + 1).to_string())));

    // 7. Wiring #3 (BD-093/094/444): forecast.real_lane.evaluate blinds internal names/CIDs/keys, computes baselines & schedules!
    let d1 = hash(b"w12-hist-1").to_hex();
    let (rl_e, rl_env) = call(&mut node, &cred, "forecast.real_lane.evaluate", BTreeMap::from([
        ("cards".into(), JsonValue::Array(vec![JsonValue::Object(BTreeMap::from([
            ("card_key".into(), JsonValue::string("SECRET-KEY-999")),
            ("kind".into(), JsonValue::string("oil.page700.cos")),
            ("internal_respondent_name".into(), JsonValue::string("Secret Pipe Corp LLC")),
            ("internal_cid".into(), JsonValue::string("C009999")),
            ("horizon_kind".into(), JsonValue::string("annual_unconditioned")),
            ("year".into(), JsonValue::unsigned(2026)),
            ("is_annual_labelled".into(), JsonValue::Bool(true)),
            ("unit".into(), JsonValue::string("USD")),
            ("cutoff_unix_secs".into(), JsonValue::unsigned(1_790_000_000)),
            ("resolution_policy".into(), JsonValue::string("form6_page700_line9")),
        ]))])),
        ("baseline".into(), JsonValue::Object(BTreeMap::from([
            ("card_key".into(), JsonValue::string("SECRET-KEY-999")),
            ("recipe_id".into(), JsonValue::string("rec-w12")),
            ("index_ref".into(), JsonValue::string("rm26-6")),
            ("index_multiplier_millionths".into(), JsonValue::unsigned(1_010_000)),
            ("persistence_rule".into(), JsonValue::string("prior_year")),
            ("climatology_window_years".into(), JsonValue::unsigned(5)),
            ("min_clim_history_years".into(), JsonValue::unsigned(1)),
            ("history".into(), JsonValue::Array(vec![JsonValue::Object(BTreeMap::from([
                ("year".into(), JsonValue::unsigned(2025)),
                ("value_minor".into(), JsonValue::string("10000")),
                ("fact_id".into(), JsonValue::string("ff_2025")),
                ("fact_digest".into(), JsonValue::string(&d1)),
                ("published_at_unix_secs".into(), JsonValue::unsigned(1_780_000_000)),
            ]))])),
        ]))),
        ("schedules".into(), JsonValue::Array(vec![
            JsonValue::Object(BTreeMap::from([
                ("schedule_key".into(), JsonValue::string("sc_w12_1")),
                ("family".into(), JsonValue::string("calendar_2027")),
                ("card_id".into(), JsonValue::string("rlq_demo")),
                ("target_start_unix_secs".into(), JsonValue::unsigned(CALENDAR_2027_START_UNIX as u64)),
                ("earliest_public_disclosure_unix_secs".into(), JsonValue::unsigned((CALENDAR_2027_START_UNIX + 86_400) as u64)),
                ("information_cutoff_unix_secs".into(), JsonValue::unsigned((CALENDAR_2027_START_UNIX - 7_200) as u64)),
                ("scoring_claim".into(), JsonValue::string("full_law_crps")),
                ("receipt_unix_secs".into(), JsonValue::unsigned((CALENDAR_2027_START_UNIX - 3_600) as u64)),
                ("commitment_digest".into(), JsonValue::string(&d1)),
            ])),
            JsonValue::Object(BTreeMap::from([
                ("schedule_key".into(), JsonValue::string("sc_w12_miss")),
                ("family".into(), JsonValue::string("calendar_2027")),
                ("card_id".into(), JsonValue::string("rlq_demo")),
                ("target_start_unix_secs".into(), JsonValue::unsigned(CALENDAR_2027_START_UNIX as u64)),
                ("earliest_public_disclosure_unix_secs".into(), JsonValue::unsigned((CALENDAR_2027_START_UNIX + 86_400) as u64)),
                ("scoring_claim".into(), JsonValue::string("full_law_crps")),
                ("receipt_unix_secs".into(), JsonValue::unsigned((CALENDAR_2027_START_UNIX - 3_600) as u64)),
                ("commitment_digest".into(), JsonValue::string(&d1)),
            ])),
        ])),
    ]), None);
    assert_eq!(rl_e, ExitCode::Ok, "{rl_env:?}");
    let rl_raw = format!("{rl_env:?}");
    assert!(!rl_raw.contains("Secret Pipe Corp") && !rl_raw.contains("C009999") && !rl_raw.contains("SECRET-KEY-999"), "public real_lane output leaked internal identifier: {rl_raw}");
    assert_eq!(rl_env.get("data").unwrap().get("denominators").unwrap().get("oil_cards"), Some(&JsonValue::unsigned(1)));
    assert_eq!(rl_env.get("data").unwrap().get("denominators").unwrap().get("oil_distinct_filers"), Some(&JsonValue::unsigned(0)));
    assert_eq!(rl_env.get("data").unwrap().get("baseline_bundle").unwrap().get("arms").unwrap().get("persistence_x_index").unwrap().get("value_minor"), Some(&JsonValue::string("10100")));
    // Wave-13 W12-SV-15: assert schedule_verdicts explicitly (CountedCandidate vs MissedDeadline/208).
    let JsonValue::Array(svs) = rl_env.get("data").unwrap().get("schedule_verdicts").unwrap() else { panic!("expected schedule_verdicts") };
    assert_eq!(svs[0].get("disposition"), Some(&JsonValue::string("CountedCandidate")));
    assert_eq!(svs[0].get("timing_candidate"), Some(&JsonValue::Bool(true)));
    assert_eq!(svs[0].get("counted_eligible"), Some(&JsonValue::Bool(false)));
    for row in svs {
        assert_eq!(row.get("receipt_authentication"), Some(&JsonValue::string("not_verified")));
    }
    assert_eq!(svs[0].get("refusal_code"), Some(&JsonValue::Null));
    assert_eq!(svs[1].get("disposition"), Some(&JsonValue::string("MissedDeadline")));
    assert_eq!(svs[1].get("timing_candidate"), Some(&JsonValue::Bool(false)));
    assert_eq!(svs[1].get("counted_eligible"), Some(&JsonValue::Bool(false)));
    assert_eq!(svs[1].get("refusal_code"), Some(&JsonValue::unsigned(208)));
    // AM-43: endpoint_only_crps refuses 617!
    let (sc_bad_e, sc_bad_env) = call(&mut node, &cred, "forecast.real_lane.evaluate", BTreeMap::from([
        ("cards".into(), JsonValue::Array(vec![])),
        ("schedules".into(), JsonValue::Array(vec![JsonValue::Object(BTreeMap::from([
            ("schedule_key".into(), JsonValue::string("sc_bad")),
            ("family".into(), JsonValue::string("calendar_2027")),
            ("card_id".into(), JsonValue::string("rlq_demo")),
            ("target_start_unix_secs".into(), JsonValue::unsigned(CALENDAR_2027_START_UNIX as u64)),
            ("earliest_public_disclosure_unix_secs".into(), JsonValue::unsigned((CALENDAR_2027_START_UNIX + 86_400) as u64)),
            ("scoring_claim".into(), JsonValue::string("endpoint_only_crps")),
            ("commitment_digest".into(), JsonValue::string(&d1)),
        ]))])),
    ]), None);
    assert_eq!(sc_bad_e, ExitCode::DomainLaw);
    assert_eq!(sc_bad_env.get("refusal").and_then(|r| r.get("code")), Some(&JsonValue::string("FPLINE-REF-617")));

    // 8. Wiring #4 (BD-088): position.event.register + position.event.list (222 draft, 108 dup, 208 lookahead, 151 orphan, restart replay!).
    let lfd = hash(b"order-is25-634").to_hex();
    let mor_args = BTreeMap::from([
        ("event_key".into(), JsonValue::string("sys-gas-1:mor")),
        ("version".into(), JsonValue::unsigned(1)),
        ("right_id".into(), JsonValue::string("rt_nbpl")),
        ("system_key".into(), JsonValue::string("SYS-GAS-1")),
        ("kind".into(), JsonValue::string("settlement_moratorium_end")),
        ("elibrary_accession".into(), JsonValue::string("20240701-3001")),
        ("event_date".into(), JsonValue::string("2025-07-01")),
        ("legal_fact_id".into(), JsonValue::string("lf_001")),
        ("legal_fact_digest".into(), JsonValue::string(&lfd)),
        ("legal_status".into(), JsonValue::string("effective")),
        ("available_at_unix_secs".into(), JsonValue::unsigned(1_750_000_000)),
    ]);
    let mut draft_args = mor_args.clone();
    draft_args.insert("legal_status".into(), JsonValue::string("draft"));
    let (dr_e, dr_env) = call(&mut node, &cred, "position.event.register", draft_args, Some("fpline1:sho.deplocal.1:pev:m0:GAS1:DR:g0"));
    assert_eq!(dr_e, ExitCode::DomainLaw);
    assert_eq!(dr_env.get("refusal").and_then(|r| r.get("code")), Some(&JsonValue::string("FPLINE-REF-222")));
    let (pe_e, pe_env) = call(&mut node, &cred, "position.event.register", mor_args.clone(), Some("fpline1:sho.deplocal.1:pev:m0:GAS1:M1:g0"));
    assert_eq!(pe_e, ExitCode::Ok, "{pe_env:?}");
    let mor_id = pe_env.get("data").unwrap().get("event_id").unwrap().as_str().unwrap().to_owned();
    // Replay returns cas_root + cell_dec_seq!
    let (pe_rep_e, pe_rep_env) = call(&mut node, &cred, "position.event.register", mor_args.clone(), Some("fpline1:sho.deplocal.1:pev:m0:GAS1:M1:g0"));
    assert_eq!(pe_rep_e, ExitCode::Ok);
    let pe_out = pe_rep_env.get("data").unwrap().get("outcome_json").and_then(JsonValue::as_str).unwrap();
    assert!(pe_out.contains("\"cas_root\":\"") && pe_out.contains("\"cell_dec_seq\":"), "replay outcome_json missing cas_root/cell_dec_seq: {pe_out}");
    // Edit-not-supersede (same version under new key) refuses 108!
    let (ed_e, ed_env) = call(&mut node, &cred, "position.event.register", mor_args, Some("fpline1:sho.deplocal.1:pev:m0:GAS1:M1DUP:g0"));
    assert_eq!(ed_e, ExitCode::DomainLaw);
    assert_eq!(ed_env.get("refusal").and_then(|r| r.get("code")), Some(&JsonValue::string("FPLINE-REF-108")));
    // Lookahead before available_at refuses 208!
    let (la_e, la_env) = call(&mut node, &cred, "position.event.list", BTreeMap::from([
        ("as_of_unix".into(), JsonValue::unsigned(1_740_000_000)),
        ("event_id".into(), JsonValue::string(&mor_id)),
    ]), None);
    assert_eq!(la_e, ExitCode::DomainLaw);
    assert_eq!(la_env.get("refusal").and_then(|r| r.get("code")), Some(&JsonValue::string("FPLINE-REF-208")));
    // Unpaired moratorium fails INV-TRF-04 (151 OrphanRight)!
    let (or_e, or_env) = call(&mut node, &cred, "position.event.list", BTreeMap::from([
        ("as_of_unix".into(), JsonValue::unsigned(1_760_000_000)),
        ("required_rights".into(), JsonValue::Array(vec![JsonValue::string("rt_nbpl")])),
    ]), None);
    assert_eq!(or_e, ExitCode::DomainLaw);
    assert_eq!(or_env.get("refusal").and_then(|r| r.get("code")), Some(&JsonValue::string("FPLINE-REF-151")));
    // Pair SettlementComeback + none_found coverage row on SYS-GAS-2, then reopen daemon and verify INV-TRF-04 passes!
    let (cb_e, cb_env) = call(&mut node, &cred, "position.event.register", BTreeMap::from([
        ("event_key".into(), JsonValue::string("sys-gas-1:cb")),
        ("version".into(), JsonValue::unsigned(1)),
        ("right_id".into(), JsonValue::string("rt_nbpl")),
        ("system_key".into(), JsonValue::string("SYS-GAS-1")),
        ("kind".into(), JsonValue::string("settlement_comeback")),
        ("elibrary_accession".into(), JsonValue::string("20240701-3002")),
        ("event_date".into(), JsonValue::string("2026-07-01")),
        ("legal_fact_id".into(), JsonValue::string("lf_001")),
        ("legal_fact_digest".into(), JsonValue::string(&lfd)),
        ("legal_status".into(), JsonValue::string("effective")),
        ("available_at_unix_secs".into(), JsonValue::unsigned(1_750_000_000)),
    ]), Some("fpline1:sho.deplocal.1:pev:m0:GAS1:CB1:g0"));
    assert_eq!(cb_e, ExitCode::Ok, "{cb_env:?}");
    let (cv_e, cv_env) = call(&mut node, &cred, "position.event.register", BTreeMap::from([
        ("record_kind".into(), JsonValue::string("coverage")),
        ("system_key".into(), JsonValue::string("SYS-GAS-2")),
        ("search_record_digest".into(), JsonValue::string(hash(b"search-gas2").to_hex())),
        ("available_at_unix_secs".into(), JsonValue::unsigned(1_750_000_000)),
    ]), Some("fpline1:sho.deplocal.1:pev:m0:GAS2:COV:g0"));
    assert_eq!(cv_e, ExitCode::Ok, "{cv_env:?}");

    // 9. W11-SD-1 (check_quiescence): missing CELL-POST segment fails quiescence & doctor check!
    let post_seg = dir.join("ledger").join("CELL-POST").join("gen-000001.seg");
    let saved_post = std::fs::read(&post_seg).unwrap();
    std::fs::remove_file(&post_seg).unwrap();
    let (ol_bad_e, ol_bad_env) = call(&mut node, &cred, "obligation.list", BTreeMap::new(), None);
    assert_eq!(ol_bad_e, ExitCode::Ok);
    assert_eq!(ol_bad_env.get("data").unwrap().get("quiescent"), Some(&JsonValue::Bool(false)), "missing CELL-POST seg must fail quiescence: {ol_bad_env:?}");
    let (doc_e, doc_env) = call(&mut node, &cred, "doctor.run", BTreeMap::new(), None);
    assert_eq!(doc_e, ExitCode::Ok);
    let JsonValue::Array(doc_checks) = doc_env.get("data").unwrap().get("checks").unwrap() else { panic!("expected checks array") };
    assert!(doc_checks.iter().any(|c| c.get("id") == Some(&JsonValue::string("CHK-OBLIGATION-QUIESCENCE")) && c.get("status") == Some(&JsonValue::string("fail"))), "doctor must report CHK-OBLIGATION-QUIESCENCE fail");
    // Wave-13/14 W12-SV-2 + W13-SV-16: CHK-LEDGER-F2 and log.verify must report missing committed CELL-POST segment, not Healthy!
    assert!(doc_checks.iter().any(|c| c.get("id") == Some(&JsonValue::string("CHK-LEDGER-F2")) && c.get("status") == Some(&JsonValue::string("fail"))), "doctor must report CHK-LEDGER-F2 fail on missing committed segment: {doc_checks:?}");
    let (lv_e, lv_env) = call(&mut node, &cred, "log.verify", BTreeMap::from([("context".into(), JsonValue::string("CELL-POST"))]), None);
    assert_eq!(lv_e, ExitCode::Ok, "log.verify returned unexpected exit: {lv_env:?}");
    assert_eq!(
        lv_env.get("data").and_then(|d| d.get("damage_class")),
        Some(&JsonValue::string("F2(c):recorded_loss")),
        "log.verify must report F2(c):recorded_loss on missing CELL-POST seg: {lv_env:?}"
    );
    std::fs::write(&post_seg, saved_post).unwrap();

    // 10. W11-SD-7: daemon startup refuses sparse oversized snapshot.fproj (> MAX_CHECKPOINT_BYTES) and rebuilds from log + replays position events!
    drop(node);
    let snap_dir = dir.join("projection");
    std::fs::create_dir_all(&snap_dir).unwrap();
    let sf = std::fs::File::create(snap_dir.join("snapshot.fproj")).unwrap();
    sf.set_len((fpline_projection::MAX_CHECKPOINT_BYTES as u64) + 1).unwrap();
    drop(sf);
    let mut reopened = ServiceNode::open(ProcessRole::Daemon, &dir, test_world(), [0x51u8; 32], None).unwrap();
    let cred2 = reopened.sessions_mut().issue("op-w12", roles, CallerSurface::InteractiveHuman, "fplined", 1000);
    let (pl_e, pl_env) = call(&mut reopened, &cred2, "position.event.list", BTreeMap::from([
        ("as_of_unix".into(), JsonValue::unsigned(1_760_000_000)),
        ("coverage_system".into(), JsonValue::string("SYS-GAS-2")),
        ("required_rights".into(), JsonValue::Array(vec![JsonValue::string("rt_nbpl")])),
    ]), None);
    assert_eq!(pl_e, ExitCode::Ok, "{pl_env:?}");
    assert_eq!(pl_env.get("data").unwrap().get("inv_trf_04_passed"), Some(&JsonValue::Bool(true)));
    assert_eq!(pl_env.get("data").unwrap().get("coverage").unwrap().get("outcome"), Some(&JsonValue::string("none_found")));
    let JsonValue::Array(pev_rows) = pl_env.get("data").unwrap().get("events").unwrap() else { panic!("expected events array") };
    assert_eq!(pev_rows.len(), 2);
}

#[test]
#[cfg(feature = "m0")]
fn wave13_audit_fixes_and_m0_capabilities() {
    use fpline_core::hash::hash;
    use fpline_formats::decision_header::{
        AlternativeKind, AlternativeStatsSlot, CaptureAttribution, DecisionAlternative,
        DecisionFamily, FlipEntry, HeaderRefusalItem, KnowledgeState, LegalitySummary,
        ManifoldDecisionHeader, RegisteredForecastRef, RemovedAlternative, UnmodelledFlipMargin,
        ValueTerm, VoiEntry,
    };
    let dir = temp_dir("w13_caps");
    let mut node = ServiceNode::open(ProcessRole::Daemon, &dir, test_world(), [0x61u8; 32], None).unwrap();
    let roles = std::collections::BTreeSet::from([
        ServiceRoleCap::PublicRead, ServiceRoleCap::OperatorRead, ServiceRoleCap::FilingWrite,
        ServiceRoleCap::Harvester, ServiceRoleCap::CiGateRunner, ServiceRoleCap::LeadDecision, ServiceRoleCap::Owner,
    ]);
    let cred = node.sessions_mut().issue("op-w13", roles.clone(), CallerSurface::InteractiveHuman, "fplined", 1000);
    let ci = node.sessions_mut().issue("ci-w13", std::collections::BTreeSet::from([ServiceRoleCap::CiGateRunner, ServiceRoleCap::PublicRead, ServiceRoleCap::OperatorRead]), CallerSurface::InteractiveHuman, "fplined", 1000);
    let dig = |s: &[u8]| hash(s).to_hex();

    // 1. W12-SV-1 (HIGH): adverse FAIL citing missing prerequisite MUST still supersede stale PASS!
    let (p1_e, _) = call(&mut node, &ci, "gate.register", BTreeMap::from([
        ("gate_id".into(), JsonValue::string("GATE-CORE-02")), ("stage".into(), JsonValue::string("M0")),
        ("outcome".into(), JsonValue::string("PASS")), ("claim_kind".into(), JsonValue::string("K")),
        ("commit".into(), JsonValue::string("w13c1")), ("profile".into(), JsonValue::string("m0")),
        ("log_digest".into(), JsonValue::string(dig(b"l1"))), ("trace_digest".into(), JsonValue::string(dig(b"t1"))),
    ]), Some("fpline1:sho.deplocal.1:gate:GATE-CORE-02:M0:P1:g0"));
    assert_eq!(p1_e, ExitCode::Ok);
    let (f1_e, _) = call(&mut node, &ci, "gate.register", BTreeMap::from([
        ("gate_id".into(), JsonValue::string("GATE-CORE-02")), ("stage".into(), JsonValue::string("M0")),
        ("outcome".into(), JsonValue::string("FAIL")), ("claim_kind".into(), JsonValue::string("K")),
        ("commit".into(), JsonValue::string("w13c1")), ("profile".into(), JsonValue::string("m0")),
        ("log_digest".into(), JsonValue::string(dig(b"l2"))), ("trace_digest".into(), JsonValue::string(dig(b"t2"))),
        ("cited_prerequisites".into(), JsonValue::Array(vec![JsonValue::string("gtr_missing_prereq")])),
    ]), Some("fpline1:sho.deplocal.1:gate:GATE-CORE-02:M0:F1:g0"));
    assert_eq!(f1_e, ExitCode::Ok);
    let (gc_e, gc_env) = call(&mut node, &cred, "gate.check", BTreeMap::from([
        ("gate_id".into(), JsonValue::string("GATE-CORE-02")), ("commit".into(), JsonValue::string("w13c1")),
    ]), None);
    assert_eq!(gc_e, ExitCode::Ok);
    assert_eq!(gc_env.get("data").unwrap().get("overall_pass"), Some(&JsonValue::Bool(false)), "stale PASS must not survive adverse FAIL with missing prerequisite: {gc_env:?}");

    // 2. W12-SV-6 (MED): ineligible PASS (stale registry_digest / missing prereq) MUST NOT lift KA-RB-01 hard stop!
    let (kf_e, kf_env) = call(&mut node, &ci, "gate.register", BTreeMap::from([
        ("gate_id".into(), JsonValue::string("KA-RB-01")), ("stage".into(), JsonValue::string("M0")),
        ("outcome".into(), JsonValue::string("FAIL")), ("claim_kind".into(), JsonValue::string("K")),
        ("commit".into(), JsonValue::string("w13c1")), ("profile".into(), JsonValue::string("m0")),
        ("log_digest".into(), JsonValue::string(dig(b"kl1"))), ("trace_digest".into(), JsonValue::string(dig(b"kt1"))),
    ]), Some("fpline1:sho.deplocal.1:gate:KA-RB-01:M0:F1:g0"));
    assert_eq!(kf_e, ExitCode::Ok);
    let kf_id = kf_env.get("data").unwrap().get("record_id").unwrap().as_str().unwrap().to_owned();
    let reviews = register_reviews(&mut node, &ci, "w13c1");
    let (kp_e, _) = call(&mut node, &ci, "gate.register", BTreeMap::from([
        ("anchor".into(), reviews.0), ("testlog".into(), reviews.1),
        ("gate_id".into(), JsonValue::string("KA-RB-01")), ("stage".into(), JsonValue::string("M0")),
        ("outcome".into(), JsonValue::string("PASS")), ("claim_kind".into(), JsonValue::string("K")),
        ("commit".into(), JsonValue::string("w13c1")), ("profile".into(), JsonValue::string("m0")),
        ("registry_digest".into(), JsonValue::string(dig(b"stale-reg-digest"))),
    ]), Some("fpline1:sho.deplocal.1:gate:KA-RB-01:M0:PSTALE:g0"));
    assert_eq!(kp_e, ExitCode::Ok);
    let (res_e, res_env) = call(&mut node, &cred, "gate.decision.register", BTreeMap::from([
        ("decision".into(), JsonValue::string("resume")), ("cite".into(), JsonValue::string(&kf_id)),
        ("reason".into(), JsonValue::string("attempt lift with stale registry_digest")), ("lift_stop".into(), JsonValue::Bool(true)),
    ]), Some("fpline1:sho.deplocal.1:dec:KA-RB-01:M0:LIFT1:g0"));
    assert_eq!(res_e, ExitCode::DomainLaw);
    assert_eq!(res_env.get("refusal").and_then(|r| r.get("code")), Some(&JsonValue::string("FPLINE-REF-206")));

    // 3. W12-SV-2 (HIGH): swapped self-consistent CELL-POST segment with different batch digest MUST fail quiescence!
    let (ob_e, ob_env) = call(&mut node, &cred, "obligation.register", BTreeMap::from([
        ("id".into(), JsonValue::string("ob_w13_a")), ("kind".into(), JsonValue::string("OB-OAC")),
        ("event".into(), JsonValue::string("reserve")), ("subject".into(), JsonValue::string("s1")),
    ]), Some("fpline1:sho.deplocal.1:post:w13:a:1:g0"));
    assert_eq!(ob_e, ExitCode::Ok, "{ob_env:?}");
    let other_dir = temp_dir("w13_other_post");
    let mut other = ServiceNode::open(ProcessRole::Daemon, &other_dir, test_world(), [0x62u8; 32], None).unwrap();
    let ocred = other.sessions_mut().issue("op-other", roles.clone(), CallerSurface::InteractiveHuman, "fplined", 1000);
    assert_eq!(call(&mut other, &ocred, "obligation.register", BTreeMap::from([
        ("id".into(), JsonValue::string("ob_foreign_x")), ("kind".into(), JsonValue::string("OB-OAC")),
        ("event".into(), JsonValue::string("reserve")), ("subject".into(), JsonValue::string("fx")),
    ]), Some("fpline1:sho.deplocal.1:post:w13:fx:1:g0")).0, ExitCode::Ok);
    let post_seg = dir.join("ledger").join("CELL-POST").join("gen-000001.seg");
    let orig_seg = std::fs::read(&post_seg).unwrap();
    let foreign_seg = std::fs::read(other_dir.join("ledger").join("CELL-POST").join("gen-000001.seg")).unwrap();
    std::fs::write(&post_seg, &foreign_seg).unwrap();
    let (_, ol_env) = call(&mut node, &cred, "obligation.list", BTreeMap::new(), None);
    assert_eq!(ol_env.get("data").unwrap().get("quiescent"), Some(&JsonValue::Bool(false)), "swapped CELL-POST segment digest must fail quiescence: {ol_env:?}");
    std::fs::write(&post_seg, &orig_seg).unwrap();

    // 4. W12-SV-3 (HIGH): percent-encoding traversal/smuggling rejected in survey.source.harvest staging!
    for bad_ep in [
        "https://example.gov/a/%2e%2e/b", "https://example.gov/a%2fb", "https://example.gov/a%00b",
        "https://example.gov/a%252fb", "https://example.gov/a%GG", "https://example.gov/a%",
    ] {
        let (he, _) = call(&mut node, &cred, "survey.source.harvest", BTreeMap::from([
            ("stage_plan".into(), JsonValue::Bool(true)), ("source_key".into(), JsonValue::string("cer.throughput")),
            ("host_class".into(), JsonValue::string("federal_bulk")), ("endpoint".into(), JsonValue::string(bad_ep)),
            ("feed".into(), JsonValue::string("f1")),
        ]), None);
        assert_eq!(he, ExitCode::Usage, "endpoint `{bad_ep}` must be refused with 201");
    }

    // 5. W12-SV-5, W12-SV-9, W12-SV-11, W12-SV-12: clock omission guards, is_ctrl exemptions, i64::MAX, 9999-12-31.
    assert_eq!(call(&mut node, &cred, "obligation.register", BTreeMap::from([
        ("id".into(), JsonValue::string("ob_w13_d3")), ("kind".into(), JsonValue::string("OB-OAC")),
        ("event".into(), JsonValue::string("reserve")), ("subject".into(), JsonValue::string("s")),
        ("attach_d_plus_3".into(), JsonValue::Bool(true)),
    ]), Some("fpline1:sho.deplocal.1:post:w13:d3:1:g0")).0, ExitCode::DomainLaw);
    assert_eq!(call(&mut node, &cred, "obligation.register", BTreeMap::from([
        ("id".into(), JsonValue::string("ob_w13_rm")), ("kind".into(), JsonValue::string("OB-OAC")),
        ("event".into(), JsonValue::string("reserve")), ("subject".into(), JsonValue::string("s")),
        ("require_measured".into(), JsonValue::Bool(true)),
    ]), Some("fpline1:sho.deplocal.1:post:w13:rm:1:g0")).0, ExitCode::Usage);
    assert_eq!(call(&mut node, &cred, "obligation.register", BTreeMap::from([
        ("id".into(), JsonValue::string("ob_w13_maxd")), ("kind".into(), JsonValue::string("OB-OAC")),
        ("event".into(), JsonValue::string("reserve")), ("subject".into(), JsonValue::string("s")),
        ("gas_day".into(), JsonValue::string("9999-12-31")), ("cycle".into(), JsonValue::string("timely")),
    ]), Some("fpline1:sho.deplocal.1:post:w13:md:1:g0")).0, ExitCode::Usage);
    assert_eq!(call(&mut node, &cred, "stack.verify", BTreeMap::from([("freshness_required".into(), JsonValue::Bool(true))]), None).0, ExitCode::Usage);
    assert_eq!(call(&mut node, &cred, "stack.verify", BTreeMap::from([
        ("last_verified_date".into(), JsonValue::string("2026-01-01")), ("as_of_date".into(), JsonValue::string("2026-01-01")),
        ("cadence_days".into(), JsonValue::string("-1")),
    ]), None).0, ExitCode::Usage);
    assert_eq!(call(&mut node, &cred, "time.gasday.show", BTreeMap::from([
        ("date".into(), JsonValue::string("2026-03-07")), ("attach_d_plus_3".into(), JsonValue::Bool(true)),
    ]), None).0, ExitCode::DomainLaw);
    assert_eq!(call(&mut node, &cred, "time.gasday.show", BTreeMap::from([
        ("date".into(), JsonValue::string("2026-03-07")), ("nonotice_available_unix".into(), JsonValue::unsigned(1000)),
    ]), None).0, ExitCode::Usage);
    for ctrl_id in ["restricted:cascadascada", "restricted:adminconsoled", "restricted:controls_room", "restricted:myplc", "restricted:opshmi"] {
        let (le, lenv) = call(&mut node, &cred, "lane.show", BTreeMap::from([("id".into(), JsonValue::string(ctrl_id))]), None);
        assert_eq!(le, ExitCode::Authorization, "{ctrl_id} must refuse 408");
        assert_eq!(lenv.get("refusal").and_then(|r| r.get("code")), Some(&JsonValue::string("FPLINE-REF-408")));
    }
    for ok_id in ["subcascada", "unconsoled"] {
        let (le, _) = call(&mut node, &cred, "lane.show", BTreeMap::from([("id".into(), JsonValue::string(ok_id))]), None);
        assert_eq!(le, ExitCode::Ok, "benign `{ok_id}` must not false-positive 408");
    }
    let (imax_e, _) = call(&mut node, &cred, "position.event.register", BTreeMap::from([
        ("record_kind".into(), JsonValue::string("coverage")), ("system_key".into(), JsonValue::string("SYS-MAX")),
        ("search_record_digest".into(), JsonValue::string(dig(b"smax"))), ("available_at_unix_secs".into(), JsonValue::string(i64::MAX.to_string())),
    ]), Some("fpline1:sho.deplocal.1:pev:w13:MAX:1:g0"));
    assert_eq!(imax_e, ExitCode::Usage, "i64::MAX timestamp must refuse 201, not 500");

    // 6. Track B #2 (BD-384 business calendar) on time.gasday.show and obligation.register.
    let bcal = JsonValue::Object(BTreeMap::from([
        ("calendar_id".into(), JsonValue::string("CAL-FERC-US")),
        ("jurisdiction".into(), JsonValue::string("US")), ("authority".into(), JsonValue::string("FERC")),
        ("rule".into(), JsonValue::string("18-CFR-284.13")), ("zone".into(), JsonValue::string("America/Chicago")),
        ("effective_from".into(), JsonValue::string("2026-01-01")), ("effective_to".into(), JsonValue::string("2027-01-01")),
        ("weekend".into(), JsonValue::Array(vec![JsonValue::unsigned(6), JsonValue::unsigned(7)])),
        ("holidays".into(), JsonValue::Array(vec![JsonValue::string("2026-02-12"), JsonValue::string("2026-02-16")])),
        ("sources".into(), JsonValue::Array(vec![JsonValue::Object(BTreeMap::from([
            ("reference".into(), JsonValue::string("synthetic-opm-2026")), ("digest".into(), JsonValue::string(dig(b"opm-2026"))),
        ]))])),
    ]));
    let (gd_e, gd_env) = call(&mut node, &cred, "time.gasday.show", BTreeMap::from([
        ("date".into(), JsonValue::string("2026-01-15")), ("business_calendar".into(), bcal.clone()),
    ]), None);
    assert_eq!(gd_e, ExitCode::Ok, "{gd_env:?}");
    let nn = gd_env.get("data").unwrap().get("nonotice_deadlines").unwrap();
    assert_eq!(nn.get("monthly_revision_reason"), Some(&JsonValue::string("resolved")));
    assert_eq!(nn.get("monthly_revision_date"), Some(&JsonValue::string("2026-02-17")));
    let (obn_e, obn_env) = call(&mut node, &cred, "obligation.register", BTreeMap::from([
        ("id".into(), JsonValue::string("ob_w13_nn")), ("kind".into(), JsonValue::string("OB-NONOTICE")),
        ("event".into(), JsonValue::string("reserve")), ("subject".into(), JsonValue::string("s-nn")),
        ("gas_day".into(), JsonValue::string("2026-01-15")), ("business_calendar".into(), bcal),
    ]), Some("fpline1:sho.deplocal.1:post:w13:nn:1:g0"));
    assert_eq!(obn_e, ExitCode::Ok, "{obn_env:?}");
    assert_eq!(obn_env.get("data").unwrap().get("monthly_revision_date"), Some(&JsonValue::string("2026-02-17")));

    // 7. Scout bugs #1/#2/#4 (pure CAS w/o _idem_*, source_digests) + W12-SV-4 (rm26-6 alias) + Track B #3 (BD-396 decision_header).
    let (fi_e, fi_env) = call(&mut node, &cred, "filing.ingest", BTreeMap::from([
        ("fact_id".into(), JsonValue::string("fact-w13-1")), ("company_id".into(), JsonValue::string("C000118")),
        ("report_year".into(), JsonValue::unsigned(2025)), ("amount_mantissa".into(), JsonValue::string("100000")),
        ("amount_scale".into(), JsonValue::unsigned(2)), ("amount_unit".into(), JsonValue::string("USD")),
    ]), Some("fpline1:sho.deplocal.1:fil:w13:f1:1:g0"));
    assert_eq!(fi_e, ExitCode::Ok, "{fi_env:?}");
    let fi_anc = fi_env.get("anchor").and_then(JsonValue::as_str).unwrap().to_owned();
    let fi_cas_hex = fi_env.get("data").unwrap().get("cas_blake3").unwrap().as_str().unwrap().to_owned();
    let cas_check = fpline_object::CasStore::open(dir.join("cas")).unwrap();
    let (_, fi_raw) = cas_check.get_verified(fpline_core::Digest::parse_hex(&fi_cas_hex).unwrap()).unwrap();
    assert!(!String::from_utf8_lossy(&fi_raw).contains("_idem_"), "filing.ingest leaked _idem_* into CAS");

    // The rm26-6 alias computes as the canonical rm26_6 recipe.
    let rm_args = BTreeMap::from([
        ("recipe".into(), JsonValue::string("rm26-6")),
        ("prev_ceiling_hundredths_cent".into(), JsonValue::string("10000")),
        ("ppi_prev_scaled".into(), JsonValue::string("1020000")),
        ("ppi_prev2_scaled".into(), JsonValue::string("1000000")),
    ]);
    let (rm_e, rm_env) = call(&mut node, &cred, "ratebase.screen", rm_args.clone(), None);
    assert_eq!(rm_e, ExitCode::Ok, "{rm_env:?}");
    assert_eq!(rm_env.get("data").unwrap().get("recipe"), Some(&JsonValue::string("rm26_6")));
    // It has no source archive, so it cannot be registered (BD-092), under the canonical key or otherwise.
    let scr_head = node.ledger().head(ContextId::CellScr);
    let mut reg_args = rm_args;
    reg_args.extend([
        ("company_id".into(), JsonValue::string("C000118")), ("year".into(), JsonValue::unsigned(2025)),
    ]);
    let (rm_e, rm_env) = call(&mut node, &cred, "ratebase.screen.register", reg_args.clone(),
        Some("fpline1:sho.deplocal.1:rsc:C000118:rm26_6:FY2025:g0"));
    assert_eq!(rm_e, ExitCode::DomainLaw, "{rm_env:?}");
    assert_eq!(rm_env.get("refusal").unwrap().get("code"), Some(&JsonValue::string("FPLINE-REF-270")));
    // A name that is no recipe at all is a usage error instead.
    reg_args.insert("recipe".into(), JsonValue::string("rm26_7"));
    let (rm_e, rm_env) = call(&mut node, &cred, "ratebase.screen.register", reg_args,
        Some("fpline1:sho.deplocal.1:rsc:C000118:rm26_7:FY2025:g0"));
    assert_eq!(rm_e, ExitCode::Usage, "{rm_env:?}");
    assert_eq!(rm_env.get("refusal").unwrap().get("code"), Some(&JsonValue::string("FPLINE-REF-201")));
    assert_eq!(node.ledger().head(ContextId::CellScr), scr_head);
    // Register an admitted witness ror_interval screen for packet.prepare (required by RateBasis join guard) and test BD-396 decision_header!
    let w13_world = "sho.deplocal.1";
    let w13_principal = "op-w13";
    let w13_src = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
    let w13_terms = dig(b"w13-ror-terms");
    let w13_obs = dig(b"w13-ror-obs-policy");
    let y25_s: i64 = 1_735_689_600;
    let y26_s: i64 = 1_767_225_600;
    let pub_25: i64 = y26_s + 86_400;
    let cut_25: i64 = pub_25 + 86_400;
    let jparse = |s: &str| fpline_envelope::json::parse(s.as_bytes()).unwrap();
    let mut ingest_w13 = |kind: &str, subj: &str, payload: &str| {
        let (ex, env) = call(&mut node, &cred, "filing.ingest", BTreeMap::from([
            ("record_kind".into(), JsonValue::string(kind)),
            ("subject".into(), JsonValue::string(subj)),
            ("payload".into(), jparse(payload)),
        ]), Some(&format!("fpline1:{w13_world}:raw:w13:{subj}:NT:g0")));
        assert_eq!(ex, ExitCode::Ok, "w13 witness ingest {kind}/{subj} failed: {env:?}");
    };
    ingest_w13("admitted_disclosure_policy", "pol-w13", &format!(
        r#"{{"epoch":1,"worlds":[{{"world":"{w13_world}","label":[]}}],"entitlements":[{{"id":"ent-w13","principal":"{w13_principal}","world":"{w13_world}","compartments":["internal"],"purposes":["analysis"],"access":"content","validity":{{"start":0,"end":4000000000}}}}],"rights":[{{"id":"rg-w13","source":"{w13_src}","terms":"{w13_terms}","world":"{w13_world}","recipients":["{w13_principal}"],"purposes":["analysis"],"venues":[{{"type":"internal","name":"internal-ror"}}],"forms":["typed_value"],"validity":{{"start":0,"end":4000000000}}}}]}}"#
    ));
    ingest_w13("admitted_legal_fact", "act-w13-ror", &format!(
        r#"{{"kind":"filing_act","issuer":{{"type":"transporter","id":"C000118"}},"instrument":{{"identity":"f2-w13","version":"original","locator":"form2/2025"}},"act":{{"actor":"filer","role":"officer","world":"{w13_world}","at":{pub_25},"receipt":"{}","origin":"ingested"}},"payload":{{"type":"clause","locator":"form2/2025/cover","text_sha256":"{w13_src}"}},"time":{{"act_time":{{"at":{pub_25}}},"effective":{{"start":{y25_s},"end":{y26_s}}},"publication_time":{{"at":{pub_25}}},"record_time":{{"source":"filing","observed_at":{pub_25},"offset_bound":0}}}},"status":"filed","jurisdiction":"nga4","provenance":{{"sources":["{w13_src}"]}},"input_restrictions":[{{"kind":"source","id":"{w13_src}","label":[],"rights":[{{"source":"{w13_src}","terms":"{w13_terms}"}}]}}],"confidentiality":[],"rights":[{{"source":"{w13_src}","terms":"{w13_terms}"}}],"available_to_decider":{{"at":{pub_25}}}}}"#,
        dig(b"w13-f2-act")
    ));
    let mut ror_cells = Vec::new();
    for (cid_k, term, pos, acct, pg, ln, val) in [
        ("noi", "operating_income", "annual", "400", "114", "26", 2_000_000_000i64),
        ("nup", "net_utility_plant", "closing", "101", "110", "2", 12_000_000_000),
        ("adit", "adit", "closing", "282", "112", "62", 2_000_000_000),
        ("wc", "working_capital", "closing", "154", "110", "35", 500_000_000),
        ("ra", "regulatory_assets", "closing", "182", "111", "72", 200_000_000),
        ("rl", "regulatory_liabilities", "closing", "254", "113", "60", 200_000_000),
        ("ws", "worksheet:adj501g", "closing", "501", "501", "1", 200_000_000),
    ] {
        let period = if pos == "annual" { format!(r#"{{"start":{y25_s},"end":{y26_s}}}"#) } else { format!(r#"{{"instant":{y26_s}}}"#) };
        let cell_obj = format!(r#"{{"respondent":"C000118","form":"2","period":{period},"locator":{{"type":"page_line","page":"{pg}","line":"{ln}","column":"end"}}}}"#);
        ingest_w13("admitted_filing_fact", &format!("f2-w13-{cid_k}"), &format!(
            r#"{{"world":"{w13_world}","key":{{"cell":{cell_obj},"vintage":"originally_filed"}},"filing_id":"f2-w13","filing_act_ref":"act-w13-ror","value":{{"type":"money","ccy":"USD","minor":"{val}"}},"publication_time":{{"at":{pub_25}}},"raw_token":"{val}","source_sha256":"{w13_src}","extraction":{{"parser":"xbrl","parser_version":"v1"}},"rights":[{{"source":"{w13_src}","terms":"{w13_terms}"}}],"source_restrictions":{{"rights":[{{"source":"{w13_src}","terms":"{w13_terms}"}}]}},"admission_restrictions":{{"rights":[{{"source":"{w13_src}","terms":"{w13_terms}"}}]}},"available_to_decider":{{"at":{pub_25}}}}}"#
        ));
        ror_cells.push(format!(
            r#"{{"id":"{cid_k}","term":"{term}","position":"{pos}","part_201_account":"{acct}","cell":{cell_obj},"extraction":{{"parser":"xbrl","parser_version":"v1"}},"source_sha256s":["{w13_src}"]}}"#
        ));
    }
    let mk_card = |c: &str, rb: &str, ws: Option<&str>| {
        let ws_f = ws.map(|w| format!(r#","worksheet_501g":"{w}""#)).unwrap_or_default();
        format!(
            r#"{{"construction":"{c}","method":"meth-{c}","metric":"return_on_rate_base","base_timing":"ending","tax_regime":"corporate","noi_definition":"noi-v1","capital_structure_basis":"total-capital","debt_cost_basis":"embedded","effective":{{"start":{y25_s},"end":{y26_s}}},"rate_base":{rb},"operating_income":{{"operating_income":1}},"source_sha256":"{w13_src}","admission_restrictions":{{"rights":[{{"source":"{w13_src}","terms":"{w13_terms}"}}]}},"available_to_decider":{{"at":{pub_25}}}{ws_f}}}"#
        )
    };
    let cards_json = format!(
        "[{},{},{}]",
        mk_card("C1", r#"{"net_utility_plant":1,"adit":-1}"#, None),
        mk_card("C2", r#"{"net_utility_plant":1,"adit":-1,"working_capital":1,"regulatory_assets":1,"regulatory_liabilities":-1}"#, None),
        mk_card("C3", r#"{"net_utility_plant":1,"adit":-1,"worksheet:adj501g":1}"#, Some("ws-501g-v1")),
    );
    ingest_w13("admitted_ror_population", "ror-pop-w13", &format!(
        r#"{{"id":"ror-pop-w13","recipe_digest":"{}","scope":{{"world":"{w13_world}","context":"CELL-FIL","principal":"{w13_principal}","observation_policy":"{w13_obs}"}},"vintage_policy":{{"type":"latest_as_known_at","at":{cut_25}}},"calendar_year":2025,"reporting_utc_offset_seconds":0,"cards":{cards_json},"members":[{{"respondent":"C000118","cells":[{}]}}],"admission_restrictions":{{"rights":[{{"source":"{w13_src}","terms":"{w13_terms}"}}]}},"available_to_decider":{{"at":{pub_25}}}}}"#,
        dig(b"w13-ror-recipe"),
        ror_cells.join(","),
    ));
    let use_ror = jparse(&format!(
        r#"{{"venue":{{"type":"internal","name":"internal-ror"}},"form":"typed_value","sources":[{{"source":"{w13_src}","terms":"{w13_terms}"}}]}}"#
    ));
    let (ror_e, ror_env) = call(&mut node, &cred, "ratebase.screen.register", BTreeMap::from([
        ("recipe".into(), JsonValue::string("ror_interval")), ("company_id".into(), JsonValue::string("C000118")),
        ("year".into(), JsonValue::unsigned(2025)),
        ("mapping_id".into(), JsonValue::string("ror-pop-w13")),
        ("policy_id".into(), JsonValue::string("pol-w13")),
        ("cut_unix_secs".into(), JsonValue::Number(cut_25.to_string())),
        ("disclosure_use".into(), use_ror),
    ]), Some("fpline1:sho.deplocal.1:rsc:C000118:ror_interval:FY2025:g0"));
    assert_eq!(ror_e, ExitCode::Ok, "{ror_env:?}");
    let scr_id = ror_env.get("data").unwrap().get("screen_id").unwrap().as_str().unwrap().to_owned();

    // packet.prepare rejects invalid decision_header (exact FPLINE-REF-201 InvalidDecisionHeader) and validates/pins real ManifoldDecisionHeader (BD-396)!
    let pkt_key = format!("fpline1:sho.deplocal.1:pkt:C000118:{scr_id}:FY2025:g0");
    let (bp_e, bp_env) = call(&mut node, &cred, "packet.prepare", BTreeMap::from([
        ("company_id".into(), JsonValue::string("C000118")), ("year".into(), JsonValue::unsigned(2025)),
        ("screen_ref".into(), JsonValue::string(&scr_id)),
        ("decision_header".into(), JsonValue::Object(BTreeMap::from([("schema_version".into(), JsonValue::unsigned(99))]))),
    ]), Some(&pkt_key));
    assert_eq!(bp_e, ExitCode::DomainLaw, "{bp_env:?}");
    assert_eq!(bp_env.get("refusal").and_then(|r| r.get("code")), Some(&JsonValue::string("FPLINE-REF-201")), "{bp_env:?}");
    assert!(format!("{bp_env:?}").contains("decision_header"), "{bp_env:?}");
    let sc = "scen_w13".to_owned();
    let mut s0 = AlternativeStatsSlot::empty_for_scenario(&sc); s0.owner_pv_mean = Some("10.0".into()); s0.system_value_pv = Some("12.0".into());
    let mut s1 = AlternativeStatsSlot::empty_for_scenario(&sc); s1.owner_pv_mean = Some("15.0".into()); s1.system_value_pv = Some("20.0".into());
    let mut hdr = ManifoldDecisionHeader {
        schema_version: 1, record_id: None, family: DecisionFamily::RateEventDecision,
        question: "Execute w13 rate step?".into(), owner_role: "vp_rates".into(), position_event: "pev_w13".into(),
        as_known_at: fi_anc.clone(), anchor_unix_secs: 1_796_083_200, as_of_cut_unix_secs: 1_796_169_600,
        scenario_set_id: sc.clone(), has_discrete_info_option: false,
        alternatives: vec![
            DecisionAlternative { id: "alt_dn".into(), kind: AlternativeKind::DoNothing, label: "Hold".into(), stats: s0 },
            DecisionAlternative { id: "alt_go".into(), kind: AlternativeKind::Action, label: "Go".into(), stats: s1 },
        ],
        value_terms: vec![ValueTerm::owner_captured("vt_owner_01", "alt_go", &sc, "5.0", "USD_MM", CaptureAttribution { cat_id: "cat_w13_01".into(), authority_citation: "18 CFR 342.3".into() })],
        legality: LegalitySummary { lgl_id: "lgl_w13_01".into(), removed_alternatives: vec![RemovedAlternative { alternative_id: "alt_x".into(), refusal_code: 241, reason: "undue".into() }] },
        flips: vec![FlipEntry { flip_id: "flip_01".into(), scenario_set_id: sc, driver: "ppi".into(), threshold_decimal: "0.0".into(), dsc_ref: None }],
        wcm: vec!["ceiling reset".into()],
        registered_forecasts: vec![RegisteredForecastRef { fc_id: "fc_w13_01".into(), registered_unix_secs: 1_796_000_000 }],
        voi: VoiEntry::NotApplicable { reason: "none".into() },
        uu: Some(UnmodelledFlipMargin { margin_decimal: "1.0".into(), unit: "USD_MM".into(), ambiguity_contract: None, epsilon_decimal: None, dsc_ref: None }),
        knowledge_state: KnowledgeState::Provisional, monitors: vec!["mon_w13".into()], kill_gates: vec!["kg_w13".into()],
        signoffs_required: vec!["cfo".into()], null_policy: "np1".into(),
        refusals: vec![HeaderRefusalItem { code: 241, title: "Undue".into(), detail: "removed".into() }],
        metadata: BTreeMap::new(),
    };
    let exp_hid = hdr.content_id().unwrap();
    hdr.record_id = Some(exp_hid.clone());
    let mut hdr_val = fpline_envelope::json::parse(&hdr.to_canonical_json_bytes().unwrap()).unwrap();
    // Wave-14 W13-SV-5: inject an unvalidated extra key; packet.prepare MUST store canonical decision_header without it!
    if let JsonValue::Object(ref mut hm) = hdr_val { hm.insert("approved_by_board".into(), JsonValue::Bool(true)); }
    let (gp_e, gp_env) = call(&mut node, &cred, "packet.prepare", BTreeMap::from([
        ("company_id".into(), JsonValue::string("C000118")), ("year".into(), JsonValue::unsigned(2025)),
        ("screen_ref".into(), JsonValue::string(&scr_id)), ("decision_header".into(), hdr_val),
    ]), Some(&pkt_key));
    assert_eq!(gp_e, ExitCode::Ok, "{gp_env:?}");
    assert_eq!(gp_env.get("data").unwrap().get("decision_header_id"), Some(&JsonValue::string(exp_hid)));
    let pkt_cas_hex = gp_env.get("data").unwrap().get("cas_blake3").unwrap().as_str().unwrap();
    let (_, pkt_raw) = fpline_object::CasStore::open(dir.join("cas")).unwrap().get_verified(fpline_core::Digest::parse_hex(pkt_cas_hex).unwrap()).unwrap();
    assert!(!String::from_utf8_lossy(&pkt_raw).contains("approved_by_board"), "uncanonicalized extra decision_header key leaked into CAS");

    // 8. Forecast register pure CAS + source_digests + Track B #4 correct_resolution (counted -> uncounted, refuse uncounted -> counted 608).
    let sd1 = dig(b"src-1");
    assert_eq!(call(&mut node, &cred, "forecast.register", BTreeMap::from([
        ("question_id".into(), JsonValue::string("q-w13")), ("respondent_id".into(), JsonValue::string("C000118")),
        ("target_start_unix_secs".into(), JsonValue::unsigned(1_800_000_000)),
        ("law_kind".into(), JsonValue::string("bernoulli")), ("probability".into(), JsonValue::string("0.6")),
        ("source_digests".into(), JsonValue::Array(vec![JsonValue::string(&sd1), JsonValue::string(&sd1)])),
    ]), None).0, ExitCode::Usage);
    let (fr_e, fr_env) = call(&mut node, &cred, "forecast.register", BTreeMap::from([
        ("question_id".into(), JsonValue::string("q-w13")), ("respondent_id".into(), JsonValue::string("C000118")),
        ("target_start_unix_secs".into(), JsonValue::unsigned(1_800_000_000)),
        ("law_kind".into(), JsonValue::string("bernoulli")), ("probability".into(), JsonValue::string("0.6")),
        ("source_digests".into(), JsonValue::Array(vec![JsonValue::string(&sd1)])),
    ]), Some("fpline1:sho.deplocal.1:fc:w13:r1:1:g0"));
    assert_eq!(fr_e, ExitCode::Ok, "{fr_env:?}");
    let fc_cas = fr_env.get("data").unwrap().get("cas_blake3").unwrap().as_str().unwrap().to_owned();
    let (_, fc_raw) = fpline_object::CasStore::open(dir.join("cas")).unwrap().get_verified(fpline_core::Digest::parse_hex(&fc_cas).unwrap()).unwrap();
    assert!(!String::from_utf8_lossy(&fc_raw).contains("_idem_"), "forecast.register leaked _idem_* into CAS");
    let reg_id = fr_env.get("data").unwrap().get("registration_id").unwrap().as_str().unwrap().to_owned();
    let comm_hex = fr_env.get("data").unwrap().get("commitment_digest").unwrap().as_str().unwrap().to_owned();
    let comm_dig = fpline_core::Digest::parse_hex(&comm_hex).unwrap();
    let (rs_e, rs_env) = call(&mut node, &cred, "forecast.resolve", BTreeMap::from([
        ("registration_id".into(), JsonValue::string(&reg_id)),
        ("receipt_unix_secs".into(), JsonValue::unsigned(1_799_000_000)),
        ("disclosure_unix_secs".into(), JsonValue::unsigned(1_800_100_000)),
        ("trust_anchor_digest".into(), JsonValue::string(dig(b"ta"))),
        ("proof_hex".into(), JsonValue::string(&comm_hex)),
        ("receipt_token_digest".into(), JsonValue::string(hash(comm_dig.as_bytes()).to_hex())),
        ("observation_source_digest".into(), JsonValue::string(dig(b"obs-w13"))),
        ("outcome_occurred".into(), JsonValue::Bool(true)),
    ]), Some("fpline1:sho.deplocal.1:fc:w13:res1:1:g0"));
    assert_eq!(rs_e, ExitCode::Ok, "{rs_env:?}");
    let res_dig = rs_env.get("data").unwrap().get("resolution_digest").unwrap().as_str().unwrap().to_owned();
    // Zero evidence_digest refused 608.
    let (cz_e, cz_env) = call(&mut node, &cred, "forecast.resolve", BTreeMap::from([
        ("registration_id".into(), JsonValue::string(&reg_id)),
        ("correct_disposition".into(), JsonValue::string("uncounted")),
        ("correction_reason".into(), JsonValue::string("erratum")),
        ("evidence_digest".into(), JsonValue::string("0".repeat(64))),
    ]), None);
    assert_eq!(cz_e, ExitCode::Authorization);
    assert_eq!(cz_env.get("refusal").and_then(|r| r.get("code")), Some(&JsonValue::string("FPLINE-REF-608")));
    // Valid downgrade Counted -> Uncounted chains prior_resolution_digest.
    let (co_e, co_env) = call(&mut node, &cred, "forecast.resolve", BTreeMap::from([
        ("registration_id".into(), JsonValue::string(&reg_id)),
        ("correct_disposition".into(), JsonValue::string("uncounted")),
        ("correction_reason".into(), JsonValue::string("post-audit erratum")),
        ("evidence_digest".into(), JsonValue::string(dig(b"erratum-ev"))),
    ]), Some("fpline1:sho.deplocal.1:fc:w13:cor1:1:g0"));
    assert_eq!(co_e, ExitCode::Ok, "{co_env:?}");
    assert_eq!(co_env.get("data").unwrap().get("prior_resolution_digest"), Some(&JsonValue::string(&res_dig)));
    assert_eq!(co_env.get("data").unwrap().get("new_disposition"), Some(&JsonValue::string("uncounted")));
    // Illegal promotion Uncounted -> Counted refused 608!
    let (cp_e, cp_env) = call(&mut node, &cred, "forecast.resolve", BTreeMap::from([
        ("registration_id".into(), JsonValue::string(&reg_id)),
        ("correct_disposition".into(), JsonValue::string("counted")),
        ("evidence_digest".into(), JsonValue::string(dig(b"promote-ev"))),
    ]), None);
    assert_eq!(cp_e, ExitCode::Authorization);
    assert_eq!(cp_env.get("refusal").and_then(|r| r.get("code")), Some(&JsonValue::string("FPLINE-REF-608")));
    // Wave-14 W13-SV-7: 2nd chained correction (uncounted -> void) chains from cor1 digest!
    let cor1_dig = co_env.get("data").unwrap().get("correction_digest").unwrap().as_str().unwrap().to_owned();
    let (co2_e, co2_env) = call(&mut node, &cred, "forecast.resolve", BTreeMap::from([
        ("registration_id".into(), JsonValue::string(&reg_id)),
        ("correct_disposition".into(), JsonValue::string("void")),
        ("correction_reason".into(), JsonValue::string("second correction")),
        ("evidence_digest".into(), JsonValue::string(dig(b"void-ev"))),
    ]), Some("fpline1:sho.deplocal.1:fc:w13:cor2:1:g0"));
    assert_eq!(co2_e, ExitCode::Ok, "{co2_env:?}");
    assert_eq!(co2_env.get("data").unwrap().get("prior_resolution_digest"), Some(&JsonValue::string(&cor1_dig)));
    let cor2_dig = co2_env.get("data").unwrap().get("correction_digest").unwrap().as_str().unwrap().to_owned();

    // 9. Track B #5 (pure bounded filing decoders: etariff_xml, dbf, bls, ecfr_xml + invalid record_kind + expected_sha256).
    assert_eq!(call(&mut node, &cred, "filing.ingest", BTreeMap::from([("record_kind".into(), JsonValue::string("bogus_kind"))]), None).0, ExitCode::Usage);
    let et_xml = include_str!("../../fpline-filing/fuzz/corpus/etariff_xml/synthetic_export.xml");
    assert_eq!(call(&mut node, &cred, "filing.ingest", BTreeMap::from([
        ("record_kind".into(), JsonValue::string("etariff_xml")), ("raw_xml".into(), JsonValue::string(et_xml)),
        ("expected_sha256".into(), JsonValue::string("0".repeat(64))),
    ]), None).0, ExitCode::Usage);
    let (et_e, et_env) = call(&mut node, &cred, "filing.ingest", BTreeMap::from([
        ("record_kind".into(), JsonValue::string("etariff_xml")), ("raw_xml".into(), JsonValue::string(et_xml)),
    ]), Some("fpline1:sho.deplocal.1:fil:w13:et:1:g0"));
    assert_eq!(et_e, ExitCode::Ok, "{et_env:?}");
    assert_eq!(et_env.get("data").unwrap().get("record_count"), Some(&JsonValue::unsigned(1)));
    let et_cas_pfx = &et_env.get("data").unwrap().get("cas_root").unwrap().as_str().unwrap()[..12];
    // Wave-14 W13-SV-4: real non-empty queries verify record_title, plain text (NOT raw RTF), and CAS-prefixed tariff_id!
    let (ts_e, ts_env) = call(&mut node, &cred, "tariff.search", BTreeMap::from([("query".into(), JsonValue::string("Synthetic tariff text."))]), None);
    assert_eq!(ts_e, ExitCode::Ok, "{ts_env:?}");
    assert!(matches!(ts_env.get("data").and_then(|d| d.get("rows")), Some(JsonValue::Array(a)) if a.iter().any(|r| {
        r.get("pipeline_id") == Some(&JsonValue::string("C001060"))
            && r.get("title") == Some(&JsonValue::string("Synthetic tariff record"))
            && r.get("tariff_id").and_then(JsonValue::as_str).is_some_and(|id| id.starts_with(&format!("etrf-{et_cas_pfx}-")))
    })), "decoded eTariff record must index record_title, plain text, and CAS-scoped tariff_id: {ts_env:?}");
    let (_, rtf_env) = call(&mut node, &cred, "tariff.search", BTreeMap::from([("query".into(), JsonValue::string("rtf1"))]), None);
    assert!(matches!(rtf_env.get("data").and_then(|d| d.get("rows")), Some(JsonValue::Array(a)) if a.is_empty()), "raw RTF markup must not override record_plain_text: {rtf_env:?}");
    let bls_rows = (1u8..=12).map(|m| format!(r#"{{"year":"2025","period":"M{m:02}","value":"{m}.030","footnotes":[{{}}]}}"#)).collect::<Vec<_>>().join(",");
    let bls_json = format!(r#"{{"status":"REQUEST_SUCCEEDED","message":[],"Results":{{"series":[{{"seriesID":"WPUFD49207","data":[{bls_rows}]}}]}}}}"#);
    // An invalid last observation must fail before committing the record or
    // consuming the idempotency key needed for the corrected input.
    let (bad_exit, bad_env) = call(&mut node, &cred, "filing.ingest", BTreeMap::from([
        ("record_kind".into(), JsonValue::string("bls")),
        ("raw_json".into(), JsonValue::string(bls_json.replace("12.030", "N/A"))),
        ("series_id".into(), JsonValue::string("WPUFD49207")), ("year".into(), JsonValue::unsigned(2025)),
    ]), Some("fpline1:sho.deplocal.1:fil:w13:bls:1:g0"));
    assert_eq!(bad_exit, ExitCode::Usage, "{bad_env:?}");
    assert!(bad_env.get("data").and_then(|data| data.get("observations")).is_none());
    let (bl_e, bl_env) = call(&mut node, &cred, "filing.ingest", BTreeMap::from([
        ("record_kind".into(), JsonValue::string("bls")), ("raw_json".into(), JsonValue::string(&bls_json)),
        ("series_id".into(), JsonValue::string("WPUFD49207")), ("year".into(), JsonValue::unsigned(2025)),
    ]), Some("fpline1:sho.deplocal.1:fil:w13:bls:1:g0"));
    assert_eq!(bl_e, ExitCode::Ok, "{bl_env:?}");
    assert_eq!(bl_env.get("data").unwrap().get("observation_count"), Some(&JsonValue::unsigned(12)));
    assert_eq!(bl_env.get("data").unwrap().get("raw_monthly_mean_exact"), Some(&JsonValue::string("653/100")));
    assert_eq!(bl_env.get("data").unwrap().get("parser_id"), Some(&JsonValue::string("bls.ppi.api-json@1")));
    assert_eq!(call(&mut node, &cred, "filing.ingest", BTreeMap::from([
        ("record_kind".into(), JsonValue::string("bls")), ("raw_json".into(), JsonValue::string(&bls_json)),
        ("series_id".into(), JsonValue::string("WPUFD49207")), ("year".into(), JsonValue::unsigned(2025)),
        ("expected_sha256".into(), JsonValue::string("0".repeat(64))),
    ]), None).0, ExitCode::Usage);
    let ecfr_xml = r#"<DIV8 N="284.13" TYPE="SECTION" hierarchy_metadata="{&quot;path&quot;:&quot;/on/_SUBSTITUTE_DATE_/title-18/section-284.13&quot;}"><HEAD>§ 284.13 Synthetic.</HEAD><P>(a) First.</P></DIV8>"#;
    let (ec_e, ec_env) = call(&mut node, &cred, "filing.ingest", BTreeMap::from([
        ("record_kind".into(), JsonValue::string("ecfr_xml")), ("raw_xml".into(), JsonValue::string(ecfr_xml)),
        ("title".into(), JsonValue::unsigned(18)), ("part".into(), JsonValue::string("284")),
        ("edition".into(), JsonValue::string("2026-01-01")),
    ]), Some("fpline1:sho.deplocal.1:fil:w13:ecfr:1:g0"));
    assert_eq!(ec_e, ExitCode::Ok, "{ec_env:?}");
    assert_eq!(ec_env.get("data").unwrap().get("section_count"), Some(&JsonValue::unsigned(1)));
    // Minimal valid DBF (v0x03, 1 numeric field ROW len 3, 1 record " 42").
    let mut dbf = vec![0u8; 32 + 32 + 1 + 4 + 1];
    dbf[0] = 0x03; dbf[1..4].copy_from_slice(&[120, 12, 31]); dbf[4] = 1; dbf[8] = 65; dbf[10] = 4; dbf[29] = 0x03;
    dbf[32..35].copy_from_slice(b"ROW"); dbf[43] = b'N'; dbf[48] = 3;
    dbf[64] = 0x0D; dbf[65] = b' '; dbf[66..69].copy_from_slice(b" 42"); dbf[69] = 0x1A;
    let dbf_hex: String = dbf.iter().map(|b| format!("{b:02x}")).collect();
    assert_eq!(call(&mut node, &cred, "filing.ingest", BTreeMap::from([
        ("record_kind".into(), JsonValue::string("dbf")), ("dbf_hex".into(), JsonValue::string(&dbf_hex)),
        ("expected_sha256".into(), JsonValue::string("0".repeat(64))),
    ]), None).0, ExitCode::Usage);
    let (db_e, db_env) = call(&mut node, &cred, "filing.ingest", BTreeMap::from([
        ("record_kind".into(), JsonValue::string("dbf")), ("dbf_hex".into(), JsonValue::string(dbf_hex)),
    ]), Some("fpline1:sho.deplocal.1:fil:w13:dbf:1:g0"));
    assert_eq!(db_e, ExitCode::Ok, "{db_env:?}");
    assert_eq!(db_env.get("data").unwrap().get("field_count"), Some(&JsonValue::unsigned(1)));
    assert_eq!(db_env.get("data").unwrap().get("record_count"), Some(&JsonValue::unsigned(1)));

    // Wave-14 W13-SV-1: adverse FAIL citing earlier same-stage PASS must NOT be dropped as SelfWitness!
    let (gp2_e, gp2_env) = call(&mut node, &ci, "gate.register", BTreeMap::from([
        ("gate_id".into(), JsonValue::string("GATE-CORE-02")), ("stage".into(), JsonValue::string("M0")),
        ("outcome".into(), JsonValue::string("PASS")), ("claim_kind".into(), JsonValue::string("K")),
        ("commit".into(), JsonValue::string("w14c1")), ("profile".into(), JsonValue::string("m0")),
        ("log_digest".into(), JsonValue::string(dig(b"l1"))), ("trace_digest".into(), JsonValue::string(dig(b"t1"))),
    ]), Some("fpline1:sho.deplocal.1:gate:GATE-CORE-02:M0:W14P1:g0"));
    assert_eq!(gp2_e, ExitCode::Ok, "{gp2_env:?}");
    let gtr_p1 = gp2_env.get("data").unwrap().get("record_id").unwrap().as_str().unwrap().to_owned();
    let (gf2_e, gf2_env) = call(&mut node, &ci, "gate.register", BTreeMap::from([
        ("gate_id".into(), JsonValue::string("GATE-CORE-02")), ("stage".into(), JsonValue::string("M0")),
        ("outcome".into(), JsonValue::string("FAIL")), ("claim_kind".into(), JsonValue::string("K")),
        ("reason".into(), JsonValue::string("regressed")),
        ("commit".into(), JsonValue::string("w14c1")), ("profile".into(), JsonValue::string("m0")),
        ("log_digest".into(), JsonValue::string(dig(b"l2"))), ("trace_digest".into(), JsonValue::string(dig(b"t2"))),
        ("cited_prerequisites".into(), JsonValue::Array(vec![JsonValue::string(&gtr_p1)])),
    ]), Some("fpline1:sho.deplocal.1:gate:GATE-CORE-02:M0:W14F1:g0"));
    assert_eq!(gf2_e, ExitCode::Ok, "{gf2_env:?}");
    let gf2_id = gf2_env.get("data").unwrap().get("record_id").unwrap().as_str().unwrap().to_owned();
    let (_, gc2_env) = call(&mut node, &cred, "gate.check", BTreeMap::from([
        ("gate_id".into(), JsonValue::string("GATE-CORE-02")), ("commit".into(), JsonValue::string("w14c1")),
    ]), None);
    assert_eq!(gc2_env.get("data").and_then(|d| d.get("overall_pass")), Some(&JsonValue::Bool(false)), "adverse FAIL citing same-stage PASS must supersede it: {gc2_env:?}");
    // Wave-14 W13-SV-9 & W14-A-5/11: cross-stage PASS citing FAIL prereq (gf2_id) + FAIL->PASS->NOT-RUN(denom=0) must NOT lift KA-RB-01 hard stop (206)!
    let reviews = register_reviews(&mut node, &ci, "w14c1");
    let (kpf_e, _) = call(&mut node, &ci, "gate.register", BTreeMap::from([
        ("anchor".into(), reviews.0.clone()), ("testlog".into(), reviews.1.clone()),
        ("gate_id".into(), JsonValue::string("KA-RB-01")), ("stage".into(), JsonValue::string("M0")),
        ("outcome".into(), JsonValue::string("PASS")), ("claim_kind".into(), JsonValue::string("K")),
        ("commit".into(), JsonValue::string("w14c1")), ("profile".into(), JsonValue::string("m0")),
        ("cited_prerequisites".into(), JsonValue::Array(vec![JsonValue::string(&gf2_id)])),
    ]), Some("fpline1:sho.deplocal.1:gate:KA-RB-01:M0:W14PF:g0"));
    assert_eq!(kpf_e, ExitCode::Ok);
    let (kdl_e, kdl_env) = call(&mut node, &cred, "gate.decision.register", BTreeMap::from([
        ("decision".into(), JsonValue::string("continue")), ("cite".into(), JsonValue::string(&kf_id)),
        ("reason".into(), JsonValue::string("should fail")),
    ]), Some("fpline1:sho.deplocal.1:dec:w14:kdl:1:g0"));
    assert_eq!(kdl_e, ExitCode::DomainLaw, "PASS citing cross-stage FAIL prereq must refuse 206: {kdl_env:?}");
    assert_eq!(kdl_env.get("refusal").and_then(|r| r.get("code")), Some(&JsonValue::string("FPLINE-REF-206")));
    // Valid PASS followed by NOT-RUN (even measured_denominators=0!) on KA-RB-01 cannot lift hard stop!
    assert_eq!(call(&mut node, &ci, "gate.register", BTreeMap::from([
        ("gate_id".into(), JsonValue::string("KA-RB-01")), ("stage".into(), JsonValue::string("M0")),
        ("outcome".into(), JsonValue::string("PASS")), ("claim_kind".into(), JsonValue::string("K")),
        ("commit".into(), JsonValue::string("w14c1")), ("profile".into(), JsonValue::string("m0")),
        ("anchor".into(), reviews.0), ("testlog".into(), reviews.1),
    ]), Some("fpline1:sho.deplocal.1:gate:KA-RB-01:M0:W14PG:g0")).0, ExitCode::Ok);
    assert_eq!(call(&mut node, &ci, "gate.register", BTreeMap::from([
        ("gate_id".into(), JsonValue::string("KA-RB-01")), ("stage".into(), JsonValue::string("M0")),
        ("outcome".into(), JsonValue::string("NOT-RUN")), ("claim_kind".into(), JsonValue::string("K")),
        ("reason".into(), JsonValue::string("independent comparison unavailable")),
        ("measured_denominators".into(), JsonValue::unsigned(0)),
        ("commit".into(), JsonValue::string("w14c1")), ("profile".into(), JsonValue::string("m0")),
        ("log_digest".into(), JsonValue::string(dig(b"kpnr"))), ("trace_digest".into(), JsonValue::string(dig(b"kpnrt"))),
    ]), Some("fpline1:sho.deplocal.1:gate:KA-RB-01:M0:W14NR:g0")).0, ExitCode::Ok);
    let (kdl2_e, kdl2_env) = call(&mut node, &cred, "gate.decision.register", BTreeMap::from([
        ("decision".into(), JsonValue::string("continue")), ("cite".into(), JsonValue::string(&kf_id)),
        ("reason".into(), JsonValue::string("superseded by not-run")),
    ]), Some("fpline1:sho.deplocal.1:dec:w14:kdl2:1:g0"));
    assert_eq!(kdl2_e, ExitCode::DomainLaw, "PASS superseded by denom=0 NOT-RUN must refuse 206: {kdl2_env:?}");
    assert_eq!(kdl2_env.get("refusal").and_then(|r| r.get("code")), Some(&JsonValue::string("FPLINE-REF-206")));

    // 10. Track B #1 + W13-SV-3: `replay.verify` right AFTER non-CELL-FIL writes (gate.register) MUST still compare live projection (`true`)!
    let (rv_e, rv_env) = call(&mut node, &cred, "replay.verify", BTreeMap::new(), None);
    assert_eq!(rv_e, ExitCode::Ok, "{rv_env:?}");
    assert_eq!(rv_env.get("data").unwrap().get("verified"), Some(&JsonValue::Bool(true)));
    assert_eq!(rv_env.get("data").unwrap().get("live_projection_matched"), Some(&JsonValue::Bool(true)));
    assert_eq!(rv_env.get("data").unwrap().get("authority_unchanged"), Some(&JsonValue::Bool(true)));
    let latest_batches = rv_env.get("data").unwrap().get("batches_verified").unwrap().as_str().unwrap_or("0").parse::<u64>().unwrap_or(0);
    let latest_batches = if latest_batches > 0 { latest_batches } else { match rv_env.get("data").unwrap().get("batches_verified") { Some(JsonValue::Number(s)) => s.parse::<u64>().unwrap(), _ => 0 } };
    assert!(matches!(rv_env.get("data").unwrap().get("cas_objects_verified"), Some(JsonValue::Number(s)) if s.parse::<u64>().unwrap_or(0) >= 8), "expected >=8 verified CAS objects: {rv_env:?}");
    let (rvh_e, rvh_env) = call(&mut node, &cred, "replay.verify", BTreeMap::from([("anchor".into(), JsonValue::string(&fi_anc))]), None);
    assert_eq!(rvh_e, ExitCode::Ok, "{rvh_env:?}");
    assert_eq!(rvh_env.get("data").unwrap().get("anchor_id"), Some(&JsonValue::string(&fi_anc)));
    assert_eq!(rvh_env.get("data").unwrap().get("projection_batches_replayed"), Some(&JsonValue::unsigned(1)));
    assert!(matches!(rvh_env.get("data").unwrap().get("batches_verified"), Some(JsonValue::Number(s)) if s.parse::<u64>().unwrap() < latest_batches));
    let (rvu_e, rvu_env) = call(&mut node, &cred, "replay.verify", BTreeMap::from([("anchor".into(), JsonValue::string("anc_9999999999999999"))]), None);
    assert_eq!(rvu_e, ExitCode::Conflict);
    assert_eq!(rvu_env.get("refusal").and_then(|r| r.get("code")), Some(&JsonValue::string("FPLINE-REF-561")));
    let (rvm_e, rvm_env) = call(&mut node, &cred, "replay.verify", BTreeMap::from([("expected_projection_digest".into(), JsonValue::string("0".repeat(64)))]), None);
    assert_eq!(rvm_e, ExitCode::Verification);
    assert_eq!(rvm_env.get("refusal").and_then(|r| r.get("code")), Some(&JsonValue::string("FPLINE-REF-614")));

    // 11. W12-SV-7 & W12-SV-16: duplicate real_lane error hides internal key; lane_secret persists across restart with NEW random session_secret!
    let mk_card = || JsonValue::Object(BTreeMap::from([
        ("card_key".into(), JsonValue::string("TOP-SECRET-CK")), ("kind".into(), JsonValue::string("oil.page700.cos")),
        ("internal_respondent_name".into(), JsonValue::string("Hidden Co")), ("internal_cid".into(), JsonValue::string("C008888")),
        ("horizon_kind".into(), JsonValue::string("annual_unconditioned")), ("year".into(), JsonValue::unsigned(2026)),
        ("is_annual_labelled".into(), JsonValue::Bool(true)), ("unit".into(), JsonValue::string("USD")),
        ("anchor_id".into(), JsonValue::string(&fi_anc)),
        ("cutoff_unix_secs".into(), JsonValue::unsigned(1_790_000_000)), ("resolution_policy".into(), JsonValue::string("p700")),
    ]));
    let (dup_e, dup_env) = call(&mut node, &cred, "forecast.real_lane.evaluate", BTreeMap::from([
        ("cards".into(), JsonValue::Array(vec![mk_card(), mk_card()])),
    ]), None);
    assert_eq!(dup_e, ExitCode::DomainLaw);
    assert!(!format!("{dup_env:?}").contains("TOP-SECRET-CK"), "real_lane error echoed internal card_key: {dup_env:?}");
    let (_, rl1) = call(&mut node, &cred, "forecast.real_lane.evaluate", BTreeMap::from([("cards".into(), JsonValue::Array(vec![mk_card()]))]), None);
    let JsonValue::Array(ps1) = rl1.get("data").unwrap().get("public_summaries").unwrap() else { panic!() };
    let cid1 = ps1[0].get("card_id").unwrap().as_str().unwrap().to_owned();
    // Wave-14 W13-SV-11 & W13-SV-16: identical-mean distinct baseline histories yield DISTINCT bundle_digest; u64::MAX+1 refused 201!
    let mk_hist = |vals: [i64; 3], pfx: &str| JsonValue::Array([2023u64, 2024, 2025].into_iter().zip(vals).map(|(y, v)| JsonValue::Object(BTreeMap::from([
        ("year".into(), JsonValue::unsigned(y)), ("value_minor".into(), JsonValue::string(v.to_string())),
        ("fact_id".into(), JsonValue::string(format!("{pfx}_{y}"))), ("fact_digest".into(), JsonValue::string(dig(format!("{pfx}_{y}").as_bytes()))),
        ("published_at_unix_secs".into(), JsonValue::unsigned(1_700_000_000)),
    ]))).collect());
    let run_bl = |n: &mut ServiceNode, c: &SessionCredential, mult: &str, h: JsonValue| call(n, c, "forecast.real_lane.evaluate", BTreeMap::from([
        ("cards".into(), JsonValue::Array(vec![mk_card()])),
        ("baseline".into(), JsonValue::Object(BTreeMap::from([
            ("card_key".into(), JsonValue::string("TOP-SECRET-CK")), ("recipe_id".into(), JsonValue::string("r")),
            ("index_ref".into(), JsonValue::string("idx")), ("index_multiplier_millionths".into(), JsonValue::string(mult)),
            ("persistence_rule".into(), JsonValue::string("prior_year")), ("climatology_window_years".into(), JsonValue::unsigned(3)),
            ("min_clim_history_years".into(), JsonValue::unsigned(3)), ("history".into(), h),
        ]))),
    ]), None);
    let (b1e, b1) = run_bl(&mut node, &cred, "1000000", mk_hist([50, 150, 100], "fa"));
    let (b2e, b2) = run_bl(&mut node, &cred, "1000000", mk_hist([0, 200, 100], "fb"));
    assert_eq!((b1e, b2e), (ExitCode::Ok, ExitCode::Ok));
    assert_ne!(b1.get("data").unwrap().get("baseline_bundle").unwrap().get("bundle_digest"), b2.get("data").unwrap().get("baseline_bundle").unwrap().get("bundle_digest"), "distinct baseline distributions must not collide");
    assert_eq!(run_bl(&mut node, &cred, &(u128::from(u64::MAX) + 1).to_string(), JsonValue::Array(vec![])).0, ExitCode::Usage);
    assert_eq!(run_bl(&mut node, &cred, &((i64::MAX as u64) + 1).to_string(), JsonValue::Array(vec![])).0, ExitCode::Ok);
    // Wave-14 W13-SV-10 & W13-SV-15 & W13-SV-13: business_calendar unknown key / wrong zone, is_ctrl prefixes + virtu exemption, endpoint normalization.
    let bad_cal_key = JsonValue::Object(BTreeMap::from([
        ("calendar_id".into(), JsonValue::string("CAL-W14")), ("jurisdiction".into(), JsonValue::string("US")),
        ("authority".into(), JsonValue::string("FERC")), ("rule".into(), JsonValue::string("r1")),
        ("effective_from".into(), JsonValue::string("2026-01-01")), ("effective_to".into(), JsonValue::string("2026-12-31")),
        ("weekend".into(), JsonValue::Array(vec![JsonValue::unsigned(6), JsonValue::unsigned(7)])),
        ("holiday".into(), JsonValue::Array(vec![])),
        ("sources".into(), JsonValue::Array(vec![JsonValue::Object(BTreeMap::from([("reference".into(), JsonValue::string("s")), ("digest".into(), JsonValue::string(dig(b"cal")))]))])),
    ]));
    assert_eq!(call(&mut node, &cred, "time.gasday.show", BTreeMap::from([("date".into(), JsonValue::string("2026-01-15")), ("business_calendar".into(), bad_cal_key)]), None).0, ExitCode::Usage);
    let wz_cal = JsonValue::Object(BTreeMap::from([
        ("calendar_id".into(), JsonValue::string("CAL-W14")), ("jurisdiction".into(), JsonValue::string("US")),
        ("authority".into(), JsonValue::string("FERC")), ("rule".into(), JsonValue::string("r1")),
        ("zone".into(), JsonValue::string("Europe/London")),
        ("effective_from".into(), JsonValue::string("2026-01-01")), ("effective_to".into(), JsonValue::string("2026-12-31")),
        ("weekend".into(), JsonValue::Array(vec![JsonValue::unsigned(6), JsonValue::unsigned(7)])),
        ("sources".into(), JsonValue::Array(vec![JsonValue::Object(BTreeMap::from([("reference".into(), JsonValue::string("s")), ("digest".into(), JsonValue::string(dig(b"cal")))]))])),
    ]));
    let (wze, wz_env) = call(&mut node, &cred, "time.gasday.show", BTreeMap::from([("date".into(), JsonValue::string("2026-01-15")), ("business_calendar".into(), wz_cal)]), None);
    assert_eq!(wze, ExitCode::Ok, "{wz_env:?}");
    assert_ne!(wz_env.get("data").unwrap().get("nonotice_deadlines").unwrap().get("monthly_revision_reason"), Some(&JsonValue::string("resolved")), "wrong calendar zone must not resolve");
    for ctrl_id in ["restricted:controlsroom", "restricted:plcpanel", "restricted:rtugateway", "restricted:dcsnode"] {
        assert_eq!(call(&mut node, &cred, "lane.show", BTreeMap::from([("id".into(), JsonValue::string(ctrl_id))]), None).0, ExitCode::Authorization, "{ctrl_id} must refuse 408");
    }
    assert_eq!(call(&mut node, &cred, "lane.show", BTreeMap::from([("id".into(), JsonValue::string("restricted:virtu"))]), None).0, ExitCode::Ok, "benign virtu must not trigger 408");
    let review = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs() as i64;
    loopback_policy::install(&dir, review, &[("ferc.test", "public.feed", "http://127.0.0.1:18083/a/z")]);
    let (live_e, _) = call(&mut node, &cred, "survey.source.harvest", BTreeMap::from([
        ("stage_plan".into(), JsonValue::Bool(true)), ("terms_resolved".into(), JsonValue::Bool(true)),
        ("source_key".into(), JsonValue::string("ferc.test")), ("endpoint".into(), JsonValue::string("https://example.gov/a/%7a")),
    ]), None);
    assert_eq!(live_e, ExitCode::DomainLaw);
    let (sh_e, sh_env) = call(&mut node, &cred, "survey.source.harvest", BTreeMap::from([
        ("stage_plan".into(), JsonValue::Bool(true)),
        ("terms_resolved".into(), JsonValue::Bool(true)),
        ("source_key".into(), JsonValue::string("ferc.test")), ("endpoint".into(), JsonValue::string("http://127.0.0.1:18083/a/%7a")),
    ]), None);
    assert_eq!(sh_e, ExitCode::Ok, "{sh_env:?}");
    let staged_plan = sh_env.get("data").unwrap().get("plan_file").unwrap().as_str().unwrap();
    assert!(std::fs::read_to_string(staged_plan).unwrap().contains("http://127.0.0.1:18083/a/z"), "staged harvest endpoint must normalize %7a -> z");
    // Corrupt vault resolution_digest to stale pre-correction digest before drop -> restart MUST recover cor2_dig from CELL-FCST (W13-SV-7)!
    drop(node);
    let vp = dir.join("ops").join("forecast_vault.json");
    let vtxt = std::fs::read_to_string(&vp).unwrap().replace(&cor2_dig, &res_dig);
    std::fs::write(&vp, vtxt).unwrap();
    // Reopen with DIFFERENT session_secret — ops/lane_secret.key keeps blinded rlq_ card_id stable!
    let mut node2 = ServiceNode::open(ProcessRole::Daemon, &dir, test_world(), [0x99u8; 32], None).unwrap();
    let cred2 = node2.sessions_mut().issue("op-w13", roles, CallerSurface::InteractiveHuman, "fplined", 1000);
    let (_, ex_env) = call(&mut node2, &cred2, "explain.id", BTreeMap::from([("id".into(), JsonValue::string(&reg_id))]), None);
    assert!(format!("{ex_env:?}").contains(&cor2_dig), "reload_forecast_vault must recover latest forecast.correction digest from CELL-FCST: {ex_env:?}");
    let (_, rl2) = call(&mut node2, &cred2, "forecast.real_lane.evaluate", BTreeMap::from([("cards".into(), JsonValue::Array(vec![mk_card()]))]), None);
    let JsonValue::Array(ps2) = rl2.get("data").unwrap().get("public_summaries").unwrap() else { panic!() };
    assert_eq!(ps2[0].get("card_id").and_then(JsonValue::as_str), Some(cid1.as_str()), "blinded card_id must stay stable across daemon restarts");
    let lk_path = dir.join("ops").join("lane_secret.key");
    let lk_meta = std::fs::symlink_metadata(&lk_path).unwrap();
    assert_eq!(lk_meta.len(), 32);
    drop(node2);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(lk_meta.permissions().mode() & 0o777, 0o600);
        // W13-SV-6: loose permissions (0644) and constant-byte lane_secret.key must fail open closed!
        std::fs::set_permissions(&lk_path, std::fs::Permissions::from_mode(0o644)).unwrap();
        assert!(ServiceNode::open(ProcessRole::Daemon, &dir, test_world(), [0x99u8; 32], None).is_err());
        std::fs::set_permissions(&lk_path, std::fs::Permissions::from_mode(0o600)).unwrap();
    }
    std::fs::write(&lk_path, [0u8; 32]).unwrap();
    assert!(ServiceNode::open(ProcessRole::Daemon, &dir, test_world(), [0x99u8; 32], None).is_err());
}

#[cfg(feature = "m0")]
#[test]
fn wave15_audit_fixes_gate_prereqs_harvester_and_etariff() {
    let dir = temp_dir("w15-audit");
    let mut node = ServiceNode::open(ProcessRole::Daemon, &dir, test_world(), [0x55u8; 32], None).unwrap();
    let roles = std::collections::BTreeSet::from([
        ServiceRoleCap::Owner, ServiceRoleCap::OperatorRead, ServiceRoleCap::PublicRead,
        ServiceRoleCap::FilingWrite, ServiceRoleCap::Harvester, ServiceRoleCap::RepairAdmin,
        ServiceRoleCap::LeadDecision,
    ]);
    let cred = node.sessions_mut().issue("op-w15", roles.clone(), CallerSurface::InteractiveHuman, "fplined", 1000);
    let ci = node.sessions_mut().issue(
        "ci-w15",
        std::collections::BTreeSet::from([ServiceRoleCap::CiGateRunner, ServiceRoleCap::PublicRead, ServiceRoleCap::OperatorRead]),
        CallerSurface::InteractiveHuman,
        "fplined",
        1000,
    );
    let dig = |s: &[u8]| fpline_core::hash::hash(s).to_hex();

    // W14-SV-1: gate.check must reject PASS citing an adverse cross-stage prerequisite (FAIL).
    let (_, gf_env) = call(&mut node, &ci, "gate.register", BTreeMap::from([
        ("gate_id".into(), JsonValue::string("GATE-CORE-02")), ("stage".into(), JsonValue::string("M0")),
        ("outcome".into(), JsonValue::string("FAIL")), ("claim_kind".into(), JsonValue::string("K")),
        ("reason".into(), JsonValue::string("failed")),
        ("commit".into(), JsonValue::string("w15c1")), ("profile".into(), JsonValue::string("m0")),
        ("log_digest".into(), JsonValue::string(dig(b"w15l1"))), ("trace_digest".into(), JsonValue::string(dig(b"w15t1"))),
    ]), Some("fpline1:sho.deplocal.1:gate:GATE-CORE-02:M0:W15F1:g0"));
    let gf_id = gf_env.get("data").unwrap().get("record_id").unwrap().as_str().unwrap().to_owned();
    assert_eq!(call(&mut node, &ci, "gate.register", BTreeMap::from([
        ("gate_id".into(), JsonValue::string("GATE-CORE-01")), ("stage".into(), JsonValue::string("M0")),
        ("outcome".into(), JsonValue::string("PASS")), ("claim_kind".into(), JsonValue::string("K")),
        ("commit".into(), JsonValue::string("w15c1")), ("profile".into(), JsonValue::string("m0")),
        ("log_digest".into(), JsonValue::string(dig(b"w15l2"))), ("trace_digest".into(), JsonValue::string(dig(b"w15t2"))),
        ("cited_prerequisites".into(), JsonValue::Array(vec![JsonValue::string(&gf_id)])),
    ]), Some("fpline1:sho.deplocal.1:gate:GATE-CORE-01:M0:W15P1:g0")).0, ExitCode::Ok);
    let (_, gc1) = call(&mut node, &cred, "gate.check", BTreeMap::from([
        ("gate_id".into(), JsonValue::string("GATE-CORE-01")), ("commit".into(), JsonValue::string("w15c1")),
    ]), None);
    assert_eq!(gc1.get("data").and_then(|d| d.get("overall_pass")), Some(&JsonValue::Bool(false)), "W14-SV-1: PASS citing FAIL prereq must not satisfy gate.check: {gc1:?}");

    // W14-SV-3: superseded cross-stage PASS prerequisite must NOT lift KA-RB-01 hard stop.
    let (_, kf_env) = call(&mut node, &ci, "gate.register", BTreeMap::from([
        ("gate_id".into(), JsonValue::string("KA-RB-01")), ("stage".into(), JsonValue::string("M0")),
        ("outcome".into(), JsonValue::string("FAIL")), ("claim_kind".into(), JsonValue::string("K")),
        ("reason".into(), JsonValue::string("stop")),
        ("commit".into(), JsonValue::string("w15c2")), ("profile".into(), JsonValue::string("m0")),
        ("log_digest".into(), JsonValue::string(dig(b"w15kf"))), ("trace_digest".into(), JsonValue::string(dig(b"w15kft"))),
    ]), Some("fpline1:sho.deplocal.1:gate:KA-RB-01:M0:W15KF:g0"));
    let kf_id = kf_env.get("data").unwrap().get("record_id").unwrap().as_str().unwrap().to_owned();
    let (_, gp_env) = call(&mut node, &ci, "gate.register", BTreeMap::from([
        ("gate_id".into(), JsonValue::string("GATE-CORE-03")), ("stage".into(), JsonValue::string("M0")),
        ("outcome".into(), JsonValue::string("PASS")), ("claim_kind".into(), JsonValue::string("K")),
        ("commit".into(), JsonValue::string("w15c2")), ("profile".into(), JsonValue::string("m0")),
        ("log_digest".into(), JsonValue::string(dig(b"w15gp"))), ("trace_digest".into(), JsonValue::string(dig(b"w15gpt"))),
    ]), Some("fpline1:sho.deplocal.1:gate:GATE-CORE-03:M0:W15GP:g0"));
    let gp_id = gp_env.get("data").unwrap().get("record_id").unwrap().as_str().unwrap().to_owned();
    assert_eq!(call(&mut node, &ci, "gate.register", BTreeMap::from([
        ("gate_id".into(), JsonValue::string("GATE-CORE-03")), ("stage".into(), JsonValue::string("M0")),
        ("outcome".into(), JsonValue::string("FAIL")), ("claim_kind".into(), JsonValue::string("K")),
        ("reason".into(), JsonValue::string("later fail")),
        ("commit".into(), JsonValue::string("w15c2")), ("profile".into(), JsonValue::string("m0")),
        ("log_digest".into(), JsonValue::string(dig(b"w15gf3"))), ("trace_digest".into(), JsonValue::string(dig(b"w15gf3t"))),
    ]), Some("fpline1:sho.deplocal.1:gate:GATE-CORE-03:M0:W15GF3:g0")).0, ExitCode::Ok);
    let reviews = register_reviews(&mut node, &ci, "w15c2");
    assert_eq!(call(&mut node, &ci, "gate.register", BTreeMap::from([
        ("gate_id".into(), JsonValue::string("KA-RB-01")), ("stage".into(), JsonValue::string("M0")),
        ("outcome".into(), JsonValue::string("PASS")), ("claim_kind".into(), JsonValue::string("K")),
        ("commit".into(), JsonValue::string("w15c2")), ("profile".into(), JsonValue::string("m0")),
        ("anchor".into(), reviews.0), ("testlog".into(), reviews.1),
        ("cited_prerequisites".into(), JsonValue::Array(vec![JsonValue::string(&gp_id)])),
    ]), Some("fpline1:sho.deplocal.1:gate:KA-RB-01:M0:W15KP:g0")).0, ExitCode::Ok);
    let (cont_e, cont_env) = call(&mut node, &cred, "gate.decision.register", BTreeMap::from([
        ("decision".into(), JsonValue::string("continue")), ("cite".into(), JsonValue::string(&kf_id)),
        ("reason".into(), JsonValue::string("stale prereq")),
    ]), Some("fpline1:sho.deplocal.1:dec:w15:cont:1:g0"));
    assert_eq!(cont_e, ExitCode::DomainLaw, "W14-SV-3: superseded prereq must refuse 206: {cont_env:?}");
    assert_eq!(cont_env.get("refusal").and_then(|r| r.get("code")), Some(&JsonValue::string("FPLINE-REF-206")));

    // W14-SV-2: Record-stage FAIL with measured_denominators=0 citing earlier PASS must NOT be dropped as SelfWitness!
    let (_, rp_env) = call(&mut node, &ci, "gate.register", BTreeMap::from([
        ("gate_id".into(), JsonValue::string("KA-RB-02")), ("stage".into(), JsonValue::string("M0/ceiling-nowcast")),
        ("outcome".into(), JsonValue::string("PASS")), ("claim_kind".into(), JsonValue::string("K")),
        ("commit".into(), JsonValue::string("w15c3")), ("profile".into(), JsonValue::string("m0")),
        ("log_digest".into(), JsonValue::string(dig(b"w15rp"))), ("trace_digest".into(), JsonValue::string(dig(b"w15rpt"))),
    ]), Some("fpline1:sho.deplocal.1:gate:KA-RB-02:M0cn:W15RP:g0"));
    let rp_id = rp_env.get("data").unwrap().get("record_id").unwrap().as_str().unwrap().to_owned();
    assert_eq!(call(&mut node, &ci, "gate.register", BTreeMap::from([
        ("gate_id".into(), JsonValue::string("KA-RB-02")), ("stage".into(), JsonValue::string("M0/ceiling-nowcast")),
        ("outcome".into(), JsonValue::string("FAIL")), ("claim_kind".into(), JsonValue::string("K")),
        ("measured_denominators".into(), JsonValue::unsigned(0)),
        ("reason".into(), JsonValue::string("zero denom fail")),
        ("commit".into(), JsonValue::string("w15c3")), ("profile".into(), JsonValue::string("m0")),
        ("log_digest".into(), JsonValue::string(dig(b"w15rf"))), ("trace_digest".into(), JsonValue::string(dig(b"w15rft"))),
        ("cited_prerequisites".into(), JsonValue::Array(vec![JsonValue::string(&rp_id)])),
    ]), Some("fpline1:sho.deplocal.1:gate:KA-RB-02:M0cn:W15RF:g0")).0, ExitCode::Ok);
    let (_, gcr) = call(&mut node, &cred, "gate.check", BTreeMap::from([
        ("gate_id".into(), JsonValue::string("KA-RB-02")), ("commit".into(), JsonValue::string("w15c3")),
    ]), None);
    assert_eq!(gcr.get("data").and_then(|d| d.get("overall_pass")), Some(&JsonValue::Bool(false)), "W14-SV-2: Record-stage denom=0 FAIL citing PASS must break lineage: {gcr:?}");

    // W14-SV-4: Alias GATE-RB-KA canonicalizes to GATE-RB-01 in stop obligation.
    let (ka_e, ka_env) = call(&mut node, &ci, "gate.register", BTreeMap::from([
        ("gate_id".into(), JsonValue::string("GATE-RB-KA")), ("stage".into(), JsonValue::string("M0")),
        ("outcome".into(), JsonValue::string("FAIL")), ("claim_kind".into(), JsonValue::string("K")),
        ("reason".into(), JsonValue::string("alias stop")),
        ("commit".into(), JsonValue::string("w15c4")), ("profile".into(), JsonValue::string("m0")),
        ("log_digest".into(), JsonValue::string(dig(b"w15ka"))), ("trace_digest".into(), JsonValue::string(dig(b"w15kat"))),
    ]), Some("fpline1:sho.deplocal.1:gate:GATE-RB-KA:M0:W15KA:g0"));
    assert_eq!(ka_e, ExitCode::Ok, "{ka_env:?}");
    let fix_cycle = ka_env.get("data").and_then(|d| d.get("ka_rb_01_fix_cycle")).and_then(|v| match v {
        JsonValue::Number(n) => n.parse::<u64>().ok(),
        _ => None,
    }).unwrap_or(0);
    assert!(fix_cycle >= 2, "W14-SV-4: GATE-RB-KA alias must canonicalize and increment fix cycle (got {fix_cycle}, env={ka_env:?})");

    // W14-SV-7: load_plan_file normalizes %7a -> z to match staged harvest endpoints.
    let plan_p = dir.join("w15_plan.json");
    std::fs::write(&plan_p, r#"{"items":[{"request_id":"r-w15","source_key":"ferc.w15","endpoint":"https://example.gov/a/%7a"}]}"#).unwrap();
    let (_, items) = fpline_service::harvester::load_plan_file(&plan_p).unwrap();
    assert_eq!(items[0].endpoint, "https://example.gov/a/z");

    // W14-SV-9: etariff_xml checks expected_sha256 BEFORE XML parsing (returns SHA mismatch even on invalid XML).
    let (et_e, et_env) = call(&mut node, &cred, "filing.ingest", BTreeMap::from([
        ("record_kind".into(), JsonValue::string("etariff_xml")),
        ("raw_xml".into(), JsonValue::string("<<<not valid xml")),
        ("expected_sha256".into(), JsonValue::string("0".repeat(64))),
    ]), None);
    assert_eq!(et_e, ExitCode::Usage);
    assert!(format!("{et_env:?}").contains("SHA-256"), "W14-SV-9: SHA mismatch must report before XML parse: {et_env:?}");

    // W14-SV-10: tampered vault `resolved: true` without CELL-FCST resolution delta is ignored on reload.
    let now_s = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64;
    let target_start = now_s + 86_400;
    let rcpt_ts = now_s - 60;
    let disc_ts = target_start + 60;
    let (fr_e, fr_env) = call(&mut node, &cred, "forecast.register", BTreeMap::from([
        ("question_id".into(), JsonValue::string("Q-W15-VAULT")),
        ("respondent_id".into(), JsonValue::string("C000101")),
        ("target_start_unix_secs".into(), JsonValue::unsigned(target_start as u64)),
        ("law_kind".into(), JsonValue::string("bernoulli")),
        ("event".into(), JsonValue::string("filing_increase")),
        ("probability".into(), JsonValue::string("0.65")),
    ]), Some("fpline1:sho.deplocal.1:fcst:w15:reg:1:g0"));
    assert_eq!(fr_e, ExitCode::Ok, "{fr_env:?}");
    let reg_id = fr_env.get("data").unwrap().get("registration_id").unwrap().as_str().unwrap().to_owned();
    let commit_hex = fr_env.get("data").unwrap().get("commitment_digest").unwrap().as_str().unwrap().to_owned();
    let commit_dig = fpline_core::Digest::parse_hex(&commit_hex).unwrap();
    drop(node);
    let vp = dir.join("ops").join("forecast_vault.json");
    let vtxt = std::fs::read_to_string(&vp).unwrap().replace("\"resolved\":false", "\"resolved\":true");
    assert!(vtxt.contains("\"resolved\":true"), "vault tamper did not match");
    std::fs::write(&vp, vtxt).unwrap();
    let mut node2 = ServiceNode::open(ProcessRole::Daemon, &dir, test_world(), [0x55u8; 32], None).unwrap();
    let cred2 = node2.sessions_mut().issue("op-w15", roles, CallerSurface::InteractiveHuman, "fplined", 1000);
    let mut leaf = Vec::with_capacity(40);
    leaf.extend_from_slice(commit_dig.as_bytes());
    leaf.extend_from_slice(&rcpt_ts.to_le_bytes());
    let root = fpline_forecast::merkle_leaf_hash_blake3(&leaf);
    let frame = fpline_forecast::encode_merkle_proof_frame(&fpline_forecast::ParsedMerkleProof {
        leaf_index: 0,
        tree_size: 1,
        expected_root: root,
        audit_path: vec![],
        signature: vec![0xabu8; 32],
    });
    let frame_hex: String = frame.iter().map(|b| format!("{b:02x}")).collect();
    let (res_e, res_env) = call(&mut node2, &cred2, "forecast.resolve", BTreeMap::from([
        ("registration_id".into(), JsonValue::string(&reg_id)),
        ("receipt_kind".into(), JsonValue::string("transparency_log")),
        ("checkpoint_index".into(), JsonValue::unsigned(0)),
        ("receipt_unix_secs".into(), JsonValue::unsigned(rcpt_ts as u64)),
        ("disclosure_unix_secs".into(), JsonValue::unsigned(disc_ts as u64)),
        ("trust_anchor_digest".into(), JsonValue::string(dig(b"w15ta"))),
        ("proof_hex".into(), JsonValue::string(&frame_hex)),
        ("receipt_token_digest".into(), JsonValue::string(dig(&frame))),
        ("observation_source_digest".into(), JsonValue::string(dig(b"w15ev"))),
        ("outcome_occurred".into(), JsonValue::Bool(true)),
        ("strict_receipt".into(), JsonValue::Bool(true)),
    ]), Some("fpline1:sho.deplocal.1:fcst:w15:res:1:g0"));
    assert_eq!(res_e, ExitCode::Ok, "W14-SV-10: tampered vault resolved=true must not block initial forecast.resolve: {res_env:?}");
    drop(node2);
    // W14-SV-8: special mode bit (0o1600 sticky) rejected on lane_secret.key open fd.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let lk = dir.join("ops").join("lane_secret.key");
        if std::fs::set_permissions(&lk, std::fs::Permissions::from_mode(0o1600)).is_ok() {
            assert!(ServiceNode::open(ProcessRole::Daemon, &dir, test_world(), [0x55u8; 32], None).is_err());
        }
    }
}

#[test]
fn wave16_service_gate_commit_subject_and_outbox_endpoint_normalization() {
    let dir = temp_dir("w16_sv");
    let mut node = ServiceNode::open(ProcessRole::Daemon, &dir, test_world(), [0x61u8; 32], None).unwrap();
    let ci = node.sessions_mut().issue(
        "ci-w16",
        [ServiceRoleCap::CiGateRunner, ServiceRoleCap::PublicRead].into_iter().collect(),
        CallerSurface::InteractiveHuman,
        "fplined",
        1000,
    );
    let mut op_roles = all_roles();
    op_roles.insert(ServiceRoleCap::LeadDecision);
    let op = node.sessions_mut().issue(
        "op-w16",
        op_roles,
        CallerSurface::InteractiveHuman,
        "fplined",
        1000,
    );
    let dig = |s: &[u8]| fpline_core::hash::hash(s).to_hex();

    // W15-SV-1 & W15-SV-2: register a PASS on commit `c_old` and a decoy-subject PASS on `c_cur`,
    // then cite each as a downstream prerequisite on `c_cur` (`GATE-CORE-01` and `GATE-CORE-02`).
    let (e_old, env_old) = call(&mut node, &ci, "gate.register", BTreeMap::from([
        ("gate_id".into(), JsonValue::string("GATE-UNITS-01")), ("stage".into(), JsonValue::string("M0")),
        ("outcome".into(), JsonValue::string("PASS")), ("claim_kind".into(), JsonValue::string("K")),
        ("commit".into(), JsonValue::string("c_old")), ("profile".into(), JsonValue::string("m0")),
        ("log_digest".into(), JsonValue::string(dig(b"w16_old"))), ("trace_digest".into(), JsonValue::string(dig(b"w16_oldt"))),
    ]), Some("fpline1:sho.deplocal.1:gate:GATE-UNITS-01:M0:W16OLD:g0"));
    assert_eq!(e_old, ExitCode::Ok, "register c_old failed: {env_old:?}");
    let id_old = env_old.get("data").unwrap().get("record_id").unwrap().as_str().unwrap().to_owned();

    let (e_dec, env_dec) = call(&mut node, &ci, "gate.register", BTreeMap::from([
        ("gate_id".into(), JsonValue::string("GATE-UNITS-01")), ("stage".into(), JsonValue::string("M0")),
        ("outcome".into(), JsonValue::string("PASS")), ("claim_kind".into(), JsonValue::string("K")),
        ("subject".into(), JsonValue::string("decoy-wrong-subject")),
        ("commit".into(), JsonValue::string("c_cur")), ("profile".into(), JsonValue::string("m0")),
        ("log_digest".into(), JsonValue::string(dig(b"w16_decoy"))), ("trace_digest".into(), JsonValue::string(dig(b"w16_decoyt"))),
    ]), Some("fpline1:sho.deplocal.1:gate:GATE-UNITS-01:M0:W16DEC:g0"));
    assert_eq!(e_dec, ExitCode::Ok, "register decoy failed: {env_dec:?}");
    let id_dec = env_dec.get("data").unwrap().get("record_id").unwrap().as_str().unwrap().to_owned();

    let (e_ds1, env_ds1) = call(&mut node, &ci, "gate.register", BTreeMap::from([
        ("gate_id".into(), JsonValue::string("GATE-CORE-01")), ("stage".into(), JsonValue::string("M0")),
        ("outcome".into(), JsonValue::string("PASS")), ("claim_kind".into(), JsonValue::string("K")),
        ("commit".into(), JsonValue::string("c_cur")), ("profile".into(), JsonValue::string("m0")),
        ("log_digest".into(), JsonValue::string(dig(b"w16_ds1"))), ("trace_digest".into(), JsonValue::string(dig(b"w16_ds1t"))),
        ("cited_prerequisites".into(), JsonValue::Array(vec![JsonValue::string(&id_old)])),
    ]), Some("fpline1:sho.deplocal.1:gate:GATE-CORE-01:M0:W16DS1:g0"));
    assert_eq!(e_ds1, ExitCode::Ok, "{env_ds1:?}");
    let id_ds1 = env_ds1.get("data").unwrap().get("record_id").unwrap().as_str().unwrap().to_owned();

    let (e_ds2, env_ds2) = call(&mut node, &ci, "gate.register", BTreeMap::from([
        ("gate_id".into(), JsonValue::string("GATE-CORE-01")), ("stage".into(), JsonValue::string("M0")),
        ("outcome".into(), JsonValue::string("PASS")), ("claim_kind".into(), JsonValue::string("K")),
        ("commit".into(), JsonValue::string("c_cur")), ("profile".into(), JsonValue::string("m0")),
        ("log_digest".into(), JsonValue::string(dig(b"w16_ds2"))), ("trace_digest".into(), JsonValue::string(dig(b"w16_ds2t"))),
        ("cited_prerequisites".into(), JsonValue::Array(vec![JsonValue::string(&id_dec)])),
    ]), Some("fpline1:sho.deplocal.1:gate:GATE-CORE-01:M0:W16DS2:g0"));
    assert_eq!(e_ds2, ExitCode::Ok, "{env_ds2:?}");
    let id_ds2 = env_ds2.get("data").unwrap().get("record_id").unwrap().as_str().unwrap().to_owned();

    let (_, gc) = call(&mut node, &op, "gate.check", BTreeMap::from([
        ("gate_id".into(), JsonValue::string("GATE-CORE-01")),
        ("commit".into(), JsonValue::string("c_cur")),
    ]), None);
    assert_eq!(
        gc.get("data").and_then(|d| d.get("overall_pass")),
        Some(&JsonValue::Bool(false)),
        "W15-SV-1/2: downstream GATE-CORE-01 citing ineligible prereqs must not pass: {gc:?}"
    );
    let Some(JsonValue::Array(stages)) = gc.get("data").and_then(|d| d.get("stages")) else {
        panic!("missing stages array in {gc:?}");
    };
    let Some(JsonValue::Array(excls)) = stages[0].get("exclusions") else {
        panic!("missing exclusions array in {stages:?}");
    };
    for ds_id in [&id_ds1, &id_ds2] {
        assert!(
            excls.iter().any(|e| {
                e.get("record_id").and_then(JsonValue::as_str) == Some(ds_id.as_str())
                    && e.get("reason").and_then(JsonValue::as_str) == Some("upstream_excluded")
            }),
            "W15-SV-1/2: expected upstream_excluded for {ds_id} in {excls:?}"
        );
    }

    // Positive control: valid same-commit, canonical-subject prerequisite lets downstream pass.
    let (e_okp, env_okp) = call(&mut node, &ci, "gate.register", BTreeMap::from([
        ("gate_id".into(), JsonValue::string("GATE-UNITS-01")), ("stage".into(), JsonValue::string("M0")),
        ("outcome".into(), JsonValue::string("PASS")), ("claim_kind".into(), JsonValue::string("K")),
        ("commit".into(), JsonValue::string("c_cur")), ("profile".into(), JsonValue::string("m0")),
        ("log_digest".into(), JsonValue::string(dig(b"w16_okp"))), ("trace_digest".into(), JsonValue::string(dig(b"w16_okpt"))),
    ]), Some("fpline1:sho.deplocal.1:gate:GATE-UNITS-01:M0:W16OKP:g0"));
    assert_eq!(e_okp, ExitCode::Ok, "{env_okp:?}");
    let id_okp = env_okp.get("data").unwrap().get("record_id").unwrap().as_str().unwrap().to_owned();
    assert_eq!(call(&mut node, &ci, "gate.register", BTreeMap::from([
        ("gate_id".into(), JsonValue::string("GATE-CORE-01")), ("stage".into(), JsonValue::string("M0")),
        ("outcome".into(), JsonValue::string("PASS")), ("claim_kind".into(), JsonValue::string("K")),
        ("commit".into(), JsonValue::string("c_cur")), ("profile".into(), JsonValue::string("m0")),
        ("log_digest".into(), JsonValue::string(dig(b"w16_ds3"))), ("trace_digest".into(), JsonValue::string(dig(b"w16_ds3t"))),
        ("cited_prerequisites".into(), JsonValue::Array(vec![JsonValue::string(&id_okp)])),
    ]), Some("fpline1:sho.deplocal.1:gate:GATE-CORE-01:M0:W16DS3:g0")).0, ExitCode::Ok);
    let (_, gc_ok) = call(&mut node, &op, "gate.check", BTreeMap::from([
        ("gate_id".into(), JsonValue::string("GATE-CORE-01")),
        ("commit".into(), JsonValue::string("c_cur")),
    ]), None);
    assert_eq!(gc_ok.get("data").and_then(|d| d.get("overall_pass")), Some(&JsonValue::Bool(true)), "{gc_ok:?}");

    // W15-SV-4: outbox drain commits initial receipt (`z`), treats equivalent `%7a` duplicate as
    // idempotent (`receipt_count == 1`), and rejects a genuinely different endpoint with Conflict (560).
    let req_id = "hrq_w16_norm_001";
    let cas_hex = dig(b"w16-harvest-body");
    let sha_hex: String = fpline_core::hash::sha256_bytes(b"w16-harvest-body").iter().map(|b| format!("{b:02x}")).collect();
    let outbox = dir.join("harvester").join("outbox");
    std::fs::create_dir_all(&outbox).unwrap();
    let write_wrapped = |fname: &str, ep: &str| {
        let payload_obj = JsonValue::Object(BTreeMap::from([
            ("request_id".into(), JsonValue::string(req_id)),
            ("source_key".into(), JsonValue::string("ferc.w16")),
            ("endpoint".into(), JsonValue::string(ep)),
            ("http_status".into(), JsonValue::unsigned(200)),
            ("body_sha256".into(), JsonValue::string(&sha_hex)),
            ("cas_root".into(), JsonValue::string(&cas_hex)),
            ("byte_len".into(), JsonValue::unsigned(16)),
            ("fetched_unix_secs".into(), JsonValue::unsigned(1_796_731_200)),
        ]));
        let payload_str = String::from_utf8(json::encode(&payload_obj).unwrap()).unwrap();
        let wrapper = JsonValue::Object(BTreeMap::from([
            ("payload_json".into(), JsonValue::string(&payload_str)),
            ("payload_blake3".into(), JsonValue::string(fpline_core::hash::hash(payload_str.as_bytes()).to_hex())),
        ]));
        std::fs::write(outbox.join(fname), json::encode(&wrapper).unwrap()).unwrap();
    };
    write_wrapped("001_orig.json", "https://example.gov/path/z");
    let (dr1_e, dr1_env) = call(&mut node, &op, "survey.source.harvest", BTreeMap::new(), None);
    assert_eq!(dr1_e, ExitCode::Ok, "first outbox drain failed: {dr1_env:?}");
    assert_eq!(dr1_env.get("data").and_then(|d| d.get("receipt_count")), Some(&JsonValue::unsigned(1)));

    write_wrapped("002_legacy_pct7a.json", "https://example.gov/path/%7a");
    let (dr2_e, dr2_env) = call(&mut node, &op, "survey.source.harvest", BTreeMap::new(), None);
    assert_eq!(dr2_e, ExitCode::Ok, "W15-SV-4: equivalent %7a duplicate must be idempotent: {dr2_env:?}");
    assert_eq!(dr2_env.get("data").and_then(|d| d.get("receipt_count")), Some(&JsonValue::unsigned(1)));

    write_wrapped("003_conflict.json", "https://example.gov/path/other");
    let (dr3_e, dr3_env) = call(&mut node, &op, "survey.source.harvest", BTreeMap::new(), None);
    assert_eq!(dr3_e, ExitCode::Conflict, "W15-SV-4: mismatched endpoint must refuse 560 Conflict: {dr3_env:?}");

    // W16-SV-5: uppercase scheme/host and default :443 port normalize to canonical endpoint and dedup!
    write_wrapped("004_upper_443.json", "HTTPS://EXAMPLE.GOV:443/path/%7a");
    let _ = std::fs::rename(outbox.join("003_conflict.json"), dir.join("003_conflict.parked"));
    let (dr4_e, dr4_env) = call(&mut node, &op, "survey.source.harvest", BTreeMap::new(), None);
    assert_eq!(dr4_e, ExitCode::Ok, "W16-SV-5: HTTPS://EXAMPLE.GOV:443 must dedup against canonical https://example.gov: {dr4_env:?}");
    assert_eq!(dr4_env.get("data").and_then(|d| d.get("receipt_count")), Some(&JsonValue::unsigned(1)));

    // W16-SV-3: stop lift must NOT accept a newer PASS that cites a cross-commit prerequisite.
    let (e_old_fail, env_old_fail) = call(&mut node, &ci, "gate.register", BTreeMap::from([
        ("gate_id".into(), JsonValue::string("GATE-DET-01")), ("stage".into(), JsonValue::string("M0")),
        ("outcome".into(), JsonValue::string("FAIL")), ("claim_kind".into(), JsonValue::string("K")),
        ("commit".into(), JsonValue::string("c_stop_1")), ("profile".into(), JsonValue::string("m0")),
        ("reason".into(), JsonValue::string("seed stop")),
        ("log_digest".into(), JsonValue::string(dig(b"w17_sf"))), ("trace_digest".into(), JsonValue::string(dig(b"w17_sft"))),
    ]), Some("fpline1:sho.deplocal.1:gate:GATE-DET-01:M0:W17SF:g0"));
    assert_eq!(e_old_fail, ExitCode::Ok, "{env_old_fail:?}");
    let sf_id = env_old_fail.get("data").unwrap().get("record_id").unwrap().as_str().unwrap().to_owned();
    let (e_st, env_st) = call(&mut node, &op, "gate.decision.register", BTreeMap::from([
        ("decision".into(), JsonValue::string("stop")),
        ("cite".into(), JsonValue::string(&sf_id)),
        ("reason".into(), JsonValue::string("w17 cross-commit lift test")),
    ]), Some("fpline1:sho.deplocal.1:dec:m0:W17:open:g0"));
    assert_eq!(e_st, ExitCode::Ok, "{env_st:?}");
    // Newer PASS on commit `c_stop_2` citing prerequisite `id_okp` from commit `c_cur` (different commit!).
    let (e_bad_lift, _) = call(&mut node, &ci, "gate.register", BTreeMap::from([
        ("gate_id".into(), JsonValue::string("GATE-DET-01")), ("stage".into(), JsonValue::string("M0")),
        ("outcome".into(), JsonValue::string("PASS")), ("claim_kind".into(), JsonValue::string("K")),
        ("commit".into(), JsonValue::string("c_stop_2")), ("profile".into(), JsonValue::string("m0")),
        ("log_digest".into(), JsonValue::string(dig(b"w17_bl"))), ("trace_digest".into(), JsonValue::string(dig(b"w17_blt"))),
        ("cited_prerequisites".into(), JsonValue::Array(vec![JsonValue::string(&id_okp)])),
    ]), Some("fpline1:sho.deplocal.1:gate:GATE-DET-01:M0:W17BL:g0"));
    assert_eq!(e_bad_lift, ExitCode::Ok);
    let (lift_fail_e, lift_fail_env) = call(&mut node, &op, "gate.decision.register", BTreeMap::from([
        ("decision".into(), JsonValue::string("resume")),
        ("lift_stop".into(), JsonValue::Bool(true)),
        ("cite".into(), JsonValue::string(&sf_id)),
        ("reason".into(), JsonValue::string("attempt cross-commit prereq lift")),
    ]), Some("fpline1:sho.deplocal.1:dec:m0:W17:lift1:g0"));
    assert_eq!(lift_fail_e, ExitCode::DomainLaw, "W16-SV-3: resume/lift_stop must reject newer PASS citing cross-commit prereq: {lift_fail_env:?}");
    // Same-commit prerequisite + newer PASS lifts stop cleanly.
    let (_, env_sc_p) = call(&mut node, &ci, "gate.register", BTreeMap::from([
        ("gate_id".into(), JsonValue::string("GATE-UNITS-01")), ("stage".into(), JsonValue::string("M0")),
        ("outcome".into(), JsonValue::string("PASS")), ("claim_kind".into(), JsonValue::string("K")),
        ("commit".into(), JsonValue::string("c_stop_2")), ("profile".into(), JsonValue::string("m0")),
        ("log_digest".into(), JsonValue::string(dig(b"w17_scp"))), ("trace_digest".into(), JsonValue::string(dig(b"w17_scpt"))),
    ]), Some("fpline1:sho.deplocal.1:gate:GATE-UNITS-01:M0:W17SCP:g0"));
    let sc_p_id = env_sc_p.get("data").unwrap().get("record_id").unwrap().as_str().unwrap().to_owned();
    assert_eq!(call(&mut node, &ci, "gate.register", BTreeMap::from([
        ("gate_id".into(), JsonValue::string("GATE-DET-01")), ("stage".into(), JsonValue::string("M0")),
        ("outcome".into(), JsonValue::string("PASS")), ("claim_kind".into(), JsonValue::string("K")),
        ("commit".into(), JsonValue::string("c_stop_2")), ("profile".into(), JsonValue::string("m0")),
        ("log_digest".into(), JsonValue::string(dig(b"w17_gl"))), ("trace_digest".into(), JsonValue::string(dig(b"w17_glt"))),
        ("cited_prerequisites".into(), JsonValue::Array(vec![JsonValue::string(&sc_p_id)])),
    ]), Some("fpline1:sho.deplocal.1:gate:GATE-DET-01:M0:W17GL:g0")).0, ExitCode::Ok);
    let (lift_ok_e, lift_ok_env) = call(&mut node, &op, "gate.decision.register", BTreeMap::from([
        ("decision".into(), JsonValue::string("resume")),
        ("lift_stop".into(), JsonValue::Bool(true)),
        ("cite".into(), JsonValue::string(&sf_id)),
        ("reason".into(), JsonValue::string("same-commit prereq verified")),
    ]), Some("fpline1:sho.deplocal.1:dec:m0:W17:lift2:g0"));
    assert_eq!(lift_ok_e, ExitCode::Ok, "same-commit newer PASS should lift stop: {lift_ok_env:?}");

    // W16-SV-1: transitive Record supersession prunes mid AND leaf records!
    let gates = fpline_registry::canonical::CanonicalGates::embedded();
    let cat = gates.build_stage_catalogue(None).expect("build full stage catalogue");
    let (rg, rst, rsubj) = cat
        .list_stages(None)
        .into_iter()
        .find(|s| {
            matches!(s.acceptance, fpline_registry::gate_eval::AcceptanceClass::Record)
                && matches!(s.claim_kind, fpline_registry::gate_eval::ClaimKind::K)
                && s.permitted_outcomes.contains(&fpline_registry::gate_eval::OutcomeKind::Fail)
        })
        .map(|s| (s.gate_id.clone(), s.stage.clone(), s.required_subject.clone()))
        .expect("registry must contain at least one ClaimKind::K Record stage permitting Fail");
    let (e_p1_code, e_p1) = call(&mut node, &ci, "gate.register", BTreeMap::from([
        ("gate_id".into(), JsonValue::string(&rg)), ("stage".into(), JsonValue::string(&rst)),
        ("subject".into(), JsonValue::string(&rsubj)),
        ("outcome".into(), JsonValue::string("PASS")), ("claim_kind".into(), JsonValue::string("K")),
        ("commit".into(), JsonValue::string("c_trans")), ("profile".into(), JsonValue::string("m0")),
        ("log_digest".into(), JsonValue::string(dig(b"w17_tp1"))), ("trace_digest".into(), JsonValue::string(dig(b"w17_tp1t"))),
    ]), Some("fpline1:sho.deplocal.1:gate:m0:TRANS:P1:g0"));
    assert_eq!(e_p1_code, ExitCode::Ok, "{e_p1:?}");
    let p1_id = e_p1.get("data").unwrap().get("record_id").unwrap().as_str().unwrap().to_owned();
    let (e_mid_code, e_mid) = call(&mut node, &ci, "gate.register", BTreeMap::from([
        ("gate_id".into(), JsonValue::string("GATE-UNITS-01")), ("stage".into(), JsonValue::string("M0")),
        ("outcome".into(), JsonValue::string("PASS")), ("claim_kind".into(), JsonValue::string("K")),
        ("commit".into(), JsonValue::string("c_trans")), ("profile".into(), JsonValue::string("m0")),
        ("log_digest".into(), JsonValue::string(dig(b"w17_tmid"))), ("trace_digest".into(), JsonValue::string(dig(b"w17_tmidt"))),
        ("cited_prerequisites".into(), JsonValue::Array(vec![JsonValue::string(&p1_id)])),
    ]), Some("fpline1:sho.deplocal.1:gate:m0:TRANS:MID:g0"));
    assert_eq!(e_mid_code, ExitCode::Ok, "{e_mid:?}");
    let mid_id = e_mid.get("data").unwrap().get("record_id").unwrap().as_str().unwrap().to_owned();
    // Positive control BEFORE supersession: mid passes gate.check!
    let (_, gc_mid_ok) = call(&mut node, &op, "gate.check", BTreeMap::from([
        ("gate_id".into(), JsonValue::string("GATE-UNITS-01")),
        ("commit".into(), JsonValue::string("c_trans")),
    ]), None);
    assert_eq!(gc_mid_ok.get("data").and_then(|d| d.get("overall_pass")), Some(&JsonValue::Bool(true)), "mid must pass before P2 supersedes P1: {gc_mid_ok:?}");
    assert_eq!(gc_mid_ok.get("data").and_then(|d| d.get("satisfied_stages")), Some(&JsonValue::unsigned(1)), "mid must satisfy stage before P2 supersedes P1: {gc_mid_ok:?}");
    // Supersede p1 with a later permitted Record FAIL on the same Record gate!
    assert_eq!(call(&mut node, &ci, "gate.register", BTreeMap::from([
        ("gate_id".into(), JsonValue::string(&rg)), ("stage".into(), JsonValue::string(&rst)),
        ("subject".into(), JsonValue::string(&rsubj)),
        ("outcome".into(), JsonValue::string("FAIL")), ("claim_kind".into(), JsonValue::string("K")),
        ("reason".into(), JsonValue::string("record drift superseded")),
        ("commit".into(), JsonValue::string("c_trans")), ("profile".into(), JsonValue::string("m0")),
        ("log_digest".into(), JsonValue::string(dig(b"w17_tp2"))), ("trace_digest".into(), JsonValue::string(dig(b"w17_tp2t"))),
    ]), Some("fpline1:sho.deplocal.1:gate:m0:TRANS:P2:g0")).0, ExitCode::Ok);
    // Leaf cites mid (NOT p1 directly!). Fixpoint pruning must evict mid AND leaf!
    assert_eq!(call(&mut node, &ci, "gate.register", BTreeMap::from([
        ("gate_id".into(), JsonValue::string("GATE-CORE-01")), ("stage".into(), JsonValue::string("M0")),
        ("outcome".into(), JsonValue::string("PASS")), ("claim_kind".into(), JsonValue::string("K")),
        ("commit".into(), JsonValue::string("c_trans")), ("profile".into(), JsonValue::string("m0")),
        ("log_digest".into(), JsonValue::string(dig(b"w17_tleaf"))), ("trace_digest".into(), JsonValue::string(dig(b"w17_tleaft"))),
        ("cited_prerequisites".into(), JsonValue::Array(vec![JsonValue::string(&mid_id)])),
    ]), Some("fpline1:sho.deplocal.1:gate:m0:TRANS:LEAF:g0")).0, ExitCode::Ok);
    let (_, gc_tr) = call(&mut node, &op, "gate.check", BTreeMap::from([
        ("gate_id".into(), JsonValue::string("GATE-CORE-01")),
        ("commit".into(), JsonValue::string("c_trans")),
    ]), None);
    assert_eq!(
        gc_tr.get("data").and_then(|d| d.get("satisfied_stages")),
        Some(&JsonValue::unsigned(0)),
        "W16-SV-1: leaf citing mid citing superseded Record PASS must be excluded from satisfied_stages: {gc_tr:?}"
    );
    assert_eq!(
        gc_tr.get("data").and_then(|d| d.get("overall_pass")),
        Some(&JsonValue::Bool(false)),
        "W16-SV-1: leaf citing mid citing superseded Record PASS must be excluded: {gc_tr:?}"
    );
}

#[test]
fn wave18_gate_kleene_fixpoint_and_record_non_pass_prereq_rejection() {
    let dir = temp_dir("w18_gate_fixpoint");
    let mut node = ServiceNode::open(ProcessRole::Daemon, &dir, test_world(), [0x62u8; 32], None).unwrap();
    let ci = node.sessions_mut().issue(
        "ci-w18",
        [ServiceRoleCap::CiGateRunner, ServiceRoleCap::PublicRead].into_iter().collect(),
        CallerSurface::InteractiveHuman,
        "fplined",
        1000,
    );
    let mut op_roles = all_roles();
    op_roles.insert(ServiceRoleCap::LeadDecision);
    let op = node.sessions_mut().issue("op-w18", op_roles, CallerSurface::InteractiveHuman, "fplined", 1000);
    let dig = |s: &[u8]| fpline_core::hash::hash(s).to_hex();
    let gates = fpline_registry::canonical::CanonicalGates::embedded();
    let cat = gates.build_stage_catalogue(None).expect("full stage catalogue");
    let rec_stages: Vec<(String, String, String)> = cat
        .list_stages(None)
        .into_iter()
        .filter(|s| {
            matches!(s.acceptance, fpline_registry::gate_eval::AcceptanceClass::Record)
                && matches!(s.claim_kind, fpline_registry::gate_eval::ClaimKind::K)
                && s.permitted_outcomes.contains(&fpline_registry::gate_eval::OutcomeKind::Fail)
        })
        .map(|s| (s.gate_id.clone(), s.stage.clone(), s.required_subject.clone()))
        .collect();
    assert!(rec_stages.len() >= 2, "need >= 2 ClaimKind::K Record stages permitting Fail, got {}", rec_stages.len());
    let (qg, qst, qsubj) = &rec_stages[0];
    let (pg, pst, psubj) = rec_stages.iter().find(|(g, st, _)| g != qg || st != qst).expect("distinct second Record stage");
    let reg = |node: &mut ServiceNode, gid: &str, st: &str, subj: Option<&str>, out: &str, cm: &str, prereqs: &[&str], tag: &str| -> String {
        let mut a = BTreeMap::from([
            ("gate_id".into(), JsonValue::string(gid)), ("stage".into(), JsonValue::string(st)),
            ("outcome".into(), JsonValue::string(out)), ("claim_kind".into(), JsonValue::string("K")),
            ("commit".into(), JsonValue::string(cm)), ("profile".into(), JsonValue::string("m0")),
            ("log_digest".into(), JsonValue::string(dig(format!("{tag}_l").as_bytes()))),
            ("trace_digest".into(), JsonValue::string(dig(format!("{tag}_t").as_bytes()))),
        ]);
        if let Some(s) = subj { a.insert("subject".into(), JsonValue::string(s)); }
        if out != "PASS" { a.insert("reason".into(), JsonValue::string(format!("reason-{tag}"))); }
        if !prereqs.is_empty() {
            a.insert("cited_prerequisites".into(), JsonValue::Array(prereqs.iter().map(|p| JsonValue::string(*p)).collect()));
        }
        let (ec, env) = call(node, &ci, "gate.register", a, Some(&format!("fpline1:sho.deplocal.1:gate:m0:W18:{tag}:g0")));
        assert_eq!(ec, ExitCode::Ok, "gate.register {tag} failed: {env:?}");
        env.get("data").unwrap().get("record_id").unwrap().as_str().unwrap().to_owned()
    };

    // W17-H1: permitted Record FAIL must NOT serve as an eligible prerequisite for resume/lift_stop (require_kind_k = true).
    let sf = reg(&mut node, "GATE-DET-01", "M0", None, "FAIL", "c_h1", &[], "H1SF");
    let (es, env_s) = call(&mut node, &op, "gate.decision.register", BTreeMap::from([
        ("decision".into(), JsonValue::string("stop")),
        ("cite".into(), JsonValue::string(&sf)),
        ("reason".into(), JsonValue::string("discharge stop before lift test")),
    ]), Some("fpline1:sho.deplocal.1:dec:m0:W18:H1STOP:g0"));
    assert_eq!(es, ExitCode::Ok, "{env_s:?}");
    let r_rec_fail = reg(&mut node, qg, qst, Some(qsubj), "FAIL", "c_h1_lift", &[], "H1RF");
    let _bad_pass = reg(&mut node, "GATE-DET-01", "M0", None, "PASS", "c_h1_lift", &[&r_rec_fail], "H1BP");
    let (el, env_l) = call(&mut node, &op, "gate.decision.register", BTreeMap::from([
        ("decision".into(), JsonValue::string("resume")),
        ("lift_stop".into(), JsonValue::Bool(true)),
        ("cite".into(), JsonValue::string(&sf)),
        ("reason".into(), JsonValue::string("attempt lift citing Record FAIL")),
    ]), Some("fpline1:sho.deplocal.1:dec:m0:W18:H1LIFT:g0"));
    assert_eq!(el, ExitCode::DomainLaw, "W17-H1: Record FAIL must not qualify as prerequisite to lift stop: {env_l:?}");
    assert_eq!(env_l.get("refusal").and_then(|r| r.get("code")), Some(&JsonValue::string("FPLINE-REF-206")));

    // W17-H2: Q1(1 PASS), P1(2 PASS), P2(3 rec-FAIL cites Q1), Q2(4 rec-FAIL), Leaf(5 PASS cites P1).
    // Q2 supersedes Q1, invalidating P2, so P1 stays unsuperseded and Leaf remains satisfied under Kleene fixpoint.
    let q1 = reg(&mut node, qg, qst, Some(qsubj), "PASS", "c_h2", &[], "H2Q1");
    let p1 = reg(&mut node, pg, pst, Some(psubj), "PASS", "c_h2", &[], "H2P1");
    let _p2 = reg(&mut node, pg, pst, Some(psubj), "FAIL", "c_h2", &[&q1], "H2P2");
    let _q2 = reg(&mut node, qg, qst, Some(qsubj), "FAIL", "c_h2", &[], "H2Q2");
    let _leaf = reg(&mut node, "GATE-CORE-01", "M0", None, "PASS", "c_h2", &[&p1], "H2LEAF");
    let (_, gc_h2) = call(&mut node, &op, "gate.check", BTreeMap::from([
        ("gate_id".into(), JsonValue::string("GATE-CORE-01")),
        ("commit".into(), JsonValue::string("c_h2")),
    ]), None);
    assert_eq!(
        gc_h2.get("data").and_then(|d| d.get("satisfied_stages")),
        Some(&JsonValue::unsigned(1)),
        "W17-H2: invalidated P2 must not permanently evict Leaf under well-founded fixpoint: {gc_h2:?}"
    );
}

#[test]
fn wave18_wired_principal_show() {
    let dir = temp_dir("w18_principal_show");
    let mut node = ServiceNode::open(ProcessRole::Daemon, &dir, test_world(), [0x63u8; 32], None).unwrap();
    let cred = node.sessions_mut().issue(
        "analyst-w18",
        [ServiceRoleCap::OperatorRead, ServiceRoleCap::PublicRead].into_iter().collect(),
        CallerSurface::Agent,
        "fplined",
        1042,
    );
    let (exit, env) = call_as(&mut node, &cred, 1042, "principal.show", BTreeMap::new(), None);
    assert_eq!(exit, ExitCode::Ok, "principal.show failed: {env:?}");
    let data = env.get("data").and_then(|v| match v { JsonValue::Object(m) => Some(m), _ => None }).unwrap();
    assert_eq!(data.get("principal_id"), Some(&JsonValue::string("analyst-w18")));
    assert_eq!(data.get("world"), Some(&JsonValue::string(test_world().to_string())));
    assert_eq!(data.get("surface"), Some(&JsonValue::string("agent")));
    assert_eq!(data.get("bound_uid"), Some(&JsonValue::unsigned(1042)));
    assert!(!data.contains_key("token"), "principal.show must never leak credential token");
    let expected_engine = if cfg!(feature = "m0") { "session-authority+fpline-authz" } else { "session-authority" };
    assert_eq!(data.get("authz_engine"), Some(&JsonValue::string(expected_engine)));
}

#[cfg(feature = "m0")]
#[test]
fn wave18_wired_alignment_xwalk_and_tariff_index_period() {
    let dir = temp_dir("w18_xwalk_tariff");
    let mut node = ServiceNode::open(ProcessRole::Daemon, &dir, test_world(), [0x64u8; 32], None).unwrap();
    let op = node.sessions_mut().issue("op-xw18", all_roles(), CallerSurface::InteractiveHuman, "fplined", 1000);

    // 1. alignment.xwalk.get before ingest -> 0 admitted facts; --require-admitted refuses 201.
    let (e0, env0) = call(&mut node, &op, "alignment.xwalk.get", BTreeMap::from([
        ("scheme".into(), JsonValue::string("ferc_cid")),
        ("identifier".into(), JsonValue::string("C000118")),
        ("name".into(), JsonValue::string("Alliance Pipeline L.P.")),
    ]), None);
    assert_eq!(e0, ExitCode::Ok, "xwalk get failed: {env0:?}");
    let d0 = env0.get("data").unwrap();
    assert_eq!(d0.get("admitted_fact_count"), Some(&JsonValue::unsigned(0)));
    assert_eq!(d0.get("disposition"), Some(&JsonValue::string("unmatched_in_projection")));
    assert_eq!(d0.get("normalized_name"), Some(&JsonValue::string("alliance pipeline")));
    let (er, envr) = call(&mut node, &op, "alignment.xwalk.get", BTreeMap::from([
        ("scheme".into(), JsonValue::string("ferc_cid")),
        ("identifier".into(), JsonValue::string("C000118")),
        ("require_admitted".into(), JsonValue::Bool(true)),
    ]), None);
    assert_eq!(er, ExitCode::DomainLaw, "require_admitted must refuse 201: {envr:?}");

    // 2. Ingest one admitted filing fact for C000118 -> alignment.xwalk.get reports admitted_fact_count = 1.
    let (ei, envi) = call(&mut node, &op, "filing.ingest", BTreeMap::from([
        ("fact_id".into(), JsonValue::string("ff_xw_001")),
        ("company_id".into(), JsonValue::string("C000118")),
        ("form_kind".into(), JsonValue::string("form6")),
        ("report_year".into(), JsonValue::unsigned(2025)),
        ("schedule".into(), JsonValue::string("page700")),
        ("line_code".into(), JsonValue::string("line9")),
        ("account".into(), JsonValue::string("400")),
        ("amount_mantissa".into(), JsonValue::string("100000")),
        ("amount_scale".into(), JsonValue::unsigned(2)),
        ("amount_unit".into(), JsonValue::string("USD")),
    ]), Some(&format!("fpline1:{}:ingest:C000118:ff_xw_001:FY2025:g0", test_world())));
    assert_eq!(ei, ExitCode::Ok, "filing.ingest failed: {envi:?}");
    let (e1, env1) = call(&mut node, &op, "alignment.xwalk.get", BTreeMap::from([
        ("scheme".into(), JsonValue::string("ferc_cid")),
        ("identifier".into(), JsonValue::string("C000118")),
        ("require_admitted".into(), JsonValue::Bool(true)),
    ]), None);
    assert_eq!(e1, ExitCode::Ok, "xwalk get after ingest failed: {env1:?}");
    assert_eq!(env1.get("data").and_then(|d| d.get("admitted_fact_count")), Some(&JsonValue::unsigned(1)));

    // 3. alignment.xwalk.explain computes exact rational Jaccard similarity and compares canonical IDs.
    let (ex, envx) = call(&mut node, &op, "alignment.xwalk.explain", BTreeMap::from([
        ("left_name".into(), JsonValue::string("Alliance Pipeline L.P.")),
        ("right_name".into(), JsonValue::string("Alliance Energy LLC")),
        ("left_scheme".into(), JsonValue::string("ferc_cid")),
        ("left_id".into(), JsonValue::string("C000118")),
        ("right_scheme".into(), JsonValue::string("ferc_cid")),
        ("right_id".into(), JsonValue::string("C000118")),
    ]), None);
    assert_eq!(ex, ExitCode::Ok, "xwalk explain failed: {envx:?}");
    let dx = envx.get("data").unwrap();
    assert_eq!(dx.get("token_jaccard"), Some(&JsonValue::string("1/3")));
    assert_eq!(dx.get("exact_normalized_match"), Some(&JsonValue::Bool(false)));
    assert_eq!(dx.get("identifier_match"), Some(&JsonValue::Bool(true)));
    let (ex_bad, _) = call(&mut node, &op, "alignment.xwalk.explain", BTreeMap::from([
        ("left_name".into(), JsonValue::string("A")),
        ("right_name".into(), JsonValue::string("B")),
        ("left_scheme".into(), JsonValue::string("ferc_cid")),
    ]), None);
    assert_eq!(ex_bad, ExitCode::Usage);

    // 4. tariff.ceiling rejects raw inline scalar operand injection (`201 Usage`), while
    //    `fpline_tariff::movement::index_period` enforces exact July-to-June index boundaries and minute offsets.
    let (et_raw, envt_raw) = call(&mut node, &op, "tariff.ceiling", BTreeMap::from([
        ("prior_units".into(), JsonValue::string("13906")),
        ("multiplier_millionths".into(), JsonValue::string("1019976")),
        ("index_year".into(), JsonValue::unsigned(2026)),
        ("utc_offset_seconds".into(), JsonValue::Number("0".into())),
    ]), None);
    assert_eq!(et_raw, ExitCode::Usage, "raw scalar tariff.ceiling must refuse 201: {envt_raw:?}");
    assert_eq!(envt_raw.get("refusal").and_then(|r| r.get("code")), Some(&JsonValue::string("FPLINE-REF-201")));
    let period = fpline_tariff::movement::index_period(2026, 0).expect("valid index_period(2026, 0)");
    assert_eq!(period.start().unix_seconds(), 1_782_864_000);
    assert_eq!(period.end().unix_seconds(), 1_814_400_000);
    assert!(fpline_tariff::movement::index_period(2026, 30).is_err(), "non-minute UTC offset must be refused");
}
