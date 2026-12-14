//! Durable Gym period observations for Prover E0/E1 reconciliation.
//!
//! An authenticated source owner admits original governed capture bytes. The
//! whole-period support is never recast as a daily meter vintage. Reads resolve
//! retained CELL-MEAS/CELL-SRC cuts, recheck current disclosure, and reparse the
//! original source before constructing the pure kernel's admitted handoff.
//! These observations and estimates are synthetic and do not qualify a gate,
//! identify a physical cause, post an allocation, or change a tracker balance.
mod codec;
mod document;
mod service;
mod source;
pub use source::{CapturedProverPeriod, ProverSourceCapture};

use std::{collections::{BTreeMap, BTreeSet}, fmt, io::Read};
use fpline_claim::{ClaimError, DisclosureForm, Existence, FilingDecisionScope,
    GuardedOutput, Projected, QueryCut, ScopeId, SourceSha256, ViewContext, guard};
use fpline_core::{Digest, hash::hash};
use fpline_ledger::{Anchor, ContextId, ContextRef, DeltaRecord, HeadWitness, LedgerError, LedgerStore};
use fpline_object::{CasError, CasStore};
use fpline_prover::reconciliation::{EvidenceLevel, Reconciliation, ReconciliationError, ReconciliationPurpose};
use fpline_runtime::storage::DurabilityClass;
use fpline_time::{AvailabilityTime, Instant, SupportedTime, TimeEvidence};
use source::{SyntheticSource, guard_original_source};
use crate::session::AuthError;

pub const PROVER_MEASUREMENT_FIELD: &str = "prover.measurement.period";
const EVENT_KIND: &str = "prover.measurement.admitted";
const MAX_SOURCE_BYTES: usize = 64 * 1024;
const MAX_PERIOD_REVISIONS: usize = 256;
const MAX_SCOPE_RECORDS: usize = 4096;

/// The document supplies its own explicit synthetic world, system, complete
/// month, revision, predecessor SHA, availability, quantities and error model.
/// The service supplies all authority sequences and record coordinates.
pub struct ProverMeasurementWrite<'a> {
    pub key: &'a str,
    pub source: &'a CapturedProverPeriod,
}

/// A selector, never an observation or an admission. `None` selects the latest
/// revision operationally available at this retained whole anchor and time.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProverMeasurementRead {
    pub anchor: String,
    pub decided_at: Instant,
    pub system: ScopeId,
    pub period: String,
    pub vintage: Option<u32>,
    pub level: EvidenceLevel,
    pub purpose: ReconciliationPurpose,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProverMeasurementReceipt {
    pub source_sha256: SourceSha256,
    pub system: ScopeId,
    pub period: String,
    pub vintage: u32,
    pub committed: ContextRef,
    pub record_time: TimeEvidence,
    pub available: AvailabilityTime,
    pub input_digest: Digest,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProverMeasurementCommit {
    pub receipt: ProverMeasurementReceipt,
    pub already_prepared: bool,
    pub anchor: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProverMeasurementView {
    pub receipt: ProverMeasurementReceipt,
    pub reconciliation: Reconciliation,
}

#[derive(Debug)]
pub enum ProverMeasurementError {
    Authorization(AuthError), Claim(ClaimError),
    Reconciliation(ReconciliationError), Ledger(LedgerError), Cas(CasError),
    Invalid(&'static str), Integrity(&'static str), Conflict(&'static str),
    Clock(String), Publication(String),
}
impl fmt::Display for ProverMeasurementError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Authorization(e) => e.fmt(f), Self::Claim(e) => e.fmt(f),
            Self::Reconciliation(e) => e.fmt(f), Self::Ledger(e) => e.fmt(f), Self::Cas(e) => e.fmt(f),
            Self::Invalid(s) | Self::Integrity(s) | Self::Conflict(s) => f.write_str(s),
            Self::Clock(s) => write!(f, "Prover measurement record clock: {s}"),
            Self::Publication(s) => write!(f, "Prover measurement committed; publication needs reconciliation: {s}"),
        }
    }
}
impl std::error::Error for ProverMeasurementError {}
macro_rules! from_error {
    ($source:ty, $variant:ident) => {
        impl From<$source> for ProverMeasurementError { fn from(e: $source) -> Self { Self::$variant(e) } }
    };
}
from_error!(AuthError, Authorization);
from_error!(ClaimError, Claim);
from_error!(ReconciliationError, Reconciliation);
from_error!(LedgerError, Ledger);
from_error!(CasError, Cas);

