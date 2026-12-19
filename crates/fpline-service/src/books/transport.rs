//! Optional, approved link between a gas workpaper and a simulation docket.
use super::replay::{array, cents, digest, fields, id, text};
use super::*;
use fpline_books::tax::FuelBalances;
use fpline_books::transport::{Charge, Collection, FuelDeferral, Revenue, reconcile, value_fuel};
use fpline_claim::ScopeId;
use fpline_envelope::json;
use fpline_fa_bridge::{OutboxKey, OutboxLog, Side};
use fpline_formats::outbox::UsdTransfer;
use fpline_ledger::ContextId;
use fpline_ledger::anchor::anchor_number;
use fpline_units::rational::{format_rational, parse_rational_str};
use std::fmt::Write;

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

    fn check_progress(&self, node: &ServiceNode, old: &str) -> Checked<()> {
        let before = node.anchor_at(old).ok_or("missing previous anchor")?;
        let after = node
            .anchor_at(&self.anchor)
            .ok_or("missing transport anchor")?;
        // Two publications can have the same measurement and posting heads.
        if anchor_number(old).ok_or("missing previous anchor")?
            > anchor_number(&self.anchor).ok_or("missing transport anchor")?
        {
            return Err("transport correction regresses evidence");
        }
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
    revenue: Settlement,
    refund: Option<RefundQuote>,
}

const MISMATCH: &str = "513 transportation bills, collections and shadow revenue differ";

struct Settlement {
    totals: Revenue,
    original: i128,
    agreements: Map,
    billing_input: J,
}

// These are exactly the fields hashed by billing_inputs, before the
// explanatory meter and true-up reports are added to the service reply.
fn billing_input(data: &Map) -> J {
    J::Object(
        [
            "world",
            "system",
            "production_month",
            "meter_plan_digest",
            "agreements",
            "boundaries",
            "eligible",
        ]
        .into_iter()
        .filter_map(|k| data.get(k).map(|v| (k.to_owned(), v.clone())))
        .collect(),
    )
}

impl Settlement {
    // Billing already validated the retained CAS and adoption links. Keep
    // the signed changes here, never add successive cumulative invoices.
    fn read(data: &Map, charges: &[Charge], cash: &[Collection]) -> Checked<Self> {
        let totals =
            reconcile(charges, cash).map_err(|_| "transport collections do not reconcile")?;
        let mut payments = BTreeMap::<_, Map>::new();
        for c in cash {
            payments
                .entry(&c.agreement)
                .or_default()
                .insert(c.receipt.to_string(), money(c.amount.minor()));
        }
        let mut by_id: BTreeMap<_, _> = charges
            .iter()
            .map(|c| (c.agreement.to_string(), c))
            .collect();
        let mut original = 0_i128;
        let mut agreements = Map::new();
        for row in array(data.get("agreements").ok_or(MISMATCH)?)? {
            let id = text(row.get("agreement").ok_or(MISMATCH)?)?;
            let charge = by_id.remove(id).ok_or(MISMATCH)?;
            let bills = array(row.get("bills").ok_or(MISMATCH)?)?;
            let (first, changes) = bills.split_first().ok_or(MISMATCH)?;
            let delta =
                |bill: &J| cents(bill.get("delta_cents").ok_or(MISMATCH)?).map(|n| n.minor());
            let initial = delta(first)?;
            let adjustment = changes.iter().try_fold(0_i128, |sum, bill| {
                sum.checked_add(delta(bill)?).ok_or(MISMATCH)
            })?;
            if initial.checked_add(adjustment) != Some(charge.revenue.minor()) {
                return Err(MISMATCH);
            }
            original = original.checked_add(initial).ok_or(MISMATCH)?;
            agreements.insert(
                id.into(),
                obj([
                    (
                        "original_bill",
                        first.get("reference").ok_or(MISMATCH)?.clone(),
                    ),
                    ("original_cents", money(initial)),
                    ("adjustments", J::Array(changes.to_vec())),
                    ("adjustment_cents", money(adjustment)),
                    ("firm_cents", money(charge.firm.minor())),
                    ("usage_cents", money(charge.usage.minor())),
                    ("total_cents", money(charge.revenue.minor())),
                    (
                        "collections",
                        J::Object(payments.remove(&charge.agreement).ok_or(MISMATCH)?),
                    ),
                ]),
            );
        }
        if !by_id.is_empty() || !payments.is_empty() {
            return Err(MISMATCH);
        }
        Ok(Self {
            totals,
            original,
            agreements,
            billing_input: billing_input(data),
        })
    }

