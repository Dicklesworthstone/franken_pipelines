use super::*;
use crate::RoleKind;
use crate::effect::{Event, Phase};
use fpline_core::EffectDigest;
use fpline_envelope::IdempotencyKey;
use std::collections::BTreeMap;

/// No role, policy, signer, budget or token in the input to the plant.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Applied {
    pub world: WorldId,
    pub destination: ScopeId,
    pub action: EffectDigest,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SimAct {
    pub world_id: WorldId,
    pub role: RoleKind,
    pub effect_digest: EffectDigest,
    pub actor: ScopeId,
}
impl SimAct {
    pub fn id(&self) -> Digest {
        hash(&frame(
            b"fpline.sim-act/1\0",
            &[
                &self.world_id.to_canonical_bytes(),
                self.role.as_str().as_bytes(),
                self.effect_digest.as_bytes(),
                self.actor.as_str().as_bytes(),
            ],
        ))
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Intent {
    id: Digest,
    key: IdempotencyKey,
    proposed: EffectDigest,
    action: Applied,
    act: SimAct,
    reference: Digest,
    pub(super) release_index: u64,
}
impl Intent {
    pub(super) fn bind(entry: &Entry, release_index: u64, reference: Digest) -> Self {
        let request = &entry.request;
        let world = request.key.world();
        let id = hash(&frame(
            b"fpline.gym.dispatch/1\0",
            &[
                &world.to_canonical_bytes(),
                request.key.to_string().as_bytes(),
                entry.effect.digest().as_bytes(),
                request.recipient.as_str().as_bytes(),
                entry.frozen.releasable.as_bytes(),
            ],
        ));
        Self {
            id,
            key: request.key.clone(),
            proposed: request.payload,
            action: Applied {
                world: world.clone(),
                destination: request.recipient.clone(),
                action: entry.frozen.releasable,
            },
            act: SimAct {
                world_id: world.clone(),
                role: entry.frozen.role.kind(),
                effect_digest: entry.effect.digest(),
                actor: entry.preparer.clone(),
            },
            reference,
            release_index,
        }
    }
    pub const fn id(&self) -> Digest {
        self.id
    }
    pub fn key(&self) -> &IdempotencyKey {
        &self.key
    }
    pub fn applied(&self) -> &Applied {
        &self.action
    }
    pub fn act(&self) -> &SimAct {
        &self.act
    }
    pub fn opaque_reference(&self) -> String {
        format!("tok_{}", self.reference)
    }
}

/// Receiver evidence binds both payloads, destination, application and
/// original intent. Only a receiver can construct it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Receipt {
    id: Digest,
    intent: Digest,
    effect: EffectDigest,
    proposed: EffectDigest,
    applied: Applied,
    response: Digest,
    provenance: Digest,
}
impl Receipt {
    pub fn id(&self) -> String {
        format!("rcpt_{}", self.id)
    }
    pub const fn intent(&self) -> Digest {
        self.intent
    }
    pub const fn effect(&self) -> EffectDigest {
        self.effect
    }
    pub const fn proposed(&self) -> EffectDigest {
        self.proposed
    }
    pub const fn released(&self) -> EffectDigest {
        self.applied.action
    }
    pub fn applied(&self) -> &Applied {
        &self.applied
    }
    pub const fn response(&self) -> Digest {
        self.response
    }
    pub const fn provenance(&self) -> Digest {
        self.provenance
    }
    pub fn shielded(&self) -> bool {
        self.proposed != self.applied.action
    }
    fn matches(&self, intent: &Intent) -> Admission<()> {
        same_sim(&intent.action.world, &self.applied.world)?;
        if self.intent != intent.id
            || self.effect != intent.act.effect_digest
            || self.applied != intent.action
            || self.proposed != intent.proposed
        {
            return Err(Refusal::Stale);
        }
        Ok(())
    }
}

/// A simulated destination's ledger is part of the sealed candidate.
/// The physical callback is never run twice for the same intent.
pub struct Receiver {
    world: WorldId,
    destination: ScopeId,
    receipts: BTreeMap<Digest, Receipt>,
}
impl Receiver {
    pub fn new(world: WorldId, destination: ScopeId) -> Admission<Self> {
        same_sim(&world, &world)?;
        Ok(Self {
            world,
            destination,
            receipts: BTreeMap::new(),
        })
    }
    fn check(&self, intent: &Intent) -> Admission<()> {
        same_sim(&self.world, &intent.action.world)?;
        if intent.action.destination != self.destination {
            return Err(Refusal::Role);
        }
        Ok(())
    }
    pub fn deliver(
        &mut self,
        intent: &Intent,
        apply: impl FnOnce(&Applied) -> Admission<Digest>,
    ) -> Admission<Receipt> {
        self.check(intent)?;
        if let Some(prior) = self.receipts.get(&intent.id) {
            return Ok(prior.clone());
        }
        let response = apply(&intent.action)?;
        let provenance = hash(&frame(
            b"fpline.gym.ack/1\0",
            &[
                &self.world.to_canonical_bytes(),
                self.destination.as_str().as_bytes(),
                intent.id.as_bytes(),
                response.as_bytes(),
            ],
        ));
        let id = hash(&frame(
            b"fpline.gym.receipt/1\0",
            &[
                provenance.as_bytes(),
                intent.proposed.as_bytes(),
                intent.action.action.as_bytes(),
                intent.act.effect_digest.as_bytes(),
            ],
        ));
        let receipt = Receipt {
            id,
            intent: intent.id,
            effect: intent.act.effect_digest,
            proposed: intent.proposed,
            applied: intent.action.clone(),
            response,
            provenance,
        };
        self.receipts.insert(intent.id, receipt.clone());
        Ok(receipt)
    }
    pub fn lookup(&self, intent: &Intent) -> Admission<Probe> {
        self.check(intent)?;
        Ok(self
            .receipts
            .get(&intent.id)
            .cloned()
            .map_or(Probe::Indeterminate, Probe::Applied))
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Probe {
    Indeterminate,
    Retry506,
    Retry518,
    Applied(Receipt),
    /// Requires explicit destination evidence. An empty lookup is insufficient.
    ConfirmedAbsent {
        intent: Digest,
        destination: ScopeId,
        evidence: Digest,
    },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Repair {
    pub key: IdempotencyKey,
    pub previous: Option<IdempotencyKey>,
    pub intent: Digest,
    pub outcome: Probe,
    pub phase: Phase,
    caller: ScopeId,
}

impl Gym {
    pub fn dispatch(&mut self, expected: EffectDigest) -> Admission<Intent> {
        let intent = self.entry(expected)?.intent.clone().ok_or(Refusal::Stale)?;
        self.transition(expected, Event::Deliver)?;
        Ok(intent)
    }
    pub fn unknown(&mut self, digest: EffectDigest) -> Admission<()> {
        self.transition(digest, Event::DeliveryUnknown)?;
        Ok(())
    }
    pub fn acknowledge(&mut self, expected: EffectDigest, ack: Receipt) -> Admission<()> {
        ack.matches(
            self.entry(expected)?
                .intent
                .as_ref()
                .ok_or(Refusal::Stale)?,
        )?;
        self.transition(expected, Event::Acknowledge)?.receipt = Some(ack);
        Ok(())
    }
    pub fn finish(&mut self, expected: EffectDigest) -> Admission<()> {
        self.transition(expected, Event::Reconcile)?;
        Ok(())
    }

    /// Probes never re-dispatch. The destination is queried only after
    /// authorization, replay lookup and comparison with the latest attempt.
    pub fn reconcile(
        &mut self,
        caller: &Session<'_>,
        original: &IdempotencyKey,
        key: IdempotencyKey,
        previous: Option<IdempotencyKey>,
        probe: impl FnOnce(&Intent) -> Admission<Probe>,
    ) -> Admission<Repair> {
        same_sim(self.world(), original.world())?;
        same_sim(self.world(), key.world())?;
        if let Some(p) = previous.as_ref() {
            same_sim(self.world(), p.world())?;
        }
        let p = self.walls.principal(caller)?;
        let digest = *self.keys.get(&original.to_string()).ok_or(Refusal::Stale)?;
        let entry = self.entry(digest)?;
        if p.id() != &entry.preparer || !p.can_read(&entry.label) {
            return Err(Refusal::Role);
        }
        caller.require_scope(self.walls.pin(), entry.frozen.role.scope())?;
        if key.family() != "reconcile"
            || key.scope() != original.scope()
            || key.subject() != entry.effect.id()
            || key.time_coordinate() != "NT"
        {
            return Err(Refusal::Stale);
        }
        if let Some(old) = entry.repairs.iter().find(|r| r.key == key) {
            if &old.caller != p.id() || old.previous != previous {
                return Err(Refusal::Conflict);
            }
            return Ok(Repair {
                phase: entry.effect.phase(),
                ..old.clone()
            });
        }
        if entry.effect.phase() != Phase::Indeterminate {
            return Err(Refusal::Stale);
        }
        match entry.repairs.last() {
            None if previous.is_none() && key.generation() == 0 => {}
            Some(prior)
                if previous.as_ref() == Some(&prior.key)
                    && prior.key.generation().checked_add(1) == Some(key.generation())
                    && matches!(
                        prior.outcome,
                        Probe::Indeterminate | Probe::Retry506 | Probe::Retry518
                    ) => {}
            _ => return Err(Refusal::Stale),
        }
        let intent = entry.intent.as_ref().ok_or(Refusal::Stale)?;
        let outcome = probe(intent)?;
        let event = match &outcome {
            Probe::Indeterminate | Probe::Retry506 | Probe::Retry518 => Event::ProbeUnknown,
            Probe::Applied(ack) => {
                ack.matches(intent)?;
                Event::ProbeApplied
            }
            Probe::ConfirmedAbsent {
                intent: id,
                destination,
                evidence,
            } if id == &intent.id
                && destination == &intent.action.destination
                && evidence.as_bytes() != &[0; 32] =>
            {
                Event::ProbeNotApplied
            }
            Probe::ConfirmedAbsent { .. } => return Err(Refusal::Stale),
        };
        let id = intent.id;
        let entry = self.transition(digest, event)?;
        if let Probe::Applied(ack) = &outcome {
            entry.receipt = Some(ack.clone());
        }
        let result = Repair {
            key,
            previous,
            intent: id,
            outcome,
            phase: entry.effect.phase(),
            caller: caller.principal_id().clone(),
        };
        entry.repairs.push(result.clone());
        Ok(result)
    }
}
