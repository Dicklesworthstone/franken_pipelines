//! BD-326. Local source-owner admission of a D-11 quarterly customer index.
//!
//! Network requests go through ServiceNode::run_harvest_attempt with the
//! immutable HarvestPlan returned by Posting::plan. The harvester session,
//! profile pin, policy lock, budget, execution and completion remain with
//! that owner. Opening a snapshot below has no transport parameter at all.
use crate::harvest_store::{
    CaptureCut, CaptureError, CaptureReceipt, GovernedCaptureStore, RawHandle,
};
use fpline_claim::{
    FilingAdmission, FilingVintage, InjectionPatterns, Label, LegalFact, Projected, QueryCut,
    ScopeId, SourceSha256, ViewContext,
};
use fpline_core::{
    Digest,
    hash::{hash, sha256_bytes},
};
use fpline_formats::json::{Value as V, encode_sorted};
use fpline_harvest::{
    SourceRequest,
    ebb_ioc::{self as ioc, Access, Error, Mode, Posting, ReportContext, ReportedIndex},
    vintage::SchemaFingerprint,
};
use fpline_ledger::ContextRef;
use fpline_time::{Instant, TimeEvidence};
mod identity;
pub use identity::{CidEvidence, FilerEvidence, assignment_bytes};

type Result<T> = std::result::Result<T, Error>;

/// A trusted operator supplies the reference to the human authorization.
/// It cannot override the actual current acquisition and byte grants.
pub struct ManualImport<'a> {
    pub posting: &'a Posting,
    pub request: &'a SourceRequest,
    pub access: Access<'a>,
    pub time: TimeEvidence,
    pub collected: Instant,
    pub authorization: Digest,
    pub bytes: &'a [u8],
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ManualReceipt {
    pub committed: ContextRef,
    pub digest: Digest,
    pub root: Digest,
    pub source_sha256: SourceSha256,
    pub content: Digest,
}

pub(super) fn capture(e: CaptureError) -> Error {
    match e {
        CaptureError::AvailabilityLookahead => Error::Future,
        CaptureError::Governor(g) => Error::Refused(g.refusal_code().unwrap_or(344)),
        CaptureError::Harvest(h) => Error::Refused(h.refusal_code().unwrap_or(344)),
        CaptureError::Claim(_) | CaptureError::Conflict(_) | CaptureError::ScopeMismatch => {
            Error::NoAccess
        }
        _ => Error::Replay,
    }
}
pub(super) fn encode<const N: usize>(row: [(&str, V); N]) -> Result<Vec<u8>> {
    encode_sorted(&V::Object(
        row.into_iter().map(|(k, v)| (k.into(), v)).collect(),
    ))
    .map_err(|_| Error::Replay)
}

/// Private receipt. The public evidence log contains only the run digest,
/// the source and card digests, an unnamed host and the row count.
/// The physical ledger coordinate is deliberately not the identity of the
/// result. Other hosts may commit first or last in the source log.
pub struct HarvestRun {
    id: Digest,
    canonical: Vec<u8>,
    source_card: Digest,
    receipt: CaptureReceipt,
}
impl HarvestRun {
    pub fn id(&self) -> Digest {
        self.id
    }
    pub fn source_card(&self) -> Digest {
        self.source_card
    }
    pub fn canonical(&self) -> &[u8] {
        &self.canonical
    }
    pub fn receipt(&self) -> &CaptureReceipt {
        &self.receipt
    }
}

/// The checked input to the capacity-right builder. Reporting does not
/// upgrade a filing to an effective contract or an executable nomination.
pub struct Snapshot {
    run: HarvestRun,
    reported: ReportedIndex,
    schema: SchemaFingerprint,
    filer_evidence: Digest,
    #[cfg(feature = "m1")]
    pub(crate) admission: FilingAdmission,
    #[cfg(feature = "m1")]
    pub(crate) filing: LegalFact,
    #[cfg(feature = "m1")]
    pub(crate) input: crate::harvest_store::RetainedSourceInput,
}
impl Snapshot {
    pub fn run(&self) -> &HarvestRun {
        &self.run
    }
    pub fn reported(&self) -> &ReportedIndex {
        &self.reported
    }
    pub fn schema(&self) -> &SchemaFingerprint {
        &self.schema
    }
    pub fn filer_evidence(&self) -> Digest {
        self.filer_evidence
    }
}

