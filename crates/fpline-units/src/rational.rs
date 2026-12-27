//! Checked exact arithmetic. No intermediate conversion passes through f64.
use crate::UnitError;
use fpline_core::{ClassifiedOutput, OutputClass};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub struct Rational {
    numerator: i128,
    denominator: u128,
}

const fn gcd(mut a: u128, mut b: u128) -> u128 {
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    a
}
fn signed(magnitude: u128, negative: bool) -> Result<i128, UnitError> {
    if negative && magnitude == 1_u128 << 127 {
        return Ok(i128::MIN);
    }
    let value = i128::try_from(magnitude).map_err(|_| UnitError::Overflow)?;
    Ok(if negative { -value } else { value })
}
impl Rational {
    pub const ZERO: Self = Self::from_integer(0);
    pub const ONE: Self = Self::from_integer(1);
    pub const fn from_integer(numerator: i128) -> Self {
        Self {
            numerator,
            denominator: 1,
        }
    }
    pub const fn new(numerator: i128, denominator: u128) -> Result<Self, UnitError> {
        if denominator == 0 {
            return Err(UnitError::Invalid("zero denominator"));
        }
        let divisor = gcd(numerator.unsigned_abs(), denominator);
        let magnitude = numerator.unsigned_abs() / divisor;
        let numerator = if numerator < 0 {
            if magnitude == 1_u128 << 127 {
                i128::MIN
            } else {
                -(magnitude as i128)
            }
        } else {
            magnitude as i128
        };
        Ok(Self {
            numerator,
            denominator: denominator / divisor,
        })
    }
    pub const fn numerator(self) -> i128 {
        self.numerator
    }
    pub const fn denominator(self) -> u128 {
        self.denominator
    }
    pub const fn is_positive(self) -> bool {
        self.numerator > 0
    }
    pub fn checked_neg(self) -> Result<Self, UnitError> {
        Self::new(
            self.numerator.checked_neg().ok_or(UnitError::Overflow)?,
            self.denominator,
        )
    }
    pub fn checked_mul(self, other: Self) -> Result<Self, UnitError> {
        let a = gcd(self.numerator.unsigned_abs(), other.denominator);
        let b = gcd(other.numerator.unsigned_abs(), self.denominator);
        let magnitude = (self.numerator.unsigned_abs() / a)
            .checked_mul(other.numerator.unsigned_abs() / b)
            .ok_or(UnitError::Overflow)?;
        let denominator = (self.denominator / b)
            .checked_mul(other.denominator / a)
            .ok_or(UnitError::Overflow)?;
        Self::new(
            signed(magnitude, (self.numerator < 0) != (other.numerator < 0))?,
            denominator,
        )
    }
    pub fn checked_div(self, other: Self) -> Result<Self, UnitError> {
        if other.numerator == 0 {
            return Err(UnitError::Invalid("division by zero"));
        }
        let a = gcd(
            self.numerator.unsigned_abs(),
            other.numerator.unsigned_abs(),
        );
        let b = gcd(other.denominator, self.denominator);
        let magnitude = (self.numerator.unsigned_abs() / a)
            .checked_mul(other.denominator / b)
            .ok_or(UnitError::Overflow)?;
        let denominator = (self.denominator / b)
            .checked_mul(other.numerator.unsigned_abs() / a)
            .ok_or(UnitError::Overflow)?;
        Self::new(
            signed(magnitude, (self.numerator < 0) != (other.numerator < 0))?,
            denominator,
        )
    }
    pub fn checked_add(self, other: Self) -> Result<Self, UnitError> {
        self.add_signed(other, false)
    }
    fn add_signed(self, other: Self, subtract: bool) -> Result<Self, UnitError> {
        let divisor = gcd(self.denominator, other.denominator);
        let left_factor = other.denominator / divisor;
        let right_factor = self.denominator / divisor;
        let left = Wide::multiply(self.numerator.unsigned_abs(), left_factor);
        let right = Wide::multiply(other.numerator.unsigned_abs(), right_factor);
        let other_negative = (other.numerator < 0) != subtract;
        let (magnitude, negative) = if (self.numerator < 0) == other_negative {
            (left.checked_add(right)?, self.numerator < 0)
        } else if left >= right {
            (left.subtract(right), self.numerator < 0)
        } else {
            (right.subtract(left), other_negative)
        };
        let reduction = gcd(magnitude.div_rem(divisor).1, divisor);
        let numerator = magnitude.div_rem(reduction).0.as_u128()?;
        let denominator = right_factor
            .checked_mul(other.denominator / reduction)
            .ok_or(UnitError::Overflow)?;
        Self::new(signed(numerator, negative)?, denominator)
    }
    pub fn checked_sub(self, other: Self) -> Result<Self, UnitError> {
        self.add_signed(other, true)
    }
    pub fn from_decimal(mantissa: i128, scale: u8) -> Result<Self, UnitError> {
        Self::new(mantissa, decimal_factor(scale)?)
    }
    pub fn round(self, mode: RoundingMode) -> Result<RoundedInteger, UnitError> {
        round_wide(
            Wide::from(self.numerator.unsigned_abs()),
            self.denominator,
            self.numerator < 0,
            mode,
        )
    }
    pub fn round_scaled(self, scale: u8, mode: RoundingMode) -> Result<RoundedInteger, UnitError> {
        round_wide(
            Wide::multiply(self.numerator.unsigned_abs(), decimal_factor(scale)?),
            self.denominator,
            self.numerator < 0,
            mode,
        )
    }
}
impl ClassifiedOutput for Rational {
    const OUTPUT_CLASS: OutputClass = OutputClass::Exact;
}

