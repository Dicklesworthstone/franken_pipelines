//! BD-055: Page 700 from a real Form 6 filing, read against FERC's own taxonomy.
//!
//! `data/fixtures/bd-055` holds the whole published package form-6-2025-04-01
//! and KPL Northern States' 2025 filing without the facts that name people. Its
//! README gives the sources. The expected amounts below were not read by this
//! code: they come from Catalyst Cooperative's separate extract of the same
//! filing (PUDL `ferc6_xbrl`, schedule 700).
#![forbid(unsafe_code)]

use fpline_claim::FilingForm;
use fpline_filing::annual::AnnualSchedule;
use fpline_filing::extract::{
    CellStatus, ExtractionBatch, ExtractionError, ExtractionRequest, MappedValue, extract_xbrl,
};
use fpline_filing::lexical::{Decimal, parse_decimal};
use fpline_filing::mapping::ConceptMap;
use fpline_time::CivilDate;
use fpline_xbrl::sha256::sha256_bytes;
use fpline_xbrl::taxonomy::{
    PinnedResource, PinnedTaxonomyPackage, TaxonomyLimits, TaxonomySet, package_manifest_sha256,
};
use fpline_xbrl::taxonomy_files::{DocumentList, DocumentListError};
use fpline_xbrl::xbrl::{PeriodDate, PeriodDateKind, XbrlPeriod};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const MAP_2025: &str =
    include_str!("../../../registries/ferc_xbrl_concepts/form6-p700-2025-04-01.toml");
const LIST_2025: &str =
    include_str!("../../../registries/ferc_xbrl_concepts/form6-2025-04-01.sha256");
const FILING: &[u8] = include_bytes!("../../../data/fixtures/bd-055/kpl-northern-states-2025.xbrl");

/// Rule, and the amount in Catalyst's extract of this filing.
const FILED: [(&str, &str); 10] = [
    ("f6.p700.l01.om", "166044"),
    ("f6.p700.l02.depr", "22173"),
    ("f6.p700.l03.afudc_depr", "174"),
    ("f6.p700.l04.def_earn_amort", "748"),
    ("f6.p700.l07c.total_return", "39788.07"),
    ("f6.p700.l08.income_tax", "8625"),
    ("f6.p700.l09.total_cos", "237552"),
    ("f6.p700.l10.total_rev", "323765"),
    ("f6.p700.l11.barrels", "8656818"),
    ("f6.p700.l12.barrel_miles", "66917203"),
];

fn read_folder(folder: &Path, files: &mut Vec<Vec<u8>>) {
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            read_folder(&path, files)
        } else {
            files.push(std::fs::read(&path).unwrap())
        }
    }
}
fn package_files() -> Vec<Vec<u8>> {
    let folder: PathBuf = [
        env!("CARGO_MANIFEST_DIR"),
        "../../data/fixtures/bd-055/form6-2025-04-01",
    ]
    .iter()
    .collect();
    let mut files = Vec::new();
    read_folder(&folder, &mut files);
    files
}
fn map(text: &str) -> ConceptMap {
    ConceptMap::load(text, sha256_bytes(text.as_bytes())).unwrap()
}
fn package<'a>(
    map: &'a ConceptMap,
    resources: &'a [PinnedResource<'a>],
) -> PinnedTaxonomyPackage<'a> {
    let pin = map.pin();
    PinnedTaxonomyPackage {
        package_id: &pin.package_id,
        version: &pin.version,
        entrypoint: &pin.entrypoint,
        resources,
        package_sha256: pin.package_sha256,
    }
}
fn with_taxonomy<T>(f: impl FnOnce(&TaxonomySet<'_>) -> T) -> T {
    let (map, list, files) = (
        map(MAP_2025),
        DocumentList::parse(LIST_2025).unwrap(),
        package_files(),
    );
    let resources = list.find(&files).unwrap();
    f(&TaxonomySet::load(&[package(&map, &resources)], TaxonomyLimits::default()).unwrap())
}
fn date(lexical: &str) -> PeriodDate {
    PeriodDate {
        lexical: lexical.into(),
        kind: PeriodDateKind::Date,
    }
}
fn request(year: i32) -> ExtractionRequest {
    ExtractionRequest {
        form: FilingForm::Form6,
        entity_scheme: "http://www.ferc.gov/CID".into(),
        entity_identifier: "C010477".into(),
        effective_on: CivilDate::new(2025, 12, 31).unwrap(),
        periods: BTreeMap::from([
            (
                "annual_duration".into(),
                XbrlPeriod::Duration {
                    start: date(&format!("{year}-01-01")),
                    end: date(&format!("{year}-12-31")),
                },
            ),
            (
                "year_end_instant".into(),
                XbrlPeriod::Instant(date(&format!("{year}-12-31"))),
            ),
        ]),
    }
}
fn extract<'a>(
    filing: &'a [u8],
    map: &ConceptMap,
    request: &ExtractionRequest,
) -> Result<ExtractionBatch<'a>, ExtractionError> {
    with_taxonomy(|taxonomy| extract_xbrl(filing, sha256_bytes(filing), taxonomy, map, request))
}
fn amount(batch: &ExtractionBatch<'_>, rule: &str) -> Decimal {
    let facts = batch.cell(rule).unwrap().require_present().unwrap();
    assert_eq!(facts.len(), 1, "{rule}");
    let MappedValue::Decimal(value) = facts[0].require_usable().unwrap() else {
        panic!("{rule} is not a decimal")
    };
    *value
}

