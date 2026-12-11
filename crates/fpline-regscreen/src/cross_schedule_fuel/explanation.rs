//! Documentary causes for comparisons A and B, bound to their actual operands.
use super::*;
use fpline_claim::filing_calculation::{Digest, hash};
use fpline_claim::filing_quarters::{FilingQuarterBinding, FilingQuarterConstruction};
use fpline_claim::{
    DisclosureForm, Existence, FilingCell, FilingForm, FilingLocator, FilingPeriod,
    FilingRespondent, GuardedOutput, guard,
};
use fpline_units::{BasisDefinition, BtuDef};

pub const MAX_FUEL_EXPLANATIONS: usize = MAX_SOURCE_SLOTS;
pub const FUEL_EXPLANATION_FIELD: &str = "fuel.comparison.explanation";

/// The documentary causes admitted by BD-084. Physical attributions and an
/// arbitrary explanation string have no representation in this input.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FuelExplanationCause {
    MidYearSystemChange,
    FootnotedReclassification,
    DocumentedLineConvention,
}
impl FuelExplanationCause {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::MidYearSystemChange => "mid_year_system_change",
            Self::FootnotedReclassification => "footnoted_reclassification",
            Self::DocumentedLineConvention => "documented_line_convention",
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum FuelComparison {
    StationFuel,
    AnnualQuarters(ScopeId),
}
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct FuelComparisonKey {
    pub case: FuelCaseKey,
    pub comparison: FuelComparison,
}

/// An owner-admitted interpretation of retained documentary evidence. Its pin
/// binds the comparison's complete source operands and signed residual, not a
/// year-wide permission to explain future discrepancies. Source owners remain
/// responsible for authenticating the interpretation; a digest is not a review.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FuelExplanation {
    pub cause: FuelExplanationCause,
    pub comparison_fingerprint: Digest,
    pub source: SourceSha256,
    pub locator: String,
    pub admission: FilingAdmission,
}
impl FuelExplanation {
    pub fn validate(&self) -> Result<(), CrossScheduleError> {
        self.admission.fingerprint()?;
        if self.comparison_fingerprint == Digest::from_bytes([0; 32])
            || self.source.as_bytes() == &[0; 32]
            || self.locator.trim().is_empty() || self.locator.len() > 4096
            || self.locator.chars().any(char::is_control)
            || !self.admission.restrictions.rights.sources().iter()
                .any(|right| right.source.as_bytes() == self.source.as_bytes())
        { return Err(CrossScheduleError::Invalid("documentary explanation source, pin or locator")); }
        Ok(())
    }

    /// Preflight both the typed cause and its source locator before source bytes
    /// are opened. Owners must include this guard in their complete input guard;
    /// passing it neither authenticates a capture nor grants archive permission.
    pub fn source_payload_is_authorized(
        &self, scope: &FilingDecisionScope, sender: &Label, context: &ViewContext<'_>,
    ) -> bool {
        let restrictions = &self.admission.restrictions;
        if self.source.as_bytes() == &[0; 32]
            || !restrictions.rights.sources().iter()
                .any(|right| right.source.as_bytes() == self.source.as_bytes())
        { return false; }
        let Ok(label) = sender.join(&restrictions.label) else { return false; };
        let mut usage = context.usage.clone();
        usage.sources.retain(|source, _| restrictions.rights.sources().contains(source));
        if restrictions.rights.sources().iter().any(|source| usage.sources.get(source)
            .is_none_or(|used| !used.fields.iter().any(|field| field.as_str() == FUEL_EXPLANATION_FIELD)))
        { return false; }
        [DisclosureForm::TypedValue, DisclosureForm::FreeText].into_iter().all(|form| {
            usage.form = form;
            let context = ViewContext { usage: &usage, ..*context };
            matches!(guard(Some(GuardedOutput {
                world: &scope.world, label: &label, existence: &Existence::ContentOnly,
                digest: self.comparison_fingerprint, rights: &restrictions.rights,
            }), &context, || ()), Ok(Projected::Visible(())))
        })
    }
}

