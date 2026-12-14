//! Operational WNGSR history over immutable, source-owner admitted captures.
//!
//! Each report repeats two weeks, rather than replacing the entire historical
//! series. Selection is per region and week; rolling out of the displayed
//! report never withdraws an older observation. These pure handoffs neither
//! authenticate publication evidence nor acknowledge a durable authority write.
use super::{EiaError, EiaParserVersion, WngsrMeasure, WngsrRegion, WngsrReport, WngsrRole};
use fpline_claim::{
    ClaimError, DisclosureForm, Existence, FilingAdmission, FilingDecisionScope,
    GuardedOutput, Label, Projected, QueryCut, RecordError, RefusalCode,
    RightsManifest, ScopeId, SourceRestrictions, SourceSha256, ViewContext,
    guard, project_filing_calculation,
};
use fpline_core::{Digest, hash::hash};
use fpline_time::{AvailabilityTime, CivilDate, Instant, SupportedTime};
use std::{collections::{BTreeMap, BTreeSet}, fmt};

mod changes;
pub use changes::{WngsrChangeSeriesView, WngsrSelectedChange};

pub const MAX_WNGSR_CAPTURES: usize = 4096;
pub const MAX_WNGSR_HISTORY_BYTES: usize = 64 * 1024 * 1024;
/// Includes retained source tokens, annotations and provenance, so reads also
/// require FreeText permission. An empty declared field set grants no series.
pub const WNGSR_SERIES_FIELD: &str = "eia.wngsr.series";

/// Implementation identity, not a source or parser qualification receipt.
pub fn history_fingerprint() -> Digest {
    let mut out = b"fpline.wngsr-history-implementation/1\0".to_vec();
    out.extend_from_slice(super::parser_fingerprint().as_bytes());
    // Selection/normalization code may evolve, while a replayed capture keeps
    // the original source parser and snapshot identity it actually committed.
    out.extend_from_slice(hash(include_str!("versioned.rs").as_bytes()).as_bytes());
    out.extend_from_slice(hash(include_str!("history.rs").as_bytes()).as_bytes());
    out.extend_from_slice(hash(include_str!("history/changes.rs").as_bytes()).as_bytes());
    hash(&out)
}

/// The acquisition/authority owner supplies authentic receipts and evidence.
/// `revision` is a supported issuer order across retained WNGSR releases and
/// corrections, backed by `revision_source`; it is never a retrieval counter.
/// The civil release string printed in the CSV is not a UTC availability proof.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WngsrCapture {
    pub source_sha256: SourceSha256,
    pub revision: u64,
    pub revision_source: SourceSha256,
    pub publication: AvailabilityTime,
    pub publication_source: SourceSha256,
    pub retrieved_at: Instant,
    pub scope: FilingDecisionScope,
    pub admission: FilingAdmission,
}

