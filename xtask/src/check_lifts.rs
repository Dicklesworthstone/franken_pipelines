#![forbid(unsafe_code)]

//! BD-006: `xtask check-lifts` over `registries/lifts.toml` (schema_version = 2, §41.7, L-6, INV-SUB-22).
//!
//! Verifies `[[lift]]` and `[[analogue]]` rows bidirectionally against `//! Provenance:`
//! target file headers, 40-hex commit SHAs, 64-hex `sha256_at_lift` digests, guard test
//! existence, and the M0–M2 zero-frankensim-lift boundary (B7 D-12 / L2-01).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::process::ExitCode;

use crate::check_budgets::blake3_hex;
use crate::check_scaffold::toml_lite;

pub const EXPECTED_LIFTS_SCHEMA: i64 = 2;

/// Forbidden M0–M2 lift sources that use rider-free implementations (L-6, §41.7).
const NO_LIFT_ROW_SOURCES: &[&str] = &["fs-blake3", "fs-math"];

// ---------------------------------------------------------------------------
// Pure-Rust std-only SHA-256 (FIPS 180-4) for `sha256_at_lift` verification
// ---------------------------------------------------------------------------

const SHA256_K: [u32; 64] = [
    0x428a_2f98, 0x7137_4491, 0xb5c0_fbcf, 0xe9b5_dba5, 0x3956_c25b, 0x59f1_11f1, 0x923f_82a4, 0xab1c_5ed5,
    0xd807_aa98, 0x1283_5b01, 0x2431_85be, 0x550c_7dc3, 0x72be_5d74, 0x80de_b1fe, 0x9bdc_06a7, 0xc19b_f174,
    0xe49b_69c1, 0xefbe_4786, 0x0fc1_9dc6, 0x240c_a1cc, 0x2de9_2c6f, 0x4a74_84aa, 0x5cb0_a9dc, 0x76f9_88da,
    0x983e_5152, 0xa831_c66d, 0xb003_27c8, 0xbf59_7fc7, 0xc6e0_0bf3, 0xd5a7_9147, 0x06ca_6351, 0x1429_2967,
    0x27b7_0a85, 0x2e1b_2138, 0x4d2c_6dfc, 0x5338_0d13, 0x650a_7354, 0x766a_0abb, 0x81c2_c92e, 0x9272_2c85,
    0xa2bf_e8a1, 0xa81a_664b, 0xc24b_8b70, 0xc76c_51a3, 0xd192_e819, 0xd699_0624, 0xf40e_3585, 0x106a_a070,
    0x19a4_c116, 0x1e37_6c08, 0x2748_774c, 0x34b0_bcb5, 0x391c_0cb3, 0x4ed8_aa4a, 0x5b9c_ca4f, 0x682e_6ff3,
    0x748f_82ee, 0x78a5_636f, 0x84c8_7814, 0x8cc7_0208, 0x90be_fffa, 0xa450_6ceb, 0xbef9_a3f7, 0xc671_78f2,
];

