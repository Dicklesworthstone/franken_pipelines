use super::*;
use fixture::Fault;

fn case(reply: &ServiceReply) -> &JsonValue {
    let cases = array(&reply.envelope.data()["cases"]); assert_eq!(cases.len(), 1); &cases[0]
}
fn bounded_qualification(reply: &ServiceReply) {
    for key in ["known_answer_qualified", "multiplier_stage_qualified", "movement_stage_qualified",
        "full_multiplier_roster_complete"] {
        assert_eq!(reply.envelope.data()[key], JsonValue::Bool(false), "{key}");
    }
    let wire = json::parse(&reply.envelope.encode_line().unwrap()).unwrap();
    let flags = wire.get("flags").unwrap();
    for flag in fpline_registry::canonical::CanonicalFlags::embedded().flags() {
        assert_eq!(flags.get(flag.name.as_str()), Some(&JsonValue::Bool(false)), "{}", flag.name);
    }
    assert_eq!(reply.envelope.data()["required_multiplier_versions"], JsonValue::unsigned(14));
    assert_eq!(reply.envelope.data()["movement_comparison"], object([
        ("state", JsonValue::string("not_compared")), ("conforms", JsonValue::Bool(false)),
    ]));
}

#[test]
fn captured_2026_benchmark_uses_published_precision_and_exact_signed_adjustment() {
    let setup = Setup::new(&[Case::benchmark("benchmark2026")]);
    let inputs = setup.inputs.clone(); let mut setup = setup.deploy(&inputs);
    let heads = setup.rig.node.ledger().all_heads(); let roots = setup.rig.node.cas().published_roots().clone();
    let reply = setup.call(args(&setup.anchor, 2026, None)); ok(&reply); bounded_qualification(&reply);
    assert_eq!(reply.envelope.anchor(), Some(setup.anchor.as_str()));
    let data = reply.envelope.data();
    assert_eq!(data["ka_id"], JsonValue::string("KA-RB-02"));
    assert_eq!(data["comparison_scope"], JsonValue::string("selected_notice_multipliers"));
    assert_eq!(data["conforms"], JsonValue::Bool(true));
    for key in ["selected_case_count", "resolved_case_count", "matched_case_count", "distinct_selected_version_count"] {
        assert_eq!(data[key], JsonValue::unsigned(1), "{key}");
    }
    let case = case(&reply);
    assert_eq!(case.get("state"), Some(&JsonValue::string("matched")));
    assert_eq!(case.get("declaration_digest"), Some(&JsonValue::string(inputs[0].fingerprint().unwrap().to_hex())));
    for key in ["computed_millionths", "published_millionths"] {
        assert_eq!(case.get(key), Some(&JsonValue::unsigned(1_014_290)), "{key}");
    }
    for key in ["computed_multiplier", "published_multiplier"] {
        assert_eq!(case.get(key), Some(&JsonValue::string("1.014290")), "{key}");
    }
    assert_eq!(case.get("residual_millionths"), Some(&JsonValue::unsigned(0)));
    assert_eq!(case.get("exact_unrounded"), Some(&JsonValue::string("1742551/1718000")));
    assert_eq!(case.get("raw_monthly_unrounded"), Some(&JsonValue::string("26142243/25774000")));
    let basis = case.get("notice_basis").unwrap();
    assert_eq!(basis.get("series_id"), Some(&JsonValue::string("WPUFD49207")));
    assert_eq!(basis.get("signed_adjustment_exact"), Some(&JsonValue::string("-11/2000")));
    assert_eq!(basis.get("derived_offset_exact"), Some(&JsonValue::string("11/2000")));
    let precision = basis.get("annual_precision").unwrap();
    assert_eq!(precision.get("kind"), Some(&JsonValue::string("published_figures")));
    assert_eq!(precision.get("decimal_places"), Some(&JsonValue::unsigned(1)));
    assert_eq!(precision.get("prior").unwrap().get("raw_token"), Some(&JsonValue::string("257.7")));
    assert_eq!(precision.get("recent").unwrap().get("raw_token"), Some(&JsonValue::string("262.8")));
    assert_eq!(basis.get("multiplier_rounding").unwrap().get("mode"), Some(&JsonValue::string("half_even")));
    for (role, year, monthly, raw, applied) in [
        ("prior", 2024, "257.74", "12887/50", "2577/10"),
        ("recent", 2025, "262.84", "6571/25", "1314/5"),
    ] {
        let annual = case.get(&format!("{role}_annual")).unwrap();
        assert_eq!(annual.get("raw_monthly_mean_exact"), Some(&JsonValue::string(raw)));
        assert_eq!(annual.get("applied_annual_value_exact"), Some(&JsonValue::string(applied)));
        assert_eq!(annual.get("mean_minus_published_exact"), Some(&JsonValue::string("1/25")));
        let set = case.get("monthly_sets").unwrap().get(role).unwrap();
        assert_eq!(set.get("calendar_year"), Some(&JsonValue::unsigned(year)));
        assert_eq!(set.get("observed_months"), Some(&JsonValue::unsigned(12)));
        let rows = array(set.get("observations").unwrap()); assert_eq!(rows.len(), 12);
        for (index, row) in rows.iter().enumerate() {
            assert_eq!(row.get("month"), Some(&JsonValue::unsigned(index as u64 + 1)));
            assert_eq!(row.get("raw_token"), Some(&JsonValue::string(monthly)));
            assert_eq!(row.get("status"), Some(&JsonValue::string("unmarked")));
        }
    }
    let controls = case.get("benchmark_controls").unwrap();
    assert_eq!(controls.get("profile"), Some(&JsonValue::string("D-11-July-2026")));
    for key in ["conforms", "unadjusted_series_matches", "signed_adjustment_matches", "published_one_decimal_precision",
        "published_annual_figures_match", "published_multiplier_matches"] {
        assert_eq!(controls.get(key), Some(&JsonValue::Bool(true)), "{key}");
    }
    let historical = case.get("b5_historical_comparator").unwrap();
    assert_eq!(historical.get("millionths"), Some(&JsonValue::unsigned(1_014_222)));
    assert_eq!(historical.get("difference_from_published_millionths"), Some(&JsonValue::Number("-68".into())));
    assert_eq!(historical.get("matches_published"), Some(&JsonValue::Bool(false)));
    for key in ["served_filing_cut", "served_legal_cut", "served_source_cut", "owner_declared_interpretation_cut"] {
        assert_eq!(case.get(key).unwrap().get("anchor"), Some(&JsonValue::string(&setup.anchor)));
    }
    assert_eq!(case.get("served_filing_cut").unwrap().get("sequence"), Some(&JsonValue::unsigned(1)));
    assert_eq!(case.get("served_legal_cut").unwrap().get("sequence"), Some(&JsonValue::unsigned(1)));
    assert_eq!(array(case.get("source_evidence").unwrap()).len(), 2);
    assert!(!array(case.get("evidence_refs").unwrap()).is_empty());
    assert!(case.get("untrusted").is_none());
    let source_text = array(&data["untrusted"]); assert_eq!(source_text.len(), 8);
    for term in source_text {
        let JsonValue::Object(fields) = term else { panic!("standard source-text object required") };
        assert_eq!(fields.len(), 4);
        let text = term.get("text").unwrap().as_str().unwrap();
        assert_eq!(term.get("sha256"), Some(&JsonValue::string(sha(text.as_bytes()).to_hex())));
        assert!(term.get("source_ref").unwrap().as_str().unwrap().contains(".."));
    }
    let line = reply.envelope.encode_line().unwrap();
    let restored = fpline_envelope::Envelope::decode_line(&line).unwrap();
    assert_eq!(restored.data(), data);
    assert_eq!(restored.anchor(), reply.envelope.anchor());
    assert_eq!(setup.rig.node.ledger().all_heads(), heads); assert_eq!(setup.rig.node.cas().published_roots(), &roots);
}

