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

fn forecast_call(setup: &mut Setup, verb: &str, args: Args) -> ServiceReply {
    setup.rig.node.dispatch(ServiceRequest {
        credential: setup.rig.credential.clone(), peer_uid: 501, audience: "fplined".into(),
        verb: verb.into(), args, idempotency_key: (verb == "forecast.register")
            .then(|| format!("fpline1:{}:fc:C001060:p700.line9:FY2026:g0", world())),
    })
}

fn comparator_request(setup: &Setup, revenue: bool, factor: u64, digest: Digest) -> Args {
    let (kind, index) = if revenue { ("oil.page700.revenue", "captured:oil_index_multiplier") }
        else { ("oil.page700.cos", "captured:ppi_fg_ratio:WPUFD49207:2025/2024") };
    let card = object([
        ("card_key", JsonValue::string("synthetic-notice")), ("kind", JsonValue::string(kind)), ("unit", JsonValue::string("USD")), ("year", JsonValue::unsigned(2026)),
        ("internal_respondent_name", JsonValue::string("Synthetic")), ("internal_cid", JsonValue::string("C001060")),
        ("is_t1_nowcast", JsonValue::Bool(true)), ("horizon_kind", JsonValue::string("annual_unconditioned")),
        ("is_annual_labelled", JsonValue::Bool(true)), ("ytd_vintage_present", JsonValue::Bool(false)),
        ("anchor_id", JsonValue::string(&setup.anchor)), ("cutoff_unix_secs", JsonValue::unsigned(at(220).unix_seconds() as u64)),
        ("resolution_policy", JsonValue::string("first_published")),
    ]);
    let prior = object([
        ("year", JsonValue::unsigned(2025)), ("support", JsonValue::string("annual")), ("unit", JsonValue::string("USD")), ("kind", JsonValue::string(kind)),
        ("respondent_id", JsonValue::string("C001060")), ("fact_id", JsonValue::string("ff_prior")), ("fact_digest", JsonValue::string(hash(kind.as_bytes()).to_hex())),
        ("vintage", JsonValue::string("as_of_cutoff")), ("published_at_unix_secs", JsonValue::unsigned(at(-100).unix_seconds() as u64)),
        ("value_minor", JsonValue::string("100000000")),
    ]);
    let recipe = object([
        ("schema", JsonValue::string("fpline.t1-comparators/1")), ("card_key", JsonValue::string("synthetic-notice")),
        ("index_ref", JsonValue::string(index)), ("index_multiplier_millionths", JsonValue::unsigned(factor)), ("recipe_id", JsonValue::string("notice")),
        ("persistence_rule", JsonValue::string("annual")), ("climatology_window_years", JsonValue::unsigned(5)), ("min_clim_history_years", JsonValue::unsigned(3)),
        ("history", JsonValue::Array(vec![prior])), ("manifest_digest", JsonValue::string(hash(b"synthetic manifest").to_hex())),
        ("series_digest", JsonValue::string(digest.to_hex())), ("registry_epoch", JsonValue::unsigned(1)), ("minor_scale", JsonValue::unsigned(2)),
        ("series_available_at", JsonValue::unsigned(setup.inputs[0].spec.cut.at().unix_seconds() as u64)), ("ytd_available_at", JsonValue::Null),
    ]);
    BTreeMap::from([("cards".into(), JsonValue::Array(vec![card])), ("baseline".into(), recipe)])
}

