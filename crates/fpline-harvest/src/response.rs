//! Bounded HTTP response completion and exact-byte handoff to the object owner.
//!
//! This module performs no I/O and publishes no RawObject, admission or coverage.
//! A candidate is caller-owned bytes behind a fresh source check, not a durable
//! object witness. The service serializes preparation, transport and completion
//! with its source-epoch lock and persists the governor and observation together.

mod headers;
mod redirect;
pub mod storage;

use crate::{
    AdmissionView, ConditionalGet, HarvestError, PlannedDispatch, SourceCatalog, SourcePolicy,
    SourceRefusal, SourceRequest,
    governor::{Completion, Governor, TransportOutcome},
    identity::Encoder,
};
use fpline_claim::{ClaimError, Label, Projected, SourceSha256, ViewContext};
use fpline_core::{
    Digest,
    hash::{hash, sha256_bytes},
};
use fpline_time::Instant;
use std::fmt;

pub const MAX_RESPONSE_BYTES: usize = 64 * 1_024 * 1_024;

/// The transport removes transfer framing but must not decompress, transcode,
/// trim, repair or otherwise normalize the representation. Automatic redirects
/// and retries must be disabled; every further request needs a new dispatch.
pub struct ReceivedResponse<'a> {
    pub endpoint: &'a str,
    pub status: u16,
    pub headers: &'a [(&'a str, &'a str)],
    pub body: &'a [u8],
    pub transfer_complete: bool,
    pub retrieved_at: Instant,
}
impl fmt::Debug for ReceivedResponse<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ReceivedResponse").finish_non_exhaustive()
    }
}

#[derive(Clone)]
pub struct RequestHeaders {
    user_agent: String,
    if_none_match: Option<String>,
    if_modified_since: Option<String>,
}
impl RequestHeaders {
    pub fn user_agent(&self) -> &str {
        &self.user_agent
    }
    pub fn accept_encoding(&self) -> &str {
        "identity"
    }
    pub fn if_none_match(&self) -> Option<&str> {
        self.if_none_match.as_deref()
    }
    pub fn if_modified_since(&self) -> Option<&str> {
        self.if_modified_since.as_deref()
    }
}
impl fmt::Debug for RequestHeaders {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RequestHeaders").finish_non_exhaustive()
    }
}

/// Only an accepted complete response can create validator state. Its binding
/// includes the exact world, source, material, credential, client and endpoint.
/// Validators are transport hints; they cannot grant source or disclosure rights.
#[derive(Clone)]
pub struct Representation {
    binding: Digest,
    request: SourceRequest,
    label: Label,
    raw: RawMetadata,
    etag: Option<String>,
    last_modified: Option<String>,
    last_modified_at: Option<Instant>,
    observed_at: Instant,
}
impl Representation {
    pub fn source_sha256(&self) -> SourceSha256 {
        self.raw.source_sha256
    }
    pub fn retrieved_at(&self) -> Instant {
        self.raw.retrieved_at
    }
    pub fn observed_at(&self) -> Instant {
        self.observed_at
    }
    pub fn size(&self) -> u64 {
        self.raw.size
    }
    pub fn endpoint(&self) -> &str {
        &self.raw.endpoint
    }
    pub fn etag(&self) -> Option<&str> {
        self.etag.as_deref()
    }
    pub fn last_modified(&self) -> Option<&str> {
        self.last_modified.as_deref()
    }
}
impl fmt::Debug for Representation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Representation").finish_non_exhaustive()
    }
}

