//! Integer settlement arithmetic. No source selection or authority is performed
//! here. The public allocation entry point validates those bindings first.
use super::{AllocationError, RemainderRule};
use fpline_units::{Rational, RoundingMode};
use std::cmp::Ordering;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ShareWitness {
    pub weight: Rational,
    pub exact_quanta: Rational,
    pub truncated_quanta: i128,
    pub rounding_delta_quanta: i128,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct Split {
    pub counts: Vec<i128>,
    pub shares: Vec<ShareWitness>,
    pub residue_account: Option<usize>,
    pub residue_quanta: i128,
}

pub(super) fn sum(values: impl IntoIterator<Item = i128>) -> Result<i128, AllocationError> {
    values.into_iter().try_fold(0i128, |a, b| a.checked_add(b).ok_or(AllocationError::ArithmeticOverflow))
}

/// Compare nonnegative fractions without a cross product that can overflow.
/// Successive integer quotients reverse the ordering at each reciprocal.
fn fraction_cmp(mut an: u128, mut ad: u128, mut bn: u128, mut bd: u128) -> Ordering {
    let mut reverse = false;
    loop {
        let ord = (an / ad).cmp(&(bn / bd));
        if ord != Ordering::Equal { return if reverse { ord.reverse() } else { ord }; }
        an %= ad; bn %= bd;
        if an == 0 || bn == 0 {
            let ord = an.cmp(&bn);
            return if reverse { ord.reverse() } else { ord };
        }
        (an, ad) = (ad, an); (bn, bd) = (bd, bn);
        reverse = !reverse;
    }
}

pub(super) fn proportional(
    measured: i128, weights: &[Rational], rule: &RemainderRule,
    residual: Option<usize>, zero_weight_residual: Option<usize>,
) -> Result<Split, AllocationError> {
    if weights.is_empty() || weights.iter().any(|w| w.numerator() < 0) {
        return Err(AllocationError::AllocationIncomplete("nonnegative party weights required"));
    }
    let denominator = weights.iter().try_fold(Rational::ZERO, |a, b| a.checked_add(*b))
        .map_err(|_| AllocationError::ArithmeticOverflow)?;
    let mut result = Split { counts: vec![0; weights.len()], shares: Vec::with_capacity(weights.len()),
        residue_account: None, residue_quanta: 0 };
    if denominator == Rational::ZERO {
        result.shares = weights.iter().map(|weight| ShareWitness { weight: *weight,
            exact_quanta: Rational::ZERO, truncated_quanta: 0, rounding_delta_quanta: 0 }).collect();
        if measured != 0 {
            let account = zero_weight_residual.ok_or(AllocationError::AllocationIncomplete("zero sharing denominator"))?;
            let count = result.counts.get_mut(account).ok_or(AllocationError::MethodNotInPda)?;
            *count = measured;
            result.shares[account].rounding_delta_quanta = measured;
            result.residue_account = Some(account); result.residue_quanta = measured;
        }
        return Ok(result);
    }
    let mut remainders = Vec::with_capacity(weights.len());
    for (index, weight) in weights.iter().enumerate() {
        let share = weight.checked_div(denominator)
            .and_then(|w| w.checked_mul(Rational::from_integer(measured)))
            .map_err(|_| AllocationError::ArithmeticOverflow)?;
        let rounded = share.round(RoundingMode::TowardZero).map_err(|_| AllocationError::ArithmeticOverflow)?;
        result.counts[index] = rounded.value;
        remainders.push((index, rounded.remainder, rounded.denominator));
        result.shares.push(ShareWitness { weight: *weight, exact_quanta: share,
            truncated_quanta: rounded.value, rounding_delta_quanta: 0 });
    }
    let difference = measured.checked_sub(sum(result.counts.iter().copied())?)
        .ok_or(AllocationError::ArithmeticOverflow)?;
    match rule {
        RemainderRule::LargestRemainder => {
            // PDA order is the secondary key, independent of caller input order.
            remainders.sort_by(|a, b| fraction_cmp(b.1, b.2, a.1, a.2).then_with(|| a.0.cmp(&b.0)));
            let count = usize::try_from(difference.unsigned_abs()).map_err(|_| AllocationError::ArithmeticOverflow)?;
            if count > remainders.len() { return Err(AllocationError::TitleUnbalanced); }
            let step = difference.signum();
            for &(index, remainder, _) in remainders.iter().take(count) {
                if remainder == 0 { return Err(AllocationError::TitleUnbalanced); }
                result.counts[index] = result.counts[index].checked_add(step).ok_or(AllocationError::ArithmeticOverflow)?;
                result.shares[index].rounding_delta_quanta = step;
            }
        }
        RemainderRule::ResidualAccount(_) => {
            let account = residual.ok_or(AllocationError::MethodNotInPda)?;
            let count = result.counts.get_mut(account).ok_or(AllocationError::MethodNotInPda)?;
            *count = count.checked_add(difference).ok_or(AllocationError::ArithmeticOverflow)?;
            result.shares[account].rounding_delta_quanta = difference;
            result.residue_account = Some(account); result.residue_quanta = difference;
        }
    }
    if sum(result.counts.iter().copied())? != measured { return Err(AllocationError::TitleUnbalanced); }
    Ok(result)
}

pub(super) fn residual(measured: i128, scheduled: &[i128], account: usize) -> Result<Split, AllocationError> {
    if account >= scheduled.len() { return Err(AllocationError::MethodNotInPda); }
    let mut counts = scheduled.to_vec();
    let other_total = sum(counts.iter().enumerate().filter(|(i, _)| *i != account).map(|(_, q)| *q))?;
    counts[account] = measured.checked_sub(other_total).ok_or(AllocationError::ArithmeticOverflow)?;
    let residue_quanta = counts[account].checked_sub(scheduled[account]).ok_or(AllocationError::ArithmeticOverflow)?;
    Ok(Split { counts, shares: vec![], residue_account: Some(account), residue_quanta })
}

/// Earlier parties receive up to their nonnegative confirmed scheduled capacity
/// in the PDA's priority order. The last party owns every remaining quantum,
/// including excess supply or a negative total; no unowned balance line exists.
pub(super) fn ranked(measured: i128, scheduled: &[i128]) -> Result<Split, AllocationError> {
    let last = scheduled.len().checked_sub(1).ok_or(AllocationError::MethodNotInPda)?;
    let mut remaining = measured;
    let mut counts = vec![0; scheduled.len()];
    for (index, capacity) in scheduled.iter().enumerate().take(last) {
        if *capacity < 0 { return Err(AllocationError::AllocationIncomplete("negative ranked capacity")); }
        counts[index] = remaining.max(0).min(*capacity);
        remaining = remaining.checked_sub(counts[index]).ok_or(AllocationError::ArithmeticOverflow)?;
    }
    counts[last] = remaining;
    let residue_quanta = remaining.checked_sub(scheduled[last]).ok_or(AllocationError::ArithmeticOverflow)?;
    Ok(Split { counts, shares: vec![], residue_account: Some(last), residue_quanta })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remainder_comparison_does_not_multiply_large_denominators() {
        assert_eq!(fraction_cmp(u128::MAX - 1, u128::MAX, u128::MAX - 2, u128::MAX - 1), Ordering::Greater);
        assert_eq!(fraction_cmp(1, 3, 2, 6), Ordering::Equal);
        assert_eq!(fraction_cmp(0, 1, 1, u128::MAX), Ordering::Less);
    }

    #[test]
    fn one_million_seeded_splits_close_with_independent_integer_oracle() {
        // Authored KA-SUB-13 denominator. This is a synthetic invariant test,
        // not an independent production qualification or a claim it was run.
        let mut seed = 0xd1b5_4a32_d192_ed03u64;
        for sample in 0..1_000_000u64 {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            let a = i128::from((seed >> 32) % 10_000);
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            let b = i128::from((seed >> 32) % 10_000);
            let measurement = i128::from(sample % 20_001) - 10_000;
            let values = [Rational::from_integer(a), Rational::from_integer(b)];
            let actual = proportional(measurement, &values, &RemainderRule::LargestRemainder, None, Some(1)).unwrap();
            assert_eq!(actual.counts.iter().sum::<i128>(), measurement, "sample {sample}");
            let expected = if a + b == 0 { vec![0, measurement] } else {
                let abs = measurement.abs(); let denominator = a + b;
                let mut first = abs * a / denominator;
                let mut second = abs * b / denominator;
                if first + second != abs {
                    if abs * a % denominator >= abs * b % denominator { first += 1; } else { second += 1; }
                }
                vec![first * measurement.signum(), second * measurement.signum()]
            };
            assert_eq!(actual.counts, expected, "sample {sample}");
        }
    }
}
