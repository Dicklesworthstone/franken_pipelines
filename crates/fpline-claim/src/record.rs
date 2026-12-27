//! Immutable, content-addressed numeric Claim records.
//!
//! This is an in-memory record boundary. It neither commits authority nor
//! authenticates the source-owner handoffs. Canonical bytes stay private:
//! disclosure uses the current lane policy and the existing numerical G-EXEC
//! gate. Claim-only source graphs retain the v1 body. Filing-bearing graphs use
//! v2 and bind their typed source identities, original selection and concept
//! admissions. Distribution/category payloads need their own typed encoders.
use crate::{
    BlockingAxis, Calibration, CalibrationRecord, ClaimError, ClaimInput,
    ClaimState, Color, Conflict, Coverage, DataOrigin, Dimension, Evidence,
    EvidenceClass, FilingFactId, Finality, Freshness, GateDisposition, InputRole, Knowledge,
    Label, NumericClaim, NumericProposition, NumericSeriesView, NumericSourceId,
    NumericSourceMetadata, NumericTransform,
    Observability, Purpose, QualificationRestriction, Rendered,
    ScopeId, ScalarSemantics, StaleReason, Support, SupportCell,
    TemporalResolution, TransformId, UseRequest, Visibility,
    Existence, GuardedOutput, Projected, RightsManifest, ViewContext, guard,
    render_numeric_series,
};
use crate::legal::LegalFactId;
use fpline_time::{
    AvailabilityTime, QuadTemporalStamp, SupportedTime, TimeEvidence,
    TimeInterval, TimeSource,
};
use fpline_units::{ClaimId, Digest, HvBasis, Rational, RuntimeId, WaterBasis, WorldId, hash};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

mod archive;
mod replay;

pub const MAX_RECORD_BYTES: usize = 16 * 1024 * 1024;
pub const MAX_RECORD_ITEMS: usize = 100_000;
const MAX_TEXT: usize = 4096;

/// Refusal identities are the existing plan registry identities. Invalid
/// structural input is distinct from a semantic refusal.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum RecordError {
    Invalid(&'static str),
    Input(ClaimError),
    EditNotSupersede,
    WorldMismatch,
    LegalStatusInsufficient,
    StaleAnchor,
}
impl RecordError {
    pub const fn refusal_code(&self) -> Option<u16> {
        match self {
            Self::EditNotSupersede => Some(108),
            Self::WorldMismatch => Some(305),
            Self::LegalStatusInsufficient => Some(222),
            Self::StaleAnchor => Some(561),
            Self::Input(ClaimError::Refused(r)) => Some(r.code.number()),
            _ => None,
        }
    }
    pub const fn exit_code(&self) -> u8 {
        match self {
            Self::WorldMismatch => 7,
            Self::StaleAnchor => 6,
            Self::Input(ClaimError::Refused(r)) => r.code.exit_code(),
            _ => 3,
        }
    }
}
impl fmt::Display for RecordError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(reason) => write!(f, "invalid record: {reason}"),
            Self::Input(error) => error.fmt(f),
            Self::EditNotSupersede => f.write_str("108 EditNotSupersede"),
            Self::WorldMismatch => f.write_str("305 WorldMismatch"),
            Self::LegalStatusInsufficient => f.write_str("222 LegalStatusInsufficient"),
            Self::StaleAnchor => f.write_str("561 StaleAnchor"),
        }
    }
}
impl std::error::Error for RecordError {}
impl From<ClaimError> for RecordError {
    fn from(value: ClaimError) -> Self { Self::Input(value) }
}

/// A SHA-256 source reference, distinct from the BLAKE3 content identity.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct SourceSha256(Digest);
impl SourceSha256 {
    pub fn parse_hex(text: &str) -> Result<Self, RecordError> {
        let digest = Digest::parse_hex(text).map_err(|_| RecordError::Invalid("source SHA-256"))?;
        nonzero(digest)?;
        Ok(Self(digest))
    }
    pub fn to_hex(self) -> String { self.0.to_hex() }
    pub const fn as_bytes(&self) -> &[u8; 32] { self.0.as_bytes() }
}

