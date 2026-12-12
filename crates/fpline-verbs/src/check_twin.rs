//! BD-116 (`IW-10`): `check` twins for every class-`prepare` verb, non-stopping
//! visible precondition evaluation, and `also_failing[]` population on `prepare`
//! refusals (`§7.7`, `§44.2`, `§44.3`, `§44.7`, `INV-SUB-35`, `INV-GYM-06`,
//! `INV-GYM-09`).
//!
//! Structural invariants enforced by this module (`Layer::U`):
//! - Never depends on or reaches `fpline-scored` or approver state (`INV-GYM-06`).
//! - Never advances or reads Gym simulation time / decision-point commits.
//! - Never claims an idempotency key (`class = compute`, `idempotency = none`).
//! - Authorizes the caller before evaluating or disclosing any preconditions.
//! - Emits only disclosure-safe reasons for `indeterminate` guards behind failed
//!   or hidden prerequisites (`INV-GYM-09`).
#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use fpline_envelope::{
    Action, ActionBindings, ActionContext, ActionKey, ActionSpec, EnvelopeError, IdempotencyKey,
    JsonValue, McpRoute, Mode as EnvMode, Refusal, json,
};
use fpline_registry::canonical::{CanonicalVerbRow, CanonicalVerbs};
use fpline_registry::{Digest, Idempotency, Mode, VerbClass, VerbEffect, VerbRow, WorldId, hash};

/// Generic, disclosure-safe reason emitted whenever a guard depends on a failed
/// prerequisite or a record outside the caller's allowed view (`INV-GYM-09`).
pub const INDETERMINATE_SAFE_REASON: &str =
    "Prerequisite or restricted view prevents evaluation at this anchor.";

/// Maximum tools permitted in one MCP cluster (§44.3, `SurfaceError::ClusterLimit`).
pub const MAX_MCP_CLUSTER_TOOLS: usize = 7;

/// Registry-ordered independent guard identifiers (§7.7).
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
#[repr(u8)]
pub enum GuardId {
    GUu = 0,
    GExec = 1,
    GFile = 2,
    GWall = 3,
    GSupport = 4,
    GCons = 5,
    GTime = 6,
    GEnv = 7,
    GBasis = 8,
    GFloor = 9,
    GLegal = 10,
    GKey = 11,
    GBudget = 12,
}

impl GuardId {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::GUu => "G-UU",
            Self::GExec => "G-EXEC",
            Self::GFile => "G-FILE",
            Self::GWall => "G-WALL",
            Self::GSupport => "G-SUPPORT",
            Self::GCons => "G-CONS",
            Self::GTime => "G-TIME",
            Self::GEnv => "G-ENV",
            Self::GBasis => "G-BASIS",
            Self::GFloor => "G-FLOOR",
            Self::GLegal => "G-LEGAL",
            Self::GKey => "G-KEY",
            Self::GBudget => "G-BUDGET",
        }
    }
}

impl fmt::Display for GuardId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum PreconditionStatus {
    Pass,
    Fail,
    Indeterminate,
}

impl PreconditionStatus {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Pass => "pass",
            Self::Fail => "fail",
            Self::Indeterminate => "indeterminate",
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum TwinError {
    NotPrepareVerb(String),
    MissingTwin { prepare_id: String, expected_twin: String },
    WrongTwinClass { twin_id: String, observed: VerbClass },
    TwinRequiresKey { twin_id: String },
    TwinHasDomainEffect { twin_id: String },
    ModeMismatch { prepare_id: String, twin_id: String },
    ClusterMismatch { prepare_id: String, twin_id: String, prepare_cluster: String, twin_cluster: String },
    ClusterLimitExceeded { cluster: String, count: usize },
    InvalidCanonicalForm(String),
}

impl fmt::Display for TwinError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotPrepareVerb(id) => write!(f, "`{id}` is not a prepare-class verb"),
            Self::MissingTwin { prepare_id, expected_twin } => {
                write!(f, "prepare verb `{prepare_id}` is missing required check twin `{expected_twin}`")
            }
            Self::WrongTwinClass { twin_id, observed } => {
                write!(f, "check twin `{twin_id}` must have class `compute`, got `{}`", observed.as_str())
            }
            Self::TwinRequiresKey { twin_id } => {
                write!(f, "check twin `{twin_id}` must not require or claim an idempotency key")
            }
            Self::TwinHasDomainEffect { twin_id } => {
                write!(f, "check twin `{twin_id}` must have effect `none`")
            }
            Self::ModeMismatch { prepare_id, twin_id } => {
                write!(f, "check twin `{twin_id}` modes disagree with prepare verb `{prepare_id}`")
            }
            Self::ClusterMismatch { prepare_id, twin_id, prepare_cluster, twin_cluster } => {
                write!(
                    f,
                    "check twin `{twin_id}` mcp_cluster `{twin_cluster}` disagrees with `{prepare_id}` (`{prepare_cluster}`)"
                )
            }
            Self::ClusterLimitExceeded { cluster, count } => {
                write!(f, "MCP cluster `{cluster}` has {count} tools (exceeds cap of {MAX_MCP_CLUSTER_TOOLS})")
            }
            Self::InvalidCanonicalForm(s) => write!(f, "invalid canonical verb form `{s}`"),
        }
    }
}

