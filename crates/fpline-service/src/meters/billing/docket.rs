//! Rebuild the preparer's view from the same immutable POST records that
//! drive tariff calculation. Never join an approver queue or issue a token.
use super::*;
use crate::daemon::{request_fingerprint, scoped_idem_key};
use fpline_authz::{
    RoleKind,
    effect::{Event, Phase},
};

const WITHDRAW_VERB: &str = "effect.withdraw";

pub(super) fn identity(
    world: &WorldId,
    kind: &str,
    who: &str,
    key: &str,
    root: Digest,
    request: &str,
) -> Result<Effect> {
    let role = match kind {
        BILL => RoleKind::BillingIssuer,
        TRACK => RoleKind::TrackerFiler,
        _ if batch::FAMILIES.iter().any(|f| f.kind == kind) => RoleKind::Scheduler,
        _ => return Err(Refusal(542)),
    };
    Effect::prepare(
        world,
        role,
        who,
        key,
        root,
        Digest::parse_hex(request).map_err(|_| Refusal(542))?,
    )
    .map_err(|_| Refusal(542))
}

pub(super) fn describe(data: &mut Map, effect: &Effect) {
    data.insert("effect_id".into(), J::string(effect.id()));
    data.insert(
        "effect_digest".into(),
        J::string(effect.digest().to_string()),
    );
}

pub(super) struct Entry {
    pub(super) data: Map,
    pub(super) effect: Effect,
    key: IdempotencyKey,
    principal: String,
    withdrawal: Option<Map>,
}

impl Entry {
    fn role(&self) -> ServiceRoleCap {
        match self.key.family() {
            "bill" => ServiceRoleCap::BillingIssuer,
            "trueup" => ServiceRoleCap::TrackerFiler,
            _ => ServiceRoleCap::Scheduler,
        }
    }

    fn visible(&self, session: &VerifiedSession) -> bool {
        self.principal == session.principal_id && session.roles.contains(&self.role())
    }

    fn successor(&self, key: Option<&IdempotencyKey>, previous: Option<&str>) -> Result<String> {
        if self.effect.phase() != Phase::Withdrawn
            || previous != Some(&self.key.to_string())
            || key.is_some_and(|k| self.key.generation().checked_add(1) != Some(k.generation()))
        {
            return Err(Refusal(561));
        }
        Ok(self.effect.id())
    }
}

pub(super) enum Admission<'a> {
    New(Option<String>),
    Replay(&'a Entry),
}

#[derive(Default)]
pub(super) struct Journal {
    entries: Vec<Entry>,
    latest: BTreeMap<String, usize>,
    by_key: BTreeMap<String, usize>,
    by_id: BTreeMap<String, usize>,
    // Only pending references. A first adjustment cites its base twice
    // (original and prior), so count each dependent entry just once.
    dependents: BTreeMap<String, BTreeSet<usize>>,
}

impl Journal {
    // A Books projection must cover the entire selected population. Reject
    // mixed principals instead of silently dropping another operator's bills.
    pub(super) fn check_owner(&self, system: &str, month: &str, principal: &str) -> Result<()> {
        if self.entries.iter().any(|e| {
            e.effect.phase().pending()
                && e.key.scope() == system
                && e.key.time_coordinate() == month
                && e.principal != principal
        }) {
            return Err(Refusal(305));
        }
        Ok(())
    }

    pub(super) fn pending<'a>(&'a self, kind: &'a str) -> impl Iterator<Item = &'a Map> {
        self.entries
            .iter()
            .filter(move |e| {
                e.effect.phase().pending()
                    && matches!((kind, e.key.family()), (BILL, "bill") | (TRACK, "trueup"))
            })
            .map(|e| &e.data)
    }

    /// The preparation this caller still has pending in one slot.
    pub(super) fn held(&self, session: &VerifiedSession, slot: &str) -> Option<&Effect> {
        let entry = &self.entries[*self.latest.get(slot)?];
        (entry.visible(session) && entry.effect.phase().pending()).then_some(&entry.effect)
    }

