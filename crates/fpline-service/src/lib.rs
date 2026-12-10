//! `fpline-service` (`fplined`, Layer H, BD-046): local Unix-socket daemon and harvester
//! integrating the Layer-R Trench (`fpline-runtime`, `fpline-object`, `fpline-ledger`,
//! `fpline-projection`), session credentials, durable idempotency, doctor, and reviewed repair.
#![forbid(unsafe_code)]

pub mod daemon;
mod domain_verbs;
mod gate_verbs;
#[cfg(feature = "m0")]
pub mod harvester;
pub mod idempotency;
mod question_verbs;
pub mod session;
pub mod socket;
#[cfg(feature = "m0")]
mod witness_verbs;
#[cfg(feature = "m0")]
mod witness_verbs_w24;
#[cfg(feature = "m0")]
mod witness_verbs_w25;
#[cfg(feature = "m0")]
mod witness_verbs_w26;

pub use daemon::{CertificateRecord, ProcessRole, ServiceNode, ServiceReply, ServiceRequest};
#[cfg(feature = "m0")]
pub use harvester::{
    DefaultHarvesterTransport, HarvestItemOutcome, HarvestRunReport, HarvestTransport,
    HarvestWorkItem, HarvesterConfig, HarvesterEngine, LoopbackHttpTransport, PinnedCurlTransport,
    TransportResponse,
};
pub use idempotency::{IdempotencyDecision, IdempotencyTable, StoredIdempotencyRecord};
pub use session::{
    AuthError, CallerSurface, ServiceRoleCap, SessionAuthority, SessionCredential, VerifiedSession,
};
pub use socket::{
    DEFAULT_PEER_IO_TIMEOUT, handle_connection, handle_connection_with_timeout, serve_unix_socket,
    serve_unix_socket_with_timeout,
};
