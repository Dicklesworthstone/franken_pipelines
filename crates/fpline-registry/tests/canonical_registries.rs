//! Canonical BD-018 / BD-951 / BD-048 / BD-096 registry bridge tests.

use fpline_registry::canonical::{
    CanonicalFlags, CanonicalGates, CanonicalIds, CanonicalQuestions, CanonicalRefusals,
    CanonicalReplayClasses, CanonicalVerbs,
};
use fpline_registry::{ErrorKind, Registry, Rows};

#[test]
fn pct_discovery_requires_the_year_cut_and_exact_trace() {
    let source = include_str!("../../../registries/questions.toml");
    let start = source.find("id = \"Q-REGR-01\"").unwrap();
    let card = CanonicalQuestions::embedded().get("Q-REGR-01").unwrap();
    assert_eq!(card.slots.iter().filter(|slot| slot.required)
        .map(|slot| slot.name.as_str()).collect::<Vec<_>>(), ["index_year"]);
    // Anchor each mutation on a field: the access prose also says latest-at-cut.
    for (from, to) in [
        ("pct_cursor", "string"), ("pct_page_size", "year"),
        ("required = true", "required = false"), ("required = false", "required = true"),
        ("vintage = \"latest-at-cut\"", "vintage = \"arbitrary\""),
        ("page_limit = 1", "page_limit = 2"),
        ("survey.provenance.show", "filing.get"), ("{fact_id}", "{movement}"),
        ("[221, 706]", "[221]"), ("discovery", "summary"),
    ] {
        let invalid = format!("{}{}", &source[..start], source[start..].replacen(from, to, 1));
        assert_ne!(invalid, source);
        assert!(CanonicalQuestions::load(&invalid).is_err(), "{from}");
    }
}

#[test]
fn ratebase_children_resolve_distinct_thresholds_without_adding_milestone_stages() {
    let gates = CanonicalGates::embedded();
    let rows = gates.ratebase_children();
    assert_eq!(rows.len(), 11);
    assert!(gates.stages_for_gate("GATE-RB-KA").is_empty());
    assert_eq!(rows.iter().filter(|r| r.acceptance_class == "pass").count(), 9);
    assert_eq!(rows[4].producer, "BD-078");
    assert_eq!(rows[5].producer, "BD-079");
    assert_ne!(rows[4].threshold_row_digest, rows[5].threshold_row_digest);
    let input = include_str!("../../../registries/gates.toml");
    for (from, to) in [
        ("slot = \"KA-RB-02/M0/movement\"", "slot = \"KA-RB-02/M0/multiplier\""),
        ("stage = \"M0/movement\"", "stage = \"M0/multiplier\""),
        ("threshold_row = \"gate_row:GATE-STORE-01\"", "threshold_row = \"gate_row:GATE-DATA-02\""),
        ("permitted_outcomes = [\"PASS\", \"FAIL\"]", "permitted_outcomes = [\"PASS\"]"),
        ("child_stages = [", "unbound = ["),
    ] {
        assert!(CanonicalGates::load(&input.replacen(from, to, 1)).is_err(), "{from}");
    }
}

#[test]
fn embedded_canonical_refusals_has_272_codes_tombstone_381_and_runtime_bridge() {
    let refs = CanonicalRefusals::embedded();
    assert_eq!(refs.rows().len(), 272);
    assert_eq!(refs.by_code(101).expect("101").name, "AllocationIncomplete");
    assert_eq!(refs.by_code(507).expect("507").exit, 8);
    assert_eq!(refs.by_code(507).expect("507").exit_display, "0/8");
    assert!(refs.by_code(381).is_none(), "381 is tombstoned, never live");
    assert_eq!(refs.tombstone(381).expect("tombstone 381").use_instead, "301");

    let runtime_toml = refs.to_runtime_refusal_toml();
    let loaded = Registry::load("canonical-refusals.toml", &runtime_toml)
        .expect("runtime bridge TOML must pass Registry::load and refusal_rules");
    let Rows::Refusals(rows) = loaded.rows() else {
        panic!("expected Refusals rows");
    };
    assert_eq!(rows.len(), 272);
}

