//! Source adapter and reexport for the single checked BoundaryCoverage owner.
//!
//! Filing and CER source owners supply admitted inputs. The numerical owner is
//! in claim so kernel screens can reuse it without a vertical-layer dependency.
pub use fpline_claim::boundary_coverage::*;

use fpline_claim::{
    ClaimError, FilingAdmission, Label, Projected, RecordError, Restriction, SourceRestrictions,
    ViewContext, project_filing_calculation,
};
use fpline_harvest::cer::{CerError, CerQuantityUnit, CerSeriesSnapshot};
use fpline_time::CivilDate;
use std::fmt;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CerBoundaryError {
    Boundary(BoundaryError),
    Cer(CerError),
    Record(RecordError),
}
impl CerBoundaryError {
    pub const fn refusal_code(&self) -> Option<u16> {
        match self {
            Self::Boundary(error) => error.refusal_code(),
            Self::Cer(error) => error.refusal_code(),
            Self::Record(error) => error.refusal_code(),
        }
    }
}
impl From<BoundaryError> for CerBoundaryError {
    fn from(error: BoundaryError) -> Self {
        Self::Boundary(error)
    }
}
impl From<CerError> for CerBoundaryError {
    fn from(error: CerError) -> Self {
        Self::Cer(error)
    }
}
impl From<RecordError> for CerBoundaryError {
    fn from(error: RecordError) -> Self {
        Self::Record(error)
    }
}
impl fmt::Display for CerBoundaryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "CER boundary input: {self:?}")
    }
}
impl std::error::Error for CerBoundaryError {}

/// Build the neutral handoff from an opaque parsed source selection. Calendar
/// and heat conventions remain explicit source-owner admissions; this adapter
/// does not guess them from point names or identical numeric heat factors.
/// All material source rights (including retained earlier revisions) are
/// rechecked, then only the exact required three-year date range is selected.
pub fn project_cer_series(
    source: &CerSeriesSnapshot,
    last_complete_year: i32,
    reporting_utc_offset_seconds: i32,
    heat_basis: BoundaryHeatBasis,
    sender: &Label,
    context: &ViewContext<'_>,
) -> Result<Projected<Result<BoundarySeries, CerBoundaryError>>, ClaimError> {
    Ok(match source.project(sender, context)? {
        Projected::Visible(Ok(selected)) => {
            // Authorization can add current sender taint to the projected
            // snapshot's identity. Bind the retained original selection here,
            // and carry that monotone taint separately in source restrictions,
            // so this handoff composes with the same original opaque input.
            let result = series(
                source,
                last_complete_year,
                reporting_utc_offset_seconds,
                heat_basis,
            )
            .map(|mut series| {
                series.admission.restrictions = selected.source_restrictions().clone();
                series
            });
            Projected::Visible(result)
        }
        Projected::Visible(Err(error)) => Projected::Visible(Err(error.into())),
        Projected::Redacted { digest, lane } => Projected::Redacted { digest, lane },
        Projected::NotFound => Projected::NotFound,
    })
}

/// Immutable operational adapter. A neutral request alone is a trusted-owner
/// calculation handoff. This adapter additionally keeps the actual parsed CER
/// selection and refuses any changed quantity, missing/duplicate row, key,
/// admission, or material lineage under unchanged source pins.
#[derive(Clone)]
pub struct CerBoundaryCoverage {
    request: BoundaryCoverageRequest,
    source: CerSeriesSnapshot,
}
impl fmt::Debug for CerBoundaryCoverage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CerBoundaryCoverage")
            .finish_non_exhaustive()
    }
}
impl CerBoundaryCoverage {
    /// Retain owner-supplied inputs; semantic checks remain lazy behind current
    /// disclosure. Construction neither authenticates a mapping nor grants access.
    pub fn from_admitted(request: BoundaryCoverageRequest, source: CerSeriesSnapshot) -> Self {
        Self { request, source }
    }

