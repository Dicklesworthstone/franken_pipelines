//! Typed numerical source lineage. A filing identity is never rewritten as a
//! Claim identity. Only the guarded filing bridge can construct a filing source;
//! its original decision, concept admission and immutable taint remain attached
//! through numerical execution and later content-addressed Claim construction.
use crate::{
    ClaimError, ClaimInput, Existence, FilingAdmission, FilingDecisionScope,
    FilingFactId, FilingIntervalTotalAdmission, FilingReadMode, FilingSelection,
    FilingVintagePolicy, LegalFactId, Purpose, QueryCut, RecordError, RefusalCode,
    RenderMetadata, SourceRestrictions, SourceSha256, MAX_SUPPORT_CELLS,
};
use crate::error::refuse;
use crate::record::{Canonical, bound, nonzero, put_availability, put_existence};
use fpline_time::AvailabilityTime;
use fpline_units::{ClaimId, ClassifiedOutput, Digest, OutputClass, WorldId};
use std::collections::BTreeSet;

/// The actual immutable source family, independent of its rendered metadata.
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum NumericSourceId {
    Claim(ClaimId),
    Filing(FilingFactId),
}
impl NumericSourceId {
    pub fn as_claim(&self) -> Option<&ClaimId> {
        match self { Self::Claim(id) => Some(id), Self::Filing(_) => None }
    }
    pub fn as_filing(&self) -> Option<&FilingFactId> {
        match self { Self::Filing(id) => Some(id), Self::Claim(_) => None }
    }
    pub fn as_str(&self) -> &str {
        match self { Self::Claim(id) => id.as_str(), Self::Filing(id) => id.as_str() }
    }
}
impl From<ClaimId> for NumericSourceId {
    fn from(id: ClaimId) -> Self { Self::Claim(id) }
}

/// Source display metadata and, for a filing, the exact guarded selection used.
/// The source map is the only lineage map; transforms and weighted input lists
/// refer to its typed keys rather than maintaining a parallel citation channel.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NumericSourceMetadata {
    render: RenderMetadata,
    filing: Option<FilingSourceRef>,
}
impl NumericSourceMetadata {
    pub fn render(&self) -> &RenderMetadata { &self.render }
    pub fn vintage(&self) -> &str { self.render.vintage() }
    pub fn uncertainty(&self) -> &str { self.render.uncertainty() }
    pub fn filing(&self) -> Option<&FilingSourceRef> { self.filing.as_ref() }
    pub(super) fn claim(render: RenderMetadata) -> Self { Self { render, filing: None } }
    pub(super) fn selected(render: RenderMetadata, filing: FilingSourceRef) -> Self {
        Self { render, filing: Some(filing) }
    }
    pub(super) fn material_size(&self) -> Result<usize, ClaimError> {
        self.filing.as_ref().map_or(Ok(1), FilingSourceRef::material_size)
    }
}

/// Immutable source-owner evidence retained by an executable filing leaf.
/// This is a receipt of an operational selection, not an authentication API or
/// a license grant. Getters expose only metadata already released by the
/// numerical rendering guard; construction is private to the filing bridge.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FilingSourceRef {
    id: FilingFactId,
    digest: Digest,
    source_sha256: SourceSha256,
    filing_act: LegalFactId,
    selection_digest: Digest,
    cut: QueryCut,
    scope: FilingDecisionScope,
    policy: FilingVintagePolicy,
    mode: FilingReadMode,
    admission: FilingAdmission,
    total_admission: FilingIntervalTotalAdmission,
    material_availability: AvailabilityTime,
    material_sequence: u64,
    material_filing_ids: BTreeSet<FilingFactId>,
    material_legal_ids: BTreeSet<LegalFactId>,
    material_source_hashes: BTreeSet<SourceSha256>,
    material_witnesses: BTreeSet<Digest>,
    restrictions: SourceRestrictions,
    existence: Existence,
}
impl FilingSourceRef {
    pub fn id(&self) -> &FilingFactId { &self.id }
    pub const fn digest(&self) -> Digest { self.digest }
    pub const fn source_sha256(&self) -> SourceSha256 { self.source_sha256 }
    pub const fn filing_act(&self) -> LegalFactId { self.filing_act }
    pub const fn selection_digest(&self) -> Digest { self.selection_digest }
    pub fn cut(&self) -> &QueryCut { &self.cut }
    pub fn scope(&self) -> &FilingDecisionScope { &self.scope }
    pub fn world(&self) -> &WorldId { &self.scope.world }
    pub fn policy(&self) -> &FilingVintagePolicy { &self.policy }
    pub const fn mode(&self) -> FilingReadMode { self.mode }
    pub fn admission(&self) -> &FilingAdmission { &self.admission }
    pub fn total_admission(&self) -> &FilingIntervalTotalAdmission { &self.total_admission }
    /// The selected information set and concept mapping must both have arrived.
    /// Publication and a later derived record's collection clock do not replace
    /// this original-decider availability.
    pub const fn material_availability(&self) -> AvailabilityTime { self.material_availability }
    pub const fn material_sequence(&self) -> u64 { self.material_sequence }
    pub fn material_filing_ids(&self) -> &BTreeSet<FilingFactId> { &self.material_filing_ids }
    pub fn material_legal_ids(&self) -> &BTreeSet<LegalFactId> { &self.material_legal_ids }
    pub fn material_source_hashes(&self) -> &BTreeSet<SourceSha256> { &self.material_source_hashes }
    pub fn material_witnesses(&self) -> &BTreeSet<Digest> { &self.material_witnesses }
    pub fn restrictions(&self) -> &SourceRestrictions { &self.restrictions }
    pub fn existence(&self) -> &Existence { &self.existence }

