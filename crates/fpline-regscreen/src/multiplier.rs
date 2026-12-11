//! Exact, source-bound annual oil-index reconstruction (BD-078).
//!
//! This pure boundary consumes an owner's already selected notice, calendar,
//! precision and monthly release pins. It never fetches sources, selects between
//! conflicting authorities, authenticates receipts or produces a qualifying KA.
//! Published annual figures bind when declared; the independently calculated
//! monthly mean remains visible as a diagnostic. The published multiplier is
//! used only after reconstruction as an immutable six-decimal comparator.
//!
//! Formula reference: the official GPO publication of FR Doc 2026-09998,
//! <https://www.govinfo.gov/content/pkg/FR-2026-05-19/html/2026-09998.htm>.
//! Its annual figures, named unadjusted series and signed adjustment illustrate
//! this profile; no current series, year, offset or rounding mode is a default.
//! Synthetic arithmetic tests do not replace BD-061/065 sealed source captures.

mod fingerprint;
mod input;

pub use input::{
    AnnualPrecision, MAX_MULTIPLIER_TEXT_BYTES, MAX_NOTICE_HISTORY, MonthlyCalendar,
    MonthlyObservation, MonthlySet, MonthlySetSpec, NoticeBasis, NoticeBasisSpec,
    NoticeContext, NoticeHistoryEvidence, NoticeHistoryRole, ObservationStatus,
    PinnedRounding, PublishedAnnualFigure, SourcePin, SourcePinSpec,
};
/// Shared bounded lexical profile for published decimal observations.
pub(crate) fn source_rational(token: &str) -> Result<Rational, MultiplierError> {
    Ok(input::decimal(token)?.value)
}

/// Parse the explicitly signed source percentage once, preserving the same
/// bounded lexical rule used to validate a NoticeBasis.
pub fn source_signed_adjustment(token: &str) -> Result<Rational, MultiplierError> {
    input::adjustment(token)
}

use fingerprint::Fingerprint;
use fpline_units::{Digest, Rational, RoundedInteger, UnitError};
use std::fmt;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum MultiplierError {
    Invalid(&'static str),
    WorldMismatch,
    AvailabilityLookahead,
    VintageUnspecified,
    SeriesMismatch,
    MonthlyVintageMismatch,
    MonthlySetMismatch,
    PrecisionUnstated,
    AdjustmentMismatch,
    PublishedMismatch { computed_millionths: i128, published_millionths: i128 },
    Arithmetic(UnitError),
}
impl MultiplierError {
    pub const fn refusal_code(&self) -> Option<u16> {
        match self {
            Self::WorldMismatch => Some(305),
            Self::AvailabilityLookahead => Some(208),
            Self::VintageUnspecified => Some(221),
            _ => None,
        }
    }
}
impl From<UnitError> for MultiplierError {
    fn from(error: UnitError) -> Self { Self::Arithmetic(error) }
}
impl fmt::Display for MultiplierError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(reason) => f.write_str(reason),
            Self::WorldMismatch => f.write_str("305 WorldMismatch"),
            Self::AvailabilityLookahead => f.write_str("208 AvailabilityLookahead"),
            Self::VintageUnspecified => f.write_str("221 VintageUnspecified"),
            Self::SeriesMismatch => f.write_str("monthly series does not match the notice"),
            Self::MonthlyVintageMismatch => f.write_str("monthly release snapshot mismatch"),
            Self::MonthlySetMismatch => f.write_str("monthly set differs from the notice's exact pin"),
            Self::PrecisionUnstated => f.write_str("notice annual precision remains unstated"),
            Self::AdjustmentMismatch => f.write_str("signed adjustment disagrees with its source token"),
            Self::PublishedMismatch { .. } => f.write_str("reconstructed multiplier differs at six decimals"),
            Self::Arithmetic(error) => error.fmt(f),
        }
    }
}
impl std::error::Error for MultiplierError {}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AnnualReconstruction {
    year: i32,
    raw_monthly_mean: Rational,
    applied_annual_value: Rational,
    /// Mean minus the notice's figure; present only under PublishedFigures.
    mean_minus_published: Option<Rational>,
    /// Exact rounding witness for a RoundedMonthlyMean profile.
    rounding: Option<RoundedInteger>,
}
impl AnnualReconstruction {
    pub const fn year(&self) -> i32 { self.year }
    pub const fn raw_monthly_mean(&self) -> Rational { self.raw_monthly_mean }
    pub const fn applied_annual_value(&self) -> Rational { self.applied_annual_value }
    pub const fn mean_minus_published(&self) -> Option<Rational> { self.mean_minus_published }
    pub const fn rounding(&self) -> Option<RoundedInteger> { self.rounding }
}

