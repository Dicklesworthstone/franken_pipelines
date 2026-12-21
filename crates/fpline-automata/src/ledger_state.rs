//! Durable obligation catalog, idempotent transition ledger, Petri P-invariant
//! conservation verification, and `INV-SUB-14` quiescence checks (`BD-028`).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use fpline_core::Digest;
use fpline_core::hash::{Hasher, hash};
use fpline_registry::profile::{self, Table, Value};

use crate::automaton::{AutomatonTable, ObligationOp, StepRefusal};

/// Canonical M0 + M1 obligation kinds (`registries/obligations.toml`, `§39.7`, `§55.3`, `BD-110`).
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum ObligationKind {
    ObPin,
    ObOac,
    ObNoNotice,
    ObSeal,
    ObM0Stop,
    ObClose,
    ObEp,
    ObPpa,
}

impl ObligationKind {
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim() {
            "OB-PIN" => Some(Self::ObPin),
            "OB-OAC" => Some(Self::ObOac),
            "OB-NONOTICE" => Some(Self::ObNoNotice),
            "OB-SEAL" => Some(Self::ObSeal),
            "OB-M0-STOP" => Some(Self::ObM0Stop),
            "OB-CLOSE" => Some(Self::ObClose),
            "OB-EP" => Some(Self::ObEp),
            "OB-PPA" => Some(Self::ObPpa),
            _ => None,
        }
    }

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ObPin => "OB-PIN",
            Self::ObOac => "OB-OAC",
            Self::ObNoNotice => "OB-NONOTICE",
            Self::ObSeal => "OB-SEAL",
            Self::ObM0Stop => "OB-M0-STOP",
            Self::ObClose => "OB-CLOSE",
            Self::ObEp => "OB-EP",
            Self::ObPpa => "OB-PPA",
        }
    }
}

/// Validated metadata row from `registries/obligations.toml`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ObligationCatalogRow {
    pub id: ObligationKind,
    pub name: String,
    pub owner: String,
    pub automaton: String,
    pub reserve_trigger: String,
    pub resolution: String,
    pub clock: String,
    pub refusal_code: u16,
    pub refusal_name: String,
    pub d_plus_3_applicable: bool,
    pub runtime_managed_by: String,
}

/// Validated `registries/obligations.toml` catalog.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ObligationCatalog {
    rows: BTreeMap<ObligationKind, ObligationCatalogRow>,
    digest: Digest,
}

