use crate::{CosError, canonical};
use fpline_claim::{
    FilingAdmission, FilingCell, FilingDecisionScope, FilingDimensionValue, FilingExtraction,
    FilingForm, FilingLocator, FilingPeriod, FilingRespondent, FilingSelection,
    FilingVintagePolicy, Label, QueryCut, ScopeId, SourceRestrictions,
};
use fpline_claim::filing_calculation::{CivilDate, Digest, Instant, TimeInterval};
use fpline_money::Money;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum Page700Line {
    OperatingExpense,
    Depreciation,
    AfudcDepreciation,
    DeferredEarningsAmortisation,
    Return,
    IncomeTax,
    FiledTotal,
}
impl Page700Line {
    pub const COMPONENTS: [Self; 6] = [Self::OperatingExpense, Self::Depreciation,
        Self::AfudcDepreciation, Self::DeferredEarningsAmortisation, Self::Return, Self::IncomeTax];
    pub const ALL: [Self; 7] = [Self::OperatingExpense, Self::Depreciation,
        Self::AfudcDepreciation, Self::DeferredEarningsAmortisation, Self::Return,
        Self::IncomeTax, Self::FiledTotal];
    /// Lines whose XBRL facts FERC's Form 6 taxonomies declare with periodType instant:
    /// 7c `ReturnOnRateBase` and 8 `IncomeTaxAllowance`, in every taxonomy from 2022-01-01
    /// to 2025-04-01. Filers report them at the year-end instant, the moment the calendar
    /// year's duration ends, and every 2025 filing does so.
    pub const fn xbrl_year_end_instant(self) -> bool { matches!(self, Self::Return | Self::IncomeTax) }
    pub const fn printed_line(self) -> &'static str {
        match self {
            Self::OperatingExpense => "1", Self::Depreciation => "2",
            Self::AfudcDepreciation => "3", Self::DeferredEarningsAmortisation => "4",
            Self::Return => "7c", Self::IncomeTax => "8", Self::FiledTotal => "9",
        }
    }
    pub(crate) const fn tag(self) -> u8 {
        match self {
            Self::OperatingExpense => 0, Self::Depreciation => 1,
            Self::AfudcDepreciation => 2, Self::DeferredEarningsAmortisation => 3,
            Self::Return => 4, Self::IncomeTax => 5, Self::FiledTotal => 6,
        }
    }
}

/// Exact admitted mapping, including the parser identity that supplies the cell.
/// XBRL equivalents require their full expanded concept and dimensional key;
/// their role is never inferred from a local name or a similar caption.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Page700Binding {
    pub line: Page700Line,
    pub cell: FilingCell,
    pub extraction: FilingExtraction,
}

/// Source-owner evidence that the given reported blank means zero for this
/// specific line. This can consume only a retained nil fact with a blank token
/// and the exact declared reason. It never supplies a missing observation.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BlankZeroRule {
    pub line: Page700Line,
    pub rule: ScopeId,
    pub nil_reason: ScopeId,
    pub admission: FilingAdmission,
}

