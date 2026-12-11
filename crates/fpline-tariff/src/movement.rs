//! Dated movement assessment over retained legal selections (BD-079/BD-089).
//!
//! The supplied mapping admission binds movement and price roles. LegalHistory
//! owns version selection; this adapter neither classifies a tariff nor treats a
//! filed rate as a prior ceiling. Every projection rechecks all source rights.
use crate::{CeilingCents, CeilingError, CeilingOperand, CeilingOutcome, CeilingRules,
    NoticeMultiplier, SourceIdentity, ceiling};
use fpline_claim::{ClaimError, DisclosureVenue, FilingAdmission, Issuer, Label,
    LegalFactId, LegalIntervalSelection, LegalKind, LegalPayloadView, LegalStatus, LegalView,
    Projected, QueryCut, Recipient, RecordError, Restriction, ScopeId, SourceRestrictions,
    ViewContext, project_legal_calculation};
use fpline_claim::filing_calculation::{Digest, WorldId, hash};
use fpline_claim::rate_basis::{RateBasisError, RateBasisHandoff, RateBasisKind,
    RateBasisMovement, RateBasisSourceDigest};
use fpline_money::{BasisDefinition, BasisRow, LiqBasis};
use fpline_time::{CivilDate, Instant, TimeInterval};
use std::{cmp::Ordering, collections::{BTreeMap, BTreeSet}, fmt};

const MAX_MOVEMENT_SELECTIONS: usize = 8_192;
const MAX_MOVEMENT_SEGMENTS: usize = 100_000;

/// An already-classified, selected basis with the actual legal evidence cited
/// by its handoff. The enclosing admission binds the movement/interpretation.
#[derive(Clone)]
pub struct SelectedMovementBasis {
    pub handoff: RateBasisHandoff,
    pub sources: Vec<LegalIntervalSelection>,
}

/// The selected record must carry a Rate payload under this exact mapping.
/// Price roles are assigned by the request, then checked against LegalKind.
#[derive(Clone)]
pub struct SelectedTariffPrice {
    pub movement: RateBasisMovement,
    pub selection: LegalIntervalSelection,
    pub schedule: ScopeId,
    pub component: ScopeId,
    pub denominator: BasisRow,
}

/// A FERC Notice and its explicitly admitted six-decimal numeric extraction.
/// The admission owner binds the exact term to this selected notice. The adapter
/// checks that binding, availability and source rights; it does not parse the
/// notice's clause or authenticate an external extraction receipt. A multiplier
/// above one is not a bounded physical fraction. Later or alternate versions
/// cannot replace the selected accession/version and knowledge cut.
#[derive(Clone)]
pub struct SelectedIndexNotice {
    pub selection: LegalIntervalSelection,
    pub accession: ScopeId,
    pub version: ScopeId,
    pub index_year: i32,
    pub multiplier: NoticeMultiplier,
    pub admission: FilingAdmission,
}

/// The initial/non-index rate is an explicit reset source. The indexed branch
/// requires an actual IndexCeiling record, separately from the prior filed rate.
#[derive(Clone)]
pub enum MovementCeilingSeed {
    Indexed {
        previous_basis: SelectedMovementBasis,
        prior_ceiling: Box<SelectedTariffPrice>,
        prior_rate: SelectedTariffPrice,
    },
    ResetFromNonIndex {
        previous_basis: SelectedMovementBasis,
        prior_rate: SelectedTariffPrice,
    },
    InitialRate { rate: SelectedTariffPrice },
}