impl std::error::Error for TwinError {}

/// Generated canonical twin specification derived from a `registries/verbs.toml` prepare row.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GeneratedCanonicalTwin {
    pub prepare_canonical: String,
    pub twin_canonical: String,
    pub class: &'static str,
    pub effect: &'static str,
    pub modes: String,
    pub owner: String,
    pub milestone: String,
    pub covers_family: Option<String>,
}

/// True when a `registries/verbs.toml` row is a prepare-class entry that requires a `check` twin.
/// Excludes the read-only `show` halves of paired `prepare / read` entries (their `prepare` / `start`
/// companion row carries the prepare action and receives the twin).
#[must_use]
pub fn is_prepare_canonical_row(row: &CanonicalVerbRow) -> bool {
    let has_prepare = row.class.split([';', '/']).any(|p| p.trim() == "prepare");
    if !has_prepare {
        return false;
    }
    let last = row.canonical.split_whitespace().last().unwrap_or("");
    last != "show"
}

/// Derive the canonical CLI `check` twin spelling for a `registries/verbs.toml` prepare row.
///
/// Rules (`BD-116 §4`):
/// - `fpline effect prepare|withdraw|reconcile` → `fpline effect check` (generic family twin, §6.12).
/// - `fpline gym step` → `fpline gym check`.
/// - `fpline <prefix> prepare` → `fpline <prefix> check`.
/// - `fpline case start` → `fpline case check`.
/// - `fpline forecast register` → `fpline forecast register check`; `fpline forecast resolve` → `fpline forecast resolve check`.
/// - `fpline gym start` → `fpline gym start check`; `fpline gym close` → `fpline gym close check`.
/// - `fpline <prefix> register` (other prepare-class register rows such as `survey pack register`) → `fpline <prefix> check`.
pub fn canonical_twin_name(prepare_canonical: &str) -> Result<(String, Option<String>), TwinError> {
    let parts: Vec<&str> = prepare_canonical.split_whitespace().collect();
    if parts.len() < 3 || parts[0] != "fpline" {
        return Err(TwinError::InvalidCanonicalForm(prepare_canonical.to_owned()));
    }
    match prepare_canonical {
        "fpline effect prepare" => return Ok(("fpline effect check".into(), Some("*".into()))),
        "fpline effect withdraw" => return Ok(("fpline effect check".into(), Some("withdraw".into()))),
        "fpline effect reconcile" => return Ok(("fpline effect check".into(), Some("reconcile".into()))),
        "fpline gym step" => return Ok(("fpline gym check".into(), None)),
        "fpline gym start" => return Ok(("fpline gym start check".into(), None)),
        "fpline gym close" => return Ok(("fpline gym close check".into(), None)),
        "fpline case start" => return Ok(("fpline case check".into(), None)),
        "fpline forecast register" => return Ok(("fpline forecast register check".into(), None)),
        "fpline forecast resolve" => return Ok(("fpline forecast resolve check".into(), None)),
        _ => {}
    }
    let last = *parts.last().expect("len >= 3");
    let prefix = &parts[..parts.len() - 1];
    match last {
        "prepare" | "register" => Ok((format!("{} check", prefix.join(" ")), None)),
        _ => Err(TwinError::InvalidCanonicalForm(prepare_canonical.to_owned())),
    }
}

