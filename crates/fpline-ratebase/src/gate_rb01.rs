//! Pure `GATE-RB-01` M0 Ratebase wedge acceptance composite evaluator (`BD-236`, `B7 D-12`, `§52.5 C-04`).
//!
//! Evaluates the nine typed blocking stages and two separately reported attendance stages
//! on one pinned candidate cut without linking `fpline-coupon`, `fpline-lab`, or any oracle
//! (`INV-COUP-01`). Performs zero I/O, zero wall-clock reads, and zero `CELL-GATE` writes.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use fpline_core::{Digest, hash::hash};
use fpline_units::Rational;

use crate::kahn::compare_rational;
use crate::oracle::MAX_ERROR_PP;

/// Canonical composite gate identifier.
pub const GATE_RB_01_ID: &str = "GATE-RB-01";
/// Registered legacy alias.
pub const GATE_RB_01_ALIAS: &str = "GATE-RB-KA";
/// Exact B5 T-0 diagnosis text emitted when `ka_rb_01_fix_cycle >= 2`.
pub const B5_T0_SPINE_DIAGNOSIS: &str = "data or formula spine wrong: fix the spine first";

/// All eleven typed child stages declared by `GATE-RB-01` (`BD-236` A-10 table):
/// nine blocking `pass`-class stages and two separately reported `record`-class stages.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum GateRb01Stage {
    SpineProvenance,
    SpineReplay,
    KaRb01Nopr,
    KaRb01Final,
    KaRb02Multiplier,
    KaRb02Movement,
    KaRb03,
    KaRb04,
    GateRb04,
    KaRb01R,
    KaRbGasReplay,
}

impl GateRb01Stage {
    /// Exact ordered list of the 9 blocking M0 wedge acceptance stages.
    pub const BLOCKING: [Self; 9] = [
        Self::SpineProvenance,
        Self::SpineReplay,
        Self::KaRb01Nopr,
        Self::KaRb01Final,
        Self::KaRb02Multiplier,
        Self::KaRb02Movement,
        Self::KaRb03,
        Self::KaRb04,
        Self::GateRb04,
    ];

    /// Exact ordered list of the 2 separately reported attendance stages.
    pub const REPORTED: [Self; 2] = [Self::KaRb01R, Self::KaRbGasReplay];

    /// All 11 child stages in canonical deterministic order.
    pub const ALL: [Self; 11] = [
        Self::SpineProvenance,
        Self::SpineReplay,
        Self::KaRb01Nopr,
        Self::KaRb01Final,
        Self::KaRb02Multiplier,
        Self::KaRb02Movement,
        Self::KaRb03,
        Self::KaRb04,
        Self::GateRb04,
        Self::KaRb01R,
        Self::KaRbGasReplay,
    ];

    #[must_use]
    pub const fn stage_key(self) -> &'static str {
        match self {
            Self::SpineProvenance => "GATE-RB-01/spine.provenance",
            Self::SpineReplay => "GATE-RB-01/spine.replay",
            Self::KaRb01Nopr => "KA-RB-01/nopr",
            Self::KaRb01Final => "KA-RB-01/final",
            Self::KaRb02Multiplier => "KA-RB-02/M0/multiplier",
            Self::KaRb02Movement => "KA-RB-02/M0/movement",
            Self::KaRb03 => "KA-RB-03",
            Self::KaRb04 => "KA-RB-04",
            Self::GateRb04 => "GATE-RB-04",
            Self::KaRb01R => "KA-RB-01R",
            Self::KaRbGasReplay => "KA-RB-GAS/replay",
        }
    }

    /// Registered child `(gate_id, stage)` pair carried on the child's own `gtr_`.
    #[must_use]
    pub const fn child_gate_and_stage(self) -> (&'static str, &'static str) {
        match self {
            Self::SpineProvenance => ("GATE-DATA-02", "M0"),
            Self::SpineReplay => ("GATE-STORE-01", "k"),
            Self::KaRb01Nopr => ("KA-RB-01", "nopr"),
            Self::KaRb01Final => ("KA-RB-01", "final"),
            Self::KaRb02Multiplier => ("KA-RB-02", "M0/multiplier"),
            Self::KaRb02Movement => ("KA-RB-02", "M0/movement"),
            Self::KaRb03 => ("KA-RB-03", "M0"),
            Self::KaRb04 => ("KA-RB-04", "M0"),
            Self::GateRb04 => ("GATE-RB-04", "M0"),
            Self::KaRb01R => ("KA-RB-01R", "M0"),
            Self::KaRbGasReplay => ("KA-RB-GAS", "replay"),
        }
    }

    #[must_use]
    pub const fn producer_bead(self) -> &'static str {
        match self {
            Self::SpineProvenance => "BD-099",
            Self::SpineReplay => "BD-100",
            Self::KaRb01Nopr | Self::KaRb01Final => "BD-076",
            Self::KaRb02Multiplier => "BD-078",
            Self::KaRb02Movement => "BD-079",
            Self::KaRb03 => "BD-080",
            Self::KaRb04 => "BD-083",
            Self::GateRb04 => "BD-082",
            Self::KaRb01R => "BD-077",
            Self::KaRbGasReplay => "BD-086",
        }
    }

    #[must_use]
    pub const fn is_blocking(self) -> bool {
        !matches!(self, Self::KaRb01R | Self::KaRbGasReplay)
    }

    #[must_use]
    pub const fn class_token(self) -> &'static str {
        if self.is_blocking() { "pass" } else { "record" }
    }

    /// Match a child witness `(gate_id, stage)` to its exact canonical composite slot.
    /// Rejects sibling stages (e.g. `GATE-STORE-01/f`, `KA-RB-02/M2/ceiling-audit`) and foreign gates.
    #[must_use]
    pub fn match_child(gate_id: &str, stage: &str) -> Option<Self> {
        let g = gate_id;
        let s = stage;
        for slot in Self::ALL {
            let (cg, cs) = slot.child_gate_and_stage();
            if g == cg && s == cs {
                return Some(slot);
            }
            // Also accept explicit KA-RB-04 alias `KA-MEAS-02` on stage M0.
            if slot == Self::KaRb04 && g == "KA-MEAS-02" && s == "M0" {
                return Some(slot);
            }
            // Accept exact full stage key recorded directly on stage (e.g. gate=KA-RB-02, stage=KA-RB-02/M0/multiplier).
            if g == cg && s == slot.stage_key() && s.strip_prefix(cg).and_then(|rest| rest.strip_prefix('/')) == Some(cs) {
                return Some(slot);
            }
        }
        None
    }
}

