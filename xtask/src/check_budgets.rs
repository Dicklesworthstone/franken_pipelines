#![forbid(unsafe_code)]

//! BD-002: Ten-section `CONTRACT.md` (§0.2) validator and `registries/budgets.toml` (§42.3/§42.4)
//! loader, cell-by-cell reconciler, and totals verifier.
//!
//! Public types and functions are designed for direct reuse by:
//! - BD-003 (`xtask check-layers`, `xtask check-scope`, GATE-SCOPE-01)
//! - BD-006 (`xtask check-names`, GATE-NAME-01)

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::process::ExitCode;

/// BLAKE3 digest of `data/golden/bd-002/crate-map-42.3.md` extracted verbatim from §42.3.
pub const PINNED_CRATE_MAP_BLAKE3: &str =
    "77e05836778474599faf4da22e9330b00da821824253b9b91b8e15dda5cad9cd";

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
// Pure-Rust std-only BLAKE3 (unkeyed hash mode, exact spec implementation)
// ---------------------------------------------------------------------------

const B3_BLOCK_LEN: usize = 64;
const B3_CHUNK_LEN: usize = 1024;
const B3_CHUNK_START: u32 = 1 << 0;
const B3_CHUNK_END: u32 = 1 << 1;
const B3_PARENT: u32 = 1 << 2;
const B3_ROOT: u32 = 1 << 3;
const B3_IV: [u32; 8] = [
    0x6A09_E667, 0xBB67_AE85, 0x3C6E_F372, 0xA54F_F53A,
    0x510E_527F, 0x9B05_688C, 0x1F83_D9AB, 0x5BE0_CD19,
];
const B3_PERM: [usize; 16] = [2, 6, 3, 10, 7, 0, 4, 13, 1, 11, 12, 5, 9, 14, 15, 8];

#[inline]
fn b3_g(s: &mut [u32; 16], a: usize, b: usize, c: usize, d: usize, mx: u32, my: u32) {
    s[a] = s[a].wrapping_add(s[b]).wrapping_add(mx);
    s[d] = (s[d] ^ s[a]).rotate_right(16);
    s[c] = s[c].wrapping_add(s[d]);
    s[b] = (s[b] ^ s[c]).rotate_right(12);
    s[a] = s[a].wrapping_add(s[b]).wrapping_add(my);
    s[d] = (s[d] ^ s[a]).rotate_right(8);
    s[c] = s[c].wrapping_add(s[d]);
    s[b] = (s[b] ^ s[c]).rotate_right(7);
}

fn b3_compress(cv: &[u32; 8], bw: &[u32; 16], ctr: u64, blen: u32, flags: u32) -> [u32; 16] {
    let mut s = [
        cv[0], cv[1], cv[2], cv[3], cv[4], cv[5], cv[6], cv[7],
        B3_IV[0], B3_IV[1], B3_IV[2], B3_IV[3],
        ctr as u32, (ctr >> 32) as u32, blen, flags,
    ];
    let mut m = *bw;
    for round in 0..7 {
        b3_g(&mut s, 0, 4, 8, 12, m[0], m[1]);
        b3_g(&mut s, 1, 5, 9, 13, m[2], m[3]);
        b3_g(&mut s, 2, 6, 10, 14, m[4], m[5]);
        b3_g(&mut s, 3, 7, 11, 15, m[6], m[7]);
        b3_g(&mut s, 0, 5, 10, 15, m[8], m[9]);
        b3_g(&mut s, 1, 6, 11, 12, m[10], m[11]);
        b3_g(&mut s, 2, 7, 8, 13, m[12], m[13]);
        b3_g(&mut s, 3, 4, 9, 14, m[14], m[15]);
        if round < 6 {
            let mut p = [0u32; 16];
            for i in 0..16 {
                p[i] = m[B3_PERM[i]];
            }
            m = p;
        }
    }
    for i in 0..8 {
        s[i] ^= s[i + 8];
        s[i + 8] ^= cv[i];
    }
    s
}

fn b3_words(bytes: &[u8; 64]) -> [u32; 16] {
    let mut w = [0u32; 16];
    for i in 0..16 {
        let b = i * 4;
        w[i] = u32::from_le_bytes([bytes[b], bytes[b + 1], bytes[b + 2], bytes[b + 3]]);
    }
    w
}

fn b3_first8(out: [u32; 16]) -> [u32; 8] {
    [out[0], out[1], out[2], out[3], out[4], out[5], out[6], out[7]]
}

struct B3Output {
    cv: [u32; 8],
    bw: [u32; 16],
    ctr: u64,
    blen: u32,
    flags: u32,
}

impl B3Output {
    fn cv(&self) -> [u32; 8] {
        b3_first8(b3_compress(&self.cv, &self.bw, self.ctr, self.blen, self.flags))
    }

    fn root_bytes(&self) -> [u8; 32] {
        let words = b3_compress(&self.cv, &self.bw, 0, self.blen, self.flags | B3_ROOT);
        let mut out = [0u8; 32];
        for i in 0..8 {
            out[i * 4..i * 4 + 4].copy_from_slice(&words[i].to_le_bytes());
        }
        out
    }
}

fn b3_parent_out(left: [u32; 8], right: [u32; 8]) -> B3Output {
    let mut bw = [0u32; 16];
    bw[..8].copy_from_slice(&left);
    bw[8..].copy_from_slice(&right);
    B3Output { cv: B3_IV, bw, ctr: 0, blen: B3_BLOCK_LEN as u32, flags: B3_PARENT }
}

fn b3_chunk_out(chunk: &[u8], ctr: u64) -> B3Output {
    let mut cv = B3_IV;
    let mut pos = 0usize;
    let mut compressed = 0u8;
    while chunk.len() - pos > B3_BLOCK_LEN {
        let mut blk = [0u8; 64];
        blk.copy_from_slice(&chunk[pos..pos + 64]);
        let start = if compressed == 0 { B3_CHUNK_START } else { 0 };
        cv = b3_first8(b3_compress(&cv, &b3_words(&blk), ctr, 64, start));
        compressed += 1;
        pos += 64;
    }
    let rem = &chunk[pos..];
    let mut blk = [0u8; 64];
    blk[..rem.len()].copy_from_slice(rem);
    let start = if compressed == 0 { B3_CHUNK_START } else { 0 };
    B3Output { cv, bw: b3_words(&blk), ctr, blen: rem.len() as u32, flags: start | B3_CHUNK_END }
}