pub fn decimal_factor(scale: u8) -> Result<u128, UnitError> {
    if scale > 38 {
        return Err(UnitError::Invalid("decimal scale"));
    }
    Ok(10_u128.pow(u32::from(scale)))
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RoundingMode {
    Exact,
    TowardZero,
    AwayFromZero,
    Floor,
    Ceiling,
    HalfUp,
    HalfDown,
    HalfEven,
    HalfAwayFromZero,
    HalfTowardZero,
}

/// The remainder is the unsigned magnitude discarded by truncation before
/// rounding. Its sign is carried separately so the full u128 domain is retained.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RoundedInteger {
    pub value: i128,
    pub remainder: u128,
    pub denominator: u128,
    pub negative: bool,
}
impl RoundedInteger {
    pub const fn is_exact(self) -> bool {
        self.remainder == 0
    }
}

fn round_wide(
    magnitude: Wide,
    denominator: u128,
    negative: bool,
    mode: RoundingMode,
) -> Result<RoundedInteger, UnitError> {
    let (quotient, remainder) = magnitude.div_rem(denominator);
    let quotient = quotient.as_u128()?;
    let increment = if remainder == 0 {
        false
    } else {
        match mode {
            RoundingMode::Exact => return Err(UnitError::PrecisionLoss),
            RoundingMode::TowardZero => false,
            RoundingMode::AwayFromZero => true,
            RoundingMode::Floor => negative,
            RoundingMode::Ceiling => !negative,
            RoundingMode::HalfUp => {
                remainder > denominator - remainder
                    || (remainder == denominator - remainder && !negative)
            }
            RoundingMode::HalfDown => {
                remainder > denominator - remainder
                    || (remainder == denominator - remainder && negative)
            }
            RoundingMode::HalfAwayFromZero => remainder >= denominator - remainder,
            RoundingMode::HalfTowardZero => remainder > denominator - remainder,
            RoundingMode::HalfEven => {
                remainder > denominator - remainder
                    || (remainder == denominator - remainder && !quotient.is_multiple_of(2))
            }
        }
    };
    Ok(RoundedInteger {
        value: signed(
            quotient
                .checked_add(u128::from(increment))
                .ok_or(UnitError::Overflow)?,
            negative,
        )?,
        remainder,
        denominator,
        negative,
    })
}

