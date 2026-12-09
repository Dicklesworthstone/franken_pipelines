//! Source-bound signed PCT over actual legal rates and filed Page 700 line 9.
//!
//! A mapping is an explicit source-owner handoff, not authentication of an
//! extraction or an authority receipt. The complete legal and filing selection
//! lineage is guarded together before any domain diagnostic. Cached results
//! repeat that same guard. No COS component sum, revenue estimate, caller-supplied
//! rate copy or asserted upstream pass flag can substitute for a selected input.
//!
//! This diagnostic does not classify a movement's rate basis or establish that
//! an indexed rule applies. It supplies no legal finding, docket disposition,
//! qualification receipt, rate-effectiveness assertion or export permission.

use crate::pct::{self, PctError, PctInputs, PctReport, PctRole};
use fpline_claim::rate_basis::{RateBasisCustomerScope, RateBasisMovement, RateBasisService};
use fpline_claim::{
    ClaimError, DisclosureVenue, FilingAccuracyDeclaration, FilingAdmission, FilingDecisionScope,
    FilingDimensionValue, FilingForm, FilingLocator, FilingPeriod, FilingQueryError,
    FilingRespondent, FilingSelection, FilingValueView, FilingVintagePolicy, Issuer, Label,
    LegalIntervalSelection, LegalKind, LegalPayloadView, LegalStatus, Projected, QueryCut,
    Recipient, RecordError, Restriction, ScopeId, SourceSha256, ViewContext,
    project_regulatory_calculation,
};
use fpline_cos::{Page700Binding, Page700Line, annual_period};
use fpline_money::{Ccy, Money, Price};
use fpline_time::{CivilDate, Instant, TimeInterval};
use fpline_units::{BasisDefinition, BasisRow, Digest, LiqBasis, Rational, Unit, UnitError, hash};
use std::{collections::BTreeSet, fmt};

pub const MAX_PCT_SOURCE_PINS: usize = 256;
pub const MAX_PCT_LEGAL_SEGMENTS: usize = 4096;
const MAX_MAPPING_TEXT: usize = 4096;

/// One actual, frozen legal selection and its explicit movement/price role.
/// The full denominator row is retained; an ID alone cannot establish a barrel
/// or make two different liquid constructions comparable.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PctRateBinding {
    pub movement: RateBasisMovement,
    pub selection_fingerprint: Digest,
    pub schedule: ScopeId,
    pub component: ScopeId,
    pub denominator: BasisRow,
}

/// The exact annual filed line 9 cell, parser identity, and permitted source set.
/// Source pins include every influential revision/order/publication source, not
/// only the winning fact's bytes. The mapping admission must carry the rights
/// and restrictions for its entire declared source set, including absent cells.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PctFiledTotalBinding {
    pub binding: Page700Binding,
    pub source_sha256s: BTreeSet<SourceSha256>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PctSourceMappingSpec {
    pub id: ScopeId,
    pub mapping_digest: Digest,
    pub scope: FilingDecisionScope,
    /// Native CELL-FIL sequence for the filing selections and mapping admission.
    pub cut: QueryCut,
    /// Native CELL-REG sequence for the legal selections. Its anchor and decision
    /// time must match `cut`; sequence numbers belong to independent authorities.
    pub legal_cut: QueryCut,
    pub vintage_policy: FilingVintagePolicy,
    pub index_year: i32,
    pub reporting_utc_offset_seconds: i32,
    pub movement: RateBasisMovement,
    pub prior_rate: Option<PctRateBinding>,
    pub proposed_rate: Option<PctRateBinding>,
    pub earlier_total: PctFiledTotalBinding,
    pub later_total: PctFiledTotalBinding,
    pub admission: FilingAdmission,
}

/// Bounded interpretation of one movement and its two preceding calendar years.
/// Construction checks supplied structure only. A trusted owner must authenticate
/// the admission and its binding to every mapping coordinate and declared pin.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PctSourceMapping {
    spec: PctSourceMappingSpec,
    fingerprint: Digest,
}

