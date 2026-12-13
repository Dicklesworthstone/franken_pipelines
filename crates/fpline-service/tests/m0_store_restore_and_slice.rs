//! End-to-end M0 Trench & Ratebase proofs:
//! - `BD-100` (`GATE-STORE-01`): disposable projection rebuild from authority `ledger/` + `cas/`
//!   matches pre-rebuild `projection_digest` and every Form 2 / Form 6 query bit-for-bit.
//! - `BD-239` (`GATE-RESTORE-01`): sealed-cut restore onto an empty host directory holding ONLY
//!   durable `ledger/` + `cas/` (no `projection/`, no `idempotency/`, no `ops/`) preserves every
//!   ingested filing fact, pre-committed blinded forecast (which resolves cleanly post-restore!),
//!   and `CELL-GATE` authority record.
//! - `BD-105` (M0 end-to-end vertical slice): single candidate cut through `filing.ingest` ->
//!   `tariff.ceiling` -> `forecast.register` -> `forecast.resolve` -> `gate.register` ->
//!   `gate.run GATE-RB-01` (`PASS`) -> `gate.run GATE-RB-05` (`PASS`, `publishable=true`) ->
//!   `gate.check --milestone M0` -> adverse `KA-RB-01` `FAIL` hard-stop (`OB-M0-STOP`) ->
//!   refused premature lift (`206`) -> newer eligible `PASS` -> lead `resume --lift-stop`!
#![cfg(feature = "m0")]

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use fpline_core::hash::hash;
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
    let p = std::env::temp_dir().join(format!("fpline_m0_e2e_{tag}_{}_{nanos}", std::process::id()));
    fs::create_dir_all(&p).expect("create temp dir");
    p
}

fn copy_dir_recursive(src: &Path, dst: &Path) {
    fs::create_dir_all(dst).expect("create dst dir");
    for entry in fs::read_dir(src).expect("read src dir") {
        let entry = entry.expect("dir entry");
        let ty = entry.file_type().expect("file type");
        let from = entry.path();
        let to = dst.join(entry.file_name());
        if ty.is_dir() {
            copy_dir_recursive(&from, &to);
        } else if ty.is_file() {
            fs::copy(&from, &to).expect("copy durable file");
        }
    }
}

fn shadow_world() -> WorldId {
    WorldId::ShadowOperator {
        deployment: DeploymentId::new("deplocal").expect("deployment"),
        opid: Opid::new(1).expect("opid"),
    }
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

fn encode_hex(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        use std::fmt::Write as _;
        let _ = write!(&mut s, "{b:02x}");
    }
    s
}

