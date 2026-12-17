//! Named synthetic definitions. Amounts are cents, ratios are exact fractions.
use super::{Error, Result, entries, rate};
use fpline_claim::ScopeId;
use fpline_money::{Rational, UsdMoney};
use std::collections::BTreeSet;

pub const DEFINITIONS: &str = include_str!("../../../registries/metrics/metrics_v1.toml");
pub const VERSION: &str = "metrics@1";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Metric {
    Ebitda,
    Adjusted,
    Dcf,
    Coverage,
    Leverage,
    Roic,
    ReturnOnRateBase,
    EarnedEquityReturn,
}
impl Metric {
    pub const ALL: [Self; 8] = [
        Self::Ebitda,
        Self::Adjusted,
        Self::Dcf,
        Self::Coverage,
        Self::Leverage,
        Self::Roic,
        Self::ReturnOnRateBase,
        Self::EarnedEquityReturn,
    ];
    pub fn id(self) -> &'static str {
        match self {
            Self::Ebitda => "EBITDA",
            Self::Adjusted => "AdjustedEBITDA",
            Self::Dcf => "DCF",
            Self::Coverage => "Coverage",
            Self::Leverage => "Leverage",
            Self::Roic => "ROIC",
            Self::ReturnOnRateBase => "ReturnOnRateBase",
            Self::EarnedEquityReturn => "EarnedEquityReturn",
        }
    }
    pub fn definition(self) -> Result<&'static str> {
        let mut result = None;
        let mut names = BTreeSet::new();
        for row in entries(DEFINITIONS) {
            let (k, v) = row?;
            if !names.insert(k) || (k == "version" && v != VERSION) {
                return Err(Error::UnnamedDefinition);
            }
            if k == self.id() {
                result = Some(v);
            }
        }
        if !names.contains("version") {
            return Err(Error::UnnamedDefinition);
        }
        result.ok_or(Error::UnnamedDefinition)
    }
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct ReturnInputs {
    pub income: UsdMoney,
    pub rate_base: UsdMoney,
    pub equity_bps: u16,
    pub debt_return: UsdMoney,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct Value {
    id: Metric,
    value: Rational,
}
impl Value {
    pub fn id(self) -> Metric {
        self.id
    }
    pub fn for_basis(self, expected: Metric) -> Result<Rational> {
        if expected != self.id {
            Err(Error::MixedBasis)
        } else {
            Ok(self.value)
        }
    }
}
fn ratio(n: Rational, d: Rational) -> Result<Rational> {
    if !d.is_positive() {
        return Err(Error::Invalid("nonpositive denominator"));
    }
    n.checked_div(d).map_err(|_| Error::Arithmetic)
}
fn named(id: Metric, version: &str, definition: &str) -> Result<()> {
    if version != VERSION || definition != id.definition()? {
        Err(Error::UnnamedDefinition)
    } else {
        Ok(())
    }
}
pub fn return_metric(
    id: Metric,
    version: &str,
    definition: &str,
    inputs: ReturnInputs,
) -> Result<Value> {
    named(id, version, definition)?;
    let base = Rational::from_integer(inputs.rate_base.minor());
    let income = Rational::from_integer(inputs.income.minor());
    let equity = rate(inputs.equity_bps)?;
    let value = match id {
        Metric::ReturnOnRateBase => ratio(income, base)?,
        Metric::EarnedEquityReturn => {
            let net = income
                .checked_sub(Rational::from_integer(inputs.debt_return.minor()))
                .map_err(|_| Error::Arithmetic)?;
            ratio(
                net,
                base.checked_mul(equity).map_err(|_| Error::Arithmetic)?,
            )?
        }
        _ => return Err(Error::MixedBasis),
    };
    Ok(Value { id, value })
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum Capex {
    Maintenance,
    Growth,
}

/// Only a qualifying project and its cited evidence can exclude capital
/// spending from maintenance. There is no caller-supplied "growth" bit.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum Project {
    IncrementalCapacity { certificate: ScopeId },
    NewService { binding_agreement: ScopeId },
    Acquisition { transaction: ScopeId },
    ExistingService { work_order: ScopeId },
}
impl Project {
    pub fn class(&self) -> Capex {
        match self {
            Self::IncrementalCapacity { .. }
            | Self::NewService { .. }
            | Self::Acquisition { .. } => Capex::Growth,
            Self::ExistingService { .. } => Capex::Maintenance,
        }
    }
}
pub const CAPEX_VERSION: &str = "capex_class@1";
pub struct Drivers {
    pub returns: ReturnInputs,
    pub operating_income: UsdMoney,
    pub depreciation_amortization: UsdMoney,
    pub adjustments: Vec<(ScopeId, UsdMoney)>,
    pub capex: Vec<(Option<Project>, UsdMoney)>,
    pub cash_interest: UsdMoney,
    pub cash_taxes: UsdMoney,
    pub preferred_distributions: UsdMoney,
    pub distributions_to_nci: UsdMoney,
    pub dcf_items: Vec<(ScopeId, UsdMoney)>,
    pub declared: UsdMoney,
    pub debt: UsdMoney,
    pub ltm_adjusted: UsdMoney,
    pub ebit: UsdMoney,
    pub tax_bps: u16,
    pub average_invested: UsdMoney,
}
/// One step in the named calculation. An index addresses the approved
/// workpaper array (adjustments, capex or dcf_items) in input order.
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum CalculationStep {
    Cash {
        input: &'static str,
        index: Option<usize>,
        operation: Operation,
        amount_cents: i128,
        subtotal_cents: i128,
    },
    Divide {
        numerator: &'static str,
        numerator_cents: Rational,
        denominator: &'static str,
        denominator_cents: i128,
    },
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum Operation {
    Add,
    Subtract,
    Exclude,
}

/// Keep the arithmetic and explanation on the same path. The scalar API
/// discards steps without allocating a second copy of the workpaper.
fn evaluate(
    id: Metric,
    version: &str,
    definition: &str,
    d: &Drivers,
    reported_dcf: Option<Rational>,
    mut record: impl FnMut(CalculationStep),
) -> Result<Value> {
    named(id, version, definition)?;
    if id == Metric::Coverage && reported_dcf.is_some() {
        // The report is against the registered DCF definition, before
        // division by distributions. Require that definition to exist.
        Metric::Dcf.definition()?;
    }
    let q = Rational::from_integer;
    let divide = |record: &mut dyn FnMut(CalculationStep), numerator, n, denominator, cents| {
        let result = ratio(n, q(cents))?;
        record(CalculationStep::Divide {
            numerator,
            numerator_cents: n,
            denominator,
            denominator_cents: cents,
        });
        Ok::<_, Error>(result)
    };
    let value = match id {
        Metric::ReturnOnRateBase | Metric::EarnedEquityReturn => {
            return return_metric(id, version, definition, d.returns);
        }
        Metric::Leverage => divide(
            &mut record,
            "debt_cents",
            q(d.debt.minor()),
            "ltm_adjusted_cents",
            d.ltm_adjusted.minor(),
        )?,
        Metric::Roic => {
            let keep = 10000u16
                .checked_sub(d.tax_bps)
                .ok_or(Error::Invalid("tax rate"))?;
            let nopat = q(d.ebit.minor())
                .checked_mul(rate(keep)?)
                .map_err(|_| Error::Arithmetic)?;
            divide(
                &mut record,
                "nopat_cents",
                nopat,
                "average_invested_cents",
                d.average_invested.minor(),
            )?
        }
        _ => {
            let mut total = 0i128;
            let mut apply = |input, index, operation, amount: UsdMoney| {
                let n = amount.minor();
                total = match operation {
                    Operation::Add => total.checked_add(n),
                    Operation::Subtract => total.checked_sub(n),
                    Operation::Exclude => Some(total),
                }
                .ok_or(Error::Arithmetic)?;
                record(CalculationStep::Cash {
                    input,
                    index,
                    operation,
                    amount_cents: n,
                    subtotal_cents: total,
                });
                Ok::<_, Error>(())
            };
            apply(
                "operating_income_cents",
                None,
                Operation::Add,
                d.operating_income,
            )?;
            apply(
                "da_cents",
                None,
                Operation::Add,
                d.depreciation_amortization,
            )?;
            if id != Metric::Ebitda {
                apply_named("adjustments", &d.adjustments, &mut apply)?;
            }
            if matches!(id, Metric::Dcf | Metric::Coverage) {
                for (i, (project, amount)) in d.capex.iter().enumerate() {
                    let class = project.as_ref().ok_or(Error::CapexClassMissing)?.class();
                    if amount.minor() < 0 {
                        return Err(Error::Invalid("negative capital spending"));
                    }
                    let operation = match class {
                        Capex::Maintenance => Operation::Subtract,
                        Capex::Growth => Operation::Exclude,
                    };
                    apply("capex", Some(i), operation, *amount)?;
                }
                for (input, amount) in [
                    ("cash_interest_cents", d.cash_interest),
                    ("cash_taxes_cents", d.cash_taxes),
                    ("preferred_cents", d.preferred_distributions),
                    ("nci_cents", d.distributions_to_nci),
                ] {
                    apply(input, None, Operation::Subtract, amount)?;
                }
                apply_named("dcf_items", &d.dcf_items, &mut apply)?;
                if reported_dcf.is_some_and(|r| r != q(total)) {
                    return Err(Error::MetricGap);
                }
            }
            if id == Metric::Coverage {
                divide(
                    &mut record,
                    "dcf_cents",
                    q(total),
                    "declared_cents",
                    d.declared.minor(),
                )?
            } else {
                q(total)
            }
        }
    };
    Ok(Value { id, value })
}

fn apply_named(
    input: &'static str,
    items: &[(ScopeId, UsdMoney)],
    apply: &mut impl FnMut(&'static str, Option<usize>, Operation, UsdMoney) -> Result<()>,
) -> Result<()> {
    let mut names = BTreeSet::new();
    for (index, (reason, amount)) in items.iter().enumerate() {
        if !names.insert(reason) {
            return Err(Error::MetricGap);
        }
        apply(input, Some(index), Operation::Add, *amount)?;
    }
    Ok(())
}

pub fn metric(
    id: Metric,
    version: &str,
    definition: &str,
    d: &Drivers,
    reported: Option<Rational>,
) -> Result<Value> {
    let value = evaluate(id, version, definition, d, None, |_| {})?;
    if reported.is_some_and(|r| r != value.value) {
        return Err(Error::MetricGap);
    }
    Ok(value)
}

/// Reconcile DCF before either publishing it or using it in coverage.
/// A missing reported amount is distinct from a reported zero.
pub fn financial_metric(
    id: Metric,
    version: &str,
    definition: &str,
    d: &Drivers,
    reported_dcf: Option<Rational>,
) -> Result<Value> {
    evaluate(id, version, definition, d, reported_dcf, |_| {})
}

/// Withhold the entire calculation on a missing classification, duplicate
/// adjustment, invalid denominator or unreconciled DCF.
pub fn financial_calculation(
    id: Metric,
    version: &str,
    definition: &str,
    d: &Drivers,
    reported_dcf: Option<Rational>,
) -> Result<(Value, Vec<CalculationStep>)> {
    let mut steps = Vec::new();
    let value = evaluate(id, version, definition, d, reported_dcf, |s| steps.push(s))?;
    Ok((value, steps))
}
