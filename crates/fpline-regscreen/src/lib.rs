//! Exact oil-index and regulatory screening primitives (BD-078/079/081).
//!
//! These calculations do not authenticate source admissions, determine legal
//! effectiveness, mint authority records or certify a known-answer gate. The
//! source owner must bind the operands to the same admitted movement and cut.
//! Arithmetic results retain their distinct price roles and uncertainty states.
#![forbid(unsafe_code)]

pub mod keystone;
pub mod multiplier;
pub mod notice_source;
pub mod pct;
pub mod pct_source;
pub mod rev_cos;
