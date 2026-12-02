//! Source-bound preliminary percentage comparison test (BD-079).
//!
//! The inputs are an opaque validated movement and two actual selected annual
//! Form 6 Page 700 line 9 facts. Both input families and all interpretation
//! restrictions are guarded before semantic diagnostics, and on cached reads.
//! This screen compares the signed exact gap with ten percentage points before
//! rounding for display. It does not decide a protest or replace docket status.

use crate::{CeilingError, MovementCeiling, MovementCeilingView};
use fpline_claim::{
    ClaimError, DisclosureVenue, FilingAdmission, FilingCell, FilingDecisionScope,
    FilingDimensionValue, FilingExtraction, FilingForm, FilingLocator, FilingPeriod,
    FilingQueryError, FilingRespondent, FilingSelection, FilingValueView,
    FilingVintagePolicy, Label, Projected, QueryCut, Recipient, RecordError,
    Restriction, ScopeId, ViewContext, project_regulatory_calculation,
};
use fpline_claim::filing_calculation::{Digest, hash};
use fpline_claim::rate_basis::RateBasisKind;
use fpline_money::{Ccy, Money, MoneyError, Rational, RoundedInteger, RoundingMode};
use fpline_money::pct as numeric_pct;
use fpline_time::{CivilDate, Instant, TimeInterval};
use std::{cmp::Ordering, fmt};

pub const PCT_RULES_VERSION: &str = "pct-v1";
pub const PCT_DISPLAY_ROUNDING_ID: &str = "pct.six_decimal_half_even@1";
const DISPLAY_SCALE: u8 = 6;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PctError {
    Invalid(&'static str),
    Incompatible(&'static str),
    CurrencyMismatch,
    UndeclaredUnit,
    AvailabilityLookahead,
    InternalOnly,
    ScreenOnly,
    Filing(FilingQueryError),
    Record(RecordError),
    Ceiling(CeilingError),
    Arithmetic(MoneyError),
}
impl From<RecordError> for PctError {
    fn from(error: RecordError) -> Self { Self::Record(error) }
}
impl From<FilingQueryError> for PctError {
    fn from(error: FilingQueryError) -> Self { Self::Filing(error) }
}
impl From<CeilingError> for PctError {
    fn from(error: CeilingError) -> Self { Self::Ceiling(error) }
}
impl From<MoneyError> for PctError {
    fn from(error: MoneyError) -> Self { Self::Arithmetic(error) }
}
impl PctError {
    pub fn refusal_code(&self) -> Option<u16> {
        match self {
            Self::Incompatible(_) => Some(103),
            Self::CurrencyMismatch => Some(182),
            Self::UndeclaredUnit => Some(184),
            Self::AvailabilityLookahead => Some(208),
            Self::InternalOnly => Some(380),
            Self::Filing(error) => error.refusal_code(),
            Self::Record(error) => error.refusal_code(),
            Self::Ceiling(error) => error.refusal_code(),
            Self::Arithmetic(error) => error.code()
                .and_then(|code| code.strip_prefix("FPLINE-REF-"))
                .and_then(|code| code.parse().ok()),
            Self::Invalid(_) | Self::ScreenOnly => None,
        }
    }
}
impl fmt::Display for PctError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(reason) => write!(f, "invalid PCT input: {reason}"),
            Self::Incompatible(reason) => write!(f, "103 incompatible PCT inputs: {reason}"),
            Self::CurrencyMismatch => f.write_str("182 CurrencyMismatch: PCT costs require USD"),
            Self::UndeclaredUnit => f.write_str("184 UndeclaredUnit: PCT needs filed monetary line 9"),
            Self::AvailabilityLookahead => f.write_str("208 AvailabilityLookahead: PCT mapping admission"),
            Self::InternalOnly => f.write_str("380 LaneDowngrade: internal PCT screen"),
            Self::ScreenOnly => f.write_str("screen-only: no independent PCT qualification"),
            Self::Filing(error) => error.fmt(f),
            Self::Record(error) => error.fmt(f),
            Self::Ceiling(error) => error.fmt(f),
            Self::Arithmetic(error) => error.fmt(f),
        }
    }
}
impl std::error::Error for PctError {}

