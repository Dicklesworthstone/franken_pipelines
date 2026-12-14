//! Guarded bridge from selected Form 2 FilingFacts to the Page 520 census.
//! The snapshot owner admits the filing roster, absence of a line, concept/axis
//! mapping, civil offset, common basis and supporting source restrictions.
use super::*;
use fpline_claim::{
    ClaimError, DisclosureVenue, FilingAccuracyDeclaration, FilingDecisionScope, FilingForm, FilingLocator,
    FilingPeriod, FilingQName, FilingReadMode, FilingRespondent, FilingSelection,
    FilingValueView, Label, Projected, QueryCut, RecordError, Restriction, SourceRestrictions, ViewContext,
    project_filing_calculation,
};
use fpline_time::{AvailabilityTime, CivilDate, TimeInterval};
use fpline_units::{BasisRow, Unit};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Page520Concepts {
    pub receipts_16: FilingQName,
    pub deliveries_30: FilingQName,
    pub lauf_32: FilingQName,
    pub filed_total_34: FilingQName,
}

impl Page520Concepts {
    fn lines(&self) -> [&FilingQName; 4] {
        [&self.receipts_16, &self.deliveries_30, &self.lauf_32, &self.filed_total_34]
    }

    fn valid_for(&self, axis: &FilingQName) -> bool {
        let lines = self.lines();
        lines.iter().enumerate().all(|(i, name)| *name != axis && !lines[..i].contains(name))
    }
}

/// Expanded names and exact member aliases of one captured taxonomy release.
/// Member values refer to the canonical systems in the Page 520 snapshot.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Page520Taxonomy {
    pub concepts: Page520Concepts,
    pub system_axis: FilingQName,
    pub members: BTreeMap<FilingDimensionValue, FilingDimensionValue>,
}

/// One row in the admitted filing roster. A line absent from the filing is
/// None. A filed nil has its own selection and retains the immutable ff_ witness.
pub struct Page520Selections {
    pub key: CensusKey,
    pub filing_id: ScopeId,
    pub published: Instant,
    pub source: SourceSha256,
    pub receipts_16: Option<FilingSelection>,
    pub deliveries_30: Option<FilingSelection>,
    pub lauf_32: Option<FilingSelection>,
    pub filed_total_34: Option<FilingSelection>,
}
impl Page520Selections {
    fn lines(&self) -> [Option<&FilingSelection>; 4] {
        [self.receipts_16.as_ref(), self.deliveries_30.as_ref(), self.lauf_32.as_ref(),
            self.filed_total_34.as_ref()]
    }
}