/// A seed reference is a commitment, never raw sealed seed material.
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct RecordRecipe {
    pub transform: TransformId,
    pub code_revision: ScopeId,
    pub parameters: Digest,
    pub seed_commitment: Option<Digest>,
}
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct RecordProvenance {
    pub claims: BTreeSet<ClaimId>,
    pub legal_facts: BTreeSet<LegalFactId>,
    pub sources: BTreeSet<SourceSha256>,
    pub recipes: BTreeSet<RecordRecipe>,
    pub acts: BTreeSet<Digest>,
}
impl RecordProvenance {
    pub(crate) fn validate(&self) -> Result<(), RecordError> {
        for n in [self.claims.len(), self.legal_facts.len(), self.sources.len(),
            self.recipes.len(), self.acts.len()] { bound(n)?; }
        for recipe in &self.recipes {
            nonzero(recipe.parameters)?;
            if let Some(seed) = recipe.seed_commitment { nonzero(seed)?; }
        }
        for act in &self.acts { nonzero(*act)?; }
        Ok(())
    }
    pub(crate) fn material_inputs(&self) -> BTreeSet<RecordInputId> {
        self.claims.iter().cloned().map(RecordInputId::Claim)
            .chain(self.legal_facts.iter().copied().map(RecordInputId::Legal))
            .chain(self.sources.iter().copied().map(RecordInputId::Source))
            .chain(self.acts.iter().copied().map(RecordInputId::Act))
            .chain(self.recipes.iter().map(|recipe| RecordInputId::Parameters(recipe.parameters)))
            .collect()
    }
    pub(crate) fn encode(&self, out: &mut Canonical) {
        out.count(self.claims.len());
        for id in &self.claims { out.text(id.as_str()); }
        out.count(self.legal_facts.len());
        for id in &self.legal_facts { out.digest(id.digest()); }
        out.count(self.sources.len());
        for digest in &self.sources { out.raw(digest.as_bytes()); }
        out.count(self.recipes.len());
        for recipe in &self.recipes {
            out.text(recipe.transform.as_str());
            out.text(recipe.code_revision.as_str());
            out.digest(recipe.parameters);
            out.optional_digest(recipe.seed_commitment);
        }
        out.count(self.acts.len());
        for act in &self.acts { out.digest(*act); }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ClaimAuthority {
    Computed,
    Elicited,
    Attested { role: ScopeId, person: ScopeId, scope: ScopeId, receipt: Digest },
}

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum RecordInputId {
    Claim(ClaimId),
    Legal(LegalFactId),
    Source(SourceSha256),
    Act(Digest),
    Parameters(Digest),
    Filing(FilingFactId),
}
impl RecordInputId {
    pub(crate) fn encode(&self, out: &mut Canonical) {
        match self {
            Self::Claim(id) => { out.tag(0); out.text(id.as_str()); }
            Self::Legal(id) => { out.tag(1); out.digest(id.digest()); }
            Self::Source(source) => { out.tag(2); out.raw(source.as_bytes()); }
            Self::Act(digest) => { out.tag(3); out.digest(*digest); }
            Self::Parameters(digest) => { out.tag(4); out.digest(*digest); }
            Self::Filing(id) => { out.tag(5); out.text(id.as_str()); }
        }
    }
}

/// Source-owner handoff for one immutable leaf. Every numerical source identity
/// must have exactly one row, including sources of mapping parameters.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SourceRestrictions {
    pub label: Label,
    pub rights: RightsManifest,
}

impl SourceRestrictions {
    /// Material for a derived record must retain the original restrictions,
    /// including every joined source and the issuer's compartment. Release
    /// them only with the corresponding authorized filing projection.
    #[allow(clippy::type_complexity)]
    pub fn from_filing(
        fact: &crate::FilingFact, context: &ViewContext<'_>,
    ) -> Result<Projected<Result<(crate::FilingFactView, Self), RecordError>>, ClaimError> {
        Ok(match fact.project(context)? {
            Projected::Visible(v) => Projected::Visible(v.map(|view| (view, Self {
                label: fact.label().clone(), rights: fact.rights().clone(),
            }))),
            Projected::NotFound => Projected::NotFound,
            Projected::Redacted { digest, lane } => Projected::Redacted { digest, lane },
        })
    }

    /// As for a filing, a hidden act supplies no material for a derivative.
    #[allow(clippy::type_complexity)]
    pub fn from_legal(
        fact: &crate::LegalFact, context: &ViewContext<'_>,
    ) -> Result<Projected<Result<(crate::LegalView, Self), RecordError>>, ClaimError> {
        Ok(match fact.project(context)? {
            Projected::Visible(v) => Projected::Visible(v.map(|view| (view, Self {
                label: fact.record_spec().confidentiality.clone(),
                rights: fact.record_spec().rights.clone(),
            }))),
            Projected::NotFound => Projected::NotFound,
            Projected::Redacted { digest, lane } => Projected::Redacted { digest, lane },
        })
    }

