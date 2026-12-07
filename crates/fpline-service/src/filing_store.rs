//! Durable source-bound FilingFacts (BD-026/035/051/055).
//!
//! This owner boundary connects the real extractor to CELL-FIL and the typed
//! FilingHistory. The source owner separately qualifies the issuer act and the
//! meaning of publication/recipient-delivery evidence. A captured response is
//! only acquisition evidence: neither its receipt nor the record clock supplies
//! a missing publication, availability, collection or legal-effective time.
//! Legacy `filing.fact` operator rows are never promoted into this history.

mod codec;
mod service;
mod read;
pub use read::StoredFilingView;
pub(crate) use read::read_fact;

use std::{collections::{BTreeMap, BTreeSet}, fmt};
use fpline_claim::{
    AdmittedFilingFact, ClaimError, Existence, FilingAdmission, FilingCell,
    FilingDecisionScope, FilingExtraction, FilingFact, FilingFactId, FilingHistory,
    FilingPublicationProof, FilingQueryError, FilingReadMode, FilingRevision,
    FilingVintagePolicy, GuardedOutput, LegalFact, LegalFactId, Projected,
    RecordArchive, RecordDisclosure, RecordError, SourceRestrictions, ViewContext, guard,
};
use fpline_core::{Digest, hash::hash};
use fpline_envelope::JsonValue;
use fpline_filing::admission::AdmittedExtraction;
use fpline_ledger::{Anchor, ContextId, ContextRef, DeltaRecord, HeadWitness, LedgerError, LedgerStore};
use fpline_object::{CasError, CasStore};
use fpline_runtime::storage::DurabilityClass;
use fpline_time::{AvailabilityTime, Instant, SupportedTime, TimeEvidence};
use fpline_units::Registry;

use crate::harvest_store::{CaptureError, RawHandle, project_captured_sources};
use crate::session::AuthError;

const EVENT_KIND: &str = "filing.admitted";
const FACT_KIND: &str = "filing.admitted.fact-archive";
const ACT_KIND: &str = "filing.admitted.act-archive";
const MAX_EVENTS: usize = 100_000;

/// The original successful capture, not a later 304 referring to reused bytes.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RetainedFilingSource {
    pub raw: RawHandle,
    pub committed: ContextRef,
}

/// Explicit source-owner interpretation of retained evidence for one original
/// decider and frozen observation policy. The witness must be real captured
/// bytes in CELL-SRC. Storing it does not independently qualify that reading.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FilingAvailabilityEvidence {
    pub witness: RetainedFilingSource,
    pub available_to_decider: AvailabilityTime,
    /// Independent proof for these exact filing bytes. None keeps historical
    /// public availability unknown; retrieval never fills this field.
    pub public_at: Option<SupportedTime>,
}

/// No caller-supplied amount or timestamp can replace the extractor's fact.
pub struct FilingWrite<'a> {
    pub key: &'a str,
    pub extraction: &'a AdmittedExtraction,
    pub filing_act: &'a LegalFact,
    pub source: RetainedFilingSource,
    pub evidence: FilingAvailabilityEvidence,
    /// An independently admitted issuer amendment for this exact logical cell.
    /// A parser re-extraction uses its own archived predecessor, not this edge.
    pub replaces: Option<FilingFactId>,
}

