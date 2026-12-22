//! Ports implemented by the scorer and domain owners. Calls operate on
//! private candidate state. They must never send a dispatch or read a clock.
use crate::{Bytes, Error, Result, clock::Event, present, token};
use fpline_core::{CanonicalF64, Digest, EffectDigest};
use fpline_gym_contract::{
    ActionEnvelope, BudgetSpec, DigestHex, EngineSpec, EpisodeSpec, Observation, PrincipalScope,
    SimAlias, StepRefusal, Tier,
};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Seat {
    pub principal: String,
    pub scope: PrincipalScope,
    /// Offset in seconds within a turn. The host supplies the elapsed
    /// time. It is never the DES clock.
    pub submit_by: u64,
    pub budget: BudgetSpec,
    pub timeout: Fallback,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Fallback {
    NoActions,
    Controllers,
}

/// The order of seats is the frozen private application order. Actor
/// budgets are disjoint so a sibling timeout cannot reveal a sibling debit.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Registration {
    pub spec: EpisodeSpec,
    pub world: SimAlias,
    pub seats: Vec<Seat>,
    pub publish_at: u64,
    pub channels: BTreeSet<String>,
    /// Registered minimum charge per additional decision. Actual metered
    /// totals still control whenever they exceed these floors.
    pub takeover_costs: BTreeMap<Tier, BudgetSpec>,
    pub seed_commitment: Digest,
    pub campaign_manifest: Digest,
    pub numerics_policy: Digest,
    pub clock: crate::clock::Clock,
}

impl Registration {
    pub(crate) fn binding(&self, revision: Digest) -> Result<Digest> {
        let spec = self.spec.canonicalized()?;
        if spec != self.spec
            || self.seats.is_empty()
            || self.seats.len() != spec.principals.len()
            || self.seats.len() > 256
            || self.publish_at == 0
            || ![
                revision,
                self.seed_commitment,
                self.campaign_manifest,
                self.numerics_policy,
            ]
            .into_iter()
            .all(present)
            || !self.channels.iter().all(|s| token(s))
            || spec.decision_cadence.values().any(|&s| s == 0)
            || spec
                .tiers_controlled
                .iter()
                .any(|t| !spec.decision_cadence.contains_key(t))
            || spec
                .interrupts
                .keys()
                .any(|t| !spec.decision_cadence.contains_key(t))
            || spec
                .decision_cadence
                .keys()
                .any(|t| !spec.controllers.contains_key(t))
            || self.takeover_costs.iter().any(|(t, cost)| {
                !spec.decision_cadence.contains_key(t)
                    || cost.max_steps != 1
                    || cost.max_tokens == 0
                    || cost.max_wall_secs == 0
            })
        {
            return Err(Error::Invalid("incomplete or noncanonical registration"));
        }
        let mut names = BTreeSet::new();
        let mut remaining = spec.budgets.clone();
        let mut b = Bytes::default();
        b.text("fpline.gym.registration/1");
        b.text(self.world.as_str());
        b.digest(self.clock.pin(&spec)?);
        b.digest(self.seed_commitment);
        b.digest(self.campaign_manifest);
        b.digest(self.numerics_policy);
        b.digest(revision);
        b.uint(self.publish_at);
        b.count(self.seats.len());
        for seat in &self.seats {
            if !token(&seat.principal)
                || seat.principal.contains('.')
                || !names.insert(&seat.principal)
                || !spec.principals.contains(&seat.principal)
                || !spec.verb_scope.contains_key(&seat.principal)
                || seat.scope.canonicalized()? != seat.scope
                || seat.submit_by > self.publish_at
                || seat.budget.max_steps == 0
            {
                return Err(Error::Invalid("invalid principal or turn allocation"));
            }
            remaining = debit(&remaining, &seat.budget).ok_or(Error::OverBudget)?;
            b.text(&seat.principal);
            b.blob(
                &fpline_formats::json::encode_sorted(&seat.scope.to_json()?)
                    .map_err(|_| Error::Invalid("invalid principal scope"))?,
            );
            b.uint(seat.submit_by);
            b.budget(&seat.budget);
            b.tag(match seat.timeout {
                Fallback::NoActions => 0,
                Fallback::Controllers => 1,
            });
        }
        b.count(self.channels.len());
        for channel in &self.channels {
            b.text(channel);
        }
        b.count(self.takeover_costs.len());
        for (tier, cost) in &self.takeover_costs {
            b.text(tier.as_str());
            b.budget(cost);
        }
        Ok(b.root())
    }
}

