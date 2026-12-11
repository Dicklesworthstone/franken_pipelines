//! Source-derived gas cross-schedule comparisons over retained filing facts.
//!
//! A trusted source owner declares the schedule interpretation and pins its
//! captured mapping and tolerance evidence. Every operand is then selected from
//! the real filing authority at the served operational cut. This handoff is not
//! an independently qualified exception roster, physical model or oracle gate.

pub(crate) mod codec;
mod identity;
mod explanations;

pub use codec::{decode_cross_schedule_input, encode_cross_schedule_input, MAX_CROSS_SCHEDULE_DECLARATION_BYTES};

use std::{collections::{BTreeMap, BTreeSet}, fmt};

use fpline_claim::{
    ClaimError, DisclosureForm, DisclosureVenue, FilingDecisionScope, FilingFactId,
    FilingFactView, FilingQuery, FilingQueryError, FilingReadMode, FilingVintagePolicy,
    Label, Projected, QueryCut, Recipient, RecordError, Restriction, ScopeId,
    SourceRestrictions, ViewContext, project_filing_calculation,
    filing_quarters::{FilingQuarterInputs, FilingQuarterSource},
};
use fpline_core::Digest;
use fpline_envelope::JsonValue;
use fpline_ledger::{Anchor, ContextId, ContextRef, LedgerStore};
use fpline_object::CasStore;
use fpline_regscreen::cross_schedule_fuel::{
    CrossScheduleError, CrossScheduleSnapshot, CrossScheduleView, MAX_FUEL_CASES,
    FuelCaseKey, FuelComparison, FuelComparisonKey, FuelExplanation, MAX_FUEL_EXPLANATIONS,
    MAX_QUARTER_LINES, MAX_SOURCE_SLOTS, MAX_STATION_ROWS, StationRowRole,
};
use fpline_units::{Registry, RuntimeId};

use crate::{ServiceNode, SessionCredential, ServiceRoleCap};
use crate::filing_access::FilingReader;
use crate::filing_store::{
    FilingStoreError, RetainedFilingSource, filing_consumer_state,
    guard_filing_consumer_scope, operationally_available,
};
use crate::harvest_store::{
    CaptureError, CapturedBytes, RetainedSourceInput, guard_source_inputs,
    project_source_inputs, retain_source_input,
};
use crate::session::AuthError;
use crate::fuel_cer::{FuelCerError, FuelCerInput, FuelCerProvenance,
    MAX_FUEL_CER_CAPTURES, guard_cer_input, resolve_cer_input};

const MAX_INPUTS: usize = 64;
const MAX_REFS: usize = 32_768;
const MAX_CAPTURE_INPUTS: usize = 16;

/// Owner-installed selectors for one CID and year, with one or more systems.
/// Every nested `selected` field must be absent: neither configuration nor RPC
/// arguments can substitute a value or an already projected selection.
///
/// The original captured evidence survives a service restart. Its retained
/// source/material permissions are checked against current disclosure grants
/// on every resolution. Interpreting these bytes remains an explicit owner
/// admission; capturing a document does not qualify its interpretation.
#[derive(Clone, Debug)]
pub struct CrossScheduleInput {
    pub snapshot: CrossScheduleSnapshot,
    pub sender_taint: Label,
    mapping: RetainedSourceInput,
    tolerance: RetainedSourceInput,
    evidence: Vec<RetainedSourceInput>,
    pub(crate) cer: BTreeMap<FuelCaseKey, FuelCerInput>,
    explanations: BTreeMap<FuelComparisonKey, FuelExplanation>,
}

impl CrossScheduleInput {
    pub fn from_captured(
        snapshot: CrossScheduleSnapshot, sender_taint: Label,
        mapping: &CapturedBytes, tolerance: &CapturedBytes,
    ) -> Result<Self, FuelInputError> {
        let input = Self { snapshot, sender_taint,
            mapping: retain_source_input(mapping)?, tolerance: retain_source_input(tolerance)?, evidence: Vec::new(),
            cer: BTreeMap::new(), explanations: BTreeMap::new() };
        validate_input(&input).map_err(FuelInputError::Invalid)?;
        Ok(input)
    }

