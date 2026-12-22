//! Sim-only writer policy for the shared §6.4 reducer (BD-149).
//!
//! Inputs prefixed "resolved" come from authenticated service policy and
//! pinned evidence, never from an actor's request body. Only the scorer
//! owns a Gym, its wall and its key. A candidate is rebuilt by deterministic
//! replay and published with the episode cut by the service.
mod book;
mod delivery;
mod docket;
mod memory;
mod token;

pub use book::*;
pub use delivery::*;
pub use docket::*;
pub use memory::*;
pub use token::*;

use crate::{AuthzError, Digest, Function, Label, PolicyPin, ScopeId, Session, WorldId, effect};
use fpline_core::hash::hash;

pub type Admission<T> = Result<T, Refusal>;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u16)]
pub enum Refusal {
    Wall = 301,
    Tainted = 302,
    MissingToken = 304,
    WrongWorld = 305,
    Role = 306,
    ExpiredToken = 308,
    Surface = 309,
    SelfApproval = 322,
    Conflict = 560,
    Stale = 561,
    Truth = 610,
}
impl Refusal {
    pub const fn code(self) -> u16 {
        self as u16
    }
}
impl From<AuthzError> for Refusal {
    fn from(error: AuthzError) -> Self {
        match error {
            AuthzError::WorldMismatch => Self::WrongWorld,
            AuthzError::MintSurface => Self::Surface,
            AuthzError::Taint(_) => Self::Wall,
            _ => Self::Role,
        }
    }
}
impl From<effect::Error> for Refusal {
    fn from(error: effect::Error) -> Self {
        match error {
            effect::Error::WrongWorld => Self::WrongWorld,
            effect::Error::Stale => Self::Stale,
        }
    }
}

/// One domain and one length per field. No concatenation of variable-width
/// ids, and no dependency on map insertion order or transport timestamps.
fn frame(domain: &'static [u8], fields: &[&[u8]]) -> Vec<u8> {
    let mut out = domain.to_vec();
    for field in fields {
        out.extend_from_slice(&(field.len() as u64).to_be_bytes());
        out.extend_from_slice(field);
    }
    out
}

fn same_sim(world: &WorldId, other: &WorldId) -> Admission<()> {
    if !matches!(world, WorldId::Sim { .. }) || world != other {
        return Err(Refusal::WrongWorld);
    }
    Ok(())
}
