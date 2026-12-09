//! Certified CRPS for continuous, compactly supported piecewise cubic CDFs.
//!
//! The supplied control probabilities define the entire distribution between
//! knots in the cubic Bernstein basis. The CDF is zero before the first knot
//! and one after the last. The enclosed integral is for this declared law.
//! Samples of an unspecified CDF do not establish these interpolation or tail
//! conditions.
mod quadrature;

use crate::{
    ElicitedObject, Evaluation, Probability, Representation, ScoreError, ScoreRule,
    ScoreUnits, TargetValue, numeric::{canonical, MAX_POINTS}, values::label,
};
use fpline_core::{CanonicalF64, Digest};

/// Positive seven-node closed Newton–Cotes rule on each integration panel.
/// The nodes in panel coordinates are i/6 for i = 0..6. Weights are divided
/// by 840 and scaled by panel length. Panels end at every CDF knot and at the
/// observation when it lies inside the support.
pub const CUBIC_CRPS_METHOD: &str = "cdf.cubic-bernstein.newton-cotes-7.v1";
pub const CUBIC_CRPS_WEIGHTS: [u16; 7] = [41, 216, 27, 272, 27, 216, 41];
pub const CUBIC_CRPS_DENOMINATOR: u16 = 840;

/// The previous knot supplies the left coordinate and left endpoint CDF.
/// These three probabilities supply the next two controls and right endpoint.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CubicCdfSegment {
    right: TargetValue,
    controls: [Probability; 3],
}

impl CubicCdfSegment {
    pub fn new(right: TargetValue, controls: [Probability; 3]) -> Self {
        Self { right, controls }
    }

    pub fn right(&self) -> &TargetValue { &self.right }
    pub fn controls(&self) -> &[Probability; 3] { &self.controls }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PiecewiseCubicCdf {
    start: TargetValue,
    segments: Vec<CubicCdfSegment>,
}

impl PiecewiseCubicCdf {
    pub fn new(start: TargetValue, segments: Vec<CubicCdfSegment>) -> Result<Self, ScoreError> {
        if segments.is_empty() || segments.len() > MAX_POINTS {
            return Err(ScoreError::Invalid("CDF segment count outside supported bounds"));
        }
        let mut previous_x = start.raw();
        let mut previous_p = 0.0;
        for segment in &segments {
            start.same_space(&segment.right)?;
            if segment.right.raw() <= previous_x {
                return Err(ScoreError::Invalid("CDF knots must strictly increase"));
            }
            for control in segment.controls {
                if control.raw() < previous_p {
                    return Err(ScoreError::Invalid("CDF controls must be nondecreasing"));
                }
                previous_p = control.raw();
            }
            previous_x = segment.right.raw();
        }
        if previous_p != 1.0 {
            return Err(ScoreError::Invalid("compact CDF must finish at probability one"));
        }
        Ok(Self { start, segments })
    }

    pub fn start(&self) -> &TargetValue { &self.start }
    pub fn segments(&self) -> &[CubicCdfSegment] { &self.segments }

    /// Each squared integrand is a polynomial of degree at most six after
    /// splitting at the observation. The quadrature is exact for this degree
    /// in real arithmetic. Its binary64 implementation encloses every node,
    /// ordinate, weight, width, tail contribution and sum with outward bounds.
    pub fn crps(
        &self, observed: &TargetValue, tolerance: &CrpsTolerance,
    ) -> Result<CertifiedCrps, ScoreError> {
        self.start.same_space(observed)?;
        self.start.same_space(&tolerance.absolute)?;
        let bounds = quadrature::integral(self, observed.raw())?;
        let mid = (bounds.lower + (bounds.upper - bounds.lower) * 0.5)
            .clamp(bounds.lower, bounds.upper);
        let half_width = (mid - bounds.lower).max(bounds.upper - mid);
        let error = canonical(if half_width == 0.0 { 0.0 } else { half_width.next_up() })?;
        if error.get() > tolerance.absolute.raw() {
            return Err(ScoreError::Invalid("certified CRPS error exceeds admitted absolute tolerance"));
        }
        Ok(CertifiedCrps {
            law: self.clone(),
            observation: observed.clone(),
            tolerance: tolerance.clone(),
            estimate: canonical(mid)?,
            lower: canonical(bounds.lower)?,
            upper: canonical(bounds.upper)?,
            absolute_error: error,
        })
    }
}

/// Named absolute integration budget in target units. The registry owner
/// supplies the admitted row digest and a binary64 budget no larger than the
/// row's exact bound. Construction checks the handoff and never authenticates
/// the row or promotes a calculation to a registered gate result.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CrpsTolerance {
    id: String,
    row: Digest,
    absolute: TargetValue,
}

