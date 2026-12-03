use super::MixtureComponent;
use crate::{
    LossValue, ScoreError, TargetValue,
    numeric::{finite, positive_product},
};
use fpline_core::{det, pairwise_sum};
use std::f64::consts::{FRAC_1_SQRT_2, TAU};

pub(super) fn diagonal(
    component: &MixtureComponent, outcome: &TargetValue,
) -> Result<f64, ScoreError> {
    match component {
        MixtureComponent::Atom(atom) => Ok(finite(atom.raw() - outcome.raw())?.abs()),
        MixtureComponent::Gaussian(law) => {
            match law.crps(outcome)?.loss() {
                LossValue::Finite(loss) => Ok(loss.get()),
                LossValue::PositiveInfinity => Err(ScoreError::Invalid("CRPS cannot be an infinite log loss")),
            }
        }
    }
}

/// Integral (Fi-Hy)(Fj-Hy): its integrand is nonnegative on either side of y.
/// The exact formula is half the sum of the two observation absolute moments
/// minus half their cross absolute moment.
pub(super) fn cross(
    left: &MixtureComponent, right: &MixtureComponent, outcome: &TargetValue,
) -> Result<f64, ScoreError> {
    match (left, right) {
        (MixtureComponent::Atom(a), MixtureComponent::Atom(b)) => {
            return geometry(
                finite(a.raw() - outcome.raw())?, finite(b.raw() - outcome.raw())?,
            );
        }
        (MixtureComponent::Atom(atom), _) | (_, MixtureComponent::Atom(atom))
            if atom == outcome => return Ok(0.0),
        (MixtureComponent::Gaussian(a), MixtureComponent::Gaussian(b)) if a == b => {
            return diagonal(left, outcome);
        }
        (MixtureComponent::Gaussian(a), MixtureComponent::Gaussian(b))
            if a.mean() == outcome && b.mean() == outcome =>
        {
            // (s+t-hypot(s,t))/sqrt(2pi), rationalized before rounding.
            // Even s/t beyond the normal range does not erase the smaller scale.
            let s = a.standard_deviation().raw();
            let t = b.standard_deviation().raw();
            let small = s.min(t);
            let large = s.max(t);
            let ratio = small / large;
            let factor = 1.0 - ratio / ((1.0 + ratio * ratio).sqrt() + 1.0);
            return positive_product(positive_product(small, 1.0 / TAU.sqrt())?, factor);
        }
        _ => {}
    }
    let (left_mean, left_scale) = parameters(left);
    let (right_mean, right_scale) = parameters(right);
    let left_deviation = finite(left_mean - outcome.raw())?;
    let right_deviation = finite(right_mean - outcome.raw())?;
    let baseline = geometry(left_deviation, right_deviation)?;
    let left_tail = tail(left_deviation.abs(), left_scale)?;
    let right_tail = tail(right_deviation.abs(), right_scale)?;
    let pair_scale = hypot(left_scale, right_scale)?;
    let pair_tail = tail(finite(left_mean - right_mean)?.abs(), pair_scale)?;

    // A(d,s)=|d|+2T(|d|,s), T(a,s)=s*phi(a/s)-a*Phi(-a/s).
    // Cancel the large geometric distances algebraically, not in binary64.
    // Subtract the largest tail from its matching cross tail before adding the
    // small tail, so a small retained term is not first rounded out of a sum.
    let small = left_tail.min(right_tail);
    let large = left_tail.max(right_tail);
    let adjustment = finite(large - pair_tail)?;
    let kernel = finite(finite(baseline + small)? + adjustment)?;
    let magnitude = baseline.max(large).max(pair_tail);

    // This conservative arithmetic support guard is not a certified error bound
    // or a scoring tolerance. No tiny/negative cross kernel is clamped to zero.
    // Exact zero cases were handled above; every remaining kernel is positive.
    if kernel <= 0.0 || kernel <= (magnitude * f64::EPSILON) * 32.0 {
        return Err(ScoreError::Invalid("positive mixture cross moment is unresolved by binary64 subtraction"));
    }
    Ok(kernel)
}

