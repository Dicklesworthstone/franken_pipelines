#![forbid(unsafe_code)]

//! BD-007: `xtask check-claims` — static enforcement of INV-CORE-13 / P5 §38.11 / GATE-UNITS-01.
//!
//! Denies by default any bare `f64` or `f32` crossing a public boundary (`pub fn`, `pub` struct
//! fields, `pub enum` variants, `pub trait` methods, `pub type`, `pub const`/`static`) in any
//! K (domain kernel) or E (engine) crate identified from BD-003's `check_layers` map.
//! Dimensionless positions pass only behind a named newtype or an explicit in-source exemption
//! naming the item and its dimensionless meaning, which `check-claims --json` always lists.
//!
//! Std-only; reuses `crate::check_budgets`, `crate::check_layers`, `crate::check_flags::lex_rust`,
//! `crate::check_cx::{jnum, jobj, jstr, jstr_arr}`, and `crate::hash`. CI diagnostics only.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use crate::check_budgets::{Layer, load_budgets_from_path};
use crate::check_cx::{jnum, jobj, jstr, jstr_arr};
use crate::check_flags::{Tok, TokKind, collect_rs_files, discover_crate_dirs, find_matching, lex_rust};
use crate::check_layers::{crate_layer_map, crates_in_layers};
use crate::hash::blake3::prefixed_digest as blake3_digest;
use crate::json::Json;

// ============================================================================
// Data Structures
// ============================================================================

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct ClaimViolation {
    pub crate_name: String,
    pub layer: String,
    pub file: String,
    pub line: usize,
    pub col: usize,
    pub code: String,
    pub symbol: String,
    pub float_ref: String,
    pub detail: String,
}

impl ClaimViolation {
    pub fn to_json_value(&self) -> Json {
        jobj(vec![
            ("code", jstr(&self.code)),
            ("col", jnum(self.col)),
            ("crate", jstr(&self.crate_name)),
            ("detail", jstr(&self.detail)),
            ("file", jstr(&self.file)),
            ("float_ref", jstr(&self.float_ref)),
            ("layer", jstr(&self.layer)),
            ("line", jnum(self.line)),
            ("symbol", jstr(&self.symbol)),
        ])
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct ClaimExemption {
    pub crate_name: String,
    pub layer: String,
    pub file: String,
    pub line: usize,
    pub item: String,
    pub reason: String,
}

impl ClaimExemption {
    pub fn to_json_value(&self) -> Json {
        jobj(vec![
            ("crate", jstr(&self.crate_name)),
            ("file", jstr(&self.file)),
            ("item", jstr(&self.item)),
            ("layer", jstr(&self.layer)),
            ("line", jnum(self.line)),
            ("reason", jstr(&self.reason)),
        ])
    }
}

#[derive(Debug, Clone)]
pub struct ClaimsReport {
    pub budgets_digest: String,
    pub registered_ke_crates: Vec<String>,
    pub scanned_ke_crates: Vec<String>,
    pub scanned_files: usize,
    pub violations: Vec<ClaimViolation>,
    pub exemptions: Vec<ClaimExemption>,
}

impl ClaimsReport {
    pub fn passed(&self) -> bool { self.violations.is_empty() }

    pub fn to_json_value(&self) -> Json {
        jobj(vec![
            ("budgets_digest", jstr(&self.budgets_digest)),
            ("check", jstr("check-claims")),
            ("exemptions", Json::Array(self.exemptions.iter().map(ClaimExemption::to_json_value).collect())),
            ("registered_ke_crate_count", jnum(self.registered_ke_crates.len())),
            ("scanned_files", jnum(self.scanned_files)),
            ("scanned_ke_crates", jstr_arr(&self.scanned_ke_crates)),
            ("verdict", jstr(if self.passed() { "PASS" } else { "FAIL" })),
            ("violations", Json::Array(self.violations.iter().map(ClaimViolation::to_json_value).collect())),
        ])
    }
}

// ============================================================================
// In-Source Dimensionless Exemption Parser
// ============================================================================

#[derive(Debug, Clone)]
struct ParsedExemption {
    line: usize,
    item: String,
    reason: String,
}

/// Parses `fpline-claims-exempt(item = "...", reason = "...")` directives from line comments or
/// `#[doc = "..."]` attributes, returning exemptions indexed by their directive line (1-based).
fn parse_exemptions_from_src(src: &str) -> Vec<ParsedExemption> {
    let mut out = Vec::new();
    for (idx, raw_line) in src.lines().enumerate() {
        let line_no = idx + 1;
        let line = raw_line.trim();
        let Some(pos) = line.find("fpline-claims-exempt(") else { continue };
        let body = &line[pos + "fpline-claims-exempt(".len()..];
        let normalized = body.replace("\\\"", "\"");
        let Some(end) = normalized.rfind(')') else { continue };
        let inner = &normalized[..end];
        let item = extract_kv_str(inner, "item");
        let reason = extract_kv_str(inner, "reason");
        if let (Some(it), Some(rs)) = (item, reason)
            && !it.trim().is_empty()
            && rs.trim().len() >= 8
        {
            out.push(ParsedExemption { line: line_no, item: it.trim().to_owned(), reason: rs.trim().to_owned() });
        }
    }
    out
}

fn extract_kv_str(s: &str, key: &str) -> Option<String> {
    let mut rest = s;
    while let Some(pos) = rest.find(key) {
        let before_ok = pos == 0 || !rest.as_bytes()[pos - 1].is_ascii_alphanumeric();
        let after = rest[pos + key.len()..].trim_start();
        if before_ok && let Some(after_eq) = after.strip_prefix('=') {
            let v = after_eq.trim_start();
            if let Some(q) = v.strip_prefix('"')
                && let Some(end_q) = q.find('"')
            {
                return Some(q[..end_q].to_owned());
            }
        }
        rest = &rest[pos + key.len()..];
    }
    None
}

fn match_exemption<'a>(exemptions: &'a [ParsedExemption], item_line: usize, symbol: &str) -> Option<&'a ParsedExemption> {
    exemptions.iter().rev().find(|e| {
        e.line < item_line && item_line.saturating_sub(e.line) <= 6 && e.item == symbol
    })
}

