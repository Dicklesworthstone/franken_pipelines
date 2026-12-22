use super::*;
use fpline_envelope::{ExitCode, JsonValue, json};
use fpline_service::{FilingReadConfig, FilingReader, ServiceReply, ServiceRequest,
    filing_config::FilingDeploymentConfig};
#[path = "../filing_config_common/mod.rs"] mod owner_config;

type Args = BTreeMap<String, JsonValue>;

pub(super) fn configure(setup: &mut Setup, declaration: bool) {
    let config = FilingReadConfig::new(registry(), setup.rig.fixture.disclosure.clone(), BTreeMap::from([(
        id("reader"), FilingReader { scope: setup.scope.clone(), purpose: id("analysis"), usage: setup.rig.fixture.usage.clone() },
    )])).unwrap().with_rev_cos_inputs(if declaration { vec![setup.input.clone()] } else { vec![] }).unwrap();
    setup.rig.node.configure_filing_reads(config).unwrap();
}
pub(super) fn args(setup: &Setup) -> Args { BTreeMap::from([
    ("recipe".into(), JsonValue::string("rev-cos")), ("company_id".into(), JsonValue::string("C001060")),
    ("year".into(), JsonValue::unsigned(setup.input.spec.calendar_year as u64)),
    ("as_of".into(), JsonValue::string(&setup.anchor)), ("vintage".into(), JsonValue::string("latest-at-cut")),
]) }
pub(super) fn call(setup: &mut Setup, verb: &str, args: Args, key: Option<&str>) -> ServiceReply {
    setup.rig.node.dispatch(ServiceRequest { credential: setup.rig.credential.clone(), peer_uid: 501,
        audience: "fplined".into(), verb: verb.into(), args, idempotency_key: key.map(str::to_owned) })
}
pub(super) fn ok(reply: &ServiceReply) { assert_eq!(reply.exit, ExitCode::Ok, "{}", reply.human); assert!(reply.envelope.refusal().is_none()); }
pub(super) fn refused(reply: &ServiceReply, code: u16) {
    assert_ne!(reply.exit, ExitCode::Ok, "{}", reply.human);
    assert_eq!(reply.envelope.refusal().unwrap().code(), code, "{}", reply.human);
}
fn hidden(reply: &ServiceReply) {
    assert_ne!(reply.exit, ExitCode::Ok, "{}", reply.human);
    for key in ["legal_inputs", "clauses", "filing_inputs", "basis_rows", "coverage", "ratio_exact",
        "calculation_digest", "outcome_json", "cas_blake3", "screen_cas_blake3", "found_live",
        "classification_coverage", "cohort", "cohort_digest", "carriers", "revenue_partitions", "partition_digest"] {
        assert!(!reply.envelope.data().contains_key(key), "hidden revenue/COS archive exposed {key}");
    }
    if let Some(untrusted) = reply.envelope.data().get("untrusted") { assert_eq!(untrusted, &JsonValue::Array(vec![])); }
}
fn assert_untrusted_clauses(setup: &Setup, reply: &ServiceReply) {
    let resolved = setup.selected();
    let lane = if resolved.restrictions.label.is_public() { "public".to_owned() }
        else { format!("label.{}", resolved.restrictions.label.digest()) };
    let JsonValue::Array(untrusted) = &reply.envelope.data()["untrusted"] else { panic!("standard untrusted source-text array required") };
    let JsonValue::Array(clauses) = &reply.envelope.data()["clauses"] else { panic!("typed source-clause provenance required") };
    assert_eq!(untrusted.len(), resolved.clauses.len()); assert_eq!(clauses.len(), resolved.clauses.len());
    for clause in &resolved.clauses {
        let source = untrusted.iter().find(|source| source.get("source_ref")
            == Some(&JsonValue::string(clause.fact.to_string()))).unwrap();
        let JsonValue::Object(fields) = source else { panic!("untrusted source-text object required") };
        assert_eq!(fields.len(), 4);
        assert_eq!(fields["text"], JsonValue::string(&clause.text));
        assert_eq!(fields["sha256"], JsonValue::string(sha(clause.text.as_bytes()).to_hex()));
        assert_eq!(fields["lane"], JsonValue::string(&lane));
        let typed = clauses.iter().find(|source| source.get("fact_id")
            == Some(&JsonValue::string(clause.fact.to_string()))).unwrap();
        assert!(typed.get("untrusted_source_text").is_none()); assert!(typed.get("text").is_none());
    }
}
fn assert_diff_visibility(setup: &mut Setup, from: &str, screen: &str, visible: bool) {
    let reply = call(setup, "anchor.diff", BTreeMap::from([
        ("from".into(), JsonValue::string(from)), ("kind".into(), JsonValue::string("screen.ratebase")),
        ("subject".into(), JsonValue::string(screen)), ("limit".into(), JsonValue::unsigned(1)),
    ]), None);
    ok(&reply); let data = reply.envelope.data();
    let JsonValue::Array(entries) = &data["entries"] else { panic!("missing revenue/COS diff entries") };
    assert_eq!(entries.len(), usize::from(visible)); assert_eq!(data["complete"], JsonValue::Bool(true));
    assert_eq!(data["next_cursor"], JsonValue::Null);
    assert_eq!(data["seen_delta_count"], JsonValue::unsigned(usize::from(visible) as u64));
    if visible { assert_eq!(entries[0].get("subject"), Some(&JsonValue::string(screen))); }
    else { assert!(data["counts"].get("screen.ratebase").is_none()); }
}
pub(super) fn archive_body(reply: &ServiceReply, key: &str) -> Args {
    let mut body = reply.envelope.data().clone();
    for name in ["disclosure_policy_epoch", "disclosure_policy_digest"] { body.remove(name); }
    body.insert("report_year".into(), body["year"].clone());
    body.insert("cut_anchor_id".into(), body["input_anchor"].clone());
    body.insert("cut_anchor_digest".into(), body["input_anchor_digest"].clone());
    let world = world().to_string(); let scoped = format!("{}:{world}:6:reader:{key}", world.len());
    body.insert("write_key_digest".into(), JsonValue::string(hash(scoped.as_bytes()).to_hex())); body
}
fn deployment(setup: &Setup, inputs: Vec<RevCosInput>) -> JsonValue {
    let fixture = &setup.rig.fixture;
    let mut value = owner_config::bundle(&world(), fixture.disclosure.epoch(), &Label::public(),
        &fixture.entitlements, &fixture.current_rights, &setup.scope, &fixture.usage);
    let fields = owner_config::map(&mut value);
    fields.insert("schema".into(), JsonValue::string("fpline.filing-deployment/7"));
    for key in ["return_mappings", "cross_schedule_inputs", "keystone_inputs", "pct_inputs", "page520_panels"] {
        fields.insert(key.into(), JsonValue::Array(vec![]));
    }
    fields.insert("rev_cos_inputs".into(), JsonValue::Array(inputs.iter().map(|input|
        json::parse(&encode_rev_cos_input(input).unwrap()).unwrap()).collect())); value
}
fn reopen_with_wording(mut setup: Setup) -> Setup {
    let Rig { dir, node, fixture, plan, scope, clock, .. } = setup.rig; drop(node);
    let mut node = ServiceNode::open_with_clock(ProcessRole::Harvester, &dir, world(), [73; 32],
        Some(include_str!("../../../../registries/wording.toml")), Box::new(clock.clone())).unwrap();
    let credential = node.sessions_mut().issue("reader", [ServiceRoleCap::PublicRead, ServiceRoleCap::OperatorRead,
        ServiceRoleCap::FilingWrite, ServiceRoleCap::Harvester].into_iter().collect(), CallerSurface::Service, "fplined", 501);
    setup.rig = Rig { dir, node, credential, fixture, plan, scope, clock }; setup
}