impl ObligationCatalog {
    pub fn load(toml_text: &str) -> Result<Self, String> {
        let doc = profile::parse(toml_text)?;
        match doc.get("schema") {
            Some(Value::Int(1)) => {}
            _ => return Err("obligations.toml must declare schema = 1".into()),
        }
        match doc.get("registry") {
            Some(Value::Str(s)) if s == "obligations" => {}
            _ => return Err("obligations.toml must declare registry = \"obligations\"".into()),
        }
        let Some(Value::Array(arr)) = doc.get("obligation") else {
            return Err("obligations.toml missing [[obligation]] array".into());
        };
        let mut rows = BTreeMap::new();
        for (idx, item) in arr.iter().enumerate() {
            let Value::Table(tbl) = item else {
                return Err(format!("obligation[{idx}] must be a table"));
            };
            let id_str = cat_str(tbl, "id")?;
            let id = ObligationKind::parse(&id_str)
                .ok_or_else(|| format!("unknown obligation id '{id_str}'"))?;
            let d_plus_3 = match tbl.get("d_plus_3_applicable") {
                Some(Value::Bool(b)) => *b,
                _ => return Err(format!("{id_str}: missing bool d_plus_3_applicable")),
            };
            // §9.3 / MOR C079/C080: D+3 clock MUST NEVER apply to OB-OAC.
            if id == ObligationKind::ObOac && d_plus_3 {
                return Err("OB-OAC cannot declare d_plus_3_applicable = true (§9.3 / MOR C079)".into());
            }
            let refusal_code = match tbl.get("refusal_code") {
                Some(Value::Int(n)) if (100..=799).contains(n) => *n as u16,
                _ => return Err(format!("{id_str}: invalid refusal_code")),
            };
            let row = ObligationCatalogRow {
                id,
                name: cat_str(tbl, "name")?,
                owner: cat_str(tbl, "owner")?,
                automaton: cat_str(tbl, "automaton")?,
                reserve_trigger: cat_str(tbl, "reserve_trigger")?,
                resolution: cat_str(tbl, "resolution")?,
                clock: cat_str(tbl, "clock")?,
                refusal_code,
                refusal_name: cat_str(tbl, "refusal_name")?,
                d_plus_3_applicable: d_plus_3,
                runtime_managed_by: cat_str(tbl, "runtime_managed_by")?,
            };
            if rows.insert(id, row).is_some() {
                return Err(format!("duplicate obligation row '{id_str}'"));
            }
        }
        for required in [
            ObligationKind::ObPin,
            ObligationKind::ObOac,
            ObligationKind::ObNoNotice,
            ObligationKind::ObSeal,
            ObligationKind::ObPpa,
            ObligationKind::ObClose,
            ObligationKind::ObEp,
        ] {
            if !rows.contains_key(&required) {
                return Err(format!("obligations.toml missing required row '{}'", required.as_str()));
            }
        }
        let digest = hash(profile::canonical(&doc).as_bytes());
        Ok(Self { rows, digest })
    }

    #[must_use]
    pub fn get(&self, kind: ObligationKind) -> Option<&ObligationCatalogRow> {
        self.rows.get(&kind)
    }

    #[must_use]
    pub fn rows(&self) -> &BTreeMap<ObligationKind, ObligationCatalogRow> {
        &self.rows
    }

    #[must_use]
    pub const fn digest(&self) -> Digest {
        self.digest
    }
}

/// Lifecycle state of an individual obligation instance.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum ObligationStatus {
    Live,
    Overdue,
    Committed,
    Aborted,
}

impl ObligationStatus {
    #[must_use]
    pub const fn is_open(self) -> bool {
        matches!(self, Self::Live | Self::Overdue)
    }

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Live => "live",
            Self::Overdue => "overdue",
            Self::Committed => "committed",
            Self::Aborted => "aborted",
        }
    }
}

/// One durable obligation instance recovered from authority transitions.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ObligationRecord {
    pub obligation_id: String,
    pub kind: ObligationKind,
    pub automaton: String,
    pub state: String,
    pub status: ObligationStatus,
    pub subject: String,
    pub due_label: Option<String>,
    pub evidence_digest: Digest,
    pub batch_id: u64,
    pub last_transition_id: String,
}

/// One keyed atomic transition written to / replayed from the authority log.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ObligationTransition {
    pub transition_id: String,
    pub batch_id: u64,
    pub obligation_id: String,
    pub kind: ObligationKind,
    pub event: String,
    pub subject: String,
    pub due_label: Option<String>,
    pub evidence_digest: Digest,
}

impl ObligationTransition {
    #[must_use]
    pub fn canonical_body_digest(&self) -> Digest {
        let mut h = Hasher::new();
        h.update(b"fpline.obligation.transition.v1\0");
        h.update(self.obligation_id.as_bytes());
        h.update(b"\0");
        h.update(self.kind.as_str().as_bytes());
        h.update(b"\0");
        h.update(self.event.as_bytes());
        h.update(b"\0");
        h.update(self.subject.as_bytes());
        h.update(b"\0");
        if let Some(due) = &self.due_label {
            h.update(due.as_bytes());
        }
        h.update(b"\0");
        h.update(self.evidence_digest.as_bytes());
        h.finalize()
    }
}

/// Result of applying a keyed transition.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TransitionDisposition {
    Applied,
    AlreadyApplied,
}

