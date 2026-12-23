//! Each command names logical slots. No subsequent command depends on a hash
//! or insertion ordinal, so a failing trace can be reduced and replayed.
use super::corridor::*;
use fpline_core::{RuntimeId, hash::hash};
use fpline_firm::{Error, algebra::*};
use fpline_units::TimeBasis;
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Filing {
    Valid, NoEnvelope, NoCertificate, MinimumBill, OtherSupport, OtherBoundary, Both,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Clock { OnTime, Late, OffCycle }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Action {
    Issue(Slot, i64, Filing),
    Segment { parent: Slot, ab: Slot, bc: Slot },
    Flex(Slot, Route, i64),
    Release(Slot, Slot, i64),
    Rerelease(Slot, Slot, i64),
    Recall { id: Slot, amount: i64, total: bool, scheduled: i64, clock: Clock },
    Permanent(Slot, bool),
    Expire(Slot, bool),
    Rofr { id: Slot, next: Slot, price: i64, late: bool },
}

pub(super) const ORPHAN: Slot = 255;
pub(super) type Keys = BTreeMap<Slot, RuntimeId>;

impl Action {
    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Issue(..) => "issue",
            Self::Segment { .. } => "segment",
            Self::Flex(..) => "flex",
            Self::Release(..) => "release",
            Self::Rerelease(..) => "rerelease",
            Self::Recall { .. } => "recall",
            Self::Permanent(..) => "permanent",
            Self::Expire(..) => "expire",
            Self::Rofr { .. } => "rofr",
        }
    }

    pub(super) fn input(self) -> Option<Slot> {
        match self {
            Self::Issue(..) => None,
            Self::Segment { parent: id, .. } | Self::Flex(id, ..) | Self::Release(id, ..)
            | Self::Rerelease(id, ..) | Self::Recall { id, .. } | Self::Permanent(id, _)
            | Self::Expire(id, _) | Self::Rofr { id, .. } => Some(id),
        }
    }

    pub(super) fn ok(self) -> Command { Command { action: self, refusal: None } }
    pub(super) fn refuses(self, code: u16) -> Command { Command { action: self, refusal: Some(code) } }
}

pub(super) fn recall(id: Slot, amount: i64, total: bool, scheduled: i64) -> Action {
    Action::Recall { id, amount, total, scheduled, clock: Clock::OnTime }
}

pub(super) fn renew(price: i64, late: bool) -> Action {
    Action::Rofr { id: 0, next: 90, price, late }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Command {
    pub action: Action,
    pub refusal: Option<u16>,
}

pub(super) struct Commit {
    pub tree: Rights,
    pub created: Vec<(Slot, RuntimeId)>,
    pub notice: Option<RecallNotice>,
    pub priority: Option<Priority>,
}

impl Commit {
    fn changed(tree: Rights) -> Self {
        Self { tree, created: vec![], notice: None, priority: None }
    }
    fn created(slot: Slot, (tree, id): (Rights, RuntimeId)) -> Self {
        Self { created: vec![(slot,id)], ..Self::changed(tree) }
    }
}

pub(super) fn apply(c: &Corridor, tree: &Rights, keys: &Keys, action: Action) -> Result<Commit, Error> {
    use Action::*;
    use Filing::*;
    Ok(match action {
        Issue(id, daily, filing) => {
            let mut g = c.grant(id, daily, Route::Ac.path());
            if let Standing::New { certificate, envelope, .. } = &mut g.standing {
                if filing == NoCertificate { *certificate = None; }
                if filing == NoEnvelope { *envelope = None; }
            }
            if filing == MinimumBill { g.agreement.minimum_bill = Some(clause("min-bill")); }
            if matches!(filing, OtherSupport | Both) { g.basis = TimeBasis::PhysicalDuration; }
            if matches!(filing, OtherBoundary | Both) { g.term = c.foreign.clone(); }
            Commit::created(id, tree.issue(g)?)
        }
        Segment { parent, ab, bc } => {
            let (tree, [left, right]) = tree.segment(&keys[&parent], &point("B"), &c.short)?;
            Commit { created: vec![(ab, left), (bc, right)], ..Commit::changed(tree) }
        }
        Flex(id, route, together) => {
            let (tree, p) = tree.flex(&keys[&id], &route.path(), q(together))?;
            Commit { priority: Some(p), ..Commit::changed(tree) }
        }
        Release(from, to, amount) | Rerelease(from, to, amount) => {
            let right = if from == ORPHAN {
                RuntimeId::parse(&format!("cr_{}", hash(b"absent right"))).unwrap()
            } else {
                keys[&from].clone()
            };
            let mut offer = c.offer(&right, from, to, amount);
            if from != ORPHAN {
                offer.releasing = tree.get(&right)?.holder().clone();
            }
            let acquired = c.acquire(offer)?;
            let next = if matches!(action, Release(..)) {
                tree.release(&acquired)?
            } else {
                tree.rerelease(&acquired)?
            };
            Commit::created(to, next)
        }
        Recall { id, amount, total, scheduled, clock } => {
            let shift = if clock == Clock::Late { -3599 } else { -3600 };
            let told = c.cycle.nominations().checked_add_seconds(shift).unwrap();
            let effective = c.cycle.flow_start();
            let at = if clock == Clock::OffCycle {
                effective.checked_add_seconds(-1).unwrap()
            } else { effective };
            let elapsed = Elapsed::opening(&c.days[1]).flow(q(scheduled), at)?;
            let (tree, notice) = tree.recall(&fpline_firm::algebra::Recall {
                right: &keys[&id], cycle: &c.cycle, told,
                cut: if total { Cut::DayTotal(q(amount)) } else { Cut::Rate(q(amount)) },
                elapsed: &elapsed, scheduled: q(scheduled), penalties: false,
            })?;
            Commit { notice: Some(notice), ..Commit::changed(tree) }
        }
        Permanent(id, consent) => {
            Commit::changed(tree.permanent(&keys[&id], &Consent {
                agreed: consent.then(|| fact("consented")), creditworthy: Some(fact("credit")),
            })?)
        }
        Expire(id, early) => {
            let end = tree.get(&keys[&id])?.term().over().end();
            let now = if early { end.checked_add_seconds(-1).unwrap() } else { end };
            Commit::changed(tree.expire(&keys[&id], now)?)
        }
        Rofr { id, next, price, late } => {
            let m = Match {
                notice: date(if late { "2031-07-01" } else { "2031-03-01" }),
                offers: Vec::new(), matching: Renewal { term: c.renewal.clone(), rate: cents(price) },
                agreement: c.grant(id, 1, Route::Ac.path()).agreement, executed: Some(fact("renewed")),
            };
            Commit::created(next, tree.rofr(&keys[&id], &m, &c.rates)?)
        }
    })
}
