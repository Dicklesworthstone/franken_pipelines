//! Pure, bounded eCollection inventory, rollover and monthly reconciliation.
//!
//! Captures are already admitted source-owner inputs. No function fetches,
//! writes a CAS object, creates a HarvestRun or claims a complete operational
//! harvester. Every read checks the current disclosure policy and the original
//! observation cut before exposing source text or coverage diagnostics.
use super::{
    ECOLLECTION_INVENTORY_FIELD, FeedCapture, FeedForm,
    FeedItem, FeedLocator, FeedPeriod, FeedScope, FeedSnapshot, FeedSourceClass,
};
use fpline_claim::{
    ClaimError, DisclosureForm, Existence, FilingDecisionScope, GuardedOutput,
    Label, Projected, QueryCut, RecordError, RefusalCode, RightsManifest, ScopeId,
    SourceRestrictions, SourceSha256, ViewContext, guard, project_filing_calculation,
};
use fpline_core::{Digest, hash::hash};
use fpline_time::{AvailabilityTime, CivilDate, Instant};
use std::{collections::{BTreeMap, BTreeSet}, fmt};

pub const MAX_FEED_CAPTURES: usize = 4096;
pub const MAX_FEED_HISTORY_ITEMS: usize = 1_000_000;
pub const MAX_RECONCILIATION_MONTHS: usize = 1200;

/// The actual implementation pin, not a qualification or admission receipt.
pub fn history_fingerprint() -> Digest {
    hash(include_str!("history.rs").as_bytes())
}

/// An explicit source query month. Until query-calendar semantics are supplied,
/// diagnostics retain both publisher-local and UTC months at an offset boundary.
/// Retrieval is never substituted for the publisher's timestamp.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct FeedMonth {
    year: i32,
    month: u8,
}
impl FeedMonth {
    pub fn new(year: i32, month: u8) -> Result<Self, FeedHistoryError> {
        CivilDate::new(year, month, 1).map_err(|_| FeedHistoryError::InvalidInput)?;
        Ok(Self { year, month })
    }
    pub const fn year(self) -> i32 { self.year }
    pub const fn month(self) -> u8 { self.month }
    fn from_instant(at: Instant) -> Result<Self, FeedHistoryError> {
        let date = at.to_utc().map_err(|_| FeedHistoryError::InvalidInput)?.date();
        Self::new(date.year(), date.month())
    }
    fn next(self) -> Result<Self, FeedHistoryError> {
        if self.month == 12 { Self::new(self.year + 1, 1) }
        else { Self::new(self.year, self.month + 1) }
    }
    fn scope(self) -> FeedScope {
        FeedScope::Month { year: self.year, month: self.month }
    }
}

/// Official submission identity and status are both significant. A changed
/// status remains distinct evidence for the same submission.
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct FeedIdentity {
    pub filing_id: String,
    pub status: String,
}
impl FeedIdentity {
    fn of(item: &FeedItem) -> Self {
        Self { filing_id: item.filing_id.clone(), status: item.status.clone() }
    }
}

