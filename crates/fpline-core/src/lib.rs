#![forbid(unsafe_code)]

//! `fpline-core` — S0 substrate crate for `franken_pipelines` (BD-012).
//!
//! Provides:
//! - [`ids`]: typed §0.3 plan, pipeline domain, and runtime identities with non-renumbering tombstones.
//! - [`world`]: shared [`WorldId`] value type and its single §6.3 dotted canonical parser/printer.
//! - [`hash`]: portable pure-Rust BLAKE3 (`hash`, `keyed_hash`, `derive_key`, incremental [`hash::Hasher`])
//!   and shared [`EffectDigest`], wrapping crates.io `blake3 = "=1.8.8"` (FD-CORE-00).
//! - [`det`]: pure-Rust deterministic transcendentals (`exp`, `ln`, `pow`, `sin`, `cos`, `atan2`,
//!   `cbrt`, `sqrt`) wrapping pinned `libm = "=0.2.16"` with `default-features = false` (ADR-SUB-01).
//! - [`canon`]: canonical float encoding rejecting `NaN` and `-0.0` while preserving subnormals,
//!   plus canonical `BTreeMap` serialization.
//! - [`reduce`]: schedule-independent pairwise `f64` reductions (PO-NUM-2) and checked `i128` sums.
//! - [`class`]: §43.1 determinism classes ([`OutputClass`], marker types, [`Classified`], and
//!   [`ClassifiedOutput`] schema validation keeping `ThreadVariant` out of certification/scoring/authority).

pub mod canon;
pub mod class;
pub mod det;
pub mod hash;
pub mod ids;
pub mod reduce;
pub mod world;

use core::fmt;

pub use canon::{CanonicalF64, FloatCanonError};
pub use class::{
    BitwiseClass, BitwisePortable, CertifiedClass, Classified, ClassifiedOutput, DeterminismClass,
    DeterministicPerIsa, Exact, FieldClass, OutputClass, OutputSchema, SchemaClassificationError,
    ThreadVariant, validate_output_schema,
};
pub use det::{DetError, DetEval, DetOp};
pub use hash::{Digest32, EffectDigest, HashError, Hasher, StreamDomain};
pub use ids::{
    BasisId, ClaimId, ContractId, DomainIdKind, EffectId, GateRecordId, IdError, IdKind,
    LegalFactId, MeterId, NodeId, ParsedId, PlanIdKind, PointId, ReceiptId, RuntimeIdKind,
    SegmentId, StationId, SystemId, TokenId, Tombstone, TombstoneRegistry, ValveId,
};
pub use reduce::{ArithmeticError, CanonicalOrderKey, PairwiseSum, ReduceError};
pub use world::{DeploymentId, EpisodeAlias, Opid, WorldId, WorldIdError, WorldMode};

/// Unified typed error enum for S0 `fpline-core` operations.
///
/// S0 carries no product verbs and emits typed Rust errors rather than `FPLINE-REF-nnn` codes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CoreError {
    Hash(HashError),
    Det(DetError),
    FloatCanon(FloatCanonError),
    Reduce(ReduceError),
    Arithmetic(ArithmeticError),
    Id(IdError),
    World(WorldIdError),
    Schema(SchemaClassificationError),
}

impl fmt::Display for CoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Hash(e) => fmt::Display::fmt(e, f),
            Self::Det(e) => fmt::Display::fmt(e, f),
            Self::FloatCanon(e) => fmt::Display::fmt(e, f),
            Self::Reduce(e) => fmt::Display::fmt(e, f),
            Self::Arithmetic(e) => fmt::Display::fmt(e, f),
            Self::Id(e) => fmt::Display::fmt(e, f),
            Self::World(e) => fmt::Display::fmt(e, f),
            Self::Schema(e) => fmt::Display::fmt(e, f),
        }
    }
}

impl std::error::Error for CoreError {}

impl From<HashError> for CoreError {
    fn from(e: HashError) -> Self {
        Self::Hash(e)
    }
}

impl From<DetError> for CoreError {
    fn from(e: DetError) -> Self {
        Self::Det(e)
    }
}

impl From<FloatCanonError> for CoreError {
    fn from(e: FloatCanonError) -> Self {
        Self::FloatCanon(e)
    }
}

impl From<ReduceError> for CoreError {
    fn from(e: ReduceError) -> Self {
        Self::Reduce(e)
    }
}

impl From<ArithmeticError> for CoreError {
    fn from(e: ArithmeticError) -> Self {
        Self::Arithmetic(e)
    }
}

impl From<IdError> for CoreError {
    fn from(e: IdError) -> Self {
        Self::Id(e)
    }
}

impl From<WorldIdError> for CoreError {
    fn from(e: WorldIdError) -> Self {
        Self::World(e)
    }
}

impl From<SchemaClassificationError> for CoreError {
    fn from(e: SchemaClassificationError) -> Self {
        Self::Schema(e)
    }
}

/// Returns the [`OutputSchema`] of every public output type exported by `fpline-core`
/// for INV-SUB-23 / AC3 schema-completeness verification.
#[must_use]
pub fn all_core_output_schemas() -> Vec<OutputSchema> {
    vec![
        Digest32::output_schema(),
        EffectDigest::output_schema(),
        DetEval::output_schema(),
        CanonicalF64::output_schema(),
        CanonicalOrderKey::output_schema(),
        PairwiseSum::output_schema(),
        EpisodeAlias::output_schema(),
        DeploymentId::output_schema(),
        Opid::output_schema(),
        WorldId::output_schema(),
        Tombstone::output_schema(),
        ParsedId::output_schema(),
        BasisId::output_schema(),
        SegmentId::output_schema(),
        NodeId::output_schema(),
        StationId::output_schema(),
        MeterId::output_schema(),
        PointId::output_schema(),
        ValveId::output_schema(),
        ContractId::output_schema(),
        SystemId::output_schema(),
        ClaimId::output_schema(),
        LegalFactId::output_schema(),
        EffectId::output_schema(),
        ReceiptId::output_schema(),
        TokenId::output_schema(),
        GateRecordId::output_schema(),
    ]
}
