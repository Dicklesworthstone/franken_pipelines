//! A single canonical comparison spans two synthetic XBRL taxonomy releases. The
//! older filing changed both its namespace and its published concept names.
use super::*;

const OLD_NS: &str = "urn:synthetic:page520:2024";
const OLD_ENTRY: &str = "https://example.invalid/2024/filing.xsd";
const HISTORICAL: [(&str, &str, &str); 4] = [
    ("16", "GasReceived", "82"), ("30", "GasDelivered", "86"),
    ("32", "GasUnaccountedFor", "-4"), ("34", "AccountedGas", "82"),
];

#[derive(Clone, Copy, Eq, PartialEq)]
enum Mapping { TwoReleases, ConcealedLauf, WrongEntrypoint, WrongRelease, UnknownRelease, LegacyConcealment }

fn namespaced(ns: &str, local: &str) -> JsonValue {
    JsonValue::Array(vec![text(ns), text(local)])
}

fn concepts(ns: &str, lines: &[(&str, &str, &str); 4]) -> JsonValue {
    object(lines.map(|(line, name, _)| (line, namespaced(ns, name))))
}

fn aliases(ns: &str) -> JsonValue {
    let raw = object([("explicit", namespaced(ns, "Main"))]);
    JsonValue::Array(vec![object([("raw", raw), ("canonical", member())])])
}

fn release(id: &str, entry: &str, namespace: &str, lines: &[(&str, &str, &str); 4]) -> JsonValue {
    object([("id", text(id)), ("schema_ref", text(entry)), ("system_axis", namespaced(namespace, "SystemAxis")),
        ("members", aliases(namespace)), ("concepts", concepts(namespace, lines))])
}

fn two_releases(mapping: Mapping) -> (Panel, [[String; 4]; 2]) {
    let make = |ns, entry, year, filing_id, published, lines: &[(&str, &str, &str); 4]| {
        Filing::from_release(FilingRelease { ns, entry, year, filing_id: id(filing_id), published },
            None, false, &lines.map(|(_,name,_)| name),
            &lines.map(|(line,name,amount)| (line, name, "annual", None, "520", amount)))
    };
    let filings = [
        make(OLD_NS, OLD_ENTRY, 2024, "synthetic-old-gas", 3, &HISTORICAL),
        make(NS, ENTRY, 2025, "synthetic-fuel-4", 5, &LINES),
    ];
    let mut rig = Rig::new(&filings);
    let (_, early) = rig.admit(&filings[0], 10, None, None);
    rig.admit(&filings[1], 60, None, None);
    let ids = filings.each_ref().map(|f|
        LINES.map(|(line,_,_)| f.facts[line].fact().id().as_str().to_owned()));
    let parser = |f: &Filing| {
        let view = visible(f.facts["16"].fact().project(&rig.fixture.context()).unwrap()).unwrap();
        object([("parser", text(view.extraction().parser.as_str())), ("parser_version", text(view.extraction().parser_version.as_str()))])
    };

    let mut roster = Vec::new();
    let mut expected = Vec::new();
    for (index, f) in filings.iter().enumerate() {
        let mut source = identity(f);
        if index == 0 {
            source.insert("year".into(), number(2024));
            source.insert("filing_id".into(), text("synthetic-old-gas"));
        }
        let hidden_lauf = index == 0 && mapping == Mapping::ConcealedLauf;
        let mut oracle = source.clone();
        oracle.extend([
            ("receipts_state".into(), text("positive")),
            ("presence".into(), JsonValue::Array([true, !hidden_lauf, true].map(JsonValue::Bool).to_vec())),
            ("filed_arithmetic".into(), if hidden_lauf { JsonValue::Null } else { JsonValue::Bool(true) }),
            ("complete_receipts".into(), if hidden_lauf { JsonValue::Null } else { JsonValue::Bool(true) }),
            ("zero_fill_receipts".into(), JsonValue::Bool(!hidden_lauf)),
        ]);
        expected.push(JsonValue::Object(oracle));
        let conceal = index == 0 && matches!(mapping, Mapping::LegacyConcealment | Mapping::WrongRelease);
        let mut lines = if conceal { vec![JsonValue::Null; 4] } else { ids[index].iter().map(text).collect() };
        if hidden_lauf {
            lines[2] = JsonValue::Null;
        }
        source.insert("lines".into(), JsonValue::Array(lines));
        source.insert("extraction".into(), parser(f));
        if mapping != Mapping::LegacyConcealment {
            let release = match (index, mapping) {
                (0, Mapping::UnknownRelease) => "unlisted",
                (0, Mapping::WrongRelease) => "new",
                (0, _) => "old",
                _ => "new",
            };
            source.insert("release".into(), text(release));
        }
        roster.push(JsonValue::Object(source));
    }
    let cut = number(at(105).unix_seconds());
    let mut snapshot = object([
        ("schema", text(if mapping == Mapping::LegacyConcealment { "fpline.page520.snapshot/1" } else { "fpline.page520.snapshot/2" })),
        ("cut_unix_secs", cut.clone()), ("minutes_east_of_utc", number(0)), ("basis", basis()),
        ("extraction", parser(&filings[1])), ("system_axis", q("SystemAxis")), ("members", aliases(NS)),
        ("totals", JsonValue::Array(vec![])), ("concepts", concepts(NS, &LINES)), ("calculation_role", text(ROLE)),
        ("locators", object(LINES.map(|(line,name,_)| (line,text(href(name)))))),
        ("roster", JsonValue::Array(roster)),
    ]);
    if mapping != Mapping::LegacyConcealment {
        let old_entry = if mapping == Mapping::WrongEntrypoint { "https://example.invalid/other.xsd" } else { OLD_ENTRY };
        let mut mapped = HISTORICAL;
        if mapping == Mapping::ConcealedLauf {
            mapped[2].1 = "UnrelatedQuantity";
        }
        owner::map(&mut snapshot).insert("releases".into(), JsonValue::Array(vec![
            release("old", old_entry, OLD_NS, &mapped), release("new", ENTRY, NS, &LINES),
        ]));
    }
    let docs = json::encode(&snapshot).unwrap();
    let links = linkbase().into_bytes();
    let oracle = json::encode(&object([
        ("schema", text("fpline.page520.oracle/1")), ("snapshot_sha256", text(sha(&docs).to_hex())),
        ("linkbase_sha256", text(sha(&links).to_hex())), ("tolerance_sha256", text(sha(TOL).to_hex())),
        ("cut_unix_secs", cut), ("rows", JsonValue::Array(expected)),
    ])).unwrap();
    let panel = capture_panel(rig, early, ids[1].clone().map(Some), &docs, &links, &oracle, 120);
    (panel.deploy(true), ids)
}

