//! Schedule-independent reductions (PO-NUM-2) and checked `i128` arithmetic (§43.4).
//!
//! - `f64` reductions use fixed-order binary pairwise summation over canonical index order
//!   (e.g., `(route, measure)`), guaranteeing bit-identical results across 1, 2, and 8
//!   worker threads and across arbitrary arrival permutations.
//! - Exact integer sums (`Money`, `ExactQty`) use checked `i128` addition returning a typed
//!   [`ArithmeticError::I128Overflow`] instead of wrapping.

use core::fmt;

use crate::class::{ClassifiedOutput, FieldClass, OutputClass, OutputSchema};

/// Typed error returned by `f64` reductions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReduceError {
    /// An input element or intermediate sum was IEEE-754 NaN (forbidden by §43.4).
    NanEncountered { index: usize },
    /// A scoped worker thread panicked during parallel reduction.
    WorkerPanicked,
}

impl fmt::Display for ReduceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NanEncountered { index } => {
                write!(f, "reduction rejected IEEE-754 NaN at position {index} (§43.4)")
            }
            Self::WorkerPanicked => f.write_str("parallel reduction worker thread panicked"),
        }
    }
}

impl std::error::Error for ReduceError {}

/// Typed error returned by checked `i128` exact arithmetic (§43.4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArithmeticError {
    /// Signed 128-bit integer addition, subtraction, or multiplication overflowed.
    I128Overflow {
        op: &'static str,
        lhs: i128,
        rhs: i128,
    },
}

impl fmt::Display for ArithmeticError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::I128Overflow { op, lhs, rhs } => {
                write!(f, "checked i128 {op} overflow ({lhs}, {rhs})")
            }
        }
    }
}

impl std::error::Error for ArithmeticError {}

/// Canonical `(route, measure)` reduction key for pipeline network quantities (§43.4).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CanonicalOrderKey {
    /// Canonical route or segment identifier.
    pub route: String,
    /// Monotonic measure position in canonical integer units (e.g., millimeters or scaled stationing).
    pub measure: i64,
}

impl ClassifiedOutput for CanonicalOrderKey {
    fn output_schema() -> OutputSchema {
        OutputSchema {
            type_name: "fpline_core::reduce::CanonicalOrderKey",
            authoritative: true,
            fields: vec![
                FieldClass::classified("route", OutputClass::Exact),
                FieldClass::classified("measure", OutputClass::Exact),
            ],
        }
    }
}

/// Result of a pairwise `f64` reduction (`BitwisePortable`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PairwiseSum {
    /// Reduced sum in canonical binary pairwise order.
    pub total: f64,
    /// Number of input terms summed.
    pub count: usize,
}

impl ClassifiedOutput for PairwiseSum {
    fn output_schema() -> OutputSchema {
        OutputSchema {
            type_name: "fpline_core::reduce::PairwiseSum",
            authoritative: true,
            fields: vec![
                FieldClass::classified("total", OutputClass::BitwisePortable),
                FieldClass::classified("count", OutputClass::Exact),
            ],
        }
    }
}

fn pairwise_slice(xs: &[f64], base_index: usize) -> Result<f64, ReduceError> {
    match xs.len() {
        0 => Ok(0.0),
        1 => {
            let v = xs[0];
            if v.is_nan() {
                Err(ReduceError::NanEncountered { index: base_index })
            } else {
                Ok(v)
            }
        }
        n => {
            let mid = n / 2;
            let l = pairwise_slice(&xs[..mid], base_index)?;
            let r = pairwise_slice(&xs[mid..], base_index + mid)?;
            let sum = l + r;
            if sum.is_nan() {
                Err(ReduceError::NanEncountered { index: base_index })
            } else {
                Ok(sum)
            }
        }
    }
}