/// Exact owner-admitted line 9 interpretation, including extraction identity.
/// XBRL equivalents are supplied as full expanded concepts and contexts; the
/// kernel never infers an equivalent line from a local name.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PctCostBinding {
    pub cell: FilingCell,
    pub extraction: FilingExtraction,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PctCostRulesSpec {
    pub rules_version: ScopeId,
    pub mapping_digest: Digest,
    pub scope: FilingDecisionScope,
    pub cut: QueryCut,
    pub vintage_policy: FilingVintagePolicy,
    pub respondent: FilingRespondent,
    pub index_year: i32,
    pub reporting_utc_offset_seconds: i32,
    pub earlier: PctCostBinding,
    pub later: PctCostBinding,
    pub admission: FilingAdmission,
}

/// An immutable interpretation handoff. Construction validates shape, not the
/// authenticity of an admission or a filing. Temporal eligibility is checked
/// inside the combined source guard when the screen is evaluated.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PctCostRules {
    spec: PctCostRulesSpec,
    fingerprint: Digest,
    fn_digest: Digest,
}
impl PctCostRules {
    pub fn from_admitted(spec: PctCostRulesSpec) -> Result<Self, PctError> {
        if spec.rules_version.as_str() != PCT_RULES_VERSION {
            return Err(PctError::Invalid("unsupported PCT rules version"));
        }
        if !(3..=9998).contains(&spec.index_year) {
            return Err(PctError::Invalid("PCT index year needs two preceding calendar years"));
        }
        if zero(spec.mapping_digest) || zero(spec.scope.observation_policy)
            || spec.cut.sequence() == 0 || spec.admission.sequence == 0
            || zero(spec.admission.witness) {
            return Err(PctError::Invalid("nonzero mapping, policy, cut and admission evidence required"));
        }
        let FilingRespondent::Cid(cid) = &spec.respondent else {
            return Err(PctError::Invalid("PCT requires a FERC CID"));
        };
        let cid = cid.as_str().as_bytes();
        if cid.len() != 7 || cid[0] != b'C' || !cid[1..].iter().all(u8::is_ascii_digit) {
            return Err(PctError::Invalid("canonical six-digit FERC CID"));
        }
        let earlier = annual_period(spec.index_year - 2, spec.reporting_utc_offset_seconds)?;
        let later = annual_period(spec.index_year - 1, spec.reporting_utc_offset_seconds)?;
        validate_binding(&spec.earlier, &spec.respondent, earlier)?;
        validate_binding(&spec.later, &spec.respondent, later)?;
        match (&spec.earlier.cell.locator, &spec.later.cell.locator) {
            (FilingLocator::PageLine { .. }, FilingLocator::PageLine { .. }) => {}
            (FilingLocator::Xbrl { dimensions: a, .. }, FilingLocator::Xbrl { dimensions: b, .. }) => {
                if a != b { return Err(PctError::Invalid("annual costs have different XBRL dimensions")); }
            }
            _ => return Err(PctError::Invalid("mixed printed and XBRL cost representations")),
        }
        let fn_digest = implementation_digest();
        let fingerprint = rules_fingerprint(&spec, fn_digest)?;
        Ok(Self { spec, fingerprint, fn_digest })
    }
    pub fn spec(&self) -> &PctCostRulesSpec { &self.spec }
    pub const fn fingerprint(&self) -> Digest { self.fingerprint }
    pub const fn fn_digest(&self) -> Digest { self.fn_digest }

    fn check_admission(&self) -> Result<(), PctError> {
        let spec = &self.spec;
        let available_by = match spec.vintage_policy {
            FilingVintagePolicy::LatestAsKnownAt(at) => {
                if at > spec.cut.at() { return Err(PctError::AvailabilityLookahead); }
                at
            }
            _ => spec.cut.at(),
        };
        if spec.admission.sequence > spec.cut.sequence()
            || !spec.admission.available_to_decider.available_by(available_by) {
            return Err(PctError::AvailabilityLookahead);
        }
        Ok(())
    }
}