#[test]
fn ferc_publishes_a_package_this_loader_accepts_whole() {
    with_taxonomy(|taxonomy| {
        let loaded = taxonomy.packages().next().unwrap();
        // Counted separately in Python over the same files.
        assert_eq!(
            (
                loaded.pins.len(),
                loaded.resources.len(),
                loaded.concepts.len()
            ),
            (163, 163, 2220)
        );
    });
}

#[test]
fn every_page_700_line_matches_the_separate_extract() {
    let map = map(MAP_2025);
    let batch = extract(FILING, &map, &request(2025)).unwrap();
    assert_eq!(map.rules().len(), FILED.len());
    for (rule, filed) in FILED {
        assert_eq!(
            amount(&batch, rule),
            parse_decimal(filed).unwrap(),
            "{rule}"
        );
    }
    batch.require_complete().unwrap();
}

#[test]
fn the_prior_year_column_is_a_different_answer() {
    // The same filing's column for 2024, from the same separate extract.
    let batch = extract(FILING, &map(MAP_2025), &request(2024)).unwrap();
    for (rule, filed) in [
        ("f6.p700.l07c.total_return", "41984.26"),
        ("f6.p700.l08.income_tax", "9319"),
        ("f6.p700.l09.total_cos", "329432"),
        ("f6.p700.l12.barrel_miles", "84479304"),
    ] {
        assert_eq!(
            amount(&batch, rule),
            parse_decimal(filed).unwrap(),
            "{rule}"
        );
    }
}

