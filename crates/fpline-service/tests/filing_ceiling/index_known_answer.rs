//! Annual known-answer components retain real notice/BLS and movement evidence.
//! This one-movement cohort never represents the complete historical KA suite.
use super::*;
use fpline_envelope::{JsonValue, json};
use fpline_service::{FilingDeploymentConfig, index_capture::IndexKnownAnswer};

#[path = "../index_known_answer_common/mod.rs"] mod support;

fn object<const N: usize>(fields: [(&str, JsonValue); N]) -> JsonValue {
    JsonValue::Object(fields.into_iter().map(|(key, value)| (key.into(), value)).collect())
}

fn oracle(setup: &Setup, fault: &str) -> Vec<u8> {
    let notice = setup.input.spec.notice.as_ref().unwrap().spec.versions.keys().next().unwrap();
    // These are independent fixture operands: 139.06 cents * 1.019976 gives
    // 141.83786256 cents, rounded to 141.84. The prior filed rate is 32 cents.
    let mut row = object([
        ("declaration_id", JsonValue::string(setup.input.spec.id.as_str())),
        ("declaration_fingerprint", JsonValue::string(setup.input.fingerprint().unwrap().to_hex())),
        ("selected_notice_fact", JsonValue::string(notice.to_string())),
        ("published_millionths", JsonValue::string(if fault == "multiplier" { "1019975" } else { "1019976" })),
        ("prior_ceiling_units", JsonValue::string(if fault == "price_roles" { "3200" } else { "13906" })),
        ("prior_filed_rate_units", JsonValue::string(if fault == "price_roles" { "13906" } else { "3200" })),
        ("proposed_rate_units", JsonValue::string("14184")),
        ("ceiling_lower_units", JsonValue::string("14184")),
        ("ceiling_upper_units", JsonValue::string("14184")),
        ("comparison", JsonValue::string("within_ceiling")), ("change", JsonValue::string("increase")),
    ]);
    if fault == "notice" {
        let other = setup.input.spec.proposed_rate.as_ref().unwrap().sources.keys().next().unwrap();
        let JsonValue::Object(fields) = &mut row else { unreachable!() };
        fields.insert("selected_notice_fact".into(), JsonValue::string(other.to_string()));
    }
    let mut rows = vec![row];
    if fault == "duplicate" { rows.push(rows[0].clone()); }
    json::encode(&object([
        ("schema", JsonValue::string("fpline.index.oracle/1")),
        ("index_year", JsonValue::unsigned(2025)), ("ceilings", JsonValue::Array(rows)),
        ("pcts", JsonValue::Array(vec![])),
    ])).unwrap()
}

fn deployment(setup: &Setup, input: &IndexKnownAnswer, ceilings: Vec<CeilingInput>) -> JsonValue {
    let mut value = rpc::deployment(setup, ceilings);
    let JsonValue::Object(fields) = &mut value else { unreachable!() };
    fields.insert("schema".into(), JsonValue::string("fpline.filing-deployment/11"));
    fields.insert("workpaper_inputs".into(), JsonValue::Array(vec![]));
    fields.insert("notice_inputs".into(), JsonValue::Array(vec![]));
    fields.insert("index_known_answers".into(), JsonValue::Array(vec![object([
        ("reader", JsonValue::string("reader")), ("index_year", JsonValue::unsigned(2025)),
        ("captures", input.capture_handles().unwrap()),
    ])]));
    value
}

fn deploy(mut setup: Setup, input: &IndexKnownAnswer, ceilings: Vec<CeilingInput>) -> Setup {
    let config = FilingDeploymentConfig::parse(&json::encode(&deployment(&setup, input, ceilings)).unwrap()).unwrap();
    let Rig { dir, node, fixture, plan, scope, clock, .. } = setup.rig; drop(node);
    let mut node = ServiceNode::open_with_clock(ProcessRole::Daemon, &dir, world(), [73; 32], None,
        Box::new(clock.clone())).unwrap();
    // The durable owner bundle must be installed before issuing any session.
    node.install_filing_deployment(config).unwrap();
    let credential = node.sessions_mut().issue("reader", BTreeSet::from([
        ServiceRoleCap::PublicRead, ServiceRoleCap::OperatorRead,
        ServiceRoleCap::FilingWrite, ServiceRoleCap::Harvester,
    ]), CallerSurface::Service, "fplined", 501);
    setup.rig = Rig { dir, node, fixture, plan, scope, clock, credential };
    setup
}

fn captured(fault: &str) -> (Setup, IndexKnownAnswer, SourceSha256) {
    let mut setup = setup(Case::default());
    let bytes = oracle(&setup, fault);
    let pin = sha(&bytes);
    let seconds = setup.input.spec.cut.at().unix_seconds() - at(0).unix_seconds() + 100;
    let material = support::capture(&mut setup.rig, &bytes, seconds);
    let known = IndexKnownAnswer::from_captured(setup.scope.clone(), 2025, &material).unwrap();
    (setup, known, pin)
}

