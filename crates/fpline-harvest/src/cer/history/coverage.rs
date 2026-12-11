//! Exact civil-day completeness over admitted whole CER vintages.
//!
//! A complete report is neither a freshness decision nor a durable coverage
//! receipt. Missing current data is never replaced by an older complete run.

mod slice;
pub use slice::{CerSliceDay, CerSliceRead, CerSliceUse, CerValidatedSlice};

use super::*;
use fpline_core::hash::Hasher;

pub const MAX_CER_COVERAGE_DAYS: usize = 4096;

/// Both modes require the original operational cut's publication, acquisition
/// and admission coordinates. ExactAtCut is not a public-as-of reconstruction
/// from bytes recovered after that cut.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CerCoverageRead {
    LatestAtCut,
    ExactAtCut {
        revision: u64,
        source_sha256: SourceSha256,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum CerCoverageQuantity {
    Volume,
    Energy,
    CapacityVolume,
    CapacityEnergy,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CerCoverageRequest {
    pub key: CerSeriesKey,
    pub start: CivilDate,
    pub end_exclusive: CivilDate,
    pub required: BTreeSet<CerCoverageQuantity>,
    /// Exact schema/evidence pin, not a header-name similarity test.
    pub schema: Digest,
    pub read: CerCoverageRead,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CerCoverageDayState {
    Complete,
    Missing,
    Withdrawn,
    Duplicate { records: Vec<u64> },
    MissingQuantities(BTreeSet<CerCoverageQuantity>),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CerDayCoverage {
    pub date: CivilDate,
    pub state: CerCoverageDayState,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CerCoverageGap {
    pub start: CivilDate,
    pub end_exclusive: CivilDate,
}

/// Original source, acquisition and fact-admission coordinates. These fields
/// are copied from a real parsed snapshot; no observation clock becomes a
/// publication time and no transport result becomes an admission witness.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CerCoverageWitness {
    pub revision: u64,
    pub source_sha256: SourceSha256,
    pub schema: Digest,
    pub publication: AvailabilityTime,
    pub publication_source: SourceSha256,
    pub revision_source: SourceSha256,
    pub retrieved_at: Instant,
    pub admission: FilingAdmission,
    pub snapshot: Digest,
}

/// An authorized result, not continuing disclosure permission. Re-project
/// before subsequent disclosure or use. Debug never exposes source identity,
/// gaps or the existence of a previously complete private vintage.
#[derive(Clone, Eq, PartialEq)]
pub struct CerCoverageView {
    request: CerCoverageRequest,
    source_key: String,
    cut: QueryCut,
    current: CerCoverageWitness,
    last_complete: Option<CerCoverageWitness>,
    days: Vec<CerDayCoverage>,
    gaps: Vec<CerCoverageGap>,
    complete_count: usize,
    scope: FilingDecisionScope,
    restrictions: SourceRestrictions,
    sources: BTreeSet<SourceSha256>,
    witnesses: BTreeSet<Digest>,
    material_sequence: u64,
    material_availability: AvailabilityTime,
    selection: Digest,
    parser: Digest,
    digest: Digest,
}
impl fmt::Debug for CerCoverageView {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CerCoverageView").finish_non_exhaustive()
    }
}
impl CerCoverageView {
    pub fn source_key(&self) -> &str {
        &self.source_key
    }
    pub fn key(&self) -> &CerSeriesKey {
        &self.request.key
    }
    pub fn cut(&self) -> &QueryCut {
        &self.cut
    }
    pub const fn read(&self) -> CerCoverageRead {
        self.request.read
    }
    pub const fn schema(&self) -> Digest {
        self.request.schema
    }
    pub fn required(&self) -> &BTreeSet<CerCoverageQuantity> {
        &self.request.required
    }
    pub fn days(&self) -> &[CerDayCoverage] {
        &self.days
    }
    pub fn missing_windows(&self) -> &[CerCoverageGap] {
        &self.gaps
    }
    pub const fn complete_count(&self) -> usize {
        self.complete_count
    }
    pub fn is_complete(&self) -> bool {
        self.complete_count == self.days.len()
    }
    pub fn current(&self) -> &CerCoverageWitness {
        &self.current
    }
    /// Origin of the most recent complete run of equal required values. A
    /// consecutive recapture cannot refresh it. A changed or incomplete issuer
    /// state breaks the run, so a later reinstatement gets its own coordinates.
    /// This witness never supplies values to the current-vintage report.
    pub fn last_complete(&self) -> Option<&CerCoverageWitness> {
        self.last_complete.as_ref()
    }
    pub fn material_sources(&self) -> &BTreeSet<SourceSha256> {
        &self.sources
    }
    pub fn scope(&self) -> &FilingDecisionScope {
        &self.scope
    }
    pub fn source_restrictions(&self) -> &SourceRestrictions {
        &self.restrictions
    }
    pub fn material_witnesses(&self) -> &BTreeSet<Digest> {
        &self.witnesses
    }
    pub const fn material_sequence(&self) -> u64 {
        self.material_sequence
    }
    pub const fn material_availability(&self) -> AvailabilityTime {
        self.material_availability
    }
    pub const fn parser_fingerprint(&self) -> Digest {
        self.parser
    }
    pub const fn fingerprint(&self) -> Digest {
        self.digest
    }

    /// A completeness predicate over an already authorized view. This grants
    /// no rights and makes no freshness, durable-admission or publication claim.
    pub fn require_complete(&self) -> Result<&Self, CerError> {
        if self.is_complete() {
            Ok(self)
        } else {
            Err(CerError::NoObservation)
        }
    }

    pub fn project(
        &self,
        sender: &Label,
        context: &ViewContext<'_>,
    ) -> Result<Projected<Result<Self, CerError>>, ClaimError> {
        project_series_payload(&self.scope, &[&self.restrictions], sender, context, || {
            let mut projected = self.clone();
            projected.restrictions.label = projected.restrictions.label.join(sender)?;
            projected.digest = identity(&projected);
            Ok(projected)
        })
    }
}

impl CerGasHistory {
    pub fn project_coverage(
        &self,
        request: &CerCoverageRequest,
        cut: &QueryCut,
        sender: &Label,
        context: &ViewContext<'_>,
    ) -> Result<Projected<Result<CerCoverageView, CerError>>, ClaimError> {
        self.project_checked(request, cut, sender, context, |coverage, _| Ok(coverage))
    }

    fn project_checked<T>(
        &self,
        request: &CerCoverageRequest,
        cut: &QueryCut,
        sender: &Label,
        context: &ViewContext<'_>,
        use_selection: impl FnOnce(CerCoverageView, CerSeriesSnapshot) -> Result<T, CerError>,
    ) -> Result<Projected<Result<T, CerError>>, ClaimError> {
        // Exact reads retain every payload at the selected revision, including
        // conflicting ones. Filtering to the requested SHA here would erase a
        // real same-revision conflict. Higher revisions are not historical input.
        let snapshots: Vec<_> = self
            .snapshots
            .iter()
            .filter(|snapshot| {
                eligible(&snapshot.capture, cut)
                    && match request.read {
                        CerCoverageRead::LatestAtCut => true,
                        CerCoverageRead::ExactAtCut { revision, .. } => {
                            snapshot.capture.revision <= revision
                        }
                    }
            })
            .collect();
        // A caller explicitly naming known but fenced bytes gets 208 only
        // after authorization of that exact evidence. An eligible exact capture
        // never pulls a later duplicate's private lineage into an older read.
        let fenced = match request.read {
            CerCoverageRead::ExactAtCut {
                revision,
                source_sha256,
            } => {
                let matching: Vec<_> = self
                    .snapshots
                    .iter()
                    .filter(|snapshot| {
                        snapshot.capture.revision == revision
                            && snapshot.capture.source_sha256 == source_sha256
                    })
                    .collect();
                if matching
                    .iter()
                    .any(|snapshot| eligible(&snapshot.capture, cut))
                {
                    Vec::new()
                } else {
                    matching
                }
            }
            CerCoverageRead::LatestAtCut => Vec::new(),
        };
        let guarded: Vec<_> = snapshots.iter().chain(&fenced).copied().collect();
        if guarded.is_empty() || guarded.iter().any(|snapshot| !covered(snapshot)) {
            return Ok(Projected::NotFound);
        }
        let restrictions: Vec<_> = guarded
            .iter()
            .map(|snapshot| &snapshot.capture.admission.restrictions)
            .collect();
        project_series_payload(
            &self.snapshots[0].capture.scope,
            &restrictions,
            sender,
            context,
            || {
                if !fenced.is_empty() {
                    Err(CerError::AvailabilityLookahead)
                } else {
                    let (coverage, selected) = self.coverage(request, cut, sender, &snapshots)?;
                    use_selection(coverage, selected)
                }
            },
        )
    }

    fn coverage(
        &self,
        request: &CerCoverageRequest,
        cut: &QueryCut,
        sender: &Label,
        snapshots: &[&CerGasSnapshot],
    ) -> Result<(CerCoverageView, CerSeriesSnapshot), CerError> {
        let count = request
            .end_exclusive
            .unix_days()
            .checked_sub(request.start.unix_days())
            .ok_or(CerError::Limit)?;
        if count <= 0
            || request.required.is_empty()
            || request.schema.as_bytes().iter().all(|byte| *byte == 0)
        {
            return Err(CerError::InvalidCapture);
        }
        let count = usize::try_from(count).map_err(|_| CerError::Limit)?;
        if count > MAX_CER_COVERAGE_DAYS {
            return Err(CerError::Limit);
        }
        let selected = self.select(&request.key, cut, snapshots, sender)?;
        if let CerCoverageRead::ExactAtCut {
            revision,
            source_sha256,
        } = request.read
            && (selected.capture.revision != revision
                || selected.capture.source_sha256 != source_sha256)
        {
            return Err(CerError::NoObservation);
        }
        if selected.schema.fingerprint() != request.schema {
            return Err(CerError::SchemaDrift);
        }

        let indexed = index(&selected.rows, request);
        let mut days = Vec::with_capacity(count);
        let mut complete_count = 0;
        let mut gaps = Vec::new();
        let mut gap_start = None;
        for offset in 0..count {
            let date = request
                .start
                .checked_add_days(offset as i64)
                .map_err(|_| CerError::InvalidDate)?;
            let state = match indexed.get(&date) {
                None if selected.withdrawn.contains(&date) => CerCoverageDayState::Withdrawn,
                None => CerCoverageDayState::Missing,
                Some(rows) if rows.len() > 1 => CerCoverageDayState::Duplicate {
                    records: rows.iter().map(|row| row.record).collect(),
                },
                Some(rows) => {
                    let missing = missing(rows[0], &request.required)?;
                    if missing.is_empty() {
                        CerCoverageDayState::Complete
                    } else {
                        CerCoverageDayState::MissingQuantities(missing)
                    }
                }
            };
            if state == CerCoverageDayState::Complete {
                complete_count += 1;
                if let Some(start) = gap_start.take() {
                    gaps.push(CerCoverageGap {
                        start,
                        end_exclusive: date,
                    });
                }
            } else if gap_start.is_none() {
                gap_start = Some(date);
            }
            days.push(CerDayCoverage { date, state });
        }
        if let Some(start) = gap_start {
            gaps.push(CerCoverageGap {
                start,
                end_exclusive: request.end_exclusive,
            });
        }

        // One representative per issuer revision, using the same original
        // receipt order as select(). The successful select above has already
        // rejected inconsistent payload/schema identities for a revision.
        let mut revisions: BTreeMap<u64, &CerGasSnapshot> = BTreeMap::new();
        for &snapshot in snapshots {
            let old = revisions
                .entry(snapshot.capture.revision)
                .or_insert(snapshot);
            if receipt_order(snapshot) < receipt_order(old) {
                *old = snapshot;
            }
        }
        let mut previous = None;
        let mut run_origin = None;
        let mut last_complete = None;
        for snapshot in revisions.into_values() {
            let signature = if snapshot.schema.fingerprint() == request.schema {
                complete_signature(snapshot, request, count)?
            } else {
                None
            };
            match signature {
                Some(signature) => {
                    if previous != Some(signature) {
                        run_origin = Some(snapshot);
                    }
                    last_complete = run_origin;
                    previous = Some(signature);
                }
                None => {
                    previous = None;
                    run_origin = None;
                }
            }
        }
        let parser = parser_identity();
        let mut view = CerCoverageView {
            request: request.clone(),
            source_key: selected.capture.source_key.clone(),
            cut: cut.clone(),
            current: witness(
                &selected.capture,
                &selected.schema,
                selected_snapshot(snapshots, &selected)?.digest,
            ),
            last_complete: last_complete
                .map(|snapshot| witness(&snapshot.capture, &snapshot.schema, snapshot.digest)),
            days,
            gaps,
            complete_count,
            scope: selected.capture.scope.clone(),
            restrictions: selected.restrictions.clone(),
            sources: selected.sources.clone(),
            witnesses: selected.witnesses.clone(),
            material_sequence: selected.material_sequence,
            material_availability: selected.material_availability,
            selection: selected.digest,
            parser,
            digest: hash(b"fpline.cer-coverage.initializing/1"),
        };
        view.digest = identity(&view);
        Ok((view, selected))
    }
}

fn selected_snapshot<'a>(
    snapshots: &[&'a CerGasSnapshot],
    selected: &CerSeriesSnapshot,
) -> Result<&'a CerGasSnapshot, CerError> {
    snapshots
        .iter()
        .copied()
        .filter(|snapshot| {
            snapshot.capture == selected.capture && snapshot.schema == selected.schema
        })
        .min_by_key(|snapshot| receipt_order(snapshot))
        .ok_or(CerError::InvalidCapture)
}

fn index<'a>(
    rows: &'a [CerGasRow],
    request: &CerCoverageRequest,
) -> BTreeMap<CivilDate, Vec<&'a CerGasRow>> {
    let mut indexed: BTreeMap<CivilDate, Vec<&CerGasRow>> = BTreeMap::new();
    for row in rows.iter().filter(|row| {
        row.key == request.key && request.start <= row.date && row.date < request.end_exclusive
    }) {
        indexed.entry(row.date).or_default().push(row);
    }
    indexed
}

