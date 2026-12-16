//! Optional, approved link between a gas workpaper and a simulation docket.
use super::replay::{array, cents, digest, fields, id, text};
use super::*;
use fpline_books::transport::{Collection, Revenue, reconcile};
use fpline_claim::ScopeId;
use fpline_fa_bridge::{OutboxKey, OutboxLog};
use fpline_formats::outbox::UsdTransfer;
use fpline_ledger::ContextId;

// The daemon issues the three simulation roles together to this principal.
// The docket independently checks ownership of every selected preparation.
pub(super) const OPERATOR: &str = "operator-local";
pub(super) type Collections = BTreeMap<ScopeId, (String, ScopeId, i128)>;

struct Approval {
    anchor: String,
    input: Digest,
    collections: J,
    credit_citation: String,
    revenue: Revenue,
}

pub(super) struct Binding {
    system: String,
    pin: Digest,
    approval: Option<Approval>,
    keys: BTreeMap<&'static str, String>,
}

impl Binding {
    pub(super) fn parse(
        node: &ServiceNode,
        value: &J,
        paper: &Workpaper,
        prior: Option<&Self>,
        seen: &mut Collections,
    ) -> Checked<Self> {
        let r = fields(value, &["system", "meter_plan_digest", "settlement"])?;
        let system = id(&r["system"])?.to_string();
        let pin = digest(&r["meter_plan_digest"])?;
        let period = paper.period.to_string();
        if paper.book.id != "bk_gas" || prior.is_some_and(|b| b.system != system || b.pin != pin) {
            return Err("transport workpaper scope mismatch");
        }
        let previous = prior.and_then(|p| p.approval.as_ref());
        let approval = if r["settlement"] == J::Null {
            if previous.is_some() {
                return Err("cannot discard approved collections");
            }
            node.billing_inputs(&system, &period, pin, None, OPERATOR)
                .map_err(|_| "unknown transport scope or invalid evidence")?;
            None
        } else {
            let s = fields(
                &r["settlement"],
                &["anchor", "input_digest", "credit_citation", "collections"],
            )?;
            let anchor = text(&s["anchor"])?;
            let input = digest(&s["input_digest"])?;
            let citation = text(&s["credit_citation"])?;
            if citation != "18 CFR Part 201 Account 489.2" {
                return Err("invalid transport account witness");
            }
            if let Some(old) = previous {
                let before = node
                    .anchor_at(&old.anchor)
                    .ok_or("missing previous anchor")?;
                let after = node.anchor_at(anchor).ok_or("missing transport anchor")?;
                for ctx in [ContextId::CellMeas, ContextId::CellPost] {
                    if before.contexts.get(&ctx).map_or(0, |h| h.seq)
                        > after.contexts.get(&ctx).map_or(0, |h| h.seq)
                    {
                        return Err("transport correction regresses evidence");
                    }
                }
            }
            let snapshot = node
                .billing_inputs(&system, &period, pin, Some(anchor), OPERATOR)
                .map_err(|_| "unavailable transport cut")?;
            if input != snapshot.digest {
                return Err("transport evidence digest mismatch");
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
            Some(Approval {
                anchor: anchor.into(),
                input,
                collections: s["collections"].clone(),
                credit_citation: citation.into(),
                revenue,
            })
        };
        Ok(Self {
            system,
            pin,
            approval,
            keys: prior.map(|p| p.keys.clone()).unwrap_or_default(),
        })
    }

    pub(super) fn active_keys(&self) -> impl Iterator<Item = String> + '_ {
        self.keys.values().cloned()
    }

    pub(super) fn append(
        &mut self,
        p: &Workpaper,
        world: &WorldId,
        log: &mut OutboxLog,
        secret: &str,
        receipts: &mut Vec<J>,
    ) -> Checked<()> {
        let Some(a) = &self.approval else {
            return Ok(());
        };
        for (slot, amount) in [("rev-firm", a.revenue.firm), ("rev-usage", a.revenue.usage)] {
            let prior = self.keys.get(slot).cloned();
            if amount.minor() == 0 {
                if prior.is_some() {
                    return Err("zeroing an active revenue slot requires reversal");
                }
                continue;
            }
            // A preview may precede settlement. Each slot starts at g0.
            let generation = match &prior {
                None => 0,
                Some(k) => OutboxKey::parse(k)
                    .map_err(|_| "invalid previous revenue key")?
                    .generation()
                    .checked_add(1)
                    .ok_or("revenue generation overflow")?,
            };
            let transfer = UsdTransfer {
                key: format!(
                    "fpline1:{world}:fa.{slot}:{}:{}.{}:PM{}:g{generation}",
                    p.book.id, p.book.entity, p.book.system, p.period
                ),
                effective_date: p.period.end_inclusive().to_string(),
                locator: p.locator.to_string(),
                workpaper: p.source_digest,
                ledger_vintage: p.ledger,
                approval: p.approval.to_string(),
                policy: p.policy.to_string(),
                predecessor: log.head_digest().to_owned(),
                supersedes: prior,
                debit: "131".into(),
                credit: "489.2".into(),
                debit_citation: "18 CFR Part 201 Account 131".into(),
                credit_citation: a.credit_citation.clone(),
                cents: amount.minor(),
            };
            let detail = Map::from([
                ("input_digest".into(), J::string(a.input.to_hex())),
                ("anchor".into(), J::string(&a.anchor)),
                ("slot".into(), J::string(slot)),
            ]);
            let (key, receipt) = replay::append(log, secret, transfer, detail)?;
            self.keys.insert(slot, key);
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
            .approval
            .as_ref()
            .is_some_and(|a| a.input != inputs.digest || node.anchor_at(&a.anchor).is_none());
        if let Some(a) = &self.approval {
            if !stale {
                inputs
                    .data
                    .insert("collections".into(), a.collections.clone());
            }
            inputs
                .data
                .insert("approved_anchor".into(), J::string(&a.anchor));
            inputs
                .data
                .insert("approved_input_digest".into(), J::string(a.input.to_hex()));
        }
        inputs
            .data
            .insert("input_digest".into(), J::string(inputs.digest.to_hex()));
        inputs.data.insert(
            "settlement_state".into(),
            J::string(if stale {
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
