//! Comparison C consumes the shared coverage owner; it never recomputes a ratio.
use super::*;
use fpline_claim::boundary_coverage::{
    BoundaryCoverageRequest, BoundaryCoverageView, BoundaryError, BoundaryHeatBasis,
    BoundarySystemScope, BoundaryWindowKey, BoundaryWindowView,
};
use fpline_claim::filing_calculation::{CivilDate, Digest, Instant};
use fpline_claim::{DisclosureForm, Existence, GuardedOutput, SourceRestrictions, guard};
use std::cmp::Ordering;

/// Required source-use field when returning a cited comparison-C explanation.
pub const CER_EXPLANATION_FIELD: &str = "cer.comparison.explanation";

/// Causes are admitted source interpretations, not explanations inferred from
/// a coincident number. Physical attribution remains outside this screen.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CerExplanationCause {
    CalendarConvention,
    EntityConvention,
    Monchy2020Exception,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CerDayCitation {
    pub source: SourceSha256,
    pub locator: String,
}

/// A cited interpretation bound to the exact coverage input/result identity.
/// Monchy exceptions name the actual affected source rows. A year-wide flag
/// cannot excuse another quarter, a different source, or a later revision.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CerExplanation {
    pub cause: CerExplanationCause,
    pub boundary_fingerprint: Digest,
    pub source: SourceSha256,
    pub locator: String,
    pub admission: FilingAdmission,
    pub affected_days: BTreeMap<CivilDate, CerDayCitation>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CerComparisonInputs {
    pub boundary: BoundaryCoverageRequest,
    pub explanations: BTreeMap<BoundaryWindowKey, CerExplanation>,
}
impl CerComparisonInputs {
    pub(super) fn source_payload_is_authorized(
        &self,
        sender: &Label,
        context: &ViewContext<'_>,
    ) -> bool {
        if !self.boundary.source_payload_is_authorized(context) {
            return false;
        }
        self.explanations.values().all(|explanation| {
            let restrictions = &explanation.admission.restrictions;
            let Ok(label) = sender.join(&restrictions.label) else {
                return false;
            };
            let mut usage = context.usage.clone();
            usage
                .sources
                .retain(|source, _| restrictions.rights.sources().contains(source));
            if restrictions.rights.sources().iter().any(|source| {
                usage.sources.get(source).is_none_or(|used| {
                    !used
                        .fields
                        .iter()
                        .any(|field| field.as_str() == CER_EXPLANATION_FIELD)
                })
            }) {
                return false;
            }
            [DisclosureForm::TypedValue, DisclosureForm::FreeText]
                .into_iter()
                .all(|form| {
                    usage.form = form;
                    let usage_context = ViewContext {
                        usage: &usage,
                        ..*context
                    };
                    matches!(
                        guard(
                            Some(GuardedOutput {
                                world: &self.boundary.decision.world,
                                label: &label,
                                existence: &Existence::ContentOnly,
                                digest: explanation.boundary_fingerprint,
                                rights: &restrictions.rights,
                            }),
                            &usage_context,
                            || ()
                        ),
                        Ok(Projected::Visible(()))
                    )
                })
        })
    }
    pub(super) fn declared_sources_have_rights(&self) -> bool {
        let has = |source: SourceSha256, restrictions: &SourceRestrictions| {
            source.as_bytes() != &[0; 32]
                && restrictions
                    .rights
                    .sources()
                    .iter()
                    .any(|right| right.source.as_bytes() == source.as_bytes())
        };
        self.explanations.len() <= 5
            && self.boundary.declared_sources_have_rights()
            && self.explanations.values().all(|explanation| {
                explanation.affected_days.len() <= 366
                    && has(explanation.source, &explanation.admission.restrictions)
                    && explanation.affected_days.values().all(|day| {
                        has(day.source, &explanation.admission.restrictions)
                            || has(day.source, &self.boundary.series.admission.restrictions)
                    })
            })
    }
    pub(super) fn additional_restrictions(&self) -> Vec<&SourceRestrictions> {
        self.boundary
            .additional_restrictions()
            .into_iter()
            .chain(
                self.explanations
                    .values()
                    .map(|explanation| &explanation.admission.restrictions),
            )
            .collect()
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CerComparison {
    /// Independently unsupported: the source owner supplied no matched series.
    NoMatchedSeries,
    Compared(Box<CerComparisonView>),
    Refused(CrossScheduleError),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CerWindowClass {
    /// A border point may carry only part of a system's receipts.
    Coverage,
    WithinHeatBound,
    Explained(CerExplanationCause),
    /// The posted factor does not supply an independent error bound.
    ExplainedUnboundedFixedHeat,
    UndecidableHeatBasis,
    IssuerDiscrepancy,
    Refused(BoundaryError),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CerWindowView {
    pub boundary: BoundaryWindowView,
    pub delta_dth: Option<Rational>,
    pub relative_delta: Option<Rational>,
    pub discrepancy_threshold: Option<Rational>,
    pub class: CerWindowClass,
    pub explanation: Option<CerExplanation>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CerComparisonView {
    /// Retains the complete required panel and all original source bindings.
    pub coverage: BoundaryCoverageView,
    /// This filer's annual window and its four quarters, including refusals.
    /// Filtering out failed windows cannot shrink the required denominator.
    pub windows: BTreeMap<BoundaryWindowKey, CerWindowView>,
}

pub(super) fn compare(
    screen: &CrossScheduleSnapshot,
    case: &CrossScheduleCase,
    input: &CerComparisonInputs,
    sender: &Label,
    context: &ViewContext<'_>,
) -> Result<CerComparisonView, CrossScheduleError> {
    let request = &input.boundary;
    if request.cid != case.key.cid
        || request.system != case.key.system
        || request.family != case.family
        || request.decision != screen.decision
        || request.cut != screen.cut
        || request.policy != screen.policy
        || request.reporting_utc_offset_seconds != screen.reporting_utc_offset_seconds
        || request.energy_basis != screen.energy_basis
        || !(request.last_complete_year.saturating_sub(2)..=request.last_complete_year)
            .contains(&case.key.year)
        || !same_system(&request.filing_system, &case.system)
    {
        return Err(CrossScheduleError::CerSupportMismatch);
    }
    for ((year, _), quarter) in &request.quarterly_receipts {
        if *year == case.key.year && quarter.contract.vintage != case.vintage {
            return Err(CrossScheduleError::SourceMismatch);
        }
    }
    if let Some(annual) = request.annual_receipts.get(&case.key.year) {
        if !annual.binding.source_sha256s.contains(&case.annual_source) {
            return Err(CrossScheduleError::SourceMismatch);
        }
        if let Some(selected) = &annual.selected
            && (selected.fact().key().vintage != case.vintage
                || selected.fact().filing_id() != &case.annual_filing_id
                || selected.fact().source_sha256() != case.annual_source)
        {
            return Err(CrossScheduleError::SourceMismatch);
        }
    }
    // If B also carries receipts, both comparisons must use the very same
    // admitted source slots and selections, not merely equal amounts. Missing
    // a C annual cannot bypass this check while retaining inconsistent quarters.
    if case.annual_quarters.iter().any(|line| {
        line.line == Page520Line::Receipts
            && (request.annual_receipts.get(&case.key.year) != Some(&line.annual)
                || line.quarters.iter().any(|quarter| {
                    request
                        .quarterly_receipts
                        .get(&(case.key.year, quarter.quarter))
                        != Some(quarter)
                }))
    }) {
        return Err(CrossScheduleError::SourceMismatch);
    }
    let coverage = match request.project(sender, context) {
        Ok(Projected::Visible(value)) => value?,
        _ => return Err(CrossScheduleError::DisclosureUnavailable),
    };
    for (key, explanation) in &input.explanations {
        validate_explanation(screen, case, &coverage, *key, explanation)?;
    }
    let mut windows = BTreeMap::new();
    for (key, window) in coverage
        .windows()
        .iter()
        .filter(|(key, _)| key.year() == case.key.year)
    {
        let explanation = input.explanations.get(key).cloned();
        let mut result = CerWindowView {
            boundary: window.clone(),
            delta_dth: None,
            relative_delta: None,
            discrepancy_threshold: None,
            class: CerWindowClass::Coverage,
            explanation,
        };
        if let Some(error) = window.refusal() {
            result.class = CerWindowClass::Refused(error.clone());
        } else {
            let ratio = window.share().ok_or(CrossScheduleError::Arithmetic)?;
            let numerator = window
                .numerator_dth()
                .ok_or(CrossScheduleError::Arithmetic)?;
            let denominator = window
                .receipts_dth()
                .ok_or(CrossScheduleError::Arithmetic)?;
            result.delta_dth = Some(numerator.checked_sub(denominator)?);
            result.relative_delta = Some(ratio.checked_sub(Rational::ONE)?);
            result.discrepancy_threshold = request
                .adverse_heat
                .as_ref()
                .map(|bound| Rational::ONE.checked_add(bound.adverse_fraction))
                .transpose()?;
            result.class = classify(
                ratio,
                result.discrepancy_threshold,
                &request.series.heat_basis,
                result.explanation.as_ref(),
            );
        }
        windows.insert(*key, result);
    }
    if windows.len() != 5 {
        return Err(CrossScheduleError::CerSupportMismatch);
    }
    Ok(CerComparisonView { coverage, windows })
}

fn same_system(boundary: &BoundarySystemScope, screen: &FuelSystemScope) -> bool {
    match (boundary, screen) {
        (BoundarySystemScope::LegacyPageLines, FuelSystemScope::LegacyPageLines) => true,
        (
            BoundarySystemScope::Xbrl {
                system_axis: a,
                system_member: b,
            },
            FuelSystemScope::Xbrl {
                system_axis: x,
                system_member: y,
                ..
            },
        ) => a == x && b == y,
        _ => false,
    }
}

fn classify(
    ratio: Rational,
    threshold: Option<Rational>,
    heat: &BoundaryHeatBasis,
    explanation: Option<&CerExplanation>,
) -> CerWindowClass {
    if super::calculate::compare(ratio, Rational::ONE) != Ordering::Greater {
        return CerWindowClass::Coverage;
    }
    if let Some(threshold) = threshold {
        if super::calculate::compare(ratio, threshold) != Ordering::Greater {
            return CerWindowClass::WithinHeatBound;
        }
        return match explanation {
            Some(explanation) => CerWindowClass::Explained(explanation.cause),
            None => CerWindowClass::IssuerDiscrepancy,
        };
    }
    match explanation {
        Some(explanation) => CerWindowClass::Explained(explanation.cause),
        None if matches!(heat, BoundaryHeatBasis::Fixed { .. }) => {
            CerWindowClass::ExplainedUnboundedFixedHeat
        }
        None => CerWindowClass::UndecidableHeatBasis,
    }
}

fn validate_explanation(
    screen: &CrossScheduleSnapshot,
    case: &CrossScheduleCase,
    coverage: &BoundaryCoverageView,
    key: BoundaryWindowKey,
    explanation: &CerExplanation,
) -> Result<(), CrossScheduleError> {
    if key.year() != case.key.year
        || explanation.boundary_fingerprint != coverage.fingerprint()
        || !coverage.windows().contains_key(&key)
    {
        return Err(CrossScheduleError::CerSupportMismatch);
    }
    explanation.admission.fingerprint()?;
    let at = match &screen.policy {
        FilingVintagePolicy::LatestAsKnownAt(at) => *at,
        _ => screen.cut.at(),
    };
    if explanation.admission.sequence > screen.cut.sequence()
        || !explanation.admission.available_to_decider.available_by(at)
    {
        return Err(CrossScheduleError::AvailabilityLookahead);
    }
    if explanation.locator.trim().is_empty()
        || explanation.locator.len() > 4096
        || explanation.locator.chars().any(char::is_control)
    {
        return Err(CrossScheduleError::Invalid("CER explanation citation"));
    }
    if explanation.cause == CerExplanationCause::Monchy2020Exception {
        if coverage.request().series_key.point != "Monchy"
            || key.year() != 2020
            || explanation.affected_days.is_empty()
        {
            return Err(CrossScheduleError::CerSupportMismatch);
        }
    } else if !explanation.affected_days.is_empty() {
        return Err(CrossScheduleError::Invalid(
            "only a dated exception names affected days",
        ));
    }
    let period = key.period(screen.reporting_utc_offset_seconds)?;
    for (date, citation) in &explanation.affected_days {
        let at = Instant::from_utc(*date, 0, 0, 0)
            .and_then(|at| at.checked_add_seconds(-i64::from(screen.reporting_utc_offset_seconds)))
            .map_err(|_| CrossScheduleError::Arithmetic)?;
        if at < period.start()
            || at >= period.end()
            || !coverage.request().series.days.iter().any(|day| {
                day.date == *date
                    && day.energy_gj.is_some()
                    && day.source == citation.source
                    && day.locator == citation.locator
            })
        {
            return Err(CrossScheduleError::CerSupportMismatch);
        }
    }
    Ok(())
}
