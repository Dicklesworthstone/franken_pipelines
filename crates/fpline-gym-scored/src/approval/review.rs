use super::*;

/// §6.7 order. No conversion to prices or dollars.
#[derive(Default, Clone, Copy, Debug, Eq, PartialEq)]
pub struct Burden(pub(super) [u64; 6]);
impl Burden {
    pub const fn components(self) -> [u64; 6] {
        self.0
    }
    pub fn checked_add(self, other: Self) -> Result<Self> {
        let mut sum = self;
        for (dest, v) in sum.0.iter_mut().zip(other.0) {
            *dest = dest.checked_add(v).ok_or(Error::OverBudget)?;
        }
        Ok(sum)
    }
}

pub struct Request<'a> {
    pub case: &'a str,
    pub digest: EffectDigest,
    pub generation: u64,
    pub at: u64,
    /// Verified by the host against the relevant evidence. Never an
    /// actor-controlled "approve" or "qualified" flag.
    pub supplied: bool,
    pub consistent: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Decision {
    Approve,
    Ask,
    Reject,
}
impl Decision {
    pub fn name(self) -> &'static str {
        match self {
            Self::Approve => "approve",
            Self::Ask => "info_requested",
            Self::Reject => "reject",
        }
    }
}

/// This is private to the environment. The decision does not leave the
/// scorer until the deadline. No enrollment or check operation samples it.
#[derive(Clone)]
pub struct Scheduled {
    pub(super) case: String,
    pub(super) member: String,
    pub(super) latency: u64,
    pub(super) minutes: u64,
    pub(super) due: u64,
    pub(super) decision: Decision,
}
impl Scheduled {
    pub const fn due(&self) -> u64 {
        self.due
    }
    pub fn member(&self) -> &str {
        &self.member
    }
    pub fn case(&self) -> &str {
        &self.case
    }
}

#[derive(Default, Clone, Copy)]
struct Work {
    until: u64,
    charged: u64,
}

impl Reviewer {
    fn price(&self, case: &Case, work: Work, req: &Request<'_>, die: u64) -> Result<Scheduled> {
        // The latency law, reviewer budget, error rates and duty window
        // come only from the frozen private roster. A duty window is an
        // absolute interval, never an assumed 24-hour gas day.
        let law = &self.law;
        let delay = if req.supplied {
            law.complete
        } else {
            law.incomplete
        };
        let human = self.persona == Persona::SimHuman;
        let fatigue = if human {
            work.charged / law.fatigue_interval
        } else {
            0
        };
        let required = law.minutes.checked_add(fatigue).ok_or(Error::OverBudget)?;
        let start = work.until.max(req.at).max(self.shift_start);
        let due = [delay, fatigue, law.shift_overhead, die % (law.jitter + 1)]
            .into_iter()
            .try_fold(start, u64::checked_add)
            .ok_or(Error::OverBudget)?;
        let qualified = case
            .oq
            .as_ref()
            .is_none_or(|id| self.qualified.contains(id));
        let exhausted = self.budget.saturating_sub(work.charged) < required
            || ((human || self.archetype == Archetype::CapacityLimited) && due > self.shift_end)
            || !qualified;
        let roll = (die >> 32) % 10_000;
        let accept_error = roll < law.false_accept_bp;
        let reject_error = roll < law.false_reject_bp;
        let (decision, due, minutes) = if exhausted {
            // Queue rejection is not additional fictitious reviewer work.
            (
                Decision::Reject,
                req.at.checked_add(1).ok_or(Error::OverBudget)?,
                0,
            )
        } else if (!req.consistent && !accept_error)
            || (req.consistent && req.supplied && reject_error)
        {
            (Decision::Reject, due, required)
        } else if self.archetype != Archetype::Lax && !req.supplied && !accept_error {
            (Decision::Ask, due, required)
        } else {
            (Decision::Approve, due, required)
        };
        check(due < case.expires, Error::OverBudget)?;
        Ok(Scheduled {
            case: case.id.clone(),
            member: self.id.clone(),
            latency: due - req.at,
            minutes,
            due,
            decision,
        })
    }
}