/// Immutable request preparation over one already-spent governor reservation.
/// Reusing this value never authorizes a second network request or completion.
#[derive(Clone)]
pub struct PreparedRequest {
    dispatch: PlannedDispatch,
    headers: RequestHeaders,
    previous: Option<Representation>,
    representation_binding: Digest,
    label: Label,
}
impl fmt::Debug for PreparedRequest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PreparedRequest").finish_non_exhaustive()
    }
}
impl PreparedRequest {
    pub fn new(
        dispatch: PlannedDispatch,
        previous: Option<Representation>,
        catalog: &SourceCatalog,
        policy: &SourcePolicy,
        context: &ViewContext<'_>,
    ) -> Result<Projected<Result<Self, HarvestError>>, ClaimError> {
        // Cached validators are source-derived data, including when current
        // policy has made the new dispatch less restrictive than the old one.
        let retained = match previous.as_ref() {
            Some(previous) => match catalog.guard_request(
                &previous.request,
                policy,
                context,
                Some(&previous.label),
                |label| Ok(label.clone()),
            )? {
                Projected::NotFound | Projected::Redacted { .. } => return Ok(Projected::NotFound),
                Projected::Visible(Err(error)) => return Ok(Projected::Visible(Err(error))),
                Projected::Visible(Ok(label)) => label,
            },
            None => Label::public(),
        };
        let label = match dispatch.revalidate(catalog, policy, context)? {
            Projected::NotFound | Projected::Redacted { .. } => return Ok(Projected::NotFound),
            Projected::Visible(Err(error)) => return Ok(Projected::Visible(Err(error))),
            Projected::Visible(Ok(view)) => match view
                .data
                .label
                .join(dispatch.retained_label())
                .and_then(|label| label.join(&retained))
            {
                Ok(label) => label,
                Err(_) => return Ok(Projected::NotFound),
            },
        };
        let binding = match representation_binding(&dispatch, context) {
            Ok(value) => value,
            Err(error) => return Ok(Projected::Visible(Err(error))),
        };
        if previous.as_ref().is_some_and(|value| {
            value.binding != binding || value.observed_at > dispatch.dispatched_at()
        }) {
            return Ok(Projected::Visible(Err(invalid(
                "previous representation belongs to another request scope or a future response",
            ))));
        }
        let conditional = dispatch.conditional_get() == ConditionalGet::IfAvailable;
        let headers = RequestHeaders {
            user_agent: dispatch.client().to_owned(),
            if_none_match: previous
                .as_ref()
                .filter(|_| conditional)
                .and_then(|value| value.etag.clone()),
            if_modified_since: previous
                .as_ref()
                .filter(|_| conditional)
                .and_then(|value| value.last_modified.clone()),
        };
        Ok(Projected::Visible(Ok(Self {
            dispatch,
            headers,
            previous,
            representation_binding: binding,
            label,
        })))
    }

