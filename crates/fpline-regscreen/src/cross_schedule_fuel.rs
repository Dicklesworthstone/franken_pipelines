//! Source-bound Form 2/3Q cross-schedule arithmetic (BD-084).
//!
//! A compares the declared station roster with filed Page 520 fuel. B compares
//! annual Page 520 observations with the shared source-bearing quarter helper.
//! The separate Page 518 check is a reported-number diagnostic. These are
//! internal screens, never physical gas balances, capacity or tariff findings.
//! CER comparison C reuses the guarded BD-059 boundary/window owner. No result
//! qualifies an official known-answer gate or designates a system slot.

mod calculate;
mod cer;
mod explanation;
pub use cer::*;
pub use explanation::*;

use fpline_claim::filing_quarters::{
    FilingQuarterError, FilingQuarterFamily, FilingQuarterRequest, FilingQuarterSource,
    FilingQuarterView,
};
use fpline_claim::{
    ClaimError, DisclosureVenue, FilingAdmission, FilingDecisionScope, FilingDimensionValue,
    FilingQName, FilingSelection, FilingVintage, FilingVintagePolicy, Label, Projected, QueryCut,
    Recipient, RecordError, Restriction, ScopeId, SourceSha256, ViewContext,
    project_filing_calculation,
};
use fpline_units::{BasisRow, Rational, UnitError};
use std::{collections::BTreeMap, fmt};

pub const MAX_FUEL_CASES: usize = 256;
pub const MAX_STATION_ROWS: usize = 1024;
pub const MAX_QUARTER_LINES: usize = 16;
pub const MAX_SOURCE_SLOTS: usize = 4096;

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct FuelCaseKey {
    pub cid: ScopeId,
    pub year: i32,
    pub system: ScopeId,
}

