//! Synthetic sources exercise the real decoder, admission, policy, replay
//! and service dispatch. They do not qualify any historical pipeline.
use super::*;
use fpline_coupon::testlog::{ValidationContext, hash_binary_file, validate_log_bytes};
use std::process::Command;

pub(super) const TERMS: [(&str, &str, &str, &str); 3] = [
    ("fuel_used", "fuel", "Fuel", "20"),
    ("retained_fuel", "rf", "ReceivedFuel", "13"),
    ("retained_lauf", "rl", "ReceivedLauf", "6"),
];

pub(super) fn mapping() -> JsonValue {
    object(TERMS.map(|(id, line, concept, _)| {
        (id, object([("line", text(line)), ("concept", q(concept))]))
    }))
}

fn prepare(case: Case, lost: Option<&str>, omit: Option<&str>, nil: bool, map: JsonValue) -> Panel {
    let rows: Vec<_> = TERMS
        .into_iter()
        .filter(|(_, line, _, _)| Some(*line) != lost)
        .map(|(_, line, concept, amount)| (line, concept, "annual", None, "520", amount))
        .collect();
    setup_with_supplement(case, &rows, Some(map), omit, nil, "synthetic_replay").deploy(true)
}

pub(super) fn show(panel: &mut Panel, period: &str, old: bool) -> ServiceReply {
    let anchor = if old {
        &panel.old_anchor
    } else {
        &panel.anchor
    };
    call(
        &mut panel.rig,
        "prover.fuel.show",
        Args::from([
            ("system".into(), text("C001060")),
            ("period".into(), text(period)),
            ("as_of".into(), text(anchor)),
            ("allow_older_cut".into(), JsonValue::Bool(true)),
        ]),
        None,
    )
}

fn amount(value: &str) -> JsonValue {
    object([("numerator", text(value)), ("denominator", text("1"))])
}

fn only(reply: &ServiceReply) -> &JsonValue {
    ok(reply);
    let rows = array(&reply.envelope.data()["rows"]);
    assert_eq!(rows.len(), 1);
    &rows[0]
}

#[test]
fn preflight_does_not_unblind_the_study_even_for_a_complete_panel() {
    let rows =
        TERMS.map(|(_, line, concept, amount)| (line, concept, "annual", None, "520", amount));
    let mut panel = setup_with_supplement(
        Case::Complete,
        &rows,
        Some(mapping()),
        None,
        false,
        "filing_preflight",
    )
    .deploy(true);
    let first = show(&mut panel, "2025", false);
    let a = only(&first).get("annual").unwrap();
    assert_eq!(a.get("actual"), Some(&amount("17")));
    assert_eq!(a.get("filed_difference"), Some(&JsonValue::Null));
    assert_eq!(a.get("filed_retained"), Some(&JsonValue::Null));
    for term in ["retained_lauf", "retained_fuel"] {
        assert_eq!(
            a.get(term),
            Some(&object([("state", text("withheld_pending_panel_freeze"))]))
        );
    }
    assert_eq!(first.envelope.data()["annual_exceptions"], JsonValue::Null);
    assert_eq!(
        first.envelope.data()["fuel_scope"],
        text("filing_preflight")
    );
    assert_eq!(
        first.envelope.data()["coverage"].get("any_complete_fuel_comparison"),
        Some(&JsonValue::Null)
    );
}

