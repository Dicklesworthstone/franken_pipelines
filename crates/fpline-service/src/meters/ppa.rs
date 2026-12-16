//! A corrected ticket stays outside the effective vintage stream until
//! adoption. The source reservation, decision and signed difference share
//! the measurement ledger so restart needs no second mutable index.
use super::*;
use crate::idempotency::StoredIdempotencyRecord;
use fpline_automata::{ObligationLedger, m1_hooks};
use fpline_envelope::IdempotencyKey;
use fpline_ledger::{DeltaRecord, HeadWitness};
use fpline_runtime::storage::DurabilityClass;
use fpline_tariff::correction::Decision;
mod terms;
use terms::Rule;
pub(super) use terms::{Windows, windows};

const CELL: ContextId = ContextId::CellMeas;
const PREP: &str = "prover.ppa.prepare";
const COMMIT: &str = "meas.vintage.commit";
const CANDIDATE: &str = "meas.candidate.v1";
const RESERVE: &str = "meas.ppa.reserved.v1";
pub(super) const PREPARED: &str = "meas.ppa.prepared.v1";
const DISPUTED: &str = "meas.ppa.dispute.v1";
pub(super) const ADOPTED: &str = "meas.ppa.adopted.v1";
const BIND: &str = "meas.window.v1";
const ACTIVE: &str = "meas.vintage.v2";

#[derive(Clone, Copy)]
enum Fault {
    Invalid,
    Stale,
    Expired,
    Held,
    Late,
    Integrity,
    Changed,
}
type Checked<T> = Result<T, Fault>;
use Fault::{Changed, Held, Integrity, Invalid, Late, Stale};
fn field<'a>(m: &'a Map, k: &str) -> Checked<&'a str> {
    m.get(k)
        .and_then(J::as_str)
        .filter(|x| !x.is_empty())
        .ok_or(Invalid)
}
fn pm(day: &str) -> Checked<String> {
    let d = day.parse::<fpline_time::CivilDate>().map_err(|_| Invalid)?;
    if day != d.to_string() {
        return Err(Invalid);
    }
    Ok(format!("PM{}", day.get(..7).ok_or(Invalid)?))
}
fn metadata(d: &DeltaRecord) -> Checked<Map> {
    let J::Object(m) = json::parse(&d.payload).map_err(|_| Integrity)? else {
        return Err(Integrity);
    };
    Ok(m)
}
fn encode(m: &Map) -> Checked<Vec<u8>> {
    json::encode(&J::Object(m.clone())).map_err(|_| Integrity)
}
fn event(kind: &str, m: &Map) -> Checked<DeltaRecord> {
    Ok(DeltaRecord {
        subject: format!("ppa:{}", field(m, "source_vintage")?),
        kind: kind.into(),
        lane: "operator".into(),
        refs: vec![],
        cas_root: None,
        payload: encode(m)?,
    })
}

struct Proposal {
    data: Map,
    ticket: DeltaRecord,
    late: bool,
}

#[derive(Default)]
pub(super) struct Duties {
    pending: BTreeSet<String>,
    disputes: u64,
}
type ByTicket = BTreeMap<(String, String), Duties>;
impl Plan {
    fn rule(&self, point: &str, period: &str) -> Checked<&Rule> {
        self.corrections
            .get(&(point.into(), period.into()))
            .ok_or(Held)
    }
    pub(super) fn matches_history(&self, node: &ServiceNode) -> bool {
        node.ledger
            .batches_for(CELL)
            .iter()
            .flat_map(|b| &b.deltas)
            .filter(|d| matches!(d.kind.as_str(), BIND | RESERVE))
            .all(|d| {
                metadata(d)
                    .and_then(|m| {
                        let rule = self
                            .rule(field(&m, "point_or_meter")?, field(&m, "production_month")?)?;
                        Ok(field(&m, "window_pin")? == rule.pin.to_hex())
                    })
                    .unwrap_or(false)
            })
    }
}

