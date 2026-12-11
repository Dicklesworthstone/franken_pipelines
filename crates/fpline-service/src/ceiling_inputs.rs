//! Captured, source-only declarations for dated oil movement ceilings.
//!
//! Every price role is resolved from its own retained legal instrument and
//! exact eTariff token. Known-basis interpretations cite actual clause bytes;
//! notices retain their independent source and authority history. The adapter
//! computes a diagnostic and never creates an issuer act or legal authority.

pub(crate) mod codec;
mod resolve;

pub use codec::{decode_ceiling_input, encode_ceiling_input, MAX_CEILING_DECLARATION_BYTES};
pub(crate) use resolve::resolve_ceiling;
pub(crate) use resolve::preflight as guard_ceiling_input;

use std::{collections::{BTreeMap, BTreeSet}, fmt};
use fpline_claim::{
    ClaimError, DisclosureForm, DisclosureVenue, FilingAdmission, FilingDecisionScope,
    FilingQueryError, FilingVintagePolicy, Label, LegalFactId, Projected, QueryCut,
    Recipient, RecordError, ScopeId, SourceRestrictions, SourceSha256, ViewContext,
};
use fpline_core::{Digest, rate_basis::{
    RateBasisCustomerScope, RateBasisDisposition, RateBasisError, RateBasisHandoff,
    RateBasisKind, RateBasisMovement, RateBasisService,
}};
use fpline_filing::etariff::{EtariffLocator, EtariffRecordKey};
use fpline_ledger::{ContextId, ContextRef};
use fpline_tariff::{CeilingError, MovementCeilingView, MovementError};
use fpline_time::Instant;
use fpline_units::{BasisDefinition, Registry, Unit};
use crate::{ServiceNode, SessionCredential, ServiceRoleCap};
use crate::filing_access::FilingReader;
use crate::filing_store::{FilingStoreError, RetainedFilingSource};
use crate::harvest_store::{CaptureError, CapturedBytes, RetainedSourceInput, retain_source_input};
use crate::legal_store::{LegalStoreError, StoredLegalSelection};
use crate::notice_inputs::{NoticeInput, NoticeInputError, ResolvedNotice};
use crate::pct_inputs::{EtariffRateUnit, PctInputError, PctRateSpec};
use crate::rev_cos_inputs::{EtariffClauseSelector, RevCosClause, RevCosInputError};
use crate::session::AuthError;

pub const CEILING_SOURCE_FIELD: &str = "ceiling.etariff.source";
pub const CEILING_BASIS_PROFILE: &str = "m0-owner-declared-known-basis";
pub const MAX_CEILING_INSTRUMENTS: usize = 256;
pub const MAX_CEILING_SOURCES: usize = 4096;
const MAX_INPUTS: usize = 256;
const MAX_TEXT: usize = 4096;

