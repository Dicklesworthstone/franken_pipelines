//! Claim-scoped live-dependency proof harness (`BD-106`, `GATE-COUP-02/M0/live-dependency`, `P-20`).
//!
//! Proves for every M0 scored artifact that its output actually depends on every registered
//! value-bearing and selection leaf it cites, and does NOT depend on excluded/out-of-closure rows.
//!
//! Keeps the three `P-20` digests strictly separate:
//! 1. `raw_fixture_digest` — CAS digest of the perturbed copy's bytes (changes on every perturbation).
//! 2. `full_world_root` — anchor's `state_roots` (informational only).
//! 3. `croot` — claim-scoped state root (`BLAKE3("fpline.croot.v1\0" || ...)`), on which scored
//!    claim invariance vs movement is judged alongside the typed value representation.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use fpline_core::hash::{Hasher, hash};

use crate::runner::{ClaimKind, GateChildReceipt};

/// Canonical gate stage identifier (`§52.3`, `BD-106`).
pub const GATE_COUP_02_STAGE: &str = "GATE-COUP-02/M0/live-dependency";

/// Four dependency edge roles registered before any trial (`BD-106`).
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum EdgeRole {
    ValueBearing,
    Selection,
    Provenance,
    Diagnostic,
}

impl EdgeRole {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ValueBearing => "value_bearing",
            Self::Selection => "selection",
            Self::Provenance => "provenance",
            Self::Diagnostic => "diagnostic",
        }
    }
}

/// Pre-registered expected effect of perturbing or withholding a dependency edge.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ExpectedPerturbationEffect {
    /// Value-bearing leaf: perturbing it MUST move both `value_repr` and `croot`.
    ValueAndCrootMove,
    /// Selection leaf: perturbing it MUST move `cohort_membership_digest` and `croot`.
    SelectionAndCrootMove,
    /// Withholding/corrupting this leaf MUST refuse with exact `FPLINE-REF-<code>`.
    RefusesCode(u16),
    /// Provenance-only change: `raw_fixture_digest` and `provenance_digest` move while
    /// `(value_repr, croot)` stay bit-identical.
    ProvenanceOnlyUnchanged,
    /// Diagnostic-only change: `diagnostic_digest` moves while `(value_repr, croot)` stay bit-identical.
    DiagnosticOnlyUnchanged,
    /// Excluded/out-of-closure row (e.g. TAPS/ineligible filer, superseded vintage, `KA-FA-01`):
    /// `raw_fixture_digest` may move while `(value_repr, croot)` stay strictly bit-identical.
    UnaffectedExcludedRow,
}

/// One pre-registered edge in an artifact's dependency manifest.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RegisteredEdge {
    pub edge_id: String,
    pub role: EdgeRole,
    pub expected: ExpectedPerturbationEffect,
    pub description: String,
}

/// Pre-registered dependency manifest for one M0 scored artifact.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ArtifactDependencyManifest {
    pub artifact_id: String,
    pub recipe_id_version: String,
    pub selection_rule_id_version: String,
    pub tolerance_id: String,
    pub edges: Vec<RegisteredEdge>,
}

/// Canonical `P-20` claim-scoped state root inputs (`BD-106`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ClaimScopedRootInput {
    pub claim_id: String,
    pub value_fmt_qty: String,
    pub unit: String,
    pub disposition_or_refusal: String,
    pub recipe_id_version: String,
    pub selection_rule_id_version: String,
    pub cohort_membership_digest: [u8; 32],
    pub tolerance_id: String,
    /// Ordered value-bearing evidence set at its registered input precision.
    pub ordered_value_bearing_evidence: Vec<(String, String)>,
}

/// Compute `P-20` claim-scoped state root:
/// `BLAKE3("fpline.croot.v1\0" || canonical(claim_id, value, unit, disposition, recipe, selection, cohort_digest, tolerance_id, evidence))`.
#[must_use]
pub fn compute_croot(input: &ClaimScopedRootInput) -> [u8; 32] {
    fn lp(h: &mut Hasher, s: &str) {
        h.update(&(s.len() as u64).to_le_bytes());
        h.update(s.as_bytes());
    }
    let mut h = Hasher::new();
    h.update(b"fpline.croot.v1\0");
    lp(&mut h, &input.claim_id);
    lp(&mut h, &input.value_fmt_qty);
    lp(&mut h, &input.unit);
    lp(&mut h, &input.disposition_or_refusal);
    lp(&mut h, &input.recipe_id_version);
    lp(&mut h, &input.selection_rule_id_version);
    h.update(&input.cohort_membership_digest);
    lp(&mut h, &input.tolerance_id);
    h.update(&(input.ordered_value_bearing_evidence.len() as u64).to_le_bytes());
    for (k, v) in &input.ordered_value_bearing_evidence {
        lp(&mut h, k);
        lp(&mut h, v);
    }
    *h.finalize().as_bytes()
}

