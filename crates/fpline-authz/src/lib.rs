//! Pinned role resolution and world-bound session handoffs (BD-034).
//!
//! The service authenticates a caller and admits the deployment policy before
//! calling this library. Neither parsing a registry nor constructing a trusted
//! handoff authenticates anyone. Request bodies must never supply that handoff.
//! Session roles come only from the matched registry row at the exact policy
//! epoch AND digest; a request cannot choose its world, function or roles.
//!
//! Role checks are necessary conditions, not release tokens or disclosure
//! grants. The Gym writer consumes the scorer's episode key, binds reviewed
//! effects to that episode and applies disclosure and memory walls. It
//! cannot create an episode alias or mint in Shadow or Live.
#![forbid(unsafe_code)]

mod error;
pub mod effect;
pub mod gym;
mod model;
mod registry;
mod session;

pub use error::*;
pub use model::*;
pub use registry::*;
pub use session::*;

pub use fpline_claim::{Label, ScopeId, SessionTaint};
pub use fpline_core::{Digest, WorldId};
pub use fpline_registry::Mode;
