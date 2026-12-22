//! One private candidate per decision. Nothing here can commit storage.
use crate::{
    ActionRef, Bytes, Change, ControllerTurn, Domain, Error, Fallback, LaneView, Obligation, Offer,
    Outcome, Registration, Result, Route, Seat, Segment, WorldState, debit, present, token,
};
use fpline_core::{Digest, hash::hash};
use fpline_gym_contract::{
    BudgetSpec, DigestHex, ProposedVsApplied, StepRefusal, StepResult, StepState, Tier,
};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CrashPoint {
    BeforeRelease,
    AfterRelease,
    AfterDispatch,
    AfterCut,
}

impl CrashPoint {
    pub const ALL: [Self; 4] = [
        Self::BeforeRelease,
        Self::AfterRelease,
        Self::AfterDispatch,
        Self::AfterCut,
    ];
    pub const fn name(self) -> &'static str {
        match self {
            Self::BeforeRelease => "before_release",
            Self::AfterRelease => "after_release",
            Self::AfterDispatch => "after_dispatch",
            Self::AfterCut => "after_cut",
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Control {
    Delegate {
        tier: Tier,
        parameters: BTreeMap<String, String>,
    },
    TakeOver {
        tier: Tier,
    },
}

/// Metered by the host, outside the stable request. A replay is never
/// charged for a second transport attempt.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Meter {
    pub turn_elapsed: u64,
    pub tokens: u64,
    pub tool_calls: u64,
    pub wall_secs: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StepRequest {
    pub key: String,
    pub slot: String,
    pub view: Digest,
    pub refs: Vec<ActionRef>,
}

impl StepRequest {
    pub(crate) fn bind(&self, b: &mut Bytes) {
        b.text(&self.key);
        b.text(&self.slot);
        b.digest(self.view);
        b.count(self.refs.len());
        for r in &self.refs {
            b.text(&r.id);
            b.digest(r.digest);
        }
    }
    pub fn fingerprint(&self) -> Digest {
        let mut b = Bytes::default();
        self.bind(&mut b);
        b.root()
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Cursor {
    pub slot: String,
    pub key: String,
    pub decision: u64,
    pub at: i64,
    pub view: LaneView,
    pub budget_remaining: BudgetSpec,
    pub tiers: BTreeSet<Tier>,
}

impl Cursor {
    pub fn request(&self, refs: Vec<ActionRef>) -> Result<StepRequest> {
        Ok(StepRequest {
            key: self.key.clone(),
            slot: self.slot.clone(),
            view: self.view.pin()?,
            refs,
        })
    }
}

/// Opaque while pending. In particular there is no partial StepResult
/// containing clocks, a sibling count, a budget or a future observation.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Reply {
    AwaitingStepCommit,
    Committed(Box<StepResult>),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Turn {
    pub request: StepRequest,
    pub meter: Meter,
}

#[derive(Clone)]
struct Lane {
    remaining: BudgetSpec,
    controls: BTreeSet<Tier>,
    parameters: BTreeMap<Tier, BTreeMap<String, String>>,
    view: LaneView,
    exhausted: bool,
}

#[derive(Clone)]
struct Review {
    offer: Offer,
    due: i64,
    // Frozen seat rank, first proposal time and its order within that cut.
    // An information request can postpone review without moving its priority.
    priority: (usize, i64, usize),
    controller: Option<String>,
}

#[derive(Clone, Default)]
struct Response {
    effects: Vec<DigestHex>,
    proposed: Vec<ProposedVsApplied>,
    refusals: Vec<StepRefusal>,
}

#[derive(Clone)]
pub(crate) struct State {
    pub now: i64,
    pub decision: u64,
    pub world: WorldState,
    pub obligations: BTreeMap<String, Obligation>,
    pub receipts: BTreeMap<String, Digest>,
    pub settled: BTreeMap<String, Digest>,
    pub invalid: BTreeSet<String>,
    pub terminated: bool,
    pub closed: bool,
    pub log: Digest,
    pub action_root: Digest,
    pub observation_root: Digest,
    pending: BTreeMap<String, Review>,
    used: BTreeMap<String, String>,
    lanes: BTreeMap<String, Lane>,
    due: BTreeMap<Tier, BTreeSet<String>>,
    returned: BTreeMap<String, BTreeSet<Tier>>,
}

pub(crate) struct Cut {
    pub state: State,
    pub evidence: Vec<u8>,
    pub replies: BTreeMap<String, StepResult>,
}

fn refusal(code: u16, title: &str) -> StepRefusal {
    StepRefusal {
        code: format!("FPLINE-REF-{code}"),
        title: title.into(),
        also_failing: Vec::new(),
    }
}

fn link(previous: Digest, bytes: &[u8]) -> Digest {
    let mut b = Bytes::default();
    b.digest(previous);
    b.blob(bytes);
    b.root()
}

impl State {
    pub(crate) fn aborted(&self) -> bool {
        self.closed || !self.invalid.is_empty() || self.lanes.values().any(|lane| lane.exhausted)
    }

    pub(crate) fn effects(&self) -> usize {
        // A refused review also has a settlement receipt. Only consumed
        // releases in a committed cut correspond to actual dispatches.
        self.used.len()
    }

    pub fn ended(&self) -> bool {
        self.closed
            || self.terminated
            || !self.invalid.is_empty()
            || self.lanes.values().all(|l| l.exhausted)
    }

    pub fn slot(&self, reg: &Registration) -> String {
        let mut b = Bytes::default();
        b.text(reg.spec.episode.as_str());
        b.uint(self.decision);
        b.time(self.now);
        format!("slot_{}", &b.root().to_hex()[..32])
    }

    pub fn key(reg: &Registration, slot: &str, principal: &str) -> String {
        let suffix = if reg.seats.len() > 1 {
            format!(".{principal}")
        } else {
            String::new()
        };
        format!(
            "fpline1:{}:gym:{}:{slot}{suffix}:NT:g0",
            reg.world.as_str(),
            reg.spec.episode.as_str()
        )
    }

    fn scheduled(&self, principal: &str) -> BTreeSet<Tier> {
        self.due
            .keys()
            .chain(self.returned.get(principal).into_iter().flatten())
            .copied()
            .collect()
    }

    fn active(&self, principal: &str, lane: &Lane) -> BTreeSet<Tier> {
        self.scheduled(principal)
            .intersection(&lane.controls)
            .copied()
            .collect()
    }

    /// Absence is a turn disposition, not an open invitation to resubmit
    /// after restart. Freeze all missing turns in one admission record in
    /// registration order. The world, decision counter and charges stay put.
    pub(crate) fn missing_turns(
        &self,
        reg: &Registration,
        turns: &BTreeMap<String, Turn>,
    ) -> Result<Option<Vec<u8>>> {
        let mut missing = Bytes::default();
        for seat in &reg.seats {
            let lane = self.lanes.get(&seat.principal).ok_or(Error::Unknown)?;
            if !lane.exhausted
                && !turns.contains_key(&seat.principal)
                && !self.active(&seat.principal, lane).is_empty()
            {
                missing.text(&seat.principal);
                missing.uint(seat.submit_by);
                missing.tag(match seat.timeout {
                    Fallback::NoActions => 0,
                    Fallback::Controllers => 1,
                });
            }
        }
        Ok((!missing.0.is_empty()).then_some(missing.0))
    }

    pub fn cursor(&self, reg: &Registration, principal: &str) -> Result<Cursor> {
        let lane = self.lanes.get(principal).ok_or(Error::Unknown)?;
        if self.ended() || lane.exhausted {
            return Err(Error::Ended);
        }
        let slot = self.slot(reg);
        let tiers = self.active(principal, lane);
        let mut view = lane.view.clone();
        view.offers.retain(|_, o| tiers.contains(&o.tier));
        Ok(Cursor {
            key: Self::key(reg, &slot, principal),
            slot,
            decision: self.decision,
            at: self.now,
            view,
            budget_remaining: lane.remaining.clone(),
            tiers,
        })
    }

    pub fn validate_turn(&self, reg: &Registration, seat: &Seat, turn: &Turn) -> Result<()> {
        let req = &turn.request;
        let cursor = self.cursor(reg, &seat.principal)?;
        if req.slot != cursor.slot
            || req.view != cursor.view.pin()?
            || turn.meter.turn_elapsed > seat.submit_by
            || cursor.tiers.is_empty()
        {
            return Err(Error::Stale {
                cursor: cursor.slot,
            });
        }
        if req.key != cursor.key {
            return Err(Error::Lane);
        }
        Self::resolve(reg, &cursor.view, &req.refs)?;
        Ok(())
    }

    fn resolve(reg: &Registration, view: &LaneView, refs: &[ActionRef]) -> Result<Vec<Offer>> {
        if refs.len() > crate::journal::MAX_REFS {
            return Err(Error::Invalid("too many refs"));
        }
        let mut seen = BTreeSet::new();
        let mut offers = Vec::with_capacity(refs.len());
        for reference in refs {
            let offer = view.offers.get(&reference.id).ok_or(Error::Lane)?;
            if !token(&reference.id) || offer.reference()? != *reference {
                return Err(Error::Lane);
            }
            if !seen.insert(&offer.action.idempotency_key.key) {
                return Err(Error::KeyConflict);
            }
            if offer
                .action
                .consequence_channels
                .iter()
                .any(|k| !reg.channels.contains(k))
            {
                return Err(Error::Channel);
            }
            offers.push(offer.clone());
        }
        Ok(offers)
    }
}

impl State {
    pub fn control(&mut self, reg: &Registration, principal: &str, change: &Control) -> Result<()> {
        if self.ended() {
            return Err(Error::Ended);
        }
        let due = self.scheduled(principal);
        let lane = self.lanes.get_mut(principal).ok_or(Error::Unknown)?;
        if lane.exhausted {
            return Err(Error::Budget);
        }
        match change {
            Control::Delegate { tier, parameters } => {
                if !reg.spec.controllers.contains_key(tier)
                    || parameters.len() > crate::journal::MAX_REFS
                    || parameters.iter().any(|(k, v)| {
                        !token(k) || !token(v) || !reg.spec.controller_params.contains_key(k)
                    })
                {
                    return Err(Error::Channel);
                }
                lane.parameters.insert(*tier, parameters.clone());
                lane.controls.remove(tier);
            }
            Control::TakeOver { tier } => {
                let mut proposed = lane.controls.clone();
                if !proposed.insert(*tier) {
                    return Err(Error::KeyConflict);
                }
                let mut left = lane.remaining.clone();
                for t in &proposed {
                    let n = reg.clock.remaining_known(*t, self.now, due.contains(t));
                    let use_budget = if reg.spec.tiers_controlled.contains(t) {
                        BudgetSpec {
                            max_steps: n,
                            max_tokens: 0,
                            max_tool_calls: 0,
                            max_wall_secs: 0,
                        }
                    } else {
                        let cost = reg.takeover_costs.get(t).ok_or(Error::Channel)?;
                        scale(cost, n)?
                    };
                    left = debit(&left, &use_budget).ok_or(Error::Budget)?;
                }
                lane.controls = proposed;
            }
        }
        Ok(())
    }

    fn update(&mut self, out: Outcome, audit: &mut Bytes) -> Result<()> {
        audit.time(self.now);
        audit.blob(&out.trace);
        audit.tag(u8::from(out.terminated));
        audit.count(out.invalid.len());
        for reason in out.invalid {
            if !token(&reason) || out.trace.is_empty() {
                return Err(Error::Invalid("invalid outcome requires trace"));
            }
            audit.text(&reason);
            self.invalid.insert(reason);
        }
        self.terminated = self.invalid.is_empty() && (self.terminated || out.terminated);
        audit.count(out.changes.len());
        for change in out.changes {
            match change {
                Change::Open(ob) => {
                    if !token(&ob.id)
                        || !present(ob.source)
                        || self.settled.contains_key(&ob.id)
                        || self.obligations.contains_key(&ob.id)
                    {
                        return Err(Error::KeyConflict);
                    }
                    audit.tag(1);
                    bind_obligation(audit, &ob);
                    self.obligations.insert(ob.id.clone(), ob);
                }
                Change::Settle {
                    id,
                    source,
                    receipt,
                } => {
                    if !present(receipt)
                        || self
                            .obligations
                            .get(&id)
                            .is_none_or(|ob| ob.source != source)
                    {
                        return Err(Error::KeyConflict);
                    }
                    audit.tag(2);
                    audit.text(&id);
                    audit.digest(source);
                    audit.digest(receipt);
                    self.obligations.remove(&id);
                    self.settled.insert(id, receipt);
                }
            }
        }
        Ok(())
    }

    fn refresh(&mut self, reg: &Registration, model: &impl Domain) -> Result<()> {
        for seat in &reg.seats {
            let view = model.observe(&self.world, seat, self.now)?;
            view.validate(seat, reg, self.now)?;
            self.lanes
                .get_mut(&seat.principal)
                .ok_or(Error::Unknown)?
                .view = view;
        }
        Ok(())
    }
}

impl State {
    pub fn start(
        reg: &Registration,
        model: &impl Domain,
        binding: Digest,
    ) -> Result<(Self, Vec<u8>)> {
        let now = reg.clock.start();
        let tick = reg.clock.tick(now).ok_or(Error::Checkpoint)?;
        let lanes = reg
            .seats
            .iter()
            .map(|s| {
                (
                    s.principal.clone(),
                    Lane {
                        remaining: s.budget.clone(),
                        controls: reg.spec.tiers_controlled.clone(),
                        parameters: BTreeMap::new(),
                        view: LaneView::default(),
                        exhausted: false,
                    },
                )
            })
            .collect();
        let state = Self {
            world: model.initial()?,
            now,
            decision: 0,
            lanes,
            log: binding,
            action_root: hash(b"actions/1"),
            observation_root: hash(b"observations/1"),
            obligations: BTreeMap::new(),
            settled: BTreeMap::new(),
            receipts: BTreeMap::new(),
            invalid: BTreeSet::new(),
            terminated: false,
            closed: false,
            pending: BTreeMap::new(),
            used: BTreeMap::new(),
            due: tick.decisions.clone(),
            returned: BTreeMap::new(),
        };
        let mut stage = Candidate::new(reg, model, state);
        if !tick.events.is_empty() {
            let out = model.advance(
                &mut stage.state.world,
                Segment {
                    from: now,
                    to: now,
                    events: &tick.events,
                    engine: &reg.spec.engine,
                },
            )?;
            for event in &tick.events {
                event.bind(&mut stage.audit);
            }
            stage.state.update(out, &mut stage.audit)?;
        }
        stage.state.refresh(reg, model)?;
        if !stage.actor_due() && !stage.state.ended() {
            let plans = stage.schedule(&BTreeMap::new())?;
            stage.apply_all(plans, &mut |_| Ok(()))?;
            stage.advance(&mut |_| Ok(()))?;
            stage.state.refresh(reg, model)?;
        }
        let bytes = stage.seal(&BTreeMap::new())?;
        Ok((stage.state, bytes))
    }

    pub fn cut(
        &self,
        reg: &Registration,
        model: &impl Domain,
        turns: &BTreeMap<String, Turn>,
        boundary: &mut impl FnMut(CrashPoint) -> Result<()>,
    ) -> Result<Cut> {
        if self.ended() {
            return Err(Error::Ended);
        }
        let mut stage = Candidate::new(reg, model, self.clone());
        let plans = stage.schedule(turns)?;
        boundary(CrashPoint::BeforeRelease)?;
        stage.apply_all(plans, boundary)?;
        stage.advance(boundary)?;
        stage.state.refresh(reg, model)?;
        stage.state.decision = self.decision.checked_add(1).ok_or(Error::Checkpoint)?;
        let mut replies = BTreeMap::new();
        for seat in &reg.seats {
            let name = &seat.principal;
            if !turns.contains_key(name) {
                continue;
            }
            let lane = stage.state.lanes.get(name).ok_or(Error::Unknown)?;
            let response = stage.responses.remove(name).unwrap_or_default();
            let result = StepResult {
                episode: reg.spec.episode.clone(),
                decision_point: self.decision,
                next_decision_point: (!stage.state.ended() && !lane.exhausted)
                    .then_some(stage.state.decision),
                sim_from_unix_secs: self.now,
                sim_to_unix_secs: stage.state.now,
                observations: lane.view.observations.clone(),
                effects: response.effects,
                refusals: response.refusals,
                interrupts: stage
                    .interrupts
                    .remove(name)
                    .unwrap_or_default()
                    .into_iter()
                    .collect(),
                proposed_vs_applied: response.proposed,
                terminated: stage.state.terminated && !lane.exhausted,
                truncated: lane.exhausted && stage.state.invalid.is_empty(),
                invalid_mask: stage.state.invalid.iter().cloned().collect(),
                needs_resume: false,
                budget_remaining: lane.remaining.clone(),
                training_signal: None,
                step_state: StepState::Committed,
            }
            .canonicalized()?;
            replies.insert(name.clone(), result);
        }
        let evidence = stage.seal(&replies)?;
        boundary(CrashPoint::AfterDispatch)?;
        Ok(Cut {
            state: stage.state,
            evidence,
            replies,
        })
    }

    fn bind(&self, b: &mut Bytes) -> Result<()> {
        b.uint(self.decision);
        b.time(self.now);
        b.tag(u8::from(self.terminated));
        b.tag(u8::from(self.closed));
        self.world.bind(b);
        b.count(self.invalid.len());
        for flag in &self.invalid {
            b.text(flag);
        }
        b.count(self.obligations.len());
        for ob in self.obligations.values() {
            bind_obligation(b, ob);
        }
        for rows in [&self.receipts, &self.settled] {
            b.count(rows.len());
            for (id, d) in rows {
                b.text(id);
                b.digest(*d);
            }
        }
        b.count(self.used.len());
        for (name, effect) in &self.used {
            b.text(name);
            b.text(effect);
        }
        b.count(self.pending.len());
        for (name, review) in &self.pending {
            b.text(name);
            b.time(review.due);
            b.count(review.priority.0);
            b.time(review.priority.1);
            b.count(review.priority.2);
            b.text(review.controller.as_deref().unwrap_or_default());
            b.text(review.offer.tier.as_str());
            b.blob(&review.offer.action.encode()?);
        }
        b.count(self.due.len());
        for (tier, causes) in &self.due {
            b.text(tier.as_str());
            b.count(causes.len());
            for cause in causes {
                b.text(cause);
            }
        }
        b.count(self.returned.len());
        for (principal, tiers) in &self.returned {
            b.text(principal);
            b.count(tiers.len());
            for tier in tiers {
                b.text(tier.as_str());
            }
        }
        b.count(self.lanes.len());
        for (principal, lane) in &self.lanes {
            b.text(principal);
            b.budget(&lane.remaining);
            b.tag(u8::from(lane.exhausted));
            b.count(lane.controls.len());
            for tier in &lane.controls {
                b.text(tier.as_str());
            }
            b.count(lane.parameters.len());
            for (tier, params) in &lane.parameters {
                b.text(tier.as_str());
                b.count(params.len());
                for (k, v) in params {
                    b.text(k);
                    b.text(v);
                }
            }
            b.digest(lane.view.pin()?);
            b.count(lane.view.offers.len());
            for offer in lane.view.offers.values() {
                b.text(offer.tier.as_str());
                b.blob(&offer.action.encode()?);
            }
        }
        Ok(())
    }

    pub fn control_evidence(&self) -> Result<Vec<u8>> {
        let mut out = Bytes::default();
        self.bind(&mut out)?;
        Ok(out.0)
    }
}

impl<D: Domain> Candidate<'_, D> {
    fn seal(&mut self, replies: &BTreeMap<String, StepResult>) -> Result<Vec<u8>> {
        let mut observations = Bytes::default();
        for (p, lane) in &self.state.lanes {
            observations.text(p);
            observations.count(lane.view.observations.len());
            for o in &lane.view.observations {
                observations.blob(&o.encode()?);
            }
        }
        self.state.action_root = link(self.state.action_root, &self.actions.0);
        self.state.observation_root = link(self.state.observation_root, &observations.0);
        let mut b = Bytes::default();
        b.digest(self.state.log);
        b.digest(self.state.action_root);
        b.digest(self.state.observation_root);
        b.blob(&self.audit.0);
        b.blob(&self.actions.0);
        b.blob(&observations.0);
        self.state.bind(&mut b)?;
        b.count(replies.len());
        for (name, result) in replies {
            b.text(name);
            b.blob(&result.encode()?);
        }
        self.state.log = b.root();
        Ok(b.0)
    }
}

impl<D: Domain> Candidate<'_, D> {
    fn schedule(&mut self, turns: &BTreeMap<String, Turn>) -> Result<Vec<Proposed>> {
        let mut plans = Vec::new();
        for seat in &self.reg.seats {
            let p = &seat.principal;
            let lane = self.state.lanes.get(p).ok_or(Error::Unknown)?;
            let active = self.state.active(p, lane);
            let mut scripted: BTreeSet<_> = self
                .state
                .scheduled(p)
                .difference(&lane.controls)
                .copied()
                .collect();
            self.audit.text(p);
            if lane.exhausted {
                self.audit.tag(0);
                scripted.extend(active);
            } else if active.is_empty() {
                self.audit.tag(1);
            } else {
                let turn = turns.get(p);
                let meter = match turn {
                    Some(turn) => {
                        self.audit.tag(2);
                        turn.request.bind(&mut self.audit);
                        turn.meter
                    }
                    None => {
                        self.audit.tag(3);
                        Meter {
                            turn_elapsed: seat.submit_by,
                            tokens: 0,
                            tool_calls: 0,
                            wall_secs: seat.submit_by,
                        }
                    }
                };
                let cost = charge(self.reg, &active, meter)?;
                self.audit.budget(&cost);
                if let Some(remaining) = debit(&lane.remaining, &cost) {
                    if let Some(turn) = turn {
                        self.state.validate_turn(self.reg, seat, turn)?;
                        for offer in State::resolve(self.reg, &lane.view, &turn.request.refs)? {
                            plans.push(self.propose(offer, None)?);
                        }
                    } else if seat.timeout == Fallback::Controllers {
                        scripted.extend(active);
                    }
                    self.state.lanes.get_mut(p).ok_or(Error::Unknown)?.remaining = remaining;
                } else {
                    self.state.lanes.get_mut(p).ok_or(Error::Unknown)?.exhausted = true;
                    self.responses
                        .entry(p.clone())
                        .or_default()
                        .refusals
                        .push(refusal(606, "BudgetExhausted"));
                    scripted.extend(active);
                }
            }
            for tier in scripted {
                plans.extend(self.delegated(seat, tier)?);
            }
        }
        Ok(plans)
    }

    fn actor_due(&self) -> bool {
        self.state
            .lanes
            .iter()
            .any(|(p, l)| !l.exhausted && !self.state.active(p, l).is_empty())
    }

    fn advance(&mut self, boundary: &mut impl FnMut(CrashPoint) -> Result<()>) -> Result<()> {
        while !self.state.terminated
            && self.state.invalid.is_empty()
            && self.state.now < self.reg.clock.end()
        {
            let from = self.state.now;
            let (scheduled, _) = self.reg.clock.after(from).next().ok_or(Error::Checkpoint)?;
            let next = self
                .state
                .pending
                .values()
                .map(|work| work.due)
                .min()
                .map_or(scheduled, |due| due.min(scheduled));
            if next <= from {
                return Err(Error::Checkpoint);
            }
            let tick = self.reg.clock.tick(next);
            let events = tick.map_or(&[][..], |t| t.events.as_slice());
            self.state.due = tick.map(|t| t.decisions.clone()).unwrap_or_default();
            self.state.returned.clear();
            self.audit.tag(4);
            self.audit.count(events.len());
            for event in events {
                event.bind(&mut self.audit);
                if self
                    .reg
                    .spec
                    .interrupts
                    .get(&event.tier)
                    .is_some_and(|v| v.contains(&event.class))
                {
                    for seat in &self.reg.seats {
                        self.interrupts
                            .entry(seat.principal.clone())
                            .or_default()
                            .insert(event.class.clone());
                    }
                }
            }
            let outcome = self.model.advance(
                &mut self.state.world,
                Segment {
                    from,
                    to: next,
                    events,
                    engine: &self.reg.spec.engine,
                },
            )?;
            self.state.now = next;
            self.state.update(outcome, &mut self.audit)?;
            if self.state.invalid.is_empty() && !self.state.terminated {
                let mut ready: Vec<_> = self
                    .state
                    .pending
                    .iter()
                    .filter(|(_, v)| v.due == next)
                    .map(|(k, work)| (work.priority, k.clone()))
                    .collect();
                ready.sort_unstable();
                for (priority, key) in ready {
                    let review = self.state.pending.remove(&key).ok_or(Error::Checkpoint)?;
                    let tier = review.offer.tier;
                    let owner = review.offer.action.principal.clone();
                    let proposed = self.propose(review.offer, review.controller)?;
                    self.apply(proposed, true, priority, boundary)?;
                    if self
                        .reg
                        .spec
                        .interrupts
                        .get(&tier)
                        .is_some_and(|classes| classes.iter().any(|s| s == "approval_returned"))
                        && !self.state.pending.contains_key(&key)
                    {
                        self.interrupts
                            .entry(owner.clone())
                            .or_default()
                            .insert("approval_returned".into());
                        self.state.returned.entry(owner).or_default().insert(tier);
                    }
                    if !self.state.invalid.is_empty() || self.state.terminated {
                        break;
                    }
                }
            }
            self.state.terminated |= next == self.reg.clock.end() && self.state.invalid.is_empty();
            self.state.refresh(self.reg, self.model)?;
            if self.state.terminated || !self.state.invalid.is_empty() || self.actor_due() {
                break;
            }
            if !self.state.due.is_empty() || !self.state.returned.is_empty() {
                let scripted = self.schedule(&BTreeMap::new())?;
                self.apply_all(scripted, boundary)?;
            }
        }
        Ok(())
    }

    fn apply_all(
        &mut self,
        plans: Vec<Proposed>,
        boundary: &mut impl FnMut(CrashPoint) -> Result<()>,
    ) -> Result<()> {
        for (ordinal, plan) in plans.into_iter().enumerate() {
            if !self.state.invalid.is_empty() || self.state.terminated {
                self.record(
                    &plan.offer,
                    plan.controller.as_deref(),
                    "not_applied",
                    None,
                    Some(refusal(603, "EpisodeEnded")),
                )?;
            } else {
                let rank = self
                    .reg
                    .seats
                    .iter()
                    .position(|seat| seat.principal == plan.offer.action.principal)
                    .ok_or(Error::Unknown)?;
                self.apply(plan, false, (rank, self.state.now, ordinal), boundary)?;
            }
        }
        Ok(())
    }
}

fn bind_obligation(b: &mut Bytes, ob: &Obligation) {
    b.text(ob.duty.code());
    b.text(&ob.id);
    b.time(ob.due);
    b.digest(ob.source);
}

fn scale(budget: &BudgetSpec, count: u64) -> Result<BudgetSpec> {
    let times = |n: u64| n.checked_mul(count).ok_or(Error::Budget);
    Ok(BudgetSpec {
        max_steps: times(budget.max_steps)?,
        max_tokens: times(budget.max_tokens)?,
        max_tool_calls: times(budget.max_tool_calls)?,
        max_wall_secs: times(budget.max_wall_secs)?,
    })
}

fn charge(reg: &Registration, tiers: &BTreeSet<Tier>, meter: Meter) -> Result<BudgetSpec> {
    let mut total = BudgetSpec {
        max_steps: tiers.len() as u64,
        max_tokens: 0,
        max_tool_calls: 0,
        max_wall_secs: 0,
    };
    for t in tiers.difference(&reg.spec.tiers_controlled) {
        let cost = reg.takeover_costs.get(t).ok_or(Error::Channel)?;
        total.max_wall_secs = total
            .max_wall_secs
            .checked_add(cost.max_wall_secs)
            .ok_or(Error::Budget)?;
        total.max_tokens = total
            .max_tokens
            .checked_add(cost.max_tokens)
            .ok_or(Error::Budget)?;
        total.max_tool_calls = total
            .max_tool_calls
            .checked_add(cost.max_tool_calls)
            .ok_or(Error::Budget)?;
    }
    total.max_wall_secs = total.max_wall_secs.max(meter.wall_secs);
    total.max_tokens = total.max_tokens.max(meter.tokens);
    total.max_tool_calls = total.max_tool_calls.max(meter.tool_calls);
    Ok(total)
}

/// All staged writes, including the opaque release reference and budget
/// debits, die with this value if publication fails.
struct Candidate<'a, D> {
    reg: &'a Registration,
    model: &'a D,
    state: State,
    responses: BTreeMap<String, Response>,
    audit: Bytes,
    actions: Bytes,
    interrupts: BTreeMap<String, BTreeSet<String>>,
}

struct Proposed {
    offer: Offer,
    controller: Option<String>,
    refusal: Option<StepRefusal>,
}

impl<'a, D: Domain> Candidate<'a, D> {
    fn new(reg: &'a Registration, model: &'a D, state: State) -> Self {
        Self {
            reg,
            model,
            state,
            responses: BTreeMap::new(),
            audit: Bytes::default(),
            actions: Bytes::default(),
            interrupts: BTreeMap::new(),
        }
    }

