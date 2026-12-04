//! Local evidence algebra, qualified support and charge calculations (BD-032/033).
//!
//! These pure functions consume explicit evidence and query cuts. They do not
//! author authority records, validate external witnesses, read a clock or grant
//! confidentiality access. Computed state and ceilings have no public setters.
//!
//! Charge and refund functions consume immutable handoffs from the legal-status,
//! issuer-act and measurement owners. They bind effective intervals and pinned
//! knowledge cuts, preserve refund/review exposure, and round exact arithmetic
//! once. Reservation uses an explicit source-bearing civil accounting period.
//! Synthetic refund receipts retain all operands and can be recomputed; they
//! cannot authorize a payment or supply a production convention.
//!
//! Meter corrections bind an admitted measurement vintage to its sourced
//! reading/true factor at the same knowledge cut. They preserve the exact
//! correction and signed imbalance delta, with one registered posting round.
//! Admitting a new vintage or issuing a prior-period allocation remains an
//! explicit action by the appropriate owner.
//!
//! # Execute numbers with their evidence
//!
//! NumericClaim binds values to admitted support, state, source vintages and
//! uncertainty metadata. Its operator methods consume QualifiedTransform
//! objects from the same registry and query cut used by metadata composition.
//! Rates explicitly mean a constant value per second; interval totals remain
//! indivisible. Gas/heat operations require explicit water and heating-value
//! conventions and positive heating values.
//!
//! Use from_admitted_proposition to bind an admitted Meaning and regulatory
//! basis. A later request cannot replace that source binding. The compatibility
//! constructor binds Other/NotApplicable and permits no implicit relabelling.
//! Numeric sources and authority witnesses still require their owning services
//! to resolve and authenticate them before admission.
//!
//! Complete totals refuse missing support. Covered subtotals are explicit and
//! retain the entire declared domain, missing coverage and every source witness.
//! Energy-weighted heating-value mixes retain both heat and weight evidence,
//! with each interval's participating subjects and the admitted mixing rule.
//! Mixes use render_numeric_mix so a population mean cannot masquerade as each
//! member's own heating value. Interval-total weights remain indivisible.
//!
//! Declared fallbacks bind actual NumericClaim execution, its final producer,
//! pinned query cut and map parameters. Their values and original refusals are
//! disclosed together only through render_fallback_total or render_fallback_series.
//!
//! All numeric renderers apply G-EXEC before semantic checks and arithmetic;
//! private numerical payloads are absent from Debug and equality APIs.
//!
//! ```rust
//! use fpline_claim::*;
//!
//! fn observed_energy(
//!     gas_rate: &NumericClaim,
//!     heat: &NumericClaim,
//!     pointwise: &QualifiedTransform,
//!     integration: &QualifiedTransform,
//!     domain: Support,
//!     requested_use: &UseRequest,
//! ) -> Result<Rendered<NumericTotal>, ClaimError> {
//!     let energy_rate = gas_rate.pointwise_heat(
//!         heat, pointwise, TemporalResolution::Intraday,
//!     )?;
//!     // Integration keeps one total per hourly cell, so the energy stays
//!     // Intraday; the rendered total below is the sum over the domain.
//!     let energy = energy_rate.integrate(
//!         domain, integration, TemporalResolution::Intraday,
//!     )?;
//!     render_numeric_total(Some(&energy), requested_use, TotalScope::Complete)
//! }
//! ```
#![forbid(unsafe_code)]

pub mod boundary_coverage;
mod calibration;
mod charges;
mod confidentiality;
mod error;
mod evidence;
mod fallback;
mod filing;
pub mod filing_calculation;
mod filing_history;
pub mod filing_quarters;
mod filing_reported;
mod guards;
mod identity;
mod legal;
pub mod legal_calculation;
mod meter_correction;
mod numeric;
mod record;
mod record_archive;
mod record_decode;
mod state;
mod support;
mod transform;
mod untrusted_text;

pub use calibration::*;
pub use charges::*;
pub use confidentiality::*;
pub use error::*;
pub use evidence::*;
pub use fallback::*;
pub use filing::*;
pub use filing_calculation::project_filing_calculation;
pub use filing_history::*;
pub use filing_reported::*;
pub use guards::*;
pub use identity::*;
pub use legal::*;
pub use legal_calculation::{project_legal_calculation, project_regulatory_calculation};
pub use meter_correction::*;
pub use numeric::*;
pub use record::*;
pub use record_archive::*;
pub use state::*;
pub use support::*;
pub use transform::*;
pub use untrusted_text::*;
pub use fpline_units::rate_basis;

use fpline_units::{ClassifiedOutput, OutputClass};

macro_rules! exact_outputs {
    ($($name:ty),+ $(,)?) => {$(
        impl ClassifiedOutput for $name {
            const OUTPUT_CLASS: OutputClass = OutputClass::Exact;
        }
    )+};
}
exact_outputs!(
    Evidence, ClaimState, Support, Coverage, DerivedState, TransformContract,
    Calibration, CalibrationTransport, Refusal, RenderMetadata,
);