/// A complete parse of caller-owned bytes with its exact admitted handoff.
/// Source inspection here grants no continuing permission to disclose a view.
#[derive(Clone, Eq, PartialEq)]
pub struct WngsrSnapshot {
    report: WngsrReport,
    capture: WngsrCapture,
    fingerprint: Digest,
}
impl fmt::Debug for WngsrSnapshot {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WngsrSnapshot").finish_non_exhaustive()
    }
}
impl WngsrSnapshot {
    pub fn parse(bytes: &[u8], capture: WngsrCapture) -> Result<Self, WngsrHistoryError> {
        Self::parse_with_parser(bytes, capture, EiaParserVersion::CURRENT)
    }
    /// Preserve the parser and snapshot identities actually recorded by an
    /// older owner. The selected implementation still verifies and parses the
    /// exact source bytes; the capture's provenance and authority are unchanged.
    pub fn parse_with_parser(
        bytes: &[u8], capture: WngsrCapture, parser: EiaParserVersion,
    ) -> Result<Self, WngsrHistoryError> {
        let report = WngsrReport::parse_with_parser(bytes, capture.source_sha256, parser)?;
        let admission = capture.admission.fingerprint()?;
        if capture.revision == 0
            || capture.scope.observation_policy.as_bytes().iter().all(|byte| *byte == 0) {
            return Err(WngsrHistoryError::InvalidCapture);
        }
        if [capture.source_sha256, capture.revision_source, capture.publication_source]
            .iter().any(|source| source.as_bytes().iter().all(|byte| *byte == 0)) {
            return Err(WngsrHistoryError::NoProvenanceChain);
        }
        let mut out = b"fpline.wngsr-snapshot/1\0".to_vec();
        out.extend_from_slice(report.fingerprint().as_bytes());
        out.extend_from_slice(admission.as_bytes());
        for source in [capture.source_sha256, capture.revision_source, capture.publication_source] {
            out.extend_from_slice(source.as_bytes());
        }
        out.extend_from_slice(&capture.revision.to_le_bytes());
        put_availability(&mut out, capture.publication);
        out.extend_from_slice(&capture.retrieved_at.unix_seconds().to_le_bytes());
        let world = capture.scope.world.to_canonical_bytes();
        out.extend_from_slice(&(world.len() as u64).to_le_bytes());
        out.extend_from_slice(&world);
        put_text(&mut out, capture.scope.context.as_str());
        put_text(&mut out, capture.scope.principal.as_str());
        out.extend_from_slice(capture.scope.observation_policy.as_bytes());
        Ok(Self { report, capture, fingerprint: hash(&out) })
    }
    pub fn report(&self) -> &WngsrReport { &self.report }
    pub fn capture(&self) -> &WngsrCapture { &self.capture }
    pub const fn fingerprint(&self) -> Digest { self.fingerprint }
    pub fn material_sources(&self) -> BTreeSet<SourceSha256> {
        BTreeSet::from([
            self.capture.source_sha256, self.capture.revision_source, self.capture.publication_source,
        ])
    }
}

/// Every read states its version policy. FirstRetained is the earliest eligible
/// issuer version present here, not proof that the original release was captured
/// or that no earlier channel disclosed the observation (D-26).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WngsrVintagePolicy { FirstRetained, LatestAsKnownAt }

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WngsrPublication {
    pub revision: u64,
    pub publication: SupportedTime,
    pub source_sha256: SourceSha256,
    pub publication_source: SourceSha256,
    pub revision_source: SourceSha256,
    pub snapshot: Digest,
}

#[derive(Clone, Eq, PartialEq)]
pub struct WngsrSelectedObservation {
    region: WngsrRegion,
    week_ending: CivilDate,
    role: WngsrRole,
    working_gas: WngsrMeasure,
    capture: WngsrCapture,
    snapshot: Digest,
    first_retained: WngsrPublication,
}
impl fmt::Debug for WngsrSelectedObservation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WngsrSelectedObservation").finish_non_exhaustive()
    }
}
impl WngsrSelectedObservation {
    pub const fn region(&self) -> WngsrRegion { self.region }
    pub const fn week_ending(&self) -> CivilDate { self.week_ending }
    pub const fn role(&self) -> WngsrRole { self.role }
    pub fn working_gas(&self) -> &WngsrMeasure { &self.working_gas }
    pub fn capture(&self) -> &WngsrCapture { &self.capture }
    pub const fn snapshot_fingerprint(&self) -> Digest { self.snapshot }
    pub fn first_retained_publication(&self) -> &WngsrPublication { &self.first_retained }
}

