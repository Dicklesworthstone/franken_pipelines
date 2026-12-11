//! Service COS runs on retained canonical filings, with current rights.
//! The source, issuer, mapping and availability handoffs are synthetic fixtures;
//! this arithmetic regression is not an official cohort or qualification oracle.
#![cfg(feature = "m0")]
mod cos_rpc_common;

use std::collections::{BTreeMap, BTreeSet};

use cos_rpc_common::{CELLS, Rig, at, sha};
use fpline_cos::Page700Line;
use fpline_envelope::{ExitCode, JsonValue};
use fpline_service::{ServiceReply, ServiceRequest};

type Args = BTreeMap<String, JsonValue>;

fn args(rig: &Rig) -> Args {
    BTreeMap::from([
        ("company_id".into(), JsonValue::string("C001060")),
        ("year".into(), JsonValue::unsigned(2025)),
        ("rules".into(), JsonValue::string("p700-v1")),
        ("as_of".into(), JsonValue::string(&rig.commit.anchor)),
        ("vintage".into(), JsonValue::string("latest-at-cut")),
    ])
}
fn call(rig: &mut Rig, verb: &str, args: Args) -> ServiceReply {
    rig.node.dispatch(ServiceRequest {
        credential: rig.credential.clone(), peer_uid: 501, audience: "fplined".into(),
        verb: verb.into(), args, idempotency_key: None,
    })
}
fn run(rig: &mut Rig) -> ServiceReply {
    let args = args(rig);
    call(rig, "tariff.cos", args)
}
fn get(rig: &mut Rig, line: Page700Line) -> ServiceReply {
    let args = BTreeMap::from([
        ("fact_id".into(), JsonValue::string(rig.views[&line].id().as_str())),
        ("as_of".into(), JsonValue::string(&rig.commit.anchor)),
    ]);
    call(rig, "filing.get", args)
}
fn assert_ok(reply: &ServiceReply) {
    assert_eq!(reply.exit, ExitCode::Ok, "{}", reply.human);
    assert!(reply.envelope.refusal().is_none());
}
fn assert_no_calculation_or_diagnostic(reply: &ServiceReply) {
    assert_ne!(reply.exit, ExitCode::Ok, "{}", reply.human);
    assert!(reply.envelope.refusal().is_some(), "{}", reply.human);
    for field in [
        "components", "computed_total", "filed_total", "residual", "missing_components",
        "calculation_digest", "rules_digest", "mapping_digest", "evidence_digests",
        "raw_token", "value",
    ] {
        assert!(!reply.envelope.data().contains_key(field), "refusal exposed {field}");
    }
    assert!(!reply.human.contains("7c"), "denied input disclosed a missing component");
}
fn array(value: &JsonValue) -> &[JsonValue] {
    match value { JsonValue::Array(values) => values, _ => panic!("array required") }
}
fn money(value: &JsonValue, minor: &str) {
    assert_eq!(value.get("currency").and_then(JsonValue::as_str), Some("USD"));
    assert_eq!(value.get("minor").and_then(JsonValue::as_str), Some(minor));
}
fn incomplete(reply: &ServiceReply) {
    assert_ne!(reply.exit, ExitCode::Ok, "{}", reply.human);
    assert_eq!(reply.envelope.refusal().unwrap().code(), 270, "{}", reply.human);
    let data = reply.envelope.data();
    assert_eq!(data["status"].as_str(), Some("screen-only"));
    assert_eq!(data["complete"], JsonValue::Bool(false));
    assert_eq!(data["assured"], JsonValue::Bool(false));
    let missing = array(&data["missing_components"]);
    assert_eq!(missing.len(), 1);
    assert_eq!(missing[0].get("line").and_then(JsonValue::as_str), Some("7c"));
    assert_eq!(missing[0].get("reason").and_then(JsonValue::as_str), Some("absent"));
    assert_eq!(missing[0].get("nil_reason"), Some(&JsonValue::Null));
    for field in ["computed_total", "filed_total", "residual", "components", "calculation_digest"] {
        assert!(!data.contains_key(field), "incomplete input manufactured {field}");
    }
}

