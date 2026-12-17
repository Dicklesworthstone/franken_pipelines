//! Exact temporary differences and rate-change workpapers. All inputs are USD cents.
use super::{Error, Result, rate, scale};
use fpline_claim::ScopeId;
use fpline_money::{Rational, UsdMoney};
use fpline_time::Month;

/// An explicit, approved assessment. Recovery is never inferred from the
/// presence of a tax schedule or a reference to an order.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum Recovery {
    Probable,
    Uncertain,
    Disallowed,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Judgment {
    pub item: ScopeId,
    pub origin_lf: fpline_claim::LegalFactId,
    pub principal: ScopeId,
    pub evidence: fpline_core::Digest,
    pub recovery: Recovery,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub enum ReleaseMethod {
    Aram,
    Ordered(ScopeId),
}

/// One vintage of a Part 201 account 254 excess-ADIT item. Its workpaper
/// owns the approval, policy, ledger vintage and original ratemaking cut.
pub struct RegItem {
    pub judgment: Judgment,
    pub origin: super::Workpaper,
    pub method: ReleaseMethod,
    pub releases: Vec<Release>,
}

impl RegItem {
    pub fn excess_adit(
        origin: &super::Workpaper,
        judgment: Judgment,
        start: Month,
        excess: &Excess,
    ) -> Result<Self> {
        origin.check_identity()?;
        if let ReleaseMethod::Ordered(order) = &excess.method
            && order != &origin.policy
        {
            return Err(Error::Invalid("settlement order does not match workpaper"));
        }
        if origin.book.part != "201"
            || !judgment.item.as_str().starts_with("rga_")
            || judgment.origin_lf.digest().as_bytes() == &[0; 32]
            || judgment.evidence.as_bytes() == &[0; 32]
            || judgment.recovery != Recovery::Probable
            || start <= origin.period
        {
            return Err(Error::Invalid("unqualified regulatory liability"));
        }
        Ok(Self {
            judgment,
            origin: origin.clone(),
            method: excess.method.clone(),
            releases: excess.roll_forward(start)?,
        })
    }
}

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
    // Two orders (or ARAM and an order) can yield identical cash flows.
    // Keep their provenance at the point the amounts are calculated.
    method: ReleaseMethod,
    pub old: UsdMoney,
    pub revised: UsdMoney,
    pub liability_254: UsdMoney,
    pub installments: Vec<UsdMoney>,
}

/// A dated movement of the original excess-ADIT liability, in credit cents.
/// A zero installment still occupies its month in the order.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Release {
    pub period: Month,
    pub opening: UsdMoney,
    pub amount: UsdMoney,
    pub closing: UsdMoney,
}

impl Excess {
    /// Reuse the rounded schedule without rounding or remeasuring it again.
    pub fn roll_forward(&self, start: Month) -> Result<Vec<Release>> {
        let mut balance = self.liability_254;
        if self.installments.is_empty()
            || self.installments.len() > 1200
            || balance.minor() <= 0
            || self
                .old
                .checked_sub(self.revised)
                .map_err(|_| Error::Arithmetic)?
                != balance
        {
            return Err(Error::Invalid("inconsistent excess liability"));
        }
        let mut rows = Vec::with_capacity(self.installments.len());
        for (i, &amount) in self.installments.iter().enumerate() {
            if amount.minor() < 0 || amount.minor() > balance.minor() {
                return Err(Error::Invalid("installment outside liability"));
            }
            let closing = balance.checked_sub(amount).map_err(|_| Error::Arithmetic)?;
            rows.push(Release {
                period: start
                    .checked_add_months(i as i64)
                    .map_err(|_| Error::Arithmetic)?,
                opening: balance,
                amount,
                closing,
            });
            balance = closing;
        }
        if balance.minor() != 0 {
            return Err(Error::Invalid("unreleased excess liability"));
        }
        Ok(rows)
    }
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
    let (weights, denominator, method) = match policy {
        Amortization::Protected(v) => (v, diff.minor(), ReleaseMethod::Aram),
        Amortization::Ordered {
            order,
            installments,
        } => {
            if !order.as_str().starts_with("pol_") {
                return Err(Error::Invalid("missing settlement policy"));
            }
            (
                installments,
                liability_254.minor(),
                ReleaseMethod::Ordered(order),
            )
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
        let end = if matches!(method, ReleaseMethod::Aram) {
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
        method,
        old,
        revised,
        liability_254,
        installments,
    })
}

#[cfg(test)]
mod release_tests {
    use super::*;

