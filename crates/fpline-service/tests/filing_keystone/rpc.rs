//! Real daemon owner configuration, selector-only RPC and retained archives.
#![cfg(unix)]
use super::*;

include!("packet_fixture.rs");

fn refused(reply: &ServiceReply, code: u16) {
    assert_ne!(reply.exit, ExitCode::Ok, "{}", reply.human);
    assert_eq!(reply.envelope.refusal().unwrap().code(), code, "{}", reply.human);
}
fn hidden(reply: &ServiceReply) {
    assert_ne!(reply.exit, ExitCode::Ok, "{}", reply.human);
    for key in ["years", "provenance", "filing_inputs", "facts", "denominators", "declaration_digest", "calculation_digest", "outcome_json",
        "filing_fact_ids", "batch_digest", "cas_blake3", "found_live"] {
        assert!(!reply.envelope.data().contains_key(key), "hidden Keystone evidence disclosed {key}");
    }
}
fn packet_args(screen: &str) -> Args { BTreeMap::from([
    ("kind".into(), JsonValue::string("ratebase")), ("company_id".into(), JsonValue::string("C001060")),
    ("screen_ref".into(), JsonValue::string(screen)),
]) }

fn preview(rig: &mut Rig, request: &Args, key: Option<&str>, code: Option<u16>) {
    let heads = rig.node.ledger().all_heads();
    let roots = rig.node.cas().published_roots().clone();
    let reply = call(rig, "packet.check", request.clone(), key);
    ok(&reply);
    let data = reply.envelope.data();
    assert_eq!(data["policy_epoch"], JsonValue::unsigned(rig.fixture.disclosure.epoch()));
    assert_eq!(data["ready"], JsonValue::Bool(code.is_none()), "{data:?}");
    let actions = reply.envelope.next_actions();
    if let Some(code) = code {
        assert!(actions.is_empty());
        let expected = JsonValue::string(format!("FPLINE-REF-{code:03}"));
        assert!(array(&data["preconditions"]).iter().any(|p| p.get("code") == Some(&expected)
            && p.get("status").and_then(JsonValue::as_str) == Some("fail")), "{data:?}");
    } else {
        assert_eq!(actions.len(), 1);
        assert_eq!(actions[0].args(), request);
    }
    assert_eq!(rig.node.ledger().all_heads(), heads);
    assert_eq!(rig.node.cas().published_roots(), &roots);
}

