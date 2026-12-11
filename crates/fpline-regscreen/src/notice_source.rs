//! Current disclosure and actual selected-Notice binding for BD-078/410.
//!
//! This adapter consumes a retained LegalHistory interval selection. It checks
//! the actual selected fact, operative status witness and publication/source
//! evidence before handing matched six-decimal arithmetic to a caller. It does
//! not authenticate issuer/capture receipts, parse notice text, choose precedence
//! or turn the comparison into a KA or legal authorization.
//!
//! Docket and attachment interpretation remain the source owner's admitted
//! mapping: LegalInstrument has no typed docket/attachment fields. Those facts
//! are not manufactured from an accession or successful numerical comparison.

use crate::multiplier::{MultiplierError, MultiplierReconstruction, SourcePin};
use fpline_claim::{
    ClaimError, DisclosureVenue, FilingAdmission, Issuer, Label, LegalFactId,
    LegalIntervalSelection, LegalKind, LegalPayloadView, LegalStatus, Projected, QueryCut,
    Recipient, RecordError, Restriction, RightsManifest, SourceRestrictions, SourceSha256,
    ViewContext, project_legal_calculation,
};
use fpline_time::{AvailabilityTime, SupportedTime, TimeInterval};
use fpline_units::rate_basis::RateBasisAuthorityStatus;
use fpline_units::{Digest, WorldId, hash};
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt,
};

pub const MAX_NOTICE_SOURCE_BINDINGS: usize = 256;
const MAX_NOTICE_SELECTION_SEGMENTS: usize = 4096;
const MAX_AGGREGATE_RIGHTS: usize = 4096;

/// The capture-admission witness belongs to this exact immutable SourcePin.
/// Its receipt is distinct from the separately selected legal-status witness.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NoticeSourceAdmission {
    pub source_fingerprint: Digest,
    pub admission: FilingAdmission,
}

/// An explicitly supplied source-owner extraction binding. Its clause hash is
/// the published text span, not the SHA-256 of the entire raw source object.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NoticeExtractionBinding {
    pub reconstruction_fingerprint: Digest,
    pub selection_fingerprint: Digest,
    pub expected_status_witness: Digest,
    pub published_text_sha256: SourceSha256,
    pub admission: FilingAdmission,
}

#[derive(Clone)]
pub struct NoticeSourceSpec {
    pub reconstruction: MultiplierReconstruction,
    pub selection: LegalIntervalSelection,
    pub extraction: NoticeExtractionBinding,
    pub sources: Vec<NoticeSourceAdmission>,
    pub sender: Label,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum NoticeSourceError {
    Invalid(&'static str),
    Multiplier(MultiplierError),
    Record(RecordError),
    AvailabilityLookahead,
    InternalOnly,
    ScreenOnly,
}
impl From<RecordError> for NoticeSourceError {
    fn from(error: RecordError) -> Self {
        Self::Record(error)
    }
}
impl From<MultiplierError> for NoticeSourceError {
    fn from(error: MultiplierError) -> Self {
        Self::Multiplier(error)
    }
}
impl NoticeSourceError {
    pub fn refusal_code(&self) -> Option<u16> {
        match self {
            Self::Multiplier(error) => error.refusal_code(),
            Self::Record(error) => error.refusal_code(),
            Self::AvailabilityLookahead => Some(208),
            Self::InternalOnly => Some(380),
            _ => None,
        }
    }
}
impl fmt::Display for NoticeSourceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(reason) => f.write_str(reason),
            Self::Multiplier(error) => error.fmt(f),
            Self::Record(error) => error.fmt(f),
            Self::AvailabilityLookahead => f.write_str("208 AvailabilityLookahead"),
            Self::InternalOnly => f.write_str("380 LaneDowngrade: internal notice reconstruction"),
            Self::ScreenOnly => f.write_str("screen-only: notice reconstruction is not qualified"),
        }
    }
}
impl std::error::Error for NoticeSourceError {}

