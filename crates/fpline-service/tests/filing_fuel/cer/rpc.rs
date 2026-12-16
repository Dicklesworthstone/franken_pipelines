//! Real deployment, RPC and retained archive coverage for the captured CER panel.
#![cfg(unix)]
use super::*;
use fpline_service::{FilingDeploymentConfig, fuel_inputs::encode_cross_schedule_input};
use std::fs;

#[path = "../../filing_config_common/mod.rs"]
mod owner_config;

fn deploy(rig: Rig, input: &CrossScheduleInput) -> Rig {
    deploy_with_input(rig, Some(input))
}

fn deployment_body(rig: &Rig, input: Option<&CrossScheduleInput>) -> JsonValue {
    let mut owner = owner_config::bundle(&world(), rig.fixture.disclosure.epoch(), &Label::public(),
        &rig.fixture.entitlements, &rig.fixture.current_rights, &rig.scope, &rig.fixture.usage);
    let fields = owner_config::map(&mut owner);
    fields.insert("schema".into(), JsonValue::string("fpline.filing-deployment/3"));
    fields.insert("return_mappings".into(), JsonValue::Array(Vec::new()));
    fields.insert("cross_schedule_inputs".into(), JsonValue::Array(input.into_iter().map(|input|
        json::parse(&encode_cross_schedule_input(input).unwrap()).unwrap()).collect()));
    owner
}

fn deploy_with_input(rig: Rig, input: Option<&CrossScheduleInput>) -> Rig {
    let owner = deployment_body(&rig, input);
    let owner = FilingDeploymentConfig::parse(&json::encode(&owner).unwrap()).unwrap();
    let epoch = owner.policy_epoch();
    let Rig { dir, node, fixture, plan, scope, clock, .. } = rig;
    drop(node);
    let mut node = ServiceNode::open_with_clock(ProcessRole::Daemon, &dir, world(), [72; 32],
        None, Box::new(clock.clone())).unwrap();
    node.install_filing_deployment(owner).unwrap();
    assert_eq!(node.sessions().policy_epoch(), epoch);
    let credential = node.sessions_mut().issue("reader",
        BTreeSet::from([ServiceRoleCap::PublicRead, ServiceRoleCap::OperatorRead, ServiceRoleCap::FilingWrite]),
        CallerSurface::Service, "fplined", 501);
    Rig { dir, node, fixture, plan, scope, clock, credential }
}
#[test]
fn boundary_coverage_cli_replays_the_registered_panel_and_retains_day_faults() {
    use fpline_coupon::testlog::{ValidationContext, hash_binary_file, validate_log_bytes};
    use std::{io::Write, os::unix::fs::OpenOptionsExt, process::Command};

    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().parent().unwrap();
    let daemon = Path::new(env!("CARGO_BIN_EXE_fplined"));
    let cli = std::env::var_os("FPLINE_BIN").map(PathBuf::from)
        .unwrap_or_else(|| daemon.with_file_name("fpline"));
    assert!(cli.is_file(), "provide the same-candidate CLI through FPLINE_BIN");
    for (name, missing, duplicate) in [
        ("complete", None, None),
        ("missing", Some(CivilDate::new(2024, 2, 29).unwrap()), None),
        ("duplicate", None, Some(CivilDate::new(2025, 5, 2).unwrap())),
    ] {
        let bytes = csv(missing, duplicate, false);
        let source = sha(&bytes).to_hex();
        let (mut rig, input, anchor) = setup_cer(vec![bytes], true);
        // Preserve the filing decision scope. Only the recipient of the
        // current disclosure grant changes to the daemon's bootstrap reader.
        let operator = id("operator-local");
        for grant in &mut rig.fixture.current_rights {
            grant.recipients.insert(Recipient::Principal(operator.clone()));
        }
        for grant in &mut rig.fixture.entitlements { grant.principal = operator.clone(); }
        let mut config = deployment_body(&rig, Some(&input));
        *owner_config::path(&mut config, &["readers", "0", "principal"]) = JsonValue::string(operator.as_str());
        let data = rig.dir.clone();
        drop(rig);
        let files = trusted_temp_dir(&format!("fpl-coverage-{name}-{}-{}", std::process::id(),
            SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()));
        let write = |file: &str, bytes: &[u8]| {
            let path = files.join(file);
            let mut out = fs::OpenOptions::new().create_new(true).write(true).mode(0o600).open(&path).unwrap();
            out.write_all(bytes).unwrap();
            path
        };
        let owner = write("filing.json", &json::encode(&config).unwrap());
        fpline_service::filing_config_io::load_filing_deployment(&owner).unwrap();
        let inventory = write("inventory.json", &json::encode(&JsonValue::Object(Args::from([
            ("case".into(), JsonValue::string(name)), ("anchor".into(), JsonValue::string(&anchor)),
            ("source_sha256".into(), JsonValue::string(source)),
        ]))).unwrap());
        let log = files.join("coverage.ndjson");
        let run = Command::new("bash").arg(repo.join("tests/e2e/bd059_boundary_coverage.sh"))
            .env("FPLINE_BIN", &cli).env("FPLINED_BIN", daemon)
            .env("FPLINE_TESTLOG_OUT", &log).env("FPLINE_TEST_CAPTURE_DIR", data)
            .env("FPLINE_TEST_OWNER", owner).env("FPLINE_TEST_INVENTORY", &inventory)
            .output().unwrap();
        assert!(run.status.success(), "coverage {name} {log:?} {:?} {} {}", run.status.code(),
            String::from_utf8_lossy(&run.stdout), String::from_utf8_lossy(&run.stderr));
        let raw = fs::read(&log).unwrap();
        let mut ctx = ValidationContext::default();
        for (bin, path) in [("fpline", cli.as_path()), ("fplined", daemon)] {
            ctx.expected_bin_digests.insert(bin.into(), hash_binary_file(path).unwrap());
        }
        ctx.expected_inputs.insert("fixtures".into(), hash_binary_file(&inventory).unwrap());
        ctx.expected_inputs.insert("question_registry".into(),
            hash_binary_file(&repo.join("registries/questions.toml")).unwrap());
        let report = validate_log_bytes(&raw, &mut ctx);
        assert!(report.valid, "{:?}", report.failures);
        let mut cas = fpline_object::CasStore::open(files.join("evidence")).unwrap();
        let (manifest, _) = cas.put_bytes(&raw).unwrap();
        assert_eq!(cas.get_verified(manifest.root).unwrap().1, raw);
        let rows = fpline_formats::testlog::decode(&raw).unwrap();
        let windows = rows.iter().filter_map(|row| row.get("step")?.as_str())
            .filter(|step| step.starts_with("window.")).collect::<std::collections::BTreeSet<_>>();
        assert_eq!(windows.len(), 15);
        for (case, suffix) in [("missing", ".missing.20240229"), ("duplicate", ".duplicate.20250502")] {
            assert_eq!(windows.iter().filter(|step| step.ends_with(suffix)).count(),
                if case == name { 2 } else { 0 });
        }
        for step in ["panel", "question", "wrong.system", "question.wrong.system", "unauthorized",
            "restart.panel", "restart.question"] {
            assert_eq!(rows.iter().filter(|row| row.get("step").and_then(|v| v.as_str()) == Some(step)
                && row.get("verdict").and_then(|v| v.as_str()) == Some("PASS")).count(), 1, "{step}");
        }
    }
}

