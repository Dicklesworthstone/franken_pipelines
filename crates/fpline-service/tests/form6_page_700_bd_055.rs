#![cfg(feature = "m0")]
//! BD-055: `filing.ingest` of a real Form 6, given only the file, the company and the year.
//! BD-074: the `page700` screen read back from what that stored.
//!
//! The filing and FERC's taxonomy come from `data/fixtures/bd-055`; its README
//! gives the sources. The expected amounts are from Catalyst Cooperative's
//! separate extract of the same filing.

mod filing_daemon_common;
#[path = "../../fpline-filing/tests/support/form2.rs"]
mod form2;

use filing_daemon_common::{Daemon, at, copy_folder, list, number, refusal, text};
use fpline_envelope::{ExitCode, JsonValue, json};
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

const FILING: &str = include_str!("../../../data/fixtures/bd-055/kpl-northern-states-2025.xbrl");
/// Page 700 of NuStar's filings for two years. The later one changes 2024.
const NUSTAR_2024: &str = include_str!("../../../data/fixtures/bd-055/nustar-2024.xbrl");
const NUSTAR_2025: &str = include_str!("../../../data/fixtures/bd-055/nustar-2025.xbrl");

impl Daemon {
    fn install_taxonomy(&self) {
        let package: PathBuf = [
            env!("CARGO_MANIFEST_DIR"),
            "../../data/fixtures/bd-055/form6-2025-04-01",
        ]
        .iter()
        .collect();
        copy_folder(&package, &self.folder.join("taxonomies/form6-2025-04-01"));
    }
    fn install_taxonomy_of_2024(&self) {
        let to = self.folder.join("taxonomies/form6-2024-04-01");
        copy_folder(
            form2::Unpacked::open("../form-6-2024-04-01.zip").path(),
            &to,
        );
        let standards = self.folder.join("taxonomies/form6-2025-04-01/www.xbrl.org");
        copy_folder(&standards, &to.join("www.xbrl.org"));
    }
    fn ingest(
        &mut self,
        filing: &str,
        company: &str,
        year: u64,
        extra: &[(&str, JsonValue)],
    ) -> (ExitCode, JsonValue) {
        let mut args = BTreeMap::from([
            ("record_kind".into(), JsonValue::string("xbrl_instance")),
            ("raw_xbrl".into(), JsonValue::string(filing)),
            ("company_id".into(), JsonValue::string(company)),
            ("report_year".into(), JsonValue::unsigned(year)),
        ]);
        args.extend(
            extra
                .iter()
                .map(|(key, value)| ((*key).to_owned(), value.clone())),
        );
        self.call("filing.ingest", args)
    }
}
/// A stored amount in millionths, whatever scale it was stored at.
fn millionths(row: &JsonValue) -> i128 {
    let mantissa: i128 = at(row, &["amount_mantissa"])
        .as_str()
        .unwrap()
        .parse()
        .unwrap();
    let scale = (0..=6)
        .find(|n| at(row, &["amount_scale"]) == &JsonValue::unsigned(*n))
        .unwrap();
    mantissa * 10_i128.pow(6 - u32::try_from(scale).unwrap())
}
#[test]
fn a_real_filing_needs_only_the_company_and_the_year() {
    let mut daemon = Daemon::open("real");
    daemon.install_taxonomy();
    let (exit, reply) = daemon.ingest(
        FILING,
        "C010477",
        2025,
        &[("require_complete", JsonValue::Bool(true))],
    );
    assert_eq!(exit, ExitCode::Ok, "{reply:?}");
    assert_eq!(
        at(&reply, &["data", "concept_map_id"]),
        &JsonValue::string("ferc-form6-p700-2025-04-01")
    );
    assert_eq!(
        at(&reply, &["data", "projected_fact_count"]),
        &JsonValue::unsigned(20)
    );
    let before = at(&reply, &["data", "year_before"]);
    assert_eq!(list(at(before, &["amounts"])).len(), 10, "{before:?}");
    assert!(list(at(before, &["unusable"])).is_empty(), "{before:?}");

    // Read every line back through the ordinary query, not from the ingest reply.
    let (exit, stored) = daemon.call(
        "filing.query",
        BTreeMap::from([
            ("company_id".into(), JsonValue::string("C010477")),
            ("limit".into(), JsonValue::unsigned(50)),
        ]),
    );
    assert_eq!(exit, ExitCode::Ok, "{stored:?}");
    let rows = list(at(&stored, &["data", "rows"]));
    assert_eq!(rows.len(), 20, "{stored:?}");
    // The other ten are what this filing says 2024 was, under a schedule of their own.
    let year_before: BTreeMap<_, _> = rows
        .iter()
        .filter(|row| at(row, &["schedule"]) == &text("700(c)"))
        .map(|row| (at(row, &["line_code"]).as_str().unwrap(), millionths(row)))
        .collect();
    assert_eq!(year_before.len(), 10);
    assert_eq!(year_before["7c"], 41_984_260_000);
    assert_eq!(year_before["9"], 329_432_000_000);
    for (rule, filed) in [
        ("f6.p700.l01.om", 166_044_000_000_i128),
        ("f6.p700.l02.depr", 22_173_000_000_i128),
        ("f6.p700.l03.afudc_depr", 174_000_000_i128),
        ("f6.p700.l04.def_earn_amort", 748_000_000_i128),
        ("f6.p700.l07c.total_return", 39_788_070_000),
        ("f6.p700.l08.income_tax", 8_625_000_000_i128),
        ("f6.p700.l09.total_cos", 237_552_000_000_i128),
        ("f6.p700.l10.total_rev", 323_765_000_000_i128),
        ("f6.p700.l11.barrels", 8_656_818_000_000_i128),
        ("f6.p700.l12.barrel_miles", 66_917_203_000_000_i128),
    ] {
        let row = rows
            .iter()
            .find(|row| at(row, &["account"]) == &JsonValue::string(rule))
            .unwrap_or_else(|| panic!("{rule} was not stored: {stored:?}"));
        assert_eq!(millionths(row), filed, "{rule}");
        assert_eq!(
            at(row, &["form_kind"]),
            &JsonValue::string("FORM-6"),
            "{rule}"
        );
        assert_eq!(
            at(row, &["report_year"]),
            &JsonValue::unsigned(2025),
            "{rule}"
        );
    }
    let (exit, replay) = daemon.call("replay.verify", BTreeMap::new());
    assert_eq!(exit, ExitCode::Ok, "{replay:?}");
}