/// An authorized immutable operational view, not a historical reconstruction
/// or continuing disclosure grant. Re-project before any later disclosure.
#[derive(Clone, Eq, PartialEq)]
pub struct WngsrSeriesView {
    region: WngsrRegion,
    policy: WngsrVintagePolicy,
    observations: Vec<WngsrSelectedObservation>,
    cut: QueryCut,
    scope: FilingDecisionScope,
    restrictions: SourceRestrictions,
    sources: BTreeSet<SourceSha256>,
    witnesses: BTreeSet<Digest>,
    material_sequence: u64,
    material_availability: AvailabilityTime,
    fingerprint: Digest,
}
impl fmt::Debug for WngsrSeriesView {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WngsrSeriesView").finish_non_exhaustive()
    }
}
impl WngsrSeriesView {
    pub const fn region(&self) -> WngsrRegion { self.region }
    pub const fn vintage_policy(&self) -> WngsrVintagePolicy { self.policy }
    pub fn observations(&self) -> &[WngsrSelectedObservation] { &self.observations }
    pub fn observation(&self, week: CivilDate) -> Option<&WngsrSelectedObservation> {
        self.observations.binary_search_by_key(&week, |row| row.week_ending)
            .ok().map(|index| &self.observations[index])
    }
    /// Latest reported week, even when the selected quantity is unavailable or
    /// annotated. There is deliberately no last-numeric-value fallback.
    pub fn last_available(&self) -> Option<&WngsrSelectedObservation> { self.observations.last() }
    pub fn cut(&self) -> &QueryCut { &self.cut }
    pub fn scope(&self) -> &FilingDecisionScope { &self.scope }
    pub fn source_restrictions(&self) -> &SourceRestrictions { &self.restrictions }
    pub fn material_sources(&self) -> &BTreeSet<SourceSha256> { &self.sources }
    pub fn material_witnesses(&self) -> &BTreeSet<Digest> { &self.witnesses }
    pub const fn material_sequence(&self) -> u64 { self.material_sequence }
    pub const fn material_availability(&self) -> AvailabilityTime { self.material_availability }
    pub const fn fingerprint(&self) -> Digest { self.fingerprint }
    pub fn project(
        &self, sender: &Label, context: &ViewContext<'_>,
    ) -> Result<Projected<Result<Self, WngsrHistoryError>>, ClaimError> {
        project_payload(&self.scope, &[&self.restrictions], &self.sources, sender, context, || {
            let mut view = self.clone();
            view.restrictions.label = view.restrictions.label.join(sender)?;
            if view.restrictions.label != self.restrictions.label {
                let mut out = b"fpline.wngsr-series-taint/1\0".to_vec();
                out.extend_from_slice(self.fingerprint.as_bytes());
                out.extend_from_slice(view.restrictions.label.digest().as_bytes());
                view.fingerprint = hash(&out);
            }
            Ok(view)
        })
    }
}

#[derive(Clone, Eq, PartialEq)]
pub struct WngsrHistory { snapshots: Vec<WngsrSnapshot> }
impl fmt::Debug for WngsrHistory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WngsrHistory").finish_non_exhaustive()
    }
}
impl WngsrHistory {
    pub fn new(mut snapshots: Vec<WngsrSnapshot>) -> Result<Self, WngsrHistoryError> {
        if snapshots.is_empty() || snapshots.len() > MAX_WNGSR_CAPTURES {
            return Err(WngsrHistoryError::Limit);
        }
        let scope = &snapshots[0].capture.scope;
        if snapshots.iter().any(|snapshot| &snapshot.capture.scope != scope) {
            return Err(WngsrHistoryError::SourceMismatch);
        }
        // Count retained bytes and transitive rights before any joins. A small
        // report cannot hide an unbounded aggregate of admission metadata.
        let totals = snapshots.iter().try_fold((0_usize, 0_usize), |(bytes, rights), snapshot| {
            Some((bytes.checked_add(snapshot.report.source_bytes().len())?,
                rights.checked_add(snapshot.capture.admission.restrictions.rights.sources().len())?))
        });
        if totals.is_none_or(|(bytes, rights)| {
            bytes > MAX_WNGSR_HISTORY_BYTES || rights > fpline_claim::MAX_RECORD_ITEMS
        }) {
            return Err(WngsrHistoryError::Limit);
        }
        snapshots.sort_by_key(|snapshot| (snapshot.capture.revision, snapshot.fingerprint));
        // Repeating the same admission changes nothing. Distinct receipts for
        // identical bytes remain in the complete guarded selection lineage.
        snapshots.dedup_by_key(|snapshot| snapshot.fingerprint);
        Ok(Self { snapshots })
    }

    pub fn project_region(
        &self, region: WngsrRegion, policy: WngsrVintagePolicy, cut: &QueryCut,
        sender: &Label, context: &ViewContext<'_>,
    ) -> Result<Projected<Result<WngsrSeriesView, WngsrHistoryError>>, ClaimError> {
        self.project_history(cut, sender, context, |snapshots, sources| {
            select(snapshots, region, policy, cut, sources, sender)
        })
    }

