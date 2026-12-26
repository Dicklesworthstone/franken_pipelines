//! `xtask check-deps` — BD-004 dependency, licence, L-3/L-4, profile-binding, and
//! INT-AS-001 one-package-id enforcement.
//!
//! Std-only by workspace design (`xtask/Cargo.toml` has zero external dependencies).
//!
//! Exit codes:
//! - `0`: all checks passed cleanly
//! - `1`: CI diagnostic failure (banned crate, floating source, local sibling path,
//!   licence/rider denial, L-3 `#![feature]`/`unsafe` violation, unadmitted feature,
//!   or profile/receipt mismatch)
//! - `2`: CLI usage error
//! - `3`: a declared live profile could not run because a package, feature or binary is absent
//! - `8`: product refusal `FPLINE-REF-501` (`SecondAsupersyncId`)

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use crate::check_security::{CARGO_METADATA_OFFLINE_TIMEOUT, ProcessIo, timed_output};

mod live;
pub(crate) use live::{ProductionUnit, build_isolated_unit_graph_args, load_isolated_profile_graph, load_target_cfg};

// ============================================================================
// Constants: Canonical policies, digests, layer map, and refusal metadata
// ============================================================================

/// Product refusal emitted by BD-004 (the only product refusal code this bead emits).
pub const REFUSAL_SECOND_ASUPERSYNC_ID: &str = "FPLINE-REF-501";
pub const REFUSAL_SECOND_ASUPERSYNC_TITLE: &str = "SecondAsupersyncId";
pub const EXIT_REFUSAL_501: u8 = 8;

/// Canonical FD-AS-00 crates.io checksum for `asupersync =0.7.0` (§40.2).
pub const FD_AS_00_CHECKSUM: &str =
    "dd9be531765145b804069bc42322f736ef5b03e73717f0ff139110126eca7bf2";

/// Canonical full-file BLAKE3 digest of the unmodified MIT-with-OpenAI/Anthropic-Rider LICENSE.
/// Verified against `LICENSE` (byte-identical to `frankensim/LICENSE`, `asupersync/LICENSE`,
/// and `frankensqlite/LICENSE`).
pub const RIDER_FULL_LICENSE_BLAKE3: &str =
    "1a54e7681c481b4eeeb3f5c324ff4229036e9480b6822ed3b3f310602ece6d7d";
pub const RIDER_CARGO_DENY_HASH: i64 = 0x3e2e_0c66;
pub const RIDER_LICENSE_REF: &str = "LicenseRef-MIT-With-OpenAI-Anthropic-Rider";
/// The id under which asupersync and its franken-kernel, franken-decision and franken-evidence sub-crates publish the
/// same unmodified rider text. The owner admitted it on 2026-12-25 (BD-950) as a second spelling of
/// `RIDER_LICENSE_REF`, under the same rules: never allowed globally, only for crates named in `deny.toml`, and only
/// when the crate's whole `LICENSE` file is the unmodified rider.
pub const RIDER_LICENSE_REF_PUBLISHED: &str = "LicenseRef-MIT-OpenAI-Anthropic-Rider";
/// Both spellings of the rider licence id.
pub const RIDER_LICENSE_REFS: [&str; 2] = [RIDER_LICENSE_REF, RIDER_LICENSE_REF_PUBLISHED];

/// True when an SPDX licence id is either spelling of the rider id.
pub fn is_rider_license_ref(id: &str) -> bool {
    RIDER_LICENSE_REFS.contains(&id)
}

/// Named workspace and foundation crates required to have both full-file `[[licenses.clarify]]`
/// (hash `0x3e2e0c66`) and per-crate `[[licenses.exceptions]]` in `deny.toml` (4.3).
pub const REQUIRED_RIDER_CRATES: &[&str] = &[
    "xtask",
    "asupersync",
    "fsqlite",
    "fpline-core",
    "fpline-formats",
    "fpline-units",
    "fpline-money",
];

/// Rule L-4 (§42.2) + INT-AS-001 (c) (§52.4) unconditional production closure bans.
/// Checked case-insensitively (`highs` matches `HiGHS`, `highs`, `highs-sys`).
pub const L4_UNCONDITIONAL_BANS: &[&str] = &[
    "tokio",
    "hyper",
    "reqwest",
    "axum",
    "async-std",
    "smol",
    "rusqlite",
    "sqlx",
    "arrow",
    "parquet",
    "polars",
    "petgraph",
    "ort",
    "fastembed",
    "tantivy",
    "highs",
    "highs-sys",
    "rand",
];

/// Direct dependency bans for production `fpline-*` crates (§42.2 L-4).
pub const L4_DIRECT_ONLY_BANS: &[&str] = &["chrono", "time"];

/// BD-950, owner decision 2026-12-25
/// (docs/delivery/decisions/odr_bd950_asupersync_git_pin_20261225_01.md): a crate named here stays banned and
/// is admitted only where each crate in the checked closure that depends on it is one of its wrappers.
/// - `rand`: the generator inside the pinned foundation crates (fsqlite, and asupersync through nkeys).
///   Any other dependent, an `fpline-*` crate included, is still refused.
/// - `nkeys`: admitted only under asupersync, so that it cannot carry `rand` in from anywhere else.
///
/// deny.toml's `[bans].deny` must give exactly these `wrappers`, so cargo-deny enforces the same rule.
pub const L4_FOUNDATION_WRAPPERS: &[(&str, &[&str])] = &[
    ("nkeys", &["asupersync"]),
    ("rand", &["fsqlite-func", "fsqlite-pager", "fsqlite-wal", "nkeys"]),
];

/// The wrappers that admit `name`, if `name` is a wrapped ban (see [`L4_FOUNDATION_WRAPPERS`]).
pub fn l4_foundation_wrappers(name: &str) -> Option<&'static [&'static str]> {
    let lower = name.to_ascii_lowercase();
    L4_FOUNDATION_WRAPPERS
        .iter()
        .find(|(banned, _)| *banned == lower)
        .map(|(_, wrappers)| *wrappers)
}

/// True when `pkg_id`, a wrapped ban, has at least one dependent in the closure and every dependent is
/// one of its wrappers. Counted edges are the closure's own: normal, build and any other non-dev kind, plus dev
/// when `include_dev`. Returns false for a crate with no wrapper entry.
pub fn l4_foundation_wrapped(
    meta: &CargoMetadata,
    in_closure: &dyn Fn(&str) -> bool,
    pkg_id: &str,
    include_dev: bool,
) -> bool {
    let Some(pkg) = meta.packages.get(pkg_id) else {
        return false;
    };
    let Some(wrappers) = l4_foundation_wrappers(&pkg.name) else {
        return false;
    };
    let mut dependents = 0usize;
    for (parent_id, node) in &meta.resolve_nodes {
        if !in_closure(parent_id) {
            continue;
        }
        // An edge without kinds is a normal edge, as in the closure walks, so it is counted (fail closed).
        let counted = node.deps.iter().any(|edge| {
            edge.pkg_id == pkg_id
                && (edge.kinds.is_empty()
                    || edge
                        .kinds
                        .iter()
                        .any(|k| k.as_deref() != Some("dev") || include_dev))
        });
        if !counted {
            continue;
        }
        dependents += 1;
        let parent_name = meta
            .packages
            .get(parent_id)
            .map(|p| p.name.to_ascii_lowercase())
            .unwrap_or_default();
        if !wrappers.contains(&parent_name.as_str()) {
            return false;
        }
    }
    dependents > 0
}

/// Allowed fallback names in `registries/build_profiles.toml` (BD-005 schema).
pub const ALLOWED_FALLBACKS: &[&str] = &["KILL-FSQL", "cli-only-tui", "KILL-MCP"];

/// Allowed edge classes in `registries/build_profiles.toml`.
pub const ALLOWED_EDGE_CLASSES: &[&str] = &[
    "normal",
    "build",
    "dev",
    "lab-only",
    "separate-process",
];

/// Satellite workspace crate names (§40.3, §42.3).
pub const SATELLITE_CRATES: &[&str] = &[
    "fpline-mcp",
    "fpline-fa-conformance",
    "fpline-simbridge",
];

/// Canonical §42.3 crate-to-layer map (all 75 crates). Used for layer-aware rules
/// such as `rayon` prohibition in K and E layers (allowed in T lab profiles).
const CRATE_LAYERS: &[(&str, &str)] = &[
    ("fpline-core", "S0"),
    ("fpline-formats", "S0"),
    ("fpline-units", "S0"),
    ("fpline-money", "S0"),
    ("fpline-time", "S0"),
    ("fpline-crs", "S0"),
    ("fpline-registry", "S0"),
    ("fpline-envelope", "S0"),
    ("fpline-runtime", "R"),
    ("fpline-ledger", "R"),
    ("fpline-object", "R"),
    ("fpline-projection", "R"),
    ("fpline-claim", "K"),
    ("fpline-authz", "K"),
    ("fpline-automata", "K"),
    ("fpline-forecast", "K"),
    ("fpline-cos", "K"),
    ("fpline-regscreen", "K"),
    ("fpline-ratebase", "K"),
    ("fpline-tariff", "K"),
    ("fpline-decide", "K"),
    ("fpline-books", "K"),
    ("fpline-alignment", "K"),
    ("fpline-materials", "K"),
    ("fpline-thermo", "K"),
    ("fpline-eos", "K"),
    ("fpline-assay", "K"),
    ("fpline-evidence", "K"),
    ("fpline-numerics", "K"),
    ("fpline-prover", "K"),
    ("fpline-hub", "E"),
    ("fpline-hydro", "E"),
    ("fpline-liquids", "E"),
    ("fpline-surrogate", "E"),
    ("fpline-gasday", "K"),
    ("fpline-batch", "K"),
    ("fpline-firm", "K"),
    ("fpline-cushion", "E"),
    ("fpline-cryo", "K"),
    ("fpline-blowdown", "K"),
    ("fpline-openseason", "K"),
    ("fpline-dealroom", "K"),
    ("fpline-pigtrap", "K"),
    ("fpline-girth", "K"),
    ("fpline-integrity", "K"),
    ("fpline-hoop", "E"),
    ("fpline-console", "E"),
    ("fpline-tailboard", "K"),
    ("fpline-stamp", "K"),
    ("fpline-harvest", "V"),
    ("fpline-filing", "V"),
    ("fpline-xbrl", "V"),
    ("fpline-crosswalk", "V"),
    ("fpline-synth", "E"),
    ("fpline-fa-bridge", "V"),
    ("fpline-simworker", "V"),
    ("fpline-retrieve", "V"),
    ("fpline-gym-contract", "K"),
    ("fpline-gym-world", "E"),
    ("fpline-gym-shadow", "E"),
    ("fpline-gym-scored", "K"),
    ("fpline-gym-battery", "E"),
    ("fpline-gym-reallane", "K"),
    ("fpline-gym-verify", "T"),
    ("fpline-service", "H"),
    ("fpline-verbs", "U"),
    ("fpline-cli", "U"),
    ("fpline-tui", "U"),
    ("fpline-lab", "T"),
    ("fpline-coupon", "T"),
    ("fpline-matdb-pack", "T"),
    ("xtask", "T"),
    ("fpline-mcp", "satellite"),
    ("fpline-fa-conformance", "satellite"),
    ("fpline-simbridge", "satellite"),
];

// ============================================================================
// Shared std-only BLAKE3, JSON, and TOML re-exports (`fpl-nbol`, §42.3)
// ============================================================================

pub use crate::hash::blake3::{hex_digest as blake3_hex, prefixed_digest as blake3_digest};
pub use crate::json::{parse as parse_json, Json as JsonValue};
pub use crate::toml_lite::Value as TomlValue;

pub fn parse_toml(src: &str) -> Result<BTreeMap<String, TomlValue>, String> {
    crate::toml_lite::parse(src).map(|doc| doc.root)
}

// ============================================================================
// BuildProfile manifest & receipt structures (BD-004, BD-005, §40.2)
// ============================================================================

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcessSpec {
    pub os_user: String,
    pub role: String,
    pub package: String,
    pub uses_runtime: bool,
    pub satellite: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildProfile {
    pub id: String,
    pub binaries: Vec<String>,
    pub features: BTreeMap<String, Vec<String>>,
    pub target_triple: String,
    pub milestone: String,
    pub fallbacks: Vec<String>,
    pub process: BTreeMap<String, ProcessSpec>,
    pub edge_classes_allowed: Vec<String>,
}

impl BuildProfile {
    pub(crate) fn package_roots(&self) -> BTreeSet<&str> {
        self.features.keys().map(String::as_str)
            .chain(self.process.values().map(|process| process.package.as_str()))
            .collect()
    }

    pub fn has_fallback(&self, name: &str) -> bool {
        self.fallbacks.iter().any(|f| f == name)
    }

    pub fn allows_edge_class(&self, cls: &str) -> bool {
        self.edge_classes_allowed.iter().any(|c| c == cls)
    }

    pub fn is_satellite(&self) -> bool {
        self.allows_edge_class("separate-process")
            || self.process.values().any(|p| p.satellite)
    }

    pub fn is_lab_only(&self) -> bool {
        self.allows_edge_class("lab-only")
    }

    /// Order-independent canonical JSON value for digest computation.
    pub fn to_canonical_json_value(&self) -> JsonValue {
        let mut bins = self.binaries.clone();
        bins.sort();
        let mut fallbacks = self.fallbacks.clone();
        fallbacks.sort();
        let mut edges = self.edge_classes_allowed.clone();
        edges.sort();

        let mut feat_obj = BTreeMap::new();
        for (pkg, feats) in &self.features {
            let mut sorted = feats.clone();
            sorted.sort();
            sorted.dedup();
            feat_obj.insert(
                pkg.clone(),
                JsonValue::Array(sorted.into_iter().map(JsonValue::Str).collect()),
            );
        }

        let mut proc_obj = BTreeMap::new();
        for (bin, spec) in &self.process {
            let mut p = BTreeMap::new();
            p.insert("os_user".to_string(), JsonValue::Str(spec.os_user.clone()));
            p.insert("package".to_string(), JsonValue::Str(spec.package.clone()));
            p.insert("role".to_string(), JsonValue::Str(spec.role.clone()));
            p.insert("satellite".to_string(), JsonValue::Bool(spec.satellite));
            p.insert(
                "uses_runtime".to_string(),
                JsonValue::Bool(spec.uses_runtime),
            );
            proc_obj.insert(bin.clone(), JsonValue::Object(p));
        }

        let mut m = BTreeMap::new();
        m.insert(
            "binaries".to_string(),
            JsonValue::Array(bins.into_iter().map(JsonValue::Str).collect()),
        );
        m.insert(
            "edge_classes_allowed".to_string(),
            JsonValue::Array(edges.into_iter().map(JsonValue::Str).collect()),
        );
        m.insert(
            "fallbacks".to_string(),
            JsonValue::Array(fallbacks.into_iter().map(JsonValue::Str).collect()),
        );
        m.insert("features".to_string(), JsonValue::Object(feat_obj));
        m.insert("id".to_string(), JsonValue::Str(self.id.clone()));
        m.insert(
            "milestone".to_string(),
            JsonValue::Str(self.milestone.clone()),
        );
        m.insert("process".to_string(), JsonValue::Object(proc_obj));
        m.insert(
            "target_triple".to_string(),
            JsonValue::Str(self.target_triple.clone()),
        );
        JsonValue::Object(m)
    }

    pub fn row_digest(&self) -> String {
        blake3_digest(self.to_canonical_json_value().to_canonical_json().as_bytes())
    }
}

#[derive(Debug, Clone)]
pub struct BuildProfilesManifest {
    pub profiles: BTreeMap<String, BuildProfile>,
    pub canonical_digest: String,
}

pub fn parse_build_profiles_toml(src: &str) -> Result<BuildProfilesManifest, String> {
    let root = parse_toml(src)?;

    for k in root.keys() {
        if k != "schema" && k != "profile" {
            return Err(format!("build_profiles.toml: unknown top-level field '{k}'"));
        }
    }

    let schema = root
        .get("schema")
        .and_then(TomlValue::as_int)
        .ok_or_else(|| "build_profiles.toml: missing integer 'schema = 1'".to_string())?;
    if schema != 1 {
        return Err(format!(
            "build_profiles.toml: unsupported schema {schema} (expected 1)"
        ));
    }

    let mut profiles = BTreeMap::new();
    if let Some(arr_val) = root.get("profile") {
        let arr = arr_val
            .as_array()
            .ok_or_else(|| "build_profiles.toml: 'profile' must be an array of tables".to_string())?;
        for (idx, item) in arr.iter().enumerate() {
            let tbl = item
                .as_table()
                .ok_or_else(|| format!("build_profiles.toml: profile[{idx}] must be a table"))?;
            let profile = parse_one_profile(tbl, idx)?;
            if profiles.contains_key(&profile.id) {
                return Err(format!(
                    "build_profiles.toml: duplicate profile id '{}'",
                    profile.id
                ));
            }
            profiles.insert(profile.id.clone(), profile);
        }
    }

    let mut canonical_root = BTreeMap::new();
    canonical_root.insert("schema".to_string(), JsonValue::Number(schema.to_string()));
    let mut prof_list = Vec::new();
    for p in profiles.values() {
        prof_list.push(p.to_canonical_json_value());
    }
    canonical_root.insert("profiles".to_string(), JsonValue::Array(prof_list));
    let canonical_digest = blake3_digest(
        JsonValue::Object(canonical_root)
            .to_canonical_json()
            .as_bytes(),
    );

    Ok(BuildProfilesManifest {
        profiles,
        canonical_digest,
    })
}

fn parse_one_profile(
    tbl: &BTreeMap<String, TomlValue>,
    idx: usize,
) -> Result<BuildProfile, String> {
    const ALLOWED_KEYS: &[&str] = &[
        "id",
        "binaries",
        "features",
        "target_triple",
        "milestone",
        "fallbacks",
        "process",
        "edge_classes_allowed",
    ];
    for k in tbl.keys() {
        if !ALLOWED_KEYS.contains(&k.as_str()) {
            return Err(format!(
                "build_profiles.toml: profile[{idx}] has unknown field '{k}'"
            ));
        }
    }

    let id = tbl
        .get("id")
        .and_then(TomlValue::as_str)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| format!("build_profiles.toml: profile[{idx}] missing non-empty 'id'"))?
        .to_string();

    let binaries = parse_string_array(tbl.get("binaries"), &id, "binaries")?;
    if binaries.is_empty() {
        return Err(format!(
            "build_profiles.toml: profile '{id}' has empty 'binaries'"
        ));
    }

    let target_triple = tbl
        .get("target_triple")
        .and_then(TomlValue::as_str)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| format!("build_profiles.toml: profile '{id}' missing 'target_triple'"))?
        .to_string();

    let milestone = tbl
        .get("milestone")
        .and_then(TomlValue::as_str)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| format!("build_profiles.toml: profile '{id}' missing 'milestone'"))?
        .to_string();

    let fallbacks = parse_string_array(tbl.get("fallbacks"), &id, "fallbacks")?;
    for fb in &fallbacks {
        if !ALLOWED_FALLBACKS.contains(&fb.as_str()) {
            return Err(format!(
                "build_profiles.toml: profile '{id}' has unknown fallback '{fb}'"
            ));
        }
    }

    let edge_classes_allowed =
        parse_string_array(tbl.get("edge_classes_allowed"), &id, "edge_classes_allowed")?;
    if edge_classes_allowed.is_empty() {
        return Err(format!(
            "build_profiles.toml: profile '{id}' has empty 'edge_classes_allowed'"
        ));
    }
    for ec in &edge_classes_allowed {
        if !ALLOWED_EDGE_CLASSES.contains(&ec.as_str()) {
            return Err(format!(
                "build_profiles.toml: profile '{id}' has unknown edge class '{ec}'"
            ));
        }
    }

    let mut features = BTreeMap::new();
    let feat_tbl = tbl
        .get("features")
        .and_then(TomlValue::as_table)
        .ok_or_else(|| format!("build_profiles.toml: profile '{id}' missing table 'features'"))?;
    for (pkg, v) in feat_tbl {
        let arr = parse_string_array(Some(v), &id, &format!("features.{pkg}"))?;
        features.insert(pkg.clone(), arr);
    }

    let mut process = BTreeMap::new();
    let proc_tbl = tbl
        .get("process")
        .and_then(TomlValue::as_table)
        .ok_or_else(|| format!("build_profiles.toml: profile '{id}' missing table 'process'"))?;
    for (bin, v) in proc_tbl {
        let pt = v.as_table().ok_or_else(|| {
            format!("build_profiles.toml: profile '{id}' process.{bin} must be a table")
        })?;
        for pk in pt.keys() {
            if !matches!(
                pk.as_str(),
                "os_user" | "role" | "package" | "uses_runtime" | "satellite"
            ) {
                return Err(format!(
                    "build_profiles.toml: profile '{id}' process.{bin} has unknown field '{pk}'"
                ));
            }
        }
        let os_user = pt
            .get("os_user")
            .and_then(TomlValue::as_str)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| {
                format!("build_profiles.toml: profile '{id}' process.{bin} missing 'os_user'")
            })?
            .to_string();
        let role = pt
            .get("role")
            .and_then(TomlValue::as_str)
            .unwrap_or("service")
            .to_string();
        let package = pt
            .get("package")
            .and_then(TomlValue::as_str)
            .unwrap_or(bin.as_str())
            .to_string();
        let uses_runtime = pt
            .get("uses_runtime")
            .and_then(TomlValue::as_bool)
            .unwrap_or(true);
        let satellite = pt
            .get("satellite")
            .and_then(TomlValue::as_bool)
            .unwrap_or(false);
        process.insert(
            bin.clone(),
            ProcessSpec {
                os_user,
                role,
                package,
                uses_runtime,
                satellite,
            },
        );
    }
    for bin in &binaries {
        if !process.contains_key(bin) {
            return Err(format!(
                "build_profiles.toml: profile '{id}' binary '{bin}' missing process entry"
            ));
        }
    }

    Ok(BuildProfile {
        id,
        binaries,
        features,
        target_triple,
        milestone,
        fallbacks,
        process,
        edge_classes_allowed,
    })
}

fn parse_string_array(
    val: Option<&TomlValue>,
    profile_id: &str,
    field: &str,
) -> Result<Vec<String>, String> {
    let arr = val
        .and_then(TomlValue::as_array)
        .ok_or_else(|| format!("build_profiles.toml: profile '{profile_id}' missing array '{field}'"))?;
    let mut out = Vec::with_capacity(arr.len());
    for item in arr {
        let s = item.as_str().ok_or_else(|| {
            format!("build_profiles.toml: profile '{profile_id}' field '{field}' must contain strings")
        })?;
        out.push(s.to_string());
    }
    Ok(out)
}

#[derive(Debug, Clone)]
pub struct ProfileReceipt {
    pub profile_id: String,
    pub invocation_mode: String,
    pub cargo_argv: Vec<String>,
    pub manifest_digest: String,
    pub profile_row_digest: String,
    pub resolved_graph_digest: String,
    pub lock_digest: String,
    pub declared_features: BTreeMap<String, Vec<String>>,
}

pub fn parse_profile_receipt_json(src: &str) -> Result<ProfileReceipt, String> {
    let val = parse_json(src)?;
    let req_str = |k: &str| -> Result<String, String> {
        val.get(k)
            .and_then(JsonValue::as_str)
            .map(ToOwned::to_owned)
            .ok_or_else(|| format!("profile receipt missing string field '{k}'"))
    };
    let cargo_argv = val
        .get("cargo_argv")
        .and_then(JsonValue::as_array)
        .unwrap_or_default()
        .iter()
        .map(|arg| arg.as_str().map(ToOwned::to_owned)
            .ok_or("profile receipt cargo_argv must contain only strings"))
        .collect::<Result<Vec<_>, _>>()?;

    let mut declared_features = BTreeMap::new();
    if let Some(obj) = val.get("declared_features").and_then(JsonValue::as_object) {
        for (pkg, feats_val) in obj {
            let mut feats = Vec::new();
            if let Some(arr) = feats_val.as_array() {
                for f in arr {
                    if let Some(s) = f.as_str() {
                        feats.push(s.to_string());
                    }
                }
            }
            feats.sort();
            feats.dedup();
            declared_features.insert(pkg.clone(), feats);
        }
    }

    Ok(ProfileReceipt {
        profile_id: req_str("profile_id")?,
        invocation_mode: req_str("invocation_mode")?,
        cargo_argv,
        manifest_digest: req_str("manifest_digest")?,
        profile_row_digest: req_str("profile_row_digest")?,
        resolved_graph_digest: req_str("resolved_graph_digest")?,
        lock_digest: req_str("lock_digest")?,
        declared_features,
    })
}

// ============================================================================
// deny.toml policy parser & SPDX expression evaluator
// ============================================================================

#[derive(Debug, Clone)]
pub struct DenyPolicy {
    pub graph_all_features: Option<bool>,
    /// `[graph].targets`: the triples cargo-deny resolves the graph for (strings, or tables with a `triple`).
    pub graph_targets: Vec<String>,
    pub allowed_licenses: BTreeSet<String>,
    pub clarified_rider_crates: BTreeSet<String>,
    pub rider_exception_crates: BTreeSet<String>,
    pub bans_wildcards: Option<String>,
    pub bans_allow_wildcard_paths: Option<bool>,
    pub denied_crates: BTreeSet<String>,
    /// `wrappers` given on a `[bans].deny` entry, by lowercased crate name (BD-950).
    pub ban_wrappers: BTreeMap<String, BTreeSet<String>>,
    pub allow_registries: BTreeSet<String>,
    pub allow_git: BTreeSet<String>,
    pub unknown_registry: String,
    pub unknown_git: String,
    pub required_git_spec: Option<String>,
}

pub fn parse_deny_toml(src: &str) -> Result<DenyPolicy, String> {
    let root = parse_toml(src)?;

    let graph_all_features = root
        .get("graph")
        .and_then(TomlValue::as_table)
        .and_then(|g| g.get("all-features"))
        .and_then(TomlValue::as_bool);
    let graph_targets = root
        .get("graph")
        .and_then(TomlValue::as_table)
        .and_then(|g| g.get("targets"))
        .and_then(TomlValue::as_array)
        .unwrap_or_default()
        .iter()
        .map(|t| {
            t.as_str()
                .or_else(|| t.as_table().and_then(|table| table.get("triple")).and_then(TomlValue::as_str))
                .map(str::to_string)
                .ok_or_else(|| "deny.toml [graph].targets: each entry must be a triple or a table with `triple`".to_string())
        })
        .collect::<Result<Vec<_>, _>>()?;

    let mut allowed_licenses = BTreeSet::new();
    let mut clarified_rider_crates = BTreeSet::new();
    let mut rider_exception_crates = BTreeSet::new();
    if let Some(lic) = root.get("licenses").and_then(TomlValue::as_table) {
        if let Some(arr) = lic.get("allow").and_then(TomlValue::as_array) {
            for item in arr {
                if let Some(s) = item.as_str() {
                    allowed_licenses.insert(s.to_string());
                }
            }
        }
        if let Some(exceptions) = lic.get("exceptions").and_then(TomlValue::as_array) {
            for item in exceptions {
                if let Some(t) = item.as_table() {
                    let krate = t
                        .get("crate")
                        .or_else(|| t.get("name"))
                        .and_then(TomlValue::as_str)
                        .unwrap_or("");
                    let base = krate.split('@').next().unwrap_or(krate);
                    let allows_rider = t
                        .get("allow")
                        .and_then(TomlValue::as_array)
                        .is_some_and(|arr| {
                            arr.iter()
                                .filter_map(TomlValue::as_str)
                                .any(is_rider_license_ref)
                        });
                    if !base.is_empty() && allows_rider {
                        rider_exception_crates.insert(base.to_string());
                    }
                }
            }
        }
        if let Some(clarifies) = lic.get("clarify").and_then(TomlValue::as_array) {
            for item in clarifies {
                if let Some(t) = item.as_table() {
                    let expr = t.get("expression").and_then(TomlValue::as_str).unwrap_or("");
                    let krate = t
                        .get("crate")
                        .or_else(|| t.get("name"))
                        .and_then(TomlValue::as_str)
                        .unwrap_or("");
                    let base = krate.split('@').next().unwrap_or(krate);
                    let files_ok = t
                        .get("license-files")
                        .and_then(TomlValue::as_array)
                        .is_some_and(|files| {
                            !files.is_empty()
                                && files.iter().all(|f| {
                                    f.as_table().is_some_and(|ft| {
                                        let has_path = ft
                                            .get("path")
                                            .and_then(TomlValue::as_str)
                                            .is_some_and(|p| !p.trim().is_empty());
                                        let hash_ok = ft.get("hash").and_then(TomlValue::as_int)
                                            == Some(RIDER_CARGO_DENY_HASH);
                                        has_path && hash_ok
                                    })
                                })
                        });
                    if is_rider_license_ref(expr) && !base.is_empty() && files_ok {
                        clarified_rider_crates.insert(base.to_string());
                    }
                }
            }
        }
    }

    let mut denied_crates = BTreeSet::new();
    let mut ban_wrappers: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut bans_wildcards = None;
    let mut bans_allow_wildcard_paths = None;
    if let Some(bans) = root.get("bans").and_then(TomlValue::as_table) {
        bans_wildcards = bans
            .get("wildcards")
            .and_then(TomlValue::as_str)
            .map(ToOwned::to_owned);
        bans_allow_wildcard_paths = bans
            .get("allow-wildcard-paths")
            .and_then(TomlValue::as_bool);
        if let Some(arr) = bans.get("deny").and_then(TomlValue::as_array) {
            for item in arr {
                if let Some(s) = item.as_str() {
                    denied_crates.insert(s.to_ascii_lowercase());
                } else if let Some(t) = item.as_table()
                    && let Some(name) = t
                        .get("name")
                        .or_else(|| t.get("crate"))
                        .and_then(TomlValue::as_str)
                {
                    let base = name.split('@').next().unwrap_or(name).to_ascii_lowercase();
                    if let Some(wrappers) = t.get("wrappers").and_then(TomlValue::as_array) {
                        let set = ban_wrappers.entry(base.clone()).or_default();
                        for w in wrappers {
                            // A non-string wrapper is kept as an impossible name, so the baseline refuses it.
                            set.insert(w.as_str().map_or_else(|| "<non-string>".to_string(), str::to_ascii_lowercase));
                        }
                    }
                    denied_crates.insert(base);
                }
            }
        }
    }

    let mut allow_registries = BTreeSet::new();
    let mut allow_git = BTreeSet::new();
    let mut unknown_registry = "warn".to_string();
    let mut unknown_git = "warn".to_string();
    let mut required_git_spec = None;

    if let Some(sources) = root.get("sources").and_then(TomlValue::as_table) {
        if let Some(s) = sources.get("unknown-registry").and_then(TomlValue::as_str) {
            unknown_registry = s.to_string();
        }
        if let Some(s) = sources.get("unknown-git").and_then(TomlValue::as_str) {
            unknown_git = s.to_string();
        }
        if let Some(s) = sources.get("required-git-spec").and_then(TomlValue::as_str) {
            required_git_spec = Some(s.to_string());
        }
        if let Some(arr) = sources.get("allow-registry").and_then(TomlValue::as_array) {
            for item in arr {
                if let Some(s) = item.as_str() {
                    allow_registries.insert(s.trim_end_matches('/').to_string());
                }
            }
        }
        if let Some(arr) = sources.get("allow-git").and_then(TomlValue::as_array) {
            for item in arr {
                if let Some(s) = item.as_str() {
                    allow_git.insert(normalize_git_url(s));
                }
            }
        }
    }

    Ok(DenyPolicy {
        graph_all_features,
        graph_targets,
        allowed_licenses,
        clarified_rider_crates,
        rider_exception_crates,
        ban_wrappers,
        bans_wildcards,
        bans_allow_wildcard_paths,
        denied_crates,
        allow_registries,
        allow_git,
        unknown_registry,
        unknown_git,
        required_git_spec,
    })
}

pub fn normalize_git_url(url: &str) -> String {
    let without_prefix = url.strip_prefix("git+").unwrap_or(url);
    let base = without_prefix
        .split('#')
        .next()
        .unwrap_or(without_prefix)
        .split('?')
        .next()
        .unwrap_or(without_prefix);
    base.trim_end_matches('/')
        .trim_end_matches(".git")
        .to_string()
}

