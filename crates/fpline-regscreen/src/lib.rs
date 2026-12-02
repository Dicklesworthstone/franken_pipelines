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
