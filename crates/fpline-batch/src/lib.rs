//! `fpline-batch` — M1 liquids commercial kernel (`BD-161`, §18, `KA-LIQ-02`..`KA-LIQ-05`).
//!
//! Pure, Cx-free, deterministic Layer-K crate (`OutputClass::Exact`) with `#![forbid(unsafe_code)]`
//! and zero bare floating-point types or casts (`INV-CORE-13`):
//! - Monthly nomination-and-apportionment rule family (`apportionment`, `KA-LIQ-04`)
//! - Physical-blend-first quality bank (`quality_bank`, `KA-LIQ-02`, R5-ext1 C-07, §38.2 Prices law)
//! - Constant-flow batch arrival and cycle sequencing (`batch`, `KA-LIQ-03`)
//! - Evidenced linefill title lots and shipper-exit return obligations (`linefill`, `KA-LIQ-05`, R5-ext1 C-08)
//! - Pure §18.5 kernel handlers (`handlers`)
#![forbid(unsafe_code)]

pub mod apportionment;
pub mod batch;
pub mod error;
pub mod handlers;
pub mod linefill;
pub mod quality_bank;

pub use apportionment::{
    ApportionmentEvent, ApportionmentRule, HistoryAccrualBasis, JurisdictionalBasis,
    LiquidsNomination, MultiConstraintResult, ResourceConstraint, SegmentMonthBalance,
    ShipperAllocation, ShipperHistory, ShipperMonthOutcome, ShipperStatus, accrue_shipper_history,
    admit_tender, apportion_multi_constraint, apportion_segment, apportionment_effect_key,
    verify_filed_apportionment, verify_identity_swap_equivariance,
};
pub use batch::{
    Batch, BatchPositionClaim, Cycle, SegmentFlowSpec, SequencedCycle, evaluate_batch_position,
    sequence_cycle,
};
pub use error::{BatchError, abs_rat, cmp_rat, format_rat_scaled, max_rat, min_rat};
pub use handlers::{
    ApportionmentPrepareResult, BatchIntegrationExport, LinefillShowView,
    handle_apportionment_prepare, handle_apportionment_show, handle_batch_position_show,
    handle_cycle_prepare, handle_linefill_show, handle_qbank_show,
};
pub use linefill::{
    LinefillLot, LinefillRecord, ReturnObligation, ReturnObligationState, Tank, TitleOwner,
    pipe_linefill_bbl_exact, pipe_linefill_bbl_per_mile_exact, pipe_linefill_whole_bbl,
};
pub use quality_bank::{
    BillingBasis, PhysicalBlend, QualityBankEntry, QualityBankSettlement, QualitySchedule,
    QualityTender, VolumeWeightedDiagnostic, WATER_DENSITY_60F_DEN, WATER_DENSITY_60F_NUM,
    ZeroSumDeclaration, api_gravity_from_density_kg_m3, compare_volume_weighted_diagnostic,
    compute_physical_blend, quote_mass_against_price, quote_volume_against_price,
    reject_api_mean_as_blend, settle_quality_bank,
};