    pub fn headers(&self) -> &RequestHeaders {
        &self.headers
    }
    /// This acquisition adapter supports read-only GETs with no request body.
    /// A transport must use these values, not choose an implicit request method.
    pub fn method(&self) -> &'static str {
        "GET"
    }
    pub fn body(&self) -> &'static [u8] {
        b""
    }
    pub fn dispatch(&self) -> &PlannedDispatch {
        &self.dispatch
    }

    /// Account a terminal response even if its content or current admission is
    /// refused. Invalid framing metadata or an impossible clock leaves the
    /// reservation pending so a caller cannot erase an unknown publisher delay.
    /// Every fallible calculation completes on a copy before state is replaced.
    pub fn finish_response<'a>(
        &self,
        governor: &mut Governor,
        response: ReceivedResponse<'a>,
        catalog: &SourceCatalog,
        policy: &SourcePolicy,
        context: &ViewContext<'_>,
    ) -> Result<CompletedResponse<'a>, HarvestError> {
        if !(200..=599).contains(&response.status) {
            return Err(invalid("expected one terminal HTTP response status"));
        }
        // The endpoint binds the response to this reservation before its status or Retry-After can
        // touch the reserved host's governor. A foreign response leaves the reservation pending,
        // as fpline-service records it: an uncertain attempt, not a completion.
        if response.endpoint != self.dispatch.endpoint() {
            return Err(invalid("response endpoint differs from the reserved endpoint"));
        }
        self.check_clock(response.retrieved_at, context.viewer.at())?;
        let parsed = headers::parse(response.headers, context.viewer.at())?;
        let received_bytes = u64::try_from(response.body.len())
            .map_err(|_| invalid("response length cannot be represented"))?;
        let (disposition, candidate, representation) =
            match current_admission(&self.dispatch, &self.label, catalog, policy, context) {
                Some(disposition) => (disposition, None, None),
                None => {
                    let gate = match (self.dispatch.source_key(), &self.dispatch.index) {
                        (crate::ebb_ioc::SOURCE, Some(posting)) => {
                            let access = crate::ebb_ioc::Access { catalog, policy, context };
                            posting.check(self.dispatch.source_request(), &access)
                                .and_then(|_| posting.inspect(&response))
                        }
                        (crate::ebb_ioc::SOURCE, _) | (_, Some(_)) => Err(crate::ebb_ioc::Error::Unavailable),
                        (_, None) => Ok(()),
                    };
                    match gate {
                        Ok(()) => self.classify(&response, &parsed)?,
                        Err(e) => (ResponseDisposition::AdmissionRefused { code: Some(e.code()) }, None, None),
                    }
                }
            };
        let outcome = if response.transfer_complete {
            TransportOutcome::Http(response.status)
        } else {
            TransportOutcome::Failure
        };
        let mut next = governor.clone();
        let before = hash(&governor.checkpoint().map_err(HarvestError::Governor)?);
        let completion = next
            .complete(
                self.dispatch.governed().reservation(),
                outcome,
                parsed.retry_after.as_deref(),
                context.viewer.at(),
            )
            .map_err(HarvestError::Governor)?;
        let after = hash(&next.checkpoint().map_err(HarvestError::Governor)?);
        let observation = AttemptObservation::new(
            &self.dispatch,
            Some(response.status),
            received_bytes,
            response.retrieved_at,
            response.transfer_complete,
            before,
            after,
            &completion,
            &disposition,
            &parsed,
            representation.as_ref(),
            &self.headers,
            &self.label,
        )?;
        *governor = next;
        Ok(CompletedResponse {
            disposition,
            observation,
            candidate,
            representation,
            completion,
            dispatch: self.dispatch.clone(),
            label: self.label.clone(),
            retry_after: parsed.retry_after,
        })
    }

    /// A transport failure consumes its reservation and advances host backoff.
    /// It creates neither a raw candidate nor replacement validator state.
    pub fn finish_failure(
        &self,
        governor: &mut Governor,
        failed_at: Instant,
        context: &ViewContext<'_>,
    ) -> Result<CompletedResponse<'static>, HarvestError> {
        self.check_clock(failed_at, context.viewer.at())?;
        let mut next = governor.clone();
        let before = hash(&governor.checkpoint().map_err(HarvestError::Governor)?);
        let completion = next
            .complete(
                self.dispatch.governed().reservation(),
                TransportOutcome::Failure,
                None,
                context.viewer.at(),
            )
            .map_err(HarvestError::Governor)?;
        let after = hash(&next.checkpoint().map_err(HarvestError::Governor)?);
        let disposition = ResponseDisposition::Rejected(ContentRejection::IncompleteTransfer);
        let parsed = headers::parse(&[], context.viewer.at())?;
        let observation = AttemptObservation::new(
            &self.dispatch,
            None,
            0,
            failed_at,
            false,
            before,
            after,
            &completion,
            &disposition,
            &parsed,
            None,
            &self.headers,
            &self.label,
        )?;
        *governor = next;
        Ok(CompletedResponse {
            disposition,
            observation,
            candidate: None,
            representation: None,
            completion,
            dispatch: self.dispatch.clone(),
            label: self.label.clone(),
            retry_after: None,
        })
    }

    fn check_clock(&self, retrieved_at: Instant, now: Instant) -> Result<(), HarvestError> {
        if retrieved_at < self.dispatch.dispatched_at() || retrieved_at > now {
            return Err(invalid(
                "response time must be between dispatch and current processing time",
            ));
        }
        Ok(())
    }

    fn classify<'a>(
        &self,
        response: &ReceivedResponse<'a>,
        headers: &headers::ParsedHeaders,
    ) -> Result<Classified<'a>, HarvestError> {
        let reject = |reason| Ok((ResponseDisposition::Rejected(reason), None, None));
        if response.endpoint != self.dispatch.endpoint() {
            return reject(ContentRejection::EndpointMismatch);
        }
        if response.status == 401 || response.status == 403 {
            return Ok((
                ResponseDisposition::AdmissionRefused {
                    code: Some(SourceRefusal::AccessControlPresent.number()),
                },
                None,
                None,
            ));
        }
        if !response.transfer_complete {
            return reject(ContentRejection::IncompleteTransfer);
        }
        if !headers.valid {
            return reject(ContentRejection::InvalidHeaders);
        }
        if headers
            .content_encoding
            .as_deref()
            .is_some_and(|encoding| encoding != "identity")
        {
            return reject(ContentRejection::ContentEncoding);
        }
        if headers.content_range || response.status == 206 {
            return reject(ContentRejection::PartialContent);
        }
        if response.status == 304 {
            let Some(previous) = &self.previous else {
                return reject(ContentRejection::UnexpectedNotModified);
            };
            if (self.headers.if_none_match.is_none() && self.headers.if_modified_since.is_none())
                || !response.body.is_empty()
                || headers
                    .content_length
                    .is_some_and(|size| size != previous.size())
                || headers.etag.as_ref().is_some_and(|tag| {
                    previous.etag.as_ref().is_none_or(|old| {
                        weak_tag(tag) != weak_tag(old)
                            || (!tag.starts_with("W/") && old.starts_with("W/"))
                    })
                })
                || (self.headers.if_none_match.is_none()
                    && headers.last_modified_at.is_some_and(|modified| {
                        previous.last_modified_at.is_none_or(|sent| modified > sent)
                    }))
            {
                return reject(ContentRejection::UnexpectedNotModified);
            }
            let mut representation = previous.clone();
            representation.observed_at = response.retrieved_at;
            representation.label = self.label.clone();
            // Update supplied validator fields after matching the conditional
            // response; the original captured bytes and retrieval never change.
            if headers.etag.is_some() {
                representation.etag = headers.etag.clone();
            }
            if headers.last_modified.is_some() {
                representation.last_modified = headers.last_modified.clone();
                representation.last_modified_at = headers.last_modified_at;
            }
            return Ok((ResponseDisposition::NotModified, None, Some(representation)));
        }
        if matches!(response.status, 301 | 302 | 303 | 307 | 308) {
            let Some(location) = headers
                .location
                .as_deref()
                .and_then(|value| redirect_location(self.dispatch.endpoint(), value))
            else {
                return reject(ContentRejection::InvalidRedirect);
            };
            return Ok((ResponseDisposition::Redirect { location }, None, None));
        }
        if response.status != 200 {
            return reject(ContentRejection::UnexpectedStatus);
        }
        if response.body.is_empty() {
            return reject(ContentRejection::EmptyBody);
        }
        if response.body.len() > MAX_RESPONSE_BYTES {
            return reject(ContentRejection::TooLarge);
        }
        if headers
            .content_length
            .is_some_and(|size| size != response.body.len() as u64)
        {
            return reject(ContentRejection::LengthMismatch);
        }
        let Some(allowed) = media_types(self.dispatch.source_format()) else {
            return reject(ContentRejection::UnsupportedFormat);
        };
        let Some(media_type) = headers
            .content_type
            .as_deref()
            .filter(|mime| allowed.contains(mime))
        else {
            return reject(ContentRejection::MediaTypeMismatch);
        };
        let source_sha256 =
            SourceSha256::parse_hex(&Digest::from_bytes(sha256_bytes(response.body)).to_hex())
                .map_err(|_| invalid("response SHA-256 cannot form a source identity"))?;
        if let Some(previous) = &self.previous
            && previous.source_sha256() == source_sha256
            && previous.size() == response.body.len() as u64
        {
            let mut representation = previous.clone();
            representation.etag = headers.etag.clone();
            representation.last_modified = headers.last_modified.clone();
            representation.last_modified_at = headers.last_modified_at;
            representation.observed_at = response.retrieved_at;
            representation.label = self.label.clone();
            return Ok((ResponseDisposition::Unchanged, None, Some(representation)));
        }
        let metadata = RawMetadata {
            source_sha256,
            request_method: self.method().to_owned(),
            request_body_sha256: SourceSha256::parse_hex(
                &Digest::from_bytes(sha256_bytes(self.body())).to_hex(),
            )
            .map_err(|_| invalid("request SHA-256 cannot form an identity"))?,
            size: response.body.len() as u64,
            media_type: media_type.to_owned(),
            endpoint: self.dispatch.endpoint().to_owned(),
            status: response.status,
            etag: headers.etag.clone(),
            last_modified: headers.last_modified.clone(),
            retrieved_at: response.retrieved_at,
            request_id: self.dispatch.governed().reservation().request_id(),
            plan: self.dispatch.plan_fingerprint(),
            label: self.label.clone(),
        };
        let representation = Representation {
            binding: self.representation_binding,
            raw: metadata.clone(),
            request: self.dispatch.source_request().clone(),
            label: self.label.clone(),
            etag: headers.etag.clone(),
            last_modified: headers.last_modified.clone(),
            last_modified_at: headers.last_modified_at,
            observed_at: response.retrieved_at,
        };
        let candidate = RawCandidate {
            bytes: response.body,
            metadata,
            dispatch: self.dispatch.clone(),
            label: self.label.clone(),
        };
        Ok((
            ResponseDisposition::Candidate,
            Some(candidate),
            Some(representation),
        ))
    }
}

