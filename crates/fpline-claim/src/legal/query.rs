//! Cut-bound point and whole-interval legal selection.
//!
//! Only independently eligible records supply applicability or witness metadata.
//! A descendant carries its full ancestor identities, so those identities can be
//! superseded without inventing availability for an intermediate payload.
//!
//! Point-query fingerprints use fpline.legal-selection/2: the expanded preimage
//! binds world and eligible admission/lineage/witness metadata. Immutable record
//! bodies and IDs, LegalView, and its point-bound status-witness API are unchanged.
use super::*;
use fpline_time::TimeInterval;

const MAX_INTERVAL_SEGMENTS: usize = MAX_LEGAL_VERSIONS * 4 + 1;

/// One maximal half-open interval with an unchanged selected fact and witness.
/// The contained view's use checks and status witness remain point-bound at the
/// segment's start. They do not admit an exposure or billing use for the whole
/// segment; a period consumer must separately qualify its complete support.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LegalIntervalSegment {
    interval: TimeInterval,
    view: LegalView,
}
impl LegalIntervalSegment {
    pub const fn interval(&self) -> TimeInterval { self.interval }
    pub fn view(&self) -> &LegalView { &self.view }
}

/// A complete, currently disclosed legal partition at one pinned knowledge cut.
/// There is no partially successful result: any gap, conflict or invalidated
/// consumed witness refuses the entire interval after current disclosure checks.
/// Selection describes legal status; it does not assert operability, authenticate
/// an issuer, or authorize billing, revenue recognition or payment.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LegalIntervalSelection {
    world: WorldId,
    cut: QueryCut,
    interval: TimeInterval,
    segments: Vec<LegalIntervalSegment>,
    fingerprint: Digest,
    // Keep the entire consumed information set, not only the winning payloads.
    // Downstream calculations must recheck current access and original-decider
    // eligibility without reconstructing these facts from the query cut.
    pub(super) restrictions: SourceRestrictions,
    sources: Vec<LegalSelectionSource>,
}
impl LegalIntervalSelection {
    pub fn world(&self) -> &WorldId { &self.world }
    pub fn cut(&self) -> &QueryCut { &self.cut }
    pub const fn interval(&self) -> TimeInterval { self.interval }
    pub fn segments(&self) -> &[LegalIntervalSegment] { &self.segments }
    pub const fn fingerprint(&self) -> Digest { self.fingerprint }
    pub fn sources(&self) -> &[LegalSelectionSource] { &self.sources }
    /// Complete query restrictions, including influential nonwinning records.
    pub(crate) fn source_restrictions(&self) -> &SourceRestrictions { &self.restrictions }
}

/// One independently eligible admission consumed by an interval selection.
/// Eligible ancestors and replacement evidence remain material even when their
/// payload is not the selected value. Future invalidation metadata is omitted;
/// it cannot rewrite an earlier successful selection.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LegalSelectionSource {
    fact: LegalFactId,
    admitted_sequence: u64,
    ordinal: u32,
    available_to_decider: AvailabilityTime,
    status_witness: Digest,
}
impl LegalSelectionSource {
    pub const fn fact(&self) -> LegalFactId { self.fact }
    pub const fn admitted_sequence(&self) -> u64 { self.admitted_sequence }
    pub const fn ordinal(&self) -> u32 { self.ordinal }
    pub const fn available_to_decider(&self) -> AvailabilityTime { self.available_to_decider }
    pub const fn status_witness(&self) -> Digest { self.status_witness }
}

#[derive(Clone, Copy)]
enum QueryTarget {
    Point(Instant),
    Interval(TimeInterval),
}
impl QueryTarget {
    fn intersects(self, interval: TimeInterval) -> bool {
        match self {
            Self::Point(at) => interval.contains(at),
            Self::Interval(requested) => interval.intersection(requested).is_some(),
        }
    }
    fn canonical(self) -> Canonical {
        match self {
            Self::Point(_) => Canonical::new(b"fpline.legal-selection/2\0"),
            Self::Interval(_) => Canonical::new(b"fpline.legal-interval-selection/1\0"),
        }
    }
    fn encode(self, out: &mut Canonical) {
        match self {
            Self::Point(at) => out.i64(at.unix_seconds()),
            Self::Interval(interval) => put_interval(out, interval),
        }
    }
}