fn permit_and_deploy(mut rig: Rig, input: &CrossScheduleInput, body: &Args) -> Rig {
    permit_body(&mut rig, input, body);
    deploy(rig, input)
}
fn coverage_args(anchor: &str) -> Args {
    Args::from([
        ("system".into(), JsonValue::string("main")),
        ("as_of".into(), JsonValue::string(anchor)),
    ])
}

fn ask_coverage(rig: &mut Rig, mut args: Args) -> ServiceReply {
    args.insert("question_id".into(), JsonValue::string("Q-DATA-04"));
    call(rig, "question.run", args, None)
}

fn assert_coverage_answer(rig: &mut Rig, args: Args, direct: &ServiceReply, expected_refusal: bool) {
    let heads = rig.node.ledger().all_heads();
    let roots = rig.node.cas().published_roots().clone();
    let answer = ask_coverage(rig, args);
    ok(&answer);
    assert_eq!(answer.envelope.anchor(), direct.envelope.anchor());
    assert!(answer.human.contains("D-14") && answer.human.contains("daily"), "{}", answer.human);
    let data = answer.envelope.data();
    assert_eq!(data["authority_unchanged"], JsonValue::Bool(true));
    assert_eq!(data["answered_by_expected_refusal"], JsonValue::Bool(expected_refusal));
    assert_eq!(data["next_action"], JsonValue::Null);
    assert_eq!(data["pinned_anchor"], direct.envelope.data()["input_anchor"]);
    let steps = array(&data["steps"]);
    assert_eq!(steps.len(), 1, "expected one coverage read");
    let step = &steps[0];
    assert_eq!(step.get("verb"), Some(&JsonValue::string("survey.coverage.show")));
    assert_eq!(step.get("class"), Some(&JsonValue::string("read")));
    assert_eq!(step.get("ok"), Some(&JsonValue::Bool(!expected_refusal)));
    assert_eq!(step.get("expected_refusal_answer"), Some(&JsonValue::Bool(expected_refusal)));
    let nested = step.get("envelope").unwrap();
    assert_eq!(nested.get("data"), Some(&JsonValue::Object(direct.envelope.data().clone())));
    if expected_refusal {
        assert_eq!(nested.get("refusal").unwrap().get("code"), Some(&JsonValue::string("FPLINE-REF-254")));
    }
    assert_eq!(rig.node.ledger().all_heads(), heads);
    assert_eq!(rig.node.cas().published_roots(), &roots);
}