/// Computes standard SHA-256 digest of `data` as 64 lowercase hex characters.
pub fn sha256_hex(data: &[u8]) -> String {
    let mut h: [u32; 8] = [
        0x6a09_e667, 0xbb67_ae85, 0x3c6e_f372, 0xa54f_f53a,
        0x510e_527f, 0x9b05_688c, 0x1f83_d9ab, 0x5be0_cd19,
    ];
    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut padded = Vec::with_capacity(data.len() + 72);
    padded.extend_from_slice(data);
    padded.push(0x80);
    while (padded.len() % 64) != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in padded.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            let b = i * 4;
            w[i] = u32::from_be_bytes([chunk[b], chunk[b + 1], chunk[b + 2], chunk[b + 3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh.wrapping_add(s1).wrapping_add(ch).wrapping_add(SHA256_K[i]).wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        for (slot, delta) in h.iter_mut().zip([a, b, c, d, e, f, g, hh]) {
            *slot = slot.wrapping_add(delta);
        }
    }

    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(64);
    for word in h {
        for byte in word.to_be_bytes() {
            out.push(HEX[(byte >> 4) as usize] as char);
            out.push(HEX[(byte & 0x0f) as usize] as char);
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Schema-2 lifts.toml model & parser (§41.7)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LiftRow {
    pub source: String,
    pub commit: String,
    pub sha256_at_lift: String,
    pub licence: String,
    pub target: String,
    pub guard_test: String,
    pub retirement_evidence: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnalogueRow {
    pub target: String,
    pub upstream: String,
    pub note: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LiftsRegistry {
    pub schema_version: i64,
    pub lifts: Vec<LiftRow>,
    pub analogues: Vec<AnalogueRow>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProvenanceHeader {
    pub origin: String,
    pub source: String,
    pub commit: String,
    pub licence: String,
    pub changes: String,
    pub left_out: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LiftDiagnostic {
    pub code: &'static str,
    pub subject: String,
    pub message: String,
}

impl fmt::Display for LiftDiagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} ({}): {}", self.code, self.subject, self.message)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LiftsReport {
    pub schema_version: i64,
    pub lift_count: usize,
    pub analogue_count: usize,
    pub scanned_rs_files: usize,
    pub lifts_digest: String,
    pub diagnostics: Vec<LiftDiagnostic>,
}

impl LiftsReport {
    pub fn passed(&self) -> bool {
        self.diagnostics.is_empty()
    }
}

fn is_lower_hex_len(s: &str, len: usize) -> bool {
    s.len() == len && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

fn is_safe_rel_path(s: &str) -> bool {
    let p = Path::new(s);
    !s.trim().is_empty()
        && !p.is_absolute()
        && p.components().all(|c| matches!(c, Component::Normal(_) | Component::CurDir))
}

fn req_str(tbl: &BTreeMap<String, toml_lite::Value>, key: &str, ctx: &str) -> Result<String, String> {
    tbl.get(key)
        .and_then(toml_lite::Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .map(str::to_owned)
        .ok_or_else(|| format!("{ctx}: missing or empty string field `{key}`"))
}

/// Parses and validates a schema-2 `registries/lifts.toml` string.
pub fn parse_lifts_str(text: &str) -> Result<LiftsRegistry, Vec<LiftDiagnostic>> {
    let doc = toml_lite::parse(text).map_err(|e| {
        vec![LiftDiagnostic {
            code: "lifts_parse_error",
            subject: "lifts.toml".to_owned(),
            message: e,
        }]
    })?;

    let mut diags = Vec::new();
    for key in doc.root.keys() {
        if !matches!(key.as_str(), "schema_version" | "lift" | "analogue") {
            diags.push(LiftDiagnostic {
                code: "lifts_unexpected_key",
                subject: key.clone(),
                message: format!("unexpected top-level key `{key}` in lifts.toml"),
            });
        }
    }

    let schema_version = match doc.root.get("schema_version").and_then(toml_lite::Value::as_i64) {
        Some(v) if v == EXPECTED_LIFTS_SCHEMA => v,
        Some(other) => {
            diags.push(LiftDiagnostic {
                code: "lifts_bad_schema",
                subject: "schema_version".to_owned(),
                message: format!("expected `schema_version = {EXPECTED_LIFTS_SCHEMA}`, got {other}"),
            });
            other
        }
        None => {
            diags.push(LiftDiagnostic {
                code: "lifts_bad_schema",
                subject: "schema_version".to_owned(),
                message: format!("missing required `schema_version = {EXPECTED_LIFTS_SCHEMA}`"),
            });
            0
        }
    };

    let mut lifts = Vec::new();
    let mut seen_targets = BTreeSet::new();
    if let Some(lift_val) = doc.root.get("lift") {
        let Some(arr) = lift_val.as_array() else {
            diags.push(LiftDiagnostic {
                code: "lifts_schema_error",
                subject: "lift".to_owned(),
                message: "`lift` must be an array of tables (`[[lift]]`)".to_owned(),
            });
            return Err(diags);
        };
        for (idx, item) in arr.iter().enumerate() {
            let ctx = format!("[[lift]][{idx}]");
            let Some(tbl) = item.as_table() else {
                diags.push(LiftDiagnostic {
                    code: "lifts_schema_error",
                    subject: ctx,
                    message: "entry must be a table".to_owned(),
                });
                continue;
            };
            for key in tbl.keys() {
                if !matches!(
                    key.as_str(),
                    "source" | "commit" | "sha256_at_lift" | "licence" | "target" | "guard_test" | "retirement_evidence"
                ) {
                    diags.push(LiftDiagnostic {
                        code: "lifts_unexpected_key",
                        subject: format!("{ctx}.{key}"),
                        message: format!("unexpected key `{key}` in [[lift]]"),
                    });
                }
            }
            let target = match req_str(tbl, "target", &ctx) {
                Ok(t) => {
                    if !is_safe_rel_path(&t) {
                        diags.push(LiftDiagnostic {
                            code: "lifts_unsafe_path",
                            subject: t.clone(),
                            message: "`target` must be a clean relative path without `..`".to_owned(),
                        });
                    }
                    if !seen_targets.insert(t.clone()) {
                        diags.push(LiftDiagnostic {
                            code: "lifts_duplicate_target",
                            subject: t.clone(),
                            message: format!("duplicate [[lift]] row for target `{t}`"),
                        });
                    }
                    t
                }
                Err(m) => {
                    diags.push(LiftDiagnostic { code: "lifts_schema_error", subject: ctx.clone(), message: m });
                    String::new()
                }
            };
            let label = if target.is_empty() { ctx.clone() } else { target.clone() };
            let source = match req_str(tbl, "source", &label) {
                Ok(s) => s,
                Err(m) => { diags.push(LiftDiagnostic { code: "lifts_schema_error", subject: label.clone(), message: m }); String::new() }
            };
            let commit = match req_str(tbl, "commit", &label) {
                Ok(c) => {
                    if !is_lower_hex_len(&c, 40) {
                        diags.push(LiftDiagnostic {
                            code: "bad_commit",
                            subject: label.clone(),
                            message: format!("`commit` `{c}` must be exactly 40 lowercase hex characters (got {} chars)", c.len()),
                        });
                    }
                    c
                }
                Err(m) => { diags.push(LiftDiagnostic { code: "lifts_schema_error", subject: label.clone(), message: m }); String::new() }
            };
            let sha256_at_lift = match req_str(tbl, "sha256_at_lift", &label) {
                Ok(h) => {
                    if !is_lower_hex_len(&h, 64) {
                        diags.push(LiftDiagnostic {
                            code: "bad_sha256",
                            subject: label.clone(),
                            message: format!("`sha256_at_lift` `{h}` must be exactly 64 lowercase hex characters"),
                        });
                    }
                    h
                }
                Err(m) => { diags.push(LiftDiagnostic { code: "lifts_schema_error", subject: label.clone(), message: m }); String::new() }
            };
            let licence = match req_str(tbl, "licence", &label) {
                Ok(l) => l,
                Err(m) => { diags.push(LiftDiagnostic { code: "lifts_schema_error", subject: label.clone(), message: m }); String::new() }
            };
            let guard_test = match req_str(tbl, "guard_test", &label) {
                Ok(g) => g,
                Err(m) => { diags.push(LiftDiagnostic { code: "lifts_schema_error", subject: label.clone(), message: m }); String::new() }
            };
            let retirement_evidence = match tbl.get("retirement_evidence") {
                None => None,
                Some(v) => match v.as_str().filter(|s| !s.trim().is_empty()) {
                    Some(s) => Some(s.to_owned()),
                    None => {
                        diags.push(LiftDiagnostic {
                            code: "lifts_schema_error",
                            subject: label.clone(),
                            message: "`retirement_evidence` must be a non-empty string when present".to_owned(),
                        });
                        None
                    }
                },
            };
            lifts.push(LiftRow {
                source, commit, sha256_at_lift, licence, target, guard_test, retirement_evidence,
            });
        }
    }

    let mut analogues = Vec::new();
    let mut seen_analogues = BTreeSet::new();
    if let Some(an_val) = doc.root.get("analogue") {
        let Some(arr) = an_val.as_array() else {
            diags.push(LiftDiagnostic {
                code: "lifts_schema_error",
                subject: "analogue".to_owned(),
                message: "`analogue` must be an array of tables (`[[analogue]]`)".to_owned(),
            });
            return Err(diags);
        };
        for (idx, item) in arr.iter().enumerate() {
            let ctx = format!("[[analogue]][{idx}]");
            let Some(tbl) = item.as_table() else {
                diags.push(LiftDiagnostic { code: "lifts_schema_error", subject: ctx, message: "entry must be a table".to_owned() });
                continue;
            };
            let target = match req_str(tbl, "target", &ctx) {
                Ok(t) => {
                    if !is_safe_rel_path(&t) {
                        diags.push(LiftDiagnostic { code: "lifts_unsafe_path", subject: t.clone(), message: "unsafe analogue target path".to_owned() });
                    }
                    if seen_targets.contains(&t) {
                        diags.push(LiftDiagnostic { code: "lifts_analogue_conflict", subject: t.clone(), message: "target cannot appear in both [[lift]] and [[analogue]]".to_owned() });
                    }
                    if !seen_analogues.insert(t.clone()) {
                        diags.push(LiftDiagnostic { code: "lifts_duplicate_analogue", subject: t.clone(), message: "duplicate [[analogue]] target".to_owned() });
                    }
                    t
                }
                Err(m) => { diags.push(LiftDiagnostic { code: "lifts_schema_error", subject: ctx.clone(), message: m }); String::new() }
            };
            let upstream = match req_str(tbl, "upstream", &ctx) {
                Ok(u) => u,
                Err(m) => { diags.push(LiftDiagnostic { code: "lifts_schema_error", subject: ctx.clone(), message: m }); String::new() }
            };
            let note = match req_str(tbl, "note", &ctx) {
                Ok(n) => n,
                Err(m) => { diags.push(LiftDiagnostic { code: "lifts_schema_error", subject: ctx.clone(), message: m }); String::new() }
            };
            analogues.push(AnalogueRow { target, upstream, note });
        }
    }

    diags.sort_by(|a, b| (a.code, &a.subject, &a.message).cmp(&(b.code, &b.subject, &b.message)));
    if !diags.is_empty() {
        return Err(diags);
    }
    Ok(LiftsRegistry { schema_version, lifts, analogues })
}

/// Parses line 1 of a lifted file:
/// `//! Provenance: frankensim <source> @ <commit>; licence <licence>; Changes: <...>; Left out: <...>`
pub fn parse_provenance_header(first_line: &str) -> Result<ProvenanceHeader, String> {
    let line = first_line.trim_end_matches('\r').trim();
    let body = line
        .strip_prefix("//! Provenance:")
        .ok_or_else(|| "line 1 does not start with `//! Provenance:`".to_string())?
        .trim();

    let parts: Vec<&str> = body.split(';').map(str::trim).collect();
    if parts.len() != 4 {
        return Err(format!(
            "expected 4 semicolon-separated clauses (`<origin> <source> @ <commit>; licence <lic>; Changes: ...; Left out: ...`), got {}",
            parts.len()
        ));
    }

    let (src_part, commit_raw) = parts[0]
        .split_once(" @ ")
        .ok_or_else(|| "first provenance clause missing ` @ <commit>`".to_string())?;
    let (origin, source) = src_part
        .trim()
        .split_once(' ')
        .ok_or_else(|| "first provenance clause must begin with `<origin> <source>`".to_string())?;
    let commit = commit_raw.trim();
    if !is_lower_hex_len(commit, 40) {
        return Err(format!("header commit `{commit}` must be 40 lowercase hex characters"));
    }

    let licence = parts[1]
        .strip_prefix("licence ")
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "second provenance clause must start with `licence <id>`".to_string())?;
    let changes = parts[2]
        .strip_prefix("Changes:")
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "third provenance clause must start with `Changes:`".to_string())?;
    let left_out = parts[3]
        .strip_prefix("Left out:")
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "fourth provenance clause must start with `Left out:`".to_string())?;

    Ok(ProvenanceHeader {
        origin: origin.trim().to_owned(),
        source: source.trim().to_owned(),
        commit: commit.to_owned(),
        licence: licence.to_owned(),
        changes: changes.to_owned(),
        left_out: left_out.to_owned(),
    })
}

fn collect_rs_files(root: &Path, dir: &Path, out: &mut Vec<String>) {
    let Ok(entries) = fs::read_dir(dir) else { return; };
    let mut paths: Vec<PathBuf> = entries.filter_map(|e| e.ok().map(|x| x.path())).collect();
    paths.sort();
    for p in paths {
        let Some(name) = p.file_name().and_then(|n| n.to_str()) else { continue; };
        if p.is_dir() {
            if matches!(name, "target" | ".git" | "data" | "planning") {
                continue;
            }
            collect_rs_files(root, &p, out);
        } else if p.extension().and_then(|e| e.to_str()) == Some("rs") {
            if let Ok(rel) = p.strip_prefix(root) {
                let norm = rel.to_string_lossy().replace('\\', "/");
                out.push(norm);
            }
        }
    }
}

fn guard_test_fn_name(guard_test: &str) -> &str {
    guard_test.rsplit("::").next().unwrap_or(guard_test).trim()
}

fn crate_has_guard_test(root: &Path, target_rel: &str, guard_test: &str) -> bool {
    let fn_name = guard_test_fn_name(guard_test);
    if fn_name.is_empty() {
        return false;
    }
    let needle = format!("fn {fn_name}(");
    let target_abs = root.join(target_rel);
    if let Ok(content) = fs::read_to_string(&target_abs) {
        if content.contains(&needle) {
            return true;
        }
    }
    // Also search sibling `.rs` files in the same crate directory (e.g. `crates/<crate>/`).
    let mut comps = Path::new(target_rel).components();
    let crate_dir = match (comps.next(), comps.next()) {
        (Some(Component::Normal(top)), Some(Component::Normal(c))) if top == "crates" || top == "satellites" => {
            root.join(top).join(c)
        }
        (Some(Component::Normal(top)), _) => root.join(top),
        _ => return false,
    };
    let mut rs_files = Vec::new();
    collect_rs_files(root, &crate_dir, &mut rs_files);
    rs_files.iter().any(|rel| {
        fs::read_to_string(root.join(rel))
            .map(|c| c.contains(&needle))
            .unwrap_or(false)
    })
}

/// Runs bidirectional `check-lifts` verification over `root` and `lifts`.
pub fn check_workspace_lifts(
    root: &Path,
    lifts: &LiftsRegistry,
    lifts_digest: String,
    upstream_root: Option<&Path>,
    enforce_m0_zero_lifts: bool,
) -> LiftsReport {
    let mut diags = Vec::new();

    // 1. M0–M2 zero-frankensim-lift policy (D-12, L2-01, L-6)
    if enforce_m0_zero_lifts && !lifts.lifts.is_empty() {
        diags.push(LiftDiagnostic {
            code: "m0_frankensim_lift_forbidden",
            subject: "registries/lifts.toml".to_owned(),
            message: format!(
                "M0–M2 closure must declare 0 frankensim lifts (D-12 / L2-01), found {}",
                lifts.lifts.len()
            ),
        });
    }
    for row in &lifts.lifts {
        for forbidden_src in NO_LIFT_ROW_SOURCES {
            if row.source.contains(forbidden_src) {
                diags.push(LiftDiagnostic {
                    code: "forbidden_m0_lift_source",
                    subject: row.target.clone(),
                    message: format!(
                        "source `{}` must not carry a lifts.toml row in M0–M2 (L-6: rider-free core hash/det used)",
                        row.source
                    ),
                });
            }
        }
    }

    // Index lift rows by target path in a BTreeMap so verification is 100% order-independent.
    let by_target: BTreeMap<&str, &LiftRow> = lifts.lifts.iter().map(|r| (r.target.as_str(), r)).collect();

    // 2. Row -> target file checks (orphan row, header mismatch, guard test, upstream sha256)
    for (target, row) in &by_target {
        let abs = root.join(target);
        let content = match fs::read_to_string(&abs) {
            Ok(c) => c,
            Err(_) => {
                diags.push(LiftDiagnostic {
                    code: "orphan_lift_row",
                    subject: (*target).to_owned(),
                    message: format!("[[lift]] target `{target}` does not exist on disk"),
                });
                continue;
            }
        };
        let first_line = content.lines().next().unwrap_or("");
        if !first_line.trim_start().starts_with("//! Provenance:") {
            diags.push(LiftDiagnostic {
                code: "orphan_lift_row",
                subject: (*target).to_owned(),
                message: format!("[[lift]] target `{target}` lacks required line-1 `//! Provenance:` header"),
            });
            continue;
        }
        match parse_provenance_header(first_line) {
            Ok(hdr) => {
                if hdr.source != row.source {
                    diags.push(LiftDiagnostic {
                        code: "mismatched_lift_header",
                        subject: (*target).to_owned(),
                        message: format!(
                            "Provenance header source `{}` disagrees with [[lift]] row source `{}`",
                            hdr.source, row.source
                        ),
                    });
                }
                if hdr.commit != row.commit {
                    diags.push(LiftDiagnostic {
                        code: "mismatched_lift_header",
                        subject: (*target).to_owned(),
                        message: format!(
                            "Provenance header commit `{}` disagrees with [[lift]] row commit `{}`",
                            hdr.commit, row.commit
                        ),
                    });
                }
                if hdr.licence != row.licence {
                    diags.push(LiftDiagnostic {
                        code: "mismatched_lift_header",
                        subject: (*target).to_owned(),
                        message: format!(
                            "Provenance header licence `{}` disagrees with [[lift]] row licence `{}`",
                            hdr.licence, row.licence
                        ),
                    });
                }
            }
            Err(e) => {
                diags.push(LiftDiagnostic {
                    code: "malformed_lift_header",
                    subject: (*target).to_owned(),
                    message: e,
                });
            }
        }

        // Guard test existence check
        if !crate_has_guard_test(root, target, &row.guard_test) {
            diags.push(LiftDiagnostic {
                code: "missing_guard_test",
                subject: (*target).to_owned(),
                message: format!(
                    "guard_test `{}` (fn `{}`) not found in target crate",
                    row.guard_test,
                    guard_test_fn_name(&row.guard_test)
                ),
            });
        }

        // Optional upstream SHA-256 verification (`sha256_at_lift`)
        if let Some(up_root) = upstream_root {
            if !is_safe_rel_path(&row.source) {
                diags.push(LiftDiagnostic {
                    code: "lifts_unsafe_path",
                    subject: row.source.clone(),
                    message: "unsafe upstream source path".to_owned(),
                });
            } else {
                let up_abs = up_root.join(&row.source);
                match fs::read(&up_abs) {
                    Ok(bytes) => {
                        let actual_sha = sha256_hex(&bytes);
                        if actual_sha != row.sha256_at_lift {
                            diags.push(LiftDiagnostic {
                                code: "sha256_drift",
                                subject: (*target).to_owned(),
                                message: format!(
                                    "upstream `{}` sha256 `{actual_sha}` disagrees with `sha256_at_lift` `{}`",
                                    row.source, row.sha256_at_lift
                                ),
                            });
                        }
                    }
                    Err(e) => diags.push(LiftDiagnostic {
                        code: "upstream_source_missing",
                        subject: row.source.clone(),
                        message: format!("failed to read upstream `{}`: {e}", up_abs.display()),
                    }),
                }
            }
        }
    }

    // 3. Check analogue target existence
    for an in &lifts.analogues {
        if !root.join(&an.target).is_file() {
            diags.push(LiftDiagnostic {
                code: "orphan_analogue_row",
                subject: an.target.clone(),
                message: format!("[[analogue]] target `{}` does not exist on disk", an.target),
            });
        }
    }

    // 4. File -> row reverse scan (missing_lift_row): scan crates/, satellites/, xtask/src/
    let mut rs_files = Vec::new();
    for subdir in ["crates", "satellites", "xtask/src"] {
        let dir = root.join(subdir);
        if dir.is_dir() {
            collect_rs_files(root, &dir, &mut rs_files);
        }
    }
    rs_files.sort();
    rs_files.dedup();

    for rel in &rs_files {
        if let Ok(content) = fs::read_to_string(root.join(rel)) {
            let first_line = content.lines().next().unwrap_or("");
            if first_line.trim_start().starts_with("//! Provenance:") && !by_target.contains_key(rel.as_str()) {
                diags.push(LiftDiagnostic {
                    code: "missing_lift_row",
                    subject: rel.clone(),
                    message: format!("file `{rel}` carries a `//! Provenance:` header with no matching [[lift]] row in lifts.toml (L-6)"),
                });
            }
        }
    }

    diags.sort_by(|a, b| (a.code, &a.subject, &a.message).cmp(&(b.code, &b.subject, &b.message)));

    LiftsReport {
        schema_version: lifts.schema_version,
        lift_count: lifts.lifts.len(),
        analogue_count: lifts.analogues.len(),
        scanned_rs_files: rs_files.len(),
        lifts_digest,
        diagnostics: diags,
    }
}

fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn next_arg(args: &[String], i: &mut usize, flag: &str) -> Result<PathBuf, ExitCode> {
    *i += 1;
    args.get(*i).map(PathBuf::from).ok_or_else(|| {
        eprintln!("check-lifts: {flag} requires a path");
        ExitCode::from(2)
    })
}

pub fn run(args: &[String]) -> ExitCode {
    let mut root = PathBuf::from(".");
    let mut lifts_path = PathBuf::from("registries/lifts.toml");
    let mut upstream_root: Option<PathBuf> = None;
    let mut enforce_m0_zero = true;
    let mut json_out = false;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--root" => match next_arg(args, &mut i, "--root") { Ok(p) => root = p, Err(c) => return c },
            "--lifts" => match next_arg(args, &mut i, "--lifts") { Ok(p) => lifts_path = p, Err(c) => return c },
            "--upstream" => match next_arg(args, &mut i, "--upstream") { Ok(p) => upstream_root = Some(p), Err(c) => return c },
            "--allow-lifts" => enforce_m0_zero = false,
            "--json" => json_out = true,
            "-h" | "--help" => {
                eprintln!("Usage: cargo run -p xtask -- check-lifts [--root <dir>] [--lifts <p>] [--upstream <dir>] [--allow-lifts] [--json]");
                return ExitCode::SUCCESS;
            }
            other => {
                eprintln!("check-lifts: unknown argument `{other}`");
                return ExitCode::from(2);
            }
        }
        i += 1;
    }

    let bytes = match fs::read(&lifts_path) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("FAIL check-lifts: failed to read `{}`: {e}", lifts_path.display());
            return ExitCode::from(1);
        }
    };
    let lifts_digest = format!("blake3:{}", blake3_hex(&bytes));
    let text = match String::from_utf8(bytes) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("FAIL check-lifts: `{}` is not valid UTF-8: {e}", lifts_path.display());
            return ExitCode::from(1);
        }
    };
    let lifts = match parse_lifts_str(&text) {
        Ok(l) => l,
        Err(errs) => {
            if json_out {
                let es: Vec<String> = errs.iter().map(|d| json_escape(&d.to_string())).collect();
                println!(
                    "{{\"check\":\"check-lifts\",\"verdict\":\"FAIL\",\"lifts_digest\":{},\"errors\":[{}]}}",
                    json_escape(&lifts_digest),
                    es.join(",")
                );
            } else {
                eprintln!("FAIL check-lifts ({}):", lifts_path.display());
                for e in errs { eprintln!("  - {e}"); }
            }
            return ExitCode::from(1);
        }
    };

    let report = check_workspace_lifts(
        &root,
        &lifts,
        lifts_digest,
        upstream_root.as_deref(),
        enforce_m0_zero,
    );
    let passed = report.passed();

    if json_out {
        let es: Vec<String> = report.diagnostics.iter().map(|d| json_escape(&d.to_string())).collect();
        println!(
            "{{\"check\":\"check-lifts\",\"verdict\":\"{}\",\"schema_version\":{},\"lift_count\":{},\"analogue_count\":{},\"scanned_rs_files\":{},\"lifts_digest\":{},\"errors\":[{}]}}",
            if passed { "PASS" } else { "FAIL" },
            report.schema_version,
            report.lift_count,
            report.analogue_count,
            report.scanned_rs_files,
            json_escape(&report.lifts_digest),
            es.join(",")
        );
    } else if passed {
        println!(
            "PASS check-lifts: schema_version={}, lifts={}, analogues={}, scanned_rs={}, digest={}",
            report.schema_version,
            report.lift_count,
            report.analogue_count,
            report.scanned_rs_files,
            report.lifts_digest
        );
    } else {
        eprintln!("FAIL check-lifts ({}):", lifts_path.display());
        for d in &report.diagnostics {
            eprintln!("  - {d}");
        }
    }

    if passed { ExitCode::SUCCESS } else { ExitCode::from(1) }
}