/// Indices are private, validated positions in this immutable history. Relevant
/// records supply the query's applicability. Influential records additionally
/// include eligible ancestors whose external witnesses the query consumes.
struct QueryInputs {
    relevant: Vec<usize>,
    influential: Vec<usize>,
    by_id: BTreeMap<LegalFactId, usize>,
    label: Label,
    rights: RightsManifest,
    fingerprint: Digest,
}

impl LegalHistory {
    /// Select at an effective instant and an independent original knowledge cut.
    /// Current disclosure covers every influential record before diagnostics.
    /// A point witness never silently prices an interval across a legal change.
    pub fn project_at(
        &self, world: &WorldId, effective: Instant, cut: &QueryCut,
        context: &ViewContext<'_>,
    ) -> Result<Projected<Result<LegalView, RecordError>>, ClaimError> {
        let Some(inputs) = self.query_inputs(world, QueryTarget::Point(effective), cut)? else {
            return guard(None, context, || Err(RecordError::LegalStatusInsufficient));
        };
        guard(Some(GuardedOutput {
            world: self.versions[0].fact.world(), label: &inputs.label,
            existence: &Existence::ContentOnly, digest: inputs.fingerprint, rights: &inputs.rights,
        }), context, || {
            self.check_query(&inputs, world, cut, context)?;
            let mut state = SelectionState::new(&self.versions, &inputs.by_id);
            for index in &inputs.relevant {
                let fact = &self.versions[*index].fact;
                if fact.spec.time.effective().contains(effective) {
                    state.candidate(*index, true);
                }
                // A correction can expand beyond its directly replaced span.
                // In either span its complete ancestor chain is superseded.
                state.mask(*index, true)?;
            }
            self.selected_view(state.selected()?, effective, cut)
        })
    }

    /// Resolve an entire half-open effective interval at one original knowledge
    /// cut. Partition only at eligible current/replaced boundaries, then coalesce
    /// adjacent segments with the identical selected fact and status witness.
    ///
    /// The whole result is guarded before exposing segment counts, values or
    /// errors. An entirely absent domain is NotFound; a visible partial history,
    /// gap or conflict refuses 222. An eligible consumed invalidation refuses 561.
    /// Unavailable intermediate records supply no intervals or external witness
    /// metadata; available descendants still carry their ancestor identities.
    pub fn project_interval(
        &self, world: &WorldId, interval: TimeInterval, cut: &QueryCut,
        context: &ViewContext<'_>,
    ) -> Result<Projected<Result<LegalIntervalSelection, RecordError>>, ClaimError> {
        let Some(inputs) = self.query_inputs(world, QueryTarget::Interval(interval), cut)? else {
            return guard(None, context, || Err(RecordError::LegalStatusInsufficient));
        };
        guard(Some(GuardedOutput {
            world: self.versions[0].fact.world(), label: &inputs.label,
            existence: &Existence::ContentOnly, digest: inputs.fingerprint, rights: &inputs.rights,
        }), context, || {
            self.check_query(&inputs, world, cut, context)?;
            let spans = self.interval_partition(interval, &inputs)?;

            // Bound materialization before cloning payloads or lineage vectors.
            // A long alternating partition cannot multiply a large source view
            // beyond the existing record byte budget.
            spans.iter().try_fold(0_usize, |total, (_, index)| {
                total.checked_add(self.versions[*index].fact.body.len())
                    .filter(|size| *size <= crate::record::MAX_RECORD_BYTES)
                    .ok_or(RecordError::Invalid("legal interval output byte limit"))
            })?;
            let mut segments = Vec::with_capacity(spans.len());
            for (span, index) in spans {
                segments.push(LegalIntervalSegment {
                    interval: span, view: self.selected_view(index, span.start(), cut)?,
                });
            }
            Ok(LegalIntervalSelection {
                world: world.clone(), cut: cut.clone(), interval, segments,
                fingerprint: inputs.fingerprint,
                restrictions: SourceRestrictions {
                    label: inputs.label.clone(), rights: inputs.rights.clone(),
                },
                sources: inputs.influential.iter().map(|index| {
                    let version = &self.versions[*index];
                    LegalSelectionSource {
                        fact: version.fact.id, admitted_sequence: version.admitted_sequence,
                        ordinal: version.ordinal, available_to_decider: version.available_to_decider,
                        status_witness: version.witness.digest,
                    }
                }).collect(),
            })
        })
    }