    fn propose(&self, offer: Offer, controller: Option<String>) -> Result<Proposed> {
        let refusal = self
            .model
            .validate(&self.state.world, &offer, self.state.now)?;
        Ok(Proposed {
            offer,
            controller,
            refusal,
        })
    }

    fn delegated(&self, seat: &Seat, tier: Tier) -> Result<Vec<Proposed>> {
        let lane = self
            .state
            .lanes
            .get(&seat.principal)
            .ok_or(Error::Unknown)?;
        let name = self.reg.spec.controllers.get(&tier).ok_or(Error::Channel)?;
        let refs = self.model.control(ControllerTurn {
            tier,
            name,
            parameters: lane
                .parameters
                .get(&tier)
                .unwrap_or(&self.reg.spec.controller_params),
            at: self.state.now,
            principal: &seat.principal,
            view: &lane.view,
        })?;
        State::resolve(self.reg, &lane.view, &refs)?
            .into_iter()
            .map(|offer| {
                if offer.tier != tier {
                    return Err(Error::Lane);
                }
                self.propose(offer, Some(name.clone()))
            })
            .collect()
    }

    fn record(
        &mut self,
        offer: &Offer,
        origin: Option<&str>,
        by: &str,
        applied: Option<Digest>,
        failure: Option<StepRefusal>,
    ) -> Result<()> {
        let a = &offer.action;
        let mut disposition = by.to_owned();
        if let Some(controller) = origin {
            disposition = format!("controller.{controller}.{by}");
        }
        self.actions.time(self.state.now);
        self.actions.text(offer.tier.as_str());
        self.actions.blob(&a.encode()?);
        self.actions.text(&disposition);
        self.actions.tag(u8::from(applied.is_some()));
        let response = self.responses.entry(a.principal.clone()).or_default();
        if let Some(d) = applied {
            self.actions.digest(d);
            response.effects.push(DigestHex::from_digest(d));
        }
        let item = ProposedVsApplied {
            action_id: a.action_id.clone(),
            proposed_digest: a.effect_digest.clone(),
            applied_digest: applied.map(DigestHex::from_digest),
            disposition,
        };
        item.validate()?;
        response.proposed.push(item);
        if let Some(r) = failure {
            response.refusals.push(r.canonicalized()?);
        }
        Ok(())
    }