/// Errors / refusals when applying a transition.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ObligationTransitionError {
    KeyConflict { transition_id: String },
    IllegalStep(StepRefusal),
    UnknownObligation { obligation_id: String },
    AlreadyReserved { obligation_id: String },
    NotOpen { obligation_id: String, status: ObligationStatus },
    KindMismatch { obligation_id: String, expected: ObligationKind, observed: ObligationKind },
}

impl ObligationTransitionError {
    #[must_use]
    pub const fn refusal_code(&self) -> Option<u16> {
        match self {
            Self::KeyConflict { .. } => Some(560),
            _ => None,
        }
    }
}

impl fmt::Display for ObligationTransitionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::KeyConflict { transition_id } => {
                write!(f, "FPLINE-REF-560 KeyConflict on transition '{transition_id}'")
            }
            Self::IllegalStep(s) => s.fmt(f),
            Self::UnknownObligation { obligation_id } => {
                write!(f, "unknown obligation '{obligation_id}'")
            }
            Self::AlreadyReserved { obligation_id } => {
                write!(f, "obligation '{obligation_id}' is already reserved")
            }
            Self::NotOpen { obligation_id, status } => {
                write!(f, "obligation '{obligation_id}' is not open (status={})", status.as_str())
            }
            Self::KindMismatch { obligation_id, expected, observed } => write!(
                f,
                "obligation '{obligation_id}' kind mismatch: expected {}, got {}",
                expected.as_str(),
                observed.as_str()
            ),
        }
    }
}

impl std::error::Error for ObligationTransitionError {}

/// Per-kind Petri P-invariant counters (`reserved == committed + aborted + live`).
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct ConservationCounter {
    pub reserved: u64,
    pub committed: u64,
    pub aborted: u64,
    pub live: u64,
}

impl ConservationCounter {
    #[must_use]
    pub const fn is_conserved(self) -> bool {
        self.reserved as u128 == self.committed as u128 + self.aborted as u128 + self.live as u128
    }
}

/// Verified per-kind conservation report across all obligation kinds.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ConservationSummary {
    pub by_kind: BTreeMap<ObligationKind, ConservationCounter>,
}

/// Error emitted when exact Petri token conservation fails.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ConservationViolation {
    pub kind: ObligationKind,
    pub counter: ConservationCounter,
}

impl fmt::Display for ConservationViolation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Petri conservation violation for {}: reserved={} != committed({}) + aborted({}) + live({})",
            self.kind.as_str(),
            self.counter.reserved,
            self.counter.committed,
            self.counter.aborted,
            self.counter.live
        )
    }
}

impl std::error::Error for ConservationViolation {}

/// `INV-SUB-14`: region quiescence refusal when any live obligation is unpersisted.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct QuiescenceRefusal {
    pub unpersisted_live_ids: Vec<String>,
}

impl fmt::Display for QuiescenceRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "INV-SUB-14: cannot quiesce region with unpersisted live obligations: {}",
            self.unpersisted_live_ids.join(", ")
        )
    }
}

impl std::error::Error for QuiescenceRefusal {}

/// Deterministic in-memory replay projection of durable obligations with exact
/// Petri conservation counters and idempotent transition replay.
#[derive(Clone, Debug, Default)]
pub struct ObligationLedger {
    records: BTreeMap<String, ObligationRecord>,
    counters: BTreeMap<ObligationKind, ConservationCounter>,
    applied_transitions: BTreeMap<String, (u64, Digest, Digest)>,
}

