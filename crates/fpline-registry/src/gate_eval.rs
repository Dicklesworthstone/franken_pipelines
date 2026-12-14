//! Pure M0 production gate evaluator shared by CLI and CI (`BD-397`, `§51.10`, `BDF-073`).
//!
//! Operates strictly on pinned immutable catalogue, candidate cut, eligible-witness snapshot,
//! fallback evidence, and owner-decision inputs. Performs zero `CELL-GATE` writes, zero I/O,
//! zero wall-clock reads, zero subprocess launches, and carries zero `fpline-coupon` or
//! `fpline-lab` dependency (`INV-COUP-01`, `INV-COUP-03`).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use fpline_core::Digest;
use fpline_core::hash::Hasher;

use crate::{ErrorKind, RegistryError};

/// Single claim kind per eligible witness record (`INV-COUP-03`, `§52.3`).
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum ClaimKind { K, R, D, P, F }

impl ClaimKind {
    pub fn parse(token: &str) -> Option<Self> {
        match token.trim() {
            "K" => Some(Self::K), "R" => Some(Self::R), "D" => Some(Self::D),
            "P" => Some(Self::P), "F" => Some(Self::F), _ => None,
        }
    }

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self { Self::K => "K", Self::R => "R", Self::D => "D", Self::P => "P", Self::F => "F" }
    }
}

/// Permitted outcome category for a witness record.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum OutcomeKind { Pass, Fail, NotRun, KillTriggered }

impl OutcomeKind {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Pass => "PASS", Self::Fail => "FAIL",
            Self::NotRun => "NOT-RUN", Self::KillTriggered => "KILL-TRIGGERED",
        }
    }
}

/// Four canonical `§51.10` stage acceptance classes.
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum AcceptanceClass {
    /// Requires an eligible `PASS` witness matching the exact `(gate, stage, subject, scope)`.
    Pass,
    /// Requires measured records (`measured_denominators > 0`) with a permitted outcome or registered NOT-RUN reason.
    Record,
    /// Satisfied by permitted `PASS` OR by registered kill trigger paired with shipped fallback evidence.
    Kill { trigger_id: String, required_fallback_id: String },
    /// Owner-gated (`cond:<OPEN-id>`): default fallback governs base scope (including under narrower/expired/denied
    /// approvals); an explicitly requested approved scope requires an active approval and its own `PASS`.
    Cond { open_id: String, default_fallback_id: String },
}

impl AcceptanceClass {
    #[must_use]
    pub const fn class_token(&self) -> &'static str {
        match self {
            Self::Pass => "pass", Self::Record => "record",
            Self::Kill { .. } => "kill", Self::Cond { .. } => "cond",
        }
    }

    /// Exact typed requirement token preserving `cond:<OPEN-id>` (PR6).
    #[must_use]
    pub fn requirement_token(&self) -> String {
        match self {
            Self::Pass => "pass".into(),
            Self::Record => "record".into(),
            Self::Kill { .. } => "kill".into(),
            Self::Cond { open_id, .. } => format!("cond:{open_id}"),
        }
    }
}

/// Canonical `(gate_id, stage)` lineage key.
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct StageKey {
    pub gate_id: String,
    pub stage: String,
}

impl StageKey {
    pub fn new(gate_id: impl Into<String>, stage: impl Into<String>) -> Self {
        Self { gate_id: gate_id.into(), stage: stage.into() }
    }

    #[must_use]
    pub fn display_key(&self) -> String { format!("{}/{}", self.gate_id, self.stage) }
}

/// One pinned stage specification in the production `GateCatalogue`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GateStageSpec {
    pub gate_id: String,
    pub stage: String,
    pub aliases: BTreeSet<String>,
    pub milestone: String,
    pub acceptance: AcceptanceClass,
    pub claim_kind: ClaimKind,
    pub permitted_outcomes: BTreeSet<OutcomeKind>,
    /// Registered permitted `NOT-RUN` reasons for this row (`§51.10:18991`).
    pub permitted_not_run_reasons: BTreeSet<String>,
    /// Row policy defining whether a newer eligible `NOT-RUN` leaves an earlier `PASS` usable (`§51.10:19012`).
    pub not_run_preserves_prior_pass: bool,
    pub required_subject: String,
    pub required_scope: String,
    pub forbidden_scopes: BTreeSet<String>,
    pub prerequisites: Vec<StageKey>,
    pub allow_earlier_commit_equivalence: bool,
}

impl GateStageSpec {
    /// A named BD-238 stage measures one process graph, including when the
    /// milestone requests a matrix of normal and fallback builds.
    #[must_use]
    pub fn admission_profile(&self) -> Option<&str> {
        if self.gate_id != "INT-AS-001" { return None; }
        let (_, name) = self.stage.split_once("/profile:")?;
        (!name.is_empty() && self.required_scope.strip_prefix("profile:") == Some(name)).then_some(name)
    }
}

/// Immutable pinned production gate catalogue with canonical alias index and DAG check.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GateCatalogue {
    revision: String,
    registry_digest: Digest,
    stages: BTreeMap<StageKey, GateStageSpec>,
    alias_to_canonical: BTreeMap<String, String>,
    topo_order: Vec<StageKey>,
    digest: Digest,
}

impl GateCatalogue {
    pub fn new(
        revision: impl Into<String>,
        registry_digest: Digest,
        specs: Vec<GateStageSpec>,
    ) -> Result<Self, RegistryError> {
        let revision = revision.into();
        if revision.trim().is_empty() {
            return Err(eval_err("<catalogue>", "revision", ErrorKind::MissingField, "catalogue revision must not be empty"));
        }
        if is_zero_digest(registry_digest) {
            return Err(eval_err("<catalogue>", "registry_digest", ErrorKind::InvalidValue, "registry_digest must not be zero"));
        }
        if specs.is_empty() {
            return Err(eval_err("<catalogue>", "stages", ErrorKind::MissingField, "catalogue must declare at least one gate stage"));
        }

        let mut stages: BTreeMap<StageKey, GateStageSpec> = BTreeMap::new();
        let mut canonical_gates: BTreeSet<String> = BTreeSet::new();
        let mut alias_to_canonical: BTreeMap<String, String> = BTreeMap::new();

        for mut spec in specs {
            if spec.gate_id.trim().is_empty() || spec.stage.trim().is_empty() {
                return Err(eval_err(&spec.gate_id, "gate_id", ErrorKind::MissingField, "gate_id and stage must be non-empty"));
            }
            if spec.required_subject.trim().is_empty() || spec.required_scope.trim().is_empty() {
                return Err(eval_err(&spec.gate_id, "required_subject", ErrorKind::MissingField, "required_subject and required_scope must be non-empty"));
            }
            if spec.forbidden_scopes.contains(&spec.required_scope) {
                return Err(eval_err(&spec.gate_id, "forbidden_scopes", ErrorKind::InvalidValue, "required_scope cannot also be forbidden"));
            }
            if spec.permitted_outcomes.contains(&OutcomeKind::NotRun) {
                if spec.permitted_not_run_reasons.is_empty()
                    || spec.permitted_not_run_reasons.iter().any(|r| r.trim().is_empty())
                {
                    return Err(eval_err(&spec.gate_id, "permitted_not_run_reasons", ErrorKind::MissingField, "stage permitting NOT-RUN must declare non-empty permitted_not_run_reasons"));
                }
            }
            match &spec.acceptance {
                AcceptanceClass::Pass if !spec.permitted_outcomes.contains(&OutcomeKind::Pass) => {
                    return Err(eval_err(&spec.gate_id, "permitted_outcomes", ErrorKind::InvalidValue, "pass stage must permit PASS"));
                }
                AcceptanceClass::Record if spec.permitted_outcomes.is_empty() => {
                    return Err(eval_err(&spec.gate_id, "permitted_outcomes", ErrorKind::MissingField, "record stage must declare permitted outcomes"));
                }
                AcceptanceClass::Kill { trigger_id, required_fallback_id } => {
                    if trigger_id.trim().is_empty() || required_fallback_id.trim().is_empty() {
                        return Err(eval_err(&spec.gate_id, "acceptance", ErrorKind::MissingField, "kill stage requires non-empty trigger_id and required_fallback_id"));
                    }
                    if !spec.permitted_outcomes.contains(&OutcomeKind::Pass)
                        && !spec.permitted_outcomes.contains(&OutcomeKind::KillTriggered)
                    {
                        return Err(eval_err(&spec.gate_id, "permitted_outcomes", ErrorKind::InvalidValue, "kill stage must permit PASS or KILL-TRIGGERED"));
                    }
                }
                AcceptanceClass::Cond { open_id, default_fallback_id }
                    if !open_id.starts_with("OPEN-") || default_fallback_id.trim().is_empty() =>
                {
                    return Err(eval_err(&spec.gate_id, "acceptance", ErrorKind::InvalidValue, "cond stage requires OPEN-* id and non-empty default_fallback_id"));
                }
                _ => {}
            }
            canonical_gates.insert(spec.gate_id.clone());
            for alias in &spec.aliases {
                if alias.trim().is_empty() {
                    return Err(eval_err(&spec.gate_id, "aliases", ErrorKind::InvalidValue, "alias must not be empty"));
                }
                if alias == &spec.gate_id {
                    return Err(eval_err(&spec.gate_id, "aliases", ErrorKind::DuplicateIdentity, "alias cannot duplicate its own canonical gate_id"));
                }
                if let Some(prev) = alias_to_canonical.get(alias) && prev != &spec.gate_id {
                    return Err(eval_err(&spec.gate_id, "aliases", ErrorKind::DuplicateIdentity, format!("alias '{alias}' already mapped to '{prev}'")));
                }
                alias_to_canonical.insert(alias.clone(), spec.gate_id.clone());
            }
            spec.prerequisites.sort();
            spec.prerequisites.dedup();
            let key = StageKey::new(&spec.gate_id, &spec.stage);
            if stages.insert(key.clone(), spec).is_some() {
                return Err(eval_err(&key.display_key(), "stage", ErrorKind::DuplicateIdentity, "duplicate (gate_id, stage) row"));
            }
        }

        for (alias, target) in &alias_to_canonical {
            if canonical_gates.contains(alias) {
                return Err(eval_err(target, "aliases", ErrorKind::DuplicateIdentity, format!("alias '{alias}' collides with canonical gate_id")));
            }
        }

        // Canonicalize prerequisite gate aliases and verify DAG acyclicity.
        let mut normalized_prereqs: BTreeMap<StageKey, Vec<StageKey>> = BTreeMap::new();
        for (key, spec) in &stages {
            let mut resolved = Vec::with_capacity(spec.prerequisites.len());
            for prereq in &spec.prerequisites {
                let canon_gate = alias_to_canonical.get(&prereq.gate_id).cloned().unwrap_or_else(|| prereq.gate_id.clone());
                let pkey = StageKey::new(canon_gate, &prereq.stage);
                if pkey == *key {
                    return Err(eval_err(&key.display_key(), "prerequisites", ErrorKind::InvalidValue, "stage cannot declare itself as a prerequisite"));
                }
                if !stages.contains_key(&pkey) {
                    return Err(eval_err(&key.display_key(), "prerequisites", ErrorKind::InvalidValue, format!("unknown prerequisite stage '{}'", pkey.display_key())));
                }
                resolved.push(pkey);
            }
            resolved.sort();
            resolved.dedup();
            normalized_prereqs.insert(key.clone(), resolved);
        }
        for (key, resolved) in normalized_prereqs {
            if let Some(spec) = stages.get_mut(&key) { spec.prerequisites = resolved; }
        }

        let topo_order = compute_topo_order(&stages)?;
        let digest = hash_catalogue(&revision, registry_digest, &stages);
        Ok(Self { revision, registry_digest, stages, alias_to_canonical, topo_order, digest })
    }

