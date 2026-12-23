//! BD-126. Read back the closed meter cut and each adopted PPA. Persist
//! immutable preparation receipts distinct from any future issuer act.
use super::*;
use crate::idempotency::StoredIdempotencyRecord;
use fpline_authz::effect::Effect;
use fpline_envelope::IdempotencyKey;
use fpline_formats::trench_m1::{CloseComponentStatus, PeriodCloseDelta};
use fpline_ledger::{DeltaRecord, HeadWitness};
use fpline_money::Money;
use fpline_runtime::storage::DurabilityClass;
use fpline_tariff::billing::{self as kernel, Bill, Determinant, Fuel, Lines, Refusal, Result};
use fpline_time::CivilDate;
mod batch;
#[path = "billing/plan.rs"]
mod config;
mod docket;
mod transport;
use config::Agreement;
pub(super) use config::{Book, read};

const POST: ContextId = ContextId::CellPost;
const MEAS: ContextId = ContextId::CellMeas;
const BILL: &str = "tariff.bill.prepared.v1";
const TRACK: &str = "tariff.trueup.prepared.v1";
const WITHDRAW: &str = "effect.withdrawn.v1";

fn field<'a>(m: &'a Map, name: &str) -> Result<&'a str> {
    m.get(name)
        .and_then(J::as_str)
        .filter(|s| !s.is_empty())
        .ok_or(Refusal(201))
}
fn object(raw: &[u8]) -> Result<Map> {
    let Ok(J::Object(m)) = json::parse(raw) else {
        return Err(Refusal(542));
    };
    Ok(m)
}
fn encode(m: &Map) -> Result<Vec<u8>> {
    json::encode(&J::Object(m.clone())).map_err(|_| Refusal(542))
}
fn integer(m: &Map, name: &str) -> Result<u64> {
    let Some(J::Number(n)) = m.get(name) else {
        return Err(Refusal(542));
    };
    n.parse().map_err(|_| Refusal(542))
}
fn money(v: Money) -> J {
    J::string(v.minor().to_string())
}
fn summary(l: Lines) -> Result<J> {
    Ok(J::Object(Map::from([
        ("reservation_cents".into(), money(l.reservation)),
        ("usage_cents".into(), money(l.usage)),
        ("overrun_cents".into(), money(l.overrun)),
        ("surcharge_cents".into(), money(l.surcharge)),
        ("cash_fuel_cents".into(), money(l.fuel_cash)),
        ("release_cents".into(), money(l.release)),
        ("service_cents".into(), money(l.service)),
        ("revenue_cents".into(), money(l.revenue()?)),
        ("measured_dth".into(), quantity(l.measured)),
        ("fuel_dth".into(), J::string(l.fuel_dth.to_string())),
        ("lauf_dth".into(), J::string(l.lauf_dth.to_string())),
    ])))
}
fn details(Refusal(code): Refusal) -> (u16, &'static str, &'static str, ExitCode) {
    let (title, message) = match code {
        103 => (
            "SupportMismatch",
            "Check the agreement, shipper, system, point, month and component bases.",
        ),
        221 => ("VintageUnspecified", "Pin the determinant vintage policy."),
        222 => (
            "LegalStatusInsufficient",
            "An operative schedule and refund conditions are required.",
        ),
        560 => (
            "KeyConflict",
            "The billing slot is already bound to a different request.",
        ),
        561 => (
            "StaleAnchor",
            "Check the original bill and correction order. After withdrawal, supersede the previous key with the next generation.",
        ),
        542 => (
            "BillingIntegrity",
            "The retained tariff or receipt evidence cannot be verified.",
        ),
        700 => (
            "ChargeNotOnFile",
            "Supply the filed schedule at this knowledge cut.",
        ),
        705 => (
            "ChangeBeforeNotice",
            "The change is suspended or its notice window is still open.",
        ),
        708 => (
            "RefundUnpaid",
            "Check the full refund with interest against the order deadlines.",
        ),
        709 => (
            "RetentionOutsideTariff",
            "The filed rate and the applicable tracker must agree.",
        ),
        710 => (
            "TrackerTrueUpSkipped",
            "Prepare the required tracker period within its deadline.",
        ),
        _ => (
            "NoClaimInDomain",
            "A pinned agreement, monthly close, determinant or adopted correction is missing.",
        ),
    };
    (
        code,
        title,
        message,
        match code {
            560 | 561 => ExitCode::Conflict,
            542 => ExitCode::Degraded,
            _ => ExitCode::DomainLaw,
        },
    )
}

