//! Captured owner declarations for the internal Page 700 revenue/COS screen.
//!
//! This is the M0 known-basis path: an owner explicitly interprets exact source
//! clauses. It never classifies tariff prose, supplies numeric operands, or
//! caches a legal status or calculation. Resolution selects the actual filing
//! and legal histories under their separate native sequences at one anchor.

pub(crate) mod codec;
mod resolve;
pub(crate) mod clauses;

pub use codec::{decode_rev_cos_input, encode_rev_cos_input, MAX_REV_COS_DECLARATION_BYTES};
pub(crate) use resolve::{resolve_rev_cos, rev_cos_at_cut};

use std::{collections::{BTreeMap, BTreeSet}, fmt};
use fpline_claim::{
    ClaimError, DisclosureForm, DisclosureVenue, FilingAdmission, FilingDecisionScope,
    FilingFactId, FilingFactView, FilingQueryError, FilingRespondent, FilingVintagePolicy,
    Label, LegalFactId, Projected, QueryCut, Recipient, RecordError, ScopeId,
    SourceRestrictions, SourceSha256, ViewContext, filing_quarters::FilingQuarterSource,
};
use fpline_core::{Digest, rate_basis::{
    RateBasisCustomerScope, RateBasisDisposition, RateBasisError, RateBasisKind,
    RateBasisMovement, RateBasisService,
}};
use fpline_envelope::JsonValue;
use fpline_filing::etariff::{EtariffError, EtariffLocator, EtariffRecordKey};
use fpline_ledger::{ContextId, ContextRef};
use fpline_regscreen::rev_cos::{RevenueCosError, RevenueCosView, MAX_REVENUE_BASIS_ROWS};
use fpline_units::{ClauseId, Registry};
use crate::{ServiceNode, SessionCredential, ServiceRoleCap};
use crate::filing_access::FilingReader;
use crate::filing_store::{FilingStoreError, RetainedFilingSource};
use crate::harvest_store::{CaptureError, CapturedBytes, RetainedSourceInput, retain_source_input};
use crate::legal_store::{LegalStoreError, StoredLegalSelection};
use crate::session::AuthError;

pub const REV_COS_CLAUSE_FIELD: &str = "rev_cos.etariff.clause";
pub const REV_COS_BASIS_PROFILE: &str = "m0-owner-declared-known-basis";
pub const MAX_REV_COS_INSTRUMENTS: usize = 256;
pub const MAX_REV_COS_CLAUSES: usize = 4096;
pub const MAX_REV_COS_CLAUSE_BYTES: usize = 16 * 1024;
const MAX_INPUTS: usize = 256;
const MAX_TEXT: usize = 4096;

/// Exact UTF-8 byte offsets in the XML-decoded `record_plain_text` field.
/// The selected LegalFact supplies the immutable clause locator and text hash;
/// both are checked against this actual source slice during resolution.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EtariffClauseSelector {
    pub source: SourceSha256,
    pub record: EtariffRecordKey,
    pub clause: ClauseId,
    pub text_start: usize,
    pub text_end: usize,
    /// Retain the original tag verbatim. Absence and an empty tag are distinct;
    /// neither is parsed into a rate-basis classification.
    pub original_tag: Option<String>,
}

