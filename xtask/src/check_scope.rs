#![forbid(unsafe_code)]

//! `xtask check-scope` — BD-003 GATE-SCOPE-01 non-test Rust LOC budgeting (warn at 80%,
//! BUDGET-AMEND ADR at 100%, hard block at >= 115% including exact equality even with an
//! ADR per PR2), low-LOC variance classes (§42.4 1–5), eligible first-consumer evidence,
//! and §45.7 licence/frankensim closure inspection recorded with §51.10 `GateRecord` fields.
//!
//! Std-only; reuses `check_budgets`, `check_deps`, and `check_layers` helpers.
//! Counts every crate honestly (including `xtask` itself, zero exemptions).
//! Emits CI diagnostics only (exit 0 pass, 1 fail, 2 CLI usage; never `FPLINE-REF-*`).

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::check_budgets::{BudgetRegistry, BudgetRow, Milestone, load_budgets_from_path, validate_contract_file};
use crate::check_deps::{
    BuildProfile, CargoMetadata, MetaPackage, RiderCheckResult, parse_cargo_metadata_json,
    verify_rider_license_text,
};
use crate::check_layers::{
    CommonProfileArgs, ParsedBudgetAmendAdr, has_approved_adr_status, is_bead_id,
    is_first_party_pkg, jnum, jobj, jopt, jstr, load_budget_amend_adrs, load_build_profiles,
    load_metadata_for_profile, reachable_resolved_ids, select_profile_root_ids,
};
use crate::hash::blake3::prefixed_digest as blake3_digest;
use crate::json::Json as JsonValue;
use crate::toml_lite::{self, Value as TomlValue};

const FRANKENSIM_CRATE_NAMES: &[&str] = &[
    "frankensim", "fs-matdb", "fs-thermochem", "fs-evidence", "fs-eproc", "fs-voi",
    "fs-robust", "fs-sparse", "fs-surrogate", "fs-ladder", "fs-exec", "fs-gasnet",
    "fs-core", "fs-sim",
];

const FRANKENSIM_RUST_IMPORTS: &[&str] = &[
    "frankensim", "fs_matdb", "fs_thermochem", "fs_evidence", "fs_eproc", "fs_voi",
    "fs_robust", "fs_sparse", "fs_surrogate", "fs_ladder", "fs_exec", "fs_gasnet",
];

// ============================================================================
// Non-test Rust LOC counter (lexer-aware, depth-aware, rustc module/target walker)
// ============================================================================