#[test]
fn annual_and_monthly_rebuild_from_the_same_guarded_cut() {
    let mut panel = prepare(Case::Complete, None, None, false, mapping());
    let heads = panel.rig.node.ledger().all_heads();
    let roots = panel.rig.node.cas().published_roots().clone();
    let first = show(&mut panel, "2025", false);
    let row = only(&first);
    assert!(first.human.contains("fuel used 20 Dth"));
    assert!(first.human.contains("signed LAUF -3 Dth"));
    assert!(first.human.contains("total 17 Dth"));
    let annual = row.get("annual").unwrap();
    assert_eq!(row.get("actual"), Some(&amount("17")));
    assert_eq!(row.get("retained"), Some(&JsonValue::Null));
    assert_eq!(annual.get("filed_retained"), Some(&amount("19")));
    assert_eq!(annual.get("filed_difference"), Some(&amount("2")));
    let mut facts = BTreeSet::new();
    for (key, line, concept, expected) in TERMS {
        let term = annual.get(key).unwrap();
        assert_eq!(term.get("state"), Some(&text("reported")));
        assert_eq!(term.get("dth"), Some(&amount(expected)));
        assert_eq!(term.get("unit"), Some(&text("Dth")));
        assert_eq!(term.get("concept"), Some(&q(concept)));
        assert_eq!(term.get("context"), Some(&text("annual-system")));
        assert_eq!(term.get("address").unwrap().get("line"), Some(&text(line)));
        let point = term.get("coordinate").unwrap();
        assert_eq!(
            point.get("document_sha256"),
            row.get("source").unwrap().get("source_sha256")
        );
        assert_eq!(array(point.get("byte_range").unwrap()).len(), 2);
        let id = term.get("fact_id").unwrap().as_str().unwrap();
        assert!(id.starts_with("ff_") && facts.insert(id));
    }
    assert_eq!(
        first.envelope.data()["full_census_conforms"],
        JsonValue::Bool(false)
    );
    assert_eq!(array(&first.envelope.data()["annual_exceptions"]).len(), 1);
    let month = show(&mut panel, "2025-02", false);
    assert!(month.human.contains("No monthly basis for 2025-02"));
    assert_eq!(only(&month).get("annual"), Some(annual));
    assert_eq!(only(&month).get("actual"), Some(&JsonValue::Null));
    assert_eq!(
        only(&month).get("basis_status"),
        Some(&text("missing_basis"))
    );
    withheld(&show(&mut panel, "2025", true));
    let mut panel = panel.deploy(true);
    let replay = show(&mut panel, "2025", false);
    ok(&replay);
    assert_eq!(
        json::encode_object(first.envelope.data()).unwrap(),
        json::encode_object(replay.envelope.data()).unwrap()
    );
    assert_eq!(panel.rig.node.ledger().all_heads(), heads);
    assert_eq!(panel.rig.node.cas().published_roots(), &roots);
    let mut partial = prepare(Case::Complete, Some("rl"), None, false, mapping());
    let absent = show(&mut partial, "2025", false);
    let short = only(&absent).get("annual").unwrap();
    assert_eq!(
        short.get("retained_lauf").unwrap().get("state"),
        Some(&text("absent"))
    );
    assert_eq!(short.get("filed_retained"), Some(&JsonValue::Null));
    assert_eq!(
        short.get("retained_fuel").unwrap().get("dth"),
        Some(&amount("13"))
    );
    let (reviewed, reopened) = super::manifest::reviewed_frames();
    let inputs = object([
        ("reviewed", reviewed),
        ("reviewed_reopen", reopened),
        ("annual", JsonValue::Object(first.envelope.data().clone())),
        ("month", JsonValue::Object(month.envelope.data().clone())),
        ("replay", JsonValue::Object(replay.envelope.data().clone())),
        ("absent", JsonValue::Object(absent.envelope.data().clone())),
    ]);
    evaluate(&panel.rig.dir, &inputs);
}

fn evaluate(dir: &Path, inputs: &JsonValue) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap();
    let daemon = Path::new(env!("CARGO_BIN_EXE_fplined"));
    let replies = dir.join("fuel-replies.json");
    let log = dir.join("fuel.ndjson");
    fs::write(&replies, json::encode(inputs).unwrap()).unwrap();
    let output = Command::new("bash")
        .arg(root.join("tests/e2e/bd121_fuel_retention_ledger.sh"))
        .env("FPLINED_BIN", daemon)
        .env("FPLINE_FUEL_REPLAY", &replies)
        .env("FPLINE_TESTLOG_OUT", &log)
        .output()
        .unwrap();
    let raw = fs::read(&log).unwrap();
    let mut cas = fpline_object::CasStore::open(dir.join("fuel-evidence")).unwrap();
    let (manifest, _) = cas.put_bytes(&raw).unwrap();
    assert_eq!(cas.get_verified(manifest.root).unwrap().1, raw);
    let mut ctx = ValidationContext::default();
    ctx.expected_bin_digests
        .insert("fplined".into(), hash_binary_file(daemon).unwrap());
    ctx.expected_inputs
        .insert("fixtures".into(), hash_binary_file(&replies).unwrap());
    let checked = validate_log_bytes(&raw, &mut ctx);
    assert!(checked.valid, "{:?}", checked.failures);
    assert!(
        output.status.success(),
        "{log:?} {}",
        String::from_utf8_lossy(&output.stderr)
    );
    eprintln!(
        "BD-121 retained testlog {} at {}",
        manifest.root,
        log.display()
    );
}

