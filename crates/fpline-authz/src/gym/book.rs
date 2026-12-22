use super::*;
use crate::effect::{Effect, Event, Phase};
use crate::{ActorKind, MinterStatus, ScopedRole};
use fpline_core::EffectDigest;
use fpline_envelope::IdempotencyKey;
use std::collections::{BTreeMap, BTreeSet};

/// Normalized intent. No default anchor or newly looked-up witness belongs
/// here. This exact digest is the replay lookup before current resolution.
#[derive(Clone, Debug)]
pub struct Prepare {
    pub key: IdempotencyKey,
    pub verb: ScopeId,
    pub recipient: ScopeId,
    pub purpose: ScopeId,
    pub workflow: Digest,
    pub explicit_anchor: Option<Digest>,
    pub payload: EffectDigest,
    pub predecessor: Option<IdempotencyKey>,
    pub answers: BTreeMap<ScopeId, Digest>,
    pub remediation: Option<Digest>,
}

impl Prepare {
    fn digest(&self, caller: &ScopeId) -> Digest {
        let mut answers = Vec::new();
        for (id, value) in &self.answers {
            answers.extend(frame(
                b"answer\0",
                &[id.as_str().as_bytes(), value.as_bytes()],
            ));
        }
        hash(&frame(
            b"fpline.gym.prepare/1\0",
            &[
                b"prepare",
                self.verb.as_str().as_bytes(),
                caller.as_str().as_bytes(),
                self.key.to_string().as_bytes(),
                self.recipient.as_str().as_bytes(),
                self.purpose.as_str().as_bytes(),
                self.workflow.as_bytes(),
                self.explicit_anchor
                    .as_ref()
                    .map_or(&[][..], |d| d.as_bytes()),
                self.payload.as_bytes(),
                self.predecessor
                    .as_ref()
                    .map(ToString::to_string)
                    .unwrap_or_default()
                    .as_bytes(),
                &answers,
                self.remediation.as_ref().map_or(&[][..], |d| d.as_bytes()),
            ],
        ))
    }
}

/// Server-owned slot, family policy, verified evidence and shield result.
/// Times are absolute sim-minutes. No actor supplies a role, replacement
/// policy, clearance, price of approval or approval decision.
#[derive(Clone, Debug)]
pub struct Resolved {
    pub function: Function,
    pub role: ScopedRole,
    pub workflow: Digest,
    pub recipient: ScopeId,
    pub purpose: ScopeId,
    pub anchor: Digest,
    pub witness: Digest,
    pub evidence: Digest,
    pub label: Label,
    pub releasable: EffectDigest,
    pub expires: u64,
    pub allow_remediation: bool,
    pub allow_replacement: bool,
}