    /// Preserve both compartments and every source/terms pair. Failure to
    /// represent either union cannot yield a partially restricted result.
    pub fn join(&self, other: &Self) -> Result<Self, ClaimError> {
        Ok(Self {
            label: self.label.join(&other.label)?,
            rights: self.rights.join(&other.rights)?,
        })
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RecordSubjectKind {
    Segment, Node, Point, Station, Meter, Contract, System, Opid, Cid, Anomaly, Batch, Company,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RecordSubject {
    pub kind: RecordSubjectKind,
    pub identity: ScopeId,
}
fn put_subject(out: &mut Canonical, subject: &RecordSubject) {
    out.tag(match subject.kind {
        RecordSubjectKind::Segment => 0, RecordSubjectKind::Node => 1,
        RecordSubjectKind::Point => 2, RecordSubjectKind::Station => 3,
        RecordSubjectKind::Meter => 4, RecordSubjectKind::Contract => 5,
        RecordSubjectKind::System => 6, RecordSubjectKind::Opid => 7,
        RecordSubjectKind::Cid => 8, RecordSubjectKind::Anomaly => 9,
        RecordSubjectKind::Batch => 10, RecordSubjectKind::Company => 11,
    });
    out.text(subject.identity.as_str());
}

#[derive(Clone, Debug)]
pub struct ClaimDescriptor {
    pub subject: RecordSubject,
    pub time: QuadTemporalStamp,
    pub provenance: RecordProvenance,
    pub authority: ClaimAuthority,
    pub forecast: Option<RuntimeId>,
    pub additional_label: Label,
    pub rights: RightsManifest,
    pub existence: Existence,
}

/// Immutable identity, evidence snapshot and numeric payload. There is no
/// payload getter, equality oracle, in-place edit, or public raw encoding.
///
/// A digest identifies a trusted internal record; it is not a public naming
/// projection and must not be emitted outside the current disclosure guard.
#[derive(Clone)]
pub struct Claim {
    id: ClaimId,
    digest: Digest,
    numeric: NumericClaim,
    descriptor: ClaimDescriptor,
    label: Label,
    rights: RightsManifest,
    supersedes: Option<ClaimId>,
    body: Vec<u8>,
}
impl fmt::Debug for Claim {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Claim").finish_non_exhaustive()
    }
}
impl Claim {
    pub fn from_numeric(
        numeric: NumericClaim, descriptor: ClaimDescriptor,
        source_restrictions: BTreeMap<RecordInputId, SourceRestrictions>,
        sender_taint: &Label,
    ) -> Result<Self, RecordError> {
        Self::build(numeric, descriptor, source_restrictions, sender_taint, None)
    }

    /// A correction creates a new body and identity. The prior body's
    /// restrictions and provenance remain material to the correction.
    pub fn supersede(
        previous: &Self, numeric: NumericClaim, mut descriptor: ClaimDescriptor,
        mut source_restrictions: BTreeMap<RecordInputId, SourceRestrictions>,
        sender_taint: &Label,
    ) -> Result<Self, RecordError> {
        if previous.world() != &numeric.record_input().parts().world {
            return Err(RecordError::WorldMismatch);
        }
        if previous.descriptor.subject != descriptor.subject {
            return Err(RecordError::Invalid("a correction must retain the subject"));
        }
        descriptor.provenance.claims.insert(previous.id.clone());
        source_restrictions.insert(RecordInputId::Claim(previous.id.clone()), SourceRestrictions {
            label: previous.label.clone(), rights: previous.rights.clone(),
        });
        descriptor.additional_label = descriptor.additional_label.join(&previous.label)?;
        descriptor.rights = descriptor.rights.join(&previous.rights)?;
        Self::build(numeric, descriptor, source_restrictions, sender_taint, Some(previous.id.clone()))
    }

    fn build(
        numeric: NumericClaim, mut descriptor: ClaimDescriptor,
        mut source_restrictions: BTreeMap<RecordInputId, SourceRestrictions>,
        sender_taint: &Label, supersedes: Option<ClaimId>,
    ) -> Result<Self, RecordError> {
        bound(source_restrictions.len())?;
        let sources: BTreeSet<_> = numeric.record_source_ids().cloned().collect();
        descriptor.provenance.claims.extend(sources);
        let mut filing_inputs = BTreeSet::new();
        for source in numeric.record_filing_sources() {
            source.require_availability(descriptor.time.availability_time())?;
            descriptor.provenance.legal_facts.extend(source.material_legal_ids().iter().copied());
            descriptor.provenance.sources.extend(source.material_source_hashes().iter().copied());
            filing_inputs.extend(source.material_filing_ids().iter().cloned().map(RecordInputId::Filing));
            // A caller may add restrictions, never replace the immutable
            // selected evidence with a public label or an empty rights row.
            for id in source.material_filing_ids().iter().cloned().map(RecordInputId::Filing)
                .chain(source.material_legal_ids().iter().copied().map(RecordInputId::Legal))
                .chain(source.material_source_hashes().iter().copied().map(RecordInputId::Source)) {
                inherit_source_restrictions(&mut source_restrictions, id, source.restrictions())?;
            }
            descriptor.existence = match (&descriptor.existence, source.existence()) {
                (Existence::Under(requested), Existence::Under(inherited)) =>
                    Existence::Under(requested.join(inherited)?),
                _ => Existence::ContentOnly,
            };
        }
        descriptor.provenance.validate()?;
        let mut material = descriptor.provenance.material_inputs();
        material.extend(filing_inputs);
        bound(material.len())?;
        if material != source_restrictions.keys().cloned().collect() {
            return Err(RecordError::Invalid("source restrictions must cover exactly every material provenance input"));
        }
        let cells = numeric.record_input().parts().coverage.domain().cells();
        let physical_start = cells.iter().map(|cell| cell.interval().start()).min()
            .ok_or(RecordError::Invalid("empty physical support"))?;
        let physical_end = cells.iter().map(|cell| cell.interval().end()).max()
            .ok_or(RecordError::Invalid("empty physical support"))?;
        let physical = descriptor.time.physical_valid_time();
        if physical.start() != physical_start || physical.end() != physical_end {
            return Err(RecordError::Invalid("physical clock must match declared support, independently of qualification validity"));
        }
        if let Some(forecast) = &descriptor.forecast
            && !forecast.as_str().starts_with("fc_") {
            return Err(RecordError::Invalid("expected forecast registration identity"));
        }
        if let ClaimAuthority::Attested { receipt, .. } = &descriptor.authority { nonzero(*receipt)?; }
        let mut label = descriptor.additional_label.join(sender_taint)?;
        let mut rights = descriptor.rights.clone();
        for restriction in source_restrictions.values() {
            label = label.join(&restriction.label)?;
            rights = rights.join(&restriction.rights)?;
        }
        let mut out = Canonical::new(if numeric.record_has_filing_sources() {
            b"fpline.claim-record/2\0"
        } else { b"fpline.claim-record/1\0" });
        put_subject(&mut out, &descriptor.subject);
        numeric.encode_record_payload(&mut out)?;
        put_stamp(&mut out, descriptor.time);
        descriptor.provenance.encode(&mut out);
        match &descriptor.authority {
            ClaimAuthority::Computed => out.tag(0),
            ClaimAuthority::Elicited => out.tag(1),
            ClaimAuthority::Attested { role, person, scope, receipt } => {
                out.tag(2); out.text(role.as_str()); out.text(person.as_str());
                out.text(scope.as_str()); out.digest(*receipt);
            }
        }
        out.optional_text(descriptor.forecast.as_ref().map(RuntimeId::as_str));
        out.optional_text(supersedes.as_ref().map(ClaimId::as_str));
        out.blob(&label.canonical_bytes());
        out.blob(&rights.canonical_bytes());
        put_existence(&mut out, &descriptor.existence);
        out.blob(&descriptor.additional_label.canonical_bytes());
        out.blob(&descriptor.rights.canonical_bytes());
        out.blob(&sender_taint.canonical_bytes());
        out.count(source_restrictions.len());
        for (source, restriction) in &source_restrictions {
            source.encode(&mut out);
            out.blob(&restriction.label.canonical_bytes());
            out.blob(&restriction.rights.canonical_bytes());
        }
        let body = out.finish()?;
        let digest = hash(&body);
        let id = ClaimId::parse(&format!("clm_{}", digest.to_hex()))
            .map_err(|_| RecordError::Invalid("computed Claim identity"))?;
        Ok(Self { id, digest, numeric, descriptor, label, rights, supersedes, body })
    }

    pub fn id(&self) -> &ClaimId { &self.id }
    pub const fn digest(&self) -> Digest { self.digest }
    pub fn world(&self) -> &WorldId { &self.numeric.record_input().parts().world }
    pub fn supersedes(&self) -> Option<&ClaimId> { self.supersedes.as_ref() }
    pub fn verify_identity(&self) -> bool {
        hash(&self.body) == self.digest && self.id.as_str() == format!("clm_{}", self.digest.to_hex())
    }

    /// Current disclosure precedes numeric semantics and diagnostics. The
    /// source's computed state still determines G-EXEC after lane access.
    pub fn project(
        &self, context: &ViewContext<'_>, request: &UseRequest,
    ) -> Result<Projected<Result<Rendered<NumericSeriesView>, RecordError>>, ClaimError> {
        // Historical source existence restrictions cannot become an outer
        // redaction or a public-naming diagnostic under the current policy.
        if matches!(self.numeric.record_input().parts().state.blocking_axis(),
            Some(BlockingAxis::HiddenExistence)) {
            return Ok(Projected::NotFound);
        }
        let projected = guard(Some(GuardedOutput {
            world: self.world(), label: &self.label, existence: &self.descriptor.existence,
            digest: self.digest, rights: &self.rights,
        }), context, || {
            guard_typed_record(context)?;
            render_numeric_series(Some(&self.numeric), request).map_err(RecordError::from)
        })?;
        Ok(match projected {
            Projected::Visible(Ok(Rendered::NotFound)) => Projected::NotFound,
            other => other,
        })
    }
}

fn inherit_source_restrictions(
    inputs: &mut BTreeMap<RecordInputId, SourceRestrictions>, id: RecordInputId,
    floor: &SourceRestrictions,
) -> Result<(), RecordError> {
    if let Some(existing) = inputs.get_mut(&id) {
        existing.label = existing.label.join(&floor.label)?;
        existing.rights = existing.rights.join(&floor.rights)?;
    } else {
        bound(inputs.len().checked_add(1).ok_or(RecordError::Invalid("material input overflow"))?)?;
        inputs.insert(id, floor.clone());
    }
    Ok(())
}

/// The generic record view contains internal identities and locators. Public
/// publication uses the fixed alias projection, after the same disclosure gate.
pub(crate) fn guard_named_record(context: &ViewContext<'_>) -> Result<(), RecordError> {
    let public = matches!(context.viewer.recipient(), crate::Recipient::Public)
        || context.usage.venue.is_public()
        || matches!(context.usage.form, crate::DisclosureForm::PublicLeaderboard
            | crate::DisclosureForm::PublicReplay | crate::DisclosureForm::RobotDocs
            | crate::DisclosureForm::UnnamedPublication);
    if public { crate::request_public_naming_m0()?; }
    Ok(())
}

/// Typed record readers own their delivery form. An identifier, log or archive
/// grant cannot authorize the complete value, provenance and locator view merely
/// because a caller describes this read as that other form. Run inside the lazy
/// disclosure closure: hidden records and existence-only views keep the common
/// guard's outcome, and public naming keeps its registered refusal precedence.
pub(crate) fn guard_typed_record(context: &ViewContext<'_>) -> Result<(), RecordError> {
    guard_named_record(context)?;
    if context.usage.form != crate::DisclosureForm::TypedValue {
        return Err(crate::error::refuse(crate::RefusalCode::GrantConditionsExceeded,
            "G-RIGHTS", "a typed record requires TypedValue disclosure").into());
    }
    Ok(())
}

pub(crate) fn bound(n: usize) -> Result<(), RecordError> {
    if n > MAX_RECORD_ITEMS { Err(RecordError::Invalid("too many record items")) } else { Ok(()) }
}
pub(crate) fn nonzero(digest: Digest) -> Result<(), RecordError> {
    if digest.as_bytes().iter().all(|b| *b == 0) {
        Err(RecordError::Invalid("missing evidence digest"))
    } else { Ok(()) }
}

/// Versioned, bounded field encoder. Integers are little endian; strings and
/// blobs have u32 byte lengths; options have explicit 0/1 tags. Sets/maps are
/// encoded in their typed canonical ordering. No Debug or floating conversion.
pub(crate) struct Canonical {
    bytes: Vec<u8>,
    error: Option<RecordError>,
}
impl Canonical {
    pub(crate) fn new(domain: &[u8]) -> Self {
        let mut value = Self { bytes: Vec::new(), error: None };
        value.raw(domain); value
    }
    pub(crate) fn raw(&mut self, bytes: &[u8]) {
        if self.error.is_some() { return; }
        if self.bytes.len().checked_add(bytes.len()).is_none_or(|n| n > MAX_RECORD_BYTES) {
            self.error = Some(RecordError::Invalid("canonical record exceeds byte limit"));
        } else { self.bytes.extend_from_slice(bytes); }
    }
    pub(crate) fn tag(&mut self, value: u8) { self.raw(&[value]); }
    pub(crate) fn boolean(&mut self, value: bool) { self.tag(u8::from(value)); }
    pub(crate) fn u64(&mut self, value: u64) { self.raw(&value.to_le_bytes()); }
    pub(crate) fn i64(&mut self, value: i64) { self.raw(&value.to_le_bytes()); }
    pub(crate) fn digest(&mut self, value: Digest) { self.raw(value.as_bytes()); }
    pub(crate) fn count(&mut self, count: usize) {
        if count > MAX_RECORD_ITEMS {
            self.error = Some(RecordError::Invalid("too many record items"));
        } else { self.raw(&(count as u32).to_le_bytes()); }
    }
    pub(crate) fn blob(&mut self, value: &[u8]) {
        if value.len() > MAX_RECORD_BYTES {
            self.error = Some(RecordError::Invalid("record field exceeds byte limit")); return;
        }
        self.raw(&(value.len() as u32).to_le_bytes()); self.raw(value);
    }
    pub(crate) fn text(&mut self, value: &str) {
        if value.is_empty() || value.len() > MAX_TEXT {
            self.error = Some(RecordError::Invalid("record text must be nonempty and bounded")); return;
        }
        self.blob(value.as_bytes());
    }
    pub(crate) fn optional_text(&mut self, value: Option<&str>) {
        self.boolean(value.is_some()); if let Some(value) = value { self.text(value); }
    }
    pub(crate) fn optional_digest(&mut self, value: Option<Digest>) {
        self.boolean(value.is_some()); if let Some(value) = value { self.digest(value); }
    }
    pub(crate) fn rational(&mut self, value: Rational) {
        self.raw(&value.numerator().to_le_bytes()); self.raw(&value.denominator().to_le_bytes());
    }
    pub(crate) fn finish(self) -> Result<Vec<u8>, RecordError> {
        match self.error { Some(error) => Err(error), None => Ok(self.bytes) }
    }
}

pub(crate) fn put_existence(out: &mut Canonical, existence: &Existence) {
    match existence {
        Existence::ContentOnly => out.tag(0),
        Existence::Under(label) => { out.tag(1); out.blob(&label.canonical_bytes()); }
    }
}
pub(crate) fn put_interval(out: &mut Canonical, interval: TimeInterval) {
    out.i64(interval.start().unix_seconds()); out.i64(interval.end().unix_seconds());
}
pub(crate) fn put_supported(out: &mut Canonical, time: SupportedTime) {
    out.i64(time.earliest().unix_seconds()); out.i64(time.latest().unix_seconds());
}
pub(crate) fn put_availability(out: &mut Canonical, time: AvailabilityTime) {
    match time {
        AvailabilityTime::Unknown => out.tag(0),
        AvailabilityTime::Supported(time) => { out.tag(1); put_supported(out, time); }
    }
}
pub(crate) fn put_time_evidence(out: &mut Canonical, time: TimeEvidence) {
    out.tag(match time.source() {
        TimeSource::Gnss => 0, TimeSource::Ntp => 1, TimeSource::DeviceRtc => 2,
        TimeSource::Filing => 3, TimeSource::Manual => 4,
    });
    out.i64(time.observed_at().unix_seconds()); out.u64(time.offset_bound());
}
fn put_stamp(out: &mut Canonical, stamp: QuadTemporalStamp) {
    put_interval(out, stamp.physical_valid_time());
    put_supported(out, stamp.collection_time());
    put_availability(out, stamp.availability_time());
    put_time_evidence(out, stamp.record_time());
}
fn put_support(out: &mut Canonical, support: &Support) {
    out.count(support.cells().len());
    for cell in support.cells() { out.text(cell.subject().as_str()); put_interval(out, cell.interval()); }
}
fn put_coverage(out: &mut Canonical, coverage: &Coverage) {
    put_support(out, coverage.domain()); put_support(out, coverage.measured_support());
    out.count(coverage.imputed().len());
    for imputed in coverage.imputed() {
        out.text(imputed.transform.as_str()); out.digest(imputed.witness);
        put_support(out, &imputed.support);
    }
    put_support(out, coverage.missing());
}
fn purpose(purpose: Purpose) -> u8 {
    match purpose {
        Purpose::AsFiled => 0, Purpose::Physical => 1, Purpose::Prediction => 2,
        Purpose::InterventionOutcome => 3, Purpose::PolicyValue => 4,
        Purpose::IndividualCounterfactual => 5,
    }
}
fn ceiling(ceiling: crate::Ceiling) -> u8 {
    match ceiling {
        crate::Ceiling::Assertion => 0, crate::Ceiling::Assumed => 1,
        crate::Ceiling::Uncalibrated => 2, crate::Ceiling::ModelledCalibrated => 3,
        crate::Ceiling::Reported => 4, crate::Ceiling::Measured => 5,
    }
}
fn put_restrictions(out: &mut Canonical, restrictions: &BTreeSet<QualificationRestriction>) {
    out.count(restrictions.len());
    for restriction in restrictions {
        out.text(&restriction.gate);
        out.tag(match restriction.disposition { GateDisposition::Pending => 0, GateDisposition::Failed => 1 });
        out.tag(purpose(restriction.purpose));
    }
}
fn put_evidence(out: &mut Canonical, evidence: &Evidence) {
    match evidence.class() {
        EvidenceClass::Measured => out.tag(0),
        EvidenceClass::Reported { filing } => { out.tag(1); out.text(filing.as_str()); }
        EvidenceClass::ModelledCalibrated { calibration } => { out.tag(2); out.text(calibration.as_str()); }
        EvidenceClass::ModelledUncalibrated => out.tag(3),
        EvidenceClass::Transferred { area } => { out.tag(4); out.text(area.as_str()); }
        EvidenceClass::Elicited => out.tag(5),
        EvidenceClass::Assumed => out.tag(6),
        EvidenceClass::Assertion => out.tag(7),
        EvidenceClass::Derived { transform } => { out.tag(8); out.text(transform.as_str()); }
    }
    out.tag(ceiling(evidence.ceiling())); out.tag(purpose(evidence.purpose()));
    out.text(evidence.scope().as_str());
    match evidence.color() {
        Color::Unadmitted => out.tag(0),
        Color::Estimated { unbounded } => { out.tag(1); out.boolean(*unbounded); }
        Color::Validated { regime, datasets } => {
            out.tag(2); out.text(regime.as_str()); out.count(datasets.len());
            for digest in datasets { out.digest(*digest); }
        }
    }
    put_restrictions(out, evidence.restrictions());
    out.boolean(evidence.has_predictive_lineage());
}
fn put_state(out: &mut Canonical, state: &ClaimState) {
    match state.observability() {
        Observability::Observable => out.tag(0),
        Observability::NotObservable { reasons } => {
            out.tag(1); out.count(reasons.len());
            for reason in reasons { out.tag(match reason {
                crate::NotObservableReason::Withheld => 0,
                crate::NotObservableReason::NotCollected => 1,
                crate::NotObservableReason::NotReported => 2,
                crate::NotObservableReason::NotYetAvailable => 3,
                crate::NotObservableReason::SubDaily => 4,
                crate::NotObservableReason::Offline => 5,
                crate::NotObservableReason::BelowDetection => 6,
            }); }
        }
        Observability::NotApplicable => out.tag(2),
    }
    out.tag(match state.knowledge() {
        Knowledge::Known => 0, Knowledge::Estimated => 1, Knowledge::Unknown => 2, Knowledge::Indeterminate => 3,
    });
    out.tag(ceiling(state.ceiling()));
    match state.freshness() {
        Freshness::Current => out.tag(0),
        Freshness::Stale { reasons } => {
            out.tag(1); out.count(reasons.len());
            for reason in reasons { match reason {
                StaleReason::Expired => out.tag(0),
                StaleReason::Superseded { by } => { out.tag(1); out.text(by.as_str()); }
            }}
        }
    }
    match state.conflict() {
        Conflict::None => out.tag(0),
        Conflict::Conflicted { sources } => {
            out.tag(1); out.count(sources.len()); for source in sources { out.text(source.as_str()); }
        }
    }
    match state.finality() {
        Finality::NotApplicable => out.tag(0),
        Finality::Provisional { windows } => {
            out.tag(1); out.count(windows.len());
            for window in windows {
                out.i64(window.correction_deadline.unix_seconds()); out.text(window.governing_rule.as_str());
            }
        }
        Finality::Final { events } => {
            out.tag(2); out.count(events.len()); for event in events { out.digest(*event); }
        }
    }
    match state.visibility() {
        Visibility::Visible => out.tag(0),
        Visibility::Redacted { lanes } => {
            out.tag(1); out.count(lanes.len()); for lane in lanes { out.text(lane.as_str()); }
        }
    }
    out.boolean(matches!(state.blocking_axis(), Some(BlockingAxis::HiddenExistence)));
    put_restrictions(out, state.restrictions());
    out.text(state.cut().anchor().as_str());
    out.u64(state.cut().sequence()); out.i64(state.cut().at().unix_seconds());
}
fn put_dimension(out: &mut Canonical, dimension: &Dimension) -> Result<(), RecordError> {
    if let Some((kind, basis)) = dimension.quantity_kind_and_basis() {
        out.tag(0); out.text(kind.name()); out.text(basis.as_str());
    } else if let Some((kind, basis)) = dimension.rate_kind_and_basis() {
        out.tag(1); out.text(kind.name()); out.text(basis.as_str());
    } else if let Some((gas, energy)) = dimension.heating_bases() {
        out.tag(2); out.text(gas.as_str()); out.text(energy.as_str());
    } else if let Some(currency) = dimension.money_currency() {
        out.tag(3); out.text(currency.code());
    } else { return Err(RecordError::Invalid("unsupported numerical dimension")); }
    out.tag(match dimension.gas_water_basis() {
        None => 0, Some(WaterBasis::Dry) => 1, Some(WaterBasis::Saturated) => 2,
        Some(WaterBasis::AsDelivered) => 3,
    });
    out.tag(match dimension.heating_value_basis() {
        None => 0, Some(HvBasis::GrossReal) => 1, Some(HvBasis::GrossIdeal) => 2,
        Some(HvBasis::NetReal) => 3, Some(HvBasis::NetIdeal) => 4,
    });
    Ok(())
}
fn put_calibration_record(out: &mut Canonical, record: &CalibrationRecord) {
    out.text(record.id().as_str()); out.digest(record.record_digest()); out.text(record.scope().as_str());
    put_support(out, record.support()); out.u64(record.observations());
    out.rational(record.cov80()); out.rational(record.ks_pit());
}
fn put_calibration(out: &mut Canonical, calibration: &Calibration) {
    match calibration {
        Calibration::Uncalibrated => out.tag(0),
        Calibration::Registered(record) => { out.tag(1); put_calibration_record(out, record); }
        Calibration::Transported(receipt) => {
            out.tag(2); put_calibration_record(out, receipt.original());
            let map = receipt.map();
            out.rational(map.scale()); out.rational(map.offset());
            out.text(map.from_unit().as_str()); out.text(map.to_unit().as_str());
            out.digest(map.constants()); out.digest(receipt.transform_receipt());
            out.text(receipt.output_scope().as_str()); put_support(out, receipt.output_support());
        }
    }
}
fn meaning(value: crate::Meaning) -> u8 {
    use crate::Meaning::*;
    match value {
        Nominated => 0, Scheduled => 1, Confirmed => 2, Allocated => 3, Measured => 4,
        FlowPosterior => 5, FlowEstimate => 6, TariffMaop => 7, CertificateMaop => 8,
        DesignMaop => 9, MaopOfRecord => 10, PostedAvailableCapacity => 11,
        PhysicalCapacity => 12, CertificatedHorsepower => 13, AvailableHorsepower => 14,
        DesignDayCapacity => 15, CurrentDeliverability => 16, ReportedLauf => 17,
        PhysicalLoss => 18, RecourseRate => 19, RealizedRate => 20,
        CollectedSubjectToRefund => 21, EarnedRevenue => 22, GasVolume => 23,
        Energy => 24, Prediction => 25, InterventionOutcome => 26, PolicyValue => 27,
        IndividualCounterfactual => 28, Other => 29,
    }
}
fn put_proposition(out: &mut Canonical, proposition: &NumericProposition) {
    out.tag(meaning(proposition.meaning()));
    match proposition.basis() {
        crate::PropositionBasis::BestEstimate => out.tag(0),
        crate::PropositionBasis::Regulatory { rule, edition } => {
            out.tag(1); out.text(rule.as_str()); out.text(edition.as_str());
        }
        crate::PropositionBasis::NotApplicable => out.tag(2),
    }
}
pub(crate) struct RecordNumericSnapshot<'a> {
    pub(crate) input: &'a ClaimInput,
    pub(crate) semantics: ScalarSemantics,
    pub(crate) proposition: &'a NumericProposition,
    pub(crate) values: &'a BTreeMap<SupportCell, Rational>,
    pub(crate) sources: &'a BTreeMap<NumericSourceId, NumericSourceMetadata>,
    pub(crate) transforms: &'a BTreeSet<NumericTransform>,
    pub(crate) producer: Option<&'a NumericTransform>,
}
fn put_numeric_transform(out: &mut Canonical, transform: &NumericTransform) {
    out.text(transform.id().as_str()); out.digest(transform.registry()); out.digest(transform.qualification());
    out.boolean(transform.shift().is_some());
    if let Some((seconds, receipt)) = transform.shift() { out.i64(seconds); out.digest(receipt); }
    out.boolean(transform.mix_rule().is_some());
    if let Some((id, receipt)) = transform.mix_rule() { out.text(id.as_str()); out.digest(receipt); }
}
pub(crate) fn encode_numeric(
    out: &mut Canonical, snapshot: RecordNumericSnapshot<'_>,
) -> Result<(), RecordError> {
    let RecordNumericSnapshot { input, semantics, proposition, values, sources, transforms, producer } = snapshot;
    let parts = input.parts();
    put_evidence(out, &parts.evidence); put_state(out, &parts.state);
    put_coverage(out, &parts.coverage); put_interval(out, parts.validity);
    put_dimension(out, &parts.dimension)?;
    out.tag(match parts.role {
        InputRole::Flow => 0, InputRole::HeatingValue => 1, InputRole::Left => 2,
        InputRole::Right => 3, InputRole::Series => 4, InputRole::Population => 5,
        InputRole::Rate => 6, InputRole::Input => 7, InputRole::Map => 8,
    });
    out.text(&parts.world.to_string()); put_calibration(out, &parts.calibration);
    out.tag(match parts.origin { DataOrigin::Public => 0, DataOrigin::NonPublic => 1, DataOrigin::Simulation => 2 });
    out.tag(match parts.resolution { TemporalResolution::Intraday => 0, TemporalResolution::DailyOrCoarser => 1 });
    out.tag(match semantics { ScalarSemantics::IntervalTotal => 0, ScalarSemantics::ConstantRatePerSecond => 1, ScalarSemantics::ConstantIntensive => 2 });
    put_proposition(out, proposition);
    bound(values.len())?; out.count(values.len());
    for (cell, value) in values {
        out.text(cell.subject().as_str()); put_interval(out, cell.interval()); out.rational(*value);
    }
    put_numeric_sources(out, sources)?;
    bound(transforms.len())?; out.count(transforms.len());
    for transform in transforms { put_numeric_transform(out, transform); }
    out.boolean(producer.is_some());
    if let Some(producer) = producer { put_numeric_transform(out, producer); }
    Ok(())
}

/// The v1 source section is a fixed compatibility boundary. Only a filing key
/// switches the entire section to tagged v2 source identities.
fn put_numeric_sources(
    out: &mut Canonical, sources: &BTreeMap<NumericSourceId, NumericSourceMetadata>,
) -> Result<(), RecordError> {
    let typed_sources = sources.keys().any(|id| matches!(id, NumericSourceId::Filing(_)));
    bound(sources.len())?; out.count(sources.len());
    for (source, metadata) in sources {
        if typed_sources {
            out.tag(match source { NumericSourceId::Claim(_) => 0, NumericSourceId::Filing(_) => 1 });
        }
        // A Claim-only graph has exactly the original v1 source bytes.
        out.text(source.as_str()); out.text(metadata.vintage()); out.text(metadata.uncertainty());
        match (source, metadata.filing()) {
            (NumericSourceId::Claim(_), None) => {}
            (NumericSourceId::Filing(id), Some(filing)) if id == filing.id() => filing.encode(out)?,
            _ => return Err(RecordError::Invalid("numeric source family and metadata disagree")),
        }
    }
    Ok(())
}

macro_rules! exact_record_outputs {
    ($($name:ty),+ $(,)?) => {$(
        impl fpline_units::ClassifiedOutput for $name {
            const OUTPUT_CLASS: fpline_units::OutputClass = fpline_units::OutputClass::Exact;
        }
    )+};
}
exact_record_outputs!(
    RecordError, SourceSha256, RecordRecipe, RecordProvenance, ClaimAuthority,
    RecordInputId, SourceRestrictions, RecordSubjectKind, RecordSubject, ClaimDescriptor, Claim,
);

#[cfg(test)]
mod source_encoding_tests {
    use super::*;