#[test]
fn captured_annual_ceiling_comparison_survives_deployment_and_restart_without_writes() {
    let (setup, known, pin) = captured("none");
    let original_component_cut = setup.anchor.clone();
    let original_input = setup.input.clone();
    let mut setup = deploy(setup, &known, vec![original_input.clone()]);
    let anchor = support::anchor(&mut setup.rig);
    let mut args = support::request(2025, &anchor);
    args.insert("oracle".into(), JsonValue::string(pin.to_hex()));
    let heads = setup.rig.node.ledger().all_heads();
    let roots = setup.rig.node.cas().published_roots().clone();
    let reply = support::call(&mut setup.rig, "ratebase.known_answer", args.clone()); support::ok(&reply);
    let data = reply.envelope.data();
    assert_eq!(data["comparison_scope"], JsonValue::string("declared_annual_cohort"));
    assert_eq!(data["conforms"], JsonValue::Bool(true));
    assert_eq!(data["known_answer_qualified"], JsonValue::Bool(false));
    assert_eq!(data["full_historical_suite_verified"], JsonValue::Bool(false));
    assert_eq!(support::array(&data["ceiling_comparisons"]).len(), 1);
    assert!(support::array(&data["pct_comparisons"]).is_empty());
    let row = &support::array(&data["ceiling_comparisons"])[0];
    assert_eq!(row.get("conforms"), Some(&JsonValue::Bool(true)));
    assert_eq!(row.get("actual").unwrap().get("published_millionths"), Some(&JsonValue::string("1019976")));
    assert_eq!(row.get("actual").unwrap().get("prior_ceiling_units"), Some(&JsonValue::string("13906")));
    assert_eq!(row.get("actual").unwrap().get("prior_filed_rate_units"), Some(&JsonValue::string("3200")));
    assert_eq!(row.get("actual").unwrap().get("ceiling_lower_units"), Some(&JsonValue::string("14184")));
    let source_text = support::array(&data["untrusted"]);
    let nested_text = support::array(row.get("source_evidence").unwrap().get("untrusted").unwrap());
    assert!(!source_text.is_empty()); assert!(!nested_text.is_empty());
    for term in nested_text { assert!(source_text.contains(term), "nested source quote must remain available at the top level"); }
    for term in source_text {
        assert!(nested_text.contains(term), "top-level quotes must preserve the selected source evidence");
        let JsonValue::Object(fields) = term else { panic!("standard source-text object required") };
        assert_eq!(fields.len(), 4);
        let text = term.get("text").unwrap().as_str().unwrap();
        assert_eq!(term.get("sha256"), Some(&JsonValue::string(sha(text.as_bytes()).to_hex())));
        assert!(!term.get("source_ref").unwrap().as_str().unwrap().is_empty());
        assert!(!term.get("lane").unwrap().as_str().unwrap().is_empty());
    }
    assert_eq!(setup.rig.node.ledger().all_heads(), heads); assert_eq!(setup.rig.node.cas().published_roots(), &roots);
    // The component was usable before this independent oracle was captured.
    // Its old anchor must not borrow comparison evidence from the future.
    let unavailable = support::call(&mut setup.rig, "ratebase.known_answer", support::request(2025, &original_component_cut));
    support::refused(&unavailable, 270, true);

    let mut setup = deploy(setup, &known, vec![original_input]);
    let again = support::call(&mut setup.rig, "ratebase.known_answer", args); support::ok(&again);
    assert_eq!(again.envelope.data(), data);
    assert_eq!(again.envelope.anchor(), Some(anchor.as_str()));

    // A reader may not replace a frozen cohort within the same authority epoch.
    let mut changed = deployment(&setup, &known, vec![setup.input.clone()]);
    let JsonValue::Object(fields) = &mut changed else { unreachable!() };
    let JsonValue::Array(rows) = fields.get_mut("index_known_answers").unwrap() else { unreachable!() };
    let JsonValue::Object(row) = &mut rows[0] else { unreachable!() };
    row.insert("index_year".into(), JsonValue::unsigned(2026));
    let replacement = FilingDeploymentConfig::parse(&json::encode(&changed).unwrap()).unwrap();
    let fence = setup.rig.dir.join("ops/filing-config/current.json");
    let original_fence = std::fs::read(&fence).unwrap();
    let Rig { dir, node, clock, .. } = setup.rig; drop(node);
    let mut node = ServiceNode::open_with_clock(ProcessRole::Daemon, &dir, world(), [73; 32], None,
        Box::new(clock.clone())).unwrap();
    assert!(node.install_filing_deployment(replacement).is_err());
    assert_eq!(std::fs::read(&fence).unwrap(), original_fence);
}

