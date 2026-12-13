use super::*;
use fpline_envelope::{ExitCode, JsonValue, json};
use fpline_service::{FilingReadConfig, FilingReader, ServiceReply, ServiceRequest,
    filing_config::FilingDeploymentConfig};
#[path = "../filing_config_common/mod.rs"] mod owner_config;

type Args = BTreeMap<String, JsonValue>;

fn configure(setup: &mut Setup, declaration: bool) {
    let config = FilingReadConfig::new(registry(), setup.rig.fixture.disclosure.clone(), BTreeMap::from([(
        id("reader"), FilingReader { scope: setup.scope.clone(), purpose: id("analysis"), usage: setup.rig.fixture.usage.clone() },
    )])).unwrap().with_ceiling_inputs(if declaration { vec![setup.input.clone()] } else { vec![] }).unwrap();
    setup.rig.node.configure_filing_reads(config).unwrap();
}
fn args(setup: &Setup) -> Args { BTreeMap::from([
    ("recipe".into(), JsonValue::string("ceiling")), ("company_id".into(), JsonValue::string("C001060")),
    ("movement".into(), JsonValue::string(setup.input.spec.id.as_str())),
    ("index_year".into(), JsonValue::unsigned(2025)), ("year".into(), JsonValue::unsigned(2025)),
    ("as_of".into(), JsonValue::string(&setup.anchor)), ("vintage".into(), JsonValue::string("latest-at-cut")),
]) }
fn tariff_args(setup: &Setup) -> Args {
    let mut request = args(setup); request.remove("recipe"); request.remove("year"); request
}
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
    for key in ["legal_inputs", "notice", "clauses", "rate_tokens", "basis_rows", "ceiling", "prior_ceiling",
        "calculation_digest", "outcome_json", "cas_blake3", "screen_cas_blake3", "found_live"] {
        assert!(!reply.envelope.data().contains_key(key), "hidden ceiling source archive exposed {key}");
    }
    if let Some(untrusted) = reply.envelope.data().get("untrusted") { assert_eq!(untrusted, &JsonValue::Array(vec![])); }
}
fn assert_quarantine(setup: &Setup, reply: &ServiceReply) {
    let resolved = setup.selected();
    let lane = if resolved.restrictions.label.is_public() { "public".to_owned() }
        else { format!("label.{}", resolved.restrictions.label.digest()) };
    let mut expected = resolved.clauses.iter().map(|clause| (
        clause.fact.to_string(), clause.text.clone(), clause.text_sha256.to_hex(),
    )).collect::<Vec<_>>();
    expected.extend(resolved.notice.as_ref().unwrap().terms.iter().map(|term| (
        format!("{}:{}..{}", term.span.source.to_hex(), term.span.start, term.span.end),
        term.text.clone(), term.text_sha256.to_hex(),
    )));
    let JsonValue::Array(untrusted) = &reply.envelope.data()["untrusted"] else { panic!("standard source-text quarantine required") };
    assert_eq!(untrusted.len(), expected.len());
    for (source_ref, text, digest) in expected {
        let source = untrusted.iter().find(|source| source.get("source_ref") == Some(&JsonValue::string(&source_ref))).unwrap();
        let JsonValue::Object(fields) = source else { panic!("quarantined source text object required") };
        assert_eq!(fields.len(), 4); assert_eq!(fields["text"], JsonValue::string(&text));
        assert_eq!(fields["sha256"], JsonValue::string(digest)); assert_eq!(fields["lane"], JsonValue::string(&lane));
    }
    let JsonValue::Array(clauses) = &reply.envelope.data()["clauses"] else { panic!("typed clause provenance required") };
    let JsonValue::Array(terms) = reply.envelope.data()["notice"].get("terms").unwrap() else { panic!("typed notice provenance required") };
    for source in clauses.iter().chain(terms) {
        assert!(source.get("text").is_none()); assert!(source.get("untrusted_source_text").is_none());
    }
}
fn archive_body(reply: &ServiceReply, key: &str) -> Args {
    let mut body = reply.envelope.data().clone();
    for name in ["disclosure_policy_epoch", "disclosure_policy_digest"] { body.remove(name); }
    body.insert("report_year".into(), body["year"].clone());
    body.insert("cut_anchor_id".into(), body["input_anchor"].clone());
    body.insert("cut_anchor_digest".into(), body["input_anchor_digest"].clone());
    let world = world().to_string(); let scoped = format!("{}:{world}:6:reader:{key}", world.len());
    body.insert("write_key_digest".into(), JsonValue::string(hash(scoped.as_bytes()).to_hex())); body
}
fn assert_diff_visibility(setup: &mut Setup, from: &str, screen: &str, visible: bool) {
    let reply = call(setup, "anchor.diff", BTreeMap::from([
        ("from".into(), JsonValue::string(from)), ("kind".into(), JsonValue::string("screen.ratebase")),
        ("subject".into(), JsonValue::string(screen)), ("limit".into(), JsonValue::unsigned(1)),
    ]), None);
    ok(&reply);
    let JsonValue::Array(entries) = &reply.envelope.data()["entries"] else { panic!("bounded source screen diff required") };
    assert_eq!(entries.len(), usize::from(visible));
    assert_eq!(reply.envelope.data()["complete"], JsonValue::Bool(true));
    assert_eq!(reply.envelope.data()["next_cursor"], JsonValue::Null);
    assert_eq!(reply.envelope.data()["seen_delta_count"], JsonValue::unsigned(usize::from(visible) as u64));
    if visible { assert_eq!(entries[0].get("subject"), Some(&JsonValue::string(screen))); }
    else { assert!(reply.envelope.data()["counts"].get("screen.ratebase").is_none()); }
}
pub(super) fn deployment(setup: &Setup, inputs: Vec<CeilingInput>) -> JsonValue {
    let fixture = &setup.rig.fixture;
    let mut value = owner_config::bundle(&world(), fixture.disclosure.epoch(), &Label::public(),
        &fixture.entitlements, &fixture.current_rights, &setup.scope, &fixture.usage);
    let bases = format!("{}\n[[bases]]\nid = \"BASE-CEILING-BBL-GSV60\"\nkind = \"liquid\"\nliquid_basis = \"gsv_60f\"\nsource = {{ reference = \"BASE-SYNTHETIC-CEILING\", locator = \"fixture:ceiling-barrel\", digest = {{ algorithm = \"blake3\", hex = \"{}\" }}, origin = \"synthetic\" }}\n",
        include_str!("../../../../fixtures/golden/registry/bases/input.toml"), hash(b"fixture:ceiling-barrel"));
    *owner_config::path(&mut value, &["registry", "bases_toml"]) = JsonValue::string(bases);
    let JsonValue::Array(bindings) = owner_config::path(&mut value, &["registry", "bindings"]) else { unreachable!() };
    bindings.push(owner_config::object([("basis", JsonValue::string("BASE-CEILING-BBL-GSV60")), ("unit", JsonValue::string("bbl"))]));
    let fields = owner_config::map(&mut value);
    fields.insert("schema".into(), JsonValue::string("fpline.filing-deployment/8"));
    for key in ["return_mappings", "cross_schedule_inputs", "keystone_inputs", "pct_inputs", "page520_panels", "rev_cos_inputs"] {
        fields.insert(key.into(), JsonValue::Array(vec![]));
    }
    fields.insert("ceiling_inputs".into(), JsonValue::Array(inputs.iter().map(|input|
        json::parse(&encode_ceiling_input(input).unwrap()).unwrap()).collect())); value
}