#[test]
fn exact_draft_requires_live_authority_even_after_successful_preview() {
    let (mut rig, input, screen, expected) = registered_control();
    let packet_key = key("pkt", &screen);
    let mut request = packet_args(&screen);
    let current = call(&mut rig, "anchor.show", Args::new(), None);
    ok(&current);
    request.insert("expect_anchor".into(), current.envelope.data()["anchor_id"].clone());
    preview(&mut rig, &request, None, Some(201));
    preview(&mut rig, &request, Some(&packet_key), Some(270));
    let mut rig = permit_and_deploy(rig, &input, &expected);
    let heads = rig.node.ledger().all_heads();
    let roots = rig.node.cas().published_roots().clone();
    preview(&mut rig, &request, Some(&packet_key), None);
    for wrong in [packet_key.replace("FY2025", "FY2024"), packet_key.replace("C001060", "C001061"),
        key("pkt", "rsc_0000000000000000")] {
        preview(&mut rig, &request, Some(&wrong), Some(201));
        refused(&call(&mut rig, "packet.prepare", request.clone(), Some(&wrong)), 201);
    }
    for (name, value) in [("year", JsonValue::unsigned(2024)), ("company_id", JsonValue::string("C001061")),
        ("movement", JsonValue::string("borrowed")), ("vintage", JsonValue::string("corrected")),
        ("basis", JsonValue::string("borrowed")), ("screen_ref", JsonValue::string("rsc_0000000000000000")),
        ("as_of", current.envelope.data()["anchor_id"].clone())] {
        let mut changed = request.clone();
        changed.insert(name.into(), value);
        preview(&mut rig, &changed, Some(&packet_key), Some(201));
        refused(&call(&mut rig, "packet.prepare", changed, Some(&packet_key)), 201);
    }
    let authorized = rig.credential.clone();
    rig.credential = rig.node.sessions_mut().issue("reader", BTreeSet::from([
        ServiceRoleCap::OperatorRead, ServiceRoleCap::PublicRead,
    ]), CallerSurface::Service, "fplined", 501);
    for verb in ["packet.check", "packet.prepare"] {
        refused(&call(&mut rig, verb, request.clone(), Some(&packet_key)), 306);
    }
    rig.credential = authorized;
    preview(&mut rig, &request, Some(&packet_key), None);
    let bytes = json::encode(&JsonValue::Object(expected.clone())).unwrap();
    for grant in &mut rig.fixture.current_rights { grant.byte_objects.remove(&hash(&bytes)); }
    rig.fixture.refresh_disclosure(rig.fixture.disclosure.epoch() + 1);
    let mut rig = deploy(rig, &input);
    refused(&call(&mut rig, "packet.prepare", request.clone(), Some(&packet_key)), 270);
    preview(&mut rig, &request, Some(&packet_key), Some(270));
    let mut rig = permit_and_deploy(rig, &input, &expected);
    preview(&mut rig, &request, Some(&packet_key), None);
    rig.fixture.refresh_disclosure(rig.fixture.disclosure.epoch() + 1);
    let mut rig = deploy_with_input(rig, None);
    refused(&call(&mut rig, "packet.prepare", request.clone(), Some(&packet_key)), 561);
    preview(&mut rig, &request, Some(&packet_key), Some(561));
    assert_eq!(rig.node.ledger().all_heads(), heads);
    assert_eq!(rig.node.cas().published_roots(), &roots);
    rig.fixture.refresh_disclosure(rig.fixture.disclosure.epoch() + 1);
    let mut rig = deploy(rig, &input);
    let before = rig.node.ledger().head(ContextId::CellScr).seq;
    let first = call(&mut rig, "packet.prepare", request.clone(), Some(&packet_key));
    ok(&first);
    assert_eq!(rig.node.ledger().head(ContextId::CellScr).seq, before + 1);
    let root = Digest::parse_hex(first.envelope.data()["cas_blake3"].as_str().unwrap()).unwrap();
    assert_eq!(rig.node.cas().get_verified(root).unwrap().1, bytes);
    let heads = rig.node.ledger().all_heads();
    let roots = rig.node.cas().published_roots().clone();
    preview(&mut rig, &request, Some(&packet_key), None);
    let retry = call(&mut rig, "packet.prepare", request.clone(), Some(&packet_key));
    ok(&retry);
    assert_eq!(retry.envelope.data()["already_prepared"], JsonValue::Bool(true));
    assert_eq!(retry.envelope.data()["packet_id"], first.envelope.data()["packet_id"]);
    request.insert("title".into(), JsonValue::string("Edited internal review"));
    preview(&mut rig, &request, Some(&packet_key), Some(560));
    refused(&call(&mut rig, "packet.prepare", request, Some(&packet_key)), 560);
    assert_eq!(rig.node.ledger().all_heads(), heads);
    assert_eq!(rig.node.cas().published_roots(), &roots);
}

struct Archives {
    screen_id: String, packet_id: String, screen_key: String, packet_key: String,
    screen_root: Digest, packet_root: Digest, screen: Args, packet: Args,
}
fn archive(rig: Rig, input: &KeystoneInput, anchor: &str, computed: &ServiceReply) -> (Rig, Archives) {
    let screen_key = key("rsc", "keystone"); let expected_screen = screen_body(computed, &screen_key);
    let mut rig = permit_and_deploy(rig, input, &expected_screen);
    let registered = call(&mut rig, "ratebase.screen.register", args(anchor), Some(&screen_key)); ok(&registered);
    let screen_id = registered.envelope.data()["screen_id"].as_str().unwrap().to_owned();
    let screen_root = Digest::parse_hex(registered.envelope.data()["screen_cas_blake3"].as_str().unwrap()).unwrap();
    assert_eq!(json::parse(&rig.node.cas().get_verified(screen_root).unwrap().1).unwrap(), JsonValue::Object(expected_screen.clone()));
    let packet_key = key("pkt", &screen_id); let expected_packet = packet_body(&registered, &packet_key);
    let mut rig = permit_and_deploy(rig, input, &expected_packet);
    let packet = call(&mut rig, "packet.prepare", packet_args(&screen_id), Some(&packet_key)); ok(&packet);
    let packet_id = packet.envelope.data()["packet_id"].as_str().unwrap().to_owned();
    let packet_root = Digest::parse_hex(packet.envelope.data()["cas_blake3"].as_str().unwrap()).unwrap();
    assert_eq!(json::parse(&rig.node.cas().get_verified(packet_root).unwrap().1).unwrap(), JsonValue::Object(expected_packet.clone()));
    (rig, Archives { screen_id, packet_id, screen_key, packet_key, screen_root, packet_root,
        screen: expected_screen, packet: expected_packet })
}
fn archived_reads(rig: &mut Rig, anchor: &str, archive: &Archives) -> [ServiceReply; 4] {
    [call(rig, "ratebase.screen.register", args(anchor), Some(&archive.screen_key)),
        call(rig, "packet.prepare", packet_args(&archive.screen_id), Some(&archive.packet_key)),
        call(rig, "explain.id", BTreeMap::from([("id".into(), JsonValue::string(&archive.packet_id))]), None),
        call(rig, "explain.id", BTreeMap::from([("id".into(), JsonValue::string(&archive.screen_id))]), None)]
}