#[test]
fn coverage_read_reports_heat_uncertainty_without_promoting_a_slot() {
    let (rig, input, anchor) = setup_cer(vec![csv(None, None, false)], false);
    let mut rig = deploy(rig, &input);
    let heads = rig.node.ledger().all_heads();
    let roots = rig.node.cas().published_roots().clone();
    let mut args = coverage_args(&anchor);
    args.insert("year".into(), JsonValue::unsigned(2025));
    args.insert("company_id".into(), JsonValue::string("C001060"));
    let shown = call(&mut rig, "survey.coverage.show", args.clone(), None);
    ok(&shown);
    refused(&call(&mut rig, "survey.coverage.show", args.clone(), Some("unused")), 201);
    let data = shown.envelope.data();
    assert_eq!(shown.envelope.anchor(), Some(anchor.as_str()));
    assert_eq!(data["qualified"], JsonValue::Bool(false));
    assert_eq!(data["system_slot_promoted"], JsonValue::Bool(false));
    assert_eq!(data["assured"], JsonValue::Bool(false));
    let coverage = &data["coverage"];
    assert_eq!(coverage.get("coverage_rule_state").unwrap().as_str(), Some("provisional"));
    assert_eq!(coverage.get("adverse_heat_bound"), Some(&JsonValue::Null));
    assert_eq!(coverage.get("heat_basis").unwrap().get("kind").unwrap().as_str(), Some("daily"));
    assert_eq!(coverage.get("meter_independence").unwrap().as_str(), Some("unknown"));
    assert_eq!(array(coverage.get("windows").unwrap()).len(), 15);
    assert!(shown.human.contains("provisional") && shown.human.contains("daily"));
    assert_coverage_answer(&mut rig, args.clone(), &shown, false);
    refused(&ask_coverage(&mut rig, Args::new()), 201);
    for (field, value, code) in [
        ("qualified", JsonValue::Bool(true), 201),
        ("allow_older_cut", JsonValue::Bool(true), 201),
        ("system", JsonValue::string(" "), 201),
        ("system", JsonValue::string("other"), 270),
        ("company_id", JsonValue::string("C001061"), 270),
        ("year", JsonValue::unsigned(2024), 270),
    ] {
        let mut bad = args.clone();
        bad.insert(field.into(), value);
        refused(&ask_coverage(&mut rig, bad), code);
    }
    for (field, value, code) in [
        ("system", JsonValue::string("other"), 270),
        ("company_id", JsonValue::string("C001061"), 270),
        ("year", JsonValue::unsigned(2024), 270),
        ("year", JsonValue::string("2025"), 201),
        ("company_id", JsonValue::string("1060"), 201),
        ("adverse_heat", JsonValue::unsigned(0), 201),
        ("qualified", JsonValue::Bool(true), 201),
        ("as_of", JsonValue::string("anc_9999999999999999"), 201),
    ] {
        let mut bad = args.clone();
        bad.insert(field.into(), value);
        let reply = call(&mut rig, "survey.coverage.show", bad, None);
        refused(&reply, code);
        assert!(!reply.envelope.data().contains_key("coverage"));
    }
    rig.credential = rig.node.sessions_mut().issue("reader", BTreeSet::from([ServiceRoleCap::PublicRead]),
        CallerSurface::Service, "fplined", 501);
    refused(&ask_coverage(&mut rig, args.clone()), 306);
    refused(&call(&mut rig, "survey.coverage.show", args, None), 306);
    assert_eq!(heads, rig.node.ledger().all_heads());
    assert_eq!(rig.node.cas().published_roots(), &roots);
}

#[test]
fn duplicate_day_refuses_coverage_and_preserves_the_two_affected_windows() {
    let duplicate = CivilDate::new(2025, 5, 2).unwrap();
    let (rig, input, anchor) = setup_cer(vec![csv(None, Some(duplicate), false)], false);
    let mut rig = deploy(rig, &input);
    let reply = call(&mut rig, "survey.coverage.show", coverage_args(&anchor), None);
    refused(&reply, 254);
    assert_coverage_answer(&mut rig, coverage_args(&anchor), &reply, true);
    let data = reply.envelope.data();
    assert_eq!(data["qualified"], JsonValue::Bool(false));
    let windows = array(data["coverage"].get("windows").unwrap());
    assert_eq!(windows.len(), 15);
    let affected: Vec<_> = windows.iter().filter(|row| row.get("duplicate_days").unwrap().get("count")
        == Some(&JsonValue::unsigned(1))).collect();
    assert_eq!(affected.len(), 2);
    for row in affected {
        assert_eq!(row.get("coverage_rule_state").unwrap().as_str(), Some("failed"));
        assert_eq!(row.get("window").unwrap().get("year"), Some(&JsonValue::unsigned(2025)));
        assert_eq!(array(row.get("duplicate_days").unwrap().get("dates").unwrap()), &[JsonValue::string("2025-05-02")]);
    }
}

fn comparison_data(data: &Args) -> &JsonValue {
    array(&data["cases"])[0].get("cer_comparison").unwrap()
}
fn explain_args(id: &str) -> Args { BTreeMap::from([("id".into(), JsonValue::string(id))]) }

