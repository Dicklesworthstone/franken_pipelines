//! BD-055: Page 520, the gas account, from real Form 2 filings read against the
//! four taxonomies FERC published for report years 2021 to 2025.
//!
//! The expected amounts were not read by this code: they come from Catalyst
//! Cooperative's separate extract of the same filing (PUDL `ferc2_xbrl`,
//! schedule 520).
#![forbid(unsafe_code)]

#[path = "support/form2.rs"]
mod form2;

use fpline_claim::FilingForm;
use fpline_filing::annual::{AnnualSchedule, typed_members};
use fpline_filing::extract::{ExtractionBatch, MappedValue};
use fpline_filing::ingest_codec::DecodedXbrlIngest;
use fpline_xbrl::sha256::sha256_bytes;
use std::collections::BTreeMap;

const MAINLINE: &str = "Kern River Gas Transmission Mainline and Common Facilities";
const LATERAL: &str = "Kern River High Desert Lateral";

/// Kern River's 2025 gas account: line, mainline Dth, High Desert Lateral Dth.
const FILED: [(&str, Option<i128>, Option<i128>); 13] = [
    ("l05.transmission_in", Some(688_493_905), Some(24_484_718)),
    ("l09.exchange_in", Some(1_934_325), Some(-104_232)),
    ("l10.imbalance_in", Some(-30_893), None),
    ("l13.shipper_fuel", Some(9_263_540), None),
    ("l14.shipper_lauf", Some(1_105_823), Some(19_992)),
    ("l15n.other_in_item", Some(340_607), None),
    ("l16.receipts", Some(701_107_307), Some(24_400_478)),
    ("l20.transmission_out", Some(688_493_905), Some(24_484_718)),
    ("l24.exchange_out", Some(1_514_269), Some(-104_594)),
    ("l25.imbalance_out", Some(18_971), None),
    ("l28.station_fuel", Some(9_630_485), None),
    ("l29n.other_out_item", Some(137_221), Some(-67)),
    ("l30.deliveries", Some(699_794_851), Some(24_380_057)),
];

/// Every amount read, by line and system.
fn amounts(batch: &ExtractionBatch<'_>) -> BTreeMap<(String, String), i128> {
    let mut found = BTreeMap::new();
    for cell in batch.cells() {
        let rule = batch
            .mapping()
            .rules()
            .iter()
            .find(|rule| rule.id() == cell.rule_id())
            .unwrap();
        let line = cell.rule_id().strip_prefix("f2.p520.").unwrap();
        for fact in cell.facts() {
            let members = typed_members(batch, rule, fact);
            let itemized = line.contains("n.") && line.ends_with("_item");
            assert_eq!(members.len(), if itemized { 2 } else { 1 }, "{line}");
            let MappedValue::Decimal(amount) = fact.require_usable().unwrap() else {
                panic!("{line} is not a number")
            };
            assert_eq!(amount.scale, 0, "{line}");
            let key = (line.to_owned(), members["SystemNameAxis"].to_owned());
            assert!(found.insert(key, amount.mantissa).is_none(), "{line}");
        }
    }
    found
}

fn kern_river_2025() -> String {
    form2::annual_filings()
        .into_iter()
        .find(|filing| (filing.year, filing.company.as_str()) == (2025, "C000962"))
        .unwrap()
        .text
}

fn read<'a>(filing: &'a str, files: &[Vec<u8>], company: &str) -> DecodedXbrlIngest<'a> {
    let schedule = AnnualSchedule::for_filing(filing, 2025).unwrap();
    let documents = schedule.documents(files).unwrap();
    let taxonomy = schedule.taxonomy(&documents).unwrap();
    schedule
        .read(
            &taxonomy,
            filing,
            sha256_bytes(filing.as_bytes()),
            company,
            true,
        )
        .unwrap()
}

