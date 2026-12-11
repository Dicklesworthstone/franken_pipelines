//! Durable, source-bound total-capital return declarations (BD-085).
//!
//! An owner supplies a captured canonical declaration and actual governed
//! captures for every declared filing, construction and independent-check pin.
//! The original declaration is preserved exactly. Its typed admission fields
//! are source-owner annotations, not service receipts: a loaded declaration
//! receives this store's real CELL-FIL admission and conservative availability.
//! Rebinding a read cut never rewrites a source pin, concept receipt or formula.

mod codec;
mod event;
mod service;

use std::{collections::{BTreeMap, BTreeSet}, fmt};
use fpline_claim::{
    ClaimError, DisclosureForm, DisclosureVenue, Existence, FilingAdmission,
    FilingDecisionScope, FilingQuery, FilingQueryError, FilingReadMode,
    FilingVintagePolicy, GuardedOutput, Label, Projected, QueryCut, RecordError,
    Restriction, RightsManifest, ScopeId, SourceRestrictions, SourceSha256,
    ViewContext, guard,
};
use fpline_core::{Digest, WorldId, hash::hash};
use fpline_envelope::{JsonValue, json};
use fpline_ledger::{Anchor, ContextId, ContextRef, DeltaRecord, HeadWitness, LedgerError, LedgerStore};
use fpline_object::{CasError, CasStore};
use fpline_regscreen::ror_interval::{Construction, ReturnError, ReturnPopulationMapping};
use fpline_runtime::storage::DurabilityClass;
use fpline_time::{AvailabilityTime, Instant, SupportedTime, TimeEvidence};
use fpline_units::{Registry, RuntimeId};
use crate::filing_store::{FilingConsumerState, FilingStoreError, filing_consumer_state,
    guard_filing_consumer_scope, operationally_available};
use crate::harvest_store::{CaptureError, CapturedBytes, RetainedSourceInput,
    decode_source_input, encode_source_input, guard_source_inputs, project_source_inputs,
    retain_source_input, source_input_checked_at};
use crate::ror_compute::ReturnPopulationInput;
use crate::session::AuthError;

const POPULATION_KIND: &str = "ror.population.admission";
const MAX_RECORDS: usize = 4096;
const MAX_REFS: usize = 32_768;
const MAX_CAPTURE_INPUTS: usize = 4096;

/// Serialize a source owner's explicit interpretation for governed capture.
/// This creates no admission, verifies no reviewer and qualifies no gate.
pub fn encode_return_population(input: &ReturnPopulationInput) -> Result<Vec<u8>, RorStoreError> {
    codec::encode_population(input)
}

