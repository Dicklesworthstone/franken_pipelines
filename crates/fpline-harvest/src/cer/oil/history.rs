//! Whole-capture monthly selection. Product/month omissions remain omissions;
//! a later export is never repaired by borrowing rows from an earlier revision.
use super::*;
use fpline_claim::{
    DisclosureForm, Existence, GuardedOutput, Label, Projected, QueryCut, RightsManifest,
    SourceRestrictions, ViewContext, guard, project_filing_calculation,
};
use fpline_time::SupportedTime;

mod decision;
pub use decision::{CerOilDecision, CerOilPanelRequest};

pub const MAX_CER_OIL_SERIES_KEYS: usize = 16;

#[derive(Clone, Eq, PartialEq)]
pub struct CerOilHistory {
    snapshots: Vec<CerOilSnapshot>,
}
impl fmt::Debug for CerOilHistory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CerOilHistory").finish_non_exhaustive()
    }
}

/// A guarded selection of exact monthly keys from one issuer snapshot. A
/// consumer can request heavy and light together without independently choosing
/// their vintages. All identity dimensions, including service, remain exact.
/// This value is immutable evidence, not continuing disclosure authorization.
#[derive(Clone, Eq, PartialEq)]
pub struct CerOilSeriesSnapshot {
    keys: BTreeSet<CerMonthlySeriesKey>,
    rows: Vec<CerOilRow>,
    capture: CerCapture,
    schema: CerOilSchema,
    cut: QueryCut,
    restrictions: SourceRestrictions,
    sources: BTreeSet<SourceSha256>,
    witnesses: BTreeSet<Digest>,
    material_sequence: u64,
    material_availability: AvailabilityTime,
    withdrawn: BTreeSet<(CerMonthlySeriesKey, Month)>,
    first: BTreeMap<(CerMonthlySeriesKey, Month), CerPublication>,
    digest: Digest,
    decision: Option<CerOilDecision>,
}
impl fmt::Debug for CerOilSeriesSnapshot {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CerOilSeriesSnapshot")
            .finish_non_exhaustive()
    }
}
impl CerOilSeriesSnapshot {
    pub fn keys(&self) -> &BTreeSet<CerMonthlySeriesKey> {
        &self.keys
    }
    pub fn rows(&self) -> &[CerOilRow] {
        &self.rows
    }
    pub fn capture(&self) -> &CerCapture {
        &self.capture
    }
    pub fn schema(&self) -> &CerOilSchema {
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
    pub fn withdrawn_months(&self) -> &BTreeSet<(CerMonthlySeriesKey, Month)> {
        &self.withdrawn
    }
    pub fn first_publications(&self) -> &BTreeMap<(CerMonthlySeriesKey, Month), CerPublication> {
        &self.first
    }
    pub fn first_publication(
        &self,
        key: &CerMonthlySeriesKey,
        month: Month,
    ) -> Option<&CerPublication> {
        self.first.get(&(key.clone(), month))
    }
    pub fn decision(&self) -> Option<&CerOilDecision> { self.decision.as_ref() }
    pub const fn fingerprint(&self) -> Digest {
        self.digest
    }

    /// Repeat current source/text rights checks before returning stored rows.
    pub fn project(
        &self,
        sender: &Label,
        context: &ViewContext<'_>,
    ) -> Result<Projected<Result<Self, CerError>>, ClaimError> {
        project_payload(self.scope(), &[&self.restrictions], sender, context, || {
            let mut projected = self.clone();
            projected.restrictions.label = projected.restrictions.label.join(sender)?;
            if projected.restrictions.label != self.restrictions.label {
                let mut bytes = b"fpline.cer-oil-series-taint/1\0".to_vec();
                bytes.extend_from_slice(self.digest.as_bytes());
                bytes.extend_from_slice(projected.restrictions.label.digest().as_bytes());
                projected.digest = hash(&bytes);
            }
            Ok(projected)
        })
    }
}

impl CerOilHistory {
    /// Preserve every supplied admission, including multiple receipts for the
    /// same issuer bytes. Caller-owned snapshots have already been fully parsed.
    pub fn new(mut snapshots: Vec<CerOilSnapshot>) -> Result<Self, CerError> {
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

    /// Select the latest complete issuer capture at an operational cut, then
    /// select the requested exact keys from that capture. Capture selection is
    /// independent of whether one or every requested product has disappeared.
    /// Publication upper bound, retrieval, admission time and sequence must all
    /// fit the cut. All eligible lineage is guarded before reading any rows or
    /// revealing conflicting issuer revisions.
    pub fn project_series(
        &self,
        keys: &BTreeSet<CerMonthlySeriesKey>,
        cut: &QueryCut,
        sender: &Label,
        context: &ViewContext<'_>,
    ) -> Result<Projected<Result<CerOilSeriesSnapshot, CerError>>, ClaimError> {
        self.project_checked(keys, cut, sender, context, None)
    }

    /// Validate the entire requested product/month panel under the SourceCard
    /// at this decision cut. Missing values remain explicit on the selected
    /// issuer revision and cannot qualify the panel as fresh.
    pub fn project_throughput_panel(
        &self,
        request: &CerOilPanelRequest,
        catalog: &crate::SourceCatalog,
        expected_catalog: crate::CatalogPin,
        cut: &QueryCut,
        sender: &Label,
        context: &ViewContext<'_>,
    ) -> Result<Projected<Result<CerOilSeriesSnapshot, CerError>>, ClaimError> {
        let keys = request.months.keys().take(MAX_CER_OIL_SERIES_KEYS + 1).cloned().collect();
        self.project_checked(&keys, cut, sender, context, Some((request, catalog, expected_catalog)))
    }

    fn project_checked(
        &self, keys: &BTreeSet<CerMonthlySeriesKey>, cut: &QueryCut, sender: &Label,
        context: &ViewContext<'_>,
        decision: Option<(&CerOilPanelRequest, &crate::SourceCatalog, crate::CatalogPin)>,
    ) -> Result<Projected<Result<CerOilSeriesSnapshot, CerError>>, ClaimError> {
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
        project_payload(
            &self.snapshots[0].capture.scope,
            &restrictions,
            sender,
            context,
            || self.select(keys, cut, &snapshots, sender, decision),
        )
    }

    fn select(
        &self,
        keys: &BTreeSet<CerMonthlySeriesKey>,
        cut: &QueryCut,
        snapshots: &[&CerOilSnapshot],
        sender: &Label,
        decision: Option<(&CerOilPanelRequest, &crate::SourceCatalog, crate::CatalogPin)>,
    ) -> Result<CerOilSeriesSnapshot, CerError> {
        if keys.is_empty() || keys.len() > MAX_CER_OIL_SERIES_KEYS {
            return Err(CerError::Limit);
        }
        let mut revisions: BTreeMap<u64, &CerOilSnapshot> = BTreeMap::new();
        for snapshot in snapshots {
            if let Some(old) = revisions.get_mut(&snapshot.capture.revision) {
                if old.capture.source_sha256 != snapshot.capture.source_sha256
                    || old.schema.fingerprint() != snapshot.schema.fingerprint()
                {
                    return Err(CerError::Conflicted);
                }
                // Receipts do not order issuer revisions. Retain them all in
                // lineage and choose the representative deterministically.
                if receipt_order(snapshot) < receipt_order(old) {
                    *old = snapshot;
                }
            } else {
                revisions.insert(snapshot.capture.revision, snapshot);
            }
        }
        let selected = revisions.last_key_value().ok_or(CerError::NoObservation)?.1;
        let mut rows: Vec<_> = selected
            .rows
            .iter()
            .filter(|row| keys.contains(&row.key))
            .cloned()
            .collect();
        rows.sort_by(|left, right| {
            (left.month, &left.key, left.record).cmp(&(right.month, &right.key, right.record))
        });
        let current: BTreeSet<_> = rows
            .iter()
            .map(|row| (row.key.clone(), row.month))
            .collect();
        let mut first = BTreeMap::new();
        let mut sources = BTreeSet::new();
        let mut witnesses = BTreeSet::new();
        let mut material_sequence = 0;
        let mut earliest = None;
        let mut latest = None;
        let mut canonical = b"fpline.cer-oil-series/1\0".to_vec();
        put_text(&mut canonical, cut.anchor().as_str());
        canonical.extend_from_slice(&cut.sequence().to_le_bytes());
        canonical.extend_from_slice(&cut.at().unix_seconds().to_le_bytes());
        canonical.extend_from_slice(&(keys.len() as u64).to_le_bytes());
        for key in keys {
            for value in [&key.company, &key.pipeline, &key.point] {
                put_text(&mut canonical, value);
            }
            for value in [
                &key.direction,
                &key.trade_type,
                &key.commodity,
                &key.product,
                &key.service,
            ] {
                canonical.push(u8::from(value.is_some()));
                if let Some(value) = value {
                    put_text(&mut canonical, value);
                }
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
            for row in snapshot.rows.iter().filter(|row| keys.contains(&row.key)) {
                let coordinate = (row.key.clone(), row.month);
                let replace = first
                    .get(&coordinate)
                    .is_none_or(|old| publication_order(&candidate) < publication_order(old));
                if replace {
                    first.insert(coordinate, candidate.clone());
                }
            }
        }
        if first.is_empty() {
            return Err(CerError::NoObservation);
        }
        let withdrawn = first
            .keys()
            .filter(|coordinate| !current.contains(*coordinate))
            .cloned()
            .collect();
        let mut restrictions = join_restrictions(
            snapshots
                .iter()
                .map(|snapshot| &snapshot.capture.admission.restrictions),
        )?;
        restrictions.label = restrictions.label.join(sender)?;
        canonical.extend_from_slice(restrictions.label.digest().as_bytes());
        let decision = match decision {
            Some((request, catalog, pin)) => Some(decision::check(
                request, catalog, pin, cut, &revisions, snapshots, &mut canonical,
            )?),
            None => None,
        };
        Ok(CerOilSeriesSnapshot {
            decision,
            keys: keys.clone(),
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

fn receipt_order(snapshot: &CerOilSnapshot) -> (u64, u32, Instant, Digest) {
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
fn covered(snapshot: &CerOilSnapshot) -> bool {
    let rights = snapshot.capture.admission.restrictions.rights.sources();
    if rights
        .iter()
        .any(|right| right.source.as_bytes() == &[0; 32] || right.terms.as_bytes() == &[0; 32])
    {
        return false;
    }
    snapshot.material_sources().iter().all(|source| {
        rights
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
fn project_payload<T>(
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
        let field = ScopeId::parse(CER_OIL_SERIES_FIELD)?;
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
                digest: hash(b"fpline.cer-oil-text-disclosure/1"),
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