/// Internal fixed-width workspace for products of two u128 values. This avoids
/// false i128 overflows before a division or opposite-sign cancellation.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
struct Wide {
    hi: u128,
    lo: u128,
}
impl From<u128> for Wide {
    fn from(lo: u128) -> Self {
        Self { hi: 0, lo }
    }
}
impl Wide {
    fn multiply(a: u128, b: u128) -> Self {
        let a = [a as u64, (a >> 64) as u64];
        let b = [b as u64, (b >> 64) as u64];
        let mut out = [0_u64; 4];
        for (i, left) in a.into_iter().enumerate() {
            let mut carry = 0_u128;
            for (j, right) in b.into_iter().enumerate() {
                let value = u128::from(left) * u128::from(right) + u128::from(out[i + j]) + carry;
                out[i + j] = value as u64;
                carry = value >> 64;
            }
            out[i + 2] = carry as u64;
        }
        Self {
            hi: (u128::from(out[3]) << 64) | u128::from(out[2]),
            lo: (u128::from(out[1]) << 64) | u128::from(out[0]),
        }
    }
    fn checked_add(self, other: Self) -> Result<Self, UnitError> {
        let (lo, carry) = self.lo.overflowing_add(other.lo);
        let hi = self
            .hi
            .checked_add(other.hi)
            .and_then(|n| n.checked_add(u128::from(carry)))
            .ok_or(UnitError::Overflow)?;
        Ok(Self { hi, lo })
    }
    fn subtract(self, other: Self) -> Self {
        debug_assert!(self >= other);
        let (lo, borrow) = self.lo.overflowing_sub(other.lo);
        Self {
            hi: self.hi - other.hi - u128::from(borrow),
            lo,
        }
    }
    fn div_rem(self, denominator: u128) -> (Self, u128) {
        debug_assert_ne!(denominator, 0);
        let mut quotient = Self::from(0);
        let mut remainder = 0_u128;
        for shift in (0..256).rev() {
            let bit = if shift >= 128 {
                (self.hi >> (shift - 128)) & 1
            } else {
                (self.lo >> shift) & 1
            };
            let carry = remainder >> 127;
            remainder = (remainder << 1) | bit;
            if carry != 0 || remainder >= denominator {
                remainder = remainder.wrapping_sub(denominator);
                if shift >= 128 {
                    quotient.hi |= 1_u128 << (shift - 128);
                } else {
                    quotient.lo |= 1_u128 << shift;
                }
            }
        }
        (quotient, remainder)
    }
    fn as_u128(self) -> Result<u128, UnitError> {
        if self.hi != 0 {
            return Err(UnitError::Overflow);
        }
        Ok(self.lo)
    }
}

/// Exact product rounding witness. Limbs are little-endian base 2^64. The
/// remainder describes truncation before the rounding mode, with a separate sign.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ProductRounding {
    pub value: i128,
    pub remainder: [u64; 4],
    pub denominator: [u64; 4],
    pub negative: bool,
}
impl ProductRounding {
    pub const fn is_exact(self) -> bool {
        self.remainder[0] == 0
            && self.remainder[1] == 0
            && self.remainder[2] == 0
            && self.remainder[3] == 0
    }
}

/// Round an integer times an exact rational without requiring its unrounded
/// numerator to fit i128. Useful for currency minor units and FX.
pub fn round_integer_product(
    amount: i128,
    ratio: Rational,
    target_scale: u8,
    mode: RoundingMode,
) -> Result<ProductRounding, UnitError> {
    let magnitude = Wide::multiply(amount.unsigned_abs(), ratio.numerator.unsigned_abs())
        .checked_mul_u128(decimal_factor(target_scale)?)?;
    round_product_wide(
        magnitude,
        Wide::from(ratio.denominator),
        (amount < 0) != (ratio.numerator < 0),
        mode,
    )
}

