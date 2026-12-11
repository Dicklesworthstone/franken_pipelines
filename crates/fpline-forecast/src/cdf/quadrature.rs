//! Outward enclosures for the published cubic-CDF quadrature. All interval
//! arithmetic below has nonnegative operands. Signed target coordinates enter
//! only through ordered subtraction to obtain a nonnegative width.
use super::{CUBIC_CRPS_DENOMINATOR, CUBIC_CRPS_WEIGHTS, PiecewiseCubicCdf};
use crate::{ScoreError, numeric::finite};

#[derive(Clone, Copy)]
pub(super) struct Bounds {
    pub(super) lower: f64,
    pub(super) upper: f64,
}

impl Bounds {
    const ZERO: Self = Self::point(0.0);
    const ONE: Self = Self::point(1.0);

    const fn point(value: f64) -> Self { Self { lower: value, upper: value } }

    // Binary64 basic operations round to nearest. Enlarge by one adjacent
    // representable value on either side, including at subnormal magnitudes.
    fn outward(lower: f64, upper: f64) -> Result<Self, ScoreError> {
        let lower = finite(lower)?.next_down().max(0.0);
        let upper = finite(finite(upper)?.next_up())?;
        Ok(Self { lower, upper })
    }

    fn width(left: f64, right: f64) -> Result<Self, ScoreError> {
        if left == right { return Ok(Self::ZERO); }
        Self::outward(right - left, right - left)
    }

    fn plus(self, other: Self) -> Result<Self, ScoreError> {
        if self.upper == 0.0 { return Ok(other); }
        if other.upper == 0.0 { return Ok(self); }
        Self::outward(self.lower + other.lower, self.upper + other.upper)
    }

    fn times(self, other: Self) -> Result<Self, ScoreError> {
        if self.upper == 0.0 || other.upper == 0.0 { return Ok(Self::ZERO); }
        Self::outward(self.lower * other.lower, self.upper * other.upper)
    }

    fn divided_by(self, other: Self) -> Result<Self, ScoreError> {
        if other.lower <= 0.0 { return Err(ScoreError::Invalid("cannot certify panel denominator")); }
        Self::outward(self.lower / other.upper, self.upper / other.lower)
    }

    // Used only when the real quantity is independently known to be in [0,1].
    fn probability(self) -> Self {
        Self { lower: self.lower.min(1.0), upper: self.upper.min(1.0) }
    }

    fn complement(self) -> Result<Self, ScoreError> {
        if self.upper == 0.0 { return Ok(Self::ONE); }
        if self.lower == 1.0 { return Ok(Self::ZERO); }
        Ok(Self::outward(1.0 - self.upper, 1.0 - self.lower)?.probability())
    }
}

// Convex combinations keep even very small CDF or survival probabilities
// visible. Complement the control ordinates before evaluating the survival
// polynomial to avoid subtracting a nearly-one evaluated CDF from one.
fn interpolate(a: Bounds, b: Bounds, t: Bounds) -> Result<Bounds, ScoreError> {
    if t.upper == 0.0 { return Ok(a); }
    if t.lower == 1.0 { return Ok(b); }
    Ok(a.times(t.complement()?)?.plus(b.times(t)?)?.probability())
}

fn cubic(mut controls: [Bounds; 4], t: Bounds) -> Result<Bounds, ScoreError> {
    // de Casteljau recurrence for a cubic in Bernstein form.
    for count in (1..4).rev() {
        for i in 0..count {
            controls[i] = interpolate(controls[i], controls[i + 1], t)?;
        }
    }
    Ok(controls[0])
}

// Repeated fixed midpoint splits preserve the canonical order of panels.
fn sum(values: &[Bounds]) -> Result<Bounds, ScoreError> {
    match values {
        [] => Ok(Bounds::ZERO),
        [single] => Ok(*single),
        _ => {
            let (left, right) = values.split_at(values.len() / 2);
            sum(left)?.plus(sum(right)?)
        }
    }
}

fn panel(
    mut controls: [Bounds; 4], from: Bounds, to: Bounds, width: Bounds,
    survival: bool,
) -> Result<Bounds, ScoreError> {
    if survival {
        for p in &mut controls { *p = p.complement()?; }
    }
    let mut terms = [Bounds::ZERO; 7];
    for (i, &weight) in CUBIC_CRPS_WEIGHTS.iter().enumerate() {
        let t = match i {
            0 => from,
            6 => to,
            _ => {
                let i_u8 = u8::try_from(i).map_err(|_| ScoreError::Invalid("quadrature node index out of range"))?;
                let fraction = Bounds::point(f64::from(i_u8)).divided_by(Bounds::point(6.0))?;
                interpolate(from, to, fraction)?
            }
        };
        let value = cubic(controls, t)?;
        let weight = Bounds::point(f64::from(weight))
            .divided_by(Bounds::point(f64::from(CUBIC_CRPS_DENOMINATOR)))?;
        terms[i] = weight.times(value.times(value)?)?;
    }
    width.times(sum(&terms)?.probability())
}

pub(super) fn integral(law: &PiecewiseCubicCdf, observed: f64) -> Result<Bounds, ScoreError> {
    let mut left = law.start.raw();
    let mut previous_p = 0.0;
    let mut panels = Vec::with_capacity(law.segments.len() + 2);
    if observed < left {
        // CDF is identically zero between the observation and the support.
        panels.push(Bounds::width(observed, left)?);
    }
    for segment in &law.segments {
        let right = segment.right.raw();
        let [a, b, end] = segment.controls.map(|p| p.raw());
        let controls = [previous_p, a, b, end].map(Bounds::point);
        let full_width = Bounds::width(left, right)?;
        if observed > left && observed < right {
            let left_width = Bounds::width(left, observed)?;
            let right_width = Bounds::width(observed, right)?;
            let split = left_width.divided_by(full_width)?.probability();
            panels.push(panel(controls, Bounds::ZERO, split, left_width, false)?);
            panels.push(panel(controls, split, Bounds::ONE, right_width, true)?);
        } else {
            panels.push(panel(controls, Bounds::ZERO, Bounds::ONE, full_width, observed <= left)?);
        }
        previous_p = end;
        left = right;
    }
    if observed > left {
        // CDF is identically one between the support and the observation.
        panels.push(Bounds::width(left, observed)?);
    }
    sum(&panels)
}