/// Read coordinates deliberately contain no caller-chosen authority sequence.
/// ServiceNode resolves the retained anchor and constructs QueryCut itself.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FilingRead {
    pub anchor: String,
    pub decided_at: Instant,
    pub cell: FilingCell,
    pub parser: FilingExtraction,
    pub policy: Option<FilingVintagePolicy>,
    pub mode: FilingReadMode,
    pub require_fact: Option<FilingFactId>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FilingAdmissionReceipt {
    pub fact: FilingFactId,
    pub committed: ContextRef,
    pub record_time: TimeEvidence,
    pub input_digest: Digest,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FilingCommit {
    pub receipt: FilingAdmissionReceipt,
    pub already_prepared: bool,
    /// The actual retained whole cut containing this receipt.
    pub anchor: String,
}

#[derive(Debug)]
pub enum FilingStoreError {
    Authorization(AuthError), Claim(ClaimError), Record(RecordError), Query(FilingQueryError),
    Capture(CaptureError), Ledger(LedgerError), Cas(CasError),
    Invalid(&'static str), Integrity(&'static str), Conflict(&'static str),
    Clock(String), Publication(String),
}
impl fmt::Display for FilingStoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Authorization(e) => e.fmt(f), Self::Claim(e) => e.fmt(f),
            Self::Record(e) => e.fmt(f), Self::Query(e) => e.fmt(f), Self::Capture(e) => e.fmt(f),
            Self::Ledger(e) => e.fmt(f), Self::Cas(e) => e.fmt(f),
            Self::Invalid(s) | Self::Integrity(s) | Self::Conflict(s) => f.write_str(s),
            Self::Clock(s) => write!(f, "filing record clock: {s}"),
            Self::Publication(s) => write!(f, "filing committed; publication needs reconciliation: {s}"),
        }
    }
}
impl std::error::Error for FilingStoreError {}
macro_rules! from_error {
    ($source:ty, $variant:ident) => {
        impl From<$source> for FilingStoreError { fn from(e: $source) -> Self { Self::$variant(e) } }
    };
}
from_error!(AuthError, Authorization);
from_error!(ClaimError, Claim);
from_error!(RecordError, Record);
from_error!(FilingQueryError, Query);
from_error!(CaptureError, Capture);
from_error!(LedgerError, Ledger);
from_error!(CasError, Cas);

#[derive(Clone)]
struct Event {
    scope: FilingDecisionScope,
    key: String,
    fact: FilingFactId,
    fact_root: Digest,
    fact_disclosure: RecordDisclosure,
    act: LegalFactId,
    act_root: Digest,
    act_disclosure: RecordDisclosure,
    previous_fact: Option<FilingFactId>,
    previous_act: Option<LegalFactId>,
    replaces: Option<FilingFactId>,
    source: RetainedFilingSource,
    evidence: FilingAvailabilityEvidence,
    restrictions: SourceRestrictions,
    source_refs: Vec<ContextRef>,
    provenance: JsonValue,
    refs: Vec<ContextRef>,
}
impl Event {
    fn input_digest(&self) -> Result<Digest, FilingStoreError> { Ok(hash(&codec::intent(self)?)) }
    fn admission(&self, seq: u64, ordinal: u32) -> FilingAdmission {
        FilingAdmission { sequence: seq, ordinal,
            available_to_decider: self.evidence.available_to_decider,
            witness: self.evidence.witness.raw.content_digest,
            restrictions: self.restrictions.clone() }
    }
    fn public_proof(&self, source: fpline_claim::SourceSha256) -> Option<FilingPublicationProof> {
        self.evidence.public_at.map(|public_at| FilingPublicationProof { public_at,
            source_sha256: source, witness: self.evidence.witness.raw.content_digest,
            restrictions: self.restrictions.clone() })
    }
}

struct State {
    history: FilingHistory,
    facts: BTreeMap<FilingFactId, (FilingFact, ContextRef)>,
    acts: BTreeMap<LegalFactId, (LegalFact, ContextRef)>,
    receipts: BTreeMap<String, FilingAdmissionReceipt>,
}

enum Prepared {
    Replay(FilingAdmissionReceipt),
    Fresh { event: Event, fact: RecordArchive, act: RecordArchive, expected_head: ContextRef },
}

fn shown<T>(value: Projected<Result<T, RecordError>>) -> Result<Option<T>, FilingStoreError> {
    match value { Projected::Visible(value) => value.map(Some).map_err(Into::into), _ => Ok(None) }
}
fn permitted(event: &Event, context: &ViewContext<'_>) -> Result<bool, FilingStoreError> {
    let source = GuardedOutput { world: &event.scope.world,
        label: &event.restrictions.label, rights: &event.restrictions.rights,
        existence: &Existence::ContentOnly, digest: event.input_digest()?,
    };
    let outputs = std::iter::once(source).chain([&event.fact_disclosure,&event.act_disclosure].into_iter().map(|header|
        GuardedOutput { world:&header.world,label:&header.label,rights:&header.rights,existence:&header.existence,digest:header.digest }));
    // Whole-body storage and typed reads inherit every input's restrictions.
    // Decide all disclosure before opening any event/source/archive CAS object.
    Ok(outputs.into_iter().all(|output| matches!(guard(Some(output),context,||()),Ok(Projected::Visible(())))))
}