/// Pinned M0 candidate cut evaluated by `GATE-RB-01`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GateRb01Cut {
    pub commit: String,
    pub build_profile: String,
    pub anchor_id: String,
    pub anchor_digest: Digest,
    pub registry_digest: Digest,
    pub filing_cohort_digest: Digest,
    pub subject: String,
    pub scope: String,
    /// When true (C-04 default), every blocking witness must cite non-empty `input_digests`
    /// all contained in `admitted_m0_inputs`.
    pub enforce_m0_ingested_inputs: bool,
    pub admitted_m0_inputs: BTreeSet<Digest>,
}

/// Recorded outcome of a child `gtr_` witness.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum ChildOutcome {
    Pass,
    Fail,
    NotRun,
    Invalidated,
    Withdrawn,
}

impl ChildOutcome {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Pass => "PASS",
            Self::Fail => "FAIL",
            Self::NotRun => "NOT-RUN",
            Self::Invalidated => "INVALIDATED",
            Self::Withdrawn => "WITHDRAWN",
        }
    }
}

/// Optional structured domain measurements checked by the composite evaluator so
/// superseded tolerances (B5 0.05/0.10 pp) or macro-average masking (B7 F43) cannot slip through.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ChildEvidenceDetail {
    Standard,
    /// `KA-RB-01` exact workpaper delta (`|Δ| <= 1e-9 pp` mandatory; B5 0.05/0.10 pp superseded).
    KaRb01 {
        abs_delta_pp: Rational,
    },
    /// `GATE-RB-04` D-11 mutation gate (8 deterministic 1/1 + 4 stochastic 200/200 + 100% direct controls).
    GateRb04 {
        deterministic_caught: [u8; 8],
        stochastic_caught: [u16; 4],
        direct_control_all_caught: bool,
    },
    /// `KA-RB-GAS/replay` panel measurement (reported separately; blocks only staff-comparable claim).
    KaRbGas {
        matched_cases: u8,
        total_cases: u8,
        unresolved_ngpl_years: u8,
    },
}

/// One candidate child `gtr_` witness supplied to `evaluate_gate_rb01`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ChildWitness {
    pub record_id: String,
    pub record_digest: Digest,
    pub seq: u64,
    pub gate_id: String,
    pub stage: String,
    /// Optional explicit slot the caller is offering this witness for (checked strictly!).
    pub offered_slot: Option<GateRb01Stage>,
    pub subject: String,
    pub scope: String,
    pub commit: String,
    pub build_profile: String,
    pub anchor_id: String,
    pub anchor_digest: Digest,
    pub registry_digest: Digest,
    pub filing_cohort_digest: Digest,
    pub outcome: ChildOutcome,
    pub measured_denominators: u64,
    pub log_valid: bool,
    pub threshold_row_digest: Digest,
    pub input_digests: Vec<Digest>,
    pub cited_prerequisites: Vec<String>,
    pub earlier_commit_equivalence_digest: Option<Digest>,
    pub detail: ChildEvidenceDetail,
}

/// Exact typed reason a candidate witness was excluded or a stage remained unsatisfied.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum IneligibilityReason {
    MissingEvidence,
    InvalidWitnessMetadata,
    IneligiblePrerequisite,
    SpineInventoryMismatch,
    ForeignOrDisallowedChild,
    StageMismatch,
    ScopeMismatch,
    CutMismatch,
    CohortMismatch,
    CommitMismatchWithoutEquivalence,
    InputNotM0Ingested,
    SupersededByNewerAdverse,
    InvalidatedOrWithdrawn,
    NotRunOnly,
}

