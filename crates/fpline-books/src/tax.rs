//! Exact temporary differences and rate-change workpapers. All inputs are USD cents.
use super::{Error, Result, rate, scale};
use fpline_claim::ScopeId;
use fpline_money::{Rational, UsdMoney};
use fpline_time::Month;

#[derive(Debug, Clone, Eq, PartialEq)]
pub enum Regime {
    Corporate,
    PassThroughNoAllowance,
    PassThroughWithAddendum(ScopeId),
}

pub fn cos_adit(
    at: Month,
    policies: &[(Month, Regime)],
    amount: UsdMoney,
) -> Result<Option<UsdMoney>> {
    if policies.windows(2).any(|w| w[0].0 >= w[1].0) {
        return Err(Error::Invalid("unordered policy vintages"));
    }
    let (_, p) = policies
        .iter()
        .rev()
        .find(|v| v.0 <= at)
        .ok_or(Error::Invalid("no current tax policy"))?;
    Ok((!matches!(p, Regime::PassThroughNoAllowance)).then_some(amount))
}

pub fn deferred(difference: UsdMoney, bps: u16) -> Result<UsdMoney> {
    Ok(UsdMoney::new(scale(difference.minor(), rate(bps)?)?))
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub enum Amortization {
    /// Each weight is the actual underlying reversal in cents.
    Protected(Vec<UsdMoney>),
    /// An explicit order fixes the installments in cents, including zero periods.
    Ordered {
        order: ScopeId,
        installments: Vec<UsdMoney>,
    },
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Excess {
    pub old: UsdMoney,
    pub revised: UsdMoney,
    pub liability_254: UsdMoney,
    pub installments: Vec<UsdMoney>,
}

pub fn remeasure(
    book: UsdMoney,
    tax: UsdMoney,
    old_bps: u16,
    new_bps: u16,
    policy: Amortization,
) -> Result<Excess> {
    let diff = book.checked_sub(tax).map_err(|_| Error::Arithmetic)?;
    if diff.minor() <= 0 || new_bps >= old_bps {
        return Err(Error::Invalid(
            "excess liability requires a positive difference and rate cut",
        ));
    }
    let old = deferred(diff, old_bps)?;
    let revised = deferred(diff, new_bps)?;
    let liability_254 = old.checked_sub(revised).map_err(|_| Error::Arithmetic)?;
    let (weights, denominator, protected) = match policy {
        Amortization::Protected(v) => (v, diff.minor(), true),
        Amortization::Ordered {
            order,
            installments,
        } => {
            if !order.as_str().starts_with("pol_") {
                return Err(Error::Invalid("missing settlement policy"));
            }
            (installments, liability_254.minor(), false)
        }
    };
    if weights.is_empty() || weights.len() > 1200 {
        return Err(Error::Invalid("amortization horizon"));
    }
    let mut installments = Vec::with_capacity(weights.len());
    let (mut cumulative, mut prior) = (0i128, 0i128);
    for weight in weights {
        if weight.minor() < 0 {
            return Err(Error::Invalid("negative installment"));
        }
        cumulative = cumulative
            .checked_add(weight.minor())
            .ok_or(Error::Arithmetic)?;
        if cumulative > denominator {
            return Err(Error::Invalid("amortization exceeds balance"));
        }
        // Round the cumulative entitlement and difference adjacent endpoints.
        // This carries fractional cents forward and never invents a last-period plug.
        let end = if protected {
            scale(
                liability_254.minor(),
                Rational::new(cumulative, denominator as u128).map_err(|_| Error::Arithmetic)?,
            )?
        } else {
            cumulative
        };
        installments.push(UsdMoney::new(end - prior));
        prior = end;
    }
    if cumulative != denominator || prior != liability_254.minor() {
        return Err(Error::Invalid("incomplete amortization schedule"));
    }
    Ok(Excess {
        old,
        revised,
        liability_254,
        installments,
    })
}
