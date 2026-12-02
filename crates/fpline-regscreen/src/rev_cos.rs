//! Source-bound, internal Page 700 revenue/COS diagnostic (BD-081).
//!
//! The ratio uses the filed revenue and filed cost of service, never a component
//! reconstruction. Basis coverage requires separately mapped, same-scope filed
//! revenue determinants. A cited tariff alone supplies no revenue share. All
//! interpretations are explicit admitted handoffs, not authentication of source
//! evidence. Every calculation and cached projection rechecks current rights.
//!
//! This library slice emits typed results, not rendered prose, a movement index
//! finding, a rate-effectiveness assertion or an independently qualified screen.

mod basis;
mod identity;
mod mapping;

pub use mapping::*;

use fpline_claim::{
    ClaimError, DisclosureVenue, FilingAccuracyDeclaration, FilingQueryError, FilingSelection,
    FilingValueView, Label, LegalIntervalSelection, Projected, Recipient, RecordError, Restriction,
    ScopeId, ViewContext, project_regulatory_calculation,
};
use fpline_claim::rate_basis::{RateBasisDisposition, RateBasisKind};
use fpline_money::{Ccy, Money};
use fpline_units::{Digest, Rational, UnitError};
use std::{collections::{BTreeMap, BTreeSet}, fmt};

pub const MAX_REVENUE_BASIS_ROWS: usize = 256;
pub const MAX_REVENUE_LEGAL_SEGMENTS: usize = 4096;