fn cohort_args(setup: &Setup) -> Args {
    let mut request = args(setup);
    request.remove("company_id");
    request.insert("recipe".into(), JsonValue::string("basis_coverage"));
    request
}

#[test]
fn coverage_replays_annual_totals_even_when_movement_evidence_is_incomplete() {
    // Same endpoints. Two successive tariff periods on item A together
    // contribute exactly 80% of the annual revenue. The third movement's
    // prose is ambiguous and the remaining revenue has no determinant.
    let mut first = planned("committed-clause", RateBasisKind::Negotiated, Some("30"), 2025);
    first.item = "item-a";
    first.period = TimeInterval::new(date(2025, 1, 1), date(2025, 7, 1)).unwrap();
    let mut second = planned("indexed-clause", RateBasisKind::Index, Some("50"), 2025);
    second.item = "item-a";
    second.period = TimeInterval::new(date(2025, 7, 1), date(2026, 1, 1)).unwrap();
    let mut setup = setup(2025, "100", Some("80"), vec![
        second, planned("unrecognized", RateBasisKind::Index, Some("10"), 2025), first,
    ]);
    configure(&mut setup, true);
    let heads = setup.rig.node.ledger().all_heads();
    let roots = setup.rig.node.cas().published_roots().clone();
    let request = cohort_args(&setup);
    let reply = call(&mut setup, "ratebase.screen", request.clone(), None);
    ok(&reply);
    let data = reply.envelope.data();
    assert_eq!(data["carrier_count"], JsonValue::unsigned(1));
    assert_eq!(data["missing_revenue_count"], JsonValue::unsigned(0));
    assert_eq!(data["input_anchor"], JsonValue::string(&setup.anchor));
    assert_eq!(data["stage"], JsonValue::string("GATE-RB-06/M1/t3"));
    for flag in ["assured", "classifier_qualified", "known_answer_qualified", "slot_promoted", "population_receipted"] {
        assert_eq!(data[flag], JsonValue::Bool(false));
    }
    let coverage = &data["classification_coverage"];
    assert_eq!(coverage.get("confirmed_share_exact"), Some(&JsonValue::string("4/5")));
    assert_eq!(coverage.get("unresolved_share_exact"), Some(&JsonValue::string("1/10")));
    assert_eq!(coverage.get("other_unknown_share_exact"), Some(&JsonValue::string("1/10")));
    assert_eq!(coverage.get("meets_80_percent_diagnostic"), Some(&JsonValue::Bool(true)));
    assert_eq!(coverage.get("qualified"), Some(&JsonValue::Bool(false)));
    let JsonValue::Array(cohort) = &data["cohort"] else { panic!() };
    let JsonValue::Array(members) = &data["carriers"] else { panic!() };
    assert_eq!(cohort.len(), 1);
    assert_eq!(members.len(), 1);
    assert_eq!(cohort[0].get("company_id"), Some(&JsonValue::string("C001060")));
    let fact = cohort[0].get("revenue_fact").unwrap();
    let selected = setup.selected();
    let revenue = selected.view.inputs().revenue.as_ref().unwrap().fact();
    assert_eq!(fact.get("fact_id"), Some(&JsonValue::string(revenue.id().as_str())));
    assert_eq!(fact.get("source_sha256"), Some(&JsonValue::string(revenue.source_sha256().to_hex())));
    let mut detail = args(&setup);
    detail.insert("recipe".into(), JsonValue::string("basis_review"));
    let review = call(&mut setup, "ratebase.screen", detail, None); ok(&review);
    let single = review.envelope.data();
    assert_eq!(members[0].get("partition_digest"), Some(&single["partition_digest"]));
    assert_eq!(members[0].get("classification_coverage"), Some(coverage));
    assert_eq!(coverage, &single["classification_coverage"]);
    let JsonValue::Array(parts) = &single["revenue_partitions"] else { panic!() };
    assert_eq!(parts.len(), 3);
    assert!(parts.iter().all(|row| row.get("determinant_fact").unwrap().as_str().is_some()));
    assert_eq!(call(&mut setup, "ratebase.screen", request.clone(), None).envelope.data(), data);
    for key in ["company_id", "denominator", "classification_coverage"] {
        let mut forged = request.clone();
        forged.insert(key.into(), JsonValue::string("C001060"));
        refused(&call(&mut setup, "ratebase.screen", forged, None), 201);
    }
    let mut unversioned = request.clone(); unversioned.remove("vintage");
    refused(&call(&mut setup, "ratebase.screen", unversioned, None), 221);
    let mut missing = request; missing.insert("year".into(), JsonValue::unsigned(2024));
    let denied = call(&mut setup, "ratebase.screen", missing, None);
    hidden(&denied);
    assert_eq!(setup.rig.node.ledger().all_heads(), heads);
    assert_eq!(setup.rig.node.cas().published_roots(), &roots);
}