pub struct Read<'a> {
    pub posting: &'a Posting,
    pub handle: &'a RawHandle,
    /// Current ReplayOpen for the acquisition material, never Fetch.
    pub original: &'a SourceRequest,
    /// Required if the publisher content hash was unknown at acquisition.
    pub material: Option<&'a SourceRequest>,
    pub cut: CaptureCut,
    pub query: &'a QueryCut,
    pub mode: Mode,
    pub access: Access<'a>,
    pub time: TimeEvidence,
    pub evidence: FilerEvidence<'a>,
    pub filing_act: &'a LegalFact,
    pub vintage: FilingVintage,
    pub patterns: &'a InjectionPatterns,
    pub sender: &'a Label,
    /// Separate TypedValue + FreeText grants for the same internal owner.
    pub view: &'a ViewContext<'a>,
}

impl GovernedCaptureStore<'_> {
    /// The source owner durably fences updates, including a permission
    /// withdrawal, before replaying either the grant or the CAS handle.
    pub fn read_customer_index(&mut self, request: Read<'_>) -> Result<Snapshot> {
        let Read {
            posting,
            handle,
            original,
            material,
            cut,
            query,
            mode,
            access,
            time,
            evidence,
            filing_act,
            vintage,
            patterns,
            sender,
            view,
        } = request;
        self.record_policy_fence(access.catalog, access.policy, access.context, time)
            .map_err(capture)?;
        self.check_index_policy(&access).map_err(capture)?;
        if view.viewer != access.context.viewer
            || view.policy.digest() != access.context.policy.digest()
            || view.policy.epoch() != access.context.policy.epoch()
        {
            return Err(Error::NoAccess);
        }
        if query.at() != cut.at || query.sequence() != cut.source.seq {
            return Err(Error::Future);
        }
        let raw = if let Some(actual) = material {
            posting.check(actual, &access)?;
            self.read_material_at(
                handle,
                original,
                actual,
                cut,
                access.catalog,
                access.policy,
                access.context,
            )
        } else {
            posting.check(original, &access)?;
            self.read_raw_at(
                handle,
                original,
                cut,
                access.catalog,
                access.policy,
                access.context,
            )
        }
        .map_err(capture)?;
        let Projected::Visible(raw) = raw else {
            return Err(Error::NoAccess);
        };
        let metadata = raw.metadata();
        let receipt = raw.receipt();
        let terms = self.index_terms(handle, posting).map_err(capture)?;
        let card = ioc::retained_card(raw.evidence().catalog().digest, terms)?;
        if raw.source_key() != ioc::SOURCE
            || receipt.raw.as_ref() != Some(handle)
            || metadata.status != 200
            || receipt.status != Some(metadata.status)
            || metadata.request_method != "GET"
            || receipt.retrieved_at != metadata.retrieved_at
            || receipt.plan != metadata.plan
            || receipt.request_id != handle.request_id
            || metadata.source_sha256 != handle.source_sha256
            || raw.bytes().len() as u64 != metadata.size
        {
            return Err(Error::Replay);
        }
        let (schema, decoded) =
            posting
                .layout()
                .assess(raw.bytes(), posting.scope(), metadata.retrieved_at)?;
        let index = decoded?;
        let canonical = encode([
            ("domain", V::string("fpline.ebb.ioc.harvest-run/1")),
            ("source", V::string(ioc::SOURCE)),
            ("method", V::string("GET")),
            ("endpoint", V::string(&metadata.endpoint)),
            ("http_status", V::unsigned(metadata.status.into())),
            (
                "retrieved_at",
                V::Number(metadata.retrieved_at.unix_seconds().to_string()),
            ),
            ("source_card_digest", V::string(card.to_hex())),
            (
                "source_policy",
                V::string(raw.evidence().source_policy().digest.to_hex()),
            ),
            ("schema", V::string(schema.structure_hash.to_hex())),
            ("posting", V::string(posting.fingerprint()?.to_hex())),
            ("request", V::string(receipt.request_id.to_hex())),
            ("plan", V::string(receipt.plan.to_hex())),
            (
                "raw_object_sha256",
                V::string(handle.source_sha256.to_hex()),
            ),
            ("cas_root", V::string(handle.cas_root.to_hex())),
            ("size", V::unsigned(metadata.size)),
        ])?;
        let run = HarvestRun {
            id: hash(&canonical),
            canonical,
            source_card: card,
            receipt: receipt.clone(),
        };
        let (admission, filer_evidence) =
            evidence.verify(posting, raw.scope(), raw.admission(), query, view)?;
        let reported = index.report(ReportContext {
            run: run.id,
            retrieved: metadata.retrieved_at,
            cut: query,
            mode,
            admission: &admission,
            filing_act,
            vintage,
            patterns,
            sender,
            view,
        })?;
        Ok(Snapshot {
            run,
            reported,
            filer_evidence,
            schema,
            #[cfg(feature = "m1")]
            admission,
            #[cfg(feature = "m1")]
            filing: filing_act.clone(),
            #[cfg(feature = "m1")]
            input: crate::harvest_store::retain_source_input(&raw).map_err(capture)?,
        })
    }
}