#[test]
fn dated_movement_review_uses_the_ceiling_evidence_and_never_replaces_the_basis() {
    let mut setup = setup(Case::default()); configure(&mut setup, true);
    let mut request = args(&setup);
    let base = call(&mut setup, "ratebase.screen", request.clone(), None); ok(&base);
    request.insert("recipe".into(), JsonValue::string("basis_review"));
    let reply = call(&mut setup, "ratebase.screen", request.clone(), None); ok(&reply);
    assert_quarantine(&setup, &reply);
    let data = reply.envelope.data();
    assert_eq!(data["source_recipe"], JsonValue::string("ceiling"));
    assert_eq!(data["classifier_qualified"], JsonValue::Bool(false));
    for key in ["basis", "basis_rows", "ceiling", "source_calculation_digest", "input_anchor_digest"] {
        assert_eq!(data[key], base.envelope.data()[key]);
    }
    let JsonValue::Array(bases) = &data["basis_rows"] else { panic!() };
    let JsonValue::Array(rows) = &data["basis_reviews"] else { panic!() };
    assert!(!rows.is_empty());
    assert_eq!(rows.len(), bases.len());
    for (row, basis) in rows.iter().zip(bases) {
        assert_eq!(row.get("id"), basis.get("id"));
        assert_eq!(row.get("owner_fingerprint"), basis.get("handoff").unwrap().get("fingerprint"));
    }
    request.insert("movement".into(), JsonValue::string("another-movement"));
    let unavailable = call(&mut setup, "ratebase.screen", request, None);
    hidden(&unavailable);
    assert!(!unavailable.envelope.data().contains_key("basis_reviews"));
}

