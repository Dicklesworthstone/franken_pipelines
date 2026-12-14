//! Exact, clause-backed value attribution (BD-124, §19.7.3 and AM-50).
//!
//! This pure boundary consumes an owner's admitted legal interpretation and
//! source-bound numbers. It does not authenticate an interpretation, grant
//! disclosure rights, post money, or infer a mechanism from an observed gain.
//! Callers must check all material source rights before exposing a result.
//! Money is expressed in exact major currency units; energy remains Dth.

mod wire;

use std::{collections::BTreeSet, fmt};

use fpline_claim::{LegalFactId, LegalPayloadView, LegalStatus, LegalView, ScopeId, SourceSha256};
use fpline_core::{Digest, WorldId};
use fpline_core::determinism::{ClassifiedOutput, OutputClass};
use fpline_core::hash::hash;
use fpline_formats::json::Value as JsonValue;
use fpline_money::{Ccy, Rational};
use fpline_time::{Instant, TimeInterval};

/// Distinct dimensions: this kernel never prices Dth or converts currency.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CaptureUnit { Dth, Money(Ccy) }

impl CaptureUnit {
    pub const fn as_str(self) -> &'static str {
        match self { Self::Dth => "Dth", Self::Money(ccy) => ccy.code() }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CaptureContext {
    pub world: WorldId,
    pub scope: ScopeId,
    /// Effective transaction time, distinct from the knowledge cut.
    pub at: Instant,
    pub decision_at: Instant,
    pub input_anchor: Digest,
    /// Complete source/interpretation input commitment, not an outcome digest.
    pub input_digest: Digest,
}

/// Neutral handoff from the legal-selection owner. Public fields permit typed
/// fixtures and caller composition; they are never self-authenticating grants.
/// Prefer `from_selected` for a retained, permission-checked LegalView.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ClauseEvidence {
    pub fact: LegalFactId,
    pub locator: String,
    pub source: SourceSha256,
    pub witness: Digest,
    pub world: WorldId,
    pub scope: ScopeId,
    pub effective: TimeInterval,
    pub known_at: Instant,
    pub status: LegalStatus,
    pub refund_conditions: BTreeSet<ScopeId>,
}

impl ClauseEvidence {
    /// Retains the selected status witness and exact source. Multiple source
    /// documents need an explicit source-specific handoff instead of choosing
    /// an arbitrary first citation.
    pub fn from_selected(view: &LegalView, scope: ScopeId) -> Result<Self, CaptureError> {
        if !view.status().operative() { return Err(CaptureError::LegalStatusInsufficient); }
        let sources = view.provenance().sources.iter().copied().collect::<Vec<_>>();
        let [source] = sources.as_slice()
            else { return Err(CaptureError::Invalid("capture clause requires one exact selected source")); };
        let source = *source;
        let cut = view.query_cut().ok_or(CaptureError::LegalStatusInsufficient)?;
        let witness = view.status_witness().map_err(|_| CaptureError::LegalStatusInsufficient)?;
        let locator = match view.payload() {
            LegalPayloadView::Clause { locator, .. } => locator.clone(),
            _ => view.instrument().locator.clone(),
        };
        Ok(Self {
            fact: view.id(), locator, source,
            witness: witness.receipt, world: view.world().clone(), scope,
            effective: view.time().effective(), known_at: cut.at(), status: view.status(),
            refund_conditions: view.refund_conditions().clone(),
        })
    }

    fn validate(&self, context: &CaptureContext) -> Result<(), CaptureError> {
        self.validate_at(context, context.at)
    }

