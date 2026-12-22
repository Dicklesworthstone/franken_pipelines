//! BD-149. Scorer-private synthetic reviewers. Only the host sees the
//! gated roster, schedules or aggregate burden. None of the private types
//! implements an actor codec. Event draws belong to BD-148's Persona domain.
use super::*;
use fpline_core::EffectDigest;

mod audit;
mod fixture;
mod review;
pub use audit::Retired;
pub use fixture::{Archetype, Case, Fixture, Persona, Reviewer};
pub use review::{Burden, Decision, Ensemble, Request, Scheduled};

#[cfg(test)]
mod tests;

/// Issued only by an admitted custody journal. The simulator cannot choose
/// the world, replay another arm's draws, or substitute an unpinned roster.
pub struct Authority {
    pub(super) world: SimAlias,
    pub(super) episode: OpaqueEpisodeId,
    pub(super) principal: String,
    pub(super) key: [u8; 32],
    pub(super) draws: BTreeMap<String, Digest>,
    pub(super) simulator: Digest,
    pub(super) fixture: Digest,
    pub(super) seed: Digest,
    pub(super) max_actor_calls: u64,
    pub(super) max_steps: u64,
}
impl Authority {
    pub fn world(&self) -> &str {
        self.world.as_str()
    }
    pub fn episode(&self) -> &str {
        self.episode.as_str()
    }
    pub fn principal(&self) -> &str {
        &self.principal
    }
    pub const fn limits(&self) -> (u64, u64) {
        (self.max_actor_calls, self.max_steps)
    }
    pub const fn commitment(&self) -> Digest {
        self.seed
    }
    pub fn issuer_key(&self) -> [u8; 32] {
        derive_key("fpline.gym.synthetic.permits.v1", &self.key)
    }
    pub fn authenticate_cut(&self, bytes: &[u8]) -> Digest {
        keyed_hash(&derive_key("fpline.gym.synthetic.cut.v1", &self.key), bytes)
    }
}
