//! Exact Page 700 cost of service, retaining the actual selected FilingFacts.
//!
//! This is the pure BD-074 producer. Source acquisition, authenticated mapping
//! admission, persistence, the product CLI and independent qualification remain
//! with their owners. Calculations and all dependent output remain screen-only.
//! No Boolean or caller-supplied gate label can turn them into an assurance.
//!
//! Inputs bind the original decision scope, anchor, vintage policy, annual
//! reporting period and exact seven-cell map. Every calculation and later view
//! rechecks the complete source restrictions, including mapping and blank-rule
//! evidence, before inspecting values or reporting a semantic error.
#![forbid(unsafe_code)]

mod canonical;
mod cohort;
mod error;
mod model;
pub mod selector;

pub use cohort::*;
pub use error::*;
pub use model::*;

use model::check_admission;
use fpline_claim::{
    ClaimError, DisclosureVenue, FilingSelection, FilingValueView, Label,
    Projected, Recipient, RecordError, Restriction, ViewContext, project_filing_calculation,
};
use fpline_money::{Ccy, Money, MoneyError};
use std::collections::{BTreeMap, BTreeSet};

/// Compute all six signed components and compare their sum to the filed total.
/// Missing inputs are never supplied by the calculator. A retained nil fact may
/// stand for an explicit blank only under its separately admitted zero rule.
pub fn cos(
    rules: &Page700Rules,
    selections: &[FilingSelection],
    sender: &Label,
    context: &ViewContext<'_>,
) -> Result<Projected<Result<CostOfService, CosError>>, ClaimError> {
    let sender = internal_taint(sender)?;
    let sources = selections.iter().collect::<Vec<_>>();
    let restrictions = rules.source_restrictions();
    project_filing_calculation(
        &rules.spec().scope.world, &sources, &restrictions, &sender, context,
        || {
            require_internal(context)?;
            calculate(rules, selections, &sender)
        },
    )
}

