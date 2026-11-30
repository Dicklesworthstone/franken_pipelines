//! Canonical floating-point values and fixed-order checked reductions.
use crate::determinism::{ClassifiedOutput, OutputClass};
use std::fmt;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NumericError {
    NaN,
    NegativeZero,
    NonFinite,
    Overflow,
    Domain { function: &'static str },
    DuplicateCanonicalIndex,
}

impl fmt::Display for NumericError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NaN => f.write_str("NaN is not a canonical numeric value"),
            Self::NegativeZero => f.write_str("negative zero is not a canonical numeric value"),
            Self::NonFinite => f.write_str("a finite numeric value is required"),
            Self::Overflow => f.write_str("checked arithmetic overflow"),
            Self::Domain { function } => write!(f, "argument outside the domain of {function}"),
            Self::DuplicateCanonicalIndex => {
                f.write_str("reduction contains a duplicate canonical index")
            }
        }
    }
}
impl std::error::Error for NumericError {}

/// A finite IEEE-754 value with exactly one representation of zero.
///
/// Construction never rounds or flushes subnormals. Canonical encoders reject
/// negative zero rather than silently normalizing untrusted bytes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CanonicalF64(f64);

impl CanonicalF64 {
    pub fn new(value: f64) -> Result<Self, NumericError> {
        if value.is_nan() {
            Err(NumericError::NaN)
        } else if value.to_bits() == (-0.0_f64).to_bits() {
            Err(NumericError::NegativeZero)
        } else if !value.is_finite() {
            Err(NumericError::NonFinite)
        } else {
            Ok(Self(value))
        }
    }

    pub const fn get(self) -> f64 {
        self.0
    }

    pub const fn to_bits(self) -> u64 {
        self.0.to_bits()
    }

    pub const fn to_le_bytes(self) -> [u8; 8] {
        self.0.to_le_bytes()
    }

    pub fn from_le_bytes(bytes: [u8; 8]) -> Result<Self, NumericError> {
        Self::new(f64::from_le_bytes(bytes))
    }
}

impl Eq for CanonicalF64 {}
impl Ord for CanonicalF64 {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.0.total_cmp(&other.0)
    }
}
impl PartialOrd for CanonicalF64 {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}
impl ClassifiedOutput for CanonicalF64 {
    const OUTPUT_CLASS: OutputClass = OutputClass::BitwisePortable;
}

/// Every intermediate sum is checked, including in release builds.
pub fn checked_sum_i128(values: impl IntoIterator<Item = i128>) -> Result<i128, NumericError> {
    values.into_iter().try_fold(0_i128, |sum, value| {
        sum.checked_add(value).ok_or(NumericError::Overflow)
    })
}

/// Fixed balanced reduction tree over an already canonical index order.
///
/// The caller must not pre-sum thread chunks: doing so changes the reduction
/// tree. Use `canonical_sum` when inputs arrive out of order.
pub fn pairwise_sum(values: &[f64]) -> Result<f64, NumericError> {
    fn reduce(values: &[f64]) -> Result<f64, NumericError> {
        match values.len() {
            0 => Ok(0.0),
            1 => {
                let value = values[0];
                if !value.is_finite() {
                    Err(if value.is_nan() {
                        NumericError::NaN
                    } else {
                        NumericError::NonFinite
                    })
                } else {
                    Ok(if value == 0.0 { 0.0 } else { value })
                }
            }
            count => {
                let middle = count / 2;
                let sum = reduce(&values[..middle])? + reduce(&values[middle..])?;
                if sum.is_finite() {
                    Ok(if sum == 0.0 { 0.0 } else { sum })
                } else {
                    Err(NumericError::Overflow)
                }
            }
        }
    }
    reduce(values)
}

/// Sort by the unique canonical index before reducing, independent of arrival
/// order and worker count. Duplicate keys are rejected rather than tie-broken by
/// arrival order.
pub fn canonical_sum<K: Ord>(
    values: impl IntoIterator<Item = (K, f64)>,
) -> Result<f64, NumericError> {
    let mut values: Vec<_> = values.into_iter().collect();
    values.sort_by(|a, b| a.0.cmp(&b.0));
    if values.windows(2).any(|pair| pair[0].0 == pair[1].0) {
        return Err(NumericError::DuplicateCanonicalIndex);
    }
    pairwise_sum(
        &values
            .into_iter()
            .map(|(_, value)| value)
            .collect::<Vec<_>>(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canonical_float_rules() {
        assert_eq!(CanonicalF64::new(f64::NAN), Err(NumericError::NaN));
        assert_eq!(CanonicalF64::new(-0.0), Err(NumericError::NegativeZero));
        assert_eq!(
            CanonicalF64::new(f64::INFINITY),
            Err(NumericError::NonFinite)
        );
        assert_eq!(CanonicalF64::new(0.0).unwrap().to_bits(), 0);
        let minimum = f64::from_bits(1);
        assert_eq!(CanonicalF64::new(minimum).unwrap().to_bits(), 1);
        assert_eq!(
            CanonicalF64::from_le_bytes(minimum.to_le_bytes())
                .unwrap()
                .get(),
            minimum
        );
        assert!(CanonicalF64::from_le_bytes((-0.0_f64).to_le_bytes()).is_err());
    }

    #[test]
    fn exact_sum_checked() {
        assert_eq!(
            checked_sum_i128([i128::MAX, 1]),
            Err(NumericError::Overflow)
        );
        assert_eq!(
            checked_sum_i128([i128::MIN, -1]),
            Err(NumericError::Overflow)
        );
        assert_eq!(
            checked_sum_i128(std::iter::repeat_n(1, 1_000_000)),
            Ok(1_000_000)
        );
    }

    #[test]
    fn reduction_is_independent_of_arrival_and_workers() {
        let entries: Vec<_> = (0..1024_u32)
            .map(|i| {
                (
                    i,
                    match i % 4 {
                        0 => 1.0e16,
                        1 => 1.0,
                        2 => -1.0e16,
                        _ => 0.25,
                    },
                )
            })
            .collect();
        let expected = canonical_sum(entries.clone()).unwrap().to_bits();
        for workers in [1, 2, 8] {
            let mut received = std::thread::scope(|scope| {
                let jobs: Vec<_> = (0..workers)
                    .map(|worker| {
                        let entries = &entries;
                        scope.spawn(move || {
                            entries
                                .iter()
                                .skip(worker)
                                .step_by(workers)
                                .copied()
                                .collect::<Vec<_>>()
                        })
                    })
                    .collect();
                jobs.into_iter()
                    .rev()
                    .flat_map(|job| job.join().unwrap())
                    .collect::<Vec<_>>()
            });
            received.reverse();
            assert_eq!(canonical_sum(received).unwrap().to_bits(), expected);
        }
    }

    #[test]
    fn reduction_rejects_ambiguous_order_and_nonfinite_values() {
        assert_eq!(
            canonical_sum([(1, 1.0), (1, 2.0)]),
            Err(NumericError::DuplicateCanonicalIndex)
        );
        assert_eq!(pairwise_sum(&[1.0, f64::NAN]), Err(NumericError::NaN));
        assert_eq!(
            pairwise_sum(&[f64::MAX, f64::MAX]),
            Err(NumericError::Overflow)
        );
        assert_eq!(pairwise_sum(&[]), Ok(0.0));
    }
}