#[test]
fn gas_screen_pages_preserve_population_and_original_filing_across_releases() {
    let (mut panel, ids) = two_releases(Mapping::TwoReleases);
    let mut args = Args::from([("as_of".into(), text(&panel.anchor)), ("limit".into(), number(1))]);
    let first = call(&mut panel.rig, "prover.fuel.show", args.clone(), None); ok(&first);
    let data = first.envelope.data();
    assert_eq!(data["selected_count"], number(2));
    assert_eq!(array(&data["annual_population"]).len(), 2);
    args.insert("row_offset".into(), data["next_offset"].clone());
    args.insert("snapshot_sha256".into(), data["snapshot_sha256"].clone());
    let next = call(&mut panel.rig, "prover.fuel.show", args, None); ok(&next);
    assert_eq!(next.envelope.data()["next_offset"], JsonValue::Null);
    for (source, page) in ids.iter().zip([data, next.envelope.data()]) {
        assert_eq!(page["annual_population"], data["annual_population"]);
        let row = &array(&page["rows"])[0];
        assert_eq!(row.get("reported").unwrap().get("lauf_32").unwrap().get("fact_id"), Some(&text(&source[2])));
        assert_eq!(row.get("derived").unwrap().get("actual_dth"), Some(&JsonValue::Null));
    }
}

#[test]
fn release_specific_names_reconstruct_both_original_filings_and_one_canonical_panel() {
    let (mut panel, ids) = two_releases(Mapping::TwoReleases);
    let observed = panel.run(true, false, None); ok(&observed);
    let data = observed.envelope.data();
    assert_eq!(data["total_keys"], number(2));
    for name in ["filed_arithmetic", "complete_receipts", "zero_fill_receipts"] {
        assert_eq!(data[name], object([("matched", number(2)), ("denominator", number(2))]));
    }
    assert!(array(&data["changed"]).is_empty());
    let rows = array(&data["rows"]);
    assert_eq!(rows.len(), 2);
    for (index, (year, source)) in [(2024, HISTORICAL), (2025, LINES)].into_iter().enumerate() {
        let key = rows[index].get("key").unwrap();
        assert_eq!(key.get("year"), Some(&number(year)));
        assert_eq!(key.get("system"), Some(&member()));
        let lines = rows[index].get("lines").unwrap();
        for ((line, _, amount), id) in source.into_iter().zip(&ids[index]) {
            let cell = lines.get(line).unwrap();
            assert_eq!(cell.get("fact_id"), Some(&text(id)));
            assert_eq!(cell.get("dth").unwrap().get("numerator"), Some(&text(amount)));
        }
    }
    let mut restored = panel.deploy(true);
    let replay = restored.run(false, false, None); refused(&replay, 270);
    assert_eq!(replay.envelope.data()["rows"], data["rows"]);
}

#[test]
fn a_wrong_taxonomy_cannot_turn_an_entire_filed_year_into_four_absences() {
    for mapping in [Mapping::LegacyConcealment, Mapping::WrongRelease, Mapping::UnknownRelease, Mapping::WrongEntrypoint] {
        let (mut panel, _) = two_releases(mapping);
        withheld(&panel.run(true, false, None));
        withheld(&panel.run(false, false, None));
    }
}

#[test]
fn a_mislabeled_concept_cannot_hide_a_single_admitted_page_520_line() {
    let (mut panel, _) = two_releases(Mapping::ConcealedLauf);
    // The roster and oracle agree that line 32 is absent. The older filing has
    // a real admitted value of -4 Dth at that address under its original QName.
    withheld(&panel.run(true, false, None));
    withheld(&panel.run(false, false, None));
}
