//! Source-bound Page 700 calculation and durable internal receipts (BD-074).
//!
//! Mapping roles come from a captured XBRL ConceptMap and the immutable
//! extractor provenance of seven admitted seed facts. Later runs select those
//! cells from the actual filing authority at a retained cut. No request supplies
//! a numeric operand, admission sequence, passing gate or substituted zero.

mod codec;
mod service;

use std::{collections::{BTreeMap, BTreeSet}, fmt};
use fpline_claim::{
    ClaimError, DisclosureForm, DisclosureVenue, Existence, FilingAdmission,
    FilingDecisionScope, FilingFactId, FilingForm, FilingLocator, FilingQuery,
    FilingQueryError, FilingReadMode, FilingSelection, FilingVintagePolicy,
    GuardedOutput, Label, Projected, QueryCut, RecordError, Restriction,
    RightsManifest, ScopeId, SourceRestrictions, ViewContext, guard,
};
use fpline_core::{Digest, WorldId, hash::hash};
use fpline_cos::{CostOfServiceView, CosError, Page700Binding, Page700Line, Page700Rules, Page700RulesSpec};
use fpline_envelope::{JsonValue, json};
use fpline_filing::mapping::{ConceptMap, MappingError, MemberRole, ValueTransform};
use fpline_ledger::{Anchor, ContextId, ContextRef, DeltaRecord, HeadWitness, LedgerError, LedgerStore};
use fpline_object::{CasError, CasStore};
use fpline_runtime::storage::DurabilityClass;
use fpline_time::{AvailabilityTime, Instant, TimeEvidence};
use fpline_units::{Registry, RuntimeId};
use crate::filing_store::{ConsumerFiling, FilingConsumerState, FilingStoreError, filing_consumer_state,
    guard_filing_consumer_scope, operationally_available};
use crate::harvest_store::{CaptureError, CapturedBytes, RetainedSourceInput,
    decode_source_input, encode_source_input, project_source_inputs, retain_source_input,
    source_input_checked_at};
use crate::session::AuthError;

const MAPPING_KIND: &str = "cos.page700.mapping";
const RESULT_KIND: &str = "cos.page700.result";
const ARTIFACT_KIND: &str = "cos.page700.archive";
const MAX_MAPPING_BYTES: u64 = 2 * 1024 * 1024;
const MAX_RECORDS: usize = 4096;
const MAX_REFS: usize = 32_768;

/// The immutable seed supplies the cell, extraction and exact mapping rule.
/// The seed's amount is never copied into a later calculation.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Page700Seed {
    pub line: Page700Line,
    pub fact: FilingFactId,
}

/// Source-owner interpretation of a captured ConceptMap, frozen against actual
/// admitted extraction provenance. Availability is explicit and independent of
/// retrieval and the service record clock. This first profile has no blank-zero
/// rule: a blank remains a retained missing component.
pub struct Page700MappingWrite<'a> {
    pub key: &'a str,
    pub source: &'a CapturedBytes,
    pub anchor: &'a str,
    pub decided_at: Instant,
    pub available_to_decider: AvailabilityTime,
    pub construction: ScopeId,
    pub calendar_year: i32,
    pub reporting_utc_offset_seconds: i32,
    pub seeds: Vec<Page700Seed>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Page700MappingReceipt {
    pub committed: ContextRef,
    pub record_time: TimeEvidence,
    pub input_digest: Digest,
    pub mapping_digest: Digest,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Page700MappingCommit {
    pub receipt: Page700MappingReceipt,
    pub already_prepared: bool,
    pub anchor: String,
}

/// All selections are operational. Historical-public reconstruction cannot be
/// relabelled as an original information set through this calculation path.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Page700CosRequest {
    pub mapping: ContextRef,
    pub anchor: String,
    pub decided_at: Instant,
    pub vintage_policy: Option<FilingVintagePolicy>,
    pub sender: Label,
}