impl IneligibilityReason {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::MissingEvidence => "missing_evidence",
            Self::InvalidWitnessMetadata => "invalid_witness_metadata",
            Self::IneligiblePrerequisite => "ineligible_prerequisite",
            Self::SpineInventoryMismatch => "spine_inventory_mismatch",
            Self::ForeignOrDisallowedChild => "foreign_or_disallowed_child",
            Self::StageMismatch => "stage_mismatch",
            Self::ScopeMismatch => "scope_mismatch",
            Self::CutMismatch => "cut_mismatch",
            Self::CohortMismatch => "cohort_mismatch",
            Self::CommitMismatchWithoutEquivalence => "commit_mismatch_without_equivalence",
            Self::InputNotM0Ingested => "input_not_m0_ingested",
            Self::SupersededByNewerAdverse => "superseded_by_newer_adverse",
            Self::InvalidatedOrWithdrawn => "invalidated_or_withdrawn",
            Self::NotRunOnly => "not_run_only",
        }
    }
}

/// Composite disposition computed for `GATE-RB-01`.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum CompositeDisposition {
    Pass,
    Fail,
    NotRunIncomplete,
}

impl CompositeDisposition {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Pass => "PASS",
            Self::Fail => "FAIL",
            Self::NotRunIncomplete => "NOT-RUN",
        }
    }
}

/// Per-stage evaluation binding (`producer`, `subject`, selected `gtr_` id & digest or `missing_reason`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StageEvaluation {
    pub stage: GateRb01Stage,
    pub stage_key: &'static str,
    pub child_gate: &'static str,
    pub child_stage: &'static str,
    pub producer: &'static str,
    pub class: &'static str,
    pub subject: String,
    pub selected_record_id: Option<String>,
    pub selected_record_digest: Option<Digest>,
    pub threshold_row_digest: Option<Digest>,
    pub outcome: Option<ChildOutcome>,
    pub eligible: bool,
    pub domain_failure_reason: Option<String>,
    pub missing_reason: Option<IneligibilityReason>,
    pub rejected_candidates: Vec<(String, IneligibilityReason)>,
}

/// Separately tracked report-stage attendance and downstream claim eligibility.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReportStageStatus {
    pub stage: GateRb01Stage,
    pub stage_key: &'static str,
    pub producer: &'static str,
    pub attendance_met: bool,
    pub downstream_claim_allowed: bool,
    pub selected_record_id: Option<String>,
    pub selected_record_digest: Option<Digest>,
    pub threshold_row_digest: Option<Digest>,
    pub outcome: Option<ChildOutcome>,
    pub missing_reason: Option<IneligibilityReason>,
}

/// Typed `BD-310` hard-stop dispatch request emitted on every eligible recorded `FAIL`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StopRequest {
    pub gate_id: &'static str,
    pub failing_stages: Vec<&'static str>,
    pub ka_rb_01_fix_cycle: u64,
    pub b5_t0_spine_diagnosis: Option<&'static str>,
}

/// Complete deterministic `GATE-RB-01` composite verdict.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GateRb01Verdict {
    pub gate_id: &'static str,
    pub cut: GateRb01Cut,
    pub disposition: CompositeDisposition,
    pub acceptance_permitted: bool,
    pub blocking_stages: BTreeMap<GateRb01Stage, StageEvaluation>,
    pub report_stages: BTreeMap<GateRb01Stage, ReportStageStatus>,
    pub missing_blocking: Vec<(&'static str, &'static str, IneligibilityReason)>,
    pub failing_blocking: Vec<(&'static str, String)>,
    pub bd_107_report_attendance_met: bool,
    pub staff_comparable_gas_claim_allowed: bool,
    pub independent_lineage_claim_allowed: bool,
    pub stop_request: Option<StopRequest>,
    pub verdict_digest: Digest,
}

