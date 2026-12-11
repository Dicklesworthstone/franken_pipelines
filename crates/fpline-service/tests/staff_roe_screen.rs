//! End-to-end daemon tests for wired `BD-086` (`ratebase.screen --recipe staff_roe_replay`).
#![cfg(feature = "m0")]

use std::collections::{BTreeMap, BTreeSet};
use std::time::{SystemTime, UNIX_EPOCH};

use fpline_core::hash::hash;
use fpline_core::{DeploymentId, Opid, WorldId};
use fpline_envelope::{ExitCode, JsonValue};
use fpline_service::{
    CallerSurface, ProcessRole, ServiceNode, ServiceReply, ServiceRequest, ServiceRoleCap,
    SessionCredential,
};

fn setup() -> (ServiceNode, SessionCredential) {
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
    let dir = std::env::temp_dir().join(format!("fpline-staff-roe-scr-{}-{nanos}", std::process::id()));
    let world = WorldId::ShadowOperator {
        deployment: DeploymentId::new("sroe").unwrap(),
        opid: Opid::new(1).unwrap(),
    };
    let mut node = ServiceNode::open(ProcessRole::Daemon, &dir, world, [61; 32], None).unwrap();
    let cred = node.sessions_mut().issue(
        "operator",
        BTreeSet::from([ServiceRoleCap::PublicRead, ServiceRoleCap::OperatorRead]),
        CallerSurface::InteractiveHuman,
        "fplined",
        501,
    );
    (node, cred)
}

fn call(node: &mut ServiceNode, cred: &SessionCredential, req: BTreeMap<String, JsonValue>) -> ServiceReply {
    node.dispatch(ServiceRequest {
        credential: cred.clone(),
        peer_uid: 501,
        audience: "fplined".into(),
        verb: "ratebase.screen".into(),
        args: BTreeMap::from([
            ("recipe".into(), JsonValue::string("staff_roe_replay")),
            ("request".into(), JsonValue::Object(req)),
        ]),
        idempotency_key: None,
    })
}

