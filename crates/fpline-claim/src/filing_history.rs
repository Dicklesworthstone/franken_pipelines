//! Pinned, append-only FilingFact selection (BD-035).
//!
//! This pure projection consumes one externally admitted authority context.
//! Its owner authenticates anchors, the original principal, the observation
//! policy and source receipts. This library is not an authority writer.
//! Retrieval time and the numeric spelling of vintages never order revisions.
use crate::{
    ClaimError, Existence, FilingCell, FilingExtraction, FilingFact, FilingFactId,
    FilingFactView, FilingVintage, GuardedOutput, Label, LegalFact, LegalFactId,
    LegalKind, Projected, QueryCut, RecordError, RightsManifest, ScopeId,
    SourceRestrictions, SourceSha256, ViewContext, guard,
};
use crate::record::{Canonical, guard_typed_record, nonzero, put_availability, put_supported};
use fpline_time::{AvailabilityTime, Instant, SupportedTime};
use fpline_units::{Digest, WorldId, hash};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MAX_FILING_RECORDS: usize = 100_000;
const MAX_CELL_VERSIONS: usize = 4096;
const MAX_EXTRACTION_DEPTH: usize = 256;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum FilingQueryError {
    Record(RecordError),
    VintageUnspecified,
    AvailabilityLookahead,
    Conflicted,
    NoFactInDomain,
}
impl FilingQueryError {
    pub const fn refusal_code(&self) -> Option<u16> {
        match self {
            Self::Record(error) => error.refusal_code(),
            Self::VintageUnspecified => Some(221),
            Self::AvailabilityLookahead => Some(208),
            Self::Conflicted => Some(207),
            Self::NoFactInDomain => Some(201),
        }
    }
    pub const fn exit_code(&self) -> u8 {
        match self { Self::Record(error) => error.exit_code(), _ => 3 }
    }
}
impl From<RecordError> for FilingQueryError {
    fn from(value: RecordError) -> Self { Self::Record(value) }
}
impl fmt::Display for FilingQueryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Record(error) => error.fmt(f),
            Self::VintageUnspecified => f.write_str("221 VintageUnspecified"),
            Self::AvailabilityLookahead => f.write_str("208 AvailabilityLookahead"),
            Self::Conflicted => f.write_str("207 Conflicted"),
            Self::NoFactInDomain => f.write_str("201 NoClaimInDomain"),
        }
    }
}
impl std::error::Error for FilingQueryError {}

/// An explicit policy is required even for a query naming one fact identity.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum FilingVintagePolicy {
    AsOriginallyFiled,
    LatestAsKnownAt(Instant),
    AsUsedBy(LegalFactId),
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FilingReadMode {
    Operational,
    /// Later-recovered bytes require independent public-availability evidence.
    /// The result is always a reconstruction, never forecast admission.
    HistoricalPublic,
}

/// All coordinates below belong to this one trusted authority context.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FilingDecisionScope {
    pub world: WorldId,
    pub context: ScopeId,
    pub principal: ScopeId,
    pub observation_policy: Digest,
}

/// Admission, publication and collection are independent. The owner supplies
/// receipt authenticity, original-decider availability and source restrictions.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FilingAdmission {
    pub sequence: u64,
    pub ordinal: u32,
    pub available_to_decider: AvailabilityTime,
    pub witness: Digest,
    pub restrictions: SourceRestrictions,
}
impl FilingAdmission {
    /// Stable identity of this complete admitted handoff. The identity includes
    /// the supported availability interval, authority coordinate, witness and
    /// all source restrictions. It does not authenticate the witness, establish
    /// availability at a particular query cut, or acknowledge a durable write.
    pub fn fingerprint(&self) -> Result<Digest, RecordError> {
        self.validate()?;
        let mut out = Canonical::new(b"fpline.filing-admission/1\0");
        self.encode(&mut out);
        Ok(hash(&out.finish()?))
    }
    fn coordinate(&self) -> (u64, u32) { (self.sequence, self.ordinal) }
    fn validate(&self) -> Result<(), RecordError> {
        nonzero(self.witness)?;
        if self.sequence == 0 { return Err(RecordError::Invalid("zero filing admission sequence")); }
        Ok(())
    }
    fn encode(&self, out: &mut Canonical) {
        out.u64(self.sequence); out.u64(u64::from(self.ordinal));
        put_availability(out, self.available_to_decider); out.digest(self.witness);
        out.blob(&self.restrictions.label.canonical_bytes());
        out.blob(&self.restrictions.rights.canonical_bytes());
    }
}