    fn query_inputs(
        &self, world: &WorldId, target: QueryTarget, cut: &QueryCut,
    ) -> Result<Option<QueryInputs>, ClaimError> {
        // Original-decider eligibility precedes all applicability and lineage
        // effects. Current access can neither add nor remove that information.
        let eligible: BTreeSet<_> = self.versions.iter().enumerate().filter(|(_, version)|
            version.admitted_sequence <= cut.sequence()
                && version.available_to_decider.available_by(cut.at())
                && version.fact.spec.act.time().available_by(cut.at())
        ).map(|(index, _)| index).collect();
        let relevant: Vec<_> = eligible.iter().copied().filter(|index| {
            let fact = &self.versions[*index].fact;
            target.intersects(fact.spec.time.effective())
                || fact.revision.is_some_and(|(_, replaced)| target.intersects(replaced))
        }).collect();
        if relevant.is_empty() { return Ok(None); }
        let by_id: BTreeMap<_, _> = self.versions.iter().enumerate()
            .map(|(index, version)| (version.fact.id, index)).collect();
        let mut influential: BTreeSet<_> = relevant.iter().copied().collect();
        for index in &relevant {
            for id in &self.versions[*index].fact.history {
                let Some(ancestor) = by_id.get(id) else { return Ok(None); };
                // A descendant binds this ID/order, not an independently
                // available copy of the ancestor's external witness metadata.
                if eligible.contains(ancestor) { influential.insert(*ancestor); }
            }
        }
        let influential: Vec<_> = influential.into_iter().collect();
        let mut label = Label::public();
        let mut rights = RightsManifest::new([])?;
        for index in &influential {
            let spec = &self.versions[*index].fact.spec;
            let (Ok(joined_label), Ok(joined_rights)) =
                (label.join(&spec.confidentiality), rights.join(&spec.rights))
            else { return Ok(None); };
            label = joined_label;
            rights = joined_rights;
        }

        let mut out = target.canonical();
        out.text(&world.to_string());
        out.text(cut.anchor().as_str()); out.u64(cut.sequence());
        out.i64(cut.at().unix_seconds()); target.encode(&mut out);
        out.count(influential.len());
        for index in &influential {
            let version = &self.versions[*index];
            out.digest(version.fact.id.digest());
            out.boolean(relevant.binary_search(index).is_ok());
            out.u64(version.admitted_sequence); out.u64(u64::from(version.ordinal));
            put_availability(&mut out, version.available_to_decider);
            out.digest(version.witness.digest);
            // Later invalidation cannot rewrite a successful earlier-cut
            // fingerprint. Only the state actually consumed at this cut binds.
            let invalidated = version.witness.invalidated_at_sequence
                .filter(|sequence| *sequence <= cut.sequence());
            out.boolean(invalidated.is_some());
            if let Some(sequence) = invalidated { out.u64(sequence); }
        }
        let fingerprint = match out.finish() {
            Ok(bytes) => hash(&bytes),
            Err(_) => return Ok(None),
        };
        Ok(Some(QueryInputs { relevant, influential, by_id, label, rights, fingerprint }))
    }

    fn check_query(
        &self, inputs: &QueryInputs, world: &WorldId, cut: &QueryCut,
        context: &ViewContext<'_>,
    ) -> Result<(), RecordError> {
        guard_typed_record(context)?;
        if self.versions[0].fact.world() != world { return Err(RecordError::WorldMismatch); }
        // Tombstones, conflicting candidates and their eligible lineage are
        // consumed even if no value is ultimately selected. Check them before
        // gap/conflict diagnostics, but always after the outer disclosure guard.
        if inputs.influential.iter().any(|index|
            self.versions[*index].witness.invalidated_at_sequence
                .is_some_and(|sequence| sequence <= cut.sequence())
        ) { return Err(RecordError::StaleAnchor); }
        Ok(())
    }

    fn selected_view(
        &self, index: usize, effective: Instant, cut: &QueryCut,
    ) -> Result<LegalView, RecordError> {
        let selected = &self.versions[index];
        let mut view = selected.fact.view()?;
        view.eligibility = Some(LegalEligibility {
            cut: cut.clone(), effective, witness: selected.witness.digest,
        });
        Ok(view)
    }

