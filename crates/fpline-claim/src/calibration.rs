use crate::{CalibrationId, ClaimError, RefusalCode, ScopeId, Support, error::refuse};
use fpline_units::Digest;
use fpline_units::Rational;
use std::cmp::Ordering;

/// Compare nonnegative fractions without cross multiplication. Numerators may
/// occupy the full u128 range while an intermediate score is being selected.
fn unsigned_fraction_cmp(mut an: u128, mut ad: u128, mut bn: u128, mut bd: u128) -> Ordering {
    let mut reverse = false;
    loop {
        let order = (an / ad).cmp(&(bn / bd));
        if !order.is_eq() { return if reverse { order.reverse() } else { order }; }
        let (ar, br) = (an % ad, bn % bd);
        if ar == 0 || br == 0 {
            let order = ar.cmp(&br);
            return if reverse { order.reverse() } else { order };
        }
        (an, ad, bn, bd) = (ad, ar, bd, br);
        reverse = !reverse;
    }
}

/// Comparison without cross multiplication, retaining the full rational range.
pub(crate) fn compare(a: Rational, b: Rational) -> Ordering {
    let sign = a.numerator().signum().cmp(&b.numerator().signum());
    if !sign.is_eq() { return sign; }
    let order = unsigned_fraction_cmp(a.numerator().unsigned_abs(), a.denominator(),
        b.numerator().unsigned_abs(), b.denominator());
    if a.numerator() < 0 { order.reverse() } else { order }
}

fn unsigned_rational(mut numerator: u128, mut denominator: u128) -> Result<Rational, ClaimError> {
    // Reduce before converting the numerator: an unreduced numerator can
    // exceed i128 even when the selected final rational is representable.
    let (mut a, mut b) = (numerator, denominator);
    while b != 0 {
        (a, b) = (b, a % b);
    }
    numerator /= a;
    denominator /= a;
    let numerator = i128::try_from(numerator).map_err(|_| ClaimError::Arithmetic)?;
    Ok(Rational::new(numerator, denominator)?)
}

fn probability(field: &str, value: Rational) -> Result<(), ClaimError> {
    if value.numerator() < 0 || compare(value, Rational::ONE).is_gt() {
        return Err(ClaimError::invalid(field, "expected a probability in [0,1]"));
    }
    Ok(())
}