#[derive(Clone)]
struct Event {
    scope: FilingDecisionScope,
    key: String,
    source: SyntheticSource,
    system: ScopeId,
    period: String,
    vintage: u32,
    predecessor: Option<SourceSha256>,
    declared_available: AvailabilityTime,
    parser: Digest,
    refs: Vec<ContextRef>,
}
impl Event {
    fn input_digest(&self) -> Result<Digest, ProverMeasurementError> { Ok(hash(&codec::encode(self)?)) }
}
struct Retained {
    event: Event,
    document: document::PeriodDocument,
    receipt: ProverMeasurementReceipt,
}

fn permitted(event: &Event, context: &ViewContext<'_>) -> Result<bool, ProverMeasurementError> {
    source_permitted(&event.scope, &event.source, context)
}
fn source_permitted(scope: &FilingDecisionScope, source: &SyntheticSource,
    context: &ViewContext<'_>) -> Result<bool, ProverMeasurementError> {
    let field = ScopeId::parse(PROVER_MEASUREMENT_FIELD)?;
    let restrictions = &source.restrictions;
    if restrictions.rights.sources().iter().any(|source| !context.usage.sources.get(source)
        .is_some_and(|usage| usage.fields.contains(&field))) { return Ok(false); }
    let output = GuardedOutput { world: &scope.world, label: &restrictions.label,
        rights: &restrictions.rights, existence: &Existence::ContentOnly, digest: source.content_digest };
    let mut usage = context.usage.clone(); usage.form = DisclosureForm::FreeText;
    let text_context = ViewContext { viewer: context.viewer, policy: context.policy, usage: &usage };
    Ok(matches!(guard(Some(output.clone()), context, || ()), Ok(Projected::Visible(())))
        && matches!(guard(Some(output), &text_context, || ()), Ok(Projected::Visible(()))))
}

fn verify_source(
    ledger: &LedgerStore, cas: &CasStore, event: &Event, context: &ViewContext<'_>,
) -> Result<Projected<Vec<ContextRef>>, ProverMeasurementError> {
    if event.source.scope != event.scope {
        return Err(ProverMeasurementError::Integrity("period source differs from its same-owner synthetic capture"));
    }
    source::verify(ledger, cas, &event.source, context)
}

fn source_bytes(cas: &CasStore, input: &SyntheticSource) -> Result<Vec<u8>, ProverMeasurementError> {
    let mut reader = cas.open_verified(input.cas_root)?;
    if !(1..=MAX_SOURCE_BYTES as u64).contains(&reader.manifest().total_bytes) {
        return Err(ProverMeasurementError::Invalid("period source exceeds the bounded synthetic document profile"));
    }
    let mut bytes = Vec::with_capacity(reader.manifest().total_bytes as usize);
    reader.read_to_end(&mut bytes).map_err(|_| ProverMeasurementError::Integrity("period source cannot be read"))?;
    Ok(bytes)
}

fn maximum_time(left: SupportedTime, right: SupportedTime) -> Result<SupportedTime, ProverMeasurementError> {
    SupportedTime::new(left.earliest().max(right.earliest()), left.latest().max(right.latest()))
        .map_err(|_| ProverMeasurementError::Integrity("invalid period admission time interval"))
}