/// Derive the dotted verb ID of the `check` twin for an installed `VerbRow` (`SurfaceCatalog`).
pub fn catalog_twin_id(prepare_id: &str) -> Result<String, TwinError> {
    let canonical = format!("fpline {}", prepare_id.replace('.', " "));
    let (twin_canon, _) = canonical_twin_name(&canonical)?;
    let rest = twin_canon
        .strip_prefix("fpline ")
        .ok_or_else(|| TwinError::InvalidCanonicalForm(prepare_id.to_owned()))?;
    Ok(rest.replace(' ', "."))
}

/// Generate a complete, deterministic `check` twin roster covering every prepare-class
/// row in canonical `registries/verbs.toml`.
pub fn generate_canonical_check_twins(
    verbs: &CanonicalVerbs,
) -> Result<Vec<GeneratedCanonicalTwin>, TwinError> {
    let mut out = Vec::new();
    for row in verbs.rows() {
        if !is_prepare_canonical_row(row) {
            continue;
        }
        let (twin_canonical, covers_family) = canonical_twin_name(&row.canonical)?;
        out.push(GeneratedCanonicalTwin {
            prepare_canonical: row.canonical.clone(),
            twin_canonical,
            class: "compute",
            effect: "none",
            modes: row.modes.clone(),
            owner: row.owner.clone(),
            milestone: row.milestone.clone(),
            covers_family,
        });
    }
    Ok(out)
}

/// CI coverage check over canonical `registries/verbs.toml` and a supplied set of
/// registered/generated twin canonical names. Fails on any prepare row lacking its twin.
pub fn verify_canonical_twin_coverage(
    verbs: &CanonicalVerbs,
    available_twins: &BTreeSet<String>,
) -> Result<usize, TwinError> {
    let mut covered = 0usize;
    for row in verbs.rows() {
        if !is_prepare_canonical_row(row) {
            continue;
        }
        let (expected_twin, _) = canonical_twin_name(&row.canonical)?;
        if !available_twins.contains(&expected_twin) {
            return Err(TwinError::MissingTwin {
                prepare_id: row.canonical.clone(),
                expected_twin,
            });
        }
        covered += 1;
    }
    Ok(covered)
}

/// Derive a `VerbRow` check twin for an installed `VerbClass::Prepare` row in a `SurfaceCatalog`.
pub fn derive_check_twin_row(prepare: &VerbRow) -> Result<VerbRow, TwinError> {
    if prepare.class != VerbClass::Prepare {
        return Err(TwinError::NotPrepareVerb(prepare.id.clone()));
    }
    let twin_id = catalog_twin_id(&prepare.id)?;
    let mut refusals: BTreeSet<u16> = prepare.refusals.iter().copied().collect();
    for auth_or_stale in [301u16, 302, 303, 305, 561] {
        refusals.insert(auth_or_stale);
    }
    // Would-be 560 is reported in preconditions[], never raised by the check twin.
    refusals.remove(&560);
    let mut examples = Vec::new();
    for ex in &prepare.examples {
        let mut argv = ex.argv.clone();
        if let Some(pos) = argv.iter().position(|tok| tok == "prepare") {
            argv[pos] = "check".to_owned();
        }
        examples.push(fpline_registry::VerbExample {
            description: format!("Check preconditions for: {}", ex.description),
            argv,
        });
    }
    Ok(VerbRow {
        id: twin_id.clone(),
        class: VerbClass::Compute,
        effect: VerbEffect::None,
        key_family: None,
        modes: prepare.modes.clone(),
        input_schema: prepare.input_schema.clone(),
        output_schema: format!("urn:fpline:{twin_id}:output:1"),
        refusals: refusals.into_iter().collect(),
        idempotency: Idempotency::None,
        examples,
        mcp_cluster: prepare.mcp_cluster.clone(),
        tui_view: prepare.tui_view.clone(),
        required_principal: prepare.required_principal.clone(),
    })
}