    pub(super) fn from_selection(
        selection: &FilingSelection, total: &FilingIntervalTotalAdmission,
        input: &ClaimInput,
    ) -> Result<Self, ClaimError> {
        let fact = selection.fact();
        let parts = input.parts();
        if selection.mode() != FilingReadMode::Operational {
            return Err(refuse(RefusalCode::AvailabilityLookahead, "INV-CORE-19",
                "a historical reconstruction cannot become an operational numeric source"));
        }
        if fact.world() != &parts.world || &selection.scope().world != &parts.world {
            return Err(refuse(RefusalCode::WorldMismatch, "NL-2", "filing numerical source world mismatch"));
        }
        if parts.state.cut() != selection.cut() {
            return Err(refuse(RefusalCode::AvailabilityLookahead, "INV-CORE-19",
                "a filing numerical source must retain its original decision cut"));
        }
        if parts.evidence != fact.evidence(Purpose::AsFiled, fact.reporting_scope().clone()) {
            return Err(refuse(RefusalCode::Laundering, "INV-RB-01",
                "filing numerical evidence must retain the actual as-filed proposition"));
        }
        let map = &total.admission;
        if total.fact != *fact.id() || map.sequence == 0
            || map.witness.as_bytes().iter().all(|byte| *byte == 0) {
            return Err(ClaimError::invalid("filing_interval_total", "missing or mismatched concept admission"));
        }
        let selected_at = match selection.policy() {
            FilingVintagePolicy::LatestAsKnownAt(at) => *at,
            _ => selection.cut().at(),
        };
        if map.sequence > selection.cut().sequence()
            || !map.available_to_decider.available_by(selected_at)
            || selection.material_sequence() > selection.cut().sequence()
            || !selection.material_availability().available_by(selected_at) {
            return Err(refuse(RefusalCode::AvailabilityLookahead, "INV-CORE-19",
                "the interval-total concept admission was unavailable at the original decision"));
        }
        let count = [
            selection.material_filing_ids().len(), selection.material_legal_ids().len(),
            selection.material_source_hashes().len(), selection.material_witnesses().len(), 2,
        ].into_iter().try_fold(0_usize, |sum, n| sum.checked_add(n).ok_or(ClaimError::Arithmetic))?;
        if count > MAX_SUPPORT_CELLS {
            return Err(ClaimError::invalid("numeric_sources", "too many material filing dependencies"));
        }
        if !selection.material_filing_ids().contains(fact.id())
            || !selection.material_legal_ids().contains(&fact.filing_act())
            || !selection.material_source_hashes().contains(&fact.source_sha256())
            || !selection.material_witnesses().contains(&selection.admission().witness) {
            return Err(ClaimError::invalid("numeric_sources", "incomplete selected filing lineage"));
        }
        let restrictions = SourceRestrictions {
            label: selection.source_restrictions().label.join(&map.restrictions.label)?,
            rights: selection.source_restrictions().rights.join(&map.restrictions.rights)?,
        };
        let mut material_witnesses = selection.material_witnesses().clone();
        material_witnesses.insert(map.witness);
        let material_availability = join_availability(
            selection.material_availability(), map.available_to_decider,
        )?;
        Ok(Self {
            id: fact.id().clone(), digest: fact.digest(), source_sha256: fact.source_sha256(),
            filing_act: fact.filing_act(), selection_digest: selection.selection_digest(),
            cut: selection.cut().clone(), scope: selection.scope().clone(),
            policy: selection.policy().clone(), mode: selection.mode(),
            admission: selection.admission().clone(), total_admission: total.clone(),
            material_availability, material_sequence: selection.material_sequence().max(map.sequence),
            material_filing_ids: selection.material_filing_ids().clone(),
            material_legal_ids: selection.material_legal_ids().clone(),
            material_source_hashes: selection.material_source_hashes().clone(),
            material_witnesses, restrictions, existence: selection.source_existence().clone(),
        })
    }