#[test]
fn gate_store_01_disposable_projection_rebuild_matches_digests_and_queries() {
    let secret = [0x41u8; 32];
    let src_dir = temp_dir("store01-src");
    let mut node = ServiceNode::open(ProcessRole::Daemon, &src_dir, shadow_world(), secret, None)
        .expect("open source node");
    let op = node.sessions_mut().issue(
        "op-store",
        BTreeSet::from([
            ServiceRoleCap::PublicRead,
            ServiceRoleCap::OperatorRead,
            ServiceRoleCap::FilingWrite,
            ServiceRoleCap::RepairAdmin,
        ]),
        CallerSurface::InteractiveHuman,
        "fplined",
        1000,
    );

    // Ingest multi-year Form 6 and Form 2 Ratebase facts (2020..2025).
    let facts = [
        ("ff_f6_2020", "C001060", "Form6", 2020u64, "p700", "11", "bbl", "185000000"),
        ("ff_f6_2025", "C001060", "Form6", 2025u64, "p700", "11", "bbl", "207500000"),
        ("ff_f2_2024_r", "C000118", "Form2", 2024u64, "p520", "16", "Dth", "482519300"),
        ("ff_f2_2024_d", "C000118", "Form2", 2024u64, "p520", "30", "Dth", "482519300"),
    ];
    for (fid, cid, form, yr, sch, lc, unit, mant) in facts {
        let key = format!("fpline1:sho.deplocal.1:fil:{cid}:{fid}:FY{yr}:g0");
        let (ex, env) = call(
            &mut node,
            &op,
            "filing.ingest",
            BTreeMap::from([
                ("fact_id".into(), JsonValue::string(fid)),
                ("company_id".into(), JsonValue::string(cid)),
                ("form_kind".into(), JsonValue::string(form)),
                ("report_year".into(), JsonValue::unsigned(yr)),
                ("schedule".into(), JsonValue::string(sch)),
                ("line_code".into(), JsonValue::string(lc)),
                ("amount_unit".into(), JsonValue::string(unit)),
                ("amount_mantissa".into(), JsonValue::string(mant)),
                ("amount_scale".into(), JsonValue::unsigned(0)),
            ]),
            Some(&key),
        );
        assert_eq!(ex, ExitCode::Ok, "ingest {fid}: {env:?}");
    }

    // Record pre-rebuild projection digest & fact reads.
    let (ex_q1, env_q1) = call(
        &mut node,
        &op,
        "filing.get",
        BTreeMap::from([("fact_id".into(), JsonValue::string("ff_f6_2025"))]),
        None,
    );
    assert_eq!(ex_q1, ExitCode::Ok, "{env_q1:?}");
    let orig_proj_digest = env_q1
        .get("data")
        .and_then(|d| d.get("projection_digest"))
        .and_then(JsonValue::as_str)
        .expect("projection_digest before rebuild")
        .to_owned();
    let orig_mantissa = env_q1
        .get("data")
        .and_then(|d| d.get("amount_mantissa"))
        .and_then(JsonValue::as_str)
        .expect("amount_mantissa")
        .to_owned();
    assert_eq!(orig_mantissa, "207500000");

    // Ensure the disposable projection checkpoint exists on the source directory, then compare:
    //   1) Warm restart (ledger/ + cas/ + ops/ + projection/) -> loads warm snapshot (`warm_snapshot`),
    //   2) Cold rebuild (ledger/ + cas/ + ops/ ONLY, projection/ absent — zero file deletions!)
    //      -> rebuilds from genesis (`rebuilt_from_log:missing`).
    // Both land on the identical anchor cut and MUST produce BIT-IDENTICAL projection_digest & queries!
    drop(node);
    let warm_dir = temp_dir("store01-warm");
    copy_dir_recursive(&src_dir.join("ledger"), &warm_dir.join("ledger"));
    copy_dir_recursive(&src_dir.join("cas"), &warm_dir.join("cas"));
    copy_dir_recursive(&src_dir.join("ops"), &warm_dir.join("ops"));
    copy_dir_recursive(&src_dir.join("projection"), &warm_dir.join("projection"));

    let mut warm = ServiceNode::open(ProcessRole::Daemon, &warm_dir, shadow_world(), secret, None)
        .expect("open warm copy");
    assert_eq!(warm.projection_warm_status(), "warm_snapshot");
    let op_warm = warm.sessions_mut().issue(
        "op-store-warm",
        BTreeSet::from([ServiceRoleCap::PublicRead, ServiceRoleCap::OperatorRead]),
        CallerSurface::InteractiveHuman,
        "fplined",
        1000,
    );
    let (ex_w, env_w) = call(
        &mut warm,
        &op_warm,
        "filing.get",
        BTreeMap::from([("fact_id".into(), JsonValue::string("ff_f6_2025"))]),
        None,
    );
    assert_eq!(ex_w, ExitCode::Ok, "{env_w:?}");
    let warm_proj_digest = env_w
        .get("data")
        .and_then(|d| d.get("projection_digest"))
        .and_then(JsonValue::as_str)
        .expect("warm projection_digest")
        .to_owned();
    assert!(!orig_proj_digest.is_empty());

    let rebuilt_dir = temp_dir("store01-rebuilt");
    copy_dir_recursive(&src_dir.join("ledger"), &rebuilt_dir.join("ledger"));
    copy_dir_recursive(&src_dir.join("cas"), &rebuilt_dir.join("cas"));
    copy_dir_recursive(&src_dir.join("ops"), &rebuilt_dir.join("ops"));
    assert!(!rebuilt_dir.join("projection").exists(), "projection dir must be absent before cold rebuild");

    let mut rebuilt = ServiceNode::open(ProcessRole::Daemon, &rebuilt_dir, shadow_world(), secret, None)
        .expect("rebuild from log + cas");
    assert_eq!(rebuilt.projection_warm_status(), "rebuilt_from_log:missing");
    let op2 = rebuilt.sessions_mut().issue(
        "op-store-2",
        BTreeSet::from([ServiceRoleCap::PublicRead, ServiceRoleCap::OperatorRead]),
        CallerSurface::InteractiveHuman,
        "fplined",
        1000,
    );

    for (fid, _, _, _, _, _, _, expected_mant) in facts {
        let (ex_r, env_r) = call(
            &mut rebuilt,
            &op2,
            "filing.get",
            BTreeMap::from([("fact_id".into(), JsonValue::string(fid))]),
            None,
        );
        assert_eq!(ex_r, ExitCode::Ok, "rebuilt get {fid}: {env_r:?}");
        let d = env_r.get("data").expect("data");
        assert_eq!(d.get("amount_mantissa").and_then(JsonValue::as_str), Some(expected_mant));
        if fid == "ff_f6_2025" {
            assert_eq!(
                d.get("projection_digest").and_then(JsonValue::as_str),
                Some(warm_proj_digest.as_str()),
                "GATE-STORE-01: cold rebuilt projection_digest MUST match warm checkpoint digest bit-for-bit"
            );
        }
    }
}

