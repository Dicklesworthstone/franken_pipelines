//! Source-only annual notice declarations over retained capture and legal stores.
//! Numeric values come from exact UTF-8 source spans and governed BLS JSON.
//! Capture, interpretation and legal authority keep their native sequence cuts.
pub(crate) mod codec;
mod resolve;
mod terms;

pub use codec::{decode_notice_input, encode_notice_input, MAX_NOTICE_DECLARATION_BYTES};
pub(crate) use resolve::{guard_notice_input, resolve_notice_from_stores, workpaper_release};

use std::{collections::{BTreeMap, BTreeSet}, fmt};
use fpline_claim::{ClaimError, DisclosureForm, DisclosureVenue, FilingAdmission,
    FilingDecisionScope, Label, LegalFactId, LegalIntervalSelection, Projected,
    QueryCut, Recipient, RecordError, ScopeId, SourceRestrictions, SourceSha256, ViewContext};
use fpline_core::Digest;
use fpline_filing::bls::BlsError;
use fpline_ledger::{ContextId, ContextRef};
use fpline_regscreen::{multiplier::{MultiplierError, MultiplierReconstruction},
    notice_source::{NoticeReconstructionView, NoticeSourceError}};
use fpline_time::{AvailabilityTime, TimeInterval};
use fpline_units::{Registry, RoundingMode};
use crate::{ServiceNode, SessionCredential, ServiceRoleCap};
use crate::filing_store::RetainedFilingSource;
use crate::harvest_store::{CaptureError, CapturedBytes, RetainedSourceInput, retain_source_input};
use crate::legal_store::{LegalStoreError, StoredLegalSelection};
use crate::session::AuthError;

pub const NOTICE_TEXT_FIELD: &str = "notice.source.text";
pub const NOTICE_SOURCE_PROFILE: &str = "notice.utf8-spans+bls.api-json@1";
pub const MAX_NOTICE_VERSIONS: usize = 64;
pub const MAX_NOTICE_CAPTURES: usize = 256;
pub const MAX_NOTICE_CLAUSE_BYTES: usize = 64 * 1024;
const MAX_TERM_BYTES: usize = 4096;

/// Exact captured UTF-8 bytes, without HTML decoding, normalization or OCR.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NoticeTextSpan {
    pub source: SourceSha256,
    pub start: usize,
    pub end: usize,
}

