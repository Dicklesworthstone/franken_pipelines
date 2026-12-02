//! Checked, source-bearing quarter arithmetic (BD-057).
//!
//! A quarter is a direct observation, a difference of compatible cumulative
//! observations, or an annual remainder. The last construction never becomes
//! independent evidence for an annual-versus-quarter reconciliation. Requests
//! retain every actual selection and recheck current disclosure on every read.
//! The source owner admits comparability; this helper authenticates no mapping.

use crate::{ClaimError, FilingAccuracyDeclaration, FilingAdmission, FilingCell,
    FilingDecisionScope, FilingDimensionValue, FilingExtraction, FilingFactId,
    FilingForm, FilingLocator, FilingPeriod, FilingQName, FilingQueryError,
    FilingRespondent, FilingSelection, FilingValueView, FilingVintage,
    FilingVintagePolicy, Label, Projected, QueryCut, RecordError, RightsManifest, ScopeId,
    SourceSha256, ViewContext, project_filing_calculation};
use fpline_time::{CivilDate, Instant, TimeInterval};
use fpline_units::{BasisRow, KindId, Rational, UnitError};
use std::{collections::{BTreeMap, BTreeSet}, fmt};

pub const MAX_QUARTER_SOURCE_PINS: usize = 256;

/// A numeric coordinate, excluding only the document-local XBRL context ID.
/// Different taxonomy names, dimensional members or legacy columns require a
/// separate source-owner mapping; this strict profile never aliases them.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum FilingQuantityCoordinate {
    PageLine { page: String, line: String, column: Option<String> },
    Xbrl { element: FilingQName, dimensions: BTreeMap<FilingQName, FilingDimensionValue> },
}
impl FilingQuantityCoordinate {
    pub fn matches(&self, locator: &FilingLocator) -> bool {
        match (self, locator) {
            (Self::PageLine { page: a, line: b, column: c },
                FilingLocator::PageLine { page: x, line: y, column: z }) => (a, b, c) == (x, y, z),
            (Self::Xbrl { element: a, dimensions: b },
                FilingLocator::Xbrl { element: x, dimensions: y, .. }) => (a, b) == (x, y),
            _ => false,
        }
    }
}