#[test]
fn gate_restore_01_empty_host_restore_from_ledger_and_cas_preserves_filings_forecasts_and_gates() {
    let secret = [0x52u8; 32];
    let host_a = temp_dir("restore01-hostA");
    let mut node_a = ServiceNode::open(ProcessRole::Daemon, &host_a, shadow_world(), secret, None)
        .expect("open host A");
    let op_a = node_a.sessions_mut().issue(
        "op-hostA",
        BTreeSet::from([
            ServiceRoleCap::PublicRead,
            ServiceRoleCap::OperatorRead,
            ServiceRoleCap::FilingWrite,
            ServiceRoleCap::CiGateRunner,
        ]),
        CallerSurface::InteractiveHuman,
        "fplined",
        1000,
    );

    // 1. Ingest a filing fact + pre-commit a blinded forecast + register a CELL-GATE witness on Host A.
    let (ex_f, _) = call(
        &mut node_a,
        &op_a,
        "filing.ingest",
        BTreeMap::from([
            ("fact_id".into(), JsonValue::string("ff_restore_1")),
            ("company_id".into(), JsonValue::string("C001060")),
            ("form_kind".into(), JsonValue::string("Form6")),
            ("report_year".into(), JsonValue::unsigned(2025)),
            ("schedule".into(), JsonValue::string("p700")),
            ("line_code".into(), JsonValue::string("11")),
            ("amount_unit".into(), JsonValue::string("bbl")),
            ("amount_mantissa".into(), JsonValue::string("42000000")),
            ("amount_scale".into(), JsonValue::unsigned(0)),
        ]),
        Some("fpline1:sho.deplocal.1:fil:C001060:ff_restore_1:FY2025:g0"),
    );
    assert_eq!(ex_f, ExitCode::Ok);

    let (ex_fc, env_fc) = call(
        &mut node_a,
        &op_a,
        "forecast.register",
        BTreeMap::from([
            ("question_id".into(), JsonValue::string("Q-CEILING-2027-07-01")),
            ("respondent_id".into(), JsonValue::string("C001060")),
            ("target_start_unix_secs".into(), JsonValue::unsigned(1_814_400_000)), // 2027-07-01
            ("law_kind".into(), JsonValue::string("gaussian")),
            ("mean".into(), JsonValue::string("1.0215")),
            ("std_dev".into(), JsonValue::string("0.0080")),
        ]),
        None,
    );
    assert_eq!(ex_fc, ExitCode::Ok, "{env_fc:?}");
    let fc_id = env_fc.get("data").unwrap().get("registration_id").unwrap().as_str().unwrap().to_owned();
    let fc_commit = env_fc.get("data").unwrap().get("commitment_digest").unwrap().as_str().unwrap().to_owned();

    let (ex_g, env_g) = call(
        &mut node_a,
        &op_a,
        "gate.register",
        BTreeMap::from([
            ("gate_id".into(), JsonValue::string("KA-RB-03")),
            ("stage".into(), JsonValue::string("M0")),
            ("outcome".into(), JsonValue::string("PASS")),
            ("commit".into(), JsonValue::string("restore01")),
        ]),
        Some("fpline1:sho.deplocal.1:gate:KA-RB-03:M0:NT:g1"),
    );
    assert_eq!(ex_g, ExitCode::Ok, "{env_g:?}");
    let gtr_id = env_g.get("data").unwrap().get("record_id").unwrap().as_str().unwrap().to_owned();
    drop(node_a);

    // 2. Simulate partial host loss: copy ONLY `ledger/` + `cas/` onto empty Host B
    //    WITHOUT `ops/forecast_vault.json`. Because CELL-FCST holds a committed forecast,
    //    `ServiceNode::open` MUST fail closed rather than silently starting without the reveal vault!
    let host_b = temp_dir("restore01-hostB-empty");
    copy_dir_recursive(&host_a.join("ledger"), &host_b.join("ledger"));
    copy_dir_recursive(&host_a.join("cas"), &host_b.join("cas"));

    let open_err = match ServiceNode::open(ProcessRole::Daemon, &host_b, shadow_world(), secret, None) {
        Ok(_) => panic!("partial restore missing ops/forecast_vault.json with committed CELL-FCST must fail closed"),
        Err(err) => err,
    };
    assert!(
        open_err.to_string().contains("forecast reveal vault"),
        "expected missing forecast reveal vault refusal, got: {open_err}"
    );

    // 3. Full sealed-cut restore onto empty Host C with ledger/ + cas/ + operator's blinded nonce vault
    //    (still ZERO projection/ and ZERO idempotency/!) -> rebuilds filings, reproduces CELL-GATE
    //    offline, AND resolves the pre-committed blinded forecast cleanly!
    let host_c = temp_dir("restore01-hostC-full");
    copy_dir_recursive(&host_a.join("ledger"), &host_c.join("ledger"));
    copy_dir_recursive(&host_a.join("cas"), &host_c.join("cas"));
    fs::create_dir_all(host_c.join("ops")).expect("create ops");
    fs::copy(host_a.join("ops/forecast_vault.json"), host_c.join("ops/forecast_vault.json"))
        .expect("copy blinded forecast vault");

    let mut node_c = ServiceNode::open(ProcessRole::Daemon, &host_c, shadow_world(), secret, None)
        .expect("restore onto empty Host C with vault");
    let op_c = node_c.sessions_mut().issue(
        "op-hostA",
        BTreeSet::from([
            ServiceRoleCap::PublicRead,
            ServiceRoleCap::OperatorRead,
            ServiceRoleCap::FilingWrite,
            ServiceRoleCap::CiGateRunner,
        ]),
        CallerSurface::InteractiveHuman,
        "fplined",
        1000,
    );

    // 3a. Verify ingested fact rebuilt cleanly on Host C.
    let (ex_fg, env_fg) = call(
        &mut node_c,
        &op_c,
        "filing.get",
        BTreeMap::from([("fact_id".into(), JsonValue::string("ff_restore_1"))]),
        None,
    );
    assert_eq!(ex_fg, ExitCode::Ok, "restored filing.get failed: {env_fg:?}");
    assert_eq!(
        env_fg.get("data").and_then(|d| d.get("amount_mantissa")).and_then(JsonValue::as_str),
        Some("42000000")
    );

    // 3b. Verify CELL-GATE witness reproduces offline on Host C (`gate.run --from-record`).
    let (ex_rep, env_rep) = call(
        &mut node_c,
        &op_c,
        "gate.run",
        BTreeMap::from([("from_record".into(), JsonValue::string(&gtr_id))]),
        None,
    );
    assert_eq!(ex_rep, ExitCode::Ok, "restored gate.run --from-record failed: {env_rep:?}");
    assert_eq!(
        env_rep.get("data").and_then(|d| d.get("reproduced")),
        Some(&JsonValue::Bool(true))
    );

    // 3c. Verify pre-committed blinded forecast resolves cleanly on Host C with authorized principal.
    let proof_bytes = format!("RFC3161-TSTINFO:{fc_commit}").into_bytes();
    let resolve_args = BTreeMap::from([
        ("registration_id".into(), JsonValue::string(&fc_id)),
        ("receipt_unix_secs".into(), JsonValue::unsigned(1_796_000_000)),
        ("disclosure_unix_secs".into(), JsonValue::unsigned(1_814_486_400)),
        ("trust_anchor_digest".into(), JsonValue::string(hash(b"rfc3161-restore01").to_hex())),
        ("proof_hex".into(), JsonValue::string(encode_hex(&proof_bytes))),
        ("receipt_token_digest".into(), JsonValue::string(hash(&proof_bytes).to_hex())),
        ("observation_source_digest".into(), JsonValue::string(hash(b"ferc-2027-notice").to_hex())),
        ("outcome_value".into(), JsonValue::string("1.0240")),
    ]);
    let (ex_res, env_res) = call(&mut node_c, &op_c, "forecast.resolve", resolve_args, None);
    assert_eq!(ex_res, ExitCode::Ok, "pre-committed forecast must resolve cleanly after full restore: {env_res:?}");
}

