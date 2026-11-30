#![forbid(unsafe_code)]

//! BD-007: `xtask check-flags` — static enforcement of the ten D-02 hard-false flags
//! (§6.5, ADR-LEAD-01, INV-CORE-06, INV-SUB-27, MOR C049/C118, GATE-CORE-02/M0/static,
//! and static `filing_claim` forwarding to GATE-FILE-04 / BD-091).
//!
//! Std-only; reuses `crate::{hash, json, toml_lite}`, `crate::check_deps::parse_build_profiles_toml`,
//! and `crate::check_cx::{jnum, jobj, jstr, jstr_arr}`. Emits CI diagnostics only (never `FPLINE-REF-*`).

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use crate::check_cx::{jnum, jobj, jstr, jstr_arr};
use crate::check_deps::parse_build_profiles_toml;
use crate::hash::blake3::prefixed_digest as blake3_digest;
use crate::json::{self, Json};
use crate::toml_lite::{self, Value as TomlValue};

/// Pinned BLAKE3 digest of `data/golden/bd-007/flags-6.5.toml`.
pub const PINNED_FLAGS_GOLDEN_BLAKE3: &str =
    "blake3:400b46db4e68234cd718ea50f55e31f596e3a79e6e8b59dc49abb108e57099f2";

/// The ten canonical D-02 hard-false flags in exact §6.5 order (ADR-LEAD-01).
pub const CANONICAL_FLAGS_6_5: [&str; 10] = [
    "execution_authorized",
    "integrity_signoff",
    "maop_of_record_claim",
    "regulatory_compliance_claim",
    "custody_transfer_certified",
    "filing_claim",
    "return_to_service",
    "tariff_effectiveness_claim",
    "hca_designation",
    "no_leak_claim",
];

/// Retired aliases from `REGISTRIES.md` §5 mapped to their canonical spelling.
pub const CANONICAL_RETIRED_ALIASES: [(&str, &str); 3] = [
    ("return_to_service_authorized", "return_to_service"),
    ("hca_designation_of_record", "hca_designation"),
    ("leak_absence_claim", "no_leak_claim"),
];

// ============================================================================
// Shared Compact Std-Only Rust Lexer & Workspace File Discovery (BD-007)
// ============================================================================

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum TokKind {
    Ident(String),
    Str(String),
    PathSep,
    Arrow,
    EqEq,
    Ne,
    Le,
    Ge,
    Punct(char),
}

#[derive(Debug, Clone)]
pub(crate) struct Tok {
    pub(crate) kind: TokKind,
    pub(crate) line: usize,
    pub(crate) col: usize,
}

fn is_id_start(c: char) -> bool { c == '_' || c.is_alphabetic() }
fn is_id_cont(c: char) -> bool { c == '_' || c.is_alphanumeric() }

/// Lexes Rust source into identifiers, decoded string literals, and punctuation tokens,
/// skipping `//` and nested `/* */` comments and char literals without confusing `'a` lifetimes.
pub(crate) fn lex_rust(src: &str) -> Vec<Tok> {
    let cs: Vec<char> = src.chars().collect();
    let (n, mut i, mut line, mut col) = (cs.len(), 0usize, 1usize, 1usize);
    let mut out = Vec::new();
    let step = |i: &mut usize, line: &mut usize, col: &mut usize| -> Option<char> {
        let ch = *cs.get(*i)?;
        *i += 1;
        if ch == '\n' { *line += 1; *col = 1; } else { *col += 1; }
        Some(ch)
    };
    while i < n {
        let ch = cs[i];
        if ch.is_whitespace() { step(&mut i, &mut line, &mut col); continue; }
        if ch == '/' && cs.get(i + 1) == Some(&'/') {
            while i < n && cs[i] != '\n' { step(&mut i, &mut line, &mut col); }
            continue;
        }
        if ch == '/' && cs.get(i + 1) == Some(&'*') {
            step(&mut i, &mut line, &mut col); step(&mut i, &mut line, &mut col);
            let mut depth = 1usize;
            while i < n && depth > 0 {
                if cs[i] == '/' && cs.get(i + 1) == Some(&'*') {
                    depth += 1; step(&mut i, &mut line, &mut col); step(&mut i, &mut line, &mut col);
                } else if cs[i] == '*' && cs.get(i + 1) == Some(&'/') {
                    depth -= 1; step(&mut i, &mut line, &mut col); step(&mut i, &mut line, &mut col);
                } else { step(&mut i, &mut line, &mut col); }
            }
            continue;
        }
        // Raw strings: r"...", r#"..."#, br#"..."#, cr#"..."#
        let raw_pre = match (cs.get(i), cs.get(i + 1)) {
            (Some(&'r'), _) => Some(1),
            (Some(&'b' | &'c'), Some(&'r')) => Some(2),
            _ => None,
        };
        if let Some(plen) = raw_pre {
            let mut h = 0usize;
            while cs.get(i + plen + h) == Some(&'#') { h += 1; }
            if cs.get(i + plen + h) == Some(&'"') {
                let (tl, tc) = (line, col);
                for _ in 0..(plen + h + 1) { step(&mut i, &mut line, &mut col); }
                let mut s = String::new();
                while i < n {
                    if cs[i] == '"' && (0..h).all(|k| cs.get(i + 1 + k) == Some(&'#')) {
                        for _ in 0..(1 + h) { step(&mut i, &mut line, &mut col); }
                        break;
                    }
                    if let Some(c) = step(&mut i, &mut line, &mut col) { s.push(c); }
                }
                out.push(Tok { kind: TokKind::Str(s), line: tl, col: tc });
                continue;
            }
        }
        // Normal / byte / C string literal
        if ch == '"' || (matches!(ch, 'b' | 'c') && cs.get(i + 1) == Some(&'"')) {
            let (tl, tc) = (line, col);
            if ch != '"' { step(&mut i, &mut line, &mut col); }
            step(&mut i, &mut line, &mut col);
            let mut s = String::new();
            while i < n {
                if cs[i] == '\\' {
                    step(&mut i, &mut line, &mut col);
                    if let Some(esc) = step(&mut i, &mut line, &mut col) {
                        s.push(match esc { 'n' => '\n', 'r' => '\r', 't' => '\t', o => o });
                    }
                } else if cs[i] == '"' {
                    step(&mut i, &mut line, &mut col);
                    break;
                } else if let Some(c) = step(&mut i, &mut line, &mut col) {
                    s.push(c);
                }
            }
            out.push(Tok { kind: TokKind::Str(s), line: tl, col: tc });
            continue;
        }
        // Char / byte-char literal or lifetime
        if (ch == 'b' && cs.get(i + 1) == Some(&'\'')) || ch == '\'' {
            if ch == 'b' { step(&mut i, &mut line, &mut col); }
            let is_char = cs.get(i + 1) == Some(&'\\')
                || (matches!(cs.get(i + 1), Some(&c) if c != '\'' && c != '\n' && c != '\r')
                    && cs.get(i + 2) == Some(&'\''));
            step(&mut i, &mut line, &mut col);
            if is_char {
                while i < n {
                    let c = step(&mut i, &mut line, &mut col).unwrap_or('\n');
                    if c == '\\' { step(&mut i, &mut line, &mut col); }
                    else if c == '\'' || c == '\n' { break; }
                }
            } else if i < n && is_id_start(cs[i]) {
                while i < n && is_id_cont(cs[i]) { step(&mut i, &mut line, &mut col); }
            }
            continue;
        }
        // Raw identifier r#ident or normal identifier
        if (ch == 'r' && cs.get(i + 1) == Some(&'#') && cs.get(i + 2).copied().is_some_and(is_id_start))
            || is_id_start(ch)
        {
            let (tl, tc) = (line, col);
            if ch == 'r' && cs.get(i + 1) == Some(&'#') {
                step(&mut i, &mut line, &mut col); step(&mut i, &mut line, &mut col);
            }
            let mut id = String::new();
            while i < n && is_id_cont(cs[i]) {
                if let Some(c) = step(&mut i, &mut line, &mut col) { id.push(c); }
            }
            out.push(Tok { kind: TokKind::Ident(id), line: tl, col: tc });
            continue;
        }
        let (tl, tc) = (line, col);
        let two = match (ch, cs.get(i + 1)) {
            (':', Some(&':')) => Some(TokKind::PathSep),
            ('-', Some(&'>')) => Some(TokKind::Arrow),
            ('=', Some(&'=')) => Some(TokKind::EqEq),
            ('!', Some(&'=')) => Some(TokKind::Ne),
            ('<', Some(&'=')) => Some(TokKind::Le),
            ('>', Some(&'=')) => Some(TokKind::Ge),
            _ => None,
        };
        if let Some(kind) = two {
            step(&mut i, &mut line, &mut col); step(&mut i, &mut line, &mut col);
            out.push(Tok { kind, line: tl, col: tc });
        } else {
            step(&mut i, &mut line, &mut col);
            out.push(Tok { kind: TokKind::Punct(ch), line: tl, col: tc });
        }
    }
    out
}