// ============================================================================
// Token Helpers & Crate-Wide Type Alias Float Taint Propagation
// ============================================================================

fn is_bare_pub(lex: &[Tok], pub_idx: usize) -> bool {
    matches!(&lex[pub_idx].kind, TokKind::Ident(id) if id == "pub")
        && lex.get(pub_idx + 1).is_none_or(|t| t.kind != TokKind::Punct('('))
}

fn is_test_attr(attr_toks: &[Tok]) -> bool {
    if attr_toks.len() == 1 && matches!(&attr_toks[0].kind, TokKind::Ident(id) if id == "test") {
        return true;
    }
    if matches!(attr_toks.first().map(|t| &t.kind), Some(TokKind::Ident(id)) if id == "cfg") {
        let mut saw_test = false;
        let mut saw_not_test = false;
        for (idx, t) in attr_toks.iter().enumerate() {
            if matches!(&t.kind, TokKind::Ident(id) if id == "not")
                && attr_toks.get(idx + 1).is_some_and(|n| n.kind == TokKind::Punct('('))
                && attr_toks.get(idx + 2).is_some_and(|n| matches!(&n.kind, TokKind::Ident(x) if x == "test"))
            {
                saw_not_test = true;
            } else if matches!(&t.kind, TokKind::Ident(id) if id == "test") {
                saw_test = true;
            }
        }
        return saw_test && !saw_not_test;
    }
    false
}

/// Strips `#[cfg(test)]` / `#[test]` items from a token slice so test-only code inside K/E
/// crates does not trigger public boundary diagnostics.
fn strip_test_items(toks: &[Tok]) -> Vec<Tok> {
    let mut out = Vec::with_capacity(toks.len());
    let mut i = 0usize;
    while i < toks.len() {
        if toks[i].kind == TokKind::Punct('#') {
            if toks.get(i + 1).is_some_and(|t| t.kind == TokKind::Punct('!'))
                && toks.get(i + 2).is_some_and(|t| t.kind == TokKind::Punct('['))
            {
                let close = find_matching(toks, i + 2, '[', ']');
                if is_test_attr(&toks[i + 3..close]) { return Vec::new(); }
                out.extend_from_slice(&toks[i..=close]);
                i = close + 1;
                continue;
            }
            if toks.get(i + 1).is_some_and(|t| t.kind == TokKind::Punct('[')) {
                let close = find_matching(toks, i + 1, '[', ']');
                if is_test_attr(&toks[i + 2..close]) {
                    // Skip chained attributes then skip the annotated item ({...} or ...;)
                    let mut j = close + 1;
                    while j < toks.len() {
                        if toks[j].kind == TokKind::Punct('#') && toks.get(j + 1).is_some_and(|t| t.kind == TokKind::Punct('[')) {
                            j = find_matching(toks, j + 1, '[', ']') + 1;
                            continue;
                        }
                        if toks[j].kind == TokKind::Punct('{') {
                            j = find_matching(toks, j, '{', '}') + 1;
                            break;
                        }
                        if toks[j].kind == TokKind::Punct(';') {
                            j += 1;
                            break;
                        }
                        j += 1;
                    }
                    i = j;
                    continue;
                }
                out.extend_from_slice(&toks[i..=close]);
                i = close + 1;
                continue;
            }
        }
        out.push(toks[i].clone());
        i += 1;
    }
    out
}

fn collect_type_aliases(toks: &[Tok], aliases: &mut BTreeMap<String, BTreeSet<String>>) {
    let mut i = 0usize;
    while i < toks.len() {
        if matches!(&toks[i].kind, TokKind::Ident(id) if id == "type")
            && let Some(Tok { kind: TokKind::Ident(name), .. }) = toks.get(i + 1)
        {
            let mut j = i + 2;
            while j < toks.len() && toks[j].kind != TokKind::Punct('=') && toks[j].kind != TokKind::Punct(';') {
                j += 1;
            }
            if j < toks.len() && toks[j].kind == TokKind::Punct('=') {
                let rhs_start = j + 1;
                while j < toks.len() && toks[j].kind != TokKind::Punct(';') { j += 1; }
                let entry = aliases.entry(name.clone()).or_default();
                for t in &toks[rhs_start..j] {
                    if let TokKind::Ident(id) = &t.kind { entry.insert(id.clone()); }
                }
            }
            i = j + 1;
            continue;
        }
        i += 1;
    }
}