type Classified<'a> = (
    ResponseDisposition,
    Option<RawCandidate<'a>>,
    Option<Representation>,
);

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ResponseDisposition {
    Candidate,
    Unchanged,
    NotModified,
    Redirect { location: String },
    Rejected(ContentRejection),
    AdmissionRefused { code: Option<u16> },
    Withheld,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ContentRejection {
    IncompleteTransfer,
    EmptyBody,
    LengthMismatch,
    TooLarge,
    InvalidHeaders,
    MediaTypeMismatch,
    UnsupportedFormat,
    ContentEncoding,
    PartialContent,
    UnexpectedStatus,
    EndpointMismatch,
    UnexpectedNotModified,
    InvalidRedirect,
}

/// Source and local capture coordinates only. There is deliberately no issuer
/// publication, admission sequence, durable commit, or coverage timestamp here.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RawMetadata {
    pub source_sha256: SourceSha256,
    pub request_method: String,
    pub request_body_sha256: SourceSha256,
    pub size: u64,
    pub media_type: String,
    pub endpoint: String,
    pub status: u16,
    pub etag: Option<String>,
    pub last_modified: Option<String>,
    pub retrieved_at: Instant,
    pub request_id: Digest,
    pub plan: Digest,
    pub label: Label,
}

pub struct RawCandidate<'a> {
    bytes: &'a [u8],
    metadata: RawMetadata,
    dispatch: PlannedDispatch,
    label: Label,
}
impl fmt::Debug for RawCandidate<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RawCandidate").finish_non_exhaustive()
    }
}
impl RawCandidate<'_> {
    pub fn project(
        &self,
        catalog: &SourceCatalog,
        policy: &SourcePolicy,
        context: &ViewContext<'_>,
    ) -> Result<Projected<Result<RawCandidateView<'_>, HarvestError>>, ClaimError> {
        match revalidate_retained(&self.dispatch, &self.label, catalog, policy, context)? {
            Projected::NotFound | Projected::Redacted { .. } => Ok(Projected::NotFound),
            Projected::Visible(Err(error)) => Ok(Projected::Visible(Err(error))),
            Projected::Visible(Ok(_)) => Ok(Projected::Visible(Ok(RawCandidateView {
                bytes: self.bytes,
                metadata: &self.metadata,
            }))),
        }
    }
}
pub struct RawCandidateView<'a> {
    bytes: &'a [u8],
    metadata: &'a RawMetadata,
}
impl RawCandidateView<'_> {
    pub fn bytes(&self) -> &[u8] {
        self.bytes
    }
    pub fn metadata(&self) -> &RawMetadata {
        self.metadata
    }
}
impl fmt::Debug for RawCandidateView<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RawCandidateView").finish_non_exhaustive()
    }
}