pub(crate) fn collect_rs_files(dir: &Path) -> Vec<PathBuf> {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        let Ok(entries) = fs::read_dir(dir) else { return };
        let mut paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
        paths.sort();
        for p in paths {
            if p.is_dir() {
                if let Some(name) = p.file_name().and_then(|n| n.to_str())
                    && !matches!(name, "target" | ".git")
                {
                    walk(&p, out);
                }
            } else if p.extension().and_then(|e| e.to_str()) == Some("rs") {
                out.push(p);
            }
        }
    }
    let mut out = Vec::new();
    if dir.is_file() && dir.extension().and_then(|e| e.to_str()) == Some("rs") {
        out.push(dir.to_path_buf());
    } else if dir.is_dir() {
        walk(dir, &mut out);
    }
    out.sort();
    out
}

/// Discovers `(crate_name, src_dir)` pairs under `repo_root/crates/*` (and `repo_root/xtask`).
pub(crate) fn discover_crate_dirs(root: &Path, include_xtask: bool) -> Vec<(String, PathBuf)> {
    let mut crates = BTreeMap::new();
    let crates_dir = root.join("crates");
    if let Ok(entries) = fs::read_dir(&crates_dir) {
        let mut dirs: Vec<PathBuf> = entries.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
        dirs.sort();
        for d in dirs {
            let src = d.join("src");
            let scan_root = if src.is_dir() { src } else { d.clone() };
            let fallback = d.file_name().and_then(|n| n.to_str()).unwrap_or("").to_owned();
            let pkg_name = fs::read_to_string(d.join("Cargo.toml"))
                .ok()
                .and_then(|s| toml_lite::parse(&s).ok())
                .and_then(|doc| {
                    doc.root.get("package")?.as_table()?.get("name")?.as_str().map(str::to_owned)
                })
                .unwrap_or(fallback);
            if !pkg_name.is_empty() {
                crates.insert(pkg_name, scan_root);
            }
        }
    }
    if include_xtask && root.join("xtask/src").is_dir() {
        crates.insert("xtask".to_owned(), root.join("xtask/src"));
    }
    crates.into_iter().collect()
}

// ============================================================================
// Flag Source Resolution (REGISTRIES.md §5 bootstrap vs registries/flags.toml)
// ============================================================================

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlagTable {
    pub flags: Vec<String>,
    pub retired_aliases: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParityReport {
    pub ok: bool,
    pub missing: Vec<String>,
    pub extra: Vec<String>,
    pub compared_against: String,
}

#[derive(Debug, Clone)]
pub struct LoadedFlagSource {
    pub source_kind: &'static str,
    pub source_path: String,
    pub source_digest: String,
    pub ordered_flags_6_5: Vec<String>,
    pub scan_flags: BTreeSet<String>,
    pub scan_aliases: BTreeMap<String, String>,
    pub parity: ParityReport,
}

/// Parses `planning/draft/REGISTRIES.md` §5 ("## 5. Hard-false flags") markdown table.
pub fn parse_flags_from_registries_md(md: &str) -> Result<FlagTable, String> {
    let mut in_sec = false;
    let mut flags = Vec::new();
    let mut retired_aliases = BTreeMap::new();
    for line in md.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("## 5.") && trimmed.to_ascii_lowercase().contains("hard-false flags") {
            in_sec = true;
            continue;
        }
        if in_sec && trimmed.starts_with("## ") {
            break;
        }
        if !in_sec || !trimmed.starts_with('|') {
            continue;
        }
        let cols: Vec<&str> = trimmed.trim_matches('|').split('|').map(str::trim).collect();
        if cols.len() < 3 || cols[0].parse::<usize>().is_err() {
            continue;
        }
        let Some(flag_name) = extract_backticked(cols[1]).into_iter().next() else { continue };
        for alias in extract_backticked(cols[2]) {
            if alias != flag_name && alias.chars().all(|c| c.is_ascii_lowercase() || c == '_') {
                retired_aliases.insert(alias, flag_name.clone());
            }
        }
        flags.push(flag_name);
    }
    if flags.is_empty() {
        return Err("no hard-false flags parsed from REGISTRIES.md §5".to_owned());
    }
    Ok(FlagTable { flags, retired_aliases })
}

fn extract_backticked(cell: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = cell;
    while let Some(a) = rest.find('`') {
        let after = &rest[a + 1..];
        let Some(b) = after.find('`') else { break };
        let token = after[..b].trim();
        if !token.is_empty() { out.push(token.to_owned()); }
        rest = &after[b + 1..];
    }
    out
}

/// Parses `registries/flags.toml` or `data/golden/bd-007/flags-6.5.toml` via shared `toml_lite`.
pub fn parse_flags_from_toml(src: &str) -> Result<FlagTable, String> {
    let doc = toml_lite::parse(src)?;
    let mut flags = Vec::new();
    let mut retired_aliases = BTreeMap::new();
    let arr = doc.root.get("flag").and_then(TomlValue::as_array)
        .ok_or_else(|| "flags TOML missing `[[flag]]` array".to_owned())?;
    for item in arr {
        let tbl = item.as_table().ok_or_else(|| "[[flag]] entry must be a table".to_owned())?;
        let name = tbl.get("name").and_then(TomlValue::as_str)
            .ok_or_else(|| "[[flag]] missing string `name`".to_owned())?.to_owned();
        if let Some(aliases) = tbl.get("retired_aliases").and_then(TomlValue::as_array) {
            for a in aliases {
                if let Some(s) = a.as_str() {
                    retired_aliases.insert(s.to_owned(), name.clone());
                }
            }
        }
        flags.push(name);
    }
    if let Some(arr) = doc.root.get("retired_alias").and_then(TomlValue::as_array) {
        for item in arr {
            if let Some(tbl) = item.as_table()
                && let (Some(a), Some(c)) = (
                    tbl.get("alias").and_then(TomlValue::as_str),
                    tbl.get("canonical").and_then(TomlValue::as_str),
                )
            {
                retired_aliases.insert(a.to_owned(), c.to_owned());
            }
        }
    }
    if flags.is_empty() {
        return Err("flags TOML declared zero [[flag]] entries".to_owned());
    }
    Ok(FlagTable { flags, retired_aliases })
}

pub fn load_flag_table_file(path: &Path) -> Result<(FlagTable, String, &'static str), String> {
    let bytes = fs::read(path).map_err(|e| format!("failed to read `{}`: {e}", path.display()))?;
    let digest = blake3_digest(&bytes);
    let text = String::from_utf8(bytes).map_err(|e| format!("non-UTF-8 `{}`: {e}", path.display()))?;
    if path.extension().and_then(|e| e.to_str()) == Some("toml") {
        Ok((parse_flags_from_toml(&text)?, digest, "flags_toml"))
    } else {
        Ok((parse_flags_from_registries_md(&text)?, digest, "registries_md_bootstrap"))
    }
}

