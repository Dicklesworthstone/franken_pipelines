type Args = BTreeMap<String, JsonValue>;

fn deploy(rig: Rig, input: &KeystoneInput) -> Rig {
    deploy_with_input(rig, Some(input))
}

fn deploy_with_input(rig: Rig, input: Option<&KeystoneInput>) -> Rig {
    let mut owner = owner_config::bundle(&world(), rig.fixture.disclosure.epoch(), &Label::public(),
        &rig.fixture.entitlements, &rig.fixture.current_rights, &rig.scope, &rig.fixture.usage);
    let fields = owner_config::map(&mut owner);
    fields.insert("schema".into(), JsonValue::string("fpline.filing-deployment/4"));
    fields.insert("registry".into(), unit_registry());
    fields.insert("return_mappings".into(), JsonValue::Array(vec![]));
    fields.insert("cross_schedule_inputs".into(), JsonValue::Array(vec![]));
    fields.insert("keystone_inputs".into(), JsonValue::Array(input.into_iter().map(|input|
        json::parse(&encode_keystone_input(input).unwrap()).unwrap()).collect()));
    let owner = FilingDeploymentConfig::parse(&json::encode(&owner).unwrap()).unwrap();
    let epoch = owner.policy_epoch();
    let Rig { dir, node, fixture, plan, scope, clock, .. } = rig; drop(node);
    let mut node = ServiceNode::open_with_clock(ProcessRole::Daemon, &dir, world(), [72; 32],
        None, Box::new(clock.clone())).unwrap();
    node.install_filing_deployment(owner).unwrap();
    assert_eq!(node.sessions().policy_epoch(), epoch);
    let credential = node.sessions_mut().issue("reader", BTreeSet::from([
        ServiceRoleCap::PublicRead, ServiceRoleCap::OperatorRead, ServiceRoleCap::FilingWrite,
    ]), CallerSurface::Service, "fplined", 501);
    Rig { dir, node, fixture, plan, scope, clock, credential }
}
fn args(anchor: &str) -> Args { BTreeMap::from([
    ("recipe".into(), JsonValue::string("keystone")), ("company_id".into(), JsonValue::string("C001060")),
    ("year".into(), JsonValue::unsigned(2025)), ("as_of".into(), JsonValue::string(anchor)),
    ("vintage".into(), JsonValue::string("latest-at-cut")),
]) }
fn call(rig: &mut Rig, verb: &str, args: Args, key: Option<&str>) -> ServiceReply {
    rig.node.dispatch(ServiceRequest { credential: rig.credential.clone(), peer_uid: 501,
        audience: "fplined".into(), verb: verb.into(), args, idempotency_key: key.map(str::to_owned) })
}
fn ok(reply: &ServiceReply) {
    assert_eq!(reply.exit, ExitCode::Ok, "{}", reply.human); assert!(reply.envelope.refusal().is_none());
}
fn array(value: &JsonValue) -> &[JsonValue] {
    let JsonValue::Array(values) = value else { panic!("array required") }; values
}
fn key(family: &str, subject: &str) -> String { format!("fpline1:{}:{family}:C001060:{subject}:FY2025:g0", world()) }
fn scoped_key_digest(key: &str) -> Digest {
    let world = world().to_string(); hash(format!("{}:{world}:6:reader:{key}", world.len()).as_bytes())
}
fn screen_body(reply: &ServiceReply, key: &str) -> Args {
    let mut body = reply.envelope.data().clone();
    for name in ["untrusted", "disclosure_policy_epoch", "disclosure_policy_digest"] { body.remove(name); }
    body.insert("report_year".into(), body["year"].clone());
    body.insert("cut_anchor_id".into(), body["input_anchor"].clone());
    body.insert("cut_anchor_digest".into(), body["input_anchor_digest"].clone());
    body.insert("write_key_digest".into(), JsonValue::string(scoped_key_digest(key).to_hex())); body
}
fn permit_and_deploy(mut rig: Rig, input: &KeystoneInput, body: &Args) -> Rig {
    let digest = hash(&json::encode(&JsonValue::Object(body.clone())).unwrap());
    for grant in &mut rig.fixture.current_rights { grant.byte_objects.insert(digest); }
    rig.fixture.refresh_disclosure(rig.fixture.disclosure.epoch() + 1); deploy(rig, input)
}
fn packet_body(screen: &ServiceReply, key: &str) -> Args {
    let data = screen.envelope.data();
    let mut body = BTreeMap::from([
        ("schema".into(), JsonValue::string("fpline.packet.ratebase/1")),
        ("status".into(), JsonValue::string("screen-only-internal-draft")),
        ("anchor".into(), data["cut_anchor_id"].clone()), ("cut_anchor_digest".into(), data["cut_anchor_digest"].clone()),
        ("cell_fil_seq".into(), data["cell_fil_seq"].clone()), ("company_id".into(), data["company_id"].clone()),
        ("report_year".into(), data["report_year"].clone()), ("prepared_by".into(), JsonValue::string("reader")),
        ("summary_note".into(), JsonValue::string("Preliminary ratebase screen assembled from admitted filing facts; screen-only evidence.")),
        ("fact_count".into(), JsonValue::unsigned(array(&data["filing_inputs"]).len() as u64)),
        ("facts".into(), data["filing_inputs"].clone()), ("fact_scope".into(), JsonValue::string("declared_keystone_six_year_panel")),
        ("source_evidence_schema".into(), JsonValue::string("fpline.keystone-source/1")),
        ("recipe".into(), JsonValue::string("keystone")), ("screen_ref".into(), data["screen_id"].clone()),
        ("screen_cell_scr_seq".into(), data["cell_scr_seq"].clone()), ("screen_cas_blake3".into(), data["screen_cas_blake3"].clone()),
        ("write_key_digest".into(), JsonValue::string(scoped_key_digest(key).to_hex())),
    ]);
    for name in ["state", "years", "denominators", "provenance", "declaration_digest", "calculation_digest",
        "all_within_one_percent", "mapping_source_sha256", "filed_basis", "reporting_utc_offset_seconds",
        "evidence_digests", "owner_interpretation_witnesses", "assured", "slot_promoted", "known_answer_qualified"] {
        body.insert(name.into(), data[name].clone());
    }
    body
}

// Install only the exact screen grant. A packet needs separate authorization.
fn registered_control() -> (Rig, KeystoneInput, String, Args) {
    let Setup { rig, input, anchor, csv_roots } = setup(vec![csv(None, None, false)]);
    let rig = rig.reopen();
    let recovered = visible(rig.compute(&input, &anchor).unwrap());
    assert_eq!(recovered.captures.iter().map(|c| c.cas_root).collect::<Vec<_>>(), csv_roots);
    assert_eq!(recovered.sources.len(), 6);
    let input = input.with_decision_catalog(oil_catalog()).unwrap();
    let mut rig = deploy(rig, &input);
    let computed = call(&mut rig, "ratebase.screen", args(&anchor), None);
    ok(&computed);
    let screen_key = key("rsc", "keystone");
    let mut rig = permit_and_deploy(rig, &input, &screen_body(&computed, &screen_key));
    let registered = call(&mut rig, "ratebase.screen.register", args(&anchor), Some(&screen_key));
    ok(&registered);
    let screen = registered.envelope.data()["screen_id"].as_str().unwrap().to_owned();
    let body = packet_body(&registered, &key("pkt", &screen));
    (rig, input, screen, body)
}
