#![forbid(unsafe_code)]
#![deny(clippy::disallowed_methods)]

//! BD-012 compile-fail fixture `k_crate_direct_libm`:
//! Calling `libm::exp` directly outside `fpline_core::det` MUST fail `clippy::disallowed_methods`.

pub fn forbidden_direct_libm(x: f64) -> f64 {
    libm::exp(x)
}