/// Independent evidence for exact source bytes, not a retrieval timestamp.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FilingPublicationProof {
    pub public_at: SupportedTime,
    pub source_sha256: SourceSha256,
    pub witness: Digest,
    pub restrictions: SourceRestrictions,
}
impl FilingPublicationProof {
    fn encode(&self, out: &mut Canonical) {
        put_supported(out, self.public_at); out.raw(self.source_sha256.as_bytes());
        out.digest(self.witness); out.blob(&self.restrictions.label.canonical_bytes());
        out.blob(&self.restrictions.rights.canonical_bytes());
    }
}
#[derive(Clone)]
pub struct AdmittedFilingFact {
    pub fact: FilingFact,
    pub admission: FilingAdmission,
    pub public_proof: Option<FilingPublicationProof>,
}
impl fmt::Debug for AdmittedFilingFact {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AdmittedFilingFact").finish_non_exhaustive()
    }
}

/// Cell-scoped issuer revision evidence. Partial amendments supply edges only
/// for replaced cells. Omitted cells keep their vintage; withdrawals are
/// explicit replacement facts. Parser corrections have separate predecessor links.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FilingRevision {
    pub predecessor: FilingFactId,
    pub successor: FilingFactId,
    pub source_sha256: SourceSha256,
    pub admission: FilingAdmission,
    pub public_proof: Option<FilingPublicationProof>,
}

/// Exact recorded inputs of an issuer Order: at most one fact per logical cell,
/// including the exact parser extraction identity that the order used.
#[derive(Clone)]
pub struct FilingOrderInputs {
    pub order: LegalFact,
    pub inputs: BTreeSet<FilingFactId>,
    pub admission: FilingAdmission,
    pub public_proof: Option<FilingPublicationProof>,
}
impl fmt::Debug for FilingOrderInputs {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FilingOrderInputs").finish_non_exhaustive()
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FilingQuery {
    pub cell: FilingCell,
    pub policy: Option<FilingVintagePolicy>,
    pub cut: QueryCut,
    pub parser: FilingExtraction,
    pub mode: FilingReadMode,
    /// A requested identity cannot bypass policy or supported availability.
    pub require_fact: Option<FilingFactId>,
}

/// Materialized only inside current disclosure authorization. No public setter
/// can turn historical reconstruction into an operational information set.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FilingSelection {
    fact: FilingFactView,
    policy: FilingVintagePolicy,
    cut: QueryCut,
    scope: FilingDecisionScope,
    mode: FilingReadMode,
    admission_witness: Digest,
    public_proof: Option<FilingPublicationProof>,
    revision_witnesses: BTreeSet<Digest>,
    order_witness: Option<Digest>,
    selection_digest: Digest,
    // The complete evidence used to choose this record remains material to any
    // derived Claim. These bindings never come back from a caller's labels.
    source_restrictions: SourceRestrictions,
    source_existence: Existence,
    admission: FilingAdmission,
    material_filing_ids: BTreeSet<FilingFactId>,
    material_legal_ids: BTreeSet<LegalFactId>,
    material_source_hashes: BTreeSet<SourceSha256>,
    material_witnesses: BTreeSet<Digest>,
    material_availability: AvailabilityTime,
    material_sequence: u64,
}
impl FilingSelection {
    pub fn fact(&self) -> &FilingFactView { &self.fact }
    pub fn policy(&self) -> &FilingVintagePolicy { &self.policy }
    pub fn cut(&self) -> &QueryCut { &self.cut }
    pub fn scope(&self) -> &FilingDecisionScope { &self.scope }
    pub const fn mode(&self) -> FilingReadMode { self.mode }
    pub const fn admission_witness(&self) -> Digest { self.admission_witness }
    pub fn public_proof(&self) -> Option<&FilingPublicationProof> { self.public_proof.as_ref() }
    pub fn revision_witnesses(&self) -> &BTreeSet<Digest> { &self.revision_witnesses }
    pub const fn order_witness(&self) -> Option<Digest> { self.order_witness }
    pub const fn selection_digest(&self) -> Digest { self.selection_digest }
    /// Exact source bytes that influenced the original guarded selection,
    /// including revision, order and publication evidence. This is an earlier
    /// disclosure, not a continuing permission: derived views recheck every
    /// retained source with project_filing_calculation before inspecting it.
    pub fn material_source_sha256s(&self) -> &BTreeSet<SourceSha256> { &self.material_source_hashes }
    pub(crate) fn source_restrictions(&self) -> &SourceRestrictions { &self.source_restrictions }
    pub(crate) fn source_existence(&self) -> &Existence { &self.source_existence }
    pub(crate) fn admission(&self) -> &FilingAdmission { &self.admission }
    pub(crate) fn material_filing_ids(&self) -> &BTreeSet<FilingFactId> { &self.material_filing_ids }
    pub(crate) fn material_legal_ids(&self) -> &BTreeSet<LegalFactId> { &self.material_legal_ids }
    pub(crate) fn material_source_hashes(&self) -> &BTreeSet<SourceSha256> { &self.material_source_hashes }
    /// Witness digests consumed by this guarded selection, including earlier
    /// vintages and publication proofs used to establish the issuer order.
    pub fn material_witnesses(&self) -> &BTreeSet<Digest> { &self.material_witnesses }
    pub(crate) const fn material_availability(&self) -> AvailabilityTime { self.material_availability }
    pub(crate) const fn material_sequence(&self) -> u64 { self.material_sequence }
    pub const fn is_hindcast(&self) -> bool { matches!(self.mode, FilingReadMode::HistoricalPublic) }
    pub fn require_operational(&self) -> Result<(), FilingQueryError> {
        if self.is_hindcast() { Err(FilingQueryError::AvailabilityLookahead) } else { Ok(()) }
    }
}