impl ObligationLedger {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Apply one keyed transition under `automaton`. Guarantees idempotent replay,
    /// `560 KeyConflict` on changed body, zero mutation on illegal step, and exact
    /// per-kind Petri token conservation.
    pub fn apply_transition(
        &mut self,
        automaton: &AutomatonTable,
        tx: &ObligationTransition,
    ) -> Result<TransitionDisposition, ObligationTransitionError> {
        let identity = (tx.batch_id, automaton.digest(), tx.canonical_body_digest());
        if let Some(previous) = self.applied_transitions.get(&tx.transition_id) {
            return if *previous == identity {
                Ok(TransitionDisposition::AlreadyApplied)
            } else {
                Err(ObligationTransitionError::KeyConflict {
                    transition_id: tx.transition_id.clone(),
                })
            };
        }

        let current_state = match self.records.get(&tx.obligation_id) {
            Some(rec) => {
                if rec.kind != tx.kind {
                    return Err(ObligationTransitionError::KindMismatch {
                        obligation_id: tx.obligation_id.clone(),
                        expected: rec.kind,
                        observed: tx.kind,
                    });
                }
                rec.state.clone()
            }
            None => automaton.initial().to_owned(),
        };

        let outcome = automaton
            .step(&current_state, &tx.event)
            .map_err(ObligationTransitionError::IllegalStep)?;

        let illegal = |reason: &str| ObligationTransitionError::IllegalStep(StepRefusal {
            automaton: automaton.name().to_owned(),
            state: current_state.clone(),
            event: tx.event.clone(),
            reason: reason.to_owned(),
        });
        if automaton.name() == "posting" && matches!(outcome.obligation_kind.as_str(), "OB-NONOTICE" | "OB-PIN")
            && outcome.obligation_kind != tx.kind.as_str()
        {
            return Err(illegal("foreign_posting_event"));
        }
        if self.records.get(&tx.obligation_id).is_some_and(|r| r.automaton != automaton.name()) {
            return Err(illegal("changed_automaton"));
        }
        if automaton.is_terminal(&outcome.next_state)
            && !matches!(outcome.obligation_op, ObligationOp::Commit | ObligationOp::Abort)
        {
            return Err(illegal("terminal_without_disposition"));
        }
        let existing_status = self.records.get(&tx.obligation_id).map(|r| r.status);
        if existing_status.is_none() && outcome.obligation_op != ObligationOp::Reserve {
            return Err(ObligationTransitionError::UnknownObligation {
                obligation_id: tx.obligation_id.clone(),
            });
        }
        if existing_status.is_some() && outcome.obligation_op == ObligationOp::Reserve {
            return Err(ObligationTransitionError::AlreadyReserved {
                obligation_id: tx.obligation_id.clone(),
            });
        }
        if matches!(outcome.obligation_op, ObligationOp::Commit | ObligationOp::Abort)
            && let Some(st) = existing_status
            && !st.is_open()
        {
            return Err(ObligationTransitionError::NotOpen {
                obligation_id: tx.obligation_id.clone(),
                status: st,
            });
        }

        // Stage the full counter before mutating either projection.
        let mut counter = self.counter(tx.kind);
        let increment = |value: u64| value.checked_add(1).ok_or_else(|| illegal("counter_overflow"));
        let consume = |value: u64| value.checked_sub(1).ok_or_else(|| illegal("missing_reservation"));
        let next_status = match outcome.obligation_op {
            ObligationOp::Reserve => {
                counter.reserved = increment(counter.reserved)?;
                counter.live = increment(counter.live)?;
                ObligationStatus::Live
            }
            ObligationOp::Commit => {
                counter.live = consume(counter.live)?;
                counter.committed = increment(counter.committed)?;
                ObligationStatus::Committed
            }
            ObligationOp::Abort => {
                counter.live = consume(counter.live)?;
                counter.aborted = increment(counter.aborted)?;
                ObligationStatus::Aborted
            }
            ObligationOp::None => {
                if matches!(outcome.next_state.as_str(), "overdue" | "revision_overdue") {
                    ObligationStatus::Overdue
                } else {
                    ObligationStatus::Live
                }
            }
        };

        self.counters.insert(tx.kind, counter);
        let due_label = tx.due_label.clone().or_else(|| {
            self.records
                .get(&tx.obligation_id)
                .and_then(|r| r.due_label.clone())
        });
        self.records.insert(
            tx.obligation_id.clone(),
            ObligationRecord {
                obligation_id: tx.obligation_id.clone(),
                kind: tx.kind,
                automaton: automaton.name().to_owned(),
                state: outcome.next_state,
                status: next_status,
                subject: tx.subject.clone(),
                due_label,
                evidence_digest: tx.evidence_digest,
                batch_id: tx.batch_id,
                last_transition_id: tx.transition_id.clone(),
            },
        );
        self.applied_transitions.insert(tx.transition_id.clone(), identity);
        Ok(TransitionDisposition::Applied)
    }

