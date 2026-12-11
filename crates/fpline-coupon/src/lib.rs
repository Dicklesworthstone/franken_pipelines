//! Coupon KA runner, CAS-pinned `FMT-ORACLE-1` oracle store, composite `K ∧ F` gate
//! receipts, `docs/delivery/` measured-only renderer, and Ratebase source replay (BD-041, BD-078).
#![forbid(unsafe_code)]

pub mod archive_monitor;
#[cfg(feature = "m0-ratebase")]
pub mod bls;
pub mod export_fuzz;
pub mod harvest_fixture;
pub mod live_dependency;
pub mod metamorphic;
pub mod mutation;
pub mod oracle;
pub mod provenance_gate;
pub mod ratebase_parity;
pub mod runner;
#[cfg(feature = "testlog")]
pub mod testlog;

pub use oracle::{
    DEFAULT_FIXTURE_BUDGET_BYTES, OracleCaptureRecord, OracleError, OracleStore, VerifiedOracle,
};
pub use runner::{
    ClaimKind, CompositeGateReceipt, CouponError, GateChildReceipt, KaRunner, KaToleranceRow,
    ToleranceTable, barlow_192_105_micro_psi, manufactured_network_mass_residual,
    render_delivery_markdown,
};