/// The rate selector is shared with PCT; its legal role belongs to the explicit
/// seed or price field, never to a caller-supplied amount or source label.
pub type CeilingPriceSpec = PctRateSpec;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CeilingBasisSpec {
    pub id: ScopeId,
    pub movement: RateBasisMovement,
    pub disposition: RateBasisDisposition,
    pub instruments: BTreeMap<ScopeId, BTreeMap<LegalFactId, EtariffClauseSelector>>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CeilingSeedSpec {
    Indexed {
        previous_basis: CeilingBasisSpec,
        prior_ceiling: Box<CeilingPriceSpec>,
        prior_rate: CeilingPriceSpec,
    },
    ResetFromNonIndex {
        previous_basis: CeilingBasisSpec,
        prior_rate: CeilingPriceSpec,
    },
    InitialRate { rate: CeilingPriceSpec },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CeilingSpec {
    pub id: ScopeId,
    pub scope: FilingDecisionScope,
    /// Original CELL-FIL interpretation boundary. Resolution preserves its
    /// admission and independently caps CELL-SRC and CELL-REG at the anchor.
    pub cut: QueryCut,
    pub policy: FilingVintagePolicy,
    pub admission: FilingAdmission,
    pub index_year: i32,
    pub reporting_utc_offset_seconds: i32,
    pub evaluated_at: Instant,
    pub basis: CeilingBasisSpec,
    pub seed: CeilingSeedSpec,
    pub proposed_rate: Option<CeilingPriceSpec>,
    pub grandfathered_floor: Option<CeilingPriceSpec>,
    pub notice: Option<NoticeInput>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CeilingInput {
    pub spec: CeilingSpec,
    pub sender_taint: Label,
    pub(crate) mapping: RetainedSourceInput,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum CeilingPriceRole { PriorCeiling, PriorRate, ProposedRate, InitialRate, GrandfatheredFloor }
impl CeilingPriceRole {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::PriorCeiling => "prior_ceiling", Self::PriorRate => "prior_filed_rate",
            Self::ProposedRate => "proposed_rate", Self::InitialRate => "initial_rate",
            Self::GrandfatheredFloor => "grandfathered_floor",
        }
    }
}

#[derive(Clone, Debug)]
pub struct CeilingRateToken {
    pub role: CeilingPriceRole,
    pub fact: LegalFactId,
    pub source_sha256: SourceSha256,
    pub cas_root: Digest,
    pub content_digest: Digest,
    pub source_committed: ContextRef,
    pub record: EtariffRecordKey,
    pub record_locator: EtariffLocator,
    pub field_locator: EtariffLocator,
    pub record_content_sha256: [u8; 32],
    pub token_start: usize,
    pub token_end: usize,
    pub token: String,
    pub unit: EtariffRateUnit,
}

#[derive(Clone, Debug)]
pub struct StoredCeilingBasis {
    pub handoff: RateBasisHandoff,
    pub legal: BTreeMap<ScopeId, StoredLegalSelection>,
}

#[derive(Clone, Debug)]
pub struct ResolvedCeiling {
    pub cut: QueryCut,
    pub legal_cut: QueryCut,
    pub source_cut: QueryCut,
    pub view: MovementCeilingView,
    pub bases: BTreeMap<ScopeId, StoredCeilingBasis>,
    pub legal: BTreeMap<CeilingPriceRole, StoredLegalSelection>,
    pub rates: Vec<CeilingRateToken>,
    pub clauses: Vec<RevCosClause>,
    pub notice: Option<ResolvedNotice>,
    pub mapping_capture: RetainedFilingSource,
    pub restrictions: SourceRestrictions,
    pub evidence_refs: Vec<ContextRef>,
    pub input_anchor_digest: Digest,
}

impl CeilingInput {
    pub fn from_captured(spec: CeilingSpec, sender_taint: Label, mapping: &CapturedBytes)
        -> Result<Self, CeilingInputError>
    {
        let input = Self { spec, sender_taint, mapping: retain_source_input(mapping)? };
        input.validate()?;
        Ok(input)
    }
    pub fn fingerprint(&self) -> Result<Digest, CeilingInputError> { codec::fingerprint(self) }
    pub fn mapping_capture(&self) -> RetainedFilingSource {
        RetainedFilingSource { raw: self.mapping.raw.clone(), committed: self.mapping.committed }
    }
    pub(crate) fn basis_specs(&self) -> Vec<&CeilingBasisSpec> {
        let mut rows = vec![&self.spec.basis];
        match &self.spec.seed {
            CeilingSeedSpec::Indexed { previous_basis, .. }
            | CeilingSeedSpec::ResetFromNonIndex { previous_basis, .. } => rows.push(previous_basis),
            CeilingSeedSpec::InitialRate { .. } => {},
        }
        rows
    }
    pub(crate) fn prices(&self) -> Vec<(CeilingPriceRole, &CeilingPriceSpec)> {
        let mut rows = match &self.spec.seed {
            CeilingSeedSpec::Indexed { prior_ceiling, prior_rate, .. } => vec![
                (CeilingPriceRole::PriorCeiling, prior_ceiling.as_ref()), (CeilingPriceRole::PriorRate, prior_rate)],
            CeilingSeedSpec::ResetFromNonIndex { prior_rate, .. } => vec![(CeilingPriceRole::PriorRate, prior_rate)],
            CeilingSeedSpec::InitialRate { rate } => vec![(CeilingPriceRole::InitialRate, rate)],
        };
        if let Some(rate) = &self.spec.proposed_rate { rows.push((CeilingPriceRole::ProposedRate, rate)); }
        if let Some(rate) = &self.spec.grandfathered_floor { rows.push((CeilingPriceRole::GrandfatheredFloor, rate)); }
        rows
    }
    pub(crate) fn validate(&self) -> Result<(), CeilingInputError> {
        let spec = &self.spec;
        if spec.scope.context.as_str() != ContextId::CellFil.as_str()
            || spec.scope.world != self.mapping.world
            || spec.scope.observation_policy == Digest::from_bytes([0; 32])
            || spec.admission.witness != self.mapping.raw.content_digest
            || spec.policy != FilingVintagePolicy::LatestAsKnownAt(spec.cut.at())
            || !(3..=9998).contains(&spec.index_year)
            || !(-50_400..=50_400).contains(&spec.reporting_utc_offset_seconds)
            || spec.reporting_utc_offset_seconds % 60 != 0
        { return Err(CeilingInputError::Invalid("ceiling requires an operational scope and exact captured interpretation witness")); }
        spec.admission.fingerprint()?;
        let carrier = &spec.basis.movement.carrier;
        let mut ids = BTreeSet::new();
        let mut source_count = 0usize;
        for basis in self.basis_specs() {
            validate_movement(&basis.movement)?;
            if !ids.insert(&basis.id) || basis.movement.carrier != *carrier
                || basis.instruments.len() > MAX_CEILING_INSTRUMENTS
            { return Err(CeilingInputError::Invalid("ceiling basis identities must be distinct and retain the same carrier")); }
            match &basis.disposition {
                RateBasisDisposition::Supported(RateBasisKind::Negotiated | RateBasisKind::Settlement)
                    if basis.movement.customer_scope == RateBasisCustomerScope::Unspecified =>
                    return Err(CeilingInputError::Invalid("negotiated and settlement bases require explicit customer scope")),
                RateBasisDisposition::Unresolved { detail, .. } if !bounded_text(detail) =>
                    return Err(CeilingInputError::Invalid("unresolved ceiling basis requires a bounded reason")),
                RateBasisDisposition::Conflicted { reason } if !bounded_text(reason) =>
                    return Err(CeilingInputError::Invalid("conflicted ceiling basis requires a bounded reason")),
                _ => {},
            }
            for versions in basis.instruments.values() {
                source_count = source_count.checked_add(versions.len())
                    .filter(|count| *count <= MAX_CEILING_SOURCES)
                    .ok_or(CeilingInputError::Invalid("ceiling sources exceed their aggregate bound"))?;
                if versions.is_empty() { return Err(CeilingInputError::Invalid("ceiling instrument lacks per-version clause selectors")); }
                for selector in versions.values() {
                    if !valid_record(&selector.record, carrier) || selector.source.as_bytes() == &[0; 32]
                        || selector.text_start >= selector.text_end
                        || selector.text_end - selector.text_start > 16 * 1024
                        || selector.original_tag.as_ref().is_some_and(|tag| tag.len() > MAX_TEXT)
                    { return Err(CeilingInputError::Invalid("ceiling basis requires exact bounded eTariff clause spans")); }
                }
            }
        }
        for (_, price) in self.prices() {
            validate_movement(&price.movement)?;
            if price.movement.carrier != *carrier || price.sources.is_empty()
                || price.sources.len() > crate::pct_inputs::MAX_PCT_RATE_SOURCES
                || price.denominator.unit() != Unit::Barrel
                || !matches!(price.denominator.definition(), BasisDefinition::Liquid(_))
            { return Err(CeilingInputError::Invalid("ceiling prices require bounded source selectors and a complete barrel basis")); }
            source_count = source_count.checked_add(price.sources.len())
                .filter(|count| *count <= MAX_CEILING_SOURCES)
                .ok_or(CeilingInputError::Invalid("ceiling sources exceed their aggregate bound"))?;
            for selector in price.sources.values() {
                if !valid_record(&selector.record, carrier) || selector.source.as_bytes() == &[0; 32]
                    || selector.token_start >= selector.token_end || selector.token_end - selector.token_start > 128
                { return Err(CeilingInputError::Invalid("ceiling prices require exact bounded eTariff numeric tokens")); }
            }
        }
        if let Some(notice) = &spec.notice {
            if notice.spec.scope != spec.scope || notice.spec.index_year != spec.index_year
                || notice.spec.reporting_utc_offset_seconds != spec.reporting_utc_offset_seconds
                || notice.spec.effective.start().unix_seconds() != spec.basis.movement.effective.start_unix_seconds()
                || notice.spec.effective.end().unix_seconds() != spec.basis.movement.effective.end_unix_seconds()
            { return Err(CeilingInputError::Invalid("ceiling notice declaration must bind the exact current movement interval and scope")); }
            notice.fingerprint()?;
        }
        Ok(())
    }
}

fn bounded_text(value: &str) -> bool {
    !value.trim().is_empty() && value.len() <= MAX_TEXT && !value.chars().any(char::is_control)
}
fn valid_record(value: &EtariffRecordKey, carrier: &str) -> bool {
    value.company_id == carrier && value.tariff_id >= 0 && value.record_id >= 0
        && bounded_text(&value.option_code) && bounded_text(&value.version)
}
fn validate_movement(value: &RateBasisMovement) -> Result<(), CeilingInputError> {
    let cid = value.carrier.as_bytes();
    let service = match &value.service_or_tariff_item {
        RateBasisService::Service(value) | RateBasisService::TariffItem(value) => value,
    };
    let customer = match &value.customer_scope {
        RateBasisCustomerScope::Unspecified => true,
        RateBasisCustomerScope::AllCustomers(value) | RateBasisCustomerScope::Specific(value) => bounded_text(value),
    };
    if cid.len() != 7 || cid[0] != b'C' || !cid[1..].iter().all(u8::is_ascii_digit)
        || ![&value.origin, &value.destination, service].into_iter().all(|text| bounded_text(text)) || !customer
    { return Err(CeilingInputError::Invalid("ceiling movement requires an exact CID, route, service and customer scope")); }
    Ok(())
}

#[derive(Debug)]
pub enum CeilingInputError {
    Invalid(&'static str), Authorization(AuthError), Claim(ClaimError), Record(RecordError),
    Capture(CaptureError), Store(FilingStoreError), Legal(LegalStoreError), Query(FilingQueryError),
    Basis(RateBasisError), Ceiling(CeilingError), Movement(MovementError), Notice(NoticeInputError),
    Rate(PctInputError), Clause(RevCosInputError),
}
impl CeilingInputError {
    pub fn refusal_code(&self) -> Option<u16> {
        match self {
            Self::Authorization(error) => Some(error.refusal_code()),
            Self::Claim(ClaimError::Refused(error)) => Some(error.code.number()),
            Self::Record(error) => error.refusal_code(), Self::Query(error) => error.refusal_code(),
            Self::Legal(error) => error.refusal_code(), Self::Basis(error) => error.refusal_code(),
            Self::Ceiling(error) => error.refusal_code(), Self::Movement(error) => error.refusal_code(),
            Self::Notice(error) => error.refusal_code(), Self::Rate(error) => error.refusal_code(),
            Self::Clause(error) => error.refusal_code(),
            Self::Capture(CaptureError::AvailabilityLookahead) => Some(208), _ => None,
        }
    }
}
impl fmt::Display for CeilingInputError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(message) => f.write_str(message), Self::Authorization(error) => error.fmt(f),
            Self::Claim(error) => error.fmt(f), Self::Record(error) => error.fmt(f),
            Self::Capture(error) => error.fmt(f), Self::Store(error) => error.fmt(f),
            Self::Legal(error) => error.fmt(f), Self::Query(error) => error.fmt(f),
            Self::Basis(error) => error.fmt(f), Self::Ceiling(error) => error.fmt(f),
            Self::Movement(error) => error.fmt(f), Self::Notice(error) => error.fmt(f),
            Self::Rate(error) => error.fmt(f), Self::Clause(error) => error.fmt(f),
        }
    }
}
impl std::error::Error for CeilingInputError {}
macro_rules! from_error {
    ($source:ty, $variant:ident) => {
        impl From<$source> for CeilingInputError { fn from(error: $source) -> Self { Self::$variant(error) } }
    };
}
from_error!(AuthError, Authorization);
from_error!(ClaimError, Claim);
from_error!(RecordError, Record);
from_error!(CaptureError, Capture);
from_error!(FilingStoreError, Store);
from_error!(LegalStoreError, Legal);
from_error!(FilingQueryError, Query);
from_error!(RateBasisError, Basis);
from_error!(CeilingError, Ceiling);
from_error!(MovementError, Movement);
from_error!(NoticeInputError, Notice);
from_error!(PctInputError, Rate);
from_error!(RevCosInputError, Clause);