impl Plan {
    pub(super) fn matches_billing(&self, node: &ServiceNode) -> bool {
        node.ledger
            .batches_for(POST)
            .iter()
            .flat_map(|b| &b.deltas)
            .filter(|d| matches!(d.kind.as_str(), BILL | TRACK))
            .all(|d| {
                object(&d.payload)
                    .is_ok_and(|m| m.get("plan_digest") == Some(&J::string(self.digest.to_hex())))
            })
    }
}

struct Statement {
    vintage: u32,
    deadline: String,
    windows: Option<J>,
    policy: String,
    balanced: bool,
    seq: u64,
    root: Digest,
    tickets: String,
}

struct Close {
    // Billing and its adjustments always start from the original cut.
    // Books must also verify the newest statement for the physical close.
    latest: Statement,
    ordered: bool,
    seq: u64,
    root: Digest,
    cut: u64,
    tickets: String,
}
struct Adoption {
    seq: u64,
    day: CivilDate,
    window_pin: String,
    source: String,
    reference: String,
    preparation: Digest,
    delta_dth: Q,
    receipt: Digest,
}
struct Prepared {
    kind: &'static str,
    slot: String,
    data: Map,
    /// What a new record says to a person. A replay has its own words.
    human: String,
    replay: Option<Effect>,
}
/// A fresh key with its request, or the record the key already names.
type Keyed = std::result::Result<(String, String, String), (String, StoredIdempotencyRecord)>;

impl ServiceNode {
    pub fn has_simulated_billing(&self) -> bool {
        self.meter_plan.as_ref().is_some_and(|p| {
            matches!(p.world, WorldId::Sim { .. })
                && !(p.billing.agreements.is_empty() && p.billing.trackers.is_empty())
        })
    }

    fn closed_input(&self, a: &Agreement, month: &str) -> Result<(Close, Vec<Adoption>)> {
        self.closed_input_at(a, month, u64::MAX)
    }

