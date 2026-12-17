//! Source-only declarations for the oil-pipeline PCT diagnostic.
//!
//! A declaration names actual admitted legal instruments, exact eTariff record
//! tokens and filed Page 700 cells. It contains no numeric operands or cached
//! selections. Every resolution recovers those records at one retained anchor
//! using independent CELL-REG and CELL-FIL sequences and current disclosure rights.

pub(crate) mod codec;
mod resolve;
pub(crate) mod rates;

pub use codec::{decode_pct_input, encode_pct_input, MAX_PCT_DECLARATION_BYTES};
pub(crate) use resolve::{resolve_pct, pct_resolver};
pub(crate) use resolve::preflight as guard_pct_input;

use std::{collections::BTreeMap, fmt};
use fpline_claim::{
    ClaimError, DisclosureForm, DisclosureVenue, FilingAdmission, FilingDecisionScope,
    FilingFactId, FilingFactView, FilingQueryError, FilingVintagePolicy, Label, LegalFactId, Projected, QueryCut,
    Recipient, RecordError, ScopeId, SourceRestrictions, SourceSha256, ViewContext,
    filing_quarters::FilingQuarterSource,
};
use fpline_core::{Digest, rate_basis::{RateBasisCustomerScope, RateBasisMovement, RateBasisService}};
use fpline_envelope::JsonValue;
use fpline_filing::etariff::{EtariffError, EtariffLocator, EtariffRecordKey};
use fpline_ledger::{ContextId, ContextRef};
use fpline_regscreen::{pct::PctRole, pct_source::{PctSourceError, PctSourceView}};
use fpline_units::{BasisDefinition, BasisRow, Registry, Unit};
use crate::{ServiceNode, SessionCredential, ServiceRoleCap};
use crate::filing_access::FilingReader;
use crate::filing_store::{FilingStoreError, RetainedFilingSource};
use crate::harvest_store::{CaptureError, CapturedBytes, RetainedSourceInput, retain_source_input};
use crate::legal_store::{LegalStoreError, StoredLegalSelection};
use crate::session::AuthError;

pub const MAX_PCT_RATE_SOURCES: usize = 256;
pub const PCT_RATE_FIELD: &str = "pct.etariff.rate";
pub(crate) const MAX_INPUTS: usize = 256;

/// The printed denomination is an explicit owner interpretation of the source.
/// Both variants resolve to exact USD/barrel arithmetic; neither chooses a legal
/// status, an effective date or a liquid reference-condition basis.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EtariffRateUnit { DollarsPerBarrel, CentsPerBarrel }

/// Byte offsets address the XML-decoded `record_plain_text` field. They are not
/// offsets in the raw XML document. The adapter retains both coordinate systems
/// separately and rejects invalid UTF-8 boundaries or a nonnumeric token.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EtariffRateSelector {
    pub source: SourceSha256,
    pub record: EtariffRecordKey,
    pub token_start: usize,
    pub token_end: usize,
    pub unit: EtariffRateUnit,
}

