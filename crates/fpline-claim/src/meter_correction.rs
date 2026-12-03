//! Exact meter-factor correction for an admitted measurement vintage (BD-033).
//!
//! The factor is the indicated reading divided by the true quantity: a meter
//! reading 0.35% high has factor 1.0035. Corrected quantity is original / factor.
//! Admission, disclosure, calibration qualification and correction-window policy
//! remain with their owners. This calculation neither admits a new measurement
//! vintage nor performs a prior-period allocation or other issuer act.
use crate::{AdmittedReceipt, ChargeError, QueryCut};
use fpline_time::{AvailabilityTime, TimeInterval};
use fpline_units::{
    ClaimId, ClassifiedOutput, Digest, EnergyKind, ExactQty, OutputClass, Rational,
    Registry, RoundedInteger, RoundingRule, RuleId, Source, WorldId,
};

/// An already admitted, dimensionless calibration-error ratio and its scope.
/// The source/verification owner supplies the ratio; it is not inferred from a
/// billing adjustment or an allocation. Every field remains bound to the result.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MeterFactorSpec {
    pub claim: ClaimId,
    pub source: Source,
    pub verification: Digest,
    pub original_claim: ClaimId,
    pub original_source: Digest,
    pub world: WorldId,
    pub effective: TimeInterval,
    pub cut: QueryCut,
    pub available: AvailabilityTime,
    pub admitted_sequence: u64,
    pub ratio: Rational,
}

/// Immutable handoff from calibration admission. A positive Rational is a
/// dimensionless reading/true ratio, not an additive error or a percent amount.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AdmittedMeterFactor {
    spec: MeterFactorSpec,
}
impl AdmittedMeterFactor {
    pub fn from_admitted(spec: MeterFactorSpec) -> Result<Self, ChargeError> {
        if !spec.ratio.is_positive() {
            return Err(ChargeError::Invalid("meter-error factor must be strictly positive"));
        }
        if zero(spec.source.digest()) || zero(spec.verification) || zero(spec.original_source) {
            return Err(ChargeError::Invalid("meter factor needs source, verification and original-vintage receipts"));
        }
        if spec.claim == spec.original_claim {
            return Err(ChargeError::InputMismatch("a meter factor cannot reuse the original measurement Claim identity"));
        }
        if !spec.available.available_by(spec.cut.at()) || spec.admitted_sequence > spec.cut.sequence() {
            return Err(ChargeError::InputMismatch("meter factor is unavailable at its pinned knowledge cut"));
        }
        Ok(Self { spec })
    }

    pub fn spec(&self) -> &MeterFactorSpec { &self.spec }

    fn check(&self, original: &AdmittedReceipt) -> Result<(), ChargeError> {
        let spec = &self.spec;
        if &spec.original_claim != original.claim() || spec.original_source != original.source() {
            return Err(ChargeError::InputMismatch("meter factor names a different original measurement vintage"));
        }
        if &spec.world != original.world() || &spec.cut != original.cut() {
            return Err(ChargeError::InputMismatch("meter factor and measurement have different worlds or knowledge cuts"));
        }
        if !spec.effective.contains_interval(original.support()) {
            return Err(ChargeError::InputMismatch("meter factor does not cover the entire measurement total"));
        }
        if !spec.available.available_by(original.cut().at()) || spec.admitted_sequence > original.cut().sequence() {
            return Err(ChargeError::InputMismatch("later meter-factor knowledge cannot correct an earlier query"));
        }
        Ok(())
    }
}

/// A computed correction with the exact result and a single registered posting
/// step. The signed imbalance delta is original minus posted quantity; it is not
/// LAUF, a physical-loss estimate, a replacement allocation or a billing act.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MeterCorrection {
    original: AdmittedReceipt,
    factor: AdmittedMeterFactor,
    exact: Rational,
    exact_delta: Rational,
    posted: ExactQty<EnergyKind>,
    imbalance_delta: ExactQty<EnergyKind>,
    rounding: RoundingRule,
    rounding_witness: RoundedInteger,
}
impl MeterCorrection {
    pub fn original(&self) -> &AdmittedReceipt { &self.original }
    pub fn factor(&self) -> &AdmittedMeterFactor { &self.factor }
    pub const fn exact(&self) -> Rational { self.exact }
    /// Original minus exact corrected quantity, before the posting stage.
    pub const fn exact_delta(&self) -> Rational { self.exact_delta }
    pub fn posted(&self) -> &ExactQty<EnergyKind> { &self.posted }
    /// Original minus the posted correction, retaining its sign and energy basis.
    pub fn imbalance_delta(&self) -> &ExactQty<EnergyKind> { &self.imbalance_delta }
    pub fn rounding(&self) -> &RoundingRule { &self.rounding }
    pub const fn rounding_witness(&self) -> RoundedInteger { self.rounding_witness }
}

/// Correct an admitted measurement and quantize exactly once at the named
/// posting stage. The supplied registry must resolve both the ROUND-* law and
/// the original quantity's unchanged basis row, including source provenance.
/// Source precision is retained; reporting precision becomes posting_scale.
///
/// The result deliberately has no conversion into an admitted receipt or an
/// allocation. The appropriate owner must separately admit/act on a new vintage.
pub fn correct_meter_receipt(
    original: &AdmittedReceipt,
    factor: &AdmittedMeterFactor,
    posting_scale: u8,
    registry: &Registry,
    rounding: &RuleId,
) -> Result<MeterCorrection, ChargeError> {
    factor.check(original)?;
    let quantity = original.quantity();
    if registry.basis::<EnergyKind>(quantity.basis())? != quantity.basis_row() {
        return Err(ChargeError::CurrencyOrBasisMismatch);
    }
    let rule = registry.rounding(rounding)?;
    if zero(rule.source().digest()) {
        return Err(ChargeError::Invalid("meter correction requires a sourced registered rounding law"));
    }
    let original_exact = quantity.as_rational()?;
    let exact = original_exact.checked_div(factor.spec.ratio)?;
    let rounding_witness = exact.round_scaled(posting_scale, rule.mode())?;
    let posted = ExactQty::<EnergyKind>::new(
        rounding_witness.value, posting_scale, quantity.source_scale(), posting_scale,
        quantity.basis().clone(), registry,
    )?;
    let exact_delta = original_exact.checked_sub(exact)?;
    let imbalance_delta = quantity.checked_sub(&posted)?;
    Ok(MeterCorrection {
        original: original.clone(), factor: factor.clone(), exact, exact_delta, posted,
        imbalance_delta, rounding: rule.clone(), rounding_witness,
    })
}

fn zero(digest: Digest) -> bool { digest.as_bytes().iter().all(|byte| *byte == 0) }

impl ClassifiedOutput for AdmittedMeterFactor {
    const OUTPUT_CLASS: OutputClass = OutputClass::Exact;
}
impl ClassifiedOutput for MeterCorrection {
    const OUTPUT_CLASS: OutputClass = OutputClass::Exact;
}