fn permitted_archives(event: &Event, fact: &RecordArchive, act: &RecordArchive, context: &ViewContext<'_>) -> Result<bool, FilingStoreError> {
    // Capture restrictions are material even if an upstream source-owner
    // handoff omitted them from its record. Typed permission cannot authorize
    // retaining the complete derived bodies under those source grants.
    let mut usage = context.usage.clone();
    usage.form = fpline_claim::DisclosureForm::Artifact;
    for source in event.restrictions.rights.sources() {
        let requested = usage.sources.entry(*source).or_default();
        requested.byte_objects.insert(fact.digest());
        requested.byte_objects.insert(act.digest());
    }
    permitted(event, &ViewContext { viewer: context.viewer, policy: context.policy, usage: &usage })
}

fn source_restrictions(
    ledger: &LedgerStore, cas: &CasStore, scope: &FilingDecisionScope,
    source: &RetainedFilingSource, evidence: &FilingAvailabilityEvidence,
    context: &ViewContext<'_>,
) -> Result<Projected<(SourceRestrictions, Vec<ContextRef>)>, FilingStoreError> {
    let Projected::Visible(mut captured) = project_captured_sources(ledger, cas,
        &[(&source.raw,source.committed),(&evidence.witness.raw,evidence.witness.committed)],context)?
        else { return Ok(Projected::NotFound); };
    let witness = captured.pop().ok_or(FilingStoreError::Integrity("missing verified publication witness"))?;
    let raw = captured.pop().ok_or(FilingStoreError::Integrity("missing verified filing source"))?;
    if raw.world != scope.world || witness.world != scope.world {
        return Err(FilingStoreError::Integrity("filing source witness belongs to another world"));
    }
    let refs = raw.refs.into_iter().chain(witness.refs).collect::<BTreeSet<_>>().into_iter().collect();
    Ok(Projected::Visible((SourceRestrictions { label: raw.label.join(&witness.label)?, rights: raw.rights.join(&witness.rights)? }, refs)))
}