/// Immutable provenance of one observed window, including its admission cut.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FeedSnapshotCut {
    pub fingerprint: Digest,
    pub source_sha256: SourceSha256,
    pub retrieved_at: Instant,
    pub admission_sequence: u64,
    pub admission_ordinal: u32,
    pub admission_witness: Digest,
    pub available_to_decider: AvailabilityTime,
}
impl FeedSnapshotCut {
    fn of(snapshot: &FeedSnapshot) -> Self {
        let capture = snapshot.capture();
        Self {
            fingerprint: snapshot.fingerprint(),
            source_sha256: capture.source_sha256,
            retrieved_at: capture.retrieved_at,
            admission_sequence: capture.admission.sequence,
            admission_ordinal: capture.admission.ordinal,
            admission_witness: capture.admission.witness,
            available_to_decider: capture.admission.available_to_decider,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FeedCoverageGapReason {
    EmptyWindow,
    MalformedItem,
    AmbiguousSourceOrder,
    AmbiguousCaptureOrder,
    Discontinuity,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FeedCoverageGap {
    reason: FeedCoverageGapReason,
    before: Option<FeedSnapshotCut>,
    after: FeedSnapshotCut,
    brackets: Vec<FeedIdentity>,
    interval: Option<(Instant, Instant)>,
    affected_months: BTreeSet<FeedMonth>,
}
impl FeedCoverageGap {
    pub const fn reason(&self) -> FeedCoverageGapReason { self.reason }
    pub fn before(&self) -> Option<&FeedSnapshotCut> { self.before.as_ref() }
    pub fn after(&self) -> &FeedSnapshotCut { &self.after }
    pub fn brackets(&self) -> &[FeedIdentity] { &self.brackets }
    /// Inclusive publisher-time brackets; None means no bounded interval can
    /// be established. Such a gap is never discharged by a partial month list.
    pub const fn unresolved_interval(&self) -> Option<(Instant, Instant)> { self.interval }
    pub fn affected_months(&self) -> &BTreeSet<FeedMonth> { &self.affected_months }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FeedTransition {
    before: FeedSnapshotCut,
    after: FeedSnapshotCut,
    overlap: usize,
    newly_exposed: Vec<FeedIdentity>,
    gap: Option<FeedCoverageGap>,
}
impl FeedTransition {
    pub fn before(&self) -> &FeedSnapshotCut { &self.before }
    pub fn after(&self) -> &FeedSnapshotCut { &self.after }
    pub fn overlap_len(&self) -> usize { self.overlap }
    pub fn newly_exposed(&self) -> &[FeedIdentity] { &self.newly_exposed }
    pub fn continuous(&self) -> bool { self.gap.is_none() }
    pub fn coverage_advanced(&self) -> bool {
        self.continuous() && !self.newly_exposed.is_empty()
    }
    pub fn gap(&self) -> Option<&FeedCoverageGap> { self.gap.as_ref() }
}

/// One exact original row locator paired with the capture that contains it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FeedObservation {
    capture: FeedSnapshotCut,
    locator: FeedLocator,
}
impl FeedObservation {
    pub fn capture(&self) -> &FeedSnapshotCut { &self.capture }
    pub fn locator(&self) -> &FeedLocator { &self.locator }
}

#[derive(Clone, Eq, PartialEq)]
pub struct FeedEvidence {
    item: FeedItem,
    item_capture: FeedSnapshotCut,
    captures: Vec<FeedSnapshotCut>,
    observations: Vec<FeedObservation>,
    first_seen: Instant,
}
impl fmt::Debug for FeedEvidence {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FeedEvidence").finish_non_exhaustive()
    }
}
impl FeedEvidence {
    /// All retained fields, raw_xml and locators belong to item_capture.
    pub fn item(&self) -> &FeedItem { &self.item }
    pub fn item_capture(&self) -> &FeedSnapshotCut { &self.item_capture }
    /// Per-capture original item locators. A locator must be resolved against
    /// its own source hash; equivalent rows may have different XML wrappers.
    pub fn observations(&self) -> &[FeedObservation] { &self.observations }
    /// Semantic confirmations, not interchangeable sources for item().locator.
    pub fn captures(&self) -> &[FeedSnapshotCut] { &self.captures }
    pub const fn first_seen(&self) -> Instant { self.first_seen }
}

#[derive(Clone, Eq, PartialEq)]
pub struct FeedSubmission {
    filing_id: String,
    first_seen: Instant,
    evidence: Vec<FeedEvidence>,
}
impl fmt::Debug for FeedSubmission {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FeedSubmission").finish_non_exhaustive()
    }
}
impl FeedSubmission {
    pub fn filing_id(&self) -> &str { &self.filing_id }
    pub const fn first_seen(&self) -> Instant { self.first_seen }
    pub fn evidence(&self) -> &[FeedEvidence] { &self.evidence }
}

/// An authorized immutable view, not a continuing grant. Call project again
/// before reusing retained source text under a new viewer or current policy.
#[derive(Clone, Eq, PartialEq)]
pub struct FeedInventory {
    submissions: Vec<FeedSubmission>,
    transitions: Vec<FeedTransition>,
    gaps: Vec<FeedCoverageGap>,
    parse_gaps: Vec<(FeedSnapshotCut, super::FeedGap)>,
    cut: QueryCut,
    decision: FilingDecisionScope,
    restrictions: SourceRestrictions,
    sources: BTreeSet<SourceSha256>,
    semantic_digest: Digest,
    fingerprint: Digest,
}
impl fmt::Debug for FeedInventory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FeedInventory").finish_non_exhaustive()
    }
}
impl FeedInventory {
    pub fn submissions(&self) -> &[FeedSubmission] { &self.submissions }
    pub fn transitions(&self) -> &[FeedTransition] { &self.transitions }
    pub fn gaps(&self) -> &[FeedCoverageGap] { &self.gaps }
    pub fn parse_gaps(&self) -> &[(FeedSnapshotCut, super::FeedGap)] { &self.parse_gaps }
    pub fn cut(&self) -> &QueryCut { &self.cut }
    pub fn decision(&self) -> &FilingDecisionScope { &self.decision }
    pub fn source_restrictions(&self) -> &SourceRestrictions { &self.restrictions }
    pub fn material_sources(&self) -> &BTreeSet<SourceSha256> { &self.sources }
    /// Sorted semantic evidence set: independent of page order, exact duplicate
    /// pages and capture metadata. fingerprint additionally binds those cuts.
    pub const fn inventory_digest(&self) -> Digest { self.semantic_digest }
    pub const fn fingerprint(&self) -> Digest { self.fingerprint }
    pub fn project(
        &self, sender: &Label, context: &ViewContext<'_>,
    ) -> Result<Projected<Result<Self, FeedHistoryError>>, ClaimError> {
        project_payload(&self.decision, &[&self.restrictions], &self.sources, sender, context, || {
            let mut value = self.clone();
            let label = value.restrictions.label.join(sender)?;
            if label != value.restrictions.label {
                value.fingerprint = view_fingerprint(self.fingerprint, &label);
                value.restrictions.label = label;
            }
            Ok(value)
        })
    }
}

/// Pure immutable source history. Old evidence remains available; overlap can
/// advance a continuity interval but cannot assert that an entire month exists.
#[derive(Clone, Eq, PartialEq)]
pub struct FeedHistory { snapshots: Vec<FeedSnapshot> }
impl fmt::Debug for FeedHistory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FeedHistory").finish_non_exhaustive()
    }
}
impl FeedHistory {
    pub fn new(mut snapshots: Vec<FeedSnapshot>) -> Result<Self, FeedHistoryError> {
        if snapshots.is_empty() || snapshots.len() > MAX_FEED_CAPTURES {
            return Err(FeedHistoryError::Limit);
        }
        let first = &snapshots[0].capture().decision;
        if snapshots.iter().any(|snapshot| &snapshot.capture().decision != first) {
            return Err(FeedHistoryError::SourceMismatch);
        }
        let count = snapshots.iter().try_fold(0_usize, |count, snapshot| {
            count.checked_add(snapshot.items().len()).and_then(|n| n.checked_add(snapshot.gaps().len()))
        }).ok_or(FeedHistoryError::Limit)?;
        if count > MAX_FEED_HISTORY_ITEMS { return Err(FeedHistoryError::Limit); }
        snapshots.sort_by_key(|snapshot| {
            let c = snapshot.capture();
            (c.retrieved_at, c.admission.sequence, c.admission.ordinal, snapshot.fingerprint())
        });
        snapshots.dedup_by_key(|snapshot| snapshot.fingerprint());
        Ok(Self { snapshots })
    }