struct Archives {
    screen_id: String,
    packet_id: String,
    screen_key: String,
    packet_key: String,
    screen_root: Digest,
    packet_root: Digest,
    screen: Args,
    packet: Args,
}
fn archive(rig: Rig, input: &CrossScheduleInput, anchor: &str, computed: &ServiceReply) -> (Rig, Archives) {
    let screen_key = key("rsc", "cross_schedule_fuel");
    let expected_screen = screen_body(computed, &screen_key);
    let mut rig = permit_and_deploy(rig, input, &expected_screen);
    let registered = call(&mut rig, "ratebase.screen.register", args(anchor), Some(&screen_key)); ok(&registered);
    let screen_id = registered.envelope.data()["screen_id"].as_str().unwrap().to_owned();
    let screen_root = Digest::parse_hex(registered.envelope.data()["screen_cas_blake3"].as_str().unwrap()).unwrap();
    assert_eq!(json::parse(&rig.node.cas().get_verified(screen_root).unwrap().1).unwrap(), JsonValue::Object(expected_screen.clone()));
    let packet_key = key("pkt", &screen_id);
    let expected_packet = packet_body(&registered, &packet_key);
    let mut rig = permit_and_deploy(rig, input, &expected_packet);
    let packet = call(&mut rig, "packet.prepare", packet_args(&screen_id), Some(&packet_key)); ok(&packet);
    let packet_id = packet.envelope.data()["packet_id"].as_str().unwrap().to_owned();
    let packet_root = Digest::parse_hex(packet.envelope.data()["cas_blake3"].as_str().unwrap()).unwrap();
    assert_eq!(json::parse(&rig.node.cas().get_verified(packet_root).unwrap().1).unwrap(), JsonValue::Object(expected_packet.clone()));
    (rig, Archives { screen_id, packet_id, screen_key, packet_key, screen_root, packet_root,
        screen: expected_screen, packet: expected_packet })
}

