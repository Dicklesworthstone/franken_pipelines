#![forbid(unsafe_code)]

// Each marked line must produce clippy::disallowed_methods in the negative probe.
pub fn bypass_deterministic_boundary(x: f64, y: f64) -> f64 {
    let mut result = x.exp(); // forbidden
    result += x.ln(); // forbidden
    result += x.powf(y); // forbidden
    result += x.sin(); // forbidden
    result += x.cos(); // forbidden
    result += x.atan2(y); // forbidden
    result += x.cbrt(); // forbidden
    result += x.mul_add(x, y); // forbidden
    result += libm::exp(x); // forbidden
    result += libm::log(x); // forbidden
    result += libm::pow(x, y); // forbidden
    result += libm::sin(x); // forbidden
    result += libm::cos(x); // forbidden
    result += libm::atan2(x, y); // forbidden
    result += libm::cbrt(x); // forbidden
    result
}
