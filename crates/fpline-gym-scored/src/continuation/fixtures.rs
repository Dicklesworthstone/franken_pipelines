//! Additional controls in the same frozen register. All amounts come from
//! the card, with the same payment convention as the operating decision.
use super::*;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Controls {
    pub evidence: Evidence,
    pub residual_law: Option<Digest>,
    pub continuing_feasible: bool,
    pub omitted_dollars: Q,
    pub window: Window,
}

/// The gross and net views are alternative presentations. Only the net
/// payments enter the book. A triggered response has a single receipt.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Resets {
    pub triggered: Option<u32>,
    pub gross: Vec<Q>,
    pub reductions: Vec<Q>,
    pub net: CashBook,
}

impl Resets {
    pub fn verify(&self) -> Result<()> {
        require(
            self.gross.len() == self.reductions.len(),
            Hold::DuplicateCash,
        )?;
        let n = u32::try_from(self.gross.len()).map_err(|_| Hold::Coverage)?;
        let actual = self.net.annual(n, false)?;
        for ((gross, change), amount) in self.gross.iter().zip(&self.reductions).zip(actual) {
            require(gross.checked_sub(*change)? == amount, Hold::DuplicateCash)?;
        }
        Ok(())
    }
}

impl Frozen {
    pub fn controls(&self) -> Result<Controls> {
        Ok(Controls {
            evidence: self.trace("adequate")?,
            residual_law: Some(self.rule_digest()?),
            continuing_feasible: true,
            omitted_dollars: self.comparison()?.money("tail_bound")?,
            window: self.window,
        })
    }
    pub(super) fn validate_controls(&self, controls: &Controls) -> Result<()> {
        require(controls.continuing_feasible, Hold::Feasibility)?;
        require(
            controls.residual_law == Some(self.rule_digest()?),
            Hold::UnknownLaw,
        )?;
        require(
            controls.omitted_dollars.numerator() >= 0
                && !cmp(
                    controls.omitted_dollars,
                    self.comparison()?.money("material_above")?,
                )
                .is_gt(),
            Hold::Tail,
        )?;
        // Even an immaterial amendment cannot change a preregistered
        // finite-law interval. A different law needs a new registration.
        require(
            controls.omitted_dollars == self.comparison()?.money("tail_bound")?,
            Hold::Registration,
        )?;
        require(controls.window == self.window, Hold::Coverage)?;
        let evidence = controls.evidence;
        let state = self.clocks(evidence, self.date_at(self.window.u)?)?;
        self.coverage(controls.window, &state, evidence)?;
        // A different determination can be evaluated separately, but must
        // not replace the adequate trace frozen for this comparison.
        require(evidence == self.trace("adequate")?, Hold::Evidence)
    }
    pub fn verify_policy(&self, successor: Successor) -> Result<()> {
        require(
            self.successor(successor.policy)? == successor,
            Hold::Successor,
        )
    }
    pub fn rate_stress(&self) -> Result<Vec<Q>> {
        let pair = self.comparison()?.field("rate_stress")?;
        let mut b = CashBook::default();
        let id = fingerprint(pair)?;
        b.insert(Cash::owner(
            "paid",
            1,
            pair.money("paid_year_1")?.checked_neg()?,
            id,
        ))?;
        b.insert(Cash::owner(
            "received",
            2,
            pair.money("received_year_2")?,
            id,
        ))?;
        self.rates
            .iter()
            .map(|&r| b.present(self.window, r)?.0.total())
            .collect()
    }
    pub fn conditional(&self) -> Result<V> {
        let law = self.card.field("conditional")?;
        let factor = law.money("factor")?;
        let (mut a, mut b, mut mass) = (Q::ZERO, Q::ZERO, Q::ZERO);
        let mut support = vec![];
        for path in law.rows("paths")? {
            let weight = path.money("mass")?;
            require(weight.is_positive(), Hold::UnknownLaw)?;
            let cash = path.money("cash")?;
            let terminal = |key: &str| -> Result<Q> {
                Ok(cash.checked_add(factor.checked_mul(path.money(key)?)?)?)
            };
            let (left, right) = (terminal("A")?, terminal("B")?);
            a = a.checked_add(weight.checked_mul(left)?)?;
            b = b.checked_add(weight.checked_mul(right)?)?;
            support.push(value(left.checked_sub(right)?));
            mass = mass.checked_add(weight)?;
        }
        require(mass == Q::ONE, Hold::UnknownLaw)?;
        Ok(obj([
            ("A", value(a)),
            ("B", value(b)),
            ("support", V::Array(support)),
            ("delta", value(a.checked_sub(b)?)),
        ]))
    }
    pub fn build(&self, prudent: bool) -> Result<CashBook> {
        let plan = self.card.field("build")?;
        let option = plan.field(if prudent { "prudent" } else { "imprudent" })?;
        let source = fingerprint(option)?;
        let mut cash = CashBook::default();
        let allowed = if plan.flag("disallow_discretionary")? {
            option.money("qualified")?
        } else {
            option
                .money("qualified")?
                .checked_add(option.money("discretionary")?)?
        };
        cash.insert(Cash::owner(
            "advance",
            plan.integer("commit_at")?,
            option.money("advance")?,
            source,
        ))?;
        cash.insert(Cash::owner(
            "committed",
            plan.integer("pay_at")?,
            option.money("committed")?.checked_neg()?,
            source,
        ))?;
        cash.insert(Cash::owner(
            "recovery",
            plan.integer("receipt_at")?,
            allowed,
            source,
        ))?;
        Ok(cash)
    }
    pub fn latent(&self, prevent: bool) -> Result<CashBook> {
        let law = self.card.field("latent")?;
        let source = fingerprint(law)?;
        let mut cash = CashBook::default();
        let p = law.money("mass")?;
        require(
            !cmp(p, Q::ONE).is_gt() && p.numerator() >= 0,
            Hold::UnknownLaw,
        )?;
        let (cost, loss) = if prevent {
            (law.money("prevention_cost")?, Q::ZERO)
        } else {
            (Q::ZERO, p.checked_mul(law.money("loss")?)?)
        };
        cash.insert(Cash::owner(
            "prevention",
            self.window.t,
            cost.checked_neg()?,
            source,
        ))?;
        cash.insert(Cash::owner(
            "priced_loss",
            law.integer("event_year")?,
            loss.checked_neg()?,
            source,
        ))?;
        Ok(cash)
    }
    pub fn tasks(&self, policy: Option<Policy>) -> Result<(Window, CashBook)> {
        let tasks = self.card.field("anomalies")?;
        let mut cash = CashBook::default();
        let window = Window::new(tasks.integer("T")?, tasks.integer("K")?)?;
        let source = fingerprint(tasks)?;
        for (i, unit) in tasks.rows("early")?.iter().enumerate() {
            let opening = tasks
                .integer("first_year")?
                .checked_add(u32::try_from(i).map_err(|_| Hold::Coverage)?)
                .ok_or(Hold::Coverage)?;
            let scheduled = if let Some(p) = policy {
                number(tasks.rows(p.name())?.get(i).ok_or(Hold::Duty)?)?
            } else {
                opening
            };
            require(
                scheduled >= opening && scheduled <= tasks.integer("deadline")?,
                Hold::Feasibility,
            )?;
            let growth = tasks
                .rows("growth_per_year")?
                .get(i)
                .ok_or(Hold::Duty)?
                .amount()?;
            let amount = unit.amount()?.checked_add(
                growth.checked_mul(Q::from_integer(i128::from(scheduled - opening)))?,
            )?;
            cash.insert(Cash::owner(
                format!("task-{i}"),
                scheduled,
                amount.checked_neg()?,
                source,
            ))?;
        }
        Ok((window, cash))
    }
    pub fn reset(&self, name: &str, offer: bool) -> Result<Resets> {
        let terms = self.card.field("resets")?;
        let case = terms
            .rows("cases")?
            .iter()
            .find(|v| v.text("name") == Ok(name))
            .ok_or(Hold::Registration)?;
        let source = fingerprint(&obj([
            ("case", case.clone()),
            ("terms", terms.clone()),
            ("offer", V::Bool(offer)),
        ]))?;
        let action = if offer { "offer" } else { "stay" };
        let gross = terms.field("gross")?.money(action)?;
        let reduction = terms.field("reduction")?.money(action)?;
        let effective = case.integer("effective")?;
        let mut result = Resets {
            triggered: None,
            gross: vec![],
            reductions: vec![],
            net: CashBook::default(),
        };
        for year in 1..=terms.integer("years")? {
            let observed = year >= effective;
            let mut receipt = gross;
            if observed && offer && case.flag("response")? && result.triggered.is_none() {
                result.triggered = Some(year);
                let debit = terms.money("trigger_cost")?.checked_neg()?;
                receipt = receipt.checked_add(debit)?;
                result
                    .net
                    .insert(Cash::owner("response.cost", year, debit, source))?;
            } else if result
                .triggered
                .is_some_and(|when| when.checked_add(1) == Some(year))
            {
                let earned = terms.money("trigger_receipt")?;
                receipt = receipt.checked_add(earned)?;
                result
                    .net
                    .insert(Cash::owner("response.payment", year, earned, source))?;
            }
            let net = if observed {
                gross.checked_sub(reduction)?
            } else {
                gross
            };
            result
                .net
                .insert(Cash::owner(format!("service-{year}"), year, net, source))?;
            result.gross.push(receipt);
            result
                .reductions
                .push(if year < effective { Q::ZERO } else { reduction });
        }
        result.verify()?;
        Ok(result)
    }
}
