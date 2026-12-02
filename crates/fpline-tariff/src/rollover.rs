//! July rollover reconciliation over a declared, source-bound movement inventory.
//!
//! Absence from the supplied filings cannot erase a baseline movement or establish
//! retirement. Every comparison retains the actual prior basis, ceiling and filed
//! rate. This is an internal population diagnostic, not an all-filer census, a
//! historical precommitment receipt, or an authorization to charge.

use crate::{
    CeilingCents, CeilingError, CeilingComparison, MovementCeiling, MovementCeilingSeed,
    MovementCeilingView, MovementChange, MovementError, SelectedMovementBasis,
    SelectedTariffPrice, index_period,
};
use crate::movement::{PriceRole, check_admission, check_basis, read_price};
use fpline_claim::{
    ClaimError, DisclosureVenue, FilingAdmission, Label, LegalIntervalSelection,
    Projected, QueryCut, Recipient, RecordError, Restriction, ScopeId,
    ViewContext, project_legal_calculation,
};
use fpline_claim::filing_calculation::{Digest, WorldId};
use fpline_claim::rate_basis::{
    RateBasisCustomerScope, RateBasisKind, RateBasisMovement, RateBasisService,
};
use fpline_money::BasisRow;
use fpline_time::Instant;
use std::{collections::BTreeMap, fmt};

mod identity;

const MAX_ANCHORS: usize = 8_192;
const MAX_ASSESSMENTS: usize = 32_768;
const MAX_SELECTIONS: usize = 65_536;
const MAX_SEGMENTS: usize = 100_000;
const MAX_SCOPE_COMPARISONS: usize = 1_000_000;

/// Exact movement scope, excluding its effective interval. Different tariff
/// items, services and customer scopes are never joined by endpoints alone.
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct RolloverGrain {
    pub carrier: String,
    pub origin: String,
    pub destination: String,
    pub service_or_tariff_item: RateBasisService,
    pub customer_scope: RateBasisCustomerScope,
}
impl From<&RateBasisMovement> for RolloverGrain {
    fn from(movement: &RateBasisMovement) -> Self {
        Self {
            carrier: movement.carrier.clone(), origin: movement.origin.clone(),
            destination: movement.destination.clone(),
            service_or_tariff_item: movement.service_or_tariff_item.clone(),
            customer_scope: movement.customer_scope.clone(),
        }
    }
}

/// The selected interval ends exactly at rollover. Its operative index basis,
/// prior ceiling and filed rate are independently validated source roles.
#[derive(Clone)]
pub struct RolloverAnchor {
    pub basis: SelectedMovementBasis,
    pub prior_ceiling: SelectedTariffPrice,
    pub filed_rate: SelectedTariffPrice,
}

#[derive(Clone)]
pub struct RolloverInventorySpec {
    /// Owner-declared population identity, not a claim of census completeness.
    pub population: ScopeId,
    pub world: WorldId,
    pub carrier: ScopeId,
    pub index_year: i32,
    pub reporting_utc_offset_seconds: i32,
    pub cut: QueryCut,
    pub anchors: Vec<RolloverAnchor>,
    pub admission: FilingAdmission,
    pub sender: Label,
}

/// Timing of the declared knowledge state, not proof of historical publication
/// or an independently witnessed commitment.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum InventoryTiming {
    BeforeRolloverAtCut,
    RetrospectiveAtCut,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RolloverAnchorView {
    pub movement: RateBasisMovement,
    pub prior_ceiling: CeilingCents,
    pub filed_rate: CeilingCents,
    pub basis_fingerprint: Digest,
    pub ceiling_selection: Digest,
    pub rate_selection: Digest,
    pub fingerprint: Digest,
}

#[derive(Clone, Debug)]
pub struct RolloverInventoryView {
    pub population: ScopeId,
    pub carrier: ScopeId,
    pub index_year: i32,
    pub reporting_utc_offset_seconds: i32,
    pub boundary: Instant,
    pub cut: QueryCut,
    pub timing: InventoryTiming,
    pub anchors: Vec<RolloverAnchorView>,
    pub fingerprint: Digest,
}