#[derive(Clone)]
pub struct MovementCeilingSpec {
    pub basis: SelectedMovementBasis,
    pub seed: MovementCeilingSeed,
    pub proposed_rate: Option<SelectedTariffPrice>,
    pub grandfathered_floor: Option<SelectedTariffPrice>,
    pub notice: Option<SelectedIndexNotice>,
    pub index_year: i32,
    pub reporting_utc_offset_seconds: i32,
    pub evaluated_at: Instant,
    pub admission: FilingAdmission,
    pub rules: CeilingRules,
    pub sender: Label,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum MovementError {
    Invalid(&'static str),
    Basis(RateBasisError),
    Ceiling(CeilingError),
    Record(RecordError),
    NoticeVintageUnspecified,
    AvailabilityLookahead,
    InternalOnly,
    OilCeilingBreach,
    MissedIndexDecrease,
    ScreenOnly,
}
impl From<RecordError> for MovementError { fn from(e: RecordError) -> Self { Self::Record(e) } }
impl From<RateBasisError> for MovementError { fn from(e: RateBasisError) -> Self { Self::Basis(e) } }
impl From<CeilingError> for MovementError { fn from(e: CeilingError) -> Self { Self::Ceiling(e) } }
impl MovementError {
    pub fn refusal_code(&self) -> Option<u16> {
        match self {
            Self::Basis(e) => e.refusal_code(), Self::Ceiling(e) => e.refusal_code(),
            Self::Record(e) => e.refusal_code(), Self::NoticeVintageUnspecified => Some(221),
            Self::AvailabilityLookahead => Some(208), Self::InternalOnly => Some(380),
            Self::OilCeilingBreach => Some(706), Self::MissedIndexDecrease => Some(707),
            _ => None,
        }
    }
}
impl fmt::Display for MovementError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(s) => write!(f, "invalid movement ceiling input: {s}"),
            Self::Basis(e) => e.fmt(f), Self::Ceiling(e) => e.fmt(f), Self::Record(e) => e.fmt(f),
            Self::NoticeVintageUnspecified => f.write_str("221 VintageUnspecified: applicable notice missing"),
            Self::AvailabilityLookahead => f.write_str("208 AvailabilityLookahead"),
            Self::InternalOnly => f.write_str("380 LaneDowngrade: internal movement receipt"),
            Self::OilCeilingBreach => f.write_str("706 OilCeilingBreach"),
            Self::MissedIndexDecrease => f.write_str("707 MissedIndexDecrease"),
            Self::ScreenOnly => f.write_str("screen-only: production qualification unavailable"),
        }
    }
}
impl std::error::Error for MovementError {}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CeilingComparison { WithinCeiling, AboveCeiling, RoundingTie, NotIndexed }
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MovementChange { Increase, Unchanged, DecreaseRequired, DecreaseFiled, ChangedBasis, InitialBase, Undecidable }
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DecreaseDisposition {
    NotRequired,
    Required { due: Instant },
    Filed { effective: Instant, due: Instant, on_time: bool },
    Missing { due: Instant },
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MovementLegalStatus {
    pub fact: LegalFactId,
    pub interval: TimeInterval,
    pub status: LegalStatus,
    pub refund_conditions: BTreeSet<ScopeId>,
}

/// An authorized diagnostic. Prior ceiling and prior filed rate remain distinct.
/// No rate-effectiveness, enforcement or independent assurance flag is supplied.
#[derive(Clone, Debug)]
pub struct MovementCeilingView {
    pub movement: RateBasisMovement,
    /// Native legal authority cut. Source-backed callers retain their separate
    /// interpretation cut below rather than rebasing its sequence into REG.
    pub cut: QueryCut,
    pub interpretation_cut: QueryCut,
    pub basis: RateBasisKind,
    pub index_year: i32,
    pub evaluated_at: Instant,
    pub prior_ceiling: Option<CeilingCents>,
    pub prior_filed_rate: Option<CeilingCents>,
    pub proposed_rate: Option<CeilingCents>,
    pub reset_base: Option<CeilingCents>,
    pub grandfathered_floor: Option<CeilingCents>,
    pub calculation: Option<CeilingOutcome>,
    pub comparison: CeilingComparison,
    pub change: MovementChange,
    pub decrease: DecreaseDisposition,
    pub legal_statuses: Vec<MovementLegalStatus>,
    pub fingerprint: Digest,
}
impl MovementCeilingView {
    pub const fn status(&self) -> &'static str { "screen-only" }
    pub fn require_assured(&self) -> Result<(), MovementError> { Err(MovementError::ScreenOnly) }
    /// Mathematical rule checks only; this is not an authorization to charge.
    pub fn require_ceiling_rules(&self) -> Result<(), MovementError> {
        if matches!(self.comparison, CeilingComparison::RoundingTie) {
            return Err(CeilingError::RoundingTie.into());
        }
        if matches!(self.decrease, DecreaseDisposition::Missing { .. })
            || matches!(self.decrease, DecreaseDisposition::Filed { due, on_time: false, .. }
                if self.evaluated_at >= due) {
            return Err(MovementError::MissedIndexDecrease);
        }
        if self.comparison == CeilingComparison::AboveCeiling { return Err(MovementError::OilCeilingBreach); }
        Ok(())
    }
}

#[derive(Clone)]
pub struct MovementCeiling {
    spec: MovementCeilingSpec,
    view: MovementCeilingView,
}
impl fmt::Debug for MovementCeiling {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MovementCeiling").finish_non_exhaustive()
    }
}
impl MovementCeiling {
    // Only inspect this view inside the consuming calculation's aggregate guard.
    // An earlier movement projection is not a continuing disclosure grant.
    pub(crate) fn validated_view(&self) -> &MovementCeilingView { &self.view }
    pub(crate) fn source_selections(&self) -> Vec<&LegalIntervalSelection> { selections(&self.spec) }
    pub(crate) fn admission_restrictions(&self) -> Vec<&SourceRestrictions> {
        let mut sources = vec![&self.spec.admission.restrictions];
        if let Some(notice) = &self.spec.notice { sources.push(&notice.admission.restrictions); }
        sources
    }
    pub(crate) fn sender(&self) -> &Label { &self.spec.sender }
    pub(crate) fn reporting_utc_offset_seconds(&self) -> i32 { self.spec.reporting_utc_offset_seconds }
    // Read only inside an aggregate current-disclosure guard. A rollover must
    // bind these actual prior sources, not merely equal copied price amounts.
    pub(crate) fn seed(&self) -> &MovementCeilingSeed { &self.spec.seed }

