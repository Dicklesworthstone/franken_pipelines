//! BD-338. Exact settlement on a frozen point-day. All access decisions,
//! tariff window resolution, idempotent posting and title close live upstream.
use fpline_claim::{LegalFactId, LegalKind, LegalPayloadView, LegalUse, LegalView};
use fpline_core::{Digest, MeasurementVintageId, PointId, hash::hash};
use fpline_formats::allocation::{
    Allocation, AllocationMethod as WireMethod, AllocationParty, AllocationState, GasDayKey,
    MeasurementVintage, ReceiptRef, ScheduledQuantity,
};
use fpline_registry::{DeterminismClass, Registry, ToleranceKind};
use fpline_units::Rational as Q;
use std::collections::BTreeSet;
use std::sync::{Arc, OnceLock};

mod split;
use split::Part;
pub const IDENTITY: &str = "TOL-ALLOCATION-IDENTITY";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u16)]
pub enum Error {
    AllocationIncomplete = 101,
    TitleUnbalanced = 102,
    Support = 103,
    EditNotSupersede = 108,
    ClosedVintageMutation = 141,
    CorrectionOutsideWindow = 142,
    MethodNotInPda = 145,
    Basis = 180,
    GasDayBoundaryMismatch = 186,
    ToleranceUnregistered = 187,
    Arithmetic = 201,
    OutOfScope = 301,
    Custody = 303,
    KeyConflict = 560,
    StaleAnchor = 561,
}
use Error::*;
type Result<T> = std::result::Result<T, Error>;

