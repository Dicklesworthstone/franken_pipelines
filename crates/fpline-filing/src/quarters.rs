//! Source-owner handoff for the shared BD-057 quarter arithmetic.
//!
//! Admission/extraction supplies actual FilingSelections and a pinned series
//! comparability contract. Arithmetic lives once in the claim layer so domain
//! kernels never depend on the filing ingestion layer. This is not a quarterly
//! information-set census, a source completeness assertion or a gate witness.
pub use fpline_claim::filing_quarters::*;
