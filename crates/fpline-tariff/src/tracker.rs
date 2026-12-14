//! Exact, source-bound next-period fuel-tracker projection (BD-126).
//!
//! This pure boundary consumes an admitted full-liquidation interpretation and
//! Dth operands selected by their source owner. It neither authenticates those
//! selections nor makes the projected rate effective. The input commitment must
//! retain their original filing evidence, units, common world/scope/anchor/cut,
//! publication timing, and the assessed prior closing balance.

mod wire;

use std::{cmp::Ordering, collections::BTreeSet, fmt};
use crate::capture::{CaptureContext, ClauseEvidence};
use fpline_claim::{LegalStatus, ScopeId};
use fpline_core::{Digest, determinism::{ClassifiedOutput, OutputClass}, hash::hash};
use fpline_formats::json::Value as JsonValue;
use fpline_money::Rational;
use fpline_time::TimeInterval;

/// The one supported policy: liquidate the complete opening balance in the
/// immediately following period, with no lag, smoothing, interest, or separately
/// forecast settled credits. The source owner must establish this explicit rule
/// from original selected authority. Omitted bounds mean no such bound, not zero.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FullLiquidationPolicy {
    pub clause: ClauseEvidence,
    /// Commits the original rule text, its source-owner interpretation, and
    /// source evidence for each supplied floor/cap. Not an effectiveness grant.
    pub source_digest: Digest,
    pub floor: Option<Rational>,
    pub cap: Option<Rational>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TrackerProjectionRequest {
    pub context: CaptureContext,
    pub closed_period: TimeInterval,
    pub next_period: TimeInterval,
    /// Already assessed closing balance of closed_period, including all its
    /// recoveries, actual costs and separately settled credits exactly once.
    /// Positive means over-recovery owed to shippers; negative means deficit.
    pub opening: Option<Rational>,
    /// Exact eligible forecast cost in Dth, not a currency amount.
    pub forecast_cost: Option<Rational>,
    /// Exact eligible forecast determinant in Dth on the same admitted basis.
    pub forecast_determinant: Option<Rational>,
    pub policy: FullLiquidationPolicy,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MissingTrackerOperand { Opening, ForecastCost, ForecastDeterminant }
impl MissingTrackerOperand {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Opening => "opening", Self::ForecastCost => "forecast_cost",
            Self::ForecastDeterminant => "forecast_determinant",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AppliedBound { Floor, Cap }
impl AppliedBound {
    pub const fn as_str(self) -> &'static str {
        match self { Self::Floor => "floor", Self::Cap => "cap" }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TrackerProjectionView {
    /// (Forecast cost - opening) / forecast determinant, before any bounds.
    pub raw_rate: Option<Rational>,
    pub applied_rate: Option<Rational>,
    /// Applied rate times the original eligible forecast determinant, in Dth.
    pub projected_recovery: Option<Rational>,
    /// Opening + projected recovery - forecast cost, in Dth. Binding bounds can
    /// leave either a shipper credit or a deficit; neither is written off.
    pub carry_balance: Option<Rational>,
    /// Present only when the bound changes the raw rate; equality is not a clip.
    pub bound_applied: Option<AppliedBound>,
    pub missing: Vec<MissingTrackerOperand>,
    /// False for a reconstruction made after the projected period began, even
    /// when the underlying forecast itself was originally published in time.
    pub prospective_at_decision: bool,
    pub conditional_legal_status: bool,
    pub refund_conditions: BTreeSet<ScopeId>,
}
impl TrackerProjectionView {
    pub fn complete(&self) -> bool { self.missing.is_empty() }
}

/// Immutable calculation identity, not a registered true-up, filed rate,
/// preparation, effect receipt, Claim admission, or qualification receipt.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TrackerProjection {
    request: TrackerProjectionRequest,
    view: TrackerProjectionView,
    body: Vec<u8>,
    digest: Digest,
}
impl ClassifiedOutput for TrackerProjection { const OUTPUT_CLASS: OutputClass = OutputClass::Exact; }
impl TrackerProjection {
    pub const fn view(&self) -> &TrackerProjectionView { &self.view }
    pub const fn digest(&self) -> Digest { self.digest }
    pub fn canonical_bytes(&self) -> &[u8] { &self.body }
    pub fn to_json(&self) -> JsonValue { wire::record(self, true) }
    pub fn verify_identity(&self) -> bool { hash(&self.body) == self.digest }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum TrackerError {
    Invalid(&'static str), ArithmeticOverflow, SupportMismatch,
    AvailabilityLookahead, LegalStatusInsufficient,
}
impl TrackerError {
    pub const fn refusal_code(&self) -> Option<u16> {
        match self {
            Self::SupportMismatch => Some(103), Self::AvailabilityLookahead => Some(208),
            Self::LegalStatusInsufficient => Some(222),
            Self::Invalid(_) | Self::ArithmeticOverflow => None,
        }
    }
}
impl fmt::Display for TrackerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(reason) => write!(f, "invalid tracker projection: {reason}"),
            Self::ArithmeticOverflow => f.write_str("exact tracker arithmetic overflow"),
            Self::SupportMismatch => f.write_str("103 SupportMismatch: tracker periods or source context differ"),
            Self::AvailabilityLookahead => f.write_str("208 AvailabilityLookahead: tracker clause after decision cut"),
            Self::LegalStatusInsufficient => f.write_str("222 LegalStatusInsufficient: operative clause must cover projected period"),
        }
    }
}
impl std::error::Error for TrackerError {}

/// Shared exact balance equation. All four values must be in the same admitted
/// unit/basis. Signed corrections and credit reversals remain signed; callers
/// must establish eligibility and prevent duplicate recovery or settlement.
pub fn roll_forward(opening: Rational, recovery: Rational, cost: Rational, settled_credits: Rational)
    -> Result<Rational, TrackerError> {
    opening.checked_add(recovery)
        .and_then(|value| value.checked_sub(cost))
        .and_then(|value| value.checked_sub(settled_credits))
        .map_err(|_| TrackerError::ArithmeticOverflow)
}

fn zero(value: Digest) -> bool { value.as_bytes().iter().all(|byte| *byte == 0) }

fn validate(request: &TrackerProjectionRequest) -> Result<(), TrackerError> {
    let context = &request.context;
    let policy = &request.policy;
    let clause = &policy.clause;
    if request.closed_period.end() != request.next_period.start() || context.at != request.next_period.start()
        || clause.world != context.world || clause.scope != context.scope {
        return Err(TrackerError::SupportMismatch);
    }
    if !clause.status.operative() || !clause.effective.contains_interval(request.next_period)
        || (clause.status == LegalStatus::EffectiveSubjectToRefund && clause.refund_conditions.is_empty()) {
        return Err(TrackerError::LegalStatusInsufficient);
    }
    if clause.known_at > context.decision_at { return Err(TrackerError::AvailabilityLookahead); }
    if zero(context.input_anchor) || zero(context.input_digest) || zero(policy.source_digest)
        || zero(clause.witness) || zero(clause.fact.digest())
        || clause.source.as_bytes().iter().all(|byte| *byte == 0)
        || clause.locator.is_empty() || clause.locator.len() > 4096
        || clause.locator.chars().any(char::is_control) || clause.refund_conditions.len() > 256 {
        return Err(TrackerError::Invalid("bounded original clause evidence and nonzero source commitments required"));
    }
    if request.forecast_cost.is_some_and(|value| value.numerator() < 0) {
        return Err(TrackerError::Invalid("forecast eligible cost must be nonnegative"));
    }
    if request.forecast_determinant.is_some_and(|value| !value.is_positive()) {
        return Err(TrackerError::Invalid("forecast eligible determinant must be positive"));
    }
    if let (Some(floor), Some(cap)) = (policy.floor, policy.cap) {
        if compare(floor, cap) == Ordering::Greater { return Err(TrackerError::Invalid("tracker floor exceeds cap")); }
    }
    Ok(())
}

/// Compare reduced fractions without products, subtraction, or floats.
/// Euclidean reciprocals reverse ordering each step, including negative inputs.
fn compare(left: Rational, right: Rational) -> Ordering {
    let a = left.numerator();
    let b = right.numerator();
    match a.signum().cmp(&b.signum()) { Ordering::Equal => {}, order => return order }
    let (mut an, mut ad) = (a.unsigned_abs(), left.denominator());
    let (mut bn, mut bd) = (b.unsigned_abs(), right.denominator());
    let mut reverse = a < 0;
    loop {
        let order = (an / ad).cmp(&(bn / bd));
        if order != Ordering::Equal { return if reverse { order.reverse() } else { order }; }
        let (ar, br) = (an % ad, bn % bd);
        if ar == 0 || br == 0 {
            let order = ar.cmp(&br);
            return if reverse { order.reverse() } else { order };
        }
        (an, ad) = (ad, ar);
        (bn, bd) = (bd, br);
        reverse = !reverse;
    }
}

/// Project one explicitly supported full-liquidation period. Missing evidence
/// remains incomplete; invalid supplied evidence refuses even in that case.
pub fn project(request: TrackerProjectionRequest) -> Result<TrackerProjection, TrackerError> {
    validate(&request)?;
    let mut view = TrackerProjectionView {
        raw_rate: None, applied_rate: None, projected_recovery: None, carry_balance: None,
        bound_applied: None, missing: Vec::new(),
        prospective_at_decision: request.context.decision_at <= request.next_period.start(),
        conditional_legal_status: !request.policy.clause.status.final_without_review(),
        refund_conditions: request.policy.clause.refund_conditions.clone(),
    };
    if request.opening.is_none() { view.missing.push(MissingTrackerOperand::Opening); }
    if request.forecast_cost.is_none() { view.missing.push(MissingTrackerOperand::ForecastCost); }
    if request.forecast_determinant.is_none() { view.missing.push(MissingTrackerOperand::ForecastDeterminant); }
    if let (Some(opening), Some(cost), Some(determinant)) =
        (request.opening, request.forecast_cost, request.forecast_determinant) {
        let raw = cost.checked_sub(opening).and_then(|value| value.checked_div(determinant))
            .map_err(|_| TrackerError::ArithmeticOverflow)?;
        let mut applied = raw;
        if let Some(floor) = request.policy.floor {
            if compare(applied, floor) == Ordering::Less { applied = floor; view.bound_applied = Some(AppliedBound::Floor); }
        }
        if let Some(cap) = request.policy.cap {
            if compare(applied, cap) == Ordering::Greater { applied = cap; view.bound_applied = Some(AppliedBound::Cap); }
        }
        let recovery = applied.checked_mul(determinant).map_err(|_| TrackerError::ArithmeticOverflow)?;
        let carry = roll_forward(opening, recovery, cost, Rational::ZERO)?;
        view.raw_rate = Some(raw);
        view.applied_rate = Some(applied);
        view.projected_recovery = Some(recovery);
        view.carry_balance = Some(carry);
    }
    let mut result = TrackerProjection { request, view, body: Vec::new(), digest: Digest::from_bytes([0; 32]) };
    result.body = fpline_formats::json::encode_sorted(&wire::record(&result, false))
        .map_err(|_| TrackerError::Invalid("tracker canonical encoding"))?;
    result.digest = hash(&result.body);
    Ok(result)
}
