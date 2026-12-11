//! Source percentile ranges and cached intermediate observations. This module
//! does not evaluate Excel formulas or assign a tolerance to cached decimals.
use super::CapturedOutputs;
use crate::kahn::{MAX_KAHN_ROWS, QuantileWitness};
use crate::workpaper::{WorkbookCell, WorkbookDecimal, WorkbookText, WorkpaperView};
use fpline_units::Rational;
use std::collections::BTreeSet;

/// Calculation minus the exact cached decimal. Cache precision is not an
/// acceptance tolerance; small nonzero residuals remain visible diagnostics.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CacheResidual {
    Exact(Rational),
    OutsideExactRange,
}

#[derive(Debug)]
pub struct CapturedGrowthComparison<'a> {
    pub cid: &'a str,
    pub workbook: &'a WorkbookDecimal,
    pub calculated_growth: Rational,
    pub signed_residual: CacheResidual,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PercentileCohortComparison {
    /// A legacy map supplies no per-CID growth-cell coordinates.
    MissingGrowthCells,
    /// A named, external, indirect, unbounded or otherwise unsupported range
    /// is retained in the formula but cannot establish this cohort.
    UnsupportedRange,
    Compared {
        /// Mapped growth cells omitted from the actual percentile expression.
        missing: BTreeSet<WorkbookCell>,
        /// Cells selected by the expression outside the mapped growth cohort.
        unexpected: BTreeSet<WorkbookCell>,
    },
}
impl PercentileCohortComparison {
    pub fn matches(&self) -> bool {
        matches!(self, Self::Compared { missing, unexpected }
            if missing.is_empty() && unexpected.is_empty())
    }
}

#[derive(Debug)]
pub struct CapturedPercentileComparison<'a> {
    pub formula: &'a WorkbookText,
    pub workbook: &'a WorkbookDecimal,
    pub calculated: &'a QuantileWitness,
    pub signed_residual: CacheResidual,
    pub cohort: PercentileCohortComparison,
}

#[derive(Debug)]
pub struct PercentileReplay<'a> {
    /// CID order; empty only when the reviewed map lacks growth coordinates.
    pub growth: Vec<CapturedGrowthComparison<'a>>,
    pub lower: CapturedPercentileComparison<'a>,
    pub upper: CapturedPercentileComparison<'a>,
}
impl PercentileReplay<'_> {
    /// Both source expressions must cover exactly the complete eligible growth
    /// cell set. This proves neither the formulas in those cells nor custody.
    pub fn cohort_matches(&self) -> bool {
        self.lower.cohort.matches() && self.upper.cohort.matches()
    }
}

pub(super) fn compare<'a>(view: &'a WorkpaperView, outputs: &'a CapturedOutputs) -> PercentileReplay<'a> {
    let cells = outputs.growth.as_ref().map(|rows| {
        rows.values().map(|value| value.cell().clone()).collect::<BTreeSet<_>>()
    });
    let growth = outputs.growth.as_ref().map_or_else(Vec::new, |observed| {
        view.receipt().rows().iter().map(|row| {
            let workbook = observed.get(row.row().cid()).expect("admission covers every eligible CID");
            CapturedGrowthComparison {
                cid: row.row().cid(), workbook, calculated_growth: row.growth(),
                signed_residual: residual(row.growth(), workbook.value()),
            }
        }).collect()
    });
    let quantile = |formula: &'a WorkbookText, workbook: &'a WorkbookDecimal, calculated: &'a QuantileWitness| {
        let cohort = match &cells {
            None => PercentileCohortComparison::MissingGrowthCells,
            Some(expected) => match percentile_cells(formula) {
                None => PercentileCohortComparison::UnsupportedRange,
                Some(observed) => PercentileCohortComparison::Compared {
                    missing: expected.difference(&observed).cloned().collect(),
                    unexpected: observed.difference(expected).cloned().collect(),
                },
            },
        };
        let signed_residual = calculated.exact_value()
            .map_or(CacheResidual::OutsideExactRange, |actual| residual(actual, workbook.value()));
        CapturedPercentileComparison { formula, workbook, calculated, signed_residual, cohort }
    };
    PercentileReplay {
        growth,
        lower: quantile(&view.spec().quantiles.lower_formula, &outputs.lower_quantile,
            view.receipt().lower_quantile()),
        upper: quantile(&view.spec().quantiles.upper_formula, &outputs.upper_quantile,
            view.receipt().upper_quantile()),
    }
}

fn residual(actual: Rational, recorded: Rational) -> CacheResidual {
    actual.checked_sub(recorded)
        .map_or(CacheResidual::OutsideExactRange, CacheResidual::Exact)
}

