#![forbid(unsafe_code)]

//! BD-012 positive control fixture `k_crate_allowed_sqrt_and_det`:
//! Inherits `[workspace.lints]` via `[lints] workspace = true` (no inline `#![deny]`).
//! `f64::sqrt` (IEEE-754 correctly rounded) and `fpline_core::det::exp` MUST pass
//! `clippy::disallowed_methods` so the lint cannot fail for the wrong cause.

pub fn allowed_sqrt_and_det(x: f64) -> Result<f64, fpline_core::NumericError> {
    let s = x.sqrt();
    fpline_core::det::exp(s)
}