    #[test]
    fn claim_only_source_section_preserves_the_v1_binary_fixture() {
        let metadata = crate::RenderMetadata::new("original", "reported").unwrap();
        let source = ClaimId::parse("clm_legacy").unwrap();
        // Admit through the unchanged public leaf API, so the new typed map is
        // exercised without constructing a source-metadata implementation detail.
        let scope = ScopeId::parse("fixture").unwrap();
        let at = fpline_time::Instant::from_unix_seconds(0);
        let interval = TimeInterval::new(at, at.checked_add_seconds(10).unwrap()).unwrap();
        let evidence = Evidence::source(crate::SourceEvidence::Measured {
            verification: hash(b"synthetic fixture verification"), domain: scope.clone(),
        }, Purpose::AsFiled, scope.clone());
        let cut = crate::QueryCut::new(RuntimeId::parse("anc_fixture").unwrap(), 1, at).unwrap();
        let state = ClaimState::evaluate(&evidence, &crate::StateFacts {
            observation: crate::Observation::Observed, assessment: crate::EvidenceAssessment::Admitted,
            validity: interval, review_by: None, admitted_sequence: 1,
            availability: AvailabilityTime::at(at), supersession: None, comparisons: vec![],
            settlement: crate::SettlementEvidence::NotApplicable,
        }, &cut, crate::ViewDecision::Visible);
        let cell = SupportCell::new(scope, interval);
        let input = ClaimInput::new(crate::ClaimInputParts {
            evidence, state, coverage: Coverage::complete(Support::new(vec![cell.clone()]).unwrap()).unwrap(),
            validity: interval, dimension: Dimension::quantity(fpline_units::KindId::Energy,
                fpline_units::BasisId::parse("BTU-IT").unwrap()), role: InputRole::Series,
            world: WorldId::parse("shp.fixture").unwrap(), calibration: Calibration::Uncalibrated,
            origin: DataOrigin::Public, resolution: TemporalResolution::DailyOrCoarser,
        }).unwrap();
        let numeric = NumericClaim::from_admitted(input, ScalarSemantics::IntervalTotal,
            vec![(cell, Rational::ONE)], source, metadata).unwrap();
        let view = crate::render_numeric_series(Some(&numeric), &crate::UseRequest {
            from: crate::Meaning::Other, to: crate::Meaning::Other,
            requirement: crate::UseRequirement::DisplayOrCompute, minimum_ceiling: crate::Ceiling::Assumed,
            source_resolution: TemporalResolution::DailyOrCoarser, target_resolution: TemporalResolution::DailyOrCoarser,
            public_data: true, supplied_basis: crate::PropositionBasis::NotApplicable,
            required_basis: crate::PropositionBasis::NotApplicable,
            act: None, heating_value: None, refund_exposure: None,
        }).unwrap();
        let Rendered::Value { value, .. } = view else { panic!("fixture did not render") };
        let mut out = Canonical::new(b"");
        put_numeric_sources(&mut out, value.metadata().sources()).unwrap();
        // One source; u32 byte lengths; no family tag or optional-field marker.
        assert_eq!(out.finish().unwrap(),
            b"\x01\x00\x00\x00\x0a\x00\x00\x00clm_legacy\x08\x00\x00\x00original\x08\x00\x00\x00reported");

        let descriptor = ClaimDescriptor {
            subject: RecordSubject { kind: RecordSubjectKind::Meter, identity: ScopeId::parse("meter").unwrap() },
            time: QuadTemporalStamp::new(interval, SupportedTime::at(at), AvailabilityTime::at(at),
                TimeEvidence::new(TimeSource::Filing, at, Some(0)).unwrap()),
            provenance: RecordProvenance::default(), authority: ClaimAuthority::Computed, forecast: None,
            additional_label: Label::public(), rights: RightsManifest::new([]).unwrap(),
            existence: Existence::ContentOnly,
        };
        let claim = Claim::from_numeric(numeric, descriptor, BTreeMap::from([(
            RecordInputId::Claim(ClaimId::parse("clm_legacy").unwrap()),
            SourceRestrictions { label: Label::public(), rights: RightsManifest::new([]).unwrap() },
        )]), &Label::public()).unwrap();
        assert!(claim.body.starts_with(b"fpline.claim-record/1\0"));
        assert!(claim.verify_identity());
    }
}