/// The declaration's own cut identifies the retained seed filings. `anchor`
/// identifies the later cut containing the captured declaration and evidence.
/// Every influential source must be supplied as actual retained capture proof;
/// digest-only references are insufficient, including for missing operands.
pub struct ReturnPopulationWrite<'a> {
    pub key: &'a str,
    pub source: &'a CapturedBytes,
    pub evidence: Vec<&'a CapturedBytes>,
    pub anchor: &'a str,
    pub decided_at: Instant,
    pub available_to_decider: AvailabilityTime,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReturnPopulationReceipt {
    pub committed: ContextRef,
    pub record_time: TimeEvidence,
    pub input_digest: Digest,
    /// Fingerprint of the exact original declaration, before read-cut binding.
    pub population_digest: Digest,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReturnPopulationCommit {
    pub receipt: ReturnPopulationReceipt,
    pub already_prepared: bool,
    pub anchor: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReturnPopulationRequest {
    pub mapping: ContextRef,
    pub anchor: String,
    pub decided_at: Instant,
}

#[derive(Clone, Debug)]
pub struct ReturnPopulationLoaded {
    pub input: ReturnPopulationInput,
    pub receipt: ReturnPopulationReceipt,
    /// BLAKE3 of the captured canonical declaration bytes.
    pub archive_digest: Digest,
    pub restrictions: SourceRestrictions,
    pub evidence_refs: Vec<ContextRef>,
    pub declaration_cut: QueryCut,
    pub declaration_card_digests: BTreeMap<Construction, Digest>,
}

#[derive(Debug)]
pub enum RorStoreError {
    Authorization(AuthError), Claim(ClaimError), Record(RecordError), Query(FilingQueryError),
    Return(ReturnError), Filing(FilingStoreError), Capture(CaptureError),
    Ledger(LedgerError), Cas(CasError), Invalid(&'static str), Integrity(&'static str),
    Conflict(&'static str), Clock(String), Publication(String),
}
impl RorStoreError {
    pub fn refusal_code(&self) -> Option<u16> {
        match self {
            Self::Return(error) => error.refusal_code(), Self::Query(error) => error.refusal_code(),
            Self::Record(error) => error.refusal_code(), Self::Conflict(_) => Some(560),
            Self::Ledger(LedgerError::StaleWitness { .. }) => Some(561), _ => None,
        }
    }
}
impl fmt::Display for RorStoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Authorization(e) => e.fmt(f), Self::Claim(e) => e.fmt(f), Self::Record(e) => e.fmt(f),
            Self::Query(e) => e.fmt(f), Self::Return(e) => e.fmt(f), Self::Filing(e) => e.fmt(f),
            Self::Capture(e) => e.fmt(f), Self::Ledger(e) => e.fmt(f), Self::Cas(e) => e.fmt(f),
            Self::Invalid(s) | Self::Integrity(s) | Self::Conflict(s) => f.write_str(s),
            Self::Clock(s) => write!(f, "return population record clock: {s}"),
            Self::Publication(s) => write!(f, "return population committed; publication needs reconciliation: {s}"),
        }
    }
}
impl std::error::Error for RorStoreError {}
macro_rules! from_error {
    ($source:ty, $variant:ident) => {
        impl From<$source> for RorStoreError { fn from(error: $source) -> Self { Self::$variant(error) } }
    };
}
from_error!(AuthError, Authorization);
from_error!(ClaimError, Claim);
from_error!(RecordError, Record);
from_error!(FilingQueryError, Query);
from_error!(ReturnError, Return);
from_error!(FilingStoreError, Filing);
impl From<CaptureError> for RorStoreError {
    fn from(error: CaptureError) -> Self {
        match error {
            CaptureError::Cas(cas) => Self::Cas(cas),
            other => Self::Capture(other),
        }
    }
}
from_error!(LedgerError, Ledger);
from_error!(CasError, Cas);

#[derive(Clone)]
struct PopulationEvent {
    scope: FilingDecisionScope,
    key: String,
    source: RetainedSourceInput,
    evidence: Vec<RetainedSourceInput>,
    anchor: String,
    decided_at: Instant,
    available_to_decider: AvailabilityTime,
    declaration_cut: QueryCut,
    population_digest: Digest,
    restrictions: SourceRestrictions,
    refs: Vec<ContextRef>,
}
impl PopulationEvent {
    fn digest(&self) -> Result<Digest, RorStoreError> { Ok(hash(&event::encode(self)?)) }
    fn inputs(&self) -> Vec<&RetainedSourceInput> {
        std::iter::once(&self.source).chain(&self.evidence).collect()
    }
}