    /// Additional retained cause citations or source bytes for absent slots.
    /// A declared source right alone is insufficient evidence of capture.
    pub fn with_evidence(mut self, evidence: &[&CapturedBytes]) -> Result<Self, FuelInputError> {
        if evidence.len() > MAX_CAPTURE_INPUTS - 2 {
            return Err(FuelInputError::Invalid("cross-schedule supporting captures exceed their bound"));
        }
        self.evidence = evidence.iter().map(|capture| retain_source_input(capture))
            .collect::<Result<Vec<_>, _>>()?;
        self.evidence.sort_by_key(|source| (source.raw.source_sha256, source.committed));
        self.evidence.dedup();
        if self.evidence.windows(2).any(|pair|
            (pair[0].raw.source_sha256, pair[0].committed) == (pair[1].raw.source_sha256, pair[1].committed))
        { return Err(FuelInputError::Invalid("cross-schedule source capture has ambiguous material evidence")); }
        validate_input(&self).map_err(FuelInputError::Invalid)?;
        Ok(self)
    }

    /// Stable identity of the complete owner declaration, distinct from the
    /// selected calculation and from any independently reviewed exception set.
    pub fn fingerprint(&self) -> Result<Digest, FuelInputError> {
        validate_input(self).map_err(FuelInputError::Invalid)?;
        identity::fingerprint(self)
    }

    /// Match declared systems to actual retained CER CSV captures and source
    /// selectors for the shared three-year boundary-coverage panel. No daily
    /// values or computed coverage ratios can be installed through this API.
    pub fn with_cer_inputs(mut self, cer: BTreeMap<FuelCaseKey, FuelCerInput>) -> Result<Self, FuelInputError> {
        self.cer = cer;
        validate_input(&self).map_err(FuelInputError::Invalid)?;
        Ok(self)
    }

    pub fn cer_inputs(&self) -> &BTreeMap<FuelCaseKey, FuelCerInput> { &self.cer }

    /// Add owner-admitted documentary causes for exact observed comparisons.
    /// First retain every cited document with `with_evidence`. A source right,
    /// arbitrary request text, or a matching residual is not capture authority.
    pub fn with_explanations(mut self, explanations: BTreeMap<FuelComparisonKey, FuelExplanation>) -> Result<Self, FuelInputError> {
        self.explanations = explanations;
        validate_input(&self).map_err(FuelInputError::Invalid)?;
        Ok(self)
    }

    pub fn explanations(&self) -> &BTreeMap<FuelComparisonKey, FuelExplanation> { &self.explanations }

    /// Retain new documentary captures without replacing the existing filing,
    /// missing-cell or subtotal evidence. The entire declaration is installed
    /// atomically, subject to the same bounded capture and source checks.
    pub fn with_documentary_explanations(
        mut self, explanations: BTreeMap<FuelComparisonKey, FuelExplanation>, evidence: &[&CapturedBytes],
    ) -> Result<Self, FuelInputError> {
        if evidence.len() > MAX_CAPTURE_INPUTS - 2 {
            return Err(FuelInputError::Invalid("documentary supporting captures exceed their bound"));
        }
        self.evidence.extend(evidence.iter().map(|capture| retain_source_input(capture)).collect::<Result<Vec<_>, _>>()?);
        self.evidence.sort_by_key(|source| (source.raw.source_sha256, source.committed));
        self.evidence.dedup();
        if self.evidence.windows(2).any(|pair|
            (pair[0].raw.source_sha256, pair[0].committed) == (pair[1].raw.source_sha256, pair[1].committed))
        { return Err(FuelInputError::Invalid("documentary source capture has ambiguous material evidence")); }
        self.explanations = explanations;
        validate_input(&self).map_err(FuelInputError::Invalid)?;
        Ok(self)
    }

