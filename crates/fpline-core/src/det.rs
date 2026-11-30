//! Pure-Rust deterministic transcendentals (`core::det`, §43.4, §41.7, FD-CORE-00, ADR-SUB-01).
//!
//! Wraps pinned `libm = "=0.2.16"` compiled with `default-features = false` (disabling
//! `arch` hardware overrides so identical pure-Rust IEEE-754 routines execute on both
//! `x86_64-unknown-linux-gnu` and `aarch64-apple-darwin`, PO-NUM-3).
//!
//! Every function rejects NaN inputs and NaN-producing domain violations with a typed
//! [`DetError`] — a NaN never escapes `core::det`.

use core::fmt;

use crate::class::{ClassifiedOutput, FieldClass, OutputClass, OutputSchema};

/// Identifies which deterministic math operation returned an error.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DetOp {
    /// Natural exponential `e^x`.
    Exp,
    /// Natural logarithm `ln(x)`.
    Ln,
    /// Power `x^y`.
    Pow,
    /// Sine `sin(x)`.
    Sin,
    /// Cosine `cos(x)`.
    Cos,
    /// Two-argument arctangent `atan2(y, x)`.
    Atan2,
    /// Cube root `cbrt(x)`.
    Cbrt,
    /// IEEE-754 correctly rounded square root `sqrt(x)`.
    Sqrt,
}

impl DetOp {
    /// Canonical operation name.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Exp => "exp",
            Self::Ln => "ln",
            Self::Pow => "pow",
            Self::Sin => "sin",
            Self::Cos => "cos",
            Self::Atan2 => "atan2",
            Self::Cbrt => "cbrt",
            Self::Sqrt => "sqrt",
        }
    }

    /// Parses a numeric opcode (`0..=6` used by the KA-SUB-12 binary corpus).
    #[must_use]
    pub const fn from_ka_sub_12_opcode(code: u8) -> Option<Self> {
        match code {
            0 => Some(Self::Exp),
            1 => Some(Self::Ln),
            2 => Some(Self::Pow),
            3 => Some(Self::Sin),
            4 => Some(Self::Cos),
            5 => Some(Self::Atan2),
            6 => Some(Self::Cbrt),
            _ => None,
        }
    }

    /// Returns the numeric opcode (`0..=6`) for the seven KA-SUB-12 transcendental functions.
    #[must_use]
    pub const fn to_ka_sub_12_opcode(self) -> Option<u8> {
        match self {
            Self::Exp => Some(0),
            Self::Ln => Some(1),
            Self::Pow => Some(2),
            Self::Sin => Some(3),
            Self::Cos => Some(4),
            Self::Atan2 => Some(5),
            Self::Cbrt => Some(6),
            Self::Sqrt => None,
        }
    }
}

impl fmt::Display for DetOp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Typed error returned by [`crate::det`] on NaN inputs or NaN-producing domain violations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetError {
    /// One or more input arguments were IEEE-754 NaN.
    NanInput { op: DetOp },
    /// The input fell outside the real-valued domain and would produce NaN (e.g., `ln(-1.0)`).
    DomainError { op: DetOp, lhs_bits: u64, rhs_bits: u64 },
}

impl fmt::Display for DetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NanInput { op } => write!(f, "det::{op}: NaN input rejected (§43.4)"),
            Self::DomainError {
                op,
                lhs_bits,
                rhs_bits,
            } => write!(
                f,
                "det::{op}: domain error (lhs=0x{lhs_bits:016x}, rhs=0x{rhs_bits:016x}; NaN output forbidden)"
            ),
        }
    }
}

impl std::error::Error for DetError {}

/// Single `BitwisePortable` evaluation result from `core::det`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DetEval {
    /// Operation evaluated.
    pub op: DetOp,
    /// Deterministic IEEE-754 result (guaranteed non-NaN).
    pub value: f64,
}

impl ClassifiedOutput for DetEval {
    fn output_schema() -> OutputSchema {
        OutputSchema {
            type_name: "fpline_core::det::DetEval",
            authoritative: true,
            fields: vec![
                FieldClass::classified("op", OutputClass::Exact),
                FieldClass::classified("value", OutputClass::BitwisePortable),
            ],
        }
    }
}

#[inline]
fn finish_unary(op: DetOp, x: f64, out: f64) -> Result<f64, DetError> {
    if out.is_nan() {
        Err(DetError::DomainError {
            op,
            lhs_bits: x.to_bits(),
            rhs_bits: 0,
        })
    } else {
        Ok(out)
    }
}

#[inline]
fn finish_binary(op: DetOp, a: f64, b: f64, out: f64) -> Result<f64, DetError> {
    if out.is_nan() {
        Err(DetError::DomainError {
            op,
            lhs_bits: a.to_bits(),
            rhs_bits: b.to_bits(),
        })
    } else {
        Ok(out)
    }
}

