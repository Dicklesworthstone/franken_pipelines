//! BD-124. Separate a signed benefit from the entitlement to keep it.
//! The service verifies the cited XML and the owner's exact interpretation.
//! This kernel checks the governing interval and computes no tariff status.
pub mod compressor;
pub mod recovery;

use crate::TariffFlags;
use fpline_claim::{
    LegalFactId, LegalIntervalSegment, LegalIntervalSelection, LegalKind, LegalPayloadView,
    LegalUse, QueryCut, ScopeId, SourceSha256,
};
use fpline_core::{Digest, WorldId, hash::hash};
use fpline_formats::json::{Value, encode_sorted};
use fpline_money::{Rational as Q, UnitError};
use fpline_time::TimeInterval;
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    MissingCapture,
    UnauthorizedFormula,
    InsufficientStatus,
    Edit,
    Incompatible,
    Arithmetic,
}
impl Error {
    pub fn refusal(self) -> u16 {
        match self {
            Self::MissingCapture => 286,
            Self::UnauthorizedFormula => 704,
            Self::InsufficientStatus => 222,
            Self::Edit => 108,
            Self::Incompatible | Self::Arithmetic => 180,
        }
    }
}
impl From<UnitError> for Error {
    fn from(_: UnitError) -> Self {
        Self::Arithmetic
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Unit {
    Dth,
    UsdMinor,
    CadMinor,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Benefit {
    pub unit: Unit,
    pub amount: Q,
}

impl Benefit {
    /// Only matched tariff assessments belong here. A filed recovery alone
    /// cannot supply a determinant or an approved reimbursement fraction.
    pub fn fixed_fuel(fraction: Q, receipts: Q, used: Q, signed_lauf: Q) -> Result<Self, Error> {
        if !fraction_of_one(fraction) || receipts.numerator() < 0 || used.numerator() < 0 {
            return Err(Error::Incompatible);
        }
        Ok(Self {
            unit: Unit::Dth,
            amount: fraction
                .checked_mul(receipts)?
                .checked_sub(used)?
                .checked_sub(signed_lauf)?,
        })
    }

    pub fn unattributed(self) -> Split {
        Split {
            unit: self.unit,
            owner: Q::ZERO,
            holder: Q::ZERO,
            system: self.amount,
        }
    }
}

fn fraction_of_one(q: Q) -> bool {
    q.numerator() >= 0 && q.numerator().unsigned_abs() <= q.denominator()
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Split {
    pub unit: Unit,
    pub owner: Q,
    pub holder: Q,
    pub system: Q,
}
impl Split {
    pub fn total(self) -> Result<Q, Error> {
        Ok(self
            .owner
            .checked_add(self.holder)?
            .checked_add(self.system)?)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Rule {
    FixedRetention,
    Tracker,
    CosEmbedded,
    ContractFixed,
    PassThrough,
}
impl Rule {
    pub fn class(self) -> &'static str {
        match self {
            Self::FixedRetention => "fixed_retention",
            Self::Tracker => "tracker_with_true_up",
            Self::CosEmbedded => "cos_embedded",
            Self::ContractFixed => "contract_fixed",
            Self::PassThrough => "pass_through",
        }
    }

    pub fn holding(self) -> &'static str {
        match self {
            Self::FixedRetention => "until_next_rate_case",
            Self::Tracker => "until_authorized_settlement",
            Self::CosEmbedded => "until_reset",
            Self::ContractFixed => "contract_term",
            Self::PassThrough => "none",
        }
    }

    fn owner_keeps_principal(self) -> bool {
        matches!(
            self,
            Self::FixedRetention | Self::CosEmbedded | Self::ContractFixed
        )
    }

    /// Arithmetic only. For objective admission use CaptureAttribution.
    pub fn split(self, benefit: Benefit) -> Result<Split, Error> {
        match (self, benefit.unit) {
            (Self::FixedRetention, Unit::UsdMinor | Unit::CadMinor)
            | (Self::CosEmbedded, Unit::Dth) => return Err(Error::Incompatible),
            _ => (),
        }
        let owner = if self.owner_keeps_principal() {
            benefit.amount
        } else {
            Q::ZERO
        };
        Ok(Split {
            unit: benefit.unit,
            owner,
            holder: benefit.amount.checked_sub(owner)?,
            system: Q::ZERO,
        })
    }
}

/// Principal stays with shippers, including a negative recovery. The two
/// signed cash effects require independent support and never reduce the
/// outstanding balance a second time. Settlement credits are positive.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TrackerPeriod {
    pub opening_credit: Q,
    pub recovery: Q,
    pub eligible_cost: Q,
    pub separately_settled: Q,
}
impl TrackerPeriod {
    pub fn closing_credit(self) -> Result<Q, Error> {
        // As in the Page 520 ledger, a negative true-up is part of recovery.
        // Separately settled credits are payments to shippers, never debits.
        if self.separately_settled.numerator() < 0 {
            return Err(Error::Incompatible);
        }
        Ok(self
            .opening_credit
            .checked_add(self.recovery)?
            .checked_sub(self.eligible_cost)?
            .checked_sub(self.separately_settled)?)
    }
}

/// Separately cited owner cash flows, in signed minor units. Positive is
/// received by the owner. An open credit is owed to the shipper, not income.
/// D-24 discount factors for settlement must come from the frozen scenario,
/// ordered by increasing rate. Never discount a physical balance as cash.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TrackerCash {
    pub timing_now: Q,
    pub interest_at_settlement: Q,
    pub deferred_credit: Q,
    pub provisional_factor: Q,
    pub settlement_factors: [Q; 3],
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ProvisionalCash {
    pub provisional_owner: Q,
    pub provisional_liability: Q,
    pub owner_effects: [Q; 3],
    pub balance_liability: [Q; 3],
}
impl ProvisionalCash {
    pub fn stable_sign(self) -> bool {
        self.owner_effects
            .iter()
            .all(|v| v.numerator().signum() == self.provisional_owner.numerator().signum())
    }
}
impl TrackerCash {
    pub fn provisional(self, authority: &CaptureAttribution) -> Result<ProvisionalCash, Error> {
        if authority.rule != Rule::Tracker {
            return Err(Error::MissingCapture);
        }
        if self.provisional_factor.numerator() <= 0 {
            return Err(Error::Incompatible);
        }
        let mut output = ProvisionalCash {
            provisional_owner: self.timing_now.checked_add(
                self.interest_at_settlement
                    .checked_mul(self.provisional_factor)?,
            )?,
            provisional_liability: self.deferred_credit.checked_mul(self.provisional_factor)?,
            owner_effects: [Q::ZERO; 3],
            balance_liability: [Q::ZERO; 3],
        };
        let mut previous = None;
        for (index, factor) in self.settlement_factors.into_iter().enumerate() {
            if factor.numerator() <= 0 {
                return Err(Error::Incompatible);
            }
            if let Some(last) = previous
                && factor.checked_sub(last)?.numerator() > 0
            {
                return Err(Error::Incompatible);
            }
            previous = Some(factor);
            output.owner_effects[index] = self
                .timing_now
                .checked_add(self.interest_at_settlement.checked_mul(factor)?)?;
            output.balance_liability[index] = self.deferred_credit.checked_mul(factor)?;
        }
        Ok(output)
    }
}

/// AM-50's labelled laboratory calculation. It returns no claim, authority
/// token or objective admission. Both alternatives use the same draw.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MarketDraw {
    pub basis_minor_per_unit: Q,
    pub eligible_quantity: Q,
    pub total_surplus: Benefit,
    /// The holder's available recourse alternative in the same minor units.
    pub recourse_floor_minor: Option<Q>,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BasisFormula {
    pub alpha: Q,
    pub threshold_minor_per_unit: Q,
    pub cap_minor_per_unit: Q,
}
impl BasisFormula {
    pub fn illustrate(self, draw: MarketDraw) -> Result<Split, Error> {
        if !fraction_of_one(self.alpha)
            || self.cap_minor_per_unit.numerator() < 0
            || draw.eligible_quantity.numerator() < 0
            || draw.total_surplus.unit == Unit::Dth
        {
            return Err(Error::Incompatible);
        }
        let spread = draw
            .basis_minor_per_unit
            .checked_sub(self.threshold_minor_per_unit)?;
        let positive = if spread.numerator() > 0 {
            spread
        } else {
            Q::ZERO
        };
        let marginal = self.alpha.checked_mul(positive)?;
        let rate = if marginal.checked_sub(self.cap_minor_per_unit)?.numerator() > 0 {
            self.cap_minor_per_unit
        } else {
            marginal
        };
        let owner = rate.checked_mul(draw.eligible_quantity)?;
        let holder = draw.total_surplus.amount.checked_sub(owner)?;
        let floor = draw
            .recourse_floor_minor
            .ok_or(Error::UnauthorizedFormula)?;
        if holder.checked_sub(floor)?.numerator() < 0 {
            return Err(Error::UnauthorizedFormula);
        }
        Ok(Split {
            unit: draw.total_surplus.unit,
            owner,
            holder,
            system: Q::ZERO,
        })
    }
}

/// The rule is a versioned interpretation of one source span. The consumer
/// proves the locator, bytes and service scope before calling from_selection.
pub struct Interpretation {
    pub term: ScopeId,
    pub rule: Rule,
    pub fact: LegalFactId,
    pub instrument: ScopeId,
    pub source: SourceSha256,
    pub span: SourceSha256,
    pub mapping: SourceSha256,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CaptureAttribution {
    world: WorldId,
    cut: QueryCut,
    interval: TimeInterval,
    segmented: bool,
    term: ScopeId,
    rule: Rule,
    fact: LegalFactId,
    version: ScopeId,
    interpretation: SourceSha256,
    body: Vec<u8>,
    digest: Digest,
    previous: Option<Digest>,
}

impl CaptureAttribution {
    pub fn from_selection(
        spec: Interpretation,
        selected: &LegalIntervalSelection,
        previous: Option<&Self>,
    ) -> Result<Self, Error> {
        let [segment] = selected.segments() else {
            return Err(Error::InsufficientStatus);
        };
        if segment.interval() != selected.interval() {
            return Err(Error::InsufficientStatus);
        }
        Self::from_segment(spec, selected, segment, previous)
    }

    fn from_segment(
        spec: Interpretation,
        selected: &LegalIntervalSelection,
        segment: &LegalIntervalSegment,
        previous: Option<&Self>,
    ) -> Result<Self, Error> {
        let view = segment.view();
        if view.id() != spec.fact
            || view.instrument().identity != spec.instrument
            || !matches!(
                view.kind(),
                LegalKind::TariffRecord
                    | LegalKind::RateComponent
                    | LegalKind::ContractTerm
                    | LegalKind::Settlement
            )
            || !view.provenance().sources.contains(&spec.source)
            || !view.conditions().is_empty()
            || view.require_use(LegalUse::RecognizeRevenue, None).is_err()
        {
            return Err(Error::InsufficientStatus);
        }
        let LegalPayloadView::Clause {
            locator,
            text_sha256,
        } = view.payload()
        else {
            return Err(Error::InsufficientStatus);
        };
        if *text_sha256 != spec.span || locator.trim().is_empty() {
            return Err(Error::InsufficientStatus);
        }
        if let Some(old) = previous
            && (old.world != *selected.world()
                || old.cut.sequence() > selected.cut().sequence()
                || old.term != spec.term
                || old.fact == spec.fact
                || !view.history().contains(&old.fact))
        {
            return Err(Error::Edit);
        }
        let previous = previous.map(|old| old.digest);
        let text = |s: &str| Value::string(s);
        let body = encode_sorted(&Value::Object(vec![
            ("schema".into(), text("fpline.capture-attribution/1")),
            ("term".into(), text(spec.term.as_str())),
            ("world".into(), text(&selected.world().to_string())),
            ("anchor".into(), text(selected.cut().anchor().as_str())),
            (
                "legal_sequence".into(),
                Value::Number(selected.cut().sequence().to_string()),
            ),
            ("class".into(), text(spec.rule.class())),
            ("clause".into(), text(locator)),
            ("legal_fact".into(), text(&spec.fact.to_string())),
            ("legal_status".into(), text("final_without_review")),
            ("instrument".into(), text(spec.instrument.as_str())),
            ("version".into(), text(view.instrument().version.as_str())),
            ("source_sha256".into(), text(&spec.source.to_hex())),
            ("span_sha256".into(), text(&spec.span.to_hex())),
            ("interpretation_sha256".into(), text(&spec.mapping.to_hex())),
            ("selection".into(), text(&selected.fingerprint().to_hex())),
            (
                "from_unix_secs".into(),
                Value::Number(segment.interval().start().unix_seconds().to_string()),
            ),
            (
                "until_unix_secs".into(),
                Value::Number(segment.interval().end().unix_seconds().to_string()),
            ),
            (
                "owner_principal_share".into(),
                Value::Number(
                    (if spec.rule.owner_keeps_principal() {
                        "1"
                    } else {
                        "0"
                    })
                    .into(),
                ),
            ),
            ("holding_period".into(), text(spec.rule.holding())),
            (
                "supersedes".into(),
                previous.map_or(Value::Null, |id| text(&format!("cat_{id}"))),
            ),
            ("flags".into(), TariffFlags::new().to_json()),
        ]))
        .map_err(|_| Error::Incompatible)?;
        Ok(Self {
            world: selected.world().clone(),
            cut: selected.cut().clone(),
            interval: segment.interval(),
            segmented: selected.segments().len() > 1,
            term: spec.term,
            rule: spec.rule,
            fact: spec.fact,
            version: view.instrument().version.clone(),
            interpretation: spec.mapping,
            digest: hash(&body),
            body,
            previous,
        })
    }
    pub fn id(&self) -> String {
        format!("cat_{}", self.digest)
    }
    pub fn body(&self) -> &[u8] {
        &self.body
    }
    pub fn rule(&self) -> Rule {
        self.rule
    }
    pub fn interval(&self) -> TimeInterval {
        self.interval
    }
    /// A consumer applying one rule must not pick a convenient segment of
    /// a schedule, cross worlds or extrapolate beyond the selection.
    pub fn single_cut_for(&self, world: &WorldId, period: TimeInterval) -> Option<&QueryCut> {
        (!self.segmented && self.world == *world && self.interval.contains_interval(period))
            .then_some(&self.cut)
    }
    pub fn fact(&self) -> LegalFactId {
        self.fact
    }
    pub fn version(&self) -> &ScopeId {
        &self.version
    }
    pub fn interpretation(&self) -> SourceSha256 {
        self.interpretation
    }
    pub fn term(&self) -> &ScopeId {
        &self.term
    }
    pub fn decision_reference(&self) -> fpline_formats::decision_header::CaptureAttribution {
        fpline_formats::decision_header::CaptureAttribution {
            cat_id: self.id(),
            authority_citation: self.fact.to_string(),
        }
    }
}

/// A complete legal partition at one knowledge cut. The selection owns the
/// boundaries. An interpretation can neither reorder nor extend a version.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CaptureSchedule(Vec<CaptureAttribution>);

impl CaptureSchedule {
    pub fn from_selection(
        specs: Vec<Interpretation>,
        selected: &LegalIntervalSelection,
    ) -> Result<Self, Error> {
        let first = specs.first().ok_or(Error::MissingCapture)?;
        if specs.len() != selected.segments().len()
            || specs.iter().any(|s| {
                s.term != first.term
                    || s.instrument != first.instrument
                    || s.mapping != first.mapping
            })
        {
            return Err(Error::InsufficientStatus);
        }
        let entries = specs
            .into_iter()
            .zip(selected.segments())
            .map(|(spec, segment)| CaptureAttribution::from_segment(spec, selected, segment, None))
            .collect::<Result<_, _>>()?;
        Ok(Self(entries))
    }

    pub fn periods(&self) -> &[CaptureAttribution] {
        &self.0
    }
}

#[derive(PartialEq)]
enum Proof {
    Single(Option<Digest>),
    // Keep each amount as well as each citation. Equal totals can conceal
    // an edit to the allocation between two rate periods.
    Schedule(Vec<(Digest, Split)>),
}

/// A term appears once. Idempotent replay is allowed. Changing the claim
/// requires an explicit successor and every rejected operation leaves the
/// previous value available.
#[derive(Default)]
pub struct Objective {
    snapshot: Option<(WorldId, QueryCut)>,
    entries: BTreeMap<ScopeId, (Proof, Split)>,
}

impl Objective {
    pub fn record(
        &mut self,
        term: ScopeId,
        benefit: Benefit,
        capture: Option<&CaptureAttribution>,
        require_owner: bool,
    ) -> Result<Split, Error> {
        let (id, previous, split) = match capture {
            Some(cat) if cat.term == term && !cat.segmented => {
                if self.snapshot.as_ref().is_some_and(|(world, cut)| {
                    *world != cat.world
                        || (*cut != cat.cut && (self.entries.len() != 1 || cat.previous.is_none()))
                }) {
                    return Err(Error::Incompatible);
                }
                if require_owner && !cat.rule.owner_keeps_principal() {
                    return Err(Error::MissingCapture);
                }
                (Some(cat.digest), cat.previous, cat.rule.split(benefit)?)
            }
            Some(_) => return Err(Error::MissingCapture),
            None if require_owner => return Err(Error::MissingCapture),
            None => (None, None, benefit.unattributed()),
        };
        if let Some((current, value)) = self.entries.get(&term) {
            if *current == Proof::Single(id) && *value == split {
                return Ok(split);
            }
            if previous.is_none() || *current != Proof::Single(previous) {
                return Err(Error::Edit);
            }
        } else if previous.is_some() {
            return Err(Error::Edit);
        }
        if let Some(cat) = capture {
            self.snapshot = Some((cat.world.clone(), cat.cut.clone()));
        }
        self.entries.insert(term, (Proof::Single(id), split));
        Ok(split)
    }

    /// Admit dated benefits atomically. An annual residual cannot be
    /// apportioned by days or assigned to whichever version came last.
    pub fn record_schedule(
        &mut self,
        term: ScopeId,
        schedule: &CaptureSchedule,
        benefits: &[(TimeInterval, Benefit)],
        require_owner: bool,
    ) -> Result<Split, Error> {
        let periods = schedule.periods();
        let first = periods.first().ok_or(Error::MissingCapture)?;
        if first.term != term || periods.len() != benefits.len() {
            return Err(Error::MissingCapture);
        }
        if periods.len() == 1 && benefits[0].0 == first.interval {
            return self.record(term, benefits[0].1, Some(first), require_owner);
        }
        if self
            .snapshot
            .as_ref()
            .is_some_and(|(w, c)| *w != first.world || *c != first.cut)
        {
            return Err(Error::Incompatible);
        }
        let mut total = Benefit {
            unit: benefits[0].1.unit,
            amount: Q::ZERO,
        }
        .unattributed();
        let mut proof = Vec::with_capacity(periods.len());
        for (cat, &(interval, benefit)) in periods.iter().zip(benefits) {
            if interval != cat.interval || benefit.unit != total.unit {
                return Err(Error::Incompatible);
            }
            if require_owner && !cat.rule.owner_keeps_principal() {
                return Err(Error::MissingCapture);
            }
            let split = cat.rule.split(benefit)?;
            total.owner = total.owner.checked_add(split.owner)?;
            total.holder = total.holder.checked_add(split.holder)?;
            proof.push((cat.digest, split));
        }
        let entry = (Proof::Schedule(proof), total);
        if let Some(current) = self.entries.get(&term) {
            return if *current == entry {
                Ok(total)
            } else {
                Err(Error::Edit)
            };
        }
        self.snapshot = Some((first.world.clone(), first.cut.clone()));
        self.entries.insert(term, entry);
        Ok(total)
    }
    pub fn totals(&self, unit: Unit) -> Result<Split, Error> {
        let mut result = Benefit {
            unit,
            amount: Q::ZERO,
        }
        .unattributed();
        for (_, split) in self.entries.values().filter(|(_, s)| s.unit == unit) {
            result.owner = result.owner.checked_add(split.owner)?;
            result.holder = result.holder.checked_add(split.holder)?;
            result.system = result.system.checked_add(split.system)?;
        }
        Ok(result)
    }
}
