//! M0 identity matching and historical crosswalk resolution (BD-072, partial).
//!
//! Numerical scores and source-owner handoffs do not authenticate sources or
//! establish an independent calibration gate. Decision joins must pass the
//! owning historical and current disclosure boundaries.
#![forbid(unsafe_code)]

pub mod candidates;
pub mod history;
pub mod identity;
pub mod matching;
pub mod normalization;