#[test]
fn a_company_with_two_systems_is_read_as_filed_and_its_lines_add_up() {
    let filing = kern_river_2025();
    let decoded = read(&filing, &form2::package_files("2025-04-01"), "C000962");
    assert_eq!((decoded.form_kind, decoded.report_year), ("FORM-2", 2025));

    let read = amounts(&decoded.batch);
    let mut filed = BTreeMap::new();
    for (line, mainline, lateral) in FILED {
        for (system, amount) in [(MAINLINE, mainline), (LATERAL, lateral)] {
            if let Some(amount) = amount {
                filed.insert((line.to_owned(), system.to_owned()), amount);
            }
        }
    }
    for (system, lauf, total) in [
        (MAINLINE, 1_312_456, 701_107_307),
        (LATERAL, 20_421, 24_400_478),
    ] {
        filed.insert(("l32.lauf".to_owned(), system.to_owned()), lauf);
        filed.insert(("l34.total".to_owned(), system.to_owned()), total);
    }
    assert_eq!(read, filed);

    // Lines 3 to 15 are receipts and 18 to 29 deliveries.
    for system in [MAINLINE, LATERAL] {
        let sum = |lines: std::ops::RangeInclusive<u32>| -> i128 {
            let of_system = read.iter().filter(|((_, of), _)| of == system);
            of_system
                .filter(|((line, _), _)| lines.contains(&line[1..3].parse().unwrap()))
                .map(|(_, amount)| amount)
                .sum()
        };
        let line = |name: &str| read[&(name.to_owned(), system.to_owned())];
        assert_eq!(sum(3..=15), line("l16.receipts"));
        assert_eq!(sum(18..=29), line("l30.deliveries"));
        assert_eq!(line("l30.deliveries") + line("l32.lauf"), line("l34.total"));
    }
}

#[test]
fn each_report_year_uses_the_taxonomy_ferc_published_for_it() {
    for (years, version, documents) in [
        (vec![2021, 2022], "2022-01-01", 270),
        (vec![2023], "2023-04-01", 270),
        (vec![2024], "2024-04-01", 269),
        (vec![2025], "2025-04-01", 269),
    ] {
        let files = form2::package_files(version);
        for year in years {
            let schedule = AnnualSchedule::for_year(FilingForm::Form2, year).unwrap();
            assert_eq!(schedule.taxonomy_name(), format!("form2-{version}"));
            let found = schedule.documents(&files).unwrap();
            assert_eq!(found.len(), documents);
            schedule.taxonomy(&found).unwrap();
        }
        // One missing document is refused, not read around.
        let schedule = AnnualSchedule::for_year(FilingForm::Form2, 2025).unwrap();
        if version == "2025-04-01" {
            let error = schedule.documents(&files[1..]).err().unwrap();
            assert_eq!((error.code, error.title), (Some(242), "TaxonomyIncomplete"));
        }
    }
    for year in [2020, 2026] {
        let error = AnnualSchedule::for_year(FilingForm::Form2, year)
            .err()
            .unwrap();
        assert_eq!((error.code, error.title), (Some(201), "NoTaxonomyForYear"));
    }
}

#[test]
fn a_blank_total_and_another_company_are_refused() {
    let filing = kern_river_2025();
    let files = form2::package_files("2025-04-01");
    let schedule = AnnualSchedule::for_filing(&filing, 2025).unwrap();
    let documents = schedule.documents(&files).unwrap();
    let taxonomy = schedule.taxonomy(&documents).unwrap();
    let read = |text: &str, company: &str| {
        let result = schedule.read(
            &taxonomy,
            text,
            sha256_bytes(text.as_bytes()),
            company,
            true,
        );
        let error = result.err().unwrap();
        (error.code, error.title)
    };

    // Rename line 32 to a line this page does not have: its cell is then blank.
    let element = "ferc:GasAccountGasLossesAndGasUnaccountedForGasAccount";
    assert!(filing.contains(element));
    let blank = filing.replace(
        element,
        "ferc:QuantityOfNaturalGasReceivedByUtilityGasPurchases",
    );
    assert_eq!(read(&blank, "C000962"), (Some(270), "XbrlIncomplete"));
    assert_eq!(read(&filing, "C001060").1, "XbrlExtractionRefused");

    let neither = "<xbrl/>";
    let error = AnnualSchedule::for_filing(neither, 2025).err().unwrap();
    assert_eq!((error.code, error.title), (Some(201), "UnsupportedForm"));
}
