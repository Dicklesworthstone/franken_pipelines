//! Pure `GATE-RB-05` Ratebase product-release receipt evaluator (`BD-240`, `R5 C-20`, `§52.5 C-39`).
//!
//! Computes the per-release capability roster, independent `attends` (class `record`) vs
//! `publishable` predicates (`P-22`), mechanical product-closure firewall (`BDF-056/066`),
//! split `GATE-DATA-01` catalogue/linkcheck digest binding (`BDF-033`), and `OPEN-NAMING-PUBLIC`
//! / `D-02` public rendition guards without depending on Ledger, shadow-executor, FA, Stamp,
//! EBB, or frankensim. Performs zero I/O and zero `CELL-GATE` writes.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;
use std::sync::OnceLock;

use fpline_core::{Digest, hash::hash};

use crate::gate_rb01::{
    ChildOutcome, ChildWitness, CompositeDisposition, GateRb01Cut, GateRb01Error, GateRb01Stage,
    GateRb01Verdict, IneligibilityReason, ReportStageStatus, evaluate_gate_rb01,
};

/// Canonical product-release gate identifier.
pub const GATE_RB_05_ID: &str = "GATE-RB-05";

const EMBEDDED_FLAGS_TOML: &str = include_str!("../../../registries/flags.toml");

/// All ten `D-02` / `INV-SUB-27` hard-false flags loaded dynamically from
/// `registries/flags.toml` so no protected flag name appears as a literal outside `fpline-envelope`.
#[must_use]
pub fn hard_false_flags() -> &'static [String] {
    static FLAGS: OnceLock<Vec<String>> = OnceLock::new();
    FLAGS.get_or_init(|| {
        let mut names = BTreeSet::new();
        for line in EMBEDDED_FLAGS_TOML.lines() {
            let trimmed = line.trim();
            if let Some(rest) = trimmed.strip_prefix("name = \"")
                && let Some(name) = rest.strip_suffix('"')
                && !name.is_empty()
            {
                names.insert(name.to_owned());
            }
        }
        assert_eq!(names.len(), 10, "registries/flags.toml must declare exactly 10 D-02 flags");
        names.into_iter().collect()
    })
}

/// Every capability entry on a Ratebase product-release receipt (`BD-240` PR1 roster).
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum RatebaseCapability {
    OilIndexReviewReplay,
    OilCeilingAndScreen,
    OilKeystoneVolume,
    GasP520Census,
    ReaderQuestions,
    OilIndependentLineage,
    GasStaffComparableRoe,
    InternalTotalCapitalRorInterval,
    InternalRevCosScreen,
}

impl RatebaseCapability {
    pub const ALL: [Self; 9] = [
        Self::OilIndexReviewReplay,
        Self::OilCeilingAndScreen,
        Self::OilKeystoneVolume,
        Self::GasP520Census,
        Self::ReaderQuestions,
        Self::OilIndependentLineage,
        Self::GasStaffComparableRoe,
        Self::InternalTotalCapitalRorInterval,
        Self::InternalRevCosScreen,
    ];

    /// Five core M0 releasable capabilities (`oil.independent_lineage` & `gas.staff_comparable_roe`
    /// require optional/M1 witnesses; internal drafts are always `not_released` at M0).
    pub const M0_CORE_CLAIMABLE: [Self; 5] = [
        Self::OilIndexReviewReplay,
        Self::OilCeilingAndScreen,
        Self::OilKeystoneVolume,
        Self::GasP520Census,
        Self::ReaderQuestions,
    ];

    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::OilIndexReviewReplay => "oil.index_review_replay",
            Self::OilCeilingAndScreen => "oil.ceiling_and_screen",
            Self::OilKeystoneVolume => "oil.keystone_volume",
            Self::GasP520Census => "gas.p520_census",
            Self::ReaderQuestions => "reader.questions",
            Self::OilIndependentLineage => "oil.independent_lineage",
            Self::GasStaffComparableRoe => "gas.staff_comparable_roe",
            Self::InternalTotalCapitalRorInterval => "internal.total_capital_ror_interval",
            Self::InternalRevCosScreen => "internal.rev_cos_screen",
        }
    }

    #[must_use]
    pub const fn is_internal_m0_draft(self) -> bool {
        matches!(self, Self::InternalTotalCapitalRorInterval | Self::InternalRevCosScreen)
    }
}

/// Disposition of a single capability on a release cut.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum CapabilityDisposition {
    Qualified,
    Withheld(WithholdReason),
    NotReleased,
}

impl CapabilityDisposition {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Qualified => "qualified",
            Self::Withheld(_) => "withheld",
            Self::NotReleased => "not_released",
        }
    }
}

/// Exact reason a capability is withheld on the evaluated release cut.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum WithholdReason {
    CommonSetUnsatisfied,
    ClosureFirewallViolation,
    MissingRequiredWitness,
    FailedRequiredWitness,
    SiblingOrWrongCutWitness,
    M1RebuildRequiredAtM0,
}

impl WithholdReason {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::CommonSetUnsatisfied => "common_set_unsatisfied",
            Self::ClosureFirewallViolation => "closure_firewall_violation",
            Self::MissingRequiredWitness => "missing_required_witness",
            Self::FailedRequiredWitness => "failed_required_witness",
            Self::SiblingOrWrongCutWitness => "sibling_or_wrong_cut_witness",
            Self::M1RebuildRequiredAtM0 => "m1_rebuild_required_at_m0",
        }
    }
}

