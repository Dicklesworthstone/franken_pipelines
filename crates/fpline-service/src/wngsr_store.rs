//! Durable, authenticated WNGSR history over governed source captures.
//!
//! This owner supplies authority coordinates and retained-cut authenticity.
//! The trusted source owner still qualifies the meaning of publication, issuer
//! revision order and delivery evidence. Neither a successful HTTP response,
//! the CSV's civil Eastern clock nor a service clock proves first disclosure.
mod codec;
mod service;
mod forecast;
pub(crate) use forecast::forecast_change_at;

use std::{collections::{BTreeMap, BTreeSet}, fmt, io::Read};
use fpline_claim::{
    ClaimError, DisclosureForm, Existence, FilingAdmission, FilingDecisionScope, GuardedOutput,
    Label, Projected, RightsManifest, ScopeId, SourceRestrictions, SourceSha256, ViewContext, guard,
};
use fpline_core::{Digest, hash::hash};
use fpline_harvest::eia::{
    self, EiaParserVersion, MAX_EIA_BYTES, MAX_WNGSR_CAPTURES, MAX_WNGSR_HISTORY_BYTES,
    WngsrCapture, WngsrChangeSeriesView, WngsrHistory, WngsrHistoryError, WngsrRegion, WngsrReport,
    WngsrSeriesView, WngsrSnapshot, WngsrVintagePolicy,
};
use fpline_ledger::{Anchor, ContextId, ContextRef, DeltaRecord, HeadWitness, LedgerError, LedgerStore};
use fpline_object::{CasError, CasStore};
use fpline_runtime::storage::DurabilityClass;
use fpline_time::{AvailabilityTime, Instant, SupportedTime, TimeEvidence};
use crate::harvest_store::{
    CaptureError, CapturedBytes, RetainedSourceInput, VerifiedSourceInput,
    retain_source_input, project_source_inputs, encode_source_input, decode_source_input,
    source_input_checked_at,
};
use crate::session::AuthError;

const EVENT_KIND: &str = "eia.wngsr.admitted";
const WNGSR_ENDPOINT: &str = "https://ir.eia.gov/ngs/wngsr.csv";

/// Independently interpreted source-owner evidence for these exact report
/// bytes. Witnesses may share one captured object when it genuinely supports
/// each interpretation. Keeping bytes authenticates the reference, not the
/// owner's interpretation or completeness of the public-disclosure record.
pub struct WngsrEvidence<'a> {
    pub publication: AvailabilityTime,
    pub publication_witness: &'a CapturedBytes,
    /// Supported issuer order across releases and corrections, never a fetch
    /// count or an order inferred from parser/record timestamps.
    pub revision: u64,
    pub revision_witness: &'a CapturedBytes,
    pub available_to_decider: AvailabilityTime,
    pub delivery_witness: &'a CapturedBytes,
}

pub struct WngsrWrite<'a> {
    pub key: &'a str,
    /// Opaque original accepted capture, with actual-byte material permission.
    /// A later 304's receipt cannot replace its original capture coordinate.
    pub source: &'a CapturedBytes,
    pub evidence: WngsrEvidence<'a>,
}

/// Operational history only. The service resolves the retained anchor and its
/// CELL-FIL/CELL-SRC heads; callers cannot supply an authority sequence.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WngsrRead {
    pub anchor: String,
    pub decided_at: Instant,
    pub region: WngsrRegion,
    pub policy: WngsrVintagePolicy,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WngsrAdmissionReceipt {
    pub source_sha256: SourceSha256,
    pub snapshot: Digest,
    pub committed: ContextRef,
    pub record_time: TimeEvidence,
    pub input_digest: Digest,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WngsrCommit {
    pub receipt: WngsrAdmissionReceipt,
    pub already_prepared: bool,
    pub anchor: String,
}

#[derive(Debug)]
pub enum WngsrStoreError {
    Authorization(AuthError), Claim(ClaimError), Capture(CaptureError),
    History(WngsrHistoryError), Ledger(LedgerError), Cas(CasError),
    Invalid(&'static str), Integrity(&'static str), Conflict(&'static str),
    ParserUnavailable, Clock(String), Publication(String),
}
impl fmt::Display for WngsrStoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Authorization(e) => e.fmt(f), Self::Claim(e) => e.fmt(f), Self::Capture(e) => e.fmt(f),
            Self::History(e) => e.fmt(f), Self::Ledger(e) => e.fmt(f), Self::Cas(e) => e.fmt(f),
            Self::Invalid(s) | Self::Integrity(s) | Self::Conflict(s) => f.write_str(s),
            Self::ParserUnavailable => f.write_str("242 SchemaDrift: retained WNGSR parser implementation is unavailable"),
            Self::Clock(s) => write!(f, "WNGSR record clock: {s}"),
            Self::Publication(s) => write!(f, "WNGSR committed; publication needs reconciliation: {s}"),
        }
    }
}
impl std::error::Error for WngsrStoreError {}
macro_rules! from_error {
    ($source:ty, $variant:ident) => {
        impl From<$source> for WngsrStoreError { fn from(e: $source) -> Self { Self::$variant(e) } }
    };
}
from_error!(AuthError, Authorization);
from_error!(ClaimError, Claim);
from_error!(CaptureError, Capture);
from_error!(WngsrHistoryError, History);
from_error!(LedgerError, Ledger);
from_error!(CasError, Cas);