fn compute_tainted_types(aliases: &BTreeMap<String, BTreeSet<String>>) -> BTreeSet<String> {
    let mut tainted: BTreeSet<String> = ["f64", "f32"].into_iter().map(str::to_owned).collect();
    loop {
        let before = tainted.len();
        for (alias, refs) in aliases {
            if refs.iter().any(|r| tainted.contains(r)) {
                tainted.insert(alias.clone());
            }
        }
        if tainted.len() == before { break; }
    }
    tainted
}

fn find_tainted_float(slice: &[Tok], tainted: &BTreeSet<String>) -> Option<(String, usize, usize)> {
    for t in slice {
        if let TokKind::Ident(id) = &t.kind && tainted.contains(id) {
            return Some((id.clone(), t.line, t.col));
        }
    }
    None
}

// ============================================================================
// Public Boundary Inspector (K and E Crates)
// ============================================================================

struct ScanCtx<'a> {
    crate_name: &'a str,
    layer: &'a str,
    file: &'a str,
    tainted: &'a BTreeSet<String>,
    exemptions_src: &'a [ParsedExemption],
    violations: Vec<ClaimViolation>,
    active_exemptions: Vec<ClaimExemption>,
}

impl<'a> ScanCtx<'a> {
    fn record_type_check(&mut self, code: &str, symbol: &str, item_line: usize, ty_slice: &[Tok], context: &str) {
        let Some((float_ref, fline, fcol)) = find_tainted_float(ty_slice, self.tainted) else { return };
        if let Some(ex) = match_exemption(self.exemptions_src, item_line, symbol) {
            self.active_exemptions.push(ClaimExemption {
                crate_name: self.crate_name.to_owned(), layer: self.layer.to_owned(),
                file: self.file.to_owned(), line: ex.line,
                item: ex.item.clone(), reason: ex.reason.clone(),
            });
            return;
        }
        self.violations.push(ClaimViolation {
            crate_name: self.crate_name.to_owned(), layer: self.layer.to_owned(),
            file: self.file.to_owned(), line: fline, col: fcol,
            code: code.to_owned(), symbol: symbol.to_owned(), float_ref: float_ref.clone(),
            detail: format!("{context} `{symbol}` exposes bare float `{float_ref}` at public {} boundary (INV-CORE-13)", self.layer),
        });
    }

    fn inspect_fn_sig(&mut self, lex: &[Tok], fn_idx: usize) -> usize {
        let Some(Tok { kind: TokKind::Ident(name), line: item_line, .. }) = lex.get(fn_idx + 1) else {
            return fn_idx + 1;
        };
        let mut j = fn_idx + 2;
        if lex.get(j).is_some_and(|t| t.kind == TokKind::Punct('<')) {
            j = find_matching(lex, j, '<', '>') + 1;
        }
        if !lex.get(j).is_some_and(|t| t.kind == TokKind::Punct('(')) { return j; }
        let params_end = find_matching(lex, j, '(', ')');
        let mut hdr_end = params_end + 1;
        while hdr_end < lex.len() && !matches!(lex[hdr_end].kind, TokKind::Punct('{') | TokKind::Punct(';')) {
            hdr_end += 1;
        }
        // Inspect both argument list `( ... )` and return type (`-> ...` before `where` / `{` / `;`).
        self.record_type_check("bare_float_signature", name, *item_line, &lex[j + 1..hdr_end], "public fn");
        if lex.get(hdr_end).is_some_and(|t| t.kind == TokKind::Punct('{')) {
            find_matching(lex, hdr_end, '{', '}') + 1
        } else {
            hdr_end + 1
        }
    }

    fn inspect_struct_body(&mut self, toks: &[Tok], struct_name: &str, open_idx: usize) -> usize {
        if toks[open_idx].kind == TokKind::Punct('{') {
            let close = find_matching(toks, open_idx, '{', '}');
            let mut k = open_idx + 1;
            while k < close {
                if toks[k].kind == TokKind::Punct('#') && toks.get(k + 1).is_some_and(|t| t.kind == TokKind::Punct('[')) {
                    k = find_matching(toks, k + 1, '[', ']') + 1;
                    continue;
                }
                if is_bare_pub(toks, k)
                    && let Some(Tok { kind: TokKind::Ident(fname), line: fline, .. }) = toks.get(k + 1)
                    && toks.get(k + 2).is_some_and(|t| t.kind == TokKind::Punct(':'))
                {
                    let ty_start = k + 3;
                    let ty_end = scan_field_end(toks, ty_start, close);
                    let qualified = format!("{struct_name}::{fname}");
                    let sym = if match_exemption(self.exemptions_src, *fline, &qualified).is_some() {
                        qualified.as_str()
                    } else {
                        fname.as_str()
                    };
                    self.record_type_check("bare_float_field", sym, *fline, &toks[ty_start..ty_end], "public struct field");
                    k = ty_end + 1;
                    continue;
                }
                k += 1;
            }
            close + 1
        } else if toks[open_idx].kind == TokKind::Punct('(') {
            let close = find_matching(toks, open_idx, '(', ')');
            let (mut k, mut field_idx) = (open_idx + 1, 0usize);
            while k < close {
                let end = scan_field_end(toks, k, close);
                if k < end && is_bare_pub(toks, k) {
                    let sym = format!("{struct_name}.{field_idx}");
                    self.record_type_check("bare_float_field", &sym, toks[k].line, &toks[k + 1..end], "public tuple field");
                }
                field_idx += 1;
                k = end + 1;
            }
            close + 1
        } else {
            open_idx + 1
        }
    }

