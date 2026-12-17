//! Optional, approved link between a gas workpaper and a simulation docket.
use super::replay::{array, cents, digest, fields, id, text};
use super::*;
use fpline_books::tax::FuelBalances;
use fpline_books::transport::{Collection, FuelDeferral, Revenue, reconcile, value_fuel};
use fpline_claim::ScopeId;
use fpline_envelope::json;
use fpline_fa_bridge::{OutboxKey, OutboxLog};
use fpline_formats::outbox::UsdTransfer;
use fpline_ledger::ContextId;
use fpline_units::rational::{format_rational, parse_rational_str};

// The daemon issues the three simulation roles together to this principal.
// The docket independently checks ownership of every selected preparation.
pub(super) const OPERATOR: &str = "operator-local";
pub(super) type Collections = BTreeMap<ScopeId, (String, ScopeId, i128)>;

struct Cut {
    anchor: String,
    input: Digest,
}

impl Cut {
    fn read(value: &J) -> Checked<Self> {
        Ok(Self {
            anchor: text(value.get("anchor").ok_or("missing transport anchor")?)?.into(),
            input: digest(
                value
                    .get("input_digest")
                    .ok_or("missing transport digest")?,
            )?,
        })
    }

    fn check_progress(&self, node: &ServiceNode, old: &Self) -> Checked<()> {
        let before = node
            .anchor_at(&old.anchor)
            .ok_or("missing previous anchor")?;
        let after = node
            .anchor_at(&self.anchor)
            .ok_or("missing transport anchor")?;
        for ctx in [ContextId::CellMeas, ContextId::CellPost] {
            if before.contexts.get(&ctx).map_or(0, |h| h.seq)
                > after.contexts.get(&ctx).map_or(0, |h| h.seq)
            {
                return Err("transport correction regresses evidence");
            }
        }
        Ok(())
    }
}

struct Approval {
    collections: J,
    revenue: Revenue,
    refund: Option<RefundQuote>,
}

struct Price {
    detail: Map,
    debit: &'static str,
    credit: &'static str,
    cents: i128,
}

struct Valuation {
    evidence: Digest,
    prices: BTreeMap<String, Price>,
    balances: FuelBalances,
    opening: Quantities,
    closing: Quantities,
}

// Keep the exact outstanding Dth per tracker and physical boundary. A flat
// balance can end a tracker, but opposite signs cannot cancel across meters.
pub(super) type Quantities = BTreeMap<(String, String), fpline_money::Rational>;

fn quantities(
    positions: &BTreeMap<String, FuelPosition>,
    amount: impl Fn(&FuelPosition) -> fpline_money::Rational,
) -> Quantities {
    positions
        .iter()
        .filter_map(|(tracker, position)| {
            let q = amount(position);
            (q != fpline_money::Rational::ZERO)
                .then(|| ((tracker.clone(), position.boundary.clone()), q))
        })
        .collect()
}

fn fingerprint(value: &J) -> Checked<Digest> {
    Ok(hash(
        &json::encode(value).map_err(|_| "invalid fuel price evidence")?,
    ))
}

