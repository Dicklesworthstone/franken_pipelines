//! Bind an official RSS document descriptor to the existing source-policy,
//! governor and storage path. Links in titles or descriptions are never used.
use super::{FeedFileKind, FeedHistoryError, FeedLocator, FeedSnapshot, history::project_payload};
use crate::{
    AcquisitionAction, BoundSource, ConditionalGet, EndpointTarget, HarvestCadence, HarvestError,
    HarvestPlan, HarvestPlanSpec, SourceCatalog, SourceOperation, SourcePolicy, SourceRequest,
    SourceRequestSpec, identity::Encoder, url::Url,
};
use fpline_claim::{
    ClaimError, DisclosureForm, DisclosureUse, FilingDecisionScope, Label, Projected, ScopeId,
    SourceRestrictions, SourceSha256, ViewContext,
};
use fpline_core::Digest;
use fpline_time::{AvailabilityTime, Instant, TimeInterval};
use std::{collections::BTreeMap, fmt};

/// Only this module can construct a document endpoint. The canonical pin ties
/// its exact target and representation to a descriptor in a verified snapshot.
#[derive(Clone, Eq, PartialEq)]
pub(crate) struct DocumentEndpoint {
    url: Url,
    format: &'static str,
    pin: Digest,
    snapshot: Digest,
    descriptor: FeedLocator,
    decision: FilingDecisionScope,
    restrictions: SourceRestrictions,
    source: SourceSha256,
    observed: Instant,
    available: AvailabilityTime,
}
impl DocumentEndpoint {
    pub(crate) fn url(&self) -> &Url {
        &self.url
    }
    pub(crate) fn format(&self) -> &'static str {
        self.format
    }
    pub(crate) fn visible(
        &self,
        sender: &Label,
        context: &ViewContext<'_>,
    ) -> Result<bool, ClaimError> {
        let now = context.viewer.at();
        if now < self.observed || !self.available.available_by(now) {
            return Ok(false);
        }
        let usage = feed_usage(&self.restrictions, context);
        let feed_context = ViewContext {
            usage: &usage,
            ..*context
        };
        let check = project_payload(
            &self.decision,
            &[&self.restrictions],
            &[self.source].into(),
            sender,
            &feed_context,
            || Ok(()),
        )?;
        Ok(matches!(check, Projected::Visible(Ok(()))))
    }
    pub(crate) fn pin(&self) -> Digest {
        self.pin
    }
}

fn feed_usage(restrictions: &SourceRestrictions, context: &ViewContext<'_>) -> DisclosureUse {
    let mut usage = context.usage.clone();
    usage.form = DisclosureForm::TypedValue;
    usage
        .sources
        .retain(|source, _| restrictions.rights.sources().contains(source));
    usage
}

/// Source-owner bindings and scheduling inputs. The feed supplies the URL,
/// representation, source restrictions and publication evidence.
pub struct DocumentAcquisition {
    pub primary: BoundSource,
    pub inputs: Vec<BoundSource>,
    pub sender: Label,
    pub window: TimeInterval,
    pub generation: u64,
    pub client: String,
    pub governor_config: Digest,
}

/// Hand the plan and its exact request to the service's durable prepare path.
/// A retry uses the same plan and the next attempt ordinal.
pub struct DocumentPlan {
    pub plan: HarvestPlan,
    pub fetch: SourceRequest,
    pub retry: SourceRequest,
    pub descriptor: FeedLocator,
    pub snapshot: Digest,
    /// Retrieval of the descriptor's exact RSS capture, not its publication.
    observed_at: Instant,
}
impl DocumentPlan {
    pub const fn observed_at(&self) -> Instant { self.observed_at }

    /// Match an original parsed RSS snapshot against the immutable document
    /// endpoint committed by the request. Public work-list coordinates alone
    /// cannot authenticate a descriptor for a different file or snapshot.
    pub fn descriptor_in<'a>(&self, snapshot: &'a FeedSnapshot, attempt: u32)
        -> Option<(&'a super::FeedItem, &'a super::FeedFile)> {
        let request = if attempt == 0 { &self.fetch } else { &self.retry };
        let endpoint = request.document.as_ref()?;
        if endpoint.snapshot != snapshot.fingerprint() || endpoint.snapshot != self.snapshot
            || endpoint.descriptor != self.descriptor || endpoint.source != snapshot.capture().source_sha256 {
            return None;
        }
        let index = snapshot.items().binary_search_by_key(&endpoint.descriptor.record, |item| item.locator.record).ok()?;
        let item = &snapshot.items()[index];
        let file = item.files.iter().find(|file| file.locator == endpoint.descriptor)?;
        Some((item, file))
    }
}
impl fmt::Debug for DocumentPlan {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DocumentPlan").finish_non_exhaustive()
    }
}

