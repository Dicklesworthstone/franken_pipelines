//! Durable, source-bound legal histories owned by CELL-REG.
//!
//! The source owner independently interprets an issuer act and its availability.
//! This boundary retains that interpretation with the exact governed captures;
//! acquisition time and tariff viewer fields never manufacture legal authority.
//! Every replay and read checks current disclosure before opening any CAS body.

mod codec;
mod read;
mod service;
mod show;

pub(crate) use read::{guard_legal_consumer_scope, legal_consumer_restrictions, read_legal_selection,
    read_rate_history};
#[cfg(feature = "m1")]
pub(crate) use read::LegalReader;

use std::{collections::{BTreeMap, BTreeSet}, fmt};
use fpline_claim::{
    AdmittedLegalVersion, ClaimError, Existence, FilingDecisionScope, GuardedOutput,
    Label, LegalFact, LegalFactId, LegalHistory, LegalIntervalSelection, LegalView,
    LegalWitness, Projected, RecordArchive, RecordDisclosure, RecordError,
    RightsManifest, ScopeId, SourceRestrictions, SourceSha256, ViewContext, guard,
};
use fpline_core::{Digest, hash::hash};
use fpline_envelope::JsonValue;
use fpline_ledger::{Anchor, ContextId, ContextRef, DeltaRecord, HeadWitness, LedgerError, LedgerStore};
use fpline_object::{CasError, CasStore};
use fpline_runtime::storage::DurabilityClass;
use fpline_time::{AvailabilityTime, Instant, SupportedTime, TimeEvidence, TimeInterval};
use fpline_units::Registry;
use crate::harvest_store::{
    CaptureError, CapturedBytes, RetainedSourceInput, VerifiedSourceInput,
    guard_source_inputs, project_source_inputs, retain_source_input, source_input_checked_at,
};
use crate::session::AuthError;

const EVENT_KIND: &str = "legal.admitted";
const FACT_KIND: &str = "legal.admitted.fact-archive";
const MAX_EVENTS: usize = 4096;
const MAX_SOURCE_INPUTS: usize = 256;
const MAX_REFS: usize = 32_768;
const MAX_ARCHIVE_BYTES: u64 = 16 * 1024 * 1024;

/// Exact original captures and a separate source-owner status/availability
/// witness. `fact` is an already constituted issuer act, never a copied number.
/// Source pins cover every `sources` entry; the separate witness is bound by
/// the issuer-act receipt and need not also be a numerical provenance leaf.
/// Its complete restrictions must nevertheless already be in the fact archive.
pub struct LegalWrite<'a> {
    pub key: &'a str,
    pub fact: &'a LegalFact,
    pub sources: Vec<&'a CapturedBytes>,
    pub evidence: &'a CapturedBytes,
    pub available_to_decider: AvailabilityTime,
}