    fn inspect_enum_body(&mut self, toks: &[Tok], enum_name: &str, open_idx: usize) -> usize {
        let close = find_matching(toks, open_idx, '{', '}');
        let mut k = open_idx + 1;
        while k < close {
            if toks[k].kind == TokKind::Punct('#') && toks.get(k + 1).is_some_and(|t| t.kind == TokKind::Punct('[')) {
                k = find_matching(toks, k + 1, '[', ']') + 1;
                continue;
            }
            if let TokKind::Ident(vname) = &toks[k].kind {
                let vline = toks[k].line;
                if toks.get(k + 1).is_some_and(|t| t.kind == TokKind::Punct('(')) {
                    let c = find_matching(toks, k + 1, '(', ')');
                    let sym = format!("{enum_name}::{vname}");
                    self.record_type_check("bare_float_field", &sym, vline, &toks[k + 2..c], "public enum variant");
                    k = c + 1;
                    continue;
                } else if toks.get(k + 1).is_some_and(|t| t.kind == TokKind::Punct('{')) {
                    let c = find_matching(toks, k + 1, '{', '}');
                    let sym = format!("{enum_name}::{vname}");
                    self.record_type_check("bare_float_field", &sym, vline, &toks[k + 2..c], "public enum variant");
                    k = c + 1;
                    continue;
                }
            }
            k += 1;
        }
        close + 1
    }

    fn inspect_trait_body(&mut self, lex: &[Tok], open_idx: usize) -> usize {
        let close = find_matching(lex, open_idx, '{', '}');
        let mut k = open_idx + 1;
        while k < close {
            if let TokKind::Ident(id) = &lex[k].kind {
                if id.as_str() == "fn" {
                    k = self.inspect_fn_sig(lex, k);
                    continue;
                }
                if id.as_str() == "const"
                    && let Some(Tok { kind: TokKind::Ident(cname), line: cline, .. }) = lex.get(k + 1)
                    && matches!(lex.get(k + 2).map(|t| &t.kind), Some(TokKind::Punct(':')))
                {
                    let mut end = k + 3;
                    while end < close && !matches!(lex[end].kind, TokKind::Punct('=') | TokKind::Punct(';')) { end += 1; }
                    self.record_type_check("bare_float_const", cname, *cline, &lex[k + 3..end], "public trait const");
                    k = end + 1;
                    continue;
                }
            }
            k += 1;
        }
        close + 1
    }