    pub fn project(
        &self,
        sender: &Label,
        context: &ViewContext<'_>,
    ) -> Result<Projected<Result<BoundaryCoverageView, CerBoundaryError>>, ClaimError> {
        if !self.request.source_payload_is_authorized(context) {
            return Ok(Projected::NotFound);
        }
        let Ok(internal) =
            Label::new([Restriction::Internal]).and_then(|label| sender.join(&label))
        else {
            return Ok(Projected::NotFound);
        };
        let mut restrictions = self.request.additional_restrictions();
        // The actual opaque source is guarded even when the declared neutral
        // handoff names different source hashes. No binding diagnostic precedes it.
        restrictions.push(self.source.source_restrictions());
        let result = project_filing_calculation(&self.request.decision.world, &self.request.selections(),
            &restrictions, &internal, context,
            || -> Result<Projected<Result<BoundaryCoverageView, CerBoundaryError>>, CerBoundaryError> {
                match self.source.project(&internal, context).map_err(RecordError::from)? {
                    Projected::Visible(Ok(_)) => {},
                    Projected::Visible(Err(error)) => return Ok(Projected::Visible(Err(error.into()))),
                    Projected::Redacted { digest, lane } => return Ok(Projected::Redacted { digest, lane }),
                    Projected::NotFound => return Ok(Projected::NotFound),
                }
                let mut actual = series(&self.source, self.request.last_complete_year,
                    self.request.reporting_utc_offset_seconds, self.request.series.heat_basis.clone())?;
                // A previous authorized projection may add restrictions. It
                // cannot remove source taint or a material source licence.
                actual.admission.restrictions = SourceRestrictions {
                    label: actual.admission.restrictions.label.join(&self.request.series.admission.restrictions.label)
                        .map_err(RecordError::from)?,
                    rights: actual.admission.restrictions.rights.join(&self.request.series.admission.restrictions.rights)
                        .map_err(RecordError::from)?,
                };
                // Row order is irrelevant but multiplicity is not. Source
                // locators distinguish duplicates even when their amounts agree.
                let canonical_days = |days: &[BoundaryEnergyDay]| {
                    let mut rows = days.to_vec();
                    rows.sort_by(|a, b| a.date.cmp(&b.date).then(a.source.cmp(&b.source))
                        .then(a.locator.cmp(&b.locator))
                        .then_with(|| a.energy_gj.map(|v| (v.numerator(), v.denominator()))
                            .cmp(&b.energy_gj.map(|v| (v.numerator(), v.denominator())))));
                    rows
                };
                let mut declared = self.request.series.clone();
                declared.days = canonical_days(&declared.days); actual.days = canonical_days(&actual.days);
                if actual != declared { return Err(BoundaryError::SourceMismatch.into()); }
                Ok(match self.request.project(&internal, context).map_err(RecordError::from)? {
                    Projected::Visible(value) => Projected::Visible(value.map_err(CerBoundaryError::from)),
                    Projected::Redacted { digest, lane } => Projected::Redacted { digest, lane },
                    Projected::NotFound => Projected::NotFound,
                })
            })?;
        Ok(match result {
            Projected::Visible(Ok(value)) => value,
            Projected::Visible(Err(error)) => Projected::Visible(Err(error)),
            Projected::Redacted { digest, lane } => Projected::Redacted { digest, lane },
            Projected::NotFound => Projected::NotFound,
        })
    }
}

fn series(
    source: &CerSeriesSnapshot,
    last_complete_year: i32,
    offset: i32,
    heat_basis: BoundaryHeatBasis,
) -> Result<BoundarySeries, CerBoundaryError> {
    if !(3..=9998).contains(&last_complete_year) {
        return Err(BoundaryError::Invalid("CER panel years").into());
    }
    let period = BoundaryWindowKey::Annual(last_complete_year).period(offset)?;
    if period.end() > source.cut().at() {
        return Err(BoundaryError::AvailabilityLookahead.into());
    }
    let first =
        CivilDate::new(last_complete_year - 2, 1, 1).map_err(|_| BoundaryError::Arithmetic)?;
    let end =
        CivilDate::new(last_complete_year + 1, 1, 1).map_err(|_| BoundaryError::Arithmetic)?;
    let mut days = Vec::new();
    for row in source
        .rows()
        .iter()
        .filter(|row| row.date >= first && row.date < end)
    {
        if row
            .energy
            .as_ref()
            .is_some_and(|value| value.unit() != CerQuantityUnit::GigajoulesPerDay)
        {
            return Err(BoundaryError::BasisMismatch.into());
        }
        days.push(BoundaryEnergyDay {
            date: row.date,
            energy_gj: row.energy.as_ref().map(|value| value.value()),
            source: source.capture().source_sha256,
            locator: row.locator.clone(),
        });
        if days.len() > MAX_BOUNDARY_DAYS {
            return Err(BoundaryError::Invalid("CER panel row bound").into());
        }
    }
    let source_key = source.key();
    let key = BoundarySeriesKey {
        company: source_key.company.clone(),
        pipeline: source_key.pipeline.clone(),
        point: source_key.point.clone(),
        direction: source_key.direction.clone(),
        trade_type: source_key.trade_type.clone(),
        commodity: source_key.commodity.clone(),
        product: source_key.product.clone(),
    };
    Ok(BoundarySeries {
        key,
        kind: BoundarySeriesKind::ReportedGasEnergy,
        decision: source.scope().clone(),
        cut: source.cut().clone(),
        publication: source.capture().publication,
        retrieved_at: source.capture().retrieved_at,
        admission: FilingAdmission {
            restrictions: source.source_restrictions().clone(),
            ..source.capture().admission.clone()
        },
        selection_digest: source.fingerprint(),
        material_sequence: source.material_sequence(),
        material_availability: source.material_availability(),
        material_witnesses: source.material_witnesses().clone(),
        sources: source.material_sources().clone(),
        reporting_utc_offset_seconds: offset,
        heat_basis,
        days,
    })
}