fn synthetic_12_request(audience: &str) -> BTreeMap<String, JsonValue> {
    let roster = [
        ("columbia-gulf-2013", "Columbia Gulf", "GAS-S5-01", "C000010", 2013, "RP16-300", Some(150i64)),
        ("columbia-gulf-2014", "Columbia Gulf", "GAS-S5-02", "C000010", 2014, "RP16-300", Some(160)),
        ("iroquois-2013", "Iroquois", "GAS-S5-03", "C000020", 2013, "RP16-301", Some(140)),
        ("iroquois-2014", "Iroquois", "GAS-S5-04", "C000020", 2014, "RP16-301", Some(145)),
        ("empire-2013", "Empire", "GAS-S5-05", "C000030", 2013, "RP16-302", Some(130)),
        ("empire-2014", "Empire", "GAS-S5-06", "C000030", 2014, "RP16-302", Some(135)),
        ("tuscarora-2013", "Tuscarora", "GAS-S5-07", "C000040", 2013, "RP16-303", Some(120)),
        ("tuscarora-2014", "Tuscarora", "GAS-S5-08", "C000040", 2014, "RP16-303", Some(125)),
        ("wic-2014", "WIC", "GAS-S5-09", "C000050", 2014, "RP16-304", Some(170)),
        ("wic-2015", "WIC", "GAS-S5-10", "C000050", 2015, "RP16-304", Some(175)),
        ("ngpl-2014", "NGPL", "GAS-S5-11", "C000060", 2014, "RP16-305", None),
        ("ngpl-2015", "NGPL", "GAS-S5-12", "C000060", 2015, "RP16-305", None),
    ];
    let mut cases = Vec::with_capacity(12);
    for (idx, (case_id, name, alias, cid, year, docket, exp)) in roster.iter().enumerate() {
        let mut obj = BTreeMap::from([
            ("case_id".into(), JsonValue::string(*case_id)),
            ("pipeline_name".into(), JsonValue::string(*name)),
            ("public_alias".into(), JsonValue::string(*alias)),
            ("cid".into(), JsonValue::string(*cid)),
            ("year".into(), JsonValue::Number(year.to_string())),
            ("docket".into(), JsonValue::string(*docket)),
            ("order_locator".into(), JsonValue::string(format!("elibrary:synthetic-{docket}"))),
            ("order_vintage".into(), JsonValue::string("2016-01-21")),
            ("appendix_page_row".into(), JsonValue::string(format!("Appendix A p.{} row 1", idx + 1))),
            ("source_sha256".into(), JsonValue::string(hash(case_id.as_bytes()).to_hex())),
            ("card_version".into(), JsonValue::unsigned(1)),
            ("metric".into(), JsonValue::string("earned_equity_return")),
            ("rounding_mode".into(), JsonValue::string("half_up")),
            ("author".into(), JsonValue::string("analyst-a")),
            ("reviewer".into(), JsonValue::string("reviewer-b")),
        ]);
        if let Some(tenths) = exp {
            let op_inc = 25_000 + 500 * tenths;
            obj.insert("expected_display_tenths_pp".into(), JsonValue::Number(tenths.to_string()));
            obj.insert(
                "inputs".into(),
                JsonValue::Object(BTreeMap::from([
                    ("kind".into(), JsonValue::string("supported")),
                    ("operating_income".into(), JsonValue::string(op_inc.to_string())),
                    ("tax_and_other_adjustment".into(), JsonValue::string("0")),
                    ("rate_base".into(), JsonValue::string("1000000")),
                    ("debt_share".into(), JsonValue::string("1/2")),
                    ("debt_cost".into(), JsonValue::string("5/100")),
                    ("equity_share".into(), JsonValue::string("1/2")),
                    ("dollar_scale_factor".into(), JsonValue::string("1")),
                    (
                        "citations".into(),
                        JsonValue::Object(BTreeMap::from([
                            ("rate_base".into(), JsonValue::string(format!("Appendix A p.{} line 1", idx + 1))),
                        ])),
                    ),
                ])),
            );
        } else {
            obj.insert("expected_unresolved".into(), JsonValue::string("input_not_disclosed"));
            obj.insert(
                "inputs".into(),
                JsonValue::Object(BTreeMap::from([
                    ("kind".into(), JsonValue::string("undisclosed")),
                    ("missing_terms".into(), JsonValue::Array(vec![JsonValue::string("undisclosed_adit")])),
                    ("reason".into(), JsonValue::string("input_not_disclosed")),
                ])),
            );
        }
        if idx == 0 {
            obj.insert(
                "c2_c3_attribution".into(),
                JsonValue::Object(BTreeMap::from([
                    ("concept_id".into(), JsonValue::string("bd055:form2.p520.c2")),
                    ("balance_sheet_locator".into(), JsonValue::Null),
                    ("expected_vintage".into(), JsonValue::string("2015-04-18")),
                    ("actual_vintage".into(), JsonValue::string("2015-04-18")),
                    ("independent_support_sha256".into(), JsonValue::string(hash(b"c2-0").to_hex())),
                ])),
            );
        } else if idx == 2 {
            obj.insert(
                "c2_c3_attribution".into(),
                JsonValue::Object(BTreeMap::from([
                    ("concept_id".into(), JsonValue::string("bd055:form2.p520.c2")),
                    ("balance_sheet_locator".into(), JsonValue::string("Form2:p110:L12")),
                    ("expected_vintage".into(), JsonValue::string("2015-04-18")),
                    ("actual_vintage".into(), JsonValue::string("2015-04-18")),
                    ("independent_support_sha256".into(), JsonValue::string(hash(b"c2-2").to_hex())),
                ])),
            );
        }
        cases.push(JsonValue::Object(obj));
    }

    BTreeMap::from([
        ("oracle_id".into(), JsonValue::string("KA-RB-GAS-SYNTH-FIXTURE")),
        ("captured_by".into(), JsonValue::string("capturer-1")),
        ("reviewer".into(), JsonValue::string("reviewer-2")),
        ("evidence_origin".into(), JsonValue::string("synthetic_unit_fixture")),
        ("frozen_at_unix_secs".into(), JsonValue::Number("1796000000".into())),
        ("compared_at_unix_secs".into(), JsonValue::Number("1796000100".into())),
        (
            "tolerance".into(),
            JsonValue::Object(BTreeMap::from([
                ("id".into(), JsonValue::string("TOL-KA-RB-GAS-DISPLAY-TENTH")),
                ("row_digest".into(), JsonValue::string(hash(b"TOL-KA-RB-GAS-DISPLAY-TENTH").to_hex())),
                ("max_abs_display_residual_tenths_pp".into(), JsonValue::unsigned(0)),
            ])),
        ),
        ("audience".into(), JsonValue::string(audience)),
        ("cases".into(), JsonValue::Array(cases)),
    ])
}

