//! Bind BLS observations to frozen releases and replay the selected notice.
use fpline_filing::bls::{self, BlsError};
use fpline_regscreen::multiplier::{
    MonthlyObservation, MonthlySet, MonthlySetSpec, MultiplierError, MultiplierReconstruction,
    NoticeBasis, ObservationStatus, SourcePin, reconstruct,
};
use std::fmt;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ReplayError {
    Source(BlsError),
    Multiplier(MultiplierError),
}
impl fmt::Display for ReplayError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Source(e) => fmt::Display::fmt(e, f),
            Self::Multiplier(e) => fmt::Display::fmt(e, f),
        }
    }
}
impl std::error::Error for ReplayError {}
impl From<BlsError> for ReplayError {
    fn from(e: BlsError) -> Self { Self::Source(e) }
}
impl From<MultiplierError> for ReplayError {
    fn from(e: MultiplierError) -> Self { Self::Multiplier(e) }
}

pub fn monthly_set(
    bytes: &[u8], source: &SourcePin, series_id: &str, year: i32,
) -> Result<MonthlySet, ReplayError> {
    let decoded = bls::decode_bls_months(bytes, source.spec().source_sha256, series_id, year)?;
    let mut observations = Vec::with_capacity(decoded.len());
    for row in decoded {
        let mut source_spec = source.spec().clone();
        source_spec.locator = row.locator;
        observations.push(MonthlyObservation {
            series_id: series_id.to_owned(), period: row.period,
            release_vintage: source.spec().vintage.clone(), raw_token: row.raw_token,
            status: if row.preliminary { ObservationStatus::Preliminary } else { ObservationStatus::Unmarked },
            source: SourcePin::from_supplied(source_spec)?,
        });
    }
    Ok(MonthlySet::from_supplied(MonthlySetSpec {
        series_id: series_id.to_owned(), calendar_year: year,
        release_vintage: source.spec().vintage.clone(), source: source.clone(), observations,
    })?)
}

/// Replay a previously pinned notice, including exact monthly-set fingerprints
/// and the historical availability cut. Mismatches remain observable in the
/// reconstruction. This function produces no gate record or legal selection.
pub fn reconstruct_from_captures(
    notice: &NoticeBasis, prior: (&[u8], &SourcePin), recent: (&[u8], &SourcePin),
) -> Result<MultiplierReconstruction, ReplayError> {
    let year = notice.context().index_year;
    let series = &notice.spec().series_id;
    let prior = monthly_set(prior.0, prior.1, series, year - 2)?;
    let recent = monthly_set(recent.0, recent.1, series, year - 1)?;
    Ok(reconstruct(notice, &prior, &recent)?)
}