// ---------------------------------------------------------------------------
// Tests: Unit, Property/Metamorphic, Golden, and Negative (BD-006 check-lifts)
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
    fn sha256_nist_vectors() {
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            sha256_hex(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
    }

    #[test]
    fn clean_m0_workspace_has_zero_frankensim_lifts() {
        let root = repo_root();
        let path = root.join("registries/lifts.toml");
        let bytes = fs::read(&path).expect("read registries/lifts.toml");
        let dig = format!("blake3:{}", blake3_hex(&bytes));
        let text = String::from_utf8(bytes).expect("UTF-8 lifts.toml");
        let lifts = parse_lifts_str(&text).expect("parse registries/lifts.toml");
        assert_eq!(lifts.schema_version, 2);
        assert_eq!(lifts.lifts.len(), 0, "M0 lifts.toml must declare zero frankensim lifts");
        let report = check_workspace_lifts(&root, &lifts, dig, None, true);
        assert!(report.passed(), "clean M0 workspace must pass check-lifts: {:?}", report.diagnostics);
    }

    #[test]
    fn golden_lift_pair_fixture_passes_bidirectional_and_sha256() {
        let root = repo_root();
        let dir = root.join("data/fixtures/bd-006/lift-pair");
        let bytes = fs::read(dir.join("lifts.toml")).expect("read lift-pair/lifts.toml");
        let dig = format!("blake3:{}", blake3_hex(&bytes));
        let lifts = parse_lifts_str(&String::from_utf8(bytes).expect("UTF-8")).expect("parse lift-pair");
        assert_eq!(lifts.lifts.len(), 1);

        let report = check_workspace_lifts(
            &dir.join("workspace"),
            &lifts,
            dig,
            Some(&dir.join("upstream")),
            false,
        );
        assert!(report.passed(), "synthetic lift-pair must pass: {:?}", report.diagnostics);

        // Verify all 29 BLAKE3 pins in data/golden/bd-006/digests.blake3
        let pin_text = fs::read_to_string(root.join("data/golden/bd-006/digests.blake3"))
            .expect("read bd-006 digests.blake3");
        let mut count = 0;
        for line in pin_text.lines().filter(|l| !l.trim().is_empty()) {
            let (exp, rel) = line.split_once("  ").expect("pin line format");
            let file_bytes = fs::read(root.join(rel)).expect("read pinned fixture");
            assert_eq!(format!("blake3:{}", blake3_hex(&file_bytes)), exp, "pin drift on {rel}");
            count += 1;
        }
        assert_eq!(count, 29, "expected all 29 BD-006 golden/fixture pins");
    }

    #[test]
    fn mismatched_lift_header() {
        let dir = repo_root().join("data/fixtures/bd-006/lift-mismatched-header");
        let text = fs::read_to_string(dir.join("lifts.toml")).expect("read lifts");
        let lifts = parse_lifts_str(&text).expect("parse lifts");
        let report = check_workspace_lifts(&dir, &lifts, "blake3:0".to_owned(), None, false);
        assert!(!report.passed());
        assert!(
            report.diagnostics.iter().any(|d| d.code == "mismatched_lift_header"),
            "expected mismatched_lift_header, got: {:?}",
            report.diagnostics
        );
    }

    #[test]
    fn orphan_lift_row() {
        let dir = repo_root().join("data/fixtures/bd-006/lift-orphan-row");
        let text = fs::read_to_string(dir.join("lifts.toml")).expect("read lifts");
        let lifts = parse_lifts_str(&text).expect("parse lifts");
        let report = check_workspace_lifts(&dir, &lifts, "blake3:0".to_owned(), None, false);
        assert!(!report.passed());
        assert!(
            report.diagnostics.iter().any(|d| d.code == "orphan_lift_row"),
            "expected orphan_lift_row, got: {:?}",
            report.diagnostics
        );
    }

    #[test]
    fn missing_lift_row() {
        let dir = repo_root().join("data/fixtures/bd-006/lift-missing-row");
        let text = fs::read_to_string(dir.join("lifts.toml")).expect("read lifts");
        let lifts = parse_lifts_str(&text).expect("parse lifts");
        let report = check_workspace_lifts(&dir, &lifts, "blake3:0".to_owned(), None, false);
        assert!(!report.passed());
        assert!(
            report.diagnostics.iter().any(|d| d.code == "missing_lift_row"),
            "expected missing_lift_row, got: {:?}",
            report.diagnostics
        );
    }

    #[test]
    fn bad_commit() {
        let dir = repo_root().join("data/fixtures/bd-006/lift-bad-commit");
        let text = fs::read_to_string(dir.join("lifts.toml")).expect("read lifts");
        let errs = parse_lifts_str(&text).expect_err("39-hex commit must fail");
        assert!(
            errs.iter().any(|d| d.code == "bad_commit"),
            "expected bad_commit diagnostic, got: {errs:?}"
        );
    }

    #[test]
    fn lift_sha256_drift_rejected() {
        let dir = repo_root().join("data/fixtures/bd-006/lift-sha256-drift");
        let text = fs::read_to_string(dir.join("lifts.toml")).expect("read lifts");
        let lifts = parse_lifts_str(&text).expect("parse lifts");
        let report = check_workspace_lifts(
            &dir.join("workspace"),
            &lifts,
            "blake3:0".to_owned(),
            Some(&dir.join("upstream")),
            false,
        );
        assert!(!report.passed());
        assert!(
            report.diagnostics.iter().any(|d| d.code == "sha256_drift"),
            "expected sha256_drift diagnostic, got: {:?}",
            report.diagnostics
        );
    }

    #[test]
    fn m0_zero_lifts_and_l6_no_lift_row_sources_rejected() {
        let dir = repo_root().join("data/fixtures/bd-006/lift-pair");
        let text = fs::read_to_string(dir.join("lifts.toml")).expect("read lifts");
        let lifts = parse_lifts_str(&text).expect("parse lifts");
        // With enforce_m0_zero_lifts = true, even a syntactically valid lift row must fail M0.
        let m0_report = check_workspace_lifts(&dir.join("workspace"), &lifts, "blake3:0".to_owned(), None, true);
        assert!(!m0_report.passed());
        assert!(
            m0_report.diagnostics.iter().any(|d| d.code == "m0_frankensim_lift_forbidden"),
            "expected m0_frankensim_lift_forbidden, got: {:?}",
            m0_report.diagnostics
        );

        // L-6: fs-blake3 and fs-math receive no lift row (rider-free implementations used).
        let mut l6_lifts = lifts.clone();
        l6_lifts.lifts[0].source = "crates/fs-blake3/src/lib.rs".to_owned();
        let l6_report = check_workspace_lifts(&dir.join("workspace"), &l6_lifts, "blake3:0".to_owned(), None, false);
        assert!(!l6_report.passed());
        assert!(
            l6_report.diagnostics.iter().any(|d| d.code == "forbidden_m0_lift_source"),
            "expected forbidden_m0_lift_source for fs-blake3, got: {:?}",
            l6_report.diagnostics
        );

        // Missing guard_test must fail
        let mut bad_guard = lifts;
        bad_guard.lifts[0].guard_test = "math::tests::nonexistent_guard".to_owned();
        let guard_report = check_workspace_lifts(&dir.join("workspace"), &bad_guard, "blake3:0".to_owned(), None, false);
        assert!(!guard_report.passed());
        assert!(
            guard_report.diagnostics.iter().any(|d| d.code == "missing_guard_test"),
            "expected missing_guard_test, got: {:?}",
            guard_report.diagnostics
        );
    }

    #[test]
    fn prop_reordering_lifts_rows_preserves_verdicts() {
        let dir = repo_root().join("data/fixtures/bd-006/lift-pair");
        let base_text = fs::read_to_string(dir.join("lifts.toml")).expect("read lifts");
        let base_lifts = parse_lifts_str(&base_text).expect("parse");

        // Build a 4-row synthetic registry mixing valid + orphan + bad-guard targets
        let mut rows = vec![base_lifts.lifts[0].clone()];
        for i in 1..4 {
            rows.push(LiftRow {
                source: format!("crates/synthetic-demo/src/extra_{i}.rs"),
                commit: "0123456789abcdef0123456789abcdef01234567".to_owned(),
                sha256_at_lift: "a".repeat(64),
                licence: "LicenseRef-Synthetic-Test-Only".to_owned(),
                target: format!("crates/fpline-synth-demo/src/missing_{i}.rs"),
                guard_test: format!("tests::guard_{i}"),
                retirement_evidence: None,
            });
        }
        let baseline_reg = LiftsRegistry { schema_version: 2, lifts: rows.clone(), analogues: vec![] };
        let baseline = check_workspace_lifts(&dir.join("workspace"), &baseline_reg, "blake3:0".to_owned(), None, false);

        let mut rng = SplitMix64(0xBD00_0006_1234_5678);
        for trial in 0..64 {
            let mut perm = rows.clone();
            for i in (1..perm.len()).rev() {
                let j = (rng.next_u64() as usize) % (i + 1);
                perm.swap(i, j);
            }
            let reg = LiftsRegistry { schema_version: 2, lifts: perm, analogues: vec![] };
            let got = check_workspace_lifts(&dir.join("workspace"), &reg, "blake3:0".to_owned(), None, false);
            assert_eq!(got.passed(), baseline.passed(), "verdict changed on trial {trial}");
            assert_eq!(got.diagnostics, baseline.diagnostics, "diagnostics changed on trial {trial}");
        }
    }
}
