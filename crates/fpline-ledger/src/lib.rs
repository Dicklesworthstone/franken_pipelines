//! Trench single-writer authority log (`FMT-LEDGER-1`, `FMT-SEG-1`, MMR footer, D-08 law hook,
//! non-mutating F2 verifier & immutable repair), `FMT-ANCHOR-1` cuts, lane-scoped served anchors
//! (`ADR-LEAD-08`), M0 as-of queries, and log-suffix anchor diffs (BD-023, BD-026, BD-027).
#![forbid(unsafe_code)]

pub mod anchor;
pub mod batch;
pub mod law;
pub mod recovery;
pub mod store;

pub use anchor::{
    ANCHOR_VERSION_POLICY, Anchor, AnchorDiff, AnchorError, DiffEntry, FMT_ANCHOR_KIND,
    LegalStampedRecord, ServedAnchor, ServedContextHead, SnapshotRestoreResult, StampedRecord,
    anchor_diff, compute_state_root, publish_anchor, query_as_of_decision, query_as_of_effective,
    restore_snapshot_or_genesis,
};
pub use batch::{
    ContextId, ContextRef, DeltaRecord, FMT_SEG_FOOTER_KIND, FMT_SEG_RECORD_KIND, HeadWitness,
    LedgerBatch, MAX_BATCH_BYTES, MmrAccumulator, SEG_VERSION_POLICY, SegmentFooter,
    encode_segment,
};
pub use law::{
    AllocationConservationLaw, CellEpBoundaryLaw, CommitLaw, GasAllocationCheck, LawRefusal,
    LiquidsAllocationCheck, encode_gas_allocation, verify_gas_allocation, verify_liquids_allocation,
};
pub use store::{
    CommitReceipt, ContextHead, F2Disposition, LedgerError, LedgerStore, RepairPlan, RepairReceipt,
    read_segment_batches_readonly, verify_segment_bytes,
};
