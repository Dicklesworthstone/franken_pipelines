#![forbid(unsafe_code)]

//! BD-012 compile-fail fixture `k_crate_platform_exp`:
//! Inherits `[workspace.lints]` via `[lints] workspace = true` (no inline `#![deny]`).
//! Calling `f64::exp` in a K/E crate MUST fail `clippy::disallowed_methods`.

pub fn forbidden_platform_exp(x: f64) -> f64 {
    x.exp()
}