/// Common-set and product-release witness slots beyond `GATE-RB-01`'s 11 stages.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum ReleaseCommonStage {
    GateData01Catalogue,
    GateData01Linkcheck,
    GateSec01,
    GateWord01,
    GateQst01,
    KaRbGasRebuild,
}

impl ReleaseCommonStage {
    pub const COMMON_EXTRA: [Self; 4] = [
        Self::GateData01Catalogue,
        Self::GateData01Linkcheck,
        Self::GateSec01,
        Self::GateWord01,
    ];

    #[must_use]
    pub const fn stage_key(self) -> &'static str {
        match self {
            Self::GateData01Catalogue => "GATE-DATA-01/M0/catalogue",
            Self::GateData01Linkcheck => "GATE-DATA-01/M0/linkcheck.weekly",
            Self::GateSec01 => "GATE-SEC-01",
            Self::GateWord01 => "GATE-WORD-01",
            Self::GateQst01 => "GATE-QST-01",
            Self::KaRbGasRebuild => "KA-RB-GAS/rebuild",
        }
    }

    #[must_use]
    pub const fn gate_and_stage(self) -> (&'static str, &'static str) {
        match self {
            Self::GateData01Catalogue => ("GATE-DATA-01", "M0/catalogue"),
            Self::GateData01Linkcheck => ("GATE-DATA-01", "M0/linkcheck.weekly"),
            Self::GateSec01 => ("GATE-SEC-01", "M0"),
            Self::GateWord01 => ("GATE-WORD-01", "M0"),
            Self::GateQst01 => ("GATE-QST-01", "M0"),
            Self::KaRbGasRebuild => ("KA-RB-GAS", "rebuild"),
        }
    }

    #[must_use]
    pub fn match_witness(gate_id: &str, stage: &str) -> Option<Self> {
        let g = gate_id.trim();
        let s = stage.trim();
        for slot in [
            Self::GateData01Catalogue,
            Self::GateData01Linkcheck,
            Self::GateSec01,
            Self::GateWord01,
            Self::GateQst01,
            Self::KaRbGasRebuild,
        ] {
            let (cg, cs) = slot.gate_and_stage();
            if g == cg && (s == cs || s == slot.stage_key()) {
                return Some(slot);
            }
        }
        None
    }
}

/// Candidate witness supplied to `evaluate_gate_rb05`.
/// Extends `ChildWitness` with optional `catalogue_plan_digest` for BDF-033 split-source binding.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReleaseWitness {
    pub witness: ChildWitness,
    /// Shared catalogue/plan digest required to match between `GATE-DATA-01/M0/catalogue`
    /// and `GATE-DATA-01/M0/linkcheck.weekly` (`BDF-033`).
    pub catalogue_plan_digest: Option<Digest>,
}

/// Node in a dependency graph checked by the mechanical product-closure firewall (`BDF-056/066`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ClosureNode {
    pub external_ref: String,
    pub labels: Vec<String>,
    pub depends_on: Vec<String>,
}

/// Result of verifying `BD-240`'s transitive dependency closure against forbidden paths.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ClosureCheckResult {
    pub root: String,
    pub closure_count_excluding_root: usize,
    pub passed: bool,
    pub forbidden_nodes: Vec<String>,
    // Only a complete graph traversal can mint this binding. A caller can
    // report failure or missing evidence without presenting a positive proof.
    verified: Option<(usize, Digest)>,
}

impl ClosureCheckResult {
    #[must_use]
    pub fn unverified(forbidden_nodes: Vec<String>) -> Self {
        Self {
            root: "BD-240".into(),
            closure_count_excluding_root: 0,
            passed: false,
            forbidden_nodes,
            verified: None,
        }
    }

    #[must_use]
    pub fn graph_digest(&self) -> Option<Digest> {
        self.verified.map(|(_, digest)| digest)
    }

    fn permits_product_release(&self) -> bool {
        self.root == "BD-240" && self.passed && self.closure_count_excluding_root > 0
            && self.forbidden_nodes.is_empty()
            && self.verified.is_some_and(|(count, _)| count == self.closure_count_excluding_root)
    }
}

// Canonicalize just the reachable graph. Status, comments, row order and
// unrelated projects must not invalidate a release. Kahn's algorithm detects
// cycles (including a back edge to the root) without recursion on input depth.
fn graph_digest(
    root: &str,
    visited: &BTreeSet<String>,
    graph: &BTreeMap<String, ClosureNode>,
) -> Option<Digest> {
    let mut bytes = b"fpline.ratebase.product-closure/1\0".to_vec();
    let mut incoming = BTreeMap::<&str, usize>::new();
    for key in std::iter::once(root).chain(visited.iter().map(String::as_str)) {
        let node = graph.get(key)?;
        incoming.entry(key).or_default();
        push_str(&mut bytes, key);
        let labels: BTreeSet<_> = node.labels.iter().map(|s| s.trim().to_ascii_lowercase()).collect();
        bytes.extend_from_slice(&(labels.len() as u64).to_le_bytes());
        for label in labels {
            push_str(&mut bytes, &label);
        }
        let mut edges: Vec<_> = node.depends_on.iter().map(String::as_str).collect();
        edges.sort_unstable();
        bytes.extend_from_slice(&(edges.len() as u64).to_le_bytes());
        for edge in edges {
            push_str(&mut bytes, edge);
            *incoming.entry(edge).or_default() += 1;
        }
    }
    let mut ready: Vec<_> = incoming.iter().filter_map(|(&k, &n)| (n == 0).then_some(k)).collect();
    let mut processed = 0;
    while let Some(key) = ready.pop() {
        processed += 1;
        for edge in &graph.get(key)?.depends_on {
            let count = incoming.get_mut(edge.as_str())?;
            *count -= 1;
            if *count == 0 {
                ready.push(edge.as_str());
            }
        }
    }
    (processed == incoming.len()).then(|| hash(&bytes))
}

