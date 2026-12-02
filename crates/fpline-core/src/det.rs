//! Pinned, software-only transcendentals (ADR-SUB-001).
//!
//! All inputs and returned values are finite. Undefined domains and overflow are
//! typed errors. Mathematical zero is returned as +0.0; subnormals are retained.
//! No platform libm function, runtime CPU dispatch or fused contraction is used.
#![allow(clippy::disallowed_methods)] // The sole approved FD-CORE-00 libm boundary.
use crate::numeric::NumericError;

fn input(value: f64) -> Result<(), NumericError> {
    if value.is_nan() {
        Err(NumericError::NaN)
    } else if !value.is_finite() {
        Err(NumericError::NonFinite)
    } else {
        Ok(())
    }
}

fn output(function: &'static str, value: f64) -> Result<f64, NumericError> {
    if value.is_nan() {
        Err(NumericError::Domain { function })
    } else if !value.is_finite() {
        Err(NumericError::Overflow)
    } else {
        Ok(if value == 0.0 { 0.0 } else { value })
    }
}

pub fn exp(value: f64) -> Result<f64, NumericError> {
    input(value)?;
    output("exp", libm::exp(value))
}

pub fn ln(value: f64) -> Result<f64, NumericError> {
    input(value)?;
    if value <= 0.0 {
        return Err(NumericError::Domain { function: "ln" });
    }
    output("ln", libm::log(value))
}

/// Stable logarithm near one, including binary log losses for rare events.
pub fn ln_1p(value: f64) -> Result<f64, NumericError> {
    input(value)?;
    if value <= -1.0 {
        return Err(NumericError::Domain { function: "ln_1p" });
    }
    output("ln_1p", libm::log1p(value))
}

/// Error function for analytic Gaussian scores; finite inputs only.
pub fn erf(value: f64) -> Result<f64, NumericError> {
    input(value)?;
    output("erf", libm::erf(value))
}

/// Complementary error function without subtracting a rounded CDF from one.
pub fn erfc(value: f64) -> Result<f64, NumericError> {
    input(value)?;
    output("erfc", libm::erfc(value))
}

pub fn pow(base: f64, exponent: f64) -> Result<f64, NumericError> {
    input(base)?;
    input(exponent)?;
    if (base == 0.0 && exponent < 0.0) || (base < 0.0 && exponent.fract() != 0.0) {
        return Err(NumericError::Domain { function: "pow" });
    }
    output("pow", libm::pow(base, exponent))
}

pub fn sin(value: f64) -> Result<f64, NumericError> {
    input(value)?;
    output("sin", libm::sin(value))
}

pub fn cos(value: f64) -> Result<f64, NumericError> {
    input(value)?;
    output("cos", libm::cos(value))
}

/// Arguments follow the conventional `atan2(y, x)` order.
pub fn atan2(y: f64, x: f64) -> Result<f64, NumericError> {
    input(y)?;
    input(x)?;
    output("atan2", libm::atan2(y, x))
}

pub fn cbrt(value: f64) -> Result<f64, NumericError> {
    input(value)?;
    output("cbrt", libm::cbrt(value))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn det_exact_points() {
        for (actual, expected) in [
            (exp(0.0), 1.0_f64),
            (ln(1.0), 0.0),
            (pow(2.0, 10.0), 1024.0),
            (cbrt(27.0), 3.0),
            (sin(0.0), 0.0),
            (cos(0.0), 1.0),
            (atan2(0.0, 1.0), 0.0),
            (cbrt(-8.0), -2.0),
            (pow(0.0, 0.0), 1.0),
        ] {
            assert_eq!(actual.unwrap().to_bits(), expected.to_bits());
        }
    }

    #[test]
    fn det_domain_edges() {
        assert_eq!(ln(-1.0), Err(NumericError::Domain { function: "ln" }));
        assert_eq!(ln(0.0), Err(NumericError::Domain { function: "ln" }));
        assert_eq!(
            pow(-2.0, 0.5),
            Err(NumericError::Domain { function: "pow" })
        );
        assert_eq!(
            pow(0.0, -1.0),
            Err(NumericError::Domain { function: "pow" })
        );
        assert_eq!(exp(710.0), Err(NumericError::Overflow));
        assert_eq!(sin(f64::INFINITY), Err(NumericError::NonFinite));
        assert_eq!(cos(f64::NAN), Err(NumericError::NaN));
        // ln(2^-1074) = -1074 ln(2); binary64 rounding of that independent
        // high-precision mathematical identity is 0xc0874385446d71c3.
        assert_eq!(
            ln(f64::from_bits(1)).unwrap().to_bits(),
            0xc087_4385_446d_71c3
        );
        assert_eq!(sin(-0.0).unwrap().to_bits(), 0);
        assert!(exp(-744.0).unwrap() > 0.0, "subnormals must not be flushed");
        assert!(
            exp(f64::from_bits(0x4086_2e42_fefa_39ef))
                .unwrap()
                .is_finite()
        );
    }

    #[test]
    fn score_transcendentals_preserve_domains_and_small_values() {
        assert_eq!(erf(0.0).unwrap().to_bits(), 0);
        assert_eq!(erf(-0.0).unwrap().to_bits(), 0);
        assert_eq!(erfc(0.0), Ok(1.0));
        assert_eq!(ln_1p(0.0).unwrap().to_bits(), 0);
        assert_eq!(ln_1p(-1.0), Err(NumericError::Domain { function: "ln_1p" }));
        assert_eq!(erf(f64::INFINITY), Err(NumericError::NonFinite));
        assert_eq!(erfc(f64::NAN), Err(NumericError::NaN));
        assert_eq!(ln_1p(f64::INFINITY), Err(NumericError::NonFinite));
        let tiny = f64::from_bits(1);
        assert_eq!(ln_1p(tiny).unwrap().to_bits(), tiny.to_bits());
        assert_eq!(ln_1p(-tiny).unwrap().to_bits(), (-tiny).to_bits());
        assert!(erfc(10.0).unwrap() > 0.0);
    }
}