impl CrossScheduleView {
    /// Pin one observed comparison for a documentary interpretation. The pin
    /// covers the scope, mapping, basis, complete declared operands, original
    /// fact/admission/revision identities, quarter constructions and residuals.
    /// It omits the serving anchor and current permissions so unchanged source
    /// evidence remains usable at later cuts. It cannot be used as a grant.
    pub fn comparison_fingerprint(&self, key: &FuelComparisonKey) -> Result<Digest, CrossScheduleError> {
        let case = self.snapshot.cases.iter().find(|case| case.key == key.case)
            .ok_or(CrossScheduleError::SourceMismatch)?;
        let result = self.cases.get(&key.case).ok_or(CrossScheduleError::SourceMismatch)?;
        let snapshot = &self.snapshot;
        let mut out = Encoder(b"fpline.fuel-documentary-comparison/1\0".to_vec());
        out.bytes(&snapshot.decision.world.to_canonical_bytes());
        out.text(snapshot.decision.context.as_str()); out.text(snapshot.decision.principal.as_str());
        out.digest(snapshot.decision.observation_policy);
        out.text(snapshot.id.as_str()); out.source(snapshot.mapping_source); out.source(snapshot.tolerance_source);
        out.integer(i64::from(snapshot.reporting_utc_offset_seconds)); out.basis(&snapshot.energy_basis)?;
        out.text(key.case.cid.as_str()); out.integer(i64::from(key.case.year)); out.text(key.case.system.as_str());
        out.text(case.annual_filing_id.as_str()); out.source(case.annual_source); out.vintage(&case.vintage);
        out.tag(match case.family { FilingQuarterFamily::GasForm2 => 0, FilingQuarterFamily::GasForm2A => 1,
            FilingQuarterFamily::OilForm6 => 2 });
        match &case.system {
            FuelSystemScope::LegacyPageLines => out.tag(0),
            FuelSystemScope::Xbrl { system_axis, system_member, station_axis } => {
                out.tag(1); out.qname(system_axis); out.dimension(system_member); out.qname(station_axis);
            },
        }
        match &key.comparison {
            FuelComparison::StationFuel => {
                out.tag(0);
                let input = case.station_fuel.as_ref().ok_or(CrossScheduleError::SourceMismatch)?;
                let view = result.station_fuel.as_ref().ok_or(CrossScheduleError::SourceMismatch)?
                    .as_ref().map_err(Clone::clone)?;
                out.selection(&input.page520_fuel);
                let mut rows: Vec<_> = input.stations.iter().collect(); rows.sort_by(|a, b| a.id.cmp(&b.id));
                out.unsigned(rows.len() as u64);
                for row in rows {
                    out.text(row.id.as_str()); out.selection(&row.source);
                    match &row.role {
                        StationRowRole::Fuel => out.tag(0),
                        StationRowRole::DeclaredSubtotal(citation) => { out.tag(1); out.citation(citation); },
                        StationRowRole::NonFuel(citation) => { out.tag(2); out.citation(citation); },
                    }
                }
                for value in [view.page520_fuel.value(), view.raw_station_sum, view.adjusted_station_sum,
                    view.raw_delta, view.adjusted_delta, view.raw_relative_delta, view.adjusted_relative_delta,
                    view.tolerance_dth] { out.optional_ratio(value); }
                let mut candidates: Vec<_> = view.subtotal_candidates.iter().collect(); candidates.sort();
                out.unsigned(candidates.len() as u64);
                for id in candidates { out.text(id.as_str()); }
                out.optional_text(view.excluded_subtotal.as_ref().map(ScopeId::as_str));
            },
            FuelComparison::AnnualQuarters(id) => {
                out.tag(1); out.text(id.as_str());
                let input = case.annual_quarters.iter().find(|line| &line.id == id)
                    .ok_or(CrossScheduleError::SourceMismatch)?;
                let view = result.annual_quarters.get(id).ok_or(CrossScheduleError::SourceMismatch)?
                    .as_ref().map_err(Clone::clone)?;
                out.tag(match input.line { Page520Line::Receipts => 0, Page520Line::DeliveriesIncludingFuel => 1,
                    Page520Line::Fuel => 2, Page520Line::Lauf => 3, Page520Line::FiledTotal => 4 });
                out.selection(&input.annual);
                let mut quarters: Vec<_> = input.quarters.iter().collect(); quarters.sort_by_key(|quarter| quarter.quarter);
                for quarter in quarters {
                    out.tag(quarter.quarter);
                    out.source(quarter.contract.mapping_source);
                    out.digest(quarter.contract.admission.fingerprint()?);
                    let sources = quarter.inputs.sources(); out.unsigned(sources.len() as u64);
                    for source in sources { out.selection(source); }
                    let observed = view.quarters.get(&quarter.quarter).ok_or(CrossScheduleError::SourceMismatch)?
                        .as_ref().map_err(|error| CrossScheduleError::Quarter(error.clone()))?;
                    out.tag(match observed.construction() { FilingQuarterConstruction::Direct => 0,
                        FilingQuarterConstruction::CompatibleYtdDifference => 1, FilingQuarterConstruction::AnnualMinusYtd => 2 });
                    out.integer(observed.period().start().unix_seconds()); out.integer(observed.period().end().unix_seconds());
                    out.ratio(observed.value());
                }
                for value in [view.annual.value(), view.quarter_sum, view.delta, view.tolerance_dth] { out.optional_ratio(value); }
            },
        }
        Ok(hash(&out.0))
    }
}