// Version and revision indices follow authority-coordinate order within each cell.
#[derive(Clone, Default)]
struct CellIndex {
    versions: Vec<usize>,
    revisions: Vec<usize>,
    order_inputs: BTreeMap<LegalFactId, usize>,
}

/// Immutable indexed projection, not a persistence acknowledgement. Rebuilding
/// from the same admitted rows is independent of input iteration order.
#[derive(Clone)]
pub struct FilingHistory {
    scope: FilingDecisionScope,
    versions: Vec<AdmittedFilingFact>,
    revisions: Vec<FilingRevision>,
    orders: Vec<FilingOrderInputs>,
    by_id: BTreeMap<FilingFactId, usize>,
    by_cell: BTreeMap<FilingCell, CellIndex>,
    orders_by_id: BTreeMap<LegalFactId, usize>,
    roots: BTreeMap<FilingFactId, FilingFactId>,
    high_water_sequence: u64,
}
impl fmt::Debug for FilingHistory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FilingHistory").finish_non_exhaustive()
    }
}
impl FilingHistory {
    pub fn from_admitted(
        scope: FilingDecisionScope, mut versions: Vec<AdmittedFilingFact>,
        mut revisions: Vec<FilingRevision>, mut orders: Vec<FilingOrderInputs>,
    ) -> Result<Self, FilingQueryError> {
        nonzero(scope.observation_policy)?;
        let total = versions.len().checked_add(revisions.len())
            .and_then(|n| n.checked_add(orders.len()))
            .ok_or(RecordError::Invalid("filing history size overflow"))?;
        if total > MAX_FILING_RECORDS { return Err(RecordError::Invalid("filing history bound").into()); }
        versions.sort_by_key(|v| v.admission.coordinate());
        revisions.sort_by_key(|v| v.admission.coordinate());
        orders.sort_by_key(|v| v.admission.coordinate());
        let mut coordinates = BTreeSet::new();
        for admission in versions.iter().map(|v| &v.admission)
            .chain(revisions.iter().map(|v| &v.admission))
            .chain(orders.iter().map(|v| &v.admission)) {
            admission.validate()?;
            if !coordinates.insert(admission.coordinate()) {
                return Err(RecordError::Invalid("duplicate filing authority coordinate").into());
            }
        }
        let high_water_sequence = coordinates.last().map_or(0, |(seq, _)| *seq);
        let mut by_id: BTreeMap<FilingFactId, usize> = BTreeMap::new();
        let mut by_cell: BTreeMap<FilingCell, CellIndex> = BTreeMap::new();
        let mut roots = BTreeMap::new();
        let mut depths = BTreeMap::new();
        let mut act_vintages = BTreeMap::new();
        for (index, version) in versions.iter().enumerate() {
            if version.fact.world() != &scope.world { return Err(RecordError::WorldMismatch.into()); }
            if !version.fact.verify_identity() { return Err(RecordError::Invalid("filing fact identity").into()); }
            validate_public_proof(version.public_proof.as_ref(), version.fact.source_sha256())?;
            let fact = &version.fact;
            if let Some(vintage) = act_vintages.insert(fact.filing_act(), fact.key().vintage)
                && vintage != fact.key().vintage {
                return Err(RecordError::Invalid("one issuer filing act cannot mint multiple vintages").into());
            }
            let (root, depth) = if let Some(previous) = fact.supersedes_extraction() {
                let previous_index = *by_id.get(previous)
                    .ok_or(RecordError::Invalid("missing or future extraction predecessor"))?;
                let predecessor = &versions[previous_index];
                if predecessor.fact.key() != fact.key()
                    || predecessor.fact.filing_act() != fact.filing_act()
                    || predecessor.fact.source_sha256() != fact.source_sha256() {
                    return Err(RecordError::Invalid("parser correction changed issuer vintage or bytes").into());
                }
                let depth = depths.get(previous).copied().unwrap_or(0_usize) + 1;
                if depth > MAX_EXTRACTION_DEPTH { return Err(RecordError::Invalid("extraction depth bound").into()); }
                (roots.get(previous).cloned().ok_or(RecordError::Invalid("extraction root"))?, depth)
            } else { (fact.id().clone(), 0) };
            if by_id.insert(fact.id().clone(), index).is_some() { return Err(RecordError::EditNotSupersede.into()); }
            roots.insert(fact.id().clone(), root); depths.insert(fact.id().clone(), depth);
            let cell = by_cell.entry(fact.key().cell.clone()).or_default();
            cell.versions.push(index);
            if cell.versions.len() > MAX_CELL_VERSIONS { return Err(RecordError::Invalid("filing cell version bound").into()); }
        }
        for (index, edge) in revisions.iter().enumerate() {
            let before = lookup(&versions, &by_id, &edge.predecessor)?;
            let after = lookup(&versions, &by_id, &edge.successor)?;
            if before.fact.key().cell != after.fact.key().cell
                || before.fact.key().vintage == after.fact.key().vintage
                || before.fact.filing_act() == after.fact.filing_act()
                || roots[&edge.predecessor] == roots[&edge.successor] {
                return Err(RecordError::Invalid("issuer revision must replace one cell with a distinct issuer vintage").into());
            }
            if before.admission.coordinate() > edge.admission.coordinate()
                || after.admission.coordinate() > edge.admission.coordinate() {
                return Err(RecordError::Invalid("revision evidence precedes its fact admission").into());
            }
            validate_public_proof(edge.public_proof.as_ref(), edge.source_sha256)?;
            let cell = by_cell.get_mut(&before.fact.key().cell)
                .ok_or(RecordError::Invalid("missing filing revision cell"))?;
            cell.revisions.push(index);
        }
        let mut orders_by_id = BTreeMap::new();
        let mut input_count = 0_usize;
        for (index, order) in orders.iter().enumerate() {
            if order.order.world() != &scope.world { return Err(RecordError::WorldMismatch.into()); }
            if order.order.record_spec().kind != LegalKind::Order || !order.order.verify_identity() {
                return Err(RecordError::Invalid("recorded filing inputs require an issuer Order").into());
            }
            if orders_by_id.insert(order.order.id(), index).is_some() { return Err(RecordError::EditNotSupersede.into()); }
            input_count = input_count.checked_add(order.inputs.len()).ok_or(RecordError::Invalid("order input bound"))?;
            if order.inputs.is_empty() || input_count > MAX_FILING_RECORDS {
                return Err(RecordError::Invalid("order input bound").into());
            }
            if let Some(proof) = &order.public_proof {
                validate_public_proof(Some(proof), proof.source_sha256)?;
                if !order.order.record_spec().provenance.sources.contains(&proof.source_sha256) {
                    return Err(RecordError::Invalid("order publication proof names other bytes").into());
                }
            }
            for id in &order.inputs {
                let version = lookup(&versions, &by_id, id)?;
                if version.admission.coordinate() > order.admission.coordinate() {
                    return Err(RecordError::Invalid("order input manifest precedes its fact admission").into());
                }
                let cell = by_cell.get_mut(&version.fact.key().cell)
                    .ok_or(RecordError::Invalid("missing filing order input cell"))?;
                if cell.order_inputs.insert(order.order.id(), by_id[id]).is_some() {
                    return Err(RecordError::Invalid("order input manifest has two facts for one cell").into());
                }
            }
        }
        Ok(Self { scope, versions, revisions, orders, by_id, by_cell, orders_by_id, roots, high_water_sequence })
    }