    fn closed_input_at(
        &self,
        a: &Agreement,
        month: &str,
        cap: u64,
    ) -> Result<(Close, Vec<Adoption>)> {
        let mut close: Option<Close> = None;
        let mut corrections = Vec::new();
        let mut proposals = BTreeMap::new();
        for batch in self.ledger.batches_for(MEAS) {
            if batch.seq > cap {
                break;
            }
            for d in &batch.deltas {
                if d.kind == "meas.close.v2" {
                    let (record, _) =
                        PeriodCloseDelta::decode_frame(&d.payload).map_err(|_| Refusal(542))?;
                    if Some(record.period.as_str()) != month.strip_prefix("PM") {
                        continue;
                    }
                    let root = d.cas_root.ok_or(Refusal(542))?;
                    if record.source_cas_digest != root || record.close_id != d.subject {
                        return Err(Refusal(542));
                    }
                    let (manifest, raw) = self.cas.get_verified(root).map_err(|_| Refusal(542))?;
                    // A non-meter close has no authenticated ticket cut.
                    if raw.starts_with(b"fpline.close.evidence/1|") {
                        continue;
                    }
                    let m = object(&raw)?;
                    if field(&m, "system")? != a.boundary || field(&m, "production_month")? != month
                    {
                        continue;
                    }
                    if manifest.provenance.is_none_or(|p| {
                        p.parser_id != "fpline-close-writer"
                            || p.source_key != record.close_policy_id
                    }) || field(&m, "close_id")? != d.subject
                        || field(&m, "close_policy_id")? != record.close_policy_id
                        || integer(&m, "vintage")? != u64::from(record.vintage)
                        || record.settlement_status != CloseComponentStatus::Provisional
                        || record.correction_deadline.as_deref()
                            != Some(field(&m, "correction_deadline")?)
                        || field(&m, "settlement_status")? != "provisional"
                        || integer(&m, "ticket_cut")?.checked_add(1) != Some(batch.seq)
                    {
                        return Err(Refusal(542));
                    }
                    let statement = Statement {
                        vintage: record.vintage,
                        deadline: field(&m, "correction_deadline")?.to_owned(),
                        windows: m.get("windows").cloned(),
                        policy: record.close_policy_id,
                        balanced: record.physical_status == CloseComponentStatus::Provisional
                            && record.evidence_status == CloseComponentStatus::Closed
                            && record.title_status == CloseComponentStatus::Closed
                            && record.net_imbalance.mantissa == 0,
                        seq: batch.seq,
                        root,
                        tickets: field(&m, "tickets_digest")?.into(),
                    };
                    if let Some(previous) = &mut close {
                        previous.ordered &= statement.vintage > previous.latest.vintage
                            && statement.policy == previous.latest.policy;
                        previous.latest = statement;
                    } else {
                        close = Some(Close {
                            ordered: statement.balanced,
                            latest: statement,
                            seq: batch.seq,
                            root,
                            cut: integer(&m, "ticket_cut")?,
                            tickets: field(&m, "tickets_digest")?.into(),
                        });
                    }
                } else if matches!(d.kind.as_str(), ppa::PREPARED | ppa::ADOPTED) {
                    let mut m = object(&d.payload)?;
                    if field(&m, "production_month")? != month
                        || field(&m, "point_or_meter")? != a.terms.scope.point
                    {
                        continue;
                    }
                    let day: CivilDate = field(&m, "gas_day")?.parse().map_err(|_| Refusal(542))?;
                    if day < a.terms.first || day > a.terms.last {
                        continue;
                    }
                    let reference = field(&m, "ppa_ref")?.to_owned();
                    let source = field(&m, "source_vintage")?.to_owned();
                    if integer(&m, "seq")? != batch.seq || d.subject != format!("ppa:{source}") {
                        return Err(Refusal(542));
                    }
                    m.remove("seq");
                    if d.kind == ppa::PREPARED {
                        m.retain(|k, _| !k.starts_with("_idem_"));
                        if field(&m, "status")? != "prepared"
                            || proposals.insert(reference, (m, batch.digest())).is_some()
                        {
                            return Err(Refusal(542));
                        }
                        continue;
                    }
                    let (prepared, preparation) =
                        proposals.remove(&reference).ok_or(Refusal(542))?;
                    let status = m.insert("status".into(), J::string("prepared"));
                    if status != Some(J::string("adopted"))
                        || m != prepared
                        || !batch.deltas.iter().any(|v| {
                            v.kind == "meas.vintage.v2"
                                && m.get("ticket_digest")
                                    == Some(&J::string(hash(&v.payload).to_hex()))
                                && MeasVintageDelta::decode_frame(&v.payload).is_ok_and(|(v, _)| {
                                    v.claim_id == source
                                        && v.point_id == format!("pt_syn_{}", a.terms.scope.point)
                                        && v.gas_day == day.to_string()
                                })
                        })
                    {
                        return Err(Refusal(542));
                    }
                    if close.is_none() {
                        continue;
                    }
                    corrections.push(Adoption {
                        seq: batch.seq,
                        day,
                        window_pin: field(&m, "window_pin")?.into(),
                        source,
                        reference,
                        preparation,
                        delta_dth: m
                            .get("delta_dth")
                            .and_then(plan::amount)
                            .ok_or(Refusal(542))?,
                        receipt: batch.digest(),
                    });
                }
            }
        }
        Ok((close.ok_or(Refusal(201))?, corrections))
    }