#[test]
fn nil_filed_revenue_preserves_the_unscored_member_and_refuses_full_coverage() {
    let mut setup = setup_with_variant(2025, "0", Some("100"), vec![
        planned("committed-clause", RateBasisKind::Negotiated, Some("75"), 2025),
    ], Variation::NilRevenue);
    configure(&mut setup, true);
    let request = cohort_args(&setup);
    let reply = call(&mut setup, "ratebase.screen", request, None);
    refused(&reply, 270);
    let data = reply.envelope.data();
    assert_eq!(data["missing_revenue_count"], JsonValue::unsigned(1));
    let JsonValue::Array(members) = &data["cohort"] else { panic!() };
    assert_eq!(members.len(), 1);
    assert_eq!(members[0].get("revenue_minor"), Some(&JsonValue::Null));
    assert!(members[0].get("revenue_fact").unwrap().get("fact_id").is_some());
    let coverage = &data["classification_coverage"];
    assert_eq!(coverage.get("confirmed_share_exact"), Some(&JsonValue::Null));
    assert_eq!(coverage.get("meets_80_percent_diagnostic"), Some(&JsonValue::Null));
    assert_eq!(coverage.get("disposition"), Some(&JsonValue::string("not_run")));
}

#[test]
fn cited_but_unallocated_revenue_and_owner_disagreements_never_count_as_confirmed() {
    for (amount, kind, share) in [
        (None, RateBasisKind::Negotiated, "other_unknown_share_exact"),
        (Some("100"), RateBasisKind::Index, "conflicted_share_exact"),
    ] {
        let mut setup = setup(2025, "100", Some("90"), vec![planned("committed-clause", kind, amount, 2025)]);
        configure(&mut setup, true);
        let request = cohort_args(&setup);
        let reply = call(&mut setup, "ratebase.screen", request, None);
        ok(&reply);
        let coverage = &reply.envelope.data()["classification_coverage"];
        assert_eq!(coverage.get("documented_total_minor"), Some(&JsonValue::string("10000")));
        assert_eq!(coverage.get("confirmed_share_exact"), Some(&JsonValue::string("0/1")));
        assert_eq!(coverage.get(share), Some(&JsonValue::string("1/1")));
        assert_eq!(coverage.get("impossible_share_exact"), Some(&JsonValue::string("0/1")));
        assert_eq!(coverage.get("kill_fired"), Some(&JsonValue::Bool(false)));
    }
}