/// Observed output snapshot from running a candidate on one isolated fixture copy.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CandidateSnapshot {
    pub artifact_id: String,
    pub cut_anchor: String,
    pub raw_fixture_digest: [u8; 32],
    pub full_world_root: [u8; 32],
    pub croot: [u8; 32],
    pub cohort_membership_digest: [u8; 32],
    pub provenance_digest: [u8; 32],
    pub diagnostic_digest: [u8; 32],
    pub value_repr: String,
    pub refusal_code: Option<u16>,
}

/// Verdict for one evaluated edge trial.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum EdgeVerdict {
    Covered,
    MissedDependency(&'static str),
    UnexpectedLeak(&'static str),
    WrongRefusal { expected: u16, observed: Option<u16> },
    SiblingOrWrongCutRejected,
}

impl EdgeVerdict {
    #[must_use]
    pub const fn is_covered(&self) -> bool {
        matches!(self, Self::Covered)
    }

    #[must_use]
    pub const fn tag(&self) -> &'static str {
        match self {
            Self::Covered => "covered",
            Self::MissedDependency(_) => "missed_dependency",
            Self::UnexpectedLeak(_) => "unexpected_leak",
            Self::WrongRefusal { .. } => "wrong_refusal",
            Self::SiblingOrWrongCutRejected => "sibling_or_wrong_cut_rejected",
        }
    }
}

/// Recorded result for one pre-registered edge.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EdgeTrialResult {
    pub artifact_id: String,
    pub edge_id: String,
    pub role: EdgeRole,
    pub verdict: EdgeVerdict,
    pub base_croot: [u8; 32],
    pub perturbed_croot: [u8; 32],
    pub raw_changed: bool,
    pub value_changed: bool,
    pub croot_changed: bool,
}

/// Per-artifact live-dependency census.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ArtifactCensus {
    pub artifact_id: String,
    pub registered_edges: u64,
    pub covered_edges: u64,
    pub missed_edges: u64,
    pub unexpected_leaks: u64,
    pub passed: bool,
    pub trials: Vec<EdgeTrialResult>,
}

/// Stage-level `GATE-COUP-02/M0/live-dependency` receipt (`BD-106`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LiveDependencyStageReceipt {
    pub stage_key: &'static str,
    pub commit: String,
    pub cut_anchor: String,
    pub artifacts: BTreeMap<String, ArtifactCensus>,
    pub total_edges: u64,
    pub covered_edges: u64,
    pub passed: bool,
    pub receipt_digest: [u8; 32],
}

impl LiveDependencyStageReceipt {
    /// Convert into a typed `GateChildReceipt` (`ClaimKind::KnownAnswer`).
    #[must_use]
    pub fn to_gate_child_receipt(&self) -> GateChildReceipt {
        let mut hex = String::with_capacity(16);
        for b in &self.receipt_digest[..8] {
            use std::fmt::Write as _;
            let _ = write!(&mut hex, "{b:02x}");
        }
        GateChildReceipt {
            gtr_id: format!("gtr_livedep_{hex}"),
            gate_id: self.stage_key.to_owned(),
            claim_kind: ClaimKind::KnownAnswer,
            oracle_id: Some("spec:BD-106:live-dependency".into()),
            oracle_version: Some(1),
            oracle_record_digest: Some(self.receipt_digest),
            passed: self.passed,
            measured_display: format!("{}/{} edges covered", self.covered_edges, self.total_edges),
            expected_display: format!("{}/{} edges covered", self.total_edges, self.total_edges),
            max_error_display: if self.passed { "0 missed".into() } else { "FAILED".into() },
            denominator_passed: self.covered_edges,
            denominator_total: self.total_edges,
            is_target_placeholder: false,
        }
    }
}