#[test]
fn missing_admission_or_oracle_disagreement_withholds_the_entire_panel() {
    for (case, omit) in [
        (Case::Complete, Some("rf")),
        (Case::ChangedOracle, None),
        (Case::HiddenLauf, None),
    ] {
        let mut panel = prepare(case, None, omit, false, mapping());
        let reply = show(&mut panel, "2025", false);
        withheld(&reply);
        assert!(!reply.envelope.data().contains_key("coverage"));
        assert!(!reply.envelope.data().contains_key("annual_exceptions"));
    }
    let mut panel = prepare(Case::Complete, None, None, false, mapping());
    let mut revoked = false;
    for grant in &mut panel.rig.fixture.current_rights {
        if grant.source.source.to_hex() == panel.oracle {
            revoked |= grant.forms.remove(&DisclosureForm::FreeText);
        }
    }
    assert!(revoked);
    panel
        .rig
        .fixture
        .refresh_disclosure(panel.rig.fixture.disclosure.epoch() + 1);
    let mut panel = panel.deploy(true);
    withheld(&show(&mut panel, "2025", false));
}

#[test]
fn omitted_map_nil_and_absent_lauf_have_distinct_states() {
    let mut old = setup_panel(Case::Complete).deploy(true);
    let legacy = show(&mut old, "2025", false);
    let annual = only(&legacy).get("annual").unwrap();
    assert_eq!(
        annual.get("fuel_used").unwrap().get("state"),
        Some(&text("unmapped"))
    );
    assert_eq!(annual.get("lu").unwrap().get("dth"), Some(&amount("-3")));
    let mut panel = prepare(Case::Complete, None, None, true, mapping());
    let nil = show(&mut panel, "2025", false);
    let used = only(&nil).get("annual").unwrap().get("fuel_used").unwrap();
    assert_eq!(used.get("state"), Some(&text("nil")));
    assert!(
        used.get("fact_id")
            .unwrap()
            .as_str()
            .unwrap()
            .starts_with("ff_")
    );
    let mut panel = prepare(Case::RawAbsentLauf, None, None, false, mapping());
    let missing = show(&mut panel, "2025", false);
    let annual = only(&missing).get("annual").unwrap();
    assert_eq!(
        annual.get("lu").unwrap().get("state"),
        Some(&text("absent"))
    );
    assert_eq!(annual.get("actual"), Some(&JsonValue::Null));
    assert_eq!(annual.get("filed_difference"), Some(&JsonValue::Null));
}

#[test]
fn mapping_collisions_and_injected_values_never_override_evidence() {
    for (field, bad) in [
        ("line", text("32")),
        ("concept", q("Fuel")),
        ("concept", q("Other")),
    ] {
        let JsonValue::Object(mut map) = mapping() else {
            unreachable!()
        };
        let JsonValue::Object(entry) = map.get_mut("retained_fuel").unwrap() else {
            unreachable!()
        };
        entry.insert(field.into(), bad);
        let mut panel = prepare(Case::Complete, None, None, false, JsonValue::Object(map));
        withheld(&show(&mut panel, "2025", false));
    }
    let mut panel = prepare(Case::Complete, None, None, false, mapping());
    for period in ["2025-00", "2025-13", "2025-1", "2025-01-02", "02025"] {
        refused(&show(&mut panel, period, false), 201);
    }
    for field in ["actual", "lu", "tariff_basis", "rate_ref"] {
        let reply = call(
            &mut panel.rig,
            "prover.fuel.show",
            Args::from([
                ("system".into(), text("C001060")),
                ("period".into(), text("2025")),
                (field.into(), number(1)),
            ]),
            None,
        );
        refused(&reply, 201);
    }
}
