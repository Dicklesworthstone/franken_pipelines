use crate::{PositiveWeight, ScoreError};
use fpline_core::{CanonicalF64, NumericError, pairwise_sum};

pub(crate) const MAX_POINTS: usize = 4096;

pub(crate) fn finite(value: f64) -> Result<f64, ScoreError> {
    if value.is_finite() { Ok(if value == 0.0 { 0.0 } else { value }) }
    else { Err(ScoreError::Arithmetic(NumericError::Overflow)) }
}

pub(crate) fn canonical(value: f64) -> Result<CanonicalF64, ScoreError> {
    Ok(CanonicalF64::new(finite(value)?)?)
}

pub(crate) fn nonnegative(value: f64) -> Result<CanonicalF64, ScoreError> {
    let value = finite(value)?;
    if value < 0.0 {
        return Err(ScoreError::Invalid("computed loss is negative outside log scoring"));
    }
    canonical(value)
}

/// A positive factor must remain effective after multiplication. This is used
/// for quantile weights and probability masses, never as an epsilon floor.
pub(crate) fn positive_product(a: f64, b: f64) -> Result<f64, ScoreError> {
    let value = finite(a * b)?;
    if a > 0.0 && b > 0.0 && value == 0.0 {
        return Err(ScoreError::IneffectiveWeight);
    }
    Ok(value)
}

/// Scale first so individually finite weights cannot overflow their denominator.
/// Every normalized positive weight is checked; no tail is silently discarded.
pub(crate) fn normalized_weights(weights: &[PositiveWeight]) -> Result<Vec<f64>, ScoreError> {
    if weights.is_empty() || weights.len() > MAX_POINTS {
        return Err(ScoreError::Invalid("weight count outside supported bounds"));
    }
    let maximum = weights.iter().map(|weight| weight.raw()).fold(0.0_f64, f64::max);
    let scaled: Vec<_> = weights.iter().map(|weight| weight.raw() / maximum).collect();
    if scaled.contains(&0.0) { return Err(ScoreError::IneffectiveWeight); }
    let denominator = pairwise_sum(&scaled)?;
    let normalized: Vec<_> = scaled.iter().map(|weight| weight / denominator).collect();
    if normalized.iter().any(|weight| !weight.is_finite() || *weight <= 0.0) {
        return Err(ScoreError::IneffectiveWeight);
    }
    Ok(normalized)
}

/// A fixed balanced tree over canonical support order. Prefix and suffix
/// queries preserve the same split positions and never obtain a tail as 1-CDF.
/// Construction is O(n); each query visits O(log n) nodes.
pub(crate) struct MassTree { sums: Vec<f64>, count: usize }

impl MassTree {
    pub(crate) fn new(masses: &[f64]) -> Result<Self, ScoreError> {
        if masses.is_empty() || masses.len() > MAX_POINTS {
            return Err(ScoreError::Invalid("mass count outside supported bounds"));
        }
        let mut tree = Self { sums: vec![0.0; 4 * masses.len()], count: masses.len() };
        tree.build(1, masses)?;
        Ok(tree)
    }

    fn build(&mut self, node: usize, masses: &[f64]) -> Result<f64, ScoreError> {
        let sum = if masses.len() == 1 { finite(masses[0])? } else {
            let middle = masses.len() / 2;
            let left = self.build(node * 2, &masses[..middle])?;
            let right = self.build(node * 2 + 1, &masses[middle..])?;
            finite(left + right)?
        };
        self.sums[node] = sum;
        Ok(sum)
    }

    fn query(
        &self, node: usize, left: usize, right: usize, from: usize, to: usize,
    ) -> Result<f64, ScoreError> {
        if to <= left || right <= from { return Ok(0.0); }
        if from <= left && right <= to { return Ok(self.sums[node]); }
        let middle = left + (right - left) / 2;
        finite(
            self.query(node * 2, left, middle, from, to)?
                + self.query(node * 2 + 1, middle, right, from, to)?,
        )
    }

    pub(crate) fn prefix(&self, end: usize) -> Result<f64, ScoreError> {
        if end > self.count { return Err(ScoreError::Invalid("mass range outside support")); }
        self.query(1, 0, self.count, 0, end)
    }

    pub(crate) fn suffix(&self, start: usize) -> Result<f64, ScoreError> {
        if start > self.count { return Err(ScoreError::Invalid("mass range outside support")); }
        self.query(1, 0, self.count, start, self.count)
    }
}