impl PctSourceMapping {
    pub fn from_admitted(spec: PctSourceMappingSpec) -> Result<Self, PctSourceError> {
        if !(3..=9998).contains(&spec.index_year)
            || spec.mapping_digest.as_bytes() == &[0; 32]
            || spec.scope.observation_policy.as_bytes() == &[0; 32]
        {
            return Err(PctSourceError::Invalid("mapping year or evidence identity"));
        }
        if spec.legal_cut.anchor() != spec.cut.anchor() || spec.legal_cut.at() != spec.cut.at() {
            return Err(PctSourceError::SupportMismatch(
                "legal and filing cuts must share an anchor and decision time",
            ));
        }
        spec.admission.fingerprint()?;
        validate_movement(&spec.movement)?;
        let current = movement_interval(&spec.movement)?;
        let year = index_period(spec.index_year, spec.reporting_utc_offset_seconds)?;
        if !year.contains_interval(current) {
            return Err(PctSourceError::SupportMismatch(
                "movement outside index year",
            ));
        }
        for (binding, role) in [
            (&spec.prior_rate, PctRole::PriorFiledRate),
            (&spec.proposed_rate, PctRole::ProposedRate),
        ] {
            if let Some(binding) = binding {
                validate_rate_binding(binding, &spec.movement, role)?;
            }
        }
        if let (Some(prior), Some(proposed)) = (&spec.prior_rate, &spec.proposed_rate)
            && prior.denominator != proposed.denominator
        {
            return Err(PctSourceError::PriceBasisMismatch);
        }
        for (binding, year) in [
            (&spec.earlier_total, spec.index_year - 2),
            (&spec.later_total, spec.index_year - 1),
        ] {
            validate_total_binding(
                binding,
                &spec.movement,
                year,
                spec.reporting_utc_offset_seconds,
            )?;
        }
        match (
            &spec.earlier_total.binding.cell.locator,
            &spec.later_total.binding.cell.locator,
        ) {
            (FilingLocator::PageLine { .. }, FilingLocator::PageLine { .. }) => {}
            (
                FilingLocator::Xbrl {
                    dimensions: earlier,
                    ..
                },
                FilingLocator::Xbrl {
                    dimensions: later, ..
                },
            ) if earlier == later => {}
            _ => {
                return Err(PctSourceError::SupportMismatch(
                    "line 9 representation or dimensional scope",
                ));
            }
        }
        let fingerprint = mapping_fingerprint(&spec)?;
        Ok(Self { spec, fingerprint })
    }

    pub fn spec(&self) -> &PctSourceMappingSpec {
        &self.spec
    }
    pub const fn fingerprint(&self) -> Digest {
        self.fingerprint
    }
}

/// Only actual immutable selections enter the adapter. None means an unavailable
/// input; it is not proof that the source does not exist or that its value is zero.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PctSourceInputs {
    pub prior_filed_rate: Option<LegalIntervalSelection>,
    pub proposed_rate: Option<LegalIntervalSelection>,
    pub earlier_filed_cos: Option<FilingSelection>,
    pub later_filed_cos: Option<FilingSelection>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PctUnavailableReason {
    Absent,
    ReportedNil(ScopeId),
    Withdrawn(ScopeId),
    /// XBRL precision zero supplies no numerical observation, even for a zero token.
    UnknownAccuracy,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PctUnavailableInput {
    pub role: PctRole,
    pub reason: PctUnavailableReason,
}

/// Explicitly authorized materialization. Source records retain their raw tokens,
/// actual issuer vintages, legal statuses, refund conditions and all witnesses.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PctSourceView {
    mapping: PctSourceMapping,
    inputs: PctSourceInputs,
    arithmetic: PctReport,
    unavailable: Vec<PctUnavailableInput>,
    fingerprint: Digest,
}
impl PctSourceView {
    pub fn mapping(&self) -> &PctSourceMapping {
        &self.mapping
    }
    pub fn inputs(&self) -> &PctSourceInputs {
        &self.inputs
    }
    pub fn arithmetic(&self) -> &PctReport {
        &self.arithmetic
    }
    pub fn unavailable(&self) -> &[PctUnavailableInput] {
        &self.unavailable
    }
    pub const fn fingerprint(&self) -> Digest {
        self.fingerprint
    }
    pub const fn status(&self) -> &'static str {
        "screen-only"
    }
    pub fn require_assured(&self) -> Result<(), PctSourceError> {
        Err(PctSourceError::ScreenOnly)
    }
}