/// Legacy systems are an explicit source-owner interpretation of exact pinned
/// cells. XBRL systems retain the actual system member and station axis; no
/// default or total member is silently treated as an individual system.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum FuelSystemScope {
    LegacyPageLines,
    Xbrl {
        system_axis: FilingQName,
        system_member: FilingDimensionValue,
        station_axis: FilingQName,
    },
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FuelCitation {
    pub source: SourceSha256,
    pub locator: String,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum StationRowRole {
    Fuel,
    /// A source-owner interpretation with an actual cited source coordinate.
    /// Numeric equality alone cannot promote an ordinary station to subtotal.
    DeclaredSubtotal(FuelCitation),
    NonFuel(FuelCitation),
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StationFuelRow {
    pub id: ScopeId,
    pub role: StationRowRole,
    pub source: FilingQuarterSource,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StationFuelInputs {
    pub page520_fuel: FilingQuarterSource,
    /// The entire declared Page 508 roster, including nonfuel and subtotal rows.
    /// This does not assert that an external filing census has been completed.
    pub stations: Vec<StationFuelRow>,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Page520Line {
    Receipts,
    DeliveriesIncludingFuel,
    Fuel,
    Lauf,
    FiledTotal,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AnnualQuarterLine {
    pub id: ScopeId,
    pub line: Page520Line,
    pub annual: FilingQuarterSource,
    pub quarters: [FilingQuarterRequest; 4],
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PeakDayInputs {
    pub page520_deliveries_including_fuel: FilingQuarterSource,
    pub page518_reported_peak_day: FilingQuarterSource,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CrossScheduleCase {
    pub key: FuelCaseKey,
    pub system: FuelSystemScope,
    pub family: FilingQuarterFamily,
    pub vintage: FilingVintage,
    pub annual_filing_id: ScopeId,
    pub annual_source: SourceSha256,
    pub station_fuel: Option<StationFuelInputs>,
    pub annual_quarters: Vec<AnnualQuarterLine>,
    pub peak_day: Option<PeakDayInputs>,
}

/// One admitted mapping and knowledge cut for the complete declared roster.
/// The tolerance is fixed here at max(1 Dth, abs(reference)/1,000,000); its source
/// row is pinned separately and cannot be widened by a caller-provided number.
/// Signed LAUF remains signed. No receipts-deliveries-fuel formula is supplied.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CrossScheduleSnapshot {
    pub id: ScopeId,
    pub mapping_source: SourceSha256,
    pub tolerance_source: SourceSha256,
    pub admission: FilingAdmission,
    pub decision: FilingDecisionScope,
    pub cut: QueryCut,
    pub policy: FilingVintagePolicy,
    pub reporting_utc_offset_seconds: i32,
    pub energy_basis: BasisRow,
    pub cases: Vec<CrossScheduleCase>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum FuelObservation {
    Exact(Rational),
    Absent,
    Nil(ScopeId),
    Withdrawn(ScopeId),
    UnknownAccuracy,
    NonFuel,
}
impl FuelObservation {
    pub const fn value(&self) -> Option<Rational> {
        if let Self::Exact(value) = self {
            Some(*value)
        } else {
            None
        }
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FuelUnsupported {
    EmptyStationRoster,
    AmbiguousSubtotal,
    SubtotalNotEstablished,
    NegativeFuel,
    ConstructionIdentity,
    NegativeDeliveries,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FuelScreenClass {
    Consistent,
    ExplainedSubtotal,
    ExplainedDocumentary(FuelExplanationCause),
    IssuerDiscrepancy,
    MissingInputs,
    Unsupported(FuelUnsupported),
}
impl FuelScreenClass {
    pub const fn refusal_code(self) -> Option<u16> {
        if matches!(self, Self::MissingInputs) {
            Some(270)
        } else {
            None
        }
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StationFuelObservation {
    pub id: ScopeId,
    pub role: StationRowRole,
    pub observation: FuelObservation,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StationFuelView {
    pub page520_fuel: FuelObservation,
    pub stations: Vec<StationFuelObservation>,
    pub raw_station_sum: Option<Rational>,
    pub adjusted_station_sum: Option<Rational>,
    pub raw_delta: Option<Rational>,
    pub adjusted_delta: Option<Rational>,
    pub raw_relative_delta: Option<Rational>,
    pub adjusted_relative_delta: Option<Rational>,
    pub tolerance_dth: Option<Rational>,
    /// Positive rows equal to the sum of the other fuel rows within tolerance.
    /// Candidates are evidence of a hazard, not authority to delete a station.
    pub subtotal_candidates: Vec<ScopeId>,
    pub excluded_subtotal: Option<ScopeId>,
    pub class: FuelScreenClass,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AnnualQuarterView {
    pub line: Page520Line,
    pub annual: FuelObservation,
    pub quarters: BTreeMap<u8, Result<FilingQuarterView, FilingQuarterError>>,
    pub quarter_sum: Option<Rational>,
    pub delta: Option<Rational>,
    pub tolerance_dth: Option<Rational>,
    pub class: FuelScreenClass,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CapacityInference {
    UnsupportedReportedNumbersOnly,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PeakDayView {
    pub annual_deliveries: FuelObservation,
    pub reported_peak_day: FuelObservation,
    /// The specified historical diagnostic uses 365, including leap years.
    pub divisor_days: u16,
    pub average_daily_deliveries: Option<Rational>,
    pub class: FuelScreenClass,
    pub capacity: CapacityInference,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CrossScheduleCaseView {
    pub station_fuel: Option<Result<StationFuelView, CrossScheduleError>>,
    pub annual_quarters: BTreeMap<ScopeId, Result<AnnualQuarterView, CrossScheduleError>>,
    pub peak_day: Option<Result<PeakDayView, CrossScheduleError>>,
    pub cer_comparison: CerComparison,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CrossScheduleView {
    /// Full inputs remain available to the authorized reader, including absent
    /// slots, parser/source/filing identities and every ignored nonfuel row.
    pub snapshot: CrossScheduleSnapshot,
    pub cases: BTreeMap<FuelCaseKey, CrossScheduleCaseView>,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CrossSchedulePurpose {
    ReportedArithmetic,
    MeterBias,
    LaufBehavior,
    PhysicalCapacity,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CrossScheduleError {
    Invalid(&'static str),
    SourceMismatch,
    Duplicate,
    AvailabilityLookahead,
    BasisMismatch,
    NonNumeric,
    InternalOnly,
    NonIdentifiable,
    Arithmetic,
    CerSupportMismatch,
    Boundary(fpline_claim::boundary_coverage::BoundaryError),
    /// Internal propagation only; the public projection returns NotFound.
    DisclosureUnavailable,
    Quarter(FilingQuarterError),
    Record(RecordError),
}
impl CrossScheduleError {
    pub const fn refusal_code(&self) -> Option<u16> {
        match self {
            Self::NonIdentifiable => Some(104),
            Self::CerSupportMismatch => Some(103),
            Self::SourceMismatch => Some(247),
            Self::AvailabilityLookahead => Some(208),
            Self::BasisMismatch | Self::NonNumeric => Some(184),
            Self::Quarter(error) => error.refusal_code(),
            Self::Boundary(error) => error.refusal_code(),
            Self::Record(error) => error.refusal_code(),
            _ => None,
        }
    }
}
impl From<RecordError> for CrossScheduleError {
    fn from(e: RecordError) -> Self {
        Self::Record(e)
    }
}
impl From<FilingQuarterError> for CrossScheduleError {
    fn from(e: FilingQuarterError) -> Self {
        Self::Quarter(e)
    }
}
impl From<fpline_claim::boundary_coverage::BoundaryError> for CrossScheduleError {
    fn from(e: fpline_claim::boundary_coverage::BoundaryError) -> Self {
        Self::Boundary(e)
    }
}
impl From<UnitError> for CrossScheduleError {
    fn from(_: UnitError) -> Self {
        Self::Arithmetic
    }
}
impl fmt::Display for CrossScheduleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "cross-schedule screen: {self:?}")
    }
}
impl std::error::Error for CrossScheduleError {}

impl CrossScheduleSnapshot {
    pub fn project(
        &self,
        sender: &Label,
        context: &ViewContext<'_>,
    ) -> Result<Projected<Result<CrossScheduleView, CrossScheduleError>>, ClaimError> {
        self.project_for(CrossSchedulePurpose::ReportedArithmetic, sender, context)
    }
    pub fn project_for(
        &self,
        purpose: CrossSchedulePurpose,
        sender: &Label,
        context: &ViewContext<'_>,
    ) -> Result<Projected<Result<CrossScheduleView, CrossScheduleError>>, ClaimError> {
        self.project_for_with_cer(purpose, &BTreeMap::new(), sender, context)
    }
    /// Run all three comparisons with the original source-bearing coverage
    /// requests. An earlier projected ratio is never accepted as an input.
    pub fn project_with_cer(
        &self,
        cer: &BTreeMap<FuelCaseKey, CerComparisonInputs>,
        sender: &Label,
        context: &ViewContext<'_>,
    ) -> Result<Projected<Result<CrossScheduleView, CrossScheduleError>>, ClaimError> {
        self.project_for_with_cer(
            CrossSchedulePurpose::ReportedArithmetic,
            cer,
            sender,
            context,
        )
    }
    pub fn project_for_with_cer(
        &self,
        purpose: CrossSchedulePurpose,
        cer: &BTreeMap<FuelCaseKey, CerComparisonInputs>,
        sender: &Label,
        context: &ViewContext<'_>,
    ) -> Result<Projected<Result<CrossScheduleView, CrossScheduleError>>, ClaimError> {
        self.project_for_with_explanations(purpose, cer, &BTreeMap::new(), sender, context)
    }
    /// Classify supported discrepancies with separately admitted documentary
    /// evidence. The original arithmetic, source selections and unsupported
    /// dispositions remain intact. An explanation is never an input value.
    pub fn project_with_explanations(
        &self,
        cer: &BTreeMap<FuelCaseKey, CerComparisonInputs>,
        explanations: &BTreeMap<FuelComparisonKey, FuelExplanation>,
        sender: &Label,
        context: &ViewContext<'_>,
    ) -> Result<Projected<Result<CrossScheduleView, CrossScheduleError>>, ClaimError> {
        self.project_for_with_explanations(
            CrossSchedulePurpose::ReportedArithmetic, cer, explanations, sender, context,
        )
    }
    pub fn project_for_with_explanations(
        &self,
        purpose: CrossSchedulePurpose,
        cer: &BTreeMap<FuelCaseKey, CerComparisonInputs>,
        explanations: &BTreeMap<FuelComparisonKey, FuelExplanation>,
        sender: &Label,
        context: &ViewContext<'_>,
    ) -> Result<Projected<Result<CrossScheduleView, CrossScheduleError>>, ClaimError> {
        if !self.within_bounds()
            || cer.len() > MAX_FUEL_CASES
            || explanations.len() > MAX_FUEL_EXPLANATIONS
            || explanations.values().any(|explanation|
                !explanation.source_payload_is_authorized(&self.decision, sender, context))
            || cer.values().any(|input| {
                !input.declared_sources_have_rights()
                    || !input.source_payload_is_authorized(sender, context)
                    || input.boundary.decision.world != self.decision.world
            })
        {
            return Ok(Projected::NotFound);
        }
        let own_sources = self.annual_sources();
        let quarters: Vec<_> = self
            .cases
            .iter()
            .flat_map(|case| &case.annual_quarters)
            .flat_map(|line| &line.quarters)
            .collect();
        let has_right = |source: &SourceSha256| {
            source.as_bytes() != &[0; 32]
                && self
                    .admission
                    .restrictions
                    .rights
                    .sources()
                    .iter()
                    .any(|right| right.source.as_bytes() == source.as_bytes())
        };
        if !has_right(&self.mapping_source)
            || !has_right(&self.tolerance_source)
            || self
                .cases
                .iter()
                .any(|case| !has_right(&case.annual_source))
            || own_sources.iter().any(|source| {
                !source.source_rights_are_covered(&self.admission.restrictions.rights)
            })
            || self
                .citations()
                .iter()
                .any(|citation| !has_right(&citation.source))
            || quarters
                .iter()
                .any(|quarter| !quarter.declared_sources_have_rights())
        {
            return Ok(Projected::NotFound);
        }
        let selected: Vec<&FilingSelection> = own_sources
            .iter()
            .filter_map(|source| source.selected.as_ref())
            .chain(quarters.iter().flat_map(|quarter| {
                quarter
                    .inputs
                    .sources()
                    .into_iter()
                    .filter_map(|source| source.selected.as_ref())
            }))
            .chain(cer.values().flat_map(|input| input.boundary.selections()))
            .collect();
        let restrictions: Vec<_> = std::iter::once(&self.admission.restrictions)
            .chain(
                quarters
                    .iter()
                    .map(|quarter| &quarter.contract.admission.restrictions),
            )
            .chain(
                cer.values()
                    .flat_map(|input| input.additional_restrictions()),
            )
            .chain(explanations.values().map(|explanation| &explanation.admission.restrictions))
            .collect();
        let Ok(internal) =
            Label::new([Restriction::Internal]).and_then(|label| sender.join(&label))
        else {
            return Ok(Projected::NotFound);
        };
        let projected = project_filing_calculation(
            &self.decision.world,
            &selected,
            &restrictions,
            &internal,
            context,
            || {
                if !matches!(context.usage.venue, DisclosureVenue::Internal(_))
                    || matches!(context.viewer.recipient(), Recipient::Public)
                {
                    return Err(CrossScheduleError::InternalOnly);
                }
                if purpose != CrossSchedulePurpose::ReportedArithmetic {
                    return Err(CrossScheduleError::NonIdentifiable);
                }
                if cer
                    .keys()
                    .any(|key| !self.cases.iter().any(|case| &case.key == key))
                {
                    return Err(CrossScheduleError::CerSupportMismatch);
                }
                let mut view = calculate::snapshot(self, cer, &internal, context)?;
                explanation::apply(&mut view, explanations)?;
                Ok(view)
            },
        )?;
        Ok(match projected {
            Projected::Visible(Err(CrossScheduleError::DisclosureUnavailable)) => {
                Projected::NotFound
            }
            other => other,
        })
    }
    fn within_bounds(&self) -> bool {
        if self.cases.len() > MAX_FUEL_CASES {
            return false;
        }
        let mut slots = 0usize;
        for case in &self.cases {
            if case.annual_quarters.len() > MAX_QUARTER_LINES {
                return false;
            }
            if let Some(a) = &case.station_fuel {
                if a.stations.len() > MAX_STATION_ROWS {
                    return false;
                }
                slots += a.stations.len() + 1;
            }
            slots += case.annual_quarters.len() * 9 + usize::from(case.peak_day.is_some()) * 2;
            if slots > MAX_SOURCE_SLOTS {
                return false;
            }
        }
        true
    }
    fn annual_sources(&self) -> Vec<&FilingQuarterSource> {
        let mut sources = Vec::new();
        for case in &self.cases {
            if let Some(input) = &case.station_fuel {
                sources.push(&input.page520_fuel);
                sources.extend(input.stations.iter().map(|row| &row.source));
            }
            sources.extend(case.annual_quarters.iter().map(|line| &line.annual));
            if let Some(input) = &case.peak_day {
                sources.extend([
                    &input.page520_deliveries_including_fuel,
                    &input.page518_reported_peak_day,
                ]);
            }
        }
        sources
    }
    fn citations(&self) -> Vec<&FuelCitation> {
        self.cases
            .iter()
            .filter_map(|case| case.station_fuel.as_ref())
            .flat_map(|input| &input.stations)
            .filter_map(|row| match &row.role {
                StationRowRole::DeclaredSubtotal(citation) | StationRowRole::NonFuel(citation) => {
                    Some(citation)
                }
                StationRowRole::Fuel => None,
            })
            .collect()
    }
}