    fn at_meter_cut(
        &self,
        p: &Plan,
        a: &Agreement,
        month: &str,
        cut: u64,
        closed: Option<&Close>,
    ) -> Result<Bill> {
        let (support, share, selected) = a.determinant.as_ref().ok_or(Refusal(201))?;
        if support != &a.terms.scope {
            return Err(Refusal(103));
        }
        let period = month.strip_prefix("PM").ok_or(Refusal(103))?;
        let boundary = p
            .periods
            .get(&(a.boundary.clone(), period.to_owned()))
            .ok_or(Refusal(201))?;
        let point = format!("pt_syn_{}", support.point);
        // Only a transport receipt or delivery may be the usage determinant.
        if !boundary.points[..2].contains(&point) {
            return Err(Refusal(103));
        }
        let (_, tickets) = self.read_tickets(boundary, cut).map_err(|_| Refusal(542))?;
        let (shown, digest) =
            measurement_identity(p, &a.boundary, period, &boundary.basis, tickets)
                .map_err(|_| Refusal(542))?;
        if closed.is_some_and(|c| c.tickets != digest.to_hex()) {
            return Err(Refusal(542));
        }
        let Some(J::Array(rows)) = shown.get("tickets") else {
            return Err(Refusal(542));
        };
        let mut readings = Vec::new();
        let mut vintage = 0;
        for row in rows {
            let J::Object(row) = row else {
                return Err(Refusal(542));
            };
            if field(row, "point")? != point {
                continue;
            }
            let date: CivilDate = field(row, "day")?.parse().map_err(|_| Refusal(542))?;
            if date < a.terms.first || date > a.terms.last {
                continue;
            }
            vintage =
                vintage.max(u32::try_from(integer(row, "vintage")?).map_err(|_| Refusal(542))?);
            let q = row.get("dth").and_then(plan::amount).ok_or(Refusal(542))?;
            readings.push((date, q.checked_mul(*share)?));
        }
        if vintage > 0 && !selected {
            return Err(Refusal(221));
        }
        let input = Determinant {
            scope: support.clone(),
            readings,
            vintage: Some(vintage),
            overrun_dth: Q::ZERO,
            evidence: digest,
        };
        kernel::compile(
            &a.terms,
            support,
            Some(&input),
            &a.chronology,
            &a.anchor,
            a.seq,
        )
    }

    fn prepare_track(&self, p: &Plan, tracker: &str, period: &str) -> Result<Map> {
        let track = p
            .billing
            .trackers
            .get(&(tracker.into(), period.into()))
            .ok_or(Refusal(201))?;
        let r = track.terms.reconcile()?;
        // When a tracker supplies a bill's fuel fraction, reconcile it to
        // the original closed volumes. PPA deltas live on later receipts.
        let mut basis = Q::ZERO;
        let mut closes = Map::new();
        for ((id, month), a) in &p.billing.agreements {
            if month != period || a.tracker.as_deref() != Some(tracker) {
                continue;
            }
            if a.terms.scope.system != track.system || a.terms.fuel != Fuel::InKind(r.fraction) {
                return Err(Refusal(709));
            }
            let (close, _) = self.closed_input(a, period)?;
            let base = self.at_meter_cut(p, a, period, close.cut, Some(&close))?;
            basis = basis.checked_add(base.lines.measured)?;
            closes.insert(id.clone(), J::string(close.root.to_hex()));
        }
        if !closes.is_empty() && basis != track.terms.actual_basis {
            return Err(Refusal(103));
        }
        Ok(Map::from([
            ("clause".into(), J::string(&track.clause)),
            ("tracker".into(), J::string(tracker)),
            ("agreement_closes".into(), J::Object(closes)),
            (
                "actual_basis_dth".into(),
                quantity(track.terms.actual_basis),
            ),
            ("opening_dth".into(), quantity(track.terms.opening)),
            ("recovery_dth".into(), quantity(r.recovery)),
            (
                "eligible_cost_dth".into(),
                quantity(track.terms.actual_cost),
            ),
            (
                "settled_dth".into(),
                quantity(track.terms.separately_settled),
            ),
            ("closing_dth".into(), quantity(r.balance)),
            ("uncapped".into(), quantity(r.uncapped)),
            ("filed_fraction".into(), quantity(r.fraction)),
            ("filed".into(), J::Bool(false)),
        ]))
    }

