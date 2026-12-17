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
fn archive_body(reply: &ServiceReply, key: &str) -> Args {
    let mut body = reply.envelope.data().clone();
    for name in ["disclosure_policy_epoch", "disclosure_policy_digest"] { body.remove(name); }
    body.insert("report_year".into(), body["year"].clone());
    body.insert("cut_anchor_id".into(), body["input_anchor"].clone());
    body.insert("cut_anchor_digest".into(), body["input_anchor_digest"].clone());
    let world = world().to_string(); let scoped = format!("{}:{world}:6:reader:{key}", world.len());
    body.insert("write_key_digest".into(), JsonValue::string(hash(scoped.as_bytes()).to_hex())); body
}

fn movement_pair() -> (Setup, Args, Vec<String>) {
    let (mut s, pct) = fixture::with_pct(Case {
        prior_rate: 10_000, proposed: Some(11_000), ..Default::default()
    });
    let mut other = pct.clone();
    other.spec.id = id("parallel-movement");
    other.spec.movement.destination = "second-destination".into();
    for rate in [&mut other.spec.prior_rate, &mut other.spec.proposed_rate].into_iter().flatten() {
        rate.movement.destination.clone_from(&other.spec.movement.destination);
    }
    let install = |s: &mut Setup| {
        let config = FilingReadConfig::new(registry(), s.rig.fixture.disclosure.clone(), BTreeMap::from([(
            id("reader"), FilingReader { scope: s.scope.clone(), purpose: id("analysis"), usage: s.rig.fixture.usage.clone() },
        )])).unwrap().with_ceiling_inputs(vec![s.input.clone()]).unwrap()
            .with_pct_inputs(vec![pct.clone(), other.clone()]).unwrap();
        s.rig.node.configure_filing_reads(config).unwrap();
    };
    install(&mut s);
    let mut question = tariff_args(&s);
    question.remove("vintage");
    question.remove("as_of");
    question.insert("question_id".into(), JsonValue::string("Q-RATES-02"));
    let mut screens = Vec::new();
    for (generation, input) in [&pct, &other].into_iter().enumerate() {
        let mut request = args(&s);
        request.remove("index_year");
        request.insert("recipe".into(), JsonValue::string("pct"));
        request.insert("movement".into(), JsonValue::string(input.spec.id.as_str()));
        let computed = call(&mut s, "ratebase.screen", request.clone(), None);
        ok(&computed);
        assert_eq!(computed.envelope.data()["gap_pp_exact"], JsonValue::string("10/1"));
        assert_eq!(computed.envelope.data()["disposition"], JsonValue::string("undecidable"));
        let key = format!("fpline1:{}:rsc:C001060:pct:FY2025:g{generation}", world());
        let mut body = archive_body(&computed, &key);
        body.remove("untrusted");
        let digest = hash(&json::encode_object(&body).unwrap());
        for grant in &mut s.rig.fixture.current_rights { grant.byte_objects.insert(digest); }
        s.rig.fixture.refresh_disclosure(s.rig.fixture.disclosure.epoch() + 1);
        install(&mut s);
        let registered = call(&mut s, "ratebase.screen.register", request, Some(&key));
        ok(&registered);
        screens.push(registered.envelope.data()["screen_id"].as_str().unwrap().to_owned());
    }
    assert_ne!(screens[0], screens[1]);
    let mut s = s.reopen();
    // Resolve the original cut after the two registrations. The ceiling and
    // rate must still point to the independently captured notice and tariff.
    let resolved = s.selected();
    let notice = resolved.notice.as_ref().unwrap();
    assert!(notice.terms.iter().any(|term|
        term.span.source == s.notice_source && s.source_roots.contains(&term.cas_root)));
    let prior = resolved.rates.iter().find(|rate| rate.role == CeilingPriceRole::PriorRate).unwrap();
    assert_eq!(prior.source_sha256, s.rate_source);
    assert!(s.source_roots.contains(&prior.cas_root));
    install(&mut s);
    (s, question, screens)
}