    pub(super) fn admit(
        &self,
        session: &VerifiedSession,
        slot: &str,
        key: Option<&str>,
        request: &str,
        previous: Option<&J>,
    ) -> Result<Admission<'_>> {
        let key = key
            .map(|k| IdempotencyKey::parse(k).map_err(|_| Refusal(201)))
            .transpose()?;
        let exact = key.as_ref().and_then(|k| self.by_key.get(&k.to_string()));
        let Some(&index) = exact.or_else(|| self.latest.get(slot)) else {
            if previous.is_some() || key.is_some_and(|k| k.generation() != 0) {
                return Err(Refusal(561));
            }
            return Ok(Admission::New(None));
        };
        let old = &self.entries[index];
        if !old.visible(session) {
            return Err(Refusal(201));
        }
        if exact.is_some() || old.effect.phase().pending() {
            if field(&old.data, "request_digest")? != request {
                return Err(Refusal(560));
            }
            return Ok(Admission::Replay(old));
        }
        old.successor(key.as_ref(), previous.and_then(J::as_str))
            .map(|id| Admission::New(Some(id)))
    }

    fn dependencies(data: &Map) -> Result<BTreeSet<&str>> {
        ["true_up_ref", "adjustment_of", "prior_bill"]
            .into_iter()
            .filter(|name| data.contains_key(*name))
            .map(|name| field(data, name))
            .collect()
    }

    // Reconstruct the original wire body from the admitted coordinates.
    // This binds the retained idempotency fingerprint as well as the CAS root.
    fn bind(
        &mut self,
        kind: &str,
        data: Map,
        principal: String,
        key: IdempotencyKey,
        root: Digest,
        request: &str,
    ) -> Result<()> {
        let slot = field(&data, "slot")?;
        let system = field(&data, "system")?;
        let liquids = batch::FAMILIES.iter().find(|f| f.kind == kind);
        let period = match liquids {
            Some(f) => format!("NM{}", field(&data, f.month)?),
            None => field(&data, "production_month")?.to_owned(),
        };
        let (family, verb, subject, mut body) = if let Some(f) = liquids {
            let segment = field(&data, "segment")?;
            let body = Map::from([
                ("seg".into(), J::string(segment)),
                (f.month.into(), J::string(field(&data, f.month)?)),
            ]);
            (f.name, f.verb, segment.to_owned(), body)
        } else if kind == BILL {
            let agreement = field(&data, "agreement")?;
            let mut body = Map::from([
                ("system".into(), J::string(system)),
                ("shipper".into(), J::string(field(&data, "shipper")?)),
                ("agreement".into(), J::string(agreement)),
                ("month".into(), J::string(&period)),
            ]);
            let subject = if data.contains_key("adjustment_of") {
                let source = field(&data, "source_vintage")?;
                body.insert("source_vintage".into(), J::string(source));
                body.insert(
                    "adjustment_of".into(),
                    J::string(field(&data, "adjustment_of")?),
                );
                format!("{agreement}.ppa.{source}")
            } else {
                agreement.to_owned()
            };
            ("bill", "tariff.bill.prepare", subject, body)
        } else {
            let tracker = field(&data, "tracker")?;
            (
                "trueup",
                "tariff.true_up.prepare",
                tracker.to_owned(),
                Map::from([
                    ("trk".into(), J::string(tracker)),
                    ("period".into(), J::string(&period)),
                ]),
            )
        };
        if key.family() != family
            || key.subject() != subject
            || key.time_coordinate() != period
            || key.scope() != system
            || slot != format!("{family}:{system}:{subject}:{period}")
        {
            return Err(Refusal(542));
        }
        if let Some(&index) = self.latest.get(slot) {
            let old = &self.entries[index];
            let previous = old.key.to_string();
            if old.principal != principal
                || old.successor(Some(&key), Some(&previous))? != field(&data, "supersedes_effect")?
            {
                return Err(Refusal(542));
            }
            body.insert("supersede".into(), J::string(previous));
        } else if data.contains_key("supersedes_effect") {
            return Err(Refusal(542));
        }
        if request_fingerprint(&principal, verb, &body).map_err(|_| Refusal(542))? != request
            || hash(&encode(&body)?).to_hex() != field(&data, "request_digest")?
        {
            return Err(Refusal(542));
        }
        let effect = identity(
            key.world(),
            kind,
            &principal,
            &key.to_string(),
            root,
            request,
        )?;
        let index = self.entries.len();
        for parent in Self::dependencies(&data)? {
            self.dependents
                .get_mut(parent)
                .ok_or(Refusal(542))?
                .insert(index);
        }
        let reference = field(&data, "reference")?;
        if self
            .dependents
            .insert(reference.to_owned(), BTreeSet::new())
            .is_some()
        {
            return Err(Refusal(542));
        }
        if self.by_key.insert(key.to_string(), index).is_some()
            || self.by_id.insert(effect.id(), index).is_some()
        {
            return Err(Refusal(542));
        }
        self.latest.insert(slot.to_owned(), index);
        self.entries.push(Entry {
            data,
            effect,
            principal,
            key,
            withdrawal: None,
        });
        Ok(())
    }

    fn target(&self, session: &VerifiedSession, target: &str) -> Result<&Entry> {
        let index = if target.starts_with("fpline1:") {
            let parsed = IdempotencyKey::parse(target).map_err(|_| Refusal(201))?;
            if parsed.world() != &session.world {
                return Err(Refusal(305));
            }
            self.by_key.get(target)
        } else {
            self.by_id.get(target)
        };
        index
            .map(|&i| &self.entries[i])
            .filter(|e| e.visible(session))
            .ok_or(Refusal(201))
    }

    fn transition(
        &mut self,
        principal: &str,
        id: &str,
        digest: &str,
        key: Option<&IdempotencyKey>,
    ) -> Result<Map> {
        let &index = self.by_id.get(id).ok_or(Refusal(201))?;
        let target = &self.entries[index];
        if target.principal != principal {
            return Err(Refusal(201));
        }
        if key.is_some_and(|k| {
            k.family() != "withdraw"
                || k.scope() != target.key.scope()
                || k.subject() != id
                || k.time_coordinate() != "NT"
                || k.generation() != 0
                || k.world() != target.key.world()
        }) {
            return Err(Refusal(103));
        }
        let reference = field(&target.data, "reference")?;
        if !self
            .dependents
            .get(reference)
            .is_some_and(BTreeSet::is_empty)
        {
            return Err(Refusal(561));
        }
        let target = &mut self.entries[index];
        let world = target.key.world();
        target
            .effect
            .apply_record(
                world,
                digest.parse().map_err(|_| Refusal(561))?,
                Event::Withdraw,
            )
            .map_err(|e| Refusal(e.code()))?;
        let mut data = Map::from([
            ("slot".into(), J::string(format!("withdraw:{id}"))),
            ("world".into(), J::string(world.to_string())),
            ("reference".into(), J::string(id)),
            ("status".into(), J::string("withdrawn")),
        ]);
        describe(&mut data, &target.effect);
        self.dependents.remove(field(&target.data, "reference")?);
        for parent in Self::dependencies(&target.data)? {
            if !self
                .dependents
                .get_mut(parent)
                .ok_or(Refusal(542))?
                .remove(&index)
            {
                return Err(Refusal(542));
            }
        }
        Ok(data)
    }
}