    fn compile_bill(
        &self,
        p: &Plan,
        a: &Agreement,
        month: &str,
        adjustment: Option<(&str, &str)>,
        history: &docket::Journal,
    ) -> Result<Map> {
        let scope = &a.terms.scope;
        let mut data = Map::new();
        let (close, corrections) = self.closed_input(a, month)?;
        if let Some(citation) = &a.service_credit {
            data.insert("service_credit".into(), citation.clone());
        }
        if let Some(tracker) = &a.tracker {
            let t = p
                .billing
                .trackers
                .get(&(tracker.clone(), month.into()))
                .ok_or(Refusal(710))?;
            if t.system != scope.system
                || a.terms.fuel != Fuel::InKind(t.terms.reconcile()?.fraction)
            {
                return Err(Refusal(709));
            }
            let r = history
                .pending(TRACK)
                .find(|m| {
                    m.get("tracker") == Some(&J::string(tracker))
                        && m.get("production_month") == Some(&J::string(month))
                })
                .ok_or(Refusal(710))?;
            if r.get("agreement_closes")
                .and_then(|m| m.get(&scope.agreement))
                != Some(&J::string(close.root.to_hex()))
            {
                return Err(Refusal(103));
            }
            data.insert("true_up_ref".into(), J::string(field(&r, "reference")?));
            data.insert("true_up_root".into(), J::string(field(&r, "cas_root")?));
        }
        let base = self.at_meter_cut(p, a, month, close.cut, Some(&close))?;
        let (bill, lines, cut) = if let Some((original, source)) = adjustment {
            let prior: Vec<_> = history
                .pending(BILL)
                .filter(|m| {
                    m.get("agreement") == Some(&J::string(&scope.agreement))
                        && m.get("production_month") == Some(&J::string(month))
                })
                .collect();
            let first = prior.first().ok_or(Refusal(201))?;
            if field(first, "reference")? != original
                || field(first, "close_root")? != close.root.to_hex()
            {
                return Err(Refusal(561));
            }
            let index = prior.len() - 1;
            let step = corrections.get(index).ok_or(Refusal(561))?;
            if step.source != source {
                return Err(Refusal(561));
            }
            let last = prior[index];
            let old = if index == 0 {
                base
            } else {
                let previous = &corrections[index - 1];
                if field(last, "ppa_ref")? != previous.reference {
                    return Err(Refusal(561));
                }
                self.at_meter_cut(p, a, month, previous.seq, None)?
            };
            if last.get("cumulative") != Some(&summary(old.lines)?)
                || field(last, "tickets_digest")? != old.determinant.to_hex()
            {
                return Err(Refusal(561));
            }
            let next = self.at_meter_cut(p, a, month, step.seq, None)?;
            let delta = next.lines.difference(old.lines)?;
            let (_, share, _) = a.determinant.as_ref().ok_or(Refusal(201))?;
            if delta.measured != step.delta_dth.checked_mul(*share)? {
                return Err(Refusal(103));
            }
            data.insert("adjustment_of".into(), J::string(original));
            data.insert("prior_bill".into(), last["reference"].clone());
            data.insert("prior_root".into(), last["cas_root"].clone());
            data.insert("source_vintage".into(), J::string(source));
            data.insert("ppa_ref".into(), J::string(&step.reference));
            data.insert("ppa_receipt".into(), J::string(step.preparation.to_hex()));
            data.insert("adoption_receipt".into(), J::string(step.receipt.to_hex()));
            (next, delta, step.seq)
        } else {
            (base.clone(), base.lines, close.cut)
        };
        if let Some(order) = &a.refund {
            if bill.refund_exposures.is_empty() {
                return Err(Refusal(222));
            }
            if adjustment.is_none() {
                let r = order.calculate()?;
                // A payment illustration can span other months. Attach a
                // provision only when this agreement's service interval owns
                // all of the collections and payment is still in the future.
                let through = scope.month.end_inclusive();
                if through < r.payment
                    && order.collections.keys().all(|day| {
                        *day >= scope.month.start()
                            && *day <= through
                            && *day >= a.terms.first
                            && *day <= a.terms.last
                    })
                {
                    let accrued = order.accrue_through(through)?;
                    data.insert(
                        "refund_provision".into(),
                        J::Object(Map::from([
                            ("through".into(), J::string(through.to_string())),
                            ("principal_cents".into(), money(accrued.principal)),
                            ("interest_cents".into(), money(accrued.interest)),
                            ("total_cents".into(), money(accrued.total)),
                            ("method".into(), J::string("synthetic_act_365_inclusive")),
                        ])),
                    );
                }
                data.insert(
                    "refund_illustration".into(),
                    J::Object(Map::from([
                        ("principal_cents".into(), money(r.principal)),
                        ("interest_cents".into(), money(r.interest)),
                        ("total_cents".into(), money(r.total)),
                        ("due".into(), J::string(r.due.to_string())),
                        ("report_due".into(), J::string(r.report_due.to_string())),
                        ("method".into(), J::string("synthetic_act_365_inclusive")),
                    ])),
                );
            }
        }
        let rates: Map = bill
            .rates
            .into_iter()
            .map(|(d, digest)| (d.to_string(), J::string(digest.to_hex())))
            .collect();
        // The plan also controls the share, reservation and non-usage lines.
        let rule = hash(&encode(&Map::from([
            ("agreement".into(), J::string(&scope.agreement)),
            ("plan".into(), J::string(p.digest.to_hex())),
            ("rates".into(), J::Object(rates.clone())),
        ]))?);
        data.extend([
            ("agreement".into(), J::string(&scope.agreement)),
            ("shipper".into(), J::string(&scope.shipper)),
            ("point".into(), J::string(&scope.point)),
            ("rates".into(), J::Object(rates)),
            ("meter_cut".into(), J::unsigned(cut)),
            (
                "tickets_digest".into(),
                J::string(bill.determinant.to_hex()),
            ),
            ("close_root".into(), J::string(close.root.to_hex())),
            ("close_seq".into(), J::unsigned(close.seq)),
            (
                "refund_exposures".into(),
                J::Array(bill.refund_exposures.into_iter().map(J::string).collect()),
            ),
            ("lines".into(), summary(lines)?),
            ("cumulative".into(), summary(bill.lines)?),
            (
                "money_summary".into(),
                J::Object(Map::from([
                    ("currency".into(), J::string("USD")),
                    ("minor".into(), money(lines.revenue()?)),
                    (
                        "component".into(),
                        J::string(if adjustment.is_some() {
                            "adjustment"
                        } else {
                            "transport"
                        }),
                    ),
                    ("rule".into(), J::string(rule.to_hex())),
                    ("determinant".into(), J::string(bill.determinant.to_hex())),
                    ("vintage".into(), J::unsigned(cut)),
                ])),
            ),
        ]);
        Ok(data)
    }