#[test]
fn cer_panel_and_capture_provenance_reach_owner_config_rpc_screen_and_replayed_packet() {
    let (rig, input, anchor) = setup_cer(vec![csv(None, None, false)], true);
    let input = decision_input(input, &cer_catalog());
    let catalog_pin = rig.fixture.catalog.pin();
    let expected = visible(rig.compute(&input, &anchor).unwrap());
    let mut rig = deploy(rig, &input);
    let computed = call(&mut rig, "ratebase.screen", args(&anchor), None); ok(&computed);
    let data = computed.envelope.data();
    let decision = comparison_data(data).get("provenance").unwrap().get("decision_slice").unwrap();
    assert_eq!(decision.get("catalog_digest"), Some(&JsonValue::string(catalog_pin.digest.to_hex())));
    assert_eq!(decision.get("catalog_epoch"), Some(&JsonValue::unsigned(catalog_pin.epoch)));
    assert_eq!(decision.get("complete_energy_days"), Some(&JsonValue::unsigned(1096)));
    assert_eq!(decision.get("expected_seconds"), Some(&JsonValue::unsigned(86_400)));
    assert_eq!(decision.get("tolerance_seconds"), Some(&JsonValue::unsigned(3_600)));
    assert_eq!(data["state"], JsonValue::string("consistent"));
    assert_eq!(data["assured"], JsonValue::Bool(false));
    assert_eq!(data["declaration_digest"], JsonValue::string(input.fingerprint().unwrap().to_hex()));
    assert_eq!(array(&data["filing_inputs"]).len(), 15);
    let actual_refs: BTreeSet<_> = array(&data["evidence_refs"]).iter().map(|value| {
        let Some(JsonValue::Number(sequence)) = value.get("seq") else { panic!("retained sequence"); };
        (value.get("context").unwrap().as_str().unwrap().to_owned(), sequence.parse::<u64>().unwrap(),
            value.get("digest").unwrap().as_str().unwrap().to_owned())
    }).collect();
    let expected_refs: BTreeSet<_> = expected.evidence_refs.iter().map(|reference| (
        reference.context.as_str().to_owned(), reference.seq, reference.digest.to_hex(),
    )).collect();
    assert_eq!(actual_refs, expected_refs);
    let cer = comparison_data(data);
    assert_eq!(cer.get("state"), Some(&JsonValue::string("compared")));
    assert_eq!(cer.get("assured"), Some(&JsonValue::Bool(false)));
    assert_eq!(cer.get("system_slot_promoted"), Some(&JsonValue::Bool(false)));
    let coverage = cer.get("coverage").unwrap();
    assert_eq!(array(coverage.get("windows").unwrap()).len(), 15);
    assert_eq!(coverage.get("required_annual_windows"), Some(&JsonValue::unsigned(3)));
    assert_eq!(coverage.get("required_quarter_windows"), Some(&JsonValue::unsigned(12)));
    assert_eq!(array(cer.get("windows").unwrap()).len(), 5);
    assert_eq!(coverage.get("coverage_rule_state"), Some(&JsonValue::string("qualified")));
    let survey = call(&mut rig, "survey.coverage.show", coverage_args(&anchor), None);
    ok(&survey);
    assert_coverage_answer(&mut rig, coverage_args(&anchor), &survey, false);
    assert_eq!(survey.envelope.anchor(), Some(anchor.as_str()));
    let panel = survey.envelope.data();
    assert_eq!(panel["qualified"], JsonValue::Bool(true));
    assert_eq!(panel["input_anchor_digest"], data["input_anchor_digest"]);
    assert_eq!(panel["coverage"], *coverage);
    for field in ["provenance", "source_slots", "system_slot_promoted", "assured"] {
        assert_eq!(panel.get(field), cer.get(field));
    }
    assert!(!panel.contains_key("cases") && !panel.contains_key("filing_inputs"));
    assert!(array(coverage.get("windows").unwrap()).iter().all(|window|
        window.get("ratio_exact") == Some(&JsonValue::string("9/10"))));
    let provenance = cer.get("provenance").unwrap();
    assert_eq!(array(provenance.get("panel_row_locators").unwrap()).len(), 1096);
    let capture = &array(provenance.get("captures").unwrap())[0];
    assert_eq!(capture.get("committed").unwrap().get("context"), Some(&JsonValue::string("CELL-SRC")));
    assert_eq!(capture.get("issuer_interpretation_authority"), Some(&JsonValue::string("owner-declared-from-captured-evidence")));
    let selected = expected.cer_provenance.values().next().unwrap();
    assert_eq!(provenance.get("selection_digest"), Some(&JsonValue::string(selected.series.fingerprint().to_hex())));
    assert_eq!(capture.get("source_sha256"), Some(&JsonValue::string(selected.captures[0].source_sha256.to_hex())));
    assert!(array(capture.get("evidence_refs").unwrap()).iter().all(|reference|
        array(&data["evidence_refs"]).contains(reference)));

    let (rig, archives) = archive(rig, &input, &anchor, &computed);
    assert_eq!(archives.screen["cases"], data["cases"]);
    assert_eq!(archives.packet["cases"], data["cases"]);
    assert_eq!(archives.screen["evidence_refs"], data["evidence_refs"]);
    for body in [&archives.screen, &archives.packet] {
        let retained = comparison_data(body);
        assert_eq!(retained.get("provenance").unwrap().get("decision_slice"), Some(decision));
        assert_eq!(retained.get("assured"), Some(&JsonValue::Bool(false)));
        assert_eq!(retained.get("system_slot_promoted"), Some(&JsonValue::Bool(false)));
        assert_eq!(array(retained.get("coverage").unwrap().get("windows").unwrap()).len(), 15);
        assert_eq!(array(retained.get("windows").unwrap()).len(), 5);
    }
    let mut rig = rig;
    rig.fixture.refresh_disclosure(rig.fixture.disclosure.epoch() + 1);
    let mut rig = deploy_with_input(rig, None);
    let live = call(&mut rig, "ratebase.screen", args(&anchor), None);
    assert_eq!(live.envelope.refusal().unwrap().code(), 270);
    let heads = rig.node.ledger().all_heads(); let roots = rig.node.cas().published_roots().clone();
    let replay = call(&mut rig, "ratebase.screen.register", args(&anchor), Some(&archives.screen_key)); ok(&replay);
    assert_eq!(replay.envelope.data()["already_prepared"], JsonValue::Bool(true));
    assert_eq!(replay.envelope.data()["screen_id"], JsonValue::string(&archives.screen_id));
    assert_eq!(replay.envelope.data()["cases"], archives.screen["cases"]);
    assert_eq!(replay.envelope.data()["evidence_refs"], archives.screen["evidence_refs"]);
    let replay = call(&mut rig, "packet.prepare", packet_args(&archives.screen_id), Some(&archives.packet_key)); ok(&replay);
    assert_eq!(replay.envelope.data()["already_prepared"], JsonValue::Bool(true));
    assert_eq!(replay.envelope.data()["status_ref"], JsonValue::string(&archives.packet_id));
    let outcome = json::parse(replay.envelope.data()["outcome_json"].as_str().unwrap().as_bytes()).unwrap();
    assert_eq!(outcome.get("packet_id"), Some(&JsonValue::string(&archives.packet_id)));
    assert_eq!(outcome.get("cas_blake3"), Some(&JsonValue::string(archives.packet_root.to_hex())));
    ok(&call(&mut rig, "explain.id", explain_args(&archives.packet_id), None));
    assert_eq!(rig.node.ledger().all_heads(), heads); assert_eq!(rig.node.cas().published_roots(), &roots);
    assert_eq!(json::parse(&rig.node.cas().get_verified(archives.screen_root).unwrap().1).unwrap(), JsonValue::Object(archives.screen));
    assert_eq!(json::parse(&rig.node.cas().get_verified(archives.packet_root).unwrap().1).unwrap(), JsonValue::Object(archives.packet));
}

