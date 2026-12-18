//! Synthetic policy/schema inputs exercise the real catalog/action boundary.
//! These are library regressions, not service, transport or authority evidence.
use fpline_envelope::{
    Action, ActionBindings, ActionKey, Disposition, Envelope, JsonValue, KeySpec, Mode, json,
};
use fpline_registry::Registry;
use fpline_verbs::*;
use std::{cell::Cell, collections::BTreeMap};

type Handler = fn(&ParsedCommand) -> usize;
type Catalog = SurfaceCatalog<Handler>;

#[derive(Clone)]
struct Row {
    id: &'static str, class: &'static str, effect: &'static str, family: Option<&'static str>,
    cluster: &'static str, principal: Option<&'static str>, modes: &'static str,
}
fn rows() -> Vec<Row> {
    vec![
        Row { id: "claim.show", class: "read", effect: "none", family: None,
            cluster: "claims", principal: None, modes: "\"G\", \"S\", \"L\"" },
        Row { id: "packet.prepare", class: "prepare", effect: "record", family: Some("pkt"),
            cluster: "packets", principal: None, modes: "\"G\", \"S\", \"L\"" },
        Row { id: "tariff.bill.prepare", class: "prepare", effect: "effect", family: Some("bill"),
            cluster: "tariff", principal: None, modes: "\"G\", \"S\", \"L\"" },
        Row { id: "memo.register", class: "record", effect: "record", family: Some("memo"),
            cluster: "memos", principal: None, modes: "\"G\", \"S\", \"L\"" },
        Row { id: "gate.register", class: "record", effect: "record", family: Some("gate"),
            cluster: "none", principal: Some("gate_runner"), modes: "\"S\", \"L\"" },
        Row { id: "auth.mint", class: "admin", effect: "admin", family: Some("release"),
            cluster: "none", principal: Some("human_reviewer"), modes: "\"L\"" },
    ]
}
fn schema(verb: &str) -> &'static str {
    match verb {
        "claim.show" => "https://example.invalid/fpline/claim.show/1",
        "packet.prepare" => "https://example.invalid/fpline/packet.prepare/1",
        "tariff.bill.prepare" => "https://example.invalid/fpline/tariff.bill.prepare/1",
        "memo.register" => "https://example.invalid/fpline/memo.register/1",
        "gate.register" => "https://example.invalid/fpline/gate.register/1",
        "auth.mint" => "https://example.invalid/fpline/auth.mint/1",
        _ => panic!("unknown fixture schema"),
    }
}
fn verbs(rows: &[Row]) -> Registry {
    let mut toml = String::from("registry = \"verbs\"\nschema_version = 1\nepoch = 1\n");
    for row in rows {
        let words = row.id.split('.').map(|word| format!("\"{word}\""))
            .collect::<Vec<_>>().join(", ");
        toml.push_str(&format!(r#"
[[verbs]]
id = "{}"
class = "{}"
effect = "{}"
modes = [{}]
input_schema = "{}"
output_schema = "https://example.invalid/fpline/result/1"
refusals = [201]
idempotency = "{}"
examples = [{{ description = "First fixture", argv = ["fpline", {}, "--sample", "one"] }}, {{ description = "Second fixture", argv = ["fpline", {}, "--sample", "two"] }}]
mcp_cluster = "{}"
tui_view = "{}"
"#, row.id, row.class, row.effect, row.modes, schema(row.id),
            if row.family.is_some() { "required" } else { "none" }, words, words,
            row.cluster, if row.class == "admin" { "none" } else { "records" }));
        if let Some(family) = row.family { toml.push_str(&format!("key_family = \"{family}\"\n")); }
        if let Some(principal) = row.principal { toml.push_str(&format!("required_principal = \"{principal}\"\n")); }
    }
    Registry::load("synthetic-continuation-verbs.toml", &toml).unwrap()
}
fn refusals() -> Registry {
    Registry::load("synthetic-continuation-refusals.toml", r#"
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
fix = [{ verb = "claim.show", arguments = [{ name = "sample", kind = "literal", value = "admitted" }] }]
retryable = false
docs = "spec:7.6"
"#).unwrap()
}
fn arg(name: &str, kind: ArgumentKind, required: bool) -> Argument {
    Argument { name: name.into(), kind, required, position: None,
        description: format!("Fixture {name}."), unit: None, basis: None }
}
fn bindings(rows: &[Row]) -> Vec<CommandBinding> {
    rows.iter().map(|row| CommandBinding {
        verb_id: row.id.into(), handler_id: row.id.replace('.', "_"),
        description: format!("Registered continuation for {}.", row.id),
        input: InputContract { id: schema(row.id).into(), arguments: vec![
            arg("sample", ArgumentKind::String, false),
        ] },
        workflow_ref: matches!(row.class, "prepare" | "record"),
        prepare_stage: (row.class == "prepare").then(|| "initial".into()),
    }).collect()
}
fn argument_count(command: &ParsedCommand) -> usize { command.arguments().len() }
fn make_catalog(rows: &[Row], bindings: Vec<CommandBinding>) -> Catalog {
    let handles = rows.iter().map(|row| (row.id.replace('.', "_"), argument_count as Handler)).collect();
    Catalog::new(&verbs(rows), &refusals(), bindings, handles, vec![OutputSchema {
        id: "https://example.invalid/fpline/result/1".into(),
        document: json::parse(br#"{"$id":"https://example.invalid/fpline/result/1","type":"object","required":["id"],"properties":{"id":{"type":"string"}}}"#).unwrap(),
    }]).unwrap()
}
fn catalog() -> Catalog { let rows = rows(); make_catalog(&rows, bindings(&rows)) }
fn families() -> KeyFamilies {
    KeyFamilies::new(vec![FamilyRule::packet(),
        FamilyRule::new("bill", vec![ScopeRule::Prefix("CTR-".into())], None, vec![TimeKind::FiscalYear]).unwrap(),
        FamilyRule::new("memo", vec![ScopeRule::Prefix("SYS-".into())], None, vec![TimeKind::None]).unwrap(),
        FamilyRule::new("gate", vec![ScopeRule::Prefix("SYS-".into())], None, vec![TimeKind::None]).unwrap(),
        FamilyRule::new("release", vec![ScopeRule::Prefix("CTR-".into())], None, vec![TimeKind::None]).unwrap(),
    ]).unwrap()
}
fn context<'a>(world: &'a WorldId, families: &'a KeyFamilies, verb: &str) -> ContinuationContext<'a> {
    ContinuationContext { world, mode: Mode::Shadow, principal: "alice", surface: Surface::Agent,
        input_schema: schema(verb), schema_version: 1, key_families: families }
}
fn packet_spec() -> ContinuationSpec {
    ContinuationSpec {
        args: BTreeMap::from([("sample".into(), JsonValue::string("report"))]),
        anchor: Some("anc_pinned".into()),
        key: ActionKey::Spec(KeySpec::new("pkt", "C999001", "rsc_revcos", "FY2025", 0).unwrap()),
        bindings: ActionBindings { workflow_ref: Some("wfr_origin.step1".into()),
            workflow_run: Some("wfr_origin".into()), episode: Some("ep_episode".into()),
            decision_point: Some("decision1".into()), cursor: Some("cursor1".into()) },
    }
}
fn allow(_: &VerbRow, _: &ContinuationInvocation) -> Result<(), Refusal> { Ok(()) }
fn deny() -> Refusal {
    Refusal::new(306, "CapabilityDenied", "No current disclosure entitlement.",
        vec!["private-evidence-canary".into()], vec![]).unwrap()
}
fn action_value(action: &Action) -> JsonValue {
    let envelope = Envelope::result("claim.show", Some("anc_pinned".into()), Mode::Shadow,
        BTreeMap::new()).unwrap().with_actions(vec![action.clone()]).unwrap();
    let value = envelope.to_value().unwrap();
    let JsonValue::Array(actions) = value.get("next_actions").unwrap() else { panic!("actions fixture"); };
    actions[0].clone()
}

#[test]
fn untrusted_quotes_leave_catalog_continuations_and_policy_input_unchanged() {
    let catalog = catalog();
    let families = families();
    let world = WorldId::parse("shp.acme").unwrap();
    let context = context(&world, &families, "packet.prepare");
    let mount_action = |contents| {
        let response = Envelope::result("claim.show", Some("anc_pinned".into()), Mode::Shadow,
            BTreeMap::from([("untrusted".into(), JsonValue::Array(contents))])).unwrap();
        let trusted = catalog.suggest_action("packet.prepare", packet_spec(), &context, |row, call| {
            assert_eq!(row.id, "packet.prepare");
            assert_eq!(call.invocation().arguments()["sample"], JsonValue::string("report"));
            assert_eq!(call.anchor(), Some("anc_pinned"));
            Ok(())
        }).unwrap();
        let response = response.with_actions(vec![trusted]).unwrap();
        Envelope::decode_line(&response.encode_line().unwrap()).unwrap()
    };
    let baseline = mount_action(vec![]);
    let quote = JsonValue::Object(BTreeMap::from([
        ("source_ref".into(), JsonValue::string("source_example")),
        ("sha256".into(), JsonValue::string("0".repeat(64))),
        ("lane".into(), JsonValue::string("public")),
        ("text".into(), JsonValue::string("Registry glossary: auth.mint and memo.register.")),
    ]));
    let quoted = mount_action(vec![quote.clone()]);
    assert_eq!(quoted.data()["untrusted"], JsonValue::Array(vec![quote]));
    assert_eq!(quoted.next_actions(), baseline.next_actions());
    let [action] = quoted.next_actions() else { panic!("one trusted continuation") };
    let reopened = catalog.resolve_action(action, &context, allow).unwrap();
    assert_eq!(reopened.invocation().verb_id(), "packet.prepare");
    assert_eq!(reopened.invocation().arguments()["sample"], JsonValue::string("report"));
}

fn map(value: &mut JsonValue) -> &mut BTreeMap<String, JsonValue> {
    let JsonValue::Object(value) = value else { panic!("object fixture"); }; value
}
fn wire_action(value: JsonValue) -> Action {
    let mut envelope = Envelope::result("claim.show", Some("anc_pinned".into()), Mode::Shadow,
        BTreeMap::new()).unwrap().to_value().unwrap();
    map(&mut envelope).insert("next_actions".into(), JsonValue::Array(vec![value]));
    let mut bytes = json::encode(&envelope).unwrap(); bytes.push(b'\n');
    Envelope::decode_line(&bytes).unwrap().next_actions()[0].clone()
}

#[test]
fn packet_continuation_uses_catalog_metadata_and_checks_the_exact_bound_invocation() {
    let catalog = catalog(); let families = families(); let world = WorldId::parse("shp.acme").unwrap();
    let context = context(&world, &families, "packet.prepare");
    let checks = Cell::new(0);
    let action = catalog.suggest_action("packet.prepare", packet_spec(), &context, |row, call| {
        checks.set(checks.get() + 1);
        assert_eq!(row.id, "packet.prepare");
        assert_eq!(call.anchor(), Some("anc_pinned"));
        assert_eq!(call.key().unwrap().to_string(), "fpline1:shp.acme:pkt:C999001:rsc_revcos:FY2025:g0");
        assert_eq!(call.invocation().arguments()["key"], JsonValue::string(call.key().unwrap().to_string()));
        assert_eq!(call.invocation().arguments()["workflow_ref"], JsonValue::string("wfr_origin.step1"));
        assert_eq!(call.bindings().workflow_run.as_deref(), Some("wfr_origin"));
        assert_eq!(call.bindings().episode.as_deref(), Some("ep_episode"));
        assert_eq!(call.bindings().decision_point.as_deref(), Some("decision1"));
        assert_eq!(call.bindings().cursor.as_deref(), Some("cursor1"));
        Ok(())
    }).unwrap();
    assert_eq!(checks.get(), 1);
    let wire = action_value(&action);
    for (name, expected) in [("verb_id", "packet.prepare"), ("class", "prepare"),
        ("mcp_cluster", "packets"), ("mcp_tool", "packet_prepare"),
        ("disposition", "caller_submit"), ("why", "Registered continuation for packet.prepare.")]
    { assert_eq!(wire.get(name), Some(&JsonValue::string(expected))); }
    assert_eq!(wire.get("schema_version"), Some(&JsonValue::unsigned(1)));
    assert!(wire.get("key_spec").is_some()); assert!(wire.get("idempotency_key").is_none());
    let decoded = wire_action(wire);
    let resolved = catalog.resolve_action(&decoded, &context, allow).unwrap();
    let argv = catalog.render_argv(resolved.invocation()).unwrap();
    assert_eq!(catalog.parse_cli(&argv).unwrap(), *resolved.invocation());
    // The handoff preserves out-of-band bindings even when no domain property exists.
    assert!(!resolved.invocation().arguments().contains_key("anchor"));
    assert_eq!(resolved.anchor(), Some("anc_pinned"));
    assert_eq!(resolved.bindings(), action.bindings());
    assert_eq!((catalog.handler_for(resolved.invocation()).unwrap())(resolved.invocation()), 3);
}

#[test]
fn read_and_record_actions_share_their_cli_json_contract_without_fabricating_keys() {
    let catalog = catalog(); let families = families(); let world = WorldId::parse("shp.acme").unwrap();
    let read_context = context(&world, &families, "claim.show");
    let read = catalog.suggest_action("claim.show", ContinuationSpec::default(), &read_context, allow).unwrap();
    assert_eq!(read.disposition(), Disposition::ReadOrCompute); assert!(matches!(read.key(), ActionKey::None));
    assert!(catalog.resolve_action(&read, &read_context, allow).unwrap().key().is_none());
    let record_context = context(&world, &families, "memo.register");
    let key = KeySpec::new("memo", "SYS-LIQ-1", "memo1", "NT", 0).unwrap().bind(&world).unwrap();
    let record = catalog.suggest_action("memo.register", ContinuationSpec { key: ActionKey::Bound(key.clone()),
        ..ContinuationSpec::default() }, &record_context, allow).unwrap();
    assert_eq!(record.disposition(), Disposition::CallerSubmit);
    assert_eq!(record.args()["key"], JsonValue::string(key.to_string()));
    assert_eq!(action_value(&record).get("idempotency_key"), Some(&JsonValue::string(key.to_string())));
    let resolved = catalog.resolve_action(&record, &record_context, allow).unwrap();
    assert_eq!(catalog.validate_input("memo.register", record.args().clone()).unwrap(), *resolved.invocation());
}

#[test]
fn supplied_key_must_agree_with_the_typed_key_before_policy_or_handler_resolution() {
    let catalog = catalog(); let families = families(); let world = WorldId::parse("shp.acme").unwrap();
    let context = context(&world, &families, "packet.prepare");
    let action = catalog.suggest_action("packet.prepare", packet_spec(), &context, allow).unwrap();
    for bad in [JsonValue::string("fpline1:shp.acme:pkt:C999002:rsc_revcos:FY2025:g0"), JsonValue::Bool(false)] {
        let mut wire = action_value(&action);
        map(map(&mut wire).get_mut("args").unwrap()).insert("key".into(), bad);
        // The envelope validates shape; the catalog adapter must catch disagreement.
        let forged = wire_action(wire);
        let error = catalog.resolve_action(&forged, &context, |_, _| panic!("must not reach policy")).unwrap_err();
        assert!(matches!(error, ContinuationError::BindingMismatch));
    }
}

#[test]
fn metadata_is_materialized_only_in_matching_schema_properties_and_never_disagrees() {
    let rows = rows(); let mut bindings = bindings(&rows);
    let claim = bindings.iter_mut().find(|binding| binding.verb_id == "claim.show").unwrap();
    for name in ["anchor", "workflow_run", "episode", "decision_point", "cursor"] {
        claim.input.arguments.push(arg(name, ArgumentKind::String, true));
    }
    let catalog = make_catalog(&rows, bindings); let families = families(); let world = WorldId::parse("shp.acme").unwrap();
    let context = context(&world, &families, "claim.show");
    let spec = packet_spec();
    let action = catalog.suggest_action("claim.show", ContinuationSpec { args: BTreeMap::new(),
        anchor: spec.anchor, key: ActionKey::None, bindings: ActionBindings { workflow_ref: None, ..spec.bindings } },
        &context, allow).unwrap();
    for (name, expected) in [("anchor", "anc_pinned"), ("workflow_run", "wfr_origin"), ("episode", "ep_episode"),
        ("decision_point", "decision1"), ("cursor", "cursor1")]
    { assert_eq!(action.args()[name], JsonValue::string(expected)); }
    let mut wrong = packet_spec(); wrong.args.insert("anchor".into(), JsonValue::string("anc_other"));
    assert!(catalog.suggest_action("packet.prepare", wrong,
        &ContinuationContext { input_schema: schema("packet.prepare"), ..context }, allow).is_err());
}

#[test]
fn mismatched_origin_and_unsupported_workflow_binding_refuse() {
    let catalog = catalog(); let families = families(); let world = WorldId::parse("shp.acme").unwrap();
    let context = context(&world, &families, "packet.prepare");
    for field in ["workflow_ref", "workflow_run", "episode", "decision_point", "cursor"] {
        let mut spec = packet_spec(); spec.args.insert(field.into(), JsonValue::string("other"));
        assert!(catalog.suggest_action("packet.prepare", spec, &context, allow).is_err());
    }
    let spec = ContinuationSpec { bindings: ActionBindings { workflow_ref: Some("wfr_origin.step1".into()),
        ..ActionBindings::default() }, ..ContinuationSpec::default() };
    assert!(matches!(catalog.suggest_action("claim.show", spec,
        &ContinuationContext { input_schema: schema("claim.show"), ..context }, allow),
        Err(ContinuationError::BindingMismatch)));
}

#[test]
fn full_family_and_temporal_rules_apply_to_generated_actions() {
    let catalog = catalog(); let families = families(); let world = WorldId::parse("shp.acme").unwrap();
    let context = context(&world, &families, "packet.prepare");
    for (scope, subject, time) in [("CTR-1", "rsc_one", "FY2025"), ("C999001", "other", "FY2025"),
        ("C999001", "rsc_one", "FY0000"), ("C999001", "rsc_one", "GD2027-02-30.TIM")]
    {
        let mut spec = packet_spec(); spec.key = ActionKey::Spec(KeySpec::new("pkt", scope, subject, time, 0).unwrap());
        assert!(catalog.suggest_action("packet.prepare", spec, &context, |_, _| panic!("invalid key")).is_err());
    }
    let empty = KeyFamilies::new(vec![]).unwrap();
    let error = catalog.suggest_action("packet.prepare", packet_spec(),
        &ContinuationContext { key_families: &empty, ..context }, allow).unwrap_err();
    assert!(matches!(error, ContinuationError::Refused(VerbError::UnregisteredFamily)));
}

#[test]
fn successor_actions_retain_the_exact_predecessor_and_reject_skips_or_conflicts() {
    let catalog = catalog(); let families = families(); let world = WorldId::parse("shp.acme").unwrap();
    let context = context(&world, &families, "tariff.bill.prepare");
    let previous = KeySpec::new("bill", "CTR-1", "invoice", "FY2025", 0).unwrap().bind(&world).unwrap();
    let next = KeySpec::new("bill", "CTR-1", "invoice", "FY2025", 1).unwrap().superseding(previous.clone()).unwrap();
    let action = catalog.suggest_action("tariff.bill.prepare", ContinuationSpec { key: ActionKey::Spec(next),
        ..ContinuationSpec::default() }, &context, allow).unwrap();
    assert_eq!(action.args()["supersede"], JsonValue::string(previous.to_string()));
    assert_eq!(catalog.resolve_action(&action, &context, allow).unwrap().key().unwrap().generation(), 1);
    let skipped = KeySpec::new("bill", "CTR-1", "invoice", "FY2025", 2).unwrap().superseding(previous).unwrap();
    assert_eq!(catalog.suggest_action("tariff.bill.prepare", ContinuationSpec { key: ActionKey::Spec(skipped),
        ..ContinuationSpec::default() }, &context, allow).unwrap_err().refusal_code(), Some(561));
    let mut wire = action_value(&action);
    map(map(&mut wire).get_mut("args").unwrap()).insert("supersede".into(),
        JsonValue::string("fpline1:shp.acme:bill:CTR-2:invoice:FY2025:g0"));
    assert!(matches!(catalog.resolve_action(&wire_action(wire), &context, allow), Err(ContinuationError::BindingMismatch)));
}

#[test]
fn bound_successor_arguments_cannot_cross_world_or_lineage() {
    let catalog = catalog(); let families = families(); let world = WorldId::parse("shp.acme").unwrap();
    let context = context(&world, &families, "tariff.bill.prepare");
    for (previous, code) in [("fpline1:shp.other:bill:CTR-1:invoice:FY2025:g0", 305),
        ("fpline1:shp.acme:bill:CTR-2:invoice:FY2025:g0", 561)]
    {
        let key = KeySpec::new("bill", "CTR-1", "invoice", "FY2025", 1).unwrap().bind(&world).unwrap();
        let spec = ContinuationSpec { key: ActionKey::Bound(key),
            args: BTreeMap::from([("supersede".into(), JsonValue::string(previous))]), ..ContinuationSpec::default() };
        assert_eq!(catalog.suggest_action("tariff.bill.prepare", spec, &context, allow).unwrap_err().refusal_code(), Some(code));
    }
}

#[test]
fn mode_world_and_bound_key_mismatches_return_world_mismatch() {
    let catalog = catalog(); let families = families(); let world = WorldId::parse("shp.acme").unwrap();
    let context = context(&world, &families, "packet.prepare");
    let foreign = WorldId::parse("shp.other").unwrap();
    let generated = catalog.suggest_action("packet.prepare", packet_spec(), &context, allow).unwrap();
    assert_eq!(catalog.resolve_action(&generated, &ContinuationContext { world: &foreign, ..context }, allow)
        .unwrap_err().refusal_code(), Some(305));
    let mut spec = packet_spec();
    spec.key = ActionKey::Bound(KeySpec::new("pkt", "C999001", "rsc_one", "FY2025", 0).unwrap().bind(&foreign).unwrap());
    assert_eq!(catalog.suggest_action("packet.prepare", spec, &context, allow).unwrap_err().refusal_code(), Some(305));
    assert_eq!(catalog.suggest_action("packet.prepare", packet_spec(),
        &ContinuationContext { mode: Mode::Gym, ..context }, allow).unwrap_err().refusal_code(), Some(305));
    let rows = vec![Row { modes: "\"G\"", ..rows()[0].clone() }];
    let gym_catalog = make_catalog(&rows, bindings(&rows));
    assert_eq!(gym_catalog.suggest_action("claim.show", ContinuationSpec::default(),
        &ContinuationContext { input_schema: schema("claim.show"), ..context }, allow).unwrap_err().refusal_code(), Some(305));
}

#[test]
fn admin_and_reserved_records_require_the_registered_principal_and_surface() {
    let catalog = catalog(); let families = families(); let world = WorldId::parse("live.acme.12345").unwrap();
    let human_context = ContinuationContext { mode: Mode::LiveAdvisory, principal: "human_reviewer",
        surface: Surface::InteractiveHuman, ..context(&world, &families, "auth.mint") };
    let spec = || ContinuationSpec { key: ActionKey::Spec(KeySpec::new("release", "CTR-1", "effect", "NT", 0).unwrap()),
        ..ContinuationSpec::default() };
    let action = catalog.suggest_action("auth.mint", spec(), &human_context, allow).unwrap();
    assert_eq!(action.disposition(), Disposition::HumanReview);
    let wire = action_value(&action); assert_eq!(wire.get("mcp_tool"), Some(&JsonValue::Null));
    for surface in [Surface::Agent, Surface::Mcp, Surface::NoninteractiveHuman, Surface::Service] {
        assert_eq!(catalog.resolve_action(&action, &ContinuationContext { surface, ..human_context }, allow)
            .unwrap_err().refusal_code(), Some(309));
    }
    let gate_context = ContinuationContext { input_schema: schema("gate.register"), principal: "gate_runner",
        surface: Surface::Service, ..human_context };
    let record = catalog.suggest_action("gate.register", ContinuationSpec { key: ActionKey::Spec(
        KeySpec::new("gate", "SYS-LIQ-1", "stage", "NT", 0).unwrap()), ..ContinuationSpec::default() },
        &gate_context, allow).unwrap();
    for surface in [Surface::Agent, Surface::Mcp, Surface::NoninteractiveHuman] {
        assert_eq!(catalog.resolve_action(&record, &ContinuationContext { surface, ..gate_context }, allow)
            .unwrap_err().refusal_code(), Some(309));
    }
    assert_eq!(catalog.resolve_action(&record, &ContinuationContext { principal: "not_gate_runner", ..gate_context }, allow)
        .unwrap_err().refusal_code(), Some(309));
}

#[test]
fn routing_schema_and_current_catalog_are_rechecked_after_wire_decode() {
    let catalog = catalog(); let families = families(); let world = WorldId::parse("shp.acme").unwrap();
    let context = context(&world, &families, "packet.prepare");
    let action = catalog.suggest_action("packet.prepare", packet_spec(), &context, allow).unwrap();
    for (field, value) in [("mcp_tool", JsonValue::string("claim_show")),
        ("schema_version", JsonValue::unsigned(2)), ("mcp_cluster", JsonValue::string("claims")),
        ("why", JsonValue::string("untrusted-output-canary"))]
    {
        let mut wire = action_value(&action); map(&mut wire).insert(field.into(), value);
        assert!(matches!(catalog.resolve_action(&wire_action(wire), &context, allow), Err(ContinuationError::BindingMismatch)));
    }
    assert!(matches!(catalog.resolve_action(&action,
        &ContinuationContext { input_schema: schema("claim.show"), ..context }, allow), Err(ContinuationError::BindingMismatch)));
    let rows = rows(); let mut next_bindings = bindings(&rows);
    next_bindings.iter_mut().find(|binding| binding.verb_id == "packet.prepare").unwrap()
        .input.arguments.push(arg("new_required_witness", ArgumentKind::String, true));
    let next_catalog = make_catalog(&rows, next_bindings);
    assert!(matches!(next_catalog.resolve_action(&action, &context, allow), Err(ContinuationError::Surface(SurfaceError::MissingArgument))));
    let old = catalog.resolve_action(&action, &context, allow).unwrap();
    assert!(matches!(next_catalog.handler_for(old.invocation()), Err(SurfaceError::CatalogMismatch)));
}

#[test]
fn current_policy_is_mandatory_on_generation_and_every_later_resolution() {
    let catalog = catalog(); let families = families(); let world = WorldId::parse("shp.acme").unwrap();
    let context = context(&world, &families, "packet.prepare");
    let calls = Cell::new(0); let enabled = Cell::new(true);
    let policy = |_: &VerbRow, call: &ContinuationInvocation| {
        calls.set(calls.get() + 1);
        assert_eq!(call.anchor(), Some("anc_pinned"));
        if enabled.get() { Ok(()) } else { Err(deny()) }
    };
    let action = catalog.suggest_action("packet.prepare", packet_spec(), &context, policy).unwrap();
    assert_eq!(calls.get(), 1);
    catalog.resolve_action(&action, &context, policy).unwrap(); assert_eq!(calls.get(), 2);
    enabled.set(false);
    let error = catalog.resolve_action(&wire_action(action_value(&action)), &context, policy).unwrap_err();
    assert_eq!(calls.get(), 3);
    assert!(!format!("{error:?} {error}").contains("private-evidence-canary"));
    let ContinuationError::Unauthorized(refusal) = error else { panic!("policy refusal"); };
    assert_eq!(refusal, deny());
    assert_eq!(catalog.suggest_action("packet.prepare", packet_spec(), &context, policy)
        .unwrap_err().refusal_code(), Some(306));
    assert_eq!(calls.get(), 4);
}

#[test]
fn owner_policy_checks_filing_identity_with_the_resolved_key() {
    let catalog = catalog(); let families = families(); let world = WorldId::parse("shp.acme").unwrap();
    let context = context(&world, &families, "packet.prepare");
    let respondent = Respondent::new(RespondentKind::FercCid, "C999001").unwrap();
    let roster = FilingRoster::new(world.clone(), 1, vec![(respondent.clone(), Some("SYS-LIQ-1".into()))]).unwrap();
    let error = catalog.suggest_action("packet.prepare", packet_spec(), &context, |_, call| {
        roster.validate(call.key().unwrap(), &respondent).map_err(|error| Refusal::new(
            error.refusal_code().unwrap(), "NoClaimInDomain", "Use the admitted respondent scope.", vec![], vec![]).unwrap())
    }).unwrap_err();
    assert_eq!(error.refusal_code(), Some(201));
}

#[test]
fn unknown_inputs_and_unbound_transport_metadata_never_reach_policy() {
    let catalog = catalog(); let families = families(); let world = WorldId::parse("shp.acme").unwrap();
    let context = context(&world, &families, "packet.prepare");
    let mut spec = packet_spec(); spec.args.insert("private_unknown".into(), JsonValue::string("private-canary"));
    let error = catalog.suggest_action("packet.prepare", spec, &context, |_, _| panic!("invalid schema")).unwrap_err();
    assert!(matches!(error, ContinuationError::Surface(SurfaceError::UnknownArgument)));
    assert!(!format!("{error:?} {error}").contains("private-canary"));
    let mut spec = packet_spec(); spec.bindings = ActionBindings::default();
    spec.args.insert("workflow_ref".into(), JsonValue::string("wfr_unbound"));
    assert!(catalog.suggest_action("packet.prepare", spec, &context, |_, _| panic!("unbound origin")).is_err());
    let mut spec = packet_spec(); spec.key = ActionKey::None;
    assert!(catalog.suggest_action("packet.prepare", spec, &context, |_, _| panic!("missing key")).is_err());
}

#[test]
fn exact_decimals_and_nested_arguments_survive_the_actual_action_round_trip() {
    let rows = rows(); let mut bindings = bindings(&rows);
    let claim = bindings.iter_mut().find(|binding| binding.verb_id == "claim.show").unwrap();
    claim.input.arguments.extend([arg("amount", ArgumentKind::Number, true), arg("filter", ArgumentKind::Object, true)]);
    let catalog = make_catalog(&rows, bindings); let families = families(); let world = WorldId::parse("shp.acme").unwrap();
    let context = context(&world, &families, "claim.show");
    let JsonValue::Object(args) = json::parse(br#"{"amount":123456789012345678901234567890.0100,"filter":{"values":[-0.00100,1e-300]},"sample":"$(data-only)"}"#).unwrap() else { panic!("fixture"); };
    let action = catalog.suggest_action("claim.show", ContinuationSpec { args: args.clone(),
        ..ContinuationSpec::default() }, &context, allow).unwrap();
    let wire = action_value(&action);
    assert_eq!(wire.get("why"), Some(&JsonValue::string("Registered continuation for claim.show.")));
    let resolved = catalog.resolve_action(&wire_action(wire), &context, allow).unwrap();
    assert_eq!(resolved.invocation().arguments(), &args);
    assert_eq!(catalog.parse_cli(&catalog.render_argv(resolved.invocation()).unwrap()).unwrap(), *resolved.invocation());
    assert!(!format!("{resolved:?}").contains("data-only"));
}

#[test]
fn wait_and_terminal_dispositions_never_become_invocations() {
    let catalog = catalog(); let families = families(); let world = WorldId::parse("shp.acme").unwrap();
    let context = context(&world, &families, "claim.show");
    for disposition in [Disposition::AwaitOutcome, Disposition::Terminal] {
        let action = Action::wait(disposition, "waiting", "Await the original outcome.").unwrap();
        assert!(matches!(catalog.resolve_action(&action, &context, |_, _| panic!("not callable")),
            Err(ContinuationError::NotCallable)));
    }
}

#[test]
fn generation_is_deterministic_across_catalog_order_and_diagnostics_do_not_echo_data() {
    let rows = rows(); let catalog = make_catalog(&rows, bindings(&rows));
    let mut reversed = rows.clone(); reversed.reverse();
    let mut bindings = bindings(&reversed); bindings.reverse();
    let reordered = make_catalog(&reversed, bindings);
    let families = families(); let world = WorldId::parse("shp.acme").unwrap();
    let context = context(&world, &families, "packet.prepare");
    let first = catalog.suggest_action("packet.prepare", packet_spec(), &context, allow).unwrap();
    let second = reordered.suggest_action("packet.prepare", packet_spec(), &context, allow).unwrap();
    assert_eq!(catalog.digest(), reordered.digest()); assert_eq!(action_value(&first), action_value(&second));
    let mut spec = packet_spec(); spec.args.insert("sample".into(), JsonValue::string("private-canary"));
    assert!(!format!("{spec:?}").contains("private-canary"));
    let context = ContinuationContext { schema_version: 0, ..context };
    let error = catalog.suggest_action("packet.prepare", spec, &context, allow).unwrap_err();
    assert!(matches!(error, ContinuationError::BindingMismatch));
    assert!(!format!("{error:?} {error}").contains("private-canary"));
}