    fn interval_partition(
        &self, requested: TimeInterval, inputs: &QueryInputs,
    ) -> Result<Vec<(TimeInterval, usize)>, RecordError> {
        // At most four distinct source boundaries and six events per relevant
        // version. Each history is traversed only when its own mask changes;
        // the admission bounds total lineage references as well as versions.
        let mut boundaries: BTreeMap<Instant, Vec<BoundaryEvent>> = BTreeMap::new();
        boundaries.entry(requested.start()).or_default();
        boundaries.entry(requested.end()).or_default();
        for index in &inputs.relevant {
            let fact = &self.versions[*index].fact;
            add_boundary_span(&mut boundaries, requested, fact.spec.time.effective(), *index, false);
            if !fact.history.is_empty() {
                add_boundary_span(&mut boundaries, requested, fact.spec.time.effective(), *index, true);
                if let Some((_, replaced)) = fact.revision {
                    add_boundary_span(&mut boundaries, requested, replaced, *index, true);
                }
            }
        }
        let mut state = SelectionState::new(&self.versions, &inputs.by_id);
        let mut previous = None;
        let mut spans: Vec<(TimeInterval, usize)> = Vec::new();
        for (at, events) in boundaries {
            if let Some(start) = previous {
                let selected = state.selected()?;
                let span = TimeInterval::new(start, at)
                    .map_err(|_| RecordError::Invalid("legal interval partition"))?;
                if let Some((last, index)) = spans.last_mut()
                    && *index == selected && last.end() == span.start() {
                    // The history admits one version per immutable identity,
                    // so an unchanged index also binds the identical witness.
                    *last = TimeInterval::new(last.start(), span.end())
                        .map_err(|_| RecordError::Invalid("legal interval coalescing"))?;
                } else {
                    if spans.len() >= MAX_INTERVAL_SEGMENTS {
                        return Err(RecordError::Invalid("legal interval segment bound"));
                    }
                    spans.push((span, selected));
                }
            }
            for event in events {
                match event {
                    BoundaryEvent::Candidate { index, active } => state.candidate(index, active),
                    BoundaryEvent::Mask { index, active } => state.mask(index, active)?,
                }
            }
            previous = Some(at);
        }
        Ok(spans)
    }
}

#[derive(Clone, Copy)]
enum BoundaryEvent {
    Candidate { index: usize, active: bool },
    Mask { index: usize, active: bool },
}
fn add_boundary_span(
    boundaries: &mut BTreeMap<Instant, Vec<BoundaryEvent>>, requested: TimeInterval,
    span: TimeInterval, index: usize, mask: bool,
) {
    let Some(span) = span.intersection(requested) else { return; };
    for (at, active) in [(span.start(), true), (span.end(), false)] {
        let event = if mask { BoundaryEvent::Mask { index, active } }
            else { BoundaryEvent::Candidate { index, active } };
        boundaries.entry(at).or_default().push(event);
    }
}

/// Common point/interval selector. A mask removes every ancestor identity, not
/// merely the direct predecessor, but it never promotes an unavailable payload.
struct SelectionState<'a> {
    versions: &'a [AdmittedLegalVersion],
    by_id: &'a BTreeMap<LegalFactId, usize>,
    active: Vec<bool>,
    masks: Vec<usize>,
    leaves: BTreeSet<usize>,
}
impl<'a> SelectionState<'a> {
    fn new(
        versions: &'a [AdmittedLegalVersion], by_id: &'a BTreeMap<LegalFactId, usize>,
    ) -> Self {
        Self {
            versions, by_id, active: vec![false; versions.len()],
            masks: vec![0; versions.len()], leaves: BTreeSet::new(),
        }
    }
    fn candidate(&mut self, index: usize, active: bool) {
        self.active[index] = active;
        if active && self.masks[index] == 0 { self.leaves.insert(index); }
        else { self.leaves.remove(&index); }
    }
    fn mask(&mut self, index: usize, active: bool) -> Result<(), RecordError> {
        for id in &self.versions[index].fact.history {
            let ancestor = *self.by_id.get(id)
                .ok_or(RecordError::Invalid("legal lineage reference"))?;
            let next = if active { self.masks[ancestor].checked_add(1) }
                else { self.masks[ancestor].checked_sub(1) };
            self.masks[ancestor] = next.ok_or(RecordError::Invalid("legal lineage mask balance"))?;
            if self.active[ancestor] && self.masks[ancestor] == 0 { self.leaves.insert(ancestor); }
            else { self.leaves.remove(&ancestor); }
        }
        Ok(())
    }
    fn selected(&self) -> Result<usize, RecordError> {
        if self.leaves.len() != 1 { return Err(RecordError::LegalStatusInsufficient); }
        self.leaves.first().copied().ok_or(RecordError::LegalStatusInsufficient)
    }
}