/// Multiply two filed decimals and round only the final result at target_scale.
/// No unrounded decimal product is forced into the i128 boundary type.
pub fn round_decimal_product(
    left: i128,
    left_scale: u8,
    right: i128,
    right_scale: u8,
    target_scale: u8,
    mode: RoundingMode,
) -> Result<ProductRounding, UnitError> {
    decimal_factor(left_scale)?;
    decimal_factor(right_scale)?;
    decimal_factor(target_scale)?;
    let mut magnitude = Wide::multiply(left.unsigned_abs(), right.unsigned_abs());
    let combined = u16::from(left_scale) + u16::from(right_scale);
    let target = u16::from(target_scale);
    let mut denominator = Wide::from(1);
    if target >= combined {
        magnitude = magnitude.checked_mul_u128(decimal_factor((target - combined) as u8)?)?;
    } else {
        for _ in 0..combined - target {
            denominator = denominator.checked_mul_u128(10)?;
        }
    }
    round_product_wide(magnitude, denominator, (left < 0) != (right < 0), mode)
}
fn round_product_wide(
    magnitude: Wide,
    denominator: Wide,
    negative: bool,
    mode: RoundingMode,
) -> Result<ProductRounding, UnitError> {
    let (quotient, remainder) = magnitude.div_rem_wide(denominator);
    let quotient = quotient.as_u128()?;
    let compare = remainder.cmp(&denominator.subtract(remainder));
    let nonzero = remainder != Wide::from(0);
    let increment = nonzero
        && match mode {
            RoundingMode::Exact => return Err(UnitError::PrecisionLoss),
            RoundingMode::TowardZero => false,
            RoundingMode::AwayFromZero => true,
            RoundingMode::Floor => negative,
            RoundingMode::Ceiling => !negative,
            RoundingMode::HalfUp => compare.is_gt() || (compare.is_eq() && !negative),
            RoundingMode::HalfDown => compare.is_gt() || (compare.is_eq() && negative),
            RoundingMode::HalfAwayFromZero => !compare.is_lt(),
            RoundingMode::HalfTowardZero => compare.is_gt(),
            RoundingMode::HalfEven => {
                compare.is_gt() || (compare.is_eq() && !quotient.is_multiple_of(2))
            }
        };
    Ok(ProductRounding {
        value: signed(
            quotient
                .checked_add(u128::from(increment))
                .ok_or(UnitError::Overflow)?,
            negative,
        )?,
        remainder: remainder.limbs(),
        denominator: denominator.limbs(),
        negative,
    })
}

/// Round the exact binary significand and exponent, after cancelling powers of
/// two in the declared decimal scale against the denominator.
pub(crate) fn round_engine_f64(
    value: f64, scale: u8, mode: RoundingMode,
) -> Result<ProductRounding, UnitError> {
    let decimal = decimal_factor(scale)?;
    let bits = value.to_bits();
    let exponent_bits = ((bits >> 52) & 0x7ff) as i32;
    let stored_fraction = bits & ((1 << 52) - 1);
    let (mut significand, mut exponent) = if exponent_bits == 0 {
        (stored_fraction, -1074)
    } else {
        (stored_fraction | (1 << 52), exponent_bits - 1075)
    };
    if significand == 0 {
        return round_product_wide(Wide::from(0), Wide::from(1), false, mode);
    }
    let binary_zeros = significand.trailing_zeros();
    significand >>= binary_zeros;
    exponent += binary_zeros as i32;
    let negative = bits >> 63 != 0;
    if exponent >= 0 {
        let scaled = Wide::multiply(u128::from(significand), decimal);
        let mut shifted = scaled;
        let mut remaining = exponent as u32;
        while remaining >= 127 {
            shifted = shifted.checked_mul_u128(1 << 127)?;
            remaining -= 127;
        }
        return round_product_wide(shifted.checked_mul_u128(1 << remaining)?, Wide::from(1), negative, mode);
    }
    let power = exponent.unsigned_abs();
    let cancelled = power.min(decimal.trailing_zeros());
    let scaled = Wide::multiply(u128::from(significand), decimal >> cancelled);
    let denominator = match power - cancelled {
        shift @ 0..=127 => Wide::from(1 << shift),
        shift @ 128..=255 => Wide { hi: 1 << (shift - 128), lo: 0 },
        _ => return Err(UnitError::Overflow),
    };
    round_product_wide(scaled, denominator, negative, mode)
}

