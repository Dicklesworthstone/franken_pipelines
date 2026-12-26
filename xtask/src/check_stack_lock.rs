//! `xtask check-stack-lock` — BD-005 FMT-LOCK-1 foundation pins, BuildProfile
//! schema validation, per-profile inventory generation, and staleness enforcement
//! (§40.2, §40.3, §40.5, OB-PIN, INV-SUB-15/16/17, SLO-SUB-05).
//!
//! Reuses shared BLAKE3 (`crate::hash`), JSON/TOML/BuildProfile/metadata/receipt
//! helpers (`check_deps`), and single-identity check (`check_cx`).

#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use crate::check_cx::{check_single_asupersync_identity, jnum, jobj, jstr, jstr_arr};
use crate::check_deps::{
    BuildProfile, BuildProfilesManifest, CargoMetadata, JsonValue, MetaPackage, ProcessSpec, ProductionUnit,
    ProfileReceipt, REFUSAL_SECOND_ASUPERSYNC_ID, REFUSAL_SECOND_ASUPERSYNC_TITLE, TomlValue,
    build_isolated_unit_graph_args, is_full_40_hex, load_isolated_profile_graph, load_target_cfg, parse_build_profiles_toml, parse_cargo_lock_checksums,
    parse_cargo_metadata_json, parse_git_source_rev, parse_json, parse_profile_receipt_json,
    parse_projected_cargo_metadata_json, parse_toml,
};
use crate::check_layers::{
    inactive_profile_row, profile_rows_verdict, reachable_resolved_ids, require_all_profile_roots,
};
use crate::hash::blake3::prefixed_digest as blake3_digest;
use crate::profile_activation::{LockedWorkspaceMetadata, load_locked_workspace_metadata};
use crate::rust_scan::TargetCfg;

pub const REFUSAL_STACK_LOCK_MISMATCH: &str = "FPLINE-REF-500";
pub const REFUSAL_STACK_LOCK_MISMATCH_TITLE: &str = "StackLockMismatch";
pub const REFUSAL_FOUNDATION_STALE: &str = "FPLINE-REF-507";
pub const REFUSAL_FOUNDATION_STALE_TITLE: &str = "FoundationStale";
pub const REFUSAL_TOOLCHAIN_MISMATCH: &str = "FPLINE-REF-509";
pub const REFUSAL_TOOLCHAIN_MISMATCH_TITLE: &str = "ToolchainMismatch";
pub const EXIT_REFUSAL_5XX: u8 = 8;

pub const ALLOWED_POSTURES: &[&str] = &[
    "consume-registry", "consume-git", "worker", "subprocess", "lift", "pattern", "oracle", "dont",
];
pub const FD_FSQL_00_FLOOR_REV: &str = "2fd94f0f7a7525f4676f46830df2226406b5f74c";
const FD_FSQL_00_ANCESTORS: &[&str] = &[
    "6d8fa72cd16e64c9d363f1b0e8e2bd240f2bfa04", "9433883bb", "d2a4438708",
];
const ROW_KEYS: &[&str] = &[
    "id", "name", "posture", "source", "pin", "git_rev", "checksum", "toolchain", "features",
    "confined_to", "closure_paths", "admission_gate", "receipt", "drift_gate", "cadence",
    "last_verified", "fallback", "kill", "first_needed", "critical_path", "upstream_asks", "crates",
];
const CRATE_KEYS: &[&str] = &["name", "posture", "source", "pin", "checksum", "features", "license"];

fn jopt(o: &Option<String>) -> JsonValue {
    o.as_ref().map_or(JsonValue::Null, |s| JsonValue::Str(s.clone()))
}
fn proc_map_json(procs: &BTreeMap<String, ProcessSpec>) -> JsonValue {
    JsonValue::Object(procs.iter().map(|(b, s)| (b.clone(), jobj(vec![
        ("os_user", jstr(&s.os_user)), ("package", jstr(&s.package)), ("role", jstr(&s.role)),
        ("satellite", JsonValue::Bool(s.satellite)), ("uses_runtime", JsonValue::Bool(s.uses_runtime)),
    ]))).collect())
}

// ============================================================================
// Pure-Rust Gregorian Calendar Helpers (OB-PIN deterministic staleness)
// ============================================================================

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let ya = y - i64::from(m <= 2);
    let era = if ya >= 0 { ya } else { ya - 399 } / 400;
    let yoe = ya - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe as i64 + era * 400 + i64::from(m <= 2), m as u32, d as u32)
}

pub fn parse_ymd_days(s: &str) -> Result<i64, String> {
    let p: Vec<&str> = s.split('-').collect();
    if p.len() != 3 || p[0].len() != 4 || p[1].len() != 2 || p[2].len() != 2 {
        return Err(format!("invalid YYYY-MM-DD date '{s}'"));
    }
    let (y, m, d): (i64, i64, i64) = (
        p[0].parse().map_err(|_| format!("bad year in '{s}'"))?,
        p[1].parse().map_err(|_| format!("bad month in '{s}'"))?,
        p[2].parse().map_err(|_| format!("bad day in '{s}'"))?,
    );
    let max_d = match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 { 29 } else { 28 },
        _ => 0,
    };
    if !(1..=12).contains(&m) || d < 1 || d > max_d {
        return Err(format!("out-of-range calendar date '{s}'"));
    }
    Ok(days_from_civil(y, m, d))
}

pub fn today_utc_ymd() -> String {
    let secs = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
    let (y, m, d) = civil_from_days(secs.div_euclid(86_400));
    format!("{y:04}-{m:02}-{d:02}")
}

pub fn parse_cadence_days(c: &str) -> Result<i64, String> {
    match c {
        "daily" => Ok(1), "weekly" => Ok(7), "biweekly" => Ok(14),
        "monthly" => Ok(30), "quarterly" | "per-release" => Ok(90),
        other => other.strip_suffix('d').and_then(|n| n.parse::<i64>().ok()).filter(|&n| n > 0)
            .ok_or_else(|| format!("unsupported OB-PIN cadence '{other}'")),
    }
}

fn is_64_hex(s: &str) -> bool { s.len() == 64 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) }
fn norm_git_url(url: &str) -> String {
    let b = url.strip_prefix("git+").unwrap_or(url);
    let b = b.split('?').next().unwrap_or(b).split('#').next().unwrap_or(b);
    b.trim_end_matches('/').trim_end_matches(".git").to_string()
}

// ============================================================================
// FMT-LOCK-1 (`franken-stack.lock`) & BuildProfiles Schema
// ============================================================================

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct FoundationCrate {
    pub name: String, pub posture: String, pub source: String, pub pin: String,
    pub checksum: String, pub features: Vec<String>, pub license: String,
}