    pub fn project(
        &self, cut: &QueryCut, sender: &Label, context: &ViewContext<'_>,
    ) -> Result<Projected<Result<FeedInventory, FeedHistoryError>>, ClaimError> {
        let selected: Vec<_> = self.snapshots.iter().filter(|s| eligible(s.capture(), cut)).collect();
        if selected.is_empty() || selected.iter().any(|s| !capture_covered(s.capture())) {
            return Ok(Projected::NotFound);
        }
        let restrictions: Vec<_> = selected.iter().map(|s| &s.capture().admission.restrictions).collect();
        let sources: BTreeSet<_> = selected.iter().flat_map(|s| s.material_sources()).collect();
        project_payload(&self.snapshots[0].capture().decision, &restrictions, &sources, sender, context, || {
            build_inventory(&selected, cut, sender)
        })
    }

    /// Complete is limited to the requested explicit month set. Every month
    /// needs both a month-qualified feed and a source-owner complete official
    /// inventory with the same identities, statuses and descriptors.
    pub fn project_cohort(
        &self,
        months: &BTreeSet<FeedMonth>,
        official: &[OfficialInventory],
        cut: &QueryCut,
        sender: &Label,
        context: &ViewContext<'_>,
    ) -> Result<Projected<Result<FeedCohort, FeedHistoryError>>, ClaimError> {
        if months.is_empty() || months.len() > MAX_RECONCILIATION_MONTHS
            || official.len() > MAX_FEED_CAPTURES
            || official.iter().try_fold(0_usize, |sum, source| sum.checked_add(source.rows.len()))
                .is_none_or(|count| count > MAX_FEED_HISTORY_ITEMS) {
            return Ok(Projected::NotFound);
        }
        let selected: Vec<_> = self.snapshots.iter().filter(|s| eligible(s.capture(), cut)).collect();
        let mut inventory: Vec<_> = official.iter().filter(|s| eligible(&s.capture, cut)).collect();
        inventory.sort_by_key(|source| source.fingerprint);
        inventory.dedup_by_key(|source| source.fingerprint);
        if inventory.iter().any(|s| !capture_covered(&s.capture)) {
            return Ok(Projected::NotFound);
        }
        if selected.is_empty() { return Ok(Projected::NotFound); }
        let restrictions: Vec<_> = selected.iter().map(|s| &s.capture().admission.restrictions)
            .chain(inventory.iter().map(|s| &s.capture.admission.restrictions)).collect();
        let sources: BTreeSet<_> = selected.iter().flat_map(|s| s.material_sources())
            .chain(inventory.iter().map(|s| s.capture.source_sha256)).collect();
        let decision = &self.snapshots[0].capture().decision;
        project_payload(decision, &restrictions, &sources, sender, context, || {
            if months.is_empty() || months.len() > MAX_RECONCILIATION_MONTHS
                || official.len() > MAX_FEED_CAPTURES {
                return Err(FeedHistoryError::Limit);
            }
            if inventory.iter().any(|s| &s.capture.decision != decision) {
                return Err(FeedHistoryError::SourceMismatch);
            }
            let view = build_inventory(&selected, cut, sender)?;
            let reports = months.iter().map(|month| {
                Ok((*month, reconcile_month(*month, &selected, &inventory)?))
            }).collect::<Result<BTreeMap<_, _>, FeedHistoryError>>()?;
            let unresolved_gaps = view.gaps.iter().filter(|gap| {
                gap.affected_months.is_empty()
                    || (gap.affected_months.iter().any(|m| months.contains(m))
                        && gap.affected_months.iter().any(|m| !reports.get(m).is_some_and(MonthReconciliation::complete)))
            }).cloned().collect::<Vec<_>>();
            let complete = reports.values().all(MonthReconciliation::complete) && unresolved_gaps.is_empty();
            let mut all_restrictions = join_restrictions(restrictions.iter().copied())?;
            all_restrictions.label = all_restrictions.label.join(sender)?;
            let mut canonical = b"fpline.ecollection-cohort/1\0".to_vec();
    canonical.extend_from_slice(history_fingerprint().as_bytes());
            canonical.extend_from_slice(view.fingerprint.as_bytes());
            for month in months { put_month(&mut canonical, *month); }
            for source in &inventory { canonical.extend_from_slice(source.fingerprint.as_bytes()); }
            canonical.extend_from_slice(all_restrictions.label.digest().as_bytes());
            Ok(FeedCohort {
                inventory: view, months: reports, unresolved_gaps, complete,
                restrictions: all_restrictions, sources: sources.clone(),
                fingerprint: hash(&canonical),
            })
        })
    }
}

/// Source-owner handoff from an official Public Submission History inventory.
/// The constructor checks its shape and provenance but does not parse a portal
/// response, authenticate the publisher, or mint the supplied admission. The
/// source owner is responsible for binding these rows and complete-month
/// assertion to the exact captured bytes and the retained source restrictions.
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct OfficialSubmission {
    pub filing_id: String,
    pub status: String,
    pub cid: String,
    pub form: FeedForm,
    pub year: i32,
    pub period: FeedPeriod,
    pub source_class: FeedSourceClass,
}
impl OfficialSubmission {
    fn identity(&self) -> FeedIdentity {
        FeedIdentity { filing_id: self.filing_id.clone(), status: self.status.clone() }
    }
    fn from_item(item: &FeedItem) -> Self {
        Self {
            filing_id: item.filing_id.clone(), status: item.status.clone(),
            cid: item.cid.clone(), form: item.form, year: item.year,
            period: item.period, source_class: item.source_class,
        }
    }

}

