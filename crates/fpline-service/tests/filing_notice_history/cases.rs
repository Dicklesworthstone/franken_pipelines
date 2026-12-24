use super::*;
use fixture::Fault;
use fpline_service::notice_history_capture::NoticeHistoryKnownAnswer;

#[path = "../index_known_answer_common/mod.rs"] #[allow(dead_code)] mod support;

fn cohort() -> Vec<Case> {
    [
        ("operative2017", 2017), ("operative2018", 2018), ("operative2019", 2019),
        ("operative2020", 2020), ("operative2021", 2021), ("operative2022", 2022),
        ("operative2023", 2023), ("operative2024", 2024), ("operative2025", 2025),
        ("operative2026", 2026), ("lower2021", 2021), ("lower2022", 2022),
        ("lower2023", 2023), ("lower2024", 2024),
    ].into_iter().map(|(name, year)| Case { name, year, fault: Fault::None }).collect()
}

fn roster(setup: &Setup, fault: &str) -> Vec<u8> {
    let anchor_bytes = std::fs::read(setup.rig.dir.join("ops").join(format!("{}.json", setup.anchor))).unwrap();
    let (_, anchor) = fpline_ledger::anchor::decode_stored_anchor_json(&anchor_bytes,
        &setup.anchor, &world().to_string()).unwrap();
    let mut rows: Vec<_> = setup.inputs.iter().enumerate().map(|(index, input)| {
        let year = input.spec.index_year;
        let version = input.spec.versions.keys().next().unwrap();
        // Expected numbers come from independently authored fixture operands,
        // never from a reconstruction or a successful daemon comparison.
        let (prior, recent, adjustment, places, expected) = if year == 2026 {
            ("2577/10", "1314/5", "-11/2000", 1, "1014290")
        } else { ("100/1", "127497/1250", "0/1", 6, "1019976") };
        object([
            ("index_year", JsonValue::Number(year.to_string())),
            ("regime", JsonValue::string(if input.spec.id.as_str().starts_with("lower") {
                "lower_regime" } else { "operative_or_reinstated" })),
            ("declaration_id", JsonValue::string(input.spec.id.as_str())),
            ("declaration_fingerprint", JsonValue::string(input.fingerprint().unwrap().to_hex())),
            ("replay_anchor", JsonValue::string(&setup.anchor)),
            ("replay_anchor_digest", JsonValue::string(anchor.digest().to_hex())),
            ("selected_fact", JsonValue::string(version.to_string())),
            ("accession", JsonValue::string(input.spec.instrument.as_str())), ("version", JsonValue::string("v1")),
            ("notice_sha256", JsonValue::string(setup.notice_sources[index].to_hex())),
            ("prior_monthly_sha256", JsonValue::string(setup.bls_sources[index].to_hex())),
            ("recent_monthly_sha256", JsonValue::string(setup.bls_sources[index].to_hex())),
            ("prior_release_vintage", JsonValue::string("bls-synthetic-release-v1")),
            ("recent_release_vintage", JsonValue::string("bls-synthetic-release-v1")),
            ("series_id", JsonValue::string("WPUFD49207")),
            ("annual_precision", JsonValue::string("published_figures")),
            ("decimal_places", JsonValue::unsigned(places)),
            ("prior_annual_exact", JsonValue::string(prior)), ("recent_annual_exact", JsonValue::string(recent)),
            ("signed_adjustment_exact", JsonValue::string(adjustment)),
            ("expected_millionths", JsonValue::string(expected)),
            ("effective_interval", JsonValue::Array(vec![
                JsonValue::Number(input.spec.effective.start().unix_seconds().to_string()),
                JsonValue::Number(input.spec.effective.end().unix_seconds().to_string()),
            ])),
        ])
    }).collect();
    match fault {
        "missing" => { rows.pop(); },
        "duplicate" => { rows[13] = rows[12].clone(); },
        "multiplier" => { owner_config::map(&mut rows[0]).insert("expected_millionths".into(), JsonValue::string("1019975")); },
        "monthly_source" => { owner_config::map(&mut rows[0]).insert("recent_monthly_sha256".into(), JsonValue::string(setup.bls_sources[1].to_hex())); },
        "precision" => { owner_config::map(&mut rows[0]).insert("decimal_places".into(), JsonValue::unsigned(5)); },
        "anchor_digest" => { owner_config::map(&mut rows[0]).insert("replay_anchor_digest".into(), JsonValue::string(hash(b"not the retained cut").to_hex())); },
        "swapped_versions" => {
            let operative = rows[4].get("selected_fact").unwrap().clone();
            let lower = rows[10].get("selected_fact").unwrap().clone();
            owner_config::map(&mut rows[4]).insert("selected_fact".into(), lower);
            owner_config::map(&mut rows[10]).insert("selected_fact".into(), operative);
        },
        "reordered" => rows.reverse(),
        "unknown_field" => { owner_config::map(&mut rows[0]).insert("computed_answer".into(), JsonValue::string("1019976")); },
        "noncanonical_ratio" => { owner_config::map(&mut rows[0]).insert("prior_annual_exact".into(), JsonValue::string("200/2")); },
        "none" => (), _ => panic!("unrecognized synthetic fault"),
    }
    json::encode(&object([("schema", JsonValue::string("fpline.notice-history/1")),
        ("cases", JsonValue::Array(rows))])).unwrap()
}