pub(super) fn apply(
    view: &mut CrossScheduleView, explanations: &BTreeMap<FuelComparisonKey, FuelExplanation>,
) -> Result<(), CrossScheduleError> {
    let at = match &view.snapshot.policy { FilingVintagePolicy::LatestAsKnownAt(at) => *at, _ => view.snapshot.cut.at() };
    for (key, explanation) in explanations {
        explanation.validate()?;
        if explanation.admission.sequence > view.snapshot.cut.sequence()
            || !explanation.admission.available_to_decider.available_by(at)
        { return Err(CrossScheduleError::AvailabilityLookahead); }
        let case = view.cases.get(&key.case).ok_or(CrossScheduleError::SourceMismatch)?;
        let class = match &key.comparison {
            FuelComparison::StationFuel => case.station_fuel.as_ref().ok_or(CrossScheduleError::SourceMismatch)?
                .as_ref().ok().map(|value| value.class),
            FuelComparison::AnnualQuarters(id) => case.annual_quarters.get(id).ok_or(CrossScheduleError::SourceMismatch)?
                .as_ref().ok().map(|value| value.class),
        };
        // Evidence cannot repair absent operands, excuse an unsupported identity,
        // delete an ambiguous subtotal, or turn a consistent result into a finding.
        if class != Some(FuelScreenClass::IssuerDiscrepancy) { continue; }
        if explanation.comparison_fingerprint != view.comparison_fingerprint(key)? {
            return Err(CrossScheduleError::SourceMismatch);
        }
        let case = view.cases.get_mut(&key.case).ok_or(CrossScheduleError::SourceMismatch)?;
        let class = match &key.comparison {
            FuelComparison::StationFuel => &mut case.station_fuel.as_mut().ok_or(CrossScheduleError::SourceMismatch)?
                .as_mut().map_err(|error| error.clone())?.class,
            FuelComparison::AnnualQuarters(id) => &mut case.annual_quarters.get_mut(id).ok_or(CrossScheduleError::SourceMismatch)?
                .as_mut().map_err(|error| error.clone())?.class,
        };
        *class = FuelScreenClass::ExplainedDocumentary(explanation.cause);
    }
    Ok(())
}

