//! Immutable whole-capture replacement history. Omitted rows are withdrawals;
//! selection never fills a later snapshot's holes from older data.
mod coverage;
mod diff;
pub use coverage::{
    CerCoverageDayState, CerCoverageGap, CerCoverageQuantity, CerCoverageRead, CerCoverageRequest,
    CerCoverageView, CerCoverageWitness, CerDayCoverage, CerSliceDay, CerSliceRead, CerSliceUse,
    CerValidatedSlice, MAX_CER_COVERAGE_DAYS,
};
pub use diff::{
    CerVintageChange, CerVintageDayDiff, CerVintageDayState, CerVintageDiffRequest,
    CerVintageDiffView, CerVintageEndpoint, CerVintageObservation, MAX_CER_VINTAGE_DIFF_DAYS,
};
use super::*;
use fpline_claim::{
    DisclosureForm, Existence, GuardedOutput, Label, Projected, QueryCut, RightsManifest,
    SourceRestrictions, ViewContext, guard, project_filing_calculation,
};
use fpline_time::SupportedTime;

#[derive(Clone, Eq, PartialEq)]
pub struct CerGasHistory {
    snapshots: Vec<CerGasSnapshot>,
}
impl fmt::Debug for CerGasHistory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CerGasHistory").finish_non_exhaustive()
    }
}

/// First admitted issuer vintage among retained eligible captures containing
/// this exact series/day. Uncertain publication intervals remain evidence and
/// never reorder issuer vintages. An unavailable earlier capture may exist;
/// `source_sha256` identifies the actual retained witness.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CerPublication {
    pub revision: u64,
    pub publication: SupportedTime,
    pub source_sha256: SourceSha256,
    pub publication_source: SourceSha256,
}

/// Authorized immutable selection, not a continuing disclosure permission.
/// A consumer must call `project` (or its common full-lineage guard) again before
/// disclosing a calculation. Debug never emits source text or hidden identity.
#[derive(Clone, Eq, PartialEq)]
pub struct CerSeriesSnapshot {
    key: CerSeriesKey,
    rows: Vec<CerGasRow>,
    capture: CerCapture,
    schema: CerGasSchema,
    cut: QueryCut,
    restrictions: SourceRestrictions,
    sources: BTreeSet<SourceSha256>,
    witnesses: BTreeSet<Digest>,
    material_sequence: u64,
    material_availability: AvailabilityTime,
    withdrawn: BTreeSet<CivilDate>,
    first: BTreeMap<CivilDate, CerPublication>,
    digest: Digest,
}
impl fmt::Debug for CerSeriesSnapshot {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CerSeriesSnapshot").finish_non_exhaustive()
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CerLastAvailable<'a> {
    /// Latest reported date in the selected snapshot, even when its quantities
    /// are blank. There is deliberately no last-nonblank fallback.
    pub row: &'a CerGasRow,
    pub revision: u64,
    pub publication: AvailabilityTime,
    pub first_publication: &'a CerPublication,
}
impl CerSeriesSnapshot {
    pub fn key(&self) -> &CerSeriesKey {
        &self.key
    }
    pub fn rows(&self) -> &[CerGasRow] {
        &self.rows
    }
    pub fn capture(&self) -> &CerCapture {
        &self.capture
    }
    pub fn schema(&self) -> &CerGasSchema {
        &self.schema
    }
    pub fn cut(&self) -> &QueryCut {
        &self.cut
    }
    pub fn scope(&self) -> &FilingDecisionScope {
        &self.capture.scope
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
    pub fn withdrawn_dates(&self) -> &BTreeSet<CivilDate> {
        &self.withdrawn
    }
    pub fn first_publication(&self, date: CivilDate) -> Option<&CerPublication> {
        self.first.get(&date)
    }
    pub const fn fingerprint(&self) -> Digest {
        self.digest
    }
    pub fn last_available(&self) -> Result<Option<CerLastAvailable<'_>>, CerError> {
        let Some(row) = self.rows.last() else {
            return Ok(None);
        };
        if self
            .rows
            .iter()
            .rev()
            .skip(1)
            .any(|other| other.date == row.date)
        {
            return Err(CerError::Conflicted);
        }
        Ok(Some(CerLastAvailable {
            row,
            revision: self.capture.revision,
            publication: self.capture.publication,
            first_publication: self.first.get(&row.date).ok_or(CerError::InvalidCapture)?,
        }))
    }
    pub fn project(
        &self,
        sender: &Label,
        context: &ViewContext<'_>,
    ) -> Result<Projected<Result<Self, CerError>>, ClaimError> {
        project_series_payload(self.scope(), &[&self.restrictions], sender, context, || {
            let mut projected = self.clone();
            projected.restrictions.label = projected.restrictions.label.join(sender)?;
            if projected.restrictions.label != self.restrictions.label {
                let mut bytes = b"fpline.cer-gas-series-taint/1\0".to_vec();
                bytes.extend_from_slice(self.digest.as_bytes());
                bytes.extend_from_slice(projected.restrictions.label.digest().as_bytes());
                projected.digest = hash(&bytes);
            }
            Ok(projected)
        })
    }
}