#[test]
fn installed_movement_sources_drive_both_routes_and_keep_text_and_authority_claims_bounded() {
    let mut setup = setup(Case::default()); configure(&mut setup, true);
    let request = args(&setup);
    let heads = setup.rig.node.ledger().all_heads(); let roots = setup.rig.node.cas().published_roots().clone();
    let computed = call(&mut setup, "ratebase.screen", request.clone(), None); ok(&computed); assert_quarantine(&setup, &computed);
    let tariff_request = tariff_args(&setup);
    let tariff = call(&mut setup, "tariff.ceiling", tariff_request.clone(), None); ok(&tariff);
    let data = computed.envelope.data(); assert_eq!(tariff.envelope.data(), data);
    assert_eq!(data["source_evidence_schema"], JsonValue::string("fpline.ceiling-source/1"));
    assert_eq!(data["cell_fil_seq"], JsonValue::unsigned(1)); assert_eq!(data["cell_reg_seq"], JsonValue::unsigned(6));
    assert_eq!(data["prior_ceiling"].get("units"), Some(&JsonValue::string("13906")));
    assert_eq!(data["prior_filed_rate"].get("units"), Some(&JsonValue::string("3200")));
    assert_eq!(data["ceiling"].get("single").unwrap().get("units"), Some(&JsonValue::string("14184")));
    assert_eq!(data["notice"].get("published_millionths"), Some(&JsonValue::string("1019976")));
    assert_eq!(data["notice"].get("computed_millionths"), Some(&JsonValue::string("1019976")));
    assert_eq!(data["status"], JsonValue::string("screen-only")); assert_eq!(data["visibility"], JsonValue::string("internal"));
    for flag in ["assured", "slot_promoted", "known_answer_qualified", "classifier_qualified"] {
        assert_eq!(data[flag], JsonValue::Bool(false));
    }
    for flag in ["docket_outcome", "charge_authority", "pct_status"] { assert_eq!(data[flag], JsonValue::string("not_assessed")); }
    for (verb, base) in [("ratebase.screen", request.clone()), ("tariff.ceiling", tariff_request)] {
        for name in ["prior_units", "prior_rate", "proposed_rate", "multiplier_millionths", "basis",
            "legal_status", "source_ref", "source_verified", "qualified", "assured", "untrusted"] {
            let mut forged = base.clone(); forged.insert(name.into(), JsonValue::string("1"));
            refused(&call(&mut setup, verb, forged, None), 201);
        }
        for field in ["movement", "index_year"] {
            let mut missing = base.clone(); missing.remove(field);
            if field == "index_year" { missing.remove("year"); }
            refused(&call(&mut setup, verb, missing, None), 201);
        }
        let mut invalid_bool = base; invalid_bool.insert("require_rules".into(), JsonValue::string("false"));
        refused(&call(&mut setup, verb, invalid_bool, None), 201);
    }
    let mut wrong_year = request.clone(); wrong_year.insert("year".into(), JsonValue::unsigned(2024));
    refused(&call(&mut setup, "ratebase.screen", wrong_year, None), 201);
    let mut wrong_cid = request.clone(); wrong_cid.insert("company_id".into(), JsonValue::string("C001061"));
    refused(&call(&mut setup, "ratebase.screen", wrong_cid, None), 272);
    let mut year_alias = request.clone(); year_alias.remove("index_year");
    ok(&call(&mut setup, "ratebase.screen", year_alias, None));
    let mut index_only = request; index_only.remove("year");
    ok(&call(&mut setup, "ratebase.screen", index_only, None));
    assert_eq!(setup.rig.node.ledger().all_heads(), heads); assert_eq!(setup.rig.node.cas().published_roots(), &roots);
}