#[test]
fn owner_config_four_delivers_all_six_years_to_screen_packet_and_restart_replay() {
    let Setup { rig, input, anchor, .. } = setup(vec![csv(None, None, false)]);
    let input = input.with_decision_catalog(oil_catalog()).unwrap();
    let expected = visible(rig.compute(&input, &anchor).unwrap());
    let mut rig = deploy(rig, &input);
    let heads = rig.node.ledger().all_heads(); let roots = rig.node.cas().published_roots().clone();
    let computed = call(&mut rig, "ratebase.screen", args(&anchor), None); ok(&computed);
    assert_eq!(rig.node.ledger().all_heads(), heads); assert_eq!(rig.node.cas().published_roots(), &roots);
    let data = computed.envelope.data();
    assert_eq!(data["state"], JsonValue::string("consistent"));
    assert_eq!(data["all_within_one_percent"], JsonValue::Bool(true));
    assert_eq!(data["declaration_digest"], JsonValue::string(input.fingerprint().unwrap().to_hex()));
    for flag in ["assured", "slot_promoted", "known_answer_qualified"] { assert_eq!(data[flag], JsonValue::Bool(false)); }
    assert_eq!(array(&data["filing_inputs"]).len(), 6);
    assert_eq!(array(&data["years"]).len(), 6);
    for field in ["required_years", "complete_years", "consistent_years"] {
        assert_eq!(data["denominators"].get(field), Some(&JsonValue::unsigned(6)));
    }
    assert_eq!(data["denominators"].get("required_product_months"), Some(&JsonValue::unsigned(144)));
    assert_eq!(data["denominators"].get("observed_product_months"), Some(&JsonValue::unsigned(144)));
    for annual in array(&data["years"]) {
        assert_eq!(annual.get("required_months"), Some(&JsonValue::unsigned(12)));
        assert_eq!(annual.get("required_product_months"), Some(&JsonValue::unsigned(24)));
        assert_eq!(array(annual.get("source_rows").unwrap()).len(), 24);
        let result = annual.get("result").unwrap();
        assert_eq!(result.get("signed_relative_residual_exact"), Some(&JsonValue::string("0/1")));
        assert_eq!(array(result.get("integrated_rows").unwrap()).len(), 24);
    }
    assert_eq!(data["provenance"].get("selected_source_sha256"),
        Some(&JsonValue::string(expected.series.capture().source_sha256.to_hex())));
    let decision = data["provenance"].get("throughput_decision").unwrap();
    assert_eq!(decision.get("required_product_months"), Some(&JsonValue::unsigned(144)));
    assert_eq!(decision.get("catalog_digest"), Some(&JsonValue::string(rig.fixture.catalog.pin().digest.to_hex())));
    assert_eq!(decision.get("complete_since").unwrap().get("revision"), Some(&JsonValue::unsigned(1)));
    let captured = &array(data["provenance"].get("captures").unwrap())[0];
    assert_eq!(captured.get("committed").unwrap().get("context"), Some(&JsonValue::string("CELL-SRC")));
    let actual_refs: BTreeSet<_> = array(&data["evidence_refs"]).iter().map(|value| (
        value.get("context").unwrap().as_str().unwrap().to_owned(),
        value.get("digest").unwrap().as_str().unwrap().to_owned(),
    )).collect();
    let expected_refs: BTreeSet<_> = expected.evidence_refs.iter().map(|value|
        (value.context.as_str().to_owned(), value.digest.to_hex())).collect();
    assert_eq!(actual_refs, expected_refs);

    let (rig, archives) = archive(rig, &input, &anchor, &computed);
    assert_eq!(archives.screen["years"], data["years"]);
    assert_eq!(archives.packet["years"], data["years"]);
    assert_eq!(archives.packet["provenance"], data["provenance"]);
    for body in [&archives.screen, &archives.packet] {
        assert_eq!(array(&body["years"]).len(), 6);
        for flag in ["assured", "slot_promoted", "known_answer_qualified"] { assert_eq!(body[flag], JsonValue::Bool(false)); }
    }
    let mut rig = rig;
    rig.fixture.refresh_disclosure(rig.fixture.disclosure.epoch() + 1);
    let mut rig = deploy_with_input(rig, None);
    let live = call(&mut rig, "ratebase.screen", args(&anchor), None);
    assert_eq!(live.envelope.refusal().unwrap().code(), 270);
    let heads = rig.node.ledger().all_heads(); let roots = rig.node.cas().published_roots().clone();
    let replies = archived_reads(&mut rig, &anchor, &archives);
    for reply in &replies { ok(reply); }
    assert_eq!(replies[0].envelope.data()["already_prepared"], JsonValue::Bool(true));
    assert_eq!(replies[0].envelope.data()["screen_id"], JsonValue::string(&archives.screen_id));
    assert_eq!(replies[1].envelope.data()["already_prepared"], JsonValue::Bool(true));
    assert_eq!(replies[1].envelope.data()["status_ref"], JsonValue::string(&archives.packet_id));
    let outcome = json::parse(replies[1].envelope.data()["outcome_json"].as_str().unwrap().as_bytes()).unwrap();
    assert_eq!(outcome.get("packet_id"), Some(&JsonValue::string(&archives.packet_id)));
    assert_eq!(outcome.get("cas_blake3"), Some(&JsonValue::string(archives.packet_root.to_hex())));
    assert_eq!(replies[2].envelope.data()["filing_fact_ids"], replies[3].envelope.data()["filing_fact_ids"]);
    assert_eq!(array(&replies[3].envelope.data()["filing_fact_ids"]).len(), 6);
    for id in [&archives.screen_id, &archives.packet_id] {
        let before_commit = call(&mut rig, "explain.id", BTreeMap::from([
            ("id".into(), JsonValue::string(id)), ("as_of".into(), JsonValue::string(&anchor)),
        ]), None);
        refused(&before_commit, 201); hidden(&before_commit);
        assert_eq!(before_commit.envelope.anchor(), Some(anchor.as_str()));
    }
    assert_eq!(rig.node.ledger().all_heads(), heads); assert_eq!(rig.node.cas().published_roots(), &roots);
}