    /// Extension cannot add to an already published sequence: anchors cut at
    /// sequence granularity, so a later ordinal in an old sequence is an edit.
    /// Multiple events in one NEW atomic sequence remain valid.
    pub fn append_admitted(
        &self, versions: Vec<AdmittedFilingFact>, revisions: Vec<FilingRevision>,
        orders: Vec<FilingOrderInputs>,
    ) -> Result<Self, FilingQueryError> {
        if versions.iter().map(|v| &v.admission)
            .chain(revisions.iter().map(|v| &v.admission))
            .chain(orders.iter().map(|v| &v.admission))
            .any(|a| a.sequence <= self.high_water_sequence) {
            return Err(RecordError::EditNotSupersede.into());
        }
        let mut all_versions = self.versions.clone(); all_versions.extend(versions);
        let mut all_revisions = self.revisions.clone(); all_revisions.extend(revisions);
        let mut all_orders = self.orders.clone(); all_orders.extend(orders);
        Self::from_admitted(self.scope.clone(), all_versions, all_revisions, all_orders)
    }

    /// Current disclosure wraps values and diagnostics. Original-decider
    /// availability never grants the current reader access, and the current
    /// viewer's access never changes the original decision's information set.
    pub fn project(
        &self, query: &FilingQuery, context: &ViewContext<'_>,
    ) -> Result<Projected<Result<FilingSelection, FilingQueryError>>, ClaimError> {
        // Request-only schema errors reveal no record existence.
        let Some(policy) = query.policy.as_ref() else {
            return Ok(Projected::Visible(Err(FilingQueryError::VintageUnspecified)));
        };
        let at = match policy { FilingVintagePolicy::LatestAsKnownAt(at) => *at, _ => query.cut.at() };
        if at > query.cut.at() { return Ok(Projected::Visible(Err(FilingQueryError::AvailabilityLookahead))); }
        let order = match policy {
            FilingVintagePolicy::AsUsedBy(id) => self.orders_by_id.get(id).map(|index| &self.orders[*index])
                .filter(|order| order.admission.sequence <= query.cut.sequence()),
            _ => None,
        };
        let cell = self.by_cell.get(&query.cell);
        let order_input = order.and_then(|o| self.order_input(o, &query.cell));
        let versions: Vec<_> = cell.into_iter().flat_map(|cell| &cell.versions)
            .map(|index| &self.versions[*index])
            .take_while(|v| v.admission.sequence <= query.cut.sequence())
            .filter(|v| {
                let forced = query.require_fact.as_ref() == Some(v.fact.id());
                let selected_policy = match policy {
                    FilingVintagePolicy::AsOriginallyFiled => v.fact.key().vintage == FilingVintage::OriginallyFiled,
                    FilingVintagePolicy::LatestAsKnownAt(_) => true,
                    FilingVintagePolicy::AsUsedBy(_) => order.is_none() || order_input == Some(v.fact.id()),
                };
                forced || (selected_policy && available(&v.admission, v.public_proof.as_ref(), query.mode, at))
            }).collect();
        if versions.is_empty() { return guard(None, context, || Err(FilingQueryError::NoFactInDomain)); }
        let revision_rows = self.relevant_revisions(query, &versions, at);
        let mut label = Label::public();
        let mut rights = RightsManifest::new([])?;
        for version in &versions {
            if join_restrictions(&mut label, &mut rights, version.fact.label(), version.fact.rights()).is_err()
                || join_evidence(&mut label, &mut rights, &version.admission, version.public_proof.as_ref(), query.mode).is_err() {
                return Ok(Projected::NotFound);
            }
        }
        for edge in &revision_rows {
            if join_evidence(&mut label, &mut rights, &edge.admission, edge.public_proof.as_ref(), query.mode).is_err() {
                return Ok(Projected::NotFound);
            }
        }
        if let Some(order) = order {
            let spec = order.order.record_spec();
            if join_restrictions(&mut label, &mut rights, &spec.confidentiality, &spec.rights).is_err()
                || join_evidence(&mut label, &mut rights, &order.admission, order.public_proof.as_ref(), query.mode).is_err() {
                return Ok(Projected::NotFound);
            }
        }
        let fingerprint = match self.fingerprint(query, &versions, &revision_rows, order) {
            Ok(digest) => digest, Err(_) => return Ok(Projected::NotFound),
        };
        let output = GuardedOutput {
            world: &self.scope.world, label: &label, existence: &Existence::ContentOnly,
            digest: fingerprint, rights: &rights,
        };
        guard(Some(output), context, || {
            guard_typed_record(context)?;
            self.select(query, &versions, &revision_rows, order, output, context)
        })
    }