/// Mechanically verify that `root` (`BD-240`) has zero direct or transitive dependencies on
/// `BD-090` (shadow executor), `BD-091` (Stamp / WP-17), `BD-142`, `BD-056`, WP-17/18/19/20,
/// EBB WP-06, or `frankensim` (`BD-240` AC #5, PR2 B04).
#[must_use]
pub fn check_product_closure(
    root: &str,
    graph: &BTreeMap<String, ClosureNode>,
) -> ClosureCheckResult {
    let Some(root_node) = graph.get(root) else {
        return ClosureCheckResult {
            root: root.to_owned(),
            closure_count_excluding_root: 0,
            passed: false,
            forbidden_nodes: vec![format!("missing_root:{root}")],
            verified: None,
        };
    };
    let mut visited = BTreeSet::new();
    let mut queue = VecDeque::new();
    for dep in &root_node.depends_on {
        if dep != root && visited.insert(dep.clone()) {
            queue.push_back(dep.clone());
        }
    }
    while let Some(cur) = queue.pop_front() {
        if let Some(node) = graph.get(&cur) {
            for dep in &node.depends_on {
                if dep != root && visited.insert(dep.clone()) {
                    queue.push_back(dep.clone());
                }
            }
        }
    }
    let mut forbidden_nodes = Vec::new();
    if root_node.external_ref != root {
        forbidden_nodes.push(format!("mismatched_node:{root}"));
    }
    if visited.is_empty() {
        forbidden_nodes.push(format!("empty_closure:{root}"));
    }
    if is_forbidden_closure_node(root_node) {
        forbidden_nodes.push(root_node.external_ref.clone());
    }
    for id in &visited {
        if let Some(node) = graph.get(id) {
            if &node.external_ref != id {
                forbidden_nodes.push(format!("mismatched_node:{id}"));
            }
            if is_forbidden_closure_node(node) {
                forbidden_nodes.push(node.external_ref.clone());
            }
        } else if is_forbidden_ref(id) {
            forbidden_nodes.push(id.clone());
        } else {
            // An absent dependency has unknown labels and unknown outgoing
            // edges. It cannot be treated as an inspected leaf.
            forbidden_nodes.push(format!("missing_node:{id}"));
        }
    }
    let mut verified = None;
    if forbidden_nodes.is_empty() {
        match graph_digest(root, &visited, graph) {
            Some(digest) if root == "BD-240" => verified = Some((visited.len(), digest)),
            Some(_) => {}
            None => forbidden_nodes.push(format!("cyclic_closure:{root}")),
        }
    }
    forbidden_nodes.sort();
    forbidden_nodes.dedup();
    ClosureCheckResult {
        root: root.to_owned(),
        closure_count_excluding_root: visited.len(),
        passed: forbidden_nodes.is_empty(),
        forbidden_nodes,
        verified,
    }
}

fn is_forbidden_ref(r: &str) -> bool {
    let u = r.trim().to_ascii_uppercase();
    matches!(u.as_str(), "BD-090" | "BD-091" | "BD-142" | "BD-056")
        || u.starts_with("FPL-BD-090-")
        || u.starts_with("FPL-BD-091-")
        || u.starts_with("FPL-BD-142-")
        || u.starts_with("FPL-BD-056-")
        || u.contains("FRANKENSIM")
}

fn is_forbidden_closure_node(node: &ClosureNode) -> bool {
    if is_forbidden_ref(&node.external_ref) {
        return true;
    }
    node.labels.iter().any(|l| {
        let lower = l.trim().to_ascii_lowercase();
        matches!(lower.as_str(), "wp-06" | "wp-17" | "wp-18" | "wp-19" | "wp-20" | "frankensim")
            || lower.contains("frankensim")
    })
}

/// Permitted M0 `GATE-RB-05` outcomes (`§51.10`, `BD-240`).
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum ReleaseOutcome {
    Pass,
    Fail,
    NotRunCutIncomplete,
}

impl ReleaseOutcome {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Pass => "PASS",
            Self::Fail => "FAIL",
            Self::NotRunCutIncomplete => "NOT-RUN",
        }
    }
}

/// Bound witness reference attached to a capability or common-set row.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BoundWitnessRef {
    pub stage_key: &'static str,
    pub record_id: String,
    pub record_digest: Digest,
}

/// Per-capability qualification entry on a `GATE-RB-05` receipt.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CapabilityStatus {
    pub capability: RatebaseCapability,
    pub id: &'static str,
    pub disposition: CapabilityDisposition,
    pub witnesses: Vec<BoundWitnessRef>,
}

/// Complete deterministic `GATE-RB-05` product-release receipt.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GateRb05Receipt {
    pub gate_id: &'static str,
    pub release_id: String,
    pub cut: GateRb01Cut,
    pub outcome: ReleaseOutcome,
    pub stale: bool,
    pub log_valid: bool,
    pub measured_denominators: u64,
    pub gate_rb_01_disposition: CompositeDisposition,
    pub gate_rb_01_verdict_digest: Digest,
    pub common_set_satisfied: bool,
    pub common_set_missing: Vec<&'static str>,
    pub common_set_failed: Vec<&'static str>,
    pub common_witnesses: Vec<BoundWitnessRef>,
    pub data_01_plan_digest_matched: bool,
    pub closure_check: ClosureCheckResult,
    pub capabilities: BTreeMap<RatebaseCapability, CapabilityStatus>,
    pub ka_rb_01r_published: ReportStageStatus,
    pub ka_rb_gas_published: ReportStageStatus,
    pub receipt_digest: Digest,
}

