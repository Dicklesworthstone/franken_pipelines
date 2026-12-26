//! The page 520 census over every Form 2 page 520 row the website carries for 2024 and 2025.
//!
//! The rows come from `web/filings/gas-accounts.json`, read from PUDL's archives of FERC's Form 2 XBRL
//! (Zenodo 10.5281/zenodo.23296841). The file gives each archive's SHA-256 and numbers companies
//! rather than naming CIDs. The website runs the same `run_page520` as wasm (`web/engine/src/index.rs`,
//! `web/src/engine.test.ts`), and this test uses the same mapping, natively.
//!
//! The expected counts were derived separately, by applying the BD-083 review's standard-library
//! census rules to the same rows. That code shares nothing with this crate:
//! - the latest filing per company, year and system published at or before the cut;
//! - tolerance max(1 Dth, receipts / 1e6);
//! - complete means lines 30 and 32 are both present.
//!
//! This is not KA-RB-04, which BD-083's `ka_rb_04_real_filings` covers on the filed XBRL itself.

use fpline_claim::{FilingDimensionValue, ScopeId, SourceSha256};
use fpline_core::hash::hash;
use fpline_formats::json::{self, Value};
use fpline_ratebase::census::{CensusKey, CensusPins, CensusResult, FiledDth, Page520Filing, run_page520};
use fpline_time::Instant;
use fpline_units::rational::parse_exact_decimal_rational;

const ROWS: &str = include_str!("../../../web/filings/gas-accounts.json");
/// 2027-01-01T00:00:00Z and 2026-01-01T00:00:00Z.
const CUT_2027: i64 = 1_798_761_600;
const CUT_2026: i64 = 1_767_225_600;

fn text(value: &Value) -> &str {
    match value {
        Value::String(s) | Value::Number(s) => s,
        other => panic!("expected a string or number, found {other:?}"),
    }
}

fn items(value: &Value) -> &[Value] {
    match value {
        Value::Array(items) => items,
        other => panic!("expected an array, found {other:?}"),
    }
}

/// The website's mapping: company number, system number, year, filing time, then lines 16, 30, 32
/// and 34, empty where nothing was filed.
fn filings() -> Vec<Page520Filing> {
    let document = json::parse(ROWS.as_bytes()).unwrap();
    let archive = text(document.get("files").unwrap().get("ferc2-xbrl-2025.zip").unwrap());
    let source = SourceSha256::parse_hex(archive).unwrap();
    items(document.get("rows").unwrap())
        .iter()
        .map(|row| {
            let cells: Vec<&str> = items(row).iter().map(text).collect();
            let [cid, system, year, published, l16, l30, l32, l34] = cells[..] else {
                panic!("expected eight fields: {cells:?}");
            };
            let line = cells.join(",");
            let cell = |number: &str, raw: &str| {
                if raw.is_empty() {
                    FiledDth::Absent
                } else {
                    FiledDth::Value {
                        dth: parse_exact_decimal_rational(raw).unwrap(),
                        fact: hash(format!("{line}#{number}").as_bytes()),
                    }
                }
            };
            let cid: u32 = cid.parse().unwrap();
            Page520Filing {
                key: CensusKey {
                    cid: ScopeId::parse(&format!("C{cid:06}")).unwrap(),
                    year: year.parse().unwrap(),
                    system: FilingDimensionValue::Typed(format!("system {system}")),
                },
                filing_id: ScopeId::parse(&format!("f{published}")).unwrap(),
                published: Instant::from_unix_seconds(published.parse().unwrap()),
                source,
                total_or_default_member: false,
                receipts_16: cell("16", l16),
                deliveries_30: cell("30", l30),
                lauf_32: cell("32", l32),
                filed_total_34: cell("34", l34),
            }
        })
        .collect()
}

fn census(cut: i64) -> CensusResult {
    let pin = |label: &str| SourceSha256::parse_hex(&hash(label.as_bytes()).to_hex()).unwrap();
    let pins = CensusPins {
        snapshot: SourceSha256::parse_hex(text(
            json::parse(ROWS.as_bytes()).unwrap().get("files").unwrap().get("ferc2-xbrl-2025.zip").unwrap(),
        ))
        .unwrap(),
        linkbase: pin("ferc-form-2 page 520 linkbase"),
        tolerance_row: pin("max(1 Dth, 1e-6 of receipts)"),
    };
    run_page520(&filings(), Instant::from_unix_seconds(cut), pins).unwrap()
}

fn counts(result: &CensusResult) -> (usize, (usize, usize), (usize, usize), usize) {
    (
        result.rows.len(),
        (result.filed_arithmetic.matched.len(), result.filed_arithmetic.denominator.len()),
        (result.complete_receipts.matched.len(), result.complete_receipts.denominator.len()),
        result.missing_line_32.len(),
    )
}

#[test]
fn every_2024_and_2025_page_520_row_gives_the_independent_counts() {
    assert_eq!(filings().len(), 223, "rows in the file");
    assert_eq!(counts(&census(CUT_2027)), (216, (205, 205), (198, 205), 11));
}

#[test]
fn nothing_filed_after_the_cut_is_counted() {
    let early = census(CUT_2026);
    assert_eq!(counts(&early), (109, (104, 104), (101, 104), 5));
    assert!(early.rows.keys().all(|key| key.year == 2024));
    assert!(early.rows.values().all(|row| row.filing.published.unix_seconds() <= CUT_2026));
}