    /// Keep evidence on paths between eligible roots, including paths through
    /// unavailable payloads. A future-only successor or an unrelated component
    /// cannot change the answer, its restrictions or its fingerprint. The
    /// intermediate payloads themselves are never selected or disclosed.
    fn relevant_revisions(
        &self, query: &FilingQuery, versions: &[&AdmittedFilingFact], at: Instant,
    ) -> Vec<&FilingRevision> {
        if !matches!(&query.policy, Some(FilingVintagePolicy::LatestAsKnownAt(_))) {
            return Vec::new();
        }
        let eligible: BTreeSet<_> = versions.iter()
            .filter(|v| available(&v.admission, v.public_proof.as_ref(), query.mode, at))
            .map(|v| self.roots[v.fact.id()].clone()).collect();
        // Admission requires both endpoints to belong to this cell and precede
        // their edge. A revision inside the cut therefore has anchored endpoints.
        let rows: Vec<_> = self.by_cell.get(&query.cell).into_iter()
            .flat_map(|cell| &cell.revisions).map(|index| &self.revisions[*index])
            .take_while(|edge| edge.admission.sequence <= query.cut.sequence())
            .filter(|edge| available(&edge.admission, edge.public_proof.as_ref(), query.mode, at))
            .collect();
        let mut forward: BTreeMap<FilingFactId, BTreeSet<FilingFactId>> = BTreeMap::new();
        let mut reverse: BTreeMap<FilingFactId, BTreeSet<FilingFactId>> = BTreeMap::new();
        for edge in &rows {
            let before = &self.roots[&edge.predecessor];
            let after = &self.roots[&edge.successor];
            forward.entry(before.clone()).or_default().insert(after.clone());
            reverse.entry(after.clone()).or_default().insert(before.clone());
        }
        let downstream = graph_reachable(eligible.iter(), &forward);
        let upstream = graph_reachable(eligible.iter(), &reverse);
        rows.into_iter().filter(|edge|
            downstream.contains(&self.roots[&edge.predecessor])
                && upstream.contains(&self.roots[&edge.successor])
        ).collect()
    }