/// A supplied handoff, not authentication of the mapping or its source rights.
/// The admission covers all bindings and the explicit civil offset convention.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Page700RulesSpec {
    pub rules_version: ScopeId,
    pub construction: ScopeId,
    pub mapping_digest: Digest,
    pub scope: FilingDecisionScope,
    pub cut: QueryCut,
    pub vintage_policy: FilingVintagePolicy,
    pub respondent: FilingRespondent,
    pub calendar_year: i32,
    pub reporting_utc_offset_seconds: i32,
    pub admission: FilingAdmission,
    pub bindings: Vec<Page700Binding>,
    pub blank_zero_rules: Vec<BlankZeroRule>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Page700Rules {
    spec: Page700RulesSpec,
    period: TimeInterval,
    fingerprint: Digest,
}
impl Page700Rules {
    pub fn from_admitted(mut spec: Page700RulesSpec) -> Result<Self, CosError> {
        if spec.rules_version.as_str() != "p700-v1" {
            return Err(CosError::Invalid("unsupported Page 700 rules version"));
        }
        if spec.mapping_digest.as_bytes().iter().all(|b| *b == 0)
            || spec.scope.observation_policy.as_bytes().iter().all(|b| *b == 0) {
            return Err(CosError::Invalid("mapping and observation-policy evidence must be nonzero"));
        }
        validate_admission(&spec.admission)?;
        let FilingRespondent::Cid(cid) = &spec.respondent else {
            return Err(CosError::Invalid("Page 700 requires a FERC CID"));
        };
        let cid = cid.as_str().as_bytes();
        if cid.len() != 7 || cid[0] != b'C' || !cid[1..].iter().all(u8::is_ascii_digit) {
            return Err(CosError::Invalid("canonical six-digit FERC CID"));
        }
        let period = annual_period(spec.calendar_year, spec.reporting_utc_offset_seconds)?;
        let year_end = FilingPeriod::Instant(period.end());
        if spec.bindings.len() != Page700Line::ALL.len() {
            return Err(CosError::Invalid("exactly seven Page 700 binding rows required"));
        }
        spec.bindings.sort_by_key(|binding| binding.line);
        let mut cells = BTreeSet::new();
        let mut column = None;
        let mut dimensions = None;
        let mut representation = None;
        for (binding, expected) in spec.bindings.iter().zip(Page700Line::ALL) {
            if binding.line != expected || !cells.insert(binding.cell.clone()) {
                return Err(CosError::Invalid("duplicate or missing Page 700 slot"));
            }
            let is_xbrl = matches!(binding.cell.locator, FilingLocator::Xbrl { .. });
            let in_year = binding.cell.period == FilingPeriod::Duration(period)
                || (is_xbrl && binding.line.xbrl_year_end_instant() && binding.cell.period == year_end);
            if binding.cell.respondent != spec.respondent || binding.cell.form != FilingForm::Form6 || !in_year {
                return Err(CosError::Invalid("mapping must bind one respondent, Form 6 and calendar year"));
            }
            if representation.is_some_and(|previous| previous != is_xbrl) {
                return Err(CosError::Invalid("mixed page-line and XBRL representations"));
            }
            representation = Some(is_xbrl);
            match &binding.cell.locator {
                FilingLocator::XbrlText { .. } => return Err(CosError::Invalid("text locator is not a monetary binding")),
                FilingLocator::PageLine { page, line, column: this_column } => {
                    if page != "700" || line != binding.line.printed_line() {
                        return Err(CosError::Invalid("Page 700 printed line does not match its role"));
                    }
                    if this_column.as_deref().is_some_and(|text| !bounded_text(text)) {
                        return Err(CosError::Invalid("filed column text bound"));
                    }
                    if let Some(previous) = column {
                        if previous != this_column { return Err(CosError::Invalid("mixed filed columns")); }
                    } else { column = Some(this_column); }
                }
                FilingLocator::Xbrl { element, context, dimensions: this_dimensions } => {
                    if !bounded_text(&element.namespace) || !bounded_text(&element.local_name)
                        || !bounded_text(context) || this_dimensions.len() > 256 {
                        return Err(CosError::Invalid("XBRL mapping text or dimension bound"));
                    }
                    for (axis, member) in this_dimensions {
                        if !bounded_text(&axis.namespace) || !bounded_text(&axis.local_name) {
                            return Err(CosError::Invalid("XBRL axis text bound"));
                        }
                        let valid = match member {
                            FilingDimensionValue::Explicit(name) =>
                                bounded_text(&name.namespace) && bounded_text(&name.local_name),
                            FilingDimensionValue::Typed(text) => bounded_text(text),
                        };
                        if !valid { return Err(CosError::Invalid("XBRL member text bound")); }
                    }
                    if let Some(previous) = dimensions {
                        if previous != this_dimensions { return Err(CosError::Invalid("mixed XBRL dimensional scopes")); }
                    } else { dimensions = Some(this_dimensions); }
                }
            }
        }
        if spec.blank_zero_rules.len() > Page700Line::ALL.len() {
            return Err(CosError::Invalid("blank-rule bound"));
        }
        spec.blank_zero_rules.sort_by_key(|rule| rule.line);
        let mut blank_lines = BTreeSet::new();
        for rule in &spec.blank_zero_rules {
            if !blank_lines.insert(rule.line) { return Err(CosError::Invalid("duplicate blank rule")); }
            validate_admission(&rule.admission)?;
        }
        let fingerprint = canonical::rules(&spec);
        Ok(Self { spec, period, fingerprint })
    }
    pub fn spec(&self) -> &Page700RulesSpec { &self.spec }
    pub const fn period(&self) -> TimeInterval { self.period }
    pub const fn fingerprint(&self) -> Digest { self.fingerprint }
    pub(crate) fn source_restrictions(&self) -> Vec<&SourceRestrictions> {
        std::iter::once(&self.spec.admission.restrictions)
            .chain(self.spec.blank_zero_rules.iter().map(|rule| &rule.admission.restrictions)).collect()
    }
    pub(crate) fn check_admission(&self) -> Result<(), CosError> {
        check_admission(&self.spec.admission, &self.spec.cut, &self.spec.vintage_policy)?;
        for rule in &self.spec.blank_zero_rules {
            check_admission(&rule.admission, &self.spec.cut, &self.spec.vintage_policy)?;
        }
        Ok(())
    }
}
fn bounded_text(text: &str) -> bool { !text.is_empty() && text.len() <= 4096 }