    #[must_use]
    pub fn revision(&self) -> &str { &self.revision }
    #[must_use]
    pub const fn registry_digest(&self) -> Digest { self.registry_digest }
    #[must_use]
    pub const fn digest(&self) -> Digest { self.digest }

    #[must_use]
    pub fn canonical_gate_id<'a>(&'a self, id_or_alias: &'a str) -> &'a str {
        let trimmed = id_or_alias.trim();
        self.alias_to_canonical.get(trimmed).map_or(trimmed, String::as_str)
    }

    /// Catalogue list projection for CLI/CI verb surfaces (`gate list [--milestone M]`).
    #[must_use]
    pub fn list_stages(&self, milestone: Option<&str>) -> Vec<&GateStageSpec> {
        self.stages.values().filter(|s| milestone.is_none_or(|m| s.milestone.eq_ignore_ascii_case(m))).collect()
    }

    /// Catalogue show projection resolving canonical ID or registered alias (`gate show`).
    #[must_use]
    pub fn show_stage(&self, gate_id_or_alias: &str, stage: &str) -> Option<&GateStageSpec> {
        self.stages.get(&StageKey::new(self.canonical_gate_id(gate_id_or_alias), stage.trim()))
    }
}

/// Pinned candidate cut input tuple (`BD-397`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CandidateCut {
    pub commit: String,
    pub build_profile: String,
    pub subject: String,
    pub anchor_id: String,
    pub anchor_digest: Digest,
    pub registry_digest: Digest,
    pub cut_seq: u64,
    pub cut_unix_secs: i64,
    pub required_stages: BTreeSet<StageKey>,
    /// Optional explicit per-stage scope override (e.g., requesting an owner-approved scope on a `cond:<OPEN-id>` stage).
    pub requested_scopes: BTreeMap<StageKey, String>,
    pub target_record_id: Option<String>,
}

impl CandidateCut {
    /// Deterministic BLAKE3 digest of this candidate cut for BD-042 `inputs` provenance.
    #[must_use]
    pub fn digest(&self) -> Digest {
        let mut h = Hasher::new();
        h.update(b"fpline.candidate_cut.v1\0");
        lp(&mut h, &self.commit);
        lp(&mut h, &self.build_profile);
        lp(&mut h, &self.subject);
        lp(&mut h, &self.anchor_id);
        h.update(self.anchor_digest.as_bytes());
        h.update(self.registry_digest.as_bytes());
        h.update(&self.cut_seq.to_le_bytes());
        h.update(&self.cut_unix_secs.to_le_bytes());
        h.update(&(self.required_stages.len() as u32).to_le_bytes());
        for s in &self.required_stages { lp(&mut h, &s.display_key()); }
        h.update(&(self.requested_scopes.len() as u32).to_le_bytes());
        for (k, v) in &self.requested_scopes { lp(&mut h, &k.display_key()); lp(&mut h, v); }
        lp(&mut h, self.target_record_id.as_deref().unwrap_or(""));
        h.finalize()
    }
}

/// Validation result of a witness's cited BD-042 log supplied by BD-097 / caller.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum LogValidationState {
    Valid { log_digest: Digest, trace_digest: Digest },
    Invalid { violation_id: String, detail: String },
    Missing,
}

/// Outcome recorded on a candidate `CELL-GATE` witness record.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum WitnessOutcome {
    Pass,
    Fail { reason: String },
    NotRun { reason: String },
    KillTriggered { trigger_id: String },
    Invalidated { target_record_id: Option<String>, reason: String },
    Withdrawn { target_record_id: Option<String>, reason: String },
}

/// Recorded equivalence allowing an earlier-commit witness to cover the current commit/scope.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EquivalenceProof {
    pub for_commit: String,
    pub covered_scope: String,
    pub proof_digest: Digest,
}

/// Recorded consuming-scope equivalence bridging a pinned prior prerequisite witness to a successor
/// witness (`§51.10:19014-19017`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PrereqEquivalence {
    pub prior_witness_digest: Digest,
    pub successor_witness_digest: Digest,
    pub consuming_scope: String,
    pub proof_digest: Digest,
}

/// Immutable candidate `gtr_` record from an authority-verified snapshot.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WitnessCandidate {
    pub record_id: String,
    pub seq: u64,
    pub recorded_at_unix_secs: i64,
    pub gate_id: String,
    pub stage: String,
    pub commit: String,
    pub build_profile: String,
    pub subject: String,
    pub scope: String,
    pub registry_digest: Digest,
    pub anchor_id: String,
    pub anchor_digest: Digest,
    pub witness_anchor_seq: u64,
    pub claim_kind: ClaimKind,
    pub outcome: WitnessOutcome,
    pub measured_denominators: u64,
    pub log_state: LogValidationState,
    pub witness_digest: Digest,
    pub prerequisite_witnesses: BTreeMap<StageKey, Digest>,
    pub prerequisite_equivalences: BTreeMap<StageKey, PrereqEquivalence>,
    pub equivalence_proof: Option<EquivalenceProof>,
    pub owner_decision_id: Option<String>,
    pub pre_exclusion: Option<String>,
}

/// Verified shipped fallback / default-fallback evidence for `kill` and `cond:<OPEN-id>`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FallbackEvidence {
    pub fallback_id: String,
    pub target_id: String,
    pub subject: String,
    pub scope: String,
    pub commit: String,
    pub build_profile: String,
    pub evidence_digest: Digest,
    pub shipped_verified: bool,
    pub prerequisite_witnesses: BTreeMap<StageKey, Digest>,
}

/// Immutable snapshot of an owner decision for `cond:<OPEN-id>`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OwnerDecisionEvidence {
    pub open_id: String,
    pub odr_id: String,
    pub approved_scope: String,
    pub decided_at_unix_secs: i64,
    pub expires_at_unix_secs: Option<i64>,
    pub superseded: bool,
    pub decision_digest: Digest,
}