/// Immutable arithmetic and its original supplied source context. A successful
/// comparison is not an operative notice decision, public export authorization,
/// gate record, all-14-version qualification or production filing admission.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MultiplierReconstruction {
    notice: NoticeBasis,
    prior_monthly_set: MonthlySet,
    recent_monthly_set: MonthlySet,
    prior: AnnualReconstruction,
    recent: AnnualReconstruction,
    exact_unrounded: Rational,
    raw_monthly_unrounded: Rational,
    rounded: RoundedInteger,
    fingerprint: Digest,
}
impl MultiplierReconstruction {
    pub fn notice(&self) -> &NoticeBasis { &self.notice }
    pub fn context(&self) -> &NoticeContext { self.notice.context() }
    pub fn prior_monthly_set(&self) -> &MonthlySet { &self.prior_monthly_set }
    pub fn recent_monthly_set(&self) -> &MonthlySet { &self.recent_monthly_set }
    pub fn prior(&self) -> &AnnualReconstruction { &self.prior }
    pub fn recent(&self) -> &AnnualReconstruction { &self.recent }
    pub const fn exact_unrounded(&self) -> Rational { self.exact_unrounded }
    pub const fn raw_monthly_unrounded(&self) -> Rational { self.raw_monthly_unrounded }
    pub const fn rounding(&self) -> RoundedInteger { self.rounded }
    pub const fn computed_millionths(&self) -> i128 { self.rounded.value }
    pub const fn published_millionths(&self) -> i128 { self.notice.published_millionths() }
    pub const fn matches_published(&self) -> bool {
        self.computed_millionths() == self.published_millionths()
    }
    /// Movement consumers take the matched published six-decimal value, never
    /// the unrounded diagnostic. They must separately check scope and authority.
    pub fn matched_published_millionths(&self) -> Result<i128, MultiplierError> {
        if self.matches_published() { Ok(self.published_millionths()) }
        else { Err(MultiplierError::PublishedMismatch {
            computed_millionths: self.computed_millionths(),
            published_millionths: self.published_millionths(),
        }) }
    }
    pub fn residual_millionths(&self) -> Result<i128, MultiplierError> {
        self.computed_millionths().checked_sub(self.published_millionths())
            .ok_or(MultiplierError::Arithmetic(UnitError::Overflow))
    }
    pub const fn fingerprint(&self) -> Digest { self.fingerprint }

    /// Every supplied material source, including duplicate references. An
    /// admission/visibility adapter must bind all of them; neither matching the
    /// number nor the notice pin alone supplies that authorization.
    pub fn material_sources(&self) -> Vec<&SourcePin> {
        let spec = self.notice.spec();
        let mut sources = vec![
            &spec.context.notice_source, &spec.context.selection_source,
            &spec.adjustment_source, &spec.multiplier_rounding.source,
            &spec.published_multiplier_source,
        ];
        sources.extend(spec.context.history.iter().map(|row| &row.source));
        match &spec.annual_precision {
            AnnualPrecision::PublishedFigures { prior, recent, .. } => {
                sources.push(&prior.source);
                sources.push(&recent.source);
            }
            AnnualPrecision::RoundedMonthlyMean { rounding, .. } => sources.push(&rounding.source),
            AnnualPrecision::Unstated => {},
        }
        for set in [&self.prior_monthly_set, &self.recent_monthly_set] {
            sources.push(&set.spec.source);
            sources.extend(set.spec.observations.iter().map(|row| &row.source));
        }
        sources
    }
}