fn deployment(setup: &Setup, known: &NoticeHistoryKnownAnswer, inputs: &[NoticeInput]) -> JsonValue {
    let mut owner = setup.deployment(inputs);
    let fields = owner_config::map(&mut owner);
    fields.insert("schema".into(), JsonValue::string("fpline.filing-deployment/12"));
    fields.insert("index_known_answers".into(), JsonValue::Array(Vec::new()));
    fields.insert("notice_history_known_answers".into(), JsonValue::Array(vec![object([
        ("reader", JsonValue::string("reader")), ("captures", known.capture_handles().unwrap()),
    ])]));
    owner
}

fn deploy(setup: Setup, known: &NoticeHistoryKnownAnswer, inputs: &[NoticeInput]) -> Setup {
    let owner = FilingDeploymentConfig::parse(&json::encode(&deployment(&setup, known, inputs)).unwrap()).unwrap();
    setup.open_daemon(|node| node.install_filing_deployment(owner).unwrap())
}

fn captured(fault: &str) -> (Setup, NoticeHistoryKnownAnswer, SourceSha256) {
    captured_cases(fault, &cohort())
}

fn captured_cases(fault: &str, cases: &[Case]) -> (Setup, NoticeHistoryKnownAnswer, SourceSha256) {
    let mut setup = Setup::new(cases);
    let bytes = roster(&setup, fault);
    let pin = sha(&bytes);
    let seconds = setup.inputs[0].spec.cut.at().unix_seconds() - at(0).unix_seconds() + 100;
    let material = support::capture(&mut setup.rig, &bytes, seconds);
    let known = NoticeHistoryKnownAnswer::from_captured(setup.scope.clone(), &material).unwrap();
    (setup, known, pin)
}

fn request(anchor: &str) -> Args {
    BTreeMap::from([
        ("ka_id".into(), JsonValue::string("KA-RB-02")), ("stage".into(), JsonValue::string("historical")),
        ("as_of".into(), JsonValue::string(anchor)), ("allow_older_cut".into(), JsonValue::Bool(true)),
    ])
}