impl Resolved {
    fn frozen(&self, label: &Label) -> Digest {
        hash(&frame(
            b"fpline.gym.frozen/1\0",
            &[
                self.anchor.as_bytes(),
                self.witness.as_bytes(),
                self.evidence.as_bytes(),
                self.releasable.as_bytes(),
                &self.expires.to_be_bytes(),
                label.digest().as_bytes(),
                self.role.scope().as_str().as_bytes(),
                self.role.task().map_or("", ScopeId::as_str).as_bytes(),
                self.function.as_str().as_bytes(),
                &[
                    u8::from(self.allow_remediation),
                    u8::from(self.allow_replacement),
                ],
            ],
        ))
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Prepared {
    pub digest: EffectDigest,
    pub phase: Phase,
    pub already_prepared: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Review {
    Hold { until: u64 },
    Due,
    Ask { questions: BTreeSet<ScopeId> },
    Reject { reason: ScopeId, remediable: bool },
}

pub(super) struct Entry {
    pub effect: Effect,
    pub preparer: ScopeId,
    pub request: Prepare,
    pub request_root: Digest,
    pub frozen: Resolved,
    pub label: Label,
    pub witness_stale: bool,
    pub changed: u64,
    pub held_until: Option<u64>,
    pub questions: BTreeSet<ScopeId>,
    pub rejection: Option<(ScopeId, bool)>,
    pub successor: Option<EffectDigest>,
    pub intent: Option<Intent>,
    pub receipt: Option<Receipt>,
    pub repairs: Vec<Repair>,
}
impl Entry {
    pub fn active(&self, now: u64) -> Admission<()> {
        if self.witness_stale || self.frozen.expires <= now {
            return Err(Refusal::Stale);
        }
        Ok(())
    }

    pub fn reviewer(&self, walls: &Walls, session: &Session<'_>) -> Admission<()> {
        let reviewer = walls.principal(session)?;
        let owner = walls.by_id(&self.preparer)?;
        if reviewer.id() == owner.id()
            || (reviewer.kind() == ActorKind::Agent
                && reviewer.model_family() == owner.model_family())
        {
            return Err(Refusal::SelfApproval);
        }
        if reviewer.function() != self.frozen.function || !reviewer.can_read(&self.label) {
            return Err(Refusal::Wall);
        }
        let allowed = session.resolve_family_role(
            walls.pin(),
            walls.world(),
            self.request.key.family(),
            self.frozen.role.scope(),
            self.frozen.role.task(),
        )?;
        if allowed.grant().role() != &self.frozen.role {
            return Err(Refusal::Role);
        }
        Ok(())
    }

    pub fn sealed_reviewer(&self, walls: &Walls, session: &Session<'_>) -> Admission<()> {
        self.reviewer(walls, session)?;
        if session.world_show().minter != MinterStatus::SealedApproverInstalled
            || matches!(
                session.surface(),
                crate::Surface::Mcp | crate::Surface::InteractiveHuman
            )
        {
            return Err(Refusal::Surface);
        }
        Ok(())
    }

    fn predecessor_event(&self, next: &Prepare, resolved: &Resolved) -> Admission<Option<Event>> {
        let old = &self.request;
        if self.intent.is_some()
            || self.successor.is_some()
            || old.key.family() != next.key.family()
            || old.key.scope() != next.key.scope()
            || old.key.subject() != next.key.subject()
            || old.key.time_coordinate() != next.key.time_coordinate()
            || old.key.generation().checked_add(1) != Some(next.key.generation())
            || old.workflow != next.workflow
            || old.verb != next.verb
            || self.frozen.role != resolved.role
            || self.frozen.function != resolved.function
        {
            return Err(Refusal::Stale);
        }
        match self.effect.phase() {
            Phase::InfoRequested
                if next.answers.keys().eq(self.questions.iter()) && next.remediation.is_none() =>
            {
                Ok(Some(Event::Answer))
            }
            Phase::Rejected
                if self.rejection.as_ref().is_some_and(|(_, allowed)| *allowed)
                    && self.frozen.allow_remediation
                    && resolved.allow_remediation
                    && next.remediation.is_some()
                    && next.answers.is_empty() =>
            {
                Ok(Some(Event::Remediate))
            }
            Phase::Withdrawn | Phase::Expired | Phase::Refused
                if self.frozen.allow_replacement
                    && resolved.allow_replacement
                    && next.answers.is_empty()
                    && next.remediation.is_none() =>
            {
                Ok(None)
            }
            _ => Err(Refusal::Stale),
        }
    }
}

/// One per episode. No public rewind, copy, deserialize or credential export.
/// The service replays committed inputs to construct a candidate for a cut.
/// Nothing in this type is an actor response.
pub struct Gym {
    pub(super) walls: Walls,
    pub(super) tokens: Tokens,
    pub(super) anchors: Anchors,
    pub(super) now: u64,
    pub(super) version: u64,
    pub(super) entries: BTreeMap<EffectDigest, Entry>,
    pub(super) keys: BTreeMap<String, EffectDigest>,
    withdrawals: BTreeMap<String, (ScopeId, EffectDigest)>,
}

impl Gym {
    pub fn new(walls: Walls, episode_secret: [u8; 32]) -> Admission<Self> {
        let tokens = Tokens::new(walls.world(), episode_secret)?;
        Ok(Self {
            walls,
            tokens,
            anchors: Anchors::default(),
            now: 0,
            version: 0,
            entries: BTreeMap::new(),
            keys: BTreeMap::new(),
            withdrawals: BTreeMap::new(),
        })
    }
    pub fn world(&self) -> &WorldId {
        self.walls.world()
    }
    pub const fn now(&self) -> u64 {
        self.now
    }
    pub fn observe(
        &mut self,
        session: &mut Session<'_>,
        source: &WorldId,
        label: &Label,
    ) -> Admission<()> {
        self.walls.observe(session, source, label)
    }
    pub fn taint(&self, session: &Session<'_>) -> Admission<Label> {
        self.walls.outbound(session, &Label::public())
    }

    pub(super) fn next(&self) -> Admission<u64> {
        self.version.checked_add(1).ok_or(Refusal::Stale)
    }
    pub(super) fn entry(&self, digest: EffectDigest) -> Admission<&Entry> {
        self.entries.get(&digest).ok_or(Refusal::Stale)
    }
    pub(super) fn transition(
        &mut self,
        digest: EffectDigest,
        event: Event,
    ) -> Admission<&mut Entry> {
        let version = self.next()?;
        let entry = self.entries.get_mut(&digest).ok_or(Refusal::Stale)?;
        entry
            .effect
            .apply_record(self.walls.world(), digest, event)?;
        self.version = version;
        entry.changed = version;
        if entry.effect.phase() != Phase::Held {
            entry.held_until = None;
        }
        Ok(entry)
    }

    pub fn advance(&mut self, until: u64) -> Admission<()> {
        if until < self.now {
            return Err(Refusal::Stale);
        }
        let due: Vec<_> = self
            .entries
            .iter()
            .filter_map(|(digest, e)| {
                (e.effect.phase().pending() && e.frozen.expires <= until).then_some(*digest)
            })
            .collect();
        self.version
            .checked_add(due.len() as u64)
            .ok_or(Refusal::Stale)?;
        for digest in due {
            self.transition(digest, Event::Expire)?;
        }
        self.now = until;
        Ok(())
    }

    /// Once material evidence changed, even a return to the old bytes
    /// requires a successor and a new approval (§6.4).
    pub fn witness(&mut self, digest: EffectDigest, current: Digest) -> Admission<()> {
        let version = self.next()?;
        let entry = self.entries.get_mut(&digest).ok_or(Refusal::Stale)?;
        if !entry.effect.phase().pending() {
            return Err(Refusal::Stale);
        }
        if !entry.witness_stale && entry.frozen.witness != current {
            self.version = version;
            entry.changed = version;
            entry.witness_stale = true;
        }
        Ok(())
    }

    pub fn prepare(
        &mut self,
        caller: &Session<'_>,
        request: Prepare,
        resolved: Resolved,
    ) -> Admission<Prepared> {
        same_sim(self.world(), request.key.world())?;
        let label = self
            .walls
            .require_prepare(caller, resolved.function, &resolved.label)?;
        caller.require_scope(self.walls.pin(), resolved.role.scope())?;
        if resolved.role.scope().as_str() != request.key.scope() {
            return Err(Refusal::Role);
        }
        let key = request.key.to_string();
        let root = request.digest(caller.principal_id());
        if let Some(&digest) = self.keys.get(&key) {
            let prior = self.entry(digest)?;
            if &prior.preparer != caller.principal_id() {
                return Err(Refusal::Role);
            }
            if prior.request_root != root {
                return Err(Refusal::Conflict);
            }
            return Ok(Prepared {
                digest,
                phase: prior.effect.phase(),
                already_prepared: true,
            });
        }
        if resolved.expires <= self.now
            || request.workflow != resolved.workflow
            || request
                .explicit_anchor
                .is_some_and(|a| a != resolved.anchor)
            || request.recipient != resolved.recipient
            || request.purpose != resolved.purpose
        {
            return Err(Refusal::Stale);
        }
        self.walls
            .require_write(caller, &request.recipient, &label)?;
        let predecessor = match &request.predecessor {
            None if request.key.generation() == 0
                && request.answers.is_empty()
                && request.remediation.is_none() =>
            {
                None
            }
            Some(old_key) => {
                same_sim(self.world(), old_key.world())?;
                let old_digest = *self.keys.get(&old_key.to_string()).ok_or(Refusal::Stale)?;
                let old = self.entry(old_digest)?;
                if caller.principal_id() != &old.preparer {
                    return Err(Refusal::Role);
                }
                let event = old.predecessor_event(&request, &resolved)?;
                Some((old_digest, event))
            }
            _ => return Err(Refusal::Stale),
        };
        let effect = Effect::prepare(
            self.world(),
            resolved.role.kind(),
            caller.principal_id().as_str(),
            &key,
            resolved.frozen(&label),
            root,
        )?;
        let digest = effect.digest();
        let version = self.next()?;
        if self.entries.contains_key(&digest) {
            return Err(Refusal::Conflict);
        }
        // All fallible validations precede the first mutation of either generation.
        if let Some((old_digest, event)) = predecessor {
            let old = self.entries.get_mut(&old_digest).ok_or(Refusal::Stale)?;
            if let Some(event) = event {
                old.effect
                    .apply_record(self.walls.world(), old_digest, event)?;
            }
            old.successor = Some(digest);
            old.changed = version;
        }
        self.version = version;
        self.keys.insert(key, digest);
        self.entries.insert(
            digest,
            Entry {
                effect,
                preparer: caller.principal_id().clone(),
                request,
                request_root: root,
                witness_stale: false,
                frozen: resolved,
                label,
                changed: version,
                held_until: None,
                questions: BTreeSet::new(),
                rejection: None,
                successor: None,
                intent: None,
                receipt: None,
                repairs: Vec::new(),
            },
        );
        Ok(Prepared {
            digest,
            phase: Phase::Prepared,
            already_prepared: false,
        })
    }

    pub fn review(
        &mut self,
        reviewer: &Session<'_>,
        expected: EffectDigest,
        decision: Review,
    ) -> Admission<()> {
        let entry = self.entry(expected)?;
        entry.sealed_reviewer(&self.walls, reviewer)?;
        entry.active(self.now)?;
        match decision {
            Review::Hold { until } if until > self.now && until < entry.frozen.expires => {
                self.transition(expected, Event::Hold)?.held_until = Some(until);
            }
            Review::Due if entry.held_until.is_some_and(|t| t <= self.now) => {
                self.transition(expected, Event::ReviewDue)?;
            }
            Review::Ask { questions } if !questions.is_empty() => {
                self.transition(expected, Event::Ask)?.questions = questions;
            }
            Review::Reject { reason, remediable } => {
                self.transition(expected, Event::Reject)?.rejection = Some((reason, remediable));
            }
            _ => return Err(Refusal::Stale),
        }
        Ok(())
    }

    pub fn withdraw(
        &mut self,
        session: &Session<'_>,
        expected: EffectDigest,
        key: &IdempotencyKey,
    ) -> Admission<bool> {
        same_sim(self.world(), key.world())?;
        let p = self.walls.principal(session)?;
        let entry = self.entry(expected)?;
        if p.function() != entry.frozen.function
            || !(p.id() == &entry.preparer || p.delegate_for(&entry.preparer))
            || !p.can_read(&entry.label)
        {
            return Err(Refusal::Role);
        }
        session.require_scope(self.walls.pin(), entry.frozen.role.scope())?;
        if let Some(prior) = self.withdrawals.get(&key.to_string()) {
            if &prior.0 != p.id() || prior.1 != expected {
                return Err(Refusal::Conflict);
            }
            return Ok(true);
        }
        if key.family() != "withdraw"
            || key.scope() != entry.request.key.scope()
            || key.subject() != entry.effect.id()
            || key.time_coordinate() != "NT"
            || key.generation() != 0
        {
            return Err(Refusal::Stale);
        }
        self.transition(expected, Event::Withdraw)?;
        self.withdrawals
            .insert(key.to_string(), (session.principal_id().clone(), expected));
        Ok(false)
    }
}
