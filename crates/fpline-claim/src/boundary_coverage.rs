//! Source-bound gas boundary coverage over a fixed three-year filing panel.
//!
//! This owner reuses actual filing selections and the checked quarter owner.
//! Source owners authenticate the system mapping, CER admission, calendar and
//! independent heat evidence; this calculation creates none of that authority.
//! Every projection rechecks all current disclosure rights before diagnostics.

use crate::filing_quarters::{
    FilingQuarterError, FilingQuarterFamily, FilingQuarterRequest, FilingQuarterSource,
    FilingQuarterView, filing_quarter_period, filing_ytd_period,
};
use crate::{
    ClaimError, DisclosureForm, DisclosureVenue, FilingAdmission, FilingDecisionScope,
    FilingDimensionValue, FilingQName, FilingSelection, FilingVintagePolicy, Label, Projected,
    QueryCut, Recipient, RecordError, Restriction, ScopeId, SourceRestrictions, SourceSha256,
    ViewContext, project_filing_calculation,
};
use fpline_time::{AvailabilityTime, CivilDate, Instant, TimeInterval};
use fpline_units::{BasisRow, Digest, Rational, UnitError};
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt,
};

mod calculate;
mod identity;

pub const MAX_BOUNDARY_DAYS: usize = 4096;
pub const MAX_BOUNDARY_SOURCES: usize = 256;
pub const BOUNDARY_COVERAGE_VERSION: u16 = 2;

/// Exact source labels, including embedded line breaks in published CSV fields.
/// The source parser does not turn company or point names into entity authority.
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct BoundarySeriesKey {
    pub company: String,
    pub pipeline: String,
    pub point: String,
    pub direction: String,
    pub trade_type: String,
    pub commodity: Option<String>,
    pub product: Option<String>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BoundarySeriesKind {
    ReportedGasEnergy,
    ScheduledGasEnergy,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BoundaryMeterIndependence {
    SameMeter,
    Independent,
    Unknown,
}

/// Source metadata, never an independent uncertainty bound. Daily variation
/// also does not prove that the reported heat factor has zero adverse error.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum BoundaryHeatBasis {
    Fixed {
        gigajoules_per_thousand_cubic_metres: Rational,
        source: SourceSha256,
    },
    Daily {
        source: SourceSha256,
    },
}
impl BoundaryHeatBasis {
    pub const fn source(&self) -> SourceSha256 {
        match self {
            Self::Fixed { source, .. } | Self::Daily { source } => *source,
        }
    }
}

/// Reported GJ/day on an explicitly mapped civil day. Summation over one day
/// consumes that daily quantity once, with no seconds-per-day multiplier.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BoundaryEnergyDay {
    pub date: CivilDate,
    pub energy_gj: Option<Rational>,
    pub source: SourceSha256,
    pub locator: String,
}

/// Neutral source-owner handoff. The filing adapter constructs this from an
/// opaque selected CER snapshot, preserving all revision-evidence restrictions.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BoundarySeries {
    pub key: BoundarySeriesKey,
    pub kind: BoundarySeriesKind,
    pub decision: FilingDecisionScope,
    pub cut: QueryCut,
    pub publication: AvailabilityTime,
    pub retrieved_at: Instant,
    pub admission: FilingAdmission,
    /// Whole selected source history, including earlier vintages needed to
    /// identify withdrawals. These cannot be replaced by the latest receipt.
    pub selection_digest: Digest,
    pub material_sequence: u64,
    pub material_availability: AvailabilityTime,
    pub material_witnesses: BTreeSet<Digest>,
    pub sources: BTreeSet<SourceSha256>,
    pub reporting_utc_offset_seconds: i32,
    pub heat_basis: BoundaryHeatBasis,
    pub days: Vec<BoundaryEnergyDay>,
}

/// An externally admitted independent adverse heat fraction. A citation is
/// retained and locally bound; this type does not authenticate independence.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BoundaryHeatBound {
    pub series_key: BoundarySeriesKey,
    /// Exact selected source vintage; the same point name cannot substitute a
    /// different capture while retaining this independently admitted bound.
    pub series_selection_digest: Digest,
    pub heat_basis: BoundaryHeatBasis,
    pub reporting_utc_offset_seconds: i32,
    pub period: TimeInterval,
    pub adverse_fraction: Rational,
    pub source: SourceSha256,
    pub locator: String,
    pub admission: FilingAdmission,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum BoundarySystemScope {
    LegacyPageLines,
    Xbrl {
        system_axis: FilingQName,
        system_member: FilingDimensionValue,
    },
}