#[test]
fn exact_notice_identity_multiplier_and_price_roles_are_independent_comparisons() {
    for fault in ["multiplier", "price_roles", "notice"] {
        let (setup, known, _) = captured(fault);
        let original = setup.input.clone();
        let mut setup = deploy(setup, &known, vec![original]);
        let anchor = support::anchor(&mut setup.rig);
        let reply = support::call(&mut setup.rig, "ratebase.known_answer", support::request(2025, &anchor));
        support::refused(&reply, 270, false);
        assert_eq!(reply.envelope.data()["conforms"], JsonValue::Bool(false));
        let row = &support::array(&reply.envelope.data()["ceiling_comparisons"])[0];
        assert_eq!(row.get("conforms"), Some(&JsonValue::Bool(false)));
        // 1.019975 and 1.019976 both round this movement to 141.84 cents.
        // Comparing only the rounded ceiling would miss the first fault.
        if fault == "multiplier" {
            assert_eq!(row.get("actual").unwrap().get("ceiling_lower_units"), row.get("expected").unwrap().get("ceiling_lower_units"));
            assert_ne!(row.get("actual").unwrap().get("published_millionths"), row.get("expected").unwrap().get("published_millionths"));
        }
    }
}

#[test]
fn missing_extra_or_substituted_declarations_cannot_shrink_the_expected_cohort() {
    for fault in ["missing", "extra", "substituted", "duplicate_oracle"] {
        let (setup, known, _) = captured(if fault == "duplicate_oracle" { "duplicate" } else { "none" });
        let mut inputs = vec![setup.input.clone()];
        match fault {
            "missing" => inputs.clear(),
            "extra" => { let mut extra = setup.input.clone(); extra.spec.id = id("unlisted-index-movement"); inputs.push(extra); },
            "substituted" => inputs[0].sender_taint = Label::new([Restriction::Internal]).unwrap(),
            _ => (),
        }
        let mut setup = deploy(setup, &known, inputs);
        let anchor = support::anchor(&mut setup.rig);
        let reply = support::call(&mut setup.rig, "ratebase.known_answer", support::request(2025, &anchor));
        support::refused(&reply, 270, true);
    }
}

#[test]
fn annual_oracle_and_required_notice_grants_are_rechecked_on_historical_replay() {
    for denied in ["oracle", "notice"] {
        let (setup, known, pin) = captured("none");
        let original = setup.input.clone();
        let mut setup = deploy(setup, &known, vec![original.clone()]);
        let anchor = support::anchor(&mut setup.rig);
        let first = support::call(&mut setup.rig, "ratebase.known_answer", support::request(2025, &anchor)); support::ok(&first);
        let source = if denied == "oracle" { pin } else { setup.notice_source };
        let mut removed = 0;
        for grant in &mut setup.rig.fixture.current_rights {
            if grant.source.source.as_bytes() == source.as_bytes() {
                removed += usize::from(grant.forms.remove(&DisclosureForm::FreeText));
            }
        }
        assert!(removed > 0);
        setup.rig.fixture.refresh_disclosure(setup.rig.fixture.disclosure.epoch() + 1);
        let mut setup = deploy(setup, &known, vec![original]);
        let heads = setup.rig.node.ledger().all_heads(); let roots = setup.rig.node.cas().published_roots().clone();
        let reply = support::call(&mut setup.rig, "ratebase.known_answer", support::request(2025, &anchor));
        support::refused(&reply, 270, true);
        assert_eq!(setup.rig.node.ledger().all_heads(), heads); assert_eq!(setup.rig.node.cas().published_roots(), &roots);
    }
}

#[test]
fn annual_known_answer_rejects_request_operands_and_wrong_oracle_pins() {
    let (setup, known, _) = captured("none");
    let original = setup.input.clone();
    let mut setup = deploy(setup, &known, vec![original]);
    let anchor = support::anchor(&mut setup.rig);
    for field in ["rows", "ceilings", "ppi_base", "expected_pp", "known_answer_qualified"] {
        let mut args = support::request(2025, &anchor); args.insert(field.into(), JsonValue::string("caller operand"));
        let reply = support::call(&mut setup.rig, "ratebase.known_answer", args); support::refused(&reply, 201, true);
    }
    let mut missing_year = support::request(2025, &anchor); missing_year.remove("index_year");
    let reply = support::call(&mut setup.rig, "ratebase.known_answer", missing_year); support::refused(&reply, 201, true);
    let mut wrong_pin = support::request(2025, &anchor); wrong_pin.insert("oracle".into(), JsonValue::string(sha(b"other independent cohort").to_hex()));
    let reply = support::call(&mut setup.rig, "ratebase.known_answer", wrong_pin); support::refused(&reply, 270, true);
}