impl Fault {
    fn details(self) -> (u16, &'static str, &'static str, ExitCode) {
        match self {
            Invalid => (
                201,
                "InvalidCorrection",
                "Supply the point, original production month, source vintage and predecessor, with a matching PPA key.",
                ExitCode::Usage,
            ),
            Stale => (
                561,
                "StaleAnchor",
                "Expected predecessor is no longer the effective ticket for this point and gas day.",
                ExitCode::Conflict,
            ),
            Fault::Expired => (
                206,
                "Stale",
                "Refresh expired meter verification before dependent use.",
                ExitCode::DomainLaw,
            ),
            Held => (
                201,
                "CorrectionHeld",
                "An admitted tariff and a resolved CCT cutoff are required.",
                ExitCode::DomainLaw,
            ),
            Late => (
                142,
                "CorrectionOutsideWindow",
                "The correction arrived after the tariff cutoff. Commercial dispute required.",
                ExitCode::DomainLaw,
            ),
            Integrity => (
                542,
                "CorrectionIntegrity",
                "Cannot verify the measurement evidence or correction history.",
                ExitCode::Degraded,
            ),
            Changed => (
                560,
                "KeyConflict",
                "This source identity already has a different body.",
                ExitCode::Conflict,
            ),
        }
    }
}
impl ServiceNode {
    fn refuse_ppa(&self, verb: &str, f: Fault) -> ServiceReply {
        let (code, name, why, exit) = f.details();
        self.reply_refusal(verb, code, name, why, exit, vec![])
    }
    fn rule(&self, point: &str, period: &str) -> Checked<&Rule> {
        self.meter_plan.as_ref().ok_or(Held)?.rule(point, period)
    }
    pub(super) fn allocation_window(
        &self,
        v: &MeasVintageDelta,
    ) -> Result<fpline_prover::allocation::Window, ReadError> {
        use fpline_prover::allocation::Window;
        // Legacy shadow PDA examples are explicitly hypothetical. A
        // governed simulation must resolve the original month first.
        if v.vintage == 0 || !matches!(self.sessions.active_world(), WorldId::Sim { .. }) {
            return Ok(Window::Open);
        }
        let point = v.point_id.strip_prefix("pt_syn_").ok_or(Support)?;
        let rule = self
            .rule(point, &pm(&v.gas_day).map_err(|_| GasDay)?)
            .map_err(|_| Support)?;
        match rule.window.decision(rule.at) {
            Decision::Open => Ok(Window::Open),
            Decision::Late => Ok(Window::Expired),
            Decision::Held => Err(Support),
        }
    }

    // Only a complete configured month can supply the period close.
    // Neither the caller's clock nor its status fields establish finality.
    pub(crate) fn provisional_meter_close(
        &self,
        session: &VerifiedSession,
        args: &Map,
        period: &str,
    ) -> Result<Option<(String, Map)>, ServiceReply> {
        use fpline_tariff::correction::Balance;
        const VERB: &str = "meas.close.commit";
        if !matches!(session.world, WorldId::Sim { .. }) {
            return Ok(None);
        }
        if let Err(e) = self
            .sessions
            .require_role(session, ServiceRoleCap::MeasurementAuthority)
        {
            return Err(self.reply_auth_err(VERB, &e));
        }
        let held = || self.refuse_ppa(VERB, Held);
        let system = field(args, "system").map_err(|_| held())?;
        let plan = self.meter_plan.as_ref().ok_or_else(held)?;
        let p = plan
            .periods
            .get(&(system.to_owned(), period.to_owned()))
            .ok_or_else(held)?;
        if p.days.len() < 28
            || ["physical_status", "settlement_status"].iter().any(|k| {
                args.get(*k)
                    .is_some_and(|v| v.as_str() != Some("provisional"))
            })
            || args.values().any(|v| v.as_str() == Some("finalized"))
        {
            return Err(held());
        }
        let head = self.ledger.head(CELL);
        let (_, tickets) = self.read_tickets(p, head.seq).map_err(|e| {
            self.refuse_ppa(
                VERB,
                match e {
                    Expired => Fault::Expired,
                    Evidence | Vintage => Integrity,
                    _ => Held,
                },
            )
        })?;
        let (_, digest) =
            measurement_identity(plan, system, period, &p.basis, tickets).map_err(|_| held())?;
        let month = format!("PM{period}");
        let mut rules = Map::new();
        let mut deadline = None;
        let mut obligations = ObligationLedger::new();
        self.replay_meter_duties(&mut obligations, head.seq)
            .map_err(|_| self.refuse_ppa(VERB, Integrity))?;
        let title_balanced = args.get("title_status").and_then(J::as_str) == Some("closed")
            && args.get("imbalance_mantissa").and_then(J::as_str) == Some("0");
        for point in &p.points {
            let id = point.strip_prefix("pt_syn_").ok_or_else(held)?;
            let rule = plan.rule(id, &month).map_err(|_| held())?;
            let close = rule
                .window
                .close(Balance {
                    digest,
                    now: rule.at,
                    verified_until: rule.verified_until,
                    superseded_by: None,
                    title_balanced,
                    adjustment_posted: false,
                    pending: !obligations.list(true).is_empty(),
                    disputed: obligations
                        .list(false)
                        .iter()
                        .any(|d| d.state == "disputed"),
                    settlement: None,
                })
                .map_err(|_| held())?;
            if !close.provisional_close {
                return Err(held());
            }
            let day = rule.window.last_submission_day().ok_or_else(held)?;
            deadline = Some(deadline.map_or(day, |previous| day.min(previous)));
            rules.insert(id.to_owned(), rule.describe());
        }
        let day = deadline.ok_or_else(held)?.to_string();
        if args
            .get("correction_deadline")
            .is_some_and(|v| v.as_str() != Some(day.as_str()))
        {
            return Err(held());
        }
        Ok(Some((
            day.clone(),
            Map::from([
                ("system".into(), J::string(system)),
                ("production_month".into(), J::string(month)),
                ("correction_deadline".into(), J::string(day)),
                ("ticket_cut".into(), J::unsigned(head.seq)),
                ("tickets_digest".into(), J::string(digest.to_hex())),
                ("windows".into(), J::Object(rules)),
                ("settlement_status".into(), J::string("provisional")),
                ("evidence_class".into(), J::string("synthetic")),
            ]),
        )))
    }

