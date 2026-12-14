//! Canonical BD-018 / BD-951 / BD-048 / BD-096 registry bridge tests.

use fpline_registry::canonical::{
    CanonicalFlags, CanonicalGates, CanonicalIds, CanonicalQuestions, CanonicalRefusals,
    CanonicalReplayClasses, CanonicalVerbs,
};
use fpline_registry::{ErrorKind, Registry, Rows};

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