/// Explicit owner evidence for a publisher release. Retrieval never supplies
/// publication. Actual acquisition and material causality are checked separately.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NoticeCaptureSpec {
    pub source: SourceSha256,
    pub vintage: String,
    pub publication: AvailabilityTime,
    pub available_to_decider: AvailabilityTime,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NoticeRoundingSpec {
    pub id: String,
    pub mode: RoundingMode,
    pub authority: NoticeTextSpan,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum NoticeAnnualPrecision {
    PublishedFigures { decimal_places: u8, prior: NoticeTextSpan, recent: NoticeTextSpan },
    RoundedMonthlyMean { decimal_places: u8, rounding: NoticeRoundingSpec },
}

/// Every selected immutable version needs its own extraction. The published
/// multiplier must lie inside the admitted Clause span. Other text terms must
/// also be retained sources in the selected notice's provenance.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NoticeVersionSpec {
    pub notice_source: SourceSha256,
    pub clause: NoticeTextSpan,
    pub docket: NoticeTextSpan,
    pub series: NoticeTextSpan,
    pub adjustment: NoticeTextSpan,
    pub annual_precision: NoticeAnnualPrecision,
    pub published_multiplier: NoticeTextSpan,
    pub multiplier_rounding: NoticeRoundingSpec,
    pub prior_monthly: SourceSha256,
    pub recent_monthly: SourceSha256,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NoticeSpec {
    pub id: ScopeId,
    /// Configured CELL-FIL reader and original interpretation authority.
    pub scope: FilingDecisionScope,
    pub cut: QueryCut,
    pub admission: FilingAdmission,
    pub instrument: ScopeId,
    pub index_year: i32,
    pub effective: TimeInterval,
    pub reporting_utc_offset_seconds: i32,
    pub versions: BTreeMap<LegalFactId, NoticeVersionSpec>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct NoticeCapture {
    pub spec: NoticeCaptureSpec,
    pub input: RetainedSourceInput,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NoticeInput {
    pub spec: NoticeSpec,
    pub sender_taint: Label,
    pub(crate) mapping: RetainedSourceInput,
    pub(crate) sources: BTreeMap<SourceSha256, NoticeCapture>,
}

#[derive(Clone, Debug)]
pub struct NoticeSourceEvidence {
    pub spec: NoticeCaptureSpec,
    pub capture: RetainedFilingSource,
    pub endpoint: String,
    pub source_key: String,
    pub evidence_refs: Vec<ContextRef>,
}

/// Render raw text only in the envelope's untrusted channel.
#[derive(Clone, Debug)]
pub struct NoticeTerm {
    pub role: String,
    pub span: NoticeTextSpan,
    pub text: String,
    pub text_sha256: SourceSha256,
    pub cas_root: Digest,
    pub content_digest: Digest,
    pub committed: ContextRef,
}

#[derive(Clone, Debug)]
pub struct ResolvedNotice {
    /// Independent native caps at one whole retained anchor and decision time.
    pub cut: QueryCut,
    pub legal_cut: QueryCut,
    pub source_cut: QueryCut,
    pub selection: LegalIntervalSelection,
    pub view: NoticeReconstructionView,
    pub reconstruction: MultiplierReconstruction,
    /// Original CELL-FIL interpretation, with all consumed restrictions.
    pub admission: FilingAdmission,
    pub legal: StoredLegalSelection,
    pub mapping_capture: RetainedFilingSource,
    pub sources: Vec<NoticeSourceEvidence>,
    pub terms: Vec<NoticeTerm>,
    pub restrictions: SourceRestrictions,
    pub evidence_refs: Vec<ContextRef>,
    pub input_anchor_digest: Digest,
}

impl NoticeVersionSpec {
    pub(crate) fn spans(&self) -> Vec<&NoticeTextSpan> {
        let mut spans = vec![&self.clause, &self.docket, &self.series, &self.adjustment,
            &self.published_multiplier, &self.multiplier_rounding.authority];
        match &self.annual_precision {
            NoticeAnnualPrecision::PublishedFigures { prior, recent, .. } => spans.extend([prior, recent]),
            NoticeAnnualPrecision::RoundedMonthlyMean { rounding, .. } => spans.push(&rounding.authority),
        }
        spans
    }
}

impl NoticeInput {
    pub fn from_captured(
        spec: NoticeSpec, sender_taint: Label, mapping: &CapturedBytes,
        sources: Vec<(NoticeCaptureSpec, &CapturedBytes)>,
    ) -> Result<Self, NoticeInputError> {
        if sources.len() > MAX_NOTICE_CAPTURES { return Err(NoticeInputError::Invalid("notice capture roster bound")); }
        let mut retained = BTreeMap::new();
        for (spec, capture) in sources {
            let input = retain_source_input(capture)?;
            if spec.source != input.raw.source_sha256
                || retained.insert(spec.source, NoticeCapture { spec, input }).is_some()
            { return Err(NoticeInputError::Invalid("notice capture source differs or is duplicated")); }
        }
        let input = Self { spec, sender_taint, mapping: retain_source_input(mapping)?, sources: retained };
        input.validate()?;
        Ok(input)
    }

    pub fn fingerprint(&self) -> Result<Digest, NoticeInputError> { codec::fingerprint(self) }
    pub fn mapping_capture(&self) -> RetainedFilingSource {
        RetainedFilingSource { raw: self.mapping.raw.clone(), committed: self.mapping.committed }
    }
    pub(crate) fn text_sources(&self) -> BTreeSet<SourceSha256> {
        self.spec.versions.values().flat_map(NoticeVersionSpec::spans).map(|span| span.source).collect()
    }
    pub(crate) fn validate(&self) -> Result<(), NoticeInputError> {
        let spec = &self.spec;
        let invalid = || NoticeInputError::Invalid("invalid bounded source-only notice declaration");
        if spec.scope.context.as_str() != ContextId::CellFil.as_str()
            || spec.scope.world != self.mapping.world || spec.scope.observation_policy == Digest::from_bytes([0; 32])
            || spec.admission.witness != self.mapping.raw.content_digest
            || !(3..=9998).contains(&spec.index_year)
            || !(-50_400..=50_400).contains(&spec.reporting_utc_offset_seconds)
            || spec.reporting_utc_offset_seconds % 60 != 0
            || spec.versions.is_empty() || spec.versions.len() > MAX_NOTICE_VERSIONS
            || self.sources.is_empty() || self.sources.len() > MAX_NOTICE_CAPTURES
        { return Err(invalid()); }
        spec.admission.fingerprint()?;
        let year = fpline_tariff::index_period(spec.index_year, spec.reporting_utc_offset_seconds)
            .map_err(|_| invalid())?;
        if !year.contains_interval(spec.effective) { return Err(invalid()); }
        let valid_text = |value: &str| !value.trim().is_empty() && value.len() <= MAX_TERM_BYTES
            && !value.chars().any(char::is_control);
        for (key, source) in &self.sources {
            if *key != source.spec.source || *key != source.input.raw.source_sha256
                || source.input.world != spec.scope.world || !valid_text(&source.spec.vintage)
            { return Err(invalid()); }
        }
        let mut used = BTreeSet::new();
        for version in spec.versions.values() {
            if version.notice_source != version.clause.source
                || version.published_multiplier.source != version.clause.source
                || version.published_multiplier.start < version.clause.start
                || version.published_multiplier.end > version.clause.end
                || !valid_text(&version.multiplier_rounding.id)
            { return Err(invalid()); }
            for (index, span) in version.spans().into_iter().enumerate() {
                let limit = if index == 0 { MAX_NOTICE_CLAUSE_BYTES } else { MAX_TERM_BYTES };
                if span.start >= span.end || span.end - span.start > limit || !self.sources.contains_key(&span.source) {
                    return Err(invalid());
                }
                used.insert(span.source);
            }
            let precision = match &version.annual_precision {
                NoticeAnnualPrecision::PublishedFigures { decimal_places, .. } => *decimal_places,
                NoticeAnnualPrecision::RoundedMonthlyMean { decimal_places, rounding } => {
                    if !valid_text(&rounding.id) { return Err(invalid()); }
                    *decimal_places
                }
            };
            if precision > 38 { return Err(invalid()); }
            for source in [version.prior_monthly, version.recent_monthly] {
                if !self.sources.contains_key(&source) { return Err(invalid()); }
                used.insert(source);
            }
        }
        if used.len() != self.sources.len() { return Err(invalid()); }
        Ok(())
    }
}

#[derive(Debug)]
pub enum NoticeInputError {
    Invalid(&'static str), Authorization(AuthError), Claim(ClaimError), Record(RecordError),
    Capture(CaptureError), Legal(LegalStoreError), Parse(BlsError),
    Multiplier(MultiplierError), Notice(NoticeSourceError),
}
macro_rules! from_error {
    ($source:ty, $variant:ident) => { impl From<$source> for NoticeInputError {
        fn from(value: $source) -> Self { Self::$variant(value) }
    } };
}
from_error!(AuthError, Authorization); from_error!(ClaimError, Claim);
from_error!(RecordError, Record); from_error!(CaptureError, Capture);
from_error!(LegalStoreError, Legal); from_error!(BlsError, Parse);
from_error!(MultiplierError, Multiplier); from_error!(NoticeSourceError, Notice);
impl NoticeInputError {
    pub fn refusal_code(&self) -> Option<u16> { match self {
        Self::Record(error) => error.refusal_code(),
        Self::Multiplier(error) => error.refusal_code(), Self::Notice(error) => error.refusal_code(),
        Self::Capture(CaptureError::AvailabilityLookahead) => Some(208), _ => None,
    } }
}
impl fmt::Display for NoticeInputError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { match self {
        Self::Invalid(reason) => f.write_str(reason), Self::Authorization(error) => error.fmt(f),
        Self::Claim(error) => error.fmt(f), Self::Record(error) => error.fmt(f),
        Self::Capture(error) => error.fmt(f), Self::Legal(error) => error.fmt(f),
        Self::Parse(error) => error.fmt(f), Self::Multiplier(error) => error.fmt(f),
        Self::Notice(error) => error.fmt(f),
    } }
}
impl std::error::Error for NoticeInputError {}

impl ServiceNode {
    #[allow(clippy::too_many_arguments)]
    pub fn resolve_notice_input(
        &self, credential: &SessionCredential, peer_uid: u32, scope: &FilingDecisionScope,
        input: &NoticeInput, anchor: &str, registry: &Registry, context: &ViewContext<'_>,
    ) -> Result<Projected<ResolvedNotice>, NoticeInputError> {
        let session = self.sessions.authenticate(credential, peer_uid, "fplined")?;
        self.sessions.require_role(session, ServiceRoleCap::OperatorRead)?;
        let principal = ScopeId::parse(&session.principal_id)?;
        if scope.world != session.world || scope.principal != principal
            || context.viewer.world() != &session.world
            || context.viewer.recipient() != &Recipient::Principal(principal)
            || context.usage.form != DisclosureForm::TypedValue
            || !matches!(context.usage.venue, DisclosureVenue::Internal(_))
        { return Err(NoticeInputError::Invalid("notice scope and viewer must match the authenticated principal and world")); }
        let Some(anchor) = self.anchor_at(anchor) else { return Ok(Projected::NotFound); };
        resolve_notice_from_stores(&self.ledger, &self.cas, input, scope, anchor, registry, context)
    }
}