#[test]
fn clause_review_checks_retained_text_without_changing_owner_results_or_registration() {
    for (name, method, agreement) in [
        ("committed-clause", RateBasisKind::Negotiated, JsonValue::Bool(true)),
        ("committed-clause", RateBasisKind::Index, JsonValue::Bool(false)),
        ("ambiguous", RateBasisKind::Index, JsonValue::Null),
    ] {
        let mut setup = setup(2025, "84", Some("100"), vec![planned(name, method, Some("84"), 2025)]);
        configure(&mut setup, true);
        let mut request = args(&setup);
        let heads = setup.rig.node.ledger().all_heads();
        let source = call(&mut setup, "ratebase.screen", request.clone(), None); ok(&source);
        assert!(!source.envelope.data().contains_key("basis_reviews"));
        request.insert("recipe".into(), JsonValue::string("basis_review"));
        let reply = call(&mut setup, "ratebase.screen", request.clone(), None); ok(&reply);
        assert_untrusted_clauses(&setup, &reply);
        let data = reply.envelope.data();
        assert_eq!(data["source_recipe"], JsonValue::string("rev_cos"));
        assert_eq!(data["classifier_qualified"], JsonValue::Bool(false));
        for key in ["basis_rows", "coverage", "ratio_exact", "state", "source_calculation_digest", "input_anchor_digest"] {
            assert_eq!(data[key], source.envelope.data()[key]);
        }
        assert_ne!(data["calculation_digest"], source.envelope.data()["calculation_digest"]);
        let JsonValue::Array(rows) = &data["basis_reviews"] else { panic!() };
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].get("agrees_with_owner"), Some(&agreement));
        let disposition = rows[0].get("disposition").unwrap();
        let JsonValue::Array(findings) = rows[0].get("findings").unwrap() else { panic!() };
        assert_eq!(findings.len(), 1);
        assert!(findings[0].get("text").is_none());
        assert_eq!(findings[0].get("fact_id"), Some(&JsonValue::string(setup.facts[0].to_string())));
        if name == "ambiguous" {
            assert_eq!(disposition.get("state"), Some(&JsonValue::string("unresolved")));
            assert_eq!(findings[0].get("kind"), Some(&JsonValue::Null));
        } else {
            assert_eq!(disposition.get("kind"), Some(&JsonValue::string("negotiated")));
            assert_eq!(findings[0].get("text_sha256"), Some(&JsonValue::string(sha(b"Committed rate.").to_hex())));
        }
        let replay = call(&mut setup, "ratebase.screen", request.clone(), None); ok(&replay);
        assert_eq!(replay.envelope.data(), data);
        refused(&call(&mut setup, "ratebase.screen.register", request.clone(),
            Some("fpline1:sho.local.1:rsc:C001060:basis_review:FY2025:g0")), 201);
        request.insert("basis_reviews".into(), data["basis_reviews"].clone());
        refused(&call(&mut setup, "ratebase.screen", request, None), 201);
        assert_eq!(setup.rig.node.ledger().all_heads(), heads);
    }
}

