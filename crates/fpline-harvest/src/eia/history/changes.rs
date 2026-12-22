//! The publisher's weekly net change, with its own report vintage. A later
//! report's previous-week stock does not revise the earlier reported change.
use super::*;

/// One report's explicit net-change field for its current week. Both printed
/// week boundaries are retained; no subtraction of stock vintages is involved.
#[derive(Clone, Eq, PartialEq)]
pub struct WngsrSelectedChange {
    region: WngsrRegion,
    previous_week_ending: CivilDate,
    week_ending: CivilDate,
    net_change: WngsrMeasure,
    capture: WngsrCapture,
    snapshot: Digest,
    first_retained: WngsrPublication,
}
impl fmt::Debug for WngsrSelectedChange {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WngsrSelectedChange").finish_non_exhaustive()
    }
}
impl WngsrSelectedChange {
    pub const fn region(&self) -> WngsrRegion { self.region }
    pub const fn previous_week_ending(&self) -> CivilDate { self.previous_week_ending }
    pub const fn week_ending(&self) -> CivilDate { self.week_ending }
    pub fn net_change(&self) -> &WngsrMeasure { &self.net_change }
    pub fn capture(&self) -> &WngsrCapture { &self.capture }
    pub const fn snapshot_fingerprint(&self) -> Digest { self.snapshot }
    pub fn first_retained_publication(&self) -> &WngsrPublication { &self.first_retained }
}

/// A guarded weekly-change series. This is a distinct quantity and identity
/// from working-gas stocks or implied flow, not a prospective forecast or a
/// certification of first public disclosure. Re-project for later disclosure.
#[derive(Clone, Eq, PartialEq)]
pub struct WngsrChangeSeriesView {
    region: WngsrRegion,
    policy: WngsrVintagePolicy,
    observations: Vec<WngsrSelectedChange>,
    cut: QueryCut,
    scope: FilingDecisionScope,
    restrictions: SourceRestrictions,
    sources: BTreeSet<SourceSha256>,
    witnesses: BTreeSet<Digest>,
    material_sequence: u64,
    material_availability: AvailabilityTime,
    fingerprint: Digest,
}
impl fmt::Debug for WngsrChangeSeriesView {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WngsrChangeSeriesView").finish_non_exhaustive()
    }
}
impl WngsrChangeSeriesView {
    pub const fn region(&self) -> WngsrRegion { self.region }
    pub const fn vintage_policy(&self) -> WngsrVintagePolicy { self.policy }
    pub fn observations(&self) -> &[WngsrSelectedChange] { &self.observations }
    pub fn observation(&self, week: CivilDate) -> Option<&WngsrSelectedChange> {
        self.observations.binary_search_by_key(&week, |row| row.week_ending)
            .ok().map(|index| &self.observations[index])
    }
    /// The latest reported week stays latest even if its selected change is
    /// unavailable or annotated. There is no last-numeric-value fallback.
    pub fn last_available(&self) -> Option<&WngsrSelectedChange> { self.observations.last() }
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
                let mut out = b"fpline.wngsr-net-change-series-taint/1\0".to_vec();
                out.extend_from_slice(self.fingerprint.as_bytes());
                out.extend_from_slice(view.restrictions.label.digest().as_bytes());
                view.fingerprint = hash(&out);
            }
            Ok(view)
        })
    }
}

impl WngsrHistory {
    /// Select the reported net-change field of each eligible current-week
    /// report. Its earlier stock column contributes no additional change row.
    /// Rights and all material clocks are checked before selection diagnostics.
    pub fn project_region_changes(
        &self, region: WngsrRegion, policy: WngsrVintagePolicy, cut: &QueryCut,
        sender: &Label, context: &ViewContext<'_>,
    ) -> Result<Projected<Result<WngsrChangeSeriesView, WngsrHistoryError>>, ClaimError> {
        self.project_history(cut, sender, context, |snapshots, sources| {
            select_changes(snapshots, region, policy, cut, sources, sender)
        })
    }
}

fn select_changes(
    snapshots: &[&WngsrSnapshot], region: WngsrRegion, policy: WngsrVintagePolicy,
    cut: &QueryCut, sources: BTreeSet<SourceSha256>, sender: &Label,
) -> Result<WngsrChangeSeriesView, WngsrHistoryError> {
    let revisions = publisher_revisions(snapshots)?;
    let mut rows: BTreeMap<CivilDate, WngsrSelectedChange> = BTreeMap::new();
    for &snapshot in revisions.values() {
        let AvailabilityTime::Supported(publication) = snapshot.capture.publication else {
            return Err(WngsrHistoryError::AvailabilityLookahead);
        };
        let week_ending = snapshot.report.current_week();
        let report_row = snapshot.report.row(region).ok_or(EiaError::IncompleteRegions)?;
        let first = rows.get(&week_ending).map(|row| row.first_retained.clone())
            .unwrap_or(WngsrPublication {
                revision: snapshot.capture.revision, publication,
                source_sha256: snapshot.capture.source_sha256,
                publication_source: snapshot.capture.publication_source,
                revision_source: snapshot.capture.revision_source,
                snapshot: snapshot.fingerprint,
            });
        if policy == WngsrVintagePolicy::LatestAsKnownAt || !rows.contains_key(&week_ending) {
            rows.insert(week_ending, WngsrSelectedChange {
                region, previous_week_ending: snapshot.report.previous_week(), week_ending,
                net_change: report_row.net_change.clone(), capture: snapshot.capture.clone(),
                snapshot: snapshot.fingerprint, first_retained: first,
            });
        }
    }
    let material = series_material(snapshots, region, policy, cut, sender,
        b"fpline.wngsr-net-change-series/1\0")?;
    Ok(WngsrChangeSeriesView {
        region, policy, observations: rows.into_values().collect(), cut: cut.clone(),
        scope: snapshots[0].capture.scope.clone(), restrictions: material.restrictions,
        sources, witnesses: material.witnesses, material_sequence: material.sequence,
        material_availability: material.availability, fingerprint: material.fingerprint,
    })
}
