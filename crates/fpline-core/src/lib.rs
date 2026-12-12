//! Shared S0 identities and arithmetic for franken_pipelines.
//!
//! This crate contains no runtime, clock, filesystem or network access. Identity
//! and digest constructors preserve canonical bytes; arithmetic fails explicitly
//! on invalid domains and overflow. A determinism class describes a representation,
//! not independent evidence that the corresponding delivery gate has passed.
#![forbid(unsafe_code)]

pub mod det;
pub mod determinism;
pub mod hash;
pub mod ids;
pub mod numeric;
pub mod rate_basis;
pub mod world;

pub use determinism::{Classified, ClassifiedOutput, OutputClass};
pub use hash::{Digest, EffectDigest};
pub use ids::{
    AllocationId, AnchorId, BasisId, CalendarId, ClaimId, ClauseId, ContractId,
    CurtailmentEventId, DomainId, IdError, MeasurementVintageId, MeterId, NominationId, PlanId,
    PointId, ReceiptId, RuleId, RuntimeId, ScheduledQuantityId, TariffId,
};
pub use numeric::{CanonicalF64, NumericError, checked_sum_i128, pairwise_sum};
pub use world::{DeploymentId, EpisodeAlias, Opid, WorldId};