#[derive(Clone)]
struct Event {
    scope: FilingDecisionScope,
    key: String,
    // Stable positions: exact report, publication proof, issuer-order proof,
    // original-decider delivery proof. All four inherit current restrictions.
    inputs: [RetainedSourceInput; 4],
    publication: AvailabilityTime,
    revision: u64,
    available_to_decider: AvailabilityTime,
    retrieved_at: Instant,
    source_bytes: u64,
    parser: Digest,
    snapshot: Digest,
    refs: Vec<ContextRef>,
}
impl Event {
    fn input_digest(&self) -> Result<Digest, WngsrStoreError> { Ok(hash(&codec::intent(self)?)) }
    fn restrictions(&self) -> Result<SourceRestrictions, WngsrStoreError> {
        let mut joined = SourceRestrictions { label: Label::public(), rights: RightsManifest::new([])? };
        for input in &self.inputs {
            joined.label = joined.label.join(&input.restrictions.label)?;
            joined.rights = joined.rights.join(&input.restrictions.rights)?;
        }
        Ok(joined)
    }
}
struct State {
    snapshots: Vec<WngsrSnapshot>,
    receipts: BTreeMap<String, WngsrAdmissionReceipt>,
    parsers: BTreeMap<String, EiaParserVersion>,
    inputs: BTreeMap<Digest, [RetainedSourceInput; 4]>,
    raw_bytes: usize,
    rights: usize,
}
enum Prepared {
    Replay(WngsrAdmissionReceipt),
    Fresh { event: Event, bytes: Vec<u8>, expected_head: ContextRef },
}

fn permitted(event: &Event, context: &ViewContext<'_>) -> Result<bool, WngsrStoreError> {
    let restrictions = event.restrictions()?;
    let field = ScopeId::parse(eia::WNGSR_SERIES_FIELD)?;
    if restrictions.rights.sources().iter().any(|source| !context.usage.sources.get(source)
        .is_some_and(|usage| usage.fields.contains(&field))) { return Ok(false); }
    let output = GuardedOutput { world: &event.scope.world,
        label: &restrictions.label, rights: &restrictions.rights,
        existence: &Existence::ContentOnly, digest: event.input_digest()?,
    };
    let mut usage = context.usage.clone(); usage.form = DisclosureForm::FreeText;
    let text_context = ViewContext { viewer: context.viewer, policy: context.policy, usage: &usage };
    Ok(matches!(guard(Some(output.clone()), &text_context, || ()), Ok(Projected::Visible(())))
        && matches!(guard(Some(output), context, || ()), Ok(Projected::Visible(()))))
}

fn verified_inputs(
    ledger: &LedgerStore, cas: &CasStore, event: &Event, context: &ViewContext<'_>,
) -> Result<Projected<Vec<ContextRef>>, WngsrStoreError> {
    let Projected::Visible(verified) = project_source_inputs(
        ledger, cas, &event.inputs.iter().collect::<Vec<_>>(), context,
    )? else { return Ok(Projected::NotFound); };
    if event.inputs.iter().any(|input| input.world != event.scope.world) {
        return Err(WngsrStoreError::Integrity("WNGSR witness belongs to another world"));
    }
    let primary = &verified[0];
    if primary.source_key != "eia.bulk" || primary.metadata.endpoint != WNGSR_ENDPOINT {
        return Err(WngsrStoreError::Invalid("WNGSR admission requires the exact eia.bulk weekly-storage endpoint"));
    }
    if primary.metadata.retrieved_at != event.retrieved_at || primary.metadata.size != event.source_bytes
        || !(1..=MAX_EIA_BYTES as u64).contains(&event.source_bytes) {
        return Err(WngsrStoreError::Integrity("WNGSR source metadata differs from its bounded original capture"));
    }
    let refs = verified.into_iter().flat_map(|input: VerifiedSourceInput| input.refs)
        .collect::<BTreeSet<_>>().into_iter().collect();
    Ok(Projected::Visible(refs))
}