    pub fn mapping_capture(&self) -> RetainedFilingSource {
        RetainedFilingSource { raw: self.mapping.raw.clone(), committed: self.mapping.committed }
    }

    pub fn tolerance_capture(&self) -> RetainedFilingSource {
        RetainedFilingSource { raw: self.tolerance.raw.clone(), committed: self.tolerance.committed }
    }
}

/// Source provenance for an actual selection. The amount in `fact` was decoded
/// from verified captured bytes, never copied from the owner declaration.
#[derive(Clone, Debug)]
pub struct CrossScheduleSource {
    pub fact: FilingFactView,
    pub provenance: JsonValue,
    pub committed: ContextRef,
}

#[derive(Clone, Debug)]
pub struct ResolvedCrossSchedule {
    pub view: CrossScheduleView,
    pub restrictions: SourceRestrictions,
    pub sources: BTreeMap<FilingFactId, CrossScheduleSource>,
    pub evidence_refs: Vec<ContextRef>,
    pub input_anchor_digest: Digest,
    pub cer_provenance: BTreeMap<FuelCaseKey, FuelCerProvenance>,
}

#[derive(Debug)]
pub enum FuelInputError {
    Invalid(&'static str), Authorization(AuthError), Claim(ClaimError),
    Record(RecordError), Capture(CaptureError), Store(FilingStoreError),
    Query(FilingQueryError), Screen(CrossScheduleError), Cer(FuelCerError),
}
impl FuelInputError {
    pub fn refusal_code(&self) -> Option<u16> {
        match self {
            Self::Authorization(error) => Some(error.refusal_code()),
            Self::Claim(ClaimError::Refused(error)) => Some(error.code.number()),
            Self::Record(error) => error.refusal_code(),
            Self::Query(error) => error.refusal_code(),
            Self::Screen(error) => error.refusal_code(),
            Self::Cer(error) => error.refusal_code(),
            Self::Capture(CaptureError::AvailabilityLookahead) => Some(208),
            _ => None,
        }
    }
}
impl fmt::Display for FuelInputError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(message) => formatter.write_str(message),
            Self::Authorization(error) => error.fmt(formatter),
            Self::Claim(error) => error.fmt(formatter),
            Self::Record(error) => error.fmt(formatter),
            Self::Capture(error) => error.fmt(formatter),
            Self::Store(error) => error.fmt(formatter),
            Self::Query(error) => error.fmt(formatter),
            Self::Screen(error) => error.fmt(formatter),
            Self::Cer(error) => error.fmt(formatter),
        }
    }
}
impl std::error::Error for FuelInputError {}
macro_rules! from_error {
    ($source:ty, $variant:ident) => {
        impl From<$source> for FuelInputError { fn from(error: $source) -> Self { Self::$variant(error) } }
    };
}
from_error!(AuthError, Authorization);
from_error!(ClaimError, Claim);
from_error!(RecordError, Record);
from_error!(CaptureError, Capture);
from_error!(FilingStoreError, Store);
from_error!(FilingQueryError, Query);
from_error!(CrossScheduleError, Screen);
from_error!(FuelCerError, Cer);

/// Validate bounded, unambiguous owner routes when installing disclosure
/// configuration. This grants no rights and reads no retained source bytes.
pub fn validate_cross_schedule_inputs(
    inputs: &[CrossScheduleInput], readers: &BTreeMap<ScopeId, FilingReader>,
) -> Result<(), &'static str> {
    if inputs.len() > MAX_INPUTS { return Err("cross-schedule configuration exceeds its input bound"); }
    for (index, input) in inputs.iter().enumerate() {
        validate_input(input)?;
        if !readers.values().any(|reader| reader.scope == input.snapshot.decision) {
            return Err("cross-schedule input requires a configured filing reader scope");
        }
        let first = &input.snapshot.cases[0].key;
        if inputs[..index].iter().any(|other| other.snapshot.decision == input.snapshot.decision
            && other.snapshot.cases[0].key.cid == first.cid
            && other.snapshot.cases[0].key.year == first.year)
        { return Err("ambiguous cross-schedule input for one reader scope, company and year"); }
    }
    Ok(())
}