#[test]
fn fourteen_version_replay_preserves_sources_cuts_and_qualification_boundary_after_restart() {
    let (setup, known, pin) = captured("none");
    let original = setup.anchor.clone(); let inputs = setup.inputs.clone();
    let mut setup = deploy(setup, &known, &inputs);
    let anchor = support::anchor(&mut setup.rig);
    let mut query = request(&anchor); query.insert("oracle".into(), JsonValue::string(pin.to_hex()));
    let heads = setup.rig.node.ledger().all_heads(); let roots = setup.rig.node.cas().published_roots().clone();
    let reply = setup.call(query.clone()); ok(&reply);
    let data = reply.envelope.data();
    assert_eq!(data["comparison_scope"], JsonValue::string("historical_notice_multipliers"));
    for field in ["conforms", "full_multiplier_roster_complete"] { assert_eq!(data[field], JsonValue::Bool(true)); }
    for field in ["required_multiplier_versions", "expected_case_count", "resolved_case_count",
        "identity_matched_case_count", "matched_case_count", "distinct_selected_version_count"] {
        assert_eq!(data[field], JsonValue::unsigned(14), "{field}");
    }
    for field in ["known_answer_qualified", "multiplier_stage_qualified", "movement_stage_qualified", "full_historical_suite_verified"] {
        assert_eq!(data[field], JsonValue::Bool(false), "{field}");
    }
    let cases = array(&data["cases"]); assert_eq!(cases.len(), 14);
    let mut denominator = BTreeMap::new();
    for case in cases {
        assert_eq!(case.get("conforms"), Some(&JsonValue::Bool(true)));
        let regime = case.get("regime").unwrap().as_str().unwrap();
        *denominator.entry(regime).or_insert(0usize) += 1;
        let observed = case.get("observed").unwrap();
        assert_eq!(observed.get("served_source_cut").unwrap().get("anchor"), Some(&JsonValue::string(&original)));
        assert_eq!(observed.get("served_legal_cut").unwrap().get("anchor"), Some(&JsonValue::string(&original)));
        for role in ["prior", "recent"] {
            assert_eq!(observed.get("monthly_sets").unwrap().get(role).unwrap().get("observed_months"), Some(&JsonValue::unsigned(12)));
        }
        assert!(!array(observed.get("source_evidence").unwrap()).is_empty());
        assert!(!array(observed.get("evidence_refs").unwrap()).is_empty());
    }
    assert_eq!(denominator["operative_or_reinstated"], 10); assert_eq!(denominator["lower_regime"], 4);
    assert!(!array(&data["untrusted"]).is_empty());
    for term in array(&data["untrusted"]) {
        let JsonValue::Object(fields) = term else { panic!("untrusted source object") }; assert_eq!(fields.len(), 4);
        assert_eq!(term.get("sha256"), Some(&JsonValue::string(sha(term.get("text").unwrap().as_str().unwrap().as_bytes()).to_hex())));
    }
    let encoded = reply.envelope.encode_line().unwrap();
    let decoded = fpline_envelope::Envelope::decode_line(&encoded).unwrap(); assert_eq!(decoded.data(), data);
    let wire = json::parse(&encoded).unwrap();
    for flag in fpline_registry::canonical::CanonicalFlags::embedded().flags() {
        assert_eq!(wire.get("flags").unwrap().get(flag.name.as_str()), Some(&JsonValue::Bool(false)));
    }
    assert_eq!(setup.rig.node.ledger().all_heads(), heads); assert_eq!(setup.rig.node.cas().published_roots(), &roots);
    // An earlier component cut cannot borrow the later independent roster.
    let unavailable = setup.call(request(&original)); refused(&unavailable, 270); hidden(&unavailable);
    let mut setup = deploy(setup, &known, &inputs);
    let again = setup.call(query); ok(&again); assert_eq!(again.envelope.data(), data);
    assert_eq!(again.envelope.anchor(), Some(anchor.as_str()));
}

#[test]
fn full_roster_checks_values_precision_monthly_capture_and_same_year_version_identity() {
    for fault in ["multiplier", "precision", "monthly_source", "swapped_versions"] {
        let (setup, known, _) = captured(fault); let inputs = setup.inputs.clone();
        let mut setup = deploy(setup, &known, &inputs); let anchor = support::anchor(&mut setup.rig);
        let reply = setup.call(request(&anchor)); refused(&reply, 270);
        assert_eq!(reply.envelope.refusal().unwrap().title(), "FilingIncomplete");
        assert!(reply.envelope.refusal().unwrap().why().starts_with("NoticeHistoryMismatch: "), "{}", reply.human);
        assert_eq!(reply.envelope.data()["conforms"], JsonValue::Bool(false));
        assert_eq!(reply.envelope.data()["resolved_case_count"], JsonValue::unsigned(14));
        assert_eq!(array(&reply.envelope.data()["cases"]).len(), 14);
        assert_eq!(reply.envelope.data()["matched_case_count"], JsonValue::unsigned(if fault == "swapped_versions" { 12 } else { 13 }));
    }
}

#[test]
fn malformed_short_or_substituted_rosters_never_return_a_successful_subset() {
    for fault in ["missing", "duplicate", "anchor_digest", "unknown_field", "noncanonical_ratio"] {
        let (setup, known, _) = captured(fault); let inputs = setup.inputs.clone();
        let mut setup = deploy(setup, &known, &inputs); let anchor = support::anchor(&mut setup.rig);
        let reply = setup.call(request(&anchor)); refused(&reply, 270); hidden(&reply);
    }
    let (setup, known, _) = captured("none"); let mut inputs = setup.inputs.clone(); inputs.pop();
    let mut setup = deploy(setup, &known, &inputs); let anchor = support::anchor(&mut setup.rig);
    let reply = setup.call(request(&anchor)); refused(&reply, 270); hidden(&reply);
}