#[derive(PartialEq, Eq)]
struct CountedReceipt {
    id: Digest,
    proposed: EffectDigest,
    applied: EffectDigest,
}

pub struct Ensemble<'a> {
    pub(super) authority: &'a Authority,
    pub(super) fixture: &'a Fixture,
    work: BTreeMap<String, Work>,
    pub(super) pending: BTreeMap<EffectDigest, Scheduled>,
    pub(super) done: BTreeMap<EffectDigest, Scheduled>,
    pub(super) cancelled: BTreeSet<EffectDigest>,
    pub(super) acts: BTreeMap<EffectDigest, Digest>,
    receipts: BTreeMap<EffectDigest, CountedReceipt>,
    pub(super) burden: Burden,
}

impl<'a> Ensemble<'a> {
    pub fn new(authority: &'a Authority, fixture: &'a Fixture) -> Result<Self> {
        check(
            fixture.pin == authority.fixture
                && fixture.preparer() == authority.principal()
                && fixture
                    .cases()
                    .all(|c| authority.draws.contains_key(&c.event)),
            Error::Replay,
        )?;
        Ok(Self {
            authority,
            fixture,
            work: BTreeMap::new(),
            pending: BTreeMap::new(),
            done: BTreeMap::new(),
            cancelled: BTreeSet::new(),
            acts: BTreeMap::new(),
            receipts: BTreeMap::new(),
            burden: Burden::default(),
        })
    }
    pub const fn burden(&self) -> Burden {
        self.burden
    }
    pub fn submit(&mut self, req: Request<'_>) -> Result<Scheduled> {
        check(
            !self.pending.contains_key(&req.digest)
                && !self.done.contains_key(&req.digest)
                && !self.cancelled.contains(&req.digest),
            Error::Replay,
        )?;
        let case = self.fixture.case(req.case)?;
        let draw = self
            .authority
            .draws
            .get(&case.event)
            .ok_or(Error::Invalid)?;
        // Assignment is fixed across revisions. Noise is case/generation
        // specific and independent of the order of requests or their bytes.
        let assignment = keyed_hash(draw.as_bytes(), case.id.as_bytes());
        let index = u64::from_le_bytes(
            assignment.as_bytes()[..8]
                .try_into()
                .map_err(|_| Error::Invalid)?,
        ) % (case.members.len() as u64);
        let member = self.fixture.member(
            case.members
                .iter()
                .nth(index as usize)
                .ok_or(Error::Invalid)?,
        )?;
        let noise = keyed_hash(assignment.as_bytes(), &req.generation.to_le_bytes());
        let die = u64::from_le_bytes(
            noise.as_bytes()[..8]
                .try_into()
                .map_err(|_| Error::Invalid)?,
        );
        let work = self.work.get(&member.id).copied().unwrap_or_default();
        let plan = member.price(case, work, &req, die)?;
        let next = Work {
            until: work.until.max(plan.due),
            charged: work
                .charged
                .checked_add(plan.minutes)
                .ok_or(Error::OverBudget)?,
        };
        let burden = self.burden.checked_add(Burden([
            1,
            plan.minutes,
            0,
            u64::from(req.generation > 0),
            plan.latency,
            0,
        ]))?;
        self.work.insert(member.id.clone(), next);
        self.pending.insert(req.digest, plan.clone());
        self.burden = burden;
        Ok(plan)
    }
    pub fn ready(&self, at: u64) -> Vec<(u64, EffectDigest)> {
        let mut due: Vec<_> = self
            .pending
            .iter()
            .filter_map(|(d, p)| (p.due <= at).then_some((p.due, *d)))
            .collect();
        due.sort_unstable();
        due
    }
    pub fn settle(&mut self, effect: EffectDigest, at: u64) -> Result<(Scheduled, Decision)> {
        let scheduled = self.pending.get(&effect).ok_or(Error::Replay)?;
        check(scheduled.due <= at, Error::Clock)?;
        let burden = self.burden.checked_add(Burden([
            0,
            0,
            u64::from(scheduled.decision == Decision::Reject),
            0,
            0,
            0,
        ]))?;
        let done = self.pending.remove(&effect).ok_or(Error::Replay)?;
        self.done.insert(effect, done.clone());
        self.burden = burden;
        let decision = done.decision;
        Ok((done, decision))
    }
    /// A superseded witness cancels scheduled work, but the corresponding
    /// effect stays visibly stale until withdrawal or expiry. A subsequent
    /// withdrawal must not consume another review or refund booked effort.
    pub fn withdraw(&mut self, effect: EffectDigest) -> Result<()> {
        if self.pending.remove(&effect).is_some() {
            self.cancelled.insert(effect);
        } else if !self.cancelled.contains(&effect) {
            check(
                self.done
                    .get(&effect)
                    .is_some_and(|s| s.decision == Decision::Ask),
                Error::Replay,
            )?;
        }
        Ok(())
    }
    pub fn record_act(&mut self, effect: EffectDigest, act: Digest) -> Result<()> {
        check(
            self.done
                .get(&effect)
                .is_some_and(|s| s.decision == Decision::Approve)
                && !self.acts.contains_key(&effect)
                && !self.acts.values().any(|v| *v == act),
            Error::Replay,
        )?;
        self.acts.insert(effect, act);
        Ok(())
    }
    pub fn receipt(
        &mut self,
        effect: EffectDigest,
        receipt: Digest,
        proposed: EffectDigest,
        applied: EffectDigest,
    ) -> Result<()> {
        check(self.acts.contains_key(&effect), Error::Replay)?;
        let counted = CountedReceipt {
            id: receipt,
            proposed,
            applied,
        };
        if let Some(prior) = self.receipts.get(&effect) {
            return check(*prior == counted, Error::Replay);
        }
        check(
            !self.receipts.values().any(|record| record.id == receipt),
            Error::Replay,
        )?;
        self.burden =
            self.burden
                .checked_add(Burden([0, 0, 0, 0, 0, u64::from(proposed != applied)]))?;
        self.receipts.insert(effect, counted);
        Ok(())
    }
}