struct Encoder(Vec<u8>);
impl Encoder {
    fn tag(&mut self, value: u8) { self.0.push(value); }
    fn unsigned(&mut self, value: u64) { self.0.extend_from_slice(&value.to_le_bytes()); }
    fn integer(&mut self, value: i64) { self.0.extend_from_slice(&value.to_le_bytes()); }
    fn bytes(&mut self, value: &[u8]) { self.unsigned(value.len() as u64); self.0.extend_from_slice(value); }
    fn text(&mut self, value: &str) { self.bytes(value.as_bytes()); }
    fn optional_text(&mut self, value: Option<&str>) { match value { None => self.tag(0), Some(value) => { self.tag(1); self.text(value); } } }
    fn digest(&mut self, value: Digest) { self.0.extend_from_slice(value.as_bytes()); }
    fn source(&mut self, value: SourceSha256) { self.0.extend_from_slice(value.as_bytes()); }
    fn ratio(&mut self, value: Rational) { self.0.extend_from_slice(&value.numerator().to_le_bytes()); self.0.extend_from_slice(&value.denominator().to_le_bytes()); }
    fn optional_ratio(&mut self, value: Option<Rational>) { match value { None => self.tag(0), Some(value) => { self.tag(1); self.ratio(value); } } }
    fn qname(&mut self, value: &FilingQName) { self.text(&value.namespace); self.text(&value.local_name); }
    fn dimension(&mut self, value: &FilingDimensionValue) { match value {
        FilingDimensionValue::Explicit(name) => { self.tag(0); self.qname(name); },
        FilingDimensionValue::Typed(value) => { self.tag(1); self.text(value); },
    } }
    fn dimensions(&mut self, values: &BTreeMap<FilingQName, FilingDimensionValue>) {
        self.unsigned(values.len() as u64); for (axis, member) in values { self.qname(axis); self.dimension(member); }
    }
    fn vintage(&mut self, value: &FilingVintage) { match value {
        FilingVintage::OriginallyFiled => self.tag(0),
        FilingVintage::Amended(n) => { self.tag(1); self.unsigned(u64::from(*n)); },
        FilingVintage::Resubmitted(n) => { self.tag(2); self.unsigned(u64::from(*n)); },
    } }
    fn citation(&mut self, value: &FuelCitation) { self.source(value.source); self.text(&value.locator); }
    fn basis(&mut self, value: &BasisRow) -> Result<(), CrossScheduleError> {
        self.text(value.id().as_str()); self.text(value.unit().symbol());
        match value.definition() {
            BasisDefinition::Energy { btu, joules_per_btu } => {
                self.tag(match btu { BtuDef::It => 0, BtuDef::F59 => 1, BtuDef::F60 => 2, BtuDef::Thermochemical => 3 });
                self.ratio(*joules_per_btu);
            },
            _ => return Err(CrossScheduleError::BasisMismatch),
        }
        self.text(value.source().reference()); self.digest(value.source().digest()); Ok(())
    }
    fn cell(&mut self, value: &FilingCell) {
        match &value.respondent { FilingRespondent::Cid(id) => { self.tag(0); self.text(id.as_str()); },
            FilingRespondent::Opid(id) => { self.tag(1); self.unsigned(u64::from(*id)); } }
        match &value.form { FilingForm::Form2 => self.tag(0), FilingForm::Form2A => self.tag(1), FilingForm::Form3Q => self.tag(2),
            FilingForm::Form6 => self.tag(3), FilingForm::Form6Q => self.tag(4), FilingForm::Cer(id) => { self.tag(5); self.text(id.as_str()); },
            FilingForm::Other(id) => { self.tag(6); self.text(id.as_str()); } }
        match value.period { FilingPeriod::Instant(at) => { self.tag(0); self.integer(at.unix_seconds()); },
            FilingPeriod::Duration(period) => { self.tag(1); self.integer(period.start().unix_seconds()); self.integer(period.end().unix_seconds()); } }
        match &value.locator {
            FilingLocator::PageLine { page, line, column } => { self.tag(0); self.text(page); self.text(line); self.optional_text(column.as_deref()); },
            FilingLocator::Xbrl { element, context, dimensions } => { self.tag(1); self.qname(element); self.text(context); self.dimensions(dimensions); },
            FilingLocator::XbrlText { element, context, dimensions, language } => { self.tag(2); self.qname(element); self.text(context); self.dimensions(dimensions); self.text(language); },
        }
    }
    fn binding(&mut self, value: &FilingQuarterBinding) {
        self.cell(&value.cell); self.text(value.extraction.parser.as_str()); self.text(value.extraction.parser_version.as_str());
        self.unsigned(value.source_sha256s.len() as u64); for source in &value.source_sha256s { self.source(*source); }
        self.optional_text(value.expected_fact.as_ref().map(|id| id.as_str()));
    }
    fn selection(&mut self, value: &FilingQuarterSource) {
        self.binding(&value.binding);
        match &value.selected {
            None => self.tag(0),
            Some(selected) => {
                self.tag(1); self.digest(selected.fact().digest()); self.digest(selected.admission_witness());
                self.unsigned(selected.material_source_sha256s().len() as u64);
                for source in selected.material_source_sha256s() { self.source(*source); }
                self.unsigned(selected.material_witnesses().len() as u64);
                for witness in selected.material_witnesses() { self.digest(*witness); }
            },
        }
    }
}