/// Authority sequences come from this retained anchor, never from the caller.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LegalRead {
    pub anchor: String,
    pub decided_at: Instant,
    pub instrument: ScopeId,
    pub effective: TimeInterval,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LegalAdmissionReceipt {
    pub fact: LegalFactId,
    pub committed: ContextRef,
    pub record_time: TimeEvidence,
    pub input_digest: Digest,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LegalCommit {
    pub receipt: LegalAdmissionReceipt,
    pub already_prepared: bool,
    pub anchor: String,
}

/// Original captured-byte coordinates for one consumed legal record. These
/// become visible only after the complete selection passes current disclosure.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LegalSourceEvidence {
    pub fact: LegalFactId,
    pub source_sha256: SourceSha256,
    pub cas_root: Digest,
    pub content_digest: Digest,
    pub committed: ContextRef,
    pub endpoint: String,
    pub source_key: String,
    pub retrieved_at: Instant,
    pub authority_witness: bool,
    pub refs: Vec<ContextRef>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct LegalSelectionMaterial {
    pub sources: Vec<RetainedSourceInput>,
    pub evidence: RetainedSourceInput,
    pub committed: ContextRef,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StoredLegalSelection {
    pub selection: LegalIntervalSelection,
    pub evidence_refs: Vec<ContextRef>,
    pub sources: Vec<LegalSourceEvidence>,
    /// Includes influential predecessors and nonwinning eligible records.
    pub restrictions: SourceRestrictions,
    pub(crate) material: BTreeMap<LegalFactId, LegalSelectionMaterial>,
}

#[derive(Debug)]
pub enum LegalStoreError {
    Authorization(AuthError), Claim(ClaimError), Record(RecordError),
    Capture(CaptureError), Ledger(LedgerError), Cas(CasError),
    Invalid(&'static str), Integrity(&'static str), Conflict(&'static str),
    Clock(String), Publication(String),
}
impl LegalStoreError {
    pub fn refusal_code(&self) -> Option<u16> {
        match self {
            Self::Record(error) => error.refusal_code(),
            Self::Claim(ClaimError::Refused(error)) => Some(error.code.number()),
            Self::Capture(CaptureError::AvailabilityLookahead) => Some(208),
            Self::Conflict(_) => Some(560),
            _ => None,
        }
    }
}
impl fmt::Display for LegalStoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Authorization(e) => e.fmt(f), Self::Claim(e) => e.fmt(f),
            Self::Record(e) => e.fmt(f), Self::Capture(e) => e.fmt(f),
            Self::Ledger(e) => e.fmt(f), Self::Cas(e) => e.fmt(f),
            Self::Invalid(s) | Self::Integrity(s) | Self::Conflict(s) => f.write_str(s),
            Self::Clock(s) => write!(f, "legal record clock: {s}"),
            Self::Publication(s) => write!(f, "legal record committed; anchor needs reconciliation: {s}"),
        }
    }
}
impl std::error::Error for LegalStoreError {}
macro_rules! from_error {
    ($source:ty, $variant:ident) => {
        impl From<$source> for LegalStoreError { fn from(e: $source) -> Self { Self::$variant(e) } }
    };
}
from_error!(AuthError, Authorization);
from_error!(ClaimError, Claim);
from_error!(RecordError, Record);
from_error!(CaptureError, Capture);
from_error!(LedgerError, Ledger);
from_error!(CasError, Cas);

#[derive(Clone)]
struct Event {
    scope: FilingDecisionScope,
    key: String,
    fact: LegalFactId,
    fact_root: Digest,
    disclosure: RecordDisclosure,
    instrument: ScopeId,
    previous: Option<LegalFactId>,
    act_time: SupportedTime,
    publication_time: AvailabilityTime,
    available_to_decider: AvailabilityTime,
    sources: Vec<RetainedSourceInput>,
    evidence: RetainedSourceInput,
    source_refs: Vec<ContextRef>,
    refs: Vec<ContextRef>,
}
impl Event {
    fn input_digest(&self) -> Result<Digest, LegalStoreError> { Ok(hash(&codec::intent(self)?)) }
    fn inputs(&self) -> Vec<&RetainedSourceInput> {
        self.sources.iter().chain(std::iter::once(&self.evidence)).collect()
    }
    fn version(&self, fact: LegalFact, committed: ContextRef) -> AdmittedLegalVersion {
        AdmittedLegalVersion { fact, admitted_sequence: committed.seq, ordinal: 0,
            available_to_decider: self.available_to_decider,
            witness: LegalWitness { digest: committed.digest, invalidated_at_sequence: None } }
    }
}
struct RetainedFact {
    fact: LegalFact,
    event: Event,
    committed: ContextRef,
    sources: Vec<LegalSourceEvidence>,
}
struct State {
    facts: BTreeMap<LegalFactId, RetainedFact>,
    receipts: BTreeMap<String, LegalAdmissionReceipt>,
}
enum Prepared {
    Replay(LegalAdmissionReceipt),
    Fresh { event: Event, archive: RecordArchive, expected_head: ContextRef },
}