fn validate_input(input: &CrossScheduleInput) -> Result<(), &'static str> {
    let snapshot = &input.snapshot;
    if snapshot.cases.is_empty() || !within_bounds(input)
        || snapshot.decision.context.as_str() != ContextId::CellFil.as_str()
        || snapshot.decision.observation_policy == Digest::from_bytes([0; 32])
        || snapshot.mapping_source != input.mapping.raw.source_sha256
        || snapshot.tolerance_source != input.tolerance.raw.source_sha256
        || input.mapping.world != snapshot.decision.world || input.tolerance.world != snapshot.decision.world
        || input.evidence.len() > MAX_CAPTURE_INPUTS - 2
        || input.evidence.iter().any(|source| source.world != snapshot.decision.world)
        || snapshot.policy != FilingVintagePolicy::LatestAsKnownAt(snapshot.cut.at())
        || snapshot.energy_basis.unit() != fpline_units::Unit::Dth
    { return Err("cross-schedule input requires a bounded gas population, retained mapping/tolerance and operational cut"); }
    let first = &snapshot.cases[0].key;
    let mut keys = BTreeSet::new();
    let mut count = 0usize;
    for case in &snapshot.cases {
        let cid = case.key.cid.as_str().as_bytes();
        if case.key.cid != first.cid || case.key.year != first.year
            || !(1900..=9998).contains(&case.key.year)
            || cid.len() != 7 || cid[0] != b'C' || !cid[1..].iter().all(u8::is_ascii_digit)
            || !keys.insert(case.key.clone()) || case.annual_quarters.len() > MAX_QUARTER_LINES
            || case.family == fpline_claim::filing_quarters::FilingQuarterFamily::OilForm6
            || (case.station_fuel.is_none() && case.annual_quarters.is_empty() && case.peak_day.is_none())
        { return Err("cross-schedule declarations require one company/year, distinct systems and at least one comparison per case"); }
        if let Some(stations) = &case.station_fuel
            && stations.stations.len() > MAX_STATION_ROWS
        { return Err("cross-schedule station roster exceeds its bound"); }
        for line in &case.annual_quarters {
            for quarter in &line.quarters {
                if quarter.contract.scope != snapshot.decision
                    || quarter.contract.mapping_source != snapshot.mapping_source
                    || quarter.contract.cut != snapshot.cut || quarter.contract.policy != snapshot.policy
                { return Err("cross-schedule quarters require the same source mapping, decision scope and original cut"); }
            }
        }
        for source in case_sources(case) {
            count = count.checked_add(1).ok_or("cross-schedule source slot overflow")?;
            if count > MAX_SOURCE_SLOTS || source.selected.is_some() || !source.source_pins_are_valid() {
                return Err("cross-schedule declarations accept bounded pinned selectors, never preselected operands");
            }
        }
    }
    for (key, cer) in &input.cer {
        let case = snapshot.cases.iter().find(|case| &case.key == key)
            .ok_or("CER inputs must name an existing cross-schedule case")?;
        cer.validate_for(snapshot, case)
            .map_err(|_| "CER inputs require captured sources and receipt selectors for the same original scope and cut")?;
        count = count.checked_add(cer.filing_sources().len()).ok_or("cross-schedule source slot overflow")?;
        if count > MAX_SOURCE_SLOTS { return Err("cross-schedule receipt selectors exceed their bound"); }
    }
    for (key, explanation) in &input.explanations {
        let case = snapshot.cases.iter().find(|case| case.key == key.case)
            .ok_or("documentary explanation must name a declared cross-schedule case")?;
        let present = match &key.comparison {
            FuelComparison::StationFuel => case.station_fuel.is_some(),
            FuelComparison::AnnualQuarters(id) => case.annual_quarters.iter().any(|line| &line.id == id),
        };
        if !present || explanation.validate().is_err()
            || !input.evidence.iter().any(|source| source.raw.source_sha256 == explanation.source)
        { return Err("documentary explanation requires an exact comparison, valid admission and separately retained supporting capture"); }
    }
    Ok(())
}

