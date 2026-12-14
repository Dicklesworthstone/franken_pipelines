//! Historical synthetic observations prove the calendar route independently
//! of any as-yet-unpublished 2027 filing or real commitment.
use std::collections::BTreeMap;

use fpline_envelope::{ExitCode, JsonValue, json};
use fpline_ledger::ContextId;
use fpline_service::{FilingForecastMeasure as Measure, FilingSupport, ServiceReply};

use super::{call, cos_rpc_common::sha, log, metric_common::{MetricRig, qname}, refused};

#[test]
fn q1_context_vs_annual_context() {
    for (measure, support, value) in [
        (Measure::OperatingRevenue, FilingSupport::DirectQuarter, 277.21_f64),
        (Measure::Page520Fuel, FilingSupport::DirectQuarter, 87.125),
        (Measure::Page520Fuel, FilingSupport::Q1Ytd(sha(b"synthetic Q1 fuel support")), 87.125),
        (Measure::Page520FiledLauf, FilingSupport::Q1Ytd(sha(b"synthetic first-quarter equivalence")), -3.5),
        (Measure::Page520Fuel, FilingSupport::Annual, 87.125),
        (Measure::Page520FiledLauf, FilingSupport::Annual, -3.5),
        (Measure::Page700Cos, FilingSupport::Annual, 66.0),
        (Measure::Page700Revenue, FilingSupport::Annual, 1234.56),
        (Measure::Page700BarrelMiles, FilingSupport::Annual, 3456.75),
    ] {
        let (mut rig, reg) = MetricRig::prepare_period(measure, measure, Some(support), |_| {});
        let receipt = rig.attach_receipt(&reg);
        assert_eq!(receipt.exit, ExitCode::Ok, "{}", receipt.human);
        let resolution = rig.resolve_source(&reg, receipt.envelope.anchor().unwrap());
        assert_eq!(resolution.exit, ExitCode::Ok, "{measure:?}: {}", resolution.human);
        let cut = resolution.envelope.anchor().unwrap();
        let batch = rig.node.ledger().batches_for(ContextId::CellFcst).last().unwrap();
        let delta = batch.deltas.iter().find(|delta| delta.kind == "forecast.resolve").unwrap();
        let record = json::parse(&delta.payload).unwrap();
        let outcome = record.get("outcome").unwrap();
        assert_eq!(outcome.get("quantity").and_then(JsonValue::as_str), Some(measure.quantity()));
        assert_eq!(outcome.get("unit").and_then(JsonValue::as_str), Some(measure.unit()));
        assert_eq!(outcome.get("value_bits"), Some(&JsonValue::string(value.to_bits().to_string())));
        let mut rig = rig.reopen();
        refused(&rig.verify(&reg, Some(cut)));
        rig.configure(reg.source.clone()).unwrap();
        log(&mut rig.node);
        let checked = rig.verify(&reg, Some(cut));
        assert_eq!(checked.exit, ExitCode::Ok, "{}", checked.human);
        let data = checked.envelope.data();
        assert_eq!(data["counted_eligible"], JsonValue::Bool(true));
        assert_eq!(data["resolved_vintage"].as_str(), Some("originally_filed"));
        let opening = &data["registration"];
        assert_eq!(opening.get("representation").and_then(JsonValue::as_str), Some("cdf_closed_form"));
        assert_eq!(opening.get("elicited_object").and_then(JsonValue::as_str), Some("full_distribution"));
        assert_eq!(opening.get("score_rule").and_then(JsonValue::as_str), Some("crps"));
        let mut changed = reg.source.clone();
        changed.target.as_mut().unwrap().concept = qname("DifferentConcept");
        rig.configure(changed).unwrap();
        refused(&rig.verify(&reg, Some(cut)));
    }
}

#[test]
fn original_map_cannot_replace_the_frozen_concept() {
    let (mut rig, reg) = MetricRig::prepare_period(Measure::Page520Fuel, Measure::Page520Fuel,
        Some(FilingSupport::DirectQuarter), |source| {
            source.target.as_mut().unwrap().concept = qname("Receipts");
        });
    let attached = rig.attach_receipt(&reg);
    let head = rig.node.ledger().head(ContextId::CellFcst);
    refused(&rig.resolve_source(&reg, attached.envelope.anchor().unwrap()));
    assert_eq!(rig.node.ledger().head(ContextId::CellFcst), head);
}