    pub(super) fn measurement_duties_at(&self, cap: u64) -> Result<ByTicket, ReadError> {
        let mut duties = ByTicket::new();
        if self
            .meter_plan
            .as_ref()
            .is_none_or(|p| p.corrections.is_empty())
        {
            return Ok(duties);
        }
        for d in self
            .ledger
            .batches_for(CELL)
            .iter()
            .take_while(|b| b.seq <= cap)
            .flat_map(|b| &b.deltas)
            .filter(|d| matches!(d.kind.as_str(), RESERVE | DISPUTED | ADOPTED))
        {
            let row = metadata(d).map_err(|_| Evidence)?;
            let point = field(&row, "point_or_meter").map_err(|_| Evidence)?;
            let day = field(&row, "gas_day").map_err(|_| Evidence)?;
            let duty = duties
                .entry((point.to_owned(), day.to_owned()))
                .or_default();
            if d.kind == RESERVE {
                if !duty.pending.insert(d.subject.clone()) {
                    return Err(Evidence);
                }
            } else {
                if !duty.pending.remove(&d.subject) {
                    return Err(Evidence);
                }
                duty.disputes += u64::from(d.kind == DISPUTED);
            }
        }
        Ok(duties)
    }

    pub(super) fn meter_window(
        &self,
        v: &MeasVintageDelta,
        duties: &ByTicket,
    ) -> Result<Option<J>, ReadError> {
        let Some(point) = v.point_id.strip_prefix("pt_syn_") else {
            return Ok(None);
        };
        let Ok(rule) = self.rule(point, &pm(&v.gas_day).map_err(|_| GasDay)?) else {
            return Ok(None);
        };
        if rule.at >= rule.verified_until {
            return Err(Expired);
        }
        let duty = duties.get(&(point.to_owned(), v.gas_day.clone()));
        let J::Object(mut out) = rule.describe() else {
            return Err(Evidence);
        };
        out.insert(
            "open_corrections".into(),
            J::unsigned(duty.map_or(0, |d| d.pending.len() as u64)),
        );
        out.insert(
            "commercial_disputes".into(),
            J::unsigned(duty.map_or(0, |d| d.disputes)),
        );
        Ok(Some(J::Object(out)))
    }