fn admission_time(
    ledger: &LedgerStore, event: &Event, record: TimeEvidence,
) -> Result<AvailabilityTime, ProverMeasurementError> {
    let mut boundary = record.supported();
    let mut stack = event.refs.clone();
    let mut visited = BTreeSet::new();
    while let Some(reference) = stack.pop() {
        if !visited.insert(reference) { continue; }
        if visited.len() > MAX_SCOPE_RECORDS * 16 {
            return Err(ProverMeasurementError::Integrity("period causal dependency walk exceeds its bound"));
        }
        let batches = ledger.batches_for(reference.context);
        let index = batches.binary_search_by_key(&reference.seq, |batch| batch.seq)
            .map_err(|_| ProverMeasurementError::Integrity("period causal dependency is not retained"))?;
        let batch = &batches[index];
        if batch.digest() != reference.digest || batch.record_time.observed_at() > record.observed_at() {
            return Err(ProverMeasurementError::Integrity("period record precedes or substitutes a causal source"));
        }
        boundary = maximum_time(boundary, batch.record_time.supported())?;
        stack.extend(batch.deltas.iter().flat_map(|delta| delta.refs.iter().copied()));
    }
    match event.declared_available {
        AvailabilityTime::Unknown => Ok(AvailabilityTime::Unknown),
        AvailabilityTime::Supported(available) =>
            Ok(AvailabilityTime::Supported(maximum_time(boundary, available)?)),
    }
}

fn event_deltas(event: &Event, root: Digest, payload: Vec<u8>) -> Result<Vec<DeltaRecord>, ProverMeasurementError> {
    Ok(vec![DeltaRecord { subject: event.input_digest()?.to_hex(), kind: EVENT_KIND.into(),
        lane: "operator".into(), cas_root: Some(root), refs: event.refs.clone(), payload }])
}

/// Reads first select the physical series and operational knowledge prefix.
/// Current guards for that prefix precede every CAS verification. Later or
/// unrelated sources cannot become integrity or disclosure dependencies.
fn recover(
    ledger: &LedgerStore, cas: &CasStore, scope: &FilingDecisionScope,
    context: &ViewContext<'_>, cap: u64, anchor: Option<&Anchor>, read: Option<&ProverMeasurementRead>,
) -> Result<Projected<Vec<Retained>>, ProverMeasurementError> {
    let mut selected: Vec<(&fpline_ledger::LedgerBatch, &DeltaRecord, Event)> = Vec::new();
    let mut available = BTreeMap::new();
    let mut prefix = 0_u64;
    for batch in ledger.batches_for(ContextId::CellMeas).iter().take_while(|batch| batch.seq <= cap) {
        if prefix.checked_add(1) != Some(batch.seq) {
            return Err(ProverMeasurementError::Integrity("noncontiguous period authority prefix"));
        }
        prefix = batch.seq;
        for delta in batch.deltas.iter().filter(|delta| delta.kind == EVENT_KIND) {
            let Ok(event) = codec::decode(&delta.payload) else { return Ok(Projected::NotFound); };
            if &event.scope != scope { continue; }
            if let Some(read) = read {
                let committed = ContextRef { context: ContextId::CellMeas, seq: batch.seq, digest: batch.digest() };
                if event.system != read.system || event.period != read.period
                    || read.vintage.is_some_and(|vintage| event.vintage > vintage)
                    || !event.declared_available.available_by(read.decided_at)
                    || !crate::filing_store::operationally_available(ledger, committed, read.decided_at, &mut available) {
                    continue;
                }
                // A correction cannot disclose a predecessor whose release is
                // still unknown/future, even if its record clock is earlier.
                if event.vintage > 1 && !selected.iter().any(|(_, _, previous)|
                    previous.system == event.system && previous.period == event.period
                        && previous.vintage.checked_add(1) == Some(event.vintage)
                        && Some(previous.source.source_sha256) == event.predecessor) {
                    continue;
                }
            }
            if selected.len() >= MAX_SCOPE_RECORDS || !permitted(&event, context)?
                || !guard_original_source(ledger, &event.source, context)? {
                return Ok(Projected::NotFound);
            }
            selected.push((batch, delta, event));
        }
    }
    if prefix != cap { return Err(ProverMeasurementError::Integrity("period authority cut is not retained")); }
    let mut records: Vec<Retained> = Vec::new();
    let mut keys = BTreeSet::new();
    let mut latest: BTreeMap<(ScopeId, String), usize> = BTreeMap::new();
    for (batch, delta, event) in selected {
        let Projected::Visible(mut refs) = verify_source(ledger, cas, &event, context)?
            else { return Ok(Projected::NotFound); };
        let series = (event.system.clone(), event.period.clone());
        let previous = latest.get(&series).map(|index| &records[*index]);
        check_revision(&event, previous.map(|record| &record.event))?;
        if let Some(previous) = previous { refs.push(previous.receipt.committed); refs.sort(); refs.dedup(); }
        let root = delta.cas_root.ok_or(ProverMeasurementError::Integrity("period admission has no CAS record"))?;
        if refs != event.refs || cas.verify_object(root)?.total_bytes != delta.payload.len() as u64
            || cas.get_verified(root)?.1 != delta.payload
            || event_deltas(&event, root, delta.payload.clone())? != batch.deltas {
            return Err(ProverMeasurementError::Integrity("period admission differs from its exact source-bound record"));
        }
        if let Some(anchor) = anchor {
            if event.refs.iter().any(|reference| anchor.contexts.get(&reference.context)
                .map_or(0, |head| head.seq) < reference.seq)
                || batch.record_time.observed_at() > anchor.record_time.observed_at() {
                return Err(ProverMeasurementError::Integrity("period admission is outside its whole causal anchor"));
            }
        }
        if event.parser != document::parser_fingerprint() {
            return Err(ProverMeasurementError::Integrity("242 SchemaDrift: retained period parser is unavailable"));
        }
        let document = document::parse(&source_bytes(cas, &event.source)?, event.source.source_sha256)?;
        if !document.matches(&event) {
            return Err(ProverMeasurementError::Integrity("247 ReparseMismatch: retained period support differs"));
        }
        if !keys.insert(event.key.clone()) {
            return Err(ProverMeasurementError::Integrity("reused period admission idempotency key"));
        }
        let receipt = ProverMeasurementReceipt { source_sha256: event.source.source_sha256,
            system: event.system.clone(), period: event.period.clone(), vintage: event.vintage,
            committed: ContextRef { context: ContextId::CellMeas, seq: batch.seq, digest: batch.digest() },
            record_time: batch.record_time, available: admission_time(ledger, &event, batch.record_time)?,
            input_digest: event.input_digest()? };
        latest.insert(series, records.len());
        records.push(Retained { event, document, receipt });
    }
    Ok(Projected::Visible(records))
}