impl CrpsTolerance {
    pub fn from_admitted_row(
        id: &str, row: Digest, absolute: TargetValue,
    ) -> Result<Self, ScoreError> {
        label(id)?;
        if !id.starts_with("TOL-") || id.len() == 4 || row.as_bytes() == &[0; 32] {
            return Err(ScoreError::Invalid("expected named, sourced absolute tolerance row"));
        }
        if absolute.raw() <= 0.0 {
            return Err(ScoreError::Invalid("integration tolerance must be positive"));
        }
        Ok(Self { id: id.into(), row, absolute })
    }

    pub fn id(&self) -> &str { &self.id }
    pub const fn row_digest(&self) -> Digest { self.row }
    pub fn absolute(&self) -> &TargetValue { &self.absolute }
}

/// The midpoint estimate always travels with the certified enclosure and
/// producing inputs. There is no conversion into an ordinary scalar Score.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CertifiedCrps {
    law: PiecewiseCubicCdf,
    observation: TargetValue,
    tolerance: CrpsTolerance,
    estimate: CanonicalF64,
    lower: CanonicalF64,
    upper: CanonicalF64,
    absolute_error: CanonicalF64,
}

impl CertifiedCrps {
    pub const fn method(&self) -> &'static str { CUBIC_CRPS_METHOD }
    pub const fn rule(&self) -> ScoreRule { ScoreRule::Crps }
    pub const fn representation(&self) -> Representation { Representation::CdfGrid }
    pub const fn evaluation(&self) -> Evaluation { Evaluation::CertifiedCubicCdfQuadrature }
    pub const fn elicited_object(&self) -> ElicitedObject { ElicitedObject::FullDistribution }
    pub fn units(&self) -> ScoreUnits { ScoreUnits::Target(self.observation.space().clone()) }
    pub fn law(&self) -> &PiecewiseCubicCdf { &self.law }
    pub fn observation(&self) -> &TargetValue { &self.observation }
    pub fn tolerance(&self) -> &CrpsTolerance { &self.tolerance }
    pub const fn estimate(&self) -> CanonicalF64 { self.estimate }
    pub const fn lower(&self) -> CanonicalF64 { self.lower }
    pub const fn upper(&self) -> CanonicalF64 { self.upper }
    pub const fn absolute_error(&self) -> CanonicalF64 { self.absolute_error }

    /// Compare reference loss minus this candidate's loss on the same outcome.
    /// Bounds include independent numerical uncertainty from both integrations.
    pub fn improvement_over(
        &self, reference: &Self, threshold: &TargetValue,
    ) -> Result<CertifiedScoreContrast, ScoreError> {
        self.observation.same_space(threshold)?;
        if self.observation != reference.observation {
            return Err(ScoreError::Incompatible("paired CRPS needs the same observed target"));
        }
        let lower = canonical((reference.lower.get() - self.upper.get()).next_down())?;
        let upper = canonical((reference.upper.get() - self.lower.get()).next_up())?;
        let decision = if lower.get() > threshold.raw() {
            ContrastDecision::Above
        } else if upper.get() < threshold.raw() {
            ContrastDecision::Below
        } else {
            ContrastDecision::Withheld
        };
        Ok(CertifiedScoreContrast { lower, upper, threshold: threshold.clone(), decision })
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ContrastDecision { Above, Below, Withheld }

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CertifiedScoreContrast {
    lower: CanonicalF64,
    upper: CanonicalF64,
    threshold: TargetValue,
    decision: ContrastDecision,
}

impl CertifiedScoreContrast {
    pub const fn lower(&self) -> CanonicalF64 { self.lower }
    pub const fn upper(&self) -> CanonicalF64 { self.upper }
    pub fn threshold(&self) -> &TargetValue { &self.threshold }
    pub const fn decision(&self) -> ContrastDecision { self.decision }
}
