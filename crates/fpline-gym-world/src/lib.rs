//! The pure Hydrotest episode engine. One scorer owns a session. The host
//! supplies a private journal, authorized queues, metered turns and the
//! registered model. Only lane-scoped replies cross the actor boundary.
#![forbid(unsafe_code)]

pub mod clock;
mod engine;
mod journal;
mod model;
mod session;

pub use engine::*;
pub use journal::*;
pub use model::*;
pub use session::*;

use fpline_core::{Digest, hash::hash};
use fpline_gym_contract::{BudgetSpec, GymError};
use std::fmt;

pub type Result<T> = std::result::Result<T, Error>;

/// Failures of the infrastructure do not become in-model losses. A stale
/// decision identifies only the requesting lane's current cursor.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Error {
    Invalid(&'static str),
    OutsideGym,
    Unknown,
    Lane,
    KeyConflict,
    Stale { cursor: String },
    Ended,
    EngineChanged,
    OverBudget,
    Channel,
    Comparison,
    Checkpoint,
    Storage,
    ConcurrentWriter,
    Interrupted(CrashPoint),
}

impl Error {
    pub const fn code(&self) -> Option<u16> {
        Some(match self {
            Self::Invalid(_) => 201,
            Self::OutsideGym => 305,
            Self::Unknown => 604,
            Self::Lane => 602,
            Self::KeyConflict => 560,
            Self::Stale { .. } => 561,
            Self::Ended => 603,
            Self::EngineChanged => 605,
            Self::OverBudget => 606,
            Self::Channel => 607,
            Self::Comparison => 614,
            Self::Checkpoint => 621,
            Self::Storage | Self::ConcurrentWriter | Self::Interrupted(_) => return None,
        })
    }
}

impl fmt::Display for Error {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(code) = self.code() {
            write!(out, "FPLINE-REF-{code} ")?;
        }
        write!(out, "{self:?}")
    }
}
impl std::error::Error for Error {}
impl From<GymError> for Error {
    fn from(err: GymError) -> Self {
        match err {
            GymError::ActorAccessDenied { .. } | GymError::ForbiddenActorField(_) => Self::Lane,
            _ => Self::Invalid("invalid gym contract"),
        }
    }
}

/// This private encoding is only used for the local journal and replay
/// comparisons. Public records use BD-146's canonical codecs.
#[derive(Default)]
struct Bytes(Vec<u8>);
impl Bytes {
    fn tag(&mut self, tag: u8) {
        self.0.push(tag);
    }
    fn uint(&mut self, n: u64) {
        self.0.extend(n.to_le_bytes());
    }
    fn time(&mut self, n: i64) {
        self.0.extend(n.to_le_bytes());
    }
    fn count(&mut self, n: usize) {
        self.uint(n as u64);
    }
    fn blob(&mut self, b: &[u8]) {
        self.count(b.len());
        self.0.extend(b);
    }
    fn text(&mut self, s: &str) {
        self.blob(s.as_bytes());
    }
    fn digest(&mut self, d: Digest) {
        self.0.extend(d.as_bytes());
    }
    fn budget(&mut self, b: &BudgetSpec) {
        for n in [b.max_steps, b.max_wall_secs, b.max_tokens, b.max_tool_calls] {
            self.uint(n);
        }
    }
    fn root(&self) -> Digest {
        hash(&self.0)
    }
}

fn token(value: &str) -> bool {
    (1..=256).contains(&value.len())
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_-.".contains(&b))
}

fn present(digest: Digest) -> bool {
    digest.as_bytes() != &[0; 32]
}