/// Resolve one bounded rectangular A1 range, with optional absolute markers
/// and an optional local sheet qualifier. The adapter has already checked the
/// function name and literal probability. No name/indirection guessing occurs.
fn percentile_cells(formula: &WorkbookText) -> Option<BTreeSet<WorkbookCell>> {
    let (_, args) = formula.raw().trim().strip_prefix('=')?.split_once('(')?;
    let (range, _) = args.strip_suffix(')')?.rsplit_once(',')?;
    let range = range.trim();
    let (sheet, range) = if let Some(quoted) = range.strip_prefix('\'') {
        let mut sheet = String::new();
        let mut chars = quoted.char_indices().peekable();
        let end = loop {
            let (offset, c) = chars.next()?;
            if c != '\'' {
                sheet.push(c);
            } else if chars.peek().is_some_and(|(_, next)| *next == '\'') {
                chars.next();
                sheet.push('\'');
            } else {
                break offset + c.len_utf8();
            }
        };
        let range = quoted[end..].trim_start().strip_prefix('!')?.trim();
        (sheet, range)
    } else if let Some((sheet, range)) = range.split_once('!') {
        let sheet = sheet.trim();
        // Excel requires quoting for special characters in a sheet name.
        if sheet.is_empty() || !sheet.chars().all(|c| c.is_alphanumeric() || matches!(c, '_' | '.')) {
            return None;
        }
        (sheet.to_owned(), range.trim())
    } else {
        (formula.cell().sheet().to_owned(), range)
    };
    if sheet.contains(['[', ']', ':', '!', '/', '\\', '?', '*']) {
        return None;
    }
    let (start, end) = range.split_once(':').unwrap_or((range, range));
    let (start_col, start_row) = a1(start)?;
    let (end_col, end_row) = a1(end)?;
    let columns = start_col.min(end_col)..=start_col.max(end_col);
    let rows = start_row.min(end_row)..=start_row.max(end_row);
    let size = u64::from(columns.end() - columns.start() + 1)
        * u64::from(rows.end() - rows.start() + 1);
    if size > MAX_KAHN_ROWS as u64 { return None; }
    let mut result = BTreeSet::new();
    for column in columns {
        for row in rows.clone() {
            result.insert(WorkbookCell::new(&sheet, format!("{}{row}", column_name(column))).ok()?);
        }
    }
    Some(result)
}

fn a1(value: &str) -> Option<(u32, u32)> {
    let value = value.trim();
    let value = value.strip_prefix('$').unwrap_or(value);
    let split = value.bytes().take_while(u8::is_ascii_uppercase).count();
    if split == 0 || split > 3 { return None; }
    let column = value[..split].bytes().fold(0_u32, |n, c| n * 26 + u32::from(c - b'A' + 1));
    let row = value[split..].strip_prefix('$').unwrap_or(&value[split..]);
    if column > 16_384 || row.starts_with('0') || !row.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let row = row.parse::<u32>().ok()?;
    (row > 0 && row <= 1_048_576).then_some((column, row))
}

fn column_name(mut column: u32) -> String {
    let mut bytes = Vec::with_capacity(3);
    while column != 0 {
        column -= 1;
        bytes.push(b'A' + (column % 26) as u8);
        column /= 26;
    }
    bytes.reverse();
    String::from_utf8(bytes).expect("A1 column uses ASCII letters")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn resolve(range: &str) -> Option<BTreeSet<WorkbookCell>> {
        percentile_cells(&WorkbookText::new(WorkbookCell::new("Local", "H1").unwrap(),
            format!("=PERCENTILE.INC({range},0.1)")).unwrap())
    }

    #[test]
    fn literal_range_resolution_preserves_sheet_and_absolute_coordinates() {
        assert_eq!(resolve("$AA$2:$AB$3").unwrap(), ["AA2", "AB2", "AA3", "AB3"]
            .into_iter().map(|a1| WorkbookCell::new("Local", a1).unwrap()).collect());
        assert_eq!(resolve("'Inputs'' 2019'!$L$196:$L$1").unwrap(), (1..=196)
            .map(|row| WorkbookCell::new("Inputs' 2019", format!("L{row}")).unwrap()).collect());
        assert_eq!(resolve("Inputs!L1:L196").unwrap(), (1..=196)
            .map(|row| WorkbookCell::new("Inputs", format!("L{row}")).unwrap()).collect());
        assert_eq!(resolve("XFD1048576").unwrap().len(), 1);
        for range in ["Growths", "L:L", "L1:L1048576", "L1:L4097", "[other.xlsx]Inputs!L1:L196",
            "'Inputs:Other'!L1:L196", "Inputs!Other!L1", "L0:L1", "L01:L196", "XFE1:XFE2",
            "'Inputs!L1:L196", "'Inputs' L1:L196", "$L$$1:L196", "L1:L196:L197"] {
            assert!(resolve(range).is_none(), "{range}");
        }
    }
}