#[test]
fn am43_representation_score_binding_and_receipt_policy_pin() {
    let (mut rig, reg) = MetricRig::prepare_period(Measure::OperatingRevenue, Measure::OperatingRevenue,
        Some(FilingSupport::DirectQuarter), |_| {});
    let show = call(&mut rig.node, &rig.credential, "forecast.show", BTreeMap::from([
        ("registration_id".into(), JsonValue::string(&reg.id)),
    ]));
    let opened = &show.envelope.data()["registration"];
    let input_anchor = opened.get("anchor_id").unwrap().clone();
    let policy = opened.get("resolution_policy").unwrap().clone();
    let mut args = BTreeMap::from([
        ("as_of".into(), input_anchor), ("resolution_policy".into(), policy),
        ("question_id".into(), JsonValue::string(&reg.source.question_id)),
        ("respondent_id".into(), JsonValue::string(reg.source.respondent_id.as_str())),
        ("target_start_unix_secs".into(), JsonValue::Number(reg.source.target_start_unix_secs.to_string())),
        ("quantity".into(), JsonValue::string("operating_revenue")), ("unit".into(), JsonValue::string("USD")),
        ("law_kind".into(), JsonValue::string("interval")), ("lower".into(), JsonValue::string("1")),
        ("upper".into(), JsonValue::string("10")), ("alpha".into(), JsonValue::string("0.1")),
    ]);
    let head = rig.node.ledger().head(ContextId::CellFcst);
    let reject = |reply: ServiceReply, code| {
        refused(&reply);
        assert_eq!(reply.envelope.refusal().unwrap().code(), code);
    };
    reject(call(&mut rig.node, &rig.credential, "forecast.register", args.clone()), 617);
    let mut interval = reg.source.clone();
    interval.target.as_mut().unwrap().law = fpline_service::FilingForecastLaw::Interval;
    assert_ne!(interval.source_policy_digest(), reg.source.source_policy_digest());
    rig.configure(interval.clone()).unwrap();
    let JsonValue::Object(rule) = args.get_mut("resolution_policy").unwrap() else { unreachable!() };
    rule.insert("source_policy".into(), JsonValue::string(interval.source_policy_digest().to_hex()));
    for (name, replacement, code) in [
        ("vintage", JsonValue::Null, 221),
        ("information_cutoff_unix_secs", JsonValue::Number(reg.source.target_start_unix_secs.to_string()), 208),
        ("time_policy", JsonValue::string("aa".repeat(32)), 608),
        ("source_policy", JsonValue::string(reg.source.source_policy_digest().to_hex()), 608),
    ] {
        let mut bad = args.clone();
        let JsonValue::Object(rule) = bad.get_mut("resolution_policy").unwrap() else { unreachable!() };
        rule.insert(name.into(), replacement);
        reject(call(&mut rig.node, &rig.credential, "forecast.register", bad), code);
    }
    for (name, value, code) in [
        ("target_start_unix_secs", JsonValue::Number((reg.source.target_start_unix_secs + 1).to_string()), 608),
        ("source_digests", JsonValue::Array(vec![JsonValue::string("12".repeat(32))]), 208),
        ("estimand", JsonValue::string("counterfactual"), 223),
    ] {
        let mut bad = args.clone();
        bad.insert(name.into(), value);
        reject(call(&mut rig.node, &rig.credential, "forecast.register", bad), code);
    }
    let mut late = args.clone();
    late.remove("as_of");
    reject(call(&mut rig.node, &rig.credential, "forecast.register", late), 208);
    assert_eq!(rig.node.ledger().head(ContextId::CellFcst), head);
    let result = call(&mut rig.node, &rig.credential, "forecast.register", args);
    assert_eq!(result.exit, ExitCode::Ok, "{}", result.human);
    let data = result.envelope.data();
    assert_eq!(data["representation"].as_str(), Some("interval"));
    assert_eq!(data["elicited_object"].as_str(), Some("central_interval"));
    assert_eq!(data["score_rule"].as_str(), Some("winkler"));
    assert_eq!(data["counted_eligible"], JsonValue::Bool(false));
}