impl Valuation {
    fn parse(
        value: &J,
        system: &str,
        period: &str,
        mut positions: BTreeMap<String, FuelPosition>,
    ) -> Checked<Self> {
        let v = fields(value, &["anchor", "input_digest", "prices"])?;
        let opening = quantities(&positions, |p| p.opening);
        let closing = quantities(&positions, |p| p.closing);
        let mut prices = BTreeMap::new();
        let mut balances = FuelBalances::ZERO;
        for row in array(&v["prices"])? {
            let item = fields(row, &["document", "digest"])?;
            let doc = &item["document"];
            if digest(&item["digest"])? != fingerprint(doc)? {
                return Err("fuel index document digest mismatch");
            }
            let d = fields(
                doc,
                &[
                    "system",
                    "period",
                    "tracker",
                    "clause",
                    "true_up_root",
                    "kind",
                    "source",
                    "cents_per_dth",
                    "accounts",
                ],
            )?;
            let name = text(&d["tracker"])?;
            let position = positions
                .remove(name)
                .ok_or("unknown or repeated fuel tracker")?;
            id(&d["source"])?;
            if text(&d["system"])? != system
                || text(&d["period"])? != period
                || text(&d["kind"])? != "compressor_fuel"
                || text(&d["clause"])? != position.clause
                || digest(&d["true_up_root"])?.to_hex() != position.root
            {
                return Err("fuel index document scope mismatch");
            }
            let raw = text(&d["cents_per_dth"])?;
            let price = parse_rational_str(raw)
                .ok()
                .filter(|p| format_rational(*p) == raw)
                .ok_or("expected reduced fuel index price")?;
            let value =
                value_fuel(position.closing, price).map_err(|_| "invalid fuel valuation")?;
            let (debit, credit, cents) = match value {
                FuelDeferral::Under(n) => {
                    balances.asset = balances
                        .asset
                        .checked_add(n)
                        .map_err(|_| "fuel asset overflow")?;
                    ("182.3", "854", n.minor())
                }
                FuelDeferral::Over(n) => {
                    balances.liability = balances
                        .liability
                        .checked_add(n)
                        .map_err(|_| "fuel liability overflow")?;
                    ("854", "254", n.minor())
                }
                FuelDeferral::Zero => ("", "", 0),
            };
            let citations = array(&d["accounts"])?;
            let expected: Vec<_> = [debit, credit]
                .into_iter()
                .filter(|s| !s.is_empty())
                .map(|s| J::string(format!("18 CFR Part 201 Account {s}")))
                .collect();
            if citations != expected {
                return Err("invalid fuel account witnesses");
            }
            let detail = Map::from([
                ("document".into(), doc.clone()),
                ("document_digest".into(), item["digest"].clone()),
                ("boundary".into(), J::string(&position.boundary)),
                (
                    "opening_dth".into(),
                    J::string(format_rational(position.opening)),
                ),
                (
                    "closing_dth".into(),
                    J::string(format_rational(position.closing)),
                ),
                ("rounding".into(), J::string("half_even")),
                ("amount_cents".into(), money(cents)),
            ]);
            if prices
                .insert(
                    position.boundary,
                    Price {
                        detail,
                        debit,
                        credit,
                        cents,
                    },
                )
                .is_some()
            {
                return Err("duplicate fuel boundary");
            }
        }
        if !positions.is_empty() || prices.is_empty() {
            return Err("missing fuel index document");
        }
        Ok(Self {
            evidence: fingerprint(value)?,
            prices,
            balances,
            opening,
            closing,
        })
    }

    fn check_opening(&self, prior: Option<&Quantities>) -> Checked<()> {
        if prior.is_some_and(|q| q != &self.opening) {
            return Err("opening fuel quantities differ from prior true-ups");
        }
        Ok(())
    }
}

#[derive(Clone)]
struct Slot {
    key: String,
    active: bool,
}