#[test]
fn retained_page700_batch_computes_signed_minor_units_and_reopens_without_persisting_a_result() {
    let mut rig = Rig::new(false);
    rig.configure();
    let heads = rig.node.ledger().all_heads();
    let roots = rig.node.cas().published_roots().clone();
    let files = rig.durable_tree();

    let first = run(&mut rig);
    assert_ok(&first);
    let data = first.envelope.data();
    // Independent arithmetic expectation: 10+20+3-2+30+4-66 = -1 USD.
    money(&data["computed_total"], "6500");
    money(&data["filed_total"], "6600");
    money(&data["residual"], "-100");
    assert_eq!(data["status"].as_str(), Some("screen-only"));
    assert_eq!(data["complete"], JsonValue::Bool(true));
    assert_eq!(data["assured"], JsonValue::Bool(false));
    assert_eq!(data["production_gate"].as_str(), Some("not-evaluated"));
    assert_eq!(data["row_oracle"].as_str(), Some("not-evaluated"));
    assert_eq!(data["company_id"].as_str(), Some("C001060"));
    assert_eq!(data["year"], JsonValue::unsigned(2025));
    assert_eq!(data["input_anchor"].as_str(), Some(rig.commit.anchor.as_str()));
    assert_eq!(first.envelope.anchor(), Some(rig.commit.anchor.as_str()));
    assert_eq!(data["cell_fil_seq"], JsonValue::unsigned(rig.commit.receipts[0].committed.seq));
    assert_eq!(data["decision_unix_seconds"], JsonValue::Number(at(10).unix_seconds().to_string()));
    assert_eq!(data["vintage"].as_str(), Some("latest-at-cut"));
    assert_eq!(data["mapping_digest"], JsonValue::string(rig.mapping_source.to_hex()));
    assert_eq!(data["rules_digest"], JsonValue::string(rig.rules.fingerprint().to_hex()));

    let evidence: BTreeSet<_> = array(&data["evidence_digests"]).iter()
        .map(|value| value.as_str().unwrap().to_owned()).collect();
    assert!(evidence.contains(&rig.mapping_source.to_hex()));
    assert!(evidence.contains(&rig.commit.input_digest.to_hex()));
    let components = array(&data["components"]);
    assert_eq!(components.len(), 7);
    for (component, (line, _, token, minor)) in components.iter().zip(CELLS) {
        assert_eq!(component.get("line").and_then(JsonValue::as_str), Some(line.printed_line()));
        money(component.get("amount").unwrap(), minor);
        assert_eq!(component.get("fact_id").and_then(JsonValue::as_str), Some(rig.views[&line].id().as_str()));
        let selection = component.get("selection_digest").unwrap().as_str().unwrap();
        assert_eq!(selection.len(), 64);
        assert!(evidence.contains(selection));
        assert_eq!(component.get("blank_rule"), Some(&JsonValue::Null));

        let source = component.get("source").unwrap();
        assert_eq!(source.get("raw_token").and_then(JsonValue::as_str), Some(token));
        assert_eq!(source.get("source_sha256"), Some(&JsonValue::string(sha(rig.xml.as_bytes()).to_hex())));
        let value = source.get("value").unwrap();
        assert_eq!(value.get("kind").and_then(JsonValue::as_str), Some("reported_money"));
        money(value, minor);
        assert_eq!(value.get("currency_minor_scale"), Some(&JsonValue::unsigned(2)));
        assert_eq!(value.get("source_scale"), Some(&JsonValue::unsigned(0)));
        assert_eq!(value.get("accuracy").unwrap().get("raw").and_then(JsonValue::as_str), Some("INF"));
        for root in [
            "fact_cas_digest", "source_cas_digest", "admission_cas_digest",
            "filing_act_cas_digest", "availability_witness_cas_digest",
        ] {
            assert!(evidence.contains(source.get(root).unwrap().as_str().unwrap()),
                "calculation omitted {root}");
        }
        // The nested typed source is the same guarded record returned by the
        // service's canonical exact-fact read, including all retained roots.
        let exact = get(&mut rig, line);
        assert_ok(&exact);
        let mut exact_source = exact.envelope.data().clone();
        assert_eq!(exact_source.remove("untrusted"), Some(JsonValue::Array(vec![])));
        assert_eq!(source, &JsonValue::Object(exact_source));
    }
    let original = first.envelope.data().clone();
    let repeated = run(&mut rig);
    assert_ok(&repeated);
    assert_eq!(repeated.envelope.data(), &original);

    let mut no_vintage = args(&rig);
    no_vintage.remove("vintage");
    let unspecified = call(&mut rig, "tariff.cos", no_vintage);
    assert_eq!(unspecified.envelope.refusal().unwrap().code(), 221);
    assert_no_calculation_or_diagnostic(&unspecified);
    let mut caller_money = args(&rig);
    caller_money.insert("computed_total".into(), JsonValue::string("999999"));
    let override_attempt = call(&mut rig, "tariff.cos", caller_money);
    assert_eq!(override_attempt.envelope.refusal().unwrap().code(), 201);
    assert_no_calculation_or_diagnostic(&override_attempt);
    assert_eq!(rig.node.ledger().all_heads(), heads);
    assert_eq!(rig.node.cas().published_roots(), &roots);
    assert_eq!(rig.durable_tree(), files);

    let mut rig = rig.reopen();
    let restart_files = rig.durable_tree();
    assert_no_calculation_or_diagnostic(&run(&mut rig));
    rig.configure();
    let replay = run(&mut rig);
    assert_ok(&replay);
    assert_eq!(replay.envelope.data(), &original);
    assert_eq!(rig.node.ledger().all_heads(), heads);
    assert_eq!(rig.node.cas().published_roots(), &roots);
    assert_eq!(rig.durable_tree(), restart_files);
}