fn recover(
    ledger: &LedgerStore, cas: &CasStore, scope: &FilingDecisionScope,
    registry: &Registry, context: &ViewContext<'_>, cap: u64,
    anchor: Option<&Anchor>, operational_at: Option<Instant>,
) -> Result<Projected<State>, FilingStoreError> {
    let mut state = State { history: FilingHistory::from_admitted(scope.clone(), vec![], vec![], vec![])?,
        facts: BTreeMap::new(), acts: BTreeMap::new(), receipts: BTreeMap::new() };
    let mut prefix = 0_u64;
    let mut versions = Vec::new();
    let mut revisions = Vec::new();
    let mut operational = BTreeMap::new();
    for batch in ledger.batches_for(ContextId::CellFil).iter().take_while(|b| b.seq <= cap) {
        if prefix.checked_add(1) != Some(batch.seq) { return Err(FilingStoreError::Integrity("noncontiguous filing authority prefix")); }
        prefix = batch.seq;
        // A newer retained anchor cannot backdate a later operational admission.
        // HistoricalPublic remains a separately labelled reconstruction.
        if operational_at.is_some_and(|at| !operationally_available(ledger,ContextRef {
            context:ContextId::CellFil,seq:batch.seq,digest:batch.digest(),
        },at,&mut operational)) { continue; }
        let rows: Vec<_> = batch.deltas.iter().filter(|d| d.kind == EVENT_KIND).collect();
        if rows.is_empty() { continue; }
        if rows.len() != 1 { return Ok(Projected::NotFound); }
        let delta = rows[0];
        let Ok(event) = codec::decode(&delta.payload) else { return Ok(Projected::NotFound); };
        if &event.scope != scope { continue; }
        // A source guard runs before dereferencing its raw or archive objects.
        // This conservative history read requires the retained scope's sources;
        // later records outside the requested cut are never examined.
        if !permitted(&event, context)? { return Ok(Projected::NotFound); }
        if event.fact_disclosure.world != scope.world || event.act_disclosure.world != scope.world
            || event.fact_disclosure.digest.to_hex() != event.fact.as_str().trim_start_matches("ff_")
            || event.act_disclosure.digest != event.act.digest() {
            return Err(FilingStoreError::Integrity("filing archive disclosure identity differs from its authority index"));
        }
        let root = delta.cas_root.ok_or(FilingStoreError::Integrity("typed filing event lacks CAS"))?;
        if cas.get_verified(root)?.1 != delta.payload
            || event_deltas(&event, root, delta.payload.clone())? != batch.deltas {
            return Err(FilingStoreError::Integrity("typed filing event differs from its committed CAS bundle"));
        }
        if let Some(anchor) = anchor {
            for reference in &event.refs {
                if anchor.contexts.get(&reference.context).map_or(0, |h| h.seq) < reference.seq {
                    return Err(FilingStoreError::Integrity("filing source reference is outside the served anchor"));
                }
            }
            if batch.record_time.observed_at() > anchor.record_time.observed_at() {
                return Err(FilingStoreError::Integrity("filing record time is after its served anchor"));
            }
        }
        for reference in &event.refs { verify_reference(ledger, *reference)?; }
        let Projected::Visible((restrictions, source_refs)) = source_restrictions(ledger, cas, scope, &event.source, &event.evidence, context)?
            else { return Ok(Projected::NotFound); };
        if restrictions != event.restrictions || source_refs != event.source_refs {
            return Err(FilingStoreError::Integrity("filing source restrictions or dependencies changed in retained admission"));
        }
        let act_bytes = cas.get_verified(event.act_root)?.1;
        let previous_act = event.previous_act.map(|id| state.acts.get(&id).map(|(act, _)| act)
            .ok_or(FilingStoreError::Integrity("missing retained FilingAct predecessor"))).transpose()?;
        let act = LegalFact::restore(event.act, &scope.world, &act_bytes, registry, previous_act)?;
        let fact_bytes = cas.get_verified(event.fact_root)?.1;
        let previous_fact = event.previous_fact.as_ref().map(|id| state.facts.get(id).map(|(fact, _)| fact)
            .ok_or(FilingStoreError::Integrity("missing retained extraction predecessor"))).transpose()?;
        let fact = FilingFact::restore(&event.fact, &scope.world, &fact_bytes, registry, &act, previous_fact)?;
        fact.verify_storage_disclosure(&event.fact_disclosure)?;
        act.verify_storage_disclosure(&event.act_disclosure)?;
        let Some(view) = shown(fact.project(context)?)? else { return Ok(Projected::NotFound); };
        let Some(_) = shown(act.project(context)?)? else { return Ok(Projected::NotFound); };
        if view.source_sha256() != event.source.raw.source_sha256
            || view.filing_act() != event.act || view.supersedes_extraction() != event.previous_fact.as_ref()
            || codec::provenance_binding(&event.provenance)? != (view.source_sha256(), view.extraction().clone()) {
            return Err(FilingStoreError::Integrity("filing archive differs from its extracted source/provenance"));
        }
        let committed = ContextRef { context: ContextId::CellFil, seq: batch.seq, digest: batch.digest() };
        let refs = required_refs(&event, &state)?;
        if refs != event.refs { return Err(FilingStoreError::Integrity("filing causal dependencies differ from its retained predecessors")); }
        let (version, revision) = history_rows(&event, fact.clone(), committed.seq);
        versions.push(version); revisions.extend(revision);
        if state.facts.insert(event.fact.clone(), (fact, committed)).is_some() {
            return Err(FilingStoreError::Integrity("duplicate immutable filing identity"));
        }
        state.acts.entry(event.act).or_insert((act, committed));
        if state.receipts.insert(event.key.clone(), FilingAdmissionReceipt { fact: event.fact.clone(), committed,
            record_time: batch.record_time, input_digest: event.input_digest()? }).is_some() {
            return Err(FilingStoreError::Integrity("reused typed filing idempotency key"));
        }
        if state.receipts.len() > MAX_EVENTS { return Err(FilingStoreError::Integrity("filing history exceeds its bound")); }
    }
    if prefix != cap { return Err(FilingStoreError::Integrity("filing cut is not retained")); }
    state.history = FilingHistory::from_admitted(scope.clone(), versions, revisions, vec![])?;
    Ok(Projected::Visible(state))
}