    fn apply(
        &mut self,
        proposed: Proposed,
        reviewing: bool,
        priority: (usize, i64, usize),
        boundary: &mut impl FnMut(CrashPoint) -> Result<()>,
    ) -> Result<()> {
        let Proposed {
            offer,
            controller,
            refusal: first,
        } = proposed;
        let actor = controller.as_deref();
        let key = &offer.action.idempotency_key.key;
        let now = self.state.now;
        let ob_id = format!("review_{}", hash(key.as_bytes()));
        let source = offer.reference()?.digest;
        let route = if self.state.receipts.contains_key(key) || self.state.pending.contains_key(key)
        {
            Route::Refuse(refusal(560, "KeyConflict"))
        } else if let Some(reason) = first {
            Route::Refuse(reason)
        } else if let Some(reason) = self.model.validate(&self.state.world, &offer, now)? {
            Route::Refuse(reason)
        } else {
            self.model.route(&self.state.world, &offer, now)?
        };
        let receipt = match route {
            Route::Refuse(r) => {
                self.record(&offer, actor, "refused", None, Some(r))?;
                if !reviewing {
                    return Ok(());
                }
                self.actions.root()
            }
            Route::Release(release) => {
                release.check(&offer)?;
                if self.state.used.contains_key(&release.reference) {
                    self.record(
                        &offer,
                        actor,
                        "refused",
                        None,
                        Some(refusal(560, "ReleaseAlreadyUsed")),
                    )?;
                    if !reviewing {
                        return Ok(());
                    }
                    self.actions.root()
                } else {
                    self.state
                        .used
                        .insert(release.reference.clone(), key.clone());
                    self.audit.text(&release.reference);
                    self.audit.text(key);
                    boundary(CrashPoint::AfterRelease)?;
                    let applied =
                        self.model
                            .dispatch(&mut self.state.world, &offer, &release, now)?;
                    if !present(applied.receipt) {
                        return Err(Error::Invalid("missing dispatch receipt"));
                    }
                    self.state.update(applied.outcome, &mut self.audit)?;
                    self.record(
                        &offer,
                        actor,
                        &release.by,
                        Some(release.applied.digest()),
                        None,
                    )?;
                    applied.receipt
                }
            }
            Route::Hold { until, ref by } | Route::Information { until, ref by } => {
                if until <= now || !token(by) {
                    return Err(Error::Invalid("nonadvancing review"));
                }
                let label = if matches!(&route, Route::Hold { .. }) {
                    "hold"
                } else {
                    "information"
                };
                self.record(&offer, actor, &format!("{label}.{by}"), None, None)?;
                if reviewing {
                    self.state
                        .obligations
                        .get_mut(&ob_id)
                        .filter(|ob| ob.source == source)
                        .ok_or(Error::KeyConflict)?
                        .due = until;
                } else {
                    self.state.update(
                        Outcome {
                            changes: vec![Change::Open(Obligation {
                                id: ob_id,
                                duty: crate::Duty::Effect,
                                source,
                                due: until,
                            })],
                            ..Outcome::default()
                        },
                        &mut self.audit,
                    )?;
                }
                self.state.pending.insert(
                    key.clone(),
                    Review {
                        offer,
                        due: until,
                        priority,
                        controller,
                    },
                );
                return Ok(());
            }
        };
        self.state.receipts.insert(key.clone(), receipt);
        if reviewing {
            self.state.update(
                Outcome {
                    changes: vec![Change::Settle {
                        id: ob_id,
                        source,
                        receipt,
                    }],
                    ..Outcome::default()
                },
                &mut self.audit,
            )?;
        }
        Ok(())
    }
}