impl GateRb01Verdict {
    /// Canonical deterministic byte encoding of this verdict (invariant under input permutation).
    #[must_use]
    pub fn canonical_bytes(&self) -> Vec<u8> {
        let mut out = b"fpline.ratebase.gate-rb-01-verdict/1\0".to_vec();
        push_str(&mut out, self.gate_id);
        push_str(&mut out, &self.cut.commit);
        push_str(&mut out, &self.cut.build_profile);
        push_str(&mut out, &self.cut.anchor_id);
        out.extend_from_slice(self.cut.anchor_digest.as_bytes());
        out.extend_from_slice(self.cut.registry_digest.as_bytes());
        out.extend_from_slice(self.cut.filing_cohort_digest.as_bytes());
        push_str(&mut out, &self.cut.subject);
        push_str(&mut out, &self.cut.scope);
        push_str(&mut out, self.disposition.as_str());
        out.push(u8::from(self.acceptance_permitted));
        out.push(u8::from(self.bd_107_report_attendance_met));
        out.push(u8::from(self.staff_comparable_gas_claim_allowed));
        out.push(u8::from(self.independent_lineage_claim_allowed));
        for slot in GateRb01Stage::BLOCKING {
            if let Some(ev) = self.blocking_stages.get(&slot) {
                push_str(&mut out, ev.stage_key);
                push_str(&mut out, ev.producer);
                out.push(u8::from(ev.eligible));
                push_opt_str(&mut out, ev.selected_record_id.as_deref());
                match ev.selected_record_digest {
                    Some(d) => {
                        out.push(1);
                        out.extend_from_slice(d.as_bytes());
                    }
                    None => out.push(0),
                }
                match ev.threshold_row_digest {
                    Some(d) => {
                        out.push(1);
                        out.extend_from_slice(d.as_bytes());
                    }
                    None => out.push(0),
                }
                push_opt_str(&mut out, ev.outcome.map(ChildOutcome::as_str));
                push_opt_str(&mut out, ev.domain_failure_reason.as_deref());
                push_opt_str(&mut out, ev.missing_reason.map(IneligibilityReason::as_str));
            }
        }
        for slot in GateRb01Stage::REPORTED {
            if let Some(rep) = self.report_stages.get(&slot) {
                push_str(&mut out, rep.stage_key);
                out.push(u8::from(rep.attendance_met));
                out.push(u8::from(rep.downstream_claim_allowed));
                push_opt_str(&mut out, rep.selected_record_id.as_deref());
                match rep.selected_record_digest {
                    Some(d) => {
                        out.push(1);
                        out.extend_from_slice(d.as_bytes());
                    }
                    None => out.push(0),
                }
                match rep.threshold_row_digest {
                    Some(d) => {
                        out.push(1);
                        out.extend_from_slice(d.as_bytes());
                    }
                    None => out.push(0),
                }
                push_opt_str(&mut out, rep.outcome.map(ChildOutcome::as_str));
                push_opt_str(&mut out, rep.missing_reason.map(IneligibilityReason::as_str));
            }
        }
        match &self.stop_request {
            Some(sr) => {
                out.push(1);
                out.extend_from_slice(&sr.ka_rb_01_fix_cycle.to_le_bytes());
                out.extend_from_slice(&(sr.failing_stages.len() as u64).to_le_bytes());
                for s in &sr.failing_stages {
                    push_str(&mut out, s);
                }
                push_opt_str(&mut out, sr.b5_t0_spine_diagnosis);
            }
            None => out.push(0),
        }
        out
    }
}

/// Errors that reject a malformed evaluation request or forbidden proof cycle before verdict computation.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum GateRb01Error {
    InvalidCut(&'static str),
    ProofCycle { record_id: String, cited: String },
}

impl fmt::Display for GateRb01Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidCut(msg) => write!(f, "invalid GATE-RB-01 cut: {msg}"),
            Self::ProofCycle { record_id, cited } => {
                write!(f, "GATE-RB-01 proof cycle rejected: witness `{record_id}` cites forbidden `{cited}`")
            }
        }
    }
}
impl std::error::Error for GateRb01Error {}

/// Compute consecutive adverse `KA-RB-01` fix-cycle counter across ordered cuts since last eligible `PASS`.
/// Returns 1 on the first adverse cut, 2 on the next consecutive adverse cut (triggering B5 T-0),
/// and resets to 0 on an eligible `PASS`.
#[must_use]
pub fn compute_ka_rb_01_fix_cycle(history: &[ChildOutcome]) -> u64 {
    let mut count = 0u64;
    for outcome in history {
        match outcome {
            ChildOutcome::Pass => count = 0,
            ChildOutcome::Fail => count = count.saturating_add(1),
            ChildOutcome::NotRun | ChildOutcome::Invalidated | ChildOutcome::Withdrawn => {}
        }
    }
    count
}

