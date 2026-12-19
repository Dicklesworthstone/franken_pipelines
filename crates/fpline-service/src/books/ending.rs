//! Tie the named ending-basis metrics to the current gas workpaper chain.
//! The opening 282 is the first rate-cut workpaper's old liability. Later
//! periods carry it until the next approved change. No amount comes from RPC.
use super::replay::{array, cents, digest, fields, id, text};
use super::*;
use fpline_books::tax::{EndingBase, Excess, FuelBalances, GasBalances, Regime};
use fpline_fa_bridge::parse_civil_date_strict;
use fpline_money::UsdMoney;
use fpline_time::Month;
use std::collections::BTreeSet;

const MISMATCH: &str = "513 ending rate base does not reconcile";

// Account 854 contains the station purchase invoices plus the signed
// tracker adjustment. Only the tracker balances affect ending rate base.
fn gas_expense(purchases: i128, fuel: FuelBalances) -> Checked<UsdMoney> {
    fuel.liability
        .checked_sub(fuel.asset)
        .and_then(|offset| offset.checked_add(UsdMoney::new(purchases)))
        .map_err(|_| MISMATCH)
}

struct Fuel {
    system: String,
    policy: String,
    valuation: Digest,
    balances: FuelBalances,
    closing: transport::Quantities,
}

pub(super) struct Basis {
    source: Digest,
    policies: Vec<J>,
    previous: Option<Digest>,
    previous_generation: Option<usize>,
    opening_adit: UsdMoney,
    opening_excess: UsdMoney,
    balances: GasBalances,
    fuel: Option<Fuel>,
    result: EndingBase,
}

fn policies(
    rows: &[J],
    month: Month,
    previous: Option<(&Workpaper, &Basis)>,
) -> Checked<Vec<(Month, Regime)>> {
    if rows.is_empty() || rows.len() > 240 {
        return Err("missing or oversized tax policy history");
    }
    if let Some((_, old)) = previous
        && !rows.starts_with(&old.policies)
    {
        return Err("tax policy history changed");
    }
    let mut seen = BTreeSet::new();
    let mut policies = Vec::with_capacity(rows.len());
    for (index, value) in rows.iter().enumerate() {
        let r = fields(value, &["effective", "policy", "regime", "addendum"])?;
        let policy = id(&r["policy"])?;
        if !policy.as_str().starts_with("pol_") || !seen.insert(policy) {
            return Err("invalid or reused tax policy");
        }
        let date = parse_civil_date_strict(&format!("{}-01", text(&r["effective"])?))
            .map_err(|_| "invalid tax policy date")?;
        let effective =
            Month::new(date.year(), date.month()).map_err(|_| "invalid tax policy date")?;
        if effective > month
            || previous.is_some_and(|(paper, old)| {
                index >= old.policies.len() && effective <= paper.period
            })
        {
            return Err("future or retrospective tax policy");
        }
        let regime = match (text(&r["regime"])?, &r["addendum"]) {
            ("Corporate", J::Null) => Regime::Corporate,
            ("PassThroughNoAllowance", J::Null) => Regime::PassThroughNoAllowance,
            ("PassThroughWithAddendum", v) if v != &J::Null => {
                let addendum = id(v)?;
                if !addendum.as_str().starts_with("pol_") {
                    return Err("invalid tax addendum");
                }
                Regime::PassThroughWithAddendum(addendum)
            }
            _ => return Err("tax regime and addendum disagree"),
        };
        policies.push((effective, regime));
    }
    Ok(policies)
}

