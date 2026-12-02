//! Private unsigned workspace for exact rational comparisons, not a general
//! arbitrary-precision API. Callers multiply at most three u128 magnitudes and
//! a quantile coefficient of at most ten, then add two products: thirteen
//! significant 32-bit limbs plus a carry slot. No cohort-wide fraction is built.
use fpline_units::Rational;
use std::cmp::Ordering;

#[derive(Clone, Debug, Eq, PartialEq)]
struct Magnitude(Vec<u32>);
impl Magnitude {
    fn from(value: u128) -> Self {
        let mut out = Self(vec![
            value as u32,
            (value >> 32) as u32,
            (value >> 64) as u32,
            (value >> 96) as u32,
        ]);
        out.normalize();
        out
    }
    fn normalize(&mut self) {
        while self.0.last() == Some(&0) {
            self.0.pop();
        }
    }
    fn product(factors: &[u128]) -> Self {
        factors.iter().fold(Self::from(1), |product, factor| {
            product.mul(&Self::from(*factor))
        })
    }
    fn mul(&self, other: &Self) -> Self {
        let mut out = vec![0_u32; self.0.len() + other.0.len()];
        for (i, left) in self.0.iter().enumerate() {
            let mut carry = 0_u64;
            for (j, right) in other.0.iter().enumerate() {
                let total = u64::from(*left) * u64::from(*right) + u64::from(out[i + j]) + carry;
                out[i + j] = total as u32;
                carry = total >> 32;
            }
            if !other.0.is_empty() {
                out[i + other.0.len()] = carry as u32;
            }
        }
        let mut result = Self(out);
        result.normalize();
        result
    }
    fn add(&self, other: &Self) -> Self {
        let mut out = Vec::with_capacity(self.0.len().max(other.0.len()) + 1);
        let mut carry = 0_u64;
        for i in 0..self.0.len().max(other.0.len()) {
            let total = u64::from(*self.0.get(i).unwrap_or(&0))
                + u64::from(*other.0.get(i).unwrap_or(&0))
                + carry;
            out.push(total as u32);
            carry = total >> 32;
        }
        if carry != 0 {
            out.push(carry as u32);
        }
        Self(out)
    }
    // Callers compare magnitudes before subtracting.
    fn sub(&self, other: &Self) -> Self {
        let mut out = Vec::with_capacity(self.0.len());
        let mut borrow = 0_u64;
        for (i, value) in self.0.iter().enumerate() {
            let left = u64::from(*value);
            let right = u64::from(*other.0.get(i).unwrap_or(&0)) + borrow;
            if left >= right {
                out.push((left - right) as u32);
                borrow = 0;
            } else {
                out.push(((1_u64 << 32) + left - right) as u32);
                borrow = 1;
            }
        }
        let mut result = Self(out);
        result.normalize();
        result
    }
}
impl Ord for Magnitude {
    fn cmp(&self, other: &Self) -> Ordering {
        self.0
            .len()
            .cmp(&other.0.len())
            .then_with(|| self.0.iter().rev().cmp(other.0.iter().rev()))
    }
}
impl PartialOrd for Magnitude {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
struct Signed {
    negative: bool,
    magnitude: Magnitude,
}
impl Signed {
    fn product(value: i128, factors: &[u128]) -> Self {
        let mut all = Vec::with_capacity(factors.len() + 1);
        all.push(value.unsigned_abs());
        all.extend_from_slice(factors);
        let magnitude = Magnitude::product(&all);
        Self {
            negative: value < 0 && !magnitude.0.is_empty(),
            magnitude,
        }
    }
    fn add(self, other: Self) -> Self {
        if self.negative == other.negative {
            Self {
                negative: self.negative,
                magnitude: self.magnitude.add(&other.magnitude),
            }
        } else {
            let (negative, magnitude) = if self.magnitude >= other.magnitude {
                (self.negative, self.magnitude.sub(&other.magnitude))
            } else {
                (other.negative, other.magnitude.sub(&self.magnitude))
            };
            Self {
                negative: negative && !magnitude.0.is_empty(),
                magnitude,
            }
        }
    }
    fn compare(&self, other: &Self) -> Ordering {
        match (self.negative, other.negative) {
            (true, false) => Ordering::Less,
            (false, true) => Ordering::Greater,
            (false, false) => self.magnitude.cmp(&other.magnitude),
            (true, true) => other.magnitude.cmp(&self.magnitude),
        }
    }
}
pub(crate) fn compare_rational(left: Rational, right: Rational) -> Ordering {
    Signed::product(left.numerator(), &[right.denominator()])
        .compare(&Signed::product(right.numerator(), &[left.denominator()]))
}
pub(super) fn compare_interpolation(
    lower: Rational,
    upper: Rational,
    fraction: Rational,
    value: Rational,
) -> Ordering {
    let d = fraction.denominator();
    let n = fraction.numerator() as u128;
    // Compare [(d-n)*L+n*U]/d to X with common denominator d*Ld*Ud*Xd.
    let left = Signed::product(
        lower.numerator(),
        &[d - n, upper.denominator(), value.denominator()],
    )
    .add(Signed::product(
        upper.numerator(),
        &[n, lower.denominator(), value.denominator()],
    ));
    let right = Signed::product(
        value.numerator(),
        &[d, lower.denominator(), upper.denominator()],
    );
    left.compare(&right)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn signed_cross_products_cover_full_rational_width() {
        let a = Rational::new(i128::MIN, u128::MAX).unwrap();
        let b = Rational::new(-1, 2).unwrap();
        assert_eq!(compare_rational(a, b), Ordering::Less);
        assert_eq!(compare_rational(b, a), Ordering::Greater);
        assert_eq!(compare_rational(a, a), Ordering::Equal);
        assert_eq!(
            compare_interpolation(a, b, Rational::new(1, 10).unwrap(), a),
            Ordering::Greater
        );
        assert_eq!(
            compare_interpolation(a, b, Rational::new(1, 10).unwrap(), b),
            Ordering::Less
        );
    }
    #[test]
    fn exact_negative_to_positive_interpolation_cancels() {
        let lower = Rational::new(-37, 101).unwrap();
        let upper = Rational::new(37, 101).unwrap();
        let half = Rational::new(1, 2).unwrap();
        assert_eq!(
            compare_interpolation(lower, upper, half, Rational::ZERO),
            Ordering::Equal
        );
        assert_eq!(
            compare_interpolation(lower, upper, half, Rational::new(1, u128::MAX).unwrap()),
            Ordering::Less
        );
    }
    #[test]
    fn magnitude_products_and_borrows_retain_high_limbs() {
        let large = Magnitude::from(u128::MAX);
        let squared = large.mul(&large);
        assert_eq!(
            squared.0,
            vec![1, 0, 0, 0, u32::MAX - 1, u32::MAX, u32::MAX, u32::MAX]
        );
        assert_eq!(squared.add(&large).sub(&large), squared);
        assert_eq!(squared.sub(&squared), Magnitude::from(0));
    }
}