#[derive(Debug, Clone, PartialEq, Eq)]
struct ModDecl {
    name: String,
    path_attr: Option<String>,
    inline_stack: Vec<(String, Option<String>)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct IncludeDecl {
    path: String,
    from_manifest_dir: bool,
}

#[derive(Debug, Default)]
struct RustSourceScan {
    loc: u64,
    whole_file_cfg_test: bool,
    non_test_mods: Vec<ModDecl>,
    test_mods: Vec<ModDecl>,
    non_test_includes: Vec<IncludeDecl>,
    test_includes: Vec<IncludeDecl>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum DeclKind {
    Unknown,
    DeclSemiOnly,
    DeclBraceOrSemi,
    NonDecl,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SkipState {
    None,
    WholeFile,
    InInnerCfgBlock(usize),
    AwaitingItem {
        rb: usize,
        rp: usize,
        rk: usize,
        ra: usize,
        kind: DeclKind,
        saw_const_modifier: bool,
    },
    InItemBraces {
        target_brace_depth: usize,
    },
    AfterBraceTrailer,
}

/// Counts non-test Rust LOC in `src` (excluding blanks, comments, file-level `#![cfg(test)]`,
/// nested `#![cfg(test)]` blocks, and `#[cfg(test)]` / `#[test]` items while keeping
/// `#[cfg(not(test))]`). Returns `(non_test_loc, out_of_line_test_mod_names)`.
#[cfg(test)]
pub fn count_non_test_rust_loc_str(src: &str) -> (u64, Vec<String>) {
    let scan = analyze_rust_source(src);
    let mut names: Vec<String> = scan.test_mods.into_iter().map(|m| m.name).collect();
    names.sort();
    names.dedup();
    (scan.loc, names)
}

fn analyze_rust_source(src: &str) -> RustSourceScan {
    let bytes = src.as_bytes();
    let len = bytes.len();
    let mut scan = RustSourceScan::default();
    let (mut i, mut line_code) = (0usize, false);
    let mut brace_depth = 0usize;
    let mut skip = SkipState::None;

    // Inline `mod` nesting stack: `(brace_depth_inside_mod, name, optional_path_attr)`.
    let mut inline_mods: Vec<(usize, String, Option<String>)> = Vec::new();
    // Block entry snapshots for rolling back `mod name {` when an inner `#![cfg(test)]`
    // appears directly inside the module before any non-attribute token:
    // `(brace_depth_inside_block, loc_before_header, is_fresh_mod_header)`.
    let mut block_snapshots: Vec<(usize, u64, bool)> = Vec::new();

    // Pending `mod` declaration state (used in both non-test and skipped contexts).
    let mut pending_path_attr: Option<String> = None;
    let mut saw_mod = false;
    let mut mod_ident = String::new();
    let mut mod_header_loc_before = 0u64;

    let current_inline_stack = |stack: &[(usize, String, Option<String>)]| -> Vec<(String, Option<String>)> {
        stack.iter().map(|(_, n, p)| (n.clone(), p.clone())).collect()
    };

    while i < len {
        let b = bytes[i];
        if b == b'\n' {
            if line_code {
                scan.loc += 1;
            }
            line_code = false;
            i += 1;
            continue;
        }
        if matches!(b, b'\r' | b' ' | b'\t') {
            i += 1;
            continue;
        }

        // Line comment `//`
        if b == b'/' && bytes.get(i + 1) == Some(&b'/') {
            i += 2;
            while i < len && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        // Nested block comment `/* ... */`
        if b == b'/' && bytes.get(i + 1) == Some(&b'*') {
            i += 2;
            let mut depth = 1usize;
            while i < len && depth > 0 {
                if bytes[i] == b'\n' {
                    if line_code {
                        scan.loc += 1;
                    }
                    line_code = false;
                    i += 1;
                } else if bytes[i] == b'/' && bytes.get(i + 1) == Some(&b'*') {
                    depth += 1;
                    i += 2;
                } else if bytes[i] == b'*' && bytes.get(i + 1) == Some(&b'/') {
                    depth -= 1;
                    i += 2;
                } else {
                    i += 1;
                }
            }
            continue;
        }

        // Optional `;` or `,` immediately after `}` of a `#[cfg(test)]` braced item.
        if skip == SkipState::AfterBraceTrailer {
            if matches!(b, b';' | b',') {
                i += 1;
                skip = SkipState::None;
                continue;
            }
            skip = SkipState::None;
        }

        // Raw strings `r#"..."#`, `br#"..."#`, `cr#"..."#`
        if let Some(end) = try_skip_raw_string(bytes, i) {
            if skip == SkipState::None {
                mark_block_not_fresh(&mut block_snapshots, brace_depth);
                count_literal_lines(&bytes[i..end], &mut line_code, &mut scan.loc);
            }
            i = end;
            continue;
        }
        // Quoted strings `"..."`, `b"..."`, `c"..."`
        if b == b'"' || (matches!(b, b'b' | b'c') && bytes.get(i + 1) == Some(&b'"')) {
            let start = i;
            i = skip_quoted_string(bytes, i);
            if skip == SkipState::None {
                mark_block_not_fresh(&mut block_snapshots, brace_depth);
                count_literal_lines(&bytes[start..i], &mut line_code, &mut scan.loc);
            }
            continue;
        }
        // Single-scalar / escaped char literal (never mistakes `<'a, 'b>` lifetimes)
        if let Some(end) = try_skip_char_literal(bytes, i) {
            if skip == SkipState::None {
                mark_block_not_fresh(&mut block_snapshots, brace_depth);
                line_code = true;
            }
            i = end;
            continue;
        }

        // Attributes `#![...]` / `#[...]`
        if b == b'#' {
            let inner = bytes.get(i + 1) == Some(&b'!') && bytes.get(i + 2) == Some(&b'[');
            let outer = bytes.get(i + 1) == Some(&b'[');
            if inner || outer {
                let open = if inner { i + 2 } else { i + 1 };
                let end = scan_balanced_brackets(bytes, open);
                let attr = &src[open + 1..end.saturating_sub(1)];

                if inner {
                    if is_test_cfg_attr(attr) {
                        if brace_depth == 0 {
                            // File-level `#![cfg(test)]`: zero LOC, keep scanning to collect
                            // any out-of-line `mod` / `include!` declarations as test-only.
                            scan.whole_file_cfg_test = true;
                            scan.loc = 0;
                            line_code = false;
                            skip = SkipState::WholeFile;
                            saw_mod = false;
                            mod_ident.clear();
                            pending_path_attr = None;
                        } else if skip == SkipState::None {
                            // Depth-aware inner `#![cfg(test)]` inside a `{ ... }` block:
                            // skip ONLY this enclosing block, never zeroing prior prod LOC.
                            if let Some(&(bd, saved_loc, fresh_mod)) = block_snapshots.last()
                                && bd == brace_depth
                                && fresh_mod
                            {
                                scan.loc = saved_loc;
                            }
                            line_code = false;
                            skip = SkipState::InInnerCfgBlock(brace_depth - 1);
                            saw_mod = false;
                            mod_ident.clear();
                            pending_path_attr = None;
                        }
                        i = end;
                        continue;
                    }
                    if skip == SkipState::None {
                        count_literal_lines(&bytes[i..end], &mut line_code, &mut scan.loc);
                    }
                    i = end;
                    continue;
                }

                // Outer attribute `#[...]`
                if let Some(p) = extract_path_attr(attr) {
                    pending_path_attr = Some(p);
                }
                if is_test_cfg_attr(attr) {
                    if skip == SkipState::None {
                        skip = SkipState::AwaitingItem {
                            rb: 0,
                            rp: 0,
                            rk: 0,
                            ra: 0,
                            kind: DeclKind::Unknown,
                            saw_const_modifier: false,
                        };
                        saw_mod = false;
                        mod_ident.clear();
                    }
                    i = end;
                    continue;
                }
                if skip == SkipState::None {
                    mark_block_not_fresh(&mut block_snapshots, brace_depth);
                    count_literal_lines(&bytes[i..end], &mut line_code, &mut scan.loc);
                }
                i = end;
                continue;
            }
        }

        match skip {
            SkipState::AwaitingItem {
                mut rb,
                mut rp,
                mut rk,
                mut ra,
                mut kind,
                mut saw_const_modifier,
            } => {
                // Two-byte operators that must not confuse `<` / `>` tracking.
                if matches!((b, bytes.get(i + 1).copied()), (b'-', Some(b'>')) | (b'<', Some(b'=')) | (b'>', Some(b'='))) {
                    i += 2;
                    continue;
                }
                if b == b'=' && bytes.get(i + 1) == Some(&b'>') {
                    ra = 0;
                    skip = SkipState::AwaitingItem { rb, rp, rk, ra, kind, saw_const_modifier };
                    i += 2;
                    continue;
                }

                if b == b'(' {
                    rp += 1;
                    skip = SkipState::AwaitingItem { rb, rp, rk, ra, kind, saw_const_modifier };
                    i += 1;
                } else if b == b')' {
                    if rp > 0 {
                        rp -= 1;
                        if rp == 0 { ra = 0; }
                        skip = SkipState::AwaitingItem { rb, rp, rk, ra, kind, saw_const_modifier };
                        i += 1;
                    } else if rb == 0 && rk == 0 {
                        // Enclosing `)` terminates a trailing `#[cfg(test)]` param/tuple elem;
                        // leave `)` unconsumed for `SkipState::None`.
                        skip = SkipState::None;
                        saw_mod = false;
                        mod_ident.clear();
                        pending_path_attr = None;
                    } else {
                        i += 1;
                    }
                } else if b == b'[' {
                    rk += 1;
                    skip = SkipState::AwaitingItem { rb, rp, rk, ra, kind, saw_const_modifier };
                    i += 1;
                } else if b == b']' {
                    if rk > 0 {
                        rk -= 1;
                        skip = SkipState::AwaitingItem { rb, rp, rk, ra, kind, saw_const_modifier };
                        i += 1;
                    } else if rb == 0 && rp == 0 {
                        skip = SkipState::None;
                        saw_mod = false;
                        mod_ident.clear();
                        pending_path_attr = None;
                    } else {
                        i += 1;
                    }
                } else if b == b'<' && rb == 0 && rp == 0 && rk == 0 {
                    let prev_ok = i > 0 && matches!(bytes[i - 1], b'0'..=b'9' | b'A'..=b'Z' | b'a'..=b'z' | b'_' | b':');
                    let next_not_shift = bytes.get(i + 1) != Some(&b'<');
                    if prev_ok && next_not_shift {
                        ra += 1;
                        skip = SkipState::AwaitingItem { rb, rp, rk, ra, kind, saw_const_modifier };
                    }
                    i += 1;
                } else if b == b'>' && rb == 0 && rp == 0 && rk == 0 && ra > 0 {
                    ra -= 1;
                    skip = SkipState::AwaitingItem { rb, rp, rk, ra, kind, saw_const_modifier };
                    i += 1;
                } else if b == b',' && rb == 0 && rp == 0 && rk == 0 && ra == 0 && kind == DeclKind::NonDecl {
                    // Comma ends a `#[cfg(test)]` field, enum variant, parameter, match arm, or element.
                    skip = SkipState::None;
                    saw_mod = false;
                    mod_ident.clear();
                    pending_path_attr = None;
                    i += 1;
                } else if b == b';' && rb == 0 && rp == 0 && rk == 0 {
                    // Semicolon at zero nested depth ends the item (never triggered inside `[T; N]`).
                    if saw_mod && !mod_ident.is_empty() {
                        scan.test_mods.push(ModDecl {
                            name: mod_ident.clone(),
                            path_attr: pending_path_attr.take(),
                            inline_stack: current_inline_stack(&inline_mods),
                        });
                    }
                    skip = SkipState::None;
                    saw_mod = false;
                    mod_ident.clear();
                    pending_path_attr = None;
                    i += 1;
                } else if b == b'{' {
                    brace_depth += 1;
                    if rb == 0 && rp == 0 && rk == 0 {
                        if kind == DeclKind::DeclSemiOnly {
                            // `#[cfg(test)] use foo::{...};` or `const X: S = S { ... };`
                            // must continue skipping until the terminating `;`.
                            rb = 1;
                            skip = SkipState::AwaitingItem { rb, rp, rk, ra, kind, saw_const_modifier };
                        } else {
                            if saw_mod && !mod_ident.is_empty() {
                                inline_mods.push((brace_depth, mod_ident.clone(), pending_path_attr.take()));
                            }
                            skip = SkipState::InItemBraces {
                                target_brace_depth: brace_depth - 1,
                            };
                            saw_mod = false;
                            mod_ident.clear();
                            pending_path_attr = None;
                        }
                    } else {
                        rb += 1;
                        skip = SkipState::AwaitingItem { rb, rp, rk, ra, kind, saw_const_modifier };
                    }
                    i += 1;
                } else if b == b'}' {
                    if rb > 0 {
                        brace_depth = brace_depth.saturating_sub(1);
                        pop_closed_scopes(&mut inline_mods, &mut block_snapshots, brace_depth);
                        rb -= 1;
                        skip = SkipState::AwaitingItem { rb, rp, rk, ra, kind, saw_const_modifier };
                        i += 1;
                    } else if rp == 0 && rk == 0 {
                        // Enclosing `}` terminates a trailing `#[cfg(test)]` field/variant;
                        // leave `}` unconsumed so `SkipState::None` closes the container.
                        skip = SkipState::None;
                        saw_mod = false;
                        mod_ident.clear();
                        pending_path_attr = None;
                    } else {
                        brace_depth = brace_depth.saturating_sub(1);
                        pop_closed_scopes(&mut inline_mods, &mut block_snapshots, brace_depth);
                        i += 1;
                    }
                } else if is_ident_start(bytes, i) {
                    let (w, next_i) = read_ident(src, bytes, i);
                    if w == "include" && next_i < len && bytes[next_i] == b'!'
                        && let Some((inc, after_inc)) = parse_include_macro(src, bytes, next_i + 1)
                    {
                        scan.test_includes.push(inc);
                        i = after_inc;
                        continue;
                    }
                    if rb == 0 && rp == 0 && rk == 0 {
                        if kind == DeclKind::Unknown {
                            if matches!(w, "pub" | "unsafe" | "async" | "default" | "extern") {
                                // Visibility / qualifier modifier before declaration or field.
                            } else if w == "const" {
                                saw_const_modifier = true;
                            } else if matches!(w, "fn" | "struct" | "enum" | "union" | "trait" | "impl" | "mod" | "macro_rules") {
                                kind = DeclKind::DeclBraceOrSemi;
                                if w == "mod" {
                                    saw_mod = true;
                                    mod_ident.clear();
                                }
                            } else if matches!(w, "use" | "type" | "static") || saw_const_modifier {
                                kind = DeclKind::DeclSemiOnly;
                            } else {
                                kind = DeclKind::NonDecl;
                            }
                            skip = SkipState::AwaitingItem { rb, rp, rk, ra, kind, saw_const_modifier };
                        } else if saw_mod && mod_ident.is_empty() {
                            mod_ident = w.to_string();
                        }
                    }
                    i = next_i;
                } else {
                    i += 1;
                }
            }
            SkipState::InItemBraces { target_brace_depth } => {
                if b == b'{' {
                    brace_depth += 1;
                    if saw_mod && !mod_ident.is_empty() {
                        inline_mods.push((brace_depth, mod_ident.clone(), pending_path_attr.take()));
                    }
                    saw_mod = false;
                    mod_ident.clear();
                    pending_path_attr = None;
                    i += 1;
                } else if b == b'}' {
                    brace_depth = brace_depth.saturating_sub(1);
                    pop_closed_scopes(&mut inline_mods, &mut block_snapshots, brace_depth);
                    saw_mod = false;
                    mod_ident.clear();
                    pending_path_attr = None;
                    if brace_depth == target_brace_depth {
                        skip = SkipState::AfterBraceTrailer;
                    }
                    i += 1;
                } else if b == b';' {
                    if saw_mod && !mod_ident.is_empty() {
                        scan.test_mods.push(ModDecl {
                            name: mod_ident.clone(),
                            path_attr: pending_path_attr.take(),
                            inline_stack: current_inline_stack(&inline_mods),
                        });
                    }
                    saw_mod = false;
                    mod_ident.clear();
                    pending_path_attr = None;
                    i += 1;
                } else if is_ident_start(bytes, i) {
                    let (w, next_i) = read_ident(src, bytes, i);
                    if w == "include" && next_i < len && bytes[next_i] == b'!'
                        && let Some((inc, after_inc)) = parse_include_macro(src, bytes, next_i + 1)
                    {
                        scan.test_includes.push(inc);
                        i = after_inc;
                        continue;
                    }
                    if w == "mod" {
                        saw_mod = true;
                        mod_ident.clear();
                    } else if saw_mod && mod_ident.is_empty() {
                        mod_ident = w.to_string();
                    } else if saw_mod {
                        saw_mod = false;
                        mod_ident.clear();
                    }
                    i = next_i;
                } else {
                    i += 1;
                }
            }
            SkipState::InInnerCfgBlock(target_brace_depth) => {
                if b == b'{' {
                    brace_depth += 1;
                    if saw_mod && !mod_ident.is_empty() {
                        inline_mods.push((brace_depth, mod_ident.clone(), pending_path_attr.take()));
                    }
                    saw_mod = false;
                    mod_ident.clear();
                    pending_path_attr = None;
                    i += 1;
                } else if b == b'}' {
                    brace_depth = brace_depth.saturating_sub(1);
                    pop_closed_scopes(&mut inline_mods, &mut block_snapshots, brace_depth);
                    saw_mod = false;
                    mod_ident.clear();
                    pending_path_attr = None;
                    if brace_depth == target_brace_depth {
                        skip = SkipState::None;
                    }
                    i += 1;
                } else if b == b';' {
                    if saw_mod && !mod_ident.is_empty() {
                        scan.test_mods.push(ModDecl {
                            name: mod_ident.clone(),
                            path_attr: pending_path_attr.take(),
                            inline_stack: current_inline_stack(&inline_mods),
                        });
                    }
                    saw_mod = false;
                    mod_ident.clear();
                    pending_path_attr = None;
                    i += 1;
                } else if is_ident_start(bytes, i) {
                    let (w, next_i) = read_ident(src, bytes, i);
                    if w == "include" && next_i < len && bytes[next_i] == b'!'
                        && let Some((inc, after_inc)) = parse_include_macro(src, bytes, next_i + 1)
                    {
                        scan.test_includes.push(inc);
                        i = after_inc;
                        continue;
                    }
                    if w == "mod" {
                        saw_mod = true;
                        mod_ident.clear();
                    } else if saw_mod && mod_ident.is_empty() {
                        mod_ident = w.to_string();
                    } else if saw_mod {
                        saw_mod = false;
                        mod_ident.clear();
                    }
                    i = next_i;
                } else {
                    i += 1;
                }
            }
            SkipState::WholeFile => {
                if b == b'{' {
                    brace_depth += 1;
                    if saw_mod && !mod_ident.is_empty() {
                        inline_mods.push((brace_depth, mod_ident.clone(), pending_path_attr.take()));
                    }
                    saw_mod = false;
                    mod_ident.clear();
                    pending_path_attr = None;
                    i += 1;
                } else if b == b'}' {
                    brace_depth = brace_depth.saturating_sub(1);
                    pop_closed_scopes(&mut inline_mods, &mut block_snapshots, brace_depth);
                    saw_mod = false;
                    mod_ident.clear();
                    pending_path_attr = None;
                    i += 1;
                } else if b == b';' {
                    if saw_mod && !mod_ident.is_empty() {
                        scan.test_mods.push(ModDecl {
                            name: mod_ident.clone(),
                            path_attr: pending_path_attr.take(),
                            inline_stack: current_inline_stack(&inline_mods),
                        });
                    }
                    saw_mod = false;
                    mod_ident.clear();
                    pending_path_attr = None;
                    i += 1;
                } else if is_ident_start(bytes, i) {
                    let (w, next_i) = read_ident(src, bytes, i);
                    if w == "include" && next_i < len && bytes[next_i] == b'!'
                        && let Some((inc, after_inc)) = parse_include_macro(src, bytes, next_i + 1)
                    {
                        scan.test_includes.push(inc);
                        i = after_inc;
                        continue;
                    }
                    if w == "mod" {
                        saw_mod = true;
                        mod_ident.clear();
                    } else if saw_mod && mod_ident.is_empty() {
                        mod_ident = w.to_string();
                    } else if saw_mod {
                        saw_mod = false;
                        mod_ident.clear();
                    }
                    i = next_i;
                } else {
                    i += 1;
                }
            }
            SkipState::AfterBraceTrailer => unreachable!("handled above"),
            SkipState::None => {
                mark_block_not_fresh(&mut block_snapshots, brace_depth);
                line_code = true;
                if b == b'{' {
                    brace_depth += 1;
                    let is_mod_open = saw_mod && !mod_ident.is_empty();
                    if is_mod_open {
                        inline_mods.push((brace_depth, mod_ident.clone(), pending_path_attr.take()));
                        block_snapshots.push((brace_depth, mod_header_loc_before, true));
                    } else {
                        block_snapshots.push((brace_depth, scan.loc, false));
                        pending_path_attr = None;
                    }
                    saw_mod = false;
                    mod_ident.clear();
                    i += 1;
                } else if b == b'}' {
                    brace_depth = brace_depth.saturating_sub(1);
                    pop_closed_scopes(&mut inline_mods, &mut block_snapshots, brace_depth);
                    saw_mod = false;
                    mod_ident.clear();
                    pending_path_attr = None;
                    i += 1;
                } else if b == b';' {
                    if saw_mod && !mod_ident.is_empty() {
                        scan.non_test_mods.push(ModDecl {
                            name: mod_ident.clone(),
                            path_attr: pending_path_attr.take(),
                            inline_stack: current_inline_stack(&inline_mods),
                        });
                    } else {
                        pending_path_attr = None;
                    }
                    saw_mod = false;
                    mod_ident.clear();
                    i += 1;
                } else if is_ident_start(bytes, i) {
                    let (w, next_i) = read_ident(src, bytes, i);
                    if w == "include" && next_i < len && bytes[next_i] == b'!'
                        && let Some((inc, after_inc)) = parse_include_macro(src, bytes, next_i + 1)
                    {
                        scan.non_test_includes.push(inc);
                        count_literal_lines(&bytes[i..after_inc], &mut line_code, &mut scan.loc);
                        i = after_inc;
                        continue;
                    }
                    if w == "mod" {
                        saw_mod = true;
                        mod_ident.clear();
                        mod_header_loc_before = scan.loc;
                    } else if saw_mod && mod_ident.is_empty() {
                        mod_ident = w.to_string();
                    } else if !matches!(w, "pub" | "unsafe" | "crate" | "super" | "self" | "in") {
                        saw_mod = false;
                        mod_ident.clear();
                        pending_path_attr = None;
                    }
                    i = next_i;
                } else {
                    i += 1;
                }
            }
        }
    }
    if line_code {
        scan.loc += 1;
    }
    scan
}

fn mark_block_not_fresh(snapshots: &mut [(usize, u64, bool)], brace_depth: usize) {
    if let Some(last) = snapshots.last_mut()
        && last.0 == brace_depth
    {
        last.2 = false;
    }
}

fn pop_closed_scopes(
    inline_mods: &mut Vec<(usize, String, Option<String>)>,
    block_snapshots: &mut Vec<(usize, u64, bool)>,
    brace_depth: usize,
) {
    while inline_mods.last().is_some_and(|(d, _, _)| *d > brace_depth) {
        inline_mods.pop();
    }
    while block_snapshots.last().is_some_and(|(d, _, _)| *d > brace_depth) {
        block_snapshots.pop();
    }
}

fn is_ident_start(bytes: &[u8], i: usize) -> bool {
    let b = bytes[i];
    b.is_ascii_alphabetic() || b == b'_'
}

fn read_ident<'a>(src: &'a str, bytes: &[u8], start: usize) -> (&'a str, usize) {
    let mut i = start;
    // Handle raw identifier `r#ident`.
    if bytes[i] == b'r'
        && bytes.get(i + 1) == Some(&b'#')
        && bytes.get(i + 2).is_some_and(|b| b.is_ascii_alphabetic() || *b == b'_')
    {
        i += 2;
        let id_start = i;
        while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
            i += 1;
        }
        return (&src[id_start..i], i);
    }
    while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
        i += 1;
    }
    (&src[start..i], i)
}

fn skip_quoted_string(bytes: &[u8], pos: usize) -> usize {
    let mut i = pos + if bytes[pos] == b'"' { 1 } else { 2 };
    while i < bytes.len() {
        if bytes[i] == b'\\' {
            i = (i + 2).min(bytes.len());
        } else if bytes[i] == b'"' {
            return i + 1;
        } else {
            i += 1;
        }
    }
    bytes.len()
}

fn count_literal_lines(slice: &[u8], line_code: &mut bool, loc: &mut u64) {
    // Only mark non-whitespace lines inside multiline strings / raw strings / attributes as LOC
    // so blank interior lines in `r#"\n\n\n"#` are NOT counted (REVIEW-falsepass-4 3.1).
    for &b in slice {
        if b == b'\n' {
            if *line_code {
                *loc += 1;
            }
            *line_code = false;
        } else if !matches!(b, b'\r' | b' ' | b'\t') {
            *line_code = true;
        }
    }
}

fn try_skip_raw_string(bytes: &[u8], pos: usize) -> Option<usize> {
    let mut j = pos + usize::from(matches!(bytes[pos], b'b' | b'c'));
    if bytes.get(j) != Some(&b'r') { return None; }
    j += 1;
    let hashes = bytes[j..].iter().take_while(|&&c| c == b'#').count();
    j += hashes;
    if bytes.get(j) != Some(&b'"') { return None; }
    j += 1;
    while j < bytes.len() {
        if bytes[j] == b'"' && bytes[j + 1..].len() >= hashes && bytes[j + 1..j + 1 + hashes].iter().all(|&c| c == b'#') {
            return Some(j + 1 + hashes);
        }
        j += 1;
    }
    Some(bytes.len())
}

fn try_skip_char_literal(bytes: &[u8], pos: usize) -> Option<usize> {
    let j = pos + usize::from(bytes[pos] == b'b' && bytes.get(pos + 1) == Some(&b'\''));
    if bytes.get(j) != Some(&b'\'') || j + 1 >= bytes.len() { return None; }
    if bytes[j + 1] == b'\\' {
        let mut k = (j + 3).min(bytes.len());
        while k < bytes.len() && bytes[k] != b'\'' && bytes[k] != b'\n' && (k - j) <= 12 { k += 1; }
        return (bytes.get(k) == Some(&b'\'')).then_some(k + 1);
    }
    let tail = std::str::from_utf8(&bytes[j + 1..]).ok()?;
    let ch = tail.chars().next()?;
    if matches!(ch, '\'' | '\n' | '\r') { return None; }
    let end = j + 1 + ch.len_utf8();
    (bytes.get(end) == Some(&b'\'')).then_some(end + 1)
}

fn scan_balanced_brackets(bytes: &[u8], open: usize) -> usize {
    let (mut i, mut depth) = (open + 1, 1usize);
    while i < bytes.len() && depth > 0 {
        // Line comment inside multiline attribute
        if bytes[i] == b'/' && bytes.get(i + 1) == Some(&b'/') {
            i += 2;
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        // Nested block comment inside attribute
        if bytes[i] == b'/' && bytes.get(i + 1) == Some(&b'*') {
            i += 2;
            let mut cd = 1usize;
            while i < bytes.len() && cd > 0 {
                if bytes[i] == b'/' && bytes.get(i + 1) == Some(&b'*') {
                    cd += 1;
                    i += 2;
                } else if bytes[i] == b'*' && bytes.get(i + 1) == Some(&b'/') {
                    cd -= 1;
                    i += 2;
                } else {
                    i += 1;
                }
            }
            continue;
        }
        // Raw string inside attribute, e.g. `#[doc = r#"]"#]`
        if let Some(end) = try_skip_raw_string(bytes, i) {
            i = end;
            continue;
        }
        // Normal / byte / C string inside attribute
        if bytes[i] == b'"' || (matches!(bytes[i], b'b' | b'c') && bytes.get(i + 1) == Some(&b'"')) {
            i = skip_quoted_string(bytes, i);
            continue;
        }
        // Char literal inside attribute, e.g. `#[doc = ']']`
        if let Some(end) = try_skip_char_literal(bytes, i) {
            i = end;
            continue;
        }
        match bytes[i] {
            b'[' => { depth += 1; i += 1; }
            b']' => { depth -= 1; i += 1; }
            _ => i += 1,
        }
    }
    i
}

fn extract_path_attr(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    let rest = trimmed.strip_prefix("path")?;
    if rest.chars().next().is_some_and(|c| c.is_ascii_alphanumeric() || c == '_') {
        return None;
    }
    let val = rest.trim_start().strip_prefix('=')?.trim();
    parse_rust_string_literal(val)
}

fn parse_rust_string_literal(s: &str) -> Option<String> {
    let t = s.trim();
    if let Some(inner) = t.strip_prefix('"').and_then(|x| x.strip_suffix('"')) {
        let mut out = String::with_capacity(inner.len());
        let mut chars = inner.chars();
        while let Some(c) = chars.next() {
            if c == '\\' {
                match chars.next()? {
                    '\\' => out.push('\\'),
                    '"' => out.push('"'),
                    'n' => out.push('\n'),
                    'r' => out.push('\r'),
                    't' => out.push('\t'),
                    other => out.push(other),
                }
            } else {
                out.push(c);
            }
        }
        return Some(out);
    }
    let rest = t.strip_prefix('r')?;
    let hashes = rest.bytes().take_while(|&b| b == b'#').count();
    let body = &rest[hashes..];
    let inner = body.strip_prefix('"')?;
    let end_marker = format!("\"{}", "#".repeat(hashes));
    inner.strip_suffix(&end_marker).map(ToOwned::to_owned)
}

fn parse_include_macro(src: &str, bytes: &[u8], after_bang: usize) -> Option<(IncludeDecl, usize)> {
    let mut i = after_bang;
    while i < bytes.len() && bytes[i].is_ascii_whitespace() {
        i += 1;
    }
    let (open, close) = match bytes.get(i).copied()? {
        b'(' => (b'(', b')'),
        b'[' => (b'[', b']'),
        b'{' => (b'{', b'}'),
        _ => return None,
    };
    let start_inner = i + 1;
    let mut depth = 1usize;
    i += 1;
    while i < bytes.len() && depth > 0 {
        if let Some(end) = try_skip_raw_string(bytes, i) {
            i = end;
            continue;
        }
        if bytes[i] == b'"' || (matches!(bytes[i], b'b' | b'c') && bytes.get(i + 1) == Some(&b'"')) {
            i = skip_quoted_string(bytes, i);
            continue;
        }
        if bytes[i] == open {
            depth += 1;
        } else if bytes[i] == close {
            depth -= 1;
        }
        i += 1;
    }
    if depth != 0 {
        return None;
    }
    let inner = src[start_inner..i - 1].trim();
    if let Some(p) = parse_rust_string_literal(inner) {
        return Some((IncludeDecl { path: p, from_manifest_dir: false }, i));
    }
    // Support `include!(concat!(env!("CARGO_MANIFEST_DIR"), "/rel/path.rs"))`.
    if inner.contains("CARGO_MANIFEST_DIR")
        && let Some((_, tail)) = inner.split_once("CARGO_MANIFEST_DIR")
        && let Some(q1) = tail.find('"')
        && let Some((_, after_comma)) = tail[q1 + 1..].split_once(',')
    {
        let cand = after_comma.trim().trim_end_matches(')').trim();
        if let Some(p) = parse_rust_string_literal(cand) {
            return Some((IncludeDecl { path: p, from_manifest_dir: true }, i));
        }
    }
    None
}

fn is_test_cfg_attr(raw: &str) -> bool {
    let c: String = raw.chars().filter(|ch| !ch.is_whitespace()).collect();
    if c == "test" || c.ends_with("::test") { return true; }
    c.strip_prefix("cfg(").and_then(|s| s.strip_suffix(')')).is_some_and(cfg_requires_test)
}

fn cfg_requires_test(expr: &str) -> bool {
    if expr == "test" { return true; }
    if expr.starts_with("not(") { return false; }
    let Some(inner) = expr.strip_prefix("all(").and_then(|s| s.strip_suffix(')')) else { return false };
    let (mut depth, mut start) = (0usize, 0usize);
    for (idx, ch) in inner.char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                if cfg_requires_test(&inner[start..idx]) { return true; }
                start = idx + 1;
            }
            _ => {}
        }
    }
    cfg_requires_test(&inner[start..])
}

fn clean_path(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for comp in path.components() {
        match comp {
            Component::CurDir => {}
            Component::ParentDir => {
                if matches!(out.components().next_back(), Some(Component::Normal(_))) {
                    out.pop();
                } else {
                    out.push(comp);
                }
            }
            other => out.push(other),
        }
    }
    out
}