/// Evaluates an SPDX expression (supports `OR`, `/`, `AND`, `WITH`, and parentheses)
/// against an allow-list. As in cargo-deny's lax parsing, the operators may also be written in lower case
/// (`MIT or Apache-2.0`, which bincode-next publishes); every licence id is still checked against `allowed`.
pub fn spdx_expression_allowed(expr: &str, allowed: &BTreeSet<String>) -> bool {
    let tokens = tokenize_spdx(expr);
    if tokens.is_empty() {
        return false;
    }
    let mut pos = 0usize;
    let Ok(result) = parse_spdx_or(&tokens, &mut pos, allowed) else {
        return false;
    };
    pos == tokens.len() && result
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum SpdxTok {
    LParen,
    RParen,
    And,
    Or,
    Ident(String),
}

fn tokenize_spdx(expr: &str) -> Vec<SpdxTok> {
    let mut raw = Vec::new();
    let mut cur = String::new();
    for ch in expr.chars() {
        match ch {
            '(' => {
                if !cur.is_empty() {
                    raw.push(std::mem::take(&mut cur));
                }
                raw.push("(".to_string());
            }
            ')' => {
                if !cur.is_empty() {
                    raw.push(std::mem::take(&mut cur));
                }
                raw.push(")".to_string());
            }
            '/' => {
                if !cur.is_empty() {
                    raw.push(std::mem::take(&mut cur));
                }
                raw.push("OR".to_string());
            }
            c if c.is_whitespace() => {
                if !cur.is_empty() {
                    raw.push(std::mem::take(&mut cur));
                }
            }
            c => cur.push(c),
        }
    }
    if !cur.is_empty() {
        raw.push(cur);
    }

    // Merge `<id> WITH <exception>` into a single identifier token.
    let mut out = Vec::new();
    let mut i = 0;
    while i < raw.len() {
        match raw[i].as_str() {
            "(" => out.push(SpdxTok::LParen),
            ")" => out.push(SpdxTok::RParen),
            "AND" | "and" => out.push(SpdxTok::And),
            "OR" | "or" => out.push(SpdxTok::Or),
            id => {
                if i + 2 < raw.len() && matches!(raw[i + 1].as_str(), "WITH" | "with") {
                    out.push(SpdxTok::Ident(format!("{id} WITH {}", raw[i + 2])));
                    i += 2;
                } else {
                    out.push(SpdxTok::Ident(id.to_string()));
                }
            }
        }
        i += 1;
    }
    out
}

fn parse_spdx_or(
    toks: &[SpdxTok],
    pos: &mut usize,
    allowed: &BTreeSet<String>,
) -> Result<bool, ()> {
    let mut lhs = parse_spdx_and(toks, pos, allowed)?;
    while matches!(toks.get(*pos), Some(SpdxTok::Or)) {
        *pos += 1;
        let rhs = parse_spdx_and(toks, pos, allowed)?;
        lhs = lhs || rhs;
    }
    Ok(lhs)
}

fn parse_spdx_and(
    toks: &[SpdxTok],
    pos: &mut usize,
    allowed: &BTreeSet<String>,
) -> Result<bool, ()> {
    let mut lhs = parse_spdx_atom(toks, pos, allowed)?;
    while matches!(toks.get(*pos), Some(SpdxTok::And)) {
        *pos += 1;
        let rhs = parse_spdx_atom(toks, pos, allowed)?;
        lhs = lhs && rhs;
    }
    Ok(lhs)
}

fn parse_spdx_atom(
    toks: &[SpdxTok],
    pos: &mut usize,
    allowed: &BTreeSet<String>,
) -> Result<bool, ()> {
    match toks.get(*pos) {
        Some(SpdxTok::LParen) => {
            *pos += 1;
            let v = parse_spdx_or(toks, pos, allowed)?;
            if !matches!(toks.get(*pos), Some(SpdxTok::RParen)) {
                return Err(());
            }
            *pos += 1;
            Ok(v)
        }
        Some(SpdxTok::Ident(id)) => {
            *pos += 1;
            Ok(allowed.contains(id))
        }
        _ => Err(()),
    }
}

// ============================================================================
// Cargo metadata & Cargo.lock parsing
// ============================================================================

#[derive(Debug, Clone)]
pub struct DirectDep {
    pub name: String,
    pub kind: Option<String>,
    pub optional: bool,
}

#[derive(Debug, Clone)]
pub struct MetaPackage {
    pub id: String,
    pub name: String,
    pub version: String,
    pub source: Option<String>,
    pub checksum: Option<String>,
    pub license: Option<String>,
    pub license_file: Option<String>,
    pub manifest_path: String,
    pub links: Option<String>,
    pub has_build_script: bool,
    pub bin_targets: Vec<String>,
    pub dependencies: Vec<DirectDep>,
    pub declared_features: BTreeMap<String, Vec<String>>,
}

#[derive(Debug, Clone)]
pub struct ResolveEdge {
    pub pkg_id: String,
    pub name: String,
    pub kinds: Vec<Option<String>>, // None = normal, Some("build"), Some("dev")
}

#[derive(Debug, Clone)]
pub struct ResolveNode {
    pub id: String,
    pub features: Vec<String>,
    pub deps: Vec<ResolveEdge>,
}

#[derive(Debug, Clone)]
pub struct CargoMetadata {
    pub workspace_root: String,
    pub workspace_members: BTreeSet<String>,
    pub packages: BTreeMap<String, MetaPackage>,
    pub resolve_root: Option<String>,
    pub resolve_nodes: BTreeMap<String, ResolveNode>,
}

impl CargoMetadata {
    fn validate_resolved_graph(&self) -> Result<(), String> {
        if self.resolve_nodes.is_empty() {
            return Err("cargo metadata contains no resolved dependency graph".into());
        }
        let require_resolved = |id: &str| {
            if !self.packages.contains_key(id) {
                Err(format!("resolved package `{id}` missing from packages"))
            } else if !self.resolve_nodes.contains_key(id) {
                Err(format!("package `{id}` missing from resolve.nodes"))
            } else {
                Ok(())
            }
        };
        for id in self.workspace_members.iter().chain(self.resolve_root.iter()) {
            require_resolved(id)?;
        }
        for (id, node) in &self.resolve_nodes {
            require_resolved(id)?;
            for edge in &node.deps {
                require_resolved(&edge.pkg_id)?;
            }
        }
        Ok(())
    }

    pub(crate) fn profile_package_id(&self, package: &str) -> Result<&str, String> {
        let mut matching = self.workspace_members.iter().filter(|id| {
            self.packages.get(*id).is_some_and(|pkg| pkg.source.is_none() && pkg.name == package)
        });
        let id = matching.next().ok_or_else(|| format!("package `{package}` is not a workspace member"))?;
        if matching.next().is_some() {
            return Err(format!("package `{package}` has ambiguous workspace identities"));
        }
        if !self.resolve_nodes.contains_key(id) {
            return Err(format!("package `{package}` has no resolve node"));
        }
        Ok(id)
    }
}

pub fn parse_cargo_metadata_json(
    src: &str,
    fixture_root: Option<&Path>,
) -> Result<CargoMetadata, String> {
    parse_cargo_metadata(src, fixture_root, false)
}

/// The isolated profile projection has already resolved every edge for its target.
pub(crate) fn parse_projected_cargo_metadata_json(
    src: &str,
    fixture_root: Option<&Path>,
) -> Result<CargoMetadata, String> {
    parse_cargo_metadata(src, fixture_root, true)
}

fn parse_cargo_metadata(
    src: &str,
    fixture_root: Option<&Path>,
    require_resolved_targets: bool,
) -> Result<CargoMetadata, String> {
    let expanded = if let Some(root) = fixture_root {
        let root_str = root.to_string_lossy();
        src.replace("${FIXTURE_ROOT}", &root_str)
    } else {
        src.to_string()
    };
    let val = parse_json(&expanded)?;
    let workspace_root = val
        .get("workspace_root")
        .and_then(JsonValue::as_str)
        .unwrap_or("")
        .to_string();

    let mut workspace_members = BTreeSet::new();
    if let Some(arr) = val.get("workspace_members").and_then(JsonValue::as_array) {
        for item in arr {
            if let Some(s) = item.as_str() {
                workspace_members.insert(s.to_string());
            }
        }
    }

    let mut packages = BTreeMap::new();
    let pkgs_arr = val
        .get("packages")
        .and_then(JsonValue::as_array)
        .ok_or_else(|| "cargo metadata missing 'packages' array".to_string())?;

    for p in pkgs_arr {
        let id = p
            .get("id")
            .and_then(JsonValue::as_str)
            .ok_or_else(|| "cargo metadata package missing 'id'".to_string())?
            .to_string();
        if packages.contains_key(&id) {
            return Err(format!("duplicate cargo metadata package `{id}`"));
        }
        let name = p
            .get("name")
            .and_then(JsonValue::as_str)
            .ok_or_else(|| format!("cargo metadata package '{id}' missing 'name'"))?
            .to_string();
        let version = p
            .get("version")
            .and_then(JsonValue::as_str)
            .ok_or_else(|| format!("cargo metadata package '{id}' missing 'version'"))?
            .to_string();
        let source = p.get("source").and_then(JsonValue::as_str).map(ToOwned::to_owned);
        let checksum = p
            .get("checksum")
            .and_then(JsonValue::as_str)
            .map(ToOwned::to_owned);
        let license = p.get("license").and_then(JsonValue::as_str).map(ToOwned::to_owned);
        let license_file = p
            .get("license_file")
            .and_then(JsonValue::as_str)
            .map(ToOwned::to_owned);
        let manifest_path = p
            .get("manifest_path")
            .and_then(JsonValue::as_str)
            .unwrap_or("")
            .to_string();
        let links = p.get("links").and_then(JsonValue::as_str).map(ToOwned::to_owned);

        let mut has_build_script = false;
        let mut bin_targets = Vec::new();
        if let Some(targets) = p.get("targets").and_then(JsonValue::as_array) {
            for t in targets {
                if let Some(kinds) = t.get("kind").and_then(JsonValue::as_array) {
                    for k in kinds {
                        match k.as_str() {
                            Some("custom-build") => has_build_script = true,
                            Some("bin") => {
                                if let Some(tn) = t.get("name").and_then(JsonValue::as_str) {
                                    bin_targets.push(tn.to_string());
                                }
                            }
                            _ => {}
                        }
                    }
                }
            }
        }

        let mut dependencies = Vec::new();
        if let Some(deps) = p.get("dependencies").and_then(JsonValue::as_array) {
            for d in deps {
                let d_name = d
                    .get("name")
                    .and_then(JsonValue::as_str)
                    .unwrap_or("")
                    .to_string();
                let kind = d.get("kind").and_then(JsonValue::as_str).map(ToOwned::to_owned);
                let optional = d.get("optional").and_then(JsonValue::as_bool).unwrap_or(false);
                dependencies.push(DirectDep {
                    name: d_name,
                    kind,
                    optional,
                });
            }
        }

        let mut declared_features = BTreeMap::new();
        if let Some(fobj) = p.get("features").and_then(JsonValue::as_object) {
            for (fk, fv) in fobj {
                let mut fdeps = Vec::new();
                if let Some(arr) = fv.as_array() {
                    for x in arr {
                        if let Some(s) = x.as_str() {
                            fdeps.push(s.to_string());
                        }
                    }
                }
                declared_features.insert(fk.clone(), fdeps);
            }
        }

        packages.insert(
            id.clone(),
            MetaPackage {
                id,
                name,
                version,
                source,
                checksum,
                license,
                license_file,
                manifest_path,
                links,
                has_build_script,
                bin_targets,
                dependencies,
                declared_features,
            },
        );
    }

    let mut resolve_root = None;
    let mut resolve_nodes = BTreeMap::new();
    let resolve = val.get("resolve").filter(|r| !matches!(r, JsonValue::Null));
    if let Some(resolve) = resolve {
        resolve_root = resolve
            .get("root")
            .and_then(JsonValue::as_str)
            .map(ToOwned::to_owned);
        if let Some(nodes) = resolve.get("nodes").and_then(JsonValue::as_array) {
            for n in nodes {
                let nid = n
                    .get("id")
                    .and_then(JsonValue::as_str)
                    .ok_or_else(|| "resolve node missing 'id'".to_string())?
                    .to_string();
                if resolve_nodes.contains_key(&nid) {
                    return Err(format!("duplicate cargo metadata resolve node `{nid}`"));
                }
                let mut features = n
                    .get("features")
                    .and_then(JsonValue::as_array)
                    .map(|arr| {
                        arr.iter()
                            .filter_map(JsonValue::as_str)
                            .map(ToOwned::to_owned)
                            .collect::<Vec<_>>()
                    })
                    .unwrap_or_default();
                features.sort();
                features.dedup();

                let legacy_ids = n.get("dependencies").map(|value| {
                    let ids = value.as_array().ok_or_else(|| format!("resolve node `{nid}` has invalid dependencies array"))?;
                    ids.iter().map(|id| id.as_str().filter(|id| !id.is_empty())
                        .ok_or_else(|| format!("resolve node `{nid}` has an invalid dependency ID")))
                        .collect::<Result<Vec<_>, _>>()
                }).transpose()?;
                let mut deps = Vec::new();
                if let Some(value) = n.get("deps") {
                    let d_arr = value.as_array().ok_or_else(|| format!("resolve node `{nid}` has invalid deps array"))?;
                    for d in d_arr {
                        let pkg_id = d
                            .get("pkg")
                            .and_then(JsonValue::as_str)
                            .unwrap_or("")
                            .to_string();
                        let dname = d
                            .get("name")
                            .and_then(JsonValue::as_str)
                            .unwrap_or("")
                            .to_string();
                        let mut kinds = Vec::new();
                        if let Some(dk_arr) = d.get("dep_kinds").and_then(JsonValue::as_array) {
                            if dk_arr.is_empty() {
                                kinds.push(None);
                            } else {
                                for dk in dk_arr {
                                    if require_resolved_targets
                                        && dk.get("target").is_some_and(|target| !matches!(target, JsonValue::Null))
                                    {
                                        return Err(format!(
                                            "unresolved_dep_target_selector: resolve edge `{nid}` -> `{pkg_id}` has a non-null dep_kinds target"
                                        ));
                                    }
                                    kinds.push(
                                        dk.get("kind")
                                            .and_then(JsonValue::as_str)
                                            .map(ToOwned::to_owned),
                                    );
                                }
                            }
                        } else {
                            kinds.push(None);
                        }
                        deps.push(ResolveEdge {
                            pkg_id,
                            name: dname,
                            kinds,
                        });
                    }
                    if let Some(ids) = legacy_ids
                        && ids.into_iter().collect::<BTreeSet<_>>() != deps.iter().map(|edge| edge.pkg_id.as_str()).collect()
                    {
                        return Err(format!("resolve node `{nid}` has disagreeing dependency IDs in deps and dependencies"));
                    }
                } else if let Some(ids) = legacy_ids {
                    deps.extend(ids.into_iter().map(|id| ResolveEdge {
                        pkg_id: id.to_owned(),
                        name: String::new(),
                        kinds: vec![None],
                    }));
                }
                resolve_nodes.insert(
                    nid.clone(),
                    ResolveNode {
                        id: nid,
                        features,
                        deps,
                    },
                );
            }
        }
    }

    let metadata = CargoMetadata {
        workspace_root,
        workspace_members,
        packages,
        resolve_root,
        resolve_nodes,
    };
    if resolve.is_some() {
        metadata.validate_resolved_graph()?;
    }
    Ok(metadata)
}

type CargoLockChecksums = BTreeMap<(String, String, String), String>;

/// Parses `Cargo.lock` `[[package]]` entries into a `(name, version, source) -> checksum` map.
/// Fails on invalid TOML or malformed `package` entries (4.7).
pub fn parse_cargo_lock_checksums(src: &str) -> Result<CargoLockChecksums, String> {
    let root = parse_toml(src)?;
    if !root.is_empty() && !root.contains_key("version") && !root.contains_key("package") {
        return Err("Cargo.lock missing both 'version' and '[[package]]'".to_string());
    }
    let mut map = BTreeMap::new();
    if let Some(pkg_val) = root.get("package") {
        let arr = pkg_val
            .as_array()
            .ok_or_else(|| "Cargo.lock 'package' must be an array of tables".to_string())?;
        for (idx, item) in arr.iter().enumerate() {
            let t = item
                .as_table()
                .ok_or_else(|| format!("Cargo.lock package[{idx}] must be a table"))?;
            let name = t.get("name").and_then(TomlValue::as_str).unwrap_or("");
            let version = t.get("version").and_then(TomlValue::as_str).unwrap_or("");
            let source = t.get("source").and_then(TomlValue::as_str).unwrap_or("");
            let checksum = t.get("checksum").and_then(TomlValue::as_str);
            if let Some(cs) = checksum
                && !name.is_empty()
                && !version.is_empty()
                && !source.is_empty()
            {
                map.insert(
                    (name.to_string(), version.to_string(), source.to_string()),
                    cs.to_string(),
                );
            }
        }
    }
    Ok(map)
}

/// Reads and parses a `Cargo.lock` file, failing on any read or parse error (4.7).
pub fn load_cargo_lock(
    path: &Path,
) -> Result<(CargoLockChecksums, String), String> {
    let src = fs::read_to_string(path)
        .map_err(|e| format!("failed to read lock {}: {e}", path.display()))?;
    let checksums = parse_cargo_lock_checksums(&src)
        .map_err(|e| format!("failed to parse lock {}: {e}", path.display()))?;
    let digest = blake3_digest(src.as_bytes());
    Ok((checksums, digest))
}

// ============================================================================
// Diagnostics, Normalized Package Identity, and Report structures
// ============================================================================

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct PackageIdentity {
    pub name: String,
    pub version: String,
    pub source: String,
    pub pin: String, // crates.io checksum, 40-hex git rev, or "workspace"
}

impl PackageIdentity {
    pub fn display(&self) -> String {
        if self.pin.is_empty() {
            format!("{}@{} ({})", self.name, self.version, self.source)
        } else {
            format!(
                "{}@{} ({} [{}])",
                self.name, self.version, self.source, self.pin
            )
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckDiagnostic {
    pub code: String,
    pub refusal_code: Option<String>,
    pub profile: Option<String>,
    pub process: Option<String>,
    pub package: Option<String>,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NormalizedPackageEntry {
    pub identity: PackageIdentity,
    pub edge_classes: BTreeSet<String>,
    pub features: Vec<String>,
    pub covered_rider: bool,
    pub third_party_native: bool,
    pub native_reasons: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct CheckReport {
    pub profile_id: String,
    pub manifest_digest: Option<String>,
    pub profile_row_digest: Option<String>,
    pub resolved_graph_digest: String,
    pub lock_digest: Option<String>,
    pub diagnostics: Vec<CheckDiagnostic>,
    pub refusal_codes: BTreeSet<String>,
    pub normalized_inventory: Vec<NormalizedPackageEntry>,
}

impl CheckReport {
    pub fn passed(&self) -> bool {
        self.diagnostics.is_empty() && self.refusal_codes.is_empty()
    }

    pub fn exit_code(&self) -> u8 {
        if self.refusal_codes.contains(REFUSAL_SECOND_ASUPERSYNC_ID) {
            EXIT_REFUSAL_501
        } else if !self.diagnostics.is_empty() || !self.refusal_codes.is_empty() {
            1
        } else {
            0
        }
    }

    pub fn to_json_value(&self) -> JsonValue {
        let mut root = BTreeMap::new();
        root.insert(
            "verdict".to_string(),
            JsonValue::Str(if self.passed() { "PASS" } else { "FAIL" }.to_string()),
        );
        root.insert(
            "exit_code".to_string(),
            JsonValue::Number(self.exit_code().to_string()),
        );
        root.insert(
            "profile_id".to_string(),
            JsonValue::Str(self.profile_id.clone()),
        );
        root.insert(
            "manifest_digest".to_string(),
            match &self.manifest_digest {
                Some(d) => JsonValue::Str(d.clone()),
                None => JsonValue::Null,
            },
        );
        root.insert(
            "profile_row_digest".to_string(),
            match &self.profile_row_digest {
                Some(d) => JsonValue::Str(d.clone()),
                None => JsonValue::Null,
            },
        );
        root.insert(
            "resolved_graph_digest".to_string(),
            if self.resolved_graph_digest.is_empty() { JsonValue::Null }
            else { JsonValue::Str(self.resolved_graph_digest.clone()) },
        );
        root.insert(
            "lock_digest".to_string(),
            match &self.lock_digest {
                Some(d) => JsonValue::Str(d.clone()),
                None => JsonValue::Null,
            },
        );
        root.insert(
            "refusal_codes".to_string(),
            JsonValue::Array(
                self.refusal_codes
                    .iter()
                    .map(|c| JsonValue::Str(c.clone()))
                    .collect(),
            ),
        );

        let diags = self
            .diagnostics
            .iter()
            .map(|d| {
                let mut m = BTreeMap::new();
                m.insert("code".to_string(), JsonValue::Str(d.code.clone()));
                m.insert(
                    "refusal_code".to_string(),
                    match &d.refusal_code {
                        Some(r) => JsonValue::Str(r.clone()),
                        None => JsonValue::Null,
                    },
                );
                m.insert(
                    "profile".to_string(),
                    match &d.profile {
                        Some(p) => JsonValue::Str(p.clone()),
                        None => JsonValue::Null,
                    },
                );
                m.insert(
                    "process".to_string(),
                    match &d.process {
                        Some(p) => JsonValue::Str(p.clone()),
                        None => JsonValue::Null,
                    },
                );
                m.insert(
                    "package".to_string(),
                    match &d.package {
                        Some(p) => JsonValue::Str(p.clone()),
                        None => JsonValue::Null,
                    },
                );
                m.insert("detail".to_string(), JsonValue::Str(d.detail.clone()));
                JsonValue::Object(m)
            })
            .collect();
        root.insert("diagnostics".to_string(), JsonValue::Array(diags));

        let inv = self
            .normalized_inventory
            .iter()
            .map(|e| {
                let mut m = BTreeMap::new();
                m.insert("name".to_string(), JsonValue::Str(e.identity.name.clone()));
                m.insert(
                    "version".to_string(),
                    JsonValue::Str(e.identity.version.clone()),
                );
                m.insert(
                    "source".to_string(),
                    JsonValue::Str(e.identity.source.clone()),
                );
                m.insert("pin".to_string(), JsonValue::Str(e.identity.pin.clone()));
                m.insert(
                    "edge_classes".to_string(),
                    JsonValue::Array(
                        e.edge_classes
                            .iter()
                            .map(|c| JsonValue::Str(c.clone()))
                            .collect(),
                    ),
                );
                m.insert(
                    "features".to_string(),
                    JsonValue::Array(e.features.iter().map(|f| JsonValue::Str(f.clone())).collect()),
                );
                m.insert(
                    "covered_rider".to_string(),
                    JsonValue::Bool(e.covered_rider),
                );
                m.insert(
                    "license_permission_granted".to_string(),
                    JsonValue::Bool(false),
                );
                m.insert(
                    "third_party_native".to_string(),
                    JsonValue::Bool(e.third_party_native),
                );
                m.insert(
                    "native_reasons".to_string(),
                    JsonValue::Array(
                        e.native_reasons
                            .iter()
                            .map(|r| JsonValue::Str(r.clone()))
                            .collect(),
                    ),
                );
                JsonValue::Object(m)
            })
            .collect();
        root.insert("normalized_inventory".to_string(), JsonValue::Array(inv));
        JsonValue::Object(root)
    }
}

// ============================================================================
// Core checking engine
// ============================================================================

/// Validates raw `Cargo.toml` manifests for source violations (`branch`, `tag`,
/// missing 40-hex `rev`, or local sibling `path = "../..."`).
pub fn check_raw_manifest_sources(
    manifest_toml: &str,
    manifest_label: &str,
    workspace_root: Option<&Path>,
    manifest_path: Option<&Path>,
    profile_id: Option<&str>,
    diagnostics: &mut Vec<CheckDiagnostic>,
) {
    let parsed = match parse_toml(manifest_toml) {
        Ok(t) => t,
        Err(e) => {
            diagnostics.push(CheckDiagnostic {
                code: "manifest_parse_error".to_string(),
                refusal_code: None,
                profile: profile_id.map(ToOwned::to_owned),
                process: None,
                package: Some(manifest_label.to_string()),
                detail: e,
            });
            return;
        }
    };

    let pkg_name = parsed
        .get("package")
        .and_then(TomlValue::as_table)
        .and_then(|p| p.get("name"))
        .and_then(TomlValue::as_str)
        .unwrap_or(manifest_label)
        .to_string();

    let mut dep_tables: Vec<(String, &BTreeMap<String, TomlValue>)> = Vec::new();
    for section in ["dependencies", "build-dependencies", "dev-dependencies"] {
        if let Some(t) = parsed.get(section).and_then(TomlValue::as_table) {
            dep_tables.push((section.to_string(), t));
        }
    }
    if let Some(target_tbl) = parsed.get("target").and_then(TomlValue::as_table) {
        for (cfg_key, cfg_val) in target_tbl {
            if let Some(ct) = cfg_val.as_table() {
                for section in ["dependencies", "build-dependencies", "dev-dependencies"] {
                    if let Some(t) = ct.get(section).and_then(TomlValue::as_table) {
                        dep_tables.push((format!("target.{cfg_key}.{section}"), t));
                    }
                }
            }
        }
    }
    if let Some(ws) = parsed.get("workspace").and_then(TomlValue::as_table)
        && let Some(t) = ws.get("dependencies").and_then(TomlValue::as_table)
    {
        dep_tables.push(("workspace.dependencies".to_string(), t));
    }
    if let Some(patch_tbl) = parsed.get("patch").and_then(TomlValue::as_table) {
        for (reg_key, reg_val) in patch_tbl {
            if let Some(t) = reg_val.as_table() {
                dep_tables.push((format!("patch.{reg_key}"), t));
            }
        }
    }

    for (section, table) in dep_tables {
        for (dep_key, dep_val) in table {
            let Some(dt) = dep_val.as_table() else {
                continue;
            };
            let dep_name = dt
                .get("package")
                .and_then(TomlValue::as_str)
                .unwrap_or(dep_key.as_str());

            // 1. Floating git source check: branch/tag or non-40-hex rev rejected.
            if let Some(git_url) = dt.get("git").and_then(TomlValue::as_str) {
                let has_branch = dt.contains_key("branch");
                let has_tag = dt.contains_key("tag");
                let rev = dt.get("rev").and_then(TomlValue::as_str);
                let valid_rev = rev.map(is_full_40_hex).unwrap_or(false);
                if has_branch || has_tag || !valid_rev {
                    diagnostics.push(CheckDiagnostic {
                        code: "floating_source".to_string(),
                        refusal_code: None,
                        profile: profile_id.map(ToOwned::to_owned),
                        process: None,
                        package: Some(dep_name.to_string()),
                        detail: format!(
                            "{pkg_name} [{section}] depends on '{dep_name}' via git '{git_url}' without an immutable 40-hex rev (branch={has_branch}, tag={has_tag}, rev={rev:?})"
                        ),
                    });
                }
            }

            // 2. Alternate registry check in raw manifests.
            if let Some(reg_name) = dt.get("registry").and_then(TomlValue::as_str)
                && reg_name != "crates-io"
            {
                diagnostics.push(CheckDiagnostic {
                    code: "unapproved_registry".to_string(),
                    refusal_code: None,
                    profile: profile_id.map(ToOwned::to_owned),
                    process: None,
                    package: Some(dep_name.to_string()),
                    detail: format!(
                        "{pkg_name} [{section}] depends on '{dep_name}' from unapproved registry '{reg_name}'"
                    ),
                });
            }

            // 3. Local sibling path check: path escaping workspace root (e.g. `../asupersync`).
            if let Some(path_str) = dt.get("path").and_then(TomlValue::as_str) {
                let escapes_workspace = path_escapes_workspace(path_str, manifest_path, workspace_root);
                if escapes_workspace {
                    diagnostics.push(CheckDiagnostic {
                        code: "local_sibling_path".to_string(),
                        refusal_code: None,
                        profile: profile_id.map(ToOwned::to_owned),
                        process: None,
                        package: Some(dep_name.to_string()),
                        detail: format!(
                            "{pkg_name} [{section}] depends on local sibling path '{path_str}' outside workspace root"
                        ),
                    });
                }
            }
        }
    }
}

/// Scans the workspace root `Cargo.toml` (including `[workspace.dependencies]` and `[patch.*]`)
/// plus every workspace member `Cargo.toml`, deduplicating paths and failing on read errors (4.4).
pub fn scan_workspace_raw_manifests(
    workspace_root: &Path,
    member_manifests: &[(&str, &Path)],
    profile_id: Option<&str>,
    diagnostics: &mut Vec<CheckDiagnostic>,
) {
    let mut seen: BTreeSet<PathBuf> = BTreeSet::new();
    let root_manifest = workspace_root.join("Cargo.toml");
    let manifests = std::iter::once(("workspace-root", root_manifest.as_path()))
        .chain(member_manifests.iter().copied());
    for (label, path) in manifests {
        let read = crate::rust_scan::resolve_contained_path(workspace_root, path).and_then(|resolved| {
            if !seen.insert(resolved.clone()) { return Ok(()); }
            let src = fs::read_to_string(&resolved).map_err(|e| format!("{}: {e}", resolved.display()))?;
            check_raw_manifest_sources(
                &src,
                label,
                Some(workspace_root),
                Some(&resolved),
                profile_id,
                diagnostics,
            );
            Ok::<_, String>(())
        });
        if let Err(detail) = read {
            diagnostics.push(CheckDiagnostic {
                code: "manifest_read_error".to_string(),
                refusal_code: None,
                profile: profile_id.map(ToOwned::to_owned),
                process: None,
                package: Some(label.to_string()),
                detail,
            });
        }
    }
}

fn local_path_is_contained(path: &Path, root: &Path) -> bool {
    // Some declared-only fixtures have no materialized workspace. Where
    // there is a real root, even an unresolved suffix must stay under it.
    let canonical_root = match root.canonicalize() {
        Ok(root) => root,
        Err(error) => {
            return error.kind() == std::io::ErrorKind::NotFound
                && !root.is_symlink()
                && normalize_lexical(path).starts_with(normalize_lexical(root));
        }
    };
    for ancestor in path.ancestors() {
        match ancestor.canonicalize() {
            Ok(resolved) => {
                // Only plain descendants stay contained when part of the path is missing.
                return resolved.starts_with(&canonical_root) && path.strip_prefix(ancestor).is_ok_and(|suffix| {
                    suffix.components().all(|part| matches!(part, std::path::Component::Normal(_)))
                });
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound && !ancestor.is_symlink() => {}
            Err(_) => return false,
        }
    }
    false
}

fn path_escapes_workspace(
    dep_path: &str,
    manifest_path: Option<&Path>,
    workspace_root: Option<&Path>,
) -> bool {
    let p = Path::new(dep_path);
    if p.is_absolute() {
        if let Some(ws) = workspace_root {
            return !local_path_is_contained(p, ws);
        }
        return true;
    }
    if let (Some(mp), Some(ws)) = (manifest_path, workspace_root) {
        let base = mp.parent().unwrap_or(ws);
        return !local_path_is_contained(&base.join(p), ws);
    }
    // Without concrete filesystem context (e.g. standalone manifest snippet):
    // normalize lexically (preserving leading `..`), count exact leading ParentDir
    // segments rather than stripping arbitrary `../` prefixes, and allow ONLY exact
    // intra-workspace crate siblings (`../fpline-*`, `../xtask`, `../../xtask`, or
    // `../../crates/fpline-*`).
    let norm = normalize_lexical(p);
    let mut up_count = 0usize;
    let mut tail: Vec<&str> = Vec::new();
    for comp in norm.components() {
        match comp {
            std::path::Component::ParentDir => {
                if !tail.is_empty() {
                    return true;
                }
                up_count += 1;
            }
            std::path::Component::Normal(s) => {
                let Some(seg) = s.to_str() else {
                    return true;
                };
                tail.push(seg);
            }
            std::path::Component::CurDir => {}
            std::path::Component::RootDir | std::path::Component::Prefix(_) => return true,
        }
    }
    let is_allowed_intra_workspace = match up_count {
        0 => true,
        1 => tail.len() == 1 && (tail[0].starts_with("fpline-") || tail[0] == "xtask"),
        2 => {
            (tail.len() == 1 && tail[0] == "xtask")
                || (tail.len() == 2 && tail[0] == "crates" && tail[1].starts_with("fpline-"))
        }
        _ => false,
    };
    !is_allowed_intra_workspace
}

fn normalize_lexical(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    let mut is_abs = false;
    let mut normal_depth = 0usize;
    for comp in path.components() {
        match comp {
            std::path::Component::CurDir => {}
            std::path::Component::RootDir | std::path::Component::Prefix(_) => {
                is_abs = true;
                out.push(comp.as_os_str());
            }
            std::path::Component::ParentDir => {
                if normal_depth > 0 {
                    out.pop();
                    normal_depth -= 1;
                } else if !is_abs {
                    out.push("..");
                }
            }
            std::path::Component::Normal(seg) => {
                out.push(seg);
                normal_depth += 1;
            }
        }
    }
    out
}

pub fn is_full_40_hex(s: &str) -> bool {
    s.len() == 40 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// Checks whether a git source URL from `cargo metadata` carries an explicit `?rev=<40-hex>`
/// and no floating `branch=` or `tag=` query parameter.
pub fn parse_git_source_rev(source: &str) -> Result<(String, String), String> {
    let body = source
        .strip_prefix("git+")
        .ok_or_else(|| format!("not a git source: '{source}'"))?;
    let (before_frag, frag) = match body.split_once('#') {
        Some((a, b)) => (a, Some(b)),
        None => (body, None),
    };
    let (repo_url, query) = match before_frag.split_once('?') {
        Some((a, b)) => (a, Some(b)),
        None => (before_frag, None),
    };
    let Some(q) = query else {
        return Err(format!(
            "floating git source '{source}': missing explicit ?rev=<40-hex>"
        ));
    };
    let mut rev_param: Option<&str> = None;
    for pair in q.split('&') {
        let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
        match k {
            "branch" | "tag" => {
                return Err(format!(
                    "floating git source '{source}': '{k}={v}' is forbidden; pin immutable 40-hex rev"
                ));
            }
            "rev" => rev_param = Some(v),
            _ => {}
        }
    }
    let Some(rev) = rev_param else {
        return Err(format!(
            "floating git source '{source}': missing rev= parameter"
        ));
    };
    if !is_full_40_hex(rev) {
        return Err(format!(
            "git source '{source}': rev '{rev}' is not a full 40-hex commit SHA"
        ));
    }
    if let Some(f) = frag
        && !f.is_empty()
        && is_full_40_hex(f)
        && f != rev
    {
        return Err(format!(
            "git source '{source}': locked fragment '{f}' disagrees with rev '{rev}'"
        ));
    }
    Ok((normalize_git_url(repo_url), rev.to_string()))
}

/// Verifies the unmodified sibling rider `LICENSE` file by exact whole-file BLAKE3 (4.3).
/// Any change anywhere in the file (not just L12-62 or L18-44) is rejected as `Modified`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RiderCheckResult {
    Absent,
    Unmodified,
    Modified,
}

pub fn verify_rider_license_text(text: &str) -> RiderCheckResult {
    let normalized = text.replace("\r\n", "\n");
    let mentions_rider = normalized.contains("ADDITIONAL RIDER / RESTRICTION")
        || normalized.contains("Restricted Parties")
        || normalized.contains("OpenAI/Anthropic Rider")
        || normalized.contains("OpenAI, L.L.C.")
        || normalized.contains("Anthropic, PBC");
    if !mentions_rider {
        return RiderCheckResult::Absent;
    }

    if blake3_hex(normalized.as_bytes()) == RIDER_FULL_LICENSE_BLAKE3 {
        RiderCheckResult::Unmodified
    } else {
        RiderCheckResult::Modified
    }
}

/// Resolves a crate's §42.3 layer (checking an optional loaded budgets map first,
/// then the canonical built-in §42.3 table).
pub fn crate_layer<'a>(
    crate_name: &str,
    extra_layers: &'a BTreeMap<String, String>,
) -> Option<&'a str> {
    if let Some(l) = extra_layers.get(crate_name) {
        return Some(l.as_str());
    }
    for (name, layer) in CRATE_LAYERS {
        if *name == crate_name {
            return Some(*layer);
        }
    }
    None
}

/// Loads crate->layer mappings from `registries/budgets.toml` if available.
pub fn load_budget_layers(budgets_path: &Path) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    let Ok(src) = fs::read_to_string(budgets_path) else {
        return map;
    };
    let Ok(root) = parse_toml(&src) else {
        return map;
    };
    if let Some(arr) = root.get("crate").and_then(TomlValue::as_array) {
        for item in arr {
            if let Some(t) = item.as_table()
                && let (Some(c), Some(l)) = (
                    t.get("crate").and_then(TomlValue::as_str),
                    t.get("layer").and_then(TomlValue::as_str),
                )
            {
                map.insert(c.to_string(), l.to_string());
            }
        }
    }
    map
}

// ============================================================================
// Rule L-3 (first-party half): Rust lexer for `#![feature]` and `unsafe`
// ============================================================================

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct L3Finding {
    pub crate_name: String,
    pub file: String,
    pub line: usize,
    pub kind: String, // "feature_attr" | "unsafe_code"
    pub item_name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct RustToken {
    kind: RustTokKind,
    line: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum RustTokKind {
    Ident(String),
    Punct(char),
}

fn lex_rust_code(src: &str) -> Vec<RustToken> {
    let bytes = src.as_bytes();
    let len = bytes.len();
    let mut i = 0usize;
    let mut line = 1usize;
    let mut tokens = Vec::new();

    while i < len {
        let b = bytes[i];
        // Line comment
        if b == b'/' && i + 1 < len && bytes[i + 1] == b'/' {
            i += 2;
            while i < len && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        // Nested block comment
        if b == b'/' && i + 1 < len && bytes[i + 1] == b'*' {
            i += 2;
            let mut depth = 1usize;
            while i < len && depth > 0 {
                if bytes[i] == b'\n' {
                    line += 1;
                    i += 1;
                } else if bytes[i] == b'/' && i + 1 < len && bytes[i + 1] == b'*' {
                    depth += 1;
                    i += 2;
                } else if bytes[i] == b'*' && i + 1 < len && bytes[i + 1] == b'/' {
                    depth -= 1;
                    i += 2;
                } else {
                    i += 1;
                }
            }
            continue;
        }
        // Raw string literal: r#"..."#, br#"..."#, cr#"..."#
        if let Some(after_prefix) = match_raw_string_prefix(bytes, i) {
            let (hash_count, quote_pos) = after_prefix;
            i = quote_pos + 1;
            while i < len {
                if bytes[i] == b'\n' {
                    line += 1;
                    i += 1;
                } else if bytes[i] == b'"' {
                    let mut h = 0usize;
                    while h < hash_count && i + 1 + h < len && bytes[i + 1 + h] == b'#' {
                        h += 1;
                    }
                    if h == hash_count {
                        i += 1 + hash_count;
                        break;
                    }
                    i += 1;
                } else {
                    i += 1;
                }
            }
            continue;
        }
        // Normal / byte / c string literal
        if b == b'"'
            || ((b == b'b' || b == b'c') && i + 1 < len && bytes[i + 1] == b'"')
        {
            if b != b'"' {
                i += 1;
            }
            i += 1; // opening '"'
            while i < len {
                match bytes[i] {
                    b'\\' => {
                        i += 1;
                        if i < len {
                            if bytes[i] == b'\n' {
                                line += 1;
                            }
                            i += 1;
                        }
                    }
                    b'"' => {
                        i += 1;
                        break;
                    }
                    b'\n' => {
                        line += 1;
                        i += 1;
                    }
                    _ => i += 1,
                }
            }
            continue;
        }
        // Byte/char literal vs lifetime
        if b == b'\'' || (b == b'b' && i + 1 < len && bytes[i + 1] == b'\'') {
            let q = if b == b'b' { i + 1 } else { i };
            if let Some(end_pos) = match_char_literal(bytes, q) {
                i = end_pos;
                continue;
            }
            // Otherwise it is a lifetime (`'a`, `'static`): consume `'` and ident cleanly.
            i = q + 1;
            while i < len && is_ident_continue(bytes[i]) {
                i += 1;
            }
            continue;
        }
        // Newline / whitespace
        if b == b'\n' {
            line += 1;
            i += 1;
            continue;
        }
        if b.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        // Raw identifier `r#ident`
        if b == b'r'
            && i + 2 < len
            && bytes[i + 1] == b'#'
            && is_ident_start(bytes[i + 2])
        {
            let start = i;
            i += 2;
            while i < len && is_ident_continue(bytes[i]) {
                i += 1;
            }
            if let Ok(s) = std::str::from_utf8(&bytes[start..i]) {
                tokens.push(RustToken {
                    kind: RustTokKind::Ident(s.to_string()),
                    line,
                });
            }
            continue;
        }
        // Identifier
        if is_ident_start(b) {
            let start = i;
            i += 1;
            while i < len && is_ident_continue(bytes[i]) {
                i += 1;
            }
            if let Ok(s) = std::str::from_utf8(&bytes[start..i]) {
                tokens.push(RustToken {
                    kind: RustTokKind::Ident(s.to_string()),
                    line,
                });
            }
            continue;
        }
        // Punctuation
        tokens.push(RustToken {
            kind: RustTokKind::Punct(b as char),
            line,
        });
        i += 1;
    }

    tokens
}

fn match_raw_string_prefix(bytes: &[u8], i: usize) -> Option<(usize, usize)> {
    let len = bytes.len();
    let r_pos = if bytes[i] == b'r' {
        i
    } else if (bytes[i] == b'b' || bytes[i] == b'c') && i + 1 < len && bytes[i + 1] == b'r' {
        i + 1
    } else {
        return None;
    };
    let mut p = r_pos + 1;
    let mut hashes = 0usize;
    while p < len && bytes[p] == b'#' {
        hashes += 1;
        p += 1;
    }
    if p < len && bytes[p] == b'"' {
        Some((hashes, p))
    } else {
        None
    }
}

fn match_char_literal(bytes: &[u8], q: usize) -> Option<usize> {
    let len = bytes.len();
    if q + 2 >= len || bytes[q] != b'\'' {
        return None;
    }
    if bytes[q + 1] == b'\\' {
        // Escaped char literal: '\n', '\'', '\x7f', '\u{...}'
        let mut p = q + 2;
        while p < len && bytes[p] != b'\n' {
            if bytes[p] == b'\'' {
                return Some(p + 1);
            }
            p += 1;
        }
        None
    } else if bytes[q + 1] != b'\'' && bytes[q + 1] != b'\n' {
        // Decode one UTF-8 scalar and check for closing `'`
        let rest = std::str::from_utf8(&bytes[q + 1..]).ok()?;
        let ch = rest.chars().next()?;
        let close = q + 1 + ch.len_utf8();
        if close < len && bytes[close] == b'\'' {
            Some(close + 1)
        } else {
            None
        }
    } else {
        None
    }
}

fn is_ident_start(b: u8) -> bool {
    b.is_ascii_alphabetic() || b == b'_'
}

fn is_ident_continue(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

/// Scans Rust source code of a first-party `fpline-*` crate for `#![feature(...)]`,
/// `cfg_attr(..., feature(...))`, and `unsafe` usages. Returns findings that lack an
/// explicit `Status: Accepted` ADR exception with required structural fields (4.6).
pub fn scan_first_party_l3_source(
    crate_name: &str,
    file_label: &str,
    src: &str,
    adrs: &[String],
) -> Vec<L3Finding> {
    let tokens = lex_rust_code(src);
    let mut findings = Vec::new();
    let mut brace_depth: usize = 0;
    let mut paren_depth: usize = 0;
    let mut bracket_depth: usize = 0;
    let mut pending_fn: Option<(String, usize)> = None;
    let mut fn_stack: Vec<(String, usize)> = Vec::new();

    for idx in 0..tokens.len() {
        // Track enclosing `fn <name>` scopes and reset when the function closes (4.6).
        match &tokens[idx].kind {
            RustTokKind::Ident(id) if id == "fn" => {
                if let Some(RustToken {
                    kind: RustTokKind::Ident(fn_name),
                    ..
                }) = tokens.get(idx + 1)
                {
                    pending_fn = Some((fn_name.clone(), brace_depth));
                }
            }
            RustTokKind::Punct('(') => {
                paren_depth += 1;
            }
            RustTokKind::Punct(')') => {
                paren_depth = paren_depth.saturating_sub(1);
            }
            RustTokKind::Punct('[') => {
                bracket_depth += 1;
            }
            RustTokKind::Punct(']') => {
                bracket_depth = bracket_depth.saturating_sub(1);
            }
            RustTokKind::Punct('{') => {
                brace_depth += 1;
                if paren_depth == 0
                    && bracket_depth == 0
                    && let Some((name, decl_depth)) = pending_fn.as_ref()
                    && *decl_depth + 1 == brace_depth
                {
                    fn_stack.push((name.clone(), brace_depth));
                    pending_fn = None;
                }
            }
            RustTokKind::Punct('}') => {
                while fn_stack
                    .last()
                    .is_some_and(|(_, body_depth)| *body_depth == brace_depth)
                {
                    fn_stack.pop();
                }
                brace_depth = brace_depth.saturating_sub(1);
            }
            RustTokKind::Punct(';')
                if paren_depth == 0
                    && bracket_depth == 0
                    && pending_fn
                        .as_ref()
                        .is_some_and(|(_, decl_depth)| *decl_depth == brace_depth) =>
            {
                pending_fn = None;
            }
            _ => {}
        }

        // Detect inner `#![...]` and outer `#[...]` attributes containing `feature(...)`
        // (including multi-feature lists `#![feature(a, b)]` and `cfg_attr(..., feature(...))`).
        if matches!(tokens[idx].kind, RustTokKind::Punct('#')) {
            let bracket_open = if matches!(
                tokens.get(idx + 1).map(|t| &t.kind),
                Some(RustTokKind::Punct('!'))
            ) && matches!(
                tokens.get(idx + 2).map(|t| &t.kind),
                Some(RustTokKind::Punct('['))
            ) {
                Some(idx + 2)
            } else if matches!(
                tokens.get(idx + 1).map(|t| &t.kind),
                Some(RustTokKind::Punct('['))
            ) {
                Some(idx + 1)
            } else {
                None
            };
            if let Some(open_pos) = bracket_open
                && let Some(close_pos) = find_matching_delim(&tokens, open_pos, '[', ']')
            {
                let attr_slice = &tokens[open_pos + 1..close_pos];
                let mut extracted = Vec::new();
                extract_feature_attrs(attr_slice, &mut extracted);
                for (feature_name, feat_line) in extracted {
                    if !adr_authorizes_l3(
                        adrs,
                        crate_name,
                        "feature_attr",
                        feature_name.as_deref(),
                    ) {
                        findings.push(L3Finding {
                            crate_name: crate_name.to_string(),
                            file: file_label.to_string(),
                            line: feat_line,
                            kind: "feature_attr".to_string(),
                            item_name: feature_name,
                        });
                    }
                }
            }
        }

        // Detect `unsafe` keyword (`unsafe {`, `unsafe fn`, `unsafe trait`, `unsafe impl`,
        // `unsafe extern`, or Edition 2024 `#[unsafe(...)]`).
        // Note: `unsafe_code` (as in `#![forbid(unsafe_code)]`) is a distinct identifier.
        if matches!(&tokens[idx].kind, RustTokKind::Ident(id) if id == "unsafe") {
            let current_fn = fn_stack.last().map(|(n, _)| n.clone());
            let target_fn = if matches!(
                tokens.get(idx + 1).map(|t| &t.kind),
                Some(RustTokKind::Ident(id)) if id == "fn"
            ) {
                match tokens.get(idx + 2).map(|t| &t.kind) {
                    Some(RustTokKind::Ident(fn_name)) => Some(fn_name.clone()),
                    _ => current_fn,
                }
            } else {
                current_fn
            };
            if !adr_authorizes_l3(adrs, crate_name, "unsafe_code", target_fn.as_deref()) {
                findings.push(L3Finding {
                    crate_name: crate_name.to_string(),
                    file: file_label.to_string(),
                    line: tokens[idx].line,
                    kind: "unsafe_code".to_string(),
                    item_name: target_fn,
                });
            }
        }
    }

    findings
}

fn find_matching_delim(
    tokens: &[RustToken],
    open_pos: usize,
    open_ch: char,
    close_ch: char,
) -> Option<usize> {
    if !matches!(tokens.get(open_pos).map(|t| &t.kind), Some(RustTokKind::Punct(c)) if *c == open_ch) {
        return None;
    }
    let mut depth = 0usize;
    for (i, tok) in tokens.iter().enumerate().skip(open_pos) {
        match tok.kind {
            RustTokKind::Punct(c) if c == open_ch => depth += 1,
            RustTokKind::Punct(c) if c == close_ch => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
    }
    None
}

fn split_top_level_commas(tokens: &[RustToken]) -> Vec<&[RustToken]> {
    let mut parts = Vec::new();
    let mut depth = 0usize;
    let mut start = 0usize;
    for (i, tok) in tokens.iter().enumerate() {
        match tok.kind {
            RustTokKind::Punct('(' | '[' | '{') => depth += 1,
            RustTokKind::Punct(')' | ']' | '}') => depth = depth.saturating_sub(1),
            RustTokKind::Punct(',') if depth == 0 => {
                parts.push(&tokens[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    if start < tokens.len() {
        parts.push(&tokens[start..]);
    }
    parts
}

/// Extracts every feature identifier from `feature(a, b, ...)` and recursively from
/// `cfg_attr(predicate, attr1, attr2, ...)` meta items. Ignores Cargo `feature = "..."` predicates.
fn extract_feature_attrs(
    attr_tokens: &[RustToken],
    out: &mut Vec<(Option<String>, usize)>,
) {
    for item in split_top_level_commas(attr_tokens) {
        if item.is_empty() {
            continue;
        }
        // Strip leading path prefixes like `core::prelude::...` or `::` if any.
        let mut head = 0usize;
        while head + 2 < item.len()
            && matches!(item[head + 1].kind, RustTokKind::Punct(':'))
            && matches!(item[head + 2].kind, RustTokKind::Punct(':'))
        {
            head += 3;
        }
        let sub = &item[head..];
        let Some(RustToken {
            kind: RustTokKind::Ident(ident),
            line: ident_line,
        }) = sub.first()
        else {
            continue;
        };
        if !matches!(sub.get(1).map(|t| &t.kind), Some(RustTokKind::Punct('('))) {
            continue;
        }
        let Some(close_rel) = find_matching_delim(sub, 1, '(', ')') else {
            continue;
        };
        let inner = &sub[2..close_rel];
        if ident == "feature" {
            let mut found_any = false;
            for arg in split_top_level_commas(inner) {
                if arg.is_empty() {
                    continue;
                }
                if let Some(RustToken {
                    kind: RustTokKind::Ident(f),
                    line: fl,
                }) = arg.first()
                {
                    out.push((Some(f.clone()), *fl));
                    found_any = true;
                } else {
                    out.push((None, *ident_line));
                    found_any = true;
                }
            }
            if !found_any {
                out.push((None, *ident_line));
            }
        } else if ident == "cfg_attr" {
            let args = split_top_level_commas(inner);
            // args[0] is the cfg predicate (e.g., `feature = "foo"`, `all()`, `unix`).
            // args[1..] are the conditionally applied attributes.
            for attr_arg in args.iter().skip(1) {
                extract_feature_attrs(attr_arg, out);
            }
        }
    }
}

/// Parses structured ADR fields (`Status`, `Crate`, `Function`, `Feature`, `Item`, `Proof Test`)
/// and returns `true` ONLY if the ADR has `Status: Accepted` and explicitly names the exact
/// crate, exact target function/feature matching `finding_kind`, and a concrete proof test (4.6).
fn adr_authorizes_l3(
    adrs: &[String],
    crate_name: &str,
    finding_kind: &str,
    item_name: Option<&str>,
) -> bool {
    let Some(item) = item_name else {
        return false;
    };
    for doc in adrs {
        if adr_doc_authorizes_l3(doc, crate_name, finding_kind, item) {
            return true;
        }
    }
    false
}

fn adr_doc_authorizes_l3(doc: &str, crate_name: &str, finding_kind: &str, item: &str) -> bool {
    let mut status_accepted = false;
    let mut crates: BTreeSet<String> = BTreeSet::new();
    let mut functions: BTreeSet<String> = BTreeSet::new();
    let mut features: BTreeSet<String> = BTreeSet::new();
    let mut items: BTreeSet<String> = BTreeSet::new();
    let mut has_concrete_proof_test = false;

    for raw_line in doc.lines() {
        let trimmed = raw_line.trim();
        let without_bullet = trimmed
            .strip_prefix("- ")
            .or_else(|| trimmed.strip_prefix("* "))
            .unwrap_or(trimmed)
            .trim();
        // Support `Key: Value`, `**Key:** Value`, and `**Key**: Value`.
        let cleaned = without_bullet.replace("**", "");
        let Some((raw_key, raw_val)) = cleaned.split_once(':') else {
            continue;
        };
        let key = raw_key.trim().to_ascii_lowercase().replace('-', "_");
        let val = raw_val.trim();
        if val.is_empty() {
            continue;
        }
        match key.as_str() {
            "status" => {
                let first_word = val
                    .split(|c: char| !c.is_ascii_alphanumeric())
                    .find(|w| !w.is_empty())
                    .unwrap_or("")
                    .to_ascii_lowercase();
                status_accepted = first_word == "accepted";
            }
            "crate" | "crates" => {
                for tok in extract_adr_field_tokens(val) {
                    crates.insert(tok);
                }
            }
            "function" | "functions" => {
                for tok in extract_adr_field_tokens(val) {
                    functions.insert(tok);
                }
            }
            "feature" | "features" => {
                for tok in extract_adr_field_tokens(val) {
                    features.insert(tok);
                }
            }
            "item" => {
                for tok in extract_adr_field_tokens(val) {
                    items.insert(tok);
                }
            }
            "proof_test" | "proof test" | "proof_tests" | "proof tests" => {
                let concrete = extract_adr_field_tokens(val).into_iter().any(|t| {
                    let tl = t.to_ascii_lowercase();
                    !tl.is_empty() && !matches!(tl.as_str(), "tbd" | "todo" | "none" | "n/a" | "-")
                });
                if concrete {
                    has_concrete_proof_test = true;
                }
            }
            _ => {}
        }
    }

    if !status_accepted || !has_concrete_proof_test || !crates.contains(crate_name) {
        return false;
    }
    match finding_kind {
        "unsafe_code" => functions.contains(item) || items.contains(item),
        "feature_attr" => features.contains(item) || items.contains(item),
        _ => false,
    }
}

fn extract_adr_field_tokens(val: &str) -> Vec<String> {
    val.split(|c: char| c == ',' || c == ';' || c.is_whitespace())
        .map(|s| s.trim_matches(|c: char| c == '`' || c == '\'' || c == '"'))
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned)
        .collect()
}

pub fn load_adrs(adr_dir: &Path) -> Vec<String> {
    let mut out = Vec::new();
    let Ok(entries) = fs::read_dir(adr_dir) else {
        return out;
    };
    let mut paths: Vec<PathBuf> = entries
        .filter_map(|e| e.ok().map(|x| x.path()))
        .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("md"))
        .collect();
    paths.sort();
    for p in paths {
        if let Ok(text) = fs::read_to_string(&p) {
            out.push(text);
        }
    }
    out
}

pub fn scan_first_party_l3_dir(
    source_root: &Path,
    adr_dir: Option<&Path>,
    profile_id: Option<&str>,
    diagnostics: &mut Vec<CheckDiagnostic>,
) {
    let adrs = adr_dir.map(load_adrs).unwrap_or_default();
    let mut rs_files = Vec::new();
    let scan_error = |detail| CheckDiagnostic {
        code: "l3_source_scan_error".into(),
        refusal_code: None,
        profile: profile_id.map(ToOwned::to_owned),
        process: None,
        package: None,
        detail,
    };
    if let Err(error) = crate::rust_scan::collect_rs_files_sorted(source_root, &mut rs_files) {
        diagnostics.push(scan_error(error));
        return;
    }
    rs_files.sort();
    for file in rs_files {
        let Some(crate_name) = infer_fpline_crate_name(&file) else {
            continue;
        };
        let source = crate::rust_scan::resolve_contained_path(source_root, &file)
            .and_then(|path| fs::read_to_string(path).map_err(|e| e.to_string()));
        let src = match source {
            Ok(src) => src,
            Err(error) => {
                diagnostics.push(scan_error(format!("failed to read {}: {error}", file.display())));
                continue;
            }
        };
        let label = file.to_string_lossy().to_string();
        for finding in scan_first_party_l3_source(&crate_name, &label, &src, &adrs) {
            let code = if finding.kind == "feature_attr" {
                "first_party_feature"
            } else {
                "first_party_unsafe"
            };
            diagnostics.push(CheckDiagnostic {
                code: code.to_string(),
                refusal_code: None,
                profile: profile_id.map(ToOwned::to_owned),
                process: None,
                package: Some(finding.crate_name.clone()),
                detail: format!(
                    "L-3 violation ({}) in {} ({}:{}, item={:?}) with no ADR naming function and proof test",
                    finding.kind, finding.crate_name, finding.file, finding.line, finding.item_name
                ),
            });
        }
    }
}

fn infer_fpline_crate_name(path: &Path) -> Option<String> {
    for comp in path.components() {
        if let std::path::Component::Normal(os) = comp
            && let Some(s) = os.to_str()
            && s.starts_with("fpline-")
        {
            return Some(s.to_string());
        }
    }
    None
}

// ============================================================================
// Full Profile & Dependency Closure Evaluation
// ============================================================================

#[derive(Debug, Clone)]
pub struct EvalOptions<'a> {
    pub profile: Option<&'a BuildProfile>,
    pub profiles_manifest: Option<&'a BuildProfilesManifest>,
    pub require_m0_pair: bool,
    pub workspace_union_flag: bool,
    pub satellite_mode: bool,
    pub lock_checksums: &'a BTreeMap<(String, String, String), String>,
    pub lock_digest: Option<String>,
    pub receipt: Option<&'a ProfileReceipt>,
    pub deny_policy: &'a DenyPolicy,
    pub extra_layers: &'a BTreeMap<String, String>,
    pub allow_missing_runtime: bool,
}

pub fn evaluate_profile_deps(meta: &CargoMetadata, opts: &EvalOptions<'_>) -> CheckReport {
    let mut diagnostics = Vec::new();
    let mut refusal_codes = BTreeSet::new();

    let profile_id = opts
        .profile
        .map(|p| p.id.clone())
        .unwrap_or_else(|| "workspace".to_string());

    if let Err(detail) = meta.validate_resolved_graph() {
        let diagnostic = CheckDiagnostic {
            code: "incomplete_resolved_graph".into(),
            refusal_code: None,
            profile: Some(profile_id.clone()),
            process: None,
            package: None,
            detail,
        };
        return CheckReport {
            profile_id,
            manifest_digest: opts.profiles_manifest.map(|m| m.canonical_digest.clone()),
            profile_row_digest: opts.profile.map(BuildProfile::row_digest),
            resolved_graph_digest: String::new(),
            lock_digest: opts.lock_digest.clone(),
            diagnostics: vec![diagnostic],
            refusal_codes,
            normalized_inventory: Vec::new(),
        };
    }

    // 1. Validate M0 manifest pair requirement & non-empty declared manifest.
    if let Some(pm) = opts.profiles_manifest {
        if pm.profiles.is_empty() {
            diagnostics.push(CheckDiagnostic {
                code: "empty_profile_manifest".to_string(),
                refusal_code: None,
                profile: Some(profile_id.clone()),
                process: None,
                package: None,
                detail: "build_profiles.toml has zero declared [[profile]] rows (schema-only scaffold cannot supply profile evidence)".to_string(),
            });
        }
        if opts.require_m0_pair {
            for req_id in ["m0", "m0-kill-fsql"] {
                if !pm.profiles.contains_key(req_id) {
                    diagnostics.push(CheckDiagnostic {
                        code: "missing_required_profile".to_string(),
                        refusal_code: None,
                        profile: Some(req_id.to_string()),
                        process: None,
                        package: None,
                        detail: format!(
                            "required M0 profile row '{req_id}' missing from build_profiles.toml"
                        ),
                    });
                }
            }
        }
    }

    // 2. Workspace-union rejection (A-04, BDF-008).
    if opts.workspace_union_flag {
        diagnostics.push(CheckDiagnostic {
            code: "workspace_union_invocation".to_string(),
            refusal_code: None,
            profile: Some(profile_id.clone()),
            process: None,
            package: None,
            detail: format!(
                "profile '{profile_id}': expected invocation_mode='isolated', observed 'workspace-union' (A-04 forbids workspace-union evidence)"
            ),
        });
    }

    // 3. Determine process roots and traverse each process in isolation.
    let is_satellite = opts.satellite_mode || opts.profile.map(BuildProfile::is_satellite).unwrap_or(false);
    let is_lab_profile = opts.profile.map(BuildProfile::is_lab_only).unwrap_or(false);
    let check_dev_edges = opts
        .profile
        .map(|p| p.allows_edge_class("dev"))
        .unwrap_or(false);

    // Map process_name -> (root_pkg_id, uses_runtime)
    let mut process_roots: Vec<(String, String, bool)> = Vec::new();
    if let Some(prof) = opts.profile {
        for (bin, spec) in &prof.process {
            if let Ok(pid) = meta.profile_package_id(&spec.package) {
                process_roots.push((bin.clone(), pid.to_owned(), spec.uses_runtime));
            } else {
                diagnostics.push(CheckDiagnostic {
                    code: "missing_profile_binary_package".to_string(),
                    refusal_code: None,
                    profile: Some(prof.id.clone()),
                    process: Some(bin.clone()),
                    package: Some(spec.package.clone()),
                    detail: format!(
                        "profile '{}': binary '{bin}' has no unambiguous resolved workspace package '{}'",
                        prof.id, spec.package,
                    ),
                });
            }
        }
    } else if let Some(root_id) = &meta.resolve_root {
        let name = meta
            .packages
            .get(root_id)
            .map(|p| p.name.clone())
            .unwrap_or_else(|| "root".to_string());
        process_roots.push((name, root_id.clone(), false));
    } else {
        for wid in &meta.workspace_members {
            let name = meta
                .packages
                .get(wid)
                .map(|p| p.name.clone())
                .unwrap_or_else(|| wid.clone());
            process_roots.push((name, wid.clone(), false));
        }
    }
    process_roots.sort();

    // Normalized package inventory aggregated across the evaluated profile's processes.
    let mut inventory_map: BTreeMap<PackageIdentity, NormalizedPackageEntry> = BTreeMap::new();

    // Track per-process checks.
    for (proc_name, root_pkg_id, uses_runtime) in &process_roots {
        let traversal = traverse_process_closure(meta, root_pkg_id, check_dev_edges, is_lab_profile, is_satellite);

        // Collect normalized identities for this process's checked closure.
        // Reuses `check_ci::is_covered_package_name` so INT-AS-001 covers both top-level
        // and subcrate names (`asupersync*`, `fsqlite*`) without a third matcher (4.5).
        let mut asupersync_by_crate: BTreeMap<String, BTreeSet<PackageIdentity>> = BTreeMap::new();
        let mut asupersync_sources: BTreeSet<String> = BTreeSet::new();
        let mut fsqlite_by_crate: BTreeMap<String, BTreeSet<PackageIdentity>> = BTreeMap::new();
        let mut fsqlite_sources: BTreeSet<(String, String)> = BTreeSet::new();
        let mut fnx_ids: BTreeSet<PackageIdentity> = BTreeSet::new();

        for (pkg_id, info) in &traversal.checked_packages {
            let Some(pkg) = meta.packages.get(pkg_id) else {
                continue;
            };
            let identity = build_package_identity(pkg, &meta.workspace_members, opts.lock_checksums);
            let node_features = meta
                .resolve_nodes
                .get(pkg_id)
                .map(|n| n.features.clone())
                .unwrap_or_default();

            // Record into normalized inventory.
            let (is_native, native_reasons) = classify_third_party_native(pkg, &meta.workspace_members);
            let entry = inventory_map
                .entry(identity.clone())
                .or_insert_with(|| NormalizedPackageEntry {
                    identity: identity.clone(),
                    edge_classes: BTreeSet::new(),
                    features: node_features.clone(),
                    covered_rider: false,
                    third_party_native: is_native,
                    native_reasons: native_reasons.clone(),
                });
            for ec in &info.edge_classes {
                entry.edge_classes.insert(ec.clone());
            }
            for f in &node_features {
                if !entry.features.contains(f) {
                    entry.features.push(f.clone());
                }
            }
            entry.features.sort();
            entry.features.dedup();

            // (1) Source policy check (crates.io + immutable 40-hex git rev only; no local sibling path;
            // allow-git enforced even under --satellite per 4.4).
            check_package_source(
                pkg,
                &meta.workspace_members,
                &meta.workspace_root,
                opts.deny_policy,
                &profile_id,
                proc_name,
                &mut diagnostics,
            );

            // (2) Licence and rider check.
            let is_rider = check_package_license(
                pkg,
                opts.deny_policy,
                &profile_id,
                proc_name,
                &mut diagnostics,
            );
            if is_rider {
                entry.covered_rider = true;
            }

            // (3) Unconditional L-4 & INT-AS-001 (c) ban check (normal & build edges, plus dev if profile checks dev).
            let lower_name = pkg.name.to_ascii_lowercase();
            let wrappers = l4_foundation_wrappers(&lower_name);
            let in_closure = |id: &str| traversal.checked_packages.contains_key(id);
            if (L4_UNCONDITIONAL_BANS.contains(&lower_name.as_str())
                || opts.deny_policy.denied_crates.contains(&lower_name)
                || wrappers.is_some())
                && !l4_foundation_wrapped(meta, &in_closure, pkg_id, check_dev_edges)
            {
                let code = if lower_name == "smol" {
                    "smol_banned"
                } else {
                    "l4_banned_crate"
                };
                let admitted = wrappers
                    .map(|w| format!("; admitted only where every dependent is one of {w:?} (BD-950)"))
                    .unwrap_or_default();
                diagnostics.push(CheckDiagnostic {
                    code: code.to_string(),
                    refusal_code: None,
                    profile: Some(profile_id.clone()),
                    process: Some(proc_name.clone()),
                    package: Some(pkg.name.clone()),
                    detail: format!(
                        "banned crate '{}' ({}) reached in process '{}' via path {} (edges: {:?}){admitted}",
                        pkg.name,
                        pkg.version,
                        proc_name,
                        info.first_path,
                        info.edge_classes
                    ),
                });
            }

            // (4) Direct-only bans (`chrono`, `time`) on production `fpline-*` crates.
            if pkg.name.starts_with("fpline-") {
                for dep in &pkg.dependencies {
                    let dep_is_dev = dep.kind.as_deref() == Some("dev");
                    if dep_is_dev && !check_dev_edges {
                        continue;
                    }
                    let d_lower = dep.name.to_ascii_lowercase();
                    if L4_DIRECT_ONLY_BANS.contains(&d_lower.as_str()) {
                        // Confirm this direct dep is actually active in the resolved graph (or non-optional).
                        let active_in_resolve = !dep.optional
                            || meta.resolve_nodes.get(pkg_id).is_some_and(|node| {
                                node.deps.iter().any(|e| {
                                    meta.packages
                                        .get(&e.pkg_id)
                                        .is_some_and(|p| p.name.eq_ignore_ascii_case(&dep.name))
                                })
                            });
                        if active_in_resolve {
                            diagnostics.push(CheckDiagnostic {
                                code: "chrono_or_time_direct".to_string(),
                                refusal_code: None,
                                profile: Some(profile_id.clone()),
                                process: Some(proc_name.clone()),
                                package: Some(pkg.name.clone()),
                                detail: format!(
                                    "L-4 direct-dependency ban: '{}' directly depends on '{}' (kind={:?})",
                                    pkg.name, dep.name, dep.kind
                                ),
                            });
                        }
                    }
                }
            }

            // (5) Layer-aware `rayon` ban: barred in K and E; allowed in T lab profile.
            if lower_name == "rayon" {
                let mut barred_ancestors = Vec::new();
                for anc_id in &info.ancestors {
                    if let Some(anc_pkg) = meta.packages.get(anc_id)
                        && let Some(layer) = crate_layer(&anc_pkg.name, opts.extra_layers)
                        && (layer == "K" || layer == "E")
                    {
                        barred_ancestors.push(format!("{} ({layer})", anc_pkg.name));
                    }
                }
                if !barred_ancestors.is_empty() {
                    barred_ancestors.sort();
                    barred_ancestors.dedup();
                    diagnostics.push(CheckDiagnostic {
                        code: "rayon_in_k_or_e".to_string(),
                        refusal_code: None,
                        profile: Some(profile_id.clone()),
                        process: Some(proc_name.clone()),
                        package: Some("rayon".to_string()),
                        detail: format!(
                            "L-4 layer ban: 'rayon' reached by K/E crate(s) [{}] in process '{}'",
                            barred_ancestors.join(", "),
                            proc_name
                        ),
                    });
                } else if !is_lab_profile {
                    // Check root layer too.
                    let root_layer = meta
                        .packages
                        .get(root_pkg_id)
                        .and_then(|p| crate_layer(&p.name, opts.extra_layers));
                    if root_layer != Some("T") {
                        diagnostics.push(CheckDiagnostic {
                            code: "rayon_outside_lab_profile".to_string(),
                            refusal_code: None,
                            profile: Some(profile_id.clone()),
                            process: Some(proc_name.clone()),
                            package: Some("rayon".to_string()),
                            detail: format!(
                                "L-4: 'rayon' in non-lab profile '{}' (root layer {:?})",
                                profile_id, root_layer
                            ),
                        });
                    }
                }
            }

            // (6) Satellite leakage into main process graph.
            if !is_satellite && SATELLITE_CRATES.contains(&pkg.name.as_str()) {
                diagnostics.push(CheckDiagnostic {
                    code: "satellite_in_main_graph".to_string(),
                    refusal_code: None,
                    profile: Some(profile_id.clone()),
                    process: Some(proc_name.clone()),
                    package: Some(pkg.name.clone()),
                    detail: format!(
                        "satellite crate '{}' must remain in its own process workspace, not linked into '{}'",
                        pkg.name, proc_name
                    ),
                });
            }

            // (7) Off-profile / accidental optional feature activations (A-08, §40.3).
            if (pkg.name == "ftui-runtime" || pkg.name == "ftui")
                && node_features.iter().any(|f| f == "asupersync-executor")
            {
                let explicitly_admitted = opts.profile.is_some_and(|prof| {
                    prof.features
                        .get(&pkg.name)
                        .is_some_and(|fs| fs.iter().any(|f| f == "asupersync-executor"))
                });
                if !explicitly_admitted {
                    diagnostics.push(CheckDiagnostic {
                        code: "unadmitted_feature_activation".to_string(),
                        refusal_code: None,
                        profile: Some(profile_id.clone()),
                        process: Some(proc_name.clone()),
                        package: Some(pkg.name.clone()),
                        detail: format!(
                            "A-08 / §40.3: off-profile optional feature '{}/asupersync-executor' activated in process '{}'",
                            pkg.name, proc_name
                        ),
                    });
                }
            }

            // Check declared workspace package feature admission against BuildProfile.
            if let Some(prof) = opts.profile
                && let Some(declared_feats) = prof.features.get(&pkg.name)
            {
                let allowed_closure = expand_declared_features(pkg, declared_feats);
                for active_f in &node_features {
                    if !allowed_closure.contains(active_f) {
                        diagnostics.push(CheckDiagnostic {
                            code: "unadmitted_feature_activation".to_string(),
                            refusal_code: None,
                            profile: Some(prof.id.clone()),
                            process: Some(proc_name.clone()),
                            package: Some(pkg.name.clone()),
                            detail: format!(
                                "profile '{}': package '{}' activated unadmitted feature '{}' (declared: {:?})",
                                prof.id, pkg.name, active_f, declared_feats
                            ),
                        });
                    }
                }
            }

            // Track INT-AS-001 (a) and (b) foundation identities (including `asupersync-*` / `fsqlite-*`
            // subcrates via `check_ci::is_covered_package_name`, 4.5).
            if crate::check_ci::is_covered_package_name(&pkg.name) {
                if lower_name.starts_with("asupersync") {
                    asupersync_by_crate
                        .entry(lower_name.clone())
                        .or_default()
                        .insert(identity.clone());
                    asupersync_sources.insert(identity.source.clone());
                } else if lower_name.starts_with("fsqlite") {
                    fsqlite_by_crate
                        .entry(lower_name.clone())
                        .or_default()
                        .insert(identity.clone());
                    fsqlite_sources.insert((identity.source.clone(), identity.pin.clone()));
                }
            } else if pkg.name == "fnx" || pkg.name == "fnx-runtime" {
                fnx_ids.insert(identity.clone());
            }
        }

        // INT-AS-001 (a): One-package-id sentinel for `asupersync` and `asupersync-*` -> FPLINE-REF-501 (exit 8).
        let asupersync_dup_crate = asupersync_by_crate.values().any(|ids| ids.len() > 1);
        let asupersync_mixed_sources = asupersync_sources.len() > 1;
        if asupersync_dup_crate || asupersync_mixed_sources {
            let rendered: Vec<String> = asupersync_by_crate
                .values()
                .flat_map(|ids| ids.iter().map(PackageIdentity::display))
                .collect();
            refusal_codes.insert(REFUSAL_SECOND_ASUPERSYNC_ID.to_string());
            diagnostics.push(CheckDiagnostic {
                code: "second_asupersync_id".to_string(),
                refusal_code: Some(REFUSAL_SECOND_ASUPERSYNC_ID.to_string()),
                profile: Some(profile_id.clone()),
                process: Some(proc_name.clone()),
                package: Some("asupersync".to_string()),
                detail: format!(
                    "{REFUSAL_SECOND_ASUPERSYNC_ID} ({REFUSAL_SECOND_ASUPERSYNC_TITLE}, exit {EXIT_REFUSAL_501}): process '{proc_name}' resolved multiple asupersync/subcrate identities or origins: [{}]",
                    rendered.join("; ")
                ),
            });
        } else if *uses_runtime
            && !asupersync_by_crate.contains_key("asupersync")
            && !opts.allow_missing_runtime
        {
            diagnostics.push(CheckDiagnostic {
                code: "missing_asupersync_runtime".to_string(),
                refusal_code: None,
                profile: Some(profile_id.clone()),
                process: Some(proc_name.clone()),
                package: Some("asupersync".to_string()),
                detail: format!(
                    "INT-AS-001 (a): process '{proc_name}' declares uses_runtime=true but resolved 0 asupersync identities"
                ),
            });
        }

        // INT-AS-001 (b): fsqlite / fsqlite-* & fnx uniqueness and lawful presence/absence.
        let fsqlite_dup_crate = fsqlite_by_crate.values().any(|ids| ids.len() > 1);
        let fsqlite_mixed_sources = fsqlite_sources.len() > 1;
        if fsqlite_dup_crate || fsqlite_mixed_sources {
            let rendered: Vec<String> = fsqlite_by_crate
                .values()
                .flat_map(|ids| ids.iter().map(PackageIdentity::display))
                .collect();
            diagnostics.push(CheckDiagnostic {
                code: "duplicate_fsqlite_id".to_string(),
                refusal_code: None,
                profile: Some(profile_id.clone()),
                process: Some(proc_name.clone()),
                package: Some("fsqlite".to_string()),
                detail: format!(
                    "INT-AS-001 (b): process '{proc_name}' resolved multiple fsqlite/subcrate identities or origins: [{}]",
                    rendered.join("; ")
                ),
            });
        }
        if fnx_ids.len() > 1 {
            let rendered: Vec<String> = fnx_ids.iter().map(PackageIdentity::display).collect();
            diagnostics.push(CheckDiagnostic {
                code: "duplicate_fnx_id".to_string(),
                refusal_code: None,
                profile: Some(profile_id.clone()),
                process: Some(proc_name.clone()),
                package: Some("fnx".to_string()),
                detail: format!(
                    "INT-AS-001 (b): process '{proc_name}' resolved {} distinct fnx identities: [{}]",
                    fnx_ids.len(),
                    rendered.join("; ")
                ),
            });
        }

        if let Some(prof) = opts.profile {
            let kill_fsql = prof.has_fallback("KILL-FSQL");
            let fsql_feature_declared = prof
                .features
                .values()
                .any(|fs| fs.iter().any(|f| f == "fsqlite" || f == "projection-fsqlite"));
            let has_any_fsqlite = !fsqlite_by_crate.is_empty();

            if kill_fsql && has_any_fsqlite {
                let names: Vec<&str> = fsqlite_by_crate.keys().map(String::as_str).collect();
                diagnostics.push(CheckDiagnostic {
                    code: "unlawful_fsqlite_on_kill_fsql".to_string(),
                    refusal_code: None,
                    profile: Some(prof.id.clone()),
                    process: Some(proc_name.clone()),
                    package: Some(names[0].to_string()),
                    detail: format!(
                        "INT-AS-001 (b): profile '{}' has KILL-FSQL active, so fsqlite/subcrates ({}) must be absent",
                        prof.id,
                        names.join(", ")
                    ),
                });
            } else if !fsql_feature_declared && has_any_fsqlite && !is_satellite {
                let names: Vec<&str> = fsqlite_by_crate.keys().map(String::as_str).collect();
                diagnostics.push(CheckDiagnostic {
                    code: "unadmitted_fsqlite_activation".to_string(),
                    refusal_code: None,
                    profile: Some(prof.id.clone()),
                    process: Some(proc_name.clone()),
                    package: Some(names[0].to_string()),
                    detail: format!(
                        "INT-AS-001 (b): fsqlite/subcrate(s) ({}) present in process '{proc_name}' without a shipped feature declaring fsqlite in profile '{}'",
                        names.join(", "),
                        prof.id
                    ),
                });
            }

            let pre_fnx = matches!(prof.milestone.as_str(), "M0" | "M1" | "M2");
            if pre_fnx && !fnx_ids.is_empty() {
                diagnostics.push(CheckDiagnostic {
                    code: "pre_fnx_activation".to_string(),
                    refusal_code: None,
                    profile: Some(prof.id.clone()),
                    process: Some(proc_name.clone()),
                    package: Some("fnx".to_string()),
                    detail: format!(
                        "INT-AS-001 (b): fnx linked in {} profile '{}' before M3 admission",
                        prof.milestone, prof.id
                    ),
                });
            }
        }
    }

    // Build order-independent normalized inventory & resolved graph digest.
    let normalized_inventory: Vec<NormalizedPackageEntry> = inventory_map.into_values().collect();
    let mut resolved_graph_digest = String::new();
    if opts.profile.is_none_or(|p| process_roots.len() == p.process.len()) {
        resolved_graph_digest = compute_inventory_digest(&normalized_inventory);
    }

    let manifest_digest = opts.profiles_manifest.map(|m| m.canonical_digest.clone());
    let profile_row_digest = opts.profile.map(BuildProfile::row_digest);

    // 4. Verify ProfileReceipt binding (BDF-008: manifest, row, resolved graph, lock, isolated mode).
    if let Some(receipt) = opts.receipt
        && !resolved_graph_digest.is_empty()
    {
        verify_profile_receipt(
            receipt,
            &profile_id,
            opts.profile,
            manifest_digest.as_deref(),
            profile_row_digest.as_deref(),
            &resolved_graph_digest,
            opts.lock_digest.as_deref(),
            &mut diagnostics,
        );
    }

    CheckReport {
        profile_id,
        manifest_digest,
        profile_row_digest,
        resolved_graph_digest,
        lock_digest: opts.lock_digest.clone(),
        diagnostics,
        refusal_codes,
        normalized_inventory,
    }
}

struct ClosureTraversal {
    checked_packages: BTreeMap<String, PackageReachInfo>,
}

struct PackageReachInfo {
    edge_classes: BTreeSet<String>,
    first_path: String,
    ancestors: BTreeSet<String>,
}

fn traverse_process_closure(
    meta: &CargoMetadata,
    root_id: &str,
    include_dev: bool,
    is_lab_profile: bool,
    is_satellite: bool,
) -> ClosureTraversal {
    let mut checked: BTreeMap<String, PackageReachInfo> = BTreeMap::new();
    let mut queue: VecDeque<(String, String, BTreeSet<String>)> = VecDeque::new();

    let root_name = meta
        .packages
        .get(root_id)
        .map(|p| p.name.clone())
        .unwrap_or_else(|| root_id.to_string());

    let mut root_edges = BTreeSet::new();
    if is_satellite {
        root_edges.insert("separate-process".to_string());
    } else if is_lab_profile {
        root_edges.insert("lab-only".to_string());
    } else {
        root_edges.insert("normal".to_string());
    }
    checked.insert(
        root_id.to_string(),
        PackageReachInfo {
            edge_classes: root_edges,
            first_path: root_name.clone(),
            ancestors: BTreeSet::new(),
        },
    );
    let mut initial_anc = BTreeSet::new();
    initial_anc.insert(root_id.to_string());
    queue.push_back((root_id.to_string(), root_name, initial_anc));

    while let Some((cur_id, cur_path, cur_anc)) = queue.pop_front() {
        let Some(node) = meta.resolve_nodes.get(&cur_id) else {
            continue;
        };
        // Sort edges deterministically so traversal path diagnostics are order-independent!
        let mut sorted_deps = node.deps.clone();
        sorted_deps.sort_by(|a, b| a.pkg_id.cmp(&b.pkg_id));

        for edge in sorted_deps {
            let mut active_classes = BTreeSet::new();
            for k in &edge.kinds {
                match k.as_deref() {
                    None => {
                        active_classes.insert("normal".to_string());
                    }
                    Some("build") => {
                        active_classes.insert("build".to_string());
                    }
                    Some("dev") => {
                        if include_dev {
                            active_classes.insert("dev".to_string());
                        }
                    }
                    Some(other) => {
                        active_classes.insert(other.to_string());
                    }
                }
            }
            if active_classes.is_empty() {
                continue;
            }
            let target_name = meta
                .packages
                .get(&edge.pkg_id)
                .map(|p| p.name.clone())
                .unwrap_or_else(|| {
                    if !edge.name.is_empty() {
                        edge.name.clone()
                    } else {
                        edge.pkg_id.clone()
                    }
                });
            let edge_label = if active_classes.contains("build") && !active_classes.contains("normal")
            {
                "build"
            } else if active_classes.contains("dev") && !active_classes.contains("normal") {
                "dev"
            } else {
                "normal"
            };
            let next_path = format!("{cur_path} --({edge_label})--> {target_name}");

            let mut next_anc = cur_anc.clone();
            next_anc.insert(node.id.clone());

            let needs_requeue = match checked.get_mut(&edge.pkg_id) {
                Some(existing) => {
                    let prev_ec_len = existing.edge_classes.len();
                    let prev_anc_len = existing.ancestors.len();
                    for c in &active_classes {
                        existing.edge_classes.insert(c.clone());
                    }
                    for a in &next_anc {
                        existing.ancestors.insert(a.clone());
                    }
                    existing.edge_classes.len() > prev_ec_len
                        || existing.ancestors.len() > prev_anc_len
                }
                None => {
                    checked.insert(
                        edge.pkg_id.clone(),
                        PackageReachInfo {
                            edge_classes: active_classes,
                            first_path: next_path.clone(),
                            ancestors: next_anc.clone(),
                        },
                    );
                    true
                }
            };

            if needs_requeue {
                let mut child_anc = next_anc;
                child_anc.insert(edge.pkg_id.clone());
                queue.push_back((edge.pkg_id.clone(), next_path, child_anc));
            }
        }
    }

    ClosureTraversal {
        checked_packages: checked,
    }
}

fn build_package_identity(
    pkg: &MetaPackage,
    workspace_members: &BTreeSet<String>,
    lock_checksums: &BTreeMap<(String, String, String), String>,
) -> PackageIdentity {
    match &pkg.source {
        None => PackageIdentity {
            name: pkg.name.clone(),
            version: pkg.version.clone(),
            source: if workspace_members.contains(&pkg.id) {
                "workspace".to_string()
            } else {
                format!("path:{}", pkg.manifest_path)
            },
            pin: if workspace_members.contains(&pkg.id) {
                "workspace".to_string()
            } else {
                "local-path".to_string()
            },
        },
        Some(src) if src.starts_with("registry+") => {
            let checksum = pkg
                .checksum
                .clone()
                .or_else(|| {
                    lock_checksums
                        .get(&(pkg.name.clone(), pkg.version.clone(), src.clone()))
                        .cloned()
                })
                .unwrap_or_default();
            PackageIdentity {
                name: pkg.name.clone(),
                version: pkg.version.clone(),
                source: src.clone(),
                pin: checksum,
            }
        }
        Some(src) if src.starts_with("git+") => {
            let pin = parse_git_source_rev(src)
                .map(|(_, rev)| rev)
                .unwrap_or_else(|_| {
                    src.split('#')
                        .nth(1)
                        .unwrap_or("unpinned")
                        .to_string()
                });
            PackageIdentity {
                name: pkg.name.clone(),
                version: pkg.version.clone(),
                source: src.clone(),
                pin,
            }
        }
        Some(src) => PackageIdentity {
            name: pkg.name.clone(),
            version: pkg.version.clone(),
            source: src.clone(),
            pin: String::new(),
        },
    }
}

fn classify_third_party_native(
    pkg: &MetaPackage,
    workspace_members: &BTreeSet<String>,
) -> (bool, Vec<String>) {
    if workspace_members.contains(&pkg.id) || pkg.name.starts_with("fpline-") || pkg.name == "xtask" {
        return (false, Vec::new());
    }
    let mut reasons = Vec::new();
    if let Some(links) = &pkg.links {
        reasons.push(format!("links={links}"));
    }
    if pkg.name.ends_with("-sys") {
        reasons.push("sys-crate".to_string());
    }
    if pkg.has_build_script {
        reasons.push("custom-build".to_string());
    }
    if pkg.name == "ring" {
        reasons.push("admitted-native-tls-ring:OPEN-SUB-15".to_string());
    }
    reasons.sort();
    reasons.dedup();
    (!reasons.is_empty(), reasons)
}

#[allow(clippy::too_many_arguments)]
fn check_package_source(
    pkg: &MetaPackage,
    workspace_members: &BTreeSet<String>,
    workspace_root: &str,
    deny_policy: &DenyPolicy,
    profile_id: &str,
    proc_name: &str,
    diagnostics: &mut Vec<CheckDiagnostic>,
) {
    match &pkg.source {
        None => {
            let in_ws = workspace_members.contains(&pkg.id);
            let path_inside_ws = if workspace_root.is_empty() || pkg.manifest_path.is_empty() {
                in_ws
            } else {
                local_path_is_contained(Path::new(&pkg.manifest_path), Path::new(workspace_root))
            };
            if !in_ws || !path_inside_ws || pkg.manifest_path.contains("/../") {
                diagnostics.push(CheckDiagnostic {
                    code: "local_sibling_path".to_string(),
                    refusal_code: None,
                    profile: Some(profile_id.to_string()),
                    process: Some(proc_name.to_string()),
                    package: Some(pkg.name.clone()),
                    detail: format!(
                        "local path dependency '{}' outside workspace root (manifest_path='{}', workspace_root='{}')",
                        pkg.name, pkg.manifest_path, workspace_root
                    ),
                });
            }
        }
        Some(src) if src.starts_with("registry+") => {
            let reg = src
                .strip_prefix("registry+")
                .unwrap_or(src)
                .trim_end_matches('/');
            if !deny_policy.allow_registries.contains(reg) {
                diagnostics.push(CheckDiagnostic {
                    code: "unapproved_registry".to_string(),
                    refusal_code: None,
                    profile: Some(profile_id.to_string()),
                    process: Some(proc_name.to_string()),
                    package: Some(pkg.name.clone()),
                    detail: format!(
                        "package '{}' uses unapproved registry '{reg}'",
                        pkg.name
                    ),
                });
            }
        }
        Some(src) if src.starts_with("git+") => match parse_git_source_rev(src) {
            Err(reason) => {
                diagnostics.push(CheckDiagnostic {
                    code: "floating_source".to_string(),
                    refusal_code: None,
                    profile: Some(profile_id.to_string()),
                    process: Some(proc_name.to_string()),
                    package: Some(pkg.name.clone()),
                    detail: format!("package '{}': {reason}", pkg.name),
                });
            }
            Ok((repo_url, _rev)) => {
                // `allow-git` is enforced for ALL profiles including `--satellite` (4.4).
                if !deny_policy.allow_git.contains(&repo_url) {
                    diagnostics.push(CheckDiagnostic {
                        code: "unapproved_git_repo".to_string(),
                        refusal_code: None,
                        profile: Some(profile_id.to_string()),
                        process: Some(proc_name.to_string()),
                        package: Some(pkg.name.clone()),
                        detail: format!(
                            "package '{}' uses git repo '{repo_url}' not in deny.toml [sources].allow-git",
                            pkg.name
                        ),
                    });
                }
            }
        },
        Some(other) => {
            diagnostics.push(CheckDiagnostic {
                code: "unapproved_source".to_string(),
                refusal_code: None,
                profile: Some(profile_id.to_string()),
                process: Some(proc_name.to_string()),
                package: Some(pkg.name.clone()),
                detail: format!("package '{}' has unsupported source '{other}'", pkg.name),
            });
        }
    }
}

/// True when an SPDX expression names the rider under either spelling.
pub fn expr_mentions_rider_ref(expr: &str) -> bool {
    tokenize_spdx(expr)
        .iter()
        .any(|tok| matches!(tok, SpdxTok::Ident(id) if is_rider_license_ref(id)))
}

/// Checks SPDX licence and/or rider `LICENSE` file. Returns `true` when the package
/// carries the unmodified OpenAI/Anthropic rider and is explicitly admitted by name
/// in `deny.toml` (`[[licenses.clarify]]` + `[[licenses.exceptions]]`).
///
/// Always checks the `LICENSE` file whenever a crate declares `RIDER_LICENSE_REF` OR
/// specifies any `license_file` at all (4.3).
fn check_package_license(
    pkg: &MetaPackage,
    deny_policy: &DenyPolicy,
    profile_id: &str,
    proc_name: &str,
    diagnostics: &mut Vec<CheckDiagnostic>,
) -> bool {
    let license_expr = pkg
        .license
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let declares_rider_ref = license_expr.is_some_and(expr_mentions_rider_ref);
    let license_file = pkg
        .license_file
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());

    let crate_admitted_for_rider = deny_policy.clarified_rider_crates.contains(&pkg.name)
        && deny_policy.rider_exception_crates.contains(&pkg.name);

    // Non-rider global allow-list: neither rider spelling is ever globally allowed (4.3).
    let mut non_rider_allowed = deny_policy.allowed_licenses.clone();
    for rider in RIDER_LICENSE_REFS {
        non_rider_allowed.remove(rider);
    }

    if declares_rider_ref || license_file.is_some() {
        let lic_rel = license_file.unwrap_or("LICENSE");
        let resolved_path = resolve_license_file_path(&pkg.manifest_path, lic_rel);
        match fs::read_to_string(&resolved_path) {
            Ok(text) => match verify_rider_license_text(&text) {
                RiderCheckResult::Unmodified => {
                    if !crate_admitted_for_rider {
                        diagnostics.push(CheckDiagnostic {
                            code: "unapproved_licence".to_string(),
                            refusal_code: None,
                            profile: Some(profile_id.to_string()),
                            process: Some(proc_name.to_string()),
                            package: Some(pkg.name.clone()),
                            detail: format!(
                                "package '{}' carries rider licence '{RIDER_LICENSE_REF}' but is not explicitly admitted by name in deny.toml [[licenses.clarify]] and [[licenses.exceptions]]",
                                pkg.name
                            ),
                        });
                        return false;
                    }
                    if let Some(expr) = license_expr {
                        let mut named_allowed = non_rider_allowed.clone();
                        named_allowed.extend(RIDER_LICENSE_REFS.map(str::to_string));
                        if !spdx_expression_allowed(expr, &named_allowed) {
                            diagnostics.push(CheckDiagnostic {
                                code: "unapproved_licence".to_string(),
                                refusal_code: None,
                                profile: Some(profile_id.to_string()),
                                process: Some(proc_name.to_string()),
                                package: Some(pkg.name.clone()),
                                detail: format!(
                                    "package '{}' has unapproved SPDX licence expression '{expr}'",
                                    pkg.name
                                ),
                            });
                            return false;
                        }
                    }
                    return true;
                }
                RiderCheckResult::Modified => {
                    diagnostics.push(CheckDiagnostic {
                        code: "modified_rider_text".to_string(),
                        refusal_code: None,
                        profile: Some(profile_id.to_string()),
                        process: Some(proc_name.to_string()),
                        package: Some(pkg.name.clone()),
                        detail: format!(
                            "package '{}' carries modified OpenAI/Anthropic rider text in '{}' (full-file BLAKE3 must equal {RIDER_FULL_LICENSE_BLAKE3})",
                            pkg.name,
                            resolved_path.display()
                        ),
                    });
                    return false;
                }
                RiderCheckResult::Absent => {
                    if declares_rider_ref {
                        diagnostics.push(CheckDiagnostic {
                            code: "unapproved_licence".to_string(),
                            refusal_code: None,
                            profile: Some(profile_id.to_string()),
                            process: Some(proc_name.to_string()),
                            package: Some(pkg.name.clone()),
                            detail: format!(
                                "package '{}' declares '{RIDER_LICENSE_REF}' but '{}' does not match unmodified rider text",
                                pkg.name,
                                resolved_path.display()
                            ),
                        });
                        return false;
                    }
                    if license_expr.is_none() {
                        diagnostics.push(CheckDiagnostic {
                            code: "unapproved_licence".to_string(),
                            refusal_code: None,
                            profile: Some(profile_id.to_string()),
                            process: Some(proc_name.to_string()),
                            package: Some(pkg.name.clone()),
                            detail: format!(
                                "package '{}' uses custom license_file '{}' without approved SPDX expression or unmodified rider",
                                pkg.name,
                                resolved_path.display()
                            ),
                        });
                        return false;
                    }
                    // Has a non-rider SPDX expression AND a non-rider license_file (e.g. LICENSE-MIT):
                    // fall through to evaluate the SPDX expression against non_rider_allowed.
                }
            },
            Err(e) => {
                diagnostics.push(CheckDiagnostic {
                    code: "unreadable_license_file".to_string(),
                    refusal_code: None,
                    profile: Some(profile_id.to_string()),
                    process: Some(proc_name.to_string()),
                    package: Some(pkg.name.clone()),
                    detail: format!(
                        "package '{}' license_file '{}' could not be read: {e}",
                        pkg.name,
                        resolved_path.display()
                    ),
                });
                return false;
            }
        }
    }

    if let Some(expr) = license_expr {
        if spdx_expression_allowed(expr, &non_rider_allowed) {
            return false;
        }
        diagnostics.push(CheckDiagnostic {
            code: "unapproved_licence".to_string(),
            refusal_code: None,
            profile: Some(profile_id.to_string()),
            process: Some(proc_name.to_string()),
            package: Some(pkg.name.clone()),
            detail: format!(
                "package '{}' has unapproved SPDX licence expression '{expr}'",
                pkg.name
            ),
        });
        return false;
    }

    diagnostics.push(CheckDiagnostic {
        code: "unapproved_licence".to_string(),
        refusal_code: None,
        profile: Some(profile_id.to_string()),
        process: Some(proc_name.to_string()),
        package: Some(pkg.name.clone()),
        detail: format!(
            "package '{}' specifies neither an approved SPDX 'license' nor an admitted 'license_file'",
            pkg.name
        ),
    });
    false
}

fn resolve_license_file_path(manifest_path: &str, lic_file: &str) -> PathBuf {
    let lf = Path::new(lic_file);
    if lf.is_absolute() {
        return lf.to_path_buf();
    }
    let mp = Path::new(manifest_path);
    let base = mp.parent().unwrap_or_else(|| Path::new("."));
    base.join(lf)
}

fn expand_declared_features(pkg: &MetaPackage, declared: &[String]) -> BTreeSet<String> {
    let mut allowed = BTreeSet::new();
    let mut queue: VecDeque<String> = VecDeque::new();
    for f in declared {
        if allowed.insert(f.clone()) {
            queue.push_back(f.clone());
        }
    }
    while let Some(cur) = queue.pop_front() {
        if let Some(implied) = pkg.declared_features.get(&cur) {
            for target in implied {
                // Only intra-package feature names (ignore `dep:foo` or `crate/feat`).
                if !target.contains(':') && !target.contains('/') && allowed.insert(target.clone())
                {
                    queue.push_back(target.clone());
                }
            }
        }
    }
    allowed
}

pub fn compute_inventory_digest(inventory: &[NormalizedPackageEntry]) -> String {
    let mut entries: Vec<&NormalizedPackageEntry> = inventory.iter().collect();
    entries.sort_by(|a, b| a.identity.cmp(&b.identity));

    let items = entries
        .into_iter()
        .map(|e| {
            let mut m = BTreeMap::new();
            m.insert(
                "edge_classes".to_string(),
                JsonValue::Array(
                    e.edge_classes
                        .iter()
                        .map(|c| JsonValue::Str(c.clone()))
                        .collect(),
                ),
            );
            let mut sorted_feats = e.features.clone();
            sorted_feats.sort();
            sorted_feats.dedup();
            m.insert(
                "features".to_string(),
                JsonValue::Array(sorted_feats.into_iter().map(JsonValue::Str).collect()),
            );
            m.insert("name".to_string(), JsonValue::Str(e.identity.name.clone()));
            m.insert("pin".to_string(), JsonValue::Str(e.identity.pin.clone()));
            m.insert(
                "source".to_string(),
                JsonValue::Str(e.identity.source.clone()),
            );
            m.insert(
                "version".to_string(),
                JsonValue::Str(e.identity.version.clone()),
            );
            JsonValue::Object(m)
        })
        .collect();
    blake3_digest(JsonValue::Array(items).to_canonical_json().as_bytes())
}

#[allow(clippy::too_many_arguments)]
fn verify_profile_receipt(
    receipt: &ProfileReceipt,
    profile_id: &str,
    profile: Option<&BuildProfile>,
    expected_manifest_digest: Option<&str>,
    expected_row_digest: Option<&str>,
    observed_graph_digest: &str,
    expected_lock_digest: Option<&str>,
    diagnostics: &mut Vec<CheckDiagnostic>,
) {
    if receipt.profile_id != profile_id {
        diagnostics.push(CheckDiagnostic {
            code: "receipt_profile_mismatch".to_string(),
            refusal_code: None,
            profile: Some(profile_id.to_string()),
            process: None,
            package: None,
            detail: format!(
                "profile '{profile_id}': receipt profile_id mismatch (expected='{profile_id}', observed='{}')",
                receipt.profile_id
            ),
        });
    }

    if receipt.invocation_mode != "isolated"
        || receipt
            .cargo_argv
            .iter()
            .any(|a| a == "--workspace" || a == "--all" || a == "--all-features")
    {
        diagnostics.push(CheckDiagnostic {
            code: "workspace_union_invocation".to_string(),
            refusal_code: None,
            profile: Some(profile_id.to_string()),
            process: None,
            package: None,
            detail: format!(
                "profile '{profile_id}': expected invocation_mode='isolated' without --workspace/--all/--all-features, observed mode='{}' argv={:?}",
                receipt.invocation_mode, receipt.cargo_argv
            ),
        });
    }

    if let Some(exp_m) = expected_manifest_digest
        && receipt.manifest_digest != exp_m
    {
        diagnostics.push(CheckDiagnostic {
            code: "manifest_digest_mismatch".to_string(),
            refusal_code: None,
            profile: Some(profile_id.to_string()),
            process: None,
            package: None,
            detail: format!(
                "profile '{profile_id}': manifest_digest mismatch (expected='{exp_m}', observed='{}')",
                receipt.manifest_digest
            ),
        });
    }

    if let Some(exp_r) = expected_row_digest
        && receipt.profile_row_digest != exp_r
    {
        diagnostics.push(CheckDiagnostic {
            code: "profile_row_digest_mismatch".to_string(),
            refusal_code: None,
            profile: Some(profile_id.to_string()),
            process: None,
            package: None,
            detail: format!(
                "profile '{profile_id}': profile_row_digest mismatch (expected='{exp_r}', observed='{}')",
                receipt.profile_row_digest
            ),
        });
    }

    if receipt.resolved_graph_digest != observed_graph_digest {
        diagnostics.push(CheckDiagnostic {
            code: "resolved_graph_digest_mismatch".to_string(),
            refusal_code: None,
            profile: Some(profile_id.to_string()),
            process: None,
            package: None,
            detail: format!(
                "profile '{profile_id}': resolved_graph_digest mismatch (expected='{}', observed='{observed_graph_digest}')",
                receipt.resolved_graph_digest
            ),
        });
    }

    if let Some(exp_l) = expected_lock_digest
        && receipt.lock_digest != exp_l
    {
        diagnostics.push(CheckDiagnostic {
            code: "lock_digest_mismatch".to_string(),
            refusal_code: None,
            profile: Some(profile_id.to_string()),
            process: None,
            package: None,
            detail: format!(
                "profile '{profile_id}': lock_digest mismatch (expected='{exp_l}', observed='{}')",
                receipt.lock_digest
            ),
        });
    }

    if let Some(prof) = profile
        && !receipt.declared_features.is_empty()
    {
        let mut prof_norm: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for (pkg, fs) in &prof.features {
            let mut s = fs.clone();
            s.sort();
            s.dedup();
            prof_norm.insert(pkg.clone(), s);
        }
        if prof_norm != receipt.declared_features {
            diagnostics.push(CheckDiagnostic {
                code: "declared_features_drift".to_string(),
                refusal_code: None,
                profile: Some(profile_id.to_string()),
                process: None,
                package: None,
                detail: format!(
                    "profile '{profile_id}': declared features changed while retaining old receipt (expected={prof_norm:?}, observed={:?})",
                    receipt.declared_features
                ),
            });
        }
    }
}

/// Validates that `deny.toml` itself complies with BD-004's static policy baseline (4.1, 4.3, 4.7).
pub fn validate_deny_policy_baseline(policy: &DenyPolicy, diagnostics: &mut Vec<CheckDiagnostic>) {
    if policy.graph_all_features != Some(false) {
        diagnostics.push(CheckDiagnostic {
            code: "deny_policy_all_features_enabled".to_string(),
            refusal_code: None,
            profile: None,
            process: None,
            package: None,
            detail: format!(
                "deny.toml [graph].all-features must be false (found {:?})",
                policy.graph_all_features
            ),
        });
    }
    if let Some(rider) = RIDER_LICENSE_REFS.into_iter().find(|r| policy.allowed_licenses.contains(*r)) {
        diagnostics.push(CheckDiagnostic {
            code: "deny_policy_global_rider_allow".to_string(),
            refusal_code: None,
            profile: None,
            process: None,
            package: None,
            detail: format!(
                "deny.toml [licenses].allow must NOT globally allow '{rider}'; admit only per named crate via [[licenses.exceptions]] + full-file [[licenses.clarify]]"
            ),
        });
    }
    if policy.bans_wildcards.as_deref() != Some("deny") {
        diagnostics.push(CheckDiagnostic {
            code: "deny_policy_weak_wildcards".to_string(),
            refusal_code: None,
            profile: None,
            process: None,
            package: None,
            detail: format!(
                "deny.toml [bans].wildcards must be 'deny' (found {:?})",
                policy.bans_wildcards
            ),
        });
    }
    if policy.bans_allow_wildcard_paths != Some(true) {
        diagnostics.push(CheckDiagnostic {
            code: "deny_policy_missing_allow_wildcard_paths".to_string(),
            refusal_code: None,
            profile: None,
            process: None,
            package: None,
            detail: format!(
                "deny.toml [bans].allow-wildcard-paths must be true so workspace path deps pass while wildcards='deny' (found {:?})",
                policy.bans_allow_wildcard_paths
            ),
        });
    }
    if policy.unknown_registry != "deny" {
        diagnostics.push(CheckDiagnostic {
            code: "deny_policy_weak_registry".to_string(),
            refusal_code: None,
            profile: None,
            process: None,
            package: None,
            detail: format!(
                "deny.toml [sources].unknown-registry must be 'deny' (found '{}')",
                policy.unknown_registry
            ),
        });
    }
    if policy.unknown_git != "deny" {
        diagnostics.push(CheckDiagnostic {
            code: "deny_policy_weak_git".to_string(),
            refusal_code: None,
            profile: None,
            process: None,
            package: None,
            detail: format!(
                "deny.toml [sources].unknown-git must be 'deny' (found '{}')",
                policy.unknown_git
            ),
        });
    }
    if policy.required_git_spec.as_deref() != Some("rev") {
        diagnostics.push(CheckDiagnostic {
            code: "deny_policy_weak_git_spec".to_string(),
            refusal_code: None,
            profile: None,
            process: None,
            package: None,
            detail: format!(
                "deny.toml [sources].required-git-spec must be 'rev' (found {:?})",
                policy.required_git_spec
            ),
        });
    }
    for required_crate in REQUIRED_RIDER_CRATES {
        if !policy.clarified_rider_crates.contains(*required_crate) {
            diagnostics.push(CheckDiagnostic {
                code: "deny_policy_missing_rider_clarify".to_string(),
                refusal_code: None,
                profile: None,
                process: None,
                package: Some((*required_crate).to_string()),
                detail: format!(
                    "deny.toml [[licenses.clarify]] must pin '{required_crate}' to '{RIDER_LICENSE_REF}' with full-file hash 0x{RIDER_CARGO_DENY_HASH:08x}"
                ),
            });
        }
        if !policy.rider_exception_crates.contains(*required_crate) {
            diagnostics.push(CheckDiagnostic {
                code: "deny_policy_missing_rider_exception".to_string(),
                refusal_code: None,
                profile: None,
                process: None,
                package: Some((*required_crate).to_string()),
                detail: format!(
                    "deny.toml [[licenses.exceptions]] must explicitly allow '{RIDER_LICENSE_REF}' for named crate '{required_crate}'"
                ),
            });
        }
    }
    for banned in L4_UNCONDITIONAL_BANS {
        if !policy.denied_crates.contains(*banned) {
            diagnostics.push(CheckDiagnostic {
                code: "deny_policy_missing_ban".to_string(),
                refusal_code: None,
                profile: None,
                process: None,
                package: Some((*banned).to_string()),
                detail: format!(
                    "deny.toml [bans].deny is missing required L-4 / INT-AS-001 (c) ban '{banned}'"
                ),
            });
        }
    }
    // BD-950: cargo-deny must admit a wrapped ban under exactly the wrappers xtask admits, and nothing else may be
    // wrapped, so deny.toml can neither widen the exemption nor leave cargo-deny stricter than xtask reports.
    let expected: BTreeMap<&str, BTreeSet<String>> = L4_FOUNDATION_WRAPPERS
        .iter()
        .map(|(name, wrappers)| (*name, wrappers.iter().map(|w| (*w).to_string()).collect()))
        .collect();
    let names: BTreeSet<&str> = expected
        .keys()
        .copied()
        .chain(policy.ban_wrappers.keys().map(String::as_str))
        .collect();
    for name in names {
        let want = expected.get(name);
        let have = policy.ban_wrappers.get(name);
        let denied = policy.denied_crates.contains(name);
        if want == have && (want.is_none() || denied) {
            continue;
        }
        diagnostics.push(CheckDiagnostic {
            code: "deny_policy_wrapper_mismatch".to_string(),
            refusal_code: None,
            profile: None,
            process: None,
            package: Some(name.to_string()),
            detail: format!(
                "deny.toml [bans].deny '{name}' wrappers {have:?} (denied: {denied}) must be exactly {want:?} (BD-950)"
            ),
        });
    }
}

// ============================================================================
// Fixture verification harness (`--verify-fixtures <dir>`)
// ============================================================================

#[derive(Debug, Clone)]
pub struct FixtureCheckSummary {
    pub total_files_pinned: usize,
    pub total_cases: usize,
    pub failures: Vec<String>,
}

fn collect_fixture_rel_files(root: &Path) -> Result<BTreeSet<String>, String> {
    let mut files = Vec::new();
    crate::rust_scan::collect_contained_files(root, &mut files, |_| false, |_| true)?;
    let root_manifest = root.join("manifest.json");
    files.iter().filter(|path| **path != root_manifest).map(|path| {
        let relative = path.strip_prefix(root).map_err(|e| format!("failed to strip prefix {}: {e}", path.display()))?;
        Ok(relative.components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/"))
    }).collect()
}

fn resolve_fixture_entry(root: &Path, relative: &str) -> Result<PathBuf, String> {
    let path = Path::new(relative);
    if relative.is_empty() || path.components().any(|part| !matches!(part, std::path::Component::Normal(_))) {
        return Err(format!("fixture entry must be a relative path without parent components: {relative:?}"));
    }
    crate::rust_scan::resolve_contained_path(root, &root.join(path))
}

/// FD-AS-00's `(posture, pin, checksum)` from franken-stack.lock.
fn read_stack_lock_fd_as_00(stack_lock_path: &Path) -> Result<(String, String, String), String> {
    let src = fs::read_to_string(stack_lock_path)
        .map_err(|e| format!("failed to read {}: {e}", stack_lock_path.display()))?;
    let root = parse_toml(&src)?;
    let arr = root
        .get("foundation")
        .and_then(TomlValue::as_array)
        .ok_or_else(|| "franken-stack.lock missing [[foundation]] array".to_string())?;
    for item in arr {
        if let Some(t) = item.as_table()
            && t.get("id").and_then(TomlValue::as_str) == Some("FD-AS-00")
        {
            let field = |key: &str| {
                t.get(key)
                    .and_then(TomlValue::as_str)
                    .map(ToOwned::to_owned)
                    .ok_or_else(|| format!("franken-stack.lock FD-AS-00 missing {key}"))
            };
            return Ok((field("posture")?, field("pin")?, field("checksum")?));
        }
    }
    Err("franken-stack.lock missing FD-AS-00 foundation row".to_string())
}

pub fn verify_fixture_suite(
    fixture_dir: &Path,
    deny_path: &Path,
) -> Result<FixtureCheckSummary, String> {
    let manifest_path = resolve_fixture_entry(fixture_dir, "manifest.json")?;
    let manifest_src = fs::read_to_string(&manifest_path)
        .map_err(|e| format!("failed to read {}: {e}", manifest_path.display()))?;
    let manifest = parse_json(&manifest_src)?;

    let repo_root = match deny_path.parent() {
        Some(p) if !p.as_os_str().is_empty() => p,
        _ => Path::new("."),
    };
    let deny_src = fs::read_to_string(deny_path)
        .map_err(|e| format!("failed to read {}: {e}", deny_path.display()))?;
    let deny_policy = parse_deny_toml(&deny_src)?;
    let budgets_path = resolve_fixture_entry(repo_root, "registries/budgets.toml")?;
    let extra_layers = load_budget_layers(&budgets_path);

    let mut failures = Vec::new();
    let mut total_files_pinned = 0usize;

    // 1. Verify every pinned file BLAKE3 digest AND fail on any unpinned file under fixture_dir (4.7).
    let files_obj = manifest
        .get("pinned_files")
        .and_then(JsonValue::as_object)
        .ok_or_else(|| "fixture manifest missing 'pinned_files' object".to_string())?;
    for (rel_path, expected_val) in files_obj {
        total_files_pinned += 1;
        let expected = expected_val
            .as_str()
            .ok_or_else(|| format!("pinned_files['{rel_path}'] must be a string"))?;
        let bytes = resolve_fixture_entry(fixture_dir, rel_path)
            .and_then(|path| fs::read(path).map_err(|e| e.to_string()));
        match bytes {
            Ok(bytes) => {
                let observed = blake3_digest(&bytes);
                if observed != expected {
                    failures.push(format!(
                        "fixture digest mismatch for '{rel_path}': expected={expected}, observed={observed}"
                    ));
                }
            }
            Err(e) => {
                failures.push(format!(
                    "fixture file missing '{}': {e}",
                    fixture_dir.join(rel_path).display()
                ));
            }
        }
    }
    let disk_files = collect_fixture_rel_files(fixture_dir)?;
    for rel_path in &disk_files {
        if !files_obj.contains_key(rel_path) {
            failures.push(format!(
                "unpinned fixture file '{rel_path}' under {} (every fixture file must be pinned in manifest.json)",
                fixture_dir.display()
            ));
        }
    }

    // 2. Compute and assert top-level digests (1..4 here; 5 & 6 after running clean cases) (4.7).
    let live_profiles_path = resolve_fixture_entry(repo_root, "registries/build_profiles.toml")
        .map_err(|e| format!("top-level build profiles: {e}"))?;
    let live_profiles_src = fs::read_to_string(&live_profiles_path)
        .map_err(|e| format!("top-level build profiles: failed to read {}: {e}", live_profiles_path.display()))?;
    let live_profiles = parse_build_profiles_toml(&live_profiles_src)?;

    // Top-level digest 1: fd_as_00.checksum cross-checked against constant, locks, and franken-stack.lock.
    match manifest
        .get("fd_as_00")
        .and_then(|v| v.get("checksum"))
        .and_then(JsonValue::as_str)
    {
        Some(declared_cs) => {
            if declared_cs != FD_AS_00_CHECKSUM {
                failures.push(format!(
                    "top-level digest mismatch 'fd_as_00.checksum': declared={declared_cs}, expected={FD_AS_00_CHECKSUM}"
                ));
            }
            let stack_lock_path = resolve_fixture_entry(repo_root, "franken-stack.lock")?;
            match read_stack_lock_fd_as_00(&stack_lock_path) {
                Ok((posture, _, sl_cs)) if posture == "consume-registry" => {
                    if sl_cs != declared_cs {
                        failures.push(format!(
                            "top-level digest mismatch 'fd_as_00.checksum' vs franken-stack.lock: declared={declared_cs}, stack_lock={sl_cs}"
                        ));
                    }
                }
                // BD-950 (owner decision 2026-12-25, odr_bd950_asupersync_git_pin_20261225_01): the live row is a
                // git revision, which has no crates.io checksum. This fixture keeps modelling the crates.io `=0.7.0`
                // identity that BD-004 defined (checked against FD_AS_00_CHECKSUM above and the fixture locks
                // below), and must still carry the live row's version label.
                Ok((posture, pin, sl_cs)) if posture == "consume-git" => {
                    let fixture_ver = manifest
                        .get("fd_as_00")
                        .and_then(|v| v.get("version"))
                        .and_then(JsonValue::as_str)
                        .unwrap_or_default();
                    if fixture_ver.trim_start_matches('=') != pin.trim_start_matches('=') || !sl_cs.is_empty() {
                        failures.push(format!(
                            "top-level digest mismatch 'fd_as_00.checksum' vs franken-stack.lock: git FD-AS-00 pin={pin} checksum={sl_cs:?}, fixture version={fixture_ver:?}"
                        ));
                    }
                }
                Ok((posture, _, _)) => failures.push(format!(
                    "top-level digest check 'fd_as_00.checksum': franken-stack.lock FD-AS-00 posture {posture:?} is neither consume-registry nor consume-git"
                )),
                Err(e) => failures.push(format!("top-level digest check 'fd_as_00.checksum': {e}")),
            }
            for lock_rel in ["locks/m0.lock", "locks/m0-kill-fsql.lock"] {
                match resolve_fixture_entry(fixture_dir, lock_rel).and_then(|path| load_cargo_lock(&path)) {
                    Ok((cs_map, _)) => {
                        let key = (
                            "asupersync".to_string(),
                            "0.7.0".to_string(),
                            "registry+https://github.com/rust-lang/crates.io-index".to_string(),
                        );
                        match cs_map.get(&key) {
                            Some(lk_cs) if lk_cs != declared_cs => {
                                failures.push(format!(
                                    "top-level digest mismatch 'fd_as_00.checksum' vs {lock_rel}: declared={declared_cs}, lock={lk_cs}"
                                ));
                            }
                            None => failures.push(format!(
                                "top-level digest check 'fd_as_00.checksum': {lock_rel} missing asupersync 0.7.0 checksum"
                            )),
                            Some(_) => {}
                        }
                    }
                    Err(e) => failures.push(format!(
                        "top-level digest check 'fd_as_00.checksum': {e}"
                    )),
                }
            }
        }
        None => failures.push("manifest.json missing top-level 'fd_as_00.checksum'".to_string()),
    }

    // Top-level digest 2: manifest_canonical_digest.
    match manifest
        .get("manifest_canonical_digest")
        .and_then(JsonValue::as_str)
    {
        Some(declared) => {
            if declared != live_profiles.canonical_digest {
                failures.push(format!(
                    "top-level digest mismatch 'manifest_canonical_digest': declared={declared}, computed={}",
                    live_profiles.canonical_digest
                ));
            }
        }
        None => failures.push("manifest.json missing top-level 'manifest_canonical_digest'".to_string()),
    }

    // Top-level digests 3 & 4: m0_row_digest and m0_kill_fsql_row_digest.
    for (field, prof_id) in [
        ("m0_row_digest", "m0"),
        ("m0_kill_fsql_row_digest", "m0-kill-fsql"),
    ] {
        match (
            manifest.get(field).and_then(JsonValue::as_str),
            live_profiles.profiles.get(prof_id),
        ) {
            (Some(declared), Some(prof)) => {
                let computed = prof.row_digest();
                if declared != computed {
                    failures.push(format!(
                        "top-level digest mismatch '{field}': declared={declared}, computed={computed}"
                    ));
                }
            }
            (None, _) => failures.push(format!("manifest.json missing top-level '{field}'")),
            (_, None) => failures.push(format!(
                "top-level digest check '{field}': build_profiles.toml missing profile '{prof_id}'"
            )),
        }
    }

    // 3. Run every hand-authored fixture case and assert EXACT verdict, exit, diagnostics & refusals (4.7).
    let cases = manifest
        .get("cases")
        .and_then(JsonValue::as_array)
        .ok_or_else(|| "fixture manifest missing 'cases' array".to_string())?;
    let mut total_cases = 0usize;
    let mut observed_m0_graph_digest: Option<String> = None;
    let mut observed_m0_kill_graph_digest: Option<String> = None;

    for case in cases {
        total_cases += 1;
        let case_id = case
            .get("id")
            .and_then(JsonValue::as_str)
            .unwrap_or("<unnamed>");
        let expected_verdict = case
            .get("expected_verdict")
            .and_then(JsonValue::as_str)
            .unwrap_or("PASS");
        let expected_exit: u8 = case
            .get("expected_exit")
            .and_then(|v| match v {
                JsonValue::Number(s) => s.parse().ok(),
                _ => None,
            })
            .unwrap_or(0);

        let expected_diags: BTreeSet<String> = match case.get("expected_diagnostics") {
            Some(v) => match v.as_array() {
                Some(arr) => arr
                    .iter()
                    .filter_map(JsonValue::as_str)
                    .map(ToOwned::to_owned)
                    .collect(),
                None => {
                    failures.push(format!(
                        "case '{case_id}': 'expected_diagnostics' must be an array of strings"
                    ));
                    BTreeSet::new()
                }
            },
            None => {
                failures.push(format!(
                    "case '{case_id}': missing required exact 'expected_diagnostics' array"
                ));
                BTreeSet::new()
            }
        };
        let expected_refusals: BTreeSet<String> = case
            .get("expected_refusals")
            .and_then(JsonValue::as_array)
            .map(|arr| {
                arr.iter()
                    .filter_map(JsonValue::as_str)
                    .map(ToOwned::to_owned)
                    .collect()
            })
            .unwrap_or_default();

        let profiles_rel = case
            .get("profiles")
            .and_then(JsonValue::as_str)
            .unwrap_or("registries/build_profiles.toml");
        let profiles_root = if profiles_rel.starts_with("registries/") {
            repo_root
        } else {
            fixture_dir
        };
        let profiles_path = resolve_fixture_entry(profiles_root, profiles_rel)?;
        let profile_id = case.get("profile_id").and_then(JsonValue::as_str);
        let require_m0_pair = case
            .get("require_m0_pair")
            .and_then(JsonValue::as_bool)
            .unwrap_or(false);
        let workspace_union = case
            .get("workspace_union")
            .and_then(JsonValue::as_bool)
            .unwrap_or(false);
        let satellite = case
            .get("satellite")
            .and_then(JsonValue::as_bool)
            .unwrap_or(false);

        let profiles_src = fs::read_to_string(&profiles_path)
            .map_err(|e| format!("case '{case_id}': read {}: {e}", profiles_path.display()))?;
        let profiles_manifest = parse_build_profiles_toml(&profiles_src)
            .map_err(|e| format!("case '{case_id}': parse profiles: {e}"))?;
        let profile = profile_id.and_then(|pid| profiles_manifest.profiles.get(pid));

        let meta_rel = case
            .get("metadata")
            .and_then(JsonValue::as_str)
            .ok_or_else(|| format!("case '{case_id}' missing 'metadata'"))?;
        let meta_src = fs::read_to_string(resolve_fixture_entry(fixture_dir, meta_rel)?)
            .map_err(|e| format!("case '{case_id}': read metadata '{meta_rel}': {e}"))?;
        let meta = parse_cargo_metadata_json(&meta_src, Some(fixture_dir))
            .map_err(|e| format!("case '{case_id}': parse metadata: {e}"))?;

        let (lock_checksums, lock_digest) = if let Some(lock_rel) =
            case.get("lock").and_then(JsonValue::as_str)
        {
            let (cs, dig) = load_cargo_lock(&resolve_fixture_entry(fixture_dir, lock_rel)?)
                .map_err(|e| format!("case '{case_id}': {e}"))?;
            (cs, Some(dig))
        } else {
            (BTreeMap::new(), None)
        };

        let receipt = if let Some(rcpt_rel) = case.get("receipt").and_then(JsonValue::as_str) {
            let rcpt_src = fs::read_to_string(resolve_fixture_entry(fixture_dir, rcpt_rel)?)
                .map_err(|e| format!("case '{case_id}': read receipt '{rcpt_rel}': {e}"))?;
            Some(
                parse_profile_receipt_json(&rcpt_src)
                    .map_err(|e| format!("case '{case_id}': parse receipt: {e}"))?,
            )
        } else {
            None
        };

        let mut report = evaluate_profile_deps(
            &meta,
            &EvalOptions {
                profile,
                profiles_manifest: Some(&profiles_manifest),
                require_m0_pair,
                workspace_union_flag: workspace_union,
                satellite_mode: satellite,
                lock_checksums: &lock_checksums,
                lock_digest,
                receipt: receipt.as_ref(),
                deny_policy: &deny_policy,
                extra_layers: &extra_layers,
                allow_missing_runtime: false,
            },
        );

        if let Some(man_rel) = case.get("raw_manifest").and_then(JsonValue::as_str) {
            let man_src = fs::read_to_string(resolve_fixture_entry(fixture_dir, man_rel)?)
                .map_err(|e| format!("case '{case_id}': read raw_manifest '{man_rel}': {e}"))?;
            check_raw_manifest_sources(
                &man_src,
                man_rel,
                None,
                None,
                profile_id,
                &mut report.diagnostics,
            );
        }

        if let Some(src_rel) = case.get("source_root").and_then(JsonValue::as_str) {
            scan_first_party_l3_dir(
                &resolve_fixture_entry(fixture_dir, src_rel)?,
                None,
                profile_id,
                &mut report.diagnostics,
            );
        }

        if case_id == "m0_isolated_clean" {
            observed_m0_graph_digest = Some(report.resolved_graph_digest.clone());
        } else if case_id == "m0_kill_fsql_lawful_absence" {
            observed_m0_kill_graph_digest = Some(report.resolved_graph_digest.clone());
        }

        let obs_verdict = if report.passed() { "PASS" } else { "FAIL" };
        let obs_exit = report.exit_code();
        if obs_verdict != expected_verdict || obs_exit != expected_exit {
            failures.push(format!(
                "case '{case_id}': expected ({expected_verdict}, exit {expected_exit}), observed ({obs_verdict}, exit {obs_exit}); diagnostics={:?}",
                report.diagnostics
            ));
        }

        let obs_diags: BTreeSet<String> = report
            .diagnostics
            .iter()
            .map(|d| d.code.clone())
            .collect();
        if obs_diags != expected_diags {
            failures.push(format!(
                "case '{case_id}': exact diagnostic set mismatch: expected={expected_diags:?}, observed={obs_diags:?}"
            ));
        }
        if report.refusal_codes != expected_refusals {
            failures.push(format!(
                "case '{case_id}': exact refusal set mismatch: expected={expected_refusals:?}, observed={:?}",
                report.refusal_codes
            ));
        }
    }

    // Top-level digests 5 & 6: m0_resolved_graph_digest and m0_kill_fsql_resolved_graph_digest (4.7).
    for (field, observed_opt) in [
        ("m0_resolved_graph_digest", observed_m0_graph_digest),
        ("m0_kill_fsql_resolved_graph_digest", observed_m0_kill_graph_digest),
    ] {
        match (
            manifest.get(field).and_then(JsonValue::as_str),
            observed_opt,
        ) {
            (Some(declared), Some(computed)) => {
                if declared != computed {
                    failures.push(format!(
                        "top-level digest mismatch '{field}': declared={declared}, computed={computed}"
                    ));
                }
            }
            (None, _) => failures.push(format!("manifest.json missing top-level '{field}'")),
            (_, None) => failures.push(format!(
                "top-level digest check '{field}': corresponding clean case did not run"
            )),
        }
    }

    Ok(FixtureCheckSummary {
        total_files_pinned,
        total_cases,
        failures,
    })
}

// ============================================================================
// CLI Entrypoint (`cargo run -p xtask -- check-deps ...`)
// ============================================================================

struct CliArgs {
    deny_path: PathBuf,
    profiles_path: PathBuf,
    profile_id: Option<String>,
    live_profiles: bool,
    metadata_path: Option<PathBuf>,
    fixture_root: Option<PathBuf>,
    lock_path: Option<PathBuf>,
    receipt_path: Option<PathBuf>,
    raw_manifests: Vec<PathBuf>,
    source_root: Option<PathBuf>,
    adr_dir: PathBuf,
    require_m0_pair: bool,
    workspace_union: bool,
    satellite: bool,
    target_override: Option<String>,
    json_output: bool,
    verify_fixtures: Option<PathBuf>,
    print_blake3: Option<PathBuf>,
}

fn print_help() {
    eprintln!("Usage: cargo run -p xtask -- check-deps [OPTIONS]");
    eprintln!();
    eprintln!("BD-004 dependency, licence, L-3/L-4, BuildProfile receipt, and INT-AS-001 sentinel.");
    eprintln!();
    eprintln!("Options:");
    eprintln!("  --deny <PATH>              Path to deny.toml (default: deny.toml)");
    eprintln!("  --profiles <PATH>          Path to build_profiles.toml (default: registries/build_profiles.toml)");
    eprintln!("  --profile <ID>             Evaluate a specific declared profile (e.g. m0, m0-kill-fsql)");
    eprintln!("  --live-profiles            Resolve and check every declared profile (or --profile <ID>)");
    eprintln!("  --metadata <PATH>          Evaluate a pinned cargo metadata JSON instead of live cargo metadata");
    eprintln!("  --fixture-root <PATH>      Base directory for ${{FIXTURE_ROOT}} expansion in metadata fixtures");
    eprintln!("  --lock <PATH>              Path to Cargo.lock for checksum & lock_digest binding");
    eprintln!("  --receipt <PATH>           Path to ProfileReceipt JSON to verify digest and feature bindings");
    eprintln!("  --manifest <PATH>          Check raw Cargo.toml source declarations (repeatable)");
    eprintln!("  --source-root <PATH>       Scan fpline-* .rs files under PATH for L-3 (#![feature] / unsafe)");
    eprintln!("  --adr-dir <PATH>           Directory of ADR markdown files (default: docs/adr)");
    eprintln!("  --require-m0-pair          Require both 'm0' and 'm0-kill-fsql' rows in build_profiles.toml");
    eprintln!("  --workspace-union          Flag invocation as workspace-union (always rejected per A-04)");
    eprintln!("  --satellite                Evaluate as an isolated satellite workspace");
    eprintln!("  --target <TRIPLE>          Target triple override for invocation metadata");
    eprintln!("  --verify-fixtures <DIR>    Verify all BLAKE3 digests and expected verdicts under DIR/manifest.json");
    eprintln!("  --print-blake3 <PATH>      Print blake3:<64 hex> of PATH and exit 0");
    eprintln!("  --json                     Emit canonical JSON report on stdout");
    eprintln!("  -h, --help                 Show this help");
}

fn parse_cli_args(args: &[String]) -> Result<Option<CliArgs>, String> {
    let mut cfg = CliArgs {
        deny_path: PathBuf::from("deny.toml"),
        profiles_path: PathBuf::from("registries/build_profiles.toml"),
        profile_id: None,
        live_profiles: false,
        metadata_path: None,
        fixture_root: None,
        lock_path: None,
        receipt_path: None,
        raw_manifests: Vec::new(),
        source_root: None,
        adr_dir: PathBuf::from("docs/adr"),
        require_m0_pair: false,
        workspace_union: false,
        satellite: false,
        target_override: None,
        json_output: false,
        verify_fixtures: None,
        print_blake3: None,
    };

    let mut i = 0;
    while i < args.len() {
        let arg = args[i].as_str();
        let next_val = |idx: &mut usize, flag: &str| -> Result<String, String> {
            *idx += 1;
            args.get(*idx)
                .cloned()
                .ok_or_else(|| format!("missing value for {flag}"))
        };
        match arg {
            "-h" | "--help" => {
                print_help();
                return Ok(None);
            }
            "--deny" => cfg.deny_path = PathBuf::from(next_val(&mut i, "--deny")?),
            "--profiles" => cfg.profiles_path = PathBuf::from(next_val(&mut i, "--profiles")?),
            "--profile" => cfg.profile_id = Some(next_val(&mut i, "--profile")?),
            "--live-profiles" => cfg.live_profiles = true,
            "--metadata" => cfg.metadata_path = Some(PathBuf::from(next_val(&mut i, "--metadata")?)),
            "--fixture-root" => {
                cfg.fixture_root = Some(PathBuf::from(next_val(&mut i, "--fixture-root")?))
            }
            "--lock" => cfg.lock_path = Some(PathBuf::from(next_val(&mut i, "--lock")?)),
            "--receipt" => cfg.receipt_path = Some(PathBuf::from(next_val(&mut i, "--receipt")?)),
            "--manifest" => cfg
                .raw_manifests
                .push(PathBuf::from(next_val(&mut i, "--manifest")?)),
            "--source-root" => {
                cfg.source_root = Some(PathBuf::from(next_val(&mut i, "--source-root")?))
            }
            "--adr-dir" => cfg.adr_dir = PathBuf::from(next_val(&mut i, "--adr-dir")?),
            "--require-m0-pair" => cfg.require_m0_pair = true,
            "--workspace-union" => cfg.workspace_union = true,
            "--satellite" => cfg.satellite = true,
            "--target" => cfg.target_override = Some(next_val(&mut i, "--target")?),
            "--verify-fixtures" => {
                cfg.verify_fixtures = Some(PathBuf::from(next_val(&mut i, "--verify-fixtures")?))
            }
            "--print-blake3" => {
                cfg.print_blake3 = Some(PathBuf::from(next_val(&mut i, "--print-blake3")?))
            }
            "--json" => cfg.json_output = true,
            other => return Err(format!("unknown argument '{other}'")),
        }
        i += 1;
    }

    Ok(Some(cfg))
}

pub fn run(args: &[String]) -> ExitCode {
    let cfg = match parse_cli_args(args) {
        Ok(Some(c)) => c,
        Ok(None) => return ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("check-deps: usage error: {e}");
            print_help();
            return ExitCode::from(2);
        }
    };

    if let Some(p) = &cfg.print_blake3 {
        return match fs::read(p) {
            Ok(bytes) => {
                println!("{}", blake3_digest(&bytes));
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("check-deps: failed to read {}: {e}", p.display());
                ExitCode::from(1)
            }
        };
    }

    if let Some(fdir) = &cfg.verify_fixtures {
        return match verify_fixture_suite(fdir, &cfg.deny_path) {
            Ok(summary) => {
                if cfg.json_output {
                    let mut obj = BTreeMap::new();
                    obj.insert(
                        "verdict".to_string(),
                        JsonValue::Str(
                            if summary.failures.is_empty() {
                                "PASS"
                            } else {
                                "FAIL"
                            }
                            .to_string(),
                        ),
                    );
                    obj.insert(
                        "pinned_files_checked".to_string(),
                        JsonValue::Number(summary.total_files_pinned.to_string()),
                    );
                    obj.insert(
                        "cases_checked".to_string(),
                        JsonValue::Number(summary.total_cases.to_string()),
                    );
                    obj.insert(
                        "failures".to_string(),
                        JsonValue::Array(
                            summary
                                .failures
                                .iter()
                                .map(|f| JsonValue::Str(f.clone()))
                                .collect(),
                        ),
                    );
                    println!("{}", JsonValue::Object(obj).to_canonical_json());
                } else if summary.failures.is_empty() {
                    eprintln!(
                        "check-deps: verified {} pinned fixture files and {} cases cleanly",
                        summary.total_files_pinned, summary.total_cases
                    );
                } else {
                    for f in &summary.failures {
                        eprintln!("check-deps: fixture FAIL: {f}");
                    }
                }
                if summary.failures.is_empty() {
                    ExitCode::SUCCESS
                } else {
                    ExitCode::from(1)
                }
            }
            Err(e) => {
                eprintln!("check-deps: fixture verification error: {e}");
                ExitCode::from(1)
            }
        };
    }

    let deny_src = match fs::read_to_string(&cfg.deny_path) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("check-deps: failed to read {}: {e}", cfg.deny_path.display());
            return ExitCode::from(1);
        }
    };
    let deny_policy = match parse_deny_toml(&deny_src) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("check-deps: failed to parse {}: {e}", cfg.deny_path.display());
            return ExitCode::from(1);
        }
    };

    let mut pre_diagnostics = Vec::new();
    validate_deny_policy_baseline(&deny_policy, &mut pre_diagnostics);

    let profiles_src = match fs::read_to_string(&cfg.profiles_path) {
        Ok(s) => s,
        Err(e) => {
            eprintln!(
                "check-deps: failed to read {}: {e}",
                cfg.profiles_path.display()
            );
            return ExitCode::from(1);
        }
    };
    let profiles_manifest = match parse_build_profiles_toml(&profiles_src) {
        Ok(m) => m,
        Err(e) => {
            eprintln!(
                "check-deps: failed to parse {}: {e}",
                cfg.profiles_path.display()
            );
            return ExitCode::from(1);
        }
    };

    if cfg.live_profiles || (cfg.profile_id.is_some() && cfg.metadata_path.is_none()) {
        return live::run(&cfg, &profiles_manifest, &deny_policy, pre_diagnostics);
    }

    let selected_profile = if let Some(pid) = &cfg.profile_id {
        match profiles_manifest.profiles.get(pid) {
            Some(p) => {
                let mut cloned = p.clone();
                if let Some(triple) = &cfg.target_override {
                    cloned.target_triple = triple.clone();
                }
                Some(cloned)
            }
            None => {
                eprintln!(
                    "check-deps: profile '{pid}' not found in {}",
                    cfg.profiles_path.display()
                );
                return ExitCode::from(1);
            }
        }
    } else {
        None
    };

    let is_live_workspace = cfg.metadata_path.is_none();
    let meta = if let Some(mp) = &cfg.metadata_path {
        let src = match fs::read_to_string(mp) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("check-deps: failed to read metadata {}: {e}", mp.display());
                return ExitCode::from(1);
            }
        };
        let froot = cfg.fixture_root.as_deref().or_else(|| mp.parent());
        match parse_cargo_metadata_json(&src, froot) {
            Ok(m) => m,
            Err(e) => {
                eprintln!("check-deps: failed to parse metadata {}: {e}", mp.display());
                return ExitCode::from(1);
            }
        }
    } else {
        match invoke_live_cargo_metadata(&live_workspace_platforms(
            &deny_policy,
            &profiles_manifest,
        )) {
            Ok(m) => m,
            Err(e) => {
                eprintln!("check-deps: live cargo metadata failed: {e}");
                return ExitCode::from(1);
            }
        }
    };

    // Treat ANY Cargo.lock read or parse error as a hard failure (4.7).
    let (lock_checksums, lock_digest) = if let Some(lp) = &cfg.lock_path {
        match load_cargo_lock(lp) {
            Ok((cs, dig)) => (cs, Some(dig)),
            Err(e) => {
                eprintln!("check-deps: {e}");
                return ExitCode::from(1);
            }
        }
    } else if is_live_workspace && Path::new("Cargo.lock").exists() {
        match load_cargo_lock(Path::new("Cargo.lock")) {
            Ok((cs, dig)) => (cs, Some(dig)),
            Err(e) => {
                eprintln!("check-deps: {e}");
                return ExitCode::from(1);
            }
        }
    } else {
        (BTreeMap::new(), None)
    };

    let receipt = if let Some(rp) = &cfg.receipt_path {
        let src = match fs::read_to_string(rp) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("check-deps: failed to read receipt {}: {e}", rp.display());
                return ExitCode::from(1);
            }
        };
        match parse_profile_receipt_json(&src) {
            Ok(r) => Some(r),
            Err(e) => {
                eprintln!("check-deps: failed to parse receipt {}: {e}", rp.display());
                return ExitCode::from(1);
            }
        }
    } else {
        None
    };

    let extra_layers = load_budget_layers(Path::new("registries/budgets.toml"));
    let require_pair = cfg.require_m0_pair || (is_live_workspace && cfg.profile_id.is_none());

    let mut report = evaluate_profile_deps(
        &meta,
        &EvalOptions {
            profile: selected_profile.as_ref(),
            profiles_manifest: Some(&profiles_manifest),
            require_m0_pair: require_pair,
            workspace_union_flag: cfg.workspace_union,
            satellite_mode: cfg.satellite,
            lock_checksums: &lock_checksums,
            lock_digest,
            receipt: receipt.as_ref(),
            deny_policy: &deny_policy,
            extra_layers: &extra_layers,
            allow_missing_runtime: is_live_workspace && selected_profile.is_none(),
        },
    );

    // Prepend baseline deny.toml diagnostics.
    pre_diagnostics.append(&mut report.diagnostics);
    report.diagnostics = pre_diagnostics;

    // Check raw manifests if explicitly provided or on live workspace.
    let ws_root_path = if meta.workspace_root.is_empty() {
        None
    } else {
        Some(PathBuf::from(&meta.workspace_root))
    };
    if !cfg.raw_manifests.is_empty() {
        for mp in &cfg.raw_manifests {
            let checked = if is_live_workspace {
                crate::rust_scan::resolve_contained_path(ws_root_path.as_deref().unwrap_or_else(|| Path::new(".")), mp)
            } else {
                Ok(mp.clone())
            };
            match checked.and_then(|path| fs::read_to_string(path).map_err(|e| e.to_string())) {
                Ok(src) => check_raw_manifest_sources(
                    &src,
                    &mp.to_string_lossy(),
                    ws_root_path.as_deref(),
                    Some(mp.as_path()),
                    cfg.profile_id.as_deref(),
                    &mut report.diagnostics,
                ),
                Err(e) => report.diagnostics.push(CheckDiagnostic {
                    code: "manifest_read_error".to_string(),
                    refusal_code: None,
                    profile: cfg.profile_id.clone(),
                    process: None,
                    package: Some(mp.to_string_lossy().to_string()),
                    detail: format!("failed to read {}: {e}", mp.display()),
                }),
            }
        }
    } else if is_live_workspace {
        let ws_root = ws_root_path.as_deref().unwrap_or_else(|| Path::new("."));
        let member_manifests: Vec<(&str, &Path)> = meta
            .packages
            .values()
            .filter(|pkg| meta.workspace_members.contains(&pkg.id) && !pkg.manifest_path.is_empty())
            .map(|pkg| (pkg.name.as_str(), Path::new(pkg.manifest_path.as_str())))
            .collect();
        scan_workspace_raw_manifests(
            ws_root,
            &member_manifests,
            cfg.profile_id.as_deref(),
            &mut report.diagnostics,
        );
    }

    // L-3 first-party `#![feature]` and `unsafe` scan.
    let live_crates = Path::new("crates");
    let scan_root = cfg.source_root.as_deref().or_else(|| {
        (is_live_workspace && !matches!(fs::symlink_metadata(live_crates),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound)).then_some(live_crates)
    });
    if let Some(src_root) = scan_root {
        scan_first_party_l3_dir(
            src_root,
            Some(cfg.adr_dir.as_path()),
            cfg.profile_id.as_deref(),
            &mut report.diagnostics,
        );
    }

    if cfg.json_output {
        println!("{}", report.to_json_value().to_canonical_json());
    } else if report.passed() {
        eprintln!(
            "check-deps: PASS (profile={}, packages={}, resolved_graph_digest={})",
            report.profile_id,
            report.normalized_inventory.len(),
            report.resolved_graph_digest
        );
    } else {
        eprintln!(
            "check-deps: FAIL (profile={}, exit={}, refusals={:?}, diagnostics={})",
            report.profile_id,
            report.exit_code(),
            report.refusal_codes,
            report.diagnostics.len()
        );
        for d in &report.diagnostics {
            eprintln!("  [{}] {}", d.code, d.detail);
        }
    }

    ExitCode::from(report.exit_code())
}

/// The platforms the bare live workspace check resolves its graph for (BD-950, owner decision 2026-12-26,
/// `docs/delivery/decisions/odr_bd950_chrono_and_shipped_targets_20261226_01.md`): deny.toml's `[graph].targets`,
/// which cargo-deny checks, and every BuildProfile's `target_triple`, so that narrowing deny.toml cannot drop a
/// profile's platform. Sorted and unique. Empty means every platform's edges count, as before.
pub fn live_workspace_platforms(
    policy: &DenyPolicy,
    profiles: &BuildProfilesManifest,
) -> Vec<String> {
    let mut platforms: BTreeSet<String> = policy.graph_targets.iter().cloned().collect();
    platforms.extend(profiles.profiles.values().map(|p| p.target_triple.clone()));
    platforms.into_iter().collect()
}

fn invoke_live_cargo_metadata(platforms: &[String]) -> Result<CargoMetadata, String> {
    let mut command = Command::new("cargo");
    command.args(["metadata", "--format-version", "1", "--offline"]);
    for triple in platforms {
        command.args(["--filter-platform", triple.as_str()]);
    }
    let output = timed_output(
        &mut command,
        CARGO_METADATA_OFFLINE_TIMEOUT,
        ProcessIo::Capture,
    )
    .map_err(|e| format!("failed to execute `cargo metadata`: {e}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!(
            "`cargo metadata` exited with {}: {}",
            output.status,
            stderr.trim()
        ));
    }
    let stdout = String::from_utf8(output.stdout)
        .map_err(|e| format!("non-UTF-8 output from `cargo metadata`: {e}"))?;
    parse_cargo_metadata_json(&stdout, None)
}

// ============================================================================
// Unit, Property, Metamorphic, Negative, Refusal, and Golden Fixture Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    fn repo_root() -> PathBuf {
        // Cargo executes xtask unit tests with CARGO_MANIFEST_DIR = <repo>/xtask.
        let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        manifest_dir
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or(manifest_dir)
    }

    fn load_repo_deny_policy() -> DenyPolicy {
        let path = repo_root().join("deny.toml");
        let src = fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("failed to read {}: {e}", path.display()));
        parse_deny_toml(&src).expect("repo deny.toml must parse cleanly")
    }

    fn load_repo_build_profiles() -> BuildProfilesManifest {
        let path = repo_root().join("registries/build_profiles.toml");
        let src = fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("failed to read {}: {e}", path.display()));
        parse_build_profiles_toml(&src).expect("repo build_profiles.toml must parse cleanly")
    }

    #[test]
    fn resolved_metadata_requires_unique_and_complete_graph_ids() {
        let snapshot = |members: &str, packages: &str, nodes: &str| {
            format!(r#"{{"workspace_members":[{members}],"packages":[{packages}],"resolve":{{"root":"a","nodes":[{nodes}]}}}}"#)
        };
        let a = r#"{"id":"a","name":"a","version":"1.0.0"}"#;
        let b = r#"{"id":"b","name":"b","version":"1.0.0"}"#;
        let packages = format!("{a},{b}");
        let a_node = r#"{"id":"a","dependencies":["b"]}"#;
        let nodes = format!(r#"{a_node},{{"id":"b"}}"#);
        assert!(parse_cargo_metadata_json(&snapshot(r#""a""#, &packages, &nodes), None).is_ok());
        for (raw, expected) in [
            (snapshot(r#""a""#, a, a_node), "`b` missing from packages"),
            (snapshot(r#""a""#, &packages, a_node), "`b` missing from resolve.nodes"),
            (snapshot(r#""a","c""#, &packages, &nodes), "`c` missing from packages"),
            (snapshot(r#""a""#, &packages, &format!(r#"{nodes},{{"id":"c"}}"#)), "`c` missing from packages"),
            (snapshot(r#""a""#, &format!("{packages},{a}"), &nodes), "duplicate cargo metadata package"),
            (snapshot(r#""a""#, &packages, &format!("{nodes},{a_node}")), "duplicate cargo metadata resolve node"),
        ] {
            let error = parse_cargo_metadata_json(&raw, None).unwrap_err();
            assert!(error.contains(expected), "{error}");
        }
    }

    #[test]
    fn resolved_metadata_rejects_disagreeing_dependency_lists() {
        let snapshot = |edges: &str| format!(concat!(
            r#"{{"workspace_members":["a"],"packages":[{{"id":"a","name":"a","version":"1.0.0"}},"#,
            r#"{{"id":"b","name":"b","version":"1.0.0"}}],"resolve":{{"root":"a","nodes":[{{"id":"a",{}}},{{"id":"b"}}]}}}}"#,
        ), edges);
        for edges in [
            r#""dependencies":["b"]"#,
            r#""deps":[{"pkg":"b","name":"b"}]"#,
            r#""dependencies":["b"],"deps":[{"pkg":"b","name":"b"}]"#,
        ] {
            let meta = parse_cargo_metadata_json(&snapshot(edges), None).unwrap();
            assert_eq!(meta.resolve_nodes["a"].deps[0].pkg_id, "b");
        }
        for (edges, diagnostic) in [
            (r#""dependencies":["b"],"deps":[]"#, "disagreeing dependency IDs"),
            (r#""dependencies":[],"deps":[{"pkg":"b","name":"b"}]"#, "disagreeing dependency IDs"),
            (r#""dependencies":["b"],"deps":null"#, "invalid deps array"),
            (r#""dependencies":null,"deps":[]"#, "invalid dependencies array"),
            (r#""dependencies":[false],"deps":[]"#, "invalid dependency ID"),
        ] {
            let error = parse_cargo_metadata_json(&snapshot(edges), None).unwrap_err();
            assert!(error.contains(diagnostic), "{edges}: {error}");
        }
    }

    #[test]
    fn dependency_report_with_no_resolved_graph_refuses_digest() {
        let deny = load_repo_deny_policy();
        let profiles = load_repo_build_profiles();
        let opts = EvalOptions {
            profile: profiles.profiles.get("m0"),
            profiles_manifest: Some(&profiles),
            require_m0_pair: true,
            workspace_union_flag: false,
            satellite_mode: false,
            lock_checksums: &BTreeMap::new(),
            lock_digest: None,
            receipt: None,
            deny_policy: &deny,
            extra_layers: &BTreeMap::new(),
            allow_missing_runtime: false,
        };
        let mut meta = mk_m0_clean_metadata(true);
        let clean = evaluate_profile_deps(&meta, &opts);
        assert!(clean.passed(), "{:?}", clean.diagnostics);
        assert!(!clean.resolved_graph_digest.is_empty());
        let mut partial = meta.clone();
        let cli = partial.profile_package_id("fpline-cli").unwrap().to_owned();
        partial.packages.remove(&cli);
        partial.workspace_members.remove(&cli);
        partial.resolve_nodes.remove(&cli);
        let refused = evaluate_profile_deps(&partial, &opts);
        assert!(refused.diagnostics.iter().any(|d| {
            d.code == "missing_profile_binary_package" && d.package.as_deref() == Some("fpline-cli")
        }));
        assert_eq!(refused.to_json_value().get("resolved_graph_digest"), Some(&JsonValue::Null));

        meta.resolve_nodes.clear();
        let refused = evaluate_profile_deps(&meta, &opts);
        assert!(!refused.passed());
        assert_eq!(refused.diagnostics[0].code, "incomplete_resolved_graph");
        assert_eq!(refused.to_json_value().get("resolved_graph_digest"), Some(&JsonValue::Null));
    }

    fn mk_pkg(
        id: &str,
        name: &str,
        version: &str,
        source: Option<&str>,
        checksum: Option<&str>,
        licensing: (Option<&str>, Option<&str>),
        manifest_path: &str,
    ) -> MetaPackage {
        let (license, license_file) = licensing;
        MetaPackage {
            id: id.to_string(),
            name: name.to_string(),
            version: version.to_string(),
            source: source.map(ToOwned::to_owned),
            checksum: checksum.map(ToOwned::to_owned),
            license: license.map(ToOwned::to_owned),
            license_file: license_file.map(ToOwned::to_owned),
            manifest_path: manifest_path.to_string(),
            links: None,
            has_build_script: false,
            bin_targets: Vec::new(),
            dependencies: Vec::new(),
            declared_features: BTreeMap::new(),
        }
    }

    fn mk_m0_clean_metadata(include_fsqlite: bool) -> CargoMetadata {
        let ws_root = repo_root().to_string_lossy().to_string();
        let license_abs = repo_root().join("LICENSE").to_string_lossy().to_string();

        let svc_id = "path+file:///ws/crates/fpline-service#fpline-service@0.0.1";
        let cli_id = "path+file:///ws/crates/fpline-cli#fpline-cli@0.0.1";
        let rt_id = "path+file:///ws/crates/fpline-runtime#fpline-runtime@0.0.1";
        let proj_id = "path+file:///ws/crates/fpline-projection#fpline-projection@0.0.1";
        let as_id = "registry+https://github.com/rust-lang/crates.io-index#asupersync@0.7.0";
        let fsql_src = "git+https://github.com/Dicklesworthstone/frankensqlite?rev=2fd94f0f70000000000000000000000000000001#2fd94f0f70000000000000000000000000000001";
        let fsql_id = "git+https://github.com/Dicklesworthstone/frankensqlite?rev=2fd94f0f70000000000000000000000000000001#fsqlite@0.5.1";

        let mut packages = BTreeMap::new();
        let mut ws_members = BTreeSet::new();
        for id in [svc_id, cli_id, rt_id, proj_id] {
            ws_members.insert(id.to_string());
        }

        let mut svc = mk_pkg(
            svc_id,
            "fpline-service",
            "0.0.1",
            None,
            None,
            (None, Some(&license_abs)),
            &format!("{ws_root}/crates/fpline-service/Cargo.toml"),
        );
        svc.bin_targets.push("fplined".to_string());
        packages.insert(svc_id.to_string(), svc);

        let mut cli = mk_pkg(
            cli_id,
            "fpline-cli",
            "0.0.1",
            None,
            None,
            (None, Some(&license_abs)),
            &format!("{ws_root}/crates/fpline-cli/Cargo.toml"),
        );
        cli.bin_targets.push("fpline".to_string());
        packages.insert(cli_id.to_string(), cli);

        packages.insert(
            rt_id.to_string(),
            mk_pkg(
                rt_id,
                "fpline-runtime",
                "0.0.1",
                None,
                None,
                (None, Some(&license_abs)),
                &format!("{ws_root}/crates/fpline-runtime/Cargo.toml"),
            ),
        );
        packages.insert(
            proj_id.to_string(),
            mk_pkg(
                proj_id,
                "fpline-projection",
                "0.0.1",
                None,
                None,
                (None, Some(&license_abs)),
                &format!("{ws_root}/crates/fpline-projection/Cargo.toml"),
            ),
        );
        packages.insert(
            as_id.to_string(),
            mk_pkg(
                as_id,
                "asupersync",
                "0.7.0",
                Some("registry+https://github.com/rust-lang/crates.io-index"),
                Some(FD_AS_00_CHECKSUM),
                (None, Some(&license_abs)),
                "/virtual/asupersync/Cargo.toml",
            ),
        );

        let mut nodes = BTreeMap::new();
        let svc_feats = if include_fsqlite {
            vec!["m0".to_string(), "projection-fsqlite".to_string()]
        } else {
            vec!["m0".to_string(), "projection-segments".to_string()]
        };
        let proj_feats = if include_fsqlite {
            vec!["fsqlite".to_string()]
        } else {
            vec!["segments-only".to_string()]
        };

        nodes.insert(
            svc_id.to_string(),
            ResolveNode {
                id: svc_id.to_string(),
                features: svc_feats,
                deps: vec![
                    ResolveEdge {
                        pkg_id: rt_id.to_string(),
                        name: "fpline_runtime".to_string(),
                        kinds: vec![None],
                    },
                    ResolveEdge {
                        pkg_id: proj_id.to_string(),
                        name: "fpline_projection".to_string(),
                        kinds: vec![None],
                    },
                ],
            },
        );
        nodes.insert(
            cli_id.to_string(),
            ResolveNode {
                id: cli_id.to_string(),
                features: vec!["m0".to_string()],
                deps: vec![ResolveEdge {
                    pkg_id: rt_id.to_string(),
                    name: "fpline_runtime".to_string(),
                    kinds: vec![None],
                }],
            },
        );
        nodes.insert(
            rt_id.to_string(),
            ResolveNode {
                id: rt_id.to_string(),
                features: vec!["m0".to_string()],
                deps: vec![ResolveEdge {
                    pkg_id: as_id.to_string(),
                    name: "asupersync".to_string(),
                    kinds: vec![None],
                }],
            },
        );

        let mut proj_deps = vec![ResolveEdge {
            pkg_id: rt_id.to_string(),
            name: "fpline_runtime".to_string(),
            kinds: vec![None],
        }];
        if include_fsqlite {
            packages.insert(
                fsql_id.to_string(),
                mk_pkg(
                    fsql_id,
                    "fsqlite",
                    "0.5.1",
                    Some(fsql_src),
                    None,
                    (None, Some(&license_abs)),
                    "/virtual/fsqlite/Cargo.toml",
                ),
            );
            proj_deps.push(ResolveEdge {
                pkg_id: fsql_id.to_string(),
                name: "fsqlite".to_string(),
                kinds: vec![None],
            });
            nodes.insert(
                fsql_id.to_string(),
                ResolveNode {
                    id: fsql_id.to_string(),
                    features: vec![],
                    deps: vec![ResolveEdge {
                        pkg_id: as_id.to_string(),
                        name: "asupersync".to_string(),
                        kinds: vec![None],
                    }],
                },
            );
        }
        nodes.insert(
            proj_id.to_string(),
            ResolveNode {
                id: proj_id.to_string(),
                features: proj_feats,
                deps: proj_deps,
            },
        );
        nodes.insert(
            as_id.to_string(),
            ResolveNode {
                id: as_id.to_string(),
                features: vec!["runtime-core".to_string()],
                deps: vec![],
            },
        );

        CargoMetadata {
            workspace_root: ws_root,
            workspace_members: ws_members,
            packages,
            resolve_root: None,
            resolve_nodes: nodes,
        }
    }

    fn assert_exact_diagnostics(report: &CheckReport, expected: &[&str]) {
        let obs: BTreeSet<&str> = report.diagnostics.iter().map(|d| d.code.as_str()).collect();
        let exp: BTreeSet<&str> = expected.iter().copied().collect();
        assert_eq!(
            obs, exp,
            "exact diagnostic set mismatch (expected={exp:?}, observed={obs:?}, full={:?})",
            report.diagnostics
        );
    }

    fn assert_exact_diag_vec(diags: &[CheckDiagnostic], expected: &[&str]) {
        let obs: BTreeSet<&str> = diags.iter().map(|d| d.code.as_str()).collect();
        let exp: BTreeSet<&str> = expected.iter().copied().collect();
        assert_eq!(
            obs, exp,
            "exact diagnostic vec mismatch (expected={exp:?}, observed={obs:?}, full={diags:?})"
        );
    }

    fn assert_exact_refusals(report: &CheckReport, expected: &[&str]) {
        let obs: BTreeSet<&str> = report.refusal_codes.iter().map(String::as_str).collect();
        let exp: BTreeSet<&str> = expected.iter().copied().collect();
        assert_eq!(
            obs, exp,
            "exact refusal set mismatch (expected={exp:?}, observed={obs:?})"
        );
    }

    // ------------------------------------------------------------------------
    // Repo LICENSE BLAKE3 pin check (BLAKE3 reference vectors live in crate::hash)
    // ------------------------------------------------------------------------

    #[test]
    fn rider_license_blake3_matches_repo_license() {
        let license_bytes = fs::read(repo_root().join("LICENSE")).expect("LICENSE exists");
        assert_eq!(blake3_hex(&license_bytes), RIDER_FULL_LICENSE_BLAKE3);
    }

    // ------------------------------------------------------------------------
    // BD-004 named unit tests (exact diagnostic sets throughout, 4.7)
    // ------------------------------------------------------------------------

    #[test]
    fn floating_source() {
        for (label, dep_line) in [
            (
                "branch",
                r#"fsqlite = { git = "https://github.com/Dicklesworthstone/frankensqlite", branch = "main" }"#,
            ),
            (
                "tag",
                r#"fsqlite = { git = "https://github.com/Dicklesworthstone/frankensqlite", tag = "v0.5.1" }"#,
            ),
            (
                "bare",
                r#"fsqlite = { git = "https://github.com/Dicklesworthstone/frankensqlite" }"#,
            ),
        ] {
            let mut diags = Vec::new();
            let manifest = format!(
                "[package]\nname = \"fpline-projection\"\nversion = \"0.0.1\"\n\n[dependencies]\n{dep_line}\n"
            );
            check_raw_manifest_sources(
                &manifest,
                "fpline-projection",
                None,
                None,
                Some("m0"),
                &mut diags,
            );
            assert_exact_diag_vec(&diags, &["floating_source"]);
            assert!(
                diags[0].detail.contains("fsqlite"),
                "{label} diagnostic must name fsqlite: {:?}",
                diags[0]
            );
        }

        // Metadata-level isolated required-git-spec negatives on the ALLOWED frankensqlite repo:
        // `?branch=`, `?tag=`, and bare unpinned URL MUST each emit ONLY `floating_source` (4.4).
        let deny = load_repo_deny_policy();
        let pm = load_repo_build_profiles();
        let fsql_id = "git+https://github.com/Dicklesworthstone/frankensqlite?rev=2fd94f0f70000000000000000000000000000001#fsqlite@0.5.1";
        for bad_src in [
            "git+https://github.com/Dicklesworthstone/frankensqlite?branch=main#2fd94f0f70000000000000000000000000000001",
            "git+https://github.com/Dicklesworthstone/frankensqlite?tag=v0.5.1#2fd94f0f70000000000000000000000000000001",
            "git+https://github.com/Dicklesworthstone/frankensqlite#2fd94f0f70000000000000000000000000000001",
        ] {
            let mut meta = mk_m0_clean_metadata(true);
            meta.packages.get_mut(fsql_id).expect("fsqlite pkg").source = Some(bad_src.to_string());
            let report = evaluate_profile_deps(
                &meta,
                &EvalOptions {
                    profile: pm.profiles.get("m0"),
                    profiles_manifest: Some(&pm),
                    require_m0_pair: true,
                    workspace_union_flag: false,
                    satellite_mode: false,
                    lock_checksums: &BTreeMap::new(),
                    lock_digest: None,
                    receipt: None,
                    deny_policy: &deny,
                    extra_layers: &BTreeMap::new(),
                    allow_missing_runtime: false,
                },
            );
            assert!(!report.passed());
            assert_exact_diagnostics(&report, &["floating_source"]);
            assert_exact_refusals(&report, &[]);
        }
    }

    #[test]
    fn raw_manifest_unresolved_parent_segments_cannot_escape_workspace() {
        let root = std::env::temp_dir().join(format!("fpline-deps-unresolved-path-{}", std::process::id()));
        fs::create_dir_all(root.join("crates/existing")).unwrap();
        fs::write(root.join("Cargo.toml"), r#"
[workspace]
members = []

[workspace.dependencies]
escaping = { path = "crates/missing/../../../sibling" }
missing_inside = { path = "crates/missing/inside" }
existing_inside = { path = "crates/existing/../existing" }
"#).unwrap();

        let mut diagnostics = Vec::new();
        scan_workspace_raw_manifests(&root, &[], None, &mut diagnostics);
        assert_exact_diag_vec(&diagnostics, &["local_sibling_path"]);
        assert_eq!(diagnostics[0].package.as_deref(), Some("escaping"));
    }

    #[test]
    fn local_sibling_path() {
        let mut diags = Vec::new();
        let manifest = r#"
[package]
name = "fpline-runtime"
version = "0.0.1"

[dependencies]
asupersync = { path = "../asupersync" }
"#;
        check_raw_manifest_sources(manifest, "fpline-runtime", None, None, Some("m0"), &mut diags);
        assert_exact_diag_vec(&diags, &["local_sibling_path"]);

        // Also test metadata-level local sibling path outside workspace_root.
        let mut meta = mk_m0_clean_metadata(false);
        let sib_id = "path+file:///outside/asupersync#asupersync@0.7.0";
        meta.packages.insert(
            sib_id.to_string(),
            mk_pkg(
                sib_id,
                "asupersync",
                "0.7.0",
                None,
                None,
                (Some("MIT"), None),
                "/outside/asupersync/Cargo.toml",
            ),
        );
        meta.resolve_nodes.insert(
            sib_id.to_string(),
            ResolveNode {
                id: sib_id.to_string(),
                features: vec![],
                deps: vec![],
            },
        );
        let rt_id = "path+file:///ws/crates/fpline-runtime#fpline-runtime@0.0.1";
        meta.resolve_nodes.get_mut(rt_id).expect("rt node").deps = vec![ResolveEdge {
            pkg_id: sib_id.to_string(),
            name: "asupersync".to_string(),
            kinds: vec![None],
        }];
        let deny = load_repo_deny_policy();
        let pm = load_repo_build_profiles();
        let report = evaluate_profile_deps(
            &meta,
            &EvalOptions {
                profile: pm.profiles.get("m0-kill-fsql"),
                profiles_manifest: Some(&pm),
                require_m0_pair: true,
                workspace_union_flag: false,
                satellite_mode: false,
                lock_checksums: &BTreeMap::new(),
                lock_digest: None,
                receipt: None,
                deny_policy: &deny,
                extra_layers: &BTreeMap::new(),
                allow_missing_runtime: false,
            },
        );
        assert!(!report.passed());
        assert_exact_diagnostics(&report, &["local_sibling_path"]);
        assert_exact_refusals(&report, &[]);
    }

    #[test]
    fn runtime_duplicate() {
        let license_abs = repo_root().join("LICENSE").to_string_lossy().to_string();
        let svc_id = "path+file:///ws/crates/fpline-service#fpline-service@0.0.1";
        let pm = load_repo_build_profiles();

        // Case A: Two distinct asupersync semvers from crates.io -> ONLY `second_asupersync_id` + FPLINE-REF-501 (exit 8).
        let mut meta_a = mk_m0_clean_metadata(true);
        let as062_id = "registry+https://github.com/rust-lang/crates.io-index#asupersync@0.6.2";
        meta_a.packages.insert(
            as062_id.to_string(),
            mk_pkg(
                as062_id,
                "asupersync",
                "0.6.2",
                Some("registry+https://github.com/rust-lang/crates.io-index"),
                Some("0000000000000000000000000000000000000000000000000000000000000620"),
                (None, Some(&license_abs)),
                "/virtual/asupersync-0.6.2/Cargo.toml",
            ),
        );
        meta_a.resolve_nodes.insert(
            as062_id.to_string(),
            ResolveNode {
                id: as062_id.to_string(),
                features: vec![],
                deps: vec![],
            },
        );
        meta_a
            .resolve_nodes
            .get_mut(svc_id)
            .expect("svc node")
            .deps
            .push(ResolveEdge {
                pkg_id: as062_id.to_string(),
                name: "asupersync_alt".to_string(),
                kinds: vec![None],
            });
        let deny = load_repo_deny_policy();
        let r_a = evaluate_profile_deps(
            &meta_a,
            &EvalOptions {
                profile: pm.profiles.get("m0"),
                profiles_manifest: Some(&pm),
                require_m0_pair: true,
                workspace_union_flag: false,
                satellite_mode: false,
                lock_checksums: &BTreeMap::new(),
                lock_digest: None,
                receipt: None,
                deny_policy: &deny,
                extra_layers: &BTreeMap::new(),
                allow_missing_runtime: false,
            },
        );
        assert!(!r_a.passed());
        assert_eq!(r_a.exit_code(), 8, "FPLINE-REF-501 must exit 8");
        assert_exact_refusals(&r_a, &[REFUSAL_SECOND_ASUPERSYNC_ID]);
        assert_exact_diagnostics(&r_a, &["second_asupersync_id"]);

        // Case B: Exact same semver 0.7.0 from crates.io + allowed pinned git rev -> ONLY `second_asupersync_id` + FPLINE-REF-501.
        let mut meta_b = mk_m0_clean_metadata(true);
        let as_git_src = "git+https://github.com/Dicklesworthstone/frankensqlite?rev=9c64d5d890000000000000000000000000000000#9c64d5d890000000000000000000000000000000";
        let as_git_id = "git+https://github.com/Dicklesworthstone/frankensqlite?rev=9c64d5d890000000000000000000000000000000#asupersync@0.7.0";
        meta_b.packages.insert(
            as_git_id.to_string(),
            mk_pkg(
                as_git_id,
                "asupersync",
                "0.7.0",
                Some(as_git_src),
                None,
                (None, Some(&license_abs)),
                "/virtual/asupersync-git/Cargo.toml",
            ),
        );
        meta_b.resolve_nodes.insert(
            as_git_id.to_string(),
            ResolveNode {
                id: as_git_id.to_string(),
                features: vec![],
                deps: vec![],
            },
        );
        meta_b
            .resolve_nodes
            .get_mut(svc_id)
            .expect("svc node")
            .deps
            .push(ResolveEdge {
                pkg_id: as_git_id.to_string(),
                name: "asupersync_alt".to_string(),
                kinds: vec![None],
            });
        let r_b = evaluate_profile_deps(
            &meta_b,
            &EvalOptions {
                profile: pm.profiles.get("m0"),
                profiles_manifest: Some(&pm),
                require_m0_pair: true,
                workspace_union_flag: false,
                satellite_mode: false,
                lock_checksums: &BTreeMap::new(),
                lock_digest: None,
                receipt: None,
                deny_policy: &deny,
                extra_layers: &BTreeMap::new(),
                allow_missing_runtime: false,
            },
        );
        assert!(!r_b.passed());
        assert_eq!(r_b.exit_code(), 8);
        assert_exact_refusals(&r_b, &[REFUSAL_SECOND_ASUPERSYNC_ID]);
        assert_exact_diagnostics(&r_b, &["second_asupersync_id"]);
    }

    #[test]
    fn rand_is_admitted_only_under_its_foundation_wrappers() {
        // BD-950, owner decision 2026-12-25: rand passes where every dependent is a foundation wrapper (nkeys
        // inside asupersync, fsqlite-*), and is refused wherever anything else depends on it.
        let deny = load_repo_deny_policy();
        let pm = load_repo_build_profiles();
        let reg = "registry+https://github.com/rust-lang/crates.io-index";
        let as_id = "registry+https://github.com/rust-lang/crates.io-index#asupersync@0.7.0";
        let svc_id = "path+file:///ws/crates/fpline-service#fpline-service@0.0.1";
        let nk_id = "registry+https://github.com/rust-lang/crates.io-index#nkeys@0.5.0";
        let rd_id = "registry+https://github.com/rust-lang/crates.io-index#rand@0.10.4";
        let helper_id = "registry+https://github.com/rust-lang/crates.io-index#rand-helper@1.0.0";
        let edge = |to: &str, name: &str| ResolveEdge { pkg_id: to.to_string(), name: name.to_string(), kinds: vec![None] };
        let graph = |extra: &[(&str, &str, &str)]| {
            let mut meta = mk_m0_clean_metadata(false);
            for (id, name, version) in [(nk_id, "nkeys", "0.5.0"), (rd_id, "rand", "0.10.4"), (helper_id, "rand-helper", "1.0.0")] {
                let manifest = format!("/virtual/{name}/Cargo.toml");
                meta.packages.insert(
                    id.to_string(),
                    mk_pkg(id, name, version, Some(reg), None, (Some("MIT OR Apache-2.0"), None), &manifest),
                );
                meta.resolve_nodes.insert(id.to_string(), ResolveNode { id: id.to_string(), features: vec![], deps: vec![] });
            }
            meta.resolve_nodes.get_mut(as_id).expect("asupersync node").deps.push(edge(nk_id, "nkeys"));
            meta.resolve_nodes.get_mut(nk_id).expect("nkeys node").deps.push(edge(rd_id, "rand"));
            for &(from, to, name) in extra {
                meta.resolve_nodes.get_mut(from).expect("edge source").deps.push(edge(to, name));
            }
            evaluate_profile_deps(
                &meta,
                &EvalOptions {
                    profile: pm.profiles.get("m0-kill-fsql"),
                    profiles_manifest: Some(&pm),
                    require_m0_pair: true,
                    workspace_union_flag: false,
                    satellite_mode: false,
                    lock_checksums: &BTreeMap::new(),
                    lock_digest: None,
                    receipt: None,
                    deny_policy: &deny,
                    extra_layers: &BTreeMap::new(),
                    allow_missing_runtime: false,
                },
            )
        };
        let banned = |r: &CheckReport| -> Vec<String> {
            let names: BTreeSet<String> = r
                .diagnostics
                .iter()
                .filter(|d| d.code == "l4_banned_crate")
                .filter_map(|d| d.package.clone())
                .collect();
            names.into_iter().collect()
        };

        // asupersync -> nkeys -> rand: clean.
        let wrapped = graph(&[]);
        assert_exact_diagnostics(&wrapped, &[]);
        // fpline-service depending on rand directly: rand refused, naming the wrappers.
        let direct = graph(&[(svc_id, rd_id, "rand")]);
        assert_exact_diagnostics(&direct, &["l4_banned_crate"]);
        assert_eq!(banned(&direct), ["rand"]);
        assert!(direct.diagnostics.iter().any(|d| d.detail.contains("BD-950")));
        // rand through a crate that is not a wrapper: refused.
        let helper = graph(&[(svc_id, helper_id, "rand-helper"), (helper_id, rd_id, "rand")]);
        assert_exact_diagnostics(&helper, &["l4_banned_crate"]);
        assert_eq!(banned(&helper), ["rand"]);
        // nkeys from outside asupersync: nkeys refused, while rand under nkeys stays admitted.
        let nkeys = graph(&[(svc_id, nk_id, "nkeys")]);
        assert_exact_diagnostics(&nkeys, &["l4_banned_crate"]);
        assert_eq!(banned(&nkeys), ["nkeys"]);
    }

    #[test]
    fn production_build_edge() {
        let deny = load_repo_deny_policy();
        let pm = load_repo_build_profiles();

        // Case A: direct tokio normal dependency.
        let mut meta_direct = mk_m0_clean_metadata(false);
        let tok_id = "registry+https://github.com/rust-lang/crates.io-index#tokio@1.54.1";
        meta_direct.packages.insert(
            tok_id.to_string(),
            mk_pkg(
                tok_id,
                "tokio",
                "1.54.1",
                Some("registry+https://github.com/rust-lang/crates.io-index"),
                None,
                (Some("MIT"), None),
                "/virtual/tokio/Cargo.toml",
            ),
        );
        meta_direct.resolve_nodes.insert(
            tok_id.to_string(),
            ResolveNode {
                id: tok_id.to_string(),
                features: vec![],
                deps: vec![],
            },
        );
        let svc_id = "path+file:///ws/crates/fpline-service#fpline-service@0.0.1";
        meta_direct
            .resolve_nodes
            .get_mut(svc_id)
            .expect("svc")
            .deps
            .push(ResolveEdge {
                pkg_id: tok_id.to_string(),
                name: "tokio".to_string(),
                kinds: vec![None],
            });
        let r_direct = evaluate_profile_deps(
            &meta_direct,
            &EvalOptions {
                profile: pm.profiles.get("m0-kill-fsql"),
                profiles_manifest: Some(&pm),
                require_m0_pair: true,
                workspace_union_flag: false,
                satellite_mode: false,
                lock_checksums: &BTreeMap::new(),
                lock_digest: None,
                receipt: None,
                deny_policy: &deny,
                extra_layers: &BTreeMap::new(),
                allow_missing_runtime: false,
            },
        );
        assert!(!r_direct.passed());
        assert_exact_diagnostics(&r_direct, &["l4_banned_crate"]);

        // Case B: tokio through a build dependency of a transitive crate.
        let mut meta_build = mk_m0_clean_metadata(false);
        let helper_id = "registry+https://github.com/rust-lang/crates.io-index#some-helper@0.2.0";
        meta_build.packages.insert(
            helper_id.to_string(),
            mk_pkg(
                helper_id,
                "some-helper",
                "0.2.0",
                Some("registry+https://github.com/rust-lang/crates.io-index"),
                None,
                (Some("MIT"), None),
                "/virtual/some-helper/Cargo.toml",
            ),
        );
        meta_build.packages.insert(
            tok_id.to_string(),
            mk_pkg(
                tok_id,
                "tokio",
                "1.54.1",
                Some("registry+https://github.com/rust-lang/crates.io-index"),
                None,
                (Some("MIT"), None),
                "/virtual/tokio/Cargo.toml",
            ),
        );
        meta_build.resolve_nodes.insert(
            tok_id.to_string(),
            ResolveNode {
                id: tok_id.to_string(),
                features: vec![],
                deps: vec![],
            },
        );
        meta_build.resolve_nodes.insert(
            helper_id.to_string(),
            ResolveNode {
                id: helper_id.to_string(),
                features: vec![],
                deps: vec![ResolveEdge {
                    pkg_id: tok_id.to_string(),
                    name: "tokio".to_string(),
                    kinds: vec![Some("build".to_string())],
                }],
            },
        );
        meta_build
            .resolve_nodes
            .get_mut(svc_id)
            .expect("svc")
            .deps
            .push(ResolveEdge {
                pkg_id: helper_id.to_string(),
                name: "some_helper".to_string(),
                kinds: vec![None],
            });
        let r_build = evaluate_profile_deps(
            &meta_build,
            &EvalOptions {
                profile: pm.profiles.get("m0-kill-fsql"),
                profiles_manifest: Some(&pm),
                require_m0_pair: true,
                workspace_union_flag: false,
                satellite_mode: false,
                lock_checksums: &BTreeMap::new(),
                lock_digest: None,
                receipt: None,
                deny_policy: &deny,
                extra_layers: &BTreeMap::new(),
                allow_missing_runtime: false,
            },
        );
        assert!(!r_build.passed());
        assert_exact_diagnostics(&r_build, &["l4_banned_crate"]);
    }

    #[test]
    fn smol_banned() {
        let mut meta = mk_m0_clean_metadata(false);
        let smol_id = "registry+https://github.com/rust-lang/crates.io-index#smol@2.0.0";
        meta.packages.insert(
            smol_id.to_string(),
            mk_pkg(
                smol_id,
                "smol",
                "2.0.0",
                Some("registry+https://github.com/rust-lang/crates.io-index"),
                None,
                (Some("Apache-2.0 OR MIT"), None),
                "/virtual/smol/Cargo.toml",
            ),
        );
        meta.resolve_nodes.insert(
            smol_id.to_string(),
            ResolveNode {
                id: smol_id.to_string(),
                features: vec![],
                deps: vec![],
            },
        );
        let svc_id = "path+file:///ws/crates/fpline-service#fpline-service@0.0.1";
        meta.resolve_nodes
            .get_mut(svc_id)
            .expect("svc")
            .deps
            .push(ResolveEdge {
                pkg_id: smol_id.to_string(),
                name: "smol".to_string(),
                kinds: vec![None],
            });

        let deny = load_repo_deny_policy();
        let pm = load_repo_build_profiles();
        let report = evaluate_profile_deps(
            &meta,
            &EvalOptions {
                profile: pm.profiles.get("m0-kill-fsql"),
                profiles_manifest: Some(&pm),
                require_m0_pair: true,
                workspace_union_flag: false,
                satellite_mode: false,
                lock_checksums: &BTreeMap::new(),
                lock_digest: None,
                receipt: None,
                deny_policy: &deny,
                extra_layers: &BTreeMap::new(),
                allow_missing_runtime: false,
            },
        );
        assert!(!report.passed());
        assert_exact_diagnostics(&report, &["smol_banned"]);
    }

    #[test]
    fn rayon_in_k_or_e() {
        let deny = load_repo_deny_policy();
        let ws_root = repo_root().to_string_lossy().to_string();
        let license_abs = repo_root().join("LICENSE").to_string_lossy().to_string();
        let rayon_id = "registry+https://github.com/rust-lang/crates.io-index#rayon@1.10.0";

        let make_single = |crate_name: &str, layer_profile: &BuildProfile| -> CheckReport {
            let root_id = format!("path+file:///ws/crates/{crate_name}#{crate_name}@0.0.1");
            let mut packages = BTreeMap::new();
            let mut ws_members = BTreeSet::new();
            ws_members.insert(root_id.clone());
            packages.insert(
                root_id.clone(),
                mk_pkg(
                    &root_id,
                    crate_name,
                    "0.0.1",
                    None,
                    None,
                    (None, Some(&license_abs)),
                    &format!("{ws_root}/crates/{crate_name}/Cargo.toml"),
                ),
            );
            packages.insert(
                rayon_id.to_string(),
                mk_pkg(
                    rayon_id,
                    "rayon",
                    "1.10.0",
                    Some("registry+https://github.com/rust-lang/crates.io-index"),
                    None,
                    (Some("MIT OR Apache-2.0"), None),
                    "/virtual/rayon/Cargo.toml",
                ),
            );
            let mut nodes = BTreeMap::new();
            nodes.insert(
                root_id.clone(),
                ResolveNode {
                    id: root_id.clone(),
                    features: vec![],
                    deps: vec![ResolveEdge {
                        pkg_id: rayon_id.to_string(),
                        name: "rayon".to_string(),
                        kinds: vec![None],
                    }],
                },
            );
            nodes.insert(
                rayon_id.to_string(),
                ResolveNode {
                    id: rayon_id.to_string(),
                    features: vec![],
                    deps: vec![],
                },
            );
            let meta = CargoMetadata {
                workspace_root: ws_root.clone(),
                workspace_members: ws_members,
                packages,
                resolve_root: Some(root_id),
                resolve_nodes: nodes,
            };
            evaluate_profile_deps(
                &meta,
                &EvalOptions {
                    profile: Some(layer_profile),
                    profiles_manifest: None,
                    require_m0_pair: false,
                    workspace_union_flag: false,
                    satellite_mode: false,
                    lock_checksums: &BTreeMap::new(),
                    lock_digest: None,
                    receipt: None,
                    deny_policy: &deny,
                    extra_layers: &BTreeMap::new(),
                    allow_missing_runtime: false,
                },
            )
        };

        let mk_prof = |id: &str, pkg: &str, edges: Vec<&str>| {
            let mut proc_map = BTreeMap::new();
            proc_map.insert(
                pkg.to_string(),
                ProcessSpec {
                    os_user: "fpline".to_string(),
                    role: "test".to_string(),
                    package: pkg.to_string(),
                    uses_runtime: false,
                    satellite: false,
                },
            );
            BuildProfile {
                id: id.to_string(),
                binaries: vec![pkg.to_string()],
                features: BTreeMap::new(),
                target_triple: "x86_64-unknown-linux-gnu".to_string(),
                milestone: "M0".to_string(),
                fallbacks: vec![],
                process: proc_map,
                edge_classes_allowed: edges.into_iter().map(ToOwned::to_owned).collect(),
            }
        };

        // K crate (`fpline-claim`) -> rejected.
        let r_k = make_single(
            "fpline-claim",
            &mk_prof("k-test", "fpline-claim", vec!["normal", "build"]),
        );
        assert!(!r_k.passed());
        assert_exact_diagnostics(&r_k, &["rayon_in_k_or_e"]);

        // E crate (`fpline-hydro`) -> rejected.
        let r_e = make_single(
            "fpline-hydro",
            &mk_prof("e-test", "fpline-hydro", vec!["normal", "build"]),
        );
        assert!(!r_e.passed());
        assert_exact_diagnostics(&r_e, &["rayon_in_k_or_e"]);

        // T lab profile (`fpline-lab`) -> allowed.
        let r_t = make_single(
            "fpline-lab",
            &mk_prof("t-lab", "fpline-lab", vec!["normal", "build", "lab-only"]),
        );
        assert!(r_t.passed(), "rayon must be allowed in T lab profile: {:?}", r_t.diagnostics);
        assert_exact_diagnostics(&r_t, &[]);
    }

    #[test]
    fn chrono_direct() {
        let deny = load_repo_deny_policy();
        let ws_root = repo_root().to_string_lossy().to_string();
        let license_abs = repo_root().join("LICENSE").to_string_lossy().to_string();
        let time_id = "path+file:///ws/crates/fpline-time#fpline-time@0.0.1";
        let chrono_id = "registry+https://github.com/rust-lang/crates.io-index#chrono@0.4.38";

        let mut time_pkg = mk_pkg(
            time_id,
            "fpline-time",
            "0.0.1",
            None,
            None,
            (None, Some(&license_abs)),
            &format!("{ws_root}/crates/fpline-time/Cargo.toml"),
        );
        time_pkg.dependencies.push(DirectDep {
            name: "chrono".to_string(),
            kind: None,
            optional: false,
        });

        let mut packages = BTreeMap::new();
        packages.insert(time_id.to_string(), time_pkg);
        packages.insert(
            chrono_id.to_string(),
            mk_pkg(
                chrono_id,
                "chrono",
                "0.4.38",
                Some("registry+https://github.com/rust-lang/crates.io-index"),
                None,
                (Some("MIT OR Apache-2.0"), None),
                "/virtual/chrono/Cargo.toml",
            ),
        );
        let mut nodes = BTreeMap::new();
        nodes.insert(
            time_id.to_string(),
            ResolveNode {
                id: time_id.to_string(),
                features: vec![],
                deps: vec![ResolveEdge {
                    pkg_id: chrono_id.to_string(),
                    name: "chrono".to_string(),
                    kinds: vec![None],
                }],
            },
        );
        nodes.insert(
            chrono_id.to_string(),
            ResolveNode {
                id: chrono_id.to_string(),
                features: vec![],
                deps: vec![],
            },
        );
        let mut ws_members = BTreeSet::new();
        ws_members.insert(time_id.to_string());

        let meta = CargoMetadata {
            workspace_root: ws_root,
            workspace_members: ws_members,
            packages,
            resolve_root: Some(time_id.to_string()),
            resolve_nodes: nodes,
        };
        let report = evaluate_profile_deps(
            &meta,
            &EvalOptions {
                profile: None,
                profiles_manifest: None,
                require_m0_pair: false,
                workspace_union_flag: false,
                satellite_mode: false,
                lock_checksums: &BTreeMap::new(),
                lock_digest: None,
                receipt: None,
                deny_policy: &deny,
                extra_layers: &BTreeMap::new(),
                allow_missing_runtime: true,
            },
        );
        assert!(!report.passed());
        assert_exact_diagnostics(&report, &["chrono_or_time_direct"]);
    }

    #[test]
    fn l3_source_scan_refuses_incomplete_reads() {
        let root = std::env::temp_dir().join(format!("fpline-bd004-l3-io-{}", std::process::id()));
        let crate_dir = root.join("fpline-io-check");
        fs::create_dir_all(&crate_dir).unwrap();
        let source = crate_dir.join("lib.rs");
        fs::write(&source, "pub fn pass() {}\n").unwrap();

        let scan = |path: &Path| {
            let mut diagnostics = Vec::new();
            scan_first_party_l3_dir(path, None, None, &mut diagnostics);
            diagnostics
        };
        assert!(scan(&root).is_empty());
        assert_eq!(scan(&source)[0].code, "l3_source_scan_error");
        fs::write(&source, [0xff]).unwrap();
        let diagnostics = scan(&root);
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].code, "l3_source_scan_error");
        assert!(diagnostics[0].detail.contains("lib.rs"));
    }

    #[cfg(unix)]
    #[test]
    fn manifest_and_dependency_paths_must_resolve_in_the_workspace() {
        use std::os::unix::fs::symlink;
        let tmp = std::env::temp_dir().join(format!("fpline-deps-path-root-{}", std::process::id()));
        let root = tmp.join("workspace");
        let stored = root.join("stored");
        let external = tmp.join("other");
        for dir in [&stored, &external] {
            fs::create_dir_all(dir).unwrap();
            fs::write(dir.join("Cargo.toml"), "[package]\nname = \"fixture\"\n").unwrap();
        }
        fs::write(root.join("Cargo.toml"), "[workspace]\nmembers = []\n").unwrap();
        let good = root.join("good");
        let other = root.join("other");
        symlink(&stored, &good).unwrap();
        symlink(&external, &other).unwrap();
        let mut diagnostics = Vec::new();
        let good_manifest = good.join("Cargo.toml");
        scan_workspace_raw_manifests(&root, &[("good", &good_manifest)], None, &mut diagnostics);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let other_manifest = other.join("Cargo.toml");
        scan_workspace_raw_manifests(&root, &[("other", &other_manifest)], None, &mut diagnostics);
        assert!(diagnostics.iter().any(|d| d.code == "manifest_read_error" && d.detail.contains("outside")));
        let root_manifest = root.join("Cargo.toml");
        assert!(!path_escapes_workspace("good", Some(&root_manifest), Some(&root)));
        assert!(path_escapes_workspace("other", Some(&root_manifest), Some(&root)));
    }

    #[test]
    fn unsafe_first_party() {
        let src_with_unsafe = r#"
pub fn convert_raw(ptr: *const u64) -> u64 {
    unsafe { *ptr }
}
"#;
        let findings = scan_first_party_l3_source(
            "fpline-units",
            "crates/fpline-units/src/lib.rs",
            src_with_unsafe,
            &[],
        );
        assert_eq!(findings.len(), 1);
        assert_eq!(findings[0].kind, "unsafe_code");
        assert_eq!(findings[0].item_name.as_deref(), Some("convert_raw"));

        // With an Accepted ADR carrying all required structural fields -> admitted.
        let adr = "# ADR-L3-01\n- **Status:** Accepted\n- **Crate:** fpline-units\n- **Function:** convert_raw\n- **Proof Test:** units_convert_raw_miri\n".to_string();
        let findings_with_adr = scan_first_party_l3_source(
            "fpline-units",
            "crates/fpline-units/src/lib.rs",
            src_with_unsafe,
            &[adr],
        );
        assert!(findings_with_adr.is_empty());

        // `#![feature(...)]` without ADR -> rejected.
        let src_with_feature = "#![feature(generic_const_exprs)]\npub fn f() {}\n";
        let feat_findings = scan_first_party_l3_source(
            "fpline-units",
            "crates/fpline-units/src/lib.rs",
            src_with_feature,
            &[],
        );
        assert_eq!(feat_findings.len(), 1);
        assert_eq!(feat_findings[0].kind, "feature_attr");
        assert_eq!(feat_findings[0].item_name.as_deref(), Some("generic_const_exprs"));

        // `#![forbid(unsafe_code)]`, comments, and strings mentioning `unsafe` -> clean.
        let clean_src = r##"
#![forbid(unsafe_code)]
// Never write unsafe { ... } or #![feature(foo)] in fpline-units!
/* nested /* unsafe fn nope() */ comment */
pub const MSG: &str = "unsafe { #![feature(bar)] }";
pub const RAW: &str = r#"unsafe fn fake() {}"#;
pub fn ok<'a>(x: &'a str) -> char { let _ = '\''; x.chars().next().unwrap_or('a') }
"##;
        let clean_findings = scan_first_party_l3_source(
            "fpline-units",
            "crates/fpline-units/src/lib.rs",
            clean_src,
            &[],
        );
        assert!(clean_findings.is_empty(), "false positive: {clean_findings:?}");
    }

    // ------------------------------------------------------------------------
    // Negative, refusal, rider, satellite, and profile-rejection tests
    // ------------------------------------------------------------------------

    #[test]
    fn rider_integrity_and_unapproved_licence() {
        let orig = fs::read_to_string(repo_root().join("LICENSE")).expect("LICENSE");
        assert_eq!(verify_rider_license_text(&orig), RiderCheckResult::Unmodified);

        // Single-word modification inside the rider block MUST be rejected.
        let mutated_inside = orig.replace("Anthropic, PBC", "Anthropic, Inc");
        assert_eq!(verify_rider_license_text(&mutated_inside), RiderCheckResult::Modified);

        // Modification OUTSIDE L12-62 (e.g. copyright year or warranty text) MUST ALSO be rejected (4.3).
        let mutated_outside_head = orig.replace("Copyright (c) 2026 Jeffrey Emanuel", "Copyright (c) 2025 Jeffrey Emanuel");
        assert_eq!(verify_rider_license_text(&mutated_outside_head), RiderCheckResult::Modified);
        let mutated_outside_tail = format!("{orig}\nExtra unauthorized trailing clause.\n");
        assert_eq!(verify_rider_license_text(&mutated_outside_tail), RiderCheckResult::Modified);

        // Unapproved SPDX licence (`GPL-3.0`) and global rider LicenseRef MUST be rejected.
        let deny = load_repo_deny_policy();
        assert!(spdx_expression_allowed("MIT OR Apache-2.0", &deny.allowed_licenses));
        assert!(spdx_expression_allowed("MIT AND BSD-3-Clause", &deny.allowed_licenses));
        assert!(!spdx_expression_allowed("GPL-3.0", &deny.allowed_licenses));
        assert!(!spdx_expression_allowed("MIT AND GPL-3.0", &deny.allowed_licenses));
        // BD-950: lower-case operators, as cargo-deny reads them; each id is still checked.
        assert!(spdx_expression_allowed("MIT or Apache-2.0", &deny.allowed_licenses));
        assert!(spdx_expression_allowed("MIT/Apache-2.0", &deny.allowed_licenses));
        assert!(spdx_expression_allowed("Apache-2.0 with LLVM-exception", &deny.allowed_licenses));
        assert!(!spdx_expression_allowed("MIT and GPL-3.0", &deny.allowed_licenses));
        assert!(!spdx_expression_allowed("GPL-3.0 or AGPL-3.0", &deny.allowed_licenses));
        assert!(!spdx_expression_allowed("MIT Or Apache-2.0", &deny.allowed_licenses));
        for rider in RIDER_LICENSE_REFS {
            assert!(!deny.allowed_licenses.contains(rider), "deny.toml must NOT globally allow {rider}");
        }
    }

    #[test]
    fn all_l4_and_int_as_001_c_bans_present_in_deny_toml() {
        let deny = load_repo_deny_policy();
        let mut diags = Vec::new();
        validate_deny_policy_baseline(&deny, &mut diags);
        assert_exact_diag_vec(&diags, &[]);
    }

    #[test]
    fn kill_fsql_lawful_absence_and_off_profile_ftui_feature() {
        let deny = load_repo_deny_policy();
        let pm = load_repo_build_profiles();

        // Lawful absence: m0-kill-fsql without fsqlite passes.
        let meta_kill = mk_m0_clean_metadata(false);
        let r_kill = evaluate_profile_deps(
            &meta_kill,
            &EvalOptions {
                profile: pm.profiles.get("m0-kill-fsql"),
                profiles_manifest: Some(&pm),
                require_m0_pair: true,
                workspace_union_flag: false,
                satellite_mode: false,
                lock_checksums: &BTreeMap::new(),
                lock_digest: None,
                receipt: None,
                deny_policy: &deny,
                extra_layers: &BTreeMap::new(),
                allow_missing_runtime: false,
            },
        );
        assert!(r_kill.passed(), "KILL-FSQL lawful absence must pass: {:?}", r_kill.diagnostics);
        assert_exact_diagnostics(&r_kill, &[]);

        // Off-profile ftui-runtime `asupersync-executor` activation MUST fail.
        let mut meta_ftui = mk_m0_clean_metadata(false);
        let ftui_id = "registry+https://github.com/rust-lang/crates.io-index#ftui-runtime@0.11.1";
        meta_ftui.packages.insert(
            ftui_id.to_string(),
            mk_pkg(
                ftui_id,
                "ftui-runtime",
                "0.11.1",
                Some("registry+https://github.com/rust-lang/crates.io-index"),
                None,
                (Some("MIT"), None),
                "/virtual/ftui-runtime/Cargo.toml",
            ),
        );
        meta_ftui.resolve_nodes.insert(
            ftui_id.to_string(),
            ResolveNode {
                id: ftui_id.to_string(),
                features: vec!["asupersync-executor".to_string()],
                deps: vec![],
            },
        );
        let svc_id = "path+file:///ws/crates/fpline-service#fpline-service@0.0.1";
        meta_ftui
            .resolve_nodes
            .get_mut(svc_id)
            .expect("svc")
            .deps
            .push(ResolveEdge {
                pkg_id: ftui_id.to_string(),
                name: "ftui_runtime".to_string(),
                kinds: vec![None],
            });
        let r_ftui = evaluate_profile_deps(
            &meta_ftui,
            &EvalOptions {
                profile: pm.profiles.get("m0-kill-fsql"),
                profiles_manifest: Some(&pm),
                require_m0_pair: true,
                workspace_union_flag: false,
                satellite_mode: false,
                lock_checksums: &BTreeMap::new(),
                lock_digest: None,
                receipt: None,
                deny_policy: &deny,
                extra_layers: &BTreeMap::new(),
                allow_missing_runtime: false,
            },
        );
        assert!(!r_ftui.passed());
        assert_exact_diagnostics(&r_ftui, &["unadmitted_feature_activation"]);
    }

    #[test]
    fn satellite_isolated_passes_and_leaked_into_main_fails() {
        let deny = load_repo_deny_policy();
        let ws_root = repo_root().to_string_lossy().to_string();
        let license_abs = repo_root().join("LICENSE").to_string_lossy().to_string();

        // Isolated satellite `fpline-mcp` pinned to fastmcp =0.14.0 -> asupersync =0.6.2.
        let mcp_id = "path+file:///ws/satellites/fpline-mcp#fpline-mcp@0.0.1";
        let fmcp_id = "registry+https://github.com/rust-lang/crates.io-index#fastmcp@0.14.0";
        let as062_id = "registry+https://github.com/rust-lang/crates.io-index#asupersync@0.6.2";

        let mut packages = BTreeMap::new();
        packages.insert(
            mcp_id.to_string(),
            mk_pkg(
                mcp_id,
                "fpline-mcp",
                "0.0.1",
                None,
                None,
                (None, Some(&license_abs)),
                &format!("{ws_root}/satellites/fpline-mcp/Cargo.toml"),
            ),
        );
        packages.insert(
            fmcp_id.to_string(),
            mk_pkg(
                fmcp_id,
                "fastmcp",
                "0.14.0",
                Some("registry+https://github.com/rust-lang/crates.io-index"),
                None,
                (Some("MIT"), None),
                "/virtual/fastmcp/Cargo.toml",
            ),
        );
        packages.insert(
            as062_id.to_string(),
            mk_pkg(
                as062_id,
                "asupersync",
                "0.6.2",
                Some("registry+https://github.com/rust-lang/crates.io-index"),
                Some("0000000000000000000000000000000000000000000000000000000000000620"),
                (None, Some(&license_abs)),
                "/virtual/asupersync-0.6.2/Cargo.toml",
            ),
        );

        let mut nodes = BTreeMap::new();
        nodes.insert(
            mcp_id.to_string(),
            ResolveNode {
                id: mcp_id.to_string(),
                features: vec![],
                deps: vec![ResolveEdge {
                    pkg_id: fmcp_id.to_string(),
                    name: "fastmcp".to_string(),
                    kinds: vec![None],
                }],
            },
        );
        nodes.insert(
            fmcp_id.to_string(),
            ResolveNode {
                id: fmcp_id.to_string(),
                features: vec![],
                deps: vec![ResolveEdge {
                    pkg_id: as062_id.to_string(),
                    name: "asupersync".to_string(),
                    kinds: vec![None],
                }],
            },
        );
        nodes.insert(
            as062_id.to_string(),
            ResolveNode {
                id: as062_id.to_string(),
                features: vec![],
                deps: vec![],
            },
        );

        let mut ws_members = BTreeSet::new();
        ws_members.insert(mcp_id.to_string());
        let sat_meta = CargoMetadata {
            workspace_root: ws_root.clone(),
            workspace_members: ws_members,
            packages: packages.clone(),
            resolve_root: Some(mcp_id.to_string()),
            resolve_nodes: nodes.clone(),
        };

        let mut proc_map = BTreeMap::new();
        proc_map.insert(
            "fpline-mcp".to_string(),
            ProcessSpec {
                os_user: "fpline-mcp".to_string(),
                role: "satellite".to_string(),
                package: "fpline-mcp".to_string(),
                uses_runtime: true,
                satellite: true,
            },
        );
        let sat_prof = BuildProfile {
            id: "sat-mcp".to_string(),
            binaries: vec!["fpline-mcp".to_string()],
            features: BTreeMap::new(),
            target_triple: "x86_64-unknown-linux-gnu".to_string(),
            milestone: "M1".to_string(),
            fallbacks: vec![],
            process: proc_map,
            edge_classes_allowed: vec![
                "normal".to_string(),
                "build".to_string(),
                "separate-process".to_string(),
            ],
        };
        let r_sat = evaluate_profile_deps(
            &sat_meta,
            &EvalOptions {
                profile: Some(&sat_prof),
                profiles_manifest: None,
                require_m0_pair: false,
                workspace_union_flag: false,
                satellite_mode: true,
                lock_checksums: &BTreeMap::new(),
                lock_digest: None,
                receipt: None,
                deny_policy: &deny,
                extra_layers: &BTreeMap::new(),
                allow_missing_runtime: false,
            },
        );
        assert!(r_sat.passed(), "isolated satellite must pass: {:?}", r_sat.diagnostics);
        assert_exact_diagnostics(&r_sat, &[]);

        // Now leak `fpline-mcp` into main `fplined` -> fails with satellite_in_main_graph AND FPLINE-REF-501!
        let mut main_meta = mk_m0_clean_metadata(false);
        main_meta.workspace_members.insert(mcp_id.to_string());
        for (k, v) in packages {
            main_meta.packages.insert(k, v);
        }
        for (k, v) in nodes {
            main_meta.resolve_nodes.insert(k, v);
        }
        let svc_id = "path+file:///ws/crates/fpline-service#fpline-service@0.0.1";
        main_meta
            .resolve_nodes
            .get_mut(svc_id)
            .expect("svc")
            .deps
            .push(ResolveEdge {
                pkg_id: mcp_id.to_string(),
                name: "fpline_mcp".to_string(),
                kinds: vec![None],
            });
        let pm = load_repo_build_profiles();
        let r_leak = evaluate_profile_deps(
            &main_meta,
            &EvalOptions {
                profile: pm.profiles.get("m0-kill-fsql"),
                profiles_manifest: Some(&pm),
                require_m0_pair: true,
                workspace_union_flag: false,
                satellite_mode: false,
                lock_checksums: &BTreeMap::new(),
                lock_digest: None,
                receipt: None,
                deny_policy: &deny,
                extra_layers: &BTreeMap::new(),
                allow_missing_runtime: false,
            },
        );
        assert!(!r_leak.passed());
        assert_eq!(r_leak.exit_code(), 8);
        assert_exact_diagnostics(&r_leak, &["satellite_in_main_graph", "second_asupersync_id"]);
        assert_exact_refusals(&r_leak, &[REFUSAL_SECOND_ASUPERSYNC_ID]);
    }

    #[test]
    fn profile_rejection_cases_missing_fallback_swapped_receipt_feature_drift_union() {
        let deny = load_repo_deny_policy();
        let pm = load_repo_build_profiles();
        let lock_digest = blake3_digest(b"lock-v1");

        let meta_m0 = mk_m0_clean_metadata(true);
        let meta_kill = mk_m0_clean_metadata(false);

        let r_m0 = evaluate_profile_deps(
            &meta_m0,
            &EvalOptions {
                profile: pm.profiles.get("m0"),
                profiles_manifest: Some(&pm),
                require_m0_pair: true,
                workspace_union_flag: false,
                satellite_mode: false,
                lock_checksums: &BTreeMap::new(),
                lock_digest: Some(lock_digest.clone()),
                receipt: None,
                deny_policy: &deny,
                extra_layers: &BTreeMap::new(),
                allow_missing_runtime: false,
            },
        );
        assert!(r_m0.passed(), "clean m0 must pass: {:?}", r_m0.diagnostics);
        assert_exact_diagnostics(&r_m0, &[]);

        let r_kill = evaluate_profile_deps(
            &meta_kill,
            &EvalOptions {
                profile: pm.profiles.get("m0-kill-fsql"),
                profiles_manifest: Some(&pm),
                require_m0_pair: true,
                workspace_union_flag: false,
                satellite_mode: false,
                lock_checksums: &BTreeMap::new(),
                lock_digest: Some(lock_digest.clone()),
                receipt: None,
                deny_policy: &deny,
                extra_layers: &BTreeMap::new(),
                allow_missing_runtime: false,
            },
        );
        assert!(r_kill.passed(), "clean m0-kill-fsql must pass: {:?}", r_kill.diagnostics);
        assert_exact_diagnostics(&r_kill, &[]);

        // 1. Remove fallback row (`m0-kill-fsql`) -> rejected naming `m0-kill-fsql`.
        let only_m0_toml = r#"
schema = 1
[[profile]]
id = "m0"
binaries = ["fplined", "fpline"]
target_triple = "x86_64-unknown-linux-gnu"
milestone = "M0"
fallbacks = []
edge_classes_allowed = ["normal", "build"]
[profile.features]
fpline-service = ["m0", "projection-fsqlite"]
fpline-projection = ["fsqlite"]
fpline-runtime = ["m0"]
fpline-cli = ["m0"]
[profile.process]
fplined = { os_user = "fplined", role = "daemon", package = "fpline-service", uses_runtime = true }
fpline = { os_user = "fpline-operator", role = "cli", package = "fpline-cli", uses_runtime = true }
"#;
        let pm_no_fb = parse_build_profiles_toml(only_m0_toml).expect("parse");
        let r_missing_fb = evaluate_profile_deps(
            &meta_m0,
            &EvalOptions {
                profile: pm_no_fb.profiles.get("m0"),
                profiles_manifest: Some(&pm_no_fb),
                require_m0_pair: true,
                workspace_union_flag: false,
                satellite_mode: false,
                lock_checksums: &BTreeMap::new(),
                lock_digest: Some(lock_digest.clone()),
                receipt: None,
                deny_policy: &deny,
                extra_layers: &BTreeMap::new(),
                allow_missing_runtime: false,
            },
        );
        assert!(!r_missing_fb.passed());
        assert_exact_diagnostics(&r_missing_fb, &["missing_required_profile"]);
        assert!(
            r_missing_fb
                .diagnostics
                .iter()
                .any(|d| d.profile.as_deref() == Some("m0-kill-fsql"))
        );

        // 2. Exchange graph receipts -> rejected with exact `resolved_graph_digest_mismatch`.
        let swapped_receipt = ProfileReceipt {
            profile_id: "m0".to_string(),
            invocation_mode: "isolated".to_string(),
            cargo_argv: vec!["cargo".to_string(), "metadata".to_string()],
            manifest_digest: pm.canonical_digest.clone(),
            profile_row_digest: pm.profiles["m0"].row_digest(),
            resolved_graph_digest: r_kill.resolved_graph_digest.clone(),
            lock_digest: lock_digest.clone(),
            declared_features: pm.profiles["m0"].features.clone(),
        };
        let r_swapped = evaluate_profile_deps(
            &meta_m0,
            &EvalOptions {
                profile: pm.profiles.get("m0"),
                profiles_manifest: Some(&pm),
                require_m0_pair: true,
                workspace_union_flag: false,
                satellite_mode: false,
                lock_checksums: &BTreeMap::new(),
                lock_digest: Some(lock_digest.clone()),
                receipt: Some(&swapped_receipt),
                deny_policy: &deny,
                extra_layers: &BTreeMap::new(),
                allow_missing_runtime: false,
            },
        );
        assert!(!r_swapped.passed());
        assert_exact_diagnostics(&r_swapped, &["resolved_graph_digest_mismatch"]);
        let detail = &r_swapped.diagnostics[0].detail;
        assert!(detail.contains("m0"));
        assert!(detail.contains(&r_kill.resolved_graph_digest));
        assert!(detail.contains(&r_m0.resolved_graph_digest));

        // 3. Change declared features while retaining old receipt -> exact row & feature drift.
        let mut drifted_pm = pm.clone();
        drifted_pm
            .profiles
            .get_mut("m0")
            .expect("m0")
            .features
            .get_mut("fpline-cli")
            .expect("cli")
            .push("extra-drift".to_string());
        let old_m0_receipt = ProfileReceipt {
            profile_id: "m0".to_string(),
            invocation_mode: "isolated".to_string(),
            cargo_argv: vec!["cargo".to_string(), "metadata".to_string()],
            manifest_digest: pm.canonical_digest.clone(),
            profile_row_digest: pm.profiles["m0"].row_digest(),
            resolved_graph_digest: r_m0.resolved_graph_digest.clone(),
            lock_digest: lock_digest.clone(),
            declared_features: pm.profiles["m0"].features.clone(),
        };
        let r_drift = evaluate_profile_deps(
            &meta_m0,
            &EvalOptions {
                profile: drifted_pm.profiles.get("m0"),
                profiles_manifest: Some(&drifted_pm),
                require_m0_pair: true,
                workspace_union_flag: false,
                satellite_mode: false,
                lock_checksums: &BTreeMap::new(),
                lock_digest: Some(lock_digest.clone()),
                receipt: Some(&old_m0_receipt),
                deny_policy: &deny,
                extra_layers: &BTreeMap::new(),
                allow_missing_runtime: false,
            },
        );
        assert!(!r_drift.passed());
        assert_exact_diagnostics(
            &r_drift,
            &["declared_features_drift", "profile_row_digest_mismatch"],
        );

        // 4. Run a workspace-union profile -> rejected with exact `workspace_union_invocation`.
        let union_receipt = ProfileReceipt {
            profile_id: "m0".to_string(),
            invocation_mode: "workspace-union".to_string(),
            cargo_argv: vec!["cargo".to_string(), "build".to_string(), "--workspace".to_string()],
            manifest_digest: pm.canonical_digest.clone(),
            profile_row_digest: pm.profiles["m0"].row_digest(),
            resolved_graph_digest: r_m0.resolved_graph_digest.clone(),
            lock_digest: lock_digest.clone(),
            declared_features: pm.profiles["m0"].features.clone(),
        };
        let r_union = evaluate_profile_deps(
            &meta_m0,
            &EvalOptions {
                profile: pm.profiles.get("m0"),
                profiles_manifest: Some(&pm),
                require_m0_pair: true,
                workspace_union_flag: false,
                satellite_mode: false,
                lock_checksums: &BTreeMap::new(),
                lock_digest: Some(lock_digest),
                receipt: Some(&union_receipt),
                deny_policy: &deny,
                extra_layers: &BTreeMap::new(),
                allow_missing_runtime: false,
            },
        );
        assert!(!r_union.passed());
        assert_exact_diagnostics(&r_union, &["workspace_union_invocation"]);

        // 5. Empty schema-only build_profiles.toml cannot pass as profile evidence.
        let empty_pm = parse_build_profiles_toml("schema = 1\n").expect("schema-only parses");
        let r_empty = evaluate_profile_deps(
            &meta_m0,
            &EvalOptions {
                profile: None,
                profiles_manifest: Some(&empty_pm),
                require_m0_pair: true,
                workspace_union_flag: false,
                satellite_mode: false,
                lock_checksums: &BTreeMap::new(),
                lock_digest: None,
                receipt: None,
                deny_policy: &deny,
                extra_layers: &BTreeMap::new(),
                allow_missing_runtime: false,
            },
        );
        assert!(!r_empty.passed());
        assert_exact_diagnostics(
            &r_empty,
            &["empty_profile_manifest", "missing_required_profile"],
        );
    }

    // ------------------------------------------------------------------------
    // Property & metamorphic invariants (BD-004)
    // ------------------------------------------------------------------------

    #[test]
    fn prop_reordering_preserves_normalized_evidence() {
        let deny = load_repo_deny_policy();
        let toml_a = fs::read_to_string(repo_root().join("registries/build_profiles.toml"))
            .expect("read build_profiles.toml");
        let toml_b = r#"
schema = 1

[[profile]]
milestone = "M0"
target_triple = "x86_64-unknown-linux-gnu"
edge_classes_allowed = ["build", "normal"]
fallbacks = ["KILL-FSQL"]
binaries = ["fpline", "fplined"]
id = "m0-kill-fsql"

[profile.process]
fpline = { uses_runtime = true, package = "fpline-cli", role = "cli", os_user = "fpline-operator" }
fplined = { uses_runtime = true, package = "fpline-service", role = "daemon", os_user = "fplined" }

[profile.features]
fpline-cli = ["m0"]
fpline-runtime = ["m0"]
fpline-projection = ["segments-only"]
fpline-service = ["projection-segments", "m0"]

[[profile]]
milestone = "M0"
target_triple = "x86_64-unknown-linux-gnu"
edge_classes_allowed = ["build", "normal"]
fallbacks = []
binaries = ["fpline", "fplined"]
id = "m0"

[profile.process]
fpline = { uses_runtime = true, package = "fpline-cli", role = "cli", os_user = "fpline-operator" }
fplined = { uses_runtime = true, package = "fpline-service", role = "daemon", os_user = "fplined" }

[profile.features]
fpline-cli = ["m0"]
fpline-runtime = ["m0"]
fpline-projection = ["fsqlite"]
fpline-service = ["projection-fsqlite", "m0"]
"#;
        let pm_a = parse_build_profiles_toml(&toml_a).expect("parse a");
        let pm_b = parse_build_profiles_toml(toml_b).expect("parse b");
        assert_eq!(pm_a.canonical_digest, pm_b.canonical_digest);
        assert_eq!(pm_a.profiles["m0"].row_digest(), pm_b.profiles["m0"].row_digest());
        assert_eq!(
            pm_a.profiles["m0-kill-fsql"].row_digest(),
            pm_b.profiles["m0-kill-fsql"].row_digest()
        );

        let base_meta = mk_m0_clean_metadata(true);
        let base_report = evaluate_profile_deps(
            &base_meta,
            &EvalOptions {
                profile: pm_a.profiles.get("m0"),
                profiles_manifest: Some(&pm_a),
                require_m0_pair: true,
                workspace_union_flag: false,
                satellite_mode: false,
                lock_checksums: &BTreeMap::new(),
                lock_digest: None,
                receipt: None,
                deny_policy: &deny,
                extra_layers: &BTreeMap::new(),
                allow_missing_runtime: false,
            },
        );
        assert!(base_report.passed());
        assert_exact_diagnostics(&base_report, &[]);

        for perm in 1..=16usize {
            let mut permuted = base_meta.clone();
            for node in permuted.resolve_nodes.values_mut() {
                if !node.deps.is_empty() {
                    let k = perm % node.deps.len();
                    node.deps.rotate_left(k);
                }
                if !node.features.is_empty() {
                    let k = perm % node.features.len();
                    node.features.rotate_left(k);
                }
            }
            let r = evaluate_profile_deps(
                &permuted,
                &EvalOptions {
                    profile: pm_b.profiles.get("m0"),
                    profiles_manifest: Some(&pm_b),
                    require_m0_pair: true,
                    workspace_union_flag: false,
                    satellite_mode: false,
                    lock_checksums: &BTreeMap::new(),
                    lock_digest: None,
                    receipt: None,
                    deny_policy: &deny,
                    extra_layers: &BTreeMap::new(),
                    allow_missing_runtime: false,
                },
            );
            assert!(r.passed());
            assert_exact_diagnostics(&r, &[]);
            assert_eq!(r.resolved_graph_digest, base_report.resolved_graph_digest);
            assert_eq!(r.normalized_inventory, base_report.normalized_inventory);
        }
    }

    #[test]
    fn prop_activating_absent_optional_package_fails() {
        let deny = load_repo_deny_policy();
        let pm = load_repo_build_profiles();

        // Case 1: Turn lawfully absent `fsqlite` on `m0-kill-fsql` into an active feature -> MUST FAIL.
        let meta_fsql_on_kill = mk_m0_clean_metadata(true);
        let r1 = evaluate_profile_deps(
            &meta_fsql_on_kill,
            &EvalOptions {
                profile: pm.profiles.get("m0-kill-fsql"),
                profiles_manifest: Some(&pm),
                require_m0_pair: true,
                workspace_union_flag: false,
                satellite_mode: false,
                lock_checksums: &BTreeMap::new(),
                lock_digest: None,
                receipt: None,
                deny_policy: &deny,
                extra_layers: &BTreeMap::new(),
                allow_missing_runtime: false,
            },
        );
        assert!(!r1.passed());
        assert_exact_diagnostics(
            &r1,
            &["unadmitted_feature_activation", "unlawful_fsqlite_on_kill_fsql"],
        );

        // Case 2: Turn lawfully absent `fnx` on M0 into an active package -> MUST FAIL with ONLY `pre_fnx_activation`.
        let mut meta_fnx = mk_m0_clean_metadata(true);
        let fnx_id = "registry+https://github.com/rust-lang/crates.io-index#fnx-runtime@0.4.1";
        meta_fnx.packages.insert(
            fnx_id.to_string(),
            mk_pkg(
                fnx_id,
                "fnx-runtime",
                "0.4.1",
                Some("registry+https://github.com/rust-lang/crates.io-index"),
                None,
                (Some("MIT"), None),
                "/virtual/fnx-runtime/Cargo.toml",
            ),
        );
        meta_fnx.resolve_nodes.insert(
            fnx_id.to_string(),
            ResolveNode {
                id: fnx_id.to_string(),
                features: vec![],
                deps: vec![],
            },
        );
        let svc_id = "path+file:///ws/crates/fpline-service#fpline-service@0.0.1";
        meta_fnx
            .resolve_nodes
            .get_mut(svc_id)
            .expect("svc")
            .deps
            .push(ResolveEdge {
                pkg_id: fnx_id.to_string(),
                name: "fnx_runtime".to_string(),
                kinds: vec![None],
            });
        let r2 = evaluate_profile_deps(
            &meta_fnx,
            &EvalOptions {
                profile: pm.profiles.get("m0"),
                profiles_manifest: Some(&pm),
                require_m0_pair: true,
                workspace_union_flag: false,
                satellite_mode: false,
                lock_checksums: &BTreeMap::new(),
                lock_digest: None,
                receipt: None,
                deny_policy: &deny,
                extra_layers: &BTreeMap::new(),
                allow_missing_runtime: false,
            },
        );
        assert!(!r2.passed());
        assert_exact_diagnostics(&r2, &["pre_fnx_activation"]);
    }

    #[test]
    fn prop_moving_banned_crate_to_dev_only() {
        let deny = load_repo_deny_policy();
        let pm = load_repo_build_profiles();
        let svc_id = "path+file:///ws/crates/fpline-service#fpline-service@0.0.1";

        for banned in ["tokio", "smol", "rand", "reqwest", "petgraph"] {
            let mut meta_normal = mk_m0_clean_metadata(false);
            let bid = format!("registry+https://github.com/rust-lang/crates.io-index#{banned}@1.0.0");
            meta_normal.packages.insert(
                bid.clone(),
                mk_pkg(
                    &bid,
                    banned,
                    "1.0.0",
                    Some("registry+https://github.com/rust-lang/crates.io-index"),
                    None,
                    (Some("MIT"), None),
                    &format!("/virtual/{banned}/Cargo.toml"),
                ),
            );
            meta_normal.resolve_nodes.insert(
                bid.clone(),
                ResolveNode {
                    id: bid.clone(),
                    features: vec![],
                    deps: vec![],
                },
            );
            let mut meta_dev = meta_normal.clone();
            meta_normal
                .resolve_nodes
                .get_mut(svc_id)
                .expect("svc")
                .deps
                .push(ResolveEdge {
                    pkg_id: bid.clone(),
                    name: banned.to_string(),
                    kinds: vec![None],
                });
            meta_dev
                .resolve_nodes
                .get_mut(svc_id)
                .expect("svc")
                .deps
                .push(ResolveEdge {
                    pkg_id: bid,
                    name: banned.to_string(),
                    kinds: vec![Some("dev".to_string())],
                });

            let expected_diag = if banned == "smol" {
                "smol_banned"
            } else {
                "l4_banned_crate"
            };

            let r_norm = evaluate_profile_deps(
                &meta_normal,
                &EvalOptions {
                    profile: pm.profiles.get("m0-kill-fsql"),
                    profiles_manifest: Some(&pm),
                    require_m0_pair: true,
                    workspace_union_flag: false,
                    satellite_mode: false,
                    lock_checksums: &BTreeMap::new(),
                    lock_digest: None,
                    receipt: None,
                    deny_policy: &deny,
                    extra_layers: &BTreeMap::new(),
                    allow_missing_runtime: false,
                },
            );
            assert!(!r_norm.passed(), "{banned} as normal dep must fail");
            assert_exact_diagnostics(&r_norm, &[expected_diag]);

            let r_dev_prod = evaluate_profile_deps(
                &meta_dev,
                &EvalOptions {
                    profile: pm.profiles.get("m0-kill-fsql"),
                    profiles_manifest: Some(&pm),
                    require_m0_pair: true,
                    workspace_union_flag: false,
                    satellite_mode: false,
                    lock_checksums: &BTreeMap::new(),
                    lock_digest: None,
                    receipt: None,
                    deny_policy: &deny,
                    extra_layers: &BTreeMap::new(),
                    allow_missing_runtime: false,
                },
            );
            assert!(
                r_dev_prod.passed(),
                "{banned} as dev-only edge in production profile must pass: {:?}",
                r_dev_prod.diagnostics
            );
            assert_exact_diagnostics(&r_dev_prod, &[]);

            let mut dev_profile = pm.profiles["m0-kill-fsql"].clone();
            dev_profile.edge_classes_allowed.push("dev".to_string());
            let r_dev_checked = evaluate_profile_deps(
                &meta_dev,
                &EvalOptions {
                    profile: Some(&dev_profile),
                    profiles_manifest: Some(&pm),
                    require_m0_pair: true,
                    workspace_union_flag: false,
                    satellite_mode: false,
                    lock_checksums: &BTreeMap::new(),
                    lock_digest: None,
                    receipt: None,
                    deny_policy: &deny,
                    extra_layers: &BTreeMap::new(),
                    allow_missing_runtime: false,
                },
            );
            assert!(!r_dev_checked.passed());
            assert_exact_diagnostics(&r_dev_checked, &[expected_diag]);
        }
    }

    // ------------------------------------------------------------------------
    // REVIEW-falsepass-8 guard-deletion regression tests (4.1–4.7)
    // ------------------------------------------------------------------------

    #[test]
    fn deny_policy_baseline_rejects_global_rider_missing_wildcards_all_features_or_active_crate() {
        let base = load_repo_deny_policy();

        // 4.1: removing wildcards = "deny" or allow-wildcard-paths = true fails baseline.
        let mut p_no_wc = base.clone();
        p_no_wc.bans_wildcards = Some("allow".to_string());
        let mut d = Vec::new();
        validate_deny_policy_baseline(&p_no_wc, &mut d);
        assert_exact_diag_vec(&d, &["deny_policy_weak_wildcards"]);

        let mut p_no_awp = base.clone();
        p_no_awp.bans_allow_wildcard_paths = None;
        let mut d = Vec::new();
        validate_deny_policy_baseline(&p_no_awp, &mut d);
        assert_exact_diag_vec(&d, &["deny_policy_missing_allow_wildcard_paths"]);

        // 4.3: restoring global allow for RIDER_LICENSE_REF fails baseline.
        let mut p_global = base.clone();
        p_global.allowed_licenses.insert(RIDER_LICENSE_REF.to_string());
        let mut d = Vec::new();
        validate_deny_policy_baseline(&p_global, &mut d);
        assert_exact_diag_vec(&d, &["deny_policy_global_rider_allow"]);

        // BD-950: a global allow for the published spelling fails the same way.
        let mut p_global_published = base.clone();
        p_global_published.allowed_licenses.insert(RIDER_LICENSE_REF_PUBLISHED.to_string());
        let mut d = Vec::new();
        validate_deny_policy_baseline(&p_global_published, &mut d);
        assert_exact_diag_vec(&d, &["deny_policy_global_rider_allow"]);

        // BD-950: the repo deny.toml gives exactly the foundation wrappers xtask admits.
        let mut d = Vec::new();
        validate_deny_policy_baseline(&base, &mut d);
        assert_exact_diag_vec(&d, &[]);
        for (name, wrappers) in L4_FOUNDATION_WRAPPERS {
            let want: BTreeSet<String> = wrappers.iter().map(|w| (*w).to_string()).collect();
            assert_eq!(base.ban_wrappers.get(*name), Some(&want), "deny.toml wrappers for {name}");
            assert!(base.denied_crates.contains(*name), "deny.toml must deny {name}");
        }
        // Widening, dropping or narrowing a wrapper list, wrapping another ban, or keeping wrappers on an entry that
        // no longer denies the crate each fail the baseline.
        let mutate = |f: &dyn Fn(&mut DenyPolicy)| {
            let mut p = base.clone();
            f(&mut p);
            let mut d = Vec::new();
            validate_deny_policy_baseline(&p, &mut d);
            d
        };
        let widen = mutate(&|p| {
            p.ban_wrappers.get_mut("rand").unwrap().insert("fpline-core".into());
        });
        assert_exact_diag_vec(&widen, &["deny_policy_wrapper_mismatch"]);
        let dropped = mutate(&|p| {
            p.ban_wrappers.remove("nkeys");
        });
        assert_exact_diag_vec(&dropped, &["deny_policy_wrapper_mismatch"]);
        let narrowed = mutate(&|p| {
            p.ban_wrappers.get_mut("rand").unwrap().remove("fsqlite-wal");
        });
        assert_exact_diag_vec(&narrowed, &["deny_policy_wrapper_mismatch"]);
        let other = mutate(&|p| {
            p.ban_wrappers.insert("tokio".into(), ["asupersync".to_string()].into());
        });
        assert_exact_diag_vec(&other, &["deny_policy_wrapper_mismatch"]);
        let undenied = mutate(&|p| {
            p.denied_crates.remove("nkeys");
        });
        assert_exact_diag_vec(&undenied, &["deny_policy_wrapper_mismatch"]);

        // 4.3: dropping clarify OR exception for ANY active fpline-* crate fails baseline.
        for active in ["fpline-core", "fpline-formats", "fpline-units", "fpline-money"] {
            let mut p_no_clarify = base.clone();
            p_no_clarify.clarified_rider_crates.remove(active);
            let mut d = Vec::new();
            validate_deny_policy_baseline(&p_no_clarify, &mut d);
            assert_exact_diag_vec(&d, &["deny_policy_missing_rider_clarify"]);
            assert_eq!(d[0].package.as_deref(), Some(active));

            let mut p_no_exc = base.clone();
            p_no_exc.rider_exception_crates.remove(active);
            let mut d = Vec::new();
            validate_deny_policy_baseline(&p_no_exc, &mut d);
            assert_exact_diag_vec(&d, &["deny_policy_missing_rider_exception"]);
            assert_eq!(d[0].package.as_deref(), Some(active));
        }

        // 4.7: setting [graph].all-features = true fails baseline.
        let mut p_af = base.clone();
        p_af.graph_all_features = Some(true);
        let mut d = Vec::new();
        validate_deny_policy_baseline(&p_af, &mut d);
        assert_exact_diag_vec(&d, &["deny_policy_all_features_enabled"]);
    }

    #[test]
    fn live_workspace_resolves_deny_targets_and_every_profile_triple() {
        // BD-950, owner decision 2026-12-26: the bare live workspace check resolves its graph for the shipped
        // platforms, deny.toml's `[graph].targets` and each BuildProfile's triple, rather than for every platform.
        let deny = load_repo_deny_policy();
        assert_eq!(
            deny.graph_targets,
            ["x86_64-unknown-linux-gnu", "aarch64-apple-darwin"]
        );
        let profiles = load_repo_build_profiles();
        let shipped = ["aarch64-apple-darwin", "x86_64-unknown-linux-gnu"];
        assert_eq!(live_workspace_platforms(&deny, &profiles), shipped);
        // Dropping a profile's platform from deny.toml does not drop it from the walk.
        let mut narrowed = deny.clone();
        narrowed.graph_targets = vec!["aarch64-apple-darwin".to_string()];
        assert_eq!(live_workspace_platforms(&narrowed, &profiles), shipped);
        // With no targets and no profiles nothing is filtered, and every platform's edges count.
        let mut none = deny.clone();
        none.graph_targets.clear();
        let empty = BuildProfilesManifest {
            profiles: BTreeMap::new(),
            canonical_digest: String::new(),
        };
        assert!(live_workspace_platforms(&none, &empty).is_empty());
        // A table entry gives its `triple`; any other entry is refused.
        let table =
            parse_deny_toml("[graph]\ntargets = [{ triple = \"x86_64-unknown-linux-gnu\" }]\n")
                .unwrap();
        assert_eq!(table.graph_targets, ["x86_64-unknown-linux-gnu"]);
        assert!(parse_deny_toml("[graph]\ntargets = [1]\n").is_err());
    }

    #[test]
    fn rider_whole_file_and_license_file_enforcement() {
        let deny = load_repo_deny_policy();
        let pm = load_repo_build_profiles();
        let svc_id = "path+file:///ws/crates/fpline-service#fpline-service@0.0.1";
        let orig_lic = fs::read_to_string(repo_root().join("LICENSE")).expect("LICENSE");
        let tmp_dir = std::env::temp_dir().join(format!(
            "fpline-bd004-rider-test-{}",
            std::process::id()
        ));
        let _ = fs::create_dir_all(&tmp_dir);

        // Modified outside L12-62 (header line 3) written to disk.
        let mod_lic_path = tmp_dir.join("MOD_LICENSE");
        fs::write(
            &mod_lic_path,
            orig_lic.replace("Copyright (c) 2026", "Copyright (c) 2025"),
        )
        .expect("write mod license");
        let unmod_lic_path = tmp_dir.join("UNMOD_LICENSE");
        fs::write(&unmod_lic_path, &orig_lic).expect("write unmod license");

        let eval_with_pkg = |pkg: MetaPackage| -> CheckReport {
            let mut meta = mk_m0_clean_metadata(false);
            let pid = pkg.id.clone();
            meta.packages.insert(pid.clone(), pkg);
            meta.resolve_nodes.insert(
                pid.clone(),
                ResolveNode {
                    id: pid.clone(),
                    features: vec![],
                    deps: vec![],
                },
            );
            meta.resolve_nodes
                .get_mut(svc_id)
                .expect("svc")
                .deps
                .push(ResolveEdge {
                    pkg_id: pid,
                    name: "probe".to_string(),
                    kinds: vec![None],
                });
            evaluate_profile_deps(
                &meta,
                &EvalOptions {
                    profile: pm.profiles.get("m0-kill-fsql"),
                    profiles_manifest: Some(&pm),
                    require_m0_pair: true,
                    workspace_union_flag: false,
                    satellite_mode: false,
                    lock_checksums: &BTreeMap::new(),
                    lock_digest: None,
                    receipt: None,
                    deny_policy: &deny,
                    extra_layers: &BTreeMap::new(),
                    allow_missing_runtime: false,
                },
            )
        };

        // Case 1: Unlisted crate declaring RIDER_LICENSE_REF with unmodified LICENSE -> REJECTED (`unapproved_licence`).
        let r1 = eval_with_pkg(mk_pkg(
            "registry+https://github.com/rust-lang/crates.io-index#rogue-rider@0.1.0",
            "rogue-rider",
            "0.1.0",
            Some("registry+https://github.com/rust-lang/crates.io-index"),
            None,
            (Some(RIDER_LICENSE_REF), Some(unmod_lic_path.to_str().expect("utf8"))),
            "/virtual/rogue-rider/Cargo.toml",
        ));
        assert_exact_diagnostics(&r1, &["unapproved_licence"]);

        // Case 2: Named crate declaring RIDER_LICENSE_REF with NO license_file and missing LICENSE -> `unreadable_license_file`.
        let r2 = eval_with_pkg(mk_pkg(
            "registry+https://github.com/rust-lang/crates.io-index#fpline-core@0.0.1",
            "fpline-core",
            "0.0.1",
            Some("registry+https://github.com/rust-lang/crates.io-index"),
            None,
            (Some(RIDER_LICENSE_REF), None),
            &format!("{}/nonexistent_crate/Cargo.toml", tmp_dir.display()),
        ));
        assert_exact_diagnostics(&r2, &["unreadable_license_file"]);

        // Case 3: Named crate declaring RIDER_LICENSE_REF with LICENSE modified outside L12-62 -> `modified_rider_text`.
        let r3 = eval_with_pkg(mk_pkg(
            "registry+https://github.com/rust-lang/crates.io-index#fpline-core@0.0.1",
            "fpline-core",
            "0.0.1",
            Some("registry+https://github.com/rust-lang/crates.io-index"),
            None,
            (Some(RIDER_LICENSE_REF), Some(mod_lic_path.to_str().expect("utf8"))),
            "/virtual/fpline-core/Cargo.toml",
        ));
        assert_exact_diagnostics(&r3, &["modified_rider_text"]);

        // Case 4: Crate declaring `license = "MIT"` AND `license_file` pointing to modified rider -> MUST STILL CHECK license_file and emit `modified_rider_text`!
        let r4 = eval_with_pkg(mk_pkg(
            "registry+https://github.com/rust-lang/crates.io-index#disguised-rider@0.1.0",
            "disguised-rider",
            "0.1.0",
            Some("registry+https://github.com/rust-lang/crates.io-index"),
            None,
            (Some("MIT"), Some(mod_lic_path.to_str().expect("utf8"))),
            "/virtual/disguised-rider/Cargo.toml",
        ));
        assert_exact_diagnostics(&r4, &["modified_rider_text"]);

        // Case 5: Unlisted crate declaring `license = "MIT"` AND `license_file` pointing to unmodified rider -> REJECTED (`unapproved_licence`).
        let r5 = eval_with_pkg(mk_pkg(
            "registry+https://github.com/rust-lang/crates.io-index#unlisted-rider@0.1.0",
            "unlisted-rider",
            "0.1.0",
            Some("registry+https://github.com/rust-lang/crates.io-index"),
            None,
            (Some("MIT"), Some(unmod_lic_path.to_str().expect("utf8"))),
            "/virtual/unlisted-rider/Cargo.toml",
        ));
        assert_exact_diagnostics(&r5, &["unapproved_licence"]);

        // BD-950: the published spelling is the same rider under the same rules.
        // Case 6: Unlisted crate declaring RIDER_LICENSE_REF_PUBLISHED with unmodified LICENSE -> REJECTED.
        let r6 = eval_with_pkg(mk_pkg(
            "registry+https://github.com/rust-lang/crates.io-index#rogue-published@0.1.0",
            "rogue-published",
            "0.1.0",
            Some("registry+https://github.com/rust-lang/crates.io-index"),
            None,
            (Some(RIDER_LICENSE_REF_PUBLISHED), Some(unmod_lic_path.to_str().expect("utf8"))),
            "/virtual/rogue-published/Cargo.toml",
        ));
        assert_exact_diagnostics(&r6, &["unapproved_licence"]);

        // Case 7: Named crate declaring RIDER_LICENSE_REF_PUBLISHED with unmodified LICENSE -> ACCEPTED.
        let r7 = eval_with_pkg(mk_pkg(
            "registry+https://github.com/rust-lang/crates.io-index#fpline-core@0.0.1",
            "fpline-core",
            "0.0.1",
            Some("registry+https://github.com/rust-lang/crates.io-index"),
            None,
            (Some(RIDER_LICENSE_REF_PUBLISHED), Some(unmod_lic_path.to_str().expect("utf8"))),
            "/virtual/fpline-core/Cargo.toml",
        ));
        assert_exact_diagnostics(&r7, &[]);

        // Case 8: Named crate declaring RIDER_LICENSE_REF_PUBLISHED with modified LICENSE -> `modified_rider_text`.
        let r8 = eval_with_pkg(mk_pkg(
            "registry+https://github.com/rust-lang/crates.io-index#fpline-core@0.0.1",
            "fpline-core",
            "0.0.1",
            Some("registry+https://github.com/rust-lang/crates.io-index"),
            None,
            (Some(RIDER_LICENSE_REF_PUBLISHED), Some(mod_lic_path.to_str().expect("utf8"))),
            "/virtual/fpline-core/Cargo.toml",
        ));
        assert_exact_diagnostics(&r8, &["modified_rider_text"]);

        // Case 9: Named crate declaring RIDER_LICENSE_REF_PUBLISHED with its LICENSE missing -> `unreadable_license_file`.
        let r9 = eval_with_pkg(mk_pkg(
            "registry+https://github.com/rust-lang/crates.io-index#fpline-core@0.0.1",
            "fpline-core",
            "0.0.1",
            Some("registry+https://github.com/rust-lang/crates.io-index"),
            None,
            (Some(RIDER_LICENSE_REF_PUBLISHED), None),
            &format!("{}/nonexistent_crate/Cargo.toml", tmp_dir.display()),
        ));
        assert_exact_diagnostics(&r9, &["unreadable_license_file"]);
    }

    #[test]
    fn sources_isolated_git_specs_unknown_registry_root_manifest_satellite_and_path_escape() {
        let deny = load_repo_deny_policy();
        let pm = load_repo_build_profiles();
        let svc_id = "path+file:///ws/crates/fpline-service#fpline-service@0.0.1";

        // 4.4 (a): Unknown registry unit test -> exact `unapproved_registry`.
        let mut meta_reg = mk_m0_clean_metadata(false);
        let reg_id = "registry+https://example.invalid/cargo-index#alt-reg-crate@0.1.0";
        meta_reg.packages.insert(
            reg_id.to_string(),
            mk_pkg(
                reg_id,
                "alt-reg-crate",
                "0.1.0",
                Some("registry+https://example.invalid/cargo-index"),
                None,
                (Some("MIT"), None),
                "/virtual/alt-reg-crate/Cargo.toml",
            ),
        );
        meta_reg.resolve_nodes.insert(
            reg_id.to_string(),
            ResolveNode {
                id: reg_id.to_string(),
                features: vec![],
                deps: vec![],
            },
        );
        meta_reg
            .resolve_nodes
            .get_mut(svc_id)
            .expect("svc")
            .deps
            .push(ResolveEdge {
                pkg_id: reg_id.to_string(),
                name: "alt_reg_crate".to_string(),
                kinds: vec![None],
            });
        let r_reg = evaluate_profile_deps(
            &meta_reg,
            &EvalOptions {
                profile: pm.profiles.get("m0-kill-fsql"),
                profiles_manifest: Some(&pm),
                require_m0_pair: true,
                workspace_union_flag: false,
                satellite_mode: false,
                lock_checksums: &BTreeMap::new(),
                lock_digest: None,
                receipt: None,
                deny_policy: &deny,
                extra_layers: &BTreeMap::new(),
                allow_missing_runtime: false,
            },
        );
        assert!(!r_reg.passed());
        assert_exact_diagnostics(&r_reg, &["unapproved_registry"]);

        // 4.4 (b): Virtual root Cargo.toml with [workspace.dependencies] and [patch.*] is scanned.
        let tmp_ws = std::env::temp_dir().join(format!(
            "fpline-bd004-root-manifest-{}",
            std::process::id()
        ));
        let member_dir = tmp_ws.join("crates/fpline-core");
        fs::create_dir_all(&member_dir).expect("mkdir member");
        fs::write(
            tmp_ws.join("Cargo.toml"),
            r#"
[workspace]
resolver = "3"
members = ["crates/fpline-core"]

[workspace.dependencies]
ws-float = { git = "https://github.com/Dicklesworthstone/frankensqlite", branch = "main" }

[patch.crates-io]
asupersync = { path = "../outside-asupersync" }
"#,
        )
        .expect("write root Cargo.toml");
        fs::write(
            member_dir.join("Cargo.toml"),
            "[package]\nname = \"fpline-core\"\nversion = \"0.0.1\"\nedition = \"2024\"\n",
        )
        .expect("write member Cargo.toml");

        let mut root_diags = Vec::new();
        let member_manifest = member_dir.join("Cargo.toml");
        scan_workspace_raw_manifests(
            &tmp_ws,
            &[("fpline-core", member_manifest.as_path())],
            None,
            &mut root_diags,
        );
        assert_exact_diag_vec(&root_diags, &["floating_source", "local_sibling_path"]);

        // 4.4 (c): `--satellite` STILL enforces `allow-git` (cannot bypass with unlisted repo even with 40-hex rev).
        let ws_root = repo_root().to_string_lossy().to_string();
        let license_abs = repo_root().join("LICENSE").to_string_lossy().to_string();
        let mcp_id = "path+file:///ws/satellites/fpline-mcp#fpline-mcp@0.0.1";
        let bad_git_src = "git+https://github.com/example/unlisted-sat?rev=0123456789abcdef0123456789abcdef01234567#0123456789abcdef0123456789abcdef01234567";
        let bad_git_id = "git+https://github.com/example/unlisted-sat?rev=0123456789abcdef0123456789abcdef01234567#unlisted-sat@0.1.0";
        let as062_id = "registry+https://github.com/rust-lang/crates.io-index#asupersync@0.6.2";

        let mut sat_pkgs = BTreeMap::new();
        sat_pkgs.insert(
            mcp_id.to_string(),
            mk_pkg(
                mcp_id,
                "fpline-mcp",
                "0.0.1",
                None,
                None,
                (None, Some(&license_abs)),
                &format!("{ws_root}/satellites/fpline-mcp/Cargo.toml"),
            ),
        );
        sat_pkgs.insert(
            as062_id.to_string(),
            mk_pkg(
                as062_id,
                "asupersync",
                "0.6.2",
                Some("registry+https://github.com/rust-lang/crates.io-index"),
                None,
                (None, Some(&license_abs)),
                "/virtual/asupersync-0.6.2/Cargo.toml",
            ),
        );
        sat_pkgs.insert(
            bad_git_id.to_string(),
            mk_pkg(
                bad_git_id,
                "unlisted-sat",
                "0.1.0",
                Some(bad_git_src),
                None,
                (Some("MIT"), None),
                "/virtual/unlisted-sat/Cargo.toml",
            ),
        );
        let mut sat_nodes = BTreeMap::new();
        sat_nodes.insert(
            mcp_id.to_string(),
            ResolveNode {
                id: mcp_id.to_string(),
                features: vec![],
                deps: vec![
                    ResolveEdge {
                        pkg_id: as062_id.to_string(),
                        name: "asupersync".to_string(),
                        kinds: vec![None],
                    },
                    ResolveEdge {
                        pkg_id: bad_git_id.to_string(),
                        name: "unlisted_sat".to_string(),
                        kinds: vec![None],
                    },
                ],
            },
        );
        sat_nodes.insert(
            as062_id.to_string(),
            ResolveNode {
                id: as062_id.to_string(),
                features: vec![],
                deps: vec![],
            },
        );
        sat_nodes.insert(
            bad_git_id.to_string(),
            ResolveNode {
                id: bad_git_id.to_string(),
                features: vec![],
                deps: vec![],
            },
        );
        let mut sat_ws = BTreeSet::new();
        sat_ws.insert(mcp_id.to_string());
        let sat_meta = CargoMetadata {
            workspace_root: ws_root,
            workspace_members: sat_ws,
            packages: sat_pkgs,
            resolve_root: Some(mcp_id.to_string()),
            resolve_nodes: sat_nodes,
        };
        let mut proc_map = BTreeMap::new();
        proc_map.insert(
            "fpline-mcp".to_string(),
            ProcessSpec {
                os_user: "fpline-mcp".to_string(),
                role: "satellite".to_string(),
                package: "fpline-mcp".to_string(),
                uses_runtime: true,
                satellite: true,
            },
        );
        let sat_prof = BuildProfile {
            id: "sat-mcp".to_string(),
            binaries: vec!["fpline-mcp".to_string()],
            features: BTreeMap::new(),
            target_triple: "x86_64-unknown-linux-gnu".to_string(),
            milestone: "M1".to_string(),
            fallbacks: vec![],
            process: proc_map,
            edge_classes_allowed: vec![
                "normal".to_string(),
                "build".to_string(),
                "separate-process".to_string(),
            ],
        };
        let r_sat = evaluate_profile_deps(
            &sat_meta,
            &EvalOptions {
                profile: Some(&sat_prof),
                profiles_manifest: None,
                require_m0_pair: false,
                workspace_union_flag: false,
                satellite_mode: true,
                lock_checksums: &BTreeMap::new(),
                lock_digest: None,
                receipt: None,
                deny_policy: &deny,
                extra_layers: &BTreeMap::new(),
                allow_missing_runtime: false,
            },
        );
        assert!(!r_sat.passed());
        assert_exact_diagnostics(&r_sat, &["unapproved_git_repo"]);

        // 4.4 (d): `path_escapes_workspace` multi-`../` and nested traversal regression checks.
        for escaping in [
            "../asupersync",
            "../../asupersync",
            "../../../fpline-core",
            "../../../../xtask",
            "../../../crates/fpline-core",
            "../fpline-core/../../asupersync",
            "./../../asupersync",
            "sub/../../asupersync",
        ] {
            assert!(
                path_escapes_workspace(escaping, None, None),
                "expected '{escaping}' to be classified as escaping workspace"
            );
        }
        for intra in [
            "../fpline-core",
            "../xtask",
            "../../xtask",
            "../../crates/fpline-units",
            "sub/crate",
        ] {
            assert!(
                !path_escapes_workspace(intra, None, None),
                "expected '{intra}' to be allowed as intra-workspace path"
            );
        }
    }

    #[test]
    fn table_driven_l4_unconditional_and_direct_bans_fail_when_entry_removed() {
        // Explicit independent expectation table covering EVERY entry in L4_UNCONDITIONAL_BANS
        // and L4_DIRECT_ONLY_BANS (`time` included). Uses empty `denied_crates` so deleting ANY
        // single entry from `L4_UNCONDITIONAL_BANS` or `L4_DIRECT_ONLY_BANS` fails its case (4.5).
        const EXPECTED_UNCONDITIONAL: &[&str] = &[
            "tokio", "hyper", "reqwest", "axum", "async-std", "smol", "rusqlite", "sqlx",
            "arrow", "parquet", "polars", "petgraph", "ort", "fastembed", "tantivy",
            "highs", "highs-sys", "rand",
        ];
        const EXPECTED_DIRECT_ONLY: &[&str] = &["chrono", "time"];

        let actual_uncond: BTreeSet<&str> = L4_UNCONDITIONAL_BANS.iter().copied().collect();
        let expected_uncond: BTreeSet<&str> = EXPECTED_UNCONDITIONAL.iter().copied().collect();
        assert_eq!(actual_uncond, expected_uncond);

        let actual_direct: BTreeSet<&str> = L4_DIRECT_ONLY_BANS.iter().copied().collect();
        let expected_direct: BTreeSet<&str> = EXPECTED_DIRECT_ONLY.iter().copied().collect();
        assert_eq!(actual_direct, expected_direct);

        let mut policy_no_deny_bans = load_repo_deny_policy();
        policy_no_deny_bans.denied_crates.clear();
        let pm = load_repo_build_profiles();
        let svc_id = "path+file:///ws/crates/fpline-service#fpline-service@0.0.1";

        for banned in EXPECTED_UNCONDITIONAL {
            let mut meta = mk_m0_clean_metadata(false);
            let bid = format!("registry+https://github.com/rust-lang/crates.io-index#{banned}@1.0.0");
            meta.packages.insert(
                bid.clone(),
                mk_pkg(
                    &bid,
                    banned,
                    "1.0.0",
                    Some("registry+https://github.com/rust-lang/crates.io-index"),
                    None,
                    (Some("MIT"), None),
                    &format!("/virtual/{banned}/Cargo.toml"),
                ),
            );
            meta.resolve_nodes.insert(
                bid.clone(),
                ResolveNode {
                    id: bid.clone(),
                    features: vec![],
                    deps: vec![],
                },
            );
            meta.resolve_nodes
                .get_mut(svc_id)
                .expect("svc")
                .deps
                .push(ResolveEdge {
                    pkg_id: bid,
                    name: banned.replace('-', "_"),
                    kinds: vec![None],
                });
            let r = evaluate_profile_deps(
                &meta,
                &EvalOptions {
                    profile: pm.profiles.get("m0-kill-fsql"),
                    profiles_manifest: Some(&pm),
                    require_m0_pair: true,
                    workspace_union_flag: false,
                    satellite_mode: false,
                    lock_checksums: &BTreeMap::new(),
                    lock_digest: None,
                    receipt: None,
                    deny_policy: &policy_no_deny_bans,
                    extra_layers: &BTreeMap::new(),
                    allow_missing_runtime: false,
                },
            );
            let exp_code = if *banned == "smol" {
                "smol_banned"
            } else {
                "l4_banned_crate"
            };
            assert!(!r.passed(), "L4_UNCONDITIONAL_BANS entry '{banned}' must fail");
            assert_exact_diagnostics(&r, &[exp_code]);
        }

        // Table-driven direct-only bans (`chrono` AND `time`).
        let ws_root = repo_root().to_string_lossy().to_string();
        let license_abs = repo_root().join("LICENSE").to_string_lossy().to_string();
        let time_id = "path+file:///ws/crates/fpline-time#fpline-time@0.0.1";
        for direct_banned in EXPECTED_DIRECT_ONLY {
            let dep_id =
                format!("registry+https://github.com/rust-lang/crates.io-index#{direct_banned}@0.3.0");
            let mut time_pkg = mk_pkg(
                time_id,
                "fpline-time",
                "0.0.1",
                None,
                None,
                (None, Some(&license_abs)),
                &format!("{ws_root}/crates/fpline-time/Cargo.toml"),
            );
            time_pkg.dependencies.push(DirectDep {
                name: (*direct_banned).to_string(),
                kind: None,
                optional: false,
            });
            let mut packages = BTreeMap::new();
            packages.insert(time_id.to_string(), time_pkg);
            packages.insert(
                dep_id.clone(),
                mk_pkg(
                    &dep_id,
                    direct_banned,
                    "0.3.0",
                    Some("registry+https://github.com/rust-lang/crates.io-index"),
                    None,
                    (Some("MIT OR Apache-2.0"), None),
                    &format!("/virtual/{direct_banned}/Cargo.toml"),
                ),
            );
            let mut nodes = BTreeMap::new();
            nodes.insert(
                time_id.to_string(),
                ResolveNode {
                    id: time_id.to_string(),
                    features: vec![],
                    deps: vec![ResolveEdge {
                        pkg_id: dep_id.clone(),
                        name: (*direct_banned).to_string(),
                        kinds: vec![None],
                    }],
                },
            );
            nodes.insert(
                dep_id,
                ResolveNode {
                    id: format!(
                        "registry+https://github.com/rust-lang/crates.io-index#{direct_banned}@0.3.0"
                    ),
                    features: vec![],
                    deps: vec![],
                },
            );
            let mut ws_members = BTreeSet::new();
            ws_members.insert(time_id.to_string());
            let meta = CargoMetadata {
                workspace_root: ws_root.clone(),
                workspace_members: ws_members,
                packages,
                resolve_root: Some(time_id.to_string()),
                resolve_nodes: nodes,
            };
            let r = evaluate_profile_deps(
                &meta,
                &EvalOptions {
                    profile: None,
                    profiles_manifest: None,
                    require_m0_pair: false,
                    workspace_union_flag: false,
                    satellite_mode: false,
                    lock_checksums: &BTreeMap::new(),
                    lock_digest: None,
                    receipt: None,
                    deny_policy: &policy_no_deny_bans,
                    extra_layers: &BTreeMap::new(),
                    allow_missing_runtime: true,
                },
            );
            assert!(!r.passed(), "L4_DIRECT_ONLY_BANS entry '{direct_banned}' must fail");
            assert_exact_diagnostics(&r, &["chrono_or_time_direct"]);

            // Transitive-only usage (via non-fpline helper crate) is NOT banned by direct-only rule.
            let mut meta_trans = mk_m0_clean_metadata(false);
            let helper_id = "registry+https://github.com/rust-lang/crates.io-index#third-helper@0.1.0";
            let tid =
                format!("registry+https://github.com/rust-lang/crates.io-index#{direct_banned}@0.3.0");
            meta_trans.packages.insert(
                helper_id.to_string(),
                mk_pkg(
                    helper_id,
                    "third-helper",
                    "0.1.0",
                    Some("registry+https://github.com/rust-lang/crates.io-index"),
                    None,
                    (Some("MIT"), None),
                    "/virtual/third-helper/Cargo.toml",
                ),
            );
            meta_trans.packages.insert(
                tid.clone(),
                mk_pkg(
                    &tid,
                    direct_banned,
                    "0.3.0",
                    Some("registry+https://github.com/rust-lang/crates.io-index"),
                    None,
                    (Some("MIT"), None),
                    &format!("/virtual/{direct_banned}/Cargo.toml"),
                ),
            );
            meta_trans.resolve_nodes.insert(
                tid.clone(),
                ResolveNode {
                    id: tid.clone(),
                    features: vec![],
                    deps: vec![],
                },
            );
            meta_trans.resolve_nodes.insert(
                helper_id.to_string(),
                ResolveNode {
                    id: helper_id.to_string(),
                    features: vec![],
                    deps: vec![ResolveEdge {
                        pkg_id: tid,
                        name: (*direct_banned).to_string(),
                        kinds: vec![None],
                    }],
                },
            );
            meta_trans
                .resolve_nodes
                .get_mut(svc_id)
                .expect("svc")
                .deps
                .push(ResolveEdge {
                    pkg_id: helper_id.to_string(),
                    name: "third_helper".to_string(),
                    kinds: vec![None],
                });
            let r_trans = evaluate_profile_deps(
                &meta_trans,
                &EvalOptions {
                    profile: pm.profiles.get("m0-kill-fsql"),
                    profiles_manifest: Some(&pm),
                    require_m0_pair: true,
                    workspace_union_flag: false,
                    satellite_mode: false,
                    lock_checksums: &BTreeMap::new(),
                    lock_digest: None,
                    receipt: None,
                    deny_policy: &policy_no_deny_bans,
                    extra_layers: &BTreeMap::new(),
                    allow_missing_runtime: false,
                },
            );
            assert!(
                r_trans.passed(),
                "transitive '{direct_banned}' must pass: {:?}",
                r_trans.diagnostics
            );
        }
    }

    #[test]
    fn int_as_001_catches_fsqlite_and_asupersync_subcrates() {
        let deny = load_repo_deny_policy();
        let pm = load_repo_build_profiles();
        let svc_id = "path+file:///ws/crates/fpline-service#fpline-service@0.0.1";
        let fsql_src = "git+https://github.com/Dicklesworthstone/frankensqlite?rev=2fd94f0f70000000000000000000000000000001#2fd94f0f70000000000000000000000000000001";

        // 1. Clean m0 with BOTH `fsqlite` and `fsqlite-core` from the SAME pinned rev passes!
        let mut meta_same_rev = mk_m0_clean_metadata(true);
        let fc_id = "git+https://github.com/Dicklesworthstone/frankensqlite?rev=2fd94f0f70000000000000000000000000000001#fsqlite-core@0.5.1";
        meta_same_rev.packages.insert(
            fc_id.to_string(),
            mk_pkg(
                fc_id,
                "fsqlite-core",
                "0.5.1",
                Some(fsql_src),
                None,
                (Some("MIT"), None),
                "/virtual/fsqlite-core/Cargo.toml",
            ),
        );
        meta_same_rev.resolve_nodes.insert(
            fc_id.to_string(),
            ResolveNode {
                id: fc_id.to_string(),
                features: vec![],
                deps: vec![],
            },
        );
        meta_same_rev
            .resolve_nodes
            .get_mut(svc_id)
            .expect("svc")
            .deps
            .push(ResolveEdge {
                pkg_id: fc_id.to_string(),
                name: "fsqlite_core".to_string(),
                kinds: vec![None],
            });
        let r_clean = evaluate_profile_deps(
            &meta_same_rev,
            &EvalOptions {
                profile: pm.profiles.get("m0"),
                profiles_manifest: Some(&pm),
                require_m0_pair: true,
                workspace_union_flag: false,
                satellite_mode: false,
                lock_checksums: &BTreeMap::new(),
                lock_digest: None,
                receipt: None,
                deny_policy: &deny,
                extra_layers: &BTreeMap::new(),
                allow_missing_runtime: false,
            },
        );
        assert!(r_clean.passed(), "same-rev fsqlite + fsqlite-core must pass: {:?}", r_clean.diagnostics);

        // 2. `fsqlite-core` alone (without top-level `fsqlite`) on `m0-kill-fsql` -> `unlawful_fsqlite_on_kill_fsql`!
        let mut meta_kill_sub = mk_m0_clean_metadata(false);
        meta_kill_sub.packages.insert(
            fc_id.to_string(),
            mk_pkg(
                fc_id,
                "fsqlite-core",
                "0.5.1",
                Some(fsql_src),
                None,
                (Some("MIT"), None),
                "/virtual/fsqlite-core/Cargo.toml",
            ),
        );
        meta_kill_sub.resolve_nodes.insert(
            fc_id.to_string(),
            ResolveNode {
                id: fc_id.to_string(),
                features: vec![],
                deps: vec![],
            },
        );
        meta_kill_sub
            .resolve_nodes
            .get_mut(svc_id)
            .expect("svc")
            .deps
            .push(ResolveEdge {
                pkg_id: fc_id.to_string(),
                name: "fsqlite_core".to_string(),
                kinds: vec![None],
            });
        let r_kill_sub = evaluate_profile_deps(
            &meta_kill_sub,
            &EvalOptions {
                profile: pm.profiles.get("m0-kill-fsql"),
                profiles_manifest: Some(&pm),
                require_m0_pair: true,
                workspace_union_flag: false,
                satellite_mode: false,
                lock_checksums: &BTreeMap::new(),
                lock_digest: None,
                receipt: None,
                deny_policy: &deny,
                extra_layers: &BTreeMap::new(),
                allow_missing_runtime: false,
            },
        );
        assert_exact_diagnostics(&r_kill_sub, &["unlawful_fsqlite_on_kill_fsql"]);

        // 3. `fsqlite` at rev A + `fsqlite-core` at rev B -> `duplicate_fsqlite_id`!
        let mut meta_fsql_dup = mk_m0_clean_metadata(true);
        let fc_alt_src = "git+https://github.com/Dicklesworthstone/frankensqlite?rev=2fd94f0f70000000000000000000000000000002#2fd94f0f70000000000000000000000000000002";
        let fc_alt_id = "git+https://github.com/Dicklesworthstone/frankensqlite?rev=2fd94f0f70000000000000000000000000000002#fsqlite-core@0.5.1";
        meta_fsql_dup.packages.insert(
            fc_alt_id.to_string(),
            mk_pkg(
                fc_alt_id,
                "fsqlite-core",
                "0.5.1",
                Some(fc_alt_src),
                None,
                (Some("MIT"), None),
                "/virtual/fsqlite-core-alt/Cargo.toml",
            ),
        );
        meta_fsql_dup.resolve_nodes.insert(
            fc_alt_id.to_string(),
            ResolveNode {
                id: fc_alt_id.to_string(),
                features: vec![],
                deps: vec![],
            },
        );
        meta_fsql_dup
            .resolve_nodes
            .get_mut(svc_id)
            .expect("svc")
            .deps
            .push(ResolveEdge {
                pkg_id: fc_alt_id.to_string(),
                name: "fsqlite_core".to_string(),
                kinds: vec![None],
            });
        let r_fsql_dup = evaluate_profile_deps(
            &meta_fsql_dup,
            &EvalOptions {
                profile: pm.profiles.get("m0"),
                profiles_manifest: Some(&pm),
                require_m0_pair: true,
                workspace_union_flag: false,
                satellite_mode: false,
                lock_checksums: &BTreeMap::new(),
                lock_digest: None,
                receipt: None,
                deny_policy: &deny,
                extra_layers: &BTreeMap::new(),
                allow_missing_runtime: false,
            },
        );
        assert_exact_diagnostics(&r_fsql_dup, &["duplicate_fsqlite_id"]);

        // 4. Duplicate `asupersync-macros` subcrate -> `second_asupersync_id` + FPLINE-REF-501 (exit 8)!
        let mut meta_as_sub = mk_m0_clean_metadata(false);
        let am1 = "registry+https://github.com/rust-lang/crates.io-index#asupersync-macros@0.7.0";
        let am2 = "registry+https://github.com/rust-lang/crates.io-index#asupersync-macros@0.6.2";
        for (id, ver) in [(am1, "0.7.0"), (am2, "0.6.2")] {
            meta_as_sub.packages.insert(
                id.to_string(),
                mk_pkg(
                    id,
                    "asupersync-macros",
                    ver,
                    Some("registry+https://github.com/rust-lang/crates.io-index"),
                    None,
                    (Some("MIT"), None),
                    &format!("/virtual/asupersync-macros-{ver}/Cargo.toml"),
                ),
            );
            meta_as_sub.resolve_nodes.insert(
                id.to_string(),
                ResolveNode {
                    id: id.to_string(),
                    features: vec![],
                    deps: vec![],
                },
            );
            meta_as_sub
                .resolve_nodes
                .get_mut(svc_id)
                .expect("svc")
                .deps
                .push(ResolveEdge {
                    pkg_id: id.to_string(),
                    name: "asupersync_macros".to_string(),
                    kinds: vec![None],
                });
        }
        let r_as_sub = evaluate_profile_deps(
            &meta_as_sub,
            &EvalOptions {
                profile: pm.profiles.get("m0-kill-fsql"),
                profiles_manifest: Some(&pm),
                require_m0_pair: true,
                workspace_union_flag: false,
                satellite_mode: false,
                lock_checksums: &BTreeMap::new(),
                lock_digest: None,
                receipt: None,
                deny_policy: &deny,
                extra_layers: &BTreeMap::new(),
                allow_missing_runtime: false,
            },
        );
        assert_eq!(r_as_sub.exit_code(), 8);
        assert_exact_refusals(&r_as_sub, &[REFUSAL_SECOND_ASUPERSYNC_ID]);
        assert_exact_diagnostics(&r_as_sub, &["second_asupersync_id"]);
    }

    #[test]
    fn l3_scanner_adr_status_multi_feature_cfg_attr_and_fn_scope_reset() {
        let unsafe_src = "pub fn convert_raw(p: *const u64) -> u64 { unsafe { *p } }\n";

        // 4.6 (a): Non-Accepted, missing-Status, prose-only, TBD proof_test, substring collision, and cross-kind ADRs MUST NOT authorize.
        for bad_adr in [
            "# ADR-L3-01\nStatus: Draft\nCrate: fpline-units\nFunction: convert_raw\nProof Test: miri_t\n",
            "# ADR-L3-01\nStatus: Proposed\nCrate: fpline-units\nFunction: convert_raw\nProof Test: miri_t\n",
            "# ADR-L3-01\nStatus: Superseded\nCrate: fpline-units\nFunction: convert_raw\nProof Test: miri_t\n",
            "# ADR-L3-01\nCrate: fpline-units\nFunction: convert_raw\nProof Test: miri_t\n",
            "# ADR-L3-01\nStatus: Accepted\nIn fpline-units we discussed convert_raw and a proof test.\n",
            "# ADR-L3-01\nStatus: Accepted\nCrate: fpline-units\nFunction: convert_raw\nProof Test: TBD\n",
            "# ADR-L3-01\nStatus: Accepted\nCrate: fpline-units-extra\nFunction: convert_raw\nProof Test: miri_t\n",
            "# ADR-L3-01\nStatus: Accepted\nCrate: fpline-units\nFunction: convert_raw_v2\nProof Test: miri_t\n",
            "# ADR-L3-01\nStatus: Accepted\nCrate: fpline-units\nFeature: convert_raw\nProof Test: miri_t\n",
        ] {
            let f = scan_first_party_l3_source("fpline-units", "lib.rs", unsafe_src, &[bad_adr.to_string()]);
            assert_eq!(f.len(), 1, "bad ADR must NOT authorize unsafe: {bad_adr}");
        }

        // 4.6 (b): Multi-feature `#![feature(a, b)]` and `cfg_attr(..., feature(...))`!
        let feat_adr = "# ADR-L3-02\n- **Status:** Accepted\n- **Crate:** `fpline-units`\n- **Feature:** `allowed_feat`\n- **Proof Test:** `units_feat_proof`\n".to_string();
        let multi_feat_src = "#![feature(allowed_feat, sneaky_feat)]\npub fn ok() {}\n";
        let mf = scan_first_party_l3_source("fpline-units", "lib.rs", multi_feat_src, std::slice::from_ref(&feat_adr));
        assert_eq!(mf.len(), 1, "second feature in #![feature(a, b)] must be caught: {mf:?}");
        assert_eq!(mf[0].kind, "feature_attr");
        assert_eq!(mf[0].item_name.as_deref(), Some("sneaky_feat"));

        let cfg_attr_src = r#"
#![cfg_attr(all(), feature(allowed_feat, cfg_sneaky))]
#![cfg_attr(any(unix, windows), allow(dead_code), cfg_attr(all(), feature(nested_sneaky)))]
#![cfg_attr(feature = "cargo_feat", allow(dead_code))]
#[cfg_attr(all(), feature(outer_sneaky))]
pub fn ok() {}
"#;
        let cf = scan_first_party_l3_source("fpline-units", "lib.rs", cfg_attr_src, &[feat_adr]);
        let caught_feats: Vec<Option<&str>> = cf.iter().map(|x| x.item_name.as_deref()).collect();
        assert_eq!(
            caught_feats,
            vec![Some("cfg_sneaky"), Some("nested_sneaky"), Some("outer_sneaky")],
            "cfg_attr feature extraction mismatch: {cf:?}"
        );

        // 4.6 (c): `current_fn` MUST reset when the function closes (and on bodyless `;` decls).
        let fn_adr = "# ADR-L3-03\n- **Status:** Accepted\n- **Crate:** fpline-units\n- **Function:** authorized_fn\n- **Proof Test:** units_auth_proof\n".to_string();
        let post_close_src = r#"
pub fn authorized_fn(p: *const u64) -> u64 {
    unsafe { *p }
}
pub struct Foo;
unsafe impl Send for Foo {}
pub const BAD: usize = unsafe { 1 };
trait T {
    fn authorized_fn();
}
pub const ALSO_BAD: usize = unsafe { 2 };
"#;
        let pc = scan_first_party_l3_source("fpline-units", "lib.rs", post_close_src, &[fn_adr]);
        assert_eq!(
            pc.len(),
            3,
            "all 3 unsafe items outside authorized_fn body must be caught: {pc:?}"
        );
        assert!(pc.iter().all(|x| x.item_name.is_none()), "none may inherit authorized_fn: {pc:?}");
    }

    #[cfg(unix)]
    #[test]
    fn fixture_discovery_reads_its_canonical_tree_and_refuses_outside_links() {
        use std::os::unix::fs::symlink;
        let base = std::env::temp_dir().join(format!("fpline-fixture-paths-{}", std::process::id()));
        let fixture = base.join("fixtures");
        let real = fixture.join("real");
        fs::create_dir_all(&real).unwrap();
        let item = real.join("data.txt");
        fs::write(&item, "fixture data").unwrap();
        fs::write(fixture.join("manifest.json"), "{}").unwrap();
        symlink(&real, fixture.join("z-alias")).unwrap();
        let mut physical_entries = Vec::new();
        crate::rust_scan::collect_contained_files(&fixture, &mut physical_entries, |_| false, |_| true).unwrap();
        assert_eq!(physical_entries, [fixture.join("manifest.json"), item.clone()]);
        symlink(&fixture, real.join("ancestor")).unwrap();
        assert_eq!(collect_fixture_rel_files(&fixture).unwrap(), BTreeSet::from(["real/data.txt".into()]));
        assert_eq!(resolve_fixture_entry(&fixture, "z-alias/data.txt").unwrap(), item.canonicalize().unwrap());

        for invalid in ["real/../real/data.txt", item.to_str().unwrap()] {
            assert!(resolve_fixture_entry(&fixture, invalid).unwrap_err().contains("must be a relative path"));
        }
        let outside = base.join("outside");
        fs::create_dir_all(&outside).unwrap();
        fs::write(outside.join("benign.txt"), "outside the declared root").unwrap();
        symlink(outside, fixture.join("outside-alias")).unwrap();
        assert!(collect_fixture_rel_files(&fixture).unwrap_err().contains("resolves outside"));
        assert!(resolve_fixture_entry(&fixture, "outside-alias/benign.txt").unwrap_err().contains("resolves outside"));
    }

    #[test]
    #[cfg(unix)]
    fn fixture_suite_refuses_repository_inputs_linked_outside_the_repository() {
        use std::os::unix::fs::symlink;
        let root = repo_root();
        let fixture = root.join("data/fixtures/bd-004");
        let inputs = ["registries/budgets.toml", "registries/build_profiles.toml", "franken-stack.lock"];
        let temp = std::env::temp_dir().join(format!("fpline-fixture-repo-inputs-{}", std::process::id()));
        for (index, outside) in std::iter::once(None).chain(inputs.map(Some)).enumerate() {
            let repo = temp.join(index.to_string());
            fs::create_dir_all(repo.join("registries")).unwrap();
            let deny = repo.join("deny.toml");
            fs::copy(root.join("deny.toml"), &deny).unwrap();
            for input in inputs {
                if outside == Some(input) {
                    symlink(root.join(input), repo.join(input)).unwrap();
                } else {
                    fs::copy(root.join(input), repo.join(input)).unwrap();
                }
            }
            let result = verify_fixture_suite(&fixture, &deny);
            if let Some(input) = outside {
                let error = result.expect_err("linked repository input must be refused");
                assert!(error.contains(input) && error.contains("resolves outside"), "{error}");
                if input == "registries/build_profiles.toml" {
                    // Case-specific profile reads also reject this link.
                    assert!(error.starts_with("top-level build profiles: "), "{error}");
                }
            } else {
                let summary = result.expect("contained inputs must run the fixture suite");
                assert!(summary.failures.is_empty(), "{:?}", summary.failures);
            }
        }
    }

    #[test]
    fn verify_fixture_suite_rejects_unpinned_file_drifted_top_digests_and_extra_diags() {
        fn copy_dir_recursive(src: &Path, dst: &Path) {
            fs::create_dir_all(dst).expect("mkdir dst");
            for entry in fs::read_dir(src).expect("readdir") {
                let entry = entry.expect("entry");
                let sp = entry.path();
                let dp = dst.join(entry.file_name());
                if sp.is_dir() {
                    copy_dir_recursive(&sp, &dp);
                } else {
                    fs::copy(&sp, &dp).expect("copy file");
                }
            }
        }

        let root = repo_root();
        let deny_path = root.join("deny.toml");
        let tmp_fix = std::env::temp_dir().join(format!(
            "fpline-bd004-fixture-neg-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&tmp_fix);
        copy_dir_recursive(&root.join("data/fixtures/bd-004"), &tmp_fix);

        // Baseline copy passes cleanly.
        let clean = verify_fixture_suite(&tmp_fix, &deny_path).expect("clean copy runs");
        assert!(clean.failures.is_empty(), "clean copy failed: {:?}", clean.failures);

        // 4.7 (a): Adding an unpinned file MUST fail.
        let extra_file = tmp_fix.join("unpinned_sneak.txt");
        fs::write(&extra_file, "sneak").expect("write extra");
        let s_unpinned = verify_fixture_suite(&tmp_fix, &deny_path).expect("unpinned runs");
        assert!(
            s_unpinned
                .failures
                .iter()
                .any(|f| f.contains("unpinned fixture file 'unpinned_sneak.txt'")),
            "unpinned file must be reported: {:?}",
            s_unpinned.failures
        );
        let _ = fs::remove_file(&extra_file);

        // 4.7 (b): Mutating EACH of the 6 top-level digests individually MUST fail naming that key!
        let orig_manifest = fs::read_to_string(tmp_fix.join("manifest.json")).expect("read manifest");
        let bad_b3 = "blake3:0000000000000000000000000000000000000000000000000000000000000000";
        let bad_cs = "0000000000000000000000000000000000000000000000000000000000000000";
        for (key, old_val, new_val) in [
            ("fd_as_00.checksum", FD_AS_00_CHECKSUM, bad_cs),
            (
                "manifest_canonical_digest",
                "blake3:f182eb11a218239b97048c23c75883c94989d95391a73164046c2f15b6096a67",
                bad_b3,
            ),
            (
                "m0_row_digest",
                "blake3:3fa57ac5d8255a98ab326367949d5ec1a224f0715ba143649e93c5d215008599",
                bad_b3,
            ),
            (
                "m0_kill_fsql_row_digest",
                "blake3:94b4fb6dccb49fe0826b19200b40e6aa69f284a0f164dfb682530e8c37465164",
                bad_b3,
            ),
            (
                "m0_resolved_graph_digest",
                "blake3:ef73c24c484ca1deba0560ee2ac01582417c56d6f87a9e2f89313384116a8353",
                bad_b3,
            ),
            (
                "m0_kill_fsql_resolved_graph_digest",
                "blake3:b79f52624fe9d23b0c62af756de77fcafde53f06d22981479bea1162c195b7fa",
                bad_b3,
            ),
        ] {
            let mutated = orig_manifest.replacen(old_val, new_val, 1);
            assert_ne!(mutated, orig_manifest, "failed to mutate {key}");
            fs::write(tmp_fix.join("manifest.json"), &mutated).expect("write mutated manifest");
            let s = verify_fixture_suite(&tmp_fix, &deny_path).expect("mutated manifest runs");
            assert!(
                s.failures.iter().any(|f| f.contains(key)),
                "mutating top-level digest '{key}' must fail naming '{key}': {:?}",
                s.failures
            );
        }

        // 4.7 (c): Exact diagnostic set check rejects subset/extra mismatch in manifest.json.
        let subset_manifest = orig_manifest.replacen(
            "\"expected_diagnostics\": [\n        \"second_asupersync_id\",\n        \"unapproved_git_repo\"\n      ]",
            "\"expected_diagnostics\": [\n        \"second_asupersync_id\"\n      ]",
            1,
        );
        assert_ne!(subset_manifest, orig_manifest);
        fs::write(tmp_fix.join("manifest.json"), &subset_manifest).expect("write subset manifest");
        let s_diag = verify_fixture_suite(&tmp_fix, &deny_path).expect("subset manifest runs");
        assert!(
            s_diag
                .failures
                .iter()
                .any(|f| f.contains("exact diagnostic set mismatch")),
            "subset diagnostic list must fail exact check: {:?}",
            s_diag.failures
        );

        let _ = fs::remove_dir_all(&tmp_fix);
    }

    #[test]
    fn cargo_lock_read_and_parse_errors_fail() {
        let tmp_dir = std::env::temp_dir().join(format!(
            "fpline-bd004-lock-err-{}",
            std::process::id()
        ));
        let _ = fs::create_dir_all(&tmp_dir);

        // Missing file -> Err.
        let missing = tmp_dir.join("does_not_exist.lock");
        assert!(load_cargo_lock(&missing).is_err());

        // Invalid TOML syntax -> Err.
        let bad_toml = tmp_dir.join("broken_syntax.lock");
        fs::write(&bad_toml, "[[package\nname = \"oops\"\n").expect("write broken");
        assert!(load_cargo_lock(&bad_toml).is_err());

        // Valid TOML but non-array `package` -> Err.
        let bad_shape = tmp_dir.join("bad_shape.lock");
        fs::write(&bad_shape, "version = 4\npackage = \"not-an-array\"\n").expect("write bad shape");
        assert!(load_cargo_lock(&bad_shape).is_err());

        // Garbage TOML with neither version nor package -> Err.
        let garbage = tmp_dir.join("garbage.lock");
        fs::write(&garbage, "unrelated = 42\n").expect("write garbage");
        assert!(load_cargo_lock(&garbage).is_err());
    }

    #[test]
    fn receipt_with_all_features_rejected() {
        let deny = load_repo_deny_policy();
        let pm = load_repo_build_profiles();
        let lock_digest = blake3_digest(b"lock-v1");
        let meta_m0 = mk_m0_clean_metadata(true);
        let r_base = evaluate_profile_deps(
            &meta_m0,
            &EvalOptions {
                profile: pm.profiles.get("m0"),
                profiles_manifest: Some(&pm),
                require_m0_pair: true,
                workspace_union_flag: false,
                satellite_mode: false,
                lock_checksums: &BTreeMap::new(),
                lock_digest: Some(lock_digest.clone()),
                receipt: None,
                deny_policy: &deny,
                extra_layers: &BTreeMap::new(),
                allow_missing_runtime: false,
            },
        );
        assert!(r_base.passed());

        let af_receipt = ProfileReceipt {
            profile_id: "m0".to_string(),
            invocation_mode: "isolated".to_string(),
            cargo_argv: vec![
                "cargo".to_string(),
                "metadata".to_string(),
                "--format-version".to_string(),
                "1".to_string(),
                "--all-features".to_string(),
            ],
            manifest_digest: pm.canonical_digest.clone(),
            profile_row_digest: pm.profiles["m0"].row_digest(),
            resolved_graph_digest: r_base.resolved_graph_digest.clone(),
            lock_digest,
            declared_features: pm.profiles["m0"].features.clone(),
        };
        let r_af = evaluate_profile_deps(
            &meta_m0,
            &EvalOptions {
                profile: pm.profiles.get("m0"),
                profiles_manifest: Some(&pm),
                require_m0_pair: true,
                workspace_union_flag: false,
                satellite_mode: false,
                lock_checksums: &BTreeMap::new(),
                lock_digest: r_base.lock_digest.clone(),
                receipt: Some(&af_receipt),
                deny_policy: &deny,
                extra_layers: &BTreeMap::new(),
                allow_missing_runtime: false,
            },
        );
        assert!(!r_af.passed());
        assert_exact_diagnostics(&r_af, &["workspace_union_invocation"]);
    }

    // ------------------------------------------------------------------------
    // Golden & known-answer fixture suite verification (`data/fixtures/bd-004/`)
    // ------------------------------------------------------------------------

    #[test]
    fn golden_fixtures_blake3_and_verdicts() {
        let root = repo_root();
        let fixture_dir = root.join("data/fixtures/bd-004");
        let deny_path = root.join("deny.toml");
        let summary = verify_fixture_suite(&fixture_dir, &deny_path)
            .expect("fixture suite verification must execute cleanly");
        assert!(
            summary.total_files_pinned >= 90,
            "expected all BD-004 fixture files pinned (>= 90), got {}",
            summary.total_files_pinned
        );
        assert!(
            summary.total_cases >= 24,
            "expected >= 24 hand-authored fixture cases, got {}",
            summary.total_cases
        );
        assert!(
            summary.failures.is_empty(),
            "golden fixture verification failures: {:#?}",
            summary.failures
        );
    }

    #[test]
    fn repo_deny_toml_admits_all_15_fsqlite_sibling_crates_and_rejects_corrupted_hash() {
        const FSQLITE_SIBLINGS: [&str; 15] = [
            "fsqlite",
            "fsqlite-ast",
            "fsqlite-btree",
            "fsqlite-core",
            "fsqlite-error",
            "fsqlite-func",
            "fsqlite-mvcc",
            "fsqlite-observability",
            "fsqlite-pager",
            "fsqlite-parser",
            "fsqlite-planner",
            "fsqlite-types",
            "fsqlite-vdbe",
            "fsqlite-vfs",
            "fsqlite-wal",
        ];
        let deny_src = fs::read_to_string(repo_root().join("deny.toml")).expect("read deny.toml");
        let policy = parse_deny_toml(&deny_src).expect("parse deny.toml");
        for krate in FSQLITE_SIBLINGS {
            assert!(
                policy.clarified_rider_crates.contains(krate),
                "repo deny.toml missing [[licenses.clarify]] for '{krate}'"
            );
            assert!(
                policy.rider_exception_crates.contains(krate),
                "repo deny.toml missing [[licenses.exceptions]] for '{krate}'"
            );
        }

        // Negative control: corrupting fsqlite-wal's full-file rider hash drops it from clarified admission.
        let marker = "crate = \"fsqlite-wal\"\nexpression = \"LicenseRef-MIT-With-OpenAI-Anthropic-Rider\"\nlicense-files = [\n    { path = \"../../LICENSE\", hash = 0x3e2e0c66 },";
        let corrupted = deny_src.replacen(
            marker,
            &marker.replace("0x3e2e0c66", "0xdeadbeef"),
            1,
        );
        assert_ne!(corrupted, deny_src, "fsqlite-wal clarify block must exist in deny.toml");
        let bad_policy = parse_deny_toml(&corrupted).expect("corrupted deny.toml still parses");
        assert!(
            !bad_policy.clarified_rider_crates.contains("fsqlite-wal"),
            "corrupted hash must remove fsqlite-wal from clarified_rider_crates"
        );
        let lic_path = repo_root().join("LICENSE");
        let wal_pkg = mk_pkg(
            "git+https://github.com/Dicklesworthstone/frankensqlite?rev=2fd94f0f7a7525f4676f46830df2226406b5f74c#fsqlite-wal@0.5.1",
            "fsqlite-wal",
            "0.5.1",
            Some("git+https://github.com/Dicklesworthstone/frankensqlite?rev=2fd94f0f7a7525f4676f46830df2226406b5f74c#2fd94f0f7a7525f4676f46830df2226406b5f74c"),
            None,
            (None, Some(lic_path.to_str().expect("utf8"))),
            repo_root().join("Cargo.toml").to_str().expect("utf8"),
        );
        let mut ok_diags = Vec::new();
        assert!(check_package_license(&wal_pkg, &policy, "m0", "fplined", &mut ok_diags));
        assert!(ok_diags.is_empty(), "{ok_diags:?}");

        let mut bad_diags = Vec::new();
        assert!(!check_package_license(&wal_pkg, &bad_policy, "m0", "fplined", &mut bad_diags));
        assert!(
            bad_diags.iter().any(|d| d.code == "unapproved_licence"),
            "corrupted fsqlite-wal hash must fail closed with unapproved_licence, got {bad_diags:?}"
        );
    }
}