#[test]
fn rpc_resolves_installed_sources_and_refuses_caller_amounts_basis_rows_and_authority_flags() {
    let mut setup = setup(2025, "84", Some("100"), negotiated("84", 2025)); configure(&mut setup, true);
    let request = args(&setup);
    let heads = setup.rig.node.ledger().all_heads(); let roots = setup.rig.node.cas().published_roots().clone();
    let computed = call(&mut setup, "ratebase.screen", request.clone(), None); ok(&computed);
    assert_untrusted_clauses(&setup, &computed);
    let data = computed.envelope.data();
    assert_eq!(data["source_evidence_schema"], JsonValue::string("fpline.rev-cos-source/1"));
    assert_eq!(data["cell_fil_seq"], JsonValue::unsigned(3)); assert_eq!(data["cell_reg_seq"], JsonValue::unsigned(1));
    assert_eq!(data["ratio_exact"], JsonValue::string("21/25")); assert_eq!(data["state"], JsonValue::string("explained"));
    assert_eq!(data["basis_profile"], JsonValue::string(REV_COS_BASIS_PROFILE));
    assert_eq!(data["visibility"], JsonValue::string("internal")); assert_eq!(data["status"], JsonValue::string("screen-only"));
    for flag in ["assured", "slot_promoted", "known_answer_qualified", "classifier_qualified"] {
        assert_eq!(data[flag], JsonValue::Bool(false));
    }
    assert_eq!(data["docket_outcome"], JsonValue::string("not_assessed"));
    assert_eq!(data["index_applicability"], JsonValue::string("not_assessed"));
    for name in ["revenue", "filed_cos", "currency", "basis_rows", "rate_basis", "legal_status",
        "source_verified", "qualified", "classifier_qualified", "require_basis_join", "source_declaration", "untrusted"]
    {
        let mut forged = request.clone(); forged.insert(name.into(), JsonValue::string("1"));
        refused(&call(&mut setup, "ratebase.screen", forged, None), 201);
    }
    let mut unversioned = request.clone(); unversioned.remove("vintage");
    refused(&call(&mut setup, "ratebase.screen", unversioned, None), 221);
    let mut complete = request; complete.insert("require_complete".into(), JsonValue::Bool(true));
    ok(&call(&mut setup, "ratebase.screen", complete, None));
    assert_eq!(setup.rig.node.ledger().all_heads(), heads); assert_eq!(setup.rig.node.cas().published_roots(), &roots);
}