pub struct CompletedResponse<'a> {
    disposition: ResponseDisposition,
    observation: AttemptObservation,
    candidate: Option<RawCandidate<'a>>,
    representation: Option<Representation>,
    completion: Completion,
    dispatch: PlannedDispatch,
    label: Label,
    retry_after: Option<String>,
}
impl CompletedResponse<'_> {
    pub fn disposition(&self) -> &ResponseDisposition {
        &self.disposition
    }
    pub fn observation(&self) -> &AttemptObservation {
        &self.observation
    }
    pub fn candidate(&self) -> Option<&RawCandidate<'_>> {
        self.candidate.as_ref()
    }
    pub fn representation(&self) -> Option<&Representation> {
        self.representation.as_ref()
    }
    pub fn completion(&self) -> &Completion {
        &self.completion
    }
    /// The exact validated publisher delay used by the governor. Persistence
    /// owners retain it so recovery can reproduce the completion transition.
    pub fn retry_after_for_storage(&self) -> Option<&str> {
        self.retry_after.as_deref()
    }
}
impl fmt::Debug for CompletedResponse<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CompletedResponse").finish_non_exhaustive()
    }
}

/// Immutable local observation, not an authenticated or committed HarvestRun.
/// The fingerprint binds the plan, exact attempt, safe response metadata, accepted
/// representation and before/after governor checkpoints. No error body is kept.
#[derive(Clone)]
pub struct AttemptObservation {
    request_id: Digest,
    status: Option<u16>,
    received_bytes: u64,
    retrieved_at: Instant,
    governor_before: Digest,
    governor_after: Digest,
    fingerprint: Digest,
}
impl AttemptObservation {
    pub fn request_id(&self) -> Digest {
        self.request_id
    }
    pub fn status(&self) -> Option<u16> {
        self.status
    }
    pub fn received_bytes(&self) -> u64 {
        self.received_bytes
    }
    pub fn retrieved_at(&self) -> Instant {
        self.retrieved_at
    }
    pub fn governor_before(&self) -> Digest {
        self.governor_before
    }
    pub fn governor_after(&self) -> Digest {
        self.governor_after
    }
    pub fn fingerprint(&self) -> Digest {
        self.fingerprint
    }