    fn calculate_preparation(
        &self,
        session: &VerifiedSession,
        family: &str,
        args: &Map,
        key: Option<&str>,
    ) -> Result<Prepared> {
        let request = hash(&encode(args)?).to_hex();
        let mut body = args.clone();
        let predecessor = body.remove("supersede");
        let args = &body;
        let p = self
            .meter_plan
            .as_ref()
            .filter(|p| matches!(p.world, WorldId::Sim { .. }))
            .ok_or(Refusal(201))?;
        let (kind, prefix, system, subject, period, agreement, adj) = if family == "bill" {
            let id = field(args, "agreement")?;
            let period = field(args, "month")?;
            let a = p
                .billing
                .agreements
                .get(&(id.to_owned(), period.to_owned()))
                .ok_or(Refusal(201))?;
            let s = &a.terms.scope;
            if field(args, "system")? != s.system || field(args, "shipper")? != s.shipper {
                return Err(Refusal(103));
            }
            let adj = match (args.get("adjustment_of"), args.get("source_vintage")) {
                (None, None) if args.len() == 4 => None,
                (Some(_), Some(_)) if args.len() == 6 => Some((
                    field(args, "adjustment_of")?,
                    field(args, "source_vintage")?,
                )),
                _ => return Err(Refusal(201)),
            };
            let subject =
                adj.map_or_else(|| id.to_owned(), |(_, source)| format!("{id}.ppa.{source}"));
            (
                BILL,
                "bil",
                s.system.as_str(),
                subject,
                period,
                Some(a),
                adj,
            )
        } else {
            if args.len() != 2 {
                return Err(Refusal(201));
            }
            let tracker = field(args, "trk")?;
            let period = field(args, "period")?;
            let t = p
                .billing
                .trackers
                .get(&(tracker.into(), period.into()))
                .ok_or(Refusal(201))?;
            (
                TRACK,
                "tup",
                t.system.as_str(),
                tracker.to_owned(),
                period,
                None,
                None,
            )
        };
        if let Some(key) = key {
            let k = IdempotencyKey::parse(key).map_err(|_| Refusal(201))?;
            if k.family() != family
                || k.world() != &p.world
                || k.subject() != subject
                || k.scope() != system
                || k.time_coordinate() != period
            {
                return Err(Refusal(103));
            }
        }
        let slot = format!("{family}:{system}:{subject}:{period}");
        let history = self.effect_journal()?;
        let previous = match history.admit(session, &slot, key, &request, predecessor.as_ref())? {
            docket::Admission::Replay(old) => {
                return Ok(Prepared {
                    kind,
                    slot,
                    data: old.data.clone(),
                    human: String::new(),
                    replay: Some(old.effect.clone()),
                });
            }
            docket::Admission::New(previous) => previous,
        };
        let mut data = match agreement {
            Some(a) => self.compile_bill(p, a, period, adj, &history)?,
            None => self.prepare_track(p, &subject, period)?,
        };
        if let Some(previous) = previous {
            data.insert("supersedes_effect".into(), J::string(previous));
        }
        data.extend([
            ("plan_digest".into(), J::string(p.digest.to_hex())),
            ("request_digest".into(), J::string(request)),
            ("slot".into(), J::string(&slot)),
            ("system".into(), J::string(system)),
            ("production_month".into(), J::string(period)),
            ("evidence_class".into(), J::string("synthetic")),
            ("issued".into(), J::Bool(false)),
            ("posted".into(), J::Bool(false)),
            ("world".into(), J::string(p.world.to_string())),
        ]);
        let id = format!("{prefix}_{}", hash(&encode(&data)?).to_hex());
        data.insert("reference".into(), J::string(&id));
        data.insert("status".into(), J::string("prepared"));
        Ok(Prepared {
            kind,
            slot,
            data,
            human: "Prepared a simulated tariff calculation. Issuance and posting remain separate."
                .into(),
            replay: None,
        })
    }