#[derive(Clone, Eq, PartialEq)]
pub struct OfficialInventory {
    month: FeedMonth,
    capture: FeedCapture,
    rows: BTreeSet<OfficialSubmission>,
    complete: bool,
    fingerprint: Digest,
}
impl fmt::Debug for OfficialInventory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OfficialInventory").finish_non_exhaustive()
    }
}
impl OfficialInventory {
    pub fn from_admitted_rows(
        month: FeedMonth, capture: FeedCapture, rows: Vec<OfficialSubmission>,
        complete: bool,
    ) -> Result<Self, FeedHistoryError> {
        if capture.feed_scope != month.scope() || rows.len() > MAX_FEED_HISTORY_ITEMS {
            return Err(FeedHistoryError::InvalidInput);
        }
        capture.admission.fingerprint()?;
        if !capture_covered(&capture)
            || capture.decision.observation_policy.as_bytes().iter().all(|v| *v == 0)
            || capture.source_sha256.as_bytes().iter().all(|v| *v == 0)
            || capture.admission.witness.as_bytes().iter().all(|v| *v == 0) {
            return Err(FeedHistoryError::InvalidInput);
        }
        for row in &rows {
            if row.filing_id.is_empty() || row.filing_id.len() > 256
                || !row.filing_id.bytes().all(|v| v.is_ascii_digit())
                || row.status.is_empty() || row.status.len() > 1024
                || row.cid.len() != 7 || !row.cid.starts_with('C')
                || !row.cid[1..].bytes().all(|v| v.is_ascii_digit())
                || !(1..=9999).contains(&row.year)
                || matches!(row.period, FeedPeriod::Quarter(q) if !(1..=4).contains(&q)) {
                return Err(FeedHistoryError::InvalidInput);
            }
        }
        let rows: BTreeSet<_> = rows.into_iter().collect();
        let mut canonical = b"fpline.ecollection-official-inventory/1\0".to_vec();
    canonical.extend_from_slice(history_fingerprint().as_bytes());
        put_month(&mut canonical, month);
        put_capture(&mut canonical, &capture);
        canonical.push(u8::from(complete));
        for row in &rows { put_official(&mut canonical, row); }
        let fingerprint = hash(&canonical);
        Ok(Self { month, capture, rows, complete, fingerprint })
    }
    pub const fn month(&self) -> FeedMonth { self.month }
    pub fn capture(&self) -> &FeedCapture { &self.capture }
    pub const fn fingerprint(&self) -> Digest { self.fingerprint }
    // Rows intentionally have no unguarded getter; project_cohort checks the
    // official evidence together with every feed source before reconciling.
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum MonthReconciliationIssue {
    MissingFeed,
    MissingOfficial,
    IncompleteOfficial,
    /// The roster was taken from bytes that are also one of the feed captures
    /// it should check, so its agreement with them is not a second source.
    OfficialSharesFeedSource { source: SourceSha256 },
    OfficialDisagreement,
    MalformedMonthFeed { snapshot: Digest },
    MissingFromFeed { identity: FeedIdentity },
    MissingFromOfficial { identity: FeedIdentity },
    DescriptorConflict { identity: FeedIdentity },
    SourceClassConflict { identity: FeedIdentity },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MonthReconciliation {
    month: FeedMonth,
    issues: Vec<MonthReconciliationIssue>,
    feed_sources: BTreeSet<SourceSha256>,
    official_sources: BTreeSet<SourceSha256>,
    reconciled: BTreeSet<OfficialSubmission>,
}
impl MonthReconciliation {
    pub const fn month(&self) -> FeedMonth { self.month }
    pub fn complete(&self) -> bool { self.issues.is_empty() }
    pub fn issues(&self) -> &[MonthReconciliationIssue] { &self.issues }
    pub fn feed_sources(&self) -> &BTreeSet<SourceSha256> { &self.feed_sources }
    pub fn official_sources(&self) -> &BTreeSet<SourceSha256> { &self.official_sources }
    /// Exact official rows that have a corresponding feed identity/status and
    /// compatible descriptors. A partial list never implies complete coverage.
    pub fn reconciled(&self) -> &BTreeSet<OfficialSubmission> { &self.reconciled }
}

#[derive(Clone, Eq, PartialEq)]
pub struct FeedCohort {
    inventory: FeedInventory,
    months: BTreeMap<FeedMonth, MonthReconciliation>,
    unresolved_gaps: Vec<FeedCoverageGap>,
    complete: bool,
    restrictions: SourceRestrictions,
    sources: BTreeSet<SourceSha256>,
    fingerprint: Digest,
}
impl fmt::Debug for FeedCohort {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FeedCohort").finish_non_exhaustive()
    }
}
impl FeedCohort {
    pub fn inventory(&self) -> &FeedInventory { &self.inventory }
    pub fn months(&self) -> &BTreeMap<FeedMonth, MonthReconciliation> { &self.months }
    pub fn unresolved_gaps(&self) -> &[FeedCoverageGap] { &self.unresolved_gaps }
    pub const fn complete(&self) -> bool { self.complete }
    pub const fn fingerprint(&self) -> Digest { self.fingerprint }
    pub fn source_restrictions(&self) -> &SourceRestrictions { &self.restrictions }
    pub fn material_sources(&self) -> &BTreeSet<SourceSha256> { &self.sources }
    pub fn project(
        &self, sender: &Label, context: &ViewContext<'_>,
    ) -> Result<Projected<Result<Self, FeedHistoryError>>, ClaimError> {
        project_payload(&self.inventory.decision, &[&self.restrictions], &self.sources, sender, context, || {
            let mut value = self.clone();
            let label = value.restrictions.label.join(sender)?;
            if label != value.restrictions.label {
                value.fingerprint = view_fingerprint(self.fingerprint, &label);
                value.restrictions.label = label;
            }
            let inventory_label = value.inventory.restrictions.label.join(sender)?;
            if inventory_label != value.inventory.restrictions.label {
                value.inventory.fingerprint = view_fingerprint(value.inventory.fingerprint, &inventory_label);
                value.inventory.restrictions.label = inventory_label;
            }
            Ok(value)
        })
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum FeedHistoryError {
    Limit,
    InvalidInput,
    SourceMismatch,
    AvailabilityLookahead,
    Record(RecordError),
}
impl FeedHistoryError {
    pub const fn refusal_code(&self) -> Option<u16> {
        match self {
            Self::SourceMismatch => Some(247),
            Self::AvailabilityLookahead => Some(208),
            Self::Record(error) => error.refusal_code(),
            _ => None,
        }
    }
}
impl From<ClaimError> for FeedHistoryError {
    fn from(value: ClaimError) -> Self { Self::Record(value.into()) }
}
impl From<RecordError> for FeedHistoryError {
    fn from(value: RecordError) -> Self { Self::Record(value) }
}
impl fmt::Display for FeedHistoryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "eCollection history: {self:?}")
    }
}
impl std::error::Error for FeedHistoryError {}