/// Canonical permutation-invariant BLAKE3 digest over an immutable candidate witness snapshot.
#[must_use]
pub fn hash_witness_snapshot(candidates: &[WitnessCandidate]) -> Digest {
    let mut sorted: Vec<&WitnessCandidate> = candidates.iter().collect();
    sorted.sort_by(|a, b| a.seq.cmp(&b.seq).then_with(|| a.record_id.cmp(&b.record_id)));
    let mut h = Hasher::new();
    h.update(b"fpline.witness_snapshot.v1\0");
    h.update(&(sorted.len() as u32).to_le_bytes());
    for w in sorted {
        lp(&mut h, &w.record_id);
        h.update(&w.seq.to_le_bytes());
        lp(&mut h, &w.gate_id);
        lp(&mut h, &w.stage);
        lp(&mut h, &w.commit);
        lp(&mut h, &w.subject);
        lp(&mut h, &w.scope);
        lp(&mut h, &w.anchor_id);
        h.update(w.anchor_digest.as_bytes());
        h.update(&w.witness_anchor_seq.to_le_bytes());
        lp(&mut h, w.claim_kind.as_str());
        h.update(w.witness_digest.as_bytes());
    }
    h.finalize()
}

/// Explicit reason a candidate witness was excluded from satisfying a stage.
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum ExclusionReason {
    OutsideCut, SelfWitness, UpstreamExcluded(String), RegistryDigestMismatch, BuildProfileMismatch,
    AnchorMismatch, ForbiddenScope(String), IncompatibleSubject, IncompatibleScope, SubjectSelectorMismatch,
    EarlierCommitWithoutEquivalence, ClaimKindMismatch, ZeroDigest, LogInvalid(String), LogMissing,
    OutcomeNotPermitted, MissingMeasuredDenominators, MissingNotRunReason, UnregisteredNotRunReason(String),
    StalePrerequisite { prereq: String, detail: String },
    StaleClosure { open_id: String, odr_id: String },
    SupersededByInvalidation { by_record_id: String },
    SupersededByFailure { by_record_id: String },
    SupersededByWithdrawal { by_record_id: String },
    SupersededByNotRun { by_record_id: String },
}

impl ExclusionReason {
    #[must_use]
    pub fn code_token(&self) -> String {
        match self {
            Self::OutsideCut => "outside_cut".into(),
            Self::SelfWitness => "self_witness".into(),
            Self::UpstreamExcluded(_) => "upstream_excluded".into(),
            Self::RegistryDigestMismatch => "registry_digest_mismatch".into(),
            Self::BuildProfileMismatch => "build_profile_mismatch".into(),
            Self::AnchorMismatch => "anchor_mismatch".into(),
            Self::ForbiddenScope(_) => "forbidden_scope".into(),
            Self::IncompatibleSubject => "unrelated_subject".into(),
            Self::SubjectSelectorMismatch => "subject_selector_mismatch".into(),
            Self::IncompatibleScope => "incompatible_scope".into(),
            Self::EarlierCommitWithoutEquivalence => "earlier_commit_unverified".into(),
            Self::ClaimKindMismatch => "claim_kind_mismatch".into(),
            Self::ZeroDigest => "zero_digest".into(),
            Self::LogInvalid(vid) => format!("log_invalid:{vid}"),
            Self::LogMissing => "log_missing".into(),
            Self::OutcomeNotPermitted => "outcome_not_permitted".into(),
            Self::MissingMeasuredDenominators => "missing_measured_denominators".into(),
            Self::MissingNotRunReason => "missing_not_run_reason".into(),
            Self::UnregisteredNotRunReason(_) => "unregistered_not_run_reason".into(),
            Self::StalePrerequisite { .. } => "stale_prerequisite".into(),
            Self::StaleClosure { .. } => "stale_closure".into(),
            Self::SupersededByInvalidation { .. } => "superseded_by_invalidation".into(),
            Self::SupersededByFailure { .. } => "superseded_by_failure".into(),
            Self::SupersededByWithdrawal { .. } => "superseded_by_withdrawal".into(),
            Self::SupersededByNotRun { .. } => "superseded_by_not_run".into(),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ExcludedWitness {
    pub record_id: String,
    pub reason: ExclusionReason,
}

/// Which acceptance branch satisfied a stage.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SelectedBranch {
    Pass,
    RecordedOutcome { outcome: OutcomeKind, measured_denominators: u64 },
    KillFallback { trigger_id: String, fallback_id: String, fallback_digest: Digest },
    OwnerDefaultFallback { open_id: String, fallback_id: String, fallback_digest: Digest },
    OwnerApprovedPass { open_id: String, odr_id: String, approved_scope: String, decision_digest: Digest },
}

impl SelectedBranch {
    #[must_use]
    pub const fn branch_name(&self) -> &'static str {
        match self {
            Self::Pass => "pass",
            Self::RecordedOutcome { .. } => "record",
            Self::KillFallback { .. } => "kill_fallback",
            Self::OwnerDefaultFallback { .. } => "owner_default_fallback",
            Self::OwnerApprovedPass { .. } => "owner_approved_pass",
        }
    }
}

/// Precise missing / failure cause when a stage is unsatisfied.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum MissingReason {
    MissingStage,
    LogInvalid { violation_id: String },
    SelfWitness,
    ForbiddenScope { scope: String },
    StaleClosure { open_id: String, odr_id: String },
    SupersededByInvalidation { by_record_id: String, reason: String },
    SupersededByWithdrawal { by_record_id: String, reason: String },
    SupersededByFailure { by_record_id: String, reason: String },
    SupersededByNotRun { by_record_id: String, reason: String },
    StalePrerequisite { prereq: String, detail: String },
    FallbackEvidenceMissing { fallback_id: String },
    AnchorMismatch, UnrelatedSubject, IncompatibleScope, EarlierCommitWithoutEquivalence,
    ClaimKindMismatch, OutcomeNotPermitted, MissingMeasuredDenominators,
    MissingNotRunReason, UnregisteredNotRunReason, LogMissing, NoEligibleWitness,
    MissingProfile, SubjectSelectorMismatch,
}

impl MissingReason {
    /// Canonical machine token used by CLI/CI diagnostics and BD-397 e2e assertions.
    #[must_use]
    pub fn code_token(&self) -> String {
        match self {
            Self::MissingStage => "missing_stage".into(),
            Self::LogInvalid { violation_id } => format!("log_invalid:{violation_id}"),
            Self::SelfWitness => "self_witness".into(),
            Self::ForbiddenScope { .. } => "forbidden_scope".into(),
            Self::StaleClosure { .. } => "stale_closure".into(),
            Self::SupersededByInvalidation { .. } => "superseded_by_invalidation".into(),
            Self::SupersededByWithdrawal { .. } => "superseded_by_withdrawal".into(),
            Self::SupersededByFailure { .. } => "superseded_by_failure".into(),
            Self::SupersededByNotRun { .. } => "superseded_by_not_run".into(),
            Self::StalePrerequisite { .. } => "stale_prerequisite".into(),
            Self::FallbackEvidenceMissing { .. } => "fallback_evidence_missing".into(),
            Self::AnchorMismatch => "anchor_mismatch".into(),
            Self::UnrelatedSubject => "unrelated_subject".into(),
            Self::IncompatibleScope => "incompatible_scope".into(),
            Self::EarlierCommitWithoutEquivalence => "earlier_commit_unverified".into(),
            Self::ClaimKindMismatch => "claim_kind_mismatch".into(),
            Self::OutcomeNotPermitted => "outcome_not_permitted".into(),
            Self::MissingMeasuredDenominators => "missing_measured_denominators".into(),
            Self::MissingNotRunReason => "missing_not_run_reason".into(),
            Self::UnregisteredNotRunReason => "unregistered_not_run_reason".into(),
            Self::LogMissing => "log_missing".into(),
            Self::NoEligibleWitness => "no_eligible_witness".into(),
            Self::MissingProfile => "incomplete{missing_profile}".into(),
            Self::SubjectSelectorMismatch => "subject_selector_mismatch".into(),
        }
    }
}

impl fmt::Display for MissingReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { f.write_str(&self.code_token()) }
}

/// Evaluation outcome for one required stage.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StageEvaluation {
    pub gate_id: String,
    pub stage: String,
    pub requirement: String,
    pub satisfied: bool,
    pub branch: Option<SelectedBranch>,
    pub selected_record_id: Option<String>,
    pub selected_recorded_at_unix_secs: Option<i64>,
    pub witness_digests: Vec<Digest>,
    pub missing_reason: Option<MissingReason>,
    pub exclusions: Vec<ExcludedWitness>,
}

impl StageEvaluation {
    #[must_use]
    pub fn primary_witness_digest(&self) -> Option<Digest> { self.witness_digests.first().copied() }

    fn unsatisfied(
        gate_id: String, stage: String, requirement: String,
        reason: MissingReason, mut exclusions: Vec<ExcludedWitness>,
    ) -> Self {
        exclusions.sort_by(|a, b| a.record_id.cmp(&b.record_id).then_with(|| a.reason.cmp(&b.reason)));
        Self {
            gate_id, stage, requirement, satisfied: false, branch: None,
            selected_record_id: None, selected_recorded_at_unix_secs: None,
            witness_digests: Vec::new(), missing_reason: Some(reason), exclusions,
        }
    }