/// Pure `GATE-RB-01` composite verdict evaluator on one candidate cut (`BD-236`).
///
/// `prior_ka_rb_01_adverse_streak` is the count of consecutive prior cuts where a `KA-RB-01`
/// child failed since the last eligible `KA-RB-01` `PASS` (0 if none). If the current cut has
/// an eligible `KA-RB-01/nopr` or `KA-RB-01/final` `FAIL`, the emitted `StopRequest` increments
/// `ka_rb_01_fix_cycle` by 1 and attaches the B5 T-0 diagnosis when `>= 2`.
pub fn evaluate_gate_rb01(
    cut: &GateRb01Cut,
    witnesses: &[ChildWitness],
    prior_ka_rb_01_adverse_streak: u64,
) -> Result<GateRb01Verdict, GateRb01Error> {
    validate_cut(cut)?;

    // Reject proof cycles (BD-240 / GATE-RB-05 or BD-107 / GATE-DLV-00) immediately.
    for w in witnesses {
        if w.subject != cut.subject || w.scope != cut.scope || w.build_profile != cut.build_profile
            || w.anchor_id != cut.anchor_id || w.anchor_digest != cut.anchor_digest
            || w.registry_digest != cut.registry_digest || w.filing_cohort_digest != cut.filing_cohort_digest
            || (w.commit != cut.commit && !w.earlier_commit_equivalence_digest.is_some_and(is_nonzero))
        {
            continue;
        }
        if is_forbidden_cycle_id(&w.gate_id) {
            return Err(GateRb01Error::ProofCycle {
                record_id: w.record_id.clone(),
                cited: w.gate_id.clone(),
            });
        }
        for pre in &w.cited_prerequisites {
            if is_forbidden_cycle_id(pre) {
                return Err(GateRb01Error::ProofCycle {
                    record_id: w.record_id.clone(),
                    cited: pre.clone(),
                });
            }
        }
    }

    // Sort deterministically by `(seq, record_id)` for strict permutation invariance.
    let mut ordered: Vec<&ChildWitness> = witnesses.iter().collect();
    ordered.sort_by(|a, b| a.seq.cmp(&b.seq).then_with(|| a.record_id.cmp(&b.record_id)));

    let invalid = rejected_bindings(cut, &ordered);
    let mut blocking_stages = BTreeMap::new();
    let mut report_stages = BTreeMap::new();
    let mut missing_blocking = Vec::new();
    let mut failing_blocking = Vec::new();

    // Compare the selected receipts, never a convenient older matching
    // pair. Both inventories must cover the same ordered raw objects even
    // when every individual input is admitted at this anchor.
    let mut provenance = None;
    for slot in GateRb01Stage::ALL {
        let mut ev = evaluate_single_stage(slot, cut, &ordered, &invalid);
        if cut.enforce_m0_ingested_inputs && ev.outcome == Some(ChildOutcome::Pass)
            && matches!(slot, GateRb01Stage::SpineProvenance | GateRb01Stage::SpineReplay)
        {
            let inventory = ordered.iter().find(|w| Some(w.record_digest) == ev.selected_record_digest)
                .map(|w| w.input_digests.as_slice());
            let duplicate = inventory.is_some_and(|items|
                items.iter().collect::<BTreeSet<_>>().len() != items.len());
            if duplicate || (slot == GateRb01Stage::SpineReplay && provenance.is_some() && provenance != inventory) {
                if let Some(id) = ev.selected_record_id.take() {
                    ev.rejected_candidates.push((id, IneligibilityReason::SpineInventoryMismatch));
                }
                ev.selected_record_digest = None;
                ev.threshold_row_digest = None;
                ev.outcome = None;
                ev.eligible = false;
                ev.missing_reason = Some(IneligibilityReason::SpineInventoryMismatch);
            } else if slot == GateRb01Stage::SpineProvenance {
                provenance = inventory;
            }
        }
        if slot.is_blocking() {
            if ev.eligible && ev.outcome == Some(ChildOutcome::Fail) {
                let why = ev
                    .domain_failure_reason
                    .clone()
                    .unwrap_or_else(|| "eligible_child_fail".to_owned());
                failing_blocking.push((ev.stage_key, why));
            } else if !ev.eligible || ev.outcome != Some(ChildOutcome::Pass) {
                let reason = ev.missing_reason.unwrap_or(IneligibilityReason::MissingEvidence);
                missing_blocking.push((ev.stage_key, ev.producer, reason));
            }
            blocking_stages.insert(slot, ev);
        } else {
            let attendance_met = ev.eligible
                && matches!(ev.outcome, Some(ChildOutcome::Pass | ChildOutcome::Fail));
            let downstream_claim_allowed =
                ev.eligible && ev.outcome == Some(ChildOutcome::Pass);
            report_stages.insert(
                slot,
                ReportStageStatus {
                    stage: slot,
                    stage_key: ev.stage_key,
                    producer: ev.producer,
                    attendance_met,
                    downstream_claim_allowed,
                    selected_record_id: ev.selected_record_id.clone(),
                    selected_record_digest: ev.selected_record_digest,
                    threshold_row_digest: ev.threshold_row_digest,
                    outcome: ev.outcome,
                    missing_reason: ev.missing_reason,
                },
            );
        }
    }

    let disposition = if !failing_blocking.is_empty() {
        CompositeDisposition::Fail
    } else if missing_blocking.is_empty() {
        CompositeDisposition::Pass
    } else {
        CompositeDisposition::NotRunIncomplete
    };
    let acceptance_permitted = disposition == CompositeDisposition::Pass;

    let stop_request = if disposition == CompositeDisposition::Fail {
        let ka_rb_01_failed = failing_blocking.iter().any(|(k, _)| {
            *k == GateRb01Stage::KaRb01Nopr.stage_key()
                || *k == GateRb01Stage::KaRb01Final.stage_key()
        });
        let ka_rb_01_fix_cycle = if ka_rb_01_failed {
            prior_ka_rb_01_adverse_streak.saturating_add(1)
        } else {
            prior_ka_rb_01_adverse_streak
        };
        let b5_t0_spine_diagnosis = if ka_rb_01_fix_cycle >= 2 {
            Some(B5_T0_SPINE_DIAGNOSIS)
        } else {
            None
        };
        Some(StopRequest {
            gate_id: GATE_RB_01_ID,
            failing_stages: failing_blocking.iter().map(|(k, _)| *k).collect(),
            ka_rb_01_fix_cycle,
            b5_t0_spine_diagnosis,
        })
    } else {
        None
    };

    let ka01r = &report_stages[&GateRb01Stage::KaRb01R];
    let kagas = &report_stages[&GateRb01Stage::KaRbGasReplay];
    let bd_107_report_attendance_met = ka01r.attendance_met && kagas.attendance_met;
    let independent_lineage_claim_allowed = ka01r.downstream_claim_allowed;
    let staff_comparable_gas_claim_allowed = kagas.downstream_claim_allowed;

    let mut verdict = GateRb01Verdict {
        gate_id: GATE_RB_01_ID,
        cut: cut.clone(),
        disposition,
        acceptance_permitted,
        blocking_stages,
        report_stages,
        missing_blocking,
        failing_blocking,
        bd_107_report_attendance_met,
        staff_comparable_gas_claim_allowed,
        independent_lineage_claim_allowed,
        stop_request,
        verdict_digest: Digest::from_bytes([0u8; 32]),
    };
    let bytes = verdict.canonical_bytes();
    verdict.verdict_digest = hash(&bytes);
    Ok(verdict)
}