pub(super) struct Binding {
    system: String,
    pin: Digest,
    cut: Option<Cut>,
    approval: Option<Approval>,
    valuation: Option<Valuation>,
    keys: BTreeMap<(&'static str, String), Slot>,
}

impl Binding {
    pub(super) fn parse(
        node: &ServiceNode,
        value: &J,
        paper: &Workpaper,
        prior: Option<&Self>,
        seen: &mut Collections,
    ) -> Checked<Self> {
        let mut names = vec!["system", "meter_plan_digest", "settlement"];
        if value.get("tracker_valuation").is_some() {
            names.push("tracker_valuation");
        }
        let r = fields(value, &names)?;
        let system = id(&r["system"])?.to_string();
        let pin = digest(&r["meter_plan_digest"])?;
        let period = paper.period.to_string();
        if paper.book.id != "bk_gas" || prior.is_some_and(|b| b.system != system || b.pin != pin) {
            return Err("transport workpaper scope mismatch");
        }
        let pricing = r.get("tracker_valuation");
        let payment = (r["settlement"] != J::Null).then_some(&r["settlement"]);
        let cut = payment.or(pricing).map(Cut::read).transpose()?;
        if let (Some(new), Some(old)) = (&cut, prior.and_then(|p| p.cut.as_ref())) {
            new.check_progress(node, old)?;
        }
        let snapshot = node
            .billing_inputs(
                &system,
                &period,
                pin,
                cut.as_ref().map(|c| c.anchor.as_str()),
                OPERATOR,
            )
            .map_err(|_| "unavailable transport cut")?;
        if cut.as_ref().is_some_and(|c| c.input != snapshot.digest) {
            return Err("transport evidence digest mismatch");
        }
        let was_priced = prior.is_some_and(|p| p.valuation.is_some());
        let valuation = if let Some(v) = pricing {
            let c = Cut::read(v)?;
            if !cut
                .as_ref()
                .is_some_and(|a| a.anchor == c.anchor && a.input == c.input)
            {
                return Err("fuel and settlement must use the same cut");
            }
            if v.get("withdraw") == Some(&J::Bool(true)) {
                fields(v, &["anchor", "input_digest", "withdraw"])?;
                // Do not presume a collection just to retire an obsolete
                // price. A valid zero instead needs a real price document.
                if !was_priced || snapshot.fuel.is_ok() {
                    return Err("fuel withdrawal requires a superseded true-up");
                }
                None
            } else {
                Some(Valuation::parse(v, &system, &period, snapshot.fuel?)?)
            }
        } else {
            if was_priced {
                return Err("cannot discard approved fuel valuation");
            }
            None
        };
        let approval = if r["settlement"] == J::Null {
            if prior.is_some_and(|p| p.approval.is_some()) {
                return Err("cannot discard approved collections");
            }
            None
        } else {
            let mut names = vec!["anchor", "input_digest", "credit_citation", "collections"];
            if r["settlement"].get("refund_provision").is_some() {
                names.push("refund_provision");
            }
            let s = fields(&r["settlement"], &names)?;
            let citation = text(&s["credit_citation"])?;
            if citation != "18 CFR Part 201 Account 489.2" {
                return Err("invalid transport account witness");
            }
            let charges = snapshot.charges.ok_or("incomplete transport billing")?;
            let mut cash = vec![];
            for row in array(&s["collections"])? {
                let item = fields(row, &["agreement", "receipt", "amount_cents"])?;
                let collection = Collection {
                    agreement: id(&item["agreement"])?,
                    receipt: id(&item["receipt"])?,
                    amount: cents(&item["amount_cents"])?,
                };
                let identity = (
                    period.clone(),
                    collection.agreement.clone(),
                    collection.amount.minor(),
                );
                if seen
                    .get(&collection.receipt)
                    .is_some_and(|v| v != &identity)
                {
                    return Err("reassigned collection receipt");
                }
                seen.insert(collection.receipt.clone(), identity);
                cash.push(collection);
            }
            let revenue =
                reconcile(&charges, &cash).map_err(|_| "transport collections do not reconcile")?;
            let refund = RefundQuote::approve(
                snapshot.refunds,
                s.get("refund_provision"),
                prior.is_some_and(|p| p.refund().is_some()),
            )?;
            Some(Approval {
                collections: s["collections"].clone(),
                revenue,
                refund,
            })
        };
        Ok(Self {
            system,
            pin,
            cut,
            valuation,
            approval,
            keys: prior.map(|p| p.keys.clone()).unwrap_or_default(),
        })
    }

    pub(super) fn active_keys(&self) -> impl Iterator<Item = String> + '_ {
        self.keys
            .values()
            .filter(|s| s.active)
            .map(|s| s.key.clone())
    }

    pub(super) fn tracker_evidence(&self) -> Option<Digest> {
        self.valuation.as_ref().map(|v| v.evidence)
    }

    pub(super) fn closing_fuel(
        &self,
        prior: Option<&Quantities>,
    ) -> Checked<(&str, Digest, FuelBalances, Quantities)> {
        let v = self
            .valuation
            .as_ref()
            .ok_or("ending rate base requires priced fuel")?;
        v.check_opening(prior)?;
        Ok((&self.system, v.evidence, v.balances, v.closing.clone()))
    }

    pub(super) fn refund(&self) -> Option<&RefundQuote> {
        self.approval.as_ref()?.refund.as_ref()
    }

