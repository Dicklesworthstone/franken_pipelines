//! BD-083: the Page 520 census over every annual Form 2 that FERC published for
//! 2021 to 2025, read by this project's own extractor.
//!
//! The filings are the ones in `data/fixtures/bd-055/form2`: all 553, cut down to
//! their gas-account facts. This reproduces the frozen tallies from filed bytes.
//! It is not the KA-RB-04 gate run, which has to use filings that the daemon's
//! own harvesters captured.
#![forbid(unsafe_code)]

#[path = "../../fpline-filing/tests/support/form2.rs"]
mod form2;

use fpline_claim::{FilingDimensionValue, FilingForm, ScopeId, SourceSha256};
use fpline_core::hash::hash;
use fpline_filing::annual::{AnnualSchedule, typed_members};
use fpline_filing::extract::{ExtractionBatch, MappedValue};
use fpline_ratebase::census::comparison::FROZEN_2021_2025;
use fpline_ratebase::census::*;
use fpline_time::Instant;
use fpline_units::Rational;
use fpline_xbrl::sha256::sha256_bytes;
use std::collections::{BTreeMap, BTreeSet};

const ZERO: Rational = Rational::from_integer(0);

fn source(digest: [u8; 32]) -> SourceSha256 {
    let hex: String = digest.iter().map(|byte| format!("{byte:02x}")).collect();
    SourceSha256::parse_hex(&hex).unwrap()
}

/// One line of the page for one system.
fn line(batch: &ExtractionBatch<'_>, rule: &str, system: &str, file: &str) -> FiledDth {
    let map = batch.mapping();
    let definition = map.rules().iter().find(|r| r.id() == rule).unwrap();
    let mut found = FiledDth::Absent;
    for filed in batch.cell(rule).unwrap().facts() {
        if typed_members(batch, definition, filed)["SystemNameAxis"] != system {
            continue;
        }
        assert_eq!(found, FiledDth::Absent, "{file} files {rule} twice");
        let fact = hash(format!("{file} {}", filed.fact_index()).as_bytes());
        found = match filed.require_usable().unwrap() {
            MappedValue::Nil | MappedValue::Blank => FiledDth::Nil { fact },
            MappedValue::Decimal(amount) => FiledDth::Value {
                dth: Rational::new(amount.mantissa, 10u128.pow(u32::from(amount.scale))).unwrap(),
                fact,
            },
            other => panic!("{file} {rule}: {other:?}"),
        };
    }
    found
}

/// What one system's lines come to: receipts on lines 3 to 15, deliveries on 18
/// to 29. A filer who gives line 15 or 29 and also its items has said it twice.
fn listed(batch: &ExtractionBatch<'_>, system: &str) -> [Rational; 2] {
    let mut lines: BTreeMap<&str, Rational> = BTreeMap::new();
    for cell in batch.cells() {
        let mut rules = batch.mapping().rules().iter();
        let rule = rules.find(|r| r.id() == cell.rule_id()).unwrap();
        for filed in cell.facts() {
            if typed_members(batch, rule, filed)["SystemNameAxis"] == system
                && let MappedValue::Decimal(amount) = filed.require_usable().unwrap()
            {
                let scale = 10u128.pow(u32::from(amount.scale));
                let dth = Rational::new(amount.mantissa, scale).unwrap();
                let sum = lines.entry(rule.address().line.as_str()).or_insert(ZERO);
                *sum = sum.checked_add(dth).unwrap();
            }
        }
    }
    [(3, 15), (18, 29)].map(|(first, last)| {
        let counted = lines.iter().filter(|(line, _)| match line.split_once('.') {
            None => (first..=last).contains(&line.parse::<u32>().unwrap()),
            Some((total, _)) => {
                (first..=last).contains(&total.parse::<u32>().unwrap())
                    && !lines.contains_key(total)
            }
        });
        counted.fold(ZERO, |sum, (_, dth)| sum.checked_add(*dth).unwrap())
    })
}

