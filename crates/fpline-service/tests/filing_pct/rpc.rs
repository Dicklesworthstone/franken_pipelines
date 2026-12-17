use super::*;
use fpline_envelope::{ExitCode, JsonValue, json};
use fpline_service::{FilingReadConfig, FilingReader, ServiceReply, ServiceRequest};

type Args = BTreeMap<String, JsonValue>;

fn configure(setup: &mut Setup, declaration: bool) {
    let config = FilingReadConfig::new(registry(), setup.rig.fixture.disclosure.clone(), BTreeMap::from([(
        id("reader"), FilingReader { scope: setup.scope.clone(), purpose: id("analysis"), usage: setup.rig.fixture.usage.clone() },
    )])).unwrap().with_pct_inputs(if declaration { vec![setup.input.clone()] } else { vec![] }).unwrap();
    setup.rig.node.configure_filing_reads(config).unwrap();
}
fn args(anchor: &str) -> Args { BTreeMap::from([
    ("recipe".into(), JsonValue::string("pct")), ("company_id".into(), JsonValue::string("C001060")),
    ("year".into(), JsonValue::unsigned(2026)), ("movement".into(), JsonValue::string("synthetic-pct-movement")),
    ("as_of".into(), JsonValue::string(anchor)), ("vintage".into(), JsonValue::string("latest-at-cut")),
]) }
fn call(setup: &mut Setup, verb: &str, args: Args, key: Option<&str>) -> ServiceReply {
    setup.rig.node.dispatch(ServiceRequest { credential: setup.rig.credential.clone(), peer_uid: 501,
        audience: "fplined".into(), verb: verb.into(), args, idempotency_key: key.map(str::to_owned) })
}
fn ok(reply: &ServiceReply) { assert_eq!(reply.exit, ExitCode::Ok, "{}", reply.human); assert!(reply.envelope.refusal().is_none()); }
fn refused(reply: &ServiceReply, code: u16) {
    assert_ne!(reply.exit, ExitCode::Ok, "{}", reply.human);
    assert_eq!(reply.envelope.refusal().unwrap().code(), code, "{}", reply.human);
}
fn hidden(reply: &ServiceReply) {
    assert_ne!(reply.exit, ExitCode::Ok, "{}", reply.human);
    for name in ["legal_inputs", "rate_tokens", "filing_inputs", "gap_pp_exact", "rate_change_pct_exact",
        "cos_change_pct_exact", "calculation_digest", "outcome_json", "cas_blake3", "screen_cas_blake3", "found_live"] {
        assert!(!reply.envelope.data().contains_key(name), "hidden PCT archive exposed {name}");
    }
}
fn assert_diff_visibility(setup: &mut Setup, from: &str, screen: &str, visible: bool) {
    let reply = call(setup, "anchor.diff", BTreeMap::from([
        ("from".into(), JsonValue::string(from)), ("kind".into(), JsonValue::string("screen.ratebase")),
        ("subject".into(), JsonValue::string(screen)), ("limit".into(), JsonValue::unsigned(1)),
    ]), None);
    ok(&reply);
    let data = reply.envelope.data();
    let JsonValue::Array(entries) = &data["entries"] else { panic!("missing PCT screen diff entries") };
    assert_eq!(entries.len(), usize::from(visible));
    assert_eq!(data["complete"], JsonValue::Bool(true));
    assert_eq!(data["next_cursor"], JsonValue::Null);
    assert_eq!(data["seen_delta_count"], JsonValue::unsigned(usize::from(visible) as u64));
    if visible { assert_eq!(entries[0].get("subject"), Some(&JsonValue::string(screen))); }
    else { assert!(data["counts"].get("screen.ratebase").is_none()); }
}
fn archive_body(reply: &ServiceReply, key: &str) -> Args {
    let mut body = reply.envelope.data().clone();
    for name in ["untrusted", "disclosure_policy_epoch", "disclosure_policy_digest"] { body.remove(name); }
    body.insert("report_year".into(), body["year"].clone());
    body.insert("cut_anchor_id".into(), body["input_anchor"].clone());
    body.insert("cut_anchor_digest".into(), body["input_anchor_digest"].clone());
    let world = world().to_string(); let scoped = format!("{}:{world}:6:reader:{key}", world.len());
    body.insert("write_key_digest".into(), JsonValue::string(hash(scoped.as_bytes()).to_hex())); body
}