    fn satisfied_fallback(
        spec: &GateStageSpec, requirement: String, branch: SelectedBranch,
        digest: Digest, mut exclusions: Vec<ExcludedWitness>,
    ) -> Self {
        exclusions.sort_by(|a, b| a.record_id.cmp(&b.record_id).then_with(|| a.reason.cmp(&b.reason)));
        Self {
            gate_id: spec.gate_id.clone(), stage: spec.stage.clone(), requirement, satisfied: true,
            branch: Some(branch), selected_record_id: None, selected_recorded_at_unix_secs: None,
            witness_digests: vec![digest], missing_reason: None, exclusions,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct ClassCounts {
    pub total: usize,
    pub satisfied: usize,
    pub unsatisfied: usize,
}

/// Complete deterministic report returned by `evaluate_gates`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GateEvaluationReport {
    pub catalogue_revision: String,
    pub registry_digest: Digest,
    pub cut_anchor_id: String,
    pub cut_anchor_digest: Digest,
    pub commit: String,
    pub build_profile: String,
    pub subject: String,
    pub stages: BTreeMap<StageKey, StageEvaluation>,
    pub per_class_counts: BTreeMap<String, ClassCounts>,
    pub all_satisfied: bool,
    pub report_digest: Digest,
}

/// Evaluate all `cut.required_stages` purely against the pinned `catalogue` and immutable evidence
/// snapshots (`BD-397`, `§51.10`). Output and `report_digest` are strictly invariant to candidate
/// slice permutation and alias naming.
pub fn evaluate_gates(
    catalogue: &GateCatalogue,
    cut: &CandidateCut,
    candidates: &[WitnessCandidate],
    fallbacks: &[FallbackEvidence],
    owner_decisions: &[OwnerDecisionEvidence],
) -> Result<GateEvaluationReport, RegistryError> {
    if cut.registry_digest != catalogue.registry_digest() {
        return Err(eval_err("<cut>", "registry_digest", ErrorKind::InvalidValue, "candidate cut registry_digest disagrees with pinned catalogue"));
    }
    if is_zero_digest(cut.anchor_digest)
        || cut.commit.trim().is_empty()
        || cut.build_profile.trim().is_empty()
        || cut.anchor_id.trim().is_empty()
    {
        return Err(eval_err("<cut>", "candidate_cut", ErrorKind::InvalidValue, "candidate cut requires non-empty commit, build_profile, anchor_id, and non-zero anchor_digest"));
    }

    let mut seen_ids = BTreeSet::new();
    let mut sorted_candidates: Vec<&WitnessCandidate> = Vec::with_capacity(candidates.len());
    for cand in candidates {
        if !seen_ids.insert(cand.record_id.as_str()) {
            return Err(eval_err(&cand.record_id, "record_id", ErrorKind::DuplicateIdentity, "duplicate witness record_id in snapshot"));
        }
        sorted_candidates.push(cand);
    }
    sorted_candidates.sort_by(|a, b| a.seq.cmp(&b.seq).then_with(|| a.record_id.cmp(&b.record_id)));

    let mut sorted_fallbacks: Vec<&FallbackEvidence> = fallbacks.iter().collect();
    sorted_fallbacks.sort_by(|a, b| {
        a.fallback_id.cmp(&b.fallback_id)
            .then_with(|| a.target_id.cmp(&b.target_id))
            .then_with(|| a.evidence_digest.as_bytes().cmp(b.evidence_digest.as_bytes()))
    });
    let mut sorted_decisions: Vec<&OwnerDecisionEvidence> = owner_decisions.iter().collect();
    sorted_decisions.sort_by(|a, b| {
        a.open_id.cmp(&b.open_id)
            .then_with(|| a.decided_at_unix_secs.cmp(&b.decided_at_unix_secs))
            .then_with(|| a.odr_id.cmp(&b.odr_id))
    });

    let mut requested_known: BTreeSet<StageKey> = BTreeSet::new();
    let mut missing_requested: BTreeSet<StageKey> = BTreeSet::new();
    for raw_key in &cut.required_stages {
        let canon = StageKey::new(catalogue.canonical_gate_id(&raw_key.gate_id), raw_key.stage.trim());
        if catalogue.stages.contains_key(&canon) { requested_known.insert(canon); }
        else { missing_requested.insert(canon); }
    }

    let mut normalized_requested_scopes: BTreeMap<StageKey, String> = BTreeMap::new();
    for (k, v) in &cut.requested_scopes {
        let canon = StageKey::new(catalogue.canonical_gate_id(&k.gate_id), k.stage.trim());
        normalized_requested_scopes.insert(canon, v.clone());
    }

    let mut needed: BTreeSet<StageKey> = requested_known.clone();
    let mut worklist: Vec<StageKey> = requested_known.iter().cloned().collect();
    while let Some(k) = worklist.pop() {
        if let Some(spec) = catalogue.stages.get(&k) {
            for p in &spec.prerequisites {
                if needed.insert(p.clone()) { worklist.push(p.clone()); }
            }
        }
    }

    let mut evaluated_all: BTreeMap<StageKey, StageEvaluation> = BTreeMap::new();
    for key in &catalogue.topo_order {
        if !needed.contains(key) { continue; }
        let eval = evaluate_one_stage(
            catalogue, &catalogue.stages[key], cut, &normalized_requested_scopes,
            &sorted_candidates, &sorted_fallbacks, &sorted_decisions, &evaluated_all,
        );
        evaluated_all.insert(key.clone(), eval);
    }

    let mut stages: BTreeMap<StageKey, StageEvaluation> = BTreeMap::new();
    let mut per_class_counts: BTreeMap<String, ClassCounts> = BTreeMap::new();
    for key in &requested_known {
        let eval = evaluated_all.remove(key).expect("evaluated stage present");
        let entry = per_class_counts.entry(catalogue.stages[key].acceptance.class_token().to_owned()).or_default();
        entry.total += 1;
        if eval.satisfied { entry.satisfied += 1; } else { entry.unsatisfied += 1; }
        stages.insert(key.clone(), eval);
    }
    for miss_key in missing_requested {
        let entry = per_class_counts.entry("missing".into()).or_default();
        entry.total += 1;
        entry.unsatisfied += 1;
        stages.insert(
            miss_key.clone(),
            StageEvaluation::unsatisfied(
                miss_key.gate_id, miss_key.stage, "unregistered".into(),
                MissingReason::MissingStage, Vec::new(),
            ),
        );
    }

    let all_satisfied = !stages.is_empty() && stages.values().all(|s| s.satisfied);
    let report_digest = hash_report(catalogue, cut, &normalized_requested_scopes, &stages, all_satisfied);
    Ok(GateEvaluationReport {
        catalogue_revision: catalogue.revision.clone(),
        registry_digest: catalogue.registry_digest,
        cut_anchor_id: cut.anchor_id.clone(),
        cut_anchor_digest: cut.anchor_digest,
        commit: cut.commit.clone(),
        build_profile: cut.build_profile.clone(),
        subject: cut.subject.clone(),
        stages,
        per_class_counts,
        all_satisfied,
        report_digest,
    })
}

enum OwnerState<'a> {
    Unresolved,
    Expired(&'a OwnerDecisionEvidence),
    Approved(&'a OwnerDecisionEvidence),
}

/// Resolve the single governing (latest non-superseded) owner decision as of `cut_unix_secs`.
fn resolve_owner_state<'a>(
    open_id: &str,
    cut_unix_secs: i64,
    decisions: &[&'a OwnerDecisionEvidence],
) -> OwnerState<'a> {
    let mut latest: Option<&'a OwnerDecisionEvidence> = None;
    for d in decisions {
        if d.open_id != open_id
            || d.decided_at_unix_secs > cut_unix_secs
            || d.superseded
            || d.approved_scope.trim().is_empty()
            || is_zero_digest(d.decision_digest)
        {
            continue;
        }
        latest = Some(d);
    }
    match latest {
        None => OwnerState::Unresolved,
        Some(d) if d.expires_at_unix_secs.is_some_and(|exp| exp < cut_unix_secs) => OwnerState::Expired(d),
        Some(d) => OwnerState::Approved(d),
    }
}

fn find_verified_fallback<'a>(
    fallbacks: &[&'a FallbackEvidence],
    fallback_id: &str, target_id: &str, subject: &str, scope: &str, cut: &CandidateCut,
) -> Option<&'a FallbackEvidence> {
    fallbacks.iter().copied().find(|fb| {
        fb.shipped_verified && fb.fallback_id == fallback_id && fb.target_id == target_id
            && fb.subject == subject && fb.scope == scope
            && fb.commit == cut.commit && fb.build_profile == cut.build_profile
            && !is_zero_digest(fb.evidence_digest)
    })
}

fn push_ex(exclusions: &mut Vec<ExcludedWitness>, record_id: &str, reason: ExclusionReason) {
    exclusions.push(ExcludedWitness { record_id: record_id.to_owned(), reason });
}

fn check_fallback_prerequisites(
    catalogue: &GateCatalogue,
    spec: &GateStageSpec,
    fb: &FallbackEvidence,
    evaluated_prereqs: &BTreeMap<StageKey, StageEvaluation>,
) -> Option<MissingReason> {
    let norm: BTreeMap<StageKey, Digest> = fb
        .prerequisite_witnesses
        .iter()
        .map(|(k, d)| (StageKey::new(catalogue.canonical_gate_id(&k.gate_id), k.stage.trim()), *d))
        .collect();
    for prereq in &spec.prerequisites {
        let Some(peval) = evaluated_prereqs.get(prereq) else {
            return Some(MissingReason::StalePrerequisite { prereq: prereq.display_key(), detail: "prerequisite evaluation unavailable".into() });
        };
        if !peval.satisfied {
            let tok = peval.missing_reason.as_ref().map_or_else(|| "unsatisfied".into(), MissingReason::code_token);
            return Some(MissingReason::StalePrerequisite { prereq: prereq.display_key(), detail: format!("prerequisite unsatisfied ({tok})") });
        }
        let Some(expected) = peval.primary_witness_digest() else {
            return Some(MissingReason::StalePrerequisite { prereq: prereq.display_key(), detail: "prerequisite has no witness digest".into() });
        };
        match norm.get(prereq) {
            Some(&pinned) if pinned == expected => {}
            Some(_) => return Some(MissingReason::StalePrerequisite { prereq: prereq.display_key(), detail: "fallback prerequisite witness digest changed".into() }),
            None => return Some(MissingReason::StalePrerequisite { prereq: prereq.display_key(), detail: "fallback missing pinned prerequisite witness".into() }),
        }
    }
    None
}

#[allow(clippy::too_many_arguments)]
fn evaluate_one_stage(
    catalogue: &GateCatalogue,
    spec: &GateStageSpec,
    cut: &CandidateCut,
    requested_scopes: &BTreeMap<StageKey, String>,
    sorted_candidates: &[&WitnessCandidate],
    sorted_fallbacks: &[&FallbackEvidence],
    sorted_decisions: &[&OwnerDecisionEvidence],
    evaluated_prereqs: &BTreeMap<StageKey, StageEvaluation>,
) -> StageEvaluation {
    let requirement = spec.acceptance.requirement_token();
    let mut exclusions: Vec<ExcludedWitness> = Vec::new();
    let stage_key = StageKey::new(&spec.gate_id, &spec.stage);

    if cut.subject != "*" && cut.subject != spec.required_subject {
        return StageEvaluation::unsatisfied(
            spec.gate_id.clone(), spec.stage.clone(), requirement, MissingReason::UnrelatedSubject, exclusions,
        );
    }

    let stage_candidates: Vec<&WitnessCandidate> = sorted_candidates
        .iter().copied()
        .filter(|w| catalogue.canonical_gate_id(&w.gate_id) == spec.gate_id && w.stage.trim() == spec.stage)
        .collect();

    // Resolve `cond:<OPEN-id>` scope cleanly per §51.10 lines 18999-19002:
    // - Base scope (`target_scope == spec.required_scope`): default fallback governs unless an active
    //   unexpired owner decision covers the full base scope; narrower/expired/denied approvals NEVER
    //   switch or block a verified base-scope fallback, and prerequisites ALWAYS run before satisfaction.
    // - Explicitly requested approved scope (`target_scope != spec.required_scope`): requires an active
    //   unexpired owner decision matching `target_scope` plus an eligible PASS bound to that decision.
    let target_scope = requested_scopes
        .get(&stage_key)
        .map_or(spec.required_scope.as_str(), String::as_str);

    let (active_scope, active_owner): (&str, Option<&OwnerDecisionEvidence>) = match &spec.acceptance {
        AcceptanceClass::Cond { open_id, default_fallback_id } => {
            let owner_state = resolve_owner_state(open_id, cut.cut_unix_secs, sorted_decisions);
            if target_scope == spec.required_scope {
                match owner_state {
                    OwnerState::Approved(dec) if dec.approved_scope == spec.required_scope => {
                        (dec.approved_scope.as_str(), Some(dec))
                    }
                    other_state => {
                        // Base scope governed by D-12 default (unresolved, expired, or narrower approval).
                        if let OwnerState::Expired(exp_dec) = other_state {
                            for w in &stage_candidates {
                                if w.seq > cut.cut_seq || w.witness_anchor_seq > cut.cut_seq {
                                    push_ex(&mut exclusions, &w.record_id, ExclusionReason::OutsideCut);
                                } else if w.owner_decision_id.as_deref() == Some(exp_dec.odr_id.as_str()) {
                                    push_ex(&mut exclusions, &w.record_id, ExclusionReason::StaleClosure {
                                        open_id: open_id.clone(), odr_id: exp_dec.odr_id.clone(),
                                    });
                                }
                            }
                        }
                        // Check prerequisites BEFORE allowing fallback satisfaction (§51.10).
                        for prereq in &spec.prerequisites {
                            let bad = match evaluated_prereqs.get(prereq) {
                                None => Some("prerequisite evaluation unavailable".to_owned()),
                                Some(pe) if !pe.satisfied => Some(format!(
                                    "prerequisite unsatisfied ({})",
                                    pe.missing_reason.as_ref().map_or_else(|| "unsatisfied".into(), MissingReason::code_token)
                                )),
                                Some(pe) if pe.primary_witness_digest().is_none() => Some("prerequisite has no witness digest".to_owned()),
                                _ => None,
                            };
                            if let Some(detail) = bad {
                                return StageEvaluation::unsatisfied(
                                    spec.gate_id.clone(), spec.stage.clone(), requirement,
                                    MissingReason::StalePrerequisite { prereq: prereq.display_key(), detail },
                                    exclusions,
                                );
                            }
                        }
                        if let Some(fb) = find_verified_fallback(
                            sorted_fallbacks, default_fallback_id, open_id, &spec.required_subject, &spec.required_scope, cut,
                        ) {
                            if let Some(stale) = check_fallback_prerequisites(catalogue, spec, fb, evaluated_prereqs) {
                                return StageEvaluation::unsatisfied(
                                    spec.gate_id.clone(), spec.stage.clone(), requirement, stale, exclusions,
                                );
                            }
                            return StageEvaluation::satisfied_fallback(
                                spec, requirement,
                                SelectedBranch::OwnerDefaultFallback {
                                    open_id: open_id.clone(), fallback_id: fb.fallback_id.clone(), fallback_digest: fb.evidence_digest,
                                },
                                fb.evidence_digest, exclusions,
                            );
                        }
                        let reason = match other_state {
                            OwnerState::Expired(exp_dec) => MissingReason::StaleClosure {
                                open_id: open_id.clone(), odr_id: exp_dec.odr_id.clone(),
                            },
                            _ => MissingReason::FallbackEvidenceMissing { fallback_id: default_fallback_id.clone() },
                        };
                        return StageEvaluation::unsatisfied(
                            spec.gate_id.clone(), spec.stage.clone(), requirement, reason, exclusions,
                        );
                    }
                }
            } else {
                // Cut explicitly requested a non-base approved scope: requires active matching owner approval.
                match owner_state {
                    OwnerState::Approved(dec) if dec.approved_scope == target_scope => {
                        (dec.approved_scope.as_str(), Some(dec))
                    }
                    OwnerState::Expired(exp_dec) => {
                        for w in &stage_candidates {
                            if w.seq > cut.cut_seq || w.witness_anchor_seq > cut.cut_seq {
                                push_ex(&mut exclusions, &w.record_id, ExclusionReason::OutsideCut);
                            } else if w.owner_decision_id.as_deref() == Some(exp_dec.odr_id.as_str())
                                || w.scope == exp_dec.approved_scope
                            {
                                push_ex(&mut exclusions, &w.record_id, ExclusionReason::StaleClosure {
                                    open_id: open_id.clone(), odr_id: exp_dec.odr_id.clone(),
                                });
                            }
                        }
                        return StageEvaluation::unsatisfied(
                            spec.gate_id.clone(), spec.stage.clone(), requirement,
                            MissingReason::StaleClosure { open_id: open_id.clone(), odr_id: exp_dec.odr_id.clone() },
                            exclusions,
                        );
                    }
                    OwnerState::Approved(dec) => {
                        return StageEvaluation::unsatisfied(
                            spec.gate_id.clone(), spec.stage.clone(), requirement,
                            MissingReason::StaleClosure { open_id: open_id.clone(), odr_id: dec.odr_id.clone() },
                            exclusions,
                        );
                    }
                    OwnerState::Unresolved => {
                        return StageEvaluation::unsatisfied(
                            spec.gate_id.clone(), spec.stage.clone(), requirement,
                            MissingReason::StaleClosure { open_id: open_id.clone(), odr_id: "unresolved".into() },
                            exclusions,
                        );
                    }
                }
            }
        }
        _ => (spec.required_scope.as_str(), None),
    };

    // Pass 1: Filter candidates through ALL §51.10 eligibility invariants BEFORE any supersession.
    // Ineligible records (wrong claim kind, invalid log, wrong scope/subject, bad anchor, outside cut)
    // are recorded in `exclusions` and NEVER supersede good evidence in `eligible_lineage`.
    struct EligibleEntry<'a> {
        w: &'a WitnessCandidate,
        log_digest: Digest,
        trace_digest: Digest,
    }
    // A matrix is only meaningful for a candidate belonging to that very
    // matrix. Other gates retain the normal exact build-profile check.
    let admission = spec.admission_profile();
    let member = admission.is_some() && spec.stage.split_once("/profile:").is_some_and(|(milestone, _)| {
        let stage = format!("{milestone}/profile:{}", cut.build_profile);
        catalogue.show_stage(&spec.gate_id, &stage).and_then(GateStageSpec::admission_profile)
            == Some(cut.build_profile.as_str())
    });
    let mut eligible_lineage: Vec<EligibleEntry<'_>> = Vec::new();
    for w in &stage_candidates {
        if w.seq > cut.cut_seq || w.witness_anchor_seq > cut.cut_seq {
            push_ex(&mut exclusions, &w.record_id, ExclusionReason::OutsideCut);
            continue;
        }
        if cut.target_record_id.as_deref() == Some(w.record_id.as_str())
            || w.prerequisite_witnesses.keys().any(|pk| {
                catalogue.canonical_gate_id(&pk.gate_id) == spec.gate_id && pk.stage.trim() == spec.stage
            })
        {
            push_ex(&mut exclusions, &w.record_id, ExclusionReason::SelfWitness);
            continue;
        }
        if let Some(ref pre) = w.pre_exclusion {
            push_ex(&mut exclusions, &w.record_id, ExclusionReason::UpstreamExcluded(pre.clone()));
            continue;
        }
        if w.registry_digest != cut.registry_digest {
            push_ex(&mut exclusions, &w.record_id, ExclusionReason::RegistryDigestMismatch);
            continue;
        }
        if let Some(profile) = admission {
            if !member || w.build_profile != profile || w.scope != spec.required_scope
                || w.subject != spec.required_subject
            {
                push_ex(&mut exclusions, &w.record_id, ExclusionReason::SubjectSelectorMismatch);
                continue;
            }
        } else if w.build_profile != cut.build_profile {
            push_ex(&mut exclusions, &w.record_id, ExclusionReason::BuildProfileMismatch);
            continue;
        }
        if w.anchor_id.trim().is_empty()
            || is_zero_digest(w.anchor_digest)
            || (w.anchor_id == cut.anchor_id && w.anchor_digest != cut.anchor_digest)
        {
            push_ex(&mut exclusions, &w.record_id, ExclusionReason::AnchorMismatch);
            continue;
        }
        if spec.forbidden_scopes.contains(&w.scope) {
            push_ex(&mut exclusions, &w.record_id, ExclusionReason::ForbiddenScope(w.scope.clone()));
            continue;
        }
        if w.subject != spec.required_subject {
            push_ex(&mut exclusions, &w.record_id, ExclusionReason::IncompatibleSubject);
            continue;
        }
        if w.scope != active_scope {
            push_ex(&mut exclusions, &w.record_id, ExclusionReason::IncompatibleScope);
            continue;
        }
        if w.commit != cut.commit
            && !(spec.allow_earlier_commit_equivalence
                && w.equivalence_proof.as_ref().is_some_and(|eq| {
                    eq.for_commit == cut.commit && eq.covered_scope == active_scope && !is_zero_digest(eq.proof_digest)
                }))
        {
            push_ex(&mut exclusions, &w.record_id, ExclusionReason::EarlierCommitWithoutEquivalence);
            continue;
        }
        if w.claim_kind != spec.claim_kind {
            push_ex(&mut exclusions, &w.record_id, ExclusionReason::ClaimKindMismatch);
            continue;
        }
        if is_zero_digest(w.witness_digest) {
            push_ex(&mut exclusions, &w.record_id, ExclusionReason::ZeroDigest);
            continue;
        }
        let (log_digest, trace_digest) = match &w.log_state {
            LogValidationState::Valid { log_digest, trace_digest }
                if !is_zero_digest(*log_digest) && !is_zero_digest(*trace_digest) => (*log_digest, *trace_digest),
            LogValidationState::Valid { .. } => { push_ex(&mut exclusions, &w.record_id, ExclusionReason::ZeroDigest); continue; }
            LogValidationState::Invalid { violation_id, .. } => { push_ex(&mut exclusions, &w.record_id, ExclusionReason::LogInvalid(violation_id.clone())); continue; }
            LogValidationState::Missing => { push_ex(&mut exclusions, &w.record_id, ExclusionReason::LogMissing); continue; }
        };
        eligible_lineage.push(EligibleEntry { w, log_digest, trace_digest });
    }