    pub(super) fn append(
        &mut self,
        p: &Workpaper,
        world: &WorldId,
        log: &mut OutboxLog,
        secret: &str,
        receipts: &mut Vec<J>,
    ) -> Checked<()> {
        let Some(cut) = &self.cut else {
            return Ok(());
        };
        let mut pending = Vec::new();
        if let Some(v) = &self.valuation {
            for (boundary, price) in &v.prices {
                pending.push((
                    "close-tracker",
                    boundary.clone(),
                    price.debit,
                    price.credit,
                    price.cents,
                    price.detail.clone(),
                ));
            }
        } else {
            // An explicit withdrawal on a newer, no-longer-eligible cut.
            for ((slot, scope), prior) in &self.keys {
                if *slot == "close-tracker" && prior.active {
                    pending.push((
                        "close-tracker",
                        scope.clone(),
                        "",
                        "",
                        0,
                        Map::from([("boundary".into(), J::string(scope))]),
                    ));
                }
            }
        }
        if let Some(a) = &self.approval {
            let scope = p.book.system.to_string();
            if let Some(quote) = &a.refund {
                pending.push((
                    "close-refund",
                    scope,
                    "496",
                    "229",
                    quote.provision.total.minor(),
                    Map::from([("refund_provision".into(), quote.document.clone())]),
                ));
            } else if self
                .keys
                .get(&("close-refund", scope.clone()))
                .is_some_and(|s| s.active)
            {
                pending.push(("close-refund", scope, "", "", 0, Map::new()));
            }
            for (slot, amount) in [("rev-firm", a.revenue.firm), ("rev-usage", a.revenue.usage)] {
                pending.push((
                    slot,
                    p.book.system.to_string(),
                    "131",
                    "489.2",
                    amount.minor(),
                    Map::new(),
                ));
            }
        }
        for (slot, scope, debit, credit, cents, mut detail) in pending {
            let id = (slot, scope);
            let prior = self.keys.get(&id);
            let active = prior.filter(|s| s.active).map(|s| s.key.clone());
            if cents == 0 && active.is_none() {
                continue;
            }
            if cents == 0 && !matches!(slot, "close-tracker" | "close-refund") {
                return Err("zeroing an active revenue slot requires reversal");
            }
            // A preview may precede settlement. Each slot starts at g0.
            let generation = match prior {
                None => 0,
                Some(s) => OutboxKey::parse(&s.key)
                    .map_err(|_| "invalid previous transport key")?
                    .generation()
                    .checked_add(1)
                    .ok_or("transport generation overflow")?,
            };
            let transfer = UsdTransfer {
                key: format!(
                    "fpline1:{world}:fa.{slot}:{}:{}.{}:PM{}:g{generation}",
                    p.book.id, p.book.entity, id.1, p.period
                ),
                effective_date: p.period.end_inclusive().to_string(),
                locator: p.locator.to_string(),
                workpaper: p.source_digest,
                ledger_vintage: p.ledger,
                approval: p.approval.to_string(),
                policy: p.policy.to_string(),
                predecessor: log.head_digest().to_owned(),
                supersedes: active,
                debit: debit.into(),
                credit: credit.into(),
                debit_citation: format!("18 CFR Part 201 Account {debit}"),
                credit_citation: format!("18 CFR Part 201 Account {credit}"),
                cents,
            };
            detail.extend([
                ("input_digest".into(), J::string(cut.input.to_hex())),
                ("anchor".into(), J::string(&cut.anchor)),
                ("slot".into(), J::string(slot)),
            ]);
            let parties = if slot == "close-refund" {
                self.refund().map(|q| &q.provision.by_shipper)
            } else {
                None
            };
            let (key, receipt) = replay::append(log, secret, transfer, detail, parties)?;
            self.keys.insert(
                id,
                Slot {
                    key,
                    active: cents != 0,
                },
            );
            receipts.push(receipt);
        }
        Ok(())
    }

