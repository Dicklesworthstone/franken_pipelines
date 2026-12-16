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
fn apply_named(mut total: i128, items: &[(ScopeId, UsdMoney)]) -> Result<i128> {
    let mut names = BTreeSet::new();
    for (reason, amount) in items {
        if !names.insert(reason) {
            return Err(Error::MetricGap);
        }
        total = total.checked_add(amount.minor()).ok_or(Error::Arithmetic)?;
    }
    Ok(total)
}
pub fn metric(
    id: Metric,
    version: &str,
    definition: &str,
    d: &Drivers,
    reported: Option<Rational>,
) -> Result<Value> {
    named(id, version, definition)?;
    let q = Rational::from_integer;
    let value = match id {
        Metric::ReturnOnRateBase | Metric::EarnedEquityReturn => {
            return_metric(id, version, definition, d.returns)?.value
        }
        Metric::Leverage => ratio(q(d.debt.minor()), q(d.ltm_adjusted.minor()))?,
        Metric::Roic => {
            let keep = 10000u16
                .checked_sub(d.tax_bps)
                .ok_or(Error::Invalid("tax rate"))?;
            ratio(
                q(d.ebit.minor())
                    .checked_mul(rate(keep)?)
                    .map_err(|_| Error::Arithmetic)?,
                q(d.average_invested.minor()),
            )?
        }
        _ => {
            let mut total = d
                .operating_income
                .minor()
                .checked_add(d.depreciation_amortization.minor())
                .ok_or(Error::Arithmetic)?;
            if id != Metric::Ebitda {
                total = apply_named(total, &d.adjustments)?;
            }
            if matches!(id, Metric::Dcf | Metric::Coverage) {
                for (project, amount) in &d.capex {
                    let class = project.as_ref().ok_or(Error::CapexClassMissing)?.class();
                    if amount.minor() < 0 {
                        return Err(Error::Invalid("negative capital spending"));
                    }
                    if class == Capex::Maintenance {
                        total = total.checked_sub(amount.minor()).ok_or(Error::Arithmetic)?;
                    }
                }
                for amount in [
                    d.cash_interest,
                    d.cash_taxes,
                    d.preferred_distributions,
                    d.distributions_to_nci,
                ] {
                    total = total.checked_sub(amount.minor()).ok_or(Error::Arithmetic)?;
                }
                total = apply_named(total, &d.dcf_items)?;
            }
            if id == Metric::Coverage {
                ratio(q(total), q(d.declared.minor()))?
            } else {
                q(total)
            }
        }
    };
    if reported.is_some_and(|r| r != value) {
        return Err(Error::MetricGap);
    }
    Ok(Value { id, value })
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
    named(id, version, definition)?;
    if id == Metric::Coverage && reported_dcf.is_some() {
        metric(
            Metric::Dcf,
            version,
            Metric::Dcf.definition()?,
            d,
            reported_dcf,
        )?;
    }
    metric(
        id,
        version,
        definition,
        d,
        if id == Metric::Dcf {
            reported_dcf
        } else {
            None
        },
    )
}