    #[test]
    fn equal_installments_do_not_make_settlement_orders_interchangeable() {
        use fpline_core::hash::hash;
        let usd = UsdMoney::new;
        let id = |s| ScopeId::parse(s).unwrap();
        let origin = crate::Workpaper {
            locator: id("wkp_order"),
            approval: id("approval_order"),
            policy: id("pol_current"),
            ledger: hash(b"ledger"),
            book: crate::books()
                .unwrap()
                .into_iter()
                .find(|b| b.id == "bk_gas")
                .unwrap(),
            period: Month::new(2024, 12).unwrap(),
            source_digest: hash(b"workpaper"),
            generation: 0,
            replaces: None,
        };
        let judgment = Judgment {
            item: id("rga_order"),
            origin_lf: fpline_claim::LegalFactId::parse(&format!("lf_{}", hash(b"order").to_hex()))
                .unwrap(),
            principal: id("controller"),
            evidence: hash(b"decision"),
            recovery: Recovery::Probable,
        };
        let ordered = |order| {
            remeasure(
                usd(100),
                usd(0),
                3500,
                2100,
                Amortization::Ordered {
                    order,
                    installments: vec![usd(7), usd(7)],
                },
            )
            .unwrap()
        };
        let start = Month::new(2025, 1).unwrap();
        let current = ordered(origin.policy.clone());
        let other = ordered(id("pol_other"));
        assert_eq!(current.installments, other.installments);
        let item = RegItem::excess_adit(&origin, judgment.clone(), start, &current).unwrap();
        assert_eq!(item.method, ReleaseMethod::Ordered(origin.policy.clone()));
        assert!(matches!(
            RegItem::excess_adit(&origin, judgment, start, &other),
            Err(Error::Invalid("settlement order does not match workpaper"))
        ));
    }

    #[test]
    fn dated_aram_conserves_the_rounded_liability_across_years() {
        let usd = UsdMoney::new;
        let start = Month::new(2024, 12).unwrap();
        let mut excess = remeasure(
            usd(10),
            usd(0),
            5000,
            0,
            Amortization::Protected(vec![usd(1), usd(2), usd(3), usd(4)]),
        )
        .unwrap();
        // Cumulative half-even entitlements are 0, 2, 3 and 5 cents.
        let rows = excess.roll_forward(start).unwrap();
        assert_eq!(
            rows.iter()
                .map(|r| (
                    r.period.to_string(),
                    r.opening.minor(),
                    r.amount.minor(),
                    r.closing.minor()
                ))
                .collect::<Vec<_>>(),
            [
                ("2024-12".into(), 5, 0, 5),
                ("2025-01".into(), 5, 2, 3),
                ("2025-02".into(), 3, 1, 2),
                ("2025-03".into(), 2, 2, 0)
            ]
        );
        assert!(excess.roll_forward(Month::new(9999, 12).unwrap()).is_err());
        for wrong in [-1, 1, 3] {
            excess.installments[3] = usd(wrong);
            assert!(excess.roll_forward(start).is_err());
        }
    }

    #[test]
    fn zero_ordered_month_is_not_a_gap_or_an_early_settlement() {
        let usd = UsdMoney::new;
        let excess = remeasure(
            usd(100),
            usd(0),
            3500,
            2100,
            Amortization::Ordered {
                order: ScopeId::parse("pol_directive").unwrap(),
                installments: vec![usd(4), usd(0), usd(10)],
            },
        )
        .unwrap();
        let rows = excess.roll_forward(Month::new(2024, 1).unwrap()).unwrap();
        assert_eq!(rows.len(), 3);
        assert_eq!(
            rows[1],
            Release {
                period: Month::new(2024, 2).unwrap(),
                opening: usd(10),
                amount: usd(0),
                closing: usd(10)
            }
        );
        assert_eq!(rows[2].closing, usd(0));
    }
}
