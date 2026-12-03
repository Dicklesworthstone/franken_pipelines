//! Guarded differences between two explicitly named operational CER vintages.
//!
//! A diff describes source evidence. It is not a decision-ready value selection,
//! a freshness decision, an amendment authority act, or a durable receipt.

use super::*;
use fpline_core::hash::Hasher;

pub const MAX_CER_VINTAGE_DIFF_DAYS: usize = 4096;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CerVintageEndpoint {
    pub revision: u64,
    pub source_sha256: SourceSha256,
    pub cut: QueryCut,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CerVintageDiffRequest {
    pub key: CerSeriesKey,
    pub start: CivilDate,
    pub end_exclusive: CivilDate,
    pub required: BTreeSet<CerCoverageQuantity>,
    /// Both endpoints must have this exact schema/evidence identity. A schema
    /// migration needs its own admitted mapping; this read never guesses one.
    pub schema: Digest,
    pub before: CerVintageEndpoint,
    pub after: CerVintageEndpoint,
}

/// One actual parsed record. Its locator and raw tokens belong to the source
/// SHA in this side's witness. None in quantities is a missing reported value,
/// not zero; None in raw_tokens means the column itself was absent.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CerVintageObservation {
    pub record: u64,
    pub locator: String,
    pub quantities: BTreeMap<CerCoverageQuantity, Option<CerDecimal>>,
    pub raw_tokens: BTreeMap<CerCoverageQuantity, Option<String>>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CerVintageDayState {
    Missing,
    Single(CerVintageObservation),
    Duplicate(Vec<CerVintageObservation>),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum CerVintageChange {
    Added,
    Withdrawn,
    BecameBlank(CerCoverageQuantity),
    Populated(CerCoverageQuantity),
    ValueChanged(CerCoverageQuantity),
    DuplicateBefore,
    DuplicateAfter,
    ProvenanceChanged,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CerVintageDayDiff {
    pub date: CivilDate,
    pub before: CerVintageDayState,
    pub after: CerVintageDayState,
    pub changes: BTreeSet<CerVintageChange>,
}

/// An authorized comparison, not continuing disclosure permission. The two
/// cuts remain distinct; union lineage is not an assertion of one common cut.
#[derive(Clone, Eq, PartialEq)]
pub struct CerVintageDiffView {
    request: CerVintageDiffRequest,
    source_key: String,
    before: CerCoverageWitness,
    after: CerCoverageWitness,
    days: Vec<CerVintageDayDiff>,
    scope: FilingDecisionScope,
    restrictions: SourceRestrictions,
    sources: BTreeSet<SourceSha256>,
    witnesses: BTreeSet<Digest>,
    material_sequence: u64,
    material_availability: AvailabilityTime,
    before_lineage: Digest,
    after_lineage: Digest,
    digest: Digest,
}

impl fmt::Debug for CerVintageDiffView {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("CerVintageDiffView")
            .finish_non_exhaustive()
    }
}

impl CerVintageDiffView {
    pub fn request(&self) -> &CerVintageDiffRequest {
        &self.request
    }
    pub fn source_key(&self) -> &str {
        &self.source_key
    }
    pub fn before(&self) -> &CerCoverageWitness {
        &self.before
    }
    pub fn after(&self) -> &CerCoverageWitness {
        &self.after
    }
    pub fn days(&self) -> &[CerVintageDayDiff] {
        &self.days
    }
    pub fn scope(&self) -> &FilingDecisionScope {
        &self.scope
    }
    pub fn source_restrictions(&self) -> &SourceRestrictions {
        &self.restrictions
    }
    pub fn material_sources(&self) -> &BTreeSet<SourceSha256> {
        &self.sources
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
    pub const fn fingerprint(&self) -> Digest {
        self.digest
    }

    /// Includes added admission evidence even when the original representative
    /// receipt and all requested values remain unchanged.
    pub fn lineage_changed(&self) -> bool {
        self.before_lineage != self.after_lineage
    }

    pub fn has_ambiguity(&self) -> bool {
        self.days.iter().any(|day| {
            matches!(&day.before, CerVintageDayState::Duplicate(_))
                || matches!(&day.after, CerVintageDayState::Duplicate(_))
        })
    }

    /// Duplicate source records stay inspectable, but cannot serve as an
    /// unambiguous comparison. This predicate grants no disclosure or use right.
    pub fn require_unambiguous(&self) -> Result<&Self, CerError> {
        if self.has_ambiguity() {
            Err(CerError::Conflicted)
        } else {
            Ok(self)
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

struct EndpointInputs<'a> {
    eligible: Vec<&'a CerGasSnapshot>,
    fenced: Vec<&'a CerGasSnapshot>,
}

impl CerGasHistory {
    pub fn project_vintage_diff(
        &self,
        request: &CerVintageDiffRequest,
        sender: &Label,
        context: &ViewContext<'_>,
    ) -> Result<Projected<Result<CerVintageDiffView, CerError>>, ClaimError> {
        let before = endpoint_inputs(self, &request.before);
        let after = endpoint_inputs(self, &request.after);
        let mut guarded: Vec<_> = before
            .eligible
            .iter()
            .chain(&before.fenced)
            .chain(&after.eligible)
            .chain(&after.fenced)
            .copied()
            .collect();
        guarded.sort_by_key(|snapshot| snapshot.digest);
        guarded.dedup_by_key(|snapshot| snapshot.digest);
        if guarded.is_empty() || guarded.iter().any(|snapshot| !covered(snapshot)) {
            return Ok(Projected::NotFound);
        }
        let restrictions: Vec<_> = guarded
            .iter()
            .map(|snapshot| &snapshot.capture.admission.restrictions)
            .collect();
        // Guard the entire pair before either side can emit a schema, conflict,
        // missing-target or lookahead diagnostic. Future exact matches are
        // denial-only evidence and can never become a returned endpoint.
        project_series_payload(
            &self.snapshots[0].capture.scope,
            &restrictions,
            sender,
            context,
            || {
                if !before.fenced.is_empty() || !after.fenced.is_empty() {
                    return Err(CerError::AvailabilityLookahead);
                }
                build_diff(request, &before.eligible, &after.eligible, &guarded, sender)
            },
        )
    }
}

fn endpoint_inputs<'a>(
    history: &'a CerGasHistory,
    endpoint: &CerVintageEndpoint,
) -> EndpointInputs<'a> {
    let eligible_snapshots: Vec<_> = history
        .snapshots
        .iter()
        .filter(|snapshot| {
            snapshot.capture.revision <= endpoint.revision
                && eligible(&snapshot.capture, &endpoint.cut)
        })
        .collect();
    let matching: Vec<_> = history
        .snapshots
        .iter()
        .filter(|snapshot| {
            snapshot.capture.revision == endpoint.revision
                && snapshot.capture.source_sha256 == endpoint.source_sha256
        })
        .collect();
    let fenced = if matching
        .iter()
        .any(|snapshot| eligible(&snapshot.capture, &endpoint.cut))
    {
        Vec::new()
    } else {
        matching
    };
    EndpointInputs {
        eligible: eligible_snapshots,
        fenced,
    }
}

fn validate(request: &CerVintageDiffRequest) -> Result<usize, CerError> {
    let count = request
        .end_exclusive
        .unix_days()
        .checked_sub(request.start.unix_days())
        .ok_or(CerError::Limit)?;
    if count <= 0
        || request.required.is_empty()
        || request.schema.as_bytes().iter().all(|byte| *byte == 0)
        || request.before.revision == 0
        || request.before.revision > request.after.revision
        || [&request.before, &request.after].iter().any(|endpoint| {
            endpoint
                .source_sha256
                .as_bytes()
                .iter()
                .all(|byte| *byte == 0)
        })
        || [
            &request.key.company,
            &request.key.pipeline,
            &request.key.point,
            &request.key.direction,
            &request.key.trade_type,
        ]
        .iter()
        .any(|value| value.is_empty() || value.len() > MAX_CER_FIELD_BYTES)
        || [&request.key.commodity, &request.key.product]
            .iter()
            .any(|value| {
                value
                    .as_ref()
                    .is_some_and(|value| value.len() > MAX_CER_FIELD_BYTES)
            })
    {
        return Err(CerError::InvalidCapture);
    }
    let count = usize::try_from(count).map_err(|_| CerError::Limit)?;
    if count > MAX_CER_VINTAGE_DIFF_DAYS {
        return Err(CerError::Limit);
    }
    Ok(count)
}

/// Same publisher-revision conflict and representative-receipt rules as the
/// series selector. This selects a real whole capture before filtering its key;
/// absence of a series in that capture is not absence of the capture itself.
fn select_endpoint<'a>(
    snapshots: &[&'a CerGasSnapshot],
    endpoint: &CerVintageEndpoint,
) -> Result<&'a CerGasSnapshot, CerError> {
    let mut revisions: BTreeMap<u64, &CerGasSnapshot> = BTreeMap::new();
    for &snapshot in snapshots {
        if let Some(old) = revisions.get_mut(&snapshot.capture.revision) {
            if old.capture.source_sha256 != snapshot.capture.source_sha256
                || old.schema.fingerprint() != snapshot.schema.fingerprint()
            {
                return Err(CerError::Conflicted);
            }
            if receipt_order(snapshot) < receipt_order(old) {
                *old = snapshot;
            }
        } else {
            revisions.insert(snapshot.capture.revision, snapshot);
        }
    }
    let selected = *revisions.last_key_value().ok_or(CerError::NoObservation)?.1;
    if selected.capture.revision != endpoint.revision
        || selected.capture.source_sha256 != endpoint.source_sha256
    {
        return Err(CerError::NoObservation);
    }
    Ok(selected)
}

fn build_diff(
    request: &CerVintageDiffRequest,
    before_inputs: &[&CerGasSnapshot],
    after_inputs: &[&CerGasSnapshot],
    material: &[&CerGasSnapshot],
    sender: &Label,
) -> Result<CerVintageDiffView, CerError> {
    let count = validate(request)?;
    let before = select_endpoint(before_inputs, &request.before)?;
    let after = select_endpoint(after_inputs, &request.after)?;
    if before.schema.fingerprint() != request.schema || after.schema.fingerprint() != request.schema
    {
        return Err(CerError::SchemaDrift);
    }
    let left = index(before, request);
    let right = index(after, request);
    if left.is_empty() && right.is_empty() {
        return Err(CerError::NoObservation);
    }
    let mut days = Vec::with_capacity(count);
    for offset in 0..count {
        let date = request
            .start
            .checked_add_days(offset as i64)
            .map_err(|_| CerError::InvalidDate)?;
        let left = day_state(left.get(&date), &request.required)?;
        let right = day_state(right.get(&date), &request.required)?;
        let changes = changes(
            &left,
            &right,
            &request.required,
            before.digest != after.digest,
        );
        days.push(CerVintageDayDiff {
            date,
            before: left,
            after: right,
            changes,
        });
    }
    let mut restrictions = join_restrictions(
        material
            .iter()
            .map(|snapshot| &snapshot.capture.admission.restrictions),
    )?;
    restrictions.label = restrictions.label.join(sender)?;
    let mut sources = BTreeSet::new();
    let mut witnesses = BTreeSet::new();
    let mut sequence = 0;
    let mut earliest = None;
    let mut latest = None;
    for snapshot in material {
        sources.extend(snapshot.material_sources());
        witnesses.insert(snapshot.capture.admission.witness);
        sequence = sequence.max(snapshot.capture.admission.sequence);
        let AvailabilityTime::Supported(available) =
            snapshot.capture.admission.available_to_decider
        else {
            return Err(CerError::AvailabilityLookahead);
        };
        earliest = Some(earliest.map_or(available.earliest(), |old: Instant| {
            old.max(available.earliest())
        }));
        latest = Some(latest.map_or(available.latest(), |old: Instant| {
            old.max(available.latest())
        }));
    }
    let mut view = CerVintageDiffView {
        request: request.clone(),
        source_key: before.capture.source_key.clone(),
        before: witness(before),
        after: witness(after),
        days,
        scope: before.capture.scope.clone(),
        restrictions,
        sources,
        witnesses,
        material_sequence: sequence,
        material_availability: AvailabilityTime::Supported(
            SupportedTime::new(
                earliest.ok_or(CerError::InvalidCapture)?,
                latest.ok_or(CerError::InvalidCapture)?,
            )
            .map_err(|_| CerError::InvalidCapture)?,
        ),
        before_lineage: lineage(before_inputs),
        after_lineage: lineage(after_inputs),
        digest: hash(b"fpline.cer-vintage-diff.initializing/1"),
    };
    view.digest = identity(&view);
    Ok(view)
}

fn index<'a>(
    snapshot: &'a CerGasSnapshot,
    request: &CerVintageDiffRequest,
) -> BTreeMap<CivilDate, Vec<&'a CerGasRow>> {
    let mut rows: BTreeMap<CivilDate, Vec<&CerGasRow>> = BTreeMap::new();
    for row in snapshot.rows.iter().filter(|row| {
        row.key == request.key && request.start <= row.date && row.date < request.end_exclusive
    }) {
        rows.entry(row.date).or_default().push(row);
    }
    rows
}