pub fn resolve_flag_source(
    root: &Path,
    explicit_flags: Option<&Path>,
    compare_path: Option<&Path>,
) -> Result<LoadedFlagSource, String> {
    let chosen = if let Some(p) = explicit_flags {
        p.to_path_buf()
    } else if root.join("registries/flags.toml").is_file() {
        root.join("registries/flags.toml")
    } else {
        root.join("planning/draft/REGISTRIES.md")
    };
    let (active, source_digest, source_kind) = load_flag_table_file(&chosen)?;

    // Canonicalized order-independent set comparison against §6.5 and optional comparison source.
    let expected_set: BTreeSet<String> = CANONICAL_FLAGS_6_5.iter().map(|s| (*s).to_owned()).collect();
    let active_set: BTreeSet<String> = active.flags.iter().cloned().collect();
    let mut missing: Vec<String> = expected_set.difference(&active_set).cloned().collect();
    let mut extra: Vec<String> = active_set.difference(&expected_set).cloned().collect();
    let mut compared_against = "plan:6.5-d02".to_owned();

    let mut scan_flags: BTreeSet<String> = active_set.union(&expected_set).cloned().collect();
    let mut scan_aliases: BTreeMap<String, String> = CANONICAL_RETIRED_ALIASES
        .iter()
        .map(|(a, c)| ((*a).to_owned(), (*c).to_owned()))
        .collect();
    for (a, c) in &active.retired_aliases {
        scan_aliases.insert(a.clone(), c.clone());
    }

    if let Some(cmp_p) = compare_path {
        let (cmp_tbl, _, _) = load_flag_table_file(cmp_p)?;
        let cmp_set: BTreeSet<String> = cmp_tbl.flags.iter().cloned().collect();
        for m in cmp_set.difference(&active_set) {
            if !missing.contains(m) { missing.push(m.clone()); }
        }
        for e in active_set.difference(&cmp_set) {
            if !extra.contains(e) { extra.push(e.clone()); }
        }
        for f in cmp_set { scan_flags.insert(f); }
        for (a, c) in cmp_tbl.retired_aliases { scan_aliases.insert(a, c); }
        compared_against = cmp_p.display().to_string();
    }
    missing.sort();
    extra.sort();

    // Preserve §6.5 order for the generated view, appending any unexpected extra names sorted.
    let mut ordered_flags_6_5: Vec<String> = CANONICAL_FLAGS_6_5
        .iter()
        .filter(|f| active_set.contains(**f))
        .map(|s| (*s).to_owned())
        .collect();
    for e in &extra {
        ordered_flags_6_5.push(e.clone());
    }

    Ok(LoadedFlagSource {
        source_kind,
        source_path: chosen.display().to_string(),
        source_digest,
        ordered_flags_6_5,
        scan_flags,
        scan_aliases,
        parity: ParityReport {
            ok: missing.is_empty() && extra.is_empty(),
            missing,
            extra,
            compared_against,
        },
    })
}

// ============================================================================
// Static Flag Enforcement Scanner (Assignment, Struct Literal, Serde, SimAct)
// ============================================================================

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct FlagViolation {
    pub crate_name: String,
    pub file: String,
    pub line: usize,
    pub col: usize,
    pub code: String,
    pub symbol: String,
    pub canonical: String,
    pub detail: String,
}