impl Basis {
    pub(super) fn derive(
        value: &J,
        paper: &Workpaper,
        prior: Option<&Period>,
        capital: &capital::Capital,
        change: Option<&Excess>,
        releases: Option<&regulatory::Releases>,
        transport: Option<&transport::Binding>,
    ) -> Checked<Self> {
        let mut names = vec![
            "previous_workpaper_digest",
            "tax_policies",
            "working_capital_cents",
        ];
        if transport.is_some() {
            names.push("include_fuel_policy");
        }
        let input = fields(value, &names)?;
        let pin = match &input["previous_workpaper_digest"] {
            J::Null => None,
            value => Some(digest(value)?),
        };
        // Historical approvals can predate a restatement of the prior month.
        // Resolve their original inputs, then require the live pair below.
        let (previous_generation, previous) = match (prior, pin) {
            (None, None) => (None, None),
            (Some(p), Some(d))
                if p.current.period.checked_add_months(1).ok() == Some(paper.period) =>
            {
                let (generation, base) = p
                    .endings
                    .iter()
                    .enumerate()
                    .find(|(_, b)| b.source == d)
                    .ok_or("missing or stale ending base predecessor")?;
                (Some(generation), Some((&p.current, base)))
            }
            _ => return Err("missing or stale ending base predecessor"),
        };
        let rows = array(&input["tax_policies"])?;
        let history = policies(rows, paper.period, previous)?;
        // The true-up is an ending quantity, already inclusive of its
        // opening. Carry only the tax credit across periods. Require fresh
        // approval for the same fuel population, even for a rounded zero.
        let fuel = if let Some(link) = transport {
            let policy = id(&input["include_fuel_policy"])?;
            if !policy.as_str().starts_with("pol_") {
                return Err("invalid fuel inclusion policy");
            }
            let empty = transport::Quantities::new();
            let opening = previous.map(|(_, b)| b.fuel.as_ref().map_or(&empty, |f| &f.closing));
            let (system, valuation, balances, closing) = link.closing_fuel(opening)?;
            Some(Fuel {
                system: system.into(),
                policy: policy.to_string(),
                valuation,
                balances,
                closing,
            })
        } else {
            None
        };
        if let Some(old) = previous.and_then(|(_, b)| b.fuel.as_ref())
            && fuel.as_ref().map(|f| &f.system) != Some(&old.system)
        {
            return Err("missing or changed ending fuel system");
        }
        let (opening_adit, opening_excess) = match previous {
            Some((_, old)) => (old.balances.adit, old.balances.excess),
            None => (
                change.ok_or("missing opening ADIT workpaper")?.old,
                UsdMoney::new(0),
            ),
        };
        if change.is_some_and(|x| x.old != opening_adit) {
            return Err("remeasurement does not carry prior ADIT");
        }
        let adit = change.map_or(opening_adit, |x| x.revised);
        let excess = opening_excess
            .minor()
            .checked_add(change.map_or(0, |x| x.liability_254.minor()))
            .and_then(|n| n.checked_sub(releases.map_or(0, regulatory::Releases::released)))
            .ok_or(MISMATCH)?;
        let (gross_plant, reserve) = capital.closing_plant()?;
        let balances = GasBalances {
            gross_plant,
            reserve,
            adit,
            excess: UsdMoney::new(excess),
            working_capital: cents(&input["working_capital_cents"])?,
        };
        let result = balances
            .ending_base_with_fuel(
                paper.period,
                &history,
                fuel.as_ref().map_or(FuelBalances::ZERO, |f| f.balances),
            )
            .map_err(|_| "invalid ending rate base or tax history")?;
        Ok(Self {
            source: paper.source_digest,
            policies: rows.to_vec(),
            previous: pin,
            previous_generation,
            opening_adit,
            opening_excess,
            balances,
            fuel,
            result,
        })
    }

    pub(super) fn check_chain(rows: &[Self], prior: Option<&Period>) -> Checked<()> {
        if rows
            .windows(2)
            .any(|w| w[1].previous_generation < w[0].previous_generation)
        {
            return Err("ending base correction regresses predecessor");
        }
        if let Some(current) = rows.last()
            && current.previous != prior.map(|p| p.current.source_digest)
        {
            return Err("missing or stale ending base predecessor");
        }
        Ok(())
    }