    // Pass 2: Build invalidation/withdrawal maps ONLY from eligible records; targeted invalidations
    // record `(inv.seq, by_id, is_withdrawal)` and ONLY apply to strictly older records (`inv_seq > w.seq`).
    let mut explicitly_invalidated: BTreeMap<&str, (u64, &str, bool)> = BTreeMap::new();
    let mut scope_invalidation_after_seq: Option<(u64, &str, bool)> = None;
    for entry in &eligible_lineage {
        let w = entry.w;
        match &w.outcome {
            WitnessOutcome::Invalidated { target_record_id: Some(tid), .. } => {
                explicitly_invalidated.insert(tid, (w.seq, &w.record_id, false));
            }
            WitnessOutcome::Withdrawn { target_record_id: Some(tid), .. } => {
                explicitly_invalidated.insert(tid, (w.seq, &w.record_id, true));
            }
            WitnessOutcome::Invalidated { target_record_id: None, .. } => {
                scope_invalidation_after_seq = Some((w.seq, &w.record_id, false));
            }
            WitnessOutcome::Withdrawn { target_record_id: None, .. } => {
                scope_invalidation_after_seq = Some((w.seq, &w.record_id, true));
            }
            _ => {}
        }
    }

    let mut selected: Option<(&WitnessCandidate, SelectedBranch, Vec<Digest>)> = None;
    let mut override_missing: Option<MissingReason> = None;