#[test]
fn a_line_in_the_wrong_unit_says_so_and_stores_nothing() {
    // Nine of the annual filings for 2021 to 2025 gave barrel-miles in barrels.
    let mut daemon = Daemon::open("unit");
    daemon.install_taxonomy();
    let unit_of = |tag: &str| {
        let fact = &FILING[FILING.find(&format!("<ferc:{tag} ")).unwrap()..];
        let from = fact.find("unitRef=\"").unwrap() + "unitRef=\"".len();
        let length = fact[from..].find('"').unwrap();
        fact[from..from + length].to_owned()
    };
    let map = include_str!("../../../registries/ferc_xbrl_concepts/form6-p700-2025-04-01.toml");
    let concept = |rule: &str| {
        let row = &map[map.find(&format!("\"{rule}\"")).unwrap()..];
        let from = row.find("concept = \"").unwrap() + "concept = \"".len();
        let name = &row[from..from + row[from..].find('"').unwrap()];
        name.rsplit(['}', ':']).next().unwrap().to_owned()
    };
    let (barrels, barrel_miles) = (
        concept("f6.p700.l11.barrels"),
        concept("f6.p700.l12.barrel_miles"),
    );
    let (right, wrong) = (unit_of(&barrel_miles), unit_of(&barrels));
    assert_ne!(right, wrong);
    let filing: String = FILING
        .split_inclusive('\n')
        .map(|line| {
            if line.contains(&format!("<ferc:{barrel_miles} ")) {
                line.replace(
                    &format!("unitRef=\"{right}\""),
                    &format!("unitRef=\"{wrong}\""),
                )
            } else {
                line.to_owned()
            }
        })
        .collect();
    assert_ne!(filing, FILING);
    let (exit, reply) = daemon.ingest(&filing, "C010477", 2025, &[]);
    assert_eq!(exit, ExitCode::Ok, "{reply:?}");
    // Nine lines for 2025 and nine for 2024; line 12 of both columns is named.
    assert_eq!(
        at(&reply, &["data", "projected_fact_count"]),
        &JsonValue::unsigned(18)
    );
    let unusable = list(at(&reply, &["data", "year_before", "unusable"]));
    assert_eq!(unusable.len(), 1, "{unusable:?}");
    assert_eq!(at(&unusable[0], &["line"]), &text("12"));
    let cells = list(at(&reply, &["data", "cells"]));
    for cell in cells {
        let is_line_12 = at(cell, &["rule_id"]) == &JsonValue::string("f6.p700.l12.barrel_miles");
        assert_eq!(
            list(at(cell, &["values"])).is_empty(),
            is_line_12,
            "{cell:?}"
        );
        assert_eq!(
            list(at(cell, &["unusable"])).is_empty(),
            !is_line_12,
            "{cell:?}"
        );
    }
}

