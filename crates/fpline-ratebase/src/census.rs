//! Exact Form 2 Page 520 reporting-convention census (BD-083).
//!
//! Inputs are source-owner handoffs for whole filing vintages. A missing line
//! in a newer filing never inherits an older filing's value. An observation
//! of negative filed LAUF is retained. This calculation does not estimate a
//! physical loss or declare a known-answer gate passed.
pub mod comparison;
pub mod source;

use crate::kahn::compare_rational;
use fpline_claim::{FilingDimensionValue, ScopeId, SourceSha256};
use fpline_core::Digest;
use fpline_time::Instant;
use fpline_units::Rational;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct CensusKey {
    pub cid: ScopeId,
    /// Annual Form 2 calendar year, January 1 through December 31.
    pub year: i32,
    pub system: FilingDimensionValue,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FiledDth {
    /// No matching concept in this particular filing.
    Absent,
    /// A matched cell explicitly has no reported numerical observation.
    Nil { fact: Digest },
    /// Dth on the declared common energy basis, with the immutable fact digest.
    Value { dth: Rational, fact: Digest },
}
impl FiledDth {
    pub fn amount(self) -> Option<Rational> {
        match self { Self::Value { dth, .. } => Some(dth), _ => None }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Page520Filing {
    pub key: CensusKey,
    pub filing_id: ScopeId,
    pub published: Instant,
    pub source: SourceSha256,
    /// Set by the admitted taxonomy mapping, never by parsing a member label.
    pub total_or_default_member: bool,
    pub receipts_16: FiledDth,
    pub deliveries_30: FiledDth,
    pub lauf_32: FiledDth,
    pub filed_total_34: FiledDth,
}

/// The caller supplies the admitted tolerance-row commitment. The constants
/// implement the plan's fixed D-11 rule; callers cannot widen the threshold.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CensusPins {
    pub snapshot: SourceSha256,
    pub linkbase: SourceSha256,
    pub tolerance_row: SourceSha256,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReceiptsState { Positive, Missing, Nonpositive }

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CensusRow {
    pub filing: Page520Filing,
    pub receipts_state: ReceiptsState,
    pub tolerance_dth: Option<Rational>,
    pub filed_arithmetic: Option<bool>,
    pub complete_receipts: Option<bool>,
    pub zero_fill_receipts: Option<bool>,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct CensusTally {
    pub denominator: BTreeSet<CensusKey>,
    pub matched: BTreeSet<CensusKey>,
}
impl CensusTally {
    fn record(&mut self, key: &CensusKey, matched: Option<bool>) {
        if let Some(matched) = matched {
            self.denominator.insert(key.clone());
            if matched { self.matched.insert(key.clone()); }
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CensusResult {
    pub pins: CensusPins,
    pub cut: Instant,
    /// Every selected non-total key, including missing or nonpositive receipts.
    pub rows: BTreeMap<CensusKey, CensusRow>,
    pub filed_arithmetic: CensusTally,
    pub complete_receipts: CensusTally,
    pub zero_fill_receipts: CensusTally,
    pub missing_line_30: BTreeSet<CensusKey>,
    pub missing_line_32: BTreeSet<CensusKey>,
    /// Positive-receipt keys by (line 30 present, line 32 present, line 34 present).
    pub presence: BTreeMap<(bool, bool, bool), BTreeSet<CensusKey>>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CensusError {
    ArithmeticOverflow,
    ConflictingVintage,
    InconsistentMemberRole,
    InvalidYear,
    InvalidFactWitness,
    ResourceLimit,
}

const MAX_CENSUS_FILINGS: usize = 100_000;

pub fn run_page520(
    filings: &[Page520Filing], cut: Instant, pins: CensusPins,
) -> Result<CensusResult, CensusError> {
    if filings.len() > MAX_CENSUS_FILINGS { return Err(CensusError::ResourceLimit); }
    let mut seen = BTreeMap::new();
    let mut selected: BTreeMap<&CensusKey, &Page520Filing> = BTreeMap::new();
    for filing in filings.iter().filter(|filing| filing.published <= cut) {
        if !(1..=9999).contains(&filing.key.year) { return Err(CensusError::InvalidYear); }
        let mut facts = BTreeSet::new();
        for line in [filing.receipts_16, filing.deliveries_30, filing.lauf_32, filing.filed_total_34] {
            match line {
                FiledDth::Absent => (),
                FiledDth::Nil { fact } | FiledDth::Value { fact, .. } => {
                    if fact.as_bytes() == &[0; 32] || !facts.insert(fact) {
                        return Err(CensusError::InvalidFactWitness);
                    }
                }
            }
        }
        // Check conflicts even in losing vintages, independent of input order.
        if let Some(previous) = seen.insert((&filing.key, &filing.filing_id), filing) {
            if previous != filing { return Err(CensusError::ConflictingVintage); }
            continue;
        }
        if let Some(previous) = selected.get(&filing.key) {
            if previous.total_or_default_member != filing.total_or_default_member {
                return Err(CensusError::InconsistentMemberRole);
            }
            if (previous.published, &previous.filing_id) > (filing.published, &filing.filing_id) {
                continue;
            }
        }
        selected.insert(&filing.key, filing);
    }
    let mut result = CensusResult {
        pins, cut, rows: BTreeMap::new(), filed_arithmetic: CensusTally::default(),
        complete_receipts: CensusTally::default(), zero_fill_receipts: CensusTally::default(),
        missing_line_30: BTreeSet::new(), missing_line_32: BTreeSet::new(), presence: BTreeMap::new(),
    };
    for (key, filing) in selected {
        if filing.total_or_default_member { continue; }
        let row = compare_filing(filing)?;
        if row.receipts_state == ReceiptsState::Positive {
            let present = (filing.deliveries_30.amount().is_some(), filing.lauf_32.amount().is_some(),
                filing.filed_total_34.amount().is_some());
            result.presence.entry(present).or_default().insert(key.clone());
            if !present.0 { result.missing_line_30.insert(key.clone()); }
            if !present.1 { result.missing_line_32.insert(key.clone()); }
        }
        result.filed_arithmetic.record(key, row.filed_arithmetic);
        result.complete_receipts.record(key, row.complete_receipts);
        result.zero_fill_receipts.record(key, row.zero_fill_receipts);
        result.rows.insert(key.clone(), row);
    }
    Ok(result)
}

/// One filing's lines against each other. [`run_page520`] chooses which filings count.
pub fn compare_filing(filing: &Page520Filing) -> Result<CensusRow, CensusError> {
    let receipts = filing.receipts_16.amount();
    let receipts_state = match receipts {
        Some(value) if value.is_positive() => ReceiptsState::Positive,
        Some(_) => ReceiptsState::Nonpositive,
        None => ReceiptsState::Missing,
    };
    let mut row = CensusRow { filing: filing.clone(), receipts_state, tolerance_dth: None,
        filed_arithmetic: None, complete_receipts: None, zero_fill_receipts: None };
    let Some(receipts) = receipts.filter(|r| r.is_positive()) else { return Ok(row); };
    let relative = receipts.checked_div(Rational::from_integer(1_000_000))
        .map_err(|_| CensusError::ArithmeticOverflow)?;
    let tolerance = if compare_rational(relative, Rational::ONE).is_gt() { relative } else { Rational::ONE };
    row.tolerance_dth = Some(tolerance);
    let deliveries = filing.deliveries_30.amount();
    let lauf = filing.lauf_32.amount();
    let sum = deliveries.unwrap_or(Rational::ZERO).checked_add(lauf.unwrap_or(Rational::ZERO))
        .map_err(|_| CensusError::ArithmeticOverflow)?;
    let within = |observed: Rational| -> Result<bool, CensusError> {
        let delta = observed.checked_sub(sum).map_err(|_| CensusError::ArithmeticOverflow)?;
        let lower = tolerance.checked_neg().map_err(|_| CensusError::ArithmeticOverflow)?;
        Ok(!compare_rational(delta, lower).is_lt() && !compare_rational(delta, tolerance).is_gt())
    };
    row.zero_fill_receipts = Some(within(receipts)?);
    if deliveries.is_some() && lauf.is_some() {
        row.complete_receipts = row.zero_fill_receipts;
        row.filed_arithmetic = filing.filed_total_34.amount().map(within).transpose()?;
    }
    Ok(row)
}