impl FlagViolation {
    pub fn to_json_value(&self) -> Json {
        jobj(vec![
            ("canonical", jstr(&self.canonical)),
            ("code", jstr(&self.code)),
            ("col", jnum(self.col)),
            ("crate", jstr(&self.crate_name)),
            ("detail", jstr(&self.detail)),
            ("file", jstr(&self.file)),
            ("line", jnum(self.line)),
            ("symbol", jstr(&self.symbol)),
        ])
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BraceFrame { TypeDef, StructLit, Pattern, Code }

pub(crate) fn find_matching(lex: &[Tok], open_idx: usize, open: char, close: char) -> usize {
    let (mut depth, mut i) = (0usize, open_idx);
    while i < lex.len() {
        match lex[i].kind {
            TokKind::Punct(c) if c == open => depth += 1,
            TokKind::Punct(c) if c == close => {
                depth = depth.saturating_sub(1);
                if depth == 0 { return i; }
            }
            _ => {}
        }
        i += 1;
    }
    lex.len().saturating_sub(1)
}

fn path_ends_in_hardfalse(lex: &[Tok], start: usize) -> bool {
    let mut r = start;
    while lex.get(r).is_some_and(|t| matches!(t.kind, TokKind::Ident(_) | TokKind::PathSep))
        && lex.get(r + 1).is_some_and(|t| t.kind == TokKind::PathSep)
    {
        r += 2;
    }
    matches!(lex.get(r).map(|t| &t.kind), Some(TokKind::Ident(rhs)) if rhs == "HardFalse")
}

fn is_keyword_before_block(id: &str) -> bool {
    matches!(
        id,
        "fn" | "struct" | "enum" | "union" | "trait" | "impl" | "mod" | "if" | "else"
            | "match" | "for" | "while" | "loop" | "unsafe" | "async" | "const" | "where" | "move"
    )
}

pub fn scan_source_for_flags(
    crate_name: &str,
    file_label: &str,
    src: &str,
    scan_flags: &BTreeSet<String>,
    retired_aliases: &BTreeMap<String, String>,
) -> Vec<FlagViolation> {
    let toks = lex_rust(src);
    let in_envelope = crate_name == "fpline-envelope";
    let mut out = Vec::new();
    let mut simact_flagged: BTreeSet<(usize, usize, String)> = BTreeSet::new();
    let mut skip_spans: Vec<(usize, usize)> = Vec::new();
    let push_v = |out: &mut Vec<FlagViolation>, line: usize, col: usize, code: &str, sym: &str, canon: &str, detail: String| {
        out.push(FlagViolation {
            crate_name: crate_name.to_owned(), file: file_label.to_owned(),
            line, col, code: code.to_owned(), symbol: sym.to_owned(), canonical: canon.to_owned(), detail,
        });
    };

    // Pass 1: Attributes (#[serde(...)] / #![serde(...)]) and impl blocks (SimAct / Serialize).
    let mut i = 0usize;
    while i < toks.len() {
        if toks[i].kind == TokKind::Punct('#') {
            let br_idx = if toks.get(i + 1).is_some_and(|t| t.kind == TokKind::Punct('!'))
                && toks.get(i + 2).is_some_and(|t| t.kind == TokKind::Punct('[')) { Some(i + 2) }
            else if toks.get(i + 1).is_some_and(|t| t.kind == TokKind::Punct('[')) { Some(i + 1) }
            else { None };
            if let Some(open_b) = br_idx {
                let close_b = find_matching(&toks, open_b, '[', ']');
                skip_spans.push((i, close_b));
                let is_serde = toks.get(open_b + 1).is_some_and(|t| matches!(&t.kind, TokKind::Ident(id) if id == "serde" || id == "serde_with"));
                if is_serde {
                    for tok in &toks[open_b + 1..close_b] {
                        let (TokKind::Str(s) | TokKind::Ident(s)) = &tok.kind else { continue };
                        if let Some(canon) = retired_aliases.get(s) {
                            push_v(&mut out, tok.line, tok.col, "retired_alias", s, canon, format!("retired alias `{s}` in serde attribute; canonical spelling is `{canon}`"));
                        } else if !in_envelope && scan_flags.contains(s) {
                            push_v(&mut out, tok.line, tok.col, "flag_serde_attr", s, s, format!("serde attribute references D-02 hard-false flag `{s}` outside `fpline-envelope`"));
                        }
                    }
                }
                i = close_b + 1;
                continue;
            }
        }
        if matches!(&toks[i].kind, TokKind::Ident(id) if id == "impl") {
            let mut j = i + 1;
            let (mut has_simact, mut has_conv, mut has_ser) = (false, false, false);
            while j < toks.len() && !matches!(toks[j].kind, TokKind::Punct('{') | TokKind::Punct(';')) {
                if let TokKind::Ident(id) = &toks[j].kind {
                    if id == "SimAct" || id == "SimActAudit" { has_simact = true; }
                    if matches!(id.as_str(), "From" | "Into" | "TryFrom" | "TryInto") { has_conv = true; }
                    if id == "Serialize" { has_ser = true; }
                }
                j += 1;
            }
            if j < toks.len() && toks[j].kind == TokKind::Punct('{') {
                let close_b = find_matching(&toks, j, '{', '}');
                if has_simact && (has_conv || has_ser) {
                    for tok in &toks[j + 1..close_b] {
                        let (TokKind::Ident(s) | TokKind::Str(s)) = &tok.kind else { continue };
                        if let Some(c) = retired_aliases.get(s).map(String::as_str).or_else(|| scan_flags.contains(s).then_some(s.as_str())) {
                            simact_flagged.insert((tok.line, tok.col, s.clone()));
                            push_v(&mut out, tok.line, tok.col, "simact_into_flag", s, c, format!("SimAct conversion/Serialize path targets D-02 flag `{c}` (MOR C049)"));
                        }
                    }
                } else if has_ser && !in_envelope {
                    for k in (j + 1)..close_b.saturating_sub(2) {
                        if matches!(&toks[k].kind, TokKind::Ident(id) if id == "serialize_field" || id == "serialize_entry")
                            && toks[k + 1].kind == TokKind::Punct('(')
                            && let TokKind::Str(s) = &toks[k + 2].kind && scan_flags.contains(s)
                        {
                            push_v(&mut out, toks[k + 2].line, toks[k + 2].col, "flag_serde_attr", s, s, format!("manual Serialize emits D-02 flag `{s}` outside `fpline-envelope`"));
                        }
                    }
                }
            }
        }
        i += 1;
    }

    // Pass 2: Brace-frame classification for assignments, struct literals & retired aliases.
    let (mut frames, mut pending_typedef, mut in_let_pattern, mut span_idx) = (Vec::new(), false, false, 0usize);
    for idx in 0..toks.len() {
        while span_idx < skip_spans.len() && idx > skip_spans[span_idx].1 { span_idx += 1; }
        if span_idx < skip_spans.len() && idx >= skip_spans[span_idx].0 && idx <= skip_spans[span_idx].1 { continue; }
        let tok = &toks[idx];
        match &tok.kind {
            TokKind::Ident(id) if matches!(id.as_str(), "struct" | "enum" | "union") => pending_typedef = true,
            TokKind::Ident(id) if id == "let" => in_let_pattern = true,
            TokKind::Punct(';') => { pending_typedef = false; in_let_pattern = false; }
            TokKind::Punct('=') => in_let_pattern = false,
            TokKind::Punct('{') => {
                let frame = if pending_typedef { pending_typedef = false; BraceFrame::TypeDef }
                else if in_let_pattern { BraceFrame::Pattern }
                else if idx > 0 && matches!(&toks[idx - 1].kind, TokKind::Ident(id) if !is_keyword_before_block(id) && (id == "Self" || id.chars().next().is_some_and(char::is_uppercase))) {
                    BraceFrame::StructLit
                } else { BraceFrame::Code };
                frames.push(frame);
            }
            TokKind::Punct('}') => { frames.pop(); }
            _ => {}
        }

        let TokKind::Ident(id) = &tok.kind else { continue };
        if simact_flagged.contains(&(tok.line, tok.col, id.clone())) { continue; }
        if let Some(canon) = retired_aliases.get(id) {
            push_v(&mut out, tok.line, tok.col, "retired_alias", id, canon, format!("retired alias `{id}` used; canonical D-02 spelling is `{canon}`"));
            continue;
        }
        if !scan_flags.contains(id) { continue; }

        let next = toks.get(idx + 1).map(|t| &t.kind);
        let prev = idx.checked_sub(1).and_then(|p| toks.get(p)).map(|t| &t.kind);
        let top_frame = frames.last().copied().unwrap_or(BraceFrame::Code);

        if next == Some(&TokKind::Punct('='))
            || (matches!(prev, Some(TokKind::Ident(p)) if matches!(p.as_str(), "let" | "mut" | "const" | "static")) && next == Some(&TokKind::Punct(':')))
        {
            push_v(&mut out, tok.line, tok.col, "flag_assignment", id, id, format!("assignment to D-02 hard-false flag `{id}` is forbidden (INV-CORE-06 / INV-SUB-27)"));
        } else if top_frame == BraceFrame::StructLit && matches!(prev, Some(TokKind::Punct('{' | ','))) {
            if next == Some(&TokKind::Punct(':')) && !(in_envelope && path_ends_in_hardfalse(&toks, idx + 2)) {
                push_v(&mut out, tok.line, tok.col, "flag_struct_literal", id, id, format!("struct literal sets D-02 hard-false flag `{id}` outside permitted `fpline-envelope::HardFalse`"));
            } else if !in_envelope && matches!(next, Some(TokKind::Punct(',' | '}'))) {
                push_v(&mut out, tok.line, tok.col, "flag_struct_literal", id, id, format!("shorthand struct literal assembles D-02 hard-false flag `{id}` outside `fpline-envelope`"));
            }
        } else if top_frame == BraceFrame::TypeDef && next == Some(&TokKind::Punct(':')) && (!in_envelope || !path_ends_in_hardfalse(&toks, idx + 2)) {
            push_v(&mut out, tok.line, tok.col, "flag_struct_literal", id, id, format!("non-HardFalse or out-of-envelope field definition for D-02 flag `{id}`"));
        }
    }

    out.sort();
    out.dedup();
    out
}

// ============================================================================
// PR2 Stage Receipt (`GATE-CORE-02/M0/static`), GATE-FILE-04 & Conjunction
// ============================================================================

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GateCore02Cut {
    pub candidate_digest: String,
    pub profiles_digest: String,
    pub registry_digest: String,
    pub anchor: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileStaticResult {
    pub profile_id: String,
    pub milestone: String,
    pub target_triple: String,
    pub stage_id: String,
    pub verdict: String,
    pub eligible: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StageWitness {
    pub stage_id: String,
    pub stage_kind: String, // "static" | "golden" | "export_fuzz"
    pub verdict: String,
    pub eligible: bool,
    pub candidate_digest: String,
    pub profiles_digest: String,
    pub registry_digest: String,
    pub anchor: String,
    pub shipped_profiles: Vec<ProfileStaticResult>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConjunctionReport {
    pub gate_id: String,
    pub eligible: bool,
    pub verdict: String,
    pub diagnostics: Vec<(String, String)>, // (code, message)
}

/// Evaluates the GATE-CORE-02 three-stage conjunction (`M0/static`, `M0/golden`, `M0/export_fuzz`)
/// on a single cut, enforcing shipped-profile completeness, freshness, and distinct stage kinds.
pub fn evaluate_gate_core_02_conjunction(
    cut: &GateCore02Cut,
    required_profiles: &[String],
    witnesses: &[StageWitness],
) -> ConjunctionReport {
    let mut diags = Vec::new();
    let required_stages = [
        ("GATE-CORE-02/M0/static", "static"),
        ("GATE-CORE-02/M0/golden", "golden"),
        ("GATE-CORE-02/M0/export_fuzz", "export_fuzz"),
    ];

    for (stage_id, expected_kind) in required_stages {
        let matching: Vec<&StageWitness> = witnesses.iter().filter(|w| w.stage_id == stage_id).collect();
        if matching.is_empty() {
            // Detect explicit golden-substituted-for-static attempts too.
            let extra_golden = expected_kind == "static"
                && witnesses.iter().filter(|w| w.stage_kind == "golden").count() > 1;
            let code = if extra_golden { "substituted_stage_kind" } else { "missing_stage_witness" };
            diags.push((code.to_owned(), format!("missing required eligible witness for `{stage_id}`")));
            continue;
        }
        let w = matching[0];
        if w.stage_kind != expected_kind {
            diags.push((
                "substituted_stage_kind".to_owned(),
                format!("`{stage_id}` presented stage_kind `{}` instead of `{expected_kind}`", w.stage_kind),
            ));
        }
        if !w.eligible || w.verdict != "PASS" {
            diags.push((
                "ineligible_stage_witness".to_owned(),
                format!("`{stage_id}` is not an eligible PASS witness (verdict={}, eligible={})", w.verdict, w.eligible),
            ));
        }
        if w.candidate_digest != cut.candidate_digest
            || w.profiles_digest != cut.profiles_digest
            || w.registry_digest != cut.registry_digest
            || w.anchor != cut.anchor
        {
            let code = if expected_kind == "static" { "stale_static_witness" } else { "stale_stage_witness" };
            diags.push((
                code.to_owned(),
                format!("`{stage_id}` cut binding does not match active cut (candidate/profiles/registry/anchor drift)"),
            ));
        }
        if expected_kind == "static" {
            for req_prof in required_profiles {
                let ok = w.shipped_profiles.iter().any(|p| {
                    &p.profile_id == req_prof && p.stage_id == stage_id && p.eligible && p.verdict == "PASS"
                });
                if !ok {
                    diags.push((
                        "missing_shipped_profile".to_owned(),
                        format!("`{stage_id}` lacks an eligible PASS result for shipped profile `{req_prof}`"),
                    ));
                }
            }
        }
    }

    let ok = diags.is_empty();
    ConjunctionReport {
        gate_id: "GATE-CORE-02".to_owned(),
        eligible: ok,
        verdict: if ok { "PASS" } else { "FAIL" }.to_owned(),
        diagnostics: diags,
    }
}

pub fn parse_conjunction_json(src: &str) -> Result<(GateCore02Cut, Vec<String>, Vec<StageWitness>), String> {
    let doc = json::parse(src)?;
    let req_s = |obj: &Json, k: &str| -> Result<String, String> {
        obj.get(k).and_then(Json::as_str).map(str::to_owned).ok_or_else(|| format!("missing `{k}`"))
    };
    let cut_obj = doc.get("cut").ok_or_else(|| "missing `cut`".to_owned())?;
    let cut = GateCore02Cut {
        candidate_digest: req_s(cut_obj, "candidate_digest")?,
        profiles_digest: req_s(cut_obj, "profiles_digest")?,
        registry_digest: req_s(cut_obj, "registry_digest")?,
        anchor: req_s(cut_obj, "anchor")?,
    };
    let required_profiles: Vec<String> = doc.get("required_profiles").and_then(Json::as_array)
        .ok_or_else(|| "missing `required_profiles`".to_owned())?
        .iter().filter_map(Json::as_str).map(str::to_owned).collect();
    let mut witnesses = Vec::new();
    for wj in doc.get("witnesses").and_then(Json::as_array).ok_or_else(|| "missing `witnesses`".to_owned())? {
        let mut shipped = Vec::new();
        if let Some(arr) = wj.get("shipped_profiles").and_then(Json::as_array) {
            for pj in arr {
                shipped.push(ProfileStaticResult {
                    profile_id: req_s(pj, "profile_id")?,
                    milestone: pj.get("milestone").and_then(Json::as_str).unwrap_or("M0").to_owned(),
                    target_triple: pj.get("target_triple").and_then(Json::as_str).unwrap_or("").to_owned(),
                    stage_id: req_s(pj, "stage_id")?,
                    verdict: req_s(pj, "verdict")?,
                    eligible: pj.get("eligible").and_then(Json::as_bool).unwrap_or(false),
                });
            }
        }
        witnesses.push(StageWitness {
            stage_id: req_s(wj, "stage_id")?,
            stage_kind: req_s(wj, "stage_kind")?,
            verdict: req_s(wj, "verdict")?,
            eligible: wj.get("eligible").and_then(Json::as_bool).unwrap_or(false),
            candidate_digest: req_s(wj, "candidate_digest")?,
            profiles_digest: req_s(wj, "profiles_digest")?,
            registry_digest: req_s(wj, "registry_digest")?,
            anchor: req_s(wj, "anchor")?,
            shipped_profiles: shipped,
        });
    }
    Ok((cut, required_profiles, witnesses))
}

// ============================================================================
// Report & CLI Entrypoint (`xtask check-flags`)
// ============================================================================

#[derive(Debug, Clone)]
pub struct FlagsReport {
    pub source_kind: &'static str,
    pub source_path: String,
    pub source_digest: String,
    pub ordered_flags: Vec<String>,
    pub parity: ParityReport,
    pub scanned_crates: Vec<String>,
    pub scanned_files: usize,
    pub violations: Vec<FlagViolation>,
    pub witness: Option<StageWitness>,
    pub filing_claim_violations: usize,
}

impl FlagsReport {
    pub fn passed(&self) -> bool { self.parity.ok && self.violations.is_empty() && self.witness.as_ref().is_some_and(|w| w.eligible) }

    pub fn to_json_value(&self) -> Json {
        let filing_pass = self.parity.ok && self.filing_claim_violations == 0;
        let witness_json = match &self.witness {
            Some(w) => jobj(vec![
                ("acceptance_class", jstr("pass")),
                ("anchor", jstr(&w.anchor)),
                ("candidate_digest", jstr(&w.candidate_digest)),
                ("eligible", Json::Bool(w.eligible)),
                ("gate_id", jstr("GATE-CORE-02")),
                ("profiles_digest", jstr(&w.profiles_digest)),
                ("registry_digest", jstr(&w.registry_digest)),
                ("shipped_profiles", Json::Array(w.shipped_profiles.iter().map(|p| {
                    jobj(vec![
                        ("eligible", Json::Bool(p.eligible)),
                        ("milestone", jstr(&p.milestone)),
                        ("profile_id", jstr(&p.profile_id)),
                        ("stage_id", jstr(&p.stage_id)),
                        ("target_triple", jstr(&p.target_triple)),
                        ("verdict", jstr(&p.verdict)),
                    ])
                }).collect())),
                ("stage_id", jstr(&w.stage_id)),
                ("stage_kind", jstr(&w.stage_kind)),
                ("verdict", jstr(&w.verdict)),
            ]),
            None => Json::Null,
        };
        jobj(vec![
            ("check", jstr("check-flags")),
            ("flag_source", jobj(vec![
                ("digest", jstr(&self.source_digest)),
                ("golden_pin", jstr(PINNED_FLAGS_GOLDEN_BLAKE3)),
                ("kind", jstr(self.source_kind)),
                ("ordered_flags_6_5", jstr_arr(&self.ordered_flags)),
                ("path", jstr(&self.source_path)),
            ])),
            ("gate_file_04_filing_claim", jobj(vec![
                ("eligible", Json::Bool(filing_pass && self.witness.is_some())),
                ("flag", jstr("filing_claim")),
                ("forwarded_to", jstr("BD-091")),
                ("gate_id", jstr("GATE-FILE-04")),
                ("verdict", jstr(if filing_pass { "PASS" } else { "FAIL" })),
                ("violation_count", jnum(self.filing_claim_violations)),
            ])),
            ("parity", jobj(vec![
                ("compared_against", jstr(&self.parity.compared_against)),
                ("extra", jstr_arr(&self.parity.extra)),
                ("missing", jstr_arr(&self.parity.missing)),
                ("ok", Json::Bool(self.parity.ok)),
            ])),
            ("scanned_crates", jstr_arr(&self.scanned_crates)),
            ("scanned_files", jnum(self.scanned_files)),
            ("verdict", jstr(if self.passed() { "PASS" } else { "FAIL" })),
            ("violations", Json::Array(self.violations.iter().map(FlagViolation::to_json_value).collect())),
            ("witness", witness_json),
        ])
    }
}

pub fn check_workspace_flags(
    root: &Path,
    explicit_flags: Option<&Path>,
    compare_flags: Option<&Path>,
    profiles_path: &Path,
    extra_crates: &[(String, PathBuf)],
    anchor: &str,
) -> Result<FlagsReport, String> {
    let loaded = resolve_flag_source(root, explicit_flags, compare_flags)?;
    let profiles_bytes = fs::read(profiles_path)
        .map_err(|e| format!("failed to read build profiles `{}`: {e}", profiles_path.display()))?;
    let profiles_digest = blake3_digest(&profiles_bytes);
    let profiles_text = String::from_utf8(profiles_bytes)
        .map_err(|e| format!("non-UTF-8 `{}`: {e}", profiles_path.display()))?;
    let manifest = parse_build_profiles_toml(&profiles_text)?;

    let mut targets = discover_crate_dirs(root, true);
    for (name, dir) in extra_crates {
        targets.push((name.clone(), dir.clone()));
    }
    targets.sort();
    targets.dedup();

    let mut scanned_crates = Vec::new();
    let mut scanned_files = 0usize;
    let mut violations = Vec::new();
    let mut candidate_material = Vec::new();

    for (crate_name, scan_dir) in &targets {
        scanned_crates.push(crate_name.clone());
        for rs_path in collect_rs_files(scan_dir) {
            let bytes = fs::read(&rs_path)
                .map_err(|e| format!("failed to read `{}`: {e}", rs_path.display()))?;
            let rel = rs_path.strip_prefix(root).unwrap_or(&rs_path).display().to_string();
            candidate_material.extend_from_slice(crate_name.as_bytes());
            candidate_material.push(0);
            candidate_material.extend_from_slice(rel.as_bytes());
            candidate_material.push(0);
            candidate_material.extend_from_slice(&bytes);
            candidate_material.push(0);
            let src = String::from_utf8_lossy(&bytes);
            violations.extend(scan_source_for_flags(
                crate_name, &rel, &src, &loaded.scan_flags, &loaded.scan_aliases,
            ));
            scanned_files += 1;
        }
    }
    violations.sort();
    let candidate_digest = blake3_digest(&candidate_material);
    let filing_claim_violations = violations.iter().filter(|v| v.canonical == "filing_claim").count();

    // Bootstrap drift withholds the static witness entirely; clean parity emits per-profile witness.
    let witness = if !loaded.parity.ok || manifest.profiles.is_empty() {
        None
    } else {
        let clean = violations.is_empty();
        let shipped_profiles = manifest.profiles.values().map(|p| ProfileStaticResult {
            profile_id: p.id.clone(),
            milestone: p.milestone.clone(),
            target_triple: p.target_triple.clone(),
            stage_id: "GATE-CORE-02/M0/static".to_owned(),
            verdict: if clean { "PASS" } else { "FAIL" }.to_owned(),
            eligible: clean,
        }).collect();
        Some(StageWitness {
            stage_id: "GATE-CORE-02/M0/static".to_owned(),
            stage_kind: "static".to_owned(),
            verdict: if clean { "PASS" } else { "FAIL" }.to_owned(),
            eligible: clean,
            candidate_digest,
            profiles_digest,
            registry_digest: loaded.source_digest.clone(),
            anchor: anchor.to_owned(),
            shipped_profiles,
        })
    };

    Ok(FlagsReport {
        source_kind: loaded.source_kind,
        source_path: loaded.source_path,
        source_digest: loaded.source_digest,
        ordered_flags: loaded.ordered_flags_6_5,
        parity: loaded.parity,
        scanned_crates,
        scanned_files,
        violations,
        witness,
        filing_claim_violations,
    })
}

pub fn run(args: &[String]) -> ExitCode {
    let mut root = PathBuf::from(".");
    let mut flags_path: Option<PathBuf> = None;
    let mut compare_path: Option<PathBuf> = None;
    let mut profiles_path: Option<PathBuf> = None;
    let mut verify_conj: Option<PathBuf> = None;
    let mut extra_crates: Vec<(String, PathBuf)> = Vec::new();
    let mut anchor = "workspace".to_owned();
    let mut json_out = false;

    let mut i = 0;
    while i < args.len() {
        let arg = args[i].as_str();
        let next = |i: &mut usize, flag: &str| -> Result<String, ExitCode> {
            *i += 1;
            args.get(*i).cloned().ok_or_else(|| { eprintln!("check-flags: {flag} requires a value"); ExitCode::from(2) })
        };
        match arg {
            "-h" | "--help" => {
                eprintln!("Usage: cargo run -p xtask -- check-flags [--root <d>] [--flags <p>] [--compare-flags <p>] [--profiles <p>] [--crate-dir <name>=<d>] [--anchor <s>] [--verify-conjunction <json>] [--json]");
                return ExitCode::SUCCESS;
            }
            "--root" => match next(&mut i, "--root") { Ok(v) => root = PathBuf::from(v), Err(c) => return c },
            "--flags" => match next(&mut i, "--flags") { Ok(v) => flags_path = Some(PathBuf::from(v)), Err(c) => return c },
            "--compare-flags" => match next(&mut i, "--compare-flags") { Ok(v) => compare_path = Some(PathBuf::from(v)), Err(c) => return c },
            "--profiles" => match next(&mut i, "--profiles") { Ok(v) => profiles_path = Some(PathBuf::from(v)), Err(c) => return c },
            "--anchor" => match next(&mut i, "--anchor") { Ok(v) => anchor = v, Err(c) => return c },
            "--verify-conjunction" => match next(&mut i, "--verify-conjunction") { Ok(v) => verify_conj = Some(PathBuf::from(v)), Err(c) => return c },
            "--crate-dir" => match next(&mut i, "--crate-dir") {
                Ok(v) => match v.split_once('=') {
                    Some((n, p)) if !n.is_empty() && !p.is_empty() => extra_crates.push((n.to_owned(), PathBuf::from(p))),
                    _ => { eprintln!("check-flags: --crate-dir requires `<name>=<path>`"); return ExitCode::from(2); }
                },
                Err(c) => return c,
            },
            "--json" => json_out = true,
            other => { eprintln!("check-flags: unknown argument `{other}`"); return ExitCode::from(2); }
        }
        i += 1;
    }

    if let Some(conj_path) = verify_conj {
        let text = match fs::read_to_string(&conj_path) {
            Ok(s) => s,
            Err(e) => { eprintln!("FAIL check-flags: failed to read `{}`: {e}", conj_path.display()); return ExitCode::from(1); }
        };
        let (cut, req_profs, witnesses) = match parse_conjunction_json(&text) {
            Ok(v) => v,
            Err(e) => { eprintln!("FAIL check-flags: invalid conjunction JSON: {e}"); return ExitCode::from(1); }
        };
        let res = evaluate_gate_core_02_conjunction(&cut, &req_profs, &witnesses);
        if json_out {
            let out = jobj(vec![
                ("check", jstr("check-flags-conjunction")),
                ("diagnostics", Json::Array(res.diagnostics.iter().map(|(c, m)| jobj(vec![("code", jstr(c)), ("message", jstr(m))])).collect())),
                ("eligible", Json::Bool(res.eligible)),
                ("gate_id", jstr(&res.gate_id)),
                ("verdict", jstr(&res.verdict)),
            ]);
            println!("{}", out.to_canonical_json());
        } else if res.eligible {
            println!("PASS check-flags conjunction: GATE-CORE-02 eligible");
        } else {
            eprintln!("FAIL check-flags conjunction: GATE-CORE-02 ineligible:");
            for (c, m) in &res.diagnostics { eprintln!("  - [{c}] {m}"); }
        }
        return if res.eligible { ExitCode::SUCCESS } else { ExitCode::from(1) };
    }

    let profs = profiles_path.unwrap_or_else(|| root.join("registries/build_profiles.toml"));
    let report = match check_workspace_flags(&root, flags_path.as_deref(), compare_path.as_deref(), &profs, &extra_crates, &anchor) {
        Ok(r) => r,
        Err(e) => { eprintln!("FAIL check-flags: {e}"); return ExitCode::from(1); }
    };
    if json_out {
        println!("{}", report.to_json_value().to_canonical_json());
    } else if report.passed() {
        println!(
            "PASS check-flags: source={} ({}) flags={} crates={} files={} violations=0 GATE-CORE-02/M0/static=eligible",
            report.source_kind, report.source_digest, report.ordered_flags.len(),
            report.scanned_crates.len(), report.scanned_files
        );
    } else {
        eprintln!("FAIL check-flags: source={} parity_ok={} violations={}", report.source_kind, report.parity.ok, report.violations.len());
        if !report.parity.ok {
            eprintln!("  - [flag_registry_parity_drift] missing={:?} extra={:?}", report.parity.missing, report.parity.extra);
        }
        for v in &report.violations {
            eprintln!("  - [{}] {} ({}:{}:{}): {}", v.code, v.crate_name, v.file, v.line, v.col, v.detail);
        }
    }
    if report.passed() { ExitCode::SUCCESS } else { ExitCode::from(1) }
}

// ============================================================================
// Tests: Unit, Property/Metamorphic, Golden, and Stage Negative Controls
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    fn repo_root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("xtask under repo root").to_path_buf()
    }

    fn canonical_sets() -> (BTreeSet<String>, BTreeMap<String, String>) {
        (
            CANONICAL_FLAGS_6_5.iter().map(|s| (*s).to_owned()).collect(),
            CANONICAL_RETIRED_ALIASES.iter().map(|(a, c)| ((*a).to_owned(), (*c).to_owned())).collect(),
        )
    }

    #[test]
    fn flag_seed_matrix() {
        let (flags, aliases) = canonical_sets();
        let mut cases = 0usize;
        for &flag in &CANONICAL_FLAGS_6_5 {
            let assign_src = format!("pub fn f(x: &mut Env) {{ x.{flag} = true; }}");
            let v1 = scan_source_for_flags("fpline-stamp", "a.rs", &assign_src, &flags, &aliases);
            assert!(v1.iter().any(|v| v.code == "flag_assignment" && v.symbol == flag), "assignment missed for {flag}: {v1:?}");

            let lit_src = format!("pub fn f() -> Envelope {{ Envelope {{ {flag}: true, ..Envelope::default() }} }}");
            let v2 = scan_source_for_flags("fpline-tariff", "b.rs", &lit_src, &flags, &aliases);
            assert!(v2.iter().any(|v| v.code == "flag_struct_literal" && v.symbol == flag), "struct literal missed for {flag}: {v2:?}");

            let serde_src = format!("pub struct S {{ #[serde(rename = \"{flag}\")] pub x: bool }}");
            let v3 = scan_source_for_flags("fpline-integrity", "c.rs", &serde_src, &flags, &aliases);
            assert!(v3.iter().any(|v| v.code == "flag_serde_attr" && v.symbol == flag), "serde attr missed for {flag}: {v3:?}");

            cases += 3;
        }
        assert_eq!(cases, 30, "flag_seed_matrix must verify all 10 flags x 3 forms = 30 cases");
    }

    #[test]
    fn retired_alias() {
        let (flags, aliases) = canonical_sets();
        for &(alias, canonical) in &CANONICAL_RETIRED_ALIASES {
            let src = format!("pub fn f(x: &mut Env) {{ x.{alias} = true; }}");
            let v = scan_source_for_flags("fpline-integrity", "a.rs", &src, &flags, &aliases);
            assert!(
                v.iter().any(|d| d.code == "retired_alias" && d.symbol == alias && d.canonical == canonical && d.detail.contains(canonical)),
                "retired alias `{alias}` must fail naming canonical `{canonical}`: {v:?}"
            );
            let serde_src = format!("pub struct S {{ #[serde(alias = \"{alias}\")] pub f: bool }}");
            let vs = scan_source_for_flags("fpline-envelope", "b.rs", &serde_src, &flags, &aliases);
            assert!(
                vs.iter().any(|d| d.code == "retired_alias" && d.symbol == alias && d.canonical == canonical),
                "retired alias `{alias}` must be rejected even inside fpline-envelope: {vs:?}"
            );
        }
    }

    #[test]
    fn envelope_definition_ok() {
        let (flags, aliases) = canonical_sets();
        let src = fs::read_to_string(repo_root().join("data/fixtures/bd-007/seeded/valid_envelope_hardfalse.rs"))
            .expect("valid_envelope_hardfalse.rs fixture exists");
        let v = scan_source_for_flags("fpline-envelope", "src/lib.rs", &src, &flags, &aliases);
        assert!(v.is_empty(), "permitted HardFalse envelope definitions must pass: {v:?}");
    }

    #[test]
    fn typed_read_ok() {
        let (flags, aliases) = canonical_sets();
        let src = r#"
#[cfg(test)]
mod tests {
    #[test]
    fn reads_flag() {
        let env = Envelope::default();
        assert!(!env.flags().filing_claim().as_bool());
        if env.flags().tariff_effectiveness_claim == false {
            let Envelope { return_to_service, .. } = env.flags();
            let _ = return_to_service;
        }
    }
}
"#;
        let v = scan_source_for_flags("fpline-ratebase", "src/lib.rs", src, &flags, &aliases);
        assert!(v.is_empty(), "typed read/reference of hard-false flags must pass: {v:?}");
    }

    #[test]
    fn simact_into_flag() {
        let (flags, aliases) = canonical_sets();
        let src = fs::read_to_string(repo_root().join("data/fixtures/bd-007/seeded/simact_into_flag.rs"))
            .expect("simact_into_flag.rs fixture exists");
        let v = scan_source_for_flags("fpline-gym-world", "src/lib.rs", &src, &flags, &aliases);
        assert!(
            v.iter().any(|d| d.code == "simact_into_flag" && d.canonical == "execution_authorized"),
            "From<SimAct> targeting a flag field must be rejected: {v:?}"
        );
    }

    #[test]
    fn prop_order_world_and_local_rename_invariance() {
        let (flags, aliases) = canonical_sets();
        let mut rev_flags = CANONICAL_FLAGS_6_5.to_vec();
        rev_flags.reverse();
        let rev_set: BTreeSet<String> = rev_flags.iter().map(|s| (*s).to_owned()).collect();
        assert_eq!(flags, rev_set);

        for &flag in &CANONICAL_FLAGS_6_5 {
            for world in ["World::G", "World::S", "World::L"] {
                for local in ["env", "rec", "alpha_ctx", "out_envelope"] {
                    let src = format!("pub fn emit({local}: &mut Envelope) {{ let _w = {world}; {local}.{flag} = true; }}");
                    let v_a = scan_source_for_flags("fpline-claim", "m.rs", &src, &flags, &aliases);
                    let v_b = scan_source_for_flags("fpline-claim", "m.rs", &src, &rev_set, &aliases);
                    assert_eq!(v_a.len(), 1);
                    assert_eq!(v_a[0].code, "flag_assignment");
                    assert_eq!(v_a[0].canonical, flag);
                    assert_eq!(v_a[0].code, v_b[0].code);
                    assert_eq!(v_a[0].canonical, v_b[0].canonical);
                }
            }
        }
    }

    #[test]
    fn prop_bootstrap_and_flags_toml_parity_and_drift() {
        let root = repo_root();
        let golden = root.join("data/golden/bd-007/flags-6.5.toml");
        let reg_md = root.join("planning/draft/REGISTRIES.md");
        let profs = root.join("registries/build_profiles.toml");

        let r_boot = check_workspace_flags(&root, Some(&reg_md), Some(&golden), &profs, &[], "cut-1")
            .expect("bootstrap check");
        let r_toml = check_workspace_flags(&root, Some(&golden), Some(&reg_md), &profs, &[], "cut-1")
            .expect("flags.toml check");
        assert!(r_boot.passed() && r_toml.passed());
        assert_eq!(r_boot.source_kind, "registries_md_bootstrap");
        assert_eq!(r_toml.source_kind, "flags_toml");
        assert_eq!(r_boot.ordered_flags, CANONICAL_FLAGS_6_5.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>());
        assert_eq!(r_boot.ordered_flags, r_toml.ordered_flags);

        // Seed bootstrap drift (drop tariff_effectiveness_claim, add bogus_flag) -> parity fails & withholds witness.
        let tmp = std::env::temp_dir().join(format!("fpline-bd007-drift-{}.toml", std::process::id()));
        let drifted = "schema = 1\n[[flag]]\nname = \"execution_authorized\"\n[[flag]]\nname = \"bogus_extra_flag\"\n";
        fs::write(&tmp, drifted).expect("write drifted flags");
        let r_drift = check_workspace_flags(&root, Some(&tmp), Some(&reg_md), &profs, &[], "cut-1")
            .expect("drift scan completes");
        let _ = fs::remove_file(&tmp);
        assert!(!r_drift.parity.ok);
        assert!(r_drift.parity.missing.contains(&"tariff_effectiveness_claim".to_owned()));
        assert!(r_drift.parity.extra.contains(&"bogus_extra_flag".to_owned()));
        assert!(r_drift.witness.is_none(), "bootstrap drift must withhold static witness");
        assert!(!r_drift.passed());
    }

    #[test]
    fn golden_flags_digest_and_seeded_fixtures() {
        let root = repo_root();
        let golden_bytes = fs::read(root.join("data/golden/bd-007/flags-6.5.toml")).expect("read golden");
        assert_eq!(blake3_digest(&golden_bytes), PINNED_FLAGS_GOLDEN_BLAKE3, "golden flags-6.5.toml BLAKE3 pin mismatch");

        let manifest_text = fs::read_to_string(root.join("data/fixtures/bd-007/seeded/manifest.toml")).expect("read manifest");
        let doc = toml_lite::parse(&manifest_text).expect("parse manifest");
        assert_eq!(doc.root.get("golden_flags_blake3").and_then(TomlValue::as_str), Some(PINNED_FLAGS_GOLDEN_BLAKE3));

        let (flags, aliases) = canonical_sets();
        for item in doc.root.get("fixture").and_then(TomlValue::as_array).expect("[[fixture]]") {
            let tbl = item.as_table().expect("fixture table");
            let file = tbl.get("file").and_then(TomlValue::as_str).expect("file");
            let crate_name = tbl.get("crate").and_then(TomlValue::as_str).expect("crate");
            let check = tbl.get("check").and_then(TomlValue::as_str).expect("check");
            let expect = tbl.get("expect").and_then(TomlValue::as_str).expect("expect");
            let pin = tbl.get("blake3").and_then(TomlValue::as_str).expect("blake3");
            let p = root.join("data/fixtures/bd-007/seeded").join(file);
            let bytes = fs::read(&p).expect("read fixture");
            assert_eq!(blake3_digest(&bytes), pin, "fixture digest mismatch for {file}");
            if check == "check-flags" {
                let src = String::from_utf8(bytes).expect("utf8");
                let v = scan_source_for_flags(crate_name, file, &src, &flags, &aliases);
                if expect == "PASS" {
                    assert!(v.is_empty(), "expected PASS for {file}, got {v:?}");
                } else {
                    let want_code = tbl.get("expected_code").and_then(TomlValue::as_str).expect("expected_code");
                    let want_sym = tbl.get("expected_symbol").and_then(TomlValue::as_str).expect("expected_symbol");
                    assert!(
                        v.iter().any(|d| d.code == want_code && d.symbol == want_sym),
                        "fixture {file} must fail with ({want_code}, {want_sym}), got {v:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn stage_negative_controls_and_gate_file_04_forwarding() {
        let root = repo_root();
        let report = check_workspace_flags(
            &root, None, None, &root.join("registries/build_profiles.toml"), &[], "cut-m0",
        ).expect("live repo check-flags");
        assert!(report.passed());
        let w_static = report.witness.clone().expect("eligible static witness");
        assert_eq!(w_static.stage_id, "GATE-CORE-02/M0/static");
        assert_eq!(w_static.shipped_profiles.len(), 2, "must cover all shipped profiles (m0, m0-kill-fsql)");
        let json_val = report.to_json_value();
        assert_eq!(json_val.get("gate_file_04_filing_claim").and_then(|g| g.get("verdict")).and_then(Json::as_str), Some("PASS"));
        assert_eq!(json_val.get("gate_file_04_filing_claim").and_then(|g| g.get("forwarded_to")).and_then(Json::as_str), Some("BD-091"));

        let cut = GateCore02Cut {
            candidate_digest: w_static.candidate_digest.clone(),
            profiles_digest: w_static.profiles_digest.clone(),
            registry_digest: w_static.registry_digest.clone(),
            anchor: w_static.anchor.clone(),
        };
        let req_profs = vec!["m0".to_owned(), "m0-kill-fsql".to_owned()];
        let mk_companion = |id: &str, kind: &str| StageWitness {
            stage_id: id.to_owned(), stage_kind: kind.to_owned(), verdict: "PASS".to_owned(), eligible: true,
            candidate_digest: cut.candidate_digest.clone(), profiles_digest: cut.profiles_digest.clone(),
            registry_digest: cut.registry_digest.clone(), anchor: cut.anchor.clone(), shipped_profiles: vec![],
        };
        let w_golden = mk_companion("GATE-CORE-02/M0/golden", "golden");
        let w_fuzz = mk_companion("GATE-CORE-02/M0/export_fuzz", "export_fuzz");

        // Positive conjunction passes.
        let ok = evaluate_gate_core_02_conjunction(&cut, &req_profs, &[w_static.clone(), w_golden.clone(), w_fuzz.clone()]);
        assert!(ok.eligible, "valid 3-stage conjunction must pass: {ok:?}");

        // Negative 1: missing shipped-profile result stays ineligible even when golden + export_fuzz pass.
        let mut missing_prof = w_static.clone();
        missing_prof.shipped_profiles.retain(|p| p.profile_id != "m0-kill-fsql");
        let r1 = evaluate_gate_core_02_conjunction(&cut, &req_profs, &[missing_prof, w_golden.clone(), w_fuzz.clone()]);
        assert!(!r1.eligible && r1.diagnostics.iter().any(|(c, _)| c == "missing_shipped_profile"), "{r1:?}");

        // Negative 2: stale static witness stays ineligible even when golden + export_fuzz pass.
        let mut stale = w_static.clone();
        stale.candidate_digest = "blake3:0000000000000000000000000000000000000000000000000000000000000000".to_owned();
        let r2 = evaluate_gate_core_02_conjunction(&cut, &req_profs, &[stale, w_golden.clone(), w_fuzz.clone()]);
        assert!(!r2.eligible && r2.diagnostics.iter().any(|(c, _)| c == "stale_static_witness"), "{r2:?}");

        // Negative 3: golden witness substituted for static stays ineligible even when both companion stages pass.
        let mut subst = w_static;
        subst.stage_kind = "golden".to_owned();
        let r3 = evaluate_gate_core_02_conjunction(&cut, &req_profs, &[subst, w_golden, w_fuzz]);
        assert!(!r3.eligible && r3.diagnostics.iter().any(|(c, _)| c == "substituted_stage_kind"), "{r3:?}");
    }
}
