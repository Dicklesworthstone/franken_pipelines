#![forbid(unsafe_code)]

//! BD-012 compile-fail fixture `k_crate_direct_libm_expf` (REVIEW-falsepass-3 12.3):
//! Inherits `[workspace.lints]` via `[lints] workspace = true` (no inline `#![deny]`).
//! Calling `libm::expf` (f32 variant) directly outside `fpline_core::det` MUST fail
//! `clippy::disallowed_methods`.

pub fn forbidden_direct_libm_expf(x: f32) -> f32 {
    libm::expf(x)
}