/// A cached calculation is not a cached authorization grant. No unguarded
/// getter, equality implementation or Debug output releases its derived values.
#[derive(Clone)]
pub struct PctSourceCalculation {
    view: PctSourceView,
    sender: Label,
}
impl fmt::Debug for PctSourceCalculation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PctSourceCalculation")
            .finish_non_exhaustive()
    }
}
impl PctSourceCalculation {
    pub fn project(
        &self,
        context: &ViewContext<'_>,
    ) -> Result<Projected<Result<PctSourceView, PctSourceError>>, ClaimError> {
        project(
            &self.view.mapping,
            &self.view.inputs,
            &self.sender,
            context,
            || Ok(self.view.clone()),
        )
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PctSourceError {
    Invalid(&'static str),
    SupportMismatch(&'static str),
    SchemaDrift,
    SelectionMismatch(PctRole),
    SourceOutsideMapping(PctRole),
    PriceBasisMismatch,
    CurrencyMismatch,
    UndeclaredUnit,
    AvailabilityLookahead,
    InternalOnly,
    ScreenOnly,
    Record(RecordError),
    Filing(FilingQueryError),
    Arithmetic(PctError),
}
impl From<RecordError> for PctSourceError {
    fn from(value: RecordError) -> Self {
        Self::Record(value)
    }
}
impl From<FilingQueryError> for PctSourceError {
    fn from(value: FilingQueryError) -> Self {
        Self::Filing(value)
    }
}
impl From<PctError> for PctSourceError {
    fn from(value: PctError) -> Self {
        Self::Arithmetic(value)
    }
}
impl From<UnitError> for PctSourceError {
    fn from(value: UnitError) -> Self {
        Self::Arithmetic(PctError::Arithmetic(value))
    }
}
impl PctSourceError {
    pub fn refusal_code(&self) -> Option<u16> {
        match self {
            Self::SupportMismatch(_) => Some(103),
            Self::SchemaDrift => Some(242),
            Self::SourceOutsideMapping(_) => Some(247),
            Self::PriceBasisMismatch => Some(180),
            Self::CurrencyMismatch => Some(182),
            Self::UndeclaredUnit => Some(184),
            Self::AvailabilityLookahead => Some(208),
            Self::InternalOnly => Some(380),
            Self::Record(error) => error.refusal_code(),
            Self::Filing(error) => error.refusal_code(),
            Self::Arithmetic(PctError::CurrencyMismatch(_)) => Some(182),
            Self::Arithmetic(PctError::PriceDenominatorMismatch) => Some(180),
            _ => None,
        }
    }
}
impl fmt::Display for PctSourceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(reason) => write!(f, "invalid PCT mapping: {reason}"),
            Self::SupportMismatch(reason) => write!(f, "PCT support mismatch: {reason}"),
            Self::SchemaDrift => {
                f.write_str("PCT filed cell or parser differs from its line 9 mapping")
            }
            Self::SelectionMismatch(_) => {
                f.write_str("PCT legal selection differs from its admitted role")
            }
            Self::SourceOutsideMapping(_) => {
                f.write_str("PCT filing lineage includes an unpinned source")
            }
            Self::PriceBasisMismatch => {
                f.write_str("PCT requires the same exact liquid barrel basis")
            }
            Self::CurrencyMismatch => f.write_str("PCT requires USD operands"),
            Self::UndeclaredUnit => f.write_str("PCT line 9 requires a filed monetary amount"),
            Self::AvailabilityLookahead => f.write_str("208 AvailabilityLookahead"),
            Self::InternalOnly => f.write_str("380 LaneDowngrade: internal PCT diagnostic"),
            Self::ScreenOnly => f.write_str("screen-only: independent qualification unavailable"),
            Self::Record(error) => error.fmt(f),
            Self::Filing(error) => error.fmt(f),
            Self::Arithmetic(error) => error.fmt(f),
        }
    }
}
impl std::error::Error for PctSourceError {}

/// Bind the arithmetic to one source-owner mapping and the actual selected facts.
/// Every source family passes a single combined current-policy guard before a
/// cell, amount, role, status, mismatch or missing-field diagnostic is inspected.
pub fn assess_pct(
    mapping: &PctSourceMapping,
    inputs: &PctSourceInputs,
    sender: &Label,
    context: &ViewContext<'_>,
) -> Result<Projected<Result<PctSourceCalculation, PctSourceError>>, ClaimError> {
    project(mapping, inputs, sender, context, || {
        check_admission(mapping)?;
        let spec = &mapping.spec;
        let mut unavailable = Vec::new();
        let prior = read_rate(
            inputs.prior_filed_rate.as_ref(),
            spec.prior_rate.as_ref(),
            mapping,
            PctRole::PriorFiledRate,
            &mut unavailable,
        )?;
        let proposed = read_rate(
            inputs.proposed_rate.as_ref(),
            spec.proposed_rate.as_ref(),
            mapping,
            PctRole::ProposedRate,
            &mut unavailable,
        )?;
        let earlier = read_total(
            inputs.earlier_filed_cos.as_ref(),
            &spec.earlier_total,
            mapping,
            PctRole::EarlierFiledCos,
            &mut unavailable,
        )?;
        let later = read_total(
            inputs.later_filed_cos.as_ref(),
            &spec.later_total,
            mapping,
            PctRole::LaterFiledCos,
            &mut unavailable,
        )?;
        let arithmetic = pct::evaluate(PctInputs {
            prior_filed_rate: prior,
            proposed_rate: proposed,
            earlier_filed_cos: earlier,
            later_filed_cos: later,
        })?;
        let sender = sender
            .join(&Label::new([Restriction::Internal]).map_err(RecordError::from)?)
            .map_err(RecordError::from)?;
        let fingerprint = calculation_fingerprint(mapping, inputs, &sender);
        Ok(PctSourceCalculation {
            view: PctSourceView {
                mapping: mapping.clone(),
                inputs: inputs.clone(),
                arithmetic,
                unavailable,
                fingerprint,
            },
            sender,
        })
    })
}

fn project<T>(
    mapping: &PctSourceMapping,
    inputs: &PctSourceInputs,
    sender: &Label,
    context: &ViewContext<'_>,
    materialize: impl FnOnce() -> Result<T, PctSourceError>,
) -> Result<Projected<Result<T, PctSourceError>>, ClaimError> {
    // An absent selected cell does not remove the declared snapshot's rights.
    // The owner supplies the terms; never invent a public grant for a raw pin.
    for source in mapping
        .spec
        .earlier_total
        .source_sha256s
        .iter()
        .chain(mapping.spec.later_total.source_sha256s.iter())
    {
        if !mapping
            .spec
            .admission
            .restrictions
            .rights
            .sources()
            .iter()
            .any(|right| right.source.as_bytes() == source.as_bytes())
        {
            return Ok(Projected::NotFound);
        }
    }
    let legal: Vec<_> = [&inputs.prior_filed_rate, &inputs.proposed_rate]
        .into_iter()
        .flatten()
        .collect();
    if legal
        .iter()
        .try_fold(0_usize, |count, selection| {
            count.checked_add(selection.segments().len())
        })
        .is_none_or(|count| count > MAX_PCT_LEGAL_SEGMENTS)
    {
        return Ok(Projected::NotFound);
    }
    let filing: Vec<_> = [&inputs.earlier_filed_cos, &inputs.later_filed_cos]
        .into_iter()
        .flatten()
        .collect();
    let Ok(sender) = sender.join(&Label::new([Restriction::Internal])?) else {
        return Ok(Projected::NotFound);
    };
    project_regulatory_calculation(
        &mapping.spec.scope.world,
        &legal,
        &filing,
        &[&mapping.spec.admission.restrictions],
        &sender,
        context,
        || {
            if !matches!(context.usage.venue, DisclosureVenue::Internal(_))
                || matches!(context.viewer.recipient(), Recipient::Public)
            {
                return Err(PctSourceError::InternalOnly);
            }
            materialize()
        },
    )
}

fn check_admission(mapping: &PctSourceMapping) -> Result<(), PctSourceError> {
    let spec = &mapping.spec;
    spec.admission.fingerprint()?;
    let at = match &spec.vintage_policy {
        FilingVintagePolicy::LatestAsKnownAt(at) => *at,
        _ => spec.cut.at(),
    };
    if at > spec.cut.at()
        || spec.admission.sequence > spec.cut.sequence()
        || !spec.admission.available_to_decider.available_by(at)
    {
        return Err(PctSourceError::AvailabilityLookahead);
    }
    Ok(())
}

fn read_rate(
    selected: Option<&LegalIntervalSelection>,
    binding: Option<&PctRateBinding>,
    mapping: &PctSourceMapping,
    role: PctRole,
    unavailable: &mut Vec<PctUnavailableInput>,
) -> Result<Option<Price>, PctSourceError> {
    let Some(selected) = selected else {
        unavailable.push(PctUnavailableInput {
            role,
            reason: PctUnavailableReason::Absent,
        });
        return Ok(None);
    };
    let binding = binding.ok_or(PctSourceError::SelectionMismatch(role))?;
    if selected.fingerprint() != binding.selection_fingerprint {
        return Err(PctSourceError::SelectionMismatch(role));
    }
    if selected.world() != &mapping.spec.scope.world
        || selected.cut() != &mapping.spec.legal_cut
        || selected.interval() != movement_interval(&binding.movement)?
    {
        return Err(PctSourceError::SupportMismatch(
            "legal world, cut or interval",
        ));
    }
    let mut value: Option<Price> = None;
    let mut exact: Option<Rational> = None;
    for segment in selected.segments() {
        let view = segment.view();
        if !matches!(
            view.kind(),
            LegalKind::RateComponent | LegalKind::TariffRecord
        ) {
            return Err(PctSourceError::Invalid("source is not a tariff rate"));
        }
        if !view.status().operative()
            && !(role == PctRole::ProposedRate && view.status() == LegalStatus::Filed)
        {
            return Err(RecordError::LegalStatusInsufficient.into());
        }
        if role == PctRole::PriorFiledRate
            && view.time().effective().start() >= movement_interval(&mapping.spec.movement)?.start()
        {
            return Err(PctSourceError::SupportMismatch(
                "prior source was not effective before the change",
            ));
        }
        if !matches!(view.issuer(), Issuer::Transporter(cid)
            if cid.as_str() == mapping.spec.movement.carrier)
        {
            return Err(PctSourceError::SupportMismatch("rate issuer and carrier"));
        }
        let LegalPayloadView::Rate {
            schedule,
            component,
            value: current,
            ..
        } = view.payload()
        else {
            return Err(PctSourceError::UndeclaredUnit);
        };
        if schedule != &binding.schedule || component != &binding.component {
            return Err(PctSourceError::SelectionMismatch(role));
        }
        if current.ccy() != Ccy::Usd {
            return Err(PctSourceError::CurrencyMismatch);
        }
        if current.mantissa() < 0 {
            return Err(PctSourceError::Invalid("negative tariff rate"));
        }
        if current.per().kind != "liq_volume" || &current.per().basis != binding.denominator.id() {
            return Err(PctSourceError::PriceBasisMismatch);
        }
        let current_exact = Rational::from_decimal(current.mantissa(), current.scale())?;
        if exact.is_some_and(|previous| previous != current_exact) {
            return Err(PctSourceError::SupportMismatch(
                "rate changes inside selected interval",
            ));
        }
        if value.is_none() {
            value = Some(current.clone());
            exact = Some(current_exact);
        }
    }
    if value.is_none() {
        return Err(PctSourceError::Invalid("empty legal rate selection"));
    }
    Ok(value)
}

fn read_total(
    selected: Option<&FilingSelection>,
    binding: &PctFiledTotalBinding,
    mapping: &PctSourceMapping,
    role: PctRole,
    unavailable: &mut Vec<PctUnavailableInput>,
) -> Result<Option<Money>, PctSourceError> {
    let Some(selected) = selected else {
        unavailable.push(PctUnavailableInput {
            role,
            reason: PctUnavailableReason::Absent,
        });
        return Ok(None);
    };
    selected.require_operational()?;
    let spec = &mapping.spec;
    if selected.scope() != &spec.scope
        || selected.cut() != &spec.cut
        || selected.policy() != &spec.vintage_policy
    {
        return Err(PctSourceError::SupportMismatch(
            "filing scope, cut or vintage policy",
        ));
    }
    if selected.fact().key().cell != binding.binding.cell
        || selected.fact().extraction() != &binding.binding.extraction
    {
        return Err(PctSourceError::SchemaDrift);
    }
    if !selected
        .material_source_sha256s()
        .is_subset(&binding.source_sha256s)
    {
        return Err(PctSourceError::SourceOutsideMapping(role));
    }
    match selected.fact().value() {
        FilingValueView::Nil { reason } => {
            unavailable.push(PctUnavailableInput {
                role,
                reason: PctUnavailableReason::ReportedNil(reason.clone()),
            });
            Ok(None)
        }
        FilingValueView::Withdrawn { reason } => {
            unavailable.push(PctUnavailableInput {
                role,
                reason: PctUnavailableReason::Withdrawn(reason.clone()),
            });
            Ok(None)
        }
        FilingValueView::ReportedMoney { amount, accuracy }
            if accuracy.declaration() == FilingAccuracyDeclaration::Precision(0) =>
        {
            if amount.currency != Ccy::Usd {
                return Err(PctSourceError::CurrencyMismatch);
            }
            unavailable.push(PctUnavailableInput {
                role,
                reason: PctUnavailableReason::UnknownAccuracy,
            });
            Ok(None)
        }
        FilingValueView::Quantity { .. }
        | FilingValueView::ReportedQuantity { .. }
        | FilingValueView::Text(_) | FilingValueView::DateSupport(_) => Err(PctSourceError::UndeclaredUnit),
        value => {
            let (amount, _) = value.exact_money()?;
            if amount.ccy() != Ccy::Usd {
                return Err(PctSourceError::CurrencyMismatch);
            }
            Ok(Some(amount))
        }
    }
}

fn validate_rate_binding(
    binding: &PctRateBinding,
    movement: &RateBasisMovement,
    role: PctRole,
) -> Result<(), PctSourceError> {
    validate_movement(&binding.movement)?;
    if !same_movement(&binding.movement, movement) {
        return Err(PctSourceError::SupportMismatch("rate movement grain"));
    }
    if binding.selection_fingerprint.as_bytes() == &[0; 32] {
        return Err(PctSourceError::Invalid("rate selection identity"));
    }
    let current = movement_interval(movement)?;
    let selected = movement_interval(&binding.movement)?;
    if role == PctRole::ProposedRate && selected != current {
        return Err(PctSourceError::SupportMismatch("proposed rate interval"));
    }
    if role == PctRole::PriorFiledRate
        && !(selected.contains(current.start()) || selected.end() == current.start())
    {
        return Err(PctSourceError::SupportMismatch(
            "prior rate is not adjacent to or covering the change",
        ));
    }
    let basis = &binding.denominator;
    if basis.unit() != Unit::Barrel || !matches!(basis.definition(), BasisDefinition::Liquid(_)) {
        return Err(PctSourceError::PriceBasisMismatch);
    }
    bounded_text(basis.source().reference())?;
    if basis.source().digest().as_bytes() == &[0; 32] {
        return Err(PctSourceError::Invalid("denominator evidence identity"));
    }
    Ok(())
}

fn validate_total_binding(
    input: &PctFiledTotalBinding,
    movement: &RateBasisMovement,
    year: i32,
    offset: i32,
) -> Result<(), PctSourceError> {
    if input.source_sha256s.is_empty()
        || input.source_sha256s.len() > MAX_PCT_SOURCE_PINS
        || input
            .source_sha256s
            .iter()
            .any(|source| source.as_bytes() == &[0; 32])
    {
        return Err(PctSourceError::Invalid("line 9 source pin set"));
    }
    let binding = &input.binding;
    let period =
        annual_period(year, offset).map_err(|_| PctSourceError::Invalid("annual filing period"))?;
    if binding.line != Page700Line::FiledTotal
        || binding.cell.form != FilingForm::Form6
        || binding.cell.period != FilingPeriod::Duration(period)
        || !matches!(&binding.cell.respondent, FilingRespondent::Cid(cid)
            if cid.as_str() == movement.carrier)
    {
        return Err(PctSourceError::SupportMismatch(
            "exact Form 6 annual line 9 role",
        ));
    }
    match &binding.cell.locator {
        FilingLocator::XbrlText { .. } => return Err(PctSourceError::SchemaDrift),
        FilingLocator::PageLine { page, line, column } => {
            if page != "700" || line != "9" {
                return Err(PctSourceError::SchemaDrift);
            }
            if let Some(column) = column {
                bounded_text(column)?;
            }
        }
        FilingLocator::Xbrl {
            element,
            context,
            dimensions,
        } => {
            bounded_text(&element.namespace)?;
            bounded_text(&element.local_name)?;
            bounded_text(context)?;
            if dimensions.len() > 256 {
                return Err(PctSourceError::Invalid("XBRL dimension bound"));
            }
            for (axis, member) in dimensions {
                bounded_text(&axis.namespace)?;
                bounded_text(&axis.local_name)?;
                match member {
                    FilingDimensionValue::Explicit(name) => {
                        bounded_text(&name.namespace)?;
                        bounded_text(&name.local_name)?;
                    }
                    FilingDimensionValue::Typed(value) => bounded_text(value)?,
                }
            }
        }
    }
    Ok(())
}

fn bounded_text(value: &str) -> Result<(), PctSourceError> {
    if value.trim().is_empty()
        || value.len() > MAX_MAPPING_TEXT
        || value.chars().any(char::is_control)
    {
        Err(PctSourceError::Invalid("mapping text bound"))
    } else {
        Ok(())
    }
}
fn validate_movement(movement: &RateBasisMovement) -> Result<(), PctSourceError> {
    let cid = movement.carrier.as_bytes();
    if cid.len() != 7 || cid[0] != b'C' || !cid[1..].iter().all(u8::is_ascii_digit) {
        return Err(PctSourceError::Invalid("canonical six-digit carrier CID"));
    }
    bounded_text(&movement.origin)?;
    bounded_text(&movement.destination)?;
    match &movement.service_or_tariff_item {
        RateBasisService::Service(value) | RateBasisService::TariffItem(value) => {
            bounded_text(value)?
        }
    }
    match &movement.customer_scope {
        RateBasisCustomerScope::Unspecified => {}
        RateBasisCustomerScope::AllCustomers(value) | RateBasisCustomerScope::Specific(value) => {
            bounded_text(value)?
        }
    }
    movement_interval(movement)?;
    Ok(())
}
fn same_movement(a: &RateBasisMovement, b: &RateBasisMovement) -> bool {
    a.carrier == b.carrier
        && a.origin == b.origin
        && a.destination == b.destination
        && a.service_or_tariff_item == b.service_or_tariff_item
        && a.customer_scope == b.customer_scope
}
fn movement_interval(movement: &RateBasisMovement) -> Result<TimeInterval, PctSourceError> {
    TimeInterval::new(
        Instant::from_unix_seconds(movement.effective.start_unix_seconds()),
        Instant::from_unix_seconds(movement.effective.end_unix_seconds()),
    )
    .map_err(|_| PctSourceError::Invalid("movement interval"))
}
fn index_period(year: i32, offset: i32) -> Result<TimeInterval, PctSourceError> {
    if !(-50_400..=50_400).contains(&offset) || offset % 60 != 0 {
        return Err(PctSourceError::Invalid("reporting UTC offset"));
    }
    let endpoint = |year| {
        CivilDate::new(year, 7, 1)
            .and_then(|date| Instant::from_utc(date, 0, 0, 0))
            .and_then(|at| at.checked_add_seconds(-i64::from(offset)))
            .map_err(|_| PctSourceError::Invalid("index year endpoint"))
    };
    TimeInterval::new(endpoint(year)?, endpoint(year + 1)?)
        .map_err(|_| PctSourceError::Invalid("index year interval"))
}

struct Encoder(Vec<u8>);
impl Encoder {
    fn new(domain: &[u8]) -> Self {
        Self(domain.to_vec())
    }
    fn byte(&mut self, value: u8) {
        self.0.push(value);
    }
    fn u64(&mut self, value: u64) {
        self.0.extend_from_slice(&value.to_le_bytes());
    }
    fn i64(&mut self, value: i64) {
        self.0.extend_from_slice(&value.to_le_bytes());
    }
    fn bytes(&mut self, value: &[u8]) {
        self.u64(value.len() as u64);
        self.0.extend_from_slice(value);
    }
    fn text(&mut self, value: &str) {
        self.bytes(value.as_bytes());
    }
    fn digest(&mut self, value: Digest) {
        self.0.extend_from_slice(value.as_bytes());
    }
    fn span(&mut self, value: TimeInterval) {
        self.i64(value.start().unix_seconds());
        self.i64(value.end().unix_seconds());
    }
    fn cut(&mut self, value: &QueryCut) {
        self.text(value.anchor().as_str());
        self.u64(value.sequence());
        self.i64(value.at().unix_seconds());
    }
    fn movement(&mut self, value: &RateBasisMovement) -> Result<(), PctSourceError> {
        self.text(&value.carrier);
        self.text(&value.origin);
        self.text(&value.destination);
        match &value.service_or_tariff_item {
            RateBasisService::Service(value) => {
                self.byte(0);
                self.text(value);
            }
            RateBasisService::TariffItem(value) => {
                self.byte(1);
                self.text(value);
            }
        }
        match &value.customer_scope {
            RateBasisCustomerScope::Unspecified => self.byte(0),
            RateBasisCustomerScope::AllCustomers(value) => {
                self.byte(1);
                self.text(value);
            }
            RateBasisCustomerScope::Specific(value) => {
                self.byte(2);
                self.text(value);
            }
        }
        self.span(movement_interval(value)?);
        Ok(())
    }
    fn rate(&mut self, value: &Option<PctRateBinding>) -> Result<(), PctSourceError> {
        let Some(value) = value else {
            self.byte(0);
            return Ok(());
        };
        self.byte(1);
        self.movement(&value.movement)?;
        self.digest(value.selection_fingerprint);
        self.text(value.schedule.as_str());
        self.text(value.component.as_str());
        self.text(value.denominator.id().as_str());
        self.text(value.denominator.unit().symbol());
        self.byte(match value.denominator.definition() {
            BasisDefinition::Liquid(LiqBasis::Gsv60F) => 0,
            BasisDefinition::Liquid(LiqBasis::Nsv60F) => 1,
            BasisDefinition::Liquid(LiqBasis::Gsv15C) => 2,
            BasisDefinition::Liquid(LiqBasis::Nsv15C) => 3,
            BasisDefinition::Liquid(LiqBasis::Observed) => 4,
            _ => return Err(PctSourceError::PriceBasisMismatch),
        });
        self.text(value.denominator.source().reference());
        self.digest(value.denominator.source().digest());
        Ok(())
    }
    fn total(&mut self, value: &PctFiledTotalBinding) {
        let cell = &value.binding.cell;
        match &cell.respondent {
            FilingRespondent::Cid(cid) => {
                self.byte(0);
                self.text(cid.as_str());
            }
            FilingRespondent::Opid(opid) => {
                self.byte(1);
                self.u64(u64::from(*opid));
            }
        }
        self.byte(6); // the constructor requires Form 6 and the FiledTotal role
        match cell.period {
            FilingPeriod::Instant(at) => {
                self.byte(0);
                self.i64(at.unix_seconds());
            }
            FilingPeriod::Duration(span) => {
                self.byte(1);
                self.span(span);
            }
        }
        match &cell.locator {
            FilingLocator::PageLine { page, line, column } => {
                self.byte(0);
                self.text(page);
                self.text(line);
                match column {
                    None => self.byte(0),
                    Some(value) => {
                        self.byte(1);
                        self.text(value);
                    }
                }
            }
            FilingLocator::Xbrl { element, context, dimensions }
            | FilingLocator::XbrlText { element, context, dimensions, .. } => {
                if let FilingLocator::XbrlText { language, .. } = &cell.locator {
                    self.byte(2); self.text(language);
                } else { self.byte(1); }
                self.text(&element.namespace);
                self.text(&element.local_name);
                self.text(context);
                self.u64(dimensions.len() as u64);
                for (axis, member) in dimensions {
                    self.text(&axis.namespace);
                    self.text(&axis.local_name);
                    match member {
                        FilingDimensionValue::Explicit(name) => {
                            self.byte(0);
                            self.text(&name.namespace);
                            self.text(&name.local_name);
                        }
                        FilingDimensionValue::Typed(value) => {
                            self.byte(1);
                            self.text(value);
                        }
                    }
                }
            }
        }
        self.text(value.binding.extraction.parser.as_str());
        self.text(value.binding.extraction.parser_version.as_str());
        self.u64(value.source_sha256s.len() as u64);
        for source in &value.source_sha256s {
            self.0.extend_from_slice(source.as_bytes());
        }
    }
}
fn mapping_fingerprint(spec: &PctSourceMappingSpec) -> Result<Digest, PctSourceError> {
    let mut out = Encoder::new(b"fpline.regscreen.pct-source-mapping/2\0");
    out.text(spec.id.as_str());
    out.digest(spec.mapping_digest);
    out.bytes(&spec.scope.world.to_canonical_bytes());
    out.text(spec.scope.context.as_str());
    out.text(spec.scope.principal.as_str());
    out.digest(spec.scope.observation_policy);
    out.cut(&spec.cut);
    out.cut(&spec.legal_cut);
    match &spec.vintage_policy {
        FilingVintagePolicy::AsOriginallyFiled => out.byte(0),
        FilingVintagePolicy::LatestAsKnownAt(at) => {
            out.byte(1);
            out.i64(at.unix_seconds());
        }
        FilingVintagePolicy::AsUsedBy(order) => {
            out.byte(2);
            out.digest(order.digest());
        }
    }
    out.i64(i64::from(spec.index_year));
    out.i64(i64::from(spec.reporting_utc_offset_seconds));
    out.movement(&spec.movement)?;
    out.rate(&spec.prior_rate)?;
    out.rate(&spec.proposed_rate)?;
    out.total(&spec.earlier_total);
    out.total(&spec.later_total);
    out.digest(spec.admission.fingerprint()?);
    Ok(hash(&out.0))
}
fn calculation_fingerprint(
    mapping: &PctSourceMapping,
    inputs: &PctSourceInputs,
    sender: &Label,
) -> Digest {
    let mut out = Encoder::new(b"fpline.regscreen.pct-source-calculation/1\0");
    out.digest(mapping.fingerprint());
    out.bytes(&sender.canonical_bytes());
    for selection in [&inputs.prior_filed_rate, &inputs.proposed_rate] {
        match selection {
            None => out.byte(0),
            Some(value) => {
                out.byte(1);
                out.digest(value.fingerprint());
            }
        }
    }
    for selection in [&inputs.earlier_filed_cos, &inputs.later_filed_cos] {
        match selection {
            None => out.byte(0),
            Some(value) => {
                out.byte(1);
                out.digest(value.selection_digest());
            }
        }
    }
    out.digest(hash(include_bytes!("pct_source.rs")));
    out.digest(pct::function_digest());
    hash(&out.0)
}