fn zero(digest: Digest) -> bool { digest.as_bytes().iter().all(|byte| *byte == 0) }
fn bounded(text: &str) -> bool { !text.is_empty() && text.len() <= 4096 }

fn annual_period(year: i32, offset: i32) -> Result<TimeInterval, PctError> {
    if !(1..=9998).contains(&year) || !(-50_400..=50_400).contains(&offset) || offset % 60 != 0 {
        return Err(PctError::Invalid("annual period or explicit UTC offset"));
    }
    let endpoint = |year| CivilDate::new(year, 1, 1)
        .and_then(|date| Instant::from_utc(date, 0, 0, 0))
        .and_then(|at| at.checked_add_seconds(-i64::from(offset)))
        .map_err(|_| PctError::Invalid("annual cost period endpoint"));
    TimeInterval::new(endpoint(year)?, endpoint(year + 1)?)
        .map_err(|_| PctError::Invalid("annual cost period"))
}

fn validate_binding(binding: &PctCostBinding, respondent: &FilingRespondent, period: TimeInterval)
    -> Result<(), PctError> {
    if &binding.cell.respondent != respondent || binding.cell.form != FilingForm::Form6
        || binding.cell.period != FilingPeriod::Duration(period) {
        return Err(PctError::Invalid("line 9 binding must match CID, annual Form 6 and required year"));
    }
    match &binding.cell.locator {
        FilingLocator::XbrlText { .. } => return Err(PctError::Invalid("text locator is not a monetary binding")),
        FilingLocator::PageLine { page, line, column } => {
            if page != "700" || line != "9" || column.as_deref().is_some_and(|s| !bounded(s)) {
                return Err(PctError::Invalid("printed Page 700 line 9 coordinate"));
            }
        }
        FilingLocator::Xbrl { element, context, dimensions } => {
            if !bounded(&element.namespace) || !bounded(&element.local_name) || !bounded(context)
                || dimensions.len() > 256 {
                return Err(PctError::Invalid("XBRL line 9 mapping bound"));
            }
            for (axis, member) in dimensions {
                let member_valid = match member {
                    FilingDimensionValue::Explicit(name) => bounded(&name.namespace) && bounded(&name.local_name),
                    FilingDimensionValue::Typed(text) => bounded(text),
                };
                if !bounded(&axis.namespace) || !bounded(&axis.local_name) || !member_valid {
                    return Err(PctError::Invalid("XBRL dimension coordinate"));
                }
            }
        }
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PctCostRole { Earlier, Later }

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PctUndecidable {
    MissingFiledCost(PctCostRole),
    NilFiledCost { role: PctCostRole, reason: ScopeId },
    WithdrawnFiledCost { role: PctCostRole, reason: ScopeId },
    MissingPriorRate,
    MissingProposedRate,
    ZeroPriorRate,
    ZeroEarlierCost,
    ThresholdTie,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PctNotApplicable { NonIndexed, NoFiledIncrease }

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PctState {
    BelowThreshold,
    AboveThreshold,
    Undecidable { reasons: Vec<PctUndecidable> },
    NotApplicable { reason: PctNotApplicable },
}

/// Fixed six-decimal display, independent of the exact threshold decision.
/// The named display rule and exact rounding receipts remain available.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PctDisplay {
    pub rate_change_percent: String,
    pub cost_change_percent: String,
    pub gap_pp: String,
    rate_rounding: RoundedInteger,
    cost_rounding: RoundedInteger,
    gap_rounding: RoundedInteger,
}
impl PctDisplay {
    pub const fn rounding_id(&self) -> &'static str { PCT_DISPLAY_ROUNDING_ID }
    pub const fn rate_rounding(&self) -> RoundedInteger { self.rate_rounding }
    pub const fn cost_rounding(&self) -> RoundedInteger { self.cost_rounding }
    pub const fn gap_rounding(&self) -> RoundedInteger { self.gap_rounding }
}

#[derive(Clone)]
pub struct PctRequest {
    pub movement: MovementCeiling,
    pub cost_rules: PctCostRules,
    pub earlier: Option<FilingSelection>,
    pub later: Option<FilingSelection>,
    pub sender: Label,
}

#[derive(Clone, Debug)]
pub struct PctScreenView {
    movement: MovementCeilingView,
    rules: PctCostRules,
    earlier: Option<FilingSelection>,
    later: Option<FilingSelection>,
    rate_change_percent: Option<Rational>,
    cost_change_percent: Option<Rational>,
    gap_pp: Option<Rational>,
    display: Option<PctDisplay>,
    state: PctState,
    fingerprint: Digest,
}
impl PctScreenView {
    pub fn movement(&self) -> &MovementCeilingView { &self.movement }
    pub fn rules(&self) -> &PctCostRules { &self.rules }
    pub fn earlier(&self) -> Option<&FilingSelection> { self.earlier.as_ref() }
    pub fn later(&self) -> Option<&FilingSelection> { self.later.as_ref() }
    pub const fn rate_change_percent(&self) -> Option<Rational> { self.rate_change_percent }
    pub const fn cost_change_percent(&self) -> Option<Rational> { self.cost_change_percent }
    pub const fn gap_pp(&self) -> Option<Rational> { self.gap_pp }
    pub fn display(&self) -> Option<&PctDisplay> { self.display.as_ref() }
    pub fn state(&self) -> &PctState { &self.state }
    pub const fn fingerprint(&self) -> Digest { self.fingerprint }
    pub const fn status(&self) -> &'static str { "screen-only" }
    pub fn require_assured(&self) -> Result<(), PctError> { Err(PctError::ScreenOnly) }
}

/// Retains the immutable movement, complete filing selections, interpretation
/// admissions and sender restrictions. No public getter bypasses re-projection.
#[derive(Clone)]
pub struct PctScreen {
    request: PctRequest,
    view: PctScreenView,
}
impl fmt::Debug for PctScreen {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PctScreen").finish_non_exhaustive()
    }
}
impl PctScreen {
    pub fn project(&self, context: &ViewContext<'_>)
        -> Result<Projected<Result<PctScreenView, PctError>>, ClaimError> {
        project(&self.request, context, || Ok(self.view.clone()))
    }
}

pub fn screen_pct(request: &PctRequest, context: &ViewContext<'_>)
    -> Result<Projected<Result<PctScreen, PctError>>, ClaimError> {
    project(request, context, || calculate(request))
}

fn project<T>(request: &PctRequest, context: &ViewContext<'_>, materialize: impl FnOnce() -> Result<T, PctError>)
    -> Result<Projected<Result<T, PctError>>, ClaimError> {
    let legal = request.movement.source_selections();
    let filings: Vec<_> = [request.earlier.as_ref(), request.later.as_ref()].into_iter().flatten().collect();
    let mut additional = request.movement.admission_restrictions();
    additional.push(&request.cost_rules.spec.admission.restrictions);
    let sender = request.sender.join(request.movement.sender())
        .and_then(|joined| joined.join(&Label::new([Restriction::Internal])?));
    // Aggregate label exhaustion is a disclosure-bound failure, just like
    // an exhausted source bound in the common guard. It must not disclose an
    // earlier diagnostic to a reader who cannot see the retained movement.
    let Ok(sender) = sender else { return Ok(Projected::NotFound); };
    project_regulatory_calculation(
        &request.cost_rules.spec.scope.world, &legal, &filings, &additional, &sender, context, || {
            if !matches!(context.usage.venue, DisclosureVenue::Internal(_))
                || matches!(context.viewer.recipient(), Recipient::Public) {
                return Err(PctError::InternalOnly);
            }
            materialize()
        },
    )
}

fn check_selection(selection: &FilingSelection, binding: &PctCostBinding, rules: &PctCostRules)
    -> Result<(), PctError> {
    selection.require_operational()?;
    let spec = &rules.spec;
    if selection.scope() != &spec.scope || selection.cut() != &spec.cut
        || selection.policy() != &spec.vintage_policy {
        return Err(PctError::Incompatible("filing decision scope, cut or vintage policy"));
    }
    if selection.fact().key().cell != binding.cell || selection.fact().extraction() != &binding.extraction {
        return Err(PctError::Incompatible("filed line 9 coordinate or extraction"));
    }
    Ok(())
}

fn read_cost(selection: Option<&FilingSelection>, role: PctCostRole, reasons: &mut Vec<PctUndecidable>)
    -> Result<Option<Money>, PctError> {
    let Some(selection) = selection else {
        reasons.push(PctUndecidable::MissingFiledCost(role)); return Ok(None);
    };
    match selection.fact().value() {
        FilingValueView::Nil { reason } => {
            reasons.push(PctUndecidable::NilFiledCost { role, reason: reason.clone() }); Ok(None)
        }
        FilingValueView::Withdrawn { reason } => {
            reasons.push(PctUndecidable::WithdrawnFiledCost { role, reason: reason.clone() }); Ok(None)
        }
        FilingValueView::Money(_) | FilingValueView::ReportedMoney { .. } => {
            // Unknown reported precision refuses through the shared checked
            // extraction. Full original selections retain all source accuracy.
            let (amount, _) = selection.fact().value().exact_money()?;
            if amount.ccy() != Ccy::Usd { return Err(PctError::CurrencyMismatch); }
            Ok(Some(amount))
        }
        _ => Err(PctError::UndeclaredUnit),
    }
}

/// Bind both the selected-source adapter and the one shared arithmetic
/// implementation. Neither digest alone covers the complete calculation.
fn implementation_digest() -> Digest {
    let mut bytes = b"fpline.pct-implementation/2\0".to_vec();
    bytes.extend_from_slice(hash(include_bytes!("pct.rs")).as_bytes());
    bytes.extend_from_slice(numeric_pct::function_digest().as_bytes());
    hash(&bytes)
}

impl From<numeric_pct::PctError> for PctError {
    fn from(error: numeric_pct::PctError) -> Self {
        match error {
            numeric_pct::PctError::CurrencyMismatch(_) => Self::CurrencyMismatch,
            numeric_pct::PctError::PriceDenominatorMismatch => Self::Ceiling(CeilingError::BasisMismatch),
            numeric_pct::PctError::DisplayRuleNotNearest => Self::Invalid("shared PCT display rule"),
            numeric_pct::PctError::Arithmetic(error) => Self::Arithmetic(MoneyError::from(error)),
        }
    }
}

fn cost_reason(role: PctCostRole, source_reasons: &[PctUndecidable]) -> PctUndecidable {
    source_reasons.iter().find(|reason| match reason {
        PctUndecidable::MissingFiledCost(candidate)
        | PctUndecidable::NilFiledCost { role: candidate, .. }
        | PctUndecidable::WithdrawnFiledCost { role: candidate, .. } => *candidate == role,
        _ => false,
    }).cloned().unwrap_or(PctUndecidable::MissingFiledCost(role))
}

fn numeric_reason(reason: &numeric_pct::PctUndecidableReason, source_reasons: &[PctUndecidable])
    -> Result<PctUndecidable, PctError> {
    use numeric_pct::{PctRole as Role, PctUndecidableReason as Reason};
    Ok(match reason {
        Reason::MissingInput(Role::PriorFiledRate) => PctUndecidable::MissingPriorRate,
        Reason::MissingInput(Role::ProposedRate) => PctUndecidable::MissingProposedRate,
        Reason::MissingInput(Role::EarlierFiledCos) => cost_reason(PctCostRole::Earlier, source_reasons),
        Reason::MissingInput(Role::LaterFiledCos) => cost_reason(PctCostRole::Later, source_reasons),
        Reason::ZeroDenominator(Role::PriorFiledRate) => PctUndecidable::ZeroPriorRate,
        Reason::ZeroDenominator(Role::EarlierFiledCos) => PctUndecidable::ZeroEarlierCost,
        Reason::ExactThresholdTie => PctUndecidable::ThresholdTie,
        Reason::ZeroDenominator(Role::ProposedRate | Role::LaterFiledCos) =>
            return Err(PctError::Invalid("shared PCT numerator cannot be a denominator")),
    })
}

fn rounded_display(value: Rational) -> Result<(String, RoundedInteger), PctError> {
    let rounded = value.round_scaled(DISPLAY_SCALE, RoundingMode::HalfEven).map_err(MoneyError::from)?;
    let magnitude = rounded.value.unsigned_abs();
    let sign = if rounded.value < 0 { "-" } else { "" };
    Ok((format!("{sign}{}.{:06}", magnitude / 1_000_000, magnitude % 1_000_000), rounded))
}
fn display(rate: Rational, cost: Rational, gap: Rational) -> Result<PctDisplay, PctError> {
    let (rate_change_percent, rate_rounding) = rounded_display(rate)?;
    let (cost_change_percent, cost_rounding) = rounded_display(cost)?;
    let (gap_pp, gap_rounding) = rounded_display(gap)?;
    Ok(PctDisplay { rate_change_percent, cost_change_percent, gap_pp,
        rate_rounding, cost_rounding, gap_rounding })
}

fn calculate(request: &PctRequest) -> Result<PctScreen, PctError> {
    let movement = request.movement.validated_view();
    let rules = &request.cost_rules;
    let spec = &rules.spec;
    if spec.cut != movement.cut || spec.index_year != movement.index_year
        || spec.reporting_utc_offset_seconds != request.movement.reporting_utc_offset_seconds() {
        return Err(PctError::Incompatible("movement cut, index year or annual reporting offset"));
    }
    let FilingRespondent::Cid(cid) = &spec.respondent else {
        return Err(PctError::Incompatible("movement needs the same Form 6 respondent"));
    };
    if cid.as_str() != movement.movement.carrier {
        return Err(PctError::Incompatible("movement carrier differs from filed annual costs"));
    }
    rules.check_admission()?;
    if let Some(selection) = &request.earlier { check_selection(selection, &spec.earlier, rules)?; }
    if let Some(selection) = &request.later { check_selection(selection, &spec.later, rules)?; }
    let mut source_reasons = Vec::new();
    let earlier = read_cost(request.earlier.as_ref(), PctCostRole::Earlier, &mut source_reasons)?;
    let later = read_cost(request.later.as_ref(), PctCostRole::Later, &mut source_reasons)?;
    let mut rate_change_percent = None;
    let mut cost_change_percent = None;
    let mut gap_pp = None;
    let mut rendered = None;
    let state = if movement.basis != RateBasisKind::Index {
        PctState::NotApplicable { reason: PctNotApplicable::NonIndexed }
    } else {
        let prior = movement.prior_filed_rate.as_ref();
        let proposed = movement.proposed_rate.as_ref();
        let no_increase = match (prior, proposed) {
            (Some(prior), Some(proposed)) if prior.units() != 0 =>
                proposed.checked_cmp(prior)? != Ordering::Greater,
            _ => false,
        };
        if no_increase {
            PctState::NotApplicable { reason: PctNotApplicable::NoFiledIncrease }
        } else {
            // All numeric changes, the signed gap and its exact classification
            // come from the single shared Price/Money arithmetic implementation.
            // Original Price scales are retained; no rounded ceiling seeds it.
            let report = numeric_pct::evaluate(numeric_pct::PctInputs {
                prior_filed_rate: prior.map(|price| price.price().clone()),
                proposed_rate: proposed.map(|price| price.price().clone()),
                earlier_filed_cos: earlier,
                later_filed_cos: later,
            })?;
            rate_change_percent = report.rate_change_percent();
            cost_change_percent = report.cos_change_percent();
            gap_pp = report.gap_percentage_points();
            if let (Some(rate), Some(cost), Some(gap)) =
                (rate_change_percent, cost_change_percent, gap_pp) {
                // Display uses the existing pinned adapter policy only after
                // the shared kernel has made its exact threshold decision.
                rendered = Some(display(rate, cost, gap)?);
            }
            match report.disposition() {
                numeric_pct::PctDisposition::BelowThreshold => PctState::BelowThreshold,
                numeric_pct::PctDisposition::AboveThreshold => PctState::AboveThreshold,
                numeric_pct::PctDisposition::Undecidable => PctState::Undecidable {
                    reasons: report.reasons().iter()
                        .map(|reason| numeric_reason(reason, &source_reasons))
                        .collect::<Result<Vec<_>, _>>()?,
                },
            }
        }
    };
    let mut view = PctScreenView {
        movement: movement.clone(), rules: rules.clone(),
        earlier: request.earlier.clone(), later: request.later.clone(),
        rate_change_percent, cost_change_percent, gap_pp, display: rendered, state,
        fingerprint: Digest::from_bytes([0; 32]),
    };
    view.fingerprint = screen_fingerprint(request, &view)?;
    Ok(PctScreen { request: request.clone(), view })
}

fn rules_fingerprint(spec: &PctCostRulesSpec, fn_digest: Digest) -> Result<Digest, PctError> {
    let mut out = Encoder::new(b"fpline.pct-cost-rules/1\0");
    out.text(spec.rules_version.as_str()); out.digest(fn_digest);
    out.text(PCT_DISPLAY_ROUNDING_ID); out.u64(u64::from(DISPLAY_SCALE));
    out.i128(numeric_pct::THRESHOLD_PERCENTAGE_POINTS);
    out.digest(spec.mapping_digest); out.bytes(&spec.scope.world.to_canonical_bytes());
    out.text(spec.scope.context.as_str()); out.text(spec.scope.principal.as_str());
    out.digest(spec.scope.observation_policy);
    out.text(spec.cut.anchor().as_str()); out.u64(spec.cut.sequence()); out.i64(spec.cut.at().unix_seconds());
    match &spec.vintage_policy {
        FilingVintagePolicy::AsOriginallyFiled => out.byte(0),
        FilingVintagePolicy::LatestAsKnownAt(at) => { out.byte(1); out.i64(at.unix_seconds()); }
        FilingVintagePolicy::AsUsedBy(order) => { out.byte(2); out.digest(order.digest()); }
    }
    out.respondent(&spec.respondent);
    out.i64(i64::from(spec.index_year)); out.i64(i64::from(spec.reporting_utc_offset_seconds));
    out.binding(&spec.earlier); out.binding(&spec.later);
    out.digest(spec.admission.fingerprint()?);
    Ok(hash(&out.0))
}

fn screen_fingerprint(request: &PctRequest, view: &PctScreenView) -> Result<Digest, PctError> {
    let mut out = Encoder::new(b"fpline.pct-screen/1\0");
    out.digest(view.movement.fingerprint); out.digest(view.rules.fingerprint());
    let sender = request.sender.join(request.movement.sender()).map_err(RecordError::from)?
        .join(&Label::new([Restriction::Internal]).map_err(RecordError::from)?).map_err(RecordError::from)?;
    out.bytes(&sender.canonical_bytes());
    for selection in [&request.earlier, &request.later] {
        out.byte(u8::from(selection.is_some()));
        if let Some(selection) = selection {
            out.digest(selection.selection_digest());
            out.text(selection.fact().id().as_str()); out.digest(selection.fact().digest());
        }
    }
    for value in [view.rate_change_percent, view.cost_change_percent, view.gap_pp] {
        out.byte(u8::from(value.is_some())); if let Some(value) = value { out.rational(value); }
    }
    match &view.state {
        PctState::BelowThreshold => out.byte(0),
        PctState::AboveThreshold => out.byte(1),
        PctState::Undecidable { reasons } => {
            out.byte(2); out.u64(reasons.len() as u64);
            for reason in reasons { out.reason(reason); }
        }
        PctState::NotApplicable { reason } => {
            out.byte(3); out.byte(match reason {
                PctNotApplicable::NonIndexed => 0, PctNotApplicable::NoFiledIncrease => 1,
            });
        }
    }
    out.byte(u8::from(view.display.is_some()));
    if let Some(display) = &view.display {
        out.text(display.rounding_id());
        out.text(&display.rate_change_percent); out.rounding(display.rate_rounding);
        out.text(&display.cost_change_percent); out.rounding(display.cost_rounding);
        out.text(&display.gap_pp); out.rounding(display.gap_rounding);
    }
    out.text("screen-only");
    Ok(hash(&out.0))
}

struct Encoder(Vec<u8>);
impl Encoder {
    fn new(domain: &[u8]) -> Self { Self(domain.to_vec()) }
    fn byte(&mut self, value: u8) { self.0.push(value); }
    fn u64(&mut self, value: u64) { self.0.extend_from_slice(&value.to_le_bytes()); }
    fn i64(&mut self, value: i64) { self.0.extend_from_slice(&value.to_le_bytes()); }
    fn i128(&mut self, value: i128) { self.0.extend_from_slice(&value.to_le_bytes()); }
    fn bytes(&mut self, value: &[u8]) {
        self.u64(value.len() as u64); self.0.extend_from_slice(value);
    }
    fn text(&mut self, value: &str) { self.bytes(value.as_bytes()); }
    fn digest(&mut self, value: Digest) { self.0.extend_from_slice(value.as_bytes()); }
    fn respondent(&mut self, value: &FilingRespondent) {
        match value {
            FilingRespondent::Cid(cid) => { self.byte(0); self.text(cid.as_str()); }
            FilingRespondent::Opid(opid) => { self.byte(1); self.u64(u64::from(*opid)); }
        }
    }
    fn binding(&mut self, binding: &PctCostBinding) {
        let cell = &binding.cell;
        self.respondent(&cell.respondent); self.byte(6); // validated Form 6
        match cell.period {
            FilingPeriod::Instant(at) => { self.byte(0); self.i64(at.unix_seconds()); }
            FilingPeriod::Duration(period) => {
                self.byte(1); self.i64(period.start().unix_seconds()); self.i64(period.end().unix_seconds());
            }
        }
        match &cell.locator {
            FilingLocator::PageLine { page, line, column } => {
                self.byte(0); self.text(page); self.text(line);
                self.byte(u8::from(column.is_some())); if let Some(column) = column { self.text(column); }
            }
            FilingLocator::Xbrl { element, context, dimensions }
            | FilingLocator::XbrlText { element, context, dimensions, .. } => {
                if let FilingLocator::XbrlText { language, .. } = &cell.locator {
                    self.byte(2); self.text(language);
                } else { self.byte(1); } self.text(&element.namespace); self.text(&element.local_name); self.text(context);
                self.u64(dimensions.len() as u64);
                for (axis, member) in dimensions {
                    self.text(&axis.namespace); self.text(&axis.local_name);
                    match member {
                        FilingDimensionValue::Explicit(name) => {
                            self.byte(0); self.text(&name.namespace); self.text(&name.local_name);
                        }
                        FilingDimensionValue::Typed(text) => { self.byte(1); self.text(text); }
                    }
                }
            }
        }
        self.text(binding.extraction.parser.as_str()); self.text(binding.extraction.parser_version.as_str());
    }
    fn rational(&mut self, value: Rational) {
        self.i128(value.numerator()); self.0.extend_from_slice(&value.denominator().to_le_bytes());
    }
    fn rounding(&mut self, value: RoundedInteger) {
        self.i128(value.value); self.0.extend_from_slice(&value.remainder.to_le_bytes());
        self.0.extend_from_slice(&value.denominator.to_le_bytes()); self.byte(u8::from(value.negative));
    }
    fn role(&mut self, role: PctCostRole) { self.byte(match role { PctCostRole::Earlier => 0, PctCostRole::Later => 1 }); }
    fn reason(&mut self, reason: &PctUndecidable) {
        match reason {
            PctUndecidable::MissingFiledCost(role) => { self.byte(0); self.role(*role); }
            PctUndecidable::NilFiledCost { role, reason } => { self.byte(1); self.role(*role); self.text(reason.as_str()); }
            PctUndecidable::WithdrawnFiledCost { role, reason } => { self.byte(2); self.role(*role); self.text(reason.as_str()); }
            PctUndecidable::MissingPriorRate => self.byte(3),
            PctUndecidable::MissingProposedRate => self.byte(4),
            PctUndecidable::ZeroPriorRate => self.byte(5),
            PctUndecidable::ZeroEarlierCost => self.byte(6),
            PctUndecidable::ThresholdTie => self.byte(7),
        }
    }
}