#[test]
fn the_year_before_is_read_with_the_report_years_taxonomy() {
    // NuStar's filing for 2025. Both columns are from Catalyst's separate extract;
    // for 2024 the company had filed a cost of service of 136,152,809.
    let filing = include_str!("../../../data/fixtures/bd-055/nustar-2025.xbrl");
    let schedule = AnnualSchedule::for_filing(filing, 2025).unwrap();
    let files = package_files();
    let documents = schedule.documents(&files).unwrap();
    let taxonomy = schedule.taxonomy(&documents).unwrap();
    let digest = sha256_bytes(filing.as_bytes());
    let own = schedule
        .read(&taxonomy, filing, digest, "C000069", false)
        .unwrap();
    let before = schedule
        .read_year_before(&taxonomy, filing, digest, "C000069")
        .unwrap()
        .unwrap();
    for (rule, year, year_before) in [
        ("f6.p700.l01.om", "76821695", "87070573"),
        ("f6.p700.l02.depr", "16379063", "15560150"),
        ("f6.p700.l03.afudc_depr", "533234", "488855"),
        ("f6.p700.l04.def_earn_amort", "5076123", "4999820"),
        ("f6.p700.l07c.total_return", "47062614", "48942333"),
        ("f6.p700.l09.total_cos", "145872729", "157061731"),
        ("f6.p700.l10.total_rev", "189086031", "171526160"),
        ("f6.p700.l11.barrels", "63694727", "61822055"),
        ("f6.p700.l12.barrel_miles", "19098049939", "18680008015"),
    ] {
        assert_eq!(amount(&own.batch, rule), parse_decimal(year).unwrap());
        assert_eq!(amount(&before, rule), parse_decimal(year_before).unwrap());
    }
    // The company left line 8 blank in both columns.
    for batch in [&own.batch, &before] {
        let tax = batch.cell("f6.p700.l08.income_tax").unwrap();
        assert_eq!(tax.status(), CellStatus::Absent);
    }
    assert!(
        schedule
            .read_year_before(&taxonomy, filing, digest, "C000070")
            .is_err()
    );
}

#[test]
fn a_line_left_out_of_the_filing_is_absent_and_never_zero() {
    let text = std::str::from_utf8(FILING).unwrap();
    let mut without = text.to_owned();
    while let Some(at) = without.find("<ferc:IncomeTaxAllowance") {
        let end = at
            + without[at..].find("</ferc:IncomeTaxAllowance>").unwrap()
            + "</ferc:IncomeTaxAllowance>".len();
        without.replace_range(at..end, "");
    }
    assert_ne!(without, text);
    let batch = extract(without.as_bytes(), &map(MAP_2025), &request(2025)).unwrap();
    assert_eq!(
        batch.cell("f6.p700.l08.income_tax").unwrap().status(),
        CellStatus::Absent
    );
    assert_eq!(batch.require_complete().unwrap_err().refusal_code, 270);
    assert_eq!(
        amount(&batch, "f6.p700.l09.total_cos"),
        parse_decimal("237552").unwrap()
    );
}