#[test]
fn strict_tariff_defaults_and_optional_screen_rules_preserve_breach_and_missed_decrease_evidence() {
    for (case, code, state) in [
        (Case { prior_ceiling: 10_000, prior_rate: 10_000, proposed: Some(12_000),
            recent: "110.000000", published: "1.100000" }, 706, "above_ceiling"),
        (Case { prior_ceiling: 10_000, prior_rate: 10_000, proposed: None,
            recent: "90.000000", published: "0.900000" }, 707, "above_ceiling"),
    ] {
        let mut setup = setup(case); configure(&mut setup, true);
        let request = args(&setup); let tariff_request = tariff_args(&setup);
        let heads = setup.rig.node.ledger().all_heads(); let roots = setup.rig.node.cas().published_roots().clone();
        let screen = call(&mut setup, "ratebase.screen", request.clone(), None); ok(&screen);
        assert_eq!(screen.envelope.data()["comparison"], JsonValue::string(state));
        let tariff = call(&mut setup, "tariff.ceiling", tariff_request.clone(), None); refused(&tariff, code);
        let mut question = tariff_request.clone();
        question.remove("vintage");
        question.insert("question_id".into(), JsonValue::string("Q-RATES-02"));
        let result = call(&mut setup, "question.run", question, None);
        ok(&result);
        let data = result.envelope.data();
        assert_eq!(data["answered_by_expected_refusal"], JsonValue::Bool(true));
        assert_eq!(data["next_action"], JsonValue::Null);
        let JsonValue::Array(steps) = &data["steps"] else { panic!("missing ceiling step") };
        assert_eq!(steps.len(), 1);
        assert_eq!(steps[0].get("envelope"), Some(&tariff.envelope.to_value().unwrap()));
        let mut strict = request; strict.insert("require_rules".into(), JsonValue::Bool(true));
        let screen_refusal = call(&mut setup, "ratebase.screen", strict, None); refused(&screen_refusal, code);
        let mut diagnostic = tariff_request; diagnostic.insert("require_rules".into(), JsonValue::Bool(false));
        let tariff_screen = call(&mut setup, "tariff.ceiling", diagnostic, None); ok(&tariff_screen);
        for reply in [&tariff, &screen_refusal, &tariff_screen] {
            for field in ["ceiling", "comparison", "change", "decrease", "rule_check", "notice", "legal_inputs",
                "rate_tokens", "basis_rows", "calculation_digest", "untrusted"] {
                assert_eq!(reply.envelope.data()[field], screen.envelope.data()[field], "rule disposition lost {field}");
            }
        }
        assert_eq!(screen.envelope.data()["rule_check"].get("refusal_code"), Some(&JsonValue::unsigned(u64::from(code))));
        assert_eq!(setup.rig.node.ledger().all_heads(), heads); assert_eq!(setup.rig.node.cas().published_roots(), &roots);
    }
}