#[test]
fn an_earlier_missing_leap_day_refuses_the_complete_case_year_without_archiving_a_partial_panel() {
    let missing = CivilDate::new(2024, 2, 29).unwrap();
    let (rig, input, anchor) = setup_cer(vec![csv(Some(missing), None, false)], true);
    let mut rig = deploy(rig, &input);
    let computed = call(&mut rig, "ratebase.screen", args(&anchor), None); refused(&computed, 270);
    let data = computed.envelope.data();
    assert_eq!(data["state"], JsonValue::string("refused"));
    assert_eq!(data["comparison_counts"].get("missing_inputs"), Some(&JsonValue::unsigned(1)));
    let cer = comparison_data(data);
    let coverage = cer.get("coverage").unwrap();
    let windows = array(coverage.get("windows").unwrap());
    assert_eq!(windows.len(), 15);
    assert_eq!(coverage.get("required_annual_windows"), Some(&JsonValue::unsigned(3)));
    assert_eq!(coverage.get("required_quarter_windows"), Some(&JsonValue::unsigned(12)));
    assert_eq!(coverage.get("coverage_rule_state"), Some(&JsonValue::string("failed")));
    let survey = call(&mut rig, "survey.coverage.show", coverage_args(&anchor), None);
    refused(&survey, 254);
    assert_coverage_answer(&mut rig, coverage_args(&anchor), &survey, true);
    assert_eq!(survey.envelope.anchor(), Some(anchor.as_str()));
    assert_eq!(survey.envelope.data()["coverage"], *coverage);
    let affected: Vec<_> = windows.iter().filter(|window|
        window.get("missing_days").unwrap().get("count") == Some(&JsonValue::unsigned(1))).collect();
    assert_eq!(affected.len(), 2);
    for window in affected {
        assert_eq!(window.get("window").unwrap().get("year"), Some(&JsonValue::unsigned(2024)));
        assert_eq!(array(window.get("missing_days").unwrap().get("dates").unwrap()), &[JsonValue::string("2024-02-29")]);
        assert_eq!(window.get("numerator_dth_exact"), Some(&JsonValue::Null));
        assert_eq!(window.get("refusal").unwrap().get("refusal_code"), Some(&JsonValue::unsigned(270)));
    }
    let case_windows = array(cer.get("windows").unwrap());
    assert_eq!(case_windows.len(), 5);
    assert!(case_windows.iter().all(|window| window.get("state") == Some(&JsonValue::string("coverage"))
        && window.get("window").unwrap().get("year") == Some(&JsonValue::unsigned(2025))));

    let heads = rig.node.ledger().all_heads(); let roots = rig.node.cas().published_roots().clone();
    let screen_key = key("rsc", "cross_schedule_fuel");
    let mut rig = permit_and_deploy(rig, &input, &screen_body(&computed, &screen_key));
    let registered = call(&mut rig, "ratebase.screen.register", args(&anchor), Some(&screen_key)); refused(&registered, 270);
    assert_eq!(registered.envelope.data()["cases"], data["cases"]);
    assert!(!registered.envelope.data().contains_key("screen_id"));
    let missing_screen = "rsc_0000000000000000";
    let missing_key = key("pkt", missing_screen);
    hidden(&call(&mut rig, "packet.prepare", packet_args(missing_screen), Some(&missing_key)));
    assert_eq!(rig.node.ledger().all_heads(), heads); assert_eq!(rig.node.cas().published_roots(), &roots);
    let mut rig = deploy(rig, &input);
    refused(&call(&mut rig, "ratebase.screen.register", args(&anchor), Some(&screen_key)), 270);
    assert_eq!(rig.node.ledger().all_heads(), heads); assert_eq!(rig.node.cas().published_roots(), &roots);
}

fn archived_reads(rig: &mut Rig, anchor: &str, archives: &Archives) -> [ServiceReply; 3] {
    [call(rig, "ratebase.screen.register", args(anchor), Some(&archives.screen_key)),
        call(rig, "packet.prepare", packet_args(&archives.screen_id), Some(&archives.packet_key)),
        call(rig, "explain.id", explain_args(&archives.packet_id), None)]
}

fn assert_diff_visibility(rig: &mut Rig, from: &str, archives: &Archives, visible: bool) {
    for (kind, id) in [("screen.ratebase", &archives.screen_id), ("packet.ratebase", &archives.packet_id)] {
        let reply = call(rig, "anchor.diff", BTreeMap::from([
            ("from".into(), JsonValue::string(from)), ("kind".into(), JsonValue::string(kind)),
            ("subject".into(), JsonValue::string(id)), ("limit".into(), JsonValue::unsigned(1)),
        ]), None);
        ok(&reply);
        let data = reply.envelope.data();
        let JsonValue::Array(rows) = &data["entries"] else { panic!("missing diff entries"); };
        assert_eq!(rows.len(), usize::from(visible));
        assert_eq!(data["complete"], JsonValue::Bool(true));
        assert_eq!(data["next_cursor"], JsonValue::Null);
        assert_eq!(data["seen_delta_count"], JsonValue::unsigned(usize::from(visible) as u64));
        if visible {
            assert_eq!(rows[0].get("subject"), Some(&JsonValue::string(id)));
        } else {
            assert!(data["counts"].get(kind).is_none());
        }
    }
}