/// An authorized typed view, including the exact body digest that a storage
/// grant must cover before record_page700_cos can retain its complete archive.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Page700CosComputed {
    pub id: String,
    pub archive_digest: Digest,
    pub view: CostOfServiceView,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Page700CosReceipt {
    pub id: String,
    pub committed: ContextRef,
    pub record_time: TimeEvidence,
    pub input_digest: Digest,
    pub archive_digest: Digest,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Page700CosCommit {
    pub receipt: Page700CosReceipt,
    pub already_prepared: bool,
    pub anchor: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Page700CosRecord {
    pub receipt: Page700CosReceipt,
    pub view: CostOfServiceView,
}

#[derive(Debug)]
pub enum CosStoreError {
    Authorization(AuthError), Claim(ClaimError), Record(RecordError), Query(FilingQueryError),
    Calculation(CosError), Filing(FilingStoreError), Mapping(MappingError),
    Capture(CaptureError), Ledger(LedgerError), Cas(CasError),
    Invalid(&'static str), Integrity(&'static str), Conflict(&'static str),
    Clock(String), Publication(String),
}
impl CosStoreError {
    pub fn refusal_code(&self) -> Option<u16> {
        match self {
            Self::Calculation(error) => error.refusal_code(), Self::Query(error) => error.refusal_code(),
            Self::Record(error) => error.refusal_code(), Self::Mapping(error) => Some(error.refusal_code()),
            _ => None,
        }
    }
}
impl fmt::Display for CosStoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Authorization(e) => e.fmt(f), Self::Claim(e) => e.fmt(f), Self::Record(e) => e.fmt(f),
            Self::Query(e) => e.fmt(f), Self::Calculation(e) => e.fmt(f), Self::Filing(e) => e.fmt(f),
            Self::Mapping(e) => e.fmt(f), Self::Capture(e) => e.fmt(f), Self::Ledger(e) => e.fmt(f), Self::Cas(e) => e.fmt(f),
            Self::Invalid(s) | Self::Integrity(s) | Self::Conflict(s) => f.write_str(s),
            Self::Clock(s) => write!(f, "Page 700 record clock: {s}"),
            Self::Publication(s) => write!(f, "Page 700 committed; publication needs reconciliation: {s}"),
        }
    }
}
impl std::error::Error for CosStoreError {}
macro_rules! from_error {
    ($source:ty, $variant:ident) => {
        impl From<$source> for CosStoreError { fn from(error: $source) -> Self { Self::$variant(error) } }
    };
}
from_error!(AuthError, Authorization);
from_error!(ClaimError, Claim);
from_error!(RecordError, Record);
from_error!(FilingQueryError, Query);
from_error!(CosError, Calculation);
from_error!(FilingStoreError, Filing);
from_error!(MappingError, Mapping);
from_error!(CaptureError, Capture);
from_error!(LedgerError, Ledger);
from_error!(CasError, Cas);

#[derive(Clone)]
struct MappingEvent {
    scope: FilingDecisionScope,
    key: String,
    source: RetainedSourceInput,
    anchor: String,
    decided_at: Instant,
    available_to_decider: AvailabilityTime,
    construction: ScopeId,
    calendar_year: i32,
    reporting_utc_offset_seconds: i32,
    seeds: Vec<Page700Seed>,
    restrictions: SourceRestrictions,
    refs: Vec<ContextRef>,
}
impl MappingEvent {
    fn digest(&self) -> Result<Digest, CosStoreError> { Ok(hash(&codec::encode_mapping(self)?)) }
}

#[derive(Clone)]
struct CosEvent {
    scope: FilingDecisionScope,
    key: String,
    request: Page700CosRequest,
    archive_digest: Digest,
    archive_root: Digest,
    restrictions: SourceRestrictions,
    refs: Vec<ContextRef>,
}
impl CosEvent {
    fn id(&self) -> String { format!("cos_{}", self.archive_digest) }
    fn input_digest(&self) -> Result<Digest, CosStoreError> { Ok(hash(&codec::cos_intent(self)?)) }
}

