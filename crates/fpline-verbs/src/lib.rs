//! Registry-bound key admission for product surfaces (BD-044).
//!
//! This pure library supplies request identity and retry decisions, not a
//! durable key table, authenticated session, dispatcher or release authority.
#![forbid(unsafe_code)]
mod admission;
pub mod check_twin;
mod key;
mod request;
mod surface;
mod stack_snapshot;
pub use stack_snapshot::StackSnapshot;
pub use fpline_registry::{Registry, Rows};
pub use fpline_registry::canonical::{
    CanonicalFlags, CanonicalGates, CanonicalQuestions, CanonicalRefusals, CanonicalReplayClasses,
    CanonicalVerbs,
};

/// Wire vocabulary used by generated command clients.
pub mod wire {
    pub use fpline_envelope::{Envelope, ExitCode, JsonValue, Mode, json, validate_ndjson};
    pub use fpline_registry::hash as snapshot_digest;
}
pub use admission::*;
pub use key::*;
pub use request::*;
pub use surface::*;
pub use fpline_envelope::{JsonValue, Refusal};
pub use fpline_registry::{Digest, RuntimeId, VerbClass, VerbRow, WorldId};

use std::fmt;
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum VerbError {
    InvalidKey, InvalidFamily, UnregisteredFamily, InvalidRequest, InvalidSnapshot, LifecycleAdmissionRequired,
    NoClaimInDomain, WorldMismatch, MintSurface, KeyConflict, StaleAnchor,
}
impl VerbError {
    pub fn refusal_code(self) -> Option<u16> {
        match self {
            Self::NoClaimInDomain => Some(201),
            Self::WorldMismatch => Some(305),
            Self::MintSurface => Some(309),
            Self::KeyConflict => Some(560),
            Self::StaleAnchor => Some(561),
            _ => None,
        }
    }
    pub fn exit_code(self) -> u8 {
        match self {
            Self::NoClaimInDomain => 3,
            Self::WorldMismatch | Self::MintSurface => 7,
            Self::KeyConflict | Self::StaleAnchor => 6,
            Self::InvalidSnapshot => 5,
            _ => 2,
        }
    }
}
impl fmt::Display for VerbError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::InvalidKey => "invalid canonical idempotency key",
            Self::InvalidFamily => "key does not satisfy its registered family",
            Self::UnregisteredFamily => "key family is unregistered",
            Self::InvalidRequest => "invalid schema-normalized request or origin binding",
            Self::InvalidSnapshot => "key owner returned a mismatched stored record",
            Self::LifecycleAdmissionRequired => "fresh repair probe requires effect lifecycle admission",
            Self::NoClaimInDomain => "FPLINE-REF-201 NoClaimInDomain",
            Self::WorldMismatch => "FPLINE-REF-305 WorldMismatch",
            Self::MintSurface => "FPLINE-REF-309 MintSurface",
            Self::KeyConflict => "FPLINE-REF-560 KeyConflict",
            Self::StaleAnchor => "FPLINE-REF-561 StaleAnchor",
        })
    }
}
impl std::error::Error for VerbError {}