/// One owner-declared movement interpretation with exact per-version clauses.
/// Separate filing selectors are the only way to supply movement revenue. A
/// tariff citation or carrier throughput cannot manufacture a revenue share.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RevCosBasisSpec {
    pub id: ScopeId,
    pub movement: RateBasisMovement,
    pub disposition: RateBasisDisposition,
    pub instruments: BTreeMap<ScopeId, BTreeMap<LegalFactId, EtariffClauseSelector>>,
    pub revenue: Option<FilingQuarterSource>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RevCosSpec {
    pub id: ScopeId,
    pub scope: FilingDecisionScope,
    /// Original CELL-FIL interpretation boundary. Runtime resolution derives
    /// the independent CELL-FIL and CELL-REG caps from the served anchor.
    pub cut: QueryCut,
    pub policy: FilingVintagePolicy,
    pub admission: FilingAdmission,
    pub respondent: FilingRespondent,
    pub calendar_year: i32,
    pub reporting_utc_offset_seconds: i32,
    pub revenue: FilingQuarterSource,
    pub filed_cos: FilingQuarterSource,
    pub basis: Vec<RevCosBasisSpec>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RevCosInput {
    pub spec: RevCosSpec,
    pub sender_taint: Label,
    pub(crate) mapping: RetainedSourceInput,
}

#[derive(Clone, Debug)]
pub struct RevCosFilingSource {
    pub fact: FilingFactView,
    pub provenance: JsonValue,
    pub committed: ContextRef,
}

/// Verified source text, retaining both raw XML and decoded-text coordinates.
#[derive(Clone, Debug)]
pub struct RevCosClause {
    pub row: ScopeId,
    pub instrument: ScopeId,
    pub fact: LegalFactId,
    pub clause: ClauseId,
    pub source_sha256: SourceSha256,
    pub cas_root: Digest,
    pub content_digest: Digest,
    pub source_committed: ContextRef,
    pub record: EtariffRecordKey,
    pub record_locator: EtariffLocator,
    pub field_locator: EtariffLocator,
    pub record_content_sha256: [u8; 32],
    pub text_start: usize,
    pub text_end: usize,
    pub text: String,
    pub text_sha256: SourceSha256,
    pub locator: String,
}

#[derive(Clone, Debug)]
pub struct ResolvedRevCos {
    pub cut: QueryCut,
    pub legal_cut: QueryCut,
    pub view: RevenueCosView,
    pub legal: BTreeMap<ScopeId, BTreeMap<ScopeId, StoredLegalSelection>>,
    pub filings: BTreeMap<FilingFactId, RevCosFilingSource>,
    pub clauses: Vec<RevCosClause>,
    pub mapping_capture: RetainedFilingSource,
    pub restrictions: SourceRestrictions,
    pub evidence_refs: Vec<ContextRef>,
    pub input_anchor_digest: Digest,
}

impl RevCosInput {
    pub fn from_captured(spec: RevCosSpec, sender_taint: Label, mapping: &CapturedBytes)
        -> Result<Self, RevCosInputError>
    {
        let mut input = Self { spec, sender_taint, mapping: retain_source_input(mapping)? };
        input.validate()?;
        input.spec.basis.sort_by(|left, right| left.id.cmp(&right.id));
        Ok(input)
    }

    pub fn fingerprint(&self) -> Result<Digest, RevCosInputError> { codec::fingerprint(self) }

    pub fn mapping_capture(&self) -> RetainedFilingSource {
        RetainedFilingSource { raw: self.mapping.raw.clone(), committed: self.mapping.committed }
    }

    /// Structural validation cannot authenticate an interpretation, select a
    /// legal version, establish revenue coverage, or grant disclosure rights.
    pub(crate) fn validate(&self) -> Result<(), RevCosInputError> {
        let spec = &self.spec;
        if spec.scope.context.as_str() != ContextId::CellFil.as_str()
            || spec.scope.world != self.mapping.world
            || spec.scope.observation_policy == Digest::from_bytes([0; 32])
            || spec.admission.witness != self.mapping.raw.content_digest
            || spec.policy != FilingVintagePolicy::LatestAsKnownAt(spec.cut.at())
            || !(1..=9998).contains(&spec.calendar_year)
            || !(-50_400..=50_400).contains(&spec.reporting_utc_offset_seconds)
            || spec.reporting_utc_offset_seconds % 60 != 0
        { return Err(RevCosInputError::Invalid("revenue/COS requires an operational filing scope and its exact captured interpretation witness")); }
        spec.admission.fingerprint()?;
        let FilingRespondent::Cid(cid) = &spec.respondent else {
            return Err(RevCosInputError::Invalid("revenue/COS requires an exact Form 6 carrier CID"));
        };
        if !canonical_cid(cid.as_str()) || spec.basis.len() > MAX_REVENUE_BASIS_ROWS {
            return Err(RevCosInputError::Invalid("revenue/COS carrier or basis roster is invalid"));
        }
        for source in [&spec.revenue, &spec.filed_cos].into_iter()
            .chain(spec.basis.iter().filter_map(|row| row.revenue.as_ref()))
        {
            if source.selected.is_some() || !source.source_pins_are_valid() {
                return Err(RevCosInputError::Invalid("revenue/COS filing inputs require pinned source-only selectors"));
            }
        }
        let mut ids = BTreeSet::new();
        let mut clauses = 0usize;
        for row in &spec.basis {
            if !ids.insert(&row.id) || row.instruments.len() > MAX_REV_COS_INSTRUMENTS
                || row.movement.carrier != cid.as_str()
            { return Err(RevCosInputError::Invalid("revenue/COS basis rows require unique identities and exact carrier scope")); }
            validate_movement(&row.movement)?;
            match &row.disposition {
                RateBasisDisposition::Supported(RateBasisKind::Negotiated | RateBasisKind::Settlement)
                    if row.movement.customer_scope == RateBasisCustomerScope::Unspecified =>
                    return Err(RevCosInputError::Invalid("negotiated and settlement interpretations require explicit customer scope")),
                RateBasisDisposition::Unresolved { detail, .. } if !bounded_text(detail) =>
                    return Err(RevCosInputError::Invalid("unresolved basis interpretation requires a bounded reason")),
                RateBasisDisposition::Conflicted { reason } if !bounded_text(reason) =>
                    return Err(RevCosInputError::Invalid("conflicted basis interpretation requires a bounded reason")),
                _ => {},
            }
            for versions in row.instruments.values() {
                clauses = clauses.checked_add(versions.len())
                    .filter(|count| *count <= MAX_REV_COS_CLAUSES)
                    .ok_or(RevCosInputError::Invalid("revenue/COS legal declarations exceed the aggregate source bound"))?;
                if versions.is_empty() {
                    return Err(RevCosInputError::Invalid("revenue/COS instrument requires per-version clause selectors"));
                }
                for selector in versions.values() {
                    if selector.source.as_bytes() == &[0; 32]
                        || selector.record.company_id != cid.as_str()
                        || selector.record.tariff_id < 0 || selector.record.record_id < 0
                        || !bounded_text(&selector.record.option_code)
                        || !bounded_text(&selector.record.version)
                        || selector.text_start >= selector.text_end
                        || selector.text_end - selector.text_start > MAX_REV_COS_CLAUSE_BYTES
                        || selector.original_tag.as_ref().is_some_and(|tag| tag.len() > MAX_TEXT)
                    { return Err(RevCosInputError::Invalid("revenue/COS clauses require exact eTariff records and bounded source text ranges")); }
                }
            }
        }
        Ok(())
    }
}

fn canonical_cid(value: &str) -> bool {
    let bytes = value.as_bytes();
    bytes.len() == 7 && bytes[0] == b'C' && bytes[1..].iter().all(u8::is_ascii_digit)
}
fn bounded_text(value: &str) -> bool {
    !value.trim().is_empty() && value.len() <= MAX_TEXT && !value.chars().any(char::is_control)
}
fn validate_movement(value: &RateBasisMovement) -> Result<(), RevCosInputError> {
    let service = match &value.service_or_tariff_item {
        RateBasisService::Service(value) | RateBasisService::TariffItem(value) => value,
    };
    let customer = match &value.customer_scope {
        RateBasisCustomerScope::Unspecified => true,
        RateBasisCustomerScope::AllCustomers(value) | RateBasisCustomerScope::Specific(value) => bounded_text(value),
    };
    if !canonical_cid(&value.carrier) || ![&value.origin, &value.destination, service]
        .into_iter().all(|value| bounded_text(value)) || !customer
    { return Err(RevCosInputError::Invalid("revenue/COS movement requires exact carrier, route, service and customer scope")); }
    Ok(())
}

#[derive(Debug)]
pub enum RevCosInputError {
    Invalid(&'static str), Authorization(AuthError), Claim(ClaimError), Record(RecordError),
    Capture(CaptureError), Store(FilingStoreError), Legal(LegalStoreError), Query(FilingQueryError),
    Parse(EtariffError), Basis(RateBasisError), Screen(RevenueCosError),
}
impl RevCosInputError {
    pub fn refusal_code(&self) -> Option<u16> {
        match self {
            Self::Authorization(error) => Some(error.refusal_code()),
            Self::Claim(ClaimError::Refused(error)) => Some(error.code.number()),
            Self::Record(error) => error.refusal_code(), Self::Query(error) => error.refusal_code(),
            Self::Legal(error) => error.refusal_code(), Self::Screen(error) => error.refusal_code(),
            Self::Basis(error) => error.refusal_code(),
            Self::Capture(CaptureError::AvailabilityLookahead) => Some(208), _ => None,
        }
    }
}
impl fmt::Display for RevCosInputError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(message) => f.write_str(message), Self::Authorization(error) => error.fmt(f),
            Self::Claim(error) => error.fmt(f), Self::Record(error) => error.fmt(f),
            Self::Capture(error) => error.fmt(f), Self::Store(error) => error.fmt(f),
            Self::Legal(error) => error.fmt(f), Self::Query(error) => error.fmt(f),
            Self::Parse(error) => error.fmt(f), Self::Basis(error) => error.fmt(f),
            Self::Screen(error) => error.fmt(f),
        }
    }
}
impl std::error::Error for RevCosInputError {}
macro_rules! from_error {
    ($source:ty, $variant:ident) => {
        impl From<$source> for RevCosInputError { fn from(error: $source) -> Self { Self::$variant(error) } }
    };
}
from_error!(AuthError, Authorization);
from_error!(ClaimError, Claim);
from_error!(RecordError, Record);
from_error!(CaptureError, Capture);
from_error!(FilingStoreError, Store);
from_error!(LegalStoreError, Legal);
from_error!(FilingQueryError, Query);
from_error!(EtariffError, Parse);
from_error!(RateBasisError, Basis);
from_error!(RevenueCosError, Screen);