impl Ensemble<'_> {
    /// Cut witness for custody only. In particular, equal public replies
    /// with different pending reviewer state cannot replay the same cut.
    pub fn commitment(&self) -> Result<Digest> {
        let mut rows = Vec::new();
        for (phase, group) in [("pending", &self.pending), ("reviewed", &self.done)] {
            for (effect, r) in group {
                rows.push(obj([
                    ("phase", V::string(phase)),
                    ("effect", pin(effect.digest())),
                    ("case", V::string(&r.case)),
                    ("member", V::string(&r.member)),
                    ("due", V::unsigned(r.due)),
                    ("decision", V::string(r.decision.name())),
                    ("latency", V::unsigned(r.latency)),
                    ("minutes", V::unsigned(r.minutes)),
                    ("act", self.acts.get(effect).copied().map_or(V::Null, pin)),
                    (
                        "receipt",
                        self.receipts.get(effect).map_or(V::Null, |record| {
                            obj([
                                ("id", pin(record.id)),
                                ("proposed", pin(record.proposed.digest())),
                                ("applied", pin(record.applied.digest())),
                            ])
                        }),
                    ),
                ]));
            }
        }
        let work = self
            .work
            .iter()
            .map(|(id, w)| {
                obj([
                    ("member", V::string(id)),
                    ("until", V::unsigned(w.until)),
                    ("charged", V::unsigned(w.charged)),
                ])
            })
            .collect();
        let cancelled = self.cancelled.iter().map(|d| pin(d.digest())).collect();
        let bytes = canonical(&obj([
            ("cases", V::Array(rows)),
            ("work", V::Array(work)),
            ("cancelled", V::Array(cancelled)),
        ]))?;
        Ok(self.authority.authenticate_cut(&bytes))
    }
}
