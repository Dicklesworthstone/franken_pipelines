//! Pinned role resolution and world-bound session handoffs (BD-034).
//!
//! The service authenticates a caller and admits the deployment policy before
//! calling this library. Neither parsing a registry nor constructing a trusted
//! handoff authenticates anyone. Request bodies must never supply that handoff.
//! Session roles come only from the matched registry row at the exact policy
//! epoch AND digest; a request cannot choose its world, function or roles.
//!
//! Role checks are necessary conditions, not release tokens or disclosure
//! grants. M1 owns effect verification, token cryptography, memory walls and the
//! complete release path. Current disclosure still uses fpline-claim's guards.
//! This crate neither constructs a keyring nor mints an episode alias.
#![forbid(unsafe_code)]

mod error;
pub mod effect;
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
