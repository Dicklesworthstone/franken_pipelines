//! `xtask check-cx` — BD-005 D-27 / L-2 Cx confinement enforcement (§40.3, §40.5).
//!
//! Enforces all five clauses of the one-Cx rule:
//! 1. One approved `asupersync` identity per runtime process graph per BuildProfile (`FPLINE-REF-501`, exit 8).
//! 2. `asupersync::Cx` only in the eight D-27 crates.
//! 3. Any other crate naming `Cx`, `Scope`, `Budget`, or `asupersync::` (invariant under
//!    local import aliases) fails with `FPLINE-REF-502` (`CxOutsideConfined`, exit 8, CI only).
//! 4. `fs_exec::Cx` only in satellite `fpline-simbridge` (`FPLINE-REF-502`, exit 8).
//! 5. `franken_kernel::Cx` never anywhere (`FPLINE-REF-502`, exit 8).

#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

use crate::check_deps::{
    BuildProfile, CargoMetadata, JsonValue, PackageIdentity, REFUSAL_SECOND_ASUPERSYNC_ID,
    REFUSAL_SECOND_ASUPERSYNC_TITLE, parse_build_profiles_toml, parse_cargo_metadata_json,
    parse_git_source_rev, parse_toml,
};

pub const REFUSAL_CX_OUTSIDE_CONFINED: &str = "FPLINE-REF-502";
pub const REFUSAL_CX_OUTSIDE_CONFINED_TITLE: &str = "CxOutsideConfined";
pub const EXIT_REFUSAL_502: u8 = 8;

pub const D27_CX_CRATES: &[&str] = &[
    "fpline-runtime", "fpline-ledger", "fpline-object", "fpline-projection",
    "fpline-service", "fpline-lab", "fpline-tui", "fpline-cli",
];
pub const FS_EXEC_CX_CRATES: &[&str] = &["fpline-simbridge"];
pub const FORBIDDEN_BOUNDARY_IDENTS: &[&str] = &["Cx", "Scope", "Budget"];

