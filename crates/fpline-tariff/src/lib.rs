//! Exact tariff calculations over explicit source-bearing inputs.
//!
//! The ceiling kernel computes an exact USD/barrel result and leaves an exact
//! half-way rounding case unresolved. Input citations identify supplied sources;
//! constructors do not authenticate a source, select legal authority, establish
//! tariff effectiveness, or qualify an independent oracle.
#![forbid(unsafe_code)]

pub mod ceiling;
pub mod chargeability;
pub mod movement;
pub mod pct;
pub mod rollover;

pub use chargeability::{
    ChargeabilityChronology, ChargeabilityError, ChargeabilityEvent, ChargeabilityQuery,
    ChargeabilitySelection, OperativeRateView, OperativeRoute, RefundScope, SelectionOutcome,
    StayRecord, SuspensionClock, SuspensionRecord, TariffFlags, TariffHardFalse,
    UndecidableReason, select_chargeability,
};

pub use ceiling::{
    CeilingCents, CeilingError, CeilingOperand, CeilingOutcome, CeilingRoundingWitness,
    CeilingRules, NoticeMultiplier, SourceIdentity,
};

pub use movement::{
    CeilingComparison, DecreaseDisposition, MovementCeiling, MovementCeilingSeed,
    MovementCeilingSpec, MovementCeilingView, MovementChange, MovementError,
    MovementLegalStatus, SelectedIndexNotice, SelectedMovementBasis, SelectedTariffPrice,
    assess_movement, index_period,
};

pub use pct::{
    PctCostBinding, PctCostRole, PctCostRules, PctCostRulesSpec, PctDisplay, PctError,
    PctNotApplicable, PctRequest, PctScreen, PctScreenView, PctState, PctUndecidable,
    screen_pct,
};

pub use rollover::{
    InventoryTiming, Rollover, RolloverAnchor, RolloverAnchorView, RolloverCoverage,
    RolloverEntrant, RolloverError, RolloverGrain, RolloverInventory,
    RolloverInventorySpec, RolloverInventoryView, RolloverRateDeltas, RolloverRow,
    RolloverState, RolloverUndecidable, RolloverView, freeze_rollover_inventory,
    reconcile_rollover,
};