    fn validate_at(&self, context: &CaptureContext, at: Instant) -> Result<(), CaptureError> {
        if self.world != context.world || self.scope != context.scope {
            return Err(CaptureError::SupportMismatch);
        }
        if !self.status.operative() || !self.effective.contains(at) {
            return Err(CaptureError::LegalStatusInsufficient);
        }
        if self.status == LegalStatus::EffectiveSubjectToRefund && self.refund_conditions.is_empty() {
            return Err(CaptureError::LegalStatusInsufficient);
        }
        if self.known_at > context.decision_at { return Err(CaptureError::AvailabilityLookahead); }
        if self.locator.is_empty() || self.locator.len() > 4096 || self.locator.chars().any(char::is_control)
            || self.refund_conditions.len() > 256 || zero(self.witness) || zero(self.fact.digest())
            || self.source.as_bytes().iter().all(|byte| *byte == 0) {
            return Err(CaptureError::Invalid("bounded clause locator and nonzero legal witness required"));
        }
        Ok(())
    }
}

/// One source-owner-selected legal interval on a disjoint tariff path or
/// zone. `period` is the part of the assessment covered by this clause, not
/// a claim that the clause starts or ends at the same time.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ClauseSlice {
    pub zone: ScopeId,
    pub period: TimeInterval,
    pub clause: ClauseEvidence,
}

/// Complete legal coverage for a composite attribution. Every represented
/// zone tiles `period` exactly once. The input owner establishes the complete
/// zone roster and the eligible filing quantities before this pure handoff;
/// the kernel never infers omitted zones or imputes quantities to intervals.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ClauseCoverage {
    pub period: TimeInterval,
    /// Canonical order is zone, then effective slice period.
    pub slices: Vec<ClauseSlice>,
}

const MAX_CLAUSE_SLICES: usize = 4096;
const MAX_CLAUSE_ZONES: usize = 256;