/// CI coverage check for any `SurfaceCatalog` / `fpline-cli/catalog/verbs.toml` `VerbRow` list.
/// Enforces:
/// 1. Every `VerbClass::Prepare` row has its corresponding `check` twin present.
/// 2. Every twin has `class = compute`, `effect = none`, `idempotency = none`, identical `modes`,
///    and identical `mcp_cluster` to its owning `prepare`.
/// 3. Every MCP cluster (including check twins) obeys the `<= 7` tool cap.
pub fn verify_catalog_twin_coverage(rows: &[VerbRow]) -> Result<usize, TwinError> {
    let by_id: BTreeMap<&str, &VerbRow> = rows.iter().map(|r| (r.id.as_str(), r)).collect();
    let mut cluster_counts: BTreeMap<&str, usize> = BTreeMap::new();
    for r in rows {
        if r.mcp_cluster != "none" {
            *cluster_counts.entry(r.mcp_cluster.as_str()).or_insert(0) += 1;
        }
    }
    for (cluster, count) in cluster_counts {
        if count > MAX_MCP_CLUSTER_TOOLS {
            return Err(TwinError::ClusterLimitExceeded {
                cluster: cluster.to_owned(),
                count,
            });
        }
    }

    let mut covered = 0usize;
    for r in rows {
        if r.class != VerbClass::Prepare {
            continue;
        }
        let expected_twin = catalog_twin_id(&r.id)?;
        let Some(&twin) = by_id.get(expected_twin.as_str()) else {
            return Err(TwinError::MissingTwin {
                prepare_id: r.id.clone(),
                expected_twin,
            });
        };
        if twin.class != VerbClass::Compute {
            return Err(TwinError::WrongTwinClass {
                twin_id: twin.id.clone(),
                observed: twin.class,
            });
        }
        if twin.effect != VerbEffect::None {
            return Err(TwinError::TwinHasDomainEffect {
                twin_id: twin.id.clone(),
            });
        }
        if twin.idempotency != Idempotency::None {
            return Err(TwinError::TwinRequiresKey {
                twin_id: twin.id.clone(),
            });
        }
        let pm: BTreeSet<Mode> = r.modes.iter().copied().collect();
        let tm: BTreeSet<Mode> = twin.modes.iter().copied().collect();
        if pm != tm {
            return Err(TwinError::ModeMismatch {
                prepare_id: r.id.clone(),
                twin_id: twin.id.clone(),
            });
        }
        if r.mcp_cluster != twin.mcp_cluster {
            return Err(TwinError::ClusterMismatch {
                prepare_id: r.id.clone(),
                twin_id: twin.id.clone(),
                prepare_cluster: r.mcp_cluster.clone(),
                twin_cluster: twin.mcp_cluster.clone(),
            });
        }
        covered += 1;
    }
    Ok(covered)
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WitnessPin {
    pub kind: String,
    pub id: String,
    pub digest: String,
}

impl WitnessPin {
    #[must_use]
    pub fn to_json(&self) -> JsonValue {
        JsonValue::Object(BTreeMap::from([
            ("digest".into(), JsonValue::string(&self.digest)),
            ("id".into(), JsonValue::string(&self.id)),
            ("kind".into(), JsonValue::string(&self.kind)),
        ]))
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BudgetAssumption {
    pub kind: String,
    pub limit: String,
    pub observed: String,
}

impl BudgetAssumption {
    #[must_use]
    pub fn to_json(&self) -> JsonValue {
        JsonValue::Object(BTreeMap::from([
            ("kind".into(), JsonValue::string(&self.kind)),
            ("limit".into(), JsonValue::string(&self.limit)),
            ("observed".into(), JsonValue::string(&self.observed)),
        ]))
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PreconditionEntry {
    pub guard: GuardId,
    pub status: PreconditionStatus,
    pub code: Option<u16>,
    pub reason: String,
    pub fix: Vec<Action>,
}

impl PreconditionEntry {
    #[must_use]
    pub fn to_json(&self) -> JsonValue {
        JsonValue::Object(BTreeMap::from([
            (
                "code".into(),
                self.code.map_or(JsonValue::Null, |c| JsonValue::string(format!("FPLINE-REF-{c:03}"))),
            ),
            (
                "fix".into(),
                JsonValue::Array(self.fix.iter().map(Action::to_value).collect()),
            ),
            ("guard".into(), JsonValue::string(self.guard.as_str())),
            ("reason".into(), JsonValue::string(&self.reason)),
            ("status".into(), JsonValue::string(self.status.as_str())),
        ]))
    }
}

/// Outcome of evaluating one visible guard at the pinned anchor.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum GuardOutcome {
    Pass {
        reason: String,
    },
    Fail {
        code: u16,
        title: String,
        reason: String,
        evidence: Vec<String>,
        fix: Vec<Action>,
    },
    /// Guard depends on a record outside the caller's allowed view (`INV-GYM-09`).
    /// Never carries hidden record data, codes, or fixes.
    HiddenDependency,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GuardSpec {
    pub guard: GuardId,
    pub depends_on: Vec<GuardId>,
    pub outcome: GuardOutcome,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CheckReport {
    pub verb_id: String,
    pub owning_prepare_id: String,
    pub ready: bool,
    pub anchor: String,
    pub policy_epoch: u64,
    pub witnesses: Vec<WitnessPin>,
    pub budget_assumptions: Vec<BudgetAssumption>,
    pub preconditions: Vec<PreconditionEntry>,
    pub next_actions: Vec<Action>,
}

impl CheckReport {
    #[must_use]
    pub fn to_json_map(&self) -> BTreeMap<String, JsonValue> {
        BTreeMap::from([
            ("anchor".into(), JsonValue::string(&self.anchor)),
            (
                "budget_assumptions".into(),
                JsonValue::Array(self.budget_assumptions.iter().map(BudgetAssumption::to_json).collect()),
            ),
            ("owning_prepare".into(), JsonValue::string(&self.owning_prepare_id)),
            ("policy_epoch".into(), JsonValue::unsigned(self.policy_epoch)),
            (
                "preconditions".into(),
                JsonValue::Array(self.preconditions.iter().map(PreconditionEntry::to_json).collect()),
            ),
            ("ready".into(), JsonValue::Bool(self.ready)),
            ("verb".into(), JsonValue::string(&self.verb_id)),
            (
                "witnesses".into(),
                JsonValue::Array(self.witnesses.iter().map(WitnessPin::to_json).collect()),
            ),
        ])
    }

    pub fn canonical_digest(&self) -> Result<Digest, EnvelopeError> {
        let mut map = self.to_json_map();
        map.insert(
            "next_actions".into(),
            JsonValue::Array(self.next_actions.iter().map(Action::to_value).collect()),
        );
        let bytes = json::encode(&JsonValue::Object(map))?;
        Ok(hash(&bytes))
    }
}

/// Sanitize trusted guard reason text so no control characters or untrusted newlines leak.
#[must_use]
pub fn sanitize_trusted_reason(raw: &str, fallback: &str) -> String {
    let cleaned: String = raw
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let trimmed = cleaned.trim();
    if trimmed.is_empty() {
        fallback.to_owned()
    } else if trimmed.len() > 240 {
        trimmed.chars().take(240).collect()
    } else {
        trimmed.to_owned()
    }
}

/// Evaluate the visible guard chain for a `check` twin (`BD-116 §4`, `INV-SUB-35`, `INV-GYM-09`).
///
/// 1. Authorizes the caller first (`auth`): on refusal, returns `Err(Refusal)` immediately
///    with ZERO preconditions disclosed.
/// 2. Evaluates EVERY independent visible guard in canonical `GuardId` order without stopping.
/// 3. Any guard whose `depends_on` includes a failed/indeterminate guard OR whose outcome is
///    `HiddenDependency` becomes `Indeterminate` with `INDETERMINATE_SAFE_REASON`.
/// 4. Sets `ready = true` iff every precondition is `Pass`; attaches `ready_prepare_action`
///    to `next_actions` when `ready`.
#[allow(clippy::too_many_arguments)]
pub fn evaluate_guard_chain(
    auth: Result<(), Refusal>,
    verb_id: &str,
    owning_prepare_id: &str,
    anchor: &str,
    policy_epoch: u64,
    witnesses: Vec<WitnessPin>,
    budget_assumptions: Vec<BudgetAssumption>,
    mut guards: Vec<GuardSpec>,
    ready_prepare_action: Option<Action>,
) -> Result<CheckReport, Refusal> {
    // Authorization runs strictly first before any guard that could reveal restricted state.
    auth?;

    // Sort strictly by canonical registry guard order (§7.7).
    guards.sort_by_key(|g| g.guard);

    let mut non_pass: BTreeSet<GuardId> = BTreeSet::new();
    let mut preconditions = Vec::with_capacity(guards.len());

    for spec in guards {
        let blocked_by_dep = spec.depends_on.iter().any(|dep| non_pass.contains(dep));
        if blocked_by_dep {
            non_pass.insert(spec.guard);
            preconditions.push(PreconditionEntry {
                guard: spec.guard,
                status: PreconditionStatus::Indeterminate,
                code: None,
                reason: INDETERMINATE_SAFE_REASON.to_owned(),
                fix: Vec::new(),
            });
            continue;
        }
        match spec.outcome {
            GuardOutcome::Pass { reason } => {
                preconditions.push(PreconditionEntry {
                    guard: spec.guard,
                    status: PreconditionStatus::Pass,
                    code: None,
                    reason: sanitize_trusted_reason(&reason, "Guard satisfied."),
                    fix: Vec::new(),
                });
            }
            GuardOutcome::Fail { code, reason, fix, .. } => {
                non_pass.insert(spec.guard);
                preconditions.push(PreconditionEntry {
                    guard: spec.guard,
                    status: PreconditionStatus::Fail,
                    code: Some(code),
                    reason: sanitize_trusted_reason(&reason, "Precondition not satisfied."),
                    fix,
                });
            }
            GuardOutcome::HiddenDependency => {
                non_pass.insert(spec.guard);
                preconditions.push(PreconditionEntry {
                    guard: spec.guard,
                    status: PreconditionStatus::Indeterminate,
                    code: None,
                    reason: INDETERMINATE_SAFE_REASON.to_owned(),
                    fix: Vec::new(),
                });
            }
        }
    }

    let ready = preconditions.iter().all(|p| p.status == PreconditionStatus::Pass);
    let next_actions = if ready {
        ready_prepare_action.into_iter().collect()
    } else {
        Vec::new()
    };

    Ok(CheckReport {
        verb_id: verb_id.to_owned(),
        owning_prepare_id: owning_prepare_id.to_owned(),
        ready,
        anchor: anchor.to_owned(),
        policy_epoch,
        witnesses,
        budget_assumptions,
        preconditions,
        next_actions,
    })
}

/// Evaluate the same visible guard chain for the owning `prepare` verb, returning
/// `Ok(())` if all visible guards pass or `Err(Refusal)` whose primary refusal is
/// the first failing visible guard and whose `also_failing[]` carries every other
/// failing visible independent guard at the same anchor under the same visibility rule.
pub fn evaluate_prepare_refusal(
    auth: Result<(), Refusal>,
    mut guards: Vec<GuardSpec>,
) -> Result<(), Refusal> {
    auth?;
    guards.sort_by_key(|g| g.guard);

    let mut non_pass: BTreeSet<GuardId> = BTreeSet::new();
    let mut failing: Vec<Refusal> = Vec::new();
    let mut saw_indeterminate = false;

    for spec in guards {
        if spec.depends_on.iter().any(|dep| non_pass.contains(dep)) {
            non_pass.insert(spec.guard);
            saw_indeterminate = true;
            continue;
        }
        match spec.outcome {
            GuardOutcome::Pass { .. } => {}
            GuardOutcome::Fail { code, title, reason, evidence, fix } => {
                non_pass.insert(spec.guard);
                let safe_title = sanitize_trusted_reason(&title, "PreconditionFailed");
                let safe_why = sanitize_trusted_reason(&reason, "Precondition not satisfied.");
                if let Ok(r) = Refusal::new(code, safe_title, safe_why, evidence, fix) {
                    failing.push(r);
                }
            }
            GuardOutcome::HiddenDependency => {
                non_pass.insert(spec.guard);
                saw_indeterminate = true;
            }
        }
    }

    if failing.is_empty() {
        if saw_indeterminate {
            return Err(Refusal::new(
                505,
                "Indeterminate",
                INDETERMINATE_SAFE_REASON,
                Vec::new(),
                Vec::new(),
            )
            .expect("valid indeterminate refusal"));
        }
        return Ok(());
    }

    let mut primary = failing.remove(0);
    if !failing.is_empty() {
        primary = primary
            .with_also_failing(failing)
            .expect("depth-1 also_failing is within FMT-ENV-1 depth bound");
    }
    Err(primary)
}

/// Construct a canonical `FPLINE-REF-561 StaleAnchor` refusal carrying a typed refresh action
/// when a checked snapshot witness was invalidated before `prepare` committed.
pub fn stale_witness_refusal(
    expected_anchor: &str,
    current_anchor: &str,
    refresh_action: Option<Action>,
) -> Refusal {
    let why = format!(
        "Checked witness anchor {expected_anchor} is stale behind current cut {current_anchor}; refresh before prepare."
    );
    Refusal::new(
        561,
        "StaleAnchor",
        sanitize_trusted_reason(&why, "Checked witness anchor is stale."),
        vec![format!("expected:{expected_anchor}"), format!("current:{current_anchor}")],
        refresh_action.into_iter().collect(),
    )
    .expect("valid 561 StaleAnchor refusal")
}

/// Build a bound owning `prepare` `Action` for a ready `CheckReport` (`Q-AGENT-04`, §44.3).
#[allow(clippy::too_many_arguments)]
pub fn build_bound_prepare_action(
    prepare_row: &VerbRow,
    world: &WorldId,
    mode: EnvMode,
    principal: &str,
    interactive: bool,
    anchor: &str,
    args: BTreeMap<String, JsonValue>,
    key: Option<&str>,
    why: &str,
) -> Result<Action, EnvelopeError> {
    let route = (prepare_row.mcp_cluster != "none").then(|| McpRoute {
        cluster: prepare_row.mcp_cluster.clone(),
        tool: prepare_row.id.replace(['.', '-'], "_"),
    });
    let action_key = match key {
        Some(raw) => ActionKey::Bound(IdempotencyKey::parse(raw)?),
        None => ActionKey::None,
    };
    Action::from_registry(
        prepare_row,
        ActionSpec {
            schema_version: 1,
            args,
            anchor: Some(anchor.to_owned()),
            route,
            key: action_key,
            bindings: ActionBindings::default(),
            why: sanitize_trusted_reason(why, "Submit owning prepare verb with checked inputs."),
        },
        &ActionContext {
            world,
            mode,
            principal,
            interactive,
            expected_schema_version: 1,
        },
    )
}

/// Golden `Q-AGENT-04` (`effect check <family> --body <json>`) evaluator over `FIX-SIM-1`
/// inputs (`BD-116 §7`). Never contacts `fpline-scored` or advances Gym time.
#[allow(clippy::too_many_arguments)]
pub fn evaluate_effect_check_q_agent_04(
    auth: Result<(), Refusal>,
    family: &str,
    body: &BTreeMap<String, JsonValue>,
    world: &WorldId,
    mode: EnvMode,
    principal: &str,
    anchor: &str,
    policy_epoch: u64,
    key: Option<&str>,
    key_conflict: bool,
) -> Result<CheckReport, Refusal> {
    auth?;

    let fam_ok = !family.trim().is_empty()
        && family
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b'-' | b'.'));
    let floor_removal = body
        .get("floor_removal")
        .or_else(|| body.get("remove_floor"))
        .and_then(|v| match v {
            JsonValue::Bool(b) => Some(*b),
            _ => None,
        })
        .unwrap_or(false);
    let wall_violation = body
        .get("cross_wall")
        .and_then(|v| match v {
            JsonValue::Bool(b) => Some(*b),
            _ => None,
        })
        .unwrap_or(false);
    let hidden_dep = body
        .get("requires_hidden_record")
        .and_then(|v| match v {
            JsonValue::Bool(b) => Some(*b),
            _ => None,
        })
        .unwrap_or(false);

    let guards = vec![
        GuardSpec {
            guard: GuardId::GUu,
            depends_on: Vec::new(),
            outcome: if fam_ok {
                GuardOutcome::Pass { reason: "Effect family syntax valid.".into() }
            } else {
                GuardOutcome::Fail {
                    code: 201,
                    title: "InvalidEffectFamily".into(),
                    reason: "Effect family identifier must be lowercase ASCII token.".into(),
                    evidence: Vec::new(),
                    fix: Vec::new(),
                }
            },
        },
        GuardSpec {
            guard: GuardId::GWall,
            depends_on: Vec::new(),
            outcome: if wall_violation {
                GuardOutcome::Fail {
                    code: 301,
                    title: "SocWall".into(),
                    reason: "Effect references state across an unauthorized sensitivity wall.".into(),
                    evidence: Vec::new(),
                    fix: Vec::new(),
                }
            } else {
                GuardOutcome::Pass { reason: "Sensitivity walls satisfied for visible inputs.".into() }
            },
        },
        GuardSpec {
            guard: GuardId::GFloor,
            depends_on: Vec::new(),
            outcome: if floor_removal {
                GuardOutcome::Fail {
                    code: 402,
                    title: "FloorRemoval".into(),
                    reason: "Effect body attempts to remove a mandatory safety or regulatory floor.".into(),
                    evidence: vec![format!("family:{family}")],
                    fix: Vec::new(),
                }
            } else {
                GuardOutcome::Pass { reason: "Mandatory floor invariants preserved.".into() }
            },
        },
        GuardSpec {
            guard: GuardId::GLegal,
            depends_on: Vec::new(),
            outcome: if hidden_dep {
                GuardOutcome::HiddenDependency
            } else {
                GuardOutcome::Pass { reason: "Visible legal and authority checks satisfied.".into() }
            },
        },
        GuardSpec {
            guard: GuardId::GKey,
            depends_on: Vec::new(),
            outcome: if key_conflict {
                GuardOutcome::Fail {
                    code: 560,
                    title: "KeyConflict".into(),
                    reason: "Supplied idempotency key already committed with a different payload (not claimed by check).".into(),
                    evidence: Vec::new(),
                    fix: Vec::new(),
                }
            } else {
                GuardOutcome::Pass { reason: "Idempotency key check passed without claiming the key.".into() }
            },
        },
    ];

    let prepare_row = VerbRow {
        id: "effect.prepare".into(),
        class: VerbClass::Prepare,
        effect: VerbEffect::Record,
        key_family: Some("eff".into()),
        modes: vec![Mode::Gym, Mode::Shadow, Mode::Live],
        input_schema: "urn:fpline:effect.prepare:input:1".into(),
        output_schema: "urn:fpline:effect.prepare:output:1".into(),
        refusals: vec![201, 301, 302, 303, 305, 402, 560, 561],
        idempotency: Idempotency::Required,
        examples: Vec::new(),
        mcp_cluster: "effect".into(),
        tui_view: "effect".into(),
        required_principal: None,
    };
    let mut prep_args = BTreeMap::from([
        ("family".into(), JsonValue::string(family)),
        ("body".into(), JsonValue::Object(body.clone())),
    ]);
    let default_key = format!("fpline1:{world}:eff:C000000:{family}:FY2025:g0");
    let use_key = key.unwrap_or(default_key.as_str());
    let bound_prepare = build_bound_prepare_action(
        &prepare_row,
        world,
        mode,
        principal,
        true,
        anchor,
        std::mem::take(&mut prep_args),
        Some(use_key),
        "Submit checked effect body via effect.prepare.",
    )
    .ok();

    let body_bytes = json::encode(&JsonValue::Object(body.clone())).unwrap_or_default();
    let witnesses = vec![WitnessPin {
        kind: "anchor".into(),
        id: anchor.to_owned(),
        digest: hash(anchor.as_bytes()).to_hex(),
    }, WitnessPin {
        kind: "effect_body".into(),
        id: family.to_owned(),
        digest: hash(&body_bytes).to_hex(),
    }];
    let budget_assumptions = vec![BudgetAssumption {
        kind: "attention_units".into(),
        limit: "bounded_compute".into(),
        observed: "0_sim_ticks".into(),
    }];

    evaluate_guard_chain(
        Ok(()),
        "effect.check",
        "effect.prepare",
        anchor,
        policy_epoch,
        witnesses,
        budget_assumptions,
        guards,
        bound_prepare,
    )
}