struct PreparedCos {
    view: CostOfServiceView,
    archive: Vec<u8>,
    restrictions: SourceRestrictions,
    refs: Vec<ContextRef>,
}
impl PreparedCos {
    fn digest(&self) -> Digest { hash(&self.archive) }
    fn projected(&self) -> Page700CosComputed {
        let archive_digest = self.digest();
        Page700CosComputed { id: format!("cos_{archive_digest}"), archive_digest, view: self.view.clone() }
    }
}

fn check_key(key: &str) -> Result<(), CosStoreError> {
    if key.is_empty() || key.len() > 1024 || key.chars().any(char::is_control) {
        return Err(CosStoreError::Invalid("bounded nonempty Page 700 idempotency key required"));
    }
    Ok(())
}
fn join(left: &SourceRestrictions, right: &SourceRestrictions) -> Result<SourceRestrictions, CosStoreError> {
    Ok(SourceRestrictions { label: left.label.join(&right.label)?, rights: left.rights.join(&right.rights)? })
}
fn internal(source: &SourceRestrictions, sender: &Label) -> Result<SourceRestrictions, CosStoreError> {
    Ok(SourceRestrictions { label: source.label.join(sender)?.join(&Label::new([Restriction::Internal])?)?,
        rights: source.rights.clone() })
}
fn permitted(world: &WorldId, restrictions: &SourceRestrictions, digest: Digest, context: &ViewContext<'_>) -> bool {
    matches!(guard(Some(GuardedOutput { world, label: &restrictions.label, rights: &restrictions.rights,
        existence: &Existence::ContentOnly, digest }), context, || ()), Ok(Projected::Visible(())))
}
fn archive_permitted(scope: &FilingDecisionScope, prepared: &PreparedCos, context: &ViewContext<'_>) -> bool {
    let mut usage = context.usage.clone();
    usage.form = DisclosureForm::Artifact;
    for source in prepared.restrictions.rights.sources() {
        usage.sources.entry(*source).or_default().byte_objects.insert(prepared.digest());
    }
    permitted(&scope.world, &prepared.restrictions, prepared.digest(),
        &ViewContext { viewer: context.viewer, policy: context.policy, usage: &usage })
}
fn query_cut(anchor: &Anchor, at: Instant) -> Result<QueryCut, CosStoreError> {
    Ok(QueryCut::new(RuntimeId::parse(&anchor.anchor_id)
        .map_err(|_| CosStoreError::Integrity("invalid retained Page 700 anchor"))?,
        anchor.contexts.get(&ContextId::CellFil).map_or(0, |head| head.seq), at)?)
}
fn bounded_refs(refs: impl IntoIterator<Item = ContextRef>) -> Result<Vec<ContextRef>, CosStoreError> {
    let refs = refs.into_iter().collect::<BTreeSet<_>>();
    if refs.len() > MAX_REFS { return Err(CosStoreError::Invalid("Page 700 dependency bound")); }
    Ok(refs.into_iter().collect())
}
fn retained_reference(ledger: &LedgerStore, reference: ContextRef) -> Result<(), CosStoreError> {
    let batches = ledger.batches_for(reference.context);
    let index = batches.binary_search_by_key(&reference.seq, |batch| batch.seq)
        .map_err(|_| CosStoreError::Integrity("Page 700 dependency is not retained"))?;
    if batches[index].digest() != reference.digest {
        return Err(CosStoreError::Integrity("Page 700 dependency differs from its retained authority"));
    }
    Ok(())
}
fn eligible_refs(ledger: &LedgerStore, refs: &[ContextRef], anchor: &Anchor, at: Instant) -> Result<(), CosStoreError> {
    let mut ready = BTreeMap::new();
    for reference in refs {
        retained_reference(ledger, *reference)?;
        if anchor.contexts.get(&reference.context).map_or(0, |head| head.seq) < reference.seq
            || !operationally_available(ledger, *reference, at, &mut ready) {
            return Err(CosError::AvailabilityLookahead.into());
        }
    }
    Ok(())
}