    fn select(
        &self, query: &FilingQuery, versions: &[&AdmittedFilingFact],
        revisions: &[&FilingRevision], order: Option<&FilingOrderInputs>,
        output: GuardedOutput<'_>, context: &ViewContext<'_>,
    ) -> Result<FilingSelection, FilingQueryError> {
        let policy = query.policy.as_ref().ok_or(FilingQueryError::VintageUnspecified)?;
        let at = match policy { FilingVintagePolicy::LatestAsKnownAt(at) => *at, _ => query.cut.at() };
        let eligible: Vec<_> = versions.iter().copied()
            .filter(|v| available(&v.admission, v.public_proof.as_ref(), query.mode, at)).collect();
        if let Some(id) = &query.require_fact {
            let forced = versions.iter().find(|v| v.fact.id() == id).ok_or(FilingQueryError::AvailabilityLookahead)?;
            if !available(&forced.admission, forced.public_proof.as_ref(), query.mode, at) {
                return Err(FilingQueryError::AvailabilityLookahead);
            }
            if forced.fact.extraction() != &query.parser { return Err(FilingQueryError::Conflicted); }
        }
        let mut witnesses = BTreeSet::new();
        let selected = match policy {
            FilingVintagePolicy::AsUsedBy(_) => {
                let order = order.ok_or(FilingQueryError::AvailabilityLookahead)?;
                if !available(&order.admission, order.public_proof.as_ref(), query.mode, at) {
                    return Err(FilingQueryError::AvailabilityLookahead);
                }
                let id = self.order_input(order, &query.cell).ok_or(FilingQueryError::NoFactInDomain)?;
                let selected = eligible.iter().copied().find(|v| v.fact.id() == id)
                    .ok_or(FilingQueryError::AvailabilityLookahead)?;
                if selected.fact.extraction() != &query.parser { return Err(FilingQueryError::NoFactInDomain); }
                selected
            }
            FilingVintagePolicy::AsOriginallyFiled | FilingVintagePolicy::LatestAsKnownAt(_) => {
                let candidates: Vec<_> = eligible.iter().copied().filter(|v|
                    !matches!(policy, FilingVintagePolicy::AsOriginallyFiled)
                        || v.fact.key().vintage == FilingVintage::OriginallyFiled
                ).collect();
                if candidates.is_empty() { return Err(FilingQueryError::NoFactInDomain); }
                let mut by_root: BTreeMap<FilingFactId, Vec<&AdmittedFilingFact>> = BTreeMap::new();
                for candidate in candidates {
                    by_root.entry(self.roots[candidate.fact.id()].clone()).or_default().push(candidate);
                }
                let mut nodes: BTreeSet<_> = by_root.keys().cloned().collect();
                let mut edges: BTreeMap<FilingFactId, BTreeSet<FilingFactId>> = BTreeMap::new();
                for edge in revisions {
                    let before = &self.roots[&edge.predecessor];
                    let after = &self.roots[&edge.successor];
                    nodes.insert(before.clone()); nodes.insert(after.clone());
                    edges.entry(before.clone()).or_default().insert(after.clone());
                    witnesses.insert(edge.admission.witness);
                }
                if graph_has_cycle(nodes.iter(), &edges) { return Err(FilingQueryError::Conflicted); }
                // Every retained outgoing path reaches an eligible root. In
                // this acyclic graph, an eligible root with no outgoing edge
                // is therefore maximal even if other payloads are unavailable.
                let maximal: Vec<_> = by_root.iter().filter(|(id, _)|
                    edges.get(*id).is_none_or(BTreeSet::is_empty)
                ).map(|(_, v)| v).collect();
                if maximal.len() != 1 { return Err(FilingQueryError::Conflicted); }
                // Order issuer vintages BEFORE choosing the pinned parser.
                // Missing extraction of a newer vintage must not resurrect an
                // old value, particularly when the issuer withdrew that value.
                self.latest_extraction(maximal[0], &query.parser)?
            }
        };
        if query.require_fact.as_ref().is_some_and(|id| selected.fact.id() != id) { return Err(FilingQueryError::Conflicted); }
        let mut material_availability = selected.admission.available_to_decider;
        let mut material_sequence = selected.admission.sequence;
        for admission in versions.iter().map(|version| &version.admission)
            .chain(revisions.iter().map(|edge| &edge.admission))
            .chain(order.map(|order| &order.admission)) {
            material_availability = later_availability(material_availability, admission.available_to_decider)?;
            material_sequence = material_sequence.max(admission.sequence);
        }
        let material_filing_ids = versions.iter().map(|version| version.fact.id().clone()).collect();
        let mut material_legal_ids: BTreeSet<_> = versions.iter().map(|version| version.fact.filing_act()).collect();
        let mut material_source_hashes: BTreeSet<_> = versions.iter().map(|version| version.fact.source_sha256()).collect();
        let mut material_witnesses: BTreeSet<_> = versions.iter().map(|version| version.admission.witness).collect();
        for edge in revisions {
            material_source_hashes.insert(edge.source_sha256);
            material_witnesses.insert(edge.admission.witness);
        }
        if let Some(order) = order {
            material_legal_ids.insert(order.order.id());
            material_source_hashes.extend(order.order.record_spec().provenance.sources.iter().copied());
            material_witnesses.insert(order.admission.witness);
        }
        if query.mode == FilingReadMode::HistoricalPublic {
            for proof in versions.iter().filter_map(|version| version.public_proof.as_ref())
                .chain(revisions.iter().filter_map(|edge| edge.public_proof.as_ref()))
                .chain(order.and_then(|order| order.public_proof.as_ref())) {
                material_source_hashes.insert(proof.source_sha256);
                material_witnesses.insert(proof.witness);
            }
        }
        // The typed selection always requires every material source's rights.
        // Only the winning payload is rendered, so match the direct and cached
        // read rules before exposing its source token.
        crate::filing::guard_filing_payload(context, output.rights, selected.fact.contains_free_text())?;
        let source_restrictions = SourceRestrictions { label: output.label.clone(), rights: output.rights.clone() };
        Ok(FilingSelection {
            fact: selected.fact.view()?, policy: policy.clone(), cut: query.cut.clone(),
            scope: self.scope.clone(), mode: query.mode, admission_witness: selected.admission.witness,
            public_proof: if query.mode == FilingReadMode::HistoricalPublic { selected.public_proof.clone() } else { None },
            revision_witnesses: witnesses, order_witness: order.map(|v| v.admission.witness), selection_digest: output.digest,
            source_restrictions, source_existence: Existence::ContentOnly, admission: selected.admission.clone(),
            material_filing_ids, material_legal_ids, material_source_hashes, material_witnesses,
            material_availability, material_sequence,
        })
    }

