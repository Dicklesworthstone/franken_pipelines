use super::*;
use fixture::Fault;

#[test]
fn caller_operands_and_invalid_annual_selectors_never_reach_source_reconstruction() {
    let setup = Setup::new(&[Case::benchmark("selector2026")]);
    let inputs = setup.inputs.clone(); let mut setup = setup.deploy(&inputs);
    let heads = setup.rig.node.ledger().all_heads(); let roots = setup.rig.node.cas().published_roots().clone();
    for field in ["published_multiplier", "multiplier_millionths", "prior_annual", "recent_annual",
        "signed_adjustment", "basis", "monthly_sets", "effective", "legal_status", "known_answer_qualified", "source_verified"] {
        let mut request = args(&setup.anchor, 2026, None);
        request.insert(field.into(), JsonValue::string("caller supplied replacement"));
        let reply = setup.call(request); refused(&reply, 201); hidden(&reply);
    }
    for year in [JsonValue::unsigned(2016), JsonValue::unsigned(2027), JsonValue::string("2026"),
        JsonValue::Number("2026.5".into()), JsonValue::Bool(true)] {
        let mut request = args(&setup.anchor, 2026, None); request.insert("index_year".into(), year);
        let reply = setup.call(request); refused(&reply, 201); hidden(&reply);
    }
    let mut missing_year = args(&setup.anchor, 2026, None); missing_year.remove("index_year");
    let reply = setup.call(missing_year); refused(&reply, 201); hidden(&reply);
    let mut duplicate_id = args(&setup.anchor, 2026, None);
    duplicate_id.insert("id".into(), JsonValue::string("KA-RB-02"));
    let reply = setup.call(duplicate_id); refused(&reply, 201); hidden(&reply);
    let mut bad_flag = args(&setup.anchor, 2026, None);
    bad_flag.insert("allow_older_cut".into(), JsonValue::string("true"));
    let reply = setup.call(bad_flag); refused(&reply, 201); hidden(&reply);
    for request in [args(&setup.anchor, 2026, Some("absent-selector")), args(&setup.anchor, 2025, None)] {
        let reply = setup.call(request); refused(&reply, 270); hidden(&reply);
    }
    assert_eq!(setup.rig.node.ledger().all_heads(), heads); assert_eq!(setup.rig.node.cas().published_roots(), &roots);
}

#[test]
fn actual_captures_and_legal_records_require_an_explicit_owner_notice_declaration() {
    let setup = Setup::new(&[Case::benchmark("uninstalled2026")]);
    let mut setup = setup.deploy(&[]);
    let reply = setup.call(args(&setup.anchor, 2026, None)); refused(&reply, 270); hidden(&reply);
}

#[test]
fn duplicate_and_same_epoch_replaced_notice_authority_are_rejected() {
    let setup = Setup::new(&[Case::benchmark("original2026")]);
    let inputs = setup.inputs.clone();
    let duplicate = setup.deployment(&[inputs[0].clone(), inputs[0].clone()]);
    assert!(FilingDeploymentConfig::parse(&json::encode(&duplicate).unwrap()).is_err());
    let setup = setup.deploy(&inputs);
    let mut changed = inputs.clone(); changed[0].spec.id = id("replacement2026");
    let altered = FilingDeploymentConfig::parse(&json::encode(&setup.deployment(&changed)).unwrap()).unwrap();
    let original_owner = FilingDeploymentConfig::parse(&json::encode(&setup.deployment(&inputs)).unwrap()).unwrap();
    let mut setup = setup.open_daemon(|node| {
        // The fresh node has issued no sessions; refusal must come from the
        // persisted owner authority fence, not the startup installation rule.
        assert!(node.install_filing_deployment(altered).is_err());
        node.install_filing_deployment(original_owner).unwrap();
    });
    let original = setup.call(args(&setup.anchor, 2026, Some("original2026"))); ok(&original);
}