    pub(super) fn rate_base(&self) -> UsdMoney {
        self.result.rate_base
    }

    /// Capital checks plant and reserve. The release schedule checks only
    /// tax activity in 254. Tie the entire register back to both sources,
    /// including the expense offset and any reversals of obsolete prices.
    pub(super) fn reconcile(
        &self,
        fold: &ShadowFold,
        entity: &str,
        scheduled: i128,
        purchased_gas_cents: i128,
    ) -> Checked<()> {
        let fuel = self
            .fuel
            .as_ref()
            .map_or(FuelBalances::ZERO, |f| f.balances);
        let combined = self
            .balances
            .excess
            .checked_add(fuel.liability)
            .map_err(|_| MISMATCH)?;
        for (account, expected_debit) in [
            (
                "282",
                self.opening_adit
                    .checked_sub(self.balances.adit)
                    .map_err(|_| MISMATCH)?,
            ),
            (
                "254",
                self.opening_excess
                    .checked_sub(combined)
                    .map_err(|_| MISMATCH)?,
            ),
            ("182.3", fuel.asset),
            ("854", gas_expense(purchased_gas_cents, fuel)?),
        ] {
            let debit = fold
                .balance(entity, account, "USD")
                .net_debit_minor()
                .map_err(|_| MISMATCH)?;
            if debit != expected_debit.minor() {
                return Err(MISMATCH);
            }
        }
        if scheduled != self.balances.excess.minor() {
            return Err(MISMATCH);
        }
        Ok(())
    }

    pub(super) fn detail(&self) -> J {
        let mut detail = obj([
            (
                "previous_workpaper_digest",
                self.previous.map_or(J::Null, |d| J::string(d.to_hex())),
            ),
            (
                "tax_policy",
                self.policies.last().cloned().unwrap_or(J::Null),
            ),
            (
                "gross_plant_cents",
                money(self.balances.gross_plant.minor()),
            ),
            ("reserve_cents", money(self.balances.reserve.minor())),
            ("net_plant_cents", money(self.result.net_plant.minor())),
            ("opening_adit_cents", money(self.opening_adit.minor())),
            ("closing_adit_cents", money(self.balances.adit.minor())),
            (
                "adit_deduction_cents",
                self.result
                    .allowed_adit
                    .map_or(J::Null, |v| money(v.minor())),
            ),
            ("excess_adit_cents", money(self.balances.excess.minor())),
            (
                "working_capital_cents",
                money(self.balances.working_capital.minor()),
            ),
            ("rate_base_cents", money(self.result.rate_base.minor())),
        ]);
        if let (Some(f), J::Object(out)) = (&self.fuel, &mut detail) {
            out.insert(
                "fuel".into(),
                obj([
                    ("system", J::string(&f.system)),
                    ("policy", J::string(&f.policy)),
                    ("valuation_digest", J::string(f.valuation.to_hex())),
                    ("asset_cents", money(f.balances.asset.minor())),
                    ("liability_cents", money(f.balances.liability.minor())),
                ]),
            );
        }
        detail
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn purchases_and_true_ups_share_854_only() {
        for purchases in [0, 800, 40000] {
            assert_eq!(
                gas_expense(purchases, FuelBalances::ZERO),
                Ok(UsdMoney::new(purchases))
            );
            for (liability, asset, adjustment) in [(17, 0, 17), (0, 910, -910), (17, 910, -893)] {
                let fuel = FuelBalances {
                    asset: UsdMoney::new(asset),
                    liability: UsdMoney::new(liability),
                };
                assert_eq!(
                    gas_expense(purchases, fuel),
                    Ok(UsdMoney::new(purchases + adjustment))
                );
            }
        }
        let fuel = FuelBalances {
            liability: UsdMoney::new(1),
            ..FuelBalances::ZERO
        };
        assert_eq!(gas_expense(i128::MAX, fuel), Err(MISMATCH));
    }
}
