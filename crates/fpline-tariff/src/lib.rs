//! Pure tariff calculations over explicit source-bearing inputs.
//!
//! The ceiling kernel computes an exact USD/barrel result and leaves an exact
//! half-way rounding case unresolved. Input citations identify supplied sources;
//! constructors do not authenticate a source, select legal authority, establish
//! tariff effectiveness, or qualify an independent oracle.
#![forbid(unsafe_code)]

pub mod ceiling;

pub use ceiling::{
    CeilingCents, CeilingError, CeilingOperand, CeilingOutcome, CeilingRoundingWitness,
    CeilingRules, NoticeMultiplier, SourceIdentity,
};