#[test]
fn a_finer_amount_is_rounded_only_as_far_as_its_filer_vouches_for() {
    let text = std::str::from_utf8(FILING).unwrap();
    let line = r#"decimals="0">39788.07</ferc:ReturnOnRateBase>"#;
    assert_eq!(text.matches(line).count(), 1);
    // Amounts as other companies filed them for this line, every one with decimals="0".
    for (decimals, filed, expected) in [
        ("0", "2718480.61468844", Some("2718480.614688")),
        ("0", "557089.0268265", Some("557089.026826")),
        ("0", "-690.4730952", Some("-690.473095")),
        ("-3", "28869.0107125", Some("28869.010712")),
        ("6", "0.0000005", Some("0.000000")),
        ("6", "0.0000015", Some("0.000002")),
        ("7", "2718480.6146884", None),
        ("INF", "2718480.6146884", None),
    ] {
        let changed = text.replace(
            line,
            &format!(r#"decimals="{decimals}">{filed}</ferc:ReturnOnRateBase>"#),
        );
        let batch = extract(changed.as_bytes(), &map(MAP_2025), &request(2025)).unwrap();
        let exact = amount(&batch, "f6.p700.l07c.total_return");
        assert_eq!(exact, parse_decimal(filed).unwrap(), "{filed}");
        let fact = &batch.cell("f6.p700.l07c.total_return").unwrap().facts()[0];
        let rounded = batch.at_stated_accuracy(fact, exact, 6);
        assert_eq!(
            rounded.map(|(value, text)| (value.mantissa, value.scale, text)),
            expected.map(|text| (parse_decimal(text).unwrap().mantissa, 6, filed)),
            "{filed} with decimals={decimals}"
        );
    }
}

#[test]
fn another_company_year_or_map_is_refused() {
    let current = map(MAP_2025);
    let mut other = request(2025);
    other.entity_identifier = "C010478".into();
    assert!(matches!(
        extract(FILING, &current, &other),
        Err(ExtractionError::IdentityMismatch)
    ));
    let mut earlier = request(2025);
    earlier.effective_on = CivilDate::new(2024, 12, 31).unwrap();
    assert!(matches!(
        extract(FILING, &current, &earlier),
        Err(ExtractionError::SchemaDrift(_))
    ));
    let placeholder = map(include_str!(
        "../../../registries/ferc_xbrl_concepts/2025-v0.toml"
    ));
    assert!(matches!(
        extract(FILING, &placeholder, &request(2025)),
        Err(ExtractionError::SchemaDrift(_))
    ));
}

#[test]
fn a_missing_or_altered_document_is_named() {
    let list = DocumentList::parse(LIST_2025).unwrap();
    let mut files = package_files();
    let core = "https://eCollection.ferc.gov/taxonomy/form6/2025-04-01/ferc-core_2025-04-01.xsd";
    let digest = list.documents().find(|(uri, _)| *uri == core).unwrap().1;
    let at = files
        .iter()
        .position(|bytes| sha256_bytes(bytes) == digest)
        .unwrap();
    let last = files[at].len() - 1;
    files[at][last] ^= 1;
    assert_eq!(
        list.find(&files),
        Err(DocumentListError::Missing(vec![core.into()]))
    );
    files.swap_remove(at);
    assert_eq!(
        list.find(&files),
        Err(DocumentListError::Missing(vec![core.into()]))
    );
}

#[test]
fn each_years_map_pins_its_own_document_list() {
    for (map_text, list_text, version, years) in [
        (
            include_str!("../../../registries/ferc_xbrl_concepts/form6-p700-2022-01-01.toml"),
            include_str!("../../../registries/ferc_xbrl_concepts/form6-2022-01-01.sha256"),
            "2022-01-01",
            2021..=2022,
        ),
        (
            include_str!("../../../registries/ferc_xbrl_concepts/form6-p700-2023-04-01.toml"),
            include_str!("../../../registries/ferc_xbrl_concepts/form6-2023-04-01.sha256"),
            "2023-04-01",
            2023..=2023,
        ),
        (
            include_str!("../../../registries/ferc_xbrl_concepts/form6-p700-2024-04-01.toml"),
            include_str!("../../../registries/ferc_xbrl_concepts/form6-2024-04-01.sha256"),
            "2024-04-01",
            2024..=2024,
        ),
        (MAP_2025, LIST_2025, "2025-04-01", 2025..=2025),
    ] {
        let map = map(map_text);
        let list = DocumentList::parse(list_text).unwrap();
        // The pin covers addresses and hashes, so the documents are not needed.
        let resources: Vec<_> = list
            .documents()
            .map(|(uri, sha256)| PinnedResource {
                uri,
                bytes: &[],
                sha256,
            })
            .collect();
        assert_eq!(
            package_manifest_sha256(&package(&map, &resources)).unwrap(),
            map.pin().package_sha256
        );
        let entry = list
            .documents()
            .find(|(uri, _)| *uri == map.pin().entrypoint)
            .unwrap();
        assert_eq!(entry.1, map.pin().entrypoint_sha256);
        assert_eq!(map.pin().version, version);
        assert_eq!(map.rules().len(), 10);
        for year in 2020..=2027 {
            assert_eq!(
                map.applies_on(CivilDate::new(year, 12, 31).unwrap()),
                years.contains(&year),
                "{version} {year}"
            );
        }
    }
}

#[test]
fn a_malformed_document_list_is_refused_at_its_line() {
    let line = LIST_2025.lines().next().unwrap();
    assert_eq!(DocumentList::parse(""), Err(DocumentListError::Empty));
    for (text, at) in [
        (format!("{line}\n{line}\n"), 2),
        (format!("{line}\nabc  https://example.test/a.xsd\n"), 2),
        (line.replacen("  ", " ", 1), 1),
        (format!("{line} extra"), 1),
    ] {
        assert_eq!(
            DocumentList::parse(&text),
            Err(DocumentListError::Line(at)),
            "{text}"
        );
    }
}