/// Expected source slot, including missing observations. Raw pins include all
/// material revision/order evidence, not just the numeric fact's source bytes.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FilingQuarterBinding {
    pub cell: FilingCell,
    pub extraction: FilingExtraction,
    pub source_sha256s: BTreeSet<SourceSha256>,
    pub expected_fact: Option<FilingFactId>,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FilingQuarterSource {
    pub binding: FilingQuarterBinding,
    pub selected: Option<FilingSelection>,
}
impl FilingQuarterSource {
    /// Missing declared rights and missing rights for a substituted actual
    /// source suppress the entire projection before binding diagnostics.
    pub fn source_rights_are_covered(&self, additional: &RightsManifest) -> bool {
        let has = |source: &SourceSha256| additional.sources().iter()
            .any(|right| right.source.as_bytes() == source.as_bytes());
        self.source_pins_are_valid() && self.binding.source_sha256s.iter().all(has)
            && self.selected.as_ref().is_none_or(|selected| selected.material_source_sha256s().iter().all(|source|
                has(source) || selected.source_restrictions().rights.sources().iter()
                    .any(|right| right.source.as_bytes() == source.as_bytes())))
    }
    pub fn source_pins_are_valid(&self) -> bool {
        !self.binding.source_sha256s.is_empty()
            && self.binding.source_sha256s.len() <= MAX_QUARTER_SOURCE_PINS
            && self.binding.source_sha256s.iter().all(|sha| sha.as_bytes() != &[0; 32])
    }
    /// Structural binding only; callers must guard all sources before exposing
    /// a diagnostic. No value is read here and no disclosure grant is created.
    pub fn matches_selection(&self, selected: &FilingSelection) -> bool {
        selected.fact().key().cell == self.binding.cell
            && selected.fact().extraction() == &self.binding.extraction
            && selected.material_source_sha256s() == &self.binding.source_sha256s
            && self.binding.expected_fact.as_ref().is_none_or(|id| selected.fact().id() == id)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FilingQuarterFamily { GasForm2, GasForm2A, OilForm6 }
impl FilingQuarterFamily {
    pub fn annual_form(self) -> FilingForm {
        match self { Self::GasForm2 => FilingForm::Form2, Self::GasForm2A => FilingForm::Form2A,
            Self::OilForm6 => FilingForm::Form6 }
    }
    pub fn quarterly_form(self) -> FilingForm {
        match self { Self::GasForm2 | Self::GasForm2A => FilingForm::Form3Q,
            Self::OilForm6 => FilingForm::Form6Q }
    }
}

/// An explicit source-owner interval-total/comparability admission, not inferred similarity of
/// company names or numbers. The exact same revision tag is required throughout
/// this initial profile; heterogeneous amendments need a richer owner mapping.
/// Only gas energy/standard-volume totals and oil liquid-volume totals are
/// supported. Stocks, averages, intensive values and annual-only schedules do
/// not acquire an additive quarterly interpretation through this contract.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FilingQuarterContract {
    pub mapping_source: SourceSha256,
    pub admission: FilingAdmission,
    pub scope: FilingDecisionScope,
    pub cut: QueryCut,
    pub policy: FilingVintagePolicy,
    pub respondent: FilingRespondent,
    pub year: i32,
    pub reporting_utc_offset_seconds: i32,
    pub family: FilingQuarterFamily,
    pub vintage: FilingVintage,
    pub coordinate: FilingQuantityCoordinate,
    pub basis: BasisRow,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum FilingQuarterInputs {
    Direct(FilingQuarterSource),
    YtdDifference { current: FilingQuarterSource, previous: FilingQuarterSource },
    AnnualMinusYtd { annual: FilingQuarterSource, through_q3: FilingQuarterSource },
}
impl FilingQuarterInputs {
    pub fn sources(&self) -> Vec<&FilingQuarterSource> {
        match self {
            Self::Direct(value) => vec![value],
            Self::YtdDifference { current, previous } => vec![current, previous],
            Self::AnnualMinusYtd { annual, through_q3 } => vec![annual, through_q3],
        }
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FilingQuarterRequest {
    pub contract: FilingQuarterContract,
    pub quarter: u8,
    pub inputs: FilingQuarterInputs,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FilingQuarterConstruction { Direct, CompatibleYtdDifference, AnnualMinusYtd }
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FilingQuarterView {
    request: FilingQuarterRequest,
    period: TimeInterval,
    value: Rational,
    construction: FilingQuarterConstruction,
}
impl FilingQuarterView {
    pub fn request(&self) -> &FilingQuarterRequest { &self.request }
    pub const fn period(&self) -> TimeInterval { self.period }
    pub const fn value(&self) -> Rational { self.value }
    pub const fn construction(&self) -> FilingQuarterConstruction { self.construction }
    pub const fn independent_of_annual(&self) -> bool {
        !matches!(self.construction, FilingQuarterConstruction::AnnualMinusYtd)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum FilingQuarterUnavailable { Absent, Nil(ScopeId), Withdrawn(ScopeId), UnknownAccuracy }
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum FilingQuarterError {
    Invalid(&'static str), SourceMismatch, AvailabilityLookahead, BasisMismatch,
    Unavailable { operand: &'static str, reason: FilingQuarterUnavailable },
    NonNumeric, Arithmetic, Record(RecordError), Filing(FilingQueryError),
}
impl FilingQuarterError {
    pub const fn refusal_code(&self) -> Option<u16> {
        match self {
            Self::Unavailable { .. } => Some(270),
            Self::BasisMismatch | Self::NonNumeric => Some(184),
            Self::SourceMismatch => Some(247),
            Self::AvailabilityLookahead => Some(208),
            Self::Record(error) => error.refusal_code(),
            Self::Filing(error) => error.refusal_code(),
            Self::Invalid(_) | Self::Arithmetic => None,
        }
    }
}
impl From<RecordError> for FilingQuarterError { fn from(e: RecordError) -> Self { Self::Record(e) } }
impl From<FilingQueryError> for FilingQuarterError { fn from(e: FilingQueryError) -> Self { Self::Filing(e) } }
impl From<UnitError> for FilingQuarterError { fn from(_: UnitError) -> Self { Self::Arithmetic } }
impl fmt::Display for FilingQuarterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { write!(f, "filing quarter: {self:?}") }
}
impl std::error::Error for FilingQuarterError {}

/// Exact half-open civil quarter. Fixed offsets are explicit and never guessed
/// from a respondent's name, jurisdiction or the execution machine's timezone.
pub fn filing_quarter_period(year: i32, quarter: u8, offset: i32) -> Result<TimeInterval, FilingQuarterError> {
    if !(1..=9998).contains(&year) || !(1..=4).contains(&quarter)
        || !(-50_400..=50_400).contains(&offset) || offset % 60 != 0 {
        return Err(FilingQuarterError::Invalid("civil quarter or UTC offset"));
    }
    let boundary = |y, month| -> Result<Instant, FilingQuarterError> {
        let date = CivilDate::new(y, month, 1).map_err(|_| FilingQuarterError::Arithmetic)?;
        Instant::from_utc(date, 0, 0, 0).and_then(|at| at.checked_add_seconds(-i64::from(offset)))
            .map_err(|_| FilingQuarterError::Arithmetic)
    };
    let start = boundary(year, 1 + (quarter - 1) * 3)?;
    let end = if quarter == 4 { boundary(year + 1, 1)? } else { boundary(year, 1 + quarter * 3)? };
    TimeInterval::new(start, end).map_err(|_| FilingQuarterError::Arithmetic)
}
pub fn filing_ytd_period(year: i32, quarter: u8, offset: i32) -> Result<TimeInterval, FilingQuarterError> {
    let first = filing_quarter_period(year, 1, offset)?;
    let last = filing_quarter_period(year, quarter, offset)?;
    TimeInterval::new(first.start(), last.end()).map_err(|_| FilingQuarterError::Arithmetic)
}

impl FilingQuarterRequest {
    pub fn declared_sources_have_rights(&self) -> bool {
        let sources = self.inputs.sources();
        let rights = &self.contract.admission.restrictions.rights;
        let has = |source: &SourceSha256| source.as_bytes() != &[0; 32]
            && rights.sources().iter().any(|right| right.source.as_bytes() == source.as_bytes());
        has(&self.contract.mapping_source) && sources.iter().all(|input| input.source_rights_are_covered(rights))
    }
    pub fn project(&self, sender: &Label, context: &ViewContext<'_>)
        -> Result<Projected<Result<FilingQuarterView, FilingQuarterError>>, ClaimError> {
        if !self.declared_sources_have_rights() { return Ok(Projected::NotFound); }
        let sources = self.inputs.sources();
        let selected: Vec<_> = sources.iter().filter_map(|source| source.selected.as_ref()).collect();
        project_filing_calculation(&self.contract.scope.world, &selected,
            &[&self.contract.admission.restrictions], sender, context, || self.calculate())
    }
    fn calculate(&self) -> Result<FilingQuarterView, FilingQuarterError> {
        let contract = &self.contract;
        contract.admission.fingerprint()?;
        let supported = match contract.family {
            FilingQuarterFamily::GasForm2 | FilingQuarterFamily::GasForm2A =>
                matches!(contract.basis.unit().kind(), KindId::Energy | KindId::GasVolume),
            FilingQuarterFamily::OilForm6 => contract.basis.unit().kind() == KindId::LiquidVolume,
        };
        if !supported { return Err(FilingQuarterError::BasisMismatch); }
        let at = match &contract.policy { FilingVintagePolicy::LatestAsKnownAt(at) => *at,
            _ => contract.cut.at() };
        if at > contract.cut.at() || contract.admission.sequence > contract.cut.sequence()
            || !contract.admission.available_to_decider.available_by(at) {
            return Err(FilingQuarterError::AvailabilityLookahead);
        }
        let period = filing_quarter_period(contract.year, self.quarter, contract.reporting_utc_offset_seconds)?;
        let ytd = |quarter| filing_ytd_period(contract.year, quarter, contract.reporting_utc_offset_seconds);
        let (value, construction) = match &self.inputs {
            FilingQuarterInputs::Direct(source) => {
                let form = if self.quarter == 4 { contract.family.annual_form() }
                    else { contract.family.quarterly_form() };
                (self.read(source, "direct", period, form)?, FilingQuarterConstruction::Direct)
            },
            FilingQuarterInputs::YtdDifference { current, previous } => {
                if !(2..=3).contains(&self.quarter) { return Err(FilingQuarterError::Invalid("YTD difference requires Q2 or Q3")); }
                let current = self.read(current, "current YTD", ytd(self.quarter)?, contract.family.quarterly_form())?;
                let previous = self.read(previous, "previous YTD", ytd(self.quarter - 1)?, contract.family.quarterly_form())?;
                (current.checked_sub(previous)?, FilingQuarterConstruction::CompatibleYtdDifference)
            },
            FilingQuarterInputs::AnnualMinusYtd { annual, through_q3 } => {
                if self.quarter != 4 { return Err(FilingQuarterError::Invalid("annual remainder requires Q4")); }
                let annual = self.read(annual, "annual", ytd(4)?, contract.family.annual_form())?;
                let previous = self.read(through_q3, "through Q3", ytd(3)?, contract.family.quarterly_form())?;
                (annual.checked_sub(previous)?, FilingQuarterConstruction::AnnualMinusYtd)
            },
        };
        Ok(FilingQuarterView { request: self.clone(), period, value, construction })
    }
    fn read(&self, source: &FilingQuarterSource, operand: &'static str,
        period: TimeInterval, form: FilingForm) -> Result<Rational, FilingQuarterError> {
        let c = &self.contract;
        let cell = &source.binding.cell;
        if cell.respondent != c.respondent || cell.form != form || cell.period != FilingPeriod::Duration(period)
            || !c.coordinate.matches(&cell.locator) { return Err(FilingQuarterError::SourceMismatch); }
        let selected = source.selected.as_ref().ok_or(FilingQuarterError::Unavailable {
            operand, reason: FilingQuarterUnavailable::Absent })?;
        selected.require_operational()?;
        if selected.scope() != &c.scope || selected.cut() != &c.cut || selected.policy() != &c.policy
            || selected.fact().key().vintage != c.vintage || !source.matches_selection(selected) {
            return Err(FilingQuarterError::SourceMismatch);
        }
        let unavailable = |reason| FilingQuarterError::Unavailable { operand, reason };
        let (mantissa, scale, unit, basis) = match selected.fact().value() {
            FilingValueView::Quantity { quantity, unit, basis } => (quantity.mantissa, quantity.scale, unit, basis),
            FilingValueView::ReportedQuantity { quantity, unit, basis, accuracy } => {
                if accuracy.declaration() == FilingAccuracyDeclaration::Precision(0) {
                    return Err(unavailable(FilingQuarterUnavailable::UnknownAccuracy));
                }
                (quantity.mantissa, quantity.scale, unit, basis)
            },
            FilingValueView::Nil { reason } => return Err(unavailable(FilingQuarterUnavailable::Nil(reason.clone()))),
            FilingValueView::Withdrawn { reason } => return Err(unavailable(FilingQuarterUnavailable::Withdrawn(reason.clone()))),
            _ => return Err(FilingQuarterError::NonNumeric),
        };
        if basis != &c.basis || unit != c.basis.unit().symbol() { return Err(FilingQuarterError::BasisMismatch); }
        Ok(Rational::from_decimal(mantissa, scale)?)
    }
}