#[test]
fn genuinely_missing_return_stays_incomplete_and_current_rights_gate_its_diagnostic() {
    for revoke in ["raw", "mapping", "internal"] {
        let mut rig = Rig::new(true);
        assert!(!rig.xml.contains("<t:Return "));
        assert_eq!(rig.commit.receipts.len(), 6);
        assert_eq!(rig.rules.spec().bindings.len(), 7);
        rig.configure();
        let heads = rig.node.ledger().all_heads();
        let roots = rig.node.cas().published_roots().clone();
        let files = rig.durable_tree();
        incomplete(&run(&mut rig));

        match revoke {
            "raw" => {
                let source = rig.raw_source;
                rig.fixture.current_rights.retain(|grant| grant.source.source != source);
            }
            "mapping" => {
                let source = rig.mapping_source;
                rig.fixture.current_rights.retain(|grant| grant.source.source != source);
            }
            "internal" => rig.fixture.entitlements.clear(),
            _ => unreachable!(),
        }
        rig.fixture.refresh_disclosure(2);
        rig.set_time(20);
        rig.configure();
        let denied = run(&mut rig);
        assert_no_calculation_or_diagnostic(&denied);
        assert_ne!(denied.envelope.refusal().unwrap().code(), 270);
        assert_eq!(denied.envelope.anchor(), Some(rig.commit.anchor.as_str()));
        let exact = get(&mut rig, Page700Line::OperatingExpense);
        if revoke == "raw" {
            assert_no_calculation_or_diagnostic(&exact);
        } else {
            // Raw public observations are still readable; only the revoked
            // interpretation/Internal permission blocks the derived diagnostic.
            assert_ok(&exact);
        }
        assert_eq!(rig.node.ledger().all_heads(), heads);
        assert_eq!(rig.node.cas().published_roots(), &roots);
        assert_eq!(rig.durable_tree(), files);

        let mut rig = rig.reopen();
        rig.configure();
        let files = rig.durable_tree();
        assert_no_calculation_or_diagnostic(&run(&mut rig));
        assert_eq!(rig.node.ledger().all_heads(), heads);
        assert_eq!(rig.node.cas().published_roots(), &roots);
        assert_eq!(rig.durable_tree(), files);
    }
}

#[test]
fn a_batch_whose_record_support_straddles_the_cut_is_not_a_missing_line_or_a_complete_result() {
    let mut rig = Rig::with_record_bound(false, 1);
    rig.configure();
    assert_eq!(rig.commit.receipts.len(), 7);
    let heads = rig.node.ledger().all_heads();
    let roots = rig.node.cas().published_roots().clone();
    let files = rig.durable_tree();
    let before = run(&mut rig);
    assert_no_calculation_or_diagnostic(&before);
    assert_ne!(before.envelope.refusal().unwrap().code(), 270);

    // Advancing the current reader clock cannot make the original t10 cut
    // include a real batch whose supported recording time extends to t11.
    rig.set_time(100);
    let later = run(&mut rig);
    assert_no_calculation_or_diagnostic(&later);
    assert_eq!(later.envelope.refusal().unwrap().code(), before.envelope.refusal().unwrap().code());
    assert_eq!(later.envelope.anchor(), Some(rig.commit.anchor.as_str()));
    assert_eq!(rig.node.ledger().all_heads(), heads);
    assert_eq!(rig.node.cas().published_roots(), &roots);
    assert_eq!(rig.durable_tree(), files);
}