fn discover_cargo_target_roots(crate_dir: &Path) -> Result<BTreeSet<PathBuf>, String> {
    let mut roots = BTreeSet::new();
    let cargo_toml = crate_dir.join("Cargo.toml");
    let mut custom_lib = false;
    let mut autobins = true;
    let mut build_disabled = false;
    let mut custom_build = false;
    let mut pkg_name = String::new();

    if cargo_toml.is_file() {
        let text = fs::read_to_string(&cargo_toml)
            .map_err(|e| format!("failed to read {}: {e}", cargo_toml.display()))?;
        let doc = toml_lite::parse(&text)
            .map_err(|e| format!("failed to parse {}: {e}", cargo_toml.display()))?;
        let root = &doc.root;

        if let Some(pkg) = root.get("package").and_then(TomlValue::as_table) {
            if let Some(name) = pkg.get("name").and_then(TomlValue::as_str) {
                pkg_name = name.to_string();
            }
            if let Some(ab) = pkg.get("autobins").and_then(TomlValue::as_bool) {
                autobins = ab;
            }
            if let Some(bval) = pkg.get("build") {
                if let Some(false) = bval.as_bool() {
                    build_disabled = true;
                } else if let Some(bp) = bval.as_str() {
                    custom_build = true;
                    roots.insert(clean_path(&crate_dir.join(bp)));
                }
            }
        }
        if let Some(lib_tbl) = root.get("lib").and_then(TomlValue::as_table)
            && let Some(lp) = lib_tbl.get("path").and_then(TomlValue::as_str)
        {
            custom_lib = true;
            roots.insert(clean_path(&crate_dir.join(lp)));
        }
        if let Some(bins) = root.get("bin").and_then(TomlValue::as_array) {
            for item in bins {
                let Some(bt) = item.as_table() else { continue };
                if let Some(bp) = bt.get("path").and_then(TomlValue::as_str) {
                    roots.insert(clean_path(&crate_dir.join(bp)));
                } else if let Some(bname) = bt.get("name").and_then(TomlValue::as_str) {
                    let c1 = clean_path(&crate_dir.join("src/bin").join(format!("{bname}.rs")));
                    let c2 = clean_path(&crate_dir.join("src/bin").join(bname).join("main.rs"));
                    let c3 = clean_path(&crate_dir.join("src/main.rs"));
                    if c1.is_file() { roots.insert(c1); }
                    else if c2.is_file() { roots.insert(c2); }
                    else if bname == pkg_name && c3.is_file() { roots.insert(c3); }
                }
            }
        }
    }

    if !custom_lib {
        let def_lib = clean_path(&crate_dir.join("src/lib.rs"));
        if def_lib.is_file() {
            roots.insert(def_lib);
        }
    }
    if autobins {
        let def_main = clean_path(&crate_dir.join("src/main.rs"));
        if def_main.is_file() {
            roots.insert(def_main);
        }
        let bin_dir = crate_dir.join("src/bin");
        if bin_dir.is_dir() {
            let mut entries: Vec<PathBuf> = fs::read_dir(&bin_dir)
                .map_err(|e| format!("failed to read {}: {e}", bin_dir.display()))?
                .filter_map(Result::ok)
                .map(|e| e.path())
                .collect();
            entries.sort();
            for p in entries {
                if p.is_file() && p.extension().and_then(|e| e.to_str()) == Some("rs") {
                    roots.insert(clean_path(&p));
                } else if p.is_dir() && p.join("main.rs").is_file() {
                    roots.insert(clean_path(&p.join("main.rs")));
                }
            }
        }
    }
    if !build_disabled && !custom_build {
        let def_build = clean_path(&crate_dir.join("build.rs"));
        if def_build.is_file() {
            roots.insert(def_build);
        }
    }
    Ok(roots)
}

fn resolve_mod_decl(owner_file: &Path, is_root: bool, decl: &ModDecl) -> (Vec<PathBuf>, Vec<PathBuf>) {
    let parent = owner_file.parent().unwrap_or_else(|| Path::new("."));
    let fname = owner_file.file_name().and_then(|s| s.to_str()).unwrap_or("");
    let is_root_or_mod_rs = is_root || matches!(fname, "lib.rs" | "main.rs" | "mod.rs");
    let mut dir = if is_root_or_mod_rs {
        parent.to_path_buf()
    } else {
        parent.join(owner_file.file_stem().and_then(|s| s.to_str()).unwrap_or(""))
    };
    for (idx, (inline_name, opt_path)) in decl.inline_stack.iter().enumerate() {
        if let Some(p) = opt_path {
            let base = if idx == 0 { parent } else { dir.as_path() };
            dir = clean_path(&base.join(p));
        } else {
            dir = clean_path(&dir.join(inline_name));
        }
    }
    if let Some(explicit_path) = &decl.path_attr {
        let primary_base = if decl.inline_stack.is_empty() { parent } else { dir.as_path() };
        let c1 = clean_path(&primary_base.join(explicit_path));
        let c2 = clean_path(&dir.join(explicit_path));
        let mut files = vec![c1.clone()];
        if c2 != c1 {
            files.push(c2);
        }
        return (files, Vec::new());
    }
    let f1 = clean_path(&dir.join(format!("{}.rs", decl.name)));
    let f2 = clean_path(&dir.join(&decl.name).join("mod.rs"));
    let sub = clean_path(&dir.join(&decl.name));
    (vec![f1, f2], vec![sub])
}

fn resolve_include_decl(owner_file: &Path, crate_dir: &Path, inc: &IncludeDecl) -> PathBuf {
    if inc.from_manifest_dir {
        clean_path(&crate_dir.join(inc.path.trim_start_matches('/')))
    } else {
        clean_path(&owner_file.parent().unwrap_or(crate_dir).join(&inc.path))
    }
}

pub fn count_crate_non_test_loc(crate_dir: &Path) -> Result<(u64, Vec<PathBuf>), String> {
    let target_roots = discover_cargo_target_roots(crate_dir)?;
    let mut visited: BTreeSet<PathBuf> = BTreeSet::new();
    let mut scans: BTreeMap<PathBuf, RustSourceScan> = BTreeMap::new();
    let mut excl_files: BTreeSet<PathBuf> = BTreeSet::new();
    let mut excl_dirs: BTreeSet<PathBuf> = BTreeSet::new();
    let mut queue: VecDeque<PathBuf> = target_roots.iter().cloned().collect();

    let drain_queue = |queue: &mut VecDeque<PathBuf>,
                       visited: &mut BTreeSet<PathBuf>,
                       scans: &mut BTreeMap<PathBuf, RustSourceScan>,
                       excl_files: &mut BTreeSet<PathBuf>,
                       excl_dirs: &mut BTreeSet<PathBuf>|
     -> Result<(), String> {
        while let Some(p) = queue.pop_front() {
            let p = clean_path(&p);
            if !visited.insert(p.clone()) {
                continue;
            }
            let text = fs::read_to_string(&p)
                .map_err(|e| format!("failed to read {}: {e}", p.display()))?;
            let is_root = target_roots.contains(&p);
            let scan = analyze_rust_source(&text);

            for tm in &scan.test_mods {
                let (cands, dirs) = resolve_mod_decl(&p, is_root, tm);
                for cf in cands {
                    excl_files.insert(cf);
                }
                for cd in dirs {
                    excl_dirs.insert(cd);
                }
            }
            for ti in &scan.test_includes {
                excl_files.insert(resolve_include_decl(&p, crate_dir, ti));
            }
            if !scan.whole_file_cfg_test {
                for nm in &scan.non_test_mods {
                    let (cands, _) = resolve_mod_decl(&p, is_root, nm);
                    for cf in cands {
                        if cf.is_file() && !visited.contains(&cf) {
                            queue.push_back(cf);
                            break;
                        }
                    }
                }
                for ni in &scan.non_test_includes {
                    let resolved = resolve_include_decl(&p, crate_dir, ni);
                    if resolved.is_file() && !visited.contains(&resolved) {
                        queue.push_back(resolved);
                    }
                }
            }
            scans.insert(p, scan);
        }
        Ok(())
    };

    // Phase 1: Walk real Cargo targets ([lib], [[bin]], build) and their reachable `mod`/`#[path]`/`include!` graph.
    drain_queue(&mut queue, &mut visited, &mut scans, &mut excl_files, &mut excl_dirs)?;

    // Phase 2: Also inspect any remaining `.rs` files under `src/` (not excluded by a parent's
    // `#[cfg(test)] mod`), resolving their own submodules with rustc rules.
    let src_dir = crate_dir.join("src");
    if src_dir.is_dir() {
        let mut src_files = Vec::new();
        collect_rs_files_sorted(&src_dir, &mut src_files)?;
        for sf in src_files {
            let clean = clean_path(&sf);
            if !visited.contains(&clean)
                && !excl_files.contains(&clean)
                && !excl_dirs.iter().any(|d| clean.starts_with(d))
            {
                queue.push_back(clean);
            }
        }
        drain_queue(&mut queue, &mut visited, &mut scans, &mut excl_files, &mut excl_dirs)?;
    }

    let (mut total, mut counted) = (0u64, Vec::new());
    for (p, scan) in scans {
        if scan.whole_file_cfg_test {
            continue;
        }
        if excl_files.contains(&p) || excl_dirs.iter().any(|d| p.starts_with(d)) {
            continue;
        }
        total += scan.loc;
        counted.push(p);
    }
    Ok((total, counted))
}

fn collect_rs_files_sorted(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    let mut paths: Vec<PathBuf> = fs::read_dir(dir)
        .map_err(|e| format!("failed to read {}: {e}", dir.display()))?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .collect();
    paths.sort();
    for p in paths {
        if p.is_dir() { collect_rs_files_sorted(&p, out)?; }
        else if p.extension().and_then(|e| e.to_str()) == Some("rs") { out.push(p); }
    }
    Ok(())
}

// ============================================================================
// Variance classes (§42.4) and Budget Threshold Evaluation (PR2)
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum VarianceClass {
    Fulfilled = 1,
    ChangedEstimate = 2,
    DeferredIntegration = 3,
    RemovedScope = 4,
    Unexplained = 5,
}

impl VarianceClass {
    pub fn parse_code(code: i64) -> Option<Self> {
        match code {
            1 => Some(Self::Fulfilled), 2 => Some(Self::ChangedEstimate),
            3 => Some(Self::DeferredIntegration), 4 => Some(Self::RemovedScope),
            5 => Some(Self::Unexplained), _ => None,
        }
    }
    pub fn parse_label(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "1" | "fulfilled" => Some(Self::Fulfilled),
            "2" | "changed_estimate" | "changed-estimate" => Some(Self::ChangedEstimate),
            "3" | "deferred_integration" | "deferred-integration" => Some(Self::DeferredIntegration),
            "4" | "removed_scope" | "removed-scope" | "genuinely_removed_scope" => Some(Self::RemovedScope),
            "5" | "unexplained" => Some(Self::Unexplained),
            _ => None,
        }
    }
    pub fn code(self) -> u8 { self as u8 }
    pub fn label(self) -> &'static str {
        match self {
            Self::Fulfilled => "fulfilled",
            Self::ChangedEstimate => "changed_estimate",
            Self::DeferredIntegration => "deferred_integration",
            Self::RemovedScope => "removed_scope",
            Self::Unexplained => "unexplained",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VarianceRecord {
    pub crate_name: String,
    pub class: VarianceClass,
    pub evidence: String,
    pub deferred_slice: Option<String>,
    pub scope_change_adr: Option<String>,
    pub open: bool,
}

impl VarianceRecord {
    pub fn unexplained(crate_name: &str) -> Self {
        Self {
            crate_name: crate_name.to_string(),
            class: VarianceClass::Unexplained,
            evidence: "unclassified under-budget variance; stays open until classified (§42.4)".into(),
            deferred_slice: None,
            scope_change_adr: None,
            open: true,
        }
    }
    pub fn to_json_value(&self) -> JsonValue {
        jobj([
            ("class", jnum(self.class.code())),
            ("deferred_slice", jopt(&self.deferred_slice)),
            ("evidence", jstr(&self.evidence)),
            ("label", jstr(self.class.label())),
            ("open", JsonValue::Bool(self.open)),
            ("scope_change_adr", jopt(&self.scope_change_adr)),
        ])
    }
}

pub fn load_variances_toml(path: &Path) -> Result<BTreeMap<String, VarianceRecord>, String> {
    parse_variances_toml(&fs::read_to_string(path).map_err(|e| format!("failed to read {}: {e}", path.display()))?)
}

pub fn parse_variances_toml(src: &str) -> Result<BTreeMap<String, VarianceRecord>, String> {
    let root = toml_lite::parse(src)?.root;
    let mut map = BTreeMap::new();
    for (idx, item) in root.get("variance").and_then(TomlValue::as_array).unwrap_or(&[]).iter().enumerate() {
        let t = item.as_table().ok_or_else(|| format!("variance[{idx}] must be a table"))?;
        let crate_name = t.get("crate").and_then(TomlValue::as_str).ok_or_else(|| format!("variance[{idx}] missing `crate`"))?.to_string();
        let class = match t.get("class") {
            Some(v) => match (v.as_int(), v.as_str()) {
                (Some(code), _) => VarianceClass::parse_code(code).ok_or_else(|| format!("variance[{idx}] invalid class"))?,
                (_, Some(label)) => VarianceClass::parse_label(label).ok_or_else(|| format!("variance[{idx}] invalid class"))?,
                _ => return Err(format!("variance[{idx}] invalid class type")),
            },
            None => return Err(format!("variance[{idx}] missing `class`")),
        };
        let opt_str = |k: &str| t.get(k).and_then(TomlValue::as_str).map(str::trim).filter(|s| !s.is_empty()).map(ToOwned::to_owned);
        map.insert(crate_name.clone(), VarianceRecord {
            crate_name,
            class,
            evidence: opt_str("evidence").unwrap_or_default(),
            deferred_slice: opt_str("deferred_slice"),
            scope_change_adr: opt_str("scope_change_adr"),
            open: class == VarianceClass::Unexplained,
        });
    }
    Ok(map)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThresholdVerdict { Pass, Warn, PassAmended, FailNoAdr, BlockCeiling }

impl ThresholdVerdict {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pass => "pass", Self::Warn => "warn", Self::PassAmended => "pass_amended",
            Self::FailNoAdr => "fail_no_adr", Self::BlockCeiling => "block_ceiling",
        }
    }
}

/// Exact integer threshold check (§42.4, §57.7 rule 4, PR2):
/// `>= 115%` (equality included) ALWAYS blocks, even with a `BUDGET-AMEND` ADR.
pub fn evaluate_threshold(measured_loc: u64, governing_loc: u64, has_valid_adr: bool) -> ThresholdVerdict {
    if governing_loc == 0 { return ThresholdVerdict::BlockCeiling; }
    let (lhs, gov) = (u128::from(measured_loc) * 100, u128::from(governing_loc));
    if lhs >= gov * 115 { ThresholdVerdict::BlockCeiling }
    else if lhs >= gov * 100 { if has_valid_adr { ThresholdVerdict::PassAmended } else { ThresholdVerdict::FailNoAdr } }
    else if lhs >= gov * 80 { ThresholdVerdict::Warn }
    else { ThresholdVerdict::Pass }
}

// ============================================================================
// Diagnostic & Report structures
// ============================================================================

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct ScopeDiagnostic {
    pub severity: String,
    pub profile: String,
    pub invocation: String,
    pub check: String,
    pub crate_name: String,
    pub clause: String,
    pub message: String,
}