    fn inspect_items(&mut self, toks: &[Tok], start: usize, end: usize) {
        let mut i = start;
        while i < end {
            if toks[i].kind == TokKind::Punct('#') && toks.get(i + 1).is_some_and(|t| t.kind == TokKind::Punct('[')) {
                i = find_matching(toks, i + 1, '[', ']') + 1;
                continue;
            }
            // Bare `pub` item
            if is_bare_pub(toks, i) {
                let mut j = i + 1;
                while j < end && matches!(&toks[j].kind, TokKind::Ident(id) if matches!(id.as_str(), "async" | "unsafe" | "const" | "extern")) {
                    // `pub const NAME: Type = ...;` vs `pub const fn ...`
                    if matches!(&toks[j].kind, TokKind::Ident(id) if id == "const")
                        && toks.get(j + 1).is_some_and(|n| !matches!(&n.kind, TokKind::Ident(x) if x == "fn"))
                    {
                        break;
                    }
                    if matches!(&toks[j].kind, TokKind::Ident(id) if id == "extern")
                        && toks.get(j + 1).is_some_and(|n| matches!(n.kind, TokKind::Str(_)))
                    {
                        j += 2;
                        continue;
                    }
                    j += 1;
                }
                if j >= end { break; }
                match &toks[j].kind {
                    TokKind::Ident(kw) if kw == "fn" => { i = self.inspect_fn_sig(toks, j); continue; }
                    TokKind::Ident(kw) if kw == "type" => {
                        if let Some(Tok { kind: TokKind::Ident(name), line: tline, .. }) = toks.get(j + 1) {
                            let mut k = j + 2;
                            while k < end && !matches!(toks[k].kind, TokKind::Punct('=') | TokKind::Punct(';')) { k += 1; }
                            if k < end && toks[k].kind == TokKind::Punct('=') {
                                let rhs_start = k + 1;
                                while k < end && toks[k].kind != TokKind::Punct(';') { k += 1; }
                                self.record_type_check("bare_float_type_alias", name, *tline, &toks[rhs_start..k], "public type alias");
                            }
                            i = k + 1;
                            continue;
                        }
                    }
                    TokKind::Ident(kw) if kw == "struct" => {
                        if let Some(Tok { kind: TokKind::Ident(sname), .. }) = toks.get(j + 1) {
                            let mut k = j + 2;
                            while k < end && !matches!(toks[k].kind, TokKind::Punct('{') | TokKind::Punct('(') | TokKind::Punct(';')) { k += 1; }
                            i = if k < end && matches!(toks[k].kind, TokKind::Punct('{') | TokKind::Punct('(')) {
                                self.inspect_struct_body(toks, sname, k)
                            } else { k + 1 };
                            continue;
                        }
                    }
                    TokKind::Ident(kw) if kw == "enum" => {
                        if let Some(Tok { kind: TokKind::Ident(ename), .. }) = toks.get(j + 1) {
                            let mut k = j + 2;
                            while k < end && toks[k].kind != TokKind::Punct('{') && toks[k].kind != TokKind::Punct(';') { k += 1; }
                            i = if k < end && toks[k].kind == TokKind::Punct('{') {
                                self.inspect_enum_body(toks, ename, k)
                            } else { k + 1 };
                            continue;
                        }
                    }
                    TokKind::Ident(kw) if kw == "trait" => {
                        let mut k = j + 1;
                        while k < end && toks[k].kind != TokKind::Punct('{') && toks[k].kind != TokKind::Punct(';') { k += 1; }
                        i = if k < end && toks[k].kind == TokKind::Punct('{') {
                            self.inspect_trait_body(toks, k)
                        } else { k + 1 };
                        continue;
                    }
                    TokKind::Ident(kw) if kw == "const" || kw == "static" => {
                        let name_idx = if kw == "static" && toks.get(j + 1).is_some_and(|t| matches!(&t.kind, TokKind::Ident(m) if m == "mut")) {
                            j + 2
                        } else { j + 1 };
                        if let Some(Tok { kind: TokKind::Ident(cname), line: cline, .. }) = toks.get(name_idx)
                            && toks.get(name_idx + 1).is_some_and(|t| t.kind == TokKind::Punct(':'))
                        {
                            let mut k = name_idx + 2;
                            while k < end && !matches!(toks[k].kind, TokKind::Punct('=') | TokKind::Punct(';')) { k += 1; }
                            self.record_type_check("bare_float_const", cname, *cline, &toks[name_idx + 2..k], "public const/static");
                            while k < end && toks[k].kind != TokKind::Punct(';') { k += 1; }
                            i = k + 1;
                            continue;
                        }
                    }
                    TokKind::Ident(kw) if kw == "mod" => {
                        let mut k = j + 1;
                        while k < end && toks[k].kind != TokKind::Punct('{') && toks[k].kind != TokKind::Punct(';') { k += 1; }
                        if k < end && toks[k].kind == TokKind::Punct('{') {
                            let close = find_matching(toks, k, '{', '}');
                            self.inspect_items(toks, k + 1, close);
                            i = close + 1;
                            continue;
                        }
                    }
                    _ => {}
                }
            }
            // Inherent `impl` block (may contain `pub fn` methods) — skip trait impls and function bodies.
            if matches!(&toks[i].kind, TokKind::Ident(id) if id == "impl") {
                let mut k = i + 1;
                let mut is_trait_impl = false;
                while k < end && toks[k].kind != TokKind::Punct('{') && toks[k].kind != TokKind::Punct(';') {
                    if matches!(&toks[k].kind, TokKind::Ident(id) if id == "for") { is_trait_impl = true; }
                    k += 1;
                }
                if k < end && toks[k].kind == TokKind::Punct('{') {
                    let close = find_matching(toks, k, '{', '}');
                    if !is_trait_impl {
                        self.inspect_items(toks, k + 1, close);
                    }
                    i = close + 1;
                    continue;
                }
            }
            // Skip private `fn` bodies so nested `pub` items inside functions don't trigger false positives.
            if matches!(&toks[i].kind, TokKind::Ident(id) if id == "fn") {
                let mut k = i + 1;
                while k < end && toks[k].kind != TokKind::Punct('{') && toks[k].kind != TokKind::Punct(';') { k += 1; }
                i = if k < end && toks[k].kind == TokKind::Punct('{') {
                    find_matching(toks, k, '{', '}') + 1
                } else { k + 1 };
                continue;
            }
            i += 1;
        }
    }
}