    pub(crate) fn tariff_preparation(
        &mut self,
        session: &VerifiedSession,
        verb: &str,
        family: &str,
        args: &Map,
        key: Option<&str>,
    ) -> ServiceReply {
        let (role, owner) = if family == "bill" {
            (ServiceRoleCap::BillingIssuer, "tariff.bill.prepare")
        } else {
            (ServiceRoleCap::TrackerFiler, "tariff.true_up.prepare")
        };
        if let Err(e) = self.sessions.require_role(session, role) {
            return self.reply_auth_err(verb, &e);
        }
        let check = verb != owner;
        if check
            && let Some(reply) =
                self.failed_effect_key_check(session, verb, owner, family, args, key)
        {
            return reply;
        }
        let context = Some(POST.as_str());
        let admission = if key.is_some() || !check {
            match self.check_required_keyed(
                session,
                context,
                owner,
                family,
                args,
                key,
                "This preparation key has a different request.",
            ) {
                Err(r) => return r,
                Ok(k) => Some(k),
            }
        } else {
            None
        };
        let result = self.calculate_preparation(session, family, args, key);
        if check {
            return self.finish_billing_check(verb, owner, result.map(|v| v.data).map_err(details));
        }
        match result {
            Ok(prepared) => self.settle_preparation(session, verb, admission, prepared),
            Err(e) => {
                let (c, t, m, exit) = details(e);
                self.reply_refusal_for(Some(session), context, verb, c, t, m, exit, vec![])
            }
        }
    }

    /// Answer a repeated request with its original record, or append a new one.
    fn settle_preparation(
        &mut self,
        session: &VerifiedSession,
        verb: &str,
        admission: Option<Keyed>,
        prepared: Prepared,
    ) -> ServiceReply {
        let context = Some(POST.as_str());
        let refuse = |node: &Self, e| {
            let (c, t, m, exit) = details(e);
            node.reply_refusal_for(Some(session), context, verb, c, t, m, exit, vec![])
        };
        let Prepared {
            kind,
            slot,
            mut data,
            human,
            replay,
        } = prepared;
        if let Some(Err((_, prior))) = &admission {
            if replay.is_none() || object(prior.outcome_json.as_bytes()).as_ref() != Ok(&data) {
                return refuse(self, Refusal(542));
            }
        }
        if let Some(effect) = replay {
            let anchor = match self.flush_replay_durability(session, context, verb) {
                Ok(a) => a,
                Err(r) => return r,
            };
            data.insert("status".into(), J::string("already_prepared"));
            docket::describe(&mut data, &effect);
            return self.reply_ok(
                verb,
                anchor,
                data,
                "Returned the original preparation.".into(),
            );
        }
        let Some(Ok(binding)) = admission else {
            return refuse(self, Refusal(542));
        };
        self.commit_effect_record(session, verb, kind, slot, data, human, binding)
    }

