//! Source-backed Page 520 census over a real captured Form 2 and a separately
//! captured one-row regression oracle. This small panel cannot qualify KA-RB-04.
#![cfg(unix)]
#[path = "page520/releases.rs"]
mod releases;
#[path = "page520/capture.rs"]
mod capture;
use super::*;
use fpline_service::{census_capture::Page520KnownAnswer, filing_config_io::load_filing_deployment};
use fpline_units::BasisDefinition;
use std::{fs, io::Write, os::unix::fs::OpenOptionsExt};

#[path = "../filing_config_common/mod.rs"]
mod owner;
use owner::{object, text};

const LINES: [(&str, &str, &str); 4] = [
    ("16", "Receipts", "97"), ("30", "Deliveries", "100"),
    ("32", "Lauf", "-3"), ("34", "FiledTotal", "97"),
];
const ROLE: &str = "urn:synthetic:page520:arithmetic";
const TOL: &[u8] = br#"{"absolute":1,"relative_ppm":1,"relative_to":"receipts_16","schema":"fpline.page520.tolerance/1","unit":"Dth"}"#;
const CUT: i64 = 45;

fn number(n: i64) -> JsonValue { JsonValue::Number(n.to_string()) }

fn q(local: &str) -> JsonValue { JsonValue::Array(vec![text(NS), text(local)]) }

fn member() -> JsonValue { object([("explicit", q("Main"))]) }

fn basis() -> JsonValue {
    let basis = energy_basis();
    let BasisDefinition::Energy { joules_per_btu, .. } = basis.definition() else { panic!("Dth basis"); };
    object([("id", text(basis.id().as_str())), ("unit", text("Dth")), ("btu", text("it")),
        ("joules_per_btu", object([("numerator", text(joules_per_btu.numerator())), ("denominator", text(joules_per_btu.denominator()))])),
        ("source", object([("reference", text(basis.source().reference())), ("digest", text(basis.source().digest()))])),
    ])
}

fn href(name: &str) -> String { format!("fuel.xsd#synthetic_{name}") }