fn scan_field_end(toks: &[Tok], start: usize, limit: usize) -> usize {
    let (mut depth_a, mut depth_p, mut depth_b, mut k) = (0usize, 0usize, 0usize, start);
    while k < limit {
        match toks[k].kind {
            TokKind::Punct('<') => depth_a += 1,
            TokKind::Punct('>') => depth_a = depth_a.saturating_sub(1),
            TokKind::Punct('(') => depth_p += 1,
            TokKind::Punct(')') => depth_p = depth_p.saturating_sub(1),
            TokKind::Punct('[') => depth_b += 1,
            TokKind::Punct(']') => depth_b = depth_b.saturating_sub(1),
            TokKind::Punct(',') if depth_a == 0 && depth_p == 0 && depth_b == 0 => return k,
            _ => {}
        }
        k += 1;
    }
    limit
}

/// Scans a single K/E crate's `(file_label, source_text)` entries for bare float boundaries.
pub fn scan_crate_sources_for_claims(
    crate_name: &str,
    layer: Layer,
    files: &[(String, String)],
) -> (Vec<ClaimViolation>, Vec<ClaimExemption>) {
    if !matches!(layer, Layer::K | Layer::E) {
        return (Vec::new(), Vec::new());
    }
    let tokenized: Vec<(&str, Vec<Tok>, Vec<ParsedExemption>)> = files
        .iter()
        .map(|(label, src)| {
            let stripped = strip_test_items(&lex_rust(src));
            (label.as_str(), stripped, parse_exemptions_from_src(src))
        })
        .collect();

    let mut aliases = BTreeMap::new();
    for (_, toks, _) in &tokenized {
        collect_type_aliases(toks, &mut aliases);
    }
    let tainted = compute_tainted_types(&aliases);

    let (mut violations, mut exemptions) = (Vec::new(), Vec::new());
    for (file_label, toks, ex_src) in &tokenized {
        let mut ctx = ScanCtx {
            crate_name, layer: layer.as_str(), file: file_label,
            tainted: &tainted, exemptions_src: ex_src,
            violations: Vec::new(), active_exemptions: Vec::new(),
        };
        ctx.inspect_items(toks, 0, toks.len());
        violations.extend(ctx.violations);
        exemptions.extend(ctx.active_exemptions);
    }
    violations.sort();
    violations.dedup();
    exemptions.sort();
    exemptions.dedup();
    (violations, exemptions)
}

pub fn check_workspace_claims(
    root: &Path,
    budgets_path: &Path,
    extra_crates: &[(String, PathBuf)],
) -> Result<ClaimsReport, String> {
    let budgets_bytes = fs::read(budgets_path)
        .map_err(|e| format!("failed to read `{}`: {e}", budgets_path.display()))?;
    let budgets_digest = blake3_digest(&budgets_bytes);
    let registry = load_budgets_from_path(budgets_path, None).map_err(|errs| {
        errs.into_iter().map(|e| e.to_string()).collect::<Vec<_>>().join("; ")
    })?;
    let layer_map = crate_layer_map(&registry);
    let registered_ke_crates = crates_in_layers(&registry, &[Layer::K, Layer::E]);
    let ke_set: BTreeSet<String> = registered_ke_crates.iter().cloned().collect();

    let mut targets = discover_crate_dirs(root, false);
    for (name, dir) in extra_crates {
        targets.push((name.clone(), dir.clone()));
    }
    targets.sort();
    targets.dedup();

    let mut scanned_ke_crates = Vec::new();
    let mut scanned_files = 0usize;
    let mut violations = Vec::new();
    let mut exemptions = Vec::new();

    for (crate_name, scan_dir) in &targets {
        if !ke_set.contains(crate_name) { continue; }
        let Some(&layer) = layer_map.get(crate_name) else { continue };
        let mut file_pairs = Vec::new();
        for rs in collect_rs_files(scan_dir) {
            let src = fs::read_to_string(&rs)
                .map_err(|e| format!("failed to read `{}`: {e}", rs.display()))?;
            let rel = rs.strip_prefix(root).unwrap_or(&rs).display().to_string();
            file_pairs.push((rel, src));
            scanned_files += 1;
        }
        scanned_ke_crates.push(crate_name.clone());
        let (v, ex) = scan_crate_sources_for_claims(crate_name, layer, &file_pairs);
        violations.extend(v);
        exemptions.extend(ex);
    }
    violations.sort();
    exemptions.sort();

    Ok(ClaimsReport {
        budgets_digest,
        registered_ke_crates,
        scanned_ke_crates,
        scanned_files,
        violations,
        exemptions,
    })
}