impl ServiceNode {
    /// Authenticated owner entry point sharing the exact resolver used by the
    /// service screen route. The complete source cut is recovered after reopen;
    /// no cached calculation or copied FilingFact can supply an operand.
    #[allow(clippy::too_many_arguments)]
    pub fn compute_cross_schedule_fuel(
        &self, credential: &SessionCredential, peer_uid: u32,
        scope: &FilingDecisionScope, input: &CrossScheduleInput, anchor: &str,
        registry: &Registry, context: &ViewContext<'_>,
    ) -> Result<Projected<ResolvedCrossSchedule>, FuelInputError> {
        let session = self.sessions.authenticate(credential, peer_uid, "fplined")?;
        self.sessions.require_role(session, ServiceRoleCap::OperatorRead)?;
        if scope.world != session.world || context.viewer.world() != &session.world
            || context.viewer.recipient() != &Recipient::Principal(ScopeId::parse(&session.principal_id)?)
            || context.usage.form != DisclosureForm::TypedValue
        { return Err(FuelInputError::Invalid("cross-schedule scope/viewer must match its authenticated world and typed form")); }
        if !matches!(context.usage.venue, DisclosureVenue::Internal(_)) {
            return Err(CrossScheduleError::InternalOnly.into());
        }
        let Some(anchor) = self.anchor_at(anchor) else { return Ok(Projected::NotFound); };
        resolve_cross_schedule(&self.ledger, &self.cas, input, scope, anchor, registry, context)
    }
}

