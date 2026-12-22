//! Source-bound total-capital return intervals and population ranks (BD-085).
//!
//! Construction cards and concept-check receipts are explicit source-owner
//! admissions. This pure evaluator checks their bindings and current rights;
//! it does not authenticate admissions, manufacture official line maps, certify
//! BD-285, or produce staff-comparable earned-equity returns.

mod identity;
mod model;
mod population;
pub mod stability;
pub use model::*;
pub use population::*;

use fpline_claim::{
    ClaimError, DisclosureVenue, FilingAccuracyDeclaration, FilingAdmission, FilingQueryError,
    FilingFactId, FilingRespondent, FilingSelection, FilingValueView, FilingVintagePolicy, Label,
    Projected, Recipient, RecordError, Restriction, ScopeId, ViewContext, project_filing_calculation,
};
use fpline_money::Ccy;
use fpline_units::{Digest, Rational, UnitError};
use std::{collections::{BTreeMap, BTreeSet}, fmt};

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ReturnError {
    Invalid(&'static str), Duplicate(&'static str), SupportMismatch(&'static str),
    MetricBasisMismatch, AvailabilityLookahead, InternalOnly, ScreenOnly,
    Record(RecordError), Filing(FilingQueryError), Arithmetic(UnitError),
}
impl From<RecordError> for ReturnError { fn from(value: RecordError) -> Self { Self::Record(value) } }
impl From<FilingQueryError> for ReturnError { fn from(value: FilingQueryError) -> Self { Self::Filing(value) } }
impl From<UnitError> for ReturnError { fn from(value: UnitError) -> Self { Self::Arithmetic(value) } }
impl ReturnError {
    pub fn refusal_code(&self) -> Option<u16> {
        match self {
            Self::MetricBasisMismatch | Self::SupportMismatch(_) => Some(103),
            Self::AvailabilityLookahead => Some(208), Self::InternalOnly => Some(380),
            Self::Record(error) => error.refusal_code(), Self::Filing(error) => error.refusal_code(),
            _ => None,
        }
    }
}
impl fmt::Display for ReturnError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { write!(f, "return-on-rate-base screen: {self:?}") }
}
impl std::error::Error for ReturnError {}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ConstructionUnavailable {
    MissingTerm { term: ReturnTerm, position: CellPosition },
    MissingCell(ScopeId), ReportedNil(ScopeId), Withdrawn(ScopeId), UnknownAccuracy(ScopeId),
    ConceptNotQualified(ScopeId), ConceptBindingMismatch(ScopeId),
    SourceBindingMismatch(ScopeId), UndeclaredUnit(ScopeId), CurrencyMismatch(ScopeId),
    IssuerVintageMismatch, NonpositiveRateBase { usd_minor: Rational },
}
impl ConstructionUnavailable {
    pub const fn refusal_code(&self) -> Option<u16> {
        match self {
            Self::NonpositiveRateBase { .. } => None,
            Self::UndeclaredUnit(_) => Some(184), Self::CurrencyMismatch(_) => Some(182),
            Self::SourceBindingMismatch(_) | Self::ConceptBindingMismatch(_) => Some(247),
            Self::IssuerVintageMismatch => Some(103), _ => Some(270),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ComputedReturn {
    /// Exact USD minor units, possibly fractional for an explicit average base.
    pub rate_base_usd_minor: Rational,
    pub operating_income_usd_minor: Rational,
    /// Dimensionless total-capital return. No display rounding is performed.
    pub return_fraction: Rational,
    pub card_digest: Digest,
    pub filing_facts: BTreeSet<FilingFactId>,
    pub source_selections: BTreeSet<Digest>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReturnPopulationView {
    pub mapping: ReturnPopulationMapping,
    pub rows: Vec<ReturnMemberView>,
    pub medians: BTreeMap<Construction, PopulationMedian>,
    pub declared_population: usize,
    pub eligible_population: usize,
    pub excluded_population: usize,
    pub unavailable_population: usize,
    pub fingerprint: Digest,
}
impl ReturnPopulationView {
    pub const fn metric(&self) -> ReturnMetric { ReturnMetric::ReturnOnRateBase }
    pub const fn label(&self) -> &'static str { "total-capital ROR screen" }
    pub const fn status(&self) -> &'static str { "screen-only" }
    pub fn require_assured(&self) -> Result<(), ReturnError> { Err(ReturnError::ScreenOnly) }
}

#[derive(Clone)]
pub struct ReturnPopulationCalculation {
    mapping: ReturnPopulationMapping,
    inputs: Vec<ReturnMemberInputs>,
    sender: Label,
    view: ReturnPopulationView,
}
impl fmt::Debug for ReturnPopulationCalculation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ReturnPopulationCalculation").finish_non_exhaustive()
    }
}
impl ReturnPopulationCalculation {
    pub fn project(&self, context: &ViewContext<'_>)
        -> Result<Projected<Result<ReturnPopulationView, ReturnError>>, ClaimError> {
        project(&self.mapping, &self.inputs, &self.sender, context, || Ok(self.view.clone()))
    }
}

pub fn screen(mapping: &ReturnPopulationMapping, inputs: &[ReturnMemberInputs], sender: &Label,
    context: &ViewContext<'_>) -> Result<Projected<Result<ReturnPopulationCalculation, ReturnError>>, ClaimError> {
    project(mapping, inputs, sender, context, || calculate(mapping, inputs, sender))
}

fn project<T>(mapping: &ReturnPopulationMapping, inputs: &[ReturnMemberInputs], sender: &Label,
    context: &ViewContext<'_>, materialize: impl FnOnce() -> Result<T, ReturnError>)
    -> Result<Projected<Result<T, ReturnError>>, ClaimError> {
    if inputs.len() > MAX_RETURN_MEMBERS || inputs.iter().try_fold(0usize, |n, member|
        n.checked_add(member.selections.len())).is_none_or(|n| n > 4096) {
        return Ok(Projected::NotFound);
    }
    let spec = &mapping.spec;
    let declared: BTreeSet<_> = spec.admission.restrictions.rights.sources().iter()
        .map(|right| *right.source.as_bytes()).collect();
    // Declared-but-missing cells and independent concept checks still contribute
    // restrictions. An omitted operand must not remove its source permissions.
    if spec.members.iter().flat_map(|m| &m.cells).any(|cell|
        cell.source_sha256s.iter().any(|source| !declared.contains(source.as_bytes()))
        || cell.concept_receipt.as_ref().is_some_and(|receipt|
            !declared.contains(receipt.independent_check_sha256.as_bytes())))
        || spec.cards.iter().any(|card| !card.admission.restrictions.rights.sources().iter()
            .any(|right| right.source.as_bytes() == card.source_sha256.as_bytes())) {
        return Ok(Projected::NotFound);
    }
    let selections: Vec<_> = inputs.iter().flat_map(|member| member.selections.values()).collect();
    if selections.iter().any(|selected| selected.material_source_sha256s().iter().any(|source|
        !declared.contains(source.as_bytes()))) { return Ok(Projected::NotFound); }
    let additional: Vec<_> = std::iter::once(&spec.admission.restrictions)
        .chain(spec.cards.iter().map(|card| &card.admission.restrictions)).collect();
    let Ok(sender) = sender.join(&Label::new([Restriction::Internal])?) else { return Ok(Projected::NotFound); };
    project_filing_calculation(&spec.scope.world, &selections, &additional, &sender, context, || {
        if !matches!(context.usage.venue, DisclosureVenue::Internal(_))
            || matches!(context.viewer.recipient(), Recipient::Public) { return Err(ReturnError::InternalOnly); }
        materialize()
    })
}

fn check_admission(admission: &FilingAdmission, mapping: &ReturnPopulationMapping) -> Result<(), ReturnError> {
    admission.fingerprint()?;
    let at = match mapping.spec.vintage_policy {
        FilingVintagePolicy::LatestAsKnownAt(at) => at, _ => mapping.spec.cut.at(),
    };
    if at > mapping.spec.cut.at() || admission.sequence > mapping.spec.cut.sequence()
        || !admission.available_to_decider.available_by(at) { return Err(ReturnError::AvailabilityLookahead); }
    Ok(())
}

fn calculate(mapping: &ReturnPopulationMapping, inputs: &[ReturnMemberInputs], sender: &Label)
    -> Result<ReturnPopulationCalculation, ReturnError> {
    check_admission(&mapping.spec.admission, mapping)?;
    for card in &mapping.spec.cards { check_admission(&card.admission, mapping)?; }
    let mut supplied = BTreeMap::new();
    for member in inputs {
        if supplied.insert(member.respondent.clone(), member).is_some() {
            return Err(ReturnError::Duplicate("input respondent"));
        }
        let index = mapping.spec.members.binary_search_by(|row| row.respondent.cmp(&member.respondent))
            .map_err(|_| ReturnError::SupportMismatch("undeclared population member"))?;
        let declared = &mapping.spec.members[index];
        if member.selections.keys().any(|id| !declared.cells.iter().any(|binding| &binding.id == id)) {
            return Err(ReturnError::SupportMismatch("undeclared input cell"));
        }
    }
    let mut rows = Vec::with_capacity(mapping.spec.members.len());
    for member in &mapping.spec.members {
        let input = supplied.get(&member.respondent).copied();
        let mut constructions = BTreeMap::new();
        for card in &mapping.spec.cards {
            constructions.insert(card.construction, evaluate(card, member, input, mapping)?);
        }
        rows.push(population::member(member.respondent.clone(), constructions)?);
    }
    let (medians, eligible, excluded, unavailable) = population::rank(&mut rows, &mapping.spec.cards)?;
    let mut inputs = inputs.to_vec();
    inputs.sort_by(|a, b| a.respondent.cmp(&b.respondent));
    let sender = sender.join(&Label::new([Restriction::Internal]).map_err(RecordError::from)?)
        .map_err(RecordError::from)?;
    let fingerprint = identity::calculation(mapping, &inputs, &sender);
    let view = ReturnPopulationView { mapping: mapping.clone(), rows, medians,
        declared_population: mapping.spec.members.len(), eligible_population: eligible,
        excluded_population: excluded, unavailable_population: unavailable, fingerprint };
    Ok(ReturnPopulationCalculation { mapping: mapping.clone(), inputs, sender, view })
}

fn evaluate(card: &ConstructionCard, member: &ReturnMemberSpec, input: Option<&ReturnMemberInputs>,
    mapping: &ReturnPopulationMapping) -> Result<Result<ComputedReturn, ConstructionUnavailable>, ReturnError> {
    let mut used = Vec::new();
    let mut sum = |terms: &BTreeMap<ReturnTerm, Rational>, income: bool|
        -> Result<Result<Rational, ConstructionUnavailable>, ReturnError> {
        let mut total = Rational::ZERO;
        for (term, coefficient) in terms {
            let positions: &[CellPosition] = if income { &[CellPosition::Annual] }
                else if card.base_timing == BaseTiming::Ending { &[CellPosition::Closing] }
                else { &[CellPosition::Opening, CellPosition::Closing] };
            let mut amount = Rational::ZERO;
            for position in positions {
                let Some(binding) = member.cells.iter().find(|cell| &cell.term == term && cell.position == *position) else {
                    return Ok(Err(ConstructionUnavailable::MissingTerm { term: term.clone(), position: *position }));
                };
                if card.construction != Construction::C1 {
                    let Some(receipt) = &binding.concept_receipt else {
                        return Ok(Err(ConstructionUnavailable::ConceptNotQualified(binding.id.clone())));
                    };
                    if binding.source_sha256s.contains(&receipt.independent_check_sha256) {
                        return Ok(Err(ConstructionUnavailable::ConceptNotQualified(binding.id.clone())));
                    }
                    if receipt.binding_digest != binding.binding_digest() {
                        return Ok(Err(ConstructionUnavailable::ConceptBindingMismatch(binding.id.clone())));
                    }
                }
                let Some(selected) = input.and_then(|row| row.selections.get(&binding.id)) else {
                    return Ok(Err(ConstructionUnavailable::MissingCell(binding.id.clone())));
                };
                selected.require_operational()?;
                if selected.scope() != &mapping.spec.scope || selected.cut() != &mapping.spec.cut
                    || selected.policy() != &mapping.spec.vintage_policy {
                    return Err(ReturnError::SupportMismatch("filing scope, cut or vintage policy"));
                }
                if selected.fact().key().cell != binding.cell || selected.fact().extraction() != &binding.extraction
                    || selected.material_source_sha256s() != &binding.source_sha256s {
                    return Ok(Err(ConstructionUnavailable::SourceBindingMismatch(binding.id.clone())));
                }
                if let Some(first) = used.first().copied() {
                    let first: &FilingSelection = first;
                    let (a, b) = (first.fact(), selected.fact());
                    if a.filing_id() != b.filing_id() || a.filing_act() != b.filing_act()
                        || a.key().vintage != b.key().vintage || a.source_sha256() != b.source_sha256() {
                        return Ok(Err(ConstructionUnavailable::IssuerVintageMismatch));
                    }
                }
                let value = match selected.fact().value() {
                    FilingValueView::Nil { .. } => return Ok(Err(ConstructionUnavailable::ReportedNil(binding.id.clone()))),
                    FilingValueView::Withdrawn { .. } => return Ok(Err(ConstructionUnavailable::Withdrawn(binding.id.clone()))),
                    FilingValueView::ReportedMoney { amount, accuracy }
                        if accuracy.declaration() == FilingAccuracyDeclaration::Precision(0) => {
                            if amount.currency != Ccy::Usd {
                                return Ok(Err(ConstructionUnavailable::CurrencyMismatch(binding.id.clone())));
                            }
                            return Ok(Err(ConstructionUnavailable::UnknownAccuracy(binding.id.clone())));
                        },
                    value => {
                        let Ok((money, _)) = value.exact_money() else {
                            return Ok(Err(ConstructionUnavailable::UndeclaredUnit(binding.id.clone())));
                        };
                        if money.ccy() != Ccy::Usd { return Ok(Err(ConstructionUnavailable::CurrencyMismatch(binding.id.clone()))); }
                        Rational::from_integer(money.minor())
                    },
                };
                used.push(selected);
                let value = if positions.len() == 2 { value.checked_div(Rational::from_integer(2))? } else { value };
                amount = amount.checked_add(value)?;
            }
            total = total.checked_add(amount.checked_mul(*coefficient)?)?;
        }
        Ok(Ok(total))
    };
    let rate_base = match sum(&card.rate_base, false)? { Ok(value) => value, Err(reason) => return Ok(Err(reason)) };
    let income = match sum(&card.operating_income, true)? { Ok(value) => value, Err(reason) => return Ok(Err(reason)) };
    if !rate_base.is_positive() { return Ok(Err(ConstructionUnavailable::NonpositiveRateBase { usd_minor: rate_base })); }
    Ok(Ok(ComputedReturn { rate_base_usd_minor: rate_base, operating_income_usd_minor: income,
        return_fraction: income.checked_div(rate_base)?, card_digest: card.fingerprint()?,
        filing_facts: used.iter().map(|selection| selection.fact().id().clone()).collect(),
        source_selections: used.iter().map(|selection| selection.selection_digest()).collect() }))
}