#[test]
fn current_mapping_notice_monthly_and_issuer_permissions_guard_historical_results() {
    for target in ["mapping", "notice", "monthly", "issuer", "text_field"] {
        let setup = Setup::new(&[Case::benchmark("rights2026")]);
        let inputs = setup.inputs.clone(); let mut setup = setup.deploy(&inputs);
        let initial = setup.call(args(&setup.anchor, 2026, None)); ok(&initial);
        let source = match target {
            "mapping" => sha(MAPPING), "monthly" => setup.bls_sources[0],
            "issuer" => setup.witness_sources[0], _ => setup.notice_sources[0],
        };
        let previous_credential = setup.rig.credential.clone();
        let mut removed = 0;
        for grant in &mut setup.rig.fixture.current_rights {
            if grant.source.source.as_bytes() == source.as_bytes() {
                removed += usize::from(match target {
                    "monthly" => grant.forms.remove(&DisclosureForm::TypedValue),
                    "text_field" => grant.fields.remove(&id(NOTICE_TEXT_FIELD)),
                    _ => grant.forms.remove(&DisclosureForm::FreeText),
                });
            }
        }
        assert!(removed > 0);
        setup.rig.fixture.refresh_disclosure(setup.rig.fixture.disclosure.epoch() + 1);
        let mut setup = setup.deploy(&inputs);
        assert!(setup.rig.node.sessions().authenticate(&previous_credential, 501, "fplined").is_err());
        let reply = setup.call(args(&setup.anchor, 2026, None)); refused(&reply, 270); hidden(&reply);
        setup.rig.time(400);
        let mut setup = setup.deploy(&inputs);
        let replay = setup.call(args(&setup.anchor, 2026, None)); refused(&replay, 270); hidden(&replay);
        assert_eq!(reply.envelope.data(), replay.envelope.data());
    }
}

#[test]
fn hidden_later_roster_member_suppresses_earlier_mismatch_and_cas_integrity_diagnostics() {
    let setup = Setup::new(&[
        Case { fault: Fault::PublishedMismatch, ..Case::benchmark("a-mismatch") }, Case::benchmark("z-hidden"),
    ]);
    let inputs = setup.inputs.clone(); let mut setup = setup.deploy(&inputs);
    let initial = setup.call(args(&setup.anchor, 2026, None)); refused(&initial, 270);
    assert_eq!(array(&initial.envelope.data()["cases"]).len(), 2);
    assert_eq!(initial.envelope.data()["selected_case_count"], JsonValue::unsigned(2));
    let hidden_source = setup.bls_sources[1]; let mut removed = 0;
    for grant in &mut setup.rig.fixture.current_rights {
        if grant.source.source.as_bytes() == hidden_source.as_bytes() {
            removed += usize::from(grant.forms.remove(&DisclosureForm::TypedValue));
        }
    }
    assert!(removed > 0);
    setup.rig.fixture.refresh_disclosure(setup.rig.fixture.disclosure.epoch() + 1);
    let mut setup = setup.deploy(&inputs);
    let heads = setup.rig.node.ledger().all_heads(); let roots = setup.rig.node.cas().published_roots().clone();
    let before = setup.call(args(&setup.anchor, 2026, None)); refused(&before, 270); hidden(&before);
    let root = setup.roots[&setup.bls_sources[0]];
    let (manifest, _) = setup.rig.node.cas().get_verified(root).unwrap();
    let path = setup.rig.node.cas().chunk_path(manifest.chunks[0].digest);
    let original = std::fs::read(&path).unwrap(); let mut damaged = original.clone(); damaged[0] ^= 1;
    std::fs::write(&path, damaged).unwrap();
    assert!(setup.rig.node.cas().get_verified(root).is_err());
    let after = setup.call(args(&setup.anchor, 2026, None)); refused(&after, 270); hidden(&after);
    assert_eq!(before.envelope.data(), after.envelope.data());
    assert_eq!(before.envelope.refusal().unwrap().code(), after.envelope.refusal().unwrap().code());
    std::fs::write(&path, original).unwrap();
    assert_eq!(setup.rig.node.ledger().all_heads(), heads); assert_eq!(setup.rig.node.cas().published_roots(), &roots);
}