fn build_inventory(
    selected: &[&FeedSnapshot], cut: &QueryCut, sender: &Label,
) -> Result<FeedInventory, FeedHistoryError> {
    let mut rows: BTreeMap<String, BTreeMap<Digest, FeedEvidence>> = BTreeMap::new();
    let mut sources = BTreeSet::new();
    let mut semantic_rows = BTreeSet::new();
    let mut semantic_gaps = BTreeSet::new();
    let mut parse_gaps = Vec::new();
    let mut canonical = b"fpline.ecollection-history-view/1\0".to_vec();
    canonical.extend_from_slice(history_fingerprint().as_bytes());
    put_text(&mut canonical, cut.anchor().as_str());
    canonical.extend_from_slice(&cut.sequence().to_le_bytes());
    canonical.extend_from_slice(&cut.at().unix_seconds().to_le_bytes());
    for snapshot in selected {
        canonical.extend_from_slice(snapshot.fingerprint().as_bytes());
        sources.extend(snapshot.material_sources());
        let pin = FeedSnapshotCut::of(snapshot);
        for gap in snapshot.gaps() {
            semantic_gaps.insert(gap.inventory_fingerprint());
            parse_gaps.push((pin.clone(), gap.clone()));
        }
        for item in snapshot.items() {
            if item.publication.instant > cut.at() || item.updated.instant > cut.at() {
                return Err(FeedHistoryError::AvailabilityLookahead);
            }
            let digest = item.inventory_fingerprint();
            semantic_rows.insert(digest);
            let row = rows.entry(item.filing_id.clone()).or_default()
                .entry(digest).or_insert_with(|| FeedEvidence {
                    item: item.clone(), item_capture: pin.clone(), captures: Vec::new(),
                    observations: Vec::new(), first_seen: pin.retrieved_at,
                });
            row.first_seen = row.first_seen.min(pin.retrieved_at);
            row.observations.push(FeedObservation { capture: pin.clone(), locator: item.locator.clone() });
            if row.captures.last().is_none_or(|old| old.fingerprint != pin.fingerprint) {
                row.captures.push(pin.clone());
            }
        }
    }
    let mut semantic = b"fpline.ecollection-inventory/1\0".to_vec();
    semantic.extend_from_slice(&(semantic_rows.len() as u64).to_le_bytes());
    for row in semantic_rows { semantic.extend_from_slice(row.as_bytes()); }
    semantic.extend_from_slice(&(semantic_gaps.len() as u64).to_le_bytes());
    for gap in semantic_gaps { semantic.extend_from_slice(gap.as_bytes()); }
    let submissions = rows.into_iter().map(|(filing_id, entries)| {
        let evidence: Vec<_> = entries.into_values().collect();
        let first_seen = evidence.iter().map(|e| e.first_seen).min()
            .expect("each retained submission has an evidence entry");
        FeedSubmission { filing_id, first_seen, evidence }
    }).collect();
    let current: Vec<_> = selected.iter().copied()
        .filter(|s| s.capture().feed_scope == FeedScope::Current).collect();
    let mut gaps = Vec::new();
    if let Some(first) = current.first()
        && let Some(reason) = invalid_window(first) {
        gaps.push(make_gap(None, first, reason)?);
    }
    let mut transitions = Vec::new();
    for pair in current.windows(2) {
        let transition = transition(pair[0], pair[1])?;
        if let Some(gap) = &transition.gap { gaps.push(gap.clone()); }
        transitions.push(transition);
    }
    let mut restrictions = join_restrictions(selected.iter().map(|s| &s.capture().admission.restrictions))?;
    restrictions.label = restrictions.label.join(sender)?;
    canonical.extend_from_slice(restrictions.label.digest().as_bytes());
    Ok(FeedInventory {
        submissions, transitions, gaps, parse_gaps, cut: cut.clone(),
        decision: selected[0].capture().decision.clone(), restrictions, sources,
        semantic_digest: hash(&semantic), fingerprint: hash(&canonical),
    })
}

fn invalid_window(snapshot: &FeedSnapshot) -> Option<FeedCoverageGapReason> {
    if !snapshot.gaps().is_empty() { return Some(FeedCoverageGapReason::MalformedItem); }
    if snapshot.items().is_empty() { return Some(FeedCoverageGapReason::EmptyWindow); }
    let mut identities = BTreeSet::new();
    let mut previous = None;
    for item in snapshot.items() {
        let Some(at) = item.order_time() else {
            return Some(FeedCoverageGapReason::AmbiguousSourceOrder);
        };
        if previous.is_some_and(|old| old <= at) || !identities.insert(FeedIdentity::of(item)) {
            return Some(FeedCoverageGapReason::AmbiguousSourceOrder);
        }
        previous = Some(at);
    }
    None
}

