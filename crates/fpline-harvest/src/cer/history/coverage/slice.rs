//! Return the requested reported values from the same issuer version whose
//! schema, civil-day grid, quantities and availability passed coverage checks.
use super::*;
use crate::{CatalogPin, SourceCatalog};

/// The caller supplies its decision's pinned SourceCard registry. The
/// registry owner authenticates that pin for the decision cut. Historical
/// replay instead requires an explicit revision and raw SHA in the request.
#[derive(Clone, Copy, Debug)]
pub enum CerSliceRead<'a> {
    Decision {
        catalog: &'a SourceCatalog,
        expected_catalog: CatalogPin,
    },
    Historical,
}

/// Scope of the successful read. A retained decision result is evidence about
/// its original cut. Freshness at another cut needs a new history selection.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CerSliceUse {
    Decision {
        catalog: CatalogPin,
        expected_seconds: u64,
        tolerance_seconds: u64,
        /// The possible publisher times for the last material complete
        /// state. The earliest endpoint gives its greatest possible age.
        published: SupportedTime,
    },
    Historical,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CerSliceDay {
    pub date: CivilDate,
    pub record: u64,
    pub locator: String,
    pub quantities: BTreeMap<CerCoverageQuantity, CerDecimal>,
}

/// Current-rights projection of an exact slice. Each requested civil day has
/// one source record, and every requested quantity is present with its exact
/// source token and unit. Additional fields from that row are excluded.
#[derive(Clone, Eq, PartialEq)]
pub struct CerValidatedSlice {
    coverage: CerCoverageView,
    usage: CerSliceUse,
    days: Vec<CerSliceDay>,
}
impl fmt::Debug for CerValidatedSlice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CerValidatedSlice").finish_non_exhaustive()
    }
}
impl CerValidatedSlice {
    pub fn coverage(&self) -> &CerCoverageView {
        &self.coverage
    }

    pub const fn usage(&self) -> CerSliceUse {
        self.usage
    }

    pub fn days(&self) -> &[CerSliceDay] {
        &self.days
    }

    pub fn fingerprint(&self) -> Digest {
        // Coverage binds the selected raw bytes, series, required quantities,
        // date range, parser, source lineage, sender restrictions and cut.
        let mut state = Hasher::new();
        state.update(b"fpline.cer-validated-slice/1\0");
        state.update(hash(include_bytes!("slice.rs")).as_bytes());
        state.update(self.coverage.fingerprint().as_bytes());
        match self.usage {
            CerSliceUse::Historical => {
                state.update(&[0]);
            }
            CerSliceUse::Decision { catalog, .. } => {
                state.update(&[1]);
                state.update(&catalog.epoch.to_le_bytes());
                state.update(catalog.digest.as_bytes());
            }
        }
        state.finalize()
    }

    /// Recheck the viewer and every material source before redisclosing this
    /// fixed-cut result. The historical/decision label and source cut survive.
    pub fn project(
        &self,
        sender: &Label,
        context: &ViewContext<'_>,
    ) -> Result<Projected<Result<Self, CerError>>, ClaimError> {
        Ok(match self.coverage.project(sender, context)? {
            Projected::Visible(result) => Projected::Visible(result.map(|coverage| Self {
                coverage,
                usage: self.usage,
                days: self.days.clone(),
            })),
            Projected::Redacted { digest, lane } => Projected::Redacted { digest, lane },
            Projected::NotFound => Projected::NotFound,
        })
    }
}

impl CerGasHistory {
    /// Read actual quantities only after the selected grid passes checks.
    /// Both modes use the original operational sequence, publication,
    /// acquisition and admission fences. Historical mode can return an old
    /// complete captured vintage without representing it as current.
    pub fn project_validated_slice(
        &self,
        request: &CerCoverageRequest,
        read: CerSliceRead<'_>,
        cut: &QueryCut,
        sender: &Label,
        context: &ViewContext<'_>,
    ) -> Result<Projected<Result<CerValidatedSlice, CerError>>, ClaimError> {
        self.project_checked(request, cut, sender, context, |coverage, selected| {
            let usage = match (read, coverage.read()) {
                (CerSliceRead::Historical, CerCoverageRead::ExactAtCut { .. }) => {
                    CerSliceUse::Historical
                }
                (CerSliceRead::Decision { catalog, expected_catalog }, CerCoverageRead::LatestAtCut) => {
                    if catalog.pin() != expected_catalog {
                        return Err(CerError::SourceMismatch);
                    }
                    let latency = &catalog.source(coverage.source_key())
                        .ok_or(CerError::NoSourceCard)?.latency;
                    let origin = coverage.last_complete().ok_or(CerError::NoObservation)?;
                    let AvailabilityTime::Supported(published) = origin.publication else {
                        return Err(CerError::AvailabilityLookahead);
                    };
                    // A re-fetch, reparse, or late private admission must not
                    // move this clock. Wide arithmetic also handles endpoints
                    // spanning the entire signed Instant representation.
                    let greatest_age = i128::from(cut.at().unix_seconds())
                        - i128::from(published.earliest().unix_seconds());
                    let allowed = i128::from(latency.expected_seconds)
                        + i128::from(latency.tolerance_seconds);
                    if greatest_age > allowed {
                        return Err(CerError::StaleSource);
                    }
                    CerSliceUse::Decision {
                        catalog: expected_catalog,
                        expected_seconds: latency.expected_seconds,
                        tolerance_seconds: latency.tolerance_seconds,
                        published,
                    }
                }
                _ => return Err(CerError::InvalidCapture),
            };
            coverage.require_complete()?;
            let mut days = Vec::with_capacity(coverage.complete_count());
            for row in selected.rows.into_iter().filter(|row| {
                request.start <= row.date && row.date < request.end_exclusive
            }) {
                let mut quantities = BTreeMap::new();
                for &kind in &request.required {
                    let value = quantity(&row, kind)?.ok_or(CerError::NoObservation)?;
                    quantities.insert(kind, value.clone());
                }
                days.push(CerSliceDay {
                    date: row.date,
                    record: row.record,
                    locator: row.locator,
                    quantities,
                });
            }
            Ok(CerValidatedSlice { coverage, usage, days })
        })
    }
}