#[test]
fn embedded_verbs_ids_flags_gates_and_stage_catalogue_validate() {
    let verbs = CanonicalVerbs::embedded();
    assert_eq!(verbs.rows().len(), 271);
    assert!(verbs.lookup("fpline").is_some());
    assert!(verbs.lookup("fpline stack show").is_some());
    let ka = verbs.lookup("fpline ratebase known-answer run").expect("known-answer verb");
    assert_eq!(ka.class, "compute");
    assert_eq!(ka.effect, "none");
    assert_eq!(ka.modes, "GSL");
    assert_eq!(ka.owner, "Tariff §19.8");
    assert!(ka.draft_remap.contains("ratebase reproduce kahn"));
    let shifted_err = CanonicalVerbs::load(
        "schema = 1\nregistry = \"verbs\"\nversion = \"0.1.0\"\n\n[[verb]]\ncanonical = \"fpline alignment compile run\"\nclass = \"Alignment §11\"\neffect = \"compute\"\nmodes = \"none\"\nowner = \"GSL\"\nmilestone = \"net.compile P3a:328\"\n",
    )
    .expect_err("column-shifted verb row must be rejected");
    assert_eq!(shifted_err.kind, ErrorKind::InvalidValue);
    let mode_substr_err = CanonicalVerbs::load(
        "schema = 1\nregistry = \"verbs\"\nversion = \"0.1.0\"\n\n[[verb]]\ncanonical = \"fpline survey demo show\"\nclass = \"read\"\neffect = \"none\"\nmodes = \"Survey §47\"\nowner = \"§47\"\n",
    )
    .expect_err("owner text containing S substring in modes must be rejected");
    assert_eq!(mode_substr_err.kind, ErrorKind::InvalidValue);

    let ids = CanonicalIds::embedded();
    assert_eq!(ids.crates().len(), 75);
    assert!(ids.retired_synonyms().len() >= 21);
    assert!(!ids.prefixes().is_empty());

    let flags = CanonicalFlags::embedded();
    assert_eq!(flags.flags().len(), 10);
    assert_eq!(flags.retired_flags().len(), 3);
    assert!(flags.flags().iter().all(|f| !f.name.is_empty() && !f.refuses_to_claim.is_empty()));
    let golden_flags = include_str!("../../../data/golden/bd-007/flags-6.5.toml");
    for f in flags.flags() {
        assert!(
            golden_flags.contains(&format!("name = \"{}\"", f.name)),
            "flag '{}' missing from pinned golden flags-6.5.toml",
            f.name
        );
    }
    for (alias, canon) in flags.retired_flags() {
        assert!(
            golden_flags.contains(&format!("\"{alias}\""))
                && golden_flags.contains(&format!("name = \"{canon}\"")),
            "retired alias '{alias}' -> '{canon}' missing from pinned golden flags-6.5.toml"
        );
    }

    let gates = CanonicalGates::embedded();
    assert!(gates.gates().len() >= 340);
    assert_eq!(gates.admissions().len(), 9);
    assert!(gates.stages().len() >= 100);
    assert!(gates.is_registered_gate_or_stage("GATE-CORE-02/M0/golden"));
    assert!(gates.is_registered_gate_or_stage("INT-AS-001/M0/profile:m0"));
    assert!(!gates.is_registered_gate_or_stage("KILL-DONATE/M6/cards/<tranche-id>"));
    assert!(!gates.is_registered_gate_or_stage("GATE-NONEXISTENT-999"));

    let m0_cat = gates
        .build_stage_catalogue(Some("M0"))
        .expect("M0 GateCatalogue must build cleanly from gates.toml");
    assert!(m0_cat.list_stages(None).len() >= 40);
    // INT-AS-001 has real profile stages in [[stage]] and must never receive a phantom duplicate "M0" stage.
    let int_as_stages: Vec<&str> = m0_cat
        .list_stages(None)
        .into_iter()
        .filter(|s| s.gate_id == "INT-AS-001")
        .map(|s| s.stage.as_str())
        .collect();
    assert!(!int_as_stages.is_empty(), "INT-AS-001 must have registered M0 stages");
    assert!(!int_as_stages.contains(&"M0"), "INT-AS-001 must not get a phantom duplicate M0 stage");
    for profile in ["m0", "m0-kill-fsql"] {
        let stage = format!("M0/profile:{profile}");
        let spec = m0_cat.show_stage("INT-AS-001", &stage).unwrap();
        assert_eq!(spec.admission_profile(), Some(profile));
        assert_eq!(spec.required_scope, format!("profile:{profile}"));
        assert_eq!(spec.required_subject, format!("subject:INT-AS-001/{stage}"));
        assert_eq!(spec.claim_kind.as_str(), "P");
        assert_eq!(spec, gates.build_stage_catalogue(None).unwrap().show_stage("INT-AS-001", &stage).unwrap());
    }
}

