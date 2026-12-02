//! Ratebase's shared five-year oil-index calculation (BD-076, partial).
//!
//! Cohort selection uses exact quantities; means and fifth roots use canonical
//! deterministic arithmetic. A calculation is not a production gate,
//! authenticated capture, independent filing-lineage proof or public release.
#![forbid(unsafe_code)]

pub mod comparison;
pub mod kahn;
pub mod oracle;
pub mod workpaper;

mod canonical;