pub(crate) fn debit(left: &BudgetSpec, used: &BudgetSpec) -> Option<BudgetSpec> {
    Some(BudgetSpec {
        max_steps: left.max_steps.checked_sub(used.max_steps)?,
        max_tokens: left.max_tokens.checked_sub(used.max_tokens)?,
        max_tool_calls: left.max_tool_calls.checked_sub(used.max_tool_calls)?,
        max_wall_secs: left.max_wall_secs.checked_sub(used.max_wall_secs)?,
    })
}

/// No floating-point conversion of money, quantities or conservation checks.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WorldState {
    pub exact: Vec<i128>,
    pub trajectory: Vec<CanonicalF64>,
    /// Additional canonical state of the registered model.
    pub private: Vec<u8>,
}

impl WorldState {
    pub fn column_pins(&self) -> (Digest, Digest) {
        let mut exact = Bytes::default();
        for value in &self.exact {
            exact.0.extend(value.to_le_bytes());
        }
        let mut trajectory = Bytes::default();
        for value in &self.trajectory {
            trajectory.0.extend(value.to_le_bytes());
        }
        (exact.root(), trajectory.root())
    }

    pub(crate) fn bind(&self, b: &mut Bytes) {
        b.count(self.exact.len());
        for value in &self.exact {
            b.0.extend(value.to_le_bytes());
        }
        b.count(self.trajectory.len());
        for value in &self.trajectory {
            b.0.extend(value.to_le_bytes());
        }
        b.blob(&self.private);
    }
}

/// A principal can request only the ordered references exposed in its view.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Offer {
    pub tier: Tier,
    pub action: ActionEnvelope,
}