impl FoundationCrate {
    pub fn to_canonical_json_value(&self) -> JsonValue {
        let mut feats = self.features.clone();
        feats.sort(); feats.dedup();
        jobj(vec![
            ("checksum", jstr(&self.checksum)), ("features", jstr_arr(&feats)),
            ("license", jstr(&self.license)), ("name", jstr(&self.name)),
            ("pin", jstr(&self.pin)), ("posture", jstr(&self.posture)),
            ("source", jstr(&self.source)),
        ])
    }
    pub fn pinned_version_exact(&self) -> &str { self.pin.strip_prefix('=').unwrap_or(&self.pin) }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FoundationRow {
    pub id: String, pub name: String, pub posture: String, pub source: String,
    pub pin: String, pub git_rev: String, pub checksum: String, pub toolchain: String,
    pub features: Vec<String>, pub confined_to: Vec<String>, pub closure_paths: Vec<String>,
    pub admission_gate: String, pub receipt: String, pub drift_gate: String, pub cadence: String,
    pub last_verified: String, pub fallback: String, pub kill: String, pub first_needed: String,
    pub critical_path: bool, pub upstream_asks: Vec<String>, pub crates: Vec<FoundationCrate>,
}

impl FoundationRow {
    pub fn to_canonical_json_value(&self) -> JsonValue {
        let sv = |v: &[String]| { let mut c = v.to_vec(); c.sort(); c.dedup(); jstr_arr(&c) };
        let mut fields = vec![
            ("admission_gate", jstr(&self.admission_gate)), ("cadence", jstr(&self.cadence)),
            ("checksum", jstr(&self.checksum)), ("closure_paths", sv(&self.closure_paths)),
            ("confined_to", sv(&self.confined_to)), ("critical_path", JsonValue::Bool(self.critical_path)),
            ("drift_gate", jstr(&self.drift_gate)), ("fallback", jstr(&self.fallback)),
            ("features", sv(&self.features)), ("first_needed", jstr(&self.first_needed)),
            ("git_rev", jstr(&self.git_rev)), ("id", jstr(&self.id)), ("kill", jstr(&self.kill)),
            ("last_verified", jstr(&self.last_verified)), ("name", jstr(&self.name)),
            ("pin", jstr(&self.pin)), ("posture", jstr(&self.posture)),
            ("receipt", jstr(&self.receipt)), ("source", jstr(&self.source)),
            ("toolchain", jstr(&self.toolchain)), ("upstream_asks", sv(&self.upstream_asks)),
        ];
        if !self.crates.is_empty() {
            let mut cs = self.crates.clone();
            cs.sort();
            fields.push(("crates", JsonValue::Array(cs.iter().map(FoundationCrate::to_canonical_json_value).collect())));
        }
        jobj(fields)
    }
    pub fn pinned_version_exact(&self) -> &str { self.pin.strip_prefix('=').unwrap_or(&self.pin) }
}

#[derive(Debug, Clone)]
pub struct StackLock {
    pub schema: i64,
    pub rows: BTreeMap<String, FoundationRow>,
    pub canonical_digest: String,
}
impl StackLock {
    pub fn find_by_crate_name(&self, name: &str) -> Option<&FoundationRow> {
        self.rows.values().find(|r| r.name == name || r.crates.iter().any(|c| c.name == name))
    }
    pub fn find_crate_entry(&self, name: &str) -> Option<(&FoundationRow, Option<&FoundationCrate>)> {
        for r in self.rows.values() {
            if let Some(c) = r.crates.iter().find(|c| c.name == name) { return Some((r, Some(c))); }
            if r.name == name { return Some((r, None)); }
        }
        None
    }
}

pub fn parse_stack_lock_toml(src: &str) -> Result<StackLock, String> {
    let root = parse_toml(src)?;
    for k in root.keys() {
        if k != "schema" && k != "foundation" {
            return Err(format!("franken-stack.lock: unknown top-level key '{k}'"));
        }
    }
    let schema = root.get("schema").and_then(TomlValue::as_int)
        .ok_or("franken-stack.lock: missing integer `schema = 1`")?;
    if schema != 1 { return Err(format!("franken-stack.lock: unsupported schema {schema}")); }
    let arr = root.get("foundation").and_then(TomlValue::as_array)
        .ok_or("franken-stack.lock: missing `[[foundation]]` rows")?;
    let mut rows = BTreeMap::new();
    for (idx, item) in arr.iter().enumerate() {
        let tbl = item.as_table().ok_or_else(|| format!("foundation[{idx}] must be a table"))?;
        let row = parse_foundation_row(tbl, idx)?;
        if rows.contains_key(&row.id) {
            return Err(format!("franken-stack.lock: duplicate row id '{}'", row.id));
        }
        rows.insert(row.id.clone(), row);
    }
    let canon = jobj(vec![
        ("foundation", JsonValue::Array(rows.values().map(FoundationRow::to_canonical_json_value).collect())),
        ("schema", jnum(schema)),
    ]);
    Ok(StackLock { schema, rows, canonical_digest: blake3_digest(canon.to_canonical_json().as_bytes()) })
}

fn parse_foundation_row(tbl: &BTreeMap<String, TomlValue>, idx: usize) -> Result<FoundationRow, String> {
    for k in tbl.keys() {
        if !ROW_KEYS.contains(&k.as_str()) {
            return Err(format!("franken-stack.lock: foundation[{idx}] unknown field '{k}'"));
        }
    }
    let req_s = |k: &str, empty_ok: bool| -> Result<String, String> {
        let s = tbl.get(k).and_then(TomlValue::as_str)
            .ok_or_else(|| format!("foundation[{idx}] missing string '{k}'"))?;
        if !empty_ok && s.is_empty() { return Err(format!("foundation[{idx}] empty '{k}'")); }
        Ok(s.to_string())
    };
    let req_arr = |k: &str| -> Result<Vec<String>, String> {
        tbl.get(k).and_then(TomlValue::as_array)
            .ok_or_else(|| format!("foundation[{idx}] missing array '{k}'"))?
            .iter().map(|v| v.as_str().map(ToOwned::to_owned)
                .ok_or_else(|| format!("foundation[{idx}].{k} must contain strings")))
            .collect()
    };
    let (id, name, posture) = (req_s("id", false)?, req_s("name", false)?, req_s("posture", false)?);
    if !ALLOWED_POSTURES.contains(&posture.as_str()) {
        return Err(format!("row '{id}' unknown posture '{posture}'"));
    }
    let (source, pin, git_rev, checksum) = (req_s("source", false)?, req_s("pin", false)?, req_s("git_rev", true)?, req_s("checksum", true)?);
    let (toolchain, features, confined_to, closure_paths) = (req_s("toolchain", false)?, req_arr("features")?, req_arr("confined_to")?, req_arr("closure_paths")?);
    let (admission_gate, receipt, drift_gate) = (req_s("admission_gate", false)?, req_s("receipt", true)?, req_s("drift_gate", false)?);
    let (cadence, last_verified) = (req_s("cadence", false)?, req_s("last_verified", false)?);
    let (fallback, kill, first_needed) = (req_s("fallback", false)?, req_s("kill", false)?, req_s("first_needed", false)?);
    let critical_path = tbl.get("critical_path").and_then(TomlValue::as_bool)
        .ok_or_else(|| format!("row '{id}' missing bool 'critical_path'"))?;
    let upstream_asks = req_arr("upstream_asks")?;
    let mut crates = Vec::new();
    if let Some(cval) = tbl.get("crates") {
        let carr = cval.as_array().ok_or_else(|| format!("row '{id}' field 'crates' must be an array of inline tables"))?;
        let mut seen_crates = BTreeSet::new();
        for (cidx, item) in carr.iter().enumerate() {
            let ct = item.as_table().ok_or_else(|| format!("row '{id}' crates[{cidx}] must be an inline table"))?;
            for k in ct.keys() {
                if !CRATE_KEYS.contains(&k.as_str()) {
                    return Err(format!("row '{id}' crates[{cidx}] unknown field '{k}'"));
                }
            }
            let cs = |k: &str| -> Result<String, String> {
                ct.get(k).and_then(TomlValue::as_str).filter(|s| !s.is_empty()).map(ToOwned::to_owned)
                    .ok_or_else(|| format!("row '{id}' crates[{cidx}] missing non-empty string '{k}'"))
            };
            let (cname, cposture, csource, cpin, cchecksum, clicense) =
                (cs("name")?, cs("posture")?, cs("source")?, cs("pin")?, cs("checksum")?, cs("license")?);
            if !ALLOWED_POSTURES.contains(&cposture.as_str()) {
                return Err(format!("row '{id}' crates[{cidx}] unknown posture '{cposture}'"));
            }
            let cfeatures: Vec<String> = ct.get("features").and_then(TomlValue::as_array)
                .ok_or_else(|| format!("row '{id}' crates[{cidx}] missing array 'features'"))?
                .iter().map(|v| v.as_str().map(ToOwned::to_owned).ok_or_else(|| format!("row '{id}' crates[{cidx}].features must contain strings")))
                .collect::<Result<_, _>>()?;
            if cfeatures.iter().any(|f| f == "default") {
                return Err(format!("row '{id}' crates[{cidx}] ('{cname}') enables 'default' feature"));
            }
            if cposture == "consume-registry" && csource.starts_with("registry+") && !is_64_hex(&cchecksum) {
                return Err(format!("row '{id}' crates[{cidx}] ('{cname}') requires 64-hex crates.io checksum"));
            }
            if !seen_crates.insert(cname.clone()) {
                return Err(format!("row '{id}' duplicate crate '{cname}' in crates[]"));
            }
            crates.push(FoundationCrate { name: cname, posture: cposture, source: csource, pin: cpin, checksum: cchecksum, features: cfeatures, license: clicense });
        }
    }

    if features.iter().any(|f| f == "default") {
        return Err(format!("row '{id}' enables 'default' feature (defaults must stay off)"));
    }
    if (!git_rev.is_empty() || posture == "consume-git") && !is_full_40_hex(&git_rev) {
        return Err(format!("row '{id}' requires full 40-hex git_rev, got '{git_rev}'"));
    }
    if posture == "consume-registry" && source.starts_with("registry+") && crates.is_empty() && !is_64_hex(&checksum) {
        return Err(format!("consume-registry row '{id}' requires 64-hex crates.io checksum"));
    }
    if !checksum.is_empty() && !is_64_hex(&checksum) && !checksum.strip_prefix("blake3:").is_some_and(is_64_hex) {
        return Err(format!("row '{id}' malformed checksum '{checksum}'"));
    }
    parse_cadence_days(&cadence)?;
    parse_ymd_days(&last_verified)?;
    Ok(FoundationRow {
        id, name, posture, source, pin, git_rev, checksum, toolchain, features, confined_to,
        closure_paths, admission_gate, receipt, drift_gate, cadence, last_verified, fallback,
        kill, first_needed, critical_path, upstream_asks, crates,
    })
}

pub fn parse_toolchain_channel(src: &str) -> Result<String, String> {
    parse_toml(src)?.get("toolchain").and_then(TomlValue::as_table)
        .and_then(|t| t.get("channel")).and_then(TomlValue::as_str).filter(|s| !s.is_empty())
        .map(ToOwned::to_owned).ok_or_else(|| "rust-toolchain.toml: missing `[toolchain].channel`".to_string())
}

pub fn validate_build_profiles_schema(src: &str) -> Result<BuildProfilesManifest, String> {
    let manifest = parse_build_profiles_toml(src)?;
    if manifest.profiles.is_empty() {
        return Err("missing_profile: build_profiles.toml declares 0 profiles; empty scaffold supplies no profile evidence".to_string());
    }
    for (id, prof) in &manifest.profiles {
        let parts: Vec<&str> = prof.target_triple.split('-').collect();
        if parts.len() < 3 || parts.iter().any(|p| p.is_empty()) {
            return Err(format!("profile '{id}' has malformed target_triple '{}'", prof.target_triple));
        }
        let bins: BTreeSet<&str> = prof.binaries.iter().map(String::as_str).collect();
        if let Some(extra) = prof.process.keys().find(|b| !bins.contains(b.as_str())) {
            return Err(format!("profile '{id}' declares process.{extra} not listed in binaries"));
        }
    }
    Ok(manifest)
}

// ============================================================================
// Generated Per-Profile Inventory (`fpline.stack_inventory/1`)
// ============================================================================

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct InventoryPackage {
    pub name: String, pub version: String, pub source: String, pub pin: String,
    pub admission_routes: Vec<String>, pub features: Vec<String>,
    pub edge_classes: Vec<String>, pub native_components: Vec<String>,
    pub unsafe_ffi_boundary: String,
}

impl InventoryPackage {
    pub fn to_json_value(&self) -> JsonValue {
        jobj(vec![
            ("admission_routes", jstr_arr(&self.admission_routes)),
            ("edge_classes", jstr_arr(&self.edge_classes)),
            ("features", jstr_arr(&self.features)), ("name", jstr(&self.name)),
            ("native_components", jstr_arr(&self.native_components)),
            ("pin", jstr(&self.pin)), ("source", jstr(&self.source)),
            ("unsafe_ffi_boundary", jstr(&self.unsafe_ffi_boundary)),
            ("version", jstr(&self.version)),
        ])
    }
    pub fn from_json_value(v: &JsonValue) -> Result<Self, String> {
        let s = |k: &str| v.get(k).and_then(JsonValue::as_str).map(ToOwned::to_owned).ok_or_else(|| format!("inventory pkg missing '{k}'"));
        let a = |k: &str| -> Result<Vec<String>, String> {
            let mut out: Vec<String> = v.get(k).and_then(JsonValue::as_array)
                .ok_or_else(|| format!("inventory pkg missing array '{k}'"))?
                .iter().map(|x| x.as_str().map(ToOwned::to_owned).ok_or_else(|| format!("inventory pkg.{k} non-string")))
                .collect::<Result<_, _>>()?;
            out.sort(); out.dedup(); Ok(out)
        };
        Ok(Self {
            name: s("name")?, version: s("version")?, source: s("source")?, pin: s("pin")?,
            admission_routes: a("admission_routes")?, features: a("features")?,
            edge_classes: a("edge_classes")?, native_components: a("native_components")?,
            unsafe_ffi_boundary: s("unsafe_ffi_boundary")?,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StackInventory {
    pub schema: String, pub profile_id: String, pub milestone: String, pub stage_key: String,
    pub target_triple: String, pub fallbacks: Vec<String>,
    pub invoking_process: BTreeMap<String, ProcessSpec>,
    pub stack_lock_digest: String, pub manifest_digest: String, pub profile_row_digest: String,
    pub lock_digest: String, pub resolved_graph_digest: String, pub inventory_digest: String,
    pub packages: Vec<InventoryPackage>,
}

impl StackInventory {
    pub fn to_json_value(&self) -> JsonValue {
        let mut fb = self.fallbacks.clone(); fb.sort();
        jobj(vec![
            ("fallbacks", jstr_arr(&fb)), ("inventory_digest", jstr(&self.inventory_digest)),
            ("invoking_process", proc_map_json(&self.invoking_process)),
            ("lock_digest", jstr(&self.lock_digest)), ("manifest_digest", jstr(&self.manifest_digest)),
            ("milestone", jstr(&self.milestone)),
            ("packages", JsonValue::Array(self.packages.iter().map(InventoryPackage::to_json_value).collect())),
            ("profile_id", jstr(&self.profile_id)), ("profile_row_digest", jstr(&self.profile_row_digest)),
            ("resolved_graph_digest", jstr(&self.resolved_graph_digest)),
            ("schema", jstr(&self.schema)), ("stack_lock_digest", jstr(&self.stack_lock_digest)),
            ("stage_key", jstr(&self.stage_key)), ("target_triple", jstr(&self.target_triple)),
        ])
    }
}

pub fn parse_stack_inventory_json(src: &str) -> Result<StackInventory, String> {
    let v = parse_json(src)?;
    let s = |k: &str| v.get(k).and_then(JsonValue::as_str).map(ToOwned::to_owned).ok_or_else(|| format!("inventory missing '{k}'"));
    let schema = s("schema")?;
    if schema != "fpline.stack_inventory/1" { return Err(format!("unsupported inventory schema '{schema}'")); }
    let mut fallbacks: Vec<String> = v.get("fallbacks").and_then(JsonValue::as_array)
        .ok_or("inventory missing 'fallbacks'")?.iter()
        .map(|x| x.as_str().map(ToOwned::to_owned).ok_or_else(|| "fallbacks non-string".to_string()))
        .collect::<Result<_, _>>()?;
    fallbacks.sort();
    let mut invoking_process = BTreeMap::new();
    for (bin, pv) in v.get("invoking_process").and_then(JsonValue::as_object).ok_or("inventory missing 'invoking_process'")? {
        invoking_process.insert(bin.clone(), ProcessSpec {
            os_user: pv.get("os_user").and_then(JsonValue::as_str).ok_or("process missing os_user")?.to_string(),
            role: pv.get("role").and_then(JsonValue::as_str).unwrap_or("service").to_string(),
            package: pv.get("package").and_then(JsonValue::as_str).unwrap_or(bin.as_str()).to_string(),
            uses_runtime: pv.get("uses_runtime").and_then(JsonValue::as_bool).unwrap_or(true),
            satellite: pv.get("satellite").and_then(JsonValue::as_bool).unwrap_or(false),
        });
    }
    let mut packages: Vec<InventoryPackage> = v.get("packages").and_then(JsonValue::as_array)
        .ok_or("inventory missing 'packages'")?.iter().map(InventoryPackage::from_json_value)
        .collect::<Result<_, _>>()?;
    packages.sort();
    Ok(StackInventory {
        schema, profile_id: s("profile_id")?, milestone: s("milestone")?, stage_key: s("stage_key")?,
        target_triple: s("target_triple")?, fallbacks, invoking_process,
        stack_lock_digest: s("stack_lock_digest")?, manifest_digest: s("manifest_digest")?,
        profile_row_digest: s("profile_row_digest")?, lock_digest: s("lock_digest")?,
        resolved_graph_digest: s("resolved_graph_digest")?, inventory_digest: s("inventory_digest")?,
        packages,
    })
}

fn pkg_src_pin(pkg: &MetaPackage, lcs: &BTreeMap<(String, String, String), String>) -> (String, String) {
    match &pkg.source {
        None => ("workspace".to_string(), "workspace".to_string()),
        Some(src) if src.starts_with("registry+") => {
            let pin = lcs.get(&(pkg.name.clone(), pkg.version.clone(), src.clone())).cloned()
                .or_else(|| pkg.checksum.clone()).unwrap_or_default();
            (src.clone(), pin)
        }
        Some(src) if src.starts_with("git+") => (src.clone(), parse_git_source_rev(src).map_or_else(|_| String::new(), |(_, r)| r)),
        Some(src) => (src.clone(), pkg.checksum.clone().unwrap_or_default()),
    }
}

fn classify_native(pkg: &MetaPackage) -> (Vec<String>, String) {
    let mut c = BTreeSet::new();
    if pkg.has_build_script { c.insert("build-script".to_string()); }
    if let Some(l) = &pkg.links { c.insert(format!("links:{l}")); c.insert("c".to_string()); }
    let low = pkg.name.to_ascii_lowercase();
    if matches!(low.as_str(), "ring" | "aws-lc-sys" | "openssl-sys") || low.ends_with("-asm") {
        c.insert("c".to_string()); c.insert("assembly".to_string());
    } else if low.ends_with("-sys") { c.insert("c".to_string()); }
    let boundary = if c.contains("assembly") { "native-ffi-c-asm" }
        else if c.contains("c") || pkg.links.is_some() { "native-ffi" }
        else if c.contains("build-script") { "build-script-codegen" }
        else { "none" };
    (c.into_iter().collect(), boundary.to_string())
}

fn collect_closure(meta: &CargoMetadata, prof: &BuildProfile, allow_dev: bool) -> BTreeMap<String, BTreeSet<String>> {
    let mut edges: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut q = VecDeque::new();
    let def_cls = if prof.is_satellite() { "separate-process" } else if prof.is_lab_only() { "lab-only" } else { "normal" };
    let roots: BTreeSet<&str> = prof.process.values().map(|s| s.package.as_str()).collect();
    for (id, pkg) in &meta.packages {
        if roots.contains(pkg.name.as_str()) {
            if !edges.contains_key(id) { q.push_back(id.clone()); }
            edges.entry(id.clone()).or_default().insert(def_cls.to_string());
        }
    }
    if q.is_empty() {
        if let Some(r) = &meta.resolve_root { edges.entry(r.clone()).or_default().insert(def_cls.to_string()); q.push_back(r.clone()); }
        else { for m in &meta.workspace_members { edges.entry(m.clone()).or_default().insert(def_cls.to_string()); q.push_back(m.clone()); } }
    }
    for (id, pkg) in &meta.packages {
        if meta.workspace_members.contains(id) && !edges.contains_key(id)
            && (prof.features.contains_key(&pkg.name) || meta.resolve_nodes.contains_key(id))
        {
            edges.entry(id.clone()).or_default().insert(def_cls.to_string());
            q.push_back(id.clone());
        }
    }
    let mut vis: BTreeSet<String> = q.iter().cloned().collect();
    while let Some(cur) = q.pop_front() {
        if let Some(node) = meta.resolve_nodes.get(&cur) {
            for e in &node.deps {
                if e.pkg_id.is_empty() { continue; }
                let mut cls = Vec::new();
                if e.kinds.is_empty() { cls.push(def_cls.to_string()); }
                else {
                    for k in &e.kinds {
                        match k.as_deref() {
                            None => cls.push(def_cls.to_string()),
                            Some("build") => cls.push("build".to_string()),
                            Some("dev") if allow_dev => cls.push("dev".to_string()),
                            Some("dev") => {}
                            Some(o) => cls.push(o.to_string()),
                        }
                    }
                }
                if cls.is_empty() { continue; }
                edges.entry(e.pkg_id.clone()).or_default().extend(cls);
                if vis.insert(e.pkg_id.clone()) { q.push_back(e.pkg_id.clone()); }
            }
        }
    }
    edges
}

fn compute_routes(sl: &StackLock, meta: &CargoMetadata, closure: &BTreeMap<String, BTreeSet<String>>, allow_dev: bool) -> BTreeMap<String, BTreeSet<String>> {
    let mut routes: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut q = VecDeque::new();
    for id in closure.keys() {
        let Some(pkg) = meta.packages.get(id) else { continue };
        if pkg.source.is_none() && (pkg.name.starts_with("fpline-") || pkg.name == "xtask") {
            routes.entry(id.clone()).or_default().insert("WORKSPACE".to_string());
        } else if let Some(row) = sl.find_by_crate_name(&pkg.name)
            && routes.entry(id.clone()).or_default().insert(row.id.clone())
        {
            q.push_back((id.clone(), row.id.clone()));
        }
    }
    while let Some((cur, rid)) = q.pop_front() {
        if let Some(node) = meta.resolve_nodes.get(&cur) {
            for e in &node.deps {
                let active = e.kinds.is_empty() || e.kinds.iter().any(|k| allow_dev || !matches!(k.as_deref(), Some("dev")));
                if active && closure.contains_key(&e.pkg_id) && routes.entry(e.pkg_id.clone()).or_default().insert(rid.clone()) {
                    q.push_back((e.pkg_id.clone(), rid.clone()));
                }
            }
        }
    }
    routes
}

// The v1 inventory digest covers the canonical package list. Profile labels
// and the graph and lock digests are independently checked against fresh data.
fn inventory_packages_digest(packages: &[InventoryPackage]) -> String {
    let canonical = JsonValue::Array(packages.iter().map(InventoryPackage::to_json_value).collect());
    blake3_digest(canonical.to_canonical_json().as_bytes())
}

pub fn generate_profile_inventory(
    sl: &StackLock, mf: &BuildProfilesManifest, prof: &BuildProfile,
    meta: &CargoMetadata, lock_bytes: &[u8], lcs: &BTreeMap<(String, String, String), String>,
) -> StackInventory {
    let allow_dev = prof.allows_edge_class("dev");
    let closure = collect_closure(meta, prof, allow_dev);
    let routes = compute_routes(sl, meta, &closure, allow_dev);
    let (mut packages, mut graph_entries) = (Vec::new(), Vec::new());

    for (id, ecls) in &closure {
        let Some(pkg) = meta.packages.get(id) else { continue };
        let (source, pin) = pkg_src_pin(pkg, lcs);
        let mut features = meta.resolve_nodes.get(id).map_or_else(Vec::new, |n| n.features.clone());
        features.sort(); features.dedup();
        let edge_classes: Vec<String> = ecls.iter().cloned().collect();
        let admission_routes = routes.get(id).map_or_else(Vec::new, |s| s.iter().cloned().collect());
        let (native_components, unsafe_ffi_boundary) = classify_native(pkg);
        graph_entries.push((
            (pkg.name.clone(), pkg.version.clone(), pkg.source.clone().unwrap_or_default()),
            jobj(vec![
                ("edge_classes", jstr_arr(&edge_classes)), ("features", jstr_arr(&features)),
                ("name", jstr(&pkg.name)), ("pin", jstr(&pin)), ("source", jstr(&source)),
                ("version", jstr(&pkg.version)),
            ]),
        ));
        packages.push(InventoryPackage {
            name: pkg.name.clone(), version: pkg.version.clone(), source, pin,
            admission_routes, features, edge_classes, native_components, unsafe_ffi_boundary,
        });
    }
    packages.sort();
    graph_entries.sort_by(|a, b| a.0.cmp(&b.0));
    let graph_json = JsonValue::Array(graph_entries.into_iter().map(|(_, v)| v).collect());
    let mut fallbacks = prof.fallbacks.clone(); fallbacks.sort();

    StackInventory {
        schema: "fpline.stack_inventory/1".to_string(),
        profile_id: prof.id.clone(), milestone: prof.milestone.clone(),
        stage_key: format!("{}/profile:{}", prof.milestone, prof.id),
        target_triple: prof.target_triple.clone(), fallbacks, invoking_process: prof.process.clone(),
        stack_lock_digest: sl.canonical_digest.clone(), manifest_digest: mf.canonical_digest.clone(),
        profile_row_digest: prof.row_digest(), lock_digest: blake3_digest(lock_bytes),
        resolved_graph_digest: blake3_digest(graph_json.to_canonical_json().as_bytes()),
        inventory_digest: inventory_packages_digest(&packages),
        packages,
    }
}

// ============================================================================
// Verification Report & Evaluation Engine
// ============================================================================

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StackDiagnostic {
    pub severity: String, pub code: String, pub refusal_code: Option<String>,
    pub refusal_title: Option<String>, pub row_id: Option<String>,
    pub package: Option<String>, pub detail: String,
}
impl StackDiagnostic {
    pub fn to_json_value(&self) -> JsonValue {
        jobj(vec![
            ("code", jstr(&self.code)), ("detail", jstr(&self.detail)),
            ("package", jopt(&self.package)), ("refusal_code", jopt(&self.refusal_code)),
            ("refusal_title", jopt(&self.refusal_title)), ("row_id", jopt(&self.row_id)),
            ("severity", jstr(&self.severity)),
        ])
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StaleRowInfo {
    pub row_id: String, pub name: String, pub cadence: String, pub cadence_days: i64,
    pub last_verified: String, pub as_of: String, pub age_days: i64,
}
impl StaleRowInfo {
    pub fn to_json_value(&self) -> JsonValue {
        jobj(vec![
            ("age_days", jnum(self.age_days)), ("as_of", jstr(&self.as_of)),
            ("cadence", jstr(&self.cadence)), ("cadence_days", jnum(self.cadence_days)),
            ("last_verified", jstr(&self.last_verified)), ("name", jstr(&self.name)),
            ("row_id", jstr(&self.row_id)),
        ])
    }
}

#[derive(Debug, Clone)]
pub struct StackCheckReport {
    pub as_of: String, pub require_fresh: bool, pub profile_id: Option<String>,
    pub stage_key: Option<String>, pub invoking_process: BTreeMap<String, ProcessSpec>,
    pub stack_lock_digest: Option<String>, pub manifest_digest: Option<String>,
    pub profile_row_digest: Option<String>, pub lock_digest: Option<String>,
    pub resolved_graph_digest: Option<String>, pub inventory_digest: Option<String>,
    pub diagnostics: Vec<StackDiagnostic>, pub warnings: Vec<StackDiagnostic>,
    pub refusal_codes: BTreeSet<String>, pub warning_refusal_codes: BTreeSet<String>,
    pub stale_rows: Vec<StaleRowInfo>, pub second_identities: Vec<String>,
    pub inventory: Option<StackInventory>, pub elapsed_ms: u128,
}

impl StackCheckReport {
    pub fn passed(&self) -> bool { self.diagnostics.is_empty() && self.refusal_codes.is_empty() }
    pub fn exit_code(&self) -> u8 {
        if !self.refusal_codes.is_empty() { EXIT_REFUSAL_5XX }
        else if !self.diagnostics.is_empty() { 1 }
        else { 0 }
    }
    pub fn has_refusal(&self, c: &str) -> bool { self.refusal_codes.contains(c) }
    pub fn has_warning_refusal(&self, c: &str) -> bool { self.warning_refusal_codes.contains(c) }
    pub fn has_diagnostic(&self, c: &str) -> bool {
        self.diagnostics.iter().chain(self.warnings.iter()).any(|d| d.code == c)
    }
    pub fn to_json_value(&self) -> JsonValue {
        let rc: Vec<String> = self.refusal_codes.iter().cloned().collect();
        let wc: Vec<String> = self.warning_refusal_codes.iter().cloned().collect();
        let status = if !self.passed() { "FAIL" } else if !self.stale_rows.is_empty() { "WARN" } else { "PASS" };
        jobj(vec![
            ("as_of", jstr(&self.as_of)),
            ("diagnostics", JsonValue::Array(self.diagnostics.iter().map(StackDiagnostic::to_json_value).collect())),
            ("elapsed_ms", jnum(self.elapsed_ms)), ("exit_code", jnum(self.exit_code())),
            ("inventory_digest", jopt(&self.inventory_digest)),
            ("invoking_process", proc_map_json(&self.invoking_process)),
            ("lock_digest", jopt(&self.lock_digest)), ("manifest_digest", jopt(&self.manifest_digest)),
            ("native_unsafe_evidence", if self.inventory.is_some() {
                jstr("Cargo build-script and links metadata plus package-name heuristics. Native code and unsafe/FFI boundaries require independent evidence.")
            } else {
                JsonValue::Null
            }),
            ("profile_id", jopt(&self.profile_id)), ("profile_row_digest", jopt(&self.profile_row_digest)),
            ("refusal_codes", jstr_arr(&rc)), ("require_fresh", JsonValue::Bool(self.require_fresh)),
            ("resolved_graph_digest", jopt(&self.resolved_graph_digest)),
            ("second_identities", jstr_arr(&self.second_identities)),
            ("stack_lock_digest", jopt(&self.stack_lock_digest)), ("stage_key", jopt(&self.stage_key)),
            ("stale_rows", JsonValue::Array(self.stale_rows.iter().map(StaleRowInfo::to_json_value).collect())),
            ("verdict", jstr(status)), ("warning_refusal_codes", jstr_arr(&wc)),
            ("warnings", JsonValue::Array(self.warnings.iter().map(StackDiagnostic::to_json_value).collect())),
        ])
    }
}

pub struct StackCheckInput<'a> {
    pub stack_lock_src: &'a str, pub toolchain_src: &'a str, pub profiles_src: &'a str,
    pub profile_id: Option<&'a str>, pub metadata_src: Option<&'a str>,
    pub lock_bytes: Option<&'a [u8]>, pub inventory_src: Option<&'a str>,
    pub receipt_src: Option<&'a str>, pub fixture_root: Option<&'a Path>,
    pub as_of_date: Option<&'a str>, pub require_fresh: bool,
    pub require_resolved_invocation: bool,
}

fn add_diag(rep: &mut StackCheckReport, code: &str, refusal: Option<(&str, &str)>, row: Option<&str>, pkg: Option<&str>, detail: String) {
    if let Some((rc, _)) = refusal { rep.refusal_codes.insert(rc.to_string()); }
    rep.diagnostics.push(StackDiagnostic {
        severity: "error".into(), code: code.into(),
        refusal_code: refusal.map(|(c, _)| c.into()), refusal_title: refusal.map(|(_, t)| t.into()),
        row_id: row.map(Into::into), package: pkg.map(Into::into), detail,
    });
}

const R500: Option<(&str, &str)> = Some((REFUSAL_STACK_LOCK_MISMATCH, REFUSAL_STACK_LOCK_MISMATCH_TITLE));
const R501: Option<(&str, &str)> = Some((REFUSAL_SECOND_ASUPERSYNC_ID, REFUSAL_SECOND_ASUPERSYNC_TITLE));
const R507: Option<(&str, &str)> = Some((REFUSAL_FOUNDATION_STALE, REFUSAL_FOUNDATION_STALE_TITLE));
const R509: Option<(&str, &str)> = Some((REFUSAL_TOOLCHAIN_MISMATCH, REFUSAL_TOOLCHAIN_MISMATCH_TITLE));

pub fn evaluate_stack_lock(inp: &StackCheckInput<'_>) -> StackCheckReport {
    evaluate_stack_lock_with_graph(inp, false)
}

fn retain_live_profile_graph(meta: &mut CargoMetadata, profile: &BuildProfile) -> Result<(), String> {
    let roots: BTreeSet<String> = profile.package_roots().into_iter()
        .map(|package| meta.profile_package_id(package).map(str::to_owned))
        .collect::<Result<_, _>>()?;
    let reachable = reachable_resolved_ids(meta, &roots, profile);
    // A virtual workspace's metadata includes all members. Mark only the declared roots;
    // packages reached through dependencies retain their incoming edge classes.
    meta.workspace_members = roots;
    meta.resolve_root = None;
    meta.packages.retain(|id, _| reachable.contains(id));
    meta.resolve_nodes.retain(|id, node| {
        if !reachable.contains(id) { return false; }
        node.deps.retain(|dep| reachable.contains(&dep.pkg_id));
        true
    });
    Ok(())
}

fn require_receipt_profile_graph(meta: &CargoMetadata, profile: &BuildProfile) -> Result<(), String> {
    let mut roots = BTreeSet::new();
    for package in profile.package_roots() {
        let id = meta.profile_package_id(package)?;
        let resolved = &meta.resolve_nodes[id].features;
        if let Some(feature) = profile.features.get(package).into_iter().flatten()
            .find(|feature| !resolved.contains(feature))
        {
            return Err(format!("resolved graph is missing selected feature `{package}/{feature}`"));
        }
        roots.insert(id.to_owned());
    }
    let reachable = reachable_resolved_ids(meta, &roots, profile);
    if let Some(id) = meta.resolve_nodes.keys().find(|id| !reachable.contains(*id)) {
        return Err(format!("resolved package `{id}` is outside the selected profile closure"));
    }
    Ok(())
}

fn evaluate_stack_lock_with_graph(inp: &StackCheckInput<'_>, isolate_live_graph: bool) -> StackCheckReport {
    let t0 = Instant::now();
    let as_of = inp.as_of_date.map_or_else(today_utc_ymd, ToOwned::to_owned);
    let mut rep = StackCheckReport {
        as_of: as_of.clone(), require_fresh: inp.require_fresh,
        profile_id: inp.profile_id.map(ToOwned::to_owned), stage_key: None,
        invoking_process: BTreeMap::new(), stack_lock_digest: None, manifest_digest: None,
        profile_row_digest: None, lock_digest: None, resolved_graph_digest: None,
        inventory_digest: None, diagnostics: Vec::new(), warnings: Vec::new(),
        refusal_codes: BTreeSet::new(), warning_refusal_codes: BTreeSet::new(),
        stale_rows: Vec::new(), second_identities: Vec::new(), inventory: None, elapsed_ms: 0,
    };

    let as_of_days = match parse_ymd_days(&as_of) {
        Ok(d) => d,
        Err(e) => { add_diag(&mut rep, "invalid_as_of_date", None, None, None, e); rep.elapsed_ms = t0.elapsed().as_millis(); return rep; }
    };
    let sl = match parse_stack_lock_toml(inp.stack_lock_src) {
        Ok(s) => s,
        Err(e) => { add_diag(&mut rep, "stack_lock_schema_error", R500, None, None, e); rep.elapsed_ms = t0.elapsed().as_millis(); return rep; }
    };
    rep.stack_lock_digest = Some(sl.canonical_digest.clone());

    for req_id in ["FD-RUST-00", "FD-AS-00", "FD-FSQL-00"] {
        if !sl.rows.contains_key(req_id) {
            add_diag(&mut rep, "missing_foundation_row", R500, Some(req_id), None, format!("missing M0 row '{req_id}'"));
        }
    }
    if let Some(fsql) = sl.rows.get("FD-FSQL-00")
        && FD_FSQL_00_ANCESTORS.iter().any(|p| fsql.git_rev.starts_with(p))
    {
        add_diag(&mut rep, "pin_rev_precedes_floor", R500, Some("FD-FSQL-00"), Some("fsqlite"), format!("FD-FSQL-00 rev '{}' precedes floor '{}'", fsql.git_rev, FD_FSQL_00_FLOOR_REV));
    }

    // 2. Toolchain check -> FPLINE-REF-509.
    match parse_toolchain_channel(inp.toolchain_src) {
        Ok(ch) => if let Some(rust_row) = sl.rows.get("FD-RUST-00") {
            if ch != rust_row.toolchain || ch != rust_row.pin {
                add_diag(&mut rep, "toolchain_drift", R509, Some("FD-RUST-00"), Some("rust-toolchain"), format!("rust-toolchain.toml '{ch}' differs from FD-RUST-00 '{}'", rust_row.pin));
            }
            for row in sl.rows.values().filter(|r| r.toolchain != rust_row.toolchain) {
                add_diag(&mut rep, "row_toolchain_drift", R509, Some(&row.id), Some(&row.name), format!("row '{}' toolchain '{}' differs from FD-RUST-00 '{}'", row.id, row.toolchain, rust_row.toolchain));
            }
        },
        Err(e) => add_diag(&mut rep, "toolchain_parse_error", R509, Some("FD-RUST-00"), Some("rust-toolchain"), e),
    }

    // 3. OB-PIN staleness -> FPLINE-REF-507 (exit 0 warning or exit 8 with --require-fresh).
    for row in sl.rows.values() {
        if let (Ok(cd), Ok(vd)) = (parse_cadence_days(&row.cadence), parse_ymd_days(&row.last_verified)) {
            let age = as_of_days - vd;
            if age > cd {
                rep.stale_rows.push(StaleRowInfo {
                    row_id: row.id.clone(), name: row.name.clone(), cadence: row.cadence.clone(),
                    cadence_days: cd, last_verified: row.last_verified.clone(), as_of: as_of.clone(), age_days: age,
                });
                let msg = format!("row '{}' ({}) verified {} ({age}d ago > '{}' {cd}d)", row.id, row.name, row.last_verified, row.cadence);
                if inp.require_fresh {
                    add_diag(&mut rep, "stale_foundation", R507, Some(&row.id), Some(&row.name), msg);
                } else {
                    rep.warning_refusal_codes.insert(REFUSAL_FOUNDATION_STALE.to_string());
                    rep.warnings.push(StackDiagnostic {
                        severity: "warning".into(), code: "stale_foundation".into(),
                        refusal_code: Some(REFUSAL_FOUNDATION_STALE.into()),
                        refusal_title: Some(REFUSAL_FOUNDATION_STALE_TITLE.into()),
                        row_id: Some(row.id.clone()), package: Some(row.name.clone()), detail: msg,
                    });
                }
            }
        }
    }

    // 4. BuildProfiles schema validation.
    let mf = match validate_build_profiles_schema(inp.profiles_src) {
        Ok(m) => m,
        Err(e) => {
            let code = if e.contains("missing_profile") { "missing_profile" } else { "profile_schema_invalid" };
            add_diag(&mut rep, code, None, None, None, e);
            rep.elapsed_ms = t0.elapsed().as_millis();
            return rep;
        }
    };
    rep.manifest_digest = Some(mf.canonical_digest.clone());

    let sel = match inp.profile_id {
        Some(pid) => match mf.profiles.get(pid) {
            Some(p) => Some(p),
            None => { add_diag(&mut rep, "profile_not_found", None, None, None, format!("profile '{pid}' not declared")); rep.elapsed_ms = t0.elapsed().as_millis(); return rep; }
        },
        None if inp.metadata_src.is_some() || inp.receipt_src.is_some() || inp.inventory_src.is_some() || inp.require_resolved_invocation => {
            mf.profiles.get("m0").or_else(|| mf.profiles.values().next())
        }
        None => None,
    };
    if let Some(p) = sel {
        rep.profile_id = Some(p.id.clone());
        rep.profile_row_digest = Some(p.row_digest());
        rep.stage_key = Some(format!("{}/profile:{}", p.milestone, p.id));
        rep.invoking_process = p.process.clone();
    }
    if inp.require_resolved_invocation && inp.metadata_src.is_none() {
        add_diag(&mut rep, "profile_lacks_resolved_invocation", None, None, None, "profile verification requires --metadata, --lock and --receipt".into());
        rep.elapsed_ms = t0.elapsed().as_millis();
        return rep;
    }

    // 4b. Cross-check optional `crates[]` pins and checksums (e.g., FD-CORE-00) against Cargo.lock.
    if let Some(lbytes) = inp.lock_bytes
        && !lbytes.is_empty()
        && sl.rows.values().any(|r| !r.crates.is_empty())
    {
        verify_crates_against_cargo_lock(&mut rep, &sl, lbytes);
    }

    // 5. Resolved metadata + lock + inventory + receipt checks.
    if let (Some(meta_src), Some(prof)) = (inp.metadata_src, sel) {
        let mut meta = match parse_projected_cargo_metadata_json(meta_src, inp.fixture_root) {
            Ok(m) => m,
            Err(e) => { add_diag(&mut rep, "metadata_parse_error", None, None, None, e); rep.elapsed_ms = t0.elapsed().as_millis(); return rep; }
        };
        if let Err(e) = require_all_profile_roots(&meta, prof).and_then(|()| {
            if isolate_live_graph {
                // The live path executed the selected Cargo unit-graph command itself.
                retain_live_profile_graph(&mut meta, prof)
            } else if inp.receipt_src.is_some() {
                require_receipt_profile_graph(&meta, prof)
            } else {
                Ok(())
            }
        }) {
            add_diag(&mut rep, "profile_lacks_resolved_invocation", None, None, None, e);
            rep.elapsed_ms = t0.elapsed().as_millis();
            return rep;
        }
        if inp.require_resolved_invocation && !isolate_live_graph && inp.receipt_src.is_none() {
            add_diag(&mut rep, "profile_lacks_resolved_invocation", None, None, None, "resolved profile verification requires --receipt".into());
            rep.elapsed_ms = t0.elapsed().as_millis();
            return rep;
        }
        let lbytes = inp.lock_bytes.unwrap_or(&[]);
        if lbytes.is_empty() && (inp.require_resolved_invocation || inp.receipt_src.is_some()) {
            add_diag(&mut rep, "profile_lacks_lock", None, None, None, "resolved invocation missing Cargo.lock".into());
        }
        let lcs = if lbytes.is_empty() { BTreeMap::new() } else {
            match std::str::from_utf8(lbytes).map_err(|e| e.to_string()).and_then(parse_cargo_lock_checksums) {
                Ok(c) => c,
                Err(e) => { add_diag(&mut rep, "cargo_lock_parse_error", R500, None, None, e); BTreeMap::new() }
            }
        };
        let fresh = generate_profile_inventory(&sl, &mf, prof, &meta, lbytes, &lcs);
        rep.lock_digest = Some(fresh.lock_digest.clone());
        rep.resolved_graph_digest = Some(fresh.resolved_graph_digest.clone());
        rep.inventory_digest = Some(fresh.inventory_digest.clone());

        let allow_dev = prof.allows_edge_class("dev");
        let closure = collect_closure(&meta, prof, allow_dev);
        let routes = compute_routes(&sl, &meta, &closure, allow_dev);
        let (mut saw_fsql, mut fsql_ids) = (false, Vec::new());

        for pid in closure.keys() {
            let Some(pkg) = meta.packages.get(pid) else { continue };
            if pkg.source.is_none() && (pkg.name.starts_with("fpline-") || pkg.name == "xtask") { continue; }
            if pkg.name == "fsqlite" { saw_fsql = true; fsql_ids.push(pid.clone()); }
            if let Some((row, sub_crate)) = sl.find_crate_entry(&pkg.name) {
                verify_pkg_row(&mut rep, row, sub_crate, pkg, &meta, prof, &lcs);
            } else if !routes.get(pid).is_some_and(|r| r.iter().any(|x| x != "WORKSPACE")) {
                add_diag(&mut rep, "no_admission_route", R500, None, Some(&pkg.name), format!("'{}@{}' has no admission route under franken-stack.lock (INV-SUB-15)", pkg.name, pkg.version));
            }
        }
        // Confined-to enforcement on workspace edges
        for from_id in closure.keys() {
            let Some(fp) = meta.packages.get(from_id) else { continue };
            if fp.source.is_some() { continue; }
            if let Some(node) = meta.resolve_nodes.get(from_id) {
                for e in &node.deps {
                    if !(e.kinds.is_empty() || e.kinds.iter().any(|k| allow_dev || !matches!(k.as_deref(), Some("dev")))) { continue; }
                    if let Some(tp) = meta.packages.get(&e.pkg_id) && let Some(row) = sl.find_by_crate_name(&tp.name)
                        && !row.confined_to.iter().any(|c| c == "workspace" || c == &fp.name)
                    {
                        add_diag(&mut rep, "confined_to_breach", R500, Some(&row.id), Some(&tp.name), format!("'{}' depends on '{}' ({}) confined_to {:?}", fp.name, tp.name, row.id, row.confined_to));
                    }
                }
            }
        }
        // Single asupersync identity (501) + split Cx-coupled bump
        for iv in check_single_asupersync_identity(&meta, Some(prof)) {
            for id in &iv.identities { if !rep.second_identities.contains(id) { rep.second_identities.push(id.clone()); } }
            add_diag(&mut rep, "second_identity", R501, Some("FD-AS-00"), Some("asupersync"), iv.detail);
        }
        if let Some(as_row) = sl.rows.get("FD-AS-00") {
            for fid in &fsql_ids {
                if let Some(node) = meta.resolve_nodes.get(fid) {
                    for e in &node.deps {
                        if let Some(dp) = meta.packages.get(&e.pkg_id) && dp.name == "asupersync" && dp.version != as_row.pinned_version_exact() {
                            let id = format!("{} ({}@{})", dp.id, dp.name, dp.version);
                            if !rep.second_identities.contains(&id) { rep.second_identities.push(id); }
                            add_diag(&mut rep, "split_cx_coupled_bump", R501, Some("FD-FSQL-00"), Some("asupersync"), format!("FD-FSQL-00 resolves asupersync '{}' != FD-AS-00 '{}'", dp.version, as_row.pin));
                        }
                    }
                }
            }
        }
        if prof.has_fallback("KILL-FSQL") && saw_fsql {
            add_diag(&mut rep, "fallback_breach", None, Some("FD-FSQL-00"), Some("fsqlite"), format!("profile '{}' has KILL-FSQL but fsqlite is present", prof.id));
        }
        check_features(&mut rep, &sl, prof, &meta, &closure);
        if let Some(isrc) = inp.inventory_src {
            match parse_stack_inventory_json(isrc) {
                Ok(rec) => verify_inventory(&mut rep, &rec, &fresh),
                Err(e) => add_diag(&mut rep, "inventory_parse_error", R500, None, None, e),
            }
        }
        if let Some(rsrc) = inp.receipt_src {
            match parse_profile_receipt_json(rsrc) {
                Ok(rec) => verify_receipt(&mut rep, &rec, &mf, prof, &fresh),
                Err(e) => add_diag(&mut rep, "receipt_parse_error", None, None, None, e),
            }
        }
        rep.inventory = Some(fresh);
    } else if inp.receipt_src.is_some() {
        add_diag(&mut rep, "profile_lacks_resolved_invocation", None, None, None, "receipt provided without resolved metadata".into());
    }
    rep.elapsed_ms = t0.elapsed().as_millis();
    rep
}

fn verify_crates_against_cargo_lock(rep: &mut StackCheckReport, sl: &StackLock, lock_bytes: &[u8]) {
    let lcs = match std::str::from_utf8(lock_bytes).map_err(|e| e.to_string()).and_then(parse_cargo_lock_checksums) {
        Ok(c) => c,
        Err(e) => { add_diag(rep, "cargo_lock_parse_error", R500, None, None, e); return; }
    };
    for row in sl.rows.values() {
        for cr in &row.crates {
            let matches: Vec<(&(String, String, String), &String)> = lcs.iter().filter(|((n, _, _), _)| n == &cr.name).collect();
            if matches.is_empty() {
                add_diag(rep, "crate_pin_missing_in_lock", R500, Some(&row.id), Some(&cr.name),
                    format!("row '{}' crates[] entry '{}@{}' absent from Cargo.lock", row.id, cr.name, cr.pinned_version_exact()));
                continue;
            }
            let exp_ver = cr.pinned_version_exact();
            for ((_, ver, src), lock_cs) in &matches {
                if ver != exp_ver {
                    add_diag(rep, "crate_pin_version_mismatch", R500, Some(&row.id), Some(&cr.name),
                        format!("row '{}' crate '{}' pins '{}', Cargo.lock resolves '{ver}'", row.id, cr.name, cr.pin));
                } else if src != &cr.source {
                    add_diag(rep, "crate_pin_source_mismatch", R500, Some(&row.id), Some(&cr.name),
                        format!("row '{}' crate '{}@{ver}' expects source '{}', Cargo.lock has '{src}'", row.id, cr.name, cr.source));
                } else if *lock_cs != &cr.checksum {
                    add_diag(rep, "crate_pin_checksum_mismatch", R500, Some(&row.id), Some(&cr.name),
                        format!("row '{}' crate '{}@{ver}' checksum mismatch: stack lock '{}' != Cargo.lock '{lock_cs}'", row.id, cr.name, cr.checksum));
                }
            }
        }
    }
}

fn is_required_opt_out_feature(feature: &str) -> bool {
    feature == "pure" || feature.starts_with("no_") || feature.starts_with("force-soft-")
}

/// Computes the canonical transitive leaf-feature closure over a package's Cargo `[features]` DAG,
/// together with the shortest deterministic witness path from an activated feature to each leaf.
///
/// Features with empty expansion lists, undeclared features, and dependency/external activations
/// (`dep:*` or `*/*`) are leaves. Pure cycles with zero reachable leaves retain their entry root
/// as an unresolved leaf so cyclic feature tables can never collapse to the empty set.
pub fn expand_leaf_features(
    declared: &BTreeMap<String, Vec<String>>,
    active: &[String],
) -> (BTreeSet<String>, BTreeMap<String, Vec<String>>) {
    let mut leaves = BTreeSet::new();
    let mut witnesses: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let roots: BTreeSet<&str> = active.iter().map(String::as_str).collect();
    let record_leaf = |leaf: String,
                       candidate: Vec<String>,
                       leaves: &mut BTreeSet<String>,
                       witnesses: &mut BTreeMap<String, Vec<String>>| {
        leaves.insert(leaf.clone());
        let replace = match witnesses.get(&leaf) {
            Some(prev) => {
                candidate.len() < prev.len()
                    || (candidate.len() == prev.len() && candidate < *prev)
            }
            None => true,
        };
        if replace {
            witnesses.insert(leaf, candidate);
        }
    };

    for root in roots {
        let mut visited = BTreeSet::new();
        visited.insert(root.to_string());
        let mut queue = VecDeque::new();
        queue.push_back((root.to_string(), vec![root.to_string()]));
        let mut reached_leaf = false;

        while let Some((cur, path)) = queue.pop_front() {
            match declared.get(&cur) {
                Some(targets) if !targets.is_empty() => {
                    let sorted_targets: BTreeSet<&str> =
                        targets.iter().map(String::as_str).collect();
                    for target in sorted_targets {
                        if target.contains(':') || target.contains('/') {
                            let mut leaf_path = path.clone();
                            leaf_path.push(target.to_string());
                            record_leaf(target.to_string(), leaf_path, &mut leaves, &mut witnesses);
                            reached_leaf = true;
                        } else if visited.insert(target.to_string()) {
                            let mut next_path = path.clone();
                            next_path.push(target.to_string());
                            queue.push_back((target.to_string(), next_path));
                        }
                    }
                }
                _ => {
                    record_leaf(cur, path, &mut leaves, &mut witnesses);
                    reached_leaf = true;
                }
            }
        }

        if !reached_leaf {
            record_leaf(
                root.to_string(),
                vec![root.to_string()],
                &mut leaves,
                &mut witnesses,
            );
        }
    }

    (leaves, witnesses)
}

fn verify_pkg_row(
    rep: &mut StackCheckReport, row: &FoundationRow, sub_crate: Option<&FoundationCrate>,
    pkg: &MetaPackage, meta: &CargoMetadata, prof: &BuildProfile, lcs: &BTreeMap<(String, String, String), String>,
) {
    let posture = sub_crate.map_or(row.posture.as_str(), |c| c.posture.as_str());
    let source = sub_crate.map_or(row.source.as_str(), |c| c.source.as_str());
    let pin = sub_crate.map_or(row.pin.as_str(), |c| c.pin.as_str());
    let pinned_exact = sub_crate.map_or_else(|| row.pinned_version_exact(), FoundationCrate::pinned_version_exact);
    let checksum = sub_crate.map_or(row.checksum.as_str(), |c| c.checksum.as_str());
    let row_features = sub_crate.map_or(&row.features, |c| &c.features);

    let Some(src) = pkg.source.as_deref() else {
        add_diag(rep, "pin_wrong_source", R500, Some(&row.id), Some(&pkg.name), format!("'{}' resolved from path instead of {posture}", pkg.name));
        return;
    };
    match posture {
        "consume-registry" => {
            if !src.starts_with("registry+") || src != source {
                add_diag(rep, "pin_wrong_source", R500, Some(&row.id), Some(&pkg.name), format!("row '{}' expects consume-registry '{source}', got '{src}'", row.id));
                return;
            }
            if pkg.version != pinned_exact {
                add_diag(rep, "pin_version_mismatch", R500, Some(&row.id), Some(&pkg.name), format!("row '{}' pins '{pin}', got '{}'", row.id, pkg.version));
            }
            let cs = lcs.get(&(pkg.name.clone(), pkg.version.clone(), src.to_string())).cloned().or_else(|| pkg.checksum.clone());
            match cs {
                Some(c) if c == checksum => {}
                Some(c) => add_diag(rep, "pin_checksum_mismatch", R500, Some(&row.id), Some(&pkg.name), format!("row '{}' checksum mismatch: expected '{checksum}', got '{c}'", row.id)),
                None => add_diag(rep, "pin_checksum_missing", R500, Some(&row.id), Some(&pkg.name), format!("row '{}' missing crates.io checksum for '{}@{}'", row.id, pkg.name, pkg.version)),
            }
        }
        "consume-git" => {
            if !src.starts_with("git+") || norm_git_url(src) != norm_git_url(source) {
                add_diag(rep, "pin_wrong_source", R500, Some(&row.id), Some(&pkg.name), format!("row '{}' expects consume-git '{source}', got '{src}'", row.id));
                return;
            }
            match parse_git_source_rev(src) {
                Ok((_, rev)) if rev == row.git_rev => {}
                Ok((_, rev)) => add_diag(rep, "pin_rev_mismatch", R500, Some(&row.id), Some(&pkg.name), format!("row '{}' pins rev '{}', got '{rev}'", row.id, row.git_rev)),
                Err(e) => add_diag(rep, "pin_rev_mismatch", R500, Some(&row.id), Some(&pkg.name), e),
            }
            if !pin.is_empty() && pkg.version != pinned_exact {
                add_diag(rep, "pin_version_mismatch", R500, Some(&row.id), Some(&pkg.name), format!("row '{}' pins '{pin}', got '{}'", row.id, pkg.version));
            }
        }
        other => add_diag(rep, "pin_wrong_source", R500, Some(&row.id), Some(&pkg.name), format!("non-library posture '{other}' cannot link '{}'", pkg.name)),
    }
    if let Some(node) = meta.resolve_nodes.get(&pkg.id) {
        let mut admitted: BTreeSet<String> = row_features.iter().cloned().collect();
        if let Some(pf) = prof.features.get(&pkg.name) {
            admitted.extend(pf.iter().cloned());
        }
        let admitted_vec: Vec<String> = admitted.iter().cloned().collect();
        let (admitted_leaves, _) = expand_leaf_features(&pkg.declared_features, &admitted_vec);
        let (resolved_leaves, resolved_witnesses) =
            expand_leaf_features(&pkg.declared_features, &node.features);
        for leaf in resolved_leaves.difference(&admitted_leaves) {
            let chain = resolved_witnesses
                .get(leaf)
                .map_or_else(|| leaf.clone(), |p| p.join(" -> "));
            add_diag(
                rep,
                "unadmitted_feature_activation",
                None,
                Some(&row.id),
                Some(&pkg.name),
                format!(
                    "foundation '{}' crate '{}' activated unadmitted leaf feature '{}' via [{}]",
                    row.id, pkg.name, leaf, chain
                ),
            );
        }
        let resolved_set: BTreeSet<&str> = node.features.iter().map(String::as_str).collect();
        for req in admitted.iter().filter(|f| is_required_opt_out_feature(f)) {
            if !resolved_set.contains(req.as_str()) {
                add_diag(
                    rep,
                    "unadmitted_feature_activation",
                    None,
                    Some(&row.id),
                    Some(&pkg.name),
                    format!(
                        "foundation '{}' crate '{}' dropped required portable opt-out feature '{}'",
                        row.id, pkg.name, req
                    ),
                );
            }
        }
    }
}

fn check_features(rep: &mut StackCheckReport, sl: &StackLock, prof: &BuildProfile, meta: &CargoMetadata, closure: &BTreeMap<String, BTreeSet<String>>) {
    for pid in closure.keys() {
        let (Some(pkg), Some(node)) = (meta.packages.get(pid), meta.resolve_nodes.get(pid)) else { continue };
        if (pkg.name == "ftui-runtime" || pkg.name.starts_with("ftui"))
            && node.features.iter().any(|f| f == "asupersync-executor")
            && !prof.features.get(&pkg.name).is_some_and(|fs| fs.iter().any(|f| f == "asupersync-executor"))
        {
            add_diag(rep, "accidental_ftui_executor_activation", None, None, Some(&pkg.name), format!("accidental '{}' feature 'asupersync-executor' in profile '{}'", pkg.name, prof.id));
        }
        if pkg.source.is_none() && pkg.name.starts_with("fpline-") && !node.features.is_empty() {
            let allowed: BTreeSet<&str> = prof.features.get(&pkg.name).map_or_else(BTreeSet::new, |v| v.iter().map(String::as_str).collect());
            for f in node.features.iter().filter(|f| !allowed.contains(f.as_str())) {
                add_diag(rep, "unadmitted_feature_activation", None, None, Some(&pkg.name), format!("workspace '{}' activated undeclared feature '{f}'", pkg.name));
            }
        }
        if pkg.name == "asupersync" && sl.find_by_crate_name("asupersync").is_none() && node.features.iter().any(|f| f == "default") {
            add_diag(rep, "unadmitted_feature_activation", None, None, Some(&pkg.name), "asupersync enabled 'default' feature".into());
        }
    }
}

fn verify_inventory(rep: &mut StackCheckReport, rec: &StackInventory, fresh: &StackInventory) {
    for (field, differs) in [
        ("profile_id", rec.profile_id != fresh.profile_id),
        ("target_triple", rec.target_triple != fresh.target_triple),
        ("milestone", rec.milestone != fresh.milestone),
        ("stage_key", rec.stage_key != fresh.stage_key),
        ("fallbacks", rec.fallbacks != fresh.fallbacks),
        ("invoking_process", rec.invoking_process != fresh.invoking_process),
    ] {
        if differs {
            add_diag(rep, "inventory_profile_mismatch", R500, None, None, format!("inventory {field} differs from selected profile '{}'", fresh.profile_id));
        }
    }
    if rec.lock_digest != fresh.lock_digest { add_diag(rep, "inventory_stale", R500, None, None, format!("Cargo.lock digest changed ({} != {})", rec.lock_digest, fresh.lock_digest)); }
    if rec.stack_lock_digest != fresh.stack_lock_digest { add_diag(rep, "inventory_stale", R500, None, None, "stack_lock_digest changed".into()); }
    if rec.manifest_digest != fresh.manifest_digest || rec.profile_row_digest != fresh.profile_row_digest {
        add_diag(rep, "inventory_manifest_mismatch", R500, None, None, "inventory bound to different build_profiles manifest".into());
    }
    if rec.resolved_graph_digest != fresh.resolved_graph_digest {
        add_diag(rep, "inventory_stale", R500, None, None, "resolved_graph_digest changed".into());
    }
    let decoded_digest = inventory_packages_digest(&rec.packages);
    if rec.inventory_digest != decoded_digest {
        add_diag(rep, "inventory_digest_mismatch", R500, None, None, format!("inventory digest '{}' does not match decoded packages '{decoded_digest}'", rec.inventory_digest));
    }
    if decoded_digest != fresh.inventory_digest || rec.packages != fresh.packages {
        add_diag(rep, "inventory_stale", R500, None, None, format!("inventory packages drifted ({decoded_digest} != {})", fresh.inventory_digest));
    }
}

fn receipt_features(prof: &BuildProfile) -> BTreeMap<String, Vec<String>> {
    prof.features.iter().map(|(package, features)| {
        let mut features = features.clone();
        features.sort();
        features.dedup();
        (package.clone(), features)
    }).collect()
}

fn verify_receipt(rep: &mut StackCheckReport, rec: &ProfileReceipt, mf: &BuildProfilesManifest, prof: &BuildProfile, fresh: &StackInventory) {
    let expected: Vec<_> = std::iter::once("cargo".to_owned())
        .chain(build_isolated_unit_graph_args(prof)).collect();
    if rec.invocation_mode != "isolated" || rec.cargo_argv != expected {
        add_diag(rep, "profile_lacks_resolved_invocation", None, None, None, format!("receipt must record the isolated profile invocation {expected:?}"));
    }
    if rec.profile_id != prof.id { add_diag(rep, "receipt_profile_mismatch", None, None, None, format!("receipt profile '{}' != '{}'", rec.profile_id, prof.id)); }
    if rec.manifest_digest != mf.canonical_digest { add_diag(rep, "receipt_manifest_mismatch", None, None, None, "receipt manifest_digest mismatch".into()); }
    if rec.profile_row_digest != prof.row_digest() { add_diag(rep, "receipt_row_mismatch", None, None, None, "receipt profile_row_digest mismatch".into()); }
    if rec.lock_digest != fresh.lock_digest { add_diag(rep, "receipt_lock_mismatch", None, None, None, "receipt lock_digest mismatch".into()); }
    if rec.resolved_graph_digest != fresh.resolved_graph_digest { add_diag(rep, "receipt_graph_mismatch", None, None, None, "receipt resolved_graph_digest mismatch".into()); }
    if rec.declared_features != receipt_features(prof) { add_diag(rep, "receipt_features_mismatch", None, None, None, "receipt declared_features mismatch".into()); }
}

/// Run the isolated invocation, apply the stack-lock checks, and bind the
/// observed argv and resolved graph before a consumer can use the metadata.
pub(crate) fn verify_live_profile_invocation(
    root: &Path, profiles_src: &str, manifest: &BuildProfilesManifest,
    profile: &BuildProfile, catalog: &LockedWorkspaceMetadata,
) -> Result<(CargoMetadata, String), String> {
    verify_live_profile_graph(root, profiles_src, manifest, profile, catalog)
        .map(|(metadata, digest, _)| (metadata, digest))
}

pub(crate) struct VerifiedProfileUnits {
    pub(crate) metadata: CargoMetadata,
    pub(crate) units: BTreeSet<ProductionUnit>,
    pub(crate) target_cfg: TargetCfg,
    pub(crate) target_cfg_digest: String,
    pub(crate) invocation_digest: String,
}

pub(crate) fn verify_live_profile_units(
    root: &Path, profiles_src: &str, manifest: &BuildProfilesManifest,
    profile: &BuildProfile, catalog: &LockedWorkspaceMetadata,
) -> Result<VerifiedProfileUnits, String> {
    let (metadata, graph_digest, units) = verify_live_profile_graph(root, profiles_src, manifest, profile, catalog)?;
    let cfg = load_target_cfg(root, &profile.target_triple)?;
    let target_cfg = TargetCfg::parse(&cfg)?;
    let target_cfg_digest = blake3_digest(cfg.as_bytes());
    let proof = jobj(vec![
        ("profile_invocation", jstr(graph_digest)),
        ("target", jstr(&profile.target_triple)),
        ("target_cfg", jstr(&target_cfg_digest)),
    ]);
    let invocation_digest = blake3_digest(proof.to_canonical_json().as_bytes());
    Ok(VerifiedProfileUnits { metadata, units, target_cfg, target_cfg_digest, invocation_digest })
}

fn verify_live_profile_graph(
    root: &Path, profiles_src: &str, manifest: &BuildProfilesManifest,
    profile: &BuildProfile, catalog: &LockedWorkspaceMetadata,
) -> Result<(CargoMetadata, String, BTreeSet<ProductionUnit>), String> {
    let lock_path = root.join("Cargo.lock");
    let lock = fs::read(&lock_path).map_err(|e| format!("Cargo.lock: {e}"))?;
    let graph = load_isolated_profile_graph(profile, catalog, root)?;
    if fs::read(&lock_path).map_err(|e| format!("Cargo.lock: {e}"))? != lock {
        return Err("Cargo.lock changed during isolated profile resolution".into());
    }
    let meta = parse_projected_cargo_metadata_json(&graph.metadata, None)?;
    require_all_profile_roots(&meta, profile)?;
    require_receipt_profile_graph(&meta, profile)?;
    for (binary, spec) in &profile.process {
        let id = meta.profile_package_id(&spec.package)?;
        if !meta.packages[id].bin_targets.contains(binary) {
            return Err(format!("isolated profile {} lacks binary {binary} in {}", profile.id, spec.package));
        }
    }
    let stack_lock = fs::read_to_string(root.join("franken-stack.lock")).map_err(|e| format!("franken-stack.lock: {e}"))?;
    let toolchain = fs::read_to_string(root.join("rust-toolchain.toml")).map_err(|e| format!("rust-toolchain.toml: {e}"))?;
    let mut report = evaluate_stack_lock_with_graph(&StackCheckInput {
        stack_lock_src: &stack_lock, toolchain_src: &toolchain, profiles_src,
        profile_id: Some(&profile.id), metadata_src: Some(&graph.metadata), lock_bytes: Some(&lock),
        inventory_src: None, receipt_src: None, fixture_root: None, as_of_date: None,
        require_fresh: false, require_resolved_invocation: true,
    }, true);
    let refusal = |report: &StackCheckReport| report.diagnostics.iter()
        .map(|d| format!("{}: {}", d.code, d.detail)).collect::<Vec<_>>().join("; ");
    if !report.passed() {
        return Err(refusal(&report));
    }
    let fresh = report.inventory.take().ok_or("isolated invocation has no inventory")?;
    let receipt = ProfileReceipt {
        invocation_mode: "isolated".into(), cargo_argv: graph.unit_graph_argv,
        profile_id: fresh.profile_id.clone(), manifest_digest: fresh.manifest_digest.clone(),
        profile_row_digest: fresh.profile_row_digest.clone(), lock_digest: fresh.lock_digest.clone(),
        resolved_graph_digest: fresh.resolved_graph_digest.clone(), declared_features: receipt_features(profile),
    };
    verify_receipt(&mut report, &receipt, manifest, profile, &fresh);
    if !report.passed() {
        return Err(refusal(&report));
    }
    let proof = jobj(vec![
        ("argv", jstr_arr(&receipt.cargo_argv)), ("graph", jstr(receipt.resolved_graph_digest)),
        ("lock", jstr(receipt.lock_digest)), ("manifest", jstr(receipt.manifest_digest)),
        ("row", jstr(receipt.profile_row_digest)), ("units", jstr(graph.unit_graph_digest)),
    ]);
    Ok((meta, blake3_digest(proof.to_canonical_json().as_bytes()), graph.production_units))
}

// ============================================================================
// Read Surface (`stack show`), Fixture Suite Verification, and CLI Entrypoint
// ============================================================================

pub fn render_stack_show_json(sl: &StackLock, row_filter: Option<&str>, as_of: &str) -> Result<JsonValue, String> {
    let as_of_d = parse_ymd_days(as_of)?;
    let mut rows = Vec::new();
    for r in sl.rows.values() {
        if let Some(w) = row_filter && r.id != w { continue; }
        let age = as_of_d - parse_ymd_days(&r.last_verified)?;
        let stale = age > parse_cadence_days(&r.cadence)?;
        rows.push(jobj(vec![
            ("admission_gate", jstr(&r.admission_gate)), ("age_days", jnum(age)),
            ("cadence", jstr(&r.cadence)), ("checksum", jstr(&r.checksum)),
            ("confined_to", jstr_arr(&r.confined_to)), ("drift_gate", jstr(&r.drift_gate)),
            ("fallback", jstr(&r.fallback)), ("git_rev", jstr(&r.git_rev)), ("id", jstr(&r.id)),
            ("kill", jstr(&r.kill)), ("last_verified", jstr(&r.last_verified)),
            ("name", jstr(&r.name)), ("pin", jstr(&r.pin)), ("posture", jstr(&r.posture)),
            ("source", jstr(&r.source)), ("stale", JsonValue::Bool(stale)), ("toolchain", jstr(&r.toolchain)),
        ]));
    }
    if let Some(w) = row_filter && rows.is_empty() { return Err(format!("row '{w}' not found")); }
    Ok(jobj(vec![
        ("as_of", jstr(as_of)), ("rows", JsonValue::Array(rows)),
        ("schema", jnum(sl.schema)), ("stack_lock_digest", jstr(&sl.canonical_digest)),
    ]))
}

#[derive(Debug, Clone)]
pub struct StackFixtureSummary {
    pub pinned_files_verified: usize,
    pub cases_passed: usize,
    pub cases_failed: usize,
    pub failures: Vec<String>,
}

pub fn verify_bd_005_fixture_suite(repo: &Path, fdir: &Path) -> Result<StackFixtureSummary, String> {
    let manifest_src = fs::read_to_string(fdir.join("manifest.json")).map_err(|e| e.to_string())?;
    verify_bd_005_manifest_str(repo, fdir, &manifest_src)
}

pub(crate) fn verify_bd_005_manifest_str(repo: &Path, fdir: &Path, manifest_src: &str) -> Result<StackFixtureSummary, String> {
    let doc = parse_json(manifest_src)?;
    let resolve = |raw: &str| { let p = fdir.join(raw); if p.exists() { p } else { repo.join(raw) } };
    let (mut pinned_ok, mut passed, mut failed, mut failures) = (0usize, 0usize, 0usize, Vec::new());

    // Verify top-level stack_lock_digest (against pinned 3-row fixture lock, decoupled from live lock)
    // and manifest_digest pins against registries/build_profiles.toml.
    let pinned_three_row_sl = parse_stack_lock_toml(
        &fs::read_to_string(fdir.join("locks/stack_m0_three_rows.lock")).map_err(|e| e.to_string())?,
    )?;
    match doc.get("stack_lock_digest").and_then(JsonValue::as_str) {
        Some(exp) if exp == pinned_three_row_sl.canonical_digest => {}
        Some(exp) => failures.push(format!("manifest.stack_lock_digest mismatch ({exp} != {})", pinned_three_row_sl.canonical_digest)),
        None => failures.push("manifest missing stack_lock_digest pin".into()),
    }
    let live_mf = validate_build_profiles_schema(&fs::read_to_string(repo.join("registries/build_profiles.toml")).map_err(|e| e.to_string())?)?;
    match doc.get("manifest_digest").and_then(JsonValue::as_str) {
        Some(exp) if exp == live_mf.canonical_digest => {}
        Some(exp) => failures.push(format!("manifest.manifest_digest mismatch ({exp} != {})", live_mf.canonical_digest)),
        None => failures.push("manifest missing manifest_digest pin".into()),
    }

    for (rel, ev) in doc.get("pinned_files").and_then(JsonValue::as_object).ok_or("missing pinned_files")? {
        let Some(exp) = ev.as_str() else { failures.push(format!("{rel}: non-string digest")); continue; };
        match fs::read(fdir.join(rel)) {
            Ok(b) if blake3_digest(&b) == exp => pinned_ok += 1,
            Ok(b) => failures.push(format!("{rel}: BLAKE3 mismatch ({exp} != {})", blake3_digest(&b))),
            Err(e) => failures.push(format!("{rel}: {e}")),
        }
    }
    let mut clean_profile_reports: BTreeMap<String, StackCheckReport> = BTreeMap::new();
    for c in doc.get("cases").and_then(JsonValue::as_array).ok_or("missing cases")? {
        let cid = c.get("id").and_then(JsonValue::as_str).unwrap_or("?");
        let exp_exit = match c.get("expected_exit") { Some(JsonValue::Number(n)) => n.parse::<u8>().unwrap_or(0), _ => 0 };
        let exp_ref = c.get("expected_refusal").and_then(JsonValue::as_str);
        if c.get("kind").and_then(JsonValue::as_str) == Some("check_cx") {
            let sr = c.get("source_root").and_then(JsonValue::as_str).ok_or("missing source_root")?;
            let mut r = match crate::check_cx::scan_cx_directory(&resolve(sr), false) {
                Ok(r) => r,
                Err(e) => { failed += 1; failures.push(format!("case '{cid}': {e}")); continue; }
            };
            if let Some(mrel) = c.get("metadata").and_then(JsonValue::as_str) {
                let msrc = fs::read_to_string(resolve(mrel)).map_err(|e| format!("{cid}.metadata: {e}"))?;
                let meta = parse_cargo_metadata_json(&msrc, Some(fdir)).map_err(|e| format!("{cid}.metadata: {e}"))?;
                let prof = c.get("profile_id").and_then(JsonValue::as_str).and_then(|pid| live_mf.profiles.get(pid));
                r.identity_violations = check_single_asupersync_identity(&meta, prof);
            }
            if r.exit_code() == exp_exit
                && exp_ref.is_none_or(|x| r.refusal_codes().contains(x))
                && c.get("expected_crate").and_then(JsonValue::as_str).is_none_or(|ec| r.violations.iter().any(|v| v.crate_name == ec))
            {
                passed += 1;
            } else {
                failed += 1;
                failures.push(format!("case '{cid}': exit={} refusals={:?}", r.exit_code(), r.refusal_codes()));
            }
            continue;
        }
        let read_s = |k: &str, def: &str| fs::read_to_string(resolve(c.get(k).and_then(JsonValue::as_str).unwrap_or(def))).map_err(|e| format!("{cid}.{k}: {e}"));
        let opt_s = |k: &str| -> Result<Option<String>, String> { c.get(k).and_then(JsonValue::as_str).map(|r| fs::read_to_string(resolve(r)).map_err(|e| format!("{cid}.{k}: {e}"))).transpose() };
        let opt_b = |k: &str| -> Result<Option<Vec<u8>>, String> { c.get(k).and_then(JsonValue::as_str).map(|r| fs::read(resolve(r)).map_err(|e| format!("{cid}.{k}: {e}"))).transpose() };
        let (sl, tc, pr) = (read_s("stack_lock", "locks/stack_m0_three_rows.lock")?, read_s("toolchain", "rust-toolchain.toml")?, read_s("profiles", "registries/build_profiles.toml")?);
        let (meta, lock, inv, rec) = (opt_s("metadata")?, opt_b("lock")?, opt_s("inventory")?, opt_s("receipt")?);
        let rep = evaluate_stack_lock(&StackCheckInput {
            stack_lock_src: &sl, toolchain_src: &tc, profiles_src: &pr,
            profile_id: c.get("profile_id").and_then(JsonValue::as_str),
            metadata_src: meta.as_deref(), lock_bytes: lock.as_deref(),
            inventory_src: inv.as_deref(), receipt_src: rec.as_deref(), fixture_root: Some(fdir),
            as_of_date: c.get("as_of").and_then(JsonValue::as_str).or(Some("2026-11-30")),
            require_fresh: c.get("require_fresh").and_then(JsonValue::as_bool).unwrap_or(false),
            require_resolved_invocation: c.get("require_resolved_invocation").and_then(JsonValue::as_bool).unwrap_or(false),
        });
        let ok = rep.exit_code() == exp_exit
            && exp_ref.is_none_or(|x| rep.has_refusal(x))
            && c.get("expected_warning_refusal").and_then(JsonValue::as_str).is_none_or(|x| rep.has_warning_refusal(x))
            && c.get("expected_diagnostic").and_then(JsonValue::as_str).is_none_or(|x| rep.has_diagnostic(x))
            && c.get("expected_inventory_digest").and_then(JsonValue::as_str).is_none_or(|x| rep.inventory_digest.as_deref() == Some(x))
            && (!c.get("expect_second_identities_retained").and_then(JsonValue::as_bool).unwrap_or(false) || rep.second_identities.len() >= 2);
        if ok {
            passed += 1;
            if exp_exit == 0 && c.get("receipt").is_some()
                && let Some(pid) = c.get("profile_id").and_then(JsonValue::as_str)
            {
                clean_profile_reports.entry(pid.to_owned()).or_insert(rep);
            }
        } else {
            failed += 1;
            failures.push(format!("case '{cid}': got exit={} refusals={:?} warns={:?} diags={:?}", rep.exit_code(), rep.refusal_codes, rep.warning_refusal_codes, rep.diagnostics.iter().map(|d| &d.code).collect::<Vec<_>>()));
        }
    }
    // Verify all expected_inventories pins (stage_key, inventory_digest, resolved_graph_digest, lock_digest).
    for (pid, ev) in doc.get("expected_inventories").and_then(JsonValue::as_object).ok_or("missing expected_inventories")? {
        let Some(rep) = clean_profile_reports.get(pid) else {
            failures.push(format!("expected_inventories.{pid}: no passing clean receipt case evaluated"));
            continue;
        };
        for (field, got) in [
            ("stage_key", rep.stage_key.as_deref()),
            ("inventory_digest", rep.inventory_digest.as_deref()),
            ("resolved_graph_digest", rep.resolved_graph_digest.as_deref()),
            ("lock_digest", rep.lock_digest.as_deref()),
        ] {
            match ev.get(field).and_then(JsonValue::as_str) {
                Some(exp) if got == Some(exp) => {}
                Some(exp) => failures.push(format!("expected_inventories.{pid}.{field} mismatch ({exp} != {got:?})")),
                None => failures.push(format!("expected_inventories.{pid} missing pin `{field}`")),
            }
        }
    }
    Ok(StackFixtureSummary { pinned_files_verified: pinned_ok, cases_passed: passed, cases_failed: failed, failures })
}

fn run_live_profiles(base: &StackCheckInput<'_>, selected: Option<&str>, json_out: bool) -> ExitCode {
    let repo_root = Path::new(".");
    let manifest = match validate_build_profiles_schema(base.profiles_src) {
        Ok(manifest) => manifest,
        Err(error) => { eprintln!("check-stack-lock: {error}"); return ExitCode::FAILURE; }
    };
    if let Some(id) = selected && !manifest.profiles.contains_key(id) {
        eprintln!("check-stack-lock: profile '{id}' not declared");
        return ExitCode::FAILURE;
    }
    let catalog = match load_locked_workspace_metadata(repo_root) {
        Ok(catalog) => catalog,
        Err(error) => { eprintln!("check-stack-lock: locked workspace metadata: {error}"); return ExitCode::FAILURE; }
    };
    let pins = evaluate_stack_lock(base);
    let mut code = pins.exit_code();
    let mut reports = Vec::new();
    for profile in manifest.profiles.values().filter(|profile| selected.is_none_or(|id| profile.id == id)) {
        let row = if let Some(inactive) = inactive_profile_row(Some(&catalog), profile, "profile_id") {
            inactive
        } else {
            match load_isolated_profile_graph(profile, &catalog, repo_root) {
                Ok(graph) => {
                    let report = evaluate_stack_lock_with_graph(&StackCheckInput {
                        profile_id: Some(&profile.id), metadata_src: Some(&graph.metadata),
                        require_resolved_invocation: true, ..*base
                    }, true);
                    code = code.max(report.exit_code());
                    let JsonValue::Object(mut row) = report.to_json_value() else { unreachable!() };
                    row.insert("invocation".into(), jstr(graph.metadata_invocation));
                    row.insert("unit_graph_invocation".into(), jstr(graph.unit_graph_invocation));
                    row.insert("unit_graph_digest".into(), jstr(graph.unit_graph_digest));
                    row.insert("inventory".into(), report.inventory.as_ref().map_or(JsonValue::Null, StackInventory::to_json_value));
                    JsonValue::Object(row)
                }
                Err(error) => {
                    code = code.max(1);
                    jobj(vec![("profile_id", jstr(&profile.id)), ("verdict", jstr("FAIL")),
                        ("reason", jstr(error))])
                }
            }
        };
        if !json_out { println!("check-stack-lock: {}", row.to_canonical_json()); }
        reports.push(row);
    }
    let verdict = if code == 0 { profile_rows_verdict(&reports) } else { "FAIL" };
    if json_out {
        println!("{}", jobj(vec![
            ("activation_history", jstr("current_workspace_snapshot_only")),
            ("check", jstr("check-stack-lock")),
            ("evidence_class", jstr("live")),
            ("profiles_digest", jstr(&manifest.canonical_digest)),
            ("pins", pins.to_json_value()),
            ("profiles", JsonValue::Array(reports)),
            ("verdict", jstr(verdict)),
        ]).to_canonical_json());
    } else {
        for diagnostic in pins.diagnostics.iter().chain(&pins.warnings) {
            eprintln!("check-stack-lock: {} [{}] {}", diagnostic.severity, diagnostic.code, diagnostic.detail);
        }
    }
    ExitCode::from(if verdict == "FAIL" { code.max(1) } else { 0 })
}

pub fn run(args: &[String]) -> ExitCode {
    let (mut sl_p, mut tc_p, mut pr_p) = (PathBuf::from("franken-stack.lock"), PathBuf::from("rust-toolchain.toml"), PathBuf::from("registries/build_profiles.toml"));
    let (mut prof_id, mut meta_p, mut lock_p, mut inv_p, mut rec_p, mut fix_root, mut as_of, mut gen_out, mut row_f, mut verify_dir) =
        (None, None, None, None, None, None, None, None, None, None);
    let (mut req_fresh, mut req_res, mut show, mut json_out, mut live, mut i) =
        (false, false, false, false, false, 0usize);

    while i < args.len() {
        let next = |i: &mut usize, f: &str| -> Result<String, ExitCode> {
            *i += 1;
            args.get(*i).cloned().ok_or_else(|| { eprintln!("check-stack-lock: {f} requires a value"); ExitCode::from(2) })
        };
        match args[i].as_str() {
            "-h" | "--help" => {
                eprintln!("Usage: xtask check-stack-lock [--stack-lock <f>] [--toolchain <f>] [--profiles <f>] [--profile <id>] [--metadata <f>] [--lock <f>] [--inventory <f>] [--receipt <f>] [--fixture-root <dir>] [--as-of YYYY-MM-DD] [--require-fresh] [--require-resolved-invocation] [--generate-inventory <out|->] [--show [--row FD-...]] [--verify] [--verify-fixtures <dir>] [--live] [--json]");
                return ExitCode::SUCCESS;
            }
            "--stack-lock" => match next(&mut i, "--stack-lock") { Ok(v) => sl_p = PathBuf::from(v), Err(c) => return c },
            "--toolchain" => match next(&mut i, "--toolchain") { Ok(v) => tc_p = PathBuf::from(v), Err(c) => return c },
            "--profiles" => match next(&mut i, "--profiles") { Ok(v) => pr_p = PathBuf::from(v), Err(c) => return c },
            "--profile" => match next(&mut i, "--profile") { Ok(v) => prof_id = Some(v), Err(c) => return c },
            "--metadata" => match next(&mut i, "--metadata") { Ok(v) => meta_p = Some(PathBuf::from(v)), Err(c) => return c },
            "--lock" => match next(&mut i, "--lock") { Ok(v) => lock_p = Some(PathBuf::from(v)), Err(c) => return c },
            "--inventory" => match next(&mut i, "--inventory") { Ok(v) => inv_p = Some(PathBuf::from(v)), Err(c) => return c },
            "--receipt" => match next(&mut i, "--receipt") { Ok(v) => rec_p = Some(PathBuf::from(v)), Err(c) => return c },
            "--fixture-root" => match next(&mut i, "--fixture-root") { Ok(v) => fix_root = Some(PathBuf::from(v)), Err(c) => return c },
            "--as-of" => match next(&mut i, "--as-of") { Ok(v) => as_of = Some(v), Err(c) => return c },
            "--generate-inventory" => match next(&mut i, "--generate-inventory") { Ok(v) => gen_out = Some(PathBuf::from(v)), Err(c) => return c },
            "--row" => match next(&mut i, "--row") { Ok(v) => row_f = Some(v), Err(c) => return c },
            "--verify-fixtures" => match next(&mut i, "--verify-fixtures") { Ok(v) => verify_dir = Some(PathBuf::from(v)), Err(c) => return c },
            "--require-fresh" => req_fresh = true,
            "--require-resolved-invocation" => req_res = true,
            "--show" => show = true,
            "--verify" => {}
            "--live" => live = true,
            "--json" => json_out = true,
            other => { eprintln!("check-stack-lock: unknown argument `{other}`"); return ExitCode::from(2); }
        }
        i += 1;
    }
    if live && (meta_p.is_some() || lock_p.is_some() || inv_p.is_some() || rec_p.is_some()
        || fix_root.is_some() || gen_out.is_some() || verify_dir.is_some() || show || row_f.is_some())
    {
        eprintln!("check-stack-lock: --live requires the workspace lock and excludes fixture, receipt, inventory, and show inputs");
        return ExitCode::from(2);
    }

    if let Some(fdir) = verify_dir {
        return match verify_bd_005_fixture_suite(Path::new("."), &fdir) {
            Ok(s) => {
                let ok = s.cases_failed == 0 && s.failures.is_empty();
                if json_out {
                    println!("{}", jobj(vec![
                        ("cases_failed", jnum(s.cases_failed)), ("cases_passed", jnum(s.cases_passed)),
                        ("failures", jstr_arr(&s.failures)), ("pinned_files_verified", jnum(s.pinned_files_verified)),
                        ("verdict", jstr(if ok { "PASS" } else { "FAIL" })),
                    ]).to_canonical_json());
                } else if ok { println!("check-stack-lock --verify-fixtures: OK (pinned={}, cases={})", s.pinned_files_verified, s.cases_passed); }
                else { for f in &s.failures { eprintln!("check-stack-lock --verify-fixtures: FAIL: {f}"); } }
                if ok { ExitCode::SUCCESS } else { ExitCode::FAILURE }
            }
            Err(e) => { eprintln!("check-stack-lock --verify-fixtures: FAIL: {e}"); ExitCode::FAILURE }
        };
    }

    let read_req = |p: &Path| fs::read_to_string(p).map_err(|e| format!("failed reading {}: {e}", p.display()));
    let sl_src = match read_req(&sl_p) { Ok(s) => s, Err(e) => { eprintln!("check-stack-lock: {e}"); return ExitCode::FAILURE; } };

    if show {
        let sl = match parse_stack_lock_toml(&sl_src) { Ok(s) => s, Err(e) => { eprintln!("check-stack-lock --show: FAIL: {e}"); return ExitCode::from(EXIT_REFUSAL_5XX); } };
        let rd = as_of.unwrap_or_else(today_utc_ymd);
        return match render_stack_show_json(&sl, row_f.as_deref(), &rd) {
            Ok(jv) => {
                if json_out { println!("{}", jv.to_canonical_json()); }
                else {
                    println!("stack show (schema={}, digest={}, as_of={}):", sl.schema, sl.canonical_digest, rd);
                    for r in sl.rows.values().filter(|r| row_f.as_deref().is_none_or(|w| r.id == w)) {
                        println!("  {} | {} | {} | pin={} | gate={} | cadence={} | last_verified={}", r.id, r.name, r.posture, r.pin, r.admission_gate, r.cadence, r.last_verified);
                    }
                }
                ExitCode::SUCCESS
            }
            Err(e) => { eprintln!("check-stack-lock --show: FAIL: {e}"); ExitCode::FAILURE }
        };
    }

    if let Some(out_p) = gen_out {
        let (Some(mp), Some(lp)) = (meta_p, lock_p) else {
            eprintln!("check-stack-lock: --generate-inventory requires --metadata and --lock");
            return ExitCode::from(2);
        };
        let inv = (|| -> Result<StackInventory, String> {
            let sl = parse_stack_lock_toml(&sl_src)?;
            let mf = validate_build_profiles_schema(&read_req(&pr_p)?)?;
            let pid = prof_id.as_deref().unwrap_or("m0");
            let prof = mf.profiles.get(pid).ok_or_else(|| format!("profile '{pid}' not found"))?;
            let meta = parse_projected_cargo_metadata_json(&read_req(&mp)?, fix_root.as_deref())?;
            require_all_profile_roots(&meta, prof)?;
            let lb = fs::read(&lp).map_err(|e| format!("failed reading {}: {e}", lp.display()))?;
            let lcs = parse_cargo_lock_checksums(std::str::from_utf8(&lb).map_err(|e| e.to_string())?)?;
            Ok(generate_profile_inventory(&sl, &mf, prof, &meta, &lb, &lcs))
        })();
        return match inv {
            Ok(inv) => {
                let s = format!("{}\n", inv.to_json_value().to_canonical_json());
                if out_p.as_os_str() == "-" { print!("{s}"); }
                else {
                    if let Some(par) = out_p.parent() && !par.as_os_str().is_empty() { let _ = fs::create_dir_all(par); }
                    if let Err(e) = fs::write(&out_p, s.as_bytes()) { eprintln!("check-stack-lock: write failed: {e}"); return ExitCode::FAILURE; }
                    if json_out { println!("{}", inv.to_json_value().to_canonical_json()); }
                    else { println!("check-stack-lock: wrote {} (profile={}, digest={})", out_p.display(), inv.profile_id, inv.inventory_digest); }
                }
                ExitCode::SUCCESS
            }
            Err(e) => { eprintln!("check-stack-lock: FAIL: {e}"); ExitCode::FAILURE }
        };
    }

    let (tc_src, pr_src) = match (read_req(&tc_p), read_req(&pr_p)) {
        (Ok(t), Ok(p)) => (t, p),
        (Err(e), _) | (_, Err(e)) => { eprintln!("check-stack-lock: {e}"); return ExitCode::FAILURE; }
    };
    if live {
        let lock = match fs::read("Cargo.lock") {
            Ok(lock) => lock,
            Err(error) => { eprintln!("check-stack-lock: Cargo.lock: {error}"); return ExitCode::FAILURE; }
        };
        return run_live_profiles(&StackCheckInput {
            stack_lock_src: &sl_src, toolchain_src: &tc_src, profiles_src: &pr_src,
            profile_id: None, metadata_src: None, lock_bytes: Some(&lock),
            inventory_src: None, receipt_src: None, fixture_root: None,
            as_of_date: as_of.as_deref(), require_fresh: req_fresh,
            require_resolved_invocation: false,
        }, prof_id.as_deref(), json_out);
    }
    let read_opt_s = |p: Option<PathBuf>| -> Result<Option<String>, String> { p.map(|x| read_req(&x)).transpose() };
    let (meta_src, inv_src, rec_src) = match (read_opt_s(meta_p), read_opt_s(inv_p), read_opt_s(rec_p)) {
        (Ok(m), Ok(iv), Ok(r)) => (m, iv, r),
        (Err(e), _, _) | (_, Err(e), _) | (_, _, Err(e)) => { eprintln!("check-stack-lock: {e}"); return ExitCode::FAILURE; }
    };
    let effective_lock_p = lock_p.or_else(|| {
        if meta_src.is_some() { return None; }
        let def = sl_p.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or_else(|| Path::new(".")).join("Cargo.lock");
        def.is_file().then_some(def)
    });
    let lock_bytes = match effective_lock_p.map(|p| fs::read(&p).map_err(|e| format!("failed reading {}: {e}", p.display()))).transpose() {
        Ok(b) => b,
        Err(e) => { eprintln!("check-stack-lock: {e}"); return ExitCode::FAILURE; }
    };

    let rep = evaluate_stack_lock(&StackCheckInput {
        stack_lock_src: &sl_src, toolchain_src: &tc_src, profiles_src: &pr_src,
        profile_id: prof_id.as_deref(), metadata_src: meta_src.as_deref(),
        lock_bytes: lock_bytes.as_deref(), inventory_src: inv_src.as_deref(),
        receipt_src: rec_src.as_deref(), fixture_root: fix_root.as_deref(),
        as_of_date: as_of.as_deref(), require_fresh: req_fresh, require_resolved_invocation: req_res,
    });
    if json_out {
        println!("{}", rep.to_json_value().to_canonical_json());
    } else {
        for w in &rep.warnings { eprintln!("check-stack-lock: WARN [{}] {} — {}", w.refusal_code.as_deref().unwrap_or(&w.code), w.code, w.detail); }
        if rep.passed() {
            println!("check-stack-lock: OK (stack_lock_digest={}, manifest_digest={}, profile={}, elapsed_ms={})",
                rep.stack_lock_digest.as_deref().unwrap_or("none"), rep.manifest_digest.as_deref().unwrap_or("none"),
                rep.profile_id.as_deref().unwrap_or("all"), rep.elapsed_ms);
        } else {
            for d in &rep.diagnostics { eprintln!("check-stack-lock: FAIL [{}] {} — {}", d.refusal_code.as_deref().unwrap_or(&d.code), d.code, d.detail); }
        }
    }
    ExitCode::from(rep.exit_code())
}

// ============================================================================
// Unit, Property, Metamorphic, Golden & Performance Tests (BD-005)
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    fn repo_root() -> &'static Path {
        Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("xtask under workspace root")
    }
    fn read_fix(rel: &str) -> String {
        let f = repo_root().join("data/fixtures/bd-005").join(rel);
        fs::read_to_string(if f.exists() { f } else { repo_root().join(rel) }).expect(rel)
    }
    fn fixture_input<'a>(sl: &'a str, tc: &'a str, pr: &'a str) -> StackCheckInput<'a> {
        StackCheckInput {
            stack_lock_src: sl, toolchain_src: tc, profiles_src: pr, profile_id: None,
            metadata_src: None, lock_bytes: None, inventory_src: None, receipt_src: None,
            fixture_root: None, as_of_date: Some("2026-11-30"),
            require_fresh: false, require_resolved_invocation: false,
        }
    }

    fn eval_fix(input: StackCheckInput<'_>) -> StackCheckReport {
        evaluate_stack_lock(&StackCheckInput {
            fixture_root: Some(&repo_root().join("data/fixtures/bd-005")),
            ..input
        })
    }

    fn pinned_three_row_lock() -> String {
        read_fix("locks/stack_m0_three_rows.lock")
    }

    /// The live `franken-stack.lock` with its FD-AS-00 row taken from the fixture world. `metadata/m0_clean.json`
    /// and `locks/m0.lock` take asupersync from crates.io, as the live row did until BD-950 moved it to consume-git;
    /// `stack_m0_three_rows.lock` keeps that earlier row. Every other row stays live, so a control on the live
    /// FD-CORE-00 row still tests the live row.
    fn live_lock_with_fixture_fd_as_00() -> String {
        fn fd_as_00_row(lock: &str) -> std::ops::Range<usize> {
            let start = lock
                .find("[[foundation]]\nid = \"FD-AS-00\"\n")
                .expect("FD-AS-00 row");
            let end = lock[start + 1..]
                .find("[[foundation]]\n")
                .map_or(lock.len(), |at| start + 1 + at);
            start..end
        }
        let fixture = pinned_three_row_lock();
        let row = &fixture[fd_as_00_row(&fixture)];
        assert!(
            row.contains("posture = \"consume-registry\""),
            "fixture FD-AS-00 row is the registry row"
        );
        let mut live = read_fix("franken-stack.lock");
        let at = fd_as_00_row(&live);
        live.replace_range(at, row);
        live
    }

    #[test]
    fn live_stack_graph_keeps_profile_dependencies_but_excludes_an_unrelated_member() {
        let profiles = validate_build_profiles_schema(&read_fix("registries/build_profiles.toml")).unwrap();
        let profile = &profiles.profiles["m0"];
        let mut meta = parse_cargo_metadata_json(&read_fix("metadata/m0_clean.json"), Some(repo_root())).unwrap();
        let cli_id = meta.profile_package_id("fpline-cli").unwrap().to_owned();
        let mut unrelated = meta.packages[&cli_id].clone();
        unrelated.name = "fpline-unrelated".into();
        unrelated.id = "unrelated-workspace-member".into();
        let mut node = meta.resolve_nodes[&cli_id].clone();
        node.id = unrelated.id.clone();
        meta.workspace_members.insert(unrelated.id.clone());
        meta.resolve_nodes.insert(unrelated.id.clone(), node);
        meta.packages.insert(unrelated.id.clone(), unrelated);

        retain_live_profile_graph(&mut meta, profile).unwrap();
        assert!(!meta.packages.contains_key("unrelated-workspace-member"));
        assert!(!meta.resolve_nodes.contains_key("unrelated-workspace-member"));
        assert!(meta.packages.values().any(|package| package.name == "fsqlite"));
        assert!(meta.packages.values().any(|package| package.name == "ring"));
    }

    #[test]
    fn receipt_graph_requires_selected_features_and_excludes_unrelated_nodes() {
        let profiles = validate_build_profiles_schema(&read_fix("registries/build_profiles.toml")).unwrap();
        let profile = &profiles.profiles["m0"];
        let meta = parse_cargo_metadata_json(&read_fix("metadata/m0_clean.json"), Some(repo_root())).unwrap();
        require_receipt_profile_graph(&meta, profile).unwrap();

        let id = meta.profile_package_id("fpline-cli").unwrap();
        let mut missing_feature = meta.clone();
        missing_feature.resolve_nodes.get_mut(id).unwrap().features.clear();
        assert!(require_receipt_profile_graph(&missing_feature, profile).unwrap_err().contains("fpline-cli/m0"));

        let mut unrelated = meta.clone();
        let mut package = meta.packages[id].clone();
        package.id = "unrelated".into();
        package.name = "fpline-unrelated".into();
        let mut node = meta.resolve_nodes[id].clone();
        node.id = package.id.clone();
        unrelated.workspace_members.insert(package.id.clone());
        unrelated.packages.insert(package.id.clone(), package);
        unrelated.resolve_nodes.insert(node.id.clone(), node);
        assert!(require_receipt_profile_graph(&unrelated, profile).unwrap_err().contains("outside the selected profile closure"));
    }

    #[test]
    fn unresolved_or_incomplete_metadata_cannot_publish_stack_inventory() {
        let sl = pinned_three_row_lock();
        let tc = read_fix("rust-toolchain.toml");
        let profiles = read_fix("registries/build_profiles.toml");
        let clean = read_fix("metadata/m0_clean.json");
        let lock = read_fix("locks/m0.lock");
        let JsonValue::Object(mut unresolved) = parse_json(&clean).unwrap() else { panic!("metadata object") };
        unresolved.insert("resolve".into(), JsonValue::Null);
        let JsonValue::Object(mut partial) = parse_json(&clean).unwrap() else { panic!("metadata object") };
        let JsonValue::Array(packages) = partial.get_mut("packages").unwrap() else { panic!("metadata packages") };
        let Some(JsonValue::Object(cli)) = packages.iter_mut()
            .find(|pkg| pkg.get("name").and_then(JsonValue::as_str) == Some("fpline-cli"))
        else { panic!("fixture CLI process package") };
        cli.insert("name".into(), jstr("unrelated-helper"));

        let fixture = repo_root().join("data/fixtures/bd-005");
        let root = std::env::temp_dir().join(format!("fpline-stack-incomplete-roots-{}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        for (label, metadata) in [("unresolved", unresolved), ("partial", partial)] {
            let text = JsonValue::Object(metadata).to_canonical_json();
            let report = eval_fix(StackCheckInput {
                profile_id: Some("m0"),
                metadata_src: Some(&text),
                lock_bytes: Some(lock.as_bytes()),
                require_resolved_invocation: true,
                ..fixture_input(&sl, &tc, &profiles)
            });
            assert!(report.has_diagnostic("profile_lacks_resolved_invocation"), "{label}: {:?}", report.diagnostics);
            assert!(report.resolved_graph_digest.is_none() && report.inventory_digest.is_none(), "{label}");

            let metadata_path = root.join(format!("{label}.json"));
            let out_path = root.join(format!("{label}-inventory.json"));
            fs::write(&metadata_path, text).unwrap();
            let args = [
                "--generate-inventory", out_path.to_str().unwrap(), "--metadata", metadata_path.to_str().unwrap(),
                "--stack-lock", fixture.join("locks/stack_m0_three_rows.lock").to_str().unwrap(),
                "--profiles", repo_root().join("registries/build_profiles.toml").to_str().unwrap(),
                "--lock", fixture.join("locks/m0.lock").to_str().unwrap(), "--fixture-root", fixture.to_str().unwrap(),
            ].map(str::to_owned);
            assert_eq!(run(&args), ExitCode::FAILURE, "{label}");
            assert!(!out_path.exists(), "{label}");
        }
    }

    #[test]
    fn pin_checksum_bitflip() {
        let (sl, tc, pr, meta, lock) = (pinned_three_row_lock(), read_fix("rust-toolchain.toml"), read_fix("registries/build_profiles.toml"), read_fix("metadata/m0_clean.json"), read_fix("locks/bitflip_asupersync.lock"));
        let r = eval_fix(StackCheckInput {
            profile_id: Some("m0"),
            metadata_src: Some(&meta),
            lock_bytes: Some(lock.as_bytes()),
            ..fixture_input(&sl, &tc, &pr)
        });
        assert_eq!(r.exit_code(), 8);
        assert!(r.has_refusal(REFUSAL_STACK_LOCK_MISMATCH) && r.has_diagnostic("pin_checksum_mismatch"));
    }

    #[test]
    fn pin_wrong_source() {
        let (sl, tc, pr, meta, lock) = (pinned_three_row_lock(), read_fix("rust-toolchain.toml"), read_fix("registries/build_profiles.toml"), read_fix("metadata/wrong_source_git_asupersync.json"), read_fix("locks/m0.lock"));
        let r = eval_fix(StackCheckInput {
            profile_id: Some("m0"),
            metadata_src: Some(&meta),
            lock_bytes: Some(lock.as_bytes()),
            ..fixture_input(&sl, &tc, &pr)
        });
        assert_eq!(r.exit_code(), 8);
        assert!(r.has_refusal(REFUSAL_STACK_LOCK_MISMATCH) && r.has_diagnostic("pin_wrong_source"));
    }

    #[test]
    fn pin_rev_mismatch() {
        let (sl, tc, pr, meta, lock) = (pinned_three_row_lock(), read_fix("rust-toolchain.toml"), read_fix("registries/build_profiles.toml"), read_fix("metadata/ancestor_fsqlite.json"), read_fix("locks/ancestor_fsqlite.lock"));
        let r = eval_fix(StackCheckInput {
            profile_id: Some("m0"),
            metadata_src: Some(&meta),
            lock_bytes: Some(lock.as_bytes()),
            ..fixture_input(&sl, &tc, &pr)
        });
        assert_eq!(r.exit_code(), 8);
        assert!(r.has_refusal(REFUSAL_STACK_LOCK_MISMATCH) && r.has_diagnostic("pin_rev_mismatch"));
    }

    #[test]
    fn inventory_stale() {
        let (sl, tc, pr, meta, lock, inv) = (pinned_three_row_lock(), read_fix("rust-toolchain.toml"), read_fix("registries/build_profiles.toml"), read_fix("metadata/m0_clean.json"), read_fix("locks/m0_edited_stale.lock"), read_fix("inventories/m0_golden.json"));
        let r = eval_fix(StackCheckInput {
            profile_id: Some("m0"),
            metadata_src: Some(&meta),
            lock_bytes: Some(lock.as_bytes()),
            inventory_src: Some(&inv),
            ..fixture_input(&sl, &tc, &pr)
        });
        assert_eq!(r.exit_code(), 8);
        assert!(r.has_refusal(REFUSAL_STACK_LOCK_MISMATCH) && r.has_diagnostic("inventory_stale"));
    }

    #[test]
    fn decoded_inventory_content_must_match_its_recorded_digest() {
        let (sl, tc, pr, meta, lock) = (
            pinned_three_row_lock(), read_fix("rust-toolchain.toml"),
            read_fix("registries/build_profiles.toml"), read_fix("metadata/m0_clean.json"),
            read_fix("locks/m0.lock"),
        );
        let mut inventory = parse_stack_inventory_json(&read_fix("inventories/m0_golden.json")).unwrap();
        assert_eq!(inventory_packages_digest(&inventory.packages), inventory.inventory_digest);
        inventory.packages[0].pin.push_str("-changed");
        let mutated = inventory.to_json_value().to_canonical_json();
        let report = eval_fix(StackCheckInput {
            profile_id: Some("m0"),
            metadata_src: Some(&meta),
            lock_bytes: Some(lock.as_bytes()),
            inventory_src: Some(&mutated),
            ..fixture_input(&sl, &tc, &pr)
        });
        assert_eq!(report.exit_code(), 8);
        assert!(report.has_diagnostic("inventory_digest_mismatch"));
    }

    #[test]
    fn confined_to_breach() {
        let (sl, tc, pr, meta, lock) = (pinned_three_row_lock(), read_fix("rust-toolchain.toml"), read_fix("registries/build_profiles.toml"), read_fix("metadata/confined_to_breach.json"), read_fix("locks/m0.lock"));
        let r = eval_fix(StackCheckInput {
            profile_id: Some("m0"),
            metadata_src: Some(&meta),
            lock_bytes: Some(lock.as_bytes()),
            ..fixture_input(&sl, &tc, &pr)
        });
        assert_eq!(r.exit_code(), 8);
        assert!(r.has_refusal(REFUSAL_STACK_LOCK_MISMATCH) && r.has_diagnostic("confined_to_breach"));
    }

    #[test]
    fn second_identity() {
        let (sl, tc, pr, meta, lock) = (pinned_three_row_lock(), read_fix("rust-toolchain.toml"), read_fix("registries/build_profiles.toml"), read_fix("metadata/second_asupersync_id.json"), read_fix("locks/m0.lock"));
        let r = eval_fix(StackCheckInput {
            profile_id: Some("m0"),
            metadata_src: Some(&meta),
            lock_bytes: Some(lock.as_bytes()),
            ..fixture_input(&sl, &tc, &pr)
        });
        assert_eq!(r.exit_code(), 8);
        assert!(r.has_refusal(REFUSAL_SECOND_ASUPERSYNC_ID));
        assert!(r.second_identities.len() >= 2 && r.second_identities.iter().any(|s| s.contains("0.7.0")) && r.second_identities.iter().any(|s| s.contains("0.6.2")));
    }

    #[test]
    fn toolchain_drift() {
        let (sl, tc, pr) = (pinned_three_row_lock(), read_fix("toolchain/drifted_2026_09_15.toml"), read_fix("registries/build_profiles.toml"));
        let r = eval_fix(fixture_input(&sl, &tc, &pr));
        assert_eq!(r.exit_code(), 8);
        assert!(r.has_refusal(REFUSAL_TOOLCHAIN_MISMATCH) && r.has_diagnostic("toolchain_drift"));
    }

    #[test]
    fn stale_foundation() {
        let (sl, tc, pr) = (pinned_three_row_lock(), read_fix("rust-toolchain.toml"), read_fix("registries/build_profiles.toml"));
        let warn = eval_fix(StackCheckInput {
            as_of_date: Some("2026-12-15"),
            ..fixture_input(&sl, &tc, &pr)
        });
        assert_eq!(warn.exit_code(), 0);
        assert!(warn.has_warning_refusal(REFUSAL_FOUNDATION_STALE) && warn.stale_rows.iter().any(|r| r.row_id == "FD-FSQL-00"));
        let strict = eval_fix(StackCheckInput {
            as_of_date: Some("2026-12-15"),
            require_fresh: true,
            ..fixture_input(&sl, &tc, &pr)
        });
        assert_eq!(strict.exit_code(), 8);
        assert!(strict.has_refusal(REFUSAL_FOUNDATION_STALE));
    }

    #[test]
    fn profile_schema() {
        let (sl, tc) = (pinned_three_row_lock(), read_fix("rust-toolchain.toml"));
        for bad in ["profiles/unknown_fallback.toml", "profiles/unknown_field.toml", "profiles/missing_triple.toml"] {
            let pr = read_fix(bad);
            let r = eval_fix(fixture_input(&sl, &tc, &pr));
            assert_eq!(r.exit_code(), 1, "{bad} must fail");
            assert!(r.has_diagnostic("profile_schema_invalid"));
        }
        let empty = read_fix("data/fixtures/bd-001/build_profiles.toml");
        let r = eval_fix(fixture_input(&sl, &tc, &empty));
        assert_eq!(r.exit_code(), 1);
        assert!(r.has_diagnostic("missing_profile"));
    }

    #[test]
    fn accidental_ftui_executor_activation() {
        // Isolated fixture: FD-FTUI-00 allows asupersync-executor so verify_pkg_row emits 0 diagnostics;
        // ONLY check_features fires accidental_ftui_executor_activation (fails if check_features is deleted).
        let (sl_iso, tc, pr, meta, lock) = (
            read_fix("locks/stack_with_ftui_row_allows_exec.lock"), read_fix("rust-toolchain.toml"),
            read_fix("registries/build_profiles.toml"), read_fix("metadata/ftui_asupersync_executor.json"),
            read_fix("locks/m0_with_ftui.lock"),
        );
        let r_iso = eval_fix(StackCheckInput {
            profile_id: Some("m0"),
            metadata_src: Some(&meta),
            lock_bytes: Some(lock.as_bytes()),
            ..fixture_input(&sl_iso, &tc, &pr)
        });
        assert_eq!(r_iso.exit_code(), 1);
        assert_eq!(r_iso.diagnostics.len(), 1, "expected ONLY check_features diagnostic, got {:?}", r_iso.diagnostics);
        assert_eq!(r_iso.diagnostics[0].code, "accidental_ftui_executor_activation");

        // Original fixture with FD-FTUI-00 features=[] triggers BOTH verify_pkg_row and check_features with distinct codes.
        let sl = read_fix("locks/stack_with_ftui.lock");
        let r = eval_fix(StackCheckInput {
            profile_id: Some("m0"),
            metadata_src: Some(&meta),
            lock_bytes: Some(lock.as_bytes()),
            ..fixture_input(&sl, &tc, &pr)
        });
        assert_eq!(r.exit_code(), 1);
        assert!(r.has_diagnostic("unadmitted_feature_activation") && r.has_diagnostic("accidental_ftui_executor_activation"));
    }

    #[test]
    fn kill_fsql_fallback_breach_isolated() {
        let (sl, tc, pr, meta, lock) = (
            pinned_three_row_lock(), read_fix("rust-toolchain.toml"),
            read_fix("registries/build_profiles.toml"), read_fix("metadata/m0_kill_fsql_breach.json"),
            read_fix("locks/m0.lock"),
        );
        let r = eval_fix(StackCheckInput {
            profile_id: Some("m0-kill-fsql"),
            metadata_src: Some(&meta),
            lock_bytes: Some(lock.as_bytes()),
            ..fixture_input(&sl, &tc, &pr)
        });
        assert_eq!(r.exit_code(), 1);
        assert_eq!(r.diagnostics.len(), 1, "expected ONLY fallback_breach, got {:?}", r.diagnostics);
        assert_eq!(r.diagnostics[0].code, "fallback_breach");
    }

    #[test]
    fn fsql_ancestor_floor_isolated() {
        let (sl, tc, pr) = (read_fix("locks/stack_ancestor_fsql_floor.lock"), read_fix("rust-toolchain.toml"), read_fix("registries/build_profiles.toml"));
        let r = eval_fix(fixture_input(&sl, &tc, &pr));
        assert_eq!(r.exit_code(), 8);
        assert!(r.has_refusal(REFUSAL_STACK_LOCK_MISMATCH));
        assert_eq!(r.diagnostics.len(), 1, "expected ONLY pin_rev_precedes_floor, got {:?}", r.diagnostics);
        assert_eq!(r.diagnostics[0].code, "pin_rev_precedes_floor");
    }

    #[test]
    fn split_cx_coupled_bump_isolated() {
        let (sl, tc, pr, meta, lock) = (
            pinned_three_row_lock(), read_fix("rust-toolchain.toml"),
            read_fix("registries/build_profiles.toml"), read_fix("metadata/split_cx_coupled_bump.json"),
            read_fix("locks/split_cx_coupled_bump.lock"),
        );
        let r = eval_fix(StackCheckInput {
            profile_id: Some("m0"),
            metadata_src: Some(&meta),
            lock_bytes: Some(lock.as_bytes()),
            ..fixture_input(&sl, &tc, &pr)
        });
        assert_eq!(r.exit_code(), 8);
        assert!(r.has_refusal(REFUSAL_SECOND_ASUPERSYNC_ID), "split_cx_coupled_bump must emit FPLINE-REF-501");
        assert!(r.has_diagnostic("split_cx_coupled_bump") && !r.has_diagnostic("second_identity"));
    }

    #[test]
    fn validate_build_profiles_schema_post_parse_guards() {
        let (sl, tc) = (pinned_three_row_lock(), read_fix("rust-toolchain.toml"));
        for (fixture, expected_substr) in [
            ("profiles/malformed_triple.toml", "malformed target_triple"),
            ("profiles/undeclared_process_bin.toml", "not listed in binaries"),
        ] {
            let pr = read_fix(fixture);
            assert!(parse_build_profiles_toml(&pr).is_ok(), "{fixture} must pass parse_build_profiles_toml to reach post-parse checks");
            let err = validate_build_profiles_schema(&pr).expect_err("must fail validate_build_profiles_schema");
            assert!(err.contains(expected_substr), "{fixture}: unexpected err `{err}`");
            let r = eval_fix(fixture_input(&sl, &tc, &pr));
            assert_eq!(r.exit_code(), 1);
            assert_eq!(r.diagnostics.len(), 1);
            assert_eq!(r.diagnostics[0].code, "profile_schema_invalid");
        }
    }

    #[test]
    fn verify_receipt_invocation_halves_isolated() {
        let (sl, tc, pr, meta, lock) = (
            pinned_three_row_lock(), read_fix("rust-toolchain.toml"),
            read_fix("registries/build_profiles.toml"), read_fix("metadata/m0_clean.json"),
            read_fix("locks/m0.lock"),
        );
        for rec_file in ["receipts/m0_wrong_invocation_mode.json", "receipts/m0_empty_cargo_argv.json"] {
            let r = eval_fix(StackCheckInput {
                profile_id: Some("m0"),
                metadata_src: Some(&meta),
                lock_bytes: Some(lock.as_bytes()),
                receipt_src: Some(&read_fix(rec_file)),
                ..fixture_input(&sl, &tc, &pr)
            });
            assert_eq!(r.exit_code(), 1, "{rec_file}");
            assert_eq!(r.diagnostics.len(), 1, "{rec_file}: expected ONLY invocation guard, got {:?}", r.diagnostics);
            assert_eq!(r.diagnostics[0].code, "profile_lacks_resolved_invocation");
        }
        let valid = read_fix("receipts/m0_valid.json");
        let JsonValue::Object(receipt) = parse_json(&valid).unwrap() else { panic!("profile receipt object") };
        let argv = receipt["cargo_argv"].as_array().unwrap();
        for flag in ["--features", "--package"] {
            let index = argv.iter().position(|arg| arg.as_str() == Some(flag)).unwrap();
            let mut incomplete = argv.to_vec();
            incomplete.drain(index..index + 2);
            let mut mutated = receipt.clone();
            mutated.insert("cargo_argv".into(), JsonValue::Array(incomplete));
            let text = JsonValue::Object(mutated).to_canonical_json();
            let report = eval_fix(StackCheckInput {
                profile_id: Some("m0"),
                metadata_src: Some(&meta),
                lock_bytes: Some(lock.as_bytes()),
                receipt_src: Some(&text),
                require_resolved_invocation: true,
                ..fixture_input(&sl, &tc, &pr)
            });
            assert_eq!(report.exit_code(), 1, "{flag}");
            assert_eq!(report.diagnostics.len(), 1, "{flag}: {:?}", report.diagnostics);
            assert_eq!(report.diagnostics[0].code, "profile_lacks_resolved_invocation");
        }
        let mut malformed = argv.to_vec();
        malformed.push(JsonValue::Null);
        let mut receipt = receipt;
        receipt.insert("cargo_argv".into(), JsonValue::Array(malformed));
        assert!(parse_profile_receipt_json(&JsonValue::Object(receipt).to_canonical_json()).is_err());
    }

    #[test]
    fn manifest_six_top_level_and_inventory_pins_enforced() {
        let fdir = repo_root().join("data/fixtures/bd-005");
        let base = fs::read_to_string(fdir.join("manifest.json")).expect("manifest");
        let flipped = format!("blake3:{}", "f".repeat(64));
        for (label, target_digest) in [
            ("stack_lock_digest", "blake3:7a8aa8d65d6b657c7b412c07ae9a6c112594111f56cb73390ebc49b66f7a9999"),
            ("manifest_digest", "blake3:f182eb11a218239b97048c23c75883c94989d95391a73164046c2f15b6096a67"),
            ("m0.resolved_graph_digest", "blake3:aa3d3f95f096968a681b83c60e68f2e33c0de1b8d269358e1253203c3fd34fd8"),
            ("m0.lock_digest", "blake3:cbc13fb6067e950b9c76cfe8740d2ebe2f914cec1db45275a2601382ae9a41e7"),
            ("m0-kill-fsql.resolved_graph_digest", "blake3:6c5adea5915341d0fe81ffd09ff842b61b9b7d608d512f76ba70beda0c8bdc95"),
            ("m0-kill-fsql.lock_digest", "blake3:ef1691be35439fa4e93ea3ca9150702d9b5949678227d4c150f6eed803c9d867"),
        ] {
            let mutated = base.replacen(target_digest, &flipped, 1);
            assert_ne!(mutated, base, "pin {label} not found in manifest");
            let summary = verify_bd_005_manifest_str(repo_root(), &fdir, &mutated).expect("manifest parse");
            assert_eq!(
                summary.failures.len(),
                1,
                "mutating {label} must cause exactly 1 failure, got {:?}",
                summary.failures
            );
            assert!(
                summary.failures[0].contains(label),
                "mutating {label} failure must name {label}; got {:?}",
                summary.failures
            );
        }
    }

    #[test]
    fn kill_fsql_lawful_absence_accepted() {
        let (sl, tc, pr, meta, lock, inv, rec) = (pinned_three_row_lock(), read_fix("rust-toolchain.toml"), read_fix("registries/build_profiles.toml"), read_fix("metadata/m0_kill_fsql_clean.json"), read_fix("locks/m0-kill-fsql.lock"), read_fix("inventories/m0_kill_fsql_golden.json"), read_fix("receipts/m0_kill_fsql_valid.json"));
        let r = eval_fix(StackCheckInput {
            profile_id: Some("m0-kill-fsql"),
            metadata_src: Some(&meta),
            lock_bytes: Some(lock.as_bytes()),
            inventory_src: Some(&inv),
            receipt_src: Some(&rec),
            require_fresh: true,
            require_resolved_invocation: true,
            ..fixture_input(&sl, &tc, &pr)
        });
        assert_eq!(r.exit_code(), 0, "{:?}", r.diagnostics);
        assert_eq!(r.stage_key.as_deref(), Some("M0/profile:m0-kill-fsql"));
    }

    #[test]
    fn metamorphic_reorder_feature_source_and_dev_edge() {
        let (sl, tc, pr, m_base, m_reord, m_dev, lock, inv) = (
            pinned_three_row_lock(), read_fix("rust-toolchain.toml"), read_fix("registries/build_profiles.toml"),
            read_fix("metadata/m0_clean.json"), read_fix("metadata/m0_reordered.json"), read_fix("metadata/m0_with_dev_edge.json"),
            read_fix("locks/m0.lock"), read_fix("inventories/m0_golden.json"),
        );
        let r0 = eval_fix(StackCheckInput {
            profile_id: Some("m0"),
            metadata_src: Some(&m_base),
            lock_bytes: Some(lock.as_bytes()),
            inventory_src: Some(&inv),
            require_fresh: true,
            ..fixture_input(&sl, &tc, &pr)
        });
        let r1 = eval_fix(StackCheckInput {
            profile_id: Some("m0"),
            metadata_src: Some(&m_reord),
            lock_bytes: Some(lock.as_bytes()),
            inventory_src: Some(&inv),
            require_fresh: true,
            ..fixture_input(&sl, &tc, &pr)
        });
        let r2 = eval_fix(StackCheckInput {
            profile_id: Some("m0"),
            metadata_src: Some(&m_dev),
            lock_bytes: Some(lock.as_bytes()),
            inventory_src: Some(&inv),
            require_fresh: true,
            ..fixture_input(&sl, &tc, &pr)
        });
        assert_eq!(r0.exit_code(), 0);
        assert_eq!(r1.exit_code(), 0);
        assert_eq!(r2.exit_code(), 0);
        assert_eq!(r0.inventory_digest, r1.inventory_digest);
        assert_eq!(r0.inventory_digest, r2.inventory_digest);

        let m_feat = m_base.replace("\"features\": [\n          \"m0\"\n        ]", "\"features\": [\"m0\", \"extra-feat\"]");
        let rf = eval_fix(StackCheckInput {
            profile_id: Some("m0"),
            metadata_src: Some(&m_feat),
            lock_bytes: Some(lock.as_bytes()),
            inventory_src: Some(&inv),
            ..fixture_input(&sl, &tc, &pr)
        });
        assert_ne!(rf.inventory_digest, r0.inventory_digest);
        assert_eq!(rf.exit_code(), 8);

        let m_src = m_base.replace("0.17.8", "0.17.9");
        let rs = eval_fix(StackCheckInput {
            profile_id: Some("m0"),
            metadata_src: Some(&m_src),
            lock_bytes: Some(lock.as_bytes()),
            inventory_src: Some(&inv),
            ..fixture_input(&sl, &tc, &pr)
        });
        assert_ne!(rs.inventory_digest, r0.inventory_digest);
        assert_eq!(rs.exit_code(), 8);
    }

    #[test]
    fn version_subject_bindings_round_trip_and_slo_sub_05() {
        let (sl, tc, pr, meta, lock, inv) = (pinned_three_row_lock(), read_fix("rust-toolchain.toml"), read_fix("registries/build_profiles.toml"), read_fix("metadata/m0_clean.json"), read_fix("locks/m0.lock"), read_fix("inventories/m0_golden.json"));
        let no_inv = eval_fix(StackCheckInput {
            profile_id: Some("m0"),
            require_resolved_invocation: true,
            ..fixture_input(&sl, &tc, &pr)
        });
        assert_eq!(no_inv.exit_code(), 1);
        assert!(no_inv.has_diagnostic("profile_lacks_resolved_invocation"));

        let t0 = Instant::now();
        let rec_ok = read_fix("receipts/m0_valid.json");
        let ok = eval_fix(StackCheckInput {
            profile_id: Some("m0"),
            metadata_src: Some(&meta),
            lock_bytes: Some(lock.as_bytes()),
            inventory_src: Some(&inv),
            receipt_src: Some(&rec_ok),
            require_fresh: true,
            require_resolved_invocation: true,
            ..fixture_input(&sl, &tc, &pr)
        });
        assert_eq!(ok.exit_code(), 0, "{:?}", ok.diagnostics);
        assert!(ok.stack_lock_digest.is_some() && ok.manifest_digest.is_some() && ok.lock_digest.is_some() && ok.resolved_graph_digest.is_some());
        assert_eq!(ok.stage_key.as_deref(), Some("M0/profile:m0"));
        assert!(ok.invoking_process.contains_key("fplined") && ok.invoking_process.contains_key("fpline"));

        let parsed_inv = parse_stack_inventory_json(&ok.inventory.as_ref().unwrap().to_json_value().to_canonical_json()).unwrap();
        assert_eq!(&parsed_inv, ok.inventory.as_ref().unwrap());
        let _ = crate::check_cx::scan_cx_directory(&repo_root().join("data/fixtures/bd-005/sources/clean_workspace/crates"), false).unwrap();
        assert!(t0.elapsed().as_millis() <= 10_000, "SLO-SUB-05 exceeded");

        for (rec_file, diag) in [
            ("receipts/m0_wrong_manifest.json", "receipt_manifest_mismatch"),
            ("receipts/m0_wrong_lock.json", "receipt_lock_mismatch"),
            ("receipts/m0_missing_invocation.json", "profile_lacks_resolved_invocation"),
        ] {
            let bad = eval_fix(StackCheckInput {
                profile_id: Some("m0"),
                metadata_src: Some(&meta),
                lock_bytes: Some(lock.as_bytes()),
                receipt_src: Some(&read_fix(rec_file)),
                ..fixture_input(&sl, &tc, &pr)
            });
            assert_eq!(bad.exit_code(), 1, "{rec_file}");
            assert!(bad.has_diagnostic(diag), "{rec_file} missing {diag}");
        }
    }

    #[test]
    fn fd_core_00_crates_and_cargo_lock_crosscheck() {
        let (sl, tc, pr) = (read_fix("locks/stack_with_fd_core_00.lock"), read_fix("rust-toolchain.toml"), read_fix("registries/build_profiles.toml"));
        let parsed = parse_stack_lock_toml(&sl).expect("FD-CORE-00 with crates[] must parse");
        let core_row = parsed.rows.get("FD-CORE-00").expect("FD-CORE-00 row present");
        assert_eq!(core_row.crates.len(), 2);
        assert_eq!(core_row.crates[0].name, "blake3");
        assert_eq!(core_row.crates[1].name, "libm");

        // Matching Cargo.lock -> PASS (exit 0).
        let clean_lock = read_fix("locks/cargo_fd_core_00_clean.lock");
        let ok = eval_fix(StackCheckInput {
            lock_bytes: Some(clean_lock.as_bytes()),
            require_fresh: true,
            ..fixture_input(&sl, &tc, &pr)
        });
        assert_eq!(ok.exit_code(), 0, "{:?}", ok.diagnostics);

        // Checksum mismatch between FD-CORE-00 crates[] and Cargo.lock -> FAIL (FPLINE-REF-500, ONLY crate_pin_checksum_mismatch).
        let bad_cs_lock = read_fix("locks/cargo_fd_core_00_bad_checksum.lock");
        let r_cs = eval_fix(StackCheckInput {
            lock_bytes: Some(bad_cs_lock.as_bytes()),
            ..fixture_input(&sl, &tc, &pr)
        });
        assert_eq!(r_cs.exit_code(), 8);
        assert!(r_cs.has_refusal(REFUSAL_STACK_LOCK_MISMATCH));
        assert_eq!(r_cs.diagnostics.len(), 1, "expected ONLY crate_pin_checksum_mismatch, got {:?}", r_cs.diagnostics);
        assert_eq!(r_cs.diagnostics[0].code, "crate_pin_checksum_mismatch");

        // Version mismatch between FD-CORE-00 crates[] pin and Cargo.lock -> FAIL (FPLINE-REF-500, ONLY crate_pin_version_mismatch).
        let wrong_ver_lock = read_fix("locks/cargo_fd_core_00_wrong_version.lock");
        let r_ver = eval_fix(StackCheckInput {
            lock_bytes: Some(wrong_ver_lock.as_bytes()),
            ..fixture_input(&sl, &tc, &pr)
        });
        assert_eq!(r_ver.exit_code(), 8);
        assert!(r_ver.has_refusal(REFUSAL_STACK_LOCK_MISMATCH));
        assert_eq!(r_ver.diagnostics.len(), 1, "expected ONLY crate_pin_version_mismatch, got {:?}", r_ver.diagnostics);
        assert_eq!(r_ver.diagnostics[0].code, "crate_pin_version_mismatch");

        // Schema rejects unknown key and "default" feature inside crates[].
        let bad_key = sl.replace("license = \"MIT\"", "license = \"MIT\", bogus = \"x\"");
        assert!(parse_stack_lock_toml(&bad_key).is_err());
        let bad_def = sl.replace("features = []", "features = [\"default\"]");
        assert!(parse_stack_lock_toml(&bad_def).is_err());
    }

    #[test]
    fn live_lock_missing_required_row_rejected() {
        let (sl, tc, pr) = (read_fix("locks/stack_missing_required_row.lock"), read_fix("rust-toolchain.toml"), read_fix("registries/build_profiles.toml"));
        let r = eval_fix(fixture_input(&sl, &tc, &pr));
        assert_eq!(r.exit_code(), 8);
        assert!(r.has_refusal(REFUSAL_STACK_LOCK_MISMATCH));
        assert_eq!(r.diagnostics.len(), 1, "expected ONLY missing_foundation_row, got {:?}", r.diagnostics);
        assert_eq!(r.diagnostics[0].code, "missing_foundation_row");
    }

    #[test]
    fn golden_bd_005_fixtures_and_live_repo_clean() {
        let (sl, tc, pr) = (read_fix("franken-stack.lock"), read_fix("rust-toolchain.toml"), read_fix("registries/build_profiles.toml"));
        let parsed = parse_stack_lock_toml(&sl).expect("live franken-stack.lock must parse");
        assert_eq!(parsed.schema, 1);
        for req_id in ["FD-RUST-00", "FD-AS-00", "FD-FSQL-00"] {
            assert!(parsed.rows.contains_key(req_id), "live franken-stack.lock missing {req_id}");
        }
        let cargo_toml = fs::read_to_string(repo_root().join("Cargo.toml")).expect("Cargo.toml");
        if cargo_toml.contains("crates/fpline-core") {
            assert!(parsed.rows.contains_key("FD-CORE-00"), "live franken-stack.lock missing FD-CORE-00 while crates/fpline-core is active");
        }
        let cargo_lock = fs::read(repo_root().join("Cargo.lock")).ok();
        let live = eval_fix(StackCheckInput {
            lock_bytes: cargo_lock.as_deref(),
            require_fresh: true,
            ..fixture_input(&sl, &tc, &pr)
        });
        assert_eq!(live.exit_code(), 0, "{:?}", live.diagnostics);
        let summary = verify_bd_005_fixture_suite(repo_root(), &repo_root().join("data/fixtures/bd-005")).unwrap();
        assert!(summary.failures.is_empty() && summary.cases_failed == 0, "{:?}", summary.failures);
        assert!(summary.pinned_files_verified >= 57 && summary.cases_passed >= 40);
    }

    #[test]
    fn expand_leaf_features_blake3_default_alias_cycle_and_permutation_invariance() {
        let mut blake3_feats: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for (k, vs) in [
            ("default", vec!["std"]),
            ("std", vec![]),
            ("pure", vec![]),
            ("no_sse2", vec![]),
            ("no_sse41", vec![]),
            ("no_avx2", vec![]),
            ("no_avx512", vec![]),
            ("no_neon", vec![]),
            ("neon", vec![]),
            ("rayon", vec!["dep:rayon-core"]),
            ("mmap", vec!["std", "dep:memmap2"]),
            ("zeroize", vec!["dep:zeroize", "arrayvec/zeroize"]),
        ] {
            blake3_feats.insert(k.to_string(), vs.into_iter().map(str::to_string).collect());
        }

        let admitted: Vec<String> = [
            "std", "pure", "no_sse2", "no_sse41", "no_avx2", "no_avx512", "no_neon",
        ]
        .into_iter()
        .map(str::to_string)
        .collect();
        let (admitted_leaves, _) = expand_leaf_features(&blake3_feats, &admitted);

        // Unified `default = ["std"]` adds zero unadmitted leaf features.
        let mut resolved = admitted.clone();
        resolved.push("default".to_string());
        let (resolved_leaves, _) = expand_leaf_features(&blake3_feats, &resolved);
        assert_eq!(resolved_leaves, admitted_leaves);

        // Expanding `default` alone yields leaf `"std"` with exact witness `["default", "std"]`.
        let (def_leaves, def_wit) = expand_leaf_features(&blake3_feats, &["default".to_string()]);
        assert_eq!(def_leaves, BTreeSet::from(["std".to_string()]));
        assert_eq!(def_wit["std"], vec!["default".to_string(), "std".to_string()]);

        // Metamorphic: permuting active features & adding a redundant alias into `admitted` is invariant.
        let mut permuted = resolved.clone();
        permuted.reverse();
        let (perm_leaves, perm_wit) = expand_leaf_features(&blake3_feats, &permuted);
        assert_eq!(perm_leaves, resolved_leaves);
        let (_, base_wit) = expand_leaf_features(&blake3_feats, &resolved);
        assert_eq!(perm_wit, base_wit);

        let mut with_alias = blake3_feats.clone();
        with_alias.insert("portable_alias".to_string(), vec!["pure".to_string(), "std".to_string()]);
        let mut resolved_alias = resolved.clone();
        resolved_alias.push("portable_alias".to_string());
        let (alias_leaves, _) = expand_leaf_features(&with_alias, &resolved_alias);
        assert_eq!(alias_leaves, admitted_leaves);

        // Pure cycle must terminate and retain its root as an unresolved leaf (never empty set).
        let cycle_feats = BTreeMap::from([
            ("evil_a".to_string(), vec!["evil_b".to_string()]),
            ("evil_b".to_string(), vec!["evil_a".to_string()]),
        ]);
        let (cyc_leaves, cyc_wit) = expand_leaf_features(&cycle_feats, &["evil_a".to_string()]);
        assert_eq!(cyc_leaves, BTreeSet::from(["evil_a".to_string()]));
        assert_eq!(cyc_wit["evil_a"], vec!["evil_a".to_string()]);
    }

    #[test]
    fn fd_core_00_blake3_and_libm_feature_closure_positive_and_negative_controls() {
        let sl = live_lock_with_fixture_fd_as_00();
        let tc = read_fix("rust-toolchain.toml");
        let pr = read_fix("registries/build_profiles.toml");
        let base_meta_str = read_fix("metadata/m0_clean.json");
        let mut lock_str = read_fix("locks/m0.lock");
        lock_str.push_str(
            "\n[[package]]\nname = \"blake3\"\nversion = \"1.8.2\"\nsource = \"registry+https://github.com/rust-lang/crates.io-index\"\nchecksum = \"3888aaa89e4b2a40fca9848e400f6a658a5a3978de7be858e209cafa8be9a4a0\"\n\n[[package]]\nname = \"libm\"\nversion = \"0.2.15\"\nsource = \"registry+https://github.com/rust-lang/crates.io-index\"\nchecksum = \"f9fbbcab51052fe104eb5e5d351cf728d30a5be1fe14d9be8a3b097481fb97de\"\n",
        );

        let build_meta = |blake3_default: &[&str], blake3_active: &[&str], libm_active: &[&str]| -> String {
            let JsonValue::Object(mut root) = parse_json(&base_meta_str).unwrap() else { panic!("metadata obj") };
            let core_id = "path+file:///ws/crates/fpline-core#fpline-core@0.0.1";
            let blake3_id = "registry+https://github.com/rust-lang/crates.io-index#blake3@1.8.2";
            let libm_id = "registry+https://github.com/rust-lang/crates.io-index#libm@0.2.15";
            let JsonValue::Array(pkgs) = root.get_mut("packages").unwrap() else { panic!("packages") };
            pkgs.push(jobj(vec![
                ("id", jstr(core_id)),
                ("name", jstr("fpline-core")),
                ("version", jstr("0.0.1")),
                ("source", JsonValue::Null),
                ("manifest_path", jstr("/ws/crates/fpline-core/Cargo.toml")),
                ("targets", JsonValue::Array(vec![])),
                ("dependencies", JsonValue::Array(vec![])),
                ("features", jobj(vec![])),
            ]));
            pkgs.push(jobj(vec![
                ("id", jstr(blake3_id)),
                ("name", jstr("blake3")),
                ("version", jstr("1.8.2")),
                ("source", jstr("registry+https://github.com/rust-lang/crates.io-index")),
                ("manifest_path", jstr("/cargo/blake3-1.8.2/Cargo.toml")),
                ("targets", JsonValue::Array(vec![])),
                ("dependencies", JsonValue::Array(vec![])),
                ("features", jobj(vec![
                    ("default", JsonValue::Array(blake3_default.iter().map(|s| jstr(*s)).collect())),
                    ("std", JsonValue::Array(vec![])),
                    ("pure", JsonValue::Array(vec![])),
                    ("no_sse2", JsonValue::Array(vec![])),
                    ("no_sse41", JsonValue::Array(vec![])),
                    ("no_avx2", JsonValue::Array(vec![])),
                    ("no_avx512", JsonValue::Array(vec![])),
                    ("no_neon", JsonValue::Array(vec![])),
                    ("neon", JsonValue::Array(vec![])),
                    ("rayon", JsonValue::Array(vec![jstr("dep:rayon-core")])),
                ])),
            ]));
            pkgs.push(jobj(vec![
                ("id", jstr(libm_id)),
                ("name", jstr("libm")),
                ("version", jstr("0.2.15")),
                ("source", jstr("registry+https://github.com/rust-lang/crates.io-index")),
                ("manifest_path", jstr("/cargo/libm-0.2.15/Cargo.toml")),
                ("targets", JsonValue::Array(vec![])),
                ("dependencies", JsonValue::Array(vec![])),
                ("features", jobj(vec![
                    ("default", JsonValue::Array(vec![jstr("arch")])),
                    ("arch", JsonValue::Array(vec![])),
                    ("force-soft-floats", JsonValue::Array(vec![])),
                ])),
            ]));
            let JsonValue::Array(members) = root.get_mut("workspace_members").unwrap() else { panic!("members") };
            members.push(jstr(core_id));
            let JsonValue::Object(resolve) = root.get_mut("resolve").unwrap() else { panic!("resolve") };
            let JsonValue::Array(nodes) = resolve.get_mut("nodes").unwrap() else { panic!("nodes") };
            nodes.push(jobj(vec![
                ("id", jstr(core_id)),
                ("features", JsonValue::Array(vec![])),
                ("deps", JsonValue::Array(vec![
                    jobj(vec![("pkg", jstr(blake3_id)), ("name", jstr("blake3")), ("dep_kinds", JsonValue::Array(vec![jobj(vec![("kind", JsonValue::Null)])]))]),
                    jobj(vec![("pkg", jstr(libm_id)), ("name", jstr("libm")), ("dep_kinds", JsonValue::Array(vec![jobj(vec![("kind", JsonValue::Null)])]))]),
                ])),
            ]));
            nodes.push(jobj(vec![
                ("id", jstr(blake3_id)),
                ("features", JsonValue::Array(blake3_active.iter().map(|s| jstr(*s)).collect())),
                ("deps", JsonValue::Array(vec![])),
            ]));
            nodes.push(jobj(vec![
                ("id", jstr(libm_id)),
                ("features", JsonValue::Array(libm_active.iter().map(|s| jstr(*s)).collect())),
                ("deps", JsonValue::Array(vec![])),
            ]));
            JsonValue::Object(root).to_canonical_json()
        };

        let portable_with_default = [
            "default", "std", "pure", "no_sse2", "no_sse41", "no_avx2", "no_avx512", "no_neon",
        ];

        // Positive: blake3 unified `default = ["std"]` + all 6 portable opt-outs passes cleanly.
        let meta_ok = build_meta(&["std"], &portable_with_default, &["force-soft-floats"]);
        let r_ok = eval_fix(StackCheckInput {
            profile_id: Some("m0"),
            metadata_src: Some(&meta_ok),
            lock_bytes: Some(lock_str.as_bytes()),
            ..fixture_input(&sl, &tc, &pr)
        });
        assert_eq!(r_ok.exit_code(), 0, "expected clean blake3 default=[\"std\"] closure, got {:?}", r_ok.diagnostics);

        // Negative 1: `default = ["std", "rayon"]` fails with exact witness chain.
        let meta_rayon = build_meta(&["std", "rayon"], &portable_with_default, &["force-soft-floats"]);
        let r_rayon = eval_fix(StackCheckInput {
            profile_id: Some("m0"),
            metadata_src: Some(&meta_rayon),
            lock_bytes: Some(lock_str.as_bytes()),
            ..fixture_input(&sl, &tc, &pr)
        });
        assert_eq!(r_rayon.exit_code(), 1);
        assert!(r_rayon.diagnostics.iter().any(|d| d.code == "unadmitted_feature_activation" && d.detail.contains("default -> rayon -> dep:rayon-core")), "{:?}", r_rayon.diagnostics);

        // Negative 2: `default = ["std", "neon"]` fails with exact witness chain.
        let meta_neon = build_meta(&["std", "neon"], &portable_with_default, &["force-soft-floats"]);
        let r_neon = eval_fix(StackCheckInput {
            profile_id: Some("m0"),
            metadata_src: Some(&meta_neon),
            lock_bytes: Some(lock_str.as_bytes()),
            ..fixture_input(&sl, &tc, &pr)
        });
        assert_eq!(r_neon.exit_code(), 1);
        assert!(r_neon.diagnostics.iter().any(|d| d.code == "unadmitted_feature_activation" && d.detail.contains("default -> neon")), "{:?}", r_neon.diagnostics);

        // Negative 3: dropping required opt-out `"pure"` fails closed.
        let dropped_pure = ["default", "std", "no_sse2", "no_sse41", "no_avx2", "no_avx512", "no_neon"];
        let meta_no_pure = build_meta(&["std"], &dropped_pure, &["force-soft-floats"]);
        let r_no_pure = eval_fix(StackCheckInput {
            profile_id: Some("m0"),
            metadata_src: Some(&meta_no_pure),
            lock_bytes: Some(lock_str.as_bytes()),
            ..fixture_input(&sl, &tc, &pr)
        });
        assert_eq!(r_no_pure.exit_code(), 1);
        assert!(r_no_pure.diagnostics.iter().any(|d| d.code == "unadmitted_feature_activation" && d.detail.contains("dropped required portable opt-out feature 'pure'")), "{:?}", r_no_pure.diagnostics);

        // Negative 4: libm activating `default = ["arch"]` fails closed with `default -> arch`.
        let meta_libm_def = build_meta(&["std"], &portable_with_default, &["default", "force-soft-floats"]);
        let r_libm_def = eval_fix(StackCheckInput {
            profile_id: Some("m0"),
            metadata_src: Some(&meta_libm_def),
            lock_bytes: Some(lock_str.as_bytes()),
            ..fixture_input(&sl, &tc, &pr)
        });
        assert_eq!(r_libm_def.exit_code(), 1);
        assert!(r_libm_def.diagnostics.iter().any(|d| d.code == "unadmitted_feature_activation" && d.detail.contains("default -> arch")), "{:?}", r_libm_def.diagnostics);

        // Negative 5: libm dropping `force-soft-floats` fails closed.
        let meta_libm_drop = build_meta(&["std"], &portable_with_default, &[]);
        let r_libm_drop = eval_fix(StackCheckInput {
            profile_id: Some("m0"),
            metadata_src: Some(&meta_libm_drop),
            lock_bytes: Some(lock_str.as_bytes()),
            ..fixture_input(&sl, &tc, &pr)
        });
        assert_eq!(r_libm_drop.exit_code(), 1);
        assert!(r_libm_drop.diagnostics.iter().any(|d| d.code == "unadmitted_feature_activation" && d.detail.contains("force-soft-floats")), "{:?}", r_libm_drop.diagnostics);
    }
}
