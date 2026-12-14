//! Exact point/GasDay allocation under a selected PDA (BD-338, plan §14.6).
//!
//! The caller supplies owner-admitted inputs at a pinned knowledge cut. This
//! module checks their mutual bindings and the selected LegalFact's committed
//! terms, then prepares neutral `alc_` records. It neither authenticates an
//! external source nor posts a schedule, allocation, or `ppa` effect. In
//! particular, an exact Identity I result grants no operational authority.
mod arithmetic;
pub use arithmetic::ShareWitness;

use fpline_claim::{LegalFactId, LegalIntervalSelection, LegalKind, LegalPayloadView, LegalStatus, QueryCut, ScopeId, SourceSha256};
use fpline_core::{AllocationId, CalendarId, Digest, PointId, WorldId, hash::hash};
use fpline_formats::{QtyParts, allocation::{Allocation, AllocationMethod, AllocationParty, AllocationState,
    GasDayKey, MeasurementVintage, ReceiptRef, ScheduledQuantity}};
use fpline_registry::{DeterminismClass, Registry, ToleranceKind};
use fpline_time::{GasDay, Instant, TimeInterval};
use fpline_units::{Rational, RoundingMode};
use std::{collections::{BTreeMap, BTreeSet}, fmt};

pub const IDENTITY_TOLERANCE: &str = "TOL-ALLOCATION-EXACT";
const MAX_PARTIES: usize = 4096;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum AllocationError {
    AllocationIncomplete(&'static str), TitleUnbalanced, EditNotSupersede,
    ClosedVintageMutation, MethodNotInPda, BasisMismatch, UndeclaredUnit,
    GasDayBoundaryMismatch, ToleranceUnregistered, SourceScopeMismatch,
    AvailabilityLookahead, LegalStatusInsufficient, WorldMismatch,
    SupportMismatch, StaleAnchor, InvalidInput(&'static str), ArithmeticOverflow,
}
impl AllocationError {
    pub const fn refusal_code(&self) -> Option<u16> {
        match self {
            Self::AllocationIncomplete(_) => Some(101), Self::TitleUnbalanced => Some(102),
            Self::SupportMismatch | Self::WorldMismatch => Some(103), Self::EditNotSupersede => Some(108),
            Self::ClosedVintageMutation => Some(141), Self::MethodNotInPda => Some(145),
            Self::BasisMismatch => Some(180), Self::UndeclaredUnit => Some(184),
            Self::GasDayBoundaryMismatch => Some(186), Self::ToleranceUnregistered => Some(187),
            Self::AvailabilityLookahead => Some(208), Self::LegalStatusInsufficient => Some(222),
            Self::SourceScopeMismatch => Some(303), Self::StaleAnchor => Some(561),
            Self::InvalidInput(_) | Self::ArithmeticOverflow => None,
        }
    }
}
impl fmt::Display for AllocationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(code) = self.refusal_code() { write!(f, "FPLINE-REF-{code:03}: ")?; }
        write!(f, "{self:?}")
    }
}
impl std::error::Error for AllocationError {}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FlowDirection { Receipt, Delivery }

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WeightDeterminant { ConfirmedNomination, FinalScheduled, TheoreticalVolume, WellTest }

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum RemainderRule {
    /// Signed shares truncate toward zero. Remaining ±1 quanta go in descending
    /// absolute fractional-remainder order; ties follow the PDA party order.
    LargestRemainder,
    ResidualAccount(AllocationParty),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FixedShare { pub party: AllocationParty, pub fraction: Rational }

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PdaMethod {
    Oba { account: AllocationParty },
    ProRata { determinant: WeightDeterminant },
    /// Confirmed priority is the contract's party order. Earlier parties receive
    /// up to their committed scheduled capacity; the last takes the difference.
    Ranked,
    Swing { account: AllocationParty },
    Percentage { shares: Vec<FixedShare> },
    Theoretical { determinant: WeightDeterminant },
}
impl PdaMethod {
    fn wire_method(&self) -> AllocationMethod {
        match self {
            Self::Oba { .. } => AllocationMethod::Oba,
            Self::ProRata { .. } => AllocationMethod::ProRata,
            Self::Ranked => AllocationMethod::RankOrder,
            Self::Swing { .. } => AllocationMethod::Swing,
            // The existing S0 format's PDA method is refined by the receipt's
            // exact, LegalFact-bound contract, without inventing a wire variant.
            Self::Percentage { .. } | Self::Theoretical { .. } => AllocationMethod::Pda,
        }
    }
}

/// All allocation choices are committed by the LegalFact's `Right.terms`
/// digest. A caller cannot substitute a convenient determinant or remainder
/// account after authorization. `parties` is the contractual tie/priority order.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PdaContract {
    pub identity: ScopeId,
    pub point: PointId,
    pub calendar: CalendarId,
    pub direction: FlowDirection,
    pub component: ScopeId,
    pub quantum: QtyParts,
    pub parties: Vec<AllocationParty>,
    pub method: PdaMethod,
    pub remainder: RemainderRule,
    /// Explicit permission to own a nonzero total when every cited weight is
    /// zero. Absence refuses; it never silently picks the final party.
    pub zero_weight_residual: Option<AllocationParty>,
}
impl PdaContract {
    pub fn digest(&self) -> Result<Digest, AllocationError> {
        self.validate()?;
        let mut bytes = Canonical::new(b"FPLINE-PDA-TERMS-1");
        bytes.text(self.identity.as_str()); bytes.text(self.point.as_str()); bytes.text(self.calendar.as_str());
        bytes.tag(match self.direction { FlowDirection::Receipt => 0, FlowDirection::Delivery => 1 });
        bytes.text(self.component.as_str()); bytes.qty(&self.quantum)?;
        bytes.len(self.parties.len()); for party in &self.parties { bytes.party(party); }
        match &self.method {
            PdaMethod::Oba { account } => { bytes.tag(0); bytes.party(account); }
            PdaMethod::ProRata { determinant } => { bytes.tag(1); bytes.determinant(*determinant); }
            PdaMethod::Ranked => bytes.tag(2),
            PdaMethod::Swing { account } => { bytes.tag(3); bytes.party(account); }
            PdaMethod::Percentage { shares } => {
                bytes.tag(4);
                // Fixed shares are keyed by the PDA's order, so independently
                // presented source rows do not change the authorized terms.
                for party in &self.parties {
                    let share = shares.iter().find(|s| &s.party == party).ok_or(AllocationError::MethodNotInPda)?;
                    bytes.rational(share.fraction);
                }
            }
            PdaMethod::Theoretical { determinant } => { bytes.tag(5); bytes.determinant(*determinant); }
        }
        match &self.remainder {
            RemainderRule::LargestRemainder => bytes.tag(0),
            RemainderRule::ResidualAccount(party) => { bytes.tag(1); bytes.party(party); }
        }
        bytes.optional_party(self.zero_weight_residual.as_ref());
        Ok(hash(&bytes.0))
    }
    fn validate(&self) -> Result<(), AllocationError> {
        validate_quantity(&self.quantum)?;
        if self.quantum.mantissa <= 0 { return Err(AllocationError::BasisMismatch); }
        if self.parties.is_empty() || self.parties.len() > MAX_PARTIES {
            return Err(AllocationError::AllocationIncomplete("bounded nonempty party roster required"));
        }
        let unique: BTreeSet<_> = self.parties.iter().collect();
        if unique.len() != self.parties.len() { return Err(AllocationError::MethodNotInPda); }
        for party in &self.parties { validate_party(party)?; }
        if let RemainderRule::ResidualAccount(party) = &self.remainder { self.party_index(party)?; }
        if let Some(party) = &self.zero_weight_residual { self.party_index(party)?; }
        match &self.method {
            PdaMethod::Oba { account } => {
                self.party_index(account)?;
                if !matches!(account, AllocationParty::ObaOperatorAccount { .. })
                    || self.parties.iter().filter(|p| matches!(p, AllocationParty::ObaOperatorAccount { .. })).count() != 1 {
                    return Err(AllocationError::MethodNotInPda);
                }
            }
            PdaMethod::Swing { account } => { self.party_index(account)?; }
            PdaMethod::ProRata { determinant } if !matches!(determinant,
                WeightDeterminant::ConfirmedNomination | WeightDeterminant::FinalScheduled) => return Err(AllocationError::MethodNotInPda),
            PdaMethod::Theoretical { determinant } if !matches!(determinant,
                WeightDeterminant::TheoreticalVolume | WeightDeterminant::WellTest) => return Err(AllocationError::MethodNotInPda),
            PdaMethod::Percentage { shares } => {
                if shares.len() != self.parties.len()
                    || shares.iter().map(|s| &s.party).collect::<BTreeSet<_>>().len() != shares.len() {
                    return Err(AllocationError::MethodNotInPda);
                }
                let mut total = Rational::ZERO;
                for share in shares {
                    self.party_index(&share.party)?;
                    if share.fraction.numerator() < 0 { return Err(AllocationError::MethodNotInPda); }
                    total = total.checked_add(share.fraction).map_err(|_| AllocationError::ArithmeticOverflow)?;
                }
                if total != Rational::ONE { return Err(AllocationError::MethodNotInPda); }
            }
            _ => {}
        }
        if matches!(self.method, PdaMethod::Percentage { .. } | PdaMethod::Theoretical { .. })
            && self.remainder != RemainderRule::LargestRemainder {
            return Err(AllocationError::MethodNotInPda);
        }
        Ok(())
    }
    fn party_index(&self, party: &AllocationParty) -> Result<usize, AllocationError> {
        self.parties.iter().position(|p| p == party).ok_or(AllocationError::MethodNotInPda)
    }
}