#[test]
fn staff_roe_replay_executes_12_case_panel_and_enforces_public_unnamed_output() {
    let (mut node, cred) = setup();
    let req = synthetic_12_request("public");
    let reply = call(&mut node, &cred, req);
    assert_eq!(reply.exit, ExitCode::Ok, "{}", reply.human);
    let data = reply.envelope.data();
    assert_eq!(data["gate_id"], JsonValue::string("KA-RB-GAS"));
    assert_eq!(data["staff_comparable_claim"], JsonValue::Bool(false));
    assert_eq!(data["matched"], JsonValue::unsigned(10));
    assert_eq!(data["mismatched"], JsonValue::unsigned(0));
    assert_eq!(data["unresolved"], JsonValue::unsigned(2));
    assert_eq!(data["denominator_all"], JsonValue::unsigned(12));
    assert_eq!(data["denominator_supported"], JsonValue::unsigned(10));

    // Public render & JSON payload must never leak real pipeline names (OPEN-NAMING-PUBLIC).
    let wire = String::from_utf8(reply.envelope.encode_line().unwrap()).unwrap();
    assert!(wire.contains("GAS-S5-01"), "wire={wire}");
    for real_name in ["Columbia Gulf", "Iroquois", "Tuscarora", "NGPL"] {
        assert!(!wire.contains(real_name), "public wire leaked {real_name}: {wire}");
    }
}

#[test]
fn staff_roe_replay_refuses_103_187_247_346_and_618_through_daemon() {
    let (mut node, cred) = setup();

    // 1. Metric basis confusion (ReturnOnRateBase) -> 103.
    let mut bad_metric = synthetic_12_request("public");
    if let Some(JsonValue::Array(cases)) = bad_metric.get_mut("cases") {
        if let JsonValue::Object(first) = &mut cases[0] {
            first.insert("metric".into(), JsonValue::string("return_on_rate_base"));
        }
    }
    let r103 = call(&mut node, &cred, bad_metric);
    assert_eq!(r103.exit, ExitCode::DomainLaw);
    assert_eq!(r103.envelope.refusal().unwrap().code(), 103);

    // 2. Unregistered literal tolerance -> 187.
    let mut bad_tol = synthetic_12_request("public");
    bad_tol.insert(
        "tolerance".into(),
        JsonValue::Object(BTreeMap::from([
            ("id".into(), JsonValue::string("literal-0.1")),
            ("row_digest".into(), JsonValue::string(hash(b"x").to_hex())),
            ("max_abs_display_residual_tenths_pp".into(), JsonValue::unsigned(0)),
        ])),
    );
    let r187 = call(&mut node, &cred, bad_tol);
    assert_eq!(r187.exit, ExitCode::DomainLaw);
    assert_eq!(r187.envelope.refusal().unwrap().code(), 187);

    // 3. Post-pinning manifest digest mismatch -> 247.
    let mut bad_digest = synthetic_12_request("public");
    bad_digest.insert(
        "expected_manifest_digest".into(),
        JsonValue::string(hash(b"wrong-manifest-pin").to_hex()),
    );
    let r247 = call(&mut node, &cred, bad_digest);
    assert_eq!(r247.exit, ExitCode::Verification);
    assert_eq!(r247.envelope.refusal().unwrap().code(), 247);

    // 4. Public note naming real pipeline without odr_ -> 346.
    let mut bad_name = synthetic_12_request("public");
    bad_name.insert("note".into(), JsonValue::string("Public note mentioning WIC directly"));
    let r346 = call(&mut node, &cred, bad_name);
    assert_eq!(r346.exit, ExitCode::Authorization);
    assert_eq!(r346.envelope.refusal().unwrap().code(), 346);

    // 5. Banned wording (`over-earning`) -> 618.
    let mut bad_word = synthetic_12_request("internal");
    bad_word.insert("note".into(), JsonValue::string("indicates over-earning behavior"));
    let r618 = call(&mut node, &cred, bad_word);
    assert_eq!(r618.exit, ExitCode::Authorization);
    assert_eq!(r618.envelope.refusal().unwrap().code(), 618);
}