fn quantity(
    row: &CerGasRow,
    required: CerCoverageQuantity,
) -> Result<Option<&CerDecimal>, CerError> {
    let (value, expected) = match required {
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

fn column(required: CerCoverageQuantity) -> &'static str {
    match required {
        CerCoverageQuantity::Volume => "Throughput (1000 m3/d)",
        CerCoverageQuantity::Energy => "Throughput (GJ/d)",
        CerCoverageQuantity::CapacityVolume => "Capacity (1000 m3/d)",
        CerCoverageQuantity::CapacityEnergy => "Capacity (GJ/d)",
    }
}

fn day_state(
    rows: Option<&Vec<&CerGasRow>>,
    required: &BTreeSet<CerCoverageQuantity>,
) -> Result<CerVintageDayState, CerError> {
    let Some(rows) = rows else {
        return Ok(CerVintageDayState::Missing);
    };
    let observations = rows
        .iter()
        .map(|row| {
            let quantities = required
                .iter()
                .map(|&kind| Ok((kind, quantity(row, kind)?.cloned())))
                .collect::<Result<BTreeMap<_, _>, CerError>>()?;
            let raw_tokens = required
                .iter()
                .map(|&kind| {
                    (
                        kind,
                        row.fields
                            .get(column(kind))
                            .map(|field| field.raw_token.clone()),
                    )
                })
                .collect();
            Ok(CerVintageObservation {
                record: row.record,
                locator: row.locator.clone(),
                quantities,
                raw_tokens,
            })
        })
        .collect::<Result<Vec<_>, CerError>>()?;
    if observations.len() == 1 {
        Ok(CerVintageDayState::Single(
            observations
                .into_iter()
                .next()
                .ok_or(CerError::InvalidCapture)?,
        ))
    } else {
        Ok(CerVintageDayState::Duplicate(observations))
    }
}

fn changes(
    before: &CerVintageDayState,
    after: &CerVintageDayState,
    required: &BTreeSet<CerCoverageQuantity>,
    provenance_changed: bool,
) -> BTreeSet<CerVintageChange> {
    let mut changes = BTreeSet::new();
    if matches!(before, CerVintageDayState::Duplicate(_)) {
        changes.insert(CerVintageChange::DuplicateBefore);
    }
    if matches!(after, CerVintageDayState::Duplicate(_)) {
        changes.insert(CerVintageChange::DuplicateAfter);
    }
    match (before, after) {
        (CerVintageDayState::Missing, CerVintageDayState::Missing) => {}
        (CerVintageDayState::Missing, _) => {
            changes.insert(CerVintageChange::Added);
        }
        (_, CerVintageDayState::Missing) => {
            changes.insert(CerVintageChange::Withdrawn);
        }
        (CerVintageDayState::Single(left), CerVintageDayState::Single(right)) => {
            for &kind in required {
                match (
                    left.quantities.get(&kind).and_then(Option::as_ref),
                    right.quantities.get(&kind).and_then(Option::as_ref),
                ) {
                    (Some(_), None) => {
                        changes.insert(CerVintageChange::BecameBlank(kind));
                    }
                    (None, Some(_)) => {
                        changes.insert(CerVintageChange::Populated(kind));
                    }
                    (Some(left), Some(right))
                        if left.value() != right.value() || left.unit() != right.unit() =>
                    {
                        changes.insert(CerVintageChange::ValueChanged(kind));
                    }
                    _ => {}
                }
            }
        }
        _ => {} // Multiplicity stays evidence; no arbitrary scalar pairing.
    }
    if provenance_changed
        && !matches!(before, CerVintageDayState::Missing)
        && !matches!(after, CerVintageDayState::Missing)
    {
        changes.insert(CerVintageChange::ProvenanceChanged);
    }
    changes
}

fn witness(snapshot: &CerGasSnapshot) -> CerCoverageWitness {
    let capture = &snapshot.capture;
    CerCoverageWitness {
        revision: capture.revision,
        source_sha256: capture.source_sha256,
        schema: snapshot.schema.fingerprint(),
        publication: capture.publication,
        publication_source: capture.publication_source,
        revision_source: capture.revision_source,
        retrieved_at: capture.retrieved_at,
        admission: capture.admission.clone(),
        snapshot: snapshot.digest,
    }
}

fn lineage(snapshots: &[&CerGasSnapshot]) -> Digest {
    let mut state = Hasher::new();
    state.update(b"fpline.cer-vintage-diff-lineage/1\0");
    let digests: BTreeSet<_> = snapshots.iter().map(|snapshot| snapshot.digest).collect();
    state.update(&(digests.len() as u64).to_le_bytes());
    for digest in digests {
        state.update(digest.as_bytes());
    }
    state.finalize()
}

fn put_text(state: &mut Hasher, text: &str) {
    state.update(&(text.len() as u64).to_le_bytes());
    state.update(text.as_bytes());
}

fn endpoint_identity(state: &mut Hasher, endpoint: &CerVintageEndpoint) {
    state.update(&endpoint.revision.to_le_bytes());
    state.update(endpoint.source_sha256.as_bytes());
    put_text(state, endpoint.cut.anchor().as_str());
    state.update(&endpoint.cut.sequence().to_le_bytes());
    state.update(&endpoint.cut.at().unix_seconds().to_le_bytes());
}

fn quantity_tag(required: CerCoverageQuantity) -> u8 {
    match required {
        CerCoverageQuantity::Volume => 0,
        CerCoverageQuantity::Energy => 1,
        CerCoverageQuantity::CapacityVolume => 2,
        CerCoverageQuantity::CapacityEnergy => 3,
    }
}

fn identity(view: &CerVintageDiffView) -> Digest {
    let mut state = Hasher::new();
    state.update(b"fpline.cer-vintage-diff/1\0");
    for implementation in [
        include_bytes!("diff.rs").as_slice(),
        include_bytes!("../history.rs").as_slice(),
        include_bytes!("../mod.rs").as_slice(),
        include_bytes!("../parse.rs").as_slice(),
        include_bytes!("../csv.rs").as_slice(),
    ] {
        state.update(hash(implementation).as_bytes());
    }
    endpoint_identity(&mut state, &view.request.before);
    endpoint_identity(&mut state, &view.request.after);
    put_text(&mut state, &view.source_key);
    for value in [
        &view.request.key.company,
        &view.request.key.pipeline,
        &view.request.key.point,
        &view.request.key.direction,
        &view.request.key.trade_type,
    ] {
        put_text(&mut state, value);
    }
    for value in [&view.request.key.commodity, &view.request.key.product] {
        state.update(&[u8::from(value.is_some())]);
        if let Some(value) = value {
            put_text(&mut state, value);
        }
    }
    state.update(&view.request.start.unix_days().to_le_bytes());
    state.update(&view.request.end_exclusive.unix_days().to_le_bytes());
    state.update(view.request.schema.as_bytes());
    state.update(&(view.request.required.len() as u64).to_le_bytes());
    for &kind in &view.request.required {
        state.update(&[quantity_tag(kind)]);
    }
    for digest in [
        view.before.snapshot,
        view.after.snapshot,
        view.before_lineage,
        view.after_lineage,
        view.restrictions.label.digest(),
    ] {
        state.update(digest.as_bytes());
    }
    // Exact immutable inputs and both pinned implementations above determine
    // every day state, raw token and change flag; no caller-authored result is
    // accepted as evidence by this API.
    state.finalize()
}