fn source_bytes(cas: &CasStore, input: &RetainedSourceInput) -> Result<Vec<u8>, WngsrStoreError> {
    let mut reader = cas.open_verified(input.raw.cas_root)?;
    if !(1..=MAX_EIA_BYTES as u64).contains(&reader.manifest().total_bytes) {
        return Err(WngsrStoreError::Invalid("WNGSR source exceeds its bounded parser profile"));
    }
    let mut bytes = Vec::with_capacity(reader.manifest().total_bytes as usize);
    reader.read_to_end(&mut bytes).map_err(|_| WngsrStoreError::Integrity("WNGSR source cannot be read"))?;
    Ok(bytes)
}

/// Composite operational availability includes the consumer record and every
/// retained causal source/policy dependency, including clock uncertainty. This
/// never fills an unknown owner-supplied delivery or publication coordinate.
fn admission_time(
    ledger: &LedgerStore, event: &Event, record: TimeEvidence,
) -> Result<AvailabilityTime, WngsrStoreError> {
    let mut boundary = record.supported();
    let mut stack = event.refs.clone();
    let mut visited = BTreeSet::new();
    while let Some(reference) = stack.pop() {
        if !visited.insert(reference) { continue; }
        if visited.len() > MAX_WNGSR_CAPTURES * 16 {
            return Err(WngsrStoreError::Integrity("WNGSR causal time walk exceeds its bound"));
        }
        let batches = ledger.batches_for(reference.context);
        let index = batches.binary_search_by_key(&reference.seq, |batch| batch.seq)
            .map_err(|_| WngsrStoreError::Integrity("WNGSR causal dependency is not retained"))?;
        let batch = &batches[index];
        if batch.digest() != reference.digest || batch.record_time.observed_at() > record.observed_at() {
            return Err(WngsrStoreError::Integrity("WNGSR record precedes or substitutes a causal dependency"));
        }
        boundary = maximum_time(boundary, batch.record_time.supported())?;
        stack.extend(batch.deltas.iter().flat_map(|delta| delta.refs.iter().copied()));
    }
    for input in &event.inputs {
        if source_input_checked_at(input)?.is_some_and(|checked| checked > record.observed_at()) {
            return Err(WngsrStoreError::Integrity("WNGSR record precedes its exact material permission check"));
        }
    }
    match event.available_to_decider {
        AvailabilityTime::Unknown => Ok(AvailabilityTime::Unknown),
        AvailabilityTime::Supported(delivered) => Ok(AvailabilityTime::Supported(maximum_time(boundary, delivered)?)),
    }
}
fn maximum_time(left: SupportedTime, right: SupportedTime) -> Result<SupportedTime, WngsrStoreError> {
    SupportedTime::new(left.earliest().max(right.earliest()), left.latest().max(right.latest()))
        .map_err(|_| WngsrStoreError::Integrity("invalid composite WNGSR admission interval"))
}
fn snapshot(
    ledger: &LedgerStore, event: &Event, seq: u64, record: TimeEvidence, bytes: &[u8],
) -> Result<WngsrSnapshot, WngsrStoreError> {
    let parser = EiaParserVersion::from_fingerprint(event.parser)
        .ok_or(WngsrStoreError::ParserUnavailable)?;
    Ok(WngsrSnapshot::parse_with_parser(bytes, WngsrCapture {
        source_sha256: event.inputs[0].raw.source_sha256,
        revision: event.revision, revision_source: event.inputs[2].raw.source_sha256,
        publication: event.publication, publication_source: event.inputs[1].raw.source_sha256,
        retrieved_at: event.retrieved_at, scope: event.scope.clone(),
        admission: FilingAdmission { sequence: seq, ordinal: 0,
            available_to_decider: admission_time(ledger, event, record)?,
            witness: event.inputs[3].raw.content_digest, restrictions: event.restrictions()? },
    }, parser)?)
}
fn bounded_append(state: &mut State, event: &Event) -> Result<(), WngsrStoreError> {
    let bytes = usize::try_from(event.source_bytes).map_err(|_| WngsrStoreError::Invalid("WNGSR size overflow"))?;
    let raw_bytes = state.raw_bytes.checked_add(bytes).ok_or(WngsrStoreError::Invalid("WNGSR history size overflow"))?;
    let rights = state.rights.checked_add(event.restrictions()?.rights.sources().len())
        .ok_or(WngsrStoreError::Invalid("WNGSR rights size overflow"))?;
    if state.receipts.len() >= MAX_WNGSR_CAPTURES || raw_bytes > MAX_WNGSR_HISTORY_BYTES
        || rights > fpline_claim::MAX_RECORD_ITEMS {
        return Err(WngsrStoreError::Invalid("WNGSR retained history admission bound reached"));
    }
    state.raw_bytes = raw_bytes; state.rights = rights; Ok(())
}