/// Resolve every slot, including missing ones, before the shared typed engine
/// runs. Actual source permissions and the entire filing scope are preflighted
/// before any CAS object is opened or source-dependent diagnostic is revealed.
#[allow(clippy::too_many_arguments)]
pub(crate) fn resolve_cross_schedule(
    ledger: &LedgerStore, cas: &CasStore, input: &CrossScheduleInput,
    scope: &FilingDecisionScope, anchor: &Anchor, registry: &Registry, context: &ViewContext<'_>,
) -> Result<Projected<ResolvedCrossSchedule>, FuelInputError> {
    if !within_bounds(input) { return Ok(Projected::NotFound); }
    let Some(mut restrictions) = declared_restrictions(input) else { return Ok(Projected::NotFound); };
    if !permitted(scope, &restrictions, context) { return Ok(Projected::NotFound); }
    if !matches!(explanations::guard_explanations(ledger, input, context)?, Projected::Visible(())) {
        return Ok(Projected::NotFound);
    }
    // Complete every CER text/typed/source-field guard before revealing input
    // diagnostics or opening any of the base, filing or CER CAS objects.
    for cer in input.cer.values() {
        if !matches!(guard_cer_input(ledger, cer, &input.snapshot, &input.sender_taint, context)?, Projected::Visible(())) {
            return Ok(Projected::NotFound);
        }
    }
    validate_input(input).map_err(FuelInputError::Invalid)?;
    if &input.snapshot.decision != scope { return Err(CrossScheduleError::SourceMismatch.into()); }
    let at = anchor.record_time.observed_at();
    let sequence = anchor.contexts.get(&ContextId::CellFil).map_or(0, |head| head.seq);
    if at > context.viewer.at() || input.snapshot.cut.at() > at || input.snapshot.cut.sequence() > sequence {
        return Err(CrossScheduleError::AvailabilityLookahead.into());
    }
    let retained: Vec<_> = [&input.mapping, &input.tolerance].into_iter().chain(&input.evidence).collect();
    if !matches!(guard_source_inputs(ledger, &retained, context)?, Projected::Visible(()))
        || !matches!(guard_filing_consumer_scope(ledger, scope, context, anchor, at)?, Projected::Visible(()))
    { return Ok(Projected::NotFound); }
    let Projected::Visible(captured) = project_source_inputs(ledger, cas, &retained, context)?
        else { return Ok(Projected::NotFound); };
    let mut refs = BTreeSet::new();
    let mut material_sources = BTreeSet::new();
    let mut ready = BTreeMap::new();
    for evidence in captured {
        material_sources.insert(evidence.metadata.source_sha256);
        restrictions = join(&restrictions, &evidence.restrictions)?;
        for reference in evidence.refs {
            if reference.seq > anchor.contexts.get(&reference.context).map_or(0, |head| head.seq)
                || !operationally_available(ledger, reference, at, &mut ready)
            { return Err(CrossScheduleError::AvailabilityLookahead.into()); }
            refs.insert(reference);
        }
    }
    if !permitted(scope, &restrictions, context) { return Ok(Projected::NotFound); }
    let Projected::Visible(state) = filing_consumer_state(ledger, cas, scope, registry, context, anchor, at)?
        else { return Ok(Projected::NotFound); };
    restrictions = join(&restrictions, &state.restrictions)?;
    refs.extend(state.refs.iter().copied());
    if refs.len() > MAX_REFS { return Err(FuelInputError::Invalid("cross-schedule evidence exceeds its reference bound")); }
    if !permitted(scope, &restrictions, context) { return Ok(Projected::NotFound); }
    let cut = QueryCut::new(RuntimeId::parse(&anchor.anchor_id)
        .map_err(|_| FuelInputError::Invalid("cross-schedule retained anchor is invalid"))?, sequence, at)?;
    let policy = FilingVintagePolicy::LatestAsKnownAt(at);
    let mut snapshot = input.snapshot.clone();
    snapshot.cut = cut.clone(); snapshot.policy = policy.clone();
    let retained_cells: BTreeSet<_> = state.facts.values().map(|record| record.fact.key().cell.clone()).collect();
    let mut sources = BTreeMap::new();
    for case in &mut snapshot.cases {
        for line in &mut case.annual_quarters {
            for quarter in &mut line.quarters {
                quarter.contract.cut = cut.clone(); quarter.contract.policy = policy.clone();
            }
        }
        for source in case_sources_mut(case) {
            let query = FilingQuery { cell: source.binding.cell.clone(), parser: source.binding.extraction.clone(),
                policy: Some(policy.clone()), cut: cut.clone(), mode: FilingReadMode::Operational, require_fact: None };
            match state.history.project(&query, context)? {
                Projected::Visible(Ok(selected)) => {
                    if !source.matches_selection(&selected) { return Err(CrossScheduleError::SourceMismatch.into()); }
                    material_sources.extend(selected.material_source_sha256s().iter().copied());
                    let fact = state.facts.get(selected.fact().id())
                        .ok_or(FuelInputError::Invalid("selected cross-schedule fact is absent from retained authority"))?;
                    sources.insert(selected.fact().id().clone(), CrossScheduleSource {
                        fact: fact.fact.clone(), provenance: fact.provenance.clone(), committed: fact.committed,
                    });
                    source.selected = Some(selected);
                },
                Projected::Visible(Err(FilingQueryError::NoFactInDomain)) => {},
                // FilingHistory intentionally hides an empty domain as
                // NotFound. Only the already authorized complete scope can
                // establish that no record of this logical cell exists. A
                // nonvisible selection for an existing cell remains hidden.
                Projected::NotFound if !retained_cells.contains(&source.binding.cell) => {},
                Projected::Visible(Err(error)) => return Err(error.into()),
                _ => return Ok(Projected::NotFound),
            }
        }
    }
    // Rights authorize use but never establish a source's existence. Missing
    // cells and explanation citations must still bind actual retained bytes.
    for case in &snapshot.cases {
        if !material_sources.contains(&case.annual_source)
            || case_sources(case).iter().any(|source| !source.binding.source_sha256s.is_subset(&material_sources))
            || case.station_fuel.as_ref().is_some_and(|stations| stations.stations.iter().any(|row| match &row.role {
                StationRowRole::Fuel => false,
                StationRowRole::DeclaredSubtotal(citation) | StationRowRole::NonFuel(citation) => !material_sources.contains(&citation.source),
            }))
        { return Err(CrossScheduleError::SourceMismatch.into()); }
    }
    let mut comparisons = BTreeMap::new();
    let mut cer_provenance = BTreeMap::new();
    for (key, cer) in &input.cer {
        let case = snapshot.cases.iter().find(|case| &case.key == key)
            .ok_or(FuelInputError::Invalid("CER input has no cross-schedule case"))?;
        let Projected::Visible(resolved) = resolve_cer_input(ledger, cas, cer, &snapshot, case,
            &state, &material_sources, anchor, &input.sender_taint, context)?
            else { return Ok(Projected::NotFound); };
        restrictions = join(&restrictions, &resolved.restrictions)?;
        refs.extend(resolved.evidence_refs);
        sources.extend(resolved.filing_sources);
        comparisons.insert(key.clone(), resolved.comparison);
        cer_provenance.insert(key.clone(), resolved.provenance);
    }
    if refs.len() > MAX_REFS { return Err(FuelInputError::Invalid("cross-schedule evidence exceeds its reference bound")); }
    if !permitted(scope, &restrictions, context) { return Ok(Projected::NotFound); }
    match snapshot.project_with_explanations(&comparisons, &input.explanations, &input.sender_taint, context)? {
        Projected::Visible(Ok(view)) => Ok(Projected::Visible(ResolvedCrossSchedule {
            view, restrictions, sources, evidence_refs: refs.into_iter().collect(), input_anchor_digest: anchor.digest(),
            cer_provenance,
        })),
        Projected::Visible(Err(error)) => Err(error.into()),
        _ => Ok(Projected::NotFound),
    }
}