impl CerGasHistory {
    /// Retains every supplied admission, including multiple receipts for the
    /// same raw bytes. A caller appends by constructing another history with its
    /// old immutable snapshots and new captures; no in-place rewrite exists.
    pub fn new(mut snapshots: Vec<CerGasSnapshot>) -> Result<Self, CerError> {
        if snapshots.is_empty() || snapshots.len() > MAX_CER_VINTAGES {
            return Err(CerError::Limit);
        }
        let first = &snapshots[0].capture;
        if snapshots.iter().any(|snapshot| {
            snapshot.capture.scope != first.scope || snapshot.capture.source_key != first.source_key
        }) {
            return Err(CerError::SourceMismatch);
        }
        let count = snapshots
            .iter()
            .try_fold(0_usize, |sum, snapshot| {
                sum.checked_add(snapshot.rows.len())
            })
            .ok_or(CerError::Limit)?;
        if count > MAX_CER_HISTORY_ROWS {
            return Err(CerError::Limit);
        }
        snapshots.sort_by_key(|snapshot| (snapshot.capture.revision, snapshot.digest));
        Ok(Self { snapshots })
    }

    /// Operational as-of view. Publication's latest possible instant, actual
    /// retrieval, admission availability and authority sequence must all fit the
    /// explicit cut. A later revision cannot alter an earlier cut's result.
    pub fn project_series(
        &self,
        key: &CerSeriesKey,
        cut: &QueryCut,
        sender: &Label,
        context: &ViewContext<'_>,
    ) -> Result<Projected<Result<CerSeriesSnapshot, CerError>>, ClaimError> {
        let snapshots: Vec<_> = self
            .snapshots
            .iter()
            .filter(|snapshot| eligible(&snapshot.capture, cut))
            .collect();
        if snapshots.is_empty() || snapshots.iter().any(|snapshot| !covered(snapshot)) {
            return Ok(Projected::NotFound);
        }
        let restrictions: Vec<_> = snapshots
            .iter()
            .map(|snapshot| &snapshot.capture.admission.restrictions)
            .collect();
        let scope = &self.snapshots[0].capture.scope;
        project_series_payload(scope, &restrictions, sender, context, || {
            self.select(key, cut, &snapshots, sender)
        })
    }

    fn select(
        &self,
        key: &CerSeriesKey,
        cut: &QueryCut,
        snapshots: &[&CerGasSnapshot],
        sender: &Label,
    ) -> Result<CerSeriesSnapshot, CerError> {
        let mut revisions: BTreeMap<u64, (&CerGasSnapshot, SourceSha256, Digest)> = BTreeMap::new();
        for snapshot in snapshots {
            if let Some((old, raw, schema)) = revisions.get_mut(&snapshot.capture.revision) {
                if *raw != snapshot.capture.source_sha256 || *schema != snapshot.schema.digest {
                    return Err(CerError::Conflicted);
                }
                // Identical issuer payloads keep every receipt in lineage. This
                // deterministic representative does not order issuer revisions.
                if receipt_order(snapshot) < receipt_order(old) {
                    *old = snapshot;
                }
            } else {
                revisions.insert(
                    snapshot.capture.revision,
                    (
                        snapshot,
                        snapshot.capture.source_sha256,
                        snapshot.schema.digest,
                    ),
                );
            }
        }
        let selected = revisions
            .last_key_value()
            .ok_or(CerError::NoObservation)?
            .1
            .0;
        let mut rows: Vec<_> = selected
            .rows
            .iter()
            .filter(|row| &row.key == key)
            .cloned()
            .collect();
        rows.sort_by_key(|row| (row.date, row.record));
        let current: BTreeSet<_> = rows.iter().map(|row| row.date).collect();
        let mut first = BTreeMap::new();
        let mut sources = BTreeSet::new();
        let mut witnesses = BTreeSet::new();
        let mut material_sequence = 0;
        let mut earliest = None;
        let mut latest = None;
        let mut canonical = b"fpline.cer-gas-series/1\0".to_vec();
        put_text(&mut canonical, cut.anchor().as_str());
        canonical.extend_from_slice(&cut.sequence().to_le_bytes());
        canonical.extend_from_slice(&cut.at().unix_seconds().to_le_bytes());
        for value in [
            &key.company,
            &key.pipeline,
            &key.point,
            &key.direction,
            &key.trade_type,
        ] {
            put_text(&mut canonical, value);
        }
        for value in [&key.commodity, &key.product] {
            canonical.push(u8::from(value.is_some()));
            if let Some(value) = value {
                put_text(&mut canonical, value);
            }
        }
        canonical.extend_from_slice(&(snapshots.len() as u64).to_le_bytes());
        for snapshot in snapshots {
            canonical.extend_from_slice(snapshot.digest.as_bytes());
            sources.extend(snapshot.material_sources());
            witnesses.insert(snapshot.capture.admission.witness);
            material_sequence = material_sequence.max(snapshot.capture.admission.sequence);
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
            let AvailabilityTime::Supported(publication) = snapshot.capture.publication else {
                return Err(CerError::AvailabilityLookahead);
            };
            let candidate = CerPublication {
                revision: snapshot.capture.revision,
                publication,
                source_sha256: snapshot.capture.source_sha256,
                publication_source: snapshot.capture.publication_source,
            };
            for row in snapshot.rows.iter().filter(|row| &row.key == key) {
                let replace = first
                    .get(&row.date)
                    .is_none_or(|old| publication_order(&candidate) < publication_order(old));
                if replace {
                    first.insert(row.date, candidate.clone());
                }
            }
        }
        if first.is_empty() {
            return Err(CerError::NoObservation);
        }
        let withdrawn = first
            .keys()
            .copied()
            .filter(|date| !current.contains(date))
            .collect();
        let mut restrictions = join_restrictions(
            snapshots
                .iter()
                .map(|snapshot| &snapshot.capture.admission.restrictions),
        )?;
        restrictions.label = restrictions.label.join(sender)?;
        canonical.extend_from_slice(restrictions.label.digest().as_bytes());
        Ok(CerSeriesSnapshot {
            key: key.clone(),
            rows,
            capture: selected.capture.clone(),
            schema: selected.schema.clone(),
            cut: cut.clone(),
            restrictions,
            sources,
            witnesses,
            material_sequence,
            material_availability: AvailabilityTime::Supported(
                SupportedTime::new(
                    earliest.ok_or(CerError::InvalidCapture)?,
                    latest.ok_or(CerError::InvalidCapture)?,
                )
                .map_err(|_| CerError::InvalidCapture)?,
            ),
            withdrawn,
            first,
            digest: hash(&canonical),
        })
    }
}