fn transition(
    older: &FeedSnapshot, newer: &FeedSnapshot,
) -> Result<FeedTransition, FeedHistoryError> {
    let old: Vec<_> = older.items().iter().map(FeedIdentity::of).collect();
    let new: Vec<_> = newer.items().iter().map(FeedIdentity::of).collect();
    let invalid = invalid_window(older).or_else(|| invalid_window(newer)).or_else(|| {
        (older.capture().retrieved_at == newer.capture().retrieved_at
            && older.inventory_digest() != newer.inventory_digest())
            .then_some(FeedCoverageGapReason::AmbiguousCaptureOrder)
    });
    let overlap = if invalid.is_none() {
        (1..=old.len().min(new.len())).rev()
            .find(|n| new[new.len()-*n..] == old[..*n]).unwrap_or(0)
    } else { 0 };
    let gap = if let Some(reason) = invalid {
        Some(make_gap(Some(older), newer, reason)?)
    } else if overlap == 0 {
        Some(make_gap(Some(older), newer, FeedCoverageGapReason::Discontinuity)?)
    } else { None };
    let newly_exposed = if gap.is_none() { new[..new.len()-overlap].to_vec() } else { Vec::new() };
    Ok(FeedTransition {
        before: FeedSnapshotCut::of(older), after: FeedSnapshotCut::of(newer),
        overlap, newly_exposed, gap,
    })
}

fn make_gap(
    older: Option<&FeedSnapshot>, newer: &FeedSnapshot, reason: FeedCoverageGapReason,
) -> Result<FeedCoverageGap, FeedHistoryError> {
    let observed: Vec<_> = older.into_iter().flat_map(|s| s.items()).chain(newer.items())
        .collect();
    let mut bracketed: Vec<_> = observed.iter()
        .map(|item| (item.publication.instant, FeedIdentity::of(item))).collect();
    bracketed.sort();
    let interval = match (bracketed.first(), bracketed.last()) {
        (Some(first), Some(last)) => Some((first.0, last.0)),
        _ => None,
    };
    // Ordinary disjoint windows have tighter evidenced brackets: old newest,
    // new oldest. An interior hole or invalid order keeps the conservative
    // complete observed span rather than guessing an omitted row's timestamp.
    let interval = if reason == FeedCoverageGapReason::Discontinuity {
        match (older.and_then(|s| s.items().first()), newer.items().last()) {
            (Some(old), Some(new)) if old.publication.instant < new.publication.instant =>
                Some((old.publication.instant, new.publication.instant)),
            _ => interval,
        }
    } else { interval };
    let mut brackets = Vec::new();
    let mut affected_months = BTreeSet::new();
    if let Some((start, end)) = interval {
        for (at, identity) in &bracketed {
            if (*at == start || *at == end) && !brackets.contains(identity) {
                brackets.push(identity.clone());
            }
        }
        let mut candidate_months = BTreeSet::from([
            FeedMonth::from_instant(start)?, FeedMonth::from_instant(end)?,
        ]);
        for item in &observed {
            if start <= item.publication.instant && item.publication.instant <= end {
                candidate_months.extend(publication_months(item)?);
            }
        }
        let mut month = *candidate_months.first().ok_or(FeedHistoryError::InvalidInput)?;
        let last = *candidate_months.last().ok_or(FeedHistoryError::InvalidInput)?;
        loop {
            affected_months.insert(month);
            if month == last { break; }
            if affected_months.len() >= MAX_RECONCILIATION_MONTHS {
                return Err(FeedHistoryError::Limit);
            }
            month = month.next()?;
        }
    }
    // An unparseable item can lie outside the remaining valid rows, and an
    // empty window supplies no publisher boundary at all. Neither may be
    // bounded using only the other window's item dates or a fetch timestamp.
    let unbounded = matches!(reason,
        FeedCoverageGapReason::MalformedItem | FeedCoverageGapReason::EmptyWindow);
    if unbounded { affected_months.clear(); }
    Ok(FeedCoverageGap {
        reason, before: older.map(FeedSnapshotCut::of), after: FeedSnapshotCut::of(newer),
        brackets, interval: if unbounded { None } else { interval }, affected_months,
    })
}