/// A selected legal-status handoff. Its fields are private: the public boundary
/// accepts the owning LegalHistory's selected view, not a caller-written
/// `operative = true` switch. External issuer/source admission remains upstream.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PdaAuthorization {
    contract_digest: Digest, fact: LegalFactId, world: WorldId, cut: QueryCut,
    effective: TimeInterval, selected_at: Instant, selected_support: TimeInterval,
    selection_digest: Digest, status: LegalStatus,
    witness: Digest, sources: BTreeSet<SourceSha256>, refund_conditions: BTreeSet<ScopeId>,
}
impl PdaAuthorization {
    pub fn from_selected(contract: &PdaContract, selection: &LegalIntervalSelection) -> Result<Self, AllocationError> {
        // A point-selected status is insufficient: it could conceal a different
        // effective PDA later in the same GasDay. The owner must resolve the
        // entire interval, with one unchanged selected fact and witness.
        let [segment] = selection.segments() else { return Err(AllocationError::LegalStatusInsufficient); };
        if segment.interval() != selection.interval() { return Err(AllocationError::LegalStatusInsufficient); }
        let view = segment.view();
        let contract_digest = contract.digest()?;
        if !matches!(view.kind(), LegalKind::ContractTerm | LegalKind::TariffRecord | LegalKind::Order)
            || !view.status().operative() || !view.conditions().is_empty()
            || (view.status() == LegalStatus::EffectiveSubjectToRefund && view.refund_conditions().is_empty()) {
            return Err(AllocationError::LegalStatusInsufficient);
        }
        match view.payload() {
            LegalPayloadView::Right { subject, terms } if subject.as_str() == contract.point.as_str()
                && *terms == contract_digest => {}
            _ => return Err(AllocationError::MethodNotInPda),
        }
        let witness = view.status_witness().map_err(|_| AllocationError::LegalStatusInsufficient)?;
        if zero(witness.receipt) || view.provenance().sources.is_empty()
            || view.provenance().sources.iter().any(|s| s.as_bytes() == &[0; 32]) {
            return Err(AllocationError::LegalStatusInsufficient);
        }
        Ok(Self { contract_digest, fact: view.id(), world: view.world().clone(),
            cut: view.query_cut().ok_or(AllocationError::LegalStatusInsufficient)?.clone(),
            effective: view.time().effective(), selected_at: view.effective_at().ok_or(AllocationError::LegalStatusInsufficient)?,
            selected_support: selection.interval(), selection_digest: selection.fingerprint(),
            status: view.status(), witness: witness.receipt, sources: view.provenance().sources.clone(),
            refund_conditions: view.refund_conditions().clone() })
    }
    pub const fn fact(&self) -> LegalFactId { self.fact }
    pub const fn contract_digest(&self) -> Digest { self.contract_digest }
    pub fn refund_conditions(&self) -> &BTreeSet<ScopeId> { &self.refund_conditions }
    fn validate(&self, request: &AllocationRequest) -> Result<(), AllocationError> {
        if self.contract_digest != request.contract.digest()? { return Err(AllocationError::MethodNotInPda); }
        if self.world != request.context.world { return Err(AllocationError::WorldMismatch); }
        if self.cut != request.context.cut { return Err(AllocationError::StaleAnchor); }
        if self.selected_support != request.context.gas_day.span()
            || self.selected_at != request.context.gas_day.span().start()
            || !self.effective.contains_interval(request.context.gas_day.span()) {
            return Err(AllocationError::LegalStatusInsufficient);
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AllocationContext {
    pub world: WorldId,
    pub cut: QueryCut,
    pub input_anchor: Digest,
    pub gas_day: GasDay,
    pub schedule_vintage: u32,
    /// Resolved source scopes supplied by the source/custody owner. This set is
    /// checked, retained and hashed; it does not itself grant access rights.
    pub allowed_source_scopes: BTreeSet<String>,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SourceContext {
    pub world: WorldId,
    pub direction: FlowDirection,
    pub component: ScopeId,
    pub support: TimeInterval,
    pub available_at: Instant,
    pub admitted_sequence: u64,
    pub access_scope: String,
    /// Content commitment of the owner's admitted source/selection witness.
    pub admission: Digest,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SourcedMeasurement { pub record: MeasurementVintage, pub source: SourceContext }
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SourcedSchedule {
    pub party: AllocationParty, pub record: ScheduledQuantity,
    pub vintage: u32, pub source: SourceContext,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SourcedWeight {
    pub party: AllocationParty, pub determinant: WeightDeterminant,
    pub point: PointId, pub gas_day: GasDayKey, pub vintage: u32,
    pub quantity: QtyParts, pub receipt: ReceiptRef, pub source: SourceContext,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AllocationRequest {
    pub contract: PdaContract, pub context: AllocationContext,
    pub measurement: SourcedMeasurement, pub schedules: Vec<SourcedSchedule>,
    pub weights: Vec<SourcedWeight>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SourceWitness {
    pub role: &'static str, pub party: Option<AllocationParty>,
    pub content_digest: Digest, pub receipt: ReceiptRef, pub source: SourceContext,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct IdentityWitness {
    pub measured_quanta: i128, pub allocated_quanta: i128,
    pub tolerance_id: &'static str, pub registry_digest: Digest, pub tolerance_digest: Digest,
}

/// Immutable prepared result. The rows are neutral records, not admitted
/// LegalFacts or durability acknowledgements. All values are exact; Identity I
/// is independently recomputed before the receipt is returned.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AllocationReceipt {
    digest: Digest, canonical: Vec<u8>, contract: PdaContract,
    authorization: PdaAuthorization, context: AllocationContext,
    measurement: MeasurementVintage, schedules_digest: Digest,
    allocations: Vec<Allocation>, quanta: Vec<i128>, shares: Vec<ShareWitness>,
    residue_account: Option<AllocationParty>, residue_quanta: i128,
    sources: Vec<SourceWitness>, identity: IdentityWitness, predecessor: Option<Digest>,
}
impl AllocationReceipt {
    pub const fn digest(&self) -> Digest { self.digest }
    pub fn canonical_bytes(&self) -> &[u8] { &self.canonical }
    pub fn contract(&self) -> &PdaContract { &self.contract }
    pub fn authorization(&self) -> &PdaAuthorization { &self.authorization }
    pub fn context(&self) -> &AllocationContext { &self.context }
    pub fn measurement(&self) -> &MeasurementVintage { &self.measurement }
    pub fn allocations(&self) -> &[Allocation] { &self.allocations }
    pub fn quanta(&self) -> &[i128] { &self.quanta }
    pub fn shares(&self) -> &[ShareWitness] { &self.shares }
    pub fn sources(&self) -> &[SourceWitness] { &self.sources }
    pub fn identity(&self) -> &IdentityWitness { &self.identity }
    pub fn residue_account(&self) -> Option<&AllocationParty> { self.residue_account.as_ref() }
    pub const fn residue_quanta(&self) -> i128 { self.residue_quanta }
    pub const fn predecessor(&self) -> Option<Digest> { self.predecessor }
    pub fn verify_identity(&self) -> Result<(), AllocationError> {
        let measured = to_quanta(&self.measurement.measured_qty, &self.contract.quantum)?;
        let mut total = 0i128;
        if self.allocations.len() != self.contract.parties.len() || self.quanta.len() != self.allocations.len() {
            return Err(AllocationError::TitleUnbalanced);
        }
        for (index, allocation) in self.allocations.iter().enumerate() {
            if allocation.party != self.contract.parties[index] || allocation.point != self.contract.point
                || allocation.gas_day != self.measurement.gas_day || allocation.ms != self.measurement.id {
                return Err(AllocationError::SupportMismatch);
            }
            let value = to_quanta(&allocation.qty, &self.contract.quantum)?;
            if value != self.quanta[index] { return Err(AllocationError::TitleUnbalanced); }
            total = total.checked_add(value).ok_or(AllocationError::ArithmeticOverflow)?;
        }
        if total != measured || self.identity.measured_quanta != measured || self.identity.allocated_quanta != total {
            return Err(AllocationError::TitleUnbalanced);
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AllocationDelta {
    pub party: AllocationParty, pub prior: AllocationId, pub replacement: AllocationId,
    pub quanta: i128, pub quantity: QtyParts,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CorrectionReceipt {
    digest: Digest, canonical: Vec<u8>, predecessor: Digest,
    allocation: AllocationReceipt, deltas: Vec<AllocationDelta>, measured_delta_quanta: i128,
}
impl CorrectionReceipt {
    pub const fn digest(&self) -> Digest { self.digest }
    pub fn canonical_bytes(&self) -> &[u8] { &self.canonical }
    pub const fn predecessor(&self) -> Digest { self.predecessor }
    pub fn allocation(&self) -> &AllocationReceipt { &self.allocation }
    pub fn deltas(&self) -> &[AllocationDelta] { &self.deltas }
    pub const fn measured_delta_quanta(&self) -> i128 { self.measured_delta_quanta }
}

pub fn allocate(request: &AllocationRequest, authority: &PdaAuthorization, tolerances: &Registry)
    -> Result<AllocationReceipt, AllocationError> {
    calculate(request, authority, tolerances, None)
}

/// Append a v+1 correction under the original point/day/PDA and committed
/// schedule. The supplied predecessor is checked before any new output. The
/// old receipt is borrowed, never edited; exactly-once posting and late-window
/// decisions belong to the owning coordinator.
pub fn correct(
    previous: &AllocationReceipt, expected_predecessor: Digest, request: &AllocationRequest,
    authority: &PdaAuthorization, tolerances: &Registry,
) -> Result<CorrectionReceipt, AllocationError> {
    if expected_predecessor != previous.digest { return Err(AllocationError::StaleAnchor); }
    previous.verify_identity()?;
    let old_cut = &previous.context.cut;
    let new_cut = &request.context.cut;
    if new_cut.sequence() < old_cut.sequence() || new_cut.at() < old_cut.at()
        || (new_cut.anchor() == old_cut.anchor()
            && (new_cut.sequence() != old_cut.sequence() || request.context.input_anchor != previous.context.input_anchor)) {
        return Err(AllocationError::StaleAnchor);
    }
    if request.measurement.record.vintage < previous.measurement.vintage {
        return Err(AllocationError::ClosedVintageMutation);
    }
    if request.measurement.record.id == previous.measurement.id
        || request.measurement.record.vintage != previous.measurement.vintage.checked_add(1).ok_or(AllocationError::ArithmeticOverflow)? {
        return Err(AllocationError::EditNotSupersede);
    }
    if request.contract.digest()? != previous.contract.digest()? || authority.fact != previous.authorization.fact {
        return Err(AllocationError::MethodNotInPda);
    }
    if request.context.world != previous.context.world { return Err(AllocationError::WorldMismatch); }
    if request.context.gas_day != previous.context.gas_day { return Err(AllocationError::GasDayBoundaryMismatch); }
    if request.context.schedule_vintage != previous.context.schedule_vintage { return Err(AllocationError::EditNotSupersede); }
    let allocation = calculate(request, authority, tolerances, Some(previous))?;
    if allocation.schedules_digest != previous.schedules_digest { return Err(AllocationError::EditNotSupersede); }
    if allocation.identity.tolerance_digest != previous.identity.tolerance_digest {
        return Err(AllocationError::ToleranceUnregistered);
    }
    let measured_delta_quanta = allocation.identity.measured_quanta.checked_sub(previous.identity.measured_quanta)
        .ok_or(AllocationError::ArithmeticOverflow)?;
    let mut deltas = Vec::with_capacity(allocation.allocations.len());
    for (index, row) in allocation.allocations.iter().enumerate() {
        let quanta = allocation.quanta[index].checked_sub(previous.quanta[index]).ok_or(AllocationError::ArithmeticOverflow)?;
        deltas.push(AllocationDelta { party: row.party.clone(), prior: previous.allocations[index].id.clone(),
            replacement: row.id.clone(), quanta, quantity: from_quanta(quanta, &request.contract.quantum)? });
    }
    if arithmetic::sum(deltas.iter().map(|d| d.quanta))? != measured_delta_quanta {
        return Err(AllocationError::TitleUnbalanced);
    }
    let mut bytes = Canonical::new(b"FPLINE-ALLOCATION-CORRECTION-1");
    bytes.digest(previous.digest); bytes.digest(allocation.digest); bytes.integer(measured_delta_quanta);
    bytes.len(deltas.len());
    for delta in &deltas {
        bytes.party(&delta.party); bytes.text(delta.prior.as_str()); bytes.text(delta.replacement.as_str());
        bytes.integer(delta.quanta); bytes.qty(&delta.quantity)?;
    }
    Ok(CorrectionReceipt { digest: hash(&bytes.0), canonical: bytes.0, predecessor: previous.digest,
        allocation, deltas, measured_delta_quanta })
}

fn calculate(
    request: &AllocationRequest, authority: &PdaAuthorization, tolerances: &Registry,
    previous: Option<&AllocationReceipt>,
) -> Result<AllocationReceipt, AllocationError> {
    request.contract.validate()?; authority.validate(request)?;
    let contract = &request.contract; let context = &request.context;
    if zero(context.input_anchor) || context.schedule_vintage == 0
        || context.allowed_source_scopes.is_empty() {
        return Err(AllocationError::InvalidInput("anchor, schedule vintage and source scopes required"));
    }
    if contract.calendar != *context.gas_day.calendar().id() { return Err(AllocationError::GasDayBoundaryMismatch); }
    let day = gas_day_key(&context.gas_day)?;
    let tolerance = tolerances.tolerance(IDENTITY_TOLERANCE).map_err(|_| AllocationError::ToleranceUnregistered)?;
    if tolerance.kind != ToleranceKind::Absolute || tolerance.class != DeterminismClass::Exact
        || tolerance.value.numerator() != 0 {
        return Err(AllocationError::ToleranceUnregistered);
    }
    let measurement = &request.measurement.record;
    measurement.validate().map_err(map_format_error)?;
    validate_source(&request.measurement.source, context, contract)?;
    if request.measurement.source.available_at < context.gas_day.span().end() {
        return Err(AllocationError::AvailabilityLookahead);
    }
    validate_receipt(&measurement.source_receipt)?;
    if measurement.point != contract.point || measurement.gas_day != day { return Err(AllocationError::SupportMismatch); }
    if measurement.basis_ref != contract.quantum.basis { return Err(AllocationError::BasisMismatch); }
    let measured = to_quanta(&measurement.measured_qty, &contract.quantum)?;

    let mut schedule_map = BTreeMap::new(); let mut identifiers = BTreeSet::new();
    for schedule in &request.schedules {
        contract.party_index(&schedule.party)?;
        if matches!(schedule.party, AllocationParty::ObaOperatorAccount { .. })
            || schedule_map.insert(schedule.party.clone(), schedule).is_some()
            || !identifiers.insert(schedule.record.id.clone()) {
            return Err(AllocationError::AllocationIncomplete("duplicate or operator schedule"));
        }
        schedule.record.validate().map_err(map_format_error)?;
        validate_source(&schedule.source, context, contract)?;
        if schedule.record.point != contract.point || schedule.record.gas_day != day { return Err(AllocationError::SupportMismatch); }
        if schedule.vintage != context.schedule_vintage { return Err(AllocationError::EditNotSupersede); }
        if schedule.record.receipt_scope != schedule.source.access_scope { return Err(AllocationError::SourceScopeMismatch); }
        validate_receipt(schedule.record.posted_receipt.as_ref().ok_or(AllocationError::AllocationIncomplete("uncommitted schedule"))?)?;
        for quantity in [&schedule.record.qty, &schedule.record.bumped_qty, &schedule.record.epsq] {
            let amount = to_quanta(quantity, &contract.quantum)?;
            if amount < 0 { return Err(AllocationError::AllocationIncomplete("negative scheduled quantity")); }
        }
        if let Some(curtailment) = &schedule.record.curtailment_ref {
            if !context.allowed_source_scopes.contains(&curtailment.source_access_scope) {
                return Err(AllocationError::SourceScopeMismatch);
            }
            if curtailment.event_digest == [0; 32] { return Err(AllocationError::InvalidInput("curtailment digest")); }
            validate_receipt(&curtailment.originating_receipt)?;
        }
    }
    let mut scheduled = Vec::with_capacity(contract.parties.len());
    let mut sources = vec![SourceWitness { role: "measurement", party: None,
        content_digest: measurement.canonical_digest().map_err(map_format_error)?,
        receipt: measurement.source_receipt.clone(), source: request.measurement.source.clone() }];
    for party in &contract.parties {
        if matches!(party, AllocationParty::ObaOperatorAccount { .. }) { scheduled.push(0); continue; }
        let schedule = schedule_map.get(party).ok_or(AllocationError::AllocationIncomplete("missing party schedule"))?;
        scheduled.push(to_quanta(&schedule.record.qty, &contract.quantum)?);
        sources.push(SourceWitness { role: "committed-schedule", party: Some(party.clone()),
            content_digest: schedule.record.canonical_digest().map_err(map_format_error)?,
            receipt: schedule.record.posted_receipt.clone().ok_or(AllocationError::AllocationIncomplete("uncommitted schedule"))?,
            source: schedule.source.clone() });
    }
    if matches!(contract.method, PdaMethod::Ranked) {
        let priorities: Vec<_> = contract.parties.iter().filter_map(|party| schedule_map.get(party))
            .map(|schedule| schedule.record.priority_class).collect();
        if priorities.windows(2).any(|pair| pair[0] > pair[1]) {
            return Err(AllocationError::MethodNotInPda);
        }
    }
    let determinant = match &contract.method {
        PdaMethod::ProRata { determinant } | PdaMethod::Theoretical { determinant } => Some(*determinant),
        _ => None,
    };
    let mut weights = Vec::new();
    if let Some(kind) = determinant.filter(|d| *d != WeightDeterminant::FinalScheduled) {
        let mut by_party = BTreeMap::new();
        for weight in &request.weights {
            contract.party_index(&weight.party)?;
            if weight.determinant != kind || weight.vintage == 0
                || by_party.insert(weight.party.clone(), weight).is_some() {
                return Err(AllocationError::AllocationIncomplete("weight determinant, vintage or identity"));
            }
            if weight.point != contract.point || weight.gas_day != day { return Err(AllocationError::SupportMismatch); }
            validate_source(&weight.source, context, contract)?; validate_receipt(&weight.receipt)?;
            same_basis(&weight.quantity, &contract.quantum)?;
            if weight.quantity.mantissa < 0 { return Err(AllocationError::AllocationIncomplete("negative weight")); }
        }
        for party in &contract.parties {
            let weight = by_party.get(party).ok_or(AllocationError::AllocationIncomplete("missing cited weight"))?;
            weights.push(decimal(&weight.quantity)?);
            let mut bytes = Canonical::new(b"FPLINE-ALLOCATION-WEIGHT-1");
            bytes.party(party); bytes.determinant(kind); bytes.text(weight.point.as_str()); bytes.text(&day.to_iso());
            bytes.number(u64::from(weight.vintage)); bytes.qty(&weight.quantity)?;
            sources.push(SourceWitness { role: "pda-weight", party: Some(party.clone()), content_digest: hash(&bytes.0),
                receipt: weight.receipt.clone(), source: weight.source.clone() });
        }
    } else if !request.weights.is_empty() {
        return Err(AllocationError::MethodNotInPda);
    }
    let residual_index = match &contract.remainder {
        RemainderRule::LargestRemainder => None,
        RemainderRule::ResidualAccount(party) => Some(contract.party_index(party)?),
    };
    let zero_index = contract.zero_weight_residual.as_ref().map(|p| contract.party_index(p)).transpose()?;
    let split = match &contract.method {
        PdaMethod::Oba { account } | PdaMethod::Swing { account } =>
            arithmetic::residual(measured, &scheduled, contract.party_index(account)?)?,
        PdaMethod::Ranked => arithmetic::ranked(measured, &scheduled)?,
        PdaMethod::ProRata { determinant } => {
            if *determinant == WeightDeterminant::FinalScheduled { weights = scheduled.iter().map(|q| Rational::from_integer(*q)).collect(); }
            arithmetic::proportional(measured, &weights, &contract.remainder, residual_index, zero_index)?
        }
        PdaMethod::Theoretical { .. } => arithmetic::proportional(measured, &weights, &contract.remainder, residual_index, zero_index)?,
        PdaMethod::Percentage { shares } => {
            let weights: Vec<_> = contract.parties.iter().map(|party| shares.iter().find(|s| &s.party == party)
                .map(|s| s.fraction).ok_or(AllocationError::MethodNotInPda)).collect::<Result<_, _>>()?;
            arithmetic::proportional(measured, &weights, &contract.remainder, residual_index, zero_index)?
        }
    };
    let allocated = arithmetic::sum(split.counts.iter().copied())?;
    if allocated != measured { return Err(AllocationError::TitleUnbalanced); }
    let mut schedules = Canonical::new(b"FPLINE-ALLOCATION-PINNED-SCHEDULES-1");
    schedules.number(u64::from(context.schedule_vintage));
    for source in sources.iter().filter(|s| s.role != "measurement") { schedules.source(source); }
    let schedules_digest = hash(&schedules.0);
    let mut bytes = Canonical::new(b"FPLINE-ALLOCATION-RECEIPT-1");
    bytes.digest(contract.digest()?); bytes.authorization(authority); bytes.context(context);
    bytes.digest(schedules_digest); bytes.optional_digest(previous.map(|r| r.digest));
    bytes.len(sources.len()); for source in &sources { bytes.source(source); }
    bytes.text(IDENTITY_TOLERANCE); bytes.digest(tolerances.digest()); bytes.digest(tolerance.content_digest());
    bytes.integer(measured); bytes.integer(allocated);
    bytes.len(split.shares.len()); for share in &split.shares {
        bytes.rational(share.weight); bytes.rational(share.exact_quanta);
        bytes.integer(share.truncated_quanta); bytes.integer(share.rounding_delta_quanta);
    }
    let residue_account = split.residue_account.map(|i| contract.parties[i].clone());
    bytes.optional_party(residue_account.as_ref()); bytes.integer(split.residue_quanta);
    let operation_digest = hash(&bytes.0);
    let mut allocations = Vec::with_capacity(contract.parties.len());
    for (index, party) in contract.parties.iter().enumerate() {
        let mut identity = Canonical::new(b"FPLINE-PREPARED-ALLOCATION-ID-1");
        identity.digest(operation_digest); identity.party(party); identity.integer(split.counts[index]);
        let allocation = Allocation {
            id: AllocationId::parse(&format!("alc_{}", hash(&identity.0))).map_err(|_| AllocationError::InvalidInput("allocation id"))?,
            point: contract.point.clone(), gas_day: day, party: party.clone(), qty: from_quanta(split.counts[index], &contract.quantum)?,
            method: contract.method.wire_method(), ms: measurement.id.clone(),
            state: if previous.is_some() { AllocationState::PriorPeriodAdjusted } else { AllocationState::Provisional },
            supersedes: previous.map(|r| r.allocations[index].id.clone()),
            curtailment_ref: schedule_map.get(party).and_then(|s| s.record.curtailment_ref.clone()),
        };
        bytes.blob(&allocation.encode().map_err(map_format_error)?);
        allocations.push(allocation);
    }
    let receipt = AllocationReceipt { digest: hash(&bytes.0), canonical: bytes.0, contract: contract.clone(),
        authorization: authority.clone(), context: context.clone(), measurement: measurement.clone(), schedules_digest,
        allocations, quanta: split.counts, shares: split.shares, residue_account, residue_quanta: split.residue_quanta,
        sources, identity: IdentityWitness { measured_quanta: measured, allocated_quanta: allocated,
            tolerance_id: IDENTITY_TOLERANCE, registry_digest: tolerances.digest(), tolerance_digest: tolerance.content_digest() },
        predecessor: previous.map(|r| r.digest) };
    receipt.verify_identity()?;
    Ok(receipt)
}

fn zero(digest: Digest) -> bool { digest.as_bytes() == &[0; 32] }
fn map_format_error(error: fpline_formats::allocation::AllocationError) -> AllocationError {
    match error {
        fpline_formats::allocation::AllocationError::UndeclaredUnit { .. } => AllocationError::UndeclaredUnit,
        _ => AllocationError::InvalidInput("neutral allocation format"),
    }
}
fn validate_party(party: &AllocationParty) -> Result<(), AllocationError> {
    let token = match party {
        AllocationParty::ShipperContract { shipper_id, .. } => shipper_id,
        AllocationParty::ObaOperatorAccount { operator_account_id } => operator_account_id,
    };
    if token.is_empty() || token.len() > 256 || !token.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.')) {
        return Err(AllocationError::InvalidInput("party account"));
    }
    Ok(())
}
fn validate_quantity(quantity: &QtyParts) -> Result<(), AllocationError> {
    quantity.validate().map_err(|_| AllocationError::InvalidInput("quantity"))?;
    if !matches!(quantity.kind.as_str(), "Dth" | "MMBtu" | "GJ" | "Mcf" | "1000m3" | "bbl" | "m3") {
        return Err(AllocationError::UndeclaredUnit);
    }
    if quantity.currency.is_some() { return Err(AllocationError::BasisMismatch); }
    Ok(())
}
fn same_basis(quantity: &QtyParts, quantum: &QtyParts) -> Result<(), AllocationError> {
    validate_quantity(quantity)?;
    if quantity.kind != quantum.kind || quantity.basis != quantum.basis || quantity.currency != quantum.currency {
        return Err(AllocationError::BasisMismatch);
    }
    Ok(())
}
fn decimal(quantity: &QtyParts) -> Result<Rational, AllocationError> {
    Rational::from_decimal(quantity.mantissa, quantity.scale).map_err(|_| AllocationError::ArithmeticOverflow)
}
fn to_quanta(quantity: &QtyParts, quantum: &QtyParts) -> Result<i128, AllocationError> {
    same_basis(quantity, quantum)?;
    let value = decimal(quantity)?.checked_div(decimal(quantum)?).map_err(|_| AllocationError::ArithmeticOverflow)?;
    if value.denominator() != 1 { return Err(AllocationError::AllocationIncomplete("quantity is not an integer settlement quantum")); }
    value.round(RoundingMode::Exact).map(|r| r.value).map_err(|_| AllocationError::ArithmeticOverflow)
}
fn from_quanta(quanta: i128, quantum: &QtyParts) -> Result<QtyParts, AllocationError> {
    let mut quantity = quantum.clone();
    quantity.mantissa = quanta.checked_mul(quantum.mantissa).ok_or(AllocationError::ArithmeticOverflow)?;
    Ok(quantity)
}
fn gas_day_key(day: &GasDay) -> Result<GasDayKey, AllocationError> {
    let date = day.date();
    GasDayKey::new(u16::try_from(date.year()).map_err(|_| AllocationError::GasDayBoundaryMismatch)?, date.month(), date.day())
        .map_err(|_| AllocationError::GasDayBoundaryMismatch)
}
fn validate_receipt(receipt: &ReceiptRef) -> Result<(), AllocationError> {
    if receipt.digest == [0; 32] { Err(AllocationError::InvalidInput("source receipt digest")) } else { Ok(()) }
}
fn validate_source(source: &SourceContext, context: &AllocationContext, contract: &PdaContract) -> Result<(), AllocationError> {
    if source.world != context.world { return Err(AllocationError::WorldMismatch); }
    if source.direction != contract.direction || source.component != contract.component {
        return Err(AllocationError::SupportMismatch);
    }
    if source.support != context.gas_day.span() { return Err(AllocationError::GasDayBoundaryMismatch); }
    if source.available_at > context.cut.at() { return Err(AllocationError::AvailabilityLookahead); }
    if source.admitted_sequence == 0 || source.admitted_sequence > context.cut.sequence() {
        return Err(AllocationError::StaleAnchor);
    }
    if source.access_scope.is_empty() || source.access_scope.len() > 4096
        || source.access_scope.trim() != source.access_scope || source.access_scope.chars().any(char::is_control) {
        return Err(AllocationError::SourceScopeMismatch);
    }
    if !context.allowed_source_scopes.contains(&source.access_scope) { return Err(AllocationError::SourceScopeMismatch); }
    if zero(source.admission) { return Err(AllocationError::InvalidInput("source admission witness")); }
    Ok(())
}

/// Internal length-delimited canonical bytes, with versioned domain separation.
/// No Debug formatting, unordered maps, floats or machine-endian integers enter
/// a commitment. These are calculation receipts, not a new S0 object wire codec.
struct Canonical(Vec<u8>);
impl Canonical {
    fn new(domain: &[u8]) -> Self { let mut v = Self(vec![]); v.blob(domain); v }
    fn tag(&mut self, v: u8) { self.0.push(v); }
    fn len(&mut self, v: usize) { self.number(v as u64); }
    fn number(&mut self, v: u64) { self.0.extend_from_slice(&v.to_le_bytes()); }
    fn integer(&mut self, v: i128) { self.0.extend_from_slice(&v.to_le_bytes()); }
    fn blob(&mut self, v: &[u8]) { self.len(v.len()); self.0.extend_from_slice(v); }
    fn text(&mut self, v: &str) { self.blob(v.as_bytes()); }
    fn digest(&mut self, v: Digest) { self.0.extend_from_slice(v.as_bytes()); }
    fn rational(&mut self, v: Rational) { self.integer(v.numerator()); self.0.extend_from_slice(&v.denominator().to_le_bytes()); }
    fn qty(&mut self, v: &QtyParts) -> Result<(), AllocationError> {
        self.blob(&fpline_formats::qty::encode(v).map_err(|_| AllocationError::InvalidInput("quantity encoding"))?); Ok(())
    }
    fn party(&mut self, v: &AllocationParty) {
        match v {
            AllocationParty::ShipperContract { shipper_id, contract_id } => { self.tag(0); self.text(shipper_id); self.text(contract_id.as_str()); }
            AllocationParty::ObaOperatorAccount { operator_account_id } => { self.tag(1); self.text(operator_account_id); }
        }
    }
    fn optional_party(&mut self, v: Option<&AllocationParty>) {
        match v { Some(p) => { self.tag(1); self.party(p); }, None => self.tag(0) }
    }
    fn optional_digest(&mut self, v: Option<Digest>) {
        match v { Some(d) => { self.tag(1); self.digest(d); }, None => self.tag(0) }
    }
    fn determinant(&mut self, v: WeightDeterminant) {
        self.tag(match v { WeightDeterminant::ConfirmedNomination => 0, WeightDeterminant::FinalScheduled => 1,
            WeightDeterminant::TheoreticalVolume => 2, WeightDeterminant::WellTest => 3 });
    }
    fn cut(&mut self, cut: &QueryCut) {
        self.text(cut.anchor().as_str()); self.number(cut.sequence()); self.integer(i128::from(cut.at().unix_seconds()));
    }
    fn authorization(&mut self, v: &PdaAuthorization) {
        self.digest(v.contract_digest); self.digest(v.fact.digest()); self.text(&v.world.to_string()); self.cut(&v.cut);
        self.interval(v.effective); self.integer(i128::from(v.selected_at.unix_seconds())); self.digest(v.witness);
        self.interval(v.selected_support); self.digest(v.selection_digest);
        self.tag(match v.status {
            LegalStatus::Filed => 0, LegalStatus::Suspended => 1, LegalStatus::EffectiveSubjectToRefund => 2,
            LegalStatus::Final { judicial_review_pending: false } => 3, LegalStatus::Final { judicial_review_pending: true } => 4,
            LegalStatus::VacatedOrRemanded { vacatur: false } => 5, LegalStatus::VacatedOrRemanded { vacatur: true } => 6,
            LegalStatus::Rejected => 7, LegalStatus::Withdrawn => 8, LegalStatus::Superseded => 9, LegalStatus::Expired => 10,
        });
        self.len(v.sources.len()); for source in &v.sources { self.0.extend_from_slice(source.as_bytes()); }
        self.len(v.refund_conditions.len()); for condition in &v.refund_conditions { self.text(condition.as_str()); }
    }
    fn interval(&mut self, v: TimeInterval) {
        self.integer(i128::from(v.start().unix_seconds())); self.integer(i128::from(v.end().unix_seconds()));
    }
    fn context(&mut self, v: &AllocationContext) {
        self.text(&v.world.to_string()); self.cut(&v.cut); self.digest(v.input_anchor);
        self.text(v.gas_day.calendar().id().as_str()); self.text(v.gas_day.calendar().zone());
        let start = v.gas_day.calendar().local_start(); self.tag(start.hour()); self.tag(start.minute()); self.tag(start.second());
        self.digest(v.gas_day.calendar().snapshot_digest()); self.digest(v.gas_day.calendar().evidence().source_digest());
        self.text(&v.gas_day.date().to_string()); self.interval(v.gas_day.span()); self.number(u64::from(v.schedule_vintage));
        self.len(v.allowed_source_scopes.len()); for scope in &v.allowed_source_scopes { self.text(scope); }
    }
    fn source(&mut self, v: &SourceWitness) {
        self.text(v.role); self.optional_party(v.party.as_ref()); self.digest(v.content_digest);
        self.text(v.receipt.receipt_id.as_str()); self.0.extend_from_slice(&v.receipt.digest);
        self.text(&v.source.world.to_string());
        self.tag(match v.source.direction { FlowDirection::Receipt => 0, FlowDirection::Delivery => 1 });
        self.text(v.source.component.as_str()); self.interval(v.source.support);
        self.integer(i128::from(v.source.available_at.unix_seconds())); self.number(v.source.admitted_sequence);
        self.text(&v.source.access_scope); self.digest(v.source.admission);
    }
}

#[cfg(test)]
mod tests;