#[test]
fn historical_requests_cannot_replace_manifest_members_or_expected_operands() {
    let (setup, known, _) = captured("none"); let inputs = setup.inputs.clone();
    let mut setup = deploy(setup, &known, &inputs); let anchor = support::anchor(&mut setup.rig);
    let heads = setup.rig.node.ledger().all_heads();
    for (field, value) in [("index_year", JsonValue::unsigned(2026)),
        ("expected_millionths", JsonValue::string("1014290")), ("cases", JsonValue::Array(Vec::new())),
        ("allow_older_cut", JsonValue::string("true")), ("oracle", JsonValue::Bool(true))] {
        let mut query = request(&anchor); query.insert(field.into(), value);
        let reply = setup.call(query); refused(&reply, 201); hidden(&reply);
    }
    let mut query = request(&anchor); query.insert("oracle".into(), JsonValue::string(hash(b"wrong roster pin").to_hex()));
    let reply = setup.call(query); refused(&reply, 270); hidden(&reply);
    assert_eq!(setup.rig.node.ledger().all_heads(), heads);
}

#[test]
fn latest_member_or_manifest_revocation_suppresses_the_entire_historical_result() {
    for denied in ["manifest", "last_notice"] {
        let (setup, known, pin) = captured("none"); let inputs = setup.inputs.clone();
        let mut setup = deploy(setup, &known, &inputs); let anchor = support::anchor(&mut setup.rig);
        ok(&setup.call(request(&anchor)));
        let source = if denied == "manifest" { pin } else { *setup.notice_sources.last().unwrap() };
        let mut changed = 0usize;
        for grant in &mut setup.rig.fixture.current_rights {
            if grant.source.source.as_bytes() == source.as_bytes() {
                changed += usize::from(grant.forms.remove(&DisclosureForm::FreeText));
            }
        }
        assert!(changed > 0);
        setup.rig.fixture.refresh_disclosure(setup.rig.fixture.disclosure.epoch() + 1);
        let mut setup = deploy(setup, &known, &inputs);
        let denied = setup.call(request(&anchor)); refused(&denied, 270); hidden(&denied);
        assert!(!denied.envelope.data().contains_key("manifest_sha256"));
        assert!(!denied.envelope.data().contains_key("expected_case_count"));
    }
}

#[test]
fn reordered_rosters_are_canonical_and_an_incomplete_final_member_remains_in_the_denominator() {
    let (setup, known, _) = captured("reordered"); let inputs = setup.inputs.clone();
    let mut setup = deploy(setup, &known, &inputs); let anchor = support::anchor(&mut setup.rig);
    let reply = setup.call(request(&anchor)); ok(&reply);
    let order: Vec<_> = array(&reply.envelope.data()["cases"]).iter().map(|row| (
        match row.get("index_year").unwrap() { JsonValue::Number(value) => value.parse::<i32>().unwrap(), _ => panic!("year") },
        row.get("regime").unwrap().as_str().unwrap().to_owned(),
    )).collect();
    assert_eq!(order.len(), 14);
    assert_eq!(order[0], (2017, "operative_or_reinstated".into()));
    assert_eq!(order[13], (2026, "operative_or_reinstated".into()));
    let mut years = cohort(); years[13].fault = Fault::MissingMonth;
    let (setup, known, _) = captured_cases("none", &years); let inputs = setup.inputs.clone();
    let mut setup = deploy(setup, &known, &inputs); let anchor = support::anchor(&mut setup.rig);
    let reply = setup.call(request(&anchor)); refused(&reply, 270);
    assert_eq!(reply.envelope.data()["expected_case_count"], JsonValue::unsigned(14));
    assert_eq!(reply.envelope.data()["resolved_case_count"], JsonValue::unsigned(13));
    assert_eq!(reply.envelope.data()["matched_case_count"], JsonValue::unsigned(13));
    assert_eq!(reply.envelope.data()["full_multiplier_roster_complete"], JsonValue::Bool(false));
    let rows = array(&reply.envelope.data()["cases"]); assert_eq!(rows.len(), 14);
    let missing = rows.iter().find(|row| row.get("index_year") == Some(&JsonValue::unsigned(2024))
        && row.get("regime") == Some(&JsonValue::string("lower_regime"))).unwrap();
    assert_eq!(missing.get("state"), Some(&JsonValue::string("incomplete")));
    assert_eq!(missing.get("conforms"), Some(&JsonValue::Bool(false)));
}
