//! Ratebase oil-index calculations and the Form 2 Page 520 reporting census.
//!
//! Cohort selection uses exact quantities; means and fifth roots use canonical
//! deterministic arithmetic. A calculation is not a production gate,
//! authenticated capture, independent filing-lineage proof or public release.
#![forbid(unsafe_code)]

pub mod capture;
pub mod census;
pub mod comparison;
pub mod comparators;
pub mod gate_rb01;
pub mod gate_rb05;
pub mod kahn;
pub mod lineage;
pub mod oracle;
pub mod position_event;
pub mod retention;
pub mod sys_slot;
pub mod workpaper;

mod canonical;