fn pairwise_slice_parallel(
    xs: &[f64],
    base_index: usize,
    workers: usize,
) -> Result<f64, ReduceError> {
    if workers <= 1 || xs.len() <= 2 {
        return pairwise_slice(xs, base_index);
    }
    let mid = xs.len() / 2;
    let left_workers = workers / 2;
    let right_workers = workers - left_workers;
    let (left, right) = xs.split_at(mid);
    std::thread::scope(|scope| {
        let left_handle = scope.spawn(move || pairwise_slice_parallel(left, base_index, left_workers));
        let right_res = pairwise_slice_parallel(right, base_index + mid, right_workers);
        let left_res = left_handle
            .join()
            .map_err(|_| ReduceError::WorkerPanicked)?;
        let sum = left_res? + right_res?;
        if sum.is_nan() {
            Err(ReduceError::NanEncountered { index: base_index })
        } else {
            Ok(sum)
        }
    })
}

/// Fixed-order binary pairwise `f64` summation over an already-ordered slice (PO-NUM-2).
pub fn pairwise_sum_f64(values: &[f64]) -> Result<f64, ReduceError> {
    pairwise_slice(values, 0)
}

/// Sorts `(key, value)` pairs by ascending canonical key `K` and computes the fixed-order
/// binary pairwise sum, independent of arrival order (PO-NUM-2).
pub fn pairwise_sum_indexed<K: Ord>(items: &[(K, f64)]) -> Result<f64, ReduceError> {
    let mut order: Vec<usize> = (0..items.len()).collect();
    order.sort_by(|&a, &b| items[a].0.cmp(&items[b].0));
    let ordered: Vec<f64> = order.into_iter().map(|i| items[i].1).collect();
    pairwise_slice(&ordered, 0)
}

/// Schedule-independent parallel pairwise `f64` reduction over `(key, value)` pairs.
///
/// Sorts into ascending canonical `K` order and executes the **exact same binary split tree**
/// across `worker_threads` scoped threads (`workers.max(1)`), guaranteeing bit-identical
/// output across 1, 2, 8, or any positive worker count and shuffled arrival orders (PO-NUM-2).
pub fn pairwise_sum_parallel<K: Ord>(
    items: &[(K, f64)],
    worker_threads: usize,
) -> Result<f64, ReduceError> {
    let mut order: Vec<usize> = (0..items.len()).collect();
    order.sort_by(|&a, &b| items[a].0.cmp(&items[b].0));
    let ordered: Vec<f64> = order.into_iter().map(|i| items[i].1).collect();
    pairwise_slice_parallel(&ordered, 0, worker_threads.max(1))
}

/// Checked `i128` addition returning [`ArithmeticError::I128Overflow`] on overflow.
#[inline]
pub const fn checked_add_i128(lhs: i128, rhs: i128) -> Result<i128, ArithmeticError> {
    match lhs.checked_add(rhs) {
        Some(v) => Ok(v),
        None => Err(ArithmeticError::I128Overflow { op: "add", lhs, rhs }),
    }
}

/// Checked `i128` subtraction returning [`ArithmeticError::I128Overflow`] on overflow.
#[inline]
pub const fn checked_sub_i128(lhs: i128, rhs: i128) -> Result<i128, ArithmeticError> {
    match lhs.checked_sub(rhs) {
        Some(v) => Ok(v),
        None => Err(ArithmeticError::I128Overflow { op: "sub", lhs, rhs }),
    }
}

/// Checked `i128` multiplication returning [`ArithmeticError::I128Overflow`] on overflow.
#[inline]
pub const fn checked_mul_i128(lhs: i128, rhs: i128) -> Result<i128, ArithmeticError> {
    match lhs.checked_mul(rhs) {
        Some(v) => Ok(v),
        None => Err(ArithmeticError::I128Overflow { op: "mul", lhs, rhs }),
    }
}

/// Exact checked `i128` sum over any iterator (§43.4). Overflow is a typed error, never a wrap.
pub fn checked_sum_i128<I: IntoIterator<Item = i128>>(values: I) -> Result<i128, ArithmeticError> {
    let mut acc: i128 = 0;
    for v in values {
        acc = checked_add_i128(acc, v)?;
    }
    Ok(acc)
}