/// Reconstruct from the two exact pinned release snapshots. A numerical
/// mismatch is retained in the result for diagnosis and cannot yield a matched
/// multiplier. Missing or incompatible source inputs refuse before arithmetic.
pub fn reconstruct(
    notice: &NoticeBasis,
    prior: &MonthlySet,
    recent: &MonthlySet,
) -> Result<MultiplierReconstruction, MultiplierError> {
    let spec = notice.spec();
    let source_context = notice.source_context();
    for (set, year) in [(prior, spec.context.index_year - 2), (recent, spec.context.index_year - 1)] {
        if set.spec.series_id != spec.series_id { return Err(MultiplierError::SeriesMismatch); }
        if set.spec.calendar_year != year {
            return Err(MultiplierError::Invalid("monthly calendar year differs from notice input year"));
        }
        set.require_known(&source_context)?;
    }
    if prior.fingerprint() != spec.prior_monthly_set || recent.fingerprint() != spec.recent_monthly_set {
        return Err(MultiplierError::MonthlySetMismatch);
    }
    let prior_mean = mean(prior)?;
    let recent_mean = mean(recent)?;
    let (prior_annual, recent_annual) = match &spec.annual_precision {
        AnnualPrecision::PublishedFigures { prior: prior_figure, recent: recent_figure, .. } => {
            let annual = |mean: Rational, figure: &PublishedAnnualFigure| {
                let value = input::decimal(&figure.raw_token)?.value;
                Ok::<_, MultiplierError>(AnnualReconstruction {
                    year: figure.year, raw_monthly_mean: mean, applied_annual_value: value,
                    mean_minus_published: Some(mean.checked_sub(value)?), rounding: None,
                })
            };
            (annual(prior_mean, prior_figure)?, annual(recent_mean, recent_figure)?)
        }
        AnnualPrecision::RoundedMonthlyMean { decimal_places, rounding } => {
            let annual = |mean: Rational, year| {
                let witness = mean.round_scaled(*decimal_places, rounding.mode)?;
                let value = Rational::from_decimal(witness.value, *decimal_places)?;
                if !value.is_positive() {
                    return Err(MultiplierError::Invalid("rounded annual PPI must be positive"));
                }
                Ok(AnnualReconstruction {
                    year, raw_monthly_mean: mean, applied_annual_value: value,
                    mean_minus_published: None, rounding: Some(witness),
                })
            };
            (annual(prior_mean, prior.spec.calendar_year)?, annual(recent_mean, recent.spec.calendar_year)?)
        }
        AnnualPrecision::Unstated => return Err(MultiplierError::PrecisionUnstated),
    };
    let exact_unrounded = recent_annual.applied_annual_value
        .checked_div(prior_annual.applied_annual_value)?.checked_add(spec.signed_adjustment)?;
    if !exact_unrounded.is_positive() {
        return Err(MultiplierError::Invalid("reconstructed multiplier must be positive"));
    }
    let raw_monthly_unrounded = recent_mean.checked_div(prior_mean)?.checked_add(spec.signed_adjustment)?;
    let rounded = exact_unrounded.round_scaled(6, spec.multiplier_rounding.mode)?;
    if rounded.value <= 0 {
        return Err(MultiplierError::Invalid("rounded multiplier must be positive"));
    }
    let mut out = Fingerprint::new(b"fpline.regscreen.multiplier.reconstruction/1");
    out.digest(notice.fingerprint());
    out.digest(prior.fingerprint());
    out.digest(recent.fingerprint());
    for annual in [&prior_annual, &recent_annual] {
        out.rational(annual.raw_monthly_mean);
        out.rational(annual.applied_annual_value);
    }
    out.rational(exact_unrounded);
    out.rational(raw_monthly_unrounded);
    out.i128(rounded.value);
    Ok(MultiplierReconstruction {
        notice: notice.clone(), prior_monthly_set: prior.clone(), recent_monthly_set: recent.clone(),
        prior: prior_annual, recent: recent_annual, exact_unrounded, raw_monthly_unrounded,
        rounded, fingerprint: out.finish(),
    })
}

fn mean(set: &MonthlySet) -> Result<Rational, MultiplierError> {
    let sum = set.values.iter().try_fold(Rational::ZERO, |sum, value| sum.checked_add(*value))?;
    Ok(sum.checked_div(Rational::from_integer(12))?)
}