fn receipt_order(snapshot: &CerGasSnapshot) -> (u64, u32, Instant, Digest) {
    (
        snapshot.capture.admission.sequence,
        snapshot.capture.admission.ordinal,
        snapshot.capture.retrieved_at,
        snapshot.digest,
    )
}
fn publication_order(
    value: &CerPublication,
) -> (u64, Instant, Instant, SourceSha256, SourceSha256) {
    (
        value.revision,
        value.publication.latest(),
        value.publication.earliest(),
        value.source_sha256,
        value.publication_source,
    )
}
fn eligible(capture: &CerCapture, cut: &QueryCut) -> bool {
    capture.admission.sequence <= cut.sequence()
        && capture
            .admission
            .available_to_decider
            .available_by(cut.at())
        && capture.publication.available_by(cut.at())
        && capture.retrieved_at <= cut.at()
}
fn covered(snapshot: &CerGasSnapshot) -> bool {
    let rights = snapshot.capture.admission.restrictions.rights.sources();
    if rights.iter().any(|right| {
        right.source.as_bytes().iter().all(|byte| *byte == 0)
            || right.terms.as_bytes().iter().all(|byte| *byte == 0)
    }) {
        return false;
    }
    snapshot.material_sources().iter().all(|source| {
        snapshot
            .capture
            .admission
            .restrictions
            .rights
            .sources()
            .iter()
            .any(|right| right.source.as_bytes() == source.as_bytes())
    })
}
fn join_restrictions<'a>(
    sources: impl Iterator<Item = &'a SourceRestrictions>,
) -> Result<SourceRestrictions, CerError> {
    let mut label = Label::public();
    let mut rights = RightsManifest::new([])?;
    for source in sources {
        label = label.join(&source.label)?;
        rights = rights.join(&source.rights)?;
    }
    Ok(SourceRestrictions { label, rights })
}
fn project_series_payload<T>(
    scope: &FilingDecisionScope,
    sources: &[&SourceRestrictions],
    sender: &Label,
    context: &ViewContext<'_>,
    materialize: impl FnOnce() -> Result<T, CerError>,
) -> Result<Projected<Result<T, CerError>>, ClaimError> {
    let Ok(restrictions) = join_restrictions(sources.iter().copied()) else {
        return Ok(Projected::NotFound);
    };
    project_filing_calculation(&scope.world, &[], sources, sender, context, || {
        // The standard typed guard handles public naming and form precedence.
        // Require the actual field, so an empty declared SourceUse cannot grant
        // a complete series. A second lazy guard enforces its original text.
        let field = ScopeId::parse(CER_GAS_SERIES_FIELD)?;
        if restrictions.rights.sources().iter().any(|source| {
            !context
                .usage
                .sources
                .get(source)
                .is_some_and(|used| used.fields.contains(&field))
        }) {
            return Err(CerError::GrantConditionsExceeded);
        }
        let mut usage = context.usage.clone();
        usage.form = DisclosureForm::FreeText;
        let text_context = ViewContext {
            viewer: context.viewer,
            policy: context.policy,
            usage: &usage,
        };
        match guard(
            Some(GuardedOutput {
                world: &scope.world,
                label: &restrictions.label,
                existence: &Existence::ContentOnly,
                digest: hash(b"fpline.cer-text-disclosure/1"),
                rights: &restrictions.rights,
            }),
            &text_context,
            || (),
        )? {
            Projected::Visible(()) => materialize(),
            _ => Err(CerError::GrantConditionsExceeded),
        }
    })
}