/// Authorized neutral primitives for composing an existing tariff extraction.
/// A caller retains the original selection; its fingerprint and source reference
/// below match tariff's accession/version selected-source convention.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NoticeReconstructionView {
    pub world: WorldId,
    /// Native legal-authority cut (CELL-REG in the durable service).
    pub cut: QueryCut,
    /// Capture receipts and owner interpretations have independent sequences.
    pub source_cut: QueryCut,
    pub interpretation_cut: QueryCut,
    pub interval: TimeInterval,
    pub accession: String,
    pub version: String,
    pub docket: String,
    pub index_year: i32,
    pub published_millionths: i128,
    pub source_reference: String,
    pub selection_fingerprint: Digest,
    pub selected_fact: LegalFactId,
    pub legal_status: LegalStatus,
    pub status_witness: Digest,
    pub source_effective: TimeInterval,
    pub publication_time: SupportedTime,
    pub notice_fingerprint: Digest,
    pub reconstruction_fingerprint: Digest,
    pub extraction_admission: FilingAdmission,
    pub fingerprint: Digest,
}
impl NoticeReconstructionView {
    pub const fn status(&self) -> &'static str {
        "screen-only"
    }
    pub fn require_assured(&self) -> Result<(), NoticeSourceError> {
        Err(NoticeSourceError::ScreenOnly)
    }
}

/// An internal calculation retaining its complete original authorization inputs.
/// Debug and unguarded getters never release its cached value or identity.
#[derive(Clone)]
pub struct AdmittedNoticeReconstruction {
    spec: NoticeSourceSpec,
    view: NoticeReconstructionView,
}
impl fmt::Debug for AdmittedNoticeReconstruction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AdmittedNoticeReconstruction")
            .finish_non_exhaustive()
    }
}
impl AdmittedNoticeReconstruction {
    pub fn project(
        &self,
        context: &ViewContext<'_>,
    ) -> Result<Projected<Result<NoticeReconstructionView, NoticeSourceError>>, ClaimError> {
        project(&self.spec, context, || Ok(self.view.clone()))
    }
}

pub fn assess_notice(
    spec: &NoticeSourceSpec,
    context: &ViewContext<'_>,
) -> Result<Projected<Result<AdmittedNoticeReconstruction, NoticeSourceError>>, ClaimError> {
    assess_notice_at(spec, spec.selection.cut(), context)
}

/// Assess the extraction admission in its own native sequence space. Captures
/// use NoticeBasis::source_cut and selected legal authority uses selection.cut.
/// All three cuts must share the same retained anchor and decision time.
pub fn assess_notice_at(
    spec: &NoticeSourceSpec,
    interpretation_cut: &QueryCut,
    context: &ViewContext<'_>,
) -> Result<Projected<Result<AdmittedNoticeReconstruction, NoticeSourceError>>, ClaimError> {
    project(spec, context, || {
        let view = calculate(spec, interpretation_cut)?;
        Ok(AdmittedNoticeReconstruction {
            spec: spec.clone(),
            view,
        })
    })
}

fn project<T>(
    spec: &NoticeSourceSpec,
    context: &ViewContext<'_>,
    materialize: impl FnOnce() -> Result<T, NoticeSourceError>,
) -> Result<Projected<Result<T, NoticeSourceError>>, ClaimError> {
    if spec.sources.len() > MAX_NOTICE_SOURCE_BINDINGS
        || spec.selection.segments().len() > MAX_NOTICE_SELECTION_SEGMENTS
    {
        return Ok(Projected::NotFound);
    }
    let rights_count = spec.sources.iter().try_fold(
        spec.extraction
            .admission
            .restrictions
            .rights
            .sources()
            .len(),
        |count, row| count.checked_add(row.admission.restrictions.rights.sources().len()),
    );
    if rights_count.is_none_or(|count| count > MAX_AGGREGATE_RIGHTS) {
        return Ok(Projected::NotFound);
    }
    let mut by_pin: BTreeMap<Digest, Vec<&NoticeSourceAdmission>> = BTreeMap::new();
    for binding in &spec.sources {
        by_pin
            .entry(binding.source_fingerprint)
            .or_default()
            .push(binding);
    }
    let mut floor = BTreeSet::new();
    for pin in spec.reconstruction.material_sources() {
        let Some(bindings) = by_pin.get(&pin.fingerprint()) else {
            return Ok(Projected::NotFound);
        };
        let raw_sha = Digest::from_bytes(pin.spec().source_sha256);
        let mut bound = false;
        for binding in bindings {
            for rights in binding.admission.restrictions.rights.sources() {
                if rights.source == raw_sha {
                    floor.insert(*rights);
                    bound = true;
                }
            }
        }
        if !bound {
            return Ok(Projected::NotFound);
        }
    }
    let Ok(rights) = RightsManifest::new(floor) else {
        return Ok(Projected::NotFound);
    };
    let floor = SourceRestrictions {
        label: Label::public(),
        rights,
    };
    let mut additional = vec![&floor, &spec.extraction.admission.restrictions];
    additional.extend(spec.sources.iter().map(|row| &row.admission.restrictions));
    let Ok(internal) = Label::new([Restriction::Internal]) else {
        return Ok(Projected::NotFound);
    };
    let Ok(sender) = spec.sender.join(&internal) else {
        return Ok(Projected::NotFound);
    };
    project_legal_calculation(
        &spec.reconstruction.context().world,
        &[&spec.selection],
        &additional,
        &sender,
        context,
        || {
            if !matches!(context.usage.venue, DisclosureVenue::Internal(_))
                || matches!(context.viewer.recipient(), Recipient::Public)
            {
                return Err(NoticeSourceError::InternalOnly);
            }
            materialize()
        },
    )
}