#[test]
fn revoked_cer_text_or_series_field_hides_old_screen_packet_and_explanations_even_with_damaged_archives() {
    for revoke_text in [true, false] {
        let csv_bytes = csv(None, None, false);
        let source = sha(&csv_bytes);
        let (rig, input, anchor) = setup_cer(vec![csv_bytes], true);
        let mut rig = deploy(rig, &input);
        let computed = call(&mut rig, "ratebase.screen", args(&anchor), None); ok(&computed);
        let (mut rig, archives) = archive(rig, &input, &anchor, &computed);
        for reply in archived_reads(&mut rig, &anchor, &archives) { ok(&reply); }
        assert_diff_visibility(&mut rig, &anchor, &archives, true);
        let previous_credential = rig.credential.clone();
        let mut revoked = 0usize;
        for grant in &mut rig.fixture.current_rights {
            if grant.source.source.as_bytes() == source.as_bytes() {
                revoked += usize::from(if revoke_text { grant.forms.remove(&DisclosureForm::FreeText) }
                    else { grant.fields.remove(&id("cer.gas.series")) });
            }
        }
        assert!(revoked > 0, "actual selected CER source right must be revoked");
        rig.fixture.refresh_disclosure(rig.fixture.disclosure.epoch() + 1);
        let mut rig = deploy(rig, &input);
        assert!(rig.node.sessions().authenticate(&previous_credential, 501, "fplined").is_err());
        let heads = rig.node.ledger().all_heads(); let roots = rig.node.cas().published_roots().clone();
        hidden(&call(&mut rig, "ratebase.screen", args(&anchor), None));
        let unreadable = call(&mut rig, "survey.coverage.show", coverage_args(&anchor), None);
        refused(&unreadable, 270);
        let declined = ask_coverage(&mut rig, coverage_args(&anchor));
        refused(&declined, 270);
        let nested = array(&declined.envelope.data()["steps"])[0].get("envelope").unwrap().get("data").unwrap();
        for field in ["provenance", "source_slots", "coverage", "qualified", "declaration_digest"] {
            assert!(!unreadable.envelope.data().contains_key(field));
            assert!(nested.get(field).is_none());
        }
        assert_diff_visibility(&mut rig, &anchor, &archives, false);
        let before_damage = archived_reads(&mut rig, &anchor, &archives);
        for reply in &before_damage { hidden(reply); }

        let mut original_chunks = BTreeMap::new();
        for root in [archives.screen_root, archives.packet_root] {
            let (manifest, _) = rig.node.cas().get_verified(root).unwrap();
            let path = rig.node.cas().chunk_path(manifest.chunks[0].digest);
            original_chunks.entry(path.clone()).or_insert_with(|| fs::read(path).unwrap());
        }
        for (path, original) in &original_chunks {
            let mut damaged = original.clone(); damaged[0] ^= 1; fs::write(path, damaged).unwrap();
        }
        assert!(rig.node.cas().get_verified(archives.screen_root).is_err());
        assert!(rig.node.cas().get_verified(archives.packet_root).is_err());
        assert_diff_visibility(&mut rig, &anchor, &archives, false);
        let after_damage = archived_reads(&mut rig, &anchor, &archives);
        for (before, after) in before_damage.iter().zip(&after_damage) {
            hidden(after); assert_eq!(after.exit, before.exit);
            assert_eq!(after.envelope.refusal().map(|refusal| refusal.code()), before.envelope.refusal().map(|refusal| refusal.code()));
            assert_eq!(after.envelope.data(), before.envelope.data());
        }
        // Restore the fixture's exact bytes before exercising the durable
        // deployment restart; no source right is restored by this repair.
        for (path, original) in original_chunks { fs::write(path, original).unwrap(); }
        assert_eq!(rig.node.ledger().all_heads(), heads); assert_eq!(rig.node.cas().published_roots(), &roots);
        let mut rig = deploy(rig, &input);
        for reply in archived_reads(&mut rig, &anchor, &archives) { hidden(&reply); }
        assert_eq!(rig.node.ledger().all_heads(), heads); assert_eq!(rig.node.cas().published_roots(), &roots);
    }
}


#[test]
fn decision_panel_refuses_stale_publication_and_substituted_latency_without_writing() {
    let normal = cer_catalog();
    let fast = normal.replace("expected_seconds = 86400, tolerance_seconds = 3600",
        "expected_seconds = 1, tolerance_seconds = 1");
    let (rig, input, anchor) = setup_cer_with_catalog(vec![csv(None, None, false)], true, &fast);
    let stale = decision_input(input.clone(), &fast);
    let substituted = decision_input(input, &normal);
    assert_eq!(rig.compute(&substituted, &anchor).unwrap_err().refusal_code(), Some(247));
    let mut rig = deploy(rig, &stale);
    let heads = rig.node.ledger().all_heads();
    let roots = rig.node.cas().published_roots().clone();
    refused(&call(&mut rig, "ratebase.screen", args(&anchor), None), 241);
    refused(&call(&mut rig, "survey.coverage.show", coverage_args(&anchor), None), 241);
    assert_eq!(rig.node.ledger().all_heads(), heads);
    assert_eq!(rig.node.cas().published_roots(), &roots);
}