/// Computes the standard 256-bit unkeyed BLAKE3 digest as 64 lowercase hex characters.
pub fn blake3_hex(input: &[u8]) -> String {
    let mut stack: Vec<[u32; 8]> = Vec::with_capacity(54);
    let mut pos = 0usize;
    let mut ctr = 0u64;
    while input.len() - pos > B3_CHUNK_LEN {
        let mut cv = b3_chunk_out(&input[pos..pos + B3_CHUNK_LEN], ctr).cv();
        ctr += 1;
        let mut tc = ctr;
        while (tc & 1) == 0 {
            if let Some(left) = stack.pop() {
                cv = b3_parent_out(left, cv).cv();
            }
            tc >>= 1;
        }
        stack.push(cv);
        pos += B3_CHUNK_LEN;
    }
    let mut out = b3_chunk_out(&input[pos..], ctr);
    while let Some(left) = stack.pop() {
        out = b3_parent_out(left, out.cv());
    }
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut hex = String::with_capacity(64);
    for b in out.root_bytes() {
        hex.push(HEX[(b >> 4) as usize] as char);
        hex.push(HEX[(b & 0x0f) as usize] as char);
    }
    hex
}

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

/// Validates that `markdown` contains each of the ten §0.2 `CONTRACT.md` level-2 headings
/// once and in exact order. Ignores `## ` lines inside fenced code blocks.
pub fn validate_contract_headings(markdown: &str) -> Result<ValidatedContract, Vec<ContractError>> {
    let mut errors = Vec::new();
    let mut first_seen: [Option<usize>; 10] = [None; 10];
    let mut seen_order: Vec<(usize, usize, String)> = Vec::new();
    let mut in_fence: Option<(char, usize)> = None;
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
        if trimmed_start.starts_with("```") || trimmed_start.starts_with("~~~") {
            let fc = if trimmed_start.starts_with("```") { '`' } else { '~' };
            let flen = trimmed_start.chars().take_while(|&c| c == fc).count();
            in_fence = Some((fc, flen));
            if let Some(slot) = current_slot {
                seen_order[slot].2.push_str(line);
                seen_order[slot].2.push('\n');
            }
            continue;
        }

        if let Some(rest) = line.strip_prefix("## ") {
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
            seen_order[slot].2.push_str(line);
            seen_order[slot].2.push('\n');
        }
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

/// Validates headings and additionally checks that every section is non-empty and
/// `## Determinism class` names at least one §43.1 determinism class.
pub fn validate_contract_filled(markdown: &str) -> Result<ValidatedContract, Vec<ContractError>> {
    let contract = validate_contract_headings(markdown)?;
    let mut errors = Vec::new();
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
// Std-only strict TOML parser for registries/budgets.toml
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
enum TomlValue { Str(String), Int(i64), Float(f64), Array(Vec<String>) }

fn strip_toml_comment(line: &str) -> &str {
    let (mut in_b, mut in_l, mut esc) = (false, false, false);
    for (idx, ch) in line.char_indices() {
        if in_b {
            if esc { esc = false; } else if ch == '\\' { esc = true; } else if ch == '"' { in_b = false; }
        } else if in_l {
            if ch == '\'' { in_l = false; }
        } else if ch == '"' { in_b = true; } else if ch == '\'' { in_l = true; } else if ch == '#' {
            return &line[..idx];
        }
    }
    line
}

fn unclosed_brackets(s: &str) -> i32 {
    let (mut depth, mut in_b, mut in_l, mut esc) = (0i32, false, false, false);
    for ch in s.chars() {
        if in_b {
            if esc { esc = false; } else if ch == '\\' { esc = true; } else if ch == '"' { in_b = false; }
        } else if in_l {
            if ch == '\'' { in_l = false; }
        } else {
            match ch { '"' => in_b = true, '\'' => in_l = true, '[' => depth += 1, ']' => depth -= 1, _ => {} }
        }
    }
    depth
}

fn decode_hex_scalar(chars: &mut std::str::CharIndices<'_>, n: usize) -> Result<char, String> {
    let mut hex = String::with_capacity(n);
    for _ in 0..n {
        let Some((_, hc)) = chars.next() else { return Err(format!("short \\u escape ({n} hex digits)")); };
        hex.push(hc);
    }
    let code = u32::from_str_radix(&hex, 16).map_err(|_| format!("invalid hex escape: {hex}"))?;
    char::from_u32(code).ok_or_else(|| format!("invalid Unicode scalar: U+{hex}"))
}

fn parse_toml_string(s: &str) -> Result<(String, &str), String> {
    if let Some(after) = s.strip_prefix('"') {
        let mut out = String::new();
        let mut chars = after.char_indices();
        while let Some((idx, ch)) = chars.next() {
            match ch {
                '"' => return Ok((out, &after[idx + 1..])),
                '\\' => match chars.next().map(|(_, c)| c) {
                    Some('"') => out.push('"'),
                    Some('\\') => out.push('\\'),
                    Some('n') => out.push('\n'),
                    Some('r') => out.push('\r'),
                    Some('t') => out.push('\t'),
                    Some('b') => out.push('\u{0008}'),
                    Some('f') => out.push('\u{000C}'),
                    Some('u') => out.push(decode_hex_scalar(&mut chars, 4)?),
                    Some('U') => out.push(decode_hex_scalar(&mut chars, 8)?),
                    Some(o) => return Err(format!("unsupported TOML escape \\{o}")),
                    None => return Err("unterminated escape sequence".to_string()),
                },
                other => out.push(other),
            }
        }
        Err("unterminated basic string".to_string())
    } else if let Some(after) = s.strip_prefix('\'') {
        after
            .find('\'')
            .map(|end| (after[..end].to_string(), &after[end + 1..]))
            .ok_or_else(|| "unterminated literal string".to_string())
    } else {
        Err(format!("expected TOML string near `{s}`"))
    }
}

fn parse_toml_value(raw: &str) -> Result<TomlValue, String> {
    let s = raw.trim();
    if s.is_empty() { return Err("empty value".to_string()); }
    if s.starts_with('"') || s.starts_with('\'') {
        let (val, rest) = parse_toml_string(s)?;
        if !rest.trim().is_empty() { return Err(format!("trailing tokens: `{}`", rest.trim())); }
        return Ok(TomlValue::Str(val));
    }
    if let Some(inner_start) = s.strip_prefix('[') {
        let Some(inner) = inner_start.strip_suffix(']') else { return Err("unterminated array".to_string()); };
        let mut items = Vec::new();
        let mut cur = inner.trim();
        while !cur.is_empty() {
            let (elem, rest) = parse_toml_string(cur)?;
            items.push(elem);
            cur = rest.trim();
            if cur.is_empty() { break; }
            cur = cur
                .strip_prefix(',')
                .ok_or_else(|| format!("expected `,` or `]` near `{cur}`"))?
                .trim();
        }
        return Ok(TomlValue::Array(items));
    }
    let clean = s.replace('_', "");
    if clean.contains('.') || clean.contains('e') || clean.contains('E') {
        let f: f64 = clean.parse().map_err(|_| format!("invalid float `{s}`"))?;
        return if f.is_finite() { Ok(TomlValue::Float(f)) } else { Err(format!("non-finite float `{s}`")) };
    }
    clean.parse::<i64>().map(TomlValue::Int).map_err(|_| format!("unsupported TOML value `{s}`"))
}

fn is_valid_budget_amend_ref(s: &str) -> bool {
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
    match map.get(k) {
        Some(TomlValue::Str(s)) if !s.trim().is_empty() => s.clone(),
        _ => {
            errs.push(BudgetError::new(ctx, format!("missing or empty required string field `{k}`")));
            String::new()
        }
    }
}

fn req_nonempty_str_arr(map: &BTreeMap<String, TomlValue>, k: &str, ctx: &str, errs: &mut Vec<BudgetError>) -> Vec<String> {
    match map.get(k) {
        Some(TomlValue::Array(a)) if !a.is_empty() && a.iter().all(|s| !s.trim().is_empty()) => a.clone(),
        _ => {
            errs.push(BudgetError::new(ctx, format!("missing or empty required string-array field `{k}`")));
            Vec::new()
        }
    }
}

fn req_nonneg_f64(map: &BTreeMap<String, TomlValue>, k: &str, ctx: &str, errs: &mut Vec<BudgetError>) -> f64 {
    match map.get(k) {
        Some(TomlValue::Float(v)) if v.is_finite() && *v >= 0.0 => *v,
        Some(TomlValue::Int(v)) if *v >= 0 => *v as f64,
        _ => {
            errs.push(BudgetError::new(ctx, format!("expected finite non-negative number for `{k}`")));
            0.0
        }
    }
}

/// Loads and structurally validates a `registries/budgets.toml` document from a TOML string.
pub fn load_budgets_from_str(toml_text: &str) -> Result<BudgetRegistry, Vec<BudgetError>> {
    enum Sec { Root, Targets, Crate(usize) }
    let mut errors = Vec::new();
    let mut root_fields: BTreeMap<String, TomlValue> = BTreeMap::new();
    let mut targets_fields: Option<BTreeMap<String, TomlValue>> = None;
    let mut crate_tables: Vec<(usize, BTreeMap<String, TomlValue>)> = Vec::new();
    let mut sec = Sec::Root;

    let lines: Vec<&str> = toml_text.lines().collect();
    let mut idx = 0usize;
    while idx < lines.len() {
        let line_no = idx + 1;
        let cleaned = strip_toml_comment(lines[idx]).trim();
        idx += 1;
        if cleaned.is_empty() { continue; }
        if cleaned == "[[crate]]" {
            crate_tables.push((line_no, BTreeMap::new()));
            sec = Sec::Crate(crate_tables.len() - 1);
            continue;
        }
        if cleaned == "[targets]" {
            if targets_fields.is_some() {
                errors.push(BudgetError::new(format!("line {line_no}"), "duplicate `[targets]` table"));
            } else {
                targets_fields = Some(BTreeMap::new());
            }
            sec = Sec::Targets;
            continue;
        }
        if cleaned.starts_with('[') {
            errors.push(BudgetError::new(format!("line {line_no}"), format!("unexpected TOML header `{cleaned}`")));
            continue;
        }
        let Some((rk, rv_head)) = cleaned.split_once('=') else {
            errors.push(BudgetError::new(format!("line {line_no}"), format!("expected `key = value`, got `{cleaned}`")));
            continue;
        };
        let key = rk.trim().to_string();
        let mut rv = rv_head.trim().to_string();
        while unclosed_brackets(&rv) > 0 && idx < lines.len() {
            let cont = strip_toml_comment(lines[idx]).trim();
            idx += 1;
            if !cont.is_empty() { rv.push(' '); rv.push_str(cont); }
        }
        let val = match parse_toml_value(&rv) {
            Ok(v) => v,
            Err(m) => { errors.push(BudgetError::new(format!("line {line_no} key `{key}`"), m)); continue; }
        };
        let map = match sec {
            Sec::Root => &mut root_fields,
            Sec::Targets => targets_fields.get_or_insert_with(BTreeMap::new),
            Sec::Crate(ci) => &mut crate_tables[ci].1,
        };
        if map.insert(key.clone(), val).is_some() {
            errors.push(BudgetError::new(format!("line {line_no}"), format!("duplicate key `{key}`")));
        }
    }

    let schema = match root_fields.get("schema") {
        Some(TomlValue::Int(1)) => 1u64,
        Some(other) => { errors.push(BudgetError::new("schema", format!("expected `schema = 1`, got {other:?}"))); 0 }
        None => { errors.push(BudgetError::new("schema", "missing required `schema = 1`")); 0 }
    };
    check_allowed_keys(&root_fields, &["schema"], "root", &mut errors);

    let targets = targets_fields.map(|tf| {
        const TKEYS: &[&str] = &[
            "total_crates", "total_kloc_target", "ceiling_multiplier", "ceiling_kloc_target",
            "m0_first_ship_crates", "m0_full_budget_kloc_target", "m0_slice_kloc_target",
            "cx_crates", "cx_kloc_target",
        ];
        check_allowed_keys(&tf, TKEYS, "[targets]", &mut errors);
        let req_u = |k: &str, errs: &mut Vec<BudgetError>| match tf.get(k) {
            Some(TomlValue::Int(v)) if *v >= 0 => *v as usize,
            _ => { errs.push(BudgetError::new(format!("[targets].{k}"), "expected non-negative integer")); 0 }
        };
        BudgetTargets {
            total_crates: req_u("total_crates", &mut errors),
            total_kloc_target: req_nonneg_f64(&tf, "total_kloc_target", "[targets]", &mut errors),
            ceiling_multiplier: req_nonneg_f64(&tf, "ceiling_multiplier", "[targets]", &mut errors),
            ceiling_kloc_target: req_nonneg_f64(&tf, "ceiling_kloc_target", "[targets]", &mut errors),
            m0_first_ship_crates: req_u("m0_first_ship_crates", &mut errors),
            m0_full_budget_kloc_target: req_nonneg_f64(&tf, "m0_full_budget_kloc_target", "[targets]", &mut errors),
            m0_slice_kloc_target: req_nonneg_f64(&tf, "m0_slice_kloc_target", "[targets]", &mut errors),
            cx_crates: req_nonempty_str_arr(&tf, "cx_crates", "[targets]", &mut errors),
            cx_kloc_target: req_nonneg_f64(&tf, "cx_kloc_target", "[targets]", &mut errors),
        }
    });

    const CKEYS: &[&str] = &[
        "crate", "layer", "subsystem", "main_deps", "kloc_target",
        "first_ship", "first_ship_slices", "status", "contract", "budget_amend",
    ];
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut rows = Vec::with_capacity(crate_tables.len());

    for (row_idx, (line_no, map)) in crate_tables.into_iter().enumerate() {
        let crate_name = match map.get("crate") {
            Some(TomlValue::Str(s)) if !s.trim().is_empty() => s.clone(),
            _ => {
                errors.push(BudgetError::new(format!("crate[{row_idx}]@line:{line_no}"), "missing or empty required field `crate`"));
                continue;
            }
        };
        check_allowed_keys(&map, CKEYS, &crate_name, &mut errors);
        if !seen.insert(crate_name.clone()) {
            errors.push(BudgetError::new(&crate_name, format!("duplicate crate row `{crate_name}` (line {line_no})")));
        }

        let layer = match map.get("layer") {
            Some(TomlValue::Str(s)) => Layer::parse(s).unwrap_or_else(|| {
                errors.push(BudgetError::new(&crate_name, format!("invalid `layer` = \"{s}\" (expected S0, R, K, E, V, H, U, T, or satellite)")));
                Layer::S0
            }),
            _ => { errors.push(BudgetError::new(&crate_name, "missing required string field `layer`")); Layer::S0 }
        };
        let subsystem = req_nonempty_str(&map, "subsystem", &crate_name, &mut errors);
        let main_deps = req_nonempty_str_arr(&map, "main_deps", &crate_name, &mut errors);
        let kloc_target = match map.get("kloc_target") {
            Some(TomlValue::Float(v)) if v.is_finite() && *v > 0.0 => *v,
            Some(TomlValue::Int(v)) if *v > 0 => *v as f64,
            Some(other) => { errors.push(BudgetError::new(&crate_name, format!("invalid `kloc_target` = {other:?} (must be positive finite float TARGET)"))); 0.0 }
            None => { errors.push(BudgetError::new(&crate_name, "missing required field `kloc_target`")); 0.0 }
        };
        let first_ship = match map.get("first_ship") {
            Some(TomlValue::Str(s)) => Milestone::parse(s).unwrap_or_else(|| {
                errors.push(BudgetError::new(&crate_name, format!("invalid `first_ship` = \"{s}\" (expected M0..M6)")));
                Milestone::M0
            }),
            _ => { errors.push(BudgetError::new(&crate_name, "missing required field `first_ship` (expected M0..M6)")); Milestone::M0 }
        };
        let first_ship_slices = req_nonempty_str_arr(&map, "first_ship_slices", &crate_name, &mut errors);
        let status = match map.get("status") {
            Some(TomlValue::Str(s)) => CrateStatus::parse(s).unwrap_or_else(|| {
                errors.push(BudgetError::new(&crate_name, format!("invalid `status` = \"{s}\" (expected `active` or `planned`)")));
                CrateStatus::Planned
            }),
            _ => { errors.push(BudgetError::new(&crate_name, "missing required field `status` (expected `active` or `planned`)")); CrateStatus::Planned }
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

/// Verifies on disk that every `status = "active"` row in `registry` points to an existing
/// relative ten-section `CONTRACT.md` under `repo_root` that passes `validate_contract_filled`.
pub fn verify_active_contracts(registry: &BudgetRegistry, repo_root: &Path) -> Result<(), Vec<BudgetError>> {
    let mut errors = Vec::new();
    for row in &registry.crates {
        if row.status != CrateStatus::Active { continue; }
        let Some(rel_path) = &row.contract else {
            errors.push(BudgetError::new(&row.crate_name, "active crate missing `contract` path"));
            continue;
        };
        if !is_safe_relative_contract_path(rel_path) {
            errors.push(BudgetError::new(&row.crate_name, format!("unsafe `contract` path \"{rel_path}\"")));
            continue;
        }
        let full_path = repo_root.join(rel_path);
        if let Err(contract_errs) = validate_contract_file(&full_path, true) {
            for ce in contract_errs {
                errors.push(BudgetError::new(format!("{} ({rel_path})", row.crate_name), ce.to_string()));
            }
        }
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

/// Reconciles every row of `registry` cell by cell (`crate`, `layer`, `subsystem`, `main_deps`,
/// `kloc_target`, `first_ship`, `first_ship_slices`) against the parsed §42.3 Markdown table.
pub fn reconcile_against_crate_map(
    registry: &BudgetRegistry,
    crate_map_md: &str,
    require_exact_75: bool,
) -> Result<(), Vec<ReconcileError>> {
    let canonical = parse_crate_map_markdown(crate_map_md).map_err(|msg| {
        vec![ReconcileError { crate_name: "<crate-map>".to_string(), cell: "table".to_string(), message: msg }]
    })?;
    let mut errors = Vec::new();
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
        if (act.kloc_target - exp.kloc_target).abs() > 1e-9 {
            push_err(&mut errors, &exp.crate_name, "kloc_target", format!("expected {:.1}, observed {:.1}", exp.kloc_target, act.kloc_target));
        }
        if act.first_ship != exp.first_ship {
            push_err(&mut errors, &exp.crate_name, "first_ship", format!("expected `{}`, observed `{}`", exp.first_ship, act.first_ship));
        }
        if act.first_ship_slices != exp.first_ship_slices {
            push_err(&mut errors, &exp.crate_name, "first_ship_slices", format!("expected {:?}, observed {:?}", exp.first_ship_slices, act.first_ship_slices));
        }
    }
    if errors.is_empty() { Ok(()) } else { Err(errors) }
}

// ---------------------------------------------------------------------------
// Std-only JSON parser & §42.4 golden totals verifier
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
enum JsonVal { Null, Bool(bool), Num(f64), Str(String), Arr(Vec<JsonVal>), Obj(BTreeMap<String, JsonVal>) }

impl JsonVal {
    fn as_obj(&self) -> Option<&BTreeMap<String, JsonVal>> { if let Self::Obj(m) = self { Some(m) } else { None } }
    fn as_str(&self) -> Option<&str> { if let Self::Str(s) = self { Some(s) } else { None } }
    fn as_f64(&self) -> Option<f64> { if let Self::Num(n) = self { Some(*n) } else { None } }
    fn as_usize(&self) -> Option<usize> {
        if let Self::Num(n) = self { if *n >= 0.0 && (*n - n.trunc()).abs() == 0.0 { return Some(*n as usize); } }
        None
    }
    fn as_arr(&self) -> Option<&[JsonVal]> { if let Self::Arr(a) = self { Some(a) } else { None } }
}

struct JsonParser<'a> { src: &'a [u8], pos: usize }

impl<'a> JsonParser<'a> {
    fn skip_ws(&mut self) {
        while self.pos < self.src.len() && matches!(self.src[self.pos], b' ' | b'\n' | b'\r' | b'\t') { self.pos += 1; }
    }
    fn peek(&self) -> Option<u8> { self.src.get(self.pos).copied() }
    fn expect_lit(&mut self, lit: &[u8], val: JsonVal) -> Result<JsonVal, String> {
        if self.src[self.pos..].starts_with(lit) { self.pos += lit.len(); Ok(val) } else { Err(format!("bad literal @{}", self.pos)) }
    }
    fn parse_str(&mut self) -> Result<String, String> {
        if self.peek() != Some(b'"') { return Err(format!("expected `\"` @{}", self.pos)); }
        self.pos += 1;
        let rest = std::str::from_utf8(&self.src[self.pos..]).map_err(|e| e.to_string())?;
        let mut out = String::new();
        let mut chars = rest.char_indices();
        while let Some((rel, ch)) = chars.next() {
            match ch {
                '"' => { self.pos += rel + 1; return Ok(out); }
                '\\' => match chars.next().map(|(_, c)| c) {
                    Some('"') => out.push('"'), Some('\\') => out.push('\\'), Some('/') => out.push('/'),
                    Some('b') => out.push('\u{0008}'), Some('f') => out.push('\u{000C}'),
                    Some('n') => out.push('\n'), Some('r') => out.push('\r'), Some('t') => out.push('\t'),
                    Some('u') => out.push(decode_hex_scalar(&mut chars, 4)?),
                    other => return Err(format!("bad JSON escape {other:?}")),
                },
                o => out.push(o),
            }
        }
        Err("unterminated JSON string".to_string())
    }
    fn parse_num(&mut self) -> Result<JsonVal, String> {
        let start = self.pos;
        while self.pos < self.src.len() && matches!(self.src[self.pos], b'-' | b'+' | b'.' | b'e' | b'E' | b'0'..=b'9') {
            self.pos += 1;
        }
        let s = std::str::from_utf8(&self.src[start..self.pos]).map_err(|e| e.to_string())?;
        let n: f64 = s.parse().map_err(|_| format!("bad JSON number `{s}`"))?;
        if n.is_finite() { Ok(JsonVal::Num(n)) } else { Err(format!("non-finite JSON number `{s}`")) }
    }
    fn parse_val(&mut self) -> Result<JsonVal, String> {
        self.skip_ws();
        match self.peek() {
            Some(b'{') => {
                self.pos += 1;
                let mut m = BTreeMap::new();
                self.skip_ws();
                if self.peek() == Some(b'}') { self.pos += 1; return Ok(JsonVal::Obj(m)); }
                loop {
                    self.skip_ws();
                    let k = self.parse_str()?;
                    self.skip_ws();
                    if self.peek() != Some(b':') { return Err(format!("expected `:` after `{k}`")); }
                    self.pos += 1;
                    let v = self.parse_val()?;
                    m.insert(k, v);
                    self.skip_ws();
                    match self.peek() {
                        Some(b',') => self.pos += 1,
                        Some(b'}') => { self.pos += 1; return Ok(JsonVal::Obj(m)); }
                        _ => return Err(format!("expected `,` or `}}` @{}", self.pos)),
                    }
                }
            }
            Some(b'[') => {
                self.pos += 1;
                let mut a = Vec::new();
                self.skip_ws();
                if self.peek() == Some(b']') { self.pos += 1; return Ok(JsonVal::Arr(a)); }
                loop {
                    a.push(self.parse_val()?);
                    self.skip_ws();
                    match self.peek() {
                        Some(b',') => self.pos += 1,
                        Some(b']') => { self.pos += 1; return Ok(JsonVal::Arr(a)); }
                        _ => return Err(format!("expected `,` or `]` @{}", self.pos)),
                    }
                }
            }
            Some(b'"') => self.parse_str().map(JsonVal::Str),
            Some(b't') => self.expect_lit(b"true", JsonVal::Bool(true)),
            Some(b'f') => self.expect_lit(b"false", JsonVal::Bool(false)),
            Some(b'n') => self.expect_lit(b"null", JsonVal::Null),
            Some(b'-') | Some(b'0'..=b'9') => self.parse_num(),
            _ => Err(format!("unexpected JSON token @{}", self.pos)),
        }
    }
}

fn parse_json(s: &str) -> Result<JsonVal, String> {
    let mut p = JsonParser { src: s.as_bytes(), pos: 0 };
    let v = p.parse_val()?;
    p.skip_ws();
    if p.pos != p.src.len() { return Err(format!("trailing JSON @{}", p.pos)); }
    Ok(v)
}

fn check_u(errs: &mut Vec<String>, label: &str, act: usize, exp: Option<usize>) {
    if exp != Some(act) { errs.push(format!("{label} mismatch: expected {exp:?}, computed {act}")); }
}

fn check_f(errs: &mut Vec<String>, label: &str, act: f64, exp: Option<f64>) {
    if !exp.is_some_and(|e| (act - e).abs() <= 1e-9) {
        errs.push(format!("{label} mismatch: expected {exp:?}, computed {act:.2}"));
    }
}

/// Verifies recomputed `ComputedTotals` (and optional `[targets]` metadata + golden BLAKE3 pin)
/// against `data/golden/bd-002/totals-42.4.json`.
pub fn verify_totals_against_golden(
    totals: &ComputedTotals,
    targets: Option<&BudgetTargets>,
    observed_crate_map_blake3: Option<&str>,
    totals_json: &str,
) -> Result<(), Vec<String>> {
    let doc = parse_json(totals_json).map_err(|e| vec![format!("totals-42.4.json parse error: {e}")])?;
    let Some(root) = doc.as_obj() else { return Err(vec!["totals-42.4.json root must be an object".to_string()]); };
    let mut errs = Vec::new();

    if let Some(obs_b3) = observed_crate_map_blake3 {
        let exp_b3 = root.get("crate_map_blake3").and_then(JsonVal::as_str).unwrap_or("");
        let want = format!("blake3:{obs_b3}");
        if exp_b3 != want {
            errs.push(format!("totals-42.4.json crate_map_blake3 mismatch: golden `{exp_b3}`, actual `{want}`"));
        }
    }

    if let Some(bl) = root.get("by_layer").and_then(JsonVal::as_obj) {
        let (mut lc, mut lk) = (0usize, 0.0f64);
        for layer in Layer::ALL {
            let k = layer.as_str();
            let act = totals.by_layer[&layer];
            lc += act.crates;
            lk += act.kloc_target;
            if let Some(e) = bl.get(k).and_then(JsonVal::as_obj) {
                check_u(&mut errs, &format!("by_layer.{k}.crates"), act.crates, e.get("crates").and_then(JsonVal::as_usize));
                check_f(&mut errs, &format!("by_layer.{k}.kloc_target"), act.kloc_target, e.get("kloc_target").and_then(JsonVal::as_f64));
            } else { errs.push(format!("totals-42.4.json missing by_layer.{k}")); }
        }
        if let Some(ut) = bl.get("U+T").and_then(JsonVal::as_obj) {
            check_u(&mut errs, "by_layer.U+T.crates", totals.u_plus_t.crates, ut.get("crates").and_then(JsonVal::as_usize));
            check_f(&mut errs, "by_layer.U+T.kloc_target", totals.u_plus_t.kloc_target, ut.get("kloc_target").and_then(JsonVal::as_f64));
        } else { errs.push("totals-42.4.json missing by_layer.U+T".to_string()); }
        if lc != totals.total_crates || (lk - totals.total_kloc_target).abs() > 1e-9 {
            errs.push(format!("layer sum ({lc}/{lk:.1}) != grand total ({}/{:.1})", totals.total_crates, totals.total_kloc_target));
        }
        if let Some(tot) = bl.get("total").and_then(JsonVal::as_obj) {
            check_u(&mut errs, "by_layer.total.crates", totals.total_crates, tot.get("crates").and_then(JsonVal::as_usize));
            check_f(&mut errs, "by_layer.total.kloc_target", totals.total_kloc_target, tot.get("kloc_target").and_then(JsonVal::as_f64));
        } else { errs.push("totals-42.4.json missing by_layer.total".to_string()); }
    } else { errs.push("totals-42.4.json missing `by_layer`".to_string()); }

    if let Some(bm) = root.get("by_first_ship_milestone").and_then(JsonVal::as_obj) {
        for m in Milestone::ALL {
            let k = m.as_str();
            let act = totals.by_milestone[&m];
            if let Some(e) = bm.get(k).and_then(JsonVal::as_obj) {
                check_u(&mut errs, &format!("by_milestone.{k}.crates"), act.crates, e.get("crates").and_then(JsonVal::as_usize));
                check_f(&mut errs, &format!("by_milestone.{k}.kloc_target"), act.kloc_target, e.get("kloc_target").and_then(JsonVal::as_f64));
                check_f(&mut errs, &format!("by_milestone.{k}.cumulative"), act.cumulative_kloc_target, e.get("cumulative_kloc_target").and_then(JsonVal::as_f64));
            } else { errs.push(format!("totals-42.4.json missing by_first_ship_milestone.{k}")); }
        }
    } else { errs.push("totals-42.4.json missing `by_first_ship_milestone`".to_string()); }

    if let Some(to) = root.get("targets").and_then(JsonVal::as_obj) {
        check_u(&mut errs, "cx_crates_count", totals.cx_crates_count, to.get("cx_crates_count").and_then(JsonVal::as_usize));
        check_f(&mut errs, "cx_kloc_target", totals.cx_kloc_target, to.get("cx_kloc_target").and_then(JsonVal::as_f64));
        if let Some(rt) = targets {
            check_u(&mut errs, "[targets].total_crates", rt.total_crates, Some(totals.total_crates));
            check_f(&mut errs, "[targets].total_kloc_target", rt.total_kloc_target, to.get("total_kloc_target").and_then(JsonVal::as_f64));
            check_f(&mut errs, "[targets].ceiling_multiplier", rt.ceiling_multiplier, to.get("ceiling_multiplier").and_then(JsonVal::as_f64));
            check_f(&mut errs, "[targets].ceiling_kloc_target", rt.ceiling_kloc_target, to.get("ceiling_kloc_target").and_then(JsonVal::as_f64));
            check_u(&mut errs, "[targets].m0_first_ship_crates", rt.m0_first_ship_crates, to.get("m0_first_ship_crates").and_then(JsonVal::as_usize));
            check_f(&mut errs, "[targets].m0_full_budget_kloc_target", rt.m0_full_budget_kloc_target, to.get("m0_full_budget_kloc_target").and_then(JsonVal::as_f64));
            check_f(&mut errs, "[targets].m0_slice_kloc_target", rt.m0_slice_kloc_target, to.get("m0_slice_kloc_target").and_then(JsonVal::as_f64));
            check_f(&mut errs, "[targets].cx_kloc_target", rt.cx_kloc_target, to.get("cx_kloc_target").and_then(JsonVal::as_f64));
            if let Some(arr) = to.get("cx_crates").and_then(JsonVal::as_arr) {
                let exp_cx: Vec<&str> = arr.iter().filter_map(JsonVal::as_str).collect();
                let got_cx: Vec<&str> = rt.cx_crates.iter().map(String::as_str).collect();
                if got_cx != exp_cx { errs.push(format!("[targets].cx_crates mismatch: expected {exp_cx:?}, got {got_cx:?}")); }
            }
        }
    } else { errs.push("totals-42.4.json missing `targets`".to_string()); }

    if errs.is_empty() { Ok(()) } else { Err(errs) }
}

// ---------------------------------------------------------------------------
// CLI subcommands: `check-contract` and `check-budgets`
// ---------------------------------------------------------------------------

fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""), '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"), '\r' => out.push_str("\\r"), '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

pub fn run_check_contract(args: &[String]) -> ExitCode {
    let (mut require_filled, mut json_out) = (false, false);
    let mut paths: Vec<PathBuf> = Vec::new();
    for arg in args {
        match arg.as_str() {
            "--filled" | "--strict" => require_filled = true,
            "--json" => json_out = true,
            "-h" | "--help" => {
                eprintln!("Usage: cargo run -p xtask -- check-contract [--filled] [--json] [<path>...]");
                return ExitCode::SUCCESS;
            }
            f if f.starts_with('-') => { eprintln!("check-contract: unknown option `{f}`"); return ExitCode::from(2); }
            p => paths.push(PathBuf::from(p)),
        }
    }
    let targets: Vec<(PathBuf, bool)> = if paths.is_empty() {
        let mut list = vec![(PathBuf::from("docs/templates/CONTRACT.md"), require_filled)];
        if let Ok(reg) = load_budgets_from_path(Path::new("registries/budgets.toml"), None) {
            for row in reg.active_crates() {
                if let Some(c) = &row.contract { list.push((PathBuf::from(c), true)); }
            }
        }
        list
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

fn next_arg_path(args: &[String], i: &mut usize, flag: &str) -> Result<PathBuf, ExitCode> {
    *i += 1;
    args.get(*i).map(PathBuf::from).ok_or_else(|| {
        eprintln!("check-budgets: {flag} requires a path");
        ExitCode::from(2)
    })
}

pub fn run_check_budgets(args: &[String]) -> ExitCode {
    let mut budgets_path = PathBuf::from("registries/budgets.toml");
    let mut golden_map_path = PathBuf::from("data/golden/bd-002/crate-map-42.3.md");
    let mut golden_totals_path = PathBuf::from("data/golden/bd-002/totals-42.4.json");
    let mut repo_root = PathBuf::from(".");
    let (mut json_out, mut verify_pin, mut check_active) = (false, true, true);

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--budgets" => match next_arg_path(args, &mut i, "--budgets") { Ok(p) => budgets_path = p, Err(c) => return c },
            "--golden-map" => match next_arg_path(args, &mut i, "--golden-map") { Ok(p) => golden_map_path = p, Err(c) => return c },
            "--golden-totals" => match next_arg_path(args, &mut i, "--golden-totals") { Ok(p) => golden_totals_path = p, Err(c) => return c },
            "--repo-root" => match next_arg_path(args, &mut i, "--repo-root") { Ok(p) => repo_root = p, Err(c) => return c },
            "--no-pin-check" => verify_pin = false,
            "--no-contract-files" => check_active = false,
            "--json" => json_out = true,
            "--hash" => match next_arg_path(args, &mut i, "--hash") {
                Ok(p) => match fs::read(&p) {
                    Ok(b) => { println!("blake3:{}", blake3_hex(&b)); return ExitCode::SUCCESS; }
                    Err(e) => { eprintln!("check-budgets: failed to read `{}`: {e}", p.display()); return ExitCode::from(1); }
                },
                Err(c) => return c,
            },
            "-h" | "--help" => {
                eprintln!("Usage: cargo run -p xtask -- check-budgets [--budgets <p>] [--golden-map <p>] [--golden-totals <p>] [--repo-root <p>] [--no-pin-check] [--no-contract-files] [--json] [--hash <p>]");
                return ExitCode::SUCCESS;
            }
            other => { eprintln!("check-budgets: unknown argument `{other}`"); return ExitCode::from(2); }
        }
        i += 1;
    }

    let mut errors: Vec<String> = Vec::new();
    let registry = match load_budgets_from_path(&budgets_path, check_active.then_some(repo_root.as_path())) {
        Ok(reg) => reg,
        Err(errs) => {
            errors.extend(errs.into_iter().map(|e| e.to_string()));
            return emit_budgets_result(json_out, &budgets_path, None, &errors);
        }
    };

    let map_bytes = match fs::read(&golden_map_path) {
        Ok(b) => b,
        Err(e) => {
            errors.push(format!("failed to read golden crate map `{}`: {e}", golden_map_path.display()));
            return emit_budgets_result(json_out, &budgets_path, None, &errors);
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
            return emit_budgets_result(json_out, &budgets_path, None, &errors);
        }
    };

    if let Err(rec_errs) = reconcile_against_crate_map(&registry, &map_md, true) {
        errors.extend(rec_errs.into_iter().map(|e| e.to_string()));
    }

    let totals = registry.compute_totals();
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

    emit_budgets_result(json_out, &budgets_path, Some((&registry, &totals, &map_digest)), &errors)
}

fn emit_budgets_result(
    json_out: bool,
    budgets_path: &Path,
    summary: Option<(&BudgetRegistry, &ComputedTotals, &str)>,
    errors: &[String],
) -> ExitCode {
    let passed = errors.is_empty();
    if json_out {
        let es: Vec<String> = errors.iter().map(|e| json_escape(e)).collect();
        if let Some((reg, tot, digest)) = summary {
            let m0 = tot.by_milestone[&Milestone::M0];
            println!(
                "{{\"check\":\"check-budgets\",\"path\":{},\"verdict\":\"{}\",\"crates\":{},\"active\":{},\"planned\":{},\"total_kloc_target\":{:.1},\"m0_crates\":{},\"m0_kloc_target\":{:.1},\"cx_crates\":{},\"cx_kloc_target\":{:.1},\"crate_map_blake3\":\"blake3:{digest}\",\"errors\":[{}]}}",
                json_escape(&budgets_path.display().to_string()),
                if passed { "PASS" } else { "FAIL" },
                tot.total_crates, reg.active_crates().count(), reg.planned_crates().count(),
                tot.total_kloc_target, m0.crates, m0.kloc_target,
                tot.cx_crates_count, tot.cx_kloc_target, es.join(",")
            );
        } else {
            println!(
                "{{\"check\":\"check-budgets\",\"path\":{},\"verdict\":\"FAIL\",\"errors\":[{}]}}",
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

    #[test]
    fn blake3_official_vectors() {
        let vectors: &[(usize, &str)] = &[
            (0, "af1349b9f5f9a1a6a0404dea36dcc9499bcb25c9adc112b7cc9a93cae41f3262"),
            (1, "2d3adedff11b61f14c886e35afa036736dcd87a74d27b5c1510225d0f592e213"),
            (63, "e9bc37a594daad83be9470df7f7b3798297c3d834ce80ba85d6e207627b7db7b"),
            (64, "4eed7141ea4a5cd4b788606bd23f46e212af9cacebacdc7d1f4c6dc7f2511b98"),
            (65, "de1e5fa0be70df6d2be8fffd0e99ceaa8eb6e8c93a63f2d8d1c30ecb6b263dee"),
            (1024, "42214739f095a406f3fc83deb889744ac00df831c10daa55189b5d121c855af7"),
            (1025, "d00278ae47eb27b34faecf67b4fe263f82d5412916c1ffd97c8cb7fb814b8444"),
            (2048, "e776b6028c7cd22a4d0ba182a8bf62205d2ef576467e838ed6f2529b85fba24a"),
            (2049, "5f4d72f40d7a5f82b15ca2b2e44b1de3c2ef86c426c95c1af0b6879522563030"),
            (4096, "015094013f57a5277b59d8475c0501042c0b642e531b0a1c8f58d2163229e969"),
            (10240, "dccc225642830d32489c56d1e65478fb790324dc9ebbcc0de9aaa64944e6fe7e"),
        ];
        for &(len, expected) in vectors {
            let data: Vec<u8> = (0..len).map(|i| (i % 251) as u8).collect();
            assert_eq!(blake3_hex(&data), expected, "BLAKE3 mismatch at len {len}");
        }
    }

    #[test]
    fn contract_headings_ok() {
        let minimal = minimal_ten_section_template();
        let validated = validate_contract_headings(&minimal).expect("ten headings in order must pass");
        assert_eq!(validated.sections.len(), 10);
        for (sec, &expected) in validated.sections.iter().zip(&REQUIRED_CONTRACT_HEADINGS) {
            assert_eq!(sec.heading, expected);
        }
        let tpl = validate_contract_file(&repo_root().join("docs/templates/CONTRACT.md"), true)
            .expect("docs/templates/CONTRACT.md must validate");
        assert_eq!(tpl.sections.len(), 10);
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
        let sample = "schema = 1\n\
            [[crate]]\ncrate = \"fpline-core\"\nlayer = \"S0\"\nsubsystem = \"Trench\"\n\
            main_deps = [\"std\"]\nkloc_target = 8.0\nfirst_ship = \"M0\"\nfirst_ship_slices = [\"M0\"]\nstatus = \"planned\"\n\
            [[crate]]\ncrate = \"fpline-core\"\nlayer = \"S0\"\nsubsystem = \"Trench\"\n\
            main_deps = [\"std\"]\nkloc_target = 8.0\nfirst_ship = \"M0\"\nfirst_ship_slices = [\"M0\"]\nstatus = \"planned\"\n";
        let errs = load_budgets_from_str(sample).expect_err("duplicate fpline-core must fail");
        assert!(errs.iter().any(|e| e.context == "fpline-core" && e.message.contains("duplicate")));
    }

    #[test]
    fn budget_row_no_milestone() {
        let sample = "schema = 1\n[[crate]]\ncrate = \"fpline-core\"\nlayer = \"S0\"\nsubsystem = \"Trench\"\n\
            main_deps = [\"std\"]\nkloc_target = 8.0\nfirst_ship_slices = [\"M0\"]\nstatus = \"planned\"\n";
        let errs = load_budgets_from_str(sample).expect_err("missing first_ship must fail");
        assert!(errs.iter().any(|e| e.message.contains("first_ship")));
    }

    #[test]
    fn budget_row_bad_layer() {
        let sample = "schema = 1\n[[crate]]\ncrate = \"fpline-core\"\nlayer = \"Q\"\nsubsystem = \"Trench\"\n\
            main_deps = [\"std\"]\nkloc_target = 8.0\nfirst_ship = \"M0\"\nfirst_ship_slices = [\"M0\"]\nstatus = \"planned\"\n";
        let errs = load_budgets_from_str(sample).expect_err("layer = Q must fail");
        assert!(errs.iter().any(|e| e.message.contains("layer") && e.message.contains("\"Q\"")));
    }

    #[test]
    fn budget_active_without_contract() {
        let sample = "schema = 1\n[[crate]]\ncrate = \"fpline-core\"\nlayer = \"S0\"\nsubsystem = \"Trench\"\n\
            main_deps = [\"std\"]\nkloc_target = 8.0\nfirst_ship = \"M0\"\nfirst_ship_slices = [\"M0\"]\nstatus = \"active\"\n";
        let errs = load_budgets_from_str(sample).expect_err("active without contract must fail");
        assert!(errs.iter().any(|e| e.context == "fpline-core" && e.message.contains("contract")));
    }

    #[test]
    fn budget_rejects_path_traversal_in_contract() {
        for bad in ["../etc/passwd", "/etc/passwd"] {
            let sample = format!(
                "schema = 1\n[[crate]]\ncrate = \"fpline-core\"\nlayer = \"S0\"\nsubsystem = \"Trench\"\n\
                 main_deps = [\"std\"]\nkloc_target = 8.0\nfirst_ship = \"M0\"\nfirst_ship_slices = [\"M0\"]\n\
                 status = \"active\"\ncontract = \"{bad}\"\n"
            );
            let errs = load_budgets_from_str(&sample).expect_err("unsafe contract path must fail");
            assert!(errs.iter().any(|e| e.message.contains("contract")));
        }
    }

    #[test]
    fn budget_count() {
        let root = repo_root();
        let reg = load_budgets_from_path(&root.join("registries/budgets.toml"), Some(&root))
            .expect("real registries/budgets.toml must load and validate");
        assert_eq!(reg.schema, 1);
        assert_eq!(reg.crates.len(), 75);
        assert!(reg.by_name("fpline-authz").is_some(), "fpline-authz must be present");
        let totals = reg.compute_totals();
        assert_eq!(totals.total_crates, 75);
        assert_eq!(totals.total_kloc_target, 653.0);
        assert_eq!(totals.by_milestone[&Milestone::M0].crates, 31);
        assert_eq!(totals.by_milestone[&Milestone::M0].kloc_target, 290.0);
        assert_eq!(totals.cx_crates_count, 8);
        assert_eq!(totals.cx_kloc_target, 75.0);
        let active: Vec<&str> = reg.active_crates().map(|r| r.crate_name.as_str()).collect();
        assert_eq!(active, vec!["xtask"]);
        assert_eq!(reg.planned_crates().count(), 74);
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
            reconcile_against_crate_map(&perm, &map_md, true).expect("reordered rows must reconcile");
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
                let errs = reconcile_against_crate_map(&mutated, &map_md, exact)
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
        reconcile_against_crate_map(&reg, &map_md, true).expect("cell-by-cell reconciliation must pass");
        verify_totals_against_golden(&reg.compute_totals(), reg.targets.as_ref(), Some(&digest), &totals_json)
            .expect("§42.4 totals must match golden");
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
        let errs = reconcile_against_crate_map(&reg, &map_md, true).expect_err("76th crate must fail");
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
        let errs = reconcile_against_crate_map(&reg, &map_md, true).expect_err("swapped milestone must fail");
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
        let errs = reconcile_against_crate_map(&reg, &map_md, true).expect_err("equal-and-opposite kLOC must fail");
        assert!(errs.iter().any(|e| e.crate_name == "fpline-core" && e.cell == "kloc_target"));
        assert!(errs.iter().any(|e| e.crate_name == "fpline-formats" && e.cell == "kloc_target"));
    }

    #[test]
    fn neg_dropped_dep_clause_fa_bridge() {
        let root = repo_root();
        let map_md = fs::read_to_string(root.join("data/golden/bd-002/crate-map-42.3.md")).expect("read map");
        let reg = load_budgets_from_path(&root.join("data/fixtures/bd-002/budgets-dropped-dep-clause.toml"), None).expect("parse");
        let errs = reconcile_against_crate_map(&reg, &map_md, true).expect_err("dropped dep clause must fail");
        assert!(errs.iter().any(|e| e.crate_name == "fpline-fa-bridge" && e.cell == "main_deps" && e.message.contains("fpline-books")));
    }

    #[test]
    fn neg_active_crate_missing_contract_file_on_disk() {
        let root = repo_root();
        let reg_missing = load_budgets_from_str(
            "schema = 1\n[[crate]]\ncrate = \"fpline-core\"\nlayer = \"S0\"\nsubsystem = \"Trench\"\n\
             main_deps = [\"std\"]\nkloc_target = 8.0\nfirst_ship = \"M0\"\nfirst_ship_slices = [\"M0\"]\n\
             status = \"active\"\ncontract = \"crates/fpline-core/DOES_NOT_EXIST_CONTRACT.md\"\n",
        ).expect("parses syntactically");
        let errs = verify_active_contracts(&reg_missing, &root).expect_err("missing on-disk contract must fail");
        assert!(errs.iter().any(|e| e.context.contains("fpline-core")));

        let reg_incomplete = load_budgets_from_str(
            "schema = 1\n[[crate]]\ncrate = \"fpline-core\"\nlayer = \"S0\"\nsubsystem = \"Trench\"\n\
             main_deps = [\"std\"]\nkloc_target = 8.0\nfirst_ship = \"M0\"\nfirst_ship_slices = [\"M0\"]\n\
             status = \"active\"\ncontract = \"data/fixtures/bd-002/contract-omitted-known-gaps.md\"\n",
        ).expect("parses syntactically");
        let errs2 = verify_active_contracts(&reg_incomplete, &root).expect_err("9-section on-disk contract must fail");
        assert!(errs2.iter().any(|e| e.context.contains("fpline-core") && e.message.contains("known gaps")));
    }
}