#[test]
fn completeness_preserves_missing_denominators_and_unknown_coverage_in_the_response() {
    for nil_cos in [false, true] {
        let mut setup = setup(2025, "100", if nil_cos { None } else { Some("100") }, negotiated("50", 2025));
        configure(&mut setup, true); let mut request = args(&setup);
        let computed = call(&mut setup, "ratebase.screen", request.clone(), None); ok(&computed);
        assert_eq!(computed.envelope.data()["coverage"].get("unknown_share_exact"), Some(&JsonValue::string("1/2")));
        assert_eq!(computed.envelope.data()["ratio_exact"], if nil_cos { JsonValue::Null } else { JsonValue::string("1/1") });
        request.insert("require_complete".into(), JsonValue::Bool(true));
        let incomplete = call(&mut setup, "ratebase.screen", request, None); refused(&incomplete, 270);
        for field in ["coverage", "ratio_exact", "ratio_unavailable", "basis_rows", "state"] {
            assert_eq!(incomplete.envelope.data()[field], computed.envelope.data()[field]);
        }
    }
}

#[test]
fn owner_schema_seven_restores_sources_and_rejects_ambiguous_carrier_year_declarations() {
    let mut setup = setup(2025, "84", Some("100"), negotiated("84", 2025));
    let value = deployment(&setup, vec![setup.input.clone()]);
    let parsed = FilingDeploymentConfig::parse(&json::encode(&value).unwrap()).unwrap();
    assert_eq!(parsed.world(), &world()); assert_eq!(parsed.policy_digest(), setup.rig.fixture.disclosure.digest());
    setup.rig.node.configure_filing_reads(parsed.into_read_config()).unwrap();
    let request = args(&setup); let result = call(&mut setup, "ratebase.screen", request, None); ok(&result);
    assert_eq!(result.envelope.data()["ratio_exact"], JsonValue::string("21/25"));
    for same_id in [true, false] {
        let mut other = setup.input.clone();
        if same_id { other.spec.calendar_year = 2024; } else { other.spec.id = id("ambiguous-owner-declaration"); }
        let duplicate = deployment(&setup, vec![setup.input.clone(), other]);
        assert!(FilingDeploymentConfig::parse(&json::encode(&duplicate).unwrap()).is_err());
    }
    let mut downgraded = value; owner_config::map(&mut downgraded).insert("schema".into(), JsonValue::string("fpline.filing-deployment/6"));
    assert!(FilingDeploymentConfig::parse(&json::encode(&downgraded).unwrap()).is_err());
}

#[test]
fn source_declaration_authority_changes_require_a_durable_policy_epoch_advance() {
    let setup = setup(2025, "84", Some("100"), negotiated("84", 2025));
    let original = deployment(&setup, vec![setup.input.clone()]);
    let mut changed_input = setup.input.clone();
    changed_input.spec.basis[0].instruments.values_mut().next().unwrap().values_mut().next().unwrap()
        .original_tag = Some("synthetic revised owner interpretation".into());
    let mut changed = deployment(&setup, vec![changed_input]);
    let parse = |value: &JsonValue| FilingDeploymentConfig::parse(&json::encode(value).unwrap()).unwrap();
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
    let advanced_fence = std::fs::read(&fence).unwrap(); assert_ne!(advanced_fence, original_fence);
    let mut node = open(); assert!(node.install_filing_deployment(parse(&original)).is_err());
    assert_eq!(std::fs::read(&fence).unwrap(), advanced_fence);
}

#[test]
fn real_ratebase_wording_lint_rejects_banned_claims_and_tariff_effectiveness_flags() {
    let mut setup = reopen_with_wording(setup(2025, "84", Some("100"), negotiated("84", 2025)));
    configure(&mut setup, true); let request = args(&setup);
    let mut allowed = request.clone(); allowed.insert("draft_note".into(), JsonValue::string("This screen is consistent with the cited source records."));
    ok(&call(&mut setup, "ratebase.screen", allowed, None));
    for (text, code) in [("This pipeline is over-earning.", 618), ("This rate is unjust.", 618), ("The rate is in effect.", 307)] {
        let mut note = request.clone(); note.insert("draft_note".into(), JsonValue::string(text));
        refused(&call(&mut setup, "ratebase.screen", note, None), code);
    }
}