fn reconcile_month(
    month: FeedMonth, snapshots: &[&FeedSnapshot], inventories: &[&OfficialInventory],
) -> Result<MonthReconciliation, FeedHistoryError> {
    let feeds: Vec<_> = snapshots.iter().copied()
        .filter(|s| s.capture().feed_scope == month.scope()).collect();
    let official: Vec<_> = inventories.iter().copied().filter(|s| s.month == month).collect();
    let mut issues = Vec::new();
    if feeds.is_empty() { issues.push(MonthReconciliationIssue::MissingFeed); }
    if official.is_empty() { issues.push(MonthReconciliationIssue::MissingOfficial); }
    if !official.is_empty() && !official.iter().any(|s| s.complete) {
        issues.push(MonthReconciliationIssue::IncompleteOfficial);
    }
    let feed_bytes: BTreeSet<_> = snapshots.iter().map(|s| s.capture().source_sha256).collect();
    let shared: BTreeSet<_> = official.iter().map(|s| s.capture.source_sha256)
        .filter(|source| feed_bytes.contains(source)).collect();
    issues.extend(shared.into_iter()
        .map(|source| MonthReconciliationIssue::OfficialSharesFeedSource { source }));
    let complete_sets: Vec<_> = official.iter().filter(|s| s.complete).map(|s| &s.rows).collect();
    if complete_sets.windows(2).any(|pair| pair[0] != pair[1])
        || complete_sets.first().is_some_and(|full| official.iter().any(|source| !source.rows.is_subset(full))) {
        issues.push(MonthReconciliationIssue::OfficialDisagreement);
    }
    for feed in &feeds {
        if !feed.gaps().is_empty() {
            issues.push(MonthReconciliationIssue::MalformedMonthFeed { snapshot: feed.fingerprint() });
        }
    }
    let mut feed_rows: BTreeMap<FeedIdentity, BTreeSet<OfficialSubmission>> = BTreeMap::new();
    for item in feeds.iter().flat_map(|s| s.items()) {
        let row = OfficialSubmission::from_item(item);
        feed_rows.entry(row.identity()).or_default().insert(row);
    }
    let mut official_rows: BTreeMap<FeedIdentity, BTreeSet<OfficialSubmission>> = BTreeMap::new();
    for row in official.iter().flat_map(|s| s.rows.iter()) {
        official_rows.entry(row.identity()).or_default().insert(row.clone());
    }
    let mut observed_rows: BTreeMap<FeedIdentity, BTreeSet<OfficialSubmission>> = BTreeMap::new();
    for item in snapshots.iter().copied()
        .filter(|s| s.capture().feed_scope == FeedScope::Current)
        .flat_map(|s| s.items()) {
        if publication_months(item)?.contains(&month) {
            let row = OfficialSubmission::from_item(item);
            observed_rows.entry(row.identity()).or_default().insert(row);
        }
    }
    let identities: BTreeSet<_> = feed_rows.keys().chain(official_rows.keys())
        .chain(observed_rows.keys()).cloned().collect();
    let mut reconciled = BTreeSet::new();
    for identity in identities {
        let feed = feed_rows.get(&identity);
        let source = official_rows.get(&identity);
        if feed.is_none() {
            issues.push(MonthReconciliationIssue::MissingFromFeed { identity: identity.clone() });
        }
        if source.is_none() {
            issues.push(MonthReconciliationIssue::MissingFromOfficial { identity: identity.clone() });
        }
        let (Some(feed), Some(source)) = (feed, source) else { continue; };
        let mut observed_feed = feed.clone();
        if let Some(observed) = observed_rows.get(&identity) {
            observed_feed.extend(observed.iter().cloned());
        }
        let feed = &observed_feed;
        // All retained descriptors for one exact identity must agree. Use
        // bounded ordered sets, not an all-pairs scan of untrusted rows.
        let feed_descriptors: BTreeSet<_> = feed.iter()
            .map(|row| (&row.cid, row.form, row.year, row.period)).collect();
        let official_descriptors: BTreeSet<_> = source.iter()
            .map(|row| (&row.cid, row.form, row.year, row.period)).collect();
        if feed_descriptors.len() != 1 || official_descriptors.len() != 1
            || feed_descriptors != official_descriptors {
            issues.push(MonthReconciliationIssue::DescriptorConflict { identity });
            continue;
        }
        // An unknown RSS class may bind to one independently admitted known
        // official class. It cannot satisfy both original and migrated rows.
        let classes: BTreeSet<_> = source.iter().map(|row| row.source_class).collect();
        let feed_classes: BTreeSet<_> = feed.iter().map(|row| row.source_class).collect();
        let unknown_feed = feed_classes.contains(&FeedSourceClass::Unknown);
        let conflict = classes.contains(&FeedSourceClass::Unknown)
            || (unknown_feed && classes.len() != 1)
            || feed_classes.iter().any(|class| {
                *class != FeedSourceClass::Unknown && !classes.contains(class)
            })
            || classes.iter().any(|class| {
                !feed_classes.contains(class) && !(unknown_feed && classes.len() == 1)
            });
        if conflict {
            issues.push(MonthReconciliationIssue::SourceClassConflict { identity });
            continue;
        }
        reconciled.extend(source.iter().cloned());
    }
    Ok(MonthReconciliation {
        month, issues,
        feed_sources: feeds.iter().map(|s| s.capture().source_sha256).collect(),
        official_sources: official.iter().map(|s| s.capture.source_sha256).collect(),
        reconciled,
    })
}

/// The endpoint's month calendar is not inferred from a timestamp's UTC
/// conversion. Preserve source civil and UTC possibilities, including Atom's
/// explicit offset, so a month-boundary row cannot vanish from reconciliation.
fn publication_months(item: &FeedItem) -> Result<BTreeSet<FeedMonth>, FeedHistoryError> {
    let mut months = BTreeSet::from([
        FeedMonth::from_instant(item.publication.instant)?,
        FeedMonth::from_instant(item.updated.instant)?,
    ]);
    let fields: Vec<_> = item.publication.raw.split_ascii_whitespace().collect();
    let fields = match fields.len() {
        6 => &fields[1..],
        5 => fields.as_slice(),
        _ => return Err(FeedHistoryError::InvalidInput),
    };
    let year = fields[2].parse::<i32>().map_err(|_| FeedHistoryError::InvalidInput)?;
    let month = match fields[1] {
        "Jan" => 1, "Feb" => 2, "Mar" => 3, "Apr" => 4, "May" => 5, "Jun" => 6,
        "Jul" => 7, "Aug" => 8, "Sep" => 9, "Oct" => 10, "Nov" => 11, "Dec" => 12,
        _ => return Err(FeedHistoryError::InvalidInput),
    };
    months.insert(FeedMonth::new(year, month)?);
    let atom = &item.updated.raw;
    let year = atom.get(..4).ok_or(FeedHistoryError::InvalidInput)?.parse::<i32>()
        .map_err(|_| FeedHistoryError::InvalidInput)?;
    let month = atom.get(5..7).ok_or(FeedHistoryError::InvalidInput)?.parse::<u8>()
        .map_err(|_| FeedHistoryError::InvalidInput)?;
    months.insert(FeedMonth::new(year, month)?);
    Ok(months)
}