pub fn run(args: &[String]) -> ExitCode {
    let mut root = PathBuf::from(".");
    let mut budgets_path: Option<PathBuf> = None;
    let mut extra_crates: Vec<(String, PathBuf)> = Vec::new();
    let mut json_out = false;

    let mut i = 0;
    while i < args.len() {
        let arg = args[i].as_str();
        let next = |i: &mut usize, flag: &str| -> Result<String, ExitCode> {
            *i += 1;
            args.get(*i).cloned().ok_or_else(|| { eprintln!("check-claims: {flag} requires a value"); ExitCode::from(2) })
        };
        match arg {
            "-h" | "--help" => {
                eprintln!("Usage: cargo run -p xtask -- check-claims [--root <d>] [--budgets <p>] [--crate-dir <name>=<d>] [--json]");
                return ExitCode::SUCCESS;
            }
            "--root" => match next(&mut i, "--root") { Ok(v) => root = PathBuf::from(v), Err(c) => return c },
            "--budgets" => match next(&mut i, "--budgets") { Ok(v) => budgets_path = Some(PathBuf::from(v)), Err(c) => return c },
            "--crate-dir" => match next(&mut i, "--crate-dir") {
                Ok(v) => match v.split_once('=') {
                    Some((n, p)) if !n.is_empty() && !p.is_empty() => extra_crates.push((n.to_owned(), PathBuf::from(p))),
                    _ => { eprintln!("check-claims: --crate-dir requires `<name>=<path>`"); return ExitCode::from(2); }
                },
                Err(c) => return c,
            },
            "--json" => json_out = true,
            other => { eprintln!("check-claims: unknown argument `{other}`"); return ExitCode::from(2); }
        }
        i += 1;
    }

    let budgets = budgets_path.unwrap_or_else(|| root.join("registries/budgets.toml"));
    let report = match check_workspace_claims(&root, &budgets, &extra_crates) {
        Ok(r) => r,
        Err(e) => { eprintln!("FAIL check-claims: {e}"); return ExitCode::from(1); }
    };
    if json_out {
        println!("{}", report.to_json_value().to_canonical_json());
    } else if report.passed() {
        println!(
            "PASS check-claims: ke_registered={} scanned_crates={} files={} exemptions={} violations=0",
            report.registered_ke_crates.len(), report.scanned_ke_crates.len(),
            report.scanned_files, report.exemptions.len()
        );
    } else {
        eprintln!("FAIL check-claims: violations={} exemptions={}", report.violations.len(), report.exemptions.len());
        for v in &report.violations {
            eprintln!("  - [{}] {}[{}] ({}:{}:{}): {}", v.code, v.crate_name, v.layer, v.file, v.line, v.col, v.detail);
        }
    }
    if report.passed() { ExitCode::SUCCESS } else { ExitCode::from(1) }
}

