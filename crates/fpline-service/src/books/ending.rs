//! Tie the named ending-basis metrics to the current gas workpaper chain.
//! The opening 282 is the first rate-cut workpaper's old liability. Later
//! periods carry it until the next approved change. No amount comes from RPC.
use super::replay::{array, cents, digest, fields, id, text};
use super::*;
use fpline_books::tax::{EndingBase, Excess, GasBalances, Regime};
use fpline_fa_bridge::parse_civil_date_strict;
use fpline_money::UsdMoney;
use fpline_time::Month;
use std::collections::BTreeSet;

const MISMATCH: &str = "513 ending rate base does not reconcile";

pub(super) struct Basis {
    source: Digest,
    policies: Vec<J>,
    previous: Option<Digest>,
    previous_generation: Option<usize>,
    opening_adit: UsdMoney,
    opening_excess: UsdMoney,
    balances: GasBalances,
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
    ) -> Checked<Self> {
        let input = fields(
            value,
            &[
                "previous_workpaper_digest",
                "tax_policies",
                "working_capital_cents",
            ],
        )?;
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
            .ending_base(paper.period, &history)
            .map_err(|_| "invalid ending rate base or tax history")?;
        Ok(Self {
            source: paper.source_digest,
            policies: rows.to_vec(),
            previous: pin,
            previous_generation,
            opening_adit,
            opening_excess,
            balances,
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

    /// Plant and reserve are checked by Capital::reconcile. Prove the two
    /// remaining balances against actual debits, credits and reversals.
    pub(super) fn reconcile(
        &self,
        fold: &ShadowFold,
        entity: &str,
        scheduled: i128,
    ) -> Checked<()> {
        for (account, opening, closing) in [
            ("282", self.opening_adit, self.balances.adit),
            ("254", self.opening_excess, self.balances.excess),
        ] {
            let debit = fold
                .balance(entity, account, "USD")
                .net_debit_minor()
                .map_err(|_| MISMATCH)?;
            if opening.minor().checked_sub(debit) != Some(closing.minor()) {
                return Err(MISMATCH);
            }
        }
        if scheduled != self.balances.excess.minor() {
            return Err(MISMATCH);
        }
        Ok(())
    }

    pub(super) fn detail(&self) -> J {
        obj([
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
        ])
    }
}