    pub(super) fn current(
        &self,
        node: &ServiceNode,
        session: &VerifiedSession,
        verb: &str,
        period: &str,
    ) -> Result<(TransportInputs, bool), ServiceReply> {
        for role in [
            ServiceRoleCap::MeasurementAuthority,
            ServiceRoleCap::TrackerFiler,
            ServiceRoleCap::BillingIssuer,
        ] {
            node.sessions
                .require_role(session, role)
                .map_err(|e| node.reply_auth_err(verb, &e))?;
        }
        if session.principal_id != OPERATOR {
            return Err(node.reply_refusal(
                verb,
                306,
                "RoleNotHeld",
                "Use the simulation billing operator.",
                ExitCode::Authorization,
                vec![],
            ));
        }
        if node.anchor_lags_context(ContextId::CellMeas)
            || node.anchor_lags_context(ContextId::CellPost)
        {
            return Err(node.reply_refusal(
                verb,
                542,
                "InvalidTransportEvidence",
                "Wait for a published anchor covering both measurement and billing.",
                ExitCode::Degraded,
                vec![],
            ));
        }
        let mut inputs = node
            .billing_inputs(&self.system, period, self.pin, None, OPERATOR)
            .map_err(|_| {
                node.reply_refusal(
                    verb,
                    542,
                    "InvalidTransportEvidence",
                    "Check the retained meter close, billing receipts and plan.",
                    ExitCode::Degraded,
                    vec![],
                )
            })?;
        let stale = self
            .cut
            .as_ref()
            .is_some_and(|a| a.input != inputs.digest || node.anchor_at(&a.anchor).is_none());
        if let Some(a) = &self.approval {
            if !stale {
                inputs
                    .data
                    .insert("collections".into(), a.collections.clone());
            }
        }
        if let Some(a) = &self.cut {
            inputs
                .data
                .insert("approved_anchor".into(), J::string(&a.anchor));
            inputs
                .data
                .insert("approved_input_digest".into(), J::string(a.input.to_hex()));
        }
        let fuel_state = if stale && self.valuation.is_some() {
            "stale"
        } else if let Some(v) = &self.valuation {
            inputs.data.insert(
                "tracker_valuation".into(),
                obj([
                    ("digest", J::string(v.evidence.to_hex())),
                    (
                        "prices",
                        J::Array(
                            v.prices
                                .values()
                                .map(|p| J::Object(p.detail.clone()))
                                .collect(),
                        ),
                    ),
                ]),
            );
            "approved"
        } else if inputs.fuel.is_err() {
            "ineligible"
        } else {
            "unpriced"
        };
        inputs
            .progress
            .push_str(&format!(" · fuel valuation {fuel_state}"));
        if let Err(reason) = &inputs.fuel {
            inputs.data.insert("tracker_gap".into(), J::string(*reason));
            inputs.progress.push_str(&format!(" ({reason})"));
        }
        inputs
            .data
            .insert("tracker_state".into(), J::string(fuel_state));
        let refund_state = if stale && self.refund().is_some() {
            "stale"
        } else if self.refund().is_some() {
            "approved"
        } else if inputs.refunds.is_err() {
            "ineligible"
        } else {
            "unapproved"
        };
        inputs
            .progress
            .push_str(&format!(" · refund provision {refund_state}"));
        inputs
            .data
            .insert("refund_state".into(), J::string(refund_state));
        match &inputs.refunds {
            Ok(quote) => {
                inputs
                    .data
                    .insert("refund_candidate".into(), quote.document.clone());
            }
            Err(reason) => {
                inputs.data.insert("refund_gap".into(), J::string(*reason));
                inputs.progress.push_str(&format!(" ({reason})"));
            }
        }
        inputs
            .data
            .insert("input_digest".into(), J::string(inputs.digest.to_hex()));
        inputs.data.insert(
            "settlement_state".into(),
            J::string(if stale && self.approval.is_some() {
                "stale"
            } else if self.approval.is_some() {
                "approved"
            } else {
                "unapproved"
            }),
        );
        Ok((inputs, stale))
    }