/// Supported record-time eligibility propagates through every retained causal
/// reference. An apparently earlier successor cannot reveal a predecessor whose
/// own clock straddles the decision. The iterative walk avoids unbounded Rust
/// recursion for long revision chains and memoizes shared source dependencies.
fn operationally_available(
    ledger:&LedgerStore, target:ContextRef, at:Instant, ready:&mut BTreeMap<ContextRef,bool>,
) -> bool {
    let mut stack = vec![(target,false)];
    let mut visiting = BTreeSet::new();
    while let Some((reference,finish)) = stack.pop() {
        if ready.contains_key(&reference) { continue; }
        let batches = ledger.batches_for(reference.context);
        let Some(batch) = batches.binary_search_by_key(&reference.seq,|b| b.seq).ok().map(|index| &batches[index]) else {
            ready.insert(reference,false); continue;
        };
        if batch.digest() != reference.digest || batch.record_time.supported().latest() > at {
            ready.insert(reference,false); visiting.remove(&reference); continue;
        }
        if finish {
            let available = batch.deltas.iter().flat_map(|d| &d.refs).all(|child| ready.get(child) == Some(&true));
            ready.insert(reference,available); visiting.remove(&reference);
        } else if !visiting.insert(reference) || ready.len().saturating_add(visiting.len()) > MAX_EVENTS * 16 {
            ready.insert(reference,false);
        } else {
            stack.push((reference,true));
            for child in batch.deltas.iter().flat_map(|d| &d.refs) {
                if !ready.contains_key(child) { stack.push((*child,false)); }
            }
        }
    }
    ready.get(&target) == Some(&true)
}

fn history_rows(event: &Event, fact: FilingFact, seq: u64) -> (AdmittedFilingFact, Option<FilingRevision>) {
    let version = AdmittedFilingFact { fact, admission: event.admission(seq, 0),
        public_proof: event.public_proof(event.source.raw.source_sha256) };
    let revision = event.replaces.as_ref().map(|predecessor| FilingRevision {
        predecessor: predecessor.clone(), successor: event.fact.clone(),
        source_sha256: event.evidence.witness.raw.source_sha256,
        admission: event.admission(seq, 1),
        public_proof: event.public_proof(event.evidence.witness.raw.source_sha256),
    });
    (version, revision)
}
fn append_history(state: &mut State, event: &Event, fact: FilingFact, act: LegalFact, committed: ContextRef) -> Result<(), FilingStoreError> {
    let (version, revision) = history_rows(event, fact.clone(), committed.seq);
    state.history = state.history.append_admitted(vec![version], revision.into_iter().collect(), vec![])?;
    state.facts.insert(event.fact.clone(), (fact, committed));
    state.acts.entry(event.act).or_insert((act, committed));
    Ok(())
}