// Resolve citations in ledger order. A prerequisite must precede its consumer,
// so checking already resolved PASS records verifies the full chain without
// recursion. A later adverse result breaks the old link even after a repair.
fn rejected_bindings<'a>(
    cut: &GateRb01Cut,
    ordered: &[&'a ChildWitness],
) -> BTreeMap<&'a str, IneligibilityReason> {
    let mut invalid = BTreeMap::new();
    let mut identities = BTreeMap::new();
    let mut digests = BTreeMap::new();
    let mut adverse = BTreeMap::new();
    let mut candidates = Vec::new();
    for &w in ordered {
        let Some(slot) = GateRb01Stage::match_child(&w.gate_id, &w.stage) else { continue };
        if w.subject != cut.subject || check_witness_eligibility(slot, cut, w).is_err() {
            continue;
        }
        let id = w.record_id.as_str();
        if identities.insert(id, w).is_some_and(|other| other != w) {
            invalid.insert(id, IneligibilityReason::InvalidWitnessMetadata);
        }
        if let Some(other) = digests.insert(w.record_digest, id)
            && other != id
        {
            invalid.insert(id, IneligibilityReason::InvalidWitnessMetadata);
            invalid.insert(other, IneligibilityReason::InvalidWitnessMetadata);
        }
        let (outcome, _) = evaluate_domain_detail(slot, w);
        if matches!(outcome, ChildOutcome::Fail | ChildOutcome::Invalidated | ChildOutcome::Withdrawn) {
            adverse.insert(slot, w.seq);
        }
        candidates.push((w, slot, outcome));
    }
    let mut eligible = BTreeMap::new();
    for (w, slot, outcome) in candidates {
        let id = w.record_id.as_str();
        if invalid.contains_key(id) { continue; }
        if w.cited_prerequisites.iter().any(|pre| {
            !eligible.get(pre.as_str()).is_some_and(|&(seq, blocking)| {
                seq < w.seq && (blocking || !slot.is_blocking())
            })
        }) {
            invalid.insert(id, IneligibilityReason::IneligiblePrerequisite);
        } else if outcome == ChildOutcome::Pass && adverse.get(&slot).is_none_or(|&seq| seq < w.seq) {
            eligible.insert(id, (w.seq, slot.is_blocking()));
        }
    }
    invalid
}