/// Scored record handed off by BD-038/039. Construction validates the numeric
/// contract, not the independent scoring campaign or authority of its digest.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CalibrationRecord {
    id: CalibrationId,
    record_digest: Digest,
    scope: ScopeId,
    support: Support,
    observations: u64,
    cov80: Rational,
    ks_pit: Rational,
}
impl CalibrationRecord {
    pub fn new(
        id: CalibrationId, record_digest: Digest, scope: ScopeId, support: Support,
        observations: u64, cov80: Rational, ks_pit: Rational,
    ) -> Result<Self, ClaimError> {
        if observations == 0 || support.is_empty() {
            return Err(ClaimError::invalid("calibration", "a scored record needs observations and nonempty physical support"));
        }
        probability("cov80", cov80)?;
        probability("ks_pit", ks_pit)?;
        Ok(Self { id, record_digest, scope, support, observations, cov80, ks_pit })
    }
    pub fn id(&self) -> &CalibrationId { &self.id }
    pub const fn record_digest(&self) -> Digest { self.record_digest }
    pub fn scope(&self) -> &ScopeId { &self.scope }
    pub fn support(&self) -> &Support { &self.support }
    pub const fn observations(&self) -> u64 { self.observations }
    pub const fn cov80(&self) -> Rational { self.cov80 }
    pub const fn ks_pit(&self) -> Rational { self.ks_pit }
    /// NL-8, evaluated without constructing cov80 - 4/5: that intermediate
    /// can overflow its denominator even when the final score is representable.
    pub fn score(&self) -> Result<Rational, ClaimError> {
        if self.ks_pit == Rational::ONE || compare(self.cov80, Rational::new(3, 5)?).is_le() {
            return Ok(Rational::ZERO);
        }
        let n = self.cov80.numerator().unsigned_abs();
        let d = self.cov80.denominator();
        let complement = d.checked_sub(n).ok_or(ClaimError::Arithmetic)?;

        // max(0, 1 - 5*abs(cov80 - 4/5)) is 5*c-3 below 4/5 and
        // 5*(1-c) above it. These forms keep all intermediate numerators
        // within u128: c>3/5 implies 3*(d-n)<2*n, and c>=4/5
        // implies 5*(d-n)<=d.
        let coverage_score = if compare(self.cov80, Rational::new(4, 5)?).is_ge() {
            complement.checked_mul(5).ok_or(ClaimError::Arithmetic)?
        } else {
            n.checked_mul(2)
                .and_then(|twice| complement.checked_mul(3).and_then(|loss| twice.checked_sub(loss)))
                .ok_or(ClaimError::Arithmetic)?
        };
        let ks_denominator = self.ks_pit.denominator();
        let ks_score = ks_denominator.checked_sub(self.ks_pit.numerator().unsigned_abs())
            .ok_or(ClaimError::Arithmetic)?;

        // Select min(coverage_score, 1-KS) before constructing a Rational.
        // An unselected candidate may have a reduced numerator above i128.
        if unsigned_fraction_cmp(coverage_score, d, ks_score, ks_denominator).is_le() {
            unsigned_rational(coverage_score, d)
        } else {
            unsigned_rational(ks_score, ks_denominator)
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Calibration {
    Uncalibrated,
    Registered(CalibrationRecord),
    Transported(Box<CalibrationTransport>),
}
impl Calibration {
    pub fn score(&self) -> Result<Rational, ClaimError> {
        match self {
            Self::Uncalibrated => Ok(Rational::ZERO),
            Self::Registered(record) => record.score(),
            Self::Transported(receipt) => receipt.original.score(),
        }
    }
    pub fn original(&self) -> Option<&CalibrationRecord> {
        match self {
            Self::Uncalibrated => None,
            Self::Registered(record) => Some(record),
            Self::Transported(receipt) => Some(&receipt.original),
        }
    }
}

/// An exact positive affine map. Strict monotonicity follows from the checked
/// rational scale; nonlinear maps need separately qualified numerical policies.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ExactAffineMap {
    scale: Rational,
    offset: Rational,
    from_unit: ScopeId,
    to_unit: ScopeId,
    constants: Digest,
}
impl ExactAffineMap {
    pub fn new(scale: Rational, offset: Rational, from_unit: ScopeId, to_unit: ScopeId, constants: Digest) -> Result<Self, ClaimError> {
        if !scale.is_positive() {
            return Err(refuse(RefusalCode::Laundering, "NL-4", "calibration transport requires an exact strictly increasing map"));
        }
        Ok(Self { scale, offset, from_unit, to_unit, constants })
    }
    pub const fn scale(&self) -> Rational { self.scale }
    pub const fn offset(&self) -> Rational { self.offset }
    pub fn from_unit(&self) -> &ScopeId { &self.from_unit }
    pub fn to_unit(&self) -> &ScopeId { &self.to_unit }
    pub const fn constants(&self) -> Digest { self.constants }
    pub fn apply(&self, value: Rational) -> Result<Rational, ClaimError> {
        Ok(value.checked_mul(self.scale)?.checked_add(self.offset)?)
    }
    pub fn inverse(&self, value: Rational) -> Result<Rational, ClaimError> {
        Ok(value.checked_sub(self.offset)?.checked_div(self.scale)?)
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FactorKnowledge { ExactDeclared, Uncertain }
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Dependence {
    SingleInput,
    QualifiedJoint { receipt: Digest },
    Unqualified,
}

/// Facts of a particular transform use, supplied with its admitted receipt.
/// A valid source calibration alone never qualifies this use.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TransportConditions {
    pub transform_receipt: Digest,
    pub input_support: Support,
    pub output_support: Support,
    pub input_scope: ScopeId,
    pub output_scope: ScopeId,
    pub factor: FactorKnowledge,
    pub dependence: Dependence,
    pub fitted: bool,
    pub extrapolation: bool,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CalibrationTransport {
    original: CalibrationRecord,
    map: ExactAffineMap,
    transform_receipt: Digest,
    output_scope: ScopeId,
    output_support: Support,
}
impl CalibrationTransport {
    pub fn original(&self) -> &CalibrationRecord { &self.original }
    pub fn map(&self) -> &ExactAffineMap { &self.map }
    pub const fn transform_receipt(&self) -> Digest { self.transform_receipt }
    pub fn output_scope(&self) -> &ScopeId { &self.output_scope }
    pub fn output_support(&self) -> &Support { &self.output_support }
    pub const fn observations(&self) -> u64 { self.original.observations }
    /// Only first-degree location-scale equivariant scores, such as CRPS and
    /// interval score, scale by a. Dimensionless PIT/coverage stay unchanged;
    /// squared-error scores require a squared factor and are outside this API.
    pub fn scale_dimensional_score(&self, source_score: Rational) -> Result<Rational, ClaimError> {
        if source_score.numerator() < 0 {
            return Err(ClaimError::invalid("score", "proper-score loss cannot be negative"));
        }
        Ok(source_score.checked_mul(self.map.scale)?)
    }
}
pub fn transport(
    original: &CalibrationRecord, map: ExactAffineMap, conditions: TransportConditions,
) -> Result<CalibrationTransport, ClaimError> {
    if conditions.input_support != *original.support()
        || conditions.output_support != conditions.input_support
        || conditions.input_scope != *original.scope()
        || conditions.output_scope != conditions.input_scope {
        return Err(refuse(RefusalCode::Laundering, "NL-4", "a changed physical support or applicability domain needs new calibration"));
    }
    if conditions.factor != FactorKnowledge::ExactDeclared
        || conditions.dependence != Dependence::SingleInput
        || conditions.fitted || conditions.extrapolation {
        return Err(refuse(RefusalCode::Laundering, "NL-4", "an uncertain factor, fitted/extrapolated map or multi-input law cannot inherit a marginal calibration"));
    }
    if conditions.transform_receipt.as_bytes().iter().all(|b| *b == 0) {
        return Err(refuse(RefusalCode::Laundering, "NL-4", "an admitted transform receipt is required"));
    }
    Ok(CalibrationTransport {
        original: original.clone(), map, transform_receipt: conditions.transform_receipt,
        output_scope: conditions.output_scope, output_support: conditions.output_support,
    })
}