fn required_refs(event: &Event, state: &State) -> Result<Vec<ContextRef>, FilingStoreError> {
    let mut refs: BTreeSet<_> = event.source_refs.iter().copied().collect();
    for id in event.previous_fact.iter().chain(event.replaces.iter()) {
        refs.insert(state.facts.get(id).ok_or(FilingStoreError::Invalid("filing predecessor is not admitted in this scope"))?.1);
    }
    if let Some(id) = event.previous_act { refs.insert(state.acts.get(&id).ok_or(FilingStoreError::Invalid("FilingAct predecessor is not admitted in this scope"))?.1); }
    Ok(refs.into_iter().collect())
}
fn verify_reference(ledger: &LedgerStore, reference: ContextRef) -> Result<(), FilingStoreError> {
    let batches = ledger.batches_for(reference.context);
    let index = batches.binary_search_by_key(&reference.seq, |b| b.seq)
        .map_err(|_| FilingStoreError::Integrity("filing reference is not retained"))?;
    if batches[index].digest() != reference.digest { return Err(FilingStoreError::Integrity("filing reference digest mismatch")); }
    Ok(())
}

fn prepare(
    ledger: &LedgerStore, cas: &CasStore, scope: &FilingDecisionScope,
    write: &FilingWrite<'_>, registry: &Registry, context: &ViewContext<'_>,
) -> Result<Projected<Prepared>, FilingStoreError> {
    if write.key.is_empty() || write.key.len() > 1024 { return Err(FilingStoreError::Invalid("bounded nonempty filing idempotency key required")); }
    let Some(view) = shown(write.extraction.fact().project(context)?)? else { return Ok(Projected::NotFound); };
    let Some(fact_archive) = shown(write.extraction.fact().project_archive(context)?)? else { return Ok(Projected::NotFound); };
    let Some(act_archive) = shown(write.filing_act.project_archive(context)?)? else { return Ok(Projected::NotFound); };
    if view.world() != &scope.world || write.filing_act.world() != &scope.world
        || view.filing_act() != write.filing_act.id() || view.source_sha256() != write.source.raw.source_sha256 {
        return Err(FilingStoreError::Invalid("extracted filing, FilingAct and retained source disagree"));
    }
    let Projected::Visible((restrictions, source_refs)) = source_restrictions(ledger, cas, scope, &write.source, &write.evidence, context)?
        else { return Ok(Projected::NotFound); };
    let mut event = Event { scope: scope.clone(), key: write.key.to_owned(), fact: view.id().clone(),
        fact_root: Digest::from_bytes([0; 32]), fact_disclosure:fact_archive.disclosure_for_storage().clone(),
        act: write.filing_act.id(), act_root: Digest::from_bytes([0; 32]), act_disclosure:act_archive.disclosure_for_storage().clone(),
        previous_fact: view.supersedes_extraction().cloned(), previous_act: write.filing_act.supersedes(),
        replaces: write.replaces.clone(), source: write.source.clone(), evidence: write.evidence.clone(),
        restrictions, source_refs, provenance: codec::provenance(write.extraction.provenance_for_storage()), refs: vec![] };
    if codec::provenance_binding(&event.provenance)? != (view.source_sha256(), view.extraction().clone()) {
        return Err(FilingStoreError::Invalid("extraction provenance does not bind the extracted fact"));
    }
    if !permitted(&event, context)? || !permitted_archives(&event, &fact_archive, &act_archive, context)? {
        return Ok(Projected::NotFound);
    }
    let head = ledger.head(ContextId::CellFil);
    let Projected::Visible(mut state) = recover(ledger, cas, scope, registry, context, head.seq, None, None)? else { return Ok(Projected::NotFound); };
    event.refs = required_refs(&event, &state)?;
    if let Some(receipt) = state.receipts.get(write.key) {
        if receipt.input_digest != event.input_digest()? { return Err(FilingStoreError::Conflict("filing idempotency key names a different admitted payload")); }
        return Ok(Projected::Visible(Prepared::Replay(receipt.clone())));
    }
    preflight_fresh_event(&event, state.receipts.len())?;
    let seq = head.seq.checked_add(1).ok_or(FilingStoreError::Invalid("filing sequence exhausted"))?;
    // Re-run restoration before writing: an unrelated FilingAct cannot accompany
    // an opaque extraction, and changed unit definitions cannot silently replay.
    let prior_act = event.previous_act.and_then(|id| state.acts.get(&id).map(|(a, _)| a));
    let act = LegalFact::restore(event.act, &scope.world, act_archive.body(), registry, prior_act)?;
    let prior_fact = event.previous_fact.as_ref().and_then(|id| state.facts.get(id).map(|(f, _)| f));
    let fact = FilingFact::restore(&event.fact, &scope.world, fact_archive.body(), registry, &act, prior_fact)?;
    append_history(&mut state, &event, fact, act, ContextRef { context: ContextId::CellFil, seq, digest: Digest::from_bytes([0; 32]) })?;
    Ok(Projected::Visible(Prepared::Fresh { event, fact: fact_archive, act: act_archive,
        expected_head: ContextRef { context: ContextId::CellFil, seq: head.seq, digest: head.digest } }))
}