#[test]
fn admission_matrix_needs_each_registered_profile_at_the_requested_cut() {
    use fpline_registry::gate_eval::{
        CandidateCut, LogValidationState, StageKey, WitnessCandidate, WitnessOutcome, evaluate_gates,
    };
    use fpline_registry::hash;

    let cat = CanonicalGates::embedded().build_stage_catalogue(Some("M0")).unwrap();
    let key = |id: &str| StageKey::new("INT-AS-001", format!("M0/profile:{id}"));
    let fallback = key("m0-kill-fsql");
    let mut cut = CandidateCut {
        commit: "admission".into(), build_profile: "m0".into(), subject: "*".into(),
        anchor_id: "anc_0000000000000001".into(), anchor_digest: hash(b"cut"),
        registry_digest: cat.registry_digest(), cut_seq: 2, cut_unix_secs: 20,
        required_stages: [key("m0"), fallback.clone()].into_iter().collect(),
        requested_scopes: Default::default(), target_record_id: None,
    };
    let candidate = |id: &str, seq: u64| {
        let stage = format!("M0/profile:{id}");
        let spec = cat.show_stage("INT-AS-001", &stage).unwrap();
        WitnessCandidate {
            record_id: format!("gtr_{seq:016x}"), seq, recorded_at_unix_secs: 10,
            gate_id: spec.gate_id.clone(), stage, commit: cut.commit.clone(), build_profile: id.into(),
            subject: spec.required_subject.clone(), scope: spec.required_scope.clone(),
            registry_digest: cut.registry_digest, anchor_id: cut.anchor_id.clone(),
            anchor_digest: cut.anchor_digest, witness_anchor_seq: seq, claim_kind: spec.claim_kind,
            outcome: WitnessOutcome::Pass, measured_denominators: 2,
            log_state: LogValidationState::Valid {
                log_digest: hash(format!("log/{id}").as_bytes()),
                trace_digest: hash(format!("trace/{id}").as_bytes()),
            },
            witness_digest: hash(id.as_bytes()), prerequisite_witnesses: Default::default(),
            prerequisite_equivalences: Default::default(), equivalence_proof: None,
            owner_decision_id: None, pre_exclusion: None,
        }
    };
    let normal = candidate("m0", 1);
    let other = candidate("m0-kill-fsql", 2);
    let check = |cut: &CandidateCut, rows: &[WitnessCandidate]| evaluate_gates(&cat, cut, rows, &[], &[]).unwrap();
    let partial = check(&cut, std::slice::from_ref(&normal));
    assert!(partial.stages[&key("m0")].satisfied);
    assert_eq!(partial.stages[&fallback].missing_reason.as_ref().unwrap().code_token(), "incomplete{missing_profile}");
    for field in ["profile", "scope", "subject"] {
        let mut bad = other.clone();
        match field {
            "profile" => bad.build_profile.clone_from(&normal.build_profile),
            "scope" => bad.scope.clone_from(&normal.scope),
            _ => bad.subject.clone_from(&normal.subject),
        }
        let denied = check(&cut, &[normal.clone(), bad]);
        assert!(!denied.all_satisfied);
        assert_eq!(denied.stages[&fallback].missing_reason.as_ref().unwrap().code_token(), "subject_selector_mismatch");
    }
    let both = [other, normal];
    let passed = check(&cut, &both);
    assert!(passed.all_satisfied);
    assert_eq!(passed.stages[&fallback].selected_record_id.as_ref(), Some(&both[0].record_id));
    cut.cut_seq = 1;
    assert!(!check(&cut, &both).all_satisfied);
    cut.cut_seq = 2;
    cut.build_profile = "unregistered".into();
    assert!(!check(&cut, &both).all_satisfied);
}