#[test]
fn schema_ten_restores_notice_sources_and_repeats_the_same_retained_cut() {
    let setup = Setup::new(&[Case::benchmark("restart2026")]);
    let inputs = setup.inputs.clone();
    let owner = setup.deployment(&inputs);
    let restored = FilingDeploymentConfig::parse(&json::encode(&owner).unwrap()).unwrap();
    assert_eq!(restored.policy_digest(), setup.rig.fixture.disclosure.digest());
    let mut setup = setup.deploy(&inputs);
    let request = args(&setup.anchor, 2026, Some("restart2026"));
    let first = setup.call(request.clone()); ok(&first);
    setup.rig.time(400);
    let mut setup = setup.deploy(&inputs);
    let heads = setup.rig.node.ledger().all_heads(); let roots = setup.rig.node.cas().published_roots().clone();
    let replay = setup.call(request.clone()); ok(&replay);
    assert_eq!(first.envelope.data(), replay.envelope.data());
    let repeated = setup.call(request); ok(&repeated);
    assert_eq!(replay.envelope.data(), repeated.envelope.data());
    assert_eq!(setup.rig.node.ledger().all_heads(), heads); assert_eq!(setup.rig.node.cas().published_roots(), &roots);
}

#[test]
fn selected_year_and_exact_selector_control_a_deterministic_partial_roster() {
    let setup = Setup::new(&[
        Case::benchmark("zeta"), Case { name: "history2025", year: 2025, fault: Fault::None }, Case::benchmark("alpha"),
    ]);
    let inputs = setup.inputs.clone(); let mut setup = setup.deploy(&inputs);
    let roster = setup.call(args(&setup.anchor, 2026, None)); ok(&roster); bounded_qualification(&roster);
    assert_eq!(roster.envelope.data()["selected_case_count"], JsonValue::unsigned(2));
    let selected = array(&roster.envelope.data()["cases"]);
    assert_eq!(selected.iter().map(|row| row.get("id").unwrap().as_str().unwrap()).collect::<Vec<_>>(), ["alpha", "zeta"]);
    let one = setup.call(args(&setup.anchor, 2026, Some("alpha"))); ok(&one); bounded_qualification(&one);
    assert_eq!(case(&one).get("id"), Some(&JsonValue::string("alpha")));
    let history = setup.call(args(&setup.anchor, 2025, None)); ok(&history); bounded_qualification(&history);
    assert_eq!(case(&history).get("computed_multiplier"), Some(&JsonValue::string("1.019976")));
    assert_eq!(case(&history).get("benchmark_controls").unwrap().get("profile"), Some(&JsonValue::string("captured_notice_basis")));
}