#[test]
fn what_is_missing_or_wrong_is_named_and_nothing_is_stored() {
    let mut daemon = Daemon::open("refusals");
    let (exit, reply) = daemon.ingest(FILING, "C010477", 2025, &[]);
    assert_ne!(exit, ExitCode::Ok);
    let text = refusal(&reply);
    assert!(
        text.contains("TaxonomyNotInstalled") && text.contains("taxonomies/form6-2025-04-01"),
        "{text}"
    );

    daemon.install_taxonomy();
    let core = daemon.folder.join(
        "taxonomies/form6-2025-04-01/eCollection.ferc.gov/taxonomy/form6/2025-04-01/ferc-core_2025-04-01.xsd",
    );
    let original = fs::read(&core).unwrap();
    let mut altered = original.clone();
    altered.push(b'\n');
    fs::write(&core, altered).unwrap();
    let (exit, reply) = daemon.ingest(FILING, "C010477", 2025, &[]);
    assert_ne!(exit, ExitCode::Ok);
    let text = refusal(&reply);
    assert!(
        text.contains("TaxonomyIncomplete") && text.contains("ferc-core_2025-04-01.xsd"),
        "{text}"
    );
    fs::write(&core, original).unwrap();

    for (company, year, title) in [
        ("C010478", 2025, "XbrlExtractionRefused"),
        ("", 2025, "InvalidCompanyId"),
        ("C010477", 2019, "NoTaxonomyForYear"),
        ("C010477", 2024, "TaxonomyNotInstalled"),
    ] {
        let (exit, reply) = daemon.ingest(FILING, company, year, &[]);
        assert_ne!(exit, ExitCode::Ok, "{company} {year}");
        assert!(
            refusal(&reply).contains(title),
            "{company} {year}: {reply:?}"
        );
    }
    let admission = json::parse(br#"{"actor":"op-form6"}"#).unwrap();
    let (exit, reply) = daemon.ingest(
        FILING,
        "C010477",
        2025,
        &[
            ("admission_context", admission),
            ("legal_fact_ref", JsonValue::string("lf-1")),
        ],
    );
    assert_ne!(exit, ExitCode::Ok);
    assert!(
        refusal(&reply).contains("InvalidAdmissionBundle"),
        "{reply:?}"
    );

    let (exit, stored) = daemon.call(
        "filing.query",
        BTreeMap::from([("company_id".into(), JsonValue::string("C010477"))]),
    );
    assert_eq!(exit, ExitCode::Ok, "{stored:?}");
    assert!(
        list(at(&stored, &["data", "rows"])).is_empty(),
        "{stored:?}"
    );
}

fn screen(daemon: &mut Daemon, args: &[(&str, JsonValue)]) -> (ExitCode, JsonValue) {
    let mut all = BTreeMap::from([("recipe".into(), JsonValue::string("page700"))]);
    all.extend(
        args.iter()
            .map(|(key, value)| ((*key).to_owned(), value.clone())),
    );
    daemon.call("ratebase.screen", all)
}
/// The real filing as another company would have filed it, with one line changed or left out.
fn variant(company: &str, tag: &str, filed: &str, instead: Option<&str>) -> String {
    let start = format!("<ferc:{tag} ");
    let end = format!(">{filed}</ferc:{tag}>");
    let mut found = 0;
    let filing: String = FILING
        .split_inclusive('\n')
        .filter_map(|line| {
            if !(line.contains(&start) && line.contains(&end)) {
                return Some(line.replace("C010477", company));
            }
            found += 1;
            instead.map(|value| line.replace(&end, &format!(">{value}</ferc:{tag}>")))
        })
        .collect();
    assert_eq!(found, 1, "{tag} {filed}");
    filing
}

#[test]
fn a_stored_filing_is_added_up_without_typing_in_any_amounts() {
    let mut daemon = Daemon::open("screen-one");
    daemon.install_taxonomy();
    let (exit, reply) = daemon.ingest(FILING, "C010477", 2025, &[]);
    assert_eq!(exit, ExitCode::Ok, "{reply:?}");
    let year = ("year", number(2025));
    let (exit, reply) = screen(
        &mut daemon,
        &[("company_id", text("C010477")), year.clone()],
    );
    assert_eq!(exit, ExitCode::Ok, "{reply:?}");
    let data = at(&reply, &["data"]);
    // $166,044 + $22,173 + $174 + $748 + $39,788.07 + $8,625 against a filed $237,552.
    for (key, expected) in [
        ("computed_total_cents", text("23755207")),
        ("filed_line9_cents", text("23755200")),
        ("filed_line10_cents", text("32376500")),
        ("residual_cents", text("7")),
        ("within_one_dollar", JsonValue::Bool(true)),
        ("rounded_to_cents", JsonValue::Bool(false)),
        ("status", text("screen-only")),
        ("blank_lines", JsonValue::Array(vec![])),
        ("other_stored_filings", JsonValue::Array(vec![])),
    ] {
        assert_eq!(at(data, &[key]), &expected, "{key}");
    }
    assert_eq!(at(data, &["components_cents", "L7c"]), &text("3978807"));

    // The same total from typed-in cents: the two ways of asking agree.
    let typed: Vec<_> = [
        ("line1_cents", "16604400"),
        ("line2_cents", "2217300"),
        ("line3_cents", "17400"),
        ("line4_cents", "74800"),
        ("line7c_cents", "3978807"),
        ("line8_cents", "862500"),
        ("line9_cents", "23755200"),
    ]
    .map(|(key, value)| (key, text(value)))
    .into();
    let (exit, by_hand) = screen(&mut daemon, &typed);
    assert_eq!(exit, ExitCode::Ok, "{by_hand:?}");
    for key in ["computed_total_cents", "residual_cents", "components_cents"] {
        assert_eq!(at(&by_hand, &["data", key]), at(data, &[key]), "{key}");
    }

    for (args, title) in [
        (
            vec![("company_id", text("C000001")), year.clone()],
            "NoStoredPage700",
        ),
        (
            vec![("company_id", text("C010477")), ("year", number(2024))],
            "NoStoredPage700",
        ),
        (vec![("company_id", text("C010477"))], "InvalidReportYear"),
        (
            vec![("company_id", text(" ")), year.clone()],
            "InvalidCompanyId",
        ),
        (vec![year.clone(), ("limit", number(0))], "InvalidLimit"),
        (
            vec![year.clone(), ("row_offset", number(1))],
            "InvalidOffset",
        ),
    ] {
        let (exit, reply) = screen(&mut daemon, &args);
        assert_ne!(exit, ExitCode::Ok, "{args:?}");
        assert!(refusal(&reply).contains(title), "{args:?}: {reply:?}");
    }
}

#[test]
fn an_amount_finer_than_six_decimals_does_not_cost_the_whole_filing() {
    let mut daemon = Daemon::open("finer");
    daemon.install_taxonomy();
    // About one Form 6 filing in eighty has such an amount on Page 700.
    let filed = "39788.0699999999997";
    let finer = variant("C010477", "ReturnOnRateBase", "39788.07", Some(filed));

    // A filer who claims every digit is not rounded, and nothing is stored.
    let claimed: String = finer
        .split_inclusive('\n')
        .map(|line| {
            if line.contains(filed) {
                line.replace("decimals=\"0\"", "decimals=\"INF\"")
            } else {
                line.to_owned()
            }
        })
        .collect();
    assert_ne!(claimed, finer);
    let (exit, reply) = daemon.ingest(&claimed, "C010477", 2025, &[]);
    assert_eq!(exit, ExitCode::DomainLaw, "{reply:?}");
    let why = refusal(&reply);
    assert!(
        why.contains("ProjectionAdmissionRefused") && why.contains("f6.p700.l07c.total_return"),
        "{why}"
    );
    let query = BTreeMap::from([
        ("company_id".into(), text("C010477")),
        ("limit".into(), number(50)),
    ]);
    let (exit, stored) = daemon.call("filing.query", query.clone());
    assert_eq!(exit, ExitCode::Ok, "{stored:?}");
    assert!(
        list(at(&stored, &["data", "rows"])).is_empty(),
        "{stored:?}"
    );

    // As filed, to the dollar, all ten lines are stored and the reply shows what was rounded.
    let (exit, reply) = daemon.ingest(&finer, "C010477", 2025, &[]);
    assert_eq!(exit, ExitCode::Ok, "{reply:?}");
    let rounded: Vec<_> = list(at(&reply, &["data", "cells"]))
        .iter()
        .flat_map(|cell| {
            list(at(cell, &["values"]))
                .iter()
                .filter_map(|value| value.get("rounded_from"))
                .map(move |from| (at(cell, &["rule_id"]).clone(), from.clone()))
        })
        .collect();
    assert_eq!(
        rounded,
        [(text("f6.p700.l07c.total_return"), text(filed))],
        "{reply:?}"
    );
    let (exit, stored) = daemon.call("filing.query", query);
    assert_eq!(exit, ExitCode::Ok, "{stored:?}");
    let rows = list(at(&stored, &["data", "rows"]));
    // Ten for 2025 and the ten this filing gives for 2024.
    assert_eq!(rows.len(), 20, "{stored:?}");
    let total_return = rows
        .iter()
        .find(|row| at(row, &["account"]) == &text("f6.p700.l07c.total_return"))
        .unwrap();
    assert_eq!(millionths(total_return), 39_788_070_000);

    let (exit, reply) = screen(
        &mut daemon,
        &[("company_id", text("C010477")), ("year", number(2025))],
    );
    assert_eq!(exit, ExitCode::Ok, "{reply:?}");
    assert_eq!(at(&reply, &["data", "residual_cents"]), &text("7"));
    let (exit, replay) = daemon.call("replay.verify", BTreeMap::new());
    assert_eq!(exit, ExitCode::Ok, "{replay:?}");
}

#[test]
fn a_whole_year_counts_blanks_and_puts_the_largest_difference_first() {
    let mut daemon = Daemon::open("screen-year");
    daemon.install_taxonomy();
    let filings = [
        ("C010477", FILING.to_owned()),
        // Line 8 left out: not a zero, so this page cannot be added up.
        (
            "C010478",
            variant("C010478", "IncomeTaxAllowance", "8625", None),
        ),
        // Line 9 three dollars lower, then five hundred.
        (
            "C010479",
            variant("C010479", "CostOfService", "237552", Some("237549")),
        ),
        (
            "C010480",
            variant("C010480", "CostOfService", "237552", Some("237052")),
        ),
    ];
    for (company, filing) in &filings {
        let (exit, reply) = daemon.ingest(filing, company, 2025, &[]);
        assert_eq!(exit, ExitCode::Ok, "{company}: {reply:?}");
    }

    let (exit, reply) = screen(
        &mut daemon,
        &[("company_id", text("C010478")), ("year", number(2025))],
    );
    assert_ne!(exit, ExitCode::Ok);
    let why = refusal(&reply);
    assert!(
        why.contains("IncompletePage700") && why.contains("line 8 blank"),
        "{why}"
    );
    assert_eq!(
        at(&reply, &["data", "blank_lines"]),
        &JsonValue::Array(vec![text("8")])
    );
    assert_eq!(
        at(&reply, &["data", "computed_total_cents"]),
        &JsonValue::Null
    );

    let whole = |daemon: &mut Daemon, extra: &[(&str, JsonValue)]| {
        let mut args = vec![("year", number(2025))];
        args.extend_from_slice(extra);
        let (exit, reply) = screen(daemon, &args);
        assert_eq!(exit, ExitCode::Ok, "{reply:?}");
        reply
    };
    let order = |reply: &JsonValue| -> Vec<(String, JsonValue)> {
        list(at(reply, &["data", "rows"]))
            .iter()
            .map(|row| {
                (
                    at(row, &["company_id"]).as_str().unwrap().to_owned(),
                    at(row, &["residual_cents"]).clone(),
                )
            })
            .collect()
    };
    let named = |company: &str, residual: Option<&str>| {
        (company.to_owned(), residual.map_or(JsonValue::Null, text))
    };
    let reply = whole(&mut daemon, &[]);
    assert_eq!(
        order(&reply),
        [
            named("C010480", Some("50007")),
            named("C010479", Some("307")),
            named("C010478", None),
            named("C010477", Some("7")),
        ]
    );
    let counts = |reply: &JsonValue| {
        [
            "companies",
            "filings",
            "complete",
            "complete_within_one_dollar",
        ]
        .map(|key| at(reply, &["data", key]).clone())
    };
    assert_eq!(counts(&reply), [4, 4, 3, 1].map(number));
    assert_eq!(
        at(&reply, &["data", "blank_line_counts"]),
        &JsonValue::Object(BTreeMap::from([("L8".into(), number(1))]))
    );
    assert_eq!(at(&reply, &["data", "next_offset"]), &JsonValue::Null);

    // C010480 files again and gets line 9 right. The first anchor still shows the first filing.
    let first = at(&reply, &["anchor"]).clone();
    let corrected = FILING.replace("C010477", "C010480");
    let (exit, stored) = daemon.ingest(&corrected, "C010480", 2025, &[]);
    assert_eq!(exit, ExitCode::Ok, "{stored:?}");
    let now = whole(&mut daemon, &[]);
    assert_eq!(counts(&now), [4, 5, 3, 2].map(number));
    assert_eq!(order(&now)[0], named("C010479", Some("307")));
    let (exit, one) = screen(
        &mut daemon,
        &[("company_id", text("C010480")), ("year", number(2025))],
    );
    assert_eq!(exit, ExitCode::Ok, "{one:?}");
    assert_eq!(at(&one, &["data", "residual_cents"]), &text("7"));
    let others = list(at(&one, &["data", "other_stored_filings"]));
    assert_eq!(others.len(), 1);
    assert_eq!(at(&others[0], &["residual_cents"]), &text("50007"));

    let mut paged = Vec::new();
    let mut offset = Some(0);
    while let Some(from) = offset {
        let page = whole(
            &mut daemon,
            &[
                ("as_of", first.clone()),
                ("limit", number(3)),
                ("row_offset", number(from)),
            ],
        );
        paged.extend(order(&page));
        offset = (0..=4).find(|n| at(&page, &["data", "next_offset"]) == &number(*n));
        assert!(paged.len() <= 4);
    }
    assert_eq!(paged, order(&reply));
}

fn restated(daemon: &mut Daemon, args: &[(&str, JsonValue)]) -> (ExitCode, JsonValue) {
    let mut all = vec![("recipe", text("page700_restated")), ("year", number(2024))];
    all.extend_from_slice(args);
    screen(daemon, &all)
}
/// NuStar's filing under another company's name, with some amounts changed.
fn nustar(filing: &str, company: &str, changes: &[(&str, &str)]) -> String {
    let mut filing = filing.replace("C000069", company);
    for (filed, instead) in changes {
        assert_eq!(filing.matches(&format!(">{filed}<")).count(), 1, "{filed}");
        filing = filing.replace(&format!(">{filed}<"), &format!(">{instead}<"));
    }
    filing
}
type LineRow = (String, JsonValue, JsonValue, JsonValue);
fn lines(row: &JsonValue) -> Vec<LineRow> {
    list(at(row, &["lines"]))
        .iter()
        .map(|line| {
            (
                at(line, &["line"]).as_str().unwrap().to_owned(),
                at(line, &["filed"]).clone(),
                at(line, &["next_filing"]).clone(),
                at(line, &["change"]).clone(),
            )
        })
        .collect()
}

#[test]
fn the_next_filing_shows_what_a_company_changed_about_the_year_before() {
    let mut daemon = Daemon::open("restated-one");
    daemon.install_taxonomy();
    daemon.install_taxonomy_of_2024();
    let nustar_only = [("company_id", text("C000069"))];
    // The later filing first: the order they are stored in does not matter.
    let (exit, reply) = daemon.ingest(NUSTAR_2025, "C000069", 2025, &[]);
    assert_eq!(exit, ExitCode::Ok, "{reply:?}");
    let (exit, reply) = restated(&mut daemon, &nustar_only);
    assert_ne!(exit, ExitCode::Ok);
    assert!(refusal(&reply).contains("NoStoredPage700"), "{reply:?}");
    let (exit, reply) = daemon.ingest(NUSTAR_2024, "C000069", 2024, &[]);
    assert_eq!(exit, ExitCode::Ok, "{reply:?}");

    // Both sides are from Catalyst's separate extract of the two filings.
    let expected: Vec<LineRow> = [
        ("1", "91882725", "87070573", "-4812152"),
        ("2", "14046189", "15560150", "1513961"),
        ("3", "655041", "488855", "-166186"),
        ("4", "2885625", "4999820", "2114195"),
        ("7c", "26676280", "48942333", "22266053"),
        ("9", "136152809", "157061731", "20908922"),
        ("10", "171526160", "171526160", "0"),
        ("11", "61822055", "61822055", "0"),
        ("12", "18680008015", "18680008015", "0"),
    ]
    .map(|(line, filed, next, change)| (line.to_owned(), text(filed), text(next), text(change)))
    .into();
    let (exit, reply) = restated(&mut daemon, &nustar_only);
    assert_eq!(exit, ExitCode::Ok, "{reply:?}");
    let data = at(&reply, &["data"]);
    assert_eq!(lines(data), expected);
    assert_eq!(at(data, &["changed_lines"]), &number(6));
    assert_eq!(at(data, &["status"]), &text("screen-only"));

    // What the company filed for 2024 is still what the other screen and the next year read.
    let (_, reply) = screen(
        &mut daemon,
        &[nustar_only[0].clone(), ("year", number(2024))],
    );
    assert_eq!(
        at(&reply, &["data", "filed_line9_cents"]),
        &text("13615280900")
    );
    let (exit, reply) = screen(&mut daemon, &[("year", number(2025))]);
    assert_eq!(exit, ExitCode::Ok, "{reply:?}");
    assert_eq!(at(&reply, &["data", "filings"]), &number(1));
    assert_eq!(
        at(
            &list(at(&reply, &["data", "rows"]))[0],
            &["filed_line9_cents"]
        ),
        &text("14587272900")
    );

    // A corrected filing for 2025 that takes back the new cost of service is the one that counts.
    let corrected = nustar(NUSTAR_2025, "C000069", &[("157061731", "136152809")]);
    let (exit, reply) = daemon.ingest(&corrected, "C000069", 2025, &[]);
    assert_eq!(exit, ExitCode::Ok, "{reply:?}");
    let (exit, reply) = restated(&mut daemon, &nustar_only);
    assert_eq!(exit, ExitCode::Ok, "{reply:?}");
    assert_eq!(at(&reply, &["data", "changed_lines"]), &number(5));
    let (exit, replay) = daemon.call("replay.verify", BTreeMap::new());
    assert_eq!(exit, ExitCode::Ok, "{replay:?}");
}

#[test]
fn a_whole_year_lists_only_companies_whose_next_filing_changed_it() {
    let mut daemon = Daemon::open("restated-year");
    daemon.install_taxonomy();
    daemon.install_taxonomy_of_2024();
    let back = [
        ("87070573", "91882725"),
        ("15560150", "14046189"),
        ("488855", "655041"),
        ("4999820", "2885625"),
        ("48942333", "26676280"),
        ("157061731", "136152809"),
    ];
    // C000071 repeats 2024 unchanged but for 40 cents. C000072 changes only its revenue.
    let mut cents = back;
    cents[0].1 = "91882725.4";
    let mut revenue = back.to_vec();
    revenue.push(("171526160", "171526100"));
    let next = [
        ("C000069", NUSTAR_2025.to_owned()),
        ("C000071", nustar(NUSTAR_2025, "C000071", &cents)),
        ("C000072", nustar(NUSTAR_2025, "C000072", &revenue)),
    ];
    for company in ["C000069", "C000070", "C000071", "C000072"] {
        let filing = nustar(NUSTAR_2024, company, &[]);
        let (exit, reply) = daemon.ingest(&filing, company, 2024, &[]);
        assert_eq!(exit, ExitCode::Ok, "{company}: {reply:?}");
    }
    for (company, filing) in &next {
        let (exit, reply) = daemon.ingest(filing, company, 2025, &[]);
        assert_eq!(exit, ExitCode::Ok, "{company}: {reply:?}");
    }
    // A company with nothing stored for 2024 is not in the year at all.
    let (exit, reply) = daemon.ingest(FILING, "C010477", 2025, &[]);
    assert_eq!(exit, ExitCode::Ok, "{reply:?}");

    let (exit, reply) = restated(&mut daemon, &[]);
    assert_eq!(exit, ExitCode::Ok, "{reply:?}");
    let data = at(&reply, &["data"]);
    let counts = ["companies", "without_next_filing", "compared", "changed"];
    assert_eq!(
        counts.map(|key| at(data, &[key]).clone()),
        [4, 1, 3, 2].map(number)
    );
    let tally = |line: &str| {
        ["compared", "changed"].map(|key| at(data, &["line_counts", line, key]).clone())
    };
    assert_eq!(tally("L9"), [3, 1].map(number));
    assert_eq!(tally("L10"), [3, 1].map(number));
    assert_eq!(tally("L8"), [0, 0].map(number));
    let rows = list(at(data, &["rows"]));
    let companies: Vec<_> = rows.iter().map(|row| at(row, &["company_id"])).collect();
    assert_eq!(companies, [&text("C000069"), &text("C000072")]);
    assert_eq!(lines(&rows[0]).len(), 6);
    assert_eq!(
        lines(&rows[1]),
        [(
            "10".to_owned(),
            text("171526160"),
            text("171526100"),
            text("-60")
        )]
    );

    let (exit, reply) = restated(&mut daemon, &[("limit", number(1))]);
    assert_eq!(exit, ExitCode::Ok, "{reply:?}");
    assert_eq!(at(&reply, &["data", "next_offset"]), &number(1));
    for (company, title) in [("C000070", "NoNextFiling"), ("C010477", "NoStoredPage700")] {
        let (exit, reply) = restated(&mut daemon, &[("company_id", text(company))]);
        assert_ne!(exit, ExitCode::Ok);
        assert!(refusal(&reply).contains(title), "{company}: {reply:?}");
    }
    let (exit, reply) = restated(&mut daemon, &[("company_id", text("C000071"))]);
    assert_eq!(exit, ExitCode::Ok, "{reply:?}");
    assert_eq!(at(&reply, &["data", "changed_lines"]), &number(0));
    assert_eq!(lines(at(&reply, &["data"]))[0].3, text("0.4"));
}