    /// Verify exact Petri P-invariant conservation across both counters and materialized records.
    pub fn verify_conservation(&self) -> Result<ConservationSummary, ConservationViolation> {
        let mut live_by_kind: BTreeMap<ObligationKind, u64> = BTreeMap::new();
        let mut committed_by_kind: BTreeMap<ObligationKind, u64> = BTreeMap::new();
        let mut aborted_by_kind: BTreeMap<ObligationKind, u64> = BTreeMap::new();
        for rec in self.records.values() {
            if !self.counters.contains_key(&rec.kind) {
                return Err(ConservationViolation { kind: rec.kind, counter: ConservationCounter::default() });
            }
            match rec.status {
                ObligationStatus::Live | ObligationStatus::Overdue => {
                    *live_by_kind.entry(rec.kind).or_default() += 1;
                }
                ObligationStatus::Committed => {
                    *committed_by_kind.entry(rec.kind).or_default() += 1;
                }
                ObligationStatus::Aborted => {
                    *aborted_by_kind.entry(rec.kind).or_default() += 1;
                }
            }
        }

        let mut summary = BTreeMap::new();
        for (&kind, &ctr) in &self.counters {
            let live_actual = live_by_kind.get(&kind).copied().unwrap_or(0);
            let committed_actual = committed_by_kind.get(&kind).copied().unwrap_or(0);
            let aborted_actual = aborted_by_kind.get(&kind).copied().unwrap_or(0);
            if !ctr.is_conserved()
                || ctr.live != live_actual
                || ctr.committed != committed_actual
                || ctr.aborted != aborted_actual
            {
                return Err(ConservationViolation { kind, counter: ctr });
            }
            summary.insert(kind, ctr);
        }
        Ok(ConservationSummary { by_kind: summary })
    }

    /// `INV-SUB-14`: refuse region quiescence if any open obligation lacks a durable persistence ID.
    pub fn check_quiescence(
        &self,
        persisted_obligation_ids: &BTreeSet<String>,
    ) -> Result<(), QuiescenceRefusal> {
        let unpersisted_live_ids: Vec<String> = self
            .records
            .values()
            .filter(|r| r.status.is_open() && !persisted_obligation_ids.contains(&r.obligation_id))
            .map(|r| r.obligation_id.clone())
            .collect();
        if unpersisted_live_ids.is_empty() {
            Ok(())
        } else {
            Err(QuiescenceRefusal { unpersisted_live_ids })
        }
    }

    /// Deterministic view for `fpline obligation list [--live]`.
    #[must_use]
    pub fn list(&self, live_only: bool) -> Vec<&ObligationRecord> {
        self.records
            .values()
            .filter(|r| !live_only || r.status.is_open())
            .collect()
    }

    #[must_use]
    pub fn get(&self, obligation_id: &str) -> Option<&ObligationRecord> {
        self.records.get(obligation_id)
    }

    #[must_use]
    pub fn counter(&self, kind: ObligationKind) -> ConservationCounter {
        self.counters.get(&kind).copied().unwrap_or_default()
    }
}