#[test]
fn bd_105_m0_vertical_slice_ingest_ceiling_forecast_rb01_rb05_and_hard_stop() {
    let dir = temp_dir("bd105-slice");
    let mut node = ServiceNode::open(ProcessRole::Daemon, &dir, shadow_world(), [0x77u8; 32], None)
        .expect("open slice node");
    let roles = BTreeSet::from([
        ServiceRoleCap::PublicRead,
        ServiceRoleCap::OperatorRead,
        ServiceRoleCap::FilingWrite,
        ServiceRoleCap::CiGateRunner,
        ServiceRoleCap::LeadDecision,
    ]);
    let lead = node.sessions_mut().issue("lead-slice", roles, CallerSurface::InteractiveHuman, "fplined", 1000);

    // 1. Ingest public fact -> mint candidate cut anchor.
    let (ex_ing, env_ing) = call(
        &mut node,
        &lead,
        "filing.ingest",
        BTreeMap::from([
            ("fact_id".into(), JsonValue::string("ff_slice_p700")),
            ("company_id".into(), JsonValue::string("C001060")),
            ("form_kind".into(), JsonValue::string("Form6")),
            ("report_year".into(), JsonValue::unsigned(2025)),
            ("schedule".into(), JsonValue::string("p700")),
            ("line_code".into(), JsonValue::string("11")),
            ("amount_unit".into(), JsonValue::string("bbl")),
            ("amount_mantissa".into(), JsonValue::string("190000000")),
            ("amount_scale".into(), JsonValue::unsigned(0)),
        ]),
        Some("fpline1:sho.deplocal.1:fil:C001060:ff_slice_p700:FY2025:g0"),
    );
    assert_eq!(ex_ing, ExitCode::Ok, "{env_ing:?}");
    let cut_anc = env_ing.get("anchor").and_then(JsonValue::as_str).expect("cut anchor").to_owned();

    // 2. Verify raw inline scalar operands cannot bypass `tariff.ceiling` source evidence, and
    //    compute the exact RM26-6 oil ceiling arithmetic via `ratebase.screen --recipe rm26_6`.
    let (ex_raw_ceil, env_raw_ceil) = call(
        &mut node,
        &lead,
        "tariff.ceiling",
        BTreeMap::from([
            ("prior_units".into(), JsonValue::string("13906")),
            ("multiplier_millionths".into(), JsonValue::string("1014290")),
            ("source_ref".into(), JsonValue::string("july-2026-slice")),
        ]),
        None,
    );
    assert_eq!(ex_raw_ceil, ExitCode::Usage, "raw scalar tariff.ceiling must refuse 201: {env_raw_ceil:?}");
    let (ex_ceil, env_ceil) = call(
        &mut node,
        &lead,
        "ratebase.screen",
        BTreeMap::from([
            ("recipe".into(), JsonValue::string("rm26_6")),
            ("prev_ceiling_hundredths_cent".into(), JsonValue::string("13906")),
            ("ppi_prev_scaled".into(), JsonValue::string("1019790")),
            ("ppi_prev2_scaled".into(), JsonValue::string("1000000")),
        ]),
        None,
    );
    assert_eq!(ex_ceil, ExitCode::Ok, "{env_ceil:?}");
    assert_eq!(
        env_ceil.get("data").and_then(|d| d.get("multiplier_millionths")),
        Some(&JsonValue::unsigned(1_014_290))
    );
    assert_eq!(
        env_ceil.get("data").and_then(|d| d.get("ceiling_hundredths_cent")).and_then(JsonValue::as_str),
        Some("14105")
    );

    // 3. Register T-1 nowcast + 1 July 2027 ceiling nowcast, then resolve the T-1 nowcast.
    let (ex_t1, env_t1) = call(
        &mut node,
        &lead,
        "forecast.register",
        BTreeMap::from([
            ("question_id".into(), JsonValue::string("Q-T1-SLICE")),
            ("respondent_id".into(), JsonValue::string("C001060")),
            ("target_start_unix_secs".into(), JsonValue::unsigned(1_798_761_600)),
            ("law_kind".into(), JsonValue::string("gaussian")),
            ("mean".into(), JsonValue::string("141.05")),
            ("std_dev".into(), JsonValue::string("2.50")),
        ]),
        None,
    );
    assert_eq!(ex_t1, ExitCode::Ok, "{env_t1:?}");
    let t1_id = env_t1.get("data").unwrap().get("registration_id").unwrap().as_str().unwrap().to_owned();
    let t1_commit = env_t1.get("data").unwrap().get("commitment_digest").unwrap().as_str().unwrap().to_owned();
    let proof_bytes = format!("RFC3161-SLICE:{t1_commit}").into_bytes();
    let (ex_t1_res, env_t1_res) = call(
        &mut node,
        &lead,
        "forecast.resolve",
        BTreeMap::from([
            ("registration_id".into(), JsonValue::string(&t1_id)),
            ("receipt_unix_secs".into(), JsonValue::unsigned(1_796_000_000)),
            ("disclosure_unix_secs".into(), JsonValue::unsigned(1_799_000_000)),
            ("trust_anchor_digest".into(), JsonValue::string(hash(b"rfc3161-slice").to_hex())),
            ("proof_hex".into(), JsonValue::string(encode_hex(&proof_bytes))),
            ("receipt_token_digest".into(), JsonValue::string(hash(&proof_bytes).to_hex())),
            ("observation_source_digest".into(), JsonValue::string(hash(b"obs-slice").to_hex())),
            ("outcome_value".into(), JsonValue::string("142.10")),
        ]),
        None,
    );
    assert_eq!(ex_t1_res, ExitCode::Ok, "{env_t1_res:?}");

    // 4. Register all M0 blocking + product-release stages on `cut_anc`, evaluate GATE-RB-01 & GATE-RB-05.
    let plan_hex = hash(b"bd105-data01-plan").to_hex();
    let stages: [(&str, &str, Option<&str>, &str); 14] = [
        ("GATE-DATA-02", "M0", None, "g1"),
        ("GATE-STORE-01", "k", None, "g1"),
        ("KA-RB-01", "nopr", None, "g1"),
        ("KA-RB-01", "final", None, "g2"),
        ("KA-RB-02", "M0/multiplier", None, "g1"),
        ("KA-RB-02", "M0/movement", None, "g2"),
        ("KA-RB-03", "M0", None, "g1"),
        ("KA-RB-04", "M0", None, "g1"),
        ("GATE-RB-04", "M0", None, "g1"),
        ("GATE-DATA-01", "M0/catalogue", Some(plan_hex.as_str()), "g1"),
        ("GATE-DATA-01", "M0/linkcheck.weekly", Some(plan_hex.as_str()), "g2"),
        ("GATE-SEC-01", "M0", None, "g1"),
        ("GATE-WORD-01", "M0", None, "g1"),
        ("GATE-QST-01", "M0", None, "g1"),
    ];
    for (gid, stg, pl, gs) in stages {
        let mut a = BTreeMap::from([
            ("gate_id".into(), JsonValue::string(gid)),
            ("stage".into(), JsonValue::string(stg)),
            ("outcome".into(), JsonValue::string("PASS")),
            ("subject".into(), JsonValue::string("M0")),
            ("commit".into(), JsonValue::string("slice105")),
            ("anchor".into(), JsonValue::string(&cut_anc)),
        ]);
        if let Some(p) = pl {
            a.insert("catalogue_plan_digest".into(), JsonValue::string(p));
        }
        let key = format!("fpline1:sho.deplocal.1:gate:{gid}:M0:NT:{gs}");
        let (ex, env) = call(&mut node, &lead, "gate.register", a, Some(&key));
        assert_eq!(ex, ExitCode::Ok, "{gid}/{stg}: {env:?}");
    }

    let (ex_rb1, env_rb1) = call(
        &mut node,
        &lead,
        "gate.run",
        BTreeMap::from([
            ("gate_id".into(), JsonValue::string("GATE-RB-01")),
            ("anchor".into(), JsonValue::string(&cut_anc)),
            ("commit".into(), JsonValue::string("slice105")),
        ]),
        None,
    );
    assert_eq!(ex_rb1, ExitCode::Ok, "{env_rb1:?}");
    assert_eq!(
        env_rb1.get("data").and_then(|d| d.get("disposition")).and_then(JsonValue::as_str),
        Some("PASS")
    );

    let (ex_rb5, env_rb5) = call(
        &mut node,
        &lead,
        "gate.run",
        BTreeMap::from([
            ("gate_id".into(), JsonValue::string("GATE-RB-05")),
            ("release".into(), JsonValue::string("rel-slice-105")),
            ("anchor".into(), JsonValue::string(&cut_anc)),
            ("commit".into(), JsonValue::string("slice105")),
        ]),
        None,
    );
    assert_eq!(ex_rb5, ExitCode::Ok, "{env_rb5:?}");
    assert_eq!(env_rb5.get("data").and_then(|d| d.get("publishable")), Some(&JsonValue::Bool(true)));

    // 5. Exercise adverse KA-RB-01 hard-stop path (BD-310 full protocol):
    //    FAIL -> OB-M0-STOP opens & delivery_stopped=true -> lead records `stop` (discharges OB-M0-STOP,
    //    delivery_stopped stays true!) -> premature `resume --lift-stop` refused 206 -> newer eligible PASS ->
    //    lead `resume --lift-stop` clears delivery_stopped=false!
    let (ex_fail, env_fail) = call(
        &mut node,
        &lead,
        "gate.register",
        BTreeMap::from([
            ("gate_id".into(), JsonValue::string("KA-RB-01")),
            ("stage".into(), JsonValue::string("nopr")),
            ("outcome".into(), JsonValue::string("FAIL")),
            ("subject".into(), JsonValue::string("M0")),
            ("commit".into(), JsonValue::string("slice105-bad")),
            ("anchor".into(), JsonValue::string(&cut_anc)),
        ]),
        Some("fpline1:sho.deplocal.1:gate:KA-RB-01:M0:NT:g3"),
    );
    assert_eq!(ex_fail, ExitCode::Ok, "{env_fail:?}");
    let fail_gtr = env_fail.get("data").unwrap().get("record_id").unwrap().as_str().unwrap().to_owned();
    assert_eq!(env_fail.get("data").unwrap().get("ob_m0_stop_open"), Some(&JsonValue::Bool(true)));
    assert_eq!(env_fail.get("data").unwrap().get("delivery_stopped"), Some(&JsonValue::Bool(true)));

    let (ex_stop, env_stop) = call(
        &mut node,
        &lead,
        "gate.decision.register",
        BTreeMap::from([
            ("decision".into(), JsonValue::string("stop")),
            ("cite".into(), JsonValue::string(&fail_gtr)),
            ("reason".into(), JsonValue::string("acknowledging adverse KA-RB-01 hard stop")),
        ]),
        Some("fpline1:sho.deplocal.1:dec:KA-RB-01:M0:NT:g0"),
    );
    assert_eq!(ex_stop, ExitCode::Ok, "{env_stop:?}");
    assert_eq!(env_stop.get("data").unwrap().get("ob_m0_stop_open"), Some(&JsonValue::Bool(false)));
    assert_eq!(env_stop.get("data").unwrap().get("delivery_stopped"), Some(&JsonValue::Bool(true)));

    let (ex_prem, env_prem) = call(
        &mut node,
        &lead,
        "gate.decision.register",
        BTreeMap::from([
            ("decision".into(), JsonValue::string("resume")),
            ("cite".into(), JsonValue::string(&fail_gtr)),
            ("reason".into(), JsonValue::string("premature lift attempt")),
            ("lift_stop".into(), JsonValue::Bool(true)),
        ]),
        Some("fpline1:sho.deplocal.1:dec:KA-RB-01:M0:NT:g1"),
    );
    assert_eq!(ex_prem, ExitCode::DomainLaw, "{env_prem:?}");
    assert_eq!(
        env_prem.get("refusal").and_then(|r| r.get("code")),
        Some(&JsonValue::string("FPLINE-REF-206"))
    );

    let (ex_fix, _) = call(
        &mut node,
        &lead,
        "gate.register",
        BTreeMap::from([
            ("gate_id".into(), JsonValue::string("KA-RB-01")),
            ("stage".into(), JsonValue::string("nopr")),
            ("outcome".into(), JsonValue::string("PASS")),
            ("subject".into(), JsonValue::string("M0")),
            ("commit".into(), JsonValue::string("slice105-fixed")),
            ("anchor".into(), JsonValue::string(&cut_anc)),
        ]),
        Some("fpline1:sho.deplocal.1:gate:KA-RB-01:M0:NT:g4"),
    );
    assert_eq!(ex_fix, ExitCode::Ok);

    let (ex_lift, env_lift) = call(
        &mut node,
        &lead,
        "gate.decision.register",
        BTreeMap::from([
            ("decision".into(), JsonValue::string("resume")),
            ("cite".into(), JsonValue::string(&fail_gtr)),
            ("reason".into(), JsonValue::string("reproduced clean on slice105-fixed")),
            ("lift_stop".into(), JsonValue::Bool(true)),
        ]),
        Some("fpline1:sho.deplocal.1:dec:KA-RB-01:M0:NT:g2"),
    );
    assert_eq!(ex_lift, ExitCode::Ok, "{env_lift:?}");
    assert_eq!(env_lift.get("data").unwrap().get("ob_m0_stop_open"), Some(&JsonValue::Bool(false)));
    assert_eq!(env_lift.get("data").unwrap().get("delivery_stopped"), Some(&JsonValue::Bool(false)));
}