/// All semantic inspection takes place inside the caller's aggregate guard.
/// The cohort producer uses this same function after guarding its complete
/// declared population, including rows that later fail completeness checks.
pub(crate) fn calculate(
    rules: &Page700Rules,
    selections: &[FilingSelection],
    sender: &Label,
) -> Result<CostOfService, CosError> {
    let sender = internal_taint(sender).map_err(RecordError::from)?;
    rules.check_admission()?;
    if selections.len() > Page700Line::ALL.len() {
        return Err(CosError::Conflicted { line: None });
    }
    let spec = rules.spec();
    let mut selected = BTreeMap::new();
    let mut identities = BTreeSet::new();
    for selection in selections {
        selection.require_operational().map_err(CosError::Filing)?;
        if selection.scope() != &spec.scope {
            return Err(CosError::Incompatible("filing decision scope"));
        }
        if selection.cut() != &spec.cut {
            return Err(CosError::Incompatible("filing decision cut"));
        }
        if selection.policy() != &spec.vintage_policy {
            return Err(CosError::Incompatible("filing vintage policy"));
        }
        let fact = selection.fact();
        let cell = &fact.key().cell;
        // The year-end instant enters only through an XBRL line 7c or 8 binding, which
        // the exact binding match below requires.
        if cell.respondent != spec.respondent || cell.form != fpline_claim::FilingForm::Form6
            || (cell.period != fpline_claim::FilingPeriod::Duration(rules.period())
                && cell.period != fpline_claim::FilingPeriod::Instant(rules.period().end())) {
            return Err(CosError::Incompatible("respondent, Form 6 or annual period"));
        }
        let Some(binding) = spec.bindings.iter().find(|binding| binding.cell == fact.key().cell) else {
            return Err(CosError::SchemaDrift);
        };
        if fact.extraction() != &binding.extraction {
            return Err(CosError::SchemaDrift);
        }
        if !identities.insert(fact.id().clone()) || selected.insert(binding.line, selection).is_some() {
            return Err(CosError::Conflicted { line: Some(binding.line) });
        }
    }

    let mut missing = Vec::new();
    let mut components = BTreeMap::new();
    for line in Page700Line::ALL {
        let Some(selection) = selected.get(&line).copied() else {
            missing.push(MissingComponent { line, reason: MissingReason::Absent });
            continue;
        };
        let fact = selection.fact();
        let (amount, blank_rule) = match fact.value() {
            FilingValueView::Nil { reason } => {
                let rule = spec.blank_zero_rules.iter().find(|rule|
                    rule.line == line && &rule.nil_reason == reason);
                // A nil token is not necessarily a blank, and a rule about a
                // blank cannot reinterpret an explicit nil marker or text.
                if let Some(rule) = rule.filter(|_| fact.raw_token().trim().is_empty()) {
                    check_admission(&rule.admission, &spec.cut, &spec.vintage_policy)?;
                    (Money::new(Ccy::Usd, 0), Some(rule.clone()))
                } else {
                    missing.push(MissingComponent { line,
                        reason: MissingReason::ReportedNil { reason: reason.clone() } });
                    continue;
                }
            }
            FilingValueView::Withdrawn { reason } => {
                missing.push(MissingComponent { line,
                    reason: MissingReason::Withdrawn { reason: reason.clone() } });
                continue;
            }
            FilingValueView::Quantity { .. } | FilingValueView::ReportedQuantity { .. }
                | FilingValueView::Text(_) | FilingValueView::DateSupport(_) => return Err(CosError::UndeclaredUnit),
            value => {
                let (amount, _) = value.exact_money().map_err(CosError::Record)?;
                if amount.ccy() != Ccy::Usd { return Err(CosError::CurrencyMismatch); }
                (amount, None)
            }
        };
        components.insert(line, Page700Component { selection: selection.clone(), amount, blank_rule });
    }
    if !missing.is_empty() { return Err(CosError::Incomplete { missing }); }

    // Sign-directed accumulation permits cancellation across the entire i128
    // range. It cannot reject a representable sum merely because the canonical
    // first pair would overflow. Each operation still uses checked Money.
    let amounts = Page700Line::COMPONENTS.map(|line| components[&line].amount);
    let computed_total = signed_sum(&amounts)?;
    let filed_total = components[&Page700Line::FiledTotal].amount;
    let residual = computed_total.checked_sub(filed_total)?;
    let fingerprint = canonical::calculation(rules, &components, computed_total, residual, &sender)?;
    let ordered = Page700Line::ALL.iter().map(|line| components[line].selection.clone()).collect();
    Ok(CostOfService {
        view: CostOfServiceView { rules: rules.clone(), components, computed_total, residual, fingerprint },
        selections: ordered,
        sender,
    })
}

fn signed_sum(values: &[Money; 6]) -> Result<Money, MoneyError> {
    let mut positive = values.iter().filter(|value| value.minor() >= 0);
    let mut negative = values.iter().filter(|value| value.minor() < 0);
    let mut sum = Money::new(Ccy::Usd, 0);
    loop {
        let next = if sum.minor() >= 0 { negative.next().or_else(|| positive.next()) }
            else { positive.next().or_else(|| negative.next()) };
        let Some(next) = next else { return Ok(sum); };
        sum = sum.checked_add(*next)?;
    }
}

pub(crate) fn internal_taint(sender: &Label) -> Result<Label, ClaimError> {
    sender.join(&Label::new([Restriction::Internal])?)
}
pub(crate) fn require_internal(context: &ViewContext<'_>) -> Result<(), CosError> {
    if !matches!(context.usage.venue, DisclosureVenue::Internal(_))
        || matches!(context.viewer.recipient(), Recipient::Public) {
        return Err(CosError::InternalOnly);
    }
    Ok(())
}

impl CostOfService {
    /// A cached calculation retains its inputs, not an authorization grant.
    /// The entire source/mapping restriction set is checked again on every read.
    pub fn project(
        &self, context: &ViewContext<'_>,
    ) -> Result<Projected<Result<CostOfServiceView, CosError>>, ClaimError> {
        let selections = self.selections().iter().collect::<Vec<_>>();
        let restrictions = self.rules().source_restrictions();
        project_filing_calculation(
            &self.rules().spec().scope.world, &selections, &restrictions, self.sender(), context,
            || { require_internal(context)?; Ok(self.view().clone()) },
        )
    }
}
