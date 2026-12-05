//! A historical query must select revisions before filtering, sorting or summing them.
use std::{
    collections::BTreeMap,
    time::{SystemTime, UNIX_EPOCH},
};

use fpline_core::{DeploymentId, Opid, WorldId};
use fpline_envelope::{ExitCode, JsonValue};
use fpline_service::{
    CallerSurface, ProcessRole, ServiceNode, ServiceRequest, ServiceRoleCap, SessionCredential,
};

fn reader(node: &mut ServiceNode) -> SessionCredential {
    node.sessions_mut().issue(
        "filing-reader",
        [ServiceRoleCap::OperatorRead, ServiceRoleCap::FilingWrite]
            .into_iter()
            .collect(),
        CallerSurface::InteractiveHuman,
        "fplined",
        501,
    )
}

fn request(
    credential: &SessionCredential,
    verb: &str,
    args: BTreeMap<String, JsonValue>,
) -> ServiceRequest {
    ServiceRequest {
        credential: credential.clone(),
        peer_uid: 501,
        audience: "fplined".into(),
        verb: verb.into(),
        args,
        idempotency_key: None,
    }
}

fn ingest(node: &mut ServiceNode, cred: &SessionCredential, id: &str, amount: &str) -> String {
    let args = BTreeMap::from([
        ("fact_id".into(), JsonValue::string(id)),
        ("company_id".into(), JsonValue::string("C000412")),
        ("form_kind".into(), JsonValue::string("FORM-6")),
        ("report_year".into(), JsonValue::unsigned(2024)),
        ("schedule".into(), JsonValue::string("S700")),
        ("line_code".into(), JsonValue::string("L09")),
        ("account".into(), JsonValue::string("101")),
        ("amount_unit".into(), JsonValue::string("USD")),
        ("amount_scale".into(), JsonValue::unsigned(0)),
        ("amount_mantissa".into(), JsonValue::string(amount)),
        (
            "effective_utc_ns".into(),
            JsonValue::unsigned(1_730_000_000_000_000_000),
        ),
        (
            "decision_utc_ns".into(),
            JsonValue::unsigned(1_740_000_000_000_000_000),
        ),
    ]);
    let mut req = request(cred, "filing.ingest", args);
    req.idempotency_key = Some(format!("filing-test-{id}-{amount}"));
    let reply = node.dispatch(req);
    assert_eq!(reply.exit, ExitCode::Ok, "{}", reply.human);
    reply.envelope.anchor().unwrap().to_owned()
}

#[test]
fn filing_query_replays_one_cut_before_filtering_and_aggregation_even_after_restart() {
    let dir = std::env::temp_dir().join(format!(
        "filing-read-cut-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let open = || {
        ServiceNode::open(
            ProcessRole::Daemon,
            &dir,
            WorldId::ShadowOperator {
                deployment: DeploymentId::new("filingtest").unwrap(),
                opid: Opid::new(1).unwrap(),
            },
            [9; 32],
            None,
        )
        .unwrap()
    };
    let mut node = open();
    let mut cred = reader(&mut node);
    let first = ingest(&mut node, &cred, "ff_revised", "12");
    let filtered = |cut: &str| {
        BTreeMap::from([
            ("as_of".into(), JsonValue::string(cut)),
            ("min_amount_mantissa".into(), JsonValue::string("10")),
            ("min_amount_scale".into(), JsonValue::unsigned(0)),
            ("aggregate".into(), JsonValue::Bool(true)),
        ])
    };
    let original = node.dispatch(request(&cred, "filing.query", filtered(&first)));
    assert_eq!(original.exit, ExitCode::Ok, "{}", original.human);
    let original_data = original.envelope.data();
    assert_eq!(
        original_data["aggregate"]
            .get("sum_mantissa")
            .unwrap()
            .as_str(),
        Some("12000000")
    );
    ingest(&mut node, &cred, "ff_revised", "3");
    let latest = ingest(&mut node, &cred, "ff_later", "25");
    for restarted in [false, true] {
        if restarted {
            drop(node);
            node = open();
            cred = reader(&mut node);
        }
        let past = node.dispatch(request(&cred, "filing.query", filtered(&first)));
        assert_eq!(past.exit, ExitCode::Ok, "{}", past.human);
        assert_eq!(past.envelope.anchor(), Some(first.as_str()));
        for key in ["rows", "aggregate", "projection_digest"] {
            assert_eq!(past.envelope.data()[key], original_data[key], "{key}");
        }
        let current = node.dispatch(request(&cred, "filing.query", filtered(&latest)));
        assert_eq!(current.exit, ExitCode::Ok, "{}", current.human);
        assert_eq!(
            current.envelope.data()["aggregate"]
                .get("sum_mantissa")
                .unwrap()
                .as_str(),
            Some("25000000")
        );
        let refuse = node.dispatch(request(&cred, "filing.query", filtered("anc_unknown")));
        assert_eq!(refuse.exit, ExitCode::DomainLaw);
    }
    drop(node);
    std::fs::remove_dir_all(dir).unwrap();
}
