//! Synthetic schema/registry cases exercise the actual generator and parser.
//! They are not a shipped command catalog or authority/transport qualification.
use fpline_envelope::{JsonValue, json};
use fpline_registry::Registry;
use fpline_verbs::*;
use std::collections::BTreeMap;

type Handle = fn(&ParsedCommand) -> usize;
type Catalog = SurfaceCatalog<Handle>;

#[derive(Clone)]
struct Row<'a> {
    id: &'a str, class: &'a str, effect: &'a str, family: Option<&'a str>,
    cluster: &'a str, principal: Option<&'a str>,
}
fn read_row(id: &str) -> Row<'_> {
    Row { id, class: "read", effect: "none", family: None, cluster: "claims", principal: None }
}
fn sample_rows() -> Vec<Row<'static>> {
    vec![read_row("claim.show"),
        Row { id: "packet.prepare", class: "prepare", effect: "record", family: Some("pkt"), cluster: "packets", principal: None },
        Row { id: "tariff.bill.prepare", class: "prepare", effect: "effect", family: Some("bill"), cluster: "tariff", principal: None },
        Row { id: "memo.register", class: "record", effect: "record", family: Some("memo"), cluster: "memos", principal: None },
        Row { id: "gate.register", class: "record", effect: "record", family: Some("gate"), cluster: "none", principal: Some("gate_runner") },
        Row { id: "auth.mint", class: "admin", effect: "admin", family: Some("release"), cluster: "none", principal: Some("human_reviewer") },
    ]
}
fn input_id(id: &str) -> String { format!("https://example.invalid/fpline/{id}/1") }
fn verbs(rows: &[Row<'_>]) -> Registry {
    let mut text = String::from("registry = \"verbs\"\nschema_version = 1\nepoch = 1\n");
    for row in rows {
        let words = row.id.split('.').map(|word| format!("\"{word}\"")).collect::<Vec<_>>().join(", ");
        let key = row.family.map_or(String::new(), |family| {
            format!(", \"--key\", \"fpline1:shp.acme:{family}:C999001:rsc_revcos:FY2025:g0\"")
        });
        text.push_str(&format!(r#"
[[verbs]]
id = "{}"
class = "{}"
effect = "{}"
modes = ["G", "S", "L"]
input_schema = "{}"
output_schema = "https://example.invalid/fpline/result/1"
refusals = [201]
idempotency = "{}"
examples = [{{ description = "First synthetic input", argv = ["fpline", {}, "--sample", "one"{}] }}, {{ description = "Second synthetic input", argv = ["fpline", {}, "--sample", "two"{}] }}]
mcp_cluster = "{}"
tui_view = "{}"
"#, row.id, row.class, row.effect, input_id(row.id), if row.family.is_some() { "required" } else { "none" },
            words, key, words, key, row.cluster, if row.class == "admin" { "none" } else { "records" }));
        if let Some(family) = row.family { text.push_str(&format!("key_family = \"{family}\"\n")); }
        if let Some(principal) = row.principal { text.push_str(&format!("required_principal = \"{principal}\"\n")); }
    }
    Registry::load("synthetic-verbs.toml", &text).unwrap()
}
fn refusals() -> Registry {
    Registry::load("synthetic-refusals.toml", r#"
registry = "refusals"
schema_version = 1
epoch = 1
[[refusals]]
code = 201
family = "evidence"
exit = 3
title = "NoClaimInDomain"
why = "No admitted claim covers the requested domain."
disposition = "read_or_compute"
fix = [{ verb = "claim.show", arguments = [{ name = "id", kind = "literal", value = "clm_example" }] }]
retryable = false
docs = "spec:7.6"
"#).unwrap()
}
fn arg(name: &str, kind: ArgumentKind, required: bool, position: Option<usize>) -> Argument {
    Argument { name: name.into(), kind, required, position,
        description: format!("Synthetic {name} input."), unit: None, basis: None }
}
fn bindings(rows: &[Row<'_>]) -> Vec<CommandBinding> {
    rows.iter().map(|row| CommandBinding {
        verb_id: row.id.into(), handler_id: row.id.replace(['.', '-'], "_"),
        description: format!("Inspect synthetic {} inputs.", row.id),
        input: InputContract { id: input_id(row.id), arguments: vec![arg("sample", ArgumentKind::String, false, None)] },
        workflow_ref: matches!(row.class, "prepare" | "record"),
        prepare_stage: (row.class == "prepare").then(|| "initial".into()),
    }).collect()
}
fn argument_count(command: &ParsedCommand) -> usize { command.arguments().len() }
fn handles(rows: &[Row<'_>]) -> BTreeMap<String, Handle> {
    rows.iter().map(|row| (row.id.replace(['.', '-'], "_"), argument_count as Handle)).collect()
}
fn outputs() -> Vec<OutputSchema> {
    vec![OutputSchema {
        id: "https://example.invalid/fpline/result/1".into(),
        document: json::parse(br#"{"$id":"https://example.invalid/fpline/result/1","type":"object","required":["id"],"properties":{"id":{"type":"string"}}}"#).unwrap(),
    }]
}
fn catalog_with(rows: &[Row<'_>], bindings: Vec<CommandBinding>) -> Result<Catalog, SurfaceError> {
    Catalog::new(&verbs(rows), &refusals(), bindings, handles(rows), outputs())
}
fn catalog() -> Catalog { let rows = sample_rows(); catalog_with(&rows, bindings(&rows)).unwrap() }
fn argv(words: &[&str]) -> Vec<String> { words.iter().map(|s| (*s).into()).collect() }
fn object(bytes: &[u8]) -> BTreeMap<String, JsonValue> {
    let JsonValue::Object(value) = json::parse(bytes).unwrap() else { panic!("object fixture"); }; value
}
fn array(value: &JsonValue) -> &[JsonValue] {
    let JsonValue::Array(value) = value else { panic!("array expected"); }; value
}

#[test]
fn generated_schema_golden_is_the_same_contract_on_each_surface() {
    let catalog = catalog();
    let expected = json::parse(br#"{"$schema":"https://json-schema.org/draft/2020-12/schema","$id":"https://example.invalid/fpline/claim.show/1","type":"object","additionalProperties":false,"properties":{"sample":{"type":"string","description":"Synthetic sample input.","x-fpline-cli":{"option":"--sample"}}},"required":[]}"#).unwrap();
    assert_eq!(catalog.input_schema("claim.show").unwrap(), expected);
    let tools = json::parse(&catalog.mcp_tools().unwrap()).unwrap();
    assert_eq!(array(tools.get("claims").unwrap())[0].get("inputSchema"), Some(&expected));
    let docs = json::parse(&catalog.robot_docs(DocsFilter::Verb("claim.show")).unwrap()).unwrap();
    assert_eq!(array(docs.get("verbs").unwrap())[0].get("input_schema"), Some(&expected));
    let palette = json::parse(&catalog.tui_palette().unwrap()).unwrap();
    let item = array(&palette).iter().find(|v| v.get("verb_id").and_then(JsonValue::as_str) == Some("claim.show")).unwrap();
    assert_eq!(item.get("input_schema"), Some(&expected));
}

#[test]
fn every_write_class_requires_one_explicit_key_before_handle_resolution() {
    let catalog = catalog();
    for (verb, family) in [("packet.prepare", "pkt"), ("memo.register", "memo"), ("auth.mint", "release")] {
        let mut command = vec!["fpline".into()];
        command.extend(verb.split('.').map(str::to_owned));
        assert_eq!(catalog.parse_cli(&command).unwrap_err(), SurfaceError::MissingArgument);
        let schema = catalog.input_schema(verb).unwrap();
        assert_eq!(array(schema.get("required").unwrap()), &[JsonValue::string("key")]);
        command.extend(["--key".into(), format!("fpline1:shp.acme:{family}:C999001:record:FY2025:g0")]);
        let parsed = catalog.parse_cli(&command).unwrap();
        assert_eq!((catalog.handler_for(&parsed).unwrap())(&parsed), 1);
        command.extend(["--key".into(), format!("fpline1:shp.acme:{family}:C999001:record:FY2025:g0")]);
        assert_eq!(catalog.parse_cli(&command).unwrap_err(), SurfaceError::DuplicateArgument);
    }
}

#[test]
fn shared_options_are_once_and_only_on_their_owning_classes() {
    let catalog = catalog();
    let packet = catalog.input_schema("packet.prepare").unwrap();
    let bill = catalog.input_schema("tariff.bill.prepare").unwrap();
    let admin = catalog.input_schema("auth.mint").unwrap();
    assert!(packet.get("properties").unwrap().get("workflow_ref").is_some());
    assert!(packet.get("properties").unwrap().get("supersede").is_none());
    assert!(bill.get("properties").unwrap().get("supersede").is_some());
    assert!(bill.get("properties").unwrap().get("review_answers").is_some());
    assert!(admin.get("properties").unwrap().get("workflow_ref").is_none());
    let rows = sample_rows(); let mut binding = bindings(&rows);
    binding[0].input.arguments.push(arg("key", ArgumentKind::String, false, None));
    assert!(matches!(catalog_with(&rows, binding), Err(SurfaceError::InvalidBinding)));
}

#[test]
fn mcp_excludes_admin_and_reserved_records_and_routes_are_generated() {
    let catalog = catalog();
    assert!(catalog.mcp_route("auth.mint").unwrap().is_none());
    assert!(catalog.mcp_route("gate.register").unwrap().is_none());
    let route = catalog.mcp_route("tariff.bill.prepare").unwrap().unwrap();
    assert_eq!(route.cluster, "tariff"); assert_eq!(route.tool, "tariff_bill_prepare");
    let text = String::from_utf8(catalog.mcp_tools().unwrap()).unwrap();
    assert!(!text.contains("auth_mint")); assert!(!text.contains("gate_register"));
    let mut rows = vec![read_row("gate.register")];
    for id in ["gate.register", "survey.pack-state.register", "survey.pack_state.register"] {
        rows[0] = read_row(id);
        assert!(matches!(catalog_with(&rows, bindings(&rows)), Err(SurfaceError::ReservedSurface)));
    }
    for id in ["auth.mint", "repair.run", "replay.restore.run", "effect.review.register", "stamp.act.register"] {
        rows[0] = read_row(id);
        assert!(matches!(catalog_with(&rows, bindings(&rows)), Err(SurfaceError::ReservedSurface)));
    }
    rows[0] = read_row("claim.show"); rows[0].cluster = "none";
    assert!(matches!(catalog_with(&rows, bindings(&rows)), Err(SurfaceError::ReservedSurface)));
    rows[0].cluster = "Claims.invalid";
    assert!(matches!(catalog_with(&rows, bindings(&rows)), Err(SurfaceError::InvalidBinding)));
}

#[test]
fn exact_number_tokens_boolean_options_and_nested_json_round_trip() {
    let rows = vec![read_row("claim.show")]; let mut binding = bindings(&rows);
    binding[0].input.arguments.extend([
        arg("amount", ArgumentKind::Number, true, None),
        arg("latest", ArgumentKind::Boolean, false, None),
        arg("filter", ArgumentKind::Object, false, None),
        arg("ids", ArgumentKind::Array, false, None),
    ]);
    let catalog = catalog_with(&rows, binding).unwrap();
    let parsed = catalog.parse_cli(&argv(&["fpline", "claim", "show", "--amount", "123456789012345678901234567890.0100",
        "--latest=false", "--filter", "{\"a\":3,\"b\":[1.00]}", "--ids", "[\"clm_one\"]"])).unwrap();
    assert_eq!(parsed.arguments()["amount"], JsonValue::Number("123456789012345678901234567890.0100".into()));
    assert_eq!(parsed.arguments()["latest"], JsonValue::Bool(false));
    assert_eq!(catalog.parse_cli(&catalog.render_argv(&parsed).unwrap()).unwrap(), parsed);
    assert_eq!(catalog.validate_input("claim.show", parsed.arguments().clone()).unwrap(), parsed);
    let flag = catalog.parse_cli(&argv(&["fpline", "claim", "show", "--amount=-0.125e-9", "--latest"])).unwrap();
    assert_eq!(flag.arguments()["latest"], JsonValue::Bool(true));
    for bad in ["NaN", "Infinity", "01", "1 trailing", "\"1\""] {
        assert!(catalog.parse_cli(&argv(&["fpline", "claim", "show", "--amount", bad])).is_err());
    }
}

#[test]
fn cli_and_json_reject_unknown_duplicate_missing_and_wrong_typed_arguments() {
    let rows = vec![read_row("claim.show")]; let mut binding = bindings(&rows);
    binding[0].input.arguments = vec![arg("policy", ArgumentKind::StringEnum(vec!["latest".into(), "original".into()]), true, None)];
    let catalog = catalog_with(&rows, binding).unwrap();
    assert_eq!(catalog.parse_cli(&argv(&["fpline", "claim", "show"])).unwrap_err(), SurfaceError::MissingArgument);
    assert_eq!(catalog.parse_cli(&argv(&["fpline", "claim", "show", "--policy", "other"])).unwrap_err(), SurfaceError::InvalidArgument);
    assert_eq!(catalog.validate_input("claim.show", object(br#"{"policy":false}"#)).unwrap_err(), SurfaceError::InvalidArgument);
    assert_eq!(catalog.validate_input("claim.show", object(br#"{"policy":"latest","unknown":"x"}"#)).unwrap_err(), SurfaceError::UnknownArgument);
    assert_eq!(catalog.parse_cli(&argv(&["fpline", "claim", "show", "--policy", "latest", "--policy=original"])).unwrap_err(), SurfaceError::DuplicateArgument);
    assert_eq!(catalog.parse_cli(&argv(&["fpline", "claim", "show", "--policy", "--unknown"])).unwrap_err(), SurfaceError::MissingArgument);
}

#[test]
fn positional_delimiter_and_shell_like_arguments_are_data_and_render_losslessly() {
    let rows = vec![read_row("claim.show")]; let mut binding = bindings(&rows);
    binding[0].input.arguments.extend([arg("id", ArgumentKind::String, true, Some(0)), arg("detail", ArgumentKind::String, false, Some(1))]);
    let catalog = catalog_with(&rows, binding).unwrap();
    for input in ["--not-an-option", "$(no-execution)", "space and 'quote'", "", "a\nb"] {
        let parsed = catalog.parse_cli(&argv(&["fpline", "claim", "show", "--sample=--option-value", "--", input])).unwrap();
        assert_eq!(parsed.arguments()["id"], JsonValue::string(input));
        assert_eq!(catalog.parse_cli(&catalog.render_argv(&parsed).unwrap()).unwrap(), parsed);
    }
}

#[test]
fn positional_layout_requires_contiguous_indices_and_optional_suffix() {
    let rows = vec![read_row("claim.show")];
    for positions in [vec![(1, true)], vec![(0, false), (1, true)], vec![(0, true), (0, true)]] {
        let mut binding = bindings(&rows);
        binding[0].input.arguments = positions.into_iter().enumerate()
            .map(|(i, (position, required))| arg(&format!("arg{i}"), ArgumentKind::String, required, Some(position))).collect();
        assert!(matches!(catalog_with(&rows, binding), Err(SurfaceError::InvalidBinding)));
    }
    let mut binding = bindings(&rows);
    binding[0].input.arguments = vec![arg("first", ArgumentKind::String, false, Some(0)), arg("second", ArgumentKind::String, false, Some(1))];
    let catalog = catalog_with(&rows, binding).unwrap();
    assert_eq!(catalog.validate_input("claim.show", object(br#"{"second":"skip"}"#)).unwrap_err(), SurfaceError::MissingArgument);
    let schema = catalog.input_schema("claim.show").unwrap();
    assert_eq!(schema.get("dependentRequired").unwrap().get("second"),
        Some(&JsonValue::Array(vec![JsonValue::string("first")])));
}

#[test]
fn malformed_and_wrong_family_keys_fail_before_dispatch_but_authentication_is_external() {
    let catalog = catalog();
    for key in ["not-a-key", "fpline1:shp.acme:other:C999001:s:FY2025:g0", "fpline1:shp.acme:pkt:C999001:s:FY2025:g01"] {
        assert_eq!(catalog.validate_input("packet.prepare", BTreeMap::from([("key".into(), JsonValue::string(key))])).unwrap_err(), SurfaceError::InvalidArgument);
    }
    let args = object(br#"{"key":"fpline1:shp.acme:bill:SYS-LIQ-1:s:PM2027-03:g1","supersede":"fpline1:shp.other:bill:SYS-LIQ-1:s:PM2027-03:g0"}"#);
    assert_eq!(catalog.validate_input("tariff.bill.prepare", args).unwrap_err(), SurfaceError::InvalidArgument);
    // World authentication is intentionally not inferred by this pure parser.
    assert!(catalog.validate_input("packet.prepare", object(br#"{"key":"fpline1:shp.other:pkt:C999001:rsc_revcos:FY2025:g0"}"#)).is_ok());
}

#[test]
fn complete_registry_handler_and_schema_join_is_required() {
    let rows = sample_rows();
    let mut missing = bindings(&rows); missing.pop();
    assert!(matches!(catalog_with(&rows, missing), Err(SurfaceError::MissingBinding)));
    let mut extra = bindings(&rows); extra.push(bindings(&[read_row("claim.list")]).remove(0));
    assert!(matches!(catalog_with(&rows, extra), Err(SurfaceError::UnknownVerb)));
    let mut duplicate = bindings(&rows); duplicate.push(duplicate[0].clone());
    assert!(matches!(catalog_with(&rows, duplicate), Err(SurfaceError::DuplicateBinding)));
    let mut missing_handler = handles(&rows); missing_handler.remove("claim_show");
    assert!(matches!(Catalog::new(&verbs(&rows), &refusals(), bindings(&rows), missing_handler, outputs()), Err(SurfaceError::MissingHandler)));
    assert!(matches!(Catalog::new(&verbs(&rows), &refusals(), bindings(&rows), handles(&rows), vec![]), Err(SurfaceError::MissingSchema)));
    let mut wrong_schema = bindings(&rows); wrong_schema[0].input.id = "different".into();
    assert!(matches!(catalog_with(&rows, wrong_schema), Err(SurfaceError::InvalidBinding)));
}

#[test]
fn eighth_tool_duplicate_tool_and_overlapping_prepare_route_refuse() {
    let names: Vec<_> = (0..8).map(|i| format!("claim.group{i}.show")).collect();
    let rows: Vec<_> = names.iter().map(|id| read_row(id)).collect();
    assert!(catalog_with(&rows[..7], bindings(&rows[..7])).is_ok());
    assert!(matches!(catalog_with(&rows, bindings(&rows)), Err(SurfaceError::ClusterLimit)));
    let collision = vec![read_row("claim.a_b.show"), read_row("claim.a.b.show")];
    assert!(matches!(catalog_with(&collision, bindings(&collision)), Err(SurfaceError::ToolCollision)));
    let mut prepare = sample_rows()[1].clone(); prepare.id = "packet.draft.prepare";
    let rows = vec![sample_rows()[1].clone(), prepare];
    assert!(matches!(catalog_with(&rows, bindings(&rows)), Err(SurfaceError::RouteConflict)));
    let routes = vec![read_row("claim.show"), read_row("claim.show.get")];
    assert!(matches!(catalog_with(&routes, bindings(&routes)), Err(SurfaceError::RouteConflict)));
}

#[test]
fn vocabulary_refusals_help_and_filtered_discovery_follow_registry() {
    for id in ["ledger.show", "net.show", "claim.delete"] {
        let rows = vec![read_row(id)];
        assert!(matches!(catalog_with(&rows, bindings(&rows)), Err(SurfaceError::InvalidVocabulary)));
    }
    let catalog = catalog();
    assert_eq!(catalog.validate_refusal("claim.show", 201).unwrap().title, "NoClaimInDomain");
    assert_eq!(catalog.validate_refusal("claim.show", 560).unwrap_err(), SurfaceError::UndeclaredRefusal);
    assert_eq!(catalog.robot_docs(DocsFilter::Noun("missing")).unwrap_err(), SurfaceError::UnknownVerb);
    let docs = json::parse(&catalog.robot_docs(DocsFilter::Cluster("packets")).unwrap()).unwrap();
    assert_eq!(array(docs.get("verbs").unwrap()).len(), 1);
    let help = catalog.help("packet.prepare").unwrap();
    assert!(help.starts_with("Examples:\n"));
    assert!(help.find("Arguments:\n").unwrap() < help.find("Refusals:\n").unwrap());
    assert!(help.contains("--key (required)")); assert!(help.contains("FPLINE-REF-201 NoClaimInDomain (exit 3)"));
}

#[test]
fn generation_is_invariant_to_registry_and_binding_permutations() {
    let mut rows = sample_rows(); let first = catalog_with(&rows, bindings(&rows)).unwrap();
    let expected = (first.digest(), first.robot_docs(DocsFilter::All).unwrap(), first.mcp_tools().unwrap(), first.tui_palette().unwrap());
    for n in 0..1000 {
        let length = rows.len(); rows.rotate_left(n % length);
        if n % 2 == 0 { rows.reverse(); }
        let mut binding = bindings(&rows); binding.reverse();
        let next = catalog_with(&rows, binding).unwrap();
        assert_eq!((next.digest(), next.robot_docs(DocsFilter::All).unwrap(), next.mcp_tools().unwrap(), next.tui_palette().unwrap()), expected);
    }
}

#[test]
fn changed_schema_invalidates_parsed_handle_binding_and_errors_do_not_echo_arguments() {
    let rows = vec![read_row("claim.show")]; let first = catalog_with(&rows, bindings(&rows)).unwrap();
    let invocation = first.parse_cli(&argv(&["fpline", "claim", "show", "--sample", "private-canary"])).unwrap();
    assert!(!format!("{invocation:?}").contains("private-canary"));
    let mut binding = bindings(&rows); binding[0].input.arguments[0].description = "Changed contract".into();
    let changed = catalog_with(&rows, binding).unwrap();
    assert_ne!(first.digest(), changed.digest());
    assert!(matches!(changed.handler_for(&invocation), Err(SurfaceError::CatalogMismatch)));
    assert_eq!(changed.render_argv(&invocation).unwrap_err(), SurfaceError::CatalogMismatch);
    let error = first.parse_cli(&argv(&["fpline", "claim", "show", "--private-canary"])).unwrap_err();
    assert!(!error.to_string().contains("private-canary")); assert_eq!(error.exit_code(), 2);
}

#[test]
fn input_limits_and_controlled_long_option_spellings_are_enforced() {
    let catalog = catalog();
    let mut oversized = argv(&["fpline", "claim", "show", "--sample"]); oversized.push("a".repeat(json::MAX_BYTES));
    assert_eq!(catalog.parse_cli(&oversized).unwrap_err(), SurfaceError::Limit);
    let rows = vec![read_row("claim.show")]; let mut binding = bindings(&rows);
    binding[0].input.arguments.push(arg("source_id", ArgumentKind::String, false, None));
    let catalog = catalog_with(&rows, binding).unwrap();
    assert!(catalog.parse_cli(&argv(&["fpline", "claim", "show", "--source-id=x"])).is_ok());
    assert_eq!(catalog.parse_cli(&argv(&["fpline", "claim", "show", "--source_id=x"])).unwrap_err(), SurfaceError::UnknownArgument);
}

#[test]
fn hazard_vintage_refusal_metadata() {
    assert!(
        CanonicalVerbs::embedded().lookup("fpline tariff hazard run").is_some(),
        "canonical registries/verbs.toml must contain `fpline tariff hazard run`"
    );
    let canon_refusals = CanonicalRefusals::embedded();
    let canon_221 = canon_refusals.by_code(221).expect("canonical FPLINE-REF-221 row");
    assert_eq!(canon_221.name, "VintageUnspecified");
    assert_eq!(canon_221.exit, 3);
    assert!(!canon_221.meaning.trim().is_empty());

    let verbs_toml = r#"
registry = "verbs"
schema_version = 1
epoch = 1
[[verbs]]
id = "tariff.hazard.run"
class = "compute"
effect = "none"
modes = ["G", "S", "L"]
input_schema = "https://example.invalid/fpline/tariff.hazard.run/1"
output_schema = "https://example.invalid/fpline/result/1"
refusals = [221]
idempotency = "none"
examples = [
  { description = "Single vintage query", argv = ["fpline", "tariff", "hazard", "run", "--vintage", "2026"] },
  { description = "Policy pinned query", argv = ["fpline", "tariff", "hazard", "run", "--vintage-policy", "latest-admitted"] }
]
mcp_cluster = "tariff"
tui_view = "tariff"
"#;
    let verb_reg = Registry::load("hazard-verbs.toml", verbs_toml).unwrap();
    let refusal_reg = Registry::load("registries/refusals.toml", &canon_refusals.to_runtime_refusal_toml()).unwrap();
    let binding = CommandBinding {
        verb_id: "tariff.hazard.run".into(),
        handler_id: "tariff_hazard_run".into(),
        description: "Compute sourced rate-case hazard interval.".into(),
        input: InputContract {
            id: "https://example.invalid/fpline/tariff.hazard.run/1".into(),
            arguments: vec![
                arg("vintage", ArgumentKind::String, false, None),
                arg("vintage_policy", ArgumentKind::String, false, None),
            ],
        },
        workflow_ref: false,
        prepare_stage: None,
    };
    let handlers = BTreeMap::from([("tariff_hazard_run".into(), (|_: &ParsedCommand| 0usize) as Handle)]);
    let catalog = SurfaceCatalog::new(&verb_reg, &refusal_reg, vec![binding], handlers, outputs()).unwrap();
    let row = catalog.validate_refusal("tariff.hazard.run", 221).unwrap();
    assert_eq!(row.code, 221);
    assert_eq!(row.title, canon_221.name);
    assert_eq!(row.exit, canon_221.exit);
    assert_eq!(row.why, canon_221.meaning);
    let help = catalog.help("tariff.hazard.run").unwrap();
    assert!(help.contains("FPLINE-REF-221 VintageUnspecified (exit 3)"), "help missing 221: {help}");
    let docs = json::parse(&catalog.robot_docs(DocsFilter::Verb("tariff.hazard.run")).unwrap()).unwrap();
    let v0 = &array(docs.get("verbs").unwrap())[0];
    let refs = array(v0.get("refusals").unwrap());
    assert_eq!(refs.len(), 1);
    assert_eq!(refs[0].get("title"), Some(&JsonValue::string(&canon_221.name)));
    assert_eq!(refs[0].get("why"), Some(&JsonValue::string(&canon_221.meaning)));
}

#[test]
fn output_contracts_are_bound_substantive_and_locally_resolvable() {
    let rows = [read_row("claim.show")];
    let build = |body: &str| {
        let mut docs = outputs();
        let text = format!(r#"{{"$id":"{}","type":"object",{body}}}"#, docs[0].id);
        docs[0].document = json::parse(text.as_bytes()).unwrap();
        Catalog::new(&verbs(&rows), &refusals(), bindings(&rows), handles(&rows), docs)
    };
    for invalid in [
        r#""properties":{}"#,
        r#""required":["decision"],"properties":{"decision":{}}"#,
        r#""required":["decision"],"properties":{"decision":{"description":"empty"}} "#,
        r#""required":["decision"],"properties":{"decision":{"anyOf":[{"type":"string"},{}]}}"#,
        r##""$ref":"#/$defs/missing""##,
        r#""$ref":"https://example.invalid/other""#,
        r##""$ref":"#/$defs/a","$defs":{"a":{"$ref":"#/$defs/b"},"b":{"$ref":"#/$defs/a"}}"##,
        r#""oneOf":[{"required":["x"],"properties":{"x":{"type":"boolean"}}},{}]"#,
    ] {
        assert!(build(invalid).is_err(), "accepted {invalid}");
    }
    let a = build(r##""$defs":{"a":{"type":"string"},"b":{"$ref":"#/$defs/a"}},"required":["id"],"properties":{"id":{"$ref":"#/$defs/b"}}"##).unwrap();
    let b = build(r##""required":["id"],"properties":{"id":{"$ref":"#/$defs/b"}},"$defs":{"b":{"$ref":"#/$defs/a"},"a":{"type":"string"}}"##).unwrap();
    assert_eq!(a.digest(), b.digest());
    assert_eq!(a.output_schema("uninstalled.show"), Err(SurfaceError::UnknownVerb));
    let mut mismatch = outputs();
    mismatch[0].id.push_str("-different");
    assert!(matches!(Catalog::new(&verbs(&rows), &refusals(), bindings(&rows), handles(&rows), mismatch),
        Err(SurfaceError::InvalidBinding)));
    let mut duplicate = outputs();
    duplicate.extend(outputs());
    assert!(matches!(Catalog::new(&verbs(&rows), &refusals(), bindings(&rows), handles(&rows), duplicate),
        Err(SurfaceError::DuplicateBinding)));
}