impl GateRb05Receipt {
    /// Canonical deterministic byte representation (invariant to witness/capability enumeration order
    /// and untouched by out-of-closure records such as `KA-FA-01` or `GATE-RESTORE-01`).
    #[must_use]
    pub fn canonical_bytes(&self) -> Vec<u8> {
        let mut out = b"fpline.ratebase.gate-rb-05-receipt/2\0".to_vec();
        push_str(&mut out, self.gate_id);
        push_str(&mut out, &self.release_id);
        push_str(&mut out, &self.cut.commit);
        push_str(&mut out, &self.cut.build_profile);
        push_str(&mut out, &self.cut.subject);
        push_str(&mut out, &self.cut.scope);
        push_str(&mut out, &self.cut.anchor_id);
        out.extend_from_slice(self.cut.anchor_digest.as_bytes());
        out.extend_from_slice(self.cut.registry_digest.as_bytes());
        out.extend_from_slice(self.cut.filing_cohort_digest.as_bytes());
        push_str(&mut out, self.outcome.as_str());
        out.push(u8::from(self.stale));
        out.push(u8::from(self.log_valid));
        out.extend_from_slice(&self.measured_denominators.to_le_bytes());
        push_str(&mut out, self.gate_rb_01_disposition.as_str());
        out.extend_from_slice(self.gate_rb_01_verdict_digest.as_bytes());
        out.push(u8::from(self.common_set_satisfied));
        out.extend_from_slice(&(self.common_set_missing.len() as u64).to_le_bytes());
        for m in &self.common_set_missing {
            push_str(&mut out, m);
        }
        out.extend_from_slice(&(self.common_set_failed.len() as u64).to_le_bytes());
        for f in &self.common_set_failed {
            push_str(&mut out, f);
        }
        out.push(u8::from(self.data_01_plan_digest_matched));
        push_str(&mut out, &self.closure_check.root);
        if let Some(digest) = self.closure_check.graph_digest() {
            out.push(1);
            out.extend_from_slice(digest.as_bytes());
        } else {
            out.push(0);
        }
        out.push(u8::from(self.closure_check.passed));
        out.extend_from_slice(&(self.closure_check.closure_count_excluding_root as u64).to_le_bytes());
        out.extend_from_slice(&(self.closure_check.forbidden_nodes.len() as u64).to_le_bytes());
        for bad in &self.closure_check.forbidden_nodes {
            push_str(&mut out, bad);
        }
        for w in &self.common_witnesses {
            push_str(&mut out, w.stage_key);
            push_str(&mut out, &w.record_id);
            out.extend_from_slice(w.record_digest.as_bytes());
        }
        for cap in RatebaseCapability::ALL {
            if let Some(st) = self.capabilities.get(&cap) {
                push_str(&mut out, st.id);
                push_str(&mut out, st.disposition.as_str());
                if let CapabilityDisposition::Withheld(r) = st.disposition {
                    push_str(&mut out, r.as_str());
                }
                for w in &st.witnesses {
                    push_str(&mut out, w.stage_key);
                    push_str(&mut out, &w.record_id);
                    out.extend_from_slice(w.record_digest.as_bytes());
                }
            }
        }
        push_report(&mut out, &self.ka_rb_01r_published);
        push_report(&mut out, &self.ka_rb_gas_published);
        out
    }
}

/// Separate P-22 attendance predicate (`GATE-RB-05` M0 class `record` for `GATE-DLV-00`).
/// An eligible adverse or incomplete receipt attends; a stale or invalid receipt gives NO attendance.
#[must_use]
pub fn attends(receipt: &GateRb05Receipt) -> bool {
    !receipt.stale
        && receipt.log_valid
        && receipt.measured_denominators > 0
        && matches!(
            receipt.outcome,
            ReleaseOutcome::Pass | ReleaseOutcome::Fail | ReleaseOutcome::NotRunCutIncomplete
        )
}

/// Separate P-22 publication predicate (`BD-240` AC #2).
/// Publication requires attendance, `PASS`, closure pass, common set pass, eligible `GATE-RB-01`
/// `PASS`, a non-empty `claimed` set, and every claimed capability `Qualified`.
#[must_use]
pub fn publishable(
    receipt: &GateRb05Receipt,
    claimed: &BTreeSet<RatebaseCapability>,
) -> bool {
    if !attends(receipt)
        || receipt.outcome != ReleaseOutcome::Pass
        || !receipt.closure_check.permits_product_release()
        || !receipt.common_set_satisfied
        || receipt.gate_rb_01_disposition != CompositeDisposition::Pass
        || claimed.is_empty()
    {
        return false;
    }
    claimed.iter().all(|cap| {
        receipt
            .capabilities
            .get(cap)
            .is_some_and(|st| st.disposition == CapabilityDisposition::Qualified)
    })
}

/// Errors from `evaluate_gate_rb05`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum GateRb05Error {
    InvalidRelease(&'static str),
    GateRb01(GateRb01Error),
}

impl fmt::Display for GateRb05Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidRelease(msg) => write!(f, "invalid GATE-RB-05 release input: {msg}"),
            Self::GateRb01(e) => write!(f, "GATE-RB-01 error during GATE-RB-05: {e}"),
        }
    }
}
impl std::error::Error for GateRb05Error {}