fn quantity(
    row: &CerGasRow,
    quantity: CerCoverageQuantity,
) -> Result<Option<&CerDecimal>, CerError> {
    let (value, expected) = match quantity {
        CerCoverageQuantity::Volume => (
            row.volume.as_ref(),
            CerQuantityUnit::ThousandCubicMetresPerDay,
        ),
        CerCoverageQuantity::Energy => (row.energy.as_ref(), CerQuantityUnit::GigajoulesPerDay),
        CerCoverageQuantity::CapacityVolume => (
            row.capacity_volume.as_ref(),
            CerQuantityUnit::ThousandCubicMetresPerDay,
        ),
        CerCoverageQuantity::CapacityEnergy => (
            row.capacity_energy.as_ref(),
            CerQuantityUnit::GigajoulesPerDay,
        ),
    };
    if value.is_some_and(|value| value.unit() != expected) {
        return Err(CerError::SchemaDrift);
    }
    Ok(value)
}

fn missing(
    row: &CerGasRow,
    required: &BTreeSet<CerCoverageQuantity>,
) -> Result<BTreeSet<CerCoverageQuantity>, CerError> {
    let mut missing = BTreeSet::new();
    for &required in required {
        if quantity(row, required)?.is_none() {
            missing.insert(required);
        }
    }
    Ok(missing)
}