#[test]
fn missing_2020_product_cannot_disappear_when_the_display_year_is_complete() {
    let Setup { rig, input, anchor, .. } = setup(vec![csv(Some((2020, 2, Product::Light)), None, false)]);
    let mut rig = deploy(rig, &input);
    let reply = call(&mut rig, "ratebase.screen", args(&anchor), None); refused(&reply, 270);
    let data = reply.envelope.data();
    assert_eq!(data["state"], JsonValue::string("refused"));
    assert_eq!(data["all_within_one_percent"], JsonValue::Bool(false));
    assert_eq!(array(&data["years"]).len(), 6);
    assert_eq!(data["denominators"].get("required_product_months"), Some(&JsonValue::unsigned(144)));
    assert_eq!(data["denominators"].get("missing_product_months"), Some(&JsonValue::unsigned(1)));
    assert_eq!(data["denominators"].get("complete_years"), Some(&JsonValue::unsigned(5)));
    let missing = &array(&data["years"])[0]; let complete = &array(&data["years"])[5];
    assert_eq!(missing.get("year"), Some(&JsonValue::unsigned(2020)));
    assert_eq!(missing.get("observed_product_months"), Some(&JsonValue::unsigned(23)));
    assert_eq!(missing.get("result").unwrap().get("refusal_code"), Some(&JsonValue::unsigned(270)));
    assert_eq!(complete.get("result").unwrap().get("within_one_percent"), Some(&JsonValue::Bool(true)));
    let heads = rig.node.ledger().all_heads(); let roots = rig.node.cas().published_roots().clone();
    let screen_key = key("rsc", "keystone");
    let mut rig = permit_and_deploy(rig, &input, &screen_body(&reply, &screen_key));
    let refused_write = call(&mut rig, "ratebase.screen.register", args(&anchor), Some(&screen_key)); refused(&refused_write, 270);
    assert_eq!(refused_write.envelope.data()["years"], data["years"]);
    assert!(!refused_write.envelope.data().contains_key("screen_id"));
    assert_eq!(rig.node.ledger().all_heads(), heads); assert_eq!(rig.node.cas().published_roots(), &roots);
}