fn check_admission(
    admission: &FilingAdmission,
    cut: &QueryCut,
) -> Result<Digest, NoticeSourceError> {
    let identity = admission.fingerprint()?;
    if admission.sequence > cut.sequence() || !admission.available_to_decider.available_by(cut.at())
    {
        return Err(NoticeSourceError::AvailabilityLookahead);
    }
    Ok(identity)
}

fn check_capture(
    pin: &SourcePin,
    admission: &FilingAdmission,
    cut: &QueryCut,
) -> Result<Digest, NoticeSourceError> {
    let identity = check_admission(admission, cut)?;
    if admission.sequence != pin.spec().sequence
        || admission.available_to_decider != pin.spec().available_to_decider
        || admission.witness != pin.spec().receipt_digest
    {
        return Err(NoticeSourceError::Invalid(
            "capture admission differs from its exact source pin",
        ));
    }
    Ok(identity)
}

fn calculate(spec: &NoticeSourceSpec, interpretation_cut: &QueryCut) -> Result<NoticeReconstructionView, NoticeSourceError> {
    let reconstruction = &spec.reconstruction;
    let notice = reconstruction.notice();
    let supplied = notice.spec();
    let context = notice.context();
    let selected = &spec.selection;
    let cut = selected.cut();
    let source_context = notice.source_context();
    let source_cut = QueryCut::new(source_context.cut.anchor.clone(), source_context.cut.sequence,
        fpline_time::Instant::from_unix_seconds(source_context.cut.at_unix_seconds))
        .map_err(RecordError::from)?;
    if interpretation_cut.anchor() != cut.anchor() || interpretation_cut.at() != cut.at()
        || source_cut.anchor() != cut.anchor() || source_cut.at() != cut.at()
    { return Err(NoticeSourceError::Invalid("source, interpretation and legal cuts require one anchor and decision time")); }
    if selected.world() != &context.world
        || cut.anchor() != &context.cut.anchor
        || cut.sequence() != context.cut.sequence
        || cut.at().unix_seconds() != context.cut.at_unix_seconds
        || selected.interval() != context.effective
    {
        return Err(NoticeSourceError::Invalid(
            "notice selection world, cut or interval differs",
        ));
    }
    if context.authority.status != RateBasisAuthorityStatus::Operative {
        return Err(RecordError::LegalStatusInsufficient.into());
    }
    if spec.extraction.reconstruction_fingerprint != reconstruction.fingerprint()
        || spec.extraction.selection_fingerprint != selected.fingerprint()
    {
        return Err(NoticeSourceError::Invalid(
            "notice extraction is bound to another calculation or selection",
        ));
    }
    let extraction_identity = check_admission(&spec.extraction.admission, interpretation_cut)?;
    let mut bound = BTreeMap::new();
    for row in &spec.sources {
        if let Some(existing) = bound.insert(row.source_fingerprint, &row.admission)
            && existing != &row.admission
        {
            return Err(NoticeSourceError::Invalid("conflicting source admissions"));
        }
    }
    let mut admitted = BTreeMap::new();
    for pin in reconstruction.material_sources() {
        pin.require_known(&source_context)?;
        let admission = bound
            .get(&pin.fingerprint())
            .ok_or(NoticeSourceError::Invalid("source admission missing"))?;
        admitted.insert(pin.fingerprint(), check_capture(pin, admission, &source_cut)?);
    }
    if bound.len() != admitted.len() {
        return Err(NoticeSourceError::Invalid("extraneous source admission"));
    }
    let first = selected
        .segments()
        .first()
        .ok_or(RecordError::LegalStatusInsufficient)?
        .view();
    for segment in selected.segments() {
        let view = segment.view();
        if view.kind() != LegalKind::Notice
            || view.issuer() != &Issuer::Ferc
            || !view.status().operative()
        {
            return Err(RecordError::LegalStatusInsufficient.into());
        }
        if view.id() != first.id()
            || view.id().to_string() != context.authority.fact.as_str()
            || view.instrument().identity.as_str() != context.accession
            || view.instrument().version.as_str() != context.notice_version
            || view.instrument().locator != context.notice_source.spec().locator
            || !view.time().effective().contains_interval(context.effective)
        {
            return Err(NoticeSourceError::Invalid(
                "selected notice identity, version or physical support differs",
            ));
        }
        let witness = view.status_witness()?;
        if witness.cut != *cut || witness.receipt != spec.extraction.expected_status_witness {
            return Err(NoticeSourceError::Invalid(
                "selected notice status witness differs",
            ));
        }
        let AvailabilityTime::Supported(publication) = view.time().publication_time() else {
            return Err(MultiplierError::VintageUnspecified.into());
        };
        for source in [
            &context.notice_source,
            &supplied.published_multiplier_source,
        ] {
            if source.spec().vintage != context.notice_version
                || source.spec().publication_time != publication
                || !view
                    .provenance()
                    .sources
                    .iter()
                    .any(|sha| sha.as_bytes() == &source.spec().source_sha256)
            {
                return Err(NoticeSourceError::Invalid(
                    "selected notice source, vintage or publication differs",
                ));
            }
        }
        let LegalPayloadView::Clause {
            locator,
            text_sha256,
        } = view.payload()
        else {
            return Err(NoticeSourceError::Invalid(
                "notice multiplier needs its admitted published clause",
            ));
        };
        if locator != &supplied.published_multiplier_source.spec().locator
            || text_sha256 != &spec.extraction.published_text_sha256
        {
            return Err(NoticeSourceError::Invalid(
                "published notice clause or text-span hash differs",
            ));
        }
    }
    let published_millionths = reconstruction.matched_published_millionths()?;
    let mut identity = b"fpline.regscreen.selected-notice/2\0".to_vec();
    for native_cut in [&source_cut, interpretation_cut, cut] {
        let anchor = native_cut.anchor().as_str().as_bytes();
        identity.extend_from_slice(&(anchor.len() as u64).to_le_bytes());
        identity.extend_from_slice(anchor);
        identity.extend_from_slice(&native_cut.sequence().to_le_bytes());
        identity.extend_from_slice(&native_cut.at().unix_seconds().to_le_bytes());
    }
    for digest in [
        hash(include_bytes!("notice_source.rs")),
        reconstruction.fingerprint(),
        selected.fingerprint(),
        extraction_identity,
        spec.extraction.expected_status_witness,
    ] {
        identity.extend_from_slice(digest.as_bytes());
    }
    identity.extend_from_slice(spec.extraction.published_text_sha256.as_bytes());
    identity.extend_from_slice(&(admitted.len() as u64).to_le_bytes());
    for (pin, admission) in admitted {
        identity.extend_from_slice(pin.as_bytes());
        identity.extend_from_slice(admission.as_bytes());
    }
    let label = spec.sender.canonical_bytes();
    identity.extend_from_slice(&(label.len() as u64).to_le_bytes());
    identity.extend_from_slice(&label);
    let AvailabilityTime::Supported(publication_time) = first.time().publication_time() else {
        return Err(MultiplierError::VintageUnspecified.into());
    };
    Ok(NoticeReconstructionView {
        world: context.world.clone(),
        cut: cut.clone(),
        source_cut,
        interpretation_cut: interpretation_cut.clone(),
        interval: context.effective,
        accession: context.accession.clone(),
        version: context.notice_version.clone(),
        docket: context.docket.clone(),
        index_year: context.index_year,
        published_millionths,
        source_reference: format!("{}/{}", context.accession, context.notice_version),
        selection_fingerprint: selected.fingerprint(),
        selected_fact: first.id(),
        legal_status: first.status(),
        status_witness: spec.extraction.expected_status_witness,
        source_effective: first.time().effective(),
        publication_time,
        notice_fingerprint: notice.fingerprint(),
        reconstruction_fingerprint: reconstruction.fingerprint(),
        extraction_admission: spec.extraction.admission.clone(),
        fingerprint: hash(&identity),
    })
}