    for (idx, entry) in eligible_lineage.iter().enumerate().rev() {
        let w = entry.w;
        match &w.outcome {
            WitnessOutcome::Invalidated { target_record_id: None, reason } => {
                for earlier in &eligible_lineage[..idx] {
                    push_ex(&mut exclusions, &earlier.w.record_id, ExclusionReason::SupersededByInvalidation { by_record_id: w.record_id.clone() });
                }
                override_missing = Some(MissingReason::SupersededByInvalidation { by_record_id: w.record_id.clone(), reason: reason.clone() });
                break;
            }
            WitnessOutcome::Withdrawn { target_record_id: None, reason } => {
                for earlier in &eligible_lineage[..idx] {
                    push_ex(&mut exclusions, &earlier.w.record_id, ExclusionReason::SupersededByWithdrawal { by_record_id: w.record_id.clone() });
                }
                override_missing = Some(MissingReason::SupersededByWithdrawal { by_record_id: w.record_id.clone(), reason: reason.clone() });
                break;
            }
            WitnessOutcome::Invalidated { target_record_id: Some(_), .. }
            | WitnessOutcome::Withdrawn { target_record_id: Some(_), .. } => continue,
            _ => {}
        }

        if let Some((inv_seq, by_id, is_w)) = scope_invalidation_after_seq && w.seq < inv_seq {
            push_ex(&mut exclusions, &w.record_id, if is_w {
                ExclusionReason::SupersededByWithdrawal { by_record_id: by_id.to_owned() }
            } else {
                ExclusionReason::SupersededByInvalidation { by_record_id: by_id.to_owned() }
            });
            continue;
        }
        if let Some(&(inv_seq, by_id, is_w)) = explicitly_invalidated.get(w.record_id.as_str())
            && inv_seq > w.seq
        {
            push_ex(&mut exclusions, &w.record_id, if is_w {
                ExclusionReason::SupersededByWithdrawal { by_record_id: by_id.to_owned() }
            } else {
                ExclusionReason::SupersededByInvalidation { by_record_id: by_id.to_owned() }
            });
            continue;
        }
        if let WitnessOutcome::Fail { reason } = &w.outcome && !matches!(spec.acceptance, AcceptanceClass::Record) {
            for earlier in &eligible_lineage[..idx] {
                push_ex(&mut exclusions, &earlier.w.record_id, ExclusionReason::SupersededByFailure { by_record_id: w.record_id.clone() });
            }
            override_missing = Some(MissingReason::SupersededByFailure { by_record_id: w.record_id.clone(), reason: reason.clone() });
            break;
        }
        if let WitnessOutcome::NotRun { reason } = &w.outcome
            && !matches!(spec.acceptance, AcceptanceClass::Record)
        {
            if !spec.not_run_preserves_prior_pass {
                if idx > 0 {
                    for earlier in &eligible_lineage[..idx] {
                        push_ex(&mut exclusions, &earlier.w.record_id, ExclusionReason::SupersededByNotRun { by_record_id: w.record_id.clone() });
                    }
                    override_missing = Some(MissingReason::SupersededByNotRun { by_record_id: w.record_id.clone(), reason: reason.clone() });
                } else {
                    push_ex(&mut exclusions, &w.record_id, ExclusionReason::OutcomeNotPermitted);
                }
                break;
            }
            push_ex(&mut exclusions, &w.record_id, ExclusionReason::OutcomeNotPermitted);
            continue;
        }

        let prereq_equiv_digests = match check_prerequisites(catalogue, spec, w, active_scope, evaluated_prereqs) {
            Ok(digs) => digs,
            Err(bad_prereq) => {
                push_ex(&mut exclusions, &w.record_id, bad_prereq);
                continue;
            }
        };
        if let Some(dec) = active_owner && w.owner_decision_id.as_deref() != Some(dec.odr_id.as_str()) {
            push_ex(&mut exclusions, &w.record_id, ExclusionReason::StaleClosure {
                open_id: dec.open_id.clone(),
                odr_id: w.owner_decision_id.clone().unwrap_or_else(|| "unbound".into()),
            });
            continue;
        }

        let mut digests = vec![w.witness_digest, entry.log_digest, entry.trace_digest];
        digests.extend(prereq_equiv_digests);
        if let Some(ref eq) = w.equivalence_proof && w.commit != cut.commit {
            digests.push(eq.proof_digest);
        }

        match &spec.acceptance {
            AcceptanceClass::Pass => match &w.outcome {
                WitnessOutcome::Pass => { selected = Some((w, SelectedBranch::Pass, digests)); break; }
                _ => push_ex(&mut exclusions, &w.record_id, ExclusionReason::OutcomeNotPermitted),
            },
            AcceptanceClass::Record => {
                if w.measured_denominators == 0 {
                    push_ex(&mut exclusions, &w.record_id, ExclusionReason::MissingMeasuredDenominators);
                    if matches!(w.outcome, WitnessOutcome::Fail { .. }) { break; }
                    continue;
                }
                let kind_opt = match &w.outcome {
                    WitnessOutcome::Pass => Some(OutcomeKind::Pass),
                    WitnessOutcome::Fail { .. } => Some(OutcomeKind::Fail),
                    WitnessOutcome::NotRun { reason } => {
                        let r = reason.trim();
                        if r.is_empty() {
                            push_ex(&mut exclusions, &w.record_id, ExclusionReason::MissingNotRunReason);
                            continue;
                        }
                        if !spec.permitted_not_run_reasons.contains(r) {
                            push_ex(&mut exclusions, &w.record_id, ExclusionReason::UnregisteredNotRunReason(r.to_owned()));
                            continue;
                        }
                        Some(OutcomeKind::NotRun)
                    }
                    _ => None,
                };
                match kind_opt {
                    Some(k) if spec.permitted_outcomes.contains(&k) => {
                        selected = Some((w, SelectedBranch::RecordedOutcome { outcome: k, measured_denominators: w.measured_denominators }, digests));
                        break;
                    }
                    _ => {
                        push_ex(&mut exclusions, &w.record_id, ExclusionReason::OutcomeNotPermitted);
                        if matches!(w.outcome, WitnessOutcome::Fail { .. }) { break; }
                    }
                }
            }
            AcceptanceClass::Kill { trigger_id, required_fallback_id } => match &w.outcome {
                WitnessOutcome::Pass if spec.permitted_outcomes.contains(&OutcomeKind::Pass) => {
                    selected = Some((w, SelectedBranch::Pass, digests));
                    break;
                }
                WitnessOutcome::KillTriggered { trigger_id: obs }
                    if obs == trigger_id && spec.permitted_outcomes.contains(&OutcomeKind::KillTriggered) =>
                {
                    if let Some(fb) = find_verified_fallback(
                        sorted_fallbacks, required_fallback_id, &spec.gate_id, &spec.required_subject, active_scope, cut,
                    ) {
                        if let Some(stale) = check_fallback_prerequisites(catalogue, spec, fb, evaluated_prereqs) {
                            override_missing = Some(stale);
                        } else {
                            digests.push(fb.evidence_digest);
                            selected = Some((w, SelectedBranch::KillFallback {
                                trigger_id: trigger_id.clone(), fallback_id: fb.fallback_id.clone(), fallback_digest: fb.evidence_digest,
                            }, digests));
                        }
                    } else {
                        override_missing = Some(MissingReason::FallbackEvidenceMissing { fallback_id: required_fallback_id.clone() });
                    }
                    break;
                }
                _ => push_ex(&mut exclusions, &w.record_id, ExclusionReason::OutcomeNotPermitted),
            },
            AcceptanceClass::Cond { open_id, .. } => {
                let dec = active_owner.expect("approved owner decision active here");
                match &w.outcome {
                    WitnessOutcome::Pass if spec.permitted_outcomes.contains(&OutcomeKind::Pass) => {
                        digests.push(dec.decision_digest);
                        selected = Some((w, SelectedBranch::OwnerApprovedPass {
                            open_id: open_id.clone(), odr_id: dec.odr_id.clone(),
                            approved_scope: dec.approved_scope.clone(), decision_digest: dec.decision_digest,
                        }, digests));
                        break;
                    }
                    _ => push_ex(&mut exclusions, &w.record_id, ExclusionReason::OutcomeNotPermitted),
                }
            }
        }
    }