    pub fn project(&self, context: &ViewContext<'_>)
        -> Result<Projected<Result<MovementCeilingView, MovementError>>, ClaimError> {
        project(&self.spec, context, || Ok(self.view.clone()))
    }
}

pub fn assess_movement(spec: &MovementCeilingSpec, context: &ViewContext<'_>)
    -> Result<Projected<Result<MovementCeiling, MovementError>>, ClaimError> {
    project(spec, context, || calculate(spec, None))
}

/// Source-backed movement assessment with an independent owner-interpretation
/// sequence. Every legal selection and basis handoff keeps its native REG cut;
/// the mapping and notice-extraction admissions are checked against FIL. Both
/// cuts must identify the same retained anchor and decision time. Capture
/// references are verified by the source adapter against their native heads.
pub fn assess_movement_at(
    spec: &MovementCeilingSpec, interpretation_cut: &QueryCut, context: &ViewContext<'_>,
) -> Result<Projected<Result<MovementCeiling, MovementError>>, ClaimError> {
    project(spec, context, || calculate(spec, Some(interpretation_cut)))
}

fn selections(spec: &MovementCeilingSpec) -> Vec<&LegalIntervalSelection> {
    let mut out: Vec<_> = spec.basis.sources.iter().collect();
    match &spec.seed {
        MovementCeilingSeed::Indexed { previous_basis, prior_ceiling, prior_rate } => {
            out.extend(previous_basis.sources.iter()); out.push(&prior_ceiling.selection); out.push(&prior_rate.selection);
        }
        MovementCeilingSeed::ResetFromNonIndex { previous_basis, prior_rate } => {
            out.extend(previous_basis.sources.iter()); out.push(&prior_rate.selection);
        }
        MovementCeilingSeed::InitialRate { rate } => out.push(&rate.selection),
    }
    for input in [&spec.proposed_rate, &spec.grandfathered_floor].into_iter().flatten() { out.push(&input.selection); }
    if let Some(notice) = &spec.notice { out.push(&notice.selection); }
    out
}
fn selection_count(spec: &MovementCeilingSpec) -> Option<usize> {
    let seed = match &spec.seed {
        MovementCeilingSeed::Indexed { previous_basis, .. } => previous_basis.sources.len().checked_add(2)?,
        MovementCeilingSeed::ResetFromNonIndex { previous_basis, .. } => previous_basis.sources.len().checked_add(1)?,
        MovementCeilingSeed::InitialRate { .. } => 1,
    };
    spec.basis.sources.len().checked_add(seed)?
        .checked_add(usize::from(spec.proposed_rate.is_some()))?
        .checked_add(usize::from(spec.grandfathered_floor.is_some()))?
        .checked_add(usize::from(spec.notice.is_some()))
}
fn project<T>(spec: &MovementCeilingSpec, context: &ViewContext<'_>, f: impl FnOnce() -> Result<T, MovementError>)
    -> Result<Projected<Result<T, MovementError>>, ClaimError> {
    if selection_count(spec).is_none_or(|count| count > MAX_MOVEMENT_SELECTIONS) {
        return Ok(Projected::NotFound);
    }
    let inputs = selections(spec);
    if inputs.iter().try_fold(0_usize, |count, selection| count.checked_add(selection.segments().len()))
        .is_none_or(|count| count > MAX_MOVEMENT_SEGMENTS) { return Ok(Projected::NotFound); }
    let mut admissions = vec![&spec.admission.restrictions];
    if let Some(notice) = &spec.notice { admissions.push(&notice.admission.restrictions); }
    let sender = spec.sender.join(&Label::new([Restriction::Internal])?)?;
    project_legal_calculation(spec.basis.handoff.world(), &inputs, &admissions, &sender, context, || {
        if !matches!(context.usage.venue, DisclosureVenue::Internal(_))
            || matches!(context.viewer.recipient(), Recipient::Public) { return Err(MovementError::InternalOnly); }
        f()
    })
}

/// July 1 through the following July 1, under an explicitly supplied offset.
pub fn index_period(year: i32, offset: i32) -> Result<TimeInterval, MovementError> {
    if !(1..=9998).contains(&year) || !(-50_400..=50_400).contains(&offset) || offset % 60 != 0 {
        return Err(MovementError::Invalid("index year or fixed UTC offset"));
    }
    let endpoint = |year| CivilDate::new(year, 7, 1)
        .and_then(|date| Instant::from_utc(date, 0, 0, 0))
        .and_then(|at| at.checked_add_seconds(-i64::from(offset)))
        .map_err(|_| MovementError::Invalid("index period endpoint"));
    TimeInterval::new(endpoint(year)?, endpoint(year + 1)?)
        .map_err(|_| MovementError::Invalid("index period"))
}
fn interval(movement: &RateBasisMovement) -> Result<TimeInterval, MovementError> {
    TimeInterval::new(Instant::from_unix_seconds(movement.effective.start_unix_seconds()),
        Instant::from_unix_seconds(movement.effective.end_unix_seconds()))
        .map_err(|_| MovementError::Invalid("movement effective interval"))
}
fn same_movement(a: &RateBasisMovement, b: &RateBasisMovement) -> bool {
    a.carrier == b.carrier && a.origin == b.origin && a.destination == b.destination
        && a.service_or_tariff_item == b.service_or_tariff_item && a.customer_scope == b.customer_scope
}
fn matches_cut(handoff: &RateBasisHandoff, cut: &QueryCut) -> bool {
    handoff.cut().anchor == *cut.anchor() && handoff.cut().sequence == cut.sequence()
        && handoff.cut().at_unix_seconds == cut.at().unix_seconds()
}
fn check_selection(selection: &LegalIntervalSelection, world: &WorldId, cut: &QueryCut,
    span: TimeInterval) -> Result<(), MovementError> {
    if selection.world() != world || selection.cut() != cut || selection.interval() != span {
        return Err(MovementError::Invalid("selection world, cut or effective interval differs"));
    }
    Ok(())
}

pub(crate) fn check_basis(input: &SelectedMovementBasis, cut: &QueryCut) -> Result<RateBasisKind, MovementError> {
    let handoff = &input.handoff;
    let kind = handoff.require_operative()?;
    if !matches_cut(handoff, cut) { return Err(MovementError::Invalid("basis knowledge cut")); }
    let span = interval(handoff.movement())?;
    if input.sources.is_empty() { return Err(RateBasisError::RateBasisJoinMissing.into()); }
    let mut selected: BTreeMap<String, (&LegalView, Digest)> = BTreeMap::new();
    for selection in &input.sources {
        check_selection(selection, handoff.world(), cut, span)?;
        for segment in selection.segments() {
            let view = segment.view();
            if !view.status().operative() { return Err(RecordError::LegalStatusInsufficient.into()); }
            let witness = view.status_witness()?.receipt;
            let id = view.id().to_string();
            // The content identity binds the immutable body. Distinct selected
            // witnesses for that identity cannot be collapsed into one citation.
            if let Some((_, previous_witness)) = selected.get(&id) {
                if *previous_witness != witness {
                    return Err(MovementError::Invalid("basis identity has conflicting selected witnesses"));
                }
            } else { selected.insert(id, (view, witness)); }
        }
    }
    let mut cited = BTreeSet::new();
    for evidence in handoff.evidence() {
        let authority = evidence.authority.as_ref().ok_or(RateBasisError::RateBasisJoinMissing)?;
        let (view, witness) = selected.get(authority.fact.as_str())
            .ok_or(RateBasisError::RateBasisJoinMissing)?;
        if view.instrument().version.as_str() != evidence.source_vintage
            || evidence.locator.as_deref() != Some(view.instrument().locator.as_str()) {
            return Err(MovementError::Invalid("basis source vintage or locator"));
        }
        let source_matches = match &evidence.source_digest {
            RateBasisSourceDigest::Sha256(bytes) => view.provenance().sources.iter().any(|s| s.as_bytes() == bytes),
            RateBasisSourceDigest::Blake3(digest) => *digest == view.id().digest(),
        };
        if !source_matches || *witness != evidence.receipt_digest {
            return Err(MovementError::Invalid("basis source or status witness differs"));
        }
        cited.insert(authority.fact.as_str());
    }
    // Every segment was checked above; every distinct immutable fact must have
    // its own matching citation, including a change inside the selected interval.
    if selected.keys().any(|id| !cited.contains(id.as_str())) {
        return Err(RateBasisError::RateBasisJoinMissing.into());
    }
    Ok(kind)
}

#[derive(Clone, Copy)]
pub(crate) enum PriceRole { PriorCeiling, PriorRate, ProposedRate, InitialRate, GrandfatheredFloor }
pub(crate) fn read_price(input: &SelectedTariffPrice, movement: &RateBasisMovement, world: &WorldId,
    cut: &QueryCut, role: PriceRole) -> Result<CeilingOperand, MovementError> {
    if &input.movement != movement { return Err(MovementError::Invalid("price movement grain")); }
    check_selection(&input.selection, world, cut, interval(movement)?)?;
    let mut amount: Option<CeilingCents> = None;
    for segment in input.selection.segments() {
        let view = segment.view();
        let kind_ok = match role {
            PriceRole::PriorCeiling => view.kind() == LegalKind::IndexCeiling,
            PriceRole::GrandfatheredFloor => matches!(view.kind(), LegalKind::Order | LegalKind::IndexCeiling),
            _ => matches!(view.kind(), LegalKind::RateComponent | LegalKind::TariffRecord),
        };
        if !kind_ok { return Err(MovementError::Invalid("legal price role")); }
        if !view.status().operative()
            && !(matches!(role, PriceRole::ProposedRate) && view.status() == LegalStatus::Filed) {
            return Err(RecordError::LegalStatusInsufficient.into());
        }
        if !matches!(view.issuer(), Issuer::Transporter(cid) if cid.as_str() == movement.carrier)
            && !(matches!(role, PriceRole::GrandfatheredFloor) && view.issuer() == &Issuer::Ferc) {
            return Err(MovementError::Invalid("price issuer does not match movement"));
        }
        let LegalPayloadView::Rate { schedule, component, value, .. } = view.payload() else {
            return Err(MovementError::Invalid("price selection has no rate payload"));
        };
        if schedule != &input.schedule || component != &input.component {
            return Err(MovementError::Invalid("unbound rate schedule or component"));
        }
        let current = CeilingCents::from_price(value.clone(), input.denominator.clone())?;
        if let Some(previous) = &amount {
            if previous.checked_cmp(&current)? != Ordering::Equal {
                return Err(MovementError::Invalid("rate changes inside movement interval; split the movement"));
            }
        } else { amount = Some(current); }
    }
    let amount = amount.ok_or(MovementError::Invalid("empty rate selection"))?;
    Ok(CeilingOperand::new(amount, SourceIdentity::new(
        format!("{}/{}", input.schedule, input.component), input.selection.fingerprint())?))
}

fn read_notice(notice: &SelectedIndexNotice, spec: &MovementCeilingSpec, cut: &QueryCut,
    interpretation_cut: &QueryCut)
    -> Result<NoticeMultiplier, MovementError> {
    let current = spec.basis.handoff.movement();
    if notice.index_year != spec.index_year { return Err(MovementError::Invalid("notice index year")); }
    check_selection(&notice.selection, spec.basis.handoff.world(), cut, interval(current)?)?;
    check_admission(&notice.admission, interpretation_cut)?;
    if notice.multiplier.source().digest() != notice.selection.fingerprint()
        || notice.multiplier.source().reference() != format!("{}/{}", notice.accession, notice.version) {
        return Err(MovementError::Invalid("notice numeric extraction differs from selected source"));
    }
    if notice.selection.segments().is_empty() { return Err(MovementError::NoticeVintageUnspecified); }
    for segment in notice.selection.segments() {
        let view = segment.view();
        if view.kind() != LegalKind::Notice || view.issuer() != &Issuer::Ferc || !view.status().operative() {
            return Err(RecordError::LegalStatusInsufficient.into());
        }
        if view.instrument().identity != notice.accession || view.instrument().version != notice.version {
            return Err(MovementError::Invalid("notice accession or version differs"));
        }
    }
    Ok(notice.multiplier.clone())
}

pub(crate) fn check_admission(admission: &FilingAdmission, cut: &QueryCut) -> Result<Digest, MovementError> {
    let fingerprint = admission.fingerprint()?;
    if admission.sequence > cut.sequence() || !admission.available_to_decider.available_by(cut.at()) {
        return Err(MovementError::AvailabilityLookahead);
    }
    Ok(fingerprint)
}

/// A selected slice can extend into the next index year, but its source must
/// establish the immediately preceding year's base. Same-year or older source
/// bases need an explicit reset/intervening chain, which this adapter lacks.
fn check_prior_index_year(selection: &LegalIntervalSelection, year: i32, offset: i32)
    -> Result<(), MovementError> {
    let previous_year = index_period(year - 1, offset)?;
    if selection.segments().iter().any(|segment|
        !previous_year.contains(segment.view().time().effective().start()))
    {
        return Err(MovementError::Invalid(
            "index seed needs a prior-index-year effective source; same-year bases and intervening chains need explicit support",
        ));
    }
    Ok(())
}

fn calculate(spec: &MovementCeilingSpec, interpretation_cut: Option<&QueryCut>) -> Result<MovementCeiling, MovementError> {
    let handoff = &spec.basis.handoff;
    let cut = QueryCut::new(handoff.cut().anchor.clone(), handoff.cut().sequence,
        Instant::from_unix_seconds(handoff.cut().at_unix_seconds)).map_err(RecordError::from)?;
    let interpretation_cut = interpretation_cut.unwrap_or(&cut);
    if interpretation_cut.anchor() != cut.anchor() || interpretation_cut.at() != cut.at() {
        return Err(MovementError::Invalid("legal and interpretation cuts must share an anchor and decision time"));
    }
    let admission_digest = check_admission(&spec.admission, interpretation_cut)?;
    if spec.evaluated_at > cut.at() { return Err(MovementError::AvailabilityLookahead); }
    let kind = check_basis(&spec.basis, &cut)?;
    let current = handoff.movement();
    let span = interval(current)?;
    let year = index_period(spec.index_year, spec.reporting_utc_offset_seconds)?;
    if span.start() < year.start() || span.end() > year.end() {
        return Err(MovementError::Invalid("movement lies outside the specified July index year"));
    }
    let proposed = spec.proposed_rate.as_ref().map(|p| read_price(p, current, handoff.world(), &cut, PriceRole::ProposedRate)).transpose()?;
    let floor = spec.grandfathered_floor.as_ref().map(|p| read_price(p, current, handoff.world(), &cut, PriceRole::GrandfatheredFloor)).transpose()?;
    let mut prior_ceiling = None;
    let mut prior_rate = None;
    let mut reset_base = None;
    let mut initial = false;
    let mut prior_kind = None;
    let seed = match &spec.seed {
        MovementCeilingSeed::InitialRate { rate } => {
            initial = true;
            let value = read_price(rate, current, handoff.world(), &cut, PriceRole::InitialRate)?;
            if rate.selection.segments().iter().any(|segment|
                !year.contains(segment.view().time().effective().start()))
            {
                return Err(MovementError::Invalid("initial base needs a source rate established in the current index year"));
            }
            reset_base = Some(value.amount().clone()); value
        }
        MovementCeilingSeed::Indexed { previous_basis, prior_rate: rate, .. }
        | MovementCeilingSeed::ResetFromNonIndex { previous_basis, prior_rate: rate } => {
            let previous = previous_basis.handoff.movement();
            let previous_kind = check_basis(previous_basis, &cut)?;
            prior_kind = Some(previous_kind);
            if previous_basis.handoff.world() != handoff.world() || !same_movement(previous, current)
                || previous.effective.end_unix_seconds() != current.effective.start_unix_seconds() {
                return Err(MovementError::Invalid("previous movement scope or adjacent effective interval"));
            }
            let value = read_price(rate, previous, handoff.world(), &cut, PriceRole::PriorRate)?;
            prior_rate = Some(value.amount().clone());
            match &spec.seed {
                MovementCeilingSeed::Indexed { prior_ceiling: ceiling, .. } => {
                    if previous_kind != RateBasisKind::Index { return Err(MovementError::Invalid("indexed seed needs prior index basis")); }
                    let value = read_price(ceiling, previous, handoff.world(), &cut, PriceRole::PriorCeiling)?;
                    if kind == RateBasisKind::Index {
                        check_prior_index_year(&ceiling.selection, spec.index_year, spec.reporting_utc_offset_seconds)?;
                    }
                    prior_ceiling = Some(value.amount().clone()); value
                }
                _ => {
                    if previous_kind == RateBasisKind::Index { return Err(MovementError::Invalid("reset needs a non-index prior basis")); }
                    if kind == RateBasisKind::Index {
                        check_prior_index_year(&rate.selection, spec.index_year, spec.reporting_utc_offset_seconds)?;
                    }
                    reset_base = Some(value.amount().clone()); value
                }
            }
        }
    };
    // Every supplied operand retains its full physical denominator, including
    // branches that do not invoke the indexed arithmetic function.
    if let Some(previous) = &prior_rate { previous.checked_cmp(seed.amount())?; }
    for operand in [&proposed, &floor].into_iter().flatten() {
        operand.amount().checked_cmp(seed.amount())?;
    }
    let mut comparison = CeilingComparison::NotIndexed;
    let mut decrease = DecreaseDisposition::NotRequired;
    let mut change = if initial { MovementChange::InitialBase } else { MovementChange::ChangedBasis };
    let mut calculation = None;
    if initial {
        if spec.notice.is_some() || floor.is_some() || proposed.is_some() {
            return Err(MovementError::Invalid("initial base cannot consume an additional proposal, index notice or grandfathered floor"));
        }
    } else if kind != RateBasisKind::Index {
        if spec.notice.is_some() || floor.is_some() {
            return Err(MovementError::Invalid("non-index movement cannot consume an index notice or grandfathered floor"));
        }
        let base = proposed.as_ref().ok_or(MovementError::Invalid("alternate basis needs its current rate"))?;
        if spec.proposed_rate.as_ref().is_none_or(|input|
            input.selection.segments().iter().any(|segment| !segment.view().status().operative()))
        {
            return Err(RecordError::LegalStatusInsufficient.into());
        }
        reset_base = Some(base.amount().clone());
        if prior_kind == Some(kind) {
            let previous = prior_rate.as_ref().ok_or(MovementError::Invalid("continuing basis needs its prior rate"))?;
            change = match base.amount().checked_cmp(previous)? {
                Ordering::Greater => MovementChange::Increase,
                Ordering::Less => MovementChange::DecreaseFiled,
                Ordering::Equal => MovementChange::Unchanged,
            };
        }
    } else {
        let notice = spec.notice.as_ref().ok_or(MovementError::NoticeVintageUnspecified)?;
        let multiplier = read_notice(notice, spec, &cut, interpretation_cut)?;
        let outcome = ceiling::next(&seed, &multiplier, &spec.rules)?;
        let previous = prior_rate.as_ref().ok_or(MovementError::Invalid("indexed comparison requires prior filed rate"))?;
        let effective = proposed.as_ref().map_or(previous, |p| p.amount());
        // Match full physical barrel bases even if no numerical comparison is possible.
        previous.checked_cmp(outcome.lower())?;
        effective.checked_cmp(outcome.lower())?;
        if let Some(floor) = &floor { floor.amount().checked_cmp(outcome.lower())?; }
        if outcome.rounding_tie() {
            comparison = CeilingComparison::RoundingTie; change = MovementChange::Undecidable;
        } else {
            let ceiling = outcome.single_value()?;
            let limit = match &floor {
                Some(floor) if floor.amount().checked_cmp(ceiling)? == Ordering::Greater => floor.amount(),
                _ => ceiling,
            };
            let increase = effective.checked_cmp(previous)? == Ordering::Greater;
            let allowed = if increase { ceiling } else { limit };
            comparison = if effective.checked_cmp(allowed)? == Ordering::Greater {
                CeilingComparison::AboveCeiling
            } else { CeilingComparison::WithinCeiling };
            let required = previous.checked_cmp(limit)? == Ordering::Greater;
            if required {
                decrease = match (&spec.proposed_rate, &proposed) {
                    (Some(input), Some(price)) if price.amount().units() <= limit.units()
                        && input.selection.segments().iter().all(|segment| segment.view().status().operative()) => {
                        let effective = input.selection.segments().first()
                            .ok_or(MovementError::Invalid("empty proposed rate selection"))?
                            .view().time().effective().start();
                        DecreaseDisposition::Filed { effective, due: year.start(), on_time: effective <= year.start() }
                    },
                    _ if spec.evaluated_at >= year.start() => DecreaseDisposition::Missing { due: year.start() },
                    _ => DecreaseDisposition::Required { due: year.start() },
                };
                change = if matches!(decrease, DecreaseDisposition::Filed { .. }) {
                    MovementChange::DecreaseFiled
                } else { MovementChange::DecreaseRequired };
            } else if reset_base.is_none() {
                change = if increase { MovementChange::Increase }
                    else if effective.checked_cmp(previous)? == Ordering::Less { MovementChange::DecreaseFiled }
                    else { MovementChange::Unchanged };
            }
        }
        calculation = Some(outcome);
    }
    let inputs = selections(spec);
    let mut statuses = BTreeMap::new();
    for selection in &inputs {
        for segment in selection.segments() {
            let row = MovementLegalStatus { fact: segment.view().id(), interval: segment.interval(),
                status: segment.view().status(), refund_conditions: segment.view().refund_conditions().clone() };
            let key = (row.interval.start(), row.interval.end(), row.fact);
            if let Some(previous) = statuses.get(&key) {
                if previous != &row { return Err(MovementError::Invalid("conflicting selected legal status")); }
            } else { statuses.insert(key, row); }
        }
    }
    let statuses = statuses.into_values().collect();
    let mut identity = b"fpline.movement-ceiling/1\0".to_vec();
    // Bind the evaluator that produced classifications and deadline outcomes.
    identity.extend_from_slice(hash(include_bytes!("movement.rs")).as_bytes());
    identity.extend_from_slice(handoff.fingerprint().as_bytes());
    identity.extend_from_slice(admission_digest.as_bytes());
    identity.extend_from_slice(&(interpretation_cut.anchor().as_str().len() as u64).to_le_bytes());
    identity.extend_from_slice(interpretation_cut.anchor().as_str().as_bytes());
    identity.extend_from_slice(&interpretation_cut.sequence().to_le_bytes());
    identity.extend_from_slice(&interpretation_cut.at().unix_seconds().to_le_bytes());
    identity.extend_from_slice(spec.rules.fn_digest().as_bytes());
    identity.extend_from_slice(&spec.index_year.to_le_bytes());
    identity.extend_from_slice(&spec.reporting_utc_offset_seconds.to_le_bytes());
    identity.extend_from_slice(&spec.evaluated_at.unix_seconds().to_le_bytes());
    let label = spec.sender.join(&Label::new([Restriction::Internal]).map_err(RecordError::from)?)
        .map_err(RecordError::from)?;
    identity.extend_from_slice(label.digest().as_bytes());
    encode_inputs(spec, &mut identity)?;
    if let Some(result) = &calculation { identity.extend_from_slice(result.fingerprint().as_bytes()); }
    identity.extend_from_slice(b"screen-only\0");
    let view = MovementCeilingView {
        movement: current.clone(), interpretation_cut: interpretation_cut.clone(), cut,
        basis: kind, index_year: spec.index_year, evaluated_at: spec.evaluated_at,
        prior_ceiling, prior_filed_rate: prior_rate, proposed_rate: proposed.map(|p| p.amount().clone()),
        reset_base, grandfathered_floor: floor.map(|p| p.amount().clone()), calculation,
        comparison, change, decrease, legal_statuses: statuses, fingerprint: hash(&identity),
    };
    Ok(MovementCeiling { spec: spec.clone(), view })
}

fn encode_inputs(spec: &MovementCeilingSpec, out: &mut Vec<u8>) -> Result<(), MovementError> {
    fn text(out: &mut Vec<u8>, value: &str) {
        out.extend_from_slice(&(value.len() as u64).to_le_bytes()); out.extend_from_slice(value.as_bytes());
    }
    fn basis(out: &mut Vec<u8>, value: &SelectedMovementBasis) {
        out.extend_from_slice(value.handoff.fingerprint().as_bytes());
        let mut selected: Vec<_> = value.sources.iter().map(LegalIntervalSelection::fingerprint).collect();
        selected.sort(); out.extend_from_slice(&(selected.len() as u64).to_le_bytes());
        for id in selected { out.extend_from_slice(id.as_bytes()); }
    }
    fn price(out: &mut Vec<u8>, value: &SelectedTariffPrice) -> Result<(), MovementError> {
        out.extend_from_slice(value.selection.fingerprint().as_bytes());
        text(out, value.schedule.as_str()); text(out, value.component.as_str());
        text(out, value.denominator.id().as_str()); text(out, value.denominator.unit().symbol());
        out.push(match value.denominator.definition() {
            BasisDefinition::Liquid(LiqBasis::Gsv60F) => 0,
            BasisDefinition::Liquid(LiqBasis::Nsv60F) => 1,
            BasisDefinition::Liquid(LiqBasis::Gsv15C) => 2,
            BasisDefinition::Liquid(LiqBasis::Nsv15C) => 3,
            BasisDefinition::Liquid(LiqBasis::Observed) => 4,
            _ => return Err(CeilingError::BasisMismatch.into()),
        });
        text(out, value.denominator.source().reference()); out.extend_from_slice(value.denominator.source().digest().as_bytes());
        Ok(())
    }
    basis(out, &spec.basis);
    match &spec.seed {
        MovementCeilingSeed::Indexed { previous_basis, prior_ceiling, prior_rate } => {
            out.push(0); basis(out, previous_basis); price(out, prior_ceiling)?; price(out, prior_rate)?;
        }
        MovementCeilingSeed::ResetFromNonIndex { previous_basis, prior_rate } => {
            out.push(1); basis(out, previous_basis); price(out, prior_rate)?;
        }
        MovementCeilingSeed::InitialRate { rate } => { out.push(2); price(out, rate)?; }
    }
    for value in [&spec.proposed_rate, &spec.grandfathered_floor] {
        out.push(u8::from(value.is_some())); if let Some(value) = value { price(out, value)?; }
    }
    out.push(u8::from(spec.notice.is_some()));
    if let Some(notice) = &spec.notice {
        out.extend_from_slice(notice.selection.fingerprint().as_bytes());
        text(out, notice.accession.as_str()); text(out, notice.version.as_str());
        out.extend_from_slice(&notice.index_year.to_le_bytes());
        out.extend_from_slice(&notice.multiplier.mantissa().to_le_bytes());
        out.push(notice.multiplier.scale());
        text(out, notice.multiplier.source().reference());
        out.extend_from_slice(notice.multiplier.source().digest().as_bytes());
        out.extend_from_slice(notice.admission.fingerprint()?.as_bytes());
    }
    Ok(())
}
