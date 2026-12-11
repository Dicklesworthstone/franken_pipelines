//! Exact, source-bound oil-index and gas regulatory screens (BD-078/079/081/084/085).
//!
//! These calculations do not authenticate source admissions, determine legal
//! effectiveness, mint authority records or certify a known-answer gate. The
//! source owner must bind the operands to the same admitted movement and cut.
//! Arithmetic results retain their distinct price roles and uncertainty states.
#![forbid(unsafe_code)]

pub mod cross_schedule_fuel;
pub mod keystone;
pub mod multiplier;
pub mod notice_source;
pub mod pct;
pub mod pct_source;
pub mod rev_cos;
pub mod ror_interval;
pub mod staff_roe;

/// Canonical recipe entrypoints (`BD-086` `KA-RB-GAS` replay path).
pub mod recipes {
    pub mod staff_roe_replay {
        pub use crate::staff_roe::*;
    }
}