    #[allow(clippy::too_many_arguments)]
    fn commit_effect_record(
        &mut self,
        session: &VerifiedSession,
        verb: &str,
        kind: &str,
        slot: String,
        mut data: Map,
        human: String,
        (canonical, key, request_digest): (String, String, String),
    ) -> ServiceReply {
        let refuse = |node: &Self, e| {
            let (c, t, m, exit) = details(e);
            node.reply_refusal_for(
                Some(session),
                Some(POST.as_str()),
                verb,
                c,
                t,
                m,
                exit,
                vec![],
            )
        };
        let head = self.ledger.head(POST);
        let Some(seq) = head.seq.checked_add(1) else {
            return refuse(self, Refusal(542));
        };
        data.insert("seq".into(), J::unsigned(seq));
        let Ok(raw) = encode(&data) else {
            return refuse(self, Refusal(542));
        };
        let Ok((manifest, _)) = self.cas.put_bytes(&raw) else {
            return refuse(self, Refusal(542));
        };
        let mut payload = data.clone();
        data.insert("cas_root".into(), J::string(manifest.root.to_hex()));
        let Ok(outcome_json) =
            encode(&data).and_then(|b| String::from_utf8(b).map_err(|_| Refusal(542)))
        else {
            return refuse(self, Refusal(542));
        };
        let Ok(status_ref) = field(&data, "reference").map(str::to_owned) else {
            return refuse(self, Refusal(542));
        };
        if kind != WITHDRAW {
            let Ok(effect) = docket::identity(
                &session.world,
                kind,
                &session.principal_id,
                &canonical,
                manifest.root,
                &request_digest,
            ) else {
                return refuse(self, Refusal(542));
            };
            docket::describe(&mut data, &effect);
        }
        let rec = StoredIdempotencyRecord {
            key,
            request_digest,
            status_ref,
            origin_principal: session.principal_id.clone(),
            outcome_json,
        };
        if self.idempotency.check_capacity(rec.clone()).is_err() {
            return refuse(self, Refusal(542));
        }
        crate::daemon::insert_idem_fields(
            &mut payload,
            &rec.key,
            &rec.request_digest,
            &rec.origin_principal,
            &rec.status_ref,
            Some(&rec.outcome_json),
        );
        let Ok(payload) = encode(&payload) else {
            return refuse(self, Refusal(542));
        };
        let delta = DeltaRecord {
            kind: kind.into(),
            subject: slot,
            lane: "operator".into(),
            cas_root: Some(manifest.root),
            refs: vec![],
            payload,
        };
        let witnesses = [POST, MEAS]
            .into_iter()
            .map(|context| {
                let h = self.ledger.head(context);
                HeadWitness {
                    context,
                    subject: "*".into(),
                    expected_seq: h.seq,
                    expected_digest: h.digest,
                }
            })
            .collect();
        let time = match self.record_time_for_write(session, POST, verb) {
            Ok(t) => t,
            Err(r) => return *r,
        };
        let writer = self
            .ledger
            .writer_owner(POST)
            .unwrap_or("fplined-CELL-POST")
            .to_owned();
        self.ledger.register_writer(POST, &writer);
        let receipt = match self.ledger.append_batch(
            POST,
            format!("effect-record-{seq}"),
            &writer,
            "m1-dev",
            self.stack_lock_digest,
            DurabilityClass::Durable,
            vec![delta],
            witnesses,
            Some(time),
        ) {
            Ok(b) => b,
            Err(e) => return self.reply_ledger_error(session, POST, verb, e),
        };
        let _ = self
            .supervisor
            .record_verified_commit(POST.as_str(), receipt.seq);
        let anchor = match self.finalize_idem_commit(
            session,
            POST.as_str(),
            verb,
            "",
            receipt.seq,
            Some(rec),
        ) {
            Ok(a) => a,
            Err(r) => return r,
        };
        self.reply_ok(verb, Some(anchor), data, human)
    }
}