/// Errors from manifest registration or live-dependency evaluation.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum LiveDepError {
    InvalidManifest(&'static str),
    DuplicateArtifact(String),
    UnknownArtifact(String),
    UnknownEdge { artifact_id: String, edge_id: String },
    DuplicateEvaluation { artifact_id: String, edge_id: String },
}

impl fmt::Display for LiveDepError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "BD-106 live-dependency error: {self:?}")
    }
}
impl std::error::Error for LiveDepError {}

/// Pre-registration and evaluation engine for `GATE-COUP-02/M0/live-dependency`.
#[derive(Clone, Debug)]
pub struct LiveDependencyEvaluator {
    commit: String,
    cut_anchor: String,
    manifests: BTreeMap<String, ArtifactDependencyManifest>,
    trials: BTreeMap<(String, String), EdgeTrialResult>,
}

impl LiveDependencyEvaluator {
    pub fn new(commit: impl Into<String>, cut_anchor: impl Into<String>) -> Result<Self, LiveDepError> {
        let commit = commit.into();
        let cut_anchor = cut_anchor.into();
        if commit.trim().is_empty() || cut_anchor.trim().is_empty() {
            return Err(LiveDepError::InvalidManifest("commit and cut_anchor must be non-empty"));
        }
        Ok(Self {
            commit,
            cut_anchor,
            manifests: BTreeMap::new(),
            trials: BTreeMap::new(),
        })
    }

    /// Pre-register an artifact's full dependency edge manifest BEFORE executing any trial.
    pub fn register_manifest(&mut self, manifest: ArtifactDependencyManifest) -> Result<(), LiveDepError> {
        if !self.trials.is_empty() {
            return Err(LiveDepError::InvalidManifest(
                "manifests must be pre-registered before evaluating any trial",
            ));
        }
        if manifest.artifact_id.trim().is_empty()
            || manifest.recipe_id_version.trim().is_empty()
            || manifest.selection_rule_id_version.trim().is_empty()
            || manifest.tolerance_id.trim().is_empty()
            || manifest.edges.is_empty()
        {
            return Err(LiveDepError::InvalidManifest(
                "artifact_id, recipe, selection_rule, tolerance_id, and edges must be non-empty",
            ));
        }
        if self.manifests.contains_key(&manifest.artifact_id) {
            return Err(LiveDepError::DuplicateArtifact(manifest.artifact_id));
        }
        let mut edge_ids = BTreeSet::new();
        for e in &manifest.edges {
            if e.edge_id.trim().is_empty() || !edge_ids.insert(e.edge_id.as_str()) {
                return Err(LiveDepError::InvalidManifest("edge_id must be non-empty and unique per artifact"));
            }
        }
        self.manifests.insert(manifest.artifact_id.clone(), manifest);
        Ok(())
    }