#[test]
fn owner_schema_eight_restores_sources_and_persists_the_complete_declaration_authority_fence() {
    let mut setup = setup(Case::default());
    let original = deployment(&setup, vec![setup.input.clone()]);
    let parse = |value: &JsonValue| FilingDeploymentConfig::parse(&json::encode(value).unwrap()).unwrap();
    let parsed = parse(&original); assert_eq!(parsed.world(), &world());
    assert_eq!(parsed.policy_digest(), setup.rig.fixture.disclosure.digest());
    setup.rig.node.configure_filing_reads(parsed.into_read_config()).unwrap();
    let request = args(&setup); let computed = call(&mut setup, "ratebase.screen", request, None); ok(&computed);
    assert_eq!(computed.envelope.data()["ceiling"].get("single").unwrap().get("units"), Some(&JsonValue::string("14184")));
    let duplicate = deployment(&setup, vec![setup.input.clone(), setup.input.clone()]);
    assert!(FilingDeploymentConfig::parse(&json::encode(&duplicate).unwrap()).is_err());
    let mut downgraded = original.clone();
    owner_config::map(&mut downgraded).insert("schema".into(), JsonValue::string("fpline.filing-deployment/7"));
    assert!(FilingDeploymentConfig::parse(&json::encode(&downgraded).unwrap()).is_err());
    let mut changed_input = setup.input.clone();
    changed_input.spec.basis.instruments.values_mut().next().unwrap().values_mut().next().unwrap()
        .original_tag = Some("synthetic revised index interpretation".into());
    let mut changed = deployment(&setup, vec![changed_input]);
    assert_eq!(parse(&original).policy_digest(), parse(&changed).policy_digest());
    assert_ne!(parse(&original).authorization_digest(), parse(&changed).authorization_digest());
    let next_epoch = setup.rig.fixture.disclosure.epoch() + 1;
    let Rig { dir, node, clock, .. } = setup.rig; drop(node);
    let open = || ServiceNode::open_with_clock(ProcessRole::Daemon, &dir, world(), [73; 32], None,
        Box::new(clock.clone())).unwrap();
    let mut node = open(); node.install_filing_deployment(parse(&original)).unwrap(); drop(node);
    let fence = dir.join("ops/filing-config/current.json"); let original_fence = std::fs::read(&fence).unwrap();
    let mut node = open(); assert!(node.install_filing_deployment(parse(&changed)).is_err()); drop(node);
    assert_eq!(std::fs::read(&fence).unwrap(), original_fence);
    *owner_config::path(&mut changed, &["policy", "epoch"]) = JsonValue::unsigned(next_epoch);
    let mut node = open(); node.install_filing_deployment(parse(&changed)).unwrap(); drop(node);
    let advanced = std::fs::read(&fence).unwrap(); assert_ne!(advanced, original_fence);
    let mut node = open(); assert!(node.install_filing_deployment(parse(&original)).is_err());
    assert_eq!(std::fs::read(&fence).unwrap(), advanced);
}

