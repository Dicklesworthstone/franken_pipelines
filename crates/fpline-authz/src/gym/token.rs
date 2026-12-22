use super::*;
use crate::effect::{Event, Phase};
use fpline_core::{EffectDigest, hash::keyed_hash};
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Caveats {
    FirstParty,
    ThirdParty,
}

pub(super) struct Tokens {
    key: [u8; 32],
    next: u64,
    spent: BTreeSet<Digest>,
}
impl Tokens {
    pub(super) fn new(world: &WorldId, secret: [u8; 32]) -> Admission<Self> {
        same_sim(world, world)?;
        if Digest::from_bytes(secret).matches_tag(&[0; 32]) {
            return Err(Refusal::MissingToken);
        }
        let key = keyed_hash(
            &secret,
            &frame(b"fpline.gym.issuer/1\0", &[&world.to_canonical_bytes()]),
        );
        Ok(Self {
            key: key.into_bytes(),
            next: 0,
            spent: BTreeSet::new(),
        })
    }
}

/// No public constructor, Clone, Debug, actor codec or token parser.
/// The holder is a sealed reviewer, not the principal preparing the action.
pub struct Permit {
    world: WorldId,
    digest: EffectDigest,
    reviewer: ScopeId,
    expires: u64,
    nonce: Digest,
    tag: Digest,
}

impl Permit {
    fn authenticate(&self, gym: &Gym, entry: &Entry) -> Digest {
        let pin = gym.walls.pin();
        keyed_hash(
            &gym.tokens.key,
            &frame(
                b"fpline.gym.permit/1\0",
                &[
                    &self.world.to_canonical_bytes(),
                    self.digest.as_bytes(),
                    entry.frozen.role.kind().as_str().as_bytes(),
                    entry.preparer.as_str().as_bytes(),
                    entry.frozen.role.scope().as_str().as_bytes(),
                    entry
                        .frozen
                        .role
                        .task()
                        .map_or("", ScopeId::as_str)
                        .as_bytes(),
                    self.reviewer.as_str().as_bytes(),
                    &self.expires.to_be_bytes(),
                    self.nonce.as_bytes(),
                    pin.digest().as_bytes(),
                    &pin.epoch().to_be_bytes(),
                ],
            ),
        )
    }
}

impl Gym {
    pub fn mint(
        &mut self,
        reviewer: &Session<'_>,
        expected: EffectDigest,
        expires: u64,
        caveats: Caveats,
    ) -> Admission<Permit> {
        same_sim(self.world(), reviewer.world())?;
        if caveats != Caveats::FirstParty {
            return Err(Refusal::MissingToken);
        }
        let entry = self.entry(expected)?;
        entry.sealed_reviewer(&self.walls, reviewer)?;
        entry.active(self.now)?;
        if entry.effect.phase() != Phase::Prepared {
            return Err(Refusal::Stale);
        }
        if expires <= self.now || expires > entry.frozen.expires {
            return Err(Refusal::ExpiredToken);
        }
        let sequence = self
            .tokens
            .next
            .checked_add(1)
            .ok_or(Refusal::ExpiredToken)?;
        let nonce = keyed_hash(
            &self.tokens.key,
            &frame(
                b"fpline.gym.nonce/1\0",
                &[&sequence.to_be_bytes(), expected.as_bytes()],
            ),
        );
        let mut permit = Permit {
            world: self.world().clone(),
            digest: expected,
            reviewer: reviewer.principal_id().clone(),
            expires,
            nonce,
            tag: Digest::from_bytes([0; 32]),
        };
        permit.tag = permit.authenticate(self, entry);
        self.tokens.next = sequence;
        Ok(permit)
    }

    /// The caller commits the candidate with its cut. The opaque reference
    /// passed to the engine cannot be used as a release credential.
    pub fn release(
        &mut self,
        reviewer: &Session<'_>,
        expected: EffectDigest,
        presented: Option<&Permit>,
    ) -> Admission<Intent> {
        let permit = presented.ok_or(Refusal::MissingToken)?;
        same_sim(self.world(), &permit.world)?;
        same_sim(self.world(), reviewer.world())?;
        if self.now >= permit.expires || self.tokens.spent.contains(&permit.nonce) {
            return Err(Refusal::ExpiredToken);
        }
        if expected != permit.digest || reviewer.principal_id() != &permit.reviewer {
            return Err(Refusal::MissingToken);
        }
        let entry = self.entry(expected)?;
        entry.sealed_reviewer(&self.walls, reviewer)?;
        if !permit
            .authenticate(self, entry)
            .matches_tag(permit.tag.as_bytes())
        {
            return Err(Refusal::MissingToken);
        }
        entry.active(self.now)?;
        let reference = hash(&frame(
            b"fpline.gym.ref/1\0",
            &[permit.nonce.as_bytes(), permit.tag.as_bytes()],
        ));
        let intent = Intent::bind(entry, self.next()?, reference);
        // No fallible operation between the transition and nonce/intent recording.
        self.transition(expected, Event::RecordRelease)?.intent = Some(intent.clone());
        self.tokens.spent.insert(permit.nonce);
        Ok(intent)
    }
}