impl ClauseCoverage {
    fn validate(&self, context: &CaptureContext) -> Result<(), CaptureError> {
        if self.slices.is_empty() || self.slices.len() > MAX_CLAUSE_SLICES {
            return Err(CaptureError::Invalid("bounded nonempty clause coverage required"));
        }
        if context.at != self.period.start() { return Err(CaptureError::SupportMismatch); }
        let mut zone = None;
        let mut cursor = self.period.start();
        let mut zone_count = 0;
        for slice in &self.slices {
            if zone != Some(&slice.zone) {
                if zone.is_some() && cursor != self.period.end() {
                    return Err(CaptureError::SupportMismatch);
                }
                zone_count += 1;
                if zone_count > MAX_CLAUSE_ZONES {
                    return Err(CaptureError::Invalid("too many clause coverage zones"));
                }
                zone = Some(&slice.zone);
                cursor = self.period.start();
            }
            if slice.period.start() != cursor || !self.period.contains_interval(slice.period) {
                return Err(CaptureError::SupportMismatch);
            }
            slice.clause.validate_at(context, slice.period.start())?;
            if !slice.clause.effective.contains_interval(slice.period) {
                return Err(CaptureError::LegalStatusInsufficient);
            }
            cursor = slice.period.end();
        }
        if cursor != self.period.end() { return Err(CaptureError::SupportMismatch); }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CaptureClass { FixedRetention, Tracker, CosEmbedded, ContractFixed, PassThrough }

impl CaptureClass {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::FixedRetention => "fixed_retention", Self::Tracker => "tracker_with_true_up",
            Self::CosEmbedded => "cos_embedded", Self::ContractFixed => "contract_fixed",
            Self::PassThrough => "pass_through",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HoldingPeriod {
    UntilNextRateCase,
    UntilReset { at: Instant },
    UntilSettlement { at: Instant },
    Contract { end: Instant },
    None,
    Unattributed,
}

/// Registered interpretation of a bounded positive-part basis payoff. The
/// function is alpha * max(basis - threshold, 0) * quantity, capped in money.
/// A fitted constant share is deliberately not a formula representation.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BasisFormula {
    pub alpha: Rational,
    pub threshold: Rational,
    pub cap: Rational,
}

impl BasisFormula {
    pub fn digest(&self) -> Result<Digest, CaptureError> {
        self.validate()?;
        wire::digest_value(&wire::formula(self))
    }
    fn validate(&self) -> Result<(), CaptureError> {
        if self.alpha.numerator() < 0 || compare(self.alpha, Rational::ONE)?.is_gt()
            || self.cap.numerator() < 0 {
            return Err(CaptureError::Invalid("formula alpha must be in [0,1] and cap nonnegative"));
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum FormulaQualification {
    Unqualified,
    /// Fixture mode is admitted only in a simulation world and is labelled.
    LabelledFixture,
    /// Admission receipt for the applicable M2 KA-TRF-03 scope, supplied by
    /// the independent qualification owner, never a client boolean.
    Qualified { gate_receipt: Digest },
}

/// The owner resolves the legal proposition before evaluating any payoff.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FormulaAuthorization {
    pub proposition: String,
    pub clause: LegalFactId,
    pub world: WorldId,
    pub scope: ScopeId,
    pub effective: TimeInterval,
    pub known_at: Instant,
    pub witness: Digest,
    pub formula_digest: Digest,
    pub qualification: FormulaQualification,
}

/// One already-admitted exogenous state, reused for every compared alternative.
/// Prices are supplied, never solved or changed by this attribution kernel.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MarketDraw {
    pub identity: Digest,
    pub world: WorldId,
    pub scope: ScopeId,
    pub at: Instant,
    pub input_anchor: Digest,
    pub currency: Ccy,
    pub basis: Rational,
    pub quantity: Rational,
    pub total_surplus: Rational,
    /// Scarcity-rent part available to the holder before the formula transfer.
    pub holder_rent: Rational,
    /// Largest transfer consistent with the admitted recourse alternative.
    pub recourse_bound: Rational,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CaptureTerms {
    Unattributed { reason: ScopeId },
    FixedRetention { clause: ClauseEvidence, retained_dth: Rational, fuel_dth: Rational, lauf_dth: Rational },
    Tracker { clause: ClauseEvidence, timing_interest: Rational, settlement_at: Instant },
    /// Homogeneous fixed retention over a complete annual/periodic basis.
    /// Retained and actual inputs are matched aggregate quantities; annual
    /// fuel and LAUF are not distributed among the legal slices.
    FixedRetentionSlices {
        period: TimeInterval, slices: Vec<ClauseSlice>,
        retained_dth: Rational, fuel_dth: Rational, lauf_dth: Rational,
    },
    /// Zero owner principal across every covered path and interval. The
    /// common settlement may not precede the end of the assessed period.
    TrackerSlices {
        period: TimeInterval, slices: Vec<ClauseSlice>,
        timing_interest: Rational, settlement_at: Instant,
    },
    CosEmbedded { clause: ClauseEvidence, reset_at: Instant },
    ContractFixed { clause: ClauseEvidence, contract_end: Instant },
    ContractFormula {
        clause: ClauseEvidence, authorization: FormulaAuthorization,
        formula: BasisFormula, draw: MarketDraw, contract_end: Instant,
    },
    PassThrough { clause: ClauseEvidence },
}

impl CaptureTerms {
    fn clause(&self) -> Option<&ClauseEvidence> {
        match self {
            Self::Unattributed { .. } | Self::FixedRetentionSlices { .. }
            | Self::TrackerSlices { .. } => None,
            Self::FixedRetention { clause, .. } | Self::Tracker { clause, .. }
            | Self::CosEmbedded { clause, .. } | Self::ContractFixed { clause, .. }
            | Self::ContractFormula { clause, .. } | Self::PassThrough { clause } => Some(clause),
        }
    }

    fn normalize_slices(&mut self) -> Result<(), CaptureError> {
        if let Self::FixedRetentionSlices { slices, .. } | Self::TrackerSlices { slices, .. } = self {
            if slices.is_empty() || slices.len() > MAX_CLAUSE_SLICES {
                return Err(CaptureError::Invalid("bounded nonempty clause coverage required"));
            }
            slices.sort_by(|a, b| a.zone.cmp(&b.zone).then(a.period.cmp(&b.period)));
        }
        Ok(())
    }

    fn coverage(&self) -> Option<ClauseCoverage> {
        match self {
            Self::FixedRetentionSlices { period, slices, .. }
            | Self::TrackerSlices { period, slices, .. } => Some(ClauseCoverage {
                period: *period, slices: slices.clone(),
            }),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CaptureRequest {
    pub term: ScopeId,
    pub context: CaptureContext,
    pub total: Rational,
    pub unit: CaptureUnit,
    pub terms: CaptureTerms,
}

/// A pure calculated view. Even an operative clause is not an assurance of
/// tariff effectiveness or an authorization to post a transfer.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CaptureView {
    pub term: ScopeId,
    pub context: CaptureContext,
    pub unit: CaptureUnit,
    pub class: Option<CaptureClass>,
    pub clause: Option<ClauseEvidence>,
    /// Composite requests keep every citation; no arbitrary first clause is
    /// presented as authority for the entire aggregate period.
    pub clause_coverage: Option<ClauseCoverage>,
    pub total: Rational,
    /// Principal attribution only; tracker timing is deliberately separate.
    pub owner: Rational,
    pub holder: Rational,
    pub system: Rational,
    /// Separate zero-sum transfer: owner timing versus holder timing = -this.
    pub timing_interest: Rational,
    pub holding: HoldingPeriod,
    pub conditional_legal_status: bool,
    /// Signed reported LAUF is retained, never relabelled a physical gain.
    pub measurement_dominated: bool,
    pub unattributed_reason: Option<ScopeId>,
    pub labelled_fixture: bool,
}

/// Immutable canonical computation record. Persistence, Claim admission,
/// source rights and supersession authority remain with the caller.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CaptureAttribution {
    request: CaptureRequest,
    view: CaptureView,
    predecessor: Option<Digest>,
    body: Vec<u8>,
    digest: Digest,
}

impl ClassifiedOutput for CaptureAttribution { const OUTPUT_CLASS: OutputClass = OutputClass::Exact; }

impl CaptureAttribution {
    pub fn id(&self) -> String { format!("cat_{}", self.digest.to_hex()) }
    pub const fn digest(&self) -> Digest { self.digest }
    pub fn canonical_bytes(&self) -> &[u8] { &self.body }
    pub const fn view(&self) -> &CaptureView { &self.view }
    pub const fn supersedes(&self) -> Option<Digest> { self.predecessor }
    pub fn to_json(&self) -> JsonValue { wire::record(self, true) }
    pub fn verify_identity(&self) -> bool { hash(&self.body) == self.digest }

    /// A different body cannot be installed under an existing identity.
    pub fn require_identity(&self, expected: &str) -> Result<(), CaptureError> {
        if expected == self.id() { Ok(()) } else { Err(CaptureError::EditNotSupersede) }
    }

    /// The explicit unattributed result remains usable as system evidence.
    /// Asking to treat it as owner value is the distinct 286 refusal.
    pub fn require_owner_value(&self) -> Result<Rational, CaptureError> {
        if self.view.class.is_none() { Err(CaptureError::ValueWithoutCapture) }
        else { Ok(self.view.owner) }
    }

    /// New immutable body with a predecessor citation. This does not supersede
    /// any authority record or mutate the supplied prior value.
    pub fn supersede(previous: &Self, mut request: CaptureRequest) -> Result<Self, CaptureError> {
        request.terms.normalize_slices()?;
        if previous.request.term != request.term || previous.request.context.world != request.context.world
            || previous.request.context.scope != request.context.scope || previous.request.unit != request.unit {
            return Err(CaptureError::SupportMismatch);
        }
        if previous.request == request || request.context.decision_at < previous.request.context.decision_at {
            return Err(CaptureError::EditNotSupersede);
        }
        build(request, Some(previous.digest))
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CaptureError {
    Invalid(&'static str), ArithmeticOverflow, SupportMismatch, UnitMismatch,
    AvailabilityLookahead, LegalStatusInsufficient, NegotiatedFormulaUnauthorized,
    FormulaUnqualified, RecourseAlternativeExceeded,
    ValueWithoutCapture, EditNotSupersede,
}

impl CaptureError {
    pub const fn refusal_code(&self) -> Option<u16> {
        match self {
            Self::SupportMismatch => Some(103), Self::UnitMismatch => Some(180),
            Self::AvailabilityLookahead => Some(208), Self::LegalStatusInsufficient => Some(222),
            Self::NegotiatedFormulaUnauthorized | Self::FormulaUnqualified => Some(704),
            Self::RecourseAlternativeExceeded => Some(704),
            Self::ValueWithoutCapture => Some(286), Self::EditNotSupersede => Some(108),
            Self::Invalid(_) | Self::ArithmeticOverflow => None,
        }
    }
}

impl fmt::Display for CaptureError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(reason) => write!(f, "invalid capture input: {reason}"),
            Self::ArithmeticOverflow => f.write_str("exact capture arithmetic overflow"),
            Self::SupportMismatch => f.write_str("103 SupportMismatch: source, scope or draw differs"),
            Self::UnitMismatch => f.write_str("180 BasisMismatch: capture dimensions differ"),
            Self::AvailabilityLookahead => f.write_str("208 AvailabilityLookahead: clause after decision cut"),
            Self::LegalStatusInsufficient => f.write_str("222 LegalStatusInsufficient: operative cited clause required"),
            Self::NegotiatedFormulaUnauthorized => f.write_str("704 NegotiatedFormulaUnauthorized: matching legal proposition required"),
            Self::FormulaUnqualified => f.write_str("704 NegotiatedFormulaUnauthorized: formula qualification is unavailable"),
            Self::RecourseAlternativeExceeded => f.write_str("704 NegotiatedFormulaUnauthorized: payoff exceeds available holder rent or recourse bound"),
            Self::ValueWithoutCapture => f.write_str("286 ValueWithoutCapture: unattributed value belongs to the system column"),
            Self::EditNotSupersede => f.write_str("108 EditNotSupersede: immutable attribution requires a new identity"),
        }
    }
}
impl std::error::Error for CaptureError {}

fn zero(value: Digest) -> bool { value.as_bytes().iter().all(|byte| *byte == 0) }
fn add(a: Rational, b: Rational) -> Result<Rational, CaptureError> {
    a.checked_add(b).map_err(|_| CaptureError::ArithmeticOverflow)
}
fn sub(a: Rational, b: Rational) -> Result<Rational, CaptureError> {
    a.checked_sub(b).map_err(|_| CaptureError::ArithmeticOverflow)
}
fn mul(a: Rational, b: Rational) -> Result<Rational, CaptureError> {
    a.checked_mul(b).map_err(|_| CaptureError::ArithmeticOverflow)
}
fn compare(a: Rational, b: Rational) -> Result<std::cmp::Ordering, CaptureError> {
    Ok(sub(a, b)?.numerator().cmp(&0))
}
fn future(end: Instant, at: Instant) -> Result<(), CaptureError> {
    if end <= at { Err(CaptureError::LegalStatusInsufficient) } else { Ok(()) }
}

fn formula_payoff(request: &CaptureRequest, clause: &ClauseEvidence, auth: &FormulaAuthorization,
    formula: &BasisFormula, draw: &MarketDraw) -> Result<(Rational, bool), CaptureError> {
    let context = &request.context;
    formula.validate()?;
    let proposition_valid = auth.proposition.starts_with("lpr_")
        && fpline_core::ids::RuntimeId::parse(&auth.proposition).is_ok();
    if !proposition_valid || auth.clause != clause.fact || auth.world != context.world
        || auth.scope != context.scope || !auth.effective.contains(context.at)
        || auth.known_at > context.decision_at || zero(auth.witness)
        || auth.formula_digest != formula.digest()? {
        return Err(CaptureError::NegotiatedFormulaUnauthorized);
    }
    let fixture = match &auth.qualification {
        FormulaQualification::Unqualified => return Err(CaptureError::FormulaUnqualified),
        FormulaQualification::LabelledFixture if matches!(&context.world, WorldId::Sim { .. }) => true,
        FormulaQualification::LabelledFixture => return Err(CaptureError::FormulaUnqualified),
        FormulaQualification::Qualified { gate_receipt } if !zero(*gate_receipt) => false,
        FormulaQualification::Qualified { .. } => return Err(CaptureError::FormulaUnqualified),
    };
    if draw.world != context.world || draw.scope != context.scope || draw.at != context.at
        || draw.input_anchor != context.input_anchor || zero(draw.identity)
        || draw.total_surplus != request.total {
        return Err(CaptureError::SupportMismatch);
    }
    if request.unit != CaptureUnit::Money(draw.currency) { return Err(CaptureError::UnitMismatch); }
    if draw.quantity.numerator() < 0 || draw.holder_rent.numerator() < 0 || draw.recourse_bound.numerator() < 0
        || request.total.numerator() < 0 || compare(draw.holder_rent, request.total)?.is_gt() {
        return Err(CaptureError::Invalid("formula needs nonnegative flow, surplus and available holder rent"));
    }
    let spread = sub(draw.basis, formula.threshold)?;
    let payoff = if spread.numerator() <= 0 { Rational::ZERO }
        else { mul(mul(formula.alpha, spread)?, draw.quantity)? };
    let payoff = if compare(payoff, formula.cap)?.is_gt() { formula.cap } else { payoff };
    if compare(payoff, draw.holder_rent)?.is_gt() || compare(payoff, draw.recourse_bound)?.is_gt() {
        return Err(CaptureError::RecourseAlternativeExceeded);
    }
    Ok((payoff, fixture))
}

/// Compute one exact, immutable attribution from source-owner inputs.
pub fn attribute(request: CaptureRequest) -> Result<CaptureAttribution, CaptureError> {
    build(request, None)
}

fn build(mut request: CaptureRequest, predecessor: Option<Digest>) -> Result<CaptureAttribution, CaptureError> {
    if zero(request.context.input_anchor) || zero(request.context.input_digest) {
        return Err(CaptureError::Invalid("capture requires nonzero input and anchor commitments"));
    }
    request.terms.normalize_slices()?;
    if let Some(clause) = request.terms.clause() { clause.validate(&request.context)?; }
    let clause_coverage = request.terms.coverage();
    if let Some(coverage) = &clause_coverage { coverage.validate(&request.context)?; }
    if let CaptureTerms::TrackerSlices { period, settlement_at, .. } = &request.terms
        && *settlement_at < period.end() {
        return Err(CaptureError::LegalStatusInsufficient);
    }
    let (class, owner, system, timing, holding, fixture, reason) = match &request.terms {
        CaptureTerms::Unattributed { reason } => (None, Rational::ZERO, request.total,
            Rational::ZERO, HoldingPeriod::Unattributed, false, Some(reason.clone())),
        CaptureTerms::FixedRetention { retained_dth, fuel_dth, lauf_dth, .. }
        | CaptureTerms::FixedRetentionSlices { retained_dth, fuel_dth, lauf_dth, .. } => {
            if request.unit != CaptureUnit::Dth { return Err(CaptureError::UnitMismatch); }
            if retained_dth.numerator() < 0 || fuel_dth.numerator() < 0 {
                return Err(CaptureError::Invalid("fixed-retention inputs require nonnegative retained and fuel quantities"));
            }
            let actual = add(*fuel_dth, *lauf_dth)?;
            let gain = sub(*retained_dth, actual)?;
            if gain != request.total { return Err(CaptureError::SupportMismatch); }
            (Some(CaptureClass::FixedRetention), gain, Rational::ZERO, Rational::ZERO,
                HoldingPeriod::UntilNextRateCase, false, None)
        }
        CaptureTerms::Tracker { timing_interest, settlement_at, .. }
        | CaptureTerms::TrackerSlices { timing_interest, settlement_at, .. } => {
            future(*settlement_at, request.context.at)?;
            if request.unit == CaptureUnit::Dth && *timing_interest != Rational::ZERO {
                return Err(CaptureError::UnitMismatch);
            }
            // Both legs must be representable before any result is returned.
            timing_interest.checked_neg().map_err(|_| CaptureError::ArithmeticOverflow)?;
            (Some(CaptureClass::Tracker), Rational::ZERO, Rational::ZERO, *timing_interest,
                HoldingPeriod::UntilSettlement { at: *settlement_at }, false, None)
        }
        CaptureTerms::CosEmbedded { reset_at, .. } => {
            future(*reset_at, request.context.at)?;
            (Some(CaptureClass::CosEmbedded), request.total, Rational::ZERO, Rational::ZERO,
                HoldingPeriod::UntilReset { at: *reset_at }, false, None)
        }
        CaptureTerms::ContractFixed { contract_end, .. } => {
            future(*contract_end, request.context.at)?;
            (Some(CaptureClass::ContractFixed), request.total, Rational::ZERO, Rational::ZERO,
                HoldingPeriod::Contract { end: *contract_end }, false, None)
        }
        CaptureTerms::ContractFormula { clause, authorization, formula, draw, contract_end } => {
            future(*contract_end, request.context.at)?;
            let (payoff, fixture) = formula_payoff(&request, clause, authorization, formula, draw)?;
            (Some(CaptureClass::ContractFixed), payoff, Rational::ZERO, Rational::ZERO,
                HoldingPeriod::Contract { end: *contract_end }, fixture, None)
        }
        CaptureTerms::PassThrough { .. } => (Some(CaptureClass::PassThrough), Rational::ZERO,
            Rational::ZERO, Rational::ZERO, HoldingPeriod::None, false, None),
    };
    let holder = sub(sub(request.total, owner)?, system)?;
    if add(add(owner, holder)?, system)? != request.total {
        return Err(CaptureError::Invalid("capture conservation"));
    }
    let clause = request.terms.clause().cloned();
    let conditional = clause.as_ref().is_some_and(|value|
        !value.status.final_without_review() || !value.refund_conditions.is_empty())
        || clause_coverage.as_ref().is_some_and(|coverage| coverage.slices.iter().any(|slice|
            !slice.clause.status.final_without_review() || !slice.clause.refund_conditions.is_empty()));
    let view = CaptureView {
        term: request.term.clone(), context: request.context.clone(), unit: request.unit,
        class, clause, clause_coverage, total: request.total, owner, holder, system, timing_interest: timing,
        holding, conditional_legal_status: conditional, unattributed_reason: reason,
        measurement_dominated: matches!(&request.terms,
            CaptureTerms::FixedRetention { lauf_dth, .. }
            | CaptureTerms::FixedRetentionSlices { lauf_dth, .. } if lauf_dth.numerator() < 0),
        labelled_fixture: fixture,
    };
    let mut value = CaptureAttribution { request, view, predecessor, body: Vec::new(), digest: Digest::from_bytes([0; 32]) };
    value.body = fpline_formats::json::encode_sorted(&wire::record(&value, false))
        .map_err(|_| CaptureError::Invalid("capture canonical encoding"))?;
    value.digest = hash(&value.body);
    Ok(value)
}

/// Compare alternatives on exactly one shared exogenous draw. A reused draw
/// identifier with changed prices, quantity or available rent also refuses.
/// Results preserve request order; each independent identity is order-stable.
pub fn attribute_same_draw(requests: Vec<CaptureRequest>) -> Result<Vec<CaptureAttribution>, CaptureError> {
    if requests.is_empty() || requests.len() > 4096 { return Err(CaptureError::Invalid("bounded nonempty capture alternatives required")); }
    let mut shared: Option<&MarketDraw> = None;
    for request in &requests {
        if let CaptureTerms::ContractFormula { draw, .. } = &request.terms {
            if shared.is_some_and(|previous| previous != draw) { return Err(CaptureError::SupportMismatch); }
            shared = Some(draw);
        }
    }
    requests.into_iter().map(attribute).collect()
}