/// Pure `GATE-RB-05` evaluator on one release cut (`BD-240`).
///
/// Out-of-closure witnesses (e.g. `KA-FA-01`, `GATE-RESTORE-01`, `GATE-STORE-01/f`, shadow/gym)
/// are strictly ignored and leave every capability disposition and `receipt_digest` bit-identical.
pub fn evaluate_gate_rb05(
    release_id: &str,
    cut: &GateRb01Cut,
    witnesses: &[ReleaseWitness],
    claimed: &BTreeSet<RatebaseCapability>,
    mut closure_check: ClosureCheckResult,
    is_m0_release: bool,
) -> Result<GateRb05Receipt, GateRb05Error> {
    if release_id.trim().is_empty() {
        return Err(GateRb05Error::InvalidRelease("release_id must not be empty"));
    }

    // Filter out strictly out-of-closure / platform-only / FA / shadow witnesses BEFORE evaluation
    // so changing any out-of-closure record never perturbs capability dispositions or receipt digest!
    let mut rb01_inputs: Vec<ChildWitness> = Vec::new();
    let mut extra_ordered: Vec<&ReleaseWitness> = Vec::new();

    for rw in witnesses {
        let g = rw.witness.gate_id.trim();
        if is_out_of_product_closure_gate(g, &rw.witness.stage) {
            continue;
        }
        if let Some(_slot) = ReleaseCommonStage::match_witness(g, &rw.witness.stage) {
            extra_ordered.push(rw);
        } else if GateRb01Stage::match_child(g, &rw.witness.stage).is_some()
            || rw.witness.offered_slot.is_some()
        {
            rb01_inputs.push(rw.witness.clone());
        }
    }

    extra_ordered.sort_by(|a, b| {
        a.witness
            .seq
            .cmp(&b.witness.seq)
            .then_with(|| a.witness.record_id.cmp(&b.witness.record_id))
    });

    let rb01: GateRb01Verdict =
        evaluate_gate_rb01(cut, &rb01_inputs, 0).map_err(GateRb05Error::GateRb01)?;

    // Evaluate extra common & capability witnesses on the same release cut.
    let mut extra_selected: BTreeMap<ReleaseCommonStage, (&ReleaseWitness, ChildOutcome)> =
        BTreeMap::new();
    for slot in [
        ReleaseCommonStage::GateData01Catalogue,
        ReleaseCommonStage::GateData01Linkcheck,
        ReleaseCommonStage::GateSec01,
        ReleaseCommonStage::GateWord01,
        ReleaseCommonStage::GateQst01,
        ReleaseCommonStage::KaRbGasRebuild,
    ] {
        if let Some(sel) = select_extra_stage(slot, cut, &extra_ordered) {
            extra_selected.insert(slot, sel);
        }
    }

    // BDF-033 split-source binding: catalogue and weekly linkcheck must agree on one non-zero plan digest.
    let data_01_plan_digest_matched = match (
        extra_selected.get(&ReleaseCommonStage::GateData01Catalogue),
        extra_selected.get(&ReleaseCommonStage::GateData01Linkcheck),
    ) {
        (Some((cat_w, ChildOutcome::Pass)), Some((lnk_w, ChildOutcome::Pass))) => {
            match (cat_w.catalogue_plan_digest, lnk_w.catalogue_plan_digest) {
                (Some(a), Some(b)) => a.as_bytes() != &[0u8; 32] && a == b,
                _ => false,
            }
        }
        _ => false,
    };

    // Assemble common-set status: GATE-RB-01 PASS (which includes GATE-DATA-02 & GATE-RB-04) +
    // GATE-DATA-01 catalogue & linkcheck bound to one plan digest + GATE-SEC-01 + GATE-WORD-01.
    let mut common_missing = Vec::new();
    let mut common_failed = Vec::new();
    let mut common_witnesses = Vec::new();

    match rb01.disposition {
        CompositeDisposition::Pass => {
            common_witnesses.push(BoundWitnessRef {
                stage_key: "GATE-RB-01",
                record_id: format!("verdict:{}", &rb01.verdict_digest.to_hex()[..16]),
                record_digest: rb01.verdict_digest,
            });
        }
        CompositeDisposition::Fail => common_failed.push("GATE-RB-01"),
        CompositeDisposition::NotRunIncomplete => common_missing.push("GATE-RB-01"),
    }

    for slot in ReleaseCommonStage::COMMON_EXTRA {
        match extra_selected.get(&slot) {
            Some((rw, ChildOutcome::Pass)) => {
                common_witnesses.push(BoundWitnessRef {
                    stage_key: slot.stage_key(),
                    record_id: rw.witness.record_id.clone(),
                    record_digest: rw.witness.record_digest,
                });
            }
            Some((_, ChildOutcome::Fail)) => common_failed.push(slot.stage_key()),
            _ => common_missing.push(slot.stage_key()),
        }
    }
    if extra_selected
        .get(&ReleaseCommonStage::GateData01Catalogue)
        .is_some_and(|(_, o)| *o == ChildOutcome::Pass)
        && extra_selected
            .get(&ReleaseCommonStage::GateData01Linkcheck)
            .is_some_and(|(_, o)| *o == ChildOutcome::Pass)
        && !data_01_plan_digest_matched
    {
        common_failed.push("GATE-DATA-01/plan_digest_mismatch");
    }

    // An unmeasured closure is pending. Unlike an actual forbidden edge,
    // it is not evidence of a measured failure. Neither permits publication.
    let closure_pending = closure_check.root == "BD-240"
        && closure_check.closure_count_excluding_root == 0
        && closure_check.forbidden_nodes.is_empty();
    closure_check.passed = closure_check.permits_product_release();
    if closure_pending {
        common_missing.push("BD-240/closure");
    } else if !closure_check.passed {
        common_failed.push("BD-240/closure");
    }
    let common_set_satisfied = common_missing.is_empty() && common_failed.is_empty();

    // Evaluate all 9 capabilities deterministically.
    let mut capabilities = BTreeMap::new();
    for cap in RatebaseCapability::ALL {
        let status = evaluate_capability(
            cap,
            &rb01,
            &extra_selected,
            common_set_satisfied,
            closure_check.passed || closure_pending,
            is_m0_release,
        );
        capabilities.insert(cap, status);
    }

    // Determine permitted M0 outcome (`PASS` / `FAIL` / `NOT-RUN{cut_incomplete}`).
    let any_claimed_failed = claimed.iter().any(|c| {
        matches!(
            capabilities.get(c).map(|s| s.disposition),
            Some(
                CapabilityDisposition::NotReleased
                    | CapabilityDisposition::Withheld(
                        WithholdReason::FailedRequiredWitness
                            | WithholdReason::ClosureFirewallViolation
                            | WithholdReason::M1RebuildRequiredAtM0
                    )
            )
        )
    });
    let any_claimed_not_qualified = claimed.iter().any(|c| {
        capabilities
            .get(c)
            .is_none_or(|s| s.disposition != CapabilityDisposition::Qualified)
    });
    let any_qualified = capabilities
        .values()
        .any(|s| s.disposition == CapabilityDisposition::Qualified);

    let outcome = if !common_failed.is_empty() || any_claimed_failed {
        ReleaseOutcome::Fail
    } else if !common_set_satisfied || any_claimed_not_qualified || !any_qualified {
        ReleaseOutcome::NotRunCutIncomplete
    } else {
        ReleaseOutcome::Pass
    };

    let measured_denominators = capabilities.len() as u64;
    let ka_rb_01r_published = rb01.report_stages[&GateRb01Stage::KaRb01R].clone();
    let ka_rb_gas_published = rb01.report_stages[&GateRb01Stage::KaRbGasReplay].clone();

    let mut receipt = GateRb05Receipt {
        gate_id: GATE_RB_05_ID,
        release_id: release_id.to_owned(),
        cut: cut.clone(),
        outcome,
        stale: false,
        log_valid: true,
        measured_denominators,
        gate_rb_01_disposition: rb01.disposition,
        gate_rb_01_verdict_digest: rb01.verdict_digest,
        common_set_satisfied,
        common_set_missing: common_missing,
        common_set_failed: common_failed,
        common_witnesses,
        data_01_plan_digest_matched,
        closure_check,
        capabilities,
        ka_rb_01r_published,
        ka_rb_gas_published,
        receipt_digest: Digest::from_bytes([0u8; 32]),
    };
    let bytes = receipt.canonical_bytes();
    receipt.receipt_digest = hash(&bytes);
    Ok(receipt)
}