    fn components(&self) -> [(&'static str, &'static str, i128); 2] {
        [
            ("rev-firm", "firm_cents", self.totals.firm.minor()),
            ("rev-usage", "usage_cents", self.totals.usage.minor()),
        ]
    }

    fn split(&self, field: &str) -> Checked<J> {
        self.agreements
            .iter()
            .map(|(id, row)| Ok((id.clone(), row.get(field).ok_or(MISMATCH)?.clone())))
            .collect::<Checked<Map>>()
            .map(J::Object)
    }

    // basis::trial has matched every reversal to its original pair of legs.
    // Match the surviving components separately. Account 131 also carries
    // capital payments, so its overall balance is not a collection total.
    fn statement(&self, fold: &ShadowFold, receipts: &[J], trial: &basis::Trial) -> Checked<J> {
        let mut keys = Map::new();
        for (slot, field, amount) in self.components() {
            let mut live = receipts.iter().filter(|r| {
                r.get("slot").and_then(J::as_str) == Some(slot)
                    && r.get("key")
                        .and_then(J::as_str)
                        .is_some_and(|k| fold.active_keys.contains(k))
            });
            if amount == 0 {
                if live.next().is_some() {
                    return Err(MISMATCH);
                }
                continue;
            }
            let receipt = live.next().ok_or(MISMATCH)?;
            let key = text(receipt.get("key").ok_or(MISMATCH)?)?;
            let mut debit = false;
            let mut credit = false;
            for line in fold.register.iter().filter(|l| !l.reversed && l.key == key) {
                if line.minor != amount || !line.dimensions.is_empty() {
                    return Err(MISMATCH);
                }
                match (line.account.as_str(), line.side) {
                    ("131", Side::Debit) if !debit => debit = true,
                    ("489.2", Side::Credit) if !credit => credit = true,
                    _ => return Err(MISMATCH),
                }
            }
            if !debit
                || !credit
                || live.next().is_some()
                || receipt.get("by_agreement_cents") != Some(&self.split(field)?)
            {
                return Err(MISMATCH);
            }
            keys.insert(slot.into(), J::string(key));
        }
        let firm = self.totals.firm.minor();
        let usage = self.totals.usage.minor();
        let total = firm.checked_add(usage).ok_or(MISMATCH)?;
        if trial.movements.get("489.2").ok_or(MISMATCH)?.minor() != -total {
            return Err(MISMATCH);
        }
        Ok(obj([
            ("original_cents", money(self.original)),
            (
                "adjustment_cents",
                money(total.checked_sub(self.original).ok_or(MISMATCH)?),
            ),
            ("firm_cents", money(firm)),
            ("usage_cents", money(usage)),
            ("total_cents", money(total)),
            ("active_keys", J::Object(keys)),
            ("by_agreement", J::Object(self.agreements.clone())),
        ]))
    }
}