pub fn validate_ceiling_inputs(inputs: &[CeilingInput], readers: &BTreeMap<ScopeId, FilingReader>)
    -> Result<(), &'static str>
{
    if inputs.len() > MAX_INPUTS { return Err("ceiling configuration exceeds its bounded input roster"); }
    for (index, input) in inputs.iter().enumerate() {
        input.validate().map_err(|_| "invalid captured ceiling declaration")?;
        if !readers.values().any(|reader| reader.scope == input.spec.scope) {
            return Err("ceiling input requires a configured filing reader scope");
        }
        if inputs[..index].iter().any(|previous| previous.spec.scope == input.spec.scope
            && previous.spec.id == input.spec.id && previous.spec.index_year == input.spec.index_year)
        { return Err("ambiguous ceiling declaration for one reader, movement and index year"); }
    }
    Ok(())
}

impl ServiceNode {
    #[allow(clippy::too_many_arguments)]
    pub fn resolve_ceiling_input(
        &self, credential: &SessionCredential, peer_uid: u32, scope: &FilingDecisionScope,
        input: &CeilingInput, anchor: &str, registry: &Registry, context: &ViewContext<'_>,
    ) -> Result<Projected<ResolvedCeiling>, CeilingInputError> {
        let session = self.sessions.authenticate(credential, peer_uid, "fplined")?;
        self.sessions.require_role(session, ServiceRoleCap::OperatorRead)?;
        let principal = ScopeId::parse(&session.principal_id)?;
        if scope.world != session.world || scope.principal != principal
            || context.viewer.world() != &session.world
            || context.viewer.recipient() != &Recipient::Principal(principal)
            || context.usage.form != DisclosureForm::TypedValue
            || !matches!(context.usage.venue, DisclosureVenue::Internal(_))
        { return Err(CeilingInputError::Invalid("ceiling scope and internal typed viewer must match the authenticated principal and world")); }
        let Some(anchor) = self.anchor_at(anchor) else { return Ok(Projected::NotFound); };
        resolve_ceiling(&self.ledger, &self.cas, input, scope, anchor, registry, context)
    }
}