fn recover(
    ledger: &LedgerStore, cas: &CasStore, scope: &FilingDecisionScope,
    context: &ViewContext<'_>, cap: u64, anchor: Option<&Anchor>, operational_at: Option<Instant>,
) -> Result<Projected<State>, WngsrStoreError> {
    let mut state = State { snapshots: vec![], receipts: BTreeMap::new(),
        parsers: BTreeMap::new(), inputs: BTreeMap::new(), raw_bytes: 0, rights: 0 };
    let mut prefix = 0_u64;
    let mut ready = BTreeMap::new();
    for batch in ledger.batches_for(ContextId::CellFil).iter().take_while(|batch| batch.seq <= cap) {
        if prefix.checked_add(1) != Some(batch.seq) { return Err(WngsrStoreError::Integrity("noncontiguous WNGSR authority prefix")); }
        prefix = batch.seq;
        let committed = ContextRef { context: ContextId::CellFil, seq: batch.seq, digest: batch.digest() };
        if operational_at.is_some_and(|at| !crate::filing_store::operationally_available(ledger, committed, at, &mut ready)) {
            continue;
        }
        let rows: Vec<_> = batch.deltas.iter().filter(|delta| delta.kind == EVENT_KIND).collect();
        if rows.is_empty() { continue; }
        if rows.len() != 1 { return Ok(Projected::NotFound); }
        let delta = rows[0];
        let Ok(event) = codec::decode(&delta.payload) else { return Ok(Projected::NotFound); };
        if &event.scope != scope { continue; }
        if operational_at.is_some_and(|at| !event.publication.available_by(at)
            || !event.available_to_decider.available_by(at) || event.retrieved_at > at) { continue; }
        if !permitted(&event, context)? { return Ok(Projected::NotFound); }
        let Projected::Visible(refs) = verified_inputs(ledger, cas, &event, context)?
            else { return Ok(Projected::NotFound); };
        let root = delta.cas_root.ok_or(WngsrStoreError::Integrity("WNGSR admission has no retained CAS record"))?;
        // Metadata is bounded independently of the root an invalid authority
        // row may name; verify its exact length before allocating its bytes.
        if cas.verify_object(root)?.total_bytes != delta.payload.len() as u64
            || cas.get_verified(root)?.1 != delta.payload
            || event_deltas(&event, root, delta.payload.clone())? != batch.deltas {
            return Err(WngsrStoreError::Integrity("WNGSR admission differs from its exact committed CAS record"));
        }
        if refs != event.refs { return Err(WngsrStoreError::Integrity("WNGSR admission lost its source or material-policy dependencies")); }
        if let Some(anchor) = anchor {
            if event.refs.iter().any(|reference| anchor.contexts.get(&reference.context)
                .map_or(0, |head| head.seq) < reference.seq)
                || batch.record_time.observed_at() > anchor.record_time.observed_at() {
                return Err(WngsrStoreError::Integrity("WNGSR admission is outside its served causal anchor"));
            }
        }
        let parser = EiaParserVersion::from_fingerprint(event.parser)
            .ok_or(WngsrStoreError::ParserUnavailable)?;
        bounded_append(&mut state, &event)?;
        let parsed = snapshot(ledger, &event, batch.seq, batch.record_time, &source_bytes(cas, &event.inputs[0])?)?;
        if parsed.fingerprint() != event.snapshot { return Err(WngsrStoreError::Integrity("247 ReparseMismatch: retained WNGSR snapshot differs")); }
        let receipt = WngsrAdmissionReceipt { source_sha256: event.inputs[0].raw.source_sha256,
            snapshot: event.snapshot, committed, record_time: batch.record_time, input_digest: event.input_digest()? };
        if state.receipts.insert(event.key.clone(), receipt).is_some() {
            return Err(WngsrStoreError::Integrity("reused WNGSR admission idempotency key"));
        }
        state.parsers.insert(event.key.clone(), parser);
        state.inputs.insert(parsed.fingerprint(), event.inputs.clone());
        state.snapshots.push(parsed);
    }
    if prefix != cap { return Err(WngsrStoreError::Integrity("WNGSR authority cut is not retained")); }
    Ok(Projected::Visible(state))
}