pub struct Page520Snapshot {
    pub pins: CensusPins,
    pub cut: QueryCut,
    pub decision: FilingDecisionScope,
    pub read_mode: FilingReadMode,
    pub concepts: Page520Concepts,
    pub system_axis: FilingQName,
    /// Reviewed member identities, including typed-XML spelling aliases across filings.
    pub members: BTreeMap<FilingDimensionValue, FilingDimensionValue>,
    /// Canonical members identified as totals or defaults by the taxonomy owner.
    pub totals: BTreeSet<FilingDimensionValue>,
    pub basis: BasisRow,
    pub minutes_east_of_utc: i16,
    /// Declared rights must cover the three pins and every eligible raw filing,
    /// including those represented only by absent cells.
    pub restrictions: SourceRestrictions,
    pub roster: Vec<Page520Selections>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SourceCensusError {
    Record(RecordError),
    Census(CensusError),
    InvalidMapping,
    MissingSourceRights,
    SourceMismatch,
    UnknownAccuracy,
    UnsupportedValue,
}
impl From<RecordError> for SourceCensusError {
    fn from(error: RecordError) -> Self { Self::Record(error) }
}

impl Page520Snapshot {
    /// Recheck the complete material input set on each read. Values and
    /// denominator membership are constructed only inside the guarded callback.
    pub fn project(&self, sender: &Label, context: &ViewContext<'_>)
        -> Result<Projected<Result<CensusResult, SourceCensusError>>, ClaimError> {
        self.project_with_taxonomies(sender, context, &BTreeMap::new())
    }

    /// Use the pinned release assigned to each original filing's SHA-256.
    /// Sources without an override use the snapshot's canonical vocabulary.
    pub fn project_with_taxonomies(&self, sender: &Label, context: &ViewContext<'_>,
        taxonomies: &BTreeMap<SourceSha256, &Page520Taxonomy>)
        -> Result<Projected<Result<CensusResult, SourceCensusError>>, ClaimError> {
        if self.roster.len() > MAX_CENSUS_FILINGS { return Ok(Projected::NotFound); }
        let sender = sender.join(&Label::new([Restriction::Internal])?)?;
        let eligible = || self.roster.iter().filter(|row| row.published <= self.cut.at());
        let selections: Vec<_> = eligible().flat_map(|row| row.lines().into_iter().flatten()).collect();
        project_filing_calculation(&self.decision.world, &selections, &[&self.restrictions],
            &sender, context, || {
                if !matches!(context.usage.venue, DisclosureVenue::Internal(_)) {
                    return Err(SourceCensusError::Record(RecordError::Invalid("census requires internal disclosure")));
                }
                // A missing line and even the size of its denominator depend on
                // the roster. Missing selections supply no rights of their own.
                let covered: BTreeSet<_> = self.restrictions.rights.sources().iter()
                    .map(|right| right.source).collect();
                let mut material = [self.pins.snapshot, self.pins.linkbase, self.pins.tolerance_row]
                    .into_iter().chain(eligible().map(|row| row.source));
                if material.any(|source| !covered.contains(&Digest::from_bytes(*source.as_bytes()))) {
                    return Err(SourceCensusError::MissingSourceRights);
                }
                if self.basis.unit() != Unit::Dth || !(-840..=840).contains(&self.minutes_east_of_utc)
                    || !self.concepts.valid_for(&self.system_axis) {
                    return Err(SourceCensusError::InvalidMapping);
                }
                let known_members: BTreeSet<_> = self.members.values().cloned().collect();
                if !self.totals.is_subset(&known_members) {
                    return Err(SourceCensusError::InvalidMapping);
                }
                let mut rows = Vec::new();
                let mut filing_sources = BTreeMap::new();
                for row in eligible() {
                    if !known_members.contains(&row.key.system) {
                        return Err(SourceCensusError::SourceMismatch);
                    }
                    let (concepts, axis, members) = match taxonomies.get(&row.source) {
                        Some(release) => {
                            if !release.concepts.valid_for(&release.system_axis) {
                                return Err(SourceCensusError::InvalidMapping);
                            }
                            (release.concepts.lines(), &release.system_axis, &release.members)
                        }
                        None => (self.concepts.lines(), &self.system_axis, &self.members),
                    };
                    let identity = (&row.key.cid, &row.filing_id);
                    let evidence = (row.source, row.published);
                    if filing_sources.insert(identity, evidence).is_some_and(|old| old != evidence) {
                        return Err(SourceCensusError::SourceMismatch);
                    }
                    let period = calendar_period(row.key.year, self.minutes_east_of_utc)?;
                    let mut lines = [FiledDth::Absent; 4];
                    for (index, selection) in row.lines().into_iter().enumerate() {
                        let Some(selection) = selection else { continue; };
                        let fact = selection.fact();
                        let key = &fact.key().cell;
                        if selection.scope() != &self.decision || selection.cut() != &self.cut
                            || selection.mode() != self.read_mode || fact.source_sha256() != row.source
                            || fact.publication_time() != AvailabilityTime::at(row.published)
                            || fact.filing_id() != &row.filing_id
                            || !matches!(key.form, FilingForm::Form2 | FilingForm::Form2A)
                            || key.respondent != FilingRespondent::Cid(row.key.cid.clone())
                            || key.period != FilingPeriod::Duration(period) {
                            return Err(SourceCensusError::SourceMismatch);
                        }
                        let FilingLocator::Xbrl { element, dimensions, .. } = &key.locator else {
                            return Err(SourceCensusError::SourceMismatch);
                        };
                        if element != concepts[index] || dimensions.len() != 1
                            || dimensions.get(axis).and_then(|member| members.get(member))
                                != Some(&row.key.system) {
                            return Err(SourceCensusError::SourceMismatch);
                        }
                        lines[index] = amount(fact.value(), fact.digest(), &self.basis)?;
                    }
                    let [receipts_16, deliveries_30, lauf_32, filed_total_34] = lines;
                    rows.push(Page520Filing { key: row.key.clone(), filing_id: row.filing_id.clone(),
                        published: row.published, source: row.source,
                        total_or_default_member: self.totals.contains(&row.key.system),
                        receipts_16, deliveries_30, lauf_32, filed_total_34 });
                }
                run_page520(&rows, self.cut.at(), self.pins).map_err(SourceCensusError::Census)
            })
    }
}

fn calendar_period(year: i32, offset_minutes: i16) -> Result<TimeInterval, SourceCensusError> {
    if !(1..=9998).contains(&year) { return Err(SourceCensusError::InvalidMapping); }
    let boundary = |year| CivilDate::new(year, 1, 1)
        .and_then(|date| Instant::from_utc(date, 0, 0, 0))
        .and_then(|instant| instant.checked_add_seconds(-i64::from(offset_minutes) * 60))
        .map_err(|_| SourceCensusError::InvalidMapping);
    TimeInterval::new(boundary(year)?, boundary(year + 1)?).map_err(|_| SourceCensusError::InvalidMapping)
}

pub(crate) fn amount(value: &FilingValueView, fact: Digest, expected: &BasisRow)
    -> Result<FiledDth, SourceCensusError> {
    let (mantissa, scale, basis, unit) = match value {
        FilingValueView::ReportedQuantity { quantity, unit, basis, accuracy } => {
            if accuracy.declaration() == FilingAccuracyDeclaration::Precision(0) {
                return Err(SourceCensusError::UnknownAccuracy);
            }
            (quantity.mantissa, quantity.scale, basis, unit)
        }
        FilingValueView::Quantity { quantity, unit, basis } =>
            (quantity.mantissa, quantity.scale, basis, unit),
        FilingValueView::Nil { .. } => return Ok(FiledDth::Nil { fact }),
        _ => return Err(SourceCensusError::UnsupportedValue),
    };
    if basis != expected || unit != Unit::Dth.symbol() { return Err(SourceCensusError::SourceMismatch); }
    let dth = Rational::from_decimal(mantissa, scale).map_err(|_| SourceCensusError::UnsupportedValue)?;
    Ok(FiledDth::Value { dth, fact })
}