fn evaluate_single_stage(
    slot: GateRb01Stage,
    cut: &GateRb01Cut,
    ordered: &[&ChildWitness],
    invalid: &BTreeMap<&str, IneligibilityReason>,
) -> StageEvaluation {
    let (child_gate, child_stage) = slot.child_gate_and_stage();
    let mut rejected: Vec<(String, IneligibilityReason)> = Vec::new();
    let mut eligible_timeline: Vec<(&ChildWitness, ChildOutcome, Option<String>)> = Vec::new();

    for w in ordered {
        // Unrelated subjects neither help nor poison this subject's cut.
        if w.subject != cut.subject {
            continue;
        }
        let matched = GateRb01Stage::match_child(&w.gate_id, &w.stage);
        let targeted_here = matched == Some(slot) || w.offered_slot == Some(slot);
        if !targeted_here {
            continue;
        }
        if matched != Some(slot) {
            let reason = if is_foreign_or_disallowed(&w.gate_id) {
                IneligibilityReason::ForeignOrDisallowedChild
            } else {
                IneligibilityReason::StageMismatch
            };
            rejected.push((w.record_id.clone(), reason));
            continue;
        }
        if let Err(reason) = check_witness_eligibility(slot, cut, w) {
            rejected.push((w.record_id.clone(), reason));
            continue;
        }
        if let Some(&reason) = invalid.get(w.record_id.as_str()) {
            rejected.push((w.record_id.clone(), reason));
            continue;
        }
        let (eff_outcome, domain_why) = evaluate_domain_detail(slot, w);
        eligible_timeline.push((w, eff_outcome, domain_why));
    }

    // Apply §51.10 supersession: walk chronologically (ordered by seq, record_id).
    // A newer same-scope FAIL/Invalidated/Withdrawn supersedes an earlier PASS.
    let mut selected: Option<(&ChildWitness, ChildOutcome, Option<String>)> = None;
    let mut superseded_pass = false;
    let mut invalidated_terminal = false;
    let mut saw_not_run = false;

    for (w, eff_outcome, domain_why) in eligible_timeline {
        match eff_outcome {
            ChildOutcome::Pass => {
                selected = Some((w, ChildOutcome::Pass, None));
                superseded_pass = false;
                invalidated_terminal = false;
            }
            ChildOutcome::Fail => {
                if selected.as_ref().is_some_and(|(_, o, _)| *o == ChildOutcome::Pass) {
                    superseded_pass = true;
                }
                selected = Some((w, ChildOutcome::Fail, domain_why));
                invalidated_terminal = false;
            }
            ChildOutcome::Invalidated | ChildOutcome::Withdrawn => {
                if selected.as_ref().is_some_and(|(_, o, _)| *o == ChildOutcome::Pass) {
                    superseded_pass = true;
                }
                selected = None;
                invalidated_terminal = true;
            }
            ChildOutcome::NotRun => {
                saw_not_run = true;
            }
        }
    }

    if let Some((w, outcome, domain_why)) = selected {
        StageEvaluation {
            stage: slot,
            stage_key: slot.stage_key(),
            child_gate,
            child_stage,
            producer: slot.producer_bead(),
            class: slot.class_token(),
            subject: cut.subject.clone(),
            selected_record_id: Some(w.record_id.clone()),
            selected_record_digest: Some(w.record_digest),
            threshold_row_digest: Some(w.threshold_row_digest),
            outcome: Some(outcome),
            eligible: true,
            domain_failure_reason: domain_why,
            missing_reason: None,
            rejected_candidates: rejected,
        }
    } else {
        let missing_reason = if invalidated_terminal {
            IneligibilityReason::InvalidatedOrWithdrawn
        } else if superseded_pass {
            IneligibilityReason::SupersededByNewerAdverse
        } else if saw_not_run {
            IneligibilityReason::NotRunOnly
        } else if let Some((_, first_rej)) = rejected.last() {
            *first_rej
        } else {
            IneligibilityReason::MissingEvidence
        };
        StageEvaluation {
            stage: slot,
            stage_key: slot.stage_key(),
            child_gate,
            child_stage,
            producer: slot.producer_bead(),
            class: slot.class_token(),
            subject: cut.subject.clone(),
            selected_record_id: None,
            selected_record_digest: None,
            threshold_row_digest: None,
            outcome: None,
            eligible: false,
            domain_failure_reason: None,
            missing_reason: Some(missing_reason),
            rejected_candidates: rejected,
        }
    }
}

fn check_witness_eligibility(
    slot: GateRb01Stage,
    cut: &GateRb01Cut,
    w: &ChildWitness,
) -> Result<(), IneligibilityReason> {
    if w.scope != cut.scope {
        return Err(IneligibilityReason::ScopeMismatch);
    }
    if w.record_id.trim().is_empty()
        || !is_nonzero(w.record_digest)
        || !is_nonzero(w.threshold_row_digest)
        || !w.log_valid
        || (matches!(w.outcome, ChildOutcome::Pass | ChildOutcome::Fail) && w.measured_denominators == 0)
    {
        return Err(IneligibilityReason::InvalidWitnessMetadata);
    }
    if w.build_profile != cut.build_profile
        || w.registry_digest != cut.registry_digest
        || w.anchor_id != cut.anchor_id
        || w.anchor_digest != cut.anchor_digest
    {
        return Err(IneligibilityReason::CutMismatch);
    }
    if w.filing_cohort_digest != cut.filing_cohort_digest {
        return Err(IneligibilityReason::CohortMismatch);
    }
    if w.commit != cut.commit
        && !w.earlier_commit_equivalence_digest.is_some_and(is_nonzero)
    {
        return Err(IneligibilityReason::CommitMismatchWithoutEquivalence);
    }
    if slot.is_blocking()
        && cut.enforce_m0_ingested_inputs
        && matches!(w.outcome, ChildOutcome::Pass | ChildOutcome::Fail)
    {
        if w.input_digests.is_empty()
            || w.input_digests.iter().any(|d| !is_nonzero(*d) || !cut.admitted_m0_inputs.contains(d))
        {
            return Err(IneligibilityReason::InputNotM0Ingested);
        }
    }
    if !detail_matches_slot(slot, &w.detail) {
        return Err(IneligibilityReason::InvalidWitnessMetadata);
    }
    Ok(())
}