impl FeedSnapshot {
    /// Select a one-based RSS record and zero-based file within it. A malformed
    /// earlier record never shifts the source ordinals. Selection is local to
    /// this capture and makes no statement about complete cohort coverage.
    pub fn prepare_document(
        &self,
        record: u64,
        file_index: usize,
        acquisition: DocumentAcquisition,
        catalog: &SourceCatalog,
        policy: &SourcePolicy,
        context: &ViewContext<'_>,
    ) -> Result<Projected<Result<DocumentPlan, HarvestError>>, ClaimError> {
        let capture = self.capture();
        let restrictions = &capture.admission.restrictions;
        let now = context.viewer.at();
        let usage = feed_usage(restrictions, context);
        let feed_context = ViewContext {
            usage: &usage,
            ..*context
        };
        let selection = project_payload(
            &capture.decision,
            &[restrictions],
            &self.material_sources(),
            &acquisition.sender,
            &feed_context,
            || {
                if capture.retrieved_at > now
                    || !capture.admission.available_to_decider.available_by(now)
                {
                    return Err(FeedHistoryError::AvailabilityLookahead);
                }
                let index = self
                    .items
                    .binary_search_by_key(&record, |item| item.locator.record)
                    .map_err(|_| FeedHistoryError::InvalidInput)?;
                let item = &self.items[index];
                if item.publication.instant > now || item.updated.instant > now {
                    return Err(FeedHistoryError::AvailabilityLookahead);
                }
                let file = item
                    .files
                    .get(file_index)
                    .ok_or(FeedHistoryError::InvalidInput)?;
                if !item.form.downloads_in_scope() || !file.eligible_download() {
                    return Err(FeedHistoryError::InvalidInput);
                }
                Ok((item, file))
            },
        )?;
        let (item, file) = match selection {
            Projected::Visible(Ok(selected)) => selected,
            Projected::Visible(Err(e)) => {
                return Ok(Projected::Visible(Err(HarvestError::Feed(e))));
            }
            _ => return Ok(Projected::NotFound),
        };
        let build = || -> Result<_, HarvestError> {
            if acquisition.inputs.len() > crate::MAX_OPERATION_INPUTS {
                return Err(HarvestError::Feed(FeedHistoryError::Limit));
            }
            if acquisition.primary.source_key() != "ferc.ecollection"
                || !std::iter::once(&acquisition.primary)
                    .chain(&acquisition.inputs)
                    .any(|source| {
                        source.source_key() == "ferc.ecollection"
                            && source.rights().source.as_bytes() == capture.source_sha256.as_bytes()
                            && restrictions.rights.sources().contains(&source.rights())
                    })
            {
                return Err(HarvestError::Feed(FeedHistoryError::SourceMismatch));
            }
            // The RSS parser accepts DNS case variation. The governor and
            // exact-operation permissions use the canonical lower-case origin.
            let (host, path) = file
                .url
                .strip_prefix("https://")
                .and_then(|s| s.split_once('/'))
                .ok_or(HarvestError::Feed(FeedHistoryError::InvalidInput))?;
            if !host.eq_ignore_ascii_case("ecollection.ferc.gov") {
                return Err(HarvestError::Feed(FeedHistoryError::InvalidInput));
            }
            let url = Url::parse(&format!("https://ecollection.ferc.gov/{path}"))?;
            let format = match &file.kind {
                FeedFileKind::XbrlInstance => "xbrl",
                FeedFileKind::HtmlRendering => "html",
                FeedFileKind::Other(_) => {
                    return Err(HarvestError::Feed(FeedHistoryError::InvalidInput));
                }
            };
            // A repeated descriptor for the same filing is one scheduled task,
            // while the request itself binds the exact observed source locator.
            let mut key = Encoder::new(b"fpline.ecollection-document/1")?;
            key.text(&item.filing_id)?;
            key.text(format)?;
            key.text(&url.text)?;
            let coordinate = key.finish().to_hex();
            let mut pin = Encoder::new(b"fpline.ecollection-document-observation/1")?;
            pin.text(&coordinate)?;
            pin.digest(self.fingerprint())?;
            pin.text(&file.locator.path)?;
            let document = DocumentEndpoint {
                url,
                format,
                pin: pin.finish(),
                snapshot: self.fingerprint(),
                descriptor: file.locator.clone(),
                decision: capture.decision.clone(),
                source: capture.source_sha256,
                restrictions: restrictions.clone(),
                observed: capture
                    .retrieved_at
                    .max(item.publication.instant)
                    .max(item.updated.instant),
                available: capture.admission.available_to_decider,
            };
            let mut spec = SourceRequestSpec {
                world: capture.decision.world.clone(),
                primary: acquisition.primary,
                inputs: acquisition.inputs,
                material_rights: restrictions.rights.clone(),
                sender: restrictions.label.join(&acquisition.sender)?,
                operation: SourceOperation::Acquire,
                action: Some(AcquisitionAction::Fetch),
                target: EndpointTarget::Data,
                parameters: BTreeMap::new(),
                credential: None,
                output_licence: None,
            };
            let fetch = SourceRequest::new(spec.clone())?.with_document(&document)?;
            spec.action = Some(AcquisitionAction::Retry);
            let retry = SourceRequest::new(spec)?.with_document(&document)?;
            let plan = HarvestPlanSpec {
                dataset: ScopeId::parse(format)?,
                action: AcquisitionAction::Fetch,
                window: acquisition.window,
                cadence: HarvestCadence::Once,
                coordinate,
                generation: acquisition.generation,
                client: acquisition.client,
                governor_config: acquisition.governor_config,
                conditional_get: ConditionalGet::IfAvailable,
                requests: vec![fetch.clone(), retry.clone()],
            };
            Ok((plan, fetch, retry))
        };
        let (spec, fetch, retry) = match build() {
            Ok(tuple) => tuple,
            Err(error) => return Ok(Projected::Visible(Err(error))),
        };
        Ok(
            match HarvestPlan::prepare(spec, catalog, policy, context)? {
                Projected::Visible(result) => Projected::Visible(result.map(|plan| DocumentPlan {
                    plan,
                    fetch,
                    retry,
                    descriptor: file.locator.clone(),
                    snapshot: self.fingerprint(),
                    observed_at: capture.retrieved_at,
                })),
                _ => Projected::NotFound,
            },
        )
    }
}