fn read_mapping_bytes(cas: &CasStore, source: &RetainedSourceInput) -> Result<ConceptMap, CosStoreError> {
    let manifest = cas.verify_object(source.raw.cas_root)?;
    if manifest.total_bytes > MAX_MAPPING_BYTES { return Err(CosStoreError::Invalid("captured Page 700 mapping exceeds its bound")); }
    let bytes = cas.get_verified(source.raw.cas_root)?.1;
    let text = std::str::from_utf8(&bytes).map_err(|_| CosStoreError::Invalid("captured Page 700 mapping is not UTF-8"))?;
    Ok(ConceptMap::load(text, *source.raw.source_sha256.as_bytes())?)
}

/// Validate roles using the actual extractor's archived provenance and the
/// actual mapping bytes. A different line cannot keep the original digest and
/// borrow an unrelated monetary cell from the same taxonomy.
fn binding(event: &MappingEvent, map: &ConceptMap, line: Page700Line, record: &ConsumerFiling) -> Result<Page700Binding, CosStoreError> {
    let provenance = &record.provenance;
    let get = |key: &str| provenance.get(key).ok_or(CosStoreError::Integrity("missing retained extraction provenance field"));
    let string = |key: &str| get(key)?.as_str().ok_or(CosStoreError::Integrity("invalid retained extraction provenance field"));
    if string("mapping_sha256")? != event.source.raw.source_sha256.to_hex() {
        return Err(CosError::SchemaDrift.into());
    }
    let rule = map.rule(string("rule")?).ok_or(CosError::SchemaDrift)?;
    let address = rule.address();
    if address.form != FilingForm::Form6 || address.page != "700" || address.line != line.printed_line()
        || rule.transform() != Some(ValueTransform::Decimal) {
        return Err(CosError::SchemaDrift.into());
    }
    let stored = get("address")?;
    if stored.get("form").and_then(JsonValue::as_str) != Some("6")
        || stored.get("page").and_then(JsonValue::as_str) != Some(address.page.as_str())
        || stored.get("line").and_then(JsonValue::as_str) != Some(address.line.as_str())
        || stored.get("column").and_then(JsonValue::as_str) != Some(address.column.as_str())
        || string("mapping_authority")? != rule.authority() {
        return Err(CosError::SchemaDrift.into());
    }
    let role = match rule.role() { MemberRole::Reported => "reported", MemberRole::Member => "member", MemberRole::Total => "total" };
    let attributes = JsonValue::Object(rule.attributes().iter().map(|(key,value)| (key.clone(), JsonValue::string(value))).collect());
    if string("member_role")? != role || get("attributes")? != &attributes { return Err(CosError::SchemaDrift.into()); }
    let date = string("mapping_effective_on")?;
    if date < map.effective_from().to_string().as_str() || date >= map.effective_to().to_string().as_str() {
        return Err(CosError::SchemaDrift.into());
    }
    let convention = get("period_convention")?;
    if convention.as_str() != Some("require_timezone") {
        let minutes = convention.get("minutes_east_of_utc").and_then(|value|
            if let JsonValue::Number(value) = value { value.parse::<i32>().ok() } else { None });
        if minutes.and_then(|minutes| minutes.checked_mul(60)) != Some(event.reporting_utc_offset_seconds) {
            return Err(CosError::Incompatible("mapping reporting UTC offset").into());
        }
    }
    let cell = &record.fact.key().cell;
    let FilingLocator::Xbrl { element, context, .. } = &cell.locator else {
        return Err(CosStoreError::Invalid("this source-bound Page 700 profile requires XBRL ConceptMap provenance"));
    };
    let concept = rule.concept().ok_or(CosError::SchemaDrift)?;
    let coordinate = get("coordinate")?;
    if element.namespace != concept.namespace || element.local_name != concept.local_name
        || coordinate.get("kind").and_then(JsonValue::as_str) != Some("xbrl")
        || coordinate.get("context").and_then(JsonValue::as_str) != Some(context.as_str())
        || coordinate.get("document_sha256").and_then(JsonValue::as_str) != Some(record.fact.source_sha256().to_hex().as_str()) {
        return Err(CosError::SchemaDrift.into());
    }
    Ok(Page700Binding { line, cell: cell.clone(), extraction: record.fact.extraction().clone() })
}