pub(crate) fn jobj(pairs: Vec<(&str, JsonValue)>) -> JsonValue {
    JsonValue::Object(pairs.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
}
pub(crate) fn jstr(s: impl Into<String>) -> JsonValue { JsonValue::Str(s.into()) }
pub(crate) fn jnum(n: impl ToString) -> JsonValue { JsonValue::Number(n.to_string()) }
pub(crate) fn jstr_arr(items: &[String]) -> JsonValue {
    JsonValue::Array(items.iter().cloned().map(JsonValue::Str).collect())
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct CxViolation {
    pub crate_name: String,
    pub file: String,
    pub line: usize,
    pub col: usize,
    pub symbol: String,
    pub clause: String,
    pub refusal_code: String,
    pub refusal_title: String,
    pub detail: String,
}

impl CxViolation {
    pub fn to_json_value(&self) -> JsonValue {
        jobj(vec![
            ("clause", jstr(&self.clause)), ("col", jnum(self.col)),
            ("crate", jstr(&self.crate_name)), ("detail", jstr(&self.detail)),
            ("file", jstr(&self.file)), ("line", jnum(self.line)),
            ("refusal_code", jstr(&self.refusal_code)),
            ("refusal_title", jstr(&self.refusal_title)), ("symbol", jstr(&self.symbol)),
        ])
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CxIdentityViolation {
    pub profile_id: String,
    pub process: String,
    pub refusal_code: String,
    pub refusal_title: String,
    pub identities: Vec<String>,
    pub detail: String,
}

impl CxIdentityViolation {
    pub fn to_json_value(&self) -> JsonValue {
        jobj(vec![
            ("detail", jstr(&self.detail)), ("identities", jstr_arr(&self.identities)),
            ("process", jstr(&self.process)), ("profile_id", jstr(&self.profile_id)),
            ("refusal_code", jstr(&self.refusal_code)),
            ("refusal_title", jstr(&self.refusal_title)),
        ])
    }
}

#[derive(Debug, Clone)]
pub struct CxReport {
    pub scanned_crates: Vec<String>,
    pub scanned_files: usize,
    pub violations: Vec<CxViolation>,
    pub identity_violations: Vec<CxIdentityViolation>,
    pub elapsed_ms: u128,
}

impl CxReport {
    pub fn passed(&self) -> bool { self.violations.is_empty() && self.identity_violations.is_empty() }
    pub fn exit_code(&self) -> u8 { if self.passed() { 0 } else { EXIT_REFUSAL_502 } }
    pub fn refusal_codes(&self) -> BTreeSet<String> {
        self.violations.iter().map(|v| v.refusal_code.clone())
            .chain(self.identity_violations.iter().map(|iv| iv.refusal_code.clone()))
            .collect()
    }
    pub fn to_json_value(&self) -> JsonValue {
        let codes: Vec<String> = self.refusal_codes().into_iter().collect();
        jobj(vec![
            ("elapsed_ms", jnum(self.elapsed_ms)),
            ("exit_code", jnum(self.exit_code())),
            ("identity_violations", JsonValue::Array(self.identity_violations.iter().map(CxIdentityViolation::to_json_value).collect())),
            ("refusal_codes", jstr_arr(&codes)),
            ("scanned_crates", jstr_arr(&self.scanned_crates)),
            ("scanned_files", jnum(self.scanned_files)),
            ("verdict", jstr(if self.passed() { "PASS" } else { "FAIL" })),
            ("violations", JsonValue::Array(self.violations.iter().map(CxViolation::to_json_value).collect())),
        ])
    }
}

// ============================================================================
// Rust Lexer (skips comments, strings, raw strings, char literals & lifetimes)
// ============================================================================

#[derive(Debug, Clone, PartialEq, Eq)]
enum TokKind { Ident(String), PathSep, Punct(char) }

#[derive(Debug, Clone)]
struct Tok { kind: TokKind, line: usize, col: usize }

fn is_id_start(c: char) -> bool { c == '_' || c.is_alphabetic() }
fn is_id_cont(c: char) -> bool { c == '_' || c.is_alphanumeric() }

fn lex_rust(src: &str) -> Vec<Tok> {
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
        // Raw string: r"...", r#"..."#, br#"..."#, cr#"..."#
        let raw_pre = match (cs.get(i), cs.get(i + 1)) {
            (Some(&'r'), _) => Some(1),
            (Some(&'b' | &'c'), Some(&'r')) => Some(2),
            _ => None,
        };
        if let Some(plen) = raw_pre {
            let mut h = 0usize;
            while cs.get(i + plen + h) == Some(&'#') { h += 1; }
            if cs.get(i + plen + h) == Some(&'"') {
                for _ in 0..(plen + h + 1) { step(&mut i, &mut line, &mut col); }
                while i < n {
                    if cs[i] == '"' && (0..h).all(|k| cs.get(i + 1 + k) == Some(&'#')) {
                        for _ in 0..(1 + h) { step(&mut i, &mut line, &mut col); }
                        break;
                    }
                    step(&mut i, &mut line, &mut col);
                }
                continue;
            }
        }
        // Normal / byte / C string
        if ch == '"' || ((ch == 'b' || ch == 'c') && cs.get(i + 1) == Some(&'"')) {
            if ch != '"' { step(&mut i, &mut line, &mut col); }
            step(&mut i, &mut line, &mut col);
            while i < n {
                if cs[i] == '\\' { step(&mut i, &mut line, &mut col); step(&mut i, &mut line, &mut col); }
                else if cs[i] == '"' { step(&mut i, &mut line, &mut col); break; }
                else { step(&mut i, &mut line, &mut col); }
            }
            continue;
        }
        // Char / byte char literal or lifetime
        if (ch == 'b' && cs.get(i + 1) == Some(&'\'')) || ch == '\'' {
            if ch == 'b' { step(&mut i, &mut line, &mut col); }
            let is_char = matches!(cs.get(i + 1), Some(&'\\'))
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
        if ch == ':' && cs.get(i + 1) == Some(&':') {
            step(&mut i, &mut line, &mut col); step(&mut i, &mut line, &mut col);
            out.push(Tok { kind: TokKind::PathSep, line: tl, col: tc });
        } else {
            step(&mut i, &mut line, &mut col);
            out.push(Tok { kind: TokKind::Punct(ch), line: tl, col: tc });
        }
    }
    out
}

// ============================================================================
// `use` Tree Parsing & Alias-Invariant D-27 Analyzer
// ============================================================================

pub(crate) struct UseLeaf {
    pub(crate) segs: Vec<String>,
    pub(crate) alias: Option<String>,
    pub(crate) is_glob: bool,
    pub(crate) line: usize,
    pub(crate) col: usize,
}

fn id_at(toks: &[Tok], i: usize) -> Option<&str> {
    match &toks.get(i)?.kind { TokKind::Ident(s) => Some(s.as_str()), _ => None }
}
fn is_punct(toks: &[Tok], i: usize, c: char) -> bool {
    matches!(toks.get(i), Some(Tok { kind: TokKind::Punct(p), .. }) if *p == c)
}
fn is_sep(toks: &[Tok], i: usize) -> bool {
    matches!(toks.get(i), Some(Tok { kind: TokKind::PathSep, .. }))
}

fn parse_use_tree(toks: &[Tok], pos: &mut usize, pre: &[String], out: &mut Vec<UseLeaf>) {
    if is_sep(toks, *pos) { *pos += 1; }
    if is_punct(toks, *pos, '*') {
        let t = &toks[*pos];
        *pos += 1;
        out.push(UseLeaf { segs: pre.to_vec(), alias: None, is_glob: true, line: t.line, col: t.col });
        return;
    }
    if is_punct(toks, *pos, '{') {
        *pos += 1;
        while *pos < toks.len() && !is_punct(toks, *pos, '}') {
            if is_punct(toks, *pos, ',') { *pos += 1; continue; }
            let before = *pos;
            parse_use_tree(toks, pos, pre, out);
            if *pos == before { *pos += 1; }
        }
        if is_punct(toks, *pos, '}') { *pos += 1; }
        return;
    }
    let (start, mut segs, mut ln, mut cl) = (*pos, pre.to_vec(), 0usize, 0usize);
    while let Some(id) = id_at(toks, *pos) {
        if ln == 0 { ln = toks[*pos].line; cl = toks[*pos].col; }
        if id != "self" { segs.push(id.to_string()); }
        *pos += 1;
        if is_sep(toks, *pos) {
            *pos += 1;
            if is_punct(toks, *pos, '{') || is_punct(toks, *pos, '*') {
                parse_use_tree(toks, pos, &segs, out);
                return;
            }
        } else { break; }
    }
    if *pos == start { return; }
    let mut alias = None;
    if id_at(toks, *pos) == Some("as") && let Some(a) = id_at(toks, *pos + 1) {
        alias = Some(a.to_string());
        *pos += 2;
    }
    if !segs.is_empty() {
        out.push(UseLeaf { segs, alias, is_glob: false, line: ln, col: cl });
    }
}

pub(crate) fn rust_use_leaves(tokens: &[crate::check_flags::Tok]) -> Vec<UseLeaf> {
    use crate::check_flags::TokKind as RustToken;
    let tokens: Vec<_> = tokens.iter().map(|token| Tok {
        kind: match &token.kind {
            RustToken::Ident(name) => TokKind::Ident(name.clone()),
            RustToken::PathSep => TokKind::PathSep,
            RustToken::Punct(ch) => TokKind::Punct(*ch),
            _ => TokKind::Punct('?'),
        },
        line: token.line,
        col: token.col,
    }).collect();
    let mut leaves = Vec::new();
    let mut start = 0;
    parse_use_tree(&tokens, &mut start, &[], &mut leaves);
    leaves
}

fn mk_viol(cr: &str, file: &str, line: usize, col: usize, sym: &str, clause: &str, detail: String) -> CxViolation {
    CxViolation {
        crate_name: cr.to_string(), file: file.to_string(), line, col, symbol: sym.to_string(),
        clause: clause.to_string(), refusal_code: REFUSAL_CX_OUTSIDE_CONFINED.to_string(),
        refusal_title: REFUSAL_CX_OUTSIDE_CONFINED_TITLE.to_string(), detail,
    }
}

pub fn scan_rust_source_for_cx(crate_name: &str, file_label: &str, src: &str) -> Vec<CxViolation> {
    let toks = lex_rust(src);
    let is_d27 = D27_CX_CRATES.contains(&crate_name);
    let is_sim = FS_EXEC_CX_CRATES.contains(&crate_name);
    let mut as_roots: BTreeSet<String> = ["asupersync".to_string()].into();
    let mut fe_roots: BTreeSet<String> = ["fs_exec".to_string()].into();
    let mut fk_roots: BTreeSet<String> = ["franken_kernel".to_string()].into();
    let mut viols = Vec::new();
    let mut use_ranges: Vec<(usize, usize)> = Vec::new();

    // Pass 1: `extern crate` and `use` trees (alias discovery + import enforcement).
    let mut i = 0usize;
    while i < toks.len() {
        if id_at(&toks, i) == Some("extern") && id_at(&toks, i + 1) == Some("crate")
            && let Some(orig) = id_at(&toks, i + 2)
        {
            let (ln, cl) = (toks[i + 2].line, toks[i + 2].col);
            let mut j = i + 3;
            let alias = if id_at(&toks, j) == Some("as") && let Some(a) = id_at(&toks, j + 1) {
                j += 2; Some(a.to_string())
            } else { None };
            if orig == "asupersync" {
                if let Some(ref a) = alias { as_roots.insert(a.clone()); }
                if !is_d27 {
                    let sym = alias.as_ref().map_or("extern crate asupersync".into(), |a| format!("extern crate asupersync as {a}"));
                    viols.push(mk_viol(crate_name, file_label, ln, cl, &sym, "D-27.2/3", format!("crate '{crate_name}' links `{sym}` outside D-27 crates")));
                }
            } else if orig == "fs_exec" && let Some(a) = alias { fe_roots.insert(a); }
            else if orig == "franken_kernel" && let Some(a) = alias { fk_roots.insert(a); }
            i = j;
            continue;
        }
        let prev_mem = i > 0 && (is_sep(&toks, i - 1) || is_punct(&toks, i - 1, '.'));
        if id_at(&toks, i) == Some("use") && !prev_mem {
            let (start, mut pos, mut leaves) = (i, i + 1, Vec::new());
            parse_use_tree(&toks, &mut pos, &[], &mut leaves);
            while pos < toks.len() && !is_punct(&toks, pos, ';') { pos += 1; }
            let end = (pos + 1).min(toks.len());
            use_ranges.push((start, end));
            for lf in &leaves {
                let Some(root) = lf.segs.first() else { continue };
                let mut sym = lf.segs.join("::");
                if lf.is_glob { sym = if sym.is_empty() { "*".into() } else { format!("{sym}::*") }; }
                if let Some(a) = &lf.alias { sym = format!("{sym} as {a}"); }
                if let Some(a) = &lf.alias && a != "_" {
                    if as_roots.contains(root) { as_roots.insert(a.clone()); }
                    if fe_roots.contains(root) { fe_roots.insert(a.clone()); }
                    if fk_roots.contains(root) { fk_roots.insert(a.clone()); }
                }
                let has_cx = lf.is_glob || lf.segs.iter().skip(1).any(|s| s == "Cx");
                if fk_roots.contains(root) && has_cx {
                    viols.push(mk_viol(crate_name, file_label, lf.line, lf.col, &sym, "D-27.5", format!("crate '{crate_name}' imports forbidden `franken_kernel::Cx` (`{sym}`)")));
                } else if fe_roots.contains(root) && has_cx {
                    if !is_sim { viols.push(mk_viol(crate_name, file_label, lf.line, lf.col, &sym, "D-27.4", format!("crate '{crate_name}' imports `fs_exec::Cx` (`{sym}`); allowed only in `fpline-simbridge`"))); }
                } else if as_roots.contains(root) {
                    if !is_d27 { viols.push(mk_viol(crate_name, file_label, lf.line, lf.col, &sym, "D-27.2/3", format!("crate '{crate_name}' imports `{sym}` outside D-27 crates"))); }
                } else if !is_d27 && !is_sim && let Some(hit) = lf.segs.iter().find(|s| FORBIDDEN_BOUNDARY_IDENTS.contains(&s.as_str())) {
                    viols.push(mk_viol(crate_name, file_label, lf.line, lf.col, &sym, "D-27.3", format!("crate '{crate_name}' names `{hit}` via `{sym}` outside D-27 crates")));
                }
            }
            i = end;
            continue;
        }
        i += 1;
    }

    // Pass 2: Qualified paths & standalone identifiers outside `use` statements.
    let mut idx = 0usize;
    while idx < toks.len() {
        if use_ranges.iter().any(|&(s, e)| idx >= s && idx < e) { idx += 1; continue; }
        let pstart = if is_sep(&toks, idx) && id_at(&toks, idx + 1).is_some() { idx + 1 } else { idx };
        let Some(first) = id_at(&toks, pstart) else { idx += 1; continue };
        let (line, col) = (toks[pstart].line, toks[pstart].col);
        let mut segs = vec![(first, line, col)];
        let mut cur = pstart + 1;
        while is_sep(&toks, cur) && let Some(nxt) = id_at(&toks, cur + 1) {
            segs.push((nxt, toks[cur + 1].line, toks[cur + 1].col));
            cur += 2;
        }
        if segs.len() >= 2 {
            let root = segs[0].0;
            let joined = segs.iter().map(|s| s.0).collect::<Vec<_>>().join("::");
            if fk_roots.contains(root) && segs[1..].iter().any(|s| s.0 == "Cx") {
                viols.push(mk_viol(crate_name, file_label, line, col, &joined, "D-27.5", format!("crate '{crate_name}' references forbidden `franken_kernel::Cx` (`{joined}`)")));
            } else if fe_roots.contains(root) && segs[1..].iter().any(|s| s.0 == "Cx") {
                if !is_sim { viols.push(mk_viol(crate_name, file_label, line, col, &joined, "D-27.4", format!("crate '{crate_name}' references `fs_exec::Cx` (`{joined}`) outside `fpline-simbridge`"))); }
            } else if as_roots.contains(root) {
                if !is_d27 { viols.push(mk_viol(crate_name, file_label, line, col, &joined, "D-27.2/3", format!("crate '{crate_name}' names `{joined}` outside D-27 crates"))); }
            } else if !is_d27 && !is_sim && let Some(&(hit, hl, hc)) = segs.iter().find(|s| FORBIDDEN_BOUNDARY_IDENTS.contains(&s.0)) {
                viols.push(mk_viol(crate_name, file_label, hl, hc, &joined, "D-27.3", format!("crate '{crate_name}' names `{hit}` in `{joined}` outside D-27 crates")));
            }
        } else if !is_d27 && !is_sim && !(pstart > 0 && is_punct(&toks, pstart - 1, '.')) && FORBIDDEN_BOUNDARY_IDENTS.contains(&first) {
            viols.push(mk_viol(crate_name, file_label, line, col, first, "D-27.3", format!("crate '{crate_name}' names forbidden boundary identifier `{first}` outside D-27 crates")));
        }
        idx = cur;
    }
    viols.sort();
    viols.dedup();
    viols
}

// ============================================================================
// Directory Discovery & Clause-1 Single-Identity Check
// ============================================================================

fn read_pkg_name(manifest: &Path) -> Option<String> {
    parse_toml(&fs::read_to_string(manifest).ok()?).ok()?
        .get("package")?.as_table()?.get("name")?.as_str().map(ToOwned::to_owned)
}

fn collect_rs(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    if !dir.exists() { return Ok(()); }
    let mut entries: Vec<PathBuf> = fs::read_dir(dir)
        .map_err(|e| format!("failed reading {}: {e}", dir.display()))?
        .filter_map(|r| r.ok().map(|e| e.path())).collect();
    entries.sort();
    for p in entries {
        if p.is_dir() {
            if matches!(p.file_name().and_then(|n| n.to_str()), Some("target" | ".git")) { continue; }
            collect_rs(&p, out)?;
        } else if p.extension().and_then(|e| e.to_str()) == Some("rs") {
            out.push(p);
        }
    }
    Ok(())
}

pub fn scan_cx_directory(source_root: &Path, include_xtask: bool) -> Result<CxReport, String> {
    let t0 = Instant::now();
    let mut crates = Vec::new();
    if source_root.exists() {
        let root_m = source_root.join("Cargo.toml");
        if root_m.is_file() && let Some(pkg) = read_pkg_name(&root_m) {
            if include_xtask || pkg != "xtask" { crates.push((pkg, source_root.to_path_buf())); }
        } else {
            let dir = if root_m.is_file() && source_root.join("crates").is_dir() {
                source_root.join("crates")
            } else { source_root.to_path_buf() };
            let mut subs: Vec<PathBuf> = fs::read_dir(&dir)
                .map_err(|e| format!("failed reading {}: {e}", dir.display()))?
                .filter_map(|r| r.ok().map(|e| e.path())).filter(|p| p.is_dir()).collect();
            subs.sort();
            for sub in subs {
                let Some(dn) = sub.file_name().and_then(|n| n.to_str()) else { continue };
                if dn.starts_with('.') || dn == "target" { continue; }
                let cname = read_pkg_name(&sub.join("Cargo.toml")).unwrap_or_else(|| dn.to_string());
                if include_xtask || cname != "xtask" { crates.push((cname, sub)); }
            }
        }
    }
    crates.sort();
    let (mut scanned_crates, mut scanned_files, mut violations) = (Vec::new(), 0usize, Vec::new());
    for (cname, cdir) in crates {
        scanned_crates.push(cname.clone());
        let mut files = Vec::new();
        collect_rs(&cdir, &mut files)?;
        for f in files {
            scanned_files += 1;
            let raw = fs::read_to_string(&f).map_err(|e| format!("failed reading {}: {e}", f.display()))?;
            let rel = f.strip_prefix(source_root).unwrap_or(&f).to_string_lossy().replace('\\', "/");
            violations.extend(scan_rust_source_for_cx(&cname, &rel, &raw));
        }
    }
    violations.sort();
    violations.dedup();
    Ok(CxReport { scanned_crates, scanned_files, violations, identity_violations: Vec::new(), elapsed_ms: t0.elapsed().as_millis() })
}

pub fn check_single_asupersync_identity(meta: &CargoMetadata, profile: Option<&BuildProfile>) -> Vec<CxIdentityViolation> {
    let mut out = Vec::new();
    let pid = profile.map_or_else(|| "default".to_string(), |p| p.id.clone());
    let targets: Vec<(String, Option<&str>)> = match profile {
        Some(p) if p.is_satellite() => return out,
        Some(p) => p.process.iter().filter(|(_, s)| !s.satellite && s.uses_runtime)
            .map(|(b, s)| (b.clone(), Some(s.package.as_str()))).collect(),
        None => vec![("workspace".to_string(), None)],
    };
    for (proc_name, root_pkg) in targets {
        let mut vis = BTreeSet::new();
        let mut q = VecDeque::new();
        if let Some(rn) = root_pkg {
            for (id, p) in &meta.packages { if p.name == rn && vis.insert(id.clone()) { q.push_back(id.clone()); } }
        }
        if q.is_empty() {
            if let Some(r) = &meta.resolve_root { if vis.insert(r.clone()) { q.push_back(r.clone()); } }
            else { for m in &meta.workspace_members { if vis.insert(m.clone()) { q.push_back(m.clone()); } } }
        }
        if q.is_empty() { vis.extend(meta.packages.keys().cloned()); }
        while let Some(cur) = q.pop_front() {
            if let Some(node) = meta.resolve_nodes.get(&cur) {
                for e in &node.deps {
                    let non_dev = e.kinds.is_empty() || e.kinds.iter().any(|k| !matches!(k.as_deref(), Some("dev")));
                    if non_dev && !e.pkg_id.is_empty() && vis.insert(e.pkg_id.clone()) { q.push_back(e.pkg_id.clone()); }
                }
            }
        }
        let mut seen: BTreeMap<String, PackageIdentity> = BTreeMap::new();
        for id in &vis {
            if let Some(p) = meta.packages.get(id) && p.name == "asupersync" {
                let source = p.source.clone().unwrap_or_else(|| "workspace".to_string());
                let pin = p.checksum.clone().unwrap_or_else(|| {
                    if source.starts_with("git+") { parse_git_source_rev(&source).map(|(_, r)| r).unwrap_or_default() }
                    else { String::new() }
                });
                seen.insert(id.clone(), PackageIdentity { name: p.name.clone(), version: p.version.clone(), source, pin });
            }
        }
        if seen.len() > 1 {
            let rendered: Vec<String> = seen.into_iter().map(|(id, pi)| format!("{id} [{}]", pi.display())).collect();
            out.push(CxIdentityViolation {
                profile_id: pid.clone(), process: proc_name.clone(),
                refusal_code: REFUSAL_SECOND_ASUPERSYNC_ID.to_string(),
                refusal_title: REFUSAL_SECOND_ASUPERSYNC_TITLE.to_string(),
                detail: format!("process '{proc_name}' in profile '{pid}' resolves {} distinct asupersync identities: {}", rendered.len(), rendered.join("; ")),
                identities: rendered,
            });
        }
    }
    out
}

pub fn run(args: &[String]) -> ExitCode {
    let (mut src_root, mut meta_p, mut profs_p, mut prof_id, mut fix_root) = (None, None, None, None, None);
    let (mut inc_xtask, mut json_out, mut i) = (false, false, 0usize);
    while i < args.len() {
        let next = |i: &mut usize, f: &str| -> Result<String, ExitCode> {
            *i += 1;
            args.get(*i).cloned().ok_or_else(|| { eprintln!("check-cx: {f} requires a value"); ExitCode::from(2) })
        };
        match args[i].as_str() {
            "-h" | "--help" => {
                eprintln!("Usage: xtask check-cx [--source-root <dir>] [--metadata <f>] [--profiles <f>] [--profile <id>] [--fixture-root <dir>] [--include-xtask] [--json]");
                return ExitCode::SUCCESS;
            }
            "--source-root" => match next(&mut i, "--source-root") { Ok(v) => src_root = Some(PathBuf::from(v)), Err(c) => return c },
            "--metadata" => match next(&mut i, "--metadata") { Ok(v) => meta_p = Some(PathBuf::from(v)), Err(c) => return c },
            "--profiles" => match next(&mut i, "--profiles") { Ok(v) => profs_p = Some(PathBuf::from(v)), Err(c) => return c },
            "--profile" => match next(&mut i, "--profile") { Ok(v) => prof_id = Some(v), Err(c) => return c },
            "--fixture-root" => match next(&mut i, "--fixture-root") { Ok(v) => fix_root = Some(PathBuf::from(v)), Err(c) => return c },
            "--include-xtask" => inc_xtask = true,
            "--json" => json_out = true,
            other => { eprintln!("check-cx: unknown argument `{other}`"); return ExitCode::from(2); }
        }
        i += 1;
    }
    let t0 = Instant::now();
    let mut rep = match scan_cx_directory(&src_root.unwrap_or_else(|| PathBuf::from("crates")), inc_xtask) {
        Ok(r) => r,
        Err(e) => { eprintln!("check-cx: FAIL: {e}"); return ExitCode::FAILURE; }
    };
    if let Some(mp) = meta_p {
        let meta = match fs::read_to_string(&mp).map_err(|e| e.to_string())
            .and_then(|s| parse_cargo_metadata_json(&s, fix_root.as_deref()))
        {
            Ok(m) => m,
            Err(e) => { eprintln!("check-cx: metadata error: {e}"); return ExitCode::FAILURE; }
        };
        let sel = if let Some(pp) = profs_p {
            let mf = match fs::read_to_string(&pp).map_err(|e| e.to_string()).and_then(|s| parse_build_profiles_toml(&s)) {
                Ok(m) => m,
                Err(e) => { eprintln!("check-cx: profiles error: {e}"); return ExitCode::FAILURE; }
            };
            let pid = prof_id.as_deref().unwrap_or("m0");
            match mf.profiles.get(pid) {
                Some(p) => Some(p.clone()),
                None => { eprintln!("check-cx: profile '{pid}' not found"); return ExitCode::FAILURE; }
            }
        } else { None };
        rep.identity_violations = check_single_asupersync_identity(&meta, sel.as_ref());
    }
    rep.elapsed_ms = t0.elapsed().as_millis();
    if json_out {
        println!("{}", rep.to_json_value().to_canonical_json());
    } else if rep.passed() {
        println!("check-cx: OK (crates={}, files={}, elapsed_ms={})", rep.scanned_crates.len(), rep.scanned_files, rep.elapsed_ms);
    } else {
        for v in &rep.violations { eprintln!("check-cx: FAIL [{} {}] {}:{}:{} ({}) — {}", v.refusal_code, v.refusal_title, v.file, v.line, v.col, v.clause, v.detail); }
        for iv in &rep.identity_violations { eprintln!("check-cx: FAIL [{} {}] profile={} process={} — {}", iv.refusal_code, iv.refusal_title, iv.profile_id, iv.process, iv.detail); }
    }
    ExitCode::from(rep.exit_code())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cx_outside_confined() {
        let src = "\nuse asupersync::Cx;\n\npub fn evaluate_tariff(_cx: &Cx) -> u64 { 42 }\n";
        let v = scan_rust_source_for_cx("fpline-tariff", "crates/fpline-tariff/src/lib.rs", src);
        assert!(!v.is_empty());
        assert!(v.iter().all(|x| x.refusal_code == REFUSAL_CX_OUTSIDE_CONFINED));
        assert_eq!(v[0].crate_name, "fpline-tariff");
        assert_eq!(v[0].file, "crates/fpline-tariff/src/lib.rs");
        assert_eq!(v[0].line, 2);
        assert!(v[0].symbol.contains("asupersync::Cx"));
    }

    #[test]
    fn cx_alias_rename_invariance() {
        let variants = [
            "use asupersync::Cx as C;\npub fn step(_: &C) {}\n",
            "use asupersync as a;\npub fn step(_: &a::Cx) {}\n",
            "use asupersync::{self as rt, cx::Cx as MyCtx};\npub fn step(_: &MyCtx) {}\n",
            "use asupersync::cx as c;\npub fn step(_: &c::Cx) {}\n",
            "use asupersync::*;\npub fn step() {}\n",
            "extern crate asupersync as rt;\npub fn step(_: &rt::Cx) {}\n",
            "use crate::hidden::r#Cx as C;\npub fn step(_: &C) {}\n",
            "pub fn step(_s: Scope, _b: Budget) {}\n",
        ];
        for (idx, src) in variants.iter().enumerate() {
            let v = scan_rust_source_for_cx("fpline-tariff", &format!("crates/fpline-tariff/src/v{idx}.rs"), src);
            assert!(!v.is_empty() && v.iter().all(|x| x.refusal_code == REFUSAL_CX_OUTSIDE_CONFINED), "variant {idx} failed");
        }
    }

    #[test]
    fn cx_allowed_in_eight_d27_crates() {
        let src = "use asupersync::{Cx, Scope, Budget};\npub fn run(cx: &Cx, _s: &Scope, _b: Budget) { let _ = asupersync::Cx::id(cx); }\n";
        for &c in D27_CX_CRATES {
            assert!(scan_rust_source_for_cx(c, &format!("crates/{c}/src/lib.rs"), src).is_empty(), "{c} rejected");
        }
    }

    #[test]
    fn fs_exec_cx_confined_to_simbridge() {
        let src = "use fs_exec::Cx;\npub fn run(_: &Cx) {}\n";
        assert!(scan_rust_source_for_cx("fpline-simbridge", "satellites/fpline-simbridge/src/lib.rs", src).is_empty());
        for c in ["fpline-runtime", "fpline-tariff", "fpline-simworker"] {
            let bad = scan_rust_source_for_cx(c, &format!("crates/{c}/src/lib.rs"), src);
            assert!(!bad.is_empty() && bad[0].refusal_code == REFUSAL_CX_OUTSIDE_CONFINED);
        }
        let bad_alias = scan_rust_source_for_cx("fpline-runtime", "crates/fpline-runtime/src/lib.rs", "use fs_exec as fe;\npub fn run(_: &fe::Cx) {}\n");
        assert!(!bad_alias.is_empty() && bad_alias[0].refusal_code == REFUSAL_CX_OUTSIDE_CONFINED);
    }

    #[test]
    fn franken_kernel_cx_never_allowed() {
        for c in ["fpline-runtime", "fpline-simbridge", "fpline-tariff"] {
            for src in ["use franken_kernel::Cx as K;\npub fn r(_: &K) {}\n", "use franken_kernel as fk;\npub fn r(_: &fk::Cx) {}\n"] {
                let bad = scan_rust_source_for_cx(c, "src/lib.rs", src);
                assert!(!bad.is_empty() && bad[0].refusal_code == REFUSAL_CX_OUTSIDE_CONFINED);
            }
        }
    }

    #[test]
    fn comments_and_strings_do_not_false_positive() {
        let src = r##"
// Kernels take explicit now, seeds and Checkpoint instead of asupersync::Cx, Scope, or Budget.
/* Nested /* block comment mentioning Cx, Scope, Budget, fs_exec::Cx, franken_kernel::Cx */ */
pub const DOC: &str = "asupersync::Cx Scope Budget franken_kernel::Cx";
pub const RAW: &str = r#"use asupersync::Cx as C;"#;
pub fn clean<'a>(now_ns: u64, _tag: &'a str, ch: char) -> u64 { let _ = '\''; let _ = ch; now_ns }
"##;
        assert!(scan_rust_source_for_cx("fpline-tariff", "crates/fpline-tariff/src/lib.rs", src).is_empty());
    }

    #[test]
    fn check_cx_metadata_second_asupersync_identity_rejected() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("workspace root");
        let fdir = root.join("data/fixtures/bd-005");
        let mf = parse_build_profiles_toml(&fs::read_to_string(root.join("registries/build_profiles.toml")).expect("profiles")).expect("parse profiles");
        let m0 = mf.profiles.get("m0").expect("m0 profile");

        let clean_meta = parse_cargo_metadata_json(&fs::read_to_string(fdir.join("metadata/m0_clean.json")).expect("clean meta"), Some(&fdir)).expect("parse clean");
        assert!(check_single_asupersync_identity(&clean_meta, Some(m0)).is_empty());

        let bad_meta = parse_cargo_metadata_json(&fs::read_to_string(fdir.join("metadata/second_asupersync_id.json")).expect("bad meta"), Some(&fdir)).expect("parse bad");
        let ivs = check_single_asupersync_identity(&bad_meta, Some(m0));
        assert!(!ivs.is_empty(), "check-cx --metadata must reject second asupersync identity");
        assert!(ivs.iter().all(|v| v.refusal_code == REFUSAL_SECOND_ASUPERSYNC_ID));
        assert!(ivs.iter().any(|v| v.identities.iter().any(|id| id.contains("0.7.0")) && v.identities.iter().any(|id| id.contains("0.6.2"))));

        let mut rep = scan_cx_directory(&fdir.join("sources/clean_workspace/crates"), false).expect("scan clean");
        rep.identity_violations = ivs;
        assert_eq!(rep.exit_code(), 8);
        assert!(rep.refusal_codes().contains(REFUSAL_SECOND_ASUPERSYNC_ID));
    }
}
