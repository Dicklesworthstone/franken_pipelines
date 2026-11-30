#![forbid(unsafe_code)]

//! BD-012 compile-fail fixture `mul_add_outside_det`:
//! Inherits `[workspace.lints]` via `[lints] workspace = true` (no inline `#![deny]`).
//! Calling `f64::mul_add` outside `fpline_core::det` MUST fail `clippy::disallowed_methods`.

pub fn forbidden_mul_add(a: f64, b: f64, c: f64) -> f64 {
    a.mul_add(b, c)
}
