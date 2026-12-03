//! Exact 16-byte order-preserving signed i128 BLOB keys and checked Rust aggregation.
//!
//! SQLite orders all INTEGER/REAL values before BLOB/TEXT and compares BLOBs by
//! unsigned byte lexicographic order (`memcmp`). Storing scaled fixed-point
//! `i128` values as a single 16-byte BLOB with the sign bit flipped preserves
//! exact numeric order across the full `i128::MIN..=i128::MAX` domain,
//! including across the `i64` boundary and extreme negative values.
//!
//! Sums and averages are always computed in Rust with checked `i128`
//! arithmetic — never in SQL `SUM`/`AVG`.

use std::fmt;

/// Default canonical fixed-point scale for Ratebase/Form 2/6 monetary & quantity
/// projection columns (6 fractional decimal digits, exact for dollars/cents/mills/micro-units).
pub const DEFAULT_AMOUNT_SCALE: u8 = 6;

/// Maximum supported decimal scale for exact `i128` scaling (`10^18` fits comfortably in `i128`).
pub const MAX_REGISTERED_SCALE: u8 = 18;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum KeyError {
    ScaleOutOfRange {
        scale: u8,
        max: u8,
    },
    InexactScale {
        column: String,
        value_mantissa: i128,
        value_scale: u8,
        column_scale: u8,
    },
    ScaleOverflow {
        column: String,
        value_mantissa: i128,
        value_scale: u8,
        column_scale: u8,
    },
    InvalidKeyLength {
        actual: usize,
    },
    ArithmeticOverflow {
        operation: &'static str,
    },
    EmptyAggregation,
}

impl fmt::Display for KeyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ScaleOutOfRange { scale, max } => {
                write!(f, "registered scale {scale} exceeds maximum {max}")
            }
            Self::InexactScale {
                column,
                value_mantissa,
                value_scale,
                column_scale,
            } => write!(
                f,
                "column '{column}' requires exact scale {column_scale}; value {value_mantissa}e-{value_scale} cannot be represented without rounding"
            ),
            Self::ScaleOverflow {
                column,
                value_mantissa,
                value_scale,
                column_scale,
            } => write!(
                f,
                "column '{column}' overflowed i128 rescaling {value_mantissa}e-{value_scale} to scale {column_scale}"
            ),
            Self::InvalidKeyLength { actual } => {
                write!(f, "ordered decimal key must be 16 bytes, got {actual}")
            }
            Self::ArithmeticOverflow { operation } => {
                write!(f, "checked i128 overflow during {operation}")
            }
            Self::EmptyAggregation => write!(f, "cannot compute average over empty set"),
        }
    }
}

impl std::error::Error for KeyError {}

/// One registered decimal column scale. Every admitted row must convert
/// *exactly* to this scale; values requiring rounding are refused.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RegisteredScale {
    pub column: String,
    pub scale: u8,
}

impl RegisteredScale {
    pub fn new(column: impl Into<String>, scale: u8) -> Result<Self, KeyError> {
        if scale > MAX_REGISTERED_SCALE {
            return Err(KeyError::ScaleOutOfRange {
                scale,
                max: MAX_REGISTERED_SCALE,
            });
        }
        Ok(Self {
            column: column.into(),
            scale,
        })
    }

    /// Convert `(mantissa, value_scale)` into the registered column scale with
    /// zero rounding, then encode as a 16-byte order-preserving BLOB key.
    pub fn encode_exact(
        &self,
        mantissa: i128,
        value_scale: u8,
    ) -> Result<(i128, OrderedDecimalKey), KeyError> {
        let scaled = rescale_exact(&self.column, mantissa, value_scale, self.scale)?;
        Ok((scaled, OrderedDecimalKey::from_i128(scaled)))
    }
}

/// 16-byte big-endian sign-bit-flipped representation of a scaled `i128`.
///
/// `key = big_endian(u128_bits(mantissa) XOR 2^127)`.
/// Byte-wise lexicographic (`memcmp`) ordering equals signed `i128` ordering
/// for every value from `i128::MIN` to `i128::MAX`.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct OrderedDecimalKey([u8; 16]);