    fn current(&self, v: &MeasVintageDelta) -> Checked<Option<MeasVintageDelta>> {
        let mut last = None;
        for d in self
            .ledger
            .batches_for(CELL)
            .iter()
            .flat_map(|b| &b.deltas)
            .filter(|d| d.kind.starts_with("meas.vintage"))
        {
            let (entry, _) = MeasVintageDelta::decode_frame(&d.payload).map_err(|_| Integrity)?;
            if entry.point_id != v.point_id || entry.gas_day != v.gas_day {
                continue;
            }
            if entry.supersedes_vintage != last.as_ref().map(|p: &MeasVintageDelta| p.vintage)
                || entry.supersedes_vintage != entry.vintage.checked_sub(1)
                || d.cas_root != Some(entry.source_cas_digest)
                || d.subject != entry.vintage_subject()
            {
                return Err(Integrity);
            }
            last = Some(entry);
        }
        if let Some(prior) = &last {
            self.verify_meter_source(prior).map_err(|_| Integrity)?;
        }
        Ok(last)
    }
    fn record_for(&self, source: &str, kind: &str) -> Checked<Option<Map>> {
        let subject = format!("ppa:{source}");
        self.ledger
            .batches_for(CELL)
            .iter()
            .flat_map(|b| &b.deltas)
            .find(|d| d.kind == kind && d.subject == subject)
            .map(metadata)
            .transpose()
    }
    fn stage_data(&self, v: &MeasVintageDelta) -> Checked<(Map, bool)> {
        let month = pm(&v.gas_day)?;
        let point = v.point_id.strip_prefix("pt_syn_").ok_or(Invalid)?;
        let rule = self.rule(point, &month)?;
        if !self.meter_plan.as_ref().is_some_and(|p| {
            p.periods
                .values()
                .any(|p| p.points.contains(&v.point_id) && p.days.binary_search(&v.gas_day).is_ok())
        }) {
            return Err(Invalid);
        }
        if !v.claim_id.starts_with("clm_")
            || v.claim_id.len() <= 4
            || v.claim_id.len() > 128
            || !v
                .claim_id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
            || v.quantity.basis != rule.basis
            || v.quantity.kind != "Dth"
            || (!rule.signed && v.quantity.mantissa < 0)
        {
            return Err(Invalid);
        }
        self.verify_meter_source(v).map_err(|_| Integrity)?;
        let kind = if v.vintage == 0 { BIND } else { RESERVE };
        let mut data = Map::from([
            ("point_or_meter".into(), J::string(point)),
            ("point_id".into(), J::string(&v.point_id)),
            ("production_month".into(), J::string(&month)),
            ("gas_day".into(), J::string(&v.gas_day)),
            ("source_vintage".into(), J::string(&v.claim_id)),
            ("seq".into(), J::unsigned(self.ledger.head(CELL).seq + 1)),
            ("claim_id".into(), J::string(&v.claim_id)),
            ("vintage".into(), J::unsigned(u64::from(v.vintage))),
            ("cas_root".into(), J::string(v.source_cas_digest.to_hex())),
            ("window_pin".into(), J::string(rule.pin.to_hex())),
            ("correction_window".into(), rule.describe()),
            (
                "ticket_digest".into(),
                J::string(hash(&v.encode().map_err(|_| Invalid)?).to_hex()),
            ),
            (
                "status".into(),
                J::string(if kind == BIND {
                    "committed"
                } else {
                    "reserved"
                }),
            ),
        ]);
        if let Some(old) = self
            .record_for(&v.claim_id, BIND)?
            .or(self.record_for(&v.claim_id, RESERVE)?)
        {
            if old.get("ticket_digest") != data.get("ticket_digest") {
                return Err(Changed);
            }
            return Ok((old, true));
        }
        let prior = self.current(v)?;
        if v.supersedes_vintage != prior.as_ref().map(|p| p.vintage) {
            return Err(Stale);
        }
        if let Some(previous) = prior {
            data.insert("expect_predecessor".into(), J::string(previous.claim_id));
            data.insert(
                "obligation".into(),
                J::string(format!("ppa:{}", v.claim_id)),
            );
            m1_hooks::reserve_correction(
                &mut ObligationLedger::new(),
                &v.claim_id,
                self.ledger.head(CELL).seq + 1,
                v.source_cas_digest,
                rule.window.deadlines().map(|d| d.submit_before),
            )
            .map_err(|_| Integrity)?;
        }
        Ok((data, false))
    }
    pub(crate) fn stage_measurement(
        &mut self,
        session: &VerifiedSession,
        v: MeasVintageDelta,
        mut delta: DeltaRecord,
        witnesses: Vec<HeadWitness>,
        writer: &str,
    ) -> ServiceReply {
        if let Err(e) = self
            .sessions
            .require_role(session, ServiceRoleCap::MeasurementAuthority)
        {
            return self.reply_auth_err(COMMIT, &e);
        }
        if writer != "fplined-CELL-MEAS" {
            return self.reply_refusal(
                COMMIT,
                306,
                "RoleNotHeld",
                "A measurement writer is required.",
                ExitCode::Authorization,
                vec![],
            );
        }
        let data = match self.stage_data(&v) {
            Err(e) => return self.refuse_ppa(COMMIT, e),
            Ok((old, true)) => {
                return self.reply_ok_latest(
                    COMMIT,
                    old,
                    "Previously received meter source.".into(),
                );
            }
            Ok((data, false)) => data,
        };
        let kind = if v.vintage == 0 {
            BIND
        } else {
            delta.kind = CANDIDATE.into();
            delta.subject = format!("candidate:{}", v.claim_id);
            RESERVE
        };
        let meta = match event(kind, &data) {
            Ok(d) => d,
            Err(e) => return self.refuse_ppa(COMMIT, e),
        };
        self.write_correction(session, COMMIT, data, vec![delta, meta], witnesses, None)
    }