/// The source owner freezes the latest complete filing year and its calendar
/// at this decision cut. Missing slots stay in the fixed 3-annual/12-quarter
/// output roster; they are never dropped to improve the reported coverage.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BoundaryCoverageRequest {
    pub system: ScopeId,
    pub cid: ScopeId,
    pub commodity: ScopeId,
    pub family: FilingQuarterFamily,
    pub filing_system: BoundarySystemScope,
    pub last_complete_year: i32,
    pub decision: FilingDecisionScope,
    pub cut: QueryCut,
    pub policy: FilingVintagePolicy,
    pub reporting_utc_offset_seconds: i32,
    pub energy_basis: BasisRow,
    pub mapping_source: SourceSha256,
    pub admission: FilingAdmission,
    pub series_key: BoundarySeriesKey,
    pub series: BoundarySeries,
    pub annual_receipts: BTreeMap<i32, FilingQuarterSource>,
    pub quarterly_receipts: BTreeMap<(i32, u8), FilingQuarterRequest>,
    pub adverse_heat: Option<BoundaryHeatBound>,
    pub meter_independence: BoundaryMeterIndependence,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum BoundaryWindowKey {
    Annual(i32),
    Quarter { year: i32, quarter: u8 },
}
impl BoundaryWindowKey {
    pub const fn year(self) -> i32 {
        match self {
            Self::Annual(year) | Self::Quarter { year, .. } => year,
        }
    }
    pub fn period(self, offset: i32) -> Result<TimeInterval, BoundaryError> {
        Ok(match self {
            Self::Annual(year) => filing_ytd_period(year, 4, offset)?,
            Self::Quarter { year, quarter } => filing_quarter_period(year, quarter, offset)?,
        })
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BoundaryState {
    Failed,
    Provisional,
    Qualified,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BoundaryWindowView {
    expected_period: TimeInterval,
    numerator_dth: Option<Rational>,
    receipts_dth: Option<Rational>,
    share: Option<Rational>,
    lower_share: Option<Rational>,
    break_even_gigajoules_per_thousand_cubic_metres: Option<Rational>,
    state: BoundaryState,
    missing_days: Vec<CivilDate>,
    duplicate_days: Vec<CivilDate>,
    unavailable_days: Vec<CivilDate>,
    refusal: Option<BoundaryError>,
    quarter: Option<FilingQuarterView>,
}
impl BoundaryWindowView {
    pub const fn expected_period(&self) -> TimeInterval {
        self.expected_period
    }
    pub const fn numerator_dth(&self) -> Option<Rational> {
        self.numerator_dth
    }
    pub const fn receipts_dth(&self) -> Option<Rational> {
        self.receipts_dth
    }
    pub const fn share(&self) -> Option<Rational> {
        self.share
    }
    pub const fn lower_share(&self) -> Option<Rational> {
        self.lower_share
    }
    /// This window's fixed-factor diagnostic, distinct from the minimum-quarter margin.
    pub const fn break_even_gigajoules_per_thousand_cubic_metres(&self) -> Option<Rational> {
        self.break_even_gigajoules_per_thousand_cubic_metres
    }
    pub const fn state(&self) -> BoundaryState {
        self.state
    }
    pub fn missing_days(&self) -> &[CivilDate] {
        &self.missing_days
    }
    pub fn duplicate_days(&self) -> &[CivilDate] {
        &self.duplicate_days
    }
    pub fn unavailable_days(&self) -> &[CivilDate] {
        &self.unavailable_days
    }
    pub fn refusal(&self) -> Option<&BoundaryError> {
        self.refusal.as_ref()
    }
    pub fn quarter(&self) -> Option<&FilingQuarterView> {
        self.quarter.as_ref()
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BoundaryHeatMargin {
    pub minimum_quarter_share: Rational,
    pub break_even_gigajoules_per_thousand_cubic_metres: Option<Rational>,
    pub maximum_adverse_fraction: Rational,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BoundaryConversion {
    pub registry_id: &'static str,
    pub gigajoules_per_dth: Rational,
    pub basis: BasisRow,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BoundaryCoverageView {
    request: BoundaryCoverageRequest,
    windows: BTreeMap<BoundaryWindowKey, BoundaryWindowView>,
    state: BoundaryState,
    heat_margin: Option<BoundaryHeatMargin>,
    conversion: BoundaryConversion,
    fingerprint: Digest,
}
impl BoundaryCoverageView {
    pub fn request(&self) -> &BoundaryCoverageRequest {
        &self.request
    }
    pub fn windows(&self) -> &BTreeMap<BoundaryWindowKey, BoundaryWindowView> {
        &self.windows
    }
    pub const fn state(&self) -> BoundaryState {
        self.state
    }
    pub fn heat_margin(&self) -> Option<&BoundaryHeatMargin> {
        self.heat_margin.as_ref()
    }
    pub fn conversion(&self) -> &BoundaryConversion {
        &self.conversion
    }
    pub const fn fingerprint(&self) -> Digest {
        self.fingerprint
    }
    pub fn id(&self) -> String {
        format!("bcv_{}", self.fingerprint)
    }
    pub const fn version(&self) -> u16 {
        BOUNDARY_COVERAGE_VERSION
    }
    /// A numerical precondition only. This creates no SYS slot designation,
    /// production evidence receipt, or authority to promote any candidate.
    pub fn require_qualified(&self) -> Result<(), BoundaryError> {
        if self.state == BoundaryState::Qualified {
            Ok(())
        } else {
            Err(BoundaryError::BoundaryCoverageBelowRule)
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum BoundaryError {
    Invalid(&'static str),
    SourceMismatch,
    AvailabilityLookahead,
    BasisMismatch,
    ScheduledAsMeasured,
    MissingAnnualReceipts,
    MissingQuarterReceipts,
    UnavailableReceipts,
    NonpositiveReceipts,
    IncompleteDailySeries,
    BoundaryCoverageBelowRule,
    Arithmetic,
    InternalOnly,
    Quarter(FilingQuarterError),
    Record(RecordError),
}
impl BoundaryError {
    pub const fn refusal_code(&self) -> Option<u16> {
        match self {
            Self::SourceMismatch => Some(247),
            Self::AvailabilityLookahead => Some(208),
            Self::BasisMismatch => Some(184),
            Self::ScheduledAsMeasured => Some(245),
            Self::BoundaryCoverageBelowRule => Some(254),
            Self::MissingAnnualReceipts
            | Self::MissingQuarterReceipts
            | Self::UnavailableReceipts
            | Self::IncompleteDailySeries => Some(270),
            Self::Quarter(error) => error.refusal_code(),
            Self::Record(error) => error.refusal_code(),
            Self::Invalid(_)
            | Self::NonpositiveReceipts
            | Self::Arithmetic
            | Self::InternalOnly => None,
        }
    }
}
impl From<RecordError> for BoundaryError {
    fn from(e: RecordError) -> Self {
        Self::Record(e)
    }
}
impl From<FilingQuarterError> for BoundaryError {
    fn from(e: FilingQuarterError) -> Self {
        Self::Quarter(e)
    }
}
impl From<UnitError> for BoundaryError {
    fn from(_: UnitError) -> Self {
        Self::Arithmetic
    }
}
impl fmt::Display for BoundaryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "boundary coverage: {self:?}")
    }
}
impl std::error::Error for BoundaryError {}

impl BoundaryCoverageRequest {
    pub fn filing_sources(&self) -> Vec<&FilingQuarterSource> {
        self.annual_receipts
            .values()
            .chain(
                self.quarterly_receipts
                    .values()
                    .flat_map(|quarter| quarter.inputs.sources()),
            )
            .collect()
    }
    pub fn selections(&self) -> Vec<&FilingSelection> {
        self.filing_sources()
            .into_iter()
            .filter_map(|source| source.selected.as_ref())
            .collect()
    }
    pub fn additional_restrictions(&self) -> Vec<&SourceRestrictions> {
        std::iter::once(&self.admission.restrictions)
            .chain(std::iter::once(&self.series.admission.restrictions))
            .chain(
                self.quarterly_receipts
                    .values()
                    .map(|q| &q.contract.admission.restrictions),
            )
            .chain(
                self.adverse_heat
                    .iter()
                    .map(|bound| &bound.admission.restrictions),
            )
            .collect()
    }
    /// Needed by composite calculations before their own aggregate guard. Both
    /// declared pins and retained actual source lineages must have rights.
    pub fn declared_sources_have_rights(&self) -> bool {
        if !self.within_bounds() {
            return false;
        }
        let has = |restrictions: &SourceRestrictions, source: &SourceSha256| {
            source.as_bytes() != &[0; 32]
                && restrictions
                    .rights
                    .sources()
                    .iter()
                    .any(|right| right.source.as_bytes() == source.as_bytes())
        };
        has(&self.admission.restrictions, &self.mapping_source)
            && self
                .annual_receipts
                .values()
                .all(|source| source.source_rights_are_covered(&self.admission.restrictions.rights))
            && self
                .quarterly_receipts
                .values()
                .all(FilingQuarterRequest::declared_sources_have_rights)
            && !self.series.sources.is_empty()
            && self
                .series
                .sources
                .iter()
                .all(|source| has(&self.series.admission.restrictions, source))
            && has(
                &self.series.admission.restrictions,
                &self.series.heat_basis.source(),
            )
            && self
                .series
                .days
                .iter()
                .all(|day| has(&self.series.admission.restrictions, &day.source))
            && self.adverse_heat.as_ref().is_none_or(|bound| {
                has(&bound.admission.restrictions, &bound.source)
                    && (has(&bound.admission.restrictions, &bound.heat_basis.source())
                        || has(
                            &self.series.admission.restrictions,
                            &bound.heat_basis.source(),
                        ))
            })
    }
    /// Recheck the retained source text and complete CER series field use. A
    /// composite owner must call this before exposing any domain diagnostic.
    /// The manifest includes both declared pins and actual per-day sources.
    pub fn source_payload_is_authorized(&self, context: &ViewContext<'_>) -> bool {
        if !self.declared_sources_have_rights() || context.usage.form != DisclosureForm::TypedValue
        {
            return false;
        }
        let rights = &self.series.admission.restrictions.rights;
        let mut usage = context.usage.clone();
        usage
            .sources
            .retain(|source, _| rights.sources().contains(source));
        if rights.sources().iter().any(|source| {
            usage.sources.get(source).is_none_or(|used| {
                !used
                    .fields
                    .iter()
                    .any(|field| field.as_str() == "cer.gas.series")
            })
        }) {
            return false;
        }
        if !context.policy.rights_allow(rights, context.viewer, &usage) {
            return false;
        }
        usage.form = DisclosureForm::FreeText;
        context.policy.rights_allow(rights, context.viewer, &usage)
    }
    pub fn project(
        &self,
        sender: &Label,
        context: &ViewContext<'_>,
    ) -> Result<Projected<Result<BoundaryCoverageView, BoundaryError>>, ClaimError> {
        if !self.source_payload_is_authorized(context) {
            return Ok(Projected::NotFound);
        }
        let Ok(internal) =
            Label::new([Restriction::Internal]).and_then(|label| sender.join(&label))
        else {
            return Ok(Projected::NotFound);
        };
        project_filing_calculation(
            &self.decision.world,
            &self.selections(),
            &self.additional_restrictions(),
            &internal,
            context,
            || {
                if !matches!(context.usage.venue, DisclosureVenue::Internal(_))
                    || matches!(context.viewer.recipient(), Recipient::Public)
                {
                    return Err(BoundaryError::InternalOnly);
                }
                calculate::run(self, &internal, context)
            },
        )
    }
    fn within_bounds(&self) -> bool {
        self.series.days.len() <= MAX_BOUNDARY_DAYS
            && self.series.sources.len() <= MAX_BOUNDARY_SOURCES
            && self.series.material_witnesses.len() <= MAX_BOUNDARY_SOURCES
            && self.annual_receipts.len() <= 3
            && self.quarterly_receipts.len() <= 12
    }
}