/// Immutable source-bearing inventory. Its view is available only through the
/// current aggregate source-rights guard.
#[derive(Clone)]
pub struct RolloverInventory {
    spec: RolloverInventorySpec,
    view: RolloverInventoryView,
}
impl fmt::Debug for RolloverInventory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RolloverInventory").finish_non_exhaustive()
    }
}
impl RolloverInventory {
    pub fn project(&self, context: &ViewContext<'_>)
        -> Result<Projected<Result<RolloverInventoryView, RolloverError>>, ClaimError> {
        project(&self.spec, &[], context, || Ok(self.view.clone()))
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RolloverUndecidable {
    /// Includes a wholly absent assessment and evidence beginning after July 1.
    MissingBoundaryAssessment,
    RoundingTie,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RolloverState {
    Increase,
    DecreaseRequired,
    DecreaseFiled,
    Unchanged,
    ChangedBasis,
    Undecidable(RolloverUndecidable),
}

/// Signed differences in USD 0.0001 per barrel under the retained physical basis.
/// Ceiling bounds remain separate from an actually supplied filed-rate change.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RolloverRateDeltas {
    pub denominator: BasisRow,
    pub filed_rate_change: Option<i128>,
    /// Applicable ceiling minus its separately anchored prior ceiling.
    pub ceiling_change: Option<(i128, i128)>,
    /// Applicable ceiling minus the anchored prior filed rate. This is nominal
    /// headroom, not permission to charge; grandfathering stays in the decision.
    pub ceiling_headroom: Option<(i128, i128)>,
}

#[derive(Clone, Debug)]
pub struct RolloverRow {
    pub anchor: RolloverAnchorView,
    pub state: RolloverState,
    pub boundary_assessment: Option<MovementCeilingView>,
    /// Later intervals are retained, but cannot establish the July 1 decision.
    pub later_assessments: Vec<MovementCeilingView>,
    pub deltas: Option<RolloverRateDeltas>,
}

/// A movement absent from this declared baseline, not proof that the movement
/// was newly created or that the declared inventory covered all existing rates.
#[derive(Clone, Debug)]
pub struct RolloverEntrant {
    pub grain: RolloverGrain,
    pub assessments: Vec<MovementCeilingView>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RolloverCoverage {
    pub declared_baseline: usize,
    pub assessed_at_boundary: usize,
    pub missing_at_boundary: usize,
    pub baseline_with_later_evidence: usize,
    pub new_to_declared_inventory: usize,
}

#[derive(Clone, Debug)]
pub struct RolloverView {
    pub inventory: RolloverInventoryView,
    /// Common rule-evaluation time of every supplied assessment. It may precede
    /// the knowledge cut for an explicitly retrospective evaluation. No supplied
    /// assessments means no evaluated population decision, hence None.
    pub evaluated_at: Option<Instant>,
    pub rows: Vec<RolloverRow>,
    pub entrants: Vec<RolloverEntrant>,
    pub coverage: RolloverCoverage,
    pub fingerprint: Digest,
}
impl RolloverView {
    pub const fn status(&self) -> &'static str { "screen-only" }
    pub const fn population_scope(&self) -> &'static str { "declared-inventory-only" }
    pub fn require_assured(&self) -> Result<(), RolloverError> { Err(RolloverError::ScreenOnly) }

    /// Mathematical checks on all supplied assessments. A missing baseline
    /// decision refuses even if every supplied filing passes its own check.
    /// This does not establish inventory completeness or tariff effectiveness.
    pub fn require_ceiling_rules(&self) -> Result<(), RolloverError> {
        if self.coverage.missing_at_boundary != 0 { return Err(RolloverError::Incomplete); }
        for row in &self.rows {
            for assessment in row.boundary_assessment.iter().chain(&row.later_assessments) {
                assessment.require_ceiling_rules()?;
            }
        }
        for entrant in &self.entrants {
            for assessment in &entrant.assessments { assessment.require_ceiling_rules()?; }
        }
        Ok(())
    }
}

#[derive(Clone)]
pub struct Rollover {
    inventory: RolloverInventory,
    assessments: Vec<MovementCeiling>,
    view: RolloverView,
}
impl fmt::Debug for Rollover {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Rollover").finish_non_exhaustive()
    }
}
impl Rollover {
    pub fn project(&self, context: &ViewContext<'_>)
        -> Result<Projected<Result<RolloverView, RolloverError>>, ClaimError> {
        project(&self.inventory.spec, &self.assessments, context, || Ok(self.view.clone()))
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum RolloverError {
    Invalid(&'static str),
    Incompatible(&'static str),
    Incomplete,
    InternalOnly,
    ScreenOnly,
    Movement(MovementError),
}
impl From<MovementError> for RolloverError {
    fn from(error: MovementError) -> Self { Self::Movement(error) }
}
impl From<RecordError> for RolloverError {
    fn from(error: RecordError) -> Self { Self::Movement(error.into()) }
}
impl From<CeilingError> for RolloverError {
    fn from(error: CeilingError) -> Self { Self::Movement(error.into()) }
}
impl RolloverError {
    pub fn refusal_code(&self) -> Option<u16> {
        match self {
            Self::Incompatible(_) => Some(103),
            Self::InternalOnly => Some(380),
            Self::Movement(error) => error.refusal_code(),
            Self::Invalid(_) | Self::Incomplete | Self::ScreenOnly => None,
        }
    }
}
impl fmt::Display for RolloverError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(reason) => write!(f, "invalid rollover inventory: {reason}"),
            Self::Incompatible(reason) => write!(f, "103 incompatible rollover evidence: {reason}"),
            Self::Incomplete => f.write_str("rollover decision unavailable for a declared baseline movement"),
            Self::InternalOnly => f.write_str("380 LaneDowngrade: internal rollover diagnostic"),
            Self::ScreenOnly => f.write_str("screen-only: no independent rollover qualification"),
            Self::Movement(error) => error.fmt(f),
        }
    }
}
impl std::error::Error for RolloverError {}

pub fn freeze_rollover_inventory(spec: &RolloverInventorySpec, context: &ViewContext<'_>)
    -> Result<Projected<Result<RolloverInventory, RolloverError>>, ClaimError> {
    project(spec, &[], context, || freeze(spec))
}

pub fn reconcile_rollover(inventory: &RolloverInventory, assessments: &[MovementCeiling],
    context: &ViewContext<'_>)
    -> Result<Projected<Result<Rollover, RolloverError>>, ClaimError> {
    project(&inventory.spec, assessments, context, || reconcile(inventory, assessments))
}

fn project<T>(spec: &RolloverInventorySpec, assessments: &[MovementCeiling],
    context: &ViewContext<'_>, calculation: impl FnOnce() -> Result<T, RolloverError>)
    -> Result<Projected<Result<T, RolloverError>>, ClaimError> {
    if spec.anchors.len() > MAX_ANCHORS || assessments.len() > MAX_ASSESSMENTS {
        return Ok(Projected::NotFound);
    }
    let mut selections = Vec::<&LegalIntervalSelection>::new();
    let mut segments = 0_usize;
    // Bound each source family before allocating an aggregate vector. Each
    // constructed MovementCeiling already enforces its own smaller source bound.
    let inventory_count = spec.anchors.iter().try_fold(0_usize, |count, anchor|
        count.checked_add(anchor.basis.sources.len())?.checked_add(2));
    if inventory_count.is_none_or(|count| count > MAX_SELECTIONS) {
        return Ok(Projected::NotFound);
    }
    for anchor in &spec.anchors {
        for selection in anchor.basis.sources.iter()
            .chain([&anchor.prior_ceiling.selection, &anchor.filed_rate.selection]) {
            segments = segments.saturating_add(selection.segments().len());
            selections.push(selection);
        }
    }
    let mut restrictions = vec![&spec.admission.restrictions];
    let Ok(internal) = Label::new([Restriction::Internal]) else { return Ok(Projected::NotFound); };
    let Ok(mut sender) = spec.sender.join(&internal) else { return Ok(Projected::NotFound); };
    for assessment in assessments {
        let inputs = assessment.source_selections();
        if selections.len().checked_add(inputs.len()).is_none_or(|count| count > MAX_SELECTIONS) {
            return Ok(Projected::NotFound);
        }
        for selection in inputs {
            segments = segments.saturating_add(selection.segments().len());
            selections.push(selection);
        }
        restrictions.extend(assessment.admission_restrictions());
        let Ok(joined) = sender.join(assessment.sender()) else { return Ok(Projected::NotFound); };
        sender = joined;
    }
    if segments > MAX_SEGMENTS { return Ok(Projected::NotFound); }
    project_legal_calculation(&spec.world, &selections, &restrictions, &sender, context, || {
        if !matches!(context.usage.venue, DisclosureVenue::Internal(_))
            || matches!(context.viewer.recipient(), Recipient::Public) {
            return Err(RolloverError::InternalOnly);
        }
        calculation()
    })
}

fn freeze(spec: &RolloverInventorySpec) -> Result<RolloverInventory, RolloverError> {
    if spec.cut.sequence() == 0 { return Err(RolloverError::Invalid("empty knowledge cut")); }
    let cid = spec.carrier.as_str().as_bytes();
    if cid.len() < 2 || cid[0] != b'C' || !cid[1..].iter().all(u8::is_ascii_digit) {
        return Err(RolloverError::Invalid("carrier must be an exact FERC CID"));
    }
    let admission = check_admission(&spec.admission, &spec.cut)?;
    let boundary = index_period(spec.index_year, spec.reporting_utc_offset_seconds)?.start();
    let mut rows = BTreeMap::new();
    for anchor in &spec.anchors {
        let movement = anchor.basis.handoff.movement();
        if anchor.basis.handoff.world() != &spec.world || movement.carrier != spec.carrier.as_str()
            || movement.effective.end_unix_seconds() != boundary.unix_seconds()
            || movement.effective.start_unix_seconds() >= boundary.unix_seconds() {
            return Err(RolloverError::Incompatible("baseline world, carrier or pre-rollover interval"));
        }
        if check_basis(&anchor.basis, &spec.cut)? != RateBasisKind::Index {
            return Err(RolloverError::Incompatible("baseline movement is not supported operative index basis"));
        }
        let ceiling = read_price(&anchor.prior_ceiling, movement, &spec.world,
            &spec.cut, PriceRole::PriorCeiling)?;
        let rate = read_price(&anchor.filed_rate, movement, &spec.world,
            &spec.cut, PriceRole::PriorRate)?;
        ceiling.amount().checked_cmp(rate.amount())?;
        let view = RolloverAnchorView {
            movement: movement.clone(), prior_ceiling: ceiling.amount().clone(),
            filed_rate: rate.amount().clone(), basis_fingerprint: anchor.basis.handoff.fingerprint(),
            ceiling_selection: anchor.prior_ceiling.selection.fingerprint(),
            rate_selection: anchor.filed_rate.selection.fingerprint(),
            fingerprint: identity::anchor(anchor),
        };
        if rows.insert(RolloverGrain::from(movement), view).is_some() {
            return Err(RolloverError::Invalid("duplicate baseline movement"));
        }
    }
    let grains: Vec<_> = rows.keys().collect();
    let mut comparisons = 0_usize;
    for (index, left) in grains.iter().enumerate() {
        for right in &grains[index + 1..] {
            // Grain order begins with these three fields, so each endpoint
            // group is contiguous. Do not spend quadratic work on unrelated
            // movements or exhaust the ambiguity budget on a large carrier.
            if endpoints(left) != endpoints(right) { break; }
            scope_budget(&mut comparisons)?;
            if potentially_same_movement(left, right) {
                return Err(RolloverError::Invalid("overlapping or ambiguous baseline movement scopes"));
            }
        }
    }
    let view = RolloverInventoryView {
        population: spec.population.clone(), carrier: spec.carrier.clone(), index_year: spec.index_year,
        reporting_utc_offset_seconds: spec.reporting_utc_offset_seconds, boundary, cut: spec.cut.clone(),
        timing: if spec.cut.at() < boundary { InventoryTiming::BeforeRolloverAtCut }
            else { InventoryTiming::RetrospectiveAtCut },
        anchors: rows.into_values().collect(),
        fingerprint: identity::inventory(spec, admission),
    };
    Ok(RolloverInventory { spec: spec.clone(), view })
}

fn scope_budget(comparisons: &mut usize) -> Result<(), RolloverError> {
    *comparisons += 1;
    if *comparisons > MAX_SCOPE_COMPARISONS {
        return Err(RolloverError::Invalid("movement scope comparison bound"));
    }
    Ok(())
}

fn potentially_same_movement(left: &RolloverGrain, right: &RolloverGrain) -> bool {
    if endpoints(left) != endpoints(right) { return false; }
    let service_overlaps = match (&left.service_or_tariff_item, &right.service_or_tariff_item) {
        (RateBasisService::Service(a), RateBasisService::Service(b))
        | (RateBasisService::TariffItem(a), RateBasisService::TariffItem(b)) => a == b,
        _ => true, // An owner-supplied service name is not an item-equivalence map.
    };
    let customers_overlap = match (&left.customer_scope, &right.customer_scope) {
        (RateBasisCustomerScope::Specific(a), RateBasisCustomerScope::Specific(b)) => a == b,
        _ => true,
    };
    service_overlaps && customers_overlap
}

fn endpoints(grain: &RolloverGrain) -> (&str, &str, &str) {
    (&grain.carrier, &grain.origin, &grain.destination)
}

fn seed_matches(anchor: &RolloverAnchor, assessment: &MovementCeiling) -> bool {
    match assessment.seed() {
        MovementCeilingSeed::Indexed { previous_basis, prior_ceiling, prior_rate } =>
            identity::basis(&anchor.basis) == identity::basis(previous_basis)
                && identity::price(&anchor.prior_ceiling) == identity::price(prior_ceiling)
                && identity::price(&anchor.filed_rate) == identity::price(prior_rate),
        _ => false,
    }
}

fn reconcile(inventory: &RolloverInventory, assessments: &[MovementCeiling])
    -> Result<Rollover, RolloverError> {
    let spec = &inventory.spec;
    let boundary = inventory.view.boundary;
    let evaluated_at = assessments.first().map(|assessment| assessment.validated_view().evaluated_at);
    if assessments.iter().any(|assessment|
        Some(assessment.validated_view().evaluated_at) != evaluated_at) {
        return Err(RolloverError::Incompatible("mixed rule-evaluation times in one rollover population"));
    }
    let mut groups: BTreeMap<RolloverGrain, Vec<&MovementCeiling>> = BTreeMap::new();
    for assessment in assessments {
        let view = assessment.validated_view();
        if view.cut != spec.cut || view.index_year != spec.index_year
            || view.movement.carrier != spec.carrier.as_str()
            || assessment.reporting_utc_offset_seconds() != spec.reporting_utc_offset_seconds {
            return Err(RolloverError::Incompatible("assessment carrier, year, cut or reporting offset"));
        }
        groups.entry(RolloverGrain::from(&view.movement)).or_default().push(assessment);
    }
    for group in groups.values_mut() {
        group.sort_by_key(|assessment| {
            let movement = &assessment.validated_view().movement;
            (movement.effective.start_unix_seconds(), movement.effective.end_unix_seconds())
        });
        for pair in group.windows(2) {
            if pair[0].validated_view().movement.effective.end_unix_seconds()
                > pair[1].validated_view().movement.effective.start_unix_seconds() {
                return Err(RolloverError::Invalid("duplicate or overlapping current movement intervals"));
            }
        }
    }
    let current_grains: Vec<_> = groups.keys().collect();
    let baseline_grains: BTreeMap<_, _> = spec.anchors.iter()
        .map(|anchor| (RolloverGrain::from(anchor.basis.handoff.movement()), anchor)).collect();
    let mut baselines_by_endpoints = BTreeMap::<_, Vec<&RolloverGrain>>::new();
    for baseline in baseline_grains.keys() {
        baselines_by_endpoints.entry(endpoints(baseline)).or_default().push(baseline);
    }
    let mut comparisons = 0_usize;
    for (index, left) in current_grains.iter().enumerate() {
        for right in &current_grains[index + 1..] {
            if endpoints(left) != endpoints(right) { break; }
            scope_budget(&mut comparisons)?;
            if potentially_same_movement(left, right) {
                return Err(RolloverError::Incompatible("ambiguous current movement scopes"));
            }
        }
        if let Some(baselines) = baselines_by_endpoints.get(&endpoints(left)) {
            for baseline in baselines {
                scope_budget(&mut comparisons)?;
                if left != baseline && potentially_same_movement(left, baseline) {
                    return Err(RolloverError::Incompatible("ambiguous baseline-to-current movement join"));
                }
            }
        }
    }
    let mut rows = Vec::with_capacity(inventory.view.anchors.len());
    let mut assessed_at_boundary = 0;
    let mut baseline_with_later_evidence = 0;
    for anchor_view in &inventory.view.anchors {
        let key = RolloverGrain::from(&anchor_view.movement);
        let group = groups.remove(&key).unwrap_or_default();
        let first = group.first().copied().filter(|assessment|
            assessment.validated_view().movement.effective.start_unix_seconds() == boundary.unix_seconds());
        if let Some(first) = first {
            if !seed_matches(baseline_grains[&key], first) {
                return Err(RolloverError::Incompatible("current assessment substituted the anchored prior sources"));
            }
            assessed_at_boundary += 1;
        }
        let later: Vec<_> = group.iter().filter(|assessment|
            assessment.validated_view().movement.effective.start_unix_seconds() > boundary.unix_seconds())
            .map(|assessment| assessment.validated_view().clone()).collect();
        if !later.is_empty() { baseline_with_later_evidence += 1; }
        let boundary_assessment = first.map(|assessment| assessment.validated_view().clone());
        let state = boundary_assessment.as_ref().map_or(
            RolloverState::Undecidable(RolloverUndecidable::MissingBoundaryAssessment), rollover_state);
        let deltas = boundary_assessment.as_ref().map(|view| deltas(anchor_view, view)).transpose()?;
        rows.push(RolloverRow { anchor: anchor_view.clone(), state, boundary_assessment,
            later_assessments: later, deltas });
    }
    let entrants: Vec<_> = groups.into_iter().map(|(grain, group)| RolloverEntrant {
        grain, assessments: group.iter().map(|assessment| assessment.validated_view().clone()).collect(),
    }).collect();
    let coverage = RolloverCoverage {
        declared_baseline: rows.len(), assessed_at_boundary,
        missing_at_boundary: rows.len() - assessed_at_boundary, baseline_with_later_evidence,
        new_to_declared_inventory: entrants.len(),
    };
    let view = RolloverView {
        inventory: inventory.view.clone(), evaluated_at, rows, entrants, coverage,
        fingerprint: identity::reconciliation(inventory.view.fingerprint, assessments),
    };
    Ok(Rollover { inventory: inventory.clone(), assessments: assessments.to_vec(), view })
}

fn rollover_state(view: &MovementCeilingView) -> RolloverState {
    if view.comparison == CeilingComparison::RoundingTie {
        return RolloverState::Undecidable(RolloverUndecidable::RoundingTie);
    }
    match view.change {
        MovementChange::Increase => RolloverState::Increase,
        MovementChange::Unchanged => RolloverState::Unchanged,
        MovementChange::DecreaseRequired => RolloverState::DecreaseRequired,
        MovementChange::DecreaseFiled => RolloverState::DecreaseFiled,
        MovementChange::ChangedBasis => RolloverState::ChangedBasis,
        // An InitialBase cannot match a frozen indexed seed.
        MovementChange::InitialBase | MovementChange::Undecidable =>
            RolloverState::Undecidable(RolloverUndecidable::MissingBoundaryAssessment),
    }
}

fn deltas(anchor: &RolloverAnchorView, current: &MovementCeilingView)
    -> Result<RolloverRateDeltas, RolloverError> {
    let difference = |rate: &CeilingCents, prior: &CeilingCents| -> Result<i128, RolloverError> {
        prior.checked_cmp(rate)?;
        rate.units().checked_sub(prior.units())
            .ok_or(RolloverError::Invalid("rate delta overflow"))
    };
    let filed_rate_change = current.proposed_rate.as_ref()
        .map(|rate| difference(rate, &anchor.filed_rate)).transpose()?;
    let bounds = |prior: &CeilingCents| current.calculation.as_ref()
        .map(|outcome| Ok::<_, RolloverError>((difference(outcome.lower(), prior)?,
            difference(outcome.upper(), prior)?))).transpose();
    Ok(RolloverRateDeltas { denominator: anchor.filed_rate.basis().clone(),
        filed_rate_change, ceiling_change: bounds(&anchor.prior_ceiling)?,
        ceiling_headroom: bounds(&anchor.filed_rate)? })
}