#[test]
fn caller_operands_and_physical_claims_cannot_bypass_source_reconciliation() {
    let Setup { rig, input, anchor, .. } = setup(vec![csv(None, None, false)]);
    let mut rig = deploy(rig, &input);
    let heads = rig.node.ledger().all_heads(); let roots = rig.node.cas().published_roots().clone();
    for field in ["filed_barrels", "cer_flows", "source_sha256", "receipt_digest"] {
        let mut supplied = args(&anchor); supplied.insert(field.into(), JsonValue::string("365"));
        let reply = call(&mut rig, "ratebase.screen", supplied, None); refused(&reply, 201); hidden(&reply);
    }
    let mut implicit = args(&anchor); implicit.remove("vintage");
    refused(&call(&mut rig, "ratebase.screen", implicit, None), 221);
    let mut physical = args(&anchor); physical.insert("purpose".into(), JsonValue::string("measurement-quality"));
    refused(&call(&mut rig, "ratebase.screen", physical, None), 104);
    assert_eq!(rig.node.ledger().all_heads(), heads); assert_eq!(rig.node.cas().published_roots(), &roots);
}

#[test]
fn revoked_cer_source_hides_old_archives_before_their_cas_bytes_are_read() {
    for revoke_text in [true, false] {
        let csv = csv(None, None, false); let source = sha(&csv);
        let Setup { rig, input, anchor, .. } = setup(vec![csv]);
        let mut rig = deploy(rig, &input);
        let computed = call(&mut rig, "ratebase.screen", args(&anchor), None); ok(&computed);
        let (mut rig, archives) = archive(rig, &input, &anchor, &computed);
        for reply in archived_reads(&mut rig, &anchor, &archives) { ok(&reply); }
        let previous_credential = rig.credential.clone(); let mut removed = 0;
        for grant in &mut rig.fixture.current_rights {
            if grant.source.source.as_bytes() == source.as_bytes() {
                removed += usize::from(if revoke_text { grant.forms.remove(&DisclosureForm::FreeText) }
                    else { grant.fields.remove(&id("cer.oil.series")) });
            }
        }
        assert!(removed > 0); rig.fixture.refresh_disclosure(rig.fixture.disclosure.epoch() + 1);
        let mut rig = deploy(rig, &input);
        assert!(rig.node.sessions().authenticate(&previous_credential, 501, "fplined").is_err());
        let heads = rig.node.ledger().all_heads(); let roots = rig.node.cas().published_roots().clone();
        hidden(&call(&mut rig, "ratebase.screen", args(&anchor), None));
        let before = archived_reads(&mut rig, &anchor, &archives);
        for reply in &before { hidden(reply); }
        let mut original = BTreeMap::new();
        for root in [archives.screen_root, archives.packet_root] {
            let (manifest, _) = rig.node.cas().get_verified(root).unwrap();
            let path = rig.node.cas().chunk_path(manifest.chunks[0].digest);
            original.entry(path.clone()).or_insert_with(|| std::fs::read(path).unwrap());
        }
        for (path, bytes) in &original { let mut damaged = bytes.clone(); damaged[0] ^= 1; std::fs::write(path, damaged).unwrap(); }
        assert!(rig.node.cas().get_verified(archives.screen_root).is_err());
        assert!(rig.node.cas().get_verified(archives.packet_root).is_err());
        let after = archived_reads(&mut rig, &anchor, &archives);
        for (before, after) in before.iter().zip(&after) {
            hidden(after); assert_eq!(before.envelope.refusal().unwrap().code(), after.envelope.refusal().unwrap().code());
            assert_eq!(before.envelope.data(), after.envelope.data());
        }
        for (path, bytes) in original { std::fs::write(path, bytes).unwrap(); }
        let mut rig = deploy(rig, &input);
        for reply in archived_reads(&mut rig, &anchor, &archives) { hidden(&reply); }
        assert_eq!(rig.node.ledger().all_heads(), heads); assert_eq!(rig.node.cas().published_roots(), &roots);
    }
}

#[path = "known_answer.rs"]
mod known_answer;
