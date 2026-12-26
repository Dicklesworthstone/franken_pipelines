#![forbid(unsafe_code)]

//! BD-002: Ten-section `CONTRACT.md` (§0.2) validator and `registries/budgets.toml` (§42.3/§42.4)
//! loader, cell-by-cell reconciler, and totals verifier.
//!
//! Public types and functions are designed for direct reuse by:
//! - BD-003 (`xtask check-layers`, `xtask check-scope`, GATE-SCOPE-01)
//! - BD-006 (`xtask check-names`, GATE-NAME-01)

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::process::ExitCode;

pub use crate::hash::blake3::hex_digest as blake3_hex;
use crate::check_layers::{parse_budget_amend_adr, read_contained_adr};
use crate::json::{self, escape_str as json_escape, Json};
use crate::profile_activation::{LockedWorkspaceMetadata, load_locked_workspace_metadata};
use crate::toml_lite::{self, Value as TomlValue};

/// BLAKE3 digest of `data/golden/bd-002/crate-map-42.3.md` extracted verbatim from §42.3.
pub const PINNED_CRATE_MAP_BLAKE3: &str =
    "2ef23a4e44fb16d7d9e54d5b059fa6bb809ecdf6ce5f9b4058264ec8cc1e03f6";

/// Canonical ten required `## ` headings of `CONTRACT.md` in exact §0.2 order.
pub const REQUIRED_CONTRACT_HEADINGS: [&str; 10] = [
    "purpose",
    "inputs",
    "outputs",
    "invariants",
    "refusals",
    "determinism class",
    "evidence class of outputs",
    "validity domain",
    "oracles",
    "known gaps",
];

/// Four §43.1 determinism classes recognized in `## Determinism class`.
pub const VALID_DETERMINISM_CLASSES: [&str; 4] = [
    "Exact",
    "BitwisePortable",
    "DeterministicPerIsa",
    "ThreadVariant",
];

/// The eight D-27 Cx-carrying crates (§42.4).
pub const CX_CRATES: [&str; 8] = [
    "fpline-runtime",
    "fpline-ledger",
    "fpline-object",
    "fpline-projection",
    "fpline-service",
    "fpline-lab",
    "fpline-tui",
    "fpline-cli",
];

// ---------------------------------------------------------------------------
// Ten-section CONTRACT.md validator (§0.2)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(dead_code)]
pub struct ContractSection {
    pub heading: &'static str,
    pub line: usize,
    pub body: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(dead_code)]
pub struct ValidatedContract {
    pub sections: Vec<ContractSection>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ContractError {
    MissingHeading { heading: &'static str },
    DuplicateHeading { heading: &'static str, first_line: usize, duplicate_line: usize },
    OutOfOrderHeading { heading: &'static str, expected_before: &'static str, line: usize },
    EmptySection { heading: &'static str, line: usize },
    InvalidDeterminismClass { line: usize },
    UnfilledPlaceholder { line: usize, placeholder: String },
    UnterminatedHtmlComment { line: usize },
    Io { path: String, message: String },
}

impl fmt::Display for ContractError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingHeading { heading } => write!(f, "missing required §0.2 contract heading: \"{heading}\""),
            Self::DuplicateHeading { heading, first_line, duplicate_line } => write!(
                f, "duplicate §0.2 contract heading \"{heading}\" at line {duplicate_line} (first seen at line {first_line})"
            ),
            Self::OutOfOrderHeading { heading, expected_before, line } => write!(
                f, "out-of-order §0.2 contract heading at line {line}: \"{heading}\" appeared before \"{expected_before}\""
            ),
            Self::EmptySection { heading, line } => write!(f, "empty §0.2 contract section \"{heading}\" at line {line}"),
            Self::InvalidDeterminismClass { line } => write!(
                f, "\"determinism class\" section at line {line} does not name any §43.1 class ({})",
                VALID_DETERMINISM_CLASSES.join(", ")
            ),
            Self::UnfilledPlaceholder { line, placeholder } => write!(
                f, "unfilled template placeholder `{placeholder}` at line {line}"
            ),
            Self::UnterminatedHtmlComment { line } => write!(f, "unterminated HTML comment opened at line {line}"),
            Self::Io { path, message } => write!(f, "failed to read contract `{path}`: {message}"),
        }
    }
}

fn normalize_contract_heading(raw: &str) -> String {
    let trimmed = raw.trim().trim_end_matches('#').trim();
    let bytes = trimmed.as_bytes();
    let mut digits = 0;
    while digits < bytes.len() && bytes[digits].is_ascii_digit() {
        digits += 1;
    }
    let after_num = if digits > 0
        && digits < bytes.len()
        && matches!(bytes[digits], b'.' | b')')
        && (trimmed[digits + 1..].is_empty() || trimmed[digits + 1..].starts_with(char::is_whitespace))
    {
        trimmed[digits + 1..].trim_start()
    } else {
        trimmed
    };
    let mut out = String::with_capacity(after_num.len());
    let mut prev_space = false;
    for ch in after_num.chars() {
        if ch.is_whitespace() {
            if !prev_space && !out.is_empty() {
                out.push(' ');
                prev_space = true;
            }
        } else {
            out.push(ch.to_ascii_lowercase());
            prev_space = false;
        }
    }
    out.trim_end().to_string()
}

fn visible_contract_line<'a>(mut text: &'a str, line: usize, comment: &mut Option<usize>) -> Cow<'a, str> {
    if comment.is_none() && (text.starts_with("    ") || text.starts_with('\t')) {
        return Cow::Borrowed(text);
    }
    if comment.is_some() {
        let Some((_, tail)) = text.split_once("-->") else { return Cow::Borrowed(""); };
        *comment = None;
        text = tail;
    }
    let mut visible = String::new();
    let mut rest = text;
    while let Some(index) = rest.find(['`', '<']) {
        visible.push_str(&rest[..index]);
        rest = &rest[index..];
        if let Some(after) = rest.strip_prefix("<!--") {
            let Some((_, tail)) = after.split_once("-->") else {
                *comment = Some(line);
                return Cow::Owned(visible);
            };
            rest = tail;
        } else if rest.starts_with('`') {
            let count = rest.bytes().take_while(|&byte| byte == b'`').count();
            let mut cursor = count;
            let mut end = count;
            while let Some(next) = rest[cursor..].find('`') {
                let start = cursor + next;
                let length = rest[start..].bytes().take_while(|&byte| byte == b'`').count();
                cursor = start + length;
                if length == count { end = cursor; break; }
            }
            visible.push_str(&rest[..end]);
            rest = &rest[end..];
        } else {
            visible.push('<');
            rest = &rest[1..];
        }
    }
    if rest.len() == text.len() { return Cow::Borrowed(text); }
    visible.push_str(rest);
    Cow::Owned(visible)
}

/// Validates the ten §0.2 headings once and in order, outside fences and HTML comments.
pub fn validate_contract_headings(markdown: &str) -> Result<ValidatedContract, Vec<ContractError>> {
    let mut errors = Vec::new();
    let mut first_seen: [Option<usize>; 10] = [None; 10];
    let mut seen_order: Vec<(usize, usize, String)> = Vec::new();
    let mut in_fence: Option<(char, usize)> = None;
    let mut comment = None;
    let mut current_slot: Option<usize> = None;

    for (idx, raw_line) in markdown.lines().enumerate() {
        let line_no = idx + 1;
        let line = raw_line.trim_end_matches('\r');
        let trimmed_start = line.trim_start();

        if let Some((fc, flen)) = in_fence {
            let count = trimmed_start.chars().take_while(|&c| c == fc).count();
            if count >= flen && trimmed_start[count..].trim().is_empty() {
                in_fence = None;
            }
            if let Some(slot) = current_slot {
                seen_order[slot].2.push_str(line);
                seen_order[slot].2.push('\n');
            }
            continue;
        }
        if comment.is_none() && (trimmed_start.starts_with("```") || trimmed_start.starts_with("~~~")) {
            let fc = if trimmed_start.starts_with("```") { '`' } else { '~' };
            let flen = trimmed_start.chars().take_while(|&c| c == fc).count();
            in_fence = Some((fc, flen));
            if let Some(slot) = current_slot {
                seen_order[slot].2.push_str(line);
                seen_order[slot].2.push('\n');
            }
            continue;
        }

        let heading_visible = comment.is_none() && line.starts_with("## ");
        let visible = visible_contract_line(line, line_no, &mut comment);
        if let Some(rest) = visible.strip_prefix("## ").filter(|_| heading_visible) {
            let normalized = normalize_contract_heading(rest);
            if let Some(ci) = REQUIRED_CONTRACT_HEADINGS.iter().position(|&h| h == normalized) {
                if let Some(first_line) = first_seen[ci] {
                    errors.push(ContractError::DuplicateHeading {
                        heading: REQUIRED_CONTRACT_HEADINGS[ci],
                        first_line,
                        duplicate_line: line_no,
                    });
                    current_slot = None;
                } else {
                    first_seen[ci] = Some(line_no);
                    seen_order.push((ci, line_no, String::new()));
                    current_slot = Some(seen_order.len() - 1);
                }
            } else {
                current_slot = None;
            }
        } else if let Some(slot) = current_slot {
            seen_order[slot].2.push_str(&visible);
            seen_order[slot].2.push('\n');
        }
    }

    if let Some(line) = comment {
        errors.push(ContractError::UnterminatedHtmlComment { line });
    }
    for (i, &heading) in REQUIRED_CONTRACT_HEADINGS.iter().enumerate() {
        if first_seen[i].is_none() {
            errors.push(ContractError::MissingHeading { heading });
        }
    }
    for w in seen_order.windows(2) {
        if w[0].0 > w[1].0 {
            errors.push(ContractError::OutOfOrderHeading {
                heading: REQUIRED_CONTRACT_HEADINGS[w[0].0],
                expected_before: REQUIRED_CONTRACT_HEADINGS[w[1].0],
                line: w[0].1,
            });
        }
    }

    if !errors.is_empty() {
        return Err(errors);
    }
    Ok(ValidatedContract {
        sections: seen_order
            .into_iter()
            .map(|(ci, line, body)| ContractSection {
                heading: REQUIRED_CONTRACT_HEADINGS[ci],
                line,
                body: body.trim().to_string(),
            })
            .collect(),
    })
}

fn find_unfilled_placeholders(markdown: &str) -> Vec<(usize, String)> {
    const LITERAL_MARKERS: &[&str] = &[
        "<crate-name>", "<fpline-", "<S0 |", "<S2 subsystem",
        "<N.0>", "<M0..M6>", "<BD-nnn>", "<TBD>", "<TODO>", "<placeholder>",
    ];
    let mut found = Vec::new();
    let mut in_fence: Option<(char, usize)> = None;
    let mut comment = None;
    for (idx, raw_line) in markdown.lines().enumerate() {
        let line_no = idx + 1;
        let line = raw_line.trim_end_matches('\r');
        let trimmed = line.trim_start();
        if let Some((fc, flen)) = in_fence {
            let count = trimmed.chars().take_while(|&c| c == fc).count();
            if count >= flen && trimmed[count..].trim().is_empty() { in_fence = None; }
            continue;
        }
        if comment.is_none() && (trimmed.starts_with("```") || trimmed.starts_with("~~~")) {
            let fc = if trimmed.starts_with("```") { '`' } else { '~' };
            let flen = trimmed.chars().take_while(|&c| c == fc).count();
            in_fence = Some((fc, flen));
            continue;
        }
        let visible = visible_contract_line(line, line_no, &mut comment);
        let line = visible.as_ref();
        let mut line_hits: Vec<String> = Vec::new();
        let mut rest = line;
        while let Some(open) = rest.find('`') {
            rest = &rest[open + 1..];
            let Some(close) = rest.find('`') else { break; };
            let span = rest[..close].trim();
            if span.len() >= 3 && span.starts_with('<') && span.ends_with('>') {
                line_hits.push(span.to_string());
            }
            rest = &rest[close + 1..];
        }
        for marker in LITERAL_MARKERS {
            if line.contains(marker) && !line_hits.iter().any(|h| h.contains(marker)) {
                line_hits.push((*marker).to_string());
            }
        }
        for word in line.split(|c: char| !c.is_ascii_alphanumeric() && c != '_') {
            if matches!(word, "TBD" | "TODO" | "FIXME") && !line_hits.iter().any(|h| h == word) {
                line_hits.push(word.to_string());
            }
        }
        for h in line_hits {
            found.push((line_no, h));
        }
    }
    found
}

/// Validates headings and additionally checks that every section is non-empty,
/// `## Determinism class` names at least one §43.1 determinism class, and no
/// unfilled template placeholders remain.
pub fn validate_contract_filled(markdown: &str) -> Result<ValidatedContract, Vec<ContractError>> {
    let contract = validate_contract_headings(markdown)?;
    let mut errors = Vec::new();
    for (line, placeholder) in find_unfilled_placeholders(markdown) {
        errors.push(ContractError::UnfilledPlaceholder { line, placeholder });
    }
    for sec in &contract.sections {
        if sec.body.trim().is_empty() {
            errors.push(ContractError::EmptySection { heading: sec.heading, line: sec.line });
        } else if sec.heading == "determinism class"
            && !VALID_DETERMINISM_CLASSES.iter().any(|c| sec.body.contains(c))
        {
            errors.push(ContractError::InvalidDeterminismClass { line: sec.line });
        }
    }
    if errors.is_empty() { Ok(contract) } else { Err(errors) }
}

pub fn validate_contract_file(path: &Path, require_filled: bool) -> Result<ValidatedContract, Vec<ContractError>> {
    let text = fs::read_to_string(path).map_err(|e| {
        vec![ContractError::Io { path: path.display().to_string(), message: e.to_string() }]
    })?;
    if require_filled { validate_contract_filled(&text) } else { validate_contract_headings(&text) }
}

// ---------------------------------------------------------------------------
// Budget registry model (§42.2, §42.3, §42.4)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Layer { S0, R, K, E, V, H, U, T, Satellite }

impl Layer {
    pub const ALL: [Layer; 9] = [
        Self::S0, Self::R, Self::K, Self::E, Self::V, Self::H, Self::U, Self::T, Self::Satellite,
    ];
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "S0" => Some(Self::S0), "R" => Some(Self::R), "K" => Some(Self::K),
            "E" => Some(Self::E), "V" => Some(Self::V), "H" => Some(Self::H),
            "U" => Some(Self::U), "T" => Some(Self::T), "satellite" => Some(Self::Satellite),
            _ => None,
        }
    }
    pub fn as_str(self) -> &'static str {
        match self {
            Self::S0 => "S0", Self::R => "R", Self::K => "K", Self::E => "E",
            Self::V => "V", Self::H => "H", Self::U => "U", Self::T => "T",
            Self::Satellite => "satellite",
        }
    }
}
impl fmt::Display for Layer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { f.write_str(self.as_str()) }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Milestone { M0, M1, M2, M3, M4, M5, M6 }