#[test]
fn rpc_uses_installed_sources_and_rejects_caller_operands_and_authority_flags() {
    let mut setup = setup(100, 105, 100, 120, EtariffRateUnit::CentsPerBarrel); configure(&mut setup, true);
    let request = args(&setup.anchor);
    let heads = setup.rig.node.ledger().all_heads(); let roots = setup.rig.node.cas().published_roots().clone();
    let computed = call(&mut setup, "ratebase.screen", request.clone(), None); ok(&computed);
    let data = computed.envelope.data();
    assert_eq!(data["source_evidence_schema"], JsonValue::string("fpline.pct-source/1"));
    assert_eq!(data["cell_fil_seq"], JsonValue::unsigned(3)); assert_eq!(data["cell_reg_seq"], JsonValue::unsigned(2));
    assert_eq!(data["gap_pp_exact"], JsonValue::string("-15/1"));
    assert_eq!(data["disposition"], JsonValue::string("below_threshold"));
    for flag in ["assured", "slot_promoted", "known_answer_qualified"] { assert_eq!(data[flag], JsonValue::Bool(false)); }
    assert_eq!(data["docket_outcome"], JsonValue::string("not_assessed"));
    assert_eq!(data["index_applicability"], JsonValue::string("not_assessed"));
    for name in ["prior_rate", "proposed_rate", "earlier_cos", "later_cos", "legal_status", "source_verified", "qualified"] {
        let mut forged = request.clone(); forged.insert(name.into(), JsonValue::string("1"));
        refused(&call(&mut setup, "ratebase.screen", forged, None), 201);
    }
    let mut unversioned = request; unversioned.remove("vintage");
    refused(&call(&mut setup, "ratebase.screen", unversioned, None), 221);
    assert_eq!(setup.rig.node.ledger().all_heads(), heads); assert_eq!(setup.rig.node.cas().published_roots(), &roots);
}

#[test]
fn rpc_completeness_preserves_exact_tie_in_the_refusal_payload() {
    let mut setup = setup(100, 110, 100, 100, EtariffRateUnit::CentsPerBarrel); configure(&mut setup, true);
    let mut request = args(&setup.anchor);
    let computed = call(&mut setup, "ratebase.screen", request.clone(), None); ok(&computed);
    assert_eq!(computed.envelope.data()["disposition"], JsonValue::string("undecidable"));
    let heads = setup.rig.node.ledger().all_heads();
    let roots = setup.rig.node.cas().published_roots().clone();
    let JsonValue::Array(inputs) = &computed.envelope.data()["filing_inputs"] else { panic!("missing filing inputs") };
    let fact = inputs[0].get("fact_id").unwrap();
    let mut question = Args::from([
        ("question_id".into(), JsonValue::string("Q-REGR-01")), ("fact_id".into(), fact.clone()),
        ("company_id".into(), request["company_id"].clone()), ("movement".into(), request["movement"].clone()),
        ("index_year".into(), request["year"].clone()), ("as_of".into(), request["as_of"].clone()),
    ]);
    let answer = call(&mut setup, "question.run", question.clone(), None); ok(&answer);
    let JsonValue::Array(steps) = &answer.envelope.data()["steps"] else { panic!("missing question trace") };
    assert_eq!(steps.len(), 3);
    for (step, verb) in steps.iter().zip(["ratebase.screen", "filing.get", "survey.provenance.show"]) {
        assert_eq!(step.get("verb"), Some(&JsonValue::string(verb)));
        assert_eq!(step.get("envelope").unwrap().get("anchor"), Some(&request["as_of"]));
    }
    let evidence = |i: usize| steps[i].get("envelope").unwrap().get("data").unwrap();
    assert_eq!(evidence(0).get("gap_pp_exact"), Some(&JsonValue::string("10/1")));
    assert_eq!(evidence(0).get("disposition"), Some(&JsonValue::string("undecidable")));
    for field in ["fact_id", "source_sha256", "locator", "filing_id"] {
        assert_eq!(evidence(1).get(field), Some(inputs[0].get(field).unwrap()));
    }
    assert_eq!(evidence(2).get("raw_sha256"), Some(inputs[0].get("source_sha256").unwrap()));
    assert_eq!(evidence(2).get("fact_id"), Some(fact));
    assert_eq!(evidence(2).get("provenance_verified"), Some(&JsonValue::Bool(true)));
    question.insert("fact_id".into(), JsonValue::string(format!("ff_{}", "0".repeat(64))));
    let unrelated = call(&mut setup, "question.run", question, None); refused(&unrelated, 201);
    assert!(!unrelated.envelope.data().contains_key("steps"));
    assert_eq!(setup.rig.node.ledger().all_heads(), heads);
    assert_eq!(setup.rig.node.cas().published_roots(), &roots);
    request.insert("require_complete".into(), JsonValue::Bool(true));
    let refused_reply = call(&mut setup, "ratebase.screen", request, None); refused(&refused_reply, 270);
    assert_eq!(refused_reply.envelope.data()["gap_pp_exact"], JsonValue::string("10/1"));
    assert_eq!(refused_reply.envelope.data()["reasons"], computed.envelope.data()["reasons"]);
}