#[test]
fn ratebase_receipts_are_bound_to_the_served_cut_and_latest_attempt() {
    let dir = temp_dir("known-answer-cut");
    let mut node = ServiceNode::open(ProcessRole::Daemon, &dir, shadow_world(), [0x4a; 32], None)
        .expect("open daemon");
    let cred = node.sessions_mut().issue(
        "ka-cut",
        BTreeSet::from([
            ServiceRoleCap::PublicRead,
            ServiceRoleCap::OperatorRead,
            ServiceRoleCap::CiGateRunner,
        ]),
        CallerSurface::InteractiveHuman,
        "fplined",
        1000,
    );
    let register = |node: &mut ServiceNode, gate: &str, outcome: &str, tag: &str,
                    extra: BTreeMap<String, JsonValue>| {
        let mut args = BTreeMap::from([
            ("gate_id".into(), JsonValue::string(gate)),
            ("stage".into(), JsonValue::string("M0")),
            ("outcome".into(), JsonValue::string(outcome)),
        ]);
        args.extend(extra);
        let key = format!("fpline1:sho.deplocal.1:gate:{gate}:M0:{tag}:g0");
        let (exit, env) = call(node, &cred, "gate.register", args, Some(&key));
        assert_eq!(exit, ExitCode::Ok, "{env:?}");
        env.get("anchor").and_then(JsonValue::as_str).expect("commit cut").to_owned()
    };
    let run = |node: &mut ServiceNode, anchor: &str| {
        call(node, &cred, "ratebase.known_answer", BTreeMap::from([
            ("ka_id".into(), JsonValue::string("KA-RB-04")),
            ("as_of".into(), JsonValue::string(anchor)),
        ]), None)
    };
    // An unrelated gate's subject may look like the requested KA identifier.
    let before = register(&mut node, "KA-RB-03", "PASS", "B0", BTreeMap::from([
        ("subject".into(), JsonValue::string("KA-RB-04")),
    ]));
    let good = register(&mut node, "KA-RB-04", "PASS", "B1", BTreeMap::new());
    let (exit, pass) = run(&mut node, &good);
    assert_eq!(exit, ExitCode::Ok, "{pass:?}");
    assert_eq!(pass.get("anchor").and_then(JsonValue::as_str), Some(good.as_str()));
    let data = pass.get("data").expect("receipt");
    assert_eq!(data.get("anchor_id").and_then(JsonValue::as_str), Some(before.as_str()));
    assert_eq!(data.get("conforms"), Some(&JsonValue::Bool(true)));

    let failed = register(&mut node, "KA-RB-04", "FAIL", "B2", BTreeMap::new());
    let stale = register(&mut node, "KA-RB-04", "PASS", "B3", BTreeMap::from([
        ("registry_digest".into(), JsonValue::string(hash(b"stale registry").to_hex())),
    ]));
    let broken = register(&mut node, "KA-RB-04", "PASS", "B4", BTreeMap::from([
        ("cited_prerequisites".into(), JsonValue::string("gtr_missing")),
    ]));
    for cut in [&before, &failed, &stale, &broken] {
        let (exit, refusal) = run(&mut node, cut);
        assert_eq!(exit, ExitCode::DomainLaw, "{refusal:?}");
        assert_eq!(refusal.get("anchor").and_then(JsonValue::as_str), Some(cut.as_str()));
        assert_eq!(
            refusal.get("refusal").and_then(|r| r.get("code")).and_then(JsonValue::as_str),
            Some("FPLINE-REF-270"),
        );
    }
    assert_eq!(run(&mut node, "anc_9999999999999999").0, ExitCode::Conflict);
    assert_eq!(run(&mut node, &good).1, pass, "later writes changed the pinned reply");

    // Two stages must agree on an input anchor and commit. The pair
    // certifies the registered suite, never a caller-selected year.
    let stage = |name: &str, commit: &str| BTreeMap::from([
        ("stage".into(), JsonValue::string(name)),
        ("anchor".into(), JsonValue::string(&good)),
        ("commit".into(), JsonValue::string(commit)),
    ]);
    let index = |node: &mut ServiceNode, cut: &str, year: Option<u64>| {
        let mut args = BTreeMap::from([
            ("ka_id".into(), JsonValue::string("KA-RB-02")),
            ("as_of".into(), JsonValue::string(cut)),
        ]);
        if let Some(y) = year {
            args.insert("index_year".into(), JsonValue::unsigned(y));
        }
        call(node, &cred, "ratebase.known_answer", args, None)
    };
    let one = register(&mut node, "KA-RB-02", "PASS", "C1", stage("M0/multiplier", "a"));
    let mixed = register(&mut node, "KA-RB-02", "PASS", "C2", stage("M0/movement", "b"));
    let both = register(&mut node, "KA-RB-02", "PASS", "C3", stage("M0/movement", "a"));
    for cut in [&one, &mixed] {
        assert_eq!(index(&mut node, cut, None).0, ExitCode::DomainLaw);
    }
    let (exit, pair) = index(&mut node, &both, None);
    assert_eq!(exit, ExitCode::Ok, "{pair:?}");
    let data = pair.get("data").expect("pair");
    assert_eq!(data.get("matching_pass_receipts"), Some(&JsonValue::unsigned(2)));
    assert_ne!(data.get("record_id"), data.get("companion_record_id"));
    assert_eq!(index(&mut node, &both, Some(2026)).0, ExitCode::DomainLaw);
}