/// BD-110 CELL-MEAS / CELL-EP reserve & resolve hooks for `OB-PPA`, `OB-CLOSE`, `OB-EP`,
/// and `OB-SEAL`.
///
/// `OB-CLOSE` and `OB-EP` run directly on `registries/automata/{close,episode}.toml`.
/// The tariff owner supplies the OB-PPA clock. CELL-MEAS resolves the
/// reservation on adoption or dispute. OB-SEAL lives in fpline-object.
pub mod m1_hooks {
    use super::*;

    const PPA_HOOK_TOML: &str = r#"
schema = 1
registry = "automaton"
name = "ppa_hook"
initial = "idle"
states = ["idle", "reserved", "committed", "aborted", "disputed"]
terminals = ["committed", "aborted", "disputed"]

[[transition]]
from = "idle"
event = "reserve_ppa"
to = "reserved"
guard = "ppa_vintage_appended"
obligation_op = "reserve"
obligation_kind = "OB-PPA"

[[transition]]
from = "reserved"
event = "resolve_ppa"
to = "committed"
guard = "ppa_settled_and_projected"
obligation_op = "commit"
obligation_kind = "OB-PPA"

[[transition]]
from = "reserved"
event = "abort_ppa"
to = "aborted"
guard = "ppa_withdrawn_before_close"
obligation_op = "abort"
obligation_kind = "OB-PPA"

[[transition]]
from = "reserved"
event = "dispute_ppa"
to = "disputed"
guard = "ppa_dispute_recorded"
obligation_op = "abort"
obligation_kind = "OB-PPA"
"#;

    const SEAL_HOOK_TOML: &str = r#"
schema = 1
registry = "automaton"
name = "seal_hook"
initial = "idle"
states = ["idle", "staged", "sealed", "aborted"]
terminals = ["sealed", "aborted"]

[[transition]]
from = "idle"
event = "stage_bundle"
to = "staged"
guard = "cas_chunks_durable"
obligation_op = "reserve"
obligation_kind = "OB-SEAL"

[[transition]]
from = "staged"
event = "publish_root"
to = "sealed"
guard = "root_last_published_and_receipted"
obligation_op = "commit"
obligation_kind = "OB-SEAL"

[[transition]]
from = "staged"
event = "abort_stage"
to = "aborted"
guard = "staged_set_aborted"
obligation_op = "abort"
obligation_kind = "OB-SEAL"
"#;

    #[must_use]
    pub fn ppa_hook_automaton() -> AutomatonTable {
        AutomatonTable::load(PPA_HOOK_TOML).expect("valid static OB-PPA hook automaton")
    }

    #[must_use]
    pub fn seal_hook_automaton() -> AutomatonTable {
        AutomatonTable::load(SEAL_HOOK_TOML).expect("valid static OB-SEAL hook automaton")
    }

    /// A missing tariff boundary keeps the duty live with an unavailable
    /// deadline. The caller supplies the immutable source identity.
    pub fn reserve_correction(
        ledger: &mut ObligationLedger, source: &str, batch_id: u64,
        evidence_digest: Digest, submit_before: Option<fpline_time::Instant>,
    ) -> Result<TransitionDisposition, ObligationTransitionError> {
        ledger.apply_transition(&ppa_hook_automaton(), &ObligationTransition {
            transition_id: format!("reserve:{source}"), batch_id, obligation_id: format!("ppa:{source}"),
            kind: ObligationKind::ObPpa, event: "reserve_ppa".into(), subject: source.into(),
            due_label: submit_before.map(|at| format!("exclusive-unix:{}", at.unix_seconds())),
            evidence_digest,
        })
    }

    pub fn settle_correction(
        ledger: &mut ObligationLedger, source: &str, batch_id: u64,
        evidence_digest: Digest, disputed: bool,
    ) -> Result<TransitionDisposition, ObligationTransitionError> {
        ledger.apply_transition(&ppa_hook_automaton(), &ObligationTransition {
            transition_id: format!("settle:{source}"), batch_id, obligation_id: format!("ppa:{source}"),
            kind: ObligationKind::ObPpa,
            event: if disputed { "dispute_ppa" } else { "resolve_ppa" }.into(),
            subject: source.into(), due_label: None, evidence_digest,
        })
    }