#[test]
fn canonical_questions_validates_embedded_and_rejects_admin_and_unbounded_cards() {
    let qs = CanonicalQuestions::embedded();
    assert!(qs.get("Q-AGENT-01").is_some());
    assert!(qs.get("Q-RATES-01").is_some());
    assert!(qs.get("Q-RATES-02").is_some());
    assert!(qs.get("Q-RATES-05").is_some());
    assert!(qs.get("Q-RATES-06").is_some());
    assert!(qs.get("Q-RATES-07").is_some());
    let receipt = qs.get("Q-RATES-08").unwrap();
    assert_eq!(receipt.recipe[0].verb, "forecast.show");
    assert_eq!(receipt.recipe[0].args["verify_receipt"], "true");
    assert_eq!(receipt.modes, ["S", "L"]);
    let text = include_str!("../../../registries/questions.toml");
    for bad in [
        text.replace("kind = \"movement\"", "kind = \"integer_string\""),
        text.replace("kind = \"forecast_id\"", "kind = \"string\""),
        text.replace("company_id = \"{company_id}\"", "company_id = \"{index_year}\""),
    ] {
        assert_eq!(CanonicalQuestions::load(&bad).unwrap_err().kind, ErrorKind::InvalidValue);
    }
    assert!(qs.get("Q-DEC-01").is_some());
    assert!(qs.get("Q-DEC-05").is_some());

    let data = qs.get("Q-DATA-01").expect("source discovery recipe");
    assert_eq!(data.recipe.len(), 2);
    assert_eq!(data.slots[0].kind, "source_feed");
    assert_eq!(data.recipe[0].verb, "survey.source.list");
    assert_eq!(data.recipe[0].args["feeds"], "{feeds}");
    assert!(data.recipe[1].reads_listed_terms());
    assert!(data.recipe.iter().all(|s| s.page_limit == 64 && s.class == "read"));
    let binding = "$previous.sources[].source_key";
    let malformed = text.replace("args = { feeds = \"{feeds}\" }", "args = \"feeds\"");
    assert_eq!(CanonicalQuestions::load(&malformed).unwrap_err().kind, ErrorKind::WrongType);
    let pair = text.lines().find(|line| line.starts_with("recipe = [") && line.contains(binding)).unwrap();
    let pair_steps = pair.strip_prefix("recipe = [").unwrap().strip_suffix(']').unwrap();
    for invalid in [
        text.replace(pair, &format!("recipe = [{pair_steps}, {pair_steps}]")),
        text.replace(binding, "$previous.sources[].publisher"),
        text.replace(binding, "{feeds}"),
        text.replace("kind = \"source_feed\"", "kind = \"string\""),
        text.replace("kind = \"source_feed\", required = true", "kind = \"source_feed\", required = false"),
        text.replace("feeds = \"{feeds}\"", "feeds = \"48.6\""),
        text.replace("survey.source.list", "doctor.run"),
        text.replace("survey.terms.show", "open.list"),
        text.replace("source_key = \"$previous.sources[].source_key\" }, page_limit = 64",
                     "source_key = \"$previous.sources[].source_key\" }, page_limit = 1"),
        text.replace("page_limit = 64", "page_limit = 65"),
    ] {
        assert_ne!(text, invalid);
        assert_eq!(CanonicalQuestions::load(&invalid).unwrap_err().kind, ErrorKind::InvalidValue);
    }

    let admin_card = r#"
schema = 1
registry = "questions"
version = "0.1.0"

[[question]]
id = "Q-AGENT-99"
reader = "AGENT"
question = "May a question run an admin step?"
slots = []
modes = ["S"]
recipe = [{ verb = "repair.run", class = "admin", args = {}, page_limit = 1 }]
answer_fields = []
expected_refusals = []
owner = "§44"
milestone = "M0"
fixture = "FIX-PUB-1"
status = "active"
"#;
    let err = CanonicalQuestions::load(admin_card).expect_err("admin step must fail compile");
    assert_eq!(err.kind, ErrorKind::InvalidValue);
    assert!(err.message.contains("admin"));

    let unbounded_card = r#"
schema = 1
registry = "questions"
version = "0.1.0"

[[question]]
id = "Q-AGENT-98"
reader = "AGENT"
question = "Unbounded read?"
slots = []
modes = ["S"]
recipe = [{ verb = "log.show", class = "read", args = {}, page_limit = 0 }]
answer_fields = []
expected_refusals = []
owner = "§44"
milestone = "M0"
fixture = "FIX-PUB-1"
status = "active"
"#;
    let err2 = CanonicalQuestions::load(unbounded_card).expect_err("page_limit=0 must fail compile");
    assert_eq!(err2.kind, ErrorKind::InvalidValue);
    let valid = unbounded_card.replace("page_limit = 0", "page_limit = 1");
    CanonicalQuestions::load(&valid).unwrap();
    for invalid in [
        valid.replace("log.show", "missing.read"),
        valid.replace("log.show", "repair.run"),
        valid.replace("log.show", "ratebase.screen.register"),
        valid.replace("M0", "M2"),
        valid.replace("args = {}", r#"args = { context = "{typo}" }"#),
        valid.replace("args = {}", r#"args = { limit = "2" }"#),
        valid.replace("log.show", "packet.prepare").replace("\"read\"", "\"prepare\"")
            .replace("[\"S\"]", "[\"G\"]"),
    ] {
        assert_eq!(CanonicalQuestions::load(&invalid).unwrap_err().kind, ErrorKind::InvalidValue);
    }
}

#[test]
fn filing_changes_bind_subject_interval_and_page_policy() {
    use fpline_registry::canonical::valid_filing_subject;
    let text = include_str!("../../../registries/questions.toml");
    let card = CanonicalQuestions::embedded().get("Q-DATA-03").unwrap();
    assert_eq!(card.recipe.len(), 1);
    assert_eq!(card.recipe[0].args["kind"], "CELL-SRC,CELL-FIL");
    for key in ["C001060", "ferc.data_api.0", "fixture.one"] {
        assert!(valid_filing_subject(key));
    }
    for key in ["", "C1060", "c001060", "47", ".a", "ferc..data", "ferc.*", "a.b ", "C001060.x"] {
        assert!(!valid_filing_subject(key));
    }
    let start = text.find("id = \"Q-DATA-03\"").unwrap();
    for (from, to) in [
        ("Q-DATA-03", "Q-DATA-99"),
        ("filing_subject", "company_id"),
        ("required = true", "required = false"),
        ("required = false", "required = true"),
        ("anchor.diff", "log.show"),
        ("CELL-SRC,CELL-FIL", "filing.admitted"),
        ("subject = \"{subject}\"", "subject = \"fixture.one\""),
        ("from = \"{from}\"", "from = \"{to}\""),
        ("to = \"{to}\"", "to = \"latest\""),
        ("page_limit = 32", "page_limit = 33"),
        ("[241, 242]", "[241, 305]"),
    ] {
        let invalid = format!("{}{}", &text[..start], text[start..].replacen(from, to, 1));
        assert_ne!(invalid, text);
        assert_eq!(CanonicalQuestions::load(&invalid).unwrap_err().kind, ErrorKind::InvalidValue, "{from}");
    }
}

#[test]
fn retention_only_reads_the_selected_source_and_dataset() {
    let text = include_str!("../../../registries/questions.toml");
    let card = CanonicalQuestions::embedded().get("Q-DATA-05").unwrap();
    assert_eq!(card.recipe.len(), 1);
    assert_eq!(card.recipe[0].verb, "survey.source.show");
    assert_eq!(card.expected_refusals, [340, 342]);
    let start = text.find("id = \"Q-DATA-05\"").unwrap();
    for (from, to) in [
        ("Q-DATA-05", "Q-DATA-99"),
        ("ebb_pipeline", "company_id"),
        ("required = true", "required = false"),
        ("default = \"summary\"", "default = \"evidence\""),
        ("survey.source.show", "survey.source.harvest"),
        ("source_key = \"{pipeline}\"", "source_key = \"ebb.gtn\""),
        ("dataset = \"{dataset}\"", "dataset = \"{pipeline}\""),
        ("args = {", "args = { pages = \"forged\","),
        ("page_limit = 1", "page_limit = 2"),
        ("[340, 342]", "[340]"),
    ] {
        let invalid = format!("{}{}", &text[..start], text[start..].replacen(from, to, 1));
        assert_ne!(invalid, text);
        assert_eq!(CanonicalQuestions::load(&invalid).unwrap_err().kind, ErrorKind::InvalidValue, "{from}");
    }
}

#[test]
fn boundary_question_cannot_change_the_system_or_supply_its_own_evidence() {
    let text = include_str!("../../../registries/questions.toml");
    let card = CanonicalQuestions::embedded().get("Q-DATA-04").unwrap();
    assert_eq!(card.recipe.len(), 1);
    assert_eq!(card.recipe[0].verb, "survey.coverage.show");
    assert_eq!(card.expected_refusals, [254]);
    let start = text.find("id = \"Q-DATA-04\"").unwrap();
    for (from, to) in [
        ("Q-DATA-04", "Q-DATA-99"),
        ("coverage_system", "company_id"),
        ("required = true", "required = false"),
        ("required = false", "required = true"),
        ("required = false", "required = false, default = \"C001060\""),
        ("survey.coverage.show", "packet.prepare"),
        ("class = \"read\"", "class = \"admin\""),
        ("system = \"{system}\"", "system = \"main\""),
        ("year = \"{year}\"", "year = \"2024\""),
        ("company_id = \"{company_id}\"", "company_id = \"{system}\""),
        ("args = {", "args = { qualified = \"true\","),
        ("page_limit = 1", "page_limit = 2"),
        ("[254]", "[254, 270]"),
        ("\"source_slots\"", "\"other\""),
    ] {
        let invalid = format!("{}{}", &text[..start], text[start..].replacen(from, to, 1));
        assert_ne!(invalid, text);
        assert_eq!(CanonicalQuestions::load(&invalid).unwrap_err().kind, ErrorKind::InvalidValue, "{from}");
    }
}

#[test]
fn retained_vintage_requires_exactly_the_preceding_verified_fact() {
    let text = include_str!("../../../registries/questions.toml");
    let card = CanonicalQuestions::embedded().get("Q-DATA-02").unwrap();
    assert_eq!(card.recipe.len(), 2);
    assert!(card.recipe.iter().all(|s| s.page_limit == 1 && s.class == "read"));
    assert!(card.recipe[1].reads_verified_fact());
    assert_eq!(card.expected_refusals, [246, 208, 221]);
    let start = text.find("id = \"Q-DATA-02\"").unwrap();
    for (from, to) in [
        ("Q-DATA-02", "Q-DATA-99"),
        ("kind = \"fact_id\"", "kind = \"string\""),
        ("kind = \"unix_seconds\"", "kind = \"year\""),
        ("survey.provenance.show", "filing.get"),
        ("$previous.fact_id", "{fact_id}"),
        ("$previous.fact_id", "$previous.raw_sha256"),
        ("cut_unix_secs = \"{cut_unix_secs}\"", "cut_unix_secs = \"0\""),
        ("page_limit = 1", "page_limit = 2"),
        ("[246, 208, 221]", "[246, 208, 306]"),
    ] {
        let invalid = format!("{}{}", &text[..start], text[start..].replacen(from, to, 1));
        assert_ne!(invalid, text);
        assert_eq!(CanonicalQuestions::load(&invalid).unwrap_err().kind, ErrorKind::InvalidValue, "{from}");
    }
}

#[test]
fn company_comparison_requires_both_issuer_links_and_one_disclosure_scope() {
    let text = include_str!("../../../registries/questions.toml");
    let card = CanonicalQuestions::embedded().get("Q-DATA-06").unwrap();
    assert_eq!(card.recipe.len(), 3);
    assert_eq!(card.recipe[0].verb, "alignment.xwalk.get");
    assert_eq!(card.recipe[1].comparison_side(), Some("left"));
    assert_eq!(card.recipe[2].comparison_side(), Some("right"));
    assert!(card.recipe.iter().all(|s| s.class == "read"));
    assert_eq!(card.expected_refusals, [248, 210]);
    let start = text.find("id = \"Q-DATA-06\"").unwrap();
    let rest = &text[start..];
    for (from, to) in [
        ("Q-DATA-06", "Q-DATA-99"),
        ("expected_refusals = [248, 210]", "expected_refusals = [201, 210]"),
        ("kind = \"phmsa_opid\"", "kind = \"string\""),
        ("kind = \"disclosure_use\", required = true", "kind = \"disclosure_use\", required = false"),
        ("phmsa_opid:{opid}", "ferc_cid:{company_id}"),
        ("$comparison.left.decision_join.link_ids[]", "{opid}"),
        ("$comparison.right", "$comparison.left"),
        ("policy_id = \"{policy_id}\"", "policy_id = \"other-policy\""),
        ("cut_unix_secs = \"{cut_unix_secs}\"", "cut_unix_secs = \"{valid_at_unix_secs}\""),
        ("disclosure_use = \"{disclosure_use}\"", "disclosure_use = \"{}\""),
        ("join_floor = \"0.98\"", "join_floor = \"0.75\""),
        ("page_limit = 8", "page_limit = 9"),
        ("alignment.xwalk.explain", "alignment.xwalk.get"),
    ] {
        let invalid = format!("{}{}", &text[..start], rest.replacen(from, to, 1));
        assert_ne!(invalid, text);
        assert_eq!(CanonicalQuestions::load(&invalid).unwrap_err().kind, ErrorKind::InvalidValue, "{from}");
    }
}

#[test]
fn books_cards_cannot_expand_the_m1_dispatch_or_change_claims() {
    let source = include_str!("../../../registries/questions.toml");
    let start = source.find("id = \"Q-FA-01\"").unwrap();
    let qs = CanonicalQuestions::load(source).unwrap();
    for (id, steps) in [("Q-FA-01", 2), ("Q-FA-03", 2), ("Q-FA-04", 5)] {
        let card = qs.get(id).unwrap();
        assert!(card.is_books());
        assert_eq!(card.recipe.len(), steps);
        for step in &card.recipe {
            let row = CanonicalQuestions::registered_verb(&step.verb).unwrap();
            assert_eq!(step.class, row.class.as_str());
            assert!(matches!(step.class.as_str(), "read" | "compute"));
        }
    }
    for (original, replacement) in [
        ("Q-FA-01", "Q-FA-99"),
        ("milestone = \"M1\"", "milestone = \"M0\""),
        ("books.slot.show", "books.slot.check"),
        ("books.trial_balance.explain", "books.slot.prepare"),
        ("books.metric_bridge.run", "books.metric.run"),
        ("kind = \"books_account\"", "kind = \"string\""),
        ("period = \"{period}\"", "period = \"2024-02\""),
        ("book = \"{book}\"", "book = \"bk_oil\""),
        ("class = \"read\"", "class = \"compute\""),
        ("expected_refusals = []", "expected_refusals = [561]"),
        ("default = \"metrics@1\"", "default = \"metrics@2\""),
        ("metric = \"DCF\"", "metric = \"Leverage\""),
        ("dcf-over-declared-distributions", "debt-over-ltm-adjusted"),
    ] {
        let bad = source[..start].to_owned() + &source[start..].replacen(original, replacement, 1);
        assert_ne!(bad, source);
        assert!(CanonicalQuestions::load(&bad).is_err(), "{replacement}");
    }
    let injected = source.replacen("verb = \"anchor.show\"", "verb = \"books.close.status\"", 1);
    assert_ne!(injected, source);
    assert!(CanonicalQuestions::load(&injected).is_err());
}

#[test]
fn decision_questions_name_their_actual_readers_steps_and_release_boundaries() {
    let qs = CanonicalQuestions::embedded();
    for (id, audience, stage, slot, verbs) in [
        ("Q-DEC-01", "Agent", "M2", "pev_", "manifold.record.run manifold.record.show manifold.null.diff"),
        ("Q-DEC-02", "Board", "M2", "dec_", "manifold.record.show manifold.flip.show manifold.wcm.show"),
        ("Q-DEC-03", "Rates staff", "M2", "dec_", "manifold.record.show legal.show"),
        ("Q-DEC-04", "Auditor", "M1", "dec_", "manifold.retro.run forecast.show"),
        ("Q-DEC-05", "Agent developer", "M1", "ep_", "gym.debrief.show"),
    ] {
        let card = qs.get(id).unwrap();
        assert_eq!(card.status, "declared");
        assert_eq!(card.audience, audience);
        assert_eq!(card.milestone, stage);
        assert!(card.slots.iter().any(|s| s.name == slot && s.required));
        assert_eq!(card.recipe.iter().map(|s| s.verb.as_str()).collect::<Vec<_>>().join(" "), verbs);
        assert!(!card.sources.is_empty());
    }
    let debrief = qs.get("Q-DEC-05").unwrap();
    assert_eq!(debrief.modes, ["G"]);
    assert!(debrief.access.as_ref().unwrap().contains("replay authorization"));
    assert!(debrief.expected_refusals.contains(&601));
    let text = include_str!("../../../registries/questions.toml");
    for bad in [
        text.replace("manifold.wcm.show", "manifold.unknown.show"),
        text.replace("milestone = \"M2\"", "milestone = \"M1\""),
        text.replace("modes = [\"G\"]", "modes = [\"G\", \"L\"]"),
    ] {
        assert!(CanonicalQuestions::load(&bad).is_err());
    }
}

#[test]
fn canonical_replay_classes_validates_embedded_and_rejects_m0_reexecute_and_indefinite_horizon() {
    let rc = CanonicalReplayClasses::embedded();
    assert_eq!(rc.classes().len(), 4);
    assert_eq!(rc.m0_qualified_classes().len(), 2);
    assert_eq!(rc.class_by_id("integrity").unwrap().qualified_milestone, "M0");
    assert_eq!(rc.class_by_id("decode").unwrap().qualified_milestone, "M0");
    assert_eq!(rc.class_by_id("reproduce").unwrap().qualified_milestone, "M1");
    assert_eq!(rc.class_by_id("reexecute").unwrap().qualified_milestone, "M1");
    assert_eq!(rc.class_by_id("reexecute").unwrap().default_horizon, "24-months");
    assert_eq!(
        rc.commitment_for("forecast.commitment").unwrap().promised_class,
        "decode"
    );
    assert_eq!(
        rc.commitment_for("kernel.reexecute").unwrap().horizon_months,
        Some(24)
    );

    // Claiming M0 qualification on reexecute must fail validation.
    let raw = include_str!("../../../registries/replay_classes.toml");
    let bad_m0_reexec = raw.replace(
        "id = \"reexecute\"\nrank = 4\nqualified_milestone = \"M1\"",
        "id = \"reexecute\"\nrank = 4\nqualified_milestone = \"M0\"",
    );
    assert_ne!(raw, bad_m0_reexec);
    let err = CanonicalReplayClasses::load(&bad_m0_reexec)
        .expect_err("M0 qualification for reexecute must fail");
    assert_eq!(err.kind, ErrorKind::InvalidValue);

    // Indefinite reexecute horizon violates §39.13 and must fail validation.
    let bad_indef = raw.replace("default_horizon = \"24-months\"", "default_horizon = \"indefinite\"");
    let err2 = CanonicalReplayClasses::load(&bad_indef)
        .expect_err("indefinite reexecute horizon must fail");
    assert_eq!(err2.kind, ErrorKind::InvalidValue);

    // M0 claim commitment promising an M1-only class must fail validation.
    let bad_claim = raw.replace(
        "claim_class = \"ratebase.page700\"\npromised_class = \"decode\"",
        "claim_class = \"ratebase.page700\"\npromised_class = \"reproduce\"",
    );
    let err3 = CanonicalReplayClasses::load(&bad_claim)
        .expect_err("M0 claim promising M1-only reproduce must fail");
    assert_eq!(err3.kind, ErrorKind::InvalidValue);

    // Pass 11A: reexecute commitment omitting finite horizon_months, or unknown field, must fail.
    let missing_months = raw.replace("horizon_months = 24\n", "");
    let err4 = CanonicalReplayClasses::load(&missing_months)
        .expect_err("reexecute commitment without finite horizon_months must fail");
    assert_eq!(err4.kind, ErrorKind::InvalidValue);

    let unknown_field = format!("{raw}\nbogus_typo = true\n");
    let err5 = CanonicalReplayClasses::load(&unknown_field)
        .expect_err("unknown claim_commitment field must fail");
    assert_eq!(err5.kind, ErrorKind::UnknownField);
}

#[test]
fn canonical_verbs_rejects_hyphenated_underscore_nonascii_modes_and_pair_owners() {
    for bad_mode in ["§40 (L-1)", "§40 (L\u{2212}1)", "GATE-S-01", "GATE\u{2010}S\u{2010}01", "GATE\u{2012}S\u{2012}01", "GATE\u{2212}S\u{2212}01", "G's", "G\u{2019}s", "G_foo", "GS-100", "ÄG", "G..", "S.., L.."] {
        let doc = format!(
            "schema = 1\nregistry = \"verbs\"\nversion = \"0.1.0\"\n[[verb]]\ncanonical = \"fpline test run\"\nclass = \"read\"\nmodes = \"{bad_mode}\"\nowner = \"§40\"\n"
        );
        assert!(
            CanonicalVerbs::load(&doc).is_err(),
            "expected invalid modes `{bad_mode}` to fail"
        );
    }
    for ok_mode in ["G, S.", "G/S", "GSL."] {
        let doc = format!(
            "schema = 1\nregistry = \"verbs\"\nversion = \"0.1.0\"\n[[verb]]\ncanonical = \"fpline test run\"\nclass = \"read\"\nmodes = \"{ok_mode}\"\nowner = \"§40\"\n"
        );
        assert!(
            CanonicalVerbs::load(&doc).is_ok(),
            "expected valid modes `{ok_mode}` to succeed"
        );
    }
    for bad_owner in ["GS", "GL", "SL", "G", "S", "L", "GSL", "G.", "G, S.", "G..", "G .", "(GSL)", "GSL:", "[GSL]", "\\\"GSL\\\"", "'GSL'", "{GSL}", "G\u{2013}S", "G\u{2014}S", "G\u{2212}S", "\u{201c}GSL\u{201d}", "\u{2018}GSL\u{2019}", "\u{00ab}GSL\u{00bb}", "\u{201a}GSL\u{2019}", "\u{201e}GSL\u{201d}", "\u{2039}GSL\u{203a}"] {
        let doc = format!(
            "schema = 1\nregistry = \"verbs\"\nversion = \"0.1.0\"\n[[verb]]\ncanonical = \"fpline test run\"\nclass = \"read\"\nmodes = \"G/S\"\nowner = \"{bad_owner}\"\n"
        );
        let err = CanonicalVerbs::load(&doc).expect_err(&format!("expected mode-token owner `{bad_owner}` to fail"));
        assert!(format!("{err:?}").contains("InvalidValue"), "owner `{bad_owner}` must fail with InvalidValue, not parse error: {err:?}");
    }
    for ok_owner in ["/", "."] {
        let doc = format!("schema = 1\nregistry = \"verbs\"\nversion = \"0.1.0\"\n[[verb]]\ncanonical = \"fpline test run\"\nclass = \"read\"\nmodes = \"G/S\"\nowner = \"{ok_owner}\"\n");
        assert!(CanonicalVerbs::load(&doc).is_ok(), "punctuation-only owner `{ok_owner}` must not be vacuously flagged as mode tokens");
    }
}

#[test]
fn gym_session_clusters_are_complete_and_bounded_bd_147() {
    let text = include_str!("../../../registries/verbs.toml");
    let verbs = CanonicalVerbs::load(text).unwrap();
    for (cluster, expected) in [
        ("gym_enrolment", &["agent register", "budget check", "task list"][..]),
        ("gym_play", &["checkpoint register", "close", "delegation prepare", "start", "step", "takeover prepare"]),
        ("gym_audit", &["advisory run", "advisory show", "debrief show", "receipt show", "response show", "verify"]),
        ("none", &["advisory register"]),
    ] {
        let tools = verbs.rows().iter().filter(|r| r.mcp_cluster.as_deref() == Some(cluster))
            .filter_map(|r| r.canonical.strip_prefix("fpline gym ")).collect::<Vec<_>>();
        assert_eq!(tools, expected);
        assert!(tools.len() <= 7);
    }
    assert_eq!(verbs.lookup("fpline gym task list").unwrap().modes, "G; S, L→305");
    let field = "mcp_cluster = \"gym_enrolment\"";
    for invalid in [
        text.replacen(field, "", 1),
        text.replacen(field, "mcp_cluster = \"gym_unknown\"", 1),
        text.replacen(field, "mcp_cluster = \"gym_play\"", 2),
    ] {
        assert_eq!(CanonicalVerbs::load(&invalid).unwrap_err().kind, ErrorKind::InvalidValue);
    }
}
