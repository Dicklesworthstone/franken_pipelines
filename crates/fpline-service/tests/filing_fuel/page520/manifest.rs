//! A real BD-314 command -> governed Page 520 handoff. The XML, filing,
//! rights, tolerance and service choices are all synthetic.
use super::retention::{TERMS, mapping, show};
use super::*;
use std::process::Command;

const XML: &str =
    include_str!("../../../../../data/fixtures/untrusted_ingest/etariff_m0_four_systems.xml");
const TOL_ID: &str = "TOL-TRF-03-SYNTHETIC";
#[path = "capture.rs"]
mod authority;

fn run(dir: &Path, args: &[&str]) -> Vec<u8> {
    let result = Command::new(env!("CARGO_BIN_EXE_fplined"))
        .arg("fuel-manifest")
        .current_dir(dir)
        .args(args)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{args:?}: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    result.stdout
}

fn build(scope: &str) -> Panel {
    let rows =
        TERMS.map(|(_, line, concept, amount)| (line, concept, "annual", None, "520", amount));
    setup_with_supplement(Case::Complete, &rows, Some(mapping()), None, false, scope)
}

fn export(electric: bool) -> String {
    let xml = XML
        .replace("C001060", "C001099")
        .replace("C000626", "C001060");
    if electric {
        let start = xml.rfind("<record_binary_data>").unwrap();
        let end = xml.rfind("</record_binary_data>").unwrap() + "</record_binary_data>".len();
        return xml
            .replace(&xml[start..end], r#"<record_binary_data xsi:nil="true"/>"#)
            .replace(
                "NBPL Compressor Fuel &amp; LAUF",
                "Electric compressor recovery",
            )
            .replace(
                "Shippers furnish compressor fuel &amp; LAUF retention per Rate Schedule FT-1.",
                "Electric drive costs are recovered in dollars.",
            );
    }
    amend(
        &xml,
        "per Rate Schedule FT-1.",
        "per amended Rate Schedule FT-1.",
    )
}

fn amend(xml: &str, previous: &str, next: &str) -> String {
    let start = xml.rfind("<record_data>").unwrap();
    let end = xml.rfind("</record_data>").unwrap() + "</record_data>".len();
    let amendment = xml[start..end]
        .replace("5.2.0", "5.3.0")
        .replace("62601", "62602")
        .replace("2024-07-01", "2025-07-01")
        .replace("2024-06-15", "2025-06-15")
        .replace(previous, next);
    format!("{}{}{}", &xml[..end], amendment, &xml[end..])
}

fn selector(record: &JsonValue, electric: bool, single: bool) -> JsonValue {
    let status = record.get("status").unwrap();
    let amended = status.get("version") == Some(&text("5.3.0"));
    let mut value = object([
        ("version", status.get("version").unwrap().clone()),
        ("filing_id", status.get("filing_id").unwrap().clone()),
        ("service", text("FT-1")),
        ("field", text("plain")),
        ("span_sha256", record.get("plain_sha256").unwrap().clone()),
        (
            "from",
            text(if amended { "2025-07-01" } else { "2025-01-01" }),
        ),
        (
            "until",
            text(if single || amended {
                "2026-01-01"
            } else {
                "2025-07-01"
            }),
        ),
        ("unit", text(if electric { "USD" } else { "Dth" })),
        ("basis", text(if electric { "cost" } else { "receipt" })),
    ]);
    for name in [
        "root",
        "raw_sha256",
        "source",
        "tariff_id",
        "record_id",
        "option_code",
        "title_sha256",
    ] {
        owner::map(&mut value).insert(name.into(), record.get(name).unwrap().clone());
    }
    value
}

#[derive(Clone, Copy)]
enum Change {
    Authority(authority::Case),
    None,
    Header,
    Span,
    Tolerance,
    Export,
    Omit,
    Extra,
}

fn deploy(scope: &str, disposition: &str, change: Change) -> (Panel, String) {
    let mut panel = build(scope);
    let dir = &panel.rig.dir;
    fs::write(dir.join("snapshot.json"), &panel.snapshot).unwrap();
    let mut expected = json::parse(&run(dir, &["inventory", "snapshot.json", "2023"])).unwrap();
    assert_eq!(array(expected.get("rows").unwrap()).len(), 1);
    let row = owner::map(owner::path(&mut expected, &["rows", "0"]));
    row.insert("disposition".into(), text(disposition));
    let electric = disposition == "non_in_kind_clause";
    let mut xml = export(electric);
    if let Change::Authority(case) = change {
        xml = case.export();
    }
    fs::write(dir.join("export.xml"), &xml).unwrap();
    let imported = run(
        dir,
        &[
            "import",
            "C001060",
            "https://etariff.ferc.gov/TariffList.aspx?cid=C001060",
            "2026-01-02T00:00:00Z",
            "export.xml",
            "public-cas",
        ],
    );
    let missing = disposition == "download_denied";
    let mut choice = object([
        ("cid", text("C001060")),
        ("years", JsonValue::Array(vec![number(2025)])),
        ("disposition", text(disposition)),
    ]);
    if !missing {
        let single = electric || matches!(change, Change::Authority(case) if !case.amended());
        let records: Vec<_> = imported
            .split(|b| *b == b'\n')
            .filter(|line| !line.is_empty())
            .map(|line| json::parse(line).unwrap())
            .collect();
        let selectors: Vec<_> = records
            .iter()
            .map(|record| selector(record, electric, single))
            .collect();
        assert_eq!(selectors.len(), if single { 1 } else { 2 });
        row.insert("clauses".into(), JsonValue::Array(selectors));
        let fields = owner::map(&mut choice);
        fields.insert("records".into(), JsonValue::Array(records));
        fields.insert("service".into(), text("FT-1"));
        fields.insert("field".into(), text("plain"));
        fields.insert("unit".into(), text(if electric { "USD" } else { "Dth" }));
        fields.insert(
            "basis".into(),
            text(if electric { "cost" } else { "receipt" }),
        );
    }
    fs::write(
        dir.join("choices.json"),
        json::encode(&JsonValue::Array(vec![choice])).unwrap(),
    )
    .unwrap();
    let mut plan = json::parse(&run(
        dir,
        &[
            "prepare",
            "snapshot.json",
            "2023",
            "choices.json",
            "public-cas",
        ],
    ))
    .unwrap();
    // The operator command supplies the actual selectors. Keep the original
    // hand-built calendar as an independent oracle before installing them.
    assert_eq!(plan, expected);
    let fields = owner::map(&mut plan);
    fields.insert(
        "policy_digest".into(),
        text(hash(b"synthetic-log-policy").to_hex()),
    );
    fields.insert("open_after_unix_secs".into(), number(1800000000));
    fields.insert("tolerance_id".into(), text(TOL_ID));
    if electric {
        let row = owner::map(owner::path(&mut plan, &["rows", "0"]));
        let reference = array(&row["clauses"])[0].clone();
        owner::map(row.get_mut("cash").unwrap()).insert("settlement".into(), reference);
    }
    let mut tol = format!(
        r#"registry = "tolerances"
schema_version = 1
epoch = 1
[[tolerances]]
id = "{TOL_ID}"
qoi = "fuel-retained-minus-used-mean-dth"
kind = "abs"
value = {{ numerator = "1", denominator = "1" }}
class = "WithinTol"
source = {{ reference = "GATE-TRF-03", locator = "fixture:source.txt", digest = {{ algorithm = "sha256", hex = "{}" }}, origin = "synthetic" }}
owner = "19"
"#,
        sha(b"synthetic tolerance").to_hex()
    );
    fs::write(dir.join("tolerance.toml"), &tol).unwrap();
    fs::write(dir.join("plan.json"), json::encode(&plan).unwrap()).unwrap();
    let original = run(
        dir,
        &[
            "review",
            "snapshot.json",
            "plan.json",
            "tolerance.toml",
            "public-cas",
        ],
    );
    let mut review = String::from_utf8(original).unwrap();
    let review_sha = sha(review.as_bytes()).to_hex();
    match change {
        Change::Header => {
            review = review.replace("\"outcomes_opened\":false", "\"outcomes_opened\":true")
        }
        Change::Span => {
            let line = json::parse(review.lines().nth(1).unwrap().as_bytes()).unwrap();
            let digest = array(line.get("clauses").unwrap())[0]
                .get("selector")
                .unwrap()
                .get("span_sha256")
                .unwrap()
                .as_str()
                .unwrap();
            review = review.replace(digest, &sha(b"different clause").to_hex());
        }
        Change::Tolerance => tol = tol.replace("numerator = \"1\"", "numerator = \"2\""),
        Change::Export => xml = xml.replace("FT-1.", "FT-2."),
        _ => (),
    }
    if matches!(change, Change::Header | Change::Span) {
        assert_ne!(sha(review.as_bytes()).to_hex(), review_sha);
    }
    let mut docs = vec![review.as_bytes(), tol.as_bytes()];
    if (!missing && !matches!(change, Change::Omit)) || matches!(change, Change::Extra) {
        docs.push(xml.as_bytes());
    }
    let (_, materials) = capture_documents(&mut panel.rig, &docs, 100);
    let exports = materials[2..].iter().collect::<Vec<_>>();
    assert!(
        panel
            .input
            .clone()
            .with_fuel_manifest(&materials[0], &materials[0], &exports)
            .is_err()
    );
    panel.input = panel
        .input
        .with_fuel_manifest(&materials[0], &materials[1], &exports)
        .unwrap();
    panel.handles = panel.input.capture_handles().unwrap();
    if let Change::Authority(case) = change {
        let row = case.admit(&mut panel, &materials[2], &review_sha);
        return (panel.deploy_with_capture(true, Some(row)), review_sha);
    }
    let served = call(&mut panel.rig, "doctor.run", Args::new(), None);
    ok(&served);
    panel.old_anchor = panel.anchor;
    panel.anchor = served.envelope.anchor().unwrap().to_owned();
    (panel.deploy(true), review_sha)
}

fn share(n: i64) -> JsonValue {
    object([("numerator", number(n)), ("denominator", number(1))])
}

#[path = "../../tariff_capture/log.rs"]
mod capture_log;

fn capture(panel: &mut Panel) -> ServiceReply {
    call(
        &mut panel.rig,
        "tariff.capture.show",
        Args::from([
            ("term".into(), text("fuel.C001060.2025")),
            ("as_of".into(), text(&panel.anchor)),
            ("allow_older_cut".into(), JsonValue::Bool(true)),
        ]),
        None,
    )
}

fn system_only(panel: &mut Panel, review: &JsonValue) {
    let result = capture(panel);
    ok(&result);
    let data = result.envelope.data();
    assert_eq!(data["disposition"], text("system_value"));
    assert_eq!(data["cat_id"], JsonValue::Null);
    assert_eq!(data["capture"], JsonValue::Null);
    assert_eq!(Some(&data["unknown_reason"]), review.get("unknown_reason"));
    assert_eq!(Some(&data["review_sha256"]), review.get("review_sha256"));
    assert!(!data.contains_key("rows") && !data.contains_key("annual_exceptions"));
}

#[test]
fn ledger_capture_evidence_keeps_each_unresolved_filer_year_in_system_value() {
    let mut cases = BTreeMap::new();
    let mut directory = None;
    for (scope, case) in [
        ("synthetic_replay", "captured"),
        ("synthetic_replay", "non_in_kind_clause"),
        ("filing_preflight", "download_denied"),
    ] {
        let (mut panel, _) = deploy(scope, case, Change::None);
        let ledger = show(&mut panel, "2025", false);
        ok(&ledger);
        let result = capture(&mut panel);
        ok(&result);
        cases.insert(
            case.into(),
            object([
                ("data", JsonValue::Object(result.envelope.data().clone())),
                ("review", ledger.envelope.data()["tariff_review"].clone()),
            ]),
        );
        directory = Some(panel.rig.dir.clone());
    }
    capture_log::evidence_log(
        &directory.unwrap(),
        &object([
            ("ledger", JsonValue::Object(cases)),
            ("supported", authority::frames()),
        ]),
    );
}

pub(super) fn reviewed_frames() -> (JsonValue, JsonValue) {
    let (mut panel, digest) = deploy("synthetic_replay", "captured", Change::None);
    withheld(&show(&mut panel, "2025", true));
    let first = show(&mut panel, "2025", false);
    ok(&first);
    assert!(
        first
            .human
            .contains("1 in-kind · 0 non-in-kind · 0 classified · 1 unknown")
    );
    let data = first.envelope.data();
    assert_eq!(data["tariff_capture_term"], text("fuel.C001060.2025"));
    assert!(
        first
            .human
            .contains("tariff capture show --term fuel.C001060.2025")
    );
    let review = &data["tariff_review"];
    system_only(&mut panel, review);
    assert_eq!(review.get("review_sha256"), Some(&text(digest)));
    let clauses = array(review.get("filer_year").unwrap().get("clauses").unwrap());
    assert_eq!(clauses.len(), 2);
    for (part, version) in clauses.iter().zip(["5.2.0", "5.3.0"]) {
        assert_eq!(part.get("version"), Some(&text(version)));
    }
    assert_eq!(data["coverage"].get("captured"), Some(&share(1)));
    assert_eq!(data["coverage"].get("classified"), Some(&share(0)));
    let month = show(&mut panel, "2025-02", false);
    ok(&month);
    assert_eq!(&month.envelope.data()["tariff_review"], review);
    assert_eq!(
        array(&month.envelope.data()["rows"])[0].get("retained"),
        Some(&JsonValue::Null)
    );
    let mut panel = panel.deploy(true);
    let again = show(&mut panel, "2025", false);
    ok(&again);
    assert_eq!(
        json::encode_object(data).unwrap(),
        json::encode_object(again.envelope.data()).unwrap()
    );
    (
        JsonValue::Object(data.clone()),
        JsonValue::Object(again.envelope.data().clone()),
    )
}

#[test]
fn cost_references_are_not_recovery_and_access_failures_stay_in_the_denominator() {
    for (scope, cause) in [
        ("synthetic_replay", "non_in_kind_clause"),
        ("filing_preflight", "download_denied"),
    ] {
        let (mut panel, _) = deploy(scope, cause, Change::None);
        let result = show(&mut panel, "2025", false);
        ok(&result);
        let data = result.envelope.data();
        let coverage = &data["coverage"];
        assert_eq!(coverage.get("captured"), Some(&share(0)));
        assert_eq!(coverage.get("classified"), Some(&share(0)));
        assert_eq!(coverage.get("unknown").unwrap().get(cause), Some(&share(1)));
        let row = data["tariff_review"].get("filer_year").unwrap();
        system_only(&mut panel, &data["tariff_review"]);
        assert_eq!(
            data["tariff_review"].get("unknown_reason"),
            Some(&text(cause))
        );
        if cause == "non_in_kind_clause" {
            assert_eq!(coverage.get(cause), Some(&share(1)));
            let clause = &array(row.get("clauses").unwrap())[0];
            assert_eq!(clause.get("basis"), Some(&text("cost")));
            assert_eq!(row.get("cash").unwrap().get("settlement"), Some(clause));
            assert_eq!(
                array(&data["rows"])[0].get("true_up_posted"),
                Some(&JsonValue::Null)
            );
        } else {
            assert!(array(row.get("clauses").unwrap()).is_empty());
            assert_eq!(data["annual_exceptions"], JsonValue::Null);
            let annual = array(&data["rows"])[0].get("annual").unwrap();
            assert_eq!(annual.get("filed_difference"), Some(&JsonValue::Null));
            assert_eq!(
                annual.get("retained_fuel").unwrap().get("state"),
                Some(&text("withheld_pending_panel_freeze"))
            );
        }
    }
}

#[test]
fn altered_or_unbound_materials_never_fall_back_to_an_unreviewed_result() {
    for change in [
        Change::Header,
        Change::Span,
        Change::Tolerance,
        Change::Export,
        Change::Omit,
        Change::Extra,
    ] {
        let state = if matches!(change, Change::Extra) {
            "download_denied"
        } else {
            "captured"
        };
        let (mut panel, _) = deploy("synthetic_replay", state, change);
        withheld(&capture(&mut panel));
        let result = show(&mut panel, "2025", false);
        withheld(&result);
        for key in ["coverage", "tariff_review", "annual_exceptions"] {
            assert!(!result.envelope.data().contains_key(key));
        }
        ok(&panel.run(true, false, None));
    }
    // The synthetic packaging authority cannot impersonate public FERC
    // retrieval in an actual preflight.
    let (mut panel, _) = deploy("filing_preflight", "captured", Change::None);
    withheld(&show(&mut panel, "2025", false));
}

#[test]
fn revoking_either_form_from_an_export_withholds_the_review() {
    for form in [DisclosureForm::TypedValue, DisclosureForm::FreeText] {
        let (mut panel, _) = deploy("synthetic_replay", "captured", Change::None);
        let digest = sha(export(false).as_bytes()).to_hex();
        let mut revoked = false;
        for grant in &mut panel.rig.fixture.current_rights {
            if grant.source.source.to_hex() == digest {
                revoked |= grant.forms.remove(&form);
            }
        }
        assert!(revoked);
        panel
            .rig
            .fixture
            .refresh_disclosure(panel.rig.fixture.disclosure.epoch() + 1);
        let mut panel = panel.deploy(true);
        withheld(&show(&mut panel, "2025", false));
        withheld(&capture(&mut panel));
    }
}

#[test]
fn declared_totals_do_not_turn_single_system_years_into_ambiguous_services() {
    let panel = build("synthetic_replay");
    let mut snapshot = json::parse(&panel.snapshot).unwrap();
    let total = object([("explicit", q("Total"))]);
    let map = owner::map(&mut snapshot);
    map.insert("totals".into(), JsonValue::Array(vec![total.clone()]));
    let mut members = array(&map["members"]).to_vec();
    members.push(object([
        ("raw", total.clone()),
        ("canonical", total.clone()),
    ]));
    map.insert("members".into(), JsonValue::Array(members));
    let mut rows = array(&map["roster"]).to_vec();
    let mut aggregate = rows[0].clone();
    owner::map(&mut aggregate).insert("system".into(), total);
    owner::map(&mut aggregate).insert("lines".into(), JsonValue::Array(vec![JsonValue::Null; 4]));
    rows.push(aggregate);
    for year in [2023, 2024] {
        let mut older = rows[0].clone();
        let fields = owner::map(&mut older);
        fields.insert("year".into(), number(year));
        fields.insert("filing_id".into(), text(format!("file-{year}")));
        fields.insert(
            "source_sha256".into(),
            text(sha(year.to_string().as_bytes()).to_hex()),
        );
        fields.insert("lines".into(), JsonValue::Array(vec![JsonValue::Null; 4]));
        rows.push(older);
    }
    map.insert("roster".into(), JsonValue::Array(rows));
    let dir = &panel.rig.dir;
    fs::write(
        dir.join("with-total.json"),
        json::encode(&snapshot).unwrap(),
    )
    .unwrap();
    let inventory = json::parse(&run(dir, &["inventory", "with-total.json", "2023"])).unwrap();
    assert_eq!(array(inventory.get("rows").unwrap()).len(), 3);
    assert_eq!(
        array(inventory.get("candidates").unwrap())[0].get("selection"),
        Some(&text("selected"))
    );
    owner::map(&mut snapshot).insert("totals".into(), JsonValue::Array(vec![]));
    fs::write(
        dir.join("two-systems.json"),
        json::encode(&snapshot).unwrap(),
    )
    .unwrap();
    let inventory = json::parse(&run(dir, &["inventory", "two-systems.json", "2023"])).unwrap();
    assert_eq!(
        array(inventory.get("candidates").unwrap())[0].get("selection"),
        Some(&text("ambiguous_system"))
    );
}