impl Milestone {
    pub const ALL: [Milestone; 7] = [
        Self::M0, Self::M1, Self::M2, Self::M3, Self::M4, Self::M5, Self::M6,
    ];
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "M0" => Some(Self::M0), "M1" => Some(Self::M1), "M2" => Some(Self::M2),
            "M3" => Some(Self::M3), "M4" => Some(Self::M4), "M5" => Some(Self::M5),
            "M6" => Some(Self::M6), _ => None,
        }
    }
    pub fn as_str(self) -> &'static str {
        match self {
            Self::M0 => "M0", Self::M1 => "M1", Self::M2 => "M2", Self::M3 => "M3",
            Self::M4 => "M4", Self::M5 => "M5", Self::M6 => "M6",
        }
    }
}
impl fmt::Display for Milestone {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { f.write_str(self.as_str()) }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrateStatus { Active, Planned }

impl CrateStatus {
    pub fn parse(s: &str) -> Option<Self> {
        match s { "active" => Some(Self::Active), "planned" => Some(Self::Planned), _ => None }
    }
    #[allow(dead_code)]
    pub fn as_str(self) -> &'static str {
        match self { Self::Active => "active", Self::Planned => "planned" }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BudgetTargets {
    pub total_crates: usize,
    pub total_kloc_target: f64,
    pub ceiling_multiplier: f64,
    pub ceiling_kloc_target: f64,
    pub m0_first_ship_crates: usize,
    pub m0_full_budget_kloc_target: f64,
    pub m0_slice_kloc_target: f64,
    pub cx_crates: Vec<String>,
    pub cx_kloc_target: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BudgetRow {
    pub crate_name: String,
    pub layer: Layer,
    pub subsystem: String,
    pub main_deps: Vec<String>,
    pub kloc_target: f64,
    pub first_ship: Milestone,
    pub first_ship_slices: Vec<String>,
    pub status: CrateStatus,
    pub contract: Option<String>,
    pub budget_amend: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BudgetRegistry {
    pub schema: u64,
    pub targets: Option<BudgetTargets>,
    pub crates: Vec<BudgetRow>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BucketTotals { pub crates: usize, pub kloc_target: f64 }

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MilestoneTotals {
    pub crates: usize,
    pub kloc_target: f64,
    pub cumulative_kloc_target: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ComputedTotals {
    pub by_layer: BTreeMap<Layer, BucketTotals>,
    pub u_plus_t: BucketTotals,
    pub by_milestone: BTreeMap<Milestone, MilestoneTotals>,
    pub total_crates: usize,
    pub total_kloc_target: f64,
    pub cx_crates_count: usize,
    pub cx_kloc_target: f64,
}

impl BudgetRegistry {
    /// Look up a crate row by canonical name (for BD-003 and BD-006).
    #[allow(dead_code)]
    pub fn by_name(&self, name: &str) -> Option<&BudgetRow> {
        self.crates.iter().find(|r| r.crate_name == name)
    }
    /// Iterate over active crate rows (for BD-003 and BD-006).
    #[allow(dead_code)]
    pub fn active_crates(&self) -> impl Iterator<Item = &BudgetRow> {
        self.crates.iter().filter(|r| r.status == CrateStatus::Active)
    }
    /// Iterate over planned crate rows (for BD-003 and BD-006).
    #[allow(dead_code)]
    pub fn planned_crates(&self) -> impl Iterator<Item = &BudgetRow> {
        self.crates.iter().filter(|r| r.status == CrateStatus::Planned)
    }

    /// Recompute all §42.4 layer, milestone, cumulative, and Cx totals directly from `self.crates`.
    pub fn compute_totals(&self) -> ComputedTotals {
        let mut by_layer: BTreeMap<Layer, BucketTotals> = Layer::ALL
            .into_iter()
            .map(|l| (l, BucketTotals { crates: 0, kloc_target: 0.0 }))
            .collect();
        let mut m_cnt: BTreeMap<Milestone, usize> = Milestone::ALL.into_iter().map(|m| (m, 0)).collect();
        let mut m_kloc: BTreeMap<Milestone, f64> = Milestone::ALL.into_iter().map(|m| (m, 0.0)).collect();
        let (mut total_crates, mut total_kloc_target, mut cx_crates_count, mut cx_kloc_target) =
            (0usize, 0.0f64, 0usize, 0.0f64);

        for row in &self.crates {
            total_crates += 1;
            total_kloc_target += row.kloc_target;
            if let Some(b) = by_layer.get_mut(&row.layer) {
                b.crates += 1;
                b.kloc_target += row.kloc_target;
            }
            if let Some(c) = m_cnt.get_mut(&row.first_ship) { *c += 1; }
            if let Some(k) = m_kloc.get_mut(&row.first_ship) { *k += row.kloc_target; }
            if CX_CRATES.contains(&row.crate_name.as_str()) {
                cx_crates_count += 1;
                cx_kloc_target += row.kloc_target;
            }
        }
        let (u, t) = (by_layer[&Layer::U], by_layer[&Layer::T]);
        let u_plus_t = BucketTotals { crates: u.crates + t.crates, kloc_target: u.kloc_target + t.kloc_target };
        let mut by_milestone = BTreeMap::new();
        let mut cum = 0.0;
        for m in Milestone::ALL {
            let k = m_kloc[&m];
            cum += k;
            by_milestone.insert(m, MilestoneTotals { crates: m_cnt[&m], kloc_target: k, cumulative_kloc_target: cum });
        }
        ComputedTotals { by_layer, u_plus_t, by_milestone, total_crates, total_kloc_target, cx_crates_count, cx_kloc_target }
    }

    fn compute_plan_totals(&self, amendments: &[ApprovedBudgetAmendment]) -> ComputedTotals {
        if amendments.is_empty() {
            return self.compute_totals();
        }
        let mut plan = self.clone();
        for amendment in amendments {
            if let Some(row) = plan.crates.iter_mut().find(|row| row.crate_name == amendment.crate_name) {
                row.kloc_target = amendment.canonical_kloc;
            }
        }
        plan.compute_totals()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BudgetError { pub context: String, pub message: String }

impl BudgetError {
    fn new(context: impl Into<String>, message: impl Into<String>) -> Self {
        Self { context: context.into(), message: message.into() }
    }
}
impl fmt::Display for BudgetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { write!(f, "{}: {}", self.context, self.message) }
}

// ---------------------------------------------------------------------------
// Validation helpers over shared `crate::toml_lite` for registries/budgets.toml
// ---------------------------------------------------------------------------

pub(crate) fn is_valid_budget_amend_ref(s: &str) -> bool {
    s.strip_prefix("BUDGET-AMEND-")
        .is_some_and(|suf| !suf.is_empty() && suf.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'))
}

fn is_safe_relative_contract_path(s: &str) -> bool {
    let p = Path::new(s);
    !s.trim().is_empty()
        && !p.is_absolute()
        && p.components().all(|c| matches!(c, Component::Normal(_) | Component::CurDir))
}

fn check_allowed_keys(map: &BTreeMap<String, TomlValue>, allowed: &[&str], ctx: &str, errs: &mut Vec<BudgetError>) {
    for k in map.keys() {
        if !allowed.contains(&k.as_str()) {
            errs.push(BudgetError::new(ctx, format!("unknown key `{k}`")));
        }
    }
}

fn req_nonempty_str(map: &BTreeMap<String, TomlValue>, k: &str, ctx: &str, errs: &mut Vec<BudgetError>) -> String {
    match map.get(k).and_then(TomlValue::as_str) {
        Some(s) if !s.trim().is_empty() => s.to_owned(),
        _ => {
            errs.push(BudgetError::new(ctx, format!("missing or empty required string field `{k}`")));
            String::new()
        }
    }
}

fn req_nonempty_str_arr(map: &BTreeMap<String, TomlValue>, k: &str, ctx: &str, errs: &mut Vec<BudgetError>) -> Vec<String> {
    if let Some(items) = map.get(k).and_then(TomlValue::as_array) {
        let mut out = Vec::with_capacity(items.len());
        if !items.is_empty()
            && items.iter().all(|v| match v.as_str() {
                Some(s) if !s.trim().is_empty() => {
                    out.push(s.to_owned());
                    true
                }
                _ => false,
            })
        {
            return out;
        }
    }
    errs.push(BudgetError::new(ctx, format!("missing or empty required string-array field `{k}`")));
    Vec::new()
}

fn req_nonneg_f64(map: &BTreeMap<String, TomlValue>, k: &str, ctx: &str, errs: &mut Vec<BudgetError>) -> f64 {
    match map.get(k).and_then(TomlValue::as_f64) {
        Some(v) if v >= 0.0 => v,
        _ => {
            errs.push(BudgetError::new(ctx, format!("expected finite non-negative number for `{k}`")));
            0.0
        }
    }
}

pub(crate) fn checked_governing_loc(kloc: f64) -> Option<u64> {
    let loc = (kloc * 1000.0).round();
    // u64::MAX rounds up to 2^64 as f64, so that bound is exclusive.
    if (1.0..u64::MAX as f64).contains(&loc) { Some(loc as u64) } else { None }
}

/// Loads and structurally validates a `registries/budgets.toml` document from a TOML string.
pub fn load_budgets_from_str(toml_text: &str) -> Result<BudgetRegistry, Vec<BudgetError>> {
    let doc = toml_lite::parse(toml_text).map_err(|m| vec![BudgetError::new("toml", m)])?;
    let mut errors = Vec::new();

    let schema = match doc.root.get("schema") {
        Some(TomlValue::Int(1)) => 1u64,
        Some(other) => { errors.push(BudgetError::new("schema", format!("expected `schema = 1`, got {other:?}"))); 0 }
        None => { errors.push(BudgetError::new("schema", "missing required `schema = 1`")); 0 }
    };
    check_allowed_keys(&doc.root, &["schema", "targets", "crate"], "root", &mut errors);

    let targets = match doc.root.get("targets") {
        Some(TomlValue::Table(tf)) => {
            const TKEYS: &[&str] = &[
                "total_crates", "total_kloc_target", "ceiling_multiplier", "ceiling_kloc_target",
                "m0_first_ship_crates", "m0_full_budget_kloc_target", "m0_slice_kloc_target",
                "cx_crates", "cx_kloc_target",
            ];
            check_allowed_keys(tf, TKEYS, "[targets]", &mut errors);
            let req_u = |k: &str, errs: &mut Vec<BudgetError>| match tf.get(k) {
                Some(TomlValue::Int(v)) if *v >= 0 => *v as usize,
                _ => { errs.push(BudgetError::new(format!("[targets].{k}"), "expected non-negative integer")); 0 }
            };
            Some(BudgetTargets {
                total_crates: req_u("total_crates", &mut errors),
                total_kloc_target: req_nonneg_f64(tf, "total_kloc_target", "[targets]", &mut errors),
                ceiling_multiplier: req_nonneg_f64(tf, "ceiling_multiplier", "[targets]", &mut errors),
                ceiling_kloc_target: req_nonneg_f64(tf, "ceiling_kloc_target", "[targets]", &mut errors),
                m0_first_ship_crates: req_u("m0_first_ship_crates", &mut errors),
                m0_full_budget_kloc_target: req_nonneg_f64(tf, "m0_full_budget_kloc_target", "[targets]", &mut errors),
                m0_slice_kloc_target: req_nonneg_f64(tf, "m0_slice_kloc_target", "[targets]", &mut errors),
                cx_crates: req_nonempty_str_arr(tf, "cx_crates", "[targets]", &mut errors),
                cx_kloc_target: req_nonneg_f64(tf, "cx_kloc_target", "[targets]", &mut errors),
            })
        }
        Some(_) => {
            errors.push(BudgetError::new("[targets]", "expected `[targets]` table"));
            None
        }
        None => {
            errors.push(BudgetError::new("[targets]", "missing required `[targets]` table"));
            None
        }
    };

    const CKEYS: &[&str] = &[
        "crate", "layer", "subsystem", "main_deps", "kloc_target",
        "first_ship", "first_ship_slices", "status", "contract", "budget_amend",
    ];
    let crate_items: &[TomlValue] = match doc.root.get("crate") {
        Some(TomlValue::Array(items)) => items.as_slice(),
        Some(_) => {
            errors.push(BudgetError::new("crate", "expected `[[crate]]` array of tables"));
            &[]
        }
        None => &[],
    };
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut rows = Vec::with_capacity(crate_items.len());

    let mut total_governing_loc = 0u64;
    for (row_idx, item) in crate_items.iter().enumerate() {
        let Some(map) = item.as_table() else {
            errors.push(BudgetError::new(format!("crate[{row_idx}]"), "expected `[[crate]]` table"));
            continue;
        };
        let crate_name = match map.get("crate").and_then(TomlValue::as_str) {
            Some(s) if !s.trim().is_empty() => s.to_owned(),
            _ => {
                errors.push(BudgetError::new(format!("crate[{row_idx}]"), "missing or empty required field `crate`"));
                continue;
            }
        };
        check_allowed_keys(map, CKEYS, &crate_name, &mut errors);
        if !seen.insert(crate_name.clone()) {
            errors.push(BudgetError::new(&crate_name, format!("duplicate crate row `{crate_name}` (row {row_idx})")));
        }

        let layer = match map.get("layer").and_then(TomlValue::as_str) {
            Some(s) => Layer::parse(s).unwrap_or_else(|| {
                errors.push(BudgetError::new(&crate_name, format!("invalid `layer` = \"{s}\" (expected S0, R, K, E, V, H, U, T, or satellite)")));
                Layer::S0
            }),
            None => { errors.push(BudgetError::new(&crate_name, "missing required string field `layer`")); Layer::S0 }
        };
        let subsystem = req_nonempty_str(map, "subsystem", &crate_name, &mut errors);
        let main_deps = req_nonempty_str_arr(map, "main_deps", &crate_name, &mut errors);
        let kloc_target = match map.get("kloc_target") {
            Some(v) => match v.as_f64() {
                Some(n) => match checked_governing_loc(n) {
                    Some(loc) => {
                        match total_governing_loc.checked_add(loc) {
                            Some(total) => total_governing_loc = total,
                            None => errors.push(BudgetError::new(&crate_name, "total governing LOC overflows u64")),
                        }
                        n
                    }
                    None => { errors.push(BudgetError::new(&crate_name, format!("invalid `kloc_target` = {v:?} (must round to positive representable LOC)"))); 0.0 }
                },
                None => { errors.push(BudgetError::new(&crate_name, format!("invalid `kloc_target` = {v:?} (must be numeric)"))); 0.0 }
            },
            None => { errors.push(BudgetError::new(&crate_name, "missing required field `kloc_target`")); 0.0 }
        };
        let first_ship = match map.get("first_ship").and_then(TomlValue::as_str) {
            Some(s) => Milestone::parse(s).unwrap_or_else(|| {
                errors.push(BudgetError::new(&crate_name, format!("invalid `first_ship` = \"{s}\" (expected M0..M6)")));
                Milestone::M0
            }),
            None => { errors.push(BudgetError::new(&crate_name, "missing required field `first_ship` (expected M0..M6)")); Milestone::M0 }
        };
        let first_ship_slices = req_nonempty_str_arr(map, "first_ship_slices", &crate_name, &mut errors);
        let status = match map.get("status").and_then(TomlValue::as_str) {
            Some(s) => CrateStatus::parse(s).unwrap_or_else(|| {
                errors.push(BudgetError::new(&crate_name, format!("invalid `status` = \"{s}\" (expected `active` or `planned`)")));
                CrateStatus::Planned
            }),
            None => { errors.push(BudgetError::new(&crate_name, "missing required field `status` (expected `active` or `planned`)")); CrateStatus::Planned }
        };
        let contract = match map.get("contract") {
            Some(TomlValue::Str(s)) if is_safe_relative_contract_path(s) => Some(s.clone()),
            Some(TomlValue::Str(s)) => {
                errors.push(BudgetError::new(&crate_name, format!("invalid `contract` path \"{s}\" (must be a non-empty relative path without `..`)")));
                None
            }
            Some(_) => { errors.push(BudgetError::new(&crate_name, "`contract` must be a non-empty relative path string")); None }
            None => None,
        };
        if status == CrateStatus::Active && contract.is_none() {
            errors.push(BudgetError::new(&crate_name, "row with `status = \"active\"` is missing required `contract` path (L-5)"));
        }
        let budget_amend = match map.get("budget_amend") {
            Some(TomlValue::Str(s)) => {
                if !is_valid_budget_amend_ref(s) {
                    errors.push(BudgetError::new(&crate_name, format!("invalid `budget_amend` = \"{s}\" (expected `BUDGET-AMEND-<id>`)")));
                }
                Some(s.clone())
            }
            Some(_) => { errors.push(BudgetError::new(&crate_name, "`budget_amend` must be a string matching `BUDGET-AMEND-<id>`")); None }
            None => None,
        };

        rows.push(BudgetRow {
            crate_name, layer, subsystem, main_deps, kloc_target,
            first_ship, first_ship_slices, status, contract, budget_amend,
        });
    }

    if !errors.is_empty() { return Err(errors); }
    Ok(BudgetRegistry { schema, targets, crates: rows })
}

/// §42.4 counts a satellite once, in its own workspace. Include even a
/// planned row with a manifest so premature admission still fails.
pub(crate) fn satellite_members(repo_root: &Path, registry: &BudgetRegistry) -> Result<BTreeMap<String, Json>, String> {
    let mut found = BTreeMap::new();
    for row in registry.crates.iter().filter(|r| r.layer == Layer::Satellite) {
        let name = &row.crate_name;
        if !name.starts_with("fpline-") || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') {
            return Err(format!("invalid satellite crate name `{name}`"));
        }
        let manifest = repo_root.join("satellites").join(name).join("Cargo.toml");
        if manifest.try_exists().map_err(|e| e.to_string())? {
            found.insert(name.clone(), crate::profile_activation::locked_satellite(repo_root, name)?);
        }
    }
    Ok(found)
}

fn workspace_members(repo_root: &Path, registry: &BudgetRegistry) -> Result<LockedWorkspaceMetadata, Vec<BudgetError>> {
    let fail = |error| vec![BudgetError::new("Cargo.toml", error)];
    let mut members = load_locked_workspace_metadata(repo_root).map_err(fail)?;
    for name in members.package_names() {
        if registry.by_name(name).is_some_and(|r| r.layer == Layer::Satellite) {
            return Err(fail(format!("satellite `{name}` belongs to the main workspace")));
        }
    }
    for (name, package) in satellite_members(repo_root, registry).map_err(fail)? {
        members.include_satellite(&name, package).map_err(fail)?;
    }
    Ok(members)
}

fn active_contract_path(
    row: &BudgetRow, repo_root: &Path, workspace: &LockedWorkspaceMetadata,
) -> Result<PathBuf, BudgetError> {
    let fail = |message: String| BudgetError::new(&row.crate_name, message);
    let rel = row.contract.as_deref().filter(|path| is_safe_relative_contract_path(path))
        .ok_or_else(|| fail("active crate missing a safe relative contract path".into()))?;
    let package = workspace.package(&row.crate_name).ok_or_else(|| {
        fail(format!("active crate `{}` absent from Cargo.toml [workspace].members", row.crate_name))
    })?;
    let manifest = package.get("manifest_path").and_then(Json::as_str).filter(|path| Path::new(path).is_absolute())
        .ok_or_else(|| fail("locked Cargo metadata has no absolute member manifest path".into()))?;
    let root = repo_root.canonicalize().map_err(|error| fail(format!("workspace root: {error}")))?;
    let manifest = crate::rust_scan::resolve_contained_path(&root, Path::new(manifest)).map_err(fail)?;
    let member = manifest.parent().ok_or_else(|| fail("member manifest has no directory".into()))?;
    let expected = member.join("CONTRACT.md");
    let registered = root.join(rel);
    if registered != expected {
        return Err(fail(format!(
            "active crate contract must be its workspace member CONTRACT.md (expected `{}`, found `{rel}`)",
            expected.strip_prefix(&root).unwrap_or(&expected).display(),
        )));
    }
    let resolved = crate::rust_scan::resolve_contained_path(member, &registered).map_err(fail)?;
    if resolved != expected {
        return Err(fail(format!("active crate contract `{rel}` is a filesystem alias")));
    }
    Ok(resolved)
}

fn active_contract_errors(
    registry: &BudgetRegistry, repo_root: &Path, workspace: &LockedWorkspaceMetadata,
) -> Vec<BudgetError> {
    let mut errors = Vec::new();
    for row in registry.active_crates() {
        let path = match active_contract_path(row, repo_root, workspace) {
            Ok(path) => path,
            Err(error) => { errors.push(error); continue; }
        };
        if let Err(contract_errors) = validate_contract_file(&path, true) {
            errors.extend(contract_errors.into_iter().map(|error| {
                BudgetError::new(&row.crate_name, error.to_string())
            }));
        }
    }
    errors
}

/// Checks each active row's filled contract at the directory of its locked Cargo workspace member.
pub fn verify_active_contracts(registry: &BudgetRegistry, repo_root: &Path) -> Result<(), Vec<BudgetError>> {
    if registry.active_crates().next().is_none() { return Ok(()); }
    let errors = active_contract_errors(registry, repo_root, &workspace_members(repo_root, registry)?);
    if errors.is_empty() { Ok(()) } else { Err(errors) }
}

#[cfg(test)]
fn load_workspace_member_names(repo_root: &Path, registry: &BudgetRegistry) -> Result<BTreeSet<String>, Vec<BudgetError>> {
    Ok(workspace_members(repo_root, registry)?.package_names().cloned().collect())
}

/// Enforces the three-part BD-002 active-set invariant (§42.3, §42.4, L-5):
/// 1. `active + planned == 75`;
/// 2. active rows equal the disjoint union of locked workspace members, including satellites;
/// 3. every active crate has a filled ten-section `CONTRACT.md` on disk (L-5).
pub fn verify_active_set_invariant(registry: &BudgetRegistry, repo_root: &Path) -> Result<(), Vec<BudgetError>> {
    let mut errors = Vec::new();
    let active_count = registry.active_crates().count();
    let planned_count = registry.planned_crates().count();
    if active_count + planned_count != 75 {
        errors.push(BudgetError::new(
            "active_set",
            format!("active ({active_count}) + planned ({planned_count}) = {}, expected 75", active_count + planned_count),
        ));
    }
    match workspace_members(repo_root, registry) {
        Ok(workspace) => {
            let active_set: BTreeSet<String> = registry.active_crates().map(|row| row.crate_name.clone()).collect();
            for missing in workspace.package_names().filter(|name| !active_set.contains(*name)) {
                errors.push(BudgetError::new(
                    missing,
                    format!("workspace member `{missing}` in Cargo.toml is not `status = \"active\"` in budgets.toml"),
                ));
            }
            errors.extend(active_contract_errors(registry, repo_root, &workspace));
        }
        Err(workspace_errors) => errors.extend(workspace_errors),
    }
    if errors.is_empty() { Ok(()) } else { Err(errors) }
}

/// Loads `registries/budgets.toml` from `path` and, if `repo_root` is provided, verifies
/// every `status = "active"` row's `CONTRACT.md` on disk.
pub fn load_budgets_from_path(path: &Path, repo_root: Option<&Path>) -> Result<BudgetRegistry, Vec<BudgetError>> {
    let text = fs::read_to_string(path).map_err(|e| {
        vec![BudgetError::new(path.display().to_string(), format!("failed to read file: {e}"))]
    })?;
    let registry = load_budgets_from_str(&text)?;
    if let Some(root) = repo_root {
        verify_active_contracts(&registry, root)?;
    }
    Ok(registry)
}

// ---------------------------------------------------------------------------
// §42.3 Markdown table parser & cell-by-cell reconciler
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub struct CanonicalMapRow {
    pub crate_name: String,
    pub layer: Layer,
    pub subsystem: String,
    pub main_deps: Vec<String>,
    pub kloc_target: f64,
    pub first_ship: Milestone,
    pub first_ship_slices: Vec<String>,
}

fn split_outside_parens(s: &str, sep: char) -> Vec<String> {
    let (mut out, mut buf, mut depth) = (Vec::new(), String::new(), 0usize);
    for ch in s.chars() {
        match ch {
            '(' => { depth += 1; buf.push(ch); }
            ')' => { depth = depth.saturating_sub(1); buf.push(ch); }
            c if c == sep && depth == 0 => {
                if !buf.trim().is_empty() { out.push(buf.trim().to_string()); }
                buf.clear();
            }
            _ => buf.push(ch),
        }
    }
    if !buf.trim().is_empty() { out.push(buf.trim().to_string()); }
    out
}

fn parse_map_deps_cell(cell: &str) -> Vec<String> {
    let mut res = Vec::new();
    for semi in split_outside_parens(cell, ';') {
        let parts = split_outside_parens(&semi, ',');
        let prose = parts.len() > 1
            && parts[1..].iter().any(|p| p.starts_with("and ") || p.starts_with("behind ") || p.contains(" and "));
        if prose { res.push(semi); } else { res.extend(parts); }
    }
    res
}

fn parse_map_slices_cell(cell: &str) -> Vec<String> {
    let mut merged: Vec<String> = Vec::new();
    for p in split_outside_parens(cell, ',') {
        let b = p.as_bytes();
        let is_m = (b.len() >= 2 && b[0] == b'M' && (b'0'..=b'6').contains(&b[1])) || p.starts_with("profile M");
        if !merged.is_empty() && !is_m {
            if let Some(last) = merged.last_mut() { last.push_str(", "); last.push_str(&p); }
        } else {
            merged.push(p);
        }
    }
    merged
}

/// Parses the pinned §42.3 Markdown table (`data/golden/bd-002/crate-map-42.3.md`).
pub fn parse_crate_map_markdown(md: &str) -> Result<Vec<CanonicalMapRow>, String> {
    let table_lines: Vec<&str> = md.lines().map(|l| l.trim_end_matches('\r')).filter(|l| l.starts_with('|')).collect();
    if table_lines.len() < 3 { return Err("crate-map markdown has fewer than 3 table lines".to_string()); }
    let mut rows = Vec::with_capacity(table_lines.len() - 2);
    for (idx, line) in table_lines.iter().skip(2).enumerate() {
        let cols: Vec<&str> = line.trim().trim_start_matches('|').trim_end_matches('|').split('|').map(str::trim).collect();
        if cols.len() != 6 { return Err(format!("crate-map row {} has {} columns (expected 6)", idx + 1, cols.len())); }
        let crate_name = cols[0].strip_prefix('`').and_then(|s| s.strip_suffix('`'))
            .ok_or_else(|| format!("crate-map row {} crate cell not backticked: {}", idx + 1, cols[0]))?.to_string();
        let layer = Layer::parse(cols[1]).ok_or_else(|| format!("crate-map {crate_name}: invalid layer `{}`", cols[1]))?;
        let kloc_target: f64 = cols[4].parse().map_err(|_| format!("crate-map {crate_name}: invalid kLOC `{}`", cols[4]))?;
        let first_ship = cols[5].get(0..2).and_then(Milestone::parse)
            .ok_or_else(|| format!("crate-map {crate_name}: invalid milestone `{}`", cols[5]))?;
        rows.push(CanonicalMapRow {
            crate_name, layer, subsystem: cols[2].to_string(), main_deps: parse_map_deps_cell(cols[3]),
            kloc_target, first_ship, first_ship_slices: parse_map_slices_cell(cols[5]),
        });
    }
    Ok(rows)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReconcileError { pub crate_name: String, pub cell: String, pub message: String }

impl fmt::Display for ReconcileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "row `{}` cell `{}`: {}", self.crate_name, self.cell, self.message)
    }
}

#[derive(Debug, PartialEq)]
struct ApprovedBudgetAmendment {
    crate_name: String,
    adr: String,
    canonical_kloc: f64,
    governing_kloc: f64,
}

fn verify_budget_amendment(
    row: &BudgetRow,
    canonical_kloc: f64,
    repo_root: &Path,
) -> Result<ApprovedBudgetAmendment, String> {
    let reference = row.budget_amend.as_deref().filter(|reference| is_valid_budget_amend_ref(reference))
        .ok_or("a changed canonical target requires a valid `budget_amend` reference")?;
    let adr_dir = crate::rust_scan::resolve_contained_path(repo_root, &repo_root.join("docs/adr"))?;
    let path = adr_dir.join(format!("{reference}.md"));
    let markdown = read_contained_adr(&adr_dir, &path)?
        .ok_or_else(|| format!("ADR {} is not a regular file", path.display()))?;
    let adr = parse_budget_amend_adr(&markdown, &path)
        .ok_or_else(|| format!("ADR `{reference}` has missing or ambiguous amendment metadata"))?;
    if adr.record_id != reference {
        return Err(format!("ADR `{reference}` Record ID is `{}`", adr.record_id));
    }
    if !adr.status.eq_ignore_ascii_case("approved") {
        return Err(format!("ADR `{reference}` must have Status `approved`, observed `{}`", adr.status));
    }
    if adr.crate_name != row.crate_name {
        return Err(format!("ADR `{reference}` Crate is `{}`, expected `{}`", adr.crate_name, row.crate_name));
    }
    if adr.current_kloc != Some(canonical_kloc) {
        return Err(format!("ADR `{reference}` Current kLOC must equal canonical {canonical_kloc}, observed {:?}", adr.current_kloc));
    }
    if adr.proposed_kloc != Some(row.kloc_target) {
        return Err(format!("ADR `{reference}` Proposed kLOC must equal registry {}, observed {:?}", row.kloc_target, adr.proposed_kloc));
    }
    Ok(ApprovedBudgetAmendment {
        crate_name: row.crate_name.clone(),
        adr: reference.to_string(),
        canonical_kloc,
        governing_kloc: row.kloc_target,
    })
}

/// Reconciles every row of `registry` cell by cell (`crate`, `layer`, `subsystem`, `main_deps`,
/// `kloc_target`, `first_ship`, `first_ship_slices`) against the parsed §42.3 Markdown table.
fn reconcile_against_crate_map(
    registry: &BudgetRegistry,
    crate_map_md: &str,
    require_exact_75: bool,
    repo_root: &Path,
) -> Result<Vec<ApprovedBudgetAmendment>, Vec<ReconcileError>> {
    let canonical = parse_crate_map_markdown(crate_map_md).map_err(|msg| {
        vec![ReconcileError { crate_name: "<crate-map>".to_string(), cell: "table".to_string(), message: msg }]
    })?;
    let mut errors = Vec::new();
    let mut amendments = Vec::new();
    let canon_by_name: BTreeMap<&str, &CanonicalMapRow> = canonical.iter().map(|r| (r.crate_name.as_str(), r)).collect();
    let reg_by_name: BTreeMap<&str, &BudgetRow> = registry.crates.iter().map(|r| (r.crate_name.as_str(), r)).collect();

    for (pos, row) in registry.crates.iter().enumerate() {
        if !canon_by_name.contains_key(row.crate_name.as_str()) {
            let has_amend = row.budget_amend.as_deref().is_some_and(is_valid_budget_amend_ref);
            if !has_amend {
                errors.push(ReconcileError {
                    crate_name: row.crate_name.clone(), cell: "crate".to_string(),
                    message: format!("undeclared crate at row index {pos} is not in §42.3 and carries no valid BUDGET-AMEND reference (L-7)"),
                });
            } else if require_exact_75 {
                errors.push(ReconcileError {
                    crate_name: row.crate_name.clone(), cell: "crate".to_string(),
                    message: format!("extra crate at row index {pos} exceeds canonical 75-row §42.3 table"),
                });
            }
        }
    }

    let push_err = |errs: &mut Vec<ReconcileError>, name: &str, cell: &str, msg: String| {
        errs.push(ReconcileError { crate_name: name.to_string(), cell: cell.to_string(), message: msg });
    };
    for exp in &canonical {
        let Some(act) = reg_by_name.get(exp.crate_name.as_str()) else {
            push_err(&mut errors, &exp.crate_name, "crate", "missing canonical §42.3 crate row".to_string());
            continue;
        };
        if act.layer != exp.layer {
            push_err(&mut errors, &exp.crate_name, "layer", format!("expected `{}`, observed `{}`", exp.layer, act.layer));
        }
        if act.subsystem != exp.subsystem {
            push_err(&mut errors, &exp.crate_name, "subsystem", format!("expected {:?}, observed {:?}", exp.subsystem, act.subsystem));
        }
        if act.main_deps != exp.main_deps {
            push_err(&mut errors, &exp.crate_name, "main_deps", format!("expected {:?}, observed {:?}", exp.main_deps, act.main_deps));
        }
        if act.kloc_target != exp.kloc_target {
            match verify_budget_amendment(act, exp.kloc_target, repo_root) {
                Ok(amendment) => amendments.push(amendment),
                Err(error) => push_err(&mut errors, &exp.crate_name, "kloc_target",
                    format!("expected {}, observed {}: {error}", exp.kloc_target, act.kloc_target)),
            }
        }
        if act.first_ship != exp.first_ship {
            push_err(&mut errors, &exp.crate_name, "first_ship", format!("expected `{}`, observed `{}`", exp.first_ship, act.first_ship));
        }
        if act.first_ship_slices != exp.first_ship_slices {
            push_err(&mut errors, &exp.crate_name, "first_ship_slices", format!("expected {:?}, observed {:?}", exp.first_ship_slices, act.first_ship_slices));
        }
    }
    if errors.is_empty() { Ok(amendments) } else { Err(errors) }
}

// ---------------------------------------------------------------------------
// §42.4 golden totals verifier (via shared `crate::json`)
// ---------------------------------------------------------------------------

fn check_u(errs: &mut Vec<String>, label: &str, act: usize, exp: Option<usize>) {
    if exp != Some(act) { errs.push(format!("{label} mismatch: expected {exp:?}, computed {act}")); }
}

fn check_f(errs: &mut Vec<String>, label: &str, act: f64, exp: Option<f64>) {
    if !exp.is_some_and(|e| (act - e).abs() <= 1e-9) {
        errs.push(format!("{label} mismatch: expected {exp:?}, computed {act:.2}"));
    }
}

/// Parses a `blake3:<64-hex>  <rel-path>` manifest (e.g. `data/golden/bd-002/digests.blake3`)
/// and verifies every pinned file under `repo_root` against its BLAKE3 digest.
pub fn verify_digests_manifest(repo_root: &Path, digests_path: &Path) -> Result<usize, Vec<String>> {
    let text = fs::read_to_string(digests_path)
        .map_err(|e| vec![format!("failed to read digests manifest `{}`: {e}", digests_path.display())])?;
    let mut errs = Vec::new();
    let mut count = 0usize;
    for (idx, raw) in text.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') { continue; }
        let Some((digest_field, rel_raw)) = line.split_once(char::is_whitespace) else {
            errs.push(format!("{}:{}: malformed digest line `{line}`", digests_path.display(), idx + 1));
            continue;
        };
        let rel = rel_raw.trim();
        let Some(exp_hex) = digest_field.strip_prefix("blake3:") else {
            errs.push(format!("{}:{}: expected `blake3:` prefix, got `{digest_field}`", digests_path.display(), idx + 1));
            continue;
        };
        if exp_hex.len() != 64 || !exp_hex.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) || rel.is_empty() {
            errs.push(format!("{}:{}: invalid digest/path entry `{line}`", digests_path.display(), idx + 1));
            continue;
        }
        count += 1;
        if !is_safe_relative_contract_path(rel) {
            errs.push(format!("unsafe pinned path `{rel}`"));
            continue;
        }
        let path = match crate::rust_scan::resolve_contained_path(repo_root, &repo_root.join(rel)) {
            Ok(path) => path,
            Err(error) => { errs.push(error); continue; }
        };
        match fs::read(path) {
            Ok(bytes) => {
                let got_hex = blake3_hex(&bytes);
                if got_hex != exp_hex {
                    errs.push(format!(
                        "digests pin mismatch for `{rel}`: expected `blake3:{exp_hex}`, observed `blake3:{got_hex}`"
                    ));
                }
            }
            Err(e) => errs.push(format!("failed to read pinned file `{rel}`: {e}")),
        }
    }
    if count == 0 && errs.is_empty() {
        errs.push(format!("digests manifest `{}` contains zero entries", digests_path.display()));
    }
    if errs.is_empty() { Ok(count) } else { Err(errs) }
}

/// Verifies recomputed `ComputedTotals` (and required `[targets]` metadata + golden BLAKE3 pin)
/// against `data/golden/bd-002/totals-42.4.json`.
pub fn verify_totals_against_golden(
    totals: &ComputedTotals,
    targets: Option<&BudgetTargets>,
    observed_crate_map_blake3: Option<&str>,
    totals_json: &str,
) -> Result<(), Vec<String>> {
    let doc = json::parse(totals_json).map_err(|e| vec![format!("totals-42.4.json parse error: {e}")])?;
    let Some(root) = doc.as_object() else { return Err(vec!["totals-42.4.json root must be an object".to_string()]); };
    let mut errs = Vec::new();

    if let Some(obs_b3) = observed_crate_map_blake3 {
        let exp_b3 = root.get("crate_map_blake3").and_then(Json::as_str).unwrap_or("");
        let want = format!("blake3:{obs_b3}");
        if exp_b3 != want {
            errs.push(format!("totals-42.4.json crate_map_blake3 mismatch: golden `{exp_b3}`, actual `{want}`"));
        }
    }

    if let Some(bl) = root.get("by_layer").and_then(Json::as_object) {
        let (mut lc, mut lk) = (0usize, 0.0f64);
        for layer in Layer::ALL {
            let k = layer.as_str();
            let act = totals.by_layer[&layer];
            lc += act.crates;
            lk += act.kloc_target;
            if let Some(e) = bl.get(k).and_then(Json::as_object) {
                check_u(&mut errs, &format!("by_layer.{k}.crates"), act.crates, e.get("crates").and_then(Json::as_usize));
                check_f(&mut errs, &format!("by_layer.{k}.kloc_target"), act.kloc_target, e.get("kloc_target").and_then(Json::as_f64));
            } else { errs.push(format!("totals-42.4.json missing by_layer.{k}")); }
        }
        if let Some(ut) = bl.get("U+T").and_then(Json::as_object) {
            check_u(&mut errs, "by_layer.U+T.crates", totals.u_plus_t.crates, ut.get("crates").and_then(Json::as_usize));
            check_f(&mut errs, "by_layer.U+T.kloc_target", totals.u_plus_t.kloc_target, ut.get("kloc_target").and_then(Json::as_f64));
        } else { errs.push("totals-42.4.json missing by_layer.U+T".to_string()); }
        if lc != totals.total_crates || (lk - totals.total_kloc_target).abs() > 1e-9 {
            errs.push(format!("layer sum ({lc}/{lk:.1}) != grand total ({}/{:.1})", totals.total_crates, totals.total_kloc_target));
        }
        if let Some(tot) = bl.get("total").and_then(Json::as_object) {
            check_u(&mut errs, "by_layer.total.crates", totals.total_crates, tot.get("crates").and_then(Json::as_usize));
            check_f(&mut errs, "by_layer.total.kloc_target", totals.total_kloc_target, tot.get("kloc_target").and_then(Json::as_f64));
        } else { errs.push("totals-42.4.json missing by_layer.total".to_string()); }
    } else { errs.push("totals-42.4.json missing `by_layer`".to_string()); }

    if let Some(bm) = root.get("by_first_ship_milestone").and_then(Json::as_object) {
        for m in Milestone::ALL {
            let k = m.as_str();
            let act = totals.by_milestone[&m];
            if let Some(e) = bm.get(k).and_then(Json::as_object) {
                check_u(&mut errs, &format!("by_milestone.{k}.crates"), act.crates, e.get("crates").and_then(Json::as_usize));
                check_f(&mut errs, &format!("by_milestone.{k}.kloc_target"), act.kloc_target, e.get("kloc_target").and_then(Json::as_f64));
                check_f(&mut errs, &format!("by_milestone.{k}.cumulative"), act.cumulative_kloc_target, e.get("cumulative_kloc_target").and_then(Json::as_f64));
            } else { errs.push(format!("totals-42.4.json missing by_first_ship_milestone.{k}")); }
        }
    } else { errs.push("totals-42.4.json missing `by_first_ship_milestone`".to_string()); }

    if let Some(to) = root.get("targets").and_then(Json::as_object) {
        check_u(&mut errs, "cx_crates_count", totals.cx_crates_count, to.get("cx_crates_count").and_then(Json::as_usize));
        check_f(&mut errs, "cx_kloc_target", totals.cx_kloc_target, to.get("cx_kloc_target").and_then(Json::as_f64));
        if let Some(rt) = targets {
            check_u(&mut errs, "[targets].total_crates", rt.total_crates, Some(totals.total_crates));
            check_f(&mut errs, "[targets].total_kloc_target", rt.total_kloc_target, to.get("total_kloc_target").and_then(Json::as_f64));
            check_f(&mut errs, "[targets].ceiling_multiplier", rt.ceiling_multiplier, to.get("ceiling_multiplier").and_then(Json::as_f64));
            check_f(&mut errs, "[targets].ceiling_kloc_target", rt.ceiling_kloc_target, to.get("ceiling_kloc_target").and_then(Json::as_f64));
            check_u(&mut errs, "[targets].m0_first_ship_crates", rt.m0_first_ship_crates, to.get("m0_first_ship_crates").and_then(Json::as_usize));
            check_f(&mut errs, "[targets].m0_full_budget_kloc_target", rt.m0_full_budget_kloc_target, to.get("m0_full_budget_kloc_target").and_then(Json::as_f64));
            check_f(&mut errs, "[targets].m0_slice_kloc_target", rt.m0_slice_kloc_target, to.get("m0_slice_kloc_target").and_then(Json::as_f64));
            check_f(&mut errs, "[targets].cx_kloc_target", rt.cx_kloc_target, to.get("cx_kloc_target").and_then(Json::as_f64));
            if let Some(arr) = to.get("cx_crates").and_then(Json::as_array) {
                let exp_cx: Vec<&str> = arr.iter().filter_map(Json::as_str).collect();
                if exp_cx.len() != arr.len() {
                    errs.push("totals-42.4.json `targets.cx_crates` must contain only strings".to_string());
                }
                let got_cx: Vec<&str> = rt.cx_crates.iter().map(String::as_str).collect();
                if got_cx != exp_cx { errs.push(format!("[targets].cx_crates mismatch: expected {exp_cx:?}, got {got_cx:?}")); }
            } else {
                errs.push("totals-42.4.json missing required `targets.cx_crates` array".to_string());
            }
        } else {
            errs.push("registries/budgets.toml missing required `[targets]` table".to_string());
        }
    } else { errs.push("totals-42.4.json missing `targets`".to_string()); }

    if errs.is_empty() { Ok(()) } else { Err(errs) }
}

// ---------------------------------------------------------------------------
// CLI subcommands: `check-contract` and `check-budgets`
// ---------------------------------------------------------------------------

/// Resolves default targets for no-argument `xtask check-contract`: the template plus every
/// active crate's `CONTRACT.md` from `budgets_path`. Fails closed if `budgets_path` cannot be
/// loaded or validated, or if any active crate lacks a `contract` path.
pub fn resolve_default_contract_targets(
    budgets_path: &Path,
    template_path: &Path,
    require_filled: bool,
) -> Result<Vec<(PathBuf, bool)>, Vec<String>> {
    let reg = load_budgets_from_path(budgets_path, None)
        .map_err(|errs| errs.into_iter().map(|e| e.to_string()).collect::<Vec<_>>())?;
    let mut list = vec![(template_path.to_path_buf(), require_filled)];
    if reg.active_crates().next().is_some() {
        let root = Path::new(".");
        let workspace = workspace_members(root, &reg)
            .map_err(|errors| errors.into_iter().map(|error| error.to_string()).collect::<Vec<_>>())?;
        for row in reg.active_crates() {
            let contract = active_contract_path(row, root, &workspace)
                .map_err(|error| vec![error.to_string()])?;
            list.push((contract, true));
        }
    }
    Ok(list)
}

pub fn run_check_contract(args: &[String]) -> ExitCode {
    let (mut require_filled, mut json_out) = (false, false);
    let mut budgets_path = PathBuf::from("registries/budgets.toml");
    let mut template_path = PathBuf::from("docs/templates/CONTRACT.md");
    let mut paths: Vec<PathBuf> = Vec::new();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--filled" | "--strict" => require_filled = true,
            "--json" => json_out = true,
            "--budgets" => match next_arg_path("check-contract", args, &mut i, "--budgets") { Ok(p) => budgets_path = p, Err(c) => return c },
            "--template" => match next_arg_path("check-contract", args, &mut i, "--template") { Ok(p) => template_path = p, Err(c) => return c },
            "-h" | "--help" => {
                eprintln!("Usage: cargo run -p xtask -- check-contract [--filled] [--json] [--budgets <p>] [--template <p>] [<path>...]");
                return ExitCode::SUCCESS;
            }
            f if f.starts_with('-') => { eprintln!("check-contract: unknown option `{f}`"); return ExitCode::from(2); }
            p => paths.push(PathBuf::from(p)),
        }
        i += 1;
    }
    let targets: Vec<(PathBuf, bool)> = if paths.is_empty() {
        match resolve_default_contract_targets(&budgets_path, &template_path, require_filled) {
            Ok(list) => list,
            Err(errs) => {
                if json_out {
                    let es: Vec<String> = errs.iter().map(|e| json_escape(e)).collect();
                    println!(
                        "{{\"check\":\"check-contract\",\"verdict\":\"FAIL\",\"files\":[{{\"path\":{},\"verdict\":\"FAIL\",\"sections\":0,\"errors\":[{}]}}]}}",
                        json_escape(&budgets_path.display().to_string()),
                        es.join(",")
                    );
                } else {
                    eprintln!("FAIL check-contract: failed to load budgets `{}`", budgets_path.display());
                    for e in errs { eprintln!("  - {e}"); }
                }
                return ExitCode::from(1);
            }
        }
    } else {
        paths.into_iter().map(|p| (p, require_filled)).collect()
    };