fn preflight_fresh_event(event: &Event, retained_count: usize) -> Result<(), FilingStoreError> {
    if retained_count >= MAX_EVENTS { return Err(FilingStoreError::Invalid("filing history admission bound reached")); }
    // A successful append must be recoverable by the bounded canonical decoder.
    // Replacing the two placeholder CAS digests preserves their encoded length;
    // all variable-sized metadata is checked before the first durable write.
    codec::decode(&codec::encode(event)?).map(|_| ())
        .map_err(|_| FilingStoreError::Invalid("filing admission exceeds canonical metadata bounds"))
}

fn event_deltas(event: &Event, root: Digest, payload: Vec<u8>) -> Result<Vec<DeltaRecord>, FilingStoreError> {
    let subject = event.fact.as_str().to_owned();
    let mut rows = vec![DeltaRecord { subject: subject.clone(), kind: EVENT_KIND.into(), lane: "operator".into(),
        cas_root: Some(root), refs: event.refs.clone(), payload }];
    for (kind, root, digest) in [(FACT_KIND, event.fact_root, Digest::parse_hex(event.fact.as_str().trim_start_matches("ff_")).map_err(|_| FilingStoreError::Integrity("invalid filing content identity"))?),
        (ACT_KIND, event.act_root, event.act.digest())] {
        rows.push(DeltaRecord { subject: subject.clone(), kind: kind.into(), lane: "operator".into(),
            cas_root: Some(root), refs: vec![], payload: digest.as_bytes().to_vec() });
    }
    rows.sort(); Ok(rows)
}

fn commit(
    ledger: &mut LedgerStore, cas: &mut CasStore, mut event: Event,
    fact: RecordArchive, act: RecordArchive, expected_head: ContextRef,
    producer: String, stack_lock: Digest, time: TimeEvidence,
) -> Result<FilingAdmissionReceipt, FilingStoreError> {
    // ServiceNode has already observed and checked the record clock. No source
    // timestamp is filled from this observation.
    for reference in &event.refs {
        verify_reference(ledger, *reference)?;
        let batches = ledger.batches_for(reference.context);
        let index = batches.binary_search_by_key(&reference.seq, |b| b.seq)
            .map_err(|_| FilingStoreError::Integrity("filing dependency disappeared before commit"))?;
        if batches[index].record_time.observed_at() > time.observed_at() {
            return Err(FilingStoreError::Invalid("filing record clock precedes its source or predecessor admission"));
        }
    }
    event.fact_root = cas.put_bytes(fact.body())?.0.root;
    event.act_root = cas.put_bytes(act.body())?.0.root;
    let bytes = codec::encode(&event)?;
    let root = cas.put_bytes(&bytes)?.0.root;
    let input_digest = event.input_digest()?;
    let receipt = ledger.append_batch(ContextId::CellFil, format!("filing-admitted-{}", input_digest), producer,
        "m0-dev", stack_lock, DurabilityClass::Durable, event_deltas(&event, root, bytes)?,
        vec![HeadWitness { context: ContextId::CellFil, subject: "*".into(), expected_seq: expected_head.seq,
            expected_digest: expected_head.digest }], Some(time))?;
    Ok(FilingAdmissionReceipt { fact: event.fact, committed: ContextRef { context: ContextId::CellFil,
        seq: receipt.seq, digest: receipt.digest }, record_time: time, input_digest })
}