fn shown<T>(value: Projected<Result<T, RecordError>>) -> Result<Option<T>, LegalStoreError> {
    match value { Projected::Visible(value) => value.map(Some).map_err(Into::into), _ => Ok(None) }
}
fn permitted(event: &Event, context: &ViewContext<'_>) -> bool {
    let header = &event.disclosure;
    matches!(guard(Some(GuardedOutput { world: &header.world, label: &header.label,
        rights: &header.rights, existence: &header.existence, digest: header.digest }),
        context, || ()), Ok(Projected::Visible(())))
}
fn permitted_archive(event: &Event, context: &ViewContext<'_>) -> bool {
    let mut usage = context.usage.clone();
    usage.form = fpline_claim::DisclosureForm::Artifact;
    for source in event.disclosure.rights.sources() {
        usage.sources.entry(*source).or_default().byte_objects.insert(event.fact.digest());
    }
    permitted(event, &ViewContext { usage: &usage, ..*context })
}
fn guard_inputs(ledger: &LedgerStore, inputs: &[&RetainedSourceInput], context: &ViewContext<'_>)
    -> Result<Projected<()>, LegalStoreError> {
    if inputs.is_empty() || inputs.len() > MAX_SOURCE_INPUTS + 1 { return Ok(Projected::NotFound); }
    for group in inputs.chunks(16) {
        if !matches!(guard_source_inputs(ledger, group, context)?, Projected::Visible(())) {
            return Ok(Projected::NotFound);
        }
    }
    Ok(Projected::Visible(()))
}
fn verify_inputs(ledger: &LedgerStore, cas: &CasStore, inputs: &[&RetainedSourceInput], context: &ViewContext<'_>)
    -> Result<Projected<Vec<VerifiedSourceInput>>, LegalStoreError> {
    // Long immutable revision chains retain all original source leaves. Guard
    // every bounded group before opening any one group's raw or policy CAS.
    if !matches!(guard_inputs(ledger, inputs, context)?, Projected::Visible(())) {
        return Ok(Projected::NotFound);
    }
    let mut result = Vec::with_capacity(inputs.len());
    for group in inputs.chunks(16) {
        let Projected::Visible(verified) = project_source_inputs(ledger, cas, group, context)?
            else { return Ok(Projected::NotFound); };
        result.extend(verified);
    }
    Ok(Projected::Visible(result))
}
fn verify_reference(ledger: &LedgerStore, reference: ContextRef) -> Result<(), LegalStoreError> {
    let batches = ledger.batches_for(reference.context);
    let index = batches.binary_search_by_key(&reference.seq, |batch| batch.seq)
        .map_err(|_| LegalStoreError::Integrity("legal dependency is not retained"))?;
    if batches[index].digest() != reference.digest {
        return Err(LegalStoreError::Integrity("legal dependency digest differs from its authority"));
    }
    Ok(())
}
fn required_refs(event: &Event, state: &State) -> Result<Vec<ContextRef>, LegalStoreError> {
    let mut refs: BTreeSet<_> = event.source_refs.iter().copied().collect();
    if let Some(id) = event.previous {
        let previous = state.facts.get(&id)
            .ok_or(LegalStoreError::Invalid("legal predecessor is not admitted in this scope"))?;
        if previous.event.instrument != event.instrument {
            return Err(LegalStoreError::Invalid("legal predecessor belongs to another instrument"));
        }
        refs.insert(previous.committed);
    }
    Ok(refs.into_iter().collect())
}
fn validate_bindings(event: &Event, view: &LegalView) -> Result<(), LegalStoreError> {
    if view.id() != event.fact || view.world() != &event.scope.world
        || view.instrument().identity != event.instrument
        || view.act().time() != event.act_time || view.time().publication_time() != event.publication_time
        || view.act().admitted().receipt != event.evidence.raw.content_digest {
        return Err(LegalStoreError::Integrity("legal record differs from its retained issuer-act evidence"));
    }
    let pins = &view.provenance().sources;
    let supplied: BTreeSet<_> = event.inputs().into_iter().map(|input| input.raw.source_sha256).collect();
    if event.sources.iter().any(|input| !pins.contains(&input.raw.source_sha256))
        || pins.iter().any(|pin| !supplied.contains(pin)) {
        return Err(LegalStoreError::Invalid("every legal provenance source requires its exact governed capture"));
    }
    for input in event.inputs() {
        if input.world != event.scope.world
            || !event.disclosure.label.contains_all(&input.restrictions.label)
            || input.restrictions.rights.sources().iter().any(|right| !event.disclosure.rights.sources().contains(right)) {
            return Err(LegalStoreError::Invalid("legal archive omits a captured source or status witness restriction"));
        }
    }
    Ok(())
}
fn source_evidence(event: &Event, verified: Vec<VerifiedSourceInput>) -> Result<Vec<LegalSourceEvidence>, LegalStoreError> {
    if verified.len() != event.sources.len() + 1 {
        return Err(LegalStoreError::Integrity("legal capture verification omitted an input"));
    }
    let mut refs = BTreeSet::new();
    let mut sources = Vec::new();
    for (index, (input, verified)) in event.inputs().into_iter().zip(verified).enumerate() {
        refs.extend(verified.refs.iter().copied());
        sources.push(LegalSourceEvidence { fact: event.fact, source_sha256: input.raw.source_sha256,
            cas_root: input.raw.cas_root, content_digest: input.raw.content_digest,
            committed: input.committed, endpoint: verified.metadata.endpoint,
            source_key: verified.source_key, retrieved_at: verified.metadata.retrieved_at,
            authority_witness: index == event.sources.len(), refs: verified.refs });
    }
    if refs.into_iter().collect::<Vec<_>>() != event.source_refs {
        return Err(LegalStoreError::Integrity("legal source dependencies differ from their actual capture receipts"));
    }
    Ok(sources)
}
fn histories(state: &State) -> Result<BTreeMap<ScopeId, LegalHistory>, LegalStoreError> {
    let mut rows: BTreeMap<ScopeId, Vec<_>> = BTreeMap::new();
    for value in state.facts.values() {
        rows.entry(value.event.instrument.clone()).or_default()
            .push(value.event.version(value.fact.clone(), value.committed));
    }
    rows.into_iter().map(|(instrument, versions)|
        Ok((instrument, LegalHistory::from_admitted(versions)?))).collect()
}
fn event_deltas(event: &Event, root: Digest, bytes: Vec<u8>) -> Vec<DeltaRecord> {
    let subject = event.fact.to_string();
    let mut rows = vec![
        DeltaRecord { subject: subject.clone(), kind: EVENT_KIND.into(), lane: "operator".into(),
            cas_root: Some(root), refs: event.refs.clone(), payload: bytes },
        DeltaRecord { subject, kind: FACT_KIND.into(), lane: "operator".into(),
            cas_root: Some(event.fact_root), refs: vec![], payload: event.fact.digest().as_bytes().to_vec() },
    ];
    rows.sort(); rows
}
fn validate_time(ledger: &LedgerStore, event: &Event, time: TimeEvidence) -> Result<(), LegalStoreError> {
    let at = time.observed_at();
    if event.act_time.latest() > at
        || matches!(event.publication_time, AvailabilityTime::Supported(value) if value.latest() > at)
        || matches!(event.available_to_decider, AvailabilityTime::Supported(value) if value.latest() > at) {
        return Err(CaptureError::AvailabilityLookahead.into());
    }
    for input in event.inputs() {
        if source_input_checked_at(input)?.is_some_and(|checked| checked > at) {
            return Err(LegalStoreError::Invalid("legal admission precedes its material permission check"));
        }
    }
    for reference in &event.refs {
        verify_reference(ledger, *reference)?;
        let batches = ledger.batches_for(reference.context);
        let batch = &batches[batches.binary_search_by_key(&reference.seq, |batch| batch.seq)
            .map_err(|_| LegalStoreError::Integrity("legal dependency disappeared before commit"))?];
        if batch.record_time.supported().latest() > at {
            return Err(LegalStoreError::Invalid("legal admission precedes a captured input or predecessor"));
        }
    }
    Ok(())
}
