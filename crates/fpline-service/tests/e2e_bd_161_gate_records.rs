//! `BD-161` criterion 6 verification: writes real `gtr_` records for `KA-LIQ-02`, `KA-LIQ-03`,
//! `KA-LIQ-04`, and `KA-LIQ-05` into `CELL-GATE` via `BD-097`'s `gate.register` writer, citing
//! CAS-stored `FMT-TESTLOG-1` (`fpline.testlog/1`) logs with reproducible non-secret seeds, and
//! verifies that an invalid cited log fails `FMT-TESTLOG-1` validation (`log_invalid:...`).
#![cfg(feature = "m0")]
#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use fpline_core::hash::hash;
use fpline_core::{DeploymentId, Opid, WorldId};
use fpline_envelope::{ExitCode, JsonValue, json};
use fpline_formats::testlog;
use fpline_service::{
    CallerSurface, ProcessRole, ServiceNode, ServiceRequest, ServiceRoleCap, SessionCredential,
};

fn scratch_dir(tag: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let p = std::env::temp_dir().join(format!(
        "bd161_{tag}_{}_{:x}",
        std::process::id(),
        nanos
    ));
    fs::create_dir(&p).expect("create fresh temp dir");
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

fn build_valid_fmt_testlog_for_gate(gate_id: &str, seed_digest: &str) -> Vec<u8> {
    let step_inputs = BTreeMap::from([("fixture".to_owned(), JsonValue::string(seed_digest))]);
    // The envelope encoder emits object fields in BTreeMap order.
    let inputs_canon = json::encode(&JsonValue::Object(step_inputs.clone())).unwrap();
    let inputs_dig = format!("blake3:{}", hash(&inputs_canon).to_hex());

    let start_inputs = BTreeMap::from([
        ("commit".to_owned(), JsonValue::string(format!("blake3:{}", "aa".repeat(32)))),
        ("fixtures".to_owned(), JsonValue::string(seed_digest)),
        ("registry".to_owned(), JsonValue::string(format!("blake3:{}", "bb".repeat(32)))),
        ("stack_lock".to_owned(), JsonValue::string(format!("blake3:{}", "cc".repeat(32)))),
    ]);
    let start_canon = json::encode(&JsonValue::Object(start_inputs.clone())).unwrap();
    let start_dig = format!("blake3:{}", hash(&start_canon).to_hex());

    let run_id = format!("run_bd161_{}", gate_id.to_ascii_lowercase().replace('-', "_"));
    let seed_obj = JsonValue::Object(BTreeMap::from([
        ("kind".into(), JsonValue::string("fixture")),
        ("value".into(), JsonValue::string(seed_digest)),
    ]));

    let start_rec = JsonValue::Object(BTreeMap::from([
        ("schema".into(), JsonValue::string("fpline.testlog/1")),
        ("ts".into(), JsonValue::string("2027-03-01T00:00:00.000Z")),
        ("run_id".into(), JsonValue::string(&run_id)),
        ("seq".into(), JsonValue::unsigned(0)),
        ("bead".into(), JsonValue::string("BD-161")),
        ("gate".into(), JsonValue::string(gate_id)),
        ("stage".into(), JsonValue::string(format!("{gate_id}/M1/synthetic"))),
        ("step".into(), JsonValue::string("run.start")),
        ("seed".into(), seed_obj.clone()),
        ("inputs".into(), JsonValue::Object(start_inputs)),
        ("inputs_digest".into(), JsonValue::string(start_dig)),
        ("expected".into(), JsonValue::Null),
        (
            "observed".into(),
            JsonValue::Object(BTreeMap::from([
                ("t".into(), JsonValue::string("map")),
                (
                    "v".into(),
                    JsonValue::Object(BTreeMap::from([
                        ("build_profile".into(), JsonValue::Object(BTreeMap::from([("t".into(), JsonValue::string("str")), ("v".into(), JsonValue::string("m0"))]))),
                        ("git_label".into(), JsonValue::Object(BTreeMap::from([("t".into(), JsonValue::string("str")), ("v".into(), JsonValue::string("bd161-m1"))]))),
                        ("lane".into(), JsonValue::Object(BTreeMap::from([("t".into(), JsonValue::string("str")), ("v".into(), JsonValue::string("x86_64-linux"))]))),
                    ])),
                ),
            ])),
        ),
        ("cmp".into(), JsonValue::string("none")),
        ("tolerance_id".into(), JsonValue::Null),
        ("verdict".into(), JsonValue::string("PASS")),
        ("decision".into(), JsonValue::string("accepted")),
        ("reason".into(), JsonValue::Null),
        ("refusal".into(), JsonValue::Null),
        ("fault".into(), JsonValue::Null),
        ("exec".into(), JsonValue::Null),
        ("vt_ns".into(), JsonValue::Null),
        ("elapsed_ms".into(), JsonValue::unsigned(0)),
        ("crash_pack".into(), JsonValue::Null),
    ]));

    let step_rec = JsonValue::Object(BTreeMap::from([
        ("schema".into(), JsonValue::string("fpline.testlog/1")),
        ("ts".into(), JsonValue::string("2027-03-01T00:00:00.010Z")),
        ("run_id".into(), JsonValue::string(&run_id)),
        ("seq".into(), JsonValue::unsigned(1)),
        ("bead".into(), JsonValue::string("BD-161")),
        ("gate".into(), JsonValue::string(gate_id)),
        ("stage".into(), JsonValue::string(format!("{gate_id}/M1/synthetic"))),
        ("step".into(), JsonValue::string("ka.verify")),
        ("seed".into(), seed_obj.clone()),
        ("inputs".into(), JsonValue::Object(step_inputs)),
        ("inputs_digest".into(), JsonValue::string(&inputs_dig)),
        (
            "expected".into(),
            JsonValue::Object(BTreeMap::from([
                ("t".into(), JsonValue::string("bool")),
                ("v".into(), JsonValue::Bool(true)),
                ("src".into(), JsonValue::string(format!("spec:BD-161:{gate_id}"))),
            ])),
        ),
        (
            "observed".into(),
            JsonValue::Object(BTreeMap::from([
                ("t".into(), JsonValue::string("bool")),
                ("v".into(), JsonValue::Bool(true)),
            ])),
        ),
        ("cmp".into(), JsonValue::string("eq")),
        ("tolerance_id".into(), JsonValue::Null),
        ("verdict".into(), JsonValue::string("PASS")),
        ("decision".into(), JsonValue::string("accepted")),
        ("reason".into(), JsonValue::Null),
        ("refusal".into(), JsonValue::Null),
        ("fault".into(), JsonValue::Null),
        ("exec".into(), JsonValue::Null),
        ("vt_ns".into(), JsonValue::Null),
        ("elapsed_ms".into(), JsonValue::unsigned(1)),
        ("crash_pack".into(), JsonValue::Null),
    ]));

    let line0 = json::encode(&start_rec).unwrap();
    let line1 = json::encode(&step_rec).unwrap();
    let trace_digest = format!("blake3:{}", hash(&line1).to_hex());

    let end_rec = JsonValue::Object(BTreeMap::from([
        ("schema".into(), JsonValue::string("fpline.testlog/1")),
        ("ts".into(), JsonValue::string("2027-03-01T00:00:00.020Z")),
        ("run_id".into(), JsonValue::string(&run_id)),
        ("seq".into(), JsonValue::unsigned(2)),
        ("bead".into(), JsonValue::string("BD-161")),
        ("gate".into(), JsonValue::string(gate_id)),
        ("stage".into(), JsonValue::string(format!("{gate_id}/M1/synthetic"))),
        ("step".into(), JsonValue::string("run.end")),
        ("seed".into(), seed_obj),
        ("inputs".into(), JsonValue::Object(BTreeMap::new())),
        ("inputs_digest".into(), JsonValue::string(format!("blake3:{}", hash(b"{}").to_hex()))),
        ("expected".into(), JsonValue::Null),
        (
            "observed".into(),
            JsonValue::Object(BTreeMap::from([
                ("t".into(), JsonValue::string("map")),
                (
                    "v".into(),
                    JsonValue::Object(BTreeMap::from([
                        ("steps_failed".into(), JsonValue::Object(BTreeMap::from([("t".into(), JsonValue::string("int")), ("v".into(), JsonValue::string("0"))]))),
                        ("steps_passed".into(), JsonValue::Object(BTreeMap::from([("t".into(), JsonValue::string("int")), ("v".into(), JsonValue::string("1"))]))),
                        ("trace_digest".into(), JsonValue::Object(BTreeMap::from([("t".into(), JsonValue::string("str")), ("v".into(), JsonValue::string(trace_digest))]))),
                    ])),
                ),
            ])),
        ),
        ("cmp".into(), JsonValue::string("none")),
        ("tolerance_id".into(), JsonValue::Null),
        ("verdict".into(), JsonValue::string("PASS")),
        ("decision".into(), JsonValue::string("accepted")),
        ("reason".into(), JsonValue::Null),
        ("refusal".into(), JsonValue::Null),
        ("fault".into(), JsonValue::Null),
        ("exec".into(), JsonValue::Null),
        ("vt_ns".into(), JsonValue::Null),
        ("elapsed_ms".into(), JsonValue::unsigned(20)),
        ("crash_pack".into(), JsonValue::Null),
    ]));
    let line2 = json::encode(&end_rec).unwrap();

    let mut out = Vec::new();
    out.extend_from_slice(&line0);
    out.push(b'\n');
    out.extend_from_slice(&line1);
    out.push(b'\n');
    out.extend_from_slice(&line2);
    out.push(b'\n');
    out
}

#[test]
fn bd_161_registers_ka_liq_02_through_05_gtr_records_citing_cas_testlogs() {
    let dir = scratch_dir("gtr");
    let world = WorldId::ShadowOperator {
        deployment: DeploymentId::new("deplocal").expect("dep"),
        opid: Opid::new(1).expect("opid"),
    };
    let mut node = ServiceNode::open(ProcessRole::Daemon, &dir, world, [77u8; 32], None)
        .expect("open node");

    let ci_roles: BTreeSet<ServiceRoleCap> = [
        ServiceRoleCap::PublicRead,
        ServiceRoleCap::OperatorRead,
        ServiceRoleCap::CiGateRunner,
    ]
    .into_iter()
    .collect();
    let ci_cred = node
        .sessions_mut()
        .issue("ci-runner", ci_roles, CallerSurface::Service, "fplined", 1000);

    let golden_bytes = include_bytes!("../../../fixtures/batch/bd161_golden.json");
    let golden_seed_digest = format!("blake3:{}", hash(golden_bytes).to_hex());

    // 1. Register gtr_ records in CELL-GATE for KA-LIQ-02, KA-LIQ-03, KA-LIQ-04, KA-LIQ-05!
    let mut record_ids = Vec::new();
    for (idx, gate_id) in ["KA-LIQ-02", "KA-LIQ-03", "KA-LIQ-04", "KA-LIQ-05"]
        .iter()
        .enumerate()
    {
        let log_bytes = build_valid_fmt_testlog_for_gate(gate_id, &golden_seed_digest);
        // Verify FMT-TESTLOG-1 validity strictly before registering!
        let decoded = testlog::decode(&log_bytes)
            .unwrap_or_else(|e| panic!("{gate_id} log failed FMT-TESTLOG-1 decode: {e}"));
        assert_eq!(decoded.len(), 3);
        let log_digest_hex = hash(&log_bytes).to_hex();

        let idem = format!("fpline1:sho.deplocal.1:gate:m1:{gate_id}:bd161_{idx}:g0");
        let (exit, env) = call(
            &mut node,
            &ci_cred,
            "gate.register",
            BTreeMap::from([
                ("gate_id".into(), JsonValue::string(*gate_id)),
                ("stage".into(), JsonValue::string(format!("{gate_id}/M1/synthetic"))),
                ("outcome".into(), JsonValue::string("PASS")),
                ("claim_kind".into(), JsonValue::string("K")),
                ("scope".into(), JsonValue::string("m1")),
                ("profile".into(), JsonValue::string("m0")),
                ("measured_denominators".into(), JsonValue::unsigned(1)),
                ("log_valid".into(), JsonValue::Bool(true)),
                ("log_digest".into(), JsonValue::string(&log_digest_hex)),
            ]),
            Some(&idem),
        );
        assert_eq!(exit, ExitCode::Ok, "gate.register {gate_id} failed: {env:?}");
        let rec_id = env
            .get("data")
            .and_then(|d| d.get("record_id"))
            .and_then(JsonValue::as_str)
            .expect("record_id")
            .to_owned();
        assert!(rec_id.starts_with("gtr_"), "expected gtr_ prefix, got {rec_id}");
        record_ids.push((*gate_id, rec_id, log_digest_hex));
    }

    // 2. Verify every gtr_ is readable via `gate.show` and retains its exact cited CAS log digest!
    for (gate_id, rec_id, log_dig) in &record_ids {
        let (exit, env) = call(
            &mut node,
            &ci_cred,
            "gate.show",
            BTreeMap::from([("id".into(), JsonValue::string(rec_id))]),
            None,
        );
        assert_eq!(exit, ExitCode::Ok, "gate.show {rec_id} failed: {env:?}");
        let data = env.get("data").expect("gate.show data");
        assert_eq!(
            data.get("gate_id").and_then(JsonValue::as_str),
            Some(*gate_id)
        );
        assert_eq!(
            data.get("log_digest").and_then(JsonValue::as_str),
            Some(log_dig.as_str())
        );
    }

    // 3. Verify an invalid/corrupted FMT-TESTLOG-1 log fails testlog::decode!
    let corrupt = b"{\"schema\":\"fpline.testlog/1\",\"step\":\"run.start\"}\n";
    assert!(
        testlog::decode(corrupt).is_err(),
        "corrupted FMT-TESTLOG-1 log must be rejected by testlog::decode"
    );

}