    fn material_size(&self) -> Result<usize, ClaimError> {
        [1, self.material_filing_ids.len(), self.material_legal_ids.len(),
            self.material_source_hashes.len(), self.material_witnesses.len()]
            .into_iter().try_fold(0_usize, |sum, n| sum.checked_add(n).ok_or(ClaimError::Arithmetic))
    }

    /// A new derived record may be available later, or remain unknown. It
    /// cannot assign an earlier clock to this already bound information set.
    pub(crate) fn require_availability(&self, claimed: AvailabilityTime) -> Result<(), RecordError> {
        let allowed = match (self.material_availability, claimed) {
            (_, AvailabilityTime::Unknown) => true,
            (AvailabilityTime::Unknown, AvailabilityTime::Supported(_)) => false,
            (AvailabilityTime::Supported(source), AvailabilityTime::Supported(derived)) =>
                derived.earliest() >= source.earliest() && derived.latest() >= source.latest(),
        };
        if allowed { Ok(()) } else {
            Err(refuse(RefusalCode::AvailabilityLookahead, "INV-CORE-19",
                "derived Claim availability precedes its material filing evidence").into())
        }
    }

    /// Only Claim v2 calls this encoder; all Claim-only v1 bytes are unchanged.
    pub(crate) fn encode(&self, out: &mut Canonical) -> Result<(), RecordError> {
        nonzero(self.digest)?; nonzero(self.selection_digest)?;
        out.digest(self.digest); out.raw(self.source_sha256.as_bytes());
        out.digest(self.filing_act.digest()); out.digest(self.selection_digest);
        out.text(self.cut.anchor().as_str()); out.u64(self.cut.sequence());
        out.i64(self.cut.at().unix_seconds());
        out.text(&self.scope.world.to_string()); out.text(self.scope.context.as_str());
        out.text(self.scope.principal.as_str()); out.digest(self.scope.observation_policy);
        match &self.policy {
            FilingVintagePolicy::AsOriginallyFiled => out.tag(0),
            FilingVintagePolicy::LatestAsKnownAt(at) => { out.tag(1); out.i64(at.unix_seconds()); }
            FilingVintagePolicy::AsUsedBy(order) => { out.tag(2); out.digest(order.digest()); }
        }
        out.tag(match self.mode { FilingReadMode::Operational => 0, FilingReadMode::HistoricalPublic => 1 });
        encode_admission(out, &self.admission);
        out.text(self.total_admission.fact.as_str());
        encode_admission(out, &self.total_admission.admission);
        put_availability(out, self.material_availability); out.u64(self.material_sequence);
        bound(self.material_filing_ids.len())?; out.count(self.material_filing_ids.len());
        for id in &self.material_filing_ids { out.text(id.as_str()); }
        bound(self.material_legal_ids.len())?; out.count(self.material_legal_ids.len());
        for id in &self.material_legal_ids { out.digest(id.digest()); }
        bound(self.material_source_hashes.len())?; out.count(self.material_source_hashes.len());
        for source in &self.material_source_hashes { out.raw(source.as_bytes()); }
        bound(self.material_witnesses.len())?; out.count(self.material_witnesses.len());
        for witness in &self.material_witnesses { out.digest(*witness); }
        out.blob(&self.restrictions.label.canonical_bytes());
        out.blob(&self.restrictions.rights.canonical_bytes());
        put_existence(out, &self.existence);
        Ok(())
    }
}

fn encode_admission(out: &mut Canonical, admission: &FilingAdmission) {
    out.u64(admission.sequence); out.u64(u64::from(admission.ordinal));
    put_availability(out, admission.available_to_decider); out.digest(admission.witness);
    out.blob(&admission.restrictions.label.canonical_bytes());
    out.blob(&admission.restrictions.rights.canonical_bytes());
}

fn join_availability(a: AvailabilityTime, b: AvailabilityTime) -> Result<AvailabilityTime, ClaimError> {
    match (a, b) {
        (AvailabilityTime::Supported(a), AvailabilityTime::Supported(b)) =>
            Ok(AvailabilityTime::Supported(fpline_time::SupportedTime::new(
                a.earliest().max(b.earliest()), a.latest().max(b.latest()),
            )?)),
        _ => Ok(AvailabilityTime::Unknown),
    }
}

impl ClassifiedOutput for NumericSourceId { const OUTPUT_CLASS: OutputClass = OutputClass::Exact; }
impl ClassifiedOutput for NumericSourceMetadata { const OUTPUT_CLASS: OutputClass = OutputClass::Exact; }
impl ClassifiedOutput for FilingSourceRef { const OUTPUT_CLASS: OutputClass = OutputClass::Exact; }