fn linkbase() -> String {
    let locators: String = LINES.iter().map(|(line,name,_)|
        format!(r#"<link:loc xlink:type="locator" xlink:label="l{line}" xlink:href="{}"/>"#, href(name))).collect();
    let arcs: String = ["30", "32"].into_iter().map(|line| format!(
        r#"<link:calculationArc xlink:type="arc" xlink:arcrole="http://www.xbrl.org/2003/arcrole/summation-item" xlink:from="l34" xlink:to="l{line}" weight="1"/>"#
    )).collect();
    format!(r#"<link:linkbase xmlns:link="http://www.xbrl.org/2003/linkbase" xmlns:xlink="http://www.w3.org/1999/xlink"><link:calculationLink xlink:type="extended" xlink:role="{ROLE}">{locators}{arcs}</link:calculationLink></link:linkbase>"#)
}

fn identity(filing: &Filing) -> Args {
    BTreeMap::from([
        ("cid".into(), text("C001060")), ("year".into(), number(2025)), ("system".into(), member()),
        ("filing_id".into(), text("synthetic-fuel-4")), ("source_sha256".into(), text(sha(filing.xml.as_bytes()).to_hex())),
        ("published_unix_secs".into(), number(at(filing.published).unix_seconds())),
    ])
}

#[derive(Clone, Copy)]
enum Case {
    Complete, ChangedOracle, MissingLauf, HiddenLauf, RawAbsentLauf, SwappedFacts,
    Retention, RetentionAbsent, RetentionConcealed, RetentionSwapped,
    RetentionMissingFuel, RetentionMissingLauf, RetentionMissingDeliveries,
    E104(Option<&'static str>),
}

const EXTRAS: [(&str, &str, &str); 3] = [
    ("fuel_used", "25", "FuelUsed"),
    ("retained_fuel", "2", "RetainedFuel"),
    ("retained_lauf", "3", "RetainedLauf"),
];

struct Panel {
    rig: Rig, handles: JsonValue, old_anchor: String, anchor: String, oracle: String,
    oracle_root: Digest, fact_ids: [Option<String>; 4],
}

fn setup_panel(case: Case) -> Panel {
    let raw_absent = matches!(case, Case::RawAbsentLauf | Case::RetentionMissingLauf);
    let delivery_absent = matches!(case, Case::RetentionMissingDeliveries);
    let mut source_rows: Vec<_> = LINES.into_iter().map(|(line,name,amount)| {
        // An unrelated quarterly occurrence must not make an absent annual line present.
        let (period, amount) = if (line == "32" && raw_absent) || (line == "30" && delivery_absent) {
            ("q4", "17")
        } else { ("annual", amount) };
        (line, name, period, None, "520", amount)
    }).collect();
    let retention = matches!(case, Case::Retention | Case::RetentionAbsent | Case::RetentionConcealed
        | Case::RetentionSwapped | Case::RetentionMissingFuel | Case::RetentionMissingLauf
        | Case::RetentionMissingDeliveries | Case::E104(_));
    let cut = if retention { 48 } else { CUT };
    let mut names = LINES.map(|(_,name,_)| name).to_vec();
    if retention {
        for ((_, slot, name), amount) in EXTRAS.into_iter().zip(["20", "21", "2"]) {
            let period = if (slot == "3" && matches!(case, Case::RetentionAbsent))
                || (slot == "25" && matches!(case, Case::RetentionMissingFuel)) { "q4" } else { "annual" };
            names.push(name);
            source_rows.push((slot, name, period, None, "520", amount));
        }
    }
    let filing = if matches!(case, Case::E104(_)) {
        let release = FilingRelease { ns: NS, entry: ENTRY, year: 2025, filing_id: id("synthetic-fuel-4"), published: 5 };
        Filing::from_release_for_cid("C000626", release, None, false, &names, &source_rows)
    } else {
        Filing::from_rows(None, false, &names, &source_rows)
    };
    let mut rig = Rig::new(std::slice::from_ref(&filing));
    let absent = match case {
        Case::MissingLauf | Case::HiddenLauf => Some("32"),
        Case::RetentionConcealed => Some("3"),
        _ => None,
    };
    let (_, old_anchor) = rig.admit(&filing, 10, absent, None);
    let fact_ids = LINES.map(|(line,_,_)| {
        if (line == "32" && raw_absent) || (line == "30" && delivery_absent) { None }
        else { Some(filing.facts[line].fact().id().as_str().to_owned()) }
    });
    let mut binding = fact_ids.clone().map(|id| id.map_or(JsonValue::Null, text));
    if matches!(case, Case::HiddenLauf) { binding[2] = JsonValue::Null; }
    if matches!(case, Case::SwappedFacts) { binding.swap(0, 1); }
    let view = visible(filing.facts["16"].fact().project(&rig.fixture.context()).unwrap()).unwrap();
    let mut subject = identity(&filing);
    if matches!(case, Case::E104(_)) { subject.insert("cid".into(), text("C000626")); }
    let mut row = subject.clone();
    row.insert("lines".into(), JsonValue::Array(binding.to_vec()));
    if retention {
        let mut extra_ids = EXTRAS.map(|(_, slot, _)| text(filing.facts[slot].fact().id().as_str()));
        if matches!(case, Case::RetentionConcealed | Case::RetentionAbsent) { extra_ids[2] = JsonValue::Null; }
        if matches!(case, Case::RetentionMissingFuel) { extra_ids[0] = JsonValue::Null; }
        if matches!(case, Case::RetentionSwapped) { extra_ids.swap(0, 1); }
        let [used, fuel, lauf] = extra_ids;
        row.insert("release".into(), text("annual"));
        row.insert("retention".into(), object([("fuel_used", used), ("retained_fuel", fuel), ("retained_lauf", lauf)]));
    }
    let mut manifest = object([
        ("schema", text("fpline.page520.snapshot/1")), ("cut_unix_secs", number(at(cut).unix_seconds())),
        ("minutes_east_of_utc", number(0)), ("basis", basis()),
        ("extraction", object([("parser", text(view.extraction().parser.as_str())), ("parser_version", text(view.extraction().parser_version.as_str()))])),
        ("system_axis", q("SystemAxis")), ("members", JsonValue::Array(vec![object([("raw", member()), ("canonical", member())])])),
        ("totals", JsonValue::Array(vec![])), ("concepts", object(LINES.map(|(line,name,_)| (line,q(name))))),
        ("calculation_role", text(ROLE)), ("locators", object(LINES.map(|(line,name,_)| (line,text(href(name)))))),
        ("roster", JsonValue::Array(vec![JsonValue::Object(row)])),
    ]);
    if retention {
        let release = object([
            ("id", text("annual")), ("schema_ref", text(ENTRY)), ("system_axis", q("SystemAxis")),
            ("members", JsonValue::Array(vec![object([("raw", member()), ("canonical", member())])])),
            ("concepts", object(LINES.map(|(line,name,_)| (line,q(name))))),
            ("retention", object(EXTRAS.map(|(role, line, name)|
                (role, object([("line", text(line)), ("concept", q(name))]))))),
        ]);
        owner::map(&mut manifest).insert("schema".into(), text("fpline.page520.snapshot/3"));
        owner::map(&mut manifest).insert("releases".into(), JsonValue::Array(vec![release]));
    }
    let snapshot = json::encode(&manifest).unwrap();
    let links = linkbase().into_bytes();
    // Expected row flags are fixed independently of the computation under test.
    let mut expected = subject.clone();
    expected.extend([
        ("receipts_state".into(), text("positive")),
        ("presence".into(), JsonValue::Array([!delivery_absent, !raw_absent, true].map(JsonValue::Bool).to_vec())),
        ("filed_arithmetic".into(), if raw_absent || delivery_absent { JsonValue::Null } else { JsonValue::Bool(true) }),
        ("complete_receipts".into(), if raw_absent || delivery_absent { JsonValue::Null } else { JsonValue::Bool(!matches!(case, Case::ChangedOracle)) }),
        ("zero_fill_receipts".into(), JsonValue::Bool(!raw_absent && !delivery_absent)),
    ]);
    let mut oracle = object([
        ("schema", text("fpline.page520.oracle/1")), ("snapshot_sha256", text(sha(&snapshot).to_hex())),
        ("linkbase_sha256", text(sha(&links).to_hex())), ("tolerance_sha256", text(sha(TOL).to_hex())),
        ("cut_unix_secs", number(at(cut).unix_seconds())), ("rows", JsonValue::Array(vec![JsonValue::Object(expected)])),
    ]);
    if let Case::E104(Some(residual)) = case {
        for (name, line) in [("fuel_used", "25"), ("lauf_32", "32"), ("retained_fuel", "2")] {
            subject.insert(name.into(), text(filing.facts[line].fact().id().as_str()));
        }
        subject.insert("expected_dth".into(), text(residual));
        owner::map(&mut oracle).insert("schema".into(), text("fpline.page520.oracle/2"));
        owner::map(&mut oracle).insert("e104".into(), object([
            ("unit", text("Dth")), ("cases", JsonValue::Array(vec![JsonValue::Object(subject)])),
        ]));
    }
    let oracle = json::encode(&oracle).unwrap();
    capture_panel(rig, old_anchor, fact_ids, &snapshot, &links, &oracle, 50)
}

fn capture_panel(mut rig: Rig, old_anchor: String, fact_ids: [Option<String>; 4],
    snapshot: &[u8], links: &[u8], oracle: &[u8], start: i64) -> Panel {
    let docs = [snapshot, links, TOL, oracle];
    let digests = docs.map(hash);
    for right in &mut rig.fixture.current_rights { right.byte_objects.extend(digests); }
    for grant in &mut rig.fixture.spec.permissions { grant.rights.byte_objects.extend(digests); }
    rig.fixture.spec.epoch += 1;
    rig.fixture.refresh_disclosure(rig.fixture.disclosure.epoch() + 1);
    rig.time(start - 1);
    rig.fixture.usage.form = DisclosureForm::Artifact;
    let fixture = &rig.fixture;
    rig.node.with_governed_capture(id("reader"), config(), at(0), |store|
        store.record_policy_fence(&fixture.catalog, &fixture.policy(), &fixture.context(), evidence(start - 1))).unwrap();
    let receipts: Vec<_> = docs.iter().enumerate().map(|(index, bytes)| rig.capture(bytes, start + index as i64 * 10)).collect();
    let materials = rig.material(&receipts.iter().collect::<Vec<_>>(), start + 40);
    let input = Page520KnownAnswer::from_captured(rig.scope.clone(), &materials[0], &materials[1], &materials[2], &materials[3]).unwrap();
    let handles = input.capture_handles().unwrap();
    let oracle_root = receipts[3].raw.as_ref().unwrap().cas_root;
    let served = call(&mut rig, "doctor.run", Args::new(), None); ok(&served);
    let anchor = served.envelope.anchor().unwrap().to_owned();
    Panel { rig, handles, old_anchor, anchor, oracle: sha(oracle).to_hex(), oracle_root, fact_ids }
}

impl Panel {
    fn deploy(mut self, enabled: bool) -> Self {
        let rig = &self.rig;
        let mut config = owner::bundle(&world(), rig.fixture.disclosure.epoch(), &Label::public(),
            &rig.fixture.entitlements, &rig.fixture.current_rights, &rig.scope, &rig.fixture.usage);
        let fields = owner::map(&mut config);
        fields.insert("schema".into(), text("fpline.filing-deployment/6"));
        for name in ["return_mappings","cross_schedule_inputs","keystone_inputs","pct_inputs"] {
            fields.insert(name.into(), JsonValue::Array(vec![]));
        }
        let entries = if enabled { vec![object([("reader", text("reader")), ("captures", self.handles.clone())])] } else { vec![] };
        fields.insert("page520_panels".into(), JsonValue::Array(entries));
        let path = rig.dir.join("page520-owner.json");
        {
            let mut file = fs::OpenOptions::new().create(true).write(true).truncate(true).mode(0o600).open(&path).unwrap();
            file.write_all(&json::encode(&config).unwrap()).unwrap(); file.sync_all().unwrap();
        }
        let Rig { dir, node, fixture, plan, scope, clock, .. } = self.rig;
        drop(node);
        let mut node = ServiceNode::open_with_clock(ProcessRole::Daemon, &dir, world(), [72;32], None, Box::new(clock.clone())).unwrap();
        node.install_filing_deployment(load_filing_deployment(&path).unwrap()).unwrap();
        let credential = node.sessions_mut().issue("reader", [ServiceRoleCap::PublicRead, ServiceRoleCap::OperatorRead].into_iter().collect(),
            CallerSurface::Service, "fplined", 501);
        self.rig = Rig { dir, node, fixture, plan, scope, clock, credential };
        self
    }

    fn run(&mut self, screen: bool, older: bool, oracle: Option<String>) -> ServiceReply {
        let (verb, field, value) = if screen { ("ratebase.screen","recipe","census") }
            else { ("ratebase.known_answer","ka_id","KA-RB-04") };
        let mut args = Args::from([(field.into(), text(value)),
            ("as_of".into(), text(if older { &self.old_anchor } else { &self.anchor })),
            ("allow_older_cut".into(), JsonValue::Bool(true))]);
        if let Some(pin) = oracle { args.insert("oracle".into(), text(pin)); }
        call(&mut self.rig, verb, args, None)
    }
}

fn withheld(reply: &ServiceReply) {
    refused(reply, 270);
    for field in ["rows","filed_arithmetic","complete_receipts","zero_fill_receipts","changed","oracle_sha256"] {
        assert!(reply.envelope.data().get(field).is_none(), "withheld result exposed {field}");
    }
}

#[test]
fn e104_compares_the_pinned_filed_element_and_preserves_all_missing_slots() {
    // Filed retained fuel alone gives 21 - (20 + -3) = 4. The additional
    // retained LAUF of 2 belongs only to the broader gas ledger.
    for (expected, matched, missing, mismatched, arithmetic) in [
        (Some("4"), 1, 13, 0, "incomplete"),
        (Some("5"), 0, 13, 1, "mismatch"),
        (None, 0, 14, 0, "incomplete"),
    ] {
        let mut panel = setup_panel(Case::E104(expected)).deploy(true);
        let heads = panel.rig.node.ledger().all_heads();
        let mut args = Args::from([
            ("ka_id".into(), text("KA-MEAS-03")), ("as_of".into(), text(&panel.anchor)),
            ("oracle".into(), text(&panel.oracle)), ("allow_older_cut".into(), JsonValue::Bool(true)),
        ]);
        let answer = call(&mut panel.rig, "ratebase.known_answer", args.clone(), None);
        refused(&answer, 270);
        let data = answer.envelope.data();
        assert_eq!(data["verdict"], text("unqualified"));
        assert_eq!(data["arithmetic"], text(arithmetic));
        assert_eq!(data["oracle_sha256"], text(&panel.oracle));
        assert_eq!(data["matched"], number(matched));
        assert_eq!(data["missing"], number(missing));
        assert_eq!(data["mismatched"], number(mismatched));
        let cases = array(&data["cases"]);
        assert_eq!(cases.len(), 14);
        let row = cases.iter().find(|row| row.get("cid") == Some(&text("C000626"))
            && row.get("year") == Some(&number(2025))).unwrap();
        assert_eq!(row.get("observed_dth"), Some(&text("4")));
        assert_eq!(row.get("expected_dth"), Some(&expected.map_or(JsonValue::Null, text)));
        assert_eq!(row.get("within_bound"), Some(&JsonValue::Bool(true)));
        assert_eq!(data["excluded"].get("year"), Some(&number(2021)));
        assert_eq!(data["excluded"].get("retained_element"), Some(&text("retained_lauf")));
        args.insert("oracle".into(), text(sha(b"another E104 capture").to_hex()));
        let wrong = call(&mut panel.rig, "ratebase.known_answer", args, None);
        withheld(&wrong);
        for field in ["cases", "excluded", "matched", "missing", "mismatched"] {
            assert!(!wrong.envelope.data().contains_key(field));
        }
        assert_eq!(panel.rig.node.ledger().all_heads(), heads);
    }
}

#[test]
fn fuel_and_lauf_use_the_same_retained_filing_without_inventing_a_tariff() {
    let mut panel = setup_panel(Case::Retention).deploy(true);
    let heads = panel.rig.node.ledger().all_heads();
    let args = Args::from([("as_of".into(), text(&panel.anchor)), ("company_id".into(), text("C001060")),
        ("year".into(), number(2025))]);
    let reply = call(&mut panel.rig, "prover.fuel.show", args.clone(), None);
    ok(&reply);
    let data = reply.envelope.data();
    let row = &array(&data["rows"])[0];
    assert_eq!(row.get("negative_lauf"), Some(&JsonValue::Bool(true)));
    assert_eq!(row.get("tariff_basis"), Some(&text("unknown")));
    assert_eq!(row.get("unknown_cause"), Some(&text("missing_clause")));
    let derived = row.get("derived").unwrap();
    for (key, amount) in [("actual_dth", "17"), ("filed_retained_dth", "23"),
        ("filed_difference_dth", "6"), ("fuel_only_difference_dth", "4")] {
        assert_eq!(derived.get(key), Some(&object([("numerator", text(amount)), ("denominator", text("1"))])));
    }
    assert_eq!(derived.get("tracker_balance_dth"), Some(&JsonValue::Null));
    let locators = row.get("locators").unwrap();
    for (key, slot, _) in EXTRAS {
        let locator = locators.get(key).unwrap();
        assert_eq!(locator.get("line"), Some(&text(slot)));
        assert_eq!(locator.get("document_sha256"), row.get("source_sha256"));
        assert_eq!(locator.get("fact_id"), row.get("reported").unwrap().get(key).unwrap().get("fact_id"));
    }
    assert_eq!(array(&data["exceptions_in_page"]).len(), 1);
    let tally = &array(&data["annual_population"])[0];
    assert_eq!(tally.get("comparable"), Some(&number(1)));
    assert_eq!(tally.get("unknown_by_cause").unwrap().get("missing_clause"), Some(&number(1)));
    let mut question = args.clone();
    question.insert("question_id".into(), text("Q-RATES-09"));
    let answer = call(&mut panel.rig, "question.run", question, None);
    ok(&answer);
    let step = &array(&answer.envelope.data()["steps"])[0];
    assert_eq!(step.get("envelope").unwrap().get("data").unwrap().get("rows"), Some(&data["rows"]));
    let repeated = call(&mut panel.rig, "prover.fuel.show", args.clone(), None);
    assert_eq!(repeated.envelope.data(), data);
    assert_eq!(panel.rig.node.ledger().all_heads(), heads);
    for (key, value) in [("tariff", text("tracker")), ("row_offset", number(1)), ("limit", number(257))] {
        let mut bad = args.clone(); bad.insert(key.into(), value);
        refused(&call(&mut panel.rig, "prover.fuel.show", bad, None), 201);
    }
    let mut bad_pin = args;
    bad_pin.insert("snapshot_sha256".into(), text(sha(b"wrong panel").to_hex()));
    withheld(&call(&mut panel.rig, "prover.fuel.show", bad_pin, None));
    let census = panel.run(true, false, None); ok(&census);
    assert_eq!(census.envelope.data()["row_count"], number(1));
}

#[test]
fn genuine_absence_preserves_the_screen_but_hidden_or_swapped_operands_refuse() {
    for case in [Case::Complete, Case::RetentionAbsent, Case::RetentionConcealed, Case::RetentionSwapped] {
        let mut panel = setup_panel(case).deploy(true);
        let reply = call(&mut panel.rig, "prover.fuel.show", Args::from([("as_of".into(), text(&panel.anchor))]), None);
        if matches!(case, Case::RetentionConcealed | Case::RetentionSwapped) {
            withheld(&reply);
            continue;
        }
        ok(&reply);
        let row = &array(&reply.envelope.data()["rows"])[0];
        assert_eq!(row.get("negative_lauf"), Some(&JsonValue::Bool(true)));
        assert_eq!(row.get("retention_mapped"), Some(&JsonValue::Bool(matches!(case, Case::RetentionAbsent))));
        assert_eq!(row.get("reported").unwrap().get("retained_lauf"), Some(&JsonValue::Null));
        assert_eq!(row.get("derived").unwrap().get("filed_difference_dth"), Some(&JsonValue::Null));
    }
}

#[test]
fn captured_lines_and_independent_panel_replay_through_both_service_verbs() {
    let mut panel = setup_panel(Case::Complete).deploy(true);
    let heads = panel.rig.node.ledger().all_heads();
    let roots = panel.rig.node.cas().published_roots().clone();
    let measured = panel.run(true, false, None); ok(&measured);
    let data = measured.envelope.data();
    assert_eq!(data["oracle_sha256"], text(&panel.oracle));
    assert_eq!(data["conforms"], JsonValue::Bool(false));
    for name in ["filed_arithmetic","complete_receipts","zero_fill_receipts"] {
        assert_eq!(data[name].get("matched"), Some(&number(1)));
        assert_eq!(data[name].get("denominator"), Some(&number(1)));
    }
    assert!(array(&data["changed"]).is_empty());
    let rows = array(&data["rows"]);
    assert_eq!(rows.len(), 1);
    let lines = rows[0].get("lines").unwrap();
    for ((line, _, amount), expected_id) in LINES.into_iter().zip(&panel.fact_ids) {
        let value = lines.get(line).unwrap();
        assert_eq!(value.get("fact_id"), Some(&text(expected_id.as_ref().unwrap())));
        assert_eq!(value.get("dth"), Some(&object([("numerator",text(amount)), ("denominator",text("1"))])));
    }
    let pinned = panel.oracle.clone();
    let answer = panel.run(false, false, Some(pinned.clone()));
    refused(&answer, 270);
    assert_eq!(answer.envelope.data()["rows"], data["rows"]);
    assert_eq!(answer.envelope.data()["conforms"], JsonValue::Bool(false));
    let alias = call(&mut panel.rig, "ratebase.known_answer", Args::from([
        ("ka_id".into(), text("KA-MEAS-02")), ("as_of".into(), text(&panel.anchor)),
        ("oracle".into(), text(&pinned)), ("allow_older_cut".into(), JsonValue::Bool(true)),
    ]), None);
    refused(&alias, 270);
    assert_eq!(alias.envelope.data()["rows"], answer.envelope.data()["rows"]);
    let repeated = panel.run(false, false, Some(pinned.clone()));
    assert_eq!(repeated.envelope.data(), answer.envelope.data());
    assert_eq!(panel.rig.node.ledger().all_heads(), heads);
    assert_eq!(panel.rig.node.cas().published_roots(), &roots);
    let mut restarted = panel.deploy(true);
    let reopened = restarted.run(false, false, Some(pinned));
    refused(&reopened, 270);
    assert_eq!(reopened.envelope.data(), answer.envelope.data());
    assert_eq!(restarted.rig.node.ledger().all_heads(), heads);
}

#[test]
fn missing_capture_cut_wrong_panel_and_displaced_or_absent_facts_cannot_yield_counts() {
    let mut panel = setup_panel(Case::Complete).deploy(true);
    let mixed = call(&mut panel.rig, "ratebase.screen", Args::from([
        ("recipe".into(), text("census")), ("as_of".into(), text(&panel.anchor)),
        ("filings".into(), JsonValue::Array(vec![])),
    ]), None);
    assert_ne!(mixed.exit, ExitCode::Ok);
    assert!(mixed.envelope.data().get("rows").is_none());
    withheld(&panel.run(false, true, None));
    withheld(&panel.run(false, false, Some(sha(b"an unrelated oracle").to_hex())));
    for case in [Case::MissingLauf, Case::HiddenLauf, Case::SwappedFacts] {
        let mut panel = setup_panel(case).deploy(true);
        withheld(&panel.run(false, false, None));
    }
    let mut disabled = setup_panel(Case::Complete).deploy(false);
    withheld(&disabled.run(false, false, None));
    let mut other = setup_panel(Case::ChangedOracle).deploy(true);
    let changed = other.run(false, false, None);
    refused(&changed, 270);
    assert_eq!(array(&changed.envelope.data()["changed"]).len(), 1);
}

#[test]
fn an_absent_original_filing_line_retains_the_correct_three_denominators() {
    let mut panel = setup_panel(Case::RawAbsentLauf).deploy(true);
    let screen = panel.run(true, false, None);
    ok(&screen);
    let data = screen.envelope.data();
    assert!(array(&data["changed"]).is_empty());
    for name in ["filed_arithmetic", "complete_receipts", "zero_fill_receipts"] {
        assert_eq!(data[name].get("matched"), Some(&number(0)));
        let denominator = if name == "zero_fill_receipts" { 1 } else { 0 };
        assert_eq!(data[name].get("denominator"), Some(&number(denominator)));
    }
    let row = &array(&data["rows"])[0];
    assert_eq!(row.get("lines").unwrap().get("32"), Some(&JsonValue::Null));
}

#[test]
fn filer_question_reports_missing_lauf_and_keeps_the_independent_comparison() {
    let mut panel = setup_panel(Case::RawAbsentLauf).deploy(true);
    let heads = panel.rig.node.ledger().all_heads();
    let args = Args::from([
        ("question_id".into(), text("Q-RATES-05")),
        ("company_id".into(), text("C001060")),
        ("report_year".into(), number(2025)),
        ("as_of".into(), text(&panel.anchor)),
    ]);
    let reply = call(&mut panel.rig, "question.run", args.clone(), None);
    ok(&reply);
    let answer = reply.envelope.data();
    assert_eq!(answer["answered_by_expected_refusal"], JsonValue::Bool(true));
    assert_eq!(answer["pinned_anchor"], text(&panel.anchor));
    assert_eq!(answer["next_action"], JsonValue::Null);
    let steps = array(&answer["steps"]);
    assert_eq!(steps.len(), 1);
    assert_eq!(steps[0].get("verb"), Some(&text("ratebase.known_answer")));
    let envelope = steps[0].get("envelope").unwrap();
    assert_eq!(envelope.get("anchor"), Some(&text(&panel.anchor)));
    assert_eq!(envelope.get("refusal").unwrap().get("code"), Some(&text("FPLINE-REF-270")));
    // This captured one-row panel cannot meet the full frozen tallies.
    let data = envelope.get("data").unwrap();
    assert_eq!(data.get("conforms"), Some(&JsonValue::Bool(false)));
    assert_eq!(data.get("known_answer_qualified"), Some(&JsonValue::Bool(false)));
    assert_eq!(data.get("oracle_sha256"), Some(&text(&panel.oracle)));
    assert_eq!(data.get("company_id"), Some(&text("C001060")));
    assert_eq!(data.get("report_year"), Some(&number(2025)));
    assert_eq!(data.get("member_count"), Some(&number(1)));
    let rows = array(data.get("rows").unwrap());
    assert_eq!(rows.len(), 1);
    let row = &rows[0];
    assert_eq!(row.get("filed_arithmetic"), Some(&JsonValue::Null));
    assert_eq!(row.get("complete_receipts"), Some(&JsonValue::Null));
    assert_eq!(row.get("zero_fill_receipts"), Some(&JsonValue::Bool(false)));
    assert_eq!(array(data.get("missing_line_32").unwrap()), &[row.get("key").unwrap().clone()]);
    assert!(array(data.get("missing_line_30").unwrap()).is_empty());
    let repeated = call(&mut panel.rig, "question.run", args, None);
    assert_eq!(repeated.envelope.data(), answer);
    assert_eq!(panel.rig.node.ledger().all_heads(), heads);
}

#[test]
fn filer_lookup_requires_a_complete_key_and_never_falls_back_to_another_row() {
    let mut panel = setup_panel(Case::Complete).deploy(true);
    let args = Args::from([
        ("ka_id".into(), text("KA-RB-04")),
        ("company_id".into(), text("C001060")),
        ("report_year".into(), number(2025)),
        ("as_of".into(), text(&panel.anchor)),
        ("allow_older_cut".into(), JsonValue::Bool(true)),
    ]);
    for key in ["company_id", "report_year"] {
        let mut incomplete = args.clone();
        incomplete.remove(key);
        refused(&call(&mut panel.rig, "ratebase.known_answer", incomplete, None), 201);
    }
    for (key, value) in [("company_id", text("C00106")), ("report_year", text("2025")),
        ("report_year", number(2026)), ("report_year", number(4_294_969_321))] {
        let mut invalid = args.clone();
        invalid.insert(key.into(), value);
        refused(&call(&mut panel.rig, "ratebase.known_answer", invalid, None), 201);
    }
    for (key, value) in [("company_id", text("C001061")), ("report_year", number(2024)),
        ("as_of", text(&panel.old_anchor)), ("oracle", text(sha(b"other").to_hex()))] {
        let mut absent = args.clone();
        absent.insert(key.into(), value);
        withheld(&call(&mut panel.rig, "ratebase.known_answer", absent, None));
    }
}

#[test]
fn oracle_revocation_suppresses_the_panel_even_when_its_capture_is_corrupt() {
    let mut panel = setup_panel(Case::Complete).deploy(true);
    let original = panel.run(true, false, None);
    ok(&original);
    let (manifest, _) = panel.rig.node.cas().get_verified(panel.oracle_root).unwrap();
    let path = panel.rig.node.cas().chunk_path(manifest.chunks[0].digest);
    let before = fs::read(&path).unwrap();
    let mut damaged = before.clone(); damaged[0] ^= 1;
    fs::write(&path, &damaged).unwrap();
    withheld(&panel.run(false, false, None));
    fs::write(&path, &before).unwrap();
    let mut revoked = false;
    for g in &mut panel.rig.fixture.current_rights {
        if g.source.source.to_hex() == panel.oracle { revoked |= g.forms.remove(&DisclosureForm::FreeText); }
    }
    assert!(revoked);
    panel.rig.fixture.refresh_disclosure(panel.rig.fixture.disclosure.epoch() + 1);
    let mut panel = panel.deploy(true);
    let denied = panel.run(false, false, None);
    withheld(&denied);
    fs::write(&path, &damaged).unwrap();
    let denied_damaged = panel.run(false, false, None);
    withheld(&denied_damaged);
    assert_eq!(denied_damaged.envelope.data(), denied.envelope.data());
    fs::write(path, before).unwrap();
}

#[test]
fn census_row_pages_preserve_whole_panel_counts_and_require_the_same_oracle_and_cut() {
    let mut panel = setup_panel(Case::Complete).deploy(true);
    let pinned = Args::from([
        ("recipe".into(), text("census")), ("as_of".into(), text(&panel.anchor)),
        ("oracle".into(), text(&panel.oracle)), ("allow_older_cut".into(), JsonValue::Bool(true)),
        ("limit".into(), number(1)), ("row_offset".into(), number(0)),
    ]);
    let unpaged = panel.run(true, false, None);
    ok(&unpaged);

    for offset in [0, 1] {
        let mut args = pinned.clone();
        args.insert("row_offset".into(), number(offset));
        let reply = call(&mut panel.rig, "ratebase.screen", args, None);
        ok(&reply);
        let data = reply.envelope.data();
        assert_eq!(data["total_keys"], number(1));
        assert_eq!(data["next_offset"], JsonValue::Null);
        let expected_len = if offset == 0 { 1 } else { 0 };
        assert_eq!(array(&data["rows"]).len(), expected_len);
        if offset == 0 { assert_eq!(data["rows"], unpaged.envelope.data()["rows"]); }
        for tally in ["filed_arithmetic", "complete_receipts", "zero_fill_receipts"] {
            assert_eq!(data[tally], unpaged.envelope.data()[tally]);
        }
    }

    for missing in ["as_of", "oracle"] {
        let mut args = pinned.clone();
        args.insert("row_offset".into(), number(1));
        args.remove(missing);
        let reply = call(&mut panel.rig, "ratebase.screen", args, None);
        assert_eq!(reply.exit, ExitCode::Usage, "{}", reply.human);
        assert!(reply.envelope.data().get("rows").is_none());
    }
    let mut past_end = pinned;
    past_end.insert("row_offset".into(), number(2));
    let reply = call(&mut panel.rig, "ratebase.screen", past_end, None);
    assert_ne!(reply.exit, ExitCode::Ok);
    assert!(reply.envelope.data().get("rows").is_none());
}