    if let Some((winner, branch, witness_digests)) = selected {
        exclusions.sort_by(|a, b| a.record_id.cmp(&b.record_id).then_with(|| a.reason.cmp(&b.reason)));
        StageEvaluation {
            gate_id: spec.gate_id.clone(), stage: spec.stage.clone(), requirement, satisfied: true,
            branch: Some(branch), selected_record_id: Some(winner.record_id.clone()),
            selected_recorded_at_unix_secs: Some(winner.recorded_at_unix_secs),
            witness_digests, missing_reason: None, exclusions,
        }
    } else {
        let missing_reason = override_missing.unwrap_or_else(|| {
            if admission.is_some() && stage_candidates.is_empty() {
                MissingReason::MissingProfile
            } else {
                derive_missing_reason(&exclusions)
            }
        });
        StageEvaluation::unsatisfied(spec.gate_id.clone(), spec.stage.clone(), requirement, missing_reason, exclusions)
    }
}

fn check_prerequisites(
    catalogue: &GateCatalogue,
    spec: &GateStageSpec,
    w: &WitnessCandidate,
    active_scope: &str,
    evaluated_prereqs: &BTreeMap<StageKey, StageEvaluation>,
) -> Result<Vec<Digest>, ExclusionReason> {
    let normalized_map: BTreeMap<StageKey, Digest> = w
        .prerequisite_witnesses
        .iter()
        .map(|(k, d)| (StageKey::new(catalogue.canonical_gate_id(&k.gate_id), k.stage.trim()), *d))
        .collect();
    let normalized_equiv: BTreeMap<StageKey, &PrereqEquivalence> = w
        .prerequisite_equivalences
        .iter()
        .map(|(k, eq)| (StageKey::new(catalogue.canonical_gate_id(&k.gate_id), k.stage.trim()), eq))
        .collect();
    let mut extra_digests = Vec::new();
    for prereq in &spec.prerequisites {
        let Some(peval) = evaluated_prereqs.get(prereq) else {
            return Err(ExclusionReason::StalePrerequisite { prereq: prereq.display_key(), detail: "prerequisite evaluation unavailable".into() });
        };
        if !peval.satisfied {
            let tok = peval.missing_reason.as_ref().map_or_else(|| "unsatisfied".into(), MissingReason::code_token);
            return Err(ExclusionReason::StalePrerequisite { prereq: prereq.display_key(), detail: format!("prerequisite unsatisfied ({tok})") });
        }
        let Some(expected_digest) = peval.primary_witness_digest() else {
            return Err(ExclusionReason::StalePrerequisite { prereq: prereq.display_key(), detail: "prerequisite has no witness digest".into() });
        };
        match normalized_map.get(prereq) {
            Some(&pinned) if pinned == expected_digest => {}
            Some(&pinned) => {
                if let Some(eq) = normalized_equiv.get(prereq)
                    && eq.prior_witness_digest == pinned
                    && eq.successor_witness_digest == expected_digest
                    && eq.consuming_scope == active_scope
                    && !is_zero_digest(eq.proof_digest)
                {
                    extra_digests.push(eq.proof_digest);
                } else {
                    return Err(ExclusionReason::StalePrerequisite { prereq: prereq.display_key(), detail: "prerequisite witness digest changed without consuming-scope equivalence".into() });
                }
            }
            None => return Err(ExclusionReason::StalePrerequisite { prereq: prereq.display_key(), detail: "prerequisite witness not pinned on dependent record".into() }),
        }
    }
    Ok(extra_digests)
}