impl Wide {
    fn limbs(self) -> [u64; 4] {
        [
            self.lo as u64,
            (self.lo >> 64) as u64,
            self.hi as u64,
            (self.hi >> 64) as u64,
        ]
    }
    fn checked_mul_u128(self, factor: u128) -> Result<Self, UnitError> {
        let low = Self::multiply(self.lo, factor);
        let hi = self
            .hi
            .checked_mul(factor)
            .and_then(|hi| hi.checked_add(low.hi))
            .ok_or(UnitError::Overflow)?;
        Ok(Self { hi, lo: low.lo })
    }
    fn div_rem_wide(self, denominator: Self) -> (Self, Self) {
        debug_assert_ne!(denominator, Self::from(0));
        let mut quotient = Self::from(0);
        let mut remainder = Self::from(0);
        for shift in (0..256).rev() {
            let bit = if shift >= 128 {
                (self.hi >> (shift - 128)) & 1
            } else {
                (self.lo >> shift) & 1
            };
            let carry = remainder.hi >> 127;
            remainder = Self {
                hi: (remainder.hi << 1) | (remainder.lo >> 127),
                lo: (remainder.lo << 1) | bit,
            };
            if carry != 0 || remainder >= denominator {
                let (lo, borrow) = remainder.lo.overflowing_sub(denominator.lo);
                remainder = Self {
                    hi: remainder
                        .hi
                        .wrapping_sub(denominator.hi)
                        .wrapping_sub(u128::from(borrow)),
                    lo,
                };
                if shift >= 128 {
                    quotient.hi |= 1_u128 << (shift - 128);
                } else {
                    quotient.lo |= 1_u128 << shift;
                }
            }
        }
        (quotient, remainder)
    }
}

/// Round an entire physical conversion once after cancelling every numerator
/// against every denominator, including source and target decimal scales.
/// The normalized aggregate numerator and denominator must fit 256 bits.
pub(crate) fn round_factor_product(
    amount: i128,
    amount_scale: u8,
    factors: &[Rational],
    target_scale: u8,
    mode: RoundingMode,
) -> Result<ProductRounding, UnitError> {
    round_factor_ratio(amount, amount_scale, factors, target_scale, mode, false)
}

pub(crate) fn round_inverse_factor_product(
    amount: i128,
    amount_scale: u8,
    factors: &[Rational],
    target_scale: u8,
    mode: RoundingMode,
) -> Result<ProductRounding, UnitError> {
    round_factor_ratio(amount, amount_scale, factors, target_scale, mode, true)
}