fn evaluate_capability(
    cap: RatebaseCapability,
    rb01: &GateRb01Verdict,
    extra: &BTreeMap<ReleaseCommonStage, (&ReleaseWitness, ChildOutcome)>,
    common_ok: bool,
    closure_ok: bool,
    is_m0_release: bool,
) -> CapabilityStatus {
    if cap.is_internal_m0_draft() {
        return CapabilityStatus {
            capability: cap,
            id: cap.id(),
            disposition: CapabilityDisposition::NotReleased,
            witnesses: Vec::new(),
        };
    }
    if cap == RatebaseCapability::GasStaffComparableRoe && is_m0_release {
        return CapabilityStatus {
            capability: cap,
            id: cap.id(),
            disposition: CapabilityDisposition::Withheld(WithholdReason::M1RebuildRequiredAtM0),
            witnesses: Vec::new(),
        };
    }

    let mut refs = Vec::new();
    let mut own_withhold: Option<WithholdReason> = None;

    let mut check_rb01_stage = |slot: GateRb01Stage| {
        if let Some(ev) = rb01.blocking_stages.get(&slot) {
            if ev.eligible && ev.outcome == Some(ChildOutcome::Pass) {
                if let (Some(rid), Some(dig)) = (&ev.selected_record_id, ev.selected_record_digest) {
                    refs.push(BoundWitnessRef {
                        stage_key: ev.stage_key,
                        record_id: rid.clone(),
                        record_digest: dig,
                    });
                }
            } else if ev.eligible && ev.outcome == Some(ChildOutcome::Fail) {
                own_withhold = Some(WithholdReason::FailedRequiredWitness);
            } else if matches!(
                ev.missing_reason,
                Some(IneligibilityReason::StageMismatch | IneligibilityReason::CutMismatch)
            ) {
                own_withhold = own_withhold.or(Some(WithholdReason::SiblingOrWrongCutWitness));
            } else {
                own_withhold = own_withhold.or(Some(WithholdReason::MissingRequiredWitness));
            }
        }
    };

    match cap {
        RatebaseCapability::OilIndexReviewReplay => {
            check_rb01_stage(GateRb01Stage::KaRb01Nopr);
            check_rb01_stage(GateRb01Stage::KaRb01Final);
        }
        RatebaseCapability::OilCeilingAndScreen => {
            check_rb01_stage(GateRb01Stage::KaRb02Multiplier);
            check_rb01_stage(GateRb01Stage::KaRb02Movement);
        }
        RatebaseCapability::OilKeystoneVolume => {
            check_rb01_stage(GateRb01Stage::KaRb03);
        }
        RatebaseCapability::GasP520Census => {
            check_rb01_stage(GateRb01Stage::KaRb04);
        }
        RatebaseCapability::ReaderQuestions => match extra.get(&ReleaseCommonStage::GateQst01) {
            Some((rw, ChildOutcome::Pass)) => refs.push(BoundWitnessRef {
                stage_key: ReleaseCommonStage::GateQst01.stage_key(),
                record_id: rw.witness.record_id.clone(),
                record_digest: rw.witness.record_digest,
            }),
            Some((_, ChildOutcome::Fail)) => {
                own_withhold = Some(WithholdReason::FailedRequiredWitness);
            }
            _ => own_withhold = Some(WithholdReason::MissingRequiredWitness),
        },
        RatebaseCapability::OilIndependentLineage => {
            let rep = &rb01.report_stages[&GateRb01Stage::KaRb01R];
            if rep.downstream_claim_allowed {
                if let (Some(rid), Some(dig)) = (&rep.selected_record_id, rep.selected_record_digest) {
                    refs.push(BoundWitnessRef {
                        stage_key: rep.stage_key,
                        record_id: rid.clone(),
                        record_digest: dig,
                    });
                }
            } else if rep.outcome == Some(ChildOutcome::Fail) {
                own_withhold = Some(WithholdReason::FailedRequiredWitness);
            } else {
                own_withhold = Some(WithholdReason::MissingRequiredWitness);
            }
        }
        RatebaseCapability::GasStaffComparableRoe => {
            let rep = &rb01.report_stages[&GateRb01Stage::KaRbGasReplay];
            if !rep.downstream_claim_allowed {
                own_withhold = Some(if rep.outcome == Some(ChildOutcome::Fail) {
                    WithholdReason::FailedRequiredWitness
                } else {
                    WithholdReason::MissingRequiredWitness
                });
            } else if let (Some(rid), Some(dig)) = (&rep.selected_record_id, rep.selected_record_digest) {
                refs.push(BoundWitnessRef {
                    stage_key: rep.stage_key,
                    record_id: rid.clone(),
                    record_digest: dig,
                });
            }
            match extra.get(&ReleaseCommonStage::KaRbGasRebuild) {
                Some((rw, ChildOutcome::Pass)) => refs.push(BoundWitnessRef {
                    stage_key: ReleaseCommonStage::KaRbGasRebuild.stage_key(),
                    record_id: rw.witness.record_id.clone(),
                    record_digest: rw.witness.record_digest,
                }),
                Some((_, ChildOutcome::Fail)) => {
                    own_withhold = Some(WithholdReason::FailedRequiredWitness);
                }
                _ => own_withhold = own_withhold.or(Some(WithholdReason::MissingRequiredWitness)),
            }
        }
        RatebaseCapability::InternalTotalCapitalRorInterval
        | RatebaseCapability::InternalRevCosScreen => unreachable!(),
    }

    let disposition = if !closure_ok {
        CapabilityDisposition::Withheld(WithholdReason::ClosureFirewallViolation)
    } else if let Some(why) = own_withhold {
        CapabilityDisposition::Withheld(why)
    } else if !common_ok {
        CapabilityDisposition::Withheld(WithholdReason::CommonSetUnsatisfied)
    } else {
        CapabilityDisposition::Qualified
    };

    CapabilityStatus {
        capability: cap,
        id: cap.id(),
        disposition,
        witnesses: refs,
    }
}