#[test]
fn original_three_clock_sources_replay_after_restart_but_cannot_promote_or_bypass_current_rights() {
    let mut setup = setup(Case::default()); configure(&mut setup, true);
    let from = setup.anchor.clone(); let request = args(&setup);
    let computed = call(&mut setup, "ratebase.screen", request.clone(), None); ok(&computed);
    let key = format!("fpline1:{}:rsc:C001060:ceiling:FY2025:g0", world());
    let body_bytes = json::encode_object(&archive_body(&computed, &key)).unwrap(); let digest = hash(&body_bytes);
    let heads = setup.rig.node.ledger().all_heads(); let roots = setup.rig.node.cas().published_roots().clone();
    hidden(&call(&mut setup, "ratebase.screen.register", request.clone(), Some(&key)));
    assert_eq!(setup.rig.node.ledger().all_heads(), heads); assert_eq!(setup.rig.node.cas().published_roots(), &roots);
    for grant in &mut setup.rig.fixture.current_rights { grant.byte_objects.insert(digest); }
    setup.rig.fixture.refresh_disclosure(setup.rig.fixture.disclosure.epoch() + 1); configure(&mut setup, true);
    let registered = call(&mut setup, "ratebase.screen.register", request.clone(), Some(&key)); ok(&registered);
    assert_quarantine(&setup, &registered);
    let screen = registered.envelope.data()["screen_id"].as_str().unwrap().to_owned();
    let root = Digest::parse_hex(registered.envelope.data()["screen_cas_blake3"].as_str().unwrap()).unwrap();
    assert_eq!(setup.rig.node.cas().get_verified(root).unwrap().1, body_bytes);
    assert_eq!(registered.envelope.data()["already_prepared"], JsonValue::Bool(false));
    assert_diff_visibility(&mut setup, &from, &screen, true);
    let heads = setup.rig.node.ledger().all_heads(); let roots = setup.rig.node.cas().published_roots().clone();
    let replay = call(&mut setup, "ratebase.screen.register", request.clone(), Some(&key)); ok(&replay);
    assert_eq!(replay.envelope.data()["already_prepared"], JsonValue::Bool(true));
    let packet_key = format!("fpline1:{}:pkt:C001060:{screen}:FY2025:g0", world());
    let packet = BTreeMap::from([
        ("kind".into(), JsonValue::string("ratebase")), ("company_id".into(), JsonValue::string("C001060")),
        ("screen_ref".into(), JsonValue::string(&screen)), ("as_of".into(), JsonValue::string(&from)),
    ]);
    refused(&call(&mut setup, "packet.prepare", packet, Some(&packet_key)), 272);
    setup = setup.reopen(); configure(&mut setup, false);
    let replay = call(&mut setup, "ratebase.screen.register", request.clone(), Some(&key)); ok(&replay);
    assert_quarantine(&setup, &replay);
    for field in ["screen_id", "calculation_digest", "source_calculation_digest", "declaration_digest",
        "cell_fil_seq", "cell_reg_seq", "cell_src_seq", "notice", "legal_inputs", "rate_tokens", "basis_rows"] {
        assert_eq!(replay.envelope.data()[field], registered.envelope.data()[field], "restart changed retained {field}");
    }
    let explanation = BTreeMap::from([("id".into(), JsonValue::string(&screen))]);
    ok(&call(&mut setup, "explain.id", explanation.clone(), None));
    assert_diff_visibility(&mut setup, &from, &screen, true);
    assert_eq!(setup.rig.node.ledger().all_heads(), heads); assert_eq!(setup.rig.node.cas().published_roots(), &roots);
    for grant in &mut setup.rig.fixture.current_rights {
        if grant.source.source.as_bytes() == setup.notice_source.as_bytes() { grant.forms.remove(&DisclosureForm::FreeText); }
    }
    setup.rig.fixture.refresh_disclosure(setup.rig.fixture.disclosure.epoch() + 1); configure(&mut setup, false);
    assert_diff_visibility(&mut setup, &from, &screen, false);
    hidden(&call(&mut setup, "ratebase.screen.register", request.clone(), Some(&key)));
    let path = setup.rig.node.cas().root_path(root); std::fs::rename(&path, path.with_extension("withheld")).unwrap();
    assert!(setup.rig.node.cas().get_verified(root).is_err());
    assert_diff_visibility(&mut setup, &from, &screen, false);
    hidden(&call(&mut setup, "ratebase.screen.register", request, Some(&key)));
    hidden(&call(&mut setup, "explain.id", explanation, None));
    assert_eq!(setup.rig.node.ledger().all_heads(), heads); assert_eq!(setup.rig.node.cas().published_roots(), &roots);
}