fn round_factor_ratio(
    amount: i128,
    amount_scale: u8,
    factors: &[Rational],
    target_scale: u8,
    mode: RoundingMode,
    inverse: bool,
) -> Result<ProductRounding, UnitError> {
    decimal_factor(amount_scale)?;
    decimal_factor(target_scale)?;
    let mut numerators = Vec::with_capacity(factors.len() + 2);
    let mut denominators = Vec::with_capacity(factors.len() + 1);
    numerators.push(amount.unsigned_abs());
    let mut negative = amount < 0;
    for factor in factors {
        let magnitude = factor.numerator.unsigned_abs();
        if inverse {
            if magnitude == 0 {
                return Err(UnitError::Invalid("inverse zero conversion factor"));
            }
            numerators.push(factor.denominator);
            denominators.push(magnitude);
        } else {
            numerators.push(magnitude);
            denominators.push(factor.denominator);
        }
        negative ^= factor.numerator < 0;
    }
    if target_scale >= amount_scale {
        numerators.push(decimal_factor(target_scale - amount_scale)?);
    } else {
        denominators.push(decimal_factor(amount_scale - target_scale)?);
    }
    if numerators.contains(&0) {
        return round_product_wide(Wide::from(0), Wide::from(1), negative, mode);
    }
    cancel_factors(&mut numerators, &mut denominators);
    let numerator = numerators
        .into_iter()
        .try_fold(Wide::from(1), Wide::checked_mul_u128)?;
    let denominator = denominators
        .into_iter()
        .try_fold(Wide::from(1), Wide::checked_mul_u128)?;
    round_product_wide(numerator, denominator, negative, mode)
}

fn cancel_factors(numerators: &mut [u128], denominators: &mut [u128]) {
    for numerator in numerators {
        for denominator in &mut *denominators {
            let common = gcd(*numerator, *denominator);
            *numerator /= common;
            *denominator /= common;
        }
    }
}

/// Physical factors can include a large pressure followed by its reciprocal.
/// Reduce the entire chain before checking the exact result's storage bounds.
pub(crate) fn exact_factor_product(
    factors: impl ExactSizeIterator<Item = Rational>,
) -> Result<Rational, UnitError> {
    let mut numerators = Vec::with_capacity(factors.len());
    let mut denominators = Vec::with_capacity(factors.len());
    for factor in factors {
        if !factor.is_positive() {
            return Err(UnitError::Invalid("nonpositive conversion factor"));
        }
        numerators.push(factor.numerator.unsigned_abs());
        denominators.push(factor.denominator);
    }
    cancel_factors(&mut numerators, &mut denominators);
    let product = |parts: Vec<u128>| {
        parts.into_iter().try_fold(1u128, u128::checked_mul).ok_or(UnitError::Overflow)
    };
    Rational::new(signed(product(numerators)?, false)?, product(denominators)?)
}

/// Parse an exact signed decimal string (`[-]digits[.digits]`) into a `Rational` without floating-point intermediates.
#[allow(clippy::result_unit_err)]
pub fn parse_exact_decimal_rational(raw: &str) -> Result<Rational, ()> {
    let s = raw.trim();
    let (neg, body) = match s.as_bytes().first() {
        Some(b'-') => (true, &s[1..]),
        Some(b'+') => (false, &s[1..]),
        Some(_) => (false, s),
        None => return Err(()),
    };
    let (int_p, frac_raw) = match body.split_once('.') {
        Some((a, b)) if !a.is_empty() && !b.is_empty() => (a, b),
        Some(_) => return Err(()),
        None if !body.is_empty() => (body, ""),
        None => return Err(()),
    };
    if !int_p.bytes().all(|b| b.is_ascii_digit()) || !frac_raw.bytes().all(|b| b.is_ascii_digit()) {
        return Err(());
    }
    let frac_p = frac_raw.trim_end_matches('0');
    let scale = u8::try_from(frac_p.len()).map_err(|_| ())?;
    let mut mag = 0u128;
    for b in int_p.bytes().chain(frac_p.bytes()) {
        mag = mag
            .checked_mul(10)
            .and_then(|v| v.checked_add(u128::from(b - b'0')))
            .ok_or(())?;
    }
    let mantissa = if neg && mag == 1u128 << 127 {
        i128::MIN
    } else {
        let m = i128::try_from(mag).map_err(|_| ())?;
        if neg { -m } else { m }
    };
    Rational::from_decimal(mantissa, scale).map_err(|_| ())
}