fn within_bounds(input: &CrossScheduleInput) -> bool {
    if input.snapshot.cases.len() > MAX_FUEL_CASES || input.evidence.len() > MAX_CAPTURE_INPUTS - 2
        || input.cer.len() > MAX_FUEL_CASES || input.explanations.len() > MAX_FUEL_EXPLANATIONS { return false; }
    let mut slots = 0usize;
    for case in &input.snapshot.cases {
        if case.annual_quarters.len() > MAX_QUARTER_LINES { return false; }
        if let Some(stations) = &case.station_fuel {
            if stations.stations.len() > MAX_STATION_ROWS { return false; }
            slots += stations.stations.len() + 1;
        }
        slots += case.annual_quarters.len() * 9 + usize::from(case.peak_day.is_some()) * 2;
        if slots > MAX_SOURCE_SLOTS { return false; }
    }
    for cer in input.cer.values() {
        if cer.captures.len().saturating_add(cer.supporting.len()) > MAX_FUEL_CER_CAPTURES
            || cer.spec.annual_receipts.len() > 3 || cer.spec.quarterly_receipts.len() > 12
        { return false; }
        slots += cer.spec.annual_receipts.len() + cer.spec.quarterly_receipts.len() * 2;
        if slots > MAX_SOURCE_SLOTS { return false; }
    }
    true
}

