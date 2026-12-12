//! Deterministic, disposable projections over pinned `fsqlite` and `KILL-FSQL`
//! segment fallback (BD-025, INT-FSQL-01, INV-SUB-12).
//!
//! Projections are strictly derived from the authoritative log and CAS, never
//! authoritative themselves. Every indexed exact decimal column uses a
//! registered scale and a 16-byte order-preserving signed `i128` BLOB key
//! (`big_endian(u128_bits(mantissa) XOR 2^127)`). Sums and averages run in Rust
//! with checked `i128` arithmetic, never SQL `SUM`/`AVG`.
#![forbid(unsafe_code)]

pub mod calendar_codec;
pub mod delta_codec;
#[cfg(feature = "fsqlite")]
pub mod fsqlite_engine;
pub mod keys;
pub mod model;
pub mod segments;
pub mod snapshot;
pub mod store;

pub use keys::{
    DEFAULT_AMOUNT_SCALE, ExactAggregate, KeyError, MAX_REGISTERED_SCALE, OrderedDecimalKey,
    RegisteredScale, checked_aggregate_i128, checked_sum_i128, rescale_exact,
};
pub use model::{
    EpisodeLeaderboardQuery, EpisodeLeaderboardRow, FilingFactRow, FilingQuery, MeasVintageQuery,
    MeasVintageRow, PeriodCloseRow, ProjectedAnswer, ProjectionBackendKind, ProjectionBatch,
    ProjectionCut, ProjectionError, ProjectionEvent, TariffTextRow,
};
pub use segments::SegmentsEngine;
pub use snapshot::{DecodedSnapshot, MAX_CHECKPOINT_BYTES, SnapshotRejectReason};
pub use store::{
    ProjectionStore, RebuildReceipt, RecoveryOrigin, SegmentCheckpoint, SegmentRecoveryReceipt,
    WarmStartDisposition, WarmStartReceipt,
};