/// Deterministic natural exponential `e^x` (`BitwisePortable`).
pub fn exp(x: f64) -> Result<f64, DetError> {
    if x.is_nan() {
        return Err(DetError::NanInput { op: DetOp::Exp });
    }
    #[allow(clippy::disallowed_methods)]
    let out = libm::exp(x);
    finish_unary(DetOp::Exp, x, out)
}

/// Deterministic natural logarithm `ln(x)` (`BitwisePortable`).
///
/// Rejects negative arguments (e.g., `ln(-1.0)`) with [`DetError::DomainError`].
/// Preserves subnormals such as `5e-324` (`f64::from_bits(1)`).
pub fn ln(x: f64) -> Result<f64, DetError> {
    if x.is_nan() {
        return Err(DetError::NanInput { op: DetOp::Ln });
    }
    if x < 0.0 {
        return Err(DetError::DomainError {
            op: DetOp::Ln,
            lhs_bits: x.to_bits(),
            rhs_bits: 0,
        });
    }
    #[allow(clippy::disallowed_methods)]
    let out = libm::log(x);
    finish_unary(DetOp::Ln, x, out)
}

/// Deterministic power `x^y` (`BitwisePortable`).
///
/// Guarantees `pow(0.0, 0.0) == 1.0` and rejects NaN inputs or NaN-producing
/// negative bases with fractional exponents with [`DetError::DomainError`].
pub fn pow(x: f64, y: f64) -> Result<f64, DetError> {
    if x.is_nan() || y.is_nan() {
        return Err(DetError::NanInput { op: DetOp::Pow });
    }
    #[allow(clippy::disallowed_methods)]
    let out = libm::pow(x, y);
    finish_binary(DetOp::Pow, x, y, out)
}

/// Deterministic sine `sin(x)` (`BitwisePortable`).
pub fn sin(x: f64) -> Result<f64, DetError> {
    if x.is_nan() {
        return Err(DetError::NanInput { op: DetOp::Sin });
    }
    #[allow(clippy::disallowed_methods)]
    let out = libm::sin(x);
    finish_unary(DetOp::Sin, x, out)
}

/// Deterministic cosine `cos(x)` (`BitwisePortable`).
pub fn cos(x: f64) -> Result<f64, DetError> {
    if x.is_nan() {
        return Err(DetError::NanInput { op: DetOp::Cos });
    }
    #[allow(clippy::disallowed_methods)]
    let out = libm::cos(x);
    finish_unary(DetOp::Cos, x, out)
}

/// Deterministic two-argument arctangent `atan2(y, x)` (`BitwisePortable`).
pub fn atan2(y: f64, x: f64) -> Result<f64, DetError> {
    if y.is_nan() || x.is_nan() {
        return Err(DetError::NanInput { op: DetOp::Atan2 });
    }
    #[allow(clippy::disallowed_methods)]
    let out = libm::atan2(y, x);
    finish_binary(DetOp::Atan2, y, x, out)
}

/// Deterministic cube root `cbrt(x)` (`BitwisePortable`).
pub fn cbrt(x: f64) -> Result<f64, DetError> {
    if x.is_nan() {
        return Err(DetError::NanInput { op: DetOp::Cbrt });
    }
    #[allow(clippy::disallowed_methods)]
    let out = libm::cbrt(x);
    finish_unary(DetOp::Cbrt, x, out)
}

/// IEEE-754 correctly rounded square root `sqrt(x)` (`BitwisePortable`).
///
/// Rejects negative and NaN inputs with [`DetError`] rather than returning NaN.
pub fn sqrt(x: f64) -> Result<f64, DetError> {
    if x.is_nan() {
        return Err(DetError::NanInput { op: DetOp::Sqrt });
    }
    if x < 0.0 {
        return Err(DetError::DomainError {
            op: DetOp::Sqrt,
            lhs_bits: x.to_bits(),
            rhs_bits: 0,
        });
    }
    finish_unary(DetOp::Sqrt, x, x.sqrt())
}

/// Evaluates one of the seven KA-SUB-12 transcendental ops by opcode.
pub fn eval_ka_sub_12_op(op: DetOp, a: f64, b: f64) -> Result<f64, DetError> {
    match op {
        DetOp::Exp => exp(a),
        DetOp::Ln => ln(a),
        DetOp::Pow => pow(a, b),
        DetOp::Sin => sin(a),
        DetOp::Cos => cos(a),
        DetOp::Atan2 => atan2(a, b),
        DetOp::Cbrt => cbrt(a),
        DetOp::Sqrt => sqrt(a),
    }
}