fn select_extra_stage<'a>(
    slot: ReleaseCommonStage,
    cut: &GateRb01Cut,
    ordered: &[&'a ReleaseWitness],
) -> Option<(&'a ReleaseWitness, ChildOutcome)> {
    let mut selected: Option<(&'a ReleaseWitness, ChildOutcome)> = None;
    for &rw in ordered {
        let w = &rw.witness;
        if ReleaseCommonStage::match_witness(&w.gate_id, &w.stage) != Some(slot) {
            continue;
        }
        if w.subject != cut.subject
            || w.scope != cut.scope
            || w.build_profile != cut.build_profile
            || w.anchor_id != cut.anchor_id
            || w.anchor_digest != cut.anchor_digest
            || w.registry_digest != cut.registry_digest
            || w.filing_cohort_digest != cut.filing_cohort_digest
            || !w.log_valid
            || w.record_digest.as_bytes() == &[0u8; 32]
            || w.threshold_row_digest.as_bytes() == &[0u8; 32]
            || (matches!(w.outcome, ChildOutcome::Pass | ChildOutcome::Fail)
                && w.measured_denominators == 0)
        {
            continue;
        }
        if w.commit != cut.commit
            && !w
                .earlier_commit_equivalence_digest
                .is_some_and(|d| d.as_bytes() != &[0u8; 32])
        {
            continue;
        }
        match w.outcome {
            ChildOutcome::Pass => selected = Some((rw, ChildOutcome::Pass)),
            ChildOutcome::Fail => selected = Some((rw, ChildOutcome::Fail)),
            ChildOutcome::Invalidated | ChildOutcome::Withdrawn => selected = None,
            ChildOutcome::NotRun => {}
        }
    }
    selected
}

fn is_out_of_product_closure_gate(gate_id: &str, stage: &str) -> bool {
    let g = gate_id.trim();
    let s = stage.trim();
    g.starts_with("KA-FA-")
        || g.starts_with("GATE-FA-")
        || g.starts_with("GYM-")
        || g.starts_with("shadow.")
        || matches!(g, "GATE-RESTORE-01" | "GATE-DLV-00" | "GATE-RB-05")
        || (g == "GATE-STORE-01" && s == "f")
}

/// Public rendition request subject to `OPEN-NAMING-PUBLIC` (`346 RealPipelineNamed`) and `D-02` (`307 FlagAssertion`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PublicRenditionRequest<'a> {
    pub receipt: &'a GateRb05Receipt,
    pub unnamed_system_id: &'a str,
    pub unnamed_operator_id: &'a str,
    pub summary_text: &'a str,
    pub owner_naming_approved: bool,
    pub asserted_flags: BTreeMap<String, bool>,
}

