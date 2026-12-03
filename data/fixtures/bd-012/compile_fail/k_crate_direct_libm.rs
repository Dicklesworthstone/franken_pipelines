#![forbid(unsafe_code)]

//! BD-012 compile-fail fixture `k_crate_direct_libm`:
//! Inherits `[workspace.lints]` via `[lints] workspace = true` (no inline `#![deny]`).
//! Calling `libm::exp` directly outside `fpline_core::det` MUST fail `clippy::disallowed_methods`.

pub fn forbidden_direct_libm(x: f64) -> f64 {
    libm::exp(x)
}
