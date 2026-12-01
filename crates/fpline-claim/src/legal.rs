//! Issuer-backed LegalFact records and pure historical selection.
//!
//! Constructors validate a supplied act and record shape; they do not verify an
//! issuer, signature, registry, committed head or legal entitlement. The
//! per-kind admitted automata remain owned by fpline-automata. The transition
//! checker below implements only the explicitly specified section 8.4 edges.
//! History is an immutable projection of externally admitted records, never an
//! authority store, writer, or durability acknowledgement.
mod codec;

use crate::{
    ClaimError, Existence, GuardedOutput, Label, Projected, QueryCut,
    RightsManifest, ScopeId, ViewContext, guard,
};
use crate::record::{
    Canonical, RecordError, RecordInputId, RecordProvenance, SourceRestrictions, SourceSha256, bound, guard_named_record, nonzero,
    put_availability, put_existence, put_interval, put_supported, put_time_evidence,
};
use fpline_money::{Money, Price};
use fpline_time::{AvailabilityTime, Instant, LegalTime, SupportedTime};
use fpline_units::{ClaimId, Digest, ExactQty, Kind, RuntimeId, WorldId, formats, hash};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MAX_LEGAL_VERSIONS: usize = 4096;

#[derive(Clone, Copy, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct LegalFactId(Digest);
impl LegalFactId {
    pub fn parse(text: &str) -> Result<Self, RecordError> {
        let suffix = text.strip_prefix("lf_").ok_or(RecordError::Invalid("LegalFact identity prefix"))?;
        Digest::parse_hex(suffix).map(Self).map_err(|_| RecordError::Invalid("LegalFact content identity"))
    }
    pub const fn digest(self) -> Digest { self.0 }
    pub fn as_charge_reference(self) -> Result<crate::LegalFactRef, RecordError> {
        let runtime = RuntimeId::parse(&self.to_string())
            .map_err(|_| RecordError::Invalid("computed legal reference"))?;
        crate::LegalFactRef::new(runtime).map_err(|_| RecordError::Invalid("computed legal reference"))
    }
}
impl fmt::Display for LegalFactId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { write!(f, "lf_{}", self.0) }
}
impl fmt::Debug for LegalFactId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { fmt::Display::fmt(self, f) }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LegalKind {
    TariffRecord, RateComponent, RateCase, Order, Certificate, Settlement,
    ContractTerm, CapacityRight, ScheduledQuantity, ConfirmedQuantity,
    AllocatedQuantity, Notice, MaopOfRecord, Designation, IndexCeiling, FilingAct,
}
fn kind_tag(kind: LegalKind) -> u8 {
    match kind {
        LegalKind::TariffRecord => 0, LegalKind::RateComponent => 1,
        LegalKind::RateCase => 2, LegalKind::Order => 3, LegalKind::Certificate => 4,
        LegalKind::Settlement => 5, LegalKind::ContractTerm => 6,
        LegalKind::CapacityRight => 7, LegalKind::ScheduledQuantity => 8,
        LegalKind::ConfirmedQuantity => 9, LegalKind::AllocatedQuantity => 10,
        LegalKind::Notice => 11, LegalKind::MaopOfRecord => 12,
        LegalKind::Designation => 13, LegalKind::IndexCeiling => 14, LegalKind::FilingAct => 15,
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Issuer {
    Ferc, Phmsa, Cer, StateCommission(ScopeId), Court(ScopeId),
    Operator(ScopeId), Transporter(ScopeId), Shipper(ScopeId),
    ContractParties(BTreeSet<ScopeId>),
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LegalInstrument {
    pub identity: ScopeId,
    pub version: ScopeId,
    pub locator: String,
}

/// The shared charge-owner act plus its supported source-time interval.
/// Construction checks consistency; issuer authentication remains upstream.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RecordedIssuerAct {
    act: crate::IssuerAct,
    supported: SupportedTime,
}
impl RecordedIssuerAct {
    pub fn from_admitted(act: crate::IssuerAct, supported: SupportedTime) -> Result<Self, RecordError> {
        nonzero(act.receipt)?;
        if act.at < supported.earliest() || act.at > supported.latest() {
            return Err(RecordError::Invalid("issuer act point is outside its supported time"));
        }
        if matches!(&act.world, WorldId::Sim { .. }) != (act.origin == crate::IssuerActOrigin::Simulated) {
            return Err(RecordError::WorldMismatch);
        }
        Ok(Self { act, supported })
    }
    pub fn world(&self) -> &WorldId { &self.act.world }
    pub const fn time(&self) -> SupportedTime { self.supported }
    pub fn admitted(&self) -> &crate::IssuerAct { &self.act }
    fn encode(&self, out: &mut Canonical) {
        out.text(self.act.actor.as_str()); out.text(self.act.role.as_str());
        put_supported(out, self.supported); out.i64(self.act.at.unix_seconds());
        out.text(&self.act.world.to_string()); out.digest(self.act.receipt);
        out.tag(match self.act.origin {
            crate::IssuerActOrigin::Ingested => 0, crate::IssuerActOrigin::Simulated => 1,
        });
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
enum Payload {
    Quantity { encoded: Vec<u8>, basis: fpline_units::BasisRow },
    Money(Money),
    Rate { schedule: ScopeId, component: ScopeId, value: Price, minimum: Option<Price>, maximum: Option<Price> },
    Clause { locator: String, text_sha256: SourceSha256 },
    Right { subject: ScopeId, terms: Digest },
    Designation { subject: ScopeId, category: ScopeId },
}

/// Construct a payload from typed exact units/money or references to source
/// text. Numerical records never accept f64 or unchecked arbitrary QtyParts.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LegalPayload(Payload);
impl LegalPayload {
    pub fn quantity<K: Kind>(quantity: &ExactQty<K>) -> Result<Self, RecordError> {
        let encoded = quantity.encode().map_err(|_| RecordError::Invalid("exact legal quantity"))?;
        Ok(Self(Payload::Quantity { encoded, basis: quantity.basis_row().clone() }))
    }
    pub const fn money(amount: Money) -> Self { Self(Payload::Money(amount)) }
    /// The admitted tariff owner resolves the denominator's unit registry.
    /// This boundary retains its exact currency, kind, basis and printed scale.
    pub fn rate(
        schedule: ScopeId, component: ScopeId, value: Price,
        minimum: Option<Price>, maximum: Option<Price>,
    ) -> Result<Self, RecordError> {
        for limit in minimum.iter().chain(maximum.iter()) {
            if limit.ccy() != value.ccy() || limit.per() != value.per() {
                return Err(RecordError::Invalid("rate limits must share the exact denominator and currency"));
            }
        }
        let rate = |price: &Price| fpline_units::Rational::from_decimal(price.mantissa(), price.scale())
            .map_err(|_| RecordError::Invalid("rate decimal"));
        let amount = rate(&value)?;
        if let Some(minimum) = &minimum
            && crate::calibration::compare(amount, rate(minimum)?).is_lt() {
            return Err(RecordError::Invalid("rate is below its minimum"));
        }
        if let Some(maximum) = &maximum
            && crate::calibration::compare(amount, rate(maximum)?).is_gt() {
            return Err(RecordError::Invalid("rate is above its maximum"));
        }
        Ok(Self(Payload::Rate { schedule, component, value, minimum, maximum }))
    }
    pub fn clause(locator: String, text_sha256: SourceSha256) -> Result<Self, RecordError> {
        checked_text(&locator)?;
        Ok(Self(Payload::Clause { locator, text_sha256 }))
    }
    pub fn right(subject: ScopeId, terms: Digest) -> Result<Self, RecordError> {
        nonzero(terms)?; Ok(Self(Payload::Right { subject, terms }))
    }
    pub const fn designation(subject: ScopeId, category: ScopeId) -> Self {
        Self(Payload::Designation { subject, category })
    }
    fn encode(&self, out: &mut Canonical) -> Result<(), RecordError> {
        match &self.0 {
            Payload::Quantity { encoded, basis } => { out.tag(0); out.blob(encoded); put_basis_row(out, basis); }
            Payload::Money(money) => {
                out.tag(1); out.blob(&money.encode().map_err(|_| RecordError::Invalid("money encoding"))?);
            }
            Payload::Rate { schedule, component, value, minimum, maximum } => {
                out.tag(2); out.text(schedule.as_str()); out.text(component.as_str()); put_price(out, value);
                for limit in [minimum, maximum] {
                    out.boolean(limit.is_some()); if let Some(price) = limit { put_price(out, price); }
                }
            }
            Payload::Clause { locator, text_sha256 } => {
                out.tag(3); out.text(locator); out.raw(text_sha256.as_bytes());
            }
            Payload::Right { subject, terms } => { out.tag(4); out.text(subject.as_str()); out.digest(*terms); }
            Payload::Designation { subject, category } => {
                out.tag(5); out.text(subject.as_str()); out.text(category.as_str());
            }
        }
        Ok(())
    }
    fn view(&self) -> Result<LegalPayloadView, RecordError> {
        Ok(match &self.0 {
            Payload::Quantity { encoded, basis } => LegalPayloadView::Quantity {
                quantity: formats::qty::decode(encoded).map_err(|_| RecordError::Invalid("stored quantity"))?,
                unit: basis.unit().symbol().to_owned(), basis: basis.clone(),
            },
            Payload::Money(money) => LegalPayloadView::Money(*money),
            Payload::Rate { schedule, component, value, minimum, maximum } => LegalPayloadView::Rate {
                schedule: schedule.clone(), component: component.clone(), value: value.clone(),
                minimum: minimum.clone(), maximum: maximum.clone(),
            },
            Payload::Clause { locator, text_sha256 } => LegalPayloadView::Clause {
                locator: locator.clone(), text_sha256: *text_sha256,
            },
            Payload::Right { subject, terms } => LegalPayloadView::Right { subject: subject.clone(), terms: *terms },
            Payload::Designation { subject, category } => LegalPayloadView::Designation {
                subject: subject.clone(), category: category.clone(),
            },
        })
    }
}
pub(crate) fn put_basis_row(out: &mut Canonical, row: &fpline_units::BasisRow) {
    use fpline_units::{BasisDefinition, BtuDef, LiqBasis, WaterBasis};
    out.text(row.id().as_str()); out.text(row.unit().symbol());
    out.text(row.source().reference()); out.digest(row.source().digest());
    match row.definition() {
        BasisDefinition::Gas(gas) => {
            out.tag(0); out.rational(gas.pressure.pascals()); out.rational(gas.temperature.as_kelvin());
            out.tag(match gas.water { WaterBasis::Dry => 0, WaterBasis::Saturated => 1, WaterBasis::AsDelivered => 2 });
            out.text(gas.source.reference()); out.digest(gas.source.digest());
        }
        BasisDefinition::Energy { btu, joules_per_btu } => {
            out.tag(1); out.tag(match btu { BtuDef::It => 0, BtuDef::F59 => 1, BtuDef::F60 => 2, BtuDef::Thermochemical => 3 });
            out.rational(*joules_per_btu);
        }
        BasisDefinition::SiEnergy => out.tag(2),
        BasisDefinition::Liquid(basis) | BasisDefinition::VolumeDistance(basis) => {
            out.tag(if matches!(row.definition(), BasisDefinition::Liquid(_)) { 3 } else { 4 });
            out.tag(match basis { LiqBasis::Gsv60F => 0, LiqBasis::Nsv60F => 1, LiqBasis::Gsv15C => 2,
                LiqBasis::Nsv15C => 3, LiqBasis::Observed => 4 });
        }
        BasisDefinition::Dimensionless => out.tag(5),
        BasisDefinition::AbsolutePressure => out.tag(6),
        BasisDefinition::AbsoluteTemperature => out.tag(7),
        BasisDefinition::TemperatureDelta => out.tag(8),
    }
}
fn put_price(out: &mut Canonical, price: &Price) {
    out.text(price.ccy().code()); out.raw(&price.mantissa().to_le_bytes()); out.tag(price.scale());
    out.text(price.per().kind); out.text(price.per().basis.as_str());
}
fn checked_text(text: &str) -> Result<(), RecordError> {
    if text.is_empty() || text.len() > 4096 { Err(RecordError::Invalid("bounded nonempty legal locator")) }
    else { Ok(()) }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum LegalPayloadView {
    Quantity { quantity: formats::QtyParts, unit: String, basis: fpline_units::BasisRow },
    Money(Money),
    Rate { schedule: ScopeId, component: ScopeId, value: Price, minimum: Option<Price>, maximum: Option<Price> },
    Clause { locator: String, text_sha256: SourceSha256 },
    Right { subject: ScopeId, terms: Digest },
    Designation { subject: ScopeId, category: ScopeId },
}
/// The same status facets consumed by exact charge calculations.
pub use crate::ChargeLegalStatus as LegalStatus;
impl LegalStatus {
    pub const fn terminal(self) -> bool {
        matches!(self, Self::Rejected | Self::Withdrawn | Self::Superseded | Self::Expired)
    }
    pub const fn final_without_review(self) -> bool {
        matches!(self, Self::Final { judicial_review_pending: false })
    }
    fn encode(self, out: &mut Canonical) {
        match self {
            Self::Filed => out.tag(0), Self::Suspended => out.tag(1), Self::EffectiveSubjectToRefund => out.tag(2),
            Self::Final { judicial_review_pending } => { out.tag(3); out.boolean(judicial_review_pending); }
            Self::VacatedOrRemanded { vacatur } => { out.tag(4); out.boolean(vacatur); }
            Self::Rejected => out.tag(5), Self::Withdrawn => out.tag(6),
            Self::Superseded => out.tag(7), Self::Expired => out.tag(8),
        }
    }
}

/// A shape check against the specified edges, not an authenticated per-kind
/// automaton admission. Elapsed statutory clocks require their calendar owner.
pub fn legal_transition_shape(kind: LegalKind, from: LegalStatus, to: LegalStatus) -> bool {
    use LegalStatus::*;
    if kind == LegalKind::FilingAct { return from == Filed && to == Superseded; }
    if from.terminal() { return false; }
    if matches!(to, Rejected | Withdrawn | Superseded) { return true; }
    matches!((from, to),
        (Filed, Final { .. } | EffectiveSubjectToRefund | Suspended)
        | (Suspended, EffectiveSubjectToRefund)
        | (EffectiveSubjectToRefund, Final { .. } | VacatedOrRemanded { vacatur: true })
        | (Final { judicial_review_pending: true }, VacatedOrRemanded { .. })
        | (VacatedOrRemanded { vacatur: false }, EffectiveSubjectToRefund
            | Final { .. } | VacatedOrRemanded { vacatur: true }))
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Retroactivity {
    RefundWithInterest { rule: ScopeId },
    ProspectiveOnly,
    PpaToProductionMonth { clause: ScopeId },
    TrueUp { period: ScopeId },
    None,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Jurisdiction { Nga4, Nga5, Nga7, Ngpa311, Hinshaw, Ica, State(ScopeId), Undetermined }
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RecordTruth { Yes, No, Unknown }
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LegalRecordSupport {
    pub traceable: RecordTruth,
    pub verifiable: RecordTruth,
    pub complete: RecordTruth,
}

#[derive(Clone, Debug)]
pub struct LegalFactSpec {
    pub kind: LegalKind,
    pub issuer: Issuer,
    pub instrument: LegalInstrument,
    pub act: RecordedIssuerAct,
    pub payload: LegalPayload,
    pub time: LegalTime,
    pub status: LegalStatus,
    pub retroactivity: Retroactivity,
    pub jurisdiction: Jurisdiction,
    pub record_support: Option<LegalRecordSupport>,
    pub conditions: BTreeSet<ScopeId>,
    pub refund_conditions: BTreeSet<ScopeId>,
    pub provenance: RecordProvenance,
    pub input_restrictions: BTreeMap<RecordInputId, SourceRestrictions>,
    pub confidentiality: Label,
    pub rights: RightsManifest,
    pub existence: Existence,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LegalChange {
    /// Replaces the predecessor throughout its former effective interval, so a
    /// corrected narrower interval cannot resurrect the invalid old version.
    Correction,
    /// Replaces the predecessor where the new status is effective, preserving
    /// its prior historical period. Statutory time admission remains external.
    StatusTransition,
}

/// A source-owner-admitted order resolving one previously retained condition.
/// This reference does not independently establish the cited order's authority.
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct RefundResolution {
    pub condition: ScopeId,
    pub order: LegalFactId,
}

#[derive(Clone)]
pub struct LegalFact {
    id: LegalFactId,
    spec: LegalFactSpec,
    history: Vec<LegalFactId>,
    resolutions: BTreeSet<RefundResolution>,
    revision: Option<(LegalChange, fpline_time::TimeInterval)>,
    body: Vec<u8>,
}
impl fmt::Debug for LegalFact {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LegalFact").finish_non_exhaustive()
    }
}
impl LegalFact {
    /// No constructor without an IssuerAct exists. An imported root may already
    /// be final; verifying the supplied source history is the admission owner's job.
    pub fn from_admitted_act(spec: LegalFactSpec, sender_taint: &Label) -> Result<Self, RecordError> {
        Self::build(spec, sender_taint, Vec::new(), BTreeSet::new(), None)
    }
    pub fn supersede(
        previous: &Self, mut spec: LegalFactSpec, change: LegalChange,
        resolutions: BTreeSet<RefundResolution>, sender_taint: &Label,
    ) -> Result<Self, RecordError> {
        if previous.world() != spec.act.world() { return Err(RecordError::WorldMismatch); }
        if previous.spec.kind != spec.kind || previous.spec.issuer != spec.issuer
            || previous.spec.instrument.identity != spec.instrument.identity {
            return Err(RecordError::Invalid("supersession must retain kind, issuer and instrument identity"));
        }
        if previous.spec.act == spec.act { return Err(RecordError::Invalid("supersession needs a distinct issuer act")); }
        match change {
            LegalChange::Correction if previous.spec.status != spec.status => {
                return Err(RecordError::Invalid("a correction cannot change legal status"));
            }
            LegalChange::StatusTransition if !legal_transition_shape(spec.kind, previous.spec.status, spec.status) => {
                return Err(RecordError::LegalStatusInsufficient);
            }
            _ => {},
        }
        bound(resolutions.len())?;
        let removed: BTreeSet<_> = previous.spec.refund_conditions.difference(&spec.refund_conditions).cloned().collect();
        let resolved: BTreeSet<_> = resolutions.iter().map(|r| r.condition.clone()).collect();
        if removed != resolved || resolved.len() != resolutions.len()
            || (!resolved.is_empty() && !matches!(spec.status, LegalStatus::Final { .. })) {
            return Err(RecordError::Invalid("refund conditions require named final-order resolutions"));
        }
        spec.provenance.legal_facts.insert(previous.id);
        spec.input_restrictions.insert(RecordInputId::Legal(previous.id), SourceRestrictions {
            label: previous.spec.confidentiality.clone(), rights: previous.spec.rights.clone(),
        });
        for resolution in &resolutions { spec.provenance.legal_facts.insert(resolution.order); }
        spec.confidentiality = spec.confidentiality.join(&previous.spec.confidentiality)?;
        spec.rights = spec.rights.join(&previous.spec.rights)?;
        if previous.history.len() >= MAX_LEGAL_VERSIONS { return Err(RecordError::Invalid("legal history length")); }
        let mut history = previous.history.clone();
        history.push(previous.id);
        let replaced = match change {
            LegalChange::Correction => previous.spec.time.effective(),
            LegalChange::StatusTransition => spec.time.effective(),
        };
        Self::build(spec, sender_taint, history, resolutions, Some((change, replaced)))
    }
    fn build(
        mut spec: LegalFactSpec, sender_taint: &Label,
        history: Vec<LegalFactId>, resolutions: BTreeSet<RefundResolution>,
        revision: Option<(LegalChange, fpline_time::TimeInterval)>,
    ) -> Result<Self, RecordError> {
        bound(spec.conditions.len())?; bound(spec.refund_conditions.len())?;
        if history.len() > MAX_LEGAL_VERSIONS { return Err(RecordError::Invalid("legal history length")); }
        spec.provenance.validate()?;
        bound(spec.input_restrictions.len())?;
        if spec.provenance.material_inputs() != spec.input_restrictions.keys().cloned().collect() {
            return Err(RecordError::Invalid("legal input restrictions must cover every material provenance input"));
        }
        for restrictions in spec.input_restrictions.values() {
            spec.confidentiality = spec.confidentiality.join(&restrictions.label)?;
            spec.rights = spec.rights.join(&restrictions.rights)?;
        }
        checked_text(&spec.instrument.locator)?;
        if spec.time.act_time() != spec.act.time() {
            return Err(RecordError::Invalid("LegalTime and issuer act must bind the same supported act time"));
        }
        if spec.kind == LegalKind::FilingAct
            && !matches!(spec.status, LegalStatus::Filed | LegalStatus::Superseded) {
            return Err(RecordError::LegalStatusInsufficient);
        }
        if matches!(spec.kind, LegalKind::MaopOfRecord | LegalKind::Designation) != spec.record_support.is_some() {
            return Err(RecordError::Invalid("record support is required exactly for MAOP and designation records"));
        }
        if spec.status == LegalStatus::EffectiveSubjectToRefund && spec.refund_conditions.is_empty() {
            return Err(RecordError::Invalid("subject-to-refund status requires its retained condition"));
        }
        if let Issuer::ContractParties(parties) = &spec.issuer {
            bound(parties.len())?;
            if parties.len() < 2 { return Err(RecordError::Invalid("contract issuer needs its named parties")); }
        }
        spec.confidentiality = spec.confidentiality.join(sender_taint)?;
        let mut out = Canonical::new(b"fpline.legal-record/1\0");
        out.tag(kind_tag(spec.kind)); put_issuer(&mut out, &spec.issuer);
        out.text(spec.instrument.identity.as_str()); out.text(spec.instrument.version.as_str());
        out.text(&spec.instrument.locator); spec.act.encode(&mut out);
        spec.payload.encode(&mut out)?;
        put_supported(&mut out, spec.time.act_time()); put_interval(&mut out, spec.time.effective());
        put_availability(&mut out, spec.time.publication_time()); put_time_evidence(&mut out, spec.time.record_time());
        spec.status.encode(&mut out); put_retroactivity(&mut out, &spec.retroactivity);
        put_jurisdiction(&mut out, &spec.jurisdiction);
        out.boolean(spec.record_support.is_some());
        if let Some(support) = spec.record_support {
            for value in [support.traceable, support.verifiable, support.complete] {
                out.tag(match value { RecordTruth::Yes => 0, RecordTruth::No => 1, RecordTruth::Unknown => 2 });
            }
        }
        for conditions in [&spec.conditions, &spec.refund_conditions] {
            out.count(conditions.len()); for condition in conditions { out.text(condition.as_str()); }
        }
        out.count(history.len()); for id in &history { out.digest(id.digest()); }
        out.boolean(revision.is_some());
        if let Some((change, replaced)) = revision {
            out.tag(match change { LegalChange::Correction => 0, LegalChange::StatusTransition => 1 });
            put_interval(&mut out, replaced);
        }
        out.count(resolutions.len());
        for resolution in &resolutions { out.text(resolution.condition.as_str()); out.digest(resolution.order.digest()); }
        spec.provenance.encode(&mut out);
        out.count(spec.input_restrictions.len());
        for (input, restrictions) in &spec.input_restrictions {
            input.encode(&mut out);
            out.blob(&restrictions.label.canonical_bytes()); out.blob(&restrictions.rights.canonical_bytes());
        }
        out.blob(&spec.confidentiality.canonical_bytes()); out.blob(&spec.rights.canonical_bytes());
        put_existence(&mut out, &spec.existence); out.blob(&sender_taint.canonical_bytes());
        let body = out.finish()?;
        let id = LegalFactId(hash(&body));
        Ok(Self { id, spec, history, resolutions, revision, body })
    }
    pub const fn id(&self) -> LegalFactId { self.id }
    pub fn world(&self) -> &WorldId { self.spec.act.world() }
    /// Trusted record composition only; external readers still use `project`.
    pub(crate) fn record_spec(&self) -> &LegalFactSpec { &self.spec }
    pub fn supersedes(&self) -> Option<LegalFactId> { self.history.last().copied() }
    pub fn verify_identity(&self) -> bool { hash(&self.body) == self.id.digest() }

    fn view(&self) -> Result<LegalView, RecordError> {
        Ok(LegalView {
            id: self.id, kind: self.spec.kind, world: self.world().clone(),
            issuer: self.spec.issuer.clone(), instrument: self.spec.instrument.clone(),
            act: self.spec.act.clone(), payload: self.spec.payload.view()?,
            time: self.spec.time, status: self.spec.status,
            retroactivity: self.spec.retroactivity.clone(), jurisdiction: self.spec.jurisdiction.clone(),
            record_support: self.spec.record_support, conditions: self.spec.conditions.clone(),
            refund_conditions: self.spec.refund_conditions.clone(), history: self.history.clone(),
            resolutions: self.resolutions.clone(), provenance: self.spec.provenance.clone(),
            eligibility: None,
        })
    }
    pub fn project(
        &self, context: &ViewContext<'_>,
    ) -> Result<Projected<Result<LegalView, RecordError>>, ClaimError> {
        guard(Some(GuardedOutput {
            world: self.world(), label: &self.spec.confidentiality, existence: &self.spec.existence,
            digest: self.id.digest(), rights: &self.spec.rights,
        }), context, || { guard_named_record(context)?; self.view() })
    }
}

fn put_issuer(out: &mut Canonical, issuer: &Issuer) {
    match issuer {
        Issuer::Ferc => out.tag(0), Issuer::Phmsa => out.tag(1), Issuer::Cer => out.tag(2),
        Issuer::StateCommission(id) => { out.tag(3); out.text(id.as_str()); }
        Issuer::Court(id) => { out.tag(4); out.text(id.as_str()); }
        Issuer::Operator(id) => { out.tag(5); out.text(id.as_str()); }
        Issuer::Transporter(id) => { out.tag(6); out.text(id.as_str()); }
        Issuer::Shipper(id) => { out.tag(7); out.text(id.as_str()); }
        Issuer::ContractParties(parties) => {
            out.tag(8); out.count(parties.len()); for party in parties { out.text(party.as_str()); }
        }
    }
}
fn put_retroactivity(out: &mut Canonical, value: &Retroactivity) {
    match value {
        Retroactivity::None => out.tag(0),
        Retroactivity::RefundWithInterest { rule } => { out.tag(1); out.text(rule.as_str()); }
        Retroactivity::ProspectiveOnly => out.tag(2),
        Retroactivity::PpaToProductionMonth { clause } => { out.tag(3); out.text(clause.as_str()); }
        Retroactivity::TrueUp { period } => { out.tag(4); out.text(period.as_str()); }
    }
}
fn put_jurisdiction(out: &mut Canonical, value: &Jurisdiction) {
    match value {
        Jurisdiction::Undetermined => out.tag(0), Jurisdiction::Nga4 => out.tag(1),
        Jurisdiction::Nga5 => out.tag(2), Jurisdiction::Nga7 => out.tag(3),
        Jurisdiction::Ngpa311 => out.tag(4), Jurisdiction::Hinshaw => out.tag(5),
        Jurisdiction::Ica => out.tag(6), Jurisdiction::State(state) => { out.tag(7); out.text(state.as_str()); }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct LegalEligibility {
    cut: QueryCut,
    effective: Instant,
    witness: Digest,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LegalView {
    id: LegalFactId,
    kind: LegalKind,
    world: WorldId,
    issuer: Issuer,
    instrument: LegalInstrument,
    act: RecordedIssuerAct,
    payload: LegalPayloadView,
    time: LegalTime,
    status: LegalStatus,
    retroactivity: Retroactivity,
    jurisdiction: Jurisdiction,
    record_support: Option<LegalRecordSupport>,
    conditions: BTreeSet<ScopeId>,
    refund_conditions: BTreeSet<ScopeId>,
    history: Vec<LegalFactId>,
    resolutions: BTreeSet<RefundResolution>,
    provenance: RecordProvenance,
    eligibility: Option<LegalEligibility>,
}
/// Resolved exposure metadata from its source owner, bound to the cited
/// instruments and conditions in addition to the shared charge handoff.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AdmittedLegalExposure {
    reference: crate::AdmittedExposureRef,
    facts: BTreeSet<LegalFactId>,
    conditions: BTreeSet<ScopeId>,
}
impl AdmittedLegalExposure {
    pub fn from_admitted(
        reference: crate::AdmittedExposureRef, facts: BTreeSet<LegalFactId>, conditions: BTreeSet<ScopeId>,
    ) -> Result<Self, RecordError> {
        nonzero(reference.source)?; bound(facts.len())?; bound(conditions.len())?;
        if facts.is_empty() { return Err(RecordError::Invalid("exposure needs its named governing facts")); }
        Ok(Self { reference, facts, conditions })
    }
    pub fn reference(&self) -> &crate::AdmittedExposureRef { &self.reference }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LegalUse { Screen, GymBilling, RecognizeRevenue, FilingDraft }
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LegalUseAdmission {
    pub source: LegalFactId,
    pub operative: bool,
    pub status: LegalStatus,
    pub conditions: BTreeSet<ScopeId>,
    pub refund_conditions: BTreeSet<ScopeId>,
    pub refund_exposure: Option<ClaimId>,
}
impl LegalView {
    pub const fn id(&self) -> LegalFactId { self.id }
    pub const fn kind(&self) -> LegalKind { self.kind }
    pub fn world(&self) -> &WorldId { &self.world }
    pub fn issuer(&self) -> &Issuer { &self.issuer }
    pub fn instrument(&self) -> &LegalInstrument { &self.instrument }
    pub fn act(&self) -> &RecordedIssuerAct { &self.act }
    pub fn payload(&self) -> &LegalPayloadView { &self.payload }
    pub const fn time(&self) -> LegalTime { self.time }
    pub const fn status(&self) -> LegalStatus { self.status }
    pub fn retroactivity(&self) -> &Retroactivity { &self.retroactivity }
    pub fn jurisdiction(&self) -> &Jurisdiction { &self.jurisdiction }
    pub const fn record_support(&self) -> Option<LegalRecordSupport> { self.record_support }
    pub fn conditions(&self) -> &BTreeSet<ScopeId> { &self.conditions }
    pub fn refund_conditions(&self) -> &BTreeSet<ScopeId> { &self.refund_conditions }
    pub fn history(&self) -> &[LegalFactId] { &self.history }
    pub fn resolutions(&self) -> &BTreeSet<RefundResolution> { &self.resolutions }
    pub fn provenance(&self) -> &RecordProvenance { &self.provenance }
    pub fn query_cut(&self) -> Option<&QueryCut> { self.eligibility.as_ref().map(|e| &e.cut) }
    pub fn effective_at(&self) -> Option<Instant> { self.eligibility.as_ref().map(|e| e.effective) }
    pub fn status_witness(&self) -> Result<crate::LegalStatusWitness, RecordError> {
        let eligible = self.eligibility.as_ref().ok_or(RecordError::LegalStatusInsufficient)?;
        Ok(crate::LegalStatusWitness {
            fact: self.id.as_charge_reference()?, source: self.id.digest(), status: self.status,
            cut: eligible.cut.clone(), receipt: eligible.witness,
            state: crate::LegalWitnessState::Admitted,
        })
    }

    /// The caller resolves and admits the supplied exposure Claim. This is a
    /// necessary use check, not a billing act or authority release.
    pub fn require_use(
        &self, usage: LegalUse, refund_exposure: Option<&AdmittedLegalExposure>,
    ) -> Result<LegalUseAdmission, RecordError> {
        if let Some(binding) = refund_exposure {
            if !binding.facts.contains(&self.id) || !binding.conditions.is_superset(&self.refund_conditions) {
                return Err(RecordError::LegalStatusInsufficient);
            }
            let exposure = binding.reference();
            let eligible = self.eligibility.as_ref().ok_or(RecordError::LegalStatusInsufficient)?;
            if exposure.world != self.world || exposure.cut != eligible.cut
                || !exposure.support.contains(eligible.effective)
                || exposure.admitted_sequence > eligible.cut.sequence()
                || !exposure.available.available_by(eligible.cut.at())
                || exposure.source.as_bytes().iter().all(|b| *b == 0) {
                return Err(RecordError::LegalStatusInsufficient);
            }
        }
        if matches!(usage, LegalUse::GymBilling | LegalUse::RecognizeRevenue) && self.eligibility.is_none() {
            return Err(RecordError::LegalStatusInsufficient);
        }
        if usage == LegalUse::GymBilling && !matches!(&self.world, WorldId::Sim { .. }) {
            return Err(RecordError::WorldMismatch);
        }
        if matches!(usage, LegalUse::GymBilling | LegalUse::RecognizeRevenue)
            && (!self.status.operative() || self.jurisdiction == Jurisdiction::Undetermined
                || (!self.refund_conditions.is_empty() && refund_exposure.is_none())
                || (matches!(self.status, LegalStatus::VacatedOrRemanded { vacatur: false })
                    && refund_exposure.is_none())
                || (usage == LegalUse::RecognizeRevenue && !self.status.final_without_review()
                    && refund_exposure.is_none())) {
            return Err(RecordError::LegalStatusInsufficient);
        }
        Ok(LegalUseAdmission {
            source: self.id, operative: self.status.operative(), status: self.status,
            conditions: self.conditions.clone(),
            refund_conditions: self.refund_conditions.clone(), refund_exposure: refund_exposure.map(|exposure| exposure.reference.claim.clone()),
        })
    }
}

/// One externally resolved authority witness, including an invalidation cut.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LegalWitness {
    pub digest: Digest,
    pub invalidated_at_sequence: Option<u64>,
}
#[derive(Clone)]
pub struct AdmittedLegalVersion {
    pub fact: LegalFact,
    pub admitted_sequence: u64,
    pub ordinal: u32,
    pub available_to_decider: AvailabilityTime,
    pub witness: LegalWitness,
}
impl fmt::Debug for AdmittedLegalVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AdmittedLegalVersion").finish_non_exhaustive()
    }
}
#[derive(Clone)]
pub struct LegalHistory {
    versions: Vec<AdmittedLegalVersion>,
}
impl fmt::Debug for LegalHistory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LegalHistory").finish_non_exhaustive()
    }
}
impl LegalHistory {
    /// Consume a complete history for one instrument. The authority owner
    /// supplies original-decider availability and the context sequence mapping.
    pub fn from_admitted(mut versions: Vec<AdmittedLegalVersion>) -> Result<Self, RecordError> {
        if versions.len() > MAX_LEGAL_VERSIONS { return Err(RecordError::Invalid("legal version bound")); }
        let references = versions.iter().try_fold(0_usize, |sum, version|
            sum.checked_add(version.fact.history.len()).ok_or(RecordError::Invalid("legal lineage bound")))?;
        bound(references)?;
        if versions.is_empty() { return Err(RecordError::Invalid("empty legal history")); }
        versions.sort_by_key(|version| (version.admitted_sequence, version.ordinal));
        if versions.windows(2).any(|pair| (pair[0].admitted_sequence, pair[0].ordinal) == (pair[1].admitted_sequence, pair[1].ordinal)) {
            return Err(RecordError::Invalid("ambiguous authority sequence and ordinal"));
        }
        let first = &versions[0].fact;
        let mut known: BTreeMap<LegalFactId, &AdmittedLegalVersion> = BTreeMap::new();
        for version in &versions {
            nonzero(version.witness.digest)?;
            if !version.fact.verify_identity() { return Err(RecordError::Invalid("legal content identity")); }
            if version.fact.world() != first.world() { return Err(RecordError::WorldMismatch); }
            if version.fact.spec.kind != first.spec.kind || version.fact.spec.issuer != first.spec.issuer
                || version.fact.spec.instrument.identity != first.spec.instrument.identity {
                return Err(RecordError::Invalid("history mixes distinct legal instruments"));
            }
            if let Some(parent) = version.fact.supersedes() {
                let predecessor = known.get(&parent).ok_or(RecordError::Invalid("missing or future predecessor"))?;
                let mut expected = predecessor.fact.history.clone(); expected.push(parent);
                if version.fact.history != expected {
                    return Err(RecordError::Invalid("inconsistent supersession chain"));
                }
            }
            if known.insert(version.fact.id, version).is_some() {
                return Err(RecordError::Invalid("duplicate legal record"));
            }
        }
        Ok(Self { versions })
    }

    /// Select at an effective instant and an independent original knowledge cut.
    /// This point query cannot silently price an interval across a legal change.
    /// Current disclosure wraps the selection and every resulting diagnostic.
    pub fn project_at(
        &self, world: &WorldId, effective: Instant, cut: &QueryCut, context: &ViewContext<'_>,
    ) -> Result<Projected<Result<LegalView, RecordError>>, ClaimError> {
        let eligible: Vec<_> = self.versions.iter().filter(|version|
            version.admitted_sequence <= cut.sequence()
                && version.available_to_decider.available_by(cut.at())
                && version.fact.spec.act.time().available_by(cut.at())
        ).collect();
        let relevant: Vec<_> = eligible.iter().copied().filter(|version|
            version.fact.spec.time.effective().contains(effective)
                || version.fact.revision.is_some_and(|(_, replaced)| replaced.contains(effective))
        ).collect();
        if relevant.is_empty() { return guard(None, context, || Err(RecordError::LegalStatusInsufficient)); }
        let mut label = Label::public();
        let mut rights = RightsManifest::new([])?;
        for version in &relevant {
            let (Ok(joined_label), Ok(joined_rights)) =
                (label.join(&version.fact.spec.confidentiality), rights.join(&version.fact.spec.rights))
            else { return Ok(Projected::NotFound); };
            label = joined_label; rights = joined_rights;
        }
        let first = relevant[0];
        let mut fingerprint = Canonical::new(b"fpline.legal-selection/1\0");
        fingerprint.text(cut.anchor().as_str()); fingerprint.u64(cut.sequence());
        fingerprint.i64(cut.at().unix_seconds()); fingerprint.i64(effective.unix_seconds());
        fingerprint.count(relevant.len());
        for version in &relevant { fingerprint.digest(version.fact.id.digest()); }
        // All active records have individually bounded bodies; only their fixed
        // size identities are encoded here, so the bound cannot be exceeded.
        let digest = match fingerprint.finish() {
            Ok(bytes) => hash(&bytes),
            Err(_) => return Ok(Projected::NotFound),
        };
        guard(Some(GuardedOutput {
            world: first.fact.world(), label: &label, existence: &Existence::ContentOnly,
            digest, rights: &rights,
        }), context, || {
            guard_named_record(context)?;
            if first.fact.world() != world { return Err(RecordError::WorldMismatch); }
            if relevant.iter().any(|version| version.witness.invalidated_at_sequence
                .is_some_and(|sequence| sequence <= cut.sequence())) {
                return Err(RecordError::StaleAnchor);
            }
            let superseded: BTreeSet<_> = eligible.iter()
                .filter(|version| version.fact.revision.is_some_and(|(_, replaced)| replaced.contains(effective)))
                .filter_map(|version| version.fact.supersedes()).collect();
            let leaves: Vec<_> = relevant.iter().filter(|candidate|
                candidate.fact.spec.time.effective().contains(effective)
                    && !superseded.contains(&candidate.fact.id)
            ).collect();
            if leaves.len() != 1 { return Err(RecordError::LegalStatusInsufficient); }
            let selected = leaves[0];
            let ancestors: BTreeSet<_> = selected.fact.history.iter().copied().collect();
            if eligible.iter().any(|version| {
                (version.fact.id == selected.fact.id || ancestors.contains(&version.fact.id))
                    && version.witness.invalidated_at_sequence.is_some_and(|seq| seq <= cut.sequence())
            }) { return Err(RecordError::StaleAnchor); }
            let mut view = selected.fact.view()?;
            view.eligibility = Some(LegalEligibility { cut: cut.clone(), effective, witness: selected.witness.digest });
            Ok(view)
        })
    }
}

macro_rules! exact_legal_outputs {
    ($($name:ty),+ $(,)?) => {$(
        impl fpline_units::ClassifiedOutput for $name {
            const OUTPUT_CLASS: fpline_units::OutputClass = fpline_units::OutputClass::Exact;
        }
    )+};
}
exact_legal_outputs!(
    LegalFactId, LegalKind, Issuer, LegalInstrument, RecordedIssuerAct, LegalPayload,
    LegalPayloadView, Retroactivity, Jurisdiction, RecordTruth,
    LegalRecordSupport, LegalFactSpec, LegalChange, RefundResolution,
    LegalFact, LegalView, AdmittedLegalExposure, LegalUse, LegalUseAdmission, LegalWitness,
    AdmittedLegalVersion, LegalHistory,
);