fn parameters(component: &MixtureComponent) -> (f64, f64) {
    match component {
        MixtureComponent::Atom(value) => (value.raw(), 0.0),
        MixtureComponent::Gaussian(law) => (law.mean().raw(), law.standard_deviation().raw()),
    }
}

/// For atoms on the same side of y, the overlap is their shorter distance to y.
/// On opposite sides their signed CDF errors have disjoint support.
fn geometry(left: f64, right: f64) -> Result<f64, ScoreError> {
    if (left > 0.0 && right > 0.0) || (left < 0.0 && right < 0.0) {
        finite(left.abs().min(right.abs()))
    } else { Ok(0.0) }
}

fn hypot(left: f64, right: f64) -> Result<f64, ScoreError> {
    let large = left.max(right);
    if large == 0.0 { return Ok(0.0); }
    let ratio = left.min(right) / large;
    finite(large * (1.0 + ratio * ratio).sqrt())
}

/// Gaussian positive-part tail T. erfc avoids subtracting a rounded CDF from
/// one. Refuse when a positive tail cannot be evaluated; in particular, a
/// zero intermediate is not treated as an actual atom or a zero probability.
fn tail(distance: f64, sigma: f64) -> Result<f64, ScoreError> {
    if sigma == 0.0 { return Ok(0.0); }
    let z = finite(distance / sigma)?;
    let half_square = finite((z * 0.5) * z)?;
    let pdf = det::exp(-half_square)? / TAU.sqrt();
    let survival = det::erfc(z * FRAC_1_SQRT_2)? * 0.5;
    if pdf == 0.0 || survival == 0.0 {
        return Err(ScoreError::Invalid("positive Gaussian cross tail is below the supported arithmetic range"));
    }
    let residual = finite(pdf - finite(z * survival)?)?;
    if residual <= 0.0 {
        return Err(ScoreError::Invalid("positive Gaussian tail moment was lost in subtraction"));
    }
    positive_product(sigma, residual)
}

pub(super) fn weighted_kernel(
    kernel: f64, left_mass: f64, right_mass: f64, cross_term: bool,
) -> Result<f64, ScoreError> {
    if kernel == 0.0 { return Ok(0.0); }
    // Weight the dimensional kernel first. Squaring a tiny mass first would
    // refuse even when a large scale makes the final positive term representable.
    let weighted = positive_product(positive_product(kernel, left_mass)?, right_mass)?;
    if cross_term { finite(2.0 * weighted) } else { Ok(weighted) }
}

pub(super) fn log_mass(mass: f64, other_mass: f64) -> Result<f64, ScoreError> {
    if mass > 0.5 { Ok(det::ln_1p(-other_mass)?) } else { Ok(det::ln(mass)?) }
}

/// Fixed-order log-sum-exp. Remove one maximum before summing, then use log1p
/// so a small positive relative contribution is not rounded away as 1+epsilon.
pub(super) fn log_sum(logs: &[f64]) -> Result<f64, ScoreError> {
    let Some(first) = logs.first() else {
        return Err(ScoreError::Invalid("log-sum-exp needs a positive density"));
    };
    let mut maximum = *first;
    let mut maximum_index = 0;
    for (index, value) in logs.iter().enumerate().skip(1) {
        if *value > maximum { maximum = *value; maximum_index = index; }
    }
    let mut relative = Vec::with_capacity(logs.len() - 1);
    for (index, value) in logs.iter().enumerate() {
        if index != maximum_index {
            let contribution = det::exp(finite(*value - maximum)?)?;
            if contribution == 0.0 {
                return Err(ScoreError::IneffectiveWeight);
            }
            relative.push(contribution);
        }
    }
    finite(maximum + det::ln_1p(pairwise_sum(&relative)?)?)
}