/// Format a `Rational` as an exact terminating decimal string if its denominator is of the form `2^a * 5^b` with `max(a, b) <= max_scale`.
pub fn format_terminating_decimal(r: Rational, max_scale: u32) -> Option<String> {
    let den = r.denominator();
    if den == 0 {
        return None;
    }
    let (mut d, mut c2, mut c5) = (den, 0u32, 0u32);
    while d.is_multiple_of(2) {
        d /= 2;
        c2 += 1;
    }
    while d.is_multiple_of(5) {
        d /= 5;
        c5 += 1;
    }
    let k = c2.max(c5);
    if d != 1 || k > max_scale {
        return None;
    }
    let abs = r.numerator().unsigned_abs();
    let (int_p, rem) = (abs / den, abs % den);
    let sign = if r.numerator() < 0 { "-" } else { "" };
    if k == 0 {
        return Some(format!("{sign}{int_p}"));
    }
    let frac = rem
        .checked_mul(2u128.checked_pow(k - c2)?)?
        .checked_mul(5u128.checked_pow(k - c5)?)?;
    Some(format!("{sign}{int_p}.{frac:0>width$}", width = k as usize))
}

/// Parse an integer or `num/den` rational string into an exact `Rational`.
pub fn parse_rational_str(s: &str) -> Result<Rational, String> {
    if let Some((n_str, d_str)) = s.split_once('/') {
        let n: i128 = n_str
            .trim()
            .parse()
            .map_err(|_| "invalid rational numerator".to_owned())?;
        let d: u128 = d_str
            .trim()
            .parse()
            .map_err(|_| "invalid rational denominator".to_owned())?;
        Rational::new(n, d).map_err(|e| e.to_string())
    } else {
        let n: i128 = s
            .trim()
            .parse()
            .map_err(|_| "invalid rational integer".to_owned())?;
        Ok(Rational::from_integer(n))
    }
}

/// Render an exact rational as `"n"` when denominator is 1, else `"n/d"`.
#[must_use]
pub fn format_rational(r: Rational) -> String {
    if r.denominator() == 1 {
        r.numerator().to_string()
    } else {
        format!("{}/{}", r.numerator(), r.denominator())
    }
}

/// Exact total order over two `Rational` values using continued-fraction reduction without overflow.
#[must_use]
pub fn cmp_rational(a: Rational, b: Rational) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    let sign = a.numerator().signum().cmp(&b.numerator().signum());
    if sign != Ordering::Equal {
        return sign;
    }
    let (mut an, mut ad) = (a.numerator().unsigned_abs(), a.denominator());
    let (mut bn, mut bd) = (b.numerator().unsigned_abs(), b.denominator());
    let mut reverse = a.numerator() < 0;
    loop {
        let order = (an / ad).cmp(&(bn / bd));
        if order != Ordering::Equal {
            return if reverse { order.reverse() } else { order };
        }
        let (ar, br) = (an % ad, bn % bd);
        if ar == 0 || br == 0 {
            let order = ar.cmp(&br);
            return if reverse { order.reverse() } else { order };
        }
        (an, ad, bn, bd) = (ad, ar, bd, br);
        reverse = !reverse;
    }
}

#[cfg(test)]
mod format_parse_tests {
    use super::*;

    #[test]
    fn exact_decimal_and_rational_string_roundtrips() {
        let r = parse_exact_decimal_rational("-12.3400").unwrap();
        assert_eq!(format_terminating_decimal(r, 6).as_deref(), Some("-12.34"));
        assert_eq!(parse_rational_str("7/4").unwrap(), Rational::new(7, 4).unwrap());
        assert_eq!(format_terminating_decimal(Rational::new(1, 3).unwrap(), 6), None);
        assert_eq!(
            cmp_rational(Rational::new(-3, 4).unwrap(), Rational::new(-2, 3).unwrap()),
            std::cmp::Ordering::Less
        );
        assert_eq!(
            cmp_rational(Rational::new(2, 3).unwrap(), Rational::new(3, 4).unwrap()),
            std::cmp::Ordering::Less
        );
    }
}