/// Typed refusal from `render_public_summary`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PublicRenditionError {
    /// `FPLINE-REF-307 FlagAssertion`
    FlagAssertion { flag: String },
    /// `FPLINE-REF-346 RealPipelineNamed`
    RealPipelineNamed { token: String },
}

impl PublicRenditionError {
    #[must_use]
    pub const fn refusal_code(&self) -> u16 {
        match self {
            Self::FlagAssertion { .. } => 307,
            Self::RealPipelineNamed { .. } => 346,
        }
    }
}

/// Render an unnamed public summary of a `GATE-RB-05` receipt enforcing `D-02` (307) and
/// `OPEN-NAMING-PUBLIC` (346) defaults.
pub fn render_public_summary(req: &PublicRenditionRequest<'_>) -> Result<String, PublicRenditionError> {
    for flag in hard_false_flags() {
        if req.asserted_flags.get(flag.as_str()).copied().unwrap_or(false) {
            return Err(PublicRenditionError::FlagAssertion {
                flag: flag.clone(),
            });
        }
    }
    if !req.owner_naming_approved {
        for field in [
            req.summary_text,
            req.unnamed_system_id,
            req.unnamed_operator_id,
            req.receipt.release_id.as_str(),
        ] {
            if let Some(tok) = detect_real_pipeline_identifier(field) {
                return Err(PublicRenditionError::RealPipelineNamed { token: tok });
            }
        }
    }
    let qualified: Vec<&str> = req
        .receipt
        .capabilities
        .values()
        .filter(|c| c.disposition == CapabilityDisposition::Qualified)
        .map(|c| c.id)
        .collect();
    Ok(format!(
        "release={} system={} operator={} outcome={} qualified=[{}] digest={}",
        req.receipt.release_id,
        req.unnamed_system_id,
        req.unnamed_operator_id,
        req.receipt.outcome.as_str(),
        qualified.join(","),
        req.receipt.receipt_digest.to_hex()
    ))
}

fn detect_real_pipeline_identifier(text: &str) -> Option<String> {
    const BANNED_NAMES: [&str; 8] = [
        "SFPP", "Keystone", "Epping", "Alliance", "Viking", "NGPL", "Kinder Morgan", "Enbridge",
    ];
    let lower = text.to_ascii_lowercase();
    for name in BANNED_NAMES {
        if lower.contains(&name.to_ascii_lowercase()) {
            return Some(name.to_owned());
        }
    }
    for tok in text.split(|c: char| !(c.is_ascii_alphanumeric() || c == '-')) {
        let segs: Vec<&str> = tok.split('-').collect();
        for i in 0..segs.len() {
            let s = segs[i].as_bytes();
            if s.len() == 7
                && matches!(s[0], b'C' | b'c')
                && s[1..].iter().all(u8::is_ascii_digit)
            {
                return Some(segs[i].to_owned());
            }
            if i + 1 < segs.len()
                && s.len() == 4
                && s[0].is_ascii_alphabetic()
                && s[1].is_ascii_alphabetic()
                && s[2].is_ascii_digit()
                && s[3].is_ascii_digit()
                && !segs[i + 1].is_empty()
                && segs[i + 1].bytes().all(|b| b.is_ascii_digit())
            {
                if i + 2 < segs.len()
                    && !segs[i + 2].is_empty()
                    && segs[i + 2].bytes().all(|b| b.is_ascii_digit())
                {
                    return Some(format!("{}-{}-{}", segs[i], segs[i + 1], segs[i + 2]));
                }
                return Some(format!("{}-{}", segs[i], segs[i + 1]));
            }
        }
    }
    None
}

fn push_str(buf: &mut Vec<u8>, s: &str) {
    buf.extend_from_slice(&(s.len() as u64).to_le_bytes());
    buf.extend_from_slice(s.as_bytes());
}

fn push_report(buf: &mut Vec<u8>, rep: &ReportStageStatus) {
    push_str(buf, rep.stage_key);
    buf.push(u8::from(rep.attendance_met));
    buf.push(u8::from(rep.downstream_claim_allowed));
    match &rep.selected_record_id {
        Some(id) => {
            buf.push(1);
            push_str(buf, id);
        }
        None => buf.push(0),
    }
    match rep.selected_record_digest {
        Some(d) => {
            buf.push(1);
            buf.extend_from_slice(d.as_bytes());
        }
        None => buf.push(0),
    }
    match rep.threshold_row_digest {
        Some(d) => {
            buf.push(1);
            buf.extend_from_slice(d.as_bytes());
        }
        None => buf.push(0),
    }
    match rep.outcome {
        Some(o) => {
            buf.push(1);
            push_str(buf, o.as_str());
        }
        None => buf.push(0),
    }
}
