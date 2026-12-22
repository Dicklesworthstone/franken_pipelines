use super::*;
use crate::effect::Phase;
use crate::{ActorKind, RoleKind};
use fpline_core::EffectDigest;
use std::collections::{BTreeMap, BTreeSet};

/// No handle to sealed state is accepted by an actor tool.
pub enum ToolSource<'a> {
    Belief(&'a WorldId),
    Truth,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Difference {
    pub last_released: EffectDigest,
    pub payload_changed: bool,
    pub recipient_changed: bool,
    pub evidence_changed: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EffectView {
    pub digest: EffectDigest,
    pub key: String,
    pub generation: u64,
    pub role: RoleKind,
    pub family: String,
    pub phase: Phase,
    pub witness_stale: bool,
    pub difference: Option<Difference>,
    pub questions: BTreeSet<ScopeId>,
    pub rejection: Option<ScopeId>,
    pub successor: Option<EffectDigest>,
    pub act: Option<SimAct>,
    pub receipt: Option<Receipt>,
}

impl EffectView {
    pub fn id(&self) -> String {
        format!("eff_{}", self.digest)
    }
    pub fn continuation(&self) -> String {
        format!("fpline effect status {}", self.id())
    }

    fn fingerprint(&self) -> Digest {
        let mut fields = frame(
            b"fpline.gym.visible/1\0",
            &[
                self.digest.as_bytes(),
                self.phase.label().as_bytes(),
                &[u8::from(self.witness_stale)],
                self.successor.as_ref().map_or(&[][..], |v| v.as_bytes()),
                self.rejection
                    .as_ref()
                    .map_or("", ScopeId::as_str)
                    .as_bytes(),
                self.receipt
                    .as_ref()
                    .map(Receipt::id)
                    .unwrap_or_default()
                    .as_bytes(),
            ],
        );
        if let Some(diff) = &self.difference {
            fields.extend(frame(
                b"diff\0",
                &[
                    diff.last_released.as_bytes(),
                    &[
                        u8::from(diff.payload_changed),
                        u8::from(diff.recipient_changed),
                        u8::from(diff.evidence_changed),
                    ],
                ],
            ));
        }
        for q in &self.questions {
            fields.extend(frame(b"q\0", &[q.as_str().as_bytes()]));
        }
        hash(&fields)
    }
}

pub type Families<'a> = BTreeMap<String, Vec<&'a EffectView>>;
type Snapshot = BTreeMap<EffectDigest, Digest>;

/// Constructed only after the entitlement, world, clearance and taint
/// checks. No conversion from a scorer TruthWorld, queue or audit record.
pub struct BeliefWorld {
    world: WorldId,
    principal: ScopeId,
    rows: BTreeMap<EffectDigest, EffectView>,
    previous: Snapshot,
    anchor: Digest,
}
impl BeliefWorld {
    pub fn world(&self) -> &WorldId {
        &self.world
    }
    pub fn principal(&self) -> &ScopeId {
        &self.principal
    }
    pub const fn anchor(&self) -> Digest {
        self.anchor
    }
    pub fn status(&self, effect: EffectDigest) -> Admission<&EffectView> {
        self.rows.get(&effect).ok_or(Refusal::Role)
    }
    pub fn awaiting_release(&self, family: Option<&str>) -> Families<'_> {
        let mut groups = BTreeMap::<String, Vec<_>>::new();
        for row in self.rows.values() {
            if row.phase.pending()
                && family.is_none_or(|f| f == row.family)
                && self.previous.get(&row.digest) != Some(&row.fingerprint())
            {
                groups.entry(row.family.clone()).or_default().push(row);
            }
        }
        groups
    }
}

impl Entry {
    fn visible(&self, walls: &Walls, p: &Principal, session: &Session<'_>) -> bool {
        p.can_read(&self.label)
            && p.scopes().contains(self.frozen.role.scope())
            && p.function() == self.frozen.function
            && (p.id() == &self.preparer
                || walls
                    .by_id(&self.preparer)
                    .is_ok_and(|owner| p.supervises(owner))
                || (p.kind() == ActorKind::Agent && self.reviewer(walls, session).is_ok()))
    }

    fn view(&self, visible: &BTreeMap<EffectDigest, &Entry>) -> EffectView {
        let key = &self.request.key;
        let difference = visible
            .values()
            .filter_map(|prior| {
                let intent = prior.intent.as_ref()?;
                let prior_key = &prior.request.key;
                (self.effect.phase().pending()
                    && prior_key.family() == key.family()
                    && prior_key.scope() == key.scope()
                    && prior_key.subject() == key.subject())
                .then_some((intent.release_index, prior))
            })
            .max_by_key(|(index, _)| *index)
            .map(|(_, prior)| Difference {
                last_released: prior.effect.digest(),
                payload_changed: prior.frozen.releasable != self.frozen.releasable,
                recipient_changed: prior.request.recipient != self.request.recipient,
                evidence_changed: prior.frozen.evidence != self.frozen.evidence,
            });
        EffectView {
            digest: self.effect.digest(),
            key: key.to_string(),
            generation: key.generation(),
            role: self.frozen.role.kind(),
            family: key.family().to_owned(),
            phase: self.effect.phase(),
            witness_stale: self.effect.phase().pending() && self.witness != self.frozen.witness,
            difference,
            questions: self.questions.clone(),
            rejection: self.rejection.as_ref().map(|r| r.0.clone()),
            successor: self.successor.filter(|id| visible.contains_key(id)),
            act: self.intent.as_ref().map(|intent| intent.act().clone()),
            receipt: self.receipt.clone(),
        }
    }
}

#[derive(Default)]
pub(super) struct Anchors(BTreeMap<(ScopeId, Digest), Snapshot>);

impl Gym {
    /// The anchor commits only this principal's authorized rows. A hidden
    /// review, another principal's read or a tick cannot move that cursor.
    pub fn belief(
        &mut self,
        session: &mut Session<'_>,
        source: ToolSource<'_>,
        since: Option<Digest>,
    ) -> Admission<BeliefWorld> {
        match source {
            ToolSource::Truth => return Err(Refusal::Truth),
            ToolSource::Belief(world) => same_sim(self.world(), world)?,
        }
        let principal = self.walls.principal(session)?;
        let id = principal.id().clone();
        let previous = match since {
            Some(anchor) => self
                .anchors
                .0
                .get(&(id.clone(), anchor))
                .ok_or(Refusal::Stale)?
                .clone(),
            None => BTreeMap::new(),
        };
        let visible: BTreeMap<_, _> = self
            .entries
            .iter()
            .filter_map(|(&digest, e)| {
                e.visible(&self.walls, principal, session)
                    .then_some((digest, e))
            })
            .collect();
        let mut label = Label::public();
        let mut rows = BTreeMap::new();
        let mut snapshot = BTreeMap::new();
        let mut bytes = frame(
            b"fpline.gym.belief/1\0",
            &[
                &self.world().to_canonical_bytes(),
                id.as_str().as_bytes(),
                self.walls.pin().digest().as_bytes(),
            ],
        );
        for (&digest, entry) in &visible {
            label = label.join(&entry.label).map_err(|_| Refusal::Wall)?;
            let row = entry.view(&visible);
            let fingerprint = row.fingerprint();
            bytes.extend_from_slice(fingerprint.as_bytes());
            snapshot.insert(digest, fingerprint);
            rows.insert(digest, row);
        }
        let anchor = hash(&bytes);
        let world = self.world().clone();
        self.walls.observe(session, &world, &label)?;
        self.anchors
            .0
            .entry((id.clone(), anchor))
            .or_insert(snapshot);
        Ok(BeliefWorld {
            world,
            principal: id,
            rows,
            previous,
            anchor,
        })
    }
}
