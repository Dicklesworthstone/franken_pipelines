//! Exact signed preliminary percentage-change test arithmetic (BD-079).
//!
//! This module consumes already selected numeric operands. It does not establish
//! that a price is filed or proposed, that a Money value is Page 700 line 9, or
//! that the operands share a carrier, period, movement, basis evidence or vintage.
//! Those bindings, source authentication and disclosure checks belong to the
//! calling adapter. A report is a calculation, not a Claim, LegalFact, docket
//! outcome, gate receipt or authorization to change a rate.
//!
//! The gap is signed: `100 * (proposed / prior - later_cos / earlier_cos)`.
//! No revenue/COS precondition or absolute value participates. Classification is
//! exact and precedes optional six-place display. An exact ten-percentage-point
//! tie remains undecidable; this module supplies no legal tie-breaking rule.

//!
//! The shared numeric implementation lives at the existing monetary boundary.
//! This compatibility module preserves the public API without a second formula.

pub use fpline_money::pct::*;