    fn order_input(&self, order: &FilingOrderInputs, cell: &FilingCell) -> Option<&FilingFactId> {
        let index = self.by_cell.get(cell)?.order_inputs.get(&order.order.id())?;
        Some(self.versions[*index].fact.id())
    }

    fn latest_extraction<'a>(
        &self, versions: &[&'a AdmittedFilingFact], parser: &FilingExtraction,
    ) -> Result<&'a AdmittedFilingFact, FilingQueryError> {
        // The last matching extraction is the unique maximal one exactly when
        // its chain contains all earlier matches. Admission orders parents before
        // children, so one reverse pass suffices even with unavailable intermediates.
        let mut matches = versions.iter().copied().rev().filter(|v| v.fact.extraction() == parser);
        let latest = matches.next().ok_or(FilingQueryError::NoFactInDomain)?;
        let mut predecessor = latest.fact.supersedes_extraction();
        for earlier in matches {
            loop {
                let id = predecessor.ok_or(FilingQueryError::Conflicted)?;
                predecessor = self.versions[self.by_id[id]].fact.supersedes_extraction();
                if id == earlier.fact.id() { break; }
            }
        }
        Ok(latest)
    }

    fn fingerprint(
        &self, query: &FilingQuery, versions: &[&AdmittedFilingFact],
        revisions: &[&FilingRevision], order: Option<&FilingOrderInputs>,
    ) -> Result<Digest, RecordError> {
        let mut out = Canonical::new(b"fpline.filing-selection/1\0");
        out.text(&self.scope.world.to_string()); out.text(self.scope.context.as_str());
        out.text(self.scope.principal.as_str()); out.digest(self.scope.observation_policy);
        out.text(query.cut.anchor().as_str()); out.u64(query.cut.sequence()); out.i64(query.cut.at().unix_seconds());
        out.tag(if query.mode == FilingReadMode::Operational { 0 } else { 1 });
        out.text(query.parser.parser.as_str()); out.text(query.parser.parser_version.as_str());
        match &query.policy {
            None => out.tag(0), Some(FilingVintagePolicy::AsOriginallyFiled) => out.tag(1),
            Some(FilingVintagePolicy::LatestAsKnownAt(at)) => { out.tag(2); out.i64(at.unix_seconds()); }
            Some(FilingVintagePolicy::AsUsedBy(id)) => { out.tag(3); out.digest(id.digest()); }
        }
        out.optional_text(query.require_fact.as_ref().map(FilingFactId::as_str));
        out.count(versions.len());
        for version in versions {
            out.digest(version.fact.digest()); version.admission.encode(&mut out);
            encode_proof(&mut out, version.public_proof.as_ref(), query.mode);
        }
        out.count(revisions.len());
        for edge in revisions {
            out.text(edge.predecessor.as_str()); out.text(edge.successor.as_str());
            out.raw(edge.source_sha256.as_bytes()); edge.admission.encode(&mut out);
            encode_proof(&mut out, edge.public_proof.as_ref(), query.mode);
        }
        out.boolean(order.is_some());
        if let Some(order) = order {
            out.digest(order.order.id().digest()); order.admission.encode(&mut out);
            encode_proof(&mut out, order.public_proof.as_ref(), query.mode);
            // The Order and admission evidence bind the input manifest. Only
            // this cell's input is consumed and disclosure-authorized here;
            // unrelated private input identities must not affect its digest.
            let input = self.order_input(order, &query.cell);
            out.optional_text(input.map(FilingFactId::as_str));
        }
        Ok(hash(&out.finish()?))
    }
}
/// The complete evidence becomes available only after both inputs. An unknown
/// input never supplies a fabricated event time.
pub(crate) fn later_availability(
    left: AvailabilityTime, right: AvailabilityTime,
) -> Result<AvailabilityTime, RecordError> {
    match (left, right) {
        (AvailabilityTime::Supported(left), AvailabilityTime::Supported(right)) =>
            SupportedTime::new(left.earliest().max(right.earliest()), left.latest().max(right.latest()))
                .map(AvailabilityTime::Supported)
                .map_err(|_| RecordError::Invalid("combined filing availability")),
        _ => Ok(AvailabilityTime::Unknown),
    }
}
fn lookup<'a>(
    versions: &'a [AdmittedFilingFact], ids: &BTreeMap<FilingFactId, usize>, id: &FilingFactId,
) -> Result<&'a AdmittedFilingFact, RecordError> {
    let index = ids.get(id).ok_or(RecordError::Invalid("unknown filing fact reference"))?;
    Ok(&versions[*index])
}
fn validate_public_proof(proof: Option<&FilingPublicationProof>, source: SourceSha256) -> Result<(), RecordError> {
    if let Some(proof) = proof {
        nonzero(proof.witness)?;
        if proof.source_sha256 != source { return Err(RecordError::Invalid("publication proof names other source bytes")); }
    }
    Ok(())
}
fn available(admission: &FilingAdmission, proof: Option<&FilingPublicationProof>, mode: FilingReadMode, at: Instant) -> bool {
    match mode {
        FilingReadMode::Operational => admission.available_to_decider.available_by(at),
        FilingReadMode::HistoricalPublic => proof.is_some_and(|proof| proof.public_at.available_by(at)),
    }
}
fn encode_proof(out: &mut Canonical, proof: Option<&FilingPublicationProof>, mode: FilingReadMode) {
    // Unused private proof metadata cannot influence an operational fingerprint.
    if mode == FilingReadMode::HistoricalPublic {
        out.boolean(proof.is_some()); if let Some(proof) = proof { proof.encode(out); }
    }
}
fn join_restrictions(label: &mut Label, rights: &mut RightsManifest, other_label: &Label, other_rights: &RightsManifest) -> Result<(), ClaimError> {
    *label = label.join(other_label)?; *rights = rights.join(other_rights)?; Ok(())
}
fn join_evidence(
    label: &mut Label, rights: &mut RightsManifest, admission: &FilingAdmission,
    proof: Option<&FilingPublicationProof>, mode: FilingReadMode,
) -> Result<(), ClaimError> {
    join_restrictions(label, rights, &admission.restrictions.label, &admission.restrictions.rights)?;
    if mode == FilingReadMode::HistoricalPublic && let Some(proof) = proof {
        join_restrictions(label, rights, &proof.restrictions.label, &proof.restrictions.rights)?;
    }
    Ok(())
}
fn graph_reachable<'a>(
    seeds: impl Iterator<Item = &'a FilingFactId>, edges: &BTreeMap<FilingFactId, BTreeSet<FilingFactId>>,
) -> BTreeSet<FilingFactId> {
    let mut reached = BTreeSet::new();
    let mut pending: Vec<_> = seeds.cloned().collect();
    while let Some(id) = pending.pop() {
        if reached.insert(id.clone()) && let Some(targets) = edges.get(&id) {
            pending.extend(targets.iter().cloned());
        }
    }
    reached
}
fn graph_has_cycle<'a>(
    nodes: impl Iterator<Item = &'a FilingFactId>, edges: &BTreeMap<FilingFactId, BTreeSet<FilingFactId>>,
) -> bool {
    let mut incoming: BTreeMap<_, usize> = nodes.cloned().map(|id| (id, 0)).collect();
    for targets in edges.values() { for target in targets { if let Some(n) = incoming.get_mut(target) { *n += 1; } } }
    let mut ready: Vec<_> = incoming.iter().filter(|(_, n)| **n == 0).map(|(id, _)| id.clone()).collect();
    let mut visited = 0;
    while let Some(id) = ready.pop() {
        visited += 1;
        if let Some(targets) = edges.get(&id) {
            for target in targets {
                if let Some(n) = incoming.get_mut(target) { *n -= 1; if *n == 0 { ready.push(target.clone()); } }
            }
        }
    }
    visited != incoming.len()
}
macro_rules! exact_filing_outputs {
    ($($name:ty),+ $(,)?) => {$(
        impl fpline_units::ClassifiedOutput for $name {
            const OUTPUT_CLASS: fpline_units::OutputClass = fpline_units::OutputClass::Exact;
        }
    )+};
}
exact_filing_outputs!(
    FilingQueryError, FilingVintagePolicy, FilingReadMode, FilingDecisionScope,
    FilingAdmission, FilingPublicationProof, AdmittedFilingFact, FilingRevision,
    FilingOrderInputs, FilingQuery, FilingSelection, FilingHistory,
);