#[test]
fn independently_printed_multiplier_mismatch_and_missing_month_are_typed_failures() {
    for (fault, state) in [(Fault::PublishedMismatch, "mismatch"), (Fault::MissingMonth, "incomplete")] {
        let setup = Setup::new(&[Case { fault, ..Case::benchmark("negative2026") }]);
        let inputs = setup.inputs.clone(); let mut setup = setup.deploy(&inputs);
        let reply = setup.call(args(&setup.anchor, 2026, None)); refused(&reply, 270); bounded_qualification(&reply);
        assert_eq!(reply.envelope.data()["conforms"], JsonValue::Bool(false));
        let case = case(&reply); assert_eq!(case.get("state"), Some(&JsonValue::string(state)));
        if fault == Fault::PublishedMismatch {
            assert_eq!(case.get("reason"), Some(&JsonValue::string("published_multiplier_mismatch")));
            assert_eq!(case.get("computed_millionths"), Some(&JsonValue::unsigned(1_014_290)));
            assert_eq!(case.get("published_millionths"), Some(&JsonValue::unsigned(1_014_291)));
            assert_eq!(case.get("residual_millionths"), Some(&JsonValue::Number("-1".into())));
        } else {
            assert!(case.get("computed_millionths").is_none());
            assert_eq!(reply.envelope.data()["matched_case_count"], JsonValue::unsigned(0));
        }
    }
}

#[test]
fn matching_source_arithmetic_does_not_override_2026_sign_or_precision_controls() {
    for (fault, control) in [(Fault::WrongAdjustment, "signed_adjustment_matches"),
        (Fault::WrongPrecision, "published_one_decimal_precision")] {
        let setup = Setup::new(&[Case { fault, ..Case::benchmark("controls2026") }]);
        let inputs = setup.inputs.clone(); let mut setup = setup.deploy(&inputs);
        let reply = setup.call(args(&setup.anchor, 2026, None)); refused(&reply, 270); bounded_qualification(&reply);
        let case = case(&reply);
        assert_eq!(case.get("state"), Some(&JsonValue::string("mismatch")));
        assert_eq!(case.get("published_comparison_conforms"), Some(&JsonValue::Bool(true)));
        assert_eq!(case.get("benchmark_controls").unwrap().get(control), Some(&JsonValue::Bool(false)));
        assert_eq!(case.get("conforms"), Some(&JsonValue::Bool(false)));
    }
}

#[test]
fn stage_selector_preserves_default_notice_results_and_rejects_unrelated_routes() {
    let setup = Setup::new(&[Case::benchmark("stage2026")]);
    let inputs = setup.inputs.clone(); let mut setup = setup.deploy(&inputs);
    let request = args(&setup.anchor, 2026, None);
    let default = setup.call(request.clone()); ok(&default);
    for stage in [JsonValue::string("multipliers"), JsonValue::Null] {
        let mut explicit = request.clone(); explicit.insert("stage".into(), stage);
        let reply = setup.call(explicit); ok(&reply);
        assert_eq!(reply.envelope.data(), default.envelope.data());
        assert_eq!(reply.envelope.anchor(), default.envelope.anchor());
    }
    for stage in [JsonValue::string("unknown"), JsonValue::Bool(true)] {
        let mut invalid = request.clone(); invalid.insert("stage".into(), stage);
        let reply = setup.call(invalid); refused(&reply, 201); hidden(&reply);
        assert!(reply.human.contains("KA-RB-02 stage must be multipliers or movements."));
    }
    // A stage is a KA-RB-02 selector; other producers reject it before trying
    // to resolve their absent captured inputs or interpreting their operands.
    for ka_id in ["KA-RB-01", "KA-RB-03", "KA-RB-04"] {
        let reply = setup.call(BTreeMap::from([
            ("ka_id".into(), JsonValue::string(ka_id)),
            ("stage".into(), JsonValue::string("movements")),
        ]));
        refused(&reply, 201); hidden(&reply);
        assert!(reply.human.contains("stage is supported only for KA-RB-02."));
    }
}