pub fn validate_rev_cos_inputs(inputs: &[RevCosInput], readers: &BTreeMap<ScopeId, FilingReader>)
    -> Result<(), &'static str>
{
    if inputs.len() > MAX_INPUTS { return Err("revenue/COS configuration exceeds its bounded input roster"); }
    for (index, input) in inputs.iter().enumerate() {
        input.validate().map_err(|_| "invalid captured revenue/COS declaration")?;
        if !readers.values().any(|reader| reader.scope == input.spec.scope) {
            return Err("revenue/COS input requires a configured filing reader scope");
        }
        if inputs[..index].iter().any(|previous| previous.spec.scope == input.spec.scope
            && (previous.spec.id == input.spec.id
                || (previous.spec.respondent == input.spec.respondent
                    && previous.spec.calendar_year == input.spec.calendar_year)))
        { return Err("ambiguous revenue/COS declaration for one reader, carrier and year"); }
    }
    Ok(())
}

impl ServiceNode {
    #[allow(clippy::too_many_arguments)]
    pub fn resolve_rev_cos_input(
        &self, credential: &SessionCredential, peer_uid: u32, scope: &FilingDecisionScope,
        input: &RevCosInput, anchor: &str, registry: &Registry, context: &ViewContext<'_>,
    ) -> Result<Projected<ResolvedRevCos>, RevCosInputError> {
        let session = self.sessions.authenticate(credential, peer_uid, "fplined")?;
        self.sessions.require_role(session, ServiceRoleCap::OperatorRead)?;
        let principal = ScopeId::parse(&session.principal_id)?;
        if scope.world != session.world || scope.principal != principal
            || context.viewer.world() != &session.world
            || context.viewer.recipient() != &Recipient::Principal(principal)
            || context.usage.form != DisclosureForm::TypedValue
            || !matches!(context.usage.venue, DisclosureVenue::Internal(_))
        { return Err(RevCosInputError::Invalid("revenue/COS scope and internal typed viewer must match the authenticated principal and world")); }
        let Some(anchor) = self.anchor_at(anchor) else { return Ok(Projected::NotFound); };
        resolve_rev_cos(&self.ledger, &self.cas, input, scope, anchor, registry, context)
    }
}
