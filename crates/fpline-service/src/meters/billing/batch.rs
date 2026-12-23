//! BD-178, §18.5. Retain an apportionment or a pumping cycle computed from the
//! pinned liquids plan. The record joins the same journal as a bill, so status,
//! withdrawal and the next generation work the same way. Nothing here notifies
//! a shipper or moves a barrel.
use super::docket::Admission;
use super::*;
use crate::liquids;

type Outcome<T> = std::result::Result<T, Denial>;

/// One kind of retained liquids preparation.
pub(super) struct Family {
    /// Record kind in CELL-POST.
    pub(super) kind: &'static str,
    /// Idempotency key family.
    pub(super) name: &'static str,
    pub(super) verb: &'static str,
    /// The argument, and the stored field, that hold the nomination month.
    pub(super) month: &'static str,
}

pub(super) const FAMILIES: &[Family] = &[
    Family {
        kind: "batch.apportionment.prepared.v1",
        name: "apr",
        verb: "batch.apportionment.prepare",
        month: "month",
    },
    Family {
        kind: "batch.cycle.prepared.v1",
        name: "cyc",
        verb: "batch.cycle.prepare",
        month: "period",
    },
];

/// Unlike a tariff refusal, the reason can name the caller's own key or batch.
struct Denial(u16, &'static str, String, ExitCode);

impl From<Refusal> for Denial {
    fn from(Refusal(code): Refusal) -> Self {
        let (title, why, exit) = match code {
            201 => (
                "InvalidBatchRequest",
                "Name a segment and month that no other scheduler has prepared.",
                ExitCode::Usage,
            ),
            560 => (
                "KeyConflict",
                "This segment and month already hold a preparation of another request.",
                ExitCode::Conflict,
            ),
            561 => (
                "StaleAnchor",
                "Withdraw the earlier preparation, pass its key with --supersede and use the next generation.",
                ExitCode::Conflict,
            ),
            _ => (
                "EffectIntegrity",
                "The retained preparations cannot be verified.",
                ExitCode::Degraded,
            ),
        };
        Self(code, title, why.into(), exit)
    }
}

impl From<liquids::Refusal> for Denial {
    fn from(refusal: liquids::Refusal) -> Self {
        let (code, title, why, exit) = refusal.parts();
        Self(code, title, why, exit)
    }
}

impl ServiceNode {
    /// A data directory keeps preparations of the plan they were computed from.
    pub(crate) fn batch_records_match(&self, plan: Digest) -> bool {
        let plan = J::string(plan.to_hex());
        self.ledger
            .batches_for(POST)
            .iter()
            .flat_map(|b| &b.deltas)
            .filter(|d| FAMILIES.iter().any(|f| f.kind == d.kind))
            .all(|d| object(&d.payload).is_ok_and(|m| m.get("plan_digest") == Some(&plan)))
    }

    /// The effect this caller still has pending for one segment and month.
    pub(crate) fn held_apportionment(
        &self,
        session: &VerifiedSession,
        system: &str,
        segment: &str,
        month: &str,
    ) -> std::result::Result<Option<String>, ()> {
        let journal = self.effect_journal().map_err(|_| ())?;
        let slot = format!("apr:{system}:{segment}:NM{month}");
        Ok(journal.held(session, &slot).map(Effect::id))
    }

    fn calculate_batch(
        &self,
        session: &VerifiedSession,
        family: &Family,
        args: &Map,
        key: Option<&str>,
    ) -> Outcome<Prepared> {
        let request = hash(&encode(args)?).to_hex();
        let mut body = args.clone();
        let predecessor = body.remove("supersede");
        if body.keys().any(|k| k != "seg" && k != family.month) {
            return Err(
                liquids::Refusal::Query("This preparation takes a segment and a month.").into(),
            );
        }
        let plan = self.liquids_for(session).ok_or(liquids::NO_PLAN)?;
        let segment = liquids::text(&body, "seg")?;
        let month = liquids::text(&body, family.month)?;
        let system = plan.system(segment).ok_or(liquids::Refusal::Missing(
            "MissingSegment",
            "No such segment in the pinned plan.",
        ))?;
        let slot = format!("{}:{system}:{segment}:NM{month}", family.name);
        let stem = format!("fpline1:{}:{slot}:g", session.world);
        if key.is_some_and(|k| !k.starts_with(&stem)) {
            return Err(Denial(
                103,
                "SupportMismatch",
                format!("The key for this request starts {stem} and ends with its generation."),
                ExitCode::DomainLaw,
            ));
        }
        let history = self.effect_journal()?;
        let previous = match history.admit(session, &slot, key, &request, predecessor.as_ref())? {
            Admission::Replay(old) => {
                return Ok(Prepared {
                    kind: family.kind,
                    slot,
                    data: old.data.clone(),
                    human: String::new(),
                    replay: Some(old.effect.clone()),
                });
            }
            Admission::New(previous) => previous,
        };
        let (mut data, human) = if family.name == "apr" {
            plan.apportionment(&body)?
        } else {
            plan.cycle(&body)?
        };
        if let Some(previous) = previous {
            data.insert("supersedes_effect".into(), J::string(previous));
        }
        data.extend([
            ("plan_digest".into(), J::string(plan.digest().to_hex())),
            ("request_digest".into(), J::string(request)),
            ("slot".into(), J::string(&slot)),
            ("evidence_class".into(), J::string("synthetic")),
            ("issued".into(), J::Bool(false)),
            ("posted".into(), J::Bool(false)),
            ("world".into(), J::string(session.world.to_string())),
        ]);
        let reference = format!("{}_{}", family.name, hash(&encode(&data)?).to_hex());
        data.insert("reference".into(), J::string(reference));
        data.insert("status".into(), J::string("prepared"));
        Ok(Prepared {
            kind: family.kind,
            slot,
            data,
            human: format!("{human} Prepared for review. Nothing is issued."),
            replay: None,
        })
    }

    pub(crate) fn batch_preparation(
        &mut self,
        session: &VerifiedSession,
        verb: &str,
        family: &str,
        args: &Map,
        key: Option<&str>,
    ) -> ServiceReply {
        if let Err(e) = self
            .sessions
            .require_role(session, ServiceRoleCap::Scheduler)
        {
            return self.reply_auth_err(verb, &e);
        }
        let context = Some(POST.as_str());
        let deny = |node: &Self, Denial(code, title, why, exit)| {
            node.reply_refusal_for(
                Some(session),
                context,
                verb,
                code,
                title,
                &why,
                exit,
                vec![],
            )
        };
        if !matches!(session.world, WorldId::Sim { .. })
            || &session.world != self.sessions.active_world()
        {
            let why = "Batch preparations run in the active simulation world.".into();
            return deny(
                self,
                Denial(305, "WorldMismatch", why, ExitCode::Authorization),
            );
        }
        let Some(family) = FAMILIES.iter().find(|f| f.name == family) else {
            return deny(self, Refusal(201).into());
        };
        let key = key.map(str::trim);
        let check = verb != family.verb;
        if check
            && let Some(reply) =
                self.failed_effect_key_check(session, verb, family.verb, family.name, args, key)
        {
            return reply;
        }
        let admission = if key.is_some() || !check {
            match self.check_required_keyed(
                session,
                context,
                family.verb,
                family.name,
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
        let result = self.calculate_batch(session, family, args, key);
        if check {
            let result = result
                .map(|v| v.data)
                .map_err(|Denial(code, title, why, exit)| (code, title, why, exit));
            return self.finish_billing_check(verb, family.verb, result);
        }
        match result {
            Ok(prepared) => self.settle_preparation(session, verb, admission, prepared),
            Err(e) => deny(self, e),
        }
    }
}