/// One census row for each system in each of a year's filings, with what its lines come to.
fn rows_of(year: i32, filings: &[form2::AnnualFiling]) -> Vec<(Page520Filing, [Rational; 2])> {
    let schedule = AnnualSchedule::for_year(FilingForm::Form2, year).unwrap();
    let name = schedule.taxonomy_name();
    let files = form2::package_files(name.strip_prefix("form2-").unwrap());
    let documents = schedule.documents(&files).unwrap();
    let taxonomy = schedule.taxonomy(&documents).unwrap();

    let mut rows = Vec::new();
    for filing in filings.iter().filter(|filing| filing.year == year) {
        let digest = sha256_bytes(filing.text.as_bytes());
        let decoded = schedule
            .read(&taxonomy, &filing.text, digest, &filing.company, false)
            .unwrap_or_else(|error| panic!("{}: {}", filing.file, error.message));
        let batch = &decoded.batch;
        let mut systems = BTreeSet::new();
        for cell in batch.cells() {
            let rule = batch.mapping().rules().iter();
            let rule = rule.clone().find(|r| r.id() == cell.rule_id()).unwrap();
            for fact in cell.facts() {
                systems.insert(typed_members(batch, rule, fact)["SystemNameAxis"]);
            }
        }
        for system in systems {
            let line = |rule| line(batch, rule, system, &filing.file);
            let row = Page520Filing {
                key: CensusKey {
                    cid: ScopeId::parse(&filing.company).unwrap(),
                    year,
                    system: FilingDimensionValue::Typed(system.to_owned()),
                },
                filing_id: ScopeId::parse(&filing.published.to_string()).unwrap(),
                published: Instant::from_unix_seconds(filing.published),
                source: source(digest),
                total_or_default_member: false,
                receipts_16: line("f2.p520.l16.receipts"),
                deliveries_30: line("f2.p520.l30.deliveries"),
                lauf_32: line("f2.p520.l32.lauf"),
                filed_total_34: line("f2.p520.l34.total"),
            };
            rows.push((row, listed(batch, system)));
        }
    }
    rows
}

#[test]
fn every_annual_form_2_gives_the_frozen_census() {
    let filings = form2::annual_filings();
    assert_eq!(filings.len(), 553);
    let filings = &filings;
    let read: Vec<(Page520Filing, [Rational; 2])> = std::thread::scope(|scope| {
        let years: Vec<_> = (2021..=2025)
            .map(|year| scope.spawn(move || rows_of(year, filings)))
            .collect();
        let rows = years.into_iter().flat_map(|year| year.join().unwrap());
        rows.collect()
    });
    let rows: Vec<_> = read.iter().map(|(row, _)| row.clone()).collect();

    let label = |text: &str| source(sha256_bytes(text.as_bytes()));
    let pins = CensusPins {
        snapshot: label("page520-filings.zip"),
        linkbase: label("form2-p520 maps"),
        tolerance_row: label("max(1 Dth, 1e-6 of line 16)"),
    };
    let latest = filings.iter().map(|filing| filing.published).max().unwrap();
    let census = run_page520(&rows, Instant::from_unix_seconds(latest), pins).unwrap();

    let size = |tally: &CensusTally| (tally.matched.len(), tally.denominator.len());
    assert_eq!(
        size(&census.filed_arithmetic),
        FROZEN_2021_2025.filed_arithmetic
    );
    assert_eq!(
        size(&census.complete_receipts),
        FROZEN_2021_2025.complete_receipts
    );
    assert_eq!(
        size(&census.zero_fill_receipts),
        FROZEN_2021_2025.zero_fill_receipts
    );
    assert_eq!(
        census.missing_line_32.len(),
        FROZEN_2021_2025.missing_line_32
    );
    assert_eq!(
        census.missing_line_30.len(),
        FROZEN_2021_2025.missing_line_30
    );

    let positive = |row: &CensusRow| row.receipts_state == ReceiptsState::Positive;
    assert_eq!(census.rows.len(), 557);
    assert_eq!(
        census.rows.values().filter(|row| positive(row)).count(),
        537
    );

    // The reader misses no line: each filer's own lines come to its own totals.
    // Pine Prairie files every line under a system of its own, so its receipts
    // stand alone in 2021 to 2023.
    let mut apart = [BTreeSet::new(), BTreeSet::new()];
    for (row, listed) in &read {
        let chosen = &census.rows[&row.key];
        if chosen.filing != *row || !positive(chosen) {
            continue;
        }
        for (side, total) in [row.receipts_16, row.deliveries_30].into_iter().enumerate() {
            let Some(total) = total.amount() else {
                continue;
            };
            let gap = listed[side].checked_sub(total).unwrap();
            if gap.numerator().unsigned_abs() > gap.denominator() {
                apart[side].insert((row.key.cid.as_str(), row.key.year));
            }
        }
    }
    let pine_prairie = [2021, 2022, 2023].map(|year| ("C001058", year));
    assert_eq!(apart, [BTreeSet::from(pine_prairie), BTreeSet::new()]);

    // Vector's 2025 receipts and its total differ by far more than rounding.
    let vector = census
        .rows
        .iter()
        .find(|(key, _)| (key.cid.as_str(), key.year) == ("C001209", 2025))
        .unwrap();
    let amounts = [vector.1.filing.receipts_16, vector.1.filing.filed_total_34];
    let [Some(receipts), Some(total)] = amounts.map(FiledDth::amount) else {
        panic!("Vector files both lines")
    };
    let gap = receipts.checked_sub(total).unwrap();
    assert_eq!(gap.numerator().abs(), 138_298_067);
    assert!(!census.complete_receipts.matched.contains(vector.0));
}