/// Calendar year under an explicitly admitted, fixed reporting offset. No
/// timezone is inferred from the company, the machine or an annual label.
pub fn annual_period(year: i32, offset_seconds: i32) -> Result<TimeInterval, CosError> {
    if !(1..=9998).contains(&year) || !(-50_400..=50_400).contains(&offset_seconds)
        || offset_seconds % 60 != 0 {
        return Err(CosError::Invalid("calendar year or reporting UTC offset"));
    }
    let endpoint = |year| {
        CivilDate::new(year, 1, 1).and_then(|date| Instant::from_utc(date, 0, 0, 0))
            .and_then(|at| at.checked_add_seconds(-i64::from(offset_seconds)))
            .map_err(|_| CosError::Invalid("calendar year endpoint"))
    };
    TimeInterval::new(endpoint(year)?, endpoint(year + 1)?)
        .map_err(|_| CosError::Invalid("calendar year interval"))
}

fn validate_admission(admission: &FilingAdmission) -> Result<(), CosError> {
    if admission.sequence == 0 || admission.witness.as_bytes().iter().all(|b| *b == 0) {
        Err(CosError::Invalid("mapping admission needs a sequence and nonzero witness"))
    } else { Ok(()) }
}

pub(crate) fn check_admission(
    admission: &FilingAdmission, cut: &QueryCut, policy: &FilingVintagePolicy,
) -> Result<(), CosError> {
    validate_admission(admission)?;
    let at = match policy { FilingVintagePolicy::LatestAsKnownAt(at) => *at, _ => cut.at() };
    if at > cut.at() || admission.sequence > cut.sequence()
        || !admission.available_to_decider.available_by(at) {
        return Err(CosError::AvailabilityLookahead);
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum QualificationState { NotEvaluated }

/// The only current qualification state. The future independent oracle and
/// production evaluator must supply a separately designed admission boundary.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ScreenOnly;
impl ScreenOnly {
    pub const fn as_str(self) -> &'static str { "screen-only" }
    pub const fn production_gate(self) -> QualificationState { QualificationState::NotEvaluated }
    pub const fn row_oracle(self) -> QualificationState { QualificationState::NotEvaluated }
    pub fn require_assured(self) -> Result<(), CosError> { Err(CosError::ScreenOnly) }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Page700Component {
    pub(crate) selection: FilingSelection,
    pub(crate) amount: Money,
    pub(crate) blank_rule: Option<BlankZeroRule>,
}
impl Page700Component {
    /// The actual selected fact retains source precision, raw token, publication,
    /// issuer vintage, extraction, source bytes and all selection witnesses.
    pub fn selection(&self) -> &FilingSelection { &self.selection }
    pub const fn amount(&self) -> Money { self.amount }
    pub fn blank_rule(&self) -> Option<&BlankZeroRule> { self.blank_rule.as_ref() }
}

/// Opaque source-bound calculation. No unguarded payload, equality or Debug
/// output can reveal a cached internal amount after policy changes.
#[derive(Clone)]
pub struct CostOfService {
    pub(crate) view: CostOfServiceView,
    pub(crate) selections: Vec<FilingSelection>,
    pub(crate) sender: Label,
}
impl fmt::Debug for CostOfService {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CostOfService").finish_non_exhaustive()
    }
}
impl CostOfService {
    pub(crate) fn view(&self) -> &CostOfServiceView { &self.view }
    pub(crate) fn selections(&self) -> &[FilingSelection] { &self.selections }
    pub(crate) fn rules(&self) -> &Page700Rules { &self.view.rules }
    pub(crate) fn sender(&self) -> &Label { &self.sender }
}

/// Authorized internal view, a calculation receipt rather than a recorded
/// authority object. Persisting it or wrapping it as a Claim remains downstream.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CostOfServiceView {
    pub(crate) rules: Page700Rules,
    pub(crate) components: BTreeMap<Page700Line, Page700Component>,
    pub(crate) computed_total: Money,
    pub(crate) residual: Money,
    pub(crate) fingerprint: Digest,
}
impl CostOfServiceView {
    pub fn rules(&self) -> &Page700Rules { &self.rules }
    pub fn components(&self) -> &BTreeMap<Page700Line, Page700Component> { &self.components }
    pub const fn computed_total(&self) -> Money { self.computed_total }
    pub fn filed_total(&self) -> Money { self.components[&Page700Line::FiledTotal].amount }
    pub const fn residual(&self) -> Money { self.residual }
    pub const fn fingerprint(&self) -> Digest { self.fingerprint }
    pub const fn status(&self) -> ScreenOnly { ScreenOnly }
    pub fn require_assured(&self) -> Result<(), CosError> { self.status().require_assured() }
}