fn tolerance(id: &str) -> Result<Digest> {
    static TABLE: OnceLock<Option<Registry>> = OnceLock::new();
    let row = TABLE
        .get_or_init(|| {
            Registry::load(
                "tolerances",
                include_str!("../../../registries/tolerances.toml"),
            )
            .ok()
        })
        .as_ref()
        .and_then(|r| r.tolerance(id).ok())
        .ok_or(ToleranceUnregistered)?;
    if id != IDENTITY
        || row.kind != ToleranceKind::Absolute
        || row.class != DeterminismClass::Exact
        || row.qoi != "allocation-identity"
        || row.value.numerator() != 0
    {
        return Err(ToleranceUnregistered);
    }
    Ok(row.content_digest())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum By {
    Confirmed,
    FinalScheduled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Remainder {
    Largest,
    Rank(u32),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Method {
    Oba { account: String },
    Ranked,
    Swing { rank: u32 },
    ProRata { by: By, remainder: Remainder },
    Percentage,
    Theoretical,
    WellTest,
}

impl Method {
    pub fn wire(&self) -> WireMethod {
        match self {
            Self::Oba { .. } => WireMethod::Oba,
            Self::Ranked => WireMethod::RankOrder,
            Self::Swing { .. } => WireMethod::Swing,
            Self::ProRata { .. } => WireMethod::ProRata,
            Self::Percentage | Self::Theoretical | Self::WellTest => WireMethod::Pda,
        }
    }
    fn tag(&self) -> String {
        match self {
            Self::Oba { account } => format!("oba/{account}"),
            Self::Ranked => "ranked".into(),
            Self::Swing { rank } => format!("swing/{rank}"),
            Self::ProRata { by, remainder } => {
                let kind = match by {
                    By::Confirmed => "confirmed",
                    By::FinalScheduled => "scheduled",
                };
                let rule = match remainder {
                    Remainder::Largest => "largest".into(),
                    Remainder::Rank(i) => i.to_string(),
                };
                format!("pro-rata/{kind}/{rule}")
            }
            Self::Percentage => "percentage".into(),
            Self::Theoretical => "theoretical".into(),
            Self::WellTest => "well-test".into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Weight {
    Scheduled,
    Share(Q),
    Confirmed(Q, ReceiptRef),
    Theoretical(Q, ReceiptRef),
    WellTest(Q, ReceiptRef),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Member {
    pub rank: u32,
    pub party: AllocationParty,
    pub schedule: ScheduledQuantity,
    pub weight: Weight,
}

/// One count represents 10^-scale Dth at the named settlement basis.
/// Each posted Dth_per_d schedule is for this gas day in that same quantum.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Policy {
    pub point: PointId,
    pub day: GasDayKey,
    pub basis: String,
    pub basis_ref: String,
    pub scale: u8,
    pub scope: String,
    pub method: Method,
    pub zero_weight_rank: Option<u32>,
    pub members: Vec<Member>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Authority {
    Synthetic(Digest),
    Admitted {
        fact: LegalFactId,
        receipt: Digest,
        selection: Digest,
    },
}

/// Length delimit each variable field and separate the different receipt domains.
struct Key(Vec<u8>);
impl Key {
    fn new(domain: &str) -> Self {
        let mut k = Self(Vec::new());
        k.text(domain);
        k
    }
    fn text(&mut self, s: &str) {
        self.0.extend_from_slice(&(s.len() as u64).to_be_bytes());
        self.0.extend_from_slice(s.as_bytes());
    }
    fn digest(&mut self) -> Digest {
        hash(&self.0)
    }
}

fn source(r: &ReceiptRef) -> Result<()> {
    if r.digest == [0; 32] {
        Err(Support)
    } else {
        Ok(())
    }
}

impl Policy {
    fn index(&self, rank: u32) -> Result<usize> {
        self.members
            .binary_search_by_key(&rank, |x| x.rank)
            .map_err(|_| MethodNotInPda)
    }

    /// Canonical commitment for the operator's point-day Right. The policy
    /// binds ranks and selected schedule keys. Actual posted bytes are
    /// independently pinned in the book, so a new schedule changes the lock.
    pub fn commitment(&self) -> Result<Digest> {
        let mut k = Key::new("fpline.pda/1");
        for s in [
            self.point.as_str(),
            &self.day.to_iso(),
            &self.basis,
            &self.basis_ref,
            &self.scale.to_string(),
            &self.scope,
            &self.method.tag(),
            &self
                .zero_weight_rank
                .map(|n| n.to_string())
                .unwrap_or_default(),
        ] {
            k.text(s);
        }
        let mut members: Vec<_> = self.members.iter().collect();
        members.sort_by_key(|m| m.rank);
        for member in members {
            let AllocationParty::ShipperContract {
                shipper_id,
                contract_id,
            } = &member.party
            else {
                return Err(MethodNotInPda);
            };
            k.text(&member.rank.to_string());
            k.text(shipper_id);
            k.text(contract_id.as_str());
            k.text(member.schedule.id.as_str());
            k.text(member.schedule.nom.as_str());
            let (name, value, receipt) = match &member.weight {
                Weight::Scheduled => ("scheduled", None, None),
                Weight::Share(q) => ("share", Some(q), None),
                Weight::Confirmed(q, r) => ("confirmed", Some(q), Some(r)),
                Weight::Theoretical(q, r) => ("theoretical", Some(q), Some(r)),
                Weight::WellTest(q, r) => ("well-test", Some(q), Some(r)),
            };
            k.text(name);
            if let Some(q) = value {
                k.text(&q.numerator().to_string());
                k.text(&q.denominator().to_string());
            }
            if let Some(r) = receipt {
                source(r)?;
                k.text(r.receipt_id.as_str());
                k.0.extend_from_slice(&r.digest);
            }
        }
        Ok(k.digest())
    }

    fn determinant(&self, m: &Member) -> Result<Q> {
        use Method::*;
        let q = match (&self.method, &m.weight) {
            (
                Oba { .. }
                | Ranked
                | Swing { .. }
                | ProRata {
                    by: By::FinalScheduled,
                    ..
                },
                Weight::Scheduled,
            ) => Q::from_integer(m.schedule.qty.mantissa),
            (Percentage, Weight::Share(v))
            | (
                ProRata {
                    by: By::Confirmed, ..
                },
                Weight::Confirmed(v, _),
            )
            | (Theoretical, Weight::Theoretical(v, _))
            | (WellTest, Weight::WellTest(v, _)) => *v,
            _ => return Err(MethodNotInPda),
        };
        if q.numerator() < 0 {
            return Err(MethodNotInPda);
        }
        Ok(q)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Selection {
    pub method: Method,
    pub book: Digest,
    pub measurement: MeasurementVintageId,
    pub vintage: u32,
    pub measurement_digest: Digest,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Inputs {
    policy: Policy,
    authority: Authority,
    tolerance: Digest,
    book: Digest,
    weights: Vec<u128>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Prepared(Arc<Inputs>);

impl Prepared {
    pub fn synthetic(
        policy: Policy,
        clause: Digest,
        allowed_scope: &str,
        tolerance_id: &str,
    ) -> Result<Self> {
        if clause.as_bytes() == &[0; 32] {
            return Err(Support);
        }
        Self::prepare(
            policy,
            Authority::Synthetic(clause),
            allowed_scope,
            tolerance_id,
        )
    }

    /// The caller resolves the right at the applicable world, cut and
    /// effective instant. A raw lf_ string cannot authorize an allocation.
    pub fn admitted(
        policy: Policy,
        view: &LegalView,
        allowed_scope: &str,
        tolerance_id: &str,
    ) -> Result<Self> {
        view.require_use(LegalUse::GymBilling, None)
            .map_err(|_| MethodNotInPda)?;
        if !matches!(
            view.kind(),
            LegalKind::TariffRecord
                | LegalKind::ContractTerm
                | LegalKind::Order
                | LegalKind::Settlement
        ) {
            return Err(MethodNotInPda);
        }
        let LegalPayloadView::Right { subject, terms } = view.payload() else {
            return Err(MethodNotInPda);
        };
        if subject.as_str() != policy.point.as_str() || *terms != policy.commitment()? {
            return Err(MethodNotInPda);
        }
        let witness = view.status_witness().map_err(|_| MethodNotInPda)?;
        let mut cut = Key::new("fpline.pda.authority/1");
        cut.text(&view.world().to_string());
        cut.text(witness.cut.anchor().as_str());
        cut.text(&witness.cut.sequence().to_string());
        cut.text(&witness.cut.at().unix_seconds().to_string());
        cut.text(
            &view
                .effective_at()
                .ok_or(MethodNotInPda)?
                .unix_seconds()
                .to_string(),
        );
        Self::prepare(
            policy,
            Authority::Admitted {
                fact: view.id(),
                receipt: witness.receipt,
                selection: cut.digest(),
            },
            allowed_scope,
            tolerance_id,
        )
    }

    fn prepare(
        mut p: Policy,
        authority: Authority,
        allowed_scope: &str,
        tolerance_id: &str,
    ) -> Result<Self> {
        let tol = tolerance(tolerance_id)?;
        GasDayKey::new(p.day.year, p.day.month, p.day.day).map_err(|_| GasDayBoundaryMismatch)?;
        if p.scope.is_empty() || p.scope != allowed_scope {
            return Err(OutOfScope);
        }
        if p.members.is_empty() {
            return Err(AllocationIncomplete);
        }
        p.members.sort_by_key(|m| m.rank);
        let mut k = Key::new("fpline.pda.book/1");
        k.text(&p.commitment()?.to_hex());
        k.text(&tol.to_hex());
        match authority {
            Authority::Synthetic(d) => {
                k.text("synthetic");
                k.text(&d.to_hex());
            }
            Authority::Admitted {
                fact,
                receipt,
                selection,
            } => {
                k.text("admitted");
                k.text(&fact.to_string());
                k.text(&receipt.to_hex());
                k.text(&selection.to_hex());
            }
        }
        let mut ranks = BTreeSet::new();
        let mut parties = BTreeSet::new();
        let mut schedules = BTreeSet::new();
        let mut noms = BTreeSet::new();
        let mut weights = Vec::with_capacity(p.members.len());
        for m in &p.members {
            let s = &m.schedule;
            if s.point != p.point {
                return Err(Support);
            }
            if s.gas_day != p.day {
                return Err(GasDayBoundaryMismatch);
            }
            if s.receipt_scope != p.scope {
                return Err(OutOfScope);
            }
            if let Some(c) = &s.curtailment_ref {
                if c.source_access_scope != p.scope {
                    return Err(Custody);
                }
                source(&c.originating_receipt)?;
            }
            if s.qty.kind != "Dth_per_d"
                || s.qty.currency.is_some()
                || s.qty.scale != p.scale
                || s.qty.basis != p.basis
                || s.qty.mantissa < 0
            {
                return Err(Basis);
            }
            if !ranks.insert(m.rank)
                || !parties.insert(&m.party)
                || !schedules.insert(&s.id)
                || !noms.insert(&s.nom)
            {
                return Err(KeyConflict);
            }
            source(s.posted_receipt.as_ref().ok_or(Support)?)?;
            k.text(&s.canonical_digest().map_err(|_| Support)?.to_hex());
            weights.push(p.determinant(m)?);
        }
        if let Some(rank) = p.zero_weight_rank {
            if !matches!(
                p.method,
                Method::ProRata { .. } | Method::WellTest | Method::Theoretical
            ) {
                return Err(MethodNotInPda);
            }
            p.index(rank)?;
        }
        match p.method {
            Method::Swing { rank }
            | Method::ProRata {
                remainder: Remainder::Rank(rank),
                ..
            } => {
                p.index(rank)?;
            }
            Method::Percentage => {
                let sum = weights
                    .iter()
                    .try_fold(Q::ZERO, |q, w| q.checked_add(*w).map_err(|_| Arithmetic))?;
                if sum != Q::ONE {
                    return Err(MethodNotInPda);
                }
            }
            _ => {}
        }
        Ok(Self(Arc::new(Inputs {
            policy: p,
            authority,
            tolerance: tol,
            book: k.digest(),
            weights: split::integers(&weights)?,
        })))
    }

    pub fn book(&self) -> Digest {
        self.0.book
    }
    pub fn policy(&self) -> &Policy {
        &self.0.policy
    }
    pub fn authority(&self) -> Authority {
        self.0.authority
    }
    pub fn tolerance_digest(&self) -> Digest {
        self.0.tolerance
    }

    fn parts(&self, measured: i128) -> Result<Vec<Part>> {
        let p = self.policy();
        let owner = match p.method {
            Method::Oba { .. } | Method::Ranked | Method::Swing { .. } => {
                let mut parts: Vec<_> = p
                    .members
                    .iter()
                    .map(|m| Part {
                        count: m.schedule.qty.mantissa,
                        residue: 0,
                    })
                    .collect();
                let diff = parts
                    .iter()
                    .try_fold(measured, |n, a| n.checked_sub(a.count).ok_or(Arithmetic))?;
                if let Method::Oba { .. } = p.method {
                    parts.push(Part {
                        count: diff,
                        residue: diff,
                    });
                } else {
                    let i = if let Method::Swing { rank } = p.method {
                        p.index(rank)?
                    } else {
                        parts.len() - 1
                    };
                    parts[i].count = parts[i].count.checked_add(diff).ok_or(Arithmetic)?;
                    if parts[i].count < 0 {
                        return Err(AllocationIncomplete);
                    }
                    parts[i].residue = diff;
                }
                return Ok(parts);
            }
            Method::ProRata {
                remainder: Remainder::Rank(rank),
                ..
            } => Some(p.index(rank)?),
            _ => None,
        };
        let zero = p.zero_weight_rank.map(|r| p.index(r)).transpose()?;
        split::split(measured, &self.0.weights, owner, zero)
    }

    fn select(&self, ms: &MeasurementVintage, pin: &Selection) -> Result<Digest> {
        let p = self.policy();
        if ms.point != p.point {
            return Err(Support);
        }
        if ms.gas_day != p.day {
            return Err(GasDayBoundaryMismatch);
        }
        if pin.method != p.method {
            return Err(MethodNotInPda);
        }
        let q = &ms.measured_qty;
        if q.kind != "Dth"
            || q.basis != p.basis
            || ms.basis_ref != p.basis_ref
            || q.scale != p.scale
            || q.currency.is_some()
            || q.mantissa < 0
        {
            return Err(Basis);
        }
        source(&ms.source_receipt)?;
        let d = ms.canonical_digest().map_err(|_| Support)?;
        if pin.book != self.book()
            || pin.measurement != ms.id
            || pin.vintage != ms.vintage
            || pin.measurement_digest != d
        {
            return Err(StaleAnchor);
        }
        Ok(d)
    }

    pub fn preview(&self, ms: &MeasurementVintage, pin: &Selection) -> Result<Settlement> {
        self.settle(ms, pin, AllocationState::Provisional, None)
    }

    pub fn bind(&self, ms: &MeasurementVintage, pin: &Selection) -> Result<Settlement> {
        self.settle(ms, pin, AllocationState::Binding, None)
    }

    fn settle(
        &self,
        ms: &MeasurementVintage,
        pin: &Selection,
        state: AllocationState,
        old: Option<&Settlement>,
    ) -> Result<Settlement> {
        let measurement = self.select(ms, pin)?;
        if old.is_none() && ms.vintage != 1 {
            return Err(StaleAnchor);
        }
        let mut k = Key::new("fpline.pda.result/1");
        k.text(&self.book().to_hex());
        k.text(&measurement.to_hex());
        k.text(state.as_str());
        let predecessor = old.map(|o| o.digest);
        if let Some(d) = predecessor {
            k.text(&d.to_hex());
        }
        let key = k.digest().to_hex();
        let p = self.policy();
        let mut rows = Vec::new();
        let mut deltas = Vec::new();
        let mut residues = Vec::new();
        for (i, part) in self
            .parts(ms.measured_qty.mantissa)?
            .into_iter()
            .enumerate()
        {
            let (party, citation) = if let Some(m) = p.members.get(i) {
                (m.party.clone(), m.schedule.curtailment_ref.clone())
            } else if let Method::Oba { account } = &p.method {
                (
                    AllocationParty::ObaOperatorAccount {
                        operator_account_id: account.clone(),
                    },
                    None,
                )
            } else {
                return Err(AllocationIncomplete);
            };
            let row = |kind: &str, n: i128, disposition, prior: Option<&str>| {
                let mut qty = ms.measured_qty.clone();
                qty.mantissa = n;
                Allocation::try_new(
                    &format!("alc_{key}_{kind}_{i}"),
                    p.point.as_str(),
                    p.day,
                    party.clone(),
                    qty,
                    p.method.wire(),
                    Some(ms.id.as_str()),
                    disposition,
                    prior,
                    citation.clone(),
                )
                .map_err(|_| Support)
            };
            let current = row("full", part.count, state, None)?;
            k.text(&current.canonical_digest().map_err(|_| Support)?.to_hex());
            rows.push(current);
            residues.push(part.residue);
            if let Some(before) = old {
                let prior = before.rows.get(i).ok_or(StaleAnchor)?;
                let diff = part
                    .count
                    .checked_sub(prior.qty.mantissa)
                    .ok_or(Arithmetic)?;
                let delta = row(
                    "delta",
                    diff,
                    AllocationState::PriorPeriodAdjusted,
                    Some(prior.id.as_str()),
                )?;
                k.text(&delta.canonical_digest().map_err(|_| Support)?.to_hex());
                deltas.push(delta);
            }
        }
        identity(
            ms.measured_qty.mantissa,
            rows.iter().map(|a| a.qty.mantissa),
        )?;
        if let Some(before) = old {
            let change = ms
                .measured_qty
                .mantissa
                .checked_sub(before.ms.measured_qty.mantissa)
                .ok_or(Arithmetic)?;
            identity(change, deltas.iter().map(|a| a.qty.mantissa))?;
        }
        let mut used = old.map(|s| s.used.clone()).unwrap_or_default();
        if !used.insert(ms.id.as_str().to_owned())
            || !used.insert(ms.source_receipt.receipt_id.as_str().to_owned())
        {
            return Err(KeyConflict);
        }
        Ok(Settlement {
            prepared: self.clone(),
            ms: ms.clone(),
            digest: k.digest(),
            predecessor,
            used,
            rows,
            deltas,
            residues,
        })
    }
}

/// A binding row is the full effective value for this vintage. Only the
/// signed delta belongs in the downstream PPA. Both retain the original
/// schedule's curtailment citation via the frozen book.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settlement {
    prepared: Prepared,
    ms: MeasurementVintage,
    digest: Digest,
    predecessor: Option<Digest>,
    // ms_ and rcpt_ are disjoint S0 namespaces. Both identify immutable
    // sources across the entire chain, including equal-quantity corrections.
    used: BTreeSet<String>,
    rows: Vec<Allocation>,
    deltas: Vec<Allocation>,
    residues: Vec<i128>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Window {
    Open,
    Expired,
}

impl Settlement {
    pub fn prepared(&self) -> &Prepared {
        &self.prepared
    }
    pub fn measurement(&self) -> &MeasurementVintage {
        &self.ms
    }
    pub fn digest(&self) -> Digest {
        self.digest
    }
    pub fn predecessor(&self) -> Option<Digest> {
        self.predecessor
    }
    pub fn rows(&self) -> &[Allocation] {
        &self.rows
    }
    pub fn deltas(&self) -> &[Allocation] {
        &self.deltas
    }
    /// Signed quanta assigned by the residue rule in the same order as rows.
    pub fn residues(&self) -> &[i128] {
        &self.residues
    }
    pub fn production_month(&self) -> String {
        format!("PM{:04}-{:02}", self.ms.gas_day.year, self.ms.gas_day.month)
    }
    pub fn ppa_subject(&self) -> Option<String> {
        self.predecessor
            .map(|_| format!("{}.ppa.{}", self.ms.point.as_str(), self.ms.id.as_str()))
    }

    /// Use the persisted predecessor and source, never a newly selected
    /// schedule. BD-160 resolves the window and checks the head at commit.
    pub fn correct(
        &self,
        expected: Digest,
        ms: &MeasurementVintage,
        pin: &Selection,
        window: Window,
    ) -> Result<Self> {
        if self.rows[0].state != AllocationState::Binding {
            return Err(EditNotSupersede);
        }
        self.prepared.select(ms, pin)?;
        if self.predecessor == Some(expected) && self.ms.id == ms.id {
            return if self.ms == *ms {
                Ok(self.clone())
            } else {
                Err(KeyConflict)
            };
        }
        if expected != self.digest {
            return Err(StaleAnchor);
        }
        if ms.vintage < self.ms.vintage {
            return Err(ClosedVintageMutation);
        }
        if ms.vintage == self.ms.vintage {
            return Err(EditNotSupersede);
        }
        if self.ms.vintage.checked_add(1) != Some(ms.vintage) {
            return Err(StaleAnchor);
        }
        if window != Window::Open {
            return Err(CorrectionOutsideWindow);
        }
        self.prepared
            .settle(ms, pin, AllocationState::Binding, Some(self))
    }

    /// Verify a supplied binding snapshot by keyed party, independent of
    /// wire order and allocation ids. Older frames may omit a citation.
    /// The recomputed rows always carry the pinned schedule's citation.
    pub fn verify(&self, supplied: &[Allocation]) -> Result<()> {
        if supplied.len() != self.rows.len() {
            return Err(AllocationIncomplete);
        }
        let mut ids = BTreeSet::new();
        let mut by_party = std::collections::BTreeMap::new();
        for a in supplied {
            a.validate().map_err(|_| Support)?;
            if !ids.insert(&a.id) || by_party.insert(&a.party, a).is_some() {
                return Err(KeyConflict);
            }
        }
        for expected in &self.rows {
            let a = by_party.get(&expected.party).ok_or(AllocationIncomplete)?;
            if a.gas_day != expected.gas_day {
                return Err(GasDayBoundaryMismatch);
            }
            if a.point != expected.point {
                return Err(Support);
            }
            if a.ms != expected.ms {
                return Err(StaleAnchor);
            }
            if a.method != expected.method {
                return Err(MethodNotInPda);
            }
            if a.curtailment_ref.is_some() && a.curtailment_ref != expected.curtailment_ref {
                return Err(Custody);
            }
            if a.qty != expected.qty || a.state != expected.state || a.supersedes.is_some() {
                return Err(AllocationIncomplete);
            }
        }
        Ok(())
    }
}

pub fn identity(measured: i128, counts: impl IntoIterator<Item = i128>) -> Result<()> {
    let sum = counts
        .into_iter()
        .try_fold(0_i128, |n, a| n.checked_add(a).ok_or(Arithmetic))?;
    if sum != measured {
        return Err(AllocationIncomplete);
    }
    Ok(())
}

/// Period title is a separate check. Its failure cannot change a settlement.
pub fn title_balance(legs: impl IntoIterator<Item = i128>) -> Result<()> {
    identity(0, legs).map_err(|e| {
        if e == AllocationIncomplete {
            TitleUnbalanced
        } else {
            e
        }
    })
}