    /// Replay duties from the very same batches as the measured tickets.
    /// A historical query must cap both the reservations and their resolutions.
    pub(crate) fn replay_meter_duties(
        &self,
        ledger: &mut ObligationLedger,
        cap: u64,
    ) -> Result<BTreeSet<String>, &'static str> {
        let mut ids = BTreeSet::new();
        for batch in self
            .ledger
            .batches_for(CELL)
            .iter()
            .take_while(|b| b.seq <= cap)
        {
            for d in batch
                .deltas
                .iter()
                .filter(|d| matches!(d.kind.as_str(), RESERVE | ADOPTED | DISPUTED))
            {
                let data = metadata(d).map_err(|_| "malformed correction")?;
                let read = |k| field(&data, k).map_err(|_| "missing measurement evidence");
                let source = read("source_vintage")?;
                let rule = self
                    .rule(read("point_or_meter")?, read("production_month")?)
                    .map_err(|_| "missing tariff")?;
                if read("window_pin")? != rule.pin.to_hex() || d.subject != format!("ppa:{source}")
                {
                    return Err("window or source mismatch");
                }
                if d.kind == RESERVE {
                    let root =
                        Digest::parse_hex(read("cas_root")?).map_err(|_| "bad measurement root")?;
                    let ticket = batch
                        .deltas
                        .iter()
                        .find(|x| x.kind == CANDIDATE && x.cas_root == Some(root))
                        .ok_or("unbound reservation")?;
                    if hash(&ticket.payload).to_hex() != read("ticket_digest")?
                        || !ids.insert(d.subject.clone())
                    {
                        return Err("duplicate or mismatched reservation");
                    }
                    m1_hooks::reserve_correction(
                        ledger,
                        source,
                        batch.seq,
                        root,
                        rule.window.deadlines().map(|x| x.submit_before),
                    )
                } else {
                    let ticket = Digest::parse_hex(read("ticket_digest")?)
                        .map_err(|_| "bad source digest")?;
                    if d.kind == ADOPTED
                        && !batch
                            .deltas
                            .iter()
                            .any(|x| x.kind == ACTIVE && hash(&x.payload) == ticket)
                    {
                        return Err("unbound adoption");
                    }
                    m1_hooks::settle_correction(
                        ledger,
                        source,
                        batch.seq,
                        ticket,
                        d.kind == DISPUTED,
                    )
                }
                .map_err(|_| "invalid OB-PPA transition")?;
            }
        }
        ledger
            .verify_conservation()
            .map_err(|_| "OB-PPA conservation failed")?;
        Ok(ids)
    }

    fn identity<'a>(&self, args: &'a Map, key: Option<&str>) -> Checked<&'a str> {
        if args.len() != 4 {
            return Err(Invalid);
        }
        let point = field(args, "point_or_meter")?;
        let month = field(args, "production_month")?;
        let source = field(args, "source_vintage")?;
        field(args, "expect_predecessor")?;
        let rule = self.rule(point, month)?;
        if let Some(raw) = key {
            let k = IdempotencyKey::parse(raw).map_err(|_| Invalid)?;
            if k.family() != "ppa"
                || k.scope() != rule.scope
                || k.subject() != format!("{point}.{source}")
                || k.time_coordinate() != month
                || k.world() != self.sessions.active_world()
            {
                return Err(Invalid);
            }
        }
        Ok(source)
    }

    fn proposal(&self, args: &Map) -> Checked<Proposal> {
        let source = field(args, "source_vintage")?;
        let point = field(args, "point_or_meter")?;
        let month = field(args, "production_month")?;
        let predecessor = field(args, "expect_predecessor")?;
        let rule = self.rule(point, month)?;
        let (b, d) = self
            .ledger
            .batches_for(CELL)
            .iter()
            .find_map(|b| {
                b.deltas
                    .iter()
                    .find(|d| d.kind == CANDIDATE && d.subject == format!("candidate:{source}"))
                    .map(|d| (b, d))
            })
            .ok_or(Invalid)?;
        let reserve = b
            .deltas
            .iter()
            .find(|d| d.kind == RESERVE)
            .ok_or(Integrity)?;
        let mut data = metadata(reserve)?;
        let (v, _) = MeasVintageDelta::decode_frame(&d.payload).map_err(|_| Integrity)?;
        if v.claim_id != source
            || v.point_id.strip_prefix("pt_syn_") != Some(point)
            || pm(&v.gas_day)? != month
        {
            return Err(Invalid);
        }
        if d.cas_root != Some(v.source_cas_digest)
            || field(&data, "window_pin")? != rule.pin.to_hex()
            || field(&data, "ticket_digest")? != hash(&d.payload).to_hex()
        {
            return Err(Integrity);
        }
        self.verify_meter_source(&v).map_err(|_| Integrity)?;
        let prior = self.current(&v)?.ok_or(Stale)?;
        if prior.claim_id != predecessor
            || field(&data, "expect_predecessor")? != predecessor
            || Some(prior.vintage) != v.supersedes_vintage
        {
            return Err(Stale);
        }
        let late = match rule.window.decision(rule.at) {
            Decision::Held => return Err(Held),
            Decision::Open => false,
            Decision::Late => true,
        };
        if !late && rule.at >= rule.verified_until {
            return Err(Fault::Expired);
        }
        let amount = |ticket: &MeasVintageDelta| {
            let q = &ticket.quantity;
            if q.basis != rule.basis || q.kind != "Dth" || q.currency.is_some() {
                return Err(Invalid);
            }
            Q::from_decimal(q.mantissa, q.scale).map_err(|_| Invalid)
        };
        let diff = amount(&v)?
            .checked_sub(amount(&prior)?)
            .map_err(|_| Invalid)?;
        let mut ob = ObligationLedger::new();
        m1_hooks::reserve_correction(
            &mut ob,
            source,
            b.seq,
            v.source_cas_digest,
            rule.window.deadlines().map(|d| d.submit_before),
        )
        .map_err(|_| Integrity)?;
        m1_hooks::settle_correction(
            &mut ob,
            source,
            self.ledger.head(CELL).seq + 1,
            hash(&d.payload),
            late,
        )
        .map_err(|_| Integrity)?;
        data.insert(
            "predecessor_root".into(),
            J::string(prior.source_cas_digest.to_hex()),
        );
        data.insert("source_seq".into(), J::unsigned(b.seq));
        data.insert(
            "delta_dth".into(),
            if late { J::Null } else { quantity(diff) },
        );
        data.insert(
            "status".into(),
            J::string(if late {
                "commercial_dispute"
            } else {
                "prepared"
            }),
        );
        data.insert(
            "ppa_ref".into(),
            J::string(format!("ppa_{}", hash(&encode(&data)?).to_hex())),
        );
        let mut ticket = d.clone();
        ticket.subject = v.vintage_subject();
        ticket.kind = ACTIVE.into();
        Ok(Proposal { data, ticket, late })
    }

    fn previous(&self, args: &Map) -> Checked<Option<Map>> {
        let source = field(args, "source_vintage")?;
        for kind in [DISPUTED, PREPARED] {
            if let Some(mut old) = self.record_for(source, kind)? {
                if !args.iter().all(|(k, v)| old.get(k) == Some(v)) {
                    return Err(Stale);
                }
                if kind == DISPUTED {
                    return Err(Late);
                }
                old.retain(|k, _| !k.starts_with("_idem_"));
                return Ok(Some(old));
            }
        }
        Ok(None)
    }

    pub(crate) fn check_ppa(
        &self,
        session: &VerifiedSession,
        verb: &str,
        args: &Map,
        key: Option<&str>,
    ) -> ServiceReply {
        if let Err(e) = self
            .sessions
            .require_role(session, ServiceRoleCap::MeasurementAuthority)
        {
            return self.reply_auth_err(verb, &e);
        }
        let result = self
            .identity(args, key)
            .and_then(|_| self.previous(args))
            .and_then(|old| {
                if let Some(d) = old {
                    return Ok(d);
                }
                let proposal = self.proposal(args)?;
                if proposal.late {
                    return Err(Late);
                }
                Ok(proposal.data)
            });
        self.finish_ppa_check(session, verb, args, key, result.map_err(Fault::details))
    }

    fn replay_ppa(&mut self, session: &VerifiedSession, mut data: Map) -> ServiceReply {
        let anchor = match self.flush_replay_durability(session, Some(CELL.as_str()), PREP) {
            Ok(a) => a,
            Err(r) => return r,
        };
        if data.get("status").and_then(J::as_str) == Some("commercial_dispute") {
            return self.refuse_ppa(PREP, Late);
        }
        data.insert("status".into(), J::string("already_prepared"));
        self.reply_ok(PREP, anchor, data, "Previously prepared correction.".into())
    }

    pub(crate) fn prepare_ppa(
        &mut self,
        session: &VerifiedSession,
        args: &Map,
        key: Option<&str>,
    ) -> ServiceReply {
        if let Err(e) = self
            .sessions
            .require_role(session, ServiceRoleCap::MeasurementAuthority)
        {
            return self.reply_auth_err(PREP, &e);
        }
        let (canonical, key, request_digest) = match self.check_required_keyed(
            session,
            Some(CELL.as_str()),
            PREP,
            "ppa",
            args,
            key,
            "Changed correction request.",
        ) {
            Err(r) => return r,
            Ok(Err((_, rec))) => {
                let Ok(J::Object(data)) = json::parse(rec.outcome_json.as_bytes()) else {
                    return self.refuse_ppa(PREP, Integrity);
                };
                return self.replay_ppa(session, data);
            }
            Ok(Ok(k)) => k,
        };
        match self
            .identity(args, Some(&canonical))
            .and_then(|_| self.previous(args))
        {
            Ok(Some(d)) => return self.replay_ppa(session, d),
            Err(e) => return self.refuse_ppa(PREP, e),
            Ok(None) => (),
        }
        let Proposal { mut data, late, .. } = match self.proposal(args) {
            Ok(p) => p,
            Err(e) => return self.refuse_ppa(PREP, e),
        };
        data.insert("seq".into(), J::unsigned(self.ledger.head(CELL).seq + 1));
        let Ok(outcome_json) =
            encode(&data).and_then(|bytes| String::from_utf8(bytes).map_err(|_| Integrity))
        else {
            return self.refuse_ppa(PREP, Integrity);
        };
        let Ok(status_ref) = field(&data, "ppa_ref").map(str::to_owned) else {
            return self.refuse_ppa(PREP, Integrity);
        };
        let rec = StoredIdempotencyRecord {
            key,
            request_digest,
            origin_principal: session.principal_id.clone(),
            status_ref,
            outcome_json,
        };
        if self.idempotency.check_capacity(rec.clone()).is_err() {
            return self.refuse_ppa(PREP, Integrity);
        }
        let mut body = data.clone();
        crate::daemon::insert_idem_fields(
            &mut body,
            &rec.key,
            &rec.request_digest,
            &rec.origin_principal,
            &rec.status_ref,
            Some(&rec.outcome_json),
        );
        let Ok(d) = event(if late { DISPUTED } else { PREPARED }, &body) else {
            return self.refuse_ppa(PREP, Integrity);
        };
        self.write_correction(session, PREP, data, vec![d], vec![], Some(rec))
    }

    pub(crate) fn adopt_ppa(
        &mut self,
        session: &VerifiedSession,
        args: &Map,
        key: Option<&str>,
    ) -> ServiceReply {
        if let Err(e) = self
            .sessions
            .require_role(session, ServiceRoleCap::MeasurementAuthority)
        {
            return self.reply_auth_err(COMMIT, &e);
        }
        let Ok(reference) = field(args, "ppa_ref") else {
            return self.refuse_ppa(COMMIT, Invalid);
        };
        if key.is_some() || args.len() != 1 {
            return self.refuse_ppa(COMMIT, Invalid);
        }
        let mut request = None;
        for d in self
            .ledger
            .batches_for(CELL)
            .iter()
            .flat_map(|b| &b.deltas)
            .filter(|d| matches!(d.kind.as_str(), PREPARED | ADOPTED))
        {
            let Ok(mut body) = metadata(d) else {
                return self.refuse_ppa(COMMIT, Integrity);
            };
            if field(&body, "ppa_ref").ok() != Some(reference) {
                continue;
            }
            if d.kind == ADOPTED {
                body.insert("status".into(), J::string("already_adopted"));
                return self.reply_ok_latest(COMMIT, body, "Correction already adopted.".into());
            }
            body.retain(|k, _| {
                matches!(
                    k.as_str(),
                    "point_or_meter" | "production_month" | "source_vintage" | "expect_predecessor"
                )
            });
            request = Some(body);
        }
        let Some(request) = request else {
            return self.refuse_ppa(COMMIT, Invalid);
        };
        let Proposal {
            mut data,
            ticket,
            late,
        } = match self.proposal(&request) {
            Ok(p) => p,
            Err(e) => return self.refuse_ppa(COMMIT, e),
        };
        if late || field(&data, "ppa_ref").ok() != Some(reference) {
            return self.refuse_ppa(COMMIT, Integrity);
        }
        data.insert("status".into(), J::string("adopted"));
        data.insert("seq".into(), J::unsigned(self.ledger.head(CELL).seq + 1));
        let Ok(d) = event(ADOPTED, &data) else {
            return self.refuse_ppa(COMMIT, Integrity);
        };
        self.write_correction(session, COMMIT, data, vec![ticket, d], vec![], None)
    }

    fn write_correction(
        &mut self,
        session: &VerifiedSession,
        verb: &str,
        mut data: Map,
        deltas: Vec<DeltaRecord>,
        mut witnesses: Vec<HeadWitness>,
        idem: Option<StoredIdempotencyRecord>,
    ) -> ServiceReply {
        let head = self.ledger.head(CELL);
        witnesses.push(HeadWitness {
            context: CELL,
            subject: "*".into(),
            expected_digest: head.digest,
            expected_seq: head.seq,
        });
        let time = match self.record_time_for_write(session, CELL, verb) {
            Ok(t) => t,
            Err(r) => return *r,
        };
        let writer = "fplined-CELL-MEAS";
        self.ledger.register_writer(CELL, writer);
        let receipt = match self.ledger.append_batch(
            CELL,
            format!("meter-correction-{}", head.seq + 1),
            writer,
            "m1-dev",
            self.stack_lock_digest,
            DurabilityClass::Durable,
            deltas,
            witnesses,
            Some(time),
        ) {
            Ok(r) => r,
            Err(e) => return self.reply_ledger_error(session, CELL, verb, e),
        };
        let _ = self
            .supervisor
            .record_verified_commit(CELL.as_str(), receipt.seq);
        let Some(b) = self.ledger.batches_for(CELL).last() else {
            return self.refuse_ppa(verb, Integrity);
        };
        // Retain the key even if a derived projection needs rebuilding.
        if let Some(rec) = idem.as_ref() {
            self.idempotency.record_committed_in_memory(rec.clone());
        }
        let projected = self
            .project_context_batch(b)
            .and_then(|p| self.projection.apply_batch(&p));
        if let Err(e) = projected {
            self.projection.begin_rebuild(e.to_string());
            return self.reply_refusal(
                verb,
                541,
                "ProjectionRebuilding",
                &e.to_string(),
                ExitCode::Degraded,
                vec![],
            );
        }
        let anchor =
            match self.finalize_idem_commit(session, CELL.as_str(), verb, "", receipt.seq, idem) {
                Ok(a) => a,
                Err(r) => return r,
            };
        let cut = fpline_projection::ProjectionCut::from_heads(
            anchor.clone(),
            self.projection.high_water_marks(),
        );
        if let Err(e) = self.projection.seal_cut(cut) {
            self.projection.begin_rebuild(e.to_string());
            return self.reply_refusal(
                verb,
                541,
                "ProjectionRebuilding",
                &e.to_string(),
                ExitCode::Degraded,
                vec![],
            );
        }
        if data.get("status").and_then(J::as_str) == Some("commercial_dispute") {
            return self.refuse_ppa(verb, Late);
        }
        data.insert("seq".into(), J::unsigned(receipt.seq));
        self.reply_ok(
            verb,
            Some(anchor),
            data,
            format!("Recorded measurement decision at sequence {}.", receipt.seq),
        )
    }
}
