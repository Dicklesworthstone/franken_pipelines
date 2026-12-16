//! Readiness at one immutable book and period cut. Receipts are supplied by
//! the owning domains, never synthesized from the trial balance.
use super::{Error, Result, Workpaper};
use fpline_core::{Digest, hash::Hasher};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum Task {
    Prover,
    Tracker,
    Billing,
    Accruals,
    Plant,
    Afudc,
    Depreciation,
    Aro,
    RegAmort,
    Refund,
    Tax,
    OtherTax,
    Gaap,
    TrialBalance,
    Metrics,
    Stamp,
}
impl Task {
    pub const ORDER: [Task; 16] = [
        Self::Prover,
        Self::Tracker,
        Self::Billing,
        Self::Accruals,
        Self::Plant,
        Self::Afudc,
        Self::Depreciation,
        Self::Aro,
        Self::RegAmort,
        Self::Refund,
        Self::Tax,
        Self::OtherTax,
        Self::Gaap,
        Self::TrialBalance,
        Self::Metrics,
        Self::Stamp,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Self::Prover => "prover_period_close",
            Self::Tracker => "tracker_valuation",
            Self::Billing => "billing",
            Self::Accruals => "accruals",
            Self::Plant => "in_service",
            Self::Afudc => "afudc",
            Self::Depreciation => "depreciation",
            Self::Aro => "aro",
            Self::RegAmort => "regulatory_amortization",
            Self::Refund => "refund_provision",
            Self::Tax => "adit",
            Self::OtherTax => "other_taxes",
            Self::Gaap => "gaap_layer",
            Self::TrialBalance => "trial_balance_and_bridge",
            Self::Metrics => "metrics_and_regscreen",
            Self::Stamp => "stamp",
        }
    }
    fn deferred(self) -> Option<&'static str> {
        match self {
            Self::Aro => Some("M4"),
            Self::Gaap => Some("M3"),
            Self::Stamp => Some("M2"),
            _ => None,
        }
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Stage {
    Provisional,
    Adjustment {
        previous: Digest,
        delta: Digest,
    },
    Final {
        window: Digest,
        dispute_clearance: Digest,
    },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Receipt {
    pub ledger: Digest,
    pub book: String,
    pub period: fpline_time::Month,
    pub evidence: Digest,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum State {
    Deferred(&'static str),
    Missing,
    Waiting { on: Task, evidence: Digest },
    Complete(Digest),
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CloseRun {
    id: String,
    stage: Stage,
    ledger: Digest,
    tasks: Vec<(Task, State)>,
}
impl CloseRun {
    pub fn id(&self) -> &str {
        &self.id
    }
    pub fn stage(&self) -> Stage {
        self.stage
    }
    pub fn ledger(&self) -> Digest {
        self.ledger
    }
    pub fn tasks(&self) -> &[(Task, State)] {
        &self.tasks
    }

    pub fn ready(&self) -> bool {
        self.tasks.len() == Task::ORDER.len()
            && self
                .tasks
                .iter()
                .all(|(_, state)| matches!(state, State::Complete(_) | State::Deferred(_)))
    }
}

/// Evaluate the §25.8 order over receipts already admitted at the input cut.
/// The Prover receipt must be the balanced current claim. Provisional close
/// does not require settlement, whereas final settlement needs both witnesses.
pub fn evaluate(
    current: &Workpaper,
    stage: Stage,
    receipts: &BTreeMap<Task, Receipt>,
) -> Result<CloseRun> {
    current.check_identity()?;
    let zero = Digest::from_bytes([0; 32]);
    match stage {
        Stage::Adjustment { previous, delta }
            if previous == zero || delta == zero || current.replaces != Some(previous) =>
        {
            return Err(Error::Invalid("adjustment lineage"));
        }
        Stage::Final {
            window,
            dispute_clearance,
        } if window == zero || dispute_clearance == zero => {
            return Err(Error::Invalid("unqualified settlement"));
        }
        _ => {}
    }
    // This identifies a readiness snapshot. Any change of vintage, stage
    // or receipt changes the id, even if the close is still incomplete.
    let mut h = Hasher::new();
    h.update(b"fpline.books.close.v1\0")
        .update(current.book.id.as_bytes())
        .update(&[0])
        .update(current.period.to_string().as_bytes())
        .update(&[0])
        .update(current.ledger.as_bytes())
        .update(current.source_digest.as_bytes())
        .update(&current.generation.to_le_bytes())
        .update(current.replaces.unwrap_or(zero).as_bytes());
    match stage {
        Stage::Provisional => h.update(&[0]),
        Stage::Adjustment { previous, delta } => h
            .update(&[1])
            .update(previous.as_bytes())
            .update(delta.as_bytes()),
        Stage::Final {
            window,
            dispute_clearance,
        } => h
            .update(&[2])
            .update(window.as_bytes())
            .update(dispute_clearance.as_bytes()),
    };
    let mut tasks = Vec::with_capacity(Task::ORDER.len());
    let mut blocked = None;
    for task in Task::ORDER {
        let status = match (task.deferred(), receipts.get(&task)) {
            (Some(m), None) => State::Deferred(m),
            (Some(_), Some(_)) => return Err(Error::Invalid("task outside M1")),
            (_, Some(r))
                if r.evidence == zero
                    || r.ledger != current.ledger
                    || r.book != current.book.id
                    || r.period != current.period =>
            {
                return Err(Error::Invalid("receipt scope or vintage"));
            }
            (None, Some(r)) => match blocked {
                Some(on) => State::Waiting {
                    on,
                    evidence: r.evidence,
                },
                None => State::Complete(r.evidence),
            },
            (None, None) => {
                blocked.get_or_insert(task);
                State::Missing
            }
        };
        h.update(task.name().as_bytes()).update(&[0]);
        match status {
            State::Missing => h.update(&[0]),
            State::Waiting { on, evidence } => h
                .update(&[1])
                .update(on.name().as_bytes())
                .update(&[0])
                .update(evidence.as_bytes()),
            State::Deferred(m) => h.update(&[2]).update(m.as_bytes()).update(&[0]),
            State::Complete(e) => h.update(&[3]).update(e.as_bytes()),
        };
        tasks.push((task, status));
    }
    Ok(CloseRun {
        id: format!("clr_{}", h.finalize().to_hex()),
        stage,
        ledger: current.ledger,
        tasks,
    })
}
