//! The shared Kahn calculation on the rows of FERC's two RM26-6 workbooks, against the answer cells
//! FERC filed.
//!
//! The rows come from `web/filings/oil-index.json`, which the website already uses through the same
//! `compute_kahn` compiled to wasm (`web/engine/src/index.rs`, `web/src/engine.test.ts`). That file
//! gives each workbook's eLibrary accession and SHA-256. It numbers pipelines by row, not by FERC CID.
//! This test does not read the workbook bytes. It is therefore not KA-RB-01: that needs BD-060's sealed
//! workbooks, the exact CID cohort and the logged run BD-076 names. What it adds is a native run of
//! the product kernel against FERC's own numbers in the crate's test suite. Today only a wasm build of
//! the website checks that.
//!
//! Each answer is held to two separate expectations:
//! - the filed cell as `oil-index.json` gives it, within 1e-12 percentage points. FERC's spreadsheet
//!   and this kernel both work in binary64. An exact reproduction of the method (Fractions, 60-digit
//!   fifth roots) is 5.3e-15 pp from the proposal cell and 9.4e-15 pp from the final one, so 1e-12
//!   allows for float noise and nothing else;
//! - the value BD-076's acceptance criteria state for that cell, within its 1e-9 pp tolerance.

use fpline_formats::json::{self, Value};
use fpline_ratebase::kahn::{KahnInput, KahnRow, QuantileConvention, compute_kahn};
use fpline_units::Rational;
use fpline_units::rational::parse_exact_decimal_rational;

const INDEX: &str = include_str!("../../../web/filings/oil-index.json");

struct Workbook {
    accession: String,
    ppi: (Rational, Rational),
    filed: f64,
    rows: Vec<[String; 5]>,
}

fn text(value: &Value) -> String {
    match value {
        Value::String(s) | Value::Number(s) => s.clone(),
        other => panic!("expected a string or number, found {other:?}"),
    }
}

fn items(value: &Value) -> &[Value] {
    match value {
        Value::Array(items) => items,
        other => panic!("expected an array, found {other:?}"),
    }
}

fn exact(raw: &str) -> Rational {
    parse_exact_decimal_rational(raw).unwrap_or_else(|()| panic!("not an exact decimal: {raw}"))
}

fn workbook(name: &str) -> Workbook {
    let document = json::parse(INDEX.as_bytes()).unwrap();
    let part = document.get(name).unwrap_or_else(|| panic!("no {name} workbook"));
    let field = |key: &str| part.get(key).unwrap_or_else(|| panic!("{name} has no {key}"));
    let ppi = items(field("ppi"));
    assert_eq!(ppi.len(), 2, "{name}: PPI-FG at the start and at the end");
    let rows = items(field("rows"))
        .iter()
        .map(|row| {
            let cells: Vec<String> = items(row).iter().map(text).collect();
            cells.try_into().unwrap_or_else(|cells: Vec<String>| panic!("{name}: row {cells:?}"))
        })
        .collect();
    Workbook {
        accession: text(field("accession")),
        ppi: (exact(&text(&ppi[0])), exact(&text(&ppi[1]))),
        filed: text(field("filed")).parse().unwrap(),
        rows,
    }
}

/// The website's mapping (`web/engine/src/index.rs`): row number as `C{n:06}`, then the first- and
/// last-year cost and barrel-miles.
fn input(book: &Workbook, rows: &[[String; 5]]) -> KahnInput {
    let rows = rows
        .iter()
        .map(|[id, cost0, cost1, miles0, miles1]| {
            let n: u32 = id.parse().unwrap();
            KahnRow::new(format!("C{n:06}"), exact(cost0), exact(cost1), exact(miles0), exact(miles1))
                .unwrap()
        })
        .collect();
    KahnInput::new(rows, book.ppi.0, book.ppi.1, QuantileConvention::Type7).unwrap()
}

/// Binary64 noise between two evaluations of the same formula, in percentage points.
const FLOAT_NOISE_PP: f64 = 1e-12;

#[test]
fn the_kahn_calculation_reproduces_both_rm26_answer_cells() {
    // (name, accession, eligible, retained, BD-076's stated answer in percentage points)
    for (name, accession, eligible, retained, stated) in [
        ("proposal", "20251120-3018", 196, 156, -1.423_294_048_624),
        ("final", "20260424-4000", 195, 155, -0.547_985_307_557),
    ] {
        let book = workbook(name);
        assert_eq!(book.accession, accession);
        assert_eq!(book.rows.len(), eligible, "{name}: rows in the file");
        let receipt = compute_kahn(&input(&book, &book.rows)).unwrap();
        assert_eq!(
            (receipt.eligible_count(), receipt.retained_count()),
            (eligible, retained),
            "{name}: eligible and retained between the 10th and 90th percentiles"
        );
        let answer = receipt.differential_pp().get();
        let filed = book.filed * 100.0;
        assert!(
            (answer - filed).abs() <= FLOAT_NOISE_PP,
            "{name}: {answer} pp against the filed cell's {filed} pp"
        );
        assert!(
            (answer - stated).abs() <= 1e-9,
            "{name}: {answer} is more than 1e-9 pp from BD-076's {stated}"
        );
    }
}

/// The website's control: the first pipeline's last-year cost times 1.2. That pipeline is inside the
/// 10th to 90th percentile band in both workbooks, so its growth enters both trimmed means. The exact
/// reproduction moves the answer by 4.998e-3 pp (proposal) and 5.071e-3 pp (final), and the band keeps
/// 156 and 155 rows.
#[test]
fn a_changed_cost_inside_the_band_moves_the_answer() {
    for (name, retained) in [("proposal", 156), ("final", 155)] {
        let book = workbook(name);
        let before = compute_kahn(&input(&book, &book.rows)).unwrap();
        let mut nudged = book.rows.clone();
        let [id, _, cost1, _, _] = &mut nudged[0];
        assert_eq!((id.as_str(), cost1.as_str()), ("1", "23123529"), "{name}: the first row");
        *cost1 = "27748234.8".to_owned(); // 23,123,529 x 1.2, exactly
        let after = compute_kahn(&input(&book, &nudged)).unwrap();
        assert_eq!(after.retained_count(), retained, "{name}");
        let moved = after.differential_pp().get() - before.differential_pp().get();
        assert!(moved > 4e-3 && moved < 6e-3, "{name}: moved {moved} pp");
    }
}
