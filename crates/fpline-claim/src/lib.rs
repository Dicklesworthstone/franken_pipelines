//! Local evidence algebra and qualified support transformations (BD-032).
//!
//! These pure functions consume explicit evidence and query cuts. They do not
//! author authority records, validate external witnesses, read a clock or grant
//! confidentiality access. Computed state and ceilings have no public setters.
#![forbid(unsafe_code)]

mod calibration;
mod error;
mod evidence;
mod guards;
mod identity;
mod state;
mod support;
mod transform;

pub use calibration::*;
pub use error::*;
pub use evidence::*;
pub use guards::*;
pub use identity::*;
pub use state::*;
pub use support::*;
pub use transform::*;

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