    #[allow(clippy::too_many_arguments)]
    fn new(
        dispatch: &PlannedDispatch,
        status: Option<u16>,
        received_bytes: u64,
        retrieved_at: Instant,
        transfer_complete: bool,
        before: Digest,
        after: Digest,
        completion: &Completion,
        disposition: &ResponseDisposition,
        headers: &headers::ParsedHeaders,
        representation: Option<&Representation>,
        request_headers: &RequestHeaders,
        label: &Label,
    ) -> Result<Self, HarvestError> {
        let request_id = dispatch.governed().reservation().request_id();
        let mut out = Encoder::new(b"fpline.harvest.attempt-observation/1")?;
        out.digest(hash(include_bytes!("response.rs")))?;
        out.digest(hash(include_bytes!("response/headers.rs")))?;
        out.digest(hash(include_bytes!("response/redirect.rs")))?;
        out.digest(dispatch.plan_fingerprint())?;
        out.digest(dispatch.request_fingerprint())?;
        out.digest(request_id)?;
        out.text(dispatch.idempotency_key())?;
        out.number(dispatch.slot())?;
        out.number(u64::from(dispatch.attempt()))?;
        out.at(dispatch.scheduled_at())?;
        out.at(dispatch.dispatched_at())?;
        out.text("GET")?;
        out.bytes(&sha256_bytes(b""))?;
        out.text(request_headers.user_agent())?;
        out.text(request_headers.accept_encoding())?;
        encode_text(&mut out, request_headers.if_none_match())?;
        encode_text(&mut out, request_headers.if_modified_since())?;
        out.number(status.map_or(0, u64::from))?;
        out.number(received_bytes)?;
        out.at(retrieved_at)?;
        out.tag(u8::from(transfer_complete))?;
        out.digest(before)?;
        out.digest(after)?;
        out.at(completion.completed_at)?;
        out.bytes(&label.canonical_bytes())?;
        encode_disposition(&mut out, disposition)?;
        out.tag(u8::from(headers.valid))?;
        for value in [
            &headers.content_type,
            &headers.content_encoding,
            &headers.etag,
            &headers.last_modified,
            &headers.retry_after,
            &headers.location,
        ] {
            encode_text(&mut out, value.as_deref())?;
        }
        match headers.content_length {
            Some(size) => {
                out.tag(1)?;
                out.number(size)?;
            }
            None => out.tag(0)?,
        }
        out.tag(u8::from(headers.content_range))?;
        match representation {
            Some(value) => {
                out.tag(1)?;
                out.bytes(value.source_sha256().as_bytes())?;
                out.number(value.size())?;
                out.at(value.retrieved_at())?;
            }
            None => out.tag(0)?,
        }
        Ok(Self {
            request_id,
            status,
            received_bytes,
            retrieved_at,
            governor_before: before,
            governor_after: after,
            fingerprint: out.finish(),
        })
    }
}
impl fmt::Debug for AttemptObservation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AttemptObservation").finish_non_exhaustive()
    }
}

fn invalid(reason: &'static str) -> HarvestError {
    HarvestError::invalid("harvest_response", reason)
}

fn representation_binding(
    dispatch: &PlannedDispatch,
    context: &ViewContext<'_>,
) -> Result<Digest, HarvestError> {
    let request = dispatch.source_request();
    let mut out = Encoder::new(b"fpline.harvest.representation-scope/1")?;
    out.bytes(&dispatch.world().to_canonical_bytes())?;
    out.bound(request.primary())?;
    out.bytes(&request.manifest().canonical_bytes())?;
    out.bytes(&request.spec.sender.canonical_bytes())?;
    out.optional_id(request.spec.credential.as_ref())?;
    out.digest(crate::identity::context(context)?)?;
    out.text(dispatch.client())?;
    out.text(dispatch.endpoint())?;
    out.text(dispatch.source_format())?;
    Ok(out.finish())
}