fn prepare(
    ledger: &LedgerStore, cas: &CasStore, scope: &FilingDecisionScope,
    write: &WngsrWrite<'_>, parser: EiaParserVersion, context: &ViewContext<'_>,
) -> Result<Projected<Prepared>, WngsrStoreError> {
    if write.key.is_empty() || write.key.len() > 1024 || write.evidence.revision == 0 {
        return Err(WngsrStoreError::Invalid("WNGSR admission requires a bounded key and explicit positive issuer order"));
    }
    let mut event = Event { scope: scope.clone(), key: write.key.into(),
        inputs: [retain_source_input(write.source)?, retain_source_input(write.evidence.publication_witness)?,
            retain_source_input(write.evidence.revision_witness)?, retain_source_input(write.evidence.delivery_witness)?],
        publication: write.evidence.publication, revision: write.evidence.revision,
        available_to_decider: write.evidence.available_to_decider, retrieved_at: write.source.metadata().retrieved_at,
        source_bytes: write.source.metadata().size, parser: parser.fingerprint(),
        snapshot: Digest::from_bytes([0; 32]), refs: vec![] };
    if !permitted(&event, context)? { return Ok(Projected::NotFound); }
    let Projected::Visible(refs) = verified_inputs(ledger, cas, &event, context)?
        else { return Ok(Projected::NotFound); };
    event.refs = refs;
    let head = ledger.head(ContextId::CellFil);
    let Projected::Visible(mut state) = recover(ledger, cas, scope, context, head.seq, None, None)?
        else { return Ok(Projected::NotFound); };
    if let Some(receipt) = state.receipts.get(write.key) {
        // A retry keeps the original recorded parser and exact intent. A new
        // binary's default cannot manufacture a conflict or rewrite old pins.
        // recover has already rerun that implementation over its original CAS
        // bytes and compared the complete snapshot before exposing the receipt.
        event.parser = state.parsers.get(write.key)
            .ok_or(WngsrStoreError::Integrity("WNGSR replay lost its retained parser"))?.fingerprint();
        if receipt.input_digest != event.input_digest()? {
            return Err(WngsrStoreError::Conflict("WNGSR idempotency key names a different source or evidence handoff"));
        }
        return Ok(Projected::Visible(Prepared::Replay(receipt.clone())));
    }
    WngsrReport::parse_with_parser(write.source.bytes(), event.inputs[0].raw.source_sha256, parser)
        .map_err(WngsrHistoryError::from)?;
    bounded_append(&mut state, &event)?;
    head.seq.checked_add(1).ok_or(WngsrStoreError::Invalid("WNGSR authority sequence exhausted"))?;
    // All variable metadata must round-trip before the first durable write.
    codec::decode(&codec::encode(&event)?)?;
    Ok(Projected::Visible(Prepared::Fresh { event, bytes: write.source.bytes().to_vec(),
        expected_head: ContextRef { context: ContextId::CellFil, seq: head.seq, digest: head.digest } }))
}

fn event_deltas(event: &Event, root: Digest, payload: Vec<u8>) -> Result<Vec<DeltaRecord>, WngsrStoreError> {
    Ok(vec![DeltaRecord { subject: event.input_digest()?.to_hex(), kind: EVENT_KIND.into(),
        lane: "operator".into(), cas_root: Some(root), refs: event.refs.clone(), payload }])
}
fn commit(
    ledger: &mut LedgerStore, cas: &mut CasStore, mut event: Event, bytes: &[u8],
    expected_head: ContextRef, producer: String, stack_lock: Digest, time: TimeEvidence,
) -> Result<WngsrAdmissionReceipt, WngsrStoreError> {
    let seq = expected_head.seq.checked_add(1).ok_or(WngsrStoreError::Invalid("WNGSR authority sequence exhausted"))?;
    event.snapshot = snapshot(ledger, &event, seq, time, bytes)?.fingerprint();
    let payload = codec::encode(&event)?;
    let root = cas.put_bytes(&payload)?.0.root;
    let input_digest = event.input_digest()?;
    let receipt = ledger.append_batch(ContextId::CellFil, format!("wngsr-admitted-{input_digest}"),
        producer, "m0-dev", stack_lock, DurabilityClass::Durable, event_deltas(&event, root, payload)?,
        vec![HeadWitness { context: ContextId::CellFil, subject: "*".into(),
            expected_seq: expected_head.seq, expected_digest: expected_head.digest }], Some(time))?;
    Ok(WngsrAdmissionReceipt { source_sha256: event.inputs[0].raw.source_sha256,
        snapshot: event.snapshot, committed: ContextRef { context: ContextId::CellFil, seq: receipt.seq, digest: receipt.digest },
        record_time: time, input_digest })
}