    let (mut all_ok, mut json_entries) = (true, Vec::new());
    for (path, filled) in &targets {
        match validate_contract_file(path, *filled) {
            Ok(valid) => {
                if json_out {
                    json_entries.push(format!(
                        "{{\"path\":{},\"verdict\":\"PASS\",\"sections\":{},\"errors\":[]}}",
                        json_escape(&path.display().to_string()), valid.sections.len()
                    ));
                } else {
                    println!("PASS check-contract: {} ({} §0.2 headings verified)", path.display(), valid.sections.len());
                }
            }
            Err(errs) => {
                all_ok = false;
                if json_out {
                    let es: Vec<String> = errs.iter().map(|e| json_escape(&e.to_string())).collect();
                    json_entries.push(format!(
                        "{{\"path\":{},\"verdict\":\"FAIL\",\"sections\":0,\"errors\":[{}]}}",
                        json_escape(&path.display().to_string()), es.join(",")
                    ));
                } else {
                    eprintln!("FAIL check-contract: {}", path.display());
                    for e in errs { eprintln!("  - {e}"); }
                }
            }
        }
    }
    if json_out {
        println!(
            "{{\"check\":\"check-contract\",\"verdict\":\"{}\",\"files\":[{}]}}",
            if all_ok { "PASS" } else { "FAIL" }, json_entries.join(",")
        );
    }
    if all_ok { ExitCode::SUCCESS } else { ExitCode::from(1) }
}

fn next_arg_path(cmd: &str, args: &[String], i: &mut usize, flag: &str) -> Result<PathBuf, ExitCode> {
    *i += 1;
    args.get(*i).map(PathBuf::from).ok_or_else(|| {
        eprintln!("{cmd}: {flag} requires a path");
        ExitCode::from(2)
    })
}

pub fn run_check_budgets(args: &[String]) -> ExitCode {
    let mut budgets_path = PathBuf::from("registries/budgets.toml");
    let mut golden_map_path = PathBuf::from("data/golden/bd-002/crate-map-42.3.md");
    let mut golden_totals_path = PathBuf::from("data/golden/bd-002/totals-42.4.json");
    let mut digests_path = PathBuf::from("data/golden/bd-002/digests.blake3");
    let mut repo_root = PathBuf::from(".");
    let (mut json_out, mut verify_pin, mut check_active) = (false, true, true);

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--budgets" => match next_arg_path("check-budgets", args, &mut i, "--budgets") { Ok(p) => budgets_path = p, Err(c) => return c },
            "--golden-map" => match next_arg_path("check-budgets", args, &mut i, "--golden-map") { Ok(p) => golden_map_path = p, Err(c) => return c },
            "--golden-totals" => match next_arg_path("check-budgets", args, &mut i, "--golden-totals") { Ok(p) => golden_totals_path = p, Err(c) => return c },
            "--digests" => match next_arg_path("check-budgets", args, &mut i, "--digests") { Ok(p) => digests_path = p, Err(c) => return c },
            "--repo-root" => match next_arg_path("check-budgets", args, &mut i, "--repo-root") { Ok(p) => repo_root = p, Err(c) => return c },
            "--no-pin-check" => verify_pin = false,
            "--no-contract-files" => check_active = false,
            "--json" => json_out = true,
            "--hash" => match next_arg_path("check-budgets", args, &mut i, "--hash") {
                Ok(p) => match fs::read(&p) {
                    Ok(b) => { println!("blake3:{}", blake3_hex(&b)); return ExitCode::SUCCESS; }
                    Err(e) => { eprintln!("check-budgets: failed to read `{}`: {e}", p.display()); return ExitCode::from(1); }
                },
                Err(c) => return c,
            },
            "-h" | "--help" => {
                eprintln!("Usage: cargo run -p xtask -- check-budgets [--budgets <p>] [--golden-map <p>] [--golden-totals <p>] [--digests <p>] [--repo-root <p>] [--no-pin-check] [--no-contract-files] [--json] [--hash <p>]");
                return ExitCode::SUCCESS;
            }
            other => { eprintln!("check-budgets: unknown argument `{other}`"); return ExitCode::from(2); }
        }
        i += 1;
    }

    let mut errors: Vec<String> = Vec::new();
    let registry = match load_budgets_from_path(&budgets_path, None) {
        Ok(reg) => reg,
        Err(errs) => {
            errors.extend(errs.into_iter().map(|e| e.to_string()));
            return emit_budgets_result(json_out, &budgets_path, None, &[], &errors);
        }
    };

    if check_active && let Err(active_errs) = verify_active_set_invariant(&registry, &repo_root) {
        errors.extend(active_errs.into_iter().map(|e| e.to_string()));
    }

    if verify_pin && let Err(dig_errs) = verify_digests_manifest(&repo_root, &digests_path) {
        errors.extend(dig_errs);
    }

    let map_bytes = match fs::read(&golden_map_path) {
        Ok(b) => b,
        Err(e) => {
            errors.push(format!("failed to read golden crate map `{}`: {e}", golden_map_path.display()));
            return emit_budgets_result(json_out, &budgets_path, None, &[], &errors);
        }
    };
    let map_digest = blake3_hex(&map_bytes);
    if verify_pin && map_digest != PINNED_CRATE_MAP_BLAKE3 {
        errors.push(format!(
            "golden crate-map BLAKE3 pin mismatch for `{}`: expected `blake3:{PINNED_CRATE_MAP_BLAKE3}`, observed `blake3:{map_digest}`",
            golden_map_path.display()
        ));
    }
    let map_md = match String::from_utf8(map_bytes) {
        Ok(s) => s,
        Err(e) => {
            errors.push(format!("golden crate map is not valid UTF-8: {e}"));
            return emit_budgets_result(json_out, &budgets_path, None, &[], &errors);
        }
    };

    let amendments = match reconcile_against_crate_map(&registry, &map_md, true, &repo_root) {
        Ok(amendments) => amendments,
        Err(rec_errs) => {
            errors.extend(rec_errs.into_iter().map(|e| e.to_string()));
            Vec::new()
        }
    };

    let totals = registry.compute_plan_totals(&amendments);
    match fs::read_to_string(&golden_totals_path) {
        Ok(totals_json) => {
            if let Err(tot_errs) = verify_totals_against_golden(
                &totals, registry.targets.as_ref(), verify_pin.then_some(map_digest.as_str()), &totals_json,
            ) {
                errors.extend(tot_errs);
            }
        }
        Err(e) => errors.push(format!("failed to read golden totals `{}`: {e}", golden_totals_path.display())),
    }

    emit_budgets_result(json_out, &budgets_path, Some((&registry, &totals, &map_digest)), &amendments, &errors)
}