/// Actual immutable selections for one mapping row. The mapping owns the
/// interpretation assigning a revenue cell and exact clauses to this movement.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RevenueBasisSelection {
    pub id: ScopeId,
    pub legal_sources: Vec<LegalIntervalSelection>,
    pub revenue: Option<FilingSelection>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RevenueCosInputs {
    pub revenue: Option<FilingSelection>,
    pub filed_cos: Option<FilingSelection>,
    pub basis: Vec<RevenueBasisSelection>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum RevenueUnavailable {
    Absent,
    ReportedNil(ScopeId),
    Withdrawn(ScopeId),
    UnknownAccuracy,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum RevenueRatio {
    Exact(Rational),
    Undecidable {
        revenue: Option<RevenueUnavailable>,
        filed_cos: Option<RevenueUnavailable>,
        zero_denominator: bool,
    },
}

/// The carrier ratio never decides whether any movement breaches an index rule.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RevenueBasisApplication {
    /// The movement still needs its own rate/ceiling/PCT inputs and evaluation.
    IndexedMovementNeedsOwnScreen,
    ExcludedFromIndexRecipe,
    Unresolved,
    Conflicted,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RevenueBasisRow {
    pub id: ScopeId,
    pub application: RevenueBasisApplication,
    pub revenue: Option<Money>,
    pub unavailable: Option<RevenueUnavailable>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RevenueCoverageUnavailable {
    RevenueUnavailable,
    NonpositiveRevenue,
    NoUsableRevenueDeterminants,
    NegativeRevenueDeterminant,
}

/// Shares are exact fractions of the actual annual filed revenue. Unknown
/// includes all unallocated revenue, including rows without usable determinants.
/// Conflicted revenue is kept separate and never counted as confirmed coverage.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RevenueCoverage {
    pub total_revenue: Money,
    pub confirmed: BTreeMap<RateBasisKind, Money>,
    pub confirmed_shares: BTreeMap<RateBasisKind, Rational>,
    pub conflicted: Money,
    pub conflicted_share: Rational,
    pub unknown: Money,
    pub unknown_share: Rational,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RevenueCosState {
    /// Complete, source-supported non-indexed revenue coverage explains why the
    /// carrier ratio supplies no index conclusion. It is not a rate finding.
    ExplainedNonIndexed,
    ReportOnly,
    Undecidable,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RevenueCosView {
    mapping: RevenueCosMapping,
    inputs: RevenueCosInputs,
    ratio: RevenueRatio,
    basis: Vec<RevenueBasisRow>,
    coverage: Result<RevenueCoverage, RevenueCoverageUnavailable>,
    state: RevenueCosState,
    fingerprint: Digest,
}
impl RevenueCosView {
    pub fn mapping(&self) -> &RevenueCosMapping { &self.mapping }
    pub fn inputs(&self) -> &RevenueCosInputs { &self.inputs }
    pub fn ratio(&self) -> &RevenueRatio { &self.ratio }
    pub fn basis(&self) -> &[RevenueBasisRow] { &self.basis }
    pub fn coverage(&self) -> &Result<RevenueCoverage, RevenueCoverageUnavailable> { &self.coverage }
    pub const fn state(&self) -> RevenueCosState { self.state }
    pub const fn fingerprint(&self) -> Digest { self.fingerprint }
    pub const fn status(&self) -> &'static str { "screen-only" }
    pub fn require_assured(&self) -> Result<(), RevenueCosError> { Err(RevenueCosError::ScreenOnly) }
}

#[derive(Clone)]
pub struct RevenueCosCalculation {
    view: RevenueCosView,
    sender: Label,
}
impl fmt::Debug for RevenueCosCalculation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RevenueCosCalculation").finish_non_exhaustive()
    }
}
impl RevenueCosCalculation {
    pub fn project(&self, context: &ViewContext<'_>)
        -> Result<Projected<Result<RevenueCosView, RevenueCosError>>, ClaimError> {
        project(&self.view.mapping, &self.view.inputs, &self.sender, context,
            || Ok(self.view.clone()))
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum RevenueCosError {
    Invalid(&'static str),
    SupportMismatch(&'static str),
    SchemaDrift,
    SourceOutsideMapping,
    CurrencyMismatch,
    UndeclaredUnit,
    RateBasisJoinMissing,
    Conflicted,
    RevenueCoverageExceedsTotal,
    AvailabilityLookahead,
    InternalOnly,
    ScreenOnly,
    Record(RecordError),
    Filing(FilingQueryError),
    Arithmetic(UnitError),
}
impl From<RecordError> for RevenueCosError { fn from(value: RecordError) -> Self { Self::Record(value) } }
impl From<FilingQueryError> for RevenueCosError { fn from(value: FilingQueryError) -> Self { Self::Filing(value) } }
impl From<UnitError> for RevenueCosError { fn from(value: UnitError) -> Self { Self::Arithmetic(value) } }
impl RevenueCosError {
    pub fn refusal_code(&self) -> Option<u16> {
        match self {
            Self::SupportMismatch(_) => Some(103), Self::SchemaDrift => Some(242),
            Self::SourceOutsideMapping => Some(247), Self::RateBasisJoinMissing => Some(272),
            Self::CurrencyMismatch => Some(182), Self::UndeclaredUnit => Some(184), Self::Conflicted => Some(207),
            Self::AvailabilityLookahead => Some(208), Self::InternalOnly => Some(380),
            Self::Record(error) => error.refusal_code(), Self::Filing(error) => error.refusal_code(),
            _ => None,
        }
    }
}
impl fmt::Display for RevenueCosError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { write!(f, "revenue/COS screen: {self:?}") }
}
impl std::error::Error for RevenueCosError {}

pub fn screen(
    mapping: &RevenueCosMapping, inputs: &RevenueCosInputs, sender: &Label, context: &ViewContext<'_>,
) -> Result<Projected<Result<RevenueCosCalculation, RevenueCosError>>, ClaimError> {
    project(mapping, inputs, sender, context, || calculate(mapping, inputs, sender))
}

fn project<T>(
    mapping: &RevenueCosMapping, inputs: &RevenueCosInputs, sender: &Label, context: &ViewContext<'_>,
    materialize: impl FnOnce() -> Result<T, RevenueCosError>,
) -> Result<Projected<Result<T, RevenueCosError>>, ClaimError> {
    if inputs.basis.len() > MAX_REVENUE_BASIS_ROWS
        || inputs.basis.iter().try_fold(0usize, |count, row| {
            row.legal_sources.iter().try_fold(count, |count, selection|
                count.checked_add(1)?.checked_add(selection.segments().len()))
        }).is_none_or(|count| count > MAX_REVENUE_LEGAL_SEGMENTS)
    {
        return Ok(Projected::NotFound);
    }
    let legal: Vec<_> = inputs.basis.iter().flat_map(|row| &row.legal_sources).collect();
    // A BLAKE3 evidence reference denotes a selected LegalFact body in this
    // profile. Require the actual source before any domain diagnostic, including
    // unresolved citations without an authority. Its complete restrictions then
    // enter the common guard below; an opaque digest alone is no permission.
    let legal_bodies = legal.iter().flat_map(|selection| selection.segments())
        .map(|segment| segment.view().id().digest()).collect();
    if !mapping.declared_sources_have_rights(&legal_bodies) { return Ok(Projected::NotFound); }
    let filings: Vec<_> = inputs.revenue.iter().chain(inputs.filed_cos.iter())
        .chain(inputs.basis.iter().filter_map(|row| row.revenue.as_ref())).collect();
    let Ok(sender) = sender.join(&Label::new([Restriction::Internal])?) else { return Ok(Projected::NotFound); };
    project_regulatory_calculation(
        &mapping.spec().scope.world, &legal, &filings, &[&mapping.spec().admission.restrictions],
        &sender, context, || {
            if !matches!(context.usage.venue, DisclosureVenue::Internal(_))
                || matches!(context.viewer.recipient(), Recipient::Public) {
                return Err(RevenueCosError::InternalOnly);
            }
            materialize()
        },
    )
}

fn calculate(mapping: &RevenueCosMapping, inputs: &RevenueCosInputs, sender: &Label)
    -> Result<RevenueCosCalculation, RevenueCosError> {
    mapping.check_admission()?;
    let spec = mapping.spec();
    if spec.basis.is_empty() { return Err(RevenueCosError::RateBasisJoinMissing); }
    let (revenue, revenue_missing) = read_money(inputs.revenue.as_ref(), &spec.revenue, mapping)?;
    let (filed_cos, cos_missing) = read_money(inputs.filed_cos.as_ref(), &spec.filed_cos, mapping)?;
    if let (Some(revenue), Some(cos)) = (&inputs.revenue, &inputs.filed_cos) {
        require_same_vintage(revenue, cos)?;
    }
    let ratio = match (revenue, filed_cos) {
        (Some(revenue), Some(cos)) if cos.minor() != 0 => RevenueRatio::Exact(
            Rational::from_integer(revenue.minor()).checked_div(Rational::from_integer(cos.minor()))?),
        _ => RevenueRatio::Undecidable { revenue: revenue_missing, filed_cos: cos_missing,
            zero_denominator: filed_cos.is_some_and(|cos| cos.minor() == 0) },
    };
    let mut selected = BTreeMap::new();
    for row in &inputs.basis {
        if selected.insert(row.id.clone(), row).is_some() { return Err(RevenueCosError::Conflicted); }
        if spec.basis.binary_search_by(|binding| binding.id.cmp(&row.id)).is_err() {
            return Err(RevenueCosError::SupportMismatch("unmapped basis row"));
        }
    }
    let mut rows = Vec::with_capacity(spec.basis.len());
    let mut used = BTreeSet::new();
    for binding in &spec.basis {
        let input = selected.get(&binding.id).ok_or(RevenueCosError::RateBasisJoinMissing)?;
        basis::validate(binding, &input.legal_sources, mapping)?;
        let application = match binding.handoff.disposition() {
            RateBasisDisposition::Supported(RateBasisKind::Index) => RevenueBasisApplication::IndexedMovementNeedsOwnScreen,
            RateBasisDisposition::Supported(_) => RevenueBasisApplication::ExcludedFromIndexRecipe,
            RateBasisDisposition::Unresolved { .. } => RevenueBasisApplication::Unresolved,
            RateBasisDisposition::Conflicted { .. } => RevenueBasisApplication::Conflicted,
        };
        let (amount, unavailable) = match (&binding.revenue, &input.revenue) {
            (None, None) => (None, Some(RevenueUnavailable::Absent)),
            (None, Some(_)) => return Err(RevenueCosError::SupportMismatch("unmapped revenue determinant")),
            (Some(binding), selected) => {
                let result = read_money(selected.as_ref(), binding, mapping)?;
                if let Some(selected) = selected {
                    if !used.insert(selected.fact().id().clone()) {
                        return Err(RevenueCosError::Conflicted);
                    }
                    if let Some(total) = &inputs.revenue { require_same_vintage(total, selected)?; }
                }
                result
            },
        };
        rows.push(RevenueBasisRow { id: binding.id.clone(), application, revenue: amount, unavailable });
    }
    let coverage = coverage(revenue, &rows, mapping)?;
    let state = match &ratio {
        RevenueRatio::Undecidable { .. } => RevenueCosState::Undecidable,
        RevenueRatio::Exact(_) => match &coverage {
            Ok(coverage) if filed_cos.is_some_and(|cos| cos.minor() > 0)
                && coverage.unknown.minor() == 0 && coverage.conflicted.minor() == 0
                && coverage.confirmed.get(&RateBasisKind::Index).is_none_or(|amount| amount.minor() == 0) => RevenueCosState::ExplainedNonIndexed,
            _ => RevenueCosState::ReportOnly,
        },
    };
    let sender = sender.join(&Label::new([Restriction::Internal]).map_err(RecordError::from)?)
        .map_err(RecordError::from)?;
    let mut inputs = inputs.clone();
    inputs.basis.sort_by(|left, right| left.id.cmp(&right.id));
    for row in &mut inputs.basis { row.legal_sources.sort_by_key(LegalIntervalSelection::fingerprint); }
    let fingerprint = identity::calculation(mapping, &inputs, &sender);
    Ok(RevenueCosCalculation { view: RevenueCosView {
        mapping: mapping.clone(), inputs, ratio, basis: rows, coverage, state, fingerprint,
    }, sender })
}

fn read_money(selected: Option<&FilingSelection>, binding: &RevenueFilingBinding, mapping: &RevenueCosMapping)
    -> Result<(Option<Money>, Option<RevenueUnavailable>), RevenueCosError> {
    let Some(selected) = selected else { return Ok((None, Some(RevenueUnavailable::Absent))); };
    selected.require_operational()?;
    let spec = mapping.spec();
    if selected.scope() != &spec.scope || selected.cut() != &spec.cut || selected.policy() != &spec.vintage_policy {
        return Err(RevenueCosError::SupportMismatch("filing scope, cut or vintage policy"));
    }
    if selected.fact().key().cell != binding.cell || selected.fact().extraction() != &binding.extraction {
        return Err(RevenueCosError::SchemaDrift);
    }
    if !selected.material_source_sha256s().is_subset(&binding.source_sha256s) {
        return Err(RevenueCosError::SourceOutsideMapping);
    }
    let missing = match selected.fact().value() {
        FilingValueView::Nil { reason } => Some(RevenueUnavailable::ReportedNil(reason.clone())),
        FilingValueView::Withdrawn { reason } => Some(RevenueUnavailable::Withdrawn(reason.clone())),
        FilingValueView::ReportedMoney { amount, accuracy }
            if accuracy.declaration() == FilingAccuracyDeclaration::Precision(0) => {
                if amount.currency != Ccy::Usd { return Err(RevenueCosError::CurrencyMismatch); }
                Some(RevenueUnavailable::UnknownAccuracy)
            },
        FilingValueView::Quantity { .. } | FilingValueView::ReportedQuantity { .. }
            | FilingValueView::DateSupport(_) | FilingValueView::Text(_) => return Err(RevenueCosError::UndeclaredUnit),
        value => {
            let (amount, _) = value.exact_money()?;
            if amount.ccy() != Ccy::Usd { return Err(RevenueCosError::CurrencyMismatch); }
            return Ok((Some(amount), None));
        },
    };
    Ok((None, missing))
}

fn require_same_vintage(left: &FilingSelection, right: &FilingSelection) -> Result<(), RevenueCosError> {
    let (left, right) = (left.fact(), right.fact());
    if left.filing_id() != right.filing_id() || left.filing_act() != right.filing_act()
        || left.key().vintage != right.key().vintage || left.source_sha256() != right.source_sha256() {
        return Err(RevenueCosError::SupportMismatch("filed revenue/COS issuer vintage"));
    }
    Ok(())
}

fn coverage(total: Option<Money>, rows: &[RevenueBasisRow], mapping: &RevenueCosMapping)
    -> Result<Result<RevenueCoverage, RevenueCoverageUnavailable>, RevenueCosError> {
    let Some(total) = total else { return Ok(Err(RevenueCoverageUnavailable::RevenueUnavailable)); };
    if total.minor() <= 0 { return Ok(Err(RevenueCoverageUnavailable::NonpositiveRevenue)); }
    if rows.iter().all(|row| row.revenue.is_none()) {
        return Ok(Err(RevenueCoverageUnavailable::NoUsableRevenueDeterminants));
    }
    if rows.iter().any(|row| row.revenue.is_some_and(|revenue| revenue.minor() < 0)) {
        return Ok(Err(RevenueCoverageUnavailable::NegativeRevenueDeterminant));
    }
    let mut allocated = 0i128;
    let mut confirmed = BTreeMap::<RateBasisKind, Money>::new();
    let mut conflicted = 0i128;
    for (row, binding) in rows.iter().zip(&mapping.spec().basis) {
        let Some(amount) = row.revenue else { continue; };
        // Nonnegative amounts make checking against the remaining total safe
        // across the full i128 domain without an overflowing intermediate sum.
        if amount.minor() > total.minor() - allocated { return Err(RevenueCosError::RevenueCoverageExceedsTotal); }
        allocated += amount.minor();
        match binding.handoff.disposition() {
            RateBasisDisposition::Supported(kind) => {
                let previous = confirmed.get(kind).map_or(0, |money| money.minor());
                confirmed.insert(*kind, Money::new(Ccy::Usd, previous + amount.minor()));
            },
            RateBasisDisposition::Conflicted { .. } => conflicted += amount.minor(),
            RateBasisDisposition::Unresolved { .. } => {},
        }
    }
    let confirmed_total = confirmed.values().map(|money| money.minor()).sum::<i128>();
    let unknown = total.minor() - confirmed_total - conflicted;
    let share = |minor| Rational::new(minor, total.minor() as u128);
    let confirmed_shares = confirmed.iter().map(|(kind, money)| Ok((*kind, share(money.minor())?)))
        .collect::<Result<BTreeMap<_, _>, UnitError>>()?;
    Ok(Ok(RevenueCoverage { total_revenue: total, confirmed, confirmed_shares,
        conflicted: Money::new(Ccy::Usd, conflicted), conflicted_share: share(conflicted)?,
        unknown: Money::new(Ccy::Usd, unknown), unknown_share: share(unknown)?,
    }))
}