#[test]
fn later_catalog_fence_changes_new_cut_and_preserves_the_earlier_screen() {
    let normal = cer_catalog();
    let revised = normal.replace("epoch = 1", "epoch = 2")
        .replace("expected_seconds = 86400, tolerance_seconds = 3600",
            "expected_seconds = 1, tolerance_seconds = 1");
    let (mut rig, input, before) = setup_cer(vec![csv(None, None, false)], true);
    let old = decision_input(input.clone(), &normal);
    let new = decision_input(input, &revised);
    let mut successor = Fixture::from_text(revised, source_common::ROBOTS);
    successor.spec.epoch = rig.fixture.spec.epoch + 1;
    rig.time(1600);
    let principal = id("reader");
    let context = rig.fixture.context();
    rig.node.with_governed_capture(principal, config(), at(0), |store| {
        store.record_policy_fence(&successor.catalog, &successor.policy(), &context, evidence(1600))
    }).unwrap();
    let anchor = call(&mut rig, "anchor.show", Args::new(), None);
    ok(&anchor);
    let after = anchor.envelope.anchor().unwrap();
    assert_ne!(after, before);
    assert!(matches!(rig.compute(&old, &before).unwrap(), Projected::Visible(_)));
    assert_eq!(rig.compute(&new, &before).unwrap_err().refusal_code(), Some(247));
    assert_eq!(rig.compute(&old, after).unwrap_err().refusal_code(), Some(247));
    assert_eq!(rig.compute(&new, after).unwrap_err().refusal_code(), Some(241));
}


#[test]
fn unrelated_private_capture_and_corrupt_event_cas_do_not_change_the_decision_evidence() {
    let (mut rig, input, _) = setup_cer(vec![csv(None, None, false)], true);
    let input = decision_input(input, &cer_catalog());
    let private = b"Synthetic unrelated restricted response";
    let private_digest = hash(private);
    for grant in &mut rig.fixture.current_rights { grant.byte_objects.insert(private_digest); }
    for permission in &mut rig.fixture.spec.permissions { permission.rights.byte_objects.insert(private_digest); }
    rig.fixture.spec.epoch += 1;
    rig.fixture.refresh_disclosure(rig.fixture.disclosure.epoch() + 1);
    let hidden = rig.capture(private, 1600);
    for grant in &mut rig.fixture.current_rights { grant.byte_objects.remove(&private_digest); }
    rig.fixture.refresh_disclosure(rig.fixture.disclosure.epoch() + 1);
    rig.time(1610);

    // Demonstrate actual denial of this exact body under the reader's current rights.
    let fixture = &rig.fixture;
    let request = fixture.request().replay_open().unwrap();
    let mut usage = fixture.usage.clone(); usage.form = DisclosureForm::Artifact;
    usage.sources.retain(|source, _| request.manifest().sources().contains(source));
    let context = ViewContext { viewer: &fixture.viewer, policy: &fixture.disclosure, usage: &usage };
    let denied = rig.node.with_governed_capture(id("reader"), config(), at(0), |store| {
        store.read_raw(hidden.raw.as_ref().unwrap(), &request,
            &fixture.catalog, &fixture.policy(), &context)
    });
    assert!(matches!(denied,
        Err(fpline_service::harvest_store::CaptureError::Claim(ClaimError::Refused(ref refusal)))
            if refusal.code == RefusalCode::GrantConditionsExceeded));
    let head = call(&mut rig, "anchor.show", Args::new(), None);
    ok(&head);
    let anchor = head.envelope.anchor().unwrap().to_owned();
    let carrier = rig.node.ledger().batches_for(ContextId::CellSrc).iter()
        .find(|batch| batch.seq == hidden.committed.seq).unwrap();
    let private_event = carrier.deltas.iter().find(|delta| delta.kind == "harvest.store.event")
        .unwrap().cas_root.unwrap();
    let mut rig = deploy(rig, &input);
    let before = call(&mut rig, "ratebase.screen", args(&anchor), None);
    ok(&before);
    let refs = array(&before.envelope.data()["evidence_refs"]);
    assert!(refs.iter().all(|row| row.get("digest") != Some(&JsonValue::string(hidden.committed.digest.to_hex()))));
    let roots = [private_event, hidden.raw.as_ref().unwrap().cas_root];
    for root in roots {
        std::fs::write(rig.node.cas().root_path(root), b"damaged unrelated private object").unwrap();
        assert!(rig.node.cas().get_verified(root).is_err());
    }
    let after = call(&mut rig, "ratebase.screen", args(&anchor), None);
    ok(&after);
    assert_eq!(after.envelope.data(), before.envelope.data());
}