#[test]
fn t1_pinned_notice_and_unadjusted_ppi_follow_the_same_guarded_source() {
    let setup = Setup::new(&[Case::benchmark("comparator2026")]);
    let inputs = setup.inputs.clone();
    let pin = inputs[0].fingerprint().unwrap();
    let owner = FilingDeploymentConfig::parse(&json::encode(&setup.deployment(&inputs)).unwrap()).unwrap();
    let log = fpline_forecast::ed25519_pubkey_from_seed(&[31; 32]);
    let witness = fpline_forecast::ed25519_pubkey_from_seed(&[47; 32]);
    let root = sha256_bytes(b"");
    let pinned = at(-100).unix_seconds();
    let policy = fpline_forecast::transparency::PinnedLog::new("notice-log", log, witness, 0, root, pinned).unwrap();
    let hex = |d| JsonValue::string(Digest::from_bytes(d).to_hex());
    let config = object([
        ("schema", JsonValue::string("fpline.forecast-log-policies/1")),
        ("logs", JsonValue::Array(vec![object([
            ("question_id", JsonValue::string("synthetic-notice")), ("log_id", JsonValue::string("notice-log")),
            ("log_key", hex(log)), ("witness_key", hex(witness)), ("pinned_root", hex(root)),
            ("pinned_size", JsonValue::unsigned(0)), ("pinned_at_unix_secs", JsonValue::Number(pinned.to_string())),
        ])])),
    ]);
    let mut setup = setup.open_daemon(|node| {
        node.install_filing_deployment(owner).unwrap();
        node.install_forecast_log_policies(fpline_service::forecast_log::ForecastLogPolicies::parse(
            &json::encode(&config).unwrap()).unwrap()).unwrap();
    });
    let evaluate = "forecast.real_lane.evaluate";
    // The two annual values are 262.8 and 257.7. Only revenue uses the signed adjustment.
    for (revenue, multiplier, expected) in [(true, 1_014_290, "101429000"), (false, 1_019_790, "101979000")] {
        let args = comparator_request(&setup, revenue, multiplier, pin);
        let preview = forecast_call(&mut setup, evaluate, args);
        ok(&preview);
        let bundle = &preview.envelope.data()["baseline_bundle"];
        assert_eq!(bundle.get("series_provenance"), Some(&JsonValue::string("captured_notice")));
        assert!(bundle.get("series_digest").is_none());
        assert_eq!(bundle.get("arms").unwrap().get("persistence_x_index").unwrap().get("value_minor"), Some(&JsonValue::string(expected)));
        for (factor, declaration) in [(multiplier + 1, pin), (multiplier, hash(b"wrong notice"))] {
            let bad = comparator_request(&setup, revenue, factor, declaration);
            let reply = forecast_call(&mut setup, evaluate, bad);
            refused(&reply, 270);
            assert!(!reply.envelope.data().contains_key("baseline_bundle"));
        }
    }
    let mut register = comparator_request(&setup, false, 1_019_790, pin);
    let policy = object([
        ("source_locator", JsonValue::string("fixture:page700")), ("target_end_unix_secs", JsonValue::unsigned(1_798_761_600)),
        ("vintage", JsonValue::string("first_published")), ("first_disclosure_search", JsonValue::string("synthetic first filing")),
        ("information_cutoff_unix_secs", JsonValue::unsigned(at(220).unix_seconds() as u64)),
        ("source_policy", JsonValue::string(hash(b"fixture source").to_hex())), ("time_policy", JsonValue::string(policy.policy_digest().to_hex())),
    ]);
    register.extend(Args::from([
        ("question_id".into(), JsonValue::string("synthetic-notice")), ("respondent_id".into(), JsonValue::string("C001060")),
        ("nowcast".into(), JsonValue::Bool(true)), ("target_start_unix_secs".into(), JsonValue::unsigned(1_767_225_600)),
        ("quantity".into(), JsonValue::string("page700_cos")), ("unit".into(), JsonValue::string("USD")), ("as_of".into(), JsonValue::string(&setup.anchor)),
        ("mean".into(), JsonValue::string("1000000")), ("std_dev".into(), JsonValue::string("10")), ("resolution_policy".into(), policy),
    ]));
    let reply = forecast_call(&mut setup, "forecast.register", register);
    ok(&reply);
    let args = Args::from([("registration_id".into(), reply.envelope.data()["registration_id"].clone())]);
    let mut setup = setup.deploy(&inputs);
    let restored = forecast_call(&mut setup, "forecast.show", args.clone());
    ok(&restored);
    assert_eq!(restored.envelope.data()["comparator_bundle"].get("series_digest"), Some(&JsonValue::string(pin.to_hex())));
    let mut setup = setup.deploy(&[]);
    let unavailable = forecast_call(&mut setup, "forecast.show", args);
    refused(&unavailable, 270);
    for key in ["registration", "opening", "comparator_bundle"] {
        assert!(!unavailable.envelope.data().contains_key(key));
    }
}
