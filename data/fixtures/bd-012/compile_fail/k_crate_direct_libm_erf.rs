//! Both direct calls must fail under the inherited workspace lint policy.
#![forbid(unsafe_code)]

pub fn forbidden_direct_libm_erf(x: f64) -> f64 {
    libm::erf(x)
}

pub fn forbidden_direct_libm_erfc(x: f64) -> f64 {
    libm::erfc(x)
}