pub(crate) fn describe(row: &J) -> Option<String> {
    let mut out = format!(
        "\nTransport collections · {} firm + {} usage = {} USD cents",
        row.get("firm_cents")?.as_str()?,
        row.get("usage_cents")?.as_str()?,
        row.get("total_cents")?.as_str()?
    );
    let J::Object(agreements) = row.get("by_agreement")? else {
        return None;
    };
    for (id, a) in agreements {
        write!(
            out,
            "\n{id} · original {} · adjustments {} · collected {} USD cents",
            a.get("original_cents")?.as_str()?,
            a.get("adjustment_cents")?.as_str()?,
            a.get("total_cents")?.as_str()?
        )
        .ok()?;
    }
    Some(out)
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
    // Include rounded zeros: there is no journal receipt to recover their
    // original quantity, price or true-up root from.
    fn details(&self) -> J {
        J::Array(
            self.prices
                .values()
                .map(|price| J::Object(price.detail.clone()))
                .collect(),
        )
    }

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
            match value {
                FuelDeferral::Under(n) => {
                    balances.asset = balances
                        .asset
                        .checked_add(n)
                        .map_err(|_| "fuel asset overflow")?;
                }
                FuelDeferral::Over(n) => {
                    balances.liability = balances
                        .liability
                        .checked_add(n)
                        .map_err(|_| "fuel liability overflow")?;
                }
                FuelDeferral::Zero => {}
            }
            let (debit, credit, cents) = value
                .posting()
                .map_or(("", "", 0), |(dr, cr, n)| (dr, cr, n.minor()));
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
    // Before collection, retain the source of both a price and its explicit
    // withdrawal. Paid cuts already retain it in their settlement evidence.
    pub(super) tracker_billing: Option<J>,
    // A positive price can round to zero cents on every boundary. That
    // approval has no journal key, but a later withdrawal still retires it.
    previously_priced: bool,
    keys: BTreeMap<(&'static str, String), Slot>,
}

impl Binding {
    pub(super) fn parse(
        node: &ServiceNode,
        value: &J,
        paper: &Workpaper,
        prior: Option<&Self>,
        archive: &export::Archive,
        seen: &mut Collections,
        adjustments: &mut adjustment::History,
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
        if let Some(new) = &cut
            && let Some(old) = archive.last_billing_anchor()
        {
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
            let revenue = Settlement::read(&snapshot.data, &charges, &cash)?;
            adjustments.record(paper, snapshot.digest, &snapshot.data, &snapshot.admissions)?;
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
        let tracker_billing = if cut.is_some() && approval.is_none() {
            let input = billing_input(&snapshot.data);
            if fingerprint(&input)? != snapshot.digest {
                return Err(MISMATCH);
            }
            Some(input)
        } else {
            None
        };
        Ok(Self {
            system,
            pin,
            cut,
            valuation,
            tracker_billing,
            approval,
            previously_priced: was_priced || prior.is_some_and(|p| p.previously_priced),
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

    pub(super) fn statement(
        &self,
        fold: &ShadowFold,
        receipts: &[J],
        trial: &basis::Trial,
    ) -> Checked<Option<J>> {
        self.approval
            .as_ref()
            .map(|a| a.revenue.statement(fold, receipts, trial))
            .transpose()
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
            for (slot, field, amount) in a.revenue.components() {
                pending.push((
                    slot,
                    p.book.system.to_string(),
                    "131",
                    "489.2",
                    amount,
                    Map::from([("by_agreement_cents".into(), a.revenue.split(field)?)]),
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
            // A fully collected correction can retire one component. Keep its
            // generation after reversal so a later reinstatement cannot reuse g0.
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

    pub(super) fn export_snapshot(
        &self,
        node: &ServiceNode,
    ) -> Checked<(Option<export::BillingCut>, J)> {
        let cut = self
            .cut
            .as_ref()
            .map(|c| {
                let anchor = node
                    .anchor_at(&c.anchor)
                    .ok_or("missing transport anchor")?;
                Ok::<_, &'static str>(export::BillingCut {
                    system: self.system.clone(),
                    plan: self.pin,
                    anchor: c.anchor.clone(),
                    anchor_digest: anchor.digest(),
                    input: c.input,
                })
            })
            .transpose()?;
        Ok((cut, self.export_status()?))
    }

    pub(super) fn tracker_inputs(&self) -> Option<J> {
        self.valuation.as_ref().map(Valuation::details)
    }

    pub(super) fn settlement_inputs(&self) -> Checked<Option<J>> {
        let Some(approval) = &self.approval else {
            return Ok(None);
        };
        let billing = &approval.revenue.billing_input;
        if fingerprint(billing).map_err(|_| MISMATCH)? != self.cut.as_ref().ok_or(MISMATCH)?.input {
            return Err(MISMATCH);
        }
        Ok(Some(obj([
            ("billing", billing.clone()),
            ("collections", approval.collections.clone()),
        ])))
    }

    fn export_status(&self) -> Checked<J> {
        let mut status = Map::new();
        for slot in ["rev-firm", "rev-usage", "close-refund"] {
            status.insert(slot.into(), J::string("unapproved"));
        }
        if let Some(approval) = &self.approval {
            for (slot, field, cents) in approval.revenue.components() {
                status.insert(
                    slot.into(),
                    obj([
                        ("cents", money(cents)),
                        ("agreements", approval.revenue.split(field)?),
                    ]),
                );
            }
            if let Some(refund) = &approval.refund {
                status.insert("close-refund".into(), money(refund.provision.total.minor()));
            } else if self.keys.keys().any(|(k, _)| *k == "close-refund") {
                status.insert("close-refund".into(), J::string("withdrawn"));
            }
        }
        status.insert(
            "close-tracker".into(),
            match &self.valuation {
                Some(v) => J::Object(
                    v.prices
                        .iter()
                        .map(|(boundary, p)| (boundary.clone(), money(p.cents)))
                        .collect(),
                ),
                None if self.previously_priced => J::string("withdrawn"),
                None => J::string("unapproved"),
            },
        );
        Ok(J::Object(status))
    }

    pub(super) fn authorize(
        &self,
        node: &ServiceNode,
        session: &VerifiedSession,
        verb: &str,
    ) -> Result<(), ServiceReply> {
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
        Ok(())
    }

    pub(super) fn current(
        &self,
        node: &ServiceNode,
        session: &VerifiedSession,
        verb: &str,
        period: &str,
    ) -> Result<(TransportInputs, bool), ServiceReply> {
        self.authorize(node, session, verb)?;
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
                    ("prices", v.details()),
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
    use fpline_fa_bridge::{ChartOfAccounts, ShadowExecutor};
    use fpline_money::Rational as Q;
    use fpline_money::UsdMoney;
    use fpline_time::Month;

    fn retained(generation: u64) -> (Map, Map) {
        let mut admissions = Map::new();
        let mut bills = vec![obj([
            ("reference", J::string("bill_A")),
            ("cas_root", J::string(hash(b"bill_A").to_hex())),
            ("delta_cents", money(650)),
        ])];
        for (g, delta) in [(1, -50), (3, 25), (4, 0)] {
            if g > generation {
                break;
            }
            let reference = format!("ppa_{g}");
            let bill = format!("bill_{g}");
            admissions.insert(
                reference.clone(),
                obj([
                    ("point", J::string("PT-100")),
                    ("gas_day", J::string("2027-03-01")),
                    ("source_vintage", J::string(format!("clm_{g}"))),
                    ("window_pin", J::string(hash(b"terms").to_hex())),
                    ("receipt", J::string(hash(reference.as_bytes()).to_hex())),
                ]),
            );
            bills.push(obj([
                ("reference", J::string(&bill)),
                ("cas_root", J::string(hash(bill.as_bytes()).to_hex())),
                ("ppa_ref", J::string(reference)),
                ("delta_cents", money(delta)),
            ]));
        }
        let row = obj([("agreement", J::string("sa_A")), ("bills", J::Array(bills))]);
        (
            Map::from([("agreements".into(), J::Array(vec![row]))]),
            admissions,
        )
    }

    fn paid(generation: u64, firm: i128, usage: i128) -> Checked<Settlement> {
        let agreement = ScopeId::parse("sa_A").unwrap();
        let charge = Charge {
            agreement: agreement.clone(),
            firm: UsdMoney::new(firm),
            usage: UsdMoney::new(usage),
            revenue: UsdMoney::new(firm + usage),
        };
        let cash = Collection {
            agreement,
            receipt: ScopeId::parse(&format!("cash_{generation}")).unwrap(),
            amount: charge.revenue,
        };
        Settlement::read(&retained(generation).0, &[charge], &[cash])
    }

    #[test]
    fn zero_component_reverses_once_then_restarts_at_the_next_generation() {
        let world = WorldId::parse("sho.deplocal.1").unwrap();
        let secret = hash(b"collections test").to_hex();
        let mut log = OutboxLog::new(&secret)
            .unwrap()
            .with_compat_version("fpline.books-replay/1");
        let chart = ChartOfAccounts::from_toml(include_str!(
            "../../../../registries/charts/ferc_part_201.toml"
        ))
        .unwrap();
        let mut link = Binding {
            system: "SYS-A".into(),
            pin: hash(b"meter plan"),
            cut: None,
            approval: None,
            valuation: None,
            tracker_billing: None,
            previously_priced: false,
            keys: BTreeMap::new(),
        };
        let mut receipts = Vec::new();
        let mut cuts = Vec::new();
        let mut replaces = None;
        // The collected amount alone cannot prove the sign of the correction.
        assert!(matches!(paid(1, 600, 100), Err(MISMATCH)));
        assert!(paid(1, 0, 0).is_err());
        for (g, firm, usage, count, gross) in [
            (0, 600, 50, 2, 650),
            (1, 600, 0, 4, 1900),
            (2, 600, 0, 5, 3100),
            (3, 600, 25, 7, 4325),
            (4, 0, 625, 9, 5575),
        ] {
            let total = firm + usage;
            let p = Workpaper {
                locator: ScopeId::parse(&format!("wkp_gas_{g}")).unwrap(),
                policy: ScopeId::parse("pol_gas").unwrap(),
                approval: ScopeId::parse(&format!("approval_gas_{g}")).unwrap(),
                ledger: hash(format!("ledger {g}").as_bytes()),
                period: Month::new(2027, 3).unwrap(),
                book: books()
                    .unwrap()
                    .into_iter()
                    .find(|b| b.id == "bk_gas")
                    .unwrap(),
                source_digest: hash(format!("workpaper {g}").as_bytes()),
                generation: g,
                replaces,
            };
            replaces = Some(p.source_digest);
            link.cut = Some(Cut {
                anchor: format!("anchor_{g}"),
                input: fingerprint(&J::Object(retained(g).0)).unwrap(),
            });
            link.approval = Some(Approval {
                collections: J::Array(vec![obj([
                    ("agreement", J::string("sa_A")),
                    ("receipt", J::string(format!("cash_{g}"))),
                    ("amount_cents", money(total)),
                ])]),
                revenue: paid(g, firm, usage).unwrap(),
                refund: None,
            });
            link.append(&p, &world, &mut log, &secret, &mut receipts)
                .unwrap();
            let status = link.export_status().unwrap();
            assert_eq!(
                status.get("rev-usage").unwrap().get("cents"),
                Some(&money(usage))
            );
            assert_eq!(
                status.get("rev-firm").unwrap().get("cents"),
                Some(&money(firm))
            );
            assert_eq!(receipts.len(), count);
            cuts.push((p.clone(), count));
            let fold = ShadowExecutor::new(&chart, BTreeMap::new())
                .fold(log.documents(), &secret)
                .unwrap();
            let trial = basis::trial(&p, &fold, &receipts).unwrap();
            let history = history::History::from_fold(&cuts, &receipts, &fold, &trial).unwrap();
            let check = |rows: &[J]| {
                let mut adjustments = adjustment::History::default();
                for (paper, _) in &cuts {
                    let (data, admitted) = retained(paper.generation);
                    let input = fingerprint(&J::Object(data.clone()))?;
                    adjustments.record(paper, input, &data, &admitted)?;
                }
                let mut records = history.corrections.clone();
                adjustments.reconcile(&cuts, rows, &fold, &trial, &mut records)
            };
            match (g, check(&receipts).unwrap()) {
                (0 | 2, None) => (),
                (1 | 3 | 4, Some(change)) => {
                    use fpline_books::close::{Stage, evaluate};
                    let proof = &change.detail;
                    let body = proof.get("evidence").unwrap();
                    let signed = match g {
                        1 => -50,
                        3 => 25,
                        _ => 0,
                    };
                    assert_eq!(body.get("delta_cents"), Some(&money(signed)));
                    let row = body.get("by_agreement").unwrap().get("sa_A").unwrap();
                    let suffix = array(row.get("changes").unwrap()).unwrap();
                    assert_eq!(suffix.len(), 1);
                    assert_eq!(
                        suffix[0].get("ppa_ref"),
                        Some(&J::string(format!("ppa_{g}")))
                    );
                    assert_eq!(
                        change.stage,
                        Stage::Adjustment {
                            previous: p.replaces.unwrap(),
                            delta: digest(proof.get("delta_digest").unwrap()).unwrap(),
                        }
                    );
                    let tasks = BTreeMap::new();
                    assert_ne!(
                        evaluate(&p, change.stage, &tasks).unwrap().id(),
                        evaluate(&p, Stage::Provisional, &tasks).unwrap().id()
                    );
                    assert!(adjustment::describe(proof).is_some());
                }
                _ => panic!("unexpected adjustment stage at workpaper {g}"),
            }
            if g > 0 {
                // A misattributed historical share must still be caught after
                // a later workpaper has completely superseded that receipt.
                let mut altered = receipts.clone();
                let J::Object(row) = &mut altered[1] else {
                    panic!()
                };
                row.insert("by_agreement_cents".into(), obj([("sa_B", money(50))]));
                assert!(check(&altered).is_err());
            }
            assert_eq!(trial.gross, gross);
            assert_eq!(trial.movements["131"].minor(), total);
            assert_eq!(trial.movements["489.2"].minor(), -total);
            let statement = link.statement(&fold, &receipts, &trial).unwrap().unwrap();
            assert_eq!(statement.get("adjustment_cents"), Some(&money(total - 650)));
            let keys = statement.get("active_keys").unwrap();
            assert_eq!(keys.get("rev-usage").is_some(), usage > 0);
            assert_eq!(keys.get("rev-firm").is_some(), firm > 0);
            if g == 1 {
                assert_eq!(receipts[3].get("withdraws"), receipts[1].get("key"));
                assert!(receipts[3].get("credit").is_none());
                let reversal = fold
                    .register
                    .iter()
                    .find(|l| l.log_index == 3 && l.account == "489.2")
                    .unwrap();
                assert!(reversal.reversed && reversal.side == Side::Debit && reversal.minor == 50);
                let mut row = Map::new();
                history.explain(reversal, &receipts, &mut row).unwrap();
                assert_eq!(row.get("source_key"), receipts[1].get("key"));
                assert_eq!(
                    row.get("by_agreement_cents"),
                    Some(&obj([("sa_A", money(50))]))
                );
            }
            if g == 3 {
                assert!(
                    text(keys.get("rev-usage").unwrap())
                        .unwrap()
                        .ends_with(":g2")
                );
                assert!(!trial.reversed.contains_key(&6));
                let mut swapped = receipts.clone();
                let J::Object(row) = &mut swapped[6] else {
                    panic!()
                };
                row.insert("by_agreement_cents".into(), obj([("sa_B", money(25))]));
                assert_eq!(link.statement(&fold, &swapped, &trial), Err(MISMATCH));
            }
            if g == 4 {
                assert_eq!(receipts[7].get("withdraws"), receipts[5].get("key"));
            }
        }
    }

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
    fn equal_collections_are_two_distinct_pieces_of_evidence() {
        let mut charges = vec![];
        let mut cash = vec![];
        let mut agreements = vec![];
        for id in ["sa_A", "sa_B"] {
            let agreement = ScopeId::parse(id).unwrap();
            charges.push(Charge {
                agreement: agreement.clone(),
                firm: UsdMoney::new(100),
                usage: UsdMoney::new(10),
                revenue: UsdMoney::new(110),
            });
            cash.push(Collection {
                agreement,
                receipt: ScopeId::parse(&format!("cash_{id}")).unwrap(),
                amount: UsdMoney::new(110),
            });
            agreements.push(obj([
                ("agreement", J::string(id)),
                (
                    "bills",
                    J::Array(vec![obj([
                        ("reference", J::string(format!("bill_{id}"))),
                        ("delta_cents", money(110)),
                    ])]),
                ),
            ]));
        }
        let mut data = Map::from([
            ("agreements".into(), J::Array(agreements)),
            ("boundaries".into(), J::Object(Map::new())),
            ("world".into(), J::string("sim.w7kq2ma.3e81c0d9")),
            ("system".into(), J::string("SYS-A")),
            ("production_month".into(), J::string("PM2027-03")),
            (
                "meter_plan_digest".into(),
                J::string(hash(b"meter plan").to_hex()),
            ),
            ("eligible".into(), J::Bool(true)),
        ]);
        let signed = J::Object(data.clone());
        data.insert("fuel_true_ups".into(), J::Object(Map::new()));
        data.insert("metered_fuel_dth".into(), J::Object(Map::new()));
        let revenue = Settlement::read(&data, &charges, &cash).unwrap();
        let mut link = Binding {
            system: "SYS-A".into(),
            pin: hash(b"meter plan"),
            cut: None,
            valuation: None,
            tracker_billing: None,
            previously_priced: false,
            keys: BTreeMap::new(),
            approval: Some(Approval {
                revenue,
                refund: None,
                collections: J::Array(
                    cash.iter()
                        .map(|row| {
                            obj([
                                ("agreement", J::string(row.agreement.to_string())),
                                ("receipt", J::string(row.receipt.to_string())),
                                ("amount_cents", money(row.amount.minor())),
                            ])
                        })
                        .collect(),
                ),
            }),
        };
        assert_eq!(link.settlement_inputs(), Err(MISMATCH));
        link.cut = Some(Cut {
            anchor: "anchor_1".into(),
            input: fingerprint(&J::Object(data.clone())).unwrap(),
        });
        assert_eq!(link.settlement_inputs(), Err(MISMATCH));
        link.cut.as_mut().unwrap().input = fingerprint(&signed).unwrap();
        let evidence = link.settlement_inputs().unwrap().unwrap();
        assert_eq!(evidence.get("billing"), Some(&signed));
        assert_eq!(
            evidence.get("collections"),
            Some(&link.approval.as_ref().unwrap().collections)
        );
        let status = link.export_status().unwrap();
        for (slot, n) in [("rev-firm", 100), ("rev-usage", 10)] {
            let field = status.get(slot).unwrap();
            assert_eq!(field.get("cents"), Some(&money(n * 2)));
            assert_eq!(
                field.get("agreements"),
                Some(&obj([("sa_A", money(n)), ("sa_B", money(n))]))
            );
        }
        cash[1].receipt = cash[0].receipt.clone();
        assert!(Settlement::read(&data, &charges, &cash).is_err());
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
            let link = Binding {
                system: "SYS-A".into(),
                pin: hash(b"meter plan"),
                cut: None,
                approval: None,
                valuation: Some(valued),
                tracker_billing: None,
                previously_priced: false,
                keys: BTreeMap::new(),
            };
            assert_eq!(
                link.export_status().unwrap().get("close-tracker"),
                Some(&obj([("sys_a", money(8)), ("sys_b", money(8))]))
            );
            let Some(J::Array(inputs)) = link.tracker_inputs() else {
                panic!("missing priced boundaries")
            };
            assert_eq!(inputs.len(), 2);
            for (row, boundary, closing, price) in [
                (&inputs[0], "sys_a", "-3/2", &under),
                (&inputs[1], "sys_b", "3/2", &over),
            ] {
                assert_eq!(row.get("boundary"), Some(&J::string(boundary)));
                assert_eq!(row.get("closing_dth"), Some(&J::string(closing)));
                assert_eq!(row.get("amount_cents"), Some(&money(8)));
                assert_eq!(row.get("document_digest"), price.get("digest"));
                assert_eq!(row.get("document"), price.get("document"));
            }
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