fn bindings(event: &MappingEvent, map: &ConceptMap, state: &FilingConsumerState) -> Result<Vec<Page700Binding>, CosStoreError> {
    if event.seeds.len() != Page700Line::ALL.len() { return Err(CosStoreError::Invalid("exactly seven Page 700 seed bindings required")); }
    let mut facts = BTreeSet::new();
    let mut result = Vec::new();
    let mut column: Option<&str> = None;
    for (seed, expected) in event.seeds.iter().zip(Page700Line::ALL) {
        if seed.line != expected || !facts.insert(seed.fact.clone()) { return Err(CosError::Conflicted { line: Some(seed.line) }.into()); }
        let record = state.facts.get(&seed.fact).ok_or(CosError::Incomplete {
            missing: vec![fpline_cos::MissingComponent { line: seed.line, reason: fpline_cos::MissingReason::Absent }],
        })?;
        if !state.refs.contains(&record.committed) {
            return Err(CosStoreError::Integrity("Page 700 seed lacks its exact filing admission dependency"));
        }
        let rule = record.provenance.get("rule").and_then(JsonValue::as_str)
            .and_then(|name| map.rule(name)).ok_or(CosError::SchemaDrift)?;
        let this_column = rule.address().column.as_str();
        if column.is_some_and(|prior| prior != this_column) {
            return Err(CosError::Incompatible("mixed Page 700 monetary columns").into());
        }
        column = Some(this_column);
        result.push(binding(event, map, seed.line, record)?);
    }
    Ok(result)
}

fn rules(event: &MappingEvent, bindings: Vec<Page700Binding>, committed: ContextRef,
    cut: QueryCut, policy: FilingVintagePolicy,
) -> Result<Page700Rules, CosStoreError> {
    let respondent = bindings.first().ok_or(CosStoreError::Invalid("missing Page 700 bindings"))?.cell.respondent.clone();
    Ok(Page700Rules::from_admitted(Page700RulesSpec {
        rules_version: ScopeId::parse("p700-v1")?, construction: event.construction.clone(),
        mapping_digest: event.source.raw.content_digest, scope: event.scope.clone(), cut,
        vintage_policy: policy, respondent, calendar_year: event.calendar_year,
        reporting_utc_offset_seconds: event.reporting_utc_offset_seconds,
        admission: FilingAdmission { sequence: committed.seq, ordinal: 0,
            available_to_decider: event.available_to_decider, witness: event.source.raw.content_digest,
            restrictions: event.restrictions.clone() }, bindings, blank_zero_rules: vec![],
    })?)
}

fn mapping_delta(event: &MappingEvent, root: Digest, bytes: Vec<u8>) -> Result<Vec<DeltaRecord>, CosStoreError> {
    Ok(vec![DeltaRecord { subject: event.digest()?.to_hex(), kind: MAPPING_KIND.into(), lane: "operator".into(),
        cas_root: Some(root), refs: event.refs.clone(), payload: bytes }])
}
fn cos_deltas(event: &CosEvent, root: Digest, bytes: Vec<u8>) -> Vec<DeltaRecord> {
    let mut deltas = vec![DeltaRecord { subject: event.id(), kind: RESULT_KIND.into(), lane: "operator".into(),
        cas_root: Some(root), refs: event.refs.clone(), payload: bytes },
        DeltaRecord { subject: event.id(), kind: ARTIFACT_KIND.into(), lane: "operator".into(),
            cas_root: Some(event.archive_root), refs: vec![], payload: event.archive_digest.as_bytes().to_vec() }];
    deltas.sort(); deltas
}
