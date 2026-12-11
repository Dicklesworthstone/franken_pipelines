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

#[test]
fn filing_pages_hold_one_authorized_cut_and_aggregate_across_revisions() {
    let dir = std::env::temp_dir().join(format!(
        "filing-pages-{}-{}", std::process::id(),
        SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos(),
    ));
    let mut node = ServiceNode::open(
        ProcessRole::Daemon, &dir, WorldId::ShadowOperator {
            deployment: DeploymentId::new("filingpages").unwrap(), opid: Opid::new(1).unwrap(),
        }, [17; 32], None,
    ).unwrap();
    let cred = reader(&mut node);
    ingest(&mut node, &cred, "ff_b", "2");
    ingest(&mut node, &cred, "ff_a", "2");
    let cut = ingest(&mut node, &cred, "ff_c", "3");
    let mut args = BTreeMap::from([
        ("limit".into(), JsonValue::unsigned(1)),
        ("aggregate".into(), JsonValue::Bool(true)),
        ("company_id".into(), JsonValue::string("C000412")),
    ]);
    let first = node.dispatch(request(&cred, "filing.query", args.clone()));
    assert_eq!(first.exit, ExitCode::Ok, "{}", first.human);
    let data = first.envelope.data();
    let JsonValue::Array(rows) = &data["rows"] else { panic!("expected page") };
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].get("fact_id").unwrap().as_str(), Some("ff_a"));
    assert_eq!(rows[0].get("cell_fil_seq"), Some(&JsonValue::unsigned(2)));
    let exact = node.dispatch(request(&cred, "filing.get", BTreeMap::from([
        ("fact_id".into(), JsonValue::string("ff_a")), ("as_of".into(), JsonValue::string(&cut)),
    ])));
    assert_eq!(rows[0].get("source_cas_digest"), exact.envelope.data().get("source_cas_digest"));
    let aggregate = data["aggregate"].clone();
    assert_eq!(aggregate.get("count"), Some(&JsonValue::unsigned(3)));
    assert_eq!(aggregate.get("sum_mantissa").unwrap().as_str(), Some("7000000"));
    args.insert("cursor".into(), data["next_cursor"].clone());
    args.insert("limit".into(), JsonValue::unsigned(2));
    let later = ingest(&mut node, &cred, "ff_b", "-1");
    for (name, value) in [
        ("company_id", JsonValue::string("C000413")),
        ("aggregate", JsonValue::Bool(false)),
        ("as_of", JsonValue::string(&later)),
        ("cursor", JsonValue::string("altered-token")),
    ] {
        let mut changed = args.clone();
        changed.insert(name.into(), value);
        let rejected = node.dispatch(request(&cred, "filing.query", changed));
        assert_eq!(rejected.envelope.refusal().unwrap().code(), 305);
    }
    let other = node.sessions_mut().issue("other-reader", [ServiceRoleCap::OperatorRead].into_iter().collect(),
        CallerSurface::InteractiveHuman, "fplined", 501);
    let foreign = node.dispatch(request(&other, "filing.query", args.clone()));
    assert_eq!(foreign.envelope.refusal().unwrap().code(), 305);
    let next = node.dispatch(request(&cred, "filing.query", args.clone()));
    assert_eq!(next.exit, ExitCode::Ok, "{}", next.human);
    assert_eq!(next.envelope.anchor(), Some(cut.as_str()));
    let data = next.envelope.data();
    assert_eq!(data["aggregate"], aggregate);
    let JsonValue::Array(rows) = &data["rows"] else { panic!("expected final page") };
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].get("fact_id").unwrap().as_str(), Some("ff_b"));
    assert_eq!(rows[0].get("amount_mantissa").unwrap().as_str(), Some("2"));
    assert_eq!(rows[1].get("fact_id").unwrap().as_str(), Some("ff_c"));
    assert_eq!(data["next_cursor"], JsonValue::Null);
    node.sessions_mut().bump_policy_epoch();
    let renewed = reader(&mut node);
    let stale = node.dispatch(request(&renewed, "filing.query", args));
    assert_eq!(stale.envelope.refusal().unwrap().code(), 305);
    drop(node);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn filing_pages_limit_encoded_bytes_and_never_issue_an_empty_continuation() {
    let dir = std::env::temp_dir().join(format!(
        "filing-byte-pages-{}-{}", std::process::id(),
        SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos(),
    ));
    let mut node = ServiceNode::open(ProcessRole::Daemon, &dir,
        WorldId::ShadowOperator { deployment: DeploymentId::new("bytepages").unwrap(), opid: Opid::new(1).unwrap() },
        [23; 32], None).unwrap();
    let cred = reader(&mut node);
    for (id, size) in [("ff_a", 400 * 1024), ("ff_b", 400 * 1024), ("ff_c", 770 * 1024)] {
        let reply = node.dispatch(request(&cred, "filing.ingest", BTreeMap::from([
            ("fact_id".into(), JsonValue::string(id)), ("account".into(), JsonValue::string("x".repeat(size))),
        ])));
        assert_eq!(reply.exit, ExitCode::Ok, "{}", reply.human);
    }
    let mut args = BTreeMap::new();
    for id in ["ff_a", "ff_b"] {
        let reply = node.dispatch(request(&cred, "filing.query", args.clone()));
        assert_eq!(reply.exit, ExitCode::Ok, "{}", reply.human);
        let data = reply.envelope.data();
        let JsonValue::Array(rows) = &data["rows"] else { panic!("expected page") };
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].get("fact_id").unwrap().as_str(), Some(id));
        assert!(reply.envelope.to_value().and_then(|v| fpline_envelope::json::encode(&v)).is_ok());
        args.insert("cursor".into(), data["next_cursor"].clone());
    }
    let oversized = node.dispatch(request(&cred, "filing.query", args));
    assert_eq!(oversized.envelope.refusal().unwrap().code(), 201);
    assert!(oversized.human.contains("FilingRowTooLarge"));
    drop(node);
    std::fs::remove_dir_all(dir).unwrap();
}
