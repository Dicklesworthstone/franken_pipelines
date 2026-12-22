//! A position forks exactly once per decision date. Each policy sees a
//! maintenance quote at year 2. The terminal draw is consumed only after U.
use super::*;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum Cut {
    Before,
    Effective,
}
impl Cut {
    pub const ALL: [Self; 2] = [Self::Before, Self::Effective];
    fn row(self, event: &V) -> Result<&V> {
        event
            .rows("cuts")?
            .get(match self {
                Self::Before => 0,
                Self::Effective => 1,
            })
            .ok_or(Hold::Registration)
    }
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum Rule {
    FixedDelivery,
    FullTrueUp,
}
impl Rule {
    pub fn name(self) -> &'static str {
        match self {
            Self::FixedDelivery => "fixed_delivery",
            Self::FullTrueUp => "full_true_up",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum Action {
    Upgrade,
    Retain,
}
impl Action {
    pub const ALL: [Self; 2] = [Self::Upgrade, Self::Retain];
    pub fn name(self) -> &'static str {
        match self {
            Self::Upgrade => "upgrade",
            Self::Retain => "retain",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum Policy {
    Scheduled,
    LeastCost,
}
impl Policy {
    pub const ALL: [Self; 2] = [Self::Scheduled, Self::LeastCost];
    pub fn name(self) -> &'static str {
        match self {
            Self::Scheduled => "scheduled",
            Self::LeastCost => "least_cost",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Successor {
    pub policy: Policy,
    pub digest: Digest,
    quote: Q,
}
impl Successor {
    /// The policy cannot consult a demand, salvage or later observation.
    pub fn invoice(self, installed: bool, disclosed_quote: Q) -> Result<Q> {
        require(disclosed_quote.numerator() >= 0, Hold::Feasibility)?;
        Ok(if !installed {
            Q::ZERO
        } else if self.policy == Policy::LeastCost && cmp(disclosed_quote, self.quote).is_lt() {
            disclosed_quote
        } else {
            self.quote
        })
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Shock {
    pub id: String,
    pub mass: Q,
    pub draw: Digest,
    spot: Q,
    demand: Q,
    salvage: Q,
}

/// Facts at T. Both policies take this state, including all of its duties.
/// The position digest covers corridor, product, quality, nominated volumes,
/// common cash, eligibility and the dated obligation identities.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Arm {
    pub cut: Cut,
    pub rule: Rule,
    pub anchor: String,
    pub selection: String,
    pub event: String,
    pub as_of: CivilDate,
    pub action: Action,
    pub position: Digest,
    pub receipts_dth: u32,
    pub fuel_dth: u32,
    pub inventory_dth: u32,
    pub installed: bool,
    pub committed: Q,
    pub shipper_credit: Q,
    pub clocks: ClockState,
    pub cash: CashBook,
    pub duties: Vec<String>,
    rule_digest: Digest,
}

impl Arm {
    pub fn report(&self, window: Window) -> Result<V> {
        Ok(obj([
            ("anchor", V::string(&self.anchor)),
            ("selection", V::string(&self.selection)),
            ("event", V::string(&self.event)),
            ("as_of", day(self.as_of)),
            ("rule", V::string(self.rule.name())),
            ("rule_digest", pin(self.rule_digest)),
            ("action", V::string(self.action.name())),
            ("position", pin(self.position)),
            ("receipts_dth", V::unsigned(self.receipts_dth.into())),
            ("fuel_dth", V::unsigned(self.fuel_dth.into())),
            ("inventory_dth", V::unsigned(self.inventory_dth.into())),
            ("installed", V::Bool(self.installed)),
            ("committed", value(self.committed)),
            ("shipper_credit", value(self.shipper_credit)),
            ("clocks", self.clocks.report()),
            ("booked", self.cash.reported(window)?),
            (
                "duties",
                V::Array(self.duties.iter().map(V::string).collect()),
            ),
        ]))
    }
    pub fn digest(&self, window: Window) -> Result<Digest> {
        fingerprint(&self.report(window)?)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Path {
    pub arm: Action,
    pub t: Digest,
    pub u: Digest,
    pub successor: Successor,
    pub draw: Digest,
    pub shock: String,
    pub mass: Q,
    pub cash: CashBook,
    pub state_u: V,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Comparison {
    pub rate: Q,
    pub rule: Rule,
    pub policy: Policy,
    pub upgrade: Partition,
    pub retain: Partition,
    pub owner_delta: Partition,
    pub shipper_delta: Partition,
    pub lower: Q,
    pub upper: Q,
    pub omitted_dollars: Q,
    pub share: Q,
    pub lengthen_next: bool,
}

impl Comparison {
    pub fn sign(&self) -> i8 {
        if self.lower.is_positive() {
            1
        } else if self.upper.numerator() < 0 {
            -1
        } else {
            0
        }
    }
    pub fn report(&self) -> Result<V> {
        Ok(obj([
            ("upgrade", self.upgrade.as_json()),
            ("retain", self.retain.as_json()),
            ("owner", self.owner_delta.as_json()),
            ("shipper", self.shipper_delta.as_json()),
            ("delta", value(self.owner_delta.total()?)),
            (
                "support",
                V::Array(vec![value(self.lower), value(self.upper)]),
            ),
            ("sign", V::Number(self.sign().to_string())),
            ("tail_bound", value(self.omitted_dollars)),
            ("share", value(self.share)),
            ("lengthen_next", V::Bool(self.lengthen_next)),
        ]))
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Evaluation {
    pub paths: Vec<Path>,
    pub paired: Vec<Comparison>,
}

impl Frozen {
    pub fn successor(&self, policy: Policy) -> Result<Successor> {
        let event = self.event()?;
        let spec = event
            .rows("successors")?
            .iter()
            .find(|v| v.text("id") == Ok(policy.name()))
            .ok_or(Hold::Successor)?;
        require(
            matches!(
                (policy, spec.text("rule")?),
                (Policy::Scheduled, "fixed_quote") | (Policy::LeastCost, "minimum_disclosed_quote")
            ),
            Hold::Successor,
        )?;
        let digest = fingerprint(&obj([
            ("policy", spec.clone()),
            ("rule", pin(self.rule_digest()?)),
            ("information", event.field("information")?.clone()),
            ("law", event.field("paired_law")?.clone()),
        ]))?;
        Ok(Successor {
            policy,
            digest,
            quote: spec.money("quote")?,
        })
    }
    pub fn shocks(&self) -> Result<Vec<Shock>> {
        let event = self.event()?;
        let mut seen = BTreeSet::new();
        let mut weight = Q::ZERO;
        let mut shocks = Vec::new();
        for row in event.rows("paired_law")? {
            let id = row.text("shock")?;
            let mass = row.money("mass")?;
            require(seen.insert(id) && mass.is_positive(), Hold::Position)?;
            weight = weight.checked_add(mass)?;
            // D-20 identity excludes arm, policy, order and retry count.
            let draw = fingerprint(&obj([
                ("registration", V::string(REGISTRATION)),
                ("component", event.field("id")?.clone()),
                ("event", V::string(id)),
            ]))?;
            shocks.push(Shock {
                id: id.to_owned(),
                mass,
                draw,
                spot: row.money("spot_quote")?,
                demand: row.money("demand_receipt")?,
                salvage: row.money("salvage")?,
            });
        }
        require(weight == Q::ONE, Hold::Position)?;
        Ok(shocks)
    }
    /// Apply the order under the terms effective on the decision date.
    /// Later changes in rights never reprice this order retrospectively.
    pub fn attain(&self, cut: Cut, action: Action) -> Result<Arm> {
        let event = self.event()?;
        let record = cut.row(event)?;
        let as_of = record.date("as_of")?;
        let rule = if as_of < event.date("effective")? {
            Rule::FixedDelivery
        } else {
            Rule::FullTrueUp
        };
        require(rule.name() == record.text("rule")?, Hold::Registration)?;
        let pos = event.field("position")?;
        let order = event.field(action.name())?;
        let receipts_dth = order.integer("receipts")?;
        let fuel_dth = order.integer("fuel")?;
        let inventory_dth = pos.integer("closing_dth")?;
        let inlet = u64::from(receipts_dth) + u64::from(pos.integer("opening_dth")?);
        let outlet = u64::from(fuel_dth)
            + u64::from(pos.integer("delivered_dth")?)
            + u64::from(inventory_dth);
        require(
            inlet == outlet
                && pos
                    .rows("eligible")?
                    .iter()
                    .any(|a| a.as_str() == Some(action.name())),
            Hold::Feasibility,
        )?;
        let source = fingerprint(&obj([
            ("cut", record.clone()),
            ("order", order.clone()),
            ("input", pos.clone()),
        ]))?;
        let mut cash = CashBook::default();
        let t = self.window.t;
        let base = pos
            .rows("common_cash")?
            .first()
            .ok_or(Hold::Registration)?
            .amount()?;
        let offset = event
            .field("retain")?
            .money("fuel")?
            .checked_sub(order.money("fuel")?)?
            .checked_mul(pos.money("price")?)?;
        cash.insert(Cash::owner("base-1", t, base, source))?;
        cash.insert(Cash::owner("saved_purchases", t, offset, source))?;
        cash.insert(Cash::owner(
            "incremental_expense",
            t,
            order.money("operating")?.checked_neg()?,
            source,
        ))?;
        let shipper_credit = if rule == Rule::FullTrueUp {
            pos.money("opening_shipper_credit_dth")?
                .checked_add(event.money("provisional_recovery_dth")?)?
                .checked_sub(order.money("fuel")?)?
                .checked_mul(pos.money("price")?)?
        } else {
            Q::ZERO
        };
        let duties = pos
            .rows("start_obligations")?
            .iter()
            .map(|v| v.as_str().map(str::to_owned).ok_or(Hold::Duty))
            .collect::<Result<_>>()?;
        Ok(Arm {
            cut,
            rule,
            anchor: record.text("id")?.into(),
            selection: record.text("selection")?.into(),
            event: event.text("id")?.into(),
            as_of,
            action,
            position: fingerprint(pos)?,
            receipts_dth,
            fuel_dth,
            inventory_dth,
            installed: action == Action::Upgrade,
            committed: order.money("commitment")?,
            shipper_credit,
            clocks: self.clocks(Evidence::default(), self.date_at(t)?)?,
            cash,
            duties,
            rule_digest: self.rule_digest()?,
        })
    }
    fn continue_arm(
        &self,
        arm: &Arm,
        policy: Successor,
        shock: &Shock,
        evidence: Evidence,
    ) -> Result<Path> {
        let t = arm.digest(self.window)?;
        let event = self.event()?;
        let w = self.window;
        let mut cash = arm.cash.clone();
        for (i, amount) in event
            .field("position")?
            .rows("common_cash")?
            .iter()
            .enumerate()
            .skip(w.t as usize)
        {
            let year = u32::try_from(i + 1).map_err(|_| Hold::Coverage)?;
            require(year <= w.u, Hold::Coverage)?;
            cash.insert(Cash::owner(
                format!("base-{year}"),
                year,
                amount.amount()?,
                t,
            ))?;
        }
        if arm.rule == Rule::FullTrueUp {
            let year = event.integer("settlement_year")?;
            require(w.t < year && year <= w.u, Hold::Coverage)?;
            let interest = arm
                .shipper_credit
                .checked_mul(event.money("interest_rate")?)?;
            cash.insert(Cash::refund(
                "tracker.principal",
                year,
                arm.shipper_credit,
                t,
            )?)?;
            cash.insert(Cash::refund("tracker.interest", year, interest, t)?)?;
        }
        let charge = policy.invoice(arm.installed, shock.spot)?;
        let quoted = fingerprint(&obj([
            ("attained", pin(t)),
            ("policy", pin(policy.digest)),
            ("spot", value(shock.spot)),
        ]))?;
        if arm.installed {
            let due = event.integer("commitment_year")?;
            require(w.t < due && due <= w.u, Hold::Coverage)?;
            cash.insert(Cash::owner(
                "committed",
                due,
                arm.committed.checked_neg()?,
                t,
            ))?;
            cash.insert(Cash::owner(
                "maintenance",
                due,
                charge.checked_neg()?,
                quoted,
            ))?;
        }
        // Inspection, response and vintage duties cannot be netted against
        // the other arm's matching expense. The original refund is due at U.
        let clocks = self.clocks(evidence, self.date_at(w.u)?)?;
        self.coverage(w, &clocks, evidence)?;
        self.refund(&mut cash, t)?;
        self.reconcile_refund(&cash)?;
        require(cash.payments().all(|c| c.year <= w.u), Hold::Settlement)?;
        let state_u = obj([
            ("t", pin(t)),
            ("policy", pin(policy.digest)),
            ("rule", pin(arm.rule_digest)),
            ("installed", V::Bool(arm.installed)),
            ("inventory_dth", V::unsigned(arm.inventory_dth.into())),
            ("clocks", clocks.report()),
            ("booked", cash.reported(w)?),
            ("quote", pin(quoted)),
            ("shipper_credit", value(Q::ZERO)),
            ("committed", value(Q::ZERO)),
            (
                "inspection_done",
                day(clocks.inspection_done.ok_or(Hold::Duty)?),
            ),
            (
                "response_completed",
                day(clocks.response_due.ok_or(Hold::Duty)?),
            ),
            ("vintage_closed", day(clocks.vintage_final)),
            ("reassessment_due", day(clocks.reassessment_due)),
        ]);
        let u = fingerprint(&state_u)?;
        // This draw is used at its registered date, after payments at U.
        let terminal = event.integer("terminal_year")?;
        require(terminal > w.u, Hold::Settlement)?;
        let source = fingerprint(&obj([("attained", pin(u)), ("draw", pin(shock.draw))]))?;
        cash.insert(Cash::owner("demand", terminal, shock.demand, source))?;
        if arm.installed {
            cash.insert(Cash::owner("salvage", terminal, shock.salvage, source))?;
        }
        Ok(Path {
            arm: arm.action,
            t,
            u,
            successor: policy,
            draw: shock.draw,
            shock: shock.id.clone(),
            mass: shock.mass,
            cash,
            state_u,
        })
    }
    fn contrast(
        &self,
        rule: Rule,
        policy: Policy,
        rate: Q,
        pairs: &[Path],
        bound: Q,
    ) -> Result<Comparison> {
        let mut upgrade = Partition::ZERO;
        let mut retain = Partition::ZERO;
        let mut shipper_delta = Partition::ZERO;
        let mut deltas = Vec::new();
        let mut seen = BTreeSet::new();
        let mut mass = Q::ZERO;
        for pair in pairs.chunks(2) {
            let [left, right] = pair else {
                return Err(Hold::Position);
            };
            require(
                left.arm == Action::Upgrade
                    && right.arm == Action::Retain
                    && left.draw == right.draw
                    && left.mass == right.mass
                    && seen.insert(left.draw)
                    && left.successor == right.successor
                    && left.successor.policy == policy,
                Hold::Position,
            )?;
            require(left.t != right.t && left.u != right.u, Hold::ArmState)?;
            let (a, sa) = left.cash.present(self.window, rate)?;
            let (b, sb) = right.cash.present(self.window, rate)?;
            let weight = left.mass;
            mass = mass.checked_add(weight)?;
            upgrade.accumulate(a, weight)?;
            retain.accumulate(b, weight)?;
            shipper_delta.accumulate(sa.difference(sb)?, weight)?;
            deltas.push(a.total()?.checked_sub(b.total()?)?);
        }
        require(mass == Q::ONE, Hold::Position)?;
        let owner_delta = upgrade.difference(retain)?;
        let delta = owner_delta.total()?;
        require(
            delta == upgrade.total()?.checked_sub(retain.total()?)?,
            Hold::DuplicateCash,
        )?;
        deltas.sort_by(|a, b| cmp(*a, *b));
        let lower = deltas.first().ok_or(Hold::Position)?.checked_sub(bound)?;
        let upper = deltas.last().ok_or(Hold::Position)?.checked_add(bound)?;
        require(
            !cmp(lower, delta).is_gt() && !cmp(upper, delta).is_lt(),
            Hold::Position,
        )?;
        let spec = self.comparison()?;
        let floor = spec.money("denominator_floor")?;
        let magnitude = abs(delta)?;
        let denominator = if cmp(floor, magnitude).is_gt() {
            floor
        } else {
            magnitude
        };
        let share = abs(owner_delta.residual)?.checked_div(denominator)?;
        let lengthen_next = cmp(share, spec.money("extend_above")?).is_gt();
        Ok(Comparison {
            rate,
            rule,
            policy,
            upgrade,
            retain,
            owner_delta,
            shipper_delta,
            lower,
            upper,
            share,
            omitted_dollars: bound,
            lengthen_next,
        })
    }
    /// Never accept a fabricated public arm or a common post-action state.
    /// Check it against the actual physical order, book and effective right
    /// before using any supplied fields in a continuation.
    pub fn evaluate(&self, cut: Cut, arms: [&Arm; 2], controls: &Controls) -> Result<Evaluation> {
        self.validate_controls(controls)?;
        let [upgrade, retain] = arms;
        require(
            upgrade.position == retain.position && upgrade.cut == cut && retain.cut == cut,
            Hold::Position,
        )?;
        for (arm, expected) in arms.into_iter().zip(Action::ALL) {
            let matched = self.attain(cut, expected)?;
            require(
                arm.duties == matched.duties && arm.clocks == matched.clocks,
                Hold::Duty,
            )?;
            require(arm == &matched, Hold::ArmState)?;
        }
        let mut paths = vec![];
        let mut paired = vec![];
        let shocks = self.shocks()?;
        for policy in Policy::ALL {
            let successor = self.successor(policy)?;
            let start = paths.len();
            for shock in &shocks {
                for arm in arms {
                    paths.push(self.continue_arm(arm, successor, shock, controls.evidence)?);
                }
            }
            for &rate in self.rates() {
                paired.push(self.contrast(
                    upgrade.rule,
                    policy,
                    rate,
                    &paths[start..],
                    controls.omitted_dollars,
                )?);
            }
        }
        Ok(Evaluation { paths, paired })
    }
    /// Test sign stability before the exact replay so that a failed rate or
    /// successor has its own disposition. Sign agreement alone cannot bind a
    /// row to its arm states, cash receipts, rule or tail contribution.
    pub fn check_reversal(&self, rows: &[Comparison]) -> Result<()> {
        let mut by_case = BTreeMap::new();
        for row in rows {
            require(self.rates().contains(&row.rate), Hold::Registration)?;
            let sign = row.sign();
            require(sign != 0, Hold::RateSign)?;
            require(
                by_case
                    .insert((row.policy, row.rule, fmt(row.rate)), row)
                    .is_none(),
                Hold::Successor,
            )?;
        }
        let mut first = None;
        for policy in Policy::ALL {
            for rule in [Rule::FixedDelivery, Rule::FullTrueUp] {
                let mut common = None;
                for &rate in self.rates() {
                    let sign = by_case
                        .get(&(policy, rule, fmt(rate)))
                        .ok_or(Hold::Successor)?
                        .sign();
                    require(*common.get_or_insert(sign) == sign, Hold::RateSign)?;
                }
                let sign = common.ok_or(Hold::Successor)?;
                let oriented = if rule == Rule::FixedDelivery {
                    sign
                } else {
                    -sign
                };
                require(*first.get_or_insert(oriented) == oriented, Hold::Successor)?;
            }
        }
        // Rebuild the finite population from the pinned input. Never take
        // a mean, support endpoint or share on the caller's authority.
        let controls = self.controls()?;
        for cut in Cut::ALL {
            let upgrade = self.attain(cut, Action::Upgrade)?;
            let retain = self.attain(cut, Action::Retain)?;
            let actual = self.evaluate(cut, [&upgrade, &retain], &controls)?;
            for pair in &actual.paired {
                let key = (pair.policy, pair.rule, fmt(pair.rate));
                require(by_case.remove(&key) == Some(pair), Hold::ReplayMismatch)?;
            }
        }
        require(by_case.is_empty(), Hold::Successor)
    }
}