    /// Evaluate one pre-registered edge against `(base, perturbed)` isolated-copy snapshots.
    pub fn evaluate_edge(
        &mut self,
        artifact_id: &str,
        edge_id: &str,
        base: &CandidateSnapshot,
        perturbed: &CandidateSnapshot,
    ) -> Result<EdgeTrialResult, LiveDepError> {
        let manifest = self
            .manifests
            .get(artifact_id)
            .ok_or_else(|| LiveDepError::UnknownArtifact(artifact_id.to_owned()))?;
        let edge = manifest
            .edges
            .iter()
            .find(|e| e.edge_id == edge_id)
            .ok_or_else(|| LiveDepError::UnknownEdge {
                artifact_id: artifact_id.to_owned(),
                edge_id: edge_id.to_owned(),
            })?;
        let key = (artifact_id.to_owned(), edge_id.to_owned());
        if self.trials.contains_key(&key) {
            return Err(LiveDepError::DuplicateEvaluation {
                artifact_id: key.0,
                edge_id: key.1,
            });
        }

        let raw_changed = base.raw_fixture_digest != perturbed.raw_fixture_digest;
        let value_changed = base.value_repr != perturbed.value_repr;
        let croot_changed = base.croot != perturbed.croot;
        let cohort_changed = base.cohort_membership_digest != perturbed.cohort_membership_digest;
        let prov_changed = base.provenance_digest != perturbed.provenance_digest;
        let diag_changed = base.diagnostic_digest != perturbed.diagnostic_digest;

        let verdict = if base.artifact_id != artifact_id
            || perturbed.artifact_id != artifact_id
            || base.cut_anchor != self.cut_anchor
            || perturbed.cut_anchor != self.cut_anchor
        {
            EdgeVerdict::SiblingOrWrongCutRejected
        } else if base.refusal_code.is_some() {
            EdgeVerdict::MissedDependency("base snapshot already refused before perturbation")
        } else if base.croot == [0u8; 32] {
            EdgeVerdict::MissedDependency("base snapshot carries all-zero croot")
        } else {
            match edge.expected {
                ExpectedPerturbationEffect::ValueAndCrootMove => {
                    if !raw_changed {
                        EdgeVerdict::MissedDependency("perturbed fixture raw digest did not change")
                    } else if perturbed.refusal_code.is_some() {
                        EdgeVerdict::MissedDependency("unexpected refusal on value-bearing perturbation")
                    } else if !value_changed {
                        EdgeVerdict::MissedDependency("hard-coded or dead input: value did not move")
                    } else if !croot_changed {
                        EdgeVerdict::MissedDependency("croot did not reflect value-bearing movement")
                    } else {
                        EdgeVerdict::Covered
                    }
                }
                ExpectedPerturbationEffect::SelectionAndCrootMove => {
                    if !raw_changed {
                        EdgeVerdict::MissedDependency("perturbed fixture raw digest did not change")
                    } else if perturbed.refusal_code.is_some() {
                        EdgeVerdict::MissedDependency("unexpected refusal on selection perturbation")
                    } else if !cohort_changed {
                        EdgeVerdict::MissedDependency("selection perturbation did not move cohort membership")
                    } else if !croot_changed {
                        EdgeVerdict::MissedDependency("croot did not reflect selection change")
                    } else {
                        EdgeVerdict::Covered
                    }
                }
                ExpectedPerturbationEffect::RefusesCode(expected) => {
                    if !raw_changed {
                        EdgeVerdict::MissedDependency(
                            "withheld/corrupted fixture raw digest did not change",
                        )
                    } else if perturbed.refusal_code == Some(expected) {
                        EdgeVerdict::Covered
                    } else {
                        EdgeVerdict::WrongRefusal {
                            expected,
                            observed: perturbed.refusal_code,
                        }
                    }
                }
                ExpectedPerturbationEffect::ProvenanceOnlyUnchanged => {
                    if perturbed.refusal_code.is_some() {
                        EdgeVerdict::UnexpectedLeak("unexpected refusal on provenance-only perturbation")
                    } else if !raw_changed || !prov_changed {
                        EdgeVerdict::MissedDependency("provenance perturbation did not move raw/provenance digests")
                    } else if value_changed || croot_changed {
                        EdgeVerdict::UnexpectedLeak("provenance-only change perturbed value or croot")
                    } else {
                        EdgeVerdict::Covered
                    }
                }
                ExpectedPerturbationEffect::DiagnosticOnlyUnchanged => {
                    if perturbed.refusal_code.is_some() {
                        EdgeVerdict::UnexpectedLeak("unexpected refusal on diagnostic-only perturbation")
                    } else if !diag_changed {
                        EdgeVerdict::MissedDependency("diagnostic perturbation did not move diagnostic digest")
                    } else if value_changed || croot_changed {
                        EdgeVerdict::UnexpectedLeak("diagnostic-only change perturbed value or croot")
                    } else {
                        EdgeVerdict::Covered
                    }
                }
                ExpectedPerturbationEffect::UnaffectedExcludedRow => {
                    if perturbed.refusal_code.is_some() {
                        EdgeVerdict::UnexpectedLeak("unexpected refusal on excluded-row perturbation")
                    } else if !raw_changed {
                        EdgeVerdict::MissedDependency("excluded-row perturbation raw digest did not change")
                    } else if value_changed || croot_changed || cohort_changed {
                        EdgeVerdict::UnexpectedLeak("excluded/out-of-closure row leaked into value, cohort, or croot")
                    } else {
                        EdgeVerdict::Covered
                    }
                }
            }
        };

        let result = EdgeTrialResult {
            artifact_id: artifact_id.to_owned(),
            edge_id: edge_id.to_owned(),
            role: edge.role,
            verdict,
            base_croot: base.croot,
            perturbed_croot: perturbed.croot,
            raw_changed,
            value_changed,
            croot_changed,
        };
        self.trials.insert(key, result.clone());
        Ok(result)
    }

