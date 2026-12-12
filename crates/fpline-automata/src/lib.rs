//! Table-driven transition automata, durable obligation conservation, and
//! regulatory posting clocks (`BD-028`, `§39.7`, `§17.4`, `§9.3`, `§40.5`).
//!
//! Strictly `Layer::K` sans-I/O: consumes pinned TOML tables and `fpline-time`
//! calendars, never reads host clocks, and carries zero `asupersync` / `Cx`
//! dependencies (`L-1`, `L-2`, `L-3`).
#![forbid(unsafe_code)]

pub mod automaton;
pub mod clocks;
pub mod ledger_state;

pub use automaton::{
    AutomatonError, AutomatonTable, ObligationOp, StepOutcome, StepRefusal, TransitionRule,
    VerificationReport,
};
pub use clocks::{
    MonthlyRevisionDeadline, NoNoticeDeadlines, NoNoticeTimeliness, OacClockError, OacSchedule,
    PinEvaluation, PinRefusal, PostingFact, PostingMissedRefusal, QuantityClass,
    ScheduledAsMeasuredRefusal, compute_nonotice_deadlines, evaluate_nonotice_timeliness,
    evaluate_pin_cadence, schedule_oac_obligation,
};
pub use ledger_state::{
    ConservationCounter, ConservationSummary, ConservationViolation, ObligationCatalog,
    ObligationCatalogRow, ObligationKind, ObligationLedger, ObligationRecord, ObligationStatus,
    ObligationTransition, ObligationTransitionError, QuiescenceRefusal, TransitionDisposition,
    m1_hooks,
};