fn derive_missing_reason(exclusions: &[ExcludedWitness]) -> MissingReason {
    let mut best: Option<(u8, MissingReason)> = None;
    for ex in exclusions {
        let candidate = match &ex.reason {
            ExclusionReason::LogInvalid(vid) => Some((1, MissingReason::LogInvalid { violation_id: vid.clone() })),
            ExclusionReason::SelfWitness => Some((2, MissingReason::SelfWitness)),
            ExclusionReason::ForbiddenScope(scope) => Some((3, MissingReason::ForbiddenScope { scope: scope.clone() })),
            ExclusionReason::StaleClosure { open_id, odr_id } => Some((4, MissingReason::StaleClosure { open_id: open_id.clone(), odr_id: odr_id.clone() })),
            ExclusionReason::StalePrerequisite { prereq, detail } => Some((5, MissingReason::StalePrerequisite { prereq: prereq.clone(), detail: detail.clone() })),
            ExclusionReason::SupersededByInvalidation { by_record_id } => Some((6, MissingReason::SupersededByInvalidation { by_record_id: by_record_id.clone(), reason: "explicitly invalidated".into() })),
            ExclusionReason::SupersededByWithdrawal { by_record_id } => Some((7, MissingReason::SupersededByWithdrawal { by_record_id: by_record_id.clone(), reason: "explicitly withdrawn".into() })),
            ExclusionReason::AnchorMismatch => Some((8, MissingReason::AnchorMismatch)),
            ExclusionReason::EarlierCommitWithoutEquivalence => Some((9, MissingReason::EarlierCommitWithoutEquivalence)),
            ExclusionReason::SubjectSelectorMismatch => Some((10, MissingReason::SubjectSelectorMismatch)),
            ExclusionReason::IncompatibleSubject => Some((10, MissingReason::UnrelatedSubject)),
            ExclusionReason::IncompatibleScope => Some((11, MissingReason::IncompatibleScope)),
            ExclusionReason::ClaimKindMismatch => Some((12, MissingReason::ClaimKindMismatch)),
            ExclusionReason::MissingMeasuredDenominators => Some((13, MissingReason::MissingMeasuredDenominators)),
            ExclusionReason::MissingNotRunReason => Some((14, MissingReason::MissingNotRunReason)),
            ExclusionReason::UnregisteredNotRunReason(_) => Some((15, MissingReason::UnregisteredNotRunReason)),
            ExclusionReason::OutcomeNotPermitted => Some((16, MissingReason::OutcomeNotPermitted)),
            ExclusionReason::LogMissing => Some((17, MissingReason::LogMissing)),
            _ => None,
        };
        if let Some((prio, reason)) = candidate && best.as_ref().is_none_or(|(bp, _)| prio < *bp) {
            best = Some((prio, reason));
        }
    }
    best.map_or(MissingReason::NoEligibleWitness, |(_, r)| r)
}

fn compute_topo_order(stages: &BTreeMap<StageKey, GateStageSpec>) -> Result<Vec<StageKey>, RegistryError> {
    let mut in_deg: BTreeMap<StageKey, usize> = BTreeMap::new();
    let mut dependents: BTreeMap<StageKey, Vec<StageKey>> = BTreeMap::new();
    for (key, spec) in stages {
        in_deg.insert(key.clone(), spec.prerequisites.len());
        for p in &spec.prerequisites { dependents.entry(p.clone()).or_default().push(key.clone()); }
    }
    let mut ready: BTreeSet<StageKey> = in_deg.iter().filter_map(|(k, &deg)| (deg == 0).then_some(k.clone())).collect();
    let mut order = Vec::with_capacity(stages.len());
    while let Some(next) = ready.pop_first() {
        order.push(next.clone());
        if let Some(deps) = dependents.get(&next) {
            for dep in deps {
                if let Some(d) = in_deg.get_mut(dep) {
                    *d -= 1;
                    if *d == 0 { ready.insert(dep.clone()); }
                }
            }
        }
    }
    if order.len() != stages.len() {
        return Err(eval_err("<catalogue>", "prerequisites", ErrorKind::InvalidValue, "prerequisite cycle detected in gate catalogue"));
    }
    Ok(order)
}

fn lp(h: &mut Hasher, s: &str) {
    h.update(&(s.len() as u32).to_le_bytes());
    h.update(s.as_bytes());
}

fn hash_catalogue(revision: &str, registry_digest: Digest, stages: &BTreeMap<StageKey, GateStageSpec>) -> Digest {
    let mut h = Hasher::new();
    h.update(b"fpline.gate_catalogue.v3\0");
    lp(&mut h, revision);
    h.update(registry_digest.as_bytes());
    for (key, spec) in stages {
        lp(&mut h, &key.gate_id);
        lp(&mut h, &key.stage);
        lp(&mut h, &spec.milestone);
        lp(&mut h, &spec.acceptance.requirement_token());
        match &spec.acceptance {
            AcceptanceClass::Kill { trigger_id, required_fallback_id } => { lp(&mut h, trigger_id); lp(&mut h, required_fallback_id); }
            AcceptanceClass::Cond { default_fallback_id, .. } => { lp(&mut h, default_fallback_id); }
            _ => {}
        }
        lp(&mut h, spec.claim_kind.as_str());
        lp(&mut h, &spec.required_subject);
        lp(&mut h, &spec.required_scope);
        h.update(&[u8::from(spec.allow_earlier_commit_equivalence), u8::from(spec.not_run_preserves_prior_pass)]);
        h.update(&(spec.aliases.len() as u32).to_le_bytes());
        for a in &spec.aliases { lp(&mut h, a); }
        h.update(&(spec.permitted_outcomes.len() as u32).to_le_bytes());
        for o in &spec.permitted_outcomes { lp(&mut h, o.as_str()); }
        h.update(&(spec.permitted_not_run_reasons.len() as u32).to_le_bytes());
        for r in &spec.permitted_not_run_reasons { lp(&mut h, r); }
        h.update(&(spec.forbidden_scopes.len() as u32).to_le_bytes());
        for f in &spec.forbidden_scopes { lp(&mut h, f); }
        h.update(&(spec.prerequisites.len() as u32).to_le_bytes());
        for p in &spec.prerequisites { lp(&mut h, &p.display_key()); }
    }
    h.finalize()
}

fn hash_report(
    catalogue: &GateCatalogue,
    cut: &CandidateCut,
    normalized_requested_scopes: &BTreeMap<StageKey, String>,
    stages: &BTreeMap<StageKey, StageEvaluation>,
    all_satisfied: bool,
) -> Digest {
    let mut h = Hasher::new();
    h.update(b"fpline.gate_eval_report.v3\0");
    h.update(catalogue.digest.as_bytes());
    lp(&mut h, &cut.anchor_id);
    h.update(cut.anchor_digest.as_bytes());
    lp(&mut h, &cut.commit);
    lp(&mut h, &cut.build_profile);
    lp(&mut h, &cut.subject);
    h.update(&cut.cut_seq.to_le_bytes());
    h.update(&cut.cut_unix_secs.to_le_bytes());
    h.update(&(normalized_requested_scopes.len() as u32).to_le_bytes());
    for (k, v) in normalized_requested_scopes { lp(&mut h, &k.display_key()); lp(&mut h, v); }
    h.update(&[u8::from(all_satisfied)]);
    for (k, ev) in stages {
        lp(&mut h, &k.display_key());
        lp(&mut h, &ev.requirement);
        h.update(&[u8::from(ev.satisfied)]);
        lp(&mut h, ev.branch.as_ref().map_or("", SelectedBranch::branch_name));
        lp(&mut h, ev.selected_record_id.as_deref().unwrap_or(""));
        h.update(&[u8::from(ev.selected_recorded_at_unix_secs.is_some())]);
        h.update(&ev.selected_recorded_at_unix_secs.unwrap_or(0).to_le_bytes());
        h.update(&(ev.witness_digests.len() as u32).to_le_bytes());
        for d in &ev.witness_digests { h.update(d.as_bytes()); }
        lp(&mut h, &ev.missing_reason.as_ref().map_or_else(String::new, MissingReason::code_token));
        h.update(&(ev.exclusions.len() as u32).to_le_bytes());
        for ex in &ev.exclusions { lp(&mut h, &ex.record_id); lp(&mut h, &ex.reason.code_token()); }
    }
    h.finalize()
}

fn is_zero_digest(d: Digest) -> bool { d.as_bytes() == &[0u8; 32] }

fn eval_err(row: &str, field: &str, kind: ErrorKind, message: impl Into<String>) -> RegistryError {
    RegistryError { registry: "gates".into(), row: row.into(), field: field.into(), kind, message: message.into() }
}