impl Offer {
    pub fn reference(&self) -> Result<ActionRef> {
        let mut b = Bytes::default();
        b.text(self.tier.as_str());
        b.blob(&self.action.encode()?);
        Ok(ActionRef {
            id: self.action.action_id.clone(),
            digest: b.root(),
        })
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct ActionRef {
    pub id: String,
    pub digest: Digest,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct LaneView {
    pub observations: Vec<Observation>,
    pub offers: BTreeMap<String, Offer>,
}

impl LaneView {
    pub(crate) fn validate(&self, seat: &Seat, reg: &Registration, at: i64) -> Result<()> {
        let mut ids = BTreeSet::new();
        for obs in &self.observations {
            obs.validate_for_actor()?;
            if obs.principal_scope != seat.scope
                || obs.stamp.availability_unix_secs > at
                || obs.stamp.recorded_unix_secs > at
                || obs.valid_until_unix_secs.is_some_and(|end| end <= at)
                || !reg.spec.observation_catalogue.contains(&obs.record_type)
                || !ids.insert(&obs.obs_id)
            {
                return Err(Error::Lane);
            }
        }
        for (name, offer) in &self.offers {
            let a = &offer.action;
            if name != &a.action_id
                || a.principal != seat.principal
                || a.idempotency_key.world != reg.world
                || !reg
                    .spec
                    .verb_scope
                    .get(&seat.principal)
                    .is_some_and(|v| v.contains(&a.verb))
                || !reg.spec.decision_cadence.contains_key(&offer.tier)
                || &a.canonicalized()? != a
            {
                return Err(Error::Lane);
            }
        }
        Ok(())
    }

    pub(crate) fn pin(&self) -> Result<Digest> {
        let mut b = Bytes::default();
        b.count(self.observations.len());
        for obs in &self.observations {
            b.blob(&obs.encode()?);
        }
        b.count(self.offers.len());
        for (id, offer) in &self.offers {
            b.text(id);
            b.digest(offer.reference()?.digest);
        }
        Ok(b.root())
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum Duty {
    Nomination,
    Dig,
    FilingDraft,
    FilingAct,
    Effect,
}
impl Duty {
    pub const fn code(self) -> &'static str {
        match self {
            Self::Nomination => "OB-NOM",
            Self::Dig => "OB-DIG",
            Self::FilingDraft => "OB-FILING-DRAFT",
            Self::FilingAct => "OB-FILING-ACT",
            Self::Effect => "OB-EFFECT",
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Obligation {
    pub duty: Duty,
    pub id: String,
    pub due: i64,
    pub source: Digest,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Change {
    Open(Obligation),
    Settle {
        id: String,
        source: Digest,
        receipt: Digest,
    },
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Outcome {
    pub changes: Vec<Change>,
    pub invalid: Vec<String>,
    pub terminated: bool,
    pub trace: Vec<u8>,
}

/// Released effects carry the original proposed digest, an opaque reference,
/// and a possibly limited applied digest. No credential enters this crate.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Release {
    pub proposed: EffectDigest,
    pub applied: EffectDigest,
    pub reference: String,
    pub by: String,
}

impl Release {
    /// Both a DES offer and a durable reviewer cut pass this boundary
    /// after the service verifies authority. A duplicate cannot replace
    /// the first key. The map belongs exclusively to the private candidate.
    pub fn stage(
        &self,
        expected: &DigestHex,
        key: &str,
        used: &mut BTreeMap<String, String>,
    ) -> Result<bool> {
        if expected != &DigestHex::from_digest(self.proposed.digest())
            || key.is_empty()
            || !present(self.applied.digest())
            || !present(self.proposed.digest())
            || !self.reference.starts_with("tok_")
            || !token(&self.reference[4..])
            || !token(&self.by)
        {
            return Err(Error::Invalid("release does not bind proposed action"));
        }
        if used.contains_key(&self.reference) {
            return Ok(false);
        }
        used.insert(self.reference.clone(), key.to_owned());
        Ok(true)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Route {
    Release(Release),
    Hold { until: i64, by: String },
    Information { until: i64, by: String },
    Refuse(StepRefusal),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Dispatch {
    pub receipt: Digest,
    pub outcome: Outcome,
}

/// A domain receives only the events at this instant. Future draws and the
/// next scheduled agent turn do not enter the observation interface.
pub struct Segment<'a> {
    pub from: i64,
    pub to: i64,
    pub events: &'a [Event],
    pub engine: &'a EngineSpec,
}

pub struct ControllerTurn<'a> {
    pub tier: Tier,
    pub name: &'a str,
    pub parameters: &'a BTreeMap<String, String>,
    pub at: i64,
    pub principal: &'a str,
    pub view: &'a LaneView,
}

/// All callbacks are deterministic functions of the registered version and
/// their explicit inputs. Mutable world bytes only ever belong to a candidate.
pub trait Domain {
    fn revision(&self) -> Digest;
    fn initial(&self) -> Result<WorldState>;
    fn observe(&self, state: &WorldState, seat: &Seat, at: i64) -> Result<LaneView>;
    fn validate(&self, state: &WorldState, offer: &Offer, at: i64) -> Result<Option<StepRefusal>>;
    fn route(&self, state: &WorldState, offer: &Offer, at: i64) -> Result<Route>;
    fn dispatch(
        &self,
        state: &mut WorldState,
        offer: &Offer,
        release: &Release,
        at: i64,
    ) -> Result<Dispatch>;
    fn advance(&self, state: &mut WorldState, interval: Segment<'_>) -> Result<Outcome>;
    fn control(&self, turn: ControllerTurn<'_>) -> Result<Vec<ActionRef>>;
}