fn complete_signature(
    snapshot: &CerGasSnapshot,
    request: &CerCoverageRequest,
    expected: usize,
) -> Result<Option<Digest>, CerError> {
    let rows = index(&snapshot.rows, request);
    if rows.len() != expected {
        return Ok(None);
    }
    let mut hash = Hasher::new();
    hash.update(b"fpline.cer-complete-required-values/1\0");
    hash.update(request.schema.as_bytes());
    for (date, rows) in rows {
        if rows.len() != 1 {
            return Ok(None);
        }
        hash.update(&date.unix_days().to_le_bytes());
        for &required in &request.required {
            let Some(value) = quantity(rows[0], required)? else {
                return Ok(None);
            };
            hash.update(&[quantity_tag(required)]);
            hash.update(&value.value().numerator().to_le_bytes());
            hash.update(&value.value().denominator().to_le_bytes());
        }
    }
    Ok(Some(hash.finalize()))
}

fn witness(capture: &CerCapture, schema: &CerGasSchema, snapshot: Digest) -> CerCoverageWitness {
    CerCoverageWitness {
        revision: capture.revision,
        source_sha256: capture.source_sha256,
        schema: schema.fingerprint(),
        publication: capture.publication,
        publication_source: capture.publication_source,
        revision_source: capture.revision_source,
        retrieved_at: capture.retrieved_at,
        admission: capture.admission.clone(),
        snapshot,
    }
}