    fn project_history<T>(
        &self, cut: &QueryCut, sender: &Label, context: &ViewContext<'_>,
        materialize: impl FnOnce(&[&WngsrSnapshot], BTreeSet<SourceSha256>) -> Result<T, WngsrHistoryError>,
    ) -> Result<Projected<Result<T, WngsrHistoryError>>, ClaimError> {
        let snapshots: Vec<_> = self.snapshots.iter()
            .filter(|snapshot| eligible(&snapshot.capture, cut)).collect();
        if snapshots.is_empty() || snapshots.iter().any(|snapshot| !covered(snapshot)) {
            return Ok(Projected::NotFound);
        }
        let restrictions: Vec<_> = snapshots.iter()
            .map(|snapshot| &snapshot.capture.admission.restrictions).collect();
        let sources: BTreeSet<_> = snapshots.iter().flat_map(|s| s.material_sources()).collect();
        project_payload(&self.snapshots[0].capture.scope, &restrictions, &sources, sender, context, || {
            materialize(&snapshots, sources.clone())
        })
    }
}

fn select(
    snapshots: &[&WngsrSnapshot], region: WngsrRegion, policy: WngsrVintagePolicy,
    cut: &QueryCut, sources: BTreeSet<SourceSha256>, sender: &Label,
) -> Result<WngsrSeriesView, WngsrHistoryError> {
    let revisions = publisher_revisions(snapshots)?;
    let mut rows: BTreeMap<CivilDate, WngsrSelectedObservation> = BTreeMap::new();
    for &snapshot in revisions.values() {
        let AvailabilityTime::Supported(publication) = snapshot.capture.publication else {
            return Err(WngsrHistoryError::AvailabilityLookahead);
        };
        for observation in snapshot.report.stock_observations().filter(|o| o.region == region) {
            let first = rows.get(&observation.week_ending).map(|row| row.first_retained.clone())
                .unwrap_or(WngsrPublication {
                    revision: snapshot.capture.revision, publication,
                    source_sha256: snapshot.capture.source_sha256,
                    publication_source: snapshot.capture.publication_source,
                    revision_source: snapshot.capture.revision_source,
                    snapshot: snapshot.fingerprint,
                });
            if policy == WngsrVintagePolicy::LatestAsKnownAt || !rows.contains_key(&observation.week_ending) {
                rows.insert(observation.week_ending, WngsrSelectedObservation {
                    region, week_ending: observation.week_ending, role: observation.role,
                    working_gas: observation.working_gas.clone(), capture: snapshot.capture.clone(),
                    snapshot: snapshot.fingerprint, first_retained: first,
                });
            }
        }
    }
    let material = series_material(snapshots, region, policy, cut, sender, b"fpline.wngsr-series/1\0")?;
    Ok(WngsrSeriesView {
        region, policy, observations: rows.into_values().collect(), cut: cut.clone(),
        scope: snapshots[0].capture.scope.clone(), restrictions: material.restrictions,
        sources, witnesses: material.witnesses, material_sequence: material.sequence,
        material_availability: material.availability, fingerprint: material.fingerprint,
    })
}

fn publisher_revisions<'a>(
    snapshots: &[&'a WngsrSnapshot],
) -> Result<BTreeMap<u64, &'a WngsrSnapshot>, WngsrHistoryError> {
    let mut revisions: BTreeMap<u64, &WngsrSnapshot> = BTreeMap::new();
    for &snapshot in snapshots {
        if let Some(previous) = revisions.get_mut(&snapshot.capture.revision) {
            if previous.capture.source_sha256 != snapshot.capture.source_sha256 {
                return Err(WngsrHistoryError::Conflicted);
            }
            // Receipt order chooses only a representative of identical issuer
            // bytes. It never orders different publisher revisions.
            if receipt_order(snapshot) < receipt_order(previous) { *previous = snapshot; }
        } else {
            revisions.insert(snapshot.capture.revision, snapshot);
        }
    }
    Ok(revisions)
}

struct SeriesMaterial {
    restrictions: SourceRestrictions,
    witnesses: BTreeSet<Digest>,
    sequence: u64,
    availability: AvailabilityTime,
    fingerprint: Digest,
}