fn emit_budgets_result(
    json_out: bool,
    budgets_path: &Path,
    summary: Option<(&BudgetRegistry, &ComputedTotals, &str)>,
    amendments: &[ApprovedBudgetAmendment],
    errors: &[String],
) -> ExitCode {
    let passed = errors.is_empty();
    if json_out {
        let es: Vec<String> = errors.iter().map(|e| json_escape(e)).collect();
        if let Some((reg, tot, digest)) = summary {
            let m0 = tot.by_milestone[&Milestone::M0];
            let mut active_names: Vec<&str> = reg.active_crates().map(|r| r.crate_name.as_str()).collect();
            active_names.sort();
            let ac_json: Vec<String> = active_names.iter().map(|n| json_escape(n)).collect();
            let edits = amendments.iter().map(|amendment| format!(
                "{{\"crate\":{},\"adr\":{},\"canonical_kloc\":{},\"governing_kloc\":{}}}",
                json_escape(&amendment.crate_name), json_escape(&amendment.adr),
                amendment.canonical_kloc, amendment.governing_kloc,
            )).collect::<Vec<_>>().join(",");
            println!(
                "{{\"check\":\"check-budgets\",\"path\":{},\"verdict\":\"{}\",\"crates\":{},\"active\":{},\"planned\":{},\"active_crates\":[{}],\"total_kloc_target\":{:.1},\"m0_crates\":{},\"m0_kloc_target\":{:.1},\"cx_crates\":{},\"cx_kloc_target\":{:.1},\"crate_map_blake3\":\"blake3:{digest}\",\"amendments\":[{edits}],\"errors\":[{}]}}",
                json_escape(&budgets_path.display().to_string()),
                if passed { "PASS" } else { "FAIL" },
                tot.total_crates, reg.active_crates().count(), reg.planned_crates().count(),
                ac_json.join(","),
                tot.total_kloc_target, m0.crates, m0.kloc_target,
                tot.cx_crates_count, tot.cx_kloc_target, es.join(",")
            );
        } else {
            println!(
                "{{\"check\":\"check-budgets\",\"path\":{},\"verdict\":\"FAIL\",\"amendments\":[],\"errors\":[{}]}}",
                json_escape(&budgets_path.display().to_string()), es.join(",")
            );
        }
    } else if passed {
        if let Some((reg, tot, digest)) = summary {
            let m0 = tot.by_milestone[&Milestone::M0];
            println!(
                "PASS check-budgets: {} ({} rows: {} active, {} planned; {:.0} kLOC TARGET; M0 {}/{:.0}; Cx {}/{:.0}; crate-map blake3:{digest})",
                budgets_path.display(), tot.total_crates, reg.active_crates().count(), reg.planned_crates().count(),
                tot.total_kloc_target, m0.crates, m0.kloc_target, tot.cx_crates_count, tot.cx_kloc_target
            );
        }
    } else {
        eprintln!("FAIL check-budgets: {}", budgets_path.display());
        for e in errors { eprintln!("  - {e}"); }
    }
    if passed { ExitCode::SUCCESS } else { ExitCode::from(1) }
}