fn quantity_tag(quantity: CerCoverageQuantity) -> u8 {
    match quantity {
        CerCoverageQuantity::Volume => 0,
        CerCoverageQuantity::Energy => 1,
        CerCoverageQuantity::CapacityVolume => 2,
        CerCoverageQuantity::CapacityEnergy => 3,
    }
}

fn parser_identity() -> Digest {
    let mut state = Hasher::new();
    state.update(b"fpline.cer-coverage-parser/1\0");
    for source in [
        include_bytes!("../mod.rs").as_slice(),
        include_bytes!("../parse.rs").as_slice(),
        include_bytes!("../csv.rs").as_slice(),
    ] {
        state.update(hash(source).as_bytes());
    }
    state.finalize()
}

fn identity(view: &CerCoverageView) -> Digest {
    let mut state = Hasher::new();
    state.update(b"fpline.cer-dataset-coverage/1\0");
    for source in [
        include_bytes!("coverage.rs").as_slice(),
        include_bytes!("../history.rs").as_slice(),
    ] {
        state.update(hash(source).as_bytes());
    }
    state.update(view.parser.as_bytes());
    state.update(view.selection.as_bytes());
    state.update(view.request.schema.as_bytes());
    state.update(&view.request.start.unix_days().to_le_bytes());
    state.update(&view.request.end_exclusive.unix_days().to_le_bytes());
    for &required in &view.request.required {
        state.update(&[quantity_tag(required)]);
    }
    state.update(&[255]);
    match view.request.read {
        CerCoverageRead::LatestAtCut => {
            state.update(&[0]);
        }
        CerCoverageRead::ExactAtCut {
            revision,
            source_sha256,
        } => {
            state.update(&[1]);
            state.update(&revision.to_le_bytes());
            state.update(source_sha256.as_bytes());
        }
    }
    state.update(view.current.snapshot.as_bytes());
    match &view.last_complete {
        Some(witness) => {
            state.update(&[1]);
            state.update(witness.snapshot.as_bytes());
        }
        None => {
            state.update(&[0]);
        }
    }
    state.update(view.restrictions.label.digest().as_bytes());
    state.update(&(view.days.len() as u64).to_le_bytes());
    for day in &view.days {
        state.update(&day.date.unix_days().to_le_bytes());
        match &day.state {
            CerCoverageDayState::Complete => {
                state.update(&[0]);
            }
            CerCoverageDayState::Missing => {
                state.update(&[1]);
            }
            CerCoverageDayState::Withdrawn => {
                state.update(&[2]);
            }
            CerCoverageDayState::Duplicate { records } => {
                state.update(&[3]);
                state.update(&(records.len() as u64).to_le_bytes());
                for record in records {
                    state.update(&record.to_le_bytes());
                }
            }
            CerCoverageDayState::MissingQuantities(quantities) => {
                state.update(&[4]);
                state.update(&(quantities.len() as u64).to_le_bytes());
                for &quantity in quantities {
                    state.update(&[quantity_tag(quantity)]);
                }
            }
        }
    }
    state.finalize()
}