    /// Reserve an `OB-PPA` obligation hook on `CELL-MEAS` when a `v + 1` vintage is appended.
    pub fn reserve_ob_ppa(
        ledger: &mut ObligationLedger,
        transition_id: impl Into<String>,
        batch_id: u64,
        obligation_id: impl Into<String>,
        subject: impl Into<String>,
        evidence_digest: Digest,
    ) -> Result<TransitionDisposition, ObligationTransitionError> {
        let table = ppa_hook_automaton();
        let tx = ObligationTransition {
            transition_id: transition_id.into(),
            batch_id,
            obligation_id: obligation_id.into(),
            kind: ObligationKind::ObPpa,
            event: "reserve_ppa".into(),
            subject: subject.into(),
            due_label: None,
            evidence_digest,
        };
        ledger.apply_transition(&table, &tx)
    }

    /// Resolve an `OB-PPA` obligation hook (`commit = true` commits, `commit = false` aborts).
    pub fn resolve_ob_ppa(
        ledger: &mut ObligationLedger,
        transition_id: impl Into<String>,
        batch_id: u64,
        obligation_id: impl Into<String>,
        subject: impl Into<String>,
        commit: bool,
        evidence_digest: Digest,
    ) -> Result<TransitionDisposition, ObligationTransitionError> {
        let table = ppa_hook_automaton();
        let tx = ObligationTransition {
            transition_id: transition_id.into(),
            batch_id,
            obligation_id: obligation_id.into(),
            kind: ObligationKind::ObPpa,
            event: if commit { "resolve_ppa" } else { "abort_ppa" }.into(),
            subject: subject.into(),
            due_label: None,
            evidence_digest,
        };
        ledger.apply_transition(&table, &tx)
    }

    /// Reserve an `OB-SEAL` staging hook for a `CELL-EP` episode bundle root.
    pub fn reserve_ob_seal(
        ledger: &mut ObligationLedger,
        transition_id: impl Into<String>,
        batch_id: u64,
        obligation_id: impl Into<String>,
        subject: impl Into<String>,
        evidence_digest: Digest,
    ) -> Result<TransitionDisposition, ObligationTransitionError> {
        let table = seal_hook_automaton();
        let tx = ObligationTransition {
            transition_id: transition_id.into(),
            batch_id,
            obligation_id: obligation_id.into(),
            kind: ObligationKind::ObSeal,
            event: "stage_bundle".into(),
            subject: subject.into(),
            due_label: None,
            evidence_digest,
        };
        ledger.apply_transition(&table, &tx)
    }

    /// Resolve an `OB-SEAL` staging hook (`publish = true` commits root-last, `false` aborts).
    pub fn resolve_ob_seal(
        ledger: &mut ObligationLedger,
        transition_id: impl Into<String>,
        batch_id: u64,
        obligation_id: impl Into<String>,
        subject: impl Into<String>,
        publish: bool,
        evidence_digest: Digest,
    ) -> Result<TransitionDisposition, ObligationTransitionError> {
        let table = seal_hook_automaton();
        let tx = ObligationTransition {
            transition_id: transition_id.into(),
            batch_id,
            obligation_id: obligation_id.into(),
            kind: ObligationKind::ObSeal,
            event: if publish { "publish_root" } else { "abort_stage" }.into(),
            subject: subject.into(),
            due_label: None,
            evidence_digest,
        };
        ledger.apply_transition(&table, &tx)
    }
}

fn cat_str(table: &Table, key: &str) -> Result<String, String> {
    match table.get(key) {
        Some(Value::Str(s)) if !s.trim().is_empty() => Ok(s.clone()),
        _ => Err(format!("obligations.toml missing non-empty string '{key}'")),
    }
}