fn current_admission(
    dispatch: &PlannedDispatch,
    label: &Label,
    catalog: &SourceCatalog,
    policy: &SourcePolicy,
    context: &ViewContext<'_>,
) -> Option<ResponseDisposition> {
    match revalidate_retained(dispatch, label, catalog, policy, context) {
        Ok(Projected::Visible(Ok(_))) => None,
        Ok(Projected::NotFound | Projected::Redacted { .. }) => Some(ResponseDisposition::Withheld),
        Ok(Projected::Visible(Err(error))) => Some(ResponseDisposition::AdmissionRefused {
            code: error.refusal_code(),
        }),
        Err(error) => Some(ResponseDisposition::AdmissionRefused {
            code: HarvestError::Claim(error).refusal_code(),
        }),
    }
}

fn revalidate_retained(
    dispatch: &PlannedDispatch,
    label: &Label,
    catalog: &SourceCatalog,
    policy: &SourcePolicy,
    context: &ViewContext<'_>,
) -> Result<Projected<Result<AdmissionView, HarvestError>>, ClaimError> {
    match catalog.guard_request(
        dispatch.source_request(),
        policy,
        context,
        Some(label),
        |_| Ok(()),
    )? {
        Projected::NotFound | Projected::Redacted { .. } => Ok(Projected::NotFound),
        Projected::Visible(Err(error)) => Ok(Projected::Visible(Err(error))),
        Projected::Visible(Ok(())) => dispatch.revalidate(catalog, policy, context),
    }
}

fn weak_tag(value: &str) -> &str {
    value.strip_prefix("W/").unwrap_or(value)
}

fn redirect_location(endpoint: &str, value: &str) -> Option<String> {
    let text = if value.starts_with('/') && !value.starts_with("//") {
        format!("{}{}", crate::url::Url::parse(endpoint).ok()?.origin, value)
    } else {
        value.to_owned()
    };
    let target = crate::url::Url::parse(&text).ok()?;
    (target.text == text && target.text.starts_with("https://")).then_some(target.text)
}

fn media_types(format: &str) -> Option<&'static [&'static str]> {
    match format.to_ascii_lowercase().as_str() {
        "csv" => Some(&["text/csv", "application/csv"]),
        "tsv" => Some(&["text/tab-separated-values", "text/tsv"]),
        "json" => Some(&["application/json"]),
        "xml" => Some(&["application/xml", "text/xml"]),
        "rss" | "atom" => Some(&[
            "application/rss+xml",
            "application/atom+xml",
            "application/xml",
            "text/xml",
        ]),
        "xbrl" => Some(&["application/xbrl+xml", "application/xml", "text/xml"]),
        "zip" => Some(&["application/zip", "application/x-zip-compressed"]),
        "xlsx" => Some(&["application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"]),
        "xls" => Some(&["application/vnd.ms-excel"]),
        "pdf" => Some(&["application/pdf"]),
        "txt" | "text" => Some(&["text/plain"]),
        "html" => Some(&["text/html", "application/xhtml+xml"]),
        "dbf" => Some(&["application/dbase", "application/x-dbf"]),
        _ => None,
    }
}

fn encode_text(out: &mut Encoder, value: Option<&str>) -> Result<(), HarvestError> {
    match value {
        Some(value) => {
            out.tag(1)?;
            out.text(value)
        }
        None => out.tag(0),
    }
}
fn encode_disposition(
    out: &mut Encoder,
    disposition: &ResponseDisposition,
) -> Result<(), HarvestError> {
    match disposition {
        ResponseDisposition::Candidate => out.tag(0),
        ResponseDisposition::Unchanged => out.tag(1),
        ResponseDisposition::NotModified => out.tag(2),
        ResponseDisposition::Redirect { location } => {
            out.tag(3)?;
            out.text(location)
        }
        ResponseDisposition::Rejected(reason) => {
            out.tag(4)?;
            out.tag(*reason as u8)
        }
        ResponseDisposition::AdmissionRefused { code } => {
            out.tag(5)?;
            out.number(code.map_or(0, u64::from))
        }
        ResponseDisposition::Withheld => out.tag(6),
    }
}