// Cache only within one read, at one retained ledger cut. A tracker, its
// bills and every adjustment may cite the same agreement and month.
struct Witness {
    root: String,
    cut: u64,
    last_adoption: u64,
}
type Witnesses = BTreeMap<(String, String), Witness>;

impl ServiceNode {
    pub(super) fn effect_journal(&self) -> Result<Journal> {
        self.effect_journal_at(u64::MAX)
    }

    pub(super) fn effect_journal_at(&self, cap: u64) -> Result<Journal> {
        self.read_journal(cap).map_err(|_| Refusal(542))
    }

    fn read_journal(&self, cap: u64) -> Result<Journal> {
        let world = self.sessions.active_world();
        let mut journal = Journal::default();
        for batch in self.ledger.batches_for(POST) {
            if batch.seq > cap {
                break;
            }
            for d in &batch.deltas {
                if !matches!(d.kind.as_str(), BILL | TRACK | WITHDRAW)
                    && !batch::FAMILIES.iter().any(|f| f.kind == d.kind)
                {
                    continue;
                }
                let mut data = object(&d.payload)?;
                let who = field(&data, "_idem_principal")?.to_owned();
                let scope = scoped_idem_key(world, &who, "");
                let raw = field(&data, "_idem_key")?
                    .strip_prefix(&scope)
                    .ok_or(Refusal(542))?;
                let key = IdempotencyKey::parse(raw).map_err(|_| Refusal(542))?;
                let request = field(&data, "_idem_req_digest")?.to_owned();
                let outcome = object(field(&data, "_idem_outcome")?.as_bytes())?;
                if field(&data, "_idem_status_ref")? != field(&data, "reference")?
                    || key.world() != world
                    || field(&data, "world")? != world.to_string()
                    || field(&data, "slot")? != d.subject
                    || integer(&data, "seq")? != batch.seq
                {
                    return Err(Refusal(542));
                }
                data.retain(|k, _| !k.starts_with("_idem_"));
                let root = d.cas_root.ok_or(Refusal(542))?;
                let (_, bytes) = self.cas.get_verified(root).map_err(|_| Refusal(542))?;
                if bytes != encode(&data)? {
                    return Err(Refusal(542));
                }
                data.insert("cas_root".into(), J::string(root.to_hex()));
                if data != outcome {
                    return Err(Refusal(542));
                }
                if d.kind == WITHDRAW {
                    let id = field(&data, "effect_id")?.to_owned();
                    let digest = field(&data, "effect_digest")?;
                    let body = Map::from([
                        ("target".into(), J::string(&id)),
                        ("expect_digest".into(), J::string(digest)),
                    ]);
                    let mut expected = journal.transition(&who, &id, digest, Some(&key))?;
                    expected.insert("seq".into(), J::unsigned(batch.seq));
                    expected.insert("cas_root".into(), J::string(root.to_hex()));
                    if expected != data
                        || request_fingerprint(&who, WITHDRAW_VERB, &body)
                            .map_err(|_| Refusal(542))?
                            != request
                    {
                        return Err(Refusal(542));
                    }
                    let &index = journal.by_id.get(&id).ok_or(Refusal(542))?;
                    journal.entries[index].withdrawal = Some(data);
                } else {
                    journal.bind(&d.kind, data, who, key, root, &request)?;
                }
            }
        }
        Ok(journal)
    }