fn check_revision(event: &Event, previous: Option<&Event>) -> Result<(), ProverMeasurementError> {
    if event.vintage as usize > MAX_PERIOD_REVISIONS {
        return Err(ProverMeasurementError::Invalid("period revision bound reached"));
    }
    match previous {
        None if event.vintage == 1 && event.predecessor.is_none() => Ok(()),
        Some(previous) if previous.vintage.checked_add(1) == Some(event.vintage)
            && event.predecessor == Some(previous.source.source_sha256)
            && previous.source.source_sha256 != event.source.source_sha256 => Ok(()),
        _ => Err(ProverMeasurementError::Conflict("141/561 period revision must append after its exact immutable predecessor")),
    }
}

fn commit(
    ledger: &mut LedgerStore, cas: &mut CasStore, event: Event, expected: ContextRef,
    producer: String, stack_lock: Digest, time: TimeEvidence,
) -> Result<ProverMeasurementReceipt, ProverMeasurementError> {
    let available = admission_time(ledger, &event, time)?;
    let payload = codec::encode(&event)?;
    let root = cas.put_bytes(&payload)?.0.root;
    let digest = event.input_digest()?;
    let receipt = ledger.append_batch(ContextId::CellMeas, format!("prover-period-{digest}"),
        producer, "m1-dev", stack_lock, DurabilityClass::Durable, event_deltas(&event, root, payload)?,
        vec![HeadWitness { context: ContextId::CellMeas, subject: "*".into(),
            expected_seq: expected.seq, expected_digest: expected.digest }], Some(time))?;
    Ok(ProverMeasurementReceipt { source_sha256: event.source.source_sha256,
        system: event.system, period: event.period, vintage: event.vintage,
        committed: ContextRef { context: ContextId::CellMeas, seq: receipt.seq, digest: receipt.digest },
        record_time: time, available, input_digest: digest })
}