    pub(super) fn approved(&self) -> bool {
        self.approval.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fpline_money::Rational as Q;

    fn index(name: &str, root: &str, price: &str, accounts: &[&str]) -> J {
        let doc = obj([
            ("system", J::string("SYS-A")),
            ("period", J::string("2027-03")),
            ("tracker", J::string(name)),
            ("clause", J::string("trueup")),
            ("true_up_root", J::string(root)),
            ("kind", J::string("compressor_fuel")),
            ("source", J::string("idx_march")),
            ("cents_per_dth", J::string(price)),
            (
                "accounts",
                J::Array(
                    accounts
                        .iter()
                        .map(|code| J::string(format!("18 CFR Part 201 Account {code}")))
                        .collect(),
                ),
            ),
        ]);
        obj([
            ("digest", J::string(fingerprint(&doc).unwrap().to_hex())),
            ("document", doc),
        ])
    }

    #[test]
    fn subcent_fuel_carries_by_tracker_and_boundary_before_repricing() {
        let root = "a".repeat(64);
        let parse = |opening, closing| {
            let cut = obj([
                ("anchor", J::string("anc_7")),
                ("input_digest", J::string("3".repeat(64))),
                ("prices", J::Array(vec![index("trk_a", &root, "1", &[])])),
            ]);
            let position = FuelPosition {
                boundary: "sys_a".into(),
                clause: "trueup".into(),
                root: root.clone(),
                opening,
                closing,
            };
            Valuation::parse(
                &cut,
                "SYS-A",
                "2027-03",
                BTreeMap::from([("trk_a".into(), position)]),
            )
            .unwrap()
        };
        let half = Q::new(1, 2).unwrap();
        let last = parse(Q::ZERO, half);
        assert_eq!(last.balances, FuelBalances::ZERO);
        assert_eq!(last.closing.len(), 1);
        let current = parse(half, Q::ZERO);
        current.check_opening(Some(&last.closing)).unwrap();
        assert!(current.closing.is_empty());
        for bad in [
            Quantities::new(),
            Quantities::from([(("trk_b".into(), "sys_a".into()), half)]),
            Quantities::from([(("trk_a".into(), "sys_b".into()), half)]),
            Quantities::from([(("trk_a".into(), "sys_a".into()), Q::new(-1, 2).unwrap())]),
        ] {
            assert!(current.check_opening(Some(&bad)).is_err());
        }
        // An independently approved opening is allowed at the left edge.
        current.check_opening(None).unwrap();
        assert!(last.check_opening(Some(&last.closing)).is_err());
    }

    #[test]
    fn opposite_positions_keep_distinct_gross_legs_and_true_up_roots() {
        let position = |boundary: &str, root: &str, n| FuelPosition {
            boundary: boundary.into(),
            opening: Q::ZERO,
            root: root.into(),
            clause: "trueup".into(),
            closing: Q::new(n, 2).unwrap(),
        };
        let a = "1".repeat(64);
        let b = "2".repeat(64);
        let parse = |prices| {
            let cut = obj([
                ("anchor", J::string("anc_7")),
                ("input_digest", J::string("3".repeat(64))),
                ("prices", J::Array(prices)),
            ]);
            Valuation::parse(
                &cut,
                "SYS-A",
                "2027-03",
                BTreeMap::from([
                    ("trk_a".into(), position("sys_a", &a, -3)),
                    ("trk_b".into(), position("sys_b", &b, 3)),
                ]),
            )
        };
        let under = index("trk_a", &a, "5", &["182.3", "854"]);
        let over = index("trk_b", &b, "5", &["854", "254"]);
        for prices in [
            vec![under.clone(), over.clone()],
            vec![over.clone(), under.clone()],
        ] {
            let valued = parse(prices).unwrap();
            assert_eq!(valued.prices.len(), 2);
            assert_eq!(valued.balances.asset.minor(), 8);
            assert_eq!(valued.balances.liability.minor(), 8);
            assert_eq!(valued.closing.len(), 2);
            assert!(valued.check_opening(Some(&valued.closing)).is_err());
            let short = &valued.prices["sys_a"];
            let excess = &valued.prices["sys_b"];
            assert_eq!(
                (short.debit, short.credit, short.cents),
                ("182.3", "854", 8)
            );
            assert_eq!(
                (excess.debit, excess.credit, excess.cents),
                ("854", "254", 8)
            );
        }
        for bad in [
            index("trk_b", &a, "5", &["854", "254"]),
            index("trk_b", &b, "10/2", &["854", "254"]),
            index("trk_b", &b, "5", &["254", "854"]),
            index("trk_c", &b, "5", &["854", "254"]),
        ] {
            assert!(parse(vec![under.clone(), bad]).is_err());
        }
        assert!(parse(vec![over]).is_err());
    }
}