    fn witness_change(&self, entry: &Entry, witnesses: &mut Witnesses) -> Result<u64> {
        if batch::FAMILIES.iter().any(|f| f.name == entry.key.family()) {
            // The pinned plan is the only evidence, and no other plan can open this directory.
            let made_from = field(&entry.data, "plan_digest")?;
            return self
                .liquids_plan
                .as_ref()
                .filter(|p| p.digest().to_hex() == made_from)
                .map(|_| 0)
                .ok_or(Refusal(542));
        }
        let p = self.meter_plan.as_ref().ok_or(Refusal(542))?;
        let month = entry.key.time_coordinate();
        let mut latest = 0;
        let mut observe = |id: &str, expected: &str, cut: Option<u64>| -> Result<()> {
            let witness = match witnesses.entry((id.to_owned(), month.to_owned())) {
                std::collections::btree_map::Entry::Occupied(e) => e.into_mut(),
                std::collections::btree_map::Entry::Vacant(e) => {
                    let agreement = p.billing.agreements.get(e.key()).ok_or(Refusal(542))?;
                    let (close, changes) = self.closed_input(agreement, month)?;
                    e.insert(Witness {
                        root: close.root.to_hex(),
                        cut: close.cut,
                        last_adoption: changes.last().map_or(0, |a| a.seq),
                    })
                }
            };
            if witness.root != expected {
                return Err(Refusal(542));
            }
            if witness.last_adoption > cut.unwrap_or(witness.cut) {
                latest = latest.max(witness.last_adoption);
            }
            Ok(())
        };
        let m = &entry.data;
        if entry.key.family() == "bill" {
            observe(
                field(m, "agreement")?,
                field(m, "close_root")?,
                Some(integer(m, "meter_cut")?),
            )?;
        } else {
            let Some(J::Object(closes)) = m.get("agreement_closes") else {
                return Err(Refusal(542));
            };
            for (id, root) in closes {
                observe(id, root.as_str().ok_or(Refusal(542))?, None)?;
            }
        }
        Ok(latest)
    }