fn series_material(
    snapshots: &[&WngsrSnapshot], region: WngsrRegion, policy: WngsrVintagePolicy,
    cut: &QueryCut, sender: &Label, domain: &[u8],
) -> Result<SeriesMaterial, WngsrHistoryError> {
    let mut restrictions = join_restrictions(
        snapshots.iter().map(|snapshot| &snapshot.capture.admission.restrictions),
    )?;
    restrictions.label = restrictions.label.join(sender)?;
    let mut out = domain.to_vec();
    out.extend_from_slice(history_fingerprint().as_bytes());
    out.push(region as u8);
    out.push(match policy { WngsrVintagePolicy::FirstRetained => 0, WngsrVintagePolicy::LatestAsKnownAt => 1 });
    put_text(&mut out, cut.anchor().as_str());
    out.extend_from_slice(&cut.sequence().to_le_bytes());
    out.extend_from_slice(&cut.at().unix_seconds().to_le_bytes());
    out.extend_from_slice(&(snapshots.len() as u64).to_le_bytes());
    let mut witnesses = BTreeSet::new();
    let mut material_sequence = 0;
    let mut earliest: Option<Instant> = None;
    let mut latest: Option<Instant> = None;
    for &snapshot in snapshots {
        out.extend_from_slice(snapshot.fingerprint.as_bytes());
        witnesses.insert(snapshot.capture.admission.witness);
        material_sequence = material_sequence.max(snapshot.capture.admission.sequence);
        let (AvailabilityTime::Supported(publication), AvailabilityTime::Supported(admitted)) = (
            snapshot.capture.publication, snapshot.capture.admission.available_to_decider,
        ) else { return Err(WngsrHistoryError::AvailabilityLookahead); };
        // A downstream operational consumer needs all material clocks, not just
        // the admission clock. Public disclosure remains a separate coordinate.
        let low = publication.earliest().max(admitted.earliest()).max(snapshot.capture.retrieved_at);
        let high = publication.latest().max(admitted.latest()).max(snapshot.capture.retrieved_at);
        earliest = Some(earliest.map_or(low, |old| old.max(low)));
        latest = Some(latest.map_or(high, |old| old.max(high)));
    }
    out.extend_from_slice(restrictions.label.digest().as_bytes());
    let material_availability = AvailabilityTime::Supported(SupportedTime::new(
        earliest.ok_or(WngsrHistoryError::InvalidCapture)?,
        latest.ok_or(WngsrHistoryError::InvalidCapture)?,
    ).map_err(|_| WngsrHistoryError::InvalidCapture)?);
    Ok(SeriesMaterial {
        restrictions, witnesses, sequence: material_sequence,
        availability: material_availability, fingerprint: hash(&out),
    })
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum WngsrHistoryError {
    Parse(EiaError), Record(RecordError), Limit, InvalidCapture, SourceMismatch,
    NoProvenanceChain, Conflicted, AvailabilityLookahead,
}
impl WngsrHistoryError {
    pub const fn refusal_code(&self) -> Option<u16> {
        match self {
            Self::Parse(error) => Some(error.refusal_code()),
            Self::Record(error) => error.refusal_code(),
            Self::SourceMismatch => Some(247),
            Self::NoProvenanceChain => Some(246),
            Self::Conflicted => Some(207),
            Self::AvailabilityLookahead => Some(208),
            _ => None,
        }
    }
}
impl From<EiaError> for WngsrHistoryError {
    fn from(value: EiaError) -> Self { Self::Parse(value) }
}
impl From<RecordError> for WngsrHistoryError {
    fn from(value: RecordError) -> Self { Self::Record(value) }
}
impl From<ClaimError> for WngsrHistoryError {
    fn from(value: ClaimError) -> Self { Self::Record(value.into()) }
}
impl fmt::Display for WngsrHistoryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { write!(f, "WNGSR history: {self:?}") }
}
impl std::error::Error for WngsrHistoryError {}