impl ScopeDiagnostic {
    fn new(sev: &str, pid: &str, inv: &str, check: &str, krate: impl Into<String>, clause: &str, msg: impl Into<String>) -> Self {
        Self {
            severity: sev.into(), profile: pid.into(), invocation: inv.into(),
            check: check.into(), crate_name: krate.into(), clause: clause.into(), message: msg.into(),
        }
    }
    pub fn to_json_value(&self) -> JsonValue {
        jobj([
            ("check", jstr(&self.check)), ("clause", jstr(&self.clause)), ("crate", jstr(&self.crate_name)),
            ("invocation", jstr(&self.invocation)), ("message", jstr(&self.message)),
            ("profile", jstr(&self.profile)), ("severity", jstr(&self.severity)),
        ])
    }
    pub fn format_human(&self) -> String {
        format!("[{}] check={} profile={} invocation=\"{}\" crate={} clause=\"{}\": {}",
            self.severity, self.check, self.profile, self.invocation, self.crate_name, self.clause, self.message)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CrateScopeUsage {
    pub crate_name: String,
    pub layer: String,
    pub first_ship: String,
    pub earliest_consuming_bead: Option<String>,
    pub profile_id: String,
    pub non_test_loc: u64,
    pub governing_budget_loc: u64,
    pub kloc_target: f64,
    pub ratio_pct: f64,
    pub threshold: ThresholdVerdict,
    pub budget_amend_adr: Option<String>,
    pub variance: Option<VarianceRecord>,
}

impl CrateScopeUsage {
    pub fn to_json_value(&self) -> JsonValue {
        jobj([
            ("budget_amend_adr", jopt(&self.budget_amend_adr)),
            ("crate", jstr(&self.crate_name)),
            ("earliest_consuming_bead", jopt(&self.earliest_consuming_bead)),
            ("first_ship", jstr(&self.first_ship)),
            ("governing_budget_loc", jnum(self.governing_budget_loc)),
            ("kloc_target", jnum(format!("{:.3}", self.kloc_target))),
            ("layer", jstr(&self.layer)),
            ("milestone_consumer", jstr(self.earliest_consuming_bead.as_deref().unwrap_or(&self.first_ship))),
            ("non_test_loc", jnum(self.non_test_loc)),
            ("ratio_pct", jnum(format!("{:.2}", self.ratio_pct))),
            ("resolved_profile", jstr(&self.profile_id)),
            ("threshold", jstr(self.threshold.as_str())),
            ("variance", self.variance.as_ref().map_or(JsonValue::Null, VarianceRecord::to_json_value)),
        ])
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct CoveredDependency {
    pub name: String,
    pub version: String,
    pub source: String,
    pub reason: String,
    pub closure_kind: String,
}

impl CoveredDependency {
    pub fn to_json_value(&self) -> JsonValue {
        jobj([
            ("closure_kind", jstr(&self.closure_kind)), ("name", jstr(&self.name)),
            ("reason", jstr(&self.reason)), ("source", jstr(&self.source)), ("version", jstr(&self.version)),
        ])
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClosureInspectionReport {
    pub profile_id: String,
    pub milestone: String,
    pub certifies_rider_free: bool,
    pub rider_note: String,
    pub covered_dependencies: Vec<CoveredDependency>,
    pub lifts_inspected: usize,
    pub source_files_inspected: usize,
    pub frankensim_violations: usize,
}

impl ClosureInspectionReport {
    pub fn to_json_value(&self) -> JsonValue {
        jobj([
            ("certifies_rider_free", JsonValue::Bool(self.certifies_rider_free)),
            ("covered_dependencies", JsonValue::Array(self.covered_dependencies.iter().map(CoveredDependency::to_json_value).collect())),
            ("frankensim_violations", jnum(self.frankensim_violations)),
            ("lifts_inspected", jnum(self.lifts_inspected)),
            ("milestone", jstr(&self.milestone)),
            ("profile", jstr(&self.profile_id)),
            ("rider_note", jstr(&self.rider_note)),
            ("source_files_inspected", jnum(self.source_files_inspected)),
        ])
    }
}

#[derive(Debug, Clone)]
pub struct ProfileScopeReport {
    pub profile_id: String,
    pub milestone: String,
    pub invocation: String,
    pub verdict: String,
    pub crates: Vec<CrateScopeUsage>,
    pub closure_inspection: ClosureInspectionReport,
    pub diagnostics: Vec<ScopeDiagnostic>,
    pub gate_record: JsonValue,
}

impl ProfileScopeReport {
    pub fn to_json_value(&self) -> JsonValue {
        jobj([
            ("closure_inspection", self.closure_inspection.to_json_value()),
            ("crates", JsonValue::Array(self.crates.iter().map(CrateScopeUsage::to_json_value).collect())),
            ("diagnostics", JsonValue::Array(self.diagnostics.iter().map(ScopeDiagnostic::to_json_value).collect())),
            ("gate_record", self.gate_record.clone()),
            ("invocation", jstr(&self.invocation)),
            ("milestone", jstr(&self.milestone)),
            ("profile", jstr(&self.profile_id)),
            ("verdict", jstr(&self.verdict)),
        ])
    }
}

// ============================================================================
// §45.7 Closure Inspection & Copied-frankensim Scanner
// ============================================================================

fn is_frankensim_pkg(pkg: &MetaPackage) -> bool {
    let n = pkg.name.to_ascii_lowercase();
    FRANKENSIM_CRATE_NAMES.iter().any(|f| n == *f || n.starts_with(&format!("{f}-")))
        || pkg.source.as_deref().is_some_and(|s| s.to_ascii_lowercase().contains("frankensim"))
}

fn is_covered_d12_pkg(pkg: &MetaPackage, repo_root: &Path) -> Option<String> {
    let n = pkg.name.to_ascii_lowercase();
    if n == "asupersync" || n.starts_with("asupersync-") {
        return Some("D-12 covered substrate dependency (asupersync; carries sibling rider)".into());
    }
    if n == "fsqlite" || n.starts_with("fsqlite-") || n == "frankensqlite"
        || pkg.source.as_deref().is_some_and(|s| s.to_ascii_lowercase().contains("frankensqlite"))
    {
        return Some("D-12 covered substrate dependency (fsqlite; carries sibling rider)".into());
    }
    if is_frankensim_pkg(pkg) {
        return Some("D-12 covered sibling dependency (frankensim; prohibited in M0-M2)".into());
    }
    if let Some(lic) = &pkg.license && (lic.contains("OpenAI-Anthropic-Rider") || lic.contains("OpenAI/Anthropic")) {
        return Some(format!("D-12 covered licence identifier `{lic}`"));
    }
    if let Some(lf) = &pkg.license_file {
        let p = if !pkg.manifest_path.is_empty() {
            Path::new(&pkg.manifest_path).parent().map(|d| d.join(lf)).unwrap_or_else(|| repo_root.join(lf))
        } else { repo_root.join(lf) };
        if fs::read_to_string(&p).ok().is_some_and(|t| verify_rider_license_text(&t) != RiderCheckResult::NotRider) {
            return Some(format!("D-12 covered licence_file `{lf}` matches sibling rider text"));
        }
    }
    None
}

pub fn scan_text_for_copied_frankensim(text: &str, is_cargo_toml: bool) -> Vec<(usize, String)> {
    let mut hits = Vec::new();
    let mut block_depth = 0usize;
    for (idx, line) in text.lines().enumerate() {
        let (ln, trimmed) = (idx + 1, line.trim());
        let lower = trimmed.to_ascii_lowercase();
        if is_cargo_toml {
            if !trimmed.starts_with('#')
                && (lower.contains("frankensim") || FRANKENSIM_CRATE_NAMES.iter().any(|c| contains_ident_token(&lower, c)))
            {
                hits.push((ln, format!("Cargo.toml references frankensim (`{trimmed}`)")));
            }
            continue;
        }
        let starts_in_comment = block_depth > 0 || trimmed.starts_with("//") || trimmed.starts_with("/*");
        let is_doc_template_example = trimmed.starts_with("///")
            && trimmed.contains("`//! Provenance:")
            && trimmed.contains("<source>");
        if starts_in_comment && !is_doc_template_example {
            if lower.contains("provenance:")
                && (lower.contains("frankensim") || FRANKENSIM_CRATE_NAMES.iter().any(|c| lower.contains(c)))
            {
                hits.push((ln, format!("§41.7 provenance header cites frankensim (`{trimmed}`)")));
            } else if lower.contains("copied from frankensim")
                || lower.contains("lifted from frankensim")
                || lower.contains("origin: frankensim")
                || lower.contains("source: frankensim")
                || (lower.contains("copyright") && lower.contains("frankensim"))
                || lower.contains("frankensim/crates/")
            {
                hits.push((ln, format!("copied frankensim origin marker (`{trimmed}`)")));
            }
        } else if !starts_in_comment {
            for imp in FRANKENSIM_RUST_IMPORTS {
                if lower.starts_with(&format!("use {imp}")) || lower.contains(&format!(" use {imp}::"))
                    || lower.contains(&format!(" use {imp};")) || lower.starts_with(&format!("extern crate {imp}"))
                {
                    hits.push((ln, format!("Rust import references frankensim `{imp}` (`{trimmed}`)")));
                    break;
                }
            }
        }
        // Update nested /* ... */ block-comment depth (ignoring line comments, char & string literals).
        let bytes = trimmed.as_bytes();
        let mut i = 0usize;
        let mut in_str = false;
        while i < bytes.len() {
            if block_depth == 0 {
                if in_str {
                    if bytes[i] == b'\\' {
                        i += 2;
                        continue;
                    }
                    if bytes[i] == b'"' {
                        in_str = false;
                    }
                    i += 1;
                    continue;
                }
                if bytes[i] == b'\'' {
                    if i + 3 < bytes.len() && bytes[i + 1] == b'\\' && bytes[i + 3] == b'\'' {
                        i += 4;
                        continue;
                    }
                    if i + 2 < bytes.len() && bytes[i + 2] == b'\'' {
                        i += 3;
                        continue;
                    }
                }
                if bytes[i] == b'"' {
                    in_str = true;
                    i += 1;
                    continue;
                }
                if i + 1 < bytes.len() && bytes[i] == b'/' && bytes[i + 1] == b'/' {
                    break;
                }
            }
            if i + 1 < bytes.len() && bytes[i] == b'/' && bytes[i + 1] == b'*' {
                block_depth += 1;
                i += 2;
            } else if block_depth > 0 && i + 1 < bytes.len() && bytes[i] == b'*' && bytes[i + 1] == b'/' {
                block_depth -= 1;
                i += 2;
            } else {
                i += 1;
            }
        }
    }
    hits
}

fn contains_ident_token(haystack: &str, needle: &str) -> bool {
    let (bytes, mut start) = (haystack.as_bytes(), 0usize);
    let is_id = |b: u8| b.is_ascii_alphanumeric() || b == b'_' || b == b'-';
    while let Some(pos) = haystack[start..].find(needle) {
        let abs = start + pos;
        let end = abs + needle.len();
        if (abs == 0 || !is_id(bytes[abs - 1])) && (end == bytes.len() || !is_id(bytes[end])) {
            return true;
        }
        start = abs + 1;
    }
    false
}

fn load_lifts_rows(path: &Path) -> Result<Vec<(String, String, String)>, String> {
    let text = fs::read_to_string(path)
        .map_err(|e| format!("failed to read lifts registry {}: {e}", path.display()))?;
    let doc = toml_lite::parse(&text)
        .map_err(|e| format!("failed to parse lifts registry {}: {e}", path.display()))?;
    let root = doc.root;
    let Some(arr_val) = root.get("lift") else {
        return Ok(Vec::new());
    };
    let arr = arr_val
        .as_array()
        .ok_or_else(|| format!("lifts registry {}: `lift` must be an array of tables", path.display()))?;
    let mut rows = Vec::new();
    for (idx, item) in arr.iter().enumerate() {
        let t = item
            .as_table()
            .ok_or_else(|| format!("lifts registry {}: lift[{idx}] must be a table", path.display()))?;
        let s = t.get("source").and_then(TomlValue::as_str).unwrap_or("").to_string();
        let tgt = t.get("target").and_then(TomlValue::as_str).unwrap_or("").to_string();
        let lic = t.get("licence").and_then(TomlValue::as_str).unwrap_or("").to_string();
        if !s.is_empty() || !tgt.is_empty() {
            rows.push((s, tgt, lic));
        }
    }
    Ok(rows)
}

// ============================================================================
// Core evaluation engine
// ============================================================================

pub struct ScopeEvalOptions<'a> {
    pub profile: &'a BuildProfile,
    pub invocation: &'a str,
    pub registry: &'a BudgetRegistry,
    pub variances: &'a BTreeMap<String, VarianceRecord>,
    pub budget_adrs: &'a [ParsedBudgetAmendAdr],
    pub adr_dir: &'a Path,
    pub repo_root: &'a Path,
    pub lifts_path: &'a Path,
    pub budgets_digest: &'a str,
    pub profiles_digest: &'a str,
    pub stack_lock_digest: Option<&'a str>,
    pub loc_overrides: Option<&'a BTreeMap<String, u64>>,
    pub extra_closures: &'a [(&'a str, &'a CargoMetadata)],
}

fn find_bead_id_in_line(line: &str) -> Option<String> {
    line.split(|c: char| c.is_whitespace() || matches!(c, '`' | '(' | ')' | ',' | ':' | ';' | '.'))
        .find(|t| is_bead_id(t))
        .map(ToOwned::to_owned)
}

fn extract_earliest_consuming_bead(contract_path: &Path) -> Option<String> {
    let text = fs::read_to_string(contract_path).ok()?;
    if let Some(line) = text.lines().find(|l| l.contains("Earliest consuming bead"))
        && let Some(id) = find_bead_id_in_line(line)
    {
        return Some(id);
    }
    // Also recognize preamble `- Bead: BD-nnn` or title `# ... (BD-nnn)` before `## Purpose`
    // (used by upstream S0 crate contracts).
    for raw in text.lines() {
        let line = raw.trim();
        if line.starts_with("## ") {
            break;
        }
        let lower = line.to_ascii_lowercase();
        if (line.starts_with("# ") || lower.contains("bead:") || lower.contains("**bead:**"))
            && let Some(id) = find_bead_id_in_line(line)
        {
            return Some(id);
        }
    }
    None
}

fn adr_file_identifies_ref(path: &Path, body: &str, adr_ref: &str) -> bool {
    let fname = path.file_name().and_then(|x| x.to_str()).unwrap_or("");
    let stem = path.file_stem().and_then(|x| x.to_str()).unwrap_or("");
    let ref_stem = adr_ref.strip_suffix(".md").unwrap_or(adr_ref);
    if fname == adr_ref
        || stem == ref_stem
        || stem.starts_with(&format!("{ref_stem}-"))
        || stem.starts_with(&format!("{ref_stem}_"))
    {
        return true;
    }
    // Check explicit top heading or Record ID field in preamble (never arbitrary prose substring).
    for raw in body.lines().take(25) {
        let line = raw.trim();
        if line.starts_with("## ") {
            break;
        }
        if line.starts_with("# ")
            && line
                .split(|ch: char| ch.is_whitespace() || matches!(ch, '`' | ':' | '(' | ')' | ','))
                .any(|tok| tok == ref_stem)
        {
            return true;
        }
        let lower = line.to_ascii_lowercase();
        if (lower.contains("record id") || lower.contains("adr id"))
            && line
                .split(|ch: char| ch.is_whitespace() || matches!(ch, '`' | ':' | '(' | ')' | ',' | '*'))
                .any(|tok| tok == ref_stem)
        {
            return true;
        }
    }
    false
}

/// Requires an actual ADR file matching `adr_ref` by filename/heading/Record-ID AND carrying
/// an approved/accepted `Status:` header (REVIEW-falsepass-4 3.5).
fn approved_scope_change_adr_exists(adr_dir: &Path, adr_ref: &str) -> bool {
    let c = adr_ref.trim();
    if c.is_empty() || c.contains('<') || c.contains("..") {
        return false;
    }
    let direct_candidates = [adr_dir.join(c), adr_dir.join(format!("{c}.md"))];
    for p in direct_candidates {
        if p.is_file()
            && p.file_name().and_then(|x| x.to_str()).is_some_and(|n| !n.eq_ignore_ascii_case("BUDGET-AMEND-template.md"))
            && let Ok(body) = fs::read_to_string(&p)
        {
            return has_approved_adr_status(&body);
        }
    }
    fs::read_dir(adr_dir).ok().into_iter().flatten().filter_map(Result::ok).any(|e| {
        let p = e.path();
        p.is_file()
            && p.extension().and_then(|x| x.to_str()) == Some("md")
            && p.file_name().and_then(|x| x.to_str()).is_some_and(|n| !n.eq_ignore_ascii_case("BUDGET-AMEND-template.md"))
            && fs::read_to_string(&p)
                .ok()
                .is_some_and(|body| adr_file_identifies_ref(&p, &body, c) && has_approved_adr_status(&body))
    })
}

/// Exact Gregorian UTC date `YYYY-MM-DD` (Howard Hinnant's civil-from-days algorithm).
pub fn current_utc_date() -> String {
    let days = (SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()) / 86_400) as i64;
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    format!("{:04}-{m:02}-{d:02}", if m <= 2 { y + 1 } else { y })
}

fn crate_dir_for_package(pkg: &MetaPackage, repo_root: &Path) -> PathBuf {
    if !pkg.manifest_path.is_empty() && let Some(parent) = Path::new(&pkg.manifest_path).parent() {
        return parent.to_path_buf();
    }
    if pkg.name == "xtask" { repo_root.join("xtask") } else { repo_root.join("crates").join(&pkg.name) }
}

fn reachable_ids_for_extra_closure(cm: &CargoMetadata, profile: &BuildProfile) -> BTreeSet<String> {
    if cm.resolve_nodes.is_empty() {
        return cm.packages.keys().cloned().collect();
    }
    let mut roots = BTreeSet::new();
    if let Some(rr) = &cm.resolve_root {
        roots.insert(rr.clone());
    } else if !cm.workspace_members.is_empty() {
        roots.extend(cm.workspace_members.iter().cloned());
    } else {
        roots.extend(
            cm.packages
                .iter()
                .filter(|(_, p)| is_first_party_pkg(p, cm))
                .map(|(id, _)| id.clone()),
        );
    }
    reachable_resolved_ids(cm, &roots, profile)
}

pub fn evaluate_profile_scope(meta: &CargoMetadata, opts: &ScopeEvalOptions<'_>) -> ProfileScopeReport {
    let mut diags = Vec::new();
    let (profile, pid, inv) = (opts.profile, opts.profile.id.as_str(), opts.invocation);
    let profile_ms = Milestone::parse(&profile.milestone).unwrap_or(Milestone::M0);
    let is_m0_m2 = profile_ms <= Milestone::M2;
    let row_by_name: BTreeMap<String, &BudgetRow> = opts.registry.crates.iter().map(|r| (r.crate_name.clone(), r)).collect();

    if meta.resolve_nodes.is_empty() {
        diags.push(ScopeDiagnostic::new(
            "FAIL", pid, inv, "check-scope::missing_resolved_invocation", pid,
            "§40.2 / BD-004 (resolved BuildProfile invocation required)",
            "cargo metadata contains no resolved graph; missing resolved invocation cannot pass check-scope",
        ));
    }

    // REVIEW-falsepass-4 3.2: filter primary metadata to the profile's reachable closure
    // (same reachability graph as `check_layers`) and also budget first-party crates from
    // `--tool-metadata` (`opts.extra_closures`) so tool crates like `xtask` cannot escape LOC budgeting.
    let primary_roots = select_profile_root_ids(meta, profile);
    let primary_reachable = if meta.resolve_nodes.is_empty() {
        meta.packages.keys().cloned().collect()
    } else {
        reachable_resolved_ids(meta, &primary_roots, profile)
    };
    let mut fp_pkgs: BTreeMap<String, (&MetaPackage, bool)> = primary_reachable
        .iter()
        .filter_map(|id| meta.packages.get(id))
        .filter(|p| is_first_party_pkg(p, meta))
        .map(|p| (p.name.clone(), (p, false)))
        .collect();

    let mut extra_closures_reachable: Vec<(&str, &CargoMetadata, BTreeSet<String>)> = Vec::new();
    for &(ck, cm) in opts.extra_closures {
        let reach = reachable_ids_for_extra_closure(cm, profile);
        for id in &reach {
            if let Some(p) = cm.packages.get(id)
                && is_first_party_pkg(p, cm)
            {
                fp_pkgs.entry(p.name.clone()).or_insert((p, true));
            }
        }
        extra_closures_reachable.push((ck, cm, reach));
    }

    let (mut usages, mut total_loc, mut total_gov, mut files_inspected, mut fsim_hits) = (Vec::new(), 0u64, 0u64, 0usize, 0usize);

    for (cn, (pkg, is_extra_closure)) in &fp_pkgs {
        let Some(row) = row_by_name.get(cn) else {
            diags.push(ScopeDiagnostic::new(
                "FAIL", pid, inv, "check-scope::crate_not_in_budgets", cn, "§42.2 L-5 / L-7",
                format!("crate `{cn}` in profile `{pid}` has no row in registries/budgets.toml"),
            ));
            continue;
        };
        if !*is_extra_closure && !profile.is_lab_only() && row.first_ship > profile_ms {
            diags.push(ScopeDiagnostic::new(
                "FAIL", pid, inv, "check-scope::ineligible_milestone_consumer", cn,
                "§42.4 timing rule (eligible first-consumer evidence required)",
                format!("crate `{cn}` first_ship={} exceeds profile `{pid}` milestone {profile_ms}", row.first_ship),
            ));
        }

        let cdir = crate_dir_for_package(pkg, opts.repo_root);
        let cdir_exists = cdir.is_dir();
        if !cdir_exists {
            // REVIEW-falsepass-4 3.4: nonexistent crate directory must FAIL, never silently measure 0 LOC.
            diags.push(ScopeDiagnostic::new(
                "FAIL", pid, inv, "check-scope::crate_dir_missing", cn,
                "§42.4 / §45.7 (crate directory must exist for LOC budgeting and source closure scan)",
                format!("crate directory for `{cn}` does not exist at {}", cdir.display()),
            ));
        }

        let cpath = cdir.join("CONTRACT.md");
        let earliest_bead = if cpath.is_file() {
            if let Err(errs) = validate_contract_file(&cpath, true) {
                let detail = errs.iter().map(ToString::to_string).collect::<Vec<_>>().join("; ");
                diags.push(ScopeDiagnostic::new("FAIL", pid, inv, "check-scope::contract_invalid", cn, "§0.2 / L-5 / §42.4", format!("CONTRACT.md invalid: {detail}")));
            }
            let bead = extract_earliest_consuming_bead(&cpath);
            if bead.is_none() {
                diags.push(ScopeDiagnostic::new("FAIL", pid, inv, "check-scope::missing_first_consumer_bead", cn, "§42.4 timing rule", "CONTRACT.md does not name a valid earliest consuming bead (`BD-nnn`)"));
            }
            bead
        } else {
            // REVIEW-falsepass-4 3.4: missing CONTRACT.md must FAIL, never silently pass.
            diags.push(ScopeDiagnostic::new(
                "FAIL", pid, inv, "check-scope::contract_missing", cn,
                "§0.2 / L-5 / §42.4 (every active crate requires a ten-section CONTRACT.md)",
                format!("CONTRACT.md missing at {}", cpath.display()),
            ));
            None
        };

        let (measured_loc, scanned) = if let Some(ov) = opts.loc_overrides.and_then(|m| m.get(cn)) {
            (*ov, Vec::new())
        } else if cdir_exists {
            match count_crate_non_test_loc(&cdir) {
                Ok(res) => res,
                Err(e) => { diags.push(ScopeDiagnostic::new("FAIL", pid, inv, "check-scope::loc_scan_error", cn, "§42.4", e)); (0, Vec::new()) }
            }
        } else { (0, Vec::new()) };

        // §45.7 copied-frankensim source scan (counted sources, Cargo.toml, tests/)
        if cdir_exists {
            let mut to_scan = scanned;
            if cdir.join("Cargo.toml").is_file() { to_scan.push(cdir.join("Cargo.toml")); }
            if cdir.join("tests").is_dir() { let _ = collect_rs_files_sorted(&cdir.join("tests"), &mut to_scan); }
            to_scan.sort();
            to_scan.dedup();
            files_inspected += to_scan.len();
            if is_m0_m2 {
                for fp in &to_scan {
                    let Ok(text) = fs::read_to_string(fp) else { continue };
                    let is_toml = fp.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.eq_ignore_ascii_case("Cargo.toml"));
                    for (ln, reason) in scan_text_for_copied_frankensim(&text, is_toml) {
                        fsim_hits += 1;
                        diags.push(ScopeDiagnostic::new(
                            "FAIL", pid, inv, "check-scope::frankensim_copied_in_m0_m2", cn,
                            "§45.7 / B7 D-12 / L2-01 (no frankensim code, linked or copied, in M0-M2 closures)",
                            format!("{}:{ln}: {reason}", fp.display()),
                        ));
                    }
                }
            }
        }

        let gov_loc = (row.kloc_target * 1000.0).round() as u64;
        total_loc += measured_loc;
        total_gov += gov_loc;
        // REVIEW-falsepass-4 3.5: BUDGET-AMEND ADR must be approved AND propose enough kLOC to cover measured_loc.
        let covering_adr = opts
            .budget_adrs
            .iter()
            .find(|a| a.crate_name == *cn && a.covers_measured_loc(measured_loc, gov_loc));
        let thr = evaluate_threshold(measured_loc, gov_loc, covering_adr.is_some());
        let ratio = if gov_loc > 0 { (measured_loc as f64 / gov_loc as f64) * 100.0 } else { 100.0 };

        match thr {
            ThresholdVerdict::BlockCeiling => diags.push(ScopeDiagnostic::new(
                "FAIL", pid, inv, "check-scope::ceiling_exceeded", cn,
                "§42.4 / §57.7 rule 4 / PR2 (hard block at >= 115% of governing budget, even with BUDGET-AMEND ADR)",
                format!("crate `{cn}` has {measured_loc} non-test LOC ({ratio:.2}% of governing {gov_loc} LOC), hitting or exceeding 1.15x ceiling"),
            )),
            ThresholdVerdict::FailNoAdr => {
                let extra_reason = if let Some(cand) = opts.budget_adrs.iter().find(|a| a.crate_name == *cn) {
                    format!(
                        " (found {} with status=`{}` and proposed_kloc={:?}, which is not an approved covering amendment)",
                        cand.record_id, cand.status, cand.proposed_kloc
                    )
                } else {
                    String::new()
                };
                diags.push(ScopeDiagnostic::new(
                    "FAIL", pid, inv, "check-scope::over_budget_no_adr", cn,
                    "§0.7 rule 3 / §42.4 (100% requires an approved covering BUDGET-AMEND ADR)",
                    format!("crate `{cn}` has {measured_loc} non-test LOC ({ratio:.2}% of {gov_loc} LOC) with no approved covering BUDGET-AMEND ADR{extra_reason}"),
                ));
            }
            ThresholdVerdict::Warn => diags.push(ScopeDiagnostic::new(
                "WARN", pid, inv, "check-scope::warning_threshold_80pct", cn,
                "§42.4 (complexity warning at >= 80% of target)",
                format!("crate `{cn}` reached {measured_loc} non-test LOC ({ratio:.2}% of {gov_loc} LOC)"),
            )),
            ThresholdVerdict::PassAmended | ThresholdVerdict::Pass => {}
        }

        let variance = (thr == ThresholdVerdict::Pass).then(|| {
            let rec = opts.variances.get(cn).cloned().unwrap_or_else(|| VarianceRecord::unexplained(cn));
            match rec.class {
                VarianceClass::Fulfilled | VarianceClass::ChangedEstimate if rec.evidence.trim().is_empty() => {
                    diags.push(ScopeDiagnostic::new("FAIL", pid, inv, "check-scope::variance_missing_evidence", cn, "§42.4", format!("variance class {} ({}) missing evidence", rec.class.code(), rec.class.label())));
                }
                VarianceClass::DeferredIntegration if rec.deferred_slice.is_none() || rec.evidence.trim().is_empty() => {
                    diags.push(ScopeDiagnostic::new("FAIL", pid, inv, "check-scope::variance_missing_deferred_slice", cn, "§42.4 class 3", "class 3 (deferred_integration) requires non-empty `deferred_slice` and `evidence`"));
                }
                VarianceClass::RemovedScope if !rec.scope_change_adr.as_deref().is_some_and(|r| approved_scope_change_adr_exists(opts.adr_dir, r)) => {
                    diags.push(ScopeDiagnostic::new("FAIL", pid, inv, "check-scope::removed_scope_requires_adr", cn, "§42.4 class 4 (only low-LOC class requiring approved scope-change ADR)", format!("crate `{cn}` class 4 (removed_scope) lacks an approved scope-change ADR in {}", opts.adr_dir.display())));
                }
                _ => {}
            }
            rec
        });

        usages.push(CrateScopeUsage {
            crate_name: cn.clone(), layer: row.layer.as_str().into(), first_ship: row.first_ship.as_str().into(),
            earliest_consuming_bead: earliest_bead, profile_id: profile.id.clone(), non_test_loc: measured_loc,
            governing_budget_loc: gov_loc, kloc_target: row.kloc_target, ratio_pct: ratio, threshold: thr,
            budget_amend_adr: covering_adr.map(|a| a.record_id.clone()), variance,
        });
    }

    // §45.7 Closure inspection (profile reachable build closure + extra tool/test closures + lifts.toml)
    let mut covered_set = BTreeSet::new();
    let mut closure_views: Vec<(&str, &CargoMetadata, &BTreeSet<String>)> =
        vec![("build", meta, &primary_reachable)];
    for (ck, cm, reach) in &extra_closures_reachable {
        closure_views.push((ck, cm, reach));
    }
    for (ck, cm, reach) in closure_views {
        for id in reach {
            let Some(pkg) = cm.packages.get(id) else { continue };
            if let Some(reason) = is_covered_d12_pkg(pkg, opts.repo_root) {
                covered_set.insert(CoveredDependency {
                    name: pkg.name.clone(), version: pkg.version.clone(),
                    source: pkg.source.clone().unwrap_or_else(|| "workspace".into()),
                    reason, closure_kind: ck.into(),
                });
            }
            if is_m0_m2 && is_frankensim_pkg(pkg) {
                fsim_hits += 1;
                diags.push(ScopeDiagnostic::new(
                    "FAIL", pid, inv, "check-scope::frankensim_linked_in_m0_m2", &pkg.name,
                    "§45.7 / B7 D-12 / L2-01 (no frankensim code enters M0-M2 closures)",
                    format!("frankensim package `{}@{}` entered {ck} closure of {profile_ms} profile `{pid}`", pkg.name, pkg.version),
                ));
            }
        }
    }

    // REVIEW-falsepass-4 3.4: missing or corrupt lifts.toml MUST fail, never silently return 0 lifts.
    let lifts = match load_lifts_rows(opts.lifts_path) {
        Ok(rows) => rows,
        Err(err) => {
            diags.push(ScopeDiagnostic::new(
                "FAIL", pid, inv, "check-scope::lifts_load_error", pid,
                "§45.7 / §41.7 / B7 D-12 (registries/lifts.toml must exist and parse cleanly)",
                err,
            ));
            Vec::new()
        }
    };
    for (src, tgt, lic) in &lifts {
        let lower = src.to_ascii_lowercase();
        let cites_fsim = lower.contains("frankensim") || FRANKENSIM_CRATE_NAMES.iter().any(|c| lower.contains(c));
        covered_set.insert(CoveredDependency {
            name: tgt.clone(), version: "lift".into(), source: src.clone(),
            reason: format!("§41.7 lift row (licence: {lic})"), closure_kind: "source-lift".into(),
        });
        if is_m0_m2 && cites_fsim {
            fsim_hits += 1;
            diags.push(ScopeDiagnostic::new(
                "FAIL", pid, inv, "check-scope::frankensim_lift_in_m0_m2", tgt,
                "§45.7 / §41.7 / B7 D-12 / L2-01 (frankensim lifts prohibited in M0-M2)",
                format!("lifts.toml declares frankensim lift `{src}` -> `{tgt}` in {profile_ms} profile `{pid}`"),
            ));
        }
    }

    diags.sort();
    diags.dedup();
    let fails = diags.iter().filter(|d| d.severity == "FAIL").count();
    let warns = diags.iter().filter(|d| d.severity == "WARN").count();
    let verdict = if fails == 0 { "PASS" } else { "FAIL" }.to_string();

    let closure = ClosureInspectionReport {
        profile_id: profile.id.clone(),
        milestone: profile.milestone.clone(),
        certifies_rider_free: false,
        rider_note: "Does not certify closure free of the sibling rider: asupersync and fsqlite carry the same rider text (OPEN-001 (b) gates covered work).".into(),
        covered_dependencies: covered_set.into_iter().collect(),
        lifts_inspected: lifts.len(),
        source_files_inspected: files_inspected,
        frankensim_violations: fsim_hits,
    };
    let lifts_dig = fs::read(opts.lifts_path).ok().map(|b| blake3_digest(&b));
    let gate_record = build_gate_record_json(
        profile, &verdict, usages.len(), total_loc, total_gov, warns, fails, &closure,
        opts.budgets_digest, opts.profiles_digest, opts.stack_lock_digest, lifts_dig.as_deref(),
    );

    ProfileScopeReport {
        profile_id: profile.id.clone(), milestone: profile.milestone.clone(), invocation: inv.into(),
        verdict, crates: usages, closure_inspection: closure, diagnostics: diags, gate_record,
    }
}

#[allow(clippy::too_many_arguments)]
fn build_gate_record_json(
    profile: &BuildProfile, verdict: &str, crates_checked: usize, total_loc: u64, total_gov: u64,
    warns: usize, fails: usize, closure: &ClosureInspectionReport, budgets_dig: &str,
    profiles_dig: &str, stack_lock_dig: Option<&str>, lifts_dig: Option<&str>,
) -> JsonValue {
    jobj([
        ("acceptance_class", jstr("pass")),
        ("anchor", JsonValue::Null),
        ("budgets_digest", jstr(budgets_dig)),
        ("claim_kind", jstr("ci_diagnostic")),
        ("date", jstr(current_utc_date())),
        ("determinism_class", jstr("Exact")),
        ("gate_id", jstr("GATE-SCOPE-01")),
        ("lifts_digest", lifts_dig.map_or(JsonValue::Null, jstr)),
        ("measured", jobj([
            ("covered_dependency_count", jnum(closure.covered_dependencies.len())),
            ("crates_checked", jnum(crates_checked)),
            ("failures", jnum(fails)),
            ("frankensim_violations", jnum(closure.frankensim_violations)),
            ("total_governing_loc", jnum(total_gov)),
            ("total_non_test_loc", jnum(total_loc)),
            ("warnings", jnum(warns)),
        ])),
        ("owner_decision_ref", JsonValue::Null),
        ("prerequisite_witnesses", JsonValue::Array(vec![
            jstr(format!("budgets:{budgets_dig}")), jstr(format!("build_profiles:{profiles_dig}")),
        ])),
        ("profiles_digest", jstr(profiles_dig)),
        ("selected_branch", jstr(&profile.id)),
        ("stack_lock_digest", stack_lock_dig.map_or(JsonValue::Null, jstr)),
        ("stage", jstr(format!("GATE-SCOPE-01/{}/{}", profile.milestone, profile.id))),
        ("subject", jobj([
            ("binaries", JsonValue::Array(profile.binaries.iter().map(jstr).collect())),
            ("milestone", jstr(&profile.milestone)),
            ("profile_id", jstr(&profile.id)),
            ("target_triple", jstr(&profile.target_triple)),
        ])),
        ("threshold_digest", jstr(budgets_dig)),
        ("verdict", jstr(verdict)),
        ("witness_anchor", JsonValue::Null),
    ])
}

// ============================================================================
// CLI entrypoint
// ============================================================================

fn print_help() {
    eprintln!(
        "Usage: xtask check-scope [--budgets <p>] [--profiles <p>] [--profile <id>] \
         [--metadata [<id>=]<p>] [--metadata-dir <d>] [--tool-metadata <p>] [--fixture-root <d>] \
         [--repo-root <d>] [--adr-dir <d>] [--variances <p>] [--lifts <p>] [--live] [--json]"
    );
}

pub fn run(args: &[String]) -> ExitCode {
    let mut common = CommonProfileArgs::default();
    let (mut tool_meta_paths, mut variances_path, mut lifts_path) = (Vec::new(), None, None);
    let mut i = 0;
    while i < args.len() {
        let flag = args[i].as_str();
        let next_val = |idx: &mut usize| -> Result<&str, String> {
            *idx += 1;
            args.get(*idx).map(String::as_str).ok_or_else(|| format!("missing value for {flag}"))
        };
        match flag {
            "-h" | "--help" => { print_help(); return ExitCode::SUCCESS; }
            "--tool-metadata" => match next_val(&mut i) {
                Ok(v) => tool_meta_paths.push(PathBuf::from(v)),
                Err(e) => { eprintln!("check-scope: {e}"); return ExitCode::from(2); }
            },
            "--variances" => match next_val(&mut i) {
                Ok(v) => variances_path = Some(PathBuf::from(v)),
                Err(e) => { eprintln!("check-scope: {e}"); return ExitCode::from(2); }
            },
            "--lifts" => match next_val(&mut i) {
                Ok(v) => lifts_path = Some(PathBuf::from(v)),
                Err(e) => { eprintln!("check-scope: {e}"); return ExitCode::from(2); }
            },
            _ => match common.parse_one(args, &mut i) {
                Ok(true) => {}
                Ok(false) => { eprintln!("check-scope: unknown argument `{flag}`"); print_help(); return ExitCode::from(2); }
                Err(e) => { eprintln!("check-scope: {e}"); return ExitCode::from(2); }
            },
        }
        i += 1;
    }

    let budgets_dig = match fs::read(&common.budgets_path) {
        Ok(b) => blake3_digest(&b),
        Err(e) => { eprintln!("check-scope: failed to read {}: {e}", common.budgets_path.display()); return ExitCode::from(1); }
    };
    let registry = match load_budgets_from_path(&common.budgets_path, None) {
        Ok(r) => r,
        Err(errs) => {
            for e in errs { eprintln!("check-scope: budgets error ({}): {}", e.context, e.message); }
            return ExitCode::from(1);
        }
    };
    let manifest = match load_build_profiles(&common.profiles_path) {
        Ok(m) => m,
        Err(e) => { eprintln!("check-scope: {e}"); return ExitCode::from(1); }
    };
    let target_ids = match common.resolve_target_profiles(&manifest) {
        Ok(ids) => ids,
        Err(e) => { eprintln!("check-scope: {e}"); return ExitCode::from(1); }
    };
    let variances = match variances_path.or_else(|| {
        let p = common.repo_root.join("registries/scope_variances.toml");
        p.is_file().then_some(p)
    }) {
        Some(vp) => match load_variances_toml(&vp) {
            Ok(v) => v,
            Err(e) => { eprintln!("check-scope: {e}"); return ExitCode::from(1); }
        },
        None => BTreeMap::new(),
    };

    let adr_dir = common.adr_dir();
    let lifts_resolved = lifts_path.unwrap_or_else(|| common.repo_root.join("registries/lifts.toml"));
    let budget_adrs = load_budget_amend_adrs(&adr_dir);
    let stack_dig = fs::read(common.repo_root.join("franken-stack.lock")).ok().map(|b| blake3_digest(&b));

    let mut extra_metas = Vec::new();
    for tp in &tool_meta_paths {
        let raw = match fs::read_to_string(tp) {
            Ok(s) => s,
            Err(e) => { eprintln!("check-scope: failed to read {}: {e}", tp.display()); return ExitCode::from(1); }
        };
        match parse_cargo_metadata_json(&raw, common.fixture_root.as_deref()) {
            Ok(m) => extra_metas.push(m),
            Err(e) => { eprintln!("check-scope: invalid tool metadata {}: {e}", tp.display()); return ExitCode::from(1); }
        }
    }
    let extra_refs: Vec<(&str, &CargoMetadata)> = extra_metas.iter().map(|m| ("tool", m)).collect();

    let (mut reports, mut overall_pass) = (Vec::new(), true);
    for pid in &target_ids {
        let profile = &manifest.profiles[pid];
        let report = match load_metadata_for_profile(
            profile, &common.metadata_map, common.metadata_dir.as_deref(),
            common.fixture_root.as_deref(), common.allow_live, &common.repo_root,
        ) {
            Ok((meta, inv)) => evaluate_profile_scope(&meta, &ScopeEvalOptions {
                profile, invocation: &inv, registry: &registry, variances: &variances,
                budget_adrs: &budget_adrs, adr_dir: &adr_dir, repo_root: &common.repo_root,
                lifts_path: &lifts_resolved, budgets_digest: &budgets_dig,
                profiles_digest: &manifest.canonical_digest, stack_lock_digest: stack_dig.as_deref(),
                loc_overrides: None, extra_closures: &extra_refs,
            }),
            Err(err) => {
                let empty_ci = ClosureInspectionReport {
                    profile_id: profile.id.clone(), milestone: profile.milestone.clone(),
                    certifies_rider_free: false, rider_note: "unresolved invocation".into(),
                    covered_dependencies: vec![], lifts_inspected: 0, source_files_inspected: 0, frankensim_violations: 0,
                };
                let gr = build_gate_record_json(
                    profile, "FAIL", 0, 0, 0, 0, 1, &empty_ci, &budgets_dig,
                    &manifest.canonical_digest, stack_dig.as_deref(), None,
                );
                ProfileScopeReport {
                    profile_id: profile.id.clone(), milestone: profile.milestone.clone(),
                    invocation: "unresolved".into(), verdict: "FAIL".into(), crates: vec![],
                    closure_inspection: empty_ci,
                    diagnostics: vec![ScopeDiagnostic::new(
                        "FAIL", pid, "unresolved", "check-scope::missing_resolved_invocation",
                        pid, "§40.2 / BD-004 (resolved BuildProfile invocation required)", err,
                    )],
                    gate_record: gr,
                }
            }
        };
        if report.verdict != "PASS" { overall_pass = false; }
        reports.push(report);
    }

    if common.json_mode {
        let root = jobj([
            ("budgets_digest", jstr(&budgets_dig)),
            ("check", jstr("check-scope")),
            ("profiles", JsonValue::Array(reports.iter().map(ProfileScopeReport::to_json_value).collect())),
            ("profiles_digest", jstr(&manifest.canonical_digest)),
            ("verdict", jstr(if overall_pass { "PASS" } else { "FAIL" })),
        ]);
        println!("{}", root.to_canonical_json());
    } else {
        for r in &reports {
            if r.verdict == "PASS" {
                println!("[PASS] check-scope profile={} milestone={} crates={} covered_deps={} invocation=\"{}\"",
                    r.profile_id, r.milestone, r.crates.len(), r.closure_inspection.covered_dependencies.len(), r.invocation);
            }
            for d in &r.diagnostics {
                if d.severity == "FAIL" { eprintln!("{}", d.format_human()); } else { println!("{}", d.format_human()); }
            }
        }
    }
    if overall_pass { ExitCode::SUCCESS } else { ExitCode::from(1) }
}

// ============================================================================
// Unit, Property, Metamorphic, and Negative Tests (BD-003)
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::check_deps::{ProcessSpec, ResolveEdge, ResolveNode};
    use crate::check_layers::parse_budget_amend_adr;
    use std::sync::atomic::{AtomicU64, Ordering};

    static TMP_COUNTER: AtomicU64 = AtomicU64::new(0);

    fn temp_test_dir(tag: &str) -> PathBuf {
        let n = TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("fpline-bd003-scope-{tag}-{}-{n}", std::process::id()));
        fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    fn load_repo_budgets() -> BudgetRegistry {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().join("registries/budgets.toml");
        load_budgets_from_path(&path, None).expect("load repo registries/budgets.toml")
    }

    fn sample_contract_md() -> String {
        fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("CONTRACT.md"))
            .expect("read xtask/CONTRACT.md template for unit test")
    }

    fn make_valid_test_crate(tmp: &Path, crate_name: &str) -> PathBuf {
        let cdir = tmp.join("crates").join(crate_name);
        fs::create_dir_all(cdir.join("src")).unwrap();
        fs::write(
            cdir.join("Cargo.toml"),
            format!("[package]\nname = \"{crate_name}\"\nversion = \"0.0.1\"\nedition = \"2024\"\n"),
        )
        .unwrap();
        fs::write(cdir.join("src/lib.rs"), "pub fn ok() -> u64 { 1 }\n").unwrap();
        fs::write(cdir.join("CONTRACT.md"), sample_contract_md()).unwrap();
        cdir
    }

    fn write_empty_lifts(tmp: &Path) -> PathBuf {
        let p = tmp.join("lifts.toml");
        fs::write(&p, "schema_version = 2\n").unwrap();
        p
    }

    fn sample_m0_profile() -> BuildProfile {
        let mut procs = BTreeMap::new();
        procs.insert("fplined".into(), ProcessSpec { os_user: "fplined".into(), role: "daemon".into(), package: "fpline-service".into(), uses_runtime: true, satellite: false });
        BuildProfile {
            id: "m0".into(), binaries: vec!["fplined".into()], features: BTreeMap::new(),
            target_triple: "x86_64-unknown-linux-gnu".into(), milestone: "M0".into(),
            fallbacks: vec![], process: procs, edge_classes_allowed: vec!["normal".into(), "build".into()],
        }
    }

    fn valid_adr_for(crate_name: &str, current: f64, proposed: f64) -> ParsedBudgetAmendAdr {
        let md = format!(
            "# `BUDGET-AMEND-001`\n- **Record ID:** `BUDGET-AMEND-001`\n- **Status:** `approved`\n\
             - **Crate:** `{crate_name}`\n- **Current kLOC:** `{current:.1}`\n- **Proposed kLOC:** `{proposed:.1}`\n\
             - **Raise-or-Split:** `raise`\n- **Consuming beads affected:** `BD-012, BD-014`\n\n## Reason\n\
             Required by canonical XBRL and DBF parser coverage.\n"
        );
        let parsed = parse_budget_amend_adr(&md, Path::new("docs/adr/BUDGET-AMEND-001.md")).unwrap();
        assert!(parsed.is_valid_amendment());
        parsed
    }

    fn single_crate_meta(crate_name: &str, crate_dir: &Path) -> CargoMetadata {
        let id = format!("path+file://{}#{crate_name}@0.0.1", crate_dir.display());
        let mut packages = BTreeMap::new();
        packages.insert(id.clone(), MetaPackage {
            id: id.clone(), name: crate_name.into(), version: "0.0.1".into(), source: None, checksum: None,
            license: None, license_file: None, manifest_path: crate_dir.join("Cargo.toml").to_string_lossy().into(),
            links: None, has_build_script: false, bin_targets: vec![], dependencies: vec![], declared_features: BTreeMap::new(),
        });
        let mut resolve_nodes = BTreeMap::new();
        resolve_nodes.insert(id.clone(), ResolveNode { id: id.clone(), features: vec![], deps: vec![] });
        CargoMetadata {
            workspace_root: crate_dir.parent().unwrap_or(crate_dir).to_string_lossy().into(),
            workspace_members: BTreeSet::from([id.clone()]),
            packages, resolve_root: Some(id), resolve_nodes,
        }
    }

    #[test]
    fn scope_thresholds() {
        let reg = load_repo_budgets();
        let profile = sample_m0_profile();
        let tmp = temp_test_dir("thr");
        let cdir = make_valid_test_crate(&tmp, "fpline-units");
        let lifts = write_empty_lifts(&tmp);
        let adr_dir = tmp.join("docs/adr");
        fs::create_dir_all(&adr_dir).unwrap();
        let meta = single_crate_meta("fpline-units", &cdir);
        let variances = BTreeMap::new();
        let adr = valid_adr_for("fpline-units", 10.0, 12.0);

        let run_case = |loc: u64, adrs: &[ParsedBudgetAmendAdr]| -> ProfileScopeReport {
            let ov = BTreeMap::from([("fpline-units".to_string(), loc)]);
            let report = evaluate_profile_scope(&meta, &ScopeEvalOptions {
                profile: &profile, invocation: "unit-thresholds", registry: &reg, variances: &variances,
                budget_adrs: adrs, adr_dir: &adr_dir, repo_root: &tmp, lifts_path: &lifts,
                budgets_digest: "blake3:test", profiles_digest: "blake3:test", stack_lock_digest: None,
                loc_overrides: Some(&ov), extra_closures: &[],
            });
            for d in &report.diagnostics {
                assert!(!d.message.contains("FPLINE-REF-") && !d.clause.contains("FPLINE-REF-"));
            }
            report
        };

        assert_eq!(run_case(7_900, &[]).crates[0].threshold, ThresholdVerdict::Pass);
        let r80 = run_case(8_000, &[]);
        assert_eq!(r80.verdict, "PASS", "unexpected: {:?}", r80.diagnostics);
        assert_eq!(r80.crates[0].threshold, ThresholdVerdict::Warn);
        assert_eq!(run_case(10_000, &[]).verdict, "FAIL");
        let r100_adr = run_case(10_000, std::slice::from_ref(&adr));
        assert_eq!(r100_adr.verdict, "PASS", "unexpected: {:?}", r100_adr.diagnostics);
        assert_eq!(r100_adr.crates[0].threshold, ThresholdVerdict::PassAmended);
        // PR2: exact 115% and 116% BLOCK even with a valid covering BUDGET-AMEND ADR.
        let r115 = run_case(11_500, std::slice::from_ref(&adr));
        assert_eq!(r115.verdict, "FAIL");
        assert_eq!(r115.crates[0].threshold, ThresholdVerdict::BlockCeiling);
        assert_eq!(r115.crates[0].budget_amend_adr.as_deref(), Some("BUDGET-AMEND-001"));
        let r116 = run_case(11_600, std::slice::from_ref(&adr));
        assert_eq!(r116.verdict, "FAIL");
        assert_eq!(r116.crates[0].threshold, ThresholdVerdict::BlockCeiling);
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn under_budget_unclassified() {
        let reg = load_repo_budgets();
        let profile = sample_m0_profile();
        let tmp = temp_test_dir("under");
        let cdir = make_valid_test_crate(&tmp, "fpline-units");
        let lifts = write_empty_lifts(&tmp);
        let adr_dir = tmp.join("docs/adr");
        fs::create_dir_all(&adr_dir).unwrap();
        let meta = single_crate_meta("fpline-units", &cdir);
        let ov = BTreeMap::from([("fpline-units".to_string(), 4_000)]);
        let report = evaluate_profile_scope(&meta, &ScopeEvalOptions {
            profile: &profile, invocation: "unit-under-budget", registry: &reg, variances: &BTreeMap::new(),
            budget_adrs: &[], adr_dir: &adr_dir, repo_root: &tmp, lifts_path: &lifts,
            budgets_digest: "blake3:test", profiles_digest: "blake3:test", stack_lock_digest: None,
            loc_overrides: Some(&ov), extra_closures: &[],
        });
        assert_eq!(report.verdict, "PASS", "unexpected: {:?}", report.diagnostics);
        let v = report.crates[0].variance.as_ref().unwrap();
        assert_eq!(v.class, VarianceClass::Unexplained);
        assert!(v.open);
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn variance_classes_only_class_4_requires_adr() {
        let reg = load_repo_budgets();
        let profile = sample_m0_profile();
        let tmp = temp_test_dir("var");
        let cdir = make_valid_test_crate(&tmp, "fpline-units");
        let lifts = write_empty_lifts(&tmp);
        let adr_dir = tmp.join("docs/adr");
        fs::create_dir_all(&adr_dir).unwrap();
        let meta = single_crate_meta("fpline-units", &cdir);
        let ov = BTreeMap::from([("fpline-units".to_string(), 3_500)]);
        let eval_var = |toml_s: &str| {
            let v = parse_variances_toml(toml_s).unwrap();
            evaluate_profile_scope(&meta, &ScopeEvalOptions {
                profile: &profile, invocation: "var", registry: &reg, variances: &v, budget_adrs: &[],
                adr_dir: &adr_dir, repo_root: &tmp, lifts_path: &lifts,
                budgets_digest: "blake3:test", profiles_digest: "blake3:test", stack_lock_digest: None,
                loc_overrides: Some(&ov), extra_closures: &[],
            })
        };

        assert_eq!(eval_var("[[variance]]\ncrate = \"fpline-units\"\nclass = 1\nevidence = \"reused leaf\"\n").verdict, "PASS");
        assert_eq!(eval_var("[[variance]]\ncrate = \"fpline-units\"\nclass = 3\nevidence = \"deferred\"\n").verdict, "FAIL");
        assert_eq!(eval_var("[[variance]]\ncrate = \"fpline-units\"\nclass = 3\nevidence = \"deferred\"\ndeferred_slice = \"M3/BD-180\"\n").verdict, "PASS");

        let v4 = "[[variance]]\ncrate = \"fpline-units\"\nclass = 4\nevidence = \"removed\"\nscope_change_adr = \"ADR-SCOPE-001\"\n";
        assert_eq!(eval_var(v4).verdict, "FAIL");
        // Missing Status, proposed, rejected, or prose-only substring MUST fail (REVIEW-falsepass-4 3.5).
        fs::write(adr_dir.join("ADR-SCOPE-001.md"), "# ADR-SCOPE-001\n").unwrap();
        assert_eq!(eval_var(v4).verdict, "FAIL", "statusless scope ADR must fail");
        fs::write(adr_dir.join("ADR-SCOPE-001.md"), "# ADR-SCOPE-001\n- **Status:** rejected\n").unwrap();
        assert_eq!(eval_var(v4).verdict, "FAIL", "rejected scope ADR must fail");
        fs::write(adr_dir.join("ADR-SCOPE-001.md"), "# ADR-SCOPE-001\n- **Status:** proposed\n").unwrap();
        assert_eq!(eval_var(v4).verdict, "FAIL", "proposed scope ADR must fail");
        fs::write(adr_dir.join("ADR-SCOPE-001.md"), "# ADR-SCOPE-001\n- **Status:** approved\n").unwrap();
        assert_eq!(eval_var(v4).verdict, "PASS", "approved scope ADR must pass");
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn prop_loc_split_across_two_files_invariant() {
        let tmp = temp_test_dir("split");
        let (one, two) = (tmp.join("one/src"), tmp.join("two/src"));
        fs::create_dir_all(&one).unwrap();
        fs::create_dir_all(&two).unwrap();
        let a = "\n// comment\n#[cfg(test)]\nconst T: &str = \"ignored\";\npub fn pick<'a, 'b>(x: &'a str, _y: &'b str) -> &'a str {\n    let _c = '\\'';\n    x\n}\n";
        let b = "\n/* nested /* block */ */\n#[cfg(not(test))]\npub fn mul(x: i64, y: i64) -> i64 {\n    x * y\n}\n#[cfg(test)]\nmod tests {\n    #[test] fn t() { assert_eq!(super::mul(2, 3), 6); }\n}\n";
        fs::write(one.join("lib.rs"), format!("{a}\n{b}")).unwrap();
        fs::write(two.join("lib.rs"), a).unwrap();
        fs::write(two.join("extra.rs"), b).unwrap();
        let (l1, _) = count_crate_non_test_loc(&tmp.join("one")).unwrap();
        let (l2, _) = count_crate_non_test_loc(&tmp.join("two")).unwrap();
        assert_eq!(l1, l2);
        assert_eq!(l1, 8);
        let _ = fs::remove_dir_all(&tmp);
    }

    // ========================================================================
    // REVIEW-falsepass-4 3.1: Five LOC counter & target-walker failing cases
    // ========================================================================

    #[test]
    fn loc_nested_inner_cfg_test_does_not_zero_file() {
        // Case 1: nested `#![cfg(test)]` inside a module block MUST NOT zero prior production LOC.
        let mut prod = String::new();
        for n in 0..200 {
            prod.push_str(&format!("pub fn prod_{n}() -> u64 {{ {n} }}\n"));
        }
        let with_inner_mod = format!(
            "{prod}\nmod tests {{\n    #![cfg(test)]\n    #[test]\n    fn t() {{ assert_eq!(super::prod_0(), 0); }}\n}}\n"
        );
        let (loc1, _) = count_non_test_rust_loc_str(&with_inner_mod);
        assert_eq!(loc1, 200, "nested mod tests {{ #![cfg(test)] }} must count all 200 prod lines");

        let with_outer_and_inner = format!(
            "{prod}\n#[cfg(test)]\nmod tests {{\n    #![cfg(test)]\n    #[test]\n    fn t() {{ assert_eq!(super::prod_0(), 0); }}\n}}\n"
        );
        let (loc2, _) = count_non_test_rust_loc_str(&with_outer_and_inner);
        assert_eq!(loc2, 200, "#[cfg(test)] mod tests {{ #![cfg(test)] }} must count all 200 prod lines");

        // File-level `#![cfg(test)]` at brace depth 0 still counts 0 LOC.
        let whole_test_file = "#![cfg(test)]\nmod helper;\npub fn test_only() -> u64 { 42 }\n";
        let (loc3, mods3) = count_non_test_rust_loc_str(whole_test_file);
        assert_eq!(loc3, 0);
        assert_eq!(mods3, vec!["helper".to_string()]);
    }

    #[test]
    fn loc_cfg_test_comma_items_do_not_swallow_next_item() {
        // Case 2: `#[cfg(test)]` on comma-terminated struct fields, generic fields, trailing fields
        // before `}`, enum variants, and function parameters MUST NOT swallow the next production item.
        let src = r#"
pub struct State {
    #[cfg(test)]
    pub hook: u32,
    #[cfg(test)]
    pub map: BTreeMap<String, [u8; 32]>,
    pub real: u32,
    #[cfg(test)]
    pub last_hook: u32
}
pub enum Mode {
    #[cfg(test)]
    Mock { a: u32, b: u32 },
    #[cfg(test)]
    Tuple(u32, u32),
    Real,
}
pub fn handle(#[cfg(test)] h: u32, x: u32) -> u32 {
    x + 1
}
pub fn handle_last(x: u32, #[cfg(test)] h: u32) -> u32 {
    x + 2
}
"#;
        let (loc, _) = count_non_test_rust_loc_str(src);
        // Expected non-test lines:
        // pub struct State { (1) + pub real: u32, (1) + } (1)
        // + pub enum Mode { (1) + Real, (1) + } (1)
        // + pub fn handle(..., x: u32) -> u32 { (1) + x + 1 (1) + } (1)
        // + pub fn handle_last(x: u32, ...) -> u32 { (1) + x + 2 (1) + } (1)
        // Total = 12.
        assert_eq!(loc, 12, "comma/brace/paren-terminated #[cfg(test)] items must not swallow production code");
    }

    #[test]
    fn loc_cfg_test_array_semicolon_and_use_braces_and_raw_strings() {
        // Case 3: `;` inside `[u8; 32]` / `where T: Into<[u8; 4]>` / `const BUF: [u8; 32]`
        // MUST NOT exit skip early; `#[cfg(test)] use foo::{\n bar,\n};` MUST NOT count trailing `;`;
        // blank interior lines in raw strings and `#[doc = r#"]"#]` MUST be lexed accurately.
        let mut test_body = String::new();
        for n in 0..100 {
            test_body.push_str(&format!("    let _x{n} = {n};\n"));
        }
        let src = format!(
            "#[doc = r#\"]\"#]\n\
             pub fn real_fn() -> &'static str {{\n\
                 r#\"\n\n\n\"#\n\
             }}\n\
             #[cfg(test)]\n\
             fn helper<T>(key: [u8; 32]) -> usize\n\
             where\n\
                 T: Into<[u8; 4]>,\n\
             {{\n\
             {test_body}\
                 key.len()\n\
             }}\n\
             #[cfg(test)]\n\
             const BUF: [u8; 32] = [0; 32];\n\
             #[cfg(test)]\n\
             use std::fmt::{{\n\
                 Debug,\n\
                 Display,\n\
             }};\n"
        );
        let (loc, _) = count_non_test_rust_loc_str(&src);
        // Non-test lines:
        // 1: #[doc = r#"]"#]
        // 2: pub fn real_fn() -> &'static str {
        // 3: r#"
        // (two blank lines inside raw string -> NOT counted)
        // 4: "#
        // 5: }
        assert_eq!(loc, 5, "array semicolons, use braces, raw-string blanks, and doc raw-strings must count exactly 5 LOC");
    }

    #[test]
    fn loc_out_of_line_test_mod_follows_rustc_resolution() {
        // Case 4: `#[cfg(test)] mod tests;` in `src/foo.rs` resolves to `src/foo/tests.rs`
        // (and `src/foo/tests/**`), NEVER dropping unrelated production `src/tests.rs`.
        let tmp = temp_test_dir("rustc-mod");
        fs::create_dir_all(tmp.join("src/foo/tests")).unwrap();
        fs::write(tmp.join("Cargo.toml"), "[package]\nname = \"demo\"\nversion = \"0.0.1\"\nedition = \"2024\"\n").unwrap();
        fs::write(tmp.join("src/lib.rs"), "pub mod foo;\npub mod tests;\n").unwrap();
        fs::write(tmp.join("src/foo.rs"), "pub fn f() -> u32 { 1 }\n#[cfg(test)]\nmod tests;\n").unwrap();
        fs::write(tmp.join("src/foo/tests.rs"), "pub fn test_helper() {\n    let a = 1;\n    let b = 2;\n    assert_eq!(a + b, 3);\n}\n").unwrap();
        fs::write(tmp.join("src/foo/tests/extra.rs"), "pub fn deep_test() -> u32 { 99 }\n").unwrap();
        // Production module named `src/tests.rs` (5 lines of production code)
        fs::write(tmp.join("src/tests.rs"), "pub fn prod_diagnostics() -> u32 {\n    let x = 10;\n    let y = 20;\n    x + y\n}\n").unwrap();

        let (loc, counted) = count_crate_non_test_loc(&tmp).expect("count rustc-mod");
        // Expected: lib.rs (2) + foo.rs (1) + src/tests.rs (5) = 8 LOC.
        assert_eq!(loc, 8, "src/foo/tests.rs must be excluded while src/tests.rs is counted; counted={counted:?}");
        assert!(counted.iter().any(|p| p.ends_with("src/tests.rs")), "production src/tests.rs must be counted");
        assert!(!counted.iter().any(|p| p.ends_with("src/foo/tests.rs")), "test src/foo/tests.rs must be excluded");
        assert!(!counted.iter().any(|p| p.ends_with("src/foo/tests/extra.rs")), "test src/foo/tests/extra.rs must be excluded");
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn loc_walks_custom_lib_bin_build_path_and_include() {
        // Case 5: `[lib] path`, `[[bin]] path`, `package.build`, `#[path = "..."] mod`, and `include!`
        // outside `src/` MUST all be walked and counted (previously measured 0 LOC).
        let tmp = temp_test_dir("custom-targets");
        for sub in ["lib", "bins", "scripts", "ext", "gen"] {
            fs::create_dir_all(tmp.join(sub)).unwrap();
        }
        fs::write(
            tmp.join("Cargo.toml"),
            "[package]\nname = \"custom\"\nversion = \"0.0.1\"\nedition = \"2024\"\nbuild = \"scripts/gen.rs\"\n\
             [lib]\npath = \"lib/engine.rs\"\n\
             [[bin]]\nname = \"cli\"\npath = \"bins/cli.rs\"\n",
        )
        .unwrap();
        fs::write(
            tmp.join("lib/engine.rs"),
            "#[path = \"../ext/extra_mod.rs\"]\npub mod extra_mod;\ninclude!(\"../gen/table.rs\");\npub fn core_fn() -> u32 { 1 }\n",
        )
        .unwrap(); // 4 LOC
        fs::write(tmp.join("bins/cli.rs"), "fn main() {\n    println!(\"hi\");\n}\n").unwrap(); // 3 LOC
        fs::write(tmp.join("scripts/gen.rs"), "fn main() {}\n").unwrap(); // 1 LOC
        fs::write(tmp.join("ext/extra_mod.rs"), "pub fn ext() -> u32 {\n    42\n}\n").unwrap(); // 3 LOC
        fs::write(tmp.join("gen/table.rs"), "pub const TBL: [u8; 2] = [1, 2];\n").unwrap(); // 1 LOC

        let (loc, counted) = count_crate_non_test_loc(&tmp).expect("count custom targets");
        assert_eq!(loc, 12, "all 5 non-src files must be counted (4+3+1+3+1=12); counted={counted:?}");
        for suffix in ["lib/engine.rs", "bins/cli.rs", "scripts/gen.rs", "ext/extra_mod.rs", "gen/table.rs"] {
            assert!(counted.iter().any(|p| p.ends_with(suffix)), "missing {suffix} in {counted:?}");
        }
        let _ = fs::remove_dir_all(&tmp);
    }

    // ========================================================================
    // REVIEW-falsepass-4 3.2, 3.4, 3.5 tests
    // ========================================================================

    #[test]
    fn scope_filters_to_profile_reachable_closure_and_budgets_tool_metadata() {
        // 3.2: (a) unreachable M3 crate in `meta.packages` must NOT be dragged into M0 profile;
        //      (b) `--tool-metadata` (`extra_closures`) MUST enter the LOC budget loop.
        let reg = load_repo_budgets();
        let profile = sample_m0_profile();
        let tmp = temp_test_dir("closure-tool");
        let svc_dir = make_valid_test_crate(&tmp, "fpline-service");
        let hydro_dir = make_valid_test_crate(&tmp, "fpline-hydro");
        let xtask_dir = make_valid_test_crate(&tmp, "xtask");
        let lifts = write_empty_lifts(&tmp);
        let adr_dir = tmp.join("docs/adr");
        fs::create_dir_all(&adr_dir).unwrap();

        let mut meta = single_crate_meta("fpline-service", &svc_dir);
        let hydro_id = format!("path+file://{}#fpline-hydro@0.0.1", hydro_dir.display());
        meta.packages.insert(hydro_id.clone(), MetaPackage {
            id: hydro_id.clone(), name: "fpline-hydro".into(), version: "0.0.1".into(), source: None, checksum: None,
            license: None, license_file: None, manifest_path: hydro_dir.join("Cargo.toml").to_string_lossy().into(),
            links: None, has_build_script: false, bin_targets: vec![], dependencies: vec![], declared_features: BTreeMap::new(),
        });
        meta.workspace_members.insert(hydro_id.clone());
        meta.resolve_nodes.insert(hydro_id, ResolveNode { id: format!("path+file://{}#fpline-hydro@0.0.1", hydro_dir.display()), features: vec![], deps: vec![] });

        // Primary M0 evaluation: fpline-hydro is NOT reachable from fpline-service -> must NOT fail M0!
        let r_m0 = evaluate_profile_scope(&meta, &ScopeEvalOptions {
            profile: &profile, invocation: "m0-filtered", registry: &reg, variances: &BTreeMap::new(),
            budget_adrs: &[], adr_dir: &adr_dir, repo_root: &tmp, lifts_path: &lifts,
            budgets_digest: "blake3:t", profiles_digest: "blake3:t", stack_lock_digest: None,
            loc_overrides: None, extra_closures: &[],
        });
        assert_eq!(r_m0.verdict, "PASS", "unreachable fpline-hydro must not break M0: {:?}", r_m0.diagnostics);
        assert!(!r_m0.crates.iter().any(|c| c.crate_name == "fpline-hydro"));

        // Now attach `--tool-metadata` containing `xtask` over its 115% ceiling (9,200 LOC).
        let tool_meta = single_crate_meta("xtask", &xtask_dir);
        let ov = BTreeMap::from([("xtask".to_string(), 10_000)]);
        let r_tool = evaluate_profile_scope(&meta, &ScopeEvalOptions {
            profile: &profile, invocation: "m0-with-tool", registry: &reg, variances: &BTreeMap::new(),
            budget_adrs: &[], adr_dir: &adr_dir, repo_root: &tmp, lifts_path: &lifts,
            budgets_digest: "blake3:t", profiles_digest: "blake3:t", stack_lock_digest: None,
            loc_overrides: Some(&ov), extra_closures: &[("tool", &tool_meta)],
        });
        assert_eq!(r_tool.verdict, "FAIL", "over-budget xtask in --tool-metadata must fail check-scope");
        assert!(
            r_tool.diagnostics.iter().any(|d| d.check == "check-scope::ceiling_exceeded" && d.crate_name == "xtask"),
            "expected ceiling_exceeded for xtask in --tool-metadata, got: {:?}",
            r_tool.diagnostics
        );
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn neg_missing_contract_crate_dir_and_corrupt_lifts_all_fail() {
        // REVIEW-falsepass-4 3.4: all three silent-PASS fallbacks MUST fail with explicit diagnostics.
        let reg = load_repo_budgets();
        let profile = sample_m0_profile();
        let tmp = temp_test_dir("fallbacks");
        let adr_dir = tmp.join("docs/adr");
        fs::create_dir_all(&adr_dir).unwrap();
        let good_lifts = write_empty_lifts(&tmp);

        // 1. Missing CONTRACT.md -> check-scope::contract_missing
        let c_noc = make_valid_test_crate(&tmp, "fpline-units");
        fs::remove_file(c_noc.join("CONTRACT.md")).unwrap();
        let r1 = evaluate_profile_scope(&single_crate_meta("fpline-units", &c_noc), &ScopeEvalOptions {
            profile: &profile, invocation: "no-contract", registry: &reg, variances: &BTreeMap::new(),
            budget_adrs: &[], adr_dir: &adr_dir, repo_root: &tmp, lifts_path: &good_lifts,
            budgets_digest: "blake3:t", profiles_digest: "blake3:t", stack_lock_digest: None,
            loc_overrides: None, extra_closures: &[],
        });
        assert_eq!(r1.verdict, "FAIL");
        assert!(r1.diagnostics.iter().any(|d| d.check == "check-scope::contract_missing" && d.crate_name == "fpline-units"));

        // 2. Missing crate directory -> check-scope::crate_dir_missing
        let missing_dir = tmp.join("does-not-exist/fpline-units");
        let r2 = evaluate_profile_scope(&single_crate_meta("fpline-units", &missing_dir), &ScopeEvalOptions {
            profile: &profile, invocation: "no-dir", registry: &reg, variances: &BTreeMap::new(),
            budget_adrs: &[], adr_dir: &adr_dir, repo_root: &tmp, lifts_path: &good_lifts,
            budgets_digest: "blake3:t", profiles_digest: "blake3:t", stack_lock_digest: None,
            loc_overrides: None, extra_closures: &[],
        });
        assert_eq!(r2.verdict, "FAIL");
        assert!(r2.diagnostics.iter().any(|d| d.check == "check-scope::crate_dir_missing" && d.crate_name == "fpline-units"));

        // 3a. Missing lifts.toml -> check-scope::lifts_load_error
        let c_ok = make_valid_test_crate(&tmp, "fpline-core");
        let r3a = evaluate_profile_scope(&single_crate_meta("fpline-core", &c_ok), &ScopeEvalOptions {
            profile: &profile, invocation: "missing-lifts", registry: &reg, variances: &BTreeMap::new(),
            budget_adrs: &[], adr_dir: &adr_dir, repo_root: &tmp, lifts_path: &tmp.join("missing-lifts.toml"),
            budgets_digest: "blake3:t", profiles_digest: "blake3:t", stack_lock_digest: None,
            loc_overrides: None, extra_closures: &[],
        });
        assert_eq!(r3a.verdict, "FAIL");
        assert!(r3a.diagnostics.iter().any(|d| d.check == "check-scope::lifts_load_error"));

        // 3b. Syntactically corrupt lifts.toml -> check-scope::lifts_load_error
        let bad_lifts = tmp.join("corrupt-lifts.toml");
        fs::write(&bad_lifts, "[[lift]\nsource = \"unterminated\n").unwrap();
        let r3b = evaluate_profile_scope(&single_crate_meta("fpline-core", &c_ok), &ScopeEvalOptions {
            profile: &profile, invocation: "corrupt-lifts", registry: &reg, variances: &BTreeMap::new(),
            budget_adrs: &[], adr_dir: &adr_dir, repo_root: &tmp, lifts_path: &bad_lifts,
            budgets_digest: "blake3:t", profiles_digest: "blake3:t", stack_lock_digest: None,
            loc_overrides: None, extra_closures: &[],
        });
        assert_eq!(r3b.verdict, "FAIL");
        assert!(r3b.diagnostics.iter().any(|d| d.check == "check-scope::lifts_load_error"));
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn neg_unapproved_and_insufficient_adrs_rejected_in_check_scope() {
        // REVIEW-falsepass-4 3.5: proposed BUDGET-AMEND, insufficient proposed_kloc, and
        // rejected/prose-only scope-change ADRs MUST all be rejected by check-scope.
        let reg = load_repo_budgets();
        let profile = sample_m0_profile();
        let tmp = temp_test_dir("adr-strict");
        let cdir = make_valid_test_crate(&tmp, "fpline-units");
        let lifts = write_empty_lifts(&tmp);
        let adr_dir = tmp.join("docs/adr");
        fs::create_dir_all(&adr_dir).unwrap();
        let meta = single_crate_meta("fpline-units", &cdir);

        let proposed_md = "# `BUDGET-AMEND-010`\n- **Record ID:** `BUDGET-AMEND-010`\n- **Status:** `proposed`\n\
                           - **Crate:** `fpline-units`\n- **Current kLOC:** `10.0`\n- **Proposed kLOC:** `11.0`\n\
                           - **Raise-or-Split:** `raise`\n- **Consuming beads affected:** `BD-014`\n\n## Reason\nPending.\n";
        let proposed_adr = parse_budget_amend_adr(proposed_md, Path::new("BUDGET-AMEND-010.md")).unwrap();

        let tiny_md = "# `BUDGET-AMEND-011`\n- **Record ID:** `BUDGET-AMEND-011`\n- **Status:** `approved`\n\
                       - **Crate:** `fpline-units`\n- **Current kLOC:** `10.0`\n- **Proposed kLOC:** `0.1`\n\
                       - **Raise-or-Split:** `raise`\n- **Consuming beads affected:** `BD-014`\n\n## Reason\nToo small.\n";
        let tiny_adr = parse_budget_amend_adr(tiny_md, Path::new("BUDGET-AMEND-011.md")).unwrap();

        let ov_over = BTreeMap::from([("fpline-units".to_string(), 10_500)]);
        for (tag, adrs) in [
            ("proposed", vec![proposed_adr]),
            ("insufficient_kloc", vec![tiny_adr]),
        ] {
            let r = evaluate_profile_scope(&meta, &ScopeEvalOptions {
                profile: &profile, invocation: tag, registry: &reg, variances: &BTreeMap::new(),
                budget_adrs: &adrs, adr_dir: &adr_dir, repo_root: &tmp, lifts_path: &lifts,
                budgets_digest: "blake3:t", profiles_digest: "blake3:t", stack_lock_digest: None,
                loc_overrides: Some(&ov_over), extra_closures: &[],
            });
            assert_eq!(r.verdict, "FAIL", "case {tag} must fail over-budget check");
            assert!(r.diagnostics.iter().any(|d| d.check == "check-scope::over_budget_no_adr"));
            assert_eq!(r.crates[0].budget_amend_adr, None);
        }

        // Prose-only mention of ADR-SCOPE-002 in an unrelated approved file must NOT satisfy class 4.
        fs::write(
            adr_dir.join("ADR-OTHER-999.md"),
            "# ADR-OTHER-999\n- **Status:** `approved`\n\n## Notes\nWe rejected ADR-SCOPE-002 earlier.\n",
        ).unwrap();
        let ov_under = BTreeMap::from([("fpline-units".to_string(), 3_500)]);
        let v4 = parse_variances_toml(
            "[[variance]]\ncrate = \"fpline-units\"\nclass = 4\nevidence = \"removed\"\nscope_change_adr = \"ADR-SCOPE-002\"\n",
        ).unwrap();
        let r_prose = evaluate_profile_scope(&meta, &ScopeEvalOptions {
            profile: &profile, invocation: "prose-only", registry: &reg, variances: &v4,
            budget_adrs: &[], adr_dir: &adr_dir, repo_root: &tmp, lifts_path: &lifts,
            budgets_digest: "blake3:t", profiles_digest: "blake3:t", stack_lock_digest: None,
            loc_overrides: Some(&ov_under), extra_closures: &[],
        });
        assert_eq!(r_prose.verdict, "FAIL");
        assert!(r_prose.diagnostics.iter().any(|d| d.check == "check-scope::removed_scope_requires_adr"));
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn neg_copied_frankensim_in_m0_crate_caught() {
        let reg = load_repo_budgets();
        let tmp = temp_test_dir("copied-fsim");
        let cdir = make_valid_test_crate(&tmp, "fpline-core");
        let lifts = write_empty_lifts(&tmp);
        let adr_dir = tmp.join("docs/adr");
        fs::create_dir_all(&adr_dir).unwrap();
        fs::write(cdir.join("src/lifted_hash.rs"), "//! Provenance: frankensim crates/fs-core/src/hash.rs @ deadbeef; licence Rider\npub fn h() -> u64 { 1 }\n").unwrap();
        let report = evaluate_profile_scope(&single_crate_meta("fpline-core", &cdir), &ScopeEvalOptions {
            profile: &sample_m0_profile(), invocation: "copied-fsim", registry: &reg, variances: &BTreeMap::new(),
            budget_adrs: &[], adr_dir: &adr_dir, repo_root: &tmp, lifts_path: &lifts,
            budgets_digest: "blake3:test", profiles_digest: "blake3:test", stack_lock_digest: None,
            loc_overrides: None, extra_closures: &[],
        });
        assert_eq!(report.verdict, "FAIL");
        assert!(report.diagnostics.iter().any(|d| d.check == "check-scope::frankensim_copied_in_m0_m2" && d.crate_name == "fpline-core"));
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn closure_inspection_records_d12_and_blocks_linked_frankensim() {
        let reg = load_repo_budgets();
        let tmp = temp_test_dir("d12");
        let cdir = make_valid_test_crate(&tmp, "fpline-runtime");
        let lifts = write_empty_lifts(&tmp);
        let adr_dir = tmp.join("docs/adr");
        fs::create_dir_all(&adr_dir).unwrap();
        let mut meta = single_crate_meta("fpline-runtime", &cdir);
        let root_id = meta.resolve_root.clone().unwrap();
        meta.packages.insert("reg#asupersync@0.7.0".into(), MetaPackage {
            id: "reg#asupersync@0.7.0".into(), name: "asupersync".into(), version: "0.7.0".into(),
            source: Some("registry+https://github.com/rust-lang/crates.io-index".into()), checksum: None,
            license: Some("LicenseRef-MIT-With-OpenAI-Anthropic-Rider".into()), license_file: None,
            manifest_path: String::new(), links: None, has_build_script: false, bin_targets: vec![],
            dependencies: vec![], declared_features: BTreeMap::new(),
        });
        meta.resolve_nodes.insert("reg#asupersync@0.7.0".into(), ResolveNode { id: "reg#asupersync@0.7.0".into(), features: vec![], deps: vec![] });
        meta.resolve_nodes.get_mut(&root_id).unwrap().deps.push(ResolveEdge {
            pkg_id: "reg#asupersync@0.7.0".into(), name: "asupersync".into(), kinds: vec![None],
        });
        let profile = sample_m0_profile();
        let empty_var = BTreeMap::new();
        let run_eval = |m: &CargoMetadata, inv: &'static str| {
            evaluate_profile_scope(m, &ScopeEvalOptions {
                profile: &profile, invocation: inv, registry: &reg, variances: &empty_var,
                budget_adrs: &[], adr_dir: &adr_dir, repo_root: &tmp, lifts_path: &lifts,
                budgets_digest: "blake3:test", profiles_digest: "blake3:test", stack_lock_digest: None,
                loc_overrides: None, extra_closures: &[],
            })
        };
        let clean = run_eval(&meta, "d12-clean");
        assert_eq!(clean.verdict, "PASS", "unexpected: {:?}", clean.diagnostics);
        assert!(!clean.closure_inspection.certifies_rider_free);
        assert!(clean.closure_inspection.covered_dependencies.iter().any(|c| c.name == "asupersync"));

        meta.packages.insert("git#fs-matdb@0.1.0".into(), MetaPackage {
            id: "git#fs-matdb@0.1.0".into(), name: "fs-matdb".into(), version: "0.1.0".into(),
            source: Some("git+https://github.com/Dicklesworthstone/frankensim?rev=0123456789abcdef0123456789abcdef01234567".into()),
            checksum: None, license: None, license_file: None, manifest_path: String::new(),
            links: None, has_build_script: false, bin_targets: vec![], dependencies: vec![], declared_features: BTreeMap::new(),
        });
        meta.resolve_nodes.insert("git#fs-matdb@0.1.0".into(), ResolveNode { id: "git#fs-matdb@0.1.0".into(), features: vec![], deps: vec![] });
        meta.resolve_nodes.get_mut(&root_id).unwrap().deps.push(ResolveEdge {
            pkg_id: "git#fs-matdb@0.1.0".into(), name: "fs_matdb".into(), kinds: vec![None],
        });
        let bad = run_eval(&meta, "d12-fsim");
        assert_eq!(bad.verdict, "FAIL");
        assert!(bad.diagnostics.iter().any(|d| d.check == "check-scope::frankensim_linked_in_m0_m2"));
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn prop_registry_order_invariance_scope_and_honest_xtask_count() {
        let reg = load_repo_budgets();
        let mut reg_rev = reg.clone();
        reg_rev.crates.reverse();
        let profile = sample_m0_profile();
        let tmp = temp_test_dir("order-xtask");
        let cdir = make_valid_test_crate(&tmp, "fpline-units");
        let lifts = write_empty_lifts(&tmp);
        let adr_dir = tmp.join("docs/adr");
        fs::create_dir_all(&adr_dir).unwrap();
        let meta = single_crate_meta("fpline-units", &cdir);
        let ov = BTreeMap::from([("fpline-units".to_string(), 8_500)]);
        let r1 = evaluate_profile_scope(&meta, &ScopeEvalOptions {
            profile: &profile, invocation: "ord", registry: &reg, variances: &BTreeMap::new(), budget_adrs: &[],
            adr_dir: &adr_dir, repo_root: &tmp, lifts_path: &lifts, budgets_digest: "blake3:t",
            profiles_digest: "blake3:t", stack_lock_digest: None, loc_overrides: Some(&ov), extra_closures: &[],
        });
        let r2 = evaluate_profile_scope(&meta, &ScopeEvalOptions {
            profile: &profile, invocation: "ord", registry: &reg_rev, variances: &BTreeMap::new(), budget_adrs: &[],
            adr_dir: &adr_dir, repo_root: &tmp, lifts_path: &lifts, budgets_digest: "blake3:t",
            profiles_digest: "blake3:t", stack_lock_digest: None, loc_overrides: Some(&ov), extra_closures: &[],
        });
        assert_eq!(r1.to_json_value().to_canonical_json(), r2.to_json_value().to_canonical_json());
        let _ = fs::remove_dir_all(&tmp);

        // REVIEW-falsepass-4 3.2 + msg 40663: Honest count AND independent budget-verdict
        // oracle for live `xtask` against live `registries/budgets.toml` and `docs/adr`.
        // Tests verify the checker is correct (without hardcoding BLOCK); CI's live gate
        // enforces repo compliance.
        let xtask_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
        let repo_root = xtask_dir.parent().expect("repo root");
        let (xtask_loc, files) = count_crate_non_test_loc(xtask_dir).expect("count live xtask");
        assert!(xtask_loc > 0 && !files.is_empty());

        // Independently parse `xtask`'s `kloc_target` directly from `registries/budgets.toml`.
        let budgets_raw = fs::read_to_string(repo_root.join("registries/budgets.toml"))
            .expect("read live registries/budgets.toml");
        let mut expected_kloc: Option<f64> = None;
        for block in budgets_raw.split("[[crate]]").skip(1) {
            let mut is_xtask = false;
            let mut kloc = None;
            for line in block.lines() {
                let t = line.trim();
                if t == r#"crate = "xtask""# {
                    is_xtask = true;
                } else if let Some(rest) = t.strip_prefix("kloc_target")
                    && let Some((_, val)) = rest.split_once('=')
                {
                    kloc = val.trim().parse::<f64>().ok();
                }
            }
            if is_xtask {
                expected_kloc = kloc;
                break;
            }
        }
        let expected_gov_loc = (expected_kloc.expect("xtask kloc_target in budgets.toml") * 1000.0).round() as u64;

        // Independently scan `docs/adr/BUDGET-AMEND*.md` for any approved/accepted covering ADR.
        let mut has_accepted_covering_amend = false;
        let adr_dir_live = repo_root.join("docs/adr");
        if let Ok(entries) = fs::read_dir(&adr_dir_live) {
            for ent in entries.flatten() {
                let p = ent.path();
                let fname = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
                if !fname.starts_with("BUDGET-AMEND")
                    || !fname.ends_with(".md")
                    || fname.eq_ignore_ascii_case("BUDGET-AMEND-template.md")
                {
                    continue;
                }
                let Ok(body) = fs::read_to_string(&p) else { continue };
                let mut adr_crate = String::new();
                let mut adr_status = String::new();
                let mut adr_proposed: Option<f64> = None;
                for raw in body.lines() {
                    let t = raw.trim().trim_start_matches('-').trim();
                    let lower = t.to_ascii_lowercase();
                    if (lower.starts_with("**crate:**") || lower.starts_with("crate:"))
                        && let Some((_, v)) = t.split_once(':')
                    {
                        adr_crate = v.replace(['`', '*'], "").trim().to_string();
                    } else if (lower.starts_with("**status:**") || lower.starts_with("status:"))
                        && let Some((_, v)) = t.split_once(':')
                    {
                        adr_status = v.replace(['`', '*'], "").trim().to_ascii_lowercase();
                    } else if (lower.starts_with("**proposed kloc:**") || lower.starts_with("proposed kloc:"))
                        && let Some((_, v)) = t.split_once(':')
                    {
                        let clean = v.replace(['`', '*'], "");
                        adr_proposed = clean.split_whitespace().next().and_then(|s| s.parse::<f64>().ok());
                    }
                }
                let status_approved = (adr_status.starts_with("approved") || adr_status.starts_with("accepted"))
                    && !["proposed", "rejected", "superseded", "draft", "candidate", "pending", "denied", "not", "revoked"]
                        .iter()
                        .any(|bad| adr_status.contains(bad));
                let covers = adr_proposed.is_some_and(|pk| {
                    let p_loc = (pk * 1000.0).round() as u64;
                    pk > 0.0 && p_loc >= xtask_loc && p_loc > expected_gov_loc
                });
                if adr_crate == "xtask" && status_approved && covers {
                    has_accepted_covering_amend = true;
                }
            }
        }

        // Independent threshold & verdict derivation (0.8x warn, 1.0x ADR gate, 1.15x hard ceiling).
        let (lhs, gov) = (u128::from(xtask_loc) * 100, u128::from(expected_gov_loc));
        let (expected_threshold, expected_verdict) = if expected_gov_loc == 0 || lhs >= gov * 115 {
            (ThresholdVerdict::BlockCeiling, "FAIL")
        } else if lhs >= gov * 100 {
            if has_accepted_covering_amend {
                (ThresholdVerdict::PassAmended, "PASS")
            } else {
                (ThresholdVerdict::FailNoAdr, "FAIL")
            }
        } else if lhs >= gov * 80 {
            (ThresholdVerdict::Warn, "PASS")
        } else {
            (ThresholdVerdict::Pass, "PASS")
        };

        let live_adrs = load_budget_amend_adrs(&adr_dir_live);
        let xtask_meta = single_crate_meta("xtask", xtask_dir);
        let live_report = evaluate_profile_scope(&xtask_meta, &ScopeEvalOptions {
            profile: &profile,
            invocation: "live-xtask-budget-check",
            registry: &reg,
            variances: &BTreeMap::new(),
            budget_adrs: &live_adrs,
            adr_dir: &adr_dir_live,
            repo_root,
            lifts_path: &repo_root.join("registries/lifts.toml"),
            budgets_digest: "blake3:live",
            profiles_digest: "blake3:live",
            stack_lock_digest: None,
            loc_overrides: None,
            extra_closures: &[],
        });
        let usage = live_report
            .crates
            .iter()
            .find(|c| c.crate_name == "xtask")
            .expect("xtask usage row");
        assert_eq!(usage.non_test_loc, xtask_loc);
        assert_eq!(usage.governing_budget_loc, expected_gov_loc);
        assert_eq!(usage.threshold, expected_threshold);
        assert_eq!(
            live_report.verdict,
            expected_verdict,
            "live xtask verdict mismatch: measured={} gov={} expected_threshold={} diags={:?}",
            usage.non_test_loc,
            usage.governing_budget_loc,
            expected_threshold.as_str(),
            live_report.diagnostics
        );
        let loc_str = xtask_loc.to_string();
        match expected_threshold {
            ThresholdVerdict::BlockCeiling => assert!(
                live_report.diagnostics.iter().any(|d| d.severity == "FAIL"
                    && d.check == "check-scope::ceiling_exceeded"
                    && d.crate_name == "xtask"
                    && d.message.contains(&loc_str)),
                "expected check-scope::ceiling_exceeded diagnostic citing xtask and {loc_str}, got {:?}",
                live_report.diagnostics
            ),
            ThresholdVerdict::FailNoAdr => assert!(
                live_report.diagnostics.iter().any(|d| d.severity == "FAIL"
                    && d.check == "check-scope::over_budget_no_adr"
                    && d.crate_name == "xtask"
                    && d.message.contains(&loc_str)),
                "expected check-scope::over_budget_no_adr diagnostic citing xtask and {loc_str}, got {:?}",
                live_report.diagnostics
            ),
            ThresholdVerdict::Warn => assert!(
                live_report.diagnostics.iter().any(|d| d.severity == "WARN"
                    && d.check == "check-scope::warning_threshold_80pct"
                    && d.crate_name == "xtask"),
                "expected check-scope::warning_threshold_80pct diagnostic for xtask, got {:?}",
                live_report.diagnostics
            ),
            ThresholdVerdict::Pass | ThresholdVerdict::PassAmended => {}
        }
    }
}