    fn docket_read(&self, session: &VerifiedSession, verb: &str, args: &Map) -> Result<Map> {
        let journal = self.effect_journal()?;
        let mut witnesses = Witnesses::new();
        if verb == "effect.status" {
            if args.len() != 1 {
                return Err(Refusal(201));
            }
            let entry = journal.target(session, field(args, "target")?)?;
            let mut data = entry.summary(self.witness_change(entry, &mut witnesses)? > 0)?;
            data.insert("preparation_root".into(), entry.data["cas_root"].clone());
            if let Some(w) = &entry.withdrawal {
                data.insert("withdrawal_root".into(), w["cas_root"].clone());
            }
            if let Some(previous) = entry.data.get("supersedes_effect") {
                data.insert("supersedes_effect".into(), previous.clone());
            }
            return Ok(data);
        }
        if args.get("awaiting_release") != Some(&J::Bool(true))
            || args
                .keys()
                .any(|k| !matches!(k.as_str(), "awaiting_release" | "family" | "since"))
        {
            return Err(Refusal(201));
        }
        let family = args
            .get("family")
            .map(|_| field(args, "family"))
            .transpose()?;
        if !matches!(family, None | Some("bill" | "trueup" | "apr" | "cyc")) {
            return Err(Refusal(201));
        }
        let (post, meas) = if args.contains_key("since") {
            let a = self.anchor_at(field(args, "since")?).ok_or(Refusal(561))?;
            (
                a.contexts.get(&POST).map_or(0, |h| h.seq),
                a.contexts.get(&MEAS).map_or(0, |h| h.seq),
            )
        } else {
            (0, 0)
        };
        let mut families: BTreeMap<String, Vec<J>> = BTreeMap::new();
        let mut count = 0;
        for entry in journal.entries.iter().filter(|e| {
            e.visible(session)
                && e.effect.phase().pending()
                && family.is_none_or(|f| e.key.family() == f)
        }) {
            let changed = self.witness_change(entry, &mut witnesses)?;
            if integer(&entry.data, "seq")? <= post && changed <= meas {
                continue;
            }
            families
                .entry(entry.key.family().to_owned())
                .or_default()
                .push(J::Object(entry.summary(changed > 0)?));
            count += 1;
        }
        Ok(Map::from([
            ("count".into(), J::unsigned(count)),
            (
                "families".into(),
                J::Object(
                    families
                        .into_iter()
                        .map(|(family, rows)| (family, J::Array(rows)))
                        .collect(),
                ),
            ),
        ]))
    }

    fn docket_access(&self, session: &VerifiedSession, verb: &str) -> Option<ServiceReply> {
        if let Err(e) = self
            .sessions
            .require_role(session, ServiceRoleCap::OperatorRead)
        {
            return Some(self.reply_auth_err(verb, &e));
        }
        if !matches!(session.world, WorldId::Sim { .. })
            || &session.world != self.sessions.active_world()
        {
            return Some(self.docket_error(session, verb, Refusal(305)));
        }
        let preparers = [
            ServiceRoleCap::BillingIssuer,
            ServiceRoleCap::TrackerFiler,
            ServiceRoleCap::Scheduler,
        ];
        if !preparers.iter().any(|role| session.roles.contains(role)) {
            return Some(self.docket_error(session, verb, Refusal(306)));
        }
        None
    }

    fn docket_error(&self, session: &VerifiedSession, verb: &str, error: Refusal) -> ServiceReply {
        let (c, t, m, exit) = docket_details(error);
        // This endpoint has neither an entitled Shadow target nor a
        // company binding from which to construct an agenda action.
        let reason = if c == 305
            && verb == "effect.list"
            && matches!(
                session.world,
                WorldId::ShadowPublic { .. } | WorldId::ShadowOperator { .. }
            ) {
            "Shadow has no minter or release docket. No visible target or bound company is available here."
        } else {
            m
        };
        self.reply_refusal_for(
            Some(session),
            Some(POST.as_str()),
            verb,
            c,
            t,
            reason,
            exit,
            vec![],
        )
    }

    pub(crate) fn effect_docket(
        &self,
        session: &VerifiedSession,
        verb: &str,
        args: &Map,
    ) -> ServiceReply {
        if let Some(r) = self.docket_access(session, verb) {
            return r;
        }
        match self.docket_read(session, verb, args) {
            Ok(data) => {
                let human = if verb == "effect.status" {
                    format!(
                        "{} is {}.",
                        data["effect_id"].as_str().unwrap_or_default(),
                        data["stage"].as_str().unwrap_or_default()
                    )
                } else {
                    format!(
                        "{} pending preparation(s).",
                        integer(&data, "count").unwrap_or_default()
                    )
                };
                self.reply_ok_latest(verb, data, human)
            }
            Err(e) => self.docket_error(session, verb, e),
        }
    }