fn receipt_order(snapshot: &WngsrSnapshot) -> (u64, u32, Instant, Digest) {
    (snapshot.capture.admission.sequence, snapshot.capture.admission.ordinal,
        snapshot.capture.retrieved_at, snapshot.fingerprint)
}
fn eligible(capture: &WngsrCapture, cut: &QueryCut) -> bool {
    capture.admission.sequence <= cut.sequence()
        && capture.publication.available_by(cut.at())
        && capture.retrieved_at <= cut.at()
        && capture.admission.available_to_decider.available_by(cut.at())
}
fn covered(snapshot: &WngsrSnapshot) -> bool {
    let rights = snapshot.capture.admission.restrictions.rights.sources();
    rights.iter().all(|right| {
        right.source.as_bytes().iter().any(|byte| *byte != 0)
            && right.terms.as_bytes().iter().any(|byte| *byte != 0)
    }) && snapshot.material_sources().iter().all(|source| {
        rights.iter().any(|right| right.source.as_bytes() == source.as_bytes())
    })
}
fn join_restrictions<'a>(
    sources: impl Iterator<Item = &'a SourceRestrictions>,
) -> Result<SourceRestrictions, WngsrHistoryError> {
    let mut label = Label::public();
    let mut rights = RightsManifest::new([])?;
    for source in sources {
        label = label.join(&source.label)?;
        rights = rights.join(&source.rights)?;
    }
    Ok(SourceRestrictions { label, rights })
}
fn project_payload<T>(
    scope: &FilingDecisionScope, restrictions: &[&SourceRestrictions],
    sources: &BTreeSet<SourceSha256>, sender: &Label, context: &ViewContext<'_>,
    materialize: impl FnOnce() -> Result<T, WngsrHistoryError>,
) -> Result<Projected<Result<T, WngsrHistoryError>>, ClaimError> {
    let Ok(mut joined) = join_restrictions(restrictions.iter().copied()) else {
        return Ok(Projected::NotFound);
    };
    joined.label = joined.label.join(sender)?;
    if joined.rights.sources().iter().any(|right| {
        right.source.as_bytes().iter().all(|byte| *byte == 0)
            || right.terms.as_bytes().iter().all(|byte| *byte == 0)
    }) || sources.iter().any(|source| {
        !joined.rights.sources().iter().any(|right| right.source.as_bytes() == source.as_bytes())
    }) { return Ok(Projected::NotFound); }
    let field = ScopeId::parse(WNGSR_SERIES_FIELD)?;
    if joined.rights.sources().iter().any(|source| {
        !context.usage.sources.get(source).is_some_and(|used| used.fields.contains(&field))
    }) { return Ok(Projected::NotFound); }
    let mut usage = context.usage.clone();
    usage.form = DisclosureForm::FreeText;
    let text_context = ViewContext { viewer: context.viewer, policy: context.policy, usage: &usage };
    let allowed = suppress_source_denial(guard(Some(GuardedOutput {
        world: &scope.world, label: &joined.label, existence: &Existence::ContentOnly,
        digest: hash(b"fpline.wngsr-text-disclosure/1"), rights: &joined.rights,
    }), &text_context, || ()))?;
    if !matches!(allowed, Projected::Visible(())) { return Ok(Projected::NotFound); }
    match suppress_source_denial(project_filing_calculation(
        &scope.world, &[], restrictions, sender, context, materialize,
    ))? {
        Projected::Visible(Err(error))
            if error.refusal_code() == Some(RefusalCode::GrantConditionsExceeded.number()) =>
                Ok(Projected::NotFound),
        other => Ok(other),
    }
}
fn suppress_source_denial<T>(result: Result<Projected<T>, ClaimError>) -> Result<Projected<T>, ClaimError> {
    match result {
        Err(ClaimError::Refused(refusal)) if refusal.code == RefusalCode::GrantConditionsExceeded =>
            Ok(Projected::NotFound),
        other => other,
    }
}
fn put_text(out: &mut Vec<u8>, text: &str) {
    out.extend_from_slice(&(text.len() as u64).to_le_bytes());
    out.extend_from_slice(text.as_bytes());
}
fn put_availability(out: &mut Vec<u8>, availability: AvailabilityTime) {
    match availability {
        AvailabilityTime::Unknown => out.push(0),
        AvailabilityTime::Supported(time) => {
            out.push(1);
            out.extend_from_slice(&time.earliest().unix_seconds().to_le_bytes());
            out.extend_from_slice(&time.latest().unix_seconds().to_le_bytes());
        }
    }
}
