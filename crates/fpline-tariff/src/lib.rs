//! Exact tariff calculations over explicit source-bearing inputs.
//!
//! The ceiling kernel computes an exact USD/barrel result and leaves an exact
//! half-way rounding case unresolved. Input citations identify supplied sources;
//! constructors do not authenticate a source, select legal authority, establish
//! tariff effectiveness, or qualify an independent oracle.
#![forbid(unsafe_code)]

pub mod billing;
pub mod capture;
pub mod correction;
pub mod ceiling;
pub mod chargeability;
pub mod movement;
pub mod pct;
pub mod rate_basis;
pub mod reghazard;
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

pub use reghazard::{
    BPS_SCALE, CalendarCoverageNote, CauseHazardDetail, CauseParams, ComebackPositionEvent,
    CompetingEventLineage, CosShadowQualification, ExcessReturnInput, HazardCause, HazardDriver,
    HazardInterval, HazardModelParams, HazardRunRequest, HazardVintagePolicy, HazardWorldBoundary,
    MoratoriumEvaluation, MoratoriumScope, OwnerInterventionMarker, RATE_SCALE_E8,
    REGHAZARD_M1_MODEL_VERSION, RateCaseKind, RateCaseRecord, RateCaseState, RateEventCalendar,
    RefundExposureClaim, RefundExposureKind, RegHazardError, RegHazardEvidenceClass,
    RegHazardRecord, RetroactivityKind, ReturnOnRateBaseFeature, ShipperConcentrationInput,
    StateTransitionRecord, evaluate_reg_hazard, exp_e8, format_e8, format_e8_4dp,
    load_calendar_from_json, parse_horizon_months, validate_m1_evidence_class_uncalibrated,
    validate_no_owner_filing_in_hazard_events, validate_no_ror_swap_into_xexcess,
};

pub use rollover::{
    InventoryTiming, Rollover, RolloverAnchor, RolloverAnchorView, RolloverCoverage,
    RolloverEntrant, RolloverError, RolloverGrain, RolloverInventory,
    RolloverInventorySpec, RolloverInventoryView, RolloverRateDeltas, RolloverRow,
    RolloverState, RolloverUndecidable, RolloverView, freeze_rollover_inventory,
    reconcile_rollover,
};