fn detail_matches_slot(slot: GateRb01Stage, detail: &ChildEvidenceDetail) -> bool {
    match detail {
        ChildEvidenceDetail::Standard => true,
        ChildEvidenceDetail::KaRb01 { .. } => {
            matches!(slot, GateRb01Stage::KaRb01Nopr | GateRb01Stage::KaRb01Final)
        }
        // A class cannot catch more mutations than were injected. Reject
        // malformed counts before selecting the latest eligible observation.
        // A real miss is still eligible and triggers the stop below.
        ChildEvidenceDetail::GateRb04 { deterministic_caught, stochastic_caught, .. } => {
            slot == GateRb01Stage::GateRb04
                && deterministic_caught.iter().all(|&n| n <= 1)
                && stochastic_caught.iter().all(|&n| n <= 200)
        }
        ChildEvidenceDetail::KaRbGas { .. } => slot == GateRb01Stage::KaRbGasReplay,
    }
}

fn evaluate_domain_detail(
    slot: GateRb01Stage,
    w: &ChildWitness,
) -> (ChildOutcome, Option<String>) {
    if w.outcome != ChildOutcome::Pass {
        return (w.outcome, None);
    }
    match (&slot, &w.detail) {
        (GateRb01Stage::KaRb01Nopr | GateRb01Stage::KaRb01Final, ChildEvidenceDetail::KaRb01 { abs_delta_pp }) => {
            let abs = abs_rational(*abs_delta_pp);
            if compare_rational(abs, MAX_ERROR_PP).is_gt() {
                return (
                    ChildOutcome::Fail,
                    Some("ka_rb_01_delta_exceeds_1e-9_pp".to_owned()),
                );
            }
            (ChildOutcome::Pass, None)
        }
        (
            GateRb01Stage::GateRb04,
            ChildEvidenceDetail::GateRb04 {
                deterministic_caught,
                stochastic_caught,
                direct_control_all_caught,
            },
        ) => {
            if !*direct_control_all_caught {
                return (
                    ChildOutcome::Fail,
                    Some("gate_rb_04_direct_control_missed".to_owned()),
                );
            }
            if deterministic_caught.iter().any(|&c| c < 1) {
                return (
                    ChildOutcome::Fail,
                    Some("gate_rb_04_deterministic_class_missed".to_owned()),
                );
            }
            if stochastic_caught.iter().any(|&c| c < 200) {
                return (
                    ChildOutcome::Fail,
                    Some("gate_rb_04_stochastic_class_below_200_of_200".to_owned()),
                );
            }
            (ChildOutcome::Pass, None)
        }
        _ => (ChildOutcome::Pass, None),
    }
}

fn abs_rational(r: Rational) -> Rational {
    if r.numerator() < 0 {
        Rational::new(r.numerator().saturating_neg(), r.denominator()).unwrap_or(r)
    } else {
        r
    }
}

fn validate_cut(cut: &GateRb01Cut) -> Result<(), GateRb01Error> {
    if cut.commit.trim().is_empty() {
        return Err(GateRb01Error::InvalidCut("commit must not be empty"));
    }
    if cut.build_profile.trim().is_empty() {
        return Err(GateRb01Error::InvalidCut("build_profile must not be empty"));
    }
    if cut.anchor_id.trim().is_empty() {
        return Err(GateRb01Error::InvalidCut("anchor_id must not be empty"));
    }
    if cut.subject.trim().is_empty() || cut.scope.trim().is_empty() {
        return Err(GateRb01Error::InvalidCut("subject and scope must not be empty"));
    }
    if !is_nonzero(cut.anchor_digest)
        || !is_nonzero(cut.registry_digest)
        || !is_nonzero(cut.filing_cohort_digest)
    {
        return Err(GateRb01Error::InvalidCut(
            "anchor_digest, registry_digest, and filing_cohort_digest must be non-zero",
        ));
    }
    Ok(())
}

fn is_nonzero(d: Digest) -> bool {
    d.as_bytes() != &[0u8; 32]
}

fn is_forbidden_cycle_id(token: &str) -> bool {
    let t = token.trim();
    matches!(t, "GATE-RB-05" | "BD-240" | "GATE-DLV-00" | "BD-107")
        || t.starts_with("GATE-RB-05/")
        || t.starts_with("GATE-DLV-00/")
}

fn is_foreign_or_disallowed(gate_id: &str) -> bool {
    let g = gate_id.trim();
    g.starts_with("KA-FA-")
        || g.starts_with("GATE-FA-")
        || g.starts_with("shadow.")
        || g.starts_with("GYM-")
}

fn push_str(buf: &mut Vec<u8>, s: &str) {
    buf.extend_from_slice(&(s.len() as u64).to_le_bytes());
    buf.extend_from_slice(s.as_bytes());
}

fn push_opt_str(buf: &mut Vec<u8>, opt: Option<&str>) {
    match opt {
        Some(s) => {
            buf.push(1);
            push_str(buf, s);
        }
        None => buf.push(0),
    }
}
