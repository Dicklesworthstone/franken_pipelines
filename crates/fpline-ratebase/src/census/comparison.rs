//! Compare a measured census with the independently frozen 2021–2025 panel.
//! The published counts cannot detect a compensating member swap. Replay also
//! checks the identity, vintage and membership of every selected key.
use super::*;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CensusCounts {
    /// (matched, denominator) for each distinct comparison.
    pub filed_arithmetic: (usize, usize),
    pub complete_receipts: (usize, usize),
    pub zero_fill_receipts: (usize, usize),
    pub missing_line_32: usize,
    pub missing_line_30: usize,
}
pub const FROZEN_2021_2025: CensusCounts = CensusCounts {
    filed_arithmetic: (508, 508), complete_receipts: (491, 508), zero_fill_receipts: (512, 537),
    missing_line_32: 29, missing_line_30: 3,
};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ExpectedCensusRow {
    pub filing_id: ScopeId,
    pub published: Instant,
    pub source: SourceSha256,
    pub receipts_state: ReceiptsState,
    /// True only when the corresponding line carries an actual filed amount.
    pub present_30_32_34: (bool, bool, bool),
    pub filed_arithmetic: Option<bool>,
    pub complete_receipts: Option<bool>,
    pub zero_fill_receipts: Option<bool>,
}

/// An admitted regression panel. Its owner authenticates the manifest and
/// its independently captured member rows before passing them to this API.
pub struct FrozenCensusPanel {
    pub manifest: SourceSha256,
    pub pins: CensusPins,
    pub cut: Instant,
    pub rows: BTreeMap<CensusKey, ExpectedCensusRow>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CensusComparison {
    pub manifest: SourceSha256,
    pub measured: CensusCounts,
    pub same_inputs: bool,
    pub missing: BTreeSet<CensusKey>,
    pub unexpected: BTreeSet<CensusKey>,
    pub changed: BTreeSet<CensusKey>,
    pub outside_period: BTreeSet<CensusKey>,
}
impl CensusComparison {
    /// Conformance to these supplied targets. No independent review or
    /// qualification receipt is minted here.
    pub fn agrees(&self) -> bool {
        self.same_inputs && self.measured == FROZEN_2021_2025
            && self.missing.is_empty() && self.unexpected.is_empty()
            && self.changed.is_empty() && self.outside_period.is_empty()
    }
}

pub fn compare_frozen_census(
    filings: &[Page520Filing], cut: Instant, pins: CensusPins, panel: &FrozenCensusPanel,
) -> Result<CensusComparison, CensusError> {
    let result = run_page520(filings, cut, pins)?;
    Ok(compare_measured_census(&result, panel))
}

/// Compare an already measured census from a guarded Page520Snapshot. This
/// preserves its exact selected vintage and the source-bound denominator.
pub fn compare_measured_census(result: &CensusResult, panel: &FrozenCensusPanel) -> CensusComparison {
    let counts = |t: &CensusTally| (t.matched.len(), t.denominator.len());
    let measured = CensusCounts {
        filed_arithmetic: counts(&result.filed_arithmetic), complete_receipts: counts(&result.complete_receipts),
        zero_fill_receipts: counts(&result.zero_fill_receipts), missing_line_32: result.missing_line_32.len(),
        missing_line_30: result.missing_line_30.len(),
    };
    let mut comparison = CensusComparison {
        manifest: panel.manifest, measured, same_inputs: result.pins == panel.pins && result.cut == panel.cut,
        missing: BTreeSet::new(), unexpected: BTreeSet::new(), changed: BTreeSet::new(),
        outside_period: BTreeSet::new(),
    };
    for key in panel.rows.keys() {
        if !result.rows.contains_key(key) { comparison.missing.insert(key.clone()); }
        if !(2021..=2025).contains(&key.year) { comparison.outside_period.insert(key.clone()); }
    }
    for (key, row) in &result.rows {
        if !(2021..=2025).contains(&key.year) { comparison.outside_period.insert(key.clone()); }
        let Some(expected) = panel.rows.get(key) else {
            comparison.unexpected.insert(key.clone());
            continue;
        };
        let filing = &row.filing;
        let present = (filing.deliveries_30.amount().is_some(), filing.lauf_32.amount().is_some(),
            filing.filed_total_34.amount().is_some());
        if expected.filing_id != filing.filing_id || expected.source != filing.source
            || expected.published != filing.published || expected.receipts_state != row.receipts_state
            || expected.present_30_32_34 != present || expected.filed_arithmetic != row.filed_arithmetic
            || expected.complete_receipts != row.complete_receipts || expected.zero_fill_receipts != row.zero_fill_receipts {
            comparison.changed.insert(key.clone());
        }
    }
    comparison
}