#[test]
fn archives_require_exact_body_grants_and_replay_original_declarations_under_current_permissions() {
    let mut setup = setup(2025, "84", Some("100"), negotiated("84", 2025)); configure(&mut setup, true);
    let from = setup.anchor.clone(); let request = args(&setup);
    let computed = call(&mut setup, "ratebase.screen", request.clone(), None); ok(&computed);
    assert_untrusted_clauses(&setup, &computed);
    let key = format!("fpline1:{}:rsc:C001060:rev_cos:FY2025:g0", world());
    let body_bytes = json::encode(&JsonValue::Object(archive_body(&computed, &key))).unwrap(); let digest = hash(&body_bytes);
    let heads = setup.rig.node.ledger().all_heads(); let roots = setup.rig.node.cas().published_roots().clone();
    hidden(&call(&mut setup, "ratebase.screen.register", request.clone(), Some(&key)));
    assert_eq!(setup.rig.node.ledger().all_heads(), heads); assert_eq!(setup.rig.node.cas().published_roots(), &roots);
    for grant in &mut setup.rig.fixture.current_rights { grant.byte_objects.insert(digest); }
    setup.rig.fixture.refresh_disclosure(setup.rig.fixture.disclosure.epoch() + 1); configure(&mut setup, true);
    let registered = call(&mut setup, "ratebase.screen.register", request.clone(), Some(&key)); ok(&registered);
    assert_untrusted_clauses(&setup, &registered);
    let screen = registered.envelope.data()["screen_id"].as_str().unwrap().to_owned();
    let root = Digest::parse_hex(registered.envelope.data()["screen_cas_blake3"].as_str().unwrap()).unwrap();
    assert_eq!(setup.rig.node.cas().get_verified(root).unwrap().1, body_bytes);
    assert_eq!(registered.envelope.data()["already_prepared"], JsonValue::Bool(false));
    assert_diff_visibility(&mut setup, &from, &screen, true);
    let heads = setup.rig.node.ledger().all_heads(); let roots = setup.rig.node.cas().published_roots().clone();
    let replay = call(&mut setup, "ratebase.screen.register", request.clone(), Some(&key)); ok(&replay);
    assert_eq!(replay.envelope.data()["already_prepared"], JsonValue::Bool(true));
    assert_eq!(replay.envelope.data()["screen_id"], JsonValue::string(&screen));
    // Reopen with no installed declaration. Replay must recover the immutable
    // original source declaration and both original authority cuts.
    setup = setup.reopen(); configure(&mut setup, false);
    let replay = call(&mut setup, "ratebase.screen.register", request.clone(), Some(&key)); ok(&replay);
    assert_untrusted_clauses(&setup, &replay);
    assert_eq!(replay.envelope.data()["screen_id"], JsonValue::string(&screen));
    assert_eq!(replay.envelope.data()["ratio_exact"], JsonValue::string("21/25"));
    assert_eq!(replay.envelope.data()["cell_fil_seq"], JsonValue::unsigned(3));
    assert_eq!(replay.envelope.data()["cell_reg_seq"], JsonValue::unsigned(1));
    let explanation = BTreeMap::from([("id".into(), JsonValue::string(&screen))]);
    ok(&call(&mut setup, "explain.id", explanation.clone(), None));
    assert_diff_visibility(&mut setup, &from, &screen, true);
    assert_eq!(setup.rig.node.ledger().all_heads(), heads); assert_eq!(setup.rig.node.cas().published_roots(), &roots);
    let source = setup.input.spec.basis[0].instruments.values().next().unwrap().values().next().unwrap().source;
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
    hidden(&call(&mut setup, "explain.id", explanation, None));
    assert_eq!(setup.rig.node.ledger().all_heads(), heads); assert_eq!(setup.rig.node.cas().published_roots(), &roots);
}