// ---------------------------------------------------------------------------
// Tests: Unit, Property/Metamorphic, Golden/Known-Answer, and Negative
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    #[test]
    fn governing_loc_rejects_out_of_range_rows_and_totals() {
        let row = |name, kloc| format!(
            "[[crate]]\ncrate = \"{name}\"\nlayer = \"S0\"\nsubsystem = \"Trench\"\nmain_deps = [\"std\"]\nkloc_target = {kloc}\nfirst_ship = \"M0\"\nfirst_ship_slices = [\"M0\"]\nstatus = \"planned\"\n"
        );
        let base = format!("schema = 1\n{MIN_TARGETS}");
        let one = row("fpline-core", "1e16");
        assert!(load_budgets_from_str(&format!("{base}{one}")).is_ok());
        assert!(load_budgets_from_str(&format!("{base}{}", row("fpline-core", "1e17")))
            .unwrap_err().iter().any(|e| e.message.contains("representable LOC")));
        assert!(load_budgets_from_str(&format!("{base}{one}{}", row("fpline-formats", "1e16")))
            .unwrap_err().iter().any(|e| e.message.contains("overflows u64")));
        assert_eq!(checked_governing_loc(10.0), Some(10_000));
        assert_eq!(checked_governing_loc(0.0001), None);
    }
    #[cfg(unix)]
    #[test]
    fn checked_pins_require_contained_relative_paths() {
        use std::os::unix::fs::symlink;
        let tmp = std::env::temp_dir().join(format!("fpline-pins-contained-{}", std::process::id()));
        let root = tmp.join("root");
        fs::create_dir_all(&root).unwrap();
        let bytes = b"same content";
        fs::write(root.join("inside.txt"), bytes).unwrap();
        let outside = tmp.join("outside.txt");
        fs::write(&outside, bytes).unwrap();
        symlink(root.join("inside.txt"), root.join("link-in")).unwrap();
        symlink(&outside, root.join("link-out")).unwrap();
        let pins = root.join("pins");
        let pin = format!("blake3:{}", blake3_hex(bytes));
        for rel in ["inside.txt", "link-in"] {
            fs::write(&pins, format!("{pin}  {rel}\n")).unwrap();
            assert_eq!(verify_digests_manifest(&root, &pins).unwrap(), 1);
        }
        for bad in ["../outside.txt", outside.to_str().unwrap(), "link-out"] {
            fs::write(&pins, format!("{pin}  {bad}\n")).unwrap();
            assert!(verify_digests_manifest(&root, &pins).is_err(), "{bad}");
        }
    }
    use super::*;

    fn repo_root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("xtask sits directly under repository root")
            .to_path_buf()
    }

    fn minimal_ten_section_template() -> String {
        let mut s = String::from("# Crate Contract: `fpline-sample`\n\n");
        for heading in REQUIRED_CONTRACT_HEADINGS {
            s.push_str("## ");
            s.push_str(heading);
            s.push_str("\n\n");
            s.push_str(if heading == "determinism class" { "Exact\n\n" } else { "Filled content.\n\n" });
        }
        s
    }

    struct SplitMix64(u64);
    impl SplitMix64 {
        fn next_u64(&mut self) -> u64 {
            self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = self.0;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            z ^ (z >> 31)
        }
    }

    const MIN_TARGETS: &str = "\
        [targets]\n\
        total_crates = 1\n\
        total_kloc_target = 8.0\n\
        ceiling_multiplier = 1.15\n\
        ceiling_kloc_target = 9.2\n\
        m0_first_ship_crates = 1\n\
        m0_full_budget_kloc_target = 8.0\n\
        m0_slice_kloc_target = 8.0\n\
        cx_crates = [\"fpline-cli\"]\n\
        cx_kloc_target = 8.0\n";

    #[test]
    fn contract_headings_ok() {
        let minimal = minimal_ten_section_template();
        let validated = validate_contract_headings(&minimal).expect("ten headings in order must pass");
        assert_eq!(validated.sections.len(), 10);
        for (sec, &expected) in validated.sections.iter().zip(&REQUIRED_CONTRACT_HEADINGS) {
            assert_eq!(sec.heading, expected);
        }
        let tpl = validate_contract_file(&repo_root().join("docs/templates/CONTRACT.md"), false)
            .expect("docs/templates/CONTRACT.md must pass heading-only check");
        assert_eq!(tpl.sections.len(), 10);
    }

    #[test]
    fn neg_contract_empty_section() {
        let doc = minimal_ten_section_template().replace("## known gaps\n\nFilled content.\n\n", "## known gaps\n\n   \n\n");
        let errs = validate_contract_filled(&doc).expect_err("empty 'known gaps' section must fail --filled");
        assert!(
            errs.iter().any(|e| matches!(e, ContractError::EmptySection { heading: "known gaps", .. })),
            "expected EmptySection for 'known gaps', got: {errs:?}"
        );
    }

    #[test]
    fn neg_contract_invalid_determinism_class() {
        let doc = minimal_ten_section_template().replace("## determinism class\n\nExact\n\n", "## determinism class\n\nBestEffortOnly\n\n");
        let errs = validate_contract_filled(&doc).expect_err("unknown determinism class must fail --filled");
        assert!(
            errs.iter().any(|e| matches!(e, ContractError::InvalidDeterminismClass { .. })),
            "expected InvalidDeterminismClass, got: {errs:?}"
        );
    }

    #[test]
    fn neg_contract_template_fails_filled_with_placeholders() {
        let tpl_path = repo_root().join("docs/templates/CONTRACT.md");
        validate_contract_file(&tpl_path, false).expect("template passes heading-only check");
        let errs = validate_contract_file(&tpl_path, true)
            .expect_err("docs/templates/CONTRACT.md must fail --filled while placeholders remain");
        let placeholders: Vec<&str> = errs.iter().filter_map(|e| match e {
            ContractError::UnfilledPlaceholder { placeholder, .. } => Some(placeholder.as_str()),
            _ => None,
        }).collect();
        assert!(placeholders.contains(&"<crate-name>"), "missing <crate-name> placeholder error: {errs:?}");
        assert!(placeholders.contains(&"<BD-nnn>"), "missing <BD-nnn> placeholder error: {errs:?}");
        assert!(placeholders.len() >= 8, "expected all 8 template placeholders flagged, got: {placeholders:?}");

        let body_todo = minimal_ten_section_template().replace("Filled content.", "TODO fill this in.");
        let errs2 = validate_contract_filled(&body_todo).expect_err("TODO in filled contract must fail");
        assert!(errs2.iter().any(|e| matches!(e, ContractError::UnfilledPlaceholder { placeholder, .. } if placeholder == "TODO")));
    }

    #[test]
    fn contract_missing_known_gaps() {
        let mut doc = minimal_ten_section_template();
        let cut = doc.find("## known gaps").expect("known gaps heading");
        doc.truncate(cut);
        let errs = validate_contract_headings(&doc).expect_err("missing 'known gaps' must fail");
        assert!(
            errs.iter().any(|e| matches!(e, ContractError::MissingHeading { heading: "known gaps" })),
            "expected MissingHeading for 'known gaps', got: {errs:?}"
        );
    }

    #[test]
    fn contract_duplicate_inputs() {
        let doc = minimal_ten_section_template().replace("## outputs", "## inputs\n\nDup.\n\n## outputs");
        let errs = validate_contract_headings(&doc).expect_err("duplicate 'inputs' must fail");
        assert!(
            errs.iter().any(|e| matches!(e, ContractError::DuplicateHeading { heading: "inputs", .. })),
            "expected DuplicateHeading for 'inputs', got: {errs:?}"
        );
    }

    #[test]
    fn contract_order() {
        let mut s = String::from("# Out of order\n\n");
        for h in [
            "purpose", "outputs", "inputs", "invariants", "refusals",
            "determinism class", "evidence class of outputs", "validity domain", "oracles", "known gaps",
        ] {
            s.push_str(&format!("## {h}\n\nBody.\n\n"));
        }
        let errs = validate_contract_headings(&s).expect_err("'outputs' before 'inputs' must fail");
        assert!(
            errs.iter().any(|e| matches!(
                e, ContractError::OutOfOrderHeading { heading: "outputs", expected_before: "inputs", .. }
            )),
            "expected OutOfOrderHeading(outputs before inputs), got: {errs:?}"
        );
    }

    #[test]
    fn contract_ignores_fenced_code_and_accepts_numbered_headings() {
        let mut s = String::from("# Numbered\n\n");
        for (i, h) in REQUIRED_CONTRACT_HEADINGS.iter().enumerate() {
            s.push_str(&format!("## {}. {}\n\n", i + 1, h));
            if *h == "inputs" {
                s.push_str("```markdown\n## inputs\n## outputs\n```\n\n");
            } else if *h == "determinism class" {
                s.push_str("BitwisePortable\n\n");
            } else {
                s.push_str("Section text.\n\n");
            }
        }
        assert_eq!(validate_contract_filled(&s).expect("numbered + fenced must pass").sections.len(), 10);
    }

    #[test]
    fn xtask_contract_is_filled_and_valid() {
        let valid = validate_contract_file(&repo_root().join("xtask/CONTRACT.md"), true)
            .expect("xtask/CONTRACT.md must be valid and filled");
        assert_eq!(valid.sections.len(), 10);
    }

    #[test]
    fn budget_row_duplicate() {
        let sample = format!("schema = 1\n{MIN_TARGETS}\
            [[crate]]\ncrate = \"fpline-core\"\nlayer = \"S0\"\nsubsystem = \"Trench\"\n\
            main_deps = [\"std\"]\nkloc_target = 8.0\nfirst_ship = \"M0\"\nfirst_ship_slices = [\"M0\"]\nstatus = \"planned\"\n\
            [[crate]]\ncrate = \"fpline-core\"\nlayer = \"S0\"\nsubsystem = \"Trench\"\n\
            main_deps = [\"std\"]\nkloc_target = 8.0\nfirst_ship = \"M0\"\nfirst_ship_slices = [\"M0\"]\nstatus = \"planned\"\n");
        let errs = load_budgets_from_str(&sample).expect_err("duplicate fpline-core must fail");
        assert!(errs.iter().any(|e| e.context == "fpline-core" && e.message.contains("duplicate")));
    }

    #[test]
    fn budget_row_no_milestone() {
        let sample = format!("schema = 1\n{MIN_TARGETS}[[crate]]\ncrate = \"fpline-core\"\nlayer = \"S0\"\nsubsystem = \"Trench\"\n\
            main_deps = [\"std\"]\nkloc_target = 8.0\nfirst_ship_slices = [\"M0\"]\nstatus = \"planned\"\n");
        let errs = load_budgets_from_str(&sample).expect_err("missing first_ship must fail");
        assert!(errs.iter().any(|e| e.message.contains("first_ship")));
    }

    #[test]
    fn budget_row_bad_layer() {
        let sample = format!("schema = 1\n{MIN_TARGETS}[[crate]]\ncrate = \"fpline-core\"\nlayer = \"Q\"\nsubsystem = \"Trench\"\n\
            main_deps = [\"std\"]\nkloc_target = 8.0\nfirst_ship = \"M0\"\nfirst_ship_slices = [\"M0\"]\nstatus = \"planned\"\n");
        let errs = load_budgets_from_str(&sample).expect_err("layer = Q must fail");
        assert!(errs.iter().any(|e| e.message.contains("layer") && e.message.contains("\"Q\"")));
    }

    #[test]
    fn budget_active_without_contract() {
        let sample = format!("schema = 1\n{MIN_TARGETS}[[crate]]\ncrate = \"fpline-core\"\nlayer = \"S0\"\nsubsystem = \"Trench\"\n\
            main_deps = [\"std\"]\nkloc_target = 8.0\nfirst_ship = \"M0\"\nfirst_ship_slices = [\"M0\"]\nstatus = \"active\"\n");
        let errs = load_budgets_from_str(&sample).expect_err("active without contract must fail");
        assert!(errs.iter().any(|e| e.context == "fpline-core" && e.message.contains("contract")));
    }

    #[test]
    fn budget_rejects_path_traversal_in_contract() {
        for bad in ["../etc/passwd", "/etc/passwd"] {
            let sample = format!(
                "schema = 1\n{MIN_TARGETS}[[crate]]\ncrate = \"fpline-core\"\nlayer = \"S0\"\nsubsystem = \"Trench\"\n\
                 main_deps = [\"std\"]\nkloc_target = 8.0\nfirst_ship = \"M0\"\nfirst_ship_slices = [\"M0\"]\n\
                 status = \"active\"\ncontract = \"{bad}\"\n"
            );
            let errs = load_budgets_from_str(&sample).expect_err("unsafe contract path must fail");
            assert!(errs.iter().any(|e| e.message.contains("contract")));
        }
    }

    #[test]
    fn neg_missing_targets_table_rejected() {
        let sample = "schema = 1\n[[crate]]\ncrate = \"fpline-core\"\nlayer = \"S0\"\nsubsystem = \"Trench\"\n\
            main_deps = [\"std\"]\nkloc_target = 8.0\nfirst_ship = \"M0\"\nfirst_ship_slices = [\"M0\"]\nstatus = \"planned\"\n";
        let errs = load_budgets_from_str(sample).expect_err("missing [targets] table must fail load_budgets_from_str");
        assert!(
            errs.iter().any(|e| e.context == "[targets]" && e.message.contains("missing required")),
            "expected [targets] error, got: {errs:?}"
        );
        let root = repo_root();
        let totals_json = fs::read_to_string(root.join("data/golden/bd-002/totals-42.4.json")).expect("read totals");
        let reg = load_budgets_from_path(&root.join("registries/budgets.toml"), None).expect("load real budgets");
        let errs2 = verify_totals_against_golden(&reg.compute_totals(), None, None, &totals_json)
            .expect_err("verify_totals_against_golden must fail when targets is None");
        assert!(errs2.iter().any(|e| e.contains("[targets]")), "expected [targets] error, got: {errs2:?}");
    }

    #[test]
    fn neg_missing_cx_crates_in_golden_rejected() {
        let root = repo_root();
        let totals_json = fs::read_to_string(root.join("data/golden/bd-002/totals-42.4.json")).expect("read totals");
        let mutated_json = totals_json.replace("\"cx_crates\"", "\"cx_crates_omitted\"");
        assert_ne!(mutated_json, totals_json, "totals-42.4.json must contain cx_crates key");
        let reg = load_budgets_from_path(&root.join("registries/budgets.toml"), None).expect("load budgets");
        let errs = verify_totals_against_golden(&reg.compute_totals(), reg.targets.as_ref(), None, &mutated_json)
            .expect_err("missing targets.cx_crates in golden JSON must fail");
        assert!(errs.iter().any(|e| e.contains("cx_crates")), "expected cx_crates error, got: {errs:?}");
    }

    #[test]
    fn budget_count() {
        let root = repo_root();
        let reg = load_budgets_from_path(&root.join("registries/budgets.toml"), Some(&root))
            .expect("real registries/budgets.toml must load and validate");
        assert_eq!(reg.schema, 1);
        assert_eq!(reg.crates.len(), 75);
        assert!(reg.by_name("fpline-authz").is_some(), "fpline-authz must be present");
        let map_md = fs::read_to_string(root.join("data/golden/bd-002/crate-map-42.3.md")).expect("read map");
        let amendments = reconcile_against_crate_map(&reg, &map_md, true, &root).expect("reconcile budgets");
        let totals = reg.compute_plan_totals(&amendments);
        assert_eq!(totals.total_crates, 75);
        assert_eq!(totals.total_kloc_target, 653.0);
        assert_eq!(totals.by_milestone[&Milestone::M0].crates, 31);
        assert_eq!(totals.by_milestone[&Milestone::M0].kloc_target, 290.0);
        assert_eq!(totals.cx_crates_count, 8);
        assert_eq!(totals.cx_kloc_target, 75.0);
        let active_set: BTreeSet<String> = reg.active_crates().map(|r| r.crate_name.clone()).collect();
        let planned_count = reg.planned_crates().count();
        assert_eq!(active_set.len() + planned_count, 75, "active + planned must equal 75");
        let ws_members = load_workspace_member_names(&root, &reg).expect("load locked Cargo workspace members");
        assert_eq!(
            active_set, ws_members,
            "active rows must equal all main and isolated workspace members exactly"
        );
        verify_active_set_invariant(&reg, &root)
            .expect("active-set invariant (sum==75, active==workspace members, ten-section CONTRACT.md) must hold");
    }

    fn make_active_ws(base: &Path, members: &[(&str, &str, Option<&str>)]) {
        fs::create_dir_all(base).expect("mkdir ws");
        let mem_list: Vec<String> = members.iter()
            .filter(|(rel, _, _)| !rel.starts_with("satellites/"))
            .map(|(rel, _, _)| format!("\"{rel}\"")).collect();
        fs::write(
            base.join("Cargo.toml"),
            format!("[workspace]\nresolver = \"3\"\nmembers = [{}]\n", mem_list.join(", ")),
        ).expect("write root Cargo.toml");
        let mut lock = String::from("version = 4\n");
        for (rel, pkg, contract_opt) in members {
            let mdir = base.join(rel);
            fs::create_dir_all(mdir.join("src")).expect("mkdir member target directory");
            let workspace = if rel.starts_with("satellites/") { "\n[workspace]\nresolver = \"3\"\n" } else { "" };
            fs::write(
                mdir.join("Cargo.toml"),
                format!("[package]\nname = \"{pkg}\"\nversion = \"0.0.1\"\nedition = \"2024\"\npublish = false\n{workspace}"),
            ).expect("write member Cargo.toml");
            fs::write(mdir.join("src/lib.rs"), "//! BD-002 workspace fixture.\n").expect("write library target");
            let entry = format!("\n[[package]]\nname = \"{pkg}\"\nversion = \"0.0.1\"\n");
            if rel.starts_with("satellites/") {
                fs::write(mdir.join("Cargo.lock"), format!("version = 4\n{entry}")).unwrap();
            } else {
                lock.push_str(&entry);
            }
            if let Some(contract_body) = contract_opt {
                fs::write(mdir.join("CONTRACT.md"), contract_body).expect("write member CONTRACT.md");
            }
        }
        fs::write(base.join("Cargo.lock"), &lock).expect("write workspace fixture lock");
    }

    #[test]
    fn satellite_requires_its_own_lock_membership_and_contract() {
        let root = repo_root();
        let mut reg = load_budgets_from_path(&root.join("registries/budgets.toml"), None).unwrap();
        let sat = "fpline-fa-conformance";
        let dir = "satellites/fpline-fa-conformance";
        let body = fs::read_to_string(root.join(dir).join("CONTRACT.md")).unwrap();
        let xtask = fs::read_to_string(root.join("xtask/CONTRACT.md")).unwrap();
        for row in &mut reg.crates {
            if row.crate_name != "xtask" && row.crate_name != sat {
                row.status = CrateStatus::Planned;
                row.contract = None;
            }
        }
        let tmp =
            std::env::temp_dir().join(format!("fpline-bd196-inventory-{}", std::process::id()));
        let good = tmp.join("isolated");
        let base = ("xtask", "xtask", Some(xtask.as_str()));
        make_active_ws(&good, &[base, (dir, sat, Some(&body))]);
        verify_active_set_invariant(&reg, &good).expect("two disjoint workspaces");
        assert!(
            load_locked_workspace_metadata(&good)
                .unwrap()
                .package(sat)
                .is_none()
        );
        assert!(
            workspace_members(&good, &reg)
                .unwrap()
                .package(sat)
                .is_some()
        );

        let mut wrong = reg.clone();
        let row = wrong
            .crates
            .iter_mut()
            .find(|r| r.crate_name == sat)
            .unwrap();
        row.contract = Some("xtask/CONTRACT.md".into());
        let errors = verify_active_set_invariant(&wrong, &good).unwrap_err();
        assert!(
            errors
                .iter()
                .any(|e| e.context == sat && e.message.contains("workspace member CONTRACT.md"))
        );

        let mut planned = reg.clone();
        let row = planned
            .crates
            .iter_mut()
            .find(|r| r.crate_name == sat)
            .unwrap();
        row.status = CrateStatus::Planned;
        row.contract = None;
        let errors = verify_active_set_invariant(&planned, &good).unwrap_err();
        assert!(
            errors
                .iter()
                .any(|e| e.context == sat && e.message.contains("not `status"))
        );

        let main = tmp.join("misplaced");
        make_active_ws(
            &main,
            &[base, ("crates/fpline-fa-conformance", sat, Some(&body))],
        );
        let errors = verify_active_set_invariant(&reg, &main).unwrap_err();
        assert!(
            errors
                .iter()
                .any(|e| e.message.contains("belongs to the main workspace"))
        );

        fs::copy(good.join("Cargo.lock"), good.join(dir).join("Cargo.lock")).unwrap();
        let errors = verify_active_set_invariant(&reg, &good).unwrap_err();
        assert!(
            errors
                .iter()
                .any(|e| e.message.contains("Cargo.lock") && e.message.contains(sat))
        );
    }

    #[test]
    fn neg_active_plus_planned_not_75() {
        let root = repo_root();
        let mut reg = load_budgets_from_path(&root.join("registries/budgets.toml"), None).expect("load budgets");
        let ws = std::env::temp_dir().join(format!("fpline-bd002-sum75-{}", std::process::id()));
        let xtask_contract = fs::read_to_string(root.join("xtask/CONTRACT.md")).expect("read xtask CONTRACT.md");
        // Align temp workspace with reg's active set so ONLY `active + planned != 75` fires.
        let mut active_members: Vec<(String, String, String)> = Vec::new();
        for row in reg.active_crates() {
            let rel = row
                .contract
                .as_deref()
                .and_then(|c| Path::new(c).parent())
                .and_then(|p| p.to_str())
                .filter(|s| !s.is_empty())
                .unwrap_or(row.crate_name.as_str())
                .to_owned();
            active_members.push((rel, row.crate_name.clone(), xtask_contract.clone()));
        }
        let refs: Vec<(&str, &str, Option<&str>)> = active_members
            .iter()
            .map(|(r, p, c)| (r.as_str(), p.as_str(), Some(c.as_str())))
            .collect();
        make_active_ws(&ws, &refs);

        // Drop one planned row so active + planned == 74 != 75.
        let drop_idx = reg.crates.iter().position(|r| r.status == CrateStatus::Planned).expect("a planned row");
        reg.crates.remove(drop_idx);
        let errs = verify_active_set_invariant(&reg, &ws)
            .expect_err("active + planned == 74 must fail verify_active_set_invariant");
        let _ = fs::remove_dir_all(&ws);
        assert_eq!(errs.len(), 1, "expected only active_set sum error, got: {errs:?}");
        assert_eq!(errs[0].context, "active_set");
        assert!(errs[0].message.contains("expected 75"), "unexpected message: {}", errs[0].message);
    }

    #[test]
    fn neg_active_set_workspace_member_mismatch() {
        let root = repo_root();
        let base_reg = load_budgets_from_path(&root.join("registries/budgets.toml"), None).expect("load budgets");
        let xtask_contract = fs::read_to_string(root.join("xtask/CONTRACT.md")).expect("read xtask CONTRACT.md");
        let filled_contract = fs::read_to_string(root.join("data/fixtures/bd-002/contract-filled.md")).expect("read filled");
        let tmp = std::env::temp_dir().join(format!("fpline-bd002-wsmismatch-{}", std::process::id()));

        // Normalize a clean baseline registry with ONLY `xtask` active (so test works regardless of live M0 state).
        let mut reg_only_xtask = base_reg.clone();
        for row in &mut reg_only_xtask.crates {
            if row.crate_name == "xtask" {
                row.status = CrateStatus::Active;
                row.contract = Some("xtask/CONTRACT.md".to_owned());
            } else {
                row.status = CrateStatus::Planned;
                row.contract = None;
            }
        }

        // Case A: Cargo.toml has an extra member (`fpline-core`) that is NOT `status = "active"` in budgets.toml.
        let ws_extra_member = tmp.join("extra-ws-member");
        make_active_ws(
            &ws_extra_member,
            &[
                ("xtask", "xtask", Some(&xtask_contract)),
                ("crates/fpline-core", "fpline-core", Some(&filled_contract)),
            ],
        );
        let errs_a = verify_active_set_invariant(&reg_only_xtask, &ws_extra_member)
            .expect_err("workspace member missing from active set must fail");
        assert_eq!(errs_a.len(), 1, "Case A should trigger only the missing-active error: {errs_a:?}");
        assert_eq!(errs_a[0].context, "fpline-core");
        assert!(errs_a[0].message.contains("not `status = \"active\"`"), "got: {}", errs_a[0].message);

        // Case B: budgets.toml marks `fpline-core` active (with valid CONTRACT.md), but Cargo.toml omits it.
        let mut reg_extra_active = reg_only_xtask;
        let fc = reg_extra_active.crates.iter_mut().find(|r| r.crate_name == "fpline-core").expect("fpline-core row");
        fc.status = CrateStatus::Active;
        fc.contract = Some("crates/fpline-core/CONTRACT.md".to_owned());
        let ws_missing_member = tmp.join("missing-ws-member");
        make_active_ws(&ws_missing_member, &[("xtask", "xtask", Some(&xtask_contract))]);
        fs::create_dir_all(ws_missing_member.join("crates/fpline-core")).expect("mkdir fpline-core");
        fs::write(ws_missing_member.join("crates/fpline-core/CONTRACT.md"), &filled_contract).expect("write contract");
        let errs_b = verify_active_set_invariant(&reg_extra_active, &ws_missing_member)
            .expect_err("extra active crate absent from Cargo.toml [workspace].members must fail");
        assert_eq!(errs_b.len(), 1, "Case B should trigger only the absent-from-workspace error: {errs_b:?}");
        assert_eq!(errs_b[0].context, "fpline-core");
        assert!(errs_b[0].message.contains("absent from Cargo.toml [workspace].members"), "got: {}", errs_b[0].message);

        // Positive control: when both Cargo.toml and budgets.toml have {xtask, fpline-core} with valid contracts, it passes.
        verify_active_set_invariant(&reg_extra_active, &ws_extra_member)
            .expect("matching {xtask, fpline-core} active set with valid contracts must pass");

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn neg_active_crate_lacks_ten_section_contract_under_invariant() {
        let root = repo_root();
        let mut reg = load_budgets_from_path(&root.join("registries/budgets.toml"), None).expect("load budgets");
        let xtask_contract = fs::read_to_string(root.join("xtask/CONTRACT.md")).expect("read xtask CONTRACT.md");
        let nine_sec = fs::read_to_string(root.join("data/fixtures/bd-002/contract-omitted-known-gaps.md")).expect("read 9-sec");
        for row in &mut reg.crates {
            if row.crate_name == "xtask" {
                row.status = CrateStatus::Active;
                row.contract = Some("xtask/CONTRACT.md".to_owned());
            } else if row.crate_name == "fpline-core" {
                row.status = CrateStatus::Active;
                row.contract = Some("crates/fpline-core/CONTRACT.md".to_owned());
            } else {
                row.status = CrateStatus::Planned;
                row.contract = None;
            }
        }
        let tmp = std::env::temp_dir().join(format!("fpline-bd002-l5contract-{}", std::process::id()));
        // Both `xtask` and `fpline-core` are workspace members AND active (sum == 75),
        // so ONLY the L-5 ten-section CONTRACT.md guard fires.
        let ws_missing = tmp.join("missing-file");
        make_active_ws(&ws_missing, &[("xtask", "xtask", Some(&xtask_contract)), ("crates/fpline-core", "fpline-core", None)]);
        let errs_missing = verify_active_set_invariant(&reg, &ws_missing)
            .expect_err("active crate missing CONTRACT.md on disk must fail L-5");
        assert_eq!(errs_missing.len(), 1, "expected only missing-contract error: {errs_missing:?}");
        assert!(errs_missing[0].context.contains("fpline-core"));

        let ws_nine = tmp.join("nine-sections");
        make_active_ws(&ws_nine, &[("xtask", "xtask", Some(&xtask_contract)), ("crates/fpline-core", "fpline-core", Some(&nine_sec))]);
        let errs_nine = verify_active_set_invariant(&reg, &ws_nine)
            .expect_err("active crate with 9-section CONTRACT.md must fail L-5");
        assert_eq!(errs_nine.len(), 1, "expected only missing-heading error: {errs_nine:?}");
        assert!(errs_nine[0].context.contains("fpline-core") && errs_nine[0].message.contains("known gaps"));

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn prop_totals_invariant_under_row_reordering() {
        let root = repo_root();
        let base = load_budgets_from_path(&root.join("registries/budgets.toml"), None).expect("load budgets");
        let map_md = fs::read_to_string(root.join("data/golden/bd-002/crate-map-42.3.md")).expect("read map");
        let base_totals = base.compute_totals();
        let mut rng = SplitMix64(0xBD00_0002_CAFE_BABE);
        for trial in 0..64 {
            let mut perm = base.clone();
            for i in (1..perm.crates.len()).rev() {
                let j = (rng.next_u64() as usize) % (i + 1);
                perm.crates.swap(i, j);
            }
            assert_eq!(perm.compute_totals(), base_totals, "totals drifted on trial {trial}");
            reconcile_against_crate_map(&perm, &map_md, true, &root).expect("reordered rows must reconcile");
        }
    }

    #[test]
    fn prop_toggling_active_planned_preserves_budget_and_milestone() {
        let root = repo_root();
        let base = load_budgets_from_path(&root.join("registries/budgets.toml"), None).expect("load budgets");
        let base_totals = base.compute_totals();
        let mut rng = SplitMix64(0xBD00_0002_1234_5678);
        for trial in 0..64 {
            let mut toggled = base.clone();
            for row in &mut toggled.crates {
                if (rng.next_u64() & 1) == 1 {
                    match row.status {
                        CrateStatus::Active => { row.status = CrateStatus::Planned; row.contract = None; }
                        CrateStatus::Planned => {
                            row.status = CrateStatus::Active;
                            row.contract = Some(format!("crates/{}/CONTRACT.md", row.crate_name));
                        }
                    }
                }
            }
            for (o, a) in base.crates.iter().zip(&toggled.crates) {
                assert_eq!(o.kloc_target, a.kloc_target);
                assert_eq!(o.first_ship, a.first_ship);
                assert_eq!(o.first_ship_slices, a.first_ship_slices);
            }
            assert_eq!(toggled.compute_totals(), base_totals, "totals changed on trial {trial}");
        }
    }

    #[test]
    fn prop_76th_row_without_budget_amend_always_fails_at_every_position() {
        let root = repo_root();
        let base = load_budgets_from_path(&root.join("registries/budgets.toml"), None).expect("load budgets");
        let map_md = fs::read_to_string(root.join("data/golden/bd-002/crate-map-42.3.md")).expect("read map");
        let extra = BudgetRow {
            crate_name: "fpline-undeclared-76th".to_string(),
            layer: Layer::S0,
            subsystem: "Faceplate".to_string(),
            main_deps: vec!["core".to_string()],
            kloc_target: 2.0,
            first_ship: Milestone::M0,
            first_ship_slices: vec!["M0".to_string()],
            status: CrateStatus::Planned,
            contract: None,
            budget_amend: None,
        };
        for pos in 0..=base.crates.len() {
            let mut mutated = base.clone();
            mutated.crates.insert(pos, extra.clone());
            for exact in [true, false] {
                let errs = reconcile_against_crate_map(&mutated, &map_md, exact, &root)
                    .expect_err("76th row without BUDGET-AMEND must fail everywhere");
                assert!(errs.iter().any(|e| e.crate_name == "fpline-undeclared-76th" && e.message.contains("BUDGET-AMEND")));
            }
        }
    }

    #[test]
    fn prop_layer_sums_equal_grand_total() {
        let mut rng = SplitMix64(0xBD00_0002_DEAD_BEEF);
        for trial in 0..64 {
            let count = 1 + ((rng.next_u64() as usize) % 90);
            let mut crates = Vec::with_capacity(count);
            for i in 0..count {
                let layer = Layer::ALL[(rng.next_u64() as usize) % Layer::ALL.len()];
                let milestone = Milestone::ALL[(rng.next_u64() as usize) % Milestone::ALL.len()];
                crates.push(BudgetRow {
                    crate_name: format!("fpline-synth-{trial}-{i}"),
                    layer,
                    subsystem: "Synthetic".to_string(),
                    main_deps: vec!["core".to_string()],
                    kloc_target: ((rng.next_u64() % 30) + 1) as f64,
                    first_ship: milestone,
                    first_ship_slices: vec![milestone.as_str().to_string()],
                    status: CrateStatus::Planned,
                    contract: None,
                    budget_amend: None,
                });
            }
            let totals = BudgetRegistry { schema: 1, targets: None, crates }.compute_totals();
            assert_eq!(Layer::ALL.iter().map(|l| totals.by_layer[l].crates).sum::<usize>(), totals.total_crates);
            assert!((Layer::ALL.iter().map(|l| totals.by_layer[l].kloc_target).sum::<f64>() - totals.total_kloc_target).abs() < 1e-9);
            assert_eq!(totals.u_plus_t.crates, totals.by_layer[&Layer::U].crates + totals.by_layer[&Layer::T].crates);
            assert_eq!(Milestone::ALL.iter().map(|m| totals.by_milestone[m].crates).sum::<usize>(), totals.total_crates);
            assert!((totals.by_milestone[&Milestone::M6].cumulative_kloc_target - totals.total_kloc_target).abs() < 1e-9);
        }
    }

    #[test]
    fn golden_crate_map_digest_and_cell_by_cell_reconciliation() {
        let root = repo_root();
        let map_bytes = fs::read(root.join("data/golden/bd-002/crate-map-42.3.md")).expect("read map");
        let digest = blake3_hex(&map_bytes);
        assert_eq!(digest, PINNED_CRATE_MAP_BLAKE3, "crate-map-42.3.md BLAKE3 pin mismatch");
        let map_md = String::from_utf8(map_bytes).expect("UTF-8 crate map");
        let totals_json = fs::read_to_string(root.join("data/golden/bd-002/totals-42.4.json")).expect("read totals");
        let reg = load_budgets_from_path(&root.join("registries/budgets.toml"), Some(&root)).expect("load budgets");
        let amendments = reconcile_against_crate_map(&reg, &map_md, true, &root)
            .expect("cell-by-cell reconciliation must pass");
        verify_totals_against_golden(&reg.compute_plan_totals(&amendments), reg.targets.as_ref(), Some(&digest), &totals_json)
            .expect("§42.4 totals must match golden");
    }

    #[test]
    fn approved_live_canonical_amendment_preserves_plan_totals() {
        let root = repo_root();
        let map = fs::read(root.join("data/golden/bd-002/crate-map-42.3.md")).unwrap();
        let digest = blake3_hex(&map);
        assert_eq!(digest, PINNED_CRATE_MAP_BLAKE3);
        let map = String::from_utf8(map).unwrap();
        let totals = fs::read_to_string(root.join("data/golden/bd-002/totals-42.4.json")).unwrap();
        // Keep this test focused on the amendment. The live active-set test also validates contracts.
        let reg = load_budgets_from_path(&root.join("registries/budgets.toml"), None).unwrap();
        let amendments = reconcile_against_crate_map(&reg, &map, true, &root).expect("approved amendment");
        // In §42.3 order. BUDGET-AMEND-002 to 006 are the owner's raises of 2026-12-26 (BD-008).
        let expected: Vec<ApprovedBudgetAmendment> = [
            ("fpline-registry", "BUDGET-AMEND-002", 6.0, 8.0),
            ("fpline-ratebase", "BUDGET-AMEND-003", 8.0, 12.0),
            ("fpline-harvest", "BUDGET-AMEND-004", 16.0, 24.0),
            ("fpline-service", "BUDGET-AMEND-005", 12.0, 110.0),
            ("fpline-coupon", "BUDGET-AMEND-006", 10.0, 15.0),
            ("xtask", "BUDGET-AMEND-001", 8.0, 32.0),
        ].into_iter().map(|(crate_name, adr, canonical_kloc, governing_kloc)| ApprovedBudgetAmendment {
            crate_name: crate_name.into(), adr: adr.into(), canonical_kloc, governing_kloc,
        }).collect();
        assert_eq!(amendments, expected);
        for amendment in &expected {
            assert_eq!(reg.by_name(&amendment.crate_name).unwrap().kloc_target, amendment.governing_kloc);
        }
        verify_totals_against_golden(&reg.compute_plan_totals(&amendments), reg.targets.as_ref(), Some(&digest), &totals)
            .expect("amendment must preserve the §42.4 planning totals");
    }

    #[test]
    fn canonical_budget_amendments_reject_missing_or_mismatched_evidence() {
        let root = repo_root();
        let map = fs::read_to_string(root.join("data/golden/bd-002/crate-map-42.3.md")).unwrap();
        let mut reg = load_budgets_from_path(&root.join("registries/budgets.toml"), None).unwrap();
        let adr = fs::read_to_string(root.join("docs/adr/BUDGET-AMEND-001.md")).unwrap();
        let tmp = std::env::temp_dir().join(format!("fpline-bd002-amend-{}", std::process::id()));
        let dir = tmp.join("docs/adr");
        fs::create_dir_all(&dir).unwrap();
        let row_index = reg.crates.iter().position(|r| r.crate_name == "xtask").unwrap();
        assert_eq!(reg.crates[row_index].kloc_target, 32.0);
        // The other approved amendments stay in place, so each case below can fail only on xtask's.
        for reference in reg.crates.iter().filter(|r| r.crate_name != "xtask").filter_map(|r| r.budget_amend.as_ref()) {
            let name = format!("{reference}.md");
            fs::copy(root.join("docs/adr").join(&name), dir.join(&name)).unwrap();
        }

        let reference = reg.crates[row_index].budget_amend.take().expect("amended xtask row");
        let errors = reconcile_against_crate_map(&reg, &map, true, &tmp).expect_err("no reference must fail");
        assert_eq!((errors[0].crate_name.as_str(), errors[0].cell.as_str()), ("xtask", "kloc_target"));
        assert!(errors[0].message.contains("valid `budget_amend` reference"), "{errors:?}");
        reg.crates[row_index].budget_amend = Some(reference);
        let missing = dir.join("BUDGET-AMEND-001.md");
        assert!(!missing.exists());
        let errors = reconcile_against_crate_map(&reg, &map, true, &tmp).expect_err("no ADR file must fail");
        assert!(errors.iter().any(|e| e.cell == "kloc_target" && e.message.contains("failed to resolve")
            && e.message.contains("BUDGET-AMEND-001.md")), "{errors:?}");

        for (from, to, diagnostic) in [
            ("**Status:** `approved`", "**Status:** `proposed`", "must have Status `approved`"),
            ("**Crate:** `xtask`", "**Crate:** `fpline-core`", "Crate is `fpline-core`"),
            ("**Current kLOC:** `8.0`", "**Current kLOC:** `8.0000000001`", "Current kLOC must equal canonical 8"),
            ("**Proposed kLOC:** `32.0`", "**Proposed kLOC:** `32.0000000001`", "Proposed kLOC must equal registry 32"),
            ("**Record ID:** `BUDGET-AMEND-001`", "**Record ID:** `BUDGET-AMEND-002`", "Record ID is `BUDGET-AMEND-002`"),
            ("**Status:** `approved`", "**Status:** `proposed`\n- **Status:** `approved`", "ambiguous amendment metadata"),
            ("- **Status:** `approved`", "<!--\n- **Status:** `approved`\n-->", "must have Status `approved`"),
            ("**Status:** `approved`", "**Status:** approved<!-- note --> pending final approval", "ambiguous amendment metadata"),
            ("**Proposed kLOC:** `32.0`", "**Proposed kLOC:** 32.0 or 33.0", "ambiguous amendment metadata"),
            ("**Status:** `approved`", "**Status:** `approved`\n- **Status<!-- note -->:** proposed", "ambiguous amendment metadata"),
            ("**Status:** `approved`", "**Status:** approved\n  pending final approval", "ambiguous amendment metadata"),
            ("**Current kLOC:** `8.0`", "**Current kLOC:** `8.0`\n<!--\n- **Current kLOC:** `9.0`\n-->", "ambiguous amendment metadata"),
            ("**Proposed kLOC:** `32.0`", "**Proposed kLOC:** `32.0`\n<!-- - **Proposed kLOC:** `33.0` -->", "ambiguous amendment metadata"),
            ("**Proposed kLOC:** `32.0`", "**Proposed kLOC:** `32.0`\n    or `33.0`", "ambiguous amendment metadata"),
        ] {
            let edited = adr.replacen(from, to, 1);
            assert_ne!(edited, adr, "mutation must change {from}");
            fs::write(&missing, edited).unwrap();
            let errors = reconcile_against_crate_map(&reg, &map, true, &tmp).expect_err("mutated ADR must fail");
            assert!(errors.iter().any(|e| e.crate_name == "xtask" && e.cell == "kloc_target"
                && e.message.contains(diagnostic)), "{diagnostic}: {errors:?}");
        }
        for marker in ["- ", "* ", "+ ", "1. ", "1) ", "123456789)\t"] {
            let alternative = adr.replacen("- **Status:**", &format!("{marker}**Status:**"), 1);
            fs::write(&missing, alternative).unwrap();
            reconcile_against_crate_map(&reg, &map, true, &tmp)
                .unwrap_or_else(|errors| panic!("approved Status with {marker:?}: {errors:?}"));

            let crate_field = "- **Crate:**";
            for extra in [
                format!("{marker}**Sta<!-- note -->tus:** proposed"),
                format!("{marker}**Status:** proposed"),
                format!("<!-- {marker}**Status:** proposed -->"),
            ] {
                let edited = adr.replacen(crate_field, &format!("{extra}\n{crate_field}"), 1);
                assert_ne!(edited, adr, "missing Crate field insertion point");
                fs::write(&missing, edited).unwrap();
                let errors = reconcile_against_crate_map(&reg, &map, true, &tmp)
                    .expect_err("duplicate Status must fail regardless of its list marker");
                assert!(errors.iter().any(|e| e.crate_name == "xtask" && e.cell == "kloc_target"
                    && e.message.contains("ambiguous amendment metadata")), "{extra}: {errors:?}");
            }
        }
        fs::write(&missing, adr).unwrap();
        reconcile_against_crate_map(&reg, &map, true, &tmp).expect("restored ADR must pass");
        reg.crates[row_index].layer = Layer::K;
        let errors = reconcile_against_crate_map(&reg, &map, true, &tmp).expect_err("amendment cannot change layer");
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert_eq!((errors[0].crate_name.as_str(), errors[0].cell.as_str()), ("xtask", "layer"));
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn golden_contract_filled_and_omitted_mutation() {
        let root = repo_root();
        assert_eq!(
            validate_contract_file(&root.join("data/fixtures/bd-002/contract-filled.md"), true)
                .expect("contract-filled.md must pass").sections.len(),
            10
        );
        let errs = validate_contract_file(&root.join("data/fixtures/bd-002/contract-omitted-known-gaps.md"), true)
            .expect_err("contract-omitted-known-gaps.md must fail");
        assert!(errs.iter().any(|e| matches!(e, ContractError::MissingHeading { heading: "known gaps" })));
    }

    #[test]
    fn neg_undeclared_76th_crate_fixture() {
        let root = repo_root();
        let map_md = fs::read_to_string(root.join("data/golden/bd-002/crate-map-42.3.md")).expect("read map");
        let reg = load_budgets_from_path(&root.join("data/fixtures/bd-002/budgets-76th-crate.toml"), None).expect("parse");
        assert_eq!(reg.crates.len(), 76);
        let errs = reconcile_against_crate_map(&reg, &map_md, true, &root).expect_err("76th crate must fail");
        assert!(errs.iter().any(|e| e.crate_name == "fpline-wording" && e.cell == "crate"));
    }

    #[test]
    fn neg_swapped_milestone_same_totals() {
        let root = repo_root();
        let map_md = fs::read_to_string(root.join("data/golden/bd-002/crate-map-42.3.md")).expect("read map");
        let totals_json = fs::read_to_string(root.join("data/golden/bd-002/totals-42.4.json")).expect("read totals");
        let reg = load_budgets_from_path(&root.join("data/fixtures/bd-002/budgets-swapped-milestone.toml"), None).expect("parse");
        verify_totals_against_golden(&reg.compute_totals(), reg.targets.as_ref(), None, &totals_json)
            .expect("swapped milestone intentionally preserves all §42.4 totals");
        let errs = reconcile_against_crate_map(&reg, &map_md, true, &root).expect_err("swapped milestone must fail");
        assert!(errs.iter().any(|e| e.crate_name == "fpline-core" && e.cell == "first_ship"));
        assert!(errs.iter().any(|e| e.crate_name == "fpline-crs" && e.cell == "first_ship"));
    }

    #[test]
    fn neg_equal_and_opposite_kloc_same_totals() {
        let root = repo_root();
        let map_md = fs::read_to_string(root.join("data/golden/bd-002/crate-map-42.3.md")).expect("read map");
        let totals_json = fs::read_to_string(root.join("data/golden/bd-002/totals-42.4.json")).expect("read totals");
        let reg = load_budgets_from_path(&root.join("data/fixtures/bd-002/budgets-equal-opposite-kloc.toml"), None).expect("parse");
        verify_totals_against_golden(&reg.compute_totals(), reg.targets.as_ref(), None, &totals_json)
            .expect("equal-and-opposite kLOC intentionally preserves all §42.4 totals");
        let errs = reconcile_against_crate_map(&reg, &map_md, true, &root).expect_err("equal-and-opposite kLOC must fail");
        assert!(errs.iter().any(|e| e.crate_name == "fpline-core" && e.cell == "kloc_target"));
        assert!(errs.iter().any(|e| e.crate_name == "fpline-formats" && e.cell == "kloc_target"));
    }

    #[test]
    fn neg_dropped_dep_clause_fa_bridge() {
        let root = repo_root();
        let map_md = fs::read_to_string(root.join("data/golden/bd-002/crate-map-42.3.md")).expect("read map");
        let reg = load_budgets_from_path(&root.join("data/fixtures/bd-002/budgets-dropped-dep-clause.toml"), None).expect("parse");
        let errs = reconcile_against_crate_map(&reg, &map_md, true, &root).expect_err("dropped dep clause must fail");
        assert!(errs.iter().any(|e| e.crate_name == "fpline-fa-bridge" && e.cell == "main_deps" && e.message.contains("fpline-books")));
    }

    #[test]
    fn neg_active_crate_missing_contract_file_on_disk() {
        let root = repo_root();
        let reg_missing = load_budgets_from_str(&format!(
            "schema = 1\n{MIN_TARGETS}[[crate]]\ncrate = \"fpline-core\"\nlayer = \"S0\"\nsubsystem = \"Trench\"\n\
             main_deps = [\"std\"]\nkloc_target = 8.0\nfirst_ship = \"M0\"\nfirst_ship_slices = [\"M0\"]\n\
             status = \"active\"\ncontract = \"crates/fpline-core/DOES_NOT_EXIST_CONTRACT.md\"\n"
        )).expect("parses syntactically");
        let errs = verify_active_contracts(&reg_missing, &root).expect_err("missing on-disk contract must fail");
        assert!(errs.iter().any(|e| e.context.contains("fpline-core")));

        let reg_substituted = load_budgets_from_str(&format!(
            "schema = 1\n{MIN_TARGETS}[[crate]]\ncrate = \"fpline-core\"\nlayer = \"S0\"\nsubsystem = \"Trench\"\n\
             main_deps = [\"std\"]\nkloc_target = 8.0\nfirst_ship = \"M0\"\nfirst_ship_slices = [\"M0\"]\n\
             status = \"active\"\ncontract = \"data/fixtures/bd-002/contract-filled.md\"\n"
        )).expect("parses syntactically");
        let errs2 = verify_active_contracts(&reg_substituted, &root).expect_err("a filled fixture cannot stand in for the member contract");
        assert!(errs2.iter().any(|e| e.context.contains("fpline-core") && e.message.contains("workspace member CONTRACT.md")));
    }

    #[test]
    fn hidden_contract_heading_and_unterminated_comment_fail() {
        let filled = fs::read_to_string(repo_root().join("data/fixtures/bd-002/contract-filled.md")).unwrap();
        let hidden = filled.replace("## Known gaps", "<!--\n## Known gaps\n-->");
        assert!(validate_contract_filled(&hidden).unwrap_err().contains(
            &ContractError::MissingHeading { heading: "known gaps" },
        ));
        let unterminated = format!("{filled}\n<!-- open");
        assert!(validate_contract_filled(&unterminated).unwrap_err().iter().any(|error| {
            matches!(error, ContractError::UnterminatedHtmlComment { .. })
        }));
        let literal = format!("{filled}\nThe literal `<!--` is not a comment.\n");
        assert!(validate_contract_filled(&literal).is_ok());
    }

    #[test]
    fn golden_digests_blake3_all_eight_pins_and_negative() {
        let root = repo_root();
        let digests_path = root.join("data/golden/bd-002/digests.blake3");
        let verified = verify_digests_manifest(&root, &digests_path)
            .expect("all 8 pins in data/golden/bd-002/digests.blake3 must match disk");
        assert_eq!(verified, 8, "digests.blake3 must pin all 8 golden/fixture files");

        let raw = fs::read_to_string(&digests_path).expect("read digests.blake3");
        let tampered = raw.replacen("155a76af", "00000000", 1);
        assert_ne!(tampered, raw, "expected budgets-76th-crate digest prefix in digests.blake3");
        let tmp = std::env::temp_dir().join(format!("fpline-bd002-tampered-digests-{}.blake3", std::process::id()));
        fs::write(&tmp, &tampered).expect("write tampered digests");
        let errs = verify_digests_manifest(&root, &tmp)
            .expect_err("tampered pin in digests.blake3 must fail verification");
        let cli_args: Vec<String> = vec![
            "--budgets", root.join("registries/budgets.toml").to_str().unwrap(),
            "--golden-map", root.join("data/golden/bd-002/crate-map-42.3.md").to_str().unwrap(),
            "--golden-totals", root.join("data/golden/bd-002/totals-42.4.json").to_str().unwrap(),
            "--digests", tmp.to_str().unwrap(),
            "--repo-root", root.to_str().unwrap(),
            "--json",
        ].into_iter().map(String::from).collect();
        let exit = run_check_budgets(&cli_args);
        let _ = fs::remove_file(&tmp);
        assert!(
            errs.iter().any(|e| e.contains("budgets-76th-crate.toml")),
            "expected pin mismatch naming budgets-76th-crate.toml, got: {errs:?}"
        );
        assert_ne!(exit, ExitCode::SUCCESS, "check-budgets CLI must fail when any digests.blake3 pin mismatches");
    }

    #[test]
    fn neg_check_contract_no_args_fails_closed_on_bad_budgets() {
        let root = repo_root();
        let tpl = root.join("docs/templates/CONTRACT.md");
        let missing = std::env::temp_dir().join(format!("fpline-bd002-no-such-budgets-{}.toml", std::process::id()));
        let errs_missing = resolve_default_contract_targets(&missing, &tpl, false)
            .expect_err("missing budgets.toml must fail closed");
        assert!(!errs_missing.is_empty());

        let bad_toml = std::env::temp_dir().join(format!("fpline-bd002-bad-budgets-{}.toml", std::process::id()));
        fs::write(&bad_toml, "schema = 1\n[[crate]]\ncrate = \"fpline-core\"\n").expect("write bad budgets");
        let errs_bad = resolve_default_contract_targets(&bad_toml, &tpl, false)
            .expect_err("malformed budgets.toml must fail closed");
        let cli_args: Vec<String> = vec![
            "--budgets", bad_toml.to_str().unwrap(),
            "--template", tpl.to_str().unwrap(),
            "--json",
        ].into_iter().map(String::from).collect();
        let exit = run_check_contract(&cli_args);
        let _ = fs::remove_file(&bad_toml);
        assert!(!errs_bad.is_empty());
        assert_ne!(exit, ExitCode::SUCCESS, "no-arg check-contract must exit non-zero on bad budgets.toml");
    }
}