    /// Finalize `GATE-COUP-02/M0/live-dependency`. Any unevaluated edge, missed dependency,
    /// unexpected leak, wrong refusal, or sibling substitution fails the artifact and stage.
    pub fn finalize(&self) -> Result<LiveDependencyStageReceipt, LiveDepError> {
        if self.manifests.is_empty() {
            return Err(LiveDepError::InvalidManifest("no artifacts registered"));
        }
        let mut artifacts = BTreeMap::new();
        let mut total_edges = 0u64;
        let mut covered_edges = 0u64;
        let mut all_passed = true;

        fn lp(h: &mut Hasher, s: &str) {
            h.update(&(s.len() as u64).to_le_bytes());
            h.update(s.as_bytes());
        }
        let mut h = Hasher::new();
        h.update(b"fpline.coupon.gate-coup-02.live-dependency/1\0");
        lp(&mut h, GATE_COUP_02_STAGE);
        lp(&mut h, &self.commit);
        lp(&mut h, &self.cut_anchor);

        for (aid, manifest) in &self.manifests {
            lp(&mut h, &manifest.recipe_id_version);
            lp(&mut h, &manifest.selection_rule_id_version);
            lp(&mut h, &manifest.tolerance_id);
            let mut art_trials = Vec::with_capacity(manifest.edges.len());
            let mut art_cov = 0u64;
            let mut art_missed = 0u64;
            let mut art_leaks = 0u64;

            for edge in &manifest.edges {
                let trial = self
                    .trials
                    .get(&(aid.clone(), edge.edge_id.clone()))
                    .cloned()
                    .unwrap_or(EdgeTrialResult {
                        artifact_id: aid.clone(),
                        edge_id: edge.edge_id.clone(),
                        role: edge.role,
                        verdict: EdgeVerdict::MissedDependency("registered edge was never evaluated"),
                        base_croot: [0u8; 32],
                        perturbed_croot: [0u8; 32],
                        raw_changed: false,
                        value_changed: false,
                        croot_changed: false,
                    });
                match trial.verdict {
                    EdgeVerdict::Covered => art_cov += 1,
                    EdgeVerdict::UnexpectedLeak(_) => art_leaks += 1,
                    _ => art_missed += 1,
                }
                lp(&mut h, aid);
                lp(&mut h, &trial.edge_id);
                lp(&mut h, trial.role.as_str());
                lp(&mut h, trial.verdict.tag());
                match &trial.verdict {
                    EdgeVerdict::MissedDependency(msg) | EdgeVerdict::UnexpectedLeak(msg) => {
                        h.update(&[1]);
                        lp(&mut h, msg);
                    }
                    EdgeVerdict::WrongRefusal { expected, observed } => {
                        h.update(&[2]);
                        h.update(&expected.to_le_bytes());
                        match observed {
                            Some(obs) => {
                                h.update(&[1]);
                                h.update(&obs.to_le_bytes());
                            }
                            None => {
                                h.update(&[0]);
                            }
                        }
                    }
                    _ => {
                        h.update(&[0]);
                    }
                }
                h.update(&[
                    u8::from(trial.raw_changed),
                    u8::from(trial.value_changed),
                    u8::from(trial.croot_changed),
                ]);
                h.update(&trial.base_croot);
                h.update(&trial.perturbed_croot);
                art_trials.push(trial);
            }

            let reg = manifest.edges.len() as u64;
            let art_pass = art_cov == reg && art_missed == 0 && art_leaks == 0;
            if !art_pass {
                all_passed = false;
            }
            total_edges += reg;
            covered_edges += art_cov;
            artifacts.insert(
                aid.clone(),
                ArtifactCensus {
                    artifact_id: aid.clone(),
                    registered_edges: reg,
                    covered_edges: art_cov,
                    missed_edges: art_missed,
                    unexpected_leaks: art_leaks,
                    passed: art_pass,
                    trials: art_trials,
                },
            );
        }

        h.update(&covered_edges.to_le_bytes());
        h.update(&total_edges.to_le_bytes());
        h.update(&[u8::from(all_passed)]);
        let inner = *h.finalize().as_bytes();
        let receipt_digest = *hash(&inner).as_bytes();

        Ok(LiveDependencyStageReceipt {
            stage_key: GATE_COUP_02_STAGE,
            commit: self.commit.clone(),
            cut_anchor: self.cut_anchor.clone(),
            artifacts,
            total_edges,
            covered_edges,
            passed: all_passed,
            receipt_digest,
        })
    }
}