fn declared_restrictions(input: &CrossScheduleInput) -> Option<SourceRestrictions> {
    let snapshot = &input.snapshot;
    let mut restrictions = snapshot.admission.restrictions.clone();
    restrictions.label = restrictions.label.join(&input.sender_taint).ok()?
        .join(&Label::new([Restriction::Internal]).ok()?).ok()?;
    restrictions = join(&restrictions, &input.mapping.restrictions).ok()?;
    restrictions = join(&restrictions, &input.tolerance.restrictions).ok()?;
    for evidence in &input.evidence { restrictions = join(&restrictions, &evidence.restrictions).ok()?; }
    for explanation in input.explanations.values() {
        restrictions = join(&restrictions, &explanation.admission.restrictions).ok()?;
    }
    for case in &snapshot.cases {
        for line in &case.annual_quarters {
            for quarter in &line.quarters {
                restrictions = join(&restrictions, &quarter.contract.admission.restrictions).ok()?;
            }
        }
    }
    for cer in input.cer.values() {
        restrictions = join(&restrictions, &cer.restrictions(&input.sender_taint).ok()?).ok()?;
        for quarter in cer.spec.quarterly_receipts.values() {
            restrictions = join(&restrictions, &quarter.contract.admission.restrictions).ok()?;
        }
    }
    let covered = |sha: &fpline_claim::SourceSha256| sha.as_bytes() != &[0; 32]
        && restrictions.rights.sources().iter().any(|right| right.source.as_bytes() == sha.as_bytes());
    if !covered(&snapshot.mapping_source) || !covered(&snapshot.tolerance_source) { return None; }
    if input.explanations.values().any(|explanation| !covered(&explanation.source)) { return None; }
    for case in &snapshot.cases {
        if !covered(&case.annual_source) || case_sources(case).iter().any(|source|
            !source.source_pins_are_valid() || !source.binding.source_sha256s.iter().all(covered))
        { return None; }
        if case.station_fuel.as_ref().is_some_and(|stations| stations.stations.iter().any(|row| match &row.role {
            StationRowRole::Fuel => false,
            StationRowRole::DeclaredSubtotal(citation) | StationRowRole::NonFuel(citation) => !covered(&citation.source),
        })) { return None; }
    }
    for cer in input.cer.values() {
        if cer.filing_sources().iter().any(|source| !source.source_pins_are_valid()
            || !source.binding.source_sha256s.iter().all(covered)) { return None; }
    }
    Some(restrictions)
}

fn join(left: &SourceRestrictions, right: &SourceRestrictions) -> Result<SourceRestrictions, FuelInputError> {
    Ok(SourceRestrictions { label: left.label.join(&right.label)?, rights: left.rights.join(&right.rights)? })
}
fn permitted(scope: &FilingDecisionScope, restrictions: &SourceRestrictions, context: &ViewContext<'_>) -> bool {
    matches!(project_filing_calculation(&scope.world, &[], &[restrictions], &Label::public(), context,
        || Ok::<(), RecordError>(())), Ok(Projected::Visible(Ok(()))))
}
fn case_sources(case: &fpline_regscreen::cross_schedule_fuel::CrossScheduleCase) -> Vec<&FilingQuarterSource> {
    let mut result = Vec::new();
    if let Some(stations) = &case.station_fuel {
        result.push(&stations.page520_fuel); result.extend(stations.stations.iter().map(|row| &row.source));
    }
    for line in &case.annual_quarters {
        result.push(&line.annual);
        result.extend(line.quarters.iter().flat_map(|quarter| quarter.inputs.sources()));
    }
    if let Some(peak) = &case.peak_day {
        result.extend([&peak.page520_deliveries_including_fuel, &peak.page518_reported_peak_day]);
    }
    result
}
fn case_sources_mut(case: &mut fpline_regscreen::cross_schedule_fuel::CrossScheduleCase) -> Vec<&mut FilingQuarterSource> {
    let mut result = Vec::new();
    if let Some(stations) = &mut case.station_fuel {
        result.push(&mut stations.page520_fuel); result.extend(stations.stations.iter_mut().map(|row| &mut row.source));
    }
    for line in &mut case.annual_quarters {
        result.push(&mut line.annual);
        for quarter in &mut line.quarters {
            match &mut quarter.inputs {
                FilingQuarterInputs::Direct(source) => result.push(source),
                FilingQuarterInputs::YtdDifference { current, previous } => result.extend([current, previous]),
                FilingQuarterInputs::AnnualMinusYtd { annual, through_q3 } => result.extend([annual, through_q3]),
            }
        }
    }
    if let Some(peak) = &mut case.peak_day {
        result.extend([&mut peak.page520_deliveries_including_fuel, &mut peak.page518_reported_peak_day]);
    }
    result
}
