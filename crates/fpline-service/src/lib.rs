//! `fpline-service` (`fplined`, Layer H, BD-046): local Unix-socket daemon and harvester
//! integrating the Layer-R Trench (`fpline-runtime`, `fpline-object`, `fpline-ledger`,
//! `fpline-projection`), session credentials, durable idempotency, doctor, and reviewed repair.
#![forbid(unsafe_code)]

pub mod daemon;
mod domain_verbs;
pub mod idempotency;
pub mod session;
pub mod socket;

pub use daemon::{CertificateRecord, ProcessRole, ServiceNode, ServiceReply, ServiceRequest};
pub use idempotency::{IdempotencyDecision, IdempotencyTable, StoredIdempotencyRecord};
pub use session::{
    AuthError, CallerSurface, ServiceRoleCap, SessionAuthority, SessionCredential, VerifiedSession,
};
pub use socket::{handle_connection, serve_unix_socket};