impl OrderedDecimalKey {
    const SIGN_BIT: u128 = 1u128 << 127;

    #[must_use]
    pub const fn from_i128(mantissa: i128) -> Self {
        let flipped = (mantissa as u128) ^ Self::SIGN_BIT;
        Self(flipped.to_be_bytes())
    }

    #[must_use]
    pub const fn to_i128(self) -> i128 {
        let flipped = u128::from_be_bytes(self.0);
        (flipped ^ Self::SIGN_BIT) as i128
    }

    #[must_use]
    pub const fn as_bytes(&self) -> &[u8; 16] {
        &self.0
    }

    pub fn from_slice(bytes: &[u8]) -> Result<Self, KeyError> {
        if bytes.len() != 16 {
            return Err(KeyError::InvalidKeyLength {
                actual: bytes.len(),
            });
        }
        let mut arr = [0u8; 16];
        arr.copy_from_slice(bytes);
        Ok(Self(arr))
    }
}

/// Exact power-of-ten rescaling with zero rounding.
pub fn rescale_exact(
    column: &str,
    mantissa: i128,
    value_scale: u8,
    target_scale: u8,
) -> Result<i128, KeyError> {
    if value_scale == target_scale || mantissa == 0 {
        return Ok(mantissa);
    }
    if value_scale < target_scale {
        let delta = u32::from(target_scale - value_scale);
        let factor = 10i128
            .checked_pow(delta)
            .ok_or_else(|| KeyError::ScaleOverflow {
                column: column.to_owned(),
                value_mantissa: mantissa,
                value_scale,
                column_scale: target_scale,
            })?;
        mantissa
            .checked_mul(factor)
            .ok_or_else(|| KeyError::ScaleOverflow {
                column: column.to_owned(),
                value_mantissa: mantissa,
                value_scale,
                column_scale: target_scale,
            })
    } else {
        let delta = u32::from(value_scale - target_scale);
        let factor = 10i128
            .checked_pow(delta)
            .ok_or_else(|| KeyError::InexactScale {
                column: column.to_owned(),
                value_mantissa: mantissa,
                value_scale,
                column_scale: target_scale,
            })?;
        if mantissa % factor != 0 {
            return Err(KeyError::InexactScale {
                column: column.to_owned(),
                value_mantissa: mantissa,
                value_scale,
                column_scale: target_scale,
            });
        }
        Ok(mantissa / factor)
    }
}

/// Checked `i128` sum in Rust (never delegated to SQL `SUM`).
pub fn checked_sum_i128<I>(values: I) -> Result<i128, KeyError>
where
    I: IntoIterator<Item = i128>,
{
    let mut acc: i128 = 0;
    for v in values {
        acc = acc
            .checked_add(v)
            .ok_or(KeyError::ArithmeticOverflow { operation: "sum" })?;
    }
    Ok(acc)
}

/// Exact checked `i128` aggregation summary computed in Rust.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ExactAggregate {
    pub count: u64,
    pub scale: u8,
    pub sum_mantissa: i128,
    /// Truncated integer quotient `sum_mantissa / count` (at `scale`), plus exact remainder.
    pub mean_quotient_mantissa: i128,
    pub mean_remainder: i128,
    pub min_mantissa: i128,
    pub max_mantissa: i128,
}

/// Compute exact count, sum, min, max, and exact quotient+remainder mean in Rust `i128`.
pub fn checked_aggregate_i128(values: &[i128], scale: u8) -> Result<ExactAggregate, KeyError> {
    if values.is_empty() {
        return Err(KeyError::EmptyAggregation);
    }
    let sum_mantissa = checked_sum_i128(values.iter().copied())?;
    let count_i128 = i128::try_from(values.len()).map_err(|_| KeyError::ArithmeticOverflow {
        operation: "count",
    })?;
    let min_mantissa = values.iter().copied().min().unwrap_or(0);
    let max_mantissa = values.iter().copied().max().unwrap_or(0);
    Ok(ExactAggregate {
        count: values.len() as u64,
        scale,
        sum_mantissa,
        mean_quotient_mantissa: sum_mantissa / count_i128,
        mean_remainder: sum_mantissa % count_i128,
        min_mantissa,
        max_mantissa,
    })
}