fn capture_covered(capture: &FeedCapture) -> bool {
    let rights = capture.admission.restrictions.rights.sources();
    rights.iter().any(|right| right.source.as_bytes() == capture.source_sha256.as_bytes())
        && rights.iter().all(|right| {
            right.source.as_bytes().iter().any(|byte| *byte != 0)
                && right.terms.as_bytes().iter().any(|byte| *byte != 0)
        })
}
fn eligible(capture: &FeedCapture, cut: &QueryCut) -> bool {
    capture.admission.sequence <= cut.sequence()
        && capture.retrieved_at <= cut.at()
        && capture.admission.available_to_decider.available_by(cut.at())
}
fn join_restrictions<'a>(
    values: impl Iterator<Item = &'a SourceRestrictions>,
) -> Result<SourceRestrictions, FeedHistoryError> {
    let mut label = Label::public();
    let mut rights = RightsManifest::new([])?;
    for value in values {
        label = label.join(&value.label)?;
        rights = rights.join(&value.rights)?;
    }
    Ok(SourceRestrictions { label, rights })
}
pub(super) fn project_payload<T>(
    decision: &FilingDecisionScope,
    restrictions: &[&SourceRestrictions],
    material_sources: &BTreeSet<SourceSha256>,
    sender: &Label,
    context: &ViewContext<'_>,
    materialize: impl FnOnce() -> Result<T, FeedHistoryError>,
) -> Result<Projected<Result<T, FeedHistoryError>>, ClaimError> {
    let Ok(mut joined) = join_restrictions(restrictions.iter().copied()) else {
        return Ok(Projected::NotFound);
    };
    joined.label = joined.label.join(sender)?;
    if joined.rights.sources().iter().any(|right| {
        right.source.as_bytes().iter().all(|byte| *byte == 0)
            || right.terms.as_bytes().iter().all(|byte| *byte == 0)
    }) || material_sources.iter().any(|source| {
        !joined.rights.sources().iter().any(|right| right.source.as_bytes() == source.as_bytes())
    }) {
        return Ok(Projected::NotFound);
    }
    let Ok(field) = ScopeId::parse(ECOLLECTION_INVENTORY_FIELD) else {
        return Ok(Projected::NotFound);
    };
    if joined.rights.sources().iter().any(|source| {
        !context.usage.sources.get(source).is_some_and(|used| used.fields.contains(&field))
    }) {
        return Ok(Projected::NotFound);
    }
    let mut usage = context.usage.clone();
    usage.form = DisclosureForm::FreeText;
    let text_context = ViewContext { viewer: context.viewer, policy: context.policy, usage: &usage };
    let allowed = suppress_source_denial(guard(
        Some(GuardedOutput {
            world: &decision.world, label: &joined.label,
            existence: &Existence::ContentOnly,
            digest: hash(b"fpline.ecollection-text-disclosure/1"),
            rights: &joined.rights,
        }), &text_context, || (),
    ))?;
    if !matches!(allowed, Projected::Visible(())) {
        return Ok(Projected::NotFound);
    }
    let projected = suppress_source_denial(project_filing_calculation(
        &decision.world, &[], restrictions, sender, context, materialize,
    ))?;
    match projected {
        // The typed-record guard runs inside the lazy calculation callback.
        // Its authorization refusal has the same whole-result suppression as
        // an outer source-right denial; domain and malformed-input errors do not.
        Projected::Visible(Err(error))
            if error.refusal_code() == Some(RefusalCode::GrantConditionsExceeded.number()) =>
                Ok(Projected::NotFound),
        other => Ok(other),
    }
}

fn suppress_source_denial<T>(
    result: Result<Projected<T>, ClaimError>,
) -> Result<Projected<T>, ClaimError> {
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
fn put_month(out: &mut Vec<u8>, month: FeedMonth) {
    out.extend_from_slice(&month.year.to_le_bytes());
    out.push(month.month);
}
fn put_capture(out: &mut Vec<u8>, capture: &FeedCapture) {
    out.extend_from_slice(capture.source_sha256.as_bytes());
    out.extend_from_slice(&capture.retrieved_at.unix_seconds().to_le_bytes());
    match capture.feed_scope {
        FeedScope::Current => out.push(0),
        FeedScope::Month { year, month } => {
            out.push(1); out.extend_from_slice(&year.to_le_bytes()); out.push(month);
        }
    }
    let world = capture.decision.world.to_canonical_bytes();
    out.extend_from_slice(&(world.len() as u64).to_le_bytes());
    out.extend_from_slice(&world);
    for text in [
        capture.decision.context.as_str(), capture.decision.principal.as_str(),
    ] { put_text(out, text); }
    out.extend_from_slice(capture.decision.observation_policy.as_bytes());
    out.extend_from_slice(&capture.admission.sequence.to_le_bytes());
    out.extend_from_slice(&capture.admission.ordinal.to_le_bytes());
    match capture.admission.available_to_decider {
        AvailabilityTime::Unknown => out.push(0),
        AvailabilityTime::Supported(at) => {
            out.push(1);
            out.extend_from_slice(&at.earliest().unix_seconds().to_le_bytes());
            out.extend_from_slice(&at.latest().unix_seconds().to_le_bytes());
        }
    }
    out.extend_from_slice(capture.admission.witness.as_bytes());
    out.extend_from_slice(capture.admission.restrictions.label.digest().as_bytes());
    out.extend_from_slice(&(capture.admission.restrictions.rights.sources().len() as u64).to_le_bytes());
    for source in capture.admission.restrictions.rights.sources() {
        out.extend_from_slice(source.source.as_bytes());
        out.extend_from_slice(source.terms.as_bytes());
    }
}
fn put_official(out: &mut Vec<u8>, row: &OfficialSubmission) {
    for text in [&row.filing_id, &row.status, &row.cid] { put_text(out, text); }
    out.push(match row.form {
        FeedForm::Form1 => 1, FeedForm::Form1F => 2, FeedForm::Form2 => 3,
        FeedForm::Form2A => 4, FeedForm::Form3QGas => 5, FeedForm::Form3QElectric => 6,
        FeedForm::Form6 => 7, FeedForm::Form6Q => 8, FeedForm::Form60 => 9,
        FeedForm::Form714 => 10,
    });
    out.extend_from_slice(&row.year.to_le_bytes());
    match row.period {
        FeedPeriod::Annual => out.push(0),
        FeedPeriod::Quarter(quarter) => { out.push(1); out.push(quarter); }
    }
    out.push(match row.source_class {
        FeedSourceClass::Unknown => 0, FeedSourceClass::Original => 1,
        FeedSourceClass::Amended => 2, FeedSourceClass::Migrated => 3,
    });
}
fn view_fingerprint(base: Digest, label: &Label) -> Digest {
    let mut bytes = b"fpline.ecollection-projected-label/1\0".to_vec();
    bytes.extend_from_slice(base.as_bytes());
    bytes.extend_from_slice(label.digest().as_bytes());
    hash(&bytes)
}