    pub(crate) fn withdraw_effect(
        &mut self,
        session: &VerifiedSession,
        verb: &str,
        args: &Map,
        key: Option<&str>,
    ) -> ServiceReply {
        if let Some(r) = self.docket_access(session, verb) {
            return r;
        }
        let check = verb == "effect.check";
        if check
            && let Some(reply) =
                self.failed_effect_key_check(session, verb, WITHDRAW_VERB, "withdraw", args, key)
        {
            return reply;
        }
        let context = Some(POST.as_str());
        let admission = if key.is_some() || !check {
            match self.check_required_keyed(
                session,
                context,
                WITHDRAW_VERB,
                "withdraw",
                args,
                key,
                "This withdrawal key has a different request.",
            ) {
                Err(r) => return r,
                Ok(k) => Some(k),
            }
        } else {
            None
        };
        let result = (|| {
            if args.len() != 2 {
                return Err(Refusal(201));
            }
            let id = field(args, "target")?;
            let digest = field(args, "expect_digest")?;
            let mut journal = self.effect_journal()?;
            let entry = journal.target(session, id)?;
            if entry.effect.id() != id {
                return Err(Refusal(201));
            }
            if let Some(Err((_, prior))) = &admission {
                let recorded = entry.withdrawal.as_ref().ok_or(Refusal(542))?;
                if object(prior.outcome_json.as_bytes())? != *recorded {
                    return Err(Refusal(542));
                }
                return Ok(recorded.clone());
            }
            let parsed = key
                .map(|k| IdempotencyKey::parse(k).map_err(|_| Refusal(201)))
                .transpose()?;
            journal.transition(&session.principal_id, id, digest, parsed.as_ref())
        })();
        if check {
            return self.finish_billing_check(verb, WITHDRAW_VERB, result.map_err(docket_details));
        }
        let mut data = match result {
            Ok(d) => d,
            Err(e) => return self.docket_error(session, verb, e),
        };
        match admission {
            Some(Err(_)) => {
                let anchor = match self.flush_replay_durability(session, context, verb) {
                    Ok(a) => a,
                    Err(r) => return r,
                };
                data.insert("status".into(), J::string("already_withdrawn"));
                self.reply_ok(
                    verb,
                    anchor,
                    data,
                    "Returned the original withdrawal.".into(),
                )
            }
            Some(Ok(binding)) => {
                let Ok(slot) = field(&data, "slot").map(str::to_owned) else {
                    return self.docket_error(session, verb, Refusal(542));
                };
                let human = "Withdrew the pending simulation effect.".into();
                self.commit_effect_record(session, verb, WITHDRAW, slot, data, human, binding)
            }
            None => self.docket_error(session, verb, Refusal(542)),
        }
    }
}

impl Entry {
    fn summary(&self, stale: bool) -> Result<Map> {
        let mut data = Map::from([
            ("family".into(), J::string(self.key.family())),
            ("generation".into(), J::unsigned(self.key.generation())),
            ("role_required".into(), J::string(self.role().as_str())),
            ("stage".into(), J::string(self.effect.phase().label())),
            (
                "reference".into(),
                J::string(field(&self.data, "reference")?),
            ),
            ("witness_stale".into(), J::Bool(stale)),
            ("last_released".into(), J::Null),
            ("diff".into(), J::Null),
            (
                "continuation".into(),
                J::string(format!("fpline effect status {}", self.effect.id())),
            ),
        ]);
        describe(&mut data, &self.effect);
        Ok(data)
    }
}

fn docket_details(error: Refusal) -> (u16, &'static str, &'static str, ExitCode) {
    match error.0 {
        201 => (
            201,
            "InvalidEffectRequest",
            "Supply a visible preparation or valid docket filters.",
            ExitCode::Usage,
        ),
        305 => (
            305,
            "WorldMismatch",
            "Select a preparation in the active simulation world.",
            ExitCode::Authorization,
        ),
        306 => (
            306,
            "RoleNotHeld",
            "A matching preparer role is required.",
            ExitCode::Authorization,
        ),
        103 => (
            103,
            "SupportMismatch",
            "Bind withdrawal to the original scope, effect id, NT and g0.",
            ExitCode::DomainLaw,
        ),
        561 => (
            561,
            "StaleAnchor",
            "Refresh status and the digest. Withdraw dependent preparations first.",
            ExitCode::Conflict,
        ),
        _ => details(error),
    }
}
