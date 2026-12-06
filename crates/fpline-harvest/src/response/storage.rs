//! Checked validator handoff for the authority storage owner (BD-050).
//!
//! These values do not prove a CAS write. The service must bind the snapshot to
//! its committed capture and verify those bytes before restoring validators.
//! A snapshot is never a current source or disclosure permission.

use super::{PreparedRequest, RawMetadata, Representation, headers, invalid, representation_binding};
use crate::{HarvestError, PlannedDispatch, SourceCatalog, SourceOperation, SourcePolicy, SourceRequest};
use fpline_claim::{ClaimError, Label, Projected, ViewContext};
use fpline_core::{Digest, hash::sha256_bytes};
use fpline_time::Instant;

/// Lossless transport metadata for a committed representation. There is no
/// request constructor here: restoration uses a freshly admitted dispatch.
#[derive(Clone, Eq, PartialEq)]
pub struct RepresentationSnapshot {
    pub binding: Digest,
    pub raw: RawMetadata,
    pub label: Label,
    pub etag: Option<String>,
    pub last_modified: Option<String>,
    pub observed_at: Instant,
}
impl std::fmt::Debug for RepresentationSnapshot {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RepresentationSnapshot").finish_non_exhaustive()
    }
}

impl Representation {
    /// Export only after current source rights and retained labels have passed.
    pub fn project_storage(
        &self, catalog: &SourceCatalog, policy: &SourcePolicy, context: &ViewContext<'_>,
    ) -> Result<Projected<Result<RepresentationSnapshot, HarvestError>>, ClaimError> {
        catalog.guard_request(&self.request, policy, context, Some(&self.label), |_| {
            Ok(RepresentationSnapshot {
                binding: self.binding, raw: self.raw.clone(), label: self.label.clone(),
                etag: self.etag.clone(), last_modified: self.last_modified.clone(),
                observed_at: self.observed_at,
            })
        })
    }
}

impl PreparedRequest {
    /// Recheck ReplayOpen for exactly the acquisition's transitive inputs. A
    /// storage owner uses this before reading a retained representation for
    /// conditional request headers; acquisition permission is not replay rights.
    pub fn project_replay_for_storage(
        request: &SourceRequest, catalog: &SourceCatalog, policy: &SourcePolicy,
        context: &ViewContext<'_>,
    ) -> Result<Projected<Result<crate::AdmissionView, HarvestError>>, ClaimError> {
        let mut spec = request.spec.clone();
        spec.operation = SourceOperation::ReplayOpen;
        spec.action = None;
        // A transport key is not a replay grant; non-acquisition requests do
        // not carry network credentials. Source inputs and endpoint stay exact.
        spec.credential = None;
        let replay = match SourceRequest::new(spec) {
            Ok(value) => value,
            Err(error) => return Ok(Projected::Visible(Err(error))),
        };
        match catalog.admit(&replay, policy, context)? {
            Projected::Visible(Ok(admission)) => admission.project(catalog, policy, context),
            Projected::Visible(Err(error)) => Ok(Projected::Visible(Err(error))),
            Projected::NotFound | Projected::Redacted { .. } => Ok(Projected::NotFound),
        }
    }

    /// Revalidate the prepared request, including inherited restrictions, for
    /// the durable owner's audit record. This remains a current guarded check.
    pub fn project_admission_for_storage(
        &self, catalog: &SourceCatalog, policy: &SourcePolicy, context: &ViewContext<'_>,
    ) -> Result<Projected<Result<(crate::AdmissionView, Label), HarvestError>>, ClaimError> {
        Ok(match super::revalidate_retained(&self.dispatch, &self.label, catalog, policy, context)? {
            Projected::Visible(result) => Projected::Visible(result.map(|view| (view, self.label.clone()))),
            Projected::NotFound | Projected::Redacted { .. } => Projected::NotFound,
        })
    }

    /// Identify the exact current validator scope without exposing a stored
    /// validator. The caller already owns the admitted dispatch and context.
    pub fn storage_scope(
        dispatch: &PlannedDispatch, context: &ViewContext<'_>,
    ) -> Result<Digest, HarvestError> {
        representation_binding(dispatch, context)
    }

    /// Restore only storage-owner-verified, committed representation metadata.
    /// The service owns the source/CAS binding; this method rechecks the exact
    /// request scope, current source permissions and every retained restriction.
    pub fn from_committed_storage(
        mut dispatch: PlannedDispatch, retained: &Label,
        previous: Option<&RepresentationSnapshot>, catalog: &SourceCatalog,
        policy: &SourcePolicy, context: &ViewContext<'_>,
    ) -> Result<Projected<Result<Self, HarvestError>>, ClaimError> {
        dispatch.retain_label(retained)?;
        // Guard the retained inputs before exposing any snapshot diagnosis.
        match catalog.guard_request(dispatch.source_request(), policy, context, Some(retained), |_| Ok(()))? {
            Projected::NotFound | Projected::Redacted { .. } => return Ok(Projected::NotFound),
            Projected::Visible(Err(error)) => return Ok(Projected::Visible(Err(error))),
            Projected::Visible(Ok(())) => {}
        }
        let previous = match previous {
            None => None,
            Some(snapshot) => {
                match catalog.guard_request(dispatch.source_request(), policy, context, Some(&snapshot.label), |_| Ok(()))? {
                    Projected::NotFound | Projected::Redacted { .. } => return Ok(Projected::NotFound),
                    Projected::Visible(Err(error)) => return Ok(Projected::Visible(Err(error))),
                    Projected::Visible(Ok(())) => {}
                }
                let checked = (|| {
                    if snapshot.binding != representation_binding(&dispatch, context)?
                        || snapshot.raw.endpoint != dispatch.endpoint()
                        || snapshot.raw.request_method != "GET"
                        || snapshot.raw.request_body_sha256.as_bytes() != &sha256_bytes(b"")
                        || snapshot.raw.status != 200 || snapshot.raw.size == 0
                        || snapshot.raw.size > super::MAX_RESPONSE_BYTES as u64
                        || snapshot.observed_at < snapshot.raw.retrieved_at
                        || snapshot.observed_at > dispatch.dispatched_at()
                        || !snapshot.label.contains_all(&snapshot.raw.label)
                    {
                        return Err(invalid("committed representation does not match its dispatch scope"));
                    }
                    let mut raw_headers = Vec::new();
                    if let Some(value) = &snapshot.etag { raw_headers.push(("ETag", value.as_str())); }
                    if let Some(value) = &snapshot.last_modified { raw_headers.push(("Last-Modified", value.as_str())); }
                    let parsed = headers::parse(&raw_headers, context.viewer.at())?;
                    if !parsed.valid || parsed.etag != snapshot.etag || parsed.last_modified != snapshot.last_modified {
                        return Err(invalid("invalid committed representation validators"));
                    }
                    Ok(Representation {
                        binding: snapshot.binding, raw: snapshot.raw.clone(),
                        request: dispatch.source_request().clone(), label: snapshot.label.clone(),
                        etag: snapshot.etag.clone(), last_modified: snapshot.last_modified.clone(),
                        last_modified_at: parsed.last_modified_at, observed_at: snapshot.observed_at,
                    })
                })();
                match checked {
                    Ok(value) => Some(value),
                    Err(error) => return Ok(Projected::Visible(Err(error))),
                }
            }
        };
        Self::new(dispatch, previous, catalog, policy, context)
    }
}