fn check_key(key: &str) -> Result<(), RorStoreError> {
    if key.is_empty() || key.len() > 1024 || key.chars().any(char::is_control) {
        return Err(RorStoreError::Invalid("bounded nonempty return population key required"));
    }
    Ok(())
}
fn join(left: &SourceRestrictions, right: &SourceRestrictions) -> Result<SourceRestrictions, RorStoreError> {
    Ok(SourceRestrictions { label: left.label.join(&right.label)?, rights: left.rights.join(&right.rights)? })
}
fn internal(source: &SourceRestrictions, sender: &Label) -> Result<SourceRestrictions, RorStoreError> {
    Ok(SourceRestrictions { label: source.label.join(sender)?.join(&Label::new([Restriction::Internal])?)?,
        rights: source.rights.clone() })
}
fn permitted(world: &WorldId, restrictions: &SourceRestrictions, digest: Digest, context: &ViewContext<'_>) -> bool {
    matches!(guard(Some(GuardedOutput { world, label: &restrictions.label, rights: &restrictions.rights,
        existence: &Existence::ContentOnly, digest }), context, || ()), Ok(Projected::Visible(())))
}
fn bounded_refs(refs: impl IntoIterator<Item = ContextRef>) -> Result<Vec<ContextRef>, RorStoreError> {
    let refs = refs.into_iter().collect::<BTreeSet<_>>();
    if refs.len() > MAX_REFS { return Err(RorStoreError::Invalid("return population dependency bound")); }
    Ok(refs.into_iter().collect())
}
fn query_cut(anchor: &Anchor, at: Instant) -> Result<QueryCut, RorStoreError> {
    Ok(QueryCut::new(RuntimeId::parse(&anchor.anchor_id)
        .map_err(|_| RorStoreError::Integrity("invalid retained return population anchor"))?,
        anchor.contexts.get(&ContextId::CellFil).map_or(0, |head| head.seq), at)?)
}
fn eligible_refs(ledger: &LedgerStore, refs: &[ContextRef], anchor: &Anchor, at: Instant) -> Result<(), RorStoreError> {
    let mut ready = BTreeMap::new();
    for reference in refs {
        let batches = ledger.batches_for(reference.context);
        let index = batches.binary_search_by_key(&reference.seq, |batch| batch.seq)
            .map_err(|_| RorStoreError::Integrity("return population dependency is not retained"))?;
        if batches[index].digest() != reference.digest {
            return Err(RorStoreError::Integrity("return population dependency differs from retained authority"));
        }
        if anchor.contexts.get(&reference.context).map_or(0, |head| head.seq) < reference.seq
            || !operationally_available(ledger, *reference, at, &mut ready) {
            return Err(ReturnError::AvailabilityLookahead.into());
        }
    }
    Ok(())
}
fn guard_inputs(ledger: &LedgerStore, inputs: &[&RetainedSourceInput], context: &ViewContext<'_>)
    -> Result<Projected<()>, RorStoreError> {
    if inputs.is_empty() || inputs.len() > MAX_CAPTURE_INPUTS { return Ok(Projected::NotFound); }
    // Complete this metadata-only pass over EVERY chunk before opening ANY
    // source object. The underlying source helper is bounded at sixteen inputs.
    for chunk in inputs.chunks(16) {
        if !matches!(guard_source_inputs(ledger, chunk, context)?, Projected::Visible(())) {
            return Ok(Projected::NotFound);
        }
    }
    Ok(Projected::Visible(()))
}
fn project_inputs(ledger: &LedgerStore, cas: &CasStore, inputs: &[&RetainedSourceInput], context: &ViewContext<'_>)
    -> Result<Projected<Vec<ContextRef>>, RorStoreError> {
    if !matches!(guard_inputs(ledger, inputs, context)?, Projected::Visible(())) { return Ok(Projected::NotFound); }
    let mut refs = Vec::new();
    for chunk in inputs.chunks(16) {
        let Projected::Visible(verified) = project_source_inputs(ledger, cas, chunk, context)?
            else { return Ok(Projected::NotFound); };
        refs.extend(verified.into_iter().flat_map(|input| input.refs));
    }
    Ok(Projected::Visible(bounded_refs(refs)?))
}
fn declared_restrictions(input: &ReturnPopulationInput) -> Result<SourceRestrictions, RorStoreError> {
    let mut restrictions = input.mapping.spec().admission.restrictions.clone();
    for card in &input.mapping.spec().cards { restrictions = join(&restrictions, &card.admission.restrictions)?; }
    internal(&restrictions, &input.sender_taint)
}
fn combined_restrictions(input: &ReturnPopulationInput, captures: &[&RetainedSourceInput])
    -> Result<SourceRestrictions, RorStoreError> {
    let mut restrictions = declared_restrictions(input)?;
    for capture in captures { restrictions = join(&restrictions, &capture.restrictions)?; }
    Ok(restrictions)
}
fn verify_pins(input: &ReturnPopulationInput, captures: &[&RetainedSourceInput]) -> Result<(), RorStoreError> {
    let actual: BTreeSet<_> = captures.iter().map(|capture| capture.raw.source_sha256).collect();
    let spec = input.mapping.spec();
    let mut required: BTreeSet<SourceSha256> = spec.cards.iter().map(|card| card.source_sha256).collect();
    for binding in spec.members.iter().flat_map(|member| &member.cells) {
        required.extend(binding.source_sha256s.iter().copied());
        if let Some(receipt) = &binding.concept_receipt { required.insert(receipt.independent_check_sha256); }
    }
    if !required.is_subset(&actual) {
        return Err(RorStoreError::Invalid("every declared return source pin requires its actual governed capture"));
    }
    Ok(())
}
fn verify_seed_bindings(input: &ReturnPopulationInput, state: &FilingConsumerState, context: &ViewContext<'_>)
    -> Result<Projected<()>, RorStoreError> {
    let spec = input.mapping.spec();
    for binding in spec.members.iter().flat_map(|member| &member.cells) {
        let selected = state.history.project(&FilingQuery { cell: binding.cell.clone(), parser: binding.extraction.clone(),
            policy: Some(spec.vintage_policy.clone()), cut: spec.cut.clone(), mode: FilingReadMode::Operational,
            require_fact: None }, context)?;
        let selected = match selected {
            Projected::Visible(Ok(selected)) => selected,
            Projected::Visible(Err(FilingQueryError::NoFactInDomain)) => continue,
            // The guarded complete scope proves no record for this logical
            // cell was admitted. Keep its declared member and source pins;
            // later calculation must retain the incomplete denominator.
            Projected::NotFound if !state.facts.values().any(|record|
                record.fact.key().cell == binding.cell) => continue,
            Projected::Visible(Err(error)) => return Err(error.into()),
            _ => return Ok(Projected::NotFound),
        };
        let record = state.facts.get(selected.fact().id())
            .ok_or(RorStoreError::Integrity("return seed has no retained extraction provenance"))?;
        if selected.fact().key().cell != binding.cell || selected.fact().extraction() != &binding.extraction
            || selected.material_source_sha256s() != &binding.source_sha256s
            || !state.refs.contains(&record.committed) {
            return Err(RorStoreError::Invalid("return declaration source pins differ from its retained seed selection"));
        }
    }
    Ok(Projected::Visible(()))
}
fn later_availability(left: AvailabilityTime, right: AvailabilityTime) -> Result<AvailabilityTime, RorStoreError> {
    match (left, right) {
        (AvailabilityTime::Supported(left), AvailabilityTime::Supported(right)) =>
            Ok(AvailabilityTime::Supported(SupportedTime::new(left.earliest().max(right.earliest()),
                left.latest().max(right.latest())).map_err(|_| RorStoreError::Integrity("return availability interval"))?)),
        _ => Ok(AvailabilityTime::Unknown),
    }
}
fn bind_admission(original: &FilingAdmission, event: &PopulationEvent, committed: ContextRef, record_time: TimeEvidence)
    -> Result<FilingAdmission, RorStoreError> {
    let available = later_availability(original.available_to_decider, event.available_to_decider)?;
    Ok(FilingAdmission { sequence: committed.seq, ordinal: 0,
        available_to_decider: later_availability(available, AvailabilityTime::Supported(record_time.supported()))?,
        witness: committed.digest, restrictions: join(&original.restrictions, &event.restrictions)? })
}
fn deltas(event: &PopulationEvent, root: Digest, bytes: Vec<u8>) -> Result<Vec<DeltaRecord>, RorStoreError> {
    Ok(vec![DeltaRecord { subject: event.digest()?.to_hex(), kind: POPULATION_KIND.into(), lane: "operator".into(),
        cas_root: Some(root), refs: event.refs.clone(), payload: bytes }])
}