/// An exact instrument and movement, with a token binding for each admitted
/// legal version the owner intends this declaration to use. A newly admitted
/// amendment cannot inherit an older version's extraction or interpretation.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PctRateSpec {
    pub instrument: ScopeId,
    pub movement: RateBasisMovement,
    pub schedule: ScopeId,
    pub component: ScopeId,
    pub denominator: BasisRow,
    pub sources: BTreeMap<LegalFactId, EtariffRateSelector>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PctSpec {
    pub id: ScopeId,
    pub scope: FilingDecisionScope,
    /// Original interpretation boundary; runtime resolution retains this and
    /// independently derives both authority caps from the served anchor.
    pub cut: QueryCut,
    pub policy: FilingVintagePolicy,
    pub admission: FilingAdmission,
    pub index_year: i32,
    pub reporting_utc_offset_seconds: i32,
    pub movement: RateBasisMovement,
    pub earlier_total: FilingQuarterSource,
    pub later_total: FilingQuarterSource,
    pub prior_rate: Option<PctRateSpec>,
    pub proposed_rate: Option<PctRateSpec>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PctInput {
    pub spec: PctSpec,
    pub sender_taint: Label,
    pub(crate) mapping: RetainedSourceInput,
}

#[derive(Clone, Debug)]
pub struct PctFilingSource {
    pub fact: FilingFactView,
    pub provenance: JsonValue,
    pub committed: ContextRef,
}

/// The selected exact token and its two distinct provenance coordinate systems.
#[derive(Clone, Debug)]
pub struct PctRateToken {
    pub role: PctRole,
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
pub struct ResolvedPct {
    pub cut: QueryCut,
    pub legal_cut: QueryCut,
    pub view: PctSourceView,
    pub legal: BTreeMap<PctRole, StoredLegalSelection>,
    pub filings: BTreeMap<FilingFactId, PctFilingSource>,
    pub rates: Vec<PctRateToken>,
    pub mapping_capture: RetainedFilingSource,
    pub restrictions: SourceRestrictions,
    pub evidence_refs: Vec<ContextRef>,
    pub input_anchor_digest: Digest,
}

impl PctInput {
    pub fn from_captured(spec: PctSpec, sender_taint: Label, mapping: &CapturedBytes)
        -> Result<Self, PctInputError>
    {
        let input = Self { spec, sender_taint, mapping: retain_source_input(mapping)? };
        input.validate()?;
        Ok(input)
    }

    pub fn fingerprint(&self) -> Result<Digest, PctInputError> { codec::fingerprint(self) }

    pub fn mapping_capture(&self) -> RetainedFilingSource {
        RetainedFilingSource { raw: self.mapping.raw.clone(), committed: self.mapping.committed }
    }

    /// Structural checks confer no source authenticity or calculation verdict.
    pub(crate) fn validate(&self) -> Result<(), PctInputError> {
        let spec = &self.spec;
        if spec.scope.context.as_str() != ContextId::CellFil.as_str()
            || spec.scope.world != self.mapping.world
            || spec.scope.observation_policy == Digest::from_bytes([0; 32])
            || spec.admission.witness != self.mapping.raw.content_digest
            || spec.policy != FilingVintagePolicy::LatestAsKnownAt(spec.cut.at())
            || !(3..=9998).contains(&spec.index_year)
            || !(-50_400..=50_400).contains(&spec.reporting_utc_offset_seconds)
            || spec.reporting_utc_offset_seconds % 60 != 0
        { return Err(PctInputError::Invalid("PCT requires an operational filing scope and its exact captured interpretation witness")); }
        spec.admission.fingerprint()?;
        validate_movement(&spec.movement)?;
        for source in [&spec.earlier_total, &spec.later_total] {
            if source.selected.is_some() || !source.source_pins_are_valid() {
                return Err(PctInputError::Invalid("PCT filed totals require pinned source-only selectors"));
            }
        }
        for rate in [&spec.prior_rate, &spec.proposed_rate].into_iter().flatten() {
            validate_movement(&rate.movement)?;
            if rate.sources.is_empty() || rate.sources.len() > MAX_PCT_RATE_SOURCES
                || rate.denominator.unit() != Unit::Barrel
                || !matches!(rate.denominator.definition(), BasisDefinition::Liquid(_))
                || rate.movement.carrier != spec.movement.carrier
            { return Err(PctInputError::Invalid("PCT legal rates require a complete barrel basis and bounded source bindings")); }
            for selector in rate.sources.values() {
                if selector.source.as_bytes() == &[0; 32]
                    || selector.record.company_id != rate.movement.carrier
                    || selector.record.tariff_id < 0 || selector.record.record_id < 0
                    || !bounded_text(&selector.record.option_code)
                    || !bounded_text(&selector.record.version)
                    || selector.token_start >= selector.token_end
                    || selector.token_end - selector.token_start > 128
                { return Err(PctInputError::Invalid("PCT rate extraction requires an exact eTariff record and bounded numeric token")); }
            }
        }
        Ok(())
    }
}

fn bounded_text(value: &str) -> bool {
    !value.trim().is_empty() && value.len() <= 4096 && !value.chars().any(char::is_control)
}
fn validate_movement(value: &RateBasisMovement) -> Result<(), PctInputError> {
    let carrier = value.carrier.strip_prefix('C').is_some_and(|digits|
        !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit()));
    let service = match &value.service_or_tariff_item {
        RateBasisService::Service(value) | RateBasisService::TariffItem(value) => value,
    };
    let customer = match &value.customer_scope {
        RateBasisCustomerScope::Unspecified => true,
        RateBasisCustomerScope::AllCustomers(value) | RateBasisCustomerScope::Specific(value) => bounded_text(value),
    };
    if !carrier || ![&value.carrier, &value.origin, &value.destination, service]
        .into_iter().all(|value| bounded_text(value)) || !customer
    { return Err(PctInputError::Invalid("PCT movement requires an exact carrier, route, service and customer scope")); }
    Ok(())
}

#[derive(Debug)]
pub enum PctInputError {
    Invalid(&'static str), Authorization(AuthError), Claim(ClaimError), Record(RecordError),
    Capture(CaptureError), Store(FilingStoreError), Legal(LegalStoreError), Query(FilingQueryError),
    Parse(EtariffError), Screen(PctSourceError),
}
impl PctInputError {
    pub fn refusal_code(&self) -> Option<u16> {
        match self {
            Self::Authorization(error) => Some(error.refusal_code()),
            Self::Claim(ClaimError::Refused(error)) => Some(error.code.number()),
            Self::Record(error) => error.refusal_code(), Self::Query(error) => error.refusal_code(),
            Self::Legal(error) => error.refusal_code(),
            Self::Screen(error) => error.refusal_code(),
            Self::Capture(CaptureError::AvailabilityLookahead) => Some(208), _ => None,
        }
    }
}
impl fmt::Display for PctInputError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(message) => f.write_str(message), Self::Authorization(error) => error.fmt(f),
            Self::Claim(error) => error.fmt(f), Self::Record(error) => error.fmt(f),
            Self::Capture(error) => error.fmt(f), Self::Store(error) => error.fmt(f),
            Self::Legal(error) => error.fmt(f), Self::Query(error) => error.fmt(f),
            Self::Parse(error) => error.fmt(f), Self::Screen(error) => error.fmt(f),
        }
    }
}
impl std::error::Error for PctInputError {}
macro_rules! from_error {
    ($source:ty, $variant:ident) => {
        impl From<$source> for PctInputError { fn from(error: $source) -> Self { Self::$variant(error) } }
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
from_error!(PctSourceError, Screen);

pub fn validate_pct_inputs(inputs: &[PctInput], readers: &BTreeMap<ScopeId, FilingReader>)
    -> Result<(), &'static str>
{
    if inputs.len() > MAX_INPUTS { return Err("PCT configuration exceeds its bounded input roster"); }
    for (index, input) in inputs.iter().enumerate() {
        input.validate().map_err(|_| "invalid captured PCT declaration")?;
        if !readers.values().any(|reader| reader.scope == input.spec.scope) {
            return Err("PCT input requires a configured filing reader scope");
        }
        for previous in inputs[..index].iter().filter(|p| p.spec.scope == input.spec.scope
            && p.spec.id == input.spec.id)
        {
            let (old, new) = if previous.spec.cut.sequence() < input.spec.cut.sequence() {
                (&previous.spec, &input.spec)
            } else { (&input.spec, &previous.spec) };
            // Only a later, explicitly admitted revision of the same movement
            // can reuse its ID. Both vintages retain their exact source pins.
            if old.cut.sequence() >= new.cut.sequence() || old.cut.at() >= new.cut.at()
                || old.admission.sequence >= new.admission.sequence
                || new.admission.sequence != new.cut.sequence()
                || !new.admission.available_to_decider.available_by(new.cut.at())
                || !old.admission.available_to_decider.available_by(old.cut.at())
                || old.index_year != new.index_year || old.movement != new.movement
                || old.reporting_utc_offset_seconds != new.reporting_utc_offset_seconds
            { return Err("ambiguous PCT movement declaration for one reader scope"); }
        }
    }
    Ok(())
}

/// Select declarations before applying disclosure. Never fall back to a
/// superseded declaration when the reader cannot see the latest revision.
pub(crate) fn pct_at_cut<'a>(
    inputs: &'a [PctInput], scope: &FilingDecisionScope, year: i32, anchor: &fpline_ledger::Anchor,
) -> BTreeMap<&'a str, &'a PctInput> {
    let at = anchor.record_time.observed_at();
    let seq = anchor.contexts.get(&ContextId::CellFil).map_or(0, |head| head.seq);
    let mut selected = BTreeMap::new();
    for input in inputs {
        let spec = &input.spec;
        if &spec.scope != scope || spec.index_year != year { continue; }
        let order = |s: &PctSpec| {
            let current = s.cut.sequence() <= seq && s.cut.at() <= at;
            // Preserve direct reads' lookahead refusal when no revision is
            // old enough, independent of the order of the owner roster.
            (current, if current { s.cut.sequence() } else { u64::MAX - s.cut.sequence() })
        };
        selected.entry(spec.id.as_str()).and_modify(|prior: &mut &PctInput| {
            if order(spec) > order(&prior.spec) { *prior = input; }
        }).or_insert(input);
    }
    selected
}

impl ServiceNode {
    #[allow(clippy::too_many_arguments)]
    pub fn resolve_pct_input(
        &self, credential: &SessionCredential, peer_uid: u32, scope: &FilingDecisionScope,
        input: &PctInput, anchor: &str, registry: &Registry, context: &ViewContext<'_>,
    ) -> Result<Projected<ResolvedPct>, PctInputError> {
        let session = self.sessions.authenticate(credential, peer_uid, "fplined")?;
        self.sessions.require_role(session, ServiceRoleCap::OperatorRead)?;
        let principal = ScopeId::parse(&session.principal_id)?;
        if scope.world != session.world || scope.principal != principal
            || context.viewer.world() != &session.world
            || context.viewer.recipient() != &Recipient::Principal(principal)
            || context.usage.form != DisclosureForm::TypedValue
            || !matches!(context.usage.venue, DisclosureVenue::Internal(_))
        { return Err(PctInputError::Invalid("PCT scope and internal typed viewer must match the authenticated principal and world")); }
        let Some(anchor) = self.anchor_at(anchor) else { return Ok(Projected::NotFound); };
        resolve_pct(&self.ledger, &self.cas, input, scope, anchor, registry, context)
    }
}