#[test]
fn source_pct_archives_require_exact_body_grants_and_replay_the_original_declaration() {
    let mut setup = setup(100, 105, 100, 120, EtariffRateUnit::CentsPerBarrel); configure(&mut setup, true);
    let from = setup.anchor.clone();
    let request = args(&setup.anchor);
    let computed = call(&mut setup, "ratebase.screen", request.clone(), None); ok(&computed);
    let key = format!("fpline1:{}:rsc:C001060:pct:FY2026:g0", world());
    let body = archive_body(&computed, &key);
    let body_bytes = json::encode(&JsonValue::Object(body.clone())).unwrap(); let digest = hash(&body_bytes);
    let heads = setup.rig.node.ledger().all_heads(); let roots = setup.rig.node.cas().published_roots().clone();
    hidden(&call(&mut setup, "ratebase.screen.register", request.clone(), Some(&key)));
    assert_eq!(setup.rig.node.ledger().all_heads(), heads); assert_eq!(setup.rig.node.cas().published_roots(), &roots);
    for grant in &mut setup.rig.fixture.current_rights { grant.byte_objects.insert(digest); }
    setup.rig.fixture.refresh_disclosure(setup.rig.fixture.disclosure.epoch() + 1); configure(&mut setup, true);
    let registered = call(&mut setup, "ratebase.screen.register", request.clone(), Some(&key)); ok(&registered);
    let screen = registered.envelope.data()["screen_id"].as_str().unwrap().to_owned();
    let root = Digest::parse_hex(registered.envelope.data()["screen_cas_blake3"].as_str().unwrap()).unwrap();
    assert_eq!(setup.rig.node.cas().get_verified(root).unwrap().1, body_bytes);
    assert_eq!(registered.envelope.data()["already_prepared"], JsonValue::Bool(false));
    assert_diff_visibility(&mut setup, &from, &screen, true);
    let heads = setup.rig.node.ledger().all_heads(); let roots = setup.rig.node.cas().published_roots().clone();
    let packet_key = format!("fpline1:{}:pkt:C001060:{screen}:FY2026:g0", world());
    let packet = BTreeMap::from([
        ("kind".into(), JsonValue::string("ratebase")), ("company_id".into(), JsonValue::string("C001060")),
        ("screen_ref".into(), JsonValue::string(&screen)),
    ]);
    let check = call(&mut setup, "packet.check", packet.clone(), Some(&packet_key));
    ok(&check);
    assert_eq!(check.envelope.data()["ready"], JsonValue::Bool(false));
    assert!(check.envelope.next_actions().is_empty());
    assert!(matches!(&check.envelope.data()["preconditions"], JsonValue::Array(guards)
        if guards.iter().any(|p| p.get("guard").and_then(JsonValue::as_str) == Some("G-BASIS")
            && p.get("code").and_then(JsonValue::as_str) == Some("FPLINE-REF-272"))));
    refused(&call(&mut setup, "packet.prepare", packet, Some(&packet_key)), 272);
    assert_eq!(setup.rig.node.ledger().all_heads(), heads);
    assert_eq!(setup.rig.node.cas().published_roots(), &roots);
    let replay = call(&mut setup, "ratebase.screen.register", request.clone(), Some(&key)); ok(&replay);
    assert_eq!(replay.envelope.data()["already_prepared"], JsonValue::Bool(true));
    assert_eq!(replay.envelope.data()["screen_id"], JsonValue::string(&screen));
    // Restart with no current PCT declaration. The immutable screen must use
    // its retained source declaration and the original pair of authority cuts.
    setup = setup.reopen(); configure(&mut setup, false);
    let replay = call(&mut setup, "ratebase.screen.register", request.clone(), Some(&key)); ok(&replay);
    assert_eq!(replay.envelope.data()["screen_id"], JsonValue::string(&screen));
    assert_eq!(replay.envelope.data()["gap_pp_exact"], JsonValue::string("-15/1"));
    let explain_args = BTreeMap::from([("id".into(), JsonValue::string(&screen))]);
    let explanation = call(&mut setup, "explain.id", explain_args.clone(), None); ok(&explanation);
    assert_diff_visibility(&mut setup, &from, &screen, true);
    assert_eq!(setup.rig.node.ledger().all_heads(), heads); assert_eq!(setup.rig.node.cas().published_roots(), &roots);
    let source = setup.input.spec.proposed_rate.as_ref().unwrap().sources.values().next().unwrap().source;
    for grant in &mut setup.rig.fixture.current_rights {
        if grant.source.source.as_bytes() == source.as_bytes() { grant.forms.remove(&DisclosureForm::FreeText); }
    }
    setup.rig.fixture.refresh_disclosure(setup.rig.fixture.disclosure.epoch() + 1); configure(&mut setup, false);
    assert_diff_visibility(&mut setup, &from, &screen, false);
    hidden(&call(&mut setup, "ratebase.screen.register", request.clone(), Some(&key)));
    let path = setup.rig.node.cas().root_path(root); std::fs::rename(&path, path.with_extension("withheld")).unwrap();
    assert!(setup.rig.node.cas().get_verified(root).is_err());
    assert_diff_visibility(&mut setup, &from, &screen, false);
    hidden(&call(&mut setup, "ratebase.screen.register", request, Some(&key)));
    hidden(&call(&mut setup, "explain.id", explain_args, None));
    assert_eq!(setup.rig.node.ledger().all_heads(), heads); assert_eq!(setup.rig.node.cas().published_roots(), &roots);
}