// ============================================================================
// Tests: Unit, Boundary, Exemption, and Seeded Fixture Verification (BD-007)
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::toml_lite::{self, Value as TomlValue};

    fn repo_root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("xtask under repo root").to_path_buf()
    }

    #[test]
    fn claim_boundary_f64() {
        let src = "pub fn line_pack(p: f64) -> f64 { p * 1.0 }".to_owned();
        let (v, _) = scan_crate_sources_for_claims("fpline-hydro", Layer::E, &[("src/lib.rs".to_owned(), src)]);
        assert!(v.iter().any(|d| d.code == "bare_float_signature" && d.symbol == "line_pack" && d.float_ref == "f64"), "{v:?}");
    }

    #[test]
    fn claim_boundary_typed() {
        let src = "pub fn split(q: ExactQty) -> Claim<ExactQty> { Claim::from(q) }".to_owned();
        let (v, ex) = scan_crate_sources_for_claims("fpline-ratebase", Layer::K, &[("src/lib.rs".to_owned(), src)]);
        assert!(v.is_empty() && ex.is_empty(), "typed signature must pass cleanly: {v:?}");
    }

    #[test]
    fn claim_private_f64() {
        let src = r#"
fn helper(x: f64) -> f64 { x * 2.0 }
pub(crate) fn crate_local(y: f32) -> f64 { f64::from(y) }
pub struct Internal { raw: f64 }
"#;
        let (v, _) = scan_crate_sources_for_claims("fpline-hydro", Layer::E, &[("src/lib.rs".to_owned(), src.to_owned())]);
        assert!(v.is_empty(), "private / pub(crate) f64 items must pass: {v:?}");
    }

    #[test]
    fn claim_alias_f64() {
        let src = "pub type Psi = f64;\npub fn f(p: Psi) -> Psi { p }\n".to_owned();
        let (v, _) = scan_crate_sources_for_claims("fpline-ratebase", Layer::K, &[("src/lib.rs".to_owned(), src)]);
        assert!(v.iter().any(|d| d.code == "bare_float_type_alias" && d.symbol == "Psi"), "{v:?}");
        assert!(v.iter().any(|d| d.code == "bare_float_signature" && d.symbol == "f" && d.float_ref == "Psi"), "{v:?}");

        // Private alias chained into a public fn must also be caught!
        let chained = "type Raw = f64;\ntype Wrap = Option<Raw>;\npub fn g(x: Wrap) {}\n".to_owned();
        let (vc, _) = scan_crate_sources_for_claims("fpline-claim", Layer::K, &[("src/lib.rs".to_owned(), chained)]);
        assert!(vc.iter().any(|d| d.code == "bare_float_signature" && d.symbol == "g" && d.float_ref == "Wrap"), "{vc:?}");
    }

    #[test]
    fn claim_wrapped_f64() {
        let src = r#"
pub struct ProfileBand {
    pub bounds: (f64, f64),
}
pub fn g(v: &[f64]) -> Option<f64> {
    v.first().copied()
}
"#;
        let (v, _) = scan_crate_sources_for_claims("fpline-hydro", Layer::E, &[("src/lib.rs".to_owned(), src.to_owned())]);
        assert!(v.iter().any(|d| d.code == "bare_float_field" && d.symbol == "bounds"), "{v:?}");
        assert!(v.iter().any(|d| d.code == "bare_float_signature" && d.symbol == "g"), "{v:?}");
    }

    #[test]
    fn claim_exempt_ratio() {
        let src = r#"
// fpline-claims-exempt(item = "compression_ratio", reason = "dimensionless ratio: outlet pressure over inlet pressure")
pub fn compression_ratio(p_out: ExactQty, p_in: ExactQty) -> f64 {
    p_out.ratio(&p_in)
}
"#;
        let (v, ex) = scan_crate_sources_for_claims("fpline-hydro", Layer::E, &[("src/lib.rs".to_owned(), src.to_owned())]);
        assert!(v.is_empty(), "exempt dimensionless ratio must pass: {v:?}");
        assert_eq!(ex.len(), 1);
        assert_eq!(ex[0].item, "compression_ratio");
        assert!(ex[0].reason.contains("dimensionless ratio"));

        // Exemption naming a different item must NOT exempt `other_fn`.
        let mismatch = r#"
// fpline-claims-exempt(item = "wrong_name", reason = "dimensionless ratio: mismatched item name")
pub fn other_fn(x: f64) -> f64 { x }
"#;
        let (vm, exm) = scan_crate_sources_for_claims("fpline-hydro", Layer::E, &[("src/lib.rs".to_owned(), mismatch.to_owned())]);
        assert!(!vm.is_empty() && exm.is_empty(), "mismatched exemption item must not suppress violation");
    }

    #[test]
    fn ke_layer_scoping_and_seeded_claim_fixtures() {
        let root = repo_root();
        let reg = load_budgets_from_path(&root.join("registries/budgets.toml"), None).expect("budgets");
        let layer_map = crate_layer_map(&reg);
        let ke = crates_in_layers(&reg, &[Layer::K, Layer::E]);
        assert_eq!(ke.len(), 44);
        assert!(ke.contains(&"fpline-hydro".to_owned()) && ke.contains(&"fpline-ratebase".to_owned()));
        assert!(!ke.contains(&"xtask".to_owned()) && !ke.contains(&"fpline-envelope".to_owned()));

        // Non-K/E crate (e.g. S0) is skipped.
        let (vs0, _) = scan_crate_sources_for_claims("fpline-units", Layer::S0, &[("src/lib.rs".to_owned(), "pub fn raw(x: f64) -> f64 { x }".to_owned())]);
        assert!(vs0.is_empty());

        // `pub trait` method and `pub enum` variant in K/E are rejected.
        let trait_src = "pub trait Solver { fn step(&self, dt: f64) -> f64; }\npub enum Reading { Raw(f64) }\n".to_owned();
        let (vt, _) = scan_crate_sources_for_claims("fpline-hydro", Layer::E, &[("src/lib.rs".to_owned(), trait_src)]);
        assert!(vt.iter().any(|d| d.code == "bare_float_signature" && d.symbol == "step"), "{vt:?}");
        assert!(vt.iter().any(|d| d.code == "bare_float_field" && d.symbol == "Reading::Raw"), "{vt:?}");

        // Verify all `check-claims` fixtures in manifest.toml.
        let manifest_text = fs::read_to_string(root.join("data/fixtures/bd-007/seeded/manifest.toml")).expect("manifest");
        let doc = toml_lite::parse(&manifest_text).expect("parse manifest");
        for item in doc.root.get("fixture").and_then(TomlValue::as_array).expect("[[fixture]]") {
            let tbl = item.as_table().expect("table");
            if tbl.get("check").and_then(TomlValue::as_str) != Some("check-claims") { continue; }
            let file = tbl.get("file").and_then(TomlValue::as_str).expect("file");
            let crate_name = tbl.get("crate").and_then(TomlValue::as_str).expect("crate");
            let expect = tbl.get("expect").and_then(TomlValue::as_str).expect("expect");
            let layer = *layer_map.get(crate_name).expect("crate in budgets.toml");
            let src = fs::read_to_string(root.join("data/fixtures/bd-007/seeded").join(file)).expect("read fixture");
            let (v, ex) = scan_crate_sources_for_claims(crate_name, layer, &[(file.to_owned(), src)]);
            if expect == "PASS" {
                assert!(v.is_empty(), "expected PASS for {file}: {v:?}");
                assert!(ex.iter().any(|e| e.item == "load_factor"), "expected load_factor exemption listed: {ex:?}");
            } else {
                let want_code = tbl.get("expected_code").and_then(TomlValue::as_str).expect("expected_code");
                let want_sym = tbl.get("expected_symbol").and_then(TomlValue::as_str).expect("expected_symbol");
                assert!(
                    v.iter().any(|d| d.code == want_code && d.symbol == want_sym),
                    "fixture {file} must fail with ({want_code}, {want_sym}): {v:?}"
                );
            }
        }
    }
}