#[test]
fn older_ready_projection_registration_preserves_the_evaluated_anchor_and_current_write_witness() {
    // Reopening genuinely replays the existing filing projection at a complete
    // three-context source anchor, before the following authority checkpoint.
    let mut setup = setup(Case::default()).reopen();
    setup.anchor = setup.rig.node.projection().cut().anchor_id.clone();
    let served = setup.anchor.clone(); configure(&mut setup, true);
    let request = args(&setup);
    let computed = call(&mut setup, "ratebase.screen", request.clone(), None); ok(&computed);
    let first_key = format!("fpline1:{}:rsc:C001060:ceiling:FY2025:g0", world());
    let fallback_key = format!("fpline1:{}:rsc:C001060:ceiling:FY2025:g1", world());
    let expected_bytes = json::encode_object(&archive_body(&computed, &fallback_key)).unwrap();
    for key in [&first_key, &fallback_key] {
        let digest = hash(&json::encode_object(&archive_body(&computed, key)).unwrap());
        for grant in &mut setup.rig.fixture.current_rights { grant.byte_objects.insert(digest); }
    }
    setup.rig.fixture.refresh_disclosure(setup.rig.fixture.disclosure.epoch() + 1); configure(&mut setup, true);
    // An actual empty owner checkpoint advances CELL-FIL without admitting a
    // new amount, source status or qualification. Its projection is still behind.
    let writer = setup.rig.node.ledger().writer_owner(ContextId::CellFil).unwrap().to_owned();
    let time = setup.rig.clock.observe().unwrap();
    setup.rig.node.ledger_mut().append_batch(ContextId::CellFil, "ceiling-projection-lag-checkpoint", writer,
        "synthetic-source-fixture", hash(b"synthetic filing authority checkpoint"),
        fpline_runtime::storage::DurabilityClass::Durable, vec![], vec![], Some(time)).unwrap();
    assert_eq!(setup.rig.node.ledger().head(ContextId::CellFil).seq, 2);
    assert_eq!(setup.rig.node.projection().cut().context_heads["CELL-FIL"], 1);
    // Normal registration publishes the real newer whole-ledger anchor while
    // preserving the existing source projection. No projection state is mocked.
    ok(&call(&mut setup, "ratebase.screen.register", request.clone(), Some(&first_key)));
    let latest = call(&mut setup, "anchor.show", BTreeMap::new(), None); ok(&latest);
    let requested = latest.envelope.data()["anchor_id"].as_str().unwrap().to_owned();
    assert_ne!(requested, served);
    let mut future = request; future.insert("as_of".into(), JsonValue::string(&requested));
    refused(&call(&mut setup, "ratebase.screen", future.clone(), None), 540);
    future.insert("allow_older_cut".into(), JsonValue::Bool(true));
    let ready = call(&mut setup, "ratebase.screen", future.clone(), None); ok(&ready);
    assert_eq!(ready.envelope.anchor(), Some(served.as_str()));
    assert_eq!(ready.envelope.data()["calculation_digest"], computed.envelope.data()["calculation_digest"]);
    let recorded = call(&mut setup, "ratebase.screen.register", future, Some(&fallback_key)); ok(&recorded);
    assert_eq!(recorded.envelope.anchor(), Some(served.as_str()));
    assert_eq!(recorded.envelope.data()["input_anchor"], JsonValue::string(&served));
    assert_eq!(recorded.envelope.data()["cut_anchor_id"], JsonValue::string(&served));
    assert_eq!(recorded.envelope.data()["cut_anchor_digest"], computed.envelope.data()["input_anchor_digest"]);
    assert_eq!(recorded.envelope.data()["cell_fil_seq"], JsonValue::unsigned(1));
    assert_eq!(recorded.envelope.data()["cell_scr_seq"], JsonValue::unsigned(2));
    let root = Digest::parse_hex(recorded.envelope.data()["screen_cas_blake3"].as_str().unwrap()).unwrap();
    assert_eq!(setup.rig.node.cas().get_verified(root).unwrap().1, expected_bytes);
}
